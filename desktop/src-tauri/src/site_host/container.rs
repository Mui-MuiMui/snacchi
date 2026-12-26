//! 見える範囲と帯の子ウィンドウ（architecture.md §2.2.1）。
//!
//! 枠のウィンドウの子として「見える範囲」を 1 枚置き、その中に全カラムを横に並べた「帯」を置く。
//! サイト用の WebView はすべて帯に載せ、横スクロールでは帯だけを動かす。

use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, HBRUSH,
            HGDIOBJ, RGN_DIFF, RGN_OR,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

use super::layout::{Placement, PxCutout, PxRect};

#[derive(Clone, Copy)]
pub struct Container {
    /// 見える範囲。枠のウィンドウの子
    pub window: HWND,
    /// 帯。サイト用の WebView の親
    pub strip: HWND,
}

/// 最後に反映した置き場所。同じなら `SetWindowPos` を呼ばない
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Applied {
    window: (i32, i32, i32, i32),
    strip: (i32, i32, i32, i32),
    shown: bool,
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // 入力先がこのウィンドウに来たら、中の WebView へ渡す
        if msg == WM_SETFOCUS {
            if let Ok(child) = GetWindow(hwnd, GW_CHILD) {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(child));
            }
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

impl Container {
    pub fn create(main: HWND) -> windows::core::Result<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None)?.into();
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: hinst,
                lpszClassName: w!("SNACCHI_SITE_CONTAINER"),
                hbrBackground: HBRUSH::default(),
                ..Default::default()
            };
            // 2 回目以降は「登録済み」で失敗するが、困らない
            RegisterClassExW(&class);
            let style = WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
            let make = |parent: HWND| {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("SNACCHI_SITE_CONTAINER"),
                    w!(""),
                    style,
                    0,
                    0,
                    0,
                    0,
                    Some(parent),
                    None,
                    Some(hinst),
                    None,
                )
            };
            let window = make(main)?;
            let strip = make(window)?;
            let _ = ShowWindow(strip, SW_SHOWNA);
            let c = Self { window, strip };
            c.raise();
            Ok(c)
        }
    }

    /// 枠の UI の WebView（wry）より前に出す。サイト用の WebView は、そのままだと wry の WebView の下に入って見えない。
    /// wry の内部のウィンドウには触らず、こちらのウィンドウだけを最前面に置く
    pub fn raise(&self) {
        unsafe {
            let _ = SetWindowPos(
                self.window,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// 見える範囲のウィンドウを、いま見えている WebView の矩形だけにする（`rects` は帯の中の座標）。
    /// WebView が隠れている場所（失敗や休止の表示を出しているカラムなど）まで最前面のウィンドウが覆うと、
    /// その下の枠の UI のボタンを押せなくなるため。`cutouts` は枠の UI のメニューを見せる穴
    pub fn set_region(&self, strip_pos: (i32, i32), rects: &[PxRect], cutouts: &[PxCutout]) {
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            for r in rects {
                let part = CreateRectRgn(
                    r.left + strip_pos.0,
                    r.top + strip_pos.1,
                    r.right + strip_pos.0,
                    r.bottom + strip_pos.1,
                );
                CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
                let _ = DeleteObject(HGDIOBJ(part.0));
            }
            for c in cutouts {
                // 角丸の領域は右端と下端が 1 px 欠けるので足す
                let hole = CreateRoundRectRgn(
                    c.rect.left,
                    c.rect.top,
                    c.rect.right + 1,
                    c.rect.bottom + 1,
                    c.radius * 2,
                    c.radius * 2,
                );
                CombineRgn(Some(region), Some(region), Some(hole), RGN_DIFF);
                let _ = DeleteObject(HGDIOBJ(hole.0));
            }
            // 領域の持ち主はウィンドウに移るので、こちらでは消さない
            SetWindowRgn(self.window, Some(region), true);
        }
    }

    /// 置き場所を反映する。`overlay` が true の間は、見える範囲ごと隠す（ダイアログの下に WebView を出さない）
    pub fn apply(&self, placement: &Placement, overlay: bool, last: &mut Applied) {
        let w = placement.window;
        let shown = !overlay && !w.is_empty();
        let next = Applied {
            window: (w.left, w.top, w.width().max(0), w.height().max(0)),
            strip: (
                placement.strip_pos.0,
                placement.strip_pos.1,
                placement.strip_size.0,
                placement.strip_size.1,
            ),
            shown,
        };
        if *last == next {
            return;
        }
        unsafe {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            if last.window != next.window {
                let (x, y, cx, cy) = next.window;
                let _ = SetWindowPos(self.window, None, x, y, cx, cy, flags);
            }
            if last.strip != next.strip {
                let (x, y, cx, cy) = next.strip;
                let _ = SetWindowPos(self.strip, None, x, y, cx, cy, flags);
            }
            if last.shown != next.shown {
                let _ = ShowWindow(self.window, if shown { SW_SHOWNA } else { SW_HIDE });
                if shown {
                    self.raise();
                }
            }
        }
        *last = next;
    }
}
