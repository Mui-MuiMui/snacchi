//! 起動のときに渡された URL（`snacchi.exe <URL>`）。引数は外から来る値なので、対応サイトの http(s) の URL だけを使う。

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

use crate::ipc::event;
use crate::{post_link, tray};

/// 枠の UI が取りに来るまで持っておく。起動した直後は、まだ聞いていないため
#[derive(Default)]
pub struct Pending(Mutex<VecDeque<String>>);

impl Pending {
    pub fn new(request: String) -> Self {
        let pending = Self::default();
        pending.push(request);
        pending
    }

    fn push(&self, request: String) {
        if let Ok(mut queue) = self.0.lock() {
            queue.extend(Some(request).filter(|r| !r.is_empty()));
        }
    }

    /// 渡された順に 1 つ
    pub fn take(&self) -> Option<String> {
        self.0.lock().ok()?.pop_front()
    }
}

fn is_http(arg: &str) -> bool {
    let scheme = arg.split_once("://").map(|(s, _)| s.to_ascii_lowercase());
    matches!(scheme.as_deref(), Some("http" | "https"))
}

/// 引数のうち、使うもの。URL を振り分けるツールは最後に付けるので、最後の URL を選ぶ。
/// URL がなければ、使えないことを知らせるために最後の引数を返す。引数がなければ空
pub fn pick(args: impl Iterator<Item = String>) -> String {
    let args: Vec<String> = args.collect();
    let url = args.iter().rfind(|a| is_http(a));
    url.or(args.last()).cloned().unwrap_or_default()
}

/// 2 つ目に起動したものから受け取った。ウィンドウを開き、URL があれば枠の UI に取りに来てもらう
pub fn request(app: &AppHandle, request: String) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        tray::open_window(&handle);
        handle.state::<Pending>().push(request);
        let _ = handle.emit(event::LAUNCH_URL, ());
    });
}

/// 開ける URL か。文の中から探す「コピーした URL を開く」と違い、全体が URL でなければ受け取らない
pub fn supported(request: &str) -> Option<(crate::workspace::SiteId, String)> {
    post_link::normalize(request).filter(|_| is_http(request))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::SiteId;

    fn picked(args: &[&str]) -> String {
        pick(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn urls_handed_over_together_are_all_kept() {
        let pending = Pending::new("a".into());
        pending.push(String::new());
        pending.push("b".into());
        assert_eq!(pending.take().as_deref(), Some("a"));
        assert_eq!(pending.take().as_deref(), Some("b"));
        assert_eq!(pending.take(), None);
    }

    #[test]
    fn the_last_url_is_used_and_other_arguments_are_not() {
        assert_eq!(picked(&[]), "");
        assert_eq!(picked(&["https://x.com/a"]), "https://x.com/a");
        assert_eq!(picked(&["--flag", "HTTPS://x.com/a"]), "HTTPS://x.com/a");
        assert_eq!(
            picked(&["https://x.com/a", "https://x.com/b"]),
            "https://x.com/b"
        );
        assert_eq!(picked(&["C:\\a.html"]), "C:\\a.html");
    }

    #[test]
    fn only_http_urls_of_supported_sites_are_opened() {
        assert_eq!(
            supported("https://twitter.com/a/status/1?s=20"),
            Some((SiteId::X, "https://x.com/a/status/1".into()))
        );
        assert_eq!(
            supported("http://ch.dlsite.com/pommu/posts/1").map(|(s, _)| s),
            Some(SiteId::Pommu)
        );
        for bad in [
            "…",
            "--help",
            "x.com/a",
            "C:\\Users\\a\\x.com",
            "file:///C:/x.com/a",
            "javascript:location='https://x.com/a'",
            "https://example.com/?u=https://x.com/a",
            "https://x.com@example.com/a",
            "https://x.com.example.com/a",
            "https://example.com/",
            "見て https://x.com/a",
        ] {
            assert_eq!(supported(bad), None, "{bad}");
        }
    }
}
