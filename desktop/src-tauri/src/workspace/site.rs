//! サイトごとの決まりごと：最初に開く URL、アダプタが返す URL のホストの許可リスト（architecture.md §3）。
//!
//! Pommu と Chiact のホストは実サイトで確かめた値。Android 版の `SiteId` と `adapters/fixtures/sites.json` で突き合わせる。

use std::time::Duration;

use super::SiteId;
use crate::lang::tr;

/// ログインの入口。`host` はサブドメインも含み、`path_prefix` が空ならパスは問わない
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoginEntrance {
    pub host: &'static str,
    pub path_prefix: &'static str,
}

const CHIACT_LOGIN_ENTRANCES: &[LoginEntrance] = &[
    LoginEntrance::host("accounts.clip-studio.com"),
    LoginEntrance::host("accounts.google.com"),
    LoginEntrance {
        host: "x.com",
        path_prefix: "/i/oauth2/",
    },
];

/// MIXI ID のログイン
const MIXI2_LOGIN_ENTRANCES: &[LoginEntrance] = &[LoginEntrance::host("mixi.com")];

impl LoginEntrance {
    const fn host(host: &'static str) -> Self {
        Self {
            host,
            path_prefix: "",
        }
    }
}

impl SiteId {
    pub fn as_str(&self) -> &'static str {
        match self {
            SiteId::X => "x",
            SiteId::Bluesky => "bluesky",
            SiteId::Pommu => "pommu",
            SiteId::Chiact => "chiact",
            SiteId::Mixi2 => "mixi2",
            SiteId::Crepu => "crepu",
            SiteId::Web => "web",
        }
    }

    /// カラムを作ったときに最初に開く URL。`Web` は `Column::home` が持つ
    pub fn home_url(&self) -> Option<&'static str> {
        Some(match self {
            SiteId::X => "https://x.com/home",
            SiteId::Bluesky => "https://bsky.app/",
            SiteId::Pommu => "https://ch.dlsite.com/pommu/",
            SiteId::Chiact => "https://chiact.net/home",
            SiteId::Mixi2 => "https://mixi.social/home",
            SiteId::Crepu => "https://crepu.net/",
            SiteId::Web => return None,
        })
    }

    /// カラムの中で移動してよいホスト（サブドメインも含む）。これ以外へのリンクは既定のブラウザで開く（要件 F2-4）
    pub fn navigation_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com", "twitter.com"],
            SiteId::Bluesky => &["bsky.app"],
            SiteId::Pommu => &["ch.dlsite.com", "www.dlsite.com", "login.dlsite.com"], // ログインは DLsite のログイン画面を経由する
            SiteId::Chiact => &["chiact.net"],
            SiteId::Mixi2 => &["mixi.social"],
            SiteId::Crepu => &["crepu.net"],
            SiteId::Web => &[], // 決まったホストがない（`site_host::policy`）
        }
    }

    /// `navigation_hosts` のサブドメインのうち、サイトの外として扱うもの
    pub fn outside_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::Bluesky => &["go.bsky.app"], // 投稿の中のリンクの転送
            SiteId::Mixi2 => &["support.mixi.social"], // ヘルプ
            SiteId::Crepu => &["terms.crepu.net"], // 規約
            SiteId::X | SiteId::Pommu | SiteId::Chiact | SiteId::Web => &[],
        }
    }

    /// 新着として、サイト自身が「通知」に付ける未読の数を使うか。ほかのサイトは、一覧の新しい投稿を数える
    pub fn counts_own_unread(&self) -> bool {
        matches!(self, SiteId::X | SiteId::Bluesky | SiteId::Crepu)
    }

    /// いいねした投稿の画像と動画を、自動で保存できるか（アダプタの `takeLiked`）
    pub fn saves_liked(&self) -> bool {
        matches!(
            self,
            SiteId::X | SiteId::Bluesky | SiteId::Pommu | SiteId::Chiact
        )
    }

    /// いいねした投稿を続けて保存するときの、ファイルごとの間隔。X に Bot と判断されないように
    pub fn liked_save_interval(&self) -> Duration {
        match self {
            SiteId::X => Duration::from_secs(3),
            _ => Duration::ZERO,
        }
    }

    /// サイトが、ブラウザからの画像の保存をできなくしているか。
    /// 標準の右クリックメニューを取り返すと保存できてしまうので、その項目を外す
    pub fn blocks_image_saving(&self) -> bool {
        matches!(self, SiteId::Crepu)
    }

    /// 右クリックのメニューに、使えないと灰色で出す保存の項目。なければ、保存はすべて使える。
    /// この項目があるサイトで使える保存は、1 つずつだけ
    pub fn unavailable_saving(&self) -> Option<&'static str> {
        match self {
            SiteId::Mixi2 => Some(tr(
                "snacchi: すべての画像を保存（mixi2 では使えません）",
                "snacchi: Save all images (not available for mixi2)",
            )),
            SiteId::X
            | SiteId::Bluesky
            | SiteId::Pommu
            | SiteId::Chiact
            | SiteId::Crepu
            | SiteId::Web => None,
        }
    }

    /// ログインの入口（ホストとパスの先頭）。サイトのホストの外にあるが、ここへの移動はカラムの中で開く。
    /// 入口から外に出たあとは、サイトのホストに戻るまでカラムの中で移動する（`site_host::policy`）
    pub fn login_entrances(&self) -> &'static [LoginEntrance] {
        match self {
            SiteId::X | SiteId::Bluesky | SiteId::Pommu | SiteId::Crepu | SiteId::Web => &[],
            // Firebase の handler は chiact.net/__/auth/handler で、もとからサイトのホスト
            SiteId::Chiact => CHIACT_LOGIN_ENTRANCES,
            SiteId::Mixi2 => MIXI2_LOGIN_ENTRANCES,
        }
    }

    /// 投稿 URL に許すホスト
    pub fn post_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com"],
            SiteId::Bluesky => &["bsky.app"],
            SiteId::Pommu => &["ch.dlsite.com"],
            SiteId::Chiact => &["chiact.net"],
            SiteId::Mixi2 => &["mixi.social"],
            SiteId::Crepu => &["crepu.net"],
            SiteId::Web => &[],
        }
    }

    /// 画像をカラムのページに取らせるか。Pommu の CDN は、ブラウザ以外からの取得を 403 で断る
    pub fn images_via_page(&self) -> bool {
        matches!(self, SiteId::Pommu)
    }

    /// メディア URL に許すホスト
    pub fn media_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["pbs.twimg.com", "video.twimg.com"],
            SiteId::Bluesky => &["cdn.bsky.app", "bsky.social", "video.bsky.app"],
            SiteId::Pommu => &["ch.dlsite.com"],
            SiteId::Chiact => &["cdn.private.chiact.net"],
            SiteId::Mixi2 => &["media.mixi.social"],
            SiteId::Crepu | SiteId::Web => &[],
        }
    }

    /// メディアの取得で、転送についていってよいホスト（サブドメインも含む）。
    /// Bluesky の元のファイルは、bsky.social から、アカウントの置き場所と、その保管場所へ順に転送される。
    /// 動画の表紙は video.bsky.app から video.cdn.bsky.app へ転送される
    pub fn media_redirect_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::Bluesky => &[
                "host.bsky.network",
                "r2.cloudflarestorage.com",
                "video.cdn.bsky.app",
            ],
            SiteId::X
            | SiteId::Pommu
            | SiteId::Chiact
            | SiteId::Mixi2
            | SiteId::Crepu
            | SiteId::Web => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_match_the_shared_sample() {
        let text = include_str!("../../../../adapters/fixtures/sites.json");
        for c in serde_json::from_str::<Vec<serde_json::Value>>(text).unwrap() {
            let s: SiteId = serde_json::from_value(c["site"].clone()).unwrap();
            let entrances: Vec<_> = s
                .login_entrances()
                .iter()
                .map(|e| format!("{}{}", e.host, e.path_prefix))
                .collect();
            let got = serde_json::json!({
                "site": s.as_str(),
                "home": s.home_url(),
                "navigation_hosts": s.navigation_hosts(),
                "outside_hosts": s.outside_hosts(),
                "login_entrances": entrances,
                "post_hosts": s.post_hosts(),
                "media_hosts": s.media_hosts(),
                "media_redirect_hosts": s.media_redirect_hosts(),
            });
            assert_eq!(c, got);
        }
    }

    #[test]
    fn pommu_hosts_are_the_real_ones() {
        assert_eq!(
            SiteId::Pommu.home_url(),
            Some("https://ch.dlsite.com/pommu/")
        );
        assert!(SiteId::Pommu.post_hosts().contains(&"ch.dlsite.com"));
        assert!(SiteId::Pommu.media_hosts().contains(&"ch.dlsite.com"));
        assert!(SiteId::Pommu
            .navigation_hosts()
            .contains(&"login.dlsite.com"));
    }

    #[test]
    fn chiact_hosts() {
        assert_eq!(SiteId::Chiact.home_url(), Some("https://chiact.net/home"));
        assert_eq!(SiteId::Chiact.media_hosts(), &["cdn.private.chiact.net"]);
        let hosts: Vec<_> = SiteId::Chiact
            .login_entrances()
            .iter()
            .map(|e| e.host)
            .collect();
        assert_eq!(
            hosts,
            ["accounts.clip-studio.com", "accounts.google.com", "x.com"]
        );
    }
}
