//! The leak test over HTTP (DECISIONS.md, Verification; EXPECTED.md, "Leak markers"): the
//! fixture played through every outcome, with every response a player can reach scanned by B3's
//! scanner (`game::leak`) for hidden information. While the game is playing nothing may carry a
//! `[leak:…]` marker, the launderer's role, `cash_out`, or a transaction or account first seen
//! after the current day; the response that ends the game carries its own verdict marker and no
//! other. The debrief's `200` isn't scanned: everything may be revealed there.
//!
//! Each step's moment is worked out by hand from EXPECTED.md, "The state machine on the
//! fixture", never read off the response.

mod common;

use std::path::Path;

use common::actions::{act, actions_path, close, decide, end_day, file_sar, give_up, key};
use common::{TestServer, seq_uuid};
use game::Outcome;
use game::leak::{LeakScanner, Moment};
use serde_json::{Value, json};

fn on_day(day: u8) -> Moment {
    Moment::Playing { day }
}

fn ended(outcome: Outcome, last_day: u8) -> Moment {
    Moment::Ended { outcome, last_day }
}

/// The marker on each outcome's verdict line in `v1.json`.
fn verdict_marker(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Caught => "[leak:verdict-caught]",
        Outcome::ClosedLaunderer => "[leak:verdict-closed-launderer]",
        Outcome::OutOfSars => "[leak:verdict-out-of-sars]",
        Outcome::MoneyGone => "[leak:verdict-money-gone]",
        Outcome::GaveUp => "[leak:verdict-gave-up]",
    }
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
    /// Start a game (player UUID 1, game UUID 2) and check every response on day 2, where it
    /// opens.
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
        played.assert_view("start", &body, on_day(2));
        let again = played.s.post(start).bearer_auth(&played.token);
        let (status, body) = text(again.send().await.unwrap()).await;
        assert_eq!(status, 409, "{body}");
        played.assert_clean("start again (game_exists)", &body, on_day(2));
        played.probe(on_day(2)).await;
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
        self.assert_view(&format!("{action}"), &body, moment);
        self.sent.push(Sent {
            key: key(n),
            action,
            body,
            moment,
        });
        self.probe(moment).await;
    }

    /// An action the rules refuse at the current version: `422`, checked at `moment`.
    async fn reject(&mut self, action: Value, moment: Moment) {
        let current = tag(u32::try_from(self.sent.len()).unwrap());
        let key = self.spare_key();
        let response = act(&self.s, &self.token, &self.id, &current, &key, &action).await;
        let (status, body) = text(response).await;
        assert_eq!(status, 422, "{action}: {body}");
        self.assert_clean(&format!("422 for {action}"), &body, moment);
    }

    /// Every other response a player can reach at `moment`.
    async fn probe(&mut self, moment: Moment) {
        let game = format!("/api/v1/games/{}", self.id);
        let (status, body) = text(self.get(&game).await).await;
        assert_eq!(status, 200);
        self.assert_view("GET game", &body, moment);
        // The case list never shows game data, so it's held to the strictest moment.
        let (status, body) = text(self.get("/api/v1/scenarios").await).await;
        assert_eq!(status, 200);
        self.assert_clean("case list", &body, on_day(1));
        self.probe_debrief(&game, moment).await;
        self.probe_stale_version(moment).await;
        self.reject(refused_at(moment), moment).await;
        self.probe_fixed_errors(&game, moment).await;
    }

    /// `409` while playing, scanned; after the end, `200` and not scanned.
    async fn probe_debrief(&self, game: &str, moment: Moment) {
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
    async fn probe_stale_version(&mut self, moment: Moment) {
        let key = self.spare_key();
        let response = act(&self.s, &self.token, &self.id, "\"v99\"", &key, &end_day()).await;
        let (status, body) = text(response).await;
        assert_eq!(status, 412, "{body}");
        self.assert_view("412 current_view", &body, moment);
    }

    /// `400`, `401`, `404` and `428`, whose bodies are fixed text.
    async fn probe_fixed_errors(&self, game: &str, moment: Moment) {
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
            (428, no_preconditions.json(&end_day())),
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
            self.assert_view(&format!("retry of {}", sent.action), &body, sent.moment);
        }
    }

    fn assert_clean(&self, what: &str, body: &str, moment: Moment) {
        assert_eq!(self.scanner.scan(body, moment), vec![], "{what}: {body}");
    }

    /// A body carrying a view: no leaks, and once ended, the outcome's own verdict marker.
    fn assert_view(&self, what: &str, body: &str, moment: Moment) {
        self.assert_clean(what, body, moment);
        if let Moment::Ended { outcome, .. } = moment {
            assert!(body.contains(verdict_marker(outcome)), "{what}: {body}");
        }
    }

    async fn get(&self, path: &str) -> reqwest::Response {
        self.s.get_as(path, &self.token).send().await.unwrap()
    }

    fn spare_key(&mut self) -> String {
        self.spare_keys += 1;
        format!("{:08}-bbbb-4bbb-8bbb-bbbbbbbbbbbb", self.spare_keys)
    }
}

/// An action the rules refuse at `moment`: a batch with a decision on an unknown client, or any
/// action after the end.
fn refused_at(moment: Moment) -> Value {
    match moment {
        Moment::Playing { .. } => file_sar("Z", "why Z"),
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

const WHY_C: &str = "burst of new senders";

// EXPECTED.md, "The state machine on the fixture": every outcome.

#[tokio::test]
async fn a_catch_on_day_2_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(file_sar("E", "why E"), ended(Outcome::Caught, 2))
        .await;
    g.retry_all().await;
}

#[tokio::test]
async fn a_catch_on_day_4_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(end_day(), on_day(3)).await;
    g.step(end_day(), on_day(4)).await;
    g.step(file_sar("E", "why E"), ended(Outcome::Caught, 4))
        .await;
    g.retry_all().await;
}

#[tokio::test]
async fn a_catch_after_a_wrong_sar_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(file_sar("C", WHY_C), on_day(3)).await;
    g.reject(file_sar("C", "why C"), on_day(3)).await;
    g.step(file_sar("E", "why E"), ended(Outcome::Caught, 3))
        .await;
    g.retry_all().await;
}

#[tokio::test]
async fn running_out_of_sars_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(file_sar("C", WHY_C), on_day(3)).await;
    g.step(file_sar("A", "why A"), ended(Outcome::OutOfSars, 3))
        .await;
    g.retry_all().await;
}

#[tokio::test]
async fn the_money_going_with_no_sar_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(end_day(), on_day(3)).await;
    g.step(end_day(), on_day(4)).await;
    g.step(end_day(), ended(Outcome::MoneyGone, 4)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn the_money_going_after_a_wrong_first_sar_on_day_4_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(end_day(), on_day(3)).await;
    g.step(end_day(), on_day(4)).await;
    g.step(file_sar("C", WHY_C), ended(Outcome::MoneyGone, 4))
        .await;
    g.retry_all().await;
}

#[tokio::test]
async fn closing_the_launderer_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(close("B", "salary in"), on_day(3)).await;
    g.reject(close("B", "again"), on_day(3)).await;
    g.reject(decide(&[("A", "sar", "a"), ("D", "sar", "d")]), on_day(3))
        .await;
    g.reject(decide(&[("A", "close", " ")]), on_day(3)).await;
    g.step(
        decide(&[("C", "sar", WHY_C), ("E", "close", "quiet")]),
        on_day(4),
    )
    .await;
    g.step(end_day(), ended(Outcome::ClosedLaunderer, 4)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn giving_up_on_day_2_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(give_up(), ended(Outcome::GaveUp, 2)).await;
    g.retry_all().await;
}

#[tokio::test]
async fn giving_up_on_day_3_leaks_nothing() {
    let mut g = Played::start().await;
    g.step(end_day(), on_day(3)).await;
    g.step(give_up(), ended(Outcome::GaveUp, 3)).await;
    g.retry_all().await;
}
