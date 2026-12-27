//! Loading scenario files: format version and parsing, against the hand-written fixture.
//! Expected values are read off `fixtures/scenarios/fixture/v1.json` by hand.

mod common;

use std::path::Path;

use common::{fixture_path, fixture_value};
use scenario::{
    ClientId, Currency, ExpectedActivity, LoadError, PaymentFormat, ReasonCriteria, SampleReasons,
    Scenario, TxnId, Typology, from_json, load_file,
};
use serde_json::{Value, json};

/// Load the fixture after `edit` has changed its JSON.
fn load_edited(edit: impl FnOnce(&mut Value)) -> Result<Scenario, LoadError> {
    let mut v = fixture_value();
    edit(&mut v);
    from_json(&v.to_string())
}

fn txn<'a>(v: &'a mut Value, id: &str) -> &'a mut Value {
    let i = v["transactions"]
        .as_array()
        .unwrap()
        .iter()
        .position(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no transaction {id}"));
    &mut v["transactions"][i]
}

// ── The fixture itself ──────────────────────────────────────────────────────────────────────

#[test]
fn fixture_loads_with_its_hand_checked_contents() {
    let s = load_file(&fixture_path()).expect("the fixture is valid");

    assert_eq!(s.id.as_str(), "fixture");
    assert_eq!(s.version, 1);
    assert_eq!(s.format_version, 7);
    assert_eq!(s.clients.len(), 5);
    assert_eq!(s.accounts.len(), 24);
    assert_eq!(s.transactions.len(), 41);
    assert_eq!(s.rulebook_version, 2);
    assert_eq!(s.alerts.len(), 10);
    assert_eq!(s.alerts[0].updates.len(), 5);
    assert_eq!(s.rules.max_sars, 2);
    assert_eq!(s.answer.launderer, ClientId::new("E"));
    assert_eq!(s.answer.cash_out_day, 5);
    assert_eq!(s.answer.cash_out_txn, TxnId::new("t36"));
    assert_eq!(s.answer.laundering_txns.len(), 8);
    assert_eq!(s.answer.typology, Typology::GatherScatter);
    assert_eq!(s.answer.decoys.len(), 3);
    assert_eq!(s.answer.report_from_day, Some(3));
    assert_eq!(s.answer.reasons.len(), 5);
    assert_eq!(s.usd_rates[&Currency::GBP], 1.25);
    assert_eq!(
        s.client(&ClientId::new("C")).unwrap().name,
        "Testmoor Athletic FC"
    );
}

#[test]
fn each_client_carries_its_kyc_cards_expected_activity() {
    let s = load_file(&fixture_path()).unwrap();
    assert_eq!(
        s.client(&ClientId::new("D")).unwrap().expected,
        ExpectedActivity {
            daily_in: 500.0,
            daily_out: 350.0,
            formats: vec![PaymentFormat::Wire, PaymentFormat::CreditCard],
            counterparties:
                "Tour operators in Australia, a card settlement company, and schools booking group trips."
                    .into(),
            source_of_funds: "Holiday bookings paid by card, and school trips paid by bank transfer.".into(),
        }
    );
}

// What a right reason for E, the launderer, meets, and the samples the grading check sends.
#[test]
fn each_client_carries_its_reason_criteria_model_answer_and_samples() {
    let s = load_file(&fixture_path()).unwrap();
    let e = s.reasons(&ClientId::new("E")).unwrap();
    assert_eq!(
        *e,
        ReasonCriteria {
            client: ClientId::new("E"),
            criteria: vec![
                "Points to one-off senders: people who paid in once and never again, far beyond its usual lesson-booking income. [leak:criteria-E]".into(),
                "Points to the money moving on: converted to other currencies and paid to new recipients abroad.".into(),
            ],
            misconceptions: vec![
                "Foreign currency alone means suspicious. [leak:misconceptions-E]".into(),
                "Gossip about cash discounts is evidence of laundering.".into(),
            ],
            model_answer: "Strangers who never paid before or again sent sums far above its usual £50 a day of lesson fees, and it converted the money and paid new recipients abroad: gathered, then scattered. [leak:model-answer-E]".into(),
            samples: SampleReasons {
                right: vec!["Three strangers each paid in once, far more than its usual £50 a day of lesson fees, and then it converted the money and paid it to new recipients abroad. [leak:samples-E]".into()],
                short_right: vec!["one-off senders, then the money sent abroad".into()],
                misconception: vec!["It used euros and dollars, and foreign currency is a red flag.".into()],
                vague: vec!["something's off here".into()],
                wrong: vec!["It pays the same supplier in cash every single day.".into()],
            },
        }
    );
    assert!(s.reasons(&ClientId::new("Z")).is_none());
}

#[test]
fn a_saved_scenario_loads_back_unchanged() {
    let s = load_file(&fixture_path()).unwrap();
    let again = from_json(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(again, s);
}

#[test]
fn a_missing_file_is_an_io_error() {
    let err = load_file(Path::new("/no/such/scenario.json")).unwrap_err();
    assert!(matches!(err, LoadError::Io { .. }), "{err:?}");
}

#[test]
fn loading_parses_but_leaves_structural_checks_to_lint() {
    // A dangling cash-out reference is a lint problem (checked in the admin repository's CI),
    // not a load error: the server only parses what CI has already passed.
    let s = load_edited(|v| v["answer"]["cash_out_txn"] = json!("t99")).expect("it parses");
    assert_eq!(s.answer.cash_out_txn, TxnId::new("t99"));
}

#[test]
fn transactions_are_in_day_minute_id_order_whatever_the_file_order() {
    // Reversed, the file has t37 first and t26 before t25 (both 12:00 on day 3). t38 to t41,
    // D's school trip, fall between the others by time; t38 and t23 are both 10:00 on day 3.
    let s = load_edited(|v| v["transactions"].as_array_mut().unwrap().reverse()).unwrap();
    let ids: Vec<&str> = s.transactions.iter().map(|t| t.id.as_str()).collect();
    let mut expected: Vec<String> = (1..=23).map(|n| format!("t{n:02}")).collect();
    expected.extend(
        [
            "t38", "t24", "t25", "t26", "t39", "t27", "t28", "t29", "t30", "t31", "t32", "t40",
            "t33", "t41", "t34", "t35", "t36", "t37",
        ]
        .map(String::from),
    );
    assert_eq!(ids, expected);
}

// ── Format version ──────────────────────────────────────────────────────────────────────────

#[test]
fn an_unknown_format_version_is_refused_before_parsing_the_rest() {
    // A future format may have different fields, so the version is checked first.
    let err = load_edited(|v| {
        v["format_version"] = json!(8);
        v["a_field_from_format_8"] = json!(true);
    })
    .unwrap_err();
    assert_eq!(err, LoadError::UnsupportedFormat(8));
}

#[test]
fn format_5_with_rulebook_1_is_refused() {
    // Format 6 adds rulebook 2's rules; games on format 5 are wiped, not upgraded
    // (DECISIONS.md, "Contract (M0)").
    let err = load_edited(|v| {
        v["format_version"] = json!(5);
        v["rulebook_version"] = json!(1);
        let rapid = v["alerts"][8].clone();
        v["alerts"] = json!([rapid]);
    })
    .unwrap_err();
    assert_eq!(err, LoadError::UnsupportedFormat(5));
}

#[test]
fn the_formats_before_the_decision_batch_are_refused() {
    // Until the senior analyst game ships, a format change drops the formats before it
    // (DECISIONS.md, "Contract (M0)"): format 1 (six clients), format 2 (no closed-launderer line).
    for old in [1, 2] {
        let err = load_edited(|v| v["format_version"] = json!(old)).unwrap_err();
        assert_eq!(err, LoadError::UnsupportedFormat(old));
    }
    assert_eq!(
        LoadError::UnsupportedFormat(2).to_string(),
        "format version 2 isn't supported (supported: [6, 7])"
    );
}

#[test]
fn format_3_without_alerts_is_refused() {
    // Format 4 adds the alerts; games on format 3 are wiped, not upgraded (DECISIONS.md,
    // "Contract (M0)").
    let err = load_edited(|v| {
        v["format_version"] = json!(3);
        let file = v.as_object_mut().unwrap();
        file.remove("rulebook_version");
        file.remove("alerts");
    })
    .unwrap_err();
    assert_eq!(err, LoadError::UnsupportedFormat(3));
}

#[test]
fn format_4_without_reason_criteria_is_refused() {
    // Format 5 adds each client's reason criteria; games on format 4 are wiped, not upgraded
    // (DECISIONS.md, "Contract (M0)").
    let err = load_edited(|v| {
        v["format_version"] = json!(4);
        v["answer"].as_object_mut().unwrap().remove("reasons");
    })
    .unwrap_err();
    assert_eq!(err, LoadError::UnsupportedFormat(4));
}

#[test]
fn a_file_without_reason_criteria_is_a_parse_error() {
    let err = load_edited(|v| {
        v["answer"].as_object_mut().unwrap().remove("reasons");
    })
    .unwrap_err();
    assert!(matches!(err, LoadError::Parse(_)), "{err:?}");
}

/// A format 6 file has no report day, and a summary of the launderer's days that the walkthrough
/// tells: it loads, the summary read past.
#[test]
fn a_format_6_file_loads_without_a_report_day() {
    let old = load_edited(|v| {
        v["format_version"] = json!(6);
        let answer = v["answer"].as_object_mut().unwrap();
        answer.remove("report_from_day");
        answer["launderer_text"]["normal"] = json!("Lesson fees.");
        answer["launderer_text"]["changed"] = json!(["Strangers paid in."]);
        answer["launderer_text"]["when_visible"] = json!("From day 2.");
    })
    .unwrap();
    assert_eq!(old.answer.report_from_day, None);
    let saved = serde_json::to_value(&old).unwrap();
    assert_eq!(
        saved["answer"]["launderer_text"],
        json!({
            "why": "A small, steady business suddenly gathered money from strangers and sent it \
                    abroad. [leak:launderer-why]"
        })
    );
    assert_eq!(saved["answer"].get("report_from_day"), None);
}

/// Files made before the game worded the endings carry `verdicts`; they load as if they didn't.
#[test]
fn an_older_files_verdict_lines_are_ignored() {
    let with_lines = load_edited(|v| {
        v["answer"]["verdicts"] = json!({ "caught": { "text": "Nicked.", "gloss": null } });
    })
    .unwrap();
    let without = load_edited(|_| ()).unwrap();
    let saved = serde_json::to_value(&with_lines).unwrap();
    assert_eq!(saved, serde_json::to_value(&without).unwrap());
    assert_eq!(saved["answer"].get("verdicts"), None);
}

#[test]
fn a_file_without_a_format_version_is_a_parse_error() {
    let err = load_edited(|v| {
        v.as_object_mut().unwrap().remove("format_version");
    })
    .unwrap_err();
    assert!(matches!(err, LoadError::Parse(_)), "{err:?}");
}

#[test]
fn an_unknown_field_is_a_parse_error() {
    // Catches typos in authored files, and a label smuggled onto a transaction.
    let err = load_edited(|v| txn(v, "t01")["is_laundering"] = json!(false)).unwrap_err();
    assert!(matches!(err, LoadError::Parse(_)), "{err:?}");
}

#[test]
fn a_client_account_with_an_open_date_is_a_parse_error() {
    // Profiles carry no open date (PRD §3.3), so a file that still has one is refused.
    let err =
        load_edited(|v| v["accounts"][0]["holder"]["opened"] = json!("2014-03-11")).unwrap_err();
    assert!(
        matches!(&err, LoadError::Parse(m) if m.contains("unknown field `opened`")),
        "{err:?}"
    );
}
