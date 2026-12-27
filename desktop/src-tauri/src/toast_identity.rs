//! 通知を出すアプリとして Windows に登録する（architecture.md §4.10）。
//! 登録がない ID の通知は、エラーにならずに、画面にも通知センターにも出ない。

use std::{io, path::Path};

use tauri::AppHandle;

use crate::{paths, registry};

const KEYS: &str = r"Software\Classes\AppUserModelId";
const ICON: &[u8] = include_bytes!("../icons/128x128.png");

/// 起動するたびに呼ぶ。登録やアイコンが消えていても、次の起動で直る
pub fn register(app: &AppHandle) -> io::Result<()> {
    // 通知のプラグインは、識別子をそのまま ID に使う
    let id = &app.config().identifier;
    // debug ビルドは、普段使うほうの登録に触らない。確かめるときは、識別子を変えてビルドする
    if cfg!(debug_assertions) && id == "app.snacchi" {
        return Ok(());
    }
    let dir = paths::local_data_dir(app).map_err(io::Error::other)?;
    register_as(&format!(r"{KEYS}\{id}"), &dir)
}

fn register_as(key: &str, dir: &Path) -> io::Result<()> {
    registry::set_string(key, "DisplayName", "snacchi")?;
    let icon = dir.join("notification-icon.png");
    if std::fs::read(&icon).ok().as_deref() != Some(ICON) {
        std::fs::create_dir_all(dir)?;
        std::fs::write(&icon, ICON)?;
    }
    registry::set_string(key, "IconUri", &icon.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{
        core::HSTRING,
        Win32::System::Registry::{RegDeleteTreeW, RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ},
    };

    fn read(key: &str, name: &str) -> String {
        let mut buf = [0u16; 1024];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        registry::check(unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                &HSTRING::from(name),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        })
        .unwrap();
        String::from_utf16_lossy(&buf[..bytes as usize / 2 - 1])
    }

    #[test]
    fn registers_the_name_and_an_icon_that_exists_and_repairs_a_lost_icon() {
        let key = r"Software\snacchi-test-toast\app";
        let dir = std::env::temp_dir().join(format!("snacchi-通知-{}", std::process::id()));
        register_as(key, &dir).unwrap();
        assert_eq!(read(key, "DisplayName"), "snacchi");
        let icon = read(key, "IconUri");
        std::fs::remove_file(&icon).unwrap();
        register_as(key, &dir).unwrap();
        assert_eq!(std::fs::read(&icon).unwrap(), ICON);

        std::fs::remove_dir_all(&dir).unwrap();
        unsafe {
            let _ = RegDeleteTreeW(
                HKEY_CURRENT_USER,
                &HSTRING::from(r"Software\snacchi-test-toast"),
            );
        }
    }
}
