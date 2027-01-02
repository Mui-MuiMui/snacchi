//! 枠の UI との境界（architecture.md §4.3）。ここに置くのは入口だけで、処理は workspace・state・site_host が持つ。
//!
//! 同期のコマンドは Tauri がメインスレッドで動かす。`site_host` はメインスレッド専用なので、
//! WebView に触るコマンドは `async` にしない。

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Component, Path, Prefix};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::WindowsProgramming::DRIVE_REMOTE;

use crate::autostart;
use crate::favicon;
use crate::ipc::{
    event, ColumnRect, CopiedUrl, Cutout, Favicon, LayoutReport, NavigateAction, Notice,
    PickedSettings, Rect, SyncState, UpdateState,
};
use crate::lang::{self, tr, Lang};
use crate::launch;
use crate::media;
use crate::post_link;
use crate::read_later::{LaterList, ReadLater, TagEdit, TagError};
use crate::site_host;
use crate::state::AppState;
use crate::sync::{self, Sync, Theirs};
use crate::tray;
use crate::update;
use crate::web_address::{self, WebAddress};
use crate::workspace::{
    self, Change, ColumnId, ProfileName, SettingsFile, SiteId, Workspace, WorkspaceCommand,
};

/// ページの答えを待つ時間。重いページは、すぐには答えない
const PAGE_ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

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
    let importing = matches!(cmd, WorkspaceCommand::Import { .. });
    let shared = matches!(
        cmd,
        WorkspaceCommand::AddWebColumn { .. }
            | WorkspaceCommand::SetColumnIcon { .. }
            | WorkspaceCommand::CreateProfile { .. }
            | WorkspaceCommand::RenameProfile { .. }
            | WorkspaceCommand::DeleteProfile { .. }
            | WorkspaceCommand::SetSyncFeature { .. }
            | WorkspaceCommand::SetProfileSync { .. }
            | WorkspaceCommand::Import { .. }
    );
    let sent = match &cmd {
        WorkspaceCommand::MoveColumnToSet { set, .. } => Some((set.clone(), true)),
        WorkspaceCommand::CopyColumnToSet { set, .. } => Some((set.clone(), false)),
        _ => None,
    };
    // 同期していない間の削除は、あとでつないだスマホに伝えない
    if let WorkspaceCommand::DeleteProfile { id } = &cmd {
        let profiles = state.snapshot().profiles;
        let gone = profiles.into_iter().find(|p| &p.id == id);
        if let Some(p) = gone.filter(|_| app.state::<Sync>().devices().is_empty()) {
            let (site, name) = (p.site, p.name);
            let profiles = vec![ProfileName { site, name }];
            let off = WorkspaceCommand::SetProfileSync {
                profiles,
                on: false,
            };
            let _ = state.apply(off);
        }
    }
    match state.apply(cmd) {
        Ok((workspace, changes, save_error)) => {
            site_host::apply_changes(&changes);
            for change in &changes {
                if let Change::SettingsUpdated { settings } = change {
                    lang::follow(settings.language);
                    tray::set(app, settings.close_to_tray);
                }
            }
            if !changes.is_empty() {
                let _ = app.emit(event::WORKSPACE_CHANGED, &workspace);
            }
            choices_changed(app, &workspace, &changes);
            if shared && !changes.is_empty() {
                sync::tell_phones(app);
            }
            if let Some((set, moved)) = sent.filter(|_| !changes.is_empty()) {
                if let Some(set) = workspace.sets.iter().find(|s| s.id == set) {
                    let name = &set.name;
                    let done = if moved {
                        tr!("「{name}」に移動しました", "Moved to “{name}”")
                    } else {
                        tr!("「{name}」にコピーしました", "Copied to “{name}”")
                    };
                    notify(app, done);
                }
            }
            if let Some(message) = workspace.kept_notice().filter(|_| importing) {
                notify(app, message);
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

/// 同期した端末で、あとから変えたものに合わせて、この PC のものを返す。`None` は、送ってこない 1.3.1 までのスマホ。メインスレッドで呼ぶ
pub(crate) fn take_shared(app: &AppHandle, theirs: Option<Theirs>) -> Theirs {
    let state = app.state::<AppState>();
    let Some((choices, profiles)) = theirs else {
        let workspace = state.snapshot();
        return (workspace.sync.clone(), workspace.shared_profiles());
    };
    let (workspace, changes, save_error) = state.take_shared(&choices, &profiles);
    site_host::apply_changes(&changes);
    choices_changed(app, &workspace, &changes);
    if !changes.is_empty() {
        let _ = app.emit(event::WORKSPACE_CHANGED, &workspace);
    }
    if let Some(e) = save_error {
        notify(app, e.to_string());
    }
    (workspace.sync.clone(), workspace.shared_profiles())
}

/// 「あとで見る」の同期をオフにしたら、スマホに伝えるための削除の記録を捨てる
fn choices_changed(app: &AppHandle, workspace: &Workspace, changes: &[Change]) {
    if changes.contains(&Change::SyncUpdated) && !workspace.sync.later.on {
        let _ = app.state::<ReadLater>().forget_deleted();
    }
}

/// 「あとで見る」の削除を伝えるスマホ
fn later_devices(app: &AppHandle) -> BTreeSet<String> {
    if app.state::<AppState>().snapshot().sync.later.on {
        app.state::<Sync>().devices()
    } else {
        BTreeSet::new()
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

/// キーでの再読み込み。書きかけの文があれば、`confirm_reload` で確かめる
#[tauri::command]
pub fn reload_column(column: ColumnId) {
    site_host::reload_checked(&column);
}

/// カラムのサイトへ入力先を移す。まだ見えていなければ、見えたときに移す
#[tauri::command]
pub fn focus_column(column: ColumnId) {
    site_host::focus_column(&column);
}

/// 枠の UI へ入力先を移す。サイトに入力先があるままダイアログを開くと、打った文字がサイトに入るため
#[tauri::command]
pub fn focus_shell() {
    site_host::focus_shell();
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
            tr(
                "対応サイトの URL がコピーされていません",
                "No URL from a supported site has been copied",
            )
            .into(),
        );
        return CopiedUrl::None;
    };
    open_in_column(site, url)
}

/// 起動のときに渡された URL を 1 つ開く。流れは `open_copied_url` と同じ。もうなければ `None`
#[tauri::command]
pub fn take_launch_url(app: AppHandle, pending: State<launch::Pending>) -> Option<CopiedUrl> {
    let request = pending.take()?;
    let Some((site, url)) = launch::supported(&request.url) else {
        notify(
            &app,
            tr(
                "対応サイトの URL ではないため、開けませんでした",
                "Couldn’t open the URL because the site isn’t supported",
            )
            .into(),
        );
        return Some(CopiedUrl::None);
    };
    let Some(column) = request.column else {
        return Some(open_in_column(site, url));
    };
    let found = site_host::site_of(&column);
    if found == Some(site) {
        site_host::open_link(&column, url);
        return Some(CopiedUrl::Opening);
    }
    let reason = why_not(&column, found);
    let columns = site_host::columns_of(site);
    if columns.is_empty() {
        notify(&app, reason);
        return Some(CopiedUrl::NoColumn { site, url });
    }
    // 1 つしかなくても、別のアカウントで勝手に開かないように、選んでもらう
    Some(CopiedUrl::Choose {
        site,
        url,
        columns,
        reason: Some(reason),
    })
}

/// 指定されたカラムで開けない理由。`found` は、そのカラムのサイト
fn why_not(ColumnId(id): &ColumnId, found: Option<SiteId>) -> String {
    match found.map(site_host::site_name) {
        _ if id.is_empty() => tr(
            "「--column」の ID を読み取れませんでした",
            "Couldn’t read the ID after “--column”",
        )
        .into(),
        Some(name) => tr!(
            "ID「{id}」は {name} のカラムなので、この URL を開けません",
            "The column with ID “{id}” is for {name}, so it can’t open this URL"
        ),
        None => tr!(
            "ID「{id}」のカラムがありません",
            "There’s no column with ID “{id}”"
        ),
    }
}

fn open_in_column(site: SiteId, url: String) -> CopiedUrl {
    match site_host::columns_of(site).as_slice() {
        [] => CopiedUrl::NoColumn { site, url },
        [only] => {
            site_host::open_link(only, url);
            CopiedUrl::Opening
        }
        many => CopiedUrl::Choose {
            site,
            url,
            columns: many.to_vec(),
            reason: None,
        },
    }
}

/// 選んだカラムで URL を開く。書きかけの文があれば、`confirm_open` で確かめる
#[tauri::command]
pub fn open_url(column: ColumnId, url: String) {
    site_host::open_link(&column, url);
}

/// 選んだカラムで、それぞれのサイトの検索のページを 1 回ずつ開く。書きかけの文があるカラムは、`confirm_open` で確かめる
#[tauri::command]
pub fn search(columns: Vec<ColumnId>, query: String) {
    site_host::search(&columns, &query);
}

/// 起動時に「あとで見る」の一覧を取る。変わったら `read_later` が届く
#[tauri::command]
pub fn get_read_later(app: AppHandle, list: State<ReadLater>) -> LaterList {
    if let Some(message) = list.take_notice() {
        notify(&app, message);
    }
    list.view()
}

/// 一覧の投稿を、そのサイトのカラムで開く。流れは `open_copied_url` と同じ
#[tauri::command]
pub fn open_read_later(app: AppHandle, url: String) -> CopiedUrl {
    let Some((site, url)) = post_link::normalize(&url) else {
        notify(
            &app,
            tr("開けない URL です", "This URL can’t be opened").into(),
        );
        return CopiedUrl::None;
    };
    open_in_column(site, url)
}

#[tauri::command]
pub fn remove_read_later(app: AppHandle, list: State<ReadLater>, url: String) {
    match list.remove(&url, later_devices(&app)) {
        Ok(view) => {
            sync::tell_phones(&app);
            let _ = app.emit(event::READ_LATER, view);
        }
        Err(e) => notify(
            &app,
            tr!("削除できませんでした：{e}", "Couldn’t remove it: {e}"),
        ),
    }
}

/// 「あとで見る」のタグを変える。変わったら `read_later` が届く
#[tauri::command]
pub fn edit_later_tags(app: AppHandle, list: State<ReadLater>, edit: TagEdit) {
    let message = match list.edit_tags(&edit, later_devices(&app)) {
        Ok(view) => {
            sync::tell_phones(&app);
            let _ = app.emit(event::READ_LATER, view);
            return;
        }
        Err(TagError::Duplicate) => tr(
            "同じ名前のタグがあります",
            "A tag with this name already exists",
        )
        .into(),
        Err(TagError::Io(e)) => tr!(
            "タグを変えられませんでした：{e}",
            "Couldn’t change the tag: {e}"
        ),
    };
    notify(&app, message);
}

/// 「あとで見る」の同期。変わったら `sync` が届く
#[tauri::command]
pub fn get_sync(sync: State<Sync>) -> SyncState {
    sync.state()
}

#[tauri::command]
pub fn set_sync(app: AppHandle, on: bool) {
    let result = sync::set_on(&app, on);
    sync_changed(&app, result);
}

/// スマホで読み取る QR コードを出す。閉じると、そのコードではつなげなくなる
#[tauri::command]
pub fn show_sync_qr(app: AppHandle, show: bool) {
    sync::show_qr(&app, show);
    sync::emit(&app);
}

#[tauri::command]
pub fn remove_sync_device(app: AppHandle, id: String) {
    let result = sync::remove_device(&app, &id);
    sync_changed(&app, result);
}

fn sync_changed(app: &AppHandle, result: std::io::Result<()>) {
    if let Err(e) = result {
        let message = tr!(
            "同期の設定を保存できませんでした：{e}",
            "Couldn’t save the sync settings: {e}"
        );
        notify(app, message);
    }
    sync::emit(app);
}

/// カラムの追加で入れた URL を読み取る
#[tauri::command]
pub fn parse_web_address(text: String) -> WebAddress {
    web_address::parse(&text)
}

/// 設定が「OS に合わせる」のときの言語
#[tauri::command]
pub fn get_os_lang() -> Lang {
    lang::Language::System.resolve()
}

/// 起動時の確認の結果。UI が聞き始める前に終わっていることがあるので、取りに来てもらう
#[tauri::command]
pub fn get_update(updater: State<update::Updater>) -> UpdateState {
    updater.state()
}

/// 設定の「更新を確認」。新しい版があれば `true` で、`update` イベントも届く
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<bool, String> {
    let checked = tauri::async_runtime::spawn_blocking(move || update::check_now(&app)).await;
    match checked {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    }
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

#[tauri::command]
pub fn get_autostart() -> bool {
    autostart::is_on()
}

/// 変えたあとの状態を返す
#[tauri::command]
pub fn set_autostart(app: AppHandle, on: bool) -> bool {
    if let Err(e) = autostart::set(on) {
        notify(
            &app,
            tr!(
                "設定を変更できませんでした：{e}",
                "Couldn’t change the setting: {e}"
            ),
        );
    }
    autostart::is_on()
}

/// いま開いているページのファビコン。候補の `skip` 番目から探し、なければ `None`（知らせは UI が出す）
#[tauri::command]
pub async fn fetch_favicon(app: AppHandle, column: ColumnId, skip: u32) -> Option<Favicon> {
    let found = tauri::async_runtime::spawn_blocking(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            site_host::page_icons(&column, move |icons, user_agent| {
                let _ = tx.send((icons, user_agent));
            });
        })
        .ok()?;
        let (icons, user_agent) = rx.recv_timeout(PAGE_ANSWER_TIMEOUT).ok()?;
        favicon::fetch(icons, skip, &user_agent)
    });
    found.await.ok().flatten()
}

/// 保存先フォルダを選ぶ。選ばなかったら `None`
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<String> {
    file_dialog(&app)
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

/// カラムと設定を、選んだ場所に書き出す
#[tauri::command]
pub async fn export_settings(app: AppHandle) {
    let picked = settings_dialog(&app)
        .set_file_name(format!("snacchi-settings-{}.json", media::today()))
        .blocking_save_file()
        .and_then(|p| p.into_path().ok());
    let Some(path) = picked else { return };
    let file = SettingsFile::of(&app.state::<AppState>().snapshot());
    let result = file
        .to_json()
        .map_err(|e| e.to_string())
        .and_then(|json| workspace::write_atomically(&path, &json).map_err(|e| e.to_string()));
    notify(
        &app,
        match result {
            Ok(()) => tr!("書き出しました：{}", "Exported: {}", path.display()),
            Err(e) => tr!("書き出せませんでした：{e}", "Couldn’t export: {e}"),
        },
    );
}

/// 書き出したファイルを選んで読む。まだ何も変えない（UI が確かめてから `Import` を送る）。
/// 選ばなかったときと、読み込めないファイルのときは `None`（知らせは出してある）
#[tauri::command]
pub async fn pick_settings_file(app: AppHandle) -> Option<PickedSettings> {
    let path = settings_dialog(&app)
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())?;
    match read_settings_file(&path, app.state::<AppState>().snapshot()) {
        Ok(picked) => Some(picked),
        Err(e) => {
            notify(
                &app,
                tr!("読み込めませんでした：{e}", "Couldn’t import: {e}"),
            );
            None
        }
    }
}

/// 設定ファイルは、カラムのアイコンを入れても 1 MB ほど。違うファイルを選んでも、丸ごと読み込まないようにする
const MAX_SETTINGS_FILE_BYTES: u64 = 8 * 1024 * 1024;

fn read_settings_file(path: &Path, mut now: Workspace) -> Result<PickedSettings, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX_SETTINGS_FILE_BYTES).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    let mut file =
        SettingsFile::parse(&String::from_utf8_lossy(&bytes)).map_err(|e| e.to_string())?;
    // この PC のドライブにあるフォルダだけを使う。別の PC で書き出したものなど、ここにないフォルダは使わない
    file.settings.windows_save_root = file
        .settings
        .windows_save_root
        .filter(|root| on_local_drive(Path::new(root)) && Path::new(root).is_dir());
    let closes_hidden = now.kept.columns.len() as u32;
    let closes = now.columns.len() as u32 + closes_hidden;
    now.apply(WorkspaceCommand::Import { file: file.clone() })
        .map_err(|e| e.to_string())?;
    Ok(PickedSettings {
        file,
        opens: now.columns.len() as u32,
        closes,
        closes_hidden,
    })
}

/// `C:\...` の形で、この PC のドライブを指しているか。フォルダがあるかどうかは調べない
fn on_local_drive(path: &Path) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    if parts.next() != Some(Component::RootDir) {
        return false;
    }
    let root = HSTRING::from(format!("{}:\\", char::from(letter)));
    unsafe { GetDriveTypeW(&root) != DRIVE_REMOTE }
}

fn settings_dialog(app: &AppHandle) -> FileDialogBuilder<Wry> {
    file_dialog(app).add_filter(tr("snacchi の設定", "snacchi settings"), &["json"])
}

fn file_dialog(app: &AppHandle) -> FileDialogBuilder<Wry> {
    let dialog = app.dialog().file();
    match app.get_webview_window("main") {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_full_paths_on_a_local_drive_are_used() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(on_local_drive(here));
        let slashes = here.to_string_lossy().replace('\\', "/");
        assert!(on_local_drive(Path::new(&slashes)));
        for other in [
            "",
            "snacchi",
            r"\snacchi",
            "C:snacchi",
            r"\\server\share",
            "//server/share",
            r"\/server/share",
            r"\\?\UNC\server\share",
            "//?/UNC/server/share",
            r"\\?\C:\snacchi",
            r"\\.\C:\snacchi",
            r"\??\UNC\server\share",
        ] {
            assert!(!on_local_drive(Path::new(other)), "{other}");
        }
    }

    #[test]
    fn a_folder_from_another_pc_is_not_used() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-settings-file");
        std::fs::create_dir_all(&dir).unwrap();
        let read = |root: &Path| {
            let mut ws = Workspace::default();
            ws.settings.save_root = root.to_string_lossy().into_owned();
            let path = dir.join("settings.json");
            workspace::write_atomically(&path, &SettingsFile::of(&ws).to_json().unwrap()).unwrap();
            read_settings_file(&path, Workspace::default())
                .unwrap()
                .file
                .settings
                .windows_save_root
        };
        assert_eq!(read(&dir), Some(dir.to_string_lossy().into_owned()));
        assert_eq!(read(&dir.join("ない")), None);
    }
}
