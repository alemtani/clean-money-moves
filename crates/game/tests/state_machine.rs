//! The state machine on the fixture (DESIGN.md §6.1). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "The state machine on the fixture": *k* = 5, so the
//! game opens at the end of day 2 and the player decides on days 2–4, with two SARs, and the
//! launderer is E.

mod common;

use common::fixture;
use game::{Action, Game, Outcome, Rejected, Sar, SarResult, apply, replay};
use proptest::prelude::*;
use scenario::{ClientId, Day};

fn end_day() -> Action {
    Action::EndDay {}
}

fn give_up() -> Action {
    Action::GiveUp {}
}

fn sar(client: &str) -> Action {
    Action::FileSar {
        client: ClientId::new(client),
        reason: None,
    }
}

fn filed(day: Day, client: &str, result: SarResult) -> Sar {
    Sar {
        day,
        client: ClientId::new(client),
        reason: None,
        result,
    }
}

/// Replays `actions`, every one of which must be accepted.
fn play(actions: &[Action]) -> Game {
    replay(fixture(), actions).expect("every action is legal")
}

fn playing(day: Day, sars: Vec<Sar>) -> Game {
    Game::Playing { day, sars }
}

fn ended(outcome: Outcome, sars: Vec<Sar>, last_day: Day) -> Game {
    Game::Ended {
        outcome,
        sars,
        last_day,
    }
}

const CLIENTS: [&str; 5] = ["A", "B", "C", "D", "E"];

// ── Opening on day 2 ────────────────────────────────────────────────────────────────────────

#[test]
fn a_new_game_opens_on_day_2_with_no_sars_at_version_0() {
    let game = Game::start();
    assert_eq!(game, playing(2, vec![]));
    assert_eq!(game.version(), 0);
    assert_eq!(play(&[]), game);
}

#[test]
fn on_day_2_a_sar_can_be_filed_on_any_client() {
    for client in CLIENTS {
        assert!(
            apply(&Game::start(), sar(client), fixture()).is_ok(),
            "SAR on {client} on day 2"
        );
    }
}

#[test]
fn day_2_allows_end_day_and_give_up() {
    assert_eq!(
        apply(&Game::start(), end_day(), fixture()),
        Ok(playing(3, vec![]))
    );
    assert_eq!(
        apply(&Game::start(), give_up(), fixture()),
        Ok(ended(Outcome::GaveUp, vec![], 2))
    );
}

// ── Caught ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_sar_on_e_at_the_end_of_day_2_catches_them() {
    assert_eq!(
        play(&[sar("E")]),
        ended(
            Outcome::Caught,
            vec![filed(2, "E", SarResult::Launderer)],
            2
        )
    );
}

#[test]
fn a_sar_on_e_at_the_end_of_day_3_catches_them() {
    assert_eq!(
        play(&[end_day(), sar("E")]),
        ended(
            Outcome::Caught,
            vec![filed(3, "E", SarResult::Launderer)],
            3
        )
    );
}

#[test]
fn a_sar_on_e_at_the_end_of_day_4_the_last_day_catches_them() {
    assert_eq!(
        play(&[end_day(), end_day(), sar("E")]),
        ended(
            Outcome::Caught,
            vec![filed(4, "E", SarResult::Launderer)],
            4
        )
    );
}

#[test]
fn the_sar_keeps_its_reason() {
    let with_reason = Action::FileSar {
        client: ClientId::new("E"),
        reason: Some("strangers paying in once".into()),
    };
    let Game::Ended { sars, .. } = play(&[with_reason]) else {
        panic!("a SAR on E ends the game");
    };
    assert_eq!(sars[0].reason.as_deref(), Some("strangers paying in once"));
}

// ── A wrong SAR on C at the end of day 2 ────────────────────────────────────────────────────

fn after_wrong_sar_on_c() -> Game {
    play(&[sar("C")])
}

#[test]
fn a_wrong_sar_on_c_moves_to_day_3_with_c_innocent() {
    // One SAR filed of two: one left. The banner is the last SAR's result.
    assert_eq!(
        after_wrong_sar_on_c(),
        playing(3, vec![filed(2, "C", SarResult::Innocent)])
    );
}

#[test]
fn after_c_is_cleared_the_candidates_are_a_b_d_e() {
    let game = after_wrong_sar_on_c();
    assert_eq!(
        apply(&game, sar("C"), fixture()),
        Err(Rejected::ClientCleared(ClientId::new("C")))
    );
    for client in ["A", "B", "D", "E"] {
        assert!(
            apply(&game, sar(client), fixture()).is_ok(),
            "{client} is a candidate"
        );
    }
}

#[test]
fn then_a_sar_on_a_runs_out_of_sars() {
    assert_eq!(
        apply(&after_wrong_sar_on_c(), sar("A"), fixture()),
        Ok(ended(
            Outcome::OutOfSars,
            vec![
                filed(2, "C", SarResult::Innocent),
                filed(3, "A", SarResult::Innocent)
            ],
            3
        ))
    );
}

#[test]
fn then_a_sar_on_e_catches_them() {
    assert_eq!(
        apply(&after_wrong_sar_on_c(), sar("E"), fixture()),
        Ok(ended(
            Outcome::Caught,
            vec![
                filed(2, "C", SarResult::Innocent),
                filed(3, "E", SarResult::Launderer)
            ],
            3
        ))
    );
}

#[test]
fn then_ending_days_3_and_4_lets_the_money_go() {
    let day_4 = apply(&after_wrong_sar_on_c(), end_day(), fixture()).unwrap();
    assert_eq!(day_4, playing(4, vec![filed(2, "C", SarResult::Innocent)]));
    assert_eq!(
        apply(&day_4, end_day(), fixture()),
        Ok(ended(
            Outcome::MoneyGone,
            vec![filed(2, "C", SarResult::Innocent)],
            4
        ))
    );
}

// ── Money gone ──────────────────────────────────────────────────────────────────────────────

#[test]
fn a_wrong_first_sar_on_day_4_lets_the_money_go_with_no_extra_day() {
    assert_eq!(
        play(&[end_day(), end_day(), sar("D")]),
        ended(
            Outcome::MoneyGone,
            vec![filed(4, "D", SarResult::Innocent)],
            4
        )
    );
}

#[test]
fn ending_days_2_3_and_4_with_no_sar_lets_the_money_go() {
    assert_eq!(play(&[end_day()]), playing(3, vec![]));
    assert_eq!(play(&[end_day(), end_day()]), playing(4, vec![]));
    assert_eq!(
        play(&[end_day(), end_day(), end_day()]),
        ended(Outcome::MoneyGone, vec![], 4)
    );
}

// ── Give up ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn giving_up_ends_the_game_on_that_day() {
    assert_eq!(play(&[give_up()]), ended(Outcome::GaveUp, vec![], 2));
    assert_eq!(
        play(&[end_day(), give_up()]),
        ended(Outcome::GaveUp, vec![], 3)
    );
    assert_eq!(
        play(&[end_day(), end_day(), give_up()]),
        ended(Outcome::GaveUp, vec![], 4)
    );
    assert_eq!(
        play(&[sar("C"), give_up()]),
        ended(Outcome::GaveUp, vec![filed(2, "C", SarResult::Innocent)], 3)
    );
}

// ── Rejected ────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_sar_on_an_unknown_client_is_rejected() {
    assert_eq!(
        apply(&Game::start(), sar("Z"), fixture()),
        Err(Rejected::UnknownClient(ClientId::new("Z")))
    );
}

#[test]
fn any_action_after_the_end_is_rejected() {
    let endings = [
        play(&[sar("E")]),
        play(&[sar("C"), sar("A")]),
        play(&[end_day(), end_day(), end_day()]),
        play(&[give_up()]),
    ];
    for game in endings {
        for action in [end_day(), give_up(), sar("E"), sar("B"), sar("Z")] {
            assert_eq!(
                apply(&game, action.clone(), fixture()),
                Err(Rejected::GameEnded),
                "{action:?} on {game:?}"
            );
        }
    }
}

#[test]
fn replay_stops_at_the_first_rejected_action() {
    assert_eq!(
        replay(fixture(), &[end_day(), sar("Z"), end_day()]),
        Err(Rejected::UnknownClient(ClientId::new("Z")))
    );
    assert_eq!(
        replay(fixture(), &[give_up(), end_day()]),
        Err(Rejected::GameEnded)
    );
}

// ── Versions ────────────────────────────────────────────────────────────────────────────────

#[test]
fn each_applied_action_adds_1_to_the_version() {
    // EXPECTED.md: a new game is version 0 on day 2; each applied action adds 1.
    let cases: [(&[Action], u32); 9] = [
        (&[end_day()], 1),
        (&[give_up()], 1),
        (&[sar("E")], 1),
        (&[end_day(), give_up()], 2),
        (&[end_day(), sar("E")], 2),
        (&[sar("C")], 1),
        (&[sar("C"), sar("A")], 2),
        (&[sar("C"), give_up()], 2),
        (&[end_day(), end_day(), end_day()], 3),
    ];
    for (actions, version) in cases {
        assert_eq!(play(actions).version(), version, "{actions:?}");
    }
}

// ── Properties ──────────────────────────────────────────────────────────────────────────────

/// Any action, legal or not: every client, an unknown one, with and without a reason.
fn any_action() -> impl Strategy<Value = Action> {
    let client = prop::sample::select(vec!["A", "B", "C", "D", "E", "Z"]);
    let reason = prop::option::of("[a-z ]{0,12}");
    prop_oneof![
        3 => Just(Action::EndDay {}),
        1 => Just(Action::GiveUp {}),
        3 => (client, reason).prop_map(|(c, reason)| Action::FileSar {
            client: ClientId::new(c),
            reason,
        }),
    ]
}

/// Applies `actions` one by one as the server does, keeping the accepted ones.
fn apply_all(actions: &[Action]) -> (Game, Vec<Action>) {
    let mut game = Game::start();
    let mut accepted = Vec::new();
    for action in actions {
        if let Ok(next) = apply(&game, action.clone(), fixture()) {
            game = next;
            accepted.push(action.clone());
        }
    }
    (game, accepted)
}

proptest! {
    #[test]
    fn replaying_the_accepted_actions_gives_the_same_state(
        actions in prop::collection::vec(any_action(), 0..12)
    ) {
        let (game, accepted) = apply_all(&actions);
        prop_assert_eq!(replay(fixture(), &accepted), Ok(game));
    }

    #[test]
    fn an_ended_game_stays_ended(
        actions in prop::collection::vec(any_action(), 0..12),
        more in any_action(),
    ) {
        let (game, _) = apply_all(&actions);
        if matches!(game, Game::Ended { .. }) {
            prop_assert_eq!(apply(&game, more, fixture()), Err(Rejected::GameEnded));
        }
    }

    #[test]
    fn the_version_is_the_number_of_actions_applied(
        actions in prop::collection::vec(any_action(), 0..12)
    ) {
        let (game, accepted) = apply_all(&actions);
        prop_assert_eq!(game.version() as usize, accepted.len());
    }
}
