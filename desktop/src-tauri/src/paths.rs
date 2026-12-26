//! データの置き場所（architecture.md §4.7）。
//!
//! 開発用のビルド（debug）だけ、環境変数 `SNACCHI_DATA_DIR` で置き場所を別のフォルダへ移せる。
//! 動作確認で、普段のデータ（設定とログイン状態）を触らないために使う。

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

#[cfg(debug_assertions)]
fn override_root() -> Option<PathBuf> {
    std::env::var_os("SNACCHI_DATA_DIR").map(PathBuf::from)
}

#[cfg(not(debug_assertions))]
fn override_root() -> Option<PathBuf> {
    None
}

/// 同じデータを使う snacchi を見分ける名前（`single_instance`）
pub fn instance_name() -> String {
    let root = override_root().map(|r| r.to_string_lossy().replace('\\', "/").to_lowercase());
    format!("app.snacchi:{}", root.unwrap_or_default())
}

/// 枠の UI の WebView2 のフォルダ。`None` なら Tauri の既定（普段のデータの中）
pub fn shell_data_dir() -> Option<PathBuf> {
    override_root().map(|root| root.join("local"))
}

/// 設定ファイルの置き場所の元（`%APPDATA%`）。この下に `<識別子>\workspace.json` ができる
pub fn config_root(app: &AppHandle) -> tauri::Result<PathBuf> {
    match override_root() {
        Some(root) => Ok(root.join("config")),
        None => app.path().config_dir(),
    }
}

/// ログイン状態などの置き場所（`%LOCALAPPDATA%\<識別子>`）
pub fn local_data_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    match override_root() {
        Some(root) => Ok(root.join("local")),
        None => app.path().app_local_data_dir(),
    }
}
