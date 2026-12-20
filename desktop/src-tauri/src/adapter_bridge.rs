//! アダプタが返した JSON の検査（architecture.md §3「アプリ側での検査」）。
//!
//! アダプタはサイトのページの中で動くので、返ってきた値は信用しない。
//! ここは文字列から型への変換と検査だけをして、WebView は呼ばない（呼ぶ側は site_host）。

use serde::Deserialize;
use url::Url;

use crate::workspace::SiteId;

const MAX_ID_LEN: usize = 128;
const MAX_EXT_LEN: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaRef {
    pub kind: MediaKind,
    pub index: usize,
    pub media_id: Option<String>,
    pub url: Url,
    pub ext: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostRef {
    pub site: SiteId,
    pub post_id: String,
    pub account: String,
    pub url: Url,
    pub media: Vec<MediaRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailReason {
    NoPost,
    UnsupportedPage,
    DataMissing,
    /// アダプタが注入されていない、または約束のバージョンが違う（アプリ側の呼び出しが返す）
    AdapterMissing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    Found { post: PostRef, hit: Option<usize> },
    NotFound(FailReason),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BridgeError {
    #[error("アダプタの返した JSON を読めません: {0}")]
    Malformed(String),
    #[error("カラムのサイトと違う投稿です")]
    SiteMismatch,
    #[error("{field} に使えない文字があります")]
    BadId { field: &'static str },
    #[error("{field} の URL が不正です")]
    BadUrl { field: &'static str },
    #[error("{host} は許可されていないホストです")]
    HostNotAllowed { host: String },
    #[error("メディアの index が並び順と合いません")]
    BadMediaIndex,
    #[error("拡張子が不正です")]
    BadExt,
    #[error("hit が範囲外です")]
    HitOutOfRange,
}

impl BridgeError {
    /// 見本データ（`adapters/fixtures/resolve/reject-cases.json`）で期待するエラーを指す名前
    pub fn code(&self) -> &'static str {
        match self {
            Self::Malformed(_) => "malformed",
            Self::SiteMismatch => "site_mismatch",
            Self::BadId { .. } => "bad_id",
            Self::BadUrl { .. } => "bad_url",
            Self::HostNotAllowed { .. } => "host_not_allowed",
            Self::BadMediaIndex => "bad_media_index",
            Self::BadExt => "bad_ext",
            Self::HitOutOfRange => "hit_out_of_range",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOk {
    #[allow(dead_code)]
    ok: bool,
    post: RawPost,
    hit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFail {
    #[allow(dead_code)]
    ok: bool,
    reason: FailReason,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawPost {
    site: SiteId,
    post_id: String,
    account: String,
    url: String,
    media: Vec<RawMedia>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawMedia {
    kind: RawKind,
    index: usize,
    media_id: Option<String>,
    url: String,
    ext: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawKind {
    Image,
    Video,
}

/// `resolveAt` の結果を検査して型にする。`expected` はそのカラムのサイト
pub fn parse_resolve(expected: SiteId, json: &str) -> Result<Resolved, BridgeError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| BridgeError::Malformed(e.to_string()))?;
    let ok = value
        .get("ok")
        .and_then(|v| v.as_bool())
        .ok_or_else(|| BridgeError::Malformed("ok が真偽値ではありません".into()))?;

    if !ok {
        let raw: RawFail = from_value(value)?;
        return Ok(Resolved::NotFound(raw.reason));
    }
    let raw: RawOk = from_value(value)?;
    let post = check_post(expected, raw.post)?;
    if let Some(hit) = raw.hit {
        if hit >= post.media.len() {
            return Err(BridgeError::HitOutOfRange);
        }
    }
    Ok(Resolved::Found { post, hit: raw.hit })
}

fn from_value<T: for<'de> Deserialize<'de>>(v: serde_json::Value) -> Result<T, BridgeError> {
    serde_json::from_value(v).map_err(|e| BridgeError::Malformed(e.to_string()))
}

fn check_post(expected: SiteId, raw: RawPost) -> Result<PostRef, BridgeError> {
    if raw.site != expected {
        return Err(BridgeError::SiteMismatch);
    }
    check_id("postId", &raw.post_id)?;
    check_id("account", &raw.account)?;
    let url = check_url("url", &raw.url, expected.post_hosts())?;

    let mut media = Vec::with_capacity(raw.media.len());
    for (i, m) in raw.media.into_iter().enumerate() {
        if m.index != i {
            return Err(BridgeError::BadMediaIndex);
        }
        if let Some(id) = &m.media_id {
            check_id("mediaId", id)?;
        }
        let url = check_url("media.url", &m.url, expected.media_hosts())?;
        let kind = match m.kind {
            RawKind::Image => {
                let ok = (1..=MAX_EXT_LEN).contains(&m.ext.len())
                    && m.ext
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
                if !ok {
                    return Err(BridgeError::BadExt);
                }
                MediaKind::Image
            }
            RawKind::Video => {
                if m.ext != "mp4" {
                    return Err(BridgeError::BadExt);
                }
                MediaKind::Video
            }
        };
        media.push(MediaRef {
            kind,
            index: i,
            media_id: m.media_id,
            url,
            ext: m.ext,
        });
    }
    Ok(PostRef {
        site: raw.site,
        post_id: raw.post_id,
        account: raw.account,
        url,
        media,
    })
}

/// ファイル名に使うので `[A-Za-z0-9_-]` だけ
fn check_id(field: &'static str, s: &str) -> Result<(), BridgeError> {
    let ok = !s.is_empty()
        && s.len() <= MAX_ID_LEN
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if ok {
        Ok(())
    } else {
        Err(BridgeError::BadId { field })
    }
}

fn check_url(field: &'static str, s: &str, hosts: &[&str]) -> Result<Url, BridgeError> {
    let url = Url::parse(s).map_err(|_| BridgeError::BadUrl { field })?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err(BridgeError::BadUrl { field });
    }
    let host = url.host_str().ok_or(BridgeError::BadUrl { field })?;
    if !hosts.contains(&host) {
        return Err(BridgeError::HostNotAllowed {
            host: host.to_string(),
        });
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn good() -> Value {
        json!({
            "ok": true,
            "post": {
                "site": "x", "postId": "100", "account": "alice",
                "url": "https://x.com/alice/status/100",
                "media": [
                    {"kind":"image","index":0,"mediaId":"AbC_-1","url":"https://pbs.twimg.com/media/AbC_-1?format=jpg&name=orig","ext":"jpg"},
                    {"kind":"video","index":1,"mediaId":null,"url":"https://video.twimg.com/v.mp4","ext":"mp4"}
                ]
            },
            "hit": 1
        })
    }

    fn parse(v: &Value) -> Result<Resolved, BridgeError> {
        parse_resolve(SiteId::X, &v.to_string())
    }

    fn code(v: &Value) -> &'static str {
        parse(v).unwrap_err().code()
    }

    #[test]
    fn accepts_a_valid_post() {
        match parse(&good()).unwrap() {
            Resolved::Found { post, hit } => {
                assert_eq!(hit, Some(1));
                assert_eq!(post.media.len(), 2);
                assert_eq!(post.media[1].kind, MediaKind::Video);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn failures_pass_through_as_reasons() {
        let r = parse_resolve(SiteId::X, r#"{"ok":false,"reason":"adapter_missing"}"#).unwrap();
        assert_eq!(r, Resolved::NotFound(FailReason::AdapterMissing));
    }

    #[test]
    fn rejects_unknown_fields_and_bad_shapes() {
        let mut v = good();
        v["extra"] = json!(1);
        assert_eq!(code(&v), "malformed");
        let mut v = good();
        v["post"]["postId"] = json!(100);
        assert_eq!(code(&v), "malformed");
        assert_eq!(
            parse_resolve(SiteId::X, "not json").unwrap_err().code(),
            "malformed"
        );
        assert_eq!(
            parse_resolve(SiteId::X, r#"{"ok":"yes"}"#)
                .unwrap_err()
                .code(),
            "malformed"
        );
        assert_eq!(
            parse_resolve(SiteId::X, r#"{"ok":false,"reason":"boom"}"#)
                .unwrap_err()
                .code(),
            "malformed"
        );
    }

    #[test]
    fn rejects_wrong_site() {
        assert_eq!(
            parse_resolve(SiteId::Pommu, &good().to_string()).unwrap_err(),
            BridgeError::SiteMismatch
        );
    }

    #[test]
    fn rejects_bad_ids() {
        for bad in ["", "a b", "../x", "a.b", "名前"] {
            let mut v = good();
            v["post"]["account"] = json!(bad);
            assert_eq!(code(&v), "bad_id", "{bad:?}");
        }
        let mut v = good();
        v["post"]["media"][0]["mediaId"] = json!("a/b");
        assert_eq!(code(&v), "bad_id");
    }

    #[test]
    fn rejects_bad_urls_and_hosts() {
        let cases = [
            ("https://evil.example/a", "host_not_allowed"),
            ("https://x.com.evil.example/a", "host_not_allowed"),
            ("https://sub.x.com/a", "host_not_allowed"),
            ("http://x.com/a", "bad_url"),
            ("https://user:pw@x.com/a", "bad_url"),
            ("https://x.com:8443/a", "bad_url"),
            ("javascript:alert(1)", "bad_url"),
            ("not a url", "bad_url"),
        ];
        for (url, want) in cases {
            let mut v = good();
            v["post"]["url"] = json!(url);
            assert_eq!(code(&v), want, "{url}");
        }
        // メディアはメディア用のホストだけ。投稿のホストは通らない
        let mut v = good();
        v["post"]["media"][0]["url"] = json!("https://x.com/a.jpg");
        assert_eq!(code(&v), "host_not_allowed");
    }

    #[test]
    fn rejects_bad_media_fields() {
        let mut v = good();
        v["post"]["media"][1]["index"] = json!(5);
        assert_eq!(code(&v), "bad_media_index");
        let mut v = good();
        v["post"]["media"][0]["ext"] = json!("JPG");
        assert_eq!(code(&v), "bad_ext");
        let mut v = good();
        v["post"]["media"][1]["ext"] = json!("webm");
        assert_eq!(code(&v), "bad_ext");
        let mut v = good();
        v["hit"] = json!(2);
        assert_eq!(code(&v), "hit_out_of_range");
        let mut v = good();
        v["hit"] = Value::Null;
        assert!(matches!(parse(&v), Ok(Resolved::Found { hit: None, .. })));
    }
}
