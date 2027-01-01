//! The score on the fixture (PRD §3.6). Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Scoring".

mod common;

use common::{
    close, edited, end_day, give_up, laundering_from_day_3, play, play_on, prepared, report, watch,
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
    assert_eq!(score(prepared(), &play(&[end_day(&[close("A")])])), None);
}

// ── Within a bracket ────────────────────────────────────────────────────────────────────────

#[test]
fn closing_every_innocent_client_before_the_catch_scores_the_top() {
    let day_1 = [end_day(&[close("A"), close("D"), close("B"), report("E")])];
    assert_eq!(scored(&day_1), (caught(1, 1, 700), (3, 3), 799));
}

#[test]
fn a_catch_with_nothing_closed_scores_the_floor() {
    let day_1 = [end_day(&[watch("A"), watch("D"), watch("B"), report("E")])];
    assert_eq!(scored(&day_1), (caught(1, 1, 700), (0, 3), 700));
}

/// EXPECTED.md's worked example: D wrongly reported on day 2, E caught on day 4.
fn worked_example() -> Vec<Action> {
    vec![
        end_day(&[close("A"), watch("D"), watch("B"), watch("E")]),
        end_day(&[report("D"), watch("E"), watch("C")]),
        end_day(&[watch("E"), close("A"), watch("B"), watch("D")]),
        end_day(&[report("E")]),
    ]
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
    let actions = vec![
        end_day(&[close("A"), close("D"), close("B"), watch("E")]),
        end_day(&[watch("E"), close("C")]),
        end_day(&[watch("E"), close("A"), close("B"), close("D")]),
        end_day(&[watch("E")]),
    ];
    assert_eq!(scored(&actions), (NOT_CAUGHT, (9, 9), 99));
    let s = score(prepared(), &play(&actions)).unwrap();
    let d = s.clients.iter().find(|c| c.client.as_str() == "D");
    assert_eq!(d.map(|c| c.points), Some(4));
}

#[test]
fn a_part_of_a_point_is_dropped() {
    let actions = vec![
        end_day(&[report("A"), close("D"), close("B"), watch("E")]),
        end_day(&[watch("E"), report("C")]),
    ];
    assert_eq!(scored(&actions), (NOT_CAUGHT, (2, 4), 49));
}

#[test]
fn clients_the_player_didnt_get_to_count_as_kept() {
    // Day 2 ends before C, whose first alert is that day.
    let actions = [
        end_day(&[close("A"), watch("D"), watch("B"), watch("E")]),
        end_day(&[watch("D"), report("E")]),
    ];
    assert_eq!(scored(&actions), (caught(1, 2, 600), (1, 4), 624));
    // Day 3 ends before A, B and D, back with five new alerts.
    let actions = [
        end_day(&[close("A"), watch("D"), close("B"), watch("E")]),
        end_day(&[close("D"), watch("E"), close("C")]),
        end_day(&[report("E")]),
    ];
    assert_eq!(scored(&actions), (caught(1, 3, 500), (4, 9), 544));
}

#[test]
fn a_day_given_up_on_doesnt_count() {
    // C's first alert is on day 2.
    let day_1 = end_day(&[close("A"), close("D"), watch("B"), watch("E")]);
    assert_eq!(scored(&[day_1, give_up()]), (NOT_CAUGHT, (2, 3), 66));
}

#[test]
fn with_no_alert_that_came_up_the_score_is_the_floor() {
    assert_eq!(scored(&[give_up()]), (NOT_CAUGHT, (0, 0), 0));
    // E alone ever alerts.
    let only_e = edited(|s| s.alerts.retain(|a| a.client.as_str() == "E"));
    let game = play_on(&only_e, &[end_day(&[report("E")])]);
    let s = score(&only_e, &game).unwrap();
    assert_eq!(brief(&s), (caught(1, 1, 700), (0, 0), 700));
}

#[test]
fn closing_the_launderer_while_laundering_earns_nothing_for_them() {
    let day_1 = [end_day(&[close("A"), close("D"), close("B"), close("E")])];
    assert_eq!(scored(&day_1), (NOT_CAUGHT, (3, 3), 99));
}

#[test]
fn the_launderers_alerts_from_before_the_laundering_count_like_anyones() {
    let case = laundering_from_day_3();
    let closed = vec![
        end_day(&[close("A"), close("D"), close("B"), close("E")]),
        give_up(),
    ];
    let s = score(&case, &play_on(&case, &closed)).unwrap();
    assert_eq!(brief(&s), (NOT_CAUGHT, (4, 4), 99));
    // Kept until they're caught on day 3: al_4 came up and was never closed, like the five new ones
    // of that day.
    let caught_on_3 = vec![
        end_day(&[close("A"), close("D"), close("B"), watch("E")]),
        end_day(&[watch("E"), close("C")]),
        end_day(&[report("E")]),
    ];
    let s = score(&case, &play_on(&case, &caught_on_3)).unwrap();
    assert_eq!(brief(&s), (caught(1, 3, 400), (4, 10), 439));
}
