//! 自動更新と新着確認のタイマー（architecture.md §4.1、§4.4。要件 F6）。
//! 時計も WebView も読まない純粋な処理だけを置く。呼び出しは `site_host` がする。
//!
//! - 自動更新：カラムが開いているページに対してだけ行う。ユーザーが開いていないページは巡回しない（F6-2）
//! - 新着確認：自動更新か通知がオンのカラムで、一定間隔でアダプタの `newItems()` を呼ぶ
//! - 通知：新着の数が前回より増えたときだけ（初回の読み取りは基準にするだけ）

use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crate::workspace::{Column, ColumnId, ProfileId, SiteId};

/// 更新の番をこれだけ見ていなければ、止まっていたとみなす（ほかのセットを出していた、PC が眠っていたなど）
const PAUSED: Duration = Duration::from_secs(30);
/// 止まっている間に番が過ぎたカラムを、動き出してからこの時間の中に散らす
const CATCH_UP_MS: u32 = 60_000;

/// カラムごとの更新のズレ（間隔に対する千分率）。起動するたびに乱数で決めた所から、黄金比で進める。
/// 1 つずつ乱数にすると、たまたま重なったカラムが、間隔が同じなのでずっと重なり続ける
fn next_phase() -> u32 {
    static START: LazyLock<u32> =
        LazyLock::new(|| (RandomState::new().build_hasher().finish() % 1000) as u32);
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed) % 1000;
    (*START + n * 618) % 1000
}

/// 新着を確かめる間隔
pub const CHECK_EVERY: Duration = Duration::from_secs(10);

/// 動かし続けるので、休止も破棄もしないカラム（`lifecycle::step` の `pinned`）。
/// 通知がオンのカラムは、別のセットを出していても続ける。気づかないうちに通知が止まらないように。
/// 自動更新だけのカラムは、別のセットを出している間と、ウィンドウを閉じている間は止める。誰も見ていないページのために通信しない
pub fn pinned(c: &Column, in_open_set: bool) -> bool {
    c.notify || (c.auto_refresh_secs.is_some() && in_open_set)
}

/// カラムごとの記録。破棄してもカラムが残る間は持ち続ける
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Timer {
    /// 数えるのが、読むとサイトが 0 に戻す未読の数か（`counts_own_unread` のサイト）。自動更新も通知もオフでも数え、最初からある分も知らせる
    unread: bool,
    /// 更新のズレ（千分率）。`next_phase` で決め、カラムがある間は変えない
    phase: u32,
    /// 前に更新を試した時刻
    last_refresh: Option<Instant>,
    /// 次に更新する時刻と、それを決めたときの間隔（秒）
    next_refresh: Option<(u32, Instant)>,
    /// 前に、更新できる状態で呼ばれた時刻
    last_ready: Option<Instant>,
    last_check: Option<Instant>,
    /// 更新の番だったが、読んでいる途中などで見送った。次の呼び出しでまた試す
    postponed: bool,
    /// 更新した直後で、まだ数え直せていない。数えられるまで、呼び出しのたびに確かめる
    recount: bool,
    /// 前回読み取った新着の数。まだ読んでいなければ `None`
    count: Option<u32>,
}

impl Timer {
    pub fn for_site(site: SiteId) -> Self {
        Self {
            unread: site.counts_own_unread(),
            phase: next_phase(),
            ..Self::default()
        }
    }

    /// 更新を見送った。間隔を待たず、次の呼び出しでまた試す
    pub fn postpone(&mut self) {
        self.postponed = true;
    }

    /// ページを更新したか、読み込み終えた。次の間隔を待たずに数え直す
    pub fn refreshed(&mut self) {
        self.recount = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// アダプタの `refresh()` を呼ぶ。結果は `parse_refreshed` で読む
    Refresh,
    /// アダプタの `newItems()` を呼ぶ
    CheckNewItems,
}

/// いま何をするか。`ready` は、WebView があって読み込みが終わっているか。
/// 動かせないときは何も返さず、時計も進めない
pub fn due(
    t: &mut Timer,
    auto_refresh_secs: Option<u32>,
    notify: bool,
    ready: bool,
    now: Instant,
) -> Vec<Action> {
    if auto_refresh_secs.is_none() && !notify && !t.unread {
        // オフにしたら、次にオンにしたときは基準から取り直す
        *t = Timer {
            phase: t.phase,
            ..Timer::default()
        };
        return vec![];
    }
    if !ready {
        return vec![];
    }
    let paused = t
        .last_ready
        .replace(now)
        .is_some_and(|last| now.saturating_duration_since(last) > PAUSED);
    if auto_refresh_secs.is_none() {
        t.next_refresh = None;
        t.postponed = false;
    }
    let last_check = *t.last_check.get_or_insert(now);

    let check_due = t.recount || now.saturating_duration_since(last_check) >= CHECK_EVERY;
    if let Some(secs) = auto_refresh_secs {
        let shift = |ms: u32| Duration::from_millis(u64::from(ms) * u64::from(t.phase) / 1000);
        let every = Duration::from_secs(secs.into());
        // オンにして最初に見たときから、間隔＋ズレのあとに始める。選んだ間隔より早くは更新しない
        let mut next = match t.next_refresh {
            Some((of, next)) if of == secs => next,
            _ => now + every + shift(secs.saturating_mul(1000)),
        };
        // 止まっている間に番が過ぎたカラムは、一斉に更新せずに散らす
        if paused && (t.postponed || next <= now) {
            next = now + shift(CATCH_UP_MS);
            t.postponed = false;
        }
        t.next_refresh = Some((secs, next));
        let due = t.postponed || next <= now;
        // 見送りが続いている間は、確認と更新を交互にする。数えられないページでは確認の番が続くので、確認ばかりを先にすると更新が止まる
        let check_first =
            t.postponed && check_due && t.last_refresh.is_some_and(|last| last_check <= last);
        if due && !check_first {
            t.last_refresh = Some(now);
            t.next_refresh = Some((secs, now + every));
            t.postponed = false;
            // 確認の番と重なったら更新を先にする。確認は次の呼び出しで行う（更新が短くても確認は止まらない）
            return vec![Action::Refresh];
        }
    }
    if check_due {
        t.last_check = Some(now);
        return vec![Action::CheckNewItems];
    }
    vec![]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refreshed {
    /// アダプタがサイトの操作で更新した
    Done,
    /// アプリが再読み込みする
    Reload,
    /// 読んでいる途中か書きかけなので、見送る
    Busy,
}

/// `refresh()` の結果。知らない値（アダプタがない、壊れた値）は再読み込みに倒す
pub fn parse_refreshed(json: &str) -> Refreshed {
    match serde_json::from_str::<String>(json).as_deref() {
        Ok("done") => Refreshed::Done,
        Ok("busy") => Refreshed::Busy,
        _ => Refreshed::Reload,
    }
}

/// 新着を数える式。アダプタがないときは `null`。`ExecuteScript` が値を JSON にして返すので、値をそのまま返す
pub const NEW_ITEMS_SCRIPT: &str = "(() => { const a = window.__snacchi; \
    if (!a || a.protocol !== 1) return null; \
    try { return a.newItems(); } catch (e) { return null; } })()";

/// `refresh()` を呼ぶ式。アダプタがないときは `reload`
pub const REFRESH_SCRIPT: &str = "(() => { const a = window.__snacchi; \
    if (!a || a.protocol !== 1) return \"reload\"; \
    try { return a.refresh(); } catch (e) { return \"reload\"; } })()";

/// `newItems()` の結果。非負の整数以外は「読めなかった」
pub fn parse_count(json: &str) -> Option<u32> {
    let n = serde_json::from_str::<serde_json::Value>(json)
        .ok()?
        .as_u64()?;
    Some(u32::try_from(n).unwrap_or(u32::MAX))
}

/// 読み取りの結果
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed {
    /// いまの新着の数
    pub count: u32,
    /// 通知を出すべきか
    pub notify: bool,
}

/// 未読の数が減って残っていれば、読んだあとに新しく増えた分
pub fn observe(t: &mut Timer, count: u32, notify: bool) -> Observed {
    let increased = t
        .count
        .or(t.unread.then_some(0))
        .is_some_and(|prev| count > prev || (t.unread && count > 0 && count < prev));
    t.count = Some(count);
    t.recount = false;
    Observed {
        count,
        notify: notify && increased,
    }
}

/// サイト自身の未読の数が、同じアカウントのほかのカラムに出るまで待つ時間
const UNREAD_SETTLES_IN: Duration = Duration::from_secs(5 * 60);

struct Told {
    column: ColumnId,
    site: SiteId,
    profile: ProfileId,
    url: String,
    count: u32,
    at: Instant,
}

/// カラムごとの、最後に出した通知。同じカラムがいくつかのセットにあるとき、同じ新着を二重に知らせないために見る。
/// 数えるのはどのカラムも続ける。1 つに任せると、それがログインや通信でつまずいたときに、気づかないうちに通知が止まる
#[derive(Default)]
pub struct Announcements(Vec<Told>);

impl Announcements {
    /// このカラムの新着を通知してよいか。よければ、出したものとして覚える
    pub fn admit(&mut self, c: &Column, count: u32, now: Instant) -> bool {
        let told_by_another = self.0.iter().any(|t| {
            let ago = now.saturating_duration_since(t.at);
            t.column != c.id
                && t.site == c.site
                && t.profile == c.profile
                && if c.site.counts_own_unread() {
                    // アカウントに 1 つの数なので、知らせた数より多ければ、別の新着
                    count <= t.count && ago < UNREAD_SETTLES_IN
                } else {
                    // 数は前に見たところからで、カラムごとに違う。次の更新までに数えたものは、同じ新着とみなす。
                    // 別の新着が混ざっていても、先に知らせたカラムが、次の更新で知らせる
                    let every = Duration::from_secs(c.auto_refresh_secs.unwrap_or(0).into());
                    t.url == c.url && ago < every + Duration::from_secs(60)
                }
        });
        if told_by_another {
            return false;
        }
        self.0.retain(|t| t.column != c.id);
        self.0.push(Told {
            column: c.id.clone(),
            site: c.site,
            profile: c.profile.clone(),
            url: c.url.clone(),
            count,
            at: now,
        });
        true
    }
}

/// 同じ新着を数えるカラムか。サイト自身の未読の数はアカウントに 1 つで、ほかのサイトは開いているページごとに違う
fn same_news(a: &Column, b: &Column) -> bool {
    a.site == b.site && a.profile == b.profile && (a.site.counts_own_unread() || a.url == b.url)
}

/// 同じ新着を数えるカラムが並んでいれば、はじめの 1 つだけにする
pub fn once_per_news(news: Vec<(Column, u32)>) -> Vec<(Column, u32)> {
    let mut once: Vec<(Column, u32)> = vec![];
    for (column, count) in news {
        if !once.iter().any(|(c, _)| same_news(c, &column)) {
            once.push((column, count));
        }
    }
    once
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_of_a_column_take_one_line_in_the_summary() {
        let x = col(None, true);
        let copy = |url: &str, site| Column {
            url: url.into(),
            site,
            ..col(Some(60), true)
        };
        let news = vec![
            (x.clone(), 2),
            (copy("https://x.com/notifications", SiteId::X), 2),
            (copy("https://chiact.net/home", SiteId::Chiact), 1),
            (copy("https://chiact.net/home", SiteId::Chiact), 1),
            (copy("https://chiact.net/tag", SiteId::Chiact), 1),
        ];
        let urls: Vec<_> = once_per_news(news)
            .into_iter()
            .map(|(c, _)| c.url)
            .collect();
        assert_eq!(
            urls,
            [
                x.url.as_str(),
                "https://chiact.net/home",
                "https://chiact.net/tag"
            ]
        );
    }

    #[test]
    fn copies_of_a_column_announce_the_same_news_once() {
        let t0 = Instant::now();
        let mut told = Announcements::default();
        let a = col(Some(60), true);
        let copy = Column {
            id: ColumnId("copy".into()),
            ..a.clone()
        };
        assert!(told.admit(&a, 3, t0));
        assert!(!told.admit(&copy, 3, at(t0, 10)));
        assert!(told.admit(&copy, 4, at(t0, 20))); // 増えた分は、先に気づいたほうが知らせる
        assert!(!told.admit(&a, 4, at(t0, 30)));
        assert!(told.admit(&a, 5, at(t0, 40))); // 自分の続きは、いつでも
        assert!(told.admit(&copy, 1, at(t0, 40 + 300))); // もう片方が黙っていれば、代わりに知らせる
        let other = Column {
            profile: ProfileId("p2".into()),
            ..copy
        };
        assert!(told.admit(&other, 1, at(t0, 341)));
    }

    #[test]
    fn list_sites_compare_the_page_and_the_time() {
        let t0 = Instant::now();
        let mut told = Announcements::default();
        let a = Column {
            site: SiteId::Pommu,
            url: "https://ch.dlsite.com/pommu/".into(),
            ..col(Some(60), true)
        };
        let copy = Column {
            id: ColumnId("copy".into()),
            ..a.clone()
        };
        assert!(told.admit(&a, 1, t0));
        assert!(!told.admit(&copy, 5, at(t0, 59)));
        let elsewhere = Column {
            url: "https://ch.dlsite.com/pommu/tag".into(),
            ..copy.clone()
        };
        assert!(told.admit(&elsewhere, 1, at(t0, 59)));
        assert!(told.admit(&copy, 5, at(t0, 120)));
    }
    use crate::workspace::{ColumnId, ProfileId, SiteId};

    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    fn col(auto: Option<u32>, notify: bool) -> Column {
        Column {
            id: ColumnId("c".into()),
            site: SiteId::X,
            profile: ProfileId("p".into()),
            url: "https://x.com/home".into(),
            home: None,
            start_url: None,
            icon: None,
            icon_at: None,
            width_px: 380,
            zoom_percent: 100,
            auto_refresh_secs: auto,
            notify,
            save_liked: false,
            set: Default::default(),
            unknown: Default::default(),
        }
    }

    #[test]
    fn pinned_means_auto_refresh_or_notify() {
        assert!(!pinned(&col(None, false), true));
        assert!(pinned(&col(Some(60), false), true));
        assert!(pinned(&col(None, true), true));
    }

    #[test]
    fn only_notifying_columns_keep_running_in_another_set() {
        assert!(!pinned(&col(Some(60), false), false));
        assert!(pinned(&col(Some(60), true), false));
        assert!(pinned(&col(None, true), false));
    }

    #[test]
    fn a_pinned_column_is_never_suspended_or_discarded() {
        use crate::lifecycle::{step, Lifecycle, LifecycleConfig, LifecycleEvent};
        let cfg = LifecycleConfig {
            suspend_after: Duration::from_secs(300),
            discard_after: Duration::from_secs(1800),
        };
        let t0 = Instant::now();
        let hidden = Lifecycle::Hidden { since: t0 };
        for c in [col(Some(60), false), col(None, true)] {
            let (next, fx) = step(
                &hidden,
                pinned(&c, true),
                LifecycleEvent::Tick(at(t0, 99999)),
                &cfg,
            );
            assert_eq!((next, fx), (hidden, vec![]));
        }
        let c = col(None, false);
        assert_ne!(
            step(
                &hidden,
                pinned(&c, true),
                LifecycleEvent::Tick(at(t0, 99999)),
                &cfg
            )
            .0,
            hidden
        );
    }

    #[test]
    fn nothing_runs_when_both_are_off_and_the_timer_resets() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        observe(&mut t, 3, false);
        assert_eq!(due(&mut t, None, false, true, t0), vec![]);
        assert_eq!(t, Timer::default());
    }

    #[test]
    fn the_first_look_is_a_starting_point_not_a_refresh() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        assert_eq!(due(&mut t, Some(60), false, true, t0), vec![]);
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 59)),
            vec![Action::CheckNewItems]
        );
    }

    /// 5 秒ごとに呼び、更新した時刻（秒）を集める
    fn refreshes(timers: &mut [Timer], t0: Instant, from: u64, to: u64) -> Vec<(usize, u64)> {
        let mut found = vec![];
        for k in (from..=to).step_by(5) {
            for (i, t) in timers.iter_mut().enumerate() {
                if due(t, Some(60), false, true, at(t0, k)).contains(&Action::Refresh) {
                    found.push((i, k));
                }
            }
        }
        found
    }

    #[test]
    fn columns_with_the_same_interval_take_turns() {
        let t0 = Instant::now();
        let mut timers: Vec<Timer> = (0..5).map(|_| Timer::for_site(SiteId::X)).collect();
        // カラムが 5 つでも、どの回も重ならない
        let found = refreshes(&mut timers, t0, 0, 600);
        let mut times: Vec<u64> = found.iter().map(|(_, k)| *k).collect();
        times.dedup();
        assert_eq!(times.len(), found.len(), "{found:?}");
        for i in 0..5 {
            let mine: Vec<u64> = found.iter().filter(|f| f.0 == i).map(|f| f.1).collect();
            assert!((60..=120).contains(&mine[0]), "{mine:?}");
            assert!(mine.windows(2).all(|w| w[1] - w[0] == 60), "{mine:?}"); // 間隔は選んだとおり
        }
        // ほかのセットを出していて、全部の番が過ぎてから戻った
        let found = refreshes(&mut timers, t0, 6000, 6060);
        let mut firsts: Vec<u64> = (0..5)
            .map(|i| found.iter().find(|f| f.0 == i).unwrap().1)
            .collect();
        firsts.sort();
        firsts.dedup();
        assert_eq!(firsts.len(), 5, "{found:?}");
    }

    #[test]
    fn changing_the_interval_starts_over() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(900), false, true, t0);
        for k in 1..=11 {
            let now = due(&mut t, Some(60), false, true, at(t0, 5 * k));
            assert!(!now.contains(&Action::Refresh), "{k}");
        }
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 65)),
            vec![Action::Refresh]
        );
    }

    #[test]
    fn refresh_runs_at_its_interval_and_the_check_keeps_its_own_pace() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(60), false, true, t0);
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 30)),
            vec![Action::CheckNewItems]
        );
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 60)),
            vec![Action::Refresh]
        );
        // 確認の番と重なったときは更新が先で、確認は次の呼び出しに回る
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 61)),
            vec![Action::CheckNewItems]
        );
        assert_eq!(due(&mut t, Some(60), false, true, at(t0, 62)), vec![]);
    }

    #[test]
    fn a_refresh_interval_shorter_than_the_check_does_not_starve_the_check() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(10), false, true, t0);
        let mut checks = 0;
        for k in 1..=24 {
            // 5 秒ごとの呼び出し。2 分間
            if due(&mut t, Some(10), false, true, at(t0, 5 * k)).contains(&Action::CheckNewItems) {
                checks += 1;
            }
        }
        assert!(checks >= 3, "{checks}");
    }

    #[test]
    fn a_postponed_refresh_is_retried_soon_and_does_not_starve_the_check() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(60), false, true, t0);
        let (mut refreshes, mut checks) = (0, 0);
        for k in 1..=24 {
            // 5 秒ごとの呼び出し。2 分間ずっと見送る
            for a in due(&mut t, Some(60), false, true, at(t0, 5 * k)) {
                match a {
                    Action::Refresh => {
                        refreshes += 1;
                        t.postpone();
                    }
                    Action::CheckNewItems => checks += 1,
                }
            }
        }
        assert!(refreshes >= 6, "{refreshes}"); // 確認と交互になっても、10 秒に 1 度は試す
        assert!(checks >= 3, "{checks}");
    }

    #[test]
    fn after_a_refresh_it_recounts_on_every_call_until_a_count_arrives() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(60), false, true, t0);
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 60)),
            vec![Action::Refresh]
        );
        t.refreshed();
        for k in [65, 70] {
            assert_eq!(
                due(&mut t, Some(60), false, true, at(t0, k)),
                vec![Action::CheckNewItems]
            );
        }
        observe(&mut t, 2, false);
        assert_eq!(due(&mut t, Some(60), false, true, at(t0, 75)), vec![]);
        // 数えられないページでも、更新は止まらない
        t.refreshed();
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 120)),
            vec![Action::Refresh]
        );
    }

    #[test]
    fn a_postponed_refresh_is_retried_even_when_the_page_cannot_be_counted() {
        use Action::{CheckNewItems, Refresh};
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(60), false, true, t0);
        t.refreshed(); // 読み込み終えたが、`newItems()` は `null` のまま
        let mut actions = vec![];
        for k in 12..=16 {
            // 60 秒から、5 秒ごとの呼び出し。ずっと見送る
            let now = due(&mut t, Some(60), false, true, at(t0, 5 * k));
            if now.contains(&Refresh) {
                t.postpone();
            }
            actions.extend(now);
        }
        assert_eq!(
            actions,
            [Refresh, CheckNewItems, Refresh, CheckNewItems, Refresh]
        );
    }

    #[test]
    fn notify_only_columns_check_but_never_refresh() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, None, true, true, t0);
        assert_eq!(due(&mut t, None, true, true, at(t0, 9)), vec![]);
        assert_eq!(
            due(&mut t, None, true, true, at(t0, 10)),
            vec![Action::CheckNewItems]
        );
        assert_eq!(due(&mut t, None, true, true, at(t0, 19)), vec![]);
        assert_eq!(
            due(&mut t, None, true, true, at(t0, 20)),
            vec![Action::CheckNewItems]
        );
    }

    #[test]
    fn a_column_that_is_not_ready_waits_without_losing_its_turn() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(60), false, true, t0);
        assert_eq!(due(&mut t, Some(60), false, false, at(t0, 600)), vec![]);
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 601)),
            vec![Action::Refresh]
        );
    }

    #[test]
    fn a_clock_that_goes_backwards_does_not_panic() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        due(&mut t, Some(60), true, true, at(t0, 100));
        assert_eq!(due(&mut t, Some(60), true, true, t0), vec![]);
    }

    #[test]
    fn only_done_skips_the_reload() {
        assert_eq!(parse_refreshed("\"done\""), Refreshed::Done);
        assert_eq!(parse_refreshed("\"busy\""), Refreshed::Busy);
        for other in ["\"reload\"", "null", "garbage", "\"other\""] {
            assert_eq!(parse_refreshed(other), Refreshed::Reload, "{other}");
        }
    }

    #[test]
    fn counts_must_be_non_negative_integers() {
        assert_eq!(parse_count("0"), Some(0));
        assert_eq!(parse_count("12"), Some(12));
        assert_eq!(parse_count("99999999999"), Some(u32::MAX));
        for bad in ["null", "-1", "1.5", "\"3\"", "true", "", "x"] {
            assert_eq!(parse_count(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_unread_count_is_read_with_everything_off_and_soon_after_a_load() {
        let t0 = Instant::now();
        let mut t = Timer::for_site(SiteId::X);
        t.refreshed();
        for k in [0, 5] {
            assert_eq!(
                due(&mut t, None, false, true, at(t0, k)),
                vec![Action::CheckNewItems]
            );
        }
        observe(&mut t, 2, false);
        assert_eq!(due(&mut t, None, false, true, at(t0, 9)), vec![]);
        // あとで自動更新をオンにしても、すぐには更新しない
        assert_eq!(
            due(&mut t, Some(60), false, true, at(t0, 600)),
            vec![Action::CheckNewItems]
        );
    }

    #[test]
    fn an_unread_count_notifies_at_first_and_when_new_ones_follow_a_read() {
        let mut t = Timer::for_site(SiteId::X);
        assert!(observe(&mut t, 3, true).notify);
        assert!(observe(&mut t, 1, true).notify);
        assert!(!observe(&mut t, 1, true).notify);
        assert!(!observe(&mut t, 0, true).notify);
    }

    #[test]
    fn notifies_only_when_the_count_goes_up() {
        let mut t = Timer::default();
        // 最初の読み取りは基準。すでに 5 件あっても通知しない
        assert_eq!(
            observe(&mut t, 5, true),
            Observed {
                count: 5,
                notify: false
            }
        );
        assert_eq!(
            observe(&mut t, 5, true),
            Observed {
                count: 5,
                notify: false
            }
        );
        assert_eq!(
            observe(&mut t, 7, true),
            Observed {
                count: 7,
                notify: true
            }
        );
        // 減ったあとの増加は、減った値からの増加として通知する
        assert_eq!(
            observe(&mut t, 0, true),
            Observed {
                count: 0,
                notify: false
            }
        );
        assert_eq!(
            observe(&mut t, 1, true),
            Observed {
                count: 1,
                notify: true
            }
        );
    }

    #[test]
    fn the_badge_updates_but_nothing_is_shown_when_notify_is_off() {
        let mut t = Timer::default();
        observe(&mut t, 0, false);
        assert_eq!(
            observe(&mut t, 4, false),
            Observed {
                count: 4,
                notify: false
            }
        );
    }
}
