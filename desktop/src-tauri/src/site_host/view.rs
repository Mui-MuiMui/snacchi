//! 1 カラム分の WebView2：作成、イベント、休止、破棄（architecture.md §4.1、§4.4）。
//!
//! WebView は 1 つの環境（`env`）を共有し、プロファイルの名前だけで Cookie が分かれる。
//! サイト用の WebView には Tauri の IPC を入れない（このファイルは Tauri の WebView を作らない。
//! `AddScriptToExecuteOnDocumentCreated` で入れるのは、アダプタと、変換中かどうかを覚えるスクリプト（`keys`）だけ）。
//! ページから WebView2 へのメッセージ（`chrome.webview.postMessage`）は、カラムの横スクロールの幅だけを受け付ける。

use url::Url;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::RECT,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

use crate::adapter_bridge::{parse_scroll, parse_status, STATUS_SCRIPT};
use crate::lang::tr;
use crate::lifecycle::Lifecycle;
use crate::scheduler::{self, Refreshed};
use crate::state::AppState;
use crate::workspace::{ColumnId, SiteId, WorkspaceCommand};

use super::policy::{self, LinkTarget, Opens};
use super::{
    adapters, context_menu, cover, emit_status, env, login_history, notice, recovery, status, with,
    Page, Slot, View,
};

// ---------------------------------------------------------------- 作る

/// WebView を作り始める。作る途中や作ってあるときは何もしない
pub(super) fn create(id: &ColumnId) {
    let started = with(|h| {
        let generation = h.generation();
        let ready = h.env_ready().is_some();
        let e = h.entry_mut(id)?;
        if !matches!(e.slot, Slot::Empty) {
            return None;
        }
        e.page.load_error = None;
        e.slot = Slot::Creating {
            generation,
            started: ready,
        };
        Some((generation, ready))
    });
    match started {
        Some((generation, true)) => start(id, generation),
        Some((_, false)) => env::ensure(),
        None => {}
    }
}

/// 環境ができているときに、コントローラーを作り始める
pub(super) fn start(id: &ColumnId, generation: u64) {
    let job = with(|h| {
        let env = h.env_ready()?;
        let e = h.entry(id)?;
        Some((env, e.column.profile.0.clone()))
    });
    let Some((env, profile)) = job else { return };
    let Some(container) = super::ensure_container() else {
        failed(
            id,
            generation,
            tr("親のウィンドウがありません", "no parent window").into(),
        );
        return;
    };
    let result = unsafe {
        (|| -> windows::core::Result<()> {
            let env10: ICoreWebView2Environment10 = env.cast()?;
            let options = env10.CreateCoreWebView2ControllerOptions()?;
            // プロファイル ID（`p1` など）がそのままプロファイル名になる。Cookie はプロファイルごとに分かれる
            options.SetProfileName(&HSTRING::from(profile.as_str()))?;
            options.SetIsInPrivateModeEnabled(false)?;
            let id = id.clone();
            env10.CreateCoreWebView2ControllerWithOptions(
                container.strip,
                &options,
                &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |err, ctl| {
                    match (err, ctl) {
                        (Ok(()), Some(ctl)) => setup(&id, generation, ctl),
                        (err, _) => failed(&id, generation, format!("{err:?}")),
                    }
                    Ok(())
                })),
            )
        })()
    };
    if let Err(e) = result {
        failed(id, generation, e.to_string());
    }
}

fn failed(id: &ColumnId, generation: u64, message: String) {
    let mine = with(|h| match h.entry_mut(id) {
        Some(e)
            if matches!(&e.slot, Slot::Creating { generation: g, .. } if *g == generation)
                || matches!(&e.slot, Slot::Ready(v) if v.generation == generation) =>
        {
            e.slot = Slot::Empty;
            e.page.loading = false;
            // 枠の UI の失敗の表示（再試行ボタン）を出す
            e.page.load_error = Some("CreateFailed".into());
            true
        }
        _ => false,
    });
    super::reconcile(id);
    if mine {
        notice(
            Some(id.clone()),
            tr!(
                "ページを開けませんでした（{message}）",
                "Couldn’t open the page ({message})"
            ),
        );
        emit_status(id);
    }
}

fn setup(id: &ColumnId, generation: u64, ctl: ICoreWebView2Controller) {
    let current = with(|h| {
        h.entry(id).is_some_and(
            |e| matches!(e.slot, Slot::Creating { generation: g, .. } if g == generation),
        )
    });
    if !current {
        // 作っている間にカラムが閉じた
        unsafe {
            let _ = ctl.Close();
        }
        return;
    }
    match unsafe { configure(id, generation, &ctl) } {
        Ok(()) => {}
        Err(e) => {
            unsafe {
                let _ = ctl.Close();
            }
            failed(id, generation, e.to_string());
        }
    }
}

unsafe fn configure(
    id: &ColumnId,
    generation: u64,
    ctl: &ICoreWebView2Controller,
) -> windows::core::Result<()> {
    unsafe {
        let wv = ctl.CoreWebView2()?;
        // 最初の配置が決まるまで隠しておく
        ctl.SetIsVisible(false)?;
        ctl.SetBounds(RECT {
            left: 0,
            top: 0,
            right: 10,
            bottom: 10,
        })?;

        let settings = wv.Settings()?;
        settings.SetIsWebMessageEnabled(true)?;
        // 横に払う動きはカラムを動かすのに使う。同時に前のページへ戻らないようにする
        if let Ok(s) = settings.cast::<ICoreWebView2Settings6>() {
            s.SetIsSwipeNavigationEnabled(false)?;
        }
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetAreDevToolsEnabled(cfg!(debug_assertions))?;

        let mut token = 0i64;
        let key = id.clone();
        wv.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new({
                let id = key.clone();
                move |wv, args| match (wv, args) {
                    (Some(wv), Some(args)) => on_navigation_starting(&id, generation, &wv, &args),
                    _ => Ok(()),
                }
            })),
            &mut token,
        )?;
        wv.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new({
                let id = key.clone();
                move |wv, args| {
                    if let (Some(wv), Some(args)) = (wv, args) {
                        on_navigation_completed(&id, generation, &wv, &args)?;
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;
        wv.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new({
                let id = key.clone();
                move |wv, _| {
                    if let Some(wv) = wv {
                        on_source_changed(&id, generation, &wv);
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;
        wv.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new({
                let id = key.clone();
                move |wv, _| {
                    if let Some(wv) = wv {
                        on_history_changed(&id, generation, &wv);
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;
        wv.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new({
                let id = key.clone();
                move |wv, _| {
                    if let Some(wv) = wv {
                        let mut p = PWSTR::null();
                        if wv.DocumentTitle(&mut p).is_ok() {
                            let title = take_pwstr(p);
                            update_page(&id, generation, |page| page.title = title);
                        }
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;
        wv.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new({
                let id = key.clone();
                move |_, args| {
                    if let Some(args) = args {
                        let mut p = PWSTR::null();
                        args.WebMessageAsJson(&mut p)?;
                        if let Some(dx) = parse_scroll(&take_pwstr(p)) {
                            super::scroll_columns(&id, generation, dx);
                        }
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;
        wv.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new({
                let id = key.clone();
                move |wv, args| match (wv, args) {
                    (Some(wv), Some(args)) => on_new_window(&id, generation, &wv, &args),
                    _ => Ok(()),
                }
            })),
            &mut token,
        )?;
        wv.cast::<ICoreWebView2_11>()?.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new({
                let id = key.clone();
                move |wv, args| match (wv, args) {
                    (Some(wv), Some(args)) => {
                        context_menu::on_requested(&id, generation, &wv, &args)
                    }
                    _ => Ok(()),
                }
            })),
            &mut token,
        )?;
        wv.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new({
                let id = key.clone();
                move |_, args| {
                    if let Some(args) = args {
                        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                        args.ProcessFailedKind(&mut kind)?;
                        if let Some(ended) = recovery::ended(kind) {
                            recovery::schedule(&id, generation, ended);
                        }
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;
        super::keys::listen(ctl)?;
        ctl.add_GotFocus(
            &FocusChangedEventHandler::create(Box::new({
                let id = key.clone();
                move |_, _| {
                    let current = with(|h| {
                        let view = h.entry(&id).and_then(|e| e.view());
                        let current = view.is_some_and(|v| v.generation == generation);
                        if current {
                            h.focused(&id);
                        }
                        current
                    });
                    if let Some(app) = super::app().filter(|_| current) {
                        super::column_focused(&app, &id);
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;

        ctl.add_ZoomFactorChanged(
            &ZoomFactorChangedEventHandler::create(Box::new({
                let id = key.clone();
                move |ctl, _| {
                    if let Some(ctl) = ctl {
                        on_zoom_changed(&id, generation, &ctl);
                    }
                    Ok(())
                }
            })),
            &mut token,
        )?;

        // プロファイルの操作口（プロファイルを消すときに使う）
        let profile = wv.cast::<ICoreWebView2_13>()?.Profile()?;
        let (site, profile_id, url) = with(|h| {
            let e = h.entry_mut(id).expect("作っている間はカラムがある");
            e.slot = Slot::Ready(View {
                generation,
                ctl: ctl.clone(),
                wv: wv.clone(),
            });
            e.ever_created = true;
            e.suspended = false;
            e.applied_bounds = None;
            e.applied_visible = false;
            e.page = Page {
                title: e.page.title.clone(),
                loading: true,
                ..Page::default()
            };
            let url = if e.column.url.is_empty() {
                e.column.home_url().unwrap_or("about:blank").to_string()
            } else {
                e.column.url.clone()
            };
            (e.column.site, e.column.profile.0.clone(), url)
        });
        with(|h| h.profiles.insert(profile_id, profile));

        // アダプタを先に入れてから開く。ページの読み込みの最初から動かすため
        let navigate = {
            let wv = wv.clone();
            let id = id.clone();
            move || {
                // アダプタを入れている間にカラムが閉じたり作り直されたりしていたら開かない
                let current = with(|h| {
                    h.entry_mut(&id)
                        .filter(|e| e.view().is_some_and(|v| v.generation == generation))
                        .map(|e| e.own_navigation = Some(url.clone()))
                        .is_some()
                });
                if !current {
                    return;
                }
                if let Err(e) = wv.Navigate(&HSTRING::from(url.as_str())) {
                    notice(
                        Some(id.clone()),
                        tr!(
                            "ページを開けませんでした（{e}）",
                            "Couldn’t open the page ({e})"
                        ),
                    );
                }
            }
        };
        wv.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(super::TRACK_COMPOSING_SCRIPT),
            None,
        )?;
        wv.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(adapters::script(site)),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
                move |err, _| {
                    if let Err(e) = err {
                        notice(
                            None,
                            tr!(
                                "アダプタを読み込めませんでした（{e}）",
                                "Couldn’t load the site adapter ({e})"
                            ),
                        );
                    }
                    navigate();
                    Ok(())
                },
            )),
        )?;
    }
    apply_zoom(id);
    super::reconcile(id);
    emit_status(id);
    Ok(())
}

// ---------------------------------------------------------------- イベント

/// 作り直されていない（同じ世代の）WebView の状態だけを書き換えて、変わっていれば UI に知らせる
fn update_page(id: &ColumnId, generation: u64, f: impl FnOnce(&mut Page)) {
    let ok = with(|h| match h.entry_mut(id) {
        Some(e) if e.view().is_some_and(|v| v.generation == generation) => {
            f(&mut e.page);
            true
        }
        _ => false,
    });
    if ok {
        super::reconcile(id);
        emit_status(id);
    }
}

fn site_of(id: &ColumnId) -> Option<SiteId> {
    with(|h| h.entry(id).map(|e| e.column.site))
}

unsafe fn on_navigation_starting(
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

unsafe fn on_navigation_completed(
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

unsafe fn on_history_changed(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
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
unsafe fn on_source_changed(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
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
            Some(e.column.site)
        });
        let Some(site) = site else { return };
        if policy::remembered(site, &url) {
            remember_url(id, &url);
        }
        emit_status(id);
    }
}

/// 書きかけの文があるかをページに聞く。聞けなければ、ないものとして進む
pub(super) fn check_draft(wv: &ICoreWebView2, done: impl FnOnce(bool) + 'static) {
    const SCRIPT: &str = "(() => { try { return window.__snacchi?.hasDraft() === true; } catch (e) { return false; } })()";
    let done = std::cell::RefCell::new(Some(done));
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |_, result: String| {
                if let Some(done) = done.borrow_mut().take() {
                    done(result == "true");
                }
                Ok(())
            })),
        );
    }
}

/// カラムの設定の拡大率を WebView に反映する。同じなら何もしない
pub(super) fn apply_zoom(id: &ColumnId) {
    let job = with(|h| {
        let e = h.entry(id)?;
        Some((
            e.view()?.ctl.clone(),
            f64::from(e.column.zoom_percent) / 100.0,
        ))
    });
    if let Some((ctl, want)) = job {
        unsafe {
            let mut now = 1.0;
            if ctl.ZoomFactor(&mut now).is_ok() && (now - want).abs() > 0.004 {
                let _ = ctl.SetZoomFactor(want);
            }
        }
    }
}

/// Ctrl＋ホイールや Ctrl＋プラスで変えたら、カラムの設定に覚える。
/// サイトを移ったときなどに WebView2 が自分で戻した分は、設定の値に直す
fn on_zoom_changed(id: &ColumnId, generation: u64, ctl: &ICoreWebView2Controller) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    let current = with(|h| {
        h.entry(id)
            .and_then(|e| e.view())
            .is_some_and(|v| v.generation == generation)
    });
    let mut factor = 1.0;
    if !current || unsafe { ctl.ZoomFactor(&mut factor) }.is_err() {
        return;
    }
    let by_user = unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) } < 0;
    if !by_user {
        return apply_zoom(id);
    }
    if let Some(app) = super::app() {
        use tauri::Manager;
        let cmd = WorkspaceCommand::SetColumnZoom {
            id: id.clone(),
            percent: (factor * 100.0).round() as u32,
        };
        let _ = crate::commands::run(&app, &app.state::<AppState>(), cmd);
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

unsafe fn on_new_window(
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

// ---------------------------------------------------------------- ページの状態

/// アダプタにログイン中のアカウント名と、ログイン前かどうかを聞く。休止中のページには聞かない
/// （休止中の `ExecuteScript` は古い値をすぐ返すため）
pub(super) fn poll_page_status(id: &ColumnId) {
    let target = with(|h| {
        let e = h.entry(id)?;
        if e.suspended || matches!(e.life, Lifecycle::Discarded | Lifecycle::Suspended { .. }) {
            return None;
        }
        e.view().map(|v| (v.generation, v.wv.clone()))
    });
    let Some((generation, wv)) = target else {
        return;
    };
    let id = id.clone();
    let asked = id.clone();
    check_draft(&wv, move |draft| {
        with(|h| {
            if let Some(e) = h.entry_mut(&asked) {
                if e.view().is_some_and(|v| v.generation == generation) {
                    e.draft = draft;
                }
            }
        })
    });
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(STATUS_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                if err.is_ok() {
                    // `ExecuteScript` は式の値を JSON にして返す。値は JSON 文字列なので、もう 1 度ほどく
                    let json = serde_json::from_str::<String>(&result).unwrap_or_default();
                    let page = parse_status(&json);
                    update_page(&id, generation, |p| {
                        p.account = page.account;
                        p.logged_in = page.logged_in;
                        p.home_list = page.home_list;
                    });
                }
                Ok(())
            })),
        );
    }
}

/// 自動更新と新着確認。`tick` から呼ばれる。何をいつするかは `scheduler::due` が決める
pub(super) fn run_scheduler(id: &ColumnId) {
    let opened = with(|h| {
        let away = h.is_away(id);
        let e = h.entry(id)?;
        (away && !e.page.loading && e.page.can_go_back && policy::is_post_page(e.url()))
            .then(|| e.view().cloned())?
    });
    if let Some(v) = opened {
        return back_to_feed(id, v);
    }
    let job = with(|h| {
        let now = std::time::Instant::now();
        let in_open_set = h.in_open_set(id);
        let e = h.entry_mut(id)?;
        let (auto, notify) = (e.column.auto_refresh_secs, e.column.notify);
        let wv = e.view().map(|v| (v.generation, v.wv.clone()));
        let ready = wv.is_some()
            && (in_open_set || notify)
            && !e.suspended
            && !e.page.loading
            && !matches!(e.life, Lifecycle::Discarded | Lifecycle::Suspended { .. });
        let actions = scheduler::due(&mut e.timer, auto, notify, ready, now);
        if auto.is_none() && !notify && !e.column.site.counts_own_unread() {
            e.page.new_items = 0; // オフにしたらバッジも消す
        }
        Some((wv, actions))
    });
    emit_status(id);
    let Some((Some((generation, wv)), actions)) = job else {
        return;
    };
    for action in actions {
        match action {
            scheduler::Action::Refresh => run_refresh(id, generation, &wv),
            scheduler::Action::CheckNewItems => check_new_items(id, generation, &wv),
        }
    }
}

/// 投稿を開いたままだと新着を数えられないので、一覧に戻る。書きかけの文があれば戻らない
fn back_to_feed(id: &ColumnId, v: View) {
    let (id, wv) = (id.clone(), v.wv.clone());
    check_draft(&v.wv, move |draft| {
        if !draft && with(|h| h.is_away(&id)) {
            unsafe {
                let _ = wv.GoBack();
            }
        }
    });
}

fn run_refresh(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    let id = id.clone();
    let target = wv.clone();
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(scheduler::REFRESH_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                let refreshed = match err {
                    Ok(()) => scheduler::parse_refreshed(&result),
                    Err(_) => Refreshed::Reload,
                };
                let reload = with(|h| {
                    let away = h.is_away(&id);
                    let Some(e) = h.entry_mut(&id) else {
                        return false;
                    };
                    if !e.view().is_some_and(|v| v.generation == generation) {
                        return false;
                    }
                    match refreshed {
                        Refreshed::Busy if away => return true,
                        Refreshed::Busy => e.timer.postpone(),
                        // 新着の数は、更新したページで数え直すまでそのまま見せる
                        Refreshed::Done | Refreshed::Reload => e.timer.refreshed(),
                    }
                    refreshed == Refreshed::Reload
                });
                if reload && refreshed == Refreshed::Busy {
                    reload_unless_draft(&id, generation, &target);
                } else if reload {
                    cover::reload(&id, generation, &target);
                }
                emit_status(&id);
                Ok(())
            })),
        );
    }
}

fn reload_unless_draft(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    let (id, target) = (id.clone(), wv.clone());
    check_draft(wv, move |draft| {
        let reload = with(|h| {
            let reload = !draft && h.is_away(&id);
            if let Some(e) = h.entry_mut(&id) {
                if reload {
                    e.timer.refreshed();
                } else {
                    e.timer.postpone();
                }
            }
            reload
        });
        if reload {
            cover::reload(&id, generation, &target);
        }
    });
}

/// バッジが出ているカラムだけ、新着を数え直す
pub(super) fn recheck_badges() {
    let shown: Vec<_> = with(|h| {
        h.entries
            .iter()
            .filter(|e| e.page.new_items > 0 && !e.suspended && !e.page.loading)
            .filter_map(|e| {
                e.view()
                    .map(|v| (e.column.id.clone(), v.generation, v.wv.clone()))
            })
            .collect()
    });
    for (id, generation, wv) in shown {
        check_new_items(&id, generation, &wv);
    }
}

fn check_new_items(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    let id = id.clone();
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(scheduler::NEW_ITEMS_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                let Some(count) = err
                    .is_ok()
                    .then(|| scheduler::parse_count(&result))
                    .flatten()
                else {
                    return Ok(());
                };
                let seen = with(|h| {
                    let e = h.entry_mut(&id)?;
                    if !e.view().is_some_and(|v| v.generation == generation) {
                        return None;
                    }
                    let notify = e.column.notify;
                    let mut o = scheduler::observe(&mut e.timer, count, notify);
                    e.page.new_items = o.count;
                    let column = e.column.clone();
                    let now = std::time::Instant::now();
                    o.notify = o.notify && h.announced.admit(&column, o.count, now);
                    if o.notify {
                        h.held.retain(|held| held != &id);
                        if h.is_quiet() {
                            h.held.push(id.clone());
                            o.notify = false;
                        }
                    }
                    Some(o)
                });
                if let Some(o) = seen {
                    emit_status(&id);
                    if o.notify {
                        if let Some(app) = super::app() {
                            super::notify::show(&app, &id, o.count);
                        }
                    }
                }
                Ok(())
            })),
        );
    }
}

// ---------------------------------------------------------------- 休止・再開・破棄

/// 休止する。`IsVisible = false` にしてから `TrySuspend` を呼ぶ（WebView2 の決まり）
pub(super) fn suspend(id: &ColumnId) {
    cover::lift(id);
    let Some(v) = with(|h| {
        let e = h.entry_mut(id)?;
        e.applied_visible = false;
        e.view().cloned()
    }) else {
        return;
    };
    let id = id.clone();
    unsafe {
        let _ = v.ctl.SetIsVisible(false);
        let Ok(wv3) = v.wv.cast::<ICoreWebView2_3>() else {
            return;
        };
        let generation = v.generation;
        let _ = wv3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
            move |err, ok| {
                if err.is_ok() && ok {
                    // 休止の完了を待っている間に見える位置へ戻っていたら、休止したままにせず再開する
                    let resume = with(|h| {
                        let e = h.entry_mut(&id)?;
                        let v = e.view().filter(|v| v.generation == generation)?.clone();
                        if matches!(e.life, Lifecycle::Suspended { .. }) {
                            e.suspended = true;
                            None
                        } else {
                            Some(v.wv)
                        }
                    });
                    if let Some(wv) = resume {
                        if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
                            let _ = wv3.Resume();
                        }
                    }
                }
                Ok(())
            },
        )));
    }
}

pub(super) fn resume(id: &ColumnId) {
    let Some(wv) = with(|h| {
        let e = h.entry_mut(id)?;
        if !std::mem::replace(&mut e.suspended, false) {
            return None;
        }
        e.view().map(|v| v.wv.clone())
    }) else {
        return;
    };
    unsafe {
        if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
            let _ = wv3.Resume();
        }
    }
}

/// WebView を閉じる。URL は `Column` に残っているので、`create` で同じページから復元できる
pub(super) fn destroy(id: &ColumnId) {
    cover::lift(id);
    let old = with(|h| {
        if h.last_focus.as_ref() == Some(id) {
            h.last_focus = None;
        }
        let e = h.entry_mut(id)?;
        e.reload_asked = None;
        let old = std::mem::replace(&mut e.slot, Slot::Empty);
        e.suspended = false;
        e.draft = false;
        e.page.url = None;
        e.applied_bounds = None;
        e.applied_visible = false;
        e.page.loading = false;
        e.page.can_go_back = false;
        e.page.can_go_forward = false;
        match old {
            Slot::Ready(v) => Some(v),
            _ => None,
        }
    });
    if let Some(v) = old {
        unsafe {
            let _ = v.ctl.Close();
        }
    }
    super::reconcile(id);
}

/// プロファイルのログイン情報（Cookie など）を消す（architecture.md §4.7）。
/// そのプロファイルを使うカラムは、先に閉じてある
pub(super) fn delete_profile(profile_id: &str) {
    let profile = with(|h| h.profiles.remove(profile_id));
    let deleted = match profile {
        Some(p) => unsafe {
            p.cast::<ICoreWebView2Profile8>()
                .and_then(|p| p.Delete())
                .is_ok()
        },
        None => false,
    };
    if !deleted {
        // WebView を 1 度も作っていないプロファイルは、フォルダを直接消す
        if let Some(dir) = env::profile_dir(profile_id) {
            if dir.exists() && std::fs::remove_dir_all(&dir).is_err() {
                notice(
                    None,
                    tr(
                        "プロファイルのログイン情報を削除できませんでした",
                        "Couldn’t delete the profile’s login data",
                    )
                    .into(),
                );
            }
        }
    }
}

/// 新しいプロファイルを作る前に、同じ名前の古いフォルダ（削除し損ねたログイン情報）を消す
pub(super) fn purge_stale_profile_dir(profile_id: &str) {
    if let Some(dir) = env::profile_dir(profile_id) {
        if dir.exists() && std::fs::remove_dir_all(&dir).is_err() {
            notice(
                None,
                tr(
                    "古いログイン情報を削除できませんでした",
                    "Couldn’t delete old login data",
                )
                .into(),
            );
        }
    }
}
