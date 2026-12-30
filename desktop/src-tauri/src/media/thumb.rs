//! 「あとで見る」の一覧に出す小さな画像（architecture.md §4.7）。追加したときに 1 回だけ、保存と同じ取り方で取る。

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use tauri::AppHandle;
use url::Url;

use crate::adapter_bridge::PostRef;
use crate::site_host::PageJob;
use crate::workspace::ColumnId;

use super::download::{fetch_into, DownloadError, DownloadJob};
use super::{ask_page, referer_of, Saving};

/// 一覧に出す大きさ（72 px）の 3 倍ほど
const SIDE: u32 = 240;
const QUALITY: u8 = 80;

/// 取れたら、正方形に切った JPEG を `done` に渡す。取れなければ何もしない（UI スレッドから呼ぶ）
pub fn request_thumb(
    app: &AppHandle,
    column: &ColumnId,
    post: &PostRef,
    url: Url,
    done: impl FnOnce(&AppHandle, Vec<u8>) + Send + 'static,
) {
    let (app, id) = (app.clone(), column.clone());
    let via_page = post.site.images_via_page();
    let mut job = DownloadJob {
        url: url.clone(),
        dest: PathBuf::new(),
        cookies: None,
        user_agent: None,
        referer: Some(referer_of(post)),
        webp_to_png: false,
        redirect_hosts: post.site.media_redirect_hosts(),
    };
    let saving = Saving::begin();
    crate::site_host::browser_headers(column, &url, move |headers| {
        std::thread::spawn(move || {
            let _saving = saving;
            job.cookies = headers.cookies;
            job.user_agent = headers.user_agent;
            let fetched = if via_page {
                ask_page(&app, &id, PageJob::Fetch(job.url))
            } else {
                download(&job)
            };
            let small = fetched.and_then(|bytes| {
                // AVIF を読む部品はないので、ページに変えさせる
                let bytes = match bytes.get(4..12) {
                    Some(b"ftypavif") => ask_page(&app, &id, PageJob::ToPng(bytes))?,
                    _ => bytes,
                };
                shrink(&bytes)
            });
            if let Ok(jpeg) = small {
                done(&app, jpeg);
            }
        });
    });
}

fn download(job: &DownloadJob) -> Result<Vec<u8>, DownloadError> {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let part = std::env::temp_dir().join(format!("snacchi-thumb-{}-{n}", std::process::id()));
    let bytes = fetch_into(job, &part, &mut |_, _| {})
        .and_then(|()| std::fs::read(&part).map_err(|e| DownloadError::Io(e.to_string())));
    let _ = std::fs::remove_file(&part);
    bytes
}

fn shrink(bytes: &[u8]) -> Result<Vec<u8>, DownloadError> {
    let failed = |e: image::ImageError| DownloadError::Convert(e.to_string());
    let small = image::load_from_memory(bytes)
        .map_err(failed)?
        .resize_to_fill(SIDE, SIDE, FilterType::Triangle)
        .into_rgb8();
    let mut out = Cursor::new(vec![]);
    small
        .write_with_encoder(JpegEncoder::new_with_quality(&mut out, QUALITY))
        .map_err(failed)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_format_becomes_a_small_square_jpeg() {
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::WebP,
        ] {
            let mut file = Cursor::new(vec![]);
            image::DynamicImage::new_rgb8(900, 300)
                .write_to(&mut file, format)
                .unwrap();
            let small = shrink(file.get_ref()).unwrap();
            assert_eq!(
                image::guess_format(&small).unwrap(),
                image::ImageFormat::Jpeg
            );
            let small = image::load_from_memory(&small).unwrap();
            assert_eq!((small.width(), small.height()), (SIDE, SIDE));
        }
        assert!(shrink(b"not an image").is_err());
    }
}
