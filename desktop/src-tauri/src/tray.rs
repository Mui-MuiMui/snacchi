//! タスクトレイのアイコンと、ウィンドウの出し入れ。メインスレッドで呼ぶ。

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::lang::tr;
use crate::site_host;

const ID: &str = "main";
const OPEN: &str = "open";
const QUIT: &str = "quit";

static NEWS: AtomicBool = AtomicBool::new(false);

/// 設定に合わせて、アイコンを出すか消す。出ていれば、いまの言語にする
pub fn set(app: &AppHandle, on: bool) {
    if !on {
        app.remove_tray_by_id(ID);
    } else if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_menu(menu(app).ok());
        let _ = tray.set_tooltip(Some(tooltip(NEWS.load(Ordering::Relaxed))));
    } else {
        // 出せなかったら、閉じるときにもう一度試す（`hide_window`）
        let _ = create(app);
    }
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, OPEN, tr("開く", "Open"), true, None::<&str>)?,
            &MenuItem::with_id(app, QUIT, tr("終了", "Quit"), true, None::<&str>)?,
        ],
    )
}

fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = menu(app)?;
    let news = NEWS.load(Ordering::Relaxed);
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip(tooltip(news))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => open_window(app),
            QUIT => {
                let _ = app.state::<crate::state::AppState>().flush();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_window(tray.app_handle());
            }
        });
    if let Some(icon) = icon(app, news) {
        tray = tray.icon(icon);
    }
    tray.build(app).map(|_| ())
}

fn tooltip(news: bool) -> &'static str {
    if news {
        tr("snacchi（新着あり）", "snacchi (new posts)")
    } else {
        "snacchi"
    }
}

/// 新着があるかどうかを、アイコンの点で見せる
pub fn show_news(app: &AppHandle, news: bool) {
    if NEWS.swap(news, Ordering::Relaxed) == news {
        return;
    }
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_icon(icon(app, news));
        let _ = tray.set_tooltip(Some(tooltip(news)));
    }
}

fn icon(app: &AppHandle, news: bool) -> Option<Image<'static>> {
    let base = app.default_window_icon()?;
    let (width, height) = (base.width(), base.height());
    let mut rgba = base.rgba().to_vec();
    if news {
        draw_dot(&mut rgba, width, height);
    }
    Some(Image::new_owned(rgba, width, height))
}

const DOT: [u8; 3] = [0xF0, 0x44, 0x38];

/// 右上に点を描く。アイコンの絵と混ざらないように、周りを透明に抜く
fn draw_dot(rgba: &mut [u8], width: u32, height: u32) {
    let radius = width as f32 * 0.25;
    let (cx, cy) = (width as f32 - radius, radius);
    for (i, px) in rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
        .take((width * height) as usize)
    {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let far = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
        let dot = (radius - far + 0.5).clamp(0.0, 1.0);
        let gap = (radius * 1.25 - far + 0.5).clamp(0.0, 1.0);
        if dot > 0.0 {
            px[..3].copy_from_slice(&DOT);
            px[3] = (dot * 255.0) as u8;
        } else {
            px[3] = (f32::from(px[3]) * (1.0 - gap)) as u8;
        }
    }
}

pub fn open_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    site_host::set_in_tray(false);
    let _ = window.set_focus();
}

/// ウィンドウを隠して、タスクトレイに残す。アイコンを出せなければ何もせず、false を返す
pub fn hide_window(app: &AppHandle) -> bool {
    set(app, true);
    let (Some(window), Some(_)) = (app.get_webview_window("main"), app.tray_by_id(ID)) else {
        return false;
    };
    site_host::set_in_tray(true);
    window.hide().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_changes_only_the_top_right_corner() {
        let mut rgba = [10, 20, 30, 255].repeat(32 * 32);
        draw_dot(&mut rgba, 32, 32);
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&rgba[(y * 32 + x) * 4..][..4]).unwrap();
        assert_eq!(at(24, 8), [DOT[0], DOT[1], DOT[2], 255]);
        assert_eq!(at(12, 8)[3], 255);
        assert!(at(15, 8)[3] < 255, "点の周りは抜く");
        assert_eq!(at(2, 30), [10, 20, 30, 255]);
    }
}
