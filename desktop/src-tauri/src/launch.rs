//! 起動のときに渡された URL（`snacchi.exe [--column <ID>] <URL>`）。引数は外から来る値なので、
//! 対応サイトの http(s) の URL と、カラムの ID の形をしたものだけを使う。
//!
//! 利用者がほかのツールに書いておくものなので、書き方の意味は変えない。

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

use crate::ipc::event;
use crate::workspace::{ColumnId, SiteId};
use crate::{post_link, tray};

/// 起動のときに頼まれたこと
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    /// 開くカラム。指定がなければ `None`。指定はあるが ID の形でなければ、空の ID
    pub column: Option<ColumnId>,
    /// 開くもの。URL とは限らない。なければ空
    pub url: String,
}

impl Request {
    /// 動いているほうへ渡す 1 つの文。指定がなければ URL だけ
    pub fn to_text(&self) -> String {
        match &self.column {
            Some(ColumnId(id)) => format!("{id}\n{}", self.url),
            None => self.url.clone(),
        }
    }

    pub fn from_text(text: String) -> Self {
        match text.split_once('\n') {
            Some((id, url)) if id.is_empty() || is_id(id) => Self {
                column: Some(ColumnId(id.into())),
                url: url.into(),
            },
            _ => Self {
                column: None,
                url: text,
            },
        }
    }
}

fn is_id(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric())
}

/// 枠の UI が取りに来るまで持っておく。起動した直後は、まだ聞いていないため
#[derive(Default)]
pub struct Pending(Mutex<VecDeque<Request>>);

impl Pending {
    pub fn new(request: Request) -> Self {
        let pending = Self::default();
        pending.push(request);
        pending
    }

    fn push(&self, request: Request) {
        if let Ok(mut queue) = self.0.lock() {
            queue.extend(Some(request).filter(|r| !r.url.is_empty()));
        }
    }

    /// 渡された順に 1 つ
    pub fn take(&self) -> Option<Request> {
        self.0.lock().ok()?.pop_front()
    }
}

fn is_http(arg: &str) -> bool {
    let scheme = arg.split_once("://").map(|(s, _)| s.to_ascii_lowercase());
    matches!(scheme.as_deref(), Some("http" | "https"))
}

/// 引数のうち、使うもの。URL を振り分けるツールは最後に付けるので、最後の URL を選ぶ。
/// URL がなければ、使えないことを知らせるために最後の引数を返す。引数がなければ空。
/// カラムは `--column c2` か `--column=c2`。設定でコピーした `--column c2` を、ID の場所に貼ったり、
/// 1 つの引数として渡したりしても読み取る
pub fn pick(args: impl Iterator<Item = String>) -> Request {
    const COLUMN: &str = "--column";
    let mut column = None;
    let mut rest = vec![];
    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        let id = match arg.strip_prefix(COLUMN) {
            // 値を忘れて URL が続いていれば、URL は URL として使う
            Some("") => args
                .next_if(|a| !is_http(a) && !a.starts_with(COLUMN))
                .unwrap_or_default(),
            Some(value) if value.starts_with(['=', ' ']) => value[1..].into(),
            _ => {
                rest.push(arg);
                continue;
            }
        };
        let id = id.trim().to_ascii_lowercase();
        column = Some(ColumnId(if is_id(&id) { id } else { String::new() }));
    }
    let url = rest.iter().rfind(|a| is_http(a));
    let url = url.or(rest.last()).cloned().unwrap_or_default();
    Request { column, url }
}

/// 2 つ目に起動したものから受け取った。ウィンドウを開き、URL があれば枠の UI に取りに来てもらう
pub fn request(app: &AppHandle, request: Request) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        tray::open_window(&handle);
        handle.state::<Pending>().push(request);
        let _ = handle.emit(event::LAUNCH_URL, ());
    });
}

/// 開ける URL か。文の中から探す「コピーした URL を開く」と違い、全体が URL でなければ受け取らない
pub fn supported(request: &str) -> Option<(SiteId, String)> {
    post_link::normalize(request).filter(|_| is_http(request))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(args: &[&str]) -> Request {
        pick(args.iter().map(|a| a.to_string()))
    }

    fn picked(args: &[&str]) -> String {
        asked(args).url
    }

    fn to(column: Option<&str>, url: &str) -> Request {
        Request {
            column: column.map(|c| ColumnId(c.into())),
            url: url.into(),
        }
    }

    #[test]
    fn a_column_can_be_named_before_or_after_the_url() {
        let url = "https://x.com/a";
        for args in [
            &["--column", "c2", url][..],
            &["--column=c2", url],
            &[url, "--column", "C2"],
            &["--column", "--column", "c2", url],
            &["--column c2", url],
        ] {
            assert_eq!(asked(args), to(Some("c2"), url), "{args:?}");
        }
        assert_eq!(asked(&[url]), to(None, url));
        // 指定を間違えたときは、指定がなかったことにしない
        for args in [
            &["--column", url][..],
            &["--column=", url],
            &["--column", "c 2", url],
        ] {
            assert_eq!(asked(args), to(Some(""), url), "{args:?}");
        }
        assert_eq!(asked(&["--column", "c2"]).url, "");
    }

    #[test]
    fn a_request_survives_being_handed_over() {
        for request in [
            to(None, ""),
            to(None, "https://x.com/a"),
            to(Some("c2"), "https://x.com/a"),
            to(Some(""), "https://x.com/a"),
            to(None, "https://x.com/a\nb"),
        ] {
            assert_eq!(Request::from_text(request.to_text()), request);
        }
    }

    #[test]
    fn urls_handed_over_together_are_all_kept() {
        let pending = Pending::new(to(None, "a"));
        pending.push(Request::default());
        pending.push(to(Some("c2"), "b"));
        assert_eq!(pending.take(), Some(to(None, "a")));
        assert_eq!(pending.take(), Some(to(Some("c2"), "b")));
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
