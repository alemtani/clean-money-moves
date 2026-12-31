//! What the player sees: the game view (DESIGN.md §6.5) and the debrief (§6.7).
//!
//! These types are the contract with the web app; `ts-rs` generates its TypeScript types from
//! them. The game view has no field for the launderer, the labels, the cash-out day or future
//! days, so it can't carry them. Only [`DebriefView`], built once a game has ended, reveals them.

use scenario::{
    AccountId, AlertId, AlertRule, ClientId, ClientKind, Currency, Day, Direction,
    ExpectedActivity, GuideStep, Minute, PaymentFormat, ScenarioId, Takeaway, TxnId, Typology,
    Weekday,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{GameId, Outcome, SarResult};

/// Everything the player can see of a game, returned whole by every game endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GameView {
    pub game_id: GameId,
    /// The number of actions applied so far. Also the `ETag`.
    pub version: u32,
    pub case: CaseHeader,
    pub status: Status,
    /// SARs filed so far, in order.
    pub sars: Vec<SarView>,
    /// The result of last night's SAR: the morning banner, or, when the game ended that night, the
    /// verdict screen's.
    pub banner: Option<SarBanner>,
    /// The open clients: the ones that can still be decided on. Each has a tab.
    pub clients: Vec<ClientView>,
    /// Clients closed, or cleared by a wrong SAR, in the order they were decided. No tab.
    pub resolved: Vec<ResolvedView>,
    /// The alerts of clients still open, each as it stood at the end of the view's day, most
    /// recently updated first, ties in rulebook order.
    pub alerts: Vec<AlertView>,
    /// The other accounts in the released transactions: external ones, and resolved clients'
    /// accounts under the client's name.
    pub counterparties: Vec<CounterpartyView>,
    /// Days 1 to the current day only, in time order, each with a side in an open client's
    /// accounts.
    pub transactions: Vec<TxnView>,
    pub facts: Facts,
    /// Today's steps in guided practice, in order. `None` in a ranked case and once it has ended.
    pub guide: Option<Vec<GuideStep>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseHeader {
    pub scenario_id: ScenarioId,
    pub title: String,
    pub bank_name: String,
    pub country: String,
    pub home_currency: Currency,
    pub briefing: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
pub enum Status {
    /// Every client in `clients` can be decided on today; at most one SAR a day.
    Playing {
        day: Day,
        weekday: Weekday,
        sars_left: u8,
    },
    /// `near_miss` (DESIGN.md §2.1) says when the launderer's last payment was due out, on a
    /// catch on the last day of play. `None` otherwise.
    Ended {
        outcome: Outcome,
        last_day: Day,
        verdict: Verdict,
        near_miss: Option<String>,
    },
}

/// How the game ended, in words, the same in every case (DESIGN.md §2.2): the app shows them as
/// they come.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Verdict {
    pub headline: String,
    pub detail: String,
}

impl From<Outcome> for Verdict {
    fn from(outcome: Outcome) -> Self {
        let (headline, detail) = match outcome {
            Outcome::Caught => (
                "You caught the launderer",
                "Your report went in before the money got away.",
            ),
            Outcome::ClosedLaunderer => (
                "You cleared the launderer",
                "You closed their case without a report, and the money got away.",
            ),
            Outcome::OutOfSars => (
                "You're out of reports",
                "Both went to innocent clients, and the launderer got away.",
            ),
            Outcome::MoneyGone => (
                "The money's gone",
                "The launderer cashed out before you reported them.",
            ),
            Outcome::GaveUp => (
                "You gave up",
                "The case is closed, and the launderer got away.",
            ),
        };
        Verdict {
            headline: headline.into(),
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SarView {
    /// 1 for the first SAR.
    pub index: u8,
    /// The day it was filed, at the end of that day.
    pub day: Day,
    pub client: ClientId,
    pub result: SarResult,
    pub reason: String,
}

/// A client that has left the tabs: closed, or taken off by a SAR that found nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResolvedView {
    pub client: ClientId,
    pub name: String,
    /// The day it was decided, at the end of that day.
    pub day: Day,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SarBanner {
    pub result: SarResult,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ClientView {
    pub id: ClientId,
    pub name: String,
    pub kind: ClientKind,
    pub category: Option<String>,
    pub description: String,
    /// The KYC card's expected activity. Its number of accounts is `accounts`' length.
    pub expected: ExpectedActivity,
    pub accounts: Vec<AccountView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccountView {
    pub id: AccountId,
    pub number: String,
    pub bank_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CounterpartyView {
    pub account: AccountId,
    pub name: String,
    pub number: String,
    pub bank_name: String,
}

/// One released transaction: every dataset column except the label, plus the reference and its
/// amounts in the bank's home currency, worked out by the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TxnView {
    pub id: TxnId,
    pub day: Day,
    pub minute: Minute,
    pub from: AccountId,
    pub to: AccountId,
    pub amount_paid: f64,
    pub currency_paid: Currency,
    pub amount_received: f64,
    pub currency_received: Currency,
    pub home_paid: f64,
    pub home_received: f64,
    pub format: PaymentFormat,
    pub reference: String,
    /// The alerts of open clients it belongs to, through the view's day.
    pub alerts: Vec<AlertId>,
}

/// An alert of an open client (PRD §3.8): its updates through the view's day only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AlertView {
    pub id: AlertId,
    pub client: ClientId,
    pub rule: AlertRule,
    /// In day order; the first opened it. The last is where the alert stands.
    pub updates: Vec<AlertUpdateView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AlertUpdateView {
    pub day: Day,
    /// The time of the latest transaction it adds.
    pub minute: Minute,
    pub change: AlertChange,
    /// The transactions it adds, in time order.
    pub txns: Vec<TxnId>,
    /// The transactions its rationale counts, in time order: those of `txns`, and earlier ones the
    /// rule still looks back to.
    pub counted: Vec<TxnId>,
    /// Those of `txns` the rule is about, rather than the client's whole day: payments with a new
    /// counterparty for a funnel, every one for similar or round amounts or foreign activity, none for other
    /// rules.
    pub singled_out: Vec<TxnId>,
    pub rationale: Rationale,
}

/// Whether an update opened its alert or added to it: on the day of the update, the alert is
/// "new" or "updated".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AlertChange {
    Opened,
    Updated,
}

/// What the rule measured at an update, against its thresholds. Rules measure in USD; amounts
/// here are converted to the bank's home currency, as the KYC card's are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "rule", rename_all = "snake_case")]
#[ts(export)]
pub enum Rationale {
    /// `share_out` of `money_in_home` went out over days `window_from` to `window_to`.
    RapidMovement {
        window_from: Day,
        window_to: Day,
        money_in_home: f64,
        money_out_home: f64,
        share_out: f64,
        min_share_out: f64,
        min_money_in_home: f64,
    },
    /// `senders` paid in over the window, `new_senders` of them for the first time in it, and
    /// `new_today` of those on its last day.
    FunnelIn {
        window_from: Day,
        window_to: Day,
        senders: u32,
        new_senders: u32,
        new_today: u32,
        min_senders: u32,
        min_new: u32,
    },
    /// `recipients` were paid over the window, `new_recipients` of them for the first time in it, and
    /// `new_today` of those on its last day.
    FunnelOut {
        window_from: Day,
        window_to: Day,
        recipients: u32,
        new_recipients: u32,
        new_today: u32,
        min_recipients: u32,
        min_new: u32,
    },
    /// The day's money in and out against the KYC card's expected daily amounts, and which of the two went over.
    AboveExpectedProfile {
        window_from: Day,
        window_to: Day,
        money_in_home: f64,
        expected_in_home: f64,
        in_over: bool,
        money_out_home: f64,
        expected_out_home: f64,
        out_over: bool,
        max_share: f64,
    },
    /// The day's money in plus money out against the daily average of the days before it.
    ChangeFromPrevious {
        window_from: Day,
        window_to: Day,
        volume_home: f64,
        previous_average_home: f64,
        min_multiple: f64,
        min_volume_home: f64,
    },
    /// `count` payments one way over the window, from `lowest_home` to `highest_home`.
    SimilarAmounts {
        window_from: Day,
        window_to: Day,
        direction: Direction,
        count: u32,
        total_home: f64,
        lowest_home: f64,
        highest_home: f64,
        min_count: u32,
        max_spread: f64,
        min_total_home: f64,
    },
    /// `count` payments over the window in exact multiples of `unit`.
    RoundAmounts {
        window_from: Day,
        window_to: Day,
        count: u32,
        min_count: u32,
        unit: f64,
    },
    /// The day's foreign-currency volume against the daily average of the days before it.
    ForeignActivity {
        window_from: Day,
        window_to: Day,
        foreign_home: f64,
        /// The currencies in it, each once, by code.
        currencies: Vec<Currency>,
        previous_average_home: f64,
        min_multiple: f64,
        min_foreign_home: f64,
    },
}

/// Numbers the server computes from released transactions (DECISIONS.md: the browser only
/// displays). Transactions internal to a client count in neither direction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Facts {
    /// Days 1 to the current day, with their weekday.
    pub days: Vec<DayInfo>,
    /// Per client, one entry per day from 1 to the current day, zero on quiet days.
    pub daily: Vec<ClientDaily>,
    /// The first day each counterparty appeared for each client.
    pub first_seen: Vec<FirstSeen>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DayInfo {
    pub day: Day,
    pub weekday: Weekday,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ClientDaily {
    pub client: ClientId,
    pub days: Vec<DailyTotals>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DailyTotals {
    pub day: Day,
    pub money_in_home: f64,
    pub money_out_home: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FirstSeen {
    pub client: ClientId,
    pub counterparty: AccountId,
    pub day: Day,
}

// ── Debrief ─────────────────────────────────────────────────────────────────────────────────

/// The end-of-game debrief (PRD §3.6), its deterministic part. Only served once the game has
/// ended. The tailored feedback's state joins it with the LLM feedback (DECISIONS.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DebriefView {
    pub game_id: GameId,
    pub outcome: Outcome,
    pub last_day: Day,
    pub verdict: Verdict,
    pub launderer: ClientId,
    /// Who it was, in words.
    pub reveal: String,
    pub cash_out: CashOut,
    pub typology: Typology,
    pub typology_text: String,
    /// The launderer's transactions, days 1 to *k*: either side in one of its accounts.
    pub launderer_transactions: Vec<TxnView>,
    /// The external accounts in `launderer_transactions`, in order of first appearance.
    pub counterparties: Vec<CounterpartyView>,
    pub laundering_txns: Vec<TxnId>,
    pub flow: FlowGraph,
    pub trail: Trail,
    /// The innocent clients, in the scenario's order.
    pub others: Vec<OtherClient>,
    /// The game's bracket: when, and on which attempt, the launderer was caught.
    pub bracket: BracketRow,
    /// Every bracket the scenario has, highest first: the rubric that set `bracket`.
    pub brackets: Vec<BracketRow>,
    /// The most points one client can earn, the same for each: 2N (PRD §3.6). It says how many days
    /// the case has, so only the debrief shows it.
    pub client_max_points: f64,
    /// The reasons' grading, and the score once every credit is in.
    pub grading: Grading,
    /// What to remember, after guided practice. Empty for a ranked case.
    pub takeaways: Vec<Takeaway>,
    /// How long until the app asks for the debrief again; `null` once the score is in.
    pub check_again_ms: Option<u32>,
}

/// The grading of the reasons (DESIGN.md §6.7), run when the debrief is opened: one Jev request
/// per graded decision. The score is stored once every credit is in, and never changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
#[ts(export)]
pub enum Grading {
    /// Nothing for Jev to grade (no graded decision, or guided practice, whose reasons it graded
    /// before the case shipped), so the score was written at once.
    NotNeeded { score: Score },
    /// The credits aren't all in yet.
    Pending,
    /// Every credit is in.
    Ready { score: Score },
    /// The last round failed. The server runs another in its own time.
    Failed,
}

impl Grading {
    /// How long the app waits before asking for the score again: about as long as a round takes,
    /// or, after a failure, about as long as the server waits to run another. `None` once the
    /// score is in, since it never changes.
    pub fn check_again_ms(&self) -> Option<u32> {
        match self {
            Grading::NotNeeded { .. } | Grading::Ready { .. } => None,
            Grading::Pending => Some(1_000),
            Grading::Failed => Some(30_000),
        }
    }
}

/// The launderer's days, with the player's own moves on them, in words (PRD §3.9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Trail {
    /// The days up to the player's last move on the launderer, then those after it.
    pub sections: Vec<TrailSection>,
    /// What the money was for.
    pub ending: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrailSection {
    pub heading: Option<String>,
    pub days: Vec<TrailDay>,
}

/// One day of the trail, in the order it's read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrailDay {
    pub day: Day,
    /// The alerts that opened on the launderer that day, each in a few words.
    pub new_alerts: Vec<String>,
    /// What the launderer did.
    pub text: String,
    /// Only on the first day with enough evidence to report.
    pub report_here: Option<ReportHere>,
    /// What the player did about the launderer; `None` once they no longer could.
    pub you: Option<PlayerMove>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportHere {
    pub line: String,
    /// The reason a strong report would give.
    pub strong_reason: String,
}

/// What the player did about a client, with the reason they gave if it needed one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlayerMove {
    pub line: String,
    pub reason: Option<String>,
}

/// An innocent client in the debrief: what the player did, then what a right reason says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OtherClient {
    pub client: ClientId,
    pub name: String,
    pub you: PlayerMove,
    pub right_reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CashOut {
    pub day: Day,
    pub minute: Minute,
    pub txn: TxnId,
}

/// The money flow of the laundering pattern, including hops at other banks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FlowGraph {
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FlowNode {
    pub account: AccountId,
    pub label: String,
    pub role: FlowRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FlowRole {
    /// The launderer's own account.
    Launderer,
    /// A counterparty the bank could see.
    Counterparty,
    /// An account only in hops at other banks.
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FlowEdge {
    pub from: AccountId,
    pub to: AccountId,
    pub day: Day,
    pub minute: Minute,
    pub amount_home: f64,
    /// Whether the bank could see this hop during play.
    pub visible: bool,
}

/// The tailored LLM feedback's state (DESIGN.md §6.7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
#[ts(export)]
pub enum Feedback {
    /// No SAR had a reason, so there's no call.
    NotNeeded,
    Pending,
    Ready {
        sars: Vec<SarFeedback>,
        overall: String,
    },
    Failed {
        retries_left: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SarFeedback {
    pub sar_index: u8,
    pub reasoning: Reasoning,
    pub feedback: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Reasoning {
    Sound,
    PartlySound,
    Unsound,
}

// ── Score ───────────────────────────────────────────────────────────────────────────────────

/// A score band (PRD §3.6), set by when, and on which attempt, the launderer was caught.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum Bracket {
    /// The SAR that caught the launderer was the player's `attempt`-th, filed at the end of `day`.
    Caught { attempt: u8, day: Day },
    /// Closed the launderer, out of SARs, the money's gone, or gave up.
    NotCaught,
}

/// A bracket and the points it spans: `floor` to `floor` + 99.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BracketRow {
    pub bracket: Bracket,
    pub floor: u32,
}

/// The points within the bracket (PRD §3.6): each client's, and the total.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Score {
    /// N: the number of days the player could decide on. Also an innocent client's half points.
    pub decision_days: u8,
    /// Every client, in the scenario's order.
    pub clients: Vec<ClientPoints>,
    pub earned: f64,
    /// What deciding every client rightly on the opening day, with sure reasons, earns.
    pub max: f64,
    /// The bracket's floor + ⌊99 × earned ÷ max⌋.
    pub total: u32,
}

/// One client's points and the rule that set them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ClientPoints {
    pub client: ClientId,
    #[serde(flatten)]
    pub rule: PointsRule,
    pub points: f64,
}

/// Which of PRD §3.6's rules scored a client. `days_left` is r = D − d + 1, and `credit` is the
/// reason's credit p, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "rule", rename_all = "snake_case")]
#[ts(export)]
pub enum PointsRule {
    /// An innocent client closed: N + r × (1 + p) ÷ 2.
    ClosedInnocent {
        day: Day,
        days_left: u8,
        credit: f64,
    },
    /// An innocent client still open at the end: N, half points.
    OpenInnocent,
    /// A SAR on an innocent client: 0.
    SarOnInnocent { day: Day },
    /// The SAR that caught the launderer: 2N × p, as much as any client, whatever the day. When
    /// the catch came is the bracket's.
    Caught { day: Day, credit: f64 },
    /// The launderer closed: 0.
    ClosedLaunderer { day: Day },
    /// The launderer never decided on: 0.
    LaundererOpen,
}
