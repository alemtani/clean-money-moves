//! Loading a scenario file: format version, parsing, and transactions put in time order.

use std::path::Path;

use serde::Deserialize;

use thiserror::Error;

use crate::model::Scenario;

/// Every format version this loader can read. Old versions stay readable: games are pinned to
/// the scenario version they started on. The exception is the switch to the senior analyst
/// game: until it ships, a format change is read alongside the one before it until the admin
/// repository's files have moved on, then that one is dropped and the games wiped
/// (DECISIONS.md, "Contract (M0)"). Format 5 adds rulebook 2's rules to format 4, which reads
/// as it is.
pub const SUPPORTED_FORMAT_VERSIONS: &[u32] = &[4, 5];

#[derive(Debug, Error, PartialEq)]
pub enum LoadError {
    #[error("can't read {path}: {message}")]
    Io { path: String, message: String },
    #[error("not a valid scenario file: {0}")]
    Parse(String),
    #[error("format version {0} isn't supported (supported: {SUPPORTED_FORMAT_VERSIONS:?})")]
    UnsupportedFormat(u32),
}

/// Parse a scenario file's contents: check the format version, then read it, refusing unknown
/// fields, and put the transactions in (day, minute, ID) order, so releasing a day is a prefix
/// of one sorted list and requests never sort. Structural and content checks are
/// [`crate::lint()`], run as a CI control in the admin repository before a file can be deployed,
/// not at load time.
pub fn from_json(json: &str) -> Result<Scenario, LoadError> {
    // Read the format version alone first: another version may have different fields.
    #[derive(Deserialize)]
    struct Probe {
        format_version: u32,
    }
    let parse = |e: serde_json::Error| LoadError::Parse(e.to_string());
    let probe: Probe = serde_json::from_str(json).map_err(parse)?;
    if !SUPPORTED_FORMAT_VERSIONS.contains(&probe.format_version) {
        return Err(LoadError::UnsupportedFormat(probe.format_version));
    }
    // Format 4 is format 5 with rulebook 1's rule only, so both read as format 5.
    let mut scenario: Scenario = serde_json::from_str(json).map_err(parse)?;
    scenario
        .transactions
        .sort_by(|a, b| (a.day, a.minute, &a.id).cmp(&(b.day, b.minute, &b.id)));
    Ok(scenario)
}

/// Read and parse a scenario file. See [`from_json`].
pub fn load_file(path: &Path) -> Result<Scenario, LoadError> {
    let json = std::fs::read_to_string(path).map_err(|e| LoadError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    from_json(&json)
}
