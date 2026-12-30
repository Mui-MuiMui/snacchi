pub mod adapter_bridge;
mod autostart;
mod commands;
mod favicon;
pub mod ipc;
pub mod lang;
mod launch;
pub mod lifecycle;
pub mod media;
mod paths;
pub mod post_link;
mod read_later;
mod registry;
pub mod scheduler;
mod single_instance;
mod site_host;
pub mod state;
mod sync;
mod toast_identity;
mod tray;
mod update;
mod web_address;
pub mod workspace;

use tauri::{Manager, WebviewWindowBuilder, WindowEvent};
use windows::Win32::Foundation::HWND;

use single_instance::Instance;
use state::AppState;

pub fn run() {
    lang::read_os();
    let request = launch::pick(
        std::env::args_os()
            .skip(1)
            .map(|a| a.to_string_lossy().into()),
    );
    let Some(instance) = Instance::claim(&paths::instance_name(), &request.to_text()) else {
        return; // すでに動いているほうに任せた
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .register_uri_scheme_protocol("later", |ctx, request| {
            read_later::serve_thumb(ctx.app_handle(), request.uri().path())
        })
        .setup(move |app| {
            autostart::follow_exe();
            // できなくても、通知が出ないだけ。次に起動したときにまた試す
            let _ = toast_identity::register(app.handle());
            // 設定は `%APPDATA%\<識別子>\workspace.json`（architecture.md §4.7）
            let config_root = paths::config_root(app.handle())?;
            let state = AppState::load(&config_root);
            let workspace = state.snapshot();
            app.manage(state);
            app.manage(read_later::ReadLater::load(&config_root));
            app.manage(sync::Sync::load(&config_root));
            sync::init(app.handle());
            app.manage(update::Updater::default());
            update::init(app.handle());

            let config = app.config().app.windows.first().ok_or(lang::tr(
                "main ウィンドウの設定がありません",
                "The main window isn’t configured",
            ))?;
            let mut builder = WebviewWindowBuilder::from_config(app.handle(), config)?;
            if let Some(dir) = paths::shell_data_dir() {
                builder = builder.data_directory(dir);
            }
            let window = builder
                .initialization_script(site_host::TRACK_COMPOSING_SCRIPT)
                .build()?;
            let main = HWND(window.hwnd()?.0);
            site_host::init(app.handle(), main, &workspace);
            site_host::listen_for_notification_clicks(app.handle());
            window.with_webview(|w| site_host::adopt_shell(w.controller()))?;

            instance.listen(app.handle());
            app.manage(instance);
            app.manage(launch::Pending::new(request));
            tray::set(app.handle(), workspace.settings.close_to_tray);

            let handle = app.handle().clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Focused(true) => site_host::window_focused(),
                WindowEvent::Moved(_) => site_host::window_moved(),
                // 終わる前に、保存していない URL を書き出す
                WindowEvent::CloseRequested { api, .. } => {
                    let state = handle.state::<AppState>();
                    let _ = state.flush();
                    if state.snapshot().settings.close_to_tray && tray::hide_window(&handle) {
                        api.prevent_close();
                    } else {
                        handle.state::<Instance>().ending();
                    }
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
            commands::reload_column,
            commands::focus_column,
            commands::focus_shell,
            commands::open_copied_url,
            commands::open_url,
            commands::search,
            commands::get_read_later,
            commands::open_read_later,
            commands::remove_read_later,
            commands::edit_later_tags,
            commands::get_sync,
            commands::set_sync,
            commands::show_sync_qr,
            commands::remove_sync_device,
            commands::take_launch_url,
            commands::parse_web_address,
            commands::fetch_favicon,
            commands::pick_folder,
            commands::export_settings,
            commands::pick_settings_file,
            commands::get_os_lang,
            commands::get_update,
            commands::check_update,
            commands::start_update,
            commands::postpone_update,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .build(tauri::generate_context!())
        .expect("snacchi の起動に失敗しました")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested { .. } => app.state::<Instance>().ending(),
            tauri::RunEvent::Exit => {
                // 先に手放さないと、更新して起動した exe が、終わりかけのこちらを開こうとして終わってしまう
                app.state::<Instance>().release();
                update::relaunch(app);
            }
            _ => {}
        });
}
