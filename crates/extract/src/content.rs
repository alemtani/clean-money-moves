//! A scenario's authored `content.toml` and its join to the selected, disguised data
//! (DECISIONS.md, "A `stub` command lists", A4b).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use scenario::alerts::{self, RULEBOOK_VERSION};
use scenario::{
    Account, AnswerKey, Bank, CaseMeta, ClientId, Day, Decoy, Guide, HiddenHop, Holder,
    LaundererText, ReasonCriteria, Rules, Scenario, ScenarioId, Txn, WalkthroughStep,
};
use serde::Deserialize;

use crate::read::read_text;
use crate::{BankNames, DatasetAccount, Disguise, ExtractError, RawTxn, Selection, home_currency};

/// The scenario format this writes.
const FORMAT_VERSION: u32 = 7;

/// The game's rules (DECISIONS.md): SARs per game.
const RULES: Rules = Rules { max_sars: 2 };

/// Everything in a scenario's file that the dataset doesn't give: text, keyed in dataset terms
/// where it belongs to a counterparty or a transaction.
///
/// ```toml
/// id = "28"
/// version = 1
/// [case]                      # title, briefing
/// [bank_names]                # ours, and [bank_names.by_country]
/// [[clients]]                 # id, name, kind, category, description, word_on_street
/// [clients.expected]          # daily_in, daily_out, formats, counterparties, source_of_funds
/// [counterparties.<bank>]     # <account> = "name"
/// [references]                # <row> = "reference"
/// [debrief]                   # typology_text, launderer_text, walkthrough, report_from_day, decoys,
///                             # reasons
/// [guide]                     # guided practice only: days, takeaways
/// ```
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub id: ScenarioId,
    pub version: u32,
    pub case: CaseText,
    pub bank_names: BankNames,
    pub clients: Vec<scenario::Client>,
    /// External names by dataset bank (no leading zeros), then dataset account.
    pub counterparties: BTreeMap<String, BTreeMap<String, String>>,
    /// Payment references by dataset row.
    pub references: BTreeMap<u64, String>,
    pub debrief: DebriefText,
    /// The fixed path through the case, in guided practice.
    #[serde(default)]
    pub guide: Option<Guide>,
}

/// The case list's and briefing's text.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseText {
    pub title: String,
    pub briefing: String,
}

/// The debrief's text, all of it in the scenario's answer key.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebriefText {
    pub typology_text: String,
    pub launderer_text: LaundererText,
    pub walkthrough: Vec<WalkthroughStep>,
    /// The first day with enough evidence to report the launderer.
    pub report_from_day: Day,
    pub decoys: Vec<Decoy>,
    /// Each client's reason criteria, model answer and sample reasons.
    pub reasons: Vec<ReasonCriteria>,
}

/// A content entry, in dataset terms, for the join's refusal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContentKey {
    Client(ClientId),
    Counterparty(DatasetAccount),
    Reference(u64),
}

impl fmt::Display for ContentKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Client(client) => write!(f, "client {client}"),
            Self::Counterparty(a) => write!(f, "counterparty {}/{}", a.bank, a.account),
            Self::Reference(row) => write!(f, "reference for row {row}"),
        }
    }
}

/// Parses a `content.toml`.
pub fn parse_content(text: &str) -> Result<Content, ExtractError> {
    toml::from_str(text).map_err(|e| ExtractError::Content(e.to_string()))
}

/// Reads and parses a `content.toml`.
pub fn read_content(path: &Path) -> Result<Content, ExtractError> {
    let text = read_text(path)?;
    parse_content(&text)
}

/// The scenario file for `selection`, disguised by `disguise`, with `content`'s text.
///
/// Refuses while a client, counterparty or visible transaction has no entry in `content`, or
/// an entry matches none. Banks, accounts and transactions are in opaque ID order, so no
/// dataset order shows; transaction IDs already follow the dataset's (day, minute, row).
pub fn join(
    selection: &Selection,
    disguise: &Disguise,
    content: &Content,
) -> Result<Scenario, ExtractError> {
    check_entries(selection, content)?;
    let holders = Holders::new(selection, content);
    let public: BTreeSet<&DatasetAccount> = touched(&selection.transactions)
        .chain(selection.client_accounts.values().flatten())
        .collect();
    let hidden = touched(&selection.hidden_hops).filter(|a| !public.contains(a));
    let hidden_accounts = holders.accounts(hidden, disguise);
    let bank = &selection.bank;
    let mut clients = content.clients.clone();
    clients.sort_by(|a, b| a.id.cmp(&b.id));
    let mut transactions: Vec<Txn> = selection
        .transactions
        .iter()
        .map(|t| txn(t, disguise, &content.references[&t.row]))
        .collect();
    transactions.sort_by(|a, b| a.id.cmp(&b.id));
    let mut scenario = Scenario {
        format_version: FORMAT_VERSION,
        id: content.id.clone(),
        version: content.version,
        case: CaseMeta {
            title: content.case.title.clone(),
            bank: disguise.banks[bank].clone(),
            country: disguise.bank_countries[bank].clone(),
            home_currency: home_currency(&selection.bank_names[bank])
                .expect("the disguise found our bank's country"),
            day1_weekday: selection.day1_weekday,
            briefing: content.case.briefing.clone(),
        },
        rules: RULES,
        banks: banks(disguise),
        accounts: holders.accounts(public, disguise),
        clients,
        transactions,
        rulebook_version: RULEBOOK_VERSION,
        // Computed below, from the transactions just joined.
        alerts: Vec::new(),
        usd_rates: selection.usd_rates.clone(),
        answer: answer_key(selection, disguise, content, hidden_accounts),
    };
    scenario.alerts = alerts::compute(&scenario);
    Ok(scenario)
}

/// Every entry `content` needs and has, compared: clients by letter, counterparties (any
/// account in a visible row or hidden hop that isn't a client's at the bank) and references
/// for the visible rows. Blank text is an entry; lint refuses it.
fn check_entries(selection: &Selection, content: &Content) -> Result<(), ExtractError> {
    let clients = selection.clients_by_account();
    let counterparties = touched(&selection.transactions)
        .chain(touched(&selection.hidden_hops))
        .filter(|a| !clients.contains_key(a))
        .map(|a| ContentKey::Counterparty(a.clone()));
    let needed: BTreeSet<ContentKey> = selection
        .client_accounts
        .keys()
        .map(|c| ContentKey::Client(c.clone()))
        .chain(counterparties)
        .chain(
            selection
                .transactions
                .iter()
                .map(|t| ContentKey::Reference(t.row)),
        )
        .collect();
    let named = content.counterparties.iter().flat_map(|(bank, accounts)| {
        accounts.keys().map(|account| {
            ContentKey::Counterparty(DatasetAccount {
                bank: bank.clone(),
                account: account.clone(),
            })
        })
    });
    let given: BTreeSet<ContentKey> = content
        .clients
        .iter()
        .map(|c| ContentKey::Client(c.id.clone()))
        .chain(named)
        .chain(
            content
                .references
                .keys()
                .map(|row| ContentKey::Reference(*row)),
        )
        .collect();
    let missing: Vec<ContentKey> = needed.difference(&given).cloned().collect();
    let unmatched: Vec<ContentKey> = given.difference(&needed).cloned().collect();
    if missing.is_empty() && unmatched.is_empty() {
        Ok(())
    } else {
        Err(ExtractError::ContentMismatch { missing, unmatched })
    }
}

/// Both sides of every transaction in `txns`.
fn touched(txns: &[RawTxn]) -> impl Iterator<Item = &DatasetAccount> {
    txns.iter().flat_map(|t| [&t.from, &t.to])
}

fn answer_key(
    selection: &Selection,
    disguise: &Disguise,
    content: &Content,
    hidden_accounts: Vec<Account>,
) -> AnswerKey {
    let mut hops: Vec<&RawTxn> = selection.hidden_hops.iter().collect();
    hops.sort_by_key(|t| &disguise.txns[&t.row]);
    let laundering = selection.transactions.iter().filter(|t| t.laundering);
    let debrief = &content.debrief;
    AnswerKey {
        launderer: selection.launderer.clone(),
        cash_out_day: selection.cash_out_day,
        cash_out_txn: disguise.txns[&selection.cash_out_row].clone(),
        laundering_txns: laundering.map(|t| disguise.txns[&t.row].clone()).collect(),
        typology: selection.typology,
        typology_text: debrief.typology_text.clone(),
        hidden_accounts,
        hidden_hops: hops.into_iter().map(|t| hop(t, disguise)).collect(),
        launderer_text: debrief.launderer_text.clone(),
        walkthrough: debrief.walkthrough.clone(),
        report_from_day: debrief.report_from_day,
        decoys: debrief.decoys.clone(),
        reasons: debrief.reasons.clone(),
        guide: content.guide.clone(),
    }
}

/// Every bank the disguise names, in ID order.
fn banks(disguise: &Disguise) -> Vec<Bank> {
    let mut banks: Vec<Bank> = disguise
        .banks
        .iter()
        .map(|(bank, id)| Bank {
            id: id.clone(),
            name: disguise.bank_names[bank].clone(),
            country: disguise.bank_countries[bank].clone(),
        })
        .collect();
    banks.sort_by(|a, b| a.id.cmp(&b.id));
    banks
}

/// Who holds each account: a client's at the bank by its letter, any other by its content name.
struct Holders<'a> {
    clients: BTreeMap<&'a DatasetAccount, &'a ClientId>,
    names: &'a BTreeMap<String, BTreeMap<String, String>>,
}

impl<'a> Holders<'a> {
    fn new(selection: &'a Selection, content: &'a Content) -> Self {
        Self {
            clients: selection.clients_by_account(),
            names: &content.counterparties,
        }
    }

    fn holder(&self, a: &DatasetAccount) -> Holder {
        match self.clients.get(a) {
            Some(client) => Holder::Client {
                client: (*client).clone(),
            },
            None => Holder::External {
                name: self.names[&a.bank][&a.account].clone(),
            },
        }
    }

    /// `accounts` as the scenario lists them, in ID order.
    fn accounts<'b>(
        &self,
        accounts: impl IntoIterator<Item = &'b DatasetAccount>,
        disguise: &Disguise,
    ) -> Vec<Account> {
        let mut out: Vec<Account> = accounts
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|a| Account {
                id: disguise.accounts[a].clone(),
                bank: disguise.banks[&a.bank].clone(),
                number: disguise.account_numbers[a].clone(),
                holder: self.holder(a),
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }
}

fn txn(t: &RawTxn, disguise: &Disguise, reference: &str) -> Txn {
    Txn {
        id: disguise.txns[&t.row].clone(),
        day: game_day(t),
        minute: disguise.warp.apply(t.minute),
        from: disguise.accounts[&t.from].clone(),
        to: disguise.accounts[&t.to].clone(),
        amount_paid: t.amount_paid,
        currency_paid: t.currency_paid,
        amount_received: t.amount_received,
        currency_received: t.currency_received,
        format: t.format,
        reference: reference.to_string(),
    }
}

fn hop(t: &RawTxn, disguise: &Disguise) -> HiddenHop {
    HiddenHop {
        day: game_day(t),
        minute: disguise.warp.apply(t.minute),
        from: disguise.accounts[&t.from].clone(),
        to: disguise.accounts[&t.to].clone(),
        amount_paid: t.amount_paid,
        currency_paid: t.currency_paid,
        format: t.format,
    }
}

/// A dataset day as a scenario day. Selected rows run to *k*, at most day 10, so every one fits.
fn game_day(t: &RawTxn) -> Day {
    Day::try_from(t.day).expect("selected rows run to k, at most day 10")
}
