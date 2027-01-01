//! Guided practice (DESIGN.md §6.10) on the fixture, with `guide.json` as its guide. It closes A, D
//! and B and keeps E on day 1, keeps E and closes C on day 2, and reports E on day 3. Expected
//! values are from EXPECTED.md, "Guided practice".

mod common;

use common::{
    close, days, fixture, give_up, play_on, practice, prepared, report, start, view_on, watch,
};
use game::leak::{Leak, LeakScanner, Moment};
use game::view::GameView;
use game::{Action, GameId, Outcome, Rejected, apply, build_debrief, score};

/// The guide's whole path.
fn path() -> Vec<Action> {
    days([
        &[start(), close("A"), close("D"), close("B"), watch("E")],
        &[start(), watch("E"), close("C")],
        &[start(), report("E")],
    ])
}

/// The view after the path's first `n` actions.
fn view_after(n: usize) -> GameView {
    let practice = practice();
    view_on(&practice, &play_on(&practice, &path()[..n]))
}

fn titles(view: &GameView) -> Vec<&str> {
    let steps = view.guide.as_deref().unwrap_or_default();
    steps.iter().map(|s| s.title.as_str()).collect()
}

/// Why `action` is refused after the path's first `n` actions.
fn refused(n: usize, action: Action) -> Rejected {
    let practice = practice();
    let game = play_on(&practice, &path()[..n]);
    apply(&game, action, &practice).expect_err("the action is refused")
}

#[test]
fn following_the_guide_catches_the_launderer_on_day_3_and_every_run_scores_599() {
    let practice = practice();
    let game = play_on(&practice, &path());
    let debrief = build_debrief(&practice, &GameId::new("g1"), &game).unwrap();
    assert_eq!((debrief.outcome, debrief.last_day), (Outcome::Caught, 3));
    assert_eq!(score(&practice, &game).unwrap().total, 599);
}

#[test]
fn only_the_guides_decision_on_the_client_in_front_is_taken() {
    assert_eq!(refused(1, watch("A")), Rejected::OffGuide);
    assert_eq!(refused(1, report("A")), Rejected::OffGuide);
    // E is kept on day 1 and day 2, and reported on day 3.
    assert_eq!(refused(4, report("E")), Rejected::OffGuide);
    assert_eq!(refused(9, watch("E")), Rejected::OffGuide);
}

#[test]
fn practice_cant_be_given_up() {
    assert_eq!(refused(0, give_up()), Rejected::OffGuide);
    assert_eq!(refused(1, give_up()), Rejected::OffGuide);
}

#[test]
fn a_view_holds_the_steps_for_the_client_in_front_only() {
    // Before the day starts there's nobody to talk about, but it's still practice.
    assert_eq!(view_after(0).guide, Some(vec![]));
    assert_eq!(
        titles(&view_after(1)),
        [
            "One step at a time",
            "Start with the card",
            "Why did it alert?",
            "Close the bakery"
        ]
    );
    assert_eq!(titles(&view_after(2)), ["The travel agent"]);
    assert_eq!(titles(&view_after(4)), ["A new name"]);
    // E again, on day 2.
    assert_eq!(
        titles(&view_after(6)),
        ["Two more new names", "One on day 1", "Not yet"]
    );
    assert_eq!(view_after(path().len()).guide, Some(vec![]));
}

#[test]
fn a_ranked_view_has_no_guide() {
    for actions in [&[][..], &[start()]] {
        let view = view_on(prepared(), &play_on(prepared(), actions));
        assert_eq!(view.guide, None);
    }
}

#[test]
fn no_practice_view_leaks() {
    let practice = practice();
    let scanner = LeakScanner::new(practice.scenario());
    for n in 0..=path().len() {
        let game = play_on(&practice, &path()[..n]);
        let json = serde_json::to_string(&view_on(&practice, &game)).unwrap();
        let moment = Moment::of(&practice, &game);
        assert_eq!(scanner.scan(&json, &moment), vec![], "after {n} actions");
    }
}

#[test]
fn a_step_for_another_day_or_client_or_a_takeaway_is_a_leak() {
    let practice = practice();
    let scanner = LeakScanner::new(practice.scenario());
    let scan = |title: &str, after: usize| {
        let json = format!(r#"{{"title":"{title}"}}"#);
        let moment = Moment::of(&practice, &play_on(&practice, &path()[..after]));
        scanner.scan(&json, &moment)
    };
    let leak = |title: &str| vec![Leak::HiddenStep(title.into())];
    // A's step, with A and then D in front.
    assert_eq!(scan("Close the bakery", 1), vec![]);
    assert_eq!(scan("Close the bakery", 2), leak("Close the bakery"));
    // E's step for day 3, with E in front on days 1 and 3.
    let report = "Report the driving school";
    assert_eq!(scan(report, 4), leak(report));
    assert_eq!(scan(report, 9), vec![]);
    let takeaway = "What set off the alert?";
    assert_eq!(scan(takeaway, 9), leak(takeaway));
}

#[test]
fn the_debrief_ends_with_the_guides_takeaways() {
    let takeaways = |prepared: &game::Prepared| -> Vec<String> {
        let game = play_on(prepared, &path());
        let debrief = build_debrief(prepared, &GameId::new("g1"), &game).unwrap();
        debrief.takeaways.into_iter().map(|t| t.title).collect()
    };
    assert_eq!(
        takeaways(&practice()),
        ["What set off the alert?", "Have you seen it before?"]
    );
    assert!(!fixture().is_practice());
    assert_eq!(takeaways(prepared()), Vec::<String>::new());
}
