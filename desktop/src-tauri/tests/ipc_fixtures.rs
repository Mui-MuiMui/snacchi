//! `adapters/fixtures/ipc/` の見本 JSON を Rust の型で読めること、書き戻して同じになることを確かめる。
//! 見本は Kotlin（Android）のテストでも読む。

use serde_json::Value;
use snacchi_lib::workspace::{Workspace, WorkspaceCommand};

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/../../adapters/fixtures/ipc/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("見本が JSON として読めない")
}

#[test]
fn workspace_sample_round_trips() {
    let value = fixture("workspace.json");
    let ws: Workspace = serde_json::from_value(value.clone()).expect("Workspace に変換できない");
    assert_eq!(ws.columns.len(), 3);
    assert_eq!(serde_json::to_value(&ws).unwrap(), value);
}

#[test]
fn workspace_command_samples_round_trip() {
    let value = fixture("workspace-commands.json");
    let cmds: Vec<WorkspaceCommand> =
        serde_json::from_value(value.clone()).expect("WorkspaceCommand に変換できない");
    assert_eq!(cmds.len(), 21);
    assert_eq!(serde_json::to_value(&cmds).unwrap(), value);
}

#[test]
fn unknown_fields_round_trip() {
    let mut value = fixture("workspace.json");
    value["extra"] = Value::Bool(true);
    value["settings"]["extra"] = Value::Bool(true);
    let ws: Workspace = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&ws).unwrap(), value);
}

#[test]
fn new_workspace_has_no_columns() {
    assert!(Workspace::default().columns.is_empty());
}
