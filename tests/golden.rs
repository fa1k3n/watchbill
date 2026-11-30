//! The helper of the golden files (#387): it compares what a command wrote with `tests/golden/<command>/<case>.json`
//! and writes a file only when `WB_GOLDEN=write` is asked for. These tests give it a folder of their own, never
//! `tests/golden/`.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::golden;
use std::fs;
use std::path::Path;

fn file_of(root: &Path) -> std::path::PathBuf {
    root.join("status").join("case.json")
}

fn held(root: &Path, text: &str) {
    let file = file_of(root);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

#[test]
fn test_WB_STATUS_147_output_that_is_the_file_byte_for_byte_passes_and_the_file_is_not_touched() {
    let root = common::folder();
    held(&root.path, "{\"a\":1}\n{\"b\":2}\n");
    let before = fs::metadata(file_of(&root.path)).unwrap().modified().unwrap();
    let result = golden::compare(&root.path, "status", "case", "{\"a\":1}\n{\"b\":2}\n", false);
    assert_eq!(result, Ok(()));
    assert_eq!(
        fs::read_to_string(file_of(&root.path)).unwrap(),
        "{\"a\":1}\n{\"b\":2}\n"
    );
    assert_eq!(fs::metadata(file_of(&root.path)).unwrap().modified().unwrap(), before);
}

#[test]
fn test_WB_STATUS_147_output_that_differs_fails_naming_the_file_and_the_first_line_that_differs() {
    let root = common::folder();
    held(&root.path, "{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n");
    let err = golden::compare(&root.path, "status", "case", "{\"a\":1}\n{\"b\":9}\n{\"c\":8}\n", false)
        .expect_err("a difference fails");
    let file = file_of(&root.path);
    assert!(err.contains(file.to_str().unwrap()), "{}", err);
    assert!(err.contains("line 2"), "{}", err);
    assert!(err.contains("{\"b\":2}") && err.contains("{\"b\":9}"), "{}", err);
    assert!(!err.contains("line 3"), "only the first line that differs: {}", err);
}

#[test]
fn test_WB_STATUS_147_a_difference_in_the_last_line_feed_or_in_the_number_of_lines_fails() {
    let root = common::folder();
    held(&root.path, "{\"a\":1}\n");
    let err = golden::compare(&root.path, "status", "case", "{\"a\":1}", false).expect_err("no line feed fails");
    assert!(err.contains(file_of(&root.path).to_str().unwrap()), "{}", err);
    assert!(err.contains("(end of file)"), "{}", err);
    let err =
        golden::compare(&root.path, "status", "case", "{\"a\":1}\n{\"b\":2}\n", false).expect_err("a line more fails");
    assert!(err.contains("line 2"), "{}", err);
    let err = golden::compare(&root.path, "status", "case", "", false).expect_err("a line less fails");
    assert!(err.contains("line 1"), "{}", err);
}

#[test]
fn test_WB_STATUS_147_without_the_write_flag_a_differing_file_is_not_written() {
    let root = common::folder();
    held(&root.path, "old\n");
    assert!(golden::compare(&root.path, "status", "case", "new\n", false).is_err());
    assert_eq!(fs::read_to_string(file_of(&root.path)).unwrap(), "old\n");
}

#[test]
fn test_WB_STATUS_147_without_the_write_flag_a_missing_file_fails_naming_it_and_is_not_written() {
    let root = common::folder();
    let err = golden::compare(&root.path, "status", "case", "new\n", false).expect_err("a missing file fails");
    assert!(err.contains(file_of(&root.path).to_str().unwrap()), "{}", err);
    assert!(!file_of(&root.path).exists());
    assert!(!root.path.join("status").exists(), "no folder is made either");
}

#[test]
fn test_WB_STATUS_147_with_the_write_flag_the_file_is_written_and_a_differing_one_is_replaced() {
    let root = common::folder();
    assert_eq!(golden::compare(&root.path, "status", "case", "new\n", true), Ok(()));
    assert_eq!(fs::read_to_string(file_of(&root.path)).unwrap(), "new\n");
    assert_eq!(golden::compare(&root.path, "status", "case", "newer\n", true), Ok(()));
    assert_eq!(fs::read_to_string(file_of(&root.path)).unwrap(), "newer\n");
}

#[test]
fn test_WB_STATUS_147_only_the_word_write_asks_for_writing() {
    assert!(golden::write_asked(Some("write")));
    for other in [None, Some(""), Some("1"), Some("true"), Some("Write"), Some("write ")] {
        assert!(!golden::write_asked(other), "{:?}", other);
    }
}
