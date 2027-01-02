//! アプリが起動中に持つワークスペース（architecture.md §2.3）。持ち主は Rust で、UI は命令を送って通知を受けるだけ。
//!
//! 命令による変更はすぐ保存する。ページの移動で変わる URL は、書き込みの回数を減らすために
//! 「変わった」印だけ付けておき、定期的に（`flush`）まとめて保存する。

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::lang::{self, tr};
use crate::workspace::{
    self, Change, ColumnId, SaveError, SharedProfile, SyncChoices, Workspace, WorkspaceCommand,
    WorkspaceError,
};

pub struct AppState {
    inner: Mutex<Inner>,
}

struct Inner {
    workspace: Workspace,
    path: PathBuf,
    dirty: bool,
    /// 起動時に起きたことのうち、UI が聞き始めてから知らせるもの
    startup_notice: Option<String>,
}

/// 変更後のワークスペース、起きた変更、保存に失敗した理由
type Applied = (Workspace, Vec<Change>, Option<SaveError>);

impl AppState {
    /// `config_root` は `%APPDATA%`。設定ファイルが壊れていたら、中身を残すために別名へ移して空で始める
    pub fn load(config_root: &Path) -> Self {
        let path = workspace::workspace_path(config_root);
        let (workspace, startup_notice) = match workspace::load(&path) {
            Ok(mut ws) => {
                ws.return_to_start_pages();
                lang::follow(ws.settings.language);
                let notice = ws.kept_notice();
                (ws, notice)
            }
            Err(e) => {
                let bytes = std::fs::read(&path).unwrap_or_default();
                let empty = Workspace::empty_after(&String::from_utf8_lossy(&bytes));
                let moved = set_aside(&path);
                if moved.is_some() {
                    // 次に起動したときも、番号を続きから使えるように
                    let _ = workspace::save(&path, &empty);
                }
                let msg = match moved {
                    Some(to) => tr!(
                        "{e}。{} に移動して、初期状態で起動します",
                        "{e}. Moved it to {} and started fresh.",
                        to.display()
                    ),
                    None => tr!("{e}。初期状態で起動します", "{e}. Started fresh."),
                };
                (empty, Some(msg))
            }
        };
        Self {
            inner: Mutex::new(Inner {
                workspace,
                path,
                dirty: false,
                startup_notice,
            }),
        }
    }

    pub fn snapshot(&self) -> Workspace {
        self.lock().workspace.clone()
    }

    pub fn take_startup_notice(&self) -> Option<String> {
        self.lock().startup_notice.take()
    }

    /// 命令を適用して、変更後のワークスペースと起きた変更を返す。変わったものがあれば、すぐ保存する。
    /// 保存に失敗しても適用は取り消さず、失敗は 2 つ目の値で返す
    pub fn apply(&self, cmd: WorkspaceCommand) -> Result<Applied, WorkspaceError> {
        self.edit(|ws| ws.apply(cmd))
    }

    /// 同期した端末で、あとから変えたものに合わせる
    pub fn take_shared(&self, choices: &SyncChoices, theirs: &[SharedProfile]) -> Applied {
        let now = crate::read_later::now();
        let take = |ws: &mut Workspace| Ok(ws.take_shared(choices, theirs, now));
        let edited = self.edit::<std::convert::Infallible>(take);
        edited.unwrap_or_else(|never| match never {})
    }

    fn edit<E>(
        &self,
        edit: impl FnOnce(&mut Workspace) -> Result<Vec<Change>, E>,
    ) -> Result<Applied, E> {
        let mut g = self.lock();
        let before = g.workspace.clone();
        let changes = edit(&mut g.workspace)?;
        let mut save_error = None;
        // 知らないサイトのものだけが変わったときは、`changes` に出ない
        if g.workspace != before {
            g.dirty = true;
            save_error = g.save().err();
        }
        Ok((g.workspace.clone(), changes, save_error))
    }

    /// ページの移動で URL が変わったとき。値が変わったら true（保存は `flush` に任せる）
    pub fn set_column_url(&self, id: &ColumnId, url: &str) -> bool {
        let mut g = self.lock();
        let changed = g.workspace.set_column_url(id, url);
        g.dirty |= changed;
        changed
    }

    /// 保存していない変更があれば保存する
    pub fn flush(&self) -> Result<(), SaveError> {
        let mut g = self.lock();
        if g.dirty {
            g.save()?;
        }
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // 別のスレッドが panic しても、中身は検査済みの値なのでそのまま使う
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Inner {
    fn save(&mut self) -> Result<(), SaveError> {
        workspace::save(&self.path, &self.workspace)?;
        self.dirty = false;
        Ok(())
    }
}

/// 壊れたファイルを `workspace.json.broken` などへ移す（上書きして中身を失わないため）
pub(crate) fn set_aside(path: &Path) -> Option<PathBuf> {
    for n in 0..100 {
        let mut name = path.as_os_str().to_owned();
        name.push(if n == 0 {
            ".broken".to_string()
        } else {
            format!(".broken{n}")
        });
        let to = PathBuf::from(name);
        if !to.exists() && std::fs::rename(path, &to).is_ok() {
            return Some(to);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{ProfileId, SiteId};

    /// worktree の `target/` の中に置く（cargo clean で消える）
    fn root(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-state")
            .join(name);
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn first_profile(state: &AppState) -> ProfileId {
        state
            .apply(WorkspaceCommand::CreateProfile {
                site: SiteId::X,
                name: "本アカ".into(),
            })
            .unwrap()
            .0
            .profiles[0]
            .id
            .clone()
    }

    #[test]
    fn commands_are_saved_at_once_and_reloaded() {
        let dir = root("saved");
        let state = AppState::load(&dir);
        let p = first_profile(&state);
        state
            .apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: p,
                set: None,
            })
            .unwrap();

        let reloaded = AppState::load(&dir).snapshot();
        assert_eq!(reloaded.columns.len(), 1);
        assert_eq!(reloaded.profiles.len(), 1);
    }

    #[test]
    fn url_changes_wait_for_flush() {
        let dir = root("url");
        let state = AppState::load(&dir);
        let p = first_profile(&state);
        let (ws, _, _) = state
            .apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: p,
                set: None,
            })
            .unwrap();
        let id = ws.columns[0].id.clone();

        assert!(state.set_column_url(&id, "https://x.com/notifications"));
        assert!(!state.set_column_url(&id, "https://x.com/notifications"));
        assert_eq!(
            AppState::load(&dir).snapshot().columns[0].url,
            "https://x.com/home"
        );
        state.flush().unwrap();
        assert_eq!(
            AppState::load(&dir).snapshot().columns[0].url,
            "https://x.com/notifications"
        );
    }

    #[test]
    fn an_import_with_only_unknown_sites_is_saved() {
        let dir = root("unknown-import");
        let text = r#"{"format":"snacchi-settings","version":1,
            "profiles":[{"id":"p1","name":"a","site":"future_a"}],
            "columns":[{"profile":"p1","width_px":380,"zoom_percent":100,"notify":false}],
            "settings":{"filename_template":"{account}_{mediaId}","suspend_after_secs":300,"discard_after_secs":1800,"theme":"system"}}"#;
        let state = AppState::load(&dir);
        let file = workspace::SettingsFile::parse(text).unwrap();
        state.apply(WorkspaceCommand::Import { file }).unwrap();

        let reloaded = AppState::load(&dir);
        assert_eq!(reloaded.snapshot().kept.columns.len(), 1);
        assert!(reloaded.take_startup_notice().is_some());
    }

    /// 番号を使い直すと、`purge_stale_profile_dir` が、残っているログイン情報を消す
    #[test]
    fn profile_ids_continue_after_an_unreadable_file() {
        let dir = root("unreadable");
        let path = workspace::workspace_path(&dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"profiles":[{"id":"p1"},{"id":"p7","name":"p"#).unwrap();
        AppState::load(&dir);
        assert_eq!(AppState::load(&dir).snapshot().profile_seq, 7);

        // もう一度読めなくなっても、続きから使う。大きすぎる番号は数えない
        std::fs::write(&path, r#"{"profile_seq": 7, "x": "p4294967295", "#).unwrap();
        assert_eq!(first_profile(&AppState::load(&dir)).0, "p8");
    }

    #[test]
    fn a_broken_file_is_set_aside_not_overwritten() {
        let dir = root("broken");
        let path = workspace::workspace_path(&dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not json").unwrap();

        let state = AppState::load(&dir);
        assert!(state.snapshot().columns.is_empty());
        assert!(state.take_startup_notice().is_some());
        assert!(state.take_startup_notice().is_none());
        assert_eq!(
            std::fs::read_to_string(path.with_extension("json.broken")).unwrap(),
            "{ not json"
        );

        // 空で始めたあとの保存は、移した先を壊さない
        first_profile(&state);
        assert!(path.exists());
        assert!(path.with_extension("json.broken").exists());
    }
}
