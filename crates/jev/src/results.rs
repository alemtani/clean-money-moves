//! A scenario version's stored Jev check results, next to its file (`v<n>.jev.json`). Each check
//! writes its own part and keeps the other's.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{equal_suspicion, reason_grading};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Results {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equal_suspicion: Option<equal_suspicion::CheckResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_grading: Option<reason_grading::CheckResult>,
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

    // A file from before the reason-grading check has only the equal-suspicion part.
    #[test]
    fn results_with_one_part_read_and_write_back_without_the_other() {
        let json = r#"{"equal_suspicion":{"snapshot":"s","request_sha256":"h","probabilities":{"A":1.0},"confidence":1.0,"passed":false}}"#;
        let r: Results = serde_json::from_str(json).unwrap();
        assert!(r.reason_grading.is_none());
        assert_eq!(serde_json::to_string(&r).unwrap(), json);
    }
}
