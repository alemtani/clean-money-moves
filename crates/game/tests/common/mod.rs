//! Shared by the integration tests: the hand-written fixture, loaded once, and plays on it.

#![allow(dead_code)] // Each test binary uses its own subset.

use std::path::Path;
use std::sync::OnceLock;

use game::view::GameView;
use game::{Action, Game, GameId, Prepared, apply, build_view, replay};
use scenario::queue::Decision;
use scenario::{ClientId, Day, Scenario, TxnId};

pub fn fixture() -> &'static Scenario {
    static FIXTURE: OnceLock<Scenario> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios/fixture/v1.json");
        scenario::load_file(&path).expect("the fixture loads")
    })
}

/// The fixture with its scenario-only parts built, once.
pub fn prepared() -> &'static Prepared {
    static PREPARED: OnceLock<Prepared> = OnceLock::new();
    PREPARED.get_or_init(|| Prepared::new(fixture().clone()))
}

/// The fixture after `edit`. Its alerts aren't worked out again.
pub fn edited(edit: impl FnOnce(&mut Scenario)) -> Prepared {
    let mut scenario = fixture().clone();
    edit(&mut scenario);
    Prepared::new(scenario)
}

/// The fixture as guided practice, with `guide.json` as its guide.
pub fn practice() -> Prepared {
    let guide = include_str!("../../../../fixtures/scenarios/fixture/guide.json");
    edited(|s| s.answer.guide = Some(serde_json::from_str(guide).expect("the guide loads")))
}

/// The fixture with E laundering from day 3 (`t21`): EXPECTED.md, "Laundering from day 3".
pub fn laundering_from_day_3() -> Prepared {
    let from_day_3 = ["t21", "t22", "t29", "t30", "t36"];
    edited(|s| s.answer.laundering_txns = from_day_3.map(TxnId::new).into())
}

// ── Actions ─────────────────────────────────────────────────────────────────────────────────

pub fn start() -> Action {
    Action::StartDay {}
}

pub fn watch(client: &str) -> Action {
    decide(client, Decision::Watch)
}

pub fn close(client: &str) -> Action {
    decide(client, Decision::Close)
}

pub fn report(client: &str) -> Action {
    decide(client, Decision::Report)
}

pub fn give_up() -> Action {
    Action::GiveUp {}
}

fn decide(client: &str, decision: Decision) -> Action {
    Action::Decide {
        client: ClientId::new(client),
        decision,
    }
}

/// Every day's actions, one after the other.
pub fn days<const N: usize>(days: [&[Action]; N]) -> Vec<Action> {
    days.concat()
}

// ── Plays ───────────────────────────────────────────────────────────────────────────────────

/// The fixture's game after `actions`, every one of which must be accepted.
pub fn play(actions: &[Action]) -> Game {
    play_on(prepared(), actions)
}

pub fn play_on(prepared: &Prepared, actions: &[Action]) -> Game {
    replay(prepared, actions).expect("every action is legal")
}

/// The view of `game`, as game `g1`.
pub fn view_on(prepared: &Prepared, game: &Game) -> GameView {
    build_view(prepared, &GameId::new("g1"), 0, game)
}

pub fn view(actions: &[Action]) -> GameView {
    view_on(prepared(), &play(actions))
}

/// The view with `client` in front on `day`, everyone before them kept under watch.
pub fn seeing(prepared: &Prepared, day: Day, client: &str) -> GameView {
    let mut game = Game::start(prepared);
    loop {
        let view = view_on(prepared, &game);
        let Game::Playing { day: today, .. } = game else {
            panic!("{client} is never in front on day {day}");
        };
        let next = match &view.client {
            Some(front) if today == day && front.id.as_str() == client => return view,
            Some(front) => watch(front.id.as_str()),
            None => start(),
        };
        game = apply(&game, next, prepared).expect("a watch is always legal");
    }
}
