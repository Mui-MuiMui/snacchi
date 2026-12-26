use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Kept, SettingsFile};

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
    /// 利用者が URL を指定したカラム。サイト専用の機能は使わない
    Web,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProfileId(pub String);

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
    /// 幅（px）。`COLUMN_WIDTH_MIN`〜`COLUMN_WIDTH_MAX`
    pub width_px: u32,
    /// サイトの拡大率（%）。`ZOOM_MIN`〜`ZOOM_MAX`。古い保存ファイルにはない
    #[serde(default = "default_zoom")]
    pub zoom_percent: u32,
    /// 自動更新の間隔（秒）。`None` なら自動更新しない
    pub auto_refresh_secs: Option<u32>,
    pub notify: bool,
    /// 新しい版が書いた、この版の知らない項目。消さずに書き戻す
    #[serde(flatten)]
    #[ts(skip)]
    pub unknown: UnknownFields,
}

impl Column {
    /// カラムを作ったときに最初に開く URL
    pub fn home_url(&self) -> Option<&str> {
        self.site.home_url().or(self.home.as_deref())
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Settings {
    pub save_root: String,
    /// 既定 `{account}_{mediaId}`
    pub filename_template: String,
    pub suspend_after_secs: u32,
    pub discard_after_secs: u32,
    pub theme: Theme,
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
            unknown: UnknownFields::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Workspace {
    /// 並び順そのまま
    pub columns: Vec<Column>,
    pub profiles: Vec<Profile>,
    /// プロファイル ID に使った最大の番号。削除で空いた番号を使い回さないために持つ。
    /// 古い保存ファイルにはないので 0 で読み、読み込み時に既存 ID の最大値まで引き上げる
    #[serde(default)]
    pub profile_seq: u32,
    pub settings: Settings,
    /// 知らないサイトのカラムとプロファイル。UI には渡さず、`store` が保存ファイルに書き戻す
    #[serde(skip)]
    #[ts(skip)]
    pub kept: Kept,
    /// 新しい版が書いた、この版の知らない項目。消さずに書き戻す
    #[serde(flatten)]
    #[ts(skip)]
    pub unknown: UnknownFields,
}

/// 枠の UI からの命令。ワークスペースを変える手段はこれだけ
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum WorkspaceCommand {
    AddColumn {
        site: SiteId,
        profile: ProfileId,
    },
    /// `SiteId::Web` のカラムを足す
    AddWebColumn {
        url: String,
        profile: ProfileId,
    },
    RemoveColumn {
        id: ColumnId,
    },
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
    /// カラムと設定を、書き出したファイルのものに入れ替える。プロファイルは消さない（ログイン情報を失わないため）
    Import {
        file: SettingsFile,
    },
}
