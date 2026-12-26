//! 「あとで」を押した版の覚え書き。0.2.0 までの版は、`workspace.json` に知らない項目があると設定を読めないので、別のファイルに置く。

use std::path::{Path, PathBuf};
use std::{fs, io};

use super::release::Version;

/// `workspace.json` の隣
pub fn path(config_root: &Path) -> PathBuf {
    crate::workspace::workspace_path(config_root).with_file_name("update-later.txt")
}

/// ないときと読めないときは、何も後回しにしていない
pub fn load(path: &Path) -> Option<Version> {
    Version::parse(fs::read_to_string(path).ok()?.trim())
}

pub fn save(path: &Path, version: Version) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?; // 設定を一度も保存していないと、まだない
    }
    fs::write(path, version.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("snacchi-later-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        path(&root)
    }

    #[test]
    fn a_postponed_version_is_read_back() {
        let f = file("round-trip");
        save(&f, Version::parse("0.2.0").unwrap()).unwrap();
        assert_eq!(load(&f), Version::parse("0.2.0"));
        save(&f, Version::parse("0.3.0").unwrap()).unwrap();
        assert_eq!(load(&f), Version::parse("0.3.0"));
    }

    #[test]
    fn a_missing_file_postpones_nothing() {
        assert_eq!(load(&file("missing")), None);
    }

    #[test]
    fn a_garbage_file_postpones_nothing() {
        let f = file("garbage");
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(load(&f), None);
        fs::write(&f, "v0.2").unwrap();
        assert_eq!(load(&f), None);
    }
}
