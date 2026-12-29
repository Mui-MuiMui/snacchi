//! 開いているページのファビコンを取る（architecture.md §4.2「カラムのアイコン」）。
//!
//! 候補の URL はページが決めるので、信用しない。Cookie も Referer も送らず、https だけを、大きさを限って読む。
//! 大きさをそろえて `Column::icon` の形にするのは、SVG や ICO も読める枠の UI（`iconImage.ts`）

use std::io::Read;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};

use crate::adapter_bridge::PageIcon;

const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// 候補 1 つにかける時間（転送も含む）
const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_REDIRECTS: u32 = 3;

/// 候補を先頭から試し、最初に取れた画像を data URL で返す
pub fn fetch(icons: Vec<PageIcon>, user_agent: &str) -> Option<String> {
    first(icons, user_agent, true)
}

fn first(icons: Vec<PageIcon>, user_agent: &str, https_only: bool) -> Option<String> {
    let agent = ureq::AgentBuilder::new()
        .https_only(https_only)
        .redirects(MAX_REDIRECTS)
        .timeout(TIMEOUT)
        .user_agent(user_agent)
        .build();
    icons.into_iter().find_map(|icon| match icon {
        PageIcon::Inline(data) => Some(data),
        PageIcon::Remote(url) => {
            let bytes = get(&agent, url.as_str())?;
            let mime = image_type(&bytes)?;
            Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
        }
    })
}

fn get(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let response = agent.get(url).call().ok()?;
    let mut bytes = vec![];
    let mut body = response.into_reader().take(MAX_BYTES + 1);
    body.read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}

/// 中身から見分けた画像の種類。画像がないときに、200 でページを返すサイトがあるので、サーバーの言う種類は見ない
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [0, 0, 1, 0, ..] => Some("image/x-icon"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f', ..] => Some("image/avif"),
        _ => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_lowercase();
            let head = head.trim_start_matches('\u{feff}').trim_start();
            let markup = ["<svg", "<?xml", "<!--", "<!doctype svg"];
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

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

    /// パスごとに決まった応答を返すサーバー
    fn serve(routes: &'static [(&'static str, &'static str, &'static [u8])]) -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                reader.read_line(&mut line).unwrap();
                while reader.read_line(&mut String::new()).unwrap_or(0) > 2 {}
                let path = line.split(' ').nth(1).unwrap_or_default();
                let (_, head, body) =
                    routes
                        .iter()
                        .find(|(p, ..)| *p == path)
                        .unwrap_or(&("", "404 Not Found", b""));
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
    fn takes_the_first_candidate_that_is_an_image() {
        let base = serve(&[
            (
                "/page",
                "200 OK",
                b"<!doctype html><html><svg></svg></html>",
            ),
            ("/moved", "302 Found\r\nLocation: /icon.png", b""),
            ("/icon.png", "200 OK", PNG),
        ]);
        let got = first(at(&base, &["none", "page", "moved"]), "test", false);
        let png = format!("data:image/png;base64,{}", STANDARD.encode(PNG));
        assert_eq!(got, Some(png));
        assert_eq!(first(at(&base, &["none", "page"]), "test", false), None);
        assert_eq!(fetch(at(&base, &["icon.png"]), "test"), None, "https だけ");
    }

    #[test]
    fn an_image_that_is_too_large_is_skipped() {
        static BIG: [u8; MAX_BYTES as usize + 1] = {
            let mut b = [0; MAX_BYTES as usize + 1];
            b[2] = 1;
            b
        };
        static ROUTES: &[(&str, &str, &[u8])] = &[("/big.ico", "200 OK", &BIG)];
        let base = serve(ROUTES);
        assert_eq!(first(at(&base, &["big.ico"]), "test", false), None);
    }

    #[test]
    fn svg_is_told_from_a_page() {
        let svg = b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        assert_eq!(image_type(svg), Some("image/svg+xml"));
        assert_eq!(image_type(b"<html><svg></svg></html>"), None);
        assert_eq!(image_type(b""), None);
    }
}
