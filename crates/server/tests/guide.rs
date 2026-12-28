//! Guided practice over HTTP (DESIGN.md §6.10): the fixture with `guide.json` as its guide. The
//! player takes the guide's decisions and no others, and the score is there at once, without Jev.

mod common;

use common::actions::{act, key};
use common::jev::JevStub;
use common::{FIXTURE, Options, TestServer, status_and_json};
use game::leak::{LeakScanner, Moment};
use serde_json::{Value, json};

/// `fixture/v1.json` as guided practice.
fn practice() -> Value {
    let guide = include_str!("../../../fixtures/scenarios/fixture/guide.json");
    let mut practice: Value = serde_json::from_str(FIXTURE).unwrap();
    practice["answer"]["guide"] = serde_json::from_str(guide).unwrap();
    practice
}

async fn practice_server(jev: &JevStub) -> TestServer {
    TestServer::start_with(Options {
        scenarios: vec![("fixture/v1.json".into(), practice().to_string())],
        ..Options::with_jev(jev.url())
    })
    .await
}

/// The day's batch, as the app makes it from the view's steps.
fn guided_batch(view: &Value) -> Value {
    let steps = view["guide"].as_array().expect("a practice view has steps");
    let decided = steps
        .iter()
        .filter(|s| s["decision"].is_object() && s["decision"]["kind"] != "edd");
    let decisions: Vec<Value> = decided
        .map(|s| {
            json!({
                "client": s["client"],
                "decision": s["decision"]["kind"],
                "reason": s["decision"]["reason"],
            })
        })
        .collect();
    json!({ "type": "end_day", "decisions": decisions })
}

struct Played {
    s: TestServer,
    token: String,
    id: String,
}

impl Played {
    /// A new player's game, and its first view.
    async fn start(jev: &JevStub) -> (Played, Value) {
        let s = practice_server(jev).await;
        let token = s.new_player().await;
        let start = s.post("/api/v1/scenarios/fixture/games");
        let response = start.bearer_auth(&token).send().await.unwrap();
        let (status, body) = status_and_json(response).await;
        assert_eq!(status, 201, "{body}");
        let id = body["view"]["game_id"].as_str().unwrap().to_owned();
        (Played { s, token, id }, body["view"].clone())
    }

    /// The `n`th action (1-based), sent at version `n - 1`.
    async fn send(&self, n: u32, action: &Value) -> (u16, Value) {
        let tag = format!("\"v{}\"", n - 1);
        let response = act(&self.s, &self.token, &self.id, &tag, &key(n), action).await;
        status_and_json(response).await
    }

    async fn debrief(&self) -> Value {
        let path = format!("/api/v1/games/{}/debrief", self.id);
        let response = self.s.get_as(&path, &self.token).send().await.unwrap();
        let (status, body) = status_and_json(response).await;
        assert_eq!(status, 200, "{body}");
        body
    }
}

fn first_title(view: &Value) -> &Value {
    &view["guide"][0]["title"]
}

/// EXPECTED.md, "Guided practice": 23 of 30, caught on day 3 for a floor of 400, 475 in all.
#[tokio::test]
async fn following_the_guide_scores_475_at_once_without_jev() {
    let jev = JevStub::start().await;
    let (game, day_2) = Played::start(&jev).await;
    assert_eq!(first_title(&day_2), "One step at a time");
    let (status, day_3) = game.send(1, &guided_batch(&day_2)).await;
    assert_eq!(status, 200);
    assert_eq!(first_title(&day_3), "Yesterday's burst is over");
    let (status, ended) = game.send(2, &guided_batch(&day_3)).await;
    assert_eq!(status, 200);
    assert_eq!(ended["status"]["outcome"], "caught");
    assert_eq!(ended["guide"], Value::Null);

    let debrief = game.debrief().await;
    assert_eq!(debrief["grading"]["status"], "not_needed");
    assert_eq!(debrief["grading"]["score"]["earned"], 23.0);
    assert_eq!(debrief["grading"]["score"]["total"], 475);
    assert_eq!(debrief["takeaways"][0]["title"], "What set off the alert?");
    assert_eq!(jev.requests(), Vec::<Value>::new());
}

#[tokio::test]
async fn leaving_the_guide_is_refused_and_changes_nothing() {
    let jev = JevStub::start().await;
    let (game, day_2) = Played::start(&jev).await;
    for off in [
        json!({ "type": "give_up" }),
        json!({ "type": "end_day", "decisions": [] }),
    ] {
        let (status, body) = game.send(1, &off).await;
        assert_eq!(status, 422, "{body}");
        assert_eq!(
            body["message"],
            "guided practice takes the guide's decisions only"
        );
    }
    let (status, _) = game.send(1, &guided_batch(&day_2)).await;
    assert_eq!(status, 200, "still at the first version");
}

#[tokio::test]
async fn no_practice_response_leaks_a_later_step() {
    let jev = JevStub::start().await;
    let (game, day_2) = Played::start(&jev).await;
    let scanner = LeakScanner::new(&serde_json::from_value(practice()).unwrap());
    let clean = |body: &Value, day| {
        assert_eq!(
            scanner.scan(&body.to_string(), Moment::Playing { day }),
            vec![]
        );
    };
    clean(&day_2, 2);
    let (_, refused) = game.send(1, &json!({ "type": "give_up" })).await;
    clean(&refused, 2);
    let (_, day_3) = game.send(1, &guided_batch(&day_2)).await;
    clean(&day_3, 3);
}
