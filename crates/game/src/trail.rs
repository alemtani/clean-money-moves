//! The debrief's trail (PRD §3.9, DESIGN.md §6.7): the launderer's days, each opening with its new
//! alerts, with the player's own moves on the launderer; and the other clients, each with the
//! player's moves and the right reason. Every sentence is written here or in the scenario's answer
//! key, never in the app.

use std::cmp::Ordering;

use scenario::queue::{Decision, Turn};
use scenario::{AlertRule, ClientId, Day, Scenario, WalkthroughStep};

use crate::build::client_name;
use crate::view::{OtherClient, ReportHere, Trail, TrailDay, TrailSection};
use crate::words::past;
use crate::{Outcome, Prepared};

/// The trail of a game that ended with `outcome` on `last_day`. The days to that one come first,
/// then the days after it, under a heading that says so.
pub(crate) fn trail(prepared: &Prepared, outcome: Outcome, turns: &[Turn], last_day: Day) -> Trail {
    let scenario = prepared.scenario();
    let ending = Ending {
        outcome,
        turns,
        day: last_day,
    };
    let steps = &scenario.answer.walkthrough;
    let days = |ended: bool| -> Vec<TrailDay> {
        steps
            .iter()
            .filter(|step| (step.day > ending.day) == ended)
            .map(|step| trail_day(prepared, &ending, step))
            .collect()
    };
    let sections = [
        TrailSection {
            heading: None,
            days: days(false),
        },
        TrailSection {
            heading: Some(after_heading(scenario, &ending)),
            days: days(true),
        },
    ];
    Trail {
        sections: sections
            .into_iter()
            .filter(|section| !section.days.is_empty())
            .collect(),
        ending: scenario.answer.launderer_text.why.clone(),
    }
}

/// The innocent clients the player decided on, in the scenario's order, each with their moves and
/// the answer key's reason.
pub(crate) fn others(scenario: &Scenario, turns: &[Turn]) -> Vec<OtherClient> {
    scenario
        .clients
        .iter()
        .filter(|client| client.id != scenario.answer.launderer)
        .filter(|client| turns.iter().any(|t| t.client == client.id))
        .map(|client| OtherClient {
            client: client.id.clone(),
            name: client.name.clone(),
            you: past(&client.id, turns),
            right_reason: right_reason(scenario, &client.id),
        })
        .collect()
}

/// How the game ended.
struct Ending<'a> {
    outcome: Outcome,
    turns: &'a [Turn],
    day: Day,
}

impl Ending<'_> {
    fn caught(&self) -> bool {
        self.outcome == Outcome::Caught
    }
}

fn trail_day(prepared: &Prepared, ending: &Ending, step: &WalkthroughStep) -> TrailDay {
    let scenario = prepared.scenario();
    TrailDay {
        day: step.day,
        new_alerts: new_alerts(scenario, step.day),
        text: step.text.clone(),
        report_here: (scenario.answer.report_from_day == step.day).then(|| ReportHere {
            line: report_line(ending, step.day).into(),
            strong_reason: right_reason(scenario, &scenario.answer.launderer),
        }),
        you: (step.day <= ending.day).then(|| move_on_launderer(prepared, ending, step.day)),
    }
}

/// The alerts that opened on the launderer on `day`, in the rulebook's order. A rule that opened
/// two is named once.
fn new_alerts(scenario: &Scenario, day: Day) -> Vec<String> {
    let mut rules: Vec<AlertRule> = scenario
        .alerts
        .iter()
        .filter(|alert| alert.client == scenario.answer.launderer)
        .filter(|alert| alert.updates.first().is_some_and(|u| u.day == day))
        .map(|alert| alert.rule)
        .collect();
    rules.sort_unstable();
    rules.dedup();
    rules
        .into_iter()
        .map(|rule| in_words(rule).into())
        .collect()
}

/// What set a rule off, for a reader who doesn't know its name.
fn in_words(rule: AlertRule) -> &'static str {
    match rule {
        AlertRule::RapidMovement => "money in and straight out",
        AlertRule::FunnelIn => "many senders into one account",
        AlertRule::FunnelOut => "money out to many recipients",
        AlertRule::AboveExpectedProfile => "more than its card expects",
        AlertRule::ChangeFromPrevious => "far more than a usual day",
        AlertRule::SimilarAmounts => "payments of nearly the same size",
        AlertRule::RoundAmounts => "payments in round thousands",
        AlertRule::ForeignActivity => "foreign activity",
    }
}

/// What to say on `day`, the first with enough evidence: a player who had caught the launderer by
/// then couldn't have done it "here".
fn report_line(ending: &Ending, day: Day) -> &'static str {
    match ending.day.cmp(&day) {
        Ordering::Equal if ending.caught() => "This was the day to report it.",
        Ordering::Less if ending.caught() => "By now there was enough evidence to report it.",
        _ => "You could have reported it here.",
    }
}

/// What the player did about the launderer on `day`, one the game was played on.
fn move_on_launderer(prepared: &Prepared, ending: &Ending, day: Day) -> String {
    let scenario = prepared.scenario();
    let launderer = &scenario.answer.launderer;
    let name = client_name(scenario, launderer);
    let laundering = scenario.is_laundering(launderer, day);
    let decided_on = |day| {
        let mut theirs = ending.turns.iter().filter(|t| t.client == *launderer);
        theirs.find(|t| t.day == day).map(|t| t.decision)
    };
    let waiting = || {
        let queue = prepared.queue().queue(day, ending.turns);
        queue.contains(&launderer)
    };
    match decided_on(day) {
        Some(Decision::Watch) => "You kept watching.".into(),
        Some(Decision::Report) if laundering => format!("You reported {name}. Caught."),
        Some(Decision::Close) if laundering => {
            format!("You closed {name}, and the money got away.")
        }
        Some(Decision::Report) => {
            format!("You reported {name}, before there was anything to find.")
        }
        Some(Decision::Close) => format!("You closed {name}. There was nothing to find yet."),
        // The game ended before the player got to them.
        None if waiting() => "They were still waiting to be seen.".into(),
        None if (1..day).any(|d| decided_on(d).is_some()) => "They weren't on your desk.".into(),
        None => "You hadn't met them yet.".into(),
    }
}

/// The heading over the days after the game ended.
fn after_heading(scenario: &Scenario, ending: &Ending) -> String {
    let name = client_name(scenario, &scenario.answer.launderer);
    match ending.outcome {
        Outcome::Caught => format!("If you hadn't reported {name}"),
        Outcome::ClosedLaunderer => format!("After you closed {name}"),
        Outcome::GaveUp => "After you gave up".into(),
        Outcome::OutOfReports => "After your last report".into(),
        Outcome::MoneyGone => "After your last day".into(),
    }
}

/// The answer key's reason for `client`. Lint guarantees every client has one.
fn right_reason(scenario: &Scenario, client: &ClientId) -> String {
    scenario.right_reason(client).unwrap_or_default().into()
}
