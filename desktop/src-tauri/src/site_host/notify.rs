//! 新着の通知。見出しの組み立てと、通知を押したときにそのカラムを前に出す処理。

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::ipc::event;
use crate::lang::{plural, tr};
use crate::state::AppState;
use crate::tray;
use crate::workspace::{ColumnId, SiteId, Workspace};

/// 押されたときに開くカラムを覚えておく通知の数
const KEEP: usize = 32;

static SHOWN: Mutex<VecDeque<(i32, ColumnId)>> = Mutex::new(VecDeque::new());

pub(crate) fn site_name(site: SiteId) -> &'static str {
    match site {
        SiteId::X => "X",
        SiteId::Bluesky => "Bluesky",
        SiteId::Pommu => "Pommu",
        SiteId::Chiact => "Chiact",
        SiteId::Mixi2 => "mixi2",
        SiteId::Crepu => tr("くるっぷ", "Crepu"),
        SiteId::MisskeyIo => "Misskey.io",
        SiteId::Threads => "Threads",
        SiteId::Web => "Web",
    }
}

fn count_label(site: SiteId, count: u32) -> String {
    if site.counts_own_unread() {
        let unread = plural(count as usize, "unread notification");
        tr!("通知 {count} 件", "{unread}")
    } else {
        tr!("新着 {count} 件", "{count} new")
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
        let column = performed.notification().and_then(|n| recall(n.id()));
        // ここは通知ごとのスレッド。`site_host` はメインスレッドだけで動く
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            tray::open_window(&app);
            if let Some(column) = column {
                let _ = app.emit(event::FOCUS_COLUMN, column);
            }
        });
    });
}

/// 今の時刻。0:00 からの分
pub(crate) fn minutes_now() -> u32 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    u32::from(t.wHour) * 60 + u32::from(t.wMinute)
}

/// 見出しと、新着の数。カラムがもうなければ `None`
fn describe(ws: &Workspace, column: &ColumnId, count: u32) -> Option<(String, String)> {
    let c = ws.columns.iter().find(|c| &c.id == column)?;
    let profile = ws.profiles.iter().find(|p| p.id == c.profile);
    Some((
        headline(c.site, profile.map(|p| p.name.as_str())),
        count_label(c.site, count),
    ))
}

pub(crate) fn show(app: &AppHandle, column: &ColumnId, count: u32) {
    let ws = app.state::<AppState>().snapshot();
    if let Some((title, body)) = describe(&ws, column, count) {
        send(app, Some(column), title, body);
    }
}

/// まとめた通知に並べるカラムの数。Windows の通知に出るのは 4 行まで
const HELD_LINES: usize = 3;

/// 通知を止めていた間の新着。カラムが 1 つなら、ふつうの通知と同じにする
pub(crate) fn show_held(app: &AppHandle, unseen: &[(ColumnId, u32)]) {
    match unseen {
        [] => {}
        [(column, count)] => show(app, column, *count),
        many => {
            let ws = app.state::<AppState>().snapshot();
            send(
                app,
                None,
                tr("通知を止めていた間の新着", "New during quiet hours").into(),
                held_body(&ws, many),
            );
        }
    }
}

fn held_body(ws: &Workspace, unseen: &[(ColumnId, u32)]) -> String {
    let mut lines: Vec<String> = unseen
        .iter()
        .take(HELD_LINES)
        .filter_map(|(id, count)| describe(ws, id, *count))
        .map(|(title, count)| tr!("{title}：{count}", "{title}: {count}"))
        .collect();
    if unseen.len() > HELD_LINES {
        let more = unseen.len() - HELD_LINES;
        lines.push(tr!("ほか {more} カラム", "and {more} more"));
    }
    lines.join("\n")
}

/// `column` は、押したときに見せるカラム
fn send(app: &AppHandle, column: Option<&ColumnId>, title: String, body: String) {
    // 通知の ID は押されたときに通知を見分けるために使う。i32 に収まる範囲で回す
    static NEXT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) & 0x7fff_ffff;
    if let Some(column) = column {
        remember(id, column.clone());
    }
    // 動作確認では、OS の通知の設定に関係なく、出したものが分かるように
    #[cfg(debug_assertions)]
    println!("通知：{title}／{}", body.replace('\n', "／"));
    let _ = app
        .notification()
        .builder()
        .id(id)
        .title(title)
        .body(body)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_news_fits_in_one_notification() {
        let ws: Workspace = serde_json::from_str(include_str!(
            "../../../../adapters/fixtures/ipc/workspace.json"
        ))
        .unwrap();
        let of = |id: &str, n| (ColumnId(id.into()), n);
        assert_eq!(
            held_body(&ws, &[of("c1", 3), of("c2", 5)]),
            "X X 本アカ：通知 3 件\nPommu Pommu：新着 5 件"
        );
        let many = [
            of("c1", 1),
            of("c1", 1),
            of("c1", 1),
            of("c1", 1),
            of("c1", 1),
        ];
        assert!(held_body(&ws, &many).ends_with("\nほか 2 カラム"));
    }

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
