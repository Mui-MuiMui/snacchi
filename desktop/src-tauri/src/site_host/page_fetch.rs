//! カラムのページに画像を取らせる（architecture.md §4.6）。
//! ブラウザ以外からの取得を断る CDN のためのもの。WebView2 は UI スレッドで呼ぶ

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use url::Url;
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows::core::{w, HSTRING};

use crate::workspace::ColumnId;

use super::with;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PageFetchError {
    Status(u16),
    Failed(String),
}

type Done = Box<dyn FnOnce(Result<Vec<u8>, PageFetchError>)>;

#[derive(Deserialize)]
struct Fetched {
    status: u16,
    /// 200 のときだけ、中身の base64
    #[serde(default)]
    body: String,
}

/// `Runtime.evaluate` の引数。URL は JSON の文字列として式に埋める（式の一部にはならない）
fn params(url: &Url) -> String {
    let url = serde_json::Value::from(url.as_str());
    let expression = format!(
        "(async () => {{ const r = await fetch({url}, {{ credentials: 'same-origin', redirect: 'error' }}); \
         if (r.status !== 200) return JSON.stringify({{ status: r.status }}); \
         const b = await r.blob(); \
         const body = await new Promise((ok, ng) => {{ const f = new FileReader(); \
         f.onload = () => ok(String(f.result).split(',')[1] ?? ''); f.onerror = () => ng(f.error); f.readAsDataURL(b); }}); \
         return JSON.stringify({{ status: 200, body }}); }})()"
    );
    serde_json::json!({ "expression": expression, "awaitPromise": true, "returnByValue": true })
        .to_string()
}

fn parse(json: &str) -> Result<Vec<u8>, PageFetchError> {
    let failed = |m: String| PageFetchError::Failed(m);
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| failed(e.to_string()))?;
    let Some(value) = v["result"]["value"].as_str() else {
        let why = v["result"]["description"].as_str().unwrap_or("応答なし");
        return Err(failed(why.lines().next().unwrap_or_default().to_string()));
    };
    let f: Fetched = serde_json::from_str(value).map_err(|e| failed(e.to_string()))?;
    if f.status != 200 {
        return Err(PageFetchError::Status(f.status));
    }
    STANDARD.decode(f.body).map_err(|e| failed(e.to_string()))
}

/// ページの `fetch` で `url` を取り、中身を `done` に渡す。
/// 始められないときは、その場で `done` を呼ぶ。ページが途中で変わると呼ばれないことがある（呼び出し側で時間を切る）
pub(crate) fn fetch_in_page(column: &ColumnId, url: &Url, done: Done) {
    let wv = with(|h| {
        h.entry(column)
            .filter(|e| !e.suspended)
            .and_then(|e| e.view().map(|v| v.wv.clone()))
    });
    let Some(wv) = wv else {
        return done(Err(PageFetchError::Failed(
            "カラムのページが開いていません".into(),
        )));
    };
    let slot = std::rc::Rc::new(std::cell::RefCell::new(Some(done)));
    let finish = {
        let slot = slot.clone();
        move |r| {
            let done = slot.borrow_mut().take();
            if let Some(done) = done {
                done(r);
            }
        }
    };
    let on_done = finish.clone();
    let started = unsafe {
        wv.CallDevToolsProtocolMethod(
            w!("Runtime.evaluate"),
            &HSTRING::from(params(url)),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                move |err, json: String| {
                    on_done(match err {
                        Ok(()) => parse(&json),
                        Err(e) => Err(PageFetchError::Failed(e.to_string())),
                    });
                    Ok(())
                },
            )),
        )
    };
    if let Err(e) = started {
        finish(Err(PageFetchError::Failed(e.to_string())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(value: &str) -> String {
        serde_json::json!({ "result": { "type": "string", "value": value } }).to_string()
    }

    #[test]
    fn reads_the_body_and_the_status() {
        assert_eq!(
            parse(&reply(r#"{"status":200,"body":"UklGRg=="}"#)).unwrap(),
            b"RIFF"
        );
        assert_eq!(
            parse(&reply(r#"{"status":403}"#)),
            Err(PageFetchError::Status(403))
        );
    }

    #[test]
    fn page_errors_and_broken_replies_are_errors() {
        let thrown = r#"{"result":{"type":"object","description":"TypeError: Failed to fetch\n    at x"},"exceptionDetails":{}}"#;
        assert_eq!(
            parse(thrown),
            Err(PageFetchError::Failed("TypeError: Failed to fetch".into()))
        );
        for bad in [
            "",
            "{}",
            &reply("x"),
            &reply(r#"{"status":200,"body":"%%"}"#),
        ] {
            assert!(
                matches!(parse(bad), Err(PageFetchError::Failed(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_url_stays_inside_a_string_literal() {
        let url = Url::parse("https://ch.dlsite.com/a?x='\");alert(1)//").unwrap();
        let v: serde_json::Value = serde_json::from_str(&params(&url)).unwrap();
        let literal = serde_json::Value::from(url.as_str()).to_string();
        assert!(v["expression"]
            .as_str()
            .unwrap()
            .contains(&format!("fetch({literal}, ")));
    }
}
