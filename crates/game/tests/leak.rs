//! The leak scanner (EXPECTED.md, "Leak markers"): what it finds in planted JSON, and that it
//! finds nothing in the view on any path through the fixture's state machine. The days things
//! first appear are from EXPECTED.md ("Released transactions", "First appearance of each
//! counterparty, per client").

mod common;

use common::{end_day, fixture, give_up, in_queue, play, prepared, report, view_on, watch};
use game::leak::{Leak, LeakScanner, Moment};
use game::{DayDecision, Game, Millis, Outcome, apply};
use proptest::prelude::*;
use scenario::queue::Decision;
use scenario::{AccountId, AlertId, ClientId, Day, TxnId};

fn scanner() -> LeakScanner {
    LeakScanner::new(fixture())
}

/// Nobody in the queue.
fn on_day(day: Day) -> Moment {
    with_queue(day, &[])
}

fn with_queue(day: Day, clients: &[&str]) -> Moment {
    Moment::Playing {
        day,
        queue: clients.iter().map(|c| ClientId::new(*c)).collect(),
    }
}

fn ended(outcome: Outcome, last_day: u8) -> Moment {
    Moment::Ended { outcome, last_day }
}

fn scan(json: &str, moment: Moment) -> Vec<Leak> {
    scanner().scan(json, &moment)
}

// ── Moments ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_game_gives_its_moment() {
    assert_eq!(
        Moment::of(prepared(), &play(&[])),
        with_queue(1, &["A", "D", "B", "E"])
    );
    let caught = [end_day(&[watch("A"), watch("D"), watch("B"), report("E")])];
    assert_eq!(
        Moment::of(prepared(), &play(&caught)),
        ended(Outcome::Caught, 1)
    );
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
fn an_ended_response_may_not_carry_hidden_text() {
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
    for outcome in [Outcome::OutOfReports, Outcome::MoneyGone, Outcome::GaveUp] {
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
fn an_ending_may_say_launderer_in_its_own_verdict_only() {
    let money_gone = r#"{"detail":"The launderer cashed out before you reported them."}"#;
    assert_eq!(scan(money_gone, ended(Outcome::MoneyGone, 4)), vec![]);
    for moment in [on_day(3), ended(Outcome::GaveUp, 3)] {
        assert_eq!(scan(money_gone, moment), vec![Leak::LaundererRole]);
    }
    let and_more =
        r#"["The launderer cashed out before you reported them.",{"result":"launderer"}]"#;
    assert_eq!(
        scan(and_more, ended(Outcome::MoneyGone, 4)),
        vec![Leak::LaundererRole]
    );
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
        r#"{"alerts_came_up":3}"#,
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
    let game = play(&[give_up()]);
    let debrief = game::build_debrief(prepared(), &game::GameId::new("g1"), &game).unwrap();
    let json = serde_json::to_string(&debrief).unwrap();
    assert!(scan(&json, ended(Outcome::GaveUp, 1)).contains(&Leak::Score));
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
    // al_9, D's, opens on day 3 (EXPECTED.md, "Alerts").
    let json = r#"{"alerts":[{"id":"al_9"}]}"#;
    let leak = || vec![Leak::HiddenAlert(AlertId::new("al_9"))];
    assert_eq!(scan(json, with_queue(2, &["A", "D"])), leak());
    assert_eq!(scan(json, with_queue(3, &["A", "D"])), vec![]);
    // D has to be waiting.
    assert_eq!(scan(json, with_queue(3, &["A"])), leak());
    assert_eq!(scan(json, on_day(3)), leak());
}

#[test]
fn a_client_who_isnt_in_the_queue_is_a_leak() {
    let json = r#"{"client":"B"}"#;
    let leak = || vec![Leak::OtherClient(ClientId::new("B"))];
    assert_eq!(scan(json, with_queue(1, &["A", "B"])), vec![]);
    assert_eq!(scan(json, with_queue(1, &["A"])), leak());
    assert_eq!(scan(json, on_day(1)), leak());
    assert_eq!(scan(json, ended(Outcome::Caught, 1)), leak());
}

#[test]
fn an_alert_update_on_a_later_day_shows_no_trace_on_the_day_before() {
    // al_9 is updated on day 4 with t32, t40, t41 and t34, measuring $21,250 in. On day 3 the
    // view holds the alert as it stood then: none of that, and no "updated" marker on it.
    let game = play(&[end_day(&[]), end_day(&[])]);
    let view = view_on(prepared(), &game);
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(scan(&json, Moment::of(prepared(), &game)), vec![]);
    for later in ["21250", r#""t40""#, r#""t41""#] {
        assert!(!json.contains(later), "{later} in the day-3 view");
    }
    let d = in_queue(&view, "D");
    let al_9 = d.alerts.iter().find(|a| a.id.as_str() == "al_9").unwrap();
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

// ── Any path through the state machine ──────────────────────────────────────────────────────

proptest! {
    /// Every view on the way through a game, whatever the decisions, and giving up at any point.
    #[test]
    fn no_view_on_any_path_leaks(
        decisions in prop::collection::vec(0..3_usize, 20),
        give_up_on in 1..8_u8,
    ) {
        let scanner = scanner();
        let mut decisions = decisions.into_iter();
        let mut game = Game::start(prepared());
        // Four days at most, then the end.
        for played in 0.. {
            prop_assert!(played <= 4, "still playing: {game:?}");
            let view = view_on(prepared(), &game);
            let json = serde_json::to_string(&view).unwrap();
            prop_assert_eq!(scanner.scan(&json, &Moment::of(prepared(), &game)), vec![]);
            let Game::Playing { day, .. } = game else { break };
            let mut reported = false;
            let today: Vec<DayDecision> = view.queue.into_iter().map(|q| {
                let any = [Decision::Watch, Decision::Close, Decision::Report];
                let wanted = any[decisions.next().unwrap_or(0)];
                // A second report in a day is refused.
                let decision = if reported && wanted == Decision::Report { Decision::Watch } else { wanted };
                reported |= decision == Decision::Report;
                DayDecision { client: q.client.id, decision, at: Millis(0) }
            }).collect();
            let action = if day == give_up_on { give_up() } else { end_day(&today) };
            game = apply(&game, action, prepared()).unwrap();
        }
    }
}
