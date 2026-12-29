//! 開いているページのファビコンを取る（architecture.md §4.2「カラムのアイコン」）。
//!
//! 候補の URL はページが決めるので、信用しない。Cookie も Referer も送らず、https だけを、大きさを限って読む。
//! 大きさをそろえて `Column::icon` の形にするのは、SVG や ICO も読める枠の UI（`iconImage.ts`）

use std::io::{Cursor, Read};
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};

use crate::adapter_bridge::PageIcon;
use crate::ipc::Favicon;

const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// 候補 1 つにかける時間（転送も含む）
const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_REDIRECTS: u32 = 3;
/// 画像の 1 辺の上限。小さなファイルでも、開くとメモリーを使い切る画像がある
const MAX_SIDE: u32 = 4096;

/// 候補を `skip` 番目から順に試し、最初に取れた画像を返す
pub fn fetch(icons: Vec<PageIcon>, skip: u32, user_agent: &str) -> Option<Favicon> {
    first(icons, skip, user_agent, true)
}

fn first(icons: Vec<PageIcon>, skip: u32, user_agent: &str, https_only: bool) -> Option<Favicon> {
    let agent = ureq::AgentBuilder::new()
        .https_only(https_only)
        .redirects(MAX_REDIRECTS)
        .timeout(TIMEOUT)
        .user_agent(user_agent)
        .build();
    let rest = (0u32..).zip(icons).skip(skip as usize);
    rest.into_iter().find_map(|(index, icon)| {
        let bytes = match icon {
            PageIcon::Inline(data) => inline(&data)?,
            PageIcon::Remote(url) => get(&agent, url.as_str())?,
        };
        let mime = image_type(&bytes)?;
        let image = format!("data:{mime};base64,{}", STANDARD.encode(bytes));
        Some(Favicon { image, index })
    })
}

/// ページに書き込まれた画像の中身
fn inline(data: &str) -> Option<Vec<u8>> {
    let (head, body) = data.split_once(',')?;
    let body: Vec<u8> = percent_encoding::percent_decode_str(body).collect();
    if head.ends_with(";base64") {
        STANDARD.decode(body).ok()
    } else {
        Some(body)
    }
}

fn get(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let response = agent.get(url).call().ok()?;
    let mut bytes = vec![];
    let mut body = response.into_reader().take(MAX_BYTES + 1);
    body.read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}

/// PNG・JPEG・WebP が、開いてよい大きさか。大きさは先頭だけを読む
fn fits(bytes: &[u8]) -> bool {
    image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_dimensions().ok())
        .is_some_and(|(w, h)| w <= MAX_SIDE && h <= MAX_SIDE)
}

/// 中身から見分けた画像の種類。画像がないときに、200 でページを返すサイトがあるので、サーバーの言う種類は見ない
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => fits(bytes).then_some("image/png"),
        [0xff, 0xd8, 0xff, ..] => fits(bytes).then_some("image/jpeg"),
        [b'G', b'I', b'F', b'8', _, _, w0, w1, h0, h1, ..] => {
            let side = |a: &u8, b: &u8| u32::from(u16::from_le_bytes([*a, *b]));
            (side(w0, w1) <= MAX_SIDE && side(h0, h1) <= MAX_SIDE).then_some("image/gif")
        }
        [0, 0, 1, 0, ..] => Some("image/x-icon"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => {
            fits(bytes).then_some("image/webp")
        }
        _ => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_lowercase();
            let head = head.trim_start_matches('\u{feff}').trim_start();
            let markup = ["<svg", "<?xml", "<!--", "<!doctype"];
            (markup.iter().any(|m| head.starts_with(m))
                && head.contains("<svg")
                && !head.contains("<html"))
            .then_some("image/svg+xml")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use url::Url;

    /// `side` px 四方と書かれた PNG の先頭
    fn png(side: u32) -> Vec<u8> {
        let mut file = Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(side, 1)
            .write_to(&mut file, image::ImageFormat::Png)
            .unwrap();
        file.into_inner()
    }

    /// パスごとに決まった応答を返すサーバー
    fn serve(routes: Vec<(&'static str, &'static str, Vec<u8>)>) -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                reader.read_line(&mut line).unwrap();
                while reader.read_line(&mut String::new()).unwrap_or(0) > 2 {}
                let path = line.split(' ').nth(1).unwrap_or_default();
                let found = routes.iter().find(|(p, ..)| *p == path);
                let (head, body) = found.map_or(("404 Not Found", &[][..]), |(_, h, b)| (*h, b));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });
        Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap()
    }

    fn at(base: &Url, paths: &[&str]) -> Vec<PageIcon> {
        let url = |p: &&str| PageIcon::Remote(base.join(p).unwrap());
        paths.iter().map(url).collect()
    }

    #[test]
    fn takes_the_first_candidate_that_is_an_image_and_can_go_on() {
        let page = b"<!doctype html><html><svg></svg></html>".to_vec();
        let base = serve(vec![
            ("/page", "200 OK", page),
            ("/moved", "302 Found\r\nLocation: /icon.png", vec![]),
            ("/icon.png", "200 OK", png(1)),
        ]);
        let found = |index| {
            let image = format!("data:image/png;base64,{}", STANDARD.encode(png(1)));
            Some(Favicon { image, index })
        };
        let icons = at(&base, &["none", "page", "moved", "icon.png"]);
        assert_eq!(first(icons.clone(), 0, "test", false), found(2));
        assert_eq!(first(icons.clone(), 3, "test", false), found(3));
        assert_eq!(first(icons.clone(), 4, "test", false), None);
        assert_eq!(fetch(icons, 0, "test"), None, "https だけ");
    }

    #[test]
    fn an_image_that_is_too_large_is_skipped() {
        let mut heavy = png(1);
        heavy.resize(MAX_BYTES as usize + 1, 0);
        let base = serve(vec![
            ("/heavy.png", "200 OK", heavy),
            ("/wide.png", "200 OK", png(MAX_SIDE + 1)),
        ]);
        let icons = at(&base, &["heavy.png", "wide.png"]);
        assert_eq!(first(icons, 0, "test", false), None);
    }

    #[test]
    fn images_written_in_the_page_are_checked_too() {
        let icons = |data: &str| vec![PageIcon::Inline(data.into())];
        let get = |data: &str| first(icons(data), 0, "test", false).map(|f| f.image);
        let svg = format!(
            "data:image/svg+xml;base64,{}",
            STANDARD.encode("<svg a='#'/>")
        );
        assert_eq!(
            get("data:image/svg+xml,%3Csvg a='%23'/%3E"),
            Some(svg.clone())
        );
        assert_eq!(get(&svg), Some(svg));
        assert_eq!(get("data:image/x-icon;,"), None);
        assert_eq!(get("data:image/png;base64,%%"), None);
    }

    #[test]
    fn svg_is_told_from_a_page() {
        let svg = b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        assert_eq!(image_type(svg), Some("image/svg+xml"));
        assert_eq!(image_type(b"<html><svg></svg></html>"), None);
        assert_eq!(image_type(b""), None);
    }
}
