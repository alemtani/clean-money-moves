//! End to end: `extract build` on the synthetic dataset, `config.toml` and `content.toml` writes
//! a scenario file that loads, passes lint and holds the hand-worked values of
//! tests/data/EXPECTED.md, "Join".

mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Output};

use common::{config_path, config_text, content_path, data_dir, disguised, select_in, temp_dir};
use extract::DatasetAccount;
use scenario::{Currency, ScenarioId, Typology, Weekday};

/// `extract build` on the synthetic dataset and config, with `content`, into `out`.
fn build_with(content: &Path, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_extract"))
        .args([
            "build".as_ref(),
            data_dir().as_os_str(),
            config_path().as_os_str(),
        ])
        .args([content.as_os_str(), out.as_os_str()])
        .output()
        .unwrap()
}

fn build(out: &Path) -> Output {
    build_with(&content_path(), out)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn build_writes_a_scenario_that_loads_passes_lint_and_holds_the_expected_values() {
    let out = temp_dir("build");
    let run = build(&out);
    assert!(run.status.success(), "{}", text(&run.stderr));
    let path = out.join("synthetic").join("v1.json");
    assert_eq!(text(&run.stdout), format!("{}\n", path.display()));

    let s = scenario::load_file(&path).unwrap();
    assert_eq!(scenario::lint(&s), vec![]);

    // The disguise maps the dataset terms of EXPECTED.md to the file's opaque IDs (seed 42).
    let d = disguised(&select_in(&data_dir(), &config_text()).unwrap(), 42);
    let acct = |bank: &str, account: &str| {
        d.accounts[&DatasetAccount {
            bank: bank.into(),
            account: account.into(),
        }]
            .clone()
    };

    assert_eq!(
        (s.format_version, &s.id, s.version),
        (6, &ScenarioId::new("synthetic"), 1)
    );
    assert_eq!(s.case.title, "Five on Synthetic Street");
    assert_eq!(s.case.bank, d.banks["10"]);
    assert_eq!(s.case.home_currency, Currency::GBP);
    assert_eq!(s.case.day1_weekday, Weekday::Sunday);
    let banks: Vec<&str> = s
        .banks
        .iter()
        .map(|b| b.name.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(
        banks,
        [
            "Ashgrove Bank",
            "Coinvault",
            "Prairie Savings",
            "Rheinwald Bank",
            "Sakuragi Bank"
        ]
    );
    assert_eq!(s.accounts.len(), 13);
    assert_eq!(s.answer.hidden_accounts.len(), 1);
    assert_eq!(s.answer.hidden_accounts[0].id, acct("10", "100000010"));
    let rows = [1, 3, 4, 29, 0, 30, 8, 10, 11, 13, 14, 15, 19, 17, 18, 21];
    let ids: Vec<_> = s.transactions.iter().map(|t| t.id.clone()).collect();
    let want: Vec<_> = rows.iter().map(|r| d.txns[r].clone()).collect();
    assert_eq!(ids, want);
    assert_eq!(s.answer.launderer.as_str(), "C");
    assert_eq!(
        (s.answer.cash_out_day, &s.answer.cash_out_txn),
        (5, &d.txns[&18])
    );
    let laundering: BTreeSet<_> = [8, 10, 13, 14, 17, 18, 19]
        .iter()
        .map(|r| d.txns[r].clone())
        .collect();
    assert_eq!(s.answer.laundering_txns, laundering);
    assert_eq!(s.answer.typology, Typology::GatherScatter);
    let hops: Vec<_> = s
        .answer
        .hidden_hops
        .iter()
        .map(|h| (h.day, h.from.clone(), h.to.clone()))
        .collect();
    assert_eq!(
        hops,
        [
            (2, acct("7", "100000040"), acct("220", "100000020")),
            (4, acct("3301", "100000031"), acct("10", "100000010")),
        ]
    );
}

#[test]
fn a_second_build_of_the_same_version_refuses_and_leaves_the_first_file_untouched() {
    let out = temp_dir("build");
    assert!(build(&out).status.success());
    let path = out.join("synthetic").join("v1.json");
    let first = std::fs::read(&path).unwrap();

    let again = build(&out);
    assert_eq!(again.status.code(), Some(1));
    let stderr = text(&again.stderr);
    assert!(
        stderr.contains(&format!("{} already exists", path.display())),
        "{stderr}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), first);
}

#[test]
fn a_build_lint_refuses_exits_1_and_writes_nothing() {
    let out = temp_dir("build");
    let content = temp_dir("build-content").join("content.toml");
    let text_in = std::fs::read_to_string(content_path()).unwrap();
    std::fs::write(&content, text_in.replace("21 = \"Software\"", "21 = \"\"")).unwrap();
    let run = build_with(&content, &out);
    assert_eq!(run.status.code(), Some(1));
    assert!(
        text(&run.stderr).starts_with("error: lint: "),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
}
