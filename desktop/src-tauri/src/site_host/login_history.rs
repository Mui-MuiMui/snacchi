//! ログインを終えたら履歴を消す。「戻る」でログイン画面に戻らないようにするため。
//!
//! 決まりは Android の `LoginHistory.kt` と同じ。`adapters/fixtures/login-history.json` で突き合わせる。

use url::Url;
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use windows::core::w;

use super::policy;
use crate::workspace::SiteId;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Login,
    /// ログインの途中で開くことがある、規約などのページ
    Aside,
    Site,
}

fn page(site: SiteId, uri: &str) -> Page {
    // サイトの外にいるのは、ログインの途中だけ（`policy::classify`）
    if policy::in_login_flow(site, Some(uri)) {
        return Page::Login;
    }
    let Ok(url) = Url::parse(uri) else {
        return Page::Site;
    };
    let host = url.host_str().unwrap_or_default();
    let path: Vec<&str> = url.path_segments().into_iter().flatten().collect();
    match (site, host.strip_prefix("www.").unwrap_or(host), &path[..]) {
        (
            SiteId::X,
            "x.com" | "twitter.com",
            ["login", ..]
            | ["i", "flow", "login" | "signup" | "password_reset", ..]
            | ["i", "jf", "onboarding", ..]
            | ["account", "access" | "begin_password_reset", ..],
        ) => Page::Login,
        (SiteId::X, "help.x.com" | "support.x.com" | "legal.x.com", _)
        | (SiteId::X, "x.com", ["tos" | "privacy", ..] | [_, "tos" | "privacy", ..]) => Page::Aside,
        (SiteId::Pommu, "login.dlsite.com", _)
        | (SiteId::Pommu, "dlsite.com", [_, "login", ..]) => Page::Login,
        (SiteId::Pommu, "dlsite.com", _) | (SiteId::Pommu, "ch.dlsite.com", ["static", ..]) => {
            Page::Aside
        }
        (SiteId::Chiact, "chiact.net", ["login" | "signup", ..] | ["link", "callback", ..]) => {
            Page::Login
        }
        (SiteId::Chiact, "contact.chiact.net" | "lp.chiact.net", _)
        | (SiteId::Chiact, "chiact.net", ["terms", ..]) => Page::Aside,
        (SiteId::Mixi2, "mixi.social", ["signin" | "signup", ..]) => Page::Login,
        // 画面を確かめられないので、よくある形で見分ける。違っていれば、何もしないのと同じ
        (
            SiteId::Crepu,
            "crepu.net",
            ["login" | "signin" | "sign_in" | "signup" | "sign_up", ..],
        ) => Page::Login,
        (SiteId::Threads, "threads.com", ["login", ..]) => Page::Login,
        (SiteId::Mixi2 | SiteId::Crepu | SiteId::Threads, _, ["terms" | "privacy", ..]) => {
            Page::Aside
        }
        _ => Page::Site,
    }
}

/// URL でログインの画面を見分けられるサイトか。Bluesky と Misskey は URL を変えずにログインの画面を出し、`Web` はどんなサイトか分からない
fn has_login_pages(site: SiteId) -> bool {
    !matches!(site, SiteId::Bluesky | SiteId::MisskeyIo | SiteId::Web)
}

/// ログインを終えて、サイトの画面に移ったところか。`visited` は、いまのページまでの履歴の URL。
/// 規約などのページは、ログインの途中かもしれないので、終えたことにしない
fn left_login(site: SiteId, visited: &[String]) -> bool {
    has_login_pages(site)
        && visited.last().is_some_and(|u| page(site, u) == Page::Site)
        && visited.iter().any(|u| page(site, u) == Page::Login)
}

/// `Page.getNavigationHistory` の応答から、いまのページまでの URL を取り出す
fn visited(json: &str) -> Option<Vec<String>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let now = usize::try_from(v["currentIndex"].as_u64()?).ok()?;
    let entries = v["entries"].as_array()?.get(..=now)?;
    let url = |e: &serde_json::Value| e["url"].as_str().map(str::to_owned);
    entries.iter().map(url).collect()
}

/// ログインを終えていたら、履歴を消す。WebView2 には履歴を読む口も消す口もないので、DevTools の命令を使う。
/// 消すと `HistoryChanged` が届き、戻るボタンの状態も変わる
pub unsafe fn clear_after_login(site: SiteId, wv: &ICoreWebView2) {
    if !has_login_pages(site) {
        return;
    }
    let target = wv.clone();
    unsafe {
        let _ = wv.CallDevToolsProtocolMethod(
            w!("Page.getNavigationHistory"),
            w!("{}"),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                move |err, json: String| {
                    if err.is_ok() && visited(&json).is_some_and(|v| left_login(site, &v)) {
                        let _ = target.CallDevToolsProtocolMethod(
                            w!("Page.resetNavigationHistory"),
                            w!("{}"),
                            None,
                        );
                    }
                    Ok(())
                },
            )),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn cases(kind: &str) -> Vec<(SiteId, Vec<String>)> {
        let text = include_str!("../../../../adapters/fixtures/login-history.json");
        let mut all: HashMap<String, HashMap<String, Vec<String>>> =
            serde_json::from_str(text).unwrap();
        let site = |name: String| serde_json::from_value(name.into()).unwrap();
        let cases = all.remove(kind).unwrap().into_iter();
        cases.map(|(name, urls)| (site(name), urls)).collect()
    }

    #[test]
    fn only_the_site_page_after_the_login_ends_it() {
        for (site, flow) in cases("logins") {
            for n in 0..=flow.len() {
                assert_eq!(
                    left_login(site, &flow[..n]),
                    n == flow.len(),
                    "{:?}",
                    &flow[..n]
                );
            }
        }
    }

    #[test]
    fn ordinary_pages_keep_their_history() {
        for (site, pages) in cases("ordinary") {
            for n in 0..=pages.len() {
                assert!(!left_login(site, &pages[..n]), "{:?}", &pages[..n]);
            }
        }
    }

    #[test]
    fn pages_ahead_are_not_visited() {
        let json = r#"{"currentIndex":1,"entries":[{"url":"a"},{"url":"b"},{"url":"c"}]}"#;
        assert_eq!(visited(json).unwrap(), ["a", "b"]);
        for broken in [
            "",
            "{}",
            r#"{"currentIndex":3,"entries":[]}"#,
            r#"{"currentIndex":-1,"entries":[]}"#,
        ] {
            assert_eq!(visited(broken), None, "{broken}");
        }
    }
}
