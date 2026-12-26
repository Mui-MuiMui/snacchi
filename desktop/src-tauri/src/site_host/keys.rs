//! キーボード操作。サイト用と枠の UI の、どちらの WebView に入力先があっても同じキーで動くように、
//! WebView2 がページより先に知らせてくる Ctrl などの組み合わせ（`AcceleratorKeyPressed`）をここで受ける。
//! 何をするかは枠の UI が決める（並び、セット、ダイアログの開閉を知っているため）。
//!
//! 文字だけのキーは知らせてこないので、サイト自身の 1 文字のショートカットや、文章の入力には触らない。

use tauri::Emitter;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, ExecuteScriptCompletedHandler,
    Microsoft::Web::WebView2::Win32::*,
};
use windows::{
    core::HSTRING,
    Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_F5, VK_MENU, VK_OEM_COMMA, VK_SHIFT, VK_TAB,
    },
};

use crate::ipc::{event, Shortcut};

/// 日本語の変換中かどうかを覚えておく。ページの最初から動かす
pub const TRACK_COMPOSING_SCRIPT: &str = "(() => { \
    for (const [type, on] of [['compositionstart', true], ['compositionend', false]]) \
    window.addEventListener(type, () => { window.__snacchiComposing = on; }, { capture: true, passive: true }); })()";
const COMPOSING_SCRIPT: &str = "window.__snacchiComposing === true";

#[derive(Clone, Copy, Default)]
struct Modifiers {
    ctrl: bool,
    shift: bool,
    alt: bool,
}

/// 枠の UI の設定にある一覧（`ShortcutsSection.tsx`）と合わせる。
/// 奪うのは、サイトの WebView では何も起きないキーと、同じ意味で置き換える再読み込みだけにする
fn shortcut(key: VIRTUAL_KEY, m: Modifiers) -> Option<Shortcut> {
    if m.alt {
        return None; // 右の Alt で記号を打つ配列では、Ctrl も一緒に押したことになる
    }
    if key == VK_F5 {
        return Some(Shortcut::Reload);
    }
    if !m.ctrl {
        return None;
    }
    let digit = match key.0 {
        n @ 0x31..=0x39 => Some(n - 0x30),
        n @ 0x61..=0x69 if !m.shift => Some(n - 0x60), // テンキー
        _ => None,
    };
    if let Some(n) = digit {
        let number = u32::from(n);
        return Some(if m.shift {
            Shortcut::Set { number }
        } else {
            Shortcut::Column { number }
        });
    }
    match (key, m.shift) {
        (VK_TAB, false) => Some(Shortcut::NextColumn),
        (VK_TAB, true) => Some(Shortcut::PreviousColumn),
        (VK_OEM_COMMA, false) => Some(Shortcut::Settings),
        (VIRTUAL_KEY(k), _) if k == u16::from(b'R') => Some(Shortcut::Reload),
        (VIRTUAL_KEY(k), false) if k == u16::from(b'T') => Some(Shortcut::AddColumn),
        _ => None,
    }
}

fn held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0.into()) < 0 }
}

/// この WebView に入力先があるときのキーを受ける
pub fn listen(ctl: &ICoreWebView2Controller) -> windows::core::Result<()> {
    let mut token = 0i64;
    unsafe {
        let wv = ctl.CoreWebView2()?;
        ctl.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| match args {
                Some(args) => on_key(&wv, &args),
                None => Ok(()),
            })),
            &mut token,
        )
    }
}

unsafe fn on_key(
    wv: &ICoreWebView2,
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
) -> windows::core::Result<()> {
    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
    let mut key = 0u32;
    let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
    unsafe {
        args.KeyEventKind(&mut kind)?;
        args.VirtualKey(&mut key)?;
        args.PhysicalKeyStatus(&mut status)?;
    }
    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
        return Ok(());
    }
    let modifiers = Modifiers {
        ctrl: held(VK_CONTROL),
        shift: held(VK_SHIFT),
        alt: held(VK_MENU),
    };
    let Some(shortcut) = shortcut(VIRTUAL_KEY(key as u16), modifiers) else {
        return Ok(());
    };
    unsafe { args.SetHandled(true)? };
    let steps = matches!(shortcut, Shortcut::NextColumn | Shortcut::PreviousColumn);
    if status.WasKeyDown.as_bool() && !steps {
        return Ok(()); // 押したままにしたとき、何度も再読み込みしない
    }
    // 変換中に入力先を移すと、打っている文が乱れる。変換が終わるまでは何もしない
    unsafe {
        wv.ExecuteScript(
            &HSTRING::from(COMPOSING_SCRIPT),
            &ExecuteScriptCompletedHandler::create(Box::new(move |_, composing: String| {
                if composing != "true" {
                    if let Some(app) = super::app() {
                        let _ = app.emit(event::SHORTCUT, shortcut);
                    }
                }
                Ok(())
            })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        shift: false,
        alt: false,
    };
    const CTRL_SHIFT: Modifiers = Modifiers {
        shift: true,
        ..CTRL
    };

    fn key(c: u8) -> VIRTUAL_KEY {
        VIRTUAL_KEY(c.into())
    }

    #[test]
    fn numbers_pick_columns_and_with_shift_sets() {
        assert_eq!(
            shortcut(key(b'1'), CTRL),
            Some(Shortcut::Column { number: 1 })
        );
        assert_eq!(
            shortcut(VIRTUAL_KEY(0x69), CTRL),
            Some(Shortcut::Column { number: 9 })
        );
        assert_eq!(
            shortcut(key(b'2'), CTRL_SHIFT),
            Some(Shortcut::Set { number: 2 })
        );
        assert_eq!(shortcut(key(b'0'), CTRL), None); // 拡大率を戻すキー
    }

    #[test]
    fn typing_and_the_usual_editing_and_browser_keys_are_left_alone() {
        for c in *b"1TR" {
            assert_eq!(shortcut(key(c), Modifiers::default()), None);
        }
        for c in *b"ACFVXYZBILNPW" {
            assert_eq!(shortcut(key(c), CTRL), None);
        }
        let alt_gr = Modifiers { alt: true, ..CTRL };
        assert_eq!(shortcut(key(b'2'), alt_gr), None);
        assert_eq!(shortcut(VK_TAB, Modifiers::default()), None);
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(shortcut(VK_TAB, shift), None);
    }

    #[test]
    fn reload_works_with_both_usual_keys() {
        assert_eq!(
            shortcut(VK_F5, Modifiers::default()),
            Some(Shortcut::Reload)
        );
        assert_eq!(shortcut(key(b'R'), CTRL), Some(Shortcut::Reload));
    }
}
