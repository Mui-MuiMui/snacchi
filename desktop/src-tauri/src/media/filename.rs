//! 保存するファイル名の組み立て（architecture.md §4.6、requirements.md F5-5）。
//!
//! 変数：`{site}` `{account}` `{postId}` `{mediaId}` `{n}` `{date}`。
//! - 画像 ID がない（`media_id` が `None`）ときは `{mediaId}` を `{postId}_{n}` に置き換える。
//!   既定の `{account}_{mediaId}` が `{account}_{postId}_{n}` になる
//! - ファイル名に使えない文字は `_` にする。`/` や `\` が入っても、フォルダを作れる名前にはならない
//! - 戻り値は拡張子つきのファイル名。拡張子は `vars.ext`（英数字以外は落とす）

use serde::Deserialize;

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
    #[error("知らない変数 {{{0}}} です")]
    UnknownVariable(String),
    #[error("{{ が閉じられていません")]
    Unclosed,
    #[error("対応する {{ のない }} があります")]
    StrayBrace,
    #[error("ファイル名が空になります")]
    Empty,
}

impl TemplateError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownVariable(_) => "unknown_variable",
            Self::Unclosed => "unclosed",
            Self::StrayBrace => "stray_brace",
            Self::Empty => "empty",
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

/// 設定を保存する前の検査用。変数の綴りと括弧だけを見る
pub fn validate_template(template: &str) -> Result<(), TemplateError> {
    parse(template).map(|_| ())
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

pub fn render_filename(template: &str, vars: &FilenameVars) -> Result<String, TemplateError> {
    let mut stem = String::new();
    for part in parse(template)? {
        match part {
            Part::Text(t) => stem.push_str(&sanitize(t)),
            Part::Var(Var::Site) => stem.push_str(vars.site.as_str()),
            Part::Var(Var::Account) => stem.push_str(&sanitize(&vars.account)),
            Part::Var(Var::PostId) => stem.push_str(&sanitize(&vars.post_id)),
            Part::Var(Var::MediaId) => match &vars.media_id {
                Some(id) => stem.push_str(&sanitize(id)),
                None => {
                    stem.push_str(&sanitize(&vars.post_id));
                    stem.push('_');
                    stem.push_str(&vars.n.to_string());
                }
            },
            Part::Var(Var::N) => stem.push_str(&vars.n.to_string()),
            Part::Var(Var::Date) => stem.push_str(&sanitize(&vars.date)),
        }
    }

    let stem: String = stem.chars().take(MAX_STEM_CHARS).collect();
    // Windows は末尾の . と空白を落とす
    let mut stem = stem.trim_end_matches(['.', ' ']).to_string();
    if stem.is_empty() {
        return Err(TemplateError::Empty);
    }
    let base = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&base.as_str()) {
        stem.insert(0, '_');
    }

    let ext: String = vars
        .ext
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    Ok(if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    })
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
            render_filename("a/b:c?{account}", &vars()).unwrap(),
            "a_b_c_alice.jpg"
        );
        let v = FilenameVars {
            account: "..\\evil".into(),
            ..vars()
        };
        assert_eq!(render_filename("{account}", &v).unwrap(), ".._evil.jpg");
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
