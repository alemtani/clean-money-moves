//! Jev, TypeSafe's decision model, through OpenRouter's Decisions API (DESIGN.md §6.7), and
//! the admin repository's Jev checks (PRD §6, DESIGN.md §6.9).
//!
//! Model calls happen only in the admin checks and, later, at game end: nothing in gameplay
//! depends on this crate.

mod decisions;
pub mod equal_suspicion;
pub mod grading;
pub mod reason_grading;
pub mod results;

pub use decisions::{
    Client, DECISIONS_URL, Error, Options, Question, Request, Response, SNAPSHOT, confidence,
    sha256_json,
};
