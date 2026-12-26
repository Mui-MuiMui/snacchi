//! 同じデータを使う snacchi を 1 つだけにする。2 つ目は、動いているほうのウィンドウを開かせて終わる。
//! 名前付きのイベントが、動いているかどうかの目印と、「ウィンドウを開いて」の合図を兼ねる。

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use tauri::AppHandle;
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
        System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE},
        UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY},
    },
};

use crate::tray;

struct Event(OwnedHandle);

impl Event {
    fn raw(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }

    fn set(&self) {
        unsafe {
            let _ = SetEvent(self.raw());
        }
    }

    fn wait(&self) {
        unsafe { WaitForSingleObject(self.raw(), INFINITE) };
    }
}

pub struct Instance {
    /// 作れなかったときと、手放したあとは `None`
    event: Mutex<Option<Arc<Event>>>,
    listener: Mutex<Option<JoinHandle<()>>>,
    released: Arc<AtomicBool>,
}

impl Instance {
    /// すでに動いていれば、そのウィンドウを開かせて `None` を返す
    pub fn claim(name: &str) -> Option<Self> {
        let name = HSTRING::from(format!("Local\\{name}"));
        let (event, running) = unsafe {
            let made = CreateEventW(None, false, false, &name);
            let running = GetLastError() == ERROR_ALREADY_EXISTS;
            let event = made.map(|h| Event(OwnedHandle::from_raw_handle(h.0)));
            (event.ok().map(Arc::new), running)
        };
        if let Some(event) = event.as_ref().filter(|_| running) {
            // 前面に出る権利は、利用者が今起動したこちらにある
            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
            event.set();
            return None;
        }
        Some(Self {
            event: Mutex::new(event),
            listener: Mutex::default(),
            released: Arc::default(),
        })
    }

    /// 2 つ目が起動したら、ウィンドウを開く
    pub fn listen(&self, app: &AppHandle) {
        let Some(event) = self.event.lock().ok().and_then(|e| e.clone()) else {
            return;
        };
        let (app, released) = (app.clone(), self.released.clone());
        let thread = std::thread::spawn(move || loop {
            event.wait();
            if released.load(Ordering::SeqCst) {
                break;
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || tray::open_window(&handle));
        });
        if let Ok(mut listener) = self.listener.lock() {
            *listener = Some(thread);
        }
    }

    /// 次に起動するものが、1 つ目になれるようにする。イベントは、最後のハンドルを閉じると消える
    pub fn release(&self) {
        let event = self.event.lock().ok().and_then(|mut e| e.take());
        let listener = self.listener.lock().ok().and_then(|mut l| l.take());
        self.released.store(true, Ordering::SeqCst);
        if let Some(event) = event {
            event.set();
        }
        if let Some(listener) = listener {
            let _ = listener.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_at_a_time_and_the_next_can_start_after_release() {
        let name = format!("snacchi-test-{}", std::process::id());
        let first = Instance::claim(&name).unwrap();
        assert!(Instance::claim(&name).is_none());
        assert!(Instance::claim(&format!("{name}-other")).is_some());
        first.release();
        assert!(Instance::claim(&name).is_some());
    }
}
