//! The game view on the fixture (DESIGN.md §6.5). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md` ("The state machine on the fixture", "Released
//! transactions", "External counterparties in the view", the weekdays in "Setup") and, for the
//! case header and client cards, from `v1.json` read by hand.

mod common;

use common::{fixture, view_of};
use game::view::{
    AccountView, CaseHeader, ClientView, CounterpartyView, GameView, ResolvedView, SarBanner,
    SarView, Status, Verdict,
};
use game::{Action, Decision, DecisionKind, GameId, Outcome, SarResult, replay};
use scenario::{
    AccountId, ClientId, ClientKind, Currency, Day, ExpectedActivity, PaymentFormat, ScenarioId,
    TxnId, Weekday,
};

fn end_day() -> Action {
    Action::EndDay { decisions: vec![] }
}

fn give_up() -> Action {
    Action::GiveUp {}
}

fn decision(client: &str, decision: DecisionKind) -> Decision {
    Decision {
        client: ClientId::new(client),
        decision,
        reason: format!("reason {client}"),
    }
}

fn decide(decisions: &[Decision]) -> Action {
    Action::EndDay {
        decisions: decisions.to_vec(),
    }
}

fn sar(client: &str) -> Action {
    decide(&[decision(client, DecisionKind::Sar)])
}

fn close(client: &str) -> Action {
    decide(&[decision(client, DecisionKind::Close)])
}

fn ids(clients: &[&str]) -> Vec<ClientId> {
    clients.iter().map(|c| ClientId::new(*c)).collect()
}

const ALL: [&str; 5] = ["A", "B", "C", "D", "E"];

/// The view after `actions`, every one of which must be accepted.
fn view(actions: &[Action]) -> GameView {
    view_of(&replay(fixture(), actions).expect("every action is legal"))
}

fn playing(day: Day, weekday: Weekday, sars_left: u8) -> Status {
    Status::Playing {
        day,
        weekday,
        sars_left,
    }
}

/// The IDs of the view's clients: the open ones.
fn open(view: &GameView) -> Vec<ClientId> {
    view.clients.iter().map(|c| c.id.clone()).collect()
}

fn resolved(client: &str, name: &str, day: Day) -> ResolvedView {
    ResolvedView {
        client: ClientId::new(client),
        name: name.into(),
        day,
        reason: format!("reason {client}"),
    }
}

const FIXTURE_SCHOOL: &str = "Fixture School of Motoring";
const BAKERY: &str = "Test Street Bakery";
const ROBIN: &str = "Robin Testwell";
const TESTMOOR: &str = "Testmoor Athletic FC";

/// DESIGN.md §2.2's words for `outcome`.
fn verdict(outcome: Outcome) -> Verdict {
    let (headline, detail) = match outcome {
        Outcome::Caught => (
            "You caught the launderer",
            "Your report went in before the money got away.",
        ),
        Outcome::ClosedLaunderer => (
            "You cleared the launderer",
            "You closed their case without a report, and the money got away.",
        ),
        Outcome::OutOfSars => (
            "You're out of reports",
            "Both went to innocent clients, and the launderer got away.",
        ),
        Outcome::MoneyGone => (
            "The money's gone",
            "The launderer cashed out before you reported them.",
        ),
        Outcome::GaveUp => (
            "You gave up",
            "The case is closed, and the launderer got away.",
        ),
    };
    Verdict {
        headline: headline.into(),
        detail: detail.into(),
    }
}

fn ended(outcome: Outcome, last_day: Day) -> Status {
    Status::Ended {
        outcome,
        last_day,
        verdict: verdict(outcome),
        near_miss: None,
    }
}

/// Caught on day 4, the last day of play: the cash-out `t36` was due out at 00:50 on day 5.
fn caught_just_in_time() -> Status {
    Status::Ended {
        outcome: Outcome::Caught,
        last_day: 4,
        verdict: verdict(Outcome::Caught),
        near_miss: Some(
            "Your SAR went in at close of business on day 4. The last payment was due out at 00:50."
                .into(),
        ),
    }
}

fn sar_view(index: u8, day: Day, client: &str, result: SarResult) -> SarView {
    SarView {
        index,
        day,
        client: ClientId::new(client),
        result,
        reason: format!("reason {client}"),
    }
}

fn came_back_clean(client: &str) -> Option<SarBanner> {
    Some(SarBanner {
        result: SarResult::Innocent,
        text: format!("Your SAR on {client} came back clean."),
    })
}

/// E is the Fixture School of Motoring.
fn e_is_the_launderer() -> Option<SarBanner> {
    Some(SarBanner {
        result: SarResult::Launderer,
        text: "Your SAR on Fixture School of Motoring came back: they're the launderer.".into(),
    })
}

/// The IDs of the view's transactions, which must be `t01` to `t{last}` with D's school trip
/// (`t38`, `t39` on day 3; `t40`, `t41` on day 4) in their places by time (EXPECTED.md,
/// "Released transactions").
fn assert_released_through(view: &GameView, last: u8) {
    assert_released_through_except(view, last, &[]);
}

/// As [`assert_released_through`], less `except`.
fn assert_released_through_except(view: &GameView, last: u8, except: &[u8]) {
    let mut order: Vec<u8> = (1..=last).collect();
    for (after, trip) in [(23, 38), (26, 39), (32, 40), (33, 41)] {
        if let Some(i) = order.iter().position(|&n| n == after) {
            order.insert(i + 1, trip);
        }
    }
    let expected: Vec<TxnId> = order
        .into_iter()
        .filter(|n| !except.contains(n))
        .map(|n| TxnId::new(format!("t{n:02}")))
        .collect();
    let actual: Vec<TxnId> = view.transactions.iter().map(|t| t.id.clone()).collect();
    assert_eq!(actual, expected);
}

/// C's transactions: t10–t13 (four senders on day 2) and t26 (internal, day 3).
const C_TXNS: [u8; 5] = [10, 11, 12, 13, 26];

// ── A new game opens on day 2 ───────────────────────────────────────────────────────────────

#[test]
fn a_new_game_opens_on_day_2_offering_every_client_with_2_sars_left() {
    let v = view(&[]);
    assert_eq!(v.status, playing(2, Weekday::Friday, 2));
    assert_eq!(v.version, 0);
    assert_eq!(open(&v), ids(&ALL));
    assert_eq!(v.sars, vec![]);
    assert_eq!(v.resolved, vec![]);
    assert_eq!(v.banner, None);
}

#[test]
fn a_new_game_shows_days_1_and_2_only() {
    let v = view(&[]);
    assert_released_through(&v, 18);
    assert_eq!(v.counterparties.len(), 13);
    assert_eq!(v.facts.days.len(), 2);
}

#[test]
fn the_view_carries_its_game_id() {
    assert_eq!(view(&[]).game_id, GameId::new("g1"));
}

// ── The case and the clients ────────────────────────────────────────────────────────────────

#[test]
fn the_case_header_is_the_fixture_case() {
    assert_eq!(
        view(&[]).case,
        CaseHeader {
            scenario_id: ScenarioId::new("fixture"),
            title: "Five on Fixture Street".into(),
            bank_name: "Fixture Bank".into(),
            country: "United Kingdom".into(),
            home_currency: Currency::GBP,
            briefing: "Word is that one of your five clients is moving money for a syndicate. \
                       Find them before the money's gone."
                .into(),
        }
    );
}

fn account(id: &str, number: &str) -> AccountView {
    AccountView {
        id: AccountId::new(id),
        number: number.into(),
        bank_name: "Fixture Bank".into(),
    }
}

#[test]
fn the_clients_are_a_to_e_in_order() {
    let clients: Vec<ClientId> = view(&[]).clients.into_iter().map(|c| c.id).collect();
    assert_eq!(clients, ids(&ALL));
}

#[test]
fn a_client_card_has_its_profile_its_kyc_card_and_every_account() {
    let v = view(&[]);
    assert_eq!(
        v.clients[1],
        ClientView {
            id: ClientId::new("B"),
            name: "Robin Testwell".into(),
            kind: ClientKind::Individual,
            category: None,
            description: "A personal current account.".into(),
            word_on_street:
                "Neighbours say Robin was seen leaving a card game with a thick envelope.".into(),
            expected: ExpectedActivity {
                daily_in: 70.0,
                daily_out: 50.0,
                formats: vec![PaymentFormat::Ach, PaymentFormat::CreditCard],
                counterparties: "An employer, a landlord and local shops.".into(),
                source_of_funds: "A monthly salary.".into(),
            },
            accounts: vec![account("acc_b1", "10-00-01 41000002")],
        }
    );
    // C's second account is on the card from the start, though it's first used on day 3: the
    // card's number of accounts is 2.
    assert_eq!(
        v.clients[2],
        ClientView {
            id: ClientId::new("C"),
            name: "Testmoor Athletic FC".into(),
            kind: ClientKind::Business,
            category: Some("football club".into()),
            description: "A lower-league football club, with a ground development fund.".into(),
            word_on_street:
                "Fans whisper that the chairman's loans to the club never get paid back.".into(),
            expected: ExpectedActivity {
                daily_in: 300.0,
                daily_out: 150.0,
                formats: vec![PaymentFormat::Ach],
                counterparties: "Local businesses that sponsor the club or rent its boxes.".into(),
                source_of_funds: "Sponsorship, box renewals and gate money.".into(),
            },
            accounts: vec![
                account("acc_c1", "10-00-01 41000003"),
                account("acc_c2", "10-00-01 41000004"),
            ],
        }
    );
}

// ── Ending days with no SAR ─────────────────────────────────────────────────────────────────

#[test]
fn day_3_offers_every_client_with_2_sars_left() {
    let v = view(&[end_day()]);
    assert_eq!(v.status, playing(3, Weekday::Saturday, 2));
    assert_eq!(open(&v), ids(&ALL));
    assert_eq!(v.version, 1);
    assert_eq!(v.banner, None);
    assert_released_through(&v, 28);
    assert_eq!(v.counterparties.len(), 16);
}

#[test]
fn day_4_offers_every_client_with_2_sars_left() {
    let v = view(&[end_day(), end_day()]);
    assert_eq!(v.status, playing(4, Weekday::Sunday, 2));
    assert_eq!(open(&v), ids(&ALL));
    assert_eq!(v.version, 2);
    assert_eq!(v.banner, None);
    assert_released_through(&v, 35);
    assert_eq!(v.counterparties.len(), 17);
}

#[test]
fn ending_days_2_3_and_4_lets_the_money_go() {
    let v = view(&[end_day(), end_day(), end_day()]);
    assert_eq!(v.status, ended(Outcome::MoneyGone, 4));
    assert_eq!(v.version, 3);
    assert_eq!(v.sars, vec![]);
    assert_eq!(v.resolved, vec![]);
    assert_eq!(v.banner, None);
    // Day 5 is the debrief's: an ended view still stops at the last day played.
    assert_released_through(&v, 35);
    assert_eq!(v.counterparties.len(), 17);
}

// ── Caught ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_sar_on_e_at_the_end_of_day_2_catches_them() {
    let v = view(&[sar("E")]);
    assert_eq!(v.status, ended(Outcome::Caught, 2));
    assert_eq!(v.version, 1);
    assert_eq!(v.sars, vec![sar_view(1, 2, "E", SarResult::Launderer)]);
    // A SAR on the launderer resolves nobody: E stays among the clients.
    assert_eq!(v.resolved, vec![]);
    assert_eq!(open(&v), ids(&ALL));
    assert_eq!(v.banner, e_is_the_launderer());
    assert_released_through(&v, 18);
}

#[test]
fn a_sar_on_e_at_the_end_of_day_4_catches_them_just_in_time() {
    let v = view(&[end_day(), end_day(), sar("E")]);
    assert_eq!(v.status, caught_just_in_time());
    assert_eq!(v.sars, vec![sar_view(1, 4, "E", SarResult::Launderer)]);
    assert_eq!(v.resolved, vec![]);
    assert_released_through(&v, 35);
}

#[test]
fn a_sar_view_keeps_its_reason() {
    let with_reason = Decision {
        reason: "strangers paying in once".into(),
        ..decision("E", DecisionKind::Sar)
    };
    let v = view(&[decide(&[with_reason])]);
    assert_eq!(v.sars[0].reason, "strangers paying in once");
}

// ── A wrong SAR on C at the end of day 2 ────────────────────────────────────────────────────

fn after_wrong_sar_on_c() -> Vec<Action> {
    vec![sar("C")]
}

fn then(actions: &[Action]) -> Vec<Action> {
    let mut all = after_wrong_sar_on_c();
    all.extend_from_slice(actions);
    all
}

#[test]
fn a_wrong_sar_on_c_shows_the_banner_on_day_3_with_1_sar_left() {
    let v = view(&after_wrong_sar_on_c());
    assert_eq!(v.status, playing(3, Weekday::Saturday, 1));
    assert_eq!(v.version, 1);
    assert_eq!(v.banner, came_back_clean(TESTMOOR));
    assert_eq!(open(&v), ids(&["A", "B", "D", "E"]));
    assert_eq!(v.resolved, vec![resolved("C", TESTMOOR, 2)]);
    assert_eq!(v.sars, vec![sar_view(1, 2, "C", SarResult::Innocent)]);
}

#[test]
fn a_cleared_client_has_no_transactions_facts_or_counterparties_in_the_view() {
    let v = view(&after_wrong_sar_on_c());
    // t01–t28 less C's; C traded with no other client.
    assert_released_through_except(&v, 28, &C_TXNS);
    // EXPECTED.md's 16 through day 3, less C's four senders b1–b4.
    assert_eq!(v.counterparties.len(), 12);
    for sender in ["acc_x_b1", "acc_x_b2", "acc_x_b3", "acc_x_b4"] {
        assert!(
            !v.counterparties
                .iter()
                .any(|c| c.account.as_str() == sender),
            "{sender}"
        );
    }
    let daily: Vec<ClientId> = v.facts.daily.iter().map(|d| d.client.clone()).collect();
    assert_eq!(daily, ids(&["A", "B", "D", "E"]));
    assert!(v.facts.first_seen.iter().all(|f| f.client.as_str() != "C"));
}

#[test]
fn then_a_sar_on_a_runs_out_of_sars() {
    let v = view(&then(&[sar("A")]));
    assert_eq!(v.status, ended(Outcome::OutOfSars, 3));
    assert_eq!(v.version, 2);
    assert_eq!(
        v.sars,
        vec![
            sar_view(1, 2, "C", SarResult::Innocent),
            sar_view(2, 3, "A", SarResult::Innocent),
        ]
    );
    assert_eq!(
        v.resolved,
        vec![resolved("C", TESTMOOR, 2), resolved("A", BAKERY, 3)]
    );
    assert_eq!(v.banner, came_back_clean(BAKERY));
}

#[test]
fn then_a_sar_on_e_catches_them() {
    // Day 3 isn't the last day of play, so there's no near miss to tell.
    let v = view(&then(&[sar("E")]));
    assert_eq!(v.status, ended(Outcome::Caught, 3));
    assert_eq!(
        v.sars,
        vec![
            sar_view(1, 2, "C", SarResult::Innocent),
            sar_view(2, 3, "E", SarResult::Launderer),
        ]
    );
    assert_eq!(v.resolved, vec![resolved("C", TESTMOOR, 2)]);
    assert_eq!(v.banner, e_is_the_launderer());
}

#[test]
fn then_the_banner_is_gone_the_morning_after_next() {
    let v = view(&then(&[end_day()]));
    assert_eq!(v.banner, None);
    assert_eq!(open(&v), ids(&["A", "B", "D", "E"]));
    assert_eq!(v.status, playing(4, Weekday::Sunday, 1));
}

#[test]
fn then_ending_days_3_and_4_lets_the_money_go() {
    let v = view(&then(&[end_day(), end_day()]));
    assert_eq!(v.status, ended(Outcome::MoneyGone, 4));
    assert_eq!(v.sars, vec![sar_view(1, 2, "C", SarResult::Innocent)]);
    assert_eq!(open(&v), ids(&["A", "B", "D", "E"]));
    assert_eq!(v.banner, None);
}

// ── Money gone after a wrong first SAR on day 4 ─────────────────────────────────────────────

#[test]
fn a_wrong_first_sar_on_day_4_lets_the_money_go_with_no_extra_day() {
    let v = view(&[end_day(), end_day(), sar("D")]);
    assert_eq!(v.status, ended(Outcome::MoneyGone, 4));
    assert_eq!(v.sars, vec![sar_view(1, 4, "D", SarResult::Innocent)]);
    assert_eq!(open(&v), ids(&["A", "B", "C", "E"]));
    // D's transactions: t02, t06, t09, t17, t20, t27, t32, t34 and the school trip, t38–t41.
    assert_released_through_except(&v, 35, &[2, 6, 9, 17, 20, 27, 32, 34, 38, 39, 40, 41]);
    assert_eq!(v.banner, came_back_clean("Test Travel"));
}

// ── Give up ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn giving_up_ends_the_game_on_that_day() {
    let cases: [(Vec<Action>, Day, u8); 3] = [
        (vec![give_up()], 2, 18),
        (vec![end_day(), give_up()], 3, 28),
        (vec![end_day(), end_day(), give_up()], 4, 35),
    ];
    for (actions, day, last_txn) in cases {
        let v = view(&actions);
        assert_eq!(v.status, ended(Outcome::GaveUp, day), "{actions:?}");
        assert_eq!(v.banner, None);
        assert_released_through(&v, last_txn);
    }
}

#[test]
fn giving_up_after_a_wrong_sar_keeps_it_cleared_and_drops_the_banner() {
    let v = view(&then(&[give_up()]));
    assert_eq!(v.status, ended(Outcome::GaveUp, 3));
    assert_eq!(v.resolved, vec![resolved("C", TESTMOOR, 2)]);
    assert_eq!(v.banner, None);
}

// ── Closes ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_close_moves_the_client_to_the_resolved_list_and_uses_no_sar() {
    let v = view(&[close("B")]);
    assert_eq!(v.status, playing(3, Weekday::Saturday, 2));
    assert_eq!(open(&v), ids(&["A", "C", "D", "E"]));
    assert_eq!(v.resolved, vec![resolved("B", ROBIN, 2)]);
    assert_eq!(v.sars, vec![]);
    // A close has no result to tell in the morning.
    assert_eq!(v.banner, None);
}

#[test]
fn a_closed_client_paying_an_open_one_is_still_named() {
    let v = view(&[close("B")]);
    // B's own t03 and t23 go; t24 (B pays A, day 3) stays on A's tab.
    assert_released_through_except(&v, 28, &[3, 23]);
    // EXPECTED.md's 16 through day 3, less employer and landlord, plus B's account under B's name.
    assert_eq!(v.counterparties.len(), 15);
    assert!(v.counterparties.contains(&CounterpartyView {
        account: AccountId::new("acc_b1"),
        name: ROBIN.into(),
        number: "10-00-01 41000002".into(),
        bank_name: "Fixture Bank".into(),
    }));
    // A still met B on day 3.
    assert!(
        v.facts
            .first_seen
            .iter()
            .any(|f| f.client.as_str() == "A" && f.counterparty.as_str() == "acc_b1" && f.day == 3)
    );
}

#[test]
fn an_open_clients_account_is_never_a_counterparty() {
    // With B open, t24 shows B's account on B's tab, not as a counterparty.
    let v = view(&[end_day()]);
    assert!(
        !v.counterparties
            .iter()
            .any(|c| c.account.as_str() == "acc_b1")
    );
}

#[test]
fn closes_and_a_sar_the_same_night_resolve_in_batch_order() {
    let v = view(&[decide(&[
        decision("D", DecisionKind::Close),
        decision("C", DecisionKind::Sar),
        decision("A", DecisionKind::Close),
    ])]);
    assert_eq!(open(&v), ids(&["B", "E"]));
    assert_eq!(
        v.resolved,
        vec![
            resolved("D", "Test Travel", 2),
            resolved("C", TESTMOOR, 2),
            resolved("A", BAKERY, 2),
        ]
    );
    assert_eq!(v.banner, came_back_clean(TESTMOOR));
}

#[test]
fn closing_e_plays_on_like_any_close() {
    // A close reveals nothing: E leaves the tabs as an innocent client would.
    let v = view(&[end_day(), close("E")]);
    assert_eq!(v.status, playing(4, Weekday::Sunday, 2));
    assert_eq!(v.version, 2);
    assert_eq!(open(&v), ids(&["A", "B", "C", "D"]));
    assert_eq!(v.resolved, vec![resolved("E", FIXTURE_SCHOOL, 3)]);
    assert_eq!(v.banner, None);
}

#[test]
fn after_closing_e_the_last_day_ends_as_closed_the_launderer() {
    let v = view(&[close("E"), end_day(), end_day()]);
    assert_eq!(v.status, ended(Outcome::ClosedLaunderer, 4));
    assert_eq!(v.version, 3);
    assert_eq!(v.resolved, vec![resolved("E", FIXTURE_SCHOOL, 2)]);
    assert_eq!(v.sars, vec![]);
}

#[test]
fn closing_e_beside_a_wrong_sar_plays_on_until_the_sars_run_out() {
    let batch = decide(&[
        decision("C", DecisionKind::Sar),
        decision("E", DecisionKind::Close),
    ]);
    let v = view(std::slice::from_ref(&batch));
    assert_eq!(v.status, playing(3, Weekday::Saturday, 1));
    assert_eq!(v.banner, came_back_clean(TESTMOOR));
    assert_eq!(open(&v), ids(&["A", "B", "D"]));
    let v = view(&[batch, sar("A")]);
    assert_eq!(v.status, ended(Outcome::ClosedLaunderer, 3));
    assert_eq!(
        v.sars,
        vec![
            sar_view(1, 2, "C", SarResult::Innocent),
            sar_view(2, 3, "A", SarResult::Innocent)
        ]
    );
}
