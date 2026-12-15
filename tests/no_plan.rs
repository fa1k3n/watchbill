//! A word that is no plan, given to `wb answer` and `wb accept` (#818): refused as a limit with 1, with nothing written
//! and no pattern run; where the word is the branch of a plan, the plan is named.
//!
//! Each pattern of `watchbill.yml` is a stand-in that writes its name to `.tracker/calls`, a folder git does not see.
//! Nothing asks the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::Path;

/// The pattern `branch` of the issue's example.
const BRANCH: &str = "issue-{plan}";

/// Each pattern that asks the tracker or the git server, or is run at an acceptance, noting that it was run.
const PATTERNS: [(&str, &str); 10] = [
    ("issue_text", "{issue}"),
    ("issue_comment", "{issue}"),
    ("issue_comments", "{issue}"),
    ("issue_comment_bodies", "{issue}"),
    ("change_of_branch", "{branch}"),
    ("change_text", "{change}"),
    ("change_comment", "{change}"),
    ("change_comments", "{change}"),
    ("change_comment_bodies", "{change}"),
    ("needs", ""),
];

/// The forms of `wb answer` that take a plan, each as the words after the plan.
const ANSWERS: [&[&str]; 7] = [
    &[],
    &["-q"],
    &["--show"],
    &["--suggested"],
    &["tester.q1", "1"],
    &["--suggested", "tester.q1", "1"],
    &["--amend", "tester.q1", "1"],
];

/// The forms of `wb accept`, each as the words after the plan.
const ACCEPTS: [&[&str]; 7] = [
    &[],
    &["--no-commit"],
    &["-n"],
    &["--verbose"],
    &["-v"],
    &["--quiet"],
    &["-q"],
];

/// A repository set up by `wb init --yes` with the pattern `branch` given, committed on `main`. Ada's key may accept,
/// start and answer.
fn set_up(branch: &str) -> Folder {
    let folder = repository(None);
    let path = &folder.path;
    git(path, &["config", "user.name", "Ada Lovelace"]);
    git(path, &["config", "user.email", "ada@example.org"]);
    git(path, &["config", "commit.gpgsign", "false"]);
    let run = wb(path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml: String = read(&config(path))
        .lines()
        .filter(|line| !line.starts_with("branch:"))
        .map(|line| format!("{}\n", line))
        .collect();
    yml.push_str(&format!("branch: '{}'\n", branch));
    for (name, given) in PATTERNS {
        yml.push_str(&format!("{0}: 'sh .tracker/call.sh {0} {1}'\n", name, given));
    }
    fs::write(config(path), yml).unwrap();
    put(path, ".git/info/exclude", ".tracker/\n");
    put(path, ".tracker/call.sh", "echo \"$*\" >> .tracker/calls\n");
    git(path, &["add", "--", ".gitignore", ".watchbill"]);
    git(path, &["commit", "-q", "-m", "Set up"]);
    git(path, &["branch", "-M", "main"]);
    signing_as(path, "accept,start,answer");
    folder
}

/// The repository with the plan `person-wait`, and its hash.
fn with_plan() -> (Folder, String) {
    let folder = set_up(BRANCH);
    let plan = plan_named(&folder.path, "person-wait", "A wait for a person ends with their act.");
    (folder, plan)
}

/// The patterns that were run, one to a line.
fn calls(folder: &Path) -> String {
    fs::read_to_string(folder.join(".tracker/calls")).unwrap_or_default()
}

/// All that a command could write: each ref and tag, `HEAD`, the objects, and the index and the working tree.
fn held(folder: &Path) -> Vec<String> {
    [
        &["for-each-ref"][..],
        &["symbolic-ref", "HEAD"],
        &["rev-parse", "HEAD"],
        &["count-objects", "-v"],
        &["status", "--porcelain", "--ignored", "--untracked-files=all"],
    ]
    .iter()
    .map(|args| git_text(folder, args).unwrap_or_else(|| panic!("git {:?} failed", args)))
    .collect()
}

/// `wb <command> <word>` in each of `forms` ends with 1, prints nothing on standard output and `there is no plan <said>.`
/// alone on standard error, writes nothing and runs no pattern.
fn refused(folder: &Path, command: &str, forms: &[&[&str]], word: &str, said: &str) {
    let before = held(folder);
    let ran = calls(folder);
    for form in forms {
        let mut args = vec![command, word];
        args.extend(*form);
        let run = wb(folder, &args, "1\n1\n");
        assert_eq!(
            text(&run.stderr),
            format!(
                "wb {}: limit: there is no plan {}. wb plan list lists the plans. Nothing written.\n",
                command, said
            ),
            "{:?}",
            args
        );
        assert_eq!(code(&run), Some(1), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        assert_eq!(held(folder), before, "{:?} wrote", args);
        assert_eq!(calls(folder), ran, "{:?} ran a pattern", args);
    }
}

/// The refusal that names no plan.
fn refused_unnamed(folder: &Path, command: &str, word: &str) {
    refused(folder, command, &[&[]], word, word);
}

/// The refusal that names `plan` as the plan whose branch the word is.
fn refused_naming(folder: &Path, command: &str, word: &str, plan: &str) {
    let said = format!("{}; it is the branch of plan {}", word, plan);
    refused(folder, command, &[&[]], word, &said);
}

// ---- WB-ANSWER-331 and WB-TASK-351: a word that is no plan ----

/// The hash of the one job of the plan.
fn job_of(folder: &Path, plan: &str) -> String {
    let listed = git_text(
        folder,
        &["ls-tree", "--name-only", &format!("refs/watchbill/plans/{}:jobs", plan)],
    );
    listed.expect("the plan's jobs").trim().to_string()
}

#[test]
fn test_WB_ANSWER_331_a_word_that_is_no_plan_is_refused_by_each_form_with_nothing_written_and_no_pattern_run() {
    let (folder, _) = with_plan();
    refused(&folder.path, "answer", &ANSWERS, "nosuchplan", "nosuchplan");
}

#[test]
fn test_WB_TASK_351_a_word_that_is_no_plan_is_refused_by_each_form_with_nothing_written_and_no_pattern_run() {
    let (folder, _) = with_plan();
    refused(&folder.path, "accept", &ACCEPTS, "nosuchplan", "nosuchplan");
}

#[test]
fn test_WB_ANSWER_331_the_hash_of_a_job_is_no_plan_and_its_plan_is_not_named() {
    let (folder, plan) = with_plan();
    refused_unnamed(&folder.path, "answer", &job_of(&folder.path, &plan));
}

#[test]
fn test_WB_TASK_351_the_hash_of_a_job_is_no_plan_and_its_plan_is_not_named() {
    let (folder, plan) = with_plan();
    refused_unnamed(&folder.path, "accept", &job_of(&folder.path, &plan));
}

/// A plan with a branch and no ref, the branch here for 54 and at `origin` alone for 55, is not said to be no plan.
fn a_branch_makes_a_plan(command: &str, ends: i32) {
    let folder = set_up(BRANCH);
    let path = &folder.path;
    git(path, &["branch", "issue-54-work", "main"]);
    git(path, &["update-ref", "refs/remotes/origin/issue-55", "main"]);
    for word in ["54", "55"] {
        let run = wb(path, &[command, word], "");
        assert_eq!(code(&run), Some(ends), "{}: {}", word, text(&run.stderr));
        assert!(!text(&run.stderr).contains("there is no plan"), "{}", text(&run.stderr));
    }
    // A word with no branch of its own is no plan, beside them.
    refused_unnamed(path, command, "56");
}

#[test]
fn test_WB_ANSWER_331_a_word_with_a_branch_here_or_at_origin_and_no_ref_is_a_plan_and_one_with_neither_is_none() {
    a_branch_makes_a_plan("answer", 0);
}

#[test]
fn test_WB_TASK_351_a_word_with_a_branch_here_or_at_origin_and_no_ref_is_a_plan_and_one_with_neither_is_none() {
    a_branch_makes_a_plan("accept", 1);
}

/// `line` in the place of the line `branch` of `watchbill.yml`, committed; the number of that line.
fn branch_line(folder: &Path, line: &str) -> usize {
    let held = read(&config(folder));
    let at = held.lines().position(|held| held.starts_with("branch:")).unwrap();
    let mut lines: Vec<&str> = held.lines().collect();
    lines[at] = line;
    fs::write(config(folder), format!("{}\n", lines.join("\n"))).unwrap();
    git(
        folder,
        &["commit", "-q", "-m", "The pattern", "--", ".watchbill/watchbill.yml"],
    );
    at + 1
}

/// Where the pattern `branch` cannot be read, a word with no ref is refused by each of `forms` with the fault of the
/// file, its path from the root, and is not said to be no plan, though a branch of it is there. The plan with a ref is
/// still a plan: the command ends with `ends` for it, and says `says`.
fn a_pattern_that_cannot_be_read(command: &str, forms: &[&[&str]], ends: i32, says: &str) {
    let (folder, _) = with_plan();
    let path = &folder.path;
    git(path, &["branch", "issue-54", "main"]);
    for (line, fault) in [
        ("branch: 'issue-{issue}'", "{issue}"),
        ("branch: 5", "branch"),
        ("branch: !word 'issue-{plan}'", "tag"),
    ] {
        let at = branch_line(path, line);
        let before = held(path);
        for form in forms {
            let mut args = vec![command, "54"];
            args.extend(*form);
            let run = wb(path, &args, "1\n1\n");
            let said = text(&run.stderr);
            assert_eq!(code(&run), Some(1), "{}, {:?}: {}", line, args, said);
            assert_eq!(text(&run.stdout), "", "{}, {:?}", line, args);
            let start = format!("wb {}: limit: .watchbill/watchbill.yml, line {}", command, at);
            assert!(said.starts_with(&start), "{}, {:?}: {}", line, args, said);
            assert!(said.contains(fault), "{}, {:?}: {}", line, args, said);
            assert!(said.ends_with(". Nothing written.\n"), "{}, {:?}: {}", line, args, said);
            assert_eq!(said.lines().count(), 1, "{}, {:?}: {}", line, args, said);
            assert!(!said.contains("there is no plan"), "{}, {:?}: {}", line, args, said);
            assert_eq!(held(path), before, "{}, {:?} wrote", line, args);
            assert_eq!(calls(path), "", "{}, {:?} ran a pattern", line, args);
        }
        let run = wb(path, &[command, "person-wait"], "");
        let said = format!("{}{}", text(&run.stdout), text(&run.stderr));
        assert_eq!(code(&run), Some(ends), "{}: {}", line, said);
        assert!(said.contains(says), "{}: {}", line, said);
    }
}

#[test]
fn test_WB_ANSWER_331_a_word_with_no_ref_is_refused_with_the_fault_where_the_pattern_branch_cannot_be_read() {
    a_pattern_that_cannot_be_read("answer", &ANSWERS, 0, "no open question");
}

#[test]
fn test_WB_TASK_351_a_word_with_no_ref_is_refused_with_the_fault_where_the_pattern_branch_cannot_be_read() {
    a_pattern_that_cannot_be_read("accept", &ACCEPTS, 1, "its state is no file");
}

// ---- WB-ANSWER-332 and WB-TASK-352: the branch of a plan ----

/// The branch of a plan by the pattern, first while no branch of it is there, then while it is.
fn the_filled_pattern_names_the_plan(command: &str, forms: &[&[&str]]) {
    let (folder, _) = with_plan();
    let path = &folder.path;
    let said = "issue-person-wait; it is the branch of plan person-wait";
    refused(path, command, forms, "issue-person-wait", said);
    git(path, &["branch", "issue-person-wait", "main"]);
    refused(path, command, forms, "issue-person-wait", said);
}

#[test]
fn test_WB_ANSWER_332_the_branch_of_a_plan_names_the_plan_whether_the_branch_is_there_or_not() {
    the_filled_pattern_names_the_plan("answer", &ANSWERS);
}

#[test]
fn test_WB_TASK_352_the_branch_of_a_plan_names_the_plan_whether_the_branch_is_there_or_not() {
    the_filled_pattern_names_the_plan("accept", &ACCEPTS);
}

/// A longer branch names the plan only where it is there, here or at `origin`, and a `-` follows the filled pattern.
fn a_longer_branch_names_the_plan_where_it_is_there(command: &str) {
    let (folder, _) = with_plan();
    let path = &folder.path;
    refused_unnamed(path, command, "issue-person-wait-2");
    git(path, &["branch", "issue-person-wait-2", "main"]);
    refused_naming(path, command, "issue-person-wait-2", "person-wait");
    git(path, &["update-ref", "refs/remotes/origin/issue-person-wait-3", "main"]);
    refused_naming(path, command, "issue-person-wait-3", "person-wait");
    git(path, &["branch", "issue-person-waits", "main"]);
    refused_unnamed(path, command, "issue-person-waits");
}

#[test]
fn test_WB_ANSWER_332_a_longer_branch_of_a_plan_names_the_plan_where_it_is_there() {
    a_longer_branch_names_the_plan_where_it_is_there("answer");
}

#[test]
fn test_WB_TASK_352_a_longer_branch_of_a_plan_names_the_plan_where_it_is_there() {
    a_longer_branch_names_the_plan_where_it_is_there("accept");
}

/// Two plans, `person` and `person-wait`: the branch that is one's filled pattern is that one's, though it could be a
/// longer branch of the other; one that could be a longer branch of both names neither.
fn two_plans(command: &str) {
    let (folder, _) = with_plan();
    let path = &folder.path;
    plan_named(path, "person", "A person is asked.");
    for branch in ["issue-person-wait", "issue-person-wait-2", "issue-person-2"] {
        git(path, &["branch", branch, "main"]);
    }
    refused_naming(path, command, "issue-person-wait", "person-wait");
    refused_naming(path, command, "issue-person", "person");
    refused_naming(path, command, "issue-person-2", "person");
    refused_unnamed(path, command, "issue-person-wait-2");
}

#[test]
fn test_WB_ANSWER_332_of_two_plans_the_exact_one_is_named_and_where_two_are_left_none_is() {
    two_plans("answer");
}

#[test]
fn test_WB_TASK_352_of_two_plans_the_exact_one_is_named_and_where_two_are_left_none_is() {
    two_plans("accept");
}

/// The branch of a plan removed names no plan, and leaves the branch to the plan that is not removed.
fn a_removed_plan_is_not_named(command: &str) {
    let (folder, _) = with_plan();
    let path = &folder.path;
    git(path, &["branch", "issue-person-wait", "main"]);
    let run = wb(path, &["plan", "remove", "person-wait"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    refused_unnamed(path, command, "issue-person-wait");
    plan_named(path, "person", "A person is asked.");
    refused_naming(path, command, "issue-person-wait", "person");
}

#[test]
fn test_WB_ANSWER_332_the_branch_of_a_removed_plan_does_not_name_it() {
    a_removed_plan_is_not_named("answer");
}

#[test]
fn test_WB_TASK_352_the_branch_of_a_removed_plan_does_not_name_it() {
    a_removed_plan_is_not_named("accept");
}

/// The pattern is the project's own, with words on both sides of the plan.
fn another_pattern(command: &str) {
    let folder = set_up("wip-{plan}-dev");
    let path = &folder.path;
    plan_named(path, "person-wait", "A wait for a person ends with their act.");
    git(path, &["branch", "wip-person-wait-dev-2", "main"]);
    refused_naming(path, command, "wip-person-wait-dev", "person-wait");
    refused_naming(path, command, "wip-person-wait-dev-2", "person-wait");
    refused_unnamed(path, command, "issue-person-wait");
    refused_unnamed(path, command, "wip-person-wait");
}

#[test]
fn test_WB_ANSWER_332_the_branch_is_read_by_the_pattern_of_watchbill_yml() {
    another_pattern("answer");
}

#[test]
fn test_WB_TASK_352_the_branch_is_read_by_the_pattern_of_watchbill_yml() {
    another_pattern("accept");
}

/// A plan whose first commit holds a name `wb plan -b` would refuse has its branch from its whole hash, and is named as
/// `wb plan list` prints it, by the first 12 hex digits.
fn a_plan_with_no_name(command: &str) {
    let folder = set_up(BRANCH);
    let plan = plan_named(&folder.path, "abcdef12", "A wait for a person ends with their act.");
    let listed = text(&wb(&folder.path, &["plan", "list"], "").stdout);
    assert_eq!(listed, format!("{}\n", &plan[..12]));
    refused_naming(&folder.path, command, &format!("issue-{}", plan), &plan[..12]);
}

#[test]
fn test_WB_ANSWER_332_a_plan_with_no_name_is_named_as_wb_plan_list_prints_it() {
    a_plan_with_no_name("answer");
}

#[test]
fn test_WB_TASK_352_a_plan_with_no_name_is_named_as_wb_plan_list_prints_it() {
    a_plan_with_no_name("accept");
}

// ---- WB-ANSWER-333 and WB-TASK-353: a plan by its name, its hash, or a prefix of 7 hex digits or more ----

#[test]
fn test_WB_ANSWER_333_a_plan_is_found_by_its_name_its_whole_hash_and_7_hex_digits_of_it() {
    let (folder, plan) = with_plan();
    let path = &folder.path;
    let asked = format!("[questions] {}.tester q1\n\nq1: Which brake?\n", plan);
    stamps_on_ref(path, &plan, &["[stamp] tester round 1", &asked]);
    for word in ["person-wait", plan.as_str(), &plan[..12], &plan[..7]] {
        let run = wb(path, &["answer", word, "--show"], "");
        assert_eq!(code(&run), Some(0), "{}: {}", word, text(&run.stderr));
        let shown = text(&run.stdout);
        assert!(shown.contains("Which brake?"), "{}: {}", word, shown);
    }
}

#[test]
fn test_WB_TASK_353_a_plan_is_found_by_its_name_its_whole_hash_and_7_hex_digits_of_it() {
    for take in [None, Some(40), Some(12), Some(7)] {
        let (folder, plan) = with_plan();
        let path = &folder.path;
        planner_read(path, &plan);
        file_on_ref(path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
        let word = take.map_or("person-wait", |digits| &plan[..digits]);
        let run = wb(path, &["accept", "--no-commit", word], "");
        assert_eq!(code(&run), Some(0), "{}: {}", word, text(&run.stderr));
        assert_eq!(acceptance_tags(path, &plan).lines().count(), 1, "{}", word);
    }
}

#[test]
fn test_WB_ANSWER_333_a_prefix_of_6_hex_digits_is_no_plan() {
    let (folder, plan) = with_plan();
    refused_unnamed(&folder.path, "answer", &plan[..6]);
}

#[test]
fn test_WB_TASK_353_a_prefix_of_6_hex_digits_is_no_plan() {
    let (folder, plan) = with_plan();
    refused_unnamed(&folder.path, "accept", &plan[..6]);
}
