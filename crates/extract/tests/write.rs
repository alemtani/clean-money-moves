//! Writing a scenario file: lint first, the `<id>/v<n>.json` layout, the format, and never
//! overwriting a version (DECISIONS.md, A4c).

mod common;

use std::path::PathBuf;

use common::{joined_scenario, temp_dir};
use extract::{ExtractError, write_scenario};
use scenario::ScenarioId;

fn written(dir: &std::path::Path) -> PathBuf {
    dir.join("synthetic").join("v1.json")
}

#[test]
fn the_file_goes_at_id_and_version_creating_the_folder() {
    let dir = temp_dir("write");
    let path = write_scenario(&dir, &joined_scenario()).unwrap();
    assert_eq!(path, written(&dir));
    assert!(path.is_file());
}

#[test]
fn the_file_loads_back_as_the_same_scenario() {
    let dir = temp_dir("write");
    let s = joined_scenario();
    let path = write_scenario(&dir, &s).unwrap();
    assert_eq!(scenario::load_file(&path).unwrap(), s);
}

#[test]
fn the_json_is_pretty_with_a_trailing_newline() {
    let dir = temp_dir("write");
    let text = std::fs::read_to_string(write_scenario(&dir, &joined_scenario()).unwrap()).unwrap();
    assert!(
        text.starts_with(
            "{\n  \"format_version\": 6,\n  \"id\": \"synthetic\",\n  \"version\": 1,\n"
        ),
        "{text}"
    );
    assert!(text.ends_with("}\n"), "{text}");
    assert!(!text.ends_with("}\n\n"), "{text}");
}

#[test]
fn the_same_scenario_gives_the_same_bytes() {
    let (one, two) = (temp_dir("write"), temp_dir("write"));
    let a = std::fs::read(write_scenario(&one, &joined_scenario()).unwrap()).unwrap();
    let b = std::fs::read(write_scenario(&two, &joined_scenario()).unwrap()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn an_existing_folder_is_kept() {
    let dir = temp_dir("write");
    std::fs::create_dir_all(dir.join("synthetic")).unwrap();
    std::fs::write(dir.join("synthetic").join("v0.json"), "older").unwrap();
    write_scenario(&dir, &joined_scenario()).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("synthetic").join("v0.json")).unwrap(),
        "older"
    );
    assert!(written(&dir).is_file());
}

#[test]
fn an_existing_version_is_refused_and_left_untouched() {
    let dir = temp_dir("write");
    std::fs::create_dir_all(dir.join("synthetic")).unwrap();
    std::fs::write(written(&dir), "first").unwrap();
    match write_scenario(&dir, &joined_scenario()) {
        Err(e @ ExtractError::VersionExists(_)) => {
            assert_eq!(
                e.to_string(),
                format!(
                    "{} already exists: a version is never overwritten",
                    written(&dir).display()
                )
            );
        }
        other => panic!("expected VersionExists, got {other:?}"),
    }
    assert_eq!(std::fs::read_to_string(written(&dir)).unwrap(), "first");
}

#[test]
fn a_new_version_is_written_beside_the_old_one() {
    let dir = temp_dir("write");
    write_scenario(&dir, &joined_scenario()).unwrap();
    let mut s = joined_scenario();
    s.version = 2;
    let path = write_scenario(&dir, &s).unwrap();
    assert_eq!(path, dir.join("synthetic").join("v2.json"));
    assert!(written(&dir).is_file());
}

#[test]
fn lint_problems_are_refused_all_listed_and_nothing_is_written() {
    let dir = temp_dir("write");
    let mut s = joined_scenario();
    s.clients[0].description = " ".into();
    s.clients[1].word_on_street = String::new();
    match write_scenario(&dir, &s) {
        Err(ExtractError::Lint(problems)) => {
            assert_eq!(problems, scenario::lint(&s));
            assert_eq!(problems.len(), 2, "{problems:?}");
            let message = ExtractError::Lint(problems.clone()).to_string();
            let want: Vec<String> = problems.iter().map(ToString::to_string).collect();
            assert_eq!(message, format!("lint: {}", want.join("; ")));
        }
        other => panic!("expected lint problems, got {other:?}"),
    }
    assert!(!dir.join("synthetic").exists());
}

#[test]
fn an_id_that_cant_be_a_folder_name_is_refused_and_nothing_is_written() {
    for id in ["", "..", "../up", "a/b", "a\\b", "28 v2", "é"] {
        let dir = temp_dir("write");
        let mut s = joined_scenario();
        s.id = ScenarioId::new(id);
        match write_scenario(&dir, &s) {
            Err(ExtractError::BadScenarioId(got)) => assert_eq!(got, id),
            other => panic!("{id:?}: expected BadScenarioId, got {other:?}"),
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{id:?}");
    }
}

#[test]
fn ids_of_letters_digits_hyphens_and_underscores_are_folder_names() {
    for id in ["28", "fan-in_183", "Z"] {
        let dir = temp_dir("write");
        let mut s = joined_scenario();
        s.id = ScenarioId::new(id);
        let path = write_scenario(&dir, &s).unwrap();
        assert_eq!(path, dir.join(id).join("v1.json"));
    }
}

#[test]
fn an_id_folder_that_cant_be_made_is_an_io_error_naming_it() {
    let dir = temp_dir("write");
    std::fs::write(dir.join("synthetic"), "a file, not a folder").unwrap();
    match write_scenario(&dir, &joined_scenario()) {
        Err(ExtractError::Io { path, .. }) => assert_eq!(path, dir.join("synthetic")),
        other => panic!("expected an IO error, got {other:?}"),
    }
}

/// Any other failure to create the file is an IO error, not "already exists". `<id>/` here is a
/// symlink to `/proc/self/fd`, where no file can be created, even by root.
#[cfg(target_os = "linux")]
#[test]
fn a_file_that_cant_be_created_is_an_io_error_naming_it() {
    let dir = temp_dir("write");
    std::os::unix::fs::symlink("/proc/self/fd", dir.join("synthetic")).unwrap();
    match write_scenario(&dir, &joined_scenario()) {
        Err(ExtractError::Io { path, .. }) => assert_eq!(path, written(&dir)),
        other => panic!("expected an IO error, got {other:?}"),
    }
}
