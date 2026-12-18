//! The authoring stub (EXPECTED.md, "Stub").

mod common;

use extract::{ExtractError, Written, parse_written, read_written, stub};

use common::{config_text, data_dir, select_in, temp_dir};

fn stub_with(content: &str) -> String {
    let selection = select_in(&data_dir(), &config_text()).unwrap();
    stub(&selection, &parse_written(content).unwrap())
}

/// The whole stub with no content yet, written out by hand from EXPECTED.md.
const FULL: &str = r#"# Still without text: merge into content.toml and fill in each "".

[counterparties.10]  # UK Bank #10
# row 11, day 3 11:00: 10/10000000F → A, 50.00 USD → 41.00 GBP, Ach
10000000F = ""
# row 23, day 4 09:00: 3301/100000031 → 10/100000010, 580.00 USD, Ach (hidden hop)
100000010 = ""

[counterparties.220]  # Germany Bank #220
# row 0, day 2 08:00: A → 220/100000020, 120.00 GBP, Cheque
# row 1, day 1 09:15: A → 220/100000020, 120.00 GBP, Cheque
# row 7, day 2 10:30: 7/100000040 → 220/100000020, 900.00 USD, Ach (hidden hop)
# row 10, day 3 09:00: 220/100000020 → C, 1000.00 USD, Ach
# row 21, day 5 23:59: D → 220/100000020, 40.00 USD, CreditCard
# row 30, day 2 11:00: D → 220/100000020, 100.00 GBP, Ach
100000020 = ""
# row 13, day 4 08:30: 220/100000021 → C, 1100.00 USD, Ach
# row 18, day 5 14:30: C → 220/100000021, 650.00 USD, Ach
# row 29, day 1 16:00: 220/100000021 → B, 500.00 GBP, Ach
100000021 = ""

[counterparties.3301]  # Japan Bank #3301
# row 4, day 1 12:00: E → 3301/100000030, 100.00 USD → 50.00 EUR, Wire
# row 14, day 4 10:00: 3301/100000030 → C, 800.00 GBP, Ach
100000030 = ""
# row 19, day 5 09:00: C → 3301/100000031, 600.00 USD, Ach
# row 23, day 4 09:00: 3301/100000031 → 10/100000010, 580.00 USD, Ach (hidden hop)
100000031 = ""

[counterparties.7]  # Savings Bank of Nowhere
# row 7, day 2 10:30: 7/100000040 → 220/100000020, 900.00 USD, Ach (hidden hop)
# row 17, day 5 14:30: C → 7/100000040, 700.00 USD, Ach
100000040 = ""

[counterparties.99]  # Crytpo Bank #99
# row 8, day 2 14:00: 99/100000099 → C, 3000.00 USD, Cash
100000099 = ""

[references]
# row 0, day 2 08:00: A → 220/100000020, 120.00 GBP, Cheque
0 = ""
# row 1, day 1 09:15: A → 220/100000020, 120.00 GBP, Cheque
1 = ""
# row 3, day 1 11:30: B → B, 500.00 USD, Reinvestment
3 = ""
# row 4, day 1 12:00: E → 3301/100000030, 100.00 USD → 50.00 EUR, Wire
4 = ""
# row 8, day 2 14:00: 99/100000099 → C, 3000.00 USD, Cash
8 = ""
# row 10, day 3 09:00: 220/100000020 → C, 1000.00 USD, Ach
10 = ""
# row 11, day 3 11:00: 10/10000000F → A, 50.00 USD → 41.00 GBP, Ach
11 = ""
# row 13, day 4 08:30: 220/100000021 → C, 1100.00 USD, Ach
13 = ""
# row 14, day 4 10:00: 3301/100000030 → C, 800.00 GBP, Ach
14 = ""
# row 15, day 4 16:00: C → B, 60.00 USD, Cheque
15 = ""
# row 17, day 5 14:30: C → 7/100000040, 700.00 USD, Ach
17 = ""
# row 18, day 5 14:30: C → 220/100000021, 650.00 USD, Ach
18 = ""
# row 19, day 5 09:00: C → 3301/100000031, 600.00 USD, Ach
19 = ""
# row 21, day 5 23:59: D → 220/100000020, 40.00 USD, CreditCard
21 = ""
# row 29, day 1 16:00: 220/100000021 → B, 500.00 GBP, Ach
29 = ""
# row 30, day 2 11:00: D → 220/100000020, 100.00 GBP, Ach
30 = ""
"#;

#[test]
fn with_no_content_every_counterparty_and_visible_transaction_is_listed() {
    let selection = select_in(&data_dir(), &config_text()).unwrap();
    assert_eq!(stub(&selection, &Written::default()), FULL);
}

#[test]
fn the_stub_is_valid_toml_that_writes_nothing() {
    assert_eq!(parse_written(FULL).unwrap(), Written::default());
}

/// Content naming some counterparties and referencing some rows (EXPECTED.md, "Stub"), with
/// other tables and keys that match nothing, which the stub ignores.
const PARTIAL: &str = r#"
title = "A case"

[clients.A]
name = "Someone"

[counterparties.220]
100000020 = "Rheinwald Freight"
100000021 = "   "
100000099 = "Matches nothing"

[counterparties.3301]
100000030 = "Sakura Trading"
100000031 = "Hoshino Imports"

[counterparties.10]
100000010 = ""

[references]
0 = "RENT FEB"
1 = "RENT FEB"
3 = ""
17 = "\t"
999 = "Matches nothing"
"#;

#[test]
fn entries_with_text_are_left_out_and_blank_ones_listed_again() {
    let out = stub_with(PARTIAL);
    let keys: Vec<&str> = out
        .lines()
        .filter(|l| l.ends_with(" = \"\""))
        .map(|l| l.trim_end_matches(" = \"\""))
        .collect();
    assert_eq!(
        keys,
        [
            "10000000F",
            "100000010",
            "100000021",
            "100000040",
            "100000099",
            "3",
            "4",
            "8",
            "10",
            "11",
            "13",
            "14",
            "15",
            "17",
            "18",
            "19",
            "21",
            "29",
            "30"
        ]
    );
    assert!(!out.contains("[counterparties.3301]"), "{out}");
    assert!(
        out.contains("[counterparties.220]  # Germany Bank #220\n# row 13,"),
        "{out}"
    );
}

#[test]
fn with_everything_written_the_stub_says_so() {
    let mut content = String::from(
        "[counterparties.10]\n10000000F = \"z\"\n100000010 = \"a\"\n\
         [counterparties.220]\n100000020 = \"b\"\n100000021 = \"c\"\n\
         [counterparties.3301]\n100000030 = \"d\"\n100000031 = \"e\"\n\
         [counterparties.7]\n100000040 = \"f\"\n\
         [counterparties.99]\n100000099 = \"g\"\n[references]\n",
    );
    for row in [0, 1, 3, 4, 8, 10, 11, 13, 14, 15, 17, 18, 19, 21, 29, 30] {
        content.push_str(&format!("{row} = \"REF\"\n"));
    }
    assert_eq!(
        stub_with(&content),
        "# Every counterparty and transaction has text.\n"
    );
}

#[test]
fn with_only_references_missing_no_counterparty_table_is_printed() {
    let content = "[counterparties.10]\n10000000F = \"z\"\n100000010 = \"a\"\n\
         [counterparties.220]\n100000020 = \"b\"\n100000021 = \"c\"\n\
         [counterparties.3301]\n100000030 = \"d\"\n100000031 = \"e\"\n\
         [counterparties.7]\n100000040 = \"f\"\n\
         [counterparties.99]\n100000099 = \"g\"\n";
    let out = stub_with(content);
    assert!(!out.contains("[counterparties"), "{out}");
    assert!(out.contains("\n[references]\n"), "{out}");
}

#[test]
fn content_that_is_not_toml_or_has_non_text_entries_is_refused() {
    for bad in [
        "[references\n",
        "[references]\n0 = 5\n",
        "counterparties = 1\n",
    ] {
        let err = parse_written(bad).unwrap_err();
        assert!(matches!(err, ExtractError::Content(_)), "{bad:?}: {err:?}");
    }
}

#[test]
fn read_written_reads_a_file_and_names_one_it_cannot_read() {
    let dir = temp_dir("stub");
    let path = dir.join("content.toml");
    std::fs::write(&path, "[references]\n0 = \"RENT FEB\"\n").unwrap();
    assert_eq!(
        read_written(&path).unwrap(),
        parse_written("[references]\n0 = \"x\"").unwrap()
    );
    assert_ne!(read_written(&path).unwrap(), Written::default());
    let missing = dir.join("missing.toml");
    let err = read_written(&missing).unwrap_err();
    assert!(
        matches!(&err, ExtractError::Io { path, .. } if *path == missing),
        "{err:?}"
    );
}
