//! The state machine on the fixture (DESIGN.md §6.1, §4). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "The state machine on the fixture": *k* = 5, so the
//! game opens at the end of day 2 and the player decides on days 2–4, with two SARs, and the
//! launderer is E.

mod common;

use common::{fixture, opening_on_day_3};
use game::{Action, Decided, Decision, DecisionKind, Game, Outcome, Rejected, apply, replay};
use proptest::prelude::*;
use scenario::{ClientId, Day};

fn close(client: &str) -> Decision {
    Decision {
        client: ClientId::new(client),
        decision: DecisionKind::Close,
        reason: format!("close {client}"),
    }
}

fn sar(client: &str) -> Decision {
    Decision {
        client: ClientId::new(client),
        decision: DecisionKind::Sar,
        reason: format!("sar {client}"),
    }
}

fn end_day(decisions: &[Decision]) -> Action {
    Action::EndDay {
        decisions: decisions.to_vec(),
    }
}

/// End the day with every client on EDD.
fn edd() -> Action {
    end_day(&[])
}

fn give_up() -> Action {
    Action::GiveUp {}
}

/// `decision`, as recorded at the end of `day`.
fn on(day: Day, decision: &Decision) -> Decided {
    Decided {
        day,
        client: decision.client.clone(),
        kind: decision.decision,
        reason: decision.reason.clone(),
    }
}

/// Replays `actions`, every one of which must be accepted.
fn play(actions: &[Action]) -> Game {
    replay(fixture(), actions).expect("every action is legal")
}

fn playing(day: Day, decisions: Vec<Decided>) -> Game {
    Game::Playing { day, decisions }
}

fn ended(outcome: Outcome, decisions: Vec<Decided>, last_day: Day) -> Game {
    Game::Ended {
        outcome,
        decisions,
        last_day,
    }
}

const CLIENTS: [&str; 5] = ["A", "B", "C", "D", "E"];

// ── Opening on day 2 ────────────────────────────────────────────────────────────────────────

#[test]
fn a_new_game_opens_on_day_2_with_no_decisions_at_version_0() {
    let game = Game::start(fixture());
    assert_eq!(game, playing(2, vec![]));
    assert_eq!(game.version(fixture()), 0);
    assert_eq!(game.sars_left(fixture()), 2);
    assert_eq!(play(&[]), game);
}

#[test]
fn on_day_2_any_client_can_be_closed_or_get_a_sar() {
    for client in CLIENTS {
        for decision in [close(client), sar(client)] {
            assert!(
                apply(
                    &Game::start(fixture()),
                    end_day(std::slice::from_ref(&decision)),
                    fixture()
                )
                .is_ok(),
                "{decision:?} on day 2"
            );
        }
    }
}

#[test]
fn day_2_ends_with_everyone_on_edd_or_with_giving_up() {
    assert_eq!(
        apply(&Game::start(fixture()), edd(), fixture()),
        Ok(playing(3, vec![]))
    );
    assert_eq!(
        apply(&Game::start(fixture()), give_up(), fixture()),
        Ok(ended(Outcome::GaveUp, vec![], 2))
    );
}

// ── A close on the launderer: nothing until the end ─────────────────────────────────────────

#[test]
fn closing_e_plays_on_like_any_close() {
    // A close reveals nothing: the game moves to the next day as after closing anyone else.
    assert_eq!(
        play(&[end_day(&[close("E")])]),
        playing(3, vec![on(2, &close("E"))])
    );
    assert_eq!(
        play(&[end_day(&[sar("C"), close("E")])]),
        playing(3, vec![on(2, &sar("C")), on(2, &close("E"))])
    );
}

#[test]
fn after_closing_e_the_last_day_ends_as_closed_the_launderer() {
    // Not money gone: the launderer was closed, and the verdict says so.
    assert_eq!(
        play(&[end_day(&[close("E")]), edd(), edd()]),
        ended(Outcome::ClosedLaunderer, vec![on(2, &close("E"))], 4)
    );
}

#[test]
fn after_closing_e_running_out_of_sars_ends_as_closed_the_launderer() {
    assert_eq!(
        play(&[end_day(&[sar("C"), close("E")]), end_day(&[sar("A")])]),
        ended(
            Outcome::ClosedLaunderer,
            vec![on(2, &sar("C")), on(2, &close("E")), on(3, &sar("A"))],
            3
        )
    );
}

#[test]
fn after_closing_e_giving_up_is_still_giving_up() {
    // The verdict says what the player chose to do.
    assert_eq!(
        play(&[end_day(&[close("E")]), give_up()]),
        ended(Outcome::GaveUp, vec![on(2, &close("E"))], 3)
    );
}

#[test]
fn the_game_ends_once_no_client_is_open() {
    // Only a SAR can resolve the last open client, since a day can't close them all: here C,
    // innocent, the day after A, B, D and E were closed.
    let four = [close("A"), close("B"), close("D"), close("E")];
    let mut decided: Vec<Decided> = four.iter().map(|d| on(2, d)).collect();
    assert_eq!(play(&[end_day(&four)]), playing(3, decided.clone()));
    decided.push(on(3, &sar("C")));
    assert_eq!(
        play(&[end_day(&four), end_day(&[sar("C")])]),
        ended(Outcome::ClosedLaunderer, decided, 3)
    );
}

// ── Row 2: a SAR on the launderer ───────────────────────────────────────────────────────────

#[test]
fn a_sar_on_e_at_the_end_of_day_2_3_or_4_catches_them() {
    assert_eq!(
        play(&[end_day(&[sar("E")])]),
        ended(Outcome::Caught, vec![on(2, &sar("E"))], 2)
    );
    assert_eq!(
        play(&[edd(), end_day(&[sar("E")])]),
        ended(Outcome::Caught, vec![on(3, &sar("E"))], 3)
    );
    // Day 4 is the last day of play: the SAR lands before the cash-out on day 5.
    assert_eq!(
        play(&[edd(), edd(), end_day(&[sar("E")])]),
        ended(Outcome::Caught, vec![on(4, &sar("E"))], 4)
    );
}

#[test]
fn a_sar_on_e_with_closes_on_others_catches_them_and_keeps_the_closes() {
    let batch = [close("A"), sar("E"), close("D")];
    assert_eq!(
        play(&[end_day(&batch)]),
        ended(
            Outcome::Caught,
            vec![on(2, &close("A")), on(2, &sar("E")), on(2, &close("D"))],
            2
        )
    );
}

#[test]
fn the_decision_keeps_its_reason() {
    let reasoned = Decision {
        reason: "strangers paying in once".into(),
        ..sar("E")
    };
    let Game::Ended { decisions, .. } = play(&[end_day(&[reasoned])]) else {
        panic!("a SAR on E ends the game");
    };
    assert_eq!(decisions[0].reason, "strangers paying in once");
}

// ── Row 3: the second SAR on an innocent client ─────────────────────────────────────────────

fn after_wrong_sar_on_c() -> Game {
    play(&[end_day(&[sar("C")])])
}

#[test]
fn a_wrong_sar_on_c_moves_to_day_3_with_one_sar_left() {
    let game = after_wrong_sar_on_c();
    assert_eq!(game, playing(3, vec![on(2, &sar("C"))]));
    assert_eq!(game.sars_left(fixture()), 1);
}

#[test]
fn then_a_sar_on_a_runs_out_of_sars() {
    assert_eq!(
        apply(&after_wrong_sar_on_c(), end_day(&[sar("A")]), fixture()),
        Ok(ended(
            Outcome::OutOfSars,
            vec![on(2, &sar("C")), on(3, &sar("A"))],
            3
        ))
    );
}

#[test]
fn out_of_sars_on_the_last_day_is_out_of_sars_not_money_gone() {
    // Row 3 comes before row 4.
    assert_eq!(
        play(&[end_day(&[sar("C")]), edd(), end_day(&[sar("A")])]),
        ended(
            Outcome::OutOfSars,
            vec![on(2, &sar("C")), on(4, &sar("A"))],
            4
        )
    );
}

#[test]
fn then_a_sar_on_e_catches_them() {
    assert_eq!(
        apply(&after_wrong_sar_on_c(), end_day(&[sar("E")]), fixture()),
        Ok(ended(
            Outcome::Caught,
            vec![on(2, &sar("C")), on(3, &sar("E"))],
            3
        ))
    );
}

// ── Row 4: the last day ends ────────────────────────────────────────────────────────────────

#[test]
fn ending_days_2_3_and_4_on_edd_lets_the_money_go() {
    assert_eq!(play(&[edd()]), playing(3, vec![]));
    assert_eq!(play(&[edd(), edd()]), playing(4, vec![]));
    assert_eq!(
        play(&[edd(), edd(), edd()]),
        ended(Outcome::MoneyGone, vec![], 4)
    );
}

#[test]
fn a_wrong_first_sar_on_day_4_lets_the_money_go_with_no_extra_day() {
    assert_eq!(
        play(&[edd(), edd(), end_day(&[sar("D")])]),
        ended(Outcome::MoneyGone, vec![on(4, &sar("D"))], 4)
    );
}

#[test]
fn closes_on_innocent_clients_on_the_last_day_let_the_money_go() {
    let batch = [close("A"), close("B")];
    assert_eq!(
        play(&[edd(), edd(), end_day(&batch)]),
        ended(
            Outcome::MoneyGone,
            vec![on(4, &close("A")), on(4, &close("B"))],
            4
        )
    );
}

// ── Row 5: otherwise, the next day ──────────────────────────────────────────────────────────

#[test]
fn closes_on_innocent_clients_move_to_the_next_day() {
    let game = play(&[end_day(&[close("A"), close("B")]), end_day(&[close("D")])]);
    assert_eq!(
        game,
        playing(
            4,
            vec![on(2, &close("A")), on(2, &close("B")), on(3, &close("D"))]
        )
    );
    // A close uses no SAR.
    assert_eq!(game.sars_left(fixture()), 2);
}

// ── Give up ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn giving_up_ends_the_game_on_that_day() {
    assert_eq!(play(&[give_up()]), ended(Outcome::GaveUp, vec![], 2));
    assert_eq!(
        play(&[edd(), edd(), give_up()]),
        ended(Outcome::GaveUp, vec![], 4)
    );
    assert_eq!(
        play(&[end_day(&[sar("C"), close("A")]), give_up()]),
        ended(
            Outcome::GaveUp,
            vec![on(2, &sar("C")), on(2, &close("A"))],
            3
        )
    );
}

// ── Batch checks: the whole batch is refused ────────────────────────────────────────────────

fn refused(game: &Game, batch: &[Decision]) -> Rejected {
    apply(game, end_day(batch), fixture()).expect_err("the batch is refused")
}

#[test]
fn a_decision_on_an_unknown_client_is_refused() {
    assert_eq!(
        refused(&Game::start(fixture()), &[close("A"), close("Z")]),
        Rejected::UnknownClient(ClientId::new("Z"))
    );
}

#[test]
fn a_decision_on_a_cleared_client_is_refused() {
    let game = after_wrong_sar_on_c();
    assert_eq!(
        refused(&game, &[close("C")]),
        Rejected::Resolved(ClientId::new("C"))
    );
    assert_eq!(
        refused(&game, &[close("A"), sar("C")]),
        Rejected::Resolved(ClientId::new("C"))
    );
}

#[test]
fn a_decision_on_a_closed_client_is_refused() {
    let game = play(&[end_day(&[close("B")])]);
    for decision in [close("B"), sar("B")] {
        assert_eq!(
            refused(&game, &[decision]),
            Rejected::Resolved(ClientId::new("B"))
        );
    }
}

#[test]
fn two_decisions_for_one_client_are_refused() {
    assert_eq!(
        refused(&Game::start(fixture()), &[close("A"), sar("A")]),
        Rejected::Twice(ClientId::new("A"))
    );
    assert_eq!(
        refused(
            &Game::start(fixture()),
            &[close("A"), close("B"), close("A")]
        ),
        Rejected::Twice(ClientId::new("A"))
    );
}

#[test]
fn two_sars_in_one_batch_are_refused() {
    assert_eq!(
        refused(&Game::start(fixture()), &[sar("A"), close("B"), sar("E")]),
        Rejected::TwoSars
    );
}

#[test]
fn a_day_that_closes_every_open_client_is_refused() {
    // Closing them all would end the game with no catch possible: keep one open, or file a SAR.
    assert_eq!(
        refused(&Game::start(fixture()), &CLIENTS.map(close)),
        Rejected::ClosesEveryone
    );
    let after = play(&[end_day(&[close("A"), sar("B"), close("C")])]);
    assert_eq!(
        refused(&after, &[close("D"), close("E")]),
        Rejected::ClosesEveryone
    );
    // A SAR on the last open client is allowed: it can still catch them.
    assert!(apply(&after, end_day(&[close("D"), sar("E")]), fixture()).is_ok());
}

#[test]
fn a_blank_reason_is_refused() {
    for reason in ["", " ", "  \t\n "] {
        let blank = Decision {
            reason: reason.into(),
            ..close("D")
        };
        assert_eq!(
            refused(&Game::start(fixture()), &[close("A"), blank]),
            Rejected::BlankReason(ClientId::new("D")),
            "{reason:?}"
        );
    }
}

#[test]
fn a_refused_batch_applies_nothing_even_its_launderer_decision() {
    // The SAR on E would catch them, but the batch also has two SARs.
    let game = Game::start(fixture());
    assert_eq!(
        apply(&game, end_day(&[sar("E"), sar("A")]), fixture()),
        Err(Rejected::TwoSars)
    );
    assert_eq!(game, playing(2, vec![]));
}

#[test]
fn any_action_after_the_end_is_rejected() {
    let endings = [
        play(&[end_day(&[sar("E")])]),
        play(&[
            end_day(&[close("A"), close("B"), close("D"), close("E")]),
            end_day(&[sar("C")]),
        ]),
        play(&[end_day(&[sar("C")]), end_day(&[sar("A")])]),
        play(&[edd(), edd(), edd()]),
        play(&[give_up()]),
    ];
    for game in endings {
        for action in [
            edd(),
            give_up(),
            end_day(&[sar("B")]),
            end_day(&[close("Z")]),
        ] {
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
        replay(fixture(), &[edd(), end_day(&[close("Z")]), edd()]),
        Err(Rejected::UnknownClient(ClientId::new("Z")))
    );
    assert_eq!(
        replay(fixture(), &[give_up(), edd()]),
        Err(Rejected::GameEnded)
    );
}

// ── Versions ────────────────────────────────────────────────────────────────────────────────

#[test]
fn each_applied_action_adds_1_to_the_version() {
    // EXPECTED.md: a new game is version 0 on day 2; each applied action adds 1.
    let cases: [(Vec<Action>, u32); 8] = [
        (vec![edd()], 1),
        (vec![give_up()], 1),
        (vec![end_day(&[sar("E")])], 1),
        (vec![end_day(&[close("E")])], 1),
        (vec![edd(), give_up()], 2),
        (vec![end_day(&[sar("C")]), end_day(&[sar("A")])], 2),
        (vec![end_day(&[close("A"), sar("C")]), give_up()], 2),
        (vec![edd(), edd(), edd()], 3),
    ];
    for (actions, version) in cases {
        assert_eq!(play(&actions).version(fixture()), version, "{actions:?}");
    }
}

// ── Opening later ───────────────────────────────────────────────────────────────────────────

#[test]
fn a_case_whose_laundering_starts_on_day_3_opens_on_day_3_at_version_0() {
    let late = opening_on_day_3();
    let game = Game::start(&late);
    assert_eq!(game, playing(3, vec![]));
    assert_eq!(game.version(&late), 0);
    assert_eq!(replay(&late, &[]).unwrap(), game);
}

#[test]
fn after_a_late_opening_each_action_still_adds_1_to_the_version() {
    let late = opening_on_day_3();
    let day_4 = replay(&late, &[edd()]).unwrap();
    assert_eq!(
        (day_4.clone(), day_4.version(&late)),
        (playing(4, vec![]), 1)
    );
    // Day 4 is the last day of play, k − 1.
    let over = replay(&late, &[edd(), edd()]).unwrap();
    assert_eq!(over, ended(Outcome::MoneyGone, vec![], 4));
    assert_eq!(over.version(&late), 2);
}

// ── Properties ──────────────────────────────────────────────────────────────────────────────

/// Any decision, legal or not: every client and an unknown one, a close or a SAR, a reason that
/// may be blank.
fn any_decision() -> impl Strategy<Value = Decision> {
    let client = prop::sample::select(vec!["A", "B", "C", "D", "E", "Z"]);
    let kind = prop::sample::select(vec![DecisionKind::Close, DecisionKind::Sar]);
    (client, kind, "[a-z ]{0,6}").prop_map(|(c, decision, reason)| Decision {
        client: ClientId::new(c),
        decision,
        reason,
    })
}

/// Any action: a batch of up to three decisions, or giving up.
fn any_action() -> impl Strategy<Value = Action> {
    prop_oneof![
        6 => prop::collection::vec(any_decision(), 0..3)
            .prop_map(|decisions| Action::EndDay { decisions }),
        1 => Just(Action::GiveUp {}),
    ]
}

/// Applies `actions` one by one as the server does, keeping the accepted ones.
fn apply_all(actions: &[Action]) -> (Game, Vec<Action>) {
    let mut game = Game::start(fixture());
    let mut accepted = Vec::new();
    for action in actions {
        if let Ok(next) = apply(&game, action.clone(), fixture()) {
            game = next;
            accepted.push(action.clone());
        }
    }
    (game, accepted)
}

fn decisions(game: &Game) -> &[Decided] {
    match game {
        Game::Playing { decisions, .. } | Game::Ended { decisions, .. } => decisions,
    }
}

proptest! {
    #[test]
    fn replaying_the_accepted_actions_gives_the_same_state(
        actions in prop::collection::vec(any_action(), 0..8)
    ) {
        let (game, accepted) = apply_all(&actions);
        prop_assert_eq!(replay(fixture(), &accepted), Ok(game));
    }

    #[test]
    fn an_ended_game_stays_ended(
        actions in prop::collection::vec(any_action(), 0..8),
        more in any_action(),
    ) {
        let (game, _) = apply_all(&actions);
        if matches!(game, Game::Ended { .. }) {
            prop_assert_eq!(apply(&game, more, fixture()), Err(Rejected::GameEnded));
        }
    }

    #[test]
    fn the_version_is_the_number_of_actions_applied(
        actions in prop::collection::vec(any_action(), 0..8)
    ) {
        let (game, accepted) = apply_all(&actions);
        prop_assert_eq!(game.version(fixture()) as usize, accepted.len());
    }

    /// Any run of legal batches ends by day k − 1 = 4, uses at most 2 SARs, and decides each
    /// client at most once.
    #[test]
    fn legal_batches_end_by_the_last_day_with_at_most_two_sars_and_one_decision_a_client(
        batches in prop::collection::vec(prop::collection::vec(any_decision(), 0..3), 3)
    ) {
        let actions: Vec<Action> =
            batches.into_iter().map(|decisions| Action::EndDay { decisions }).collect();
        let (game, _) = apply_all(&actions);
        let mut legal = actions.clone();
        legal.extend([edd(), edd(), edd()]);
        let (game_after, _) = apply_all(&legal);
        let ends_by_day_4 = matches!(game_after, Game::Ended { last_day, .. } if last_day <= 4);
        prop_assert!(ends_by_day_4);
        for game in [game, game_after] {
            let decided = decisions(&game);
            let sars = decided.iter().filter(|d| d.kind == DecisionKind::Sar).count();
            prop_assert!(sars <= 2);
            for (i, d) in decided.iter().enumerate() {
                prop_assert!(!decided[..i].iter().any(|e| e.client == d.client));
            }
        }
    }

    /// A close says nothing while the game goes on: whatever the player did, a game that ends
    /// on its own (not given up) ends as "closed the launderer" exactly when E was closed.
    #[test]
    fn a_game_ends_as_closed_the_launderer_exactly_when_e_was_closed(
        actions in prop::collection::vec(any_action(), 0..8)
    ) {
        let (game, _) = apply_all(&actions);
        if let Game::Ended { outcome, decisions, .. } = &game
            && *outcome != Outcome::GaveUp
        {
            let closed_e = decisions
                .iter()
                .any(|d| d.client == ClientId::new("E") && d.kind == DecisionKind::Close);
            prop_assert_eq!(*outcome == Outcome::ClosedLaunderer, closed_e);
        }
    }
}
