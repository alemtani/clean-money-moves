//! The leak test over HTTP (DECISIONS.md, Verification; EXPECTED.md, "Leak markers"): the
//! fixture played through every outcome, with every response a player can reach scanned by B3's
//! scanner (`game::leak`) for hidden information. Nothing may carry a `[leak:…]` marker, the
//! launderer's role before the game ends on them, `cash_out`, a transaction or account first seen after
//! the current day, or a client who isn't in the day's queue. The debrief's `200` isn't scanned: everything may be revealed there.
//!
//! Each step's moment is worked out by hand from EXPECTED.md, "The state machine on the
//! fixture", never read off the response.

mod common;

use std::path::Path;

use common::actions::{act, actions_path, close, day_kept, end_day, give_up, key, report, watch};
use common::{TestServer, seq_uuid};
use game::Outcome;
use game::leak::{Leak, LeakScanner, Moment};
use scenario::ClientId;
use serde_json::{Value, json};

/// `day`, with `clients` in its queue.
fn on_day(day: u8, clients: &str) -> Moment {
    let id = |client: char| ClientId::new(client.to_string());
    Moment::Playing {
        day,
        queue: clients.chars().map(id).collect(),
    }
}

fn ended(outcome: Outcome, last_day: u8) -> Moment {
    Moment::Ended { outcome, last_day }
}

fn scanner() -> LeakScanner {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios/fixture/v1.json");
    LeakScanner::new(&scenario::load_file(&path).expect("the fixture loads"))
}

/// An applied action and its first answer, for retrying at the end.
struct Sent {
    key: String,
    action: Value,
    body: String,
    moment: Moment,
}

/// One player's game on the fixture, started over the API, with every response scanned.
struct Played {
    s: TestServer,
    scanner: LeakScanner,
    token: String,
    id: String,
    sent: Vec<Sent>,
    /// Keys for requests that store nothing (`412`, `422`), so none is ever reused.
    spare_keys: u32,
}

impl Played {
    /// Start a game (player UUID 1, game UUID 2) and check every response on its first day.
    async fn start() -> Played {
        let s = TestServer::start().await;
        let token = s.new_player().await;
        let mut played = Played {
            scanner: scanner(),
            id: seq_uuid(2),
            token,
            s,
            sent: Vec::new(),
            spare_keys: 0,
        };
        let start = "/api/v1/scenarios/fixture/games";
        let response = played.s.post(start).bearer_auth(&played.token);
        let (status, body) = text(response.send().await.unwrap()).await;
        assert_eq!(status, 201);
        played.assert_clean("start", &body, &on_day(1, QUEUES[0]));
        let again = played.s.post(start).bearer_auth(&played.token);
        let (status, body) = text(again.send().await.unwrap()).await;
        assert_eq!(status, 409, "{body}");
        played.assert_clean("start again (game_exists)", &body, &on_day(1, QUEUES[0]));
        played.probe(&on_day(1, QUEUES[0])).await;
        played
    }

    /// Apply `action` at the current version; its response is made at `moment`.
    async fn step(&mut self, action: Value, moment: Moment) {
        let n = u32::try_from(self.sent.len()).unwrap() + 1;
        let response = act(
            &self.s,
            &self.token,
            &self.id,
            &tag(n - 1),
            &key(n),
            &action,
        )
        .await;
        let (status, body) = text(response).await;
        assert_eq!(status, 200, "{action}: {body}");
        self.assert_clean(&format!("{action}"), &body, &moment);
        self.sent.push(Sent {
            key: key(n),
            action,
            body,
            moment: moment.clone(),
        });
        self.probe(&moment).await;
    }

    /// An action the rules refuse at the current version: `422`, checked at `moment`.
    async fn reject(&mut self, action: Value, moment: &Moment) {
        let current = tag(u32::try_from(self.sent.len()).unwrap());
        let key = self.spare_key();
        let response = act(&self.s, &self.token, &self.id, &current, &key, &action).await;
        let (status, body) = text(response).await;
        assert_eq!(status, 422, "{action}: {body}");
        self.assert_clean(&format!("422 for {action}"), &body, moment);
    }

    /// Every other response a player can reach at `moment`.
    async fn probe(&mut self, moment: &Moment) {
        let game = format!("/api/v1/games/{}", self.id);
        let (status, body) = text(self.get(&game).await).await;
        assert_eq!(status, 200);
        self.assert_clean("GET game", &body, moment);
        // The case list never shows game data, so it's held to the strictest moment. The one
        // exception is an ended game's score.
        let (status, body) = text(self.get("/api/v1/scenarios").await).await;
        assert_eq!(status, 200);
        let allowed = match moment {
            Moment::Playing { .. } => vec![],
            Moment::Ended { .. } => vec![Leak::Score],
        };
        assert_eq!(self.scanner.scan(&body, &on_day(1, "")), allowed, "{body}");
        self.probe_debrief(&game, moment).await;
        self.probe_stale_version(moment).await;
        self.reject(refused_at(moment), moment).await;
        self.probe_fixed_errors(&game, moment).await;
    }

    /// `409` while playing, scanned; after the end, `200` and not scanned.
    async fn probe_debrief(&self, game: &str, moment: &Moment) {
        let (status, body) = text(self.get(&format!("{game}/debrief")).await).await;
        match moment {
            Moment::Playing { .. } => {
                assert_eq!(status, 409, "{body}");
                self.assert_clean("debrief while playing", &body, moment);
            }
            Moment::Ended { .. } => assert_eq!(status, 200, "{body}"),
        }
    }

    /// A stale `If-Match`: `412` with the current view.
    async fn probe_stale_version(&mut self, moment: &Moment) {
        let key = self.spare_key();
        let response = act(&self.s, &self.token, &self.id, "\"v99\"", &key, &day_kept()).await;
        let (status, body) = text(response).await;
        assert_eq!(status, 412, "{body}");
        self.assert_clean("412 current_view", &body, moment);
    }

    /// `400`, `401`, `404` and `428`, whose bodies are fixed text.
    async fn probe_fixed_errors(&self, game: &str, moment: &Moment) {
        let actions = actions_path(&self.id);
        let n = u32::try_from(self.sent.len()).unwrap();
        let bad_body = self.s.post(&actions).bearer_auth(&self.token);
        let bad_body = bad_body
            .header("if-match", tag(n))
            .header("idempotency-key", key(99));
        let no_preconditions = self.s.post(&actions).bearer_auth(&self.token);
        let requests = [
            (400, bad_body.json(&json!({ "type": "launder" }))),
            (401, self.s.get(game)),
            (404, self.s.get_as("/api/v1/games/nope", &self.token)),
            (428, no_preconditions.json(&day_kept())),
        ];
        for (expected, request) in requests {
            let (status, body) = text(request.send().await.unwrap()).await;
            assert_eq!(status, expected, "{body}");
            self.assert_clean(&format!("{expected}"), &body, moment);
        }
    }

    /// Retry every applied action: its stored response, byte for byte, made at its own moment.
    async fn retry_all(&self) {
        for sent in &self.sent {
            let stale = "\"v99\"";
            let response = act(
                &self.s,
                &self.token,
                &self.id,
                stale,
                &sent.key,
                &sent.action,
            )
            .await;
            let (status, body) = text(response).await;
            assert_eq!(status, 200);
            assert_eq!(body, sent.body, "retry of {}", sent.action);
            self.assert_clean(&format!("retry of {}", sent.action), &body, &sent.moment);
        }
    }

    fn assert_clean(&self, what: &str, body: &str, moment: &Moment) {
        assert_eq!(self.scanner.scan(body, moment), vec![], "{what}: {body}");
    }

    async fn get(&self, path: &str) -> reqwest::Response {
        self.s.get_as(path, &self.token).send().await.unwrap()
    }

    fn spare_key(&mut self) -> String {
        self.spare_keys += 1;
        format!("{:08}-bbbb-4bbb-8bbb-bbbbbbbbbbbb", self.spare_keys)
    }
}

/// An action the rules refuse at `moment`: a decision on an unknown client, or any action after the
/// end.
fn refused_at(moment: &Moment) -> Value {
    match moment {
        Moment::Playing { .. } => end_day(&[report("Z")]),
        Moment::Ended { .. } => give_up(),
    }
}

fn tag(version: u32) -> String {
    format!("\"v{version}\"")
}

async fn text(response: reqwest::Response) -> (u16, String) {
    let status = response.status().as_u16();
    (status, response.text().await.unwrap())
}

/// Each day's queue with everyone in it kept (EXPECTED.md, "The queue").
const QUEUES: [&str; 4] = ["ADBE", "ADEC", "ADEB", "ADE"];

impl Played {
    /// Play days 1 to `last` with everyone kept, to the next.
    async fn keep_all(&mut self, last: u8) {
        for day in 1..=last {
            let next = on_day(day + 1, QUEUES[usize::from(day)]);
            self.step(day_kept(), next).await;
        }
    }
}

// EXPECTED.md, "The state machine on the fixture": every outcome.

#[tokio::test]
async fn a_catch_on_day_1_leaks_nothing() {
    let mut g = Played::start().await;
    let day_1 = end_day(&[watch("A"), watch("D"), watch("B"), report("E")]);
    g.step(day_1, ended(Outcome::Caught, 1)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn a_catch_on_day_4_leaks_nothing() {
    let mut g = Played::start().await;
    g.keep_all(3).await;
    let day_4 = end_day(&[watch("A"), watch("D"), report("E")]);
    g.step(day_4, ended(Outcome::Caught, 4)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn two_wrong_reports_leak_nothing() {
    let mut g = Played::start().await;
    let two = end_day(&[report("A"), report("D")]);
    g.reject(two, &on_day(1, QUEUES[0])).await;
    g.step(end_day(&[report("A")]), on_day(2, "DEC")).await;
    let day_2 = end_day(&[report("D")]);
    g.step(day_2, ended(Outcome::OutOfReports, 2)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn the_money_going_leaks_nothing() {
    let mut g = Played::start().await;
    g.keep_all(3).await;
    g.step(day_kept(), ended(Outcome::MoneyGone, 4)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn closing_the_launderer_leaks_nothing() {
    let mut g = Played::start().await;
    // The server doesn't say whether someone who isn't waiting exists.
    for client in ["C", "Z"] {
        let day_1 = end_day(&[close("A"), close(client)]);
        g.reject(day_1, &on_day(1, QUEUES[0])).await;
    }
    let day_1 = end_day(&[close("A"), close("D"), close("B"), close("E")]);
    g.step(day_1, ended(Outcome::ClosedLaunderer, 1)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn giving_up_leaks_nothing() {
    let mut g = Played::start().await;
    g.keep_all(1).await;
    g.step(give_up(), ended(Outcome::GaveUp, 2)).await;
    g.retry_all().await;
}
