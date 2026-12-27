//! WebView2 のプロセスが終わったカラムの復旧（architecture.md §4.4.3）。
//!
//! - ページの描画プロセスが終わったら、そのカラムだけを作り直す
//! - ブラウザのプロセスが終わったら、全カラムの WebView が使えなくなる。環境から作り直す
//! - 続けて終わるページは、`LIMIT` 回で作り直しをやめて、失敗の表示（再試行ボタン）を見せる

use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::*;

use crate::lifecycle::Lifecycle;
use crate::scheduler::pinned;
use crate::workspace::ColumnId;

use super::{emit_status, reconcile, view, with, EnvState, Slot};

/// `WINDOW` の間に自動で作り直す回数の上限
const LIMIT: usize = 2;
const WINDOW: Duration = Duration::from_secs(10 * 60);
/// 作り直すまで待つ時間
const WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    /// ページの描画プロセス
    Page,
    /// 全カラムで使っているブラウザのプロセス
    Browser,
}

/// 作り直しが必要な終わり方か。GPU などの補助のプロセスは、WebView2 が自分で起動し直す
pub(super) fn ended(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> Option<Ended> {
    match kind {
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Some(Ended::Browser),
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Some(Ended::Page),
        _ => None,
    }
}

/// カラムごとの、自動で作り直した時刻
#[derive(Debug, Default)]
pub(crate) struct Recovery {
    reopened: Vec<Instant>,
}

impl Recovery {
    /// 自動で作り直してよいか。よければ 1 回と数える
    fn admit(&mut self, now: Instant) -> bool {
        self.reopened
            .retain(|t| now.saturating_duration_since(*t) < WINDOW);
        let ok = self.reopened.len() < LIMIT;
        if ok {
            self.reopened.push(now);
        }
        ok
    }
}

/// `ProcessFailed` から呼ぶ。イベントの中では WebView を閉じられないので、終わってから片付ける
pub(super) fn schedule(id: &ColumnId, generation: u64, ended: Ended) {
    let id = id.clone();
    later(Duration::ZERO, move || recover(&id, generation, ended));
}

/// メインスレッドで、あとから動かす。別のスレッドから頼むと、いまの処理が終わってから動く
fn later(wait: Duration, job: impl FnOnce() + Send + 'static) {
    let Some(app) = super::app() else { return };
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        let _ = app.run_on_main_thread(job);
    });
}

fn recover(id: &ColumnId, generation: u64, ended: Ended) {
    let columns = with(|h| {
        // ブラウザのプロセスの終わりは全カラムに届く。最初の 1 つで全部を片付けると、残りは古い世代になる
        let current = h
            .entry(id)
            .and_then(|e| e.view())
            .is_some_and(|v| v.generation == generation);
        if !current {
            return vec![];
        }
        if ended == Ended::Page {
            return vec![id.clone()];
        }
        h.env = EnvState::Idle;
        h.profiles.clear();
        h.entries
            .iter()
            .filter(|e| !matches!(e.slot, Slot::Empty))
            .map(|e| e.column.id.clone())
            .collect()
    });
    for id in columns {
        restart(&id);
    }
}

fn restart(id: &ColumnId) {
    view::destroy(id);
    let reopen = with(|h| {
        let in_open_set = h.in_open_set(id);
        let e = h.entry_mut(id)?;
        let running = match e.life {
            Lifecycle::Visible => true,
            Lifecycle::Hidden { .. } => pinned(&e.column, in_open_set),
            Lifecycle::Suspended { .. } | Lifecycle::Discarded => false,
        };
        if !running {
            e.life = Lifecycle::Discarded; // 次に見えたときに作り直す
            return None;
        }
        if !e.recovery.admit(Instant::now()) {
            e.page.load_error = Some("ProcessFailed".into());
            return None;
        }
        e.page.loading = true;
        Some(())
    });
    reconcile(id);
    emit_status(id);
    if reopen.is_some() {
        let id = id.clone();
        later(WAIT, move || reopen_waiting(&id));
    }
}

/// 待っている間に、作り直されたか、閉じられたか、休止していれば、作らない
fn reopen_waiting(id: &ColumnId) {
    let create = with(|h| {
        let e = h.entry_mut(id)?;
        if !e.page.loading || !matches!(e.slot, Slot::Empty) {
            return None;
        }
        let running = matches!(e.life, Lifecycle::Visible | Lifecycle::Hidden { .. });
        if !running {
            e.page.loading = false;
            e.life = Lifecycle::Discarded;
        }
        running.then_some(())
    });
    if create.is_some() {
        view::create(id);
    }
    emit_status(id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_keeps_ending_is_reopened_only_twice() {
        let t0 = Instant::now();
        let at = |secs| t0 + Duration::from_secs(secs);
        let mut r = Recovery::default();
        assert!(r.admit(at(0)));
        assert!(r.admit(at(5)));
        assert!(!r.admit(at(10)));
        assert!(!r.admit(at(599)));
        // 古いものから数えなくなる。断った分は数えない
        assert!(r.admit(at(600)));
        assert!(!r.admit(at(601)));
    }

    #[test]
    fn only_the_page_and_the_browser_need_a_restart() {
        assert_eq!(
            ended(COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED),
            Some(Ended::Browser)
        );
        assert_eq!(
            ended(COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED),
            Some(Ended::Page)
        );
        for kind in [
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
            COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        ] {
            assert_eq!(ended(kind), None);
        }
    }
}
