//! メディアの保存（architecture.md §4.6）。
//!
//! 右クリックで選ばれた保存の命令（`request_save`）を、保存するファイルの一覧（`plan`）にして、
//! そのカラムのプロファイルの Cookie を取り、別スレッドでダウンロードする。

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Emitter, Manager};

use crate::adapter_bridge::{MediaKind, MediaRef, PostRef};
use crate::ipc::{event, DownloadProgress, Notice};
use crate::state::AppState;
use crate::workspace::{ColumnId, SiteId};

pub mod download;
pub mod filename;

use download::{download, DownloadError, DownloadJob, DownloadOutcome};
use filename::{render_filename, FilenameVars, TemplateError};

/// 投稿の中のどれを保存するか。`usize` は `PostRef::media` の index
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveSelection {
    /// 1 枚だけ
    One(usize),
    /// 投稿内のすべての画像
    AllImages,
    /// 動画（1 本）
    Video(usize),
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
    pub dest: PathBuf,
    pub file_name: String,
    pub kind: MediaKind,
}

/// サイトごとのサブフォルダ名（F5-4）
fn site_folder(site: SiteId) -> &'static str {
    match site {
        SiteId::X => "X",
        SiteId::Pommu => "Pommu",
        SiteId::Chiact => "Chiact",
    }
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
    }
}

/// 保存先とファイル名を決める。`date` は `YYYYMMDD`
pub fn plan(
    req: &SaveRequest,
    save_root: &Path,
    template: &str,
    date: &str,
) -> Result<Vec<PlannedFile>, TemplateError> {
    let dir = save_root.join(site_folder(req.post.site));
    selected(&req.post, req.selection)
        .into_iter()
        .map(|m| {
            let file_name = render_filename(
                template,
                &FilenameVars {
                    site: req.post.site,
                    account: req.post.account.clone(),
                    post_id: req.post.post_id.clone(),
                    media_id: m.media_id.clone(),
                    n: m.index as u32 + 1,
                    date: date.to_string(),
                    ext: m.ext.clone(),
                },
            )?;
            Ok(PlannedFile {
                url: m.url.clone(),
                dest: dir.join(&file_name),
                file_name,
                kind: m.kind.clone(),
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

fn today() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:04}{:02}{:02}", t.wYear, t.wMonth, t.wDay)
}

fn notice(app: &AppHandle, column: &ColumnId, message: String) {
    let _ = app.emit(
        event::NOTICE,
        Notice {
            column: Some(column.clone()),
            message,
        },
    );
}

/// 保存の命令を受け取る入口（UI スレッドから呼ぶ）。ダウンロードは別スレッドで行う
pub fn request_save(app: &AppHandle, req: SaveRequest) {
    let settings = app.state::<AppState>().snapshot().settings;
    let Some(root) = resolve_save_root(app, &settings.save_root) else {
        return notice(
            app,
            &req.column,
            "保存先のフォルダを決められませんでした".into(),
        );
    };
    let files = match plan(&req, &root, &settings.filename_template, &today()) {
        Ok(f) if !f.is_empty() => f,
        Ok(_) => return notice(app, &req.column, "保存するものがありません".into()),
        Err(e) => {
            return notice(
                app,
                &req.column,
                format!("ファイル名の規則が使えません（{e}）"),
            )
        }
    };
    let app = app.clone();
    let column = req.column.clone();
    let referer = req.post.url.to_string();
    // 1 つの投稿のメディアは同じサイトのものなので、Cookie は最初の URL の分を使い回す
    let first = files[0].url.clone();
    crate::site_host::cookie_header(&req.column, &first, move |cookies| {
        std::thread::spawn(move || run_all(&app, &column, files, cookies, referer));
    });
}

fn run_all(
    app: &AppHandle,
    column: &ColumnId,
    files: Vec<PlannedFile>,
    cookies: Option<String>,
    referer: String,
) {
    let total = files.len();
    let (mut saved, mut existed) = (0usize, 0usize);
    let mut failure: Option<(String, DownloadError)> = None;
    let mut last: Option<PathBuf> = None;
    for f in files {
        let job = DownloadJob {
            url: f.url.clone(),
            dest: f.dest.clone(),
            cookies: cookies.clone(),
            referer: Some(referer.clone()),
        };
        let show_progress = f.kind == MediaKind::Video;
        let result = download(&job, &mut |got, total| {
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
        });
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
    notice(app, column, summary(total, saved, existed, failure, last));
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
        return format!("{file} を保存できませんでした（{e}）");
    }
    if total == 1 {
        return if saved == 1 {
            format!("保存しました：{}", name(&last))
        } else {
            format!("保存済みです：{}", name(&last))
        };
    }
    match existed {
        0 => format!("{saved} 件を保存しました"),
        _ => format!("{saved} 件を保存しました（{existed} 件は保存済み）"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter_bridge::{parse_resolve, Resolved};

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
    fn all_images_skip_the_video_and_go_under_the_site_folder() {
        let files = plan(
            &req(SaveSelection::AllImages),
            Path::new("R"),
            "{account}_{mediaId}",
            "20261220",
        )
        .unwrap();
        assert_eq!(names(&files), ["alice_AAA.jpg", "alice_BBB.png"]);
        assert_eq!(
            files[0].dest,
            Path::new("R").join("X").join("alice_AAA.jpg")
        );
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
            "a.mp4 を保存できませんでした（サーバーが 403 を返しました）"
        );
    }
}
