//! `config.toml`: a scenario's dataset picks and disguise seed.

mod common;

use std::collections::BTreeMap;

use common::{config_path, config_text, temp_dir};
use extract::{Config, ExtractError, parse_config, read_config};
use scenario::ClientId;

#[test]
fn the_synthetic_config_parses() {
    let clients = ["A", "B", "C", "D", "E"].map(|l| (ClientId::new(l), format!("20000000{l}")));
    assert_eq!(
        parse_config(&config_text()).unwrap(),
        Config {
            pattern: 1,
            bank: "10".into(),
            seed: 42,
            clients: BTreeMap::from(clients),
        }
    );
}

#[test]
fn read_config_reads_the_file() {
    assert_eq!(
        read_config(&config_path()).unwrap(),
        parse_config(&config_text()).unwrap()
    );
}

#[test]
fn a_missing_config_file_is_refused_with_its_path() {
    let path = temp_dir("config").join("config.toml");
    let err = read_config(&path).unwrap_err();
    assert!(
        matches!(&err, ExtractError::Io { path: p, .. } if p == &path),
        "{err}"
    );
}

#[test]
fn an_unknown_key_is_refused() {
    let err = parse_config(&format!("launderer = \"C\"\n{}", config_text())).unwrap_err();
    assert!(matches!(err, ExtractError::Config(_)), "{err}");
}

#[test]
fn a_missing_key_is_refused() {
    let err = parse_config(&config_text().replace("seed = 42", "")).unwrap_err();
    assert!(matches!(err, ExtractError::Config(_)), "{err}");
}
