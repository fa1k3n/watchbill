//! A job is done (#282): `wb accept <name>` accepts the work and leaves a record beside the acceptance of the issue's
//! file; a merged job, or one whose work is accepted, is done: `wb status` does not list it, `wb status <name>` says
//! so, `wb revert` ends with 1, and `wb clean` removes the views of it that hold only what is in the default branch.
//!
//! Run as a person runs `wb`, in a repository made for the test. The patterns of `watchbill.yml` are small commands
//! that read files of a folder `.tracker/`: stand-ins, never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PATTERNS: &str = "issue_comments: \"cat .tracker/{issue}.comments\"
issue_comment: \"tee -a .tracker/{issue}.bodies | head -n 1 >> .tracker/{issue}.comments\"
";

const RECORD: &str = ".watchbill/plans/54.finished";

fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(PATTERNS.as_bytes()).unwrap();
    put(&folder.path, "src/brake.c", "int brake(void) { return 1; }\n");
    put(&folder.path, ".git/info/exclude", ".tracker/\n");
    git(&folder.path, &["add", "--", ".gitignore", ".watchbill", "src/brake.c"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    git(&folder.path, &["branch", "-M", "main"]);
    // An acceptance and a stamp count only against `.watchbill/signers` of `main` (#323).
    signing(&folder.path);
    folder
}

fn git_text(folder: &Path, args: &[&str]) -> String {
    let run = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(env())
        .stderr(Stdio::null())
        .output()
        .expect("git could not be started");
    text(&run.stdout)
}

fn comments(folder: &Path, issue: &str, lines: &[&str]) {
    let all: String = lines.iter().map(|line| format!("{}\n", line)).collect();
    put(folder, &format!(".tracker/{}.comments", issue), &all);
    // Since #236 the stamps and the markers are commits on the plan's ref, and `wb` reads no `[stamp]` comment.
    stamps_from_lines(folder, issue, lines, &[]);
}

fn default_branch(_folder: &Path) -> String {
    "main".to_string()
}

fn head(folder: &Path) -> String {
    git_text(folder, &["rev-parse", "HEAD"]).trim().to_string()
}

/// The record of the newest acceptance of the work of 54 on its plan's ref (#404): what follows the header of its
/// `[finished] 54` commit. None where there is none.
fn record(folder: &Path) -> Option<String> {
    let listed = git_text(folder, &["log", "--format=%H %s", "refs/watchbill/plans/54"]);
    let commit = listed
        .lines()
        .find(|line| {
            line.split_once(' ')
                .is_some_and(|(_, first)| first.starts_with("[finished] 54"))
        })?
        .split_once(' ')?
        .0
        .to_string();
    let message = git_text(folder, &["log", "-1", "--format=%B", &commit]);
    message
        .split_once("\n\n")
        .map(|(_, body)| body.trim_end_matches('\n').to_string() + "\n")
}

/// Job 54: the plan's file on its plan's ref (#404), accepted, and on its branch a commit of work. The checkout stays
/// there.
fn job(folder: &Path, stamps: &[&str]) {
    git(folder, &["checkout", "-q", "-b", "plan-54-work"]);
    file_on_ref(folder, "54", &BARE_ISSUE.replace("{issue}", "54"));
    let run = wb(folder, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let base = head(folder);
    put(folder, "src/work.c", "int work;\n");
    git(folder, &["add", "--", "src/work.c"]);
    git(folder, &["commit", "-q", "-m", "The work"]);
    // Each stamp names the commit its session started from, as `wb` writes it: since #404 the branch holds no commit
    // of the plan's file, and the work is told from that base (`wb status`, a merged job).
    let all: String = stamps.iter().map(|line| format!("{}\n", line)).collect();
    put(folder, ".tracker/54.comments", &all);
    let bodies: Vec<String> = stamps
        .iter()
        .map(|line| format!("{}\nbase: {}\ntime: 2000-01-01T00:00:00Z\n", line, base))
        .collect();
    let bodies: Vec<&str> = bodies.iter().map(String::as_str).collect();
    stamps_from_lines(folder, "54", stamps, &bodies);
}

const BUILT: [&str; 2] = ["[stamp] tester round 1", "[stamp] coder round 1"];

/// The end of the newest stamp on the plan's ref of 54, as `wb start` writes it since #366, on the branch checked out
/// at its head: the stamp's hash, by which `wb checkout` names the session.
fn ended(folder: &Path) -> String {
    // The newest stamp, not the ref's tip: since #404 the plan's file and the work's end are commits there too.
    let stamp = git_text(
        folder,
        &[
            "log",
            "-1",
            "--format=%H",
            "--grep=^\\[stamp\\] ",
            "refs/watchbill/plans/54",
        ],
    )
    .trim()
    .to_string();
    let branch = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    let head = git_text(folder, &["rev-parse", "HEAD"]).trim().to_string();
    stamps_on_ref(
        folder,
        "54",
        &[&format!("[end] {}\nbranch: {}\nhead: {}\n", stamp, branch, head)],
    );
    stamp
}

/// The newest stamp on the plan's ref of 54.
fn newest_stamp(folder: &Path) -> String {
    // Since #404 the plan's file and the work's end are commits on the ref too, after the stamps.
    git_text(
        folder,
        &[
            "log",
            "-1",
            "--format=%H",
            "--grep=^\\[stamp\\] ",
            "refs/watchbill/plans/54",
        ],
    )
    .trim()
    .to_string()
}

fn done_job() -> Folder {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    folder
}

fn out_of(run: &Output) -> String {
    text(&run.stdout)
}

fn err_of(run: &Output) -> String {
    text(&run.stderr)
}

/// The paths and refs that a command that only reads must leave as they were.
fn snapshot(folder: &Path) -> (String, String, String) {
    (
        git_text(folder, &["for-each-ref"]),
        git_text(folder, &["status", "--porcelain", "--ignored"]),
        git_text(folder, &["log", "--all", "--format=%H"]),
    )
}

// ---- wb accept accepts the work ----

#[test]
fn test_WB_TASK_43_accept_says_first_that_it_accepts_the_work_and_which_roles_did_not_run_then_commits_the_record_alone(
) {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let before = head(&folder.path);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    let out = out_of(&run);
    assert_eq!(
        out.lines().next().unwrap(),
        format!(
            "wb accept: accepting the work {} (not run: reviewer, fixer)",
            &before[..12]
        ),
        "{}",
        out
    );
    assert!(
        out.find("accepting the work").unwrap() < out.find("will write").unwrap(),
        "{}",
        out
    );
    // The record is a commit on the plan's ref (#404), its tree its parent's; nothing is committed on the branch.
    assert!(record(&folder.path).is_some());
    assert_eq!(head(&folder.path), before);
    assert_eq!(
        git_text(
            &folder.path,
            &[
                "diff-tree",
                "--no-commit-id",
                "--name-only",
                "-r",
                "refs/watchbill/plans/54"
            ]
        ),
        ""
    );
    assert!(!folder.path.join(RECORD).exists());
    assert!(git_text(&folder.path, &["status", "--porcelain"]).is_empty());
}

#[test]
fn test_WB_TASK_43_with_every_role_run_the_words_name_no_role_left_out() {
    let folder = set_up();
    job(
        &folder.path,
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
        ],
    );
    let before = head(&folder.path);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert_eq!(
        out_of(&run).lines().next().unwrap(),
        format!("wb accept: accepting the work {}", &before[..12])
    );
    assert!(!record(&folder.path).unwrap().contains("not run"));
}

#[test]
fn test_WB_TASK_44_the_record_binds_the_head_commit_and_says_who_when_and_what_did_not_run() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let before = head(&folder.path);
    assert_eq!(code(&wb(&folder.path, &["accept", "54"], "")), Some(0));
    let record = record(&folder.path).unwrap();
    let lines: Vec<&str> = record.lines().collect();
    assert_eq!(lines.len(), 4, "{}", record);
    assert_eq!(lines[0], format!("commit: {}", before));
    assert_eq!(lines[1], "by: Ada Lovelace <ada@example.org>");
    assert!(
        lines[2].starts_with("time: 20") && lines[2].ends_with('Z'),
        "{}",
        record
    );
    assert_eq!(lines[3], "not run: reviewer, fixer");
}

#[test]
fn test_WB_TASK_45_before_any_role_committed_it_ends_with_1_and_writes_nothing() {
    let folder = set_up();
    job(&folder.path, &[]);
    let before = snapshot(&folder.path);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(
        err_of(&run).contains("limit:") && err_of(&run).contains("no role"),
        "{}",
        err_of(&run)
    );
    assert!(record(&folder.path).is_none());
    assert_eq!(snapshot(&folder.path), before);
    // A review alone is not a commit of work.
    comments(&folder.path, "54", &["[stamp] reviewer round 1"]);
    assert_eq!(code(&wb(&folder.path, &["accept", "54"], "")), Some(1));
}

#[test]
fn test_WB_TASK_46_with_an_open_question_it_ends_with_1_naming_it() {
    let folder = set_up();
    job(&folder.path, &[BUILT[0], BUILT[1]]);
    // The plan's ref holds stamps (#333), so the question is a commit on it.
    stamps_on_ref(&folder.path, "54", &["[questions] 54.coder q1\n\nq1: Which unit?\n"]);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(err_of(&run).contains("q1"), "{}", err_of(&run));
    assert!(record(&folder.path).is_none());
}

/// A view of the repository kept for a session with a path left uncommitted, in the state folder given.
fn keep_view(repo: &Path, state: &Path, session: &str, issue: &str) -> PathBuf {
    let root = fs::canonicalize(repo).unwrap();
    let below = state.join("watchbill").join("views");
    let made = watchbill::view::make(root.to_str().unwrap(), &["src/brake.c".to_string()], &below, session).unwrap();
    put(&made.folder, "left.txt", "left\n");
    let folder = state.join("watchbill").join("sessions").join(session);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("stamp"), format!("[stamp] coder round 1 {}\n", issue)).unwrap();
    fs::write(folder.join("outcome"), "outcome: ended\nstatus: 0\nseconds: 5\n").unwrap();
    fs::write(
        folder.join("folder"),
        format!(
            "folder: {}\nbase: {}\nhead: {}\nbranch: {}\nissue: {}\n",
            made.folder.display(),
            made.base,
            made.head,
            made.branch,
            issue
        ),
    )
    .unwrap();
    made.folder
}

fn wb_state(folder: &Path, state: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", state)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn test_WB_TASK_47_with_a_view_kept_that_holds_work_it_ends_with_1_naming_the_view() {
    let folder = set_up();
    let state = folder_named("state");
    let view = keep_view(&folder.path, &state.path, "2026-11-22T100000Z-coder-54", "54");
    job(&folder.path, &BUILT);
    let run = wb_state(&folder.path, &state.path, &["accept", "54"]);
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(err_of(&run).contains(&view.display().to_string()), "{}", err_of(&run));
    assert!(record(&folder.path).is_none());
}

#[test]
fn test_WB_TASK_48_a_change_that_touches_classed_code_ends_with_1_naming_the_verifier_required() {
    let folder = set_up();
    let file = fs::read_to_string(config(&folder.path))
        .unwrap()
        .replace("classed: []", "classed: [src]");
    assert!(file.contains("classed: [src]"));
    fs::write(config(&folder.path), file).unwrap();
    commit_config(&folder.path);
    job(&folder.path, &BUILT);
    let before = snapshot(&folder.path);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    let err = err_of(&run);
    assert!(
        err.contains("limit:") && err.contains("src/work.c") && err.contains("a person as verifier"),
        "{}",
        err
    );
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_TASK_49_off_the_branch_of_the_issue_or_with_no_issue_comments_it_ends_with_1_and_writes_nothing() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let main = default_branch(&folder.path);
    // Changed by #299: off the plan's branch the work is accepted as that branch has it, and the checkout plays no part
    // (WB-BUILD-186). What is left of this half is the other point of the row: on the plan's branch, a checkout that
    // differs from HEAD.
    put(&folder.path, "src/work.c", "int work = 2;\n");
    let before = snapshot(&folder.path);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(err_of(&run).contains("limit:"), "{}", err_of(&run));
    assert!(record(&folder.path).is_none());
    assert_eq!(snapshot(&folder.path), before);
    git(&folder.path, &["checkout", "-q", "--", "src/work.c"]);
    git(&folder.path, &["checkout", "-q", &main]);

    let bare = repository(None);
    git(&bare.path, &["config", "user.name", "Ada Lovelace"]);
    git(&bare.path, &["config", "user.email", "ada@example.org"]);
    git(&bare.path, &["config", "commit.gpgsign", "false"]);
    assert_eq!(code(&wb(&bare.path, &["init", "--yes"], "")), Some(0));
    put(&bare.path, "src/brake.c", "int brake(void) { return 1; }\n");
    git(&bare.path, &["add", "--", ".gitignore", ".watchbill", "src/brake.c"]);
    git(&bare.path, &["commit", "-q", "-m", "Set up"]);
    git(&bare.path, &["branch", "-M", "main"]);
    // An acceptance is refused without `.watchbill/signers` on `main` (#323).
    signing(&bare.path);
    // A job whose ref holds a stamp needs no `issue_comments` (#333, WB-ANSWER-50): this one has none, so its questions
    // are the tracker's, which cannot be read.
    job(&bare.path, &[]);
    let run = wb(&bare.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(err_of(&run).contains("issue_comments"), "{}", err_of(&run));
    assert!(record(&bare.path).is_none());
}

// ---- #299: the work is accepted whatever branch is checked out ----

/// What the checkout holds: the branch checked out, `HEAD`, the index and the working tree, ignored files too.
fn checkout_of(folder: &Path) -> (String, String, String, String) {
    (
        git_text(folder, &["symbolic-ref", "HEAD"]),
        git_text(folder, &["rev-parse", "HEAD"]),
        git_text(folder, &["diff", "--cached", "--binary"]),
        git_text(
            folder,
            &["status", "--porcelain=v1", "--ignored", "--untracked-files=all"],
        ),
    )
}

#[test]
fn test_WB_BUILD_186_with_main_checked_out_the_work_of_the_plan_s_branch_is_accepted_and_head_the_index_and_the_tree_are_as_before(
) {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let tip = head(&folder.path);
    git(&folder.path, &["checkout", "-q", "main"]);
    // main moves on with a commit of its own, and holds a local change, staged and not: none of it is the plan's work.
    put(&folder.path, "docs/note.txt", "a note\n");
    git(&folder.path, &["add", "--", "docs/note.txt"]);
    git(&folder.path, &["commit", "-q", "-m", "A note on main"]);
    put(&folder.path, "src/brake.c", "int brake(void) { return 5; }\n");
    put(&folder.path, "src/staged.c", "int staged;\n");
    git(&folder.path, &["add", "--", "src/staged.c"]);
    let checkout = checkout_of(&folder.path);
    let branches = git_text(&folder.path, &["for-each-ref", "refs/heads"]);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}{}", out_of(&run), err_of(&run));
    let record = record(&folder.path).unwrap_or_else(|| panic!("no record: {}", err_of(&run)));
    assert_eq!(
        record.lines().next(),
        Some(format!("commit: {}", tip).as_str()),
        "{}",
        record
    );
    assert_eq!(checkout_of(&folder.path), checkout);
    assert_eq!(git_text(&folder.path, &["for-each-ref", "refs/heads"]), branches);
    assert!(
        out_of(&run).contains("plan-54-work"),
        "the branch whose work is accepted is said: {}",
        out_of(&run)
    );
}

#[test]
fn test_WB_BUILD_188_with_the_plan_s_branch_checked_out_a_local_change_stops_the_acceptance_naming_the_paths_and_nothing_is_written(
) {
    let folder = set_up();
    job(&folder.path, &BUILT);
    put(&folder.path, "src/work.c", "int work = 2;\n");
    put(&folder.path, "src/brake.c", "int brake(void) { return 6; }\n");
    git(&folder.path, &["add", "--", "src/brake.c"]);
    let before = snapshot(&folder.path);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    let err = err_of(&run);
    assert!(err.contains("limit:"), "{}", err);
    for path in ["src/work.c", "src/brake.c"] {
        assert!(err.contains(path), "{} is not named: {}", path, err);
    }
    assert!(record(&folder.path).is_none());
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_BUILD_188_with_the_plan_s_branch_checked_out_in_another_worktree_a_local_change_there_stops_the_acceptance_naming_the_paths(
) {
    // The review of #602: the check of local changes applies to a worktree that has the plan's branch checked out, as
    // the take-back counts it, and not only to the checkout `wb` runs in.
    let folder = set_up();
    job(&folder.path, &BUILT);
    git(&folder.path, &["checkout", "-q", "main"]);
    let other = folder_named("worktree");
    let tree = other.path.join("tree");
    git(
        &folder.path,
        &["worktree", "add", "-q", tree.to_str().unwrap(), "plan-54-work"],
    );
    put(&tree, "src/work.c", "int work = 2;\n");
    put(&tree, "src/brake.c", "int brake(void) { return 6; }\n");
    git(&tree, &["add", "--", "src/brake.c"]);
    let before = snapshot(&folder.path);
    let there = snapshot(&tree);

    for words in [&["accept", "54", "--no-commit"][..], &["accept", "54"][..]] {
        let run = wb(&folder.path, words, "");

        assert_eq!(code(&run), Some(1), "{:?}: {}", words, out_of(&run));
        let err = err_of(&run);
        assert!(err.contains("limit:"), "{:?}: {}", words, err);
        for path in ["src/work.c", "src/brake.c"] {
            assert!(err.contains(path), "{:?}: {} is not named: {}", words, path, err);
        }
        assert!(record(&folder.path).is_none());
        assert_eq!(snapshot(&folder.path), before);
        assert_eq!(snapshot(&tree), there);
    }
    git(&folder.path, &["worktree", "remove", "--force", tree.to_str().unwrap()]);
}

#[test]
fn test_WB_BUILD_186_a_plan_s_branch_only_at_origin_is_not_accepted_as_a_local_branch() {
    // The review of #602: `wb start` refuses where no local branch is the plan's, and the acceptance of the work does
    // the same: the head of `origin`'s branch is never accepted under the local name.
    let folder = set_up();
    job(&folder.path, &BUILT);
    at_origin(&folder.path);
    git(&folder.path, &["checkout", "-q", "main"]);
    git(&folder.path, &["branch", "-q", "-D", "plan-54-work"]);
    let before = snapshot(&folder.path);

    for words in [&["accept", "54", "--no-commit"][..], &["accept", "54"][..]] {
        let run = wb(&folder.path, words, "");

        assert_eq!(code(&run), Some(1), "{:?}: {}", words, out_of(&run));
        let err = err_of(&run);
        assert!(
            err.lines()
                .any(|line| line.contains("limit:") && line.contains("local branch") && line.contains("plan-54-work")),
            "{:?}: {}",
            words,
            err
        );
        assert!(
            !out_of(&run).contains("the work is the head of the branch"),
            "{:?}: {}",
            words,
            out_of(&run)
        );
        assert!(record(&folder.path).is_none());
        assert_eq!(snapshot(&folder.path), before);
    }
}

#[test]
fn test_WB_TASK_50_a_record_that_is_there_is_never_written_over() {
    let folder = done_job();
    let held = record(&folder.path).unwrap();
    let commits = git_text(&folder.path, &["rev-list", "--count", "HEAD"]);
    let tip = newest_stamp(&folder.path);
    let run = wb(&folder.path, &["accept", "54"], "");
    // An acceptance of the work that holds is not made again (#404): the record is a commit on the plan's ref.
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(err_of(&run).contains("accepted already"), "{}", err_of(&run));
    assert_eq!(record(&folder.path).unwrap(), held);
    assert_eq!(newest_stamp(&folder.path), tip);
    assert_eq!(git_text(&folder.path, &["rev-list", "--count", "HEAD"]), commits);
}

#[test]
fn test_WB_TASK_51_no_commit_writes_no_record_pushes_nothing_says_what_it_would_write_and_the_plan_is_not_done() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let before = head(&folder.path);
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/54"]);
    let run = wb(&folder.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    // No record is written: the plan's ref, the branch and the tags are as they were (#404, the review of #548).
    assert!(record(&folder.path).is_none());
    assert_eq!(head(&folder.path), before);
    assert_eq!(git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/54"]), tip);
    assert_eq!(
        git_text(&folder.path, &["for-each-ref", "refs/tags/watchbill/finished/"]),
        ""
    );
    // What it would write is said.
    assert!(
        out_of(&run).contains(&format!("commit: {}\n", before)),
        "{}",
        out_of(&run)
    );
    // Not written, so not an acceptance yet: the job is still in the list.
    assert!(out_of(&wb(&folder.path, &["status"], "")).contains("54"));
}

#[test]
fn test_WB_TASK_52_a_commit_after_the_record_voids_it() {
    let folder = done_job();
    assert_eq!(out_of(&wb(&folder.path, &["status"], "")), "");
    put(&folder.path, "src/more.c", "int more;\n");
    git(&folder.path, &["add", "--", "src/more.c"]);
    git(&folder.path, &["commit", "-q", "-m", "More"]);
    let list = out_of(&wb(&folder.path, &["status"], ""));
    assert!(
        list.starts_with("Plans in the flow:\n\t54  plan-54-work  built") && list.lines().count() == 2,
        "{}",
        list
    );
    let one = out_of(&wb(&folder.path, &["status", "54"], ""));
    assert!(one.starts_with("Plans in the flow:\n"), "{}", one);
    assert!(!one.contains("accepted: the work"), "{}", one);
    // It can be accepted again (#404): the void record stays on the plan's ref, and a new one names the new head.
    let void = record(&folder.path).unwrap();
    assert_eq!(code(&wb(&folder.path, &["accept", "54"], "")), Some(0));
    let new = record(&folder.path).unwrap();
    assert_ne!(new, void);
    assert!(new.starts_with(&format!("commit: {}\n", head(&folder.path))), "{}", new);
    let firsts = git_text(&folder.path, &["log", "--format=%s", "refs/watchbill/plans/54"]);
    assert_eq!(
        firsts
            .lines()
            .filter(|first| first.starts_with("[finished] 54"))
            .count(),
        2,
        "{}",
        firsts
    );
}

#[test]
fn test_WB_TASK_76_wb_accept_of_a_file_not_accepted_with_no_plan_accepts_the_file_first_and_writes_no_record() {
    let folder = set_up();
    git(&folder.path, &["checkout", "-q", "-b", "plan-54-work"]);
    file_on_ref(&folder.path, "54", &BARE_ISSUE.replace("{issue}", "54"));
    // Since #365 `wb accept` accepts what waits: here the plan's file, as `wb plan accept` did, and says so first.
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(
        out_of(&run).starts_with("wb accept: accepting the plan's file of 54.\n"),
        "{}",
        out_of(&run)
    );
    assert!(
        out_of(&run).contains("will make the signed tag refs/tags/watchbill/accept/54/"),
        "{}",
        out_of(&run)
    );
    assert_eq!(
        git_text(
            &folder.path,
            &["for-each-ref", "--format=%(refname)", "refs/tags/watchbill/accept/54/"]
        )
        .lines()
        .count(),
        1
    );
    assert!(!folder.path.join(".watchbill/plans/54.accepted").exists());
    assert!(record(&folder.path).is_none());
}

#[test]
fn test_WB_TASK_54_checkout_of_a_done_job_ends_with_1_and_posts_nothing() {
    let folder = done_job();
    let stamp = newest_stamp(&folder.path);
    let run = wb(&folder.path, &["checkout", "54", &stamp], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(
        err_of(&run).contains("limit:") && err_of(&run).contains("done"),
        "{}",
        err_of(&run)
    );
    assert!(!folder.path.join(".tracker/54.bodies").exists());
}

#[test]
fn test_WB_REVERT_22_checkout_of_a_plan_whose_work_is_accepted_ends_with_1_and_writes_nothing() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let stamp = ended(&folder.path);
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    let before = git_text(&folder.path, &["for-each-ref"]);
    let run = wb(&folder.path, &["checkout", "54", &stamp], "");
    assert_eq!(code(&run), Some(1), "{}", err_of(&run));
    assert!(err_of(&run).contains("accepted"), "{}", err_of(&run));
    assert_eq!(git_text(&folder.path, &["for-each-ref"]), before);
}

#[test]
fn test_WB_TASK_54_checkout_of_a_merged_job_ends_with_1_too() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let stamp = ended(&folder.path);
    let main = default_branch(&folder.path);
    git(&folder.path, &["checkout", "-q", &main]);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-54-work"]);
    let run = wb(&folder.path, &["checkout", "54", &stamp], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(err_of(&run).contains("merged"), "{}", err_of(&run));
    assert!(!folder.path.join(".tracker/54.bodies").exists());
}

// ---- wb status ----

#[test]
fn test_WB_STATUS_89_a_merged_job_is_not_listed_and_wb_status_of_it_says_done_and_merged() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let main = default_branch(&folder.path);
    git(&folder.path, &["checkout", "-q", &main]);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-54-work"]);
    assert_eq!(out_of(&wb(&folder.path, &["status"], "")), "");
    let run = wb(&folder.path, &["status", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    let out = out_of(&run);
    assert!(out.starts_with("Done:\n\t54\n"), "{}", out);
    assert!(out.contains(&format!("merged: into {}", main)), "{}", out);
}

#[test]
fn test_WB_STATUS_118_a_job_that_is_done_waits_for_no_one() {
    let folder = done_job();
    stamps_on_ref(
        &folder.path,
        "54",
        &["[needs_person] 54.coder\n\nThe part is not there.\n"],
    );

    let out = out_of(&wb(&folder.path, &["status", "54"], ""));

    assert!(out.starts_with("Done:\n\t54"), "{}", out);
    assert!(
        !out.contains("waits for: person") && !out.contains("needs a person"),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_90_a_squash_merged_job_is_done_too() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let main = default_branch(&folder.path);
    git(&folder.path, &["checkout", "-q", &main]);
    git(&folder.path, &["merge", "-q", "--squash", "plan-54-work"]);
    git(&folder.path, &["commit", "-q", "-m", "Squashed"]);
    assert_eq!(out_of(&wb(&folder.path, &["status"], "")), "");
    assert!(out_of(&wb(&folder.path, &["status", "54"], "")).starts_with("Done:\n\t54\n"));
}

#[test]
fn test_WB_STATUS_91_a_job_whose_work_is_accepted_is_not_listed_and_wb_status_of_it_says_done() {
    let folder = done_job();
    assert_eq!(out_of(&wb(&folder.path, &["status"], "")), "");
    let out = out_of(&wb(&folder.path, &["status", "54"], ""));
    assert!(out.starts_with("Done:\n\t54  plan-54-work"), "{}", out);
    assert!(!out.contains("merged:"), "{}", out);
}

#[test]
fn test_WB_STATUS_92_wb_status_of_a_job_prints_one_line_for_each_acceptance_by_its_object() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let before = head(&folder.path);
    let one = out_of(&wb(&folder.path, &["status", "54"], ""));
    // Since #404 the acceptance is a tag on the plan's ref, of the file there: its SHA-256 is that of the file.
    let hash: String = watchbill::manifest::hash_bytes(BARE_ISSUE.replace("{issue}", "54").as_bytes())
        .chars()
        .take(12)
        .collect();
    assert!(
        one.contains(&format!(
            "accepted: the plan's file {} (Ada Lovelace <ada@example.org>, 20",
            hash
        )),
        "{}",
        one
    );
    assert!(!one.contains("accepted: the work"), "{}", one);
    assert_eq!(code(&wb(&folder.path, &["accept", "54"], "")), Some(0));
    let both = out_of(&wb(&folder.path, &["status", "54"], ""));
    assert_eq!(both.matches("accepted: ").count(), 2, "{}", both);
    assert!(
        both.contains(&format!("accepted: the plan's file {} (", hash)),
        "{}",
        both
    );
    assert!(
        both.contains(&format!(
            "accepted: the work {} (Ada Lovelace <ada@example.org>, 20",
            &before[..12]
        )),
        "{}",
        both
    );
    assert!(both.contains("; not run: reviewer, fixer)"), "{}", both);
}

#[test]
fn test_WB_STATUS_93_wb_status_writes_nothing_for_a_done_job() {
    let folder = done_job();
    let state = folder_named("state");
    let before = snapshot(&folder.path);
    let _ = wb_state(&folder.path, &state.path, &["status"]);
    let _ = wb_state(&folder.path, &state.path, &["status", "54"]);
    assert_eq!(snapshot(&folder.path), before);
    assert_eq!(fs::read_dir(&state.path).unwrap().count(), 0);
}

#[test]
fn test_WB_STATUS_94_there_is_no_stage_done_and_a_done_job_is_in_no_stage_of_the_list() {
    let folder = done_job();
    let run = wb(&folder.path, &["status", "--stage", "done"], "");
    assert_eq!(code(&run), Some(2), "{}", out_of(&run));
    for stage in ["built", "accepted", "tested"] {
        assert_eq!(out_of(&wb(&folder.path, &["status", "--stage", stage], "")), "");
    }
}

#[test]
fn test_WB_STATUS_96_with_no_branch_of_the_issue_left_a_file_on_the_default_branch_is_not_a_merge() {
    let folder = set_up();
    issues_ready(&folder.path, &["54"]);
    comments(&folder.path, "54", &BUILT);
    let out = out_of(&wb(&folder.path, &["status", "54"], ""));
    assert!(out.starts_with("Plans in the flow:\n\t54  built\n"), "{}", out);
    assert!(!out.contains("merged:"), "{}", out);
}

// ---- wb clean ----

/// A repository with job 54 merged into the default branch, a state folder, and what `keep_in` of clean.rs does: a
/// view kept for a session of the job with one commit in it. When `merged`, the commit is in the default branch.
fn kept_of_a_done_job(merged: bool) -> (Folder, Folder, PathBuf) {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let main = default_branch(&folder.path);
    git(&folder.path, &["checkout", "-q", &main]);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-54-work"]);
    let state = folder_named("state");
    let view = keep_view(&folder.path, &state.path, "2026-11-22T100000Z-coder-54", "54");
    fs::remove_file(view.join("left.txt")).unwrap();
    put(&view, "made.c", "int made;\n");
    git(&view, &["add", "--", "made.c"]);
    git(
        &view,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
            "commit",
            "-q",
            "-m",
            "Made in the view",
        ],
    );
    if merged {
        git(&folder.path, &["fetch", "-q", view.to_str().unwrap(), "HEAD"]);
        git(
            &folder.path,
            &["merge", "-q", "--no-edit", "--allow-unrelated-histories", "FETCH_HEAD"],
        );
    }
    (folder, state, view)
}

#[test]
fn test_WB_STATUS_95_clean_removes_the_view_of_a_done_job_whose_commits_are_all_in_the_default_branch_and_says_so_first(
) {
    let (folder, state, view) = kept_of_a_done_job(true);
    let dry = wb_state(&folder.path, &state.path, &["clean", "--dry-run"]);
    assert_eq!(code(&dry), Some(0), "{}", err_of(&dry));
    assert!(
        out_of(&dry).starts_with(&format!("Would remove {}", view.display())),
        "{}",
        out_of(&dry)
    );
    assert!(view.exists());
    let run = wb_state(&folder.path, &state.path, &["clean"]);
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(
        out_of(&run).starts_with(&format!("Removing {}", view.display())),
        "{}",
        out_of(&run)
    );
    assert!(!view.exists());
}

#[test]
fn test_WB_STATUS_95_a_view_of_a_done_job_with_a_commit_not_in_the_default_branch_or_a_path_uncommitted_is_kept_and_named(
) {
    let (folder, state, view) = kept_of_a_done_job(false);
    let run = wb_state(&folder.path, &state.path, &["clean"]);
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(
        out_of(&run).starts_with(&format!("Keeping {}: ", view.display()))
            && out_of(&run).contains("1 commit not taken"),
        "{}",
        out_of(&run)
    );
    assert!(view.exists());

    let (folder, state, view) = kept_of_a_done_job(true);
    put(&view, "left.txt", "left\n");
    let run = wb_state(&folder.path, &state.path, &["clean"]);
    assert!(
        out_of(&run).starts_with(&format!("Keeping {}: ", view.display()))
            && out_of(&run).contains("1 path uncommitted"),
        "{}",
        out_of(&run)
    );
    assert!(view.exists());
}

#[test]
fn test_WB_STATUS_95_a_view_of_a_job_that_is_not_done_with_its_commit_in_the_default_branch_is_kept() {
    let folder = set_up();
    let state = folder_named("state");
    let view = keep_view(&folder.path, &state.path, "2026-11-22T100000Z-coder-77", "77");
    fs::remove_file(view.join("left.txt")).unwrap();
    put(&view, "made.c", "int made;\n");
    git(&view, &["add", "--", "made.c"]);
    git(
        &view,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
            "commit",
            "-q",
            "-m",
            "Made in the view",
        ],
    );
    git(&folder.path, &["fetch", "-q", view.to_str().unwrap(), "HEAD"]);
    git(
        &folder.path,
        &["merge", "-q", "--no-edit", "--allow-unrelated-histories", "FETCH_HEAD"],
    );
    let run = wb_state(&folder.path, &state.path, &["clean"]);
    // #657: a view of a plan that is not done, with a commit not taken back, is brought in (WB-VIEW-352), never
    // removed as the view of a plan that is done.
    let out = out_of(&run);
    assert!(
        !out.contains(&format!("Removing {}", view.display()))
            && !out.contains(&format!("Would remove {}", view.display())),
        "{}",
        out
    );
    assert!(view.exists());
}

#[test]
fn test_WB_STATUS_96_a_branch_made_where_the_file_and_its_acceptance_are_already_in_the_default_branch_is_not_a_merge()
{
    let folder = set_up();
    issues_ready(&folder.path, &["54"]);
    git(&folder.path, &["branch", "plan-54-work"]);
    comments(&folder.path, "54", &["[stamp] tester round 1"]);
    let out = out_of(&wb(&folder.path, &["status", "54"], ""));
    assert!(!out.contains("Done") && !out.contains("merged:"), "{}", out);
    let stamp = ended(&folder.path);
    let run = wb(&folder.path, &["checkout", "54", &stamp], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(folder.path.join(".tracker/54.bodies").exists());
}

#[test]
fn test_WB_STATUS_91_accepted_work_that_is_merged_is_done_with_its_branches_deleted() {
    let folder = done_job();
    let main = default_branch(&folder.path);
    git(&folder.path, &["checkout", "-q", &main]);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-54-work"]);
    git(&folder.path, &["branch", "-q", "-D", "plan-54-work"]);
    assert_eq!(out_of(&wb(&folder.path, &["status"], "")), "");
    let out = out_of(&wb(&folder.path, &["status", "54"], ""));
    assert!(
        out.starts_with("Done:\n\t54\n") && out.contains("accepted: the work "),
        "{}",
        out
    );
    let stamp = newest_stamp(&folder.path);
    let run = wb(&folder.path, &["checkout", "54", &stamp], "");
    assert_eq!(code(&run), Some(1), "{}", out_of(&run));
    assert!(!folder.path.join(".tracker/54.bodies").exists());
}

#[test]
fn test_WB_TASK_50_the_refusal_says_how_to_accept_again() {
    let folder = done_job();
    let run = wb(&folder.path, &["accept", "54"], "");
    // Since #404 the record is a commit on the plan's ref, and nothing is removed: a commit after it voids it.
    assert!(
        err_of(&run).contains("to accept the work again, commit after it on the branch"),
        "{}",
        err_of(&run)
    );
}

#[test]
fn test_WB_TASK_52_new_work_on_a_branch_of_the_issue_after_the_record_was_merged_puts_the_job_back_in_the_list() {
    let folder = done_job();
    let main = default_branch(&folder.path);
    git(&folder.path, &["checkout", "-q", &main]);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-54-work"]);
    git(&folder.path, &["checkout", "-q", "plan-54-work"]);
    put(&folder.path, "src/more.c", "int more;\n");
    git(&folder.path, &["add", "--", "src/more.c"]);
    git(&folder.path, &["commit", "-q", "-m", "More"]);
    git(&folder.path, &["checkout", "-q", &main]);
    let list = out_of(&wb(&folder.path, &["status"], ""));
    assert!(
        list.starts_with("Plans in the flow:\n\t54  plan-54-work  built"),
        "{}",
        list
    );
    let one = out_of(&wb(&folder.path, &["status", "54"], ""));
    assert!(one.starts_with("Plans in the flow:\n"), "{}", one);
    git(&folder.path, &["checkout", "-q", "plan-54-work"]);
    let stamp = ended(&folder.path);
    let run = wb(&folder.path, &["checkout", "54", &stamp], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
}

#[test]
fn test_WB_TASK_43_quiet_leaves_out_the_lines_that_confirm_and_n_is_no_commit() {
    let folder = set_up();
    job(&folder.path, &BUILT);
    let run = wb(&folder.path, &["accept", "-q", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    let out = out_of(&run);
    assert!(out.starts_with("wb accept: accepting the work "), "{}", out);
    // Since #404 the record is written on the plan's ref and nothing is committed on the branch: what is said first is
    // the tag and the record, and what is said to run is the push of the tag.
    assert!(
        out.contains("will make the signed tag")
            && out.contains("will write the acceptance on refs/watchbill/plans/54")
            && out.contains("git push origin refs/tags/watchbill/finished/54/"),
        "{}",
        out
    );
    assert!(!out.contains("is accepted") && !out.contains("committed "), "{}", out);

    let other = set_up();
    job(&other.path, &BUILT);
    let before = head(&other.path);
    let run = wb(&other.path, &["accept", "-n", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert_eq!(head(&other.path), before);
    // `-n` is `--no-commit`: no record is written, and it says so (the review of #548).
    assert!(record(&other.path).is_none());
    assert!(!other.path.join(RECORD).exists());
    assert!(
        out_of(&run).contains("--no-commit: nothing is written"),
        "{}",
        out_of(&run)
    );
}

/// The branch of the job as `origin` has it, as the remote-tracking ref says it.
fn at_origin(folder: &Path) {
    let tip = git_text(folder, &["rev-parse", "plan-54-work"]);
    git(folder, &["update-ref", "refs/remotes/origin/plan-54-work", tip.trim()]);
}

// ---- #657: `wb clean` removes the start folders of a plan that is done (WB-VIEW-355, WB-VIEW-356) ----

/// The folder of the lines of a start of `plan` whose view was removed, as a start leaves it once all came back.
fn start_folder(repo: &Path, state: &Path, session: &str, plan: &str) -> PathBuf {
    let view = keep_view(repo, state, session, plan);
    fs::remove_dir_all(&view).unwrap();
    let folder = state.join("watchbill").join("sessions").join(session);
    fs::write(folder.join("back"), "view: removed\n").unwrap();
    folder
}

/// Every file and folder below `folder`, with what each file holds.
fn files_below(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(at) = todo.pop() {
        for entry in fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            if fs::symlink_metadata(&path).unwrap().is_dir() {
                todo.push(path.clone());
                found.push((path, Vec::new()));
            } else {
                let held = fs::read(&path).unwrap_or_default();
                found.push((path, held));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn test_WB_VIEW_356_clean_n_lists_a_kept_view_and_a_start_folder_of_a_done_plan_and_changes_nothing() {
    let folder = done_job();
    let state = folder_named("state");
    let done = start_folder(&folder.path, &state.path, "2026-11-22T090000Z-coder-54", "54");
    // A view of plan 77, which is not done, with a path left uncommitted: it is kept.
    let view = keep_view(&folder.path, &state.path, "2026-11-22T100000Z-coder-77", "77");
    let (files, refs) = (files_below(&state.path), git_text(&folder.path, &["for-each-ref"]));
    let checkout = snapshot(&folder.path);

    for flag in ["-n", "--dry-run"] {
        let run = wb_state(&folder.path, &state.path, &["clean", flag]);

        assert_eq!(code(&run), Some(0), "{}: {}", flag, err_of(&run));
        assert_eq!(
            out_of(&run),
            format!(
                "Keeping {}: 1 path uncommitted\nWould remove {}\n",
                view.display(),
                done.display()
            ),
            "{}",
            flag
        );
        assert_eq!(files_below(&state.path), files, "{}", flag);
        assert_eq!(git_text(&folder.path, &["for-each-ref"]), refs, "{}", flag);
        assert_eq!(snapshot(&folder.path), checkout, "{}", flag);
    }
}

#[test]
fn test_WB_VIEW_355_clean_removes_the_start_folder_of_a_done_plan_and_keeps_that_of_a_plan_not_done() {
    let folder = done_job();
    let state = folder_named("state");
    let done = start_folder(&folder.path, &state.path, "2026-11-22T090000Z-coder-54", "54");
    let open = start_folder(&folder.path, &state.path, "2026-11-22T100000Z-coder-77", "77");

    let run = wb_state(&folder.path, &state.path, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert_eq!(out_of(&run), format!("Removing {}\n", done.display()));
    assert!(!done.exists());
    assert!(open.exists() && open.join("stamp").exists());
}

#[test]
fn test_WB_VIEW_355_the_start_folder_of_a_done_plan_whose_view_is_kept_is_kept() {
    // Plan 54 is done, and its view holds a commit the default branch lacks: the view is kept, and so are the lines
    // of its start, which name it.
    let (folder, state, view) = kept_of_a_done_job(false);
    let session = state.path.join("watchbill/sessions/2026-11-22T100000Z-coder-54");

    let run = wb_state(&folder.path, &state.path, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(view.exists() && session.exists(), "{}", out_of(&run));
    assert!(
        !out_of(&run).contains(&format!("Removing {}", session.display())),
        "{}",
        out_of(&run)
    );
}

#[test]
fn test_WB_VIEW_355_the_start_folder_of_a_done_plan_goes_with_its_view_once_what_the_view_holds_is_in_the_default_branch(
) {
    let (folder, state, view) = kept_of_a_done_job(true);
    let session = state.path.join("watchbill/sessions/2026-11-22T100000Z-coder-54");

    let run = wb_state(&folder.path, &state.path, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    let out = out_of(&run);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{}", out);
    assert!(lines[0].starts_with(&format!("Removing {}", view.display())), "{}", out);
    assert_eq!(lines[1], format!("Removing {}", session.display()), "{}", out);
    assert!(!view.exists() && !session.exists());
}

#[test]
fn test_WB_VIEW_355_a_start_folder_whose_folder_names_no_commit_of_this_repository_is_kept() {
    let folder = done_job();
    let state = folder_named("state");
    let done = start_folder(&folder.path, &state.path, "2026-11-22T090000Z-coder-54", "54");
    // A start of plan 54 in another repository on the same machine: its `folder` names a commit this one lacks.
    let other = repository_named("other", None);
    git(&other.path, &["config", "user.name", "Ada Lovelace"]);
    git(&other.path, &["config", "user.email", "ada@example.org"]);
    git(&other.path, &["config", "commit.gpgsign", "false"]);
    put(&other.path, "src/brake.c", "int other(void) { return 7; }\n");
    git(&other.path, &["add", "--", "src/brake.c"]);
    git(&other.path, &["commit", "-q", "-m", "The code of another repository"]);
    let theirs = start_folder(&other.path, &state.path, "2026-11-22T100000Z-coder-54", "54");

    let dry = wb_state(&folder.path, &state.path, &["clean", "-n"]);
    let run = wb_state(&folder.path, &state.path, &["clean"]);

    assert_eq!(out_of(&dry), format!("Would remove {}\n", done.display()));
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert_eq!(out_of(&run), format!("Removing {}\n", done.display()));
    assert!(!done.exists());
    assert!(theirs.exists() && theirs.join("folder").exists());
}
