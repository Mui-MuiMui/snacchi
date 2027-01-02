//! スマホからの通信を受ける（architecture.md §4.11）。

use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::async_runtime::{spawn, JoinHandle};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::{sleep, timeout};

use super::wire::GREETING;
use super::{computer_name, Sync};
use crate::ipc::event;
use crate::read_later::{now, LaterList, ReadLater, Shared};
use crate::update::Version;
use crate::workspace::{read_shared, SharedProfile, SyncChoices};

/// これより時計がずれていると、追加と削除のどちらが新しいか決められない
const MAX_CLOCK_GAP_SECS: u64 = 5 * 60;
/// 鍵を持つ相手かどうかが分かるまで待つ時間
const GREETING_TIME: Duration = Duration::from_secs(5);
/// 1 回の同期にかける時間の上限
const SESSION_TIME: Duration = Duration::from_secs(120);
/// 同時に受ける数の上限
const MAX_SESSIONS: usize = 8;
const MAX_THUMB: usize = 1024 * 1024;

/// スマホ → PC の 1 つ目
#[derive(Serialize, Deserialize)]
struct Request {
    now: u64,
    name: String,
    /// スマホの snacchi のバージョン。1.3.0 までは送らない
    #[serde(default)]
    version: String,
    #[serde(flatten)]
    list: Shared,
    /// 1.3.1 までのスマホは送らない
    #[serde(default)]
    profiles: Option<Vec<serde_json::Value>>,
    /// 1.3.1 までのスマホは送らない
    #[serde(default)]
    sync: Option<SyncChoices>,
    /// 開いている間、知らせを待つポート。1.3.1 までのスマホは送らない
    #[serde(default)]
    listen: Option<u16>,
}

/// 読めない `Request` からも、バージョンだけは読む
#[derive(Default, Deserialize)]
struct Named {
    #[serde(default)]
    version: String,
}

/// PC → スマホの 1 つ目。`version` は、中身を読めないスマホにも分かるように、どの返事にも付ける
#[derive(Serialize, Deserialize)]
struct Answer {
    #[serde(default)]
    version: String,
    #[serde(flatten)]
    reply: Reply,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Reply {
    Merged {
        name: String,
        #[serde(flatten)]
        list: Shared,
        /// 画像がほしい投稿の URL
        want: Vec<String>,
        /// 1.3.1 までのスマホは読み飛ばす
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profiles: Option<Vec<SharedProfile>>,
        /// 1.3.1 までのスマホは読み飛ばす
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sync: Option<SyncChoices>,
    },
    /// 時計が合っていないので、何もしなかった
    ClockGap { now: u64 },
    /// 送られたものを読めないので、何もしなかった。どちらかのバージョンが古い
    Unreadable,
}

impl Reply {
    fn into_bytes(self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&Answer {
            version: Version::current().to_string(),
            reply: self,
        })
    }
}

/// スマホ → PC の 2 つ目。`Merged` の一覧を保存し終えた
#[derive(Serialize, Deserialize)]
struct Done {
    want: Vec<String>,
}

/// 同期の途中で、枠の UI に知らせること
enum Told {
    List(LaterList),
    Devices,
}

pub fn start(app: &AppHandle, tcp: TcpListener, udp: UdpSocket) -> Vec<JoinHandle<()>> {
    let finder = {
        let app = app.clone();
        spawn(async move {
            let Ok(udp) = tokio::net::UdpSocket::from_std(udp) else {
                return;
            };
            let mut hello = [0; GREETING + 1];
            loop {
                let Ok((len, from)) = udp.recv_from(&mut hello).await else {
                    // 前に返した相手がいなくなったときなど。続けて失敗しても、空回りしない
                    sleep(Duration::from_secs(1)).await;
                    continue;
                };
                if let Some((_, here, _)) = app.state::<Sync>().answer(&hello[..len]) {
                    let _ = udp.send_to(&here, from).await;
                }
            }
        })
    };
    let app = app.clone();
    let sessions = spawn(async move {
        static OPEN: AtomicUsize = AtomicUsize::new(0);
        let Ok(tcp) = tokio::net::TcpListener::from_std(tcp) else {
            return;
        };
        loop {
            let Ok((stream, from)) = tcp.accept().await else {
                sleep(Duration::from_secs(1)).await;
                continue;
            };
            if OPEN.load(Ordering::Relaxed) >= MAX_SESSIONS {
                continue;
            }
            OPEN.fetch_add(1, Ordering::Relaxed);
            let app = app.clone();
            spawn(async move {
                let tell = |told| match told {
                    Told::List(view) => {
                        let _ = app.emit(event::READ_LATER, view);
                    }
                    Told::Devices => super::emit(&app),
                };
                let (sync, list) = (app.state::<Sync>(), app.state::<ReadLater>());
                let share = |theirs: Option<Theirs>| {
                    let (tx, rx) = tokio::sync::oneshot::channel();
                    let main = app.clone();
                    // WebView への反映は、メインスレッドでしかできない
                    let _ = app.run_on_main_thread(move || {
                        let _ = tx.send(crate::commands::take_shared(&main, theirs));
                    });
                    async { rx.await.ok() }
                };
                // 途中で切れても、次の同期で同じところからやり直せる
                let _ = timeout(
                    SESSION_TIME,
                    session(Some(from.ip()), stream, &sync, &list, share, tell),
                )
                .await;
                OPEN.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
    vec![finder, sessions]
}

/// スマホから届いた、何を同期するかとプロファイル。PC のものも同じ形
pub type Theirs = (SyncChoices, Vec<SharedProfile>);

/// `from` はスマホのアドレス。`share` は、スマホのプロファイルとそろえて、PC のものを返す
async fn session<F: Future<Output = Option<Theirs>>>(
    from: Option<IpAddr>,
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    sync: &Sync,
    list: &ReadLater,
    share: impl Fn(Option<Theirs>) -> F,
    tell: impl Fn(Told),
) -> io::Result<()> {
    let mut hello = [0; GREETING];
    timeout(GREETING_TIME, stream.read_exact(&mut hello)).await??;
    let Some((id, here, mut channel)) = sync.answer(&hello) else {
        return Ok(());
    };
    stream.write_all(&here).await?;

    let asked = channel.receive(&mut stream).await?;
    let Ok(request) = serde_json::from_slice::<Request>(&asked) else {
        let phone: Named = serde_json::from_slice(&asked).unwrap_or_default();
        sync.heard_version(&id, &phone.version)?;
        tell(Told::Devices);
        let reply = Reply::Unreadable.into_bytes()?;
        channel.send(&mut stream, &reply).await?;
        return stream.shutdown().await;
    };
    if request.now.abs_diff(now()) > MAX_CLOCK_GAP_SECS {
        let reply = Reply::ClockGap { now: now() }.into_bytes()?;
        channel.send(&mut stream, &reply).await?;
        return stream.shutdown().await;
    }
    if !sync.met(&id, &request.name, &request.version)? {
        return Ok(());
    }
    let theirs = request.profiles.as_deref().map(read_shared);
    if let Some(theirs) = &theirs {
        // 覚えられなくても、「あとで見る」の同期は続ける。次の同期でまた届く
        let _ = sync.heard_profiles(&id, theirs);
    }
    tell(Told::Devices);
    let new = sync.is_new(&id);
    let settle = |choices: SyncChoices| {
        if new {
            choices.without_deletions()
        } else {
            choices
        }
    };
    let Some((choices, profiles)) = share(request.sync.map(settle).zip(theirs)).await else {
        return Ok(());
    };
    let choices = settle(choices);

    let merged = if choices.later.on {
        let mut others = sync.devices();
        others.remove(&id);
        let merged = list.merge(&id, &others, &request.list)?;
        tell(Told::List(merged.view));
        (merged.reply, merged.want)
    } else {
        Default::default()
    };
    let (shared, want) = merged;
    let sent = shared.deleted.clone();
    let reply = Reply::Merged {
        name: computer_name(),
        list: shared,
        want: want.clone(),
        profiles: Some(profiles),
        sync: Some(choices),
    };
    channel.send(&mut stream, &reply.into_bytes()?).await?;

    let done: Done = serde_json::from_slice(&channel.receive(&mut stream).await?)?;
    list.delivered(&id, &sent)?;
    let address = from.zip(request.listen).map(SocketAddr::from);
    sync.finished(&id, address)?;
    tell(Told::Devices);

    // 画像は 1 枚ずつ、頼んだ順に送り合う。なければ空
    let mut shown = None;
    for url in &want {
        let jpeg = channel.receive(&mut stream).await?;
        if jpeg.starts_with(&[0xff, 0xd8]) && jpeg.len() <= MAX_THUMB {
            shown = list.set_thumb(url, &jpeg)?.or(shown);
        }
    }
    if let Some(view) = shown {
        tell(Told::List(view));
    }
    for url in &done.want {
        let jpeg = list.thumb_of(url).unwrap_or_default();
        channel.send(&mut stream, &jpeg).await?;
    }
    stream.shutdown().await
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::{Path, PathBuf};

    use serde_json::json;
    use tauri::async_runtime::block_on;

    use super::super::wire::{phone, Channel, Key};
    use super::super::Pending;
    use super::*;
    use crate::read_later::{Gone, TagEdit};
    use crate::state::AppState;
    use crate::workspace::{SiteId, WorkspaceCommand};

    const KEY: Key = [7; 32];
    const URL: &str = "https://x.com/a/status/1";
    const JPEG: &[u8] = &[0xff, 0xd8, 1, 2, 3];

    fn root(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-sync")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// QR コードを出しているところ
    fn pc(name: &str) -> (Sync, ReadLater, PathBuf) {
        let dir = root(name);
        let sync = Sync::load(&dir);
        let mut g = sync.lock();
        g.saved.on = true;
        g.pending = Some(Pending {
            id: "d1".into(),
            key: KEY,
        });
        drop(g);
        (sync, ReadLater::load(&dir), dir)
    }

    fn post(url: &str, saved_at: u64, thumb: Option<&str>) -> serde_json::Value {
        json!({ "site": "x", "url": url, "account": "a", "text": null, "thumb": thumb, "saved_at": saved_at })
    }

    fn list(posts: Vec<serde_json::Value>, deleted: &[(&str, u64)]) -> Shared {
        let deleted = deleted.iter().map(|(url, at)| Gone {
            url: url.to_string(),
            at: *at,
        });
        Shared {
            posts,
            deleted: deleted.collect(),
        }
    }

    type End = tokio::io::DuplexStream;

    async fn call(end: &mut End, key: &Key) -> Option<Channel> {
        end.write_all(&phone::hello(key, &[9; 16])).await.unwrap();
        let mut here = [0; GREETING];
        end.read_exact(&mut here).await.ok()?;
        phone::open(key, &[9; 16], &here)
    }

    async fn ask(end: &mut End, channel: &mut Channel, now: u64, list: Shared) -> Reply {
        let request = json!({ "now": now, "name": "Pixel", "version": Version::current().to_string(),
            "posts": list.posts, "deleted": list.deleted });
        ask_raw(end, channel, &request).await
    }

    async fn ask_raw(end: &mut End, channel: &mut Channel, request: &serde_json::Value) -> Reply {
        let request = serde_json::to_vec(request).unwrap();
        channel.send(end, &request).await.unwrap();
        let answer: Answer = serde_json::from_slice(&channel.receive(end).await.unwrap()).unwrap();
        assert_eq!(answer.version, Version::current().to_string());
        answer.reply
    }

    /// スマホの側を `with` が動かす
    fn run<F: std::future::Future<Output = ()>>(
        sync: &Sync,
        posts: &ReadLater,
        with: impl FnOnce(End) -> F,
    ) -> bool {
        let (mine, theirs) = tokio::io::duplex(1 << 20);
        let changed = Cell::new(false);
        let tell = |told| {
            if matches!(told, Told::List(_)) {
                changed.set(true);
            }
        };
        block_on(async {
            let share = |_| async { Some((SyncChoices::default(), vec![])) };
            let _ = tokio::join!(session(None, theirs, sync, posts, share, tell), with(mine));
        });
        changed.get()
    }

    #[test]
    fn a_phone_that_read_the_code_shares_posts_pictures_and_deletions() {
        let (sync, posts, dir) = pc("share");
        let theirs = list(vec![post(URL, 100, Some("x.jpg"))], &[]);
        let changed = run(&sync, &posts, |mut end| async move {
            let mut c = call(&mut end, &KEY).await.unwrap();
            let Reply::Merged { want, list, .. } = ask(&mut end, &mut c, now(), theirs).await
            else {
                panic!("時計は合っている");
            };
            assert_eq!(want, [URL]);
            assert_eq!(list.posts.len(), 1);
            let done = serde_json::to_vec(&Done { want: vec![] }).unwrap();
            c.send(&mut end, &done).await.unwrap();
            c.send(&mut end, JPEG).await.unwrap();
        });
        assert!(changed);
        assert_eq!(posts.thumb_of(URL).unwrap(), JPEG);
        let state = Sync::load(&dir).state();
        assert_eq!(state.devices[0].name, "Pixel");
        assert!(state.devices[0].last_sync.is_some());
        assert_eq!(state.devices[0].version_gap, None);
        assert!(sync.state().qr.is_none());

        // PC で削除すると、受け取ったと分かるまで伝え続け、分かったら記録を消す
        posts.remove(URL, sync.devices()).unwrap();
        for finish in [false, true, true] {
            let left = posts.merge("d1", &Default::default(), &Shared::default());
            let waiting = left.unwrap().reply.deleted.len();
            run(&sync, &posts, |mut end| async move {
                let mut c = call(&mut end, &KEY).await.unwrap();
                let Reply::Merged { list, .. } =
                    ask(&mut end, &mut c, now(), Shared::default()).await
                else {
                    panic!("時計は合っている");
                };
                assert_eq!(list.deleted.len(), waiting);
                if finish {
                    let done = serde_json::to_vec(&Done { want: vec![] }).unwrap();
                    c.send(&mut end, &done).await.unwrap();
                }
            });
        }
        let left = posts.merge("d1", &Default::default(), &Shared::default());
        assert!(left.unwrap().reply.deleted.is_empty());
    }

    #[test]
    fn tags_cross_in_both_directions() {
        let (sync, posts, _) = pc("tags");
        posts
            .merge(
                "d1",
                &Default::default(),
                &list(vec![post(URL, 100, None)], &[]),
            )
            .unwrap();
        let create = TagEdit::Create {
            name: "PC のタグ".into(),
            post: Some(URL.into()),
        };
        posts.edit_tags(&create, Default::default()).unwrap();
        let mut tagged = post(URL, 100, None);
        tagged["edits"] = json!({ "tag:01": { "v": true, "at": 150 } });
        let tag = json!({ "site": "tag", "url": "tag:01", "saved_at": 150,
            "edits": { "name": { "v": "スマホのタグ", "at": 150 }, "used": { "v": true, "at": 150 } } });
        let theirs = list(vec![tagged, tag], &[]);
        run(&sync, &posts, |mut end| async move {
            let mut c = call(&mut end, &KEY).await.unwrap();
            let Reply::Merged { list, .. } = ask(&mut end, &mut c, now(), theirs).await else {
                panic!("時計は合っている");
            };
            let back = list.posts.iter().find(|p| p["url"] == URL).unwrap();
            assert_eq!(back["edits"].as_object().unwrap().len(), 2);
            assert_eq!(list.posts.iter().filter(|p| p["site"] == "tag").count(), 2);
        });
        let view = posts.view();
        assert_eq!(view.tags.len(), 2);
        assert_eq!(view.posts[0].tags.len(), 2);
    }

    #[test]
    fn a_phone_on_another_version_syncs_when_it_can_and_is_told_apart_when_it_cannot() {
        let (sync, posts, _) = pc("versions");
        let gap = || sync.state().devices[0].version_gap.clone();
        // 1.3.0 までのスマホは名乗らない。同期はできる
        run(&sync, &posts, |mut end| async move {
            let mut c = call(&mut end, &KEY).await.unwrap();
            let request = json!({ "now": now(), "name": "Pixel", "posts": [post(URL, 100, None)], "deleted": [] });
            let reply = ask_raw(&mut end, &mut c, &request).await;
            assert!(matches!(reply, Reply::Merged { .. }));
        });
        assert_eq!(posts.view().posts.len(), 1);
        assert!(gap()
            .unwrap()
            .ends_with("スマホの snacchi を更新してください"));

        // 送るものの形が変わった、先のバージョンのスマホ
        let changed = run(&sync, &posts, |mut end| async move {
            let mut c = call(&mut end, &KEY).await.unwrap();
            let request = json!({ "version": "999.0.0", "something": "new" });
            let reply = ask_raw(&mut end, &mut c, &request).await;
            assert!(matches!(reply, Reply::Unreadable));
        });
        assert!(!changed);
        let told = gap().unwrap();
        assert!(
            told.contains("スマホ：999.0.0") && told.ends_with("PC の snacchi を更新してください")
        );

        run(&sync, &posts, |mut end| async move {
            let mut c = call(&mut end, &KEY).await.unwrap();
            ask(&mut end, &mut c, now(), Shared::default()).await;
        });
        assert_eq!(gap(), None);
    }

    #[test]
    fn profiles_cross_and_an_older_phone_is_left_alone() {
        let (sync, posts, dir) = pc("profiles");
        posts
            .merge(
                "d1",
                &Default::default(),
                &list(vec![post(URL, 100, None)], &[]),
            )
            .unwrap();
        let state = AppState::load(&dir);
        let (site, name) = (SiteId::X, "PC だけ".to_string());
        let create = WorkspaceCommand::CreateProfile { site, name };
        state.apply(create).unwrap();
        let theirs = json!([
            { "site": "pommu", "name": "絵" },
            { "site": "bluesky", "name": "選んでいない" },
            { "site": "future_a", "name": "a" },
        ]);
        let choices = json!({
            "later": { "on": false, "at": now() },
            "profiles": { "on": true, "at": now() },
            "items": [{ "site": "pommu", "name": "絵", "state": "on", "at": now() }],
        });
        // 2 回目は、プロファイルを送らない 1.3.1 のスマホ
        for shares in [true, false] {
            let mut request = json!({ "now": now(), "name": "Pixel", "posts": [], "deleted": [] });
            if shares {
                request["profiles"] = theirs.clone();
                request["sync"] = choices.clone();
                request["listen"] = 47615.into();
            }
            let share = |theirs: Option<Theirs>| {
                assert_eq!(theirs.is_some(), shares);
                if let Some((choices, profiles)) = theirs {
                    state.take_shared(&choices, &profiles);
                }
                let mine = state.snapshot();
                async move { Some((mine.sync.clone(), mine.shared_profiles())) }
            };
            let (mut end, other) = tokio::io::duplex(1 << 20);
            let phone = async {
                let mut c = call(&mut end, &KEY).await.unwrap();
                let reply = ask_raw(&mut end, &mut c, &request).await;
                let done = serde_json::to_vec(&Done { want: vec![] }).unwrap();
                c.send(&mut end, &done).await.unwrap();
                drop(end);
                let Reply::Merged { profiles, list, .. } = reply else {
                    panic!("時計は合っている");
                };
                let names: Vec<_> = profiles.unwrap().into_iter().map(|p| p.name).collect();
                assert_eq!(names, ["PC だけ", "絵"]);
                assert!(list.posts.is_empty(), "「あとで見る」はオフ");
            };
            let from = Some([192, 168, 1, 2].into());
            block_on(async {
                let _ = tokio::join!(session(from, other, &sync, &posts, share, |_| ()), phone);
            });
            let columns = state.snapshot().columns;
            assert_eq!(columns.len(), 1);
            assert_eq!(columns[0].site, SiteId::Pommu);
            assert_eq!(Sync::load(&dir).state().profiles.len(), 2);
            let at: Vec<_> = sync.listeners().into_iter().map(|(at, _)| at).collect();
            let want = shares.then(|| ([192, 168, 1, 2], 47615).into());
            assert_eq!(at, Vec::from_iter(want));
        }
    }

    #[test]
    fn deletions_from_before_the_phone_was_connected_are_not_sent() {
        let (sync, posts, _) = pc("first");
        let deleted = json!({
            "later": { "on": true, "at": 0 }, "profiles": { "on": true, "at": 1 },
            "items": [{ "site": "x", "name": "a", "state": "deleted", "at": 5 }],
        });
        let choices: SyncChoices = serde_json::from_value(deleted.clone()).unwrap();
        // 2 回目からは伝わる
        for state in ["off", "deleted"] {
            let share = |theirs: Option<Theirs>| {
                let theirs = serde_json::to_value(theirs.unwrap().0).unwrap();
                assert_eq!(theirs["items"][0]["state"], state);
                let mine = choices.clone();
                async move { Some((mine, vec![])) }
            };
            let (mut end, other) = tokio::io::duplex(1 << 20);
            let phone = async {
                let mut c = call(&mut end, &KEY).await.unwrap();
                let request = json!({ "now": now(), "name": "Pixel", "posts": [], "deleted": [],
                    "profiles": [], "sync": deleted });
                let reply = ask_raw(&mut end, &mut c, &request).await;
                let Reply::Merged { sync, .. } = reply else {
                    panic!("時計は合っている");
                };
                let mine = serde_json::to_value(sync).unwrap();
                assert_eq!(mine["items"][0]["state"], state);
                let done = serde_json::to_vec(&Done { want: vec![] }).unwrap();
                c.send(&mut end, &done).await.unwrap();
                drop(end);
            };
            block_on(async {
                let _ = tokio::join!(session(None, other, &sync, &posts, share, |_| ()), phone);
            });
        }
    }

    #[test]
    fn a_stranger_and_a_wrong_clock_change_nothing() {
        let (sync, posts, _) = pc("refuse");
        run(&sync, &posts, |mut end| async move {
            assert!(call(&mut end, &[8; 32]).await.is_none());
        });
        let theirs = list(vec![post(URL, 100, None)], &[]);
        let changed = run(&sync, &posts, |mut end| async move {
            let mut c = call(&mut end, &KEY).await.unwrap();
            let late = now() - MAX_CLOCK_GAP_SECS - 5;
            let reply = ask(&mut end, &mut c, late, theirs).await;
            assert!(matches!(reply, Reply::ClockGap { .. }));
        });
        assert!(!changed);
        assert!(posts.view().posts.is_empty());
        assert!(sync.state().devices.is_empty());
        assert!(sync.state().qr.is_some());
    }
}
