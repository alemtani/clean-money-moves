//! Scenario lint: the checks a scenario file must pass before it can be deployed.
//!
//! The admin repository's CI runs these on every scenario file (DESIGN.md §6.9), so the server
//! only ever loads files that passed. Structural checks come first, then the content checks
//! (complete KYC cards, enough decoys, no empty text, laundering visible in time, alerts that keep
//! the launderer in play, no dataset IDs).
//! The heuristic baselines are a separate command.
//!
//! Each rule is a small function over a shared [`Ctx`], which builds the indexes once. A new
//! check is a new rule; a new kind of ID reference is one more entry in [`references`].

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::{self, Write as _};
use std::ops::RangeInclusive;

use crate::alerts::{compute_rules, open_days, rulebook};
use crate::guide::lint_guide;
use crate::model::{
    Account, AccountId, Alert, AlertId, AlertRule, AlertUpdate, BankId, ClientId, Currency, Day,
    Holder, Minute, Scenario, Txn, TxnId,
};
use crate::model::{MAX_REASON_CHARS, ReasonCriteria, SampleReasons};
use crate::money::approx_eq;

/// An ID of any kind, for problems about IDs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Id {
    Bank(BankId),
    Account(AccountId),
    Client(ClientId),
    Txn(TxnId),
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Id::Bank(id) => write!(f, "bank {id}"),
            Id::Account(id) => write!(f, "account {id}"),
            Id::Client(id) => write!(f, "client {id}"),
            Id::Txn(id) => write!(f, "transaction {id}"),
        }
    }
}

/// One problem in a scenario file. [`lint`] reports all of them at once.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Problem {
    #[error("{0} is used twice")]
    Duplicate(Id),
    #[error("{referenced_by} names unknown {id}")]
    Unknown { referenced_by: String, id: Id },
    #[error("client {0} has no account")]
    ClientWithoutAccount(ClientId),
    #[error("{referenced_by} is on day {day}, outside 1 to the cash-out day")]
    DayOutOfRange { referenced_by: String, day: Day },
    #[error("{referenced_by} is at minute {minute}, outside the day (0 to 1439)")]
    MinuteOutOfRange {
        referenced_by: String,
        minute: Minute,
    },
    #[error("{referenced_by} has a negative amount")]
    NegativeAmount { referenced_by: String },
    #[error("no USD rate for {0:?}, which is used")]
    MissingUsdRate(Currency),
    #[error("the USD rate for {0:?} isn't positive")]
    BadUsdRate(Currency),
    #[error("max_sars is 0")]
    NoSars,
    #[error(
        "no day to decide on: the game opens on day {opening_day}, not before the cash-out day \
         {cash_out_day}"
    )]
    NoWinningSarDay { opening_day: Day, cash_out_day: Day },
    #[error("cash-out transaction {0} isn't labelled laundering")]
    CashOutNotLaundering(TxnId),
    #[error("cash-out transaction {txn} is on day {day}, not the cash-out day {cash_out_day}")]
    CashOutNotOnDayK {
        txn: TxnId,
        day: Day,
        cash_out_day: Day,
    },
    #[error("cash-out transaction {0} doesn't touch the launderer's accounts")]
    CashOutNotLaunderers(TxnId),
    #[error(
        "cash-out transaction {cash_out} isn't the last laundering transaction: {later} is later"
    )]
    CashOutNotLast { cash_out: TxnId, later: TxnId },
    #[error("the launderer, {0}, is also listed as a decoy")]
    LaundererIsDecoy(ClientId),
    #[error("decoy {0} is listed twice")]
    DuplicateDecoy(ClientId),
    #[error("transaction {txn} repeats transaction {same_as} in every column but its ID")]
    DuplicateRow { txn: TxnId, same_as: TxnId },
    #[error("transaction {0} touches no client's account")]
    TouchesNoClient(TxnId),
    #[error("{0} decoys; a scenario needs at least {MIN_DECOYS}")]
    TooFewDecoys(usize),
    #[error("{0} is empty")]
    EmptyText(String),
    #[error("client {0}'s expected activity names no payment format")]
    NoExpectedFormats(ClientId),
    #[error("client {0}'s expected {1} isn't a number of at least 0")]
    BadExpectedAmount(ClientId, &'static str),
    #[error("no laundering transaction is visible before the cash-out day {cash_out_day}")]
    NoLaunderingBeforeCashOut { cash_out_day: Day },
    #[error("{at} contains {found:?}, which looks like a dataset ID")]
    DatasetId { at: String, found: String },
    #[error("rulebook version {0} is unknown to this lint")]
    UnknownRulebook(u32),
    #[error("alert {0} isn't what the file's rulebook computes from the transactions")]
    AlertsDiffer(AlertId),
    #[error(
        "the launderer launders on day {0} but has no alert: change the scenario's data, never \
         the rules"
    )]
    NoAlertOnLaunderingDay(Day),
    #[error(
        "the laundering starts on day {0} but opens no new alert on the launderer: change the \
         scenario's data, never the rules"
    )]
    NoNewAlertAtStart(Day),
    #[error(
        "the launderer has no alert on day {0} that opened since the laundering started: change \
         the scenario's data, never the rules"
    )]
    LaundererLeavesQueue(Day),
    #[error(
        "report_from_day is day {day}, outside the days the player can report on, {opening_day} to \
         {last_day}"
    )]
    ReportDayOutsidePlay {
        day: Day,
        opening_day: Day,
        last_day: Day,
    },
    #[error("the walkthrough has no step for day {0}")]
    NoWalkthroughStep(Day),
    #[error("the walkthrough's step for day {0} is out of order or repeated")]
    WalkthroughOutOfOrder(Day),
    #[error("client {0} has no reason criteria")]
    NoReasonCriteria(ClientId),
    #[error("client {0}'s reason criteria are listed twice")]
    DuplicateReasonCriteria(ClientId),
    #[error("client {0}'s reason criteria have no criterion")]
    NoCriteria(ClientId),
    #[error("client {0}'s reason criteria have no misconception")]
    NoMisconceptions(ClientId),
    #[error("client {0} has no {1} sample reason")]
    NoSamples(ClientId, &'static str),
    #[error("a {1} sample reason for client {0} is longer than {MAX_REASON_CHARS} characters")]
    SampleTooLong(ClientId, &'static str),
    #[error(
        "the guide's days must run from the opening day without a gap: day {0} is out of place"
    )]
    GuideDayOutOfPlace(Day),
    #[error("the guide's day {0} has no steps")]
    GuideDayEmpty(Day),
    #[error("the guide goes on to day {0}, when the money is gone")]
    GuideDayTooLate(Day),
    #[error("the guide leaves the player with no takeaways")]
    NoTakeaways,
    #[error("the guide's last day doesn't report the launderer")]
    GuideDoesNotCatch,
    #[error("the guide's day {day}, step {step}: {problem}")]
    GuideStep {
        day: Day,
        /// From 1.
        step: usize,
        problem: GuideProblem,
    },
}

/// What's wrong with one step of a guide.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GuideProblem {
    #[error("client {0} isn't open")]
    ClientNotOpen(ClientId),
    #[error("it lights or decides on a client, but names none")]
    NoClient,
    #[error("it shows or lights day {0}, which hasn't come")]
    DayNotReached(Day),
    #[error("the client has no {0:?} alert by the day shown")]
    NoAlert(AlertRule),
    #[error("{0:?} hasn't dealt with the client by the day shown")]
    NoCounterparty(String),
    #[error("{0:?} isn't in the alert lit with it")]
    NotInAlert(String),
    #[error("it reports a client who isn't the launderer, or closes the one who is")]
    WrongDecision,
    #[error("its reason isn't one of the client's right samples, so Jev never checked it")]
    ReasonNotChecked,
    #[error("it says who the launderer is, or uses the word")]
    NamesLaunderer,
}

/// Hard decoys per scenario, at least (DECISIONS.md, "Profiles and decoys").
const MIN_DECOYS: usize = 2;

/// Every problem in `s`. Empty means the file can be deployed.
pub fn lint(s: &Scenario) -> Vec<Problem> {
    let ctx = Ctx::new(s);
    RULES.iter().flat_map(|rule| rule(&ctx)).collect()
}

/// The checks, in the order their problems are reported.
const RULES: &[fn(&Ctx) -> Vec<Problem>] = &[
    ids_unique,
    rows_distinct,
    references_resolve,
    client_accounts,
    days_and_minutes,
    amounts,
    usd_rates,
    rules_leave_a_winning_day,
    decoys,
    cash_out,
    transactions_touch_a_client,
    enough_decoys,
    text_present,
    expected_activity,
    laundering_before_cash_out,
    no_dataset_ids,
    alerts_as_computed,
    alert_on_every_laundering_day,
    new_alert_as_laundering_starts,
    launderer_stays_in_queue,
    reason_criteria,
    trail,
    guide,
];

/// The scenario with the indexes the rules share, built once.
struct Ctx<'a> {
    s: &'a Scenario,
    /// The cash-out day.
    k: Day,
    /// Public accounts, then hidden ones. They share one ID namespace.
    all_accounts: Vec<&'a Account>,
    public_accounts: HashSet<&'a AccountId>,
    known: HashSet<Id>,
    txns: BTreeMap<&'a TxnId, &'a Txn>,
    movements: Vec<Movement<'a>>,
    /// The days before the cash-out with a laundering transaction. The first is the day the
    /// laundering starts.
    laundering_days: BTreeSet<Day>,
    /// The days each of the launderer's alerts is open.
    launderer_alerts: Vec<RangeInclusive<Day>>,
}

impl<'a> Ctx<'a> {
    fn new(s: &'a Scenario) -> Self {
        let all_accounts: Vec<&Account> =
            s.accounts.iter().chain(&s.answer.hidden_accounts).collect();
        let k = s.answer.cash_out_day;
        let laundering = |t: &&Txn| s.answer.laundering_txns.contains(&t.id);
        let days = s.transactions.iter().filter(laundering).map(|t| t.day);
        let open_days = open_days(s);
        let launderers = s.alerts.iter().filter(|a| a.client == s.answer.launderer);
        Ctx {
            s,
            k,
            laundering_days: days.filter(|&day| day < k).collect(),
            launderer_alerts: launderers
                .filter_map(|a| open_days.get(&a.id).cloned())
                .collect(),
            public_accounts: s.accounts.iter().map(|a| &a.id).collect(),
            known: all_ids(s, &all_accounts).into_iter().collect(),
            txns: s.transactions.iter().map(|t| (&t.id, t)).collect(),
            movements: movements(s),
            all_accounts,
        }
    }
}

/// Every ID the scenario defines, duplicates included.
fn all_ids(s: &Scenario, all_accounts: &[&Account]) -> Vec<Id> {
    let banks = s.banks.iter().map(|b| Id::Bank(b.id.clone()));
    let accounts = all_accounts.iter().map(|a| Id::Account(a.id.clone()));
    let clients = s.clients.iter().map(|c| Id::Client(c.id.clone()));
    let txns = s.transactions.iter().map(|t| Id::Txn(t.id.clone()));
    banks.chain(accounts).chain(clients).chain(txns).collect()
}

// ── IDs and references ──────────────────────────────────────────────────────────────────────

fn ids_unique(ctx: &Ctx) -> Vec<Problem> {
    let mut seen = BTreeSet::new();
    let dupes: BTreeSet<Id> = all_ids(ctx.s, &ctx.all_accounts)
        .into_iter()
        .filter(|id| !seen.insert(id.clone()))
        .collect();
    dupes.into_iter().map(Problem::Duplicate).collect()
}

/// No two transactions match in every column but the ID: the player couldn't tell them apart,
/// so a repeated row reads as one payment shown twice. Each repeat is reported against the
/// first such row in file order.
fn rows_distinct(ctx: &Ctx) -> Vec<Problem> {
    let same_row = |a: &Txn, b: &Txn| {
        &Txn {
            id: b.id.clone(),
            ..a.clone()
        } == b
    };
    let mut firsts: HashMap<(Day, Minute, &AccountId, &AccountId), Vec<&Txn>> = HashMap::new();
    let mut p = Vec::new();
    for t in &ctx.s.transactions {
        let candidates = firsts.entry((t.day, t.minute, &t.from, &t.to)).or_default();
        match candidates.iter().find(|first| same_row(first, t)) {
            Some(first) => p.push(Problem::DuplicateRow {
                txn: t.id.clone(),
                same_as: first.id.clone(),
            }),
            None => candidates.push(t),
        }
    }
    p
}

/// A reference from somewhere in the scenario to an ID that must exist.
struct Ref {
    by: String,
    id: Id,
    /// Whether a hidden account may satisfy it. Only hidden hops may use hidden accounts.
    hidden_ok: bool,
}

/// Every ID reference in the scenario.
fn references(s: &Scenario, all_accounts: &[&Account]) -> Vec<Ref> {
    let r = |by: &str, id: Id| Ref {
        by: by.to_string(),
        id,
        hidden_ok: false,
    };
    let mut refs = vec![r("case", Id::Bank(s.case.bank.clone()))];
    for a in all_accounts {
        let by = format!("account {}", a.id);
        refs.push(r(&by, Id::Bank(a.bank.clone())));
        if let Holder::Client { client } = &a.holder {
            refs.push(r(&by, Id::Client(client.clone())));
        }
    }
    for t in &s.transactions {
        let by = format!("transaction {}", t.id);
        refs.push(r(&by, Id::Account(t.from.clone())));
        refs.push(r(&by, Id::Account(t.to.clone())));
    }
    for (i, h) in s.answer.hidden_hops.iter().enumerate() {
        let by = format!("hidden hop {}", i + 1);
        for account in [&h.from, &h.to] {
            refs.push(Ref {
                hidden_ok: true,
                ..r(&by, Id::Account(account.clone()))
            });
        }
    }
    refs.push(r("launderer", Id::Client(s.answer.launderer.clone())));
    let laundering = s.answer.laundering_txns.iter();
    refs.extend(laundering.map(|t| r("laundering_txns", Id::Txn(t.clone()))));
    refs.extend(
        s.answer
            .decoys
            .iter()
            .map(|d| r("decoy", Id::Client(d.client.clone()))),
    );
    refs.extend(
        s.answer
            .reasons
            .iter()
            .map(|c| r("reason criteria", Id::Client(c.client.clone()))),
    );
    refs.push(r("cash_out_txn", Id::Txn(s.answer.cash_out_txn.clone())));
    refs
}

fn references_resolve(ctx: &Ctx) -> Vec<Problem> {
    let resolves = |r: &Ref| match &r.id {
        Id::Account(a) if !r.hidden_ok => ctx.public_accounts.contains(a),
        id => ctx.known.contains(id),
    };
    references(ctx.s, &ctx.all_accounts)
        .into_iter()
        .filter(|r| !resolves(r))
        .map(|r| Problem::Unknown {
            referenced_by: r.by,
            id: r.id,
        })
        .collect()
}

fn client_accounts(ctx: &Ctx) -> Vec<Problem> {
    let with_accounts: BTreeSet<&ClientId> = ctx
        .all_accounts
        .iter()
        .filter_map(|a| match &a.holder {
            Holder::Client { client } => Some(client),
            Holder::External { .. } => None,
        })
        .collect();
    ctx.s
        .clients
        .iter()
        .filter(|c| !with_accounts.contains(&c.id))
        .map(|c| Problem::ClientWithoutAccount(c.id.clone()))
        .collect()
}

// ── Money movements: transactions and hidden hops ───────────────────────────────────────────

/// What the time, amount and currency rules need from a transaction or a hidden hop.
struct Movement<'a> {
    by: String,
    day: Day,
    minute: Minute,
    amounts: Vec<f64>,
    currencies: Vec<&'a Currency>,
}

fn movements(s: &Scenario) -> Vec<Movement<'_>> {
    let txns = s.transactions.iter().map(|t| Movement {
        by: format!("transaction {}", t.id),
        day: t.day,
        minute: t.minute,
        amounts: vec![t.amount_paid, t.amount_received],
        currencies: vec![&t.currency_paid, &t.currency_received],
    });
    let hops = s
        .answer
        .hidden_hops
        .iter()
        .enumerate()
        .map(|(i, h)| Movement {
            by: format!("hidden hop {}", i + 1),
            day: h.day,
            minute: h.minute,
            amounts: vec![h.amount_paid],
            currencies: vec![&h.currency_paid],
        });
    txns.chain(hops).collect()
}

fn days_and_minutes(ctx: &Ctx) -> Vec<Problem> {
    let in_play = |day: Day| (1..=ctx.k).contains(&day);
    let mut p = Vec::new();
    for m in &ctx.movements {
        if !in_play(m.day) {
            p.push(Problem::DayOutOfRange {
                referenced_by: m.by.clone(),
                day: m.day,
            });
        }
        if m.minute >= 24 * 60 {
            p.push(Problem::MinuteOutOfRange {
                referenced_by: m.by.clone(),
                minute: m.minute,
            });
        }
    }
    let walkthrough = ctx
        .s
        .answer
        .walkthrough
        .iter()
        .filter(|step| !in_play(step.day));
    p.extend(walkthrough.map(|step| Problem::DayOutOfRange {
        referenced_by: "walkthrough".into(),
        day: step.day,
    }));
    p
}

fn amounts(ctx: &Ctx) -> Vec<Problem> {
    let negative = ctx
        .movements
        .iter()
        .filter(|m| m.amounts.iter().any(|&a| a < 0.0));
    negative
        .map(|m| Problem::NegativeAmount {
            referenced_by: m.by.clone(),
        })
        .collect()
}

fn usd_rates(ctx: &Ctx) -> Vec<Problem> {
    let used: BTreeSet<&Currency> = ctx
        .movements
        .iter()
        .flat_map(|m| m.currencies.iter().copied())
        // The view converts every amount to it.
        .chain([&ctx.s.case.home_currency])
        .collect();
    used.into_iter()
        .filter_map(|&c| match ctx.s.usd_rates.get(&c) {
            None => Some(Problem::MissingUsdRate(c)),
            Some(rate) if *rate <= 0.0 => Some(Problem::BadUsdRate(c)),
            Some(_) => None,
        })
        .collect()
}

// ── Rules, decoys and the cash-out ──────────────────────────────────────────────────────────

/// At least one SAR, and at least one winning SAR day (the opening day to k − 1).
fn rules_leave_a_winning_day(ctx: &Ctx) -> Vec<Problem> {
    let mut p = unless(ctx.s.rules.max_sars > 0, || Problem::NoSars);
    let opening_day = ctx.s.opening_day();
    p.extend(unless(opening_day < ctx.k, || Problem::NoWinningSarDay {
        opening_day,
        cash_out_day: ctx.k,
    }));
    p
}

fn decoys(ctx: &Ctx) -> Vec<Problem> {
    let launderer = &ctx.s.answer.launderer;
    let mut seen = BTreeSet::new();
    let mut p = Vec::new();
    for d in &ctx.s.answer.decoys {
        if &d.client == launderer {
            p.push(Problem::LaundererIsDecoy(d.client.clone()));
        }
        if !seen.insert(&d.client) {
            p.push(Problem::DuplicateDecoy(d.client.clone()));
        }
    }
    p
}

/// The cash-out is the launderer's last laundering transaction, on day k. An unknown cash-out
/// ID is reported by [`references_resolve`].
fn cash_out(ctx: &Ctx) -> Vec<Problem> {
    let answer = &ctx.s.answer;
    let id = &answer.cash_out_txn;
    let Some(cash_out) = ctx.txns.get(id) else {
        return Vec::new();
    };
    let mut p = Vec::new();
    if !answer.laundering_txns.contains(id) {
        p.push(Problem::CashOutNotLaundering(id.clone()));
    }
    if cash_out.day != ctx.k {
        p.push(Problem::CashOutNotOnDayK {
            txn: id.clone(),
            day: cash_out.day,
            cash_out_day: ctx.k,
        });
    }
    let launderers = |account: &AccountId| {
        ctx.s.account(account).is_some_and(
            |a| matches!(&a.holder, Holder::Client { client } if client == &answer.launderer),
        )
    };
    if !(launderers(&cash_out.from) || launderers(&cash_out.to)) {
        p.push(Problem::CashOutNotLaunderers(id.clone()));
    }
    let when = |t: &Txn| (t.day, t.minute);
    let later = answer
        .laundering_txns
        .iter()
        .filter_map(|l| ctx.txns.get(l));
    p.extend(
        later
            .filter(|t| when(t) > when(cash_out))
            .map(|t| Problem::CashOutNotLast {
                cash_out: id.clone(),
                later: t.id.clone(),
            }),
    );
    p
}

/// Every transaction has a client's account on at least one side: the bank only sees its
/// clients' transactions, and the player view takes its counterparties from them.
fn transactions_touch_a_client(ctx: &Ctx) -> Vec<Problem> {
    let clients = |id: &AccountId| {
        ctx.s
            .account(id)
            .is_some_and(|a| matches!(a.holder, Holder::Client { .. }))
    };
    ctx.s
        .transactions
        .iter()
        .filter(|t| !clients(&t.from) && !clients(&t.to))
        .map(|t| Problem::TouchesNoClient(t.id.clone()))
        .collect()
}

// ── Content ─────────────────────────────────────────────────────────────────────────────────

/// No problem if `ok`, otherwise the one `problem` makes.
fn unless(ok: bool, problem: impl FnOnce() -> Problem) -> Vec<Problem> {
    if ok { Vec::new() } else { vec![problem()] }
}

/// A decoy listed twice is [`decoys`]'s problem, not this rule's.
fn enough_decoys(ctx: &Ctx) -> Vec<Problem> {
    let n = ctx.s.answer.decoys.len();
    unless(n >= MIN_DECOYS, || Problem::TooFewDecoys(n))
}

/// Authored text the player or the debrief shows is never blank. Whether every counterparty and
/// transaction got a content entry at all is the extractor's check; this is the finished file's.
fn text_present(ctx: &Ctx) -> Vec<Problem> {
    let s = ctx.s;
    let mut texts: Vec<(String, &str)> = Vec::new();
    for c in &s.clients {
        texts.push((format!("client {}'s description", c.id), &c.description));
        let what = |field| format!("client {}'s expected {field}", c.id);
        texts.push((what("counterparties"), &c.expected.counterparties));
        texts.push((what("source of funds"), &c.expected.source_of_funds));
    }
    for t in &s.transactions {
        texts.push((format!("transaction {}'s reference", t.id), &t.reference));
    }
    for a in &ctx.all_accounts {
        if let Holder::External { name } = &a.holder {
            texts.push((format!("account {}'s name", a.id), name));
        }
    }
    for d in &s.answer.decoys {
        let what = |field| format!("decoy {}'s {field}", d.client);
        texts.push((what("misconception"), &d.misconception));
        texts.push((what("explanation"), &d.explanation));
    }
    for r in &s.answer.reasons {
        texts.extend(reason_texts(r));
    }
    texts
        .into_iter()
        .filter(|(_, text)| text.trim().is_empty())
        .map(|(what, _)| Problem::EmptyText(what))
        .collect()
}

/// A client's reason criteria's text, each named for a problem, e.g. "client A's criterion 2".
fn reason_texts<'a>(r: &'a ReasonCriteria) -> Vec<(String, &'a str)> {
    let what = |field: &str| format!("client {}'s {field}", r.client);
    let mut texts = vec![(what("model answer"), r.model_answer.as_str())];
    let numbered = |field: &str, list: &'a [String]| numbered(&r.client, field, list);
    texts.extend(numbered("criterion", &r.criteria));
    texts.extend(numbered("misconception", &r.misconceptions));
    for (kind, samples) in sample_kinds(&r.samples) {
        texts.extend(numbered(&format!("{kind} sample"), samples));
    }
    texts
}

/// Each text in `list`, named by its field and its place from 1.
fn numbered<'a>(client: &ClientId, field: &str, list: &'a [String]) -> Vec<(String, &'a str)> {
    let name = |i: usize| format!("client {client}'s {field} {}", i + 1);
    list.iter()
        .enumerate()
        .map(|(i, t)| (name(i), t.as_str()))
        .collect()
}

/// Each kind of sample reason, by its name in problems.
fn sample_kinds(s: &SampleReasons) -> [(&'static str, &[String]); 5] {
    [
        ("right", &s.right),
        ("short right", &s.short_right),
        ("misconception", &s.misconception),
        ("vague", &s.vague),
        ("wrong", &s.wrong),
    ]
}

/// What the debrief's trail needs: a day in play marked as the first to report on,
/// and one walkthrough step for every day from the opening day to the cash-out, in day order.
/// Steps for the days before it are optional.
fn trail(ctx: &Ctx) -> Vec<Problem> {
    let s = ctx.s;
    let opening_day = s.opening_day();
    let in_play = opening_day..ctx.k;
    let day = s.answer.report_from_day;
    let mut p = unless(in_play.contains(&day), || Problem::ReportDayOutsidePlay {
        day,
        opening_day,
        last_day: ctx.k.saturating_sub(1),
    });
    let days: Vec<Day> = s.answer.walkthrough.iter().map(|step| step.day).collect();
    let missing = (opening_day..=ctx.k).filter(|day| !days.contains(day));
    p.extend(missing.map(Problem::NoWalkthroughStep));
    let unordered = days.windows(2).filter(|pair| pair[1] <= pair[0]);
    p.extend(unordered.map(|pair| Problem::WalkthroughOutOfOrder(pair[1])));
    p
}

/// A practice case's guide can be played on this scenario ([`lint_guide`]).
fn guide(ctx: &Ctx) -> Vec<Problem> {
    lint_guide(ctx.s)
}

/// Every client has one entry of reason criteria, with at least one criterion and
/// one misconception, and a sample reason of every kind that the game would accept. Their text
/// is [`text_present`]'s, and an entry for an unknown client [`references_resolve`]'s.
fn reason_criteria(ctx: &Ctx) -> Vec<Problem> {
    let reasons = &ctx.s.answer.reasons;
    let mut p = Vec::new();
    for c in &ctx.s.clients {
        let n = reasons.iter().filter(|r| r.client == c.id).count();
        p.extend(unless(n > 0, || Problem::NoReasonCriteria(c.id.clone())));
        p.extend(unless(n < 2, || {
            Problem::DuplicateReasonCriteria(c.id.clone())
        }));
    }
    for r in reasons {
        p.extend(reason_entry(r));
    }
    p
}

fn reason_entry(r: &ReasonCriteria) -> Vec<Problem> {
    let id = || r.client.clone();
    let mut p = unless(!r.criteria.is_empty(), || Problem::NoCriteria(id()));
    p.extend(unless(!r.misconceptions.is_empty(), || {
        Problem::NoMisconceptions(id())
    }));
    for (kind, samples) in sample_kinds(&r.samples) {
        p.extend(unless(!samples.is_empty(), || {
            Problem::NoSamples(id(), kind)
        }));
        let too_long = samples.iter().any(|s| s.chars().count() > MAX_REASON_CHARS);
        p.extend(unless(!too_long, || Problem::SampleTooLong(id(), kind)));
    }
    p
}

/// Every KYC card's expected activity is complete: at least one payment format, and daily
/// amounts that are numbers of at least 0 (a client may expect no money in, or none out). Its
/// text is [`text_present`]'s.
fn expected_activity(ctx: &Ctx) -> Vec<Problem> {
    let mut p = Vec::new();
    for c in &ctx.s.clients {
        let e = &c.expected;
        p.extend(unless(!e.formats.is_empty(), || {
            Problem::NoExpectedFormats(c.id.clone())
        }));
        for (amount, what) in [
            (e.daily_in, "daily money in"),
            (e.daily_out, "daily money out"),
        ] {
            // A comparison with NaN is false, so NaN is refused too.
            let ok = amount >= 0.0 && amount.is_finite();
            p.extend(unless(ok, || {
                Problem::BadExpectedAmount(c.id.clone(), what)
            }));
        }
    }
    p
}

/// The player can only win on days 1 to k − 1, so some laundering has to show by then.
fn laundering_before_cash_out(ctx: &Ctx) -> Vec<Problem> {
    unless(!ctx.laundering_days.is_empty(), || {
        Problem::NoLaunderingBeforeCashOut {
            cash_out_day: ctx.k,
        }
    })
}

/// No string anywhere in the file, hidden parts included, carries a dataset name number or an
/// account or entity ID, so the case can't be looked up in the public dataset (DESIGN.md §5.3).
fn no_dataset_ids(ctx: &Ctx) -> Vec<Problem> {
    let json = serde_json::to_value(ctx.s).expect("a scenario always serializes");
    let mut p = Vec::new();
    for_each_string(&json, &mut String::new(), &mut |at, text| {
        let found = dataset_numbers(text).chain(dataset_hex_ids(text));
        p.extend(found.map(|found| Problem::DatasetId {
            at: at.to_string(),
            found: found.to_string(),
        }));
    });
    p
}

/// Calls `f` with the JSON pointer and text of every string value under `v`.
fn for_each_string(v: &serde_json::Value, at: &mut String, f: &mut impl FnMut(&str, &str)) {
    use serde_json::Value;
    let mut descend = |key: &dyn fmt::Display, child: &Value, at: &mut String| {
        let len = at.len();
        write!(at, "/{key}").expect("writing to a String can't fail");
        for_each_string(child, at, f);
        at.truncate(len);
    };
    match v {
        Value::String(text) => f(at, text),
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                descend(&i, child, at);
            }
        }
        Value::Object(fields) => {
            for (key, child) in fields {
                descend(key, child, at);
            }
        }
        _ => {}
    }
}

/// HI-Small numbers its bank and entity names ("UK Bank #29", "Corporation #33520"): every "#",
/// optional spaces and digits in `text`. Any such number is refused, not only after a known
/// word, so a numbering style nobody listed can't slip through; an authored reference writes
/// "ORDER 4471" instead.
fn dataset_numbers(text: &str) -> impl Iterator<Item = &str> {
    let b = text.as_bytes();
    // The offset after the run of bytes from `i` that match `want`.
    let past =
        move |i: usize, want: fn(&u8) -> bool| i + b[i..].iter().take_while(|c| want(c)).count();
    text.match_indices('#').filter_map(move |(hash, _)| {
        let digits = past(hash + 1, |c| *c == b' ');
        let end = past(digits, u8::is_ascii_digit);
        (end > digits).then(|| &text[hash..end])
    })
}

/// HI-Small's account and entity IDs are nine hex digits starting "80" (`800A60A40`): every
/// such word in `text`, where words are split on anything that isn't an ASCII letter or digit.
fn dataset_hex_ids(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| {
            word.len() == 9 && word.starts_with("80") && word.chars().all(|c| c.is_ascii_hexdigit())
        })
}

// ── Alerts ──────────────────────────────────────────────────────────────────────────────────

/// The stored alerts are what the file's rulebook computes from the transactions (PRD §3.8):
/// each alert that differs, or is in only one of the two lists, is a problem, named by its ID.
fn alerts_as_computed(ctx: &Ctx) -> Vec<Problem> {
    let s = ctx.s;
    let Some(rules) = rulebook(s.rulebook_version) else {
        return vec![Problem::UnknownRulebook(s.rulebook_version)];
    };
    let computed = compute_rules(s, rules);
    let stored = &s.alerts;
    let mut differ: Vec<&AlertId> = Vec::new();
    for i in 0..stored.len().max(computed.len()) {
        let (a, b) = (stored.get(i), computed.get(i));
        if a.zip(b).is_some_and(|(a, b)| same_alert(a, b)) {
            continue;
        }
        differ.extend(a.map(|a| &a.id));
        differ.extend(b.map(|b| &b.id));
    }
    let mut seen = HashSet::new();
    differ
        .into_iter()
        .filter(|id| seen.insert(*id))
        .map(|id| Problem::AlertsDiffer(id.clone()))
        .collect()
}

/// Equal, with amounts compared up to rounding.
fn same_alert(a: &Alert, b: &Alert) -> bool {
    a.id == b.id
        && a.client == b.client
        && a.rule == b.rule
        && a.updates.len() == b.updates.len()
        && a.updates
            .iter()
            .zip(&b.updates)
            .all(|(x, y)| same_update(x, y))
}

fn same_update(a: &AlertUpdate, b: &AlertUpdate) -> bool {
    let as_json = |m| serde_json::to_value(m).expect("a measurement serializes");
    a.day == b.day
        && a.minute == b.minute
        && a.txns == b.txns
        && same_json(&as_json(&a.measured), &as_json(&b.measured))
}

/// Equal JSON, with numbers compared up to rounding.
fn same_json(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x
            .as_f64()
            .zip(y.as_f64())
            .is_some_and(|(x, y)| approx_eq(x, y)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| same_json(v, w)))
        }
        _ => a == b,
    }
}

// The three rules that keep the launderer in play (PRD §4.2), and the only ones on when clients
// alert. A case that passes the third passes the other two. Each is still its own rule, so that
// each says what's wrong, and one can change without the others.

/// On every day with laundering before the cash-out, the launderer has an alert.
fn alert_on_every_laundering_day(ctx: &Ctx) -> Vec<Problem> {
    let alerted = |day: &Day| ctx.launderer_alerts.iter().any(|open| open.contains(day));
    ctx.laundering_days
        .iter()
        .filter(|day| !alerted(day))
        .map(|&day| Problem::NoAlertOnLaunderingDay(day))
        .collect()
}

/// The day the laundering starts opens a new alert on the launderer, so a player who closed them
/// earlier sees them again.
fn new_alert_as_laundering_starts(ctx: &Ctx) -> Vec<Problem> {
    let Some(&start) = ctx.laundering_days.first() else {
        return Vec::new();
    };
    let opens = ctx.launderer_alerts.iter().any(|a| *a.start() == start);
    unless(opens, || Problem::NoNewAlertAtStart(start))
}

/// From the day the laundering starts to the day before the cash-out, the launderer has an alert
/// opened since it started. An older one may have been closed, and then it brings nobody back.
fn launderer_stays_in_queue(ctx: &Ctx) -> Vec<Problem> {
    let Some(&start) = ctx.laundering_days.first() else {
        return Vec::new();
    };
    let queued = |day: &Day| {
        let mut since = ctx.launderer_alerts.iter().filter(|a| *a.start() >= start);
        since.any(|open| open.contains(day))
    };
    (start..ctx.k)
        .filter(|day| !queued(day))
        .map(Problem::LaundererLeavesQueue)
        .collect()
}
