//! Taking a plan back: `wb checkout` (#366), which moves a plan back to where a session left it, and the `[revert]`
//! markers that `wb revert` wrote until 0.13.0 (#142), which a plan's ref still holds and `wb` still reads. Run as a
//! person runs it, in a repository made for the test. The patterns of `watchbill.yml` are small commands that read and
//! append files of a folder `.tracker/` that git does not see: stand-ins, never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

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

fn tracker(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(".tracker").join(name)).unwrap_or_default()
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

/// The stamps of two planner rounds, with times long before the acceptance, as a planner's stamp holds one: a planner
/// round after the acceptance voids it.
const PLANNER_1: &str = "[stamp] planner round 1\ntime: 2020-01-01T00:00:00Z";
const PLANNER_2: &str = "[stamp] planner round 2\ntime: 2020-01-02T00:00:00Z";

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

fn checkout(folder: &Path, session: &str) -> Output {
    wb(folder, &["checkout", "174", session], "")
}

/// The message of the newest commit on the plan's ref of 174.
fn tip_message(folder: &Path) -> String {
    git_text(folder, &["log", "-1", "--format=%B", "refs/watchbill/plans/174"])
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

fn short(hash: &str) -> &str {
    &hash[..12]
}

// ---- WB-REVERT-14: the checkout is a signed commit on the plan's ref, pushed, and moves no branch ----

#[test]
fn test_WB_REVERT_14_checkout_writes_a_signed_checkout_commit_naming_the_session_and_pushes_it() {
    let folder = set_up();
    let bare = push_beside(&folder.path);
    let done = sessions(
        &folder.path,
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );

    let run = checkout(&folder.path, &done[0].0);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        tip_message(&folder.path).starts_with(&format!("[checkout] {}\n", done[0].0)),
        "{}",
        tip_message(&folder.path)
    );
    let line = format!("[checkout] {}  (on refs/watchbill/plans/174, signed by", done[0].0);
    assert!(status_of(&folder.path).contains(&line), "{}", status_of(&folder.path));
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]);
    assert_eq!(git_text(&bare, &["rev-parse", "refs/watchbill/plans/174"]), tip);
}

#[test]
fn test_WB_REVERT_14_an_earlier_session_is_named_by_its_hash() {
    let folder = set_up();
    let done = sessions(
        &folder.path,
        &[
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    let run = checkout(&folder.path, &done[1].0);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(tip_message(&folder.path).starts_with(&format!("[checkout] {}\n", done[1].0)));
    assert!(
        tracker(&folder.path, "174.bodies").starts_with(&format!("[checkout] {}\n", done[1].0)),
        "{}",
        tracker(&folder.path, "174.bodies")
    );
}

#[test]
fn test_WB_REVERT_14_the_branches_the_files_and_the_commits_stay() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] reviewer round 1"]);
    let before = (held(&folder.path), branches(&folder.path));
    let run = checkout(&folder.path, &done[0].0);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!((held(&folder.path), branches(&folder.path)), before);
    assert!(text(&run.stderr).contains("moves no branch"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_REVERT_14_it_says_what_it_will_write_and_post_before_it_does() {
    let folder = set_up_with("cat > /dev/null; exit 3");
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] reviewer round 1"]);
    let run = checkout(&folder.path, &done[0].0);
    let said = text(&run.stderr);
    // The posting fails here, and what was to be written and posted was said all the same.
    let marker = format!("[checkout] {}", done[0].0);
    let written = said.find("will write").unwrap_or_else(|| panic!("{}", said));
    assert!(said[written..].contains(&marker), "{}", said);
    assert!(
        said.contains("will post") && said.contains("`issue_comment`"),
        "{}",
        said
    );
}

#[test]
fn test_WB_REVERT_14_a_failing_issue_comment_ends_with_1_and_moves_no_branch() {
    let folder = set_up_with("cat > /dev/null; exit 3");
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] reviewer round 1"]);
    let before = (held(&folder.path), branches(&folder.path));
    let before_comments = tracker(&folder.path, "174.comments");
    let run = checkout(&folder.path, &done[0].0);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("issue_comment"), "{}", text(&run.stderr));
    assert_eq!(tracker(&folder.path, "174.comments"), before_comments);
    assert_eq!((held(&folder.path), branches(&folder.path)), before);
}

#[test]
fn test_WB_REVERT_14_a_planner_session_is_checked_out_as_any_other() {
    let folder = set_up();
    let done = sessions(&folder.path, &[PLANNER_1, PLANNER_2, "[stamp] tester round 1"]);
    let run = checkout(&folder.path, &done[0].0);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(tip_message(&folder.path).starts_with(&format!("[checkout] {}\n", done[0].0)));
}

// ---- WB-PUSH-13: the checkout's copy names its commit ----

#[test]
fn test_WB_PUSH_13_the_copy_of_a_checkout_ends_with_the_hash_of_its_commit() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] reviewer round 1"]);

    let run = checkout(&folder.path, &done[0].0);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let posted = tracker(&folder.path, "174.bodies");
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]);
    assert_eq!(
        posted.lines().last(),
        Some(format!("commit: {}", tip.trim()).as_str()),
        "{}",
        posted
    );
}

// ---- WB-REVERT-15: after a checkout, what came after the session does not count ----

#[test]
fn test_WB_REVERT_15_the_review_is_round_1_again_and_a_fix_follows_no_review() {
    let folder = set_up();
    let done = sessions(
        &folder.path,
        &[
            "[stamp] tester round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
        ],
    );
    assert_eq!(round_of_review(&folder.path), "2");
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    assert_eq!(round_of_review(&folder.path), "1");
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
        "plan-174",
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
fn test_WB_REVERT_15_the_session_itself_still_counts() {
    let folder = set_up();
    let done = sessions(
        &folder.path,
        &[
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    assert_eq!(code(&checkout(&folder.path, &done[1].0)), Some(0));
    assert_eq!(round_of_review(&folder.path), "2");
}

#[test]
fn test_WB_REVERT_15_a_question_after_the_session_is_no_longer_open_in_status() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1"]);
    stamps_on_ref(&folder.path, "174", &["[stamp] reviewer round 1"]);
    stamps_on_ref(
        &folder.path,
        "174",
        &["[questions] 174.reviewer q1\n\nq1: Which one?\n"],
    );
    assert!(
        status_of(&folder.path).contains("questions open: "),
        "{}",
        status_of(&folder.path)
    );
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    assert!(
        !status_of(&folder.path).contains("questions open"),
        "{}",
        status_of(&folder.path)
    );
}

#[test]
fn test_WB_REVERT_15_status_puts_the_plan_at_the_session_and_says_what_is_kept_after_it() {
    let folder = set_up();
    let done = sessions(
        &folder.path,
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    let run = wb(&folder.path, &["status", "174", "--stage", "Reviewed"], "");
    assert!(text(&run.stdout).contains("174"), "{}", text(&run.stdout));
    assert_eq!(code(&checkout(&folder.path, &done[1].0)), Some(0));
    let run = wb(&folder.path, &["status", "174", "--stage", "Built"], "");
    assert!(text(&run.stdout).contains("174"), "{}", text(&run.stdout));
    let out = status_of(&folder.path);
    assert!(
        out.contains(&format!(
            "checked out: {} coder round 1, on plan-174 at {}\n",
            short(&done[1].0),
            short(&done[1].1)
        )),
        "{}",
        out
    );
    assert!(
        out.contains(&format!(
            "after it, kept: {} reviewer round 1, on plan-174\n",
            short(&done[2].0)
        )),
        "{}",
        out
    );
}

#[test]
fn test_WB_REVERT_15_a_later_planner_is_taken_back_too() {
    let folder = set_up();
    let mut done = sessions(&folder.path, &[PLANNER_1]);
    // Since #404 the acceptance is a tag on the plan's ref, and a planner round after it there voids it: the first
    // round writes the file again on the ref, and it is accepted, as a plan goes.
    file_on_ref(
        &folder.path,
        "174",
        &format!("{}# planned\n", BARE_ISSUE.replace("{issue}", "174")),
    );
    let run = wb(&folder.path, &["accept", "--no-commit", "174"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    done.extend(sessions(
        &folder.path,
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            PLANNER_2,
        ],
    ));
    assert_eq!(code(&checkout(&folder.path, &done[3].0)), Some(0));
    assert_eq!(round_of_review(&folder.path), "2");
    let out = status_of(&folder.path);
    assert!(
        out.contains(&format!(
            "after it, kept: {} planner round 2, on plan-174\n",
            short(&done[4].0)
        )),
        "{}",
        out
    );
}

// ---- WB-REVERT-18: back to a kept line ----

/// Plan 174 with two sessions on `plan-174`, a checkout to the first, and a session on the new line `plan-174-2`
/// made from the head the first left. The hashes of the three sessions.
fn two_lines(folder: &Path) -> Vec<String> {
    let done = sessions(folder, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    assert_eq!(code(&checkout(folder, &done[0].0)), Some(0));
    git(folder, &["checkout", "-q", "-b", "plan-174-2", &done[0].1]);
    let (third, _) = session(folder, "[stamp] coder round 1");
    vec![done[0].0.clone(), done[1].0.clone(), third]
}

#[test]
fn test_WB_REVERT_18_checkout_of_a_session_on_the_old_line_makes_its_branch_current_again() {
    let folder = set_up();
    let done = two_lines(&folder.path);
    assert!(
        status_of(&folder.path).contains("next start: on plan-174-2\n"),
        "{}",
        status_of(&folder.path)
    );

    let run = checkout(&folder.path, &done[1]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        status_of(&folder.path).contains("next start: on plan-174\n"),
        "{}",
        status_of(&folder.path)
    );
    // Both branches are there, and the plan's ref says which is current.
    git(&folder.path, &["checkout", "-q", "plan-174"]);
    let run = wb(
        &folder.path,
        &[
            "prompt",
            "reviewer",
            "174",
            "--change",
            "9",
            "--issue_address",
            "a",
            "--change_address",
            "b",
        ],
        "",
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stdout).contains("plan-174"), "{}", text(&run.stdout));
    assert!(!text(&run.stdout).contains("plan-174-2"), "{}", text(&run.stdout));
}

#[test]
fn test_WB_REVERT_18_a_second_checkout_brings_back_what_the_first_took_back() {
    let folder = set_up();
    let done = sessions(
        &folder.path,
        &[
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    assert_eq!(round_of_review(&folder.path), "2");
    assert_eq!(code(&checkout(&folder.path, &done[2].0)), Some(0));
    assert_eq!(round_of_review(&folder.path), "3");
}

#[test]
fn test_WB_REVERT_18_after_a_checkout_to_a_session_that_is_not_the_last_the_next_start_makes_a_new_line() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    assert!(
        status_of(&folder.path).contains(&format!("next start: makes plan-174-2 from {}\n", short(&done[0].1))),
        "{}",
        status_of(&folder.path)
    );
    // A checkout to the last session of the line goes on on it.
    assert_eq!(code(&checkout(&folder.path, &done[1].0)), Some(0));
    assert!(
        status_of(&folder.path).contains("next start: on plan-174\n"),
        "{}",
        status_of(&folder.path)
    );
}

// ---- WB-REVERT-19: a line made from before the acceptance is not accepted ----

#[test]
fn test_WB_REVERT_19_a_line_made_from_before_the_acceptance_is_not_accepted() {
    let folder = set_up();
    fs::create_dir_all(folder.path.join(".tracker")).unwrap();
    git(&folder.path, &["checkout", "-q", "-b", "plan-177"]);
    // The planner's round, then its file on the plan's ref (#404), accepted there: the tag is on the commit of the file,
    // after the planner's session.
    let planned = git_text(&folder.path, &["rev-parse", "HEAD"]).trim().to_string();
    let planner = session_on_ref(&folder.path, "177", "[stamp] planner round 1", "plan-177", &planned);
    file_on_ref(&folder.path, "177", &BARE_ISSUE.replace("{issue}", "177"));
    let run = wb(&folder.path, &["accept", "--no-commit", "177"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    git(
        &folder.path,
        &["commit", "-q", "--allow-empty", "-m", "The work of the tester"],
    );
    let tested = git_text(&folder.path, &["rev-parse", "HEAD"]).trim().to_string();
    session_on_ref(&folder.path, "177", "[stamp] tester round 1", "plan-177", &tested);
    let holds = "signed by ada@example.org, with the role accept";
    let out = text(&wb(&folder.path, &["status", "177"], "").stdout);
    assert!(out.contains(holds), "{}", out);

    let run = wb(&folder.path, &["checkout", "177", &planner], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    // The new line, made by hand at the head the planner left, as the next start takes it.
    git(&folder.path, &["checkout", "-q", "-b", "plan-177-2", &planned]);

    // The checkout went back to before the acceptance: on the new line it does not hold.
    let out = text(&wb(&folder.path, &["status", "177"], "").stdout);
    assert!(!out.contains(holds), "{}", out);
    assert!(
        out.contains(
            "a checkout after the acceptance went back to a session before it, so the acceptance counts for nothing"
        ),
        "{}",
        out
    );
    let run = wb(
        &folder.path,
        &[
            "prompt",
            "tester",
            "177",
            "--branch",
            "plan-177-2",
            "--issue_address",
            "a",
        ],
        "",
    );
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("is not accepted"), "{}", text(&run.stderr));
}

// ---- WB-REVERT-20: a prefix of 7 hex digits ----

#[test]
fn test_WB_REVERT_20_a_prefix_of_7_hex_digits_names_the_session() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] reviewer round 1"]);
    let run = checkout(&folder.path, &done[0].0[..7]);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(tip_message(&folder.path).starts_with(&format!("[checkout] {}\n", done[0].0)));
}

// ---- WB-REVERT-21: a prefix two sessions share ----
// Two signed stamps that share 7 hex digits cannot be made here: it takes some 2^14 signed commits, and a ref holds at
// most 4096. So the matching that `wb checkout` runs is tested on hashes made for the test, and its refusal ends with 1
// as every other refusal of a session does (WB-REVERT-23).

#[test]
fn test_WB_REVERT_21_a_prefix_two_sessions_share_is_refused_and_lists_them() {
    let one = format!("abcdef01{}", "1".repeat(32));
    let two = format!("abcdef02{}", "2".repeat(32));
    let three = format!("12345678{}", "3".repeat(32));
    let sessions = vec![one.clone(), two.clone(), three.clone()];
    let why = watchbill::checkout::find(&sessions, "abcdef0").unwrap_err();
    assert!(
        why.contains(&one) && why.contains(&two) && !why.contains(&three),
        "{}",
        why
    );
    assert_eq!(watchbill::checkout::find(&sessions, "abcdef01"), Ok(one));
    assert_eq!(watchbill::checkout::find(&sessions, &three), Ok(three));
    assert!(watchbill::checkout::find(&sessions, "fedcba9").is_err());
}

// ---- WB-REVERT-22: a plan whose work is accepted ----
// (tests/finished.rs: a done job, by its acceptance or by a merge.)

// ---- WB-REVERT-23: a session not on the ref, or with no recorded end ----

#[test]
fn test_WB_REVERT_23_a_session_not_on_the_ref_is_refused_and_nothing_is_written() {
    let folder = set_up();
    sessions(&folder.path, &["[stamp] reviewer round 1"]);
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]);
    // A commit of the repository, which is no session.
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]).trim().to_string();
    let run = checkout(&folder.path, &head);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("no session"), "{}", text(&run.stderr));
    assert_eq!(git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]), tip);
    assert_eq!(tracker(&folder.path, "174.bodies"), "");
}

#[test]
fn test_WB_REVERT_23_the_end_record_itself_is_not_a_session() {
    let folder = set_up();
    sessions(&folder.path, &["[stamp] reviewer round 1"]);
    let end = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"])
        .trim()
        .to_string();
    let run = checkout(&folder.path, &end);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
}

#[test]
fn test_WB_REVERT_23_a_session_with_no_recorded_end_is_refused_and_says_so() {
    let folder = set_up();
    on_plan_branch(&folder.path);
    let old = stamp_with_no_end(&folder.path, "174", "[stamp] reviewer round 1");
    sessions(&folder.path, &["[stamp] fixer round 1"]);
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]);
    let run = checkout(&folder.path, &old);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("end is not recorded"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]), tip);
}

// ---- WB-REVERT-24: a change with no plan ----

#[test]
fn test_WB_REVERT_24_change_posts_the_marker_on_the_change_and_makes_no_branch() {
    let folder = set_up();
    put(
        &folder.path,
        ".tracker/change-9.comments",
        "[stamp] reviewer round 1\n[stamp] fixer round 1\n",
    );
    let before = branches(&folder.path);
    let run = wb(&folder.path, &["checkout", "--change", "9", "reviewer.1"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("change_comment"), "{}", text(&run.stderr));
    assert!(tracker(&folder.path, "change-9.bodies").starts_with("[checkout] reviewer round 1\n"));
    assert_eq!(tracker(&folder.path, "174.bodies"), "");
    assert_eq!(branches(&folder.path), before);
}

#[test]
fn test_WB_REVERT_24_after_the_marker_the_fix_after_the_review_does_not_count() {
    let folder = set_up();
    put(
        &folder.path,
        ".tracker/change-9.comments",
        "[stamp] reviewer round 1\n[stamp] fixer round 1\n[stamp] reviewer round 2\n[checkout] reviewer round 1\n",
    );
    let place = folder_named("organisation");
    let organisation = place.path.join("organisation.yml");
    fs::write(&organisation, ORGANISATION).unwrap();
    let run = prompt_with(
        &folder.path,
        &organisation,
        &["reviewer", "--change", "9", "--change_address", "b", "--branch", "x"],
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("round 2"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_REVERT_24_a_session_of_a_change_with_no_stamp_is_refused() {
    let folder = set_up();
    put(&folder.path, ".tracker/change-9.comments", "[stamp] reviewer round 1\n");
    let run = wb(&folder.path, &["checkout", "--change", "9", "fixer.1"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(tracker(&folder.path, "change-9.bodies"), "");
}

// ---- WB-REVERT-25: wb revert is no longer known ----

#[test]
fn test_WB_REVERT_25_wb_revert_ends_with_2_and_names_wb_checkout() {
    let folder = set_up();
    sessions(&folder.path, &["[stamp] reviewer round 1"]);
    for args in [
        &["revert", "174", "reviewer"][..],
        &["revert"],
        &["revert", "--change", "9", "reviewer"],
    ] {
        let run = wb(&folder.path, args, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        assert!(
            text(&run.stderr).contains("wb checkout"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
    }
    assert_eq!(tracker(&folder.path, "174.bodies"), "");
}

// ---- WB-CMD-100: wb checkout used wrongly ----

#[test]
fn test_WB_CMD_100_checkout_is_used_wrongly_with_no_session_a_session_that_is_not_hex_or_an_unknown_option() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] reviewer round 1"]);
    for args in [
        &["checkout"][..],
        &["checkout", "174"],
        &["checkout", "174", "reviewer"],
        &["checkout", "174", "abc123"],
        &["checkout", "174", "ABCDEF0"],
        &["checkout", "174", &done[0].0, "--nope"],
        &["checkout", "174", &done[0].0, "--round", "1"],
        &["checkout", "174", &done[0].0, "--change", "9"],
        &["checkout", "--change", "9", "reviewer"],
        &["checkout", "--change", "9", "reviewer.0"],
    ] {
        let run = wb(&folder.path, args, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        assert!(
            !text(&run.stderr).contains("no command"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
    }
    assert_eq!(tracker(&folder.path, "174.bodies"), "");
}

#[test]
fn test_WB_CMD_100_a_change_that_is_not_a_plain_name_ends_with_2() {
    let folder = set_up();
    let run = wb(&folder.path, &["checkout", "--change", "a;b", "reviewer.1"], "");
    assert_eq!(code(&run), Some(2), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("not a change"), "{}", text(&run.stderr));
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

// ---- The review of #366 ----

#[test]
fn test_WB_REVERT_17_after_a_checkout_a_start_on_another_branch_is_refused_and_writes_nothing() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]);
    let place = folder_named("organisation");
    let organisation = place.path.join("organisation.yml");
    fs::write(&organisation, ORGANISATION).unwrap();
    let args = [
        "start",
        "coder",
        "174",
        "--runner",
        "claude-code",
        "--branch",
        "plan-174",
        "--issue_address",
        "a",
        "--change_address",
        "b",
    ];
    let run = start_with(&folder.path, &organisation, true, &args);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("after a checkout, the next start of plan 174 goes on plan-174-2"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]), tip);
}

#[test]
fn test_WB_REVERT_15_the_json_form_and_the_sessions_leave_out_what_a_checkout_took_back() {
    let folder = set_up();
    let done = sessions(
        &folder.path,
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    let json = text(&wb(&folder.path, &["status", "174", "--format", "json"], "").stdout);
    let rounds = json
        .split("\"rounds\":")
        .nth(1)
        .and_then(|rest| rest.split("\"running\"").next())
        .unwrap_or_else(|| panic!("{}", json));
    assert!(rounds.contains("\"tester\""), "{}", rounds);
    assert!(
        !rounds.contains("\"coder\"") && !rounds.contains("\"reviewer\""),
        "{}",
        rounds
    );
    let out = status_of(&folder.path);
    let line = |role: &str| {
        out.lines()
            .find(|line| line.starts_with(&format!("  {} round 1, ", role)))
            .unwrap_or_else(|| panic!("{}", out))
            .to_string()
    };
    assert!(!line("tester").contains("kept"), "{}", out);
    for role in ["coder", "reviewer"] {
        assert!(
            line(role).ends_with(&format!(", after the checkout to {}: kept", short(&done[0].0))),
            "{}",
            out
        );
    }
}

#[test]
fn test_WB_REVERT_23_an_end_written_after_a_later_stamp_does_not_count() {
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
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    assert_eq!(round_of_review(&folder.path), "2");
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
fn test_WB_REVERT_19_after_a_checkout_the_line_left_is_not_accepted_whatever_is_checked_out() {
    // Changed by #299. The plan's file is on the plan's ref (#404) and is no line's, so its acceptance no longer asks
    // which branch is checked out (WB-BUILD-186): with the checkout on the line the checkout left, it is accepted. The
    // line made from before is still not accepted: the work accepted is the head of the current line, never the left
    // one's, though the left one is checked out.
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    git(&folder.path, &["checkout", "-q", "-b", "plan-174-2", &done[0].1]);
    git(&folder.path, &["checkout", "-q", "plan-174"]);
    let left = git_text(&folder.path, &["rev-parse", "HEAD"]).trim().to_string();
    assert_ne!(left, done[0].1);
    file_on_ref(
        &folder.path,
        "174",
        &format!("{}# again\n", BARE_ISSUE.replace("{issue}", "174")),
    );
    let (before, branches_before) = (held(&folder.path), branches(&folder.path));
    let run = wb(&folder.path, &["accept", "174"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(held(&folder.path), before);
    assert_eq!(branches(&folder.path), branches_before);

    let run = wb(&folder.path, &["accept", "174"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(finished_commit(&folder.path), Some(done[0].1.clone()));
    assert_eq!(held(&folder.path), before);
    assert_eq!(branches(&folder.path), branches_before);
}

#[test]
fn test_WB_REVERT_19_an_acceptance_made_in_the_same_second_as_the_one_before_is_the_newest() {
    // #621. The test above, with the acceptance of the edited file made by hand as `wb accept` makes it, but in the same
    // second as the acceptance of the set-up, as two `wb accept` on a fast machine can be. Its tag is named so that it
    // sorts before the older one's, as half of all names do. The acceptance on the later commit of the plan's ref is
    // still the newest, whatever its tag is named, so the next `wb accept` accepts the work.
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    git(&folder.path, &["checkout", "-q", "-b", "plan-174-2", &done[0].1]);
    git(&folder.path, &["checkout", "-q", "plan-174"]);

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
    assert_eq!(finished_commit(&folder.path), Some(done[0].1.clone()));
    assert_eq!(held(&folder.path), before);
    assert_eq!(branches(&folder.path), branches_before);
}

#[test]
fn test_WB_REVERT_19_a_file_named_as_the_plan_s_ref_in_the_working_tree_does_not_change_the_newest_acceptance() {
    // The review of #621. The test above, with a file in the working tree whose path is the name of the plan's ref, as a
    // session can leave: git must not read that name as a file, so the acceptance on the later commit of the ref is
    // still the newest, and the next `wb accept` accepts the work.
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    git(&folder.path, &["checkout", "-q", "-b", "plan-174-2", &done[0].1]);
    git(&folder.path, &["checkout", "-q", "plan-174"]);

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
    assert_eq!(finished_commit(&folder.path), Some(done[0].1.clone()));
}

#[test]
fn test_WB_BUILD_186_after_a_checkout_the_plan_s_file_is_accepted_with_main_checked_out_and_no_branch_moves() {
    let folder = set_up();
    let default = git_text(&folder.path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    git(&folder.path, &["checkout", "-q", &default]);
    file_on_ref(
        &folder.path,
        "174",
        &format!("{}# again\n", BARE_ISSUE.replace("{issue}", "174")),
    );
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/174"]);
    let (before, branches_before) = (held(&folder.path), branches(&folder.path));

    let run = wb(&folder.path, &["accept", "174"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!text(&run.stderr).contains("Check out"), "{}", text(&run.stderr));
    assert_eq!(held(&folder.path), before);
    assert_eq!(branches(&folder.path), branches_before);
    // The acceptance is a signed tag on the ref's commit that holds the file (#404).
    let tags = git_text(&folder.path, &["tag", "--points-at", tip.trim()]);
    assert!(!tags.trim().is_empty(), "no tag on {}", tip);
}

#[test]
fn test_WB_REVERT_23_the_end_of_a_session_that_ends_after_a_checkout_does_not_count() {
    let folder = set_up();
    let done = sessions(&folder.path, &["[stamp] tester round 1", "[stamp] coder round 1"]);
    // A reviewer's session, stamped and still running when the checkout is written.
    let reviewer = stamp_with_no_end(&folder.path, "174", "[stamp] reviewer round 1");
    assert_eq!(code(&checkout(&folder.path, &done[0].0)), Some(0));
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]).trim().to_string();
    stamps_on_ref(
        &folder.path,
        "174",
        &[&format!("[end] {}\nbranch: plan-174\nhead: {}\n", reviewer, head)],
    );
    let out = status_of(&folder.path);
    assert!(
        out.contains(&format!("next start: makes plan-174-2 from {}\n", short(&done[0].1))),
        "{}",
        out
    );
    assert!(
        out.contains("not counted: an end of a session that does not follow its own stamp"),
        "{}",
        out
    );
}
