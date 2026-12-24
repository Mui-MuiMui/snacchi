//! exe の置き換え。Windows は、動いている exe を消せないが改名はできる。
//! 新しい exe を隣の `<exe>.new` に用意し、いまの exe を `<exe>.old` へ、`.new` を元の名前へ改名する
//! （Capturecard_Viewer と同じ方式）。**元の名前から exe がなくなったまま終わらせない。**

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::UpdateError;

/// 書いたばかりの exe をウイルス対策ソフトが調べている間は、改名が断られる。少し待てば通る
const RENAME_WAIT: Duration = Duration::from_millis(100);
const RENAME_TRIES: u32 = 10;

#[derive(Debug, Clone)]
pub struct ExePaths {
    pub exe: PathBuf,
    pub new: PathBuf,
    pub old: PathBuf,
}

impl ExePaths {
    pub fn of(exe: PathBuf) -> Self {
        let beside = |suffix: &str| {
            let mut s = exe.as_os_str().to_owned();
            s.push(suffix);
            PathBuf::from(s)
        };
        Self {
            new: beside(".new"),
            old: beside(".old"),
            exe,
        }
    }

    pub fn current() -> io::Result<Self> {
        std::env::current_exe().map(Self::of)
    }
}

pub fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 1;
    loop {
        match fs::rename(from, to) {
            Err(e)
                if e.kind() == io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) =>
            {
                if tries == RENAME_TRIES {
                    return Err(e);
                }
                tries += 1;
                std::thread::sleep(RENAME_WAIT);
            }
            r => return r,
        }
    }
}

/// 確かめ終えた `.new` を元の名前に置く
pub fn swap(p: &ExePaths) -> Result<(), UpdateError> {
    let replace = |e: io::Error| UpdateError::Replace(e.to_string());
    // 前の置き換えが途中で止まっていたら、`.old` が唯一の動く exe かもしれないので消さない
    if !p.exe.exists() {
        return Err(UpdateError::ExeMissing(p.old.clone()));
    }
    remove(&p.old).map_err(replace)?;
    rename(&p.exe, &p.old).map_err(replace)?;
    rename(&p.new, &p.exe).map_err(|e| put_back(p, e))
}

/// 起動できなかった新しい exe をやめて、前の exe に戻す
pub fn roll_back(p: &ExePaths) -> Result<(), UpdateError> {
    fs::rename(&p.exe, &p.new).map_err(|e| UpdateError::Replace(e.to_string()))?;
    match fs::rename(&p.old, &p.exe) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::rename(&p.new, &p.exe);
            Err(UpdateError::Replace(e.to_string()))
        }
    }
}

fn put_back(p: &ExePaths, e: io::Error) -> UpdateError {
    match fs::rename(&p.old, &p.exe) {
        Ok(()) => UpdateError::Replace(e.to_string()),
        Err(_) => UpdateError::ExeMissing(p.old.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(name: &str) -> ExePaths {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-update")
            .join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        ExePaths::of(dir.join("app.exe"))
    }

    fn read(p: &Path) -> Option<String> {
        fs::read_to_string(p).ok()
    }

    #[test]
    fn swap_keeps_the_previous_exe_beside() {
        let p = paths("swap");
        fs::write(&p.exe, "1").unwrap();
        fs::write(&p.new, "2").unwrap();
        fs::write(&p.old, "0").unwrap();
        swap(&p).unwrap();
        assert_eq!(read(&p.exe).as_deref(), Some("2"));
        assert_eq!(read(&p.old).as_deref(), Some("1"));
        assert!(!p.new.exists());

        roll_back(&p).unwrap();
        assert_eq!(read(&p.exe).as_deref(), Some("1"));
        assert!(!p.old.exists());
    }

    #[test]
    fn a_running_exe_can_be_swapped() {
        let p = paths("running");
        let system = std::env::var("SystemRoot").unwrap();
        fs::copy(format!("{system}/System32/PING.EXE"), &p.exe).unwrap();
        fs::write(&p.new, "2").unwrap();
        let mut child = std::process::Command::new(&p.exe)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let swapped = swap(&p);
        let _ = child.kill();
        let _ = child.wait();
        swapped.unwrap();
        assert_eq!(read(&p.exe).as_deref(), Some("2"));
        assert!(p.old.exists());
    }

    #[test]
    fn a_failed_swap_puts_the_exe_back() {
        let p = paths("no-new");
        fs::write(&p.exe, "1").unwrap();
        assert!(matches!(swap(&p), Err(UpdateError::Replace(_))));
        assert_eq!(read(&p.exe).as_deref(), Some("1"));
    }

    #[test]
    fn the_only_exe_left_is_never_removed() {
        let p = paths("only-old");
        fs::write(&p.old, "1").unwrap();
        fs::write(&p.new, "2").unwrap();
        assert!(matches!(swap(&p), Err(UpdateError::ExeMissing(_))));
        assert_eq!(read(&p.old).as_deref(), Some("1"));
    }
}
