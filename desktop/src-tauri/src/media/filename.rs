//! 保存するファイル名の組み立て（architecture.md §4.6、requirements.md F5-5）。
//!
//! 変数：`{site}` `{account}` `{postId}` `{mediaId}` `{n}` `{date}`。
//! - 画像 ID がない（`media_id` が `None`）ときは `{mediaId}` を `{postId}_{n}` に置き換える。
//!   既定の `{account}_{mediaId}` が `{account}_{postId}_{n}` になる
//! - 規則に書いた `/` はフォルダの区切りになる（`{site}/{account}_{mediaId}`）。
//!   変数の値の中の `/` `\` は区切りにせず `_` にする。規則の中の `\` も `_` にする
//! - 区切った各部分は同じ決まりで安全な名前にする。空・`.`・`..`・先頭の `/` は規則として受け付けない
//! - 戻り値は `/` 区切りの相対パス。最後の部分が拡張子つきのファイル名。拡張子は `vars.ext`（英数字以外は落とす）

use serde::Deserialize;

use crate::lang::tr;
use crate::workspace::SiteId;

const MAX_STEM_CHARS: usize = 150;
const FORBIDDEN: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilenameVars {
    pub site: SiteId,
    pub account: String,
    pub post_id: String,
    pub media_id: Option<String>,
    /// 投稿内の連番（1 から）
    pub n: u32,
    /// `YYYYMMDD`。呼び出し側が今日の日付を渡す（この関数は時計を読まない）
    pub date: String,
    pub ext: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("{}", tr!("不明な変数 {{{0}}} です", "unknown variable {{{0}}}", .0))]
    UnknownVariable(String),
    #[error("{}", tr!("{{ が閉じられていません", "{{ is never closed"))]
    Unclosed,
    #[error("{}", tr!("対応する {{ のない }} があります", "}} has no matching {{"))]
    StrayBrace,
    #[error("{}", tr("ファイル名が空になります", "the file name would be empty"))]
    Empty,
    #[error(
        "{}",
        tr(
            "フォルダ名が空になります（先頭の / や //、. や .. は使えません）",
            "a folder name would be empty (a leading /, //, . and .. aren’t allowed)"
        )
    )]
    BadFolder,
    #[error(
        "{}",
        tr("保存先のフォルダの外に出ます", "the path leaves the save folder")
    )]
    OutsideRoot,
    #[error(
        "{}",
        tr(
            "画像ごとに違う名前になるように、{mediaId} か、{postId} と {n} の両方を入れてください",
            "add {mediaId}, or both {postId} and {n}, so that each image gets its own name"
        )
    )]
    SameName,
}

impl TemplateError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownVariable(_) => "unknown_variable",
            Self::Unclosed => "unclosed",
            Self::StrayBrace => "stray_brace",
            Self::Empty => "empty",
            Self::BadFolder => "bad_folder",
            Self::OutsideRoot => "outside_root",
            Self::SameName => "same_name",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Var {
    Site,
    Account,
    PostId,
    MediaId,
    N,
    Date,
}

#[derive(Debug, PartialEq, Eq)]
enum Part<'a> {
    Text(&'a str),
    Var(Var),
}

fn parse(template: &str) -> Result<Vec<Part<'_>>, TemplateError> {
    let mut parts = Vec::new();
    let mut rest = template;
    while !rest.is_empty() {
        match rest.find(['{', '}']) {
            None => {
                parts.push(Part::Text(rest));
                break;
            }
            Some(i) => {
                if i > 0 {
                    parts.push(Part::Text(&rest[..i]));
                }
                if rest.as_bytes()[i] == b'}' {
                    return Err(TemplateError::StrayBrace);
                }
                let after = &rest[i + 1..];
                let end = after.find('}').ok_or(TemplateError::Unclosed)?;
                let name = &after[..end];
                let var = match name {
                    "site" => Var::Site,
                    "account" => Var::Account,
                    "postId" => Var::PostId,
                    "mediaId" => Var::MediaId,
                    "n" => Var::N,
                    "date" => Var::Date,
                    // `{` が重なった場合（`{{x}`）も、ここで未知の変数として弾く
                    other => return Err(TemplateError::UnknownVariable(other.to_string())),
                };
                parts.push(Part::Var(var));
                rest = &after[end + 1..];
            }
        }
    }
    Ok(parts)
}

/// 設定を保存する前の検査用。仮の値で組み立てて、括弧・変数の綴り・フォルダの区切りを見る。
/// 投稿の中の画像が同じ名前になる形式も受け付けない（2 枚目からが「保存済み」になるため）
pub fn validate_template(template: &str) -> Result<(), TemplateError> {
    let sample = FilenameVars {
        site: SiteId::X,
        account: "a".into(),
        post_id: "1".into(),
        media_id: Some("m".into()),
        n: 1,
        date: "20000101".into(),
        ext: "jpg".into(),
    };
    render_filename(template, &sample)?;
    let parts = parse(template)?;
    let has = |v| parts.contains(&Part::Var(v));
    if has(Var::MediaId) || (has(Var::PostId) && has(Var::N)) {
        Ok(())
    } else {
        Err(TemplateError::SameName)
    }
}

/// 1.0.1 までは、投稿の中の画像が同じ名前になる形式も保存できた。`{mediaId}` を足して使えるようにする
pub fn settle_template(template: String) -> String {
    match validate_template(&template) {
        Err(TemplateError::SameName) => template + "_{mediaId}",
        _ => template,
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_control() || FORBIDDEN.contains(&c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// 1 つの部分（フォルダ名か、拡張子の前のファイル名）を整える
fn finish_segment(raw: &str, err: TemplateError) -> Result<String, TemplateError> {
    let cut: String = raw.chars().take(MAX_STEM_CHARS).collect();
    // Windows は末尾の . と空白を落とす。`.` `..` はここで空になる
    let mut seg = cut.trim_end_matches(['.', ' ']).to_string();
    if seg.is_empty() {
        return Err(err);
    }
    let base = seg.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&base.as_str()) {
        seg.insert(0, '_');
    }
    Ok(seg)
}

/// 規則から `/` 区切りの相対パスを作る。各部分は `_` 置換・予約名・長さの決まりを通す
pub fn render_filename(template: &str, vars: &FilenameVars) -> Result<String, TemplateError> {
    // 規則の `/` だけが区切り。変数の値は区切りを含められない
    let mut segments = vec![String::new()];
    for part in parse(template)? {
        if let Part::Text(t) = part {
            for (i, piece) in t.split('/').enumerate() {
                if i > 0 {
                    segments.push(String::new());
                }
                segments
                    .last_mut()
                    .expect("never empty")
                    .push_str(&sanitize(piece));
            }
            continue;
        }
        let cur = segments.last_mut().expect("never empty");
        match part {
            Part::Text(_) => unreachable!(),
            Part::Var(Var::Site) => cur.push_str(vars.site.as_str()),
            Part::Var(Var::Account) => cur.push_str(&sanitize(&vars.account)),
            Part::Var(Var::PostId) => cur.push_str(&sanitize(&vars.post_id)),
            Part::Var(Var::MediaId) => match &vars.media_id {
                Some(id) => cur.push_str(&sanitize(id)),
                None => {
                    cur.push_str(&sanitize(&vars.post_id));
                    cur.push('_');
                    cur.push_str(&vars.n.to_string());
                }
            },
            Part::Var(Var::N) => cur.push_str(&vars.n.to_string()),
            Part::Var(Var::Date) => cur.push_str(&sanitize(&vars.date)),
        }
    }

    let last = segments.len() - 1;
    let mut out = Vec::with_capacity(segments.len());
    for (i, raw) in segments.iter().enumerate() {
        let err = if i == last {
            TemplateError::Empty
        } else {
            TemplateError::BadFolder
        };
        out.push(finish_segment(raw, err)?);
    }

    let ext: String = vars
        .ext
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    if !ext.is_empty() {
        let file = out.last_mut().expect("never empty");
        file.push('.');
        file.push_str(&ext);
    }
    Ok(out.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> FilenameVars {
        FilenameVars {
            site: SiteId::X,
            account: "alice".into(),
            post_id: "123".into(),
            media_id: Some("MID".into()),
            n: 2,
            date: "20261220".into(),
            ext: "jpg".into(),
        }
    }

    #[test]
    fn default_template() {
        assert_eq!(
            render_filename("{account}_{mediaId}", &vars()).unwrap(),
            "alice_MID.jpg"
        );
    }

    #[test]
    fn all_variables() {
        assert_eq!(
            render_filename("{site}-{account}-{postId}-{mediaId}-{n}-{date}", &vars()).unwrap(),
            "x-alice-123-MID-2-20261220.jpg"
        );
    }

    #[test]
    fn missing_media_id_falls_back_to_post_id_and_n() {
        let v = FilenameVars {
            media_id: None,
            ..vars()
        };
        assert_eq!(
            render_filename("{account}_{mediaId}", &v).unwrap(),
            "alice_123_2.jpg"
        );
    }

    #[test]
    fn forbidden_characters_become_underscores() {
        assert_eq!(
            render_filename("a:b?{account}", &vars()).unwrap(),
            "a_b_alice.jpg"
        );
        assert_eq!(render_filename("a\\b", &vars()).unwrap(), "a_b.jpg");
        let v = FilenameVars {
            account: "..\\evil".into(),
            ..vars()
        };
        assert_eq!(render_filename("{account}", &v).unwrap(), ".._evil.jpg");
    }

    #[test]
    fn slash_in_template_makes_folders() {
        assert_eq!(
            render_filename("{site}/{account}_{mediaId}", &vars()).unwrap(),
            "x/alice_MID.jpg"
        );
        assert_eq!(
            render_filename("{account}/{date}/{n}", &vars()).unwrap(),
            "alice/20261220/2.jpg"
        );
        // 予約名はフォルダにも効く。末尾のドットを落とした結果が空なら受け付けない
        assert_eq!(render_filename("aux/{n}", &vars()).unwrap(), "_aux/2.jpg");
        assert_eq!(
            render_filename("./{n}", &vars()),
            Err(TemplateError::BadFolder)
        );
    }

    #[test]
    fn slashes_in_values_never_separate() {
        let v = FilenameVars {
            account: "../../evil/x\\y".into(),
            post_id: "a/b".into(),
            media_id: Some("c/d".into()),
            date: "/".into(),
            ..vars()
        };
        assert_eq!(
            render_filename("{account}/{postId}_{mediaId}{date}", &v).unwrap(),
            ".._.._evil_x_y/a_b_c_d_.jpg"
        );
    }

    #[test]
    fn value_that_is_only_dots_is_rejected() {
        for bad in ["..", ".", " . "] {
            let v = FilenameVars {
                account: bad.into(),
                ..vars()
            };
            assert_eq!(
                render_filename("{account}/{n}", &v),
                Err(TemplateError::BadFolder),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn bad_folders_are_rejected() {
        for t in [
            "/{n}", "a//{n}", "./{n}", "../{n}", "a/../{n}", "a/ ./{n}", "{n}/..", "/",
        ] {
            let r = validate_template(t);
            assert!(
                matches!(r, Err(TemplateError::BadFolder | TemplateError::Empty)),
                "{t:?} -> {r:?}"
            );
        }
        // 末尾の / はファイル名が空
        assert_eq!(validate_template("a/"), Err(TemplateError::Empty));
        assert_eq!(validate_template("/a"), Err(TemplateError::BadFolder));
    }

    #[test]
    fn drive_names_cannot_make_absolute_paths() {
        assert_eq!(render_filename("C:/x/{n}", &vars()).unwrap(), "C_/x/2.jpg");
        let v = FilenameVars {
            account: "D:".into(),
            ..vars()
        };
        assert_eq!(render_filename("{account}/x", &v).unwrap(), "D_/x.jpg");
    }

    #[test]
    fn validate_accepts_folder_templates() {
        assert!(validate_template("{site}/{account}_{mediaId}").is_ok());
        assert!(validate_template("{account}_{mediaId}").is_ok());
        assert!(validate_template("{nope}/a").is_err());
    }

    #[test]
    fn reserved_names_and_trailing_dots() {
        let v = FilenameVars {
            account: "con".into(),
            ..vars()
        };
        assert_eq!(render_filename("{account}", &v).unwrap(), "_con.jpg");
        assert_eq!(render_filename("x. .", &vars()).unwrap(), "x.jpg");
    }

    #[test]
    fn errors() {
        assert_eq!(
            render_filename("{foo}", &vars()),
            Err(TemplateError::UnknownVariable("foo".into()))
        );
        assert_eq!(
            render_filename("{account", &vars()),
            Err(TemplateError::Unclosed)
        );
        assert_eq!(
            render_filename("a}", &vars()),
            Err(TemplateError::StrayBrace)
        );
        assert_eq!(render_filename("", &vars()), Err(TemplateError::Empty));
        assert_eq!(render_filename(" . ", &vars()), Err(TemplateError::Empty));
    }

    #[test]
    fn long_names_are_cut() {
        let v = FilenameVars {
            account: "あ".repeat(400),
            ..vars()
        };
        let name = render_filename("{account}", &v).unwrap();
        assert_eq!(name.chars().count(), MAX_STEM_CHARS + ".jpg".len());
    }

    #[test]
    fn extension_is_cleaned() {
        let v = FilenameVars {
            ext: "j/p.g".into(),
            ..vars()
        };
        assert_eq!(render_filename("a", &v).unwrap(), "a.jpg");
        let v = FilenameVars {
            ext: "".into(),
            ..vars()
        };
        assert_eq!(render_filename("a", &v).unwrap(), "a");
    }
}
