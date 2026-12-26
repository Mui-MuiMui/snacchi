//! `Workspace::apply`：命令を検査してから適用し、起きた変更を返す。
//! 失敗したときはワークスペースを変えない（検査をすべて済ませてから書き換える）。

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{json, Value};
use ts_rs::TS;

use super::transfer::FileSite;
use super::{
    clamp_column_width, clamp_zoom, Column, ColumnId, Kept, KeptItem, Profile, ProfileId, Settings,
    SettingsFile, SiteId, UnknownFields, Workspace, WorkspaceCommand, COLUMN_WIDTH_DEFAULT,
    ZOOM_DEFAULT,
};
use crate::media::filename::{validate_template, TemplateError};
use crate::web_address::{self, WebAddress};

const MAX_PROFILE_NAME_CHARS: usize = 64;

/// `site_host` と UI が見る変更の通知。WebView の作成・破棄はこれを見て行う
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum Change {
    ColumnAdded {
        column: Column,
        index: u32,
    },
    ColumnRemoved {
        id: ColumnId,
    },
    ColumnMoved {
        id: ColumnId,
        to: u32,
    },
    ColumnUpdated {
        column: Column,
    },
    ProfileAdded {
        profile: Profile,
    },
    ProfileRenamed {
        id: ProfileId,
        name: String,
    },
    /// ログイン情報の削除はこれを見て行う。使っていたカラムの `ColumnRemoved` が先に並ぶ
    ProfileRemoved {
        id: ProfileId,
    },
    SettingsUpdated {
        settings: Settings,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkspaceError {
    #[error("カラムが見つかりません")]
    ColumnNotFound,
    #[error("プロファイルが見つかりません")]
    ProfileNotFound,
    #[error("プロファイルのサイトとカラムのサイトが違います")]
    ProfileSiteMismatch,
    #[error("開けない URL です")]
    InvalidAddress,
    #[error("プロファイル名が空か長すぎます")]
    InvalidProfileName,
    #[error("同じ名前のプロファイルがあります")]
    DuplicateProfileName,
    #[error("プロファイル ID が重複しています")]
    DuplicateProfileId,
    #[error("移動先が範囲外です")]
    MoveOutOfRange,
    #[error("自動更新の間隔は 1 秒以上にしてください")]
    InvalidRefreshInterval,
    #[error("ファイル名の形式が不正です: {0}")]
    InvalidFilenameTemplate(#[from] TemplateError),
    #[error("休止と破棄の時間が不正です（休止は 1 秒以上、破棄は休止以上）")]
    InvalidLifecycleTimes,
}

impl Workspace {
    pub fn apply(&mut self, cmd: WorkspaceCommand) -> Result<Vec<Change>, WorkspaceError> {
        match cmd {
            WorkspaceCommand::AddColumn { site, profile } => self.add_column(site, profile, None),
            WorkspaceCommand::AddWebColumn { url, profile } => match web_address::parse(&url) {
                WebAddress::Web { url, .. } => self.add_column(SiteId::Web, profile, Some(url)),
                // 対応サイトの URL は、UI が先に見分けて、そのサイトのカラムとして足す
                WebAddress::Supported { .. } | WebAddress::Invalid => {
                    Err(WorkspaceError::InvalidAddress)
                }
            },
            WorkspaceCommand::RemoveColumn { id } => {
                let i = self.column_index(&id)?;
                self.columns.remove(i);
                Ok(vec![Change::ColumnRemoved { id }])
            }
            WorkspaceCommand::MoveColumn { id, to } => {
                let from = self.column_index(&id)?;
                let to_i = to as usize;
                if to_i >= self.columns.len() {
                    return Err(WorkspaceError::MoveOutOfRange);
                }
                if from == to_i {
                    return Ok(vec![]);
                }
                let col = self.columns.remove(from);
                self.columns.insert(to_i, col);
                Ok(vec![Change::ColumnMoved { id, to }])
            }
            WorkspaceCommand::SetColumnWidth { id, width_px } => {
                let width_px = clamp_column_width(width_px);
                self.update_column(&id, |c| set(&mut c.width_px, width_px))
            }
            WorkspaceCommand::SetColumnZoom { id, percent } => {
                let percent = clamp_zoom(percent);
                self.update_column(&id, |c| set(&mut c.zoom_percent, percent))
            }
            WorkspaceCommand::SetAutoRefresh { id, every_secs } => {
                if every_secs == Some(0) {
                    return Err(WorkspaceError::InvalidRefreshInterval);
                }
                self.update_column(&id, |c| set(&mut c.auto_refresh_secs, every_secs))
            }
            WorkspaceCommand::SetNotify { id, on } => {
                self.update_column(&id, |c| set(&mut c.notify, on))
            }
            WorkspaceCommand::CreateProfile { site, name } => {
                let name = self.checked_profile_name(site, &name, None)?;
                let profile = Profile {
                    id: ProfileId(self.next_profile_id()),
                    name,
                    site,
                    unknown: UnknownFields::new(),
                };
                self.profiles.push(profile.clone());
                Ok(vec![Change::ProfileAdded { profile }])
            }
            WorkspaceCommand::RenameProfile { id, name } => {
                let i = self.profile_index(&id)?;
                let site = self.profiles[i].site;
                let name = self.checked_profile_name(site, &name, Some(&id))?;
                if self.profiles[i].name == name {
                    return Ok(vec![]);
                }
                self.profiles[i].name = name.clone();
                Ok(vec![Change::ProfileRenamed { id, name }])
            }
            WorkspaceCommand::DeleteProfile { id } => {
                let i = self.profile_index(&id)?;
                let mut changes: Vec<Change> = self
                    .columns
                    .iter()
                    .filter(|c| c.profile == id)
                    .map(|c| Change::ColumnRemoved { id: c.id.clone() })
                    .collect();
                self.columns.retain(|c| c.profile != id);
                self.profiles.remove(i);
                changes.push(Change::ProfileRemoved { id });
                Ok(changes)
            }
            WorkspaceCommand::UpdateSettings { settings } => {
                validate_settings(&settings)?;
                if self.settings == settings {
                    return Ok(vec![]);
                }
                self.settings = settings.clone();
                Ok(vec![Change::SettingsUpdated { settings }])
            }
            WorkspaceCommand::Import { file } => self.import(file),
        }
    }

    /// カラムが最後に開いていた URL を覚える。UI の命令ではなく、`site_host` がページの移動を見て呼ぶ。
    /// 値が変わったら true。カラムがなければ false
    pub fn set_column_url(&mut self, id: &ColumnId, url: &str) -> bool {
        match self.columns.iter_mut().find(|c| &c.id == id) {
            Some(c) if c.url != url => {
                c.url = url.to_string();
                true
            }
            _ => false,
        }
    }

    fn add_column(
        &mut self,
        site: SiteId,
        profile: ProfileId,
        home: Option<String>,
    ) -> Result<Vec<Change>, WorkspaceError> {
        let url = first_url(site, home.as_deref())?;
        let p = &self.profiles[self.profile_index(&profile)?];
        if p.site != site {
            return Err(WorkspaceError::ProfileSiteMismatch);
        }
        let column = Column {
            id: ColumnId(next_id("c", self.column_ids())),
            url,
            home,
            site,
            profile,
            width_px: COLUMN_WIDTH_DEFAULT,
            zoom_percent: ZOOM_DEFAULT,
            auto_refresh_secs: None,
            notify: false,
            unknown: UnknownFields::new(),
        };
        let index = self.columns.len() as u32;
        self.columns.push(column.clone());
        Ok(vec![Change::ColumnAdded { column, index }])
    }

    fn import(&mut self, file: SettingsFile) -> Result<Vec<Change>, WorkspaceError> {
        let mut next = Workspace {
            columns: vec![],
            kept: Kept {
                columns: vec![],
                profiles: self.kept.profiles.clone(),
            },
            ..self.clone()
        };
        let mut changes: Vec<Change> = self
            .columns
            .iter()
            .map(|c| Change::ColumnRemoved { id: c.id.clone() })
            .collect();

        // ファイルの中の ID → この端末のプロファイル。サイトと名前が同じなら、今のログインをそのまま使う
        let mut profiles: HashMap<ProfileId, Owner> = HashMap::new();
        let mut listed: Vec<(FileSite, String)> = vec![];
        for p in file.profiles {
            let name = trimmed_profile_name(&p.name)?;
            let lower = name.to_lowercase();
            let key = (p.site, lower);
            if listed.contains(&key) {
                return Err(WorkspaceError::DuplicateProfileName);
            }
            let owner = match &key {
                (FileSite::Known(site), lower) => {
                    let known = self
                        .profiles
                        .iter()
                        .find(|here| here.site == *site && here.name.to_lowercase() == *lower);
                    Owner::Usable(match known {
                        Some(here) => here.clone(),
                        None => {
                            let profile = Profile {
                                id: ProfileId(next.next_profile_id()),
                                name,
                                site: *site,
                                unknown: UnknownFields::new(),
                            };
                            next.profiles.push(profile.clone());
                            changes.push(Change::ProfileAdded {
                                profile: profile.clone(),
                            });
                            profile
                        }
                    })
                }
                (FileSite::Unknown(site), lower) => {
                    let known = self.kept.profiles.iter().find(|here| {
                        here.text("site") == site && here.text("name").to_lowercase() == *lower
                    });
                    let id = match known {
                        Some(here) => here.text("id").to_string(),
                        None => {
                            let id = next.next_profile_id();
                            next.kept.profiles.push(KeptItem {
                                index: next.profiles.len() + next.kept.profiles.len(),
                                json: object(json!({ "id": id, "name": name, "site": site })),
                            });
                            id
                        }
                    };
                    Owner::Kept {
                        id,
                        site: site.clone(),
                    }
                }
            };
            listed.push(key);
            if profiles.insert(p.id, owner).is_some() {
                return Err(WorkspaceError::DuplicateProfileId);
            }
        }

        for (index, c) in file.columns.into_iter().enumerate() {
            let owner = profiles
                .get(&c.profile)
                .ok_or(WorkspaceError::ProfileNotFound)?;
            // 対応サイトが増えたあとに、前の版で書き出した URL のカラムも読めるように、対応サイトの URL も受け取る
            let home = match c.home.as_deref().map(web_address::parse) {
                None => None,
                Some(WebAddress::Web { url, .. } | WebAddress::Supported { url, .. }) => Some(url),
                Some(WebAddress::Invalid) => return Err(WorkspaceError::InvalidAddress),
            };
            if c.auto_refresh_secs == Some(0) {
                return Err(WorkspaceError::InvalidRefreshInterval);
            }
            // 閉じるカラムの ID は使い回さない。WebView と通知が、前のカラムのものと混ざらないように
            let id = next_id("c", self.column_ids().chain(next.column_ids()));
            let width_px = clamp_column_width(c.width_px);
            let zoom_percent = clamp_zoom(c.zoom_percent);
            match owner {
                Owner::Usable(profile) => {
                    let column = Column {
                        id: ColumnId(id),
                        site: profile.site,
                        profile: profile.id.clone(),
                        url: first_url(profile.site, home.as_deref())?,
                        home,
                        width_px,
                        zoom_percent,
                        auto_refresh_secs: c.auto_refresh_secs,
                        notify: c.notify,
                        unknown: UnknownFields::new(),
                    };
                    changes.push(Change::ColumnAdded {
                        column: column.clone(),
                        index: next.columns.len() as u32,
                    });
                    next.columns.push(column);
                }
                Owner::Kept { id: profile, site } => {
                    // 最初の URL は分からない。空にしておくと、このサイトを知る版が読むときに入れる
                    let mut json = object(json!({
                        "id": id,
                        "site": site,
                        "profile": profile,
                        "url": home.as_deref().unwrap_or(""),
                        "width_px": width_px,
                        "zoom_percent": zoom_percent,
                        "auto_refresh_secs": c.auto_refresh_secs,
                        "notify": c.notify,
                    }));
                    if let Some(home) = home {
                        json.insert("home".into(), home.into());
                    }
                    next.kept.columns.push(KeptItem { index, json });
                }
            }
        }

        let s = file.settings;
        let settings = Settings {
            save_root: s
                .windows_save_root
                .unwrap_or_else(|| self.settings.save_root.clone()),
            filename_template: s.filename_template,
            suspend_after_secs: s.suspend_after_secs,
            discard_after_secs: s.discard_after_secs,
            theme: s.theme,
            unknown: self.settings.unknown.clone(),
        };
        validate_settings(&settings)?;
        if self.settings != settings {
            next.settings = settings.clone();
            changes.push(Change::SettingsUpdated { settings });
        }
        *self = next;
        Ok(changes)
    }

    fn column_index(&self, id: &ColumnId) -> Result<usize, WorkspaceError> {
        self.columns
            .iter()
            .position(|c| &c.id == id)
            .ok_or(WorkspaceError::ColumnNotFound)
    }

    fn profile_index(&self, id: &ProfileId) -> Result<usize, WorkspaceError> {
        self.profiles
            .iter()
            .position(|p| &p.id == id)
            .ok_or(WorkspaceError::ProfileNotFound)
    }

    /// `f` が値を変えたら `ColumnUpdated`、変えなければ何も返さない
    fn update_column(
        &mut self,
        id: &ColumnId,
        f: impl FnOnce(&mut Column) -> bool,
    ) -> Result<Vec<Change>, WorkspaceError> {
        let i = self.column_index(id)?;
        if f(&mut self.columns[i]) {
            Ok(vec![Change::ColumnUpdated {
                column: self.columns[i].clone(),
            }])
        } else {
            Ok(vec![])
        }
    }

    /// 前後の空白を落とした名前を返す。同じサイトの中で重ならないこと（`except` は自分自身）
    fn checked_profile_name(
        &self,
        site: SiteId,
        name: &str,
        except: Option<&ProfileId>,
    ) -> Result<String, WorkspaceError> {
        let name = trimmed_profile_name(name)?;
        let lower = name.to_lowercase();
        let dup = self
            .profiles
            .iter()
            .any(|p| p.site == site && Some(&p.id) != except && p.name.to_lowercase() == lower);
        if dup {
            return Err(WorkspaceError::DuplicateProfileName);
        }
        Ok(name)
    }
}

/// 読み込むファイルのプロファイルに当たる、この端末のプロファイル
enum Owner {
    Usable(Profile),
    /// この版の知らないサイトのもの
    Kept {
        id: String,
        site: String,
    },
}

fn object(value: Value) -> UnknownFields {
    match value {
        Value::Object(map) => map,
        _ => UnknownFields::new(),
    }
}

fn trimmed_profile_name(name: &str) -> Result<String, WorkspaceError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_PROFILE_NAME_CHARS {
        return Err(WorkspaceError::InvalidProfileName);
    }
    Ok(name.to_string())
}

/// カラムが最初に開く URL。`home` は `SiteId::Web` だけが持つ
fn first_url(site: SiteId, home: Option<&str>) -> Result<String, WorkspaceError> {
    match (site.home_url(), home) {
        (Some(url), None) | (None, Some(url)) => Ok(url.to_string()),
        _ => Err(WorkspaceError::InvalidAddress),
    }
}

/// 値が変わったら true
fn set<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        false
    } else {
        *slot = value;
        true
    }
}

fn validate_settings(s: &Settings) -> Result<(), WorkspaceError> {
    validate_template(&s.filename_template)?;
    if s.suspend_after_secs == 0 || s.discard_after_secs < s.suspend_after_secs {
        return Err(WorkspaceError::InvalidLifecycleTimes);
    }
    Ok(())
}

impl Workspace {
    /// 使った番号より大きい ID を返す。削除された ID も数えるので、使い回さない
    fn next_profile_id(&mut self) -> String {
        self.raise_profile_seq();
        self.profile_seq += 1;
        format!("p{}", self.profile_seq)
    }

    /// 今ある ID の最大番号まで `profile_seq` を引き上げる。
    /// `profile_seq` のない古い保存ファイルを読んだときに呼ぶ
    pub fn raise_profile_seq(&mut self) {
        let kept = self.kept.profiles.iter().map(|p| p.text("id"));
        let max = self
            .profiles
            .iter()
            .map(|p| p.id.0.as_str())
            .chain(kept)
            .filter_map(profile_number)
            .max()
            .unwrap_or(0);
        self.profile_seq = self.profile_seq.max(max);
    }

    /// 読めなかった設定ファイルの代わりに、空で始める。プロファイル ID は、ファイルに見える番号の次から使う。
    /// 同じ番号を使い直すと、残っているログイン情報を、前の掃除のつもりで消してしまう
    pub fn empty_after(unreadable: &str) -> Self {
        let parts: Vec<&str> = unreadable.split('"').collect();
        let ids = parts.iter().filter_map(|s| profile_number(s));
        let seq = parts
            .windows(2)
            .filter(|w| w[0] == "profile_seq")
            .filter_map(|w| {
                let digits = |c: char| !c.is_ascii_digit();
                w[1].trim_matches(digits).split(digits).next()?.parse().ok()
            });
        Self {
            // 壊れた大きな番号で、次の番号があふれないようにする
            profile_seq: ids
                .chain(seq)
                .filter(|n| *n < 1_000_000_000)
                .max()
                .unwrap_or(0),
            ..Self::default()
        }
    }

    /// 使われているカラム ID。知らないサイトのものも数える
    fn column_ids(&self) -> impl Iterator<Item = &str> {
        let kept = self.kept.columns.iter().map(|c| c.text("id"));
        self.columns.iter().map(|c| c.id.0.as_str()).chain(kept)
    }
}

fn profile_number(id: &str) -> Option<u32> {
    id.strip_prefix('p')?.parse().ok()
}

/// `prefix` + 数字のうち、いま使われている最大の数の次を返す（カラム用）
fn next_id<'a>(prefix: &str, existing: impl Iterator<Item = &'a str>) -> String {
    let max = existing
        .filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", max + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{COLUMN_WIDTH_MAX, COLUMN_WIDTH_MIN};
    use crate::workspace::{ZOOM_MAX, ZOOM_MIN};

    fn ws_with_profile() -> (Workspace, ProfileId) {
        let mut ws = Workspace::default();
        ws.apply(WorkspaceCommand::CreateProfile {
            site: SiteId::X,
            name: "本アカ".into(),
        })
        .unwrap();
        let id = ws.profiles[0].id.clone();
        (ws, id)
    }

    fn add(ws: &mut Workspace, p: &ProfileId) -> ColumnId {
        let ch = ws
            .apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: p.clone(),
            })
            .unwrap();
        match &ch[0] {
            Change::ColumnAdded { column, .. } => column.id.clone(),
            c => panic!("{c:?}"),
        }
    }

    #[test]
    fn a_web_column_keeps_the_address_it_was_made_with() {
        let mut ws = Workspace::default();
        for site in [SiteId::Web, SiteId::X] {
            ws.apply(WorkspaceCommand::CreateProfile {
                site,
                name: "a".into(),
            })
            .unwrap();
        }
        let (web, x) = (ws.profiles[0].id.clone(), ws.profiles[1].id.clone());
        let mut add = |url: &str, profile: &ProfileId| {
            ws.apply(WorkspaceCommand::AddWebColumn {
                url: url.into(),
                profile: profile.clone(),
            })
        };
        add("example.org", &web).unwrap();
        assert_eq!(
            add("https://example.org/", &x),
            Err(WorkspaceError::ProfileSiteMismatch)
        );
        for bad in ["javascript:alert(1)", "https://x.com/home"] {
            assert_eq!(add(bad, &web), Err(WorkspaceError::InvalidAddress), "{bad}");
        }
        // URL のない Web のカラムは作れない
        assert_eq!(
            ws.apply(WorkspaceCommand::AddColumn {
                site: SiteId::Web,
                profile: web,
            }),
            Err(WorkspaceError::InvalidAddress)
        );
        assert_eq!(ws.columns.len(), 1);
        let id = ws.columns[0].id.clone();
        ws.set_column_url(&id, "https://example.org/notifications");
        assert_eq!(ws.columns[0].home_url(), Some("https://example.org/"));
    }

    #[test]
    fn set_column_url_reports_only_real_changes() {
        let (mut ws, p) = ws_with_profile();
        let c = add(&mut ws, &p);
        assert!(!ws.set_column_url(&c, "https://x.com/home"));
        assert!(ws.set_column_url(&c, "https://x.com/notifications"));
        assert_eq!(ws.columns[0].url, "https://x.com/notifications");
        assert!(!ws.set_column_url(&ColumnId("nope".into()), "https://x.com/"));
    }

    #[test]
    fn add_column_uses_defaults_and_reports_index() {
        let (mut ws, p) = ws_with_profile();
        let a = add(&mut ws, &p);
        let ch = ws
            .apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: p,
            })
            .unwrap();
        assert_eq!(ws.columns.len(), 2);
        assert_ne!(ws.columns[0].id, ws.columns[1].id);
        assert_eq!(ws.columns[0].id, a);
        assert_eq!(ws.columns[0].url, "https://x.com/home");
        assert!(matches!(&ch[0], Change::ColumnAdded { index: 1, .. }));
    }

    #[test]
    fn add_column_checks_profile() {
        let (mut ws, p) = ws_with_profile();
        assert_eq!(
            ws.apply(WorkspaceCommand::AddColumn {
                site: SiteId::Pommu,
                profile: p
            }),
            Err(WorkspaceError::ProfileSiteMismatch)
        );
        assert_eq!(
            ws.apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: ProfileId("zz".into())
            }),
            Err(WorkspaceError::ProfileNotFound)
        );
        assert!(ws.columns.is_empty());
    }

    #[test]
    fn ids_are_not_reused_after_removal() {
        let (mut ws, p) = ws_with_profile();
        let a = add(&mut ws, &p);
        let b = add(&mut ws, &p);
        ws.apply(WorkspaceCommand::RemoveColumn { id: b }).unwrap();
        let c = add(&mut ws, &p);
        assert_ne!(a, c);
        assert_eq!(c.0, "c2"); // 最大が c1 なので次は c2。消えた最後の ID は再利用しうるが、いま存在する ID とは重ならない
    }

    #[test]
    fn move_column_reorders_and_checks_range() {
        let (mut ws, p) = ws_with_profile();
        let a = add(&mut ws, &p);
        let b = add(&mut ws, &p);
        let c = add(&mut ws, &p);
        let ch = ws
            .apply(WorkspaceCommand::MoveColumn {
                id: c.clone(),
                to: 0,
            })
            .unwrap();
        assert_eq!(
            ch,
            vec![Change::ColumnMoved {
                id: c.clone(),
                to: 0
            }]
        );
        let order: Vec<_> = ws.columns.iter().map(|x| x.id.clone()).collect();
        assert_eq!(order, vec![c.clone(), a.clone(), b]);
        assert_eq!(
            ws.apply(WorkspaceCommand::MoveColumn {
                id: c.clone(),
                to: 0
            }),
            Ok(vec![])
        );
        assert_eq!(
            ws.apply(WorkspaceCommand::MoveColumn { id: c, to: 3 }),
            Err(WorkspaceError::MoveOutOfRange)
        );
        assert_eq!(
            ws.apply(WorkspaceCommand::MoveColumn {
                id: ColumnId("nope".into()),
                to: 0
            }),
            Err(WorkspaceError::ColumnNotFound)
        );
    }

    #[test]
    fn column_setters_report_only_real_changes() {
        let (mut ws, p) = ws_with_profile();
        let a = add(&mut ws, &p);
        let ch = ws
            .apply(WorkspaceCommand::SetColumnWidth {
                id: a.clone(),
                width_px: 500,
            })
            .unwrap();
        assert!(matches!(&ch[..], [Change::ColumnUpdated { column }] if column.width_px == 500));
        assert_eq!(
            ws.apply(WorkspaceCommand::SetColumnWidth {
                id: a.clone(),
                width_px: 500
            }),
            Ok(vec![])
        );
        ws.apply(WorkspaceCommand::SetColumnWidth {
            id: a.clone(),
            width_px: 1,
        })
        .unwrap();
        assert_eq!(ws.columns[0].width_px, COLUMN_WIDTH_MIN);
        ws.apply(WorkspaceCommand::SetColumnWidth {
            id: a.clone(),
            width_px: 99999,
        })
        .unwrap();
        assert_eq!(ws.columns[0].width_px, COLUMN_WIDTH_MAX);
        ws.apply(WorkspaceCommand::SetAutoRefresh {
            id: a.clone(),
            every_secs: Some(60),
        })
        .unwrap();
        assert_eq!(ws.columns[0].auto_refresh_secs, Some(60));
        assert_eq!(
            ws.apply(WorkspaceCommand::SetAutoRefresh {
                id: a.clone(),
                every_secs: Some(0)
            }),
            Err(WorkspaceError::InvalidRefreshInterval)
        );
        ws.apply(WorkspaceCommand::SetNotify { id: a, on: true })
            .unwrap();
        assert!(ws.columns[0].notify);
    }

    #[test]
    fn deleted_profile_id_is_not_reused() {
        let (mut ws, p) = ws_with_profile();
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
    fn profile_names_are_trimmed_and_unique_per_site() {
        let (mut ws, p) = ws_with_profile();
        assert_eq!(
            ws.apply(WorkspaceCommand::CreateProfile {
                site: SiteId::X,
                name: " 本アカ ".into()
            }),
            Err(WorkspaceError::DuplicateProfileName)
        );
        assert_eq!(
            ws.apply(WorkspaceCommand::CreateProfile {
                site: SiteId::X,
                name: "  ".into()
            }),
            Err(WorkspaceError::InvalidProfileName)
        );
        // 別のサイトなら同じ名前でよい
        ws.apply(WorkspaceCommand::CreateProfile {
            site: SiteId::Pommu,
            name: "本アカ".into(),
        })
        .unwrap();
        let ch = ws
            .apply(WorkspaceCommand::RenameProfile {
                id: p.clone(),
                name: " サブ ".into(),
            })
            .unwrap();
        assert_eq!(
            ch,
            vec![Change::ProfileRenamed {
                id: p.clone(),
                name: "サブ".into()
            }]
        );
        // 自分自身と同じ名前への変更は重複ではない
        assert_eq!(
            ws.apply(WorkspaceCommand::RenameProfile {
                id: p,
                name: "サブ".into()
            }),
            Ok(vec![])
        );
    }

    #[test]
    fn deleting_a_profile_closes_its_columns_first() {
        let (mut ws, p) = ws_with_profile();
        ws.apply(WorkspaceCommand::CreateProfile {
            site: SiteId::X,
            name: "別".into(),
        })
        .unwrap();
        let other = ws.profiles[1].id.clone();
        let a = add(&mut ws, &p);
        let b = ws
            .apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: other.clone(),
            })
            .map(|c| match &c[0] {
                Change::ColumnAdded { column, .. } => column.id.clone(),
                _ => unreachable!(),
            })
            .unwrap();
        let c = add(&mut ws, &p);
        let ch = ws
            .apply(WorkspaceCommand::DeleteProfile { id: p.clone() })
            .unwrap();
        assert_eq!(
            ch,
            vec![
                Change::ColumnRemoved { id: a },
                Change::ColumnRemoved { id: c },
                Change::ProfileRemoved { id: p },
            ]
        );
        assert_eq!(ws.columns.len(), 1);
        assert_eq!(ws.columns[0].id, b);
        assert_eq!(ws.profiles.len(), 1);
    }

    #[test]
    fn zoom_is_kept_per_column_and_clamped() {
        let mut ws = Workspace::default();
        ws.apply(WorkspaceCommand::CreateProfile {
            site: SiteId::X,
            name: "a".into(),
        })
        .unwrap();
        let profile = ws.profiles[0].id.clone();
        for _ in 0..2 {
            ws.apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: profile.clone(),
            })
            .unwrap();
        }
        let id = ws.columns[1].id.clone();
        for (percent, expected) in [(125, 125), (1, ZOOM_MIN), (9999, ZOOM_MAX)] {
            ws.apply(WorkspaceCommand::SetColumnZoom {
                id: id.clone(),
                percent,
            })
            .unwrap();
            assert_eq!(ws.columns[1].zoom_percent, expected);
        }
        assert_eq!(ws.columns[0].zoom_percent, ZOOM_DEFAULT);
    }

    #[test]
    fn settings_are_validated() {
        let (mut ws, _) = ws_with_profile();
        let ok = Settings {
            filename_template: "{site}_{postId}_{n}".into(),
            ..Settings::default()
        };
        let ch = ws
            .apply(WorkspaceCommand::UpdateSettings {
                settings: ok.clone(),
            })
            .unwrap();
        assert_eq!(
            ch,
            vec![Change::SettingsUpdated {
                settings: ok.clone()
            }]
        );
        assert_eq!(
            ws.apply(WorkspaceCommand::UpdateSettings { settings: ok }),
            Ok(vec![])
        );

        let bad_tpl = Settings {
            filename_template: "{nope}".into(),
            ..Settings::default()
        };
        assert!(matches!(
            ws.apply(WorkspaceCommand::UpdateSettings { settings: bad_tpl }),
            Err(WorkspaceError::InvalidFilenameTemplate(_))
        ));
        let bad_times = Settings {
            suspend_after_secs: 600,
            discard_after_secs: 60,
            ..Settings::default()
        };
        assert_eq!(
            ws.apply(WorkspaceCommand::UpdateSettings {
                settings: bad_times
            }),
            Err(WorkspaceError::InvalidLifecycleTimes)
        );
        let zero = Settings {
            suspend_after_secs: 0,
            ..Settings::default()
        };
        assert_eq!(
            ws.apply(WorkspaceCommand::UpdateSettings { settings: zero }),
            Err(WorkspaceError::InvalidLifecycleTimes)
        );
        assert_eq!(ws.settings.filename_template, "{site}_{postId}_{n}");
    }
}
