use std::path::Path;

fn main() {
    // サイト用 WebView に注入するアダプタを `include_str!` で埋め込む（src/site_host/adapters.rs）。
    // `adapters/dist/` は Rust のビルドより先に作っておく必要がある
    let dist = Path::new("../../adapters/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    for site in ["x", "pommu", "chiact"] {
        let file = dist.join(format!("{site}.js"));
        assert!(
            file.exists(),
            "{} がありません。先に `pnpm --filter @snacchi/adapters build` を実行してください",
            file.display()
        );
    }
    tauri_build::build()
}
