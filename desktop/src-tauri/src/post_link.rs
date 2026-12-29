//! コピーした文から、対象サイトの URL を読み取る。決まりは Android 版（`PostLink.kt`）と同じで、
//! `adapters/fixtures/post-links.json` で突き合わせる。

use url::Url;

use crate::workspace::SiteId;

/// 落とす追跡用のパラメータ。`utm_` で始まるものも落とす
const TRACKING: &[&str] = &["fbclid", "gclid", "ref_src", "ref_url"];
/// サイトの共有で付くもの
fn share_tracking(site: SiteId) -> &'static [&'static str] {
    match site {
        SiteId::X => &["s", "t"],
        SiteId::Threads => &["xmt", "slof", "igshid", "hwta"],
        _ => &[],
    }
}
/// URL の終わりとみなす文字。空白のほか、文の中に書かれた URL を囲むもの
const STOP: &[char] = &[
    '<', '>', '"', '「', '」', '『', '』', '（', '）', '【', '】', '、', '。',
];
const TRAILING: &[char] = &['.', ',', '!', '?', ')', ']', '}', '\'', ';', ':'];

/// `text` の中で最初の、対象サイトの URL。追跡用のパラメータを落とし、https にそろえる
pub fn find(text: &str) -> Option<(SiteId, String)> {
    text.split(|c: char| c.is_whitespace() || STOP.contains(&c))
        .filter_map(|word| {
            // 「見て→https://…」のように、前に文字がくっついていてもよい
            let at = [word.find("https://"), word.find("http://")]
                .into_iter()
                .flatten()
                .min()?;
            normalize(word[at..].trim_end_matches(TRAILING))
        })
        .next()
}

pub(crate) fn normalize(raw: &str) -> Option<(SiteId, String)> {
    let url = Url::parse(raw).ok()?;
    if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return None;
    }
    let host = url.host_str()?;
    let path = url.path();
    let (site, base) = match host {
        "x.com" | "www.x.com" | "mobile.x.com" | "twitter.com" | "www.twitter.com"
        | "mobile.twitter.com" => (SiteId::X, "https://x.com"),
        "bsky.app" | "www.bsky.app" => (SiteId::Bluesky, "https://bsky.app"),
        "chiact.net" | "www.chiact.net" => (SiteId::Chiact, "https://chiact.net"),
        "mixi.social" | "www.mixi.social" => (SiteId::Mixi2, "https://mixi.social"),
        "crepu.net" | "www.crepu.net" => (SiteId::Crepu, "https://crepu.net"),
        "misskey.io" | "www.misskey.io" => (SiteId::MisskeyIo, "https://misskey.io"),
        "threads.com" | "www.threads.com" | "threads.net" | "www.threads.net" => {
            (SiteId::Threads, "https://www.threads.com")
        }
        "ch.dlsite.com" if path == "/pommu" || path.starts_with("/pommu/") => {
            (SiteId::Pommu, "https://ch.dlsite.com")
        }
        _ => return None,
    };
    let query: Vec<&str> = url
        .query()
        .unwrap_or("")
        .split('&')
        .filter(|p| {
            let key = p.split('=').next().unwrap_or("");
            !p.is_empty()
                && !key.starts_with("utm_")
                && !TRACKING.contains(&key)
                && !share_tracking(site).contains(&key)
        })
        .collect();
    let mut out = format!("{base}{path}");
    if !query.is_empty() {
        out.push('?');
        out.push_str(&query.join("&"));
    }
    Some((site, out))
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
            "/../../adapters/fixtures/post-links.json"
        );
        let cases: Vec<Case> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(!cases.is_empty());
        for c in cases {
            assert_eq!(find(&c.text), c.site.zip(c.url), "{}", c.name);
        }
    }
}
