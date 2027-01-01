//! The state machine on the fixture (DESIGN.md §6.1, §4). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "The queue" and "The state machine on the fixture":
//! *k* = 5, so the player decides on days 1 to 4, with two reports. The launderer is E, laundering
//! from day 1.

mod common;

use common::{
    close, days, edited, give_up, laundering_from_day_3, play, play_on, prepared, report, start,
    watch,
};
use game::{Action, Game, Outcome, Rejected, apply, replay};
use proptest::prelude::*;
use scenario::queue::{Decision, Turn};
use scenario::{ClientId, Day};

/// The decisions among `actions`, one day after the other, as the game records them.
fn turns<const N: usize>(days: [(Day, &[Action]); N]) -> Vec<Turn> {
    let of_day = |(day, actions): (Day, &[Action])| {
        let turn = move |action: &Action| match action {
            Action::Decide { client, decision } => Some(Turn {
                day,
                client: client.clone(),
                decision: *decision,
            }),
            _ => None,
        };
        actions.iter().filter_map(turn).collect::<Vec<_>>()
    };
    days.into_iter().flat_map(of_day).collect()
}

fn ended(outcome: Outcome, last_day: Day, turns: Vec<Turn>) -> Game {
    Game::Ended {
        outcome,
        turns,
        last_day,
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

/// Where a game still playing stands.
fn playing(game: &Game) -> (Day, bool) {
    match game {
        Game::Playing { day, started, .. } => (*day, *started),
        Game::Ended { .. } => panic!("over: {game:?}"),
    }
}

/// Day 1 with everyone kept.
fn day_1_kept() -> [Action; 5] {
    [start(), watch("A"), watch("D"), watch("B"), watch("E")]
}

// ── A day ───────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_new_game_waits_for_the_player_to_start_day_1() {
    let game = Game::Playing {
        day: 1,
        started: false,
        turns: vec![],
    };
    assert_eq!(Game::start(prepared()), game);
    assert_eq!(play(&[]), game);
    let started = Game::Playing {
        day: 1,
        started: true,
        turns: vec![],
    };
    assert_eq!(play(&[start()]), started);
}

#[test]
fn each_decision_is_recorded_and_the_day_goes_on_to_the_next_client() {
    let day = [start(), close("A"), watch("D")];
    assert_eq!(
        play(&day),
        Game::Playing {
            day: 1,
            started: true,
            turns: turns([(1, &day)]),
        }
    );
}

#[test]
fn the_day_ends_once_everyone_in_the_queue_is_decided() {
    let day = day_1_kept();
    assert_eq!(
        play(&day),
        Game::Playing {
            day: 2,
            started: false,
            turns: turns([(1, &day)]),
        }
    );
}

#[test]
fn a_game_starts_on_the_first_day_with_someone_in_the_queue() {
    // Without day 1's alerts, C's on day 2 is the first.
    let quiet = edited(|s| s.alerts.retain(|a| a.updates[0].day > 1));
    assert_eq!(playing(&Game::start(&quiet)), (2, false));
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
    let day_1 = [start(), close("A"), close("D"), close("B"), close("E")];
    assert_eq!(playing(&play_on(&quiet, &day_1)), (3, false));
}

// ── Endings ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn reporting_the_launderer_while_laundering_catches_them_at_once() {
    // E is last on day 1, third on days 2, 3 and 4.
    let day_1 = [start(), watch("A"), watch("D"), watch("B"), report("E")];
    assert_eq!(
        play(&day_1),
        ended(Outcome::Caught, 1, turns([(1, &day_1)]))
    );
    let kept = day_1_kept();
    let day_2 = [start(), watch("A"), watch("D"), report("E")];
    assert_eq!(
        play(&days([&kept, &day_2])),
        ended(Outcome::Caught, 2, turns([(1, &kept), (2, &day_2)]))
    );
}

#[test]
fn a_report_on_the_last_day_still_catches_them() {
    let actions = days([
        &day_1_kept(),
        &[start(), watch("A"), watch("D"), watch("E"), watch("C")],
        &[start(), watch("A"), watch("D"), watch("E"), watch("B")],
        &[start(), watch("A"), watch("D"), report("E")],
    ]);
    assert_eq!(ending(&play(&actions)), (Outcome::Caught, 4));
}

#[test]
fn closing_the_launderer_while_laundering_ends_the_game_at_once() {
    let day_1 = [start(), close("A"), close("D"), close("B"), close("E")];
    assert_eq!(
        play(&day_1),
        ended(Outcome::ClosedLaunderer, 1, turns([(1, &day_1)]))
    );
}

#[test]
fn a_second_wrong_report_ends_the_game_at_once() {
    let day_1 = [start(), report("A"), watch("D"), watch("B"), watch("E")];
    assert_eq!(playing(&play(&day_1)), (2, false));
    let day_2 = [start(), report("D")];
    assert_eq!(
        play(&days([&day_1, &day_2])),
        ended(Outcome::OutOfReports, 2, turns([(1, &day_1), (2, &day_2)]))
    );
}

#[test]
fn the_money_is_gone_after_the_last_day() {
    let actions = days([
        &day_1_kept(),
        &[start(), watch("A"), watch("D"), watch("E"), watch("C")],
        &[start(), watch("A"), watch("D"), watch("E"), watch("B")],
        &[start(), watch("A"), watch("D")],
    ]);
    assert_eq!(playing(&play(&actions)), (4, true));
    let last = days([&actions, &[watch("E")]]);
    assert_eq!(ending(&play(&last)), (Outcome::MoneyGone, 4));
}

#[test]
fn a_wrong_first_report_on_the_last_day_lets_the_money_go() {
    let actions = days([
        &day_1_kept(),
        &[start(), watch("A"), watch("D"), watch("E"), watch("C")],
        &[start(), watch("A"), watch("D"), watch("E"), watch("B")],
        &[start(), report("A"), watch("D"), watch("E")],
    ]);
    assert_eq!(ending(&play(&actions)), (Outcome::MoneyGone, 4));
}

#[test]
fn with_nobody_left_before_the_cash_out_the_money_is_gone() {
    // E closed before the laundering starts never comes back on the fixture, whose al_4 runs on:
    // lint refuses such a case. Day 4 has nobody, and the last day is still k − 1.
    let actions = days([
        &[start(), close("A"), close("D"), close("B"), close("E")],
        &[start(), close("C")],
        &[start(), close("A"), close("B"), close("D")],
    ]);
    let game = play_on(&laundering_from_day_3(), &actions);
    assert_eq!(ending(&game), (Outcome::MoneyGone, 4));
}

#[test]
fn giving_up_ends_the_game_on_that_day_started_or_not() {
    assert_eq!(play(&[give_up()]), ended(Outcome::GaveUp, 1, vec![]));
    let actions = days([&day_1_kept(), &[start(), watch("A"), give_up()]]);
    assert_eq!(ending(&play(&actions)), (Outcome::GaveUp, 2));
}

// ── Before the laundering starts ────────────────────────────────────────────────────────────

#[test]
fn before_the_laundering_starts_the_launderer_is_like_anyone_else() {
    let case = laundering_from_day_3();
    let until_e = [start(), watch("A"), watch("D"), watch("B")];
    let closed = play_on(&case, &days([&until_e, &[close("E")]]));
    assert_eq!(playing(&closed), (2, false));
    let reported = play_on(&case, &days([&until_e, &[report("E")]]));
    assert_eq!(playing(&reported), (2, false));
}

#[test]
fn an_early_report_on_the_launderer_uses_one_up() {
    let actions = days([
        &[start(), watch("A"), watch("D"), watch("B"), report("E")],
        &[start(), report("A")],
    ]);
    let game = play_on(&laundering_from_day_3(), &actions);
    assert_eq!(ending(&game), (Outcome::OutOfReports, 2));
}

// ── Refusals ────────────────────────────────────────────────────────────────────────────────

/// Why `action` is refused after `before`.
fn refused(before: &[Action], action: Action) -> Rejected {
    apply(&play(before), action, prepared()).expect_err("the action is refused")
}

#[test]
fn nobody_is_decided_before_the_day_starts() {
    assert_eq!(refused(&[], watch("A")), Rejected::NotStarted);
    assert_eq!(refused(&day_1_kept(), watch("A")), Rejected::NotStarted);
}

#[test]
fn a_day_starts_once() {
    assert_eq!(refused(&[start()], start()), Rejected::AlreadyStarted);
}

#[test]
fn only_the_client_in_front_is_decided() {
    // D is next, A is done for the day, C hasn't come up, and there's no Z.
    for (before, client) in [
        (vec![start()], "D"),
        (vec![start(), watch("A")], "A"),
        (vec![start()], "C"),
        (vec![start()], "Z"),
    ] {
        assert_eq!(
            refused(&before, close(client)),
            Rejected::NotInFront(ClientId::new(client))
        );
    }
}

#[test]
fn one_report_a_day() {
    let before = [start(), report("A")];
    assert_eq!(refused(&before, report("D")), Rejected::AlreadyReported);
    // Anything else is fine, and so is a report the next day.
    play(&days([&before, &[close("D"), watch("B"), watch("E")]]));
}

#[test]
fn an_ended_game_takes_nothing_more() {
    for action in [start(), watch("A"), give_up()] {
        assert_eq!(refused(&[give_up()], action), Rejected::GameEnded);
    }
}

#[test]
fn replay_stops_at_the_first_refused_action() {
    let actions = [start(), close("B"), give_up()];
    assert_eq!(
        replay(prepared(), &actions),
        Err(Rejected::NotInFront(ClientId::new("B")))
    );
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
    /// Whatever the decisions, a game where each is made on the client in front ends by day 4,
    /// with at most one report a day and two in all, and its actions replay to the same state.
    #[test]
    fn any_play_ends_by_the_last_day(decisions in prop::collection::vec(any_decision(), 20)) {
        let mut game = Game::start(prepared());
        let mut actions = Vec::new();
        let mut decisions = decisions.into_iter();
        while let Game::Playing { started, .. } = game {
            let action = if started {
                let client = common::view_on(prepared(), &game).client.expect("someone is in front").id;
                let wanted = decisions.next().unwrap_or(Decision::Watch);
                let wanted = Action::Decide { client: client.clone(), decision: wanted };
                match apply(&game, wanted.clone(), prepared()) {
                    Ok(_) => wanted,
                    Err(refusal) => {
                        prop_assert_eq!(refusal, Rejected::AlreadyReported);
                        watch(client.as_str())
                    }
                }
            } else {
                start()
            };
            game = apply(&game, action.clone(), prepared()).unwrap();
            actions.push(action);
        }
        prop_assert_eq!(&play(&actions), &game);
        let Game::Ended { turns, last_day, .. } = game else { unreachable!() };
        prop_assert!(last_day <= 4);
        let reports: Vec<Day> = turns
            .iter()
            .filter(|t| t.decision == Decision::Report)
            .map(|t| t.day)
            .collect();
        prop_assert!(reports.len() <= 2);
        prop_assert!(reports.windows(2).all(|d| d[0] < d[1]));
    }
}
