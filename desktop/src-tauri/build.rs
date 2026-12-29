use std::path::Path;

fn main() {
    // サイト用 WebView に注入するアダプタを `include_str!` で埋め込む（src/site_host/adapters.rs）。
    // `adapters/dist/` は Rust のビルドより先に作っておく必要がある
    let dist = Path::new("../../adapters/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    for site in [
        "x",
        "bluesky",
        "pommu",
        "chiact",
        "mixi2",
        "crepu",
        "misskey_io",
        "threads",
        "web",
    ] {
        let file = dist.join(format!("{site}.js"));
        assert!(
            file.exists(),
            "{} がありません。先に `pnpm --filter @snacchi/adapters build` を実行してください",
            file.display()
        );
    }
    // Tauri の既定のマニフェストに、対応する Windows の印（supportedOS）を足したもの。
    // これがないと、子ウィンドウに WS_EX_LAYERED を付けられない（src/site_host/cover.rs）
    let windows = tauri_build::WindowsAttributes::new()
        .app_manifest(include_str!("windows-app-manifest.xml"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("tauri-build が失敗しました");
}
