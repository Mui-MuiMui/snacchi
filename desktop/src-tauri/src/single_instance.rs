//! 同じデータを使う snacchi を 1 つだけにする。2 つ目は、起動のときに渡された URL を動いているほうへ渡して終わる。
//!
//! 動いているかどうかは、名前付きのイベントがあるかで見る。受け渡しは、画面に出ないウィンドウへの `WM_COPYDATA`。
//! 相手が受け取ったと分かってから終わるので、渡したものがなくならない。

use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tauri::AppHandle;
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::CreateEventW,
        },
        UI::WindowsAndMessaging::*,
    },
};

use crate::lang::tr;
use crate::launch;

/// 起動の途中や終わりかけの相手を待つ時間
const WAIT: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_millis(50);
/// 受け取る文の長さの上限（UTF-16 の単位で）
const MAX_CHARS: usize = 8 * 1024;
const CLASS: PCWSTR = w!("SNACCHI_INSTANCE");

enum Claim {
    First(Instance),
    HandedOver,
    NoAnswer,
}

pub struct Instance {
    name: HSTRING,
    /// 作れなかったときと、手放したあとは `None`
    event: Mutex<Option<OwnedHandle>>,
    listener: Mutex<Option<(isize, JoinHandle<()>)>>,
    ending: Arc<AtomicBool>,
}

impl Instance {
    /// すでに動いていれば、`request` を渡して `None` を返す
    pub fn claim(name: &str, request: &str) -> Option<Self> {
        match Self::claim_within(name, request, WAIT) {
            Claim::First(instance) => Some(instance),
            Claim::HandedOver => None,
            Claim::NoAnswer => {
                let text = HSTRING::from(tr(
                    "起動中の snacchi が応答しないため、開けませんでした",
                    "Couldn’t open snacchi because the copy already running isn’t responding.",
                ));
                unsafe { MessageBoxW(None, &text, w!("snacchi"), MB_ICONWARNING) };
                None
            }
        }
    }

    fn claim_within(name: &str, request: &str, wait: Duration) -> Claim {
        let name = HSTRING::from(name);
        let since = Instant::now();
        loop {
            // 待っている間に相手が終わったら、こちらが 1 つ目になる
            if let Some(event) = own(&name) {
                return Claim::First(Self {
                    name,
                    event: Mutex::new(event),
                    listener: Mutex::default(),
                    ending: Arc::default(),
                });
            }
            if send(&name, request) {
                return Claim::HandedOver;
            }
            if since.elapsed() >= wait {
                return Claim::NoAnswer;
            }
            std::thread::sleep(RETRY);
        }
    }

    /// 2 つ目が渡してきたものを受け取り始める
    pub fn listen(&self, app: &AppHandle) {
        let app = app.clone();
        self.receive(move |text| launch::request(&app, launch::Request::from_text(text)));
    }

    fn receive(&self, on_request: impl Fn(String) + Send + 'static) {
        let name = self.name.clone();
        let receiver = Receiver {
            on_request: Box::new(on_request),
            ending: self.ending.clone(),
        };
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::spawn(move || run_window(&name, receiver, &tx));
        if let (Ok(Some(window)), Ok(mut listener)) = (rx.recv(), self.listener.lock()) {
            *listener = Some((window, thread));
        }
    }

    /// 終わり始めた。もう開けないので受け取らず、渡そうとしたほうを次の 1 つ目にする
    pub fn ending(&self) {
        self.ending.store(true, Ordering::SeqCst);
    }

    /// 次に起動するものが、1 つ目になれるようにする
    pub fn release(&self) {
        if let Some((window, thread)) = self.listener.lock().ok().and_then(|mut l| l.take()) {
            let sent = unsafe {
                PostMessageW(Some(HWND(window as _)), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok()
            };
            if sent {
                let _ = thread.join();
            }
        }
        if let Ok(mut event) = self.event.lock() {
            event.take();
        }
    }
}

/// 名前を自分のものにする。ほかが持っていれば `None`。イベントを作れなければ、1 つに絞らないで進む
fn own(name: &HSTRING) -> Option<Option<OwnedHandle>> {
    unsafe {
        let made = CreateEventW(None, false, false, &HSTRING::from(format!("Local\\{name}")));
        let taken = GetLastError() == ERROR_ALREADY_EXISTS;
        let event = made.ok().map(|h| OwnedHandle::from_raw_handle(h.0));
        (event.is_none() || !taken).then_some(event)
    }
}

/// 動いているほうに渡す。受け取ったら true
fn send(name: &HSTRING, request: &str) -> bool {
    let text: Vec<u16> = request.encode_utf16().collect();
    unsafe {
        let Ok(window) = FindWindowExW(Some(HWND_MESSAGE), None, CLASS, name) else {
            return false;
        };
        // 前面に出る権利は、利用者が今起動したこちらにある
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let data = COPYDATASTRUCT {
            dwData: 0,
            cbData: (text.len() * 2) as u32,
            lpData: text.as_ptr() as *mut _,
        };
        let mut received = 0;
        SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&raw const data as isize),
            SMTO_ABORTIFHUNG,
            WAIT.as_millis() as u32,
            Some(&mut received),
        );
        received == 1
    }
}

struct Receiver {
    on_request: Box<dyn Fn(String) + Send>,
    ending: Arc<AtomicBool>,
}

fn run_window(name: &HSTRING, receiver: Receiver, ready: &mpsc::Sender<Option<isize>>) {
    unsafe {
        let made = GetModuleHandleW(None).and_then(|module| {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: module.into(),
                lpszClassName: CLASS,
                ..Default::default()
            });
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                name,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(module.into()),
                None,
            )
        });
        let Ok(window) = made else {
            let _ = ready.send(None);
            return;
        };
        let receiver = Box::new(receiver);
        SetWindowLongPtrW(window, GWLP_USERDATA, &raw const *receiver as isize);
        let _ = ready.send(Some(window.0 as isize));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn proc(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COPYDATA => {
                let receiver = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Receiver;
                let Some(Receiver { on_request, .. }) = receiver
                    .as_ref()
                    .filter(|r| !r.ending.load(Ordering::SeqCst))
                else {
                    return LRESULT(0);
                };
                let data = &*(lp.0 as *const COPYDATASTRUCT);
                let chars = data.cbData as usize / 2;
                if chars > MAX_CHARS {
                    on_request("…".into()); // 長すぎるものは、URL ではないものとして知らせる
                } else {
                    let bytes = match data.lpData.is_null() {
                        true => &[],
                        false => std::slice::from_raw_parts(data.lpData.cast::<u8>(), chars * 2),
                    };
                    let text = bytes.chunks(2).map(|b| u16::from_le_bytes([b[0], b[1]]));
                    on_request(
                        char::decode_utf16(text)
                            .map(|c| c.unwrap_or('\u{fffd}'))
                            .collect(),
                    );
                }
                LRESULT(1)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, msg, wp, lp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(100);

    fn first(name: &str) -> Instance {
        match Instance::claim_within(name, "", SHORT) {
            Claim::First(instance) => instance,
            _ => panic!("1 つ目になれない"),
        }
    }

    #[test]
    fn the_second_one_hands_over_its_request_and_ends() {
        let name = format!("snacchi-test-{}", std::process::id());
        let one = first(&name);
        assert!(matches!(
            Instance::claim_within(&name, "", SHORT),
            Claim::NoAnswer
        ));
        let (tx, rx) = mpsc::channel();
        one.receive(move |r| tx.send(r).unwrap());
        let long = "長".repeat(MAX_CHARS + 1);
        for (request, expected) in [
            ("https://x.com/a?b=日本語", "https://x.com/a?b=日本語"),
            ("", ""),
            (&long, "…"),
        ] {
            assert!(matches!(
                Instance::claim_within(&name, request, SHORT),
                Claim::HandedOver
            ));
            assert_eq!(rx.recv_timeout(SHORT).unwrap(), expected);
        }
        first(&format!("{name}-other"));
        one.release();
        first(&name);
    }

    #[test]
    fn a_launch_while_the_first_is_ending_becomes_the_first() {
        let name = format!("snacchi-test-ending-{}", std::process::id());
        let one = first(&name);
        let (tx, rx) = mpsc::channel();
        one.receive(move |r| tx.send(r).unwrap());
        one.ending();
        let next = {
            let name = name.clone();
            std::thread::spawn(move || {
                matches!(Instance::claim_within(&name, "a", WAIT), Claim::First(_))
            })
        };
        std::thread::sleep(SHORT);
        assert!(rx.try_recv().is_err(), "終わり始めたら受け取らない");
        one.release();
        assert!(next.join().unwrap());
    }
}
