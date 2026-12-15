//! The program `complexity [--pill] <file>...` (#832), run as a process: one integer, the same on the same files; the
//! JSON the pill is read from; and how it ends where it is used wrongly or a file cannot be read.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::path::{Path, PathBuf};
use std::process::Output;

/// The fixture tree, of the same shape as the targets.
fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tree")
}

const TREE: [&str; 2] = ["status.rs", "status/json_form.rs"];

/// Holds a run to a refusal: the status, nothing on standard output, and words on standard error, which it gives.
#[track_caller]
fn refused(run: &Output, status: i32) -> String {
    assert_eq!(code(run), Some(status), "{}", said(run));
    assert_eq!(text(&run.stdout), "", "{}", said(run));
    let why = text(&run.stderr);
    assert!(why.starts_with("complexity: "), "{}", said(run));
    why
}

// ---- The number ----

#[test]
fn test_WB_STATUS_523_the_fixture_tree_gives_its_known_number_twice() {
    // status.rs: fmt 2, move_of 5, by_move 2, so 9. json_form.rs: word 3, line 4, so 7. 9 + 7 = 16.
    for _ in 0..2 {
        let run = complexity_in(&tree(), &TREE);
        assert_eq!(code(&run), Some(0), "{}", said(&run));
        assert_eq!(text(&run.stdout), "16\n");
    }
}

#[test]
fn test_WB_STATUS_523_the_order_of_the_files_changes_nothing() {
    let run = complexity_in(&tree(), &[TREE[1], TREE[0]]);
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert_eq!(text(&run.stdout), "16\n");
}

#[test]
fn test_WB_STATUS_523_the_targets_give_one_number_above_0_and_the_same_again() {
    let first = complexity_in(&root(), &TARGETS);
    let again = complexity_in(&root(), &TARGETS);
    assert_eq!(code(&first), Some(0), "{}", said(&first));
    let number = text(&first.stdout);
    let digits = number.strip_suffix('\n').expect("no line feed at the end");
    assert!(digits.bytes().all(|byte| byte.is_ascii_digit()), "{:?}", number);
    assert!(digits.parse::<u64>().unwrap() > 0, "{:?}", number);
    assert_eq!(code(&again), Some(0), "{}", said(&again));
    assert_eq!(text(&again.stdout), number);
}

// ---- Used wrongly ----

#[test]
fn test_WB_STATUS_523_no_file_ends_with_2_and_the_usage() {
    let run = complexity_in::<&str>(&tree(), &[]);
    let why = refused(&run, 2);
    assert!(why.contains("usage: complexity "), "{}", why);
}

#[test]
fn test_WB_STATUS_523_an_option_that_is_not_known_ends_with_2_and_names_it() {
    for args in [&["--pil", TREE[0]][..], &["-p", TREE[0]], &[TREE[0], "--pil"]] {
        let run = complexity_in(&tree(), args);
        let why = refused(&run, 2);
        let option = args.iter().find(|word| word.starts_with('-')).unwrap();
        assert!(why.contains(option), "{:?}: {}", args, why);
        assert!(why.contains("usage: complexity "), "{:?}: {}", args, why);
    }
}

#[test]
fn test_WB_STATUS_524_the_pill_with_no_file_ends_with_2_and_the_usage() {
    let run = complexity_in(&tree(), &["--pill"]);
    let why = refused(&run, 2);
    assert!(why.contains("usage: complexity "), "{}", why);
}

// ---- A file that cannot be read ----

/// Holds the program to end with 1 and name the file where a file of `bytes` is given after one that can be read.
#[track_caller]
fn assert_unreadable(bytes: &[u8]) {
    let folder = folder();
    put(&folder.path, "good.rs", "fn f() {}\n");
    put(&folder.path, "broken.rs", bytes);
    let run = complexity_in(&folder.path, &["good.rs", "broken.rs"]);
    let why = refused(&run, 1);
    assert!(why.contains("broken.rs"), "{}", why);
}

#[test]
fn test_WB_STATUS_523_a_file_that_is_not_there_ends_with_1_and_is_named() {
    let run = complexity_in(&tree(), &[TREE[0], "nothing.rs"]);
    let why = refused(&run, 1);
    assert!(why.contains("nothing.rs"), "{}", why);
}

#[test]
fn test_WB_STATUS_523_a_folder_ends_with_1_and_is_named() {
    let run = complexity_in(&tree(), &[TREE[0], "status"]);
    let why = refused(&run, 1);
    assert!(why.contains("status"), "{}", why);
}

#[test]
fn test_WB_STATUS_523_a_file_that_is_not_utf_8_ends_with_1() {
    assert_unreadable(b"fn f() {}\n// \xff\n");
}

#[test]
fn test_WB_STATUS_523_a_string_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() { let _ = \"if; }\n");
}

#[test]
fn test_WB_STATUS_523_a_raw_string_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() { let _ = r##\"if\"#; }\n");
}

#[test]
fn test_WB_STATUS_523_a_comment_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() {}\n/* if /* nested */\n");
}

#[test]
fn test_WB_STATUS_523_a_bracket_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() { if true { }\n");
}

#[test]
fn test_WB_STATUS_523_a_bracket_that_closes_nothing_ends_with_1() {
    assert_unreadable(b"fn f() { } }\n");
}

#[test]
fn test_WB_STATUS_523_a_bracket_closed_by_another_ends_with_1() {
    assert_unreadable(b"fn f() { g(1]; }\n");
}

#[test]
fn test_WB_STATUS_524_the_pill_of_a_file_that_cannot_be_read_is_not_printed() {
    let run = complexity_in(&tree(), &["--pill", TREE[0], "nothing.rs"]);
    let why = refused(&run, 1);
    assert!(why.contains("nothing.rs"), "{}", why);
}

// ---- The pill ----

/// The fields of a JSON object with no object or list in it, each value as it is written.
#[track_caller]
fn fields(json: &str) -> Vec<(String, String)> {
    let inside = json
        .trim_end()
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .unwrap_or_else(|| panic!("no JSON object: {:?}", json));
    let (mut parts, mut quoted) = (vec![String::new()], false);
    for letter in inside.chars() {
        assert!(letter != '\\' && !"{}[]".contains(letter), "{:?}", json);
        quoted ^= letter == '"';
        if letter == ',' && !quoted {
            parts.push(String::new());
        } else {
            parts.last_mut().unwrap().push(letter);
        }
    }
    parts
        .iter()
        .map(|part| {
            let (key, value) = part.split_once(':').unwrap_or_else(|| panic!("{:?}", json));
            (key.trim().to_string(), value.trim().to_string())
        })
        .collect()
}

/// The fields of the pill of one file of `rust`.
#[track_caller]
fn pill_of(rust: &str) -> Vec<(String, String)> {
    let folder = folder();
    put(&folder.path, "lib.rs", rust);
    let run = complexity_in(&folder.path, &["--pill", "lib.rs"]);
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    let json = text(&run.stdout);
    assert!(json.ends_with('\n') && json.lines().count() == 1, "{:?}", json);
    fields(&json)
}

#[test]
fn test_WB_STATUS_524_the_pill_is_the_json_shields_io_reads_with_the_number_as_its_message() {
    // f 1 + if 1 = 2.
    let pill = pill_of("fn f(a: bool) { if a {} }\n");
    let keys: Vec<&str> = pill.iter().map(|field| field.0.as_str()).collect();
    assert_eq!(
        keys,
        ["\"schemaVersion\"", "\"label\"", "\"message\"", "\"color\""],
        "the fields the storyboard writes, in its order"
    );
    // shields.io asks for a number in schemaVersion and for a string in message.
    assert_eq!(pill[0].1, "1");
    assert_eq!(pill[1].1, "\"CC (status)\"");
    assert_eq!(pill[2].1, "\"2\"");
}

#[test]
fn test_WB_STATUS_524_the_colour_of_the_pill_judges_no_number() {
    let low = pill_of("fn f() {}\n");
    let high = pill_of(&"fn f(a: bool) { if a {} }\n".repeat(900));
    assert_eq!(high[2].1, "\"1800\"");
    assert_eq!(low[3], high[3], "the colour changes with the number");
    let neutral = [
        "blue",
        "informational",
        "lightgrey",
        "lightgray",
        "grey",
        "gray",
        "inactive",
    ];
    let colour = low[3].1.trim_matches('"');
    assert!(neutral.contains(&colour), "{} says good or bad", colour);
}
