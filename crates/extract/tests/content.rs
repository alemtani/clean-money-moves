//! Reading `content.toml` and joining it to the selected, disguised data. Hand-worked values:
//! tests/data/EXPECTED.md, "Join", and the rows of HI-Small_Trans.csv named next to each check.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{bank_names, config_text, content, content_path, data_dir, disguised, select_in};
use extract::{
    Content, ContentKey, DatasetAccount, Disguise, ExtractError, Selection, join, parse_content,
    read_content,
};
use scenario::{
    AccountId, Alert, AlertId, AlertRule, AlertUpdate, ClientId, Currency, Holder, Measured,
    PaymentFormat, Scenario, ScenarioId, Typology, Weekday,
};

/// The config's seed.
const SEED: u64 = 42;

fn selection() -> Selection {
    select_in(&data_dir(), &config_text()).unwrap()
}

fn acct(bank: &str, account: &str) -> DatasetAccount {
    DatasetAccount {
        bank: bank.into(),
        account: account.into(),
    }
}

fn client(letter: &str) -> ClientId {
    ClientId::new(letter)
}

/// The synthetic selection, its disguise, and the join with `content` after `edit`.
fn joined_with(edit: impl FnOnce(&mut Content)) -> (Disguise, Result<Scenario, ExtractError>) {
    let s = selection();
    let d = disguised(&s, SEED);
    let mut c = content();
    edit(&mut c);
    let joined = join(&s, &d, &c);
    (d, joined)
}

fn joined() -> (Disguise, Scenario) {
    let (d, s) = joined_with(|_| {});
    (d, s.unwrap())
}

/// The join refuses the content after `edit`, listing exactly these entries.
#[track_caller]
fn mismatch(edit: impl FnOnce(&mut Content), missing: &[ContentKey], unmatched: &[ContentKey]) {
    match joined_with(edit).1 {
        Err(ExtractError::ContentMismatch {
            missing: m,
            unmatched: u,
        }) => {
            assert_eq!(m, missing, "missing");
            assert_eq!(u, unmatched, "unmatched");
        }
        other => panic!("expected a content mismatch, got {other:?}"),
    }
}

fn counterparty(bank: &str, account: &str) -> ContentKey {
    ContentKey::Counterparty(acct(bank, account))
}

// ---- Reading -------------------------------------------------------------------------------

#[test]
fn content_toml_gives_every_section() {
    let c = content();
    assert_eq!(c.id, ScenarioId::new("synthetic"));
    assert_eq!(c.version, 1);
    assert_eq!(c.case.title, "Five on Synthetic Street");
    assert_eq!(c.bank_names, bank_names());
    let letters: Vec<&str> = c.clients.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(letters, ["A", "B", "C", "D", "E"]);
    assert_eq!(c.counterparties["220"]["100000021"], "Hafen Logistik");
    assert_eq!(
        c.counterparties.values().map(BTreeMap::len).sum::<usize>(),
        8
    );
    assert_eq!(c.references[&21], "Software");
    assert_eq!(c.references.len(), 16);
    assert_eq!(c.debrief.decoys.len(), 2);
    assert_eq!(c.debrief.reasons.len(), 5);
    assert_eq!(c.debrief.reasons[4].samples.vague, ["something's off"]);
    assert_eq!(c.debrief.walkthrough[1].day, 3);
}

#[test]
fn read_content_reads_the_file() {
    assert_eq!(read_content(&content_path()).unwrap(), content());
}

#[test]
fn a_missing_content_file_is_an_io_error() {
    let missing = data_dir().join("no-such-content.toml");
    assert!(matches!(
        read_content(&missing),
        Err(ExtractError::Io { path, .. }) if path == missing
    ));
}

#[test]
fn a_guide_reaches_the_answer_key_and_a_ranked_case_has_none() {
    assert_eq!(joined().1.answer.guide, None);
    let mut text = std::fs::read_to_string(content_path()).unwrap();
    text.push_str(
        r#"
[guide]
takeaways = [{ title = "Look again", text = "Twice is routine." }]

[[guide.days]]
day = 2

[[guide.days.steps]]
through_day = 2
title = "Welcome"
text = ["Press on."]
button = "Start"
"#,
    );
    let guided = parse_content(&text).unwrap();
    let (_, joined) = joined_with(|c| *c = guided);
    let guide = joined.unwrap().answer.guide.expect("the content's guide");
    assert_eq!(guide.days[0].steps[0].title, "Welcome");
    assert_eq!(guide.takeaways[0].title, "Look again");
}

#[test]
fn an_unknown_key_is_refused() {
    let text = std::fs::read_to_string(content_path()).unwrap();
    let edited = text.replacen("version = 1", "version = 1\nseed = 42", 1);
    assert!(matches!(
        parse_content(&edited),
        Err(ExtractError::Content(e)) if e.contains("seed")
    ));
}

#[test]
fn a_reference_keyed_by_anything_but_a_row_is_refused() {
    let text = std::fs::read_to_string(content_path()).unwrap();
    let edited = text.replacen("0 = \"Paper order 12\"", "r0 = \"Paper order 12\"", 1);
    assert!(matches!(
        parse_content(&edited),
        Err(ExtractError::Content(_))
    ));
}

// ---- The join: the case ----------------------------------------------------------------------

#[test]
fn the_case_comes_from_content_and_the_players_bank() {
    let (d, s) = joined();
    assert_eq!(s.format_version, 7);
    assert_eq!(s.id, ScenarioId::new("synthetic"));
    assert_eq!(s.version, 1);
    assert_eq!(s.case.title, "Five on Synthetic Street");
    assert_eq!(
        s.case.briefing,
        "One of your five clients is moving money for someone else. Find them first."
    );
    assert_eq!(s.case.bank, d.banks["10"]);
    assert_eq!(s.case.country, "United Kingdom");
    assert_eq!(s.case.home_currency, Currency::GBP);
    assert_eq!(s.case.day1_weekday, Weekday::Sunday);
    assert_eq!(s.rules.max_sars, 2);
}

#[test]
fn every_bank_is_listed_by_id_with_its_name_and_country() {
    let (d, s) = joined();
    let expected = [
        ("10", "Ashgrove Bank", "United Kingdom"),
        ("220", "Rheinwald Bank", "Germany"),
        ("3301", "Sakuragi Bank", "Japan"),
        ("7", "Prairie Savings", "United States"),
        ("99", "Coinvault", "Crypto"),
    ];
    let mut want: Vec<(String, &str, &str)> = expected
        .iter()
        .map(|(b, name, country)| (d.banks[*b].to_string(), *name, *country))
        .collect();
    want.sort();
    let got: Vec<(String, &str, &str)> = s
        .banks
        .iter()
        .map(|b| (b.id.to_string(), b.name.as_str(), b.country.as_str()))
        .collect();
    assert_eq!(got, want);
}

// ---- The join: accounts ----------------------------------------------------------------------

/// What an account should hold: a client's letter or a counterparty's name.
fn holder(h: &str) -> Holder {
    if h.len() == 1 {
        Holder::Client { client: client(h) }
    } else {
        Holder::External { name: h.into() }
    }
}

/// The accounts `got` lists, checked in ID order against `expected` (bank, account, holder).
#[track_caller]
fn assert_accounts(d: &Disguise, got: &[scenario::Account], expected: &[(&str, &str, &str)]) {
    let ids: Vec<&AccountId> = got.iter().map(|a| &a.id).collect();
    assert!(ids.is_sorted(), "accounts in ID order");
    let mut want: Vec<scenario::Account> = expected
        .iter()
        .map(|(bank, account, h)| {
            let a = acct(bank, account);
            scenario::Account {
                id: d.accounts[&a].clone(),
                bank: d.banks[*bank].clone(),
                number: d.account_numbers[&a].clone(),
                holder: holder(h),
            }
        })
        .collect();
    want.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(got, want);
}

#[test]
fn public_accounts_are_the_clients_and_the_visible_counterparties() {
    let (d, s) = joined();
    assert_accounts(
        &d,
        &s.accounts,
        &[
            ("10", "10000000A", "A"),
            ("10", "10000000B", "B"),
            ("10", "1000000B2", "B"),
            ("10", "10000000C", "C"),
            ("10", "10000000D", "D"),
            ("10", "10000000E", "E"),
            ("10", "10000000F", "Fenwick Bakery"),
            ("220", "100000020", "Rheinwald Paper"),
            ("220", "100000021", "Hafen Logistik"),
            ("3301", "100000030", "Sakura Tea Co"),
            ("3301", "100000031", "Minato Trading"),
            ("7", "100000040", "Nowhere Freight"),
            ("99", "100000099", "Coinvault Wallet"),
        ],
    );
}

#[test]
fn an_account_only_in_hidden_hops_is_hidden() {
    // `100000010` at our own bank is only in row 23, a hop.
    let (d, s) = joined();
    assert_accounts(
        &d,
        &s.answer.hidden_accounts,
        &[("10", "100000010", "Ledgerline Ltd")],
    );
}

#[test]
fn clients_are_in_letter_order_whatever_the_contents_order() {
    let (_, s) = joined_with(|c| c.clients.reverse());
    let s = s.unwrap();
    let c = content();
    assert_eq!(s.clients, c.clients);
}

// ---- The join: transactions ------------------------------------------------------------------

/// The visible rows in the dataset's (day, minute, row) order, which is ID order: row, day,
/// dataset minute, from, to (`bank/account`, or a client's account at bank 10 by its letter)
/// and reference.
const VISIBLE: [(u64, u8, u16, &str, &str, &str); 16] = [
    (1, 1, 555, "A", "220/100000020", "Paper order 11"),
    (3, 1, 690, "B", "10/1000000B2", "Move to savings"),
    (4, 1, 720, "E", "3301/100000030", "Tea, first shipment"),
    (29, 1, 960, "220/100000021", "B", "Rent, unit 4"),
    (0, 2, 480, "A", "220/100000020", "Paper order 12"),
    (30, 2, 660, "D", "220/100000020", "Paper order 13"),
    (8, 2, 840, "99/100000099", "C", "Cash deposit"),
    (10, 3, 540, "220/100000020", "C", "Card stock"),
    (11, 3, 660, "10/10000000F", "A", "Bread for the studio"),
    (13, 4, 510, "220/100000021", "C", "Card stock, rare"),
    (14, 4, 600, "3301/100000030", "C", "Card stock, boxed"),
    (15, 4, 960, "C", "B", "Shop rent share"),
    (19, 5, 540, "C", "3301/100000031", "Consignment"),
    (17, 5, 870, "C", "7/100000040", "Freight"),
    (18, 5, 870, "C", "220/100000021", "Stock return"),
    (21, 5, 1439, "D", "220/100000020", "Software"),
];

/// The disguised ID of an account written as in [`VISIBLE`].
fn account_id(d: &Disguise, written: &str) -> AccountId {
    let a = match written.split_once('/') {
        Some((bank, account)) => acct(bank, account),
        None => acct("10", &format!("10000000{written}")),
    };
    d.accounts[&a].clone()
}

#[test]
fn transactions_are_the_visible_rows_in_id_order_with_warped_minutes_and_references() {
    let (d, s) = joined();
    let ids: Vec<_> = s.transactions.iter().map(|t| &t.id).collect();
    assert!(ids.is_sorted(), "transactions in ID order");
    assert_eq!(s.transactions.len(), VISIBLE.len());
    for (t, (row, day, minute, from, to, reference)) in s.transactions.iter().zip(VISIBLE) {
        assert_eq!(t.id, d.txns[&row], "row {row}");
        assert_eq!(t.day, day, "row {row}");
        assert_eq!(t.minute, d.warp.apply(minute), "row {row}");
        let ends = (account_id(&d, from), account_id(&d, to));
        assert_eq!((t.from.clone(), t.to.clone()), ends, "row {row}");
        assert_eq!(t.reference, reference, "row {row}");
    }
}

#[test]
fn transactions_keep_their_amounts_currencies_and_format() {
    let (d, s) = joined();
    let txn = |row: u64| {
        s.transactions
            .iter()
            .find(|t| t.id == d.txns[&row])
            .unwrap()
    };
    // Row 4: 100.00 USD paid, 50.00 EUR received, by wire.
    let t = txn(4);
    assert_eq!((t.amount_paid, t.currency_paid), (100.0, Currency::USD));
    assert_eq!(
        (t.amount_received, t.currency_received),
        (50.0, Currency::EUR)
    );
    assert_eq!(t.format, PaymentFormat::Wire);
    // Row 8: 3000.00 USD in cash.
    let t = txn(8);
    assert_eq!((t.amount_paid, t.amount_received), (3000.0, 3000.0));
    assert_eq!(t.format, PaymentFormat::Cash);
}

#[test]
fn blank_text_is_kept_for_lint_to_refuse() {
    let (d, s) = joined_with(|c| {
        c.references.insert(0, String::new());
        c.counterparties
            .get_mut("220")
            .unwrap()
            .insert("100000020".into(), " ".into());
    });
    let s = s.unwrap();
    let t = s.transactions.iter().find(|t| t.id == d.txns[&0]).unwrap();
    assert_eq!(t.reference, "");
    let a = s.account(&d.accounts[&acct("220", "100000020")]).unwrap();
    assert_eq!(a.holder, Holder::External { name: " ".into() });
}

#[test]
fn usd_rates_are_the_selections() {
    let (_, s) = joined();
    let want = BTreeMap::from([
        (Currency::EUR, 2.5),
        (Currency::GBP, 1.25),
        (Currency::USD, 1.0),
    ]);
    assert_eq!(s.usd_rates, want);
}

// ---- The join: the answer key ----------------------------------------------------------------

#[test]
fn the_answer_names_the_launderer_the_cash_out_and_the_labelled_visible_rows() {
    let (d, s) = joined();
    assert_eq!(s.answer.launderer, client("C"));
    assert_eq!(s.answer.cash_out_day, 5);
    assert_eq!(s.answer.cash_out_txn, d.txns[&18]);
    let laundering: BTreeSet<_> = [8, 10, 13, 14, 17, 18, 19]
        .iter()
        .map(|row| d.txns[row].clone())
        .collect();
    assert_eq!(s.answer.laundering_txns, laundering);
    assert_eq!(s.answer.typology, Typology::GatherScatter);
}

#[test]
fn hidden_hops_are_in_dataset_order_with_warped_minutes() {
    let (d, s) = joined();
    let a = |bank, account| d.accounts[&acct(bank, account)].clone();
    let hop = |day, minute, from, to, amount| scenario::HiddenHop {
        day,
        minute: d.warp.apply(minute),
        from,
        to,
        amount_paid: amount,
        currency_paid: Currency::USD,
        format: PaymentFormat::Ach,
    };
    let want = vec![
        // Row 7, day 2 10:30.
        hop(2, 630, a("7", "100000040"), a("220", "100000020"), 900.0),
        // Row 23, day 4 09:00. Row 24, on day 12 after k = 5, isn't selected.
        hop(4, 540, a("3301", "100000031"), a("10", "100000010"), 580.0),
    ];
    assert_eq!(s.answer.hidden_hops, want);
}

#[test]
fn the_debrief_text_comes_from_content() {
    let (_, s) = joined();
    let c = content().debrief;
    assert_eq!(s.answer.typology_text, c.typology_text);
    assert_eq!(s.answer.launderer_text, c.launderer_text);
    assert_eq!(s.answer.walkthrough, c.walkthrough);
    assert_eq!(s.answer.report_from_day, 4);
    assert_eq!(s.answer.decoys, c.decoys);
    assert_eq!(s.answer.reasons, c.reasons);
}

// ---- The join's refusals ---------------------------------------------------------------------

#[test]
fn a_client_missing_from_content_is_refused() {
    mismatch(
        |c| c.clients.retain(|c| c.id != client("E")),
        &[ContentKey::Client(client("E"))],
        &[],
    );
}

#[test]
fn a_client_the_config_doesnt_have_is_refused() {
    mismatch(
        |c| {
            let mut g = c.clients[0].clone();
            g.id = client("G");
            c.clients.push(g);
        },
        &[],
        &[ContentKey::Client(client("G"))],
    );
}

#[test]
fn a_counterparty_only_in_hidden_hops_still_needs_a_name() {
    mismatch(
        |c| {
            c.counterparties.get_mut("10").unwrap().remove("100000010");
        },
        &[counterparty("10", "100000010")],
        &[],
    );
}

#[test]
fn a_counterparty_in_no_selected_row_matches_nothing() {
    // D's `1000000D2` at bank 220 is only in row 5, which isn't selected.
    mismatch(
        |c| {
            let at_220 = c.counterparties.get_mut("220").unwrap();
            at_220.insert("1000000D2".into(), "Dunmore Abroad".into());
        },
        &[],
        &[counterparty("220", "1000000D2")],
    );
}

#[test]
fn a_client_account_is_not_a_counterparty() {
    mismatch(
        |c| {
            let at_10 = c.counterparties.get_mut("10").unwrap();
            at_10.insert("10000000A".into(), "Ada Quill".into());
        },
        &[],
        &[counterparty("10", "10000000A")],
    );
}

#[test]
fn a_bank_written_with_leading_zeros_matches_nothing() {
    mismatch(
        |c| {
            let at_7 = c.counterparties.remove("7").unwrap();
            c.counterparties.insert("007".into(), at_7);
        },
        &[counterparty("7", "100000040")],
        &[counterparty("007", "100000040")],
    );
}

#[test]
fn a_visible_row_without_a_reference_is_refused() {
    mismatch(
        |c| {
            c.references.remove(&21);
        },
        &[ContentKey::Reference(21)],
        &[],
    );
}

#[test]
fn a_reference_for_a_hidden_hop_or_an_unselected_row_matches_nothing() {
    // Row 7 is a hop; row 22 is A's on day 6, after k.
    mismatch(
        |c| {
            c.references.insert(7, "Freight".into());
            c.references.insert(22, "Paper order 13".into());
        },
        &[],
        &[ContentKey::Reference(7), ContentKey::Reference(22)],
    );
}

#[test]
fn every_mismatch_is_listed_at_once_in_key_order() {
    mismatch(
        |c| {
            c.references.remove(&3);
            c.references.insert(7, "Freight".into());
            c.clients.retain(|c| c.id != client("B"));
            c.counterparties.remove("99");
        },
        &[
            ContentKey::Client(client("B")),
            counterparty("99", "100000099"),
            ContentKey::Reference(3),
        ],
        &[ContentKey::Reference(7)],
    );
}

#[test]
fn a_mismatch_says_what_is_missing_and_what_matches_nothing() {
    let both = ExtractError::ContentMismatch {
        missing: vec![
            ContentKey::Client(client("E")),
            counterparty("10", "100000010"),
            ContentKey::Reference(21),
        ],
        unmatched: vec![ContentKey::Reference(7)],
    };
    assert_eq!(
        both.to_string(),
        "content: no entry for client E, counterparty 10/100000010, reference for row 21; \
         entries that match nothing: reference for row 7"
    );
    let missing_only = ExtractError::ContentMismatch {
        missing: vec![ContentKey::Reference(21)],
        unmatched: vec![],
    };
    assert_eq!(
        missing_only.to_string(),
        "content: no entry for reference for row 21"
    );
    let unmatched_only = ExtractError::ContentMismatch {
        missing: vec![],
        unmatched: vec![ContentKey::Client(client("G"))],
    };
    assert_eq!(
        unmatched_only.to_string(),
        "content: entries that match nothing: client G"
    );
}

// ---- The join: alerts ------------------------------------------------------------------------

/// An alert update, from dataset rows: its minute is the last row's, through the warp.
fn update(d: &Disguise, day: u8, rows: &[u64], minute: u16, measured: Measured) -> AlertUpdate {
    AlertUpdate {
        day,
        minute: d.warp.apply(minute),
        txns: rows.iter().map(|row| d.txns[row].clone()).collect(),
        measured,
    }
}

/// Activity above expected profile, in USD: money in and out against the card's.
fn profile(money_in: f64, expected_in: f64, money_out: f64, expected_out: f64) -> Measured {
    Measured::AboveExpectedProfile {
        money_in_usd: money_in,
        expected_in_usd: expected_in,
        money_out_usd: money_out,
        expected_out_usd: expected_out,
    }
}

#[test]
fn the_synthetic_data_alerts_every_client_on_its_profile_by_day_2() {
    // Rulebook 2. Cards in GBP at $1.25: A in $25 / out $12.50, B $375 / $125, C $250 /
    // $187.50, D $500 / $62.50, E $625 / $62.50; a day breaches above 150% of either. No other
    // rule fires: no client reaches $10,000 a day, 3 round amounts in 3 days (C's rows 8 and 10
    // only), 3 similar ones, or 5 counterparties one way.
    let (d, s) = joined();
    assert_eq!(s.rulebook_version, 2);
    let alert = |id: &str, letter: &str, updates| Alert {
        id: AlertId::new(id),
        client: client(letter),
        rule: AlertRule::AboveExpectedProfile,
        updates,
    };
    let (a, b, c, dd, e) = (
        |i, o| profile(i, 25.0, o, 12.5),
        |i, o| profile(i, 375.0, o, 125.0),
        |i, o| profile(i, 250.0, o, 187.5),
        |i, o| profile(i, 500.0, o, 62.5),
        |i, o| profile(i, 625.0, o, 62.5),
    );
    assert_eq!(
        s.alerts,
        vec![
            // Day 1, in time order: A at 09:15, E at 12:00, B at 16:00.
            alert(
                "al_1",
                "A",
                vec![
                    update(&d, 1, &[1], 555, a(0.0, 150.0)),
                    update(&d, 2, &[0], 480, a(0.0, 150.0)),
                    // £41 in from Fenwick Bakery: $51.25.
                    update(&d, 3, &[11], 660, a(51.25, 0.0)),
                ]
            ),
            alert("al_2", "E", vec![update(&d, 1, &[4], 720, e(0.0, 100.0))]),
            alert("al_3", "B", vec![update(&d, 1, &[29], 960, b(625.0, 0.0))]),
            // Day 2: D at 11:00, C at 14:00. D's $40 on day 5 is under $93.75.
            alert("al_4", "D", vec![update(&d, 2, &[30], 660, dd(0.0, 125.0))]),
            alert(
                "al_5",
                "C",
                vec![
                    update(&d, 2, &[8], 840, c(3000.0, 0.0)),
                    update(&d, 3, &[10], 540, c(1000.0, 0.0)),
                    // Out $60 (row 15) is under $281.25, so only money in.
                    update(&d, 4, &[13, 14], 600, c(2100.0, 60.0)),
                    update(&d, 5, &[19, 17, 18], 870, c(0.0, 1950.0)),
                ]
            ),
        ]
    );
}

#[test]
fn the_join_stores_the_alerts_the_rulebook_raises() {
    // Row 14 made £8,000 = $10,000 and row 17 $9,700. Day 5 measures days 4 and 5 for C:
    // $1,100 + $10,000 = $11,100 in (rows 13, 14); after them, $60 + $600 + $9,700 + $650 =
    // $11,010 out (rows 15, 19, 17, 18), 99%. Days 3 and 4 only reach $12,100 in against $60 out.
    let mut selection = selection();
    for t in &mut selection.transactions {
        match t.row {
            14 => (t.amount_paid, t.amount_received) = (8000.0, 8000.0),
            17 => (t.amount_paid, t.amount_received) = (9700.0, 9700.0),
            _ => {}
        }
    }
    let d = disguised(&selection, SEED);
    let s = join(&selection, &d, &content()).unwrap();
    let rapid: Vec<&Alert> = s
        .alerts
        .iter()
        .filter(|a| a.rule == AlertRule::RapidMovement)
        .collect();
    assert_eq!(rapid.len(), 1);
    assert_eq!(rapid[0].client, client("C"));
    assert_eq!(
        rapid[0].updates,
        // Row 18 is the last in time order: it ties row 17 at 14:30 and comes later.
        vec![update(
            &d,
            5,
            &[13, 14, 15, 19, 17, 18],
            870,
            Measured::RapidMovement {
                money_in_usd: 11_100.0,
                money_out_usd: 11_010.0,
            }
        )]
    );
}
