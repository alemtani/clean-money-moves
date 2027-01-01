//! What a guide needs (DESIGN.md §6.10): steps that take each client as the queue brings them, from
//! day 1, and light only what the page has, and an ending that catches the launderer.

use std::collections::BTreeSet;

use crate::alerts::counted;
use crate::lint::{GuideProblem, Problem};
use crate::model::{ClientId, Day, Guide, GuideStep, Holder, Light, Scenario, TxnId};
use crate::queue::{Alerts, Decision, Turn};

/// Every problem in the scenario's guide. A ranked case has none.
pub(crate) fn lint_guide(s: &Scenario) -> Vec<Problem> {
    let Some(guide) = &s.answer.guide else {
        return Vec::new();
    };
    let mut problems = play(s, guide);
    if !catches(s, guide) {
        problems.push(Problem::GuideDoesNotCatch);
    }
    if guide.takeaways.is_empty() {
        problems.push(Problem::NoTakeaways);
    }
    problems.extend(empty_texts(guide));
    problems
}

/// Plays the guide's decisions on the queue, and checks each day and step against it.
fn play(s: &Scenario, guide: &Guide) -> Vec<Problem> {
    let alerts = Alerts::new(s);
    let mut problems = Vec::new();
    let mut turns: Vec<Turn> = Vec::new();
    let mut yesterday = 0;
    for d in &guide.days {
        if alerts.next_day(yesterday + 1..s.answer.cash_out_day, &turns) != Some(d.day) {
            problems.push(Problem::GuideDayOutOfPlace(d.day));
        }
        yesterday = d.day;
        for (i, step) in d.steps.iter().enumerate() {
            let in_front = alerts.front(d.day, &turns) == Some(&step.client);
            let out_of_turn = || GuideProblem::NotInFront(step.client.clone());
            let found = (!in_front).then(out_of_turn).into_iter();
            let found = found.chain(check_step(s, d.day, step));
            problems.extend(found.map(|problem| Problem::GuideStep {
                day: d.day,
                step: i + 1,
                problem,
            }));
            turns.extend(step.decision.map(|decision| Turn {
                day: d.day,
                client: step.client.clone(),
                decision,
            }));
        }
        if alerts.front(d.day, &turns).is_some() && !d.steps.iter().any(|step| reports(s, step)) {
            problems.push(Problem::GuideDayUnfinished(d.day));
        }
    }
    problems
}

/// The launderer is reported on the last day, and not before: a catch ends the game.
fn catches(s: &Scenario, guide: &Guide) -> bool {
    let reports: Vec<Day> = guide
        .days
        .iter()
        .filter(|d| d.steps.iter().any(|step| reports(s, step)))
        .map(|d| d.day)
        .collect();
    guide.days.last().is_some_and(|last| reports == [last.day])
}

fn reports(s: &Scenario, step: &GuideStep) -> bool {
    step.client == s.answer.launderer && step.decision == Some(Decision::Report)
}

fn check_step(s: &Scenario, today: Day, step: &GuideStep) -> Vec<GuideProblem> {
    let mut problems = Vec::new();
    let lit_days = step.light.iter().filter_map(|l| match l {
        Light::Day { day } => Some(*day),
        _ => None,
    });
    problems.extend(
        lit_days
            .chain([step.through_day])
            .filter(|day| !(1..=today).contains(day))
            .map(GuideProblem::DayNotReached),
    );
    problems.extend(step.light.iter().filter_map(|l| unlit(s, step, l)));
    if step
        .decision
        .is_some_and(|d| !right(s, &step.client, today, d))
    {
        problems.push(GuideProblem::WrongDecision);
    }
    if spoken(step).any(|text| text.to_lowercase().contains("launderer")) {
        problems.push(GuideProblem::NamesLaunderer);
    }
    problems
}

/// Why `light` finds nothing on the client's page through the step's day.
fn unlit(s: &Scenario, step: &GuideStep, light: &Light) -> Option<GuideProblem> {
    let client = &step.client;
    let through = step.through_day;
    match light {
        Light::Alert { rule } => {
            let alerted = s.alerts.iter().any(|a| {
                a.client == *client && a.rule == *rule && a.updates.iter().any(|u| u.day <= through)
            });
            (!alerted).then_some(GuideProblem::NoAlert(*rule))
        }
        Light::Counterparty { name } => {
            let dealt: Vec<&TxnId> = dealings(s, client, name, through).collect();
            if dealt.is_empty() {
                return Some(GuideProblem::NoCounterparty(name.clone()));
            }
            let counted = counted_by_lit_alerts(s, client, step)?;
            let found = dealt.iter().any(|id| counted.contains(id));
            (!found).then(|| GuideProblem::NotInAlert(name.clone()))
        }
        Light::Card {} | Light::Day { .. } | Light::Totals {} | Light::Graph {} => None,
    }
}

/// The transactions counted by the alerts `step` lights, as they stand on the day it shows, where
/// it lights one: a counterparty lit with an alert is a row of the alert's own list.
fn counted_by_lit_alerts(
    s: &Scenario,
    client: &ClientId,
    step: &GuideStep,
) -> Option<BTreeSet<TxnId>> {
    let lit = |rule| step.light.contains(&Light::Alert { rule });
    step.light
        .iter()
        .any(|l| matches!(l, Light::Alert { .. }))
        .then(|| {
            let mut counted = counted(s);
            s.alerts
                .iter()
                .filter(|a| a.client == *client && lit(a.rule))
                .filter_map(|a| counted.remove(&a.id))
                .filter_map(|by_day| Some(by_day.range(..=step.through_day).next_back()?.1.clone()))
                .flatten()
                .collect()
        })
}

/// `client`'s payments to or from the account holder called `name` by day `through`.
fn dealings<'s>(
    s: &'s Scenario,
    client: &'s ClientId,
    name: &'s str,
    through: Day,
) -> impl Iterator<Item = &'s TxnId> {
    let is_client = move |id| {
        s.account(id)
            .is_some_and(|a| matches!(&a.holder, Holder::Client { client: c } if c == client))
    };
    let is_named = move |id| {
        s.account(id).is_some_and(|a| match &a.holder {
            Holder::External { name: n } => n == name,
            Holder::Client { client: c } => {
                c != client && s.client(c).is_some_and(|c| c.name == name)
            }
        })
    };
    let dealt = s.transactions.iter().filter(move |t| {
        t.day <= through
            && ((is_client(&t.from) && is_named(&t.to)) || (is_client(&t.to) && is_named(&t.from)))
    });
    dealt.map(|t| &t.id)
}

/// Whether `decision` on `client` is right on `day`: a report is for someone laundering by then, a
/// close for anyone else.
fn right(s: &Scenario, client: &ClientId, day: Day, decision: Decision) -> bool {
    match decision {
        Decision::Watch => true,
        Decision::Close => !s.is_laundering(client, day),
        Decision::Report => s.is_laundering(client, day),
    }
}

/// Everything a step says during the game.
fn spoken(step: &GuideStep) -> impl Iterator<Item = &str> {
    [&step.title, &step.button]
        .into_iter()
        .chain(&step.text)
        .chain(&step.question)
        .map(String::as_str)
}

fn empty_texts(guide: &Guide) -> Vec<Problem> {
    let blank = |text: &str| text.trim().is_empty();
    let steps = guide.days.iter().flat_map(|d| {
        d.steps
            .iter()
            .enumerate()
            .filter(|(_, step)| step.text.is_empty() || spoken(step).any(blank))
            .map(|(i, _)| format!("a text of the guide's day {}, step {}", d.day, i + 1))
    });
    let takeaways = guide
        .takeaways
        .iter()
        .enumerate()
        .filter(|(_, t)| blank(&t.title) || blank(&t.text))
        .map(|(i, _)| format!("takeaway {}", i + 1));
    steps.chain(takeaways).map(Problem::EmptyText).collect()
}
