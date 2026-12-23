//! The leak scanner (EXPECTED.md, "Leak markers"): what it finds in planted JSON, and that it
//! finds nothing in the view on any path through the fixture's state machine. The days things
//! first appear are from EXPECTED.md ("Released transactions", "First appearance of each
//! counterparty, per client").

mod common;

use common::{fixture, opening_on_day_3, prepared, view_of};
use game::leak::{Leak, LeakScanner, Moment};
use game::{Action, Decision, DecisionKind, Game, Outcome, apply, replay};
use scenario::{AccountId, AlertId, ClientId, TxnId};

fn scanner() -> LeakScanner {
    LeakScanner::new(fixture())
}

fn on_day(day: u8) -> Moment {
    Moment::Playing { day }
}

fn ended(outcome: Outcome, last_day: u8) -> Moment {
    Moment::Ended { outcome, last_day }
}

fn scan(json: &str, moment: Moment) -> Vec<Leak> {
    scanner().scan(json, moment)
}

// ── Moments ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_game_gives_its_moment() {
    assert_eq!(Moment::from(&Game::start(fixture())), on_day(2));
    let caught = Game::Ended {
        outcome: Outcome::Caught,
        decisions: vec![],
        last_day: 2,
    };
    assert_eq!(Moment::from(&caught), ended(Outcome::Caught, 2));
}

// ── Markers ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_clean_response_has_no_leaks() {
    let json = r#"{"transactions":[{"id":"t01","from":"acc_a1","to":"acc_x_flour"}]}"#;
    assert_eq!(scan(json, on_day(2)), vec![]);
}

#[test]
fn any_marker_while_playing_is_a_leak() {
    assert_eq!(
        scan(r#"{"text":"Gather-scatter. [leak:typology]"}"#, on_day(3)),
        vec![Leak::Marker("[leak:typology]".into())]
    );
    assert_eq!(
        scan(r#"{"verdict":"Nicked. [leak:verdict-caught]"}"#, on_day(3)),
        vec![Leak::Marker("[leak:verdict-caught]".into())]
    );
}

#[test]
fn every_marker_is_reported() {
    let json = r#"{"a":"[leak:decoy-A]","b":"[leak:decoy-C]"}"#;
    assert_eq!(
        scan(json, on_day(2)),
        vec![
            Leak::Marker("[leak:decoy-A]".into()),
            Leak::Marker("[leak:decoy-C]".into()),
        ]
    );
}

#[test]
fn an_unclosed_marker_is_reported_to_the_end_of_the_text() {
    assert_eq!(
        scan(r#"{"a":"x [leak:wal"#, on_day(2)),
        vec![Leak::Marker(r#"[leak:wal"#.into())]
    );
}

#[test]
fn an_ended_response_may_carry_its_own_verdict_marker_only() {
    let json = r#"{"verdict":"Nicked. [leak:verdict-caught]"}"#;
    assert_eq!(scan(json, ended(Outcome::Caught, 2)), vec![]);
    assert_eq!(
        scan(json, ended(Outcome::GaveUp, 2)),
        vec![Leak::Marker("[leak:verdict-caught]".into())]
    );
    for (outcome, marker) in [
        (Outcome::OutOfSars, "[leak:verdict-out-of-sars]"),
        (Outcome::MoneyGone, "[leak:verdict-money-gone]"),
        (Outcome::GaveUp, "[leak:verdict-gave-up]"),
    ] {
        assert_eq!(scan(marker, ended(outcome, 3)), vec![], "{outcome:?}");
    }
}

#[test]
fn an_ended_response_may_not_carry_other_hidden_text() {
    assert_eq!(
        scan(
            r#"{"why":"[leak:launderer-why]"}"#,
            ended(Outcome::Caught, 3)
        ),
        vec![Leak::Marker("[leak:launderer-why]".into())]
    );
}

// ── The launderer and the cash-out ──────────────────────────────────────────────────────────

#[test]
fn the_launderer_role_is_a_leak_unless_the_game_ended_on_them() {
    let json = r#"{"result":"launderer"}"#;
    assert_eq!(scan(json, on_day(2)), vec![Leak::LaundererRole]);
    for outcome in [Outcome::OutOfSars, Outcome::MoneyGone, Outcome::GaveUp] {
        assert_eq!(
            scan(json, ended(outcome, 3)),
            vec![Leak::LaundererRole],
            "{outcome:?}"
        );
    }
    assert_eq!(scan(json, ended(Outcome::Caught, 3)), vec![]);
    // The outcome's own name says it.
    let closed = r#"{"outcome":"closed_launderer"}"#;
    assert_eq!(scan(closed, ended(Outcome::ClosedLaunderer, 3)), vec![]);
}

#[test]
fn the_launderer_role_is_found_in_any_case() {
    assert_eq!(
        scan(r#"{"text":"The Launderer"}"#, on_day(2)),
        vec![Leak::LaundererRole]
    );
}

#[test]
fn cash_out_is_always_a_leak() {
    let json = r#"{"cash_out":{"day":4}}"#;
    assert_eq!(scan(json, on_day(3)), vec![Leak::CashOut]);
    assert_eq!(scan(json, ended(Outcome::Caught, 3)), vec![Leak::CashOut]);
}

#[test]
fn a_bracket_or_a_score_is_a_leak_in_any_game_response() {
    for json in [
        r#"{"bracket":{"kind":"not_caught"}}"#,
        r#"{"brackets":[]}"#,
        r#"{"score":{"total":44}}"#,
    ] {
        assert_eq!(scan(json, on_day(2)), vec![Leak::Score], "{json}");
        assert_eq!(
            scan(json, ended(Outcome::GaveUp, 2)),
            vec![Leak::Score],
            "{json}"
        );
    }
    // The words alone, in a reason, aren't a score.
    assert_eq!(scan(r#"{"reason":"score bracket"}"#, on_day(2)), vec![]);
}

#[test]
fn the_debrief_is_what_the_score_check_finds() {
    let game = replay(fixture(), &[Action::GiveUp {}]).unwrap();
    let debrief = game::build_debrief(
        prepared(),
        &game::GameId::new("g1"),
        &game,
        game::view::Grading::Pending,
    )
    .unwrap();
    let json = serde_json::to_string(&debrief).unwrap();
    assert!(scan(&json, ended(Outcome::GaveUp, 2)).contains(&Leak::Score));
}

// ── Future days ─────────────────────────────────────────────────────────────────────────────

fn txn(id: &str) -> Leak {
    Leak::FutureTxn(TxnId::new(id))
}

fn account(id: &str) -> Leak {
    Leak::FutureAccount(AccountId::new(id))
}

#[test]
fn a_transaction_from_a_later_day_is_a_leak() {
    // t19 is day 3's first, t29 day 4's, t36 day 5's.
    assert_eq!(scan(r#"{"id":"t19"}"#, on_day(2)), vec![txn("t19")]);
    assert_eq!(scan(r#"{"id":"t19"}"#, on_day(3)), vec![]);
    assert_eq!(scan(r#"{"id":"t18"}"#, on_day(2)), vec![]);
    assert_eq!(scan(r#"{"id":"t29"}"#, on_day(3)), vec![txn("t29")]);
    assert_eq!(
        scan(r#"{"id":"t36"}"#, ended(Outcome::MoneyGone, 4)),
        vec![txn("t36")]
    );
}

#[test]
fn an_id_only_matches_whole() {
    // A quoted ID can't match inside a longer string.
    assert_eq!(scan(r#"{"id":"xt19","r":"t19x"}"#, on_day(2)), vec![]);
}

#[test]
fn an_external_account_first_seen_later_is_a_leak() {
    // acc_x_r1 is first seen on day 3, acc_x_r2 on day 4, acc_x_r3 on day 5.
    assert_eq!(
        scan(r#"{"a":"acc_x_r1"}"#, on_day(2)),
        vec![account("acc_x_r1")]
    );
    assert_eq!(scan(r#"{"a":"acc_x_r1"}"#, on_day(3)), vec![]);
    assert_eq!(
        scan(r#"{"a":"acc_x_r2"}"#, on_day(3)),
        vec![account("acc_x_r2")]
    );
    assert_eq!(scan(r#"{"a":"acc_x_r2"}"#, on_day(4)), vec![]);
    assert_eq!(
        scan(r#"{"a":"acc_x_r3"}"#, ended(Outcome::Caught, 4)),
        vec![account("acc_x_r3")]
    );
}

#[test]
fn a_hidden_account_is_always_a_leak() {
    assert_eq!(
        scan(r#"{"a":"acc_h_u1"}"#, on_day(3)),
        vec![account("acc_h_u1")]
    );
    assert_eq!(
        scan(r#"{"a":"acc_h_u1"}"#, ended(Outcome::Caught, 3)),
        vec![account("acc_h_u1")]
    );
}

#[test]
fn a_clients_account_is_never_a_leak() {
    // C's second account is first used on day 3, but it's on C's card from the start.
    assert_eq!(scan(r#"{"a":"acc_c2"}"#, on_day(2)), vec![]);
}

#[test]
fn an_alert_opened_on_a_later_day_is_a_leak() {
    // al_9 opens on day 3 (EXPECTED.md, "Alerts").
    let json = r#"{"alerts":[{"id":"al_9"}]}"#;
    assert_eq!(
        scan(json, on_day(2)),
        vec![Leak::FutureAlert(AlertId::new("al_9"))]
    );
    assert_eq!(scan(json, on_day(3)), vec![]);
}

#[test]
fn an_alert_update_on_a_later_day_shows_no_trace_on_the_day_before() {
    // al_9 is updated on day 4 with t32, t40, t41 and t34, measuring $21,250 in. On day 3 the
    // view holds the alert as it stood then: none of that, and no "updated" marker on it.
    let game = replay(fixture(), &[Action::EndDay { decisions: vec![] }]).unwrap();
    let view = view_of(&game);
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(scanner().scan(&json, on_day(3)), vec![]);
    for later in ["21250", r#""t40""#, r#""t41""#] {
        assert!(!json.contains(later), "{later} in the day-3 view");
    }
    let al_9 = view
        .alerts
        .iter()
        .find(|a| a.id.as_str() == "al_9")
        .unwrap();
    let al_9 = serde_json::to_string(al_9).unwrap();
    assert!(!al_9.contains(r#""updated""#), "{al_9}");
}

#[test]
fn every_kind_of_leak_is_reported_together() {
    let json = r#"{"a":"[leak:typology]","b":"cash_out","c":"t19","d":"acc_h_u1"}"#;
    let leaks = scan(json, on_day(2));
    assert_eq!(leaks.len(), 4, "{leaks:?}");
    for leak in [
        Leak::Marker("[leak:typology]".into()),
        Leak::CashOut,
        txn("t19"),
        account("acc_h_u1"),
    ] {
        assert!(leaks.contains(&leak), "{leak:?} in {leaks:?}");
    }
}

// ── Every path through the state machine ────────────────────────────────────────────────────

fn every_action() -> Vec<Action> {
    let decision = |client: &str, decision| Decision {
        client: ClientId::new(client),
        decision,
        reason: "a reason".into(),
    };
    let mut actions = vec![Action::EndDay { decisions: vec![] }, Action::GiveUp {}];
    for client in ["A", "B", "C", "D", "E"] {
        for kind in [DecisionKind::Close, DecisionKind::Sar] {
            actions.push(Action::EndDay {
                decisions: vec![decision(client, kind)],
            });
        }
    }
    // Same-night pairs: a close beside a SAR (DESIGN.md §4).
    actions.push(Action::EndDay {
        decisions: vec![
            decision("A", DecisionKind::Close),
            decision("C", DecisionKind::Sar),
        ],
    });
    actions.push(Action::EndDay {
        decisions: vec![
            decision("C", DecisionKind::Sar),
            decision("E", DecisionKind::Close),
        ],
    });
    actions
}

/// Every game reachable on the fixture, from the start, through accepted actions only.
fn every_game() -> Vec<Game> {
    let mut games = Vec::new();
    let mut todo = vec![Game::start(fixture())];
    while let Some(game) = todo.pop() {
        for action in every_action() {
            if let Ok(next) = apply(&game, action, fixture()) {
                todo.push(next);
            }
        }
        games.push(game);
    }
    games
}

#[test]
fn no_view_on_any_path_leaks() {
    let scanner = scanner();
    let games = every_game();
    // Every path ends: the opening day, 2 more days of play, then SARs and endings. Enough to
    // cover them all.
    assert!(games.len() > 50, "{} games", games.len());
    for game in games {
        let json = serde_json::to_string(&view_of(&game)).unwrap();
        assert_eq!(scanner.scan(&json, Moment::from(&game)), vec![], "{game:?}");
    }
}

/// The first view of a case that opens later holds more days, and still nothing past them.
#[test]
fn the_first_view_of_a_case_opening_on_day_3_leaks_nothing() {
    let late = opening_on_day_3();
    let game = Game::start(&late);
    let view = game::build_view(
        &game::Prepared::new(late.clone()),
        &game::GameId::new("g1"),
        &game,
    );
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(LeakScanner::new(&late).scan(&json, on_day(3)), vec![]);
    assert_eq!(Moment::from(&game), on_day(3));
}

fn edd() -> Action {
    Action::EndDay { decisions: vec![] }
}

#[test]
fn an_ended_view_carries_its_verdict_marker() {
    // The scan above allows the verdict marker; check it's really there, so the allowance is used.
    for (actions, marker) in [
        (vec![Action::GiveUp {}], "[leak:verdict-gave-up]"),
        (vec![edd(), edd(), edd()], "[leak:verdict-money-gone]"),
        (
            vec![
                Action::EndDay {
                    decisions: vec![Decision {
                        client: ClientId::new("E"),
                        decision: DecisionKind::Close,
                        reason: "quiet".into(),
                    }],
                },
                edd(),
                edd(),
            ],
            "[leak:verdict-closed-launderer]",
        ),
    ] {
        let game = replay(fixture(), &actions).unwrap();
        let json = serde_json::to_string(&view_of(&game)).unwrap();
        assert!(json.contains(marker), "{marker}");
    }
}
