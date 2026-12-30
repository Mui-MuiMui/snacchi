//! そのカラムのプロファイルの Cookie を取る（architecture.md §4.6）。WebView2 の CookieManager は UI スレッドで呼ぶ

use url::Url;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, HSTRING, PWSTR};

use crate::workspace::ColumnId;

use super::polling::user_agent;
use super::with;

/// メディアを取りに行くときに付けるもの。ページの中で取るのと同じにする
#[derive(Debug, Clone, Default)]
pub(crate) struct BrowserHeaders {
    /// `Cookie` ヘッダーの形（`a=1; b=2`）
    pub cookies: Option<String>,
    /// ブラウザーの名前。Misskey.io の画像の中継は、これがブラウザーでないと、もとのサーバーへ転送する
    pub user_agent: Option<String>,
}

/// `url` に付ける Cookie と、ブラウザーの名前を `done` に渡す。
/// WebView がない、取れない、Cookie がないときは、その分が `None`。`done` は必ず 1 度呼ばれる
pub(crate) fn browser_headers(
    column: &ColumnId,
    url: &Url,
    done: impl FnOnce(BrowserHeaders) + Send + 'static,
) {
    let wv = with(|h| h.entry(column).and_then(|e| e.view().map(|v| v.wv.clone())));
    let Some(wv) = wv else {
        return done(BrowserHeaders::default());
    };
    let user_agent = user_agent(&wv);
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(done)));
    let finish = {
        let slot = slot.clone();
        move |cookies: Option<String>| {
            if let Some(f) = slot.lock().ok().and_then(|mut s| s.take()) {
                f(BrowserHeaders {
                    cookies,
                    user_agent: user_agent.clone(),
                });
            }
        }
    };
    let started = unsafe {
        (|| -> windows::core::Result<()> {
            let manager = wv.cast::<ICoreWebView2_2>()?.CookieManager()?;
            let finish = finish.clone();
            manager.GetCookies(
                &HSTRING::from(url.as_str()),
                &GetCookiesCompletedHandler::create(Box::new(move |err, list| {
                    let header = match (err, list) {
                        (Ok(()), Some(list)) => read_list(&list).ok().flatten(),
                        _ => None,
                    };
                    finish(header);
                    Ok(())
                })),
            )
        })()
    };
    if started.is_err() {
        finish(None);
    }
}

fn read_list(list: &ICoreWebView2CookieList) -> windows::core::Result<Option<String>> {
    let mut count = 0u32;
    let mut pairs = Vec::new();
    unsafe {
        list.Count(&mut count)?;
        for i in 0..count {
            let cookie = list.GetValueAtIndex(i)?;
            let (mut name, mut value) = (PWSTR::null(), PWSTR::null());
            cookie.Name(&mut name)?;
            cookie.Value(&mut value)?;
            let name = CoTaskMemPWSTR::from(name).to_string();
            let value = CoTaskMemPWSTR::from(value).to_string();
            pairs.push(format!("{name}={value}"));
        }
    }
    Ok((!pairs.is_empty()).then(|| pairs.join("; ")))
}
