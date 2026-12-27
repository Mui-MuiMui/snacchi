//! サイト用 WebView2 の環境（architecture.md §2.2）。全カラムで 1 つを共有し、Cookie はプロファイルで分ける。

use std::path::PathBuf;

use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::*,
};
use windows::core::{HSTRING, PCWSTR};

use super::{app, with, EnvState};
use crate::lang::tr;

/// プロファイルの Cookie などを置くフォルダ。枠の UI の WebView2 とは別にする（環境の設定が違うと同じフォルダは使えない）。
/// 中にプロファイルごとの `WV2Profile_<名前>` ができる（architecture.md §4.7）
pub fn user_data_dir() -> Option<PathBuf> {
    crate::paths::local_data_dir(&app()?)
        .ok()
        .map(|d| d.join("sites"))
}

/// WebView2 のプロファイルの名前。プロファイル ID（`p1` など）をそのまま使う
pub fn profile_dir(profile_id: &str) -> Option<PathBuf> {
    Some(
        user_data_dir()?
            .join("EBWebView")
            .join(format!("WV2Profile_{profile_id}")),
    )
}

/// 環境がなければ作り始める。できたら、待っているカラムの WebView を作る
pub fn ensure() {
    let start = with(|h| match h.env {
        EnvState::Idle => {
            h.env = EnvState::Starting;
            true
        }
        _ => false,
    });
    if !start {
        return;
    }
    if let Err(message) = start_creating() {
        failed(message);
    }
}

fn start_creating() -> Result<(), String> {
    let dir = user_data_dir().ok_or(tr(
        "データの保存先フォルダが見つかりません",
        "the data folder can’t be found",
    ))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let options = CoreWebView2EnvironmentOptions::default();
    // 動作確認用（debug ビルドだけ）。WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS は枠の UI の WebView2 にも効いて
    // 起動中の別の snacchi とぶつかるので、サイト用だけに渡す口を別に持つ
    #[cfg(debug_assertions)]
    if let Ok(args) = std::env::var("SNACCHI_SITE_BROWSER_ARGS") {
        unsafe { options.set_additional_browser_arguments(args) };
    }
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(dir.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|err, env| {
                match (err, env) {
                    (Ok(()), Some(env)) => ready(env),
                    (Err(e), _) => failed(format!("{e}")),
                    (Ok(()), None) => failed(
                        tr(
                            "WebView2 の環境を取得できませんでした",
                            "couldn’t get the WebView2 environment",
                        )
                        .into(),
                    ),
                }
                Ok(())
            })),
        )
    }
    .map_err(|e| e.to_string())
}

fn ready(env: ICoreWebView2Environment) {
    let waiting = with(|h| {
        h.env = EnvState::Ready(env);
        h.waiting_for_env()
    });
    for (id, generation) in waiting {
        super::view::start(&id, generation);
    }
}

fn failed(message: String) {
    let waiting = with(|h| {
        h.env = EnvState::Idle; // 次に WebView が要るときにやり直す
        h.take_waiting_for_env()
    });
    super::notice(
        None,
        tr!(
            "WebView2 を起動できませんでした（{message}）。WebView2 ランタイムを確認してください",
            "Couldn’t start WebView2 ({message}). Check that the WebView2 Runtime is installed."
        ),
    );
    for id in waiting {
        super::emit_status(&id);
    }
}
