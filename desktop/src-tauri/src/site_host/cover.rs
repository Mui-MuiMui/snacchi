//! 再読み込みの間、前の画面の写しをサイトの上に重ねておく覆い（architecture.md §2.4）。
//!
//! サイトは読み込み直すと、文や画像を描くまで真っ白か、仮の灰色の箱だけになる。新しいページに中身が出るまで、
//! 写しを見せて隠す。枠の UI はサイトの上に描けないので、帯の中の子ウィンドウとして置く。

use std::time::{Duration, Instant};

use serde::Deserialize;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::{COLORREF, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::*,
        System::{
            Com::{
                IStream,
                StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream},
                STATFLAG_NONAME, STATSTG,
            },
            LibraryLoader::GetModuleHandleW,
            Memory::{GlobalLock, GlobalUnlock},
        },
        UI::WindowsAndMessaging::*,
    },
};

use crate::workspace::ColumnId;

use super::{ensure_container, with};

/// 新しいページに中身が出たかを確かめる間隔
const POLL_MS: u32 = 100;
/// 中身が出なくても、これだけ待ったら外す
const LIMIT: Duration = Duration::from_secs(4);
/// 写しを撮るのを待つ時間
const CAPTURE_LIMIT: Duration = Duration::from_millis(700);

/// `drawn()` を呼ぶ式。アダプタがないときは `null`
const DRAWN_SCRIPT: &str = "(() => { const a = window.__snacchi; \
    if (!a || a.protocol !== 1) return null; \
    try { return a.drawn(); } catch (e) { return null; } })()";

/// アダプタの `drawn()` の値
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub(super) struct Drawn {
    page: f64,
    amount: u32,
}

fn parse_drawn(json: &str) -> Option<Drawn> {
    serde_json::from_str::<Option<Drawn>>(json).ok().flatten()
}

/// 新しいページに、前の 7 割の中身が出たか。残りの画像を待つより、早く動かせるほうがよい
fn is_ready(before: Drawn, now: Drawn) -> bool {
    now.page != before.page && now.amount * 10 >= before.amount * 7
}

/// 覆いの子ウィンドウ。`Entry` が持ち、`lift` で消す
pub(crate) struct Cover {
    window: HWND,
    generation: u64,
    before: Drawn,
    since: Instant,
    /// 中身が出たのを 1 度見た。描かれるのを待って、次に確かめるときに外す
    ready: bool,
}

/// ウィンドウが持つもの。`WM_NCDESTROY` で捨てる
struct Picture {
    id: ColumnId,
    width: i32,
    height: i32,
    /// 上の行から並ぶ BGRA
    pixels: Vec<u8>,
}

/// 写しを重ねてから再読み込みする。重ねられないとき（見えていない、中身がないなど）は、そのまま再読み込みする
pub(super) fn reload(id: &ColumnId, generation: u64, wv: &ICoreWebView2) {
    let coverable = with(|h| {
        let Some(e) = h.entry_mut(id) else {
            return false;
        };
        let ok = e.applied_visible && e.cover.is_none() && e.reload_asked.is_none();
        e.reload_asked = ok.then(Instant::now);
        ok
    });
    if !coverable {
        unsafe {
            let _ = wv.Reload();
        }
        return;
    }
    let (id, target) = (id.clone(), wv.clone());
    ask_drawn(wv, move |before| {
        let Some(before) = before.filter(|d| d.amount > 0) else {
            return finish(&id, None);
        };
        capture(&target, move |picture| {
            let picture = picture.map(|(width, height, pixels)| Picture {
                id: id.clone(),
                width,
                height,
                pixels,
            });
            finish(&id, picture.map(|p| (generation, before, p)));
        });
    });
}

/// 撮れた写しがあれば重ねて、再読み込みする。`reload_overdue` が先に済ませていたら何もしない
fn finish(id: &ColumnId, picture: Option<(u64, Drawn, Picture)>) {
    let wv = with(|h| {
        let e = h.entry_mut(id)?;
        e.reload_asked.take()?;
        e.view().map(|v| v.wv.clone())
    });
    let Some(wv) = wv else { return };
    if let Some((generation, before, picture)) = picture {
        put(id, generation, before, picture);
    }
    unsafe {
        let _ = wv.Reload();
    }
}

/// 写しが撮れないまま時間がたったカラムを、写しなしで再読み込みする。固まったページは、聞いても答えない。1 秒ごとに呼ばれる
pub(super) fn reload_overdue() {
    let overdue: Vec<_> = with(|h| {
        h.entries
            .iter()
            .filter(|e| e.reload_asked.is_some_and(|t| t.elapsed() >= CAPTURE_LIMIT))
            .map(|e| e.column.id.clone())
            .collect()
    });
    for id in overdue {
        finish(&id, None);
    }
}

/// 覆いを外す。なければ何もしない
pub(super) fn lift(id: &ColumnId) {
    if let Some(c) = with(|h| h.entry_mut(id).and_then(|e| e.cover.take())) {
        unsafe {
            let _ = DestroyWindow(c.window);
        }
    }
}

fn ask_drawn(wv: &ICoreWebView2, done: impl FnOnce(Option<Drawn>) + 'static) {
    let mut done = Some(done);
    unsafe {
        let _ = wv.ExecuteScript(
            &HSTRING::from(DRAWN_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |err, result: String| {
                if let Some(done) = done.take() {
                    done(err.ok().and_then(|()| parse_drawn(&result)));
                }
                Ok(())
            })),
        );
    }
}

/// いま見えている画面を、幅、高さ、BGRA の並びで渡す
fn capture(wv: &ICoreWebView2, done: impl FnOnce(Option<(i32, i32, Vec<u8>)>) + 'static) {
    let mut done = Some(done);
    unsafe {
        let Ok(stream) = CreateStreamOnHGlobal(HGLOBAL::default(), true) else {
            return done.take().unwrap()(None);
        };
        let written = stream.clone();
        let _ = wv.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &CapturePreviewCompletedHandler::create(Box::new(move |err| {
                if let Some(done) = done.take() {
                    done(err.ok().and_then(|()| decode(&read_all(&written)?)));
                }
                Ok(())
            })),
        );
    }
}

unsafe fn read_all(stream: &IStream) -> Option<Vec<u8>> {
    unsafe {
        let mut stat = STATSTG::default();
        stream.Stat(&mut stat, STATFLAG_NONAME).ok()?;
        let memory = GetHGlobalFromStream(stream).ok()?;
        let p = GlobalLock(memory) as *const u8;
        if p.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(p, stat.cbSize as usize).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

fn decode(png: &[u8]) -> Option<(i32, i32, Vec<u8>)> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?;
    let mut pixels = image.to_rgba8();
    let (width, height) = pixels.dimensions();
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2);
    }
    Some((width as i32, height as i32, pixels.into_raw()))
}

/// 覆いを置く。写しを撮っている間に、カラムが隠れたり作り直されたりしていたら置かない
fn put(id: &ColumnId, generation: u64, before: Drawn, picture: Picture) {
    let Some(container) = ensure_container() else {
        return;
    };
    let bounds = with(|h| {
        let e = h.entry(id)?;
        let current = e.view().is_some_and(|v| v.generation == generation);
        (current && e.applied_visible && e.cover.is_none()).then_some(e.bounds)
    });
    let Some(b) = bounds else { return };
    let window = unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("SNACCHI_SITE_COVER"),
            ..Default::default()
        };
        // 2 回目以降は「登録済み」で失敗するが、困らない
        RegisterClassExW(&class);
        let Ok(window) = CreateWindowExW(
            // 重ね合わせ用の面を持たせる。ふつうの子ウィンドウに描いたものは、枠の UI の WebView の下に入って見えない
            WS_EX_LAYERED | WS_EX_NOACTIVATE,
            w!("SNACCHI_SITE_COVER"),
            w!(""),
            WS_CHILD | WS_CLIPSIBLINGS,
            b.left,
            b.top,
            b.right - b.left,
            b.bottom - b.top,
            Some(container.strip),
            None,
            Some(module.into()),
            None,
        ) else {
            return;
        };
        let _ = SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(
            window,
            GWLP_USERDATA,
            Box::into_raw(Box::new(picture)) as isize,
        );
        let _ = SetWindowPos(
            window,
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        // 再読み込みより先に描いておく
        let _ = UpdateWindow(window);
        SetTimer(Some(window), 1, POLL_MS, None);
        window
    };
    with(|h| {
        if let Some(e) = h.entry_mut(id) {
            e.cover = Some(Cover {
                window,
                generation,
                before,
                since: Instant::now(),
                ready: false,
            });
        }
    });
}

/// 外してよいかを確かめる。`POLL_MS` ごとに呼ばれる
fn check(id: &ColumnId) {
    let job = with(|h| {
        let e = h.entry(id)?;
        let c = e.cover.as_ref()?;
        let wv = e
            .view()
            .filter(|v| v.generation == c.generation)?
            .wv
            .clone();
        let done = c.ready || c.since.elapsed() >= LIMIT || e.page.load_error.is_some();
        (!done).then_some((wv, c.window))
    });
    let Some((wv, window)) = job else {
        lift(id);
        return;
    };
    let id = id.clone();
    ask_drawn(&wv, move |now| {
        with(|h| {
            // 待っている間に外れて、別の覆いに替わっているかもしれない
            let cover = h.entry_mut(&id).and_then(|e| e.cover.as_mut());
            if let (Some(c), Some(now)) = (cover.filter(|c| c.window == window), now) {
                c.ready = is_ready(c.before, now);
            }
        });
    });
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let picture = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Picture;
        if picture.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        match msg {
            WM_TIMER => {
                let id = (*picture).id.clone();
                check(&id);
                LRESULT(0)
            }
            // 触ろうとしたら、待たずにサイトを見せる
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let id = (*picture).id.clone();
                lift(&id);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                paint(hwnd, &*picture);
                LRESULT(0)
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(picture));
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn paint(hwnd: HWND, p: &Picture) {
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: p.width,
                biHeight: -p.height, // 負なら上の行から
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut client = Default::default();
        let _ = GetClientRect(hwnd, &mut client);
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        SetStretchBltMode(dc, HALFTONE);
        StretchDIBits(
            dc,
            0,
            0,
            client.right,
            client.bottom,
            0,
            0,
            p.width,
            p.height,
            Some(p.pixels.as_ptr().cast()),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        let _ = EndPaint(hwnd, &ps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: Drawn = Drawn {
        page: 1.5,
        amount: 50,
    };

    #[test]
    fn old_page_is_never_ready() {
        // 再読み込みを頼んだ直後は、まだ前のページが答える
        assert!(!is_ready(BEFORE, BEFORE));
    }

    #[test]
    fn new_page_is_ready_once_most_of_it_is_drawn() {
        let after = |amount| Drawn { page: 2.5, amount };
        assert!(!is_ready(BEFORE, after(0)));
        assert!(!is_ready(BEFORE, after(34)));
        assert!(is_ready(BEFORE, after(35)));
    }

    #[test]
    fn unreadable_values_are_none() {
        for json in [
            "null",
            "",
            "3",
            "{\"page\":1}",
            "{\"page\":1,\"amount\":-1}",
        ] {
            assert_eq!(parse_drawn(json), None, "{json}");
        }
        assert_eq!(parse_drawn("{\"page\":1.5,\"amount\":50}"), Some(BEFORE));
    }
}
