//! The `server` binary: configuration from the environment, startup errors, and serving.

mod common;

use std::io::Read;
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::FIXTURE;

const BIN: &str = env!("CARGO_BIN_EXE_server");

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn command(dir: &std::path::Path) -> Command {
    let mut command = Command::new(BIN);
    command
        .env_clear()
        .env("SCENARIOS_DIR", dir.join("scenarios"))
        .env("DATABASE_PATH", dir.join("db.sqlite"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Ok(profile) = std::env::var("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

fn with_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("scenarios/fixture")).unwrap();
    std::fs::write(dir.path().join("scenarios/fixture/v1.json"), FIXTURE).unwrap();
    dir
}

/// Run `command` and check it exits with status 1 and `message` on stderr, within 10 s (a
/// server that starts instead of failing would otherwise run forever).
fn fails_with(command: &mut Command, message: &str) {
    let mut child = Running(command.spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "still running after 10 s");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(1));
    let mut stderr = String::new();
    child
        .0
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(stderr.contains(message), "{stderr}");
}

#[test]
fn without_configuration_it_says_what_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    fails_with(
        command(dir.path()).env_remove("SCENARIOS_DIR"),
        "SCENARIOS_DIR must be set",
    );
}

#[test]
fn a_startup_error_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("scenarios")).unwrap();
    fails_with(&mut command(dir.path()), "no scenario files in");
}

#[test]
fn a_bad_port_is_reported() {
    let dir = with_fixture();
    fails_with(
        command(dir.path()).env("PORT", "eighty"),
        "PORT must be a port number",
    );
}

#[test]
fn a_bad_metrics_port_is_reported() {
    let dir = with_fixture();
    fails_with(
        command(dir.path()).env("METRICS_PORT", "eighty"),
        "METRICS_PORT must be a port number",
    );
}

/// Start the binary on a free port and wait until `POST /sessions` answers `201`.
async fn serving(dir: &std::path::Path) -> Running {
    let port = free_port();
    let server = Running(command(dir).env("PORT", port.to_string()).spawn().unwrap());
    let url = format!("http://127.0.0.1:{port}/api/v1/sessions");
    let client = reqwest::Client::new();
    for _ in 0..100 {
        if let Ok(response) = client.post(&url).send().await {
            assert_eq!(response.status(), 201);
            return server;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the server never answered on port {port}");
}

#[tokio::test]
async fn it_serves_the_api_on_port() {
    let dir = with_fixture();
    serving(dir.path()).await;
}

#[tokio::test]
async fn it_serves_the_metrics_on_their_own_port_until_sigterm() {
    let dir = with_fixture();
    let (port, metrics_port) = (free_port(), free_port());
    let mut command = command(dir.path());
    command
        .env("PORT", port.to_string())
        .env("METRICS_PORT", metrics_port.to_string());
    let mut server = Running(command.spawn().unwrap());
    let url = format!("http://127.0.0.1:{metrics_port}/metrics");
    let mut text = None;
    for _ in 0..100 {
        if let Ok(response) = reqwest::get(&url).await {
            text = Some(response.text().await.unwrap());
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let text = text.expect("the metrics never answered");
    assert!(text.contains("game_players"), "{text}");

    let pid = server.0.id().to_string();
    let kill = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
    assert!(kill.success());
    let status = server.0.wait().unwrap();
    assert_eq!(status.code(), Some(0), "{status}");
}

#[tokio::test]
async fn sigterm_shuts_it_down_cleanly() {
    let dir = with_fixture();
    let mut server = serving(dir.path()).await;
    let pid = server.0.id().to_string();
    let kill = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
    assert!(kill.success());
    let status = server.0.wait().unwrap();
    assert_eq!(status.code(), Some(0), "{status}");
}

#[tokio::test]
async fn a_clean_shutdown_closes_the_database() {
    let dir = with_fixture();
    let mut server = serving(dir.path()).await;
    // While serving, the database is in WAL mode: SQLite keeps `-wal` and `-shm` files next to
    // it, and deletes them only when the last connection closes cleanly.
    assert!(dir.path().join("db.sqlite-wal").exists());
    let pid = server.0.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .unwrap()
            .success()
    );
    server.0.wait().unwrap();
    assert!(!dir.path().join("db.sqlite-wal").exists());
    assert!(!dir.path().join("db.sqlite-shm").exists());
    // The player created while serving was written back into the database file.
    let players: i64 = rusqlite::Connection::open(dir.path().join("db.sqlite"))
        .unwrap()
        .query_row("SELECT count(*) FROM players", [], |r| r.get(0))
        .unwrap();
    assert_eq!(players, 1);
}
