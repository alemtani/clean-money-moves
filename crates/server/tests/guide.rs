//! Guided practice over HTTP (DESIGN.md §6.10): the fixture with `guide.json` as its guide. The
//! player takes the guide's decisions and no others. Expected values are from EXPECTED.md, "Guided
//! practice".

mod common;

use common::actions::{act, close, end_day, give_up, key, watch};
use common::{Options, TestServer, practice_fixture, status_and_json};
use game::leak::{LeakScanner, Moment};
use scenario::ClientId;
use serde_json::{Value, json};

async fn practice_server() -> TestServer {
    TestServer::start_with(Options::with_files(&[(
        "fixture/v1.json",
        &practice_fixture(),
    )]))
    .await
}

struct Played {
    s: TestServer,
    token: String,
    id: String,
}

impl Played {
    /// A guest's new game, and its first view.
    async fn start() -> (Played, Value) {
        let s = practice_server().await;
        let token = s.new_guest().await;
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
}

/// The day the app sends: each decision the view's steps ask for.
fn guided(view: &Value) -> Value {
    let steps = view["guide"].as_array().unwrap().iter();
    let decisions = steps.filter(|step| !step["decision"].is_null());
    let decisions = decisions
        .map(|step| json!({ "client": step["client"], "decision": step["decision"], "at": 2_000 }));
    end_day(&decisions.collect::<Vec<_>>())
}

/// Three days: A, D and B closed and E kept; E kept and C closed; E reported, and A, B and D closed.
#[tokio::test]
async fn following_the_guide_catches_the_launderer_and_scores_599() {
    let (game, mut view) = Played::start().await;
    for n in 1..=3 {
        assert_eq!(view["status"]["state"], "playing");
        let action = guided(&view);
        let (status, next) = game.send(n, &action).await;
        assert_eq!(status, 200, "{action}: {next}");
        view = next;
    }
    assert_eq!(view["status"]["outcome"], "caught");
    assert_eq!(view["status"]["last_day"], 3);

    let path = format!("/api/v1/games/{}/debrief", game.id);
    let response = game.s.get_as(&path, &game.token).send().await.unwrap();
    let (status, debrief) = status_and_json(response).await;
    assert_eq!(status, 200, "{debrief}");
    assert_eq!(debrief["score"]["total"], 599);
    assert_eq!(debrief["takeaways"][0]["title"], "What set off the alert?");
}

#[tokio::test]
async fn leaving_the_guide_is_refused_and_changes_nothing() {
    let (game, view) = Played::start().await;
    for off in [give_up(), end_day(&[watch("A"), close("D"), close("B")])] {
        let (status, body) = game.send(1, &off).await;
        assert_eq!(status, 422, "{body}");
        assert_eq!(
            body["message"],
            "guided practice takes the guide's decisions only"
        );
    }
    let (status, _) = game.send(1, &guided(&view)).await;
    assert_eq!(status, 200, "still at the same version");
}

#[tokio::test]
async fn no_practice_response_leaks_a_later_step() {
    let (game, new) = Played::start().await;
    let scanner = LeakScanner::new(&serde_json::from_str(&practice_fixture()).unwrap());
    let clean = |body: &Value, day: u8, queue: &[&str]| {
        let moment = Moment::Playing {
            day,
            queue: queue.iter().map(|c| ClientId::new(*c)).collect(),
        };
        assert_eq!(scanner.scan(&body.to_string(), &moment), vec![]);
    };
    clean(&new, 1, &["A", "D", "B", "E"]);
    let (_, refused) = game.send(1, &give_up()).await;
    clean(&refused, 1, &[]);
    let (_, day_2) = game.send(1, &guided(&new)).await;
    clean(&day_2, 2, &["E", "C"]);
}
