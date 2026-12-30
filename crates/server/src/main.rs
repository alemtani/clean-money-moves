//! The API server. Reads its configuration from the environment (see [`server::Config`]) and
//! listens on `PORT` (default 8080), and for the host's metrics on `METRICS_PORT` if it's set.

use std::net::Ipv4Addr;
use std::process::ExitCode;

use axum::Router;
use server::{Config, Deps};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("server: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_env().map_err(|e| e.to_string())?;
    let app_port = port("PORT")?.unwrap_or(8080);
    let metrics_port = port("METRICS_PORT")?;
    let servers = server::startup(&config, Deps::system()).map_err(|e| e.to_string())?;
    let app = serve(app_port, servers.app);
    match metrics_port {
        Some(port) => {
            tokio::try_join!(app, serve(port, servers.metrics))?;
        }
        None => app.await?,
    }
    eprintln!("server: stopped");
    Ok(())
}

/// The port number in the environment variable `name`, if it's set.
fn port(name: &str) -> Result<Option<u16>, String> {
    std::env::var(name)
        .ok()
        .map(|port| port.parse())
        .transpose()
        .map_err(|_| format!("{name} must be a port number"))
}

/// Serve `router` on `port` until the process is told to stop.
async fn serve(port: u16, router: Router) -> Result<(), String> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))
        .await
        .map_err(|e| format!("can't listen on port {port}: {e}"))?;
    eprintln!("server: listening on port {port}");
    server::serve(listener, router, stop_requested())
        .await
        .map_err(|e| e.to_string())
}

/// Ctrl-C, or SIGTERM (how hosts stop a server on deploy).
async fn stop_requested() {
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("can listen for SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = sigterm.recv() => {}
    }
}
