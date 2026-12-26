//! PC の起動時に開く設定。持ち主はレジストリで、`workspace.json` には持たない。
//! タスクマネージャーでも変えられるので、二重に持つと食い違うため。

use std::io;

use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, WIN32_ERROR},
        System::Registry::{
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
            RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
        },
    },
};

struct Entry {
    /// ログインしたときに Windows が起動するもの
    run: &'static str,
    /// タスクマネージャーの「スタートアップ アプリ」での、オンとオフ
    approved: &'static str,
    name: &'static str,
}

const ENTRY: Entry = Entry {
    run: r"Software\Microsoft\Windows\CurrentVersion\Run",
    approved: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    // 動作確認で、普段使うほうの設定に触らないように分ける
    name: if cfg!(debug_assertions) {
        "snacchi (debug)"
    } else {
        "snacchi"
    },
};

fn check(e: WIN32_ERROR) -> io::Result<()> {
    match e {
        WIN32_ERROR(0) => Ok(()),
        WIN32_ERROR(code) => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

impl Entry {
    fn command(&self) -> Option<String> {
        let (run, name) = (HSTRING::from(self.run), HSTRING::from(self.name));
        let read = |buf: Option<*mut u16>, bytes: &mut u32| unsafe {
            let out = buf.map(|b| b.cast());
            let flags = RRF_RT_REG_SZ;
            RegGetValueW(
                HKEY_CURRENT_USER,
                &run,
                &name,
                flags,
                None,
                out,
                Some(bytes),
            )
        };
        let mut bytes = 0;
        check(read(None, &mut bytes)).ok()?;
        let mut buf = vec![0u16; bytes as usize / 2 + 1];
        bytes = buf.len() as u32 * 2;
        check(read(Some(buf.as_mut_ptr()), &mut bytes)).ok()?;
        let end = buf.iter().position(|&c| c == 0)?;
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    /// 先頭のバイトが奇数なら、タスクマネージャーでオフにしてある
    fn blocked(&self) -> bool {
        let mut value = [0u8; 12];
        let mut bytes = value.len() as u32;
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(self.approved),
                &HSTRING::from(self.name),
                RRF_RT_REG_BINARY,
                None,
                Some(value.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        check(read).is_ok() && value[0] & 1 == 1
    }

    fn is_on(&self) -> bool {
        self.command().is_some() && !self.blocked()
    }

    fn write(&self, command: &str) -> io::Result<()> {
        let data: Vec<u16> = command.encode_utf16().chain([0]).collect();
        check(unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(self.run),
                &HSTRING::from(self.name),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                data.len() as u32 * 2,
            )
        })
    }

    fn delete(&self, key: &str) -> io::Result<()> {
        let key = HSTRING::from(key);
        let name = HSTRING::from(self.name);
        match unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
            )
        } {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
            e => check(e),
        }
    }

    fn set(&self, command: Option<&str>) -> io::Result<()> {
        self.delete(self.approved)?;
        match command {
            Some(command) => self.write(command),
            None => self.delete(self.run),
        }
    }

    fn follow(&self, command: &str) -> io::Result<()> {
        match self.command() {
            Some(old) if old != command => self.write(command),
            _ => Ok(()),
        }
    }
}

fn this_exe() -> io::Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

pub fn is_on() -> bool {
    ENTRY.is_on()
}

pub fn set(on: bool) -> io::Result<()> {
    match on {
        true => ENTRY.set(Some(&this_exe()?)),
        false => ENTRY.set(None),
    }
}

/// 起動するたびに呼ぶ。オンなら、次からは今の exe を開く（exe を移動したときや、別のフォルダに新しい版を置いたとき）
pub fn follow_exe() {
    let _ = this_exe().and_then(|exe| ENTRY.follow(&exe));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{RegDeleteTreeW, REG_BINARY};

    #[test]
    fn turning_off_leaves_nothing_and_a_moved_exe_is_followed() {
        let e = Entry {
            run: r"Software\snacchi-test\Run",
            approved: r"Software\snacchi-test\Approved",
            name: "t",
        };
        e.set(None).unwrap();
        e.follow("\"C:\\a.exe\"").unwrap();
        assert!(!e.is_on(), "オフのときは、起動しても書かない");

        e.set(Some("\"C:\\a.exe\"")).unwrap();
        assert!(e.is_on());
        e.follow("\"D:\\別の場所\\a.exe\"").unwrap();
        assert_eq!(e.command().as_deref(), Some("\"D:\\別の場所\\a.exe\""));

        let off = [3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let (key, name) = (HSTRING::from(e.approved), HSTRING::from(e.name));
        let block = || unsafe {
            let data = Some(off.as_ptr().cast());
            check(RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                REG_BINARY.0,
                data,
                12,
            ))
            .unwrap()
        };
        block();
        e.follow("\"C:\\b.exe\"").unwrap();
        assert!(
            !e.is_on(),
            "タスクマネージャーでオフにしたものを、勝手に戻さない"
        );
        e.set(Some("\"C:\\a.exe\"")).unwrap();
        assert!(e.is_on());

        block();
        e.set(None).unwrap();
        assert_eq!(e.command(), None);
        assert!(!e.blocked());
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(r"Software\snacchi-test"));
        }
    }
}
