//! `disguise` and the time-of-day warp. Hand-worked values: tests/data/EXPECTED.md, "Disguise",
//! and the arithmetic next to each warp check below.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{config_text, data_dir, disguised, select_in};
use extract::{DatasetAccount, Disguise, RawTxn, Selection, TimeWarp, seeded_rng};
use proptest::prelude::*;
use scenario::{Currency, PaymentFormat};

fn selection() -> Selection {
    select_in(&data_dir(), &config_text()).unwrap()
}

fn acct(bank: &str, account: &str) -> DatasetAccount {
    DatasetAccount {
        bank: bank.into(),
        account: account.into(),
    }
}

fn warp(shifts: [i16; 3]) -> TimeWarp {
    TimeWarp::from_shifts(shifts).unwrap()
}

/// Every transaction the disguise covers: the visible ones and the hidden hops.
fn all_txns(s: &Selection) -> impl Iterator<Item = &RawTxn> {
    s.transactions.iter().chain(&s.hidden_hops)
}

/// True if `id` is `prefix` and then eight lowercase Crockford base32 characters.
fn is_opaque(id: &str, prefix: &str) -> bool {
    id.strip_prefix(prefix).is_some_and(|rest| {
        rest.len() == 8
            && rest
                .chars()
                .all(|c| "0123456789abcdefghjkmnpqrstvwxyz".contains(c))
    })
}

// ---- The warp, hand-worked ----------------------------------------------------------------
//
// Shifts [60, -90, 30] put the knots at 00:00 → 0, 06:00 → 420, 12:00 → 630, 18:00 → 1110 and
// 24:00 → 1440. Between knots the map is a straight line, rounded half up.

#[test]
fn a_knot_maps_to_its_shifted_minute() {
    let w = warp([60, -90, 30]);
    assert_eq!(w.apply(0), 0);
    assert_eq!(w.apply(360), 420);
    assert_eq!(w.apply(720), 630);
    assert_eq!(w.apply(1080), 1110);
}

#[test]
fn between_knots_the_warp_is_linear() {
    let w = warp([60, -90, 30]);
    // First piece, slope 420/360: 180 × 7/6 = 210.
    assert_eq!(w.apply(180), 210);
    // Second piece, slope 210/360: 420 + 195 × 7/12 = 533.75 → 534.
    assert_eq!(w.apply(555), 534);
    // Fourth piece, slope 330/360: 1110 + 359 × 11/12 = 1439.08 → 1439.
    assert_eq!(w.apply(1439), 1439);
}

#[test]
fn a_half_minute_rounds_up() {
    // First piece: 3 × 7/6 = 3.5 → 4.
    assert_eq!(warp([60, -90, 30]).apply(3), 4);
}

#[test]
fn where_the_warp_compresses_two_minutes_can_share_one() {
    // Second piece, slope 7/12: 361 → 420.58 → 421, and 362 → 421.17 → 421.
    let w = warp([60, -90, 30]);
    assert_eq!(w.apply(361), 421);
    assert_eq!(w.apply(362), 421);
}

#[test]
fn the_last_minute_of_the_day_stays_on_its_day_at_either_extreme() {
    // All +90: last piece from 1170, slope 270/360: 1170 + 359 × 0.75 = 1439.25 → 1439.
    assert_eq!(warp([90, 90, 90]).apply(1439), 1439);
    // All −90: last piece from 990, slope 450/360: 990 + 359 × 1.25 = 1438.75 → 1439.
    assert_eq!(warp([-90, -90, -90]).apply(1439), 1439);
}

#[test]
fn no_shift_is_the_identity() {
    let w = warp([0, 0, 0]);
    assert_eq!(w.apply(555), 555);
    assert_eq!(w.apply(1439), 1439);
}

#[test]
fn a_knot_moved_more_than_90_minutes_is_refused() {
    assert!(TimeWarp::from_shifts([90, -90, 90]).is_some());
    assert!(TimeWarp::from_shifts([91, 0, 0]).is_none());
    assert!(TimeWarp::from_shifts([0, -91, 0]).is_none());
    assert!(TimeWarp::from_shifts([0, 0, 91]).is_none());
}

// ---- The disguise of the synthetic dataset, hand-worked ------------------------------------

#[test]
fn every_selected_transaction_and_hidden_hop_gets_an_id() {
    let d = disguised(&selection(), 42);
    let rows: Vec<u64> = d.txns.keys().copied().collect();
    let expected = [
        0, 1, 3, 4, 7, 8, 10, 11, 13, 14, 15, 17, 18, 19, 21, 23, 29, 30,
    ];
    assert_eq!(rows, expected);
}

#[test]
fn transaction_ids_sort_in_the_datasets_time_order() {
    let d = disguised(&selection(), 42);
    let by_id: BTreeMap<_, _> = d.txns.iter().map(|(row, id)| (id.clone(), *row)).collect();
    let rows: Vec<u64> = by_id.into_values().collect();
    let expected = [
        1, 3, 4, 29, 0, 7, 30, 8, 10, 11, 13, 23, 14, 15, 19, 17, 18, 21,
    ];
    assert_eq!(rows, expected);
}

#[test]
fn every_account_in_a_transaction_or_hop_gets_an_id() {
    let d = disguised(&selection(), 42);
    let expected: BTreeSet<DatasetAccount> = [
        acct("10", "10000000A"),
        acct("10", "10000000B"),
        acct("10", "1000000B2"),
        acct("10", "10000000C"),
        acct("10", "10000000D"),
        acct("10", "10000000E"),
        acct("10", "10000000F"),
        acct("10", "100000010"),
        acct("220", "100000020"),
        acct("220", "100000021"),
        acct("3301", "100000030"),
        acct("3301", "100000031"),
        acct("7", "100000040"),
        acct("99", "100000099"),
    ]
    .into();
    assert_eq!(
        d.accounts.keys().cloned().collect::<BTreeSet<_>>(),
        expected
    );
}

#[test]
fn a_client_account_with_no_transaction_still_gets_an_id() {
    let mut s = selection();
    let idle = acct("10", "1000000E2");
    s.client_accounts
        .get_mut(&scenario::ClientId::new("E"))
        .unwrap()
        .push(idle.clone());
    assert!(disguised(&s, 42).accounts.contains_key(&idle));
}

#[test]
fn every_bank_gets_an_id() {
    let d = disguised(&selection(), 42);
    let banks: Vec<&str> = d.banks.keys().map(String::as_str).collect();
    assert_eq!(banks, ["10", "220", "3301", "7", "99"]);
}

#[test]
fn ids_are_opaque_tokens() {
    let d = disguised(&selection(), 42);
    assert!(d.txns.values().all(|id| is_opaque(id.as_str(), "txn_")));
    assert!(d.accounts.values().all(|id| is_opaque(id.as_str(), "acc_")));
    assert!(d.banks.values().all(|id| is_opaque(id.as_str(), "bk_")));
}

// ---- Properties -----------------------------------------------------------------------------

const POOL: [(&str, &str); 6] = [
    ("10", "10000000A"),
    ("10", "10000000C"),
    ("10", "1000000X1"),
    ("220", "1000000X2"),
    ("220", "1000000X3"),
    ("7", "1000000X4"),
];

fn raw(row: u64, day: u32, minute: u16, from: usize, to: usize) -> RawTxn {
    RawTxn {
        row,
        day,
        minute,
        from: acct(POOL[from].0, POOL[from].1),
        to: acct(POOL[to].0, POOL[to].1),
        amount_paid: 1.0,
        currency_paid: Currency::USD,
        amount_received: 1.0,
        currency_received: Currency::USD,
        format: PaymentFormat::Ach,
        laundering: false,
    }
}

/// The synthetic selection with its visible transactions replaced by made-up ones: few days
/// and a narrow window of minutes, so that ties and minutes merged by the warp are common.
fn selections() -> impl Strategy<Value = Selection> {
    let txn = (1u32..=3, 500u16..530, 0..POOL.len(), 0..POOL.len());
    prop::collection::vec(txn, 0..40).prop_map(|txns| {
        let mut s = selection();
        s.transactions = txns
            .into_iter()
            .enumerate()
            .map(|(i, (day, minute, from, to))| raw(100 + i as u64, day, minute, from, to))
            .collect();
        s
    })
}

/// Fails unless `w` never decreases and keeps every minute of the day on the day.
fn keeps_order_and_day(w: &TimeWarp) -> Result<(), TestCaseError> {
    let warped: Vec<u16> = (0..1440).map(|m| w.apply(m)).collect();
    prop_assert!(warped.windows(2).all(|p| p[0] <= p[1]), "{w:?} decreases");
    prop_assert!(warped.iter().all(|m| *m < 1440), "{w:?} leaves the day");
    Ok(())
}

fn one_to_one<K, V: Ord>(map: &BTreeMap<K, V>) -> bool {
    map.values().collect::<BTreeSet<_>>().len() == map.len()
}

proptest! {
    #[test]
    fn the_warp_never_reorders_and_keeps_every_minute_on_its_day(seed: u64) {
        keeps_order_and_day(&TimeWarp::random(&mut seeded_rng(seed)))?;
    }

    #[test]
    fn the_warp_moves_no_minute_more_than_90(seed: u64) {
        let w = TimeWarp::random(&mut seeded_rng(seed));
        for m in 0..1440u16 {
            prop_assert!(w.apply(m).abs_diff(m) <= 90, "{w:?} moves {m} too far");
        }
    }

    #[test]
    fn any_allowed_shifts_give_a_warp_that_keeps_order_and_day(
        shifts in [-90i16..=90, -90i16..=90, -90i16..=90],
    ) {
        keeps_order_and_day(&warp(shifts))?;
    }

    #[test]
    fn the_id_maps_are_one_to_one_and_cover_the_selection(s in selections(), seed: u64) {
        let d = disguised(&s, seed);
        prop_assert!(one_to_one(&d.txns) && one_to_one(&d.accounts) && one_to_one(&d.banks));
        let rows: BTreeSet<u64> = all_txns(&s).map(|t| t.row).collect();
        prop_assert_eq!(d.txns.keys().copied().collect::<BTreeSet<_>>(), rows);
        let accounts: BTreeSet<&DatasetAccount> = all_txns(&s)
            .flat_map(|t| [&t.from, &t.to])
            .chain(s.client_accounts.values().flatten())
            .collect();
        prop_assert_eq!(d.accounts.keys().collect::<BTreeSet<_>>(), accounts.clone());
        let banks: BTreeSet<&String> = accounts.iter().map(|a| &a.bank).collect();
        prop_assert_eq!(d.banks.keys().collect::<BTreeSet<_>>(), banks);
    }

    /// The loader orders a scenario by (day, minute, transaction ID). After the disguise that
    /// is still the dataset's (day, minute, row) order, even where the warp merged two minutes.
    #[test]
    fn disguised_order_is_the_datasets_order(s in selections(), seed: u64) {
        let d = disguised(&s, seed);
        let mut dataset: Vec<&RawTxn> = all_txns(&s).collect();
        dataset.sort_by_key(|t| (t.day, t.minute, t.row));
        let mut disguised = dataset.clone();
        disguised.sort_by_key(|t| (t.day, d.warp.apply(t.minute), d.txns[&t.row].clone()));
        let rows = |v: &[&RawTxn]| v.iter().map(|t| t.row).collect::<Vec<_>>();
        prop_assert_eq!(rows(&disguised), rows(&dataset));
    }

    /// Sorted, the 14 account IDs of the synthetic selection would follow the dataset's own
    /// account order with odds 1 in 14!, so this holds for every seed unless IDs leak it.
    #[test]
    fn account_ids_carry_no_dataset_order(seed: u64) {
        let d = disguised(&selection(), seed);
        let ids: Vec<_> = d.accounts.values().collect();
        prop_assert!(!ids.is_sorted(), "account IDs follow dataset account order");
    }

    #[test]
    fn the_same_seed_gives_the_same_disguise(s in selections(), seed: u64) {
        prop_assert_eq!(disguised(&s, seed), disguised(&s, seed));
    }

    #[test]
    fn a_different_seed_gives_a_different_disguise(a: u64, b: u64) {
        prop_assume!(a != b);
        let s = selection();
        let (da, db): (Disguise, Disguise) = (disguised(&s, a), disguised(&s, b));
        prop_assert_ne!(&da.txns, &db.txns);
        prop_assert_ne!(&da.accounts, &db.accounts);
        prop_assert_ne!(&da.banks, &db.banks);
        prop_assert_ne!(&da.warp, &db.warp);
    }
}
