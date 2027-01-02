//! ワークスペース（architecture.md §4.2）。型は `model`、命令の適用は `apply`、保存は `store`、書き出しと読み込みは `transfer`。

mod apply;
mod icon;
mod kept;
mod model;
mod share;
mod site;
mod store;
mod transfer;

pub use apply::{Change, WorkspaceError};
pub use kept::{Kept, KeptItem};
pub use model::*;
pub use share::{read_shared, ProfileChoice, SharedProfile, SyncChoices, SyncFeature};
pub use site::LoginEntrance;
pub use store::{load, save, workspace_path, write_atomically, LoadError, SaveError};
pub use transfer::SettingsFile;
