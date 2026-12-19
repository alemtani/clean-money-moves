//! The `scenario-lint` command the admin repository's CI runs on every scenario file before it
//! can be merged or deployed (DESIGN.md §6.9).

mod common;

use std::path::Path;
use std::process::{Command, Output};

use common::{TempScenario, fixture_path, fixture_text, temp_scenario};

fn run(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scenario-lint"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// A copy of the fixture with `edit` applied to its JSON text, in a fresh temp directory.
fn broken_copy(edit: impl FnOnce(String) -> String) -> TempScenario {
    temp_scenario(&edit(fixture_text()))
}

#[test]
fn a_clean_file_passes() {
    let out = run(&[&fixture_path()]);
    assert!(out.status.success(), "{}", stdout(&out));
    assert!(stdout(&out).contains("ok"), "{}", stdout(&out));
}

#[test]
fn a_file_with_a_lint_problem_fails_and_names_it() {
    let bad = broken_copy(|t| t.replace(r#""cash_out_txn": "t36""#, r#""cash_out_txn": "t99""#));
    let out = run(&[&bad.path]);
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    // A GitHub Actions annotation on the file, naming the problem.
    assert!(
        text.contains(&format!("::error file={}::", bad.path.display())),
        "{text}"
    );
    assert!(text.contains("t99"), "{text}");
}

#[test]
fn a_file_that_does_not_parse_fails() {
    let bad = broken_copy(|t| t.replace(r#""format_version": 6"#, r#""format_version": 7"#));
    let out = run(&[&bad.path]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout(&out).contains("format version 7"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn a_missing_file_fails() {
    let out = run(&[Path::new("/no/such/v1.json")]);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn every_file_is_checked_even_after_a_failure() {
    let bad = broken_copy(|t| t.replace(r#""max_sars": 2"#, r#""max_sars": 0"#));
    let out = run(&[&bad.path, &fixture_path()]);
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    assert!(text.contains("::error"), "{text}");
    assert!(
        text.contains(&format!("ok   {}", fixture_path().display())),
        "{text}"
    );
}

#[test]
fn no_files_is_a_usage_error() {
    let out = run(&[]);
    assert_eq!(out.status.code(), Some(2));
}
