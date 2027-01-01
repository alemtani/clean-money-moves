//! `jev-check` as admin CI runs it, against a stub Decisions API.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use common::{FIXTURE, choice_reply, stub};
use tempfile::TempDir;

const EVEN: [f64; 5] = [0.2, 0.2, 0.2, 0.2, 0.2];
const GIVEAWAY: [f64; 5] = [0.025, 0.025, 0.025, 0.025, 0.9];

fn snapshot() -> String {
    format!("{}-20261001", jev::SNAPSHOT)
}

/// A scenarios folder holding the fixture at `fixture/v1.json`.
fn scenarios() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join("fixture")).unwrap();
    let file = dir.path().join("fixture/v1.json");
    std::fs::write(&file, FIXTURE).unwrap();
    (dir, file)
}

async fn jev_check(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_jev-check"));
    command
        .args(args)
        .env_remove("OPENROUTER_API_KEY")
        .env_remove("JEV_DECISIONS_URL");
    for (k, v) in env {
        command.env(k, v);
    }
    tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap()
}

/// `jev-check equal-suspicion FILE` against a stub answering with these probabilities.
async fn run_check(file: &Path, probabilities: [f64; 5]) -> Output {
    let s = stub(
        200,
        choice_reply(&snapshot(), probabilities),
        Duration::ZERO,
    )
    .await;
    let file = file.to_str().unwrap();
    jev_check(
        &["equal-suspicion", file],
        &[
            ("OPENROUTER_API_KEY", "test-key"),
            ("JEV_DECISIONS_URL", &s.url),
        ],
    )
    .await
}

fn stored(dir: &TempDir) -> serde_json::Value {
    let text = std::fs::read_to_string(dir.path().join("fixture/v1.jev.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pass_is_stored_next_to_the_scenario_and_then_verifies_without_a_model() {
    let (dir, file) = scenarios();

    let ran = run_check(&file, EVEN).await;
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    assert!(stdout(&ran).contains("pass"), "{}", stdout(&ran));
    assert_eq!(stored(&dir)["equal_suspicion"]["snapshot"], snapshot());
    assert_eq!(stored(&dir)["equal_suspicion"]["passed"], true);

    // No stub, no key: verify never calls a model.
    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(0), "{}", stdout(&verified));
    assert!(stdout(&verified).starts_with("ok"), "{}", stdout(&verified));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_giveaway_is_stored_as_a_failure_and_verify_fails_on_it() {
    let (_dir, file) = scenarios();

    let ran = run_check(&file, GIVEAWAY).await;
    assert_eq!(ran.status.code(), Some(1));
    assert!(stdout(&ran).contains("fail"), "{}", stdout(&ran));

    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("::error file="),
        "{}",
        stdout(&verified)
    );
    assert!(
        stdout(&verified).contains("confidence 0.88"),
        "{}",
        stdout(&verified)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn verify_fails_once_sent_content_changes_after_the_run() {
    let (_dir, file) = scenarios();
    assert_eq!(run_check(&file, EVEN).await.status.code(), Some(0));
    std::fs::write(&file, FIXTURE.replace("BREAD ORDER", "BREAD ORDERS")).unwrap();

    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("run the equal-suspicion check again"),
        "{}",
        stdout(&verified)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn verify_fails_without_stored_results_or_on_an_unreadable_scenario() {
    let (dir, file) = scenarios();
    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("v1.jev.json"),
        "{}",
        stdout(&verified)
    );

    let broken = dir.path().join("broken.json");
    std::fs::write(&broken, "{").unwrap();
    let verified = jev_check(&["verify", broken.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_http_error_stores_nothing() {
    let (dir, file) = scenarios();
    let s = stub(
        401,
        serde_json::json!({ "error": { "code": 401 } }),
        Duration::ZERO,
    )
    .await;
    let ran = jev_check(
        &["equal-suspicion", file.to_str().unwrap()],
        &[("OPENROUTER_API_KEY", "bad"), ("JEV_DECISIONS_URL", &s.url)],
    )
    .await;
    assert_eq!(ran.status.code(), Some(2));
    assert!(stderr(&ran).contains("HTTP 401"), "{}", stderr(&ran));
    assert!(!dir.path().join("fixture/v1.jev.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_needs_the_key_and_a_readable_scenario() {
    let (_dir, file) = scenarios();
    let ran = jev_check(&["equal-suspicion", file.to_str().unwrap()], &[]).await;
    assert_eq!(ran.status.code(), Some(2));
    assert!(
        stderr(&ran).contains("OPENROUTER_API_KEY"),
        "{}",
        stderr(&ran)
    );

    let ran = jev_check(
        &["equal-suspicion", "/nonexistent/v1.json"],
        &[("OPENROUTER_API_KEY", "k")],
    )
    .await;
    assert_eq!(ran.status.code(), Some(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn anything_else_prints_the_usage() {
    for args in [
        &[][..],
        &["verify"][..],
        &["equal-suspicion"][..],
        &["grade", "x"][..],
        &["equal-suspicion", "a", "b"][..],
    ] {
        let o = jev_check(args, &[]).await;
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(stderr(&o).contains("usage"), "{args:?}: {}", stderr(&o));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_cant_be_stored_or_read_back_is_an_error() {
    let (dir, file) = scenarios();
    let results = dir.path().join("fixture/v1.jev.json");
    std::fs::write(&results, "{").unwrap();
    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("isn't readable"),
        "{}",
        stdout(&verified)
    );

    std::fs::remove_file(&results).unwrap();
    std::fs::create_dir(&results).unwrap();
    let ran = run_check(&file, EVEN).await;
    assert_eq!(ran.status.code(), Some(2));
    assert!(stderr(&ran).contains("can't write"), "{}", stderr(&ran));
}

#[tokio::test(flavor = "multi_thread")]
async fn verify_asks_nothing_of_guided_practice() {
    let (_dir, file) = scenarios();
    let mut practice: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    practice["answer"]["guide"] = serde_json::from_str(include_str!(
        "../../../fixtures/scenarios/fixture/guide.json"
    ))
    .unwrap();
    std::fs::write(&file, practice.to_string()).unwrap();
    let o = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
}
