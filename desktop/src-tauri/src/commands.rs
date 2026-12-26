//! 枠の UI との境界（architecture.md §4.3）。ここに置くのは入口だけで、処理は workspace・state・site_host が持つ。
//!
//! 同期のコマンドは Tauri がメインスレッドで動かす。`site_host` はメインスレッド専用なので、
//! WebView に触るコマンドは `async` にしない。

use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

use crate::ipc::{
    event, ColumnRect, CopiedUrl, Cutout, LayoutReport, NavigateAction, Notice, Rect, UpdateState,
};
use crate::post_link;
use crate::site_host;
use crate::state::AppState;
use crate::update;
use crate::web_address::{self, WebAddress};
use crate::workspace::{ColumnId, Workspace, WorkspaceCommand};

fn notify(app: &AppHandle, message: String) {
    let _ = app.emit(
        event::NOTICE,
        Notice {
            column: None,
            message,
            failed: false,
        },
    );
}

/// 起動時に全体を取る
#[tauri::command]
pub fn get_workspace(app: AppHandle, state: State<AppState>) -> Workspace {
    // UI が聞き始めてから知らせる（`useShell` は、イベントを聞き始めてからこれを呼ぶ）
    if let Some(message) = state.take_startup_notice() {
        notify(&app, message);
    }
    state.snapshot()
}

/// `WorkspaceCommand` を適用する。変わったら `workspace_changed` を送り、WebView に反映する
#[tauri::command]
pub fn apply(app: AppHandle, state: State<AppState>, cmd: WorkspaceCommand) -> Result<(), String> {
    run(&app, &state, cmd)
}

/// 命令を適用して、WebView と枠の UI に知らせる。UI からの命令と、サイトの上の操作（拡大率）の両方が通る
pub(crate) fn run(app: &AppHandle, state: &AppState, cmd: WorkspaceCommand) -> Result<(), String> {
    match state.apply(cmd) {
        Ok((workspace, changes, save_error)) => {
            site_host::apply_changes(&changes);
            if !changes.is_empty() {
                let _ = app.emit(event::WORKSPACE_CHANGED, &workspace);
            }
            if let Some(e) = save_error {
                notify(app, e.to_string());
            }
            Ok(())
        }
        Err(e) => {
            notify(app, e.to_string());
            Err(e.to_string())
        }
    }
}

/// 各カラム本体の位置と大きさ。ResizeObserver とスクロールのたびに送られる
#[tauri::command]
pub fn report_layout(rects: Vec<ColumnRect>, viewport: Rect, cutouts: Vec<Cutout>) {
    site_host::report_layout(LayoutReport {
        rects,
        viewport,
        cutouts,
    });
}

/// 戻る／進む／再読み込み／URL を開く
#[tauri::command]
pub fn navigate(column: ColumnId, action: NavigateAction) {
    site_host::navigate(&column, action);
}

/// ダイアログの開閉。開いている間はサイト用 WebView を隠す
#[tauri::command]
pub fn set_overlay(open: bool) {
    site_host::set_overlay(open);
}

/// 枠の UI がクリックされた（最小化から戻したときの入力先の判断に使う）
#[tauri::command]
pub fn shell_clicked() {
    site_host::shell_clicked();
}

/// 動作確認では、普段のクリップボードに触らないように、環境変数 `SNACCHI_CLIPBOARD_FILE` のファイルから読む
#[cfg(debug_assertions)]
fn clipboard_text(app: &AppHandle) -> String {
    match std::env::var_os("SNACCHI_CLIPBOARD_FILE") {
        Some(f) => std::fs::read_to_string(f).unwrap_or_default(),
        None => read_clipboard(app),
    }
}

#[cfg(not(debug_assertions))]
fn clipboard_text(app: &AppHandle) -> String {
    read_clipboard(app)
}

fn read_clipboard(app: &AppHandle) -> String {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().read_text().unwrap_or_default()
}

/// コピーしてある URL を、そのサイトのカラムで開く。複数あれば、どれで開くかを UI で選んでもらう。クリップボードは、これが呼ばれたときだけ読む
#[tauri::command]
pub fn open_copied_url(app: AppHandle) -> CopiedUrl {
    let text = clipboard_text(&app);
    let Some((site, url)) = post_link::find(&text) else {
        notify(
            &app,
            "X・Pommu・Chiact の URL がコピーされていません".into(),
        );
        return CopiedUrl::None;
    };
    match site_host::columns_of(site).as_slice() {
        [] => CopiedUrl::NoColumn { site, url },
        [only] => {
            site_host::open_link(only, url);
            CopiedUrl::Opening
        }
        _ => CopiedUrl::Choose { site, url },
    }
}

/// 選んだカラムで URL を開く。書きかけの文があれば、`confirm_open` で確かめる
#[tauri::command]
pub fn open_url(column: ColumnId, url: String) {
    site_host::open_link(&column, url);
}

/// カラムの追加で入れた URL を読み取る
#[tauri::command]
pub fn parse_web_address(text: String) -> WebAddress {
    web_address::parse(&text)
}

/// 起動時の確認の結果。UI が聞き始める前に終わっていることがあるので、取りに来てもらう
#[tauri::command]
pub fn get_update(updater: State<update::Updater>) -> UpdateState {
    updater.state()
}

/// 新しい版に入れ替えて起動し直す。`lose_drafts` は、書きかけの文が消えてよいと利用者が答えたとき
#[tauri::command]
pub fn start_update(app: AppHandle, lose_drafts: bool) {
    update::start(&app, lose_drafts);
}

/// 新しい版を知らせるダイアログで「あとで」を押した
#[tauri::command]
pub fn postpone_update(app: AppHandle) {
    update::postpone(&app);
}

/// 保存先フォルダを選ぶ。選ばなかったら `None`
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<String> {
    use tauri::Manager;
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}
