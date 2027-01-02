//! 右クリック：アダプタを呼んで標準メニューに項目を足す（architecture.md §4.5）。

use tauri::{Emitter, Manager};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, HSTRING, PWSTR},
    Win32::{Foundation::POINT, System::Com::IStream},
};

use crate::adapter_bridge::{parse_press, press_script, FailReason, PostRef, Preview, Resolved};
use crate::ipc::event;
use crate::lang::tr;
use crate::media::{request_save, request_thumb, SaveRequest};
use crate::read_later::{ReadLater, Saved};
use crate::sync;
use crate::workspace::ColumnId;

use super::menu::{css_point, items_for, MenuAction, MenuItem};
use super::{app, notice, with};

/// `ContextMenuRequested`。メニューの表示を待たせて（deferral）、アダプタの答えが出てから項目を足す
pub(super) unsafe fn on_requested(
    id: &ColumnId,
    generation: u64,
    wv: &ICoreWebView2,
    args: &ICoreWebView2ContextMenuRequestedEventArgs,
) -> windows::core::Result<()> {
    unsafe {
        let site = with(|h| {
            h.entry(id)
                .filter(|e| e.view().is_some_and(|v| v.generation == generation))
                .map(|e| (e.column.site, e.view().map(|v| v.ctl.clone())))
        });
        let Some((site, Some(ctl))) = site else {
            return Ok(());
        };

        let mut location = POINT::default();
        args.Location(&mut location)?;
        let mut zoom = 1.0;
        ctl.ZoomFactor(&mut zoom)?;
        let (x, y) = css_point((location.x, location.y), zoom);
        let Some(script) = press_script(x, y) else {
            return Ok(());
        };

        if site.blocks_image_saving() {
            remove_image_items(args)?;
        }

        let deferral = args.GetDeferral()?;
        let on_start_failure = deferral.clone();
        let args = args.clone();
        let id = id.clone();
        let wv_for_menu = wv.clone();
        let started = wv.ExecuteScript(
            &HSTRING::from(script),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                if err.is_ok() {
                    // 式の値（JSON 文字列）が JSON になって返るので、もう 1 度ほどく
                    let json = serde_json::from_str::<String>(&result).unwrap_or_default();
                    match parse_press(site, &json) {
                        Ok((Resolved::Found { post, hit }, preview)) => {
                            let items = items_for(&post, hit);
                            if items.is_empty() {
                                // 足すものがなければ、区切り線も入れない
                            } else if let Err(e) =
                                insert(&wv_for_menu, &args, &id, &post, &preview, items)
                            {
                                notice(
                                    Some(id.clone()),
                                    tr!(
                                        "メニューに項目を追加できませんでした（{e}）",
                                        "Couldn’t add items to the menu ({e})"
                                    ),
                                );
                            }
                        }
                        // 投稿の上ではない（空白など）。何も足さない
                        Ok((
                            Resolved::NotFound(FailReason::NoPost | FailReason::UnsupportedPage),
                            _,
                        )) => {}
                        // ページの情報が足りない、アダプタがない、返ってきた値が検査を通らない
                        Ok((Resolved::NotFound(_), _)) | Err(_) => {
                            notice(
                                Some(id.clone()),
                                tr("情報を取得できませんでした", "Couldn’t read this post").into(),
                            );
                        }
                    }
                }
                deferral.Complete()?;
                Ok(())
            })),
        );
        // スクリプトを始められなかったときは、メニューを止めたままにしない
        if started.is_err() {
            let _ = on_start_failure.Complete();
        }
    }
    Ok(())
}

/// 標準メニューから、画像を持ち出す項目を外す
unsafe fn remove_image_items(
    args: &ICoreWebView2ContextMenuRequestedEventArgs,
) -> windows::core::Result<()> {
    const NAMES: [&str; 3] = ["saveImageAs", "copyImage", "copyImageLocation"];
    unsafe {
        let menu = args.MenuItems()?;
        let mut count = 0;
        menu.Count(&mut count)?;
        for at in (0..count).rev() {
            let mut name = PWSTR::null();
            menu.GetValueAtIndex(at)?.Name(&mut name)?;
            if NAMES.contains(&take_pwstr(name).as_str()) {
                menu.RemoveValueAtIndex(at)?;
            }
        }
    }
    Ok(())
}

/// 標準メニューの先頭に、snacchi の項目と区切り線を足す
unsafe fn insert(
    wv: &ICoreWebView2,
    args: &ICoreWebView2ContextMenuRequestedEventArgs,
    id: &ColumnId,
    post: &PostRef,
    preview: &Preview,
    items: Vec<MenuItem>,
) -> windows::core::Result<()> {
    unsafe {
        let env9: ICoreWebView2Environment9 =
            wv.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
        let menu = args.MenuItems()?;
        let mut at = 0u32;
        for MenuItem { label, action } in items {
            let item = env9.CreateContextMenuItem(
                &HSTRING::from(label),
                None::<&IStream>,
                COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
            )?;
            if action == MenuAction::Unavailable {
                item.SetIsEnabled(false)?;
            }
            let (id, post, preview) = (id.clone(), post.clone(), preview.clone());
            let mut token = 0i64;
            item.add_CustomItemSelected(
                &CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                    dispatch(&id, &post, &preview, &action);
                    Ok(())
                })),
                &mut token,
            )?;
            menu.InsertValueAtIndex(at, &item)?;
            at += 1;
        }
        let separator = env9.CreateContextMenuItem(
            w!(""),
            None::<&IStream>,
            COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
        )?;
        menu.InsertValueAtIndex(at, &separator)?;
    }
    Ok(())
}

/// 選ばれた項目を実行する。コピーはここで、保存は `media` の入口へ渡す
fn dispatch(id: &ColumnId, post: &PostRef, preview: &Preview, action: &MenuAction) {
    let Some(app) = app() else { return };
    match action {
        MenuAction::CopyUrl(url) => {
            use tauri_plugin_clipboard_manager::ClipboardExt;
            let message = match app.clipboard().write_text(url.clone()) {
                Ok(()) => tr("URL をコピーしました", "URL copied"),
                Err(_) => tr("URL をコピーできませんでした", "Couldn’t copy the URL"),
            };
            notice(Some(id.clone()), message.into());
        }
        MenuAction::ReadLater => {
            let Some(later) = Saved::of(post, preview) else {
                return;
            };
            let url = later.url.clone();
            let message = match app.state::<ReadLater>().add(later) {
                Ok(view) => {
                    let _ = app.emit(event::READ_LATER, view);
                    sync::tell_phones(&app);
                    if let Some(thumb) = &preview.thumb {
                        request_thumb(&app, id, post, thumb.clone(), move |app, jpeg| {
                            // 置けなければ、画像なしで出す
                            if let Ok(Some(view)) = app.state::<ReadLater>().set_thumb(&url, &jpeg)
                            {
                                let _ = app.emit(event::READ_LATER, view);
                                sync::tell_phones(app);
                            }
                        });
                    }
                    tr("「あとで見る」に追加しました", "Saved for later").into()
                }
                Err(e) => tr!("追加できませんでした：{e}", "Couldn’t save it: {e}"),
            };
            notice(Some(id.clone()), message);
        }
        MenuAction::Unavailable => {}
        MenuAction::Save(selection) => request_save(
            &app,
            SaveRequest {
                column: id.clone(),
                post: post.clone(),
                selection: *selection,
            },
        ),
    }
}
