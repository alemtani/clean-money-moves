//! The debrief's trail and its other clients on the fixture (PRD §3.9, DESIGN.md §6.7). The
//! launderer is E, Fixture School of Motoring; it launders from day 1, the game is played on days 1 to 4, and the cash-out
//! is on day 5. The answer key's first day with enough evidence is day 3. E's one alert, activity
//! above its expected profile, opens on day 1 (EXPECTED.md, "The alerts"). The day texts, the
//! ending and the right reasons are the answer key's in `v1.json`, read by hand.

mod common;

use common::{
    close, days, edited, fixture, give_up, laundering_from_day_3, play_on, prepared, report, start,
    watch,
};
use game::view::{DebriefView, OtherClient, ReportHere, Trail, TrailDay, TrailSection};
use game::{Action, GameId, Prepared, build_debrief};
use scenario::{Alert, AlertId, AlertRule, ClientId, Day, Scenario};

const DAY_1: &str = "Everything is new on day 1. [leak:walkthrough-1]";
const DAY_2: &str = "Two more one-off senders reach the driving school. [leak:walkthrough-2]";
const DAY_3: &str =
    "The driving school converts to euros and pays a new recipient abroad. [leak:walkthrough-3]";
const DAY_4: &str =
    "It converts to dollars and pays another new recipient abroad. [leak:walkthrough-4]";
const DAY_5: &str = "Cash-out: pounds go to a new recipient at 00:50. [leak:walkthrough-5]";
const STRONG_REASON: &str = "Strangers who never paid before or again sent sums far above its \
                             usual £50 a day of lesson fees, and it converted the money and paid \
                             new recipients abroad: gathered, then scattered. \
                             [leak:model-answer-E]";

const WATCHED: &str = "You kept watching.";
const WAITING: &str = "They were still waiting to be seen.";
const COULD_HAVE: &str = "You could have reported it here.";

/// Day 1 with everyone but E closed.
fn day_1_without_e(on_e: Action) -> [Action; 5] {
    [start(), close("A"), close("D"), close("B"), on_e]
}

fn debrief_of(prepared: &Prepared, actions: &[Action]) -> DebriefView {
    let game = play_on(prepared, actions);
    build_debrief(prepared, &GameId::new("g1"), &game).expect("the game ended")
}

fn trail(actions: &[Action]) -> Trail {
    debrief_of(prepared(), actions).trail
}

/// The trail of a game given up on day 1, on the fixture after `edit`.
fn trail_after(edit: impl FnOnce(&mut Scenario)) -> Trail {
    debrief_of(&edited(edit), &[give_up()]).trail
}

/// A day with no new alert that isn't the day to report, with the player's move if they had one.
fn day(day: Day, text: &str, you: Option<&str>) -> TrailDay {
    TrailDay {
        day,
        new_alerts: vec![],
        text: text.into(),
        report_here: None,
        you: you.map(Into::into),
    }
}

/// Day 1, when E's alert opens.
fn day_1(you: &str) -> TrailDay {
    TrailDay {
        new_alerts: vec!["more than its card expects".into()],
        ..day(1, DAY_1, Some(you))
    }
}

/// Day 3, the first with enough evidence, saying so as `report_line`.
fn day_3(report_line: &str, you: Option<&str>) -> TrailDay {
    TrailDay {
        report_here: Some(ReportHere {
            line: report_line.into(),
            strong_reason: STRONG_REASON.into(),
        }),
        ..day(3, DAY_3, you)
    }
}

fn section(heading: Option<&str>, days: Vec<TrailDay>) -> TrailSection {
    TrailSection {
        heading: heading.map(Into::into),
        days,
    }
}

// ── The trail, ending by ending ─────────────────────────────────────────────────────────────

/// Caught on the first day with enough evidence.
#[test]
fn a_catch_shows_each_day_to_the_report_then_what_it_stopped() {
    let caught_on_3 = days([
        &day_1_without_e(watch("E")),
        &[start(), watch("E"), close("C")],
        &[start(), report("E")],
    ]);
    assert_eq!(
        trail(&caught_on_3),
        Trail {
            sections: vec![
                section(
                    None,
                    vec![
                        day_1(WATCHED),
                        day(2, DAY_2, Some(WATCHED)),
                        day_3(
                            "This was the day to report it.",
                            Some("You reported Fixture School of Motoring. Caught.")
                        ),
                    ]
                ),
                section(
                    Some("If you hadn't reported Fixture School of Motoring"),
                    vec![day(4, DAY_4, None), day(5, DAY_5, None)]
                ),
            ],
            ending: "A small, steady business suddenly gathered money from strangers and sent it \
                     abroad. [leak:launderer-why]"
                .into(),
        }
    );
}

/// Caught on day 1, before the evidence was all in: "you could have" would be wrong.
#[test]
fn an_early_catch_marks_the_day_the_evidence_was_in() {
    let t = trail(&day_1_without_e(report("E")));
    assert_eq!(
        t.sections[1],
        section(
            Some("If you hadn't reported Fixture School of Motoring"),
            vec![
                day(2, DAY_2, None),
                day_3("By now there was enough evidence to report it.", None),
                day(4, DAY_4, None),
                day(5, DAY_5, None),
            ]
        )
    );
}

/// Caught on day 4, a day after it could have been.
#[test]
fn a_late_catch_could_have_come_sooner() {
    let t = trail(&days([
        &day_1_without_e(watch("E")),
        &[start(), watch("E"), close("C")],
        &[start(), watch("E"), close("A"), close("B"), close("D")],
        &[start(), report("E")],
    ]));
    assert_eq!(t.sections[0].days[2], day_3(COULD_HAVE, Some(WATCHED)));
    assert_eq!(t.sections[1].days, vec![day(5, DAY_5, None)]);
}

#[test]
fn closing_the_launderer_splits_the_trail_on_that_day() {
    assert_eq!(
        trail(&day_1_without_e(close("E"))).sections,
        vec![
            section(
                None,
                vec![day_1(
                    "You closed Fixture School of Motoring, and the money got away."
                )]
            ),
            section(
                Some("After you closed Fixture School of Motoring"),
                vec![
                    day(2, DAY_2, None),
                    day_3(COULD_HAVE, None),
                    day(4, DAY_4, None),
                    day(5, DAY_5, None),
                ]
            ),
        ]
    );
}

#[test]
fn giving_up_leaves_the_launderer_waiting() {
    let t = trail(&days([&day_1_without_e(watch("E")), &[give_up()]]));
    assert_eq!(
        t.sections[0].days,
        vec![day_1(WATCHED), day(2, DAY_2, Some(WAITING))]
    );
    assert_eq!(t.sections[1].heading.as_deref(), Some("After you gave up"));
}

/// Moves on other clients never show.
#[test]
fn a_last_wrong_report_leaves_the_launderer_waiting() {
    let t = trail(&days([
        &[start(), report("A"), watch("D"), watch("B"), watch("E")],
        &[start(), report("D")],
    ]));
    assert_eq!(
        t.sections[0].days,
        vec![day_1(WATCHED), day(2, DAY_2, Some(WAITING))]
    );
    assert_eq!(
        t.sections[1].heading.as_deref(),
        Some("After your last report")
    );
}

#[test]
fn running_out_of_days_leaves_only_the_cash_out() {
    let t = trail(&days([
        &day_1_without_e(watch("E")),
        &[start(), watch("E"), close("C")],
        &[start(), watch("E"), close("A"), close("B"), close("D")],
        &[start(), watch("E")],
    ]));
    assert_eq!(t.sections[0].days.len(), 4);
    assert_eq!(t.sections[0].days[3], day(4, DAY_4, Some(WATCHED)));
    assert_eq!(
        t.sections[1],
        section(Some("After your last day"), vec![day(5, DAY_5, None)])
    );
}

/// EXPECTED.md, "Laundering from day 3": what the player did about E before that day.
#[test]
fn before_the_laundering_starts_there_was_nothing_to_find() {
    let case = laundering_from_day_3();
    let moves = |on_day_1| -> Vec<Option<String>> {
        let actions = days([
            &day_1_without_e(on_day_1),
            &[start(), close("C")],
            &[give_up()],
        ]);
        let t = debrief_of(&case, &actions).trail;
        t.sections[0].days.iter().map(|d| d.you.clone()).collect()
    };
    let away = || Some("They weren't on your desk.".into());
    assert_eq!(
        moves(close("E")),
        [
            Some("You closed Fixture School of Motoring. There was nothing to find yet.".into()),
            away(),
            away(),
        ]
    );
    assert_eq!(
        moves(report("E")),
        [
            Some(
                "You reported Fixture School of Motoring, before there was anything to find."
                    .into()
            ),
            away(),
            away(),
        ]
    );
}

#[test]
fn a_launderer_who_hasnt_come_up_yet_hasnt_been_met() {
    let t = trail_after(|s| s.alerts.retain(|a| a.client.as_str() != "E"));
    let you = t.sections[0].days[0].you.as_deref();
    assert_eq!(you, Some("You hadn't met them yet."));
}

// ── New alerts ──────────────────────────────────────────────────────────────────────────────

/// `client`'s alert under `rule`, opened on day 2 and updated on day 3. The measured numbers
/// don't matter to the trail.
fn alert(client: &str, rule: AlertRule) -> Alert {
    let mut alert = fixture().alerts[0].clone();
    alert.id = AlertId::new(format!("al_{rule:?}"));
    alert.client = ClientId::new(client);
    alert.rule = rule;
    alert.updates.drain(..1); // al_1's day 1
    alert.updates.truncate(2);
    alert
}

fn new_alerts(trail: &Trail) -> Vec<(Day, Vec<String>)> {
    let days = trail.sections.iter().flat_map(|s| &s.days);
    days.map(|d| (d.day, d.new_alerts.clone())).collect()
}

/// Each rule in the trail's words, on the day it opened only, in the rulebook's order.
#[test]
fn a_day_names_each_alert_that_opened_on_the_launderer() {
    use AlertRule::{
        AboveExpectedProfile, ChangeFromPrevious, ForeignActivity, FunnelIn, FunnelOut,
        RapidMovement, RoundAmounts, SimilarAmounts,
    };
    let opened = [
        ForeignActivity,
        RoundAmounts,
        SimilarAmounts,
        ChangeFromPrevious,
        AboveExpectedProfile,
        FunnelOut,
        FunnelIn,
        RapidMovement,
    ];
    let t = trail_after(|s| s.alerts = opened.map(|rule| alert("E", rule)).into());
    let day_2 = [
        "money in and straight out",
        "many senders into one account",
        "money out to many recipients",
        "more than its card expects",
        "far more than a usual day",
        "payments of nearly the same size",
        "payments in round thousands",
        "foreign activity",
    ];
    assert_eq!(
        new_alerts(&t),
        vec![
            (1, vec![]),
            (2, day_2.map(String::from).into()),
            (3, vec![]),
            (4, vec![]),
            (5, vec![]),
        ]
    );
}

#[test]
fn a_rule_that_fires_twice_in_a_day_is_named_once() {
    let t = trail_after(|s| {
        s.alerts = vec![
            alert("E", AlertRule::SimilarAmounts),
            alert("E", AlertRule::SimilarAmounts),
        ];
    });
    assert_eq!(
        new_alerts(&t)[1],
        (2, vec!["payments of nearly the same size".into()])
    );
}

#[test]
fn other_clients_alerts_stay_out_of_the_trail() {
    let t = trail_after(|s| s.alerts = vec![alert("A", AlertRule::FunnelIn)]);
    let days = (1..=5).map(|day| (day, vec![])).collect::<Vec<_>>();
    assert_eq!(new_alerts(&t), days);
}

// ── The other clients ───────────────────────────────────────────────────────────────────────

/// A and B closed on day 1, D kept twice. C came up on day 2 and was never decided.
#[test]
fn the_other_clients_decided_on_show_the_players_moves_and_the_right_reason() {
    let d = debrief_of(
        prepared(),
        &days([
            &[start(), close("A"), watch("D"), close("B"), watch("E")],
            &[start(), watch("D"), watch("E"), give_up()],
        ]),
    );
    let other = |client: &str, name: &str, you: &str, right_reason: &str| OtherClient {
        client: ClientId::new(client),
        name: name.into(),
        you: vec![you.into()],
        right_reason: right_reason.into(),
    };
    assert_eq!(
        d.others,
        vec![
            other(
                "A",
                "Test Street Bakery",
                "You closed them on day 1.",
                "It pays the same flour mill £1,000 in cash every morning and takes card money \
                 from its till, as its card says: a bakery paying its supplier. \
                 [leak:model-answer-A]"
            ),
            other(
                "B",
                "Robin Testwell",
                "You closed them on day 1.",
                "A salary comes in from an employer and goes out as rent and a small spend at a \
                 local shop: the ordinary current account its card describes. \
                 [leak:model-answer-B]"
            ),
            other(
                "D",
                "Test Travel",
                "You kept watching them on days 1 and 2.",
                "It pays its Australian tour operator in Australian dollars every day, as its \
                 card says, and the alert's large sums are a school's trip deposit and balance \
                 passed straight to that same operator. [leak:model-answer-D]"
            ),
        ]
    );
}
