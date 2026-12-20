//! 枠の UI との境界（architecture.md §4.3）。ここに置くのは入口だけで、処理は workspace などが持つ。

use crate::workspace::Workspace;

#[tauri::command]
pub fn get_workspace() -> Workspace {
    Workspace::default()
}
