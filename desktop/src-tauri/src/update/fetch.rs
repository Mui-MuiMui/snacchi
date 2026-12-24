//! GitHub からの取得。`https` だけを使い（移動先も）、`SHA256SUMS.txt` と合わない exe は残さない。

use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::time::Duration;

use sha2::{Digest, Sha256};
use url::Url;

use super::exe::ExePaths;
use super::release::{asset_url, checksum, newer, Version, EXE, LATEST, SUMS};
use super::UpdateError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// 何も届かないまま待つ時間
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_TEXT: u64 = 1024 * 1024;
const MAX_EXE: u64 = 256 * 1024 * 1024;

pub struct Source {
    agent: ureq::Agent,
    /// GitHub の代わりに使うサーバー。動作確認のときだけ
    stand_in: Option<Url>,
}

impl Source {
    /// 開発用のビルドは、`SNACCHI_UPDATE_ORIGIN=http://127.0.0.1:ポート` を付けたときだけ、そこを見る
    /// （開発中の exe を、公開した版で置き換えないため）
    #[cfg(debug_assertions)]
    pub fn from_env() -> Option<Self> {
        let origin = Url::parse(&std::env::var("SNACCHI_UPDATE_ORIGIN").ok()?).ok()?;
        Some(Self::stand_in(origin))
    }

    #[cfg(not(debug_assertions))]
    pub fn from_env() -> Option<Self> {
        Some(Self::github())
    }

    #[cfg(any(test, not(debug_assertions)))]
    fn github() -> Self {
        Self {
            agent: agent(true),
            stand_in: None,
        }
    }

    #[cfg(debug_assertions)]
    fn stand_in(origin: Url) -> Self {
        Self {
            agent: agent(false),
            stand_in: Some(origin),
        }
    }

    fn get(&self, url: &str) -> Result<ureq::Response, UpdateError> {
        let mut url = Url::parse(url).map_err(|e| UpdateError::Network(e.to_string()))?;
        if let Some(o) = &self.stand_in {
            let _ = url.set_scheme(o.scheme());
            let _ = url.set_host(o.host_str());
            let _ = url.set_port(o.port());
        }
        self.agent.get(url.as_str()).call().map_err(|e| match e {
            ureq::Error::Status(code, _) => UpdateError::Status(code),
            e => UpdateError::Network(e.to_string()),
        })
    }

    fn text(&self, url: &str) -> Result<String, UpdateError> {
        let mut s = String::new();
        let mut body = self.get(url)?.into_reader().take(MAX_TEXT);
        body.read_to_string(&mut s)
            .map_err(|e| UpdateError::Network(e.to_string()))?;
        Ok(s)
    }

    pub fn latest(&self, current: Version) -> Result<Option<Version>, UpdateError> {
        Ok(newer(&self.text(LATEST)?, current, EXE))
    }

    /// `.new` に exe を用意する。失敗したら `.new` は残らない
    pub fn download(
        &self,
        version: Version,
        paths: &ExePaths,
        on_percent: &mut dyn FnMut(u32),
    ) -> Result<(), UpdateError> {
        let sums = self.text(&asset_url(version, SUMS))?;
        let expected = checksum(&sums, EXE).ok_or(UpdateError::Checksum)?;
        // 書けないフォルダなら、受け取り始める前に分かる
        let file = File::create(&paths.new).map_err(|e| match e.kind() {
            ErrorKind::PermissionDenied => UpdateError::NotWritable,
            _ => UpdateError::Write(e.to_string()),
        })?;
        let result = self.receive(version, file, &expected, on_percent);
        if result.is_err() {
            let _ = fs::remove_file(&paths.new);
        }
        result
    }

    fn receive(
        &self,
        version: Version,
        mut file: File,
        expected: &str,
        on_percent: &mut dyn FnMut(u32),
    ) -> Result<(), UpdateError> {
        let resp = self.get(&asset_url(version, EXE))?;
        let total: Option<u64> = resp.header("Content-Length").and_then(|v| v.parse().ok());
        let mut body = resp.into_reader().take(MAX_EXE);
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        let (mut got, mut told) = (0u64, 0u32);
        loop {
            let n = body
                .read(&mut buf)
                .map_err(|e| UpdateError::Network(e.to_string()))?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            file.write_all(&buf[..n])
                .map_err(|e| UpdateError::Write(e.to_string()))?;
            got += n as u64;
            let percent = total.map_or(0, |t| (got * 100 / t.max(1)).min(100) as u32);
            if percent != told {
                told = percent;
                on_percent(percent);
            }
        }
        // 改名のあとに電源が落ちても、中身が欠けた exe にならないようにする
        file.sync_all()
            .map_err(|e| UpdateError::Write(e.to_string()))?;
        let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if actual != expected {
            return Err(UpdateError::Checksum);
        }
        Ok(())
    }
}

fn agent(https_only: bool) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .https_only(https_only)
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(READ_TIMEOUT)
        // GitHub の API は、名乗らない要求を断る
        .user_agent(concat!("snacchi/", env!("CARGO_PKG_VERSION")))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::path::Path;

    /// `exe` を配る GitHub の代役。`SHA256SUMS.txt` には `hash` を書く
    fn serve(exe: &'static [u8], hash: String) -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let request = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
                let path = request.split(' ').nth(1).unwrap();
                let body = match path {
                    "/Mui-MuiMui/snacchi/releases/download/v9.9.9/snacchi.exe" => exe.to_vec(),
                    "/Mui-MuiMui/snacchi/releases/download/v9.9.9/SHA256SUMS.txt" => {
                        format!("{hash}  snacchi.exe\n").into_bytes()
                    }
                    _ => panic!("知らない場所を取りに来た：{path}"),
                };
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        Url::parse(&format!("http://127.0.0.1:{port}")).unwrap()
    }

    fn paths(name: &str) -> ExePaths {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-update")
            .join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        ExePaths::of(dir.join("app.exe"))
    }

    #[test]
    fn a_matching_exe_is_kept() {
        // "new" の SHA-256
        let hash = "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437";
        let p = paths("fetch-ok");
        let source = Source::stand_in(serve(b"new", hash.into()));
        let mut percents = vec![];
        source
            .download(Version::parse("9.9.9").unwrap(), &p, &mut |n| {
                percents.push(n)
            })
            .unwrap();
        assert_eq!(fs::read(&p.new).unwrap(), b"new");
        assert_eq!(percents, [100]);
    }

    #[test]
    fn a_different_exe_is_thrown_away() {
        let p = paths("fetch-bad");
        let source = Source::stand_in(serve(b"tampered", "a".repeat(64)));
        let got = source.download(Version::parse("9.9.9").unwrap(), &p, &mut |_| {});
        assert!(matches!(got, Err(UpdateError::Checksum)));
        assert!(!p.new.exists());
    }

    #[test]
    fn plain_http_is_refused() {
        let url = serve(b"new", String::new());
        let got = Source::github().get(url.as_str());
        assert!(matches!(got, Err(UpdateError::Network(_))));
    }
}
