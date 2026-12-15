//! The game view on the fixture (DESIGN.md §6.5). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md` ("The state machine on the fixture", "Released
//! transactions", "External counterparties in the view", the weekdays in "Setup") and, for the
//! case header, client cards and verdict lines, from `v1.json` read by hand.

mod common;

use common::{fixture, view_of};
use game::view::{AccountView, CaseHeader, ClientView, GameView, SarBanner, SarView, Status};
use game::{Action, Game, GameId, Outcome, Prepared, SarResult, build_view, replay};
use scenario::{
    AccountId, ClientId, ClientKind, Currency, Day, ScenarioId, TxnId, VerdictLine, Weekday,
};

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

fn ids(clients: &[&str]) -> Vec<ClientId> {
    clients.iter().map(|c| ClientId::new(*c)).collect()
}

const ALL: [&str; 6] = ["A", "B", "C", "D", "E", "F"];

/// The view after `actions`, every one of which must be accepted.
fn view(actions: &[Action]) -> GameView {
    view_of(&replay(fixture(), actions).expect("every action is legal"))
}

fn playing(day: Day, weekday: Weekday, sars_left: u8, candidates: &[&str]) -> Status {
    Status::Playing {
        day,
        weekday,
        sars_left,
        sar_candidates: ids(candidates),
    }
}

fn ended(outcome: Outcome, last_day: Day, verdict: &str) -> Status {
    Status::Ended {
        outcome,
        last_day,
        verdict: VerdictLine {
            text: verdict.into(),
            gloss: None,
        },
        due_out: None,
    }
}

/// Caught on day 3, the last day of play: the cash-out `t36` was due out at 00:40 on day 4.
fn caught_just_in_time() -> Status {
    Status::Ended {
        outcome: Outcome::Caught,
        last_day: 3,
        verdict: VerdictLine {
            text: CAUGHT.into(),
            gloss: None,
        },
        due_out: Some(40),
    }
}

const CAUGHT: &str = "Nicked. [leak:verdict-caught]";
const OUT_OF_SARS: &str = "Wrong 'un. [leak:verdict-out-of-sars]";
const MONEY_GONE: &str = "Done a runner. [leak:verdict-money-gone]";
const GAVE_UP: &str = "Fair enough. [leak:verdict-gave-up]";

fn sar_view(index: u8, day: Day, client: &str, result: SarResult) -> SarView {
    SarView {
        index,
        day,
        client: ClientId::new(client),
        result,
        reason: None,
    }
}

fn banner(client: &str, result: SarResult) -> Option<SarBanner> {
    Some(SarBanner {
        client: ClientId::new(client),
        result,
    })
}

/// The IDs of the view's transactions, which must be `t01` to `t{last}`.
fn assert_released_through(view: &GameView, last: u8) {
    let expected: Vec<TxnId> = (1..=last).map(|n| TxnId::new(format!("t{n:02}"))).collect();
    let actual: Vec<TxnId> = view.transactions.iter().map(|t| t.id.clone()).collect();
    assert_eq!(actual, expected);
}

// ── Day 1 ───────────────────────────────────────────────────────────────────────────────────

#[test]
fn day_1_offers_no_sar_candidates() {
    let v = view(&[]);
    assert_eq!(v.status, playing(1, Weekday::Thursday, 2, &[]));
    assert_eq!(v.version, 0);
    assert_eq!(v.sars, vec![]);
    assert_eq!(v.cleared, vec![]);
    assert_eq!(v.banner, None);
}

#[test]
fn day_1_shows_day_1_only() {
    let v = view(&[]);
    assert_released_through(&v, 9);
    assert_eq!(v.counterparties.len(), 9);
    assert_eq!(v.facts.days.len(), 1);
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
            title: "Six on Fixture Street".into(),
            bank_name: "Fixture Bank".into(),
            country: "United Kingdom".into(),
            home_currency: Currency::GBP,
            briefing: "Word is that one of your six clients is moving money for a syndicate. \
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
fn the_clients_are_a_to_f_in_order() {
    let clients: Vec<ClientId> = view(&[]).clients.into_iter().map(|c| c.id).collect();
    assert_eq!(clients, ids(&ALL));
}

#[test]
fn a_client_card_has_its_profile_and_every_account() {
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
            accounts: vec![account("acc_b1", "10-00-01 41000002")],
        }
    );
    // D's second account is on the card from day 1, though it's first used on day 3.
    assert_eq!(
        v.clients[3],
        ClientView {
            id: ClientId::new("D"),
            name: "Testmoor Athletic FC".into(),
            kind: ClientKind::Business,
            category: Some("football club".into()),
            description: "A lower-league football club, with a ground development fund.".into(),
            word_on_street:
                "Fans whisper that the chairman's loans to the club never get paid back.".into(),
            accounts: vec![
                account("acc_d1", "10-00-01 41000004"),
                account("acc_d2", "10-00-01 41000005"),
            ],
        }
    );
}

// ── Ending days with no SAR ─────────────────────────────────────────────────────────────────

#[test]
fn day_2_offers_every_client_with_2_sars_left() {
    let v = view(&[end_day()]);
    assert_eq!(v.status, playing(2, Weekday::Friday, 2, &ALL));
    assert_eq!(v.version, 1);
    assert_eq!(v.banner, None);
    assert_released_through(&v, 22);
    assert_eq!(v.counterparties.len(), 15);
}

#[test]
fn day_3_offers_every_client_with_2_sars_left() {
    let v = view(&[end_day(), end_day()]);
    assert_eq!(v.status, playing(3, Weekday::Saturday, 2, &ALL));
    assert_eq!(v.version, 2);
    assert_eq!(v.banner, None);
    assert_released_through(&v, 34);
    assert_eq!(v.counterparties.len(), 17);
}

#[test]
fn ending_days_1_2_and_3_lets_the_money_go() {
    let v = view(&[end_day(), end_day(), end_day()]);
    assert_eq!(v.status, ended(Outcome::MoneyGone, 3, MONEY_GONE));
    assert_eq!(v.version, 3);
    assert_eq!(v.sars, vec![]);
    assert_eq!(v.cleared, vec![]);
    assert_eq!(v.banner, None);
    // Day 4 is the debrief's: an ended view still stops at the last day played.
    assert_released_through(&v, 34);
    assert_eq!(v.counterparties.len(), 17);
}

// ── Caught ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_sar_on_c_at_the_end_of_day_2_catches_them() {
    let v = view(&[end_day(), sar("C")]);
    assert_eq!(v.status, ended(Outcome::Caught, 2, CAUGHT));
    assert_eq!(v.version, 2);
    assert_eq!(v.sars, vec![sar_view(1, 2, "C", SarResult::Launderer)]);
    assert_eq!(v.cleared, vec![]);
    assert_eq!(v.banner, None);
    assert_released_through(&v, 22);
}

#[test]
fn a_sar_on_c_at_the_end_of_day_3_catches_them() {
    let v = view(&[end_day(), end_day(), sar("C")]);
    assert_eq!(v.status, caught_just_in_time());
    assert_eq!(v.sars, vec![sar_view(1, 3, "C", SarResult::Launderer)]);
    assert_eq!(v.cleared, vec![]);
    assert_released_through(&v, 34);
}

#[test]
fn a_sar_view_keeps_its_reason() {
    let with_reason = Action::FileSar {
        client: ClientId::new("C"),
        reason: Some("strangers paying in once".into()),
    };
    let v = view(&[end_day(), with_reason]);
    assert_eq!(
        v.sars[0].reason.as_deref(),
        Some("strangers paying in once")
    );
}

// ── A wrong SAR on D at the end of day 2 ────────────────────────────────────────────────────

fn after_wrong_sar_on_d() -> Vec<Action> {
    vec![end_day(), sar("D")]
}

fn then(action: Action) -> Vec<Action> {
    let mut actions = after_wrong_sar_on_d();
    actions.push(action);
    actions
}

#[test]
fn a_wrong_sar_on_d_shows_the_banner_on_day_3_with_1_sar_left() {
    let v = view(&after_wrong_sar_on_d());
    assert_eq!(
        v.status,
        playing(3, Weekday::Saturday, 1, &["A", "B", "C", "E", "F"])
    );
    assert_eq!(v.version, 2);
    assert_eq!(v.banner, banner("D", SarResult::Innocent));
    assert_eq!(v.cleared, ids(&["D"]));
    assert_eq!(v.sars, vec![sar_view(1, 2, "D", SarResult::Innocent)]);
    assert_released_through(&v, 34);
}

#[test]
fn then_a_sar_on_a_runs_out_of_sars() {
    let v = view(&then(sar("A")));
    assert_eq!(v.status, ended(Outcome::OutOfSars, 3, OUT_OF_SARS));
    assert_eq!(v.version, 3);
    assert_eq!(
        v.sars,
        vec![
            sar_view(1, 2, "D", SarResult::Innocent),
            sar_view(2, 3, "A", SarResult::Innocent),
        ]
    );
    assert_eq!(v.cleared, ids(&["D", "A"]));
    assert_eq!(v.banner, None);
}

#[test]
fn then_a_sar_on_c_catches_them() {
    let v = view(&then(sar("C")));
    assert_eq!(v.status, caught_just_in_time());
    assert_eq!(
        v.sars,
        vec![
            sar_view(1, 2, "D", SarResult::Innocent),
            sar_view(2, 3, "C", SarResult::Launderer),
        ]
    );
    assert_eq!(v.cleared, ids(&["D"]));
    assert_eq!(v.banner, None);
}

#[test]
fn then_ending_day_3_lets_the_money_go() {
    let v = view(&then(end_day()));
    assert_eq!(v.status, ended(Outcome::MoneyGone, 3, MONEY_GONE));
    assert_eq!(v.sars, vec![sar_view(1, 2, "D", SarResult::Innocent)]);
    assert_eq!(v.cleared, ids(&["D"]));
    assert_eq!(v.banner, None);
}

// ── Money gone after a wrong first SAR on day 3 ─────────────────────────────────────────────

#[test]
fn a_wrong_first_sar_on_day_3_lets_the_money_go_with_no_extra_day() {
    let v = view(&[end_day(), end_day(), sar("E")]);
    assert_eq!(v.status, ended(Outcome::MoneyGone, 3, MONEY_GONE));
    assert_eq!(v.sars, vec![sar_view(1, 3, "E", SarResult::Innocent)]);
    assert_eq!(v.cleared, ids(&["E"]));
    assert_eq!(v.banner, None);
    assert_released_through(&v, 34);
}

// ── Give up ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn giving_up_ends_the_game_on_that_day() {
    let cases: [(Vec<Action>, Day, u8); 3] = [
        (vec![give_up()], 1, 9),
        (vec![end_day(), give_up()], 2, 22),
        (vec![end_day(), end_day(), give_up()], 3, 34),
    ];
    for (actions, day, last_txn) in cases {
        let v = view(&actions);
        assert_eq!(
            v.status,
            ended(Outcome::GaveUp, day, GAVE_UP),
            "{actions:?}"
        );
        assert_eq!(v.banner, None);
        assert_released_through(&v, last_txn);
    }
}

#[test]
fn giving_up_after_a_wrong_sar_keeps_it_cleared_and_drops_the_banner() {
    let v = view(&then(give_up()));
    assert_eq!(v.status, ended(Outcome::GaveUp, 3, GAVE_UP));
    assert_eq!(v.cleared, ids(&["D"]));
    assert_eq!(v.banner, None);
}

// ── The banner is for the next morning only ─────────────────────────────────────────────────

#[test]
fn the_banner_is_gone_the_morning_after_next() {
    // The fixture with the cash-out moved to day 5, so day 4 is played: a wrong SAR on D at
    // the end of day 2 shows on day 3's morning, not on day 4's.
    let mut longer = fixture().clone();
    longer.answer.cash_out_day = 5;
    let prepared = Prepared::new(longer);
    let game = replay(prepared.scenario(), &[end_day(), sar("D"), end_day()]).unwrap();
    assert!(matches!(game, Game::Playing { day: 4, .. }));
    let v = build_view(&prepared, &GameId::new("g1"), &game);
    assert_eq!(v.banner, None);
    assert_eq!(v.cleared, ids(&["D"]));
    assert_eq!(
        v.status,
        playing(4, Weekday::Sunday, 1, &["A", "B", "C", "E", "F"])
    );
}
