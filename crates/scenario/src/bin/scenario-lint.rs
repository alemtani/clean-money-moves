//! `scenario-lint [--load-only] FILE...`: parse and lint scenario files.
//!
//! The admin repository's CI runs this before a file can be merged or deployed (DESIGN.md §6.9):
//! in full on each scenario's newest version, and with `--load-only` on the older ones. Those are
//! live and can't be edited, so they only have to stay readable, not pass checks added since.
//! Problems are printed as GitHub Actions annotations. Exit codes: 0 every file passed, 1 a file
//! failed, 2 no files given.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).peekable();
    let load_only = args.next_if(|arg| arg == "--load-only").is_some();
    let files: Vec<PathBuf> = args.map(PathBuf::from).collect();
    if files.is_empty() {
        eprintln!("usage: scenario-lint [--load-only] FILE...");
        return ExitCode::from(2);
    }
    let mut failed = false;
    for file in &files {
        let problems: Vec<String> = match scenario::load_file(file) {
            Err(e) => vec![e.to_string()],
            Ok(_) if load_only => Vec::new(),
            Ok(s) => scenario::lint(&s).iter().map(ToString::to_string).collect(),
        };
        if problems.is_empty() {
            println!("ok   {}", file.display());
        } else {
            failed = true;
            for p in problems {
                println!("::error file={}::{p}", file.display());
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
