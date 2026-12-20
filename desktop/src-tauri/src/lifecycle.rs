//! 休止と破棄の状態遷移（architecture.md §4.4）。純粋な関数で、時計は読まない。

use std::time::{Duration, Instant};

use crate::ipc::LifecycleState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    /// 見えている
    Visible,
    /// WebView はあるが見えていない。`since` は見えなくなった時刻
    Hidden { since: Instant },
    /// 休止中。`since` は見えなくなった時刻（休止した時刻ではない）。破棄までの時間もここから数える
    Suspended { since: Instant },
    /// WebView はない。URL は `Column` に残っている
    Discarded,
}

impl Lifecycle {
    pub fn state(&self) -> LifecycleState {
        match self {
            Self::Visible | Self::Hidden { .. } => LifecycleState::Live,
            Self::Suspended { .. } => LifecycleState::Suspended,
            Self::Discarded => LifecycleState::Discarded,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleEvent {
    Shown,
    Hidden(Instant),
    Tick(Instant),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Suspend,
    Resume,
    Destroy,
    Recreate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifecycleConfig {
    /// 見えなくなってからこの時間で休止する
    pub suspend_after: Duration,
    /// 見えなくなってからこの時間で破棄する
    pub discard_after: Duration,
}

/// `pinned`：自動更新か通知がオンのカラム。動かし続けるので、休止も破棄もしない
pub fn step(
    state: &Lifecycle,
    pinned: bool,
    ev: LifecycleEvent,
    cfg: &LifecycleConfig,
) -> (Lifecycle, Vec<Effect>) {
    use Lifecycle::*;
    use LifecycleEvent::*;
    match (*state, ev) {
        (Visible, Shown) => (Visible, vec![]),
        (Visible, Hidden(t)) => (Lifecycle::Hidden { since: t }, vec![]),
        (Visible, Tick(_)) => (Visible, vec![]),

        (Lifecycle::Hidden { .. }, Shown) => (Visible, vec![]),
        (Lifecycle::Hidden { since }, LifecycleEvent::Hidden(_)) => {
            (Lifecycle::Hidden { since }, vec![])
        }
        (Lifecycle::Hidden { since }, Tick(now)) if !pinned => {
            let elapsed = now.saturating_duration_since(since);
            if elapsed >= cfg.discard_after {
                (Discarded, vec![Effect::Destroy])
            } else if elapsed >= cfg.suspend_after {
                (Suspended { since }, vec![Effect::Suspend])
            } else {
                (*state, vec![])
            }
        }
        (Lifecycle::Hidden { .. }, Tick(_)) => (*state, vec![]),

        (Suspended { .. }, Shown) => (Visible, vec![Effect::Resume]),
        (Suspended { .. }, LifecycleEvent::Hidden(_)) => (*state, vec![]),
        (Suspended { since }, Tick(now)) => {
            if pinned {
                // 休止中に自動更新や通知をオンにした。動かし続ける
                (Lifecycle::Hidden { since }, vec![Effect::Resume])
            } else if now.saturating_duration_since(since) >= cfg.discard_after {
                (Discarded, vec![Effect::Destroy])
            } else {
                (*state, vec![])
            }
        }

        (Discarded, Shown) => (Visible, vec![Effect::Recreate]),
        (Discarded, LifecycleEvent::Hidden(_)) => (*state, vec![]),
        (Discarded, Tick(now)) if pinned => {
            (Lifecycle::Hidden { since: now }, vec![Effect::Recreate])
        }
        (Discarded, Tick(_)) => (*state, vec![]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CFG: LifecycleConfig = LifecycleConfig {
        suspend_after: Duration::from_secs(300),
        discard_after: Duration::from_secs(1800),
    };

    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    #[test]
    fn hiding_then_waiting_suspends_then_discards() {
        let t0 = Instant::now();
        let (s, e) = step(&Lifecycle::Visible, false, LifecycleEvent::Hidden(t0), &CFG);
        assert_eq!((s, e), (Lifecycle::Hidden { since: t0 }, vec![]));

        let (s, e) = step(&s, false, LifecycleEvent::Tick(at(t0, 299)), &CFG);
        assert_eq!((s, e), (Lifecycle::Hidden { since: t0 }, vec![]));

        let (s, e) = step(&s, false, LifecycleEvent::Tick(at(t0, 300)), &CFG);
        assert_eq!(
            (s, e),
            (Lifecycle::Suspended { since: t0 }, vec![Effect::Suspend])
        );

        let (s, e) = step(&s, false, LifecycleEvent::Tick(at(t0, 1799)), &CFG);
        assert_eq!((s, e), (Lifecycle::Suspended { since: t0 }, vec![]));

        let (s, e) = step(&s, false, LifecycleEvent::Tick(at(t0, 1800)), &CFG);
        assert_eq!((s, e), (Lifecycle::Discarded, vec![Effect::Destroy]));
    }

    #[test]
    fn a_late_tick_skips_straight_to_discard() {
        let t0 = Instant::now();
        let (s, e) = step(
            &Lifecycle::Hidden { since: t0 },
            false,
            LifecycleEvent::Tick(at(t0, 5000)),
            &CFG,
        );
        assert_eq!((s, e), (Lifecycle::Discarded, vec![Effect::Destroy]));
    }

    #[test]
    fn showing_restores_each_state() {
        let t0 = Instant::now();
        assert_eq!(
            step(
                &Lifecycle::Hidden { since: t0 },
                false,
                LifecycleEvent::Shown,
                &CFG
            ),
            (Lifecycle::Visible, vec![])
        );
        assert_eq!(
            step(
                &Lifecycle::Suspended { since: t0 },
                false,
                LifecycleEvent::Shown,
                &CFG
            ),
            (Lifecycle::Visible, vec![Effect::Resume])
        );
        assert_eq!(
            step(&Lifecycle::Discarded, false, LifecycleEvent::Shown, &CFG),
            (Lifecycle::Visible, vec![Effect::Recreate])
        );
    }

    #[test]
    fn hiding_again_keeps_the_first_time() {
        let t0 = Instant::now();
        let s = Lifecycle::Hidden { since: t0 };
        assert_eq!(
            step(&s, false, LifecycleEvent::Hidden(at(t0, 100)), &CFG).0,
            s
        );
    }

    #[test]
    fn pinned_columns_are_never_suspended_or_discarded() {
        let t0 = Instant::now();
        let s = Lifecycle::Hidden { since: t0 };
        assert_eq!(
            step(&s, true, LifecycleEvent::Tick(at(t0, 99999)), &CFG),
            (s, vec![])
        );
    }

    #[test]
    fn pinning_wakes_suspended_and_discarded_columns() {
        let t0 = Instant::now();
        assert_eq!(
            step(
                &Lifecycle::Suspended { since: t0 },
                true,
                LifecycleEvent::Tick(at(t0, 400)),
                &CFG
            ),
            (Lifecycle::Hidden { since: t0 }, vec![Effect::Resume])
        );
        let now = at(t0, 4000);
        assert_eq!(
            step(&Lifecycle::Discarded, true, LifecycleEvent::Tick(now), &CFG),
            (Lifecycle::Hidden { since: now }, vec![Effect::Recreate])
        );
    }

    #[test]
    fn visible_columns_and_discarded_columns_ignore_ticks() {
        let t0 = Instant::now();
        assert_eq!(
            step(
                &Lifecycle::Visible,
                false,
                LifecycleEvent::Tick(at(t0, 9999)),
                &CFG
            ),
            (Lifecycle::Visible, vec![])
        );
        assert_eq!(
            step(
                &Lifecycle::Discarded,
                false,
                LifecycleEvent::Tick(at(t0, 9999)),
                &CFG
            ),
            (Lifecycle::Discarded, vec![])
        );
    }

    #[test]
    fn a_clock_that_goes_backwards_does_not_panic() {
        let t0 = Instant::now();
        let s = Lifecycle::Hidden { since: at(t0, 100) };
        assert_eq!(step(&s, false, LifecycleEvent::Tick(t0), &CFG), (s, vec![]));
    }

    #[test]
    fn maps_to_the_ui_state() {
        let t0 = Instant::now();
        assert_eq!(Lifecycle::Visible.state(), LifecycleState::Live);
        assert_eq!(
            Lifecycle::Hidden { since: t0 }.state(),
            LifecycleState::Live
        );
        assert_eq!(
            Lifecycle::Suspended { since: t0 }.state(),
            LifecycleState::Suspended
        );
        assert_eq!(Lifecycle::Discarded.state(), LifecycleState::Discarded);
    }
}
