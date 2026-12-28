//! The scenario file format, version 7 (DESIGN.md §6.9, DECISIONS.md "Contract (M0)").
//!
//! Everything hidden from the player lives in [`AnswerKey`]. Transactions, clients and accounts
//! carry no label, role or cash-out field, so code that builds a player view can't reach hidden
//! information without going through `answer`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A game day, starting at 1. Day 1 is history: see [`Scenario::opening_day`].
pub type Day = u8;

/// No game opens before the end of day 2 (PRD §3.2): day 1 alone gives nothing to compare
/// against.
const EARLIEST_OPENING_DAY: Day = 2;

/// Minutes since midnight, 0..1440, after the scenario's time-of-day warp (DESIGN.md §5.3).
pub type Minute = u16;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
        #[serde(transparent)]
        #[ts(export)]
        pub struct $name(pub String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// A scenario, e.g. `"28"`.
    ScenarioId
);
id_type!(
    /// A client, `"A"` to `"E"`. The letter is assigned by a stable shuffle, so it says nothing.
    ClientId
);
id_type!(
    /// An account. Opaque: generated from the scenario seed, never a dataset ID.
    AccountId
);
id_type!(
    /// A bank. Opaque: generated from the scenario seed, never a dataset ID.
    BankId
);
id_type!(
    /// A transaction. Opaque: generated from the scenario seed.
    TxnId
);
id_type!(
    /// An alert, numbered in the order alerts open (see [`crate::alerts`]).
    AlertId
);

/// Currencies in AMLworld HI-Small, as ISO 4217 codes (BTC for Bitcoin).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Currency {
    AUD,
    BRL,
    BTC,
    CAD,
    CHF,
    CNY,
    EUR,
    GBP,
    ILS,
    INR,
    JPY,
    MXN,
    RUB,
    SAR,
    USD,
}

/// Payment formats in AMLworld HI-Small.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PaymentFormat {
    Ach,
    Bitcoin,
    Cash,
    Cheque,
    CreditCard,
    Reinvestment,
    Wire,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ClientKind {
    Individual,
    Business,
}

/// AMLworld's laundering typologies (PRD §3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Typology {
    FanIn,
    FanOut,
    GatherScatter,
    ScatterGather,
    Cycle,
    Bipartite,
    Stack,
    Random,
}

/// A whole scenario file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub format_version: u32,
    pub id: ScenarioId,
    /// Content version. A game is pinned to the version it started on.
    pub version: u32,
    pub case: CaseMeta,
    pub rules: Rules,
    pub banks: Vec<Bank>,
    /// Every account that appears in `transactions`: the clients' and their counterparties'.
    pub accounts: Vec<Account>,
    pub clients: Vec<Client>,
    /// Days 1 to *k*, only transactions the bank can see.
    pub transactions: Vec<Txn>,
    /// The version of the alert rulebook that computed `alerts` (PRD §3.8).
    pub rulebook_version: u32,
    /// Computed at build from `transactions` by the rulebook, never written by hand. Each holds
    /// its updates, so a view through day *d* takes the updates through *d* (DESIGN.md §6.5).
    pub alerts: Vec<Alert>,
    /// USD per one unit of each currency used. Frozen into the file (DECISIONS.md, Currency).
    pub usd_rates: BTreeMap<Currency, f64>,
    pub answer: AnswerKey,
}

/// What the case list and the briefing show. Carries no signal about any client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseMeta {
    pub title: String,
    /// The player's bank.
    pub bank: BankId,
    pub country: String,
    pub home_currency: Currency,
    pub day1_weekday: Weekday,
    pub briefing: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// SARs per game (PRD: 2).
    pub max_sars: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bank {
    pub id: BankId,
    /// Generated, fitting its country (DESIGN.md §5.3).
    pub name: String,
    pub country: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub id: AccountId,
    pub bank: BankId,
    /// Generated in the country's style, e.g. a UK sort code and account number.
    pub number: String,
    pub holder: Holder,
}

/// Who holds an account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Holder {
    /// One of the five clients.
    Client { client: ClientId },
    /// Anyone else, shown by a generated name (PRD §3.3).
    External { name: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Client {
    pub id: ClientId,
    pub name: String,
    pub kind: ClientKind,
    /// Business category, e.g. "tea room". `None` for an individual.
    pub category: Option<String>,
    /// One line for the client card.
    pub description: String,
    /// "Word on the street": one line of gossip that makes the client look a little guilty.
    /// Reputation, not evidence: it never describes the transactions, and every client has one
    /// of about the same weight, the launderer included (DECISIONS.md, "Profiles and decoys").
    pub word_on_street: String,
    /// The activity the client declared at onboarding: the baseline the player compares the
    /// transactions against (PRD §3.7).
    pub expected: ExpectedActivity,
}

/// A KYC card's expected activity. Amounts are per day, in the case's home currency: a real
/// KYC file states months, and days are a simplification that fits the game's days
/// (DECISIONS.md, "Profiles and decoys").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ExpectedActivity {
    pub daily_in: f64,
    pub daily_out: f64,
    /// The usual payment formats.
    pub formats: Vec<PaymentFormat>,
    /// The usual kind of counterparties, in a line.
    pub counterparties: String,
    pub source_of_funds: String,
}

/// One transaction: every dataset column except the label, plus a payment reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Txn {
    pub id: TxnId,
    pub day: Day,
    pub minute: Minute,
    pub from: AccountId,
    pub to: AccountId,
    pub amount_paid: f64,
    pub currency_paid: Currency,
    pub amount_received: f64,
    pub currency_received: Currency,
    pub format: PaymentFormat,
    pub reference: String,
}

/// A rule of the alert rulebook (PRD §3.8), in rulebook order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AlertRule {
    RapidMovement,
    FunnelIn,
    FunnelOut,
    AboveExpectedProfile,
    ChangeFromPrevious,
    SimilarAmounts,
    RoundAmounts,
    ForeignActivity,
}

/// Which way money moved, seen from the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Direction {
    In,
    Out,
}

/// One client's alert under one rule, as the updates that opened it and grew it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alert {
    pub id: AlertId,
    pub client: ClientId,
    pub rule: AlertRule,
    /// In day order; the first opened the alert.
    pub updates: Vec<AlertUpdate>,
}

/// A breach of the rule that opened an alert or added transactions to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertUpdate {
    /// The day it reaches the player.
    pub day: Day,
    /// The time of the latest transaction it adds.
    pub minute: Minute,
    /// The transactions it adds, in time order.
    pub txns: Vec<TxnId>,
    /// The numbers the rule measured, for the rationale.
    pub measured: Measured,
}

/// What a rule measured at a breach, in USD.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case", deny_unknown_fields)]
pub enum Measured {
    /// Money in and out over the rule's window, which ends on the update's day.
    RapidMovement {
        money_in_usd: f64,
        money_out_usd: f64,
    },
    /// Distinct senders over the rule's window, and how many of them are new.
    FunnelIn { senders: u32, new_senders: u32 },
    /// Distinct recipients over the rule's window, and how many of them are new.
    FunnelOut {
        recipients: u32,
        new_recipients: u32,
    },
    /// The day's money in and out, and the KYC card's expected daily amounts in USD.
    AboveExpectedProfile {
        money_in_usd: f64,
        expected_in_usd: f64,
        money_out_usd: f64,
        expected_out_usd: f64,
    },
    /// The day's money in plus money out, and the daily average of the days before it.
    ChangeFromPrevious {
        volume_usd: f64,
        previous_average_usd: f64,
    },
    /// Payments one way over the rule's window within a few percent of each other.
    SimilarAmounts {
        direction: Direction,
        count: u32,
        total_usd: f64,
        lowest_usd: f64,
        highest_usd: f64,
    },
    /// Payments in exact thousands over the rule's window.
    RoundAmounts { count: u32 },
    /// The day's foreign-currency volume, and the daily average of the days before it.
    ForeignActivity {
        foreign_usd: f64,
        previous_average_usd: f64,
    },
}

/// Everything the player must not see before the debrief.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerKey {
    pub launderer: ClientId,
    /// *k*: play runs days 1 to *k* − 1.
    pub cash_out_day: Day,
    /// The launderer's final laundering transaction, on day *k*.
    pub cash_out_txn: TxnId,
    /// The dataset's `Is Laundering` labels, as the set of labelled transactions.
    pub laundering_txns: BTreeSet<TxnId>,
    pub typology: Typology,
    pub typology_text: String,
    /// Accounts that only appear in `hidden_hops` (at other banks).
    pub hidden_accounts: Vec<Account>,
    /// Pattern hops the bank couldn't see, for the debrief flow graph.
    pub hidden_hops: Vec<HiddenHop>,
    pub launderer_text: LaundererText,
    pub walkthrough: Vec<WalkthroughStep>,
    /// The first day with enough evidence to report the launderer, set by the case's author.
    pub report_from_day: Day,
    pub decoys: Vec<Decoy>,
    /// Each client's reason criteria, model answer and sample reasons.
    pub reasons: Vec<ReasonCriteria>,
    /// The fixed path through the case, in guided practice. A ranked case has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<Guide>,
}

/// Guided practice (DESIGN.md §6.10): every step the player takes, the same for everyone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guide {
    /// One entry a day, from the opening day to the day of the report.
    pub days: Vec<GuideDay>,
    /// What to remember, shown after the debrief.
    pub takeaways: Vec<Takeaway>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideDay {
    pub day: Day,
    /// In order. Moving on from the last one ends the day.
    pub steps: Vec<GuideStep>,
}

/// One step: what the page shows and lights up, and what the coach says about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct GuideStep {
    /// Whose tab is open. `None` leaves the page as it is.
    #[serde(default)]
    pub client: Option<ClientId>,
    /// The day the page shows: today, or an earlier one to look back at.
    pub through_day: Day,
    /// The parts of the page lit up. The rest is dimmed. A step with a `decision` lights that too.
    #[serde(default)]
    pub light: Vec<Light>,
    pub title: String,
    /// The coach's words, a paragraph each.
    pub text: Vec<String>,
    /// A question to pause on.
    #[serde(default)]
    pub question: Option<String>,
    /// The decision this step makes on `client`.
    #[serde(default)]
    pub decision: Option<GuideDecision>,
    /// What the button that moves on reads.
    pub button: String,
}

/// A part of the page a step lights up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "part", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum Light {
    /// The client's KYC card.
    Card {},
    /// The client's alerts under a rule, opened.
    Alert { rule: AlertRule },
    /// A counterparty's row, opened: in the list of the alert lit with it, or, with none lit,
    /// among those who moved money.
    Counterparty { name: String },
    /// The button for a day.
    Day { day: Day },
    /// The day's money in and out.
    Totals {},
    /// The counterparty graph.
    Graph {},
}

/// What a step decides on its client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum GuideDecision {
    /// Keep watching.
    Edd {},
    Close {
        reason: String,
    },
    Sar {
        reason: String,
    },
}

impl GuideDecision {
    /// The reason a close or a report gives.
    pub fn reason(&self) -> Option<&str> {
        match self {
            GuideDecision::Edd {} => None,
            GuideDecision::Close { reason } | GuideDecision::Sar { reason } => Some(reason),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Takeaway {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenHop {
    pub day: Day,
    pub minute: Minute,
    pub from: AccountId,
    pub to: AccountId,
    pub amount_paid: f64,
    pub currency_paid: Currency,
    pub format: PaymentFormat,
}

/// The debrief's account of the launderer (scenario drafts, "The launderer").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaundererText {
    /// What the money was for, which ends the trail.
    pub why: String,
}

/// What the launderer did on one day, in the debrief's trail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WalkthroughStep {
    pub day: Day,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decoy {
    pub client: ClientId,
    pub misconception: String,
    pub explanation: String,
}

/// The longest reason a player can give, in characters (DESIGN.md §4).
pub const MAX_REASON_CHARS: usize = 500;

/// What a right reason for one client's right decision says (PRD §3.3): Jev grades a player's
/// reason against `criteria` and `misconceptions` (DESIGN.md §6.7). The right decision is a SAR
/// for the launderer and a close for anyone else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReasonCriteria {
    pub client: ClientId,
    /// What a right reason meets.
    pub criteria: Vec<String>,
    /// What a right reason must not rest on.
    pub misconceptions: Vec<String>,
    /// The reason the debrief shows as right.
    pub model_answer: String,
    pub samples: SampleReasons,
}

/// Reasons written to test the criteria: the reason-grading check sends each to Jev as the game
/// would (PRD §6). Right and short right ones must be graded right, every other one not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SampleReasons {
    pub right: Vec<String>,
    /// Right, in a few words.
    pub short_right: Vec<String>,
    /// Resting on one of the client's misconceptions.
    pub misconception: Vec<String>,
    pub vague: Vec<String>,
    pub wrong: Vec<String>,
}

impl Scenario {
    pub fn client(&self, id: &ClientId) -> Option<&Client> {
        self.clients.iter().find(|c| &c.id == id)
    }

    pub fn account(&self, id: &AccountId) -> Option<&Account> {
        self.accounts.iter().find(|a| &a.id == id)
    }

    /// The day the game opens at the end of, and the first the player decides on: the day of the
    /// first laundering transaction, and never before [`EARLIEST_OPENING_DAY`] (PRD §3.2). A case
    /// that opened with no laundering yet would only ask the player to wait. The reason a case
    /// opens when it does is hidden information.
    pub fn opening_day(&self) -> Day {
        let laundering = &self.answer.laundering_txns;
        self.transactions
            .iter()
            .filter(|t| laundering.contains(&t.id))
            .map(|t| t.day)
            .min()
            .unwrap_or(EARLIEST_OPENING_DAY)
            .max(EARLIEST_OPENING_DAY)
    }

    /// Whether this version is guided practice. Ask it of a case's newest version: a game can be
    /// pinned to an older one, from before the case was guided.
    pub fn is_practice(&self) -> bool {
        self.answer.guide.is_some()
    }

    /// The guide's steps for `day`; `None` in a ranked case.
    pub fn guide_steps(&self, day: Day) -> Option<&[GuideStep]> {
        let guide = self.answer.guide.as_ref()?;
        let today = guide.days.iter().find(|d| d.day == day);
        Some(today.map_or(&[], |d| &d.steps))
    }

    /// A client's reason criteria.
    pub fn reasons(&self, id: &ClientId) -> Option<&ReasonCriteria> {
        self.answer.reasons.iter().find(|r| &r.client == id)
    }
}
