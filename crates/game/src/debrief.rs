//! The debrief of an ended game (PRD §3.6, DESIGN.md §6.7): the deterministic part, built from
//! the scenario's answer key and the game's decisions. Everything hidden during play is revealed here.

use std::collections::HashSet;

use scenario::{AccountId, ClientId, Holder, Scenario};

use crate::build::{cash_out_minute, sar_views, verdict};
use crate::score::{bracket, brackets};
use crate::view::{
    CashOut, CounterpartyView, DebriefSar, DebriefView, DecoyNote, FlowEdge, FlowGraph, FlowNode,
    FlowRole, Grading, TxnView,
};
use crate::visibility::to_home;
use crate::{Decided, Game, GameId, Prepared, SarResult, Visible, visible};

/// The debrief of an ended game, with the reasons' grading as it stands; `None` while it's
/// playing.
pub fn build_debrief(
    prepared: &Prepared,
    game_id: &GameId,
    game: &Game,
    grading: Grading,
) -> Option<DebriefView> {
    let Game::Ended {
        outcome,
        decisions,
        last_day,
    } = game
    else {
        return None;
    };
    let scenario = prepared.scenario();
    let answer = &scenario.answer;
    // Every day through the cash-out, whatever day the game ended on.
    let Visible {
        transactions,
        counterparties,
        ..
    } = visible(scenario, answer.cash_out_day);
    let (launderer_transactions, counterparties) =
        launderers_part(scenario, &transactions, counterparties);
    Some(DebriefView {
        game_id: game_id.clone(),
        outcome: *outcome,
        last_day: *last_day,
        verdict: verdict(scenario, *outcome).clone(),
        launderer: answer.launderer.clone(),
        cash_out: CashOut {
            day: answer.cash_out_day,
            minute: cash_out_minute(scenario),
            txn: answer.cash_out_txn.clone(),
        },
        typology: answer.typology,
        typology_text: answer.typology_text.clone(),
        launderer_text: answer.launderer_text.clone(),
        flow: flow_graph(scenario, &transactions),
        launderer_transactions,
        counterparties,
        laundering_txns: answer.laundering_txns.iter().cloned().collect(),
        walkthrough: answer.walkthrough.clone(),
        sars: debrief_sars(scenario, decisions),
        bracket: bracket(scenario, game)?,
        brackets: brackets(scenario),
        grading,
    })
}

/// The launderer's transactions (either side in one of its accounts) and the counterparties in
/// them, keeping the bank's order of first appearance.
fn launderers_part(
    scenario: &Scenario,
    transactions: &[TxnView],
    counterparties: Vec<CounterpartyView>,
) -> (Vec<TxnView>, Vec<CounterpartyView>) {
    let launderer = &scenario.answer.launderer;
    let own: HashSet<&AccountId> = scenario
        .accounts
        .iter()
        .filter(|a| matches!(&a.holder, Holder::Client { client } if client == launderer))
        .map(|a| &a.id)
        .collect();
    let theirs: Vec<TxnView> = transactions
        .iter()
        .filter(|t| own.contains(&t.from) || own.contains(&t.to))
        .cloned()
        .collect();
    let met: HashSet<&AccountId> = theirs.iter().flat_map(|t| [&t.from, &t.to]).collect();
    let counterparties = counterparties
        .into_iter()
        .filter(|c| met.contains(&c.account))
        .collect();
    (theirs, counterparties)
}

/// The SARs, each wrong one on a decoy with that decoy's note.
fn debrief_sars(scenario: &Scenario, decisions: &[Decided]) -> Vec<DebriefSar> {
    sar_views(scenario, decisions)
        .into_iter()
        .map(|sar| {
            let decoy = match sar.result {
                SarResult::Innocent => decoy_note(scenario, &sar.client),
                SarResult::Launderer => None,
            };
            DebriefSar { sar, decoy }
        })
        .collect()
}

/// The client's decoy note, if it's a decoy.
fn decoy_note(scenario: &Scenario, client: &ClientId) -> Option<DecoyNote> {
    let decoy = scenario
        .answer
        .decoys
        .iter()
        .find(|d| &d.client == client)?;
    Some(DecoyNote {
        misconception: decoy.misconception.clone(),
        explanation: decoy.explanation.clone(),
    })
}

/// The laundering transactions that move money between two accounts (a conversion inside one
/// account isn't a hop), and the hops at other banks, in time order. Amounts are the
/// amount paid, in the home currency. Nodes in order of first appearance.
fn flow_graph(scenario: &Scenario, transactions: &[TxnView]) -> FlowGraph {
    let answer = &scenario.answer;
    let seen = transactions
        .iter()
        .filter(|t| answer.laundering_txns.contains(&t.id) && t.from != t.to)
        .map(|t| FlowEdge {
            from: t.from.clone(),
            to: t.to.clone(),
            day: t.day,
            minute: t.minute,
            amount_home: t.home_paid,
            visible: true,
        });
    let hidden = answer.hidden_hops.iter().map(|h| FlowEdge {
        from: h.from.clone(),
        to: h.to.clone(),
        day: h.day,
        minute: h.minute,
        amount_home: to_home(scenario, h.amount_paid, h.currency_paid),
        visible: false,
    });
    let mut edges: Vec<FlowEdge> = seen.chain(hidden).collect();
    edges.sort_by_key(|e| (e.day, e.minute));
    let mut met = HashSet::new();
    let nodes = edges
        .iter()
        .flat_map(|e| [&e.from, &e.to])
        .filter(|account| met.insert(*account))
        .map(|account| flow_node(scenario, account))
        .collect();
    FlowGraph { nodes, edges }
}

/// A client's account is labelled with the client's name; anyone else's with the holder's.
fn flow_node(scenario: &Scenario, account: &AccountId) -> FlowNode {
    let answer = &scenario.answer;
    let hidden = answer.hidden_accounts.iter().find(|a| &a.id == account);
    let (label, role) = match hidden
        .or_else(|| scenario.account(account))
        .map(|a| &a.holder)
    {
        Some(Holder::Client { client }) => {
            let name = scenario.client(client).map(|c| c.name.clone());
            let role = if *client == answer.launderer {
                FlowRole::Launderer
            } else {
                FlowRole::Counterparty
            };
            (name.unwrap_or_else(|| client.0.clone()), role)
        }
        Some(Holder::External { name }) if hidden.is_some() => (name.clone(), FlowRole::Hidden),
        Some(Holder::External { name }) => (name.clone(), FlowRole::Counterparty),
        // Lint guarantees every account in a transaction or hop is defined.
        None => (account.0.clone(), FlowRole::Counterparty),
    };
    FlowNode {
        account: account.clone(),
        label,
        role,
    }
}
