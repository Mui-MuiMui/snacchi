//! 「あとで見る」に入れた投稿（architecture.md §4.7）。`workspace.json` の隣の `read-later.json` に置く。
//! 小さな画像は `read-later-thumbs/` に、1 件 1 ファイルで置く。設定の書き出しには入れない。Android 版の `ReadLater.kt` と同じ形で、`adapters/fixtures/read-later.json` で突き合わせる。

mod list;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::http::Response;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use crate::adapter_bridge::PostRef;
use crate::lang::tr;
use crate::state::set_aside;
use crate::workspace::{self, SiteId};

use list::{url_of, List};
pub use list::{Gone, Shared};

/// 一覧の 1 件
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LaterPost {
    pub site: SiteId,
    pub url: String,
    /// アカウント名（ID）。分からないときと、くるっぷでは `None`
    pub account: Option<String>,
    /// 本文の書き出し。ない投稿と、前の版で入れたものは `None`
    pub text: Option<String>,
    /// 小さな画像のファイル名（`read-later-thumbs/` の中）
    pub thumb: Option<String>,
    /// 入れた時刻（UNIX 時間の秒）
    #[ts(type = "number")]
    pub saved_at: u64,
}

impl LaterPost {
    /// 投稿の URL が分からなければ `None`
    pub fn of(post: &PostRef, text: Option<&str>) -> Option<Self> {
        // Chiact で投稿者が分からないときは、サイトの名前が入っている
        let known = post.site != SiteId::Crepu
            && !post.account.is_empty()
            && post.account != post.site.as_str();
        Some(Self {
            site: post.site,
            url: post.url.as_ref()?.to_string(),
            account: known.then(|| post.account.clone()),
            text: text.and_then(excerpt),
            thumb: None,
            saved_at: now(),
        })
    }
}

/// UNIX 時間の秒
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// 一覧に出すのは 2 行まで。改行と続く空白は 1 つの空白にする
const MAX_TEXT: usize = 200;

fn excerpt(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(MAX_TEXT).collect();
    (!short.is_empty()).then_some(short)
}

pub struct ReadLater {
    path: PathBuf,
    thumbs: PathBuf,
    list: Mutex<List>,
    /// 読めなかったことの知らせ。UI が聞き始めてから出す
    notice: Mutex<Option<String>>,
}

impl ReadLater {
    pub fn load(config_root: &Path) -> Self {
        let path = workspace::workspace_path(config_root).with_file_name("read-later.json");
        let (list, notice) = match read(&path) {
            Ok(list) => (list, None),
            Err(e) => {
                let to = set_aside(&path).unwrap_or_else(|| path.clone());
                let message = tr!(
                    "「あとで見る」を読み込めませんでした（{e}）：{}",
                    "Couldn’t read your saved posts ({e}): {}",
                    to.display()
                );
                (List::default(), Some(message))
            }
        };
        Self {
            thumbs: path.with_file_name("read-later-thumbs"),
            path,
            list: Mutex::new(list),
            notice: Mutex::new(notice),
        }
    }

    pub fn take_notice(&self) -> Option<String> {
        lock(&self.notice).take()
    }

    pub fn posts(&self) -> Vec<LaterPost> {
        posts_in(&lock(&self.list).posts)
    }

    pub fn add(&self, post: LaterPost) -> std::io::Result<Vec<LaterPost>> {
        self.change(|list| list.add(json!(post)))
    }

    /// 画像を置く。取っている間に一覧から削除されていれば、何もせず `None`
    pub fn set_thumb(&self, url: &str, jpeg: &[u8]) -> std::io::Result<Option<Vec<LaterPost>>> {
        let mut list = lock(&self.list);
        let Some(at) = list.posts.iter().position(|p| url_of(p) == Some(url)) else {
            return Ok(None);
        };
        let name = thumb_name(url);
        std::fs::create_dir_all(&self.thumbs)?;
        workspace::write_atomically(&self.thumbs.join(&name), jpeg)?;
        let mut next = list.clone();
        next.posts[at]["thumb"] = json!(name);
        self.save(&next)?;
        *list = next;
        Ok(Some(posts_in(&list.posts)))
    }

    /// 画像の中身。`name` は `LaterPost::thumb`
    pub fn thumb(&self, name: &str) -> Option<Vec<u8>> {
        let id = name.strip_suffix(".jpg")?;
        let known = id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
        known.then(|| std::fs::read(self.thumbs.join(name)).ok())?
    }

    /// `waiting` は、削除を伝える端末の ID
    pub fn remove(&self, url: &str, waiting: BTreeSet<String>) -> std::io::Result<Vec<LaterPost>> {
        let posts = self.change(|list| list.remove(url, now(), waiting))?;
        self.remove_thumb(url)?;
        Ok(posts)
    }

    fn remove_thumb(&self, url: &str) -> std::io::Result<()> {
        match std::fs::remove_file(self.thumbs.join(thumb_name(url))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// 端末 `from` の一覧と合わせる。`others` は、ほかにつないでいる端末
    pub fn merge(
        &self,
        from: &str,
        others: &BTreeSet<String>,
        theirs: &Shared,
    ) -> std::io::Result<Merged> {
        let mut list = lock(&self.list);
        let mut next = list.clone();
        next.forget_old(now());
        next.merge(from, others, theirs);
        if next != *list {
            self.save(&next)?;
        }
        for url in list.posts.iter().filter_map(url_of) {
            if next.find(url).is_none() {
                // 残っても、一覧には出ない
                let _ = self.remove_thumb(url);
            }
        }
        *list = next;
        // 相手だけが画像を持っている投稿
        let theirs = theirs.posts.iter().filter(|p| p["thumb"].is_string());
        let want = theirs
            .filter_map(url_of)
            .filter(|url| list.find(url).is_some_and(|p| p["thumb"].is_null()))
            .map(str::to_string);
        Ok(Merged {
            want: want.collect(),
            reply: list.shared(from),
            posts: posts_in(&list.posts),
        })
    }

    /// 端末 `to` が、削除の記録 `sent` を受け取った
    pub fn delivered(&self, to: &str, sent: &[Gone]) -> std::io::Result<()> {
        self.change(|list| list.delivered(to, sent)).map(drop)
    }

    pub fn forget_device(&self, id: &str) -> std::io::Result<()> {
        self.change(|list| list.forget_device(id)).map(drop)
    }

    pub fn forget_deleted(&self) -> std::io::Result<()> {
        self.change(List::forget_deleted).map(drop)
    }

    /// 一覧にある投稿の画像
    pub fn thumb_of(&self, url: &str) -> Option<Vec<u8>> {
        let name = lock(&self.list).find(url)?["thumb"].as_str()?.to_string();
        self.thumb(&name)
    }

    /// 書けたときだけ変える。変えたあとの一覧を返す
    fn change(&self, edit: impl FnOnce(&mut List)) -> std::io::Result<Vec<LaterPost>> {
        let mut list = lock(&self.list);
        let mut next = list.clone();
        edit(&mut next);
        if next != *list {
            self.save(&next)?;
            *list = next;
        }
        Ok(posts_in(&list.posts))
    }

    fn save(&self, list: &List) -> std::io::Result<()> {
        workspace::write_atomically(&self.path, &serde_json::to_vec_pretty(list)?)
    }
}

/// ほかの端末の一覧と合わせた結果
pub struct Merged {
    pub posts: Vec<LaterPost>,
    /// 相手に返す一覧
    pub reply: Shared,
    /// 相手から画像をもらう投稿の URL
    pub want: Vec<String>,
}

/// 枠の UI の `http://later.localhost/<名前>` に画像を返す。削除したものが残らないように、溜めさせない
pub fn serve_thumb(app: &AppHandle, path: &str) -> Response<Vec<u8>> {
    let bytes = app
        .try_state::<ReadLater>()
        .and_then(|list| list.thumb(path.trim_start_matches('/')));
    Response::builder()
        .status(if bytes.is_some() { 200 } else { 404 })
        .header("Content-Type", "image/jpeg")
        .header("Cache-Control", "no-store")
        .body(bytes.unwrap_or_default())
        .expect("決まった値だけ")
}

/// 投稿の URL から決まるファイル名
fn thumb_name(url: &str) -> String {
    let hash = Sha256::digest(url.as_bytes());
    let hex: String = hash[..16].iter().map(|b| format!("{b:02x}")).collect();
    format!("{hex}.jpg")
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn read(path: &Path) -> std::io::Result<List> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(List::default()),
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
            text: None,
            thumb: None,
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
        list.remove(&post(1).url, BTreeSet::new()).unwrap();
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
        let texts: Vec<_> = list.posts().into_iter().map(|p| p.text).collect();
        assert_eq!(texts, [Some("本文の書き出し".into()), None]);
        list.remove("https://x.com/sample/status/100", BTreeSet::new())
            .unwrap();
        let before: Value = serde_json::from_str(SAMPLE).unwrap();
        let after = std::fs::read(&list.path).unwrap();
        let after: Value = serde_json::from_slice(&after).unwrap();
        assert_eq!(
            after["posts"].as_array().unwrap(),
            &before["posts"].as_array().unwrap()[1..]
        );
    }

    #[test]
    fn the_picture_goes_away_with_the_post() {
        let dir = root("thumb", None);
        let list = ReadLater::load(&dir);
        let url = post(1).url;
        assert_eq!(list.set_thumb(&url, b"late").unwrap(), None);
        list.add(post(1)).unwrap();
        let shown = list.set_thumb(&url, b"jpeg").unwrap().unwrap();
        let name = shown[0].thumb.clone().unwrap();
        assert_eq!(list.thumb(&name).unwrap(), b"jpeg");
        // もう一度入れて、今度は画像を取れなくても、前の画像が残る
        assert_eq!(list.add(post(1)).unwrap()[0].thumb, Some(name.clone()));
        assert_eq!(list.thumb("../read-later.json"), None);
        list.remove(&url, BTreeSet::new()).unwrap();
        assert_eq!(list.thumb(&name), None);
        assert_eq!(std::fs::read_dir(&list.thumbs).unwrap().count(), 0);
    }

    #[test]
    fn the_text_is_one_short_line() {
        assert_eq!(excerpt(" 一行目\n\n二行目 "), Some("一行目 二行目".into()));
        assert_eq!(excerpt(&"あ".repeat(300)).unwrap().chars().count(), 200);
        assert_eq!(excerpt(" \n"), None);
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
    fn crepu_keeps_no_account() {
        let of = |site, json| match parse_resolve(site, json).unwrap() {
            Resolved::Found { post, .. } => LaterPost::of(&post, None),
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
