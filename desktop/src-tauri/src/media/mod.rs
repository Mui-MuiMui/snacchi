//! メディアの保存（architecture.md §4.6）。
//!
//! 右クリックで選ばれた保存の命令（`request_save`）を、保存するファイルの一覧（`plan`）にして、
//! そのカラムのプロファイルの Cookie を取り、別スレッドでダウンロードする。

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::adapter_bridge::{MediaKind, MediaRef, PostRef};
use crate::ipc::{event, DownloadProgress, Notice};
use crate::lang::tr;
use crate::site_host::{BrowserHeaders, PageFetchError, PageJob};
use crate::state::AppState;
use crate::workspace::ColumnId;

pub mod download;
pub mod filename;
mod hls;
mod remux;
mod thumb;

use download::{fetch_into, store, DownloadError, DownloadJob, DownloadOutcome};
use filename::{render_filename, FilenameVars, TemplateError};
pub use thumb::request_thumb;

/// ページに頼んだ画像（取得、変換）を待つ時間
const PAGE_TIMEOUT: Duration = Duration::from_secs(60);

/// 投稿の中のどれを保存するか。`usize` は `PostRef::media` の index
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveSelection {
    /// 1 枚だけ
    One(usize),
    /// 投稿内のすべての画像
    AllImages,
    /// 動画（1 本）
    Video(usize),
    /// いいねした投稿の、すべての画像と動画。1 件ずつ、間をあけて保存する
    Liked,
}

/// 右クリックのメニューで保存が選ばれたときの命令。`post` は `adapter_bridge` の検査を通ったもの
#[derive(Debug, Clone)]
pub struct SaveRequest {
    pub column: ColumnId,
    pub post: PostRef,
    pub selection: SaveSelection,
}

/// 保存する 1 ファイル
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFile {
    pub url: url::Url,
    /// `url` がエラーのときに取る先
    pub fallback_url: Option<url::Url>,
    pub dest: PathBuf,
    pub file_name: String,
    pub kind: MediaKind,
    /// カラムのページに取らせる
    pub via_page: bool,
    /// 取得した WebP を PNG に変えて保存する
    pub webp_to_png: bool,
    /// 取得した AVIF を、カラムのページに PNG に変えさせて保存する
    pub avif_to_png: bool,
    /// 転送についていってよいホスト
    pub redirect_hosts: &'static [&'static str],
}

fn selected(post: &PostRef, selection: SaveSelection) -> Vec<&MediaRef> {
    let pick = |i: usize, kind: MediaKind| {
        post.media
            .iter()
            .filter(|m| m.index == i && m.kind == kind)
            .collect::<Vec<_>>()
    };
    match selection {
        SaveSelection::One(i) => pick(i, MediaKind::Image),
        SaveSelection::Video(i) => pick(i, MediaKind::Video),
        SaveSelection::AllImages => post
            .media
            .iter()
            .filter(|m| m.kind == MediaKind::Image)
            .collect(),
        SaveSelection::Liked => post.media.iter().collect(),
    }
}

/// 保存先とファイル名を決める。`date` は `YYYYMMDD`。
/// 規則の `/` はフォルダの区切り。どの保存先も `save_root` の下に収まる
pub fn plan(
    req: &SaveRequest,
    save_root: &Path,
    template: &str,
    date: &str,
) -> Result<Vec<PlannedFile>, TemplateError> {
    selected(&req.post, req.selection)
        .into_iter()
        .map(|m| {
            // Pommu は WebP、Chiact は AVIF でしか取れない。保存するときに PNG にする
            let is = |ext| m.kind == MediaKind::Image && m.ext.eq_ignore_ascii_case(ext);
            let (webp_to_png, avif_to_png) = (is("webp"), is("avif"));
            let rel = render_filename(
                template,
                &FilenameVars {
                    site: req.post.site,
                    account: req.post.account.clone(),
                    post_id: req.post.post_id.clone(),
                    media_id: m.media_id.clone(),
                    n: m.index as u32 + 1,
                    date: date.to_string(),
                    ext: if webp_to_png || avif_to_png {
                        "png".into()
                    } else {
                        m.ext.clone()
                    },
                },
            )?;
            let mut dest = save_root.to_path_buf();
            let mut file_name = String::new();
            for seg in rel.split('/') {
                // 部分は render_filename が整えているが、外に出ないことをここでも確かめる
                let mut comps = Path::new(seg).components();
                match (comps.next(), comps.next()) {
                    (Some(Component::Normal(_)), None) => {}
                    _ => return Err(TemplateError::OutsideRoot),
                }
                dest.push(seg);
                file_name = seg.to_string();
            }
            if !dest.starts_with(save_root) {
                return Err(TemplateError::OutsideRoot);
            }
            Ok(PlannedFile {
                url: m.url.clone(),
                fallback_url: m.fallback_url.clone(),
                dest,
                file_name,
                kind: m.kind.clone(),
                via_page: m.kind == MediaKind::Image && req.post.site.images_via_page(),
                webp_to_png,
                avif_to_png,
                redirect_hosts: req.post.site.media_redirect_hosts(),
            })
        })
        .collect()
}

/// 保存先が未設定なら ピクチャ\snacchi
fn resolve_save_root(app: &AppHandle, configured: &str) -> Option<PathBuf> {
    if configured.trim().is_empty() {
        app.path().picture_dir().ok().map(|p| p.join("snacchi"))
    } else {
        Some(PathBuf::from(configured))
    }
}

pub(crate) fn today() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:04}{:02}{:02}", t.wYear, t.wMonth, t.wDay)
}

fn notice(app: &AppHandle, column: &ColumnId, message: String, failed: bool) {
    let _ = app.emit(
        event::NOTICE,
        Notice {
            column: Some(column.clone()),
            message,
            failed,
        },
    );
}

fn referer_of(post: &PostRef) -> String {
    match &post.url {
        Some(url) => url.to_string(),
        None => post.site.home_url().unwrap_or_default().to_string(),
    }
}

/// 保存の命令を受け取る入口（UI スレッドから呼ぶ）。ダウンロードは別スレッドで行う
pub fn request_save(app: &AppHandle, req: SaveRequest) {
    let settings = app.state::<AppState>().snapshot().settings;
    let Some(root) = resolve_save_root(app, &settings.save_root) else {
        return notice(
            app,
            &req.column,
            tr(
                "保存先のフォルダが見つかりませんでした",
                "Couldn’t find the folder to save to",
            )
            .into(),
            true,
        );
    };
    let files = match plan(&req, &root, &settings.filename_template, &today()) {
        Ok(f) if !f.is_empty() => f,
        Ok(_) => {
            return notice(
                app,
                &req.column,
                tr("保存するものがありません", "Nothing to save").into(),
                false,
            )
        }
        Err(e) => {
            return notice(
                app,
                &req.column,
                tr!(
                    "ファイル名の形式が使えません（{e}）",
                    "This file name format can’t be used ({e})"
                ),
                true,
            )
        }
    };
    let app = app.clone();
    let column = req.column.clone();
    let referer = referer_of(&req.post);
    // 1 つの投稿のメディアは同じサイトのものなので、Cookie は最初の URL の分を使い回す
    let first = files[0].url.clone();
    let saving = Saving::begin();
    let liked = req.selection == SaveSelection::Liked;
    let interval = req.post.site.liked_save_interval();
    crate::site_host::browser_headers(&req.column, &first, move |headers| {
        std::thread::spawn(move || {
            let _saving = saving;
            if liked {
                let mut last = LIKED_FETCHED.lock().unwrap_or_else(PoisonError::into_inner);
                run_all(&app, &column, files, headers, referer, || {
                    if let Some(at) = *last {
                        std::thread::sleep(interval.saturating_sub(at.elapsed()));
                    }
                    *last = Some(Instant::now());
                })
            } else {
                run_all(&app, &column, files, headers, referer, || {})
            }
        });
    });
}

/// いいねした投稿の保存で、最後に取りに行った時刻。保存の間ずっとロックして、1 件ずつにする
static LIKED_FETCHED: Mutex<Option<Instant>> = Mutex::new(None);

/// 動いている保存の数
static SAVING: AtomicUsize = AtomicUsize::new(0);

struct Saving;

impl Saving {
    fn begin() -> Self {
        SAVING.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Saving {
    fn drop(&mut self) {
        SAVING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// 保存が終わるまで待つ。更新で終了するときに、途中の保存を捨てないため
pub fn wait_for_saves() {
    while SAVING.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// `before_fetch` は、取りに行く直前に呼ぶ。保存済みのファイルでは呼ばない
fn run_all(
    app: &AppHandle,
    column: &ColumnId,
    files: Vec<PlannedFile>,
    headers: BrowserHeaders,
    referer: String,
    mut before_fetch: impl FnMut(),
) {
    let total = files.len();
    let (mut saved, mut existed) = (0usize, 0usize);
    let mut failure: Option<(String, DownloadError)> = None;
    let mut last: Option<PathBuf> = None;
    for f in files {
        let mut job = DownloadJob {
            url: f.url.clone(),
            dest: f.dest.clone(),
            cookies: headers.cookies.clone(),
            user_agent: headers.user_agent.clone(),
            referer: Some(referer.clone()),
            webp_to_png: f.webp_to_png,
            redirect_hosts: f.redirect_hosts,
        };
        let show_progress = f.kind == MediaKind::Video;
        let mut on_progress = |got, total| {
            if show_progress {
                let _ = app.emit(
                    event::DOWNLOAD_PROGRESS,
                    DownloadProgress {
                        column: column.clone(),
                        file_name: f.file_name.clone(),
                        received_bytes: got,
                        total_bytes: total,
                    },
                );
            }
        };
        let io = |e: std::io::Error| DownloadError::Io(e.to_string());
        let mut fetch = |job: &DownloadJob, part: &Path| {
            before_fetch();
            if f.via_page {
                let bytes = ask_page(app, column, PageJob::Fetch(f.url.clone()))?;
                std::fs::write(part, bytes).map_err(io)?;
            } else if hls::is_playlist(&job.url) {
                hls::fetch_into(job, part, &mut on_progress)?;
            } else {
                fetch_into(job, part, &mut on_progress)?;
            }
            if f.avif_to_png {
                let bytes = std::fs::read(part).map_err(io)?;
                let png = ask_page(app, column, PageJob::ToPng(bytes)).map_err(|e| match e {
                    DownloadError::Network(m) => DownloadError::Convert(m),
                    e => e,
                })?;
                std::fs::write(part, png).map_err(io)?;
            }
            Ok(())
        };
        let mut result = store(&job, |part| fetch(&job, part));
        if let (Err(DownloadError::Status(_)), Some(url)) = (&result, &f.fallback_url) {
            job.url = url.clone();
            job.cookies = None; // `url` のホストの分なので、よそへ送らない
            result = store(&job, |part| fetch(&job, part));
        }
        match result {
            Ok(DownloadOutcome::Saved(p)) => {
                saved += 1;
                last = Some(p);
            }
            Ok(DownloadOutcome::AlreadyExists(p)) => {
                existed += 1;
                last = Some(p);
            }
            Err(e) => {
                failure = Some((f.file_name, e));
                break;
            }
        }
    }
    let failed = failure.is_some();
    notice(
        app,
        column,
        summary(total, saved, existed, failure, last),
        failed,
    );
}

/// カラムのページに頼んで、終わるまで待つ（保存のスレッドから呼ぶ）
fn ask_page(app: &AppHandle, column: &ColumnId, job: PageJob) -> Result<Vec<u8>, DownloadError> {
    let (tx, rx) = std::sync::mpsc::channel();
    let column = column.clone();
    app.run_on_main_thread(move || {
        crate::site_host::run_in_page(
            &column,
            &job,
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
        );
    })
    .map_err(|e| DownloadError::Network(e.to_string()))?;
    match rx.recv_timeout(PAGE_TIMEOUT) {
        Ok(Ok(bytes)) => Ok(bytes),
        Ok(Err(PageFetchError::Status(code))) => Err(DownloadError::Status(code)),
        Ok(Err(PageFetchError::Failed(m))) => Err(DownloadError::Network(m)),
        Err(_) => Err(DownloadError::Network(
            tr("応答がありません", "no response").into(),
        )),
    }
}

fn summary(
    total: usize,
    saved: usize,
    existed: usize,
    failure: Option<(String, DownloadError)>,
    last: Option<PathBuf>,
) -> String {
    let name = |p: &Option<PathBuf>| {
        p.as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    if let Some((file, e)) = failure {
        return tr!(
            "保存できませんでした：{e}：{file}",
            "Couldn’t save {file}: {e}"
        );
    }
    if total == 1 {
        return if saved == 1 {
            tr!("保存しました：{}", "Saved: {}", name(&last))
        } else {
            tr!("保存済みです：{}", "Already saved: {}", name(&last))
        };
    }
    match existed {
        0 => tr!("{saved} 件を保存しました", "Saved {saved} files"),
        _ => tr!(
            "{saved} 件を保存しました（{existed} 件は保存済み）",
            "Saved {saved} new, {existed} already saved"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter_bridge::{parse_resolve, Resolved};
    use crate::workspace::SiteId;

    fn post() -> PostRef {
        let json = r#"{"ok":true,"post":{"site":"x","postId":"99","account":"alice",
            "url":"https://x.com/alice/status/99",
            "media":[
              {"kind":"image","index":0,"mediaId":"AAA","url":"https://pbs.twimg.com/media/AAA?name=orig","ext":"jpg"},
              {"kind":"image","index":1,"mediaId":"BBB","url":"https://pbs.twimg.com/media/BBB?name=orig","ext":"png"},
              {"kind":"video","index":2,"mediaId":null,"url":"https://video.twimg.com/v/1.mp4","ext":"mp4"}]}}"#;
        match parse_resolve(SiteId::X, json).expect("fixture") {
            Resolved::Found { post, .. } => post,
            other => panic!("{other:?}"),
        }
    }

    fn req(selection: SaveSelection) -> SaveRequest {
        SaveRequest {
            column: ColumnId("c1".into()),
            post: post(),
            selection,
        }
    }

    fn names(files: &[PlannedFile]) -> Vec<String> {
        files.iter().map(|f| f.file_name.clone()).collect()
    }

    #[test]
    fn all_images_skip_the_video_and_go_directly_under_the_root() {
        let files = plan(
            &req(SaveSelection::AllImages),
            Path::new("R"),
            "{account}_{mediaId}",
            "20261220",
        )
        .unwrap();
        assert_eq!(names(&files), ["alice_AAA.jpg", "alice_BBB.png"]);
        assert_eq!(files[0].dest, Path::new("R").join("alice_AAA.jpg"));
        assert!(files.iter().all(|f| !f.webp_to_png));
    }

    #[test]
    fn slash_in_the_template_makes_folders_under_the_root() {
        let files = plan(
            &req(SaveSelection::AllImages),
            Path::new("R"),
            "{site}/{account}/{mediaId}",
            "d",
        )
        .unwrap();
        assert_eq!(names(&files), ["AAA.jpg", "BBB.png"]);
        assert_eq!(
            files[0].dest,
            Path::new("R").join("x").join("alice").join("AAA.jpg")
        );
    }

    #[test]
    fn destinations_never_leave_the_root() {
        let mut r = req(SaveSelection::AllImages);
        r.post.account = "..\\..\\evil/../x".into();
        r.post.media[0].media_id = Some("/etc/passwd".into());
        r.post.media[1].media_id = Some("C:\\win".into());
        let root = Path::new("R");
        for t in [
            "{account}/{mediaId}",
            "{site}/{account}_{mediaId}",
            "C:/{mediaId}",
            "{mediaId}",
        ] {
            for f in plan(&r, root, t, "d").unwrap() {
                let rel = f.dest.strip_prefix(root).expect(t);
                assert!(
                    rel.components().all(|c| matches!(c, Component::Normal(_))),
                    "{t}: {:?}",
                    f.dest
                );
            }
        }
        for t in [
            "/{mediaId}",
            "../{mediaId}",
            "a/../{mediaId}",
            "a//b",
            "{mediaId}/..",
        ] {
            assert!(plan(&r, root, t, "d").is_err(), "{t}");
        }
    }

    #[test]
    fn webp_images_are_planned_as_png() {
        let mut r = req(SaveSelection::One(0));
        r.post.media[0].ext = "webp".into();
        let files = plan(&r, Path::new("R"), "{account}_{mediaId}", "d").unwrap();
        assert_eq!(names(&files), ["alice_AAA.png"]);
        assert!(files[0].webp_to_png);
    }

    #[test]
    fn avif_images_are_planned_as_png() {
        let mut r = req(SaveSelection::One(0));
        r.post.media[0].ext = "avif".into();
        let files = plan(&r, Path::new("R"), "{account}_{mediaId}", "d").unwrap();
        assert_eq!(names(&files), ["alice_AAA.png"]);
        assert!(files[0].avif_to_png && !files[0].webp_to_png);
    }

    #[test]
    fn one_and_video_pick_only_the_matching_kind() {
        let one = plan(
            &req(SaveSelection::One(1)),
            Path::new("R"),
            "{account}_{mediaId}",
            "d",
        )
        .unwrap();
        assert_eq!(names(&one), ["alice_BBB.png"]);
        // 画像の番号に動画は選べない
        assert!(
            plan(&req(SaveSelection::One(2)), Path::new("R"), "{n}", "d")
                .unwrap()
                .is_empty()
        );
        // 画像 ID のない動画は {postId}_{n}（n は 1 から）
        let v = plan(
            &req(SaveSelection::Video(2)),
            Path::new("R"),
            "{account}_{mediaId}",
            "d",
        )
        .unwrap();
        assert_eq!(names(&v), ["alice_99_3.mp4"]);
    }

    #[test]
    fn a_liked_post_saves_images_and_videos_under_the_usual_names() {
        let root = Path::new("R");
        let plan = |s| plan(&req(s), root, "{account}_{mediaId}", "d").unwrap();
        let liked = plan(SaveSelection::Liked);
        assert_eq!(
            names(&liked),
            ["alice_AAA.jpg", "alice_BBB.png", "alice_99_3.mp4"]
        );
        // 手で保存したものと同じ名前なので、保存済みのものは飛ばされる
        assert_eq!(liked[..2], plan(SaveSelection::AllImages));
        assert_eq!(liked[2..], plan(SaveSelection::Video(2)));
    }

    #[test]
    fn bad_template_is_reported() {
        assert!(plan(
            &req(SaveSelection::AllImages),
            Path::new("R"),
            "{nope}",
            "d"
        )
        .is_err());
    }

    #[test]
    fn summaries() {
        let p = Some(PathBuf::from("D:/x/a.jpg"));
        assert_eq!(summary(1, 1, 0, None, p.clone()), "保存しました：a.jpg");
        assert_eq!(summary(1, 0, 1, None, p.clone()), "保存済みです：a.jpg");
        assert_eq!(
            summary(3, 2, 1, None, p.clone()),
            "2 件を保存しました（1 件は保存済み）"
        );
        assert_eq!(
            summary(
                1,
                0,
                0,
                Some(("a.mp4".into(), DownloadError::Status(403))),
                None
            ),
            "保存できませんでした：サーバーが 403 を返しました：a.mp4"
        );
    }
}
