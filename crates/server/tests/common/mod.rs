//! The integration harness: the real app over real HTTP, with a temporary SQLite database, a
//! temporary `SCENARIOS_DIR` holding the fixture, and deterministic IDs and time.
//!
//! Every integration test file includes this with `mod common;`. Each uses only part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use serde_json::{Value, json};
use server::{
    ApiKey, Clock, Config, Deps, GoogleConfig, IdSource, JevConfig, StartupError, Testers,
};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use uuid::Uuid;

pub mod actions;
pub mod google;
pub mod jev;

/// The fixture scenario file, as shipped.
pub const FIXTURE: &str = include_str!("../../../../fixtures/scenarios/fixture/v1.json");

/// DESIGN.md §2.2's words for `outcome`.
pub fn verdict(outcome: &str) -> Value {
    let (headline, detail) = match outcome {
        "caught" => (
            "You caught the launderer",
            "Your report went in before the money got away.",
        ),
        "closed_launderer" => (
            "You cleared the launderer",
            "You closed their case without a report, and the money got away.",
        ),
        "out_of_sars" => (
            "You're out of reports",
            "Both went to innocent clients, and the launderer got away.",
        ),
        "money_gone" => (
            "The money's gone",
            "The launderer cashed out before you reported them.",
        ),
        "gave_up" => (
            "You gave up",
            "The case is closed, and the launderer got away.",
        ),
        _ => unreachable!("{outcome}"),
    };
    json!({ "headline": headline, "detail": detail })
}

/// The clock's starting time: 2023-11-14 22:13:20 UTC.
pub const START_MS: i64 = 1_700_000_000_000;

/// The `n`th UUID [`SeqIds`] hands out (1-based): `00000000-0000-4000-8000-00000000000n`.
pub fn seq_uuid(n: u64) -> String {
    format!("00000000-0000-4000-8000-{n:012x}")
}

/// A response header's value, if present.
pub fn header(response: &reqwest::Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .map(|v| v.to_str().unwrap().to_owned())
}

/// An error response's body (`server::api::ApiError`) with no game ID or view.
pub fn error_body(code: &str, message: &str) -> serde_json::Value {
    serde_json::json!({ "code": code, "message": message, "game_id": null, "current_view": null })
}

/// A response's status and JSON body.
pub async fn status_and_json(response: reqwest::Response) -> (u16, serde_json::Value) {
    let status = response.status().as_u16();
    (status, response.json().await.unwrap())
}

/// `t01` to `t<n>`, with the school trip in place.
pub fn txns_through(n: usize) -> Vec<String> {
    let mut ids: Vec<String> = (1..=n).map(|i| format!("t{i:02}")).collect();
    // D's school trip (EXPECTED.md, "Released transactions"): t38 and t39 on day 3, t40 and
    // t41 on day 4, each in its place by time.
    for (after, id) in [
        ("t23", "t38"),
        ("t26", "t39"),
        ("t32", "t40"),
        ("t33", "t41"),
    ] {
        if let Some(i) = ids.iter().position(|t| t == after) {
            ids.insert(i + 1, id.to_owned());
        }
    }
    ids
}

/// A clock that only moves when told to.
pub struct FixedClock(AtomicI64);

impl FixedClock {
    pub fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// IDs in sequence: the `n`th token is 32 bytes of `n`, the `n`th UUID is [`seq_uuid`]`(n)`.
#[derive(Default)]
pub struct SeqIds {
    tokens: AtomicU64,
    uuids: AtomicU64,
}

impl IdSource for SeqIds {
    fn token_bytes(&self) -> [u8; 32] {
        let n = self.tokens.fetch_add(1, Ordering::SeqCst) + 1;
        [u8::try_from(n).expect("at most 255 tokens per test"); 32]
    }

    fn uuid(&self) -> Uuid {
        let n = self.uuids.fetch_add(1, Ordering::SeqCst) + 1;
        Uuid::parse_str(&seq_uuid(n)).unwrap()
    }
}

/// How to start a [`TestServer`].
pub struct Options {
    /// `TESTER_EMAILS`: who has a tester's powers. Unset by default.
    pub testers: Option<String>,
    /// `TEST_ACCOUNT_TOKEN`: the token that makes test accounts. Unset by default.
    pub test_token: Option<String>,
    /// Files in `SCENARIOS_DIR`, as (path relative to it, contents).
    pub scenarios: Vec<(String, String)>,
    /// Files in `WEB_DIR`, as (path relative to it, contents); `None` leaves `WEB_DIR` unset.
    pub web: Option<Vec<(String, String)>>,
    /// The Decisions API's URL, with an API key; `None` leaves the key unset, so every grading
    /// round fails without a request.
    pub jev: Option<String>,
    /// Google's token URL; `None` leaves sign-in unconfigured.
    pub google: Option<String>,
}

impl Default for Options {
    /// Only the fixture at `fixture/v1.json`.
    fn default() -> Self {
        Options {
            testers: None,
            test_token: None,
            scenarios: vec![("fixture/v1.json".into(), FIXTURE.into())],
            web: None,
            jev: None,
            google: None,
        }
    }
}

impl Options {
    /// Exactly these files in `SCENARIOS_DIR`.
    pub fn with_files(files: &[(&str, &str)]) -> Options {
        Options {
            testers: None,
            test_token: None,
            scenarios: files
                .iter()
                .map(|(path, contents)| ((*path).to_owned(), (*contents).to_owned()))
                .collect(),
            web: None,
            jev: None,
            google: None,
        }
    }

    /// The fixture, and grading through the Decisions API at `url`.
    pub fn with_jev(url: &str) -> Options {
        Options {
            jev: Some(url.to_owned()),
            ..Options::default()
        }
    }

    /// The fixture, and sign-in through the token endpoint at `url`.
    pub fn with_google(url: &str) -> Options {
        Options {
            google: Some(url.to_owned()),
            ..Options::default()
        }
    }

    /// The fixture, and exactly these files in `WEB_DIR`.
    pub fn with_web(files: &[(&str, &str)]) -> Options {
        Options {
            web: Some(
                files
                    .iter()
                    .map(|(path, contents)| ((*path).to_owned(), (*contents).to_owned()))
                    .collect(),
            ),
            ..Options::default()
        }
    }
}

/// The app, running on a local port.
pub struct TestServer {
    base: String,
    metrics_base: String,
    client: reqwest::Client,
    dir: TempDir,
    testers: Option<String>,
    test_token: Option<String>,
    web: bool,
    jev: Option<String>,
    google: Option<String>,
    clock: Arc<FixedClock>,
    ids: Arc<SeqIds>,
    task: JoinHandle<()>,
}

impl TestServer {
    /// The fixture, a fresh database, no testers.
    pub async fn start() -> TestServer {
        TestServer::start_with(Options::default()).await
    }

    pub async fn start_with(opts: Options) -> TestServer {
        TestServer::try_start(opts).await.expect("server starts")
    }

    pub async fn try_start(opts: Options) -> Result<TestServer, StartupError> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("scenarios")).unwrap();
        for (path, contents) in &opts.scenarios {
            write_file(&dir.path().join("scenarios").join(path), contents);
        }
        if let Some(files) = &opts.web {
            std::fs::create_dir(dir.path().join("web")).unwrap();
            for (path, contents) in files {
                write_file(&dir.path().join("web").join(path), contents);
            }
        }
        let clock = Arc::new(FixedClock(AtomicI64::new(START_MS)));
        let web = opts.web.is_some();
        let flags = Flags {
            testers: opts.testers,
            test_token: opts.test_token,
            web,
            jev: opts.jev,
            google: opts.google,
        };
        launch(dir, flags, clock, Arc::default()).await
    }

    /// Stop the server and start it again on the same database and scenario files, with the
    /// clock and IDs carrying on where they were.
    pub async fn restart(self) -> TestServer {
        self.try_restart().await.expect("server restarts")
    }

    pub async fn try_restart(self) -> Result<TestServer, StartupError> {
        self.task.abort();
        let _ = self.task.await;
        let flags = Flags {
            testers: self.testers,
            test_token: self.test_token,
            web: self.web,
            jev: self.jev,
            google: self.google,
        };
        launch(self.dir, flags, self.clock, self.ids).await
    }

    /// Restart with these settings instead.
    pub async fn restart_with(
        mut self,
        testers: Option<&str>,
        test_token: Option<&str>,
    ) -> TestServer {
        self.testers = testers.map(str::to_owned);
        self.test_token = test_token.map(str::to_owned);
        self.restart().await
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub fn get(&self, path: &str) -> reqwest::RequestBuilder {
        self.client.get(self.url(path))
    }

    /// The metrics page, from its own port.
    pub async fn metrics(&self) -> reqwest::Response {
        let url = format!("{}/metrics", self.metrics_base);
        self.client.get(url).send().await.unwrap()
    }

    /// A `GET` as the player holding `token`.
    pub fn get_as(&self, path: &str, token: &str) -> reqwest::RequestBuilder {
        self.get(path).bearer_auth(token)
    }

    pub fn post(&self, path: &str) -> reqwest::RequestBuilder {
        self.client.post(self.url(path))
    }

    pub fn patch(&self, path: &str) -> reqwest::RequestBuilder {
        self.client.patch(self.url(path))
    }

    pub fn delete(&self, path: &str) -> reqwest::RequestBuilder {
        self.client.delete(self.url(path))
    }

    /// A new signed-in player, without a verified email, and their session's token.
    pub async fn new_player(&self) -> String {
        self.new_account(None).await
    }

    /// A new signed-in player with this email, and their session's token. The account is stored
    /// straight into the database; `sign_in.rs` tests signing in itself.
    pub async fn new_account(&self, email: Option<&str>) -> String {
        let token = self.new_guest().await;
        self.db()
            .execute(
                "INSERT INTO accounts (player_id, google_sub, email, alias, created_at)
                 SELECT player_id, 'google-' || player_id, ?2, 'alias-' || player_id, ?3
                 FROM sessions WHERE token_hash = ?1",
                rusqlite::params![server::auth::token_hash(&token), email, START_MS],
            )
            .unwrap();
        token
    }

    /// Create a guest session, with its new player, and return its token.
    pub async fn new_guest(&self) -> String {
        let response = self.post("/api/v1/sessions").send().await.unwrap();
        assert_eq!(response.status(), 201);
        let body: serde_json::Value = response.json().await.unwrap();
        body["token"].as_str().unwrap().to_owned()
    }

    pub fn clock(&self) -> &FixedClock {
        &self.clock
    }

    /// A second connection to the server's database, to check or seed stored rows.
    pub fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.dir.path().join("db.sqlite")).unwrap()
    }

    pub fn scenarios_dir(&self) -> PathBuf {
        self.dir.path().join("scenarios")
    }

    /// Write a file in `SCENARIOS_DIR` (picked up at the next restart).
    pub fn write_scenario(&self, path: &str, contents: &str) {
        write_file(&self.scenarios_dir().join(path), contents);
    }

    pub fn remove_scenario(&self, path: &str) {
        std::fs::remove_file(self.scenarios_dir().join(path)).unwrap();
    }

    /// A new signed-in player (UUID 1 in a fresh server) with game `g-1` on the fixture, seeded with
    /// `actions`; the player's token.
    pub async fn player_with_seeded_game(&self, actions: &[&str]) -> String {
        let token = self.new_player().await;
        self.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), actions));
        token
    }

    /// Store a game straight into the database, with its actions as API JSON, for tests that
    /// need games before the endpoints that make them.
    pub fn seed_game(&self, game: &SeedGame) {
        let db = self.db();
        db.execute(
            "INSERT INTO games (id, player_id, scenario_id, scenario_version, created_at, last_action_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            rusqlite::params![game.id, game.player_id, game.scenario_id, game.version, START_MS],
        )
        .unwrap();
        for (i, action) in game.actions.iter().enumerate() {
            db.execute(
                "INSERT INTO actions (game_id, seq, idempotency_key, action, response, created_at)
                 VALUES (?1, ?2, ?3, ?4, '{}', ?5)",
                rusqlite::params![
                    game.id,
                    i64::try_from(i + 1).unwrap(),
                    format!("key-{}", i + 1),
                    action,
                    START_MS
                ],
            )
            .unwrap();
        }
    }
}

pub struct SeedGame<'a> {
    pub id: &'a str,
    pub player_id: &'a str,
    pub scenario_id: &'a str,
    pub version: u32,
    pub actions: &'a [&'a str],
}

impl<'a> SeedGame<'a> {
    /// A game on the fixture's version 1.
    pub fn on_fixture(id: &'a str, player_id: &'a str, actions: &'a [&'a str]) -> Self {
        SeedGame {
            id,
            player_id,
            scenario_id: "fixture",
            version: 1,
            actions,
        }
    }
}

/// What a [`TestServer`] keeps across a restart.
struct Flags {
    testers: Option<String>,
    test_token: Option<String>,
    web: bool,
    jev: Option<String>,
    google: Option<String>,
}

async fn launch(
    dir: TempDir,
    flags: Flags,
    clock: Arc<FixedClock>,
    ids: Arc<SeqIds>,
) -> Result<TestServer, StartupError> {
    let Flags {
        testers,
        test_token,
        web,
        jev,
        google,
    } = flags;
    let config = Config {
        scenarios_dir: dir.path().join("scenarios"),
        database_path: dir.path().join("db.sqlite"),
        testers: Testers::parse(testers.as_deref().unwrap_or_default()),
        test_account_token: test_token.clone().map(ApiKey),
        web_dir: web.then(|| dir.path().join("web")),
        jev: JevConfig {
            url: jev
                .clone()
                .unwrap_or_else(|| "http://127.0.0.1:9/unused".into()),
            key: jev.is_some().then(|| ApiKey("test-key".into())),
            timeout: std::time::Duration::from_secs(5),
            sweep_every: std::time::Duration::from_millis(10),
        },
        google: google.clone().map(|token_url| GoogleConfig {
            client_id: google::CLIENT_ID.into(),
            client_secret: ApiKey(google::CLIENT_SECRET.into()),
            token_url,
            timeout: std::time::Duration::from_millis(500),
        }),
    };
    let deps = Deps {
        clock: clock.clone(),
        ids: ids.clone(),
    };
    let servers = server::startup(&config, deps)?;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let metrics_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let metrics_base = format!("http://{}", metrics_listener.local_addr().unwrap());
    // One task, so stopping it stops both.
    let task = tokio::spawn(async move {
        tokio::try_join!(
            server::serve(listener, servers.app, std::future::pending()),
            server::serve(metrics_listener, servers.metrics, std::future::pending()),
        )
        .unwrap();
    });
    Ok(TestServer {
        base,
        metrics_base,
        client: reqwest::Client::new(),
        dir,
        testers,
        test_token,
        web,
        jev,
        google,
        clock,
        ids,
        task,
    })
}

fn write_file(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

/// The fixture as another version or scenario: `edit` changes its JSON.
pub fn fixture_with(edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut value: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    edit(&mut value);
    serde_json::to_string_pretty(&value).unwrap()
}

/// The fixture as guided practice: `guide.json` is its guide.
pub fn practice_fixture() -> String {
    let guide = include_str!("../../../../fixtures/scenarios/fixture/guide.json");
    fixture_with(|f| f["answer"]["guide"] = serde_json::from_str(guide).unwrap())
}
