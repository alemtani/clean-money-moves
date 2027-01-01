//! The score on the fixture (PRD §3.6). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Scoring".

mod common;

use common::{
    close, days, edited, give_up, laundering_from_day_3, play, play_on, prepared, report, start,
    watch,
};
use game::view::{Bracket, BracketRow, ClientPoints, Score};
use game::{Action, brackets, score};
use scenario::{ClientId, Day};

fn caught(attempt: u8, day: Day, floor: u32) -> BracketRow {
    BracketRow {
        bracket: Bracket::Caught { attempt, day },
        floor,
    }
}

const NOT_CAUGHT: BracketRow = BracketRow {
    bracket: Bracket::NotCaught,
    floor: 0,
};

/// The bracket, the alerts closed of those that came up, and the total of an ended game.
fn scored(actions: &[Action]) -> (BracketRow, (u32, u32), u32) {
    brief(&score(prepared(), &play(actions)).expect("the game has ended"))
}

fn brief(s: &Score) -> (BracketRow, (u32, u32), u32) {
    (s.bracket, (s.alerts_closed, s.alerts_came_up), s.total)
}

// ── Brackets ────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_bracket_for_each_report_and_day_it_can_catch_on_then_not_caught() {
    assert_eq!(
        brackets(common::fixture()),
        [
            caught(1, 1, 700),
            caught(1, 2, 600),
            caught(1, 3, 500),
            caught(1, 4, 400),
            // One report a day: a second can't come before day 2.
            caught(2, 2, 300),
            caught(2, 3, 200),
            caught(2, 4, 100),
            NOT_CAUGHT,
        ]
    );
}

#[test]
fn brackets_start_with_the_laundering() {
    // A first wrong report can come before day 3, so a second can catch on it.
    assert_eq!(
        brackets(laundering_from_day_3().scenario()),
        [
            caught(1, 3, 400),
            caught(1, 4, 300),
            caught(2, 3, 200),
            caught(2, 4, 100),
            NOT_CAUGHT,
        ]
    );
}

#[test]
fn a_game_still_playing_has_no_score() {
    assert_eq!(score(prepared(), &play(&[start(), close("A")])), None);
}

// ── Within a bracket ────────────────────────────────────────────────────────────────────────

#[test]
fn closing_every_innocent_client_before_the_catch_scores_the_top() {
    let day_1 = [start(), close("A"), close("D"), close("B"), report("E")];
    assert_eq!(scored(&day_1), (caught(1, 1, 700), (3, 3), 799));
}

#[test]
fn a_catch_with_nothing_closed_scores_the_floor() {
    let day_1 = [start(), watch("A"), watch("D"), watch("B"), report("E")];
    assert_eq!(scored(&day_1), (caught(1, 1, 700), (0, 3), 700));
}

/// EXPECTED.md's worked example: D wrongly reported on day 2, E caught on day 4.
fn worked_example() -> Vec<Action> {
    days([
        &[start(), close("A"), watch("D"), watch("B"), watch("E")],
        &[start(), report("D"), watch("E"), watch("C")],
        &[start(), watch("E"), close("A"), watch("B"), watch("D")],
        &[start(), report("E")],
    ])
}

#[test]
fn the_worked_example_scores_122() {
    let s = score(prepared(), &play(&worked_example())).unwrap();
    let points = |client: &str, name: &str, points| ClientPoints {
        client: ClientId::new(client),
        name: name.into(),
        points,
    };
    assert_eq!(
        s,
        Score {
            bracket: caught(2, 4, 100),
            clients: vec![
                points("A", "Test Street Bakery", 2),
                points("B", "Robin Testwell", 0),
                points("C", "Testmoor Athletic FC", 0),
                points("D", "Test Travel", 0),
                points("E", "Fixture School of Motoring", 0),
            ],
            alerts_closed: 2,
            alerts_came_up: 9,
            total: 122,
        }
    );
}

#[test]
fn every_alert_a_close_settles_is_a_point_and_everyone_closed_scores_the_most() {
    // D's three new alerts on day 3 go with one close.
    let actions = days([
        &[start(), close("A"), close("D"), close("B"), watch("E")],
        &[start(), watch("E"), close("C")],
        &[start(), watch("E"), close("A"), close("B"), close("D")],
        &[start(), watch("E")],
    ]);
    assert_eq!(scored(&actions), (NOT_CAUGHT, (9, 9), 99));
    let s = score(prepared(), &play(&actions)).unwrap();
    let d = s.clients.iter().find(|c| c.client.as_str() == "D");
    assert_eq!(d.map(|c| c.points), Some(4));
}

#[test]
fn a_part_of_a_point_is_dropped() {
    let actions = days([
        &[start(), report("A"), close("D"), close("B"), watch("E")],
        &[start(), watch("E"), report("C")],
    ]);
    assert_eq!(scored(&actions), (NOT_CAUGHT, (2, 4), 49));
}

#[test]
fn clients_still_waiting_unseen_when_the_game_ends_dont_count() {
    // On day 2 E is caught before C, whose first alert is that day.
    let actions = days([
        &[start(), close("A"), watch("D"), watch("B"), watch("E")],
        &[start(), watch("D"), report("E")],
    ]);
    assert_eq!(scored(&actions), (caught(1, 2, 600), (1, 3), 633));
    // On day 3 E is caught before D, kept since day 1: al_2 counts, and D's three new ones don't.
    let actions = days([
        &[start(), close("A"), watch("D"), close("B"), watch("E")],
        &[start(), close("D"), watch("E"), close("C")],
        &[start(), report("E")],
    ]);
    assert_eq!(scored(&actions), (caught(1, 3, 500), (4, 4), 599));
}

#[test]
fn with_no_alert_that_came_up_the_score_is_the_floor() {
    assert_eq!(scored(&[give_up()]), (NOT_CAUGHT, (0, 0), 0));
    // E alone ever alerts.
    let only_e = edited(|s| s.alerts.retain(|a| a.client.as_str() == "E"));
    let game = play_on(&only_e, &[start(), report("E")]);
    let s = score(&only_e, &game).unwrap();
    assert_eq!(brief(&s), (caught(1, 1, 700), (0, 0), 700));
}

#[test]
fn closing_the_launderer_while_laundering_earns_nothing_for_them() {
    let day_1 = [start(), close("A"), close("D"), close("B"), close("E")];
    assert_eq!(scored(&day_1), (NOT_CAUGHT, (3, 3), 99));
}

#[test]
fn the_launderers_alerts_from_before_the_laundering_count_like_anyones() {
    let case = laundering_from_day_3();
    let closed = days([
        &[start(), close("A"), close("D"), close("B"), close("E")],
        &[give_up()],
    ]);
    let s = score(&case, &play_on(&case, &closed)).unwrap();
    assert_eq!(brief(&s), (NOT_CAUGHT, (4, 4), 99));
    // Kept until they're caught on day 3: al_4 came up and was never closed.
    let caught_on_3 = days([
        &[start(), close("A"), close("D"), close("B"), watch("E")],
        &[start(), watch("E"), close("C")],
        &[start(), report("E")],
    ]);
    let s = score(&case, &play_on(&case, &caught_on_3)).unwrap();
    assert_eq!(brief(&s), (caught(1, 3, 400), (4, 5), 479));
}
