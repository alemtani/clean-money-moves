//! Scenario lint, against the hand-written fixture.
//!
//! Each test breaks exactly one thing in the fixture and expects exactly that problem.
//! Expected values are read off `fixtures/scenarios/fixture/v1.json` by hand. An edit that leaves
//! the alerts alone gets them recomputed, as the extractor would store them, so that it breaks
//! only what it means to; the alert tests edit the alerts themselves.

mod common;

use common::{fixture_path, fixture_value, txn};
use scenario::alerts::{compute_rules, rulebook};
use scenario::{
    AccountId, AlertId, BankId, ClientId, Currency, Id, Problem, Scenario, TxnId, from_json, lint,
    load_file,
};
use serde_json::{Value, json};

/// The fixture after `edit` has changed its JSON, with its alerts recomputed unless the edit
/// changed them. Panics if it no longer parses.
fn edited(edit: impl FnOnce(&mut Value)) -> Scenario {
    let mut v = fixture_value();
    let alerts = v["alerts"].clone();
    edit(&mut v);
    let mut s: Scenario = from_json(&v.to_string()).expect("the edited fixture still parses");
    if v["alerts"] == alerts
        && let Some(rules) = rulebook(s.rulebook_version)
    {
        s.alerts = compute_rules(&s, rules);
    }
    s
}

/// The problems lint reports for the fixture after `edit`.
fn problems(edit: impl FnOnce(&mut Value)) -> Vec<Problem> {
    lint(&edited(edit))
}

/// Lint reports `problem` for the fixture after `edit`.
#[track_caller]
fn refused(edit: impl FnOnce(&mut Value), problem: Problem) {
    let p = problems(edit);
    assert!(p.contains(&problem), "expected {problem:?}, got {p:?}");
}

/// Lint finds nothing in the fixture after `edit`.
fn clean(edit: impl FnOnce(&mut Value)) {
    let p = problems(edit);
    assert!(p.is_empty(), "expected no problems, got {p:?}");
}

#[test]
fn the_fixture_has_no_problems() {
    assert_eq!(lint(&load_file(&fixture_path()).unwrap()), vec![]);
}

// ── Duplicate IDs ───────────────────────────────────────────────────────────────────────────

#[test]
fn duplicate_ids_are_refused() {
    refused(
        |v| v["banks"][1]["id"] = json!("bk_ours"),
        Problem::Duplicate(Id::Bank(BankId::new("bk_ours"))),
    );
    refused(
        |v| v["clients"][1]["id"] = json!("A"),
        Problem::Duplicate(Id::Client(ClientId::new("A"))),
    );
    refused(
        |v| txn(v, "t02")["id"] = json!("t01"),
        Problem::Duplicate(Id::Txn(TxnId::new("t01"))),
    );
}

#[test]
fn an_account_id_used_twice_is_refused_even_across_hidden_accounts() {
    refused(
        |v| v["accounts"][1]["id"] = json!("acc_a1"),
        Problem::Duplicate(Id::Account(AccountId::new("acc_a1"))),
    );
    refused(
        |v| v["answer"]["hidden_accounts"][0]["id"] = json!("acc_x_s2"),
        Problem::Duplicate(Id::Account(AccountId::new("acc_x_s2"))),
    );
}

// ── Dangling references ─────────────────────────────────────────────────────────────────────

#[test]
fn references_to_unknown_banks_are_refused() {
    refused(
        |v| v["case"]["bank"] = json!("bk_nope"),
        Problem::Unknown {
            referenced_by: "case".into(),
            id: Id::Bank(BankId::new("bk_nope")),
        },
    );
    refused(
        |v| v["accounts"][0]["bank"] = json!("bk_nope"),
        Problem::Unknown {
            referenced_by: "account acc_a1".into(),
            id: Id::Bank(BankId::new("bk_nope")),
        },
    );
    refused(
        |v| v["answer"]["hidden_accounts"][0]["bank"] = json!("bk_nope"),
        Problem::Unknown {
            referenced_by: "account acc_h_u1".into(),
            id: Id::Bank(BankId::new("bk_nope")),
        },
    );
}

#[test]
fn transactions_must_use_known_public_accounts() {
    refused(
        |v| txn(v, "t01")["to"] = json!("acc_nope"),
        Problem::Unknown {
            referenced_by: "transaction t01".into(),
            id: Id::Account(AccountId::new("acc_nope")),
        },
    );
    // A hidden account is for the debrief graph only. A visible transaction can't use it.
    refused(
        |v| txn(v, "t06")["from"] = json!("acc_h_u1"),
        Problem::Unknown {
            referenced_by: "transaction t06".into(),
            id: Id::Account(AccountId::new("acc_h_u1")),
        },
    );
}

#[test]
fn hidden_hops_may_use_public_and_hidden_accounts_but_not_unknown_ones() {
    // The fixture's hop goes from a hidden account to a public one, and is fine.
    clean(|_| {});
    refused(
        |v| v["answer"]["hidden_hops"][0]["to"] = json!("acc_nope"),
        Problem::Unknown {
            referenced_by: "hidden hop 1".into(),
            id: Id::Account(AccountId::new("acc_nope")),
        },
    );
}

#[test]
fn references_to_unknown_clients_are_refused() {
    refused(
        |v| v["accounts"][0]["holder"]["client"] = json!("Z"),
        Problem::Unknown {
            referenced_by: "account acc_a1".into(),
            id: Id::Client(ClientId::new("Z")),
        },
    );
    refused(
        |v| v["answer"]["launderer"] = json!("Z"),
        Problem::Unknown {
            referenced_by: "launderer".into(),
            id: Id::Client(ClientId::new("Z")),
        },
    );
    refused(
        |v| v["answer"]["decoys"][0]["client"] = json!("Z"),
        Problem::Unknown {
            referenced_by: "decoy".into(),
            id: Id::Client(ClientId::new("Z")),
        },
    );
}

#[test]
fn a_client_with_no_account_is_refused() {
    // B's only account becomes A's.
    refused(
        |v| v["accounts"][1]["holder"]["client"] = json!("A"),
        Problem::ClientWithoutAccount(ClientId::new("B")),
    );
}

#[test]
fn references_to_unknown_transactions_are_refused() {
    refused(
        |v| v["answer"]["laundering_txns"][0] = json!("t99"),
        Problem::Unknown {
            referenced_by: "laundering_txns".into(),
            id: Id::Txn(TxnId::new("t99")),
        },
    );
}

// ── Days, minutes, amounts, dates ───────────────────────────────────────────────────────────

#[test]
fn transaction_days_must_be_from_1_to_k() {
    // The fixture's k is 5, and day 5 is allowed (it holds the cash-out).
    refused(
        |v| txn(v, "t01")["day"] = json!(0),
        Problem::DayOutOfRange {
            referenced_by: "transaction t01".into(),
            day: 0,
        },
    );
    refused(
        |v| txn(v, "t37")["day"] = json!(6),
        Problem::DayOutOfRange {
            referenced_by: "transaction t37".into(),
            day: 6,
        },
    );
}

#[test]
fn hidden_hop_and_walkthrough_days_must_be_from_1_to_k() {
    refused(
        |v| v["answer"]["hidden_hops"][0]["day"] = json!(6),
        Problem::DayOutOfRange {
            referenced_by: "hidden hop 1".into(),
            day: 6,
        },
    );
    refused(
        |v| v["answer"]["walkthrough"][0]["day"] = json!(0),
        Problem::DayOutOfRange {
            referenced_by: "walkthrough".into(),
            day: 0,
        },
    );
}

#[test]
fn minutes_must_be_within_the_day() {
    clean(|v| txn(v, "t01")["minute"] = json!(1439));
    refused(
        |v| txn(v, "t01")["minute"] = json!(1440),
        Problem::MinuteOutOfRange {
            referenced_by: "transaction t01".into(),
            minute: 1440,
        },
    );
    refused(
        |v| v["answer"]["hidden_hops"][0]["minute"] = json!(1440),
        Problem::MinuteOutOfRange {
            referenced_by: "hidden hop 1".into(),
            minute: 1440,
        },
    );
}

#[test]
fn amounts_must_not_be_negative() {
    clean(|v| txn(v, "t01")["amount_paid"] = json!(0.0));
    clean(|v| txn(v, "t01")["amount_received"] = json!(0.0));
    clean(|v| v["answer"]["hidden_hops"][0]["amount_paid"] = json!(0.0));
    refused(
        |v| txn(v, "t01")["amount_paid"] = json!(-0.01),
        Problem::NegativeAmount {
            referenced_by: "transaction t01".into(),
        },
    );
    refused(
        |v| txn(v, "t01")["amount_received"] = json!(-5.0),
        Problem::NegativeAmount {
            referenced_by: "transaction t01".into(),
        },
    );
    refused(
        |v| v["answer"]["hidden_hops"][0]["amount_paid"] = json!(-1.0),
        Problem::NegativeAmount {
            referenced_by: "hidden hop 1".into(),
        },
    );
}

// ── USD rates ───────────────────────────────────────────────────────────────────────────────

#[test]
fn every_currency_used_needs_a_positive_usd_rate() {
    // AUD is only used by D's payments to Australia.
    refused(
        |v| {
            v["usd_rates"].as_object_mut().unwrap().remove("AUD");
        },
        Problem::MissingUsdRate(Currency::AUD),
    );
    refused(
        |v| v["usd_rates"]["EUR"] = json!(0.0),
        Problem::BadUsdRate(Currency::EUR),
    );
    refused(
        |v| v["usd_rates"]["EUR"] = json!(-1.1),
        Problem::BadUsdRate(Currency::EUR),
    );
}

#[test]
fn hidden_hop_currencies_need_a_usd_rate_too() {
    refused(
        |v| v["answer"]["hidden_hops"][0]["currency_paid"] = json!("CHF"),
        Problem::MissingUsdRate(Currency::CHF),
    );
}

#[test]
fn the_home_currency_needs_a_usd_rate_even_if_no_transaction_uses_it() {
    // The view converts every amount to the home currency.
    refused(
        |v| v["case"]["home_currency"] = json!("CHF"),
        Problem::MissingUsdRate(Currency::CHF),
    );
}

// ── Rules and the cash-out ──────────────────────────────────────────────────────────────────

#[test]
fn rules_must_leave_at_least_one_winning_sar_day() {
    // SAR days run from the opening day, 2, to k − 1. With the cash-out moved to day 3 the
    // player still decides on day 2; on day 2 there's no day left to decide on.
    clean(|v| cash_out_on(v, 3));
    refused(
        |v| cash_out_on(v, 2),
        Problem::NoWinningSarDay {
            opening_day: 2,
            cash_out_day: 2,
        },
    );
}

/// Leaves only these transactions labelled laundering. E's others become ordinary ones.
fn laundering(v: &mut Value, txns: &[&str]) {
    v["answer"]["laundering_txns"] = json!(txns);
}

/// Cuts E's only money out on its day (`t22` on day 3, `t30` on day 4) to 10 in its currency, at
/// most $11. That's under $37.50, 150% of what E's card expects out, and the day's £50 in is under
/// what it expects in, so E's activity above expected profile stops that day.
fn too_small_for_e_to_alert(v: &mut Value, id: &str) {
    amount(v, id, 10.0);
}

/// Sets both amounts of a transaction.
fn amount(v: &mut Value, id: &str, amount: f64) {
    txn(v, id)["amount_paid"] = json!(amount);
    txn(v, id)["amount_received"] = json!(amount);
}

#[test]
fn a_case_whose_laundering_starts_on_the_cash_out_day_leaves_no_day_to_decide_on() {
    // t29 and t30 are on day 4, so the game opens on day 4, k − 1: one day to decide on. With
    // t36 alone, on day 5 = k, it would open on the day the money goes.
    clean(|v| {
        laundering(v, &["t29", "t30", "t36"]);
        too_small_for_e_to_alert(v, "t22");
        v["answer"]["report_from_day"] = json!(4);
    });
    refused(
        |v| laundering(v, &["t36"]),
        Problem::NoWinningSarDay {
            opening_day: 5,
            cash_out_day: 5,
        },
    );
}

/// Moves k and the cash-out (t36) to `day`, dropping every other transaction from that day on
/// and cutting the walkthrough to it (the alerts are recomputed), so that nothing else in the
/// fixture breaks.
fn cash_out_on(v: &mut Value, day: u8) {
    let day = u64::from(day);
    v["answer"]["cash_out_day"] = json!(day);
    txn(v, "t36")["day"] = json!(day);
    let kept = |t: &Value| t["id"] == "t36" || t["day"].as_u64() < Some(day);
    v["transactions"].as_array_mut().unwrap().retain(kept);
    // The only laundering left before `day` is t05, on day 1.
    v["answer"]["laundering_txns"] = json!(["t05", "t36"]);
    // The only day a game that opens on day 2 and ends on day 3 can report on.
    v["answer"]["report_from_day"] = json!(2);
    v["answer"]["walkthrough"]
        .as_array_mut()
        .unwrap()
        .retain(|step| step["day"].as_u64() <= Some(day));
}

#[test]
fn a_game_needs_at_least_one_sar() {
    clean(|v| v["rules"]["max_sars"] = json!(1));
    refused(|v| v["rules"]["max_sars"] = json!(0), Problem::NoSars);
}

#[test]
fn the_cash_out_must_be_a_laundering_transaction() {
    // t37 is A's routine bread order on day 4.
    refused(
        |v| v["answer"]["cash_out_txn"] = json!("t37"),
        Problem::CashOutNotLaundering(TxnId::new("t37")),
    );
    refused(
        |v| v["answer"]["cash_out_txn"] = json!("t99"),
        Problem::Unknown {
            referenced_by: "cash_out_txn".into(),
            id: Id::Txn(TxnId::new("t99")),
        },
    );
}

#[test]
fn the_cash_out_must_be_on_day_k() {
    // Move k to 6: the cash-out (t36) is still on day 5.
    refused(
        |v| v["answer"]["cash_out_day"] = json!(6),
        Problem::CashOutNotOnDayK {
            txn: TxnId::new("t36"),
            day: 5,
            cash_out_day: 6,
        },
    );
}

#[test]
fn the_cash_out_must_touch_the_launderers_account() {
    // Make A's day-5 bread order a laundering transaction and the cash-out.
    let p = problems(|v| {
        v["answer"]["laundering_txns"]
            .as_array_mut()
            .unwrap()
            .push(json!("t37"));
        v["answer"]["cash_out_txn"] = json!("t37");
    });
    assert!(
        p.contains(&Problem::CashOutNotLaunderers(TxnId::new("t37"))),
        "{p:?}"
    );
}

#[test]
fn the_cash_out_must_be_the_last_laundering_transaction() {
    // The day-4 payment abroad (t30) is earlier than the day-5 payment out (t36). Moved to day
    // 5, t30 is on the cash-out day but still earlier: 00:40 against 00:50.
    refused(
        |v| {
            v["answer"]["cash_out_txn"] = json!("t30");
            txn(v, "t30")["day"] = json!(5);
        },
        Problem::CashOutNotLast {
            cash_out: TxnId::new("t30"),
            later: TxnId::new("t36"),
        },
    );
}

#[test]
fn the_launderer_cannot_be_a_decoy_and_decoys_are_listed_once() {
    refused(
        |v| v["answer"]["decoys"][0]["client"] = json!("E"),
        Problem::LaundererIsDecoy(ClientId::new("E")),
    );
    refused(
        |v| v["answer"]["decoys"][1]["client"] = json!("A"),
        Problem::DuplicateDecoy(ClientId::new("A")),
    );
}

#[test]
fn every_problem_is_reported_at_once() {
    let p = problems(|v| {
        v["rules"]["max_sars"] = json!(0);
        txn(v, "t01")["minute"] = json!(2000);
    });
    assert_eq!(p.len(), 2, "{p:?}");
}

// ── Messages ────────────────────────────────────────────────────────────────────────────────

#[test]
fn id_problems_name_the_kind_of_id() {
    let unknown = |id| {
        Problem::Unknown {
            referenced_by: "case".into(),
            id,
        }
        .to_string()
    };
    assert_eq!(
        unknown(Id::Bank(BankId::new("bk_x"))),
        "case names unknown bank bk_x"
    );
    assert_eq!(
        unknown(Id::Account(AccountId::new("acc_x"))),
        "case names unknown account acc_x"
    );
    assert_eq!(
        unknown(Id::Client(ClientId::new("X"))),
        "case names unknown client X"
    );
    assert_eq!(
        Problem::Duplicate(Id::Txn(TxnId::new("t01"))).to_string(),
        "transaction t01 is used twice"
    );
}

// ── Transactions touch a client ─────────────────────────────────────────────────────────────

#[test]
fn a_transaction_between_two_external_accounts_is_refused() {
    // t01 is A paying Morning Flour Co; from Card Takings Ltd instead, it touches no client.
    refused(
        |v| txn(v, "t01")["from"] = json!("acc_x_cards"),
        Problem::TouchesNoClient(TxnId::new("t01")),
    );
}

// ── No duplicate rows ───────────────────────────────────────────────────────────────────────

/// Appends a copy of t01 (A pays Morning Flour Co £1,000 at 06:00 on day 1) as `id`, with
/// `column` set to `value` if one is given.
fn copy_of_t01(v: &mut Value, id: &str, change: Option<(&str, Value)>) {
    let mut copy = txn(v, "t01").clone();
    copy["id"] = json!(id);
    if let Some((column, value)) = change {
        copy[column] = value;
    }
    v["transactions"].as_array_mut().unwrap().push(copy);
}

#[test]
fn a_transaction_identical_to_another_apart_from_its_id_is_refused() {
    assert_eq!(
        problems(|v| copy_of_t01(v, "t99", None)),
        vec![Problem::DuplicateRow {
            txn: TxnId::new("t99"),
            same_as: TxnId::new("t01"),
        }]
    );
}

#[test]
fn every_repeat_is_reported_against_the_first_row() {
    let repeat = |id: &str| Problem::DuplicateRow {
        txn: TxnId::new(id),
        same_as: TxnId::new("t01"),
    };
    assert_eq!(
        problems(|v| {
            copy_of_t01(v, "t98", None);
            copy_of_t01(v, "t99", None);
        }),
        vec![repeat("t98"), repeat("t99")]
    );
}

#[test]
fn a_transaction_differing_from_another_in_any_one_column_is_allowed() {
    // Each change keeps t01's copy valid: a client still on one side, a currency with a USD
    // rate. The day is covered by the fixture itself: A's bread order (t01, t08, t19, t31, t37) repeats
    // every day in every other column, and the fixture is clean.
    let changes = [
        ("minute", json!(361)),
        ("from", json!("acc_b1")),
        ("to", json!("acc_x_landlord")),
        ("amount_paid", json!(1000.01)),
        ("currency_paid", json!("EUR")),
        ("amount_received", json!(999.99)),
        ("currency_received", json!("EUR")),
        ("format", json!("cheque")),
        ("reference", json!("BREAD ORDER 2")),
    ];
    for (column, value) in changes {
        let p = problems(|v| copy_of_t01(v, "t99", Some((column, value))));
        assert!(p.is_empty(), "{column}: expected no problems, got {p:?}");
    }
}

// ── Content: the cast ───────────────────────────────────────────────────────────────────────

/// A sixth client with a complete KYC card, as JSON.
fn extra_client(id: &str) -> Value {
    json!({
        "id": id, "name": "Test Annex", "kind": "business", "category": "department store",
        "description": "A second store.",
        "expected": {
            "daily_in": 900.0, "daily_out": 400.0, "formats": ["cash"],
            "counterparties": "Shoppers and suppliers.", "source_of_funds": "Takings."
        }
    })
}

#[test]
fn a_scenario_has_as_many_clients_as_it_needs() {
    // Four: drop B (not a decoy) and its reason criteria, and give its account to A.
    clean(|v| {
        v["clients"].as_array_mut().unwrap().remove(1);
        reasons(v).remove(1);
        v["accounts"][1]["holder"]["client"] = json!("A");
    });
    // Six: add F with a new account and reason criteria of its own. F has no transactions, so
    // it never alerts, and that's allowed too.
    clean(|v| {
        v["clients"].as_array_mut().unwrap().push(extra_client("F"));
        let mut f = reasons(v)[1].clone();
        f["client"] = json!("F");
        reasons(v).push(f);
        v["accounts"].as_array_mut().unwrap().push(json!({
            "id": "acc_f1", "bank": "bk_ours", "number": "10-00-01 41000007",
            "holder": { "kind": "client", "client": "F" }
        }));
    });
}

#[test]
fn a_scenario_needs_at_least_two_decoys() {
    // The fixture has three decoys: A, C and D.
    let keep_first =
        |n: usize| move |v: &mut Value| v["answer"]["decoys"].as_array_mut().unwrap().truncate(n);
    clean(keep_first(2));
    refused(keep_first(1), Problem::TooFewDecoys(1));
    refused(keep_first(0), Problem::TooFewDecoys(0));
}

// ── Content: no empty text ──────────────────────────────────────────────────────────────────

#[test]
fn every_client_needs_a_description() {
    refused(
        |v| v["clients"][2]["description"] = json!(""),
        Problem::EmptyText("client C's description".into()),
    );
    // Blank is as empty as empty.
    refused(
        |v| v["clients"][3]["description"] = json!("  \t"),
        Problem::EmptyText("client D's description".into()),
    );
}

/// The older case files that games are pinned to still have a rumour on each client.
#[test]
fn a_client_with_a_word_on_the_street_still_loads() {
    clean(|v| v["clients"][1]["word_on_street"] = json!("Seen at a card game."));
}

// ── Content: the KYC card ───────────────────────────────────────────────────────────────────

#[test]
fn every_kyc_card_names_its_usual_counterparties_and_source_of_funds() {
    refused(
        |v| v["clients"][4]["expected"]["counterparties"] = json!(""),
        Problem::EmptyText("client E's expected counterparties".into()),
    );
    refused(
        |v| v["clients"][1]["expected"]["source_of_funds"] = json!(" "),
        Problem::EmptyText("client B's expected source of funds".into()),
    );
}

#[test]
fn every_kyc_card_names_at_least_one_usual_payment_format() {
    clean(|v| v["clients"][2]["expected"]["formats"] = json!(["cheque"]));
    refused(
        |v| v["clients"][2]["expected"]["formats"] = json!([]),
        Problem::NoExpectedFormats(ClientId::new("C")),
    );
}

#[test]
fn expected_daily_amounts_are_numbers_of_at_least_zero() {
    // No money in, or none out, is a card a client can have.
    clean(|v| v["clients"][0]["expected"]["daily_in"] = json!(0.0));
    clean(|v| v["clients"][0]["expected"]["daily_out"] = json!(0.0));
    refused(
        |v| v["clients"][0]["expected"]["daily_in"] = json!(-0.01),
        Problem::BadExpectedAmount(ClientId::new("A"), "daily money in"),
    );
    refused(
        |v| v["clients"][3]["expected"]["daily_out"] = json!(-50.0),
        Problem::BadExpectedAmount(ClientId::new("D"), "daily money out"),
    );
}

#[test]
fn an_expected_amount_that_isnt_a_finite_number_is_refused() {
    // JSON has no NaN or infinity, so these reach lint only from a scenario built in code.
    let mut s = load_file(&fixture_path()).unwrap();
    s.clients[0].expected.daily_in = f64::NAN;
    s.clients[1].expected.daily_out = f64::INFINITY;
    s.alerts = compute_rules(&s, rulebook(s.rulebook_version).unwrap());
    assert_eq!(
        lint(&s),
        vec![
            Problem::BadExpectedAmount(ClientId::new("A"), "daily money in"),
            Problem::BadExpectedAmount(ClientId::new("B"), "daily money out"),
        ]
    );
}

#[test]
fn a_client_without_a_kyc_card_doesnt_load() {
    let mut v = fixture_value();
    v["clients"][1].as_object_mut().unwrap().remove("expected");
    assert!(from_json(&v.to_string()).is_err());
}

#[test]
fn every_transaction_needs_a_reference() {
    refused(
        |v| txn(v, "t05")["reference"] = json!(""),
        Problem::EmptyText("transaction t05's reference".into()),
    );
    refused(
        |v| txn(v, "t36")["reference"] = json!(" "),
        Problem::EmptyText("transaction t36's reference".into()),
    );
}

#[test]
fn every_external_counterparty_needs_a_name_hidden_ones_included() {
    // accounts[11] is acc_x_s1, A. Pennyworth.
    refused(
        |v| v["accounts"][11]["holder"]["name"] = json!(""),
        Problem::EmptyText("account acc_x_s1's name".into()),
    );
    refused(
        |v| v["answer"]["hidden_accounts"][0]["holder"]["name"] = json!(" "),
        Problem::EmptyText("account acc_h_u1's name".into()),
    );
}

#[test]
fn every_decoy_needs_a_misconception_and_an_explanation() {
    // decoys[1] is C.
    refused(
        |v| v["answer"]["decoys"][1]["misconception"] = json!(""),
        Problem::EmptyText("decoy C's misconception".into()),
    );
    refused(
        |v| v["answer"]["decoys"][1]["explanation"] = json!("\n"),
        Problem::EmptyText("decoy C's explanation".into()),
    );
}

// ── Content: something to notice in time ────────────────────────────────────────────────────

#[test]
fn some_laundering_must_be_visible_before_the_cash_out_day() {
    // The fixture's laundering starts with t05 on day 1. Keep only day 5's cash-out (t36).
    refused(
        |v| v["answer"]["laundering_txns"] = json!(["t36"]),
        Problem::NoLaunderingBeforeCashOut { cash_out_day: 5 },
    );
    // t30 is on day 4, k − 1: the evening before the cash-out is still in time.
    clean(|v| {
        laundering(v, &["t30", "t36"]);
        too_small_for_e_to_alert(v, "t22");
        v["answer"]["report_from_day"] = json!(4);
    });
}

// ── Content: no dataset IDs ─────────────────────────────────────────────────────────────────

#[track_caller]
fn dataset_id(edit: impl FnOnce(&mut Value), at: &str, found: &str) {
    refused(
        edit,
        Problem::DatasetId {
            at: at.into(),
            found: found.into(),
        },
    );
}

#[test]
fn a_dataset_bank_name_is_refused_anywhere() {
    // HI-Small numbers its banks: "UK Bank #29". Any "#" and digits is refused.
    dataset_id(
        |v| v["banks"][0]["name"] = json!("UK Bank #29"),
        "/banks/0/name",
        "#29",
    );
    dataset_id(
        |v| v["answer"]["typology_text"] = json!("Routed through BANK# 3."),
        "/answer/typology_text",
        "# 3",
    );
}

#[test]
fn a_dataset_entity_name_is_refused_anywhere() {
    // HI-Small names its entities by kind and number: "Corporation #33520".
    dataset_id(
        |v| v["clients"][0]["name"] = json!("Corporation #33520"),
        "/clients/0/name",
        "#33520",
    );
    dataset_id(
        |v| v["accounts"][11]["holder"]["name"] = json!("Sole Proprietorship #5"),
        "/accounts/11/holder/name",
        "#5",
    );
    dataset_id(
        |v| v["answer"]["decoys"][0]["explanation"] = json!("Paid Partnership #12 daily."),
        "/answer/decoys/0/explanation",
        "#12",
    );
}

#[test]
fn any_hash_number_is_refused_even_in_a_reference() {
    // No real-world exception: an authored reference writes "ORDER 4471", not "ORDER #4471".
    dataset_id(
        |v| txn(v, "t01")["reference"] = json!("ORDER #4471"),
        "/transactions/0/reference",
        "#4471",
    );
    // A "#" without digits, and digits without a "#", are fine.
    clean(|v| txn(v, "t01")["reference"] = json!("BANK # TRANSFER"));
    clean(|v| txn(v, "t01")["reference"] = json!("TABLE#A"));
    clean(|v| txn(v, "t01")["reference"] = json!("ORDER 4471"));
}

#[test]
fn a_dataset_account_or_entity_id_is_refused_anywhere() {
    // HI-Small account and entity IDs are both nine hex digits starting 80.
    dataset_id(
        |v| v["accounts"][0]["number"] = json!("800A60A40"),
        "/accounts/0/number",
        "800A60A40",
    );
    dataset_id(
        |v| txn(v, "t05")["reference"] = json!("INV#800999190"),
        "/transactions/4/reference",
        "800999190",
    );
    dataset_id(
        |v| v["clients"][2]["description"] = json!("Formerly 80062e840."),
        "/clients/2/description",
        "80062e840",
    );
    dataset_id(
        |v| v["answer"]["hidden_accounts"][0]["id"] = json!("acc_8000F0E80"),
        "/answer/hidden_accounts/0/id",
        "8000F0E80",
    );
    // Near misses: too long, too short, the wrong start, not hex, a 9-digit routing number.
    for near in [
        "8000A61E0X",
        "80062E84",
        "810A60A40",
        "80G0A60A4",
        "ABA 021000000",
    ] {
        clean(|v| txn(v, "t01")["reference"] = json!(near));
    }
}

#[test]
fn content_problem_messages_say_what_and_where() {
    assert_eq!(
        Problem::EmptyText("client A's description".into()).to_string(),
        "client A's description is empty"
    );
    assert_eq!(
        Problem::DatasetId {
            at: "/banks/0/name".into(),
            found: "#29".into()
        }
        .to_string(),
        "/banks/0/name contains \"#29\", which looks like a dataset ID"
    );
    assert_eq!(
        Problem::NoExpectedFormats(ClientId::new("C")).to_string(),
        "client C's expected activity names no payment format"
    );
    assert_eq!(
        Problem::BadExpectedAmount(ClientId::new("A"), "daily money in").to_string(),
        "client A's expected daily money in isn't a number of at least 0"
    );
    assert_eq!(
        Problem::NoWinningSarDay {
            opening_day: 2,
            cash_out_day: 2
        }
        .to_string(),
        "no day to decide on: the game opens on day 2, not before the cash-out day 2"
    );
}

// ── Alerts ──────────────────────────────────────────────────────────────────────────────────

/// The fixture's `al_1`, A's activity above expected profile (EXPECTED.md, "Alerts").
fn al_1(v: &mut Value) -> &mut Value {
    &mut v["alerts"][0]
}

#[test]
fn an_alert_with_an_edited_transaction_list_is_refused() {
    refused(
        |v| al_1(v)["updates"][1]["txns"] = json!(["t08", "t18"]),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
}

#[test]
fn an_alert_with_an_edited_measurement_is_refused() {
    refused(
        |v| al_1(v)["updates"][0]["measured"]["money_in_usd"] = json!(126.0),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
}

#[test]
fn an_alert_moved_to_another_day_or_time_is_refused() {
    refused(
        |v| al_1(v)["updates"][1]["day"] = json!(5),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
    refused(
        |v| al_1(v)["updates"][0]["minute"] = json!(900),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
}

#[test]
fn a_measurement_off_only_by_rounding_is_accepted() {
    clean(|v| al_1(v)["updates"][0]["measured"]["money_out_usd"] = json!(1_250.000_000_000_1));
}

#[test]
fn a_missing_alert_is_refused() {
    refused(
        |v| v["alerts"] = json!([]),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
}

#[test]
fn an_alert_the_rulebook_does_not_raise_is_refused() {
    refused(
        |v| {
            let mut extra = v["alerts"][0].clone();
            extra["id"] = json!("al_11");
            extra["client"] = json!("B");
            v["alerts"].as_array_mut().unwrap().push(extra);
        },
        Problem::AlertsDiffer(AlertId::new("al_11")),
    );
}

#[test]
fn an_alert_on_another_client_is_refused() {
    refused(
        |v| al_1(v)["client"] = json!("E"),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
}

#[test]
fn an_alert_on_an_unknown_client_or_with_no_updates_is_refused() {
    // Neither has any payments behind it to work out the days it's open from.
    refused(
        |v| al_1(v)["client"] = json!("Z"),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
    refused(
        |v| al_1(v)["updates"] = json!([]),
        Problem::AlertsDiffer(AlertId::new("al_1")),
    );
}

#[test]
fn an_unknown_rulebook_version_is_refused() {
    refused(
        |v| v["rulebook_version"] = json!(3),
        Problem::UnknownRulebook(3),
    );
}

#[test]
fn alert_problem_messages_say_what_and_where() {
    assert_eq!(
        Problem::AlertsDiffer(AlertId::new("al_1")).to_string(),
        "alert al_1 isn't what the file's rulebook computes from the transactions"
    );
    assert_eq!(
        Problem::UnknownRulebook(3).to_string(),
        "rulebook version 3 is unknown to this lint"
    );
    assert_eq!(
        Problem::NoAlertOnLaunderingDay(3).to_string(),
        "the launderer launders on day 3 but has no alert: change the scenario's data, never the \
         rules"
    );
    assert_eq!(
        Problem::NoNewAlertAtStart(3).to_string(),
        "the laundering starts on day 3 but opens no new alert on the launderer: change the \
         scenario's data, never the rules"
    );
    assert_eq!(
        Problem::LaundererLeavesQueue(3).to_string(),
        "the launderer has no alert on day 3 that opened since the laundering started: change \
         the scenario's data, never the rules"
    );
}

#[test]
fn a_rulebook_1_file_is_checked_against_rulebook_1() {
    // Rulebook 1 is rapid movement alone: the fixture raises only D's trip, from day 3. So E has
    // no alert on any of its laundering days, 1 to 4.
    let s = edited(|v| v["rulebook_version"] = json!(1));
    let rules: Vec<_> = s
        .alerts
        .iter()
        .map(|a| (a.client.as_str(), a.rule))
        .collect();
    assert_eq!(rules, [("D", scenario::AlertRule::RapidMovement)]);
    let mut expected: Vec<Problem> = (1..=4).map(Problem::NoAlertOnLaunderingDay).collect();
    expected.push(Problem::NoNewAlertAtStart(1));
    expected.extend((1..=4).map(Problem::LaundererLeavesQueue));
    assert_eq!(lint(&s), expected);
}

// ── Alerts that keep the launderer in play (PRD §4.2) ───────────────────────────────────────
//
// E's only alert in the fixture is al_4, activity above expected profile, from day 1 to day 5
// (EXPECTED.md, "Alerts"). E's laundering is t05 on day 1, t15 and t16 on day 2, t21 and t22 on
// day 3, t29 and t30 on day 4, and the cash-out t36 on day 5.

#[test]
fn a_laundering_day_with_no_alert_on_the_launderer_is_refused() {
    // Day 3 still has laundering, but too little to alert. An alert on every laundering day is
    // also what keeps the launderer in the queue, so both are reported.
    assert_eq!(
        problems(|v| too_small_for_e_to_alert(v, "t22")),
        vec![
            Problem::NoAlertOnLaunderingDay(3),
            Problem::LaundererLeavesQueue(3)
        ]
    );
}

#[test]
fn a_day_without_laundering_may_not_drop_the_launderer_once_it_has_started() {
    // The same quiet day 3, now with nothing on it labelled laundering.
    assert_eq!(
        problems(|v| {
            too_small_for_e_to_alert(v, "t22");
            laundering(v, &["t05", "t15", "t16", "t29", "t30", "t36"]);
        }),
        vec![Problem::LaundererLeavesQueue(3)]
    );
}

#[test]
fn laundering_that_starts_inside_an_alert_already_running_is_refused() {
    // al_4 has run since day 1, so a player who closed E on day 1 or 2 would hear nothing more.
    assert_eq!(
        problems(|v| laundering(v, &["t21", "t22", "t29", "t30", "t36"])),
        vec![
            Problem::NoNewAlertAtStart(3),
            Problem::LaundererLeavesQueue(3),
            Problem::LaundererLeavesQueue(4)
        ]
    );
}

#[test]
fn an_alert_from_before_the_laundering_does_not_keep_the_launderer_in_the_queue() {
    // t22 as €9,500 is $10,450: a new foreign activity alert and a new change from previous on
    // day 3, when the laundering now starts. Day 4's $1,500 is too little for either, which
    // leaves al_4, running since day 1.
    assert_eq!(
        problems(|v| {
            amount(v, "t22", 9_500.0);
            laundering(v, &["t21", "t22", "t29", "t30", "t36"]);
        }),
        vec![Problem::LaundererLeavesQueue(4)]
    );
}

#[test]
fn before_the_laundering_starts_the_launderer_needs_no_alert() {
    // al_4 stops on day 3, and day 4, when the laundering now starts, opens a new alert.
    clean(|v| {
        too_small_for_e_to_alert(v, "t22");
        laundering(v, &["t29", "t30", "t36"]);
        v["answer"]["report_from_day"] = json!(4);
    });
}

/// Leaves E's activity above expected profile on days 1 and 2 only, with the laundering starting
/// on day 2.
fn e_quiet_after_day_2(v: &mut Value) {
    too_small_for_e_to_alert(v, "t22");
    too_small_for_e_to_alert(v, "t30");
    laundering(v, &["t15", "t16", "t21", "t22", "t29", "t30", "t36"]);
}

#[test]
fn an_alert_whose_condition_still_holds_counts_on_a_day_without_a_payment_of_its_own() {
    // Three £1,000 payments on day 2 open a round amounts alert. They're still in its 3-day
    // window on days 3 and 4, which have no round payment, so it stays open and unmarked.
    clean(|v| {
        e_quiet_after_day_2(v);
        for id in ["t14", "t15", "t16"] {
            amount(v, id, 1_000.0);
        }
    });
}

#[test]
fn an_alert_stops_counting_once_its_condition_no_longer_holds() {
    // Round payments on day 1 (two) and day 2 (one) open the alert on day 2. Day 3 still
    // measures all three; day 4 measures days 2 to 4, which hold only one.
    assert_eq!(
        problems(|v| {
            e_quiet_after_day_2(v);
            for id in ["t04", "t05", "t14"] {
                amount(v, id, 1_000.0);
            }
        }),
        vec![
            Problem::NoAlertOnLaunderingDay(4),
            Problem::LaundererLeavesQueue(4)
        ]
    );
}

// ── Content: reason criteria ────────────────────────────────────────────────────────────────

/// The fixture's reason entries, A to E in that order.
fn reasons(v: &mut Value) -> &mut Vec<Value> {
    v["answer"]["reasons"].as_array_mut().unwrap()
}

#[test]
fn every_client_needs_reason_criteria() {
    refused(
        |v| {
            reasons(v).remove(1);
        },
        Problem::NoReasonCriteria(ClientId::new("B")),
    );
    assert_eq!(
        problems(|v| reasons(v).clear()),
        ["A", "B", "C", "D", "E"].map(|c| Problem::NoReasonCriteria(ClientId::new(c)))
    );
}

#[test]
fn a_client_has_one_reason_entry_and_it_names_a_known_client() {
    refused(
        |v| {
            let again = reasons(v)[2].clone();
            reasons(v).push(again);
        },
        Problem::DuplicateReasonCriteria(ClientId::new("C")),
    );
    refused(
        |v| {
            let mut extra = reasons(v)[2].clone();
            extra["client"] = json!("Z");
            reasons(v).push(extra);
        },
        Problem::Unknown {
            referenced_by: "reason criteria".into(),
            id: Id::Client(ClientId::new("Z")),
        },
    );
}

#[test]
fn reason_criteria_need_a_criterion_and_a_misconception() {
    refused(
        |v| reasons(v)[0]["criteria"] = json!([]),
        Problem::NoCriteria(ClientId::new("A")),
    );
    refused(
        |v| reasons(v)[4]["misconceptions"] = json!([]),
        Problem::NoMisconceptions(ClientId::new("E")),
    );
}

#[test]
fn reason_criteria_text_is_never_blank() {
    refused(
        |v| reasons(v)[0]["criteria"][1] = json!(" "),
        Problem::EmptyText("client A's criterion 2".into()),
    );
    refused(
        |v| reasons(v)[3]["misconceptions"][0] = json!(""),
        Problem::EmptyText("client D's misconception 1".into()),
    );
    refused(
        |v| reasons(v)[1]["model_answer"] = json!("\t"),
        Problem::EmptyText("client B's model answer".into()),
    );
    refused(
        |v| reasons(v)[2]["samples"]["vague"][0] = json!(""),
        Problem::EmptyText("client C's vague sample 1".into()),
    );
}

#[test]
fn every_client_has_a_sample_reason_of_every_kind() {
    for (kind, name) in [
        ("right", "right"),
        ("short_right", "short right"),
        ("misconception", "misconception"),
        ("vague", "vague"),
        ("wrong", "wrong"),
    ] {
        refused(
            |v| reasons(v)[3]["samples"][kind] = json!([]),
            Problem::NoSamples(ClientId::new("D"), name),
        );
    }
    clean(|v| {
        let more = json!(["seems fine", "nothing to see"]);
        reasons(v)[3]["samples"]["vague"] = more;
    });
}

// The game's reasons are capped at 500 characters, so a longer sample tests nothing it can see.
#[test]
fn a_sample_reason_is_at_most_500_characters() {
    clean(|v| reasons(v)[0]["samples"]["wrong"][0] = json!("é".repeat(500)));
    refused(
        |v| reasons(v)[0]["samples"]["wrong"][0] = json!("é".repeat(501)),
        Problem::SampleTooLong(ClientId::new("A"), "wrong"),
    );
}

// ── The debrief's trail ─────────────────────────────────────────────────────────────────────

/// The fixture is played from day 2 to day 4: k = 5.
#[test]
fn the_report_day_must_be_one_the_player_can_report_on() {
    clean(|v| v["answer"]["report_from_day"] = json!(2));
    clean(|v| v["answer"]["report_from_day"] = json!(4));
    for day in [1, 5] {
        refused(
            |v| v["answer"]["report_from_day"] = json!(day),
            Problem::ReportDayOutsidePlay {
                day,
                opening_day: 2,
                last_day: 4,
            },
        );
    }
}

#[test]
fn the_walkthrough_tells_every_day_from_the_opening_to_the_cash_out() {
    // Day 1 is history: a step for it is the author's choice.
    clean(|v| {
        v["answer"]["walkthrough"].as_array_mut().unwrap().remove(0);
    });
    // Its steps are days 1 to 5, so index 1 is day 2 and index 4 is day 5.
    for (index, day) in [(1, 2), (4, 5)] {
        refused(
            |v| {
                v["answer"]["walkthrough"]
                    .as_array_mut()
                    .unwrap()
                    .remove(index);
            },
            Problem::NoWalkthroughStep(day),
        );
    }
}

#[test]
fn the_walkthrough_goes_day_by_day() {
    refused(
        |v| {
            v["answer"]["walkthrough"]
                .as_array_mut()
                .unwrap()
                .swap(2, 3)
        },
        Problem::WalkthroughOutOfOrder(3),
    );
    refused(
        |v| {
            let step = v["answer"]["walkthrough"][2].clone();
            v["answer"]["walkthrough"]
                .as_array_mut()
                .unwrap()
                .insert(3, step);
        },
        Problem::WalkthroughOutOfOrder(3),
    );
}
