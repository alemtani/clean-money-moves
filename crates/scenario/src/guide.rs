//! What a guide needs (DESIGN.md §6.10): days that run on from the opening day, steps that light
//! only what the page has, reasons Jev has checked, and an ending that catches the launderer.

use std::collections::BTreeSet;

use crate::alerts::counted;
use crate::lint::{GuideProblem, Problem};
use crate::model::{
    ClientId, Day, Guide, GuideDecision, GuideStep, Holder, Light, Scenario, TxnId,
};

/// Every problem in the scenario's guide. A ranked case has none.
pub(crate) fn lint_guide(s: &Scenario) -> Vec<Problem> {
    let Some(guide) = &s.answer.guide else {
        return Vec::new();
    };
    let mut problems = days_in_place(s, guide);
    problems.extend(days_have_steps(guide));
    problems.extend(days_before_cash_out(s, guide));
    if !catches(s, guide) {
        problems.push(Problem::GuideDoesNotCatch);
    }
    if guide.takeaways.is_empty() {
        problems.push(Problem::NoTakeaways);
    }
    problems.extend(steps(s, guide));
    problems.extend(empty_texts(guide));
    problems
}

/// The days run one by one from the opening day.
fn days_in_place(s: &Scenario, guide: &Guide) -> Vec<Problem> {
    (s.opening_day()..)
        .zip(&guide.days)
        .filter(|(expected, d)| d.day != *expected)
        .map(|(_, d)| Problem::GuideDayOutOfPlace(d.day))
        .collect()
}

/// Every day has a step: moving on from the last one is what ends it.
fn days_have_steps(guide: &Guide) -> impl Iterator<Item = Problem> {
    let empty = guide.days.iter().filter(|d| d.steps.is_empty());
    empty.map(|d| Problem::GuideDayEmpty(d.day))
}

/// Every day is one the player can still act on.
fn days_before_cash_out(s: &Scenario, guide: &Guide) -> impl Iterator<Item = Problem> {
    let late = guide.days.iter().filter(|d| d.day >= s.answer.cash_out_day);
    late.map(|d| Problem::GuideDayTooLate(d.day))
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
    step.client.as_ref() == Some(&s.answer.launderer)
        && matches!(step.decision, Some(GuideDecision::Sar { .. }))
}

fn steps(s: &Scenario, guide: &Guide) -> Vec<Problem> {
    let mut closed = BTreeSet::new();
    let mut problems = Vec::new();
    for d in &guide.days {
        for (i, step) in d.steps.iter().enumerate() {
            let found = check_step(s, d.day, step, &closed);
            problems.extend(found.into_iter().map(|problem| Problem::GuideStep {
                day: d.day,
                step: i + 1,
                problem,
            }));
            if let (Some(client), Some(GuideDecision::Close { .. })) =
                (&step.client, &step.decision)
            {
                closed.insert(client);
            }
        }
    }
    problems
}

/// `step` on `today`, once the clients in `closed` are gone.
fn check_step(
    s: &Scenario,
    today: Day,
    step: &GuideStep,
    closed: &BTreeSet<&ClientId>,
) -> Vec<GuideProblem> {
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
    match &step.client {
        Some(client) if s.client(client).is_none() || closed.contains(client) => {
            problems.push(GuideProblem::ClientNotOpen(client.clone()));
        }
        Some(client) => {
            problems.extend(step.light.iter().filter_map(|l| unlit(s, client, step, l)));
            problems.extend(step.decision.iter().filter_map(|d| wrong(s, client, d)));
        }
        None if step.decision.is_some() || !step.light.is_empty() => {
            problems.push(GuideProblem::NoClient);
        }
        None => {}
    }
    if spoken(step).any(|text| text.to_lowercase().contains("launderer")) {
        problems.push(GuideProblem::NamesLaunderer);
    }
    problems
}

/// Why `light` finds nothing on the client's page through the step's day.
fn unlit(s: &Scenario, client: &ClientId, step: &GuideStep, light: &Light) -> Option<GuideProblem> {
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

/// What's wrong with deciding `decision` on `client`: only the launderer is reported, only the
/// others are closed, and the reason is a sample the reason-grading check sends to Jev, so it
/// earns full credit.
fn wrong(s: &Scenario, client: &ClientId, decision: &GuideDecision) -> Option<GuideProblem> {
    let launderer = *client == s.answer.launderer;
    let right = match decision {
        GuideDecision::Edd {} => return None,
        GuideDecision::Close { .. } => !launderer,
        GuideDecision::Sar { .. } => launderer,
    };
    if !right {
        return Some(GuideProblem::WrongDecision);
    }
    let checked = s.reasons(client).is_some_and(|r| {
        let mut samples = r.samples.right.iter().chain(&r.samples.short_right);
        samples.any(|sample| Some(sample.as_str()) == decision.reason())
    });
    (!checked).then_some(GuideProblem::ReasonNotChecked)
}

/// Everything a step says during the game.
fn spoken(step: &GuideStep) -> impl Iterator<Item = &str> {
    [&step.title, &step.button]
        .into_iter()
        .chain(&step.text)
        .chain(&step.question)
        .map(String::as_str)
        .chain(step.decision.as_ref().and_then(GuideDecision::reason))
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
