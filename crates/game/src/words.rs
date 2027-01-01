//! What the game tells the player about their own decisions, in words: how their last report went
//! (DESIGN.md §6.5), and what they decided on a client before.

use scenario::queue::{Decision, Turn};
use scenario::{ClientId, Day};

use crate::build::client_name;
use crate::state::reports_filed;
use crate::{Game, Prepared};

/// How the last day's report went, which the game went on after. Nothing once the game has ended,
/// when the verdict says it.
pub(crate) fn news(prepared: &Prepared, game: &Game) -> Option<String> {
    let Game::Playing { turns, .. } = game else {
        return None;
    };
    let last_day = turns.last()?.day;
    let report = turns
        .iter()
        .find(|t| t.day == last_day && t.decision == Decision::Report)?;
    let scenario = prepared.scenario();
    let left = scenario.rules.max_sars - reports_filed(turns);
    let reports = if left == 1 { "report" } else { "reports" };
    Some(format!(
        "You reported {}: nothing illegal in what you've seen so far. You have {left} {reports} left.",
        client_name(scenario, &report.client),
    ))
}

/// What the player decided on `client`, a line for each kind of
/// decision: e.g. "You closed them on day 1."
pub(crate) fn past(client: &ClientId, turns: &[Turn]) -> Vec<String> {
    let on = |decision| -> Vec<Day> {
        turns
            .iter()
            .filter(|t| t.client == *client && t.decision == decision)
            .map(|t| t.day)
            .collect()
    };
    [
        ("kept watching", Decision::Watch),
        ("closed", Decision::Close),
        ("reported", Decision::Report),
    ]
    .into_iter()
    .map(|(did, decision)| (did, on(decision)))
    .filter(|(_, on)| !on.is_empty())
    .map(|(did, on)| format!("You {did} them on {}.", days(&on)))
    .collect()
}

/// "day 2", "days 2 and 3", "days 2, 3 and 5".
fn days(days: &[Day]) -> String {
    let numbers: Vec<String> = days.iter().map(Day::to_string).collect();
    let word = if days.len() == 1 { "day" } else { "days" };
    format!("{word} {}", list(&numbers))
}

/// "a", "a and b", "a, b and c".
fn list<S: AsRef<str>>(items: &[S]) -> String {
    let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    match items.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}
