//! プロファイルのログイン情報を消す。

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile8;
use windows::core::Interface;

use crate::lang::tr;

use super::{env, notice, with};

/// プロファイルのログイン情報（Cookie など）を消す（architecture.md §4.7）。
/// そのプロファイルを使うカラムは、先に閉じてある
pub(super) fn delete_profile(profile_id: &str) {
    let profile = with(|h| h.profiles.remove(profile_id));
    let deleted = match profile {
        Some(p) => unsafe {
            p.cast::<ICoreWebView2Profile8>()
                .and_then(|p| p.Delete())
                .is_ok()
        },
        None => false,
    };
    if !deleted {
        // WebView を 1 度も作っていないプロファイルは、フォルダを直接消す
        if let Some(dir) = env::profile_dir(profile_id) {
            if dir.exists() && std::fs::remove_dir_all(&dir).is_err() {
                notice(
                    None,
                    tr(
                        "プロファイルのログイン情報を削除できませんでした",
                        "Couldn’t delete the profile’s login data",
                    )
                    .into(),
                );
            }
        }
    }
}

/// 新しいプロファイルを作る前に、同じ名前の古いフォルダ（削除し損ねたログイン情報）を消す
pub(super) fn purge_stale_profile_dir(profile_id: &str) {
    if let Some(dir) = env::profile_dir(profile_id) {
        if dir.exists() && std::fs::remove_dir_all(&dir).is_err() {
            notice(
                None,
                tr(
                    "古いログイン情報を削除できませんでした",
                    "Couldn’t delete old login data",
                )
                .into(),
            );
        }
    }
}
