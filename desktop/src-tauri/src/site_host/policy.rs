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

pub fn classify(site: SiteId, uri: &str) -> LinkTarget {
    let Ok(url) = Url::parse(uri) else {
        return LinkTarget::Block;
    };
    match url.scheme() {
        "about" if uri == "about:blank" => LinkTarget::InColumn,
        "http" | "https" => match url.host_str() {
            Some(host) if in_site(site, host) => LinkTarget::InColumn,
            Some(_) => LinkTarget::External(url),
            None => LinkTarget::Block,
        },
        _ => LinkTarget::Block,
    }
}

/// サイトのホストか、そのサブドメイン
fn in_site(site: SiteId, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    site.navigation_hosts()
        .iter()
        .any(|h| host == *h || host.strip_suffix(h).is_some_and(|rest| rest.ends_with('.')))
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
            assert_eq!(classify(SiteId::X, u), LinkTarget::InColumn, "{u}");
        }
    }

    #[test]
    fn links_outside_the_site_go_to_the_default_browser() {
        assert_eq!(
            classify(SiteId::X, "https://example.com/a"),
            ext("https://example.com/a")
        );
        assert_eq!(
            classify(SiteId::X, "https://t.co/abc"),
            ext("https://t.co/abc")
        );
        // ホスト名の末尾が同じだけの別のサイトは中ではない
        assert_eq!(
            classify(SiteId::X, "https://notx.com/"),
            ext("https://notx.com/")
        );
        assert_eq!(
            classify(SiteId::X, "https://x.com.evil.example/"),
            ext("https://x.com.evil.example/")
        );
        // 別のサイトのカラムでは、X も外
        assert_eq!(
            classify(SiteId::Pommu, "https://x.com/home"),
            ext("https://x.com/home")
        );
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
            assert_eq!(classify(SiteId::X, u), LinkTarget::Block, "{u}");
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
