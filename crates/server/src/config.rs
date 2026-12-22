//! Server configuration, read from the environment at startup.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

use crate::grading::{DEFAULT_TIMEOUT, SWEEP_EVERY};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// `SCENARIOS_DIR`: holds `<id>/v<n>.json` scenario files (DESIGN.md §6.9).
    pub scenarios_dir: PathBuf,
    /// `DATABASE_PATH`: the SQLite file, created if missing.
    pub database_path: PathBuf,
    /// `DEV_MODE`: `1` or `true` turns on dev-only routes (the reset). Off otherwise.
    pub dev_mode: bool,
    /// `WEB_DIR`: the built web app (`web/dist`), served at `/` from the API's origin. Unset or
    /// empty serves no files.
    pub web_dir: Option<PathBuf>,
    /// Where the reasons are graded (DESIGN.md §6.7).
    pub jev: JevConfig,
}

/// Jev, through OpenRouter's Decisions API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JevConfig {
    /// `JEV_URL`: the Decisions API. Defaults to OpenRouter's; tests point it at a stub.
    pub url: String,
    /// `OPENROUTER_API_KEY`. Unset or empty, every grading round fails, so the debrief shows
    /// the score as unavailable; the server still starts (the deploy's smoke test has no key).
    pub key: Option<ApiKey>,
    /// `JEV_TIMEOUT_SECS`: a request's safety timeout. Defaults to 60 s.
    pub timeout: Duration,
    /// How often the sweeper looks for failed rounds to grade again. Not read from the
    /// environment; tests shorten it.
    pub sweep_every: Duration,
}

/// An API key, kept out of `Debug` output.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(pub String);

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(…)")
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("{0} must be set")]
    Missing(&'static str),
    #[error("{0} must be a whole number of seconds above 0")]
    NotSeconds(&'static str),
}

impl Config {
    /// Read the configuration through `get`, which looks up a variable by name.
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let optional_path = |name| get(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let path = |name| optional_path(name).ok_or(ConfigError::Missing(name));
        Ok(Config {
            scenarios_dir: path("SCENARIOS_DIR")?,
            database_path: path("DATABASE_PATH")?,
            dev_mode: matches!(get("DEV_MODE").as_deref(), Some("1" | "true")),
            web_dir: optional_path("WEB_DIR"),
            jev: JevConfig::from_vars(&get)?,
        })
    }

    /// Read the configuration from the process environment.
    pub fn from_env() -> Result<Config, ConfigError> {
        Config::from_vars(|name| std::env::var(name).ok())
    }
}

impl JevConfig {
    fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<JevConfig, ConfigError> {
        let set = |name| get(name).filter(|v| !v.is_empty());
        let timeout = match set("JEV_TIMEOUT_SECS") {
            None => DEFAULT_TIMEOUT,
            Some(secs) => match secs.parse::<u64>() {
                Ok(secs) if secs > 0 => Duration::from_secs(secs),
                _ => return Err(ConfigError::NotSeconds("JEV_TIMEOUT_SECS")),
            },
        };
        Ok(JevConfig {
            url: set("JEV_URL").unwrap_or_else(|| jev::DECISIONS_URL.to_owned()),
            key: set("OPENROUTER_API_KEY").map(ApiKey),
            timeout,
            sweep_every: SWEEP_EVERY,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        }
    }

    const PATHS: [(&str, &str); 2] = [("SCENARIOS_DIR", "/s"), ("DATABASE_PATH", "/d.sqlite")];

    #[test]
    fn reads_the_paths_and_dev_mode() {
        let config = Config::from_vars(vars(&[PATHS[0], PATHS[1], ("DEV_MODE", "1")]));
        assert_eq!(
            config,
            Ok(Config {
                scenarios_dir: "/s".into(),
                database_path: "/d.sqlite".into(),
                dev_mode: true,
                web_dir: None,
                jev: JevConfig {
                    url: "https://openrouter.ai/api/alpha/decisions".into(),
                    key: None,
                    timeout: Duration::from_secs(60),
                    sweep_every: Duration::from_secs(10),
                },
            })
        );
    }

    #[test]
    fn web_dir_is_read_when_set_and_not_empty() {
        for (value, expected) in [
            (Some("/web"), Some(PathBuf::from("/web"))),
            (Some(""), None),
            (None, None),
        ] {
            let mut pairs = PATHS.to_vec();
            pairs.extend(value.map(|v| ("WEB_DIR", v)));
            let config = Config::from_vars(vars(&pairs)).unwrap();
            assert_eq!(config.web_dir, expected, "{value:?}");
        }
    }

    #[test]
    fn dev_mode_is_on_only_for_1_or_true() {
        for (value, on) in [
            (Some("1"), true),
            (Some("true"), true),
            (Some("0"), false),
            (Some("false"), false),
            (Some("yes"), false),
            (Some(""), false),
            (None, false),
        ] {
            let mut pairs = PATHS.to_vec();
            pairs.extend(value.map(|v| ("DEV_MODE", v)));
            let config = Config::from_vars(vars(&pairs)).unwrap();
            assert_eq!(config.dev_mode, on, "{value:?}");
        }
    }

    #[test]
    fn each_path_is_required() {
        assert_eq!(
            Config::from_vars(vars(&[PATHS[1]])),
            Err(ConfigError::Missing("SCENARIOS_DIR"))
        );
        assert_eq!(
            Config::from_vars(vars(&[PATHS[0]])),
            Err(ConfigError::Missing("DATABASE_PATH"))
        );
    }

    #[test]
    fn an_empty_path_counts_as_missing() {
        assert_eq!(
            Config::from_vars(vars(&[("SCENARIOS_DIR", ""), PATHS[1]])),
            Err(ConfigError::Missing("SCENARIOS_DIR"))
        );
    }

    #[test]
    fn jev_reads_its_url_key_and_timeout() {
        let mut pairs = PATHS.to_vec();
        pairs.extend([
            ("JEV_URL", "http://stub/decisions"),
            ("OPENROUTER_API_KEY", "sk-test"),
            ("JEV_TIMEOUT_SECS", "5"),
        ]);
        let config = Config::from_vars(vars(&pairs)).unwrap();
        assert_eq!(
            config.jev,
            JevConfig {
                url: "http://stub/decisions".into(),
                key: Some(ApiKey("sk-test".into())),
                timeout: Duration::from_secs(5),
                sweep_every: Duration::from_secs(10),
            }
        );
    }

    #[test]
    fn an_empty_jev_variable_counts_as_unset() {
        let mut pairs = PATHS.to_vec();
        pairs.extend([
            ("JEV_URL", ""),
            ("OPENROUTER_API_KEY", ""),
            ("JEV_TIMEOUT_SECS", ""),
        ]);
        let jev = Config::from_vars(vars(&pairs)).unwrap().jev;
        assert_eq!(jev.url, "https://openrouter.ai/api/alpha/decisions");
        assert_eq!(jev.key, None);
        assert_eq!(jev.timeout, Duration::from_secs(60));
    }

    #[test]
    fn the_jev_timeout_must_be_whole_seconds_above_0() {
        for value in ["0", "-1", "1.5", "soon"] {
            let mut pairs = PATHS.to_vec();
            pairs.push(("JEV_TIMEOUT_SECS", value));
            assert_eq!(
                Config::from_vars(vars(&pairs)),
                Err(ConfigError::NotSeconds("JEV_TIMEOUT_SECS")),
                "{value}"
            );
        }
    }

    #[test]
    fn the_api_key_never_shows_in_debug_output() {
        let key = ApiKey("sk-secret".into());
        assert_eq!(format!("{key:?}"), "ApiKey(…)");
    }

    #[test]
    fn the_error_names_the_variable() {
        assert_eq!(
            ConfigError::Missing("DATABASE_PATH").to_string(),
            "DATABASE_PATH must be set"
        );
    }
}
