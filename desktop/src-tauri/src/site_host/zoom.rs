//! カラムの拡大率：設定を WebView に反映し、利用者が変えた値を設定に覚える。

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;

use crate::state::AppState;
use crate::workspace::{ColumnId, WorkspaceCommand};

use super::with;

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
pub(super) fn on_zoom_changed(id: &ColumnId, generation: u64, ctl: &ICoreWebView2Controller) {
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
