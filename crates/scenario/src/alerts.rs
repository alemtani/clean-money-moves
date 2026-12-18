//! The alert rulebook (PRD §3.8): fixed, versioned, deterministic threshold rules, computed at
//! build from the transactions a scenario ships, never from its labels.
//!
//! The extractor stores what [`compute`] returns in the scenario file, and lint recomputes it and
//! compares, so a stored alert can't be edited by hand.

use crate::model::{Alert, Day, Scenario};

/// The rulebook version this code computes.
pub const RULEBOOK_VERSION: u32 = 1;

/// Rapid movement of funds: at the end of day *d*, money in and money out over days *d* − 1 and
/// *d*. It breaches when money in is at least [`MIN_MONEY_IN_USD`] and money out at least
/// [`MIN_SHARE_OUT`] of it.
pub mod rapid_movement {
    use crate::model::Day;

    /// The window, in days, ending on the day measured.
    pub const WINDOW_DAYS: Day = 2;
    /// The share of money in that goes out.
    pub const MIN_SHARE_OUT: f64 = 0.8;
    /// Money in over the window, in USD.
    pub const MIN_MONEY_IN_USD: f64 = 10_000.0;
}

/// The first day of a rule window of `days` days that ends on `day`, from day 1 at the earliest.
pub fn window_start(day: Day, days: Day) -> Day {
    let _ = (day, days);
    1
}

/// Every alert the current rulebook raises on `scenario`'s transactions, numbered in the order
/// they open: by day, then time, then client.
pub fn compute(scenario: &Scenario) -> Vec<Alert> {
    let _ = scenario;
    Vec::new()
}
