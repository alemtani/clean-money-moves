//! Helpers shared by the scenario crate's integration tests.

#![allow(dead_code)] // Each test binary uses its own subset.

use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;

/// The hand-written fixture, `fixtures/scenarios/fixture/v1.json`.
pub fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios/fixture/v1.json")
}

pub fn fixture_text() -> String {
    std::fs::read_to_string(fixture_path()).expect("fixture is readable")
}

pub fn fixture() -> scenario::Scenario {
    scenario::from_json(&fixture_text()).expect("fixture loads")
}

pub fn fixture_value() -> Value {
    serde_json::from_str(&fixture_text()).expect("fixture is JSON")
}

/// The fixture as guided practice: with `guide.json`, next to it, as its guide.
pub fn practice_value() -> Value {
    let guide = std::fs::read_to_string(fixture_path().with_file_name("guide.json"))
        .expect("the guide is readable");
    let mut v = fixture_value();
    v["answer"]["guide"] = serde_json::from_str(&guide).expect("the guide is JSON");
    v
}

/// The transaction with `id` in a scenario's JSON.
pub fn txn<'a>(v: &'a mut Value, id: &str) -> &'a mut Value {
    let i = v["transactions"]
        .as_array()
        .unwrap()
        .iter()
        .position(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no transaction {id}"));
    &mut v["transactions"][i]
}

/// A scenario file `v1.json` holding `text`, in a directory of its own that is removed on drop.
/// Each call gets a fresh directory, so tests running in parallel never share a file.
pub struct TempScenario {
    pub path: PathBuf,
    _dir: TempDir,
}

pub fn temp_scenario(text: &str) -> TempScenario {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("v1.json");
    std::fs::write(&path, text).expect("temp scenario is writable");
    TempScenario { path, _dir: dir }
}
