//! アプリの更新（architecture.md §4.8）。起動時に新しい版を探し、利用者が押したら入れ替えて起動し直す。

mod exe;
mod fetch;
mod later;
mod release;

use std::path::PathBuf;
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::ipc::{event, UpdateState};
use crate::lang::tr;
use crate::paths;
use crate::state::AppState;
use exe::ExePaths;
use fetch::Source;
pub use release::Version;

/// 新しい版が起動してすぐ落ちたとき、手で戻せるように、前の exe をしばらく残す
const KEEP_OLD: Duration = Duration::from_secs(60);
const DRAFT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error(
        "{}",
        tr(
            "開発用のビルドでは確認できません",
            "Development builds can’t check for updates"
        )
    )]
    NoSource,
    #[error("{}", tr!("サーバーが {0} を返しました", "The server returned {0}", .0))]
    Status(u16),
    #[error("{}", tr!("通信に失敗しました（{0}）", "Network error ({0})", .0))]
    Network(String),
    #[error(
        "{}",
        tr(
            "ダウンロードしたファイルが、リリースのものと一致しません",
            "The downloaded file doesn’t match the release"
        )
    )]
    Checksum,
    #[error("{}", tr("snacchi.exe のあるフォルダに書き込めません。書き込めるフォルダに移動してください", "Can’t write to the folder that contains snacchi.exe. Move snacchi.exe to a folder you can write to."))]
    NotWritable,
    #[error("{}", tr!("ファイルに書き込めませんでした（{0}）", "Couldn’t write the file ({0})", .0))]
    Write(String),
    #[error("{}", tr!("snacchi.exe を置き換えられませんでした（{0}）", "Couldn’t replace snacchi.exe ({0})", .0))]
    Replace(String),
    #[error("{}", tr!("snacchi.exe を置き換えられませんでした。{0} の名前を snacchi.exe に戻してください", "Couldn’t replace snacchi.exe. Rename {0} back to snacchi.exe.", .0.display()))]
    ExeMissing(PathBuf),
}

#[derive(Default)]
pub struct Updater {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    state: UpdateState,
    found: Option<Version>,
    /// `.new` に確かめ終えた exe がある
    ready: bool,
    /// 終わるときに、置き換えた exe を起動する
    relaunch: bool,
}

impl Updater {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn state(&self) -> UpdateState {
        self.lock().state.clone()
    }
}

fn set(app: &AppHandle, state: UpdateState) {
    app.state::<Updater>().lock().state = state.clone();
    let _ = app.emit(event::UPDATE, state);
}

/// 起動時に 1 度だけ。見つからないときと、確かめられないときは何も出さない
pub fn init(app: &AppHandle) {
    let Some(source) = Source::from_env() else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        let paths = ExePaths::current();
        if let Ok(p) = &paths {
            let _ = exe::remove(&p.new); // 前の起動の書きかけ
        }
        if let Ok(Some(version)) = source.latest(Version::current()) {
            let postponed = later_path(&app).and_then(|p| later::load(&p));
            offer(&app, version, postponed != Some(version));
        }
        std::thread::sleep(KEEP_OLD);
        if let Ok(p) = &paths {
            // 待っている間に置き換えたら、`.old` はいま動いている exe なので消せずに残る
            let _ = exe::remove(&p.old);
        }
    });
}

/// 見つけた版を出す。先に見つけた版の更新が始まっているか、ダイアログの答えを待っていれば、変えない
fn offer(app: &AppHandle, version: Version, ask: bool) {
    let state = {
        let updater = app.state::<Updater>();
        let mut g = updater.lock();
        if !matches!(
            g.state,
            UpdateState::None | UpdateState::Available { ask: false, .. }
        ) {
            return;
        }
        g.found = Some(version);
        g.state = UpdateState::Available {
            version: version.to_string(),
            ask,
        };
        g.state.clone()
    };
    let _ = app.emit(event::UPDATE, state);
}

/// 設定の「更新を確認」。見つけたら、ダイアログは出さずに更新のボタンを出し、`true` を返す。通信が終わるまで戻らない
pub fn check_now(app: &AppHandle) -> Result<bool, UpdateError> {
    let source = Source::from_env().ok_or(UpdateError::NoSource)?;
    let found = source.latest(Version::current())?;
    if let Some(version) = found {
        offer(app, version, false);
    }
    Ok(found.is_some())
}

fn later_path(app: &AppHandle) -> Option<PathBuf> {
    paths::config_root(app).ok().map(|root| later::path(&root))
}

/// 「あとで」。この版は、もうダイアログで知らせない。更新のボタンは残る
pub fn postpone(app: &AppHandle) {
    let (version, state) = {
        let updater = app.state::<Updater>();
        let mut g = updater.lock();
        let Some(version) = g.found else { return };
        let UpdateState::Available { ask, .. } = &mut g.state else {
            return;
        };
        *ask = false;
        (version, g.state.clone())
    };
    if let Some(path) = later_path(app) {
        let _ = later::save(&path, version); // 書けなければ、次の起動でまた出るだけ
    }
    let _ = app.emit(event::UPDATE, state);
}

/// 更新する。書きかけの文があれば `Draft` にして止まり、`lose_drafts` で呼び直されたら続ける
pub fn start(app: &AppHandle, lose_drafts: bool) {
    let version = {
        let updater = app.state::<Updater>();
        let mut g = updater.lock();
        let Some(version) = g.found else { return };
        if matches!(g.state, UpdateState::Downloading { .. }) {
            return;
        }
        // 2 度押されても 1 つだけ走るように、鍵を持っている間に変える
        g.state = UpdateState::Downloading {
            version: version.to_string(),
            percent: 0,
        };
        version
    };
    set(app, app.state::<Updater>().state());
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = run(&app, version, lose_drafts) {
            fail(&app, version, e);
        }
    });
}

fn fail(app: &AppHandle, version: Version, e: UpdateError) {
    app.state::<Updater>().lock().ready = false;
    set(
        app,
        UpdateState::Failed {
            version: version.to_string(),
            message: e.to_string(),
        },
    );
}

fn run(app: &AppHandle, version: Version, lose_drafts: bool) -> Result<(), UpdateError> {
    let paths = ExePaths::current().map_err(|e| UpdateError::Write(e.to_string()))?;
    if !app.state::<Updater>().lock().ready {
        let Some(source) = Source::from_env() else {
            return Ok(());
        };
        source.download(version, &paths, &mut |percent| {
            set(
                app,
                UpdateState::Downloading {
                    version: version.to_string(),
                    percent,
                },
            )
        })?;
        app.state::<Updater>().lock().ready = true;
    }
    crate::media::wait_for_saves();
    if !lose_drafts && has_draft(app) {
        set(
            app,
            UpdateState::Draft {
                version: version.to_string(),
            },
        );
        return Ok(());
    }
    exe::swap(&paths)?;
    let _ = app.state::<AppState>().flush();
    app.state::<Updater>().lock().relaunch = true;
    app.exit(0);
    Ok(())
}

/// 答えないページは待ち続けない
fn has_draft(app: &AppHandle) -> bool {
    let (tx, rx) = mpsc::channel();
    let asked = app.run_on_main_thread(move || crate::site_host::ask_drafts(&tx));
    asked.is_ok()
        && std::iter::from_fn(|| rx.recv_timeout(DRAFT_TIMEOUT).ok()).any(|has_draft| has_draft)
}

/// アプリが終わるときに呼ぶ。置き換えていれば、新しい exe を起動する
pub fn relaunch(app: &AppHandle) {
    if !std::mem::take(&mut app.state::<Updater>().lock().relaunch) {
        return;
    }
    let Ok(paths) = ExePaths::current() else {
        return;
    };
    // 起動のときに渡された URL を、また開かないように、引数は引き継がない
    let run = || std::process::Command::new(&paths.exe).spawn();
    if run().is_err() && exe::roll_back(&paths).is_ok() {
        let _ = run();
    }
}
