//! 利用者が選んだカラムのアイコン（architecture.md §4.2）。
//!
//! 画像そのものを、小さな WebP の data URL で持つ。ファイルの場所を持つと、書き出した設定を別の端末で読んだときや、
//! 元の画像を消したときに出せなくなる。決まりは Android 版（`ColumnIcon.kt`）と同じで、`adapters/fixtures/column-icons.json` で突き合わせる。

use base64::{engine::general_purpose::STANDARD, Engine};

const PREFIX: &str = "data:image/webp;base64,";
/// 128 px の WebP は、細かい写真でも 20 KB ほど
const MAX_CHARS: usize = 64 * 1024;
/// 小さなデータでも、開くと大きな画像がある。読み込んだ設定に入っていると、起動のたびに重くなる
const MAX_SIDE: u32 = 512;

pub fn is_icon(icon: &str) -> bool {
    icon.len() <= MAX_CHARS
        && icon
            .strip_prefix(PREFIX)
            .and_then(|body| STANDARD.decode(body).ok())
            .and_then(|b| webp_size(&b))
            .is_some_and(|(w, h)| (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h))
}

/// 先頭に書かれている大きさ。WebP でなければ `None`
fn webp_size(b: &[u8]) -> Option<(u32, u32)> {
    let b: &[u8; 30] = b.first_chunk()?;
    if !b.starts_with(b"RIFF") || &b[8..12] != b"WEBP" {
        return None;
    }
    let number = |at: usize, len: usize| {
        let bytes = b[at..at + len].iter().rev();
        bytes.fold(0u32, |n, &x| n << 8 | u32::from(x))
    };
    match &b[12..16] {
        b"VP8 " => Some((number(26, 2) & 0x3fff, number(28, 2) & 0x3fff)),
        b"VP8L" => {
            let bits = number(21, 4);
            Some(((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1))
        }
        b"VP8X" => Some((number(24, 3) + 1, number(27, 3) + 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        icon: String,
        ok: bool,
    }

    #[test]
    fn shared_cases() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../adapters/fixtures/column-icons.json"
        );
        let cases: Vec<Case> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(!cases.is_empty());
        for c in cases {
            assert_eq!(is_icon(&c.icon), c.ok, "{}", c.name);
        }
    }

    #[test]
    fn a_large_image_is_refused() {
        let icon = |bytes: usize| {
            let mut image = b"RIFF0000WEBPVP8X".to_vec();
            image.resize(bytes, 0);
            format!("{PREFIX}{}", STANDARD.encode(image))
        };
        assert!(is_icon(&icon(40_000)));
        assert!(!is_icon(&icon(50_000)));
    }
}
