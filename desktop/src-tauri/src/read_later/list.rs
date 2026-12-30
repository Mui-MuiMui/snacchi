//! 「あとで見る」の一覧と、削除の記録。追加、削除、ほかの端末の一覧との突き合わせ（architecture.md §4.11）。
//! Android 版の `ReadLater.kt` と同じ決まりで、`adapters/fixtures/sync/merge-cases.json` で突き合わせる。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// 伝わらないまま残った削除の記録を持つ期間（90 日）
const KEEP_DELETED_SECS: u64 = 90 * 24 * 60 * 60;

/// 端末どうしで渡す削除の記録
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gone {
    pub url: String,
    /// 削除した時刻（UNIX 時間の秒）
    pub at: u64,
}

/// 手元に置く削除の記録。すべての端末に伝わったら消す
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Deleted {
    #[serde(flatten)]
    gone: Gone,
    /// まだ伝えていない端末の ID
    waiting: BTreeSet<String>,
}

/// 端末どうしで渡す一覧
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    pub posts: Vec<Value>,
    pub deleted: Vec<Gone>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct List {
    /// 新しい順。新しい版が書いたものを消さないように、ファイルの中身のまま持つ
    pub posts: Vec<Value>,
    #[serde(default)]
    deleted: Vec<Deleted>,
}

pub fn url_of(post: &Value) -> Option<&str> {
    post["url"].as_str()
}

/// 後から変えた値 1 つ分。形のおかしいものは `None`
pub(super) fn edit_at(edit: &Value) -> Option<u64> {
    edit.get("v")?;
    edit["at"].as_u64()
}

/// 同じ URL の 2 件を 1 件にする（architecture.md §4.12）。本文などは `saved_at` が新しいほう、
/// `edits` はキーごとに新しいほう。同じ時刻なら `mine` に揃える
fn combine(mine: Option<&Value>, theirs: &Value) -> Value {
    let theirs_wins = mine.is_none_or(|m| saved_at(theirs) > saved_at(m));
    let (mut post, other) = match mine {
        Some(m) if !theirs_wins => (m.clone(), Some(theirs)),
        _ => (theirs.clone(), mine),
    };
    if post["name"].is_null() {
        if let Some(name) = other.and_then(|o| o["name"].as_str()) {
            post["name"] = json!(name);
        }
    }
    let mut edits = mine
        .and_then(|m| m["edits"].as_object())
        .cloned()
        .unwrap_or_default();
    for (key, theirs) in theirs["edits"].as_object().into_iter().flatten() {
        let Some(at) = edit_at(theirs) else { continue };
        if edits.get(key).and_then(edit_at).is_none_or(|old| at > old) {
            edits.insert(key.clone(), theirs.clone());
        }
    }
    if let Some(fields) = post.as_object_mut() {
        if edits.is_empty() {
            fields.remove("edits");
        } else {
            fields.insert("edits".into(), Value::Object(edits));
        }
    }
    // 画像は、この端末にあるものだけを指す
    let thumb = mine.map_or(Value::Null, |m| m["thumb"].clone());
    if !thumb.is_null() || post.get("thumb").is_some() {
        post["thumb"] = thumb;
    }
    post
}

pub(super) fn saved_at(post: &Value) -> Option<u64> {
    post["saved_at"].as_u64()
}

impl List {
    pub fn find(&self, url: &str) -> Option<&Value> {
        self.posts.iter().find(|p| url_of(p) == Some(url))
    }

    pub(super) fn take_out(&mut self, url: &str) {
        self.posts.retain(|p| url_of(p) != Some(url));
    }

    /// 先頭に足す。同じ URL があれば、先頭に移し、付けたタグを残す。画像は、新しく取れるまで前のものを使う
    pub fn add(&mut self, mut post: Value) {
        let Some(url) = url_of(&post).map(str::to_string) else {
            return;
        };
        if let Some(old) = self.find(&url) {
            post["thumb"] = old["thumb"].clone();
            if let Some(edits) = old.get("edits") {
                post["edits"] = edits.clone();
            }
            if post["name"].is_null() {
                post["name"] = old["name"].clone();
            }
        }
        // 削除と同じ秒に入れ直しても、こちらが新しいと分かるように
        if let Some(at) = self.revive(&url) {
            post["saved_at"] = json!(saved_at(&post).unwrap_or(0).max(at + 1));
        }
        self.take_out(&url);
        self.posts.insert(0, post);
    }

    /// 削除の記録を取り消し、削除した時刻を返す
    pub(super) fn revive(&mut self, url: &str) -> Option<u64> {
        let at = self
            .deleted
            .iter()
            .find(|d| d.gone.url == url)
            .map(|d| d.gone.at);
        self.deleted.retain(|d| d.gone.url != url);
        at
    }

    /// `waiting` は、削除を伝える端末。なければ記録しない
    pub fn remove(&mut self, url: &str, now: u64, waiting: BTreeSet<String>) {
        let Some(post) = self.find(url) else { return };
        // 時計が少し進んだ端末で入れた投稿でも、削除が新しくなるように
        let at = now.max(saved_at(post).unwrap_or(0));
        self.take_out(url);
        let url = url.to_string();
        self.record(Gone { url, at }, waiting);
        self.forget_old(now);
    }

    fn record(&mut self, gone: Gone, waiting: BTreeSet<String>) {
        self.deleted.retain(|d| d.gone.url != gone.url);
        if !waiting.is_empty() {
            self.deleted.push(Deleted { gone, waiting });
        }
    }

    pub fn forget_old(&mut self, now: u64) {
        self.deleted
            .retain(|d| d.gone.at.saturating_add(KEEP_DELETED_SECS) > now);
    }

    /// 端末 `to` に渡す一覧
    pub fn shared(&self, to: &str) -> Shared {
        let known = |p: &&Value| url_of(p).is_some() && saved_at(p).is_some();
        Shared {
            posts: self.posts.iter().filter(known).cloned().collect(),
            deleted: self
                .deleted
                .iter()
                .filter(|d| d.waiting.contains(to))
                .map(|d| d.gone.clone())
                .collect(),
        }
    }

    /// 端末 `from` の一覧と合わせる。追加と削除の新しいほうを使い、同じ投稿は [`combine`] で 1 件にする。`others` は、`from` のほかにつないでいる端末
    pub fn merge(&mut self, from: &str, others: &BTreeSet<String>, theirs: &Shared) {
        for gone in &theirs.deleted {
            let kept = self.find(&gone.url).and_then(saved_at);
            if kept.is_some_and(|t| t > gone.at) {
                continue;
            }
            self.take_out(&gone.url);
            let old = self.deleted.iter().find(|d| d.gone.url == gone.url);
            let (at, waiting) = match old {
                Some(d) if d.gone.at >= gone.at => (d.gone.at, d.waiting.clone()),
                _ => (gone.at, others.clone()),
            };
            let waiting = waiting.into_iter().filter(|id| id != from).collect();
            let url = gone.url.clone();
            self.record(Gone { url, at }, waiting);
        }
        for post in &theirs.posts {
            let (Some(url), Some(at)) = (url_of(post), saved_at(post)) else {
                continue;
            };
            // `from` に伝えていない削除だけが効く。初めて同期する端末の投稿は、前の削除では消さない
            let removed = self
                .deleted
                .iter()
                .any(|d| d.gone.url == url && d.gone.at >= at && d.waiting.contains(from));
            if removed {
                continue;
            }
            self.deleted.retain(|d| d.gone.url != url);
            match self.posts.iter().position(|p| url_of(p) == Some(url)) {
                Some(i) => self.posts[i] = combine(Some(&self.posts[i]), post),
                None => self.posts.push(combine(None, post)),
            }
        }
        self.posts
            .sort_by_key(|p| std::cmp::Reverse(saved_at(p).unwrap_or(0)));
    }

    /// `to` が `sent` を受け取った
    pub fn delivered(&mut self, to: &str, sent: &[Gone]) {
        for d in &mut self.deleted {
            if sent.contains(&d.gone) {
                d.waiting.remove(to);
            }
        }
        self.deleted.retain(|d| !d.waiting.is_empty());
    }

    /// 端末 `id` をもう待たない
    pub fn forget_device(&mut self, id: &str) {
        for d in &mut self.deleted {
            d.waiting.remove(id);
        }
        self.deleted.retain(|d| !d.waiting.is_empty());
    }

    pub fn forget_deleted(&mut self) {
        self.deleted.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tags::TagEdit;
    use super::*;

    const CASES: &str = include_str!("../../../../adapters/fixtures/sync/merge-cases.json");
    const URL: &str = "https://x.com/a/status/1";

    fn ids(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn shared(v: &Value) -> Shared {
        Shared::deserialize(v).unwrap()
    }

    fn with(posts: &[(&str, u64)]) -> List {
        List {
            posts: posts
                .iter()
                .map(|(url, at)| json!({ "url": url, "saved_at": at }))
                .collect(),
            deleted: vec![],
        }
    }

    fn gone_urls(list: &List) -> Vec<&str> {
        list.deleted.iter().map(|d| d.gone.url.as_str()).collect()
    }

    #[test]
    fn the_newer_of_add_and_delete_wins() {
        let cases: Vec<Value> = serde_json::from_str(CASES).unwrap();
        for c in cases {
            let mine = shared(&c["mine"]);
            let waiting = ids(&["d1"]);
            let deleted = mine.deleted.into_iter().map(|gone| Deleted {
                gone,
                waiting: waiting.clone(),
            });
            let mut list = List {
                deleted: deleted.collect(),
                posts: mine.posts,
            };
            list.merge("d1", &ids(&[]), &shared(&c["theirs"]));
            let line = |p: &Value| {
                let text = p["text"].as_str().map(|t| format!(" {t}"));
                format!(
                    "{} {}{}",
                    url_of(p).unwrap(),
                    saved_at(p).unwrap(),
                    text.unwrap_or_default()
                )
            };
            let after: Vec<String> = list.posts.iter().map(line).collect();
            assert_eq!(json!(after), c["after"], "{}", c["name"]);
            assert_eq!(json!(gone_urls(&list)), c["deleted_left"], "{}", c["name"]);
        }
    }

    #[test]
    fn a_deletion_is_forgotten_once_every_device_has_it() {
        let mut list = with(&[(URL, 100)]);
        list.remove(URL, 200, ids(&["d1", "d2"]));
        let sent = list.shared("d1").deleted;
        list.delivered("d1", &sent);
        assert!(list.shared("d1").deleted.is_empty());
        let sent = list.shared("d2").deleted;
        assert_eq!(sent.len(), 1);
        list.delivered("d2", &sent);
        assert!(gone_urls(&list).is_empty());
    }

    #[test]
    fn a_deletion_from_one_device_reaches_the_others() {
        let mut list = with(&[(URL, 100)]);
        let theirs = Shared {
            posts: vec![],
            deleted: vec![Gone {
                url: URL.into(),
                at: 200,
            }],
        };
        list.merge("d1", &ids(&["d2"]), &theirs);
        assert!(list.posts.is_empty());
        assert!(list.shared("d1").deleted.is_empty());
        assert_eq!(list.shared("d2").deleted, theirs.deleted);
    }

    #[test]
    fn nothing_is_recorded_without_a_device_and_old_records_go_away() {
        let mut list = with(&[(URL, 100), ("https://x.com/a/status/2", 90)]);
        list.remove(URL, 200, ids(&[]));
        assert!(gone_urls(&list).is_empty());
        list.remove("https://x.com/a/status/2", 200, ids(&["d1"]));
        list.forget_old(200 + KEEP_DELETED_SECS - 1);
        assert_eq!(gone_urls(&list).len(), 1);
        list.forget_old(200 + KEEP_DELETED_SECS);
        assert!(gone_urls(&list).is_empty());
    }

    #[test]
    fn an_older_deletion_does_not_empty_a_newly_connected_device() {
        let mut list = with(&[(URL, 100)]);
        list.remove(URL, 200, ids(&["d1"]));
        list.merge("d2", &ids(&["d1"]), &with(&[(URL, 100)]).shared("d2"));
        assert!(list.find(URL).is_some());
    }

    #[test]
    fn the_last_operation_wins_even_within_the_same_second() {
        let mut list = with(&[(URL, 500)]);
        list.remove(URL, 200, ids(&["d1"])); // 進んだ時計で入れた投稿
        assert_eq!(list.shared("d1").deleted[0].at, 500);
        list.add(json!({ "url": URL, "saved_at": 200 }));
        assert_eq!(list.find(URL).and_then(saved_at), Some(501));
        assert!(gone_urls(&list).is_empty());
    }

    const EDITS: &str = include_str!("../../../../adapters/fixtures/sync/edits-cases.json");

    fn without_nulls(v: &Value) -> Value {
        match v {
            Value::Object(o) => o
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), without_nulls(v)))
                .collect(),
            Value::Array(a) => a.iter().map(without_nulls).collect(),
            v => v.clone(),
        }
    }

    #[test]
    fn names_and_tags_are_merged_per_key() {
        let cases: Vec<Value> = serde_json::from_str(EDITS).unwrap();
        for c in cases {
            let mine = shared(&c["mine"]);
            let mut list = List {
                posts: mine.posts,
                deleted: vec![],
            };
            list.merge("d1", &ids(&[]), &shared(&c["theirs"]));
            assert_eq!(
                without_nulls(&json!(list.posts)),
                without_nulls(&c["after"]),
                "{}",
                c["name"]
            );
        }
    }

    /// 1.2.0 の合わせ方。中身は見ずに、`saved_at` の新しい 1 件をそのまま使う
    fn old_merge(mine: &[Value], theirs: &[Value]) -> Vec<Value> {
        let mut out = mine.to_vec();
        for post in theirs {
            match out.iter().position(|p| url_of(p) == url_of(post)) {
                Some(i) if saved_at(post) > saved_at(&out[i]) => out[i] = post.clone(),
                Some(_) => {}
                None => out.push(post.clone()),
            }
        }
        out
    }

    /// 片方が 1.2.0 のまま何度か同期し、あとで両方が 1.3.0 になる。合わせ方は PC もスマホも同じなので、どちらが古くても同じになる
    #[test]
    fn nothing_is_lost_by_going_through_1_2_0_once_both_are_updated() {
        let url2 = "https://x.com/a/status/2";
        let tag = |list: &mut List, now, name: &str| {
            let edit = TagEdit::Create {
                name: name.into(),
                post: Some(URL.into()),
            };
            list.edit_tags(&edit, now, ids(&[])).unwrap();
        };
        let sync = |new: &mut List, old: &mut Vec<Value>| {
            let theirs = Shared {
                posts: old.clone(),
                deleted: vec![],
            };
            new.merge("d1", &ids(&[]), &theirs);
            *old = old_merge(old, &new.shared("d1").posts);
        };
        let mut new = with(&[(URL, 100)]);
        new.posts[0]["name"] = json!("見本");
        tag(&mut new, 150, "一");
        let mut old = vec![];
        sync(&mut new, &mut old);
        tag(&mut new, 160, "二");
        // 1.2.0 で入れ直すと、その端末では名前とタグがなくなる
        *old.iter_mut().find(|p| url_of(p) == Some(URL)).unwrap() =
            json!({ "site": "x", "url": URL, "saved_at": 200, "text": "後" });
        old.push(json!({ "site": "x", "url": url2, "saved_at": 210 }));
        sync(&mut new, &mut old);
        sync(&mut new, &mut old);

        let mut updated = List {
            posts: old,
            deleted: vec![],
        };
        updated.merge("pc", &ids(&[]), &new.shared("pc"));
        new.merge("d1", &ids(&[]), &updated.shared("d1"));
        for list in [&new, &updated] {
            let view = list.view();
            let post = view.posts.iter().find(|p| p.url == URL).unwrap();
            assert_eq!(post.name.as_deref(), Some("見本"));
            assert_eq!(post.text.as_deref(), Some("後"));
            assert_eq!(view.tags.len(), 2);
            assert_eq!(post.tags.len(), 2);
            assert_eq!(view.posts.len(), 2);
        }
    }
}
