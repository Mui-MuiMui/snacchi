//! サイトに注入するアダプタ（`adapters/dist/<site>.js`）。ビルドに埋め込む。
//! `adapters/dist/` は `pnpm --filter @snacchi/adapters build` が作るので、Rust のビルドより先に実行しておく。

use crate::workspace::SiteId;

const X: &str = include_str!("../../../../adapters/dist/x.js");
const BLUESKY: &str = include_str!("../../../../adapters/dist/bluesky.js");
const POMMU: &str = include_str!("../../../../adapters/dist/pommu.js");
const CHIACT: &str = include_str!("../../../../adapters/dist/chiact.js");
const MIXI2: &str = include_str!("../../../../adapters/dist/mixi2.js");
const CREPU: &str = include_str!("../../../../adapters/dist/crepu.js");
const MISSKEY_IO: &str = include_str!("../../../../adapters/dist/misskey_io.js");
const THREADS: &str = include_str!("../../../../adapters/dist/threads.js");
const WEB: &str = include_str!("../../../../adapters/dist/web.js");

pub fn script(site: SiteId) -> &'static str {
    match site {
        SiteId::X => X,
        SiteId::Bluesky => BLUESKY,
        SiteId::Pommu => POMMU,
        SiteId::Chiact => CHIACT,
        SiteId::Mixi2 => MIXI2,
        SiteId::Crepu => CREPU,
        SiteId::MisskeyIo => MISSKEY_IO,
        SiteId::Threads => THREADS,
        SiteId::Web => WEB,
    }
}
