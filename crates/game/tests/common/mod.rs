//! Shared by the integration tests: the hand-written fixture, loaded once, and plays on it.

#![allow(dead_code)] // Each test binary uses its own subset.

use std::path::Path;
use std::sync::OnceLock;

use game::view::{GameView, QueuedClient};
use game::{Action, DayDecision, Game, GameId, Millis, Prepared, apply, build_view, replay};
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

pub fn watch(client: &str) -> DayDecision {
    decide(client, Decision::Watch)
}

pub fn close(client: &str) -> DayDecision {
    decide(client, Decision::Close)
}

pub fn report(client: &str) -> DayDecision {
    decide(client, Decision::Report)
}

fn decide(client: &str, decision: Decision) -> DayDecision {
    DayDecision {
        client: ClientId::new(client),
        decision,
        at: Millis(2_000),
    }
}

/// A day over, with these decisions.
pub fn end_day(decisions: &[DayDecision]) -> Action {
    Action::EndDay {
        started_at: Millis(1_000),
        decisions: decisions.to_vec(),
        ended_at: Millis(3_000),
    }
}

pub fn give_up() -> Action {
    Action::GiveUp {}
}

/// The day over with everyone in `view`'s queue kept.
pub fn keep_all(view: &GameView) -> Action {
    let kept = view.queue.iter().map(|q| watch(q.client.id.as_str()));
    end_day(&kept.collect::<Vec<_>>())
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

/// What the player sees of `client` on `day`, everyone kept until then.
pub fn seeing(prepared: &Prepared, day: Day, client: &str) -> QueuedClient {
    let mut game = Game::start(prepared);
    // Each step is a later day, so `day` comes within `day` of them or never.
    for _ in 0..day {
        let view = view_on(prepared, &game);
        if matches!(game, Game::Playing { day: today, .. } if today == day) {
            return in_queue(&view, client);
        }
        game = apply(&game, keep_all(&view), prepared).expect("the game ended before then");
    }
    panic!("{client} is never in the queue on day {day}");
}

/// `client`, who must be in `view`'s queue.
pub fn in_queue(view: &GameView, client: &str) -> QueuedClient {
    let mut queue = view.queue.iter();
    let found = queue.find(|q| q.client.id.as_str() == client);
    found.expect("they're in the queue").clone()
}
