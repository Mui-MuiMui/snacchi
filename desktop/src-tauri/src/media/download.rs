//! ダウンロード 1 本（architecture.md §4.6）。
//!
//! - 保存先に同じ名前のファイルがあれば、何もしない（`AlreadyExists`）
//! - `<保存先>.part` に書いてから本名へ置き換える。失敗したら `.part` を消す。やり直しても結果は同じ
//! - 転送は、サイトごとに決めたホストへだけついていく（`redirect_hosts`）。Cookie と Referer は転送先に送らない

use crate::lang::tr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use url::Url;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 3;

#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub url: Url,
    /// 保存先の完全なパス（save_root の下。フォルダは規則で決まる）
    pub dest: PathBuf,
    /// そのカラムのプロファイルの Cookie（`name=value; name=value`）
    pub cookies: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    /// 取得した WebP を PNG に変えてから `dest` に置く
    pub webp_to_png: bool,
    /// 転送についていってよいホスト（サブドメインも含む）。空なら、転送はエラー
    pub redirect_hosts: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadOutcome {
    Saved(PathBuf),
    AlreadyExists(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    #[error("{}", tr!("サーバーが {0} を返しました", "the server returned {0}", .0))]
    Status(u16),
    #[error("{}", tr!("通信に失敗しました（{0}）", "network error ({0})", .0))]
    Network(String),
    #[error("{}", tr!("ファイルに書き込めませんでした（{0}）", "couldn’t write the file ({0})", .0))]
    Io(String),
    #[error("{}", tr("通信が途中で切れました", "the connection was interrupted"))]
    Truncated,
    #[error("{}", tr!("動画を mp4 に変換できませんでした（{0}）", "couldn’t convert the video to MP4 ({0})", .0))]
    Remux(String),
    #[error("{}", tr!("画像を PNG に変換できませんでした（{0}）", "couldn’t convert the image to PNG ({0})", .0))]
    Convert(String),
}

/// 動作確認用（debug ビルドだけ）。`SNACCHI_MEDIA_ORIGIN=http://127.0.0.1:ポート` を付けると、
/// 取得先のスキームとホストをそこへ差し替える。ログインの要る実サイトを使わずに通しで確かめるため
#[cfg(debug_assertions)]
fn request_url(url: &Url) -> Url {
    let Some(origin) = std::env::var("SNACCHI_MEDIA_ORIGIN")
        .ok()
        .and_then(|o| Url::parse(&o).ok())
    else {
        return url.clone();
    };
    let mut u = url.clone();
    let _ = u.set_scheme(origin.scheme());
    let _ = u.set_host(origin.host_str());
    let _ = u.set_port(origin.port());
    u
}

#[cfg(not(debug_assertions))]
fn request_url(url: &Url) -> Url {
    url.clone()
}

fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// `fetch` に `.part` を書かせて、本名で置く。取り方（自分で取る、ページに取らせる）は `fetch` が決める
pub fn store(
    job: &DownloadJob,
    fetch: impl FnOnce(&Path) -> Result<(), DownloadError>,
) -> Result<DownloadOutcome, DownloadError> {
    if job.dest.exists() {
        return Ok(DownloadOutcome::AlreadyExists(job.dest.clone()));
    }
    if let Some(dir) = job.dest.parent() {
        fs::create_dir_all(dir).map_err(|e| DownloadError::Io(e.to_string()))?;
    }
    let part = part_path(&job.dest);
    let fetched = fetch(&part).and_then(|()| {
        if job.webp_to_png {
            webp_file_to_png(&part)
        } else {
            Ok(())
        }
    });
    if let Err(e) = fetched {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    match fs::rename(&part, &job.dest) {
        Ok(()) => Ok(DownloadOutcome::Saved(job.dest.clone())),
        // 取得している間によそで同じ名前ができた
        Err(_) if job.dest.exists() => {
            let _ = fs::remove_file(&part);
            Ok(DownloadOutcome::AlreadyExists(job.dest.clone()))
        }
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(DownloadError::Io(e.to_string()))
        }
    }
}

/// `path` の WebP（非可逆も可）を、画素のまま PNG にして同じ場所へ書き直す
fn webp_file_to_png(path: &Path) -> Result<(), DownloadError> {
    let bytes = fs::read(path).map_err(|e| DownloadError::Io(e.to_string()))?;
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP)
        .map_err(|e| DownloadError::Convert(e.to_string()))?;
    img.save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| DownloadError::Convert(e.to_string()))
}

/// 転送先。許したホストの外と、`https` から外れるものは `None`
fn redirect_target(from: &Url, location: &str, hosts: &[&str]) -> Option<Url> {
    let to = from.join(location).ok()?;
    let host = to.host_str()?;
    let allowed = hosts.iter().any(|h| {
        host.strip_suffix(h)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    });
    (allowed && to.scheme() == from.scheme()).then_some(to)
}

/// 自分で取って `part` に書く。`on_progress(受け取った量, 全体)` は間引いて呼ぶ。最後に必ず 1 度呼ぶ
pub fn fetch_into(
    job: &DownloadJob,
    part: &Path,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<(), DownloadError> {
    let mut agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(READ_TIMEOUT);
    if let Some(name) = &job.user_agent {
        agent = agent.user_agent(name);
    }
    let agent = agent.build();
    let url = request_url(&job.url);
    let mut req = agent.get(url.as_str());
    if let Some(c) = &job.cookies {
        req = req.set("Cookie", c);
    }
    if let Some(r) = &job.referer {
        req = req.set("Referer", r);
    }
    let call = |req: ureq::Request| match req.call() {
        Ok(r) => Ok(r),
        Err(ureq::Error::Status(code, _)) => Err(DownloadError::Status(code)),
        Err(e) => Err(DownloadError::Network(e.to_string())),
    };
    let mut resp = call(req)?;
    let mut at = url;
    for _ in 0..MAX_REDIRECTS {
        let next = resp
            .header("Location")
            .filter(|_| (300..400).contains(&resp.status()))
            .and_then(|to| redirect_target(&at, to, job.redirect_hosts));
        let Some(next) = next else { break };
        resp = call(agent.get(next.as_str()))?;
        at = next;
    }
    if resp.status() != 200 {
        return Err(DownloadError::Status(resp.status()));
    }
    let total = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok());

    let mut file = File::create(part).map_err(|e| DownloadError::Io(e.to_string()))?;
    let mut body = resp.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut received = 0u64;
    let mut last = Instant::now();
    loop {
        let n = body
            .read(&mut buf)
            .map_err(|e| DownloadError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| DownloadError::Io(e.to_string()))?;
        received += n as u64;
        if last.elapsed() >= PROGRESS_INTERVAL {
            on_progress(received, total);
            last = Instant::now();
        }
    }
    file.flush().map_err(|e| DownloadError::Io(e.to_string()))?;
    drop(file);
    if total.is_some_and(|t| t != received) {
        return Err(DownloadError::Truncated);
    }
    on_progress(received, total.or(Some(received)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// 1 回のリクエストに答えるだけのサーバー。`handler(パス, ヘッダー全文)` が返す生の応答を書いて閉じる
    fn serve(
        handler: impl Fn(&str, &str) -> Vec<u8> + Send + 'static,
    ) -> (Url, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut head = String::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    head.push_str(&line);
                }
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                log.lock().unwrap().push(head.clone());
                let _ = stream.write_all(&handler(&path, &head));
            }
        });
        (
            Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap(),
            seen,
        )
    }

    fn ok(body: &[u8]) -> Vec<u8> {
        let mut r = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        r.extend_from_slice(body);
        r
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("snacchi-dl-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn job(url: &Url, path: &str, dest: PathBuf) -> DownloadJob {
        DownloadJob {
            url: url.join(path).unwrap(),
            dest,
            cookies: None,
            referer: None,
            user_agent: None,
            webp_to_png: false,
            redirect_hosts: &[],
        }
    }

    fn run(j: &DownloadJob) -> Result<DownloadOutcome, DownloadError> {
        store(j, |part| fetch_into(j, part, &mut |_, _| {}))
    }

    /// 1x1 の非可逆 WebP（`VP8 `）
    const LOSSY_WEBP: &[u8] = &[
        0x52, 0x49, 0x46, 0x46, 0x22, 0x00, 0x00, 0x00, 0x57, 0x45, 0x42, 0x50, 0x56, 0x50, 0x38,
        0x20, 0x16, 0x00, 0x00, 0x00, 0x30, 0x01, 0x00, 0x9d, 0x01, 0x2a, 0x01, 0x00, 0x01, 0x00,
        0x0e, 0xc0, 0xfe, 0x25, 0xa4, 0x00, 0x03, 0x70, 0x00, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn converts_lossy_webp_to_png_and_leaves_no_part() {
        let (base, _) = serve(|_, _| ok(LOSSY_WEBP));
        let dir = tmp("webp");
        let dest = dir.join("sub").join("a.png");
        let mut j = job(&base, "a", dest.clone());
        j.webp_to_png = true;
        assert_eq!(run(&j).unwrap(), DownloadOutcome::Saved(dest.clone()));
        let bytes = fs::read(&dest).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap();
        assert_eq!((img.width(), img.height()), (1, 1));
        assert!(!part_path(&dest).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stores_what_the_page_fetched_and_skips_the_fetch_when_it_exists() {
        let dir = tmp("page");
        let dest = dir.join("a.png");
        let mut j = job(
            &Url::parse("https://example.com/").unwrap(),
            "a",
            dest.clone(),
        );
        j.webp_to_png = true;
        let saved = store(&j, |part| {
            fs::write(part, LOSSY_WEBP).map_err(|e| DownloadError::Io(e.to_string()))
        });
        assert_eq!(saved.unwrap(), DownloadOutcome::Saved(dest.clone()));
        assert_eq!(&fs::read(&dest).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
        let again = store(&j, |_| panic!("取りに行かない"));
        assert_eq!(again.unwrap(), DownloadOutcome::AlreadyExists(dest));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_webp_is_an_error_and_leaves_nothing() {
        let (base, _) = serve(|_, _| ok(b"not a webp"));
        let dir = tmp("badwebp");
        let dest = dir.join("a.png");
        let mut j = job(&base, "a", dest.clone());
        j.webp_to_png = true;
        assert!(matches!(run(&j), Err(DownloadError::Convert(_))));
        assert!(!dest.exists());
        assert!(!part_path(&dest).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saves_through_part_and_creates_folders() {
        let (base, _) = serve(|_, _| ok(b"hello"));
        let dir = tmp("save");
        let dest = dir.join("X").join("a.jpg");
        let out = run(&job(&base, "a", dest.clone())).unwrap();
        assert_eq!(out, DownloadOutcome::Saved(dest.clone()));
        assert_eq!(fs::read(&dest).unwrap(), b"hello");
        assert!(!part_path(&dest).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skips_existing_file_without_requesting() {
        let (base, seen) = serve(|_, _| ok(b"new"));
        let dir = tmp("exists");
        fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("a.jpg");
        fs::write(&dest, b"old").unwrap();
        let out = run(&job(&base, "a", dest.clone())).unwrap();
        assert_eq!(out, DownloadOutcome::AlreadyExists(dest.clone()));
        assert_eq!(fs::read(&dest).unwrap(), b"old");
        assert!(seen.lock().unwrap().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn leaves_nothing_on_http_error() {
        let (base, _) = serve(|_, _| {
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
        });
        let dir = tmp("404");
        let dest = dir.join("a.jpg");
        assert_eq!(
            run(&job(&base, "a", dest.clone())),
            Err(DownloadError::Status(404))
        );
        assert!(!dest.exists() && !part_path(&dest).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn leaves_nothing_when_body_is_cut_short() {
        let (base, _) = serve(|_, _| {
            b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nshort".to_vec()
        });
        let dir = tmp("trunc");
        let dest = dir.join("a.mp4");
        assert!(run(&job(&base, "a", dest.clone())).is_err());
        assert!(!dest.exists() && !part_path(&dest).exists());
        // 直したサーバーでやり直せば保存できる（やり直しても同じ結果）
        let (base2, _) = serve(|_, _| ok(b"complete"));
        assert!(matches!(
            run(&job(&base2, "a", dest.clone())),
            Ok(DownloadOutcome::Saved(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn leftover_part_does_not_block_a_retry() {
        let (base, _) = serve(|_, _| ok(b"fresh"));
        let dir = tmp("stale");
        fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("a.jpg");
        fs::write(part_path(&dest), b"stale garbage that is longer").unwrap();
        run(&job(&base, "a", dest.clone())).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"fresh");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sends_cookie_and_referer_and_does_not_follow_redirects() {
        let (base, seen) = serve(|path, _| {
            if path == "/moved" {
                b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            } else {
                ok(b"x")
            }
        });
        let dir = tmp("headers");
        let mut j = job(&base, "a", dir.join("a.jpg"));
        j.cookies = Some("auth=1; ct0=2".into());
        j.referer = Some("https://x.com/u/status/1".into());
        j.user_agent = Some("Mozilla/5.0 (Sample)".into());
        run(&j).unwrap();
        let head = seen.lock().unwrap()[0].to_lowercase();
        assert!(head.contains("cookie: auth=1; ct0=2"), "{head}");
        assert!(head.contains("user-agent: mozilla/5.0 (sample)"), "{head}");
        assert!(head.contains("referer: https://x.com/u/status/1"), "{head}");

        let moved = job(&base, "moved", dir.join("m.jpg"));
        assert_eq!(run(&moved), Err(DownloadError::Status(302)));
        assert!(!dir.join("m.jpg").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn follows_redirects_only_to_the_allowed_hosts_and_without_the_cookie() {
        let (base, seen) = serve(|path, _| match path {
            "/a" => moved("/b"),
            "/b" => moved("/c"),
            "/loop" => moved("/loop"),
            _ => ok(b"movie"),
        });
        let dir = tmp("redirect");
        let mut j = job(&base, "a", dir.join("a.mp4"));
        j.cookies = Some("auth=1".into());
        j.referer = Some("https://bsky.app/".into());
        j.redirect_hosts = &["127.0.0.1"];
        run(&j).unwrap();
        assert_eq!(fs::read(&j.dest).unwrap(), b"movie");
        {
            let heads = seen.lock().unwrap();
            assert_eq!(heads.len(), 3);
            assert!(heads[0].contains("auth=1"));
            assert!(heads[1..]
                .iter()
                .all(|h| !h.contains("auth=1") && !h.contains("bsky.app")));
        }
        j.dest = dir.join("b.mp4");
        j.url = base.join("loop").unwrap();
        assert_eq!(run(&j), Err(DownloadError::Status(302)));
        fs::remove_dir_all(dir).unwrap();
    }

    fn moved(to: &str) -> Vec<u8> {
        format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .into_bytes()
    }

    #[test]
    fn redirect_targets_outside_the_allowed_hosts_are_refused() {
        let from = Url::parse("https://bsky.social/xrpc/a").unwrap();
        let to = |l: &str| redirect_target(&from, l, &["host.bsky.network"]).map(String::from);
        let good = "https://a.us-east.host.bsky.network/x";
        assert_eq!(to(good).as_deref(), Some(good));
        for bad in [
            "http://a.host.bsky.network/x",
            "https://evilhost.bsky.network/x",
            "https://host.bsky.network.evil.example/x",
            "https://127.0.0.1/x",
            "/same-host",
            "file:///C:/x",
        ] {
            assert_eq!(to(bad), None, "{bad}");
        }
    }

    #[test]
    fn reports_progress_ending_at_the_full_size() {
        let body = vec![7u8; 300_000];
        let (base, _) = serve(move |_, _| ok(&body));
        let dir = tmp("progress");
        let mut events = Vec::new();
        let j = job(&base, "a", dir.join("v.mp4"));
        let out = store(&j, |part| {
            fetch_into(&j, part, &mut |got, total| events.push((got, total)))
        });
        assert!(matches!(out, Ok(DownloadOutcome::Saved(_))));
        assert_eq!(events.last(), Some(&(300_000, Some(300_000))));
        assert!(events.windows(2).all(|w| w[0].0 <= w[1].0));
        fs::remove_dir_all(dir).unwrap();
    }
}
