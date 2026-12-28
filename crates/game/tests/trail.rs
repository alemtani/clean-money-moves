//! The debrief's trail and its other clients on the fixture (PRD §3.9, DESIGN.md §6.7). The
//! launderer is E, Fixture School of Motoring; the game is played on days 2 to 4, and the cash-out
//! is on day 5. The answer key's first day with enough evidence is day 3. E's one alert, activity
//! above its expected profile, opens on day 1 (EXPECTED.md, "The alerts"). The day texts, the
//! ending and the right reasons are the answer key's in `v1.json`, read by hand.

mod common;

use common::{fixture, opening_on_day_3, prepared};
use game::view::{
    DebriefView, Grading, OtherClient, PlayerMove, ReportHere, Trail, TrailDay, TrailSection,
};
use game::{Action, Decision, DecisionKind, GameId, Prepared, build_debrief, replay};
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

const NOT_YET: &str = "You hadn't taken over yet.";
const WATCHED: &str = "You kept watching.";
const COULD_HAVE: &str = "You could have reported it here.";

fn end_day() -> Action {
    Action::EndDay { decisions: vec![] }
}

fn decide(client: &str, decision: DecisionKind, reason: &str) -> Action {
    Action::EndDay {
        decisions: vec![Decision {
            client: ClientId::new(client),
            decision,
            reason: reason.into(),
        }],
    }
}

fn sar(client: &str, reason: &str) -> Action {
    decide(client, DecisionKind::Sar, reason)
}

fn close(client: &str, reason: &str) -> Action {
    decide(client, DecisionKind::Close, reason)
}

fn debrief_of(prepared: &Prepared, actions: &[Action]) -> DebriefView {
    let game = replay(prepared.scenario(), actions).expect("every action is legal");
    build_debrief(prepared, &GameId::new("g1"), &game, Grading::Pending).expect("the game ended")
}

fn trail(actions: &[Action]) -> Trail {
    debrief_of(prepared(), actions).trail
}

/// The trail of a game given up on its opening day, on the fixture after `edit`.
fn trail_after(edit: impl FnOnce(&mut Scenario)) -> Trail {
    let mut scenario = fixture().clone();
    edit(&mut scenario);
    debrief_of(&Prepared::new(scenario), &[Action::GiveUp {}]).trail
}

/// A day with no new alert that isn't the day to report, with the player's move if they had one.
fn day(day: Day, text: &str, you: Option<PlayerMove>) -> TrailDay {
    TrailDay {
        day,
        new_alerts: vec![],
        text: text.into(),
        report_here: None,
        you,
    }
}

/// Day 1, when E's alert opens and nobody has decided anything.
fn day_1() -> TrailDay {
    TrailDay {
        new_alerts: vec!["more than its card expects".into()],
        ..day(1, DAY_1, line(NOT_YET))
    }
}

/// Day 3, the first with enough evidence, saying so as `report_line`.
fn day_3(report_line: &str, you: Option<PlayerMove>) -> TrailDay {
    TrailDay {
        report_here: Some(ReportHere {
            line: report_line.into(),
            strong_reason: STRONG_REASON.into(),
        }),
        ..day(3, DAY_3, you)
    }
}

fn line(line: &str) -> Option<PlayerMove> {
    Some(PlayerMove {
        line: line.into(),
        reason: None,
    })
}

fn with_reason(line: &str, reason: &str) -> PlayerMove {
    PlayerMove {
        line: line.into(),
        reason: Some(reason.into()),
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
    let caught = with_reason(
        "You reported Fixture School of Motoring. Caught.",
        "strangers, then euros",
    );
    assert_eq!(
        trail(&[end_day(), sar("E", "strangers, then euros")]),
        Trail {
            sections: vec![
                section(
                    None,
                    vec![
                        day_1(),
                        day(2, DAY_2, line(WATCHED)),
                        day_3("This was the day to report it.", Some(caught)),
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

/// Caught on day 2, before the evidence was all in: "you could have" would be wrong.
#[test]
fn an_early_catch_marks_the_day_the_evidence_was_in() {
    let t = trail(&[sar("E", "strangers")]);
    assert_eq!(
        t.sections[1],
        section(
            Some("If you hadn't reported Fixture School of Motoring"),
            vec![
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
    let t = trail(&[end_day(), end_day(), sar("E", "strangers")]);
    assert_eq!(t.sections[0].days[2], day_3(COULD_HAVE, line(WATCHED)));
    assert_eq!(t.sections[1].days, vec![day(5, DAY_5, None)]);
}

/// Closing E on day 2 ends the player's part, though the game runs to day 4.
#[test]
fn closing_the_launderer_splits_the_trail_on_that_day() {
    let closed = with_reason(
        "You closed Fixture School of Motoring, and the money got away.",
        "quiet lessons",
    );
    assert_eq!(
        trail(&[close("E", "quiet lessons"), end_day(), end_day()]).sections,
        vec![
            section(None, vec![day_1(), day(2, DAY_2, Some(closed))]),
            section(
                Some("After you closed Fixture School of Motoring"),
                vec![
                    day_3(COULD_HAVE, None),
                    day(4, DAY_4, None),
                    day(5, DAY_5, None),
                ]
            ),
        ]
    );
}

/// Closing E stays the player's last move on it, whatever they do on another client later.
#[test]
fn giving_up_after_closing_the_launderer_still_splits_on_the_close() {
    let t = trail(&[close("E", "quiet lessons"), Action::GiveUp {}]);
    assert_eq!(
        t.sections[1].heading.as_deref(),
        Some("After you closed Fixture School of Motoring")
    );
    assert_eq!(t.sections[1].days.len(), 3);
}

#[test]
fn giving_up_is_the_last_days_move() {
    let t = trail(&[end_day(), Action::GiveUp {}]);
    assert_eq!(
        t.sections[0].days,
        vec![
            day_1(),
            day(2, DAY_2, line(WATCHED)),
            day_3(COULD_HAVE, line("You gave up.")),
        ]
    );
    assert_eq!(
        t.sections[1],
        section(
            Some("After you gave up"),
            vec![day(4, DAY_4, None), day(5, DAY_5, None)]
        )
    );
}

/// Moves on other clients never show: only that the launderer was still being watched.
#[test]
fn wrong_reports_leave_the_launderer_watched() {
    let t = trail(&[sar("C", "burst"), sar("A", "cash")]);
    assert_eq!(
        t.sections,
        vec![
            section(
                None,
                vec![
                    day_1(),
                    day(2, DAY_2, line(WATCHED)),
                    day_3(COULD_HAVE, line(WATCHED)),
                ]
            ),
            section(
                Some("After your last report"),
                vec![day(4, DAY_4, None), day(5, DAY_5, None)]
            ),
        ]
    );
}

#[test]
fn running_out_of_days_leaves_only_the_cash_out() {
    let t = trail(&[end_day(), end_day(), end_day()]);
    assert_eq!(t.sections[0].days.len(), 4);
    assert_eq!(t.sections[0].days[3], day(4, DAY_4, line(WATCHED)));
    assert_eq!(
        t.sections[1],
        section(Some("After your last day"), vec![day(5, DAY_5, None)])
    );
}

/// EXPECTED.md, "Opening later": days 1 and 2 are both history.
#[test]
fn every_day_before_the_opening_is_history() {
    let t = debrief_of(&Prepared::new(opening_on_day_3()), &[sar("E", "euros")]).trail;
    let you: Vec<Option<PlayerMove>> = t.sections[0].days.iter().map(|d| d.you.clone()).collect();
    assert_eq!(
        you,
        vec![
            line(NOT_YET),
            line(NOT_YET),
            Some(with_reason(
                "You reported Fixture School of Motoring. Caught.",
                "euros"
            )),
        ]
    );
}

// ── Cases without every part ────────────────────────────────────────────────────────────────

/// A format 6 file says neither which day the evidence was in nor what the cash-out day held.
#[test]
fn an_older_files_trail_marks_no_day_and_skips_what_it_lacks() {
    let t = trail_after(|s| {
        s.answer.report_from_day = None;
        s.answer.walkthrough.truncate(2);
    });
    assert_eq!(
        t.sections,
        vec![section(
            None,
            vec![day_1(), day(2, DAY_2, line("You gave up."))]
        )]
    );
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
        t.sections[0].days[1].new_alerts,
        ["payments of nearly the same size"]
    );
}

#[test]
fn other_clients_alerts_stay_out_of_the_trail() {
    let t = trail_after(|s| s.alerts = vec![alert("A", AlertRule::FunnelIn)]);
    let days = (1..=5).map(|day| (day, vec![])).collect::<Vec<_>>();
    assert_eq!(new_alerts(&t), days);
}

// ── The other four ──────────────────────────────────────────────────────────────────────────

/// A closed on day 2, C reported on day 3, B and D never decided.
#[test]
fn the_other_clients_show_the_players_move_and_the_right_reason() {
    let d = debrief_of(
        prepared(),
        &[
            close("A", "same flour bill"),
            sar("C", "burst"),
            Action::GiveUp {},
        ],
    );
    let other = |client: &str, name: &str, you: PlayerMove, right_reason: &str| OtherClient {
        client: ClientId::new(client),
        name: name.into(),
        you,
        right_reason: right_reason.into(),
    };
    let never = || line("You never decided.").unwrap();
    assert_eq!(
        d.others,
        vec![
            other(
                "A",
                "Test Street Bakery",
                with_reason("You closed this case on day 2.", "same flour bill"),
                "It pays the same flour mill £1,000 in cash every morning and takes card money \
                 from its till, as its card says: a bakery paying its supplier. \
                 [leak:model-answer-A]"
            ),
            other(
                "B",
                "Robin Testwell",
                never(),
                "A salary comes in from an employer and goes out as rent and a small spend at a \
                 local shop: the ordinary current account its card describes. \
                 [leak:model-answer-B]"
            ),
            other(
                "C",
                "Testmoor Athletic FC",
                with_reason(
                    "You reported this client on day 3, and they were innocent.",
                    "burst"
                ),
                "Four local businesses paid box renewals and sponsorship on one day, as its card \
                 says, and the money stayed put, moved only into the club's own ground fund. \
                 [leak:model-answer-C]"
            ),
            other(
                "D",
                "Test Travel",
                never(),
                "It pays its Australian tour operator in Australian dollars every day, as its \
                 card says, and the alert's large sums are a school's trip deposit and balance \
                 passed straight to that same operator. [leak:model-answer-D]"
            ),
        ]
    );
}
