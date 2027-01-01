//! The score of an ended game (PRD §3.6): the bracket, set by when and on which report the launderer
//! was caught, and the alerts closed, which set the score within it.

use scenario::Scenario;
use scenario::queue::{Alerts, Decision, Turn};

use crate::state::{last_day, reports_filed};
use crate::view::{Bracket, BracketRow, ClientPoints, Score};
use crate::{Game, Outcome, Prepared};

/// Points between one bracket's floor and the next's.
const BRACKET_WIDTH: u32 = 100;

/// Every bracket the scenario has, highest first: each report from the first, and on it each day
/// from the earliest it can catch the launderer (one report a day, and nothing to catch before the
/// laundering starts) to *k* − 1, then not caught.
pub fn brackets(scenario: &Scenario) -> Vec<BracketRow> {
    let (start, last) = (
        scenario.laundering_starts().unwrap_or(1),
        last_day(scenario),
    );
    let caught = (1..=scenario.rules.max_sars).flat_map(|attempt| {
        (start.max(attempt)..=last).map(move |day| Bracket::Caught { attempt, day })
    });
    let ordered: Vec<Bracket> = caught.chain([Bracket::NotCaught]).collect();
    let below = |i: usize| u32::try_from(ordered.len() - 1 - i).unwrap_or(u32::MAX);
    ordered
        .iter()
        .enumerate()
        .map(|(i, &bracket)| BracketRow {
            bracket,
            floor: below(i) * BRACKET_WIDTH,
        })
        .collect()
}

/// The score of an ended game; `None` while it's playing. Total = the bracket's floor +
/// ⌊99 × alerts closed ÷ alerts that came up⌋.
pub fn score(prepared: &Prepared, game: &Game) -> Option<Score> {
    let Game::Ended {
        outcome,
        turns,
        last_day,
    } = game
    else {
        return None;
    };
    let scenario = prepared.scenario();
    let bracket = match outcome {
        // The catch is the game's last report.
        Outcome::Caught => Bracket::Caught {
            attempt: reports_filed(turns),
            day: *last_day,
        },
        Outcome::ClosedLaunderer | Outcome::OutOfReports | Outcome::MoneyGone | Outcome::GaveUp => {
            Bracket::NotCaught
        }
    };
    let mut rows = brackets(scenario).into_iter();
    let bracket = rows.find(|row| row.bracket == bracket)?;
    let clients = client_points(prepared, turns);
    let alerts_closed: u32 = clients.iter().map(|c| c.points).sum();
    let alerts_came_up = came_up(prepared, turns, *last_day);
    // At most every alert that came up is closed, so never into the next bracket.
    let bonus = ((BRACKET_WIDTH - 1) * alerts_closed)
        .checked_div(alerts_came_up)
        .unwrap_or(0);
    Some(Score {
        bracket,
        clients,
        alerts_closed,
        alerts_came_up,
        total: bracket.floor + bonus,
    })
}

/// Each client the player decided on, in the scenario's order, with a point for each alert closed.
/// Closing the launderer while they launder earns nothing.
fn client_points(prepared: &Prepared, turns: &[Turn]) -> Vec<ClientPoints> {
    let scenario = prepared.scenario();
    let points = |turn: &Turn| {
        let earns =
            turn.decision == Decision::Close && !scenario.is_laundering(&turn.client, turn.day);
        let settled = prepared.queue().unsettled(&turn.client, turn.day, turns);
        if earns { settled.count() } else { 0 }
    };
    let met = scenario.clients.iter().filter_map(|client| {
        let mut theirs = turns.iter().filter(|t| t.client == client.id).peekable();
        theirs.peek()?;
        Some(ClientPoints {
            client: client.id.clone(),
            name: client.name.clone(),
            points: u32::try_from(theirs.map(points).sum::<usize>()).unwrap_or(u32::MAX),
        })
    });
    met.collect()
}

/// How many alerts came up by `last_day`: all that opened, less those the laundering raised and
/// those of clients still waiting that day whom the player hadn't decided on since they opened.
fn came_up(prepared: &Prepared, turns: &[Turn], last_day: u8) -> u32 {
    let scenario = prepared.scenario();
    let queue: &Alerts = prepared.queue();
    let waiting = queue.queue(last_day, turns);
    let came_up = scenario.alerts.iter().filter(|alert| {
        let Some(opened) = alert.updates.first().map(|u| u.day) else {
            return false;
        };
        let seen = turns
            .iter()
            .any(|t| t.client == alert.client && t.day >= opened);
        opened <= last_day
            && !scenario.is_laundering(&alert.client, opened)
            && (seen || !waiting.contains(&&alert.client))
    });
    u32::try_from(came_up.count()).unwrap_or(u32::MAX)
}
