//! この版が知らないサイトのカラムとプロファイル。使えないが、保存ファイルの元の形のまま持っておき、
//! 同じ場所に書き戻す。新しい版で開けば、また使える（architecture.md §4.2）。
//! Android 版の `Kept.kt` と同じ動きで、`adapters/fixtures/newer-workspace.json` で突き合わせる。

use serde::Deserialize;
use serde_json::{Map, Value};

use super::{SiteId, Workspace};
use crate::lang::{plural, tr};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    pub columns: Vec<KeptItem>,
    pub profiles: Vec<KeptItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeptItem {
    /// 元の並びでの位置
    pub index: usize,
    pub json: Map<String, Value>,
}

impl KeptItem {
    /// 文字列の項目。なければ空
    pub fn text(&self, key: &str) -> &str {
        self.json.get(key).and_then(Value::as_str).unwrap_or("")
    }
}

/// `list` から、知らないサイトのものを抜き出す
pub fn take_unknown_sites(list: Option<&mut Value>) -> Vec<KeptItem> {
    let Some(Value::Array(list)) = list else {
        return vec![];
    };
    let mut kept = vec![];
    for (index, item) in std::mem::take(list).into_iter().enumerate() {
        match item {
            Value::Object(json) if json.get("site").is_some_and(is_unknown_site) => {
                kept.push(KeptItem { index, json })
            }
            other => list.push(other),
        }
    }
    kept
}

fn is_unknown_site(site: &Value) -> bool {
    site.is_string() && SiteId::deserialize(site).is_err()
}

/// 元の位置に戻す。`items` は位置の順に並んでいること。カラムが減って位置がなければ、最後に置く
pub fn put_back<T>(list: &mut Vec<T>, items: impl Iterator<Item = (usize, T)>) {
    for (index, item) in items {
        list.insert(index.min(list.len()), item);
    }
}

impl Workspace {
    /// 見えないカラムがあることを知らせる文。なければ `None`
    pub fn kept_notice(&self) -> Option<String> {
        match self.kept.columns.len() {
            0 => None,
            n => {
                let columns = plural(n, "column");
                Some(tr!("このバージョンでは開けないカラムが {n} 個あります。新しいバージョンの snacchi で開けます", "{columns} can’t be opened in this version. Update snacchi to use them."))
            }
        }
    }
}
