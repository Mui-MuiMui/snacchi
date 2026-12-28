//! 1 カラム分の WebView2：作成、イベントの受け取り、休止、破棄（architecture.md §4.1、§4.4）。
//!
//! WebView は 1 つの環境（`env`）を共有し、プロファイルの名前だけで Cookie が分かれる。
//! サイト用の WebView には Tauri の IPC を入れない（このファイルは Tauri の WebView を作らない。
//! `AddScriptToExecuteOnDocumentCreated` で入れるのは、アダプタと、変換中かどうかを覚えるスクリプト（`keys`）だけ）。
//! ページから WebView2 へのメッセージ（`chrome.webview.postMessage`）は、カラムの横スクロールの幅だけを受け付ける。

use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{Interface, HSTRING, PWSTR},
    Win32::Foundation::RECT,
};

use crate::adapter_bridge::parse_scroll;
use crate::lang::tr;
use crate::lifecycle::Lifecycle;
use crate::workspace::ColumnId;

use super::navigation::{
    on_history_changed, on_navigation_completed, on_navigation_starting, on_new_window,
    on_source_changed,
};
use super::zoom::{apply_zoom, on_zoom_changed};
use super::{
    adapters, context_menu, cover, emit_status, env, notice, recovery, with, Page, Slot, View,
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

/// 作り直されていない（同じ世代の）WebView の状態だけを書き換えて、変わっていれば UI に知らせる
pub(super) fn update_page(id: &ColumnId, generation: u64, f: impl FnOnce(&mut Page)) {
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
