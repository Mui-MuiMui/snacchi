use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Kept, SettingsFile, SyncChoices, SyncFeature};
use crate::lang::{self, Lang, Language};

pub type UnknownFields = serde_json::Map<String, serde_json::Value>;

/// Duration は秒（`u32`）、PathBuf は文字列で持つ。TypeScript にそのまま渡せる形にするため。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SiteId {
    X,
    Bluesky,
    Pommu,
    Chiact,
    Mixi2,
    Crepu,
    /// Misskey のサーバーは、1 つずつ別のサイトとして足す。アダプタの中身は共通（`adapters/src/misskey/`）
    MisskeyIo,
    /// 利用者が URL を指定したカラム。サイト専用の機能は使わない
    Web,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProfileId(pub String);

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetId(pub String);

/// カラム幅（px）の下限・上限・既定。`design/tokens.json` の `size.column-width` と同じ値（テストで突き合わせる）
pub const COLUMN_WIDTH_MIN: u32 = 240;
pub const COLUMN_WIDTH_MAX: u32 = 960;
pub const COLUMN_WIDTH_DEFAULT: u32 = 380;

pub fn clamp_column_width(px: u32) -> u32 {
    px.clamp(COLUMN_WIDTH_MIN, COLUMN_WIDTH_MAX)
}

/// カラムの拡大率（%）の範囲
pub const ZOOM_MIN: u32 = 50;
pub const ZOOM_MAX: u32 = 300;
pub const ZOOM_DEFAULT: u32 = 100;

pub fn clamp_zoom(percent: u32) -> u32 {
    percent.clamp(ZOOM_MIN, ZOOM_MAX)
}

fn default_zoom() -> u32 {
    ZOOM_DEFAULT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Theme {
    Light,
    Dark,
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Column {
    pub id: ColumnId,
    pub site: SiteId,
    pub profile: ProfileId,
    /// 最後に開いていた URL。破棄後の復元にも使う
    pub url: String,
    /// 追加するときに指定した URL。`SiteId::Web` だけが持つ。
    /// ほかのサイトでは書き出さない（この項目を知らない古い版でも、設定を読めるように）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub home: Option<String>,
    /// 起動したときと「ホーム」で開くページ。利用者が選んだときだけ持つ。
    /// `home` を使い回さない。0.3.0 は、`SiteId::Web` でないカラムに `home` があると、設定全体を読めない
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_url: Option<String>,
    /// 利用者が選んだアイコン（`icon.rs`）。サイトのマークの代わりに出す
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon: Option<String>,
    /// アイコンを変えた時刻（UNIX 時間の秒）。同期で、どちらがあとから変えたかを比べる。`icon` がなければ、サイトのマークに戻した時刻
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub icon_at: Option<u64>,
    /// 幅（px）。`COLUMN_WIDTH_MIN`〜`COLUMN_WIDTH_MAX`
    pub width_px: u32,
    /// サイトの拡大率（%）。`ZOOM_MIN`〜`ZOOM_MAX`。古い保存ファイルにはない
    #[serde(default = "default_zoom")]
    pub zoom_percent: u32,
    /// 自動更新の間隔（秒）。`None` なら自動更新しない
    pub auto_refresh_secs: Option<u32>,
    pub notify: bool,
    /// いいねした投稿の画像と動画を保存する。使えるサイトは `SiteId::saves_liked`。オンのときだけ書き出す
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub save_liked: bool,
    /// どのセットのカラムか。保存ファイルになければ、読み込むときに今のセットにする
    #[serde(default)]
    pub set: SetId,
    /// 新しい版が書いた、この版の知らない項目。消さずに書き戻す
    #[serde(flatten)]
    #[ts(skip)]
    pub unknown: UnknownFields,
}

impl Column {
    /// 「ホーム」で開く URL
    pub fn home_url(&self) -> Option<&str> {
        self.start_url
            .as_deref()
            .or(self.site.home_url())
            .or(self.home.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Profile {
    pub id: ProfileId,
    pub name: String,
    pub site: SiteId,
    /// 新しい版が書いた、この版の知らない項目。消さずに書き戻す
    #[serde(flatten)]
    #[ts(skip)]
    pub unknown: UnknownFields,
}

/// 通知を止める時間帯。時刻は 0:00 からの分（0〜1439）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuietHours {
    /// オフの間も、時刻は覚えておく
    pub on: bool,
    pub start_mins: u32,
    pub end_mins: u32,
}

impl Default for QuietHours {
    fn default() -> Self {
        Self {
            on: false,
            start_mins: 23 * 60,
            end_mins: 7 * 60,
        }
    }
}

impl QuietHours {
    /// 終わりの時刻は含まない。始まりのほうが遅ければ夜をまたぎ、同じなら 1 日中
    pub fn contains(&self, now_mins: u32) -> bool {
        let (after_start, before_end) = (now_mins >= self.start_mins, now_mins < self.end_mins);
        self.on
            && if self.start_mins < self.end_mins {
                after_start && before_end
            } else {
                after_start || before_end
            }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Settings {
    pub save_root: String,
    /// 既定 `{account}_{mediaId}`
    pub filename_template: String,
    pub suspend_after_secs: u32,
    pub discard_after_secs: u32,
    pub theme: Theme,
    /// Windows 版だけ。ウィンドウを閉じても終わらずに、タスクトレイに残る
    #[serde(default)]
    pub close_to_tray: bool,
    #[serde(default)]
    pub quiet_hours: QuietHours,
    #[serde(default)]
    pub language: Language,
    /// 新しい版が書いた、この版の知らない項目。消さずに書き戻す
    #[serde(flatten)]
    #[ts(skip)]
    pub unknown: UnknownFields,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            save_root: String::new(),
            filename_template: "{account}_{mediaId}".into(),
            suspend_after_secs: 5 * 60,
            discard_after_secs: 30 * 60,
            theme: Theme::System,
            close_to_tray: false,
            quiet_hours: QuietHours::default(),
            language: Language::default(),
            unknown: UnknownFields::new(),
        }
    }
}

/// カラムの並びに名前を付けたもの。画面に並ぶのは、今のセットのカラムだけ
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnSet {
    pub id: SetId,
    pub name: String,
    /// 新しい版が書いた、この版の知らない項目。消さずに書き戻す
    #[serde(flatten)]
    #[ts(skip)]
    pub unknown: UnknownFields,
}

/// セットを使っていないときの、ただ 1 つのセットの名前
pub fn default_set_name(lang: Lang) -> &'static str {
    lang.either("セット 1", "Set 1")
}

impl Default for ColumnSet {
    fn default() -> Self {
        Self {
            id: SetId("s1".into()),
            name: default_set_name(lang::now()).into(),
            unknown: UnknownFields::new(),
        }
    }
}

fn default_sets() -> Vec<ColumnSet> {
    vec![ColumnSet::default()]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Workspace {
    /// 並び順そのまま。すべてのセットのカラムが入る。セットを知らない古い版は、全部を並べて出す
    pub columns: Vec<Column>,
    /// 1 つ以上ある
    #[serde(default = "default_sets")]
    pub sets: Vec<ColumnSet>,
    /// 画面に出しているセット。`sets` のどれか
    #[serde(default)]
    pub current_set: SetId,
    pub profiles: Vec<Profile>,
    /// プロファイル ID に使った最大の番号。削除で空いた番号を使い回さないために持つ。
    /// 古い保存ファイルにはないので 0 で読み、読み込み時に既存 ID の最大値まで引き上げる
    #[serde(default)]
    pub profile_seq: u32,
    /// カラム ID に使った最大の番号。`snacchi.exe --column c2` と書いておいたものが、別のカラムを指さないように、
    /// 閉じて空いた番号も使い回さない。UI には渡さず、`store` が保存ファイルに書く
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub column_seq: u32,
    pub settings: Settings,
    /// 何をスマホと同期するか。書き出すファイルには入れない
    #[serde(default)]
    pub sync: SyncChoices,
    /// 知らないサイトのカラムとプロファイル。UI には渡さず、`store` が保存ファイルに書き戻す
    #[serde(skip)]
    #[ts(skip)]
    pub kept: Kept,
    /// 新しい版が書いた、この版の知らない項目。消さずに書き戻す
    #[serde(flatten)]
    #[ts(skip)]
    pub unknown: UnknownFields,
}

impl Default for Workspace {
    fn default() -> Self {
        let sets = default_sets();
        Self {
            columns: vec![],
            current_set: sets[0].id.clone(),
            sets,
            profiles: vec![],
            profile_seq: 0,
            column_seq: 0,
            settings: Settings::default(),
            sync: SyncChoices::default(),
            kept: Kept::default(),
            unknown: UnknownFields::new(),
        }
    }
}

/// ID のない、ほかの端末のプロファイルも指せるように、サイトと名前で表したもの
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProfileName {
    pub site: SiteId,
    pub name: String,
}

/// 枠の UI からの命令。ワークスペースを変える手段はこれだけ
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum WorkspaceCommand {
    /// `set` がなければ、今のセットに足す
    AddColumn {
        site: SiteId,
        profile: ProfileId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        set: Option<SetId>,
    },
    /// `SiteId::Web` のカラムを足す
    AddWebColumn {
        url: String,
        profile: ProfileId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        set: Option<SetId>,
    },
    RemoveColumn {
        id: ColumnId,
    },
    /// `to` は、そのカラムのセットの中での位置
    MoveColumn {
        id: ColumnId,
        to: u32,
    },
    SetColumnWidth {
        id: ColumnId,
        width_px: u32,
    },
    SetColumnZoom {
        id: ColumnId,
        percent: u32,
    },
    SetAutoRefresh {
        id: ColumnId,
        every_secs: Option<u32>,
    },
    SetNotify {
        id: ColumnId,
        on: bool,
    },
    SetSaveLiked {
        id: ColumnId,
        on: bool,
    },
    /// `url` を、起動したときと「ホーム」で開くページにする。`None` なら指定をやめる
    SetStartPage {
        id: ColumnId,
        url: Option<String>,
    },
    /// `icon` は小さな WebP の data URL（`icon.rs`）。`None` ならサイトのマークに戻す
    SetColumnIcon {
        id: ColumnId,
        icon: Option<String>,
    },
    /// 別のセットの最後に移す
    MoveColumnToSet {
        id: ColumnId,
        set: SetId,
    },
    /// 同じプロファイルの同じカラムを、別のセットの最後にも作る
    CopyColumnToSet {
        id: ColumnId,
        set: SetId,
    },
    /// セットを足して、それに切り替える。`copy_current` なら、今のセットのカラムのコピーを入れる
    AddSet {
        name: String,
        copy_current: bool,
    },
    RenameSet {
        id: SetId,
        name: String,
    },
    MoveSet {
        id: SetId,
        to: u32,
    },
    /// 中のカラムも閉じる
    DeleteSet {
        id: SetId,
    },
    SwitchSet {
        id: SetId,
    },
    CreateProfile {
        site: SiteId,
        name: String,
    },
    RenameProfile {
        id: ProfileId,
        name: String,
    },
    /// 使っているカラムも閉じ、ログイン情報も消す
    DeleteProfile {
        id: ProfileId,
    },
    UpdateSettings {
        settings: Settings,
    },
    SetSyncFeature {
        feature: SyncFeature,
        on: bool,
    },
    /// この端末になく、つないだスマホにだけあるプロファイルも選べる
    SetProfileSync {
        profiles: Vec<ProfileName>,
        on: bool,
    },
    /// カラムと設定を、書き出したファイルのものに入れ替える。プロファイルは消さない（ログイン情報を失わないため）
    Import {
        file: SettingsFile,
    },
}
