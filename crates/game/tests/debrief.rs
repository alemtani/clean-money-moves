//! The deterministic debrief on the fixture (PRD §3.6, DESIGN.md §6.7). It carries only what the
//! debrief screen shows, with every choice made here: the launderer's transactions, their
//! counterparties, and a decoy's note on a wrong SAR about it. Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md` ("Setup", "Released transactions", "First appearance
//! of each counterparty", "The state machine on the fixture") and the answer key, verdict lines,
//! accounts and rates in `v1.json`, read by hand.

mod common;

use common::{fixture, prepared};
use game::view::{
    Bracket, BracketRow, CashOut, ClientPoints, DebriefSar, DebriefView, DecoyNote, FlowEdge,
    FlowGraph, FlowNode, FlowRole, Grading, PointsRule, SarView, Score, TxnView,
};
use game::{Action, Decision, DecisionKind, GameId, Outcome, SarResult, build_debrief, replay};
use scenario::{
    AccountId, ClientId, Currency, Day, LaundererText, PaymentFormat, TxnId, Typology, VerdictLine,
    WalkthroughStep,
};

fn end_day() -> Action {
    Action::EndDay { decisions: vec![] }
}

fn decide(client: &str, decision: DecisionKind, reason: &str) -> Action {
    Action::EndDay {
        decisions: vec![Decision {
            client: ClientId::new(client),
            decision,
            reason: reason.into(),
        }],
    }
}

fn sar(client: &str, reason: &str) -> Action {
    decide(client, DecisionKind::Sar, reason)
}

fn debrief(actions: &[Action]) -> Option<DebriefView> {
    debrief_graded(actions, Grading::Pending)
}

/// The debrief, with the reasons' grading as the server has it.
fn debrief_graded(actions: &[Action], grading: Grading) -> Option<DebriefView> {
    let game = replay(fixture(), actions).expect("every action is legal");
    build_debrief(prepared(), &GameId::new("g1"), &game, grading)
}

fn ended(actions: &[Action]) -> DebriefView {
    debrief(actions).expect("the game has ended")
}

fn verdict(text: &str) -> VerdictLine {
    VerdictLine {
        text: text.into(),
        gloss: None,
    }
}

fn sar_view(index: u8, day: Day, client: &str, result: SarResult, reason: &str) -> DebriefSar {
    DebriefSar {
        sar: SarView {
            index,
            day,
            client: ClientId::new(client),
            result,
            reason: reason.into(),
        },
        decoy: None,
    }
}

/// `sar` with its decoy's note: v1.json's misconception and explanation for that client.
fn with_note(sar: DebriefSar, misconception: &str, explanation: &str) -> DebriefSar {
    DebriefSar {
        decoy: Some(DecoyNote {
            misconception: misconception.into(),
            explanation: explanation.into(),
        }),
        ..sar
    }
}

/// What differs between endings: the outcome, last day, verdict and SARs.
fn ending(d: &DebriefView) -> (Outcome, Day, VerdictLine, Vec<DebriefSar>) {
    (d.outcome, d.last_day, d.verdict.clone(), d.sars.clone())
}

fn txn_ids(ids: &[&str]) -> Vec<TxnId> {
    ids.iter().map(|id| TxnId::new(*id)).collect()
}

// ── Endings ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn there_is_no_debrief_while_the_game_is_playing() {
    assert_eq!(debrief(&[]), None);
    assert_eq!(debrief(&[sar("C", "burst")]), None);
}

#[test]
fn a_sar_on_e_on_day_2_is_caught() {
    let reason = "strangers paying in once";
    assert_eq!(
        ending(&ended(&[sar("E", reason)])),
        (
            Outcome::Caught,
            2,
            verdict("Nicked. [leak:verdict-caught]"),
            vec![sar_view(1, 2, "E", SarResult::Launderer, reason)],
        )
    );
}

#[test]
fn two_wrong_sars_run_out_of_sars() {
    assert_eq!(
        ending(&ended(&[sar("C", "burst"), sar("A", "cash")])),
        (
            Outcome::OutOfSars,
            3,
            verdict("Wrong 'un. [leak:verdict-out-of-sars]"),
            // Both are decoys, so each wrong SAR carries its note.
            vec![
                with_note(
                    sar_view(1, 2, "C", SarResult::Innocent, "burst"),
                    "Many senders in a day means fan-in.",
                    "One day of renewals, and the money stayed put. [leak:decoy-C]",
                ),
                with_note(
                    sar_view(2, 3, "A", SarResult::Innocent, "cash"),
                    "Lots of cash means suspicious.",
                    "The same cash payment to the same supplier every day. [leak:decoy-A]",
                ),
            ],
        )
    );
}

/// B is innocent but no decoy: a wrong SAR on it has no note.
#[test]
fn a_wrong_sar_on_a_client_with_no_decoy_has_no_note() {
    assert_eq!(
        ending(&ended(&[sar("B", "card game"), end_day(), end_day()])),
        (
            Outcome::MoneyGone,
            4,
            verdict("Done a runner. [leak:verdict-money-gone]"),
            vec![sar_view(1, 2, "B", SarResult::Innocent, "card game")],
        )
    );
}

/// Closing E plays on to the last day, which ends as closed the launderer: no SAR, so the
/// debrief's SAR list is empty.
#[test]
fn closing_e_closes_the_launderer() {
    assert_eq!(
        ending(&ended(&[
            decide("E", DecisionKind::Close, "quiet lessons"),
            end_day(),
            end_day()
        ])),
        (
            Outcome::ClosedLaunderer,
            4,
            verdict("Shown the door. [leak:verdict-closed-launderer]"),
            vec![],
        )
    );
}

#[test]
fn three_end_days_and_the_money_is_gone() {
    assert_eq!(
        ending(&ended(&[end_day(), end_day(), end_day()])),
        (
            Outcome::MoneyGone,
            4,
            verdict("Done a runner. [leak:verdict-money-gone]"),
            vec![],
        )
    );
}

#[test]
fn giving_up_on_day_2() {
    assert_eq!(
        ending(&ended(&[Action::GiveUp {}])),
        (
            Outcome::GaveUp,
            2,
            verdict("Fair enough. [leak:verdict-gave-up]"),
            vec![],
        )
    );
}

// ── The reveal ──────────────────────────────────────────────────────────────────────────────

#[test]
fn the_reveal_names_the_launderer_the_cash_out_and_the_typology() {
    let d = ended(&[Action::GiveUp {}]);
    assert_eq!(d.game_id, GameId::new("g1"));
    assert_eq!(d.launderer, ClientId::new("E"));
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

#[test]
fn the_launderers_story_is_the_authored_text() {
    assert_eq!(
        ended(&[Action::GiveUp {}]).launderer_text,
        LaundererText {
            normal: "About £50 a day in lesson fees from one booking platform. \
                     [leak:launderer-normal]"
                .into(),
            changed: vec![
                "Days 1–2: three strangers each paid in once, from three different banks. \
                 [leak:launderer-changed]"
                    .into(),
                "Days 3–4: money converted to euros and dollars and paid to new recipients \
                 abroad."
                    .into(),
            ],
            why: "A small, steady business suddenly gathered money from strangers and sent it \
                  abroad. [leak:launderer-why]"
                .into(),
            when_visible: "Strangers paying once were visible from day 2; the payments abroad \
                           on days 3 and 4. [leak:launderer-when]"
                .into(),
        }
    );
}

// ── Every transaction, now that nothing is hidden ───────────────────────────────────────────

/// E's tab through day 5 (EXPECTED.md, "Daily totals": E's rows), even after giving up on day 2.
#[test]
fn the_launderers_transactions_run_to_the_cash_out() {
    let d = ended(&[Action::GiveUp {}]);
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
    let d = ended(&[Action::GiveUp {}]);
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
    let d = ended(&[Action::GiveUp {}]);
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
    let mut flow = ended(&[Action::GiveUp {}]).flow;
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

// ── Walkthrough and decoys ──────────────────────────────────────────────────────────────────

#[test]
fn the_walkthrough_covers_days_1_to_5() {
    let step = |day: Day, text: &str| WalkthroughStep {
        day,
        text: text.into(),
    };
    assert_eq!(
        ended(&[Action::GiveUp {}]).walkthrough,
        vec![
            step(1, "Everything is new on day 1. [leak:walkthrough-1]"),
            step(
                2,
                "Two more one-off senders reach the driving school. [leak:walkthrough-2]"
            ),
            step(
                3,
                "The driving school converts to euros and pays a new recipient abroad. \
                 [leak:walkthrough-3]"
            ),
            step(
                4,
                "It converts to dollars and pays another new recipient abroad. \
                 [leak:walkthrough-4]"
            ),
            step(
                5,
                "Cash-out: pounds go to a new recipient at 00:50. [leak:walkthrough-5]"
            ),
        ]
    );
}

// ── Score ───────────────────────────────────────────────────────────────────────────────────

/// Caught on day 2 on the first attempt. The bracket and its rubric are the debrief's own; the
/// score is the grading's, which the debrief carries as it's given (crates/server grades). A–D
/// open: 4 × N = 12, E graded 1: 2N × p = 6. 500 + ⌊99 × 18 ÷ 30⌋ = 559 (EXPECTED.md, "Scoring").
#[test]
fn the_debrief_carries_the_bracket_its_rubric_and_the_grading_it_is_given() {
    let actions = [sar("E", "strangers paying in once")];
    let d = ended(&actions);
    let caught = |attempt, day, floor| BracketRow {
        bracket: Bracket::Caught { attempt, day },
        floor,
    };
    assert_eq!(d.bracket, caught(1, 2, 500));
    assert_eq!(
        d.brackets,
        vec![
            caught(1, 2, 500),
            caught(1, 3, 400),
            caught(1, 4, 300),
            caught(2, 3, 200),
            caught(2, 4, 100),
            BracketRow {
                bracket: Bracket::NotCaught,
                floor: 0,
            },
        ]
    );
    let open = |client: &str| ClientPoints {
        client: ClientId::new(client),
        rule: PointsRule::OpenInnocent,
        points: 3.0,
    };
    let score = Score {
        decision_days: 3,
        clients: vec![
            open("A"),
            open("B"),
            open("C"),
            open("D"),
            ClientPoints {
                client: ClientId::new("E"),
                rule: PointsRule::Caught {
                    day: 2,
                    credit: 1.0,
                },
                points: 6.0,
            },
        ],
        earned: 18.0,
        max: 30.0,
        total: 559,
    };
    assert_eq!(d.grading, Grading::Pending);
    let ready = debrief_graded(
        &actions,
        Grading::Ready {
            score: score.clone(),
        },
    )
    .unwrap();
    assert_eq!(ready.grading, Grading::Ready { score });
}
