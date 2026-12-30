//! 同期する端末とそろえるプロファイル（architecture.md §4.13）。SNS、名前、アイコンだけを伝え、カラムとログイン情報は伝えない。
//!
//! 決まりは Android 版（`SharedProfiles.kt`）と同じで、`adapters/fixtures/sync/profile-cases.json` で突き合わせる。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::apply::trimmed_name;
use super::icon::is_icon;
use super::{Change, Column, SiteId, Workspace};

/// 1 回の同期で受け取る数の上限
const MAX_PROFILES: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SharedProfile {
    pub site: SiteId,
    pub name: String,
    /// `icon` も `icon_at` もなければ、アイコンを選んだことがない。`icon_at` だけなら、サイトのマークに戻した
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon: Option<String>,
    /// アイコンを変えた時刻（UNIX 時間の秒）。1.3.1 までに選んだものにはない
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub icon_at: Option<u64>,
}

impl SharedProfile {
    fn key(&self) -> (SiteId, String) {
        (self.site, self.name.to_lowercase())
    }

    fn has_choice(&self) -> bool {
        self.icon.is_some() || self.icon_at.is_some()
    }
}

/// 相手から届いたもののうち、使えるもの。この版の知らないサイトのものと、同じサイトに同じ名前が 2 つあるものは除く
pub fn read_shared(raw: &[Value]) -> Vec<SharedProfile> {
    let read = raw.iter().filter_map(|value| {
        let mut p = SharedProfile::deserialize(value).ok()?;
        p.name = trimmed_name(&p.name)?;
        if p.icon.as_deref().is_some_and(|i| !is_icon(i)) {
            (p.icon, p.icon_at) = (None, None);
        }
        (p.site != SiteId::Web).then_some(p)
    });
    let all: Vec<_> = read.take(MAX_PROFILES).collect();
    let alone = |p: &&SharedProfile| all.iter().filter(|o| o.key() == p.key()).count() == 1;
    all.iter().filter(alone).cloned().collect()
}

impl Workspace {
    /// 相手に伝えるプロファイル。カラムごとにアイコンが違えば、最後に選んだものを伝える
    pub fn shared_profiles(&self) -> Vec<SharedProfile> {
        let profiles = self.profiles.iter().filter(|p| p.site != SiteId::Web);
        profiles
            .map(|p| {
                let chosen =
                    |c: &&Column| c.profile == p.id && (c.icon.is_some() || c.icon_at.is_some());
                // `max_by_key` は、同じ時刻なら後ろのものを選ぶ
                let last = self.columns.iter().rev().filter(chosen);
                let last = last.max_by_key(|c| c.icon_at.unwrap_or(0));
                SharedProfile {
                    site: p.site,
                    name: p.name.clone(),
                    icon: last.and_then(|c| c.icon.clone()),
                    icon_at: last.and_then(|c| c.icon_at),
                }
            })
            .collect()
    }

    /// 相手のほうがあとから変えたアイコンに合わせる。どちらが先か分からなければ、PC のものにそろえる（スマホだけが変える）。
    /// 同じプロファイルに、わざと別のアイコンを付けたカラムは変えない
    pub fn take_icons(&mut self, theirs: &[SharedProfile]) -> Vec<Change> {
        let mut changes = vec![];
        for mine in self.shared_profiles() {
            let newer = |t: &&SharedProfile| {
                t.key() == mine.key()
                    && t.has_choice()
                    && (!mine.has_choice() || t.icon_at.unwrap_or(0) > mine.icon_at.unwrap_or(0))
            };
            let Some(new) = theirs.iter().find(newer) else {
                continue;
            };
            let profile = self
                .profiles
                .iter()
                .find(|p| p.site == mine.site && p.name == mine.name);
            let Some(id) = profile.map(|p| p.id.clone()) else {
                continue;
            };
            for c in &mut self.columns {
                if c.profile == id && c.icon == mine.icon {
                    c.icon = new.icon.clone();
                    c.icon_at = new.icon_at;
                    changes.push(Change::ColumnUpdated { column: c.clone() });
                }
            }
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{ProfileId, WorkspaceCommand};

    fn sample() -> Value {
        let text = include_str!("../../../../adapters/fixtures/sync/profile-cases.json");
        serde_json::from_str(text).unwrap()
    }

    /// 見本では、アイコンを `a` や `b` と書く
    fn with_icons(value: &Value, icons: &Value) -> Value {
        let mut value = value.clone();
        if let Some(icon) = value["icon"].as_str().and_then(|i| icons.get(i)) {
            value["icon"] = icon.clone();
        }
        value
    }

    #[test]
    fn shared_cases() {
        let sample = sample();
        let icons = &sample["icons"];
        for case in sample["cases"].as_array().unwrap() {
            let name = &case["name"];
            let list = |key: &str| -> Vec<Value> {
                let items = case[key].as_array().unwrap().iter();
                items.map(|v| with_icons(v, icons)).collect()
            };
            let mut ws = Workspace::default();
            for p in case["profiles"].as_array().unwrap() {
                ws.apply(WorkspaceCommand::CreateProfile {
                    site: serde_json::from_value(p["site"].clone()).unwrap(),
                    name: p["name"].as_str().unwrap().into(),
                })
                .unwrap();
            }
            for c in list("columns") {
                let profile = ProfileId(c["profile"].as_str().unwrap().into());
                let site = ws.profiles.iter().find(|p| p.id == profile).unwrap().site;
                ws.apply(match site {
                    SiteId::Web => WorkspaceCommand::AddWebColumn {
                        url: "https://example.com/".into(),
                        profile,
                        set: None,
                    },
                    _ => WorkspaceCommand::AddColumn {
                        site,
                        profile,
                        set: None,
                    },
                })
                .unwrap();
                let last = ws.columns.last_mut().unwrap();
                last.icon = c["icon"].as_str().map(str::to_owned);
                last.icon_at = c["icon_at"].as_u64();
            }
            assert_eq!(
                serde_json::to_value(ws.shared_profiles()).unwrap(),
                Value::Array(list("sent")),
                "{name}"
            );
            let theirs = read_shared(&list("theirs"));
            assert_eq!(
                serde_json::to_value(&theirs).unwrap(),
                Value::Array(list("read")),
                "{name}"
            );
            ws.take_icons(&theirs);
            let after: Vec<_> = ws.columns.iter().map(|c| c.icon.clone()).collect();
            let want = case["after_on_pc"].as_array().unwrap().iter();
            let want: Vec<_> = want
                .map(|i| i.as_str().map(|i| icons[i].as_str().unwrap().to_string()))
                .collect();
            assert_eq!(after, want, "{name}");
            assert_eq!(ws.take_icons(&theirs), vec![], "{name}");
        }
    }
}
