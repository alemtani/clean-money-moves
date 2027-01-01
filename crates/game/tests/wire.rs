//! The JSON wire format of actions and views (DESIGN.md §6.4–6.5). The expected JSON is written
//! out by hand: it's the contract with the web app, and stored actions are replayed from it.

use game::view::*;
use game::{Action, DayDecision, GameId, Millis, Outcome};
use scenario::queue::Decision;
use scenario::{
    AccountId, AlertId, AlertRule, ClientId, ClientKind, Currency, ExpectedActivity, GuideStep,
    Light, PaymentFormat, ScenarioId, TxnId, Weekday,
};
use serde_json::{Value, json};

fn to_value<T: serde::Serialize>(t: &T) -> Value {
    serde_json::to_value(t).unwrap()
}

// ── Actions ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn actions_read_and_are_stored_in_the_api_shapes() {
    let decided = |client: &str, decision, at| DayDecision {
        client: ClientId::new(client),
        decision,
        at: Millis(at),
    };
    for (action, shape) in [
        (
            Action::EndDay {
                started_at: Millis(1_798_761_600_000),
                decisions: vec![
                    decided("A", Decision::Watch, 1_798_761_610_000),
                    decided("D", Decision::Close, 1_798_761_620_000),
                    decided("B", Decision::Report, 1_798_761_630_000),
                ],
                ended_at: Millis(1_798_761_720_000),
            },
            json!({
                "type": "end_day",
                "started_at": 1_798_761_600_000_u64,
                "decisions": [
                    { "client": "A", "decision": "watch", "at": 1_798_761_610_000_u64 },
                    { "client": "D", "decision": "close", "at": 1_798_761_620_000_u64 },
                    { "client": "B", "decision": "report", "at": 1_798_761_630_000_u64 },
                ],
                "ended_at": 1_798_761_720_000_u64
            }),
        ),
        (Action::GiveUp {}, json!({ "type": "give_up" })),
    ] {
        assert_eq!(to_value(&action), shape);
        assert_eq!(serde_json::from_value::<Action>(shape).unwrap(), action);
    }
}

#[test]
fn anything_else_is_refused() {
    for json in [
        // The old flow's: its games are cleared, not read.
        r#"{ "type": "end_day", "decisions": [] }"#,
        r#"{ "type": "next_day" }"#,
        r#"{ "type": "give_up", "day": 9 }"#,
        r#"{ "type": "end_day", "started_at": 1, "decisions": [] }"#,
        r#"{ "type": "end_day", "started_at": 1, "decisions": [], "ended_at": 2, "day": 9 }"#,
        r#"{ "type": "end_day", "started_at": -1, "decisions": [], "ended_at": 2 }"#,
        r#"{ "type": "end_day", "started_at": 1, "ended_at": 2,
             "decisions": [{ "client": "A", "decision": "sar", "at": 1 }] }"#,
        r#"{ "type": "end_day", "started_at": 1, "ended_at": 2,
             "decisions": [{ "client": "A", "decision": "close", "at": 1, "reason": "x" }] }"#,
    ] {
        assert!(serde_json::from_str::<Action>(json).is_err(), "{json}");
    }
}

#[test]
fn outcomes_are_snake_case() {
    let outcomes = [
        Outcome::Caught,
        Outcome::ClosedLaunderer,
        Outcome::OutOfReports,
        Outcome::MoneyGone,
        Outcome::GaveUp,
    ];
    assert_eq!(
        to_value(&outcomes),
        json!([
            "caught",
            "closed_launderer",
            "out_of_reports",
            "money_gone",
            "gave_up"
        ])
    );
}

// ── The game view ───────────────────────────────────────────────────────────────────────────

/// Client B with one account and its KYC card.
fn sample_client() -> ClientView {
    ClientView {
        id: ClientId::new("B"),
        name: "Robin Testwell".into(),
        kind: ClientKind::Individual,
        category: None,
        description: "A personal current account.".into(),
        expected: ExpectedActivity {
            daily_in: 70.0,
            daily_out: 50.0,
            formats: vec![PaymentFormat::Ach, PaymentFormat::CreditCard],
            counterparties: "An employer and a landlord.".into(),
            source_of_funds: "A salary.".into(),
        },
        accounts: vec![AccountView {
            id: AccountId::new("acc_b1"),
            number: "10-00-01 41000002".into(),
            bank_name: "Fixture Bank".into(),
        }],
    }
}

fn sample_alert() -> AlertView {
    AlertView {
        id: AlertId::new("al_1"),
        client: ClientId::new("B"),
        rule: AlertRule::RapidMovement,
        updates: vec![AlertUpdateView {
            day: 1,
            minute: 540,
            change: AlertChange::Opened,
            txns: vec![TxnId::new("t04")],
            counted: vec![TxnId::new("t04")],
            singled_out: vec![TxnId::new("t04")],
            rationale: Rationale::RapidMovement {
                window_from: 1,
                window_to: 1,
                money_in_home: 12_500.0,
                money_out_home: 10_000.0,
                share_out: 0.8,
                min_share_out: 0.8,
                min_money_in_home: 10_000.0,
            },
        }],
    }
}

/// [`sample_alert`] on the wire.
fn sample_alert_json() -> Value {
    json!({
        "id": "al_1",
        "client": "B",
        "rule": "rapid_movement",
        "updates": [{
            "day": 1,
            "minute": 540,
            "change": "opened",
            "txns": ["t04"],
            "counted": ["t04"],
            "singled_out": ["t04"],
            "rationale": {
                "rule": "rapid_movement",
                "window_from": 1,
                "window_to": 1,
                "money_in_home": 12500.0,
                "money_out_home": 10000.0,
                "share_out": 0.8,
                "min_share_out": 0.8,
                "min_money_in_home": 10000.0
            }
        }]
    })
}

/// A guide's step with one of every light.
fn sample_step() -> GuideStep {
    GuideStep {
        client: ClientId::new("B"),
        through_day: 1,
        light: vec![
            Light::Card {},
            Light::Alert {
                rule: AlertRule::FunnelIn,
            },
            Light::Counterparty {
                name: "Testco Payroll".into(),
            },
            Light::Day { day: 1 },
            Light::Totals {},
            Light::Graph {},
        ],
        title: "Salary".into(),
        text: vec!["The same every month.".into()],
        question: Some("Enough?".into()),
        decision: Some(Decision::Close),
        button: "Close".into(),
    }
}

/// A cut-down view with one of each element, enough to pin every field name and tag.
fn sample_view(status: Status) -> GameView {
    GameView {
        game_id: GameId::new("g-1"),
        version: 3,
        case: CaseHeader {
            scenario_id: ScenarioId::new("fixture"),
            title: "Five on Fixture Street".into(),
            bank_name: "Fixture Bank".into(),
            country: "United Kingdom".into(),
            home_currency: Currency::GBP,
            briefing: "Find them.".into(),
        },
        status,
        news: vec!["You closed Test Travel: 1 alert, 1 point.".into()],
        queue: vec![sample_queued()],
        guide: Some(vec![sample_step()]),
    }
}

/// Client B, waiting to be seen.
fn sample_queued() -> QueuedClient {
    QueuedClient {
        client: sample_client(),
        past: vec!["You closed them on day 1.".into()],
        alerts: vec![sample_alert()],
        counterparties: vec![CounterpartyView {
            account: AccountId::new("acc_x_employer"),
            name: "Testco Payroll".into(),
            number: "20-11-02 52000002".into(),
            bank_name: "Northgate Test Bank".into(),
        }],
        transactions: vec![TxnView {
            id: TxnId::new("t04"),
            day: 1,
            minute: 540,
            from: AccountId::new("acc_x_employer"),
            to: AccountId::new("acc_b1"),
            amount_paid: 2000.0,
            currency_paid: Currency::GBP,
            amount_received: 2000.0,
            currency_received: Currency::GBP,
            home_paid: 2500.0,
            home_received: 2500.0,
            format: PaymentFormat::Ach,
            reference: "SALARY".into(),
            alerts: vec![AlertId::new("al_1")],
        }],
        facts: Facts {
            days: vec![DayInfo {
                day: 1,
                weekday: Weekday::Thursday,
            }],
            daily: vec![ClientDaily {
                client: ClientId::new("B"),
                days: vec![DailyTotals {
                    day: 1,
                    money_in_home: 2500.0,
                    money_out_home: 0.0,
                }],
            }],
            first_seen: vec![FirstSeen {
                client: ClientId::new("B"),
                counterparty: AccountId::new("acc_x_employer"),
                day: 1,
            }],
        },
    }
}

/// [`sample_step`] on the wire.
fn sample_step_json() -> serde_json::Value {
    json!({
                "client": "B",
                "through_day": 1,
                "light": [
                    { "part": "card" },
                    { "part": "alert", "rule": "funnel_in" },
                    { "part": "counterparty", "name": "Testco Payroll" },
                    { "part": "day", "day": 1 },
                    { "part": "totals" },
                    { "part": "graph" }
                ],
                "title": "Salary",
                "text": ["The same every month."],
                "question": "Enough?",
                "decision": "close",
                "button": "Close"
    })
}

fn sample_client_json() -> Value {
    json!({
        "id": "B",
        "name": "Robin Testwell",
        "kind": "individual",
        "category": null,
        "description": "A personal current account.",
        "expected": {
            "daily_in": 70.0,
            "daily_out": 50.0,
            "formats": ["ach", "credit_card"],
            "counterparties": "An employer and a landlord.",
            "source_of_funds": "A salary."
        },
        "accounts": [{
            "id": "acc_b1",
            "number": "10-00-01 41000002",
            "bank_name": "Fixture Bank"
        }]
    })
}

#[test]
fn a_playing_view_has_this_shape() {
    let view = sample_view(Status::Playing {
        day: 2,
        weekday: Weekday::Friday,
        reports_left: 1,
    });
    assert_eq!(
        to_value(&view),
        json!({
            "game_id": "g-1",
            "version": 3,
            "case": {
                "scenario_id": "fixture",
                "title": "Five on Fixture Street",
                "bank_name": "Fixture Bank",
                "country": "United Kingdom",
                "home_currency": "GBP",
                "briefing": "Find them."
            },
            "status": {
                "state": "playing",
                "day": 2,
                "weekday": "friday",
                "reports_left": 1
            },
            "news": ["You closed Test Travel: 1 alert, 1 point."],
            "queue": [{
                "client": sample_client_json(),
                "past": ["You closed them on day 1."],
                "alerts": [sample_alert_json()],
                "counterparties": [{
                    "account": "acc_x_employer",
                    "name": "Testco Payroll",
                    "number": "20-11-02 52000002",
                    "bank_name": "Northgate Test Bank"
                }],
                "transactions": [{
                    "id": "t04",
                    "day": 1,
                    "minute": 540,
                    "from": "acc_x_employer",
                    "to": "acc_b1",
                    "amount_paid": 2000.0, "currency_paid": "GBP",
                    "amount_received": 2000.0, "currency_received": "GBP",
                    "home_paid": 2500.0, "home_received": 2500.0,
                    "format": "ach",
                    "reference": "SALARY",
                    "alerts": ["al_1"]
                }],
                "facts": {
                    "days": [{ "day": 1, "weekday": "thursday" }],
                    "daily": [{
                        "client": "B",
                        "days": [{ "day": 1, "money_in_home": 2500.0, "money_out_home": 0.0 }]
                    }],
                    "first_seen": [{ "client": "B", "counterparty": "acc_x_employer", "day": 1 }]
                }
            }],
            "guide": [sample_step_json()]
        })
    );
}

#[test]
fn an_ended_status_carries_the_outcome_and_verdict() {
    let status = Status::Ended {
        outcome: Outcome::MoneyGone,
        last_day: 3,
        verdict: Verdict {
            headline: "The money's gone".into(),
            detail: "Too late.".into(),
        },
        near_miss: Some("Just in time.".into()),
    };
    assert_eq!(
        to_value(&status),
        json!({
            "state": "ended",
            "outcome": "money_gone",
            "last_day": 3,
            "verdict": { "headline": "The money's gone", "detail": "Too late." },
            "near_miss": "Just in time."
        })
    );
}

// ── The debrief ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_score_has_this_shape() {
    let score = Score {
        bracket: BracketRow {
            bracket: Bracket::Caught { attempt: 2, day: 4 },
            floor: 100,
        },
        clients: vec![ClientPoints {
            client: ClientId::new("A"),
            name: "Test Street Bakery".into(),
            points: 2,
        }],
        alerts_closed: 2,
        alerts_came_up: 9,
        total: 122,
    };
    assert_eq!(
        to_value(&score),
        json!({
            "bracket": { "bracket": { "kind": "caught", "attempt": 2, "day": 4 }, "floor": 100 },
            "clients": [{ "client": "A", "name": "Test Street Bakery", "points": 2 }],
            "alerts_closed": 2,
            "alerts_came_up": 9,
            "total": 122
        })
    );
    assert_eq!(
        to_value(&Bracket::NotCaught),
        json!({ "kind": "not_caught" })
    );
}

#[test]
fn flow_nodes_and_edges_have_this_shape() {
    let flow = FlowGraph {
        nodes: vec![FlowNode {
            account: AccountId::new("acc_h_u1"),
            label: "Upstream Holder".into(),
            role: FlowRole::Hidden,
        }],
        edges: vec![FlowEdge {
            from: AccountId::new("acc_h_u1"),
            to: AccountId::new("acc_x_s2"),
            day: 1,
            minute: 1380,
            amount_home: 1562.5,
            visible: false,
        }],
    };
    assert_eq!(
        to_value(&flow),
        json!({
            "nodes": [{ "account": "acc_h_u1", "label": "Upstream Holder", "role": "hidden" }],
            "edges": [{
                "from": "acc_h_u1", "to": "acc_x_s2", "day": 1, "minute": 1380,
                "amount_home": 1562.5, "visible": false
            }]
        })
    );
    assert_eq!(
        to_value(&[
            FlowRole::Launderer,
            FlowRole::Counterparty,
            FlowRole::Hidden
        ]),
        json!(["launderer", "counterparty", "hidden"])
    );
}
