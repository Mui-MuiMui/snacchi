//! リリースの読み方（純粋）。決まりは docs/release.md。Android の `Release.kt` と同じで、
//! `adapters/fixtures/update-cases.json` で突き合わせる。

use std::fmt;

use serde::Deserialize;

pub const EXE: &str = "snacchi.exe";
pub const SUMS: &str = "SHA256SUMS.txt";

pub const LATEST: &str = "https://api.github.com/repos/Mui-MuiMui/snacchi/releases/latest";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// `x.y.z`（数字だけ）。ほかの形は受け付けないので、そのまま URL に入れてよい
    pub fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split('.').map(|p| {
            let digits = (1..=4).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| p.parse().ok()).flatten()
        });
        let v = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(v)
    }

    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml の version は x.y.z")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// GitHub の `releases/latest` の応答から、更新できる新しい版を取り出す。`file` はこの OS のファイル
pub fn newer(json: &str, current: Version, file: &str) -> Option<Version> {
    let r: Release = serde_json::from_str(json).ok()?;
    let version = Version::parse(r.tag_name.strip_prefix('v')?)?;
    let has = |name: &str| r.assets.iter().any(|a| a.name == name);
    (!r.draft && !r.prerelease && version > current && has(file) && has(SUMS)).then_some(version)
}

/// 応答に書かれた URL は使わず、このリポジトリの決まった場所を組み立てる
pub fn asset_url(version: Version, file: &str) -> String {
    format!("https://github.com/Mui-MuiMui/snacchi/releases/download/v{version}/{file}")
}

/// `SHA256SUMS.txt` から `file` の行の hash を取り出す
pub fn checksum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.trim_end().split_once("  ")?;
        let is_hash = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        (is_hash && name == file).then(|| hash.to_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn cases(kind: &str) -> Vec<Value> {
        let text = include_str!("../../../../adapters/fixtures/update-cases.json");
        let all: Value = serde_json::from_str(text).unwrap();
        all[kind].as_array().unwrap().clone()
    }

    #[test]
    fn shared_release_cases() {
        for c in cases("releases") {
            let current = Version::parse(c["current"].as_str().unwrap()).unwrap();
            let got = newer(
                &c["input"].to_string(),
                current,
                c["file"].as_str().unwrap(),
            );
            assert_eq!(
                got.map(|v| v.to_string()).as_deref(),
                c["version"].as_str(),
                "{}",
                c["name"]
            );
        }
    }

    #[test]
    fn shared_checksum_cases() {
        for c in cases("checksums") {
            let got = checksum(c["text"].as_str().unwrap(), c["file"].as_str().unwrap());
            assert_eq!(got.as_deref(), c["hash"].as_str(), "{}", c["name"]);
        }
    }

    #[test]
    fn assets_come_only_from_this_repository() {
        assert_eq!(
            asset_url(Version(0, 2, 0), EXE),
            "https://github.com/Mui-MuiMui/snacchi/releases/download/v0.2.0/snacchi.exe"
        );
    }
}
