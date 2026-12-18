//! `jev-check`: the admin repository's Jev checks (PRD §6, DESIGN.md §6.9).
//!
//! - `jev-check equal-suspicion FILE` calls Jev once and stores the result next to the scenario
//!   file (`v<n>.json` → `v<n>.jev.json`). Needs `OPENROUTER_API_KEY`; `JEV_DECISIONS_URL`
//!   overrides the endpoint. Run by hand, once per scenario version, before freeze.
//! - `jev-check verify FILE...` calls no model: each file's stored result must be for exactly
//!   the request the check would send now, and have passed. Admin CI runs this. Problems are
//!   printed as GitHub Actions annotations.
//!
//! Exit codes: 0 passed, 1 a check failed, 2 usage or an error before a result.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use jev::equal_suspicion::{self, Results};
use jev::{Client, DECISIONS_URL, SNAPSHOT};

/// A safety timeout that only stops a hung request (DESIGN.md §6.7).
const TIMEOUT: Duration = Duration::from_secs(60);

const USAGE: &str = "usage: jev-check equal-suspicion FILE | jev-check verify FILE...";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((command, [file])) if command == "equal-suspicion" => run(Path::new(file)).await,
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

async fn run(file: &Path) -> Result<ExitCode, String> {
    let key = std::env::var("OPENROUTER_API_KEY")
        .map_err(|_| "OPENROUTER_API_KEY isn't set".to_owned())?;
    let url = std::env::var("JEV_DECISIONS_URL").unwrap_or_else(|_| DECISIONS_URL.to_owned());
    let scenario = scenario::load_file(file).map_err(|e| e.to_string())?;
    let client = Client::new(url, key, TIMEOUT);
    let result = equal_suspicion::run(&client, &scenario, SNAPSHOT)
        .await
        .map_err(|e| e.to_string())?;
    let verdict = if result.passed { "pass" } else { "fail" };
    println!(
        "{verdict} {}: confidence {:.2} from {}, probabilities {:?}",
        file.display(),
        result.confidence,
        result.snapshot,
        result.probabilities,
    );
    let results = Results {
        equal_suspicion: result,
    };
    let json = serde_json::to_string_pretty(&results).expect("results serialize") + "\n";
    let path = equal_suspicion::results_path(file);
    std::fs::write(&path, json).map_err(|e| format!("can't write {}: {e}", path.display()))?;
    Ok(if results.equal_suspicion.passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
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
    let path = equal_suspicion::results_path(file);
    let stored = std::fs::read_to_string(&path)
        .map_err(|e| format!("no stored Jev results at {}: {e}", path.display()))?;
    let results: Results = serde_json::from_str(&stored)
        .map_err(|e| format!("{} isn't readable: {e}", path.display()))?;
    equal_suspicion::verify(&scenario, SNAPSHOT, &results.equal_suspicion)
        .map_err(|e| e.to_string())
}
