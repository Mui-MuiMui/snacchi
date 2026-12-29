//! アダプタが返した JSON の検査（architecture.md §3「アプリ側での検査」）。
//!
//! アダプタはサイトのページの中で動くので、返ってきた値は信用しない。
//! ここは文字列から型への変換と検査だけをして、WebView は呼ばない（呼ぶ側は site_host）。

use serde::Deserialize;
use url::Url;

use crate::ipc::HomeList;
use crate::lang::tr;
use crate::workspace::SiteId;

const MAX_ID_LEN: usize = 128;
const MAX_HANDLE_LEN: usize = 253;
/// 受け取る本文の長さ。一覧に出すのは書き出しだけ
const MAX_TEXT: usize = 2000;
/// 画像として保存してよい拡張子。中身はページが決めるので、実行できるファイルの名前で保存させない
const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "avif"];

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
    /// `url` がエラーのときに取る先
    pub fallback_url: Option<Url>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostRef {
    pub site: SiteId,
    pub post_id: String,
    pub account: String,
    /// 分からないことがある（くるっぷの一覧）
    pub url: Option<Url>,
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
    #[error("{}", tr!("アダプタの返した JSON を読めません: {0}", "Couldn’t read the adapter’s JSON: {0}", .0))]
    Malformed(String),
    #[error(
        "{}",
        tr("カラムのサイトと違う投稿です", "The post is from a different site")
    )]
    SiteMismatch,
    #[error("{}", tr!("{0} に使えない文字があります", "{0} contains invalid characters", .field))]
    BadId { field: &'static str },
    #[error("{}", tr!("{0} の URL が不正です", "{0} has an invalid URL", .field))]
    BadUrl { field: &'static str },
    #[error("{}", tr!("{0} は許可されていないホストです", "{0} is not an allowed host", .host))]
    HostNotAllowed { host: String },
    #[error(
        "{}",
        tr(
            "メディアの index が並び順と合いません",
            "Media indexes are out of order"
        )
    )]
    BadMediaIndex,
    #[error("{}", tr("拡張子が不正です", "Invalid file extension"))]
    BadExt,
    #[error("{}", tr("hit が範囲外です", "hit is out of range"))]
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
    url: Option<String>,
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
    #[serde(default)]
    fallback_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawKind {
    Image,
    Video,
}

/// 1 つのメッセージで動かせる幅。ホイールの 1 目盛りは 100 前後
const MAX_SCROLL_DX: f64 = 2000.0;

/// ページから届いたメッセージ（`protocol.ts` の `ScrollColumns`）を読む。サイトのスクリプトも送れるので、
/// 受け付けるのは「カラムを横に動かす幅」だけにする
pub fn parse_scroll(json: &str) -> Option<f64> {
    #[derive(Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
    enum Message {
        ScrollColumns { dx: f64 },
    }
    let Message::ScrollColumns { dx } = serde_json::from_str(json).ok()?;
    (dx.is_finite() && dx != 0.0).then(|| dx.clamp(-MAX_SCROLL_DX, MAX_SCROLL_DX))
}

/// ほかのカラムの上で始まった横スクロールが続いていることを、ページに知らせる
pub const COLUMNS_MOVING_SCRIPT: &str =
    "(() => { try { window.__snacchi?.columnsMoving(); } catch (e) {} })()";

/// `resolveAt` の結果を検査して型にする。`expected` はそのカラムのサイト
pub fn parse_resolve(expected: SiteId, json: &str) -> Result<Resolved, BridgeError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| BridgeError::Malformed(e.to_string()))?;
    let ok = value.get("ok").and_then(|v| v.as_bool()).ok_or_else(|| {
        BridgeError::Malformed(tr("ok が真偽値ではありません", "ok is not a boolean").into())
    })?;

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

/// 「あとで見る」の一覧に出す、投稿の中身
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    pub text: Option<String>,
    /// 投稿者の表示名。空白をまとめて 100 文字まで
    pub name: Option<String>,
    /// 画面に出ている 1 枚目の画像か、動画の表紙
    pub thumb: Option<Url>,
}

const MAX_NAME: usize = 100;

/// 改行と続く空白を 1 つの空白にして、`max` 文字まで。何も残らなければ `None`
pub fn one_line(text: &str, max: usize) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(max).collect();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_string())
}

/// `press_script` の結果。中身がおかしくても、投稿の URL などは使えるようにする
pub fn parse_press(expected: SiteId, json: &str) -> Result<(Resolved, Preview), BridgeError> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| BridgeError::Malformed(e.to_string()))?;
    let resolved = parse_resolve(expected, &v["resolved"].to_string())?;
    let preview = Preview {
        text: v["text"].as_str().map(str::to_string),
        name: v["name"].as_str().and_then(|n| one_line(n, MAX_NAME)),
        thumb: v["thumb"]
            .as_str()
            .and_then(|u| check_url("thumb", u, expected.media_hosts()).ok()),
    };
    Ok((resolved, preview))
}

/// 右クリックされた場所の投稿をアダプタに聞くスクリプト（architecture.md §3）。座標は CSS ピクセル。
/// アダプタがないときや約束のバージョンが違うときも、必ず JSON を返す
pub fn press_script(x: f64, y: f64) -> Option<String> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(format!(
        "(() => {{ const a = window.__snacchi; \
         if (!a || a.protocol !== 1) return JSON.stringify({{ resolved: {{ ok: false, reason: \"adapter_missing\" }} }}); \
         let text = null, thumb = null, name = null; \
         try {{ text = a.textAt({x}, {y})?.slice(0, {MAX_TEXT}) ?? null; thumb = a.thumbAt({x}, {y}); }} catch (e) {{}} \
         try {{ name = a.nameAt({x}, {y})?.slice(0, {MAX_TEXT}) ?? null; }} catch (e) {{}} \
         return JSON.stringify({{ resolved: a.resolveAt({x}, {y}), text, thumb, name }}); }})()"
    ))
}

/// ページの状態（ログイン中のアカウント名とログイン前かどうか）をアダプタから取るスクリプト。
/// `account()`、`loggedIn()`、`homeList()` はアダプタの任意の同期関数で、なければその項目は返さない
pub const STATUS_SCRIPT: &str = "(() => { const a = window.__snacchi; \
    if (!a || a.protocol !== 1) return JSON.stringify({}); \
    const r = {}; \
    try { if (typeof a.account === \"function\") r.account = a.account(); } catch (e) {} \
    try { if (typeof a.loggedIn === \"function\") r.loggedIn = a.loggedIn(); } catch (e) {} \
    try { if (typeof a.homeList === \"function\") r.homeList = a.homeList(); } catch (e) {} \
    return JSON.stringify(r); })()";

/// `STATUS_SCRIPT` の結果。取れなかった項目は `None`
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageStatus {
    pub account: Option<String>,
    pub logged_in: Option<bool>,
    /// X のホームのタブで出しているリスト。リストでなければ `None`
    pub home_list: Option<HomeList>,
}

/// 値はページの中で作られたものなので、アカウント名は `check_id` を通ったものだけを採る。
/// 壊れた JSON は「取れなかった」と同じに扱う
pub fn parse_status(json: &str) -> PageStatus {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(json) else {
        return PageStatus::default();
    };
    PageStatus {
        account: map
            .get("account")
            .and_then(|v| v.as_str())
            .filter(|s| check_id("account", s).is_ok())
            .map(str::to_string),
        logged_in: map.get("loggedIn").and_then(|v| v.as_bool()),
        home_list: map
            .get("homeList")
            .and_then(|v| v.as_object())
            .map(|v| HomeList {
                url: v
                    .get("id")
                    .and_then(|v| v.as_str())
                    .filter(|s| {
                        (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
                    })
                    .map(|id| format!("https://x.com/i/lists/{id}")),
            }),
    }
}

/// ページが指定しているアイコンの URL をもらうスクリプト
pub const ICONS_SCRIPT: &str = "(() => { try { return window.__snacchi?.icons() ?? []; } \
    catch (e) { return []; } })()";

const MAX_ICONS: usize = 5;
/// ページに書き込まれた画像の長さの上限
const MAX_INLINE_ICON: usize = 200_000;

/// ファビコンの候補
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageIcon {
    Remote(Url),
    /// `data:image/…`
    Inline(String),
}

/// `ICONS_SCRIPT` の結果。検査に通らないものは捨てる。画像は CDN にあることが多いので、ホストは限らない
pub fn parse_icons(json: &str) -> Vec<PageIcon> {
    let icons: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    icons
        .iter()
        .take(MAX_ICONS)
        .filter_map(|v| v.as_str().filter(|s| s.len() <= MAX_INLINE_ICON))
        .filter_map(|s| {
            if s.starts_with("data:image/") {
                return Some(PageIcon::Inline(s.to_string()));
            }
            let url = Url::parse(s).ok()?;
            let plain = url.username().is_empty() && url.password().is_none();
            (url.scheme() == "https" && plain).then_some(PageIcon::Remote(url))
        })
        .collect()
}

/// いいねした投稿を受け取るスクリプト。呼んでいる間だけ、アダプタがいいねを見張る
pub const TAKE_LIKED_SCRIPT: &str = "(() => { try { const a = window.__snacchi; \
    return JSON.stringify(a && a.protocol === 1 && a.takeLiked ? a.takeLiked() : []); } \
    catch (e) { return \"[]\"; } })()";

/// 1 度に受け取る投稿の上限。人が 1 秒に押せる数より、ずっと多い
const MAX_LIKED: usize = 20;

/// `TAKE_LIKED_SCRIPT` の結果。検査に通らない投稿は捨てる
pub fn parse_liked(expected: SiteId, json: &str) -> Vec<PostRef> {
    let posts: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    posts
        .into_iter()
        .take(MAX_LIKED)
        .filter_map(|v| check_post(expected, from_value(v).ok()?).ok())
        .collect()
}

fn from_value<T: for<'de> Deserialize<'de>>(v: serde_json::Value) -> Result<T, BridgeError> {
    serde_json::from_value(v).map_err(|e| BridgeError::Malformed(e.to_string()))
}

fn check_post(expected: SiteId, raw: RawPost) -> Result<PostRef, BridgeError> {
    if raw.site != expected {
        return Err(BridgeError::SiteMismatch);
    }
    check_id("postId", &raw.post_id)?;
    check_account(expected, &raw.account)?;
    let url = raw
        .url
        .map(|u| check_url("url", &u, expected.post_hosts()))
        .transpose()?;

    let mut media = Vec::with_capacity(raw.media.len());
    for (i, m) in raw.media.into_iter().enumerate() {
        if m.index != i {
            return Err(BridgeError::BadMediaIndex);
        }
        if let Some(id) = &m.media_id {
            check_id("mediaId", id)?;
        }
        let url = check_url("media.url", &m.url, expected.media_hosts())?;
        let fallback_url = m
            .fallback_url
            .map(|u| check_url("media.fallbackUrl", &u, expected.media_hosts()))
            .transpose()?;
        let kind = match m.kind {
            RawKind::Image => {
                if !IMAGE_EXTS.contains(&m.ext.as_str()) {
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
            fallback_url,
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

/// Bluesky のアカウント名はドメインの形（`alice.bsky.social`）で、Threads も `.` を使える。それ以外は `check_id` と同じ
fn check_account(site: SiteId, s: &str) -> Result<(), BridgeError> {
    if matches!(site, SiteId::Bluesky | SiteId::Threads)
        && s.len() <= MAX_HANDLE_LEN
        && s.contains('.')
    {
        return s.split('.').try_for_each(|part| check_id("account", part));
    }
    check_id("account", s)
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
    let allowed = |h: &&str| match h.strip_prefix('*') {
        Some(suffix) => host.ends_with(suffix),
        None => *h == host,
    };
    if !hosts.iter().any(allowed) {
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

    #[test]
    fn only_https_and_inline_images_are_icon_candidates() {
        let icons = json!([
            "https://cdn.example/i.png",
            "http://site.example/i.png",
            "https://user:pass@site.example/i.png",
            7,
            "data:image/svg+xml,%3Csvg/%3E",
            "https://site.example/sixth.png"
        ]);
        let url = Url::parse("https://cdn.example/i.png").unwrap();
        assert_eq!(
            parse_icons(&icons.to_string()),
            [
                PageIcon::Remote(url),
                PageIcon::Inline("data:image/svg+xml,%3Csvg/%3E".into())
            ]
        );
        assert!(parse_icons(&json!(["data:text/html,x"]).to_string()).is_empty());
        assert!(parse_icons("null").is_empty());
    }

    fn parse(v: &Value) -> Result<Resolved, BridgeError> {
        parse_resolve(SiteId::X, &v.to_string())
    }

    fn code(v: &Value) -> &'static str {
        parse(v).unwrap_err().code()
    }

    #[test]
    fn press_script_embeds_the_point_and_guards_a_missing_adapter() {
        let js = press_script(12.5, 300.0).unwrap();
        assert!(js.contains("a.resolveAt(12.5, 300)"));
        assert!(js.contains("adapter_missing"));
        assert!(press_script(f64::NAN, 1.0).is_none());
        assert!(press_script(1.0, f64::INFINITY).is_none());
    }

    #[test]
    fn a_bad_preview_does_not_lose_the_post() {
        let press = |text: Value, thumb: Value| {
            let v = json!({ "resolved": good(), "text": text, "thumb": thumb });
            let (resolved, preview) = parse_press(SiteId::X, &v.to_string()).unwrap();
            assert!(matches!(resolved, Resolved::Found { .. }));
            (preview.text, preview.thumb.map(|u| u.to_string()))
        };
        let url = "https://pbs.twimg.com/media/A?format=jpg&name=small";
        assert_eq!(
            press(json!("本文"), json!(url)),
            (Some("本文".into()), Some(url.into()))
        );
        for bad in [
            json!(null),
            json!(1),
            json!("https://example.com/a.jpg"),
            json!("http://pbs.twimg.com/a.jpg"),
        ] {
            assert_eq!(press(json!({}), bad), (None, None));
        }
        assert!(parse_press(SiteId::X, "[]").is_err());
    }

    #[test]
    fn the_name_is_one_line_of_at_most_100_characters() {
        let name = |name: Value| {
            let v = json!({ "resolved": good(), "name": name });
            parse_press(SiteId::X, &v.to_string()).unwrap().1.name
        };
        assert_eq!(name(json!(" 見本\n\n 太郎 ")), Some("見本 太郎".into()));
        assert_eq!(name(json!("あ".repeat(300))).unwrap().chars().count(), 100);
        for bad in [json!(null), json!(1), json!(" \n ")] {
            assert_eq!(name(bad), None);
        }
    }

    #[test]
    fn status_keeps_only_values_that_pass_the_checks() {
        let ok = parse_status(
            r#"{"account":"alice_01","loggedIn":true,"homeList":{"id":"1234567890"}}"#,
        );
        assert_eq!(
            ok,
            PageStatus {
                account: Some("alice_01".into()),
                logged_in: Some(true),
                home_list: Some(HomeList {
                    url: Some("https://x.com/i/lists/1234567890".into())
                }),
            }
        );
        let out = parse_status(r#"{"loggedIn":false}"#);
        assert_eq!(
            out,
            PageStatus {
                account: None,
                logged_in: Some(false),
                home_list: None,
            }
        );
        // 表示やファイル名に使えない文字、型違い、壊れた JSON は取れなかったことにする
        assert_eq!(
            parse_status(r#"{"account":"a b<script>","loggedIn":"yes"}"#),
            PageStatus::default()
        );
        assert_eq!(parse_status(r#"{"account":null}"#), PageStatus::default());
        for list in [
            "null",
            r#""""#,
            r#""12/../34""#,
            "12",
            r#""123456789012345678901""#,
        ] {
            let got = parse_status(&format!(r#"{{"homeList":{{"id":{list}}}}}"#)).home_list;
            assert_eq!(got, Some(HomeList { url: None }), "{list}");
        }
        assert_eq!(parse_status("not json"), PageStatus::default());
        assert_eq!(parse_status("[]"), PageStatus::default());
    }

    #[test]
    fn scroll_messages_carry_only_a_bounded_distance() {
        let parse =
            |dx: Value| parse_scroll(&json!({"type": "scroll_columns", "dx": dx}).to_string());
        assert_eq!(parse(json!(-120.5)), Some(-120.5));
        assert_eq!(parse(json!(1e9)), Some(MAX_SCROLL_DX));
        assert_eq!(parse(json!(0)), None);
        assert_eq!(parse(json!("100")), None);
        assert_eq!(parse_scroll(r#"{"type":"open","dx":1}"#), None);
        assert_eq!(
            parse_scroll(r#"{"type":"scroll_columns","dx":1,"url":"x"}"#),
            None
        );
        assert_eq!(parse_scroll("100"), None);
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
    fn liked_posts_are_checked_one_by_one() {
        let ok = good()["post"].clone();
        let mut elsewhere = ok.clone();
        elsewhere["media"][0]["url"] = json!("https://evil.example/a.jpg");
        let posts = json!([elsewhere, ok, 1]).to_string();
        let ids = |site, text: &str| {
            let posts = parse_liked(site, text);
            posts.into_iter().map(|p| p.post_id).collect::<Vec<_>>()
        };
        assert_eq!(
            ids(SiteId::X, &posts),
            [good()["post"]["postId"].as_str().unwrap()]
        );
        assert!(ids(SiteId::Pommu, &posts).is_empty());
        assert!(ids(SiteId::X, "null").is_empty());
        let many = serde_json::Value::from(vec![good()["post"].clone(); 100]);
        assert_eq!(ids(SiteId::X, &many.to_string()).len(), MAX_LIKED);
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
