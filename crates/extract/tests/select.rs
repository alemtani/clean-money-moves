//! `select` on the synthetic dataset. Expected values: tests/data/EXPECTED.md.

mod common;

use std::collections::BTreeMap;

use common::{config_text, data_dir, edited_data, replace_once, select_in};
use extract::{DatasetAccount, ExtractError, RawTxn, Selection};
use scenario::money::approx_eq;
use scenario::{ClientId, Currency, PaymentFormat, Typology, Weekday};

fn selection() -> Selection {
    select_in(&data_dir(), &config_text()).unwrap()
}

fn with_config(from: &str, to: &str) -> Result<Selection, ExtractError> {
    select_in(&data_dir(), &replace_once(&config_text(), from, to))
}

fn with_data(file: &str, from: &str, to: &str) -> Result<Selection, ExtractError> {
    let dir = edited_data(file, |t| replace_once(&t, from, to));
    select_in(&dir, &config_text())
}

fn acct(bank: &str, account: &str) -> DatasetAccount {
    DatasetAccount {
        bank: bank.into(),
        account: account.into(),
    }
}

fn client(id: &str) -> ClientId {
    ClientId::new(id)
}

fn rows(txns: &[RawTxn]) -> Vec<u64> {
    txns.iter().map(|t| t.row).collect()
}

#[test]
fn the_launderer_is_the_one_client_in_the_pattern() {
    assert_eq!(selection().launderer, client("C"));
}

#[test]
fn the_typology_comes_from_the_patterns_begin_line() {
    assert_eq!(selection().typology, Typology::GatherScatter);
}

#[test]
fn day_1_is_the_earliest_date_in_the_file_not_the_first_row() {
    assert_eq!(selection().day1_weekday, Weekday::Sunday);
}

#[test]
fn k_is_the_day_of_the_launderers_last_pattern_transaction() {
    assert_eq!(selection().cash_out_day, 5);
}

#[test]
fn the_cash_out_is_the_latest_on_day_k_and_the_later_row_on_a_tie() {
    assert_eq!(selection().cash_out_row, 18);
}

#[test]
fn each_clients_accounts_are_its_entitys_accounts_at_the_bank_only() {
    let expected = BTreeMap::from([
        (client("A"), vec![acct("10", "10000000A")]),
        (
            client("B"),
            vec![acct("10", "10000000B"), acct("10", "1000000B2")],
        ),
        (client("C"), vec![acct("10", "10000000C")]),
        (client("D"), vec![acct("10", "10000000D")]),
        (client("E"), vec![acct("10", "10000000E")]),
    ]);
    assert_eq!(selection().client_accounts, expected);
}

#[test]
fn visible_transactions_touch_a_client_account_on_days_1_to_k_in_row_order() {
    assert_eq!(
        rows(&selection().transactions),
        [0, 1, 3, 4, 8, 10, 11, 13, 14, 15, 17, 18, 19, 21, 29, 30]
    );
}

#[test]
fn days_count_from_the_first_date_across_the_month_end_and_minutes_from_midnight() {
    let when: Vec<(u64, u32, u16)> = selection()
        .transactions
        .iter()
        .map(|t| (t.row, t.day, t.minute))
        .collect();
    assert_eq!(
        when,
        [
            (0, 2, 480),
            (1, 1, 555),
            (3, 1, 690),
            (4, 1, 720),
            (8, 2, 840),
            (10, 3, 540),
            (11, 3, 660),
            (13, 4, 510),
            (14, 4, 600),
            (15, 4, 960),
            (17, 5, 870),
            (18, 5, 870),
            (19, 5, 540),
            (21, 5, 1439),
            (29, 1, 960),
            (30, 2, 660),
        ]
    );
}

#[test]
fn labels_come_from_the_is_laundering_column() {
    let labelled: Vec<u64> = selection()
        .transactions
        .iter()
        .filter(|t| t.laundering)
        .map(|t| t.row)
        .collect();
    assert_eq!(labelled, [8, 10, 13, 14, 17, 18, 19]);
}

#[test]
fn a_visible_transaction_keeps_every_column() {
    let s = selection();
    let row4 = s.transactions.iter().find(|t| t.row == 4).unwrap();
    assert_eq!(
        row4,
        &RawTxn {
            row: 4,
            day: 1,
            minute: 720,
            from: acct("10", "10000000E"),
            to: acct("3301", "100000030"),
            amount_paid: 100.0,
            currency_paid: Currency::USD,
            amount_received: 50.0,
            currency_received: Currency::EUR,
            format: PaymentFormat::Wire,
            laundering: false,
        }
    );
}

#[test]
fn hidden_hops_are_the_pattern_rows_without_a_client_up_to_k() {
    // Row 24 is a hop on day 12, after k = 5: left out.
    let s = selection();
    let when: Vec<(u64, u32)> = s.hidden_hops.iter().map(|t| (t.row, t.day)).collect();
    assert_eq!(when, [(7, 2), (23, 4)]);
    assert_eq!(
        s.hidden_hops[1],
        RawTxn {
            row: 23,
            day: 4,
            minute: 540,
            from: acct("3301", "100000031"),
            to: acct("10", "100000010"),
            amount_paid: 580.0,
            currency_paid: Currency::USD,
            amount_received: 580.0,
            currency_received: Currency::USD,
            format: PaymentFormat::Ach,
            laundering: true,
        }
    );
}

#[test]
fn bank_names_cover_every_bank_selected() {
    let expected = BTreeMap::from([
        ("10".to_string(), "UK Bank #10".to_string()),
        ("220".to_string(), "Germany Bank #220".to_string()),
        ("3301".to_string(), "Japan Bank #3301".to_string()),
        ("7".to_string(), "Savings Bank of Nowhere".to_string()),
        ("99".to_string(), "Crytpo Bank #99".to_string()),
    ]);
    assert_eq!(selection().bank_names, expected);
}

#[test]
fn a_selected_bank_the_accounts_file_doesnt_list_is_refused() {
    let line = "Crytpo Bank #99,99,100000099,200000099,Corporation #13\n";
    let err = with_data("HI-Small_accounts.csv", line, "").unwrap_err();
    assert!(
        matches!(&err, ExtractError::BankNotListed(b) if b == "99"),
        "{err}"
    );
}

#[test]
fn the_selection_names_the_scenarios_bank_without_leading_zeros() {
    assert_eq!(selection().bank, "10");
    assert_eq!(
        with_config(r#"bank = "10""#, r#"bank = "0010""#)
            .unwrap()
            .bank,
        "10"
    );
}

#[test]
fn usd_rates_are_the_inverse_median_of_usd_paid_rows_for_the_currencies_used() {
    let rates = selection().usd_rates;
    let currencies: Vec<Currency> = rates.keys().copied().collect();
    assert_eq!(currencies, [Currency::EUR, Currency::GBP, Currency::USD]);
    assert!(approx_eq(rates[&Currency::GBP], 1.25), "{rates:?}");
    assert!(approx_eq(rates[&Currency::EUR], 2.5), "{rates:?}");
    assert!(approx_eq(rates[&Currency::USD], 1.0), "{rates:?}");
}

#[test]
fn leading_zeros_in_the_configs_bank_dont_matter() {
    assert_eq!(
        with_config(r#"bank = "10""#, r#"bank = "0010""#).unwrap(),
        selection()
    );
}

// ── Refusals ────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_cash_out_after_day_10_is_refused() {
    let err = with_config("pattern = 1", "pattern = 0").unwrap_err();
    assert!(matches!(err, ExtractError::CashOutTooLate(12)), "{err}");
}

#[test]
fn a_pattern_without_a_client_is_refused() {
    let err = with_config("pattern = 1", "pattern = 2").unwrap_err();
    assert!(matches!(err, ExtractError::NoLaunderer(2)), "{err}");
}

#[test]
fn a_missing_pattern_is_refused() {
    let err = with_config("pattern = 1", "pattern = 3").unwrap_err();
    assert!(matches!(err, ExtractError::PatternNotFound(3)), "{err}");
}

#[test]
fn two_clients_in_the_pattern_are_refused() {
    let err = with_config(r#"E = "20000000E""#, r#"E = "200000010""#).unwrap_err();
    match err {
        ExtractError::SeveralLaunderers(clients) => {
            assert_eq!(clients, [client("C"), client("E")]);
        }
        other => panic!("{other}"),
    }
}

#[test]
fn an_entity_given_twice_is_refused() {
    let err = with_config(r#"E = "20000000E""#, r#"E = "20000000A""#).unwrap_err();
    assert!(
        matches!(&err, ExtractError::EntityTwice(e) if e == "20000000A"),
        "{err}"
    );
}

#[test]
fn an_entity_without_an_account_at_the_bank_is_refused() {
    let err = with_config(r#"E = "20000000E""#, r#"E = "200000020""#).unwrap_err();
    assert!(
        matches!(&err, ExtractError::NoAccountAtBank { client: c, entity }
            if c == &client("E") && entity == "200000020"),
        "{err}"
    );
}

#[test]
fn an_innocent_client_with_a_laundering_row_outside_the_window_is_refused() {
    let err = with_data(
        "HI-Small_Trans.csv",
        "2022/03/04 00:00,010,10000000A,0220,100000020,120.00,UK Pound,120.00,UK Pound,Cheque,0",
        "2022/03/04 00:00,010,10000000A,0220,100000020,120.00,UK Pound,120.00,UK Pound,Cheque,1",
    )
    .unwrap_err();
    assert!(
        matches!(&err, ExtractError::InnocentHasLaundering(c) if c == &client("A")),
        "{err}"
    );
}

#[test]
fn an_innocent_client_with_a_laundering_row_at_another_bank_is_refused() {
    let err = with_data(
        "HI-Small_Trans.csv",
        "100000040,75.00,US Dollar,75.00,US Dollar,Credit Card,0",
        "100000040,75.00,US Dollar,75.00,US Dollar,Credit Card,1",
    )
    .unwrap_err();
    assert!(
        matches!(&err, ExtractError::InnocentHasLaundering(c) if c == &client("D")),
        "{err}"
    );
}

#[test]
fn a_currency_without_a_usd_rate_is_refused() {
    let err = with_data(
        "HI-Small_Trans.csv",
        "40.00,US Dollar,40.00,US Dollar,Credit Card,0",
        "40.00,Yen,40.00,Yen,Credit Card,0",
    )
    .unwrap_err();
    assert!(
        matches!(err, ExtractError::NoUsdRate(Currency::JPY)),
        "{err}"
    );
}

#[test]
fn a_pattern_line_that_matches_no_transaction_is_refused() {
    let err = with_data(
        "HI-Small_Patterns.txt",
        "800.00,UK Pound,800.00,UK Pound",
        "801.00,UK Pound,801.00,UK Pound",
    )
    .unwrap_err();
    assert!(
        matches!(err, ExtractError::PatternTxnNotFound { line: 10 }),
        "{err}"
    );
}
