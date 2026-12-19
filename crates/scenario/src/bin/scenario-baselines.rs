//! `scenario-baselines FILE...`: run the heuristic baselines on scenario files.
//!
//! The admin repository's CI runs this beside `scenario-lint` on every scenario file
//! (DECISIONS.md, A5). Each ranking is printed with the clients at its top; a baseline that
//! picks the launderer on a SAR day, ties included, is a GitHub Actions annotation: an error
//! when the baseline gates, a warning when it's only reported. Exit codes: 0 no gating baseline
//! picked a launderer, 1 one did or a file didn't load, 2 no files given.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use scenario::ClientId;
use scenario::baselines::rankings;

fn main() -> ExitCode {
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if files.is_empty() {
        eprintln!("usage: scenario-baselines FILE...");
        return ExitCode::from(2);
    }
    let mut failed = false;
    for file in &files {
        if !check(file) {
            failed = true;
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Print one file's rankings and annotations; whether it passed.
fn check(file: &Path) -> bool {
    let f = file.display();
    let s = match scenario::load_file(file) {
        Ok(s) => s,
        Err(e) => {
            println!("::error file={f}::{e}");
            return false;
        }
    };
    let launderer = &s.answer.launderer;
    let mut passed = true;
    for r in rankings(&s) {
        let top = r.top();
        let (day, name) = (r.day, r.baseline.name());
        let picks = if top.is_empty() {
            "no pick".to_string()
        } else {
            join(top.iter().copied())
        };
        println!("{f} day {day}: {name}: {picks}");
        if top.contains(&launderer) {
            let hit = describe_hit(&top, launderer);
            let line = format!("day {day}: {name} picks the launderer {hit}");
            if r.baseline.gates() {
                passed = false;
                println!("::error file={f}::{line}");
            } else {
                println!("::warning file={f}::{line} (reported, not a failure)");
            }
        }
    }
    if passed {
        println!("ok   {f}");
    }
    passed
}

/// "(C)", or "(C), tied with D" when others share the top.
fn describe_hit(top: &[&ClientId], launderer: &ClientId) -> String {
    let others: Vec<&ClientId> = top.iter().copied().filter(|c| *c != launderer).collect();
    if others.is_empty() {
        format!("({launderer})")
    } else {
        format!("({launderer}), tied with {}", join(others.into_iter()))
    }
}

fn join<'a>(clients: impl Iterator<Item = &'a ClientId>) -> String {
    clients.map(|c| c.as_str()).collect::<Vec<_>>().join(", ")
}
