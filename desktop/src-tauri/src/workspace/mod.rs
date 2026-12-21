//! ワークスペース（architecture.md §4.2）。型は `model`、命令の適用は `apply`、保存は `store`。

mod apply;
mod model;
mod site;
mod store;

pub use apply::{Change, WorkspaceError};
pub use model::*;
pub use site::LoginEntrance;
pub use store::{load, save, workspace_path, LoadError, SaveError};
