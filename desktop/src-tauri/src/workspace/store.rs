//! ワークスペースの保存と読み込み（architecture.md §4.2、§4.7）。
//! 保存は一時ファイルに書いてから置き換える。途中で落ちても壊れたファイルは残らない。

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::icon::is_icon;
use super::kept::{put_back, take_unknown_sites};
use super::{
    clamp_column_width, clamp_zoom, ColumnSet, Kept, SetId, Settings, SyncChoices, Workspace,
    COLUMN_WIDTH_DEFAULT,
};
use crate::lang::tr;
use crate::media::filename::settle_template;

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("{}", tr!("設定ファイルを読み込めません: {0}", "Couldn’t read the settings file: {0}", .0))]
    Io(#[from] std::io::Error),
    #[error("{}", tr!("設定ファイルの形式が不正です: {0}", "The settings file is not valid: {0}", .0))]
    Parse(#[from] serde_json::Error),
    #[error("{}", tr!("設定ファイルの内容が矛盾しています: {0}", "The settings file is inconsistent: {0}", .0))]
    Inconsistent(&'static str),
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("{}", tr!("設定ファイルに書き込めません: {0}", "Couldn’t write the settings file: {0}", .0))]
    Io(#[from] std::io::Error),
    #[error("{}", tr!("設定を JSON に変換できません: {0}", "Couldn’t convert the settings to JSON: {0}", .0))]
    Serialize(#[from] serde_json::Error),
}

/// `%APPDATA%\<識別子>\workspace.json`。`config_root` は `%APPDATA%`
pub fn workspace_path(config_root: &Path) -> PathBuf {
    config_root.join("app.snacchi").join("workspace.json")
}

/// ファイルがなければ空のワークスペースを返す。壊れていたらエラーにして、上書きはしない。
/// 新しい版が書いた、知らないサイトのものと知らない項目は、使わずに持っておく
pub fn load(path: &Path) -> Result<Workspace, LoadError> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Workspace::default()),
        Err(e) => return Err(e.into()),
    };
    from_json(serde_json::from_str(&text)?)
}

pub(super) fn from_json(mut value: serde_json::Value) -> Result<Workspace, LoadError> {
    let kept = Kept {
        columns: take_unknown_sites(value.get_mut("columns")),
        profiles: take_unknown_sites(value.get_mut("profiles")),
    };
    migrate_column_widths(&mut value);
    let mut ws: Workspace = serde_json::from_value(value)?;
    ws.kept = kept;
    settle_sets(&mut ws);
    ws.name_default_set();
    ws.settings.filename_template = settle_template(ws.settings.filename_template);
    for c in &mut ws.columns {
        c.width_px = clamp_column_width(c.width_px);
        c.zoom_percent = clamp_zoom(c.zoom_percent);
        c.icon = c.icon.take().filter(|i| is_icon(i));
        // 知らないサイトだった版で読み込んだカラムは、最初の URL が分からないので空にしてある
        if c.url.is_empty() {
            c.url = c.home_url().unwrap_or_default().to_string();
        }
    }
    check_consistency(&ws)?;
    ws.raise_profile_seq();
    ws.raise_column_seq();
    Ok(ws)
}

/// どのセットのものか分からないカラムは、今のセットに入れる。セットを知らない版で足したものと、
/// セットを使っていないときのもの。消えたように見えないように、開いてすぐ見えるところに置く
fn settle_sets(ws: &mut Workspace) {
    if ws.sets.is_empty() {
        ws.sets.push(ColumnSet::default());
    }
    let known: HashSet<SetId> = ws.sets.iter().map(|s| s.id.clone()).collect();
    if !known.contains(&ws.current_set) {
        ws.current_set = ws.sets[0].id.clone();
    }
    for c in &mut ws.columns {
        if !known.contains(&c.set) {
            c.set = ws.current_set.clone();
        }
    }
}

/// 古い版は幅を `"width": "narrow" | "normal" | "wide"` で保存していた。300 / 380 / 480 px の `width_px` に直す
/// （読めずに設定が消えないように）。読めない値は既定の幅にする
fn migrate_column_widths(value: &mut serde_json::Value) {
    let Some(columns) = value.get_mut("columns").and_then(|c| c.as_array_mut()) else {
        return;
    };
    for c in columns.iter_mut().filter_map(|c| c.as_object_mut()) {
        let Some(old) = c.remove("width") else {
            continue;
        };
        let px = match old.as_str() {
            Some("narrow") => 300,
            Some("wide") => 480,
            _ => COLUMN_WIDTH_DEFAULT,
        };
        c.entry("width_px").or_insert(px.into());
    }
}

pub fn save(path: &Path, ws: &Workspace) -> Result<(), SaveError> {
    let bytes = serde_json::to_vec_pretty(&to_json(ws)?)?;
    Ok(write_atomically(path, &bytes)?)
}

/// 保存ファイルの形。UI に渡す形と違い、知らないサイトのものも入る
pub(super) fn to_json(ws: &Workspace) -> serde_json::Result<serde_json::Value> {
    let mut value = serde_json::to_value(ws)?;
    // セットを使っていなければ、前の版と同じ形のまま書く
    if ws.has_only_the_default_set() {
        if let Some(all) = value.as_object_mut() {
            all.remove("sets");
            all.remove("current_set");
        }
        for c in value["columns"].as_array_mut().into_iter().flatten() {
            if let Some(c) = c.as_object_mut() {
                c.remove("set");
            }
        }
    }
    if ws.sync == SyncChoices::default() {
        if let Some(all) = value.as_object_mut() {
            all.remove("sync");
        }
    }
    // 0.2.0 までの版は、知らない項目があると設定全体を読めない。使っていなければ書かない
    if ws.column_seq > ws.max_column_number() {
        value["column_seq"] = ws.column_seq.into();
    }
    let unused = serde_json::to_value(Settings::default())?;
    if let Some(settings) = value["settings"].as_object_mut() {
        for key in ["close_to_tray", "quiet_hours", "language"] {
            if settings.get(key) == unused.get(key) {
                settings.remove(key);
            }
        }
    }
    for (key, kept) in [
        ("columns", &ws.kept.columns),
        ("profiles", &ws.kept.profiles),
    ] {
        if let Some(list) = value[key].as_array_mut() {
            put_back(list, kept.iter().map(|k| (k.index, k.json.clone().into())));
        }
    }
    Ok(value)
}

/// 一時ファイルに書いてから置き換える。失敗しても、前の中身は残る
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn check_consistency(ws: &Workspace) -> Result<(), LoadError> {
    let set_ids: HashSet<_> = ws.sets.iter().map(|s| &s.id).collect();
    if set_ids.len() != ws.sets.len() {
        return Err(LoadError::Inconsistent(tr(
            "セット ID が重複しています",
            "Duplicate set ID",
        )));
    }
    let mut profile_ids = HashSet::new();
    for p in &ws.profiles {
        if !profile_ids.insert(&p.id) {
            return Err(LoadError::Inconsistent(tr(
                "プロファイル ID が重複しています",
                "Duplicate profile ID",
            )));
        }
    }
    let mut column_ids = HashSet::new();
    for c in &ws.columns {
        if !column_ids.insert(&c.id) {
            return Err(LoadError::Inconsistent(tr(
                "カラム ID が重複しています",
                "Duplicate column ID",
            )));
        }
        if c.home.is_some() != c.site.home_url().is_none() {
            return Err(LoadError::Inconsistent(tr(
                "カラムのサイトと最初の URL が一致しません",
                "A column’s site doesn’t match its first URL",
            )));
        }
        match ws.profiles.iter().find(|p| p.id == c.profile) {
            None => {
                return Err(LoadError::Inconsistent(tr(
                    "存在しないプロファイルを使うカラムがあります",
                    "A column uses a profile that doesn’t exist",
                )))
            }
            Some(p) if p.site != c.site => {
                return Err(LoadError::Inconsistent(tr(
                    "カラムとプロファイルのサイトが違います",
                    "A column and its profile are for different sites",
                )))
            }
            Some(_) => {}
        }
    }
    for p in &ws.kept.profiles {
        if p.text("id").is_empty() || ws.profiles.iter().any(|q| q.id.0 == p.text("id")) {
            return Err(LoadError::Inconsistent(tr(
                "プロファイル ID が重複しています",
                "Duplicate profile ID",
            )));
        }
    }
    for c in &ws.kept.columns {
        if c.text("id").is_empty() || ws.columns.iter().any(|d| d.id.0 == c.text("id")) {
            return Err(LoadError::Inconsistent(tr(
                "カラム ID が重複しています",
                "Duplicate column ID",
            )));
        }
        let mut owners = ws.kept.profiles.iter();
        if !owners.any(|p| p.text("id") == c.text("profile") && p.text("site") == c.text("site")) {
            return Err(LoadError::Inconsistent(tr(
                "カラムとプロファイルのサイトが違います",
                "A column and its profile are for different sites",
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Language;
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
            set: None,
        })
        .unwrap();
        ws
    }

    /// 0.2.0 までの版は、知らない項目があると全体を読めない
    #[test]
    fn settings_added_later_are_saved_only_when_used() {
        let mut ws = sample();
        assert!(to_json(&ws).unwrap()["settings"]
            .get("close_to_tray")
            .is_none());
        assert!(to_json(&ws).unwrap()["settings"]
            .get("quiet_hours")
            .is_none());
        assert!(to_json(&ws).unwrap()["settings"].get("language").is_none());
        ws.settings.close_to_tray = true;
        ws.settings.quiet_hours.on = true;
        ws.settings.language = Language::Ja;
        assert_eq!(from_json(to_json(&ws).unwrap()).unwrap(), ws);
    }

    /// 「Set 1」を利用者が付けた名前とみなして書くと、セットを知らない 0.3.0 までの版で消えるものが増える
    #[test]
    fn the_only_set_is_named_in_the_chosen_language_and_still_not_saved() {
        let mut ws = sample();
        let settings = Settings {
            language: Language::En,
            ..ws.settings.clone()
        };
        ws.apply(WorkspaceCommand::UpdateSettings { settings })
            .unwrap();
        assert_eq!(ws.sets[0].name, "Set 1");
        let saved = to_json(&ws).unwrap();
        assert!(saved.get("sets").is_none());
        assert_eq!(from_json(saved).unwrap(), ws);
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
    fn old_file_with_named_widths_loads_as_px() {
        let d = dir("legacy-width");
        fs::create_dir_all(&d).unwrap();
        let path = d.join("workspace.json");
        let mut ws = sample();
        let base = ws.columns[0].clone();
        for i in 0..3 {
            let mut c = base.clone();
            c.id = crate::workspace::ColumnId(format!("c{}", i + 10));
            ws.columns.push(c);
        }
        let mut value = serde_json::to_value(&ws).unwrap();
        for (c, name) in value["columns"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .skip(1)
            .zip(["narrow", "normal", "wide"])
        {
            let o = c.as_object_mut().unwrap();
            o.remove("width_px");
            o.insert("width".into(), name.into());
        }
        fs::write(&path, value.to_string()).unwrap();
        let loaded = load(&path).unwrap();
        let px: Vec<u32> = loaded.columns.iter().skip(1).map(|c| c.width_px).collect();
        assert_eq!(px, vec![300, 380, 480]);
    }

    #[test]
    fn out_of_range_width_is_clamped_on_load() {
        let d = dir("clamp-width");
        fs::create_dir_all(&d).unwrap();
        let path = d.join("workspace.json");
        let mut value = serde_json::to_value(sample()).unwrap();
        value["columns"][0]["width_px"] = 5.into();
        fs::write(&path, value.to_string()).unwrap();
        assert_eq!(
            load(&path).unwrap().columns[0].width_px,
            crate::workspace::COLUMN_WIDTH_MIN
        );
    }

    #[test]
    fn an_unusable_icon_is_dropped_on_load() {
        let mut saved = to_json(&sample()).unwrap();
        saved["columns"][0]["icon"] = "https://example.com/icon.webp".into();
        assert_eq!(from_json(saved).unwrap().columns[0].icon, None);
    }

    #[test]
    fn width_limits_match_the_design_tokens() {
        let t: serde_json::Value =
            serde_json::from_str(include_str!("../../../../design/tokens.json")).unwrap();
        let w = &t["size"]["column-width"];
        assert_eq!(w["min"], crate::workspace::COLUMN_WIDTH_MIN);
        assert_eq!(w["max"], crate::workspace::COLUMN_WIDTH_MAX);
        assert_eq!(w["default"], crate::workspace::COLUMN_WIDTH_DEFAULT);
    }

    #[test]
    fn files_without_web_columns_stay_readable_by_older_versions() {
        let value = serde_json::to_value(sample()).unwrap();
        assert!(value["columns"][0].get("home").is_none());
    }

    #[test]
    fn things_from_a_newer_version_are_kept() {
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../adapters/fixtures/newer-workspace.json"
        ))
        .unwrap();
        for c in cases.as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let mut ws = from_json(c["input"].clone()).unwrap();
            for cmd in c["commands"].as_array().unwrap() {
                ws.apply(serde_json::from_value(cmd.clone()).unwrap())
                    .unwrap();
            }
            let visible: Vec<&str> = ws.columns.iter().map(|c| c.id.0.as_str()).collect();
            assert_eq!(
                serde_json::to_value(visible).unwrap(),
                c["visible"],
                "{name}"
            );
            assert_eq!(to_json(&ws).unwrap(), c["saved"], "{name}");
        }
    }

    fn set_fixture() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../../adapters/fixtures/column-sets.json"
        ))
        .unwrap()
    }

    #[test]
    fn sets_survive_a_round_trip() {
        let saved = &set_fixture()["saved"];
        assert_eq!(&to_json(&from_json(saved.clone()).unwrap()).unwrap(), saved);
    }

    /// `saved_by_0_3_0` は、0.3.0 のコードで `saved` を読み、`commands_in_0_3_0` を適用して保存したもの
    #[test]
    fn sets_survive_a_visit_to_0_3_0() {
        let f = set_fixture();
        let ws = from_json(f["saved_by_0_3_0"].clone()).unwrap();
        let sets: serde_json::Map<_, _> = ws
            .columns
            .iter()
            .map(|c| (c.id.0.clone(), c.set.0.clone().into()))
            .collect();
        assert_eq!(serde_json::Value::from(sets), f["sets_after"]);
        assert_eq!(to_json(&ws).unwrap()["sets"], f["saved"]["sets"]);
        assert_eq!(ws.kept.columns[0].text("set"), "s2");
    }

    #[test]
    fn a_file_from_before_sets_is_written_back_unchanged() {
        let mut old = set_fixture()["saved"].clone();
        let all = old.as_object_mut().unwrap();
        all.remove("sets");
        all.remove("current_set");
        for c in old["columns"].as_array_mut().unwrap() {
            c.as_object_mut().unwrap().remove("set");
        }
        let ws = from_json(old.clone()).unwrap();
        assert!(ws.columns.iter().all(|c| c.set == ws.current_set));
        assert_eq!(to_json(&ws).unwrap(), old);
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
        let mut ws = sample();
        ws.columns[0].home = Some("https://example.com/".into());
        save(&path, &ws).unwrap();
        assert!(matches!(load(&path), Err(LoadError::Inconsistent(_))));
    }
}
