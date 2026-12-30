//! The axum JSON API (DESIGN.md §6.2–6.4): configuration, the scenario store, SQLite storage,
//! sessions and authorization.
//!
//! Everything that depends only on the scenarios (loading, hashing, preparing the views'
//! scenario parts) happens once in [`startup`]; requests only read the store.

pub mod access;
mod accounts;
mod actions;
pub mod api;
pub mod app;
pub mod auth;
mod cases;
pub mod config;
pub mod db;
mod debrief;
pub mod deps;
pub mod error;
mod etag;
mod games;
mod google;
mod grading;
mod metrics;
mod sessions;
pub mod store;

pub use access::Testers;
pub use app::{AppState, Servers, StartupError, router, serve, startup};
pub use config::{ApiKey, Config, ConfigError, GoogleConfig, JevConfig};
pub use deps::{Clock, Deps, IdSource};
pub use store::{ContentHash, LoadedScenario, ScenarioStore, StoreError};
