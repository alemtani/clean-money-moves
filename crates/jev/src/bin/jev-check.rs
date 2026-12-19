//! `jev-check`: the admin repository's Jev checks (PRD §6, DESIGN.md §6.9).
//!
//! - `jev-check equal-suspicion FILE` calls Jev once and stores the result next to the scenario
//!   file (`v<n>.json` → `v<n>.jev.json`).
//! - `jev-check reason-grading FILE` grades each client's sample reasons, one call each, and
//!   stores the result in the same file, keeping the other check's.
//! - Both need `OPENROUTER_API_KEY`; `JEV_DECISIONS_URL` overrides the endpoint. They're run by
//!   hand, once per scenario version, before freeze.
//! - `jev-check verify FILE...` calls no model: each file's stored results must be for exactly
//!   the requests the checks would send now, and have passed. The reason-grading result is
//!   needed from format 5, which has reason criteria. Admin CI runs this. Problems are printed
//!   as GitHub Actions annotations.
//!
//! Exit codes: 0 passed, 1 a check failed, 2 usage or an error before a result.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use jev::results::{Results, results_path};
use jev::{Client, DECISIONS_URL, SNAPSHOT, equal_suspicion, reason_grading};
use scenario::Scenario;

/// A safety timeout that only stops a hung request (DESIGN.md §6.7).
const TIMEOUT: Duration = Duration::from_secs(60);

const USAGE: &str = "usage: jev-check equal-suspicion FILE | jev-check reason-grading FILE | jev-check verify FILE...";

/// The first format whose files carry reason criteria.
const REASONS_FORMAT: u32 = 5;

#[derive(Clone, Copy)]
enum Check {
    EqualSuspicion,
    ReasonGrading,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((command, [file])) if command == "equal-suspicion" => {
            run(Check::EqualSuspicion, Path::new(file)).await
        }
        Some((command, [file])) if command == "reason-grading" => {
            run(Check::ReasonGrading, Path::new(file)).await
        }
        Some((command, files)) if command == "verify" && !files.is_empty() => {
            Ok(verify(files.iter().map(PathBuf::from)))
        }
        _ => Err(USAGE.to_owned()),
    };
    result.unwrap_or_else(|message| {
        eprintln!("{message}");
        ExitCode::from(2)
    })
}

async fn run(check: Check, file: &Path) -> Result<ExitCode, String> {
    let key = std::env::var("OPENROUTER_API_KEY")
        .map_err(|_| "OPENROUTER_API_KEY isn't set".to_owned())?;
    let url = std::env::var("JEV_DECISIONS_URL").unwrap_or_else(|_| DECISIONS_URL.to_owned());
    let scenario = scenario::load_file(file).map_err(|e| e.to_string())?;
    let client = Client::new(url, key, TIMEOUT);
    let path = results_path(file);
    let mut results = read_results(&path)?.unwrap_or_default();
    let passed = match check {
        Check::EqualSuspicion => {
            let result = equal_suspicion::run(&client, &scenario, SNAPSHOT)
                .await
                .map_err(|e| e.to_string())?;
            print_equal_suspicion(file, &result);
            let passed = result.passed;
            results.equal_suspicion = Some(result);
            passed
        }
        Check::ReasonGrading => {
            let result = reason_grading::run(&client, &scenario, SNAPSHOT)
                .await
                .map_err(|e| e.to_string())?;
            print_reason_grading(file, &result);
            let passed = result.passed;
            results.reason_grading = Some(result);
            passed
        }
    };
    let json = serde_json::to_string_pretty(&results).expect("results serialize") + "\n";
    std::fs::write(&path, json).map_err(|e| format!("can't write {}: {e}", path.display()))?;
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn verdict(passed: bool) -> &'static str {
    if passed { "pass" } else { "fail" }
}

fn print_equal_suspicion(file: &Path, result: &equal_suspicion::CheckResult) {
    println!(
        "{} {}: confidence {:.2} from {}, probabilities {:?}",
        verdict(result.passed),
        file.display(),
        result.confidence,
        result.snapshot,
        result.probabilities,
    );
}

/// One line a sample, then the verdict.
fn print_reason_grading(file: &Path, result: &reason_grading::CheckResult) {
    for g in &result.graded {
        let mark = if g.in_band() { "ok  " } else { "OUT " };
        println!(
            "{mark}{:.2}  {} {:?}: {}",
            g.credit, g.sample.client, g.sample.kind, g.sample.reason
        );
    }
    let out = result.graded.iter().filter(|g| !g.in_band()).count();
    println!(
        "{} {}: {} of {} samples out of their band, from {}",
        verdict(result.passed),
        file.display(),
        out,
        result.graded.len(),
        result.snapshot,
    );
}

/// The stored results at `path`, or none if there's no file yet.
fn read_results(path: &Path) -> Result<Option<Results>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| format!("{} isn't readable: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("can't read {}: {e}", path.display())),
    }
}

fn verify(files: impl Iterator<Item = PathBuf>) -> ExitCode {
    let mut failed = false;
    for file in files {
        match verify_one(&file) {
            Ok(()) => println!("ok   {}", file.display()),
            Err(problem) => {
                failed = true;
                println!("::error file={}::{problem}", file.display());
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn verify_one(file: &Path) -> Result<(), String> {
    let scenario = scenario::load_file(file).map_err(|e| e.to_string())?;
    let path = results_path(file);
    let results = read_results(&path)?
        .ok_or_else(|| format!("no stored Jev results at {}", path.display()))?;
    let equal = results
        .equal_suspicion
        .as_ref()
        .ok_or_else(|| missing("equal-suspicion", &path))?;
    equal_suspicion::verify(&scenario, SNAPSHOT, equal).map_err(|e| e.to_string())?;
    verify_reason_grading(&scenario, &results, &path)
}

fn verify_reason_grading(
    scenario: &Scenario,
    results: &Results,
    path: &Path,
) -> Result<(), String> {
    if scenario.format_version < REASONS_FORMAT {
        return Ok(());
    }
    let graded = results
        .reason_grading
        .as_ref()
        .ok_or_else(|| missing("reason-grading", path))?;
    reason_grading::verify(scenario, SNAPSHOT, graded).map_err(|e| e.to_string())
}

fn missing(check: &str, path: &Path) -> String {
    format!(
        "{} has no {check} result: run the {check} check",
        path.display()
    )
}
