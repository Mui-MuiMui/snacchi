//! リンクの行き先の振り分け（要件 F2-4）。対象サイトの中の移動はカラム内で、外へのリンクは既定のブラウザで開く。

use url::Url;

use crate::workspace::SiteId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// カラムの中で開く
    InColumn,
    /// 既定のブラウザで開く
    External(Url),
    /// どこでも開かない（`javascript:`、`file:`、アプリ独自のスキームなど）
    Block,
}

/// リンクの開き方
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// いまのページから移る
    Here,
    /// 新しいウィンドウで開くように書かれたリンクか、`window.open`
    NewWindow,
}

/// 行き先 URL の振り分け。`current` はカラムが今開いている URL。
///
/// サイトのホストと、ログインの入口（`SiteId::login_entrances`）はカラムの中で開く。
/// 今いる URL がサイトのホストの外なら、ログインの途中とみなしてカラムの中で移動させる。
/// 外のリンクは利用者が押したときだけ既定のブラウザへ回るので、サイトのホストの外にいるのは
/// ログインの入口から出たときだけ。サイトのホストに戻れば、外のリンクはまた既定のブラウザで開く
///
/// `SiteId::Web` にはサイトのホストの決まりがないので、開き方で分ける。いまのページから移るものは、
/// ログインで別のホストへ行くことがあるので、どこへでもカラムの中で移る。
/// 新しいウィンドウで開くものは、いまと同じホストでなければ既定のブラウザで開く
pub fn classify(site: SiteId, current: Option<&str>, uri: &str, opens: Opens) -> LinkTarget {
    let Ok(url) = Url::parse(uri) else {
        return LinkTarget::Block;
    };
    match url.scheme() {
        "about" if uri == "about:blank" => LinkTarget::InColumn,
        "http" | "https" => match url.host_str() {
            Some(host) if site == SiteId::Web => {
                if opens == Opens::Here || same_host(current, host) {
                    LinkTarget::InColumn
                } else {
                    LinkTarget::External(url)
                }
            }
            Some(host) if in_site(site, host) || is_entrance(site, host, url.path()) => {
                LinkTarget::InColumn
            }
            Some(_) if in_login_flow(site, current) => LinkTarget::InColumn,
            Some(_) => LinkTarget::External(url),
            None => LinkTarget::Block,
        },
        _ => LinkTarget::Block,
    }
}

/// 今いる URL と同じホストか、どちらかがもう一方のサブドメインか（`www.` の有無は問わない）
fn same_host(current: Option<&str>, host: &str) -> bool {
    let Some(now) = current.and_then(openable) else {
        return false;
    };
    let bare = |h: &str| h.strip_prefix("www.").unwrap_or(h).to_owned();
    let (now, host) = (bare(now.host_str().unwrap_or_default()), bare(host));
    host_matches(&now, &host) || host_matches(&host, &now)
}

/// 今いる URL が、サイトのホストの外の http(s) ページか
pub(super) fn in_login_flow(site: SiteId, current: Option<&str>) -> bool {
    current
        .and_then(|c| Url::parse(c).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .and_then(|u| u.host_str().map(|h| !in_site(site, h)))
        .unwrap_or(false)
}

fn is_entrance(site: SiteId, host: &str, path: &str) -> bool {
    site.login_entrances()
        .iter()
        .any(|e| host_matches(host, e.host) && path.starts_with(e.path_prefix))
}

/// サイトのホストか、そのサブドメイン（`outside_hosts` は除く）
fn in_site(site: SiteId, host: &str) -> bool {
    let any = |hosts: &[&str]| hosts.iter().any(|h| host_matches(host, h));
    any(site.navigation_hosts()) && !any(site.outside_hosts())
}

fn host_matches(host: &str, base: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == base
        || host
            .strip_suffix(base)
            .is_some_and(|rest| rest.ends_with('.'))
}

/// 同じ URL か。WebView2 は `http://host` を `http://host/` のように整えて知らせてくるので、解釈してから比べる
pub fn same_url(a: &str, b: &str) -> bool {
    matches!((Url::parse(a), Url::parse(b)), (Ok(a), Ok(b)) if a == b)
}

/// `navigate` の `Open { url }` に使える URL か（http と https だけ。行き先のホストは問わない）
pub fn openable(uri: &str) -> Option<Url> {
    Url::parse(uri)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}

/// 次に開くページとして覚えてよい URL か。対象サイトのページだけを覚える。決まりは Android 版の `ColumnHost.kt` と同じ。
/// `SiteId::Web` は、どのサイトのページも覚える
pub fn remembered(site: SiteId, url: &str) -> bool {
    match openable(url) {
        Some(_) if site == SiteId::Web => true,
        Some(u) => {
            u.scheme() == "https" && classify(site, None, url, Opens::Here) == LinkTarget::InColumn
        }
        None => false,
    }
}

/// 1 つの投稿や画像を開いているページか。一覧なら false。決まりは Android 版の `LinkPolicy.kt` と同じ
pub fn is_post_page(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    let path: Vec<&str> = url.path().split('/').filter(|p| !p.is_empty()).collect();
    match (url.host_str().unwrap_or_default(), &path[..]) {
        ("x.com", [_, "status", _, ..])
        | ("bsky.app", ["profile", _, "post", _, ..])
        | ("mixi.social", [_, "posts", _, ..])
        | ("crepu.net", ["post", _, ..])
        | ("misskey.io", ["notes", _, ..])
        | ("www.threads.com", [_, "post", _, ..])
        | ("ch.dlsite.com", ["pommu", "posts", _, ..])
        | ("chiact.net", ["posts", _, ..]) => true,
        ("chiact.net", _) => url.query_pairs().any(|(k, v)| k == "post" && !v.is_empty()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ext(u: &str) -> LinkTarget {
        LinkTarget::External(Url::parse(u).unwrap())
    }

    /// 起動のときに渡された URL を既定のブラウザへ回すと、振り分けるツールがまた snacchi に渡して、繰り返しになる
    #[test]
    fn urls_that_can_be_handed_over_stay_in_the_column() {
        for uri in [
            "https://x.com/i/status/1",
            "https://bsky.app/profile/a/post/1",
            "https://ch.dlsite.com/pommu/posts/1",
            "https://chiact.net/posts/1",
            "https://mixi.social/@a/posts/1",
            "https://crepu.net/post/1",
            "https://misskey.io/notes/a1",
            "https://www.threads.com/@a/post/a1",
        ] {
            let (site, url) = crate::post_link::normalize(uri).unwrap();
            for opens in [Opens::Here, Opens::NewWindow] {
                assert_eq!(
                    classify(site, Some(&url), &url, opens),
                    LinkTarget::InColumn
                );
            }
        }
    }

    #[test]
    fn only_pages_of_the_site_are_remembered() {
        for (site, url, expected) in [
            (SiteId::X, "https://x.com/home", true),
            (SiteId::X, "https://example.com/", false),
            (SiteId::X, "http://x.com/home", false),
            (SiteId::X, "about:blank", false),
            (SiteId::Chiact, "https://chiact.net/posts/1", true),
            (SiteId::Web, "https://example.com/", true),
            (SiteId::Web, "http://example.com/", true),
            (SiteId::Web, "about:blank", false),
        ] {
            assert_eq!(remembered(site, url), expected, "{url}");
        }
    }

    #[test]
    fn post_pages_are_told_from_feeds() {
        for post in [
            "https://x.com/a/status/1",
            "https://bsky.app/profile/a.bsky.social/post/3n5j",
            "https://misskey.io/notes/a1",
            "https://www.threads.com/@a.b/post/a1",
            "https://ch.dlsite.com/pommu/posts/12",
            "https://chiact.net/posts/12",
            "https://chiact.net/home?tab=a&post=12",
        ] {
            assert!(is_post_page(post), "{post}");
        }
        for feed in [
            "https://x.com/home",
            "https://ch.dlsite.com/pommu/",
            "https://ch.dlsite.com/pommu/posts",
            "https://misskey.io/@a",
            "https://www.threads.com/@a.b",
            "https://chiact.net/home",
        ] {
            assert!(!is_post_page(feed), "{feed}");
        }
    }

    #[test]
    fn links_inside_the_site_stay_in_the_column() {
        for u in [
            "https://x.com/home",
            "https://x.com/alice/status/1?s=20",
            "https://mobile.x.com/home",
            "https://twitter.com/alice",
            "https://X.COM/home",
            "about:blank",
        ] {
            assert_eq!(
                classify(SiteId::X, None, u, Opens::Here),
                LinkTarget::InColumn,
                "{u}"
            );
        }
    }

    #[test]
    fn links_outside_the_site_go_to_the_default_browser() {
        assert_eq!(
            classify(SiteId::X, None, "https://example.com/a", Opens::Here),
            ext("https://example.com/a")
        );
        assert_eq!(
            classify(SiteId::X, None, "https://t.co/abc", Opens::Here),
            ext("https://t.co/abc")
        );
        // ホスト名の末尾が同じだけの別のサイトは中ではない
        assert_eq!(
            classify(SiteId::X, None, "https://notx.com/", Opens::Here),
            ext("https://notx.com/")
        );
        assert_eq!(
            classify(SiteId::X, None, "https://x.com.evil.example/", Opens::Here),
            ext("https://x.com.evil.example/")
        );
        // 別のサイトのカラムでは、X も外
        assert_eq!(
            classify(SiteId::Pommu, None, "https://x.com/home", Opens::Here),
            ext("https://x.com/home")
        );
    }

    #[test]
    fn bluesky_sends_links_in_posts_outside_through_its_redirector() {
        let at = Some("https://bsky.app/");
        for opens in [Opens::Here, Opens::NewWindow] {
            let go = "https://go.bsky.app/redirect?u=https%3A%2F%2Fexample.com%2F";
            assert_eq!(classify(SiteId::Bluesky, at, go, opens), ext(go));
            assert_eq!(
                classify(SiteId::Bluesky, at, "https://bsky.app/profile/a", opens),
                LinkTarget::InColumn
            );
        }
    }

    #[test]
    fn threads_opens_only_the_instagram_login_in_the_column() {
        let go = |to: &str| {
            classify(
                SiteId::Threads,
                Some("https://www.threads.com/"),
                to,
                Opens::Here,
            )
        };
        for u in [
            "https://www.instagram.com/threads/sso/?waterfall_id=a",
            "https://www.instagram.com/accounts/login/?next=a",
            "https://www.threads.com/@a/post/a1",
        ] {
            assert_eq!(go(u), LinkTarget::InColumn, "{u}");
        }
        for u in [
            "https://www.instagram.com/sample/",
            "https://www.instagram.com/threads/",
            "https://l.threads.com/?u=https%3A%2F%2Fexample.com%2F",
        ] {
            assert_eq!(go(u), ext(u));
        }
    }

    const CHIACT_HOME: Option<&str> = Some("https://chiact.net/home");

    fn chiact(current: Option<&str>, to: &str) -> LinkTarget {
        classify(SiteId::Chiact, current, to, Opens::Here)
    }

    #[test]
    fn login_entrances_open_in_the_column() {
        for u in [
            "https://accounts.clip-studio.com/authorization?x=1",
            "https://accounts.google.com/o/oauth2/auth",
            "https://x.com/i/oauth2/authorize?client_id=1",
            "https://chiact.net/__/auth/handler",
        ] {
            assert_eq!(chiact(CHIACT_HOME, u), LinkTarget::InColumn, "{u}");
        }
    }

    #[test]
    fn links_in_posts_still_go_to_the_default_browser() {
        for u in [
            "https://x.com/alice/status/1",
            "https://x.com/i/flow/login",
            "https://accounts.example.com/",
            "https://notaccounts.google.com/",
        ] {
            assert_eq!(chiact(CHIACT_HOME, u), ext(u), "{u}");
        }
    }

    #[test]
    fn navigation_inside_the_login_flow_stays_in_the_column() {
        let at_x = Some("https://x.com/i/oauth2/authorize?client_id=1");
        for (cur, to) in [
            (at_x, "https://x.com/i/flow/login"),
            (at_x, "https://api.x.com/1.1/onboarding"),
            (
                Some("https://accounts.google.com/signin"),
                "https://ssl.gstatic.com/a",
            ),
            (
                Some("https://accounts.clip-studio.com/authorization"),
                "https://www.clip-studio.com/terms",
            ),
        ] {
            assert_eq!(chiact(cur, to), LinkTarget::InColumn, "{to}");
        }
    }

    #[test]
    fn coming_back_to_the_site_ends_the_login_flow() {
        assert_eq!(
            chiact(
                Some("https://accounts.google.com/signin"),
                "https://chiact.net/home"
            ),
            LinkTarget::InColumn
        );
        assert_eq!(
            chiact(CHIACT_HOME, "https://x.com/alice"),
            ext("https://x.com/alice")
        );
    }

    #[test]
    fn unusable_current_url_is_not_a_login_flow() {
        for cur in [None, Some("about:blank"), Some("not a url")] {
            assert_eq!(
                chiact(cur, "https://example.com/"),
                ext("https://example.com/")
            );
        }
    }

    #[test]
    fn a_web_column_sends_only_new_windows_of_other_hosts_outside() {
        let at = Some("https://www.example.com/home");
        let web = |cur, to, opens| classify(SiteId::Web, cur, to, opens);
        for u in [
            "https://example.com/a",
            "https://id.example.com/login",
            "https://example.com./a",
        ] {
            assert_eq!(web(at, u, Opens::Here), LinkTarget::InColumn, "{u}");
        }
        for u in ["https://example.com/a", "https://id.example.com/login"] {
            assert_eq!(web(at, u, Opens::NewWindow), LinkTarget::InColumn, "{u}");
        }
        for u in ["https://other.example/", "https://notexample.com/"] {
            assert_eq!(web(at, u, Opens::Here), LinkTarget::InColumn, "{u}");
            assert_eq!(web(at, u, Opens::NewWindow), ext(u), "{u}");
        }
        assert_eq!(
            web(None, "https://example.com/", Opens::NewWindow),
            ext("https://example.com/")
        );
        for u in [
            "javascript:alert(1)",
            "file:///C:/x",
            "intent://a#Intent;end",
        ] {
            assert_eq!(web(at, u, Opens::Here), LinkTarget::Block, "{u}");
        }
    }

    #[test]
    fn other_schemes_are_blocked() {
        for u in [
            "javascript:alert(1)",
            "file:///C:/Windows/win.ini",
            "mailto:a@example.com",
            "ms-settings:network",
            "data:text/html,hi",
            "about:config",
            "not a url",
            "",
        ] {
            assert_eq!(
                classify(SiteId::X, None, u, Opens::Here),
                LinkTarget::Block,
                "{u}"
            );
        }
    }

    #[test]
    fn same_url_ignores_how_the_url_was_written() {
        assert!(same_url(
            "http://127.0.0.1:18765",
            "http://127.0.0.1:18765/"
        ));
        assert!(same_url("https://X.com/home", "https://x.com/home"));
        assert!(!same_url("https://x.com/home", "https://x.com/home2"));
        assert!(!same_url("not a url", "not a url"));
    }

    #[test]
    fn open_accepts_http_and_https_only() {
        assert!(openable("https://x.com/home").is_some());
        assert!(openable("http://localhost:8080/a").is_some());
        assert!(openable("javascript:alert(1)").is_none());
        assert!(openable("file:///C:/x").is_none());
        assert!(openable("https://").is_none());
    }
}
