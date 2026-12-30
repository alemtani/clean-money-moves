//! Lint of a guided practice case: the fixture with `guide.json` as its guide. Each test breaks one
//! thing in the guide and expects exactly that problem. In the guide, day 2 closes A at step 6 and
//! looks at E at step 7; day 3 closes C at step 1 and reports E, the launderer, at step 4.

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
    let found = problems(|g| edit(&mut g["days"][usize::from(day) - 2]["steps"][step - 1]));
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
    assert_eq!(ranked.guide_steps(2), None);

    let practice = from_json(&practice_value().to_string()).unwrap();
    assert!(practice.is_practice());
    assert_eq!(practice.guide_steps(2).unwrap().len(), 7);
    assert_eq!(practice.guide_steps(3).unwrap().len(), 4);
    assert_eq!(practice.guide_steps(4).unwrap().len(), 0);
}

#[test]
fn a_ranked_file_is_written_without_a_guide() {
    let ranked = from_json(&fixture_value().to_string()).unwrap();
    let written = serde_json::to_value(&ranked).unwrap();
    assert!(written["answer"].get("guide").is_none());
}

#[test]
fn the_days_run_on_from_the_opening_day() {
    let found = problems(|g| g["days"][1]["day"] = json!(4));
    assert_eq!(found, vec![Problem::GuideDayOutOfPlace(4)]);
}

#[test]
fn a_day_needs_a_step() {
    let found = problems(|g| g["days"][0]["steps"] = json!([]));
    assert_eq!(found, vec![Problem::GuideDayEmpty(2)]);
}

#[test]
fn the_guide_ends_before_the_cash_out() {
    // Days 4 and 5 look at B, and the report moves to day 5, the cash-out day.
    let found = problems(|g| {
        let report = g["days"][1]["steps"].as_array_mut().unwrap().pop().unwrap();
        let look =
            json!({"client": "B", "through_day": 4, "title": "t", "text": ["t"], "button": "b"});
        g["days"].as_array_mut().unwrap().extend([
            json!({"day": 4, "steps": [look]}),
            json!({"day": 5, "steps": [report]}),
        ]);
    });
    assert_eq!(found, vec![Problem::GuideDayTooLate(5)]);
}

#[test]
fn the_last_day_reports_the_launderer() {
    let found = problems(|g| {
        g["days"][1]["steps"].as_array_mut().unwrap().pop();
    });
    assert_eq!(found, vec![Problem::GuideDoesNotCatch]);
}

#[test]
fn a_report_before_the_last_day_would_end_the_game_early() {
    let found = problems(|g| {
        let look =
            json!({"client": "B", "through_day": 4, "title": "t", "text": ["t"], "button": "b"});
        g["days"]
            .as_array_mut()
            .unwrap()
            .push(json!({"day": 4, "steps": [look]}));
    });
    assert_eq!(found, vec![Problem::GuideDoesNotCatch]);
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
    step_refused(
        2,
        7,
        |s| s["through_day"] = json!(3),
        GuideProblem::DayNotReached(3),
    );
    step_refused(
        2,
        2,
        |s| s["through_day"] = json!(0),
        GuideProblem::DayNotReached(0),
    );
}

#[test]
fn a_step_cant_light_a_day_that_hasnt_come() {
    step_refused(
        2,
        2,
        |s| s["light"] = json!([{"part": "day", "day": 3}]),
        GuideProblem::DayNotReached(3),
    );
}

#[test]
fn a_step_needs_an_open_client() {
    step_refused(
        2,
        2,
        |s| s["client"] = json!("Z"),
        GuideProblem::ClientNotOpen(ClientId::new("Z")),
    );
    // A was closed on day 2.
    step_refused(
        3,
        3,
        |s| s["client"] = json!("A"),
        GuideProblem::ClientNotOpen(ClientId::new("A")),
    );
}

#[test]
fn lighting_or_deciding_needs_a_client() {
    step_refused(
        2,
        1,
        |s| s["light"] = json!([{"part": "card"}]),
        GuideProblem::NoClient,
    );
    step_refused(
        2,
        1,
        |s| s["decision"] = json!({"kind": "edd"}),
        GuideProblem::NoClient,
    );
}

#[test]
fn a_lit_alert_is_the_clients_by_the_day_shown() {
    // A's round amounts alert opens on day 3; E never has one.
    let round = json!([{"part": "alert", "rule": "round_amounts"}]);
    let missing = GuideProblem::NoAlert(AlertRule::RoundAmounts);
    step_refused(2, 3, |s| s["light"] = round.clone(), missing.clone());
    step_refused(3, 2, |s| s["light"] = round, missing);
}

#[test]
fn an_alert_that_opened_by_the_day_shown_can_be_lit() {
    // D's round amounts alert opens on day 3.
    let found = problems(|g| {
        let step = &mut g["days"][1]["steps"][1];
        step["client"] = json!("D");
        step["light"] = json!([{"part": "alert", "rule": "round_amounts"}]);
    });
    assert_eq!(found, vec![]);
}

#[test]
fn a_lit_counterparty_has_dealt_with_the_client_by_the_day_shown() {
    let light = |name: &str| json!([{"part": "counterparty", "name": name}]);
    let missing = |name: &str| GuideProblem::NoCounterparty(name.into());
    // E pays the German firm on day 3; the mill is A's.
    let german = "Rhein Fahrzeuge Test GmbH";
    step_refused(2, 7, |s| s["light"] = light(german), missing(german));
    let mill = "Morning Flour Co";
    step_refused(2, 7, |s| s["light"] = light(mill), missing(mill));
    // Moving money between its own accounts makes nobody a counterparty.
    let own = "Fixture School of Motoring";
    step_refused(3, 2, |s| s["light"] = light(own), missing(own));
}

#[test]
fn a_counterparty_lit_with_an_alert_is_one_it_counted() {
    // A's alert holds the £1,000 it pays the mill, not what its card machine pays in.
    let light = |name: &str| {
        json!([
            {"part": "counterparty", "name": name},
            {"part": "alert", "rule": "above_expected_profile"},
        ])
    };
    let takings = "Card Takings Ltd";
    let missing = GuideProblem::NotInAlert(takings.into());
    step_refused(2, 3, |s| s["light"] = light(takings), missing);
    // On day 3, D's round amounts alert holds none of the card settlements its other alerts do.
    let settlements = "Holiday Card Settlements Test";
    let elsewhere = |s: &mut Value| {
        s["client"] = json!("D");
        s["light"] = json!([
            {"part": "counterparty", "name": settlements},
            {"part": "alert", "rule": "round_amounts"},
        ]);
    };
    let missing = GuideProblem::NotInAlert(settlements.into());
    step_refused(3, 2, elsewhere, missing);
    let mill = problems(|g| g["days"][0]["steps"][2]["light"] = light("Morning Flour Co"));
    assert_eq!(mill, vec![]);
}

#[test]
fn a_counterparty_lit_with_an_alert_is_one_it_counts_on_the_day_shown() {
    // E's profile alert counts LessonBook's lesson fees on day 1. On day 3 it counts only the money
    // out to the German firm, so its list no longer has LessonBook.
    let booking = "LessonBook Test Ltd";
    let on_day_3 = |s: &mut Value| {
        s["client"] = json!("E");
        s["light"] = json!([
            {"part": "counterparty", "name": booking},
            {"part": "alert", "rule": "above_expected_profile"},
        ]);
    };
    step_refused(3, 3, on_day_3, GuideProblem::NotInAlert(booking.into()));
}

#[test]
fn another_client_can_be_the_lit_counterparty() {
    // B paid A, the bakery, on day 3.
    let found = problems(|g| {
        let step = &mut g["days"][1]["steps"][1];
        step["client"] = json!("B");
        step["light"] = json!([{"part": "counterparty", "name": "Test Street Bakery"}]);
    });
    assert_eq!(found, vec![]);
}

#[test]
fn only_the_launderer_is_reported() {
    let sar =
        json!({"kind": "sar", "reason": "sponsors and box renewals, money stayed in the club"});
    step_refused(3, 1, |s| s["decision"] = sar, GuideProblem::WrongDecision);
}

#[test]
fn the_launderer_is_never_closed() {
    let close = json!({"kind": "close", "reason": "one-off senders, then the money sent abroad"});
    let found = problems(|g| g["days"][1]["steps"][3]["decision"] = close);
    let wrong = Problem::GuideStep {
        day: 3,
        step: 4,
        problem: GuideProblem::WrongDecision,
    };
    assert_eq!(found, vec![Problem::GuideDoesNotCatch, wrong]);
}

#[test]
fn a_reason_is_one_jev_has_checked() {
    let close = |reason: &str| json!({"kind": "close", "reason": reason});
    step_refused(
        2,
        6,
        |s| s["decision"] = close("They seem nice."),
        GuideProblem::ReasonNotChecked,
    );
    // Right for C, but nobody graded it for A.
    step_refused(
        2,
        6,
        |s| s["decision"] = close("sponsors and box renewals, money stayed in the club"),
        GuideProblem::ReasonNotChecked,
    );
}

#[test]
fn a_long_right_sample_counts_as_checked() {
    let found = problems(|g| {
        g["days"][0]["steps"][5]["decision"]["reason"] = json!(
            "It pays the same flour supplier the same £1,000 in cash every day, which is what its \
             KYC card says it does, and the money in is card takings from the till. \
             [leak:samples-A]"
        );
    });
    assert_eq!(found, vec![]);
}

#[test]
fn no_step_uses_the_word_launderer() {
    for field in ["title", "button", "question"] {
        step_refused(
            2,
            7,
            |s| s[field] = json!("The Launderer?"),
            GuideProblem::NamesLaunderer,
        );
    }
    step_refused(
        2,
        7,
        |s| s["text"] = json!(["a launderer"]),
        GuideProblem::NamesLaunderer,
    );
}

#[test]
fn every_text_is_filled_in() {
    let empty = |what: &str| vec![Problem::EmptyText(what.into())];
    let step = "a text of the guide's day 2, step 7";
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
