//! レジストリ（`HKEY_CURRENT_USER`）への書き込み。

use std::io;

use windows::{
    core::HSTRING,
    Win32::{
        Foundation::WIN32_ERROR,
        System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ},
    },
};

pub fn check(e: WIN32_ERROR) -> io::Result<()> {
    match e {
        WIN32_ERROR(0) => Ok(()),
        WIN32_ERROR(code) => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

/// 文字列の値を書く。キーがなければ作る
pub fn set_string(key: &str, name: &str, value: &str) -> io::Result<()> {
    let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
    check(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            data.len() as u32 * 2,
        )
    })
}
