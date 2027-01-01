//! Guided practice (DESIGN.md §6.10) on the fixture, with `guide.json` as its guide. It closes A, D
//! and B and keeps E on day 1, keeps E and closes C on day 2, and on day 3 reports E and closes A, B
//! and D. Expected values are from EXPECTED.md, "Guided practice".

mod common;

use common::{
    close, end_day, fixture, give_up, play_on, practice, prepared, report, view_on, watch,
};
use game::leak::{Leak, LeakScanner, Moment};
use game::view::GameView;
use game::{Action, GameId, Outcome, Rejected, apply, build_debrief, score};

/// The guide's whole path.
fn path() -> [Action; 3] {
    [
        end_day(&[close("A"), close("D"), close("B"), watch("E")]),
        end_day(&[watch("E"), close("C")]),
        end_day(&[report("E"), close("A"), close("B"), close("D")]),
    ]
}

/// The view after the path's first `n` days.
fn view_after(n: usize) -> GameView {
    let practice = practice();
    view_on(&practice, &play_on(&practice, &path()[..n]))
}

/// Each step's client and title.
fn steps(view: &GameView) -> Vec<(&str, &str)> {
    let steps = view.guide.as_deref().unwrap_or_default();
    let named = steps.iter().map(|s| (s.client.as_str(), s.title.as_str()));
    named.collect()
}

/// Why `action` is refused after the path's first `n` days.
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
fn only_the_guides_decisions_are_taken() {
    let day_1 = |on_a, on_e| end_day(&[on_a, close("D"), close("B"), on_e]);
    assert_eq!(
        refused(0, day_1(watch("A"), watch("E"))),
        Rejected::OffGuide
    );
    assert_eq!(
        refused(0, day_1(close("A"), report("E"))),
        Rejected::OffGuide
    );
    // E is kept on day 1 and day 2, and reported on day 3.
    let day_3 = end_day(&[watch("E"), close("A"), close("B"), close("D")]);
    assert_eq!(refused(2, day_3), Rejected::OffGuide);
}

#[test]
fn practice_takes_whole_days_only() {
    // It has no clock, so nobody is left undecided.
    assert_eq!(refused(0, end_day(&[close("A")])), Rejected::OffGuide);
}

#[test]
fn practice_cant_be_given_up() {
    assert_eq!(refused(0, give_up()), Rejected::OffGuide);
}

#[test]
fn a_view_holds_the_days_steps_only() {
    assert_eq!(
        steps(&view_after(0)),
        [
            ("A", "One step at a time"),
            ("A", "Start with the card"),
            ("A", "Why did it alert?"),
            ("A", "Close the bakery"),
            ("D", "The travel agent"),
            ("B", "One big payment in"),
            ("E", "A new name"),
        ]
    );
    assert_eq!(
        steps(&view_after(1)),
        [
            ("E", "Two more new names"),
            ("E", "One on day 1"),
            ("E", "Not yet"),
            ("C", "Four sponsors"),
        ]
    );
    // Over, and still practice.
    assert_eq!(view_after(3).guide, Some(vec![]));
}

#[test]
fn a_ranked_view_has_no_guide() {
    for actions in [&[][..], &[give_up()]] {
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
        assert_eq!(scanner.scan(&json, &moment), vec![], "after {n} days");
    }
}

#[test]
fn a_step_for_a_later_day_or_a_client_not_waiting_or_a_takeaway_is_a_leak() {
    let practice = practice();
    let scanner = LeakScanner::new(practice.scenario());
    let scan = |title: &str, after: usize| {
        let json = format!(r#"{{"title":"{title}"}}"#);
        let moment = Moment::of(&practice, &play_on(&practice, &path()[..after]));
        scanner.scan(&json, &moment)
    };
    let leak = |title: &str| vec![Leak::HiddenStep(title.into())];
    // A, closed on day 1, isn't in day 2's queue.
    assert_eq!(scan("Close the bakery", 0), vec![]);
    assert_eq!(scan("Close the bakery", 1), leak("Close the bakery"));
    // E is in every day's.
    let report = "Report the driving school";
    assert_eq!(scan(report, 1), leak(report));
    assert_eq!(scan(report, 2), vec![]);
    let takeaway = "What set off the alert?";
    assert_eq!(scan(takeaway, 2), leak(takeaway));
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
