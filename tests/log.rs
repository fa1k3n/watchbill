//! `wb log <issue>` (#177): the history of an issue in the flow, from the plan's ref and git alone. Each step is a
//! commit of `refs/watchbill/plans/<issue>` that counts (#236, #238, #327): a stamp, a marker of `wb revert`, a commit of
//! questions or of answers. The commits taken back are named by notes (#237), which are not signed, and the outcome
//! of a session is read from the lines of its start on this machine (#124). Run as a person runs it, in a repository
//! made for the test; the commits are written as the tests of the ref write them (`stamps_on_ref`).

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NOTES: &str = "refs/notes/watchbill";

/// A repository set up by `wb init --yes`, with a git identity and the keys of the test: Ada may start, accept and
/// answer.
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
    text(&run.stdout).trim().to_string()
}

fn tip(folder: &Path, issue: &str) -> String {
    git_text(folder, &["rev-parse", &format!("refs/watchbill/plans/{}", issue)])
}

fn stamp_text(role: &str, round: u32, model: &str, time: &str) -> String {
    format!(
        "[stamp] {} round {}\nmodel: {}\neffort: medium\nrevision: 0123456789abcdef0123456789abcdef\ntime: {}\n",
        role, round, model, time
    )
}

/// `wb log` as a person runs it, with a home, a config and a state folder of the test.
fn log_in(folder: &Path, state: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    let home = folder.parent().unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    let mut all = vec!["log"];
    all.extend(args);
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(&all)
        .current_dir(folder)
        .env_clear()
        .envs(env().into_iter().filter(|(name, _)| {
            !["XDG_STATE_HOME", "HOME", "XDG_CONFIG_HOME", "GIT_CONFIG_GLOBAL"].contains(&name.as_str())
        }))
        .env("XDG_STATE_HOME", state)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started");
    (text(&run.stdout), text(&run.stderr), code(&run))
}

fn log(folder: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    log_in(folder, Path::new(NO_STATE), args)
}

/// Issue 12: a tester's stamp, its questions, the answers, and a build's stamp.
fn with_history() -> (Folder, Vec<String>) {
    let folder = set_up();
    let mut commits = Vec::new();
    let messages = [
        stamp_text("tester", 1, "model-a", "2026-11-24T10:00:00Z"),
        "[questions] 12.tester q1\n\nq1: Which unit?\n".to_string(),
        "[answers] 12.tester q1>tester\n\nq1: millimetres\n".to_string(),
        stamp_text("coder", 1, "model-b", "2026-11-24T11:00:00Z"),
    ];
    for message in &messages {
        stamps_on_ref(&folder.path, "12", &[message]);
        commits.push(tip(&folder.path, "12"));
    }
    (folder, commits)
}

fn note(folder: &Path, object: &str, stamp: &str, role: &str) {
    git(
        folder,
        &[
            "notes",
            &format!("--ref={}", NOTES),
            "add",
            "-m",
            &format!("stamp: {}\nrole: {}", stamp, role),
            object,
        ],
    );
}

/// Commits on a branch of the issue, one for each subject, as a take-back leaves them, each with a note naming `stamp`.
fn commits_with_notes(folder: &Path, issue: &str, stamp: &str, role: &str, subjects: &[&str]) -> Vec<String> {
    let back = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"]);
    git(folder, &["checkout", "-q", "-b", &format!("plan-{}-work", issue)]);
    let mut commits = Vec::new();
    for subject in subjects {
        git(folder, &["commit", "-q", "--allow-empty", "-m", subject]);
        let commit = git_text(folder, &["rev-parse", "HEAD"]);
        note(folder, &commit, stamp, role);
        commits.push(commit);
    }
    git(folder, &["checkout", "-q", &back]);
    commits
}

/// Commits on a branch `plan-<branch>-work`, one for each subject, with no note, and the end of the session of `stamp`
/// on the ref of 12, `end: completed` with a line `taken back:` for each, then the lines `more` (#680).
fn taken_by_end(folder: &Path, branch: &str, stamp: &str, subjects: &[&str], more: &str) -> Vec<String> {
    let commits = taken_on(folder, branch, subjects);
    let taken: String = commits
        .iter()
        .map(|commit| format!("taken back: {}\n", commit))
        .collect();
    stamps_on_ref(
        folder,
        "12",
        &[&format!("[end] {}\nend: completed\n{}{}", stamp, taken, more)],
    );
    commits
}

/// Commits on a branch `plan-<branch>-work`, one for each subject, with no note.
fn taken_on(folder: &Path, branch: &str, subjects: &[&str]) -> Vec<String> {
    let back = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"]);
    git(folder, &["checkout", "-q", "-b", &format!("plan-{}-work", branch)]);
    let mut commits = Vec::new();
    for subject in subjects {
        git(folder, &["commit", "-q", "--allow-empty", "-m", subject]);
        commits.push(git_text(folder, &["rev-parse", "HEAD"]));
    }
    git(folder, &["checkout", "-q", &back]);
    commits
}

/// As `with_history`, with the end of the tester's session right after its stamp, as an end follows its own stamp: its
/// lines after `end: completed` are what `lines` gives for the folder and the stamp. The commits are those of
/// `with_history`, the end not among them.
fn with_tester_ended(lines: impl FnOnce(&Path, &str) -> String) -> (Folder, Vec<String>) {
    let folder = set_up();
    let mut commits = Vec::new();
    stamps_on_ref(
        &folder.path,
        "12",
        &[&stamp_text("tester", 1, "model-a", "2026-11-24T10:00:00Z")],
    );
    let stamp = tip(&folder.path, "12");
    let more = lines(&folder.path, &stamp);
    stamps_on_ref(
        &folder.path,
        "12",
        &[&format!("[end] {}\nend: completed\n{}", stamp, more)],
    );
    commits.push(stamp);
    let messages = [
        "[questions] 12.tester q1\n\nq1: Which unit?\n".to_string(),
        "[answers] 12.tester q1>tester\n\nq1: millimetres\n".to_string(),
        stamp_text("coder", 1, "model-b", "2026-11-24T11:00:00Z"),
    ];
    for message in &messages {
        stamps_on_ref(&folder.path, "12", &[message]);
        commits.push(tip(&folder.path, "12"));
    }
    (folder, commits)
}

/// The lines `taken back:` of an end, one for each commit.
fn taken_lines(commits: &[String]) -> String {
    commits
        .iter()
        .map(|commit| format!("taken back: {}\n", commit))
        .collect()
}

/// The lines of one start, as `wb start` leaves them below `state`.
fn lines_of_start(state: &Path, stamp_text: &str, role: &str, issue: &str, outcome: &str) {
    let lines = state
        .join("watchbill/sessions")
        .join(format!("2026-11-24T100000Z-{}-{}", role, issue));
    fs::create_dir_all(&lines).unwrap();
    fs::write(lines.join("stamp"), stamp_text).unwrap();
    fs::write(lines.join("outcome"), outcome).unwrap();
}

fn message_of(folder: &Path, commit: &str) -> String {
    let raw = git_text(folder, &["cat-file", "commit", commit]);
    raw.split_once("\n\n")
        .map(|(_, message)| format!("{}\n", message))
        .unwrap_or_default()
}

// ---- WB-STATUS-97: one entry for each commit that counts, oldest first, with what a stamp says ----

#[test]
fn test_WB_STATUS_97_each_commit_that_counts_is_an_entry_oldest_first() {
    let (folder, commits) = with_history();
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let at: Vec<usize> = commits
        .iter()
        .map(|commit| {
            out.find(commit.as_str())
                .unwrap_or_else(|| panic!("{} is not in {}", commit, out))
        })
        .collect();
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "not oldest first: {}", out);
    let headers: Vec<&str> = out
        .lines()
        .filter(|line| {
            !line.starts_with(' ') && line.contains(' ') && commits.iter().any(|commit| line.ends_with(commit.as_str()))
        })
        .collect();
    assert_eq!(
        headers,
        [
            format!("stamp {}", commits[0]),
            format!("questions {}", commits[1]),
            format!("answers {}", commits[2]),
            format!("stamp {}", commits[3])
        ]
    );
}

#[test]
fn test_WB_STATUS_97_a_stamp_says_its_role_round_model_effort_revision_and_time() {
    let (folder, _) = with_history();
    let (out, _, _) = log(&folder.path, &["12"]);
    let lines: Vec<&str> = out.lines().collect();
    for wanted in [
        "    Role: tester round 1",
        "    Model: model-a, effort medium",
        "    Revision: 0123456789abcdef0123456789abcdef",
        "    Time: 2026-11-24T10:00:00Z",
        "    Role: coder round 1",
        "    Model: model-b, effort medium",
        "    Time: 2026-11-24T11:00:00Z",
    ] {
        assert!(lines.contains(&wanted), "{} is not in {}", wanted, out);
    }
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("    Signed: by ada@example.org")),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_97_the_questions_and_the_answers_are_entries_that_name_what_they_ask_and_answer() {
    let (folder, _) = with_history();
    let (out, _, _) = log(&folder.path, &["12"]);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines.contains(&"    Questions: 12.tester q1"), "{}", out);
    assert!(lines.contains(&"    Answers: 12.tester q1>tester"), "{}", out);
    // What a question says counts for nothing, and is not printed.
    assert!(!out.contains("Which unit?") && !out.contains("millimetres"), "{}", out);
}

// ---- WB-STATUS-346 (was WB-STATUS-98, #680): the commits taken back; WB-STATUS-97: a marker and what it took back ----

#[test]
fn test_WB_STATUS_346_the_commits_an_end_names_are_listed_under_its_stamp_and_are_no_entry() {
    let mut taken = Vec::new();
    let (folder, commits) = with_tester_ended(|folder, _| {
        taken = taken_on(folder, "12", &["Write the first test", "Write the second test"]);
        taken_lines(&taken)
    });
    // The end of the build names its own, which are not the tester's.
    let other = taken_by_end(&folder.path, "12b", &commits[3], &["Build it"], "");
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let lines: Vec<&str> = out.lines().collect();
    let head = lines
        .iter()
        .position(|line| line.starts_with("    Taken back") && !line.starts_with("    Taken back: by"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(!lines[head].contains("note"), "{}", out);
    assert_eq!(
        lines[head + 1],
        format!("      {}  Write the first test", taken[0]),
        "{}",
        out
    );
    assert_eq!(
        lines[head + 2],
        format!("      {}  Write the second test", taken[1]),
        "{}",
        out
    );
    // Under the build's stamp, and not under the tester's.
    let build = lines
        .iter()
        .position(|line| *line == format!("stamp {}", commits[3]))
        .unwrap();
    let under_build: Vec<&&str> = lines[build + 1..]
        .iter()
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .collect();
    assert!(
        under_build
            .iter()
            .any(|line| **line == format!("      {}  Build it", other[0])),
        "{}",
        out
    );
    let tester = lines
        .iter()
        .position(|line| *line == format!("stamp {}", commits[0]))
        .unwrap();
    let under_tester: Vec<&&str> = lines[tester + 1..]
        .iter()
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .collect();
    assert!(!under_tester.iter().any(|line| line.contains("Build it")), "{}", out);
    // Not an entry: no header of its own, and the entries are as many as before.
    let entries = out
        .lines()
        .filter(|line| {
            line.starts_with("stamp ")
                || line.starts_with("questions ")
                || line.starts_with("answers ")
                || line.starts_with("marker ")
        })
        .count();
    assert_eq!(entries, 4, "{}", out);
}

#[test]
fn test_WB_STATUS_97_a_marker_says_what_it_took_back_and_what_it_took_back_says_so() {
    let (folder, commits) = with_history();
    stamps_on_ref(&folder.path, "12", &["[revert] coder round 1\n"]);
    let marker = tip(&folder.path, "12");
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines.contains(&format!("marker {}", marker).as_str()), "{}", out);
    assert!(lines.contains(&"    Role: coder round 1"), "{}", out);
    assert!(
        lines.contains(&format!("      {}  [stamp] coder round 1", commits[3]).as_str()),
        "{}",
        out
    );
    assert!(lines.iter().any(|line| line.starts_with("    Took back")), "{}", out);
    // The stamp is still in the history, said to be taken back; the tester's is not.
    let build = lines
        .iter()
        .position(|line| *line == format!("stamp {}", commits[3]))
        .unwrap();
    assert!(
        lines[build + 1..]
            .iter()
            .take_while(|line| line.starts_with(' '))
            .any(|line| line.starts_with("    Taken back: by a [revert] marker")),
        "{}",
        out
    );
    let tester = lines
        .iter()
        .position(|line| *line == format!("stamp {}", commits[0]))
        .unwrap();
    assert!(
        !lines[tester + 1..]
            .iter()
            .take_while(|line| line.starts_with(' '))
            .any(|line| line.starts_with("    Taken back: by")),
        "{}",
        out
    );
}

// ---- WB-STATUS-99: what does not count is no entry, and a ref that is not as wb writes it shows none ----

#[test]
fn test_WB_STATUS_99_a_ref_that_is_not_as_wb_writes_it_prints_no_entry_and_says_so() {
    let (folder, _) = with_history();
    unsigned_stamps_on_ref(
        &folder.path,
        "12",
        &["[stamp] coder round 2\ntime: 2026-11-24T12:00:00Z\n"],
    );
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(1), "{}", err);
    assert_eq!(out, "");
    assert!(
        err.contains("refs/watchbill/plans/12 is not as wb writes it"),
        "{}",
        err
    );
}

#[test]
fn test_WB_STATUS_99_a_stamp_of_another_issue_is_no_entry_the_others_are_printed_and_the_status_is_1() {
    let (folder, commits) = with_history();
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]);
    // The commit names issue 99 alone, and holds its job and base as `wb` writes them.
    stamps_on_ref_as_given(
        &folder.path,
        "12",
        &[&format!(
            "[stamp] coder round 2\nissue: 99\njob: none\nbase: {}\ntime: 2026-11-24T12:00:00Z\n",
            head
        )],
    );
    let strange = tip(&folder.path, "12");
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(1), "{}", err);
    assert!(!out.contains(&strange), "{}", out);
    for commit in &commits {
        assert!(out.contains(commit.as_str()), "{} is not printed: {}", commit, out);
    }
    assert!(err.contains(&format!("{} on refs/watchbill/plans/12 is not counted, and is no entry: a stamp of another plan: it names plan 99, not 12", strange)), "{}", err);
    assert!(!err.contains("not as wb writes it"), "{}", err);
}

#[test]
fn test_WB_STATUS_99_a_repository_with_no_list_of_signers_counts_nothing_prints_nothing_and_ends_with_1() {
    let (folder, _) = with_history();
    git(&folder.path, &["rm", "-q", "--", ".watchbill/signers"]);
    git(&folder.path, &["commit", "-q", "-m", "No keys"]);
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(1), "{}", err);
    assert_eq!(out, "");
    assert!(err.contains("is not counted"), "{}", err);
    assert_eq!(err.matches("is not counted").count(), 4, "{}", err);
}

#[test]
fn test_WB_STATUS_99_an_issue_with_no_ref_has_no_history_and_ends_with_1() {
    let folder = set_up();
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(1), "{}", err);
    assert_eq!(out, "");
    assert!(err.contains("refs/watchbill/plans/12 holds no commit"), "{}", err);
}

// ---- WB-STATUS-349 (was WB-STATUS-100, #680): --oneline ----

#[test]
fn test_WB_STATUS_349_oneline_gives_one_line_to_each_entry_and_no_other_word() {
    // Changed by #415: a stamp's line says how it ended from the record of its end. Changed by #680: and how long it
    // ran and how many commits were taken back, from its signed end alone, with no outcome and no note.
    let (folder, commits) = with_tester_ended(|folder, _| {
        let taken = taken_on(folder, "12", &["Write the first test"]);
        format!("{}seconds: 5\n", taken_lines(&taken))
    });
    // The end of the tester's session, the commit after its stamp.
    let end = git_text(&folder.path, &["rev-parse", &format!("{}^", commits[1])]);
    stamps_on_ref(&folder.path, "12", &["[revert] coder round 1\n"]);
    let marker = tip(&folder.path, "12");
    let (out, err, status) = log(&folder.path, &["--oneline", "12"]);
    assert_eq!(status, Some(0), "{}", err);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 6, "{}", out);
    assert_eq!(lines[0], format!("{} stamp tester round 1, model model-a, effort medium, revision 0123456789ab, time 2026-11-24T10:00:00Z, ended completed, ran 5 seconds, 1 commit taken back", &commits[0][..12]));
    assert!(
        lines[1].starts_with(&format!("{} end of {}, completed", &end[..12], &commits[0][..12])),
        "{}",
        out
    );
    assert_eq!(lines[2], format!("{} questions 12.tester q1", &commits[1][..12]));
    assert_eq!(lines[3], format!("{} answers 12.tester q1>tester", &commits[2][..12]));
    assert!(
        lines[4].starts_with(&format!("{} stamp coder round 1,", &commits[3][..12]))
            && lines[4].contains("taken back by a [revert] marker"),
        "{}",
        out
    );
    assert_eq!(lines[5], format!("{} marker coder round 1, took back 1", &marker[..12]));
    assert!(!out.contains("outcome") && !out.contains("notes"), "{}", out);
    // The options come in either order.
    let (again, _, _) = log(&folder.path, &["12", "--oneline"]);
    assert_eq!(again, out);
}

#[test]
fn test_WB_STATUS_349_oneline_gives_the_end_alone_of_a_session_and_no_outcome() {
    let (folder, commits) = with_tester_ended(|_, _| "seconds: 7\n".to_string());
    let state = folder_named("state");
    lines_of_start(
        &state.path,
        &message_of(&folder.path, &commits[0]),
        "tester",
        "12",
        "outcome: ended\nstatus: 0\nseconds: 5\nmessage: a long diagnostic\n",
    );
    let (out, err, status) = log_in(&folder.path, &state.path, &["--oneline", "12"]);
    assert_eq!(status, Some(0), "{}", err);
    let first = out.lines().next().unwrap();
    assert!(first.ends_with(", ended completed, ran 7 seconds"), "{}", first);
    assert!(
        !first.contains("diagnostic") && !first.contains("status") && !first.contains("outcome"),
        "{}",
        first
    );
}

// ---- WB-STATUS-97: a needs_person commit is an entry ----

fn with_needs_person() -> (Folder, Vec<String>) {
    let (folder, mut commits) = with_history();
    stamps_on_ref(
        &folder.path,
        "12",
        &["[needs_person] 12.coder\n\nThe  part is\nnot there.\n"],
    );
    commits.push(tip(&folder.path, "12"));
    (folder, commits)
}

#[test]
fn test_WB_STATUS_97_a_needs_person_commit_that_counts_is_an_entry_with_its_role_and_its_reason() {
    let (folder, commits) = with_needs_person();
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let lines: Vec<&str> = out.lines().collect();
    let at = lines
        .iter()
        .position(|line| *line == format!("needs_person {}", commits[4]))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(
        out.find(&commits[3]).unwrap() < out.find(&commits[4]).unwrap(),
        "{}",
        out
    );
    assert_eq!(lines[at + 1], "    Role: coder", "{}", out);
    assert_eq!(lines[at + 2], "    Reason: The part is not there.", "{}", out);
    assert!(lines[at + 3].starts_with("    Signed: by ada@example.org"), "{}", out);
    let (one, _, _) = log(&folder.path, &["--oneline", "12"]);
    assert_eq!(
        one.lines().last().unwrap(),
        format!(
            "{} needs_person coder, reason The part is not there.",
            &commits[4][..12]
        ),
        "{}",
        one
    );
}

#[test]
fn test_WB_STATUS_97_a_marker_lists_and_counts_only_entries_that_are_printed() {
    let (folder, commits) = with_needs_person();
    stamps_on_ref(&folder.path, "12", &["[revert] coder round 1\n"]);
    let marker = tip(&folder.path, "12");
    let (out, _, _) = log(&folder.path, &["12"]);
    assert!(out.contains("    Took back 2:"), "{}", out);
    assert!(
        out.contains(&format!("      {}  [needs_person] 12.coder", commits[4])),
        "{}",
        out
    );
    let (one, _, _) = log(&folder.path, &["--oneline", "12"]);
    assert!(
        one.lines()
            .any(|line| line == format!("{} marker coder round 1, took back 2", &marker[..12])),
        "{}",
        one
    );
    assert!(
        one.lines().any(
            |line| line.starts_with(&format!("{} needs_person coder", &commits[4][..12]))
                && line.ends_with("taken back by a [revert] marker")
        ),
        "{}",
        one
    );
}

#[test]
fn test_WB_STATUS_97_a_reason_is_cut_after_the_escape_and_never_inside_one() {
    let folder = set_up();
    let model = format!("{}\u{1b}[31m", "a".repeat(198));
    stamps_on_ref(
        &folder.path,
        "12",
        &[&format!(
            "[stamp] coder round 1\nmodel: {}\neffort: medium\ntime: 2026-11-24T10:00:00Z\n",
            model
        )],
    );
    stamps_on_ref(
        &folder.path,
        "12",
        &[&format!("[needs_person] 12.coder\n\n{}\u{1b}[31m\n", "b".repeat(198))],
    );
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    for prefix in ["    Model: ", "    Reason: "] {
        let line = out
            .lines()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_else(|| panic!("{}", out));
        assert!(!line.contains("\\u"), "cut inside an escape: {}", line);
        assert!(!line.contains('\u{1b}'), "{}", line);
        assert!(line.contains("..."), "{}", line);
    }
}

// ---- WB-STATUS-346 (was WB-STATUS-98, #680): Not from Base ----

#[test]
fn test_WB_STATUS_346_a_commit_the_end_names_that_does_not_descend_from_the_base_is_marked_in_both_forms() {
    let mut orphan = String::new();
    let (folder, _) = with_tester_ended(|folder, _| {
        let base = git_text(folder, &["rev-parse", "HEAD"]);
        let tree = git_text(folder, &["rev-parse", &format!("{}^{{tree}}", base)]);
        orphan = git_text(folder, &["commit-tree", &tree, "-m", "Not the session's"]);
        format!("taken back: {}\n", orphan)
    });
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert!(
        out.lines()
            .any(|line| line == format!("      {}  Not the session's", orphan)),
        "{}",
        out
    );
    assert!(
        out.lines().any(|line| line
            == format!(
                "    Not from Base: {}, a commit that does not descend from Base",
                orphan
            )),
        "{}",
        out
    );
    let (one, _, _) = log(&folder.path, &["--oneline", "12"]);
    assert!(one.lines().next().unwrap().contains(", 1 not from Base"), "{}", one);
    // A session whose commits all descend from the base has none.
    let (other, _) = with_history();
    let build = tip(&other.path, "12");
    taken_by_end(&other.path, "12", &build, &["Build it"], "");
    let (out, _, _) = log(&other.path, &["12"]);
    assert!(!out.contains("Not from Base"), "{}", out);
}

// ---- WB-STATUS-97: a marker that took back nothing says so ----

#[test]
fn test_WB_STATUS_97_a_marker_that_took_back_nothing_says_so_in_plain_words() {
    let (folder, _) = with_history();
    stamps_on_ref(&folder.path, "12", &["[revert] tester round 9\n"]);
    let marker = tip(&folder.path, "12");
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert!(
        out.lines()
            .any(|line| line == "    Took back: nothing, no [stamp] tester round 9 before it"),
        "{}",
        out
    );
    assert!(!out.contains("Took back 0"), "{}", out);
    let (one, _, _) = log(&folder.path, &["--oneline", "12"]);
    assert_eq!(
        one.lines().last().unwrap(),
        format!("{} marker tester round 9, took back nothing", &marker[..12]),
        "{}",
        one
    );
}

// ---- WB-STATUS-97: the role of a needs_person commit on an issue whose name holds a dot ----

#[test]
fn test_WB_STATUS_97_the_role_of_a_needs_person_commit_is_read_after_the_whole_name_of_the_issue() {
    let folder = set_up();
    stamps_on_ref(
        &folder.path,
        "1.2",
        &["[stamp] coder round 1\ntime: 2026-11-24T10:00:00Z\n"],
    );
    stamps_on_ref(&folder.path, "1.2", &["[needs_person] 1.2\n\nThe plan is unclear.\n"]);
    let planner = tip(&folder.path, "1.2");
    stamps_on_ref(
        &folder.path,
        "1.2",
        &["[needs_person] 1.2.coder\n\nThe part is not there.\n"],
    );
    let build = tip(&folder.path, "1.2");
    let (out, err, status) = log(&folder.path, &["1.2"]);
    assert_eq!(status, Some(0), "{}", err);
    let lines: Vec<&str> = out.lines().collect();
    let at = lines
        .iter()
        .position(|line| *line == format!("needs_person {}", planner))
        .unwrap_or_else(|| panic!("{}", out));
    assert_eq!(lines[at + 1], "    Reason: The plan is unclear.", "{}", out);
    let at = lines
        .iter()
        .position(|line| *line == format!("needs_person {}", build))
        .unwrap();
    assert_eq!(lines[at + 1], "    Role: coder", "{}", out);
    let (one, _, _) = log(&folder.path, &["--oneline", "1.2"]);
    assert!(
        one.lines()
            .any(|line| line == format!("{} needs_person, reason The plan is unclear.", &planner[..12])),
        "{}",
        one
    );
    assert!(
        one.lines()
            .any(|line| line == format!("{} needs_person coder, reason The part is not there.", &build[..12])),
        "{}",
        one
    );
}

// ---- WB-STATUS-97: what a marker that took back nothing says is true of each case ----

#[test]
fn test_WB_STATUS_97_a_second_marker_for_a_stamp_already_taken_back_says_by_which() {
    let (folder, _) = with_history();
    stamps_on_ref(&folder.path, "12", &["[revert] coder round 1\n"]);
    let first = tip(&folder.path, "12");
    stamps_on_ref(&folder.path, "12", &["[revert] coder round 1\n"]);
    let second = tip(&folder.path, "12");
    let (out, _, _) = log(&folder.path, &["12"]);
    assert!(
        out.lines().any(|line| line
            == format!(
                "    Took back: nothing more, [stamp] coder round 1 is already taken back by {}",
                first
            )),
        "{}",
        out
    );
    let (one, _, _) = log(&folder.path, &["--oneline", "12"]);
    assert!(
        one.lines().any(|line| line
            == format!(
                "{} marker coder round 1, took back nothing more, already taken back by {}",
                &second[..12],
                &first[..12]
            )),
        "{}",
        one
    );
}

#[test]
fn test_WB_STATUS_97_a_marker_of_the_planner_says_it_takes_nothing_back() {
    let folder = set_up();
    stamps_on_ref(
        &folder.path,
        "12",
        &[
            "[stamp] planner round 1\ntime: 2026-11-24T10:00:00Z\n",
            "[revert] planner round 1\n",
        ],
    );
    let marker = tip(&folder.path, "12");
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert!(
        out.lines()
            .any(|line| line == "    Took back: nothing, a planner's marker takes nothing back"),
        "{}",
        out
    );
    let (one, _, _) = log(&folder.path, &["--oneline", "12"]);
    assert_eq!(
        one.lines().last().unwrap(),
        format!(
            "{} marker planner round 1, took back nothing, a planner's marker takes nothing back",
            &marker[..12]
        ),
        "{}",
        one
    );
}

// ---- WB-STATUS-101: it only reads ----

fn tree(folder: &Path) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(path) = todo.pop() {
        for entry in fs::read_dir(&path).unwrap() {
            let entry = entry.unwrap();
            let meta = entry.metadata().unwrap();
            if meta.is_dir() {
                todo.push(entry.path());
            } else {
                found.push((entry.path().display().to_string(), meta.len()));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn test_WB_STATUS_101_it_writes_nothing() {
    let (folder, commits) = with_history();
    commits_with_notes(&folder.path, "12", &commits[0], "tester", &["Write the first test"]);
    let state = folder_named("state");
    lines_of_start(
        &state.path,
        &message_of(&folder.path, &commits[0]),
        "tester",
        "12",
        "outcome: ended\nstatus: 0\nseconds: 5\n",
    );
    let before = (
        tree(&folder.path),
        tree(&state.path),
        git_text(&folder.path, &["for-each-ref"]),
        git_text(&folder.path, &["reflog"]),
    );
    for args in [&["12"][..], &["--oneline", "12"][..], &["13"][..], &[][..]] {
        let (_, err, _) = log_in(&folder.path, &state.path, args);
        assert!(!err.contains("panicked"), "{}", err);
    }
    let after = (
        tree(&folder.path),
        tree(&state.path),
        git_text(&folder.path, &["for-each-ref"]),
        git_text(&folder.path, &["reflog"]),
    );
    assert!(before == after, "a file, a ref or a reflog entry was written");
}

#[test]
fn test_WB_STATUS_101_it_asks_nothing_of_the_network_and_nothing_of_a_tracker() {
    let (folder, _) = with_history();
    let (without, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let bare = folder.path.parent().unwrap().join("origin.git");
    git(&folder.path, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    let mark = folder.path.parent().unwrap().join("asked");
    let program = folder.path.parent().unwrap().join("serve");
    fs::write(&program, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", mark.display())).unwrap();
    fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    git(&folder.path, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git(
        &folder.path,
        &["config", "remote.origin.uploadpack", program.to_str().unwrap()],
    );
    git(
        &folder.path,
        &["config", "remote.origin.receivepack", program.to_str().unwrap()],
    );
    let (with, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert_eq!(without, with);
    assert!(!mark.exists(), "origin was asked something");
    let source = fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/log.rs")).unwrap();
    let code: String = source
        .lines()
        .take_while(|line| !line.starts_with("#[cfg(test)]"))
        .collect::<Vec<_>>()
        .join("\n");
    for word in [
        "TcpStream",
        "UdpSocket",
        "curl",
        "fetch\"",
        "ls-remote",
        "\"push\"",
        "\"pull\"",
        "ssh\"",
        "issue_comments",
        "pattern_of",
    ] {
        assert!(!code.contains(word), "src/log.rs names {}", word);
    }
}

#[test]
fn test_WB_STATUS_101_the_git_it_runs_reads_no_replace_ref_and_no_lazy_fetch() {
    let source = fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/log.rs")).unwrap();
    let code: String = source
        .lines()
        .take_while(|line| !line.starts_with("#[cfg(test)]"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("Command::new"),
        "src/log.rs runs a process itself, not through signers::git"
    );
    assert!(
        code.contains("stamps::read"),
        "src/log.rs reads the ref through stamps::read"
    );
}

// ---- WB-STATUS-102: used wrongly, and not set up ----

#[test]
fn test_WB_STATUS_102_a_command_used_wrongly_ends_with_2_and_prints_nothing_to_standard_output() {
    let (folder, _) = with_history();
    for args in [
        &[][..],
        &["12", "13"][..],
        &["--oneline"][..],
        &["--oneline", "--oneline", "12"][..],
        &["-q", "--quiet", "12"][..],
        &["--nothing", "12"][..],
        &[".hidden"][..],
        &["a/b"][..],
    ] {
        let (out, err, status) = log(&folder.path, args);
        assert_eq!(status, Some(2), "{:?}: {}", args, err);
        assert_eq!(out, "", "{:?}", args);
        assert!(err.starts_with("wb log: "), "{:?}: {}", args, err);
    }
}

#[test]
fn test_WB_STATUS_102_quiet_is_taken_and_changes_nothing() {
    let (folder, _) = with_history();
    let (loud, _, _) = log(&folder.path, &["12"]);
    let (quiet, err, status) = log(&folder.path, &["-q", "12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert_eq!(loud, quiet);
}

#[test]
fn test_WB_STATUS_102_a_folder_that_is_not_in_a_repository_or_not_set_up_ends_with_2() {
    let plain = folder();
    let (out, err, status) = log(&plain.path, &["12"]);
    assert_eq!((status, out.as_str()), (Some(2), ""), "{}", err);
    assert!(err.contains("not in a git repository"), "{}", err);
    let bare = repository(None);
    git(&bare.path, &["config", "user.name", "Ada Lovelace"]);
    git(&bare.path, &["config", "user.email", "ada@example.org"]);
    git(&bare.path, &["commit", "-q", "--allow-empty", "-m", "Nothing"]);
    let (out, err, status) = log(&bare.path, &["12"]);
    assert_eq!((status, out.as_str()), (Some(2), ""), "{}", err);
    assert!(err.contains("wb log: ") && err.contains("not set up"), "{}", err);
}

#[test]
fn test_WB_STATUS_102_the_help_of_log_gives_its_usage_and_it_is_no_longer_planned() {
    let folder = folder();
    let run = wb(&folder.path, &["help", "log"], "");
    assert_eq!(code(&run), Some(0));
    let out = text(&run.stdout);
    assert!(out.contains("wb log <plan> [--oneline]"), "{}", out);
    assert!(!out.contains("planned"), "{}", out);
}

// ---- WB-ROLE-308: what was written under the old names of the roles is not read as the new (#656) ----

#[test]
fn test_WB_ROLE_308_a_stamp_under_an_old_name_is_not_shown_by_wb_log_as_the_new_role_s() {
    let folder = set_up();
    for message in [
        stamp_text("tester", 1, "model-a", "2026-11-24T10:00:00Z"),
        stamp_text("build", 1, "model-b", "2026-11-24T11:00:00Z"),
        "[answers] 12.build q1>build\n\nq1: millimetres\n".to_string(),
        stamp_text("review", 1, "model-c", "2026-11-24T12:00:00Z"),
    ] {
        stamps_on_ref(&folder.path, "12", &[&message]);
    }
    let (out, _, _) = log(&folder.path, &["12"]);
    assert!(out.contains("    Role: tester round 1"), "{}", out);
    for never in ["Role: coder", "Role: reviewer", ">coder"] {
        assert!(!out.contains(never), "{} is in {}", never, out);
    }
    let (out, _, _) = log(&folder.path, &["12", "--oneline"]);
    assert!(out.contains("stamp tester round 1"), "{}", out);
    for never in ["stamp coder", "stamp reviewer"] {
        assert!(!out.contains(never), "{} is in {}", never, out);
    }
    // A needs_person under an old name is no needs_person of a role: the ref is not as `wb` writes it, and nothing on
    // it is shown as the reviewer's.
    stamps_on_ref(
        &folder.path,
        "12",
        &["[needs_person] 12.review\n\nThe reviewer cannot tell.\n"],
    );
    let (out, err, status) = log(&folder.path, &["12", "--oneline"]);
    assert_eq!(status, Some(1), "{}{}", out, err);
    assert!(
        err.contains("is not as wb writes it") && err.contains("needs_person"),
        "{}",
        err
    );
    assert!(!out.contains("needs_person reviewer"), "{}", out);
}

// ---- #553 (WB-ANSWER-61): wb log shows the amended answer, marked, and the answer that took its place ----

#[test]
fn test_WB_ANSWER_61_log_shows_both_answers_and_marks_the_amended_one() {
    let (folder, _) = with_history();
    let run = wb(
        &folder.path,
        &["answer", "12", "--amend", "tester.q1", "centimetres"],
        "",
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));

    let (out, _, status) = log(&folder.path, &["12"]);

    assert_eq!(status, Some(0), "{}", out);
    let answers: Vec<&str> = out.lines().filter(|line| line.starts_with("    Answers: ")).collect();
    assert_eq!(answers.len(), 2, "{}", out);
    assert_eq!(
        answers.iter().filter(|line| line.contains("amended")).count(),
        1,
        "only the answer taken the place of is marked: {}",
        out
    );
}

// ---- #415: how a session ended is read from the record of its end on the plan's ref ----
//
// `wb start` writes the end as a line `end: <word>` in the commit `[end] <the stamp's hash>` (#366, reading 1 of #415).
// `wb log` says it under the stamp as a line `Ended: <word>`, as the acceptance test of WB-STORY-5 reads it; a stamp
// with no end that counts is `Ended: unknown`. The lines a start leaves on its machine stay, as diagnostics.

/// A stamp of `role` round `round` on the ref of 12, and its end with `word` where one is given: the stamp's commit.
fn session_ended(folder: &Path, role: &str, round: u32, time: &str, word: Option<&str>) -> String {
    stamps_on_ref(folder, "12", &[&stamp_text(role, round, "model-a", time)]);
    let stamp = tip(folder, "12");
    if let Some(word) = word {
        stamps_on_ref(folder, "12", &[&format!("[end] {}\nend: {}\n", stamp, word)]);
    }
    stamp
}

/// The lines of the entry of the stamp `stamp` in what `wb log` wrote: its header and the indented lines under it.
fn entry_of<'a>(out: &'a str, stamp: &str) -> Vec<&'a str> {
    let header = format!("stamp {}", stamp);
    out.lines()
        .skip_while(|line| *line != header)
        .enumerate()
        .take_while(|(at, line)| *at == 0 || line.starts_with(' '))
        .map(|(_, line)| line)
        .collect()
}

/// Whether the entry of `stamp` has a line `Ended: <word>`.
fn ended_says(out: &str, stamp: &str, word: &str) -> bool {
    entry_of(out, stamp)
        .iter()
        .any(|line| line.trim() == format!("Ended: {}", word))
}

#[test]
fn test_WB_STATUS_181_log_says_how_each_session_ended_from_the_record_of_its_end() {
    let folder = set_up();
    let words = ["completed", "failed", "cancelled", "interrupted"];
    let stamps: Vec<String> = words
        .iter()
        .enumerate()
        .map(|(at, word)| {
            session_ended(
                &folder.path,
                "tester",
                at as u32 + 1,
                "2026-11-24T10:00:00Z",
                Some(word),
            )
        })
        .collect();
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    for (stamp, word) in stamps.iter().zip(words) {
        assert!(ended_says(&out, stamp, word), "{} is not {} in {}", stamp, word, out);
    }
}

#[test]
fn test_WB_BUILD_217_an_end_whose_line_is_not_end_colon_space_and_one_word_is_unknown() {
    // The review of #635 (note 3): the line is read as `wb start` writes it, `end: <word>`, and nothing looser.
    let folder = set_up();
    let mut stamps = Vec::new();
    for (round, line) in ["end:completed", "end:  completed"].iter().enumerate() {
        stamps_on_ref(
            &folder.path,
            "12",
            &[&stamp_text(
                "tester",
                round as u32 + 1,
                "model-a",
                "2026-11-24T10:00:00Z",
            )],
        );
        let stamp = tip(&folder.path, "12");
        stamps_on_ref(&folder.path, "12", &[&format!("[end] {}\n{}\n", stamp, line)]);
        stamps.push(stamp);
    }
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    for stamp in &stamps {
        assert!(ended_says(&out, stamp, "unknown"), "{} in {}", stamp, out);
    }
}

#[test]
fn test_WB_STATUS_182_log_says_unknown_of_a_stamp_with_no_end_and_never_that_it_completed() {
    let folder = set_up();
    let ended = session_ended(&folder.path, "tester", 1, "2026-11-24T10:00:00Z", Some("completed"));
    let open = session_ended(&folder.path, "coder", 1, "2026-11-24T11:00:00Z", None);
    // The lines of its start on this machine say it ended with 0: they are diagnostics, and decide nothing.
    let state = folder_named("state");
    lines_of_start(
        &state.path,
        &message_of(&folder.path, &open),
        "coder",
        "12",
        "outcome: ended\nstatus: 0\nseconds: 5\n",
    );
    let (out, err, status) = log_in(&folder.path, &state.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert!(ended_says(&out, &ended, "completed"), "{}", out);
    assert!(ended_says(&out, &open, "unknown"), "{}", out);
    assert!(!ended_says(&out, &open, "completed"), "{}", out);
}

#[test]
fn test_WB_STATUS_184_log_on_a_clone_with_no_lines_of_the_starts_says_the_same_ends() {
    let folder = set_up();
    let first = session_ended(&folder.path, "tester", 1, "2026-11-24T10:00:00Z", Some("completed"));
    let second = session_ended(&folder.path, "coder", 1, "2026-11-24T11:00:00Z", Some("interrupted"));
    let state = folder_named("state");
    lines_of_start(
        &state.path,
        &message_of(&folder.path, &first),
        "tester",
        "12",
        "outcome: ended\nstatus: 0\nseconds: 5\n",
    );
    let (here, err, status) = log_in(&folder.path, &state.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);

    // A clone, with the plans' refs fetched, and no lines of any start.
    let clone = folder_named("clone");
    let into = clone.path.join("repo");
    git(
        &clone.path,
        &["clone", "-q", folder.path.to_str().unwrap(), into.to_str().unwrap()],
    );
    git(&into, &["fetch", "-q", "origin", "refs/watchbill/*:refs/watchbill/*"]);
    let (there, err, status) = log(&into, &["12"]);
    assert_eq!(status, Some(0), "{}", err);

    let ends = |out: &str, stamp: &str| -> Vec<String> {
        entry_of(out, stamp)
            .iter()
            .map(|line| line.trim())
            .filter(|line| ["Ended: completed", "Ended: interrupted", "Ended: unknown"].contains(line))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(ends(&here, &first), ["Ended: completed"], "{}", here);
    assert_eq!(ends(&here, &second), ["Ended: interrupted"], "{}", here);
    assert_eq!(ends(&there, &first), ends(&here, &first), "{}", there);
    assert_eq!(ends(&there, &second), ends(&here, &second), "{}", there);
}

#[test]
fn test_WB_STATUS_206_an_end_that_is_not_signed_by_a_start_key_does_not_count_and_the_session_is_never_completed() {
    // An end that is not signed with the role `start` makes the whole ref one that is not as `wb` writes it (#323):
    // nothing on it counts, the end least of all, and no session of it is said to have completed. This holds before
    // #415 too: it is the guard that the record of an end cannot be forged, not a test of new code.
    let refused = |out: &str, err: &str, stamp: &str, end: &str| {
        assert!(!ended_says(out, stamp, "completed"), "{}", out);
        assert!(!out.lines().any(|line| line.trim() == "Ended: completed"), "{}", out);
        let said = format!("{}{}", out, err);
        assert!(said.contains("not as wb writes it") && said.contains(end), "{}", said);
    };
    // Not signed at all.
    let folder = set_up();
    let stamp = session_ended(&folder.path, "tester", 1, "2026-11-24T10:00:00Z", None);
    unsigned_stamps_on_ref(&folder.path, "12", &[&format!("[end] {}\nend: completed\n", stamp)]);
    let end = tip(&folder.path, "12");
    let (out, err, _) = log(&folder.path, &["12"]);
    refused(&out, &err, &stamp, &end);

    // Signed by Bob, whose key `.watchbill/signers` holds with the role `accept` alone.
    let folder = set_up();
    let mut signers = read(&folder.path.join(".watchbill/signers"));
    signers.push_str(&format!(
        "bob@example.org roles=\"accept\" {}\n",
        test_public(&folder.path, "bob")
    ));
    put(&folder.path, ".watchbill/signers", &signers);
    git(
        &folder.path,
        &["commit", "-q", "-m", "Bob's key", "--", ".watchbill/signers"],
    );
    let stamp = session_ended(&folder.path, "tester", 1, "2026-11-24T10:00:00Z", None);
    let ada = test_key(&folder.path, "ada");
    let bob = test_key(&folder.path, "bob");
    git(&folder.path, &["config", "user.signingkey", bob.to_str().unwrap()]);
    stamps_on_ref(&folder.path, "12", &[&format!("[end] {}\nend: completed\n", stamp)]);
    git(&folder.path, &["config", "user.signingkey", ada.to_str().unwrap()]);
    let end = tip(&folder.path, "12");
    let (out, err, _) = log(&folder.path, &["12"]);
    refused(&out, &err, &stamp, &end);
}

// ---- #680: how a session ended, how long it ran and what was taken back, from its signed end alone ----

/// A stamp of `role` round 1 on the ref of 12 with the line `base:` of `HEAD`, and its end with the lines given after
/// `end: completed`: the stamp's commit and the base.
fn ended_with(folder: &Path, role: &str, lines: &str) -> (String, String) {
    let base = git_text(folder, &["rev-parse", "HEAD"]);
    let text = format!(
        "{}base: {}\n",
        stamp_text(role, 1, "model-a", "2026-11-24T10:00:00Z"),
        base
    );
    stamps_on_ref(folder, "12", &[&text]);
    let stamp = tip(folder, "12");
    stamps_on_ref(folder, "12", &[&format!("[end] {}\nend: completed\n{}", stamp, lines)]);
    (stamp, base)
}

/// Commits on a branch of the issue, one for each subject, with no note: the commits that a take-back leaves.
fn commits_with_no_note(folder: &Path, subjects: &[&str]) -> Vec<String> {
    let back = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"]);
    git(folder, &["checkout", "-q", "-b", "plan-12-work"]);
    let mut commits = Vec::new();
    for subject in subjects {
        git(folder, &["commit", "-q", "--allow-empty", "-m", subject]);
        commits.push(git_text(folder, &["rev-parse", "HEAD"]));
    }
    git(folder, &["checkout", "-q", &back]);
    commits
}

#[test]
fn test_WB_STATUS_345_log_says_the_end_and_the_run_time_from_the_signed_end_and_reads_no_outcome() {
    let folder = set_up();
    let (stamp, _) = ended_with(&folder.path, "tester", "seconds: 5\n");
    // The lines of its start on this machine say another status and another time: they are not read.
    let state = folder_named("state");
    lines_of_start(
        &state.path,
        &message_of(&folder.path, &stamp),
        "tester",
        "12",
        "outcome: ended\nstatus: 3\nseconds: 9\n",
    );
    let (out, err, status) = log_in(&folder.path, &state.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let entry = entry_of(&out, &stamp);
    assert!(entry.iter().any(|line| line.trim() == "Ended: completed"), "{}", out);
    assert!(entry.iter().any(|line| line.trim() == "Ran: 5 seconds"), "{}", out);
    assert!(!out.contains("Outcome"), "{}", out);
    assert!(!out.contains("seconds: 9") && !out.contains("status: 3"), "{}", out);

    // The same on a machine with no lines of the start.
    let (there, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert_eq!(there, out);

    // `--oneline`: the end and the run time, and no outcome.
    let (one, _, _) = log_in(&folder.path, &state.path, &["--oneline", "12"]);
    let first = one.lines().next().unwrap();
    assert!(first.contains(", ended completed, ran 5 seconds"), "{}", first);
    assert!(!first.contains("outcome"), "{}", first);
}

#[test]
fn test_WB_STATUS_345_log_says_no_run_time_where_the_signed_end_holds_none() {
    let folder = set_up();
    let (stamp, _) = ended_with(&folder.path, "tester", "");
    let state = folder_named("state");
    lines_of_start(
        &state.path,
        &message_of(&folder.path, &stamp),
        "tester",
        "12",
        "outcome: ended\nstatus: 0\nseconds: 9\n",
    );
    let (out, err, status) = log_in(&folder.path, &state.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let entry = entry_of(&out, &stamp);
    assert!(entry.iter().any(|line| line.trim() == "Ended: completed"), "{}", out);
    assert!(!entry.iter().any(|line| line.trim().starts_with("Ran:")), "{}", out);
    assert!(!out.contains("seconds: 9") && !out.contains("Outcome"), "{}", out);
}

#[test]
fn test_WB_STATUS_346_log_names_the_commits_taken_back_from_the_signed_end_with_no_note() {
    let folder = set_up();
    let taken = commits_with_no_note(&folder.path, &["Write the first test", "Write the second test"]);
    let (stamp, _) = ended_with(
        &folder.path,
        "tester",
        &format!("taken back: {}\ntaken back: {}\n", taken[0], taken[1]),
    );
    assert!(git_text(&folder.path, &["rev-parse", "--verify", "-q", NOTES]).is_empty());
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let entry = entry_of(&out, &stamp);
    let heading = entry
        .iter()
        .position(|line| line.starts_with("    Taken back") && !line.starts_with("    Taken back: by"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(!entry[heading].contains("note"), "{}", out);
    assert_eq!(
        entry[heading + 1],
        format!("      {}  Write the first test", taken[0]),
        "{}",
        out
    );
    assert_eq!(
        entry[heading + 2],
        format!("      {}  Write the second test", taken[1]),
        "{}",
        out
    );
    // Not an entry of its own.
    assert!(!out.lines().any(|line| line.starts_with(&taken[0])), "{}", out);
    // `--oneline` counts them, from the signed end.
    let (one, _, _) = log(&folder.path, &["--oneline", "12"]);
    let first = one.lines().next().unwrap();
    assert!(first.contains(", 2 commits taken back"), "{}", first);
    assert!(!first.contains("notes"), "{}", first);
}

#[test]
fn test_WB_STATUS_346_a_note_names_nothing_for_log() {
    // A note that names the stamp, as a `wb` before #680 wrote one, or as anyone can: `wb log` reads none.
    let folder = set_up();
    let (stamp, _) = ended_with(&folder.path, "tester", "");
    let noted = commits_with_notes(&folder.path, "12", &stamp, "tester", &["Named by a note"]);
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    assert!(!out.contains(&noted[0]) && !out.contains("Named by a note"), "{}", out);
    assert!(!out.contains(NOTES), "{}", out);
}

#[test]
fn test_WB_STATUS_346_a_commit_the_end_names_that_does_not_descend_from_the_base_is_marked() {
    let folder = set_up();
    let base = git_text(&folder.path, &["rev-parse", "HEAD"]);
    let tree = git_text(&folder.path, &["rev-parse", &format!("{}^{{tree}}", base)]);
    let orphan = git_text(&folder.path, &["commit-tree", &tree, "-m", "Not the session's"]);
    let (stamp, _) = ended_with(&folder.path, "tester", &format!("taken back: {}\n", orphan));
    let (out, err, status) = log(&folder.path, &["12"]);
    assert_eq!(status, Some(0), "{}", err);
    let entry = entry_of(&out, &stamp);
    assert!(
        entry.contains(&format!("      {}  Not the session's", orphan).as_str()),
        "{}",
        out
    );
    assert!(
        entry.contains(
            &format!(
                "    Not from Base: {}, a commit that does not descend from Base",
                orphan
            )
            .as_str()
        ),
        "{}",
        out
    );
}

// ---- #380: `wb log <plan> --format json`, the history as JSON lines (format 1, #378) ----
//
// WB-STATUS-141: one object to an entry, oldest first. WB-STATUS-142: `json` alone. 380-log-json.3: the fields the text
// form says. WB-STATUS-143: a commit that does not count is a `not_counted` line. WB-STATUS-144: README and man page.
// 380-log-json.7: the completion. 380-log-json.8: the model lists `log` among the JSON forms.
// WB-STATUS-145 and the example files of 380-log-json.8 wait for the names of the fields (question q1).

use common::json::{self, Json};

fn kinds(lines: &[Json]) -> Vec<&str> {
    lines
        .iter()
        .map(|line| line.at("kind").as_str().unwrap_or_else(|| panic!("no kind in {:?}", line)))
        .collect()
}

/// `with_needs_person`, then a marker of `wb revert` for the coder's round 1: the five kinds the issue names. The
/// commits in order, the marker last.
fn with_all_five() -> (Folder, Vec<String>) {
    let (folder, mut commits) = with_needs_person();
    stamps_on_ref(&folder.path, "12", &["[revert] coder round 1\n"]);
    commits.push(tip(&folder.path, "12"));
    (folder, commits)
}

#[test]
fn test_WB_STATUS_141_a_plan_gives_one_object_to_an_entry_each_with_format_1_and_its_kind_oldest_first() {
    let (folder, commits) = with_all_five();
    let (out, err, status) = log(&folder.path, &["12", "--format", "json"]);
    assert_eq!(status, Some(0), "{}", err);
    assert_eq!(err, "");
    let lines = json::lines(&out);
    assert_eq!(
        kinds(&lines),
        ["stamp", "question", "answer", "stamp", "needs_person", "revert"],
        "{}",
        out
    );
    for line in &lines {
        assert_eq!(line.at("format").as_u64(), Some(1), "{:?}", line);
    }
    // Oldest first: the line of each commit holds its hash, in the order the commits were made.
    for (line, commit) in out.lines().zip(&commits) {
        assert!(line.contains(commit.as_str()), "{} is not in {}", commit, line);
    }
}

#[test]
fn test_WB_STATUS_141_one_line_for_every_entry_the_text_form_prints_and_nothing_else_on_standard_output() {
    let (folder, _) = with_all_five();
    let (text_form, _, _) = log(&folder.path, &["12"]);
    let entries = text_form
        .lines()
        .filter(|line| {
            ["stamp ", "questions ", "answers ", "needs_person ", "marker "]
                .iter()
                .any(|word| line.starts_with(word))
        })
        .count();
    assert_eq!(entries, 6, "{}", text_form);
    let (out, _, _) = log(&folder.path, &["12", "--format", "json"]);
    assert_eq!(out.lines().count(), entries, "{}", out);
    // `json::lines` fails on a line that is no JSON object, and on a last line with no line feed.
    assert_eq!(json::lines(&out).len(), entries);
    // The commits taken back by an end are no entry in the text form, so no line in this one.
    let (ended, _) = with_tester_ended(|folder, _| {
        taken_lines(&taken_on(folder, "12", &["Write the first test"]))
    });
    let (text_form, _, _) = log(&ended.path, &["12"]);
    let (out, _, _) = log(&ended.path, &["12", "--format", "json"]);
    let wanted = text_form
        .lines()
        .filter(|line| {
            ["stamp ", "questions ", "answers ", "needs_person ", "marker "]
                .iter()
                .any(|word| line.starts_with(word))
        })
        .count();
    assert_eq!(out.lines().count(), wanted, "{}", out);
}

#[test]
fn test_WB_STATUS_142_log_takes_json_alone_and_any_other_value_or_oneline_ends_with_2_and_prints_nothing() {
    // A guard: before #380 the flag was unknown and ended with 2; it still has to.
    let (folder, _) = with_history();
    for args in [
        vec!["12", "--format", "yaml"],
        vec!["12", "--format", "JSON"],
        vec!["12", "--format", "text"],
        vec!["12", "--format", ""],
        vec!["12", "--format=yaml"],
        vec!["12", "--format", "json", "--oneline"],
        vec!["12", "--oneline", "--format", "json"],
        vec!["12", "--format=json", "--oneline"],
    ] {
        let (out, _, status) = log(&folder.path, &args);
        assert_eq!(status, Some(2), "{:?}", args);
        assert_eq!(out, "", "{:?}", args);
    }
}

#[test]
fn test_WB_STATUS_142_json_is_taken_both_ways_and_ends_with_the_status_of_the_text_form() {
    let (folder, _) = with_history();
    let (text_form, _, text_status) = log(&folder.path, &["12"]);
    assert_eq!(text_status, Some(0));
    assert!(!text_form.is_empty());
    let (spaced, err, spaced_status) = log(&folder.path, &["12", "--format", "json"]);
    assert_eq!(spaced_status, Some(0), "{}", err);
    assert!(!spaced.is_empty());
    let (joined, _, joined_status) = log(&folder.path, &["12", "--format=json"]);
    assert_eq!(joined_status, Some(0));
    assert_eq!(joined, spaced);
    let (before, _, before_status) = log(&folder.path, &["--format", "json", "12"]);
    assert_eq!(before_status, Some(0));
    assert_eq!(before, spaced);
    // `-q` is taken and changes nothing.
    let (quiet, _, quiet_status) = log(&folder.path, &["12", "--format", "json", "-q"]);
    assert_eq!(quiet_status, Some(0));
    assert_eq!(quiet, spaced);

    // A plan with no ref: 1 as the text form, nothing on standard output.
    let (none_out, none_err, none_status) = log(&folder.path, &["99", "--format", "json"]);
    let (text_out, text_err, text_none) = log(&folder.path, &["99"]);
    assert_eq!(text_none, Some(1));
    assert_eq!(none_status, Some(1), "{}", none_err);
    assert_eq!((none_out.as_str(), none_err.as_str()), ("", text_err.as_str()), "{}", text_out);
}

#[test]
fn test_380_log_json_3_a_line_says_the_role_round_model_effort_revision_and_time_of_its_entry() {
    let (folder, commits) = with_all_five();
    let (out, err, status) = log(&folder.path, &["12", "--format", "json"]);
    assert_eq!(status, Some(0), "{}", err);
    let lines = json::lines(&out);
    let strings = |line: &Json, keys: &[&str]| -> Vec<String> {
        keys.iter()
            .map(|key| line.at(key).as_str().unwrap_or_else(|| panic!("{} in {:?}", key, line)).to_string())
            .collect()
    };
    let keys = ["role", "model", "effort", "revision", "time"];
    assert_eq!(
        strings(&lines[0], &keys),
        ["tester", "model-a", "medium", "0123456789abcdef0123456789abcdef", "2026-11-24T10:00:00Z"],
        "{}",
        out
    );
    assert_eq!(lines[0].at("round").as_u64(), Some(1));
    assert_eq!(
        strings(&lines[3], &keys),
        ["coder", "model-b", "medium", "0123456789abcdef0123456789abcdef", "2026-11-24T11:00:00Z"],
        "{}",
        out
    );
    assert_eq!(lines[3].at("round").as_u64(), Some(1));
    // A marker keeps its role and round; a needs_person commit its role.
    assert_eq!(lines[5].at("role").as_str(), Some("coder"), "{}", out);
    assert_eq!(lines[5].at("round").as_u64(), Some(1), "{}", out);
    assert_eq!(lines[4].at("role").as_str(), Some("coder"), "{}", out);
    assert!(out.lines().nth(5).unwrap().contains(&commits[5]));
    // The form has no separate list of rounds.
    assert!(lines.iter().all(|line| line.get("rounds").is_none()), "{}", out);
}

#[test]
fn test_WB_STATUS_143_a_commit_that_does_not_count_is_a_not_counted_line_in_its_place_and_is_said_on_standard_error() {
    let (folder, commits) = with_history();
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]);
    stamps_on_ref_as_given(
        &folder.path,
        "12",
        &[&format!(
            "[stamp] coder round 2\nissue: 99\njob: none\nbase: {}\ntime: 2026-11-24T12:00:00Z\n",
            head
        )],
    );
    let strange = tip(&folder.path, "12");
    stamps_on_ref(
        &folder.path,
        "12",
        &[&stamp_text("coder", 3, "model-b", "2026-11-24T13:00:00Z")],
    );
    let later = tip(&folder.path, "12");
    let (text_form, text_err, text_status) = log(&folder.path, &["12"]);
    assert_eq!(text_status, Some(1), "{}", text_err);
    assert!(text_form.contains(&later), "the text form does not print the later stamp: {}", text_form);
    let (out, err, status) = log(&folder.path, &["12", "--format", "json"]);
    assert_eq!(status, Some(1), "{}", err);
    let lines = json::lines(&out);
    assert_eq!(
        kinds(&lines),
        ["stamp", "question", "answer", "stamp", "not_counted", "stamp"],
        "{}",
        out
    );
    for line in &lines {
        assert_eq!(line.at("format").as_u64(), Some(1));
    }
    let rows: Vec<&str> = out.lines().collect();
    for (row, commit) in rows.iter().zip(commits.iter().chain([&strange, &later])) {
        assert!(row.contains(commit.as_str()), "{} is not in {}", commit, row);
    }
    // `wb`'s reason is in the line, and the same words are on standard error as in the text form.
    assert!(rows[4].contains("a stamp of another plan: it names plan 99, not 12"), "{}", rows[4]);
    assert_eq!(err, text_err);
    let said = format!("{} on refs/watchbill/plans/12 is not counted, and is no entry", strange);
    assert!(err.contains(&said), "{}", err);
}

#[test]
fn test_WB_STATUS_143_a_ref_that_is_not_as_wb_writes_it_prints_nothing_says_so_on_standard_error_and_ends_with_1() {
    let (folder, _) = with_history();
    unsigned_stamps_on_ref(
        &folder.path,
        "12",
        &["[stamp] coder round 2\ntime: 2026-11-24T12:00:00Z\n"],
    );
    let (_, text_err, _) = log(&folder.path, &["12"]);
    let (out, err, status) = log(&folder.path, &["12", "--format", "json"]);
    assert_eq!(status, Some(1), "{}", err);
    assert_eq!(out, "");
    assert!(err.contains("refs/watchbill/plans/12 is not as wb writes it"), "{}", err);
    assert_eq!(err, text_err);
}

// ---- WB-STATUS-144, 380-log-json.7, 380-log-json.8: the words and the files around the form ----

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn test_WB_STATUS_144_the_readme_names_the_json_form_of_log_among_the_plumbing_and_describes_it() {
    let readme = fs::read_to_string(root().join("README.md")).unwrap();
    let row = readme
        .lines()
        .find(|line| line.starts_with("| plumbing |"))
        .expect("no row of the plumbing");
    assert!(row.contains("log --format json"), "{}", row);
    let sentence = readme
        .lines()
        .find(|line| line.contains("The plumbing is"))
        .expect("no sentence of the plumbing");
    assert!(sentence.contains("log --format json"), "{}", sentence);
    // The fields of format 1: the kinds as the form words them.
    for word in ["not_counted", "needs_person", "\"kind\""] {
        assert!(readme.contains(word), "the README does not hold {}", word);
    }
}

#[test]
fn test_WB_STATUS_144_the_man_page_of_log_describes_the_json_form_and_names_it_among_the_plumbing() {
    let page = fs::read_to_string(root().join("packaging/man/wb-log.1")).unwrap();
    let synopsis = page.split(".SH DESCRIPTION").next().unwrap();
    assert!(synopsis.contains("\\-\\-format json"), "{}", synopsis);
    assert!(page.contains("\\-\\-format json"), "{}", page);
    for word in ["format 1", "plumbing", "not_counted", "question", "revert"] {
        assert!(page.contains(word), "wb-log.1 does not hold {}", word);
    }
    // Under OPTIONS, as a flag of its own.
    let options = page.split(".SH OPTIONS").nth(1).unwrap().split(".SH EXIT STATUS").next().unwrap();
    assert!(options.contains(".B \\-\\-format"), "{}", options);
}

/// What `_wb` offers for the words `wb <words>`, the last being the one under the cursor.
fn offered_by_completion(folder: &Path, words: &[&str]) -> Vec<String> {
    let home = folder.parent().unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    let script = format!(
        "source '{}'; COMP_WORDS=(wb \"$@\"); COMP_CWORD=$#; _wb; ((${{#COMPREPLY[@]}})) && printf '%s\\n' \"${{COMPREPLY[@]}}\"",
        root().join("packaging/wb.bash").display()
    );
    let run = Command::new("bash")
        .current_dir(folder)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .args(["-c", &script, "bash"])
        .args(words)
        .output()
        .expect("bash could not be started");
    text(&run.stdout).lines().map(String::from).collect()
}

#[test]
fn test_380_log_json_7_the_completion_offers_format_for_log_and_json_as_its_value() {
    let (folder, _) = with_history();
    let flags = offered_by_completion(&folder.path, &["log", "--"]);
    assert!(flags.contains(&"--format".to_string()), "{:?}", flags);
    assert!(flags.contains(&"--oneline".to_string()), "{:?}", flags);
    assert_eq!(offered_by_completion(&folder.path, &["log", "12", "--format", ""]), ["json"]);
    assert_eq!(offered_by_completion(&folder.path, &["log", "--format", "j"]), ["json"]);
}

#[test]
fn test_380_log_json_8_the_model_lists_log_among_the_forms_of_the_contract_json_forms() {
    let model = fs::read_to_string(root().join("docs/architecture/interfaces.c4")).unwrap();
    let forms = model
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("forms ["))
        .expect("no line `forms [` in the model");
    let words: Vec<&str> = forms.split('\'').skip(1).step_by(2).collect();
    assert!(words.contains(&"status"), "{}", forms);
    assert!(words.contains(&"log"), "{}", forms);
}
