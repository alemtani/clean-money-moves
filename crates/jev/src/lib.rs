//! Jev, TypeSafe's decision model, through OpenRouter's Decisions API, and the admin repository's
//! Jev check (PRD §6, DESIGN.md §6.9). Nothing in the game calls it.

mod decisions;
pub mod equal_suspicion;
pub mod results;

pub use decisions::{
    Client, DECISIONS_URL, Error, Options, Question, Request, Response, SNAPSHOT, confidence,
    sha256_json,
};
