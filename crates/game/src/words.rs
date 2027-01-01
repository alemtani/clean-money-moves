//! What the game tells the player about their own decisions, in words: the news since the last one
//! (DESIGN.md §6.5), and what they decided on a client before.

use scenario::queue::{Decision, Turn};
use scenario::{ClientId, Day};

use crate::build::client_name;
use crate::state::reports_filed;
use crate::{Game, Prepared};

/// What happened since the player last acted: their last decision's result and, before a new day
/// starts, who left the queue by themselves and which days had nobody. Nothing once the game has
/// ended, when the verdict says it.
pub(crate) fn news(prepared: &Prepared, game: &Game) -> Vec<String> {
    let Game::Playing {
        day,
        started,
        turns,
    } = game
    else {
        return Vec::new();
    };
    let last = turns.last();
    let last_day = last.map_or(0, |t| t.day);
    if *started {
        let today = last.filter(|t| t.day == *day);
        return today
            .map(|t| result(prepared, t, turns))
            .into_iter()
            .collect();
    }
    let skipped: Vec<Day> = (last_day + 1..*day).collect();
    let nobody = (!skipped.is_empty()).then(|| format!("Nobody came in on {}.", days(&skipped)));
    last.map(|t| result(prepared, t, turns))
        .into_iter()
        .chain(gone(prepared, turns, last_day, *day))
        .chain(nobody)
        .collect()
}

/// The result of `turn`, one of `turns`, which the game went on after.
fn result(prepared: &Prepared, turn: &Turn, turns: &[Turn]) -> String {
    let name = client_name(prepared.scenario(), &turn.client);
    match turn.decision {
        Decision::Watch => format!("You're keeping watch on {name}."),
        Decision::Close => {
            let alerts = prepared.queue().unsettled(&turn.client, turn.day, turns);
            let n = alerts.count();
            format!(
                "You closed {name}: {}, {}.",
                count(n, "alert"),
                count(n, "point")
            )
        }
        Decision::Report => {
            let left = prepared.scenario().rules.max_sars - reports_filed(turns);
            format!(
                "You reported {name}: nothing illegal in what you've seen so far. You have {} left.",
                count(usize::from(left), "report")
            )
        }
    }
}

/// Who was kept on `last_day`, the last one played, and has no alert by `today`.
fn gone(prepared: &Prepared, turns: &[Turn], last_day: Day, today: Day) -> Option<String> {
    let waiting = prepared.queue().queue(today, turns);
    let names: Vec<&str> = turns
        .iter()
        .filter(|t| t.day == last_day && t.decision == Decision::Watch)
        .filter(|t| !waiting.contains(&&t.client))
        .map(|t| client_name(prepared.scenario(), &t.client))
        .collect();
    match names[..] {
        [] => None,
        [name] => Some(format!(
            "{name}'s alerts have stopped, so they're off your desk."
        )),
        _ => Some(format!(
            "The alerts on {} have stopped, so they're off your desk.",
            list(&names)
        )),
    }
}

/// What the player decided on `client` on the days before `before`, a line for each kind of
/// decision: e.g. "You closed them on day 1."
pub(crate) fn past(client: &ClientId, turns: &[Turn], before: Day) -> Vec<String> {
    let on = |decision| -> Vec<Day> {
        turns
            .iter()
            .filter(|t| t.client == *client && t.decision == decision && t.day < before)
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

/// "1 alert", "2 alerts".
fn count(n: usize, thing: &str) -> String {
    if n == 1 {
        format!("1 {thing}")
    } else {
        format!("{n} {thing}s")
    }
}
