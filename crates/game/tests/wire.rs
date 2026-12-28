//! The JSON wire format of actions and views (DESIGN.md §6.4–6.5). The expected JSON is written
//! out by hand: it's the contract with the web app, and stored actions are replayed from it.

use game::view::*;
use game::{Action, Decision, DecisionKind, GameId, Outcome, SarResult};
use scenario::{
    AccountId, AlertId, AlertRule, ClientId, ClientKind, Currency, ExpectedActivity, GuideDecision,
    GuideStep, Light, PaymentFormat, ScenarioId, TxnId, Weekday,
};
use serde_json::{Value, json};

fn to_value<T: serde::Serialize>(t: &T) -> Value {
    serde_json::to_value(t).unwrap()
}

// ── Actions ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn actions_read_the_api_shapes() {
    let parse = |s: &str| serde_json::from_str::<Action>(s).unwrap();
    assert_eq!(
        parse(r#"{ "type": "end_day", "decisions": [] }"#),
        Action::EndDay { decisions: vec![] }
    );
    assert_eq!(parse(r#"{ "type": "give_up" }"#), Action::GiveUp {});
    // DESIGN.md §6.4's example.
    assert_eq!(
        parse(
            r#"{ "type": "end_day", "decisions": [
                { "client": "A", "decision": "close", "reason": "same supplier both days" },
                { "client": "E", "decision": "sar", "reason": "strangers paying in once" }
            ] }"#
        ),
        Action::EndDay {
            decisions: vec![
                Decision {
                    client: ClientId::new("A"),
                    decision: DecisionKind::Close,
                    reason: "same supplier both days".into(),
                },
                Decision {
                    client: ClientId::new("E"),
                    decision: DecisionKind::Sar,
                    reason: "strangers paying in once".into(),
                },
            ]
        }
    );
}

#[test]
fn actions_are_stored_in_the_api_shape() {
    assert_eq!(
        to_value(&Action::EndDay { decisions: vec![] }),
        json!({ "type": "end_day", "decisions": [] })
    );
    assert_eq!(to_value(&Action::GiveUp {}), json!({ "type": "give_up" }));
    assert_eq!(
        to_value(&Action::EndDay {
            decisions: vec![Decision {
                client: ClientId::new("E"),
                decision: DecisionKind::Sar,
                reason: "fan-in".into(),
            }]
        }),
        json!({ "type": "end_day", "decisions": [{ "client": "E", "decision": "sar", "reason": "fan-in" }] })
    );
}

#[test]
fn the_old_actions_are_refused() {
    // DECISIONS.md, "Contract (M0)": games stored before the batch were wiped, not read.
    let parse = |s: &str| serde_json::from_str::<Action>(s);
    assert!(parse(r#"{ "type": "end_day" }"#).is_err());
    assert!(parse(r#"{ "type": "file_sar", "client": "D", "reason": "x" }"#).is_err());
}

#[test]
fn a_decision_needs_its_client_kind_and_reason_and_nothing_else() {
    let parse = |d: &str| {
        serde_json::from_str::<Action>(&format!(r#"{{ "type": "end_day", "decisions": [{d}] }}"#))
    };
    assert!(parse(r#"{ "client": "A", "decision": "close", "reason": "x" }"#).is_ok());
    assert!(parse(r#"{ "client": "A", "decision": "close" }"#).is_err());
    assert!(parse(r#"{ "client": "A", "decision": "close", "reason": null }"#).is_err());
    assert!(parse(r#"{ "client": "A", "reason": "x" }"#).is_err());
    assert!(parse(r#"{ "decision": "sar", "reason": "x" }"#).is_err());
    assert!(parse(r#"{ "client": "A", "decision": "edd", "reason": "x" }"#).is_err());
    assert!(parse(r#"{ "client": "A", "decision": "sar", "reason": "x", "day": 9 }"#).is_err());
}

#[test]
fn unknown_actions_and_fields_are_refused() {
    assert!(serde_json::from_str::<Action>(r#"{ "type": "next_day" }"#).is_err());
    assert!(
        serde_json::from_str::<Action>(r#"{ "type": "end_day", "decisions": [], "day": 9 }"#)
            .is_err()
    );
    assert!(serde_json::from_str::<Action>(r#"{ "type": "give_up", "day": 9 }"#).is_err());
}

#[test]
fn outcomes_and_sar_results_are_snake_case() {
    let outcomes = [
        Outcome::Caught,
        Outcome::ClosedLaunderer,
        Outcome::OutOfSars,
        Outcome::MoneyGone,
        Outcome::GaveUp,
    ];
    assert_eq!(
        to_value(&outcomes),
        json!([
            "caught",
            "closed_launderer",
            "out_of_sars",
            "money_gone",
            "gave_up"
        ])
    );
    assert_eq!(
        to_value(&[SarResult::Innocent, SarResult::Launderer]),
        json!(["innocent", "launderer"])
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
        word_on_street: "Seen at a card game.".into(),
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
        client: Some(ClientId::new("B")),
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
        decision: Some(GuideDecision::Close {
            reason: "salary".into(),
        }),
        button: "Close".into(),
    }
}

/// The fixture's view on the morning of day 2 would be much bigger; this is a cut-down one with
/// one of each element, enough to pin every field name and tag.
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
        sars: vec![SarView {
            index: 1,
            day: 2,
            client: ClientId::new("D"),
            result: SarResult::Innocent,
            reason: "burst".into(),
        }],
        banner: Some(SarBanner {
            result: SarResult::Innocent,
            text: "Your SAR on Test Travel came back clean.".into(),
        }),
        clients: vec![sample_client()],
        resolved: vec![ResolvedView {
            client: ClientId::new("D"),
            name: "Test Travel".into(),
            day: 2,
            reason: "burst".into(),
        }],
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
        guide: Some(vec![sample_step()]),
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
                "decision": { "kind": "close", "reason": "salary" },
                "button": "Close"
    })
}

#[test]
fn a_playing_view_has_this_shape() {
    let view = sample_view(Status::Playing {
        day: 2,
        weekday: Weekday::Friday,
        sars_left: 1,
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
                "sars_left": 1
            },
            "sars": [{ "index": 1, "day": 2, "client": "D", "result": "innocent", "reason": "burst" }],
            "banner": { "result": "innocent", "text": "Your SAR on Test Travel came back clean." },
            "clients": [{
                "id": "B",
                "name": "Robin Testwell",
                "kind": "individual",
                "category": null,
                "description": "A personal current account.",
                "word_on_street": "Seen at a card game.",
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
            }],
            "resolved": [{ "client": "D", "name": "Test Travel", "day": 2, "reason": "burst" }],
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
            },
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

#[test]
fn a_view_with_no_banner_says_null() {
    let mut view = sample_view(Status::Playing {
        day: 1,
        weekday: Weekday::Thursday,
        sars_left: 2,
    });
    view.banner = None;
    assert_eq!(to_value(&view)["banner"], Value::Null);
}

// ── The debrief ─────────────────────────────────────────────────────────────────────────────

#[test]
fn feedback_states_have_this_shape() {
    assert_eq!(
        to_value(&Feedback::NotNeeded),
        json!({ "status": "not_needed" })
    );
    assert_eq!(to_value(&Feedback::Pending), json!({ "status": "pending" }));
    assert_eq!(
        to_value(&Feedback::Failed { retries_left: 2 }),
        json!({ "status": "failed", "retries_left": 2 })
    );
    assert_eq!(
        to_value(&Feedback::Ready {
            sars: vec![SarFeedback {
                sar_index: 1,
                reasoning: Reasoning::PartlySound,
                feedback: "One day only.".into(),
            }],
            overall: "Look for change over days.".into(),
        }),
        json!({
            "status": "ready",
            "sars": [{ "sar_index": 1, "reasoning": "partly_sound", "feedback": "One day only." }],
            "overall": "Look for change over days."
        })
    );
    assert_eq!(
        to_value(&[Reasoning::Sound, Reasoning::PartlySound, Reasoning::Unsound]),
        json!(["sound", "partly_sound", "unsound"])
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
