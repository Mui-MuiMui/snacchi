pub mod adapter_bridge;
mod commands;
pub mod ipc;
pub mod lifecycle;
pub mod media;
mod paths;
pub mod scheduler;
mod site_host;
pub mod state;
pub mod workspace;

use tauri::{Manager, WindowEvent};
use windows::Win32::Foundation::HWND;

use state::AppState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            // 設定は `%APPDATA%\<識別子>\workspace.json`（architecture.md §4.7）
            let state = AppState::load(&paths::config_root(app.handle())?);
            let workspace = state.snapshot();
            app.manage(state);

            let window = app
                .get_webview_window("main")
                .ok_or("main ウィンドウがありません")?;
            let main = HWND(window.hwnd()?.0);
            site_host::init(app.handle(), main, &workspace);
            site_host::listen_for_notification_clicks(app.handle());

            let handle = app.handle().clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Focused(true) => site_host::window_focused(),
                WindowEvent::Moved(_) => site_host::window_moved(),
                // 終わる前に、保存していない URL を書き出す
                WindowEvent::CloseRequested { .. } => {
                    let _ = handle.state::<AppState>().flush();
                }
                _ => {}
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_workspace,
            commands::apply,
            commands::report_layout,
            commands::navigate,
            commands::set_overlay,
            commands::shell_clicked,
            commands::pick_folder,
        ])
        .run(tauri::generate_context!())
        .expect("snacchi の起動に失敗しました");
}
