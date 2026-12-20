//! サイトごとの決まりごと：最初に開く URL、アダプタが返す URL のホストの許可リスト（architecture.md §3）。
//!
//! Pommu のホストはアダプタ（#8）の実装時に実サイトで確かめて直す。Chiact は #9 で確かめた。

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
            SiteId::Pommu => "https://pommu.jp/",
            SiteId::Chiact => "https://chiact.net/home",
        }
    }

    /// カラムの中で移動してよいホスト（サブドメインも含む）。これ以外へのリンクは既定のブラウザで開く（要件 F2-4）
    pub fn navigation_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com", "twitter.com"],
            SiteId::Pommu => &["pommu.jp"],
            SiteId::Chiact => &["chiact.net"],
        }
    }

    /// 投稿 URL に許すホスト
    pub fn post_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["x.com"],
            SiteId::Pommu => &["pommu.jp"],
            SiteId::Chiact => &["chiact.net"],
        }
    }

    /// メディア URL に許すホスト
    pub fn media_hosts(&self) -> &'static [&'static str] {
        match self {
            SiteId::X => &["pbs.twimg.com", "video.twimg.com"],
            SiteId::Pommu => &["pommu.jp"],
            SiteId::Chiact => &["cdn.private.chiact.net"],
        }
    }

    /// 画像・動画の保存の項目を出してよいか。Chiact は規約を確かめてユーザーが判断するまで出さない（要件 F5-8、Issue #9）。
    /// URL のコピーはこの設定にかかわらず出せる
    pub fn save_allowed(&self) -> bool {
        !matches!(self, SiteId::Chiact)
    }
}

#[cfg(test)]
mod tests {
    use super::SiteId;

    #[test]
    fn chiact_hosts_and_save_gate() {
        assert_eq!(SiteId::Chiact.home_url(), "https://chiact.net/home");
        assert_eq!(SiteId::Chiact.media_hosts(), &["cdn.private.chiact.net"]);
        assert!(!SiteId::Chiact.save_allowed());
        assert!(SiteId::X.save_allowed() && SiteId::Pommu.save_allowed());
    }
}
