//! The game view on the fixture (DESIGN.md §6.5). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md` ("The queue", "The state machine on the fixture",
//! "Released transactions", "First appearance of each counterparty", the weekdays in "Setup") and,
//! for the case header and client cards, from `v1.json` read by hand.

mod common;

use common::{
    close, days, edited, give_up, play, prepared, report, seeing, start, view, view_on, watch,
};
use game::view::{
    AccountView, CaseHeader, ClientView, CounterpartyView, GameView, Status, Verdict,
};
use game::{Action, GameId, Outcome, build_view};
use scenario::{
    AccountId, ClientId, ClientKind, Currency, ExpectedActivity, PaymentFormat, ScenarioId, Weekday,
};

fn txns(view: &GameView) -> Vec<&str> {
    view.transactions.iter().map(|t| t.id.as_str()).collect()
}

/// Day 1 with everyone kept.
fn day_1_kept() -> [Action; 5] {
    [start(), watch("A"), watch("D"), watch("B"), watch("E")]
}

// ── Where the game stands ───────────────────────────────────────────────────────────────────

#[test]
fn a_new_game_shows_the_day_and_how_many_are_waiting_and_nobody() {
    let v = view(&[]);
    assert_eq!(
        v.status,
        Status::Playing {
            day: 1,
            weekday: Weekday::Thursday,
            started: false,
            waiting: 4,
            reports_left: 2,
            can_report: true,
        }
    );
    assert_eq!(v.client, None);
    assert_eq!((v.news, v.past), (vec![], vec![]));
    assert!(v.alerts.is_empty() && v.transactions.is_empty() && v.counterparties.is_empty());
    assert!(v.facts.daily.is_empty() && v.facts.first_seen.is_empty());
}

#[test]
fn a_started_day_shows_the_client_in_front_and_how_many_are_behind_them() {
    let v = view(&[start()]);
    assert_eq!(v.client.map(|c| c.id), Some(ClientId::new("A")));
    let status = |actions: &[Action]| match view(actions).status {
        Status::Playing {
            day,
            started,
            waiting,
            ..
        } => (day, started, waiting),
        Status::Ended { .. } => panic!("still playing"),
    };
    assert_eq!(status(&[start()]), (1, true, 3));
    assert_eq!(status(&[start(), close("A")]), (1, true, 2));
    assert_eq!(status(&day_1_kept()[..4]), (1, true, 0));
    // A, D, E and C.
    assert_eq!(status(&day_1_kept()), (2, false, 4));
}

#[test]
fn a_report_uses_up_the_day() {
    let reports = |actions: &[Action]| match view(actions).status {
        Status::Playing {
            reports_left,
            can_report,
            ..
        } => (reports_left, can_report),
        Status::Ended { .. } => panic!("still playing"),
    };
    let day_1 = [start(), report("A"), watch("D"), watch("B"), watch("E")];
    assert_eq!(reports(&day_1[..1]), (2, true));
    assert_eq!(reports(&day_1[..2]), (1, false));
    assert_eq!(reports(&day_1), (1, true));
}

// ── The client in front ─────────────────────────────────────────────────────────────────────

#[test]
fn a_view_holds_only_the_client_in_fronts_transactions_through_the_day() {
    // A's £1,000 to the mill and £100 in, a day.
    assert_eq!(txns(&view(&[start()])), ["t01", "t07"]);
    // D's through day 3, its school trip in place by time.
    assert_eq!(
        txns(&seeing(prepared(), 3, "D")),
        ["t02", "t06", "t09", "t17", "t20", "t38", "t39", "t27"]
    );
    let c = seeing(prepared(), 2, "C");
    assert_eq!(txns(&c), ["t10", "t11", "t12", "t13"]);
    assert_eq!(c.counterparties.len(), 4);
    let of_c = |client: &ClientId| client.as_str() == "C";
    assert!(c.facts.daily.iter().all(|d| of_c(&d.client)));
    assert!(c.facts.first_seen.iter().all(|f| of_c(&f.client)));
    assert_eq!(c.facts.days.len(), 2);
}

#[test]
fn another_client_who_paid_them_is_named() {
    // B paid A on day 3 (t24).
    let a = seeing(prepared(), 3, "A");
    assert!(a.counterparties.contains(&CounterpartyView {
        account: AccountId::new("acc_b1"),
        name: "Robin Testwell".into(),
        number: "10-00-01 41000002".into(),
        bank_name: "Fixture Bank".into(),
    }));
    // Nobody's own account is a counterparty of theirs.
    let own = |c: &CounterpartyView| c.account.as_str() == "acc_a1";
    assert!(!a.counterparties.iter().any(own));
}

#[test]
fn what_the_player_decided_on_them_before_is_listed_by_decision() {
    let twice_kept = days([
        &day_1_kept(),
        &[start(), watch("A"), watch("D"), watch("E"), watch("C")],
        &[start()],
    ]);
    assert_eq!(
        view(&twice_kept).past,
        ["You kept watching them on days 1 and 2."]
    );
    // D, closed on day 2, is back on day 3 behind A, E and B.
    let closed = days([
        &day_1_kept(),
        &[start(), watch("A"), close("D"), watch("E"), watch("C")],
        &[start(), watch("A"), watch("E"), watch("B")],
    ]);
    assert_eq!(
        view(&closed).past,
        [
            "You kept watching them on day 1.",
            "You closed them on day 2."
        ]
    );
    // A, reported on day 1, is back on day 3 behind D and E.
    let reported = days([
        &[start(), report("A"), watch("D"), watch("B"), watch("E")],
        &[start(), watch("D"), watch("E"), watch("C")],
        &[start(), watch("D"), watch("E")],
    ]);
    assert_eq!(view(&reported).past, ["You reported them on day 1."]);
}

fn account(id: &str, number: &str) -> AccountView {
    AccountView {
        id: AccountId::new(id),
        number: number.into(),
        bank_name: "Fixture Bank".into(),
    }
}

#[test]
fn a_client_has_their_kyc_card_and_every_account() {
    // C's second account is on the card before it's first used, on day 3.
    assert_eq!(
        seeing(prepared(), 2, "C").client,
        Some(ClientView {
            id: ClientId::new("C"),
            name: "Testmoor Athletic FC".into(),
            kind: ClientKind::Business,
            category: Some("football club".into()),
            description: "A lower-league football club, with a ground development fund.".into(),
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
        })
    );
}

// ── News ────────────────────────────────────────────────────────────────────────────────────

#[test]
fn each_decisions_result_is_told_above_the_next_client() {
    assert_eq!(
        view(&[start(), watch("A")]).news,
        ["You're keeping watch on Test Street Bakery."]
    );
    assert_eq!(
        view(&[start(), close("A")]).news,
        ["You closed Test Street Bakery: 1 alert, 1 point."]
    );
    assert_eq!(
        view(&[start(), report("A")]).news,
        [
            "You reported Test Street Bakery: nothing illegal in what you've seen so far. You \
             have 1 report left."
        ]
    );
}

#[test]
fn a_close_counts_every_alert_it_settles() {
    // D on day 3: al_2, al_8, al_9 and al_10. B is the last that day.
    let v = view(&days([
        &day_1_kept(),
        &[start(), watch("A"), watch("D"), watch("E"), watch("C")],
        &[start(), watch("A"), close("D")],
    ]));
    assert_eq!(v.news, ["You closed Test Travel: 4 alerts, 4 points."]);
}

#[test]
fn a_new_day_tells_who_left_by_themselves() {
    // B's alert stopped.
    let day_2 = view(&day_1_kept());
    assert_eq!(
        day_2.news,
        [
            "You're keeping watch on Fixture School of Motoring.",
            "Robin Testwell's alerts have stopped, so they're off your desk.",
        ]
    );
    // It's told once.
    assert!(view(&days([&day_1_kept(), &[start()]])).news.is_empty());
    // Nobody is missed who was closed.
    let closed = [start(), watch("A"), watch("D"), close("B"), watch("E")];
    assert_eq!(view(&closed).news.len(), 1);
}

#[test]
fn several_who_left_are_told_together_and_so_are_days_with_nobody() {
    // Only A and B's alerts of day 1, and a made-up one of D's on day 4.
    let quiet = edited(|s| {
        s.alerts
            .retain(|a| matches!(a.id.as_str(), "al_1" | "al_3"));
        let mut later = s.alerts[0].clone();
        later.id = scenario::AlertId::new("al_later");
        later.client = ClientId::new("D");
        later.updates.drain(..3);
        later.updates.truncate(1);
        // Counting nothing, it's open only on the day it opens.
        s.alerts[0].updates.truncate(1);
        s.alerts[0].updates[0].txns.clear();
        s.alerts.push(later);
    });
    let game = common::play_on(&quiet, &[start(), watch("A"), watch("B")]);
    assert_eq!(
        view_on(&quiet, &game).news,
        [
            "You're keeping watch on Robin Testwell.",
            "The alerts on Test Street Bakery and Robin Testwell have stopped, so they're off \
             your desk.",
            "Nobody came in on days 2 and 3.",
        ]
    );
}

#[test]
fn a_case_that_opens_quietly_says_so() {
    let quiet = edited(|s| s.alerts.retain(|a| a.updates[0].day > 1));
    let v = view_on(&quiet, &game::Game::start(&quiet));
    assert_eq!(v.news, ["Nobody came in on day 1."]);
}

// ── The end ─────────────────────────────────────────────────────────────────────────────────

fn words(headline: &str, detail: &str) -> Verdict {
    Verdict {
        headline: headline.into(),
        detail: detail.into(),
    }
}

/// DESIGN.md §2.2's words.
#[test]
fn each_ending_has_its_verdict() {
    for (outcome, verdict) in [
        (
            Outcome::Caught,
            words(
                "You caught the launderer",
                "Your report went in before the money got away.",
            ),
        ),
        (
            Outcome::ClosedLaunderer,
            words(
                "You closed the launderer",
                "The money was already moving, and nobody is watching it now.",
            ),
        ),
        (
            Outcome::OutOfReports,
            words(
                "You're out of reports",
                "Both went to innocent clients, and the launderer got away.",
            ),
        ),
        (
            Outcome::MoneyGone,
            words(
                "The money's gone",
                "The launderer cashed out before you reported them.",
            ),
        ),
        (
            Outcome::GaveUp,
            words(
                "You gave up",
                "The case is closed, and the launderer got away.",
            ),
        ),
    ] {
        assert_eq!(Verdict::from(outcome), verdict, "{outcome:?}");
    }
}

#[test]
fn an_ended_game_shows_the_verdict_and_no_client() {
    let v = view(&days([&day_1_kept(), &[start(), give_up()]]));
    assert_eq!(
        v.status,
        Status::Ended {
            outcome: Outcome::GaveUp,
            last_day: 2,
            verdict: Outcome::GaveUp.into(),
            near_miss: None,
        }
    );
    assert_eq!(v.client, None);
    assert!(v.news.is_empty() && v.past.is_empty() && v.transactions.is_empty());
}

#[test]
fn a_catch_on_the_last_day_says_how_close_it_was() {
    let until_day_4 = days([
        &day_1_kept(),
        &[start(), watch("A"), watch("D"), watch("E"), watch("C")],
        &[start(), watch("A"), watch("D"), watch("E"), watch("B")],
        &[start(), watch("A"), watch("D")],
    ]);
    let near_miss = |actions: &[Action]| match view(actions).status {
        Status::Ended { near_miss, .. } => near_miss,
        Status::Playing { .. } => panic!("the game is over"),
    };
    assert_eq!(
        near_miss(&days([&until_day_4, &[report("E")]])).as_deref(),
        Some("You reported them on day 4. The last payment was due out at 00:50 the next day.")
    );
    assert_eq!(near_miss(&days([&until_day_4, &[close("E")]])), None);
    let early = [start(), watch("A"), watch("D"), watch("B"), report("E")];
    assert_eq!(near_miss(&early), None);
}

// ── The case ────────────────────────────────────────────────────────────────────────────────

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
            briefing: "Word is that one of your clients is moving money for a syndicate. Find \
                       them before the money's gone."
                .into(),
        }
    );
}

#[test]
fn a_view_carries_the_id_and_version_it_is_given() {
    let v = build_view(prepared(), &GameId::new("g7"), 7, &play(&[]));
    assert_eq!((v.game_id, v.version), (GameId::new("g7"), 7));
}
