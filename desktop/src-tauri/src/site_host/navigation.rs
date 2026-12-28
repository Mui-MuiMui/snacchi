//! カラムの中のページの移動：リンクの振り分け、読み込みの結果、履歴、開いている URL の記憶。

use url::Url;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

use crate::lang::tr;
use crate::state::AppState;
use crate::workspace::{ColumnId, SiteId};

use super::policy::{self, LinkTarget, Opens};
use super::polling::poll_page_status;
use super::view::update_page;
use super::{emit_status, login_history, notice, status, with, View};

fn site_of(id: &ColumnId) -> Option<SiteId> {
    with(|h| h.entry(id).map(|e| e.column.site))
}

pub(super) unsafe fn on_navigation_starting(
    id: &ColumnId,
    generation: u64,
    wv: &ICoreWebView2,
    args: &ICoreWebView2NavigationStartingEventArgs,
) -> windows::core::Result<()> {
    unsafe {
        let mut p = PWSTR::null();
        args.Uri(&mut p)?;
        let uri = take_pwstr(p);
        let (mut user, mut redirected) = (BOOL(0), BOOL(0));
        args.IsUserInitiated(&mut user)?;
        args.IsRedirected(&mut redirected)?;
        let Some(site) = site_of(id) else {
            return Ok(());
        };

        // 利用者がリンクを押したときだけ、サイトの外を別のブラウザへ回す。
        // 再読み込みと戻る・進む、こちらから開いたページ（`Navigate`）はどちらも利用者の移動として
        // 知らされるので、見分けて通す。サーバーの転送とスクリプトの移動もそのまま通す
        let history = args
            .cast::<ICoreWebView2NavigationStartingEventArgs3>()
            .is_ok_and(|a| {
                let mut kind = COREWEBVIEW2_NAVIGATION_KIND(0);
                a.NavigationKind(&mut kind).is_ok()
                    && kind != COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT
            });
        let own = history
            || with(|h| {
                h.entry_mut(id).is_some_and(|e| {
                    let hit = e
                        .own_navigation
                        .as_deref()
                        .is_some_and(|u| policy::same_url(u, &uri));
                    if hit {
                        e.own_navigation = None;
                    }
                    hit
                })
            });
        let cancel = match policy::classify(site, current_url(wv).as_deref(), &uri, Opens::Here) {
            LinkTarget::InColumn => false,
            LinkTarget::Block => true,
            LinkTarget::External(url) if user.as_bool() && !redirected.as_bool() && !own => {
                open_external(&url);
                true
            }
            LinkTarget::External(_) => false,
        };
        if cancel {
            args.SetCancel(true)?;
        } else {
            update_page(id, generation, |page| {
                page.loading = true;
                page.load_error = None;
            });
        }
    }
    Ok(())
}

/// カラムが今開いている URL
unsafe fn current_url(wv: &ICoreWebView2) -> Option<String> {
    unsafe {
        let mut p = PWSTR::null();
        wv.Source(&mut p).ok()?;
        Some(take_pwstr(p))
    }
}

pub(super) unsafe fn on_navigation_completed(
    id: &ColumnId,
    generation: u64,
    wv: &ICoreWebView2,
    args: &ICoreWebView2NavigationCompletedEventArgs,
) -> windows::core::Result<()> {
    unsafe {
        let mut ok = BOOL(0);
        args.IsSuccess(&mut ok)?;
        let mut code = COREWEBVIEW2_WEB_ERROR_STATUS(0);
        args.WebErrorStatus(&mut code)?;
        // サイトが 404 や 503 のページを返したときも `IsSuccess` は偽になる。応答が来ているので、
        // サイト自身のページを見せる（読み込みの失敗ではない）
        let mut http = 0;
        if let Ok(a2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
            let _ = a2.HttpStatusCode(&mut http);
        }
        let error = if ok.as_bool() || http >= 100 {
            None
        } else {
            status::load_failure(code.0).map(str::to_string)
        };
        update_page(id, generation, |page| {
            page.loading = false;
            page.load_error = error;
        });
        on_source_changed(id, generation, wv);
    }
    with(|h| {
        if let Some(e) = h.entry_mut(id) {
            e.timer.refreshed(); // 起動したときと手動の再読み込みのあとも、間隔を待たずに数える
        }
    });
    poll_page_status(id);
    Ok(())
}

pub(super) unsafe fn on_history_changed(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    unsafe {
        let (mut back, mut forward) = (BOOL(0), BOOL(0));
        let _ = wv.CanGoBack(&mut back);
        let _ = wv.CanGoForward(&mut forward);
        update_page(id, generation, |page| {
            page.can_go_back = back.as_bool();
            page.can_go_forward = forward.as_bool();
        });
        if let Some(site) = site_of(id) {
            login_history::clear_after_login(site, wv);
        }
    }
}

/// ページの移動を覚える（破棄したあとや次の起動で、同じページから続けるため）
pub(super) unsafe fn on_source_changed(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    unsafe {
        let mut p = PWSTR::null();
        if wv.Source(&mut p).is_err() {
            return;
        }
        let url = take_pwstr(p);
        if policy::openable(&url).is_none() {
            return; // about:blank やエラーのページは覚えない
        }
        let site = with(|h| {
            let e = h.entry_mut(id)?;
            e.view().filter(|v| v.generation == generation)?;
            e.page.url = Some(url.clone());
            // WebView がなかったカラムは、投稿の画面を開くために `column.url` を借りている
            if e.column.site.is_compose_page(&url) {
                if let Some(before) = &e.before_open {
                    e.column.url = before.clone();
                }
            }
            Some(e.column.site)
        });
        let Some(site) = site else { return };
        if policy::remembered(site, &url) {
            remember_url(id, &url);
        }
        emit_status(id);
    }
}

pub(super) fn remember_url(id: &ColumnId, url: &str) {
    let changed = with(|h| match h.entry_mut(id) {
        Some(e) if e.column.url != url => {
            e.column.url = url.to_string();
            true
        }
        _ => false,
    });
    if changed {
        if let Some(app) = super::app() {
            use tauri::Manager;
            app.state::<AppState>().set_column_url(id, url);
        }
    }
}

pub(super) unsafe fn on_new_window(
    id: &ColumnId,
    generation: u64,
    wv: &ICoreWebView2,
    args: &ICoreWebView2NewWindowRequestedEventArgs,
) -> windows::core::Result<()> {
    unsafe {
        // 新しいウィンドウは作らない。サイトの中ならこのカラムで開き、外なら既定のブラウザで開く
        args.SetHandled(true)?;
        let mut user = BOOL(0);
        args.IsUserInitiated(&mut user)?;
        let mut p = PWSTR::null();
        args.Uri(&mut p)?;
        let uri = take_pwstr(p);
        // 利用者が押していないポップアップと、空のポップアップ（`window.open()`）は開かない。
        // WebView2 にはポップアップブロッカーがないので、これが唯一の歯止め
        if !user.as_bool() || uri == "about:blank" {
            return Ok(());
        }
        let Some(site) = site_of(id) else {
            return Ok(());
        };
        match policy::classify(site, current_url(wv).as_deref(), &uri, Opens::NewWindow) {
            LinkTarget::InColumn => {
                if let Some(v) = with(|h| h.entry(id).and_then(|e| e.view().cloned())) {
                    if v.generation == generation {
                        go(id, &v, &uri);
                    }
                }
            }
            LinkTarget::External(url) => open_external(&url),
            LinkTarget::Block => {}
        }
    }
    Ok(())
}

/// このカラムで URL を開く。開く前に、自分で開いたことを覚える（`on_navigation_starting`）
pub(super) fn go(id: &ColumnId, v: &View, url: &str) {
    with(|h| {
        if let Some(e) = h.entry_mut(id) {
            e.own_navigation = Some(url.to_string());
        }
    });
    unsafe {
        let _ = v.wv.Navigate(&HSTRING::from(url));
    }
}

/// 既定のブラウザで開く。呼ぶ前に http・https だけに絞ってある（`policy::classify`）
fn open_external(url: &Url) {
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url.as_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // 32 以下はエラー
    if (r.0 as isize) <= 32 {
        notice(
            None,
            tr("ブラウザを開けませんでした", "Couldn’t open the browser").into(),
        );
    }
}
