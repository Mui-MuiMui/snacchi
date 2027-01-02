//! 同期する端末とそろえるプロファイル（architecture.md §4.13）。SNS、名前、アイコンと、どれを同期するかを伝え、ログイン情報は伝えない。
//!
//! 決まりは Android 版（`SharedProfiles.kt`）と同じで、`adapters/fixtures/sync/` の `profile-cases.json` と `choice-cases.json` で突き合わせる。

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::apply::trimmed_name;
use super::icon::is_icon;
use super::{Change, SiteId, Workspace, WorkspaceCommand};
use crate::web_address::{self, WebAddress};

/// 1 回の同期で受け取る数の上限
const MAX_PROFILES: usize = 100;
/// この端末にないプロファイルの選択（削除の記録を含む）を残しておく時間。「あとで見る」の削除の記録と同じ
const KEEP_SECS: u64 = 90 * 24 * 60 * 60;

type Key = (SiteId, String);

fn key(site: SiteId, name: &str) -> Key {
    (site, name.to_lowercase())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SharedProfile {
    pub site: SiteId,
    pub name: String,
    /// 追加するときに指定した URL。`SiteId::Web` だけが持つ
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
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
    fn key(&self) -> Key {
        key(self.site, &self.name)
    }

    fn has_choice(&self) -> bool {
        self.icon.is_some() || self.icon_at.is_some()
    }
}

/// 同期のオンとオフ。`at` は変えた時刻（UNIX 時間の秒）で、どちらの端末で変えたものも、あとのほうを使う。0 は変えたことがない
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncSwitch {
    pub on: bool,
    #[ts(type = "number")]
    pub at: u64,
}

/// 何を同期するか。つないだ端末どうしで同じになる
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SyncChoices {
    /// 「あとで見る」
    pub later: SyncSwitch,
    /// プロファイル。オフの間は `items` を使わないが、選んだものは残しておく
    pub profiles: SyncSwitch,
    /// 一度でも選んだプロファイル。ここにないものは同期しない
    pub items: Vec<ProfileChoice>,
}

impl Default for SyncChoices {
    fn default() -> Self {
        let never = |on| SyncSwitch { on, at: 0 };
        Self {
            later: never(true),
            profiles: never(false),
            items: vec![],
        }
    }
}

impl SyncChoices {
    /// はじめて同期する相手とは、つなぐ前の削除を伝え合わない
    pub fn without_deletions(mut self) -> Self {
        for c in &mut self.items {
            if c.state == ChoiceState::Deleted {
                (c.state, c.was) = (ChoiceState::Off, vec![]);
            }
        }
        self
    }
}

/// プロファイルを同期するか。ID は端末ごとに違うので、サイトと名前で決める
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProfileChoice {
    pub site: SiteId,
    pub name: String,
    pub state: ChoiceState,
    #[ts(type = "number")]
    pub at: u64,
    /// 同期している間に名前を変えたときの、前の名前。新しい順
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub was: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ChoiceState {
    On,
    Off,
    /// 同期している間に削除した。同期している相手からも削除する
    Deleted,
}

impl ProfileChoice {
    fn key(&self) -> Key {
        key(self.site, &self.name)
    }
}

impl<'de> Deserialize<'de> for SyncChoices {
    /// `items` のうち、読めないもの（この版の知らないサイトなど）だけを捨てる
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            later: SyncSwitch,
            profiles: SyncSwitch,
            items: Vec<Value>,
        }
        let raw = Raw::deserialize(from)?;
        let items = raw.items.iter();
        let items = items.filter_map(|v| ProfileChoice::deserialize(v).ok());
        Ok(Self {
            later: raw.later,
            profiles: raw.profiles,
            items: items
                .filter(|c| trimmed_name(&c.name).as_ref() == Some(&c.name))
                .collect(),
        })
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
        p.url = match p.url.as_deref().map(web_address::parse) {
            Some(WebAddress::Web { url, .. }) if p.site == SiteId::Web => Some(url),
            _ => None,
        };
        Some(p)
    });
    let all: Vec<_> = read.take(MAX_PROFILES).collect();
    let alone = |p: &&SharedProfile| all.iter().filter(|o| o.key() == p.key()).count() == 1;
    all.iter().filter(alone).cloned().collect()
}

impl Workspace {
    /// 相手に伝えるプロファイル。同期しないものも、相手の設定の画面で選べるように伝える。
    /// カラムごとにアイコンが違えば、最後に選んだものを伝える
    pub fn shared_profiles(&self) -> Vec<SharedProfile> {
        self.profiles
            .iter()
            .map(|p| {
                let mine = || self.columns.iter().filter(|c| c.profile == p.id);
                // `max_by_key` は、同じ時刻なら後ろのものを選ぶ
                let chosen = mine()
                    .rev()
                    .filter(|c| c.icon.is_some() || c.icon_at.is_some());
                let last = chosen.max_by_key(|c| c.icon_at.unwrap_or(0));
                SharedProfile {
                    site: p.site,
                    name: p.name.clone(),
                    url: mine().find_map(|c| c.home.clone()),
                    icon: last.and_then(|c| c.icon.clone()),
                    icon_at: last.and_then(|c| c.icon_at),
                }
            })
            .collect()
    }

    fn choice(&self, key: &Key) -> Option<&ProfileChoice> {
        self.sync.items.iter().find(|c| c.key() == *key)
    }

    fn is_chosen(&self, key: &Key) -> bool {
        self.choice(key).is_some_and(|c| c.state == ChoiceState::On)
    }

    fn choose(&mut self, site: SiteId, name: &str, state: ChoiceState, was: Vec<String>, now: u64) {
        let key = key(site, name);
        // 時計を戻しても、前の変更より後にする
        let at = now.max(self.choice(&key).map_or(0, |c| c.at + 1));
        self.sync.items.retain(|c| c.key() != key);
        self.sync.items.push(ProfileChoice {
            site,
            name: name.to_string(),
            state,
            at,
            was,
        });
    }

    pub(super) fn set_sync_feature(&mut self, feature: SyncFeature, on: bool, now: u64) -> bool {
        let switch = match feature {
            SyncFeature::Later => &mut self.sync.later,
            SyncFeature::Profiles => &mut self.sync.profiles,
        };
        if switch.on == on {
            return false;
        }
        let at = now.max(switch.at + 1);
        *switch = SyncSwitch { on, at };
        true
    }

    pub(super) fn set_profile_sync(
        &mut self,
        site: SiteId,
        name: &str,
        on: bool,
        now: u64,
    ) -> bool {
        if self.is_chosen(&key(site, name)) == on {
            return false;
        }
        let state = if on {
            ChoiceState::On
        } else {
            ChoiceState::Off
        };
        self.choose(site, name, state, vec![], now);
        true
    }

    /// 同期しているプロファイルの名前を変えた。相手でも同じものの名前を変えられるように、前の名前を残す
    pub(super) fn renamed(&mut self, site: SiteId, old: &str, new: &str, now: u64) {
        let old_key = key(site, old);
        if old_key == key(site, new) || !self.is_chosen(&old_key) {
            return;
        }
        let before = self.choice(&old_key).map(|c| c.was.clone());
        let was = [vec![old.to_string()], before.unwrap_or_default()].concat();
        self.choose(site, old, ChoiceState::Off, vec![], now);
        self.choose(site, new, ChoiceState::On, was, now);
    }

    /// 同期しているプロファイルを削除した。プロファイルの同期をオフにしている間の削除は、相手に伝えない
    pub(super) fn deleted(&mut self, site: SiteId, name: &str, now: u64) {
        let key = key(site, name);
        if self.is_chosen(&key) {
            let was = self.choice(&key).map(|c| c.was.clone()).unwrap_or_default();
            let (state, was) = if self.sync.profiles.on {
                (ChoiceState::Deleted, was)
            } else {
                (ChoiceState::Off, vec![])
            };
            self.choose(site, name, state, was, now);
        }
    }

    /// 相手のほうがあとから変えたものに合わせる。どちらが先か分からなければ、PC のものにそろえる（スマホだけが変える）
    pub fn take_shared(
        &mut self,
        choices: &SyncChoices,
        theirs: &[SharedProfile],
        now: u64,
    ) -> Vec<Change> {
        let before = self.sync.clone();
        for (mine, new) in [
            (&mut self.sync.later, choices.later),
            (&mut self.sync.profiles, choices.profiles),
        ] {
            if new.at > mine.at {
                *mine = new;
            }
        }
        let mut changes = vec![];
        if self.sync.profiles.on {
            self.take_choices(&choices.items, &mut changes);
            self.add_shared(theirs, &mut changes);
            self.take_icons(theirs, &mut changes);
        }
        let here: Vec<Key> = self.keys().collect();
        let keep = |c: &ProfileChoice| here.contains(&c.key()) || c.at + KEEP_SECS > now;
        self.sync.items.retain(keep);
        if self.sync != before {
            changes.push(Change::SyncUpdated);
        }
        changes
    }

    fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.profiles.iter().map(|p| key(p.site, &p.name))
    }

    fn position(&self, wanted: &Key) -> Option<usize> {
        self.keys().position(|k| k == *wanted)
    }

    fn take_choices(&mut self, theirs: &[ProfileChoice], changes: &mut Vec<Change>) {
        let newer = |c: &&ProfileChoice| self.choice(&c.key()).is_none_or(|mine| c.at > mine.at);
        let mut newer: Vec<_> = theirs.iter().filter(newer).cloned().collect();
        // この端末で同期していなかったものと、相手より後に選び直したものは、同じ名前でも変えない
        let chosen = self.sync.items.iter();
        let chosen: Vec<(Key, u64)> = chosen
            .filter(|c| c.state == ChoiceState::On)
            .map(|c| (c.key(), c.at))
            .collect();
        let synced = |c: &ProfileChoice, key: &Key| {
            let mine = chosen.iter().find(|(k, _)| k == key);
            mine.is_some_and(|(_, at)| *at <= c.at)
        };

        for c in &newer {
            // プロファイルの同期をオンにする前の削除は使わない
            if c.state != ChoiceState::Deleted || c.at < self.sync.profiles.at {
                continue;
            }
            let was = c.was.iter().map(|old| key(c.site, old));
            let mut names = std::iter::once(c.key()).chain(was);
            let gone = names.find_map(|k| self.position(&k).filter(|_| synced(c, &k)));
            if let Some(i) = gone {
                changes.extend(self.drop_profile(i));
            }
        }

        // 名前を入れ替えたときのために、どれをどう変えるかを決めてから、まとめて変える
        let mut moves: Vec<(usize, &ProfileChoice)> = vec![];
        for c in newer.iter().filter(|c| c.state == ChoiceState::On) {
            let mut was = c.was.iter().map(|old| key(c.site, old));
            let from = was.find_map(|k| self.position(&k).filter(|_| synced(c, &k)));
            if let Some(i) = from.filter(|i| moves.iter().all(|(j, _)| j != i)) {
                moves.push((i, c));
            }
        }
        // 変えないものが使っている名前には変えられない
        while let Some(stuck) = moves.iter().position(|(_, c)| {
            let holder = self.position(&c.key());
            holder.is_some_and(|i| moves.iter().all(|(j, _)| *j != i))
        }) {
            moves.remove(stuck);
        }
        for (i, c) in moves {
            self.profiles[i].name = c.name.clone();
            changes.push(Change::ProfileRenamed {
                id: self.profiles[i].id.clone(),
                name: c.name.clone(),
            });
        }

        let items = &mut self.sync.items;
        items.retain(|mine| newer.iter().all(|c| c.key() != mine.key()));
        items.append(&mut newer);
    }

    /// 同期するもののうち、この端末にないプロファイルとカラムを作る
    fn add_shared(&mut self, theirs: &[SharedProfile], changes: &mut Vec<Change>) {
        for p in theirs {
            if !self.is_chosen(&p.key()) || self.position(&p.key()).is_some() {
                continue;
            }
            let (site, name) = (p.site, p.name.clone());
            if site == SiteId::Web && p.url.is_none() {
                continue;
            }
            let Ok(made) = self.apply(WorkspaceCommand::CreateProfile { site, name }) else {
                continue;
            };
            changes.extend(made);
            let profile = self.profiles.last().expect("作ったばかり").id.clone();
            changes.extend(
                self.add_column(site, profile, p.url.clone(), None)
                    .expect("サイトと URL は確認済み"),
            );
        }
    }

    /// 同じプロファイルに、わざと別のアイコンを付けたカラムは変えない
    fn take_icons(&mut self, theirs: &[SharedProfile], changes: &mut Vec<Change>) {
        for (i, mine) in self.shared_profiles().into_iter().enumerate() {
            let newer = |t: &&SharedProfile| {
                t.key() == mine.key()
                    && t.has_choice()
                    && (!mine.has_choice() || t.icon_at.unwrap_or(0) > mine.icon_at.unwrap_or(0))
            };
            let Some(new) = theirs.iter().find(newer) else {
                continue;
            };
            if !self.is_chosen(&mine.key()) {
                continue;
            }
            for c in &mut self.columns {
                if c.profile == self.profiles[i].id && c.icon == mine.icon {
                    c.icon = new.icon.clone();
                    c.icon_at = new.icon_at;
                    changes.push(Change::ColumnUpdated { column: c.clone() });
                }
            }
        }
    }
}

/// 同期をオンとオフにできるもの
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SyncFeature {
    Later,
    Profiles,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{Profile, ProfileId, ProfileName};

    /// 見本では、アイコンを `a` や `b` と書く
    fn with_icons(value: &Value, icons: &Value) -> Value {
        let mut value = value.clone();
        if let Some(icon) = value["icon"].as_str().and_then(|i| icons.get(i)) {
            value["icon"] = icon.clone();
        }
        value
    }

    fn add(ws: &mut Workspace, site: SiteId, name: &str, url: Option<&str>) {
        let name = name.into();
        ws.apply(WorkspaceCommand::CreateProfile { site, name })
            .unwrap();
        let profile = ws.profiles.last().unwrap().id.clone();
        ws.add_column(site, profile, url.map(Into::into), None)
            .unwrap();
    }

    #[test]
    fn icon_cases() {
        let text = include_str!("../../../../adapters/fixtures/sync/profile-cases.json");
        let sample: Value = serde_json::from_str(text).unwrap();
        let icons = &sample["icons"];
        for case in sample["cases"].as_array().unwrap() {
            let name = &case["name"];
            let list = |key: &str| -> Vec<Value> {
                let items = case[key].as_array().unwrap().iter();
                items.map(|v| with_icons(v, icons)).collect()
            };
            let mut ws = Workspace::default();
            ws.set_sync_feature(SyncFeature::Profiles, true, 1);
            for p in case["profiles"].as_array().unwrap() {
                let site = serde_json::from_value(p["site"].clone()).unwrap();
                let name = p["name"].as_str().unwrap().to_string();
                ws.set_profile_sync(site, &name, true, 1);
                ws.apply(WorkspaceCommand::CreateProfile { site, name })
                    .unwrap();
            }
            for c in list("columns") {
                let profile = ProfileId(c["profile"].as_str().unwrap().into());
                let is_mine = |p: &&Profile| p.id == profile;
                let site = ws.profiles.iter().find(is_mine).unwrap().site;
                let home = (site == SiteId::Web).then(|| "https://example.com/".to_string());
                ws.add_column(site, profile, home, None).unwrap();
                let last = ws.columns.last_mut().unwrap();
                last.icon = c["icon"].as_str().map(str::to_owned);
                last.icon_at = c["icon_at"].as_u64();
            }
            let sent = serde_json::to_value(ws.shared_profiles()).unwrap();
            assert_eq!(sent, Value::Array(list("sent")), "{name}");
            let theirs = read_shared(&list("theirs"));
            let read = serde_json::to_value(&theirs).unwrap();
            assert_eq!(read, Value::Array(list("read")), "{name}");
            let choices = ws.sync.clone();
            ws.take_shared(&choices, &theirs, 1);
            let after: Vec<_> = ws.columns.iter().map(|c| c.icon.clone()).collect();
            let want = case["after_on_pc"].as_array().unwrap().iter();
            let want: Vec<_> = want
                .map(|i| i.as_str().map(|i| icons[i].as_str().unwrap().to_string()))
                .collect();
            assert_eq!(after, want, "{name}");
            assert_eq!(ws.take_shared(&choices, &theirs, 1), vec![], "{name}");
        }
    }

    fn switch(value: &Value) -> SyncSwitch {
        let (on, at) = value.as_str().unwrap().split_once(' ').unwrap();
        SyncSwitch {
            on: on == "on",
            at: at.parse().unwrap(),
        }
    }

    fn site_and_name(text: &str) -> (SiteId, &str) {
        let (site, name) = text.split_once('/').unwrap();
        (serde_json::from_value(site.into()).unwrap(), name)
    }

    /// `profiles` は「サイト/名前」（Web は続けて URL）、`items` は「サイト/名前 状態 時刻 前の名前…」
    fn side(value: &Value) -> Workspace {
        let mut ws = Workspace::default();
        for p in value["profiles"].as_array().unwrap() {
            let mut words = p.as_str().unwrap().split(' ');
            let (site, name) = site_and_name(words.next().unwrap());
            add(&mut ws, site, name, words.next());
        }
        ws.sync.later = switch(&value["later"]);
        ws.sync.profiles = switch(&value["on"]);
        for item in value["items"].as_array().unwrap() {
            let words: Vec<_> = item.as_str().unwrap().split(' ').collect();
            let (site, name) = site_and_name(words[0]);
            ws.sync.items.push(ProfileChoice {
                site,
                name: name.into(),
                state: serde_json::from_value(words[1].into()).unwrap(),
                at: words[2].parse().unwrap(),
                was: words[3..].iter().map(|w| w.to_string()).collect(),
            });
        }
        ws
    }

    /// 比べるところだけ。ID と並びは端末ごとに違ってよい
    fn outcome(ws: &Workspace) -> (Vec<String>, SyncChoices) {
        let shown = |p: &Profile| {
            let columns = ws.columns.iter().filter(|c| c.profile == p.id);
            let homes: Vec<_> = columns.map(|c| c.home.clone()).collect();
            format!("{:?} {} {homes:?}", p.site, p.name)
        };
        let mut profiles: Vec<_> = ws.profiles.iter().map(shown).collect();
        profiles.sort();
        let mut sync = ws.sync.clone();
        sync.items
            .sort_by_key(|c| format!("{:?}{}", c.site, c.name));
        (profiles, sync)
    }

    #[test]
    fn choice_cases() {
        let text = include_str!("../../../../adapters/fixtures/sync/choice-cases.json");
        let sample: Value = serde_json::from_str(text).unwrap();
        let now = sample["now"].as_u64().unwrap();
        for case in sample["cases"].as_array().unwrap() {
            let (mut pc, phone) = (side(&case["pc"]), side(&case["phone"]));
            pc.take_shared(&phone.sync, &phone.shared_profiles(), now);
            let want = side(&case["pc_after"]);
            assert_eq!(outcome(&pc), outcome(&want), "{}", case["name"]);
            // スマホが合わせたあとの、次の同期では何も変わらない
            let phone = side(&case["phone_after"]);
            let again = pc.take_shared(&phone.sync, &phone.shared_profiles(), now);
            assert_eq!(again, vec![], "{}", case["name"]);
        }
    }

    #[test]
    fn what_the_user_does_to_a_shared_profile_is_recorded() {
        let mut ws = Workspace::default();
        add(&mut ws, SiteId::X, "a", None);
        let id = ws.profiles[0].id.clone();
        let rename = |ws: &mut Workspace, name: &str| {
            let (id, name) = (id.clone(), name.into());
            ws.apply(WorkspaceCommand::RenameProfile { id, name })
                .unwrap();
        };
        rename(&mut ws, "b");
        assert_eq!(ws.sync.items, vec![]);

        let on = WorkspaceCommand::SetProfileSync {
            profiles: vec![ProfileName {
                site: SiteId::X,
                name: "b".into(),
            }],
            on: true,
        };
        assert_eq!(ws.apply(on.clone()).unwrap(), [Change::SyncUpdated]);
        assert_eq!(ws.apply(on).unwrap(), []);
        rename(&mut ws, "c");
        rename(&mut ws, "d");
        let states = |ws: &Workspace| -> Vec<_> {
            let all = ws.sync.items.iter();
            all.map(|c| (c.name.clone(), c.state, c.was.clone()))
                .collect()
        };
        let last = states(&ws).pop().unwrap();
        assert_eq!(last.1, ChoiceState::On);
        assert_eq!((&*last.0, last.2), ("d", vec!["c".into(), "b".into()]));

        for (on, state) in [(true, ChoiceState::Deleted), (false, ChoiceState::Off)] {
            let mut ws = ws.clone();
            ws.sync.profiles.on = on;
            let delete = WorkspaceCommand::DeleteProfile { id: id.clone() };
            ws.apply(delete).unwrap();
            let last = states(&ws).pop().unwrap();
            assert_eq!((&*last.0, last.1), ("d", state));
        }
    }

    #[test]
    fn a_choice_for_an_unknown_site_is_dropped_alone() {
        let text = r#"{"later":{"on":true,"at":0},"profiles":{"on":true,"at":1},"items":[
            {"site":"future_a","name":"a","state":"on","at":1},{"site":"x","name":"a","state":"on","at":1}]}"#;
        let read: SyncChoices = serde_json::from_str(text).unwrap();
        assert_eq!(read.items.len(), 1);
    }
}
