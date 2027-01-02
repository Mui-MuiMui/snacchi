//! 「あとで見る」（architecture.md §4.11）と、プロファイル（§4.13）を、同じネットワークにいるスマホとそろえる。PC は待つ側で、自分からは探さない。
//!
//! つないだ端末と鍵は、`workspace.json` の隣の `sync.json` に置く。鍵を外に出さないため、設定の書き出しには入れない。

mod server;
mod wire;

pub use server::Theirs;

use std::collections::BTreeSet;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use base64::prelude::{Engine, BASE64_URL_SAFE_NO_PAD};
use qrcode::{Color, EcLevel, QrCode};
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};

use crate::ipc::{event, SyncDevice, SyncQr, SyncState};
use crate::lang::tr;
use crate::read_later::{now, ReadLater};
use crate::state::set_aside;
use crate::update::Version;
use crate::workspace::{self, SharedProfile};
use wire::{Channel, Greeting, Key};

/// 最初に試すポート。使われていれば、空いているものを選ぶ
const PORT: u16 = 47615;
/// スマホから届く名前とバージョンの長さの上限
const MAX_NAME: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Device {
    id: String,
    name: String,
    #[serde(with = "key_text")]
    key: Key,
    /// UNIX 時間の秒
    last_sync: Option<u64>,
    /// 前の通信でスマホが名乗ったバージョン。空は、名乗らない 1.3.0 以前。1.4.0 にしてから通信していなければ `None`
    #[serde(default)]
    version: Option<String>,
    /// 前の同期で、スマホにあったプロファイル
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    profiles: Vec<SharedProfile>,
    /// 前の同期で、開いているスマホが知らせを待っていたところ。1.3.1 までのスマホにはない
    #[serde(default, skip_serializing_if = "Option::is_none")]
    address: Option<SocketAddr>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Saved {
    on: bool,
    port: u16,
    devices: Vec<Device>,
}

mod key_text {
    use super::{Engine, Key, BASE64_URL_SAFE_NO_PAD};
    use serde::{de::Error, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(key: &Key, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64_URL_SAFE_NO_PAD.encode(key))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
        let bytes = BASE64_URL_SAFE_NO_PAD.decode(String::deserialize(d)?);
        let bytes = bytes.map_err(Error::custom)?;
        bytes.try_into().map_err(|_| Error::custom("key"))
    }
}

/// QR コードを出している間だけ、つなげる端末
struct Pending {
    id: String,
    key: Key,
}

pub struct Sync {
    path: PathBuf,
    inner: Mutex<Inner>,
}

struct Inner {
    saved: Saved,
    pending: Option<Pending>,
    listening: Vec<JoinHandle<()>>,
    error: Option<String>,
}

impl Sync {
    pub fn load(config_root: &Path) -> Self {
        let path = workspace::workspace_path(config_root).with_file_name("sync.json");
        let (saved, error) = match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(saved) => (saved, None),
                Err(_) => {
                    set_aside(&path);
                    let message = tr(
                        "同期の設定を読み込めませんでした。もう一度スマホをつないでください",
                        "Couldn’t read the sync settings. Connect your phone again.",
                    );
                    (Saved::default(), Some(message.to_string()))
                }
            },
            Err(_) => (Saved::default(), None),
        };
        Self {
            path,
            inner: Mutex::new(Inner {
                saved,
                pending: None,
                listening: vec![],
                error,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 書けたときだけ変える
    fn change(&self, inner: &mut Inner, edit: impl FnOnce(&mut Saved)) -> io::Result<()> {
        let mut next = inner.saved.clone();
        edit(&mut next);
        workspace::write_atomically(&self.path, &serde_json::to_vec_pretty(&next)?)?;
        inner.saved = next;
        Ok(())
    }

    pub fn state(&self) -> SyncState {
        let g = self.lock();
        let devices = g.saved.devices.iter().map(|d| SyncDevice {
            id: d.id.clone(),
            name: d.name.clone(),
            last_sync: d.last_sync,
            version_gap: d.version.as_deref().and_then(version_gap),
        });
        SyncState {
            on: g.saved.on,
            error: g.error.clone(),
            devices: devices.collect(),
            qr: g.pending.as_ref().map(|p| qr(&code(p, g.saved.port))),
            profiles: if g.saved.on {
                let all = g.saved.devices.iter().flat_map(|d| &d.profiles);
                all.cloned().collect()
            } else {
                vec![]
            },
        }
    }

    /// 削除を伝える端末。同期を使っていなければ空で、削除の記録は残さない
    pub fn devices(&self) -> BTreeSet<String> {
        let g = self.lock();
        let on = g.saved.on.then_some(&g.saved.devices);
        on.into_iter().flatten().map(|d| d.id.clone()).collect()
    }

    /// 鍵を持つ端末からの `hello` なら、その端末の ID と、返すもの
    fn answer(&self, hello: &[u8]) -> Option<(String, Greeting, Channel)> {
        let g = self.lock();
        let random = wire::random();
        let known = g.saved.devices.iter().map(|d| (&d.id, &d.key));
        let pending = g.pending.iter().map(|p| (&p.id, &p.key));
        known.chain(pending).find_map(|(id, key)| {
            let (here, channel) = wire::answer(key, hello, random)?;
            Some((id.clone(), here, channel))
        })
    }

    /// 端末と話が通じた。QR コードを読み取った端末なら、つないだ端末に加える。もうつないでいない端末なら `false`
    fn met(&self, id: &str, name: &str, version: &str) -> io::Result<bool> {
        let mut g = self.lock();
        let name: String = name.chars().take(MAX_NAME).collect();
        if let Some(p) = g.pending.take_if(|p| p.id == id) {
            let device = Device {
                id: p.id,
                name,
                key: p.key,
                last_sync: None,
                version: None,
                profiles: vec![],
                address: None,
            };
            self.change(&mut g, |s| s.devices.push(device))?;
        }
        drop(g);
        self.heard_version(id, version)
    }

    /// つないだ端末がいま使っているバージョンを覚える。もうつないでいない端末なら `false`
    fn heard_version(&self, id: &str, version: &str) -> io::Result<bool> {
        let mut g = self.lock();
        let version: String = version.chars().take(MAX_NAME).collect();
        let Some(old) = g.saved.devices.iter().find(|d| d.id == id) else {
            return Ok(false);
        };
        if old.version.as_ref() != Some(&version) {
            self.change(&mut g, |s| {
                for d in s.devices.iter_mut().filter(|d| d.id == id) {
                    d.version = Some(version.clone());
                }
            })?;
        }
        Ok(true)
    }

    /// スマホにあるプロファイルを覚える
    fn heard_profiles(&self, id: &str, profiles: &[SharedProfile]) -> io::Result<()> {
        let mut g = self.lock();
        let device = g.saved.devices.iter().find(|d| d.id == id);
        if device.is_none_or(|d| d.profiles == profiles) {
            return Ok(());
        }
        self.change(&mut g, |s| {
            for d in s.devices.iter_mut().filter(|d| d.id == id) {
                d.profiles = profiles.to_vec();
            }
        })
    }

    /// まだ一度も、終わりまで同期していない端末か
    fn is_new(&self, id: &str) -> bool {
        let g = self.lock();
        let mut all = g.saved.devices.iter();
        all.any(|d| d.id == id && d.last_sync.is_none())
    }

    /// 知らせを送る相手と、その鍵
    fn listeners(&self) -> Vec<(SocketAddr, Key)> {
        let g = self.lock();
        let on = g.saved.on.then_some(&g.saved.devices);
        let all = on.into_iter().flatten();
        all.filter_map(|d| Some((d.address?, d.key))).collect()
    }

    fn finished(&self, id: &str, address: Option<SocketAddr>) -> io::Result<()> {
        self.change(&mut self.lock(), |s| {
            for d in s.devices.iter_mut().filter(|d| d.id == id) {
                d.last_sync = Some(now());
                d.address = address;
            }
        })
    }
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            on: false,
            port: PORT,
            devices: vec![],
        }
    }
}

/// 起動したとき。オンなら、受け口を開ける
pub fn init(app: &AppHandle) {
    let sync = app.state::<Sync>();
    let mut g = sync.lock();
    if g.saved.on {
        listen(app, &sync, &mut g);
        drop(g);
        tell_phones(app);
    }
}

/// PC で変えたことを、いま snacchi を開いているスマホに知らせる。スマホはそれを見て同期を始める。
/// 届いたかどうかは確かめない。開いていなければ、次に開いたときに同期する
pub fn tell_phones(app: &AppHandle) {
    let to = app.state::<Sync>().listeners();
    if to.is_empty() {
        return;
    }
    let news = to
        .into_iter()
        .map(|(at, key)| (at, wire::news(&key, now(), wire::random())));
    let news: Vec<_> = news.collect();
    tauri::async_runtime::spawn(async move {
        let socket = tokio::net::UdpSocket::bind((own_address(), 0)).await?;
        // 届かないことがあるので 2 回送る。スマホは、同じものを 2 回受け取っても 1 回だけ使う
        for wait in [0, 500] {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            for (at, bytes) in &news {
                let _ = socket.send_to(bytes, at).await;
            }
        }
        io::Result::Ok(())
    });
}

pub fn set_on(app: &AppHandle, on: bool) -> io::Result<()> {
    let sync = app.state::<Sync>();
    let mut g = sync.lock();
    sync.change(&mut g, |s| s.on = on)?;
    g.pending = None;
    g.error = None;
    let old = std::mem::take(&mut g.listening);
    drop(g);
    // 同じポートをすぐ開き直せるように、閉じるまで待つ
    for task in old {
        task.abort();
        let _ = tauri::async_runtime::block_on(task);
    }
    if on {
        listen(app, &sync, &mut sync.lock());
        return Ok(());
    }
    app.state::<ReadLater>().forget_deleted()
}

fn listen(app: &AppHandle, sync: &Sync, g: &mut Inner) {
    let opened = open(g.saved.port).or_else(|e| {
        // つないだスマホがあれば、ポートを変えると見つけてもらえなくなる
        let new = g.saved.devices.is_empty().then(|| open(0));
        new.unwrap_or(Err(e))
    });
    let started = opened.and_then(|(tcp, udp)| {
        let port = tcp.local_addr()?.port();
        if port != g.saved.port {
            sync.change(g, |s| s.port = port)?;
        }
        g.listening = server::start(app, tcp, udp);
        Ok(())
    });
    if let Err(e) = started {
        g.error = Some(tr!(
            "スマホからの通信を受け取れません：{e}",
            "Can’t receive connections from your phone: {e}"
        ));
    }
}

/// 動作確認では、この PC の中だけで通信する
fn own_address() -> Ipv4Addr {
    match test_host() {
        Some(_) => Ipv4Addr::LOCALHOST,
        None => Ipv4Addr::UNSPECIFIED,
    }
}

/// 同じ番号のポートを、TCP と UDP の両方で開ける
fn open(port: u16) -> io::Result<(TcpListener, UdpSocket)> {
    let address = own_address();
    let tcp = TcpListener::bind((address, port))?;
    let udp = UdpSocket::bind((address, tcp.local_addr()?.port()))?;
    tcp.set_nonblocking(true)?;
    udp.set_nonblocking(true)?;
    Ok((tcp, udp))
}

pub fn show_qr(app: &AppHandle, show: bool) {
    let sync = app.state::<Sync>();
    let mut g = sync.lock();
    let show = show && g.saved.on && g.error.is_none();
    g.pending = show.then(|| Pending {
        id: wire::random::<8>().map(|b| format!("{b:02x}")).concat(),
        key: wire::random(),
    });
    if let (Some(p), Some(_)) = (&g.pending, test_host()) {
        eprintln!("SYNC {}", code(p, g.saved.port));
    }
}

pub fn remove_device(app: &AppHandle, id: &str) -> io::Result<()> {
    let sync = app.state::<Sync>();
    sync.change(&mut sync.lock(), |s| s.devices.retain(|d| d.id != id))?;
    app.state::<ReadLater>().forget_device(id)
}

pub fn emit(app: &AppHandle) {
    let _ = app.emit(event::SYNC, app.state::<Sync>().state());
}

/// QR コードの中身。`snacchi-sync:1:<ポート>:<鍵>:<PC のアドレス>,<アドレス>`
fn code(p: &Pending, port: u16) -> String {
    let hosts: Vec<String> = match test_host() {
        Some(host) => vec![host],
        None => addresses().iter().map(Ipv4Addr::to_string).collect(),
    };
    let key = BASE64_URL_SAFE_NO_PAD.encode(p.key);
    format!("snacchi-sync:1:{port}:{key}:{}", hosts.join(","))
}

/// この PC の、家の中などで使うアドレス。取れなくても、スマホは呼びかけて探せる
fn addresses() -> Vec<Ipv4Addr> {
    let found = (computer_name(), 0).to_socket_addrs();
    let v4 = found.into_iter().flatten().filter_map(|a| match a.ip() {
        std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip),
        _ => None,
    });
    v4.take(4).collect()
}

/// スマホとバージョンが違えば、どちらを更新すればよいか。Android 版の `versionGap` と同じ決まり
fn version_gap(phone: &str) -> Option<String> {
    let pc = Version::current();
    let (phone, phone_is_old) = if phone.is_empty() {
        (tr("1.3.0 以前", "1.3.0 or earlier").to_string(), true)
    } else {
        let v = Version::parse(phone).filter(|v| *v != pc)?;
        (v.to_string(), v < pc)
    };
    Some(if phone_is_old {
        tr!(
            "バージョンが違います（PC：{pc}、スマホ：{phone}）。スマホの snacchi を更新してください",
            "Versions don’t match (PC: {pc}, phone: {phone}). Update snacchi on your phone."
        )
    } else {
        tr!(
            "バージョンが違います（PC：{pc}、スマホ：{phone}）。PC の snacchi を更新してください",
            "Versions don’t match (PC: {pc}, phone: {phone}). Update snacchi on your PC."
        )
    })
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())
}

/// 動作確認では、ほかの端末から届かないように、この PC の中だけで待つ。値は QR コードに入れるアドレス（エミュレーターからは 10.0.2.2）
fn test_host() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var("SNACCHI_SYNC_HOST").ok()
    } else {
        None
    }
}

/// 暗いマスを 1 つの SVG のパスにする
fn qr(text: &str) -> SyncQr {
    let code =
        QrCode::with_error_correction_level(text, EcLevel::M).expect("QR コードに収まる長さ");
    let size = code.width();
    let dark = code.to_colors().into_iter().enumerate();
    let path = dark
        .filter(|(_, c)| *c == Color::Dark)
        .map(|(i, _)| format!("M{} {}h1v1h-1z", i % size, i / size))
        .collect();
    SyncQr {
        size: u32::try_from(size).expect("QR コードは 177 マスまで"),
        path,
    }
}
