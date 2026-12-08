//! The `[revert]` markers that `wb revert` wrote until 0.13.0 (#142), which a plan's ref still holds and `wb` still
//! reads. `wb checkout` (#366) was cut by #658: a person reads a plan's ref with `git log refs/watchbill/plans/<plan>`. Run as a
//! person runs it, in a repository made for the test. The patterns of `watchbill.yml` are small commands that read and
//! append files of a folder `.tracker/` that git does not see: stand-ins, never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// A stand-in tracker. A comment posted is kept whole in `.bodies`, and its first line in `.comments`.
const POST: &str = "tee -a .tracker/{issue}.bodies | head -n 1 >> .tracker/{issue}.comments";

/// A repository set up by `wb init --yes`, with the stand-in patterns, the issues 174 and 175 accepted and
/// committed, and a folder `.tracker/` that git ignores. `post` is the pattern `issue_comment`.
fn set_up_with(post: &str) -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let patterns = format!(
        "issue_comments: \"cat .tracker/{{issue}}.comments\"
issue_comment: \"{}\"
change_comments: \"cat .tracker/change-{{change}}.comments\"
change_comment: \"tee -a .tracker/change-{{change}}.bodies | head -n 1 >> .tracker/change-{{change}}.comments\"
",
        post
    );
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(patterns.as_bytes()).unwrap();
    put(&folder.path, ".git/info/exclude", ".tracker/\n");
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    issues_ready(&folder.path, &["174", "175"]);
    folder
}

fn set_up() -> Folder {
    set_up_with(POST)
}

fn comments(folder: &Path, issue: &str, lines: &[&str]) {
    let all: String = lines.iter().map(|line| format!("{}\n", line)).collect();
    put(folder, &format!(".tracker/{}.comments", issue), &all);
    // Since #236 the stamps and the markers are commits on the plan's ref, and `wb` reads no `[stamp]` comment.
    stamps_from_lines(folder, issue, lines, &[]);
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

/// What the repository holds: the branch, the commit and what git says of the files.
fn held(folder: &Path) -> String {
    format!(
        "{}{}{}",
        git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
        git_text(folder, &["rev-parse", "HEAD"]),
        git_text(folder, &["status", "--porcelain"])
    )
}

/// The round that `wb prompt reviewer` works out for the issue, from what it says on standard error.
fn round_of_review(folder: &Path) -> String {
    let branch = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"]);
    let run = wb(
        folder,
        &[
            "prompt",
            "reviewer",
            "174",
            "--change",
            "9",
            "--branch",
            branch.trim(),
            "--issue_address",
            "a",
            "--change_address",
            "b",
        ],
        "",
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let err = text(&run.stderr);
    err.split("round ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_string()
}

/// A `[revert]` marker on the plan's ref of 174, as `wb revert` wrote it until 0.13.0: the record is still read.
fn marker(folder: &Path, line: &str) {
    stamps_on_ref(folder, "174", &[line]);
}

/// The branch `plan-174`, made from `HEAD` where it is not there, and checked out.
fn on_plan_branch(folder: &Path) {
    let there = git_text(folder, &["branch", "--list", "plan-174"]);
    if there.trim().is_empty() {
        git(folder, &["checkout", "-q", "-b", "plan-174"]);
    } else {
        git(folder, &["checkout", "-q", "plan-174"]);
    }
}

/// A session of plan 174 on the branch checked out: a commit of its own, then its stamp and its end on the ref, as
/// `wb start` leaves them (#366). The stamp's hash, and the head it left.
fn session(folder: &Path, stamp: &str) -> (String, String) {
    let subject = format!("The work of {}", stamp);
    git(folder, &["commit", "-q", "--allow-empty", "-m", &subject]);
    let head = git_text(folder, &["rev-parse", "HEAD"]).trim().to_string();
    let branch = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    (session_on_ref(folder, "174", stamp, &branch, &head), head)
}

/// The sessions of plan 174 on its branch `plan-174`, one for each stamp, in order: each stamp's hash and the head it left.
fn sessions(folder: &Path, stamps: &[&str]) -> Vec<(String, String)> {
    fs::create_dir_all(folder.join(".tracker")).unwrap();
    on_plan_branch(folder);
    stamps.iter().map(|stamp| session(folder, stamp)).collect()
}

/// The branches of the repository and where each is.
fn branches(folder: &Path) -> String {
    git_text(
        folder,
        &["for-each-ref", "--format=%(refname) %(objectname)", "refs/heads"],
    )
}

fn status_of(folder: &Path) -> String {
    text(&wb(folder, &["status", "174"], "").stdout)
}

// ---- WB-ROLE-313 (was WB-REVERT-2): a [revert] marker of 0.12.0 still takes back what it took back ----

#[test]
fn test_WB_ROLE_313_the_review_is_round_1_again_and_a_fix_follows_no_review() {
    let folder = set_up();
    comments(
        &folder.path,
        "174",
        &["[stamp] reviewer round 1", "[stamp] fixer round 1"],
    );
    assert_eq!(round_of_review(&folder.path), "2");
    marker(&folder.path, "[revert] reviewer round 1");
    assert_eq!(round_of_review(&folder.path), "1");
    let branch = git_text(&folder.path, &["rev-parse", "--abbrev-ref", "HEAD"]);
    // The organisation's file is the test's own, so that no file of this machine is read.
    let place = folder_named("organisation");
    let organisation = place.path.join("organisation.yml");
    fs::write(&organisation, ORGANISATION).unwrap();
    let args = [
        "start",
        "fixer",
        "174",
        "--runner",
        "claude-code",
        "--change",
        "9",
        "--branch",
        branch.trim(),
        "--issue_address",
        "a",
        "--change_address",
        "b",
    ];
    let run = start_with(&folder.path, &organisation, false, &args);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("no reviewer stamp"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_ROLE_313_an_earlier_round_takes_the_later_rounds_and_the_fix_with_it() {
    let folder = set_up();
    comments(
        &folder.path,
        "174",
        &[
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    marker(&folder.path, "[revert] reviewer round 1");
    assert_eq!(round_of_review(&folder.path), "1");
}

#[test]
fn test_WB_ROLE_313_a_stamp_before_the_reverted_one_still_counts() {
    let folder = set_up();
    comments(
        &folder.path,
        "174",
        &[
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
            "[revert] reviewer round 2",
        ],
    );
    assert_eq!(round_of_review(&folder.path), "2");
}

#[test]
fn test_WB_ROLE_313_a_question_after_the_reverted_stamp_is_no_longer_open_in_status() {
    let folder = set_up();
    // The plan's ref holds a stamp (#333), so the question is a commit on it too.
    comments(&folder.path, "174", &["[stamp] reviewer round 1"]);
    stamps_on_ref(
        &folder.path,
        "174",
        &["[questions] 174.reviewer q1\n\nq1: Which one?\n"],
    );
    let before = text(&wb(&folder.path, &["status", "174"], "").stdout);
    assert!(before.contains("questions open: "), "{}", before);
    marker(&folder.path, "[revert] reviewer round 1");
    let after = text(&wb(&folder.path, &["status", "174"], "").stdout);
    assert!(!after.contains("questions open"), "{}", after);
}

#[test]
fn test_WB_ROLE_313_status_puts_the_issue_at_the_step_before() {
    let folder = set_up();
    comments(
        &folder.path,
        "174",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    let run = wb(&folder.path, &["status", "174", "--stage", "Reviewed"], "");
    assert!(text(&run.stdout).contains("174"), "{}", text(&run.stdout));
    marker(&folder.path, "[revert] reviewer round 1");
    let run = wb(&folder.path, &["status", "174", "--stage", "Built"], "");
    assert!(text(&run.stdout).contains("174"), "{}", text(&run.stdout));
}

// ---- WB-REVERT-6: only the first line counts ----

#[test]
fn test_WB_REVERT_6_a_marker_quoted_in_the_text_of_a_comment_counts_for_nothing() {
    let folder = set_up();
    // The first lines of the comments: a marker in the middle of a line, or after other characters.
    comments(
        &folder.path,
        "174",
        &[
            "[stamp] reviewer round 1",
            "see [revert] reviewer round 1",
            " [revert] reviewer round 1",
            "> [revert] reviewer round 1",
        ],
    );
    assert_eq!(round_of_review(&folder.path), "2");
    // The stamp is still there to take back, and a marker whose first line it is counts.
    marker(&folder.path, "[revert] reviewer round 1");
    assert_eq!(round_of_review(&folder.path), "1");
}

#[test]
fn test_WB_REVERT_6_a_comment_whose_first_line_is_a_marker_counts() {
    let folder = set_up();
    comments(
        &folder.path,
        "174",
        &["[stamp] reviewer round 1", "[revert] reviewer round 1"],
    );
    assert_eq!(round_of_review(&folder.path), "1");
}

// ---- WB-REVERT-12: a marker of the planner counts for nothing ----

#[test]
fn test_WB_REVERT_12_a_marker_of_the_planner_posted_by_hand_counts_for_nothing() {
    let folder = set_up();
    comments(
        &folder.path,
        "174",
        &[
            "[stamp] planner round 1",
            "[stamp] reviewer round 1",
            "[revert] planner round 1",
        ],
    );
    assert_eq!(round_of_review(&folder.path), "2");
}

// ---- WB-REVERT-13: status shows what a marker took back ----

#[test]
fn test_WB_REVERT_13_status_of_one_issue_marks_the_lines_that_were_taken_back() {
    let folder = set_up();
    comments(
        &folder.path,
        "174",
        &[
            "[stamp] tester round 1",
            "[stamp] reviewer round 1",
            "[revert] reviewer round 1",
        ],
    );
    let out = text(&wb(&folder.path, &["status", "174"], "").stdout);
    let line = |what: &str| {
        out.lines()
            .find(|line| line.contains(what))
            .unwrap_or_else(|| panic!("{}", out))
            .to_string()
    };
    assert!(line("[stamp] reviewer round 1").contains("taken back"), "{}", out);
    assert!(!line("[stamp] tester round 1").contains("taken back"), "{}", out);
    assert!(!line("[revert] reviewer round 1").contains("taken back"), "{}", out);
}

// ---- WB-BUILD-379 and 380: what was tested with `wb checkout` (#366, #621) and is kept without it (#658) ----

#[test]
fn test_WB_BUILD_380_an_end_written_after_a_later_stamp_does_not_count() {
    let folder = set_up();
    let done = sessions(
        &folder.path,
        &[
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    // A second end of the first session, signed, written after the later ones.
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]).trim().to_string();
    stamps_on_ref(
        &folder.path,
        "174",
        &[&format!("[end] {}\nbranch: plan-174\nhead: {}\n", done[0].0, head)],
    );
    assert!(
        status_of(&folder.path).contains("not counted: an end of a session that does not follow its own stamp"),
        "{}",
        status_of(&folder.path)
    );
    // The stray end changes nothing in the counting (#658: tested after a checkout until then): after reviewer rounds 1
    // and 2, the next is round 3.
    assert_eq!(round_of_review(&folder.path), "3");
}

/// The commit the newest `[finished] 174` record on the plan's ref binds, where there is one.
fn finished_commit(folder: &Path) -> Option<String> {
    let commit = git_text(
        folder,
        &[
            "log",
            "-1",
            "--format=%H",
            "--grep=^\\[finished\\] 174",
            "refs/watchbill/plans/174",
        ],
    );
    let commit = commit.trim();
    if commit.is_empty() {
        return None;
    }
    git_text(folder, &["log", "-1", "--format=%B", commit])
        .lines()
        .find_map(|line| line.strip_prefix("commit: ").map(str::to_string))
}

#[test]
fn test_WB_BUILD_379_an_acceptance_made_in_the_same_second_as_the_one_before_is_the_newest() {
    // #621, tested after a checkout until #658. The plan's file is edited and accepted again, with the acceptance made by
    // hand as `wb accept` makes it, but in the same second as the acceptance of the set-up, as two `wb accept` on a fast
    // machine can be. Its tag is named so that it sorts before the older one's, as half of all names do. The acceptance on the later commit of the plan's ref is
    // still the newest, whatever its tag is named, so the next `wb accept` accepts the work.
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);

    // The acceptance of the set-up: its tag, and the `by:` and `time:` of its message.
    let older = acceptance_tags(&folder.path, "174").trim().to_string();
    assert_eq!(older.lines().count(), 1, "{}", older);
    let message = git_text(&folder.path, &["cat-file", "tag", &older]);
    let line = |key: &str| {
        message
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap_or_else(|| panic!("no {} in {}", key, message))
            .to_string()
    };
    let (by, time) = (line("by: "), line("time: "));

    // The edited file, with a line that puts the name of its tag before the older one's.
    let (file, body, tag) = (0..)
        .map(|n| {
            let file = format!("{}# again {}\n", BARE_ISSUE.replace("{issue}", "174"), n);
            let body = format!(
                "sha256: {}\nby: {}\ntime: {}\n",
                watchbill::manifest::hash_bytes(file.as_bytes()),
                by,
                time
            );
            let tag = watchbill::signers::tag_of(watchbill::signers::ACCEPT_TAGS, "174", body.as_bytes());
            (file, body, tag)
        })
        .find(|(_, _, tag)| *tag < older)
        .unwrap();
    let commit = file_on_ref(&folder.path, "174", &file);
    let run = git_with(
        &folder.path,
        &[
            "tag",
            "-s",
            "--cleanup=verbatim",
            "-F",
            "-",
            tag.strip_prefix("refs/tags/").unwrap(),
            &commit,
        ],
        &[],
        watchbill::signers::file_message("174", &body, &[]).as_bytes(),
    );
    assert!(run.status.success(), "git tag: {}", text(&run.stderr));
    let (before, branches_before) = (held(&folder.path), branches(&folder.path));

    let run = wb(&folder.path, &["accept", "174"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(finished_commit(&folder.path), Some(done[1].1.clone()));
    assert_eq!(held(&folder.path), before);
    assert_eq!(branches(&folder.path), branches_before);
}

#[test]
fn test_WB_BUILD_379_a_file_named_as_the_plan_s_ref_in_the_working_tree_does_not_change_the_newest_acceptance() {
    // The review of #621. The test above, with a file in the working tree whose path is the name of the plan's ref, as a
    // session can leave: git must not read that name as a file, so the acceptance on the later commit of the ref is
    // still the newest, and the next `wb accept` accepts the work.
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);

    // The acceptance of the set-up: its tag, and the `by:` and `time:` of its message.
    let older = acceptance_tags(&folder.path, "174").trim().to_string();
    assert_eq!(older.lines().count(), 1, "{}", older);
    let message = git_text(&folder.path, &["cat-file", "tag", &older]);
    let line = |key: &str| {
        message
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap_or_else(|| panic!("no {} in {}", key, message))
            .to_string()
    };
    let (by, time) = (line("by: "), line("time: "));

    // The edited file, with a line that puts the name of its tag before the older one's.
    let (file, body, tag) = (0..)
        .map(|n| {
            let file = format!("{}# again {}\n", BARE_ISSUE.replace("{issue}", "174"), n);
            let body = format!(
                "sha256: {}\nby: {}\ntime: {}\n",
                watchbill::manifest::hash_bytes(file.as_bytes()),
                by,
                time
            );
            let tag = watchbill::signers::tag_of(watchbill::signers::ACCEPT_TAGS, "174", body.as_bytes());
            (file, body, tag)
        })
        .find(|(_, _, tag)| *tag < older)
        .unwrap();
    let commit = file_on_ref(&folder.path, "174", &file);
    let run = git_with(
        &folder.path,
        &[
            "tag",
            "-s",
            "--cleanup=verbatim",
            "-F",
            "-",
            tag.strip_prefix("refs/tags/").unwrap(),
            &commit,
        ],
        &[],
        watchbill::signers::file_message("174", &body, &[]).as_bytes(),
    );
    assert!(run.status.success(), "git tag: {}", text(&run.stderr));
    let named = folder.path.join("refs/watchbill/plans");
    std::fs::create_dir_all(&named).unwrap();
    std::fs::write(named.join("174"), "a file, not the ref\n").unwrap();
    let (before, branches_before) = (held(&folder.path), branches(&folder.path));

    let run = wb(&folder.path, &["accept", "174"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(held(&folder.path), before);
    assert_eq!(branches(&folder.path), branches_before);
    // `finished_commit` gives git the bare name of the ref, as `wb` must not, so the file goes first.
    std::fs::remove_dir_all(folder.path.join("refs")).unwrap();
    assert_eq!(finished_commit(&folder.path), Some(done[1].1.clone()));
}
