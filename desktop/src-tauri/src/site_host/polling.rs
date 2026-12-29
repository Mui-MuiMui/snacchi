//! 開いているページへの問い合わせ：書きかけの文、アカウント、自動更新、新着の数。

use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, HSTRING, PWSTR};

use crate::adapter_bridge::{
    parse_icons, parse_liked, parse_status, PageIcon, ICONS_SCRIPT, STATUS_SCRIPT,
    TAKE_LIKED_SCRIPT,
};
use crate::lifecycle::Lifecycle;
use crate::media::{self, SaveRequest, SaveSelection};
use crate::scheduler::{self, Refreshed};
use crate::workspace::ColumnId;

use super::view::update_page;
use super::{cover, emit_status, policy, with, View};

/// 書きかけの文があるかをページに聞く。聞けなければ、ないものとして進む
pub(super) fn check_draft(wv: &ICoreWebView2, done: impl FnOnce(bool) + 'static) {
    const SCRIPT: &str = "(() => { try { return window.__snacchi?.hasDraft() === true; } catch (e) { return false; } })()";
    let done = std::cell::RefCell::new(Some(done));
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |_, result: String| {
                if let Some(done) = done.borrow_mut().take() {
                    done(result == "true");
                }
                Ok(())
            })),
        );
    }
}

/// サイトに名乗っているブラウザーの名前
pub(super) fn user_agent(wv: &ICoreWebView2) -> Option<String> {
    unsafe {
        let mut p = PWSTR::null();
        wv.Settings()
            .and_then(|s| s.cast::<ICoreWebView2Settings2>())
            .and_then(|s| s.UserAgent(&mut p))
            .map(|()| take_pwstr(p))
            .ok()
    }
}

/// ページが指定しているアイコンと、取るときに名乗るブラウザの名前を `done` に渡す。ページが開いていなければ呼ばない
pub fn page_icons(id: &ColumnId, done: impl FnOnce(Vec<PageIcon>, String) + 'static) {
    let wv = with(|h| {
        h.entry(id)
            .filter(|e| !e.suspended)
            .and_then(|e| e.view().map(|v| v.wv.clone()))
    });
    let Some(wv) = wv else { return };
    let user_agent = user_agent(&wv).unwrap_or_default();
    let done = std::cell::RefCell::new(Some(done));
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(ICONS_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |_, result: String| {
                if let Some(done) = done.borrow_mut().take() {
                    done(parse_icons(&result), user_agent.clone());
                }
                Ok(())
            })),
        );
    }
}

/// アダプタにログイン中のアカウント名と、ログイン前かどうかを聞く。休止中のページには聞かない
/// （休止中の `ExecuteScript` は古い値をすぐ返すため）
pub(super) fn poll_page_status(id: &ColumnId) {
    let target = with(|h| {
        let e = h.entry(id)?;
        if e.suspended || matches!(e.life, Lifecycle::Discarded | Lifecycle::Suspended { .. }) {
            return None;
        }
        e.view().map(|v| (v.generation, v.wv.clone()))
    });
    let Some((generation, wv)) = target else {
        return;
    };
    let id = id.clone();
    let asked = id.clone();
    check_draft(&wv, move |draft| {
        with(|h| {
            if let Some(e) = h.entry_mut(&asked) {
                if e.view().is_some_and(|v| v.generation == generation) {
                    e.draft = draft;
                }
            }
        })
    });
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(STATUS_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                if err.is_ok() {
                    // `ExecuteScript` は式の値を JSON にして返す。値は JSON 文字列なので、もう 1 度ほどく
                    let json = serde_json::from_str::<String>(&result).unwrap_or_default();
                    let page = parse_status(&json);
                    update_page(&id, generation, |p| {
                        p.account = page.account;
                        p.logged_in = page.logged_in;
                        p.home_list = page.home_list;
                    });
                }
                Ok(())
            })),
        );
    }
}

/// 自動更新と新着確認。`tick` から呼ばれる。何をいつするかは `scheduler::due` が決める
pub(super) fn run_scheduler(id: &ColumnId) {
    let opened = with(|h| {
        let away = h.is_away(id);
        let e = h.entry(id)?;
        let off_feed = e.searched || policy::is_post_page(e.url());
        (away && !e.page.loading && e.can_go_back() && off_feed).then(|| e.view().cloned())?
    });
    if let Some(v) = opened {
        return back_to_feed(id, v);
    }
    let job = with(|h| {
        let now = std::time::Instant::now();
        let in_open_set = h.in_open_set(id);
        let e = h.entry_mut(id)?;
        if !e.page.loading
            && !e.column.site.is_search_page(e.url())
            && !policy::is_post_page(e.url())
        {
            e.searched = false;
        }
        let auto = e.column.auto_refresh_secs.filter(|_| !e.searched);
        let notify = e.column.notify;
        let wv = e.view().map(|v| (v.generation, v.wv.clone()));
        let ready = wv.is_some()
            && (in_open_set || notify)
            && !e.suspended
            && !e.page.loading
            && !matches!(e.life, Lifecycle::Discarded | Lifecycle::Suspended { .. });
        let actions = scheduler::due(&mut e.timer, auto, notify, ready, now);
        if auto.is_none() && !notify && !e.column.site.counts_own_unread() {
            e.page.new_items = 0; // オフにしたらバッジも消す
        }
        Some((wv, actions))
    });
    emit_status(id);
    let Some((Some((generation, wv)), actions)) = job else {
        return;
    };
    for action in actions {
        match action {
            scheduler::Action::Refresh => run_refresh(id, generation, &wv),
            scheduler::Action::CheckNewItems => check_new_items(id, generation, &wv),
        }
    }
}

/// 投稿や検索のページを開いたままだと新着を数えられないので、一覧に戻る。書きかけの文があれば戻らない
fn back_to_feed(id: &ColumnId, v: View) {
    let id = id.clone();
    check_draft(&v.wv.clone(), move |draft| {
        if !draft && with(|h| h.is_away(&id)) {
            super::go_back(&id, Some(v));
        }
    });
}

fn run_refresh(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    let id = id.clone();
    let target = wv.clone();
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(scheduler::REFRESH_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                let refreshed = match err {
                    Ok(()) => scheduler::parse_refreshed(&result),
                    Err(_) => Refreshed::Reload,
                };
                let reload = with(|h| {
                    let away = h.is_away(&id);
                    let Some(e) = h.entry_mut(&id) else {
                        return false;
                    };
                    if !e.view().is_some_and(|v| v.generation == generation) {
                        return false;
                    }
                    match refreshed {
                        Refreshed::Busy if away => return true,
                        Refreshed::Busy => e.timer.postpone(),
                        // 新着の数は、更新したページで数え直すまでそのまま見せる
                        Refreshed::Done | Refreshed::Reload => e.timer.refreshed(),
                    }
                    refreshed == Refreshed::Reload
                });
                if reload && refreshed == Refreshed::Busy {
                    reload_unless_draft(&id, generation, &target);
                } else if reload {
                    cover::reload(&id, generation, &target);
                }
                emit_status(&id);
                Ok(())
            })),
        );
    }
}

fn reload_unless_draft(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    let (id, target) = (id.clone(), wv.clone());
    check_draft(wv, move |draft| {
        let reload = with(|h| {
            let reload = !draft && h.is_away(&id);
            if let Some(e) = h.entry_mut(&id) {
                if reload {
                    e.timer.refreshed();
                } else {
                    e.timer.postpone();
                }
            }
            reload
        });
        if reload {
            cover::reload(&id, generation, &target);
        }
    });
}

/// バッジが出ているカラムだけ、新着を数え直す
pub(super) fn recheck_badges() {
    let shown: Vec<_> = with(|h| {
        h.entries
            .iter()
            .filter(|e| e.page.new_items > 0 && !e.suspended && !e.page.loading)
            .filter_map(|e| {
                e.view()
                    .map(|v| (e.column.id.clone(), v.generation, v.wv.clone()))
            })
            .collect()
    });
    for (id, generation, wv) in shown {
        check_new_items(&id, generation, &wv);
    }
}

/// いいねした投稿の保存がオンのカラムから、いいねした投稿を受け取って保存する
pub(super) fn save_liked() {
    let watched: Vec<_> = with(|h| {
        h.entries
            .iter()
            .filter(|e| e.column.save_liked && e.column.site.saves_liked())
            .filter(|e| e.on_screen && !e.suspended && !e.page.loading)
            .filter_map(|e| {
                e.view()
                    .map(|v| (e.column.id.clone(), e.column.site, v.wv.clone()))
            })
            .collect()
    });
    for (column, site, wv) in watched {
        unsafe {
            let _ = wv.ExecuteScript(
                &HSTRING::from(TAKE_LIKED_SCRIPT),
                &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                    let json = serde_json::from_str::<String>(&result).unwrap_or_default();
                    let Some(app) = super::app().filter(|_| err.is_ok()) else {
                        return Ok(());
                    };
                    for post in parse_liked(site, &json) {
                        let req = SaveRequest {
                            column: column.clone(),
                            post,
                            selection: SaveSelection::Liked,
                        };
                        media::request_save(&app, req);
                    }
                    Ok(())
                })),
            );
        }
    }
}

fn check_new_items(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    let id = id.clone();
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(scheduler::NEW_ITEMS_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                let Some(count) = err
                    .is_ok()
                    .then(|| scheduler::parse_count(&result))
                    .flatten()
                else {
                    return Ok(());
                };
                let seen = with(|h| {
                    let e = h.entry_mut(&id)?;
                    if !e.view().is_some_and(|v| v.generation == generation) {
                        return None;
                    }
                    let notify = e.column.notify;
                    let mut o = scheduler::observe(&mut e.timer, count, notify);
                    e.page.new_items = o.count;
                    let column = e.column.clone();
                    let now = std::time::Instant::now();
                    o.notify = o.notify && h.announced.admit(&column, o.count, now);
                    if o.notify {
                        h.held.retain(|held| held != &id);
                        if h.is_quiet() {
                            h.held.push(id.clone());
                            o.notify = false;
                        }
                    }
                    Some(o)
                });
                if let Some(o) = seen {
                    emit_status(&id);
                    if o.notify {
                        if let Some(app) = super::app() {
                            super::notify::show(&app, &id, o.count);
                        }
                    }
                }
                Ok(())
            })),
        );
    }
}
