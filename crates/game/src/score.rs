//! The score of an ended game (PRD §3.6, DESIGN.md §6.1): the bracket, set by when and on which
//! attempt the launderer was caught, and each client's points within it.
//!
//! D is the last day the player can act (*k* − 1) and N the number of days they can decide on, from
//! the scenario's opening day to D. A decision on day *d* has r = D − d + 1 days left.

use scenario::{ClientId, Scenario};

use crate::state::{last_day, sars_filed};
use crate::view::{Bracket, BracketRow, ClientPoints, PointsRule, Score};
use crate::{Decided, DecisionKind, Game, Outcome};

/// Points between one bracket's floor and the next's.
const BRACKET_WIDTH: u32 = 100;

/// Every bracket the scenario has, highest first: each attempt from the first, and on it each
/// day from the earliest it can come (a SAR's result arrives the next morning) to D, then not
/// caught.
pub fn brackets(scenario: &Scenario) -> Vec<BracketRow> {
    let (opening, last) = (scenario.opening_day(), last_day(scenario));
    let caught = (1..=scenario.rules.max_sars).flat_map(|attempt| {
        (opening + attempt - 1..=last).map(move |day| Bracket::Caught { attempt, day })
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

/// The bracket of an ended game; `None` while it's playing. A catch is the game's last SAR, so
/// its attempt is the number of SARs filed.
pub fn bracket(scenario: &Scenario, game: &Game) -> Option<BracketRow> {
    let Game::Ended {
        outcome,
        decisions,
        last_day,
    } = game
    else {
        return None;
    };
    let bracket = match outcome {
        Outcome::Caught => Bracket::Caught {
            attempt: sars_filed(decisions),
            day: *last_day,
        },
        _ => Bracket::NotCaught,
    };
    brackets(scenario)
        .into_iter()
        .find(|row| row.bracket == bracket)
}

/// A reason's credit from Jev's probability that it meets the client's criteria, rounded to a
/// band so that a few hundredths of model noise never reorder two players: 0 below 0.3, 0.5 from
/// 0.3 to below 0.7, and 1 from 0.7. The bands are the reason-grading check's (PRD §6).
pub fn credit_of(probability: f64) -> f64 {
    if probability >= 0.7 {
        1.0
    } else if probability >= 0.3 {
        0.5
    } else {
        0.0
    }
}

/// The decisions of an ended game whose reasons are graded, in the order they were made: each
/// close on an innocent client, and the SAR that caught the launderer. Every other decision
/// scores 0 whatever its reason (DESIGN.md §6.7). Empty while it's playing.
pub fn graded<'g>(scenario: &Scenario, game: &'g Game) -> Vec<&'g Decided> {
    let Game::Ended { decisions, .. } = game else {
        return Vec::new();
    };
    let launderer = &scenario.answer.launderer;
    decisions
        .iter()
        .filter(|d| match d.kind {
            DecisionKind::Close => d.client != *launderer,
            DecisionKind::Sar => d.client == *launderer,
        })
        .collect()
}

/// The score of an ended game, with `credit` giving each graded decision's credit (a close on
/// an innocent client, or the SAR that caught the launderer); `None` while it's playing.
/// Score = the bracket's floor + ⌊99 × earned ÷ max⌋.
pub fn score(scenario: &Scenario, game: &Game, credit: impl Fn(&Decided) -> f64) -> Option<Score> {
    let floor = bracket(scenario, game)?.floor;
    let Game::Ended { decisions, .. } = game else {
        return None;
    };
    let n = decision_days(scenario);
    let clients: Vec<ClientPoints> = scenario
        .clients
        .iter()
        .map(|client| {
            let decided = decisions.iter().find(|d| d.client == client.id);
            let (rule, points) = rule_and_points(scenario, n, &client.id, decided, &credit);
            ClientPoints {
                client: client.id.clone(),
                rule,
                points,
            }
        })
        .collect();
    let earned: f64 = clients.iter().map(|c| c.points).sum();
    let max = client_max_points(scenario) * scenario.clients.len() as f64;
    // Never above 99 while every credit is at most 1, so never into the next bracket.
    let bonus = (f64::from(BRACKET_WIDTH - 1) * earned / max).floor() as u32;
    Some(Score {
        decision_days: n,
        clients,
        earned,
        max,
        total: floor + bonus,
    })
}

/// One client's points and PRD §3.6's rule that sets them, from how they were decided, or not.
fn rule_and_points(
    scenario: &Scenario,
    n: u8,
    client: &ClientId,
    decided: Option<&Decided>,
    credit: impl Fn(&Decided) -> f64,
) -> (PointsRule, f64) {
    let launderer = *client == scenario.answer.launderer;
    let days_left = |d: &Decided| last_day(scenario) - d.day + 1;
    match (launderer, decided) {
        (false, None) => (PointsRule::OpenInnocent, f64::from(n)),
        (false, Some(d)) if d.kind == DecisionKind::Close => {
            let (r, p) = (days_left(d), credit(d));
            let rule = PointsRule::ClosedInnocent {
                day: d.day,
                days_left: r,
                credit: p,
            };
            (rule, f64::from(n) + f64::from(r) * (1.0 + p) / 2.0)
        }
        (false, Some(d)) => (PointsRule::SarOnInnocent { day: d.day }, 0.0),
        (true, None) => (PointsRule::LaundererOpen, 0.0),
        (true, Some(d)) if d.kind == DecisionKind::Close => {
            (PointsRule::ClosedLaunderer { day: d.day }, 0.0)
        }
        // The catch's day is already the bracket: the reason is worth as much as any client.
        (true, Some(d)) => {
            let p = credit(d);
            let rule = PointsRule::Caught {
                day: d.day,
                credit: p,
            };
            (rule, 2.0 * f64::from(n) * p)
        }
    }
}

/// N: the number of days the player can decide on.
fn decision_days(scenario: &Scenario) -> u8 {
    last_day(scenario) - scenario.opening_day() + 1
}

/// What deciding a client rightly on the opening day, with a sure reason, earns: 2N, the
/// launderer's reason included.
pub fn client_max_points(scenario: &Scenario) -> f64 {
    2.0 * f64::from(decision_days(scenario))
}
