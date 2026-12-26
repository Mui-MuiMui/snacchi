//! カラムの追加で入れた URL の読み取り。決まりは Android 版（`WebAddress.kt`）と同じで、
//! `adapters/fixtures/web-addresses.json` で突き合わせる。

use serde::Serialize;
use ts_rs::TS;
use url::Url;

use crate::post_link;
use crate::workspace::SiteId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum WebAddress {
    /// 対応サイトの外のページ
    Web {
        url: String,
        host: String,
    },
    /// 対応サイトのページ。そのサイトのカラムとして追加する
    Supported {
        site: SiteId,
        url: String,
    },
    Invalid,
}

/// `https://` は省ける。`http://` は https にそろえる。ほかのスキームと、URL に見えないものは受け取らない
pub fn parse(text: &str) -> WebAddress {
    let Some(url) = normalize(text.trim()) else {
        return WebAddress::Invalid;
    };
    if let Some((site, url)) = post_link::normalize(url.as_str()) {
        return WebAddress::Supported { site, url };
    }
    WebAddress::Web {
        host: url.host_str().unwrap_or_default().to_string(),
        url: url.into(),
    }
}

fn normalize(text: &str) -> Option<Url> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let rest = match text.split_once("://") {
        Some((scheme, rest)) if ["http", "https"].contains(&&*scheme.to_ascii_lowercase()) => rest,
        // 中に別の URL を含むだけのもの（`example.com/?u=https://…`）は、スキームを省いた URL
        Some((before, _)) if !before.contains(['/', '?', '#']) => return None,
        _ => text,
    };
    let url = Url::parse(&format!("https://{rest}")).ok()?;
    let named = url.host_str()?.contains('.') && url.username().is_empty();
    (named && url.password().is_none()).then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        text: String,
        site: Option<SiteId>,
        url: Option<String>,
    }

    #[test]
    fn shared_cases() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../adapters/fixtures/web-addresses.json"
        );
        let cases: Vec<Case> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(!cases.is_empty());
        for c in cases {
            let got = match parse(&c.text) {
                WebAddress::Web { url, .. } => (None, Some(url)),
                WebAddress::Supported { site, url } => (Some(site), Some(url)),
                WebAddress::Invalid => (None, None),
            };
            assert_eq!(got, (c.site, c.url), "{}", c.name);
        }
    }
}
