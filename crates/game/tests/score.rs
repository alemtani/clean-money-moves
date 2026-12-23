//! The score on the fixture (PRD §3.6, DESIGN.md §6.1). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Scoring": *k* = 5, so D = 4 and N = 3, the player
//! decides on days 2–4 with two SARs, max = 10N = 30, and the launderer is E. One case moves the
//! cash-out a day later, to see N and the brackets follow *k*.

mod common;

use common::{fixture, opening_on_day_3};
use game::view::{Bracket, BracketRow, ClientPoints, PointsRule, Score};
use game::{
    Action, Decided, Decision, DecisionKind, Game, apply, bracket, brackets, credit_of, graded,
    replay, score,
};
use proptest::prelude::*;
use scenario::{ClientId, Day};

fn decision(client: &str, decision: DecisionKind) -> Decision {
    Decision {
        client: ClientId::new(client),
        decision,
        reason: format!("{decision:?} {client}"),
    }
}

fn close(client: &str) -> Decision {
    decision(client, DecisionKind::Close)
}

fn sar(client: &str) -> Decision {
    decision(client, DecisionKind::Sar)
}

fn end_day(decisions: &[Decision]) -> Action {
    Action::EndDay {
        decisions: decisions.to_vec(),
    }
}

fn edd() -> Action {
    end_day(&[])
}

fn play(actions: &[Action]) -> Game {
    replay(fixture(), actions).expect("every action is legal")
}

/// Every graded decision's credit is 1.
fn sure(_: &Decided) -> f64 {
    1.0
}

fn caught(attempt: u8, day: Day, floor: u32) -> BracketRow {
    BracketRow {
        bracket: Bracket::Caught { attempt, day },
        floor,
    }
}

fn not_caught() -> BracketRow {
    BracketRow {
        bracket: Bracket::NotCaught,
        floor: 0,
    }
}

fn points(client: &str, rule: PointsRule, points: f64) -> ClientPoints {
    ClientPoints {
        client: ClientId::new(client),
        rule,
        points,
    }
}

fn open(client: &str) -> ClientPoints {
    points(client, PointsRule::OpenInnocent, 3.0)
}

fn closed(client: &str, day: Day, days_left: u8, credit: f64, earns: f64) -> ClientPoints {
    let rule = PointsRule::ClosedInnocent {
        day,
        days_left,
        credit,
    };
    points(client, rule, earns)
}

fn the_score(clients: Vec<ClientPoints>, earned: f64, total: u32) -> Score {
    Score {
        decision_days: 3,
        clients,
        earned,
        max: 30.0,
        total,
    }
}

/// `actual` equals `expected`, with points and credits within rounding.
fn assert_score(actual: &Score, expected: &Score) {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let rounded = |s: &Score| {
        let mut s = s.clone();
        s.earned = (s.earned * 1e6).round() / 1e6;
        for c in &mut s.clients {
            c.points = (c.points * 1e6).round() / 1e6;
        }
        s
    };
    assert!(
        near(actual.earned, expected.earned) && rounded(actual) == rounded(expected),
        "{actual:#?}\nwas expected to be\n{expected:#?}"
    );
}

// ── Brackets ────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_fixture_has_six_brackets_100_points_apart_highest_first() {
    assert_eq!(
        brackets(fixture()),
        vec![
            caught(1, 2, 500),
            caught(1, 3, 400),
            caught(1, 4, 300),
            caught(2, 3, 200),
            caught(2, 4, 100),
            not_caught(),
        ]
    );
}

#[test]
fn a_game_still_playing_has_no_bracket_or_score() {
    let game = play(&[end_day(&[close("A")])]);
    assert_eq!(bracket(fixture(), &game), None);
    assert_eq!(score(fixture(), &game, sure), None);
}

// ── PRD §3.6's worked example ───────────────────────────────────────────────────────────────

#[test]
fn the_worked_example_scores_164() {
    let game = play(&[
        end_day(&[close("B")]),
        end_day(&[close("C"), sar("D")]),
        end_day(&[sar("E")]),
    ]);
    let credit = |d: &Decided| match d.client.as_str() {
        "B" => 1.0,
        "C" => 0.5,
        "E" => 1.0,
        other => panic!("{other} has no graded decision"),
    };
    assert_eq!(bracket(fixture(), &game), Some(caught(2, 4, 100)));
    let expected = the_score(
        vec![
            open("A"),
            closed("B", 2, 3, 1.0, 6.0),
            closed("C", 3, 2, 0.5, 4.5),
            points("D", PointsRule::SarOnInnocent { day: 3 }, 0.0),
            points(
                "E",
                PointsRule::Caught {
                    day: 4,
                    credit: 1.0,
                },
                6.0,
            ),
        ],
        19.5,
        164,
    );
    assert_score(&score(fixture(), &game, credit).unwrap(), &expected);
}

// ── Credit bands ────────────────────────────────────────────────────────────────────────────

#[test]
fn a_probability_below_0_3_earns_no_credit() {
    for p in [0.0, 0.1, 0.29, 0.299_999] {
        assert_eq!(credit_of(p), 0.0, "{p}");
    }
}

#[test]
fn a_probability_from_0_3_to_below_0_7_earns_half_credit() {
    for p in [0.3, 0.45, 0.5, 0.69, 0.699_999] {
        assert_eq!(credit_of(p), 0.5, "{p}");
    }
}

#[test]
fn a_probability_from_0_7_earns_full_credit() {
    for p in [0.7, 0.71, 0.95, 1.0] {
        assert_eq!(credit_of(p), 1.0, "{p}");
    }
}

// ── One game in each bracket ────────────────────────────────────────────────────────────────

/// E caught on `day`: 2N × p, whatever the day, with N = 3.
fn caught_e(day: Day, credit: f64) -> ClientPoints {
    let rule = PointsRule::Caught { day, credit };
    points("E", rule, 6.0 * credit)
}

/// Bracket and total, with every credit 1.
fn bracket_and_total(actions: &[Action]) -> (BracketRow, u32) {
    let game = play(actions);
    let total = score(fixture(), &game, sure).unwrap().total;
    (bracket(fixture(), &game).unwrap(), total)
}

#[test]
fn deciding_everyone_rightly_on_day_2_with_sure_reasons_scores_the_top_599() {
    let game = play(&[end_day(&[
        close("A"),
        close("B"),
        close("C"),
        close("D"),
        sar("E"),
    ])]);
    assert_eq!(bracket(fixture(), &game), Some(caught(1, 2, 500)));
    let expected = the_score(
        vec![
            closed("A", 2, 3, 1.0, 6.0),
            closed("B", 2, 3, 1.0, 6.0),
            closed("C", 2, 3, 1.0, 6.0),
            closed("D", 2, 3, 1.0, 6.0),
            caught_e(2, 1.0),
        ],
        30.0,
        599,
    );
    assert_score(&score(fixture(), &game, sure).unwrap(), &expected);
}

#[test]
fn a_first_sar_on_e_on_day_3_scores_459() {
    // A–D open: 4 × 3 = 12, E: 2N × p = 6. 400 + ⌊99 × 18 ÷ 30⌋ = 400 + ⌊59.4⌋.
    assert_eq!(
        bracket_and_total(&[edd(), end_day(&[sar("E")])]),
        (caught(1, 3, 400), 459)
    );
}

#[test]
fn a_first_sar_on_e_on_day_4_scores_359() {
    // A–D open: 12, E: 6, the same as on day 3: only the bracket is lower.
    // 300 + ⌊99 × 18 ÷ 30⌋ = 300 + ⌊59.4⌋.
    assert_eq!(
        bracket_and_total(&[edd(), edd(), end_day(&[sar("E")])]),
        (caught(1, 4, 300), 359)
    );
}

#[test]
fn a_second_sar_on_e_on_day_3_scores_249() {
    // C cleared: 0, A, B, D open: 9, E: 6. 200 + ⌊99 × 15 ÷ 30⌋ = 200 + ⌊49.5⌋.
    assert_eq!(
        bracket_and_total(&[end_day(&[sar("C")]), end_day(&[sar("E")])]),
        (caught(2, 3, 200), 249)
    );
}

#[test]
fn a_catch_with_a_reason_graded_0_earns_nothing_for_e_but_keeps_its_bracket() {
    let game = play(&[end_day(&[sar("C")]), edd(), end_day(&[sar("E")])]);
    let unsure = |_: &Decided| 0.0;
    assert_eq!(bracket(fixture(), &game), Some(caught(2, 4, 100)));
    // A, B, D open: 9. 100 + ⌊99 × 9 ÷ 30⌋ = 100 + ⌊29.7⌋.
    let expected = the_score(
        vec![
            open("A"),
            open("B"),
            points("C", PointsRule::SarOnInnocent { day: 2 }, 0.0),
            open("D"),
            caught_e(4, 0.0),
        ],
        9.0,
        129,
    );
    assert_score(&score(fixture(), &game, unsure).unwrap(), &expected);
}

#[test]
fn giving_up_on_day_2_scores_half_points_for_every_innocent_client_39() {
    let game = play(&[Action::GiveUp {}]);
    assert_eq!(bracket(fixture(), &game), Some(not_caught()));
    // A–D open: 12. 0 + ⌊99 × 12 ÷ 30⌋ = ⌊39.6⌋.
    let expected = the_score(
        vec![
            open("A"),
            open("B"),
            open("C"),
            open("D"),
            points("E", PointsRule::LaundererOpen, 0.0),
        ],
        12.0,
        39,
    );
    assert_score(&score(fixture(), &game, sure).unwrap(), &expected);
}

#[test]
fn closing_e_scores_nothing_for_e_and_is_not_caught() {
    let game = play(&[end_day(&[close("E")]), edd(), edd()]);
    assert_eq!(bracket(fixture(), &game), Some(not_caught()));
    let expected = the_score(
        vec![
            open("A"),
            open("B"),
            open("C"),
            open("D"),
            points("E", PointsRule::ClosedLaunderer { day: 2 }, 0.0),
        ],
        12.0,
        39,
    );
    assert_score(&score(fixture(), &game, sure).unwrap(), &expected);
}

#[test]
fn running_out_of_sars_scores_19() {
    // C and A cleared: 0, B and D open: 6, E: 0. ⌊99 × 6 ÷ 30⌋ = ⌊19.8⌋.
    assert_eq!(
        bracket_and_total(&[end_day(&[sar("C")]), end_day(&[sar("A")])]),
        (not_caught(), 19)
    );
}

#[test]
fn closes_on_the_last_day_still_count_when_the_money_is_gone() {
    // A and B closed on day 4: 3 + 1 × 2 ÷ 2 = 4 each, C and D open: 6. 14 → ⌊46.2⌋.
    assert_eq!(
        bracket_and_total(&[edd(), edd(), end_day(&[close("A"), close("B")])]),
        (not_caught(), 46)
    );
}

// ── A longer case ───────────────────────────────────────────────────────────────────────────

/// The fixture with its cash-out a day later, *k* = 6: D = 5, N = 4, max = 10N = 40.
fn a_day_longer() -> scenario::Scenario {
    let mut longer = fixture().clone();
    longer.answer.cash_out_day = 6;
    longer
}

#[test]
fn a_longer_case_has_more_brackets() {
    assert_eq!(
        brackets(&a_day_longer()),
        vec![
            caught(1, 2, 700),
            caught(1, 3, 600),
            caught(1, 4, 500),
            caught(1, 5, 400),
            caught(2, 3, 300),
            caught(2, 4, 200),
            caught(2, 5, 100),
            not_caught(),
        ]
    );
}

#[test]
fn a_longer_case_scores_on_its_own_n() {
    let longer = a_day_longer();
    let game = replay(&longer, &[end_day(&[sar("E")])]).unwrap();
    // A–D open: 4 × N = 16, E: 2N × p = 8. 700 + ⌊99 × 24 ÷ 40⌋ = 700 + ⌊59.4⌋.
    let open = |client| points(client, PointsRule::OpenInnocent, 4.0);
    let e = points(
        "E",
        PointsRule::Caught {
            day: 2,
            credit: 1.0,
        },
        8.0,
    );
    let expected = Score {
        decision_days: 4,
        clients: vec![open("A"), open("B"), open("C"), open("D"), e],
        earned: 24.0,
        max: 40.0,
        total: 759,
    };
    assert_score(&score(&longer, &game, sure).unwrap(), &expected);
}

// ── A case that opens later ─────────────────────────────────────────────────────────────────

#[test]
fn a_case_opening_on_day_3_has_no_bracket_before_it() {
    assert_eq!(
        brackets(&opening_on_day_3()),
        vec![
            caught(1, 3, 300),
            caught(1, 4, 200),
            caught(2, 4, 100),
            not_caught(),
        ]
    );
}

#[test]
fn a_case_opening_on_day_3_scores_on_the_two_days_it_can_be_decided_on() {
    // N = 2, max = 10N = 20. A closed on day 3 with r = 2: 2 + 2 × 2 ÷ 2 = 4. B, C and D open:
    // 2 each. E: 2N × 1 = 4. 300 + ⌊99 × 14 ÷ 20⌋ = 300 + ⌊69.3⌋.
    let late = opening_on_day_3();
    let game = replay(&late, &[end_day(&[close("A"), sar("E")])]).unwrap();
    let open = |client| points(client, PointsRule::OpenInnocent, 2.0);
    let e = PointsRule::Caught {
        day: 3,
        credit: 1.0,
    };
    let expected = Score {
        decision_days: 2,
        clients: vec![
            closed("A", 3, 2, 1.0, 4.0),
            open("B"),
            open("C"),
            open("D"),
            points("E", e, 4.0),
        ],
        earned: 14.0,
        max: 20.0,
        total: 369,
    };
    assert_score(&score(&late, &game, sure).unwrap(), &expected);
}

// ── Properties ──────────────────────────────────────────────────────────────────────────────

/// What the player does with one client: nothing, or a close or a SAR on a day from 2 to 4.
fn any_plan() -> impl Strategy<Value = Option<(DecisionKind, Day)>> {
    let kind = prop::sample::select(vec![DecisionKind::Close, DecisionKind::Sar]);
    prop::option::weighted(0.7, (kind, 2..=4u8))
}

/// E's plan: mostly a SAR, so that many games are caught.
fn any_plan_for_e() -> impl Strategy<Value = Option<(DecisionKind, Day)>> {
    prop_oneof![
        6 => (2..=4u8).prop_map(|day| Some((DecisionKind::Sar, day))),
        1 => (2..=4u8).prop_map(|day| Some((DecisionKind::Close, day))),
        1 => Just(None),
    ]
}

/// An ended game on the fixture from a plan for each client, A to E: each day's batch is what
/// the plans put on it, a refused batch becomes a day on EDD, and the game is played out with
/// days on EDD.
fn any_game() -> impl Strategy<Value = Game> {
    (prop::collection::vec(any_plan(), 4), any_plan_for_e()).prop_map(|(mut plans, e)| {
        plans.push(e);
        let mut game = Game::start(fixture());
        for day in 2..=4u8 {
            let batch: Vec<Decision> = ["A", "B", "C", "D", "E"]
                .iter()
                .zip(&plans)
                .filter_map(|(client, plan)| match plan {
                    Some((kind, on)) if *on == day => Some(decision(client, *kind)),
                    _ => None,
                })
                .collect();
            game = apply(&game, end_day(&batch), fixture())
                .or_else(|_| apply(&game, edd(), fixture()))
                .unwrap_or(game);
        }
        game
    })
}

/// A credit from 0 to 1 for each client, A to E.
fn any_credits() -> impl Strategy<Value = Vec<f64>> {
    prop::collection::vec(0.0..=1.0f64, 5)
}

fn credit_from(credits: &[f64]) -> impl Fn(&Decided) -> f64 + '_ {
    |d| {
        let i = ["A", "B", "C", "D", "E"]
            .iter()
            .position(|c| *c == d.client.as_str())
            .unwrap();
        credits[i]
    }
}

fn scored(game: &Game, credits: &[f64]) -> (Bracket, u32) {
    let bracket = bracket(fixture(), game)
        .expect("the game has ended")
        .bracket;
    let total = score(fixture(), game, credit_from(credits)).unwrap().total;
    (bracket, total)
}

proptest! {
    // Pairs of games in two given brackets are a few percent of the cases, so run more of them.
    #![proptest_config(ProptestConfig::with_cases(1024))]

    #[test]
    fn any_game_ends_by_day_4(game in any_game()) {
        let ended = matches!(game, Game::Ended { .. });
        prop_assert!(ended);
    }

    #[test]
    fn any_catch_beats_any_game_without_one(
        a in any_game(), ca in any_credits(), b in any_game(), cb in any_credits(),
    ) {
        let (bracket_a, total_a) = scored(&a, &ca);
        let (bracket_b, total_b) = scored(&b, &cb);
        if matches!(bracket_a, Bracket::Caught { .. }) && bracket_b == Bracket::NotCaught {
            prop_assert!(total_a > total_b, "{total_a} ≤ {total_b}");
        }
    }

    #[test]
    fn a_first_attempt_beats_a_second(
        a in any_game(), ca in any_credits(), b in any_game(), cb in any_credits(),
    ) {
        let (bracket_a, total_a) = scored(&a, &ca);
        let (bracket_b, total_b) = scored(&b, &cb);
        if matches!(bracket_a, Bracket::Caught { attempt: 1, .. })
            && matches!(bracket_b, Bracket::Caught { attempt: 2, .. })
        {
            prop_assert!(total_a > total_b, "{total_a} ≤ {total_b}");
        }
    }

    #[test]
    fn an_earlier_catch_beats_a_later_one_on_the_same_attempt(
        a in any_game(), ca in any_credits(), b in any_game(), cb in any_credits(),
    ) {
        let (bracket_a, total_a) = scored(&a, &ca);
        let (bracket_b, total_b) = scored(&b, &cb);
        if let (
            Bracket::Caught { attempt: attempt_a, day: day_a },
            Bracket::Caught { attempt: attempt_b, day: day_b },
        ) = (bracket_a, bracket_b)
            && attempt_a == attempt_b
            && day_a < day_b
        {
            prop_assert!(total_a > total_b, "{total_a} ≤ {total_b}");
        }
    }

    #[test]
    fn the_bonus_never_exceeds_99(game in any_game(), credits in any_credits()) {
        let floor = bracket(fixture(), &game).unwrap().floor;
        let score = score(fixture(), &game, credit_from(&credits)).unwrap();
        prop_assert!(score.earned <= score.max);
        prop_assert!(score.total >= floor && score.total - floor <= 99);
    }

    /// The same plans for A to D in both games: closes by `first`, and at most one SAR, before
    /// `first`. E is caught on `first` in one game and on `later` in the other.
    #[test]
    fn with_the_same_other_decisions_a_later_catch_changes_no_client_s_points(
        (first, later, plans) in same_other_decisions(),
        credits in any_credits(),
    ) {
        let game_caught_on = |catch: Day| {
            let mut actions = Vec::new();
            for day in 2..=catch {
                let mut batch: Vec<Decision> = ["A", "B", "C", "D"]
                    .iter()
                    .zip(&plans)
                    .filter_map(|(client, plan)| match plan {
                        Some((kind, on)) if *on == day => Some(decision(client, *kind)),
                        _ => None,
                    })
                    .collect();
                if day == catch {
                    batch.push(sar("E"));
                }
                actions.push(end_day(&batch));
            }
            replay(fixture(), &actions).expect("every day is legal")
        };
        let early = score(fixture(), &game_caught_on(first), credit_from(&credits)).unwrap();
        let late = score(fixture(), &game_caught_on(later), credit_from(&credits)).unwrap();
        // The catch's day only moves the bracket: E's rule names the day, its points don't change.
        prop_assert_eq!(&early.clients[..4], &late.clients[..4]);
        prop_assert_eq!(early.clients[4].points, late.clients[4].points);
    }
}

type Plan = Option<(DecisionKind, Day)>;

/// A first catch day, a later one, and plans for A to D that both games can make: a close on
/// any day to `first`, and a SAR on at most one client, on a day before `first`.
fn same_other_decisions() -> impl Strategy<Value = (Day, Day, Vec<Plan>)> {
    (2..=3u8).prop_flat_map(|first| {
        let closes = prop::collection::vec(prop::option::of(2..=first), 4);
        // A SAR before `first` can only be on day 2, and only when `first` is 3.
        let wrong_sar = prop::option::of(0..4usize);
        (Just(first), first + 1..=4, closes, wrong_sar).prop_map(
            |(first, later, closes, wrong_sar)| {
                let mut plans: Vec<Plan> = closes
                    .into_iter()
                    .map(|day| day.map(|d| (DecisionKind::Close, d)))
                    .collect();
                if let Some(client) = wrong_sar.filter(|_| first == 3) {
                    plans[client] = Some((DecisionKind::Sar, 2));
                }
                (first, later, plans)
            },
        )
    })
}

// ── Graded decisions ────────────────────────────────────────────────────────────────────────

/// The clients and days of a game's graded decisions, in the order they were made.
fn graded_in(actions: &[Action]) -> Vec<(String, Day)> {
    graded(fixture(), &play(actions))
        .into_iter()
        .map(|d| (d.client.as_str().to_owned(), d.day))
        .collect()
}

#[test]
fn the_worked_example_grades_the_closes_on_b_and_c_and_the_catch_on_e() {
    // D's SAR is on an innocent client: 0 whatever its reason, so it isn't graded.
    let graded = graded_in(&[
        end_day(&[close("B")]),
        end_day(&[close("C"), sar("D")]),
        end_day(&[sar("E")]),
    ]);
    assert_eq!(
        graded,
        vec![("B".into(), 2), ("C".into(), 3), ("E".into(), 4)]
    );
}

#[test]
fn closing_the_launderer_or_a_sar_on_an_innocent_client_is_never_graded() {
    assert_eq!(graded_in(&[end_day(&[close("E")]), edd(), edd()]), vec![]);
    assert_eq!(
        graded_in(&[end_day(&[sar("C")]), end_day(&[sar("A")])]),
        vec![]
    );
}

#[test]
fn a_game_with_no_decision_or_still_playing_has_nothing_to_grade() {
    assert_eq!(graded_in(&[Action::GiveUp {}]), vec![]);
    assert_eq!(graded_in(&[end_day(&[close("A")])]), vec![]);
}

#[test]
fn a_graded_decision_carries_its_reason() {
    let game = play(&[end_day(&[close("A")]), end_day(&[sar("E")])]);
    let reasons: Vec<String> = graded(fixture(), &game)
        .into_iter()
        .map(|d| d.reason.clone())
        .collect();
    assert_eq!(reasons, vec!["Close A".to_owned(), "Sar E".to_owned()]);
}
