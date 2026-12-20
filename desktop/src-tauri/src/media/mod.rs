//! メディアの保存まわり。ファイル名の組み立てと、右クリックで選ばれた保存の命令の入口（ダウンロードそのものは別の Issue）。

use tauri::{AppHandle, Emitter};

use crate::adapter_bridge::PostRef;
use crate::ipc::{event, Notice};
use crate::workspace::ColumnId;

pub mod filename;

/// 投稿の中のどれを保存するか。`usize` は `PostRef::media` の index
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveSelection {
    /// 1 枚だけ
    One(usize),
    /// 投稿内のすべての画像
    AllImages,
    /// 動画（1 本）
    Video(usize),
}

/// 右クリックのメニューで保存が選ばれたときの命令。`post` は `adapter_bridge` の検査を通ったもの
#[derive(Debug, Clone)]
pub struct SaveRequest {
    pub column: ColumnId,
    pub post: PostRef,
    pub selection: SaveSelection,
}

/// 保存の命令を受け取る入口。ダウンロード（architecture.md §4.6）は #6 でここに載せる。
/// それまでは、保存されないことを知らせるだけにする
pub fn request_save(app: &AppHandle, req: SaveRequest) {
    let _ = app.emit(
        event::NOTICE,
        Notice {
            column: Some(req.column),
            message: "保存はまだ使えません".into(),
        },
    );
}
