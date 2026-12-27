//! HLS（`.m3u8`）で配られる動画の保存（mixi2）。断片（MPEG-TS）を順に取ってつなぎ、mp4 に詰め替える。
//! 読むのは、断片が並ぶだけの単純なプレイリスト。決まりは Android 版（`Hls.kt`）と同じで、
//! `adapters/fixtures/hls-cases.json` で突き合わせる。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use url::Url;

use super::download::{self, DownloadError, DownloadJob};
use super::remux::ts_to_mp4;
use crate::lang::tr;

const MAX_SEGMENTS: usize = 2000;
const MAX_PLAYLIST_BYTES: u64 = 1024 * 1024;
/// メモリに置いて詰め替えるので、上限を付ける
const MAX_VIDEO_BYTES: usize = 1024 * 1024 * 1024;
/// 断片を並べるだけでは再生できないもの
const UNSUPPORTED: &[&str] = &[
    "#EXT-X-STREAM-INF",
    "#EXT-X-KEY",
    "#EXT-X-MAP",
    "#EXT-X-BYTERANGE",
];

pub fn is_playlist(url: &Url) -> bool {
    url.path().ends_with(".m3u8")
}

/// 断片の URL。プレイリストと同じホストの https だけ。扱えない形なら `None`
fn segments(playlist: &Url, text: &str) -> Option<Vec<Url>> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let whole = lines.first() == Some(&"#EXTM3U") && lines.contains(&"#EXT-X-ENDLIST");
    let unsupported = |l: &&str| UNSUPPORTED.iter().any(|tag| l.starts_with(tag));
    if !whole || lines.iter().any(unsupported) {
        return None;
    }
    let urls = lines
        .iter()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let url = playlist.join(l).ok()?;
            let same = url.scheme() == playlist.scheme()
                && url.host_str() == playlist.host_str()
                && url.port() == playlist.port();
            same.then_some(url)
        })
        .collect::<Option<Vec<_>>>()?;
    (1..=MAX_SEGMENTS).contains(&urls.len()).then_some(urls)
}

/// 途中のファイル。どう終わっても消す
struct Temp(PathBuf);

impl Temp {
    fn beside(part: &Path, suffix: &str) -> Self {
        let mut name = part.as_os_str().to_owned();
        name.push(suffix);
        Self(name.into())
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// `job.url` のプレイリストの動画を、1 本の mp4 にして `part` に書く。全体の大きさは、取り終えるまで分からない
pub fn fetch_into(
    job: &DownloadJob,
    part: &Path,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<(), DownloadError> {
    let io = |e: io::Error| DownloadError::Io(e.to_string());
    let piece = Temp::beside(part, ".piece");
    download::fetch_into(job, &piece.0, &mut |_, _| {})?;
    if fs::metadata(&piece.0).map_err(io)?.len() > MAX_PLAYLIST_BYTES {
        return Err(DownloadError::Remux(
            tr("プレイリストが大きすぎます", "the playlist is too large").into(),
        ));
    }
    let text = fs::read_to_string(&piece.0).map_err(io)?;
    let urls = segments(&job.url, &text).ok_or_else(|| {
        DownloadError::Remux(
            tr("対応していない配信形式です", "unsupported streaming format").into(),
        )
    })?;

    let mut ts = Vec::new();
    for url in urls {
        let next = DownloadJob { url, ..job.clone() };
        let done = ts.len() as u64;
        download::fetch_into(&next, &piece.0, &mut |got, _| on_progress(done + got, None))?;
        ts.extend(fs::read(&piece.0).map_err(io)?);
        if ts.len() > MAX_VIDEO_BYTES {
            return Err(DownloadError::Remux(tr("大きすぎます", "too large").into()));
        }
    }
    let mp4 = ts_to_mp4(&ts).map_err(|e| DownloadError::Remux(e.into()))?;
    fs::write(part, mp4).map_err(io)?;
    let done = ts.len() as u64;
    on_progress(done, Some(done));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        url: Url,
        playlist: String,
        segments: Option<Vec<Url>>,
    }

    #[test]
    fn shared_cases() {
        let json = include_str!("../../../../adapters/fixtures/hls-cases.json");
        let cases: Vec<Case> = serde_json::from_str(json).unwrap();
        assert!(!cases.is_empty());
        for c in cases {
            assert_eq!(segments(&c.url, &c.playlist), c.segments, "{}", c.name);
        }
    }
}
