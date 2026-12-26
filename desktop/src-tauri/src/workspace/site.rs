//! サイトごとの決まりごと：最初に開く URL、アダプタが返す URL のホストの許可リスト（architecture.md §3）。
//!
//! Pommu と Chiact のホストは実サイトで確かめた値。

use super::SiteId;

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
            SiteId::Pommu => "pommu",
            SiteId::Chiact => "chiact",
            SiteId::Web => "web",
        }
    }

    /// カラムを作ったときに最初に開く URL。`Web` は `Column::home` が持つ
    pub fn home_url(&self) -> Option<&'static str> {
        Some(match self {
            SiteId::X => "https://x.com/home",
            SiteId::Pommu => "https://ch.dlsite.com/pommu/",
            SiteId::Chiact => "https://chiact.net/home",
            SiteId::Web => return None,
        })
    }

    /// カラムの中で移動してよいホスト（サブドメインも含む）。これ以外へのリンクは既定のブラウザで開く（要件 F2-4）
    pub fn navigation_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com", "twitter.com"],
            SiteId::Pommu => &["ch.dlsite.com", "www.dlsite.com", "login.dlsite.com"], // ログインは DLsite のログイン画面を経由する
            SiteId::Chiact => &["chiact.net"],
            SiteId::Web => &[], // 決まったホストがない（`site_host::policy`）
        }
    }

    /// ログインの入口（ホストとパスの先頭）。サイトのホストの外にあるが、ここへの移動はカラムの中で開く。
    /// 入口から外に出たあとは、サイトのホストに戻るまでカラムの中で移動する（`site_host::policy`）
    pub fn login_entrances(&self) -> &'static [LoginEntrance] {
        match self {
            SiteId::X | SiteId::Pommu | SiteId::Web => &[],
            // Firebase の handler は chiact.net/__/auth/handler で、もとからサイトのホスト
            SiteId::Chiact => CHIACT_LOGIN_ENTRANCES,
        }
    }

    /// 投稿 URL に許すホスト
    pub fn post_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com"],
            SiteId::Pommu => &["ch.dlsite.com"],
            SiteId::Chiact => &["chiact.net"],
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
            SiteId::Pommu => &["ch.dlsite.com"],
            SiteId::Chiact => &["cdn.private.chiact.net"],
            SiteId::Web => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
