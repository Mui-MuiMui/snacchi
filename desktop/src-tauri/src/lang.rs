//! 画面に出す文の言語。日本語と英語を必ず並べて書く（`scripts/wording/pairs.mjs` が、並べていない文を見つける）。
//!
//! 文はどのスレッドでも組み立てるので、いまの言語はプロセスに 1 つだけ持つ。

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

pub use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Lang {
    Ja,
    En,
}

/// 設定で選ぶ言語
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Language {
    Ja,
    En,
    /// OS に合わせる
    #[default]
    System,
}

/// 新しい版が足した知らない言語があっても、設定全体が読めなくならないように、`System` として読む
impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "ja" => Self::Ja,
            "en" => Self::En,
            _ => Self::System,
        })
    }
}

// テストでは `read_os` を呼ばないので、どの PC でも日本語になる
static OS_IS_ENGLISH: AtomicBool = AtomicBool::new(false);
static ENGLISH: AtomicBool = AtomicBool::new(false);

/// OS の表示言語を調べて、それに合わせる。起動して最初に呼ぶ
pub fn read_os() {
    let os = of_windows(unsafe { GetUserDefaultUILanguage() });
    OS_IS_ENGLISH.store(os == Lang::En, Ordering::Relaxed);
    follow(Language::System);
}

/// 日本語でなければ英語
fn of_windows(langid: u16) -> Lang {
    const PRIMARY: u16 = 0x3ff;
    const JAPANESE: u16 = 0x11;
    if langid & PRIMARY == JAPANESE {
        Lang::Ja
    } else {
        Lang::En
    }
}

/// 設定の言語に切り替える
pub fn follow(setting: Language) {
    ENGLISH.store(setting.resolve() == Lang::En, Ordering::Relaxed);
}

impl Language {
    pub fn resolve(self) -> Lang {
        match self {
            Self::Ja => Lang::Ja,
            Self::En => Lang::En,
            Self::System if OS_IS_ENGLISH.load(Ordering::Relaxed) => Lang::En,
            Self::System => Lang::Ja,
        }
    }
}

pub fn now() -> Lang {
    if ENGLISH.load(Ordering::Relaxed) {
        Lang::En
    } else {
        Lang::Ja
    }
}

impl Lang {
    pub fn either<T>(self, ja: T, en: T) -> T {
        match self {
            Self::Ja => ja,
            Self::En => en,
        }
    }
}

pub fn tr(ja: &'static str, en: &'static str) -> &'static str {
    now().either(ja, en)
}

/// `format!` と同じ書き方の `tr`
#[macro_export]
macro_rules! tr {
    ($ja:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::lang::now() {
            $crate::lang::Lang::Ja => format!($ja $(, $arg)*),
            $crate::lang::Lang::En => format!($en $(, $arg)*),
        }
    };
}

/// 英語の数。`plural(2, "column")` は `2 columns`
pub fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_in_any_language_but_japanese_is_shown_in_english() {
        assert_eq!(of_windows(0x0411), Lang::Ja);
        for other in [0x0409, 0x0809, 0x0804, 0x0412, 0x0407] {
            assert_eq!(of_windows(other), Lang::En);
        }
    }

    #[test]
    fn the_setting_wins_over_the_os() {
        assert_eq!(Language::En.resolve(), Lang::En);
        assert_eq!(Language::Ja.resolve(), Lang::Ja);
    }

    #[test]
    fn a_language_added_by_a_newer_version_reads_as_system() {
        let read = |s: &str| serde_json::from_str::<Language>(s).unwrap();
        assert_eq!(read(r#""fr""#), Language::System);
        assert_eq!(read(r#""system""#), Language::System);
        assert_eq!(read(r#""en""#), Language::En);
    }
}
