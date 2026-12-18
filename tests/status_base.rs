//! `wb status` says what the plan's work started from (#821): the line `base:` of `wb status <plan>`, the words `behind <n>`
//! in the plan's line, and the field `base` of the JSON form. Run as a person runs it, in a repository made for the test;
//! `origin/main` is a ref the test sets, as a fetch would have left it.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::json::{self, Json};
use common::*;
use std::fs;
use std::io::Write;
use std::path::Path;

const PATTERNS: &str = "issue_comments: \"cat .tracker/{issue}.comments\"\n";

/// A repository set up by `wb init --yes`, on `main`, signing as Ada, with no `origin/main` yet.
fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(PATTERNS.as_bytes()).unwrap();
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    git(&folder.path, &["branch", "-m", "main"]);
    signing_as(&folder.path, "accept,start,answer");
    folder
}

fn head(folder: &Path) -> String {
    git_text(folder, &["rev-parse", "HEAD"]).unwrap().trim().to_string()
}

/// The branch of the plan, its file written and accepted, as `wb` leaves a plan to be worked on. The branch checked out
/// stays as it was.
fn plan_branch(folder: &Path, plan: &str) {
    put(folder, &format!(".tracker/{}.comments", plan), "");
    let back = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap().trim().to_string();
    let name = format!("plan-{}-work", plan);
    git(folder, &["checkout", "-q", "-b", &name]);
    file_on_ref(folder, plan, &BARE.replace("{issue}", plan));
    let run = wb(folder, &["accept", "--no-commit", "--", plan], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let work = format!("work-{}.txt", plan);
    put(folder, &work, "work\n");
    git(folder, &["add", "--", &work]);
    git(folder, &["commit", "-q", "-m", "Work"]);
    git(folder, &["checkout", "-q", &back]);
    let tip = git_text(folder, &["rev-parse", &name]).unwrap();
    git(folder, &["update-ref", &format!("refs/remotes/origin/{}", name), tip.trim()]);
}

const BARE: &str = "issue: '{issue}'
from: 3f0c1d9e
requirements: []
interface: |
  none
changes: []
reads:
  tester: []
  coder: []
  reviewer: []
  fixer: []
existing_tests_changed: []
questions: []
";

/// A plan whose stamps (`stamps`, the base of each the commit `main` is at) are on its ref, and its branch.
fn plan_with_stamps(folder: &Path, plan: &str, stamps: &[&str]) {
    stamps_on_ref(folder, plan, stamps);
    plan_branch(folder, plan);
}

/// `n` commits more on `main`, and `origin/main` at its tip: as a fetch leaves it.
fn origin_ahead_by(folder: &Path, n: usize) {
    for i in 0..n {
        git(folder, &["commit", "-q", "--allow-empty", "-m", &format!("Upstream {}", i + 1)]);
    }
    fetched(folder);
}

/// `origin/main` at the tip of `main`.
fn fetched(folder: &Path) {
    let tip = head(folder);
    git(folder, &["update-ref", "refs/remotes/origin/main", &tip]);
}

fn said(folder: &Path, args: &[&str]) -> String {
    let mut all = vec!["status"];
    all.extend_from_slice(args);
    let run = wb(folder, &all, "");
    assert_eq!(code(&run), Some(0), "{} {}", text(&run.stdout), text(&run.stderr));
    text(&run.stdout)
}

fn base_line(folder: &Path, plan: &str) -> Option<String> {
    said(folder, &[plan])
        .lines()
        .find(|line| line.starts_with("base:"))
        .map(str::to_string)
}

fn json_line(folder: &Path, plan: &str) -> Json {
    let out = said(folder, &["--format", "json", plan]);
    json::lines(&out)
        .into_iter()
        .find(|line| line.get("kind").and_then(Json::as_str) == Some("plan"))
        .unwrap_or_else(|| panic!("no line of a plan: {}", out))
}

fn short(commit: &str) -> &str {
    &commit[..12]
}

/// A plan 5 whose coder's round 1 started at `main`, and `origin/main` `n` commits after it. The base.
fn behind_by(n: usize) -> (Folder, String) {
    let folder = set_up();
    fetched(&folder.path);
    let base = head(&folder.path);
    plan_with_stamps(&folder.path, "5", &["[stamp] coder round 1"]);
    origin_ahead_by(&folder.path, n);
    (folder, base)
}

// ---- WB-STATUS-523, 524, 525 ----

#[test]
fn test_WB_STATUS_523_a_plan_whose_base_is_behind_has_the_line_base_with_the_number_of_commits() {
    let (folder, base) = behind_by(4);
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!(
            "base: {} (coder round 1), 4 commits behind origin/main",
            short(&base)
        ))
    );
}

#[test]
fn test_WB_STATUS_523_the_number_is_the_commits_origin_holds_and_the_base_does_not() {
    // The base holds two commits of its own, origin/main three the base does not: three, not five and not two.
    let folder = set_up();
    fetched(&folder.path);
    git(&folder.path, &["checkout", "-q", "-b", "side"]);
    for i in 0..2 {
        git(&folder.path, &["commit", "-q", "--allow-empty", "-m", &format!("Own {}", i)]);
    }
    let base = head(&folder.path);
    plan_with_stamps(&folder.path, "5", &["[stamp] coder round 1"]);
    git(&folder.path, &["checkout", "-q", "main"]);
    origin_ahead_by(&folder.path, 3);
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!(
            "base: {} (coder round 1), 3 commits behind origin/main",
            short(&base)
        ))
    );
}

#[test]
fn test_WB_STATUS_523_the_line_is_the_name_of_the_default_branch_of_the_repository() {
    // `<default>` is the short name of the default branch, whatever it is called.
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(PATTERNS.as_bytes()).unwrap();
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    git(&folder.path, &["branch", "-m", "trunk"]);
    signing_as(&folder.path, "accept,start,answer");
    let tip = head(&folder.path);
    git(&folder.path, &["update-ref", "refs/remotes/origin/trunk", &tip]);
    plan_with_stamps(&folder.path, "5", &["[stamp] coder round 1"]);
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "More"]);
    let tip = head(&folder.path);
    git(&folder.path, &["update-ref", "refs/remotes/origin/trunk", &tip]);
    let line = base_line(&folder.path, "5").unwrap_or_default();
    assert!(line.ends_with(", 1 commit behind origin/trunk"), "{}", line);
}

#[test]
fn test_WB_STATUS_524_one_commit_behind_says_1_commit_not_1_commits() {
    let (folder, base) = behind_by(1);
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!("base: {} (coder round 1), 1 commit behind origin/main", short(&base)))
    );
}

#[test]
fn test_WB_STATUS_524_two_commits_behind_say_commits() {
    let (folder, _) = behind_by(2);
    let line = base_line(&folder.path, "5").unwrap_or_default();
    assert!(line.ends_with(", 2 commits behind origin/main"), "{}", line);
}

#[test]
fn test_WB_STATUS_525_a_plan_whose_base_is_origin_has_the_line_up_to_date() {
    let (folder, base) = behind_by(0);
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!("base: {} (coder round 1), up to date with origin/main", short(&base)))
    );
}

#[test]
fn test_WB_STATUS_525_a_base_that_holds_origin_and_more_is_up_to_date() {
    let folder = set_up();
    fetched(&folder.path);
    git(&folder.path, &["checkout", "-q", "-b", "side"]);
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "Own"]);
    let base = head(&folder.path);
    plan_with_stamps(&folder.path, "5", &["[stamp] coder round 1"]);
    git(&folder.path, &["checkout", "-q", "main"]);
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!("base: {} (coder round 1), up to date with origin/main", short(&base)))
    );
}

// ---- WB-STATUS-526: the newest stamp that counts, of any role ----

/// The plan 5 behind by 4, with the branch taking in `origin/main` and a reviewer's round 1 started on it. The tip.
fn taken_in() -> (Folder, String) {
    let (folder, _) = behind_by(4);
    git(&folder.path, &["checkout", "-q", "plan-5-work"]);
    git(&folder.path, &["merge", "-q", "--no-edit", "origin/main"]);
    let tip = head(&folder.path);
    stamps_on_ref(&folder.path, "5", &["[stamp] reviewer round 1"]);
    git(&folder.path, &["checkout", "-q", "main"]);
    (folder, tip)
}

#[test]
fn test_WB_STATUS_526_the_line_says_up_to_date_again_once_a_session_started_on_the_branch_that_took_origin_in() {
    let (folder, tip) = taken_in();
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!(
            "base: {} (reviewer round 1), up to date with origin/main",
            short(&tip)
        ))
    );
}

#[test]
fn test_WB_STATUS_526_the_branch_that_took_origin_in_with_no_session_after_it_is_still_behind() {
    let (folder, base) = behind_by(4);
    git(&folder.path, &["checkout", "-q", "plan-5-work"]);
    git(&folder.path, &["merge", "-q", "--no-edit", "origin/main"]);
    git(&folder.path, &["checkout", "-q", "main"]);
    let line = base_line(&folder.path, "5").unwrap_or_default();
    assert_eq!(
        line,
        format!("base: {} (coder round 1), 4 commits behind origin/main", short(&base))
    );
}

#[test]
fn test_WB_STATUS_526_wb_log_does_not_say_behind() {
    let (folder, _) = behind_by(4);
    let run = wb(&folder.path, &["log", "5"], "");
    let out = format!("{}{}", text(&run.stdout), text(&run.stderr));
    assert!(!out.contains("behind"), "{}", out);
    assert!(!out.contains("up to date with origin"), "{}", out);
}

// ---- WB-STATUS-527: the words in the brackets ----

#[test]
fn test_WB_STATUS_527_the_brackets_name_the_role_and_the_round_of_the_newest_stamp() {
    let folder = set_up();
    fetched(&folder.path);
    let base = head(&folder.path);
    plan_with_stamps(
        &folder.path,
        "5",
        &["[stamp] tester round 1", "[stamp] coder round 1", "[stamp] tester round 2"],
    );
    origin_ahead_by(&folder.path, 1);
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!("base: {} (tester round 2), 1 commit behind origin/main", short(&base)))
    );
}

#[test]
fn test_WB_STATUS_527_the_base_is_of_the_newest_stamp_and_not_the_first() {
    // Two stamps with two bases: the line holds the base of the newest.
    let folder = set_up();
    fetched(&folder.path);
    plan_with_stamps(&folder.path, "5", &["[stamp] tester round 1"]);
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "Second base"]);
    let second = head(&folder.path);
    stamps_on_ref(&folder.path, "5", &["[stamp] coder round 1"]);
    fetched(&folder.path);
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "Upstream"]);
    fetched(&folder.path);
    assert_eq!(
        base_line(&folder.path, "5"),
        Some(format!("base: {} (coder round 1), 1 commit behind origin/main", short(&second)))
    );
}

// ---- WB-STATUS-528: nothing is fetched ----

#[test]
fn test_WB_STATUS_528_status_compares_with_origin_as_last_fetched_and_fetches_nothing() {
    let bare = folder_named("origin.git");
    git(&bare.path, &["init", "-q", "--bare"]);
    let folder = repository(Some(bare.path.to_str().unwrap()));
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(PATTERNS.as_bytes()).unwrap();
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    git(&folder.path, &["branch", "-m", "main"]);
    signing_as(&folder.path, "accept,start,answer");
    fetched(&folder.path);
    let base = head(&folder.path);
    plan_with_stamps(&folder.path, "5", &["[stamp] coder round 1"]);
    // One commit as last fetched; the server holds three more.
    origin_ahead_by(&folder.path, 1);
    for i in 0..3 {
        git(&folder.path, &["commit", "-q", "--allow-empty", "-m", &format!("Later {}", i)]);
    }
    git(&folder.path, &["push", "-q", "origin", "main:main"]);
    let last_fetched = git_text(&folder.path, &["rev-parse", "origin/main"]).unwrap();
    let ahead = git_text(&folder.path, &["rev-parse", "main~3"]).unwrap();
    git(&folder.path, &["update-ref", "refs/remotes/origin/main", ahead.trim()]);
    let line = base_line(&folder.path, "5");
    assert_eq!(
        line,
        Some(format!("base: {} (coder round 1), 1 commit behind origin/main", short(&base)))
    );
    assert_ne!(last_fetched.trim(), ahead.trim());
    assert_eq!(
        git_text(&folder.path, &["rev-parse", "origin/main"]).unwrap().trim(),
        ahead.trim(),
        "the ref was moved by a fetch"
    );
    assert!(!folder.path.join(".git/FETCH_HEAD").exists(), "a fetch was made");
}

// ---- WB-STATUS-529: nothing to say ----

fn says_nothing_of_the_base(folder: &Path, plan: &str) {
    let out = said(folder, &[plan]);
    assert!(!out.lines().any(|line| line.starts_with("base:")), "{}", out);
    assert!(!out.contains("behind"), "{}", out);
    let long = said(folder, &[]);
    assert!(!long.contains("behind"), "{}", long);
    let line = json_line(folder, plan);
    assert!(line.at("base").is_null(), "{:?}", line);
}

#[test]
fn test_WB_STATUS_529_a_plan_with_no_stamp_that_counts_says_nothing_of_the_base() {
    let folder = set_up();
    fetched(&folder.path);
    plan_with_stamps(&folder.path, "5", &[]);
    origin_ahead_by(&folder.path, 2);
    says_nothing_of_the_base(&folder.path, "5");
}

#[test]
fn test_WB_STATUS_529_a_repository_with_no_origin_main_says_nothing_of_the_base() {
    let folder = set_up();
    plan_with_stamps(&folder.path, "5", &["[stamp] coder round 1"]);
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "More"]);
    assert!(git_text(&folder.path, &["rev-parse", "--verify", "-q", "refs/remotes/origin/main"]).is_none());
    says_nothing_of_the_base(&folder.path, "5");
}

// ---- WB-STATUS-530: a plan that is done ----

#[test]
fn test_WB_STATUS_530_a_plan_that_is_done_says_nothing_of_the_base() {
    let folder = set_up();
    fetched(&folder.path);
    plan_with_stamps(&folder.path, "9", &["[stamp] coder round 1"]);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-9-work"]);
    // origin/main is behind the work and ahead of the base: the base would be behind where the plan not done.
    let tip = head(&folder.path);
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "After"]);
    fetched(&folder.path);
    assert_ne!(tip, head(&folder.path));
    let out = said(&folder.path, &["9"]);
    assert!(!out.is_empty());
    says_nothing_of_the_base(&folder.path, "9");
}

// ---- WB-STATUS-531: the plan's line of the long form ----

fn plan_line_of_long_form(folder: &Path, plan: &str) -> String {
    let out = said(folder, &[]);
    out.lines()
        .find(|line| line.starts_with(&format!("\t{}  ", plan)))
        .unwrap_or_else(|| panic!("{} is not listed: {}", plan, out))
        .to_string()
}

#[test]
fn test_WB_STATUS_531_the_plan_s_line_says_behind_n_where_the_base_is_behind() {
    let (folder, _) = behind_by(4);
    let line = plan_line_of_long_form(&folder.path, "5");
    assert!(line.contains("behind 4"), "{}", line);
}

#[test]
fn test_WB_STATUS_531_one_commit_behind_says_behind_1() {
    let (folder, _) = behind_by(1);
    let line = plan_line_of_long_form(&folder.path, "5");
    assert!(line.contains("behind 1"), "{}", line);
}

#[test]
fn test_WB_STATUS_531_the_plan_s_line_says_nothing_of_it_where_the_base_is_up_to_date() {
    let (folder, _) = behind_by(0);
    let line = plan_line_of_long_form(&folder.path, "5");
    assert!(!line.contains("behind"), "{}", line);
}

// ---- WB-STATUS-532: the short forms stay ----

#[test]
fn test_WB_STATUS_532_the_short_forms_say_nothing_more_for_a_plan_that_is_behind() {
    let folder = set_up();
    plan_with_stamps(&folder.path, "5", &["[stamp] coder round 1"]);
    // With no origin/main the line says nothing of the base: it is what the short forms have always said.
    let before: Vec<String> = ["-s", "--porcelain"].iter().map(|flag| said(&folder.path, &[flag])).collect();
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "Upstream"]);
    fetched(&folder.path);
    let after: Vec<String> = ["-s", "--porcelain"].iter().map(|flag| said(&folder.path, &[flag])).collect();
    assert_eq!(before, after);
    for out in &after {
        assert!(out.contains("plan-5-work"), "{}", out);
        assert!(!out.contains("behind"), "{}", out);
    }
    let one = said(&folder.path, &["-s", "5"]);
    assert!(!one.contains("behind"), "{}", one);
    let one = said(&folder.path, &["--porcelain", "5"]);
    assert!(!one.contains("behind"), "{}", one);
}

// ---- WB-STATUS-533, 534: the field of the JSON form ----

#[test]
fn test_WB_STATUS_533_the_field_base_holds_the_whole_hash_the_words_and_the_number() {
    let (folder, base) = behind_by(4);
    let line = json_line(&folder.path, "5");
    let field = line.at("base");
    assert_eq!(field.keys(), ["commit", "from", "behind"], "{:?}", line);
    assert_eq!(field.at("commit").as_str(), Some(base.as_str()));
    assert_eq!(field.at("commit").as_str().map(str::len), Some(40));
    assert_eq!(field.at("from").as_str(), Some("coder round 1"));
    assert_eq!(field.at("behind").as_u64(), Some(4));
}

#[test]
fn test_WB_STATUS_533_behind_is_0_where_the_base_is_up_to_date() {
    let (folder, base) = behind_by(0);
    let line = json_line(&folder.path, "5");
    let field = line.at("base");
    assert_eq!(field.at("commit").as_str(), Some(base.as_str()), "{:?}", line);
    assert_eq!(field.at("from").as_str(), Some("coder round 1"));
    assert_eq!(field.at("behind").as_u64(), Some(0));
}

#[test]
fn test_WB_STATUS_533_the_field_is_written_as_the_requirement_gives_it() {
    let (folder, base) = behind_by(4);
    let out = said(&folder.path, &["--format", "json", "5"]);
    let expected = format!(
        "\"base\":{{\"commit\":\"{}\",\"from\":\"coder round 1\",\"behind\":4}}",
        base
    );
    assert!(out.contains(&expected), "{}", out);
}

#[test]
fn test_WB_STATUS_533_every_plan_of_the_list_holds_the_field_a_plan_that_could_not_be_read_included() {
    let (folder, _) = behind_by(2);
    // A plan whose ref holds an unsigned commit that is no stamp: not read.
    plan_branch(&folder.path, "7");
    unsigned_stamps_on_ref(&folder.path, "7", &["[stamp] coder round 1\ntime: 2000-01-01T00:00:00Z\n"]);
    // The exit status is 1 where a plan could not be read: the lines are on standard output all the same.
    let run = wb(&folder.path, &["status", "--format", "json"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    let lines: Vec<Json> = json::lines(&out)
        .into_iter()
        .filter(|line| line.get("kind").and_then(Json::as_str) == Some("plan"))
        .collect();
    assert_eq!(lines.len(), 2, "{}", out);
    for line in &lines {
        assert!(line.get("base").is_some(), "no base in {:?}", line);
    }
    let seven = lines
        .iter()
        .find(|line| line.get("number").and_then(Json::as_str) == Some("7"))
        .unwrap();
    assert!(seven.at("not_read").as_str().is_some(), "{:?}", seven);
    assert!(seven.at("base").is_null(), "{:?}", seven);
    let five = lines
        .iter()
        .find(|line| line.get("number").and_then(Json::as_str) == Some("5"))
        .unwrap();
    assert_eq!(five.at("base").at("behind").as_u64(), Some(2), "{:?}", five);
}

#[test]
fn test_WB_STATUS_534_the_json_stays_format_1_and_every_field_there_is_stays() {
    let (folder, _) = behind_by(4);
    let line = json_line(&folder.path, "5");
    assert_eq!(line.at("format").as_u64(), Some(1));
    for field in [
        "format",
        "kind",
        "number",
        "name",
        "branch",
        "stage",
        "move",
        "person_move",
        "waits_for",
        "changes",
        "questions",
        "answered",
        "needs_person",
        "review",
        "unpushed",
        "jobs",
        "rounds",
        "running",
        "kept",
        "not_read",
    ] {
        assert!(line.get(field).is_some(), "{} missing in {:?}", field, line);
    }
    let out = said(&folder.path, &["--format", "json"]);
    let first = json::lines(&out).into_iter().next().unwrap();
    assert_eq!(first.at("format").as_u64(), Some(1), "{}", out);
}

#[test]
fn test_WB_STATUS_534_the_fields_are_in_the_order_they_were_and_base_is_the_one_added() {
    let (folder, _) = behind_by(4);
    let line = json_line(&folder.path, "5");
    let keys: Vec<&str> = line.keys().into_iter().filter(|key| *key != "base").collect();
    assert_eq!(
        keys,
        [
            "format",
            "kind",
            "number",
            "name",
            "branch",
            "stage",
            "move",
            "person_move",
            "waits_for",
            "changes",
            "questions",
            "answered",
            "needs_person",
            "review",
            "unpushed",
            "jobs",
            "rounds",
            "running",
            "kept",
            "not_read"
        ]
    );
    assert!(line.get("base").is_some(), "{:?}", line);
}
