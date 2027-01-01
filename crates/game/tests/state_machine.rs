//! The state machine on the fixture (DESIGN.md §6.1, §4). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "The queue" and "The state machine on the fixture":
//! *k* = 5, so the player decides on days 1 to 4, with two reports. The launderer is E, laundering
//! from day 1.

mod common;

use common::{
    close, edited, end_day, give_up, laundering_from_day_3, play, play_on, prepared, report, watch,
};
use game::{Action, DayDecision, Game, Outcome, Rejected, apply, replay};
use proptest::prelude::*;
use scenario::queue::{Decision, Turn};
use scenario::{ClientId, Day};

fn turn(day: Day, client: &str, decision: Decision) -> Turn {
    Turn {
        day,
        client: ClientId::new(client),
        decision,
    }
}

/// The outcome and last day of an ended game.
fn ending(game: &Game) -> (Outcome, Day) {
    match game {
        Game::Ended {
            outcome, last_day, ..
        } => (*outcome, *last_day),
        Game::Playing { .. } => panic!("still playing: {game:?}"),
    }
}

/// The day a game still playing is on.
fn day_of(game: &Game) -> Day {
    match game {
        Game::Playing { day, .. } => *day,
        Game::Ended { .. } => panic!("over: {game:?}"),
    }
}

/// A day with everyone kept: nobody decided on.
fn kept() -> Action {
    end_day(&[])
}

/// Day 1 with everyone but E kept.
fn day_1(on_e: DayDecision) -> Action {
    end_day(&[watch("A"), watch("D"), watch("B"), on_e])
}

// ── A day ───────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_new_game_is_on_day_1() {
    let game = Game::Playing {
        day: 1,
        turns: vec![],
    };
    assert_eq!(Game::start(prepared()), game);
    assert_eq!(play(&[]), game);
}

#[test]
fn a_days_decisions_are_recorded_and_the_next_day_comes() {
    let day_1 = end_day(&[close("A"), watch("D"), report("B"), watch("E")]);
    assert_eq!(
        play(&[day_1]),
        Game::Playing {
            day: 2,
            turns: vec![
                turn(1, "A", Decision::Close),
                turn(1, "D", Decision::Watch),
                turn(1, "B", Decision::Report),
                turn(1, "E", Decision::Watch),
            ],
        }
    );
}

#[test]
fn anyone_the_player_didnt_get_to_counts_as_kept() {
    assert_eq!(
        play(&[end_day(&[close("A"), close("D")])]),
        play(&[end_day(&[close("A"), close("D"), watch("B"), watch("E")])])
    );
}

#[test]
fn a_game_starts_on_the_first_day_with_someone_in_the_queue() {
    // Without day 1's alerts, C's on day 2 is the first.
    let quiet = edited(|s| s.alerts.retain(|a| a.updates[0].day > 1));
    assert_eq!(day_of(&Game::start(&quiet)), 2);
}

#[test]
fn days_with_nobody_in_the_queue_are_skipped() {
    // Without C's al_5, closing everyone on day 1, E included since the laundering starts on day 3,
    // leaves nobody until A, B and D's new alerts on day 3.
    let quiet = edited(|s| {
        s.alerts.retain(|a| a.id.as_str() != "al_5");
        s.answer.laundering_txns = laundering_from_day_3()
            .scenario()
            .answer
            .laundering_txns
            .clone();
    });
    let day_1 = end_day(&[close("A"), close("D"), close("B"), close("E")]);
    assert_eq!(day_of(&play_on(&quiet, &[day_1])), 3);
}

// ── Endings ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn reporting_the_launderer_while_laundering_catches_them_that_day() {
    assert_eq!(ending(&play(&[day_1(report("E"))])), (Outcome::Caught, 1));
    // The day goes on: C, behind E on day 2, still gets a decision.
    let day_2 = end_day(&[watch("A"), watch("D"), report("E"), close("C")]);
    let game = play(&[kept(), day_2]);
    assert_eq!(ending(&game), (Outcome::Caught, 2));
    let Game::Ended { turns, .. } = game else {
        unreachable!()
    };
    assert_eq!(turns.last(), Some(&turn(2, "C", Decision::Close)));
}

#[test]
fn a_report_on_the_last_day_still_catches_them() {
    let day_4 = end_day(&[watch("A"), watch("D"), report("E")]);
    let game = play(&[kept(), kept(), kept(), day_4]);
    assert_eq!(ending(&game), (Outcome::Caught, 4));
}

#[test]
fn a_second_report_catches_them_too() {
    let day_1 = end_day(&[report("A")]);
    let day_2 = end_day(&[watch("D"), report("E")]);
    assert_eq!(ending(&play(&[day_1, day_2])), (Outcome::Caught, 2));
}

#[test]
fn closing_the_launderer_while_laundering_ends_the_game_that_day() {
    let game = play(&[day_1(close("E"))]);
    assert_eq!(ending(&game), (Outcome::ClosedLaunderer, 1));
}

#[test]
fn a_second_wrong_report_ends_the_game_that_day() {
    let day_1 = end_day(&[report("A")]);
    assert_eq!(day_of(&play(std::slice::from_ref(&day_1))), 2);
    let day_2 = end_day(&[report("D")]);
    assert_eq!(ending(&play(&[day_1, day_2])), (Outcome::OutOfReports, 2));
}

#[test]
fn closing_the_launderer_is_the_ending_on_a_day_with_the_last_wrong_report_too() {
    let day_2 = end_day(&[report("D"), close("E")]);
    let game = play(&[end_day(&[report("A")]), day_2]);
    assert_eq!(ending(&game), (Outcome::ClosedLaunderer, 2));
}

#[test]
fn the_money_is_gone_after_the_last_day() {
    assert_eq!(day_of(&play(&[kept(), kept(), kept()])), 4);
    let game = play(&[kept(), kept(), kept(), kept()]);
    assert_eq!(ending(&game), (Outcome::MoneyGone, 4));
}

#[test]
fn a_wrong_first_report_on_the_last_day_lets_the_money_go() {
    let game = play(&[kept(), kept(), kept(), end_day(&[report("A")])]);
    assert_eq!(ending(&game), (Outcome::MoneyGone, 4));
}

#[test]
fn with_nobody_left_before_the_cash_out_the_money_is_gone() {
    // E closed before the laundering starts never comes back on the fixture, whose al_4 runs on:
    // lint refuses such a case. Day 4 has nobody, and the last day is still k − 1.
    let actions = [
        end_day(&[close("A"), close("D"), close("B"), close("E")]),
        end_day(&[close("C")]),
        end_day(&[close("A"), close("B"), close("D")]),
    ];
    let game = play_on(&laundering_from_day_3(), &actions);
    assert_eq!(ending(&game), (Outcome::MoneyGone, 4));
}

#[test]
fn giving_up_ends_the_game_on_that_day() {
    assert_eq!(ending(&play(&[give_up()])), (Outcome::GaveUp, 1));
    assert_eq!(ending(&play(&[kept(), give_up()])), (Outcome::GaveUp, 2));
}

// ── Before the laundering starts ────────────────────────────────────────────────────────────

#[test]
fn before_the_laundering_starts_the_launderer_is_like_anyone_else() {
    let case = laundering_from_day_3();
    assert_eq!(day_of(&play_on(&case, &[day_1(close("E"))])), 2);
    assert_eq!(day_of(&play_on(&case, &[day_1(report("E"))])), 2);
}

#[test]
fn an_early_report_on_the_launderer_uses_one_up() {
    let actions = [day_1(report("E")), end_day(&[report("A")])];
    let game = play_on(&laundering_from_day_3(), &actions);
    assert_eq!(ending(&game), (Outcome::OutOfReports, 2));
}

// ── Refusals ────────────────────────────────────────────────────────────────────────────────

/// Why `action` is refused after `before`.
fn refused(before: &[Action], action: Action) -> Rejected {
    apply(&play(before), action, prepared()).expect_err("the action is refused")
}

#[test]
fn decisions_follow_the_queue_from_its_start() {
    // D skipping A, A twice, C who hasn't come up, a Z who doesn't exist, and one too many.
    for decisions in [
        vec![close("D")],
        vec![close("A"), close("A")],
        vec![close("A"), close("C")],
        vec![close("Z")],
        vec![watch("A"), watch("D"), watch("B"), watch("E"), watch("C")],
    ] {
        assert_eq!(refused(&[], end_day(&decisions)), Rejected::OutOfOrder);
    }
}

#[test]
fn one_report_a_day() {
    let twice = end_day(&[report("A"), report("D")]);
    assert_eq!(refused(&[], twice), Rejected::AlreadyReported);
    // Not even when one is right.
    let one_right = end_day(&[report("A"), watch("D"), watch("B"), report("E")]);
    assert_eq!(refused(&[], one_right), Rejected::AlreadyReported);
}

#[test]
fn an_ended_game_takes_nothing_more() {
    for action in [kept(), give_up()] {
        assert_eq!(refused(&[give_up()], action), Rejected::GameEnded);
    }
}

#[test]
fn replay_stops_at_the_first_refused_action() {
    let actions = [end_day(&[close("B")]), give_up()];
    assert_eq!(replay(prepared(), &actions), Err(Rejected::OutOfOrder));
}

// ── Any play ────────────────────────────────────────────────────────────────────────────────

fn any_decision() -> impl Strategy<Value = Decision> {
    prop_oneof![
        Just(Decision::Watch),
        Just(Decision::Close),
        Just(Decision::Report),
    ]
}

proptest! {
    /// Whatever the decisions, a game with at most one report a day ends by day 4, with two in all
    /// at most, and its actions replay to the same state.
    #[test]
    fn any_play_ends_by_the_last_day(decisions in prop::collection::vec(any_decision(), 20)) {
        let mut game = Game::start(prepared());
        let mut actions = Vec::new();
        let mut decisions = decisions.into_iter();
        while let Game::Playing { .. } = game {
            // A day each, or it would never end.
            prop_assert!(actions.len() < 4, "still playing after {actions:?}");
            let view = common::view_on(prepared(), &game);
            let mut today: Vec<DayDecision> = Vec::new();
            for queued in &view.queue {
                let reported = today.iter().any(|d| d.decision == Decision::Report);
                let wanted = decisions.next().unwrap_or(Decision::Watch);
                let client = queued.client.id.as_str();
                today.push(match wanted {
                    Decision::Report if !reported => report(client),
                    Decision::Close => close(client),
                    Decision::Report | Decision::Watch => watch(client),
                });
            }
            let action = end_day(&today);
            game = apply(&game, action.clone(), prepared()).unwrap();
            actions.push(action);
        }
        prop_assert_eq!(&play(&actions), &game);
        let Game::Ended { turns, last_day, .. } = game else { unreachable!() };
        prop_assert!(last_day <= 4);
        let reports = turns.iter().filter(|t| t.decision == Decision::Report).count();
        prop_assert!(reports <= 2);
    }
}
