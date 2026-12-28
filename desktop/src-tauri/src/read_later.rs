//! 「あとで見る」に入れた投稿（architecture.md §4.8）。`workspace.json` の隣の `read-later.json` に置く。
//! 設定の書き出しには入れない。Android 版の `ReadLater.kt` と同じ形で、`adapters/fixtures/read-later.json` で突き合わせる。

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;

use crate::adapter_bridge::PostRef;
use crate::lang::tr;
use crate::state::set_aside;
use crate::workspace::{self, SiteId};

/// 一覧の 1 件。本文と画像は持たない
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LaterPost {
    pub site: SiteId,
    pub url: String,
    /// アカウント名（ID）。分からないときと、URL だけを扱うくるっぷでは `None`
    pub account: Option<String>,
    /// 入れた時刻（UNIX 時間の秒）
    #[ts(type = "number")]
    pub saved_at: u64,
}

impl LaterPost {
    /// 投稿の URL が分からなければ `None`
    pub fn of(post: &PostRef) -> Option<Self> {
        // Chiact で投稿者が分からないときは、サイトの名前が入っている
        let known = post.site != SiteId::Crepu
            && !post.account.is_empty()
            && post.account != post.site.as_str();
        Some(Self {
            site: post.site,
            url: post.url.as_ref()?.to_string(),
            account: known.then(|| post.account.clone()),
            saved_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
        })
    }
}

pub struct ReadLater {
    path: PathBuf,
    /// 新しい順。新しい版が書いたものを消さないように、ファイルの中身のまま持つ
    items: Mutex<Vec<Value>>,
    /// 読めなかったことの知らせ。UI が聞き始めてから出す
    notice: Mutex<Option<String>>,
}

impl ReadLater {
    pub fn load(config_root: &Path) -> Self {
        let path = workspace::workspace_path(config_root).with_file_name("read-later.json");
        let (items, notice) = match read(&path) {
            Ok(items) => (items, None),
            Err(e) => {
                let to = set_aside(&path).unwrap_or_else(|| path.clone());
                let message = tr!(
                    "「あとで見る」を読み込めませんでした（{e}）：{}",
                    "Couldn’t read your saved posts ({e}): {}",
                    to.display()
                );
                (vec![], Some(message))
            }
        };
        Self {
            path,
            items: Mutex::new(items),
            notice: Mutex::new(notice),
        }
    }

    pub fn take_notice(&self) -> Option<String> {
        lock(&self.notice).take()
    }

    pub fn posts(&self) -> Vec<LaterPost> {
        posts_in(&lock(&self.items))
    }

    /// 先頭に足す。同じ URL があれば、先頭に移す
    pub fn add(&self, post: LaterPost) -> std::io::Result<Vec<LaterPost>> {
        self.change(|items| {
            items.retain(|i| !is(i, &post.url));
            items.insert(0, json!(post));
        })
    }

    pub fn remove(&self, url: &str) -> std::io::Result<Vec<LaterPost>> {
        self.change(|items| items.retain(|i| !is(i, url)))
    }

    /// 書けたときだけ変える。変えたあとの一覧を返す
    fn change(&self, edit: impl FnOnce(&mut Vec<Value>)) -> std::io::Result<Vec<LaterPost>> {
        let mut items = lock(&self.items);
        let mut next = items.clone();
        edit(&mut next);
        let bytes = serde_json::to_vec_pretty(&json!({ "posts": next }))?;
        workspace::write_atomically(&self.path, &bytes)?;
        *items = next;
        Ok(posts_in(&items))
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn read(path: &Path) -> std::io::Result<Vec<Value>> {
    #[derive(Deserialize)]
    struct File {
        posts: Vec<Value>,
    }
    match std::fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice::<File>(&bytes)?.posts),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
}

/// この版で読めるものだけ
fn posts_in(items: &[Value]) -> Vec<LaterPost> {
    items
        .iter()
        .filter_map(|i| LaterPost::deserialize(i).ok())
        .collect()
}

fn is(item: &Value, url: &str) -> bool {
    item["url"].as_str() == Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter_bridge::{parse_resolve, Resolved};

    const SAMPLE: &str = include_str!("../../../adapters/fixtures/read-later.json");

    fn root(name: &str, text: Option<&str>) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-read-later")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        if let Some(text) = text {
            let path = workspace::workspace_path(&dir).with_file_name("read-later.json");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    fn urls(posts: &[LaterPost]) -> Vec<&str> {
        posts.iter().map(|p| p.url.as_str()).collect()
    }

    fn post(n: u32) -> LaterPost {
        LaterPost {
            site: SiteId::X,
            url: format!("https://x.com/sample/status/{n}"),
            account: Some("sample".into()),
            saved_at: 0,
        }
    }

    #[test]
    fn the_newest_comes_first_and_the_same_post_is_kept_once() {
        let dir = root("order", None);
        let list = ReadLater::load(&dir);
        for n in [1, 2, 1] {
            list.add(post(n)).unwrap();
        }
        let saved = ReadLater::load(&dir).posts();
        assert_eq!(saved, [post(1), post(2)]);
        list.remove(&post(1).url).unwrap();
        assert_eq!(ReadLater::load(&dir).posts(), [post(2)]);
    }

    #[test]
    fn what_a_newer_version_wrote_is_kept() {
        let dir = root("newer", Some(SAMPLE));
        let list = ReadLater::load(&dir);
        assert_eq!(
            urls(&list.posts()),
            [
                "https://x.com/sample/status/100",
                "https://crepu.net/post/100"
            ]
        );
        list.remove("https://x.com/sample/status/100").unwrap();
        let before: Value = serde_json::from_str(SAMPLE).unwrap();
        let after = std::fs::read(&list.path).unwrap();
        let after: Value = serde_json::from_slice(&after).unwrap();
        assert_eq!(
            after["posts"].as_array().unwrap(),
            &before["posts"].as_array().unwrap()[1..]
        );
    }

    #[test]
    fn a_broken_file_is_set_aside() {
        let dir = root("broken", Some("{ not json"));
        let list = ReadLater::load(&dir);
        assert!(list.take_notice().is_some());
        list.add(post(1)).unwrap();
        let aside = list.path.with_extension("json.broken");
        assert_eq!(std::fs::read_to_string(aside).unwrap(), "{ not json");
    }

    #[test]
    fn crepu_keeps_only_the_url() {
        let of = |site, json| match parse_resolve(site, json).unwrap() {
            Resolved::Found { post, .. } => LaterPost::of(&post),
            r => panic!("{r:?}"),
        };
        let x = of(
            SiteId::X,
            include_str!("../../../adapters/fixtures/resolve/x-image.json"),
        );
        assert!(x.unwrap().account.is_some());
        let crepu = of(
            SiteId::Crepu,
            include_str!("../../../adapters/fixtures/resolve/crepu-post.json"),
        );
        assert_eq!(crepu.unwrap().account, None);
        let unknown = include_str!("../../../adapters/fixtures/resolve/crepu-no-url.json");
        assert_eq!(of(SiteId::Crepu, unknown), None);
    }
}
