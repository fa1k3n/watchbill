//! The words of #362: what `wb` works on is a plan, and its file is `.watchbill/plans/<plan>.yml`. The usage says
//! `<plan>`, the prompts `{plan}` and `--plan`, the stamp `plan:`, and the pattern `branch` takes `{plan}`. A plan
//! under `.watchbill/issues/`, the folder before, is refused by name, and `wb upgrade` names it and moves nothing.
//! Run as a person runs it, in a repository made for the test.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

/// A repository set up by `wb init --yes` and committed, with a git identity and the keys of the test.
fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    signing_as(&folder.path, "accept,start,answer");
    folder
}

/// The file of plan 54, with no requirement.
fn bare() -> String {
    BARE_ISSUE.replace("{issue}", "54")
}

/// Commits the paths given, alone.
fn commit(folder: &Path, paths: &[&str], message: &str) {
    let mut add = vec!["add", "--"];
    add.extend_from_slice(paths);
    git(folder, &add);
    git(folder, &["commit", "-q", "-m", message]);
}

/// Sets the line `branch:` of `watchbill.yml` and commits the file.
fn set_branch(folder: &Path, value: &str) {
    let yml = read(&config(folder));
    let changed: String = yml
        .lines()
        .map(|line| {
            if line.starts_with("branch:") {
                format!("branch: {}\n", value)
            } else {
                format!("{}\n", line)
            }
        })
        .collect();
    fs::write(config(folder), changed).unwrap();
    commit_config(folder);
}

fn both(run: &Output) -> String {
    format!("{}{}", text(&run.stdout), text(&run.stderr))
}

fn package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("share/watchbill")
}

#[test]
fn test_WB_TASK_70_a_plan_is_read_from_watchbill_plans_and_accepted_there() {
    let folder = set_up();
    put(&folder.path, ".watchbill/plans/54.yml", &bare());

    let run = wb(&folder.path, &["accept", "--no-commit", "54"], "");

    assert_eq!(code(&run), Some(0), "{}", both(&run));
    assert!(folder.path.join(".watchbill/plans/54.accepted").is_file());
    assert!(!folder.path.join(".watchbill/issues").exists());
    commit(
        &folder.path,
        &[".watchbill/plans/54.yml", ".watchbill/plans/54.accepted"],
        "The plan of 54 and its acceptance",
    );
    let parts = wb(
        &folder.path,
        &["prompt", "coder", "54", "--branch", "plan-54", "--parts"],
        "",
    );
    assert_eq!(code(&parts), Some(0), "{}", both(&parts));
    let line = format!(
        "{}  .watchbill/plans/54.yml",
        watchbill::manifest::hash_bytes(bare().as_bytes())
    );
    assert!(
        text(&parts.stdout).lines().any(|held| held == line),
        "{}",
        text(&parts.stdout)
    );
}

#[test]
fn test_WB_TASK_71_a_plan_under_watchbill_issues_is_refused_by_name_with_the_git_mv_that_moves_it() {
    let folder = set_up();
    put(&folder.path, ".watchbill/issues/54.yml", &bare());
    let mv = "git mv .watchbill/issues/54.yml .watchbill/plans/54.yml";

    let run = wb(&folder.path, &["accept", "--no-commit", "54"], "");

    assert_eq!(code(&run), Some(1), "{}", both(&run));
    assert!(
        text(&run.stderr).contains(".watchbill/issues/54.yml"),
        "{}",
        text(&run.stderr)
    );
    assert!(text(&run.stderr).contains(mv), "{}", text(&run.stderr));
    assert!(!folder.path.join(".watchbill/issues/54.accepted").exists());
    assert!(!folder.path.join(".watchbill/plans").exists());

    // A prompt of the plan is refused the same way, with its file committed where it was.
    commit(
        &folder.path,
        &[".watchbill/issues/54.yml"],
        "The plan of 54 in the old folder",
    );
    let prompt = wb(&folder.path, &["prompt", "coder", "54", "--branch", "plan-54"], "");
    assert_eq!(code(&prompt), Some(1), "{}", both(&prompt));
    assert!(text(&prompt.stdout).is_empty(), "{}", text(&prompt.stdout));
    assert!(text(&prompt.stderr).contains(mv), "{}", text(&prompt.stderr));
}

#[test]
fn test_WB_TASK_72_a_stamp_names_its_plan_on_the_line_plan() {
    let folder = set_up();
    commit_config(&folder.path);

    let run = wb(
        &folder.path,
        &["prompt", "coder", "54", "--branch", "plan-54", "--stamp"],
        "",
    );

    assert_eq!(code(&run), Some(0), "{}", both(&run));
    let stamp = text(&run.stdout);
    assert!(stamp.lines().any(|line| line == "plan: 54"), "{}", stamp);
    assert!(!stamp.lines().any(|line| line.starts_with("issue:")), "{}", stamp);
}

#[test]
fn test_WB_TASK_73_a_stamp_written_with_issue_is_still_read_as_its_plan() {
    let folder = set_up();
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]).unwrap();
    let old = format!(
        "[stamp] tester round 1\nissue: 54\njob: none\nbase: {}\ntime: 2026-11-20T10:00:00Z\n",
        head
    );
    let new = format!(
        "[stamp] coder round 1\nplan: 54\njob: none\nbase: {}\ntime: 2026-11-21T10:00:00Z\n",
        head
    );
    stamps_on_ref_as_given(&folder.path, "54", &[&old, &new]);
    let first = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/54^"]).unwrap();
    let second = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/54"]).unwrap();

    let run = wb(&folder.path, &["log", "54"], "");

    assert_eq!(code(&run), Some(0), "{}", both(&run));
    let out = text(&run.stdout);
    for commit in [&first, &second] {
        assert!(
            out.lines().any(|line| line == format!("stamp {}", commit)),
            "{} is not an entry: {}",
            commit,
            both(&run)
        );
    }
}

#[test]
fn test_WB_PROMPT_87_no_role_file_and_no_usage_holds_issue_in_braces_for_the_plan() {
    let roles = package().join("revision/roles");
    for entry in fs::read_dir(&roles).unwrap() {
        let path = entry.unwrap().path();
        let held = read(&path);
        assert!(!held.contains("{issue}"), "{} holds {{issue}}", path.display());
    }
    assert!(!watchbill::USAGE.contains("{issue}"));
    assert!(!watchbill::USAGE.contains("--issue "));
}

#[test]
fn test_WB_PROMPT_88_placeholders_md_lists_plan() {
    let list = read(&package().join("revision/roles/placeholders.md"));
    assert!(list.lines().any(|line| line.starts_with("- `{plan}`: ")), "{}", list);
    assert!(!list.lines().any(|line| line.starts_with("- `{issue}`: ")), "{}", list);
}

#[test]
fn test_WB_PROMPT_89_wb_prompt_takes_plan_and_ends_with_2_given_issue() {
    let folder = set_up();
    commit_config(&folder.path);

    let run = wb(
        &folder.path,
        &["prompt", "tester", "--plan", "54", "--branch", "plan-54"],
        "",
    );
    assert_eq!(code(&run), Some(0), "{}", both(&run));
    assert!(text(&run.stdout).contains("54"), "{}", text(&run.stdout));

    let run = wb(
        &folder.path,
        &["prompt", "tester", "--issue", "54", "--branch", "plan-54"],
        "",
    );
    assert_eq!(code(&run), Some(2), "{}", both(&run));
    assert!(text(&run.stdout).is_empty(), "{}", text(&run.stdout));
    assert!(
        text(&run.stderr).contains("'--issue' is not known"),
        "{}",
        text(&run.stderr)
    );
    assert!(text(&run.stderr).contains("usage:"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_CONF_37_the_pattern_branch_with_plan_names_the_branch_of_the_plan() {
    let folder = set_up();
    set_branch(&folder.path, "'plan-{plan}'");
    git(&folder.path, &["branch", "plan-54-the-words"]);

    let run = wb(&folder.path, &["prompt", "coder", "54", "--stamp"], "");

    assert_eq!(code(&run), Some(0), "{}", both(&run));
    assert!(
        text(&run.stdout)
            .lines()
            .any(|line| line == "branch: plan-54-the-words"),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_CONF_38_wb_init_writes_the_pattern_branch_as_plan_plan() {
    let folder = repository(None);

    let run = wb(&folder.path, &["init", "--yes"], "");

    assert_eq!(code(&run), Some(0), "{}", both(&run));
    let yml = read(&config(&folder.path));
    assert!(yml.lines().any(|line| line == "branch: 'plan-{plan}'"), "{}", yml);
    assert!(!yml.contains("{issue}-") && !yml.contains("issue-{"), "{}", yml);
}

#[test]
fn test_WB_CONF_39_the_pattern_branch_holding_issue_is_refused_by_name() {
    let folder = set_up();
    set_branch(&folder.path, "'issue-{issue}'");
    git(&folder.path, &["branch", "issue-54"]);

    let run = wb(&folder.path, &["prompt", "coder", "54"], "");

    assert_eq!(code(&run), Some(1), "{}", both(&run));
    assert!(text(&run.stdout).is_empty(), "{}", text(&run.stdout));
    let err = text(&run.stderr);
    assert!(err.contains("`branch`") || err.contains("branch:"), "{}", err);
    assert!(err.contains("`{issue}`"), "{}", err);
    assert!(err.contains("`{plan}`"), "{}", err);
}

#[test]
fn test_WB_UPGRADE_14_wb_upgrade_names_each_file_under_watchbill_issues_and_moves_none() {
    let folder = set_up();
    put(&folder.path, ".watchbill/issues/54.yml", &bare());
    put(&folder.path, ".watchbill/issues/54.accepted", "sha256: 0\n");
    commit(
        &folder.path,
        &[".watchbill/issues/54.yml", ".watchbill/issues/54.accepted"],
        "Plans in the old folder",
    );

    for args in [&["upgrade", "--dry-run"][..], &["upgrade"][..]] {
        let run = wb(&folder.path, args, "");

        let said = both(&run);
        for path in [".watchbill/issues/54.yml", ".watchbill/issues/54.accepted"] {
            assert!(said.contains(path), "{:?} does not name {}: {}", args, path, said);
            assert!(folder.path.join(path).is_file(), "{} was moved", path);
        }
        assert!(said.contains("git mv"), "{}", said);
        assert!(!folder.path.join(".watchbill/plans").exists());
    }
}

#[test]
fn test_WB_CONF_39_wb_status_refuses_the_pattern_branch_holding_issue_with_1_and_a_limit() {
    let folder = set_up();
    set_branch(&folder.path, "'issue-{issue}'");

    for args in [&["status"][..], &["status", "54"][..]] {
        let run = wb(&folder.path, args, "");

        assert_eq!(code(&run), Some(1), "{:?}: {}", args, both(&run));
        assert!(text(&run.stdout).is_empty(), "{:?}: {}", args, text(&run.stdout));
        let err = text(&run.stderr);
        assert!(err.starts_with("wb status: limit: "), "{:?}: {}", args, err);
        assert!(
            err.contains("`{issue}`") && err.contains("`{plan}`"),
            "{:?}: {}",
            args,
            err
        );
    }
}

#[test]
fn test_WB_UPGRADE_14_a_name_that_is_not_plain_is_shown_escaped_and_given_no_ready_command() {
    let folder = set_up();
    let odd = [
        ".watchbill/issues/a b;echo hi.yml",
        ".watchbill/issues/x\u{1b}[31m.yml",
        ".watchbill/issues/c\nd.yml",
    ];
    put(&folder.path, ".watchbill/issues/54.yml", &bare());
    for path in odd {
        put(&folder.path, path, "issue: x\n");
    }
    let mut paths = vec![".watchbill/issues/54.yml"];
    paths.extend(odd);
    commit(&folder.path, &paths, "Plans in the old folder, some with odd names");

    let run = wb(&folder.path, &["upgrade", "--dry-run"], "");

    let err = text(&run.stderr);
    assert!(!err.contains('\u{1b}'), "{:?}", err);
    assert!(!err.contains("echo hi.yml .watchbill/plans"), "{}", err);
    assert!(!err.contains("git mv .watchbill/issues/a b"), "{}", err);
    assert!(err.contains("a b;echo hi.yml"), "{}", err);
    assert!(err.contains("x\\u{1b}[31m.yml"), "{}", err);
    assert!(err.contains("c\\nd.yml"), "{}", err);
    assert!(
        err.contains("`mkdir -p .watchbill/plans && git mv .watchbill/issues/54.yml .watchbill/plans/54.yml`"),
        "{}",
        err
    );
    assert!(err.lines().all(|line| line.starts_with("wb upgrade: ")), "{}", err);
    assert_eq!(
        err.lines().filter(|line| line.contains(".watchbill/issues/")).count(),
        4,
        "{}",
        err
    );
}

#[test]
fn test_WB_CMD_89_the_usage_of_every_command_says_plan_and_never_issue() {
    let folder = folder();
    let help = wb(&folder.path, &["--help"], "");
    assert_eq!(code(&help), Some(0), "{}", both(&help));
    assert!(!both(&help).contains("<issue>"), "{}", both(&help));
    for command in [
        "accept", "start", "status", "view", "log", "answer", "checkout", "prompt",
    ] {
        let usage = text(&wb(&folder.path, &["help", command], "").stdout);
        let line = usage
            .lines()
            .find(|line| line.starts_with(&format!("  wb {} ", command)))
            .unwrap_or_else(|| panic!("no usage of {}: {}", command, usage));
        assert!(line.contains("<plan>"), "{}", line);
    }
    for command in watchbill::layout::COMMANDS.iter().map(|command| command.name) {
        let run = wb(&folder.path, &["help", command], "");
        assert!(!both(&run).contains("<issue>"), "wb help {}: {}", command, both(&run));
    }
}
