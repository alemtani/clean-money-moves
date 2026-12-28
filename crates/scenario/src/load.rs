//! Loading a scenario file: format version, parsing, and transactions put in time order.

use std::path::Path;

use serde::Deserialize;

use thiserror::Error;

use crate::model::Scenario;

/// Every format version this loader can read: every one a live scenario file uses. Live files
/// stay for good, since games are pinned to the version they started on, so a format is added
/// here and never dropped. A file in an older one is converted to [`Scenario`] as it's loaded, so
/// the rest of the code knows one shape. Formats 1 to 6 have no live file or game left
/// (DECISIONS.md, "Contract (M0)").
pub const SUPPORTED_FORMAT_VERSIONS: &[u32] = &[7];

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
