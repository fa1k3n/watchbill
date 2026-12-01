//! The tests of the storyboard (#506, #507): the state of each story from its acceptance tests, the pills, the page,
//! and the program's exit status. All from recorded inputs; nothing reaches the network.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use storyboard::{page, parse_releases, parse_results, parse_stories, pill, regressions_pill, state, State};

const RELEASES: &str = "1.0.0\tEight bells\ttrust\n2.0.0\tDead reckoning\tsteering by the record\n";

fn stories() -> Vec<storyboard::Story> {
    parse_stories(concat!(
        "10\tclosed\t1.0.0\tSigned records\tacceptance_10_a,acceptance_10_b\n",
        "11\topen\t1.0.0\tViews\tacceptance_11_a,acceptance_11_b\n",
        "12\topen\t1.0.0\tResources\tacceptance_12_a\n",
        "13\tclosed\t1.0.0\tPlans\tacceptance_13_a\n",
        "14\topen\t1.0.0\tTiers & <usage>\t\n",
        "20\topen\t2.0.0\tExplorer\tacceptance_20_a\n",
    ))
    .unwrap()
}

const RESULTS: &str = "\
running 6 tests
test acceptance_10_a ... ok
test acceptance_10_b ... ok
test acceptance_11_a ... ok
test acceptance_11_b ... FAILED
test acceptance_12_a ... ok
test acceptance_13_a ... FAILED

failures:
test result: FAILED. 4 passed; 2 failed; 0 ignored
";

fn by_number(number: u32) -> storyboard::Story {
    stories().into_iter().find(|story| story.number == number).unwrap()
}

#[test]
fn a_closed_story_whose_tests_all_pass_is_accepted() {
    assert_eq!(state(&by_number(10), &parse_results(RESULTS)), State::Accepted);
}

#[test]
fn an_open_story_with_a_failing_test_is_expected_red() {
    assert_eq!(state(&by_number(11), &parse_results(RESULTS)), State::ExpectedRed);
}

#[test]
fn an_open_story_whose_tests_all_pass_is_green_and_still_open() {
    assert_eq!(state(&by_number(12), &parse_results(RESULTS)), State::GreenOpen);
}

#[test]
fn a_closed_story_with_a_failing_test_is_a_regression() {
    assert_eq!(state(&by_number(13), &parse_results(RESULTS)), State::Regression);
}

#[test]
fn a_story_that_names_no_test_has_no_test_yet() {
    assert_eq!(state(&by_number(14), &parse_results(RESULTS)), State::NoTest);
}

#[test]
fn a_test_a_story_names_that_did_not_run_counts_as_failing() {
    // acceptance_20_a is named by the story, and is not coded yet.
    assert_eq!(state(&by_number(20), &parse_results(RESULTS)), State::ExpectedRed);
    let closed = parse_stories("21\tclosed\t2.0.0\tGone\tacceptance_21_a\n").unwrap();
    assert_eq!(state(&closed[0], &parse_results("")), State::Regression);
}

#[test]
fn results_are_read_from_the_lines_of_the_test_harness_only() {
    let results = parse_results(RESULTS);
    assert_eq!(results.get("acceptance_10_a"), Some(&true));
    assert_eq!(results.get("acceptance_11_b"), Some(&false));
    assert_eq!(results.len(), 6);
    // A test that is not an acceptance test is not one of them.
    assert!(parse_results("test other_test ... ok\n").is_empty());
}

#[test]
fn a_pill_counts_the_accepted_stories_of_its_release() {
    let releases = parse_releases(RELEASES).unwrap();
    let pill = pill(&releases[0], &stories(), &parse_results(RESULTS));
    assert!(pill.contains("\"schemaVersion\":1"), "{}", pill);
    assert!(pill.contains("\"label\":\"Eight bells (1.0)\""), "{}", pill);
    assert!(pill.contains("\"message\":\"1 of 5 accepted\""), "{}", pill);
}

#[test]
fn a_pill_is_red_with_a_regression_orange_while_stories_are_open_and_green_when_all_are_accepted() {
    let releases = parse_releases(RELEASES).unwrap();
    let results = parse_results(RESULTS);
    assert!(pill(&releases[0], &stories(), &results).contains("\"color\":\"red\""));
    assert!(pill(&releases[1], &stories(), &results).contains("\"color\":\"orange\""));
    let done = parse_stories("30\tclosed\t2.0.0\tDone\tacceptance_30_a\n").unwrap();
    let pass = parse_results("test acceptance_30_a ... ok\n");
    assert!(pill(&releases[1], &done, &pass).contains("\"color\":\"brightgreen\""));
    assert!(pill(&releases[1], &done, &pass).contains("\"message\":\"1 of 1 accepted\""));
}

#[test]
fn a_release_with_no_story_says_so_in_grey() {
    let releases = parse_releases(RELEASES).unwrap();
    let pill = pill(&releases[1], &[], &parse_results(""));
    assert!(pill.contains("\"message\":\"no stories\""), "{}", pill);
    assert!(pill.contains("\"color\":\"lightgrey\""), "{}", pill);
}

#[test]
fn the_regressions_pill_names_how_many() {
    let results = parse_results(RESULTS);
    let pill = regressions_pill(&stories(), &results);
    assert!(pill.contains("\"message\":\"1\""), "{}", pill);
    assert!(pill.contains("\"color\":\"red\""), "{}", pill);
    let none = regressions_pill(&[], &results);
    assert!(none.contains("\"message\":\"none\""), "{}", none);
    assert!(none.contains("\"color\":\"brightgreen\""), "{}", none);
}

#[test]
fn the_page_shows_each_release_its_stories_their_states_and_tests_and_escapes_what_it_shows() {
    let releases = parse_releases(RELEASES).unwrap();
    let html = page(&releases, &stories(), &parse_results(RESULTS), "nightly 2026-12-01");
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("Eight bells (1.0)") && html.contains("Dead reckoning (2.0)"));
    assert!(html.contains("https://github.com/Fa1k3n/watchbill/issues/11"));
    for word in [
        "accepted",
        "expected red",
        "green, still open",
        "regression",
        "no test yet",
    ] {
        assert!(html.contains(word), "{} in {}", word, html);
    }
    assert!(html.contains("acceptance_20_a") && html.contains("not coded"));
    assert!(html.contains("Tiers &amp; &lt;usage&gt;"));
    assert!(!html.contains("<usage>"));
    assert!(html.contains("nightly 2026-12-01"));
}

#[test]
fn a_line_of_the_stories_that_is_not_five_fields_is_refused_with_its_line() {
    let err = parse_stories("10\topen\t1.0.0\n").unwrap_err();
    assert!(err.contains("line 1"), "{}", err);
    assert!(parse_stories("x\topen\t1.0.0\tT\t\n").is_err());
    assert!(parse_stories("10\tmaybe\t1.0.0\tT\t\n").is_err());
}

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_storyboard"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("storyboard-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_program_writes_the_page_the_pills_and_the_states_and_ends_with_1_on_a_regression() {
    let dir = scratch("regression");
    fs::write(dir.join("releases.tsv"), RELEASES).unwrap();
    fs::write(
        dir.join("stories.tsv"),
        "10\tclosed\t1.0.0\tA\tacceptance_10_a\n11\topen\t2.0.0\tB\tacceptance_11_a\n",
    )
    .unwrap();
    fs::write(dir.join("results.txt"), "test acceptance_10_a ... FAILED\n").unwrap();
    let out = dir.join("site");
    let run = Command::new(bin())
        .args([
            dir.join("releases.tsv"),
            dir.join("stories.tsv"),
            dir.join("results.txt"),
            out.clone(),
        ])
        .arg("nightly")
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(1), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(fs::read_to_string(out.join("index.html"))
        .unwrap()
        .contains("regression"));
    assert!(fs::read_to_string(out.join("pills/1.0.0.json"))
        .unwrap()
        .contains("0 of 1 accepted"));
    assert!(fs::read_to_string(out.join("pills/2.0.0.json"))
        .unwrap()
        .contains("0 of 1 accepted"));
    assert!(fs::read_to_string(out.join("pills/regressions.json"))
        .unwrap()
        .contains("\"message\":\"1\""));
    let states = fs::read_to_string(out.join("stories.json")).unwrap();
    assert!(
        states.contains("\"number\":10") && states.contains("\"state\":\"regression\""),
        "{}",
        states
    );
    assert!(String::from_utf8_lossy(&run.stderr).contains("#10"));
}

#[test]
fn the_program_ends_with_0_with_no_regression_and_2_when_used_wrongly() {
    let dir = scratch("clean");
    fs::write(dir.join("releases.tsv"), RELEASES).unwrap();
    fs::write(dir.join("stories.tsv"), "11\topen\t1.0.0\tB\tacceptance_11_a\n").unwrap();
    fs::write(dir.join("results.txt"), "").unwrap();
    let ok = Command::new(bin())
        .args([
            dir.join("releases.tsv"),
            dir.join("stories.tsv"),
            dir.join("results.txt"),
            dir.join("site"),
        ])
        .arg("nightly")
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0), "{}", String::from_utf8_lossy(&ok.stderr));
    let wrong = Command::new(bin()).arg("one").output().unwrap();
    assert_eq!(wrong.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("usage"));
}
