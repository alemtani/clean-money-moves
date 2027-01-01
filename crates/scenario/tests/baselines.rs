//! Heuristic baselines on the fixture. Expected values are worked out by hand in
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Heuristic baselines".

mod common;

use common::fixture_value;
use scenario::baselines::{Baseline, Ranking, rank, rankings};
use scenario::{ClientId, Scenario, from_json};
use serde_json::Value;

fn load(v: &Value) -> Scenario {
    from_json(&v.to_string()).unwrap()
}

fn fixture() -> Scenario {
    load(&fixture_value())
}

/// Scores for clients A to E.
fn scores(baseline: Baseline, day: u8) -> Vec<f64> {
    let r = rank(&fixture(), baseline, day);
    assert_eq!((r.baseline, r.day), (baseline, day));
    let ids: Vec<&str> = r.scores.iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(ids, ["A", "B", "C", "D", "E"]);
    // Rates like 1.1 aren't exact in binary; the values are hand-worked to the cent.
    r.scores
        .iter()
        .map(|(_, s)| (s * 100.0).round() / 100.0)
        .collect()
}

fn top(baseline: Baseline, day: u8) -> Vec<String> {
    let r = rank(&fixture(), baseline, day);
    r.top().iter().map(|c| c.to_string()).collect()
}

#[test]
fn volume_is_the_usd_amount_paid_sent_and_received() {
    assert_eq!(
        scores(Baseline::HighestVolume, 2),
        [2750.0, 2500.0, 2500.0, 2650.0, 3625.0]
    );
    // Day 3: E's t21 counts once, at £1,800 paid (not €2,000 received); t24 counts for A and B.
    // D's school trip adds t38's £8,000 = $10,000 in and t39's A$12,000 = $8,400 out.
    assert_eq!(
        scores(Baseline::HighestVolume, 3),
        [4150.0, 3525.0, 3750.0, 22_375.0, 8137.5]
    );
    // Day 4: t40 and t41 add the same again to D.
    assert_eq!(
        scores(Baseline::HighestVolume, 4),
        [5525.0, 3525.0, 3750.0, 42_100.0, 11_200.0]
    );
}

#[test]
fn cash_is_the_volume_paid_in_cash() {
    assert_eq!(scores(Baseline::MostCash, 2), [2500.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(scores(Baseline::MostCash, 3), [3750.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(scores(Baseline::MostCash, 4), [5000.0, 0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn counterparties_are_other_accounts_including_other_clients() {
    let day2 = [2.0, 1.0, 4.0, 2.0, 4.0];
    // D meets the school (t38) on day 3.
    let day3 = [3.0, 3.0, 4.0, 3.0, 5.0];
    let day4 = [3.0, 3.0, 4.0, 3.0, 6.0];
    assert_eq!(scores(Baseline::MostUniqueCounterparties, 2), day2);
    assert_eq!(scores(Baseline::MostUniqueCounterparties, 3), day3);
    assert_eq!(scores(Baseline::MostUniqueCounterparties, 4), day4);
}

#[test]
fn foreign_counts_transactions_with_a_currency_other_than_home() {
    let day2 = [0.0, 0.0, 0.0, 2.0, 0.0];
    // D's trip payments in AUD: t39 on day 3, t41 on day 4.
    let day3 = [0.0, 0.0, 0.0, 4.0, 2.0];
    let day4 = [0.0, 0.0, 0.0, 6.0, 4.0];
    assert_eq!(scores(Baseline::MostForeignCurrency, 2), day2);
    assert_eq!(scores(Baseline::MostForeignCurrency, 3), day3);
    assert_eq!(scores(Baseline::MostForeignCurrency, 4), day4);
}

/// One-off scores for clients A to E on `day`, on the fixture with `t18` paying `amount`.
fn one_off_with_t18(amount: f64, day: u8) -> Vec<f64> {
    let mut v = fixture_value();
    common::txn(&mut v, "t18")["amount_paid"] = amount.into();
    let r = rank(&load(&v), Baseline::MostOneOffCounterparties, day);
    r.scores.iter().map(|(_, s)| *s).collect()
}

#[test]
fn one_off_is_per_counterparty_and_amount_as_in_the_spike() {
    // Card takings pay A £100 on days 1 and 3 but £120 on day 2: t07 and t18 are one-offs on
    // day 2, and t18 stays one on day 3, while t07 and t28 now repeat.
    assert_eq!(one_off_with_t18(120.0, 2), [2.0, 1.0, 4.0, 0.0, 3.0]);
    assert_eq!(one_off_with_t18(120.0, 3), [2.0, 3.0, 4.0, 2.0, 4.0]);
    // Amounts are compared to the cent: 40p apart differ, a fraction of a penny doesn't.
    assert_eq!(one_off_with_t18(100.4, 2), [2.0, 1.0, 4.0, 0.0, 3.0]);
    assert_eq!(one_off_with_t18(100.004, 2), [0.0, 1.0, 4.0, 0.0, 3.0]);
}

#[test]
fn one_off_counts_transactions_whose_counterparty_and_amount_never_repeat() {
    let day2 = [0.0, 1.0, 4.0, 0.0, 3.0];
    // D's trip deposit and payment (t38, t39) are one-offs on day 3; the balance on day 4
    // (t40, t41) repeats both.
    let day3 = [1.0, 3.0, 4.0, 2.0, 4.0];
    let day4 = [1.0, 3.0, 4.0, 0.0, 5.0];
    assert_eq!(scores(Baseline::MostOneOffCounterparties, 2), day2);
    assert_eq!(scores(Baseline::MostOneOffCounterparties, 3), day3);
    assert_eq!(scores(Baseline::MostOneOffCounterparties, 4), day4);
}

#[test]
fn alerts_count_the_alerts_opened_by_the_day_not_their_updates() {
    // EXPECTED.md, "Alerts": by day 2 each client has one (al_1 to al_5); on day 3 A opens al_6,
    // B al_7 and D al_8 to al_10. E's al_4 is updated every day and still counts once.
    assert_eq!(scores(Baseline::MostAlerts, 2), [1.0, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(scores(Baseline::MostAlerts, 3), [2.0, 2.0, 1.0, 4.0, 1.0]);
    assert_eq!(scores(Baseline::MostAlerts, 4), [2.0, 2.0, 1.0, 4.0, 1.0]);
    assert_eq!(top(Baseline::MostAlerts, 2), ["A", "B", "C", "D", "E"]);
    assert_eq!(top(Baseline::MostAlerts, 3), ["D"]);
}

#[test]
fn top_is_every_client_tied_for_the_highest_score() {
    assert_eq!(top(Baseline::HighestVolume, 2), ["E"]);
    assert_eq!(top(Baseline::MostCash, 3), ["A"]);
    assert_eq!(top(Baseline::MostUniqueCounterparties, 2), ["C", "E"]);
    assert_eq!(top(Baseline::MostUniqueCounterparties, 3), ["E"]);
    assert_eq!(top(Baseline::MostForeignCurrency, 2), ["D"]);
    assert_eq!(top(Baseline::HighestVolume, 3), ["D"]);
    assert_eq!(top(Baseline::MostForeignCurrency, 3), ["D"]);
    assert_eq!(top(Baseline::MostForeignCurrency, 4), ["D"]);
    assert_eq!(top(Baseline::MostOneOffCounterparties, 2), ["C"]);
    assert_eq!(top(Baseline::MostOneOffCounterparties, 3), ["C", "E"]);
}

fn ranking(scores: &[(&str, f64)]) -> Ranking {
    Ranking {
        baseline: Baseline::HighestVolume,
        day: 2,
        scores: scores
            .iter()
            .map(|(c, s)| (ClientId::new(*c), *s))
            .collect(),
    }
}

#[test]
fn a_tie_is_equal_up_to_rounding() {
    let r = ranking(&[("A", 0.1 + 0.2), ("B", 0.3), ("C", 0.2999)]);
    let top: Vec<&str> = r.top().iter().map(|c| c.as_str()).collect();
    assert_eq!(top, ["A", "B"]);
}

#[test]
fn a_top_score_of_zero_picks_nobody() {
    assert!(ranking(&[("A", 0.0), ("B", 0.0)]).top().is_empty());
}

#[test]
fn rankings_cover_every_baseline_on_every_sar_day() {
    let got: Vec<(u8, Baseline)> = rankings(&fixture())
        .iter()
        .map(|r| (r.day, r.baseline))
        .collect();
    let want: Vec<(u8, Baseline)> = [2, 3, 4]
        .into_iter()
        .flat_map(|d| Baseline::ALL.map(|b| (d, b)))
        .collect();
    assert_eq!(got, want);
    assert_eq!(
        rankings(&fixture())[0],
        rank(&fixture(), Baseline::HighestVolume, 2)
    );
}

#[test]
fn sar_days_run_from_day_2_at_the_earliest_to_the_day_before_cash_out() {
    // The fixture's laundering starts on day 1, and day 1 alone gives nothing to compare against:
    // with k = 3 only day 2 is left, with k = 2 none. Only the answer key moves; the rankings don't check the transactions' days.
    let mut v = fixture_value();
    v["answer"]["cash_out_day"] = 3.into();
    let days: Vec<u8> = rankings(&load(&v)).iter().map(|r| r.day).collect();
    assert_eq!(days, [2; 6]);
    v["answer"]["cash_out_day"] = 2.into();
    assert!(rankings(&load(&v)).is_empty());
}

#[test]
fn sar_days_start_on_the_first_laundering_day_when_it_is_after_day_2() {
    // E's laundering starting on day 3 (t21) is the first day to report them; k = 5.
    let mut v = fixture_value();
    v["answer"]["laundering_txns"] = serde_json::json!(["t21", "t22", "t29", "t30", "t36"]);
    let mut days: Vec<u8> = rankings(&load(&v)).iter().map(|r| r.day).collect();
    days.dedup();
    assert_eq!(days, [3, 4]);
}

#[test]
fn names() {
    let names = Baseline::ALL.map(Baseline::name);
    assert_eq!(
        names,
        [
            "highest volume",
            "most cash",
            "most unique counterparties",
            "most foreign currency",
            "most one-off counterparties",
            "most alerts",
        ]
    );
}

#[test]
fn every_baseline_gates_but_most_alerts() {
    let gating: Vec<&str> = Baseline::ALL
        .iter()
        .filter(|b| b.gates())
        .map(|b| b.name())
        .collect();
    assert_eq!(
        gating,
        [
            "highest volume",
            "most cash",
            "most unique counterparties",
            "most foreign currency",
            "most one-off counterparties",
        ]
    );
}
