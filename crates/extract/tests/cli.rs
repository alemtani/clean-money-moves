//! The `extract` command.

mod common;

use std::process::{Command, Output};

use common::{config_path, data_dir, temp_dir};

fn run(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_extract"))
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn select_prints_what_the_config_selects() {
    let out = run(&[
        "select".as_ref(),
        data_dir().as_os_str(),
        config_path().as_os_str(),
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    for line in [
        "pattern 1: gather-scatter",
        "launderer: C",
        "cash-out: day 5, row 18",
        "transactions: 16, of which 7 laundering",
        "hidden hops: 2",
        "USD per unit: EUR 2.5, GBP 1.25, USD 1",
    ] {
        assert!(stdout.contains(line), "{line:?} not in:\n{stdout}");
    }
}

#[test]
fn a_refusal_exits_1_and_says_why() {
    let config = temp_dir("cli").join("config.toml");
    let text_in = std::fs::read_to_string(config_path()).unwrap();
    std::fs::write(&config, text_in.replace("pattern = 1", "pattern = 3")).unwrap();
    let out = run(&[
        "select".as_ref(),
        data_dir().as_os_str(),
        config.as_os_str(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("no pattern 3"),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn stub_prints_what_still_has_no_text() {
    let out = run(&[
        "stub".as_ref(),
        data_dir().as_os_str(),
        config_path().as_os_str(),
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    for line in [
        "\n[counterparties.220]  # Germany Bank #220\n",
        "\n100000020 = \"\"\n",
        "\n21 = \"\"\n",
    ] {
        assert!(stdout.contains(line), "{line:?} not in:\n{stdout}");
    }
}

#[test]
fn stub_leaves_out_what_the_content_file_gives_text_for() {
    let content = temp_dir("cli").join("content.toml");
    std::fs::write(&content, "[references]\n21 = \"CARD PAYMENT\"\n").unwrap();
    let out = run(&[
        "stub".as_ref(),
        data_dir().as_os_str(),
        config_path().as_os_str(),
        content.as_os_str(),
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(stdout.contains("\n19 = \"\"\n"), "{stdout}");
    assert!(!stdout.contains("\n21 = \"\"\n"), "{stdout}");
}

#[test]
fn stub_with_an_unreadable_content_file_exits_1() {
    let missing = temp_dir("cli").join("missing.toml");
    let out = run(&[
        "stub".as_ref(),
        data_dir().as_os_str(),
        config_path().as_os_str(),
        missing.as_os_str(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("missing.toml"),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn bad_usage_exits_2() {
    let (data, config) = (data_dir(), config_path());
    let wrong = vec!["build".as_ref(), data.as_os_str(), config.as_os_str()];
    let short = vec!["stub".as_ref(), data.as_os_str()];
    let long = vec![
        "stub".as_ref(),
        data.as_os_str(),
        config.as_os_str(),
        config.as_os_str(),
        config.as_os_str(),
    ];
    let select_long = vec![
        "select".as_ref(),
        data.as_os_str(),
        config.as_os_str(),
        config.as_os_str(),
    ];
    for args in [
        vec![],
        vec!["select".as_ref()],
        wrong,
        short,
        long,
        select_long,
    ] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(text(&out.stderr).contains("usage"), "{args:?}");
    }
}
