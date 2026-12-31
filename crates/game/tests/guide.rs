//! Guided practice: the fixture with `guide.json` as its guide. Its day 2 has 7 steps and closes A;
//! its day 3 has 4 steps, closes C and reports E, the launderer. `EXPECTED.md`, "Guided practice".

mod common;

use common::{fixture, practice};
use game::leak::{Leak, LeakScanner};
use game::view::{DebriefView, GameView, Grading};
use game::{
    Action, Decided, Decision, DecisionKind, Game, GameId, Outcome, Prepared, Rejected, apply,
    build_debrief, build_view, replay, score,
};
use scenario::ClientId;

const CLOSE_A: &str = "same flour mill, same cash amount daily, matches its card";
const CLOSE_C: &str = "sponsors and box renewals, money stayed in the club";
const REPORT_E: &str = "one-off senders, then the money sent abroad";

fn decision(client: &str, decision: DecisionKind, reason: &str) -> Decision {
    Decision {
        client: ClientId::new(client),
        decision,
        reason: reason.into(),
    }
}

fn close_a() -> Decision {
    decision("A", DecisionKind::Close, CLOSE_A)
}

fn close_c() -> Decision {
    decision("C", DecisionKind::Close, CLOSE_C)
}

fn report_e() -> Decision {
    decision("E", DecisionKind::Sar, REPORT_E)
}

fn end_day(decisions: &[Decision]) -> Action {
    Action::EndDay {
        decisions: decisions.to_vec(),
    }
}

fn played(actions: &[Action]) -> Game {
    replay(&practice(), actions).expect("the guide's own path is legal")
}

fn caught() -> Game {
    played(&[end_day(&[close_a()]), end_day(&[close_c(), report_e()])])
}

fn view(game: &Game) -> GameView {
    build_view(&Prepared::new(practice()), &GameId::new("g1"), 0, game)
}

fn titles(view: &GameView) -> Vec<&str> {
    let steps = view.guide.as_ref().expect("a practice game has a guide");
    steps.iter().map(|s| s.title.as_str()).collect()
}

#[test]
fn following_the_guide_catches_the_launderer_on_day_3() {
    let Game::Ended {
        outcome,
        last_day,
        decisions,
    } = caught()
    else {
        panic!("the guide ends the game");
    };
    assert_eq!((outcome, last_day), (Outcome::Caught, 3));
    assert_eq!(decisions.len(), 3);
}

#[test]
fn the_guides_decisions_are_taken_in_any_order() {
    let game = played(&[end_day(&[close_a()]), end_day(&[report_e(), close_c()])]);
    assert!(matches!(
        game,
        Game::Ended {
            outcome: Outcome::Caught,
            ..
        }
    ));
}

#[test]
fn practice_refuses_any_other_day() {
    let start = Game::start(&practice());
    let elsewhere = [
        vec![],
        vec![decision("A", DecisionKind::Close, "I like them.")],
        vec![decision("A", DecisionKind::Sar, CLOSE_A)],
        vec![close_c()],
        vec![report_e()],
        vec![close_a(), close_c()],
        vec![close_a(), close_a()],
    ];
    for batch in elsewhere {
        assert_eq!(
            apply(&start, end_day(&batch), &practice()),
            Err(Rejected::OffGuide),
            "{batch:?}"
        );
    }
    let day_3 = played(&[end_day(&[close_a()])]);
    assert_eq!(
        apply(&day_3, end_day(&[close_c(), close_c()]), &practice()),
        Err(Rejected::OffGuide)
    );
}

#[test]
fn practice_refuses_giving_up() {
    assert_eq!(
        apply(&Game::start(&practice()), Action::GiveUp {}, &practice()),
        Err(Rejected::OffGuide)
    );
}

#[test]
fn an_ended_practice_game_has_ended() {
    assert_eq!(
        apply(&caught(), end_day(&[]), &practice()),
        Err(Rejected::GameEnded)
    );
}

#[test]
fn a_view_holds_todays_steps_only() {
    let day_2 = view(&Game::start(&practice()));
    assert_eq!(titles(&day_2).len(), 7);
    assert_eq!(titles(&day_2)[0], "One step at a time");
    let json = serde_json::to_string(&day_2).unwrap();
    assert!(!json.contains("Report the driving school"), "a day 3 title");
    assert!(!json.contains("What set off the alert?"), "a takeaway");

    let day_3 = view(&played(&[end_day(&[close_a()])]));
    assert_eq!(
        titles(&day_3),
        [
            "Yesterday's burst is over",
            "Now the money leaves",
            "Strangers in, abroad out",
            "Report the driving school",
        ]
    );
}

#[test]
fn no_practice_view_leaks() {
    let scanner = LeakScanner::new(&practice());
    let day_3 = played(&[end_day(&[close_a()])]);
    for game in [Game::start(&practice()), day_3, caught()] {
        let json = serde_json::to_string(&view(&game)).unwrap();
        assert_eq!(scanner.scan(&json, (&game).into()), vec![]);
    }
}

#[test]
fn a_later_step_or_a_takeaway_is_a_leak() {
    let scanner = LeakScanner::new(&practice());
    let day_2 = (&Game::start(&practice())).into();
    let day_3 = (&played(&[end_day(&[close_a()])])).into();
    let step = r#"{"title":"Report the driving school"}"#;
    let leak = Leak::FutureStep("Report the driving school".into());
    assert_eq!(scanner.scan(step, day_2), vec![leak]);
    assert_eq!(scanner.scan(step, day_3), vec![]);
    let takeaway = r#"{"title":"What set off the alert?"}"#;
    let leak = Leak::FutureStep("What set off the alert?".into());
    assert_eq!(scanner.scan(takeaway, day_3), vec![leak]);
}

#[test]
fn an_ended_game_and_a_ranked_one_have_no_guide() {
    assert_eq!(view(&caught()).guide, None);
    let ranked = Prepared::new(fixture().clone());
    let start = Game::start(fixture());
    assert_eq!(
        build_view(&ranked, &GameId::new("g1"), 0, &start).guide,
        None
    );
}

fn debrief(prepared: &Prepared, game: &Game) -> DebriefView {
    build_debrief(prepared, &GameId::new("g1"), game, Grading::Pending).expect("it has ended")
}

#[test]
fn the_debrief_ends_with_the_guides_takeaways() {
    let practice = debrief(&Prepared::new(practice()), &caught());
    let titles: Vec<&str> = practice
        .takeaways
        .iter()
        .map(|t| t.title.as_str())
        .collect();
    assert_eq!(
        titles,
        ["What set off the alert?", "Have you seen it before?"]
    );
    let ranked = debrief(&Prepared::new(fixture().clone()), &caught());
    assert_eq!(ranked.takeaways, vec![]);
}

#[test]
fn every_run_scores_the_same() {
    // N = 3 (days 2 to 4). A closed on day 2: 3 + 3. C closed on day 3: 3 + 2. B and D open: 3
    // each. E caught: 2 × 3. Earned 23 of 30. First attempt, day 3 is the second bracket of six,
    // so its floor is 400, and ⌊99 × 23 ÷ 30⌋ = 75.
    let score = score(&practice(), &caught(), |_: &Decided| 1.0).unwrap();
    assert_eq!((score.earned, score.max, score.total), (23.0, 30.0, 475));
}
