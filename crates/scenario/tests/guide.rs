//! Lint of a guided practice case: the fixture with `guide.json` as its guide. Each test breaks one
//! thing in the guide and expects exactly that problem. In the guide, day 1 closes A at step 4, D at
//! 5 and B at 6, and keeps E at 7; day 2 keeps E at step 3 and closes C at 4; day 3 reports E, the
//! launderer, at step 3.

mod common;

use common::{fixture_value, practice_value};
use scenario::{AlertRule, ClientId, GuideProblem, Problem, from_json, lint};
use serde_json::{Value, json};

fn problems(edit: impl FnOnce(&mut Value)) -> Vec<Problem> {
    let mut v = practice_value();
    edit(&mut v["answer"]["guide"]);
    lint(&from_json(&v.to_string()).expect("the edited guide still parses"))
}

/// Exactly `problem`, at `day`'s step `step` (from 1), after `edit` has changed that step.
#[track_caller]
fn step_refused(day: u8, step: usize, edit: impl FnOnce(&mut Value), problem: GuideProblem) {
    let found = problems(|g| edit(&mut g["days"][usize::from(day) - 1]["steps"][step - 1]));
    assert_eq!(found, vec![Problem::GuideStep { day, step, problem }]);
}

#[test]
fn the_practice_fixture_has_no_problems() {
    assert_eq!(problems(|_| {}), vec![]);
}

#[test]
fn only_a_case_with_a_guide_is_practice() {
    let ranked = from_json(&fixture_value().to_string()).unwrap();
    assert!(!ranked.is_practice());
    assert_eq!(ranked.guide_steps(1), None);

    let practice = from_json(&practice_value().to_string()).unwrap();
    assert!(practice.is_practice());
    assert_eq!(practice.guide_steps(1).unwrap().len(), 7);
    assert_eq!(practice.guide_steps(2).unwrap().len(), 4);
    assert_eq!(practice.guide_steps(3).unwrap().len(), 3);
    assert_eq!(practice.guide_steps(4).unwrap().len(), 0);
}

#[test]
fn a_ranked_file_is_written_without_a_guide() {
    let ranked = from_json(&fixture_value().to_string()).unwrap();
    let written = serde_json::to_value(&ranked).unwrap();
    assert!(written["answer"].get("guide").is_none());
}

/// The steps of the guide's `day`.
fn steps(guide: &mut Value, day: usize) -> &mut Vec<Value> {
    guide["days"][day - 1]["steps"].as_array_mut().unwrap()
}

/// A step that decides on `client` and does nothing else.
fn decide(client: &str, day: u8, decision: &str) -> Value {
    json!({
        "client": client, "through_day": day, "title": "t", "text": ["t"], "button": "b",
        "decision": decision,
    })
}

#[test]
fn the_days_are_the_ones_with_a_queue() {
    // Day 3 called day 4: E is still in front on day 4, but day 3 had a queue first.
    let found = problems(|g| g["days"][2]["day"] = json!(4));
    assert_eq!(found, vec![Problem::GuideDayOutOfPlace(4)]);
}

#[test]
fn a_day_nobody_waits_on_is_left_out_of_the_guide() {
    // C's four payments go, so C never alerts, and E is closed on day 1: with A, D and B closed
    // too, nobody is left on day 2. A, B and D come back on day 3.
    let mut v = practice_value();
    for id in ["t10", "t11", "t12", "t13"] {
        let txns = v["transactions"].as_array_mut().unwrap();
        txns.retain(|t| t["id"] != id);
    }
    v["answer"]["guide"]["days"][0]["steps"][6]["decision"] = json!("close");
    let mut s = from_json(&v.to_string()).unwrap();
    s.alerts = scenario::alerts::compute(&s);
    let out_of_place = |s: &scenario::Scenario| {
        let problems = lint(s).into_iter();
        let days = problems.filter(|p| matches!(p, Problem::GuideDayOutOfPlace(_)));
        days.collect::<Vec<_>>()
    };
    assert!(out_of_place(&s).contains(&Problem::GuideDayOutOfPlace(2)));
    s.answer.guide.as_mut().unwrap().days.remove(1);
    assert_eq!(out_of_place(&s), vec![]);
}

#[test]
fn a_day_ends_once_everyone_waiting_is_decided() {
    let found = problems(|g| {
        steps(g, 2).pop();
    });
    assert_eq!(found, vec![Problem::GuideDayUnfinished(2)]);
}

#[test]
fn the_guide_ends_before_the_cash_out() {
    // Day 3 keeps E instead, then closes A, B and D; day 4 keeps E; day 5 is the cash-out day.
    let found = problems(|g| {
        let report = steps(g, 3).pop().unwrap();
        steps(g, 3).extend([
            decide("E", 3, "watch"),
            decide("A", 3, "close"),
            decide("B", 3, "close"),
            decide("D", 3, "close"),
        ]);
        let days = g["days"].as_array_mut().unwrap();
        days.push(json!({"day": 4, "steps": [decide("E", 4, "watch")]}));
        days.push(json!({"day": 5, "steps": [report]}));
    });
    assert_eq!(found, vec![Problem::GuideDayOutOfPlace(5)]);
}

#[test]
fn the_last_day_reports_the_launderer() {
    let found = problems(|g| {
        steps(g, 3).pop();
    });
    assert_eq!(
        found,
        vec![Problem::GuideDayUnfinished(3), Problem::GuideDoesNotCatch]
    );
}

#[test]
fn a_report_before_the_last_day_would_end_the_game_early() {
    let found = problems(|g| {
        let look =
            json!({"client": "A", "through_day": 4, "title": "t", "text": ["t"], "button": "b"});
        let days = g["days"].as_array_mut().unwrap();
        days.push(json!({"day": 4, "steps": [look]}));
    });
    assert!(found.contains(&Problem::GuideDoesNotCatch), "{found:?}");
}

#[test]
fn a_guide_with_no_days_catches_nobody() {
    let found = problems(|g| g["days"] = json!([]));
    assert_eq!(found, vec![Problem::GuideDoesNotCatch]);
}

#[test]
fn a_guide_leaves_a_takeaway() {
    let found = problems(|g| g["takeaways"] = json!([]));
    assert_eq!(found, vec![Problem::NoTakeaways]);
}

#[test]
fn a_step_cant_show_a_day_that_hasnt_come() {
    for day in [0, 2] {
        step_refused(
            1,
            2,
            |s| s["through_day"] = json!(day),
            GuideProblem::DayNotReached(day),
        );
    }
}

#[test]
fn a_step_cant_light_a_day_that_hasnt_come() {
    step_refused(
        1,
        2,
        |s| s["light"] = json!([{"part": "day", "day": 2}]),
        GuideProblem::DayNotReached(2),
    );
}

#[test]
fn a_step_is_about_the_client_in_front() {
    // D comes after A, who isn't decided until step 4. Z isn't a client.
    for client in ["D", "Z"] {
        step_refused(
            1,
            1,
            |s| s["client"] = json!(client),
            GuideProblem::NotInFront(ClientId::new(client)),
        );
    }
    // A was closed on day 1, and nothing is new on day 2.
    step_refused(
        2,
        1,
        |s| {
            s["client"] = json!("A");
            s["light"] = json!([]);
        },
        GuideProblem::NotInFront(ClientId::new("A")),
    );
}

#[test]
fn a_lit_alert_is_the_clients_by_the_day_shown() {
    // A's round amounts alert opens on day 3; E never has one.
    let round = json!([{"part": "alert", "rule": "round_amounts"}]);
    let missing = GuideProblem::NoAlert(AlertRule::RoundAmounts);
    step_refused(1, 3, |s| s["light"] = round.clone(), missing.clone());
    step_refused(3, 2, |s| s["light"] = round, missing);
}

/// The guide with E kept on day 3, then A, B and D decided, and E reported on day 4.
fn with_day_3_in_full(g: &mut Value) {
    let report = steps(g, 3).pop().unwrap();
    steps(g, 3).extend([
        decide("E", 3, "watch"),
        decide("A", 3, "close"),
        decide("B", 3, "close"),
        decide("D", 3, "close"),
    ]);
    let days = g["days"].as_array_mut().unwrap();
    days.push(json!({"day": 4, "steps": [report]}));
}

/// D's step on day 3 of [`with_day_3_in_full`], lighting `light`.
fn lit_on_d(light: Value) -> Vec<Problem> {
    problems(|g| {
        with_day_3_in_full(g);
        steps(g, 3)[5]["light"] = light;
    })
}

fn on_d(problem: GuideProblem) -> Vec<Problem> {
    vec![Problem::GuideStep {
        day: 3,
        step: 6,
        problem,
    }]
}

#[test]
fn an_alert_that_opened_by_the_day_shown_can_be_lit() {
    // D's round amounts alert opens on day 3.
    let found = lit_on_d(json!([{"part": "alert", "rule": "round_amounts"}]));
    assert_eq!(found, vec![]);
}

#[test]
fn a_lit_counterparty_has_dealt_with_the_client_by_the_day_shown() {
    let light = |name: &str| json!([{"part": "counterparty", "name": name}]);
    let missing = |name: &str| GuideProblem::NoCounterparty(name.into());
    // E pays the German firm on day 3; the mill is A's.
    let german = "Rhein Fahrzeuge Test GmbH";
    step_refused(2, 1, |s| s["light"] = light(german), missing(german));
    let mill = "Morning Flour Co";
    step_refused(2, 1, |s| s["light"] = light(mill), missing(mill));
    // Moving money between its own accounts makes nobody a counterparty.
    let own = "Fixture School of Motoring";
    step_refused(3, 2, |s| s["light"] = light(own), missing(own));
}

#[test]
fn a_counterparty_lit_with_an_alert_is_one_it_counted() {
    // A's alert holds the £1,000 it pays the mill, not what its card machine pays in.
    let light = |name: &str, rule: &str| {
        json!([
            {"part": "counterparty", "name": name},
            {"part": "alert", "rule": rule},
        ])
    };
    let takings = "Card Takings Ltd";
    step_refused(
        1,
        3,
        |s| s["light"] = light(takings, "above_expected_profile"),
        GuideProblem::NotInAlert(takings.into()),
    );
    // On day 3, D's round amounts alert holds none of the card settlements its other alerts do.
    let settlements = "Holiday Card Settlements Test";
    assert_eq!(
        lit_on_d(light(settlements, "round_amounts")),
        on_d(GuideProblem::NotInAlert(settlements.into()))
    );
    assert_eq!(
        lit_on_d(light(settlements, "above_expected_profile")),
        vec![]
    );
}

#[test]
fn a_counterparty_lit_with_an_alert_is_one_it_counts_on_the_day_shown() {
    // E's profile alert counts LessonBook's lesson fees on day 1. On day 3 it counts only the money
    // out to the German firm, so its list no longer has LessonBook.
    let booking = "LessonBook Test Ltd";
    let on_day_3 = |s: &mut Value| {
        s["light"] = json!([
            {"part": "counterparty", "name": booking},
            {"part": "alert", "rule": "above_expected_profile"},
        ]);
    };
    step_refused(3, 2, on_day_3, GuideProblem::NotInAlert(booking.into()));
}

#[test]
fn another_client_can_be_the_lit_counterparty() {
    // B paid A, the bakery, on day 3.
    let found = problems(|g| {
        with_day_3_in_full(g);
        steps(g, 3)[4]["light"] = json!([{"part": "counterparty", "name": "Test Street Bakery"}]);
    });
    assert_eq!(found, vec![]);
}

#[test]
fn only_the_launderer_is_reported() {
    let report = json!("report");
    step_refused(
        1,
        4,
        |s| s["decision"] = report,
        GuideProblem::WrongDecision,
    );
}

#[test]
fn the_launderer_is_never_closed_while_laundering() {
    let wrong = Problem::GuideStep {
        day: 3,
        step: 3,
        problem: GuideProblem::WrongDecision,
    };
    let found = problems(|g| steps(g, 3)[2]["decision"] = json!("close"));
    assert!(found.contains(&wrong), "{found:?}");
    assert!(found.contains(&Problem::GuideDoesNotCatch), "{found:?}");
}

#[test]
fn the_launderer_is_like_anyone_else_before_the_laundering_starts() {
    // With only t21 and later labelled, E launders from day 3: a close on day 1 is right, and a
    // report on day 2 is wrong.
    let found = |day: usize, step: usize, decision: &str| {
        let mut v = practice_value();
        v["answer"]["laundering_txns"] = json!(["t21", "t22", "t29", "t30", "t36"]);
        v["answer"]["guide"]["days"][day - 1]["steps"][step - 1]["decision"] = json!(decision);
        lint(&from_json(&v.to_string()).unwrap())
    };
    let wrong = |p: &Problem| matches!(p, Problem::GuideStep { problem, .. } if *problem == GuideProblem::WrongDecision);
    assert!(!found(1, 7, "close").iter().any(wrong));
    assert!(found(2, 3, "report").iter().any(wrong));
}

#[test]
fn no_step_uses_the_word_launderer() {
    for field in ["title", "button", "question"] {
        step_refused(
            1,
            7,
            |s| s[field] = json!("The Launderer?"),
            GuideProblem::NamesLaunderer,
        );
    }
    step_refused(
        1,
        7,
        |s| s["text"] = json!(["a launderer"]),
        GuideProblem::NamesLaunderer,
    );
}

#[test]
fn every_text_is_filled_in() {
    let empty = |what: &str| vec![Problem::EmptyText(what.into())];
    let step = "a text of the guide's day 1, step 7";
    for (field, blank) in [
        ("title", json!(" ")),
        ("button", json!("")),
        ("question", json!(" ")),
        ("text", json!([])),
        ("text", json!(["fine", " "])),
    ] {
        assert_eq!(
            problems(|g| g["days"][0]["steps"][6][field] = blank),
            empty(step)
        );
    }
    for field in ["title", "text"] {
        assert_eq!(
            problems(|g| g["takeaways"][1][field] = json!(" ")),
            empty("takeaway 2")
        );
    }
}
