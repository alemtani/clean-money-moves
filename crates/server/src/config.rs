//! Server configuration, read from the environment at startup.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

use crate::access::Testers;
use crate::grading::{DEFAULT_TIMEOUT, SWEEP_EVERY};

const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// `SCENARIOS_DIR`: holds `<id>/v<n>.json` scenario files (DESIGN.md §6.9).
    pub scenarios_dir: PathBuf,
    /// `DATABASE_PATH`: the SQLite file, created if missing.
    pub database_path: PathBuf,
    /// `TESTER_EMAILS`: the testers' accounts, by email address, separated by commas.
    pub testers: Testers,
    /// `TEST_ACCOUNT_TOKEN`: the session token of the test account, which signs in without
    /// Google. Unset or empty, nobody can use the account.
    pub test_account_token: Option<ApiKey>,
    /// `WEB_DIR`: the built web app (`web/dist`), served at `/` from the API's origin. Unset or
    /// empty serves no files.
    pub web_dir: Option<PathBuf>,
    /// Where the reasons are graded (DESIGN.md §6.7).
    pub jev: JevConfig,
    /// Who players sign in with (DESIGN.md §6.3). `None` when neither `GOOGLE_CLIENT_ID` nor
    /// `GOOGLE_CLIENT_SECRET` is set: the server still starts, without sign-in.
    pub google: Option<GoogleConfig>,
}

/// Google's side of sign-in. The client ID is public; the web app is built with the same one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleConfig {
    pub client_id: String,
    pub client_secret: ApiKey,
    /// `GOOGLE_TOKEN_URL`: where a sign-in's code is checked. Defaults to Google's; tests point
    /// it at a stub.
    pub token_url: String,
    /// The check's safety timeout. Not read from the environment; tests shorten it.
    pub timeout: Duration,
}

/// Jev, through OpenRouter's Decisions API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JevConfig {
    /// `JEV_URL`: the Decisions API. Defaults to OpenRouter's; tests point it at a stub.
    pub url: String,
    /// `OPENROUTER_API_KEY`. Unset or empty, every grading round fails, so the debrief shows
    /// the score as unavailable; the server still starts (a local run needs no key).
    pub key: Option<ApiKey>,
    /// `JEV_TIMEOUT_SECS`: a request's safety timeout. Defaults to 60 s.
    pub timeout: Duration,
    /// How often the sweeper looks for failed rounds to grade again. Not read from the
    /// environment; tests shorten it.
    pub sweep_every: Duration,
}

/// A secret, kept out of `Debug` output.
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
            testers: Testers::parse(&get("TESTER_EMAILS").unwrap_or_default()),
            test_account_token: get("TEST_ACCOUNT_TOKEN")
                .filter(|v| !v.is_empty())
                .map(ApiKey),
            web_dir: optional_path("WEB_DIR"),
            jev: JevConfig::from_vars(&get)?,
            google: GoogleConfig::from_vars(&get)?,
        })
    }

    /// Read the configuration from the process environment.
    pub fn from_env() -> Result<Config, ConfigError> {
        Config::from_vars(|name| std::env::var(name).ok())
    }
}

impl GoogleConfig {
    fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, ConfigError> {
        let set = |name| get(name).filter(|v| !v.is_empty());
        let (client_id, client_secret) =
            match (set("GOOGLE_CLIENT_ID"), set("GOOGLE_CLIENT_SECRET")) {
                (None, None) => return Ok(None),
                (Some(_), None) => return Err(ConfigError::Missing("GOOGLE_CLIENT_SECRET")),
                (None, Some(_)) => return Err(ConfigError::Missing("GOOGLE_CLIENT_ID")),
                (Some(id), Some(secret)) => (id, ApiKey(secret)),
            };
        Ok(Some(GoogleConfig {
            client_id,
            client_secret,
            token_url: set("GOOGLE_TOKEN_URL").unwrap_or_else(|| GOOGLE_TOKEN_URL.to_owned()),
            timeout: GOOGLE_TIMEOUT,
        }))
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
    fn only_the_paths_are_needed() {
        let config = Config::from_vars(vars(&PATHS));
        assert_eq!(
            config,
            Ok(Config {
                scenarios_dir: "/s".into(),
                database_path: "/d.sqlite".into(),
                testers: Testers::default(),
                test_account_token: None,
                web_dir: None,
                jev: JevConfig {
                    url: "https://openrouter.ai/api/alpha/decisions".into(),
                    key: None,
                    timeout: Duration::from_secs(60),
                    sweep_every: Duration::from_secs(10),
                },
                google: None,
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
    fn testers_are_read_whatever_the_spaces_and_capitals() {
        let mut pairs = PATHS.to_vec();
        pairs.push(("TESTER_EMAILS", " Ada@Example.com,grace@example.com ,, "));
        let config = Config::from_vars(vars(&pairs)).unwrap();
        assert_eq!(
            config.testers,
            Testers::parse("ada@example.com,grace@example.com")
        );
        assert_ne!(config.testers, Testers::default());
    }

    #[test]
    fn the_test_accounts_token_is_read_when_set_and_not_empty() {
        for (value, expected) in [("secret", Some(ApiKey("secret".into()))), ("", None)] {
            let mut pairs = PATHS.to_vec();
            pairs.push(("TEST_ACCOUNT_TOKEN", value));
            let config = Config::from_vars(vars(&pairs)).unwrap();
            assert_eq!(config.test_account_token, expected, "{value:?}");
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
    fn google_reads_its_id_secret_and_url() {
        let mut pairs = PATHS.to_vec();
        pairs.extend([("GOOGLE_CLIENT_ID", "id"), ("GOOGLE_CLIENT_SECRET", "shh")]);
        let google = Config::from_vars(vars(&pairs)).unwrap().google.unwrap();
        assert_eq!(
            google,
            GoogleConfig {
                client_id: "id".into(),
                client_secret: ApiKey("shh".into()),
                token_url: "https://oauth2.googleapis.com/token".into(),
                timeout: Duration::from_secs(10),
            }
        );
        pairs.push(("GOOGLE_TOKEN_URL", "http://stub/token"));
        let google = Config::from_vars(vars(&pairs)).unwrap().google.unwrap();
        assert_eq!(google.token_url, "http://stub/token");
    }

    #[test]
    fn half_of_googles_credentials_is_refused() {
        for (set, missing) in [
            ("GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET"),
            ("GOOGLE_CLIENT_SECRET", "GOOGLE_CLIENT_ID"),
        ] {
            let mut pairs = PATHS.to_vec();
            pairs.extend([(set, "value"), (missing, "")]);
            assert_eq!(
                Config::from_vars(vars(&pairs)),
                Err(ConfigError::Missing(missing))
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
