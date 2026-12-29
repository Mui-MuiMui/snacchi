//! タグと、枠の UI に渡す形（architecture.md §4.12）。タグと並べ方も、投稿と同じ `posts` の 1 件として持つ。
//! Android 版と同じ決まりで、番号の作り方などを揃える。

use std::cmp::Reverse;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use super::list::{edit_at, saved_at, url_of, List};
use super::Saved;
use crate::adapter_bridge::one_line;
use crate::workspace::SiteId;

const TAG: &str = "tag";
const ORDER_SITE: &str = "tag_order";
const ORDER_URL: &str = "tag-order";
const MAX_TAG_NAME: usize = 30;

/// `design/tokens.json` の `tag` の名前
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum TagColor {
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LaterTag {
    pub id: String,
    pub name: String,
    /// 色なしと、この版の知らない色は `None`
    pub color: Option<TagColor>,
}

/// 一覧の 1 件
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LaterPost {
    pub site: SiteId,
    pub url: String,
    /// アカウント名（ID）。分からないときと、くるっぷでは `None`
    pub account: Option<String>,
    /// 投稿者の表示名。分からないときと、前の版で入れたものは `None`
    pub name: Option<String>,
    /// 本文の書き出し。ない投稿と、前の版で入れたものは `None`
    pub text: Option<String>,
    /// 小さな画像のファイル名（`read-later-thumbs/` の中）
    pub thumb: Option<String>,
    /// 入れた時刻（UNIX 時間の秒）
    #[ts(type = "number")]
    pub saved_at: u64,
    /// 付いているタグの番号。定義のあるものだけ
    pub tags: Vec<String>,
}

/// 枠の UI に渡す「あとで見る」
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LaterList {
    /// 新しい順
    pub posts: Vec<LaterPost>,
    /// 並べ方の順
    pub tags: Vec<LaterTag>,
    /// 手動で並べているか。そうでなければ、最近使った順
    pub manual: bool,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum TagEdit {
    Attach {
        url: String,
        id: String,
    },
    Detach {
        url: String,
        id: String,
    },
    /// 同じ名前のタグがあれば、作らずにそれを使う。`post` があれば付ける
    Create {
        name: String,
        post: Option<String>,
    },
    Rename {
        id: String,
        name: String,
    },
    SetColor {
        id: String,
        color: Option<TagColor>,
    },
    Remove {
        id: String,
    },
    /// `shown` は、いま画面に出ている順。初めて手動にするときの並びになる
    SetSort {
        manual: bool,
        shown: Vec<String>,
    },
    Reorder {
        order: Vec<String>,
    },
}

#[derive(Debug)]
pub enum TagError {
    Duplicate,
    Io(std::io::Error),
}

impl From<std::io::Error> for TagError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// 値を変える。時刻は、今と「前の時刻 + 1」の大きいほう
fn stamp(item: &mut Value, key: &str, v: Value, now: u64) -> u64 {
    if !item["edits"].is_object() {
        item["edits"] = json!({});
    }
    let at = item["edits"][key]["at"]
        .as_u64()
        .map_or(now, |old| now.max(old + 1));
    item["edits"][key] = json!({ "v": v, "at": at });
    at
}

/// タグと並べ方の `saved_at` は、いちばん新しい変更の時刻
fn stamp_item(item: &mut Value, key: &str, v: Value, now: u64) {
    let at = stamp(item, key, v, now);
    item["saved_at"] = json!(saved_at(item).unwrap_or(0).max(at));
}

fn value<'a>(item: &'a Value, key: &str) -> Option<&'a Value> {
    let edit = item["edits"].get(key)?;
    edit_at(edit).map(|_| &edit["v"])
}

fn tag_name(item: &Value) -> Option<&str> {
    (item["site"] == TAG).then(|| value(item, "name")?.as_str())?
}

fn tag_id(source: &str) -> String {
    let hash = Sha256::digest(source.as_bytes());
    let hex: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
    format!("tag:{hex}")
}

fn attached(post: &Value, id: &str) -> bool {
    value(post, id) == Some(&Value::Bool(true))
}

impl List {
    fn item_mut(&mut self, url: &str) -> Option<&mut Value> {
        self.posts.iter_mut().find(|p| url_of(p) == Some(url))
    }

    fn tag_mut(&mut self, id: &str) -> Option<&mut Value> {
        self.item_mut(id).filter(|p| tag_name(p).is_some())
    }

    /// この名前のタグの番号
    fn tag_named(&self, name: &str) -> Option<String> {
        self.posts
            .iter()
            .find(|p| tag_name(p) == Some(name))
            .and_then(url_of)
            .map(str::to_string)
    }

    /// 同じ名前のタグがなければ作る。どちらでも番号を返す
    fn create_tag(&mut self, name: &str, now: u64) -> Option<String> {
        let name = one_line(name, MAX_TAG_NAME)?;
        if let Some(id) = self.tag_named(&name) {
            return Some(id);
        }
        // 名前を変えたタグが番号を使っていれば、次の番号にする
        let mut id = tag_id(&name);
        let mut n = 2;
        while self.find(&id).is_some() {
            id = tag_id(&format!("{name}\n{n}"));
            n += 1;
        }
        let deleted = self.revive(&id);
        let at = deleted.map_or(now, |d| now.max(d + 1));
        let mut tag = json!({ "site": TAG, "url": id, "saved_at": at, "edits": {} });
        stamp_item(&mut tag, "name", json!(name), at);
        stamp_item(&mut tag, "used", json!(true), at);
        // 削除が届いていない端末の色が、作り直したタグに戻らないように
        if deleted.is_some() {
            stamp_item(&mut tag, "color", Value::Null, at);
        }
        self.posts.push(tag);
        Some(id)
    }

    fn attach(&mut self, url: &str, id: &str, now: u64) {
        if self.tag_mut(id).is_none() {
            return;
        }
        let Some(post) = self.item_mut(url).filter(|p| !attached(p, id)) else {
            return;
        };
        stamp(post, id, json!(true), now);
        if let Some(tag) = self.tag_mut(id) {
            stamp_item(tag, "used", json!(true), now);
        }
    }

    fn detach(&mut self, url: &str, id: &str, now: u64) {
        if let Some(post) = self.item_mut(url).filter(|p| attached(p, id)) {
            stamp(post, id, json!(false), now);
        }
    }

    /// 並べ方の 1 件。なければ作る
    fn order_mut(&mut self) -> &mut Value {
        let at = self
            .posts
            .iter()
            .position(|p| url_of(p) == Some(ORDER_URL))
            .unwrap_or_else(|| {
                self.posts
                    .push(json!({ "site": ORDER_SITE, "url": ORDER_URL, "saved_at": 0 }));
                self.posts.len() - 1
            });
        &mut self.posts[at]
    }

    fn manual_order(&self) -> Vec<&str> {
        self.find(ORDER_URL)
            .and_then(|o| value(o, "order")?.as_array())
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }

    /// 並べ替える。ここにない番号（定義がまだ届いていないタグ）は、後ろに残す
    fn reorder(&mut self, ids: &[String], now: u64) {
        let mut next: Vec<String> = ids.to_vec();
        next.extend(
            self.manual_order()
                .into_iter()
                .filter(|id| !ids.iter().any(|i| i == id))
                .map(str::to_string),
        );
        if next != self.manual_order() {
            stamp_item(self.order_mut(), "order", json!(next), now);
        }
    }

    pub fn edit_tags(
        &mut self,
        edit: &TagEdit,
        now: u64,
        waiting: BTreeSet<String>,
    ) -> Result<(), TagError> {
        match edit {
            TagEdit::Attach { url, id } => self.attach(url, id, now),
            TagEdit::Detach { url, id } => self.detach(url, id, now),
            TagEdit::Create { name, post } => {
                if let (Some(id), Some(url)) = (self.create_tag(name, now), post) {
                    self.attach(url, &id, now);
                }
            }
            TagEdit::Rename { id, name } => {
                let Some(name) = one_line(name, MAX_TAG_NAME) else {
                    return Ok(());
                };
                if self.tag_named(&name).is_some_and(|other| other != *id) {
                    return Err(TagError::Duplicate);
                }
                if let Some(tag) = self.tag_mut(id).filter(|t| tag_name(t) != Some(&name)) {
                    stamp_item(tag, "name", json!(name), now);
                }
            }
            TagEdit::SetColor { id, color } => {
                let color = json!(color);
                let changed = |t: &&mut Value| value(t, "color").unwrap_or(&Value::Null) != &color;
                if let Some(tag) = self.tag_mut(id).filter(changed) {
                    stamp_item(tag, "color", color.clone(), now);
                }
            }
            TagEdit::Remove { id } => {
                if self.tag_mut(id).is_none() {
                    return Ok(());
                }
                for post in self.posts.iter_mut().filter(|p| attached(p, id)) {
                    stamp(post, id, json!(false), now);
                }
                self.remove(id, now, waiting);
            }
            TagEdit::SetSort { manual, shown } => {
                if *manual == self.manual() {
                    return Ok(());
                }
                if *manual && self.manual_order().is_empty() {
                    self.reorder(shown, now);
                }
                stamp_item(self.order_mut(), "manual", json!(manual), now);
            }
            TagEdit::Reorder { order } => self.reorder(order, now),
        }
        Ok(())
    }

    fn manual(&self) -> bool {
        self.find(ORDER_URL)
            .and_then(|o| value(o, "manual")?.as_bool())
            .unwrap_or(false)
    }

    /// 並べ方の順のタグ
    fn tags(&self) -> Vec<LaterTag> {
        let manual = self.manual();
        let order = if manual {
            self.manual_order()
        } else {
            Vec::new()
        };
        let mut tags: Vec<(usize, Reverse<u64>, LaterTag)> = self
            .posts
            .iter()
            .filter_map(|item| {
                let id = url_of(item)?;
                let tag = LaterTag {
                    id: id.to_string(),
                    name: tag_name(item)?.to_string(),
                    color: value(item, "color").and_then(|c| TagColor::deserialize(c).ok()),
                };
                let place = order.iter().position(|o| *o == id).unwrap_or(order.len());
                let used = item["edits"]["used"]["at"].as_u64().unwrap_or(0);
                Some((place, Reverse(used), tag))
            })
            .collect();
        tags.sort_by(|a, b| (a.0, a.1, &a.2.id).cmp(&(b.0, b.1, &b.2.id)));
        tags.into_iter().map(|(.., tag)| tag).collect()
    }

    /// この版で読めるものだけ
    pub fn view(&self) -> LaterList {
        let tags = self.tags();
        let posts = self
            .posts
            .iter()
            .filter_map(|item| {
                let post = Saved::deserialize(item).ok()?;
                let on = tags.iter().filter(|t| attached(item, &t.id));
                Some(LaterPost {
                    site: post.site,
                    url: post.url,
                    account: post.account,
                    name: post.name,
                    text: post.text,
                    thumb: post.thumb,
                    saved_at: post.saved_at,
                    tags: on.map(|t| t.id.clone()).collect(),
                })
            })
            .collect();
        LaterList {
            posts,
            tags,
            manual: self.manual(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://x.com/a/status/1";
    const EVENT: &str = "tag:8092ea181101f149";
    const TOKENS: &str = include_str!("../../../../design/tokens.json");

    fn list() -> List {
        let mut list = List::default();
        list.add(json!({ "site": "x", "url": URL, "account": "a", "saved_at": 100 }));
        list
    }

    fn edit(list: &mut List, now: u64, edit: TagEdit) {
        list.edit_tags(&edit, now, BTreeSet::from(["d1".to_string()]))
            .unwrap();
    }

    fn create(list: &mut List, now: u64, name: &str, post: Option<&str>) {
        let edit_ = TagEdit::Create {
            name: name.into(),
            post: post.map(str::to_string),
        };
        edit(list, now, edit_);
    }

    fn rename(list: &mut List, now: u64, id: &str, name: &str) -> Result<(), TagError> {
        let edit = TagEdit::Rename {
            id: id.into(),
            name: name.into(),
        };
        list.edit_tags(&edit, now, BTreeSet::new())
    }

    fn names(list: &List) -> Vec<String> {
        list.view().tags.into_iter().map(|t| t.name).collect()
    }

    #[test]
    fn the_id_comes_from_the_name_so_two_devices_make_one_tag() {
        let mut l = list();
        create(&mut l, 200, " イベント\n", Some(URL));
        let view = l.view();
        assert_eq!(view.tags[0].id, EVENT);
        assert_eq!(view.tags[0].name, "イベント");
        assert_eq!(view.posts[0].tags, [EVENT]);
        assert_eq!(l.find(URL).and_then(saved_at), Some(100));
        create(&mut l, 300, "イベント", Some(URL));
        assert_eq!(l.view().tags.len(), 1);
        create(&mut l, 300, &"あ".repeat(40), None);
        assert!(names(&l).iter().any(|n| n.chars().count() == 30));
        create(&mut l, 300, " \n ", None);
        assert_eq!(l.view().tags.len(), 2);
    }

    #[test]
    fn a_renamed_tag_keeps_its_id_and_the_next_one_gets_a_suffix() {
        let mut l = list();
        create(&mut l, 200, "イベント", None);
        rename(&mut l, 201, EVENT, "催し").unwrap();
        create(&mut l, 202, "イベント", None);
        assert!(l
            .view()
            .tags
            .iter()
            .any(|t| t.id == tag_id("イベント\n2") && t.name == "イベント"));
        let second = tag_id("イベント\n2");
        assert!(matches!(
            rename(&mut l, 203, &second, "催し"),
            Err(TagError::Duplicate)
        ));
        rename(&mut l, 203, &second, "別").unwrap();
        create(&mut l, 204, "イベント", None);
        assert!(l.find(&tag_id("イベント\n3")).is_some());
        assert!(l.find(&second).is_some());
    }

    #[test]
    fn a_change_is_always_newer_than_the_one_before() {
        let mut l = list();
        create(&mut l, 500, "イベント", Some(URL));
        let (url, id) = (URL.to_string(), EVENT.to_string());
        edit(&mut l, 200, TagEdit::Detach { url, id });
        assert_eq!(l.find(URL).unwrap()["edits"][EVENT]["at"], 501);
        assert!(l.view().posts[0].tags.is_empty());
    }

    #[test]
    fn a_deleted_tag_leaves_the_posts_and_comes_back_newer_than_the_deletion() {
        let mut l = list();
        create(&mut l, 500, "イベント", Some(URL));
        let id = EVENT.to_string();
        edit(&mut l, 500, TagEdit::Remove { id });
        assert!(l.view().tags.is_empty() && l.view().posts[0].tags.is_empty());
        assert_eq!(l.find(URL).unwrap()["edits"][EVENT]["v"], false);
        let gone = l.shared("d1").deleted;
        assert_eq!((gone[0].url.as_str(), gone[0].at), (EVENT, 501));
        create(&mut l, 500, "イベント", None);
        assert!(l.shared("d1").deleted.is_empty());
        assert_eq!(l.find(EVENT).and_then(saved_at), Some(502));
        assert!(l.view().posts[0].tags.is_empty());
    }

    #[test]
    fn adding_the_same_post_again_keeps_its_tags_and_name() {
        let mut l = list();
        l.posts[0]["name"] = json!("見本");
        create(&mut l, 200, "イベント", Some(URL));
        l.add(json!({ "site": "x", "url": URL, "name": null, "saved_at": 300 }));
        let post = l.view().posts.remove(0);
        assert_eq!(post.name.as_deref(), Some("見本"));
        assert_eq!(post.tags, [EVENT]);
    }

    #[test]
    fn tags_are_in_order_of_use_or_in_the_order_set_by_hand() {
        let mut l = list();
        create(&mut l, 100, "一", None);
        create(&mut l, 200, "二", None);
        create(&mut l, 300, "三", None);
        assert_eq!(names(&l), ["三", "二", "一"]);
        let (url, id) = (URL.to_string(), tag_id("一"));
        edit(&mut l, 400, TagEdit::Attach { url, id });
        assert_eq!(names(&l), ["一", "三", "二"]);
        let shown = l.view().tags.into_iter().map(|t| t.id).collect();
        let manual = true;
        edit(&mut l, 500, TagEdit::SetSort { manual, shown });
        create(&mut l, 600, "四", None);
        assert_eq!(names(&l), ["一", "三", "二", "四"]);
        let order = vec![tag_id("二"), tag_id("一")];
        edit(&mut l, 700, TagEdit::Reorder { order });
        assert_eq!(names(&l), ["二", "一", "三", "四"]);
        let (manual, shown) = (false, vec![]);
        edit(&mut l, 800, TagEdit::SetSort { manual, shown });
        assert_eq!(names(&l), ["四", "一", "三", "二"]);
    }

    #[test]
    fn a_colour_this_version_does_not_know_shows_as_none_and_is_kept() {
        let mut l = list();
        create(&mut l, 100, "イベント", None);
        l.posts.last_mut().unwrap()["edits"]["color"] = json!({ "v": "gold", "at": 100 });
        assert_eq!(l.view().tags[0].color, None);
        assert_eq!(l.find(EVENT).unwrap()["edits"]["color"]["v"], "gold");
        let tokens: Value = serde_json::from_str(TOKENS).unwrap();
        let tokens = tokens["tag"].as_object().unwrap();
        assert_eq!(tokens.len(), 8);
        for name in tokens.keys() {
            assert!(TagColor::deserialize(json!(name)).is_ok(), "{name}");
        }
    }
}
