//! 新着の通知。見出しの組み立てと、通知を押したときにそのカラムを前に出す処理。

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::ipc::event;
use crate::state::AppState;
use crate::tray;
use crate::workspace::{ColumnId, SiteId};

/// 押されたときに開くカラムを覚えておく通知の数
const KEEP: usize = 32;

static SHOWN: Mutex<VecDeque<(i32, ColumnId)>> = Mutex::new(VecDeque::new());

fn site_name(site: SiteId) -> &'static str {
    match site {
        SiteId::X => "X",
        SiteId::Bluesky => "Bluesky",
        SiteId::Pommu => "Pommu",
        SiteId::Chiact => "Chiact",
        SiteId::Mixi2 => "mixi2",
        SiteId::Crepu => "くるっぷ",
        SiteId::Web => "Web",
    }
}

/// 数えているもの
fn count_label(site: SiteId) -> &'static str {
    if site.counts_own_unread() {
        "通知"
    } else {
        "新着"
    }
}

/// 通知の見出し。同じサイトのカラムが複数あっても見分けられるよう、プロファイル名を添える
pub(crate) fn headline(site: SiteId, profile: Option<&str>) -> String {
    match profile.map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => format!("{} {p}", site_name(site)),
        None => site_name(site).to_owned(),
    }
}

fn remember(id: i32, column: ColumnId) {
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    shown.push_back((id, column));
    while shown.len() > KEEP {
        shown.pop_front();
    }
}

fn recall(id: i32) -> Option<ColumnId> {
    let shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    shown
        .iter()
        .rev()
        .find(|(i, _)| *i == id)
        .map(|(_, c)| c.clone())
}

/// 通知を押したら、ウィンドウを前に出してそのカラムまでスクロールさせる。起動時に 1 度だけ呼ぶ
pub(crate) fn listen_for_clicks(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.notification().on_action(move |performed| {
        if performed.action_id() != "tap" {
            return;
        }
        let Some(column) = performed.notification().and_then(|n| recall(n.id())) else {
            return;
        };
        // ここは通知ごとのスレッド。`site_host` はメインスレッドだけで動く
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            tray::open_window(&app);
            let _ = app.emit(event::FOCUS_COLUMN, column);
        });
    });
}

pub(crate) fn show(app: &AppHandle, column: &ColumnId, site: SiteId, count: u32) {
    let ws = app.state::<AppState>().snapshot();
    let profile = ws
        .columns
        .iter()
        .find(|c| &c.id == column)
        .and_then(|c| ws.profiles.iter().find(|p| p.id == c.profile))
        .map(|p| p.name.as_str());
    // 通知の ID は押されたときに通知を見分けるために使う。i32 に収まる範囲で回す
    static NEXT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) & 0x7fff_ffff;
    remember(id, column.clone());
    let _ = app
        .notification()
        .builder()
        .id(id)
        .title(headline(site, profile))
        .body(format!("{} {count} 件", count_label(site)))
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headline_adds_the_profile_name() {
        assert_eq!(headline(SiteId::X, Some("趣味アカ")), "X 趣味アカ");
        assert_eq!(headline(SiteId::Pommu, Some("  メイン ")), "Pommu メイン");
    }

    #[test]
    fn headline_is_the_site_name_without_a_profile() {
        assert_eq!(headline(SiteId::Chiact, None), "Chiact");
        assert_eq!(headline(SiteId::X, Some("  ")), "X");
    }

    #[test]
    fn a_click_finds_the_column_of_its_notification() {
        remember(900_001, ColumnId("a".into()));
        remember(900_002, ColumnId("b".into()));
        assert_eq!(recall(900_002), Some(ColumnId("b".into())));
        assert_eq!(recall(900_003), None);
    }
}
