//! The debrief's trail (PRD §3.9, DESIGN.md §6.7): the launderer's days, each opening with its new
//! alerts, with the player's own moves on the launderer; and the other clients, each with the
//! player's move and the right reason. Every sentence is written here or in the scenario's answer
//! key, never in the app.

use std::cmp::Ordering;

use scenario::{AlertRule, ClientId, Day, Scenario, WalkthroughStep};

use crate::build::client_name;
use crate::view::{OtherClient, PlayerMove, ReportHere, Trail, TrailDay, TrailSection};
use crate::{Decided, DecisionKind, Outcome};

/// The trail of a game that ended with `outcome` on `last_day`. The days up to the player's last
/// move on the launderer come first, then the days after it, under a heading that says so.
pub(crate) fn trail(
    scenario: &Scenario,
    outcome: Outcome,
    decisions: &[Decided],
    last_day: Day,
) -> Trail {
    let decided = decision_on(decisions, &scenario.answer.launderer);
    let ending = Ending {
        outcome,
        decided,
        day: decided.map_or(last_day, |d| d.day),
    };
    let steps = &scenario.answer.walkthrough;
    let days = |ended: bool| -> Vec<TrailDay> {
        steps
            .iter()
            .filter(|step| (step.day > ending.day) == ended)
            .map(|step| trail_day(scenario, &ending, step))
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

/// The innocent clients, in the scenario's order, each with the player's move and the answer
/// key's reason.
pub(crate) fn others(scenario: &Scenario, decisions: &[Decided]) -> Vec<OtherClient> {
    scenario
        .clients
        .iter()
        .filter(|client| client.id != scenario.answer.launderer)
        .map(|client| OtherClient {
            client: client.id.clone(),
            name: client.name.clone(),
            you: move_on_innocent(decision_on(decisions, &client.id)),
            right_reason: model_answer(scenario, &client.id),
        })
        .collect()
}

/// How the player's part on the launderer ended.
struct Ending<'a> {
    outcome: Outcome,
    /// The close or SAR on the launderer, if there was one.
    decided: Option<&'a Decided>,
    /// The day of that decision, or else the last day played.
    day: Day,
}

impl Ending<'_> {
    fn caught(&self) -> bool {
        self.outcome == Outcome::Caught
    }
}

/// A client is decided on at most once: a close or a SAR takes it off the open ones.
fn decision_on<'a>(decisions: &'a [Decided], client: &ClientId) -> Option<&'a Decided> {
    decisions.iter().find(|d| &d.client == client)
}

fn trail_day(scenario: &Scenario, ending: &Ending, step: &WalkthroughStep) -> TrailDay {
    TrailDay {
        day: step.day,
        new_alerts: new_alerts(scenario, step.day),
        text: step.text.clone(),
        report_here: (scenario.answer.report_from_day == Some(step.day)).then(|| ReportHere {
            line: report_line(ending, step.day).into(),
            strong_reason: model_answer(scenario, &scenario.answer.launderer),
        }),
        you: move_on_launderer(scenario, ending, step.day),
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

/// What the player did about the launderer on `day`; `None` after their part ended.
fn move_on_launderer(scenario: &Scenario, ending: &Ending, day: Day) -> Option<PlayerMove> {
    if day > ending.day {
        return None;
    }
    if day < scenario.opening_day() {
        return Some(without_reason("You hadn't taken over yet."));
    }
    if day < ending.day {
        return Some(without_reason("You kept watching."));
    }
    let name = client_name(scenario, &scenario.answer.launderer);
    Some(match ending.decided {
        Some(d) => PlayerMove {
            line: match d.kind {
                DecisionKind::Sar => format!("You reported {name}. Caught."),
                DecisionKind::Close => format!("You closed {name}, and the money got away."),
            },
            reason: Some(d.reason.clone()),
        },
        None if ending.outcome == Outcome::GaveUp => without_reason("You gave up."),
        None => without_reason("You kept watching."),
    })
}

/// The heading over the days after the player's part ended.
fn after_heading(scenario: &Scenario, ending: &Ending) -> String {
    let name = client_name(scenario, &scenario.answer.launderer);
    match (ending.decided.map(|d| d.kind), ending.outcome) {
        (Some(DecisionKind::Sar), _) => format!("If you hadn't reported {name}"),
        (Some(DecisionKind::Close), _) => format!("After you closed {name}"),
        (None, Outcome::GaveUp) => "After you gave up".into(),
        (None, Outcome::OutOfSars) => "After your last report".into(),
        (None, _) => "After your last day".into(),
    }
}

fn move_on_innocent(decided: Option<&Decided>) -> PlayerMove {
    let Some(d) = decided else {
        return without_reason("You never decided.");
    };
    PlayerMove {
        line: match d.kind {
            DecisionKind::Close => format!("You closed this case on day {}.", d.day),
            DecisionKind::Sar => format!(
                "You reported this client on day {}, and they were innocent.",
                d.day
            ),
        },
        reason: Some(d.reason.clone()),
    }
}

fn without_reason(line: &str) -> PlayerMove {
    PlayerMove {
        line: line.into(),
        reason: None,
    }
}

/// The answer key's reason for `client`. Lint guarantees every client has one.
fn model_answer(scenario: &Scenario, client: &ClientId) -> String {
    scenario
        .reasons(client)
        .map(|r| r.model_answer.clone())
        .unwrap_or_default()
}
