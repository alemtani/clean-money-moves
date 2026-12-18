//! `jev-check` as admin CI runs it, against a stub Decisions API.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use common::{FIXTURE, choice_reply, is_right_sample, noul_reply, stub, stub_with};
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

/// `jev-check reason-grading FILE` against a stub grading the fixture's right samples `right`
/// and the others `other`.
async fn run_grading(file: &Path, right: f64, other: f64) -> Output {
    let model = snapshot();
    let s = stub_with(
        move |body| {
            let p = if is_right_sample(body) { right } else { other };
            (200, noul_reply(&model, p))
        },
        Duration::ZERO,
    )
    .await;
    let file = file.to_str().unwrap();
    jev_check(
        &["reason-grading", file],
        &[
            ("OPENROUTER_API_KEY", "test-key"),
            ("JEV_DECISIONS_URL", &s.url),
        ],
    )
    .await
}

/// Both checks pass on `file`.
async fn pass_both(file: &Path) {
    let ran = run_check(file, EVEN).await;
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    let ran = run_grading(file, 0.9, 0.1).await;
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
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

    // The fixture is format 5, so it needs the reason grading too, stored beside the other.
    let ran = run_grading(&file, 0.9, 0.1).await;
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    assert!(stdout(&ran).contains("pass"), "{}", stdout(&ran));
    let both = stored(&dir);
    assert_eq!(both["equal_suspicion"]["passed"], true);
    assert_eq!(both["reason_grading"]["passed"], true);
    assert_eq!(
        both["reason_grading"]["graded"].as_array().unwrap().len(),
        25
    );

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
    assert_eq!(run_grading(&file, 0.9, 0.1).await.status.code(), Some(0));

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
    pass_both(&file).await;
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
        &["reason-grading"][..],
        &["reason-grading", "a", "b"][..],
    ] {
        let o = jev_check(args, &[]).await;
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(stderr(&o).contains("usage"), "{args:?}: {}", stderr(&o));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_cant_be_written_is_an_error() {
    let (dir, file) = scenarios();
    std::fs::create_dir(dir.path().join("fixture/v1.jev.json")).unwrap();
    let ran = run_check(&file, EVEN).await;
    assert_eq!(ran.status.code(), Some(2));
    // The stored results are read first, to keep the other check's, so this shows before the call.
    assert!(stderr(&ran).contains("v1.jev.json"), "{}", stderr(&ran));
}

// ── Reason grading ──────────────────────────────────────────────────────────────────────────

#[tokio::test(flavor = "multi_thread")]
async fn a_sample_out_of_its_band_is_stored_as_a_failure_and_verify_names_it() {
    let (_dir, file) = scenarios();
    assert_eq!(run_check(&file, EVEN).await.status.code(), Some(0));

    let ran = run_grading(&file, 0.9, 0.5).await;
    assert_eq!(ran.status.code(), Some(1));
    let out = stdout(&ran);
    assert!(out.contains("OUT 0.50  A Vague: looks fine"), "{out}");
    assert!(out.contains("fail") && out.contains("15 of 25"), "{out}");

    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("client A's Vague sample \"looks fine\" got 0.50"),
        "{}",
        stdout(&verified)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn verify_needs_the_reason_grading_on_format_5() {
    let (_dir, file) = scenarios();
    assert_eq!(run_check(&file, EVEN).await.status.code(), Some(0));
    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("no reason-grading result: run the reason-grading check"),
        "{}",
        stdout(&verified)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn verify_needs_the_equal_suspicion_too() {
    let (_dir, file) = scenarios();
    assert_eq!(run_grading(&file, 0.9, 0.1).await.status.code(), Some(0));
    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("no equal-suspicion result"),
        "{}",
        stdout(&verified)
    );
}

// While both formats are deployed, a format 4 file has no reason criteria and needs only the
// equal suspicion (DECISIONS.md, "Contract (M0)").
#[tokio::test(flavor = "multi_thread")]
async fn a_format_4_file_verifies_on_the_equal_suspicion_alone() {
    let (_dir, file) = scenarios();
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    v["format_version"] = serde_json::json!(4);
    v["answer"].as_object_mut().unwrap().remove("reasons");
    std::fs::write(&file, v.to_string()).unwrap();
    assert_eq!(run_check(&file, EVEN).await.status.code(), Some(0));

    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(0), "{}", stdout(&verified));
}

#[tokio::test(flavor = "multi_thread")]
async fn verify_fails_once_a_sample_changes_after_the_run() {
    let (_dir, file) = scenarios();
    pass_both(&file).await;
    std::fs::write(
        &file,
        FIXTURE.replace("\"looks fine\"", "\"looks fine to me\""),
    )
    .unwrap();

    let verified = jev_check(&["verify", file.to_str().unwrap()], &[]).await;
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stdout(&verified).contains("run the reason-grading check again"),
        "{}",
        stdout(&verified)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn unreadable_stored_results_are_an_error_before_any_call() {
    let (dir, file) = scenarios();
    std::fs::write(dir.path().join("fixture/v1.jev.json"), "{").unwrap();
    let ran = run_grading(&file, 0.9, 0.1).await;
    assert_eq!(ran.status.code(), Some(2));
    assert!(stderr(&ran).contains("isn't readable"), "{}", stderr(&ran));
}
