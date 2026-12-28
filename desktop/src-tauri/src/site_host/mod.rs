//! サイト用 WebView2（architecture.md §2.2、§4.1）。メインスレッドだけで動く。
//!
//! 状態は `Host` に集め、スレッドごとの変数に置く。WebView2 の COM は呼び出しの途中で
//! こちらのイベントハンドラを呼ぶことがあるので、**`with` で借りている間は COM を呼ばない**。
//! COM のオブジェクトは複製して借用の外へ持ち出してから呼ぶ。
//!
//! | ファイル | 役割 |
//! |---|---|
//! | `layout` | UI が測った位置から WebView の置き場所を計算する（純粋） |
//! | `container` | 見える範囲と帯の子ウィンドウ、重なり順 |
//! | `env` | 共有の環境、プロファイルの置き場所 |
//! | `view` | 1 カラム分の WebView の作成・休止・破棄とイベント |
//! | `recovery` | WebView2 のプロセスが終わったカラムの復旧 |
//! | `cover` | 再読み込みの間、前の画面を重ねておく |
//! | `context_menu`、`menu` | 右クリックからアダプタを呼び、項目を足す |
//! | `keys` | キーボード操作 |
//! | `policy` | リンクの行き先の振り分け（純粋） |

mod adapters;
mod container;
mod context_menu;
mod cookies;
mod cover;
mod env;
mod keys;
pub mod layout;
mod login_history;
mod menu;
mod navigation;
mod notify;
mod page_fetch;
mod policy;
mod polling;
mod profile;
mod recovery;
mod status;
mod view;
mod zoom;

use std::cell::RefCell;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::HWND,
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetForegroundWindow},
    },
};

use crate::adapter_bridge::COLUMNS_MOVING_SCRIPT;
use crate::ipc::{
    event, ColumnStatus, ConfirmOpen, HomeList, LayoutReport, LifecycleState, NavigateAction,
    Notice,
};
use crate::lang::tr;
use crate::lifecycle::{step, Effect, Lifecycle, LifecycleConfig, LifecycleEvent};
use crate::scheduler::{once_per_news, pinned, Announcements, Timer};
use crate::state::AppState;
use crate::tray;
use crate::workspace::{Change, Column, ColumnId, QuietHours, SetId, Settings, SiteId, Workspace};

use container::{Applied, Container};
pub(crate) use cookies::cookie_header;
pub use keys::TRACK_COMPOSING_SCRIPT;
use layout::{Placement, PxCutout, PxRect};
pub(crate) use notify::site_name;
pub(crate) use page_fetch::{run_in_page, PageFetchError, PageJob};

/// 投稿の画面を開いてから、投稿欄に文が入るまで待つ時間
const FILL_WITHIN: Duration = Duration::from_secs(20);
/// 休止と破棄の時計を進める間隔、保存していない URL を書き出す間隔
const TICK: Duration = Duration::from_secs(5);
/// 新着のバッジが出ているカラムを確かめる間隔。見たらすぐに消すため
const BADGE_TICK: Duration = Duration::from_secs(1);

pub(crate) enum EnvState {
    Idle,
    Starting,
    Ready(ICoreWebView2Environment),
}

#[derive(Clone)]
pub(crate) struct View {
    pub generation: u64,
    pub ctl: ICoreWebView2Controller,
    pub wv: ICoreWebView2,
}

pub(crate) enum Slot {
    /// WebView はない（まだ作っていない、または破棄した）
    Empty,
    /// 作っている途中。`started` が false なら環境ができるのを待っている
    Creating {
        generation: u64,
        started: bool,
    },
    Ready(View),
}

/// ページが教えてくれたこと。`column_status` に載せる
#[derive(Default, Clone)]
pub(crate) struct Page {
    /// いま開いているページ。サイトの外にいる間は、覚えてある `Column::url` と違う
    pub url: Option<String>,
    pub title: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
    pub account: Option<String>,
    pub logged_in: Option<bool>,
    /// X のホームのタブで出しているリスト
    pub home_list: Option<HomeList>,
    pub load_error: Option<String>,
    /// アダプタが数えた新着の数（`newItems()`）。自動更新も通知もオフなら 0
    pub new_items: u32,
}

pub(crate) struct Entry {
    pub column: Column,
    pub life: Lifecycle,
    pub slot: Slot,
    /// 見える範囲と重なっているか（`report_layout` の結果）
    pub on_screen: bool,
    /// 帯の中の置き場所（`report_layout` の結果）
    pub bounds: PxRect,
    pub applied_bounds: Option<PxRect>,
    pub applied_visible: bool,
    /// こちらから `Navigate` を呼んだ URL。WebView2 はこれも「利用者が起こした移動」として知らせてくるので、見分けるために覚える
    pub own_navigation: Option<String>,
    /// WebView2 が実際に休止しているか（`TrySuspend` が通った）
    pub suspended: bool,
    /// WebView を 1 度でも作ったか。まだなら「閉じた」のではなく「まだ開いていない」
    pub ever_created: bool,
    /// 書きかけの文があるか、まだ分からないか（休止する前に、最後に聞いたとき）。このときは破棄しない
    pub draft: bool,
    pub page: Page,
    /// `search` で開いた検索のページか、そこから開いた投稿を見ている。検索を繰り返さないように、自動更新を止める
    pub searched: bool,
    /// 投稿欄に文が入るのを待つ期限。過ぎても入らなければ知らせる
    pub fill_by: Option<Instant>,
    /// WebView がないまま、検索や投稿の画面を開いたときの、その前のページ。履歴がないので、「戻る」で開けるように覚える
    pub before_open: Option<String>,
    pub timer: Timer,
    pub recovery: recovery::Recovery,
    /// 再読み込みの間、上に重ねている前の画面
    pub cover: Option<cover::Cover>,
    /// 再読み込みを頼まれて、前の画面を撮っているところ。頼まれた時刻
    pub reload_asked: Option<Instant>,
    emitted: Option<ColumnStatus>,
}

impl Entry {
    fn new(column: Column) -> Self {
        Self {
            timer: Timer::for_site(column.site),
            column,
            life: Lifecycle::Discarded,
            slot: Slot::Empty,
            on_screen: false,
            bounds: PxRect::default(),
            applied_bounds: None,
            applied_visible: false,
            own_navigation: None,
            suspended: false,
            ever_created: false,
            draft: false,
            page: Page::default(),
            searched: false,
            fill_by: None,
            before_open: None,
            recovery: recovery::Recovery::default(),
            cover: None,
            reload_asked: None,
            emitted: None,
        }
    }

    pub fn view(&self) -> Option<&View> {
        match &self.slot {
            Slot::Ready(v) => Some(v),
            _ => None,
        }
    }

    /// いま開いているページ。WebView がなければ、次に開くページ
    pub fn url(&self) -> &str {
        self.page.url.as_deref().unwrap_or(&self.column.url)
    }

    fn can_go_back(&self) -> bool {
        self.page.can_go_back || self.before_open.is_some()
    }

    fn status(&self) -> ColumnStatus {
        let creating = matches!(self.slot, Slot::Creating { .. });
        // まだ開いていないカラムは、見えていれば読み込み中、見えていなければ休止中として見せる
        let (lifecycle, never_opened) = match (self.ever_created, self.life) {
            (false, Lifecycle::Discarded) => (
                if self.on_screen {
                    LifecycleState::Live
                } else {
                    LifecycleState::Suspended
                },
                true,
            ),
            (_, life) => (life.state(), false),
        };
        ColumnStatus {
            column: self.column.id.clone(),
            url: self.url().to_string(),
            title: self.page.title.clone(),
            can_go_back: self.can_go_back(),
            can_go_forward: self.page.can_go_forward,
            loading: self.page.loading || creating || (never_opened && self.on_screen),
            lifecycle,
            new_items: self.page.new_items,
            account: self.page.account.clone(),
            logged_in: self.page.logged_in,
            home_list: self.page.home_list.clone(),
            load_error: self.page.load_error.clone(),
        }
    }
}

/// 見える範囲のウィンドウの領域。帯の位置、見えている WebView の矩形、枠の UI のメニューのための穴
type Region = ((i32, i32), Vec<PxRect>, Vec<PxCutout>);

pub(crate) struct Host {
    pub app: Option<AppHandle>,
    pub main: HWND,
    pub env: EnvState,
    pub container: Option<Container>,
    container_applied: Applied,
    /// 最後に反映した、見える範囲のウィンドウの領域
    region_applied: Option<Region>,
    placement: Option<Placement>,
    /// すべてのセットのカラム
    pub entries: Vec<Entry>,
    /// 画面に出しているセット
    current_set: SetId,
    /// ウィンドウを閉じて、タスクトレイに残っている
    in_tray: bool,
    quiet_hours: QuietHours,
    /// 通知を止めている間に新着があったカラム。時間帯が終わったら、まとめて知らせる
    pub held: Vec<ColumnId>,
    announced: Announcements,
    /// WebView2 のプロファイルの操作口。プロファイルを消すときに使う（プロファイル ID が鍵）
    pub profiles: std::collections::HashMap<String, ICoreWebView2Profile>,
    pub cfg: LifecycleConfig,
    pub overlay: bool,
    /// 最後に入力先だったカラム。最小化から戻したときに入力先を戻す
    pub last_focus: Option<ColumnId>,
    /// 見えたら入力先にするカラム（`focus_column`）
    want_focus: Option<ColumnId>,
    /// 枠の UI の WebView
    shell: Option<ICoreWebView2Controller>,
    next_generation: u64,
    save_failed: bool,
}

impl Host {
    fn new() -> Self {
        Self {
            app: None,
            main: HWND::default(),
            env: EnvState::Idle,
            container: None,
            container_applied: Applied::default(),
            region_applied: None,
            placement: None,
            entries: Vec::new(),
            current_set: SetId::default(),
            in_tray: false,
            quiet_hours: QuietHours::default(),
            held: Vec::new(),
            announced: Announcements::default(),
            profiles: Default::default(),
            cfg: lifecycle_config(&Settings::default()),
            overlay: false,
            last_focus: None,
            want_focus: None,
            shell: None,
            next_generation: 0,
            save_failed: false,
        }
    }

    pub fn focused(&mut self, id: &ColumnId) {
        self.last_focus = Some(id.clone());
        self.want_focus = None;
    }

    pub fn entry(&self, id: &ColumnId) -> Option<&Entry> {
        self.entries.iter().find(|e| &e.column.id == id)
    }

    pub fn entry_mut(&mut self, id: &ColumnId) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| &e.column.id == id)
    }

    /// タスクトレイに残っていて、しばらく見ていない、一覧の新着を数えるカラムか。
    /// 読んでいる途中でも一覧を読み込み直す。そうしないと、更新が見送られ続けて新着を数えられない
    pub fn is_away(&self, id: &ColumnId) -> bool {
        self.in_tray
            && self.entry(id).is_some_and(|e| {
                e.column.notify
                    && !e.column.site.counts_own_unread()
                    && matches!(e.life, Lifecycle::Hidden { since } if since.elapsed() >= self.cfg.suspend_after)
            })
    }

    /// 今のセットのカラムか。ウィンドウを閉じている間は、どのセットも出していないものとして扱う
    pub fn in_open_set(&self, id: &ColumnId) -> bool {
        !self.in_tray
            && self
                .entry(id)
                .is_some_and(|e| e.column.set == self.current_set)
    }

    pub fn is_quiet(&self) -> bool {
        self.quiet_hours.contains(notify::minutes_now())
    }

    pub fn env_ready(&self) -> Option<ICoreWebView2Environment> {
        match &self.env {
            EnvState::Ready(e) => Some(e.clone()),
            _ => None,
        }
    }

    /// 環境ができるのを待っていたカラムを、作り始めた印を付けて返す
    pub fn waiting_for_env(&mut self) -> Vec<(ColumnId, u64)> {
        self.entries
            .iter_mut()
            .filter_map(|e| match &mut e.slot {
                Slot::Creating {
                    generation,
                    started,
                } if !*started => {
                    *started = true;
                    Some((e.column.id.clone(), *generation))
                }
                _ => None,
            })
            .collect()
    }

    /// 環境を作れなかったとき、待っていたカラムを空に戻す
    pub fn take_waiting_for_env(&mut self) -> Vec<ColumnId> {
        self.entries
            .iter_mut()
            .filter(|e| matches!(e.slot, Slot::Creating { started: false, .. }))
            .map(|e| {
                e.slot = Slot::Empty;
                e.page.loading = false;
                e.page.load_error = Some("CreateFailed".into());
                e.column.id.clone()
            })
            .collect()
    }

    fn generation(&mut self) -> u64 {
        self.next_generation += 1;
        self.next_generation
    }
}

thread_local! {
    static HOST: RefCell<Host> = RefCell::new(Host::new());
}

pub(crate) fn with<R>(f: impl FnOnce(&mut Host) -> R) -> R {
    HOST.with(|h| f(&mut h.borrow_mut()))
}

pub(crate) fn app() -> Option<AppHandle> {
    with(|h| h.app.clone())
}

fn lifecycle_config(s: &Settings) -> LifecycleConfig {
    LifecycleConfig {
        suspend_after: Duration::from_secs(s.suspend_after_secs.into()),
        discard_after: Duration::from_secs(s.discard_after_secs.into()),
    }
}

pub(crate) fn notice(column: Option<ColumnId>, message: String) {
    if let Some(app) = app() {
        let _ = app.emit(
            event::NOTICE,
            Notice {
                column,
                message,
                failed: false,
            },
        );
    }
}

/// カラムに結果を知らせる。`failed` は、閉じるまで出す
pub fn notify_result(id: &ColumnId, message: &str, failed: bool) {
    if let Some(app) = app() {
        let notice = Notice {
            column: Some(id.clone()),
            message: message.into(),
            failed,
        };
        let _ = app.emit(event::NOTICE, notice);
    }
}

/// 状態が変わっていれば `column_status` を送る
pub(crate) fn emit_status(id: &ColumnId) {
    let sent = with(|h| {
        let app = h.app.clone()?;
        let e = h.entry_mut(id)?;
        let s = e.status();
        if e.emitted.as_ref() == Some(&s) {
            return None;
        }
        e.emitted = Some(s.clone());
        Some((app, s))
    });
    if let Some((app, s)) = sent {
        let _ = app.emit(event::COLUMN_STATUS, s);
    }
}

fn ids() -> Vec<ColumnId> {
    with(|h| h.entries.iter().map(|e| e.column.id.clone()).collect())
}

// ---------------------------------------------------------------- 起動と UI からの入口

/// 起動時に 1 度だけ。`main` は枠のウィンドウ
pub fn init(app: &AppHandle, main: HWND, ws: &Workspace) {
    with(|h| {
        h.app = Some(app.clone());
        h.main = main;
        h.cfg = lifecycle_config(&ws.settings);
        h.quiet_hours = ws.settings.quiet_hours;
        h.current_set = ws.current_set.clone();
        h.entries = ws.columns.iter().cloned().map(Entry::new).collect();
    });
    let app = app.clone();
    std::thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            std::thread::sleep(BADGE_TICK);
            let full = last.elapsed() >= TICK;
            if full {
                last = Instant::now();
            }
            let job = move || {
                cover::reload_overdue();
                polling::save_liked();
                polling::check_filled();
                if full {
                    tick()
                } else {
                    polling::recheck_badges()
                }
                if let Some(app) = self::app() {
                    tray::show_news(&app, has_news());
                }
            };
            if app.run_on_main_thread(job).is_err() {
                break; // アプリが終わった
            }
        }
    });
}

/// `apply` が返した変更をサイト用 WebView に反映する
pub fn apply_changes(changes: &[Change]) {
    for change in changes {
        match change {
            Change::ColumnAdded { column, .. } => {
                with(|h| h.entries.push(Entry::new(column.clone())));
                emit_status(&column.id);
            }
            Change::ColumnRemoved { id } => {
                view::destroy(id);
                with(|h| {
                    h.entries.retain(|e| &e.column.id != id);
                    if h.last_focus.as_ref() == Some(id) {
                        h.last_focus = None;
                    }
                });
            }
            Change::ColumnUpdated { column } => {
                with(|h| {
                    if let Some(e) = h.entry_mut(&column.id) {
                        e.column = column.clone();
                    }
                });
                zoom::apply_zoom(&column.id);
            }
            Change::ProfileRemoved { id } => profile::delete_profile(&id.0),
            Change::ProfileAdded { profile } => profile::purge_stale_profile_dir(&profile.id.0),
            Change::SettingsUpdated { settings } => with(|h| {
                h.cfg = lifecycle_config(settings);
                h.quiet_hours = settings.quiet_hours;
                // 設定を変えて止めるのをやめたときは、画面を見ているので知らせない
                if !h.is_quiet() {
                    h.held.clear();
                }
            }),
            Change::SetsUpdated { current } => {
                // 空のセットに切り替えると、枠の UI は位置を知らせてこない。ここで隠す
                let hidden = with(|h| {
                    h.current_set = current.clone();
                    let others = h.entries.iter_mut().filter(|e| &e.column.set != current);
                    others
                        .map(|e| {
                            e.on_screen = false;
                            e.column.id.clone()
                        })
                        .collect::<Vec<_>>()
                });
                let now = Instant::now();
                for id in hidden {
                    drive(&id, LifecycleEvent::Hidden(now));
                }
            }
            Change::ColumnMoved { .. } | Change::ProfileRenamed { .. } => {}
        }
    }
}

/// 見える範囲の子ウィンドウと帯を作る（まだなければ）
pub(crate) fn ensure_container() -> Option<Container> {
    if let Some(c) = with(|h| h.container) {
        return Some(c);
    }
    let main = with(|h| h.main);
    match Container::create(main) {
        Ok(c) => {
            with(|h| h.container = Some(c));
            Some(c)
        }
        Err(e) => {
            notice(
                None,
                tr!(
                    "サイトの表示領域を作成できませんでした（{e}）",
                    "Couldn’t create the area for showing sites ({e})"
                ),
            );
            None
        }
    }
}

fn dpi_scale(main: HWND) -> f64 {
    match unsafe { GetDpiForWindow(main) } {
        0 => 1.0,
        dpi => f64::from(dpi) / 96.0,
    }
}

/// UI が測ったカラムの位置を受けて、WebView を置き直す。横スクロールのたびに呼ばれる
pub fn report_layout(report: LayoutReport) {
    let Some(container) = ensure_container() else {
        return;
    };
    let placement = layout::place(&report, dpi_scale(with(|h| h.main)));
    with(|h| h.placement = Some(placement));
    apply_container(container);
    place_columns();
}

/// ウィンドウを閉じてタスクトレイに残した（`true`）か、また開いた
pub fn set_in_tray(in_tray: bool) {
    if with(|h| std::mem::replace(&mut h.in_tray, in_tray)) != in_tray {
        place_columns();
    }
}

/// バッジの付いたカラムがあるか
fn has_news() -> bool {
    with(|h| h.entries.iter().any(|e| e.page.new_items > 0))
}

/// 枠の UI が最後に知らせた位置に、カラムを出し入れする
fn place_columns() {
    let now = Instant::now();
    let on_screen = with(|h| {
        let Some(placement) = &h.placement else {
            return vec![];
        };
        for e in &mut h.entries {
            let p = placement.column(&e.column.id);
            // セットを切り替える前に枠の UI が送った位置が、切り替えたあとに届くことがある
            e.on_screen =
                !h.in_tray && e.column.set == h.current_set && p.is_some_and(|c| c.visible);
            if let Some(c) = p {
                e.bounds = c.bounds;
            }
        }
        h.entries
            .iter()
            .map(|e| (e.column.id.clone(), e.on_screen))
            .collect::<Vec<_>>()
    });
    for (id, visible) in on_screen {
        drive(
            &id,
            if visible {
                LifecycleEvent::Shown
            } else {
                LifecycleEvent::Hidden(now)
            },
        );
    }
    reconcile_all();
}

fn apply_container(container: Container) {
    let (placement, overlay, mut applied) =
        with(|h| (h.placement.clone(), h.overlay, h.container_applied));
    if let Some(p) = placement {
        container.apply(&p, overlay, &mut applied);
        with(|h| h.container_applied = applied);
    }
}

/// ダイアログなど、サイトの上に重ねて描くものの開閉。開いている間はサイト用の WebView を隠す（architecture.md §2.4）
pub fn set_overlay(open: bool) {
    with(|h| h.overlay = open);
    if let Some(c) = with(|h| h.container) {
        apply_container(c);
    }
    reconcile_all();
}

/// そのサイトのカラム。今のセットになければ、ほかのセットから探す
pub fn columns_of(site: SiteId) -> Vec<ColumnId> {
    with(|h| {
        let mine = h.entries.iter().filter(|e| e.column.site == site);
        let (here, elsewhere): (Vec<_>, Vec<_>) = mine.partition(|e| e.column.set == h.current_set);
        let found = if here.is_empty() { elsewhere } else { here };
        found.into_iter().map(|e| e.column.id.clone()).collect()
    })
}

/// カラムのサイト。カラムがなければ `None`
pub fn site_of(id: &ColumnId) -> Option<SiteId> {
    with(|h| h.entry(id).map(|e| e.column.site))
}

/// カラムで `url` を開く。書きかけの文があれば開かずに、`confirm_open` で利用者に確かめる
pub fn open_link(id: &ColumnId, url: String) {
    let column = id.clone();
    open_checked(id, NavigateAction::Open { url }, move || {
        if let Some(app) = app() {
            let _ = app.emit(event::FOCUS_COLUMN, column);
        }
    });
}

/// カラムで、サイトの検索のページを開く。書きかけの文があれば `open_link` と同じように確かめる
pub fn search(ids: &[ColumnId], query: &str) {
    for id in ids {
        let query = query.to_owned();
        open_checked(id, NavigateAction::Search { query }, || {});
    }
    place_columns(); // 画面の外で開いたカラムも、見えていないものとして休止の時計を進める
}

/// カラムで、文を投稿欄に入れて投稿の画面を開く。書きかけの文があれば `open_link` と同じように確かめる
pub fn compose(ids: &[ColumnId], text: &str) {
    for id in ids {
        let text = text.to_owned();
        open_checked(id, NavigateAction::Compose { text }, || {});
    }
    place_columns();
}

fn open_checked(id: &ColumnId, action: NavigateAction, opened: impl FnOnce() + 'static) {
    let column = id.clone();
    ask_draft(id, move |draft| {
        if !draft {
            navigate(&column, action);
            opened();
        } else if let Some(app) = app() {
            let _ = app.emit(event::CONFIRM_OPEN, ConfirmOpen { column, action });
        }
    });
}

/// 再読み込みする。書きかけの文があればせずに、`confirm_reload` で利用者に確かめる（キーは押し間違えやすいため）
pub fn reload_checked(id: &ColumnId) {
    let column = id.clone();
    ask_draft(id, move |draft| {
        if !draft {
            navigate(&column, NavigateAction::Reload);
        } else if let Some(app) = app() {
            let _ = app.emit(event::CONFIRM_RELOAD, column);
        }
    });
}

/// カラムに書きかけの文があるかを聞く。WebView がなければ、ない
fn ask_draft(id: &ColumnId, done: impl FnOnce(bool) + 'static) {
    let (wv, known) = with(|h| {
        let e = h.entry(id);
        (
            e.and_then(|e| e.view().map(|v| v.wv.clone())),
            e.is_some_and(|e| e.suspended && e.draft),
        )
    });
    view::resume(id); // 休止中のページは答えられない
    match wv {
        Some(wv) => polling::check_draft(&wv, move |draft| done(draft || known)),
        None => done(false),
    }
}

/// 書きかけの文があるかを、開いているカラムすべてに聞く。答えは 1 カラムにつき 1 つ届く
pub fn ask_drafts(answers: &Sender<bool>) {
    for id in ids() {
        view::resume(&id); // 休止中のページは答えられない
        let wv = with(|h| h.entry(&id).and_then(|e| e.view().map(|v| v.wv.clone())));
        if let Some(wv) = wv {
            let answers = answers.clone();
            polling::check_draft(&wv, move |draft| {
                let _ = answers.send(draft);
            });
        }
    }
}

pub fn navigate(id: &ColumnId, action: NavigateAction) {
    let ready = with(|h| h.entry(id).and_then(|e| e.view().cloned()));
    match (action.clone(), ready) {
        (NavigateAction::Back, ready) => go_back(id, ready),
        (NavigateAction::Forward, Some(v)) => unsafe {
            let _ = v.wv.GoForward();
        },
        (NavigateAction::Reload, Some(v)) => cover::reload(id, v.generation, &v.wv),
        (NavigateAction::Search { .. } | NavigateAction::Compose { .. }, ready) => {
            let url = with(|h| {
                let e = h.entry_mut(id)?;
                let site = e.column.site;
                let url = match &action {
                    NavigateAction::Compose { text } => site.compose_url(text),
                    NavigateAction::Search { query } => site.search_url(query),
                    _ => None,
                }?;
                let again = e.before_open.is_some()
                    && (site.is_search_page(e.url()) || site.is_compose_page(e.url()));
                if ready.is_none() && !again {
                    e.before_open = Some(e.url().to_owned());
                }
                e.searched = matches!(action, NavigateAction::Search { .. });
                e.fill_by = (!e.searched).then(|| Instant::now() + FILL_WITHIN);
                e.page.url = Some(url.clone()); // 移動が始まるまでの間に、検索から離れたと見間違えないように
                Some(url)
            });
            if let Some(url) = url {
                navigate(id, NavigateAction::Open { url });
            }
        }
        (NavigateAction::Open { url }, ready) => {
            let Some(url) = policy::openable(&url) else {
                notice(
                    Some(id.clone()),
                    tr("開けない URL です", "This URL can’t be opened").into(),
                );
                return;
            };
            let compose = site_of(id).is_some_and(|s| s.is_compose_page(url.as_str()));
            if !compose {
                navigation::remember_url(id, url.as_str());
            } else if ready.is_none() {
                with(|h| {
                    if let Some(e) = h.entry_mut(id) {
                        e.column.url = url.to_string(); // 保存はしない（`policy::remembered`）
                    }
                });
            }
            match ready {
                Some(v) => navigation::go(id, &v, url.as_str()),
                None => reopen(id),
            }
        }
        // WebView がないカラム：開き直す
        (NavigateAction::Reload, None) => reopen(id),
        (NavigateAction::Forward, None) => {}
    }
}

fn go_back(id: &ColumnId, ready: Option<View>) {
    let before = with(|h| {
        h.entry_mut(id)
            .filter(|e| !e.page.can_go_back)
            .and_then(|e| e.before_open.take())
    });
    match (before, ready) {
        (Some(url), _) => navigate(id, NavigateAction::Open { url }),
        (None, Some(v)) => unsafe {
            let _ = v.wv.GoBack();
        },
        (None, None) => {}
    }
}

/// WebView がないカラムを開き直す。破棄したカラムは `Shown` で作り直され、
/// 作るのに失敗したカラム（状態は見えているまま）は作り直しを直接頼む
fn reopen(id: &ColumnId) {
    drive(id, LifecycleEvent::Shown);
    view::create(id);
    emit_status(id);
}

/// サイトの上の横スクロールで、カラムの列を動かす。ポインタの下に来るほかのカラムにも、動いている途中だと知らせる
fn scroll_columns(id: &ColumnId, generation: u64, dx: f64) {
    let job = with(|h| {
        let from = h.entry(id)?;
        if !from.applied_visible || from.view()?.generation != generation {
            return None;
        }
        // ページの CSS ピクセルは、カラムの拡大率の分だけ枠の UI と違う
        let dx = dx * f64::from(from.column.zoom_percent) / 100.0;
        let others: Vec<_> = h
            .entries
            .iter()
            .filter(|e| e.applied_visible && &e.column.id != id)
            .filter_map(|e| e.view().map(|v| v.wv.clone()))
            .collect();
        Some((h.app.clone()?, dx, others))
    });
    let Some((app, dx, others)) = job else { return };
    let _ = app.emit(event::SCROLL_COLUMNS, dx);
    for wv in others {
        unsafe {
            let _ = wv.ExecuteScript(&HSTRING::from(COLUMNS_MOVING_SCRIPT), None);
        }
    }
}

/// 枠の UI がクリックされた。最小化から戻したときに、サイトへ入力先を戻さない
pub fn shell_clicked() {
    with(|h| {
        h.last_focus = None;
        h.want_focus = None;
    });
    // メニューを開いたとき、前のタブのリストを出さない
    for id in ids() {
        polling::poll_page_status(&id);
    }
}

fn column_focused(app: &AppHandle, id: &ColumnId) {
    let _ = app.emit(event::COLUMN_FOCUSED, id);
}

/// 枠の UI の WebView を受け取り、キーを受け始める
pub fn adopt_shell(ctl: ICoreWebView2Controller) {
    if let Err(e) = keys::listen(&ctl) {
        notice(
            None,
            tr!(
                "キーボードショートカットを使えません（{e}）",
                "Keyboard shortcuts aren’t available ({e})"
            ),
        );
    }
    with(|h| h.shell = Some(ctl));
}

pub fn focus_shell() {
    shell_clicked();
    if let Some(ctl) = with(|h| h.shell.clone()) {
        move_focus(&ctl);
    }
}

/// カラムを入力先にする。まだ見えていなければ、見えるまで枠の UI に置いておく（隠れた WebView に残ると、キーが届かない）
pub fn focus_column(id: &ColumnId) {
    let visible = with(|h| {
        let e = h.entry(id).filter(|e| e.applied_visible)?;
        e.view().map(|v| v.ctl.clone())
    });
    match visible {
        Some(ctl) => move_focus(&ctl),
        None => {
            focus_shell();
            with(|h| h.want_focus = Some(id.clone()));
        }
    }
}

/// 入力先のカラムが隠れる前に、枠の UI へ移す。また見えたら戻す。
/// ウィンドウが前面にないときは触らない（戻ってきたときに `window_focused` が決める）
fn leave_hidden(id: &ColumnId) {
    let (focused, main) = with(|h| (h.last_focus.as_ref() == Some(id), h.main));
    if focused && unsafe { GetForegroundWindow() } == main {
        focus_shell();
        with(|h| h.want_focus = Some(id.clone()));
    }
}

fn move_focus(ctl: &ICoreWebView2Controller) {
    unsafe {
        let _ = ctl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    }
}

/// ウィンドウが前面に来た。wry は入力先を枠の UI に移すので、直前に入力先だったカラムへ戻す（architecture.md §2.2.1）
pub fn listen_for_notification_clicks(app: &AppHandle) {
    notify::listen_for_clicks(app);
}

pub fn window_focused() {
    let target = with(|h| {
        let id = h.last_focus.clone()?;
        let e = h.entry(&id)?;
        if !e.applied_visible {
            return None;
        }
        e.view().map(|v| v.ctl.clone())
    });
    if let Some(ctl) = target {
        move_focus(&ctl);
    }
}

/// ウィンドウが動いた。ポップアップ（選択肢の一覧など）が正しい場所に出るよう、WebView に知らせる
pub fn window_moved() {
    let ctls: Vec<_> = with(|h| {
        h.entries
            .iter()
            .filter_map(|e| e.view().map(|v| v.ctl.clone()))
            .collect()
    });
    for ctl in ctls {
        unsafe {
            let _ = ctl.NotifyParentWindowPositionChanged();
        }
    }
}

/// 定期処理：休止と破棄の時計を進める、ページの状態を聞く、保存していない URL を書き出す
pub fn tick() {
    let now = Instant::now();
    for id in ids() {
        drive(&id, LifecycleEvent::Tick(now));
        polling::poll_page_status(&id);
        polling::run_scheduler(&id);
    }
    tell_held();
    if let Some(app) = app() {
        let failed = app.state::<AppState>().flush().err();
        let first = with(|h| failed.is_some() && !std::mem::replace(&mut h.save_failed, true));
        if first {
            notice(
                None,
                tr("設定を保存できませんでした", "Couldn’t save your settings").into(),
            );
        } else if failed.is_none() {
            with(|h| h.save_failed = false);
        }
    }
}

/// 通知を止める時間帯が終わっていれば、その間の新着のうち、まだ見ていないものを 1 つの通知で知らせる
fn tell_held() {
    let unseen = with(|h| {
        if h.is_quiet() {
            return vec![];
        }
        let held = std::mem::take(&mut h.held);
        held.iter()
            .filter_map(|id| h.entry(id))
            .filter(|e| e.column.notify && e.page.new_items > 0)
            .map(|e| (e.column.clone(), e.page.new_items))
            .collect::<Vec<_>>()
    });
    let unseen: Vec<_> = once_per_news(unseen)
        .into_iter()
        .map(|(c, count)| (c.id, count))
        .collect();
    if let Some(app) = app() {
        notify::show_held(&app, &unseen);
    }
}

// ---------------------------------------------------------------- 休止と破棄

/// 休止と破棄の状態遷移（`lifecycle::step`）に出来事を渡して、出た効果を実行する
pub(crate) fn drive(id: &ColumnId, ev: LifecycleEvent) {
    let effects = with(|h| {
        let mut cfg = h.cfg;
        let in_open_set = h.in_open_set(id);
        let e = h.entry_mut(id)?;
        // 隠れる直前に打った文はまだ聞けていないので、次に聞くまでは、あるものとして扱う
        if matches!(
            (e.life, ev),
            (Lifecycle::Visible, LifecycleEvent::Hidden(_))
        ) {
            e.draft = true;
        }
        if e.draft {
            cfg.discard_after = Duration::MAX; // 休止はしても、書きかけの文を消さない
        }
        let (next, effects) = step(&e.life, pinned(&e.column, in_open_set), ev, &cfg);
        e.life = next;
        Some(effects)
    })
    .unwrap_or_default();
    for fx in effects {
        match fx {
            Effect::Suspend => view::suspend(id),
            Effect::Resume => view::resume(id),
            Effect::Destroy => view::destroy(id),
            Effect::Recreate => view::create(id),
        }
    }
    reconcile(id);
    emit_status(id);
}

/// WebView の位置と見えるかどうかを、いまの状態に合わせる
pub(crate) fn reconcile(id: &ColumnId) {
    reconcile_view(id);
    refresh_region();
}

fn reconcile_view(id: &ColumnId) {
    let job = with(|h| {
        let overlay = h.overlay;
        let e = h.entry_mut(id)?;
        let ctl = e.view()?.ctl.clone();
        // 読み込みに失敗している間は隠して、枠の UI の失敗の表示（再試行ボタン）を見せる
        let visible = e.on_screen
            && !overlay
            && matches!(e.life, Lifecycle::Visible)
            && !e.suspended
            && e.page.load_error.is_none();
        let bounds = (e.on_screen && e.applied_bounds != Some(e.bounds)).then_some(e.bounds);
        if bounds.is_some() {
            e.applied_bounds = bounds;
        }
        let vis = (visible != e.applied_visible).then_some(visible);
        if let Some(v) = vis {
            e.applied_visible = v;
        }
        Some((ctl, bounds, vis))
    });
    let Some((ctl, bounds, vis)) = job else {
        return;
    };
    if bounds.is_some() || vis.is_some() {
        cover::lift(id);
    }
    if vis == Some(false) {
        leave_hidden(id);
    }
    unsafe {
        if let Some(b) = bounds {
            let _ = ctl.SetBounds(windows::Win32::Foundation::RECT {
                left: b.left,
                top: b.top,
                right: b.right,
                bottom: b.bottom,
            });
        }
        if let Some(v) = vis {
            let _ = ctl.SetIsVisible(v);
        }
    }
    if vis == Some(true) && with(|h| h.want_focus.as_ref() == Some(id)) {
        move_focus(&ctl);
    }
}

/// 見える範囲のウィンドウの領域を、いま見えている WebView に合わせる（変わったときだけ反映する）
fn refresh_region() {
    let job = with(|h| {
        let container = h.container?;
        let placement = h.placement.as_ref()?;
        let rects: Vec<PxRect> = h
            .entries
            .iter()
            .filter(|e| e.applied_visible)
            .filter_map(|e| placement.column(&e.column.id).map(|c| c.bounds))
            .collect();
        let next = (placement.strip_pos, rects, placement.cutouts.clone());
        if h.region_applied.as_ref() == Some(&next) {
            return None;
        }
        h.region_applied = Some(next.clone());
        Some((container, next))
    });
    if let Some((container, (strip_pos, rects, cutouts))) = job {
        container.set_region(strip_pos, &rects, &cutouts);
    }
}

fn reconcile_all() {
    for id in ids() {
        reconcile_view(&id);
    }
    refresh_region();
}
