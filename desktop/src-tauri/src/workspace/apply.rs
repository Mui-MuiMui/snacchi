//! `Workspace::apply`：命令を検査してから適用し、起きた変更を返す。
//! 失敗したときはワークスペースを変えない（検査をすべて済ませてから書き換える）。

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{json, Value};
use ts_rs::TS;

use super::icon::is_icon;
use super::model::default_set_name;
use super::transfer::{FileSet, FileSite};
use super::{
    clamp_column_width, clamp_zoom, Column, ColumnId, ColumnSet, Kept, KeptItem, Profile,
    ProfileId, SetId, Settings, SettingsFile, SiteId, UnknownFields, Workspace, WorkspaceCommand,
    COLUMN_WIDTH_DEFAULT, ZOOM_DEFAULT,
};
use crate::lang::{tr, Lang};
use crate::media::filename::{settle_template, validate_template, TemplateError};
use crate::post_link;
use crate::read_later::now;
use crate::web_address::{self, WebAddress};

const MAX_NAME_CHARS: usize = 64;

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
    /// セットの増減、名前、並び、切り替え。閉じるカラムの `ColumnRemoved` が先に並ぶ
    SetsUpdated {
        current: SetId,
    },
    /// 何をスマホと同期するか
    SyncUpdated,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkspaceError {
    #[error("{}", tr("カラムが見つかりません", "Column not found"))]
    ColumnNotFound,
    #[error("{}", tr("プロファイルが見つかりません", "Profile not found"))]
    ProfileNotFound,
    #[error(
        "{}",
        tr(
            "プロファイルのサイトとカラムのサイトが違います",
            "The profile and the column are for different sites"
        )
    )]
    ProfileSiteMismatch,
    #[error("{}", tr("開けない URL です", "This URL can’t be opened"))]
    InvalidAddress,
    #[error(
        "{}",
        tr(
            "このページは、最初に開くページにできません",
            "This page can’t be used as the start page"
        )
    )]
    InvalidStartPage,
    #[error(
        "{}",
        tr(
            "この画像は、アイコンにできません",
            "This image can’t be used as an icon"
        )
    )]
    InvalidIcon,
    #[error(
        "{}",
        tr(
            "プロファイル名が空か長すぎます",
            "The profile name is empty or too long"
        )
    )]
    InvalidProfileName,
    #[error(
        "{}",
        tr(
            "同じ名前のプロファイルがあります",
            "A profile with this name already exists"
        )
    )]
    DuplicateProfileName,
    #[error("{}", tr("プロファイル ID が重複しています", "Duplicate profile ID"))]
    DuplicateProfileId,
    #[error("{}", tr("セットが見つかりません", "Set not found"))]
    SetNotFound,
    #[error(
        "{}",
        tr("セット名が空か長すぎます", "The set name is empty or too long")
    )]
    InvalidSetName,
    #[error(
        "{}",
        tr("同じ名前のセットがあります", "A set with this name already exists")
    )]
    DuplicateSetName,
    #[error("{}", tr("セット ID が重複しています", "Duplicate set ID"))]
    DuplicateSetId,
    #[error(
        "{}",
        tr("最後のセットは削除できません", "The last set can’t be deleted")
    )]
    LastSet,
    #[error("{}", tr("移動先が範囲外です", "Can’t move it there"))]
    MoveOutOfRange,
    #[error(
        "{}",
        tr(
            "自動更新の間隔は 1 秒以上にしてください",
            "The auto-refresh interval must be at least 1 second"
        )
    )]
    InvalidRefreshInterval,
    #[error("{}", tr!("ファイル名の形式が不正です: {0}", "Invalid file name format: {0}", .0))]
    InvalidFilenameTemplate(#[from] TemplateError),
    #[error("{}", tr("休止と破棄の時間が不正です（休止は 1 秒以上、破棄は休止以上）", "Invalid pause or unload time (pause must be at least 1 second, and unload can’t be shorter than pause)"))]
    InvalidLifecycleTimes,
    #[error("{}", tr("通知を止める時間帯が不正です", "Invalid quiet hours"))]
    InvalidQuietHours,
}

impl Workspace {
    pub fn apply(&mut self, cmd: WorkspaceCommand) -> Result<Vec<Change>, WorkspaceError> {
        match cmd {
            WorkspaceCommand::AddColumn { site, profile, set } => {
                self.add_column(site, profile, None, set)
            }
            WorkspaceCommand::AddWebColumn { url, profile, set } => {
                match web_address::parse(&url) {
                    WebAddress::Web { url, .. } => {
                        self.add_column(SiteId::Web, profile, Some(url), set)
                    }
                    // 対応サイトの URL は、UI が先に見分けて、そのサイトのカラムとして足す
                    WebAddress::Supported { .. } | WebAddress::Invalid => {
                        Err(WorkspaceError::InvalidAddress)
                    }
                }
            }
            WorkspaceCommand::RemoveColumn { id } => {
                let i = self.column_index(&id)?;
                self.columns.remove(i);
                Ok(vec![Change::ColumnRemoved { id }])
            }
            WorkspaceCommand::MoveColumn { id, to } => {
                let from = self.column_index(&id)?;
                let set = &self.columns[from].set;
                let peers: Vec<usize> = (0..self.columns.len())
                    .filter(|&i| &self.columns[i].set == set)
                    .collect();
                // 同じセットのカラムだけを数えた位置に、いまあるカラムの場所へ入れる
                let to_i = *peers
                    .get(to as usize)
                    .ok_or(WorkspaceError::MoveOutOfRange)?;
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
            WorkspaceCommand::SetSaveLiked { id, on } => {
                self.update_column(&id, |c| set(&mut c.save_liked, on))
            }
            WorkspaceCommand::SetStartPage { id, url } => {
                let site = self.columns[self.column_index(&id)?].site;
                let url = url.map(|u| start_page(site, &u)).transpose()?;
                self.update_column(&id, |c| set(&mut c.start_url, url))
            }
            WorkspaceCommand::SetColumnIcon { id, icon } => {
                if icon.as_deref().is_some_and(|i| !is_icon(i)) {
                    return Err(WorkspaceError::InvalidIcon);
                }
                let now = now();
                self.update_column(&id, |c| {
                    // 時計を戻しても、前の変更より後にする
                    let at = now.max(c.icon_at.map_or(0, |old| old + 1));
                    set(&mut c.icon, icon) && set(&mut c.icon_at, Some(at))
                })
            }
            WorkspaceCommand::MoveColumnToSet { id, set } => {
                let from = self.column_index(&id)?;
                self.set_index(&set)?;
                if self.columns[from].set == set {
                    return Ok(vec![]);
                }
                let mut column = self.columns.remove(from);
                column.set = set;
                self.columns.push(column.clone());
                let mut changes = vec![Change::ColumnUpdated { column }];
                changes.extend(self.sets_updated());
                Ok(changes)
            }
            WorkspaceCommand::CopyColumnToSet { id, set } => {
                let from = self.column_index(&id)?;
                self.set_index(&set)?;
                Ok(vec![self.copy_column(from, set)])
            }
            WorkspaceCommand::AddSet { name, copy_current } => {
                let name = self.checked_set_name(&name, None)?;
                let copied = (0..self.columns.len())
                    .filter(|&i| copy_current && self.columns[i].set == self.current_set)
                    .collect::<Vec<_>>();
                let id = SetId(next_id("s", self.set_ids()));
                self.sets.push(ColumnSet {
                    id: id.clone(),
                    name,
                    unknown: UnknownFields::new(),
                });
                self.current_set = id.clone();
                let mut changes: Vec<Change> = copied
                    .into_iter()
                    .map(|i| self.copy_column(i, id.clone()))
                    .collect();
                changes.extend(self.sets_updated());
                Ok(changes)
            }
            WorkspaceCommand::RenameSet { id, name } => {
                let i = self.set_index(&id)?;
                let name = self.checked_set_name(&name, Some(&id))?;
                if !set(&mut self.sets[i].name, name) {
                    return Ok(vec![]);
                }
                Ok(self.sets_updated())
            }
            WorkspaceCommand::MoveSet { id, to } => {
                let from = self.set_index(&id)?;
                let to = to as usize;
                if to >= self.sets.len() {
                    return Err(WorkspaceError::MoveOutOfRange);
                }
                if from == to {
                    return Ok(vec![]);
                }
                let moved = self.sets.remove(from);
                self.sets.insert(to, moved);
                Ok(self.sets_updated())
            }
            WorkspaceCommand::DeleteSet { id } => {
                let i = self.set_index(&id)?;
                if self.sets.len() == 1 {
                    return Err(WorkspaceError::LastSet);
                }
                self.sets.remove(i);
                if self.current_set == id {
                    self.current_set = self.sets[i.min(self.sets.len() - 1)].id.clone();
                }
                // 知らないサイトのカラムは画面に出せず、確かめてもらえないので消さない。知る版が読むときに、そのときのセットに入る
                let mut changes: Vec<Change> = self
                    .columns
                    .iter()
                    .filter(|c| c.set == id)
                    .map(|c| Change::ColumnRemoved { id: c.id.clone() })
                    .collect();
                self.columns.retain(|c| c.set != id);
                changes.extend(self.sets_updated());
                Ok(changes)
            }
            WorkspaceCommand::SwitchSet { id } => {
                self.set_index(&id)?;
                if !set(&mut self.current_set, id) {
                    return Ok(vec![]);
                }
                Ok(self.sets_updated())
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
                let old = std::mem::replace(&mut self.profiles[i].name, name.clone());
                self.renamed(site, &old, &name, now());
                Ok(vec![Change::ProfileRenamed { id, name }])
            }
            WorkspaceCommand::DeleteProfile { id } => {
                let i = self.profile_index(&id)?;
                let Profile { site, name, .. } = self.profiles[i].clone();
                self.deleted(site, &name, now());
                Ok(self.drop_profile(i))
            }
            WorkspaceCommand::UpdateSettings { settings } => {
                validate_settings(&settings)?;
                if self.settings == settings {
                    return Ok(vec![]);
                }
                self.settings = settings.clone();
                self.name_default_set();
                Ok(vec![Change::SettingsUpdated { settings }])
            }
            WorkspaceCommand::SetSyncFeature { feature, on } => {
                let changed = self.set_sync_feature(feature, on, now());
                Ok(changed.then_some(Change::SyncUpdated).into_iter().collect())
            }
            WorkspaceCommand::SetProfileSync { profiles, on } => {
                let names = profiles.iter().map(|p| trimmed_name(&p.name));
                let names: Option<Vec<_>> = names.collect();
                let names = names.ok_or(WorkspaceError::InvalidProfileName)?;
                let (now, mut changed) = (now(), false);
                for (p, name) in profiles.iter().zip(&names) {
                    changed |= self.set_profile_sync(p.site, name, on, now);
                }
                Ok(changed.then_some(Change::SyncUpdated).into_iter().collect())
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

    /// 最初に開くページを選んであるカラムを、そのページに戻す。起動したときに呼ぶ
    pub fn return_to_start_pages(&mut self) {
        for c in &mut self.columns {
            if let Some(start) = &c.start_url {
                c.url = start.clone();
            }
        }
    }

    /// プロファイルと、使っているカラムをなくす
    pub(super) fn drop_profile(&mut self, index: usize) -> Vec<Change> {
        let id = self.profiles.remove(index).id;
        let (gone, left) = std::mem::take(&mut self.columns)
            .into_iter()
            .partition(|c| c.profile == id);
        self.columns = left;
        let gone: Vec<Column> = gone;
        let removed = gone.into_iter().map(|c| Change::ColumnRemoved { id: c.id });
        removed.chain([Change::ProfileRemoved { id }]).collect()
    }

    pub(super) fn add_column(
        &mut self,
        site: SiteId,
        profile: ProfileId,
        home: Option<String>,
        set: Option<SetId>,
    ) -> Result<Vec<Change>, WorkspaceError> {
        let url = first_url(site, home.as_deref())?;
        let p = &self.profiles[self.profile_index(&profile)?];
        if p.site != site {
            return Err(WorkspaceError::ProfileSiteMismatch);
        }
        let set = set.unwrap_or_else(|| self.current_set.clone());
        self.set_index(&set)?;
        let column = Column {
            id: self.next_column_id(),
            url,
            home,
            start_url: None,
            icon: None,
            icon_at: None,
            site,
            profile,
            width_px: COLUMN_WIDTH_DEFAULT,
            zoom_percent: ZOOM_DEFAULT,
            auto_refresh_secs: None,
            notify: false,
            save_liked: false,
            set,
            unknown: UnknownFields::new(),
        };
        let index = self.columns.len() as u32;
        self.columns.push(column.clone());
        Ok(vec![Change::ColumnAdded { column, index }])
    }

    fn import(&mut self, file: SettingsFile) -> Result<Vec<Change>, WorkspaceError> {
        let (sets, set_of) = imported_sets(file.sets)?;
        let sets_changed = self.sets != sets || self.current_set != sets[0].id;
        let mut next = Workspace {
            columns: vec![],
            column_seq: self.column_seq.max(self.max_column_number()),
            current_set: sets[0].id.clone(),
            sets,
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
            let name = trimmed_name(&p.name).ok_or(WorkspaceError::InvalidProfileName)?;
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
            let ColumnId(id) = next.next_column_id();
            let width_px = clamp_column_width(c.width_px);
            let zoom_percent = clamp_zoom(c.zoom_percent);
            // アイコンだけのために、設定全体を断らない
            let icon = c.icon.filter(|i| is_icon(i));
            let set = c.set.and_then(|s| set_of.get(&s).cloned());
            let set = set.unwrap_or_else(|| next.current_set.clone());
            match owner {
                Owner::Usable(profile) => {
                    let first = first_url(profile.site, home.as_deref())?;
                    let start_url = c.start_url.map(|u| start_page(profile.site, &u));
                    let start_url = start_url.transpose()?;
                    let column = Column {
                        id: ColumnId(id),
                        site: profile.site,
                        profile: profile.id.clone(),
                        url: start_url.clone().unwrap_or(first),
                        home,
                        start_url,
                        icon,
                        icon_at: None,
                        width_px,
                        zoom_percent,
                        auto_refresh_secs: c.auto_refresh_secs,
                        notify: c.notify,
                        save_liked: c.save_liked,
                        set,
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
                    if c.save_liked {
                        json.insert("save_liked".into(), true.into());
                    }
                    if let Some(home) = home {
                        json.insert("home".into(), home.into());
                    }
                    if let Some(start_url) = c.start_url {
                        json.insert("start_url".into(), start_url.into());
                    }
                    if let Some(icon) = icon {
                        json.insert("icon".into(), icon.into());
                    }
                    if !next.has_only_the_default_set() {
                        json.insert("set".into(), set.0.into());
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
            filename_template: settle_template(s.filename_template),
            suspend_after_secs: s.suspend_after_secs,
            discard_after_secs: s.discard_after_secs,
            theme: s.theme,
            close_to_tray: s
                .windows_close_to_tray
                .unwrap_or(self.settings.close_to_tray),
            quiet_hours: s.quiet_hours.unwrap_or(self.settings.quiet_hours),
            language: s.language.unwrap_or(self.settings.language),
            unknown: self.settings.unknown.clone(),
        };
        validate_settings(&settings)?;
        if self.settings != settings {
            next.settings = settings.clone();
            next.name_default_set();
            changes.push(Change::SettingsUpdated { settings });
        }
        if sets_changed {
            changes.extend(next.sets_updated());
        }
        *self = next;
        Ok(changes)
    }

    fn copy_column(&mut self, from: usize, set: SetId) -> Change {
        let column = Column {
            id: self.next_column_id(),
            set,
            ..self.columns[from].clone()
        };
        let index = self.columns.len() as u32;
        self.columns.push(column.clone());
        Change::ColumnAdded { column, index }
    }

    fn sets_updated(&self) -> Vec<Change> {
        vec![Change::SetsUpdated {
            current: self.current_set.clone(),
        }]
    }

    /// セットを使っていないか。このときは、保存ファイルと書き出すファイルにセットのことを書かない
    pub fn has_only_the_default_set(&self) -> bool {
        matches!(&self.sets[..], [only] if only.unknown.is_empty()
            && [Lang::Ja, Lang::En].iter().any(|&l| only.name == default_set_name(l)))
    }

    /// セットを使っていないときのセットの名前を、設定の言語に合わせる
    pub(super) fn name_default_set(&mut self) {
        if self.has_only_the_default_set() {
            self.sets[0].name = default_set_name(self.settings.language.resolve()).into();
        }
    }

    fn set_index(&self, id: &SetId) -> Result<usize, WorkspaceError> {
        self.sets
            .iter()
            .position(|s| &s.id == id)
            .ok_or(WorkspaceError::SetNotFound)
    }

    /// 使われているセット ID。知らないサイトのカラムが覚えているものも数える
    fn set_ids(&self) -> impl Iterator<Item = &str> {
        let kept = self.kept.columns.iter().map(|c| c.text("set"));
        self.sets.iter().map(|s| s.id.0.as_str()).chain(kept)
    }

    fn checked_set_name(
        &self,
        name: &str,
        except: Option<&SetId>,
    ) -> Result<String, WorkspaceError> {
        let name = trimmed_name(name).ok_or(WorkspaceError::InvalidSetName)?;
        let lower = name.to_lowercase();
        let mut others = self.sets.iter().filter(|s| Some(&s.id) != except);
        if others.any(|s| s.name.to_lowercase() == lower) {
            return Err(WorkspaceError::DuplicateSetName);
        }
        Ok(name)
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
        let name = trimmed_name(name).ok_or(WorkspaceError::InvalidProfileName)?;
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

/// 前後の空白を落とした名前。空か長すぎれば `None`
pub(super) fn trimmed_name(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty() && name.chars().count() <= MAX_NAME_CHARS).then(|| name.to_string())
}

/// 読み込むファイルのセットと、ファイルの中の ID からの対応。セットのないファイルは、最初のセット 1 つにする
fn imported_sets(
    listed: Vec<FileSet>,
) -> Result<(Vec<ColumnSet>, HashMap<SetId, SetId>), WorkspaceError> {
    if listed.is_empty() {
        return Ok((vec![ColumnSet::default()], HashMap::new()));
    }
    let mut next = Workspace {
        sets: vec![],
        ..Workspace::default()
    };
    let mut set_of = HashMap::new();
    for s in listed {
        next.apply(WorkspaceCommand::AddSet {
            name: s.name,
            copy_current: false,
        })?;
        if set_of.insert(s.id, next.current_set.clone()).is_some() {
            return Err(WorkspaceError::DuplicateSetId);
        }
    }
    Ok((next.sets, set_of))
}

/// カラムが最初に開く URL。`home` は `SiteId::Web` だけが持つ
fn first_url(site: SiteId, home: Option<&str>) -> Result<String, WorkspaceError> {
    match (site.home_url(), home) {
        (Some(url), None) | (None, Some(url)) => Ok(url.to_string()),
        _ => Err(WorkspaceError::InvalidAddress),
    }
}

/// 最初に開くページにする URL。そのサイトのページだけを受け取り、追跡用のパラメータは落とす。
/// 決まりは Android 版と同じで、`adapters/fixtures/start-pages.json` で突き合わせる
fn start_page(site: SiteId, url: &str) -> Result<String, WorkspaceError> {
    let found = if site == SiteId::Web {
        match web_address::parse(url) {
            WebAddress::Web { url, .. } | WebAddress::Supported { url, .. } => Some(url),
            WebAddress::Invalid => None,
        }
    } else {
        post_link::normalize(url)
            .filter(|(of, _)| *of == site)
            .map(|(_, url)| url)
    };
    found.ok_or(WorkspaceError::InvalidStartPage)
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
    if s.quiet_hours.start_mins.max(s.quiet_hours.end_mins) >= 24 * 60 {
        return Err(WorkspaceError::InvalidQuietHours);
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

    /// 使った番号より大きい ID を返す。閉じたカラムの ID も数えるので、使い回さない
    fn next_column_id(&mut self) -> ColumnId {
        self.raise_column_seq();
        self.column_seq += 1;
        ColumnId(format!("c{}", self.column_seq))
    }

    /// 今ある ID の最大番号まで `column_seq` を引き上げる
    pub fn raise_column_seq(&mut self) {
        self.column_seq = self.column_seq.max(self.max_column_number());
    }

    /// 今あるカラムの、ID の最大番号。知らないサイトのものも数える
    pub fn max_column_number(&self) -> u32 {
        let kept = self.kept.columns.iter().map(|c| c.text("id"));
        let ids = self.columns.iter().map(|c| c.id.0.as_str()).chain(kept);
        ids.filter_map(column_number).max().unwrap_or(0)
    }

    /// 読めなかった設定ファイルの代わりに、空で始める。プロファイルとカラムの ID は、ファイルに見える番号の次から使う。
    /// 同じ番号を使い直すと、残っているログイン情報を、前の掃除のつもりで消してしまう
    pub fn empty_after(unreadable: &str) -> Self {
        let parts: Vec<&str> = unreadable.split('"').collect();
        let last = |number: fn(&str) -> Option<u32>, key: &str| {
            let ids = parts.iter().filter_map(|s| number(s));
            let seq = parts.windows(2).filter(|w| w[0] == key).filter_map(|w| {
                let digits = |c: char| !c.is_ascii_digit();
                w[1].trim_matches(digits).split(digits).next()?.parse().ok()
            });
            // 壊れた大きな番号で、次の番号があふれないようにする
            ids.chain(seq)
                .filter(|n| *n < 1_000_000_000)
                .max()
                .unwrap_or(0)
        };
        Self {
            profile_seq: last(profile_number, "profile_seq"),
            column_seq: last(column_number, "column_seq"),
            ..Self::default()
        }
    }
}

fn column_number(id: &str) -> Option<u32> {
    id.strip_prefix('c')?.parse().ok()
}

fn profile_number(id: &str) -> Option<u32> {
    id.strip_prefix('p')?.parse().ok()
}

/// `prefix` + 数字のうち、いま使われている最大の数の次を返す（セット用）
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
                set: None,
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
                set: None,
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
                set: None,
            }),
            Err(WorkspaceError::InvalidAddress)
        );
        assert_eq!(ws.columns.len(), 1);
        let id = ws.columns[0].id.clone();
        ws.set_column_url(&id, "https://example.org/notifications");
        assert_eq!(ws.columns[0].home_url(), Some("https://example.org/"));
    }

    #[test]
    fn start_pages_shared_cases() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../adapters/fixtures/start-pages.json"
        );
        let cases: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(!cases.is_empty());
        for c in cases {
            let site = serde_json::from_value(c["site"].clone()).unwrap();
            let got = start_page(site, c["url"].as_str().unwrap()).ok();
            assert_eq!(got.as_deref(), c["saved"].as_str(), "{}", c["name"]);
        }
    }

    #[test]
    fn a_column_goes_back_to_its_start_page_until_it_is_cleared() {
        let (mut ws, p) = ws_with_profile();
        let c = add(&mut ws, &p);
        let list = "https://x.com/i/lists/1";
        let start = |url: Option<&str>| WorkspaceCommand::SetStartPage {
            id: c.clone(),
            url: url.map(str::to_owned),
        };
        ws.apply(start(Some(list))).unwrap();
        assert_eq!(ws.columns[0].url, "https://x.com/home"); // 選んだだけでは移動しない
        ws.set_column_url(&c, "https://x.com/a/status/1");
        ws.apply(WorkspaceCommand::AddSet {
            name: "b".into(),
            copy_current: true,
        })
        .unwrap();
        ws.return_to_start_pages();
        let urls: Vec<_> = ws.columns.iter().map(|c| c.url.as_str()).collect();
        assert_eq!(urls, [list, list]); // セットにコピーしても持っていく
        assert_eq!(
            ws.apply(start(Some("https://bsky.app/"))),
            Err(WorkspaceError::InvalidStartPage)
        );
        assert_eq!(ws.columns[0].home_url(), Some(list));
        ws.apply(start(None)).unwrap();
        ws.set_column_url(&c, "https://x.com/a/status/1");
        ws.return_to_start_pages();
        assert_eq!(ws.columns[0].url, "https://x.com/a/status/1");
        assert_eq!(ws.columns[0].home_url(), Some("https://x.com/home"));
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
                set: None,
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
                profile: p,
                set: None,
            }),
            Err(WorkspaceError::ProfileSiteMismatch)
        );
        assert_eq!(
            ws.apply(WorkspaceCommand::AddColumn {
                site: SiteId::X,
                profile: ProfileId("zz".into()),
                set: None,
            }),
            Err(WorkspaceError::ProfileNotFound)
        );
        assert!(ws.columns.is_empty());
    }

    #[test]
    fn ids_are_not_reused_after_removal() {
        use crate::workspace::store::{from_json, to_json};
        let (mut ws, p) = ws_with_profile();
        add(&mut ws, &p);
        let b = add(&mut ws, &p);
        assert!(to_json(&ws).unwrap().get("column_seq").is_none()); // 0.2.0 でも読める形
        ws.apply(WorkspaceCommand::RemoveColumn { id: b }).unwrap();
        // 閉じたあとに起動し直しても、覚えている
        let mut ws = from_json(to_json(&ws).unwrap()).unwrap();
        assert_eq!(add(&mut ws, &p).0, "c3");
        // 設定ファイルが壊れて、空から始めるときも
        ws.apply(WorkspaceCommand::RemoveColumn {
            id: ColumnId("c3".into()),
        })
        .unwrap();
        let text = to_json(&ws).unwrap().to_string();
        assert_eq!(Workspace::empty_after(&text).column_seq, 3);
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
        ws.apply(WorkspaceCommand::SetNotify {
            id: a.clone(),
            on: true,
        })
        .unwrap();
        assert!(ws.columns[0].notify);
        assert!(!ws.columns[0].save_liked);
        ws.apply(WorkspaceCommand::SetSaveLiked { id: a, on: true })
            .unwrap();
        assert!(ws.columns[0].save_liked);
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
                set: None,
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
                set: None,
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

    fn add_set(ws: &mut Workspace, name: &str) -> SetId {
        ws.apply(WorkspaceCommand::AddSet {
            name: name.into(),
            copy_current: false,
        })
        .unwrap();
        ws.current_set.clone()
    }

    #[test]
    fn a_new_set_is_shown_and_gets_the_next_columns() {
        let (mut ws, p) = ws_with_profile();
        let old = add(&mut ws, &p);
        let first = ws.current_set.clone();
        let second = add_set(&mut ws, " 交流用 ");
        let new = add(&mut ws, &p);
        assert_eq!(ws.sets[1].name, "交流用");
        let set_of = |id| &ws.columns.iter().find(|c| &c.id == id).unwrap().set;
        assert_eq!((set_of(&old), set_of(&new)), (&first, &second));
    }

    #[test]
    fn a_column_can_be_added_to_a_set_that_is_not_shown() {
        let (mut ws, p) = ws_with_profile();
        let first = ws.current_set.clone();
        let second = add_set(&mut ws, "交流用");
        let to = |set: &str| WorkspaceCommand::AddColumn {
            site: SiteId::X,
            profile: p.clone(),
            set: Some(SetId(set.into())),
        };
        ws.apply(to(&first.0)).unwrap();
        assert_eq!((&ws.columns[0].set, &ws.current_set), (&first, &second));
        assert_eq!(ws.apply(to("s9")), Err(WorkspaceError::SetNotFound));
        assert_eq!(ws.columns.len(), 1);
    }

    #[test]
    fn switching_sets_closes_nothing() {
        let (mut ws, p) = ws_with_profile();
        add(&mut ws, &p);
        let first = ws.current_set.clone();
        add_set(&mut ws, "交流用");
        let switch = || WorkspaceCommand::SwitchSet { id: first.clone() };
        let changes = ws.apply(switch()).unwrap();
        let current = first.clone();
        assert_eq!(changes, vec![Change::SetsUpdated { current }]);
        assert_eq!(ws.columns.len(), 1);
        assert_eq!(ws.apply(switch()).unwrap(), vec![]);
        let ghost = WorkspaceCommand::SwitchSet {
            id: SetId("s9".into()),
        };
        assert_eq!(ws.apply(ghost), Err(WorkspaceError::SetNotFound));
    }

    #[test]
    fn a_column_moves_to_the_end_of_another_set_as_itself() {
        let (mut ws, p) = ws_with_profile();
        let a = add(&mut ws, &p);
        let first = ws.current_set.clone();
        let second = add_set(&mut ws, "交流用");
        let b = add(&mut ws, &p);
        let to = |id: &ColumnId, set: &SetId| WorkspaceCommand::MoveColumnToSet {
            id: id.clone(),
            set: set.clone(),
        };
        let changes = ws.apply(to(&a, &second)).unwrap();
        assert!(!changes
            .iter()
            .any(|c| matches!(c, Change::ColumnRemoved { .. } | Change::ColumnAdded { .. })));
        let ids: Vec<_> = ws.columns.iter().map(|c| c.id.clone()).collect();
        assert_eq!(ids, [b, a.clone()]);
        assert!(ws.columns.iter().all(|c| c.set == second));
        assert_eq!(ws.apply(to(&a, &second)).unwrap(), vec![]);
        ws.apply(to(&a, &first)).unwrap();
        assert_eq!(
            ws.apply(to(&a, &SetId("s9".into()))),
            Err(WorkspaceError::SetNotFound)
        );
    }

    #[test]
    fn an_icon_is_kept_with_the_column_until_it_is_cleared() {
        let (mut ws, p) = ws_with_profile();
        let id = add(&mut ws, &p);
        let set = |icon: Option<&str>| WorkspaceCommand::SetColumnIcon {
            id: id.clone(),
            icon: icon.map(str::to_owned),
        };
        let icon =
            "data:image/webp;base64,UklGRiIAAABXRUJQVlA4IBYAAAAwAQCdASoBAAEADsD+JaQAA3AAAAAA";
        ws.apply(set(Some(icon))).unwrap();
        assert_eq!(
            ws.apply(set(Some("C:\\icon.png"))),
            Err(WorkspaceError::InvalidIcon)
        );
        let second = add_set(&mut ws, "交流用");
        ws.apply(WorkspaceCommand::CopyColumnToSet {
            id: id.clone(),
            set: second,
        })
        .unwrap();
        ws.apply(set(None)).unwrap();
        let icons: Vec<_> = ws.columns.iter().map(|c| c.icon.as_deref()).collect();
        assert_eq!(icons, [None, Some(icon)]);
    }

    #[test]
    fn a_copied_column_keeps_its_settings_and_the_original() {
        let (mut ws, p) = ws_with_profile();
        let a = add(&mut ws, &p);
        let first = ws.current_set.clone();
        ws.apply(WorkspaceCommand::SetColumnZoom {
            id: a.clone(),
            percent: 150,
        })
        .unwrap();
        ws.apply(WorkspaceCommand::AddSet {
            name: "写し".into(),
            copy_current: true,
        })
        .unwrap();
        let copy = &ws.columns[1];
        assert_ne!(copy.id, a);
        assert_eq!((copy.zoom_percent, &copy.profile), (150, &p));
        assert_eq!((&ws.columns[0].set, &copy.set), (&first, &ws.current_set));
        let id = copy.id.clone();
        ws.apply(WorkspaceCommand::CopyColumnToSet { id, set: first })
            .unwrap();
        assert_eq!(ws.columns.len(), 3);
    }

    #[test]
    fn columns_move_within_their_own_set() {
        let (mut ws, p) = ws_with_profile();
        let a = add(&mut ws, &p);
        let first = ws.current_set.clone();
        add_set(&mut ws, "交流用");
        let other = add(&mut ws, &p);
        ws.apply(WorkspaceCommand::SwitchSet { id: first.clone() })
            .unwrap();
        let b = add(&mut ws, &p);
        let c = add(&mut ws, &p);
        let shown = |ws: &Workspace| -> Vec<ColumnId> {
            let mine = ws.columns.iter().filter(|c| c.set == first);
            mine.map(|c| c.id.clone()).collect()
        };
        let mut go = |id: &ColumnId, to| {
            let id = id.clone();
            ws.apply(WorkspaceCommand::MoveColumn { id, to })
                .map(|_| shown(&ws))
        };
        assert_eq!(go(&a, 1).unwrap(), [b.clone(), a.clone(), c.clone()]);
        assert_eq!(go(&c, 0).unwrap(), [c.clone(), b.clone(), a.clone()]);
        assert_eq!(go(&c, 2).unwrap(), [b, a.clone(), c]);
        assert_eq!(go(&a, 3), Err(WorkspaceError::MoveOutOfRange));
        assert_eq!(go(&other, 1), Err(WorkspaceError::MoveOutOfRange));
    }

    #[test]
    fn deleting_a_set_closes_its_columns_and_shows_a_neighbor() {
        let (mut ws, p) = ws_with_profile();
        let kept = add(&mut ws, &p);
        let first = ws.current_set.clone();
        let second = add_set(&mut ws, "交流用");
        let gone = add(&mut ws, &p);
        let delete = |id: &SetId| WorkspaceCommand::DeleteSet { id: id.clone() };
        let changes = ws.apply(delete(&second)).unwrap();
        let current = first.clone();
        assert_eq!(
            changes,
            [
                Change::ColumnRemoved { id: gone },
                Change::SetsUpdated { current }
            ]
        );
        assert_eq!(ws.columns[0].id, kept);
        assert_eq!(ws.current_set, first);
        assert_eq!(ws.profiles.len(), 1);
        assert_eq!(ws.apply(delete(&first)), Err(WorkspaceError::LastSet));
    }

    #[test]
    fn sets_are_renamed_and_reordered() {
        let mut ws = Workspace::default();
        let first = ws.current_set.clone();
        let second = add_set(&mut ws, "交流用");
        let rename = |id: &SetId, name: &str| WorkspaceCommand::RenameSet {
            id: id.clone(),
            name: name.into(),
        };
        ws.apply(rename(&first, "絵を見る用")).unwrap();
        assert_eq!(
            ws.apply(rename(&first, "交流用")),
            Err(WorkspaceError::DuplicateSetName)
        );
        assert_eq!(
            ws.apply(rename(&first, "  ")),
            Err(WorkspaceError::InvalidSetName)
        );
        ws.apply(WorkspaceCommand::MoveSet { id: second, to: 0 })
            .unwrap();
        let names: Vec<_> = ws.sets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["交流用", "絵を見る用"]);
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
