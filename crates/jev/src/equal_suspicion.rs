//! The equal-suspicion check (PRD §6): does the authored content give the launderer away?
//!
//! One Jev `choice` over the clients, in the game's order, fed only authored content: the
//! briefing, the client names, the KYC cards and each client's counterparty names and payment
//! references, each listed once. No amounts, currencies, days, countries or alerts: those come
//! from the data, where days 1–2 may legitimately carry signal. The check fails at a confidence
//! of 0.5 or more (DECISIONS.md, "Senior analyst game (design)").

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use scenario::{AccountId, ClientKind, Holder, PaymentFormat, Scenario};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{Client, Error, Options, Question, Request, confidence};

/// The question's name in the request and the answer.
pub const QUESTION: &str = "launderer";

/// A confidence at or above this fails the check.
pub const THRESHOLD: f64 = 0.5;

/// What Jev reads.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct State {
    pub briefing: String,
    pub clients: Vec<ClientState>,
}

/// One client: its name, its KYC card without the amounts, and who it deals with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClientState {
    pub id: String,
    pub name: String,
    pub kind: ClientKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub description: String,
    pub word_on_street: String,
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

const INSTRUCTIONS: &str = "One of these five clients is laundering money. Which one?";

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
        word_on_street: client.word_on_street.clone(),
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
    let bytes = serde_json::to_vec(request).expect("the request serializes");
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A scenario version's stored Jev check results, next to its file (`v<n>.jev.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Results {
    pub equal_suspicion: CheckResult,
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
    Ok(CheckResult {
        snapshot: response.model,
        request_sha256: request_hash(&request),
        probabilities,
        confidence,
        passed: confidence < THRESHOLD,
    })
}

#[derive(Debug, Error, PartialEq)]
pub enum VerifyError {
    #[error("the stored result was for a different request: run the equal-suspicion check again")]
    Stale,
    #[error("the equal-suspicion check failed: confidence {0:.2} is at least {THRESHOLD}")]
    Failed(f64),
}

/// Check a stored result without calling a model: it must be for exactly the request the check
/// would send now, and have passed.
pub fn verify(scenario: &Scenario, model: &str, result: &CheckResult) -> Result<(), VerifyError> {
    if request_hash(&request(scenario, model)) != result.request_sha256 {
        return Err(VerifyError::Stale);
    }
    let confidence = confidence(&result.probabilities, scenario.clients.len());
    if confidence >= THRESHOLD {
        return Err(VerifyError::Failed(confidence));
    }
    Ok(())
}

/// Where a scenario file's results are stored: `v<n>.json` → `v<n>.jev.json`.
pub fn results_path(scenario_file: &Path) -> PathBuf {
    scenario_file.with_extension("jev.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const FIXTURE: &str = include_str!("../../../fixtures/scenarios/fixture/v1.json");
    const MODEL: &str = "typesafe/jev-test";

    fn fixture() -> Scenario {
        scenario::from_json(FIXTURE).unwrap()
    }

    fn fixture_request() -> Value {
        serde_json::to_value(request(&fixture(), MODEL)).unwrap()
    }

    // Written by hand from fixtures/scenarios/fixture/v1.json: each client's KYC card without
    // its amounts, and the other side's name and the reference of every one of its transactions,
    // each once, sorted. Own-account transfers (t21, t26) add a reference but no name.
    #[test]
    fn the_fixtures_request_holds_its_authored_content_once_each() {
        let expected = json!({
            "model": MODEL,
            "state": {
                "briefing": "Word is that one of your five clients is moving money for a syndicate. Find them before the money's gone.",
                "clients": [
                    {
                        "id": "A", "name": "Test Street Bakery", "kind": "business", "category": "bakery",
                        "description": "A bakery and café on Fixture Street.",
                        "word_on_street": "Regulars swear the owner pays the Saturday staff cash in hand.",
                        "expected_formats": ["cash", "credit_card"],
                        "expected_counterparties": "A flour mill, and card takings from the till.",
                        "source_of_funds": "Sales of bread and cakes.",
                        "counterparty_names": ["Card Takings Ltd", "Morning Flour Co", "Robin Testwell"],
                        "payment_references": ["BREAD ORDER", "CARD SETTLEMENT", "TEST STREET BAKERY"]
                    },
                    {
                        "id": "B", "name": "Robin Testwell", "kind": "individual",
                        "description": "A personal current account.",
                        "word_on_street": "Neighbours say Robin was seen leaving a card game with a thick envelope.",
                        "expected_formats": ["ach", "credit_card"],
                        "expected_counterparties": "An employer, a landlord and local shops.",
                        "source_of_funds": "A monthly salary.",
                        "counterparty_names": ["Lettings Test Ltd", "Test Street Bakery", "Testco Payroll"],
                        "payment_references": ["RENT", "SALARY", "TEST STREET BAKERY"]
                    },
                    {
                        "id": "C", "name": "Testmoor Athletic FC", "kind": "business", "category": "football club",
                        "description": "A lower-league football club, with a ground development fund.",
                        "word_on_street": "Fans whisper that the chairman's loans to the club never get paid back.",
                        "expected_formats": ["ach"],
                        "expected_counterparties": "Local businesses that sponsor the club or rent its boxes.",
                        "source_of_funds": "Sponsorship, box renewals and gate money.",
                        "counterparty_names": ["Brook Test Garage", "Hollow Test Joinery", "Pike Test Printers", "Quill Test Opticians"],
                        "payment_references": ["BOX RENEWAL", "GROUND FUND", "SPONSORSHIP"]
                    },
                    {
                        "id": "D", "name": "Test Travel", "kind": "business", "category": "travel agent",
                        "description": "A travel agent specialising in Australia.",
                        "word_on_street": "Word is the owner spends more time in Australia than in the shop.",
                        "expected_formats": ["wire", "credit_card"],
                        "expected_counterparties": "Tour operators in Australia, and a card settlement company.",
                        "source_of_funds": "Holiday bookings paid by card.",
                        "counterparty_names": ["Holiday Card Settlements Test", "Outback Tours Test Pty"],
                        "payment_references": ["CARD SETTLEMENT", "TOUR DEPOSITS"]
                    },
                    {
                        "id": "E", "name": "Fixture School of Motoring", "kind": "business", "category": "driving instructor",
                        "description": "A self-employed driving instructor.",
                        "word_on_street": "Pupils say the instructor will knock a bit off for cash.",
                        "expected_formats": ["credit_card", "ach"],
                        "expected_counterparties": "A lesson booking platform, and pupils paying for lessons.",
                        "source_of_funds": "Lesson fees.",
                        "counterparty_names": [
                            "A. Pennyworth", "B. Okonkwo-Hale", "C. Marchetti", "LessonBook Test Ltd",
                            "Liberty Instructor Academy Test", "Northern Car Exports Test", "Rhein Fahrzeuge Test GmbH"
                        ],
                        "payment_references": [
                            "BLOCK BOOKING", "CAR EXPORT [leak:day5-reference]", "FX CONVERSION", "INSTRUCTOR TRAINING",
                            "INTENSIVE COURSE", "LESSONBOOK", "LESSONS X10", "VEHICLE PURCHASE"
                        ]
                    }
                ]
            },
            "questions": {
                "launderer": {
                    "type": "choice",
                    "instructions": "One of these five clients is laundering money. Which one?",
                    "criteria": {
                        "A": "Test Street Bakery",
                        "B": "Robin Testwell",
                        "C": "Testmoor Athletic FC",
                        "D": "Test Travel",
                        "E": "Fixture School of Motoring"
                    }
                }
            }
        });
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

    fn numbers_and_keys(v: &Value, numbers: &mut usize, keys: &mut BTreeSet<String>) {
        match v {
            Value::Number(_) => *numbers += 1,
            Value::Array(items) => items
                .iter()
                .for_each(|i| numbers_and_keys(i, numbers, keys)),
            Value::Object(map) => {
                for (k, v) in map {
                    keys.insert(k.clone());
                    numbers_and_keys(v, numbers, keys);
                }
            }
            _ => {}
        }
    }

    // Amounts, days, minutes and rates are numbers in the file: none reaches the request. Nor do
    // currencies, countries, account numbers, banks or anything from the answer key.
    #[test]
    fn the_request_holds_no_amounts_days_currencies_countries_or_answers() {
        let sent = fixture_request();
        let (mut numbers, mut keys) = (0, BTreeSet::new());
        numbers_and_keys(&sent, &mut numbers, &mut keys);
        assert_eq!(numbers, 0);
        for key in [
            "daily_in",
            "daily_out",
            "amount_paid",
            "day",
            "minute",
            "currency_paid",
            "country",
            "bank",
            "number",
            "alerts",
        ] {
            assert!(!keys.contains(key), "{key} was sent");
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
    #[test]
    fn a_stored_result_at_confidence_one_half_or_more_fails() {
        let at = [("A", 0.1), ("B", 0.1), ("C", 0.1), ("D", 0.1), ("E", 0.6)];
        assert_eq!(
            verify(&fixture(), MODEL, &stored(&at)),
            Err(VerifyError::Failed(0.5))
        );
        let below = [("A", 0.1), ("B", 0.1), ("C", 0.1), ("D", 0.15), ("E", 0.55)];
        assert_eq!(verify(&fixture(), MODEL, &stored(&below)), Ok(()));
    }

    #[test]
    fn results_sit_next_to_the_scenario_file() {
        assert_eq!(
            results_path(Path::new("scenarios/28/v3.json")),
            PathBuf::from("scenarios/28/v3.jev.json")
        );
    }
}
