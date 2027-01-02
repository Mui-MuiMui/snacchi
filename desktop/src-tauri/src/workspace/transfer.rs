//! 設定の書き出しと読み込み（architecture.md §4.2）。ファイルの形は Android 版（`SettingsFile.kt`）と同じで、
//! `adapters/fixtures/settings-file/` で突き合わせる。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::icon::is_icon;
use super::kept::put_back;
use super::{
    KeptItem, ProfileId, QuietHours, SetId, SiteId, Theme, Workspace, COLUMN_WIDTH_DEFAULT,
    ZOOM_DEFAULT,
};
use crate::lang::{tr, Language};

const FORMAT: &str = "snacchi-settings";
/// 前の版が読むと困る変え方をしたときだけ上げる。項目を足すだけなら上げない（知らない項目は読み飛ばす）
const VERSION: u32 = 1;

/// 書き出すもの。ログイン情報と、最後に開いていたページは含めない
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettingsFile {
    /// ID はファイルの中だけの番号。読み込む側は、サイトと名前で自分のプロファイルに合わせる
    pub profiles: Vec<FileProfile>,
    pub columns: Vec<FileColumn>,
    /// セットを使っていなければ書かない
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<FileSet>,
    pub settings: FileSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FileSet {
    /// ファイルの中だけの番号
    pub id: SetId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FileProfile {
    pub id: ProfileId,
    pub name: String,
    pub site: FileSite,
}

/// 新しい版で書き出したファイルには、この版の知らないサイトもある
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum FileSite {
    Known(SiteId),
    Unknown(String),
}

/// サイトはプロファイルで決まる
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FileColumn {
    pub profile: ProfileId,
    /// `SiteId::Web` だけが持つ
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub home: Option<String>,
    /// 利用者が選んだ、最初に開くページ
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_url: Option<String>,
    /// 利用者が選んだアイコン（`icon.rs`）。サイトのマークの代わりに出す
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon: Option<String>,
    pub width_px: u32,
    pub zoom_percent: u32,
    pub auto_refresh_secs: Option<u32>,
    pub notify: bool,
    /// オンのときだけ書き出す
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub save_liked: bool,
    /// セットを使っていなければ書かない。ないか、`sets` にないものなら、最初のセットに入れる
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set: Option<SetId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FileSettings {
    /// Windows 版だけが書き、Windows 版だけが使う。Android の保存先は、入れ直すと許可が消えるので書き出さない
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub windows_save_root: Option<String>,
    /// Windows 版だけが書き、Windows 版だけが使う
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub windows_close_to_tray: Option<bool>,
    pub filename_template: String,
    pub suspend_after_secs: u32,
    pub discard_after_secs: u32,
    pub theme: Theme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quiet_hours: Option<QuietHours>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub language: Option<Language>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    #[error(
        "{}",
        tr(
            "snacchi の設定ファイルではないか、壊れています",
            "This isn’t a snacchi settings file, or it’s corrupted"
        )
    )]
    Unreadable,
    #[error(
        "{}",
        tr(
            "新しいバージョンの snacchi で書き出したファイルです。このアプリを更新してください",
            "This file was exported from a newer version of snacchi. Update this app first."
        )
    )]
    TooNew,
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize)]
struct Document<'a> {
    #[serde(flatten)]
    header: Header,
    #[serde(flatten)]
    file: &'a SettingsFile,
}

impl SettingsFile {
    pub fn of(ws: &Workspace) -> Self {
        let s = &ws.settings;
        let plain = ws.has_only_the_default_set();
        let mut profiles = ws
            .profiles
            .iter()
            .map(|p| FileProfile {
                id: p.id.clone(),
                name: p.name.clone(),
                site: FileSite::Known(p.site),
            })
            .collect();
        put_back(
            &mut profiles,
            ws.kept.profiles.iter().map(|k| (k.index, kept_profile(k))),
        );
        let mut columns = ws
            .columns
            .iter()
            .map(|c| FileColumn {
                profile: c.profile.clone(),
                home: c.home.clone(),
                start_url: c.start_url.clone(),
                icon: c.icon.clone(),
                width_px: c.width_px,
                zoom_percent: c.zoom_percent,
                auto_refresh_secs: c.auto_refresh_secs,
                notify: c.notify,
                save_liked: c.save_liked,
                set: (!plain).then(|| c.set.clone()),
            })
            .collect();
        put_back(
            &mut columns,
            ws.kept.columns.iter().map(|k| (k.index, kept_column(k))),
        );
        Self {
            profiles,
            columns,
            sets: ws
                .sets
                .iter()
                .filter(|_| !plain)
                .map(|s| FileSet {
                    id: s.id.clone(),
                    name: s.name.clone(),
                })
                .collect(),
            settings: FileSettings {
                windows_save_root: (!s.save_root.trim().is_empty()).then(|| s.save_root.clone()),
                windows_close_to_tray: Some(s.close_to_tray),
                filename_template: s.filename_template.clone(),
                suspend_after_secs: s.suspend_after_secs,
                discard_after_secs: s.discard_after_secs,
                theme: s.theme,
                quiet_hours: Some(s.quiet_hours),
                language: Some(s.language),
            },
        }
    }

    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec_pretty(&Document {
            header: Header {
                format: FORMAT.into(),
                version: VERSION,
            },
            file: self,
        })
    }

    /// 形だけを見る。中身の矛盾は `WorkspaceCommand::Import` の適用が調べる
    pub fn parse(text: &str) -> Result<Self, FileError> {
        // 新しい版のファイルは、知らない形でも「新しい」と言えるように、先頭だけを先に読む
        let header: Header = serde_json::from_str(text).map_err(|_| FileError::Unreadable)?;
        if header.format != FORMAT {
            return Err(FileError::Unreadable);
        }
        if header.version > VERSION {
            return Err(FileError::TooNew);
        }
        serde_json::from_str(text).map_err(|_| FileError::Unreadable)
    }
}

fn kept_profile(k: &KeptItem) -> FileProfile {
    let name = Some(k.text("name")).filter(|n| !n.is_empty());
    FileProfile {
        id: ProfileId(k.text("id").into()),
        name: name.unwrap_or(k.text("id")).into(),
        site: FileSite::Unknown(k.text("site").into()),
    }
}

/// 新しい版が形を変えていても書き出せるように、読めない項目は既定の値にする
fn kept_column(k: &KeptItem) -> FileColumn {
    let number = |key: &str| {
        let n = k.json.get(key)?.as_u64()?;
        u32::try_from(n).ok()
    };
    FileColumn {
        profile: ProfileId(k.text("profile").into()),
        home: Some(k.text("home").to_string()).filter(|h| !h.is_empty()),
        start_url: Some(k.text("start_url").to_string()).filter(|u| !u.is_empty()),
        icon: Some(k.text("icon").to_string()).filter(|i| is_icon(i)),
        width_px: number("width_px").unwrap_or(COLUMN_WIDTH_DEFAULT),
        zoom_percent: number("zoom_percent").unwrap_or(ZOOM_DEFAULT),
        auto_refresh_secs: number("auto_refresh_secs"),
        notify: k.json.get("notify") == Some(&true.into()),
        save_liked: k.json.get("save_liked") == Some(&true.into()),
        set: Some(SetId(k.text("set").into())).filter(|s| !s.0.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::store::{from_json, to_json};
    use crate::workspace::{Change, ColumnId, WorkspaceCommand};
    use serde_json::Value;

    fn fixture(name: &str) -> Value {
        let path = format!(
            "{}/../../adapters/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn base() -> Workspace {
        Workspace {
            sync: Default::default(),
            ..serde_json::from_value(fixture("ipc/workspace.json")).unwrap()
        }
    }

    fn import(ws: &mut Workspace, text: &str) -> Result<Vec<Change>, String> {
        let file = SettingsFile::parse(text).map_err(|e| e.to_string())?;
        ws.apply(WorkspaceCommand::Import { file })
            .map_err(|e| e.to_string())
    }

    #[test]
    fn settings_added_later_move_too_and_old_files_do_not_change_them() {
        let mut from = base();
        from.settings.close_to_tray = true;
        from.settings.quiet_hours.on = true;
        from.settings.quiet_hours.end_mins = 480;
        from.settings.language = Language::En;
        let mut to = Workspace::default();
        let file = SettingsFile::of(&from);
        to.apply(WorkspaceCommand::Import { file: file.clone() })
            .unwrap();
        let imported = to.settings.clone();
        assert!(imported.close_to_tray);
        assert_eq!(imported.quiet_hours, from.settings.quiet_hours);
        assert_eq!(imported.language, Language::En);
        let mut old = file;
        old.settings.windows_close_to_tray = None;
        old.settings.quiet_hours = None;
        old.settings.language = None;
        to.apply(WorkspaceCommand::Import { file: old }).unwrap();
        assert_eq!(to.settings, imported);
    }

    #[test]
    fn exports_the_shared_sample() {
        let json = SettingsFile::of(&base()).to_json().unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&json).unwrap(),
            fixture("settings-file/windows.json")
        );
    }

    #[test]
    fn shared_import_cases() {
        let cases = fixture("settings-file/import-cases.json");
        for c in cases.as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let base = c
                .get("base")
                .map_or_else(base, |b| from_json(b.clone()).unwrap());
            let mut ws = base.clone();
            let got = import(&mut ws, &c["input"].to_string());
            if c["ok"] == false {
                assert!(got.is_err(), "{name}");
                assert_eq!(ws, base, "{name}: 失敗したら何も変えない");
                continue;
            }
            got.unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut expected = c["expected"].clone();
            if let Some(root) = c.get("windows_save_root") {
                expected["settings"]["save_root"] = root.clone();
            }
            let mut got = to_json(&ws).unwrap();
            got.as_object_mut().unwrap().remove("column_seq"); // Windows だけが持つ
            assert_eq!(got, expected, "{name}");
        }
    }

    #[test]
    fn a_new_device_gets_the_same_columns() {
        let mut ws = Workspace::default();
        let json = String::from_utf8(SettingsFile::of(&base()).to_json().unwrap()).unwrap();
        import(&mut ws, &json).unwrap();
        assert_eq!(SettingsFile::of(&ws), SettingsFile::of(&base()));
    }

    #[test]
    fn columns_of_unknown_sites_are_exported_too() {
        let cases = fixture("newer-workspace.json");
        let ws = from_json(cases[0]["input"].clone()).unwrap();
        let json = String::from_utf8(SettingsFile::of(&ws).to_json().unwrap()).unwrap();
        let mut other = Workspace::default();
        import(&mut other, &json).unwrap();
        let summary = |ws: &Workspace| -> Vec<Value> {
            let saved = to_json(ws).unwrap();
            let columns = saved["columns"].as_array().unwrap();
            columns
                .iter()
                .map(|c| serde_json::json!([c["site"], c["width_px"]]))
                .collect()
        };
        assert_eq!(summary(&other), summary(&ws));
    }

    #[test]
    fn icons_of_unknown_sites_are_carried_through() {
        let icon = fixture("column-icons.json")[0]["icon"].clone();
        let mut file = fixture("settings-file/windows.json");
        file["profiles"][2]["site"] = "newsite".into();
        file["columns"][2]["icon"] = icon.clone();
        let mut ws = Workspace::default();
        import(&mut ws, &file.to_string()).unwrap();
        let ws = from_json(to_json(&ws).unwrap()).unwrap();
        assert_eq!(ws.kept.columns.len(), 1);
        let exported = serde_json::to_value(SettingsFile::of(&ws)).unwrap();
        assert_eq!(exported["columns"][2]["icon"], icon);
    }

    #[test]
    fn replaced_columns_are_closed_before_the_new_ones_open_and_no_login_is_removed() {
        let mut ws = base();
        let json = String::from_utf8(SettingsFile::of(&base()).to_json().unwrap()).unwrap();
        let changes = import(&mut ws, &json).unwrap();
        let old: Vec<ColumnId> = base().columns.into_iter().map(|c| c.id).collect();
        assert!(matches!(&changes[..3], [
            Change::ColumnRemoved { id: a },
            Change::ColumnRemoved { id: b },
            Change::ColumnRemoved { id: c },
        ] if [a, b, c].into_iter().eq(old.iter())));
        assert!(ws.columns.iter().all(|c| !old.contains(&c.id)));
        assert!(!changes
            .iter()
            .any(|c| matches!(c, Change::ProfileRemoved { .. })));
        assert_eq!(ws.profiles, base().profiles);
    }

    #[test]
    fn sets_move_to_another_device() {
        let ws = from_json(fixture("column-sets.json")["saved"].clone()).unwrap();
        let json = String::from_utf8(SettingsFile::of(&ws).to_json().unwrap()).unwrap();
        let mut other = Workspace::default();
        import(&mut other, &json).unwrap();
        let layout = |ws: &Workspace| -> Vec<(String, Vec<SiteId>)> {
            ws.sets
                .iter()
                .map(|s| {
                    let mine = ws.columns.iter().filter(|c| c.set == s.id);
                    (s.name.clone(), mine.map(|c| c.site).collect())
                })
                .collect()
        };
        assert_eq!(layout(&other), layout(&ws));
        assert_eq!(other.kept.columns[0].text("set"), "s2");
    }

    #[test]
    fn says_when_the_file_is_from_a_newer_version() {
        let text = r#"{"format":"snacchi-settings","version":2,"tabs":[]}"#;
        assert_eq!(SettingsFile::parse(text), Err(FileError::TooNew));
        assert_eq!(SettingsFile::parse("{ not"), Err(FileError::Unreadable));
    }
}
