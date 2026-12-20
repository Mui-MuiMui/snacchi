//! そのカラムのプロファイルの Cookie を取る（architecture.md §4.6）。WebView2 の CookieManager は UI スレッドで呼ぶ

use url::Url;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, HSTRING, PWSTR};

use crate::workspace::ColumnId;

use super::with;

/// `url` に付ける Cookie を `Cookie` ヘッダーの形（`a=1; b=2`）で `done` に渡す。
/// WebView がない、取れない、Cookie がないときは `None`。`done` は必ず 1 度呼ばれる
pub(crate) fn cookie_header(
    column: &ColumnId,
    url: &Url,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    let wv = with(|h| {
        h.entry(column)
            .and_then(|e| e.view().map(|v| v.wv.clone()))
    });
    let Some(wv) = wv else { return done(None) };
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(done)));
    let finish = {
        let slot = slot.clone();
        move |value: Option<String>| {
            if let Some(f) = slot.lock().ok().and_then(|mut s| s.take()) {
                f(value);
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
