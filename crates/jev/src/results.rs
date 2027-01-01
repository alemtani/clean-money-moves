//! A scenario version's stored Jev check result, next to its file (`v<n>.jev.json`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::equal_suspicion;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Results {
    pub equal_suspicion: equal_suspicion::CheckResult,
}

/// Where a scenario file's results are stored: `v<n>.json` → `v<n>.jev.json`.
pub fn results_path(scenario_file: &Path) -> PathBuf {
    scenario_file.with_extension("jev.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_sit_next_to_the_scenario_file() {
        assert_eq!(
            results_path(Path::new("scenarios/28/v3.json")),
            PathBuf::from("scenarios/28/v3.jev.json")
        );
    }
}
