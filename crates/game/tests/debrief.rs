//! The debrief on the fixture (PRD §3.9, DESIGN.md §6.7). It carries only what the debrief screen
//! shows, with every choice made here: the launderer's transactions and their counterparties. The
//! trail and the other clients are in `trail.rs`. Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md` ("Setup", "Released transactions", "First appearance of
//! each counterparty", "The state machine on the fixture") and the answer key, accounts and rates in
//! `v1.json`, read by hand.

mod common;

use common::{close, days, give_up, play, prepared, report, start, watch};
use game::view::{CashOut, DebriefView, FlowEdge, FlowGraph, FlowNode, FlowRole, TxnView};
use game::{Action, GameId, Outcome, brackets, build_debrief, score};
use scenario::{AccountId, ClientId, Currency, Day, PaymentFormat, TxnId, Typology};

fn debrief(actions: &[Action]) -> Option<DebriefView> {
    build_debrief(prepared(), &GameId::new("g1"), &play(actions))
}

fn ended(actions: &[Action]) -> DebriefView {
    debrief(actions).expect("the game has ended")
}

/// What differs between endings: the outcome and last day.
fn ending(d: &DebriefView) -> (Outcome, Day) {
    (d.outcome, d.last_day)
}

fn txn_ids(ids: &[&str]) -> Vec<TxnId> {
    ids.iter().map(|id| TxnId::new(*id)).collect()
}

// ── Endings ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn there_is_no_debrief_while_the_game_is_playing() {
    assert_eq!(debrief(&[]), None);
    assert_eq!(debrief(&[start(), report("A")]), None);
}

#[test]
fn each_ending_gives_its_outcome_and_last_day() {
    let e_last = |last: Action| vec![start(), watch("A"), watch("D"), watch("B"), last];
    let cases = [
        (e_last(report("E")), (Outcome::Caught, 1)),
        (e_last(close("E")), (Outcome::ClosedLaunderer, 1)),
        (
            days([&e_last(watch("E")), &[give_up()]]),
            (Outcome::GaveUp, 2),
        ),
    ];
    for (actions, expected) in cases {
        assert_eq!(ending(&ended(&actions)), expected);
    }
}

// ── The reveal ──────────────────────────────────────────────────────────────────────────────

#[test]
fn the_reveal_names_the_launderer_the_cash_out_and_the_typology() {
    let d = ended(&[give_up()]);
    assert_eq!(d.game_id, GameId::new("g1"));
    assert_eq!(d.launderer.id, ClientId::new("E"));
    // With its account, which its payments and the flow graph name.
    let accounts: Vec<&str> = d
        .launderer
        .accounts
        .iter()
        .map(|a| a.id.0.as_str())
        .collect();
    assert_eq!(accounts, ["acc_e1"]);
    assert_eq!(d.reveal, "It was Fixture School of Motoring.");
    // t36, at 00:50 on day 5.
    assert_eq!(
        d.cash_out,
        CashOut {
            day: 5,
            minute: 50,
            txn: TxnId::new("t36"),
        }
    );
    assert_eq!(d.typology, Typology::GatherScatter);
    assert_eq!(
        d.typology_text,
        "Gather-scatter: money is gathered from many unrelated senders, then scattered to \
         unrelated recipients. [leak:typology]"
    );
    assert_eq!(
        d.laundering_txns,
        txn_ids(&["t05", "t15", "t16", "t21", "t22", "t29", "t30", "t36"])
    );
}

// ── Every transaction, now that nothing is hidden ───────────────────────────────────────────

/// E's tab through day 5 (EXPECTED.md, "Daily totals": E's rows), even after giving up on day 2.
#[test]
fn the_launderers_transactions_run_to_the_cash_out() {
    let d = ended(&[give_up()]);
    let got: Vec<&str> = d
        .launderer_transactions
        .iter()
        .map(|t| t.id.0.as_str())
        .collect();
    assert_eq!(
        got,
        [
            "t04", "t05", "t14", "t15", "t16", "t21", "t22", "t25", "t29", "t30", "t33", "t36"
        ]
    );
}

#[test]
fn the_cash_out_row_carries_its_reference_and_home_amounts() {
    let d = ended(&[give_up()]);
    let t36 = d.launderer_transactions.iter().find(|t| t.id.0 == "t36");
    assert_eq!(
        t36,
        Some(&TxnView {
            id: TxnId::new("t36"),
            day: 5,
            minute: 50,
            from: AccountId::new("acc_e1"),
            to: AccountId::new("acc_x_r3"),
            amount_paid: 1000.0,
            currency_paid: Currency::GBP,
            amount_received: 1000.0,
            currency_received: Currency::GBP,
            home_paid: 1000.0,
            home_received: 1000.0,
            format: PaymentFormat::Ach,
            reference: "CAR EXPORT [leak:day5-reference]".into(),
            alerts: vec![],
        })
    );
}

/// The external accounts in E's transactions, in order of first appearance (EXPECTED.md, "First
/// appearance of each counterparty": E's rows), day 5's included. E's own account isn't one.
#[test]
fn the_counterparties_are_those_of_the_launderers_transactions() {
    let d = ended(&[give_up()]);
    let got: Vec<&str> = d
        .counterparties
        .iter()
        .map(|c| c.account.0.as_str())
        .collect();
    assert_eq!(
        got,
        [
            "acc_x_booking",
            "acc_x_s1",
            "acc_x_s2",
            "acc_x_s3",
            "acc_x_r1",
            "acc_x_r2",
            "acc_x_r3",
        ]
    );
    let r3 = d.counterparties.last().expect("7 counterparties");
    assert_eq!(r3.name, "Northern Car Exports Test");
    assert_eq!(r3.bank_name, "Northgate Test Bank");
}

// ── The flow graph ──────────────────────────────────────────────────────────────────────────

fn node(account: &str, label: &str, role: FlowRole) -> FlowNode {
    FlowNode {
        account: AccountId::new(account),
        label: label.into(),
        role,
    }
}

fn edge(from: &str, to: &str, day: Day, minute: u16, amount_home: f64, visible: bool) -> FlowEdge {
    FlowEdge {
        from: AccountId::new(from),
        to: AccountId::new(to),
        day,
        minute,
        amount_home,
        visible,
    }
}

/// The laundering transactions between accounts, plus the hidden hop, in time order. `t21` and
/// `t29` are conversions inside E's own account, so they move no money between accounts and
/// aren't edges. Pounds on the amount paid: € at 1.1 / 1.25,
/// $ at 1 / 1.25.
#[test]
fn the_flow_graph_runs_from_the_senders_through_e_to_the_recipients() {
    use FlowRole::{Counterparty, Hidden, Launderer};
    let mut flow = ended(&[give_up()]).flow;
    for edge in &mut flow.edges {
        // To the penny: €2,000 converts to £1,760 but for the last bit.
        edge.amount_home = (edge.amount_home * 100.0).round() / 100.0;
    }
    assert_eq!(
        flow,
        FlowGraph {
            nodes: vec![
                node("acc_x_s1", "A. Pennyworth", Counterparty),
                node("acc_e1", "Fixture School of Motoring", Launderer),
                node("acc_h_u1", "Upstream Holder [leak:hidden-account]", Hidden),
                node("acc_x_s2", "B. Okonkwo-Hale", Counterparty),
                node("acc_x_s3", "C. Marchetti", Counterparty),
                node("acc_x_r1", "Rhein Fahrzeuge Test GmbH", Counterparty),
                node("acc_x_r2", "Liberty Instructor Academy Test", Counterparty),
                node("acc_x_r3", "Northern Car Exports Test", Counterparty),
            ],
            edges: vec![
                // t05 £900, 14:00 day 1.
                edge("acc_x_s1", "acc_e1", 1, 840, 900.0, true),
                // The hidden hop: £1,250 at 23:00 on day 1, at other banks.
                edge("acc_h_u1", "acc_x_s2", 1, 1380, 1250.0, false),
                // t15 £1,200 and t16 £700, day 2.
                edge("acc_x_s2", "acc_e1", 2, 930, 1200.0, true),
                edge("acc_x_s3", "acc_e1", 2, 970, 700.0, true),
                // t22 €2,000, day 3.
                edge("acc_e1", "acc_x_r1", 3, 545, 1760.0, true),
                // t30 $1,500, day 4.
                edge("acc_e1", "acc_x_r2", 4, 40, 1200.0, true),
                // t36 £1,000, the cash-out.
                edge("acc_e1", "acc_x_r3", 5, 50, 1000.0, true),
            ],
        }
    );
}

// ── Score ───────────────────────────────────────────────────────────────────────────────────

/// Caught on day 1 on the first report, with nobody closed: 700 (EXPECTED.md, "Scoring").
#[test]
fn the_debrief_carries_the_score_and_the_rubric_that_set_it() {
    let actions = [start(), watch("A"), watch("D"), watch("B"), report("E")];
    let d = ended(&actions);
    assert_eq!(Some(&d.score), score(prepared(), &play(&actions)).as_ref());
    assert_eq!(d.score.total, 700);
    assert_eq!(d.brackets, brackets(prepared().scenario()));
}
