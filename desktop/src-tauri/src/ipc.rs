//! 枠の UI との間で受け渡すデータの型（architecture.md §4.3）。
//! コマンドの引数・戻り値と、Rust → UI のイベントの中身。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::workspace::{ColumnId, SettingsFile, SharedProfile, SiteId};

/// Rust → UI のイベント名
pub mod event {
    pub const WORKSPACE_CHANGED: &str = "workspace_changed";
    pub const COLUMN_STATUS: &str = "column_status";
    pub const FOCUS_COLUMN: &str = "focus_column";
    /// 中身は入力先になったカラムの ID
    pub const COLUMN_FOCUSED: &str = "column_focused";
    pub const SHORTCUT: &str = "shortcut";
    pub const CONFIRM_OPEN: &str = "confirm_open";
    /// 中身はカラムの ID。書きかけの文があるカラムを、キーで再読み込みしてよいかを確かめる
    pub const CONFIRM_RELOAD: &str = "confirm_reload";
    /// 中身はカラムの列を横に動かす幅（枠の UI の CSS ピクセル）
    pub const SCROLL_COLUMNS: &str = "scroll_columns";
    /// 起動中に `snacchi.exe <URL>` で URL を渡された。`take_launch_url` で取りに来てもらう
    pub const LAUNCH_URL: &str = "launch_url";
    /// 中身は、変わったあとの「あとで見る」の一覧
    pub const READ_LATER: &str = "read_later";
    /// 中身は `SyncState`
    pub const SYNC: &str = "sync";
    pub const NOTICE: &str = "notice";
    pub const DOWNLOAD_PROGRESS: &str = "download_progress";
    pub const UPDATE: &str = "update";
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnRect {
    pub column: ColumnId,
    pub rect: Rect,
}

/// 枠の UI がサイトの上に描くもの（カラムのメニュー）の場所。ここだけサイトの WebView を切り抜く
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Cutout {
    pub rect: Rect,
    /// 角丸の半径
    pub radius: f64,
}

/// `report_layout(rects, viewport, cutouts)` の引数。各カラム本体の位置と、見える範囲
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LayoutReport {
    pub rects: Vec<ColumnRect>,
    pub viewport: Rect,
    pub cutouts: Vec<Cutout>,
}

/// `navigate(column, action)` の action
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum NavigateAction {
    Back,
    Forward,
    Reload,
    Open {
        url: String,
    },
    /// サイトの検索のページを開く
    Search {
        query: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LifecycleState {
    Live,
    Suspended,
    Discarded,
}

/// X のホーム上部のタブで出しているリスト。タブを変えてもページの URL は変わらない
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HomeList {
    /// リスト専用のページ。まだ分からなければ `None`
    pub url: Option<String>,
}

/// `column_status` イベント
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnStatus {
    pub column: ColumnId,
    pub url: String,
    pub title: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
    pub lifecycle: LifecycleState,
    pub new_items: u32,
    /// アダプタが取れた、ページにログインしているアカウント名（ID）。取れなければ `None`
    pub account: Option<String>,
    /// ログインしているか。アダプタが判定できないときは `None`（UI は URL から推測する）
    pub logged_in: Option<bool>,
    /// X のホーム上部のタブで出しているリスト。リストを出していなければ `None`
    pub home_list: Option<HomeList>,
    /// 読み込みに失敗したときの理由（WebView2 の `WebErrorStatus` の名前）。失敗していなければ `None`
    pub load_error: Option<String>,
}

/// `shortcut` イベント。キーの割り当ては `site_host/keys.rs`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum Shortcut {
    /// 今のセットの、左から `number` 番目（1 から）
    Column {
        number: u32,
    },
    NextColumn,
    PreviousColumn,
    Reload,
    AddColumn,
    NextSet,
    PreviousSet,
    Settings,
}

/// `open_copied_url()` と `take_launch_url()` の結果
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum CopiedUrl {
    /// 開けるものがなかった（知らせが要るなら、出してある）
    None,
    /// そのサイトのカラムがない。カラムの追加に進む
    NoColumn { site: SiteId, url: String },
    /// そのサイトのカラムが複数ある。利用者が選んだカラムを `open_url` に渡す
    Choose {
        site: SiteId,
        url: String,
        columns: Vec<ColumnId>,
        /// 指定されたカラムで開けなかった理由。指定がなければ `None`
        reason: Option<String>,
    },
    /// 開き始めた。書きかけの文があれば、`confirm_open` で確かめる
    Opening,
}

/// `pick_settings_file()` の結果。選んだファイルを適用できることは確かめてある
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PickedSettings {
    pub file: SettingsFile,
    /// 開くカラムの数。この版の知らないサイトのものは開けないので数えない
    pub opens: u32,
    /// 入れ替わって閉じる、今のカラムの数。この版の知らないサイトのものも数える
    pub closes: u32,
    /// `closes` のうち、この版の知らないサイトのもの
    pub closes_hidden: u32,
}

/// `fetch_favicon(column, skip)` の結果。`index` は候補の何番目か。画像として開けなければ、次から探し直す
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Favicon {
    /// 元の大きさの data URL
    pub image: String,
    pub index: u32,
}

/// `confirm_open` イベント。書きかけの文があるカラムで `action` をしてよいかを、利用者に確かめる
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConfirmOpen {
    pub column: ColumnId,
    pub action: NavigateAction,
}

/// `notice` イベント。トーストに出す文
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Notice {
    pub column: Option<ColumnId>,
    pub message: String,
    /// 保存の失敗。読めるように、閉じるまで出す
    pub failed: bool,
}

/// `download_progress` イベント
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DownloadProgress {
    pub column: ColumnId,
    pub file_name: String,
    #[ts(type = "number")]
    pub received_bytes: u64,
    /// 全体の大きさが分からないときは `None`
    #[ts(type = "number | null")]
    pub total_bytes: Option<u64>,
}

/// `update` イベントと `get_update()` の結果。アプリの更新
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum UpdateState {
    /// 新しい版はない（確かめられなかったときも）
    #[default]
    None,
    Available {
        version: String,
        /// ダイアログで知らせる。その版で「あとで」を押していたら偽
        ask: bool,
    },
    Downloading {
        version: String,
        percent: u32,
    },
    /// 入れ替える準備はできたが、書きかけの文がある。`start_update(true)` で続ける
    Draft {
        version: String,
    },
    Failed {
        version: String,
        message: String,
    },
}

/// `sync` イベントと `get_sync()` の結果。スマホとの同期
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncState {
    pub on: bool,
    /// オンにしたのに、受け取れない理由
    pub error: Option<String>,
    pub devices: Vec<SyncDevice>,
    /// スマホで読み取るコード。出していなければ `None`
    pub qr: Option<SyncQr>,
    /// つないだスマホにあるプロファイル
    pub profiles: Vec<SharedProfile>,
}

/// つないだスマホ
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncDevice {
    pub id: String,
    pub name: String,
    /// 最後に同期した時刻（UNIX 時間の秒）
    #[ts(type = "number | null")]
    pub last_sync: Option<u64>,
    /// スマホとバージョンが違うときに、どちらを更新すればよいか
    pub version_gap: Option<String>,
}

/// QR コード。`size` × `size` のマスのうち、暗いところを SVG のパスにしたもの
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncQr {
    pub size: u32,
    pub path: String,
}
