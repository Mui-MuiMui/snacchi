//! サイトごとの決まりごと：最初に開く URL、アダプタが返す URL のホストの許可リスト（architecture.md §3）。
//!
//! Pommu（#8）と Chiact（#9）のホストは実サイトで確かめた値。

use super::SiteId;

impl SiteId {
    pub fn as_str(&self) -> &'static str {
        match self {
            SiteId::X => "x",
            SiteId::Pommu => "pommu",
            SiteId::Chiact => "chiact",
        }
    }

    /// カラムを作ったときに最初に開く URL
    pub fn home_url(&self) -> &'static str {
        match self {
            SiteId::X => "https://x.com/home",
            SiteId::Pommu => "https://ch.dlsite.com/pommu/",
            SiteId::Chiact => "https://chiact.net/home",
        }
    }

    /// カラムの中で移動してよいホスト（サブドメインも含む）。これ以外へのリンクは既定のブラウザで開く（要件 F2-4）
    pub fn navigation_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com", "twitter.com"],
            SiteId::Pommu => &["ch.dlsite.com", "www.dlsite.com", "login.dlsite.com"], // ログインは DLsite のログイン画面を経由する
            SiteId::Chiact => &["chiact.net"],
        }
    }

    /// 投稿 URL に許すホスト
    pub fn post_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com"],
            SiteId::Pommu => &["ch.dlsite.com"],
            SiteId::Chiact => &["chiact.net"],
        }
    }

    /// メディア URL に許すホスト
    pub fn media_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["pbs.twimg.com", "video.twimg.com"],
            SiteId::Pommu => &["ch.dlsite.com"],
            SiteId::Chiact => &["cdn.private.chiact.net"],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pommu_hosts_are_the_real_ones() {
        assert_eq!(SiteId::Pommu.home_url(), "https://ch.dlsite.com/pommu/");
        assert!(SiteId::Pommu.post_hosts().contains(&"ch.dlsite.com"));
        assert!(SiteId::Pommu.media_hosts().contains(&"ch.dlsite.com"));
        assert!(SiteId::Pommu
            .navigation_hosts()
            .contains(&"login.dlsite.com"));
    }

    #[test]
    fn chiact_hosts() {
        assert_eq!(SiteId::Chiact.home_url(), "https://chiact.net/home");
        assert_eq!(SiteId::Chiact.media_hosts(), &["cdn.private.chiact.net"]);
    }
}
