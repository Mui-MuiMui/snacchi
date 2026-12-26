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

/// 行き先 URL の振り分け。`current` はカラムが今開いている URL。
///
/// サイトのホストと、ログインの入口（`SiteId::login_entrances`）はカラムの中で開く。
/// 今いる URL がサイトのホストの外なら、ログインの途中とみなしてカラムの中で移動させる。
/// 外のリンクは利用者が押したときだけ既定のブラウザへ回るので、サイトのホストの外にいるのは
/// ログインの入口から出たときだけ。サイトのホストに戻れば、外のリンクはまた既定のブラウザで開く
pub fn classify(site: SiteId, current: Option<&str>, uri: &str) -> LinkTarget {
    let Ok(url) = Url::parse(uri) else {
        return LinkTarget::Block;
    };
    match url.scheme() {
        "about" if uri == "about:blank" => LinkTarget::InColumn,
        "http" | "https" => match url.host_str() {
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

/// 今いる URL が、サイトのホストの外の http(s) ページか
fn in_login_flow(site: SiteId, current: Option<&str>) -> bool {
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

/// サイトのホストか、そのサブドメイン
fn in_site(site: SiteId, host: &str) -> bool {
    site.navigation_hosts()
        .iter()
        .any(|h| host_matches(host, h))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ext(u: &str) -> LinkTarget {
        LinkTarget::External(Url::parse(u).unwrap())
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
            assert_eq!(classify(SiteId::X, None, u), LinkTarget::InColumn, "{u}");
        }
    }

    #[test]
    fn links_outside_the_site_go_to_the_default_browser() {
        assert_eq!(
            classify(SiteId::X, None, "https://example.com/a"),
            ext("https://example.com/a")
        );
        assert_eq!(
            classify(SiteId::X, None, "https://t.co/abc"),
            ext("https://t.co/abc")
        );
        // ホスト名の末尾が同じだけの別のサイトは中ではない
        assert_eq!(
            classify(SiteId::X, None, "https://notx.com/"),
            ext("https://notx.com/")
        );
        assert_eq!(
            classify(SiteId::X, None, "https://x.com.evil.example/"),
            ext("https://x.com.evil.example/")
        );
        // 別のサイトのカラムでは、X も外
        assert_eq!(
            classify(SiteId::Pommu, None, "https://x.com/home"),
            ext("https://x.com/home")
        );
    }

    const CHIACT_HOME: Option<&str> = Some("https://chiact.net/home");

    fn chiact(current: Option<&str>, to: &str) -> LinkTarget {
        classify(SiteId::Chiact, current, to)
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
            assert_eq!(classify(SiteId::X, None, u), LinkTarget::Block, "{u}");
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
