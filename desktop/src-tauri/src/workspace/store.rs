//! ワークスペースの保存と読み込み（architecture.md §4.2、§4.7）。
//! 保存は一時ファイルに書いてから置き換える。途中で落ちても壊れたファイルは残らない。

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::Workspace;

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("設定ファイルを読めません: {0}")]
    Io(#[from] std::io::Error),
    #[error("設定ファイルの形が不正です: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("設定ファイルの内容が矛盾しています: {0}")]
    Inconsistent(&'static str),
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("設定ファイルを書けません: {0}")]
    Io(#[from] std::io::Error),
    #[error("設定を JSON にできません: {0}")]
    Serialize(#[from] serde_json::Error),
}

/// `%APPDATA%\<識別子>\workspace.json`。`config_root` は `%APPDATA%`
pub fn workspace_path(config_root: &Path) -> PathBuf {
    config_root.join("app.snacchi").join("workspace.json")
}

/// ファイルがなければ空のワークスペースを返す。壊れていたらエラーにして、上書きはしない
pub fn load(path: &Path) -> Result<Workspace, LoadError> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Workspace::default()),
        Err(e) => return Err(e.into()),
    };
    let mut ws: Workspace = serde_json::from_str(&text)?;
    check_consistency(&ws)?;
    ws.raise_profile_seq();
    Ok(ws)
}

pub fn save(path: &Path, ws: &Workspace) -> Result<(), SaveError> {
    let json = serde_json::to_vec_pretty(ws)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(result?)
}

fn check_consistency(ws: &Workspace) -> Result<(), LoadError> {
    let mut profile_ids = HashSet::new();
    for p in &ws.profiles {
        if !profile_ids.insert(&p.id) {
            return Err(LoadError::Inconsistent("プロファイル ID が重複しています"));
        }
    }
    let mut column_ids = HashSet::new();
    for c in &ws.columns {
        if !column_ids.insert(&c.id) {
            return Err(LoadError::Inconsistent("カラム ID が重複しています"));
        }
        match ws.profiles.iter().find(|p| p.id == c.profile) {
            None => {
                return Err(LoadError::Inconsistent(
                    "存在しないプロファイルを使うカラムがあります",
                ))
            }
            Some(p) if p.site != c.site => {
                return Err(LoadError::Inconsistent(
                    "カラムとプロファイルのサイトが違います",
                ))
            }
            Some(_) => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{SiteId, WorkspaceCommand};

    /// worktree の `target/` の中に置く（cargo clean で消える）
    fn dir(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-store")
            .join(name);
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn sample() -> Workspace {
        let mut ws = Workspace::default();
        ws.apply(WorkspaceCommand::CreateProfile {
            site: SiteId::X,
            name: "本アカ".into(),
        })
        .unwrap();
        let p = ws.profiles[0].id.clone();
        ws.apply(WorkspaceCommand::AddColumn {
            site: SiteId::X,
            profile: p,
        })
        .unwrap();
        ws
    }

    #[test]
    fn path_is_under_the_app_identifier() {
        let p = workspace_path(Path::new("C:/Users/u/AppData/Roaming"));
        assert!(p.ends_with("app.snacchi/workspace.json"));
    }

    #[test]
    fn old_file_without_profile_seq_loads_and_does_not_reuse_ids() {
        let d = dir("old-format");
        fs::create_dir_all(&d).unwrap();
        let path = d.join("workspace.json");
        let mut value = serde_json::to_value(sample()).unwrap();
        value.as_object_mut().unwrap().remove("profile_seq");
        fs::write(&path, value.to_string()).unwrap();
        let mut ws = load(&path).unwrap();
        assert_eq!(ws.profile_seq, 1);
        let p = ws.profiles[0].id.clone();
        ws.apply(WorkspaceCommand::DeleteProfile { id: p.clone() })
            .unwrap();
        ws.apply(WorkspaceCommand::CreateProfile {
            site: SiteId::X,
            name: "新規".into(),
        })
        .unwrap();
        assert_ne!(ws.profiles[0].id, p);
    }

    #[test]
    fn missing_file_gives_an_empty_workspace() {
        let d = dir("missing");
        assert_eq!(
            load(&d.join("workspace.json")).unwrap(),
            Workspace::default()
        );
    }

    #[test]
    fn save_then_load_round_trips_and_leaves_no_temp_file() {
        let d = dir("roundtrip");
        let path = d.join("nested").join("workspace.json");
        let ws = sample();
        save(&path, &ws).unwrap();
        assert_eq!(load(&path).unwrap(), ws);
        // 2 回目は置き換え
        let mut ws2 = ws.clone();
        ws2.columns.clear();
        save(&path, &ws2).unwrap();
        assert_eq!(load(&path).unwrap(), ws2);
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, vec!["workspace.json"]);
    }

    #[test]
    fn a_failed_save_keeps_the_old_file() {
        let d = dir("failed");
        let path = d.join("workspace.json");
        let ws = sample();
        save(&path, &ws).unwrap();
        // 一時ファイルの場所をディレクトリで塞いで、書き込みを失敗させる
        fs::create_dir(d.join("workspace.json.tmp")).unwrap();
        assert!(save(&path, &Workspace::default()).is_err());
        assert_eq!(load(&path).unwrap(), ws);
    }

    #[test]
    fn corrupt_files_are_errors_not_silently_reset() {
        let d = dir("corrupt");
        fs::create_dir_all(&d).unwrap();
        let path = d.join("workspace.json");
        fs::write(&path, "{ not json").unwrap();
        assert!(matches!(load(&path), Err(LoadError::Parse(_))));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn inconsistent_files_are_rejected() {
        let d = dir("inconsistent");
        let path = d.join("workspace.json");
        let mut ws = sample();
        ws.columns[0].profile = crate::workspace::ProfileId("ghost".into());
        save(&path, &ws).unwrap();
        assert!(matches!(load(&path), Err(LoadError::Inconsistent(_))));
        let mut ws = sample();
        ws.columns.push(ws.columns[0].clone());
        save(&path, &ws).unwrap();
        assert!(matches!(load(&path), Err(LoadError::Inconsistent(_))));
    }
}
