//! `adapters/fixtures/` の `resolve/*.json` と `filename-cases.json` を Rust の処理に通す。
//! 見本は Kotlin（Android）のテストでも読む。

use std::fs;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::Value;
use snacchi_lib::adapter_bridge::{parse_resolve, Resolved};
use snacchi_lib::media::filename::{render_filename, FilenameVars};
use snacchi_lib::workspace::SiteId;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../adapters/fixtures")
}

fn site_from_name(name: &str) -> SiteId {
    match name.split('-').next().unwrap() {
        "bluesky" => SiteId::Bluesky,
        "pommu" => SiteId::Pommu,
        "chiact" => SiteId::Chiact,
        "mixi2" => SiteId::Mixi2,
        "crepu" => SiteId::Crepu,
        _ => SiteId::X,
    }
}

#[test]
fn every_resolve_sample_passes_the_check() {
    let mut seen = 0;
    for entry in fs::read_dir(fixtures().join("resolve")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        if name == "reject-cases.json" {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let ok = serde_json::from_str::<Value>(&text).unwrap()["ok"]
            .as_bool()
            .unwrap();
        let got =
            parse_resolve(site_from_name(&name), &text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(matches!(got, Resolved::Found { .. }), ok, "{name}");
        seen += 1;
    }
    assert!(seen >= 8, "見本が足りない: {seen}");
}

#[derive(Deserialize)]
struct RejectCase {
    name: String,
    site: SiteId,
    error: String,
    input: Value,
}

#[test]
fn every_reject_case_is_rejected_with_the_expected_error() {
    let text = fs::read_to_string(fixtures().join("resolve/reject-cases.json")).unwrap();
    let cases: Vec<RejectCase> = serde_json::from_str(&text).unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        let err = parse_resolve(c.site, &c.input.to_string())
            .expect_err(&format!("{} が通ってしまった", c.name));
        assert_eq!(err.code(), c.error, "{}", c.name);
    }
}

#[derive(Deserialize)]
struct FilenameCase {
    name: String,
    template: String,
    vars: FilenameVars,
    expected: Option<String>,
    error: Option<String>,
}

#[test]
fn filename_cases() {
    let text = fs::read_to_string(fixtures().join("filename-cases.json")).unwrap();
    let cases: Vec<FilenameCase> = serde_json::from_str(&text).unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        match (render_filename(&c.template, &c.vars), c.expected, c.error) {
            (Ok(got), Some(want), None) => assert_eq!(got, want, "{}", c.name),
            (Err(e), None, Some(code)) => assert_eq!(e.code(), code, "{}", c.name),
            (got, want, code) => panic!("{}: {got:?} / {want:?} / {code:?}", c.name),
        }
    }
}
