//! The leak scanner: finds hidden information in a response's JSON (DESIGN.md §6.5, the leak
//! markers in the fixture's `EXPECTED.md`).
//!
//! It reads the JSON text, not a typed view, so the same scanner checks views built in this
//! crate and raw HTTP bodies from the server. What it looks for depends only on the scenario,
//! so [`LeakScanner::new`] works it out once and [`LeakScanner::scan`] only searches.

use scenario::{Account, AccountId, AlertId, Day, Holder, Scenario, TxnId};

use crate::build::verdict;
use crate::{Game, Outcome};

/// When a response was made: what it may show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Playing { day: Day },
    Ended { outcome: Outcome, last_day: Day },
}

impl Moment {
    /// The last day the response may show.
    fn day(self) -> Day {
        match self {
            Moment::Playing { day } | Moment::Ended { last_day: day, .. } => day,
        }
    }
}

impl From<&Game> for Moment {
    fn from(game: &Game) -> Self {
        match game {
            Game::Playing { day, .. } => Moment::Playing { day: *day },
            Game::Ended {
                outcome, last_day, ..
            } => Moment::Ended {
                outcome: *outcome,
                last_day: *last_day,
            },
        }
    }
}

/// Something in a response that it must not show at its moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leak {
    /// A `[leak:…]` marker, other than the verdict line's own once the game has ended.
    Marker(String),
    /// The word "launderer", in any case, which only a game that ended on the launderer (caught,
    /// or closed them) may show.
    LaundererRole,
    /// `cash_out`.
    CashOut,
    /// A transaction from a later day.
    FutureTxn(TxnId),
    /// An external account first seen on a later day, or a hidden account.
    FutureAccount(AccountId),
    /// An alert that opens on a later day.
    FutureAlert(AlertId),
    /// A bracket or a score, which only the debrief shows.
    Score,
}

const MARKER: &str = "[leak:";
/// The debrief's score fields, as JSON keys.
const SCORE_KEYS: [&str; 4] = [
    "\"bracket\":",
    "\"brackets\":",
    "\"grading\":",
    "\"score\":",
];
const OUTCOMES: [Outcome; 5] = [
    Outcome::Caught,
    Outcome::ClosedLaunderer,
    Outcome::OutOfSars,
    Outcome::MoneyGone,
    Outcome::GaveUp,
];

/// The leak checks for one scenario, worked out once.
#[derive(Debug)]
pub struct LeakScanner {
    /// Transaction and external account IDs, as quoted JSON strings.
    ids: Vec<Watched>,
    /// For each outcome, the markers its verdict line carries.
    verdict_markers: Vec<(Outcome, Vec<String>)>,
}

/// An ID and the first day a response may show it; `None` for never during a game.
#[derive(Debug)]
struct Watched {
    quoted: String,
    visible_from: Option<Day>,
    leak: Leak,
}

impl LeakScanner {
    pub fn new(scenario: &Scenario) -> Self {
        let txns = scenario.transactions.iter().map(|t| Watched {
            quoted: quoted(t.id.as_str()),
            visible_from: Some(t.day),
            leak: Leak::FutureTxn(t.id.clone()),
        });
        let external = scenario
            .accounts
            .iter()
            .filter(|a| matches!(a.holder, Holder::External { .. }))
            .map(|a| account(a, first_seen(scenario, &a.id)));
        let hidden = scenario
            .answer
            .hidden_accounts
            .iter()
            .map(|a| account(a, None));
        let alerts = scenario.alerts.iter().map(|a| Watched {
            quoted: quoted(a.id.as_str()),
            visible_from: a.updates.first().map(|u| u.day),
            leak: Leak::FutureAlert(a.id.clone()),
        });
        let verdict_markers = OUTCOMES
            .iter()
            .map(|&outcome| {
                let line = verdict(scenario, outcome);
                let gloss = line.gloss.as_deref().unwrap_or_default();
                (outcome, [markers(&line.text), markers(gloss)].concat())
            })
            .collect();
        LeakScanner {
            ids: txns.chain(external).chain(hidden).chain(alerts).collect(),
            verdict_markers,
        }
    }

    /// Every leak in `json` for a response made at `moment`. Empty means clean.
    pub fn scan(&self, json: &str, moment: Moment) -> Vec<Leak> {
        let mut leaks = self.marker_leaks(json, moment);
        leaks.extend(word_leaks(json, moment));
        leaks.extend(self.id_leaks(json, moment.day()));
        leaks
    }

    /// Markers, less the verdict line's own once the game has ended.
    fn marker_leaks(&self, json: &str, moment: Moment) -> Vec<Leak> {
        let allowed: &[String] = match moment {
            Moment::Playing { .. } => &[],
            Moment::Ended { outcome, .. } => self.allowed_markers(outcome),
        };
        markers(json)
            .into_iter()
            .filter(|marker| !allowed.contains(marker))
            .map(Leak::Marker)
            .collect()
    }

    /// IDs a response through `day` can't show yet.
    fn id_leaks(&self, json: &str, day: Day) -> Vec<Leak> {
        self.ids
            .iter()
            .filter(|w| w.visible_from.is_none_or(|from| from > day))
            .filter(|w| json.contains(&w.quoted))
            .map(|w| w.leak.clone())
            .collect()
    }

    fn allowed_markers(&self, outcome: Outcome) -> &[String] {
        self.verdict_markers
            .iter()
            .find(|(o, _)| *o == outcome)
            .map_or(&[], |(_, markers)| markers.as_slice())
    }
}

/// The launderer's role, unless the game ended on them, the cash-out and the score.
fn word_leaks(json: &str, moment: Moment) -> Vec<Leak> {
    let on_launderer = matches!(
        moment,
        Moment::Ended {
            outcome: Outcome::Caught | Outcome::ClosedLaunderer,
            ..
        }
    );
    let mut leaks = Vec::new();
    if !on_launderer && json.to_lowercase().contains("launderer") {
        leaks.push(Leak::LaundererRole);
    }
    if json.contains("cash_out") {
        leaks.push(Leak::CashOut);
    }
    if SCORE_KEYS.iter().any(|key| json.contains(key)) {
        leaks.push(Leak::Score);
    }
    leaks
}

fn account(account: &Account, visible_from: Option<Day>) -> Watched {
    Watched {
        quoted: quoted(account.id.as_str()),
        visible_from,
        leak: Leak::FutureAccount(account.id.clone()),
    }
}

/// The first day `account` is in a transaction the bank can see.
fn first_seen(scenario: &Scenario, account: &AccountId) -> Option<Day> {
    scenario
        .transactions
        .iter()
        .filter(|t| &t.from == account || &t.to == account)
        .map(|t| t.day)
        .min()
}

/// An ID as it appears in JSON, so it can't match inside a longer string.
fn quoted(id: &str) -> String {
    format!("\"{id}\"")
}

/// Every `[leak:…]` marker in `text`, in order; an unclosed one runs to the end.
fn markers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(MARKER) {
        let tail = &rest[start..];
        let end = tail.find(']').map_or(tail.len(), |close| close + 1);
        found.push(tail[..end].to_string());
        rest = &tail[end..];
    }
    found
}
