pub mod adapter_bridge;
mod commands;
pub mod ipc;
pub mod lifecycle;
pub mod media;
pub mod workspace;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::get_workspace])
        .run(tauri::generate_context!())
        .expect("snacchi の起動に失敗しました");
}
