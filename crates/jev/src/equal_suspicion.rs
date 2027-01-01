//! The equal-suspicion check (PRD §6): does the authored content give the launderer away?
//!
//! One Jev `choice` over the clients, in the game's order, fed only authored content: the
//! briefing, the client names, the KYC cards and each client's counterparty names and payment
//! references, each listed once. The cards' expected daily amounts are authored, so they're
//! sent, without the currency. No other amounts, and no currencies, days, countries or
//! alerts: those come from the data, where days 1–2 may legitimately carry signal. The check
//! fails at a confidence of 0.25 or more, or when the launderer is one of the top two clients and
//! they hold 0.6 or more together (DECISIONS.md, "Senior analyst game (design)").

use std::collections::{BTreeMap, BTreeSet};

use scenario::{AccountId, ClientKind, Holder, PaymentFormat, Scenario};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Client, Error, Options, Question, Request, confidence, sha256_json};

/// The question's name in the request and the answer.
pub const QUESTION: &str = "launderer";

/// A confidence at or above this fails the check: with five clients, a top share of 0.4.
pub const THRESHOLD: f64 = 0.25;

/// The two highest probabilities together at or above this fail the check when one is the
/// launderer's, even when neither stands out alone (an even split over five gives them 0.4).
pub const TOP_TWO_LIMIT: f64 = 0.6;

/// What Jev reads.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct State {
    pub briefing: String,
    pub clients: Vec<ClientState>,
}

/// One client: its name, its KYC card, and who it deals with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClientState {
    pub id: String,
    pub name: String,
    pub kind: ClientKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub description: String,
    /// The card's expected daily amounts, in the case's home currency, which isn't sent.
    pub expected_daily_in: f64,
    pub expected_daily_out: f64,
    pub expected_formats: Vec<PaymentFormat>,
    pub expected_counterparties: String,
    pub source_of_funds: String,
    /// Every name on the other side of its transactions, once each, in alphabetical order.
    pub counterparty_names: Vec<String>,
    /// Every payment reference on its transactions, once each, in alphabetical order.
    pub payment_references: Vec<String>,
}

/// The request the check sends for a scenario.
pub fn request(scenario: &Scenario, model: &str) -> Request<State> {
    let clients = scenario
        .clients
        .iter()
        .map(|c| client_state(scenario, c))
        .collect();
    let options = Options(
        scenario
            .clients
            .iter()
            .map(|c| (c.id.to_string(), c.name.clone()))
            .collect(),
    );
    let question = Question::Choice {
        instructions: INSTRUCTIONS.to_owned(),
        criteria: options,
    };
    Request {
        model: model.to_owned(),
        state: State {
            briefing: scenario.case.briefing.clone(),
            clients,
        },
        questions: BTreeMap::from([(QUESTION.to_owned(), question)]),
    }
}

const INSTRUCTIONS: &str = "One of these clients is laundering money. Which one?";

fn client_state(scenario: &Scenario, client: &scenario::Client) -> ClientState {
    let owns = |id: &AccountId| matches!(scenario.account(id).map(|a| &a.holder), Some(Holder::Client { client: c }) if *c == client.id);
    let (mut names, mut references) = (BTreeSet::new(), BTreeSet::new());
    for t in &scenario.transactions {
        let other = match (owns(&t.from), owns(&t.to)) {
            (true, true) => None,
            (true, false) => Some(&t.to),
            (false, true) => Some(&t.from),
            (false, false) => continue,
        };
        references.insert(t.reference.clone());
        names.extend(other.and_then(|id| holder_name(scenario, id)));
    }
    ClientState {
        id: client.id.to_string(),
        name: client.name.clone(),
        kind: client.kind,
        category: client.category.clone(),
        description: client.description.clone(),
        expected_daily_in: client.expected.daily_in,
        expected_daily_out: client.expected.daily_out,
        expected_formats: client.expected.formats.clone(),
        expected_counterparties: client.expected.counterparties.clone(),
        source_of_funds: client.expected.source_of_funds.clone(),
        counterparty_names: names.into_iter().collect(),
        payment_references: references.into_iter().collect(),
    }
}

/// The name a bank shows for an account's holder.
fn holder_name(scenario: &Scenario, id: &AccountId) -> Option<String> {
    match &scenario.account(id)?.holder {
        Holder::External { name } => Some(name.clone()),
        Holder::Client { client } => scenario.client(client).map(|c| c.name.clone()),
    }
}

/// SHA-256 of the request's JSON as sent, in hex.
pub fn request_hash(request: &Request<State>) -> String {
    sha256_json(request)
}

/// One run of the equal-suspicion check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckResult {
    /// The dated snapshot that answered.
    pub snapshot: String,
    /// [`request_hash`] of what was sent.
    pub request_sha256: String,
    /// Each client's probability of being the launderer.
    pub probabilities: BTreeMap<String, f64>,
    pub confidence: f64,
    pub passed: bool,
}

/// Run the check: one call to Jev.
pub async fn run(client: &Client, scenario: &Scenario, model: &str) -> Result<CheckResult, Error> {
    let request = request(scenario, model);
    let response = client.decide(&request).await?;
    let Question::Choice { criteria, .. } = &request.questions[QUESTION];
    let probabilities = response.choice(QUESTION, criteria)?;
    let confidence = confidence(&probabilities, criteria.0.len());
    let passed = judge(scenario, &probabilities).is_ok();
    Ok(CheckResult {
        snapshot: response.model,
        request_sha256: request_hash(&request),
        probabilities,
        confidence,
        passed,
    })
}

#[derive(Debug, Error, PartialEq)]
pub enum VerifyError {
    #[error("the stored result was for a different request: run the equal-suspicion check again")]
    Stale,
    #[error("the equal-suspicion check failed: confidence {0:.2} is at least {THRESHOLD}")]
    Failed(f64),
    #[error(
        "the equal-suspicion check failed: the launderer is one of the two most suspected clients, who hold {0:.2} together, at least {TOP_TWO_LIMIT}"
    )]
    TwoStandOut(f64),
}

/// Check a stored result without calling a model: it must be for exactly the request the check
/// would send now, and have passed.
pub fn verify(scenario: &Scenario, model: &str, result: &CheckResult) -> Result<(), VerifyError> {
    if request_hash(&request(scenario, model)) != result.request_sha256 {
        return Err(VerifyError::Stale);
    }
    judge(scenario, &result.probabilities)
}

/// Whether the probabilities pass: the top client not too far above an even split, and the top two
/// not too much together if the launderer is one of them. Two innocent front-runners give nothing
/// away.
fn judge(scenario: &Scenario, probabilities: &BTreeMap<String, f64>) -> Result<(), VerifyError> {
    let confidence = confidence(probabilities, scenario.clients.len());
    if confidence >= THRESHOLD {
        return Err(VerifyError::Failed(confidence));
    }
    let mut shares: Vec<f64> = probabilities.values().copied().collect();
    shares.sort_by(|a, b| b.total_cmp(a));
    let top_two = &shares[..shares.len().min(2)];
    let together: f64 = top_two.iter().sum();
    // By share, so a launderer tied for second counts as one of the two.
    let launderer = probabilities.get(scenario.answer.launderer.as_str());
    let in_front = launderer.is_some_and(|share| top_two.contains(share));
    if in_front && together >= TOP_TWO_LIMIT {
        return Err(VerifyError::TwoStandOut(together));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use sha2::{Digest, Sha256};

    const FIXTURE: &str = include_str!("../../../fixtures/scenarios/fixture/v1.json");
    const MODEL: &str = "typesafe/jev-test";

    fn fixture() -> Scenario {
        scenario::from_json(FIXTURE).unwrap()
    }

    fn fixture_request() -> Value {
        serde_json::to_value(request(&fixture(), MODEL)).unwrap()
    }

    // `tests/fixture-request.json` is written by hand from fixtures/scenarios/fixture/v1.json:
    // each client's KYC card without its currency, and the other side's name and the reference
    // of every one of its transactions, each once, sorted. Own-account transfers (t21, t26) add
    // a reference but no name. The model is this test's `MODEL`.
    #[test]
    fn the_fixtures_request_holds_its_authored_content_once_each() {
        let expected: Value =
            serde_json::from_str(include_str!("../tests/fixture-request.json")).unwrap();
        assert_eq!(fixture_request(), expected);
    }

    // The options go in the game's client order, which is the scenario file's.
    #[test]
    fn the_options_follow_the_clients_order_in_the_file() {
        let mut s = fixture();
        s.clients.reverse();
        let sent = serde_json::to_string(&request(&s, MODEL).questions[QUESTION]).unwrap();
        assert!(
            sent.contains(r#""criteria":{"E":"Fixture School of Motoring","D":"Test Travel","C""#)
        );
    }

    /// Every key in `v`, and the keys whose values are numbers.
    fn keys(v: &Value, all: &mut BTreeSet<String>, numeric: &mut BTreeSet<String>) {
        match v {
            Value::Array(items) => items.iter().for_each(|i| keys(i, all, numeric)),
            Value::Object(map) => {
                for (k, v) in map {
                    all.insert(k.clone());
                    if v.is_number() {
                        numeric.insert(k.clone());
                    }
                    keys(v, all, numeric);
                }
            }
            _ => {}
        }
    }

    // The KYC cards' expected daily amounts are authored, so they're sent (as numbers, without
    // the currency). Every other amount, and days, minutes and rates, come from the data: none
    // reaches the request. Nor do currencies, countries, account numbers, banks or anything from
    // the answer key.
    #[test]
    fn the_only_numbers_sent_are_the_cards_expected_daily_amounts() {
        let sent = fixture_request();
        let (mut all, mut numeric) = (BTreeSet::new(), BTreeSet::new());
        keys(&sent, &mut all, &mut numeric);
        let cards: BTreeSet<String> = ["expected_daily_in", "expected_daily_out"]
            .map(String::from)
            .into();
        assert_eq!(numeric, cards);
        for key in [
            "amount_paid",
            "amount_received",
            "day",
            "minute",
            "currency_paid",
            "home_currency",
            "country",
            "bank",
            "number",
            "alerts",
        ] {
            assert!(!all.contains(key), "{key} was sent");
        }
        let text = sent.to_string();
        for absent in [
            "GBP",
            "EUR",
            "USD",
            "United Kingdom",
            "10-00-01",
            "leak:hidden-account",
            "Upstream Holder",
            "launderer_text",
        ] {
            assert!(!text.contains(absent), "{absent} was sent");
        }
    }

    #[test]
    fn the_hash_is_sha256_of_the_request_as_sent() {
        let r = request(&fixture(), MODEL);
        let bytes = serde_json::to_vec(&r).unwrap();
        let by_hand: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(request_hash(&r), by_hand);
        assert_eq!(request_hash(&r).len(), 64);
    }

    fn stored(probabilities: &[(&str, f64)]) -> CheckResult {
        let probabilities: BTreeMap<String, f64> = probabilities
            .iter()
            .map(|(k, p)| ((*k).to_owned(), *p))
            .collect();
        CheckResult {
            snapshot: format!("{MODEL}-20261001"),
            request_sha256: request_hash(&request(&fixture(), MODEL)),
            probabilities,
            confidence: 0.0,
            passed: true,
        }
    }

    const EVEN: [(&str, f64); 5] = [("A", 0.2), ("B", 0.2), ("C", 0.2), ("D", 0.2), ("E", 0.2)];

    #[test]
    fn a_stored_pass_for_the_same_request_verifies() {
        assert_eq!(verify(&fixture(), MODEL, &stored(&EVEN)), Ok(()));
    }

    #[test]
    fn a_stored_result_is_stale_once_any_sent_content_or_the_model_changes() {
        let mut edited = fixture();
        edited.transactions[0].reference = "BREAD ORDERS".into();
        assert_eq!(
            verify(&edited, MODEL, &stored(&EVEN)),
            Err(VerifyError::Stale)
        );
        assert_eq!(
            verify(&fixture(), "typesafe/jev-other", &stored(&EVEN)),
            Err(VerifyError::Stale)
        );
    }

    // Content that isn't sent (here an amount) doesn't make a result stale.
    #[test]
    fn a_stored_result_survives_a_change_the_request_doesnt_carry() {
        let mut edited = fixture();
        edited.transactions[0].amount_paid += 1.0;
        assert_eq!(verify(&edited, MODEL, &stored(&EVEN)), Ok(()));
    }

    // Verify recomputes the confidence from the stored probabilities, whatever `passed` says.
    // A top share of 0.4 over five is a confidence of (5 × 0.4 − 1) ÷ 4 = 0.25.
    #[test]
    fn a_stored_result_at_confidence_one_quarter_or_more_fails() {
        let at = [
            ("A", 0.15),
            ("B", 0.15),
            ("C", 0.15),
            ("D", 0.15),
            ("E", 0.4),
        ];
        assert_eq!(
            verify(&fixture(), MODEL, &stored(&at)),
            Err(VerifyError::Failed(0.25))
        );
        let below = [
            ("A", 0.16),
            ("B", 0.16),
            ("C", 0.16),
            ("D", 0.16),
            ("E", 0.36),
        ];
        assert_eq!(verify(&fixture(), MODEL, &stored(&below)), Ok(()));
    }

    // Two front-runners: neither stands far enough above an even split to fail on its own
    // (top 0.3, confidence 0.125), but together they hold 0.6, so one of them is the answer.
    #[test]
    fn a_stored_result_whose_top_two_hold_six_tenths_or_more_fails() {
        let at = [("A", 0.1), ("B", 0.1), ("C", 0.2), ("D", 0.3), ("E", 0.3)];
        assert_eq!(
            verify(&fixture(), MODEL, &stored(&at)),
            Err(VerifyError::TwoStandOut(0.6))
        );
        let below = [
            ("A", 0.12),
            ("B", 0.13),
            ("C", 0.2),
            ("D", 0.27),
            ("E", 0.28),
        ];
        assert_eq!(verify(&fixture(), MODEL, &stored(&below)), Ok(()));
    }

    // E launders in the fixture. Two others in front point away from it: C and D hold 0.65.
    #[test]
    fn two_innocent_front_runners_pass() {
        let innocent = [("A", 0.05), ("B", 0.1), ("C", 0.3), ("D", 0.35), ("E", 0.2)];
        assert_eq!(verify(&fixture(), MODEL, &stored(&innocent)), Ok(()));
    }

    // D leads and C ties with E for second, so E is still one of the two most suspected.
    #[test]
    fn a_launderer_tied_for_second_is_a_front_runner() {
        let tied = [
            ("A", 0.05),
            ("B", 0.05),
            ("C", 0.275),
            ("D", 0.35),
            ("E", 0.275),
        ];
        assert_eq!(
            verify(&fixture(), MODEL, &stored(&tied)),
            Err(VerifyError::TwoStandOut(0.625))
        );
    }
}
