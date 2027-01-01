//! The leak scanner: finds hidden information in a response's JSON (DESIGN.md §6.5, the leak
//! markers in the fixture's `EXPECTED.md`).
//!
//! It reads the JSON text, not a typed view, so the same scanner checks views built in this
//! crate and raw HTTP bodies from the server. What it looks for depends only on the scenario,
//! so [`LeakScanner::new`] works it out once and [`LeakScanner::scan`] only searches.

use scenario::{Account, AccountId, AlertId, ClientId, Day, Holder, Scenario, TxnId};

use crate::view::Verdict;
use crate::{Game, Outcome, Prepared};

/// When a response was made: what it may show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moment {
    /// `front` is the client in front of the player; `None` before the day starts.
    Playing {
        day: Day,
        front: Option<ClientId>,
    },
    Ended {
        outcome: Outcome,
        last_day: Day,
    },
}

impl Moment {
    pub fn of(prepared: &Prepared, game: &Game) -> Self {
        match game {
            Game::Playing {
                day,
                started,
                turns,
            } => {
                let in_front = || prepared.queue().front(*day, turns).cloned();
                Moment::Playing {
                    day: *day,
                    front: started.then(in_front).flatten(),
                }
            }
            Game::Ended {
                outcome, last_day, ..
            } => Moment::Ended {
                outcome: *outcome,
                last_day: *last_day,
            },
        }
    }

    /// The last day the response may show.
    fn day(&self) -> Day {
        match self {
            Moment::Playing { day, .. } | Moment::Ended { last_day: day, .. } => *day,
        }
    }

    /// The one client the response may show.
    fn front(&self) -> Option<&ClientId> {
        match self {
            Moment::Playing { front, .. } => front.as_ref(),
            Moment::Ended { .. } => None,
        }
    }
}

/// Something in a response that it must not show at its moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leak {
    /// A `[leak:…]` marker.
    Marker(String),
    /// The word "launderer", in any case, which only a game that ended on the launderer (caught,
    /// or closed them) may show. Any other ending may say it in its own verdict only.
    LaundererRole,
    /// `cash_out`.
    CashOut,
    /// A transaction from a later day.
    FutureTxn(TxnId),
    /// An external account first seen on a later day, or a hidden account.
    FutureAccount(AccountId),
    /// A client who isn't in front of the player, by their ID.
    OtherClient(ClientId),
    /// An alert that opens on a later day, or that isn't the client's in front.
    HiddenAlert(AlertId),
    /// A step of guided practice for a later day or another client, or a takeaway, by its title.
    HiddenStep(String),
    /// A bracket or a score, which only the debrief shows.
    Score,
}

const MARKER: &str = "[leak:";
/// The debrief's score fields, as JSON keys.
const SCORE_KEYS: [&str; 4] = [
    "\"bracket\":",
    "\"brackets\":",
    "\"alerts_came_up\":",
    "\"score\":",
];

/// The leak checks for one scenario, worked out once.
#[derive(Debug)]
pub struct LeakScanner {
    /// Transaction, account, alert and client IDs and the guide's titles, as quoted JSON strings.
    watched: Vec<Watched>,
}

/// A string and when a response may show it.
#[derive(Debug)]
struct Watched {
    quoted: String,
    /// The first day; `None` for never during a game.
    visible_from: Option<Day>,
    /// The client who has to be in front; `None` for any response.
    about: Option<ClientId>,
    leak: Leak,
}

impl Watched {
    fn hidden_at(&self, moment: &Moment) -> bool {
        self.visible_from.is_none_or(|from| from > moment.day())
            || (self.about.is_some() && self.about.as_ref() != moment.front())
    }
}

fn titled(title: &str, visible_from: Option<Day>, about: Option<&ClientId>) -> Watched {
    Watched {
        quoted: quoted(title),
        visible_from,
        about: about.cloned(),
        leak: Leak::HiddenStep(title.into()),
    }
}

impl LeakScanner {
    pub fn new(scenario: &Scenario) -> Self {
        let txns = scenario.transactions.iter().map(|t| Watched {
            quoted: quoted(t.id.as_str()),
            visible_from: Some(t.day),
            about: None,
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
        let clients = scenario.clients.iter().map(|c| Watched {
            quoted: quoted(c.id.as_str()),
            visible_from: Some(1),
            about: Some(c.id.clone()),
            leak: Leak::OtherClient(c.id.clone()),
        });
        let alerts = scenario.alerts.iter().map(|a| Watched {
            quoted: quoted(a.id.as_str()),
            visible_from: a.updates.first().map(|u| u.day),
            about: Some(a.client.clone()),
            leak: Leak::HiddenAlert(a.id.clone()),
        });
        let guide = scenario.answer.guide.iter();
        let steps = guide.clone().flat_map(|g| &g.days).flat_map(|d| {
            let steps = d.steps.iter();
            steps.map(|s| titled(&s.title, Some(d.day), Some(&s.client)))
        });
        let takeaways = guide.flat_map(|g| &g.takeaways);
        let takeaways = takeaways.map(|t| titled(&t.title, None, None));
        LeakScanner {
            watched: txns
                .chain(external)
                .chain(hidden)
                .chain(clients)
                .chain(alerts)
                .chain(steps)
                .chain(takeaways)
                .collect(),
        }
    }

    /// Every leak in `json` for a response made at `moment`. Empty means clean.
    pub fn scan(&self, json: &str, moment: &Moment) -> Vec<Leak> {
        let mut leaks = markers(json);
        leaks.extend(word_leaks(json, moment));
        let hidden = self.watched.iter().filter(|w| w.hidden_at(moment));
        let shown = hidden.filter(|w| json.contains(&w.quoted));
        leaks.extend(shown.map(|w| w.leak.clone()));
        leaks
    }
}

/// The launderer's role, unless the game ended on them or its verdict says it, the cash-out and
/// the score.
fn word_leaks(json: &str, moment: &Moment) -> Vec<Leak> {
    let names_launderer = match moment {
        Moment::Playing { .. } => json.to_lowercase().contains("launderer"),
        Moment::Ended {
            outcome: Outcome::Caught | Outcome::ClosedLaunderer,
            ..
        } => false,
        Moment::Ended { outcome, .. } => json
            .replace(&Verdict::from(*outcome).detail, "")
            .to_lowercase()
            .contains("launderer"),
    };
    let mut leaks = Vec::new();
    if names_launderer {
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
        about: None,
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
fn markers(text: &str) -> Vec<Leak> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(MARKER) {
        let tail = &rest[start..];
        let end = tail.find(']').map_or(tail.len(), |close| close + 1);
        found.push(Leak::Marker(tail[..end].to_string()));
        rest = &tail[end..];
    }
    found
}
