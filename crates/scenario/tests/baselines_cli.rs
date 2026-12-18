//! The `scenario-baselines` command the admin repository's CI runs on every scenario file.
//! Expected picks are in `fixtures/scenarios/fixture/EXPECTED.md`, "Heuristic baselines".

mod common;

use std::path::Path;
use std::process::{Command, Output};

use common::{TempScenario, fixture_path, fixture_text, temp_scenario};

fn run(args: &[&Path]) -> (Option<i32>, String) {
    let o: Output = Command::new(env!("CARGO_BIN_EXE_scenario-baselines"))
        .args(args)
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

/// The fixture with `launderer` as its launderer, in a fresh temp directory.
fn with_launderer(launderer: &str) -> TempScenario {
    let text = fixture_text().replace(
        r#""launderer": "E""#,
        &format!(r#""launderer": "{launderer}""#),
    );
    temp_scenario(&text)
}

fn errors(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with("::error")).collect()
}

fn warnings(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.starts_with("::warning"))
        .collect()
}

#[test]
fn a_file_no_baseline_solves_passes() {
    let file = with_launderer("B");
    let (code, text) = run(&[&file.path]);
    assert_eq!(code, Some(0), "{text}");
    assert!(errors(&text).is_empty(), "{text}");
    assert!(
        text.contains(&format!("ok   {}", file.path.display())),
        "{text}"
    );
}

#[test]
fn every_ranking_is_printed_with_its_top() {
    let file = with_launderer("B");
    let (_, text) = run(&[&file.path]);
    let f = file.path.display();
    for line in [
        format!("{f} day 2: highest volume: E"),
        format!("{f} day 2: most unique counterparties: C, E"),
        format!("{f} day 3: most foreign currency: D"),
        format!("{f} day 4: most one-off counterparties: E"),
        format!("{f} day 2: most alerts: A, B, C, D, E"),
        format!("{f} day 3: most alerts: D"),
    ] {
        assert!(
            text.lines().any(|l| l == line),
            "missing {line:?} in\n{text}"
        );
    }
    assert_eq!(
        text.lines().filter(|l| l.contains(" day ")).count(),
        18,
        "{text}"
    );
}

#[test]
fn a_launderer_at_the_top_fails_alone_or_tied() {
    let (code, text) = run(&[&fixture_path()]);
    assert_eq!(code, Some(1), "{text}");
    let f = fixture_path().display().to_string();
    let error = |line: &str| format!("::error file={f}::{line}");
    assert_eq!(
        errors(&text),
        [
            error("day 2: highest volume picks the launderer (E)"),
            error("day 2: most unique counterparties picks the launderer (E), tied with C"),
            error("day 3: most unique counterparties picks the launderer (E)"),
            error("day 3: most one-off counterparties picks the launderer (E), tied with C"),
            error("day 4: most unique counterparties picks the launderer (E)"),
            error("day 4: most one-off counterparties picks the launderer (E)"),
        ]
    );
    assert!(!text.contains("ok "), "{text}");
}

#[test]
fn cash_fails_on_every_day_it_picks_the_launderer() {
    // A pays the only cash, on every day, and tops no other baseline.
    let file = with_launderer("A");
    let (code, text) = run(&[&file.path]);
    assert_eq!(code, Some(1), "{text}");
    let hits: Vec<&str> = errors(&text)
        .iter()
        .map(|l| l.split("::").nth(2).unwrap())
        .collect();
    assert_eq!(
        hits,
        [
            "day 2: most cash picks the launderer (A)",
            "day 3: most cash picks the launderer (A)",
            "day 4: most cash picks the launderer (A)",
        ]
    );
}

#[test]
fn a_ranking_with_no_pick_says_so() {
    let text = fixture_text().replace(r#""format": "cash""#, r#""format": "ach""#);
    let file = temp_scenario(&text);
    let (_, out) = run(&[&file.path]);
    let line = format!("{} day 2: most cash: no pick", file.path.display());
    assert!(out.lines().any(|l| l == line), "{out}");
}

#[test]
fn a_file_that_does_not_load_fails_and_the_rest_are_still_checked() {
    let bad = temp_scenario("{}");
    let good = with_launderer("B");
    let (code, text) = run(&[&bad.path, &good.path]);
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains(&format!("::error file={}::", bad.path.display())),
        "{text}"
    );
    assert!(
        text.contains(&format!("ok   {}", good.path.display())),
        "{text}"
    );
}

#[test]
fn most_alerts_on_the_launderer_is_reported_and_does_not_fail() {
    // Every client has one alert on day 2, so most alerts picks all five; on days 3 and 4 D's
    // four alerts lead (EXPECTED.md, "Heuristic baselines").
    let file = with_launderer("D");
    let (code, text) = run(&[&file.path]);
    let f = file.path.display().to_string();
    let warning = |line: &str| format!("::warning file={f}::{line} (reported, not a failure)");
    assert_eq!(
        warnings(&text),
        [
            warning("day 2: most alerts picks the launderer (D), tied with A, B, C, E"),
            warning("day 3: most alerts picks the launderer (D)"),
            warning("day 4: most alerts picks the launderer (D)"),
        ]
    );
    // D still fails on its volume and foreign currency, which do block.
    assert!(
        errors(&text).iter().all(|l| !l.contains("most alerts")),
        "{text}"
    );
    assert_eq!(code, Some(1), "{text}");
}

#[test]
fn no_files_is_a_usage_error() {
    assert_eq!(run(&[]).0, Some(2));
}
