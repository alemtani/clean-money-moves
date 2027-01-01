//! The queue on the fixture (PRD §3.2). Expected values are from EXPECTED.md, "Alerts" and "The
//! queue".

mod common;

use common::fixture;
use scenario::queue::{Alerts, Decision, Turn};
use scenario::{ClientId, Day};

fn turn(day: Day, client: &str, decision: Decision) -> Turn {
    Turn {
        day,
        client: ClientId::new(client),
        decision,
    }
}

fn queue(day: Day, turns: &[Turn]) -> Vec<String> {
    let alerts = Alerts::new(&fixture());
    let queue = alerts.queue(day, turns);
    queue.iter().map(|c| c.as_str().to_owned()).collect()
}

fn unsettled(client: &str, day: Day, turns: &[Turn]) -> Vec<String> {
    let alerts = Alerts::new(&fixture());
    let client = ClientId::new(client);
    let unsettled = alerts.unsettled(&client, day, turns);
    unsettled.map(|a| a.as_str().to_owned()).collect()
}

#[test]
fn day_1_is_everyone_with_an_alert_by_the_time_it_opened() {
    // 06:00, 08:00, 09:00 and 14:00. C has no alert yet.
    assert_eq!(queue(1, &[]), ["A", "D", "B", "E"]);
}

#[test]
fn clients_kept_from_the_day_before_stay_ahead_of_new_ones() {
    // B's alert stopped. C's opens at 11:00, before E's latest payment, but E was here first.
    assert_eq!(queue(2, &[]), ["A", "D", "E", "C"]);
    // C's stopped, and B is back with a new one, al_7.
    assert_eq!(queue(3, &[]), ["A", "D", "E", "B"]);
    assert_eq!(queue(4, &[]), ["A", "D", "E"]);
}

#[test]
fn keeping_a_client_changes_nothing() {
    let watched = [turn(1, "A", Decision::Watch), turn(2, "D", Decision::Watch)];
    assert_eq!(queue(2, &watched), ["A", "D", "E", "C"]);
    assert_eq!(unsettled("A", 2, &watched), ["al_1"]);
}

#[test]
fn a_settled_alert_stays_quiet_until_a_new_one_opens() {
    for decision in [Decision::Close, Decision::Report] {
        // al_1 is updated every day, and al_6 opens on day 3.
        let settled = [turn(1, "A", decision)];
        assert_eq!(unsettled("A", 1, &settled), ["al_1"]);
        assert_eq!(queue(2, &settled), ["D", "E", "C"]);
        assert_eq!(queue(3, &settled), ["D", "E", "A", "B"]);
        assert_eq!(unsettled("A", 3, &settled), ["al_6"]);
        assert_eq!(unsettled("A", 4, &settled), ["al_6"]);
    }
}

#[test]
fn a_client_back_the_day_after_being_closed_joins_the_back_of_the_queue() {
    // D's new alerts on day 3 open at 15:00 and 17:00, after B's at 11:30.
    let closed = [turn(2, "D", Decision::Close)];
    // Closing doesn't take them out of the queue they were seen in.
    assert_eq!(queue(2, &closed), ["A", "D", "E", "C"]);
    assert_eq!(queue(3, &closed), ["A", "E", "B", "D"]);
    assert_eq!(unsettled("D", 3, &closed), ["al_8", "al_9", "al_10"]);
}

#[test]
fn an_alert_that_stops_by_itself_leaves_the_client_with_the_others() {
    // al_10 holds on day 3 only.
    assert_eq!(unsettled("D", 3, &[]), ["al_2", "al_8", "al_9", "al_10"]);
    assert_eq!(unsettled("D", 4, &[]), ["al_2", "al_8", "al_9"]);
}

#[test]
fn a_client_can_come_back_after_their_alert_settled_and_stopped() {
    let closed = [turn(1, "B", Decision::Close)];
    assert_eq!(queue(2, &closed), ["A", "D", "E", "C"]);
    assert_eq!(unsettled("B", 3, &closed), ["al_7"]);
}

#[test]
fn nobody_waits_on_a_day_when_every_alert_is_settled() {
    let closed = ["A", "D", "B", "E"].map(|c| turn(1, c, Decision::Close));
    assert_eq!(queue(2, &closed), ["C"]);
    let closed = [closed.to_vec(), vec![turn(2, "C", Decision::Close)]].concat();
    assert_eq!(queue(3, &closed), ["A", "B", "D"]);
    let closed = [
        closed,
        ["A", "B", "D"]
            .map(|c| turn(3, c, Decision::Close))
            .to_vec(),
    ]
    .concat();
    assert_eq!(queue(4, &closed), [""; 0]);
}

fn front(day: Day, turns: &[Turn]) -> Option<String> {
    let alerts = Alerts::new(&fixture());
    alerts.front(day, turns).map(|c| c.as_str().to_owned())
}

#[test]
fn the_client_in_front_is_the_first_without_a_turn_that_day() {
    let front_after = |turns: &[Turn]| front(1, turns);
    assert_eq!(front_after(&[]), Some("A".into()));
    let mut turns = vec![turn(1, "A", Decision::Watch)];
    assert_eq!(front_after(&turns), Some("D".into()));
    turns.extend([turn(1, "D", Decision::Close), turn(1, "B", Decision::Close)]);
    assert_eq!(front_after(&turns), Some("E".into()));
    turns.push(turn(1, "E", Decision::Watch));
    assert_eq!(front_after(&turns), None);
    // A, kept on day 1, is in front again on day 2.
    assert_eq!(front(2, &turns), Some("A".into()));
}

#[test]
fn days_with_nobody_waiting_are_passed_over() {
    let alerts = Alerts::new(&fixture());
    assert_eq!(alerts.next_day(1..5, &[]), Some(1));
    assert_eq!(alerts.next_day(2..5, &[]), Some(2));
    // Everyone closed on day 3, al_4 included: day 4 has no new alert, and day 5 is the cash-out.
    let all = ["A", "D", "E", "B"].map(|c| turn(3, c, Decision::Close));
    assert_eq!(alerts.next_day(4..5, &all), None);
}
