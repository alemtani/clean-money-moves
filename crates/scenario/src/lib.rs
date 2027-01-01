//! Scenario files: the types, loading and lint.
//!
//! A scenario file is the answer key for one case. Real files live in the private admin
//! repository (DESIGN.md §6.9); this repository's tests use `fixtures/scenarios/fixture/v1.json`.

pub mod alerts;
pub mod baselines;
mod guide;
mod lint;
mod load;
mod model;
pub mod money;
pub mod queue;

pub use lint::{GuideProblem, Id, Problem, lint};
pub use load::{LoadError, SUPPORTED_FORMAT_VERSIONS, from_json, load_file};
pub use model::*;
