//! `wb status` (#139, #155): where each issue in the flow stands, under the last step it has done, run as a person runs it, in a
//! repository made for the test. The patterns of `watchbill.yml` are small commands that read files of a folder
//! `.tracker/` in the repository: stand-ins, never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// What a stand-in tracker says: the first lines of the comments of each issue.
const PATTERNS: &str = "issue_comments: \"cat .tracker/{issue}.comments\"
";

/// A repository set up by `wb init --yes`, with a git identity, the stand-in patterns and the folder `.tracker/`.
fn set_up() -> Folder {
    set_up_with(PATTERNS)
}

/// The same, with the patterns the test gives.
fn set_up_with(patterns: &str) -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(patterns.as_bytes()).unwrap();
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    // An acceptance and a stamp count only against `.watchbill/signers` of the default branch (#323); an answer, which is a
    // commit on the plan's ref since #659, only with the role `answer`.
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
    text(&run.stdout)
}

/// Puts the issues in the flow: each gets a branch `issue-<issue>-work` that holds a commit the default branch
/// does not, and the same branch at `origin`, unless it has a branch already.
fn open(folder: &Path, issues: &[&str]) {
    for issue in issues {
        let name = format!("plan-{}-work", issue);
        if !git_text(folder, &["branch", "--list", &name]).trim().is_empty() {
            continue;
        }
        let back = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"])
            .trim()
            .to_string();
        git(folder, &["checkout", "-q", "-b", &name]);
        git(folder, &["commit", "-q", "--allow-empty", "-m", "Work"]);
        git(folder, &["checkout", "-q", &back]);
        at_origin(folder, &name);
    }
}

/// Makes the branch of `origin` of that name as the local one is.
fn at_origin(folder: &Path, name: &str) {
    let tip = git_text(folder, &["rev-parse", name]);
    git(
        folder,
        &["update-ref", &format!("refs/remotes/origin/{}", name), tip.trim()],
    );
}

/// The first lines of the comments of an issue.
fn comments(folder: &Path, issue: &str, lines: &[&str]) {
    let all: String = lines.iter().map(|line| format!("{}\n", line)).collect();
    put(folder, &format!(".tracker/{}.comments", issue), &all);
    // The stamps and markers are commits on the plan's ref (#236), and since #659 the questions and the answers are too:
    // `wb` reads no `[stamp]`, `[questions]` or `[answers]` comment of the tracker. A line of another form (revision
    // 0.0.8) is left to the tracker's comments alone.
    thread_from_lines(folder, issue, lines, &[]);
}

/// The first lines of the comments of an issue at the tracker alone, with nothing on the plan's ref: a plan begun before,
/// which `wb status` reads `issue_comments` for, and of which no question or answer counts (#659).
fn tracker_comments(folder: &Path, issue: &str, lines: &[&str]) {
    let all: String = lines.iter().map(|line| format!("{}\n", line)).collect();
    put(folder, &format!(".tracker/{}.comments", issue), &all);
}

/// Makes the branch `plan-<issue>-work`, writes the plan's file on the plan's ref, accepts it when `accepted`, and
/// goes back to the branch it was on.
fn branch(folder: &Path, issue: &str, accepted: bool) {
    branch_as(folder, issue, &format!("plan-{}-work", issue), accepted);
}

/// As `branch`, with the branch named `name`: the pattern `plan-{plan}` gives a plan of `wb plan -b` the branch
/// `plan-<its name>`.
fn branch_as(folder: &Path, issue: &str, name: &str, accepted: bool) {
    let back = git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    let name = name.to_string();
    let exists = !git_text(folder, &["branch", "--list", &name]).trim().is_empty();
    git(
        folder,
        &if exists {
            vec!["checkout", "-q", &name]
        } else {
            vec!["checkout", "-q", "-b", &name]
        },
    );
    // The plan's file is on the plan's ref, and its acceptance a tag there (#404). The branch holds a commit of its own,
    // in place of the plan's file it held before, so that it is in the flow until it is merged.
    file_on_ref(folder, issue, &BARE_ISSUE.replace("{issue}", issue));
    if accepted {
        let run = wb(folder, &["accept", "--no-commit", "--", issue], "");
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    }
    let work = format!("work-{}.txt", issue);
    put(folder, &work, "work\n");
    git(folder, &["add", "--", &work]);
    git(folder, &["commit", "-q", "-m", "Work"]);
    git(folder, &["checkout", "-q", &back]);
    at_origin(folder, &name);
}

/// Seven issues, one at each step, and the stamps that put them there.
fn at_every_step() -> Folder {
    let folder = set_up();
    open(&folder.path, &["1", "2", "3", "4", "5", "6", "7"]);
    branch(&folder.path, "2", false);
    for issue in ["3", "4", "5", "6", "7"] {
        branch(&folder.path, issue, true);
    }
    comments(&folder.path, "4", &["[stamp] tester round 1"]);
    comments(&folder.path, "5", &["[stamp] tester round 1", "[stamp] coder round 1"]);
    comments(
        &folder.path,
        "6",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    comments(
        &folder.path,
        "7",
        &[
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
        ],
    );
    for issue in ["1", "2", "3"] {
        comments(&folder.path, issue, &[]);
    }
    folder
}

/// The names of the open questions of an issue, as `wb status <plan>` says them, or none.
fn open_names(folder: &Path, issue: &str) -> String {
    let (out, _) = stdout(folder, &["status", issue]);
    out.lines()
        .find_map(|line| line.strip_prefix("questions open: "))
        .unwrap_or("")
        .to_string()
}

fn stdout(folder: &Path, args: &[&str]) -> (String, Option<i32>) {
    let run = wb(folder, args, "");
    (text(&run.stdout), code(&run))
}

// ---- #299: wb status says the plan's branch and its head, whatever branch is checked out ----

#[test]
fn test_WB_BUILD_190_wb_status_of_a_plan_says_its_branch_and_its_head_whatever_branch_is_checked_out() {
    let folder = set_up();
    let default = git_text(&folder.path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    open(&folder.path, &["54"]);
    comments(&folder.path, "54", &["[stamp] tester round 1"]);
    branch(&folder.path, "54", true);
    git(&folder.path, &["checkout", "-q", "-b", "other"]);
    git(&folder.path, &["commit", "-q", "--allow-empty", "-m", "Other work"]);
    let tip = git_text(&folder.path, &["rev-parse", "plan-54-work"])
        .trim()
        .to_string();
    let mut seen = Vec::new();
    for checked_out in [default.as_str(), "plan-54-work", "other"] {
        git(&folder.path, &["checkout", "-q", checked_out]);
        let (out, status) = stdout(&folder.path, &["status", "54"]);
        assert_eq!(status, Some(0), "{}: {}", checked_out, out);
        let line = out
            .lines()
            .find(|line| line.contains("plan-54-work") && line.contains(&tip[..7]))
            .unwrap_or_else(|| {
                panic!(
                    "{}: no line names plan-54-work and its head {}: {}",
                    checked_out, tip, out
                )
            })
            .to_string();
        seen.push(line);
    }
    assert!(seen.iter().all(|line| *line == seen[0]), "{:?}", seen);
}

#[test]
fn test_WB_STATUS_2_each_issue_is_under_the_last_step_it_has_done() {
    let folder = at_every_step();
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    let expected = "Plans waiting for you:
  (use \"wb accept <plan>...\" to accept the plan)
\t2  plan-2-work  planned

Plans in the flow:
\t3  plan-3-work  accepted, next: tester round 1 (wb start tester 3)
\t4  plan-4-work  tested, next: coder round 1 (wb start coder 4)
\t5  plan-5-work  built, next: reviewer round 1 (wb start reviewer 5)
\t6  plan-6-work  reviewed, next: fixer round 1 (wb start fixer 6)
\t7  plan-7-work  fixed, next: reviewer round 2 (wb start reviewer 7)
";
    assert_eq!(out, expected);
}

#[test]
fn test_WB_STATUS_11_a_heading_with_no_issue_is_not_printed() {
    let folder = at_every_step();
    let (out, _) = stdout(&folder.path, &["status", "--stage", "fixed"]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t7  plan-7-work  fixed, next: reviewer round 2 (wb start reviewer 7)\n"
    );
    let folder = set_up();
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", &[]);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(out, "");
    for heading in [
        "planned",
        "accepted",
        "tested",
        "built",
        "reviewed",
        "fixed",
        "question",
        "needs a person",
        "Not read",
        "Jobs",
    ] {
        assert!(!out.contains(heading), "{} in {}", heading, out);
    }
}

#[test]
fn test_WB_STATUS_12_no_line_says_a_round_a_command_or_a_step_going_on() {
    let folder = at_every_step();
    let (out, _) = stdout(&folder.path, &["status"]);
    // The hint lines (#284) say what a person may run; the lines of the jobs say no round and no command.
    let jobs: Vec<&str> = out.lines().filter(|line| line.starts_with('\t')).collect();
    assert_eq!(jobs.len(), 6, "{}", out);
    // Every other line is a heading, a blank, or a hint, and a hint is in git's parenthesised form.
    for line in out.lines().filter(|line| !line.starts_with('\t') && !line.is_empty()) {
        assert!(
            line.ends_with(':') || (line.starts_with("  (use \"wb ") && line.ends_with(')')),
            "{}",
            line
        );
    }
    // Since #722 (WB-STATUS-399) the line of a plan an agent moves ends with its next round and that round's command,
    // as the JSON form names the role; apart from those words, it says no round and no command. The plan that waits
    // for a person (2) says none.
    let next = [
        ("3", "tester", 1),
        ("4", "coder", 1),
        ("5", "reviewer", 1),
        ("6", "fixer", 1),
        ("7", "reviewer", 2),
    ];
    for line in jobs {
        let number = line.split_whitespace().next().unwrap_or_default();
        let rest = match next.iter().find(|(plan, _, _)| *plan == number) {
            Some((plan, role, round)) => {
                let words = format!(", next: {} round {} (wb start {} {})", role, round, role, plan);
                line.strip_suffix(&words)
                    .unwrap_or_else(|| panic!("{:?} does not end {}", line, words))
            }
            None => line,
        };
        for word in ["round", "running", "going on", "next", "wb ", "run "] {
            assert!(!rest.contains(word), "{} in {}", word, line);
        }
    }
}

#[test]
fn test_WB_STATUS_13_the_jobs_are_printed_by_stage_and_then_by_number_the_person_s_move_first() {
    // The numbers are not in the order of the stages: 5 is reviewed, 6 and 7 are accepted, 8 is tested.
    let folder = set_up();
    open(&folder.path, &["5", "6", "7", "8"]);
    comments(
        &folder.path,
        "5",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    comments(&folder.path, "6", &[]);
    comments(&folder.path, "7", &[]);
    comments(&folder.path, "8", &["[stamp] tester round 1"]);
    for issue in ["5", "6", "7", "8"] {
        branch(&folder.path, issue, true);
    }
    let (out, _) = stdout(&folder.path, &["status"]);
    let jobs: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with('\t'))
        .map(|line| line.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(jobs, ["6", "7", "8", "5"], "{}", out);
    // The short form keeps the order of the numbers, as git sorts by path.
    let (out, _) = said(&folder.path, &["-s"]);
    let numbers: Vec<&str> = out
        .lines()
        .map(|line| line.split_whitespace().nth(1).unwrap())
        .collect();
    assert_eq!(numbers, ["5", "6", "7", "8"], "{}", out);
}

#[test]
fn test_WB_STATUS_2_an_issue_file_that_is_not_accepted_as_it_stands_is_planned_only() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    comments(&folder.path, "3", &[]);
    branch(&folder.path, "3", true);
    // The file is written again on the plan's ref after its acceptance (#404): the hash no longer holds.
    file_on_ref(
        &folder.path,
        "3",
        &format!("{}# changed\n", BARE_ISSUE.replace("{issue}", "3")),
    );
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t3  plan-3-work  planned\n"
    );
}

#[test]
fn test_WB_STATUS_2_the_last_stamp_decides_between_reviewed_and_fixed() {
    let folder = set_up();
    open(&folder.path, &["8"]);
    comments(
        &folder.path,
        "8",
        &[
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    branch(&folder.path, "8", true);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t8  plan-8-work  reviewed, next: fixer round 2 (wb start fixer 8)\n"
    );
}

#[test]
fn test_WB_STATUS_18_the_files_are_read_from_the_origin_branch_when_there_is_no_local_one() {
    let folder = set_up();
    open(&folder.path, &["9"]);
    comments(&folder.path, "9", &[]);
    branch(&folder.path, "9", false);
    // Make the branch a remote branch only.
    let tip = git_text(&folder.path, &["rev-parse", "plan-9-work"]);
    git(
        &folder.path,
        &["update-ref", "refs/remotes/origin/plan-9-work", tip.trim()],
    );
    git(&folder.path, &["branch", "-q", "-D", "plan-9-work"]);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t9  plan-9-work  planned\n"
    );
}

#[test]
fn test_WB_STATUS_18_an_acceptance_that_is_written_and_not_committed_gives_planned() {
    let folder = set_up();
    open(&folder.path, &["2"]);
    comments(&folder.path, "2", &[]);
    branch(&folder.path, "2", false);
    // Since #404 the acceptance is a tag on the plan's ref: a `.accepted` written in the working tree and on the branch,
    // as before, counts for nothing.
    git(&folder.path, &["checkout", "-q", "plan-2-work"]);
    let file = BARE_ISSUE.replace("{issue}", "2");
    put(&folder.path, ".watchbill/plans/2.yml", &file);
    put(
        &folder.path,
        ".watchbill/plans/2.accepted",
        &format!(
            "sha256: {}\nby: Ada Lovelace <ada@example.org>\ntime: 2026-11-20T10:00:00Z\n",
            watchbill::manifest::hash_bytes(file.as_bytes())
        ),
    );
    git(&folder.path, &["checkout", "-q", "-"]);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t2  plan-2-work  planned\n"
    );
}

#[test]
fn test_WB_STATUS_22_an_issue_with_an_open_question_stays_under_its_step() {
    let folder = set_up();
    open(&folder.path, &["176"]);
    // The plan's ref holds a stamp (#333), so its question is a commit on the ref too, and not a comment.
    comments(&folder.path, "176", &["[stamp] coder round 1"]);
    stamps_on_ref(&folder.path, "176", &["[questions] 176.coder q1\n\nq1: Which one?\n"]);
    branch(&folder.path, "176", true);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert!(out.starts_with("Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t176  plan-176-work  built, 1 question open\n"), "{}", out);
    assert_eq!(open_names(&folder.path, "176"), "176.coder.q1");
    let (out, _) = stdout(&folder.path, &["status", "--stage", "built"]);
    assert_eq!(out, "Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t176  plan-176-work  built, 1 question open\n");
}

#[test]
fn test_WB_STATUS_4_a_branch_of_another_issue_whose_number_starts_the_same_is_not_taken() {
    let folder = set_up();
    open(&folder.path, &["1", "12"]);
    comments(&folder.path, "1", &[]);
    comments(&folder.path, "12", &[]);
    branch(&folder.path, "12", true);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t12  plan-12-work  accepted, next: tester round 1 (wb start tester 12)\n"
    );
}

#[test]
fn test_WB_STATUS_5_one_issue_prints_its_heading_and_its_line_and_what_they_were_worked_out_from() {
    let folder = set_up();
    open(&folder.path, &["176", "177", "178"]);
    // 176 has a stamp on its ref (#333), so its question is a commit on the ref; 178 was begun before, and its question
    // is a comment.
    comments(
        &folder.path,
        "176",
        &["[stamp] tester round 1", "[stamp] coder round 1"],
    );
    stamps_on_ref(&folder.path, "176", &["[questions] 176.coder q1\n\nq1: Which one?\n"]);
    comments(&folder.path, "177", &[]);
    comments(&folder.path, "178", &["[questions] 178.coder q1"]);
    branch(&folder.path, "176", true);
    let (out, status) = stdout(&folder.path, &["status", "176"]);
    assert_eq!(status, Some(0));
    assert!(out.starts_with("Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t176  plan-176-work  built, 1 question open\n"), "{}", out);
    assert!(out.contains("\nquestions open: 176.coder.q1\n"), "{}", out);
    // 177 is not listed: no word of the output names it as an issue, a question or its branch. The characters 177
    // alone are not looked for, since a hash or a time may hold them (#426).
    assert!(
        !out.split_whitespace()
            .any(|word| word == "177" || word.starts_with("177.") || word.contains("-177-")),
        "{}",
        out
    );
    for line in [
        "[stamp] tester round 1",
        "[stamp] coder round 1",
        "[questions] 176.coder q1",
        "plan-176-work",
        "refs/watchbill/plans/176: the plan's file and an acceptance, which holds for it",
    ] {
        assert!(out.contains(line), "{} not in {}", line, out);
    }
    let (out, _) = stdout(&folder.path, &["status", "178"]);
    assert!(out.contains("[questions] 178.coder q1"), "{}", out);
}

#[test]
fn test_WB_STATUS_24_one_issue_prints_the_heading_worked_out_from_and_its_lines_indented() {
    let folder = set_up();
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", &["[stamp] tester round 1"]);
    let (out, _) = stdout(&folder.path, &["status", "1"]);
    // Since #323 a stamp counts only signed by a key of `.watchbill/signers`, and the line says by whom.
    assert!(
        out.starts_with(
            "Plans in the flow:\n\t1  plan-1-work  tested, next: coder round 1 (wb start coder 1)\n\nSessions:\n  tester round 1, 2000-01-01T00:00:00Z, "
        ),
        "{}",
        out
    );
    assert!(out.contains("\n\nWorked out from:\n  refs/watchbill/plans/1: no plan's file\n  [stamp] tester round 1  (on refs/watchbill/plans/1, signed by ada@example.org)\n"), "{}", out);
    // The full list has no such heading.
    let (out, _) = stdout(&folder.path, &["status"]);
    assert!(!out.contains("Worked out from"), "{}", out);
}

#[test]
fn test_WB_STATUS_6_stage_prints_only_that_heading_matched_without_regard_to_case() {
    let folder = at_every_step();
    // Only the jobs of that stage word, whatever the case of the word.
    let (out, status) = stdout(&folder.path, &["status", "--stage", "ACCEPTED"]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  accepted, next: tester round 1 (wb start tester 3)\n"
    );
    let (out, _) = stdout(&folder.path, &["status", "--stage", "planned"]);
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t2  plan-2-work  planned\n"
    );
}

#[test]
fn test_WB_STATUS_16_a_stage_that_is_not_known_is_used_wrongly() {
    let folder = at_every_step();
    let run = wb(&folder.path, &["status", "--stage", "running"], "");
    assert_eq!(code(&run), Some(2));
    assert!(text(&run.stdout).is_empty());
    assert!(text(&run.stderr).contains("running"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_STATUS_20_a_stage_without_a_value_and_an_option_not_known_are_used_wrongly() {
    let folder = at_every_step();
    // Only `wb status` says `wb status:`; a command that is not known says `wb: no command`.
    for args in [
        vec!["status", "--stage"],
        vec!["status", "--all"],
        vec!["status", "../x"],
        vec!["status", "1", "2"],
    ] {
        let run = wb(&folder.path, &args, "");
        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert!(
            text(&run.stderr).starts_with("wb status:"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
    }
}

#[test]
fn test_WB_STATUS_6_one_issue_names_its_open_questions_and_stage_takes_no_heading_of_before() {
    let folder = set_up();
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", &["[questions] 1 q1"]);
    let (out, _) = stdout(&folder.path, &["status", "1"]);
    assert!(out.contains("\nquestions open: 1.q1\n"), "{}", out);
    let run = wb(&folder.path, &["status", "--stage", "questions open"], "");
    assert_eq!(code(&run), Some(2));
}

#[test]
fn test_WB_STATUS_7_a_pattern_that_fails_for_one_issue_lists_it_under_not_read_and_the_others_are_printed() {
    let folder = set_up();
    open(&folder.path, &["1", "2"]);
    comments(&folder.path, "1", &[]);
    branch(&folder.path, "1", true);
    // No comments file for issue 2: `cat` fails.
    let run = wb(&folder.path, &["status"], "");
    assert_eq!(code(&run), Some(1));
    let out = text(&run.stdout);
    assert!(
        out.starts_with("Plans in the flow:\n\t1  plan-1-work  accepted, next: tester round 1 (wb start tester 1)\n"),
        "{}",
        out
    );
    assert!(
        out.contains("\nNot read:\n  2  `issue_comments` of watchbill.yml ended with 1\n"),
        "{}",
        out
    );
}

/// Every file of the working tree but `.git`, with its size.
fn tree(folder: &Path) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(path) = todo.pop() {
        for entry in fs::read_dir(&path).unwrap() {
            let entry = entry.unwrap();
            let meta = entry.metadata().unwrap();
            if entry.file_name() == ".git" {
                continue;
            }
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

fn repository_state(folder: &Path) -> [String; 4] {
    [
        git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
        git_text(folder, &["status", "--porcelain", "-uall"]),
        git_text(folder, &["for-each-ref"]),
        git_text(folder, &["reflog"]),
    ]
}

#[test]
fn test_WB_STATUS_8_it_writes_nothing() {
    let folder = at_every_step();
    let before = repository_state(&folder.path);
    let files = tree(&folder.path);
    for args in [vec!["status"], vec!["status", "7"], vec!["status", "--stage", "fixed"]] {
        assert_eq!(code(&wb(&folder.path, &args, "")), Some(0));
    }
    // The branches, the reflog and the index are as they were, and so is every file of the tree.
    assert_eq!(before, repository_state(&folder.path));
    assert_eq!(files, tree(&folder.path));
}

#[test]
fn test_WB_STATUS_17_it_switches_no_branch() {
    let folder = at_every_step();
    git(&folder.path, &["checkout", "-q", "plan-4-work"]);
    let before = git_text(&folder.path, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(before.trim(), "plan-4-work");
    assert_eq!(code(&wb(&folder.path, &["status"], "")), Some(0));
    assert_eq!(git_text(&folder.path, &["rev-parse", "--abbrev-ref", "HEAD"]), before);
    assert!(
        git_text(&folder.path, &["reflog", "-1"]).contains("checkout: moving from"),
        "no checkout was made by wb"
    );
}

#[test]
fn test_WB_STATUS_21_a_folder_that_is_not_set_up_or_not_a_repository_ends_with_2() {
    let folder = repository(None);
    let run = wb(&folder.path, &["status"], "");
    assert_eq!(code(&run), Some(2));
    assert!(
        text(&run.stderr).starts_with("wb status:") && text(&run.stderr).contains("watchbill.yml"),
        "{}",
        text(&run.stderr)
    );
    let plain = folder_named("plain");
    let run = wb(&plain.path, &["status"], "");
    assert_eq!(code(&run), Some(2));
    assert!(text(&run.stderr).starts_with("wb status:"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_STATUS_28_it_runs_from_a_folder_below_the_root() {
    let folder = set_up();
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", &[]);
    fs::create_dir_all(folder.path.join("src/deep")).unwrap();
    let (out, status) = stdout(&folder.path.join("src/deep"), &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(out, "");
}

#[test]
fn test_WB_STATUS_26_without_issue_comments_it_says_so_once_on_standard_error() {
    let folder = set_up();
    let file = config(&folder.path);
    let kept: String = read(&file)
        .lines()
        .filter(|line| !line.starts_with("issue_comments:"))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(&file, kept).unwrap();
    commit_config(&folder.path);
    open(&folder.path, &["1", "2", "3"]);
    for issue in ["1", "2", "3"] {
        branch(&folder.path, issue, true);
    }
    let run = wb(&folder.path, &["status"], "");
    assert_eq!(code(&run), Some(0));
    assert_eq!(
        text(&run.stdout),
        "Plans in the flow:\n\t1  plan-1-work  accepted, next: tester round 1 (wb start tester 1)\n\t2  plan-2-work  accepted, next: tester round 1 (wb start tester 2)\n\t3  plan-3-work  accepted, next: tester round 1 (wb start tester 3)\n"
    );
    let said = text(&run.stderr);
    assert_eq!(said.lines().count(), 1, "{}", said);
    assert!(
        said.starts_with("wb status:") && said.contains("issue_comments"),
        "{}",
        said
    );
}

#[test]
fn test_WB_STATUS_31_stamps_before_the_last_planner_stamp_no_longer_decide_the_step() {
    let folder = set_up();
    open(&folder.path, &["1", "2", "3"]);
    let before = [
        "[stamp] planner round 1",
        "[stamp] tester round 1",
        "[stamp] coder round 1",
        "[stamp] reviewer round 1",
        "[stamp] fixer round 1",
    ];
    let with = |issue: &str, after: &[&str]| {
        let all: Vec<&str> = before
            .iter()
            .copied()
            .chain(["[stamp] planner round 2"])
            .chain(after.iter().copied())
            .collect();
        comments(&folder.path, issue, &all);
    };
    with("1", &[]);
    with("2", &[]);
    with("3", &["[stamp] coder round 1"]);
    branch(&folder.path, "1", true);
    branch(&folder.path, "2", false);
    branch(&folder.path, "3", true);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(out, "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t2  plan-2-work  planned\n\nPlans in the flow:\n\t1  plan-1-work  accepted, next: tester round 2 (wb start tester 1)\n\t3  plan-3-work  built, next: reviewer round 2 (wb start reviewer 3)\n");
}

// ---- The questions folded into one comment per session, and the answers in one (#145) ----

/// The names of the open questions that `wb status 1` says for issue 1, with these first lines.
fn open_of(lines: &[&str]) -> String {
    let folder = set_up();
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", lines);
    let (out, status) = stdout(&folder.path, &["status", "1"]);
    assert_eq!(status, Some(0), "{}", out);
    out.lines()
        .find_map(|line| line.strip_prefix("questions open: "))
        .unwrap_or("")
        .to_string()
}

#[test]
fn test_WB_ROLE_305_a_question_of_a_questions_comment_is_open_until_an_answers_comment_names_it() {
    assert_eq!(open_of(&["[questions] 1.tester q1 q2"]), "1.tester.q1, 1.tester.q2");
    assert_eq!(
        open_of(&["[questions] 1.tester q1 q2", "[answers] 1.tester q1"]),
        "1.tester.q2"
    );
    assert_eq!(open_of(&["[questions] 1.tester q1 q2", "[answers] 1.tester q1 q2"]), "");
    // The planner names its questions with the issue alone.
    assert_eq!(open_of(&["[questions] 1 q1 q2", "[answers] 1 q2"]), "1.q1");
}

#[test]
fn test_WB_ROLE_305_an_answers_comment_closes_only_the_questions_of_its_own_role_and_issue() {
    let out = open_of(&[
        "[questions] 1.tester q1",
        "[questions] 1.coder q1",
        "[questions] 1 q1",
        "[answers] 1.coder q1",
        "[answers] 2.tester q1",
    ]);
    assert_eq!(out, "1.tester.q1, 1.q1");
}

#[test]
fn test_WB_ROLE_305_words_after_the_role_that_are_no_question_name_close_nothing() {
    // The form the owner wrote in the trial of 0.0.8, which no prompt gives.
    assert_eq!(open_of(&["[questions] 1 q1", "[answers] 1 as you suggested"]), "1.q1");
    // A line that only names the form is no answer.
    assert_eq!(
        open_of(&[
            "[questions] 1 q1",
            "[comment] [answers] 1 q1",
            "[questions] [answers] 1 q1"
        ]),
        "1.q1"
    );
}

// ---- WB-ROLE-304 and 305: `wb status` reads none of the forms of revision 0.0.8 (#656) ----

#[test]
fn test_WB_ROLE_304_a_question_comment_of_revision_0_0_8_opens_no_question() {
    assert_eq!(open_of(&["[question] 1.q1", "[question] 1.tester.q1"]), "");
    let folder = set_up();
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", &["[question] 1.q1", "[question] 1.q2"]);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert!(
        !out.contains("question open") && !out.contains("questions open"),
        "{}",
        out
    );
}

#[test]
fn test_WB_ROLE_304_an_answer_line_of_revision_0_0_8_closes_no_question() {
    for old in [
        "[answer] 1.tester.q1 2",
        "[answer] 1.tester.q1 only for the first command",
        "[answer] 1 suggested",
    ] {
        assert_eq!(open_of(&["[questions] 1.tester q1", old]), "1.tester.q1", "{}", old);
    }
}

#[test]
fn test_WB_ROLE_305_only_an_answers_comment_closes_a_question_of_a_questions_comment() {
    assert_eq!(
        open_of(&["[questions] 1.tester q1 q2", "[answers] 1.tester q1"]),
        "1.tester.q2"
    );
    assert_eq!(
        open_of(&[
            "[questions] 1.tester q1 q2",
            "[answer] 1.tester.q1 1",
            "[answer] 1 suggested",
            "[answers] 1.tester q2",
        ]),
        "1.tester.q1"
    );
}

#[test]
fn test_WB_ANSWER_16_a_questions_comment_from_a_reverted_stamp_up_to_its_marker_does_not_count() {
    let out = open_of(&[
        "[questions] 1 q1",
        "[stamp] tester round 1",
        "[questions] 1.tester q1",
        "[revert] tester round 1",
    ]);
    assert_eq!(out, "1.q1");
}

#[test]
fn test_WB_ANSWER_16_an_answers_comment_from_a_reverted_stamp_up_to_its_marker_does_not_count() {
    let out = open_of(&[
        "[questions] 1 q1",
        "[stamp] tester round 1",
        "[answers] 1 q1",
        "[revert] tester round 1",
    ]);
    assert_eq!(out, "1.q1");
}

// ---- Only the issues in the flow (#155) ----

/// The default branch of the repository made by `set_up`.
fn default_branch(folder: &Path) -> String {
    git_text(folder, &["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string()
}

/// Adds lines to `watchbill.yml`.
fn add_patterns(folder: &Path, lines: &str) {
    let mut file = fs::OpenOptions::new().append(true).open(config(folder)).unwrap();
    file.write_all(lines.as_bytes()).unwrap();
    commit_config(folder);
}

/// Commits a file on the branch, with the checkout back where it was.
fn commit_on(folder: &Path, name: &str, file: &str) {
    let back = default_branch(folder);
    git(folder, &["checkout", "-q", name]);
    put(folder, file, "work\n");
    git(folder, &["add", "--", file]);
    git(folder, &["commit", "-q", "-m", "More work"]);
    git(folder, &["checkout", "-q", &back]);
}

#[test]
fn test_WB_STATUS_32_an_issue_is_listed_when_its_branch_holds_a_commit_the_default_branch_does_not() {
    let folder = set_up();
    comments(&folder.path, "1", &[]);
    branch(&folder.path, "1", true);
    comments(&folder.path, "2", &[]);
    // A branch with nothing that the default branch lacks is not the flow.
    git(&folder.path, &["branch", "plan-2-work"]);
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t1  plan-1-work  accepted, next: tester round 1 (wb start tester 1)\n"
    );
}

#[test]
fn test_WB_STATUS_32_an_issue_that_is_merged_or_deleted_is_not_listed_with_its_file_on_the_default_branch() {
    let folder = set_up();
    for issue in ["41", "42", "43"] {
        comments(&folder.path, issue, &["[stamp] fixer round 1"]);
        branch(&folder.path, issue, true);
    }
    // 41 is merged and its branch kept, 42 is merged and its branches deleted, 43 is still open.
    for issue in ["41", "42"] {
        git(
            &folder.path,
            &["merge", "-q", "--no-edit", &format!("plan-{}-work", issue)],
        );
    }
    for gone in ["refs/heads/plan-42-work", "refs/remotes/origin/plan-42-work"] {
        git(&folder.path, &["update-ref", "-d", gone]);
    }
    assert!(folder.path.join("work-42.txt").exists());
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t43  plan-43-work  fixed, next: reviewer round 1 (wb start reviewer 43)\n"
    );
}

#[test]
fn test_WB_STATUS_33_the_issues_are_found_with_git_alone_and_no_pattern() {
    // Nothing but `issue_comments` is in `watchbill.yml` of the repository, and its issues are found.
    let folder = set_up();
    comments(&folder.path, "7", &[]);
    open(&folder.path, &["7"]);
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(out, "");
}

#[test]
fn test_WB_STATUS_34_an_issue_whose_branch_holds_no_issue_file_has_no_line_in_the_list() {
    let folder = set_up();
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);
    assert_eq!(stdout(&folder.path, &["status"]), (String::new(), Some(0)));
    // Asked by name it is read, as a job of an agent's move with no stage word.
    let (out, _) = stdout(&folder.path, &["status", "5"]);
    assert!(
        out.starts_with("Plans in the flow:\n\t5  plan-5-work\n\nWorked out from:\n"),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_35_one_issue_that_is_not_in_the_flow_is_read_and_said_not_to_be() {
    let folder = set_up();
    comments(
        &folder.path,
        "41",
        &[
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
        ],
    );
    branch(&folder.path, "41", true);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-41-work"]);
    git(&folder.path, &["update-ref", "-d", "refs/heads/plan-41-work"]);
    git(&folder.path, &["update-ref", "-d", "refs/remotes/origin/plan-41-work"]);
    let (out, status) = stdout(&folder.path, &["status", "41"]);
    assert_eq!(status, Some(0));
    assert!(
        out.starts_with("Plans in the flow:\n\t41  fixed, next: reviewer round 2 (wb start reviewer 41)\n\n"),
        "{}",
        out
    );
    assert!(
        out.contains("\nWorked out from:\n  not in the flow: no branch of the plan holds a commit that "),
        "{}",
        out
    );
    assert!(out.contains("[stamp] fixer round 1"), "{}", out);
    // The list does not have it.
    assert_eq!(stdout(&folder.path, &["status"]), (String::new(), Some(0)));
}

#[test]
fn test_WB_STATUS_36_a_line_is_the_number_and_the_branch_and_no_title() {
    let folder = set_up();
    add_patterns(&folder.path, "issue_address: \"cat .tracker/{issue}.address\"\n");
    put(&folder.path, ".tracker/129.address", "Title of the issue\nThe rest\n");
    comments(&folder.path, "129", &[]);
    branch(&folder.path, "129", true);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t129  plan-129-work  accepted, next: tester round 1 (wb start tester 129)\n"
    );
}

#[test]
fn test_WB_STATUS_37_one_issue_prints_the_first_line_of_issue_address_as_its_title_escaped() {
    let folder = set_up();
    add_patterns(&folder.path, "issue_address: \"cat .tracker/{issue}.address\"\n");
    put(
        &folder.path,
        ".tracker/5.address",
        "Bell \u{7} and \u{1b}[31mred\nThe rest\n",
    );
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);
    let (out, status) = stdout(&folder.path, &["status", "5"]);
    assert_eq!(status, Some(0));
    assert!(
        out.starts_with("Plans in the flow:\n\t5  plan-5-work  Bell \\u{7} and \\u{1b}[31mred\n"),
        "{}",
        out
    );
    assert!(!out.contains("The rest"), "{}", out);
}

#[test]
fn test_WB_STATUS_37_a_failing_issue_address_leaves_the_title_out_and_says_why_in_one_line() {
    let folder = set_up();
    add_patterns(&folder.path, "issue_address: \"cat .tracker/{issue}.address\"\n");
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);
    let run = wb(&folder.path, &["status", "5"], "");
    let (out, err) = (text(&run.stdout), text(&run.stderr));
    // The title is not worth the whole status (#558): the plan is shown, with no title, and the status is 0.
    assert_eq!(code(&run), Some(0), "{}\n{}", out, err);
    assert!(
        out.starts_with("Plans in the flow:\n\t5  plan-5-work\n"),
        "{}\n{}",
        out,
        err
    );
    assert!(!out.contains("Not read:"), "{}", out);
    // Why, in one line on standard error: the pattern, how it ended, and the plan. The tool's own words follow it in
    // one line of their own (#573).
    let tool = "wb status: `issue_address` said: ";
    let said: Vec<&str> = err
        .lines()
        .filter(|line| line.contains("`issue_address`") && !line.starts_with(tool))
        .collect();
    assert_eq!(said.len(), 1, "{}", err);
    assert_eq!(err.lines().filter(|line| line.starts_with(tool)).count(), 1, "{}", err);
    assert!(
        said[0].contains("`issue_address` of watchbill.yml ended with 1"),
        "{}",
        err
    );
    assert!(said[0].contains("plan 5"), "{}", err);
}

/// The calls a stand-in pattern made, as the lines it wrote, sorted.
fn calls(folder: &Path, name: &str) -> Vec<String> {
    let mut found: Vec<String> = fs::read_to_string(folder.join(".calls").join(name))
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default();
    found.sort();
    found
}

#[test]
fn test_WB_STATUS_38_it_runs_issue_comments_and_change_of_branch_once_for_each_issue_listed_and_open_issues_never() {
    let folder = set_up();
    let file = config(&folder.path);
    let kept: String = read(&file)
        .lines()
        .filter(|line| !line.starts_with("issue_comments:"))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(&file, kept).unwrap();
    commit_config(&folder.path);
    add_patterns(
        &folder.path,
        "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && cat .tracker/{issue}.comments\"
open_issues: \"mkdir -p .calls && echo x >> .calls/open_issues\"
change_of_branch: \"mkdir -p .calls && echo {branch} >> .calls/change_of_branch\"
issue_address: \"mkdir -p .calls && echo {issue} >> .calls/issue_address && echo Title\"
issue_comment: \"mkdir -p .calls && echo x >> .calls/issue_comment\"
change_comment: \"mkdir -p .calls && echo x >> .calls/change_comment\"
change_comments: \"mkdir -p .calls && echo x >> .calls/change_comments\"
change_address: \"mkdir -p .calls && echo x >> .calls/change_address\"
",
    );
    for issue in ["1", "2", "3"] {
        comments(&folder.path, issue, &[]);
    }
    open(&folder.path, &["1", "2", "3"]);
    assert_eq!(code(&wb(&folder.path, &["status"], "")), Some(0));
    assert_eq!(calls(&folder.path, "issue_comments"), ["1", "2", "3"]);
    assert_eq!(
        calls(&folder.path, "change_of_branch"),
        ["plan-1-work", "plan-2-work", "plan-3-work"]
    );
    for never in [
        "open_issues",
        "issue_address",
        "issue_comment",
        "change_comment",
        "change_comments",
        "change_address",
    ] {
        assert!(calls(&folder.path, never).is_empty(), "{} was run", never);
    }
    // One issue: `issue_address` once as well.
    fs::remove_dir_all(folder.path.join(".calls")).unwrap();
    assert_eq!(code(&wb(&folder.path, &["status", "2"], "")), Some(0));
    assert_eq!(calls(&folder.path, "issue_comments"), ["2"]);
    assert_eq!(calls(&folder.path, "change_of_branch"), ["plan-2-work"]);
    assert_eq!(calls(&folder.path, "issue_address"), ["2"]);
    assert!(calls(&folder.path, "open_issues").is_empty());
}

#[test]
fn test_WB_STATUS_38_it_runs_issue_comments_once_for_each_issue_with_no_stamp_on_its_ref_and_no_issue_comment_bodies_the_planner_s_time_is_read_from_the_ref(
) {
    let folder = set_up();
    let file = config(&folder.path);
    let kept: String = read(&file)
        .lines()
        .filter(|line| !line.starts_with("issue_comments:"))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(&file, kept).unwrap();
    commit_config(&folder.path);
    add_patterns(
        &folder.path,
        "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && cat .tracker/{issue}.comments\"
issue_comment_bodies: \"mkdir -p .calls && echo {issue} >> .calls/issue_comment_bodies && cat .tracker/{issue}.bodies\"
change_of_branch: \"mkdir -p .calls && echo {branch} >> .calls/change_of_branch\"
",
    );
    // 1 is not accepted, 2 is accepted with a planner's stamp before the acceptance, 3 is accepted with none.
    // Since #404 the plan's file and its acceptance come after the planner's stamp on the plan's ref.
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", &["[stamp] planner round 1"]);
    comments(&folder.path, "2", &["[stamp] planner round 1"]);
    comments(&folder.path, "3", &[]);
    branch(&folder.path, "2", true);
    branch(&folder.path, "3", true);
    put(
        &folder.path,
        ".tracker/2.bodies",
        "[stamp] planner round 1\nrole: planner\ntime: 2000-01-01T00:00:00Z\n\0",
    );

    let run = wb(&folder.path, &["status"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        text(&run.stdout).contains("\t2  plan-2-work  accepted, next: tester round 1 (wb start tester 2)\n"),
        "{}",
        text(&run.stdout)
    );
    // A job whose ref holds a stamp (1 and 2) is read from its ref, and the tracker is not (#333): only 3 is read.
    assert_eq!(calls(&folder.path, "issue_comments"), ["3"]);
    // Since #236 the planner's stamps and their times are read from the plan's ref: no whole comment is read.
    assert!(
        calls(&folder.path, "issue_comment_bodies").is_empty(),
        "{:?}",
        calls(&folder.path, "issue_comment_bodies")
    );
}

#[test]
fn test_WB_STATUS_39_the_default_branch_is_that_of_origin_else_main_else_master_and_none_ends_with_2() {
    let folder = set_up();
    comments(&folder.path, "1", &[]);
    open(&folder.path, &["1"]);
    let own = default_branch(&folder.path);
    // `main` or `master`, whichever there is, is found with no `origin/HEAD`.
    assert_eq!(stdout(&folder.path, &["status"]), ("".to_string(), Some(0)));
    // `origin/HEAD` wins: here it names a branch that holds the issue's commit, so the issue is done.
    git(
        &folder.path,
        &["update-ref", "refs/remotes/origin/trunk", "plan-1-work"],
    );
    git(
        &folder.path,
        &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"],
    );
    assert_eq!(stdout(&folder.path, &["status"]), (String::new(), Some(0)));
    git(&folder.path, &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"]);
    git(&folder.path, &["update-ref", "-d", "refs/remotes/origin/trunk"]);
    // No default branch: the name is neither of them.
    git(&folder.path, &["branch", "-q", "-m", &own, "trunk"]);
    let run = wb(&folder.path, &["status"], "");
    assert_eq!(code(&run), Some(2));
    assert!(text(&run.stdout).is_empty(), "{}", text(&run.stdout));
    assert!(
        text(&run.stderr).starts_with("wb status:") && text(&run.stderr).contains("default branch"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_STATUS_40_a_local_branch_ahead_of_origin_shows_how_many_commits_are_not_pushed() {
    let folder = set_up();
    for issue in ["1", "2", "3"] {
        comments(&folder.path, issue, &[]);
        branch(&folder.path, issue, true);
    }
    // 1 is two commits ahead of its branch at origin, 2 is level, 3 is at origin only, and 4 has no branch at origin.
    commit_on(&folder.path, "plan-1-work", "a.txt");
    commit_on(&folder.path, "plan-1-work", "b.txt");
    git(&folder.path, &["update-ref", "-d", "refs/heads/plan-3-work"]);
    comments(&folder.path, "4", &[]);
    branch(&folder.path, "4", true);
    git(&folder.path, &["update-ref", "-d", "refs/remotes/origin/plan-4-work"]);
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(out, "Plans in the flow:\n\t1  plan-1-work  accepted, 2 not pushed, next: tester round 1 (wb start tester 1)\n\t2  plan-2-work  accepted, next: tester round 1 (wb start tester 2)\n\t3  plan-3-work  accepted, next: tester round 1 (wb start tester 3)\n\t4  plan-4-work  accepted, 1 not pushed, next: tester round 1 (wb start tester 4)\n");
}

#[test]
fn test_WB_STATUS_41_it_reads_the_refs_as_they_are_and_fetches_nothing() {
    let folder = set_up();
    // `origin` is a place that is not there: a fetch would fail and say so.
    git(&folder.path, &["remote", "add", "origin", "/nonexistent/origin.git"]);
    comments(&folder.path, "1", &[]);
    open(&folder.path, &["1"]);
    let run = wb(&folder.path, &["status"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stderr).is_empty(), "{}", text(&run.stderr));
    assert!(!folder.path.join(".git/FETCH_HEAD").exists());
}

#[test]
fn test_WB_STATUS_42_the_line_shows_the_change_that_change_of_branch_prints() {
    let folder = set_up();
    add_patterns(&folder.path, "change_of_branch: \"cat .tracker/{branch}.change\"\n");
    put(&folder.path, ".tracker/plan-129-work.change", "178\n");
    put(&folder.path, ".tracker/plan-130-work.change", "");
    for issue in ["129", "130", "131"] {
        comments(&folder.path, issue, &[]);
        branch(&folder.path, issue, true);
    }
    commit_on(&folder.path, "plan-129-work", "a.txt");
    let run = wb(&folder.path, &["status"], "");
    let out = text(&run.stdout);
    // 131 has no file for its `change_of_branch`: it is not read.
    assert_eq!(code(&run), Some(1));
    assert!(out.starts_with("Plans in the flow:\n\t129  plan-129-work  #178  accepted, 1 not pushed, next: tester round 1 (wb start tester 129)\n\t130  plan-130-work        accepted, next: tester round 1 (wb start tester 130)\n"), "{}", out);
    assert!(
        out.contains("\nNot read:\n  131  `change_of_branch` of watchbill.yml ended with 1\n"),
        "{}",
        out
    );
    assert!(!out.contains("131  plan-131-work"), "{}", out);
}

#[test]
fn test_WB_STATUS_42_an_open_change_does_not_decide_the_step() {
    let folder = set_up();
    add_patterns(&folder.path, "change_of_branch: \"echo 7\"\n");
    comments(&folder.path, "3", &["[stamp] coder round 1"]);
    branch(&folder.path, "3", true);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  #7  built, next: reviewer round 1 (wb start reviewer 3)\n"
    );
}

// ---- An issue that is done under squash merges (#155, the owner's decision of 2026-11-20) ----

/// Squash-merges the plan's branch into the checked-out default branch, and keeps the branch.
fn squash(folder: &Path, issue: &str) {
    git(folder, &["merge", "-q", "--squash", &format!("plan-{}-work", issue)]);
    git(
        folder,
        &["commit", "-q", "-m", &format!("Issue {} (#{})", issue, issue)],
    );
}

#[test]
fn test_WB_STATUS_32_a_branch_whose_whole_change_is_a_squash_commit_on_the_default_branch_is_done() {
    let folder = set_up();
    for issue in ["41", "42", "43"] {
        comments(&folder.path, issue, &[]);
        branch(&folder.path, issue, true);
    }
    // 41 is squashed and its branches kept, 42 is squashed and then has one more commit, 43 is not merged.
    squash(&folder.path, "41");
    squash(&folder.path, "42");
    commit_on(&folder.path, "plan-42-work", "later.txt");
    at_origin(&folder.path, "plan-42-work");
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t42  plan-42-work  accepted, next: tester round 1 (wb start tester 42)\n\t43  plan-43-work  accepted, next: tester round 1 (wb start tester 43)\n"
    );
}

#[test]
fn test_WB_STATUS_32_a_squash_with_another_diff_than_the_branchs_is_not_found_and_the_issue_stays() {
    let folder = set_up();
    comments(&folder.path, "41", &[]);
    branch(&folder.path, "41", true);
    // The squash commit holds one more file than the branch: its change is not the branch's.
    git(&folder.path, &["merge", "-q", "--squash", "plan-41-work"]);
    put(&folder.path, "extra.txt", "edited in the web page\n");
    git(&folder.path, &["add", "--", "extra.txt"]);
    git(&folder.path, &["commit", "-q", "-m", "Issue 41 (#41)"]);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t41  plan-41-work  accepted, next: tester round 1 (wb start tester 41)\n"
    );
}

#[test]
fn test_WB_STATUS_32_a_local_branch_whose_upstream_is_gone_is_done() {
    let folder = set_up();
    for issue in ["5", "6", "7"] {
        comments(&folder.path, issue, &[]);
        branch(&folder.path, issue, true);
    }
    git(&folder.path, &["remote", "add", "origin", "/nonexistent/origin.git"]);
    // 5 and 6 follow a branch at origin; at 5 it was deleted (as after `git fetch --prune`), 6 still has it, 7 follows none.
    for issue in ["5", "6"] {
        let name = format!("plan-{}-work", issue);
        git(&folder.path, &["config", &format!("branch.{}.remote", name), "origin"]);
        git(
            &folder.path,
            &[
                "config",
                &format!("branch.{}.merge", name),
                &format!("refs/heads/{}", name),
            ],
        );
    }
    git(&folder.path, &["update-ref", "-d", "refs/remotes/origin/plan-5-work"]);
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t6  plan-6-work  accepted, next: tester round 1 (wb start tester 6)\n\t7  plan-7-work  accepted, next: tester round 1 (wb start tester 7)\n"
    );
}

#[test]
fn test_WB_STATUS_32_a_refs_listing_that_fails_ends_with_2_and_lists_nothing() {
    let folder = set_up();
    comments(&folder.path, "1", &[]);
    open(&folder.path, &["1"]);
    fs::write(folder.path.join(".git/packed-refs"), "garbage\n").unwrap();
    let run = wb(&folder.path, &["status"], "");
    assert_eq!(code(&run), Some(2), "{}", text(&run.stdout));
    assert!(text(&run.stdout).is_empty(), "{}", text(&run.stdout));
    assert!(text(&run.stderr).starts_with("wb status:"), "{}", text(&run.stderr));
}

// ---- The squash check reads the default branch once (#559) ----

/// Branches of `origin` alone, `plan-<n>-work` for each `n`, each with one file of its own, each squash-merged
/// into the checked-out default branch and never deleted, as the branches of pull requests merged on GitHub.
fn squashed_at_origin(folder: &Path, issues: std::ops::Range<u32>) {
    let back = default_branch(folder);
    for issue in issues {
        let name = format!("plan-{}-work", issue);
        let file = format!("done-{}.txt", issue);
        git(folder, &["checkout", "-q", "-b", &name]);
        put(folder, &file, &format!("work of {}\n", issue));
        git(folder, &["add", "--", &file]);
        git(folder, &["commit", "-q", "-m", "Work"]);
        git(folder, &["checkout", "-q", &back]);
        at_origin(folder, &name);
        squash(folder, &issue.to_string());
        git(folder, &["branch", "-q", "-D", &name]);
    }
}

/// A folder with a `git` that writes the words of each call as one line of `calls` in the folder, then runs the
/// git of `PATH`, and the `PATH` that finds it first. The folder is held until the test ends.
fn counting_git() -> (Folder, String) {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var("PATH").unwrap_or_default();
    let real = path
        .split(':')
        .map(|dir| Path::new(dir).join("git"))
        .find(|git| git.is_file())
        .expect("no git on PATH");
    let folder = folder_named("counting-git");
    let script = folder.path.join("git");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            folder.path.join("calls").display(),
            real.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", folder.path.display(), path);
    (folder, path)
}

/// `wb status` with the counting `git` first on `PATH`: its output, its exit status and the words of each git call.
fn status_counted(folder: &Path) -> (String, Option<i32>, Vec<String>) {
    let (counter, path) = counting_git();
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("status")
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .env("PATH", path)
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started");
    let calls = fs::read_to_string(counter.path.join("calls"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    (text(&run.stdout), code(&run), calls)
}

/// The calls that read the log of the default branch with its patches: `git log` with `-p` or `--patch`.
fn logs_with_patches(calls: &[String]) -> Vec<&String> {
    calls
        .iter()
        .filter(|call| {
            let words: Vec<&str> = call.split_whitespace().collect();
            words.contains(&"log") && (words.contains(&"-p") || words.contains(&"--patch"))
        })
        .collect()
}

#[test]
fn test_WB_STATUS_153_git_log_p_of_the_default_branch_is_read_at_most_once_however_many_branches_are_squashed() {
    let folder = set_up();
    comments(&folder.path, "1", &[]);
    branch(&folder.path, "1", true);
    squashed_at_origin(&folder.path, 100..112);
    let (out, status, calls) = status_counted(&folder.path);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t1  plan-1-work  accepted, next: tester round 1 (wb start tester 1)\n"
    );
    let logs = logs_with_patches(&calls);
    assert!(
        logs.len() <= 1,
        "git log -p was run {} times for 12 squashed branches: {:#?}",
        logs.len(),
        logs
    );
}

#[test]
fn test_WB_STATUS_154_the_git_commands_grow_by_at_most_three_for_each_squashed_branch_and_the_same_plans_are_listed() {
    let folder = set_up();
    for issue in ["1", "2"] {
        comments(&folder.path, issue, &[]);
        branch(&folder.path, issue, true);
    }
    // 2 is squashed and its branches kept: it is done, as before; 1 is still open.
    squash(&folder.path, "2");
    let listed = "Plans in the flow:\n\t1  plan-1-work  accepted, next: tester round 1 (wb start tester 1)\n";
    squashed_at_origin(&folder.path, 100..110);
    let (out, status, fewer) = status_counted(&folder.path);
    assert_eq!(status, Some(0));
    assert_eq!(out, listed);
    squashed_at_origin(&folder.path, 110..130);
    let (out, status, more) = status_counted(&folder.path);
    assert_eq!(status, Some(0));
    assert_eq!(out, listed);
    // Twenty branches more: each needs its merge base, its diff and the patch id of the diff, and nothing more.
    let grown = more.len().saturating_sub(fewer.len());
    assert!(
        grown <= 3 * 20,
        "20 squashed branches more took {} git commands more ({} against {}): more than 3 for each",
        grown,
        more.len(),
        fewer.len()
    );
}

#[test]
fn test_WB_STATUS_154_a_branch_whose_patch_is_an_older_commit_of_the_default_branch_than_its_own_base_stays() {
    let folder = set_up();
    for issue in ["1", "3"] {
        comments(&folder.path, issue, &[]);
    }
    // 1 branches early, so the one log of the default branch starts before 3's own merge base.
    branch(&folder.path, "1", true);
    // The default branch adds 3's file and then removes it, before 3 branches and adds the same file again: the
    // older commit has 3's patch, but 3's merge base holds it, so 3 is not merged.
    put_committed(&folder.path, "work-3.txt", "work\n");
    git(&folder.path, &["rm", "-q", "--", "work-3.txt"]);
    git(&folder.path, &["commit", "-q", "-m", "Remove"]);
    branch(&folder.path, "3", true);
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t1  plan-1-work  accepted, next: tester round 1 (wb start tester 1)\n\t3  plan-3-work  accepted, next: tester round 1 (wb start tester 3)\n"
    );
}

// ---- The default branch is read once in a run, not once for each plan (#565) ----

/// `wb status` and `args` with the counting `git` first on `PATH`: its output, its exit status and the words of each
/// git call.
fn status_counted_with(folder: &Path, args: &[&str]) -> (String, Option<i32>, Vec<String>) {
    let (counter, path) = counting_git();
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("status")
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .env("PATH", path)
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started");
    let calls = fs::read_to_string(counter.path.join("calls"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    (text(&run.stdout), code(&run), calls)
}

/// The calls that read where the default branch of `origin` points: `git symbolic-ref` of `refs/remotes/origin/HEAD`.
fn symbolic_refs(calls: &[String]) -> Vec<&String> {
    calls
        .iter()
        .filter(|call| {
            let words: Vec<&str> = call.split_whitespace().collect();
            words.contains(&"symbolic-ref") && words.contains(&"refs/remotes/origin/HEAD")
        })
        .collect()
}

/// Twelve plans in the flow, each accepted with a stamp on its job's ref, and `origin/HEAD` naming the default
/// branch, as in a clone.
fn many_plans() -> Folder {
    let folder = set_up();
    let default = default_branch(&folder.path);
    at_origin(&folder.path, &default);
    git(
        &folder.path,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            &format!("refs/remotes/origin/{}", default),
        ],
    );
    for issue in 1..=12 {
        let issue = issue.to_string();
        comments(&folder.path, &issue, &["[stamp] tester round 1"]);
        branch(&folder.path, &issue, true);
    }
    folder
}

#[test]
fn test_WB_STATUS_159_wb_status_runs_git_symbolic_ref_at_most_once_however_many_plans_it_lists() {
    let folder = many_plans();
    let (out, status, calls) = status_counted_with(&folder.path, &[]);
    assert_eq!(status, Some(0), "{}", out);
    for issue in 1..=12 {
        let line = format!("{} plan-{}-work", issue, issue);
        assert!(
            out.lines()
                .any(|listed| listed.split_whitespace().take(2).collect::<Vec<_>>().join(" ") == line),
            "plan {} is not listed:\n{}",
            issue,
            out
        );
    }
    let read = symbolic_refs(&calls);
    assert!(
        read.len() <= 1,
        "git symbolic-ref was run {} times for 12 plans: {:#?}",
        read.len(),
        read
    );
    // The keys are read once a run too: the list of signers is looked up on the default branch at most once.
    let listed: Vec<&String> = calls
        .iter()
        .filter(|call| {
            let words: Vec<&str> = call.split_whitespace().collect();
            words.contains(&"ls-tree") && words.last() == Some(&".watchbill/signers")
        })
        .collect();
    assert!(
        listed.len() <= 1,
        "git ls-tree of .watchbill/signers was run {} times for 12 plans: {:#?}",
        listed.len(),
        listed
    );
}

#[test]
fn test_WB_STATUS_160_the_json_form_and_one_plan_run_git_symbolic_ref_at_most_once() {
    let folder = many_plans();
    let (out, status, calls) = status_counted_with(&folder.path, &["--format", "json"]);
    assert_eq!(status, Some(0), "{}", out);
    // A line for the repository and one for each plan.
    assert_eq!(out.lines().count(), 13, "{}", out);
    let read = symbolic_refs(&calls);
    assert!(
        read.len() <= 1,
        "wb status --format json ran git symbolic-ref {} times for 12 plans: {:#?}",
        read.len(),
        read
    );
    let (out, status, calls) = status_counted_with(&folder.path, &["7"]);
    assert_eq!(status, Some(0), "{}", out);
    assert!(out.contains("plan-7-work"), "{}", out);
    let read = symbolic_refs(&calls);
    assert!(
        read.len() <= 1,
        "wb status 7 ran git symbolic-ref {} times: {:#?}",
        read.len(),
        read
    );
}

#[test]
fn test_WB_STATUS_37_a_malformed_issue_address_does_not_fail_the_list_that_never_runs_it() {
    let folder = set_up();
    add_patterns(&folder.path, "issue_address: [one, two]\n");
    comments(&folder.path, "1", &[]);
    open(&folder.path, &["1"]);
    let (out, status) = stdout(&folder.path, &["status"]);
    assert_eq!(status, Some(0));
    assert_eq!(out, "");
}

// ---- WB-STATUS-53 to 55: who the newest answer waits for (#226) ----

#[test]
fn test_WB_STATUS_53_one_issue_says_which_role_the_newest_answer_waits_for() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            "[questions] 54.coder q3 q4",
            "[answers] 54.coder q3>tester q4>coder",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, status) = stdout(&folder.path, &["status", "54"]);
    assert_eq!(status, Some(0));
    assert!(out.contains("\nwaits for: coder (54.coder.q4)\n"), "{}", out);
    assert!(!out.contains("waits for: tester"), "{}", out);
}

#[test]
fn test_WB_STATUS_53_the_newest_answer_that_names_a_role_decides() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            "[questions] 54.coder q3 q4",
            "[answers] 54.coder q3>tester",
            "[answers] 54.coder q4",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(out.contains("\nwaits for: tester (54.coder.q3)\n"), "{}", out);
}

#[test]
fn test_WB_STATUS_53_an_answer_for_a_person_says_person() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &["[stamp] coder round 1", "[questions] 54.coder q3"],
    );
    branch(&folder.path, "54", true);
    // The answer comes after the acceptance: an acceptance after it would end the wait (WB-STATUS-441).
    stamps_on_ref(&folder.path, "54", &["[answers] 54.coder q3>person"]);
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(out.contains("\nwaits for: person (54.coder.q3)\n"), "{}", out);
}

#[test]
fn test_WB_STATUS_53_an_answer_of_the_planner_names_its_question_without_a_role_in_the_name() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(&folder.path, "54", &["[questions] 54 q1", "[answers] 54 q1>planner"]);
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(out.contains("\nwaits for: planner (54.q1)\n"), "{}", out);
}

#[test]
fn test_WB_STATUS_53_the_list_prints_no_waits_for_line() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            "[questions] 54.coder q3",
            "[answers] 54.coder q3>tester",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, _) = stdout(&folder.path, &["status"]);
    assert!(!out.contains("waits for"), "{}", out);
}

#[test]
fn test_WB_STATUS_54_an_answer_of_0_10_0_closes_its_question_and_names_no_role() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            "[questions] 54.coder q3",
            "[answers] 54.coder q3",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, status) = stdout(&folder.path, &["status", "54"]);
    assert_eq!(status, Some(0));
    assert!(!out.contains("waits for"), "{}", out);
    assert!(!out.contains("questions open"), "{}", out);
}

#[test]
fn test_WB_STATUS_56_a_stamp_of_the_role_newer_than_the_answer_clears_waits_for() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            "[questions] 54.coder q3",
            "[answers] 54.coder q3>tester",
            "[stamp] tester round 2",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(!out.contains("waits for"), "{}", out);
}

#[test]
fn test_WB_STATUS_56_a_stamp_of_another_role_or_before_the_answer_does_not() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &[
            "[stamp] tester round 1",
            "[questions] 54.coder q3",
            "[answers] 54.coder q3>tester",
            "[stamp] coder round 2",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(out.contains("\nwaits for: tester (54.coder.q3)\n"), "{}", out);
}

#[test]
fn test_WB_STATUS_56_person_is_never_cleared_by_a_stamp() {
    let folder = set_up_as("accept,start,answer,unattended");
    open(&folder.path, &["54"]);
    comments(&folder.path, "54", &["[questions] 54.coder q3"]);
    branch(&folder.path, "54", true);
    // The answer comes after the acceptance, which would end the wait (WB-STATUS-441); the stamps after it do not.
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[answers] 54.coder q3>person",
            "[stamp] coder round 2",
            "[stamp] tester round 2",
            "[stamp] coder round 3\ntime: 2000-01-01T00:00:00Z\nstarted: unattended\n",
        ],
    );
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(out.contains("\nwaits for: person (54.coder.q3)\n"), "{}", out);
}

#[test]
fn test_WB_STATUS_57_a_word_that_is_no_role_closes_the_question_and_names_none() {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            "[questions] 54.coder q3",
            "[answers] 54.coder q3>optional",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(!out.contains("waits for"), "{}", out);
    assert!(!out.contains("questions open"), "{}", out);
}

// ---- #300: a stage only where its work came back, and a round that brought nothing back is said ----

/// A folder of the lines of one start, as `wb start` leaves it, below `state`: its stamp, its outcome, and `back` where
/// one is given.
fn session(state: &Path, role: &str, issue: &str, round: u32, outcome: &str, back: Option<&str>) {
    let folder = state
        .join("watchbill/sessions")
        .join(format!("2026-11-24T10{:02}00Z-{}-{}", round, role, issue));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("stamp"), format!("[stamp] {} round {}\n", role, round)).unwrap();
    fs::write(folder.join("outcome"), outcome).unwrap();
    if let Some(back) = back {
        fs::write(folder.join("back"), back).unwrap();
    }
}

const ENDED: &str = "outcome: ended\nstatus: 0\nseconds: 5\n";
const TAKEN: &str = "taken: 1a2b3c4 Write the tests\nview: removed\n";
const NOTHING: &str = "view: removed\n";

/// `wb status` with the state folder `state`.
fn status_in(folder: &Path, state: &Path, args: &[&str]) -> (String, Option<i32>) {
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("status")
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env().into_iter().filter(|(name, _)| name != "XDG_STATE_HOME"))
        .env("XDG_STATE_HOME", state)
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started");
    (text(&run.stdout), code(&run))
}

/// Issue 3 with a tester round and a build round stamped, and a state folder.
fn stamped_3() -> (Folder, Folder) {
    let folder = set_up();
    open(&folder.path, &["3"]);
    comments(&folder.path, "3", &["[stamp] tester round 1", "[stamp] coder round 1"]);
    branch(&folder.path, "3", true);
    (folder, common::folder())
}

#[test]
fn test_WB_STATUS_79_a_build_round_that_brought_nothing_back_leaves_the_issue_at_tested() {
    let (folder, state) = stamped_3();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(&state.path, "coder", "3", 1, ENDED, Some(NOTHING));
    let (out, status) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  tested, next: coder round 2 (wb start coder 3)\n"
    );
}

#[test]
fn test_WB_STATUS_79_a_tester_round_that_brought_nothing_back_leaves_the_issue_at_accepted() {
    let (folder, state) = stamped_3();
    comments(&folder.path, "3", &["[stamp] tester round 1"]);
    session(
        &state.path,
        "tester",
        "3",
        1,
        ENDED,
        Some("failed: the branch moved\nview: kept /somewhere\n"),
    );
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  accepted, next: tester round 2 (wb start tester 3)\n"
    );
}

#[test]
fn test_WB_STATUS_80_a_build_round_that_brought_a_commit_back_is_built() {
    let (folder, state) = stamped_3();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(&state.path, "coder", "3", 1, ENDED, Some(TAKEN));
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  built, next: reviewer round 1 (wb start reviewer 3)\n"
    );
}

#[test]
fn test_WB_STATUS_80_a_take_back_later_that_took_a_commit_counts_for_its_round() {
    let (folder, state) = stamped_3();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(
        &state.path,
        "coder",
        "3",
        1,
        ENDED,
        Some("not taken: 1a2b3c4 Build it\nview: kept /somewhere\ntake-back\ntaken: 5d6e7f8 Build it\nview: removed\n"),
    );
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  built, next: reviewer round 1 (wb start reviewer 3)\n"
    );
}

#[test]
fn test_WB_STATUS_81_a_round_with_no_record_on_this_machine_counts_by_its_stamp() {
    let (folder, state) = stamped_3();
    // No folder of a start at all.
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  built, next: reviewer round 1 (wb start reviewer 3)\n"
    );
    // A folder with no `back`.
    session(
        &state.path,
        "coder",
        "3",
        1,
        "outcome: ended\nstatus: 1\nseconds: 5\n",
        None,
    );
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  built, next: reviewer round 1 (wb start reviewer 3)\n"
    );
    // A session that still runs: its process is one that is read as `wb` (a copy of `sh` named `wb`, as the tests of
    // #704 have it: on Enterprise Linux 9 `sleep` is a script run by `coreutils`, whose process is not read as `wb`).
    let program = state.path.join("wb");
    let mut running = stand_in("/bin/sh", &program, &["-c", "while :; do sleep 1; done"]);
    fs::write(
        state.path.join("watchbill/sessions/2026-11-24T100100Z-coder-3/outcome"),
        format!("outcome: running\npid: {}\n", running.id()),
    )
    .unwrap();
    fs::write(
        state.path.join("watchbill/sessions/2026-11-24T100100Z-coder-3/back"),
        NOTHING,
    )
    .unwrap();
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    let _ = running.kill();
    let _ = running.wait();
    // While the session runs, no next round is named (WB-STATUS-369, 399), and the round counts by its stamp.
    assert_eq!(out, "Plans in the flow:\n\t3  plan-3-work  built\n");
}

#[test]
fn test_WB_STATUS_81_a_start_of_another_issue_or_another_round_says_nothing_of_this_one() {
    let (folder, state) = stamped_3();
    session(&state.path, "coder", "33", 1, ENDED, Some(NOTHING));
    session(&state.path, "coder", "3", 2, ENDED, Some(NOTHING));
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  built, next: reviewer round 1 (wb start reviewer 3)\n"
    );
}

#[test]
fn test_WB_STATUS_82_one_issue_says_the_round_that_brought_nothing_back() {
    let (folder, state) = stamped_3();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(&state.path, "coder", "3", 1, ENDED, Some(NOTHING));
    let (out, _) = status_in(&folder.path, &state.path, &["3"]);
    assert!(
        out.starts_with("Plans in the flow:\n\t3  plan-3-work  tested, next: coder round 2 (wb start coder 3)\n"),
        "{}",
        out
    );
    assert!(
        out.lines().any(|line| line == "coder round 1: no commit came back"),
        "{}",
        out
    );
    assert!(!out.contains("tester round 1: no commit"), "{}", out);
    // The list says nothing of it.
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert!(!out.contains("no commit came back"), "{}", out);
}

#[test]
fn test_WB_STATUS_84_a_review_round_is_not_held_to_a_commit() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    comments(
        &folder.path,
        "3",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    branch(&folder.path, "3", true);
    let state = common::folder();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(&state.path, "coder", "3", 1, ENDED, Some(TAKEN));
    session(&state.path, "reviewer", "3", 1, ENDED, Some(NOTHING));
    let (out, _) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  reviewed, next: fixer round 1 (wb start fixer 3)\n"
    );
    let (out, _) = status_in(&folder.path, &state.path, &["3"]);
    assert!(!out.contains("no commit came back"), "{}", out);
}

#[test]
fn test_WB_STATUS_82_a_round_before_the_last_planner_stamp_is_not_said() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    comments(
        &folder.path,
        "3",
        &[
            "[stamp] coder round 1",
            "[stamp] planner round 2",
            "[stamp] tester round 1",
        ],
    );
    branch(&folder.path, "3", true);
    let state = common::folder();
    session(&state.path, "coder", "3", 1, ENDED, Some(NOTHING));
    session(&state.path, "tester", "3", 1, ENDED, Some(NOTHING));
    let (out, _) = status_in(&folder.path, &state.path, &["3"]);
    assert!(!out.contains("coder round 1: no commit came back"), "{}", out);
    assert!(out.contains("tester round 1: no commit came back"), "{}", out);
}

#[test]
fn test_WB_STATUS_82_a_round_that_a_revert_took_back_is_not_said() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    comments(
        &folder.path,
        "3",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[revert] coder round 1",
        ],
    );
    branch(&folder.path, "3", true);
    let state = common::folder();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(&state.path, "coder", "3", 1, ENDED, Some(NOTHING));
    let (out, _) = status_in(&folder.path, &state.path, &["3"]);
    assert!(!out.contains("no commit came back"), "{}", out);
}

// ---- #284: `wb status` as `git status`: by whose move, coloured, with git's short and porcelain forms ----

/// `wb status` run in a home of its own: its `HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` are the test's, and no
/// terminal is on standard output, as with a pipe.
fn run_status(folder: &Path, args: &[&str]) -> std::process::Output {
    run_status_in(folder, None, args)
}

fn run_status_in(folder: &Path, state: Option<&Path>, args: &[&str]) -> std::process::Output {
    let home = common::folder_named("home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .arg("status")
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(
            env()
                .into_iter()
                .filter(|(name, _)| name != "HOME" && name != "XDG_CONFIG_HOME" && name != "XDG_STATE_HOME"),
        )
        .env("HOME", &home.path)
        .env("XDG_CONFIG_HOME", home.path.join(".config"))
        .env("GIT_CONFIG_GLOBAL", home.path.join("gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("XDG_STATE_HOME", state.unwrap_or(Path::new(NO_STATE)))
        .env_remove("NO_COLOR")
        .stdin(Stdio::null());
    command.output().expect("wb could not be started")
}

fn said(folder: &Path, args: &[&str]) -> (String, Option<i32>) {
    let run = run_status(folder, args);
    (text(&run.stdout), code(&run))
}

/// The mock-up of the issue: 176 has a question open, 184 is planned and waits for its acceptance, and the others are
/// an agent's move.
fn mock_up() -> Folder {
    let folder = set_up();
    open(&folder.path, &["175", "176", "177", "179", "183", "184"]);
    comments(&folder.path, "175", &[]);
    comments(&folder.path, "176", &["[stamp] coder round 1"]);
    stamps_on_ref(&folder.path, "176", &["[questions] 176.coder q1\n\nq1: Which one?\n"]);
    comments(
        &folder.path,
        "177",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    comments(
        &folder.path,
        "179",
        &["[stamp] tester round 1", "[stamp] coder round 1"],
    );
    comments(&folder.path, "183", &["[stamp] tester round 1"]);
    comments(&folder.path, "184", &[]);
    for issue in ["175", "176", "177", "179", "183"] {
        branch(&folder.path, issue, true);
    }
    branch(&folder.path, "184", false);
    folder
}

const WAITING: &str = "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n  (use \"wb answer <plan>...\" to answer its questions)\n\t184  plan-184-work  planned\n\t176  plan-176-work  built, 1 question open\n";
const FLOW: &str = "Plans in the flow:\n\t175  plan-175-work  accepted, next: tester round 1 (wb start tester 175)\n\t183  plan-183-work  tested, next: coder round 1 (wb start coder 183)\n\t179  plan-179-work  built, next: reviewer round 1 (wb start reviewer 179)\n\t177  plan-177-work  reviewed, next: fixer round 1 (wb start fixer 177)\n";

#[test]
fn test_WB_STATUS_103_jobs_are_under_the_heading_of_whose_move_it_is() {
    let folder = mock_up();
    let (out, status) = said(&folder.path, &[]);
    assert_eq!(status, Some(0));
    assert_eq!(out, format!("{}\n{}", WAITING, FLOW));
}

#[test]
fn test_WB_STATUS_103_a_heading_with_no_job_is_not_printed() {
    let folder = set_up();
    open(&folder.path, &["3", "4"]);
    comments(&folder.path, "3", &[]);
    comments(&folder.path, "4", &["[stamp] tester round 1"]);
    branch(&folder.path, "3", true);
    branch(&folder.path, "4", true);
    let (out, _) = said(&folder.path, &[]);
    assert_eq!(
        out,
        "Plans in the flow:\n\t3  plan-3-work  accepted, next: tester round 1 (wb start tester 3)\n\t4  plan-4-work  tested, next: coder round 1 (wb start coder 4)\n"
    );
    let folder = set_up();
    open(&folder.path, &["3"]);
    comments(&folder.path, "3", &[]);
    branch(&folder.path, "3", false);
    let (out, _) = said(&folder.path, &[]);
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t3  plan-3-work  planned\n"
    );
}

#[test]
fn test_WB_STATUS_104_each_line_ends_with_the_stage_word_and_no_letter_stands_for_it() {
    let folder = at_every_step();
    let (out, status) = said(&folder.path, &[]);
    assert_eq!(status, Some(0));
    // Since #722 (WB-STATUS-399) the line of a plan an agent moves goes on after its stage word with the next round.
    for (issue, word) in [
        ("2", "planned"),
        ("3", "accepted, next: tester round 1 (wb start tester 3)"),
        ("4", "tested, next: coder round 1 (wb start coder 4)"),
        ("5", "built, next: reviewer round 1 (wb start reviewer 5)"),
        ("6", "reviewed, next: fixer round 1 (wb start fixer 6)"),
        ("7", "fixed, next: reviewer round 2 (wb start reviewer 7)"),
    ] {
        let line = format!("\t{}  plan-{}-work  {}\n", issue, issue, word);
        assert!(out.contains(&line), "{:?} not in {}", line, out);
    }
    // The old words of the steps are no heading any more.
    for old in [
        "Planned:",
        "Accepted:",
        "Tested:",
        "Built:",
        "Reviewed:",
        "Fixed:",
        "Not planned:",
        "Questions open:",
        "Needs a person:",
    ] {
        assert!(!out.contains(old), "{} in {}", old, out);
    }
}

#[test]
fn test_WB_STATUS_105_a_job_not_broken_down_is_not_listed() {
    let folder = set_up();
    open(&folder.path, &["1"]);
    comments(&folder.path, "1", &[]);
    let run = run_status(&folder.path, &[]);
    assert_eq!(code(&run), Some(0));
    assert_eq!(text(&run.stdout), "");
    assert_eq!(said(&folder.path, &["--short"]).0, "");
    assert_eq!(said(&folder.path, &["--porcelain"]).0, "");
}

#[test]
fn test_WB_STATUS_105_a_job_not_broken_down_that_waits_for_a_person_is_listed_with_no_stage_word() {
    let folder = set_up();
    open(&folder.path, &["178"]);
    comments(&folder.path, "178", &["[questions] 178 q1 q2"]);
    let (out, _) = said(&folder.path, &[]);
    assert_eq!(out, "Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t178  plan-178-work  2 questions open\n");
}

#[test]
fn test_WB_STATUS_106_the_hints_are_in_gits_form_and_only_for_what_a_job_of_the_heading_can_do() {
    let folder = set_up();
    open(&folder.path, &["5"]);
    comments(&folder.path, "5", &["[questions] 5 q1"]);
    let (out, _) = said(&folder.path, &[]);
    assert!(
        out.contains("\n  (use \"wb answer <plan>...\" to answer its questions)\n"),
        "{}",
        out
    );
    assert!(!out.contains("wb accept <plan>"), "{}", out);
    // Every hint line is two spaces, a bracket, `use "...", to ...` and a bracket; the flow has none.
    let folder = mock_up();
    let (out, _) = said(&folder.path, &[]);
    for line in out.lines().filter(|line| line.contains("(use ")) {
        assert!(
            line.starts_with("  (use \"wb ") && line.ends_with(')') && line.contains("\" to "),
            "{}",
            line
        );
    }
    let flow = out.split("Plans in the flow:").nth(1).unwrap();
    assert!(!flow.contains("(use"), "{}", out);
}

#[test]
fn test_WB_STATUS_107_status_hints_false_in_watchbill_yml_turns_the_hints_off() {
    let folder = mock_up();
    add_patterns(&folder.path, "status_hints: false\n");
    let (out, status) = said(&folder.path, &[]);
    assert_eq!(status, Some(0));
    assert!(!out.contains("(use"), "{}", out);
    assert!(
        out.contains("\t176  plan-176-work  built, 1 question open\n"),
        "{}",
        out
    );
    assert!(!said(&folder.path, &["176"]).0.contains("(use"));
}

#[test]
fn test_WB_STATUS_107_status_hints_true_keeps_them_and_a_value_that_is_no_boolean_is_refused() {
    let folder = mock_up();
    add_patterns(&folder.path, "status_hints: true\n");
    assert_eq!(said(&folder.path, &[]).0, format!("{}\n{}", WAITING, FLOW));
    let folder = mock_up();
    add_patterns(&folder.path, "status_hints: sometimes\n");
    // A value that is no boolean ends with 1, as every value of `watchbill.yml` that the loader refuses, in every form.
    for args in [&[][..], &["-s"], &["--porcelain"]] {
        let run = run_status(&folder.path, args);
        assert_eq!(code(&run), Some(1), "{:?}", args);
        assert!(text(&run.stdout).is_empty());
        assert!(text(&run.stderr).contains("status_hints"), "{}", text(&run.stderr));
    }
    // `wb check` names it.
    let check = wb(&folder.path, &["check"], "");
    assert_eq!(code(&check), Some(1), "{}", text(&check.stdout));
    assert!(
        text(&check.stdout).contains("status_hints") || text(&check.stderr).contains("status_hints"),
        "{}{}",
        text(&check.stdout),
        text(&check.stderr)
    );
    // A word that YAML may read as a boolean is refused too: only `true` and `false` are written.
    let folder = mock_up();
    add_patterns(&folder.path, "status_hints: no\n");
    assert_eq!(code(&run_status(&folder.path, &[])), Some(1));
}

#[test]
fn test_WB_STATUS_108_colour_is_red_for_waiting_and_green_for_the_flow_as_git_colours_what_is_not_staged_and_what_is() {
    let folder = mock_up();
    let (out, status) = said(&folder.path, &["--color=always"]);
    assert_eq!(status, Some(0));
    let expected = format!("{}\n{}", WAITING, FLOW);
    let red = |line: &str| format!("\t\x1b[31m{}\x1b[m\n", line.trim_start_matches('\t'));
    let green = |line: &str| format!("\t\x1b[32m{}\x1b[m\n", line.trim_start_matches('\t'));
    let mut want = expected.clone();
    for line in expected.lines().filter(|line| line.starts_with('\t')) {
        let coloured = if line.contains("176") || line.contains("184") {
            red(line)
        } else {
            green(line)
        };
        want = want.replace(&format!("{}\n", line), &coloured);
    }
    assert_eq!(out, want);
    // The headings and the hints are not coloured: whose move it is is said by the heading too.
    assert!(out.contains("Plans waiting for you:\n  (use "), "{:?}", out);
}

#[test]
fn test_WB_STATUS_108_there_is_no_colour_in_a_pipe_nor_with_never_and_color_alone_is_always() {
    let folder = mock_up();
    let plain = format!("{}\n{}", WAITING, FLOW);
    assert_eq!(said(&folder.path, &[]).0, plain);
    assert_eq!(said(&folder.path, &["--color=auto"]).0, plain);
    assert_eq!(said(&folder.path, &["--color=never"]).0, plain);
    assert!(said(&folder.path, &["--color"]).0.contains("\x1b[32m"));
    assert_eq!(
        said(&folder.path, &["--color=always"]).0,
        said(&folder.path, &["--color"]).0
    );
    let run = run_status(&folder.path, &["--color=sometimes"]);
    assert_eq!(code(&run), Some(2));
    assert!(text(&run.stderr).contains("sometimes"), "{}", text(&run.stderr));
    assert_eq!(
        code(&run_status(&folder.path, &["--color=never", "--color=always"])),
        Some(2)
    );
}

const SHORT: &str = "A  175 plan-175-work\nBQ 176 plan-176-work\nR  177 plan-177-work\nB  179 plan-179-work\nT  183 plan-183-work\nPP 184 plan-184-work\n";

#[test]
fn test_WB_STATUS_109_short_is_one_line_a_job_with_two_columns_as_git_has_them() {
    let folder = mock_up();
    for flag in ["--short", "-s"] {
        let (out, status) = said(&folder.path, &[flag]);
        assert_eq!(status, Some(0), "{}", flag);
        assert_eq!(out, SHORT, "{}", flag);
    }
    // Coloured as git does: the first column green, the second red, and a blank column not at all.
    let (out, _) = said(&folder.path, &["-s", "--color=always"]);
    assert!(out.contains("\x1b[32mA\x1b[m  175 plan-175-work\n"), "{:?}", out);
    assert!(
        out.contains("\x1b[32mB\x1b[m\x1b[31mQ\x1b[m 176 plan-176-work\n"),
        "{:?}",
        out
    );
    assert!(
        out.contains("\x1b[32mP\x1b[m\x1b[31mP\x1b[m 184 plan-184-work\n"),
        "{:?}",
        out
    );
    // No hint and no heading.
    assert!(!said(&folder.path, &["-s"]).0.contains("(use"));
}

#[test]
fn test_WB_STATUS_110_porcelain_is_the_same_fixed_lines_with_no_colour_and_no_hint() {
    let folder = mock_up();
    let (out, status) = said(&folder.path, &["--porcelain"]);
    assert_eq!(status, Some(0));
    assert_eq!(out, SHORT);
    assert_eq!(said(&folder.path, &["--porcelain", "--color=always"]).0, SHORT);
    // Of `--short` and `--porcelain` the one given last wins, as in git.
    assert_eq!(
        said(&folder.path, &["--short", "--porcelain", "--color=always"]).0,
        SHORT
    );
    assert_eq!(said(&folder.path, &["-s", "--porcelain", "--color=always"]).0, SHORT);
    let coloured = said(&folder.path, &["--porcelain", "-s", "--color=always"]).0;
    assert!(
        coloured.contains("\x1b[32mA\x1b[m  175 plan-175-work\n"),
        "{:?}",
        coloured
    );
    assert_eq!(
        said(&folder.path, &["--porcelain", "--short", "--color=never"]).0,
        SHORT
    );
    add_patterns(&folder.path, "status_hints: true\n");
    assert_eq!(said(&folder.path, &["--porcelain"]).0, SHORT);
}

#[test]
fn test_WB_STATUS_111_short_and_porcelain_of_one_issue_and_of_a_stage_print_the_lines_that_match() {
    let folder = mock_up();
    assert_eq!(said(&folder.path, &["-s", "176"]).0, "BQ 176 plan-176-work\n");
    assert_eq!(said(&folder.path, &["--porcelain", "184"]).0, "PP 184 plan-184-work\n");
    assert_eq!(
        said(&folder.path, &["-s", "--stage", "built"]).0,
        "BQ 176 plan-176-work\nB  179 plan-179-work\n"
    );
    // An issue that the tracker knows, with no plan's ref and no branch here, is no plan (#573): no line, and said so.
    comments(&folder.path, "999", &[]);
    let run = run_status(&folder.path, &["-s", "999"]);
    assert_eq!((text(&run.stdout).as_str(), code(&run)), ("", Some(1)));
    assert_eq!(text(&run.stderr), "wb status: no plan 999\n");
}

/// Checks that `wb status -s <plan>` and `--porcelain <plan>` print the one line that the list prints for `plan`, which
/// has no branch: `letters`, and the 12 hex digits of its hash (#671).
fn by_name_as_in_the_list(folder: &Path, plan: &str, letters: &str) {
    let want = format!("{} {}\n", letters, &plan[..12]);
    for flag in ["-s", "--porcelain"] {
        let (list, _) = said(folder, &[flag]);
        assert_eq!(
            format!("{}\n", short_of(&list, &plan[..12])),
            want,
            "{}: {:?}",
            flag,
            list
        );
        assert_eq!(
            said(folder, &[flag, plan]),
            (want.clone(), Some(0)),
            "{} {}",
            flag,
            plan
        );
    }
}

#[test]
fn test_WB_STATUS_111_a_plan_written_and_not_accepted_with_no_branch_prints_by_name_the_line_of_the_list() {
    let (folder, plan) = plan_54_written();
    // A second plan in the list: by name, the line of the plan asked for alone.
    plan_named(&folder.path, "55", "The doors close before the train moves.");

    by_name_as_in_the_list(&folder.path, &plan, "PP");
}

#[test]
fn test_WB_STATUS_111_a_plan_with_no_file_stale_or_accepted_with_no_branch_prints_by_name_the_line_of_the_list() {
    // 54 is accepted, `brakes` is stale and 55 has no file.
    let (folder, accepted) = plan_54_no_file();
    // The round is before the acceptance, whatever the clock says: else the plan is planned again after it.
    let round = "[stamp] planner round 1\ntime: 2000-01-01T00:00:00Z\n";
    stamps_on_ref(&folder.path, &accepted, &[round]);
    file_on_ref(&folder.path, &accepted, &BARE_ISSUE.replace("{issue}", &accepted));
    let run = wb(&folder.path, &["accept", "--no-commit", "--", &accepted], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let stale = two_jobs_stale(&folder.path);
    let no_file = plan_named(&folder.path, "55", "The doors close before the train moves.");

    by_name_as_in_the_list(&folder.path, &no_file, " L");
    by_name_as_in_the_list(&folder.path, &stale, "PL");
    by_name_as_in_the_list(&folder.path, &accepted, "A ");
}

#[test]
fn test_WB_STATUS_111_a_plan_removed_or_merged_that_the_list_leaves_out_prints_nothing_by_name() {
    // Each has a stage still, from its file or its stamps, and no branch is left to say that it is in the flow.
    let (folder, removed) = plan_54_written();
    let run = wb(&folder.path, &["plan", "remove", &removed], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    // 9 is merged and its branches deleted, as a git server deletes the branch on merge.
    comments(&folder.path, "9", &["[stamp] coder round 1"]);
    branch(&folder.path, "9", true);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-9-work"]);
    for gone in ["refs/heads/plan-9-work", "refs/remotes/origin/plan-9-work"] {
        git(&folder.path, &["update-ref", "-d", gone]);
    }

    for flag in ["-s", "--porcelain"] {
        assert_eq!(said(&folder.path, &[flag]), (String::new(), Some(0)), "{}", flag);
        for plan in [removed.as_str(), "9"] {
            assert_eq!(
                said(&folder.path, &[flag, plan]),
                (String::new(), Some(0)),
                "{} {}",
                flag,
                plan
            );
        }
    }
}

#[test]
fn test_WB_STATUS_111_a_plan_merged_and_not_removed_that_the_list_leaves_out_prints_nothing_by_name() {
    // A plan of `wb plan` that is done: it is still among the plans not removed, so that only its merge leaves it out.
    let (folder, plan) = plan_54_written();
    branch_as(&folder.path, &plan, "plan-54-work", true);
    stamps_on_ref(&folder.path, &plan, &["[stamp] coder round 1"]);
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-54-work"]);
    let (long, _) = said(&folder.path, &[&plan]);
    assert!(long.starts_with("Done:\n"), "{}", long);

    for flag in ["-s", "--porcelain"] {
        for args in [vec![flag], vec![flag, &plan]] {
            assert_eq!(said(&folder.path, &args), (String::new(), Some(0)), "{:?}", args);
        }
    }
}

#[test]
fn test_WB_STATUS_347_a_note_that_names_a_stamp_changes_nothing_of_what_its_session_says() {
    // Was WB-STATUS-112 (#680): the sessions are said with no line `ended:`, and a note still changes nothing.
    let (folder, _state) = stamped_3();
    let before = said(&folder.path, &["3"]);
    let stamp = git_text(&folder.path, &["rev-list", "--reverse", "refs/watchbill/plans/3"])
        .lines()
        .next()
        .unwrap()
        .to_string();
    let head = git_text(&folder.path, &["rev-parse", "plan-3-work"]).trim().to_string();
    git(
        &folder.path,
        &[
            "notes",
            "--ref=refs/notes/watchbill",
            "add",
            "-f",
            "-m",
            &format!("stamp: {}\nrole: tester", stamp),
            &head,
        ],
    );
    // A note is not signed: what came back is read from the lines of the start, never from a note.
    // #368, the owner's fourth word: `Left behind:` lists the notes ref, so a note adds a line there; only what is above is compared.
    let above = |said: &(String, Option<i32>)| said.0.split("\nLeft behind:\n").next().unwrap().to_string();
    let after = said(&folder.path, &["3"]);
    assert_eq!(above(&after), above(&before));
    assert_eq!(after.1, before.1);
}

#[test]
fn test_WB_STATUS_114_stage_is_matched_on_the_stage_words_without_regard_to_case() {
    let folder = mock_up();
    let (out, status) = said(&folder.path, &["--stage", "BUILT"]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t176  plan-176-work  built, 1 question open\n\nPlans in the flow:\n\t179  plan-179-work  built, next: reviewer round 1 (wb start reviewer 179)\n"
    );
    assert_eq!(
        said(&folder.path, &["--stage", "planned"]).0,
        "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t184  plan-184-work  planned\n"
    );
    let run = run_status(&folder.path, &["--stage"]);
    assert_eq!(code(&run), Some(2));
    assert!(
        text(&run.stderr).contains("'--stage' needs a word"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(said(&folder.path, &["--stage", "fixed"]), (String::new(), Some(0)));
    assert_eq!(said(&folder.path, &["--stage", "not read"]), (String::new(), Some(0)));
    // The headings of before are no stage word: they are used wrongly.
    for old in [
        "questions open",
        "needs a person",
        "not planned",
        "done",
        "jobs in the flow",
    ] {
        let run = run_status(&folder.path, &["--stage", old]);
        assert_eq!(code(&run), Some(2), "{}", old);
        assert!(text(&run.stdout).is_empty());
    }
}

#[test]
fn test_WB_STATUS_115_the_columns_are_as_wide_as_the_widest_across_both_headings() {
    let folder = set_up();
    add_patterns(&folder.path, "change_of_branch: \"cat .tracker/{branch}.change\"\n");
    put(&folder.path, ".tracker/plan-9-work.change", "178\n");
    put(&folder.path, ".tracker/plan-10-work.change", "");
    for issue in ["9", "10"] {
        comments(&folder.path, issue, &[]);
    }
    branch(&folder.path, "9", true);
    branch(&folder.path, "10", false);
    let (out, status) = said(&folder.path, &[]);
    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb accept <plan>...\" to accept the plan)\n\t10  plan-10-work        planned\n\nPlans in the flow:\n\t9   plan-9-work   #178  accepted, next: tester round 1 (wb start tester 9)\n"
    );
}

#[test]
fn test_WB_STATUS_116_a_job_that_could_not_be_read_is_under_not_read_and_in_short_forms_has_two_stars() {
    let folder = set_up();
    open(&folder.path, &["1", "2", "3"]);
    comments(&folder.path, "1", &[]);
    comments(&folder.path, "3", &[]);
    branch(&folder.path, "3", true);
    let run = run_status(&folder.path, &[]);
    assert_eq!(code(&run), Some(1));
    assert_eq!(text(&run.stdout), "Plans in the flow:\n\t3  plan-3-work  accepted, next: tester round 1 (wb start tester 3)\n\nNot read:\n  2  `issue_comments` of watchbill.yml ended with 1\n");
    for flag in ["-s", "--porcelain"] {
        let run = run_status(&folder.path, &[flag]);
        assert_eq!(code(&run), Some(1), "{}", flag);
        assert_eq!(text(&run.stdout), "A  3 plan-3-work\n** 2\n", "{}", flag);
        assert!(text(&run.stderr).contains("2"), "{}", text(&run.stderr));
    }
}

#[test]
fn test_WB_STATUS_117_one_issue_prints_its_job_under_its_heading_with_the_hints_and_the_title_last() {
    let folder = mock_up();
    add_patterns(&folder.path, "issue_address: \"cat .tracker/{issue}.address\"\n");
    put(&folder.path, ".tracker/176.address", "Which one\nThe rest\n");
    put(&folder.path, ".tracker/175.address", "Another\n");
    let (out, status) = said(&folder.path, &["176"]);
    assert_eq!(status, Some(0));
    assert!(out.starts_with("Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t176  plan-176-work  built, 1 question open  Which one\n\n"), "{}", out);
    assert!(out.contains("\nWorked out from:\n"), "{}", out);
    let (out, _) = said(&folder.path, &["175"]);
    assert!(
        out.starts_with(
            "Plans in the flow:\n\t175  plan-175-work  accepted, next: tester round 1 (wb start tester 175)  Another\n\n"
        ),
        "{}",
        out
    );
    assert!(out.contains("\nWorked out from:\n"), "{}", out);
    assert!(!out.contains("(use"), "{}", out);
}

#[test]
fn test_WB_STATUS_118_a_job_that_needs_a_person_or_waits_for_one_says_so_on_its_line() {
    let folder = set_up();
    open(&folder.path, &["54", "55", "56"]);
    comments(&folder.path, "54", &["[stamp] coder round 1"]);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[questions] 54.coder q1\n\nq1: Which one?\n",
            "[needs_person] 54.coder\n\nThe CRC part is not there.\n",
        ],
    );
    comments(&folder.path, "55", &["[stamp] coder round 1"]);
    // #557: a needs_person waits for a person only while a question is open.
    stamps_on_ref(
        &folder.path,
        "55",
        &[
            "[questions] 55.coder q1\n\nq1: Which one?\n",
            "[needs_person] 55.coder\n\n",
        ],
    );
    // The coder's stamp of 56 stood at the tracker, where it never counted; since #659 its question and answer are on
    // the plan's ref, and the stamp is left out, so that 56 stays accepted.
    comments(&folder.path, "56", &["[questions] 56.coder q3"]);
    branch(&folder.path, "54", true);
    branch(&folder.path, "55", true);
    branch(&folder.path, "56", true);
    // The answer comes after the acceptance: an acceptance after it would end the wait (WB-STATUS-441).
    stamps_on_ref(&folder.path, "56", &["[answers] 56.coder q3>person"]);
    let (out, status) = said(&folder.path, &[]);
    assert_eq!(status, Some(0));
    assert!(
        out.contains("\t54  plan-54-work  built, 1 question open, needs a person (coder round 1: wb status 54)\n"),
        "{}",
        out
    );
    assert!(
        out.contains("\t55  plan-55-work  built, 1 question open, needs a person (coder round 1: wb status 55)\n"),
        "{}",
        out
    );
    // #368: no word of the session's reason is on a line.
    assert!(!out.contains("CRC"), "{}", out);
    assert!(
        out.contains("\t56  plan-56-work  accepted, waits for person (56.coder.q3)\n"),
        "{}",
        out
    );
    assert!(out.starts_with("Plans waiting for you:\n"), "{}", out);
    assert!(!out.contains("Plans in the flow"), "{}", out);
    assert_eq!(
        said(&folder.path, &["-s"]).0,
        "BQ 54 plan-54-work\nBQ 55 plan-55-work\nAW 56 plan-56-work\n"
    );
}

#[test]
fn test_WB_STATUS_119_the_usage_the_manual_and_the_completion_name_the_new_flags() {
    let folder = set_up();
    let run = run_status(&folder.path, &["--nosuch"]);
    assert_eq!(code(&run), Some(2));
    let usage = text(&run.stderr);
    for word in ["--short", "-s", "--porcelain", "--color"] {
        assert!(usage.contains(word), "{} not in {}", word, usage);
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (file, needle) in [
        ("packaging/man/wb-status.1", "--short"),
        ("packaging/man/wb-status.1", "--porcelain"),
        ("packaging/man/wb-status.1", "--color"),
        ("packaging/man/wb-status.1", "status_hints"),
        ("packaging/wb.bash", "--short"),
        ("packaging/wb.bash", "--porcelain"),
        ("packaging/wb.bash", "--color"),
    ] {
        // A hyphen is written `\-` in roff.
        let needle = if file.ends_with(".1") {
            needle.replace('-', "\\-")
        } else {
            needle.to_string()
        };
        assert!(read(&root.join(file)).contains(&needle), "{} lacks {}", file, needle);
    }
    // The paragraph of the usage has no line wider than the others.
    let usage = watchbill::USAGE;
    let block = &usage[usage.find("\n  status    ").unwrap()..usage.find("\n  view      ").unwrap()];
    for line in block.lines() {
        assert!(line.chars().count() <= 80, "{}", line);
    }
    // The values of --color are completed.
    assert!(
        read(&root.join("packaging/wb.bash")).contains("always"),
        "wb.bash lacks the values of --color"
    );
}

#[test]
fn test_WB_STATUS_120_the_readme_says_the_hints_the_setting_and_the_forms() {
    let readme = manual();
    for needle in [
        "Plans waiting for you",
        "Plans in the flow",
        "status_hints",
        "--porcelain",
        "--short",
        "--color",
        "(use \"wb answer <plan>...\" to answer its questions)",
    ] {
        assert!(readme.contains(needle), "the README lacks {}", needle);
    }
    for needle in [
        "`git diff` and `git log`",
        "** <number>",
        "color.ui",
        "the one given last wins",
    ] {
        assert!(readme.contains(needle), "the README lacks {}", needle);
    }
    // The rule of before is gone.
    assert!(
        !readme.contains("says what is, never what to do"),
        "the README keeps the rule of before"
    );
}

/// The job 7 with a branch in the flow and no plan's file, begun by `wb start`: the ref holds a planner's stamp.
fn started_without_file() -> Folder {
    let folder = set_up();
    open(&folder.path, &["7"]);
    comments(&folder.path, "7", &["[stamp] planner round 1"]);
    folder
}

const ONLY_ONE_BRANCH: &str = "Plans waiting for you:\n\t7  plan-7-work  no plan's file yet\n";

#[test]
fn test_WB_STATUS_105_a_job_started_with_no_issue_file_is_listed_for_a_person_to_look_at() {
    let folder = started_without_file();
    assert_eq!(said(&folder.path, &[]), (ONLY_ONE_BRANCH.to_string(), Some(0)));
    assert_eq!(said(&folder.path, &["-s"]), (" L 7 plan-7-work\n".to_string(), Some(0)));
    assert_eq!(
        said(&folder.path, &["--porcelain"]),
        (" L 7 plan-7-work\n".to_string(), Some(0))
    );
}

#[test]
fn test_WB_STATUS_105_a_job_with_a_commit_not_pushed_and_no_issue_file_is_listed_for_a_person_to_look_at() {
    let folder = set_up();
    open(&folder.path, &["7"]);
    comments(&folder.path, "7", &[]);
    commit_on(&folder.path, "plan-7-work", "a.txt");
    let want = "Plans waiting for you:\n\t7  plan-7-work  no plan's file yet, 1 not pushed\n";
    assert_eq!(said(&folder.path, &[]), (want.to_string(), Some(0)));
    assert_eq!(said(&folder.path, &["-s"]).0, " L 7 plan-7-work\n");
    assert_eq!(said(&folder.path, &["--porcelain"]).0, " L 7 plan-7-work\n");
}

#[test]
fn test_WB_STATUS_116_a_job_whose_ref_is_broken_is_under_not_read_with_its_reason_in_every_form() {
    let folder = set_up();
    open(&folder.path, &["7"]);
    comments(&folder.path, "7", &[]);
    // An unsigned needs_person, with an escape in its reason: the ref is not as `wb` writes it, and nothing on it counts.
    unsigned_stamps_on_ref(
        &folder.path,
        "7",
        &["[needs_person] 7.coder\n\nA reason \u{1b}[31mred\n"],
    );
    for (args, want) in [
        (&[][..], "Not read:\n  7  "),
        (&["-s"][..], "** 7\n"),
        (&["--porcelain"][..], "** 7\n"),
    ] {
        let run = run_status(&folder.path, args);
        assert_eq!(code(&run), Some(1), "{:?}", args);
        let out = text(&run.stdout);
        assert!(
            out.contains(want) && out.contains("not as wb writes it") == (args.is_empty()),
            "{:?}: {}",
            args,
            out
        );
        assert!(!out.contains('\u{1b}'), "{:?}", out);
        assert!(
            text(&run.stderr).contains("plan 7 was not read") && text(&run.stderr).contains("not as wb writes it"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
    }
}

/// Job 7 with an accepted plan's file and a ref that an unsigned stamp breaks, or one that a forged needs_person breaks.
fn broken_7(kind: usize) -> Folder {
    let folder = set_up();
    open(&folder.path, &["7"]);
    comments(&folder.path, "7", &[]);
    branch(&folder.path, "7", true);
    let forged = [
        "[stamp] coder round 1\ntime: 2000-01-01T00:00:00Z\n",
        "[needs_person] 7.coder\n\nA reason \u{1b}[31mred\n",
    ];
    unsigned_stamps_on_ref(&folder.path, "7", &[forged[kind]]);
    folder
}

#[test]
fn test_WB_STATUS_116_a_job_asked_for_by_name_whose_ref_is_broken_is_not_read_as_in_the_list() {
    for kind in 0..2 {
        let folder = broken_7(kind);
        for (args, want) in [
            (&["7"][..], "Not read:\n  7  "),
            (&["-s", "7"][..], "** 7\n"),
            (&["--porcelain", "7"][..], "** 7\n"),
        ] {
            let run = run_status(&folder.path, args);
            let out = text(&run.stdout);
            assert_eq!(code(&run), Some(1), "{} {:?}: {}", kind, args, out);
            assert!(out.starts_with(want), "{} {:?}: {}", kind, args, out);
            // Nothing read from a ref that does not count reaches the output: no stage, no hint, no escape, no line of its stamps.
            for word in [
                "accepted",
                "built",
                "planned",
                "(use",
                "Jobs",
                "Sessions",
                "waits for",
                "\u{1b}",
                "plan-7-work",
            ] {
                assert!(!out.contains(word), "{} {:?} has {:?}: {}", kind, args, word, out);
            }
            assert_eq!(
                out.contains("not as wb writes it"),
                args.len() == 1,
                "{} {:?}: {}",
                kind,
                args,
                out
            );
            // The diagnosis of the long form, which commit does not count and why, and nothing taken as counting.
            assert_eq!(
                out.contains("\nWorked out from:\n") && out.contains("not counted:"),
                args.len() == 1,
                "{} {:?}: {}",
                kind,
                args,
                out
            );
            assert!(
                text(&run.stderr).contains("plan 7 was not read") && text(&run.stderr).contains("not as wb writes it"),
                "{} {:?}: {}",
                kind,
                args,
                text(&run.stderr)
            );
        }
    }
}

#[test]
fn test_WB_STATUS_116_with_stage_a_job_that_is_not_read_still_says_why_on_standard_error() {
    let folder = broken_7(0);
    for args in [
        &["--stage", "built"][..],
        &["-s", "--stage", "built"],
        &["--stage", "not read"],
    ] {
        let run = run_status(&folder.path, args);
        assert_eq!(code(&run), Some(1), "{:?}", args);
        assert!(
            text(&run.stderr).contains("plan 7 was not read") && text(&run.stderr).contains("not as wb writes it"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
        assert_eq!(
            text(&run.stdout).is_empty(),
            args[args.len() - 1] == "built",
            "{:?}: {}",
            args,
            text(&run.stdout)
        );
    }
}

// ---- WB-ROLE-308: what was written under the old names of the roles is not read as the new (#656) ----

#[test]
fn test_WB_ROLE_308_a_plan_begun_under_the_old_names_is_not_shown_by_wb_status_under_the_new() {
    // As `set_up`, with Ada's key holding `answer` too, so that an answer on the ref would count (#238).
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
    signing_as(&folder.path, "accept,start,answer");
    open(&folder.path, &["54"]);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[stamp] build round 1",
            "[stamp] review round 1",
            "[questions] 54.review q1\n\nq1: Which one?\n",
            "[answers] 54.review q1>fix\n\nq1: 2\n",
        ],
    );
    branch(&folder.path, "54", true);
    let (out, status) = stdout(&folder.path, &["status", "54"]);
    // The plan is read, and its sessions are shown as they were written: at the step of the acceptance, with no
    // round of the coder or the reviewer.
    assert_eq!(status, Some(0), "{}", out);
    assert!(
        out.contains("\t54  plan-54-work  accepted, next: tester round 1 (wb start tester 54)\n"),
        "{}",
        out
    );
    assert!(
        out.contains("\n  build round 1, ") && out.contains("\n  review round 1, "),
        "{}",
        out
    );
    for never in [
        "[stamp] coder round 1",
        "[stamp] reviewer round 1",
        "54.review q1>fixer",
        "waits for: fixer",
    ] {
        assert!(!out.contains(never), "{} is in {}", never, out);
    }
}

// ---- #378: `wb status --format json` is plumbing: one JSON line to a repository and to each plan, format 1 ----

use common::json::{self, Json};

/// `wb status --format json` and the rest of `args`: what it wrote on standard output, its exit status and its output.
fn json_of(folder: &Path, state: Option<&Path>, args: &[&str]) -> (String, Option<i32>, std::process::Output) {
    let mut all = vec!["--format", "json"];
    all.extend_from_slice(args);
    let run = run_status_in(folder, state, &all);
    (text(&run.stdout), code(&run), run)
}

/// Every field a line of a plan holds in format 1 (#378), each present even where it is null or empty.
const PLAN_FIELDS: [&str; 16] = [
    "format",
    "kind",
    "number",
    "branch",
    "stage",
    "move",
    "person_move",
    "waits_for",
    "changes",
    "questions",
    "needs_person",
    "unpushed",
    "rounds",
    "running",
    "kept",
    "not_read",
];

/// The mock-up of #284 with plan 7, whose ref an unsigned stamp breaks (it is not read), and a kept view of the coder's
/// round 1 of plan 179, with a state folder of the test's own.
fn json_fixture() -> (Folder, Folder) {
    let folder = mock_up();
    open(&folder.path, &["7"]);
    comments(&folder.path, "7", &[]);
    branch(&folder.path, "7", true);
    unsigned_stamps_on_ref(
        &folder.path,
        "7",
        &["[stamp] coder round 1\ntime: 2000-01-01T00:00:00Z\n"],
    );
    let state = common::folder();
    let view = state.path.join("watchbill/views/view-1");
    fs::create_dir_all(&view).unwrap();
    session(&state.path, "tester", "179", 1, ENDED, Some(TAKEN));
    session(
        &state.path,
        "coder",
        "179",
        1,
        ENDED,
        Some(&format!(
            "taken: 1b2c3d4 Write the code\nuncommitted: src/a.c\nuncommitted: src/b.c\nview: kept {}\n",
            view.display()
        )),
    );
    (folder, state)
}

fn plan_line<'a>(lines: &'a [Json], number: &str) -> &'a Json {
    lines
        .iter()
        .find(|line| line.get("number").and_then(Json::as_str) == Some(number))
        .unwrap_or_else(|| panic!("no line for plan {}: {:?}", number, lines))
}

fn waits(line: &Json) -> (Option<&str>, Option<&str>) {
    let waits = line.at("waits_for");
    (
        waits.get("role").and_then(Json::as_str),
        waits.get("reason").and_then(Json::as_str),
    )
}

#[test]
fn test_WB_STATUS_136_the_first_line_is_the_repository_and_each_line_has_format_1() {
    let (folder, state) = json_fixture();
    let (out, status, _) = json_of(&folder.path, Some(&state.path), &[]);
    // Plan 7 is not read, so the exit status is that of the long form.
    assert_eq!(status, Some(1), "{}", out);
    let lines = json::lines(&out);
    assert_eq!(lines.len(), 8, "{}", out);
    for line in &lines {
        assert_eq!(line.at("format"), &Json::Num("1".to_string()), "{}", out);
    }
    let repository = &lines[0];
    assert_eq!(repository.at("kind").as_str(), Some("repository"));
    for field in [
        "format",
        "kind",
        "default_branch",
        "pinned",
        "installed_is_pinned",
        "watch",
    ] {
        assert!(repository.get(field).is_some(), "{}: {:?}", field, repository);
    }
    // The default branch as a short name: `main`, not `refs/heads/main`.
    let full = common::default_branch(&folder.path).expect("a default branch");
    let short = full.rsplit('/').next().unwrap();
    assert_eq!(repository.at("default_branch").as_str(), Some(short));
    // The version and the revision it is pinned to, and that the installed `wb` is that revision.
    let pinned = repository.at("pinned");
    assert_eq!(pinned.at("version").as_str(), Some(REVISION));
    let hash = pinned.at("revision").as_str().expect("the revision is a string");
    assert_eq!(hash.len(), 64, "{}", hash);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{}", hash);
    // `wb init` quotes a hash that starts with a digit.
    let written = read(&config(&folder.path));
    assert!(
        written.contains(&format!("revision: {}\n", hash)) || written.contains(&format!("revision: '{}'\n", hash)),
        "{}",
        written
    );
    assert_eq!(repository.at("installed_is_pinned").as_bool(), Some(true));
    assert!(repository.at("watch").as_array().is_some_and(|paths| !paths.is_empty()));
}

#[test]
fn test_WB_STATUS_136_the_plans_follow_in_the_order_of_the_long_form_with_every_field() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let numbers: Vec<&str> = lines[1..]
        .iter()
        .map(|line| line.at("number").as_str().expect("the number is a string"))
        .collect();
    // The order of `WAITING` and `FLOW` above, and what is not read last.
    assert_eq!(numbers, ["184", "176", "175", "183", "179", "177", "7"], "{}", out);
    for line in &lines[1..] {
        assert_eq!(line.at("kind").as_str(), Some("plan"), "{:?}", line);
        for field in PLAN_FIELDS {
            assert!(line.get(field).is_some(), "{} missing in {:?}", field, line);
        }
        assert!(line.at("changes").as_array().is_some(), "{:?}", line);
        assert!(line.at("questions").as_array().is_some(), "{:?}", line);
        assert!(line.at("rounds").as_array().is_some(), "{:?}", line);
        assert!(line.at("running").as_array().is_some(), "{:?}", line);
        assert!(line.at("kept").as_array().is_some(), "{:?}", line);
        assert!(line.at("unpushed").as_u64().is_some(), "{:?}", line);
    }
    let stages: Vec<Option<&str>> = lines[1..].iter().map(|line| line.at("stage").as_str()).collect();
    assert_eq!(
        stages,
        [
            Some("planned"),
            Some("built"),
            Some("accepted"),
            Some("tested"),
            Some("built"),
            Some("reviewed"),
            None
        ]
    );
    for (number, branch) in [("184", "plan-184-work"), ("175", "plan-175-work"), ("7", "plan-7-work")] {
        assert_eq!(plan_line(&lines, number).at("branch").as_str(), Some(branch));
    }
}

#[test]
fn test_WB_STATUS_136_whose_move_it_is_and_why_a_person_must_move() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let person = |number: &str| {
        let line = plan_line(&lines, number);
        (
            line.at("move").as_str().map(str::to_string),
            line.at("person_move").as_str().map(str::to_string),
        )
    };
    assert_eq!(person("184"), (Some("person".to_string()), Some("accept".to_string())));
    assert_eq!(
        person("176"),
        (Some("person".to_string()), Some("question".to_string()))
    );
    for number in ["175", "183", "179", "177"] {
        assert_eq!(person(number), (Some("agent".to_string()), None), "{}", number);
    }
}

#[test]
fn test_WB_STATUS_136_waits_for_names_the_next_role_or_person_with_the_reason() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    // The role the rule table names next, and no reason.
    assert_eq!(waits(plan_line(&lines, "175")), (Some("tester"), None));
    assert_eq!(waits(plan_line(&lines, "183")), (Some("coder"), None));
    assert_eq!(waits(plan_line(&lines, "179")), (Some("reviewer"), None));
    assert_eq!(waits(plan_line(&lines, "177")), (Some("fixer"), None));
    // A plan with a question open waits for a person, and the reason is the question.
    assert_eq!(waits(plan_line(&lines, "176")), (Some("person"), Some("question")));
    assert_eq!(
        plan_line(&lines, "176").at("waits_for").at("name").as_str(),
        Some("176.coder.q1")
    );
    assert_eq!(
        plan_line(&lines, "175").at("waits_for").at("reason"),
        &Json::Null,
        "{}",
        out
    );
    assert_eq!(
        plan_line(&lines, "175").at("waits_for").at("name"),
        &Json::Null,
        "{}",
        out
    );
    assert_eq!(
        plan_line(&lines, "176").at("questions").strings(),
        ["176.coder.q1"],
        "{}",
        out
    );
    assert!(plan_line(&lines, "175").at("questions").strings().is_empty());
    assert_eq!(waits(plan_line(&lines, "184")), (Some("person"), Some("accept")));
}

#[test]
fn test_WB_STATUS_136_the_rounds_the_kept_view_and_why_a_plan_is_not_read() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    // The rounds that count: role, round, model, ran and time, oldest first.
    let rounds = plan_line(&lines, "179").at("rounds").as_array().unwrap();
    assert_eq!(rounds.len(), 2, "{}", out);
    for (round, role) in rounds.iter().zip(["tester", "coder"]) {
        assert_eq!(round.at("role").as_str(), Some(role));
        assert_eq!(round.at("round").as_u64(), Some(1));
        assert_eq!(round.at("time").as_str(), Some("2000-01-01T00:00:00Z"));
        assert!(
            round.get("model").is_some() && round.get("ran").is_some(),
            "{:?}",
            round
        );
    }
    // A kept view: its role and round, where it is and what it holds.
    let kept = plan_line(&lines, "179").at("kept").as_array().unwrap();
    assert_eq!(kept.len(), 1, "{}", out);
    assert_eq!(kept[0].at("role").as_str(), Some("coder"));
    assert_eq!(kept[0].at("round").as_u64(), Some(1));
    assert_eq!(
        kept[0].at("view").as_str(),
        Some(state.path.join("watchbill/views/view-1").to_str().unwrap())
    );
    assert_eq!(kept[0].at("uncommitted").strings(), ["src/a.c", "src/b.c"]);
    assert!(plan_line(&lines, "175").at("kept").as_array().unwrap().is_empty());
    // A plan not read has no stage and says why, and the others say nothing of it.
    let broken = plan_line(&lines, "7");
    assert!(broken.at("stage").is_null());
    assert!(
        broken
            .at("not_read")
            .as_str()
            .is_some_and(|why| why.contains("not as wb writes it")),
        "{:?}",
        broken
    );
    assert!(plan_line(&lines, "175").at("not_read").is_null());
}

#[test]
fn test_WB_STATUS_150_a_plan_that_could_not_be_read_holds_jobs_as_an_empty_list() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let broken = plan_line(&lines, "7");
    assert!(broken.at("not_read").as_str().is_some(), "{:?}", broken);
    let jobs = broken.at("jobs").as_array();
    assert!(jobs.is_some_and(|jobs| jobs.is_empty()), "{:?}", broken);
}

#[test]
fn test_WB_STATUS_136_the_open_change_the_needs_person_the_unpushed_and_the_answer_for_a_person() {
    let folder = set_up();
    add_patterns(&folder.path, "change_of_branch: \"cat .tracker/{branch}.change\"\n");
    open(&folder.path, &["54", "55", "56"]);
    comments(&folder.path, "54", &["[stamp] coder round 1"]);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[questions] 54.coder q1\n\nq1: Which one?\n",
            "[needs_person] 54.coder\n\nThe CRC part is not there.\n",
        ],
    );
    comments(&folder.path, "55", &["[stamp] coder round 1"]);
    stamps_on_ref(&folder.path, "55", &["[needs_person] 55.coder\n\n"]);
    comments(
        &folder.path,
        "56",
        &["[stamp] coder round 1", "[questions] 56.coder q3"],
    );
    put(&folder.path, ".tracker/plan-54-work.change", "178\n");
    put(&folder.path, ".tracker/plan-55-work.change", "");
    put(&folder.path, ".tracker/plan-56-work.change", "");
    for issue in ["54", "55", "56"] {
        branch(&folder.path, issue, true);
    }
    // The answer comes after the acceptance: an acceptance after it would end the wait (WB-STATUS-441).
    stamps_on_ref(&folder.path, "56", &["[answers] 56.coder q3>person"]);
    commit_on(&folder.path, "plan-56-work", "a.txt");
    let (out, status, _) = json_of(&folder.path, None, &[]);
    assert_eq!(status, Some(0), "{}", out);
    let lines = json::lines(&out);
    assert_eq!(lines.len(), 4, "{}", out);
    let (a, b, c) = (
        plan_line(&lines, "54"),
        plan_line(&lines, "55"),
        plan_line(&lines, "56"),
    );
    assert_eq!(a.at("changes").strings(), ["178"]);
    assert!(b.at("changes").strings().is_empty());
    // No word of the session: the role and the round of the session that asked, or null (the owner, 2026-11-30).
    for needs in [a, b] {
        assert_eq!(needs.at("needs_person").at("role").as_str(), Some("coder"), "{}", out);
        assert_eq!(needs.at("needs_person").at("round").as_u64(), Some(1), "{}", out);
    }
    assert!(c.at("needs_person").is_null());
    assert!(!out.contains("CRC"), "a session's words are in the output: {}", out);
    // #557: a needs_person waits for a person only while a question is open, and the question comes first.
    assert_eq!(waits(a), (Some("person"), Some("question")));
    assert_eq!(a.at("person_move").as_str(), Some("question"));
    assert_eq!(c.at("person_move").as_str(), Some("waits"));
    assert_eq!(waits(c), (Some("person"), Some("answer")));
    assert_eq!(c.at("waits_for").at("name").as_str(), Some("56.coder.q3"));
    assert_eq!(c.at("unpushed").as_u64(), Some(1));
    assert_eq!(a.at("unpushed").as_u64(), Some(0));
}

#[test]
fn test_WB_STATUS_136_a_repository_with_no_plan_gives_the_repository_line_alone() {
    let folder = set_up();
    let (out, status, _) = json_of(&folder.path, None, &[]);
    assert_eq!(status, Some(0), "{}", out);
    let lines = json::lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    assert_eq!(lines[0].at("kind").as_str(), Some("repository"));
}

#[test]
fn test_WB_STATUS_137_a_format_that_is_not_json_or_given_with_a_short_form_ends_with_2_and_prints_nothing() {
    let folder = mock_up();
    for args in [
        &["--format", "yaml"][..],
        &["--format=yaml"][..],
        &["--format"][..],
        &["--format", "JSON"][..],
        &["--format", "json", "--short"][..],
        &["--format", "json", "-s"][..],
        &["--format", "json", "--porcelain"][..],
        &["--porcelain", "--format", "json"][..],
        &["--format", "json", "--format", "json"][..],
    ] {
        let run = run_status(&folder.path, args);
        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        assert!(!run.stderr.is_empty(), "{:?}", args);
    }
    // `--format=json` is the same as `--format json`.
    let run = run_status(&folder.path, &["--format=json"]);
    assert_eq!(code(&run), Some(0));
    assert_eq!(text(&run.stdout).lines().count(), 7);
}

#[test]
fn test_WB_STATUS_138_the_json_holds_no_colour_and_no_hint_whatever_color_and_status_hints_say() {
    let folder = mock_up();
    add_patterns(&folder.path, "status_hints: true\n");
    for args in [&["--color=always"][..], &["--color"][..], &[][..]] {
        let (out, status, run) = json_of(&folder.path, None, args);
        assert_eq!(status, Some(0), "{:?}", args);
        assert!(!out.contains('\u{1b}'), "{:?}: {:?}", args, out);
        assert!(!out.contains("(use"), "{:?}: {:?}", args, out);
        assert!(!text(&run.stderr).contains('\u{1b}'), "{:?}", args);
        assert_eq!(json::lines(&out).len(), 7, "{:?}", args);
    }
}

#[test]
fn test_WB_STATUS_139_a_quote_a_backslash_a_control_character_and_one_beyond_ffff_are_valid_json() {
    let folder = set_up();
    open(&folder.path, &["3", "4"]);
    comments(&folder.path, "3", &["[stamp] tester round 1", "[stamp] coder round 1"]);
    comments(&folder.path, "4", &["[stamp] coder round 1"]);
    stamps_on_ref(
        &folder.path,
        "4",
        &["[needs_person] 4.coder\n\nsay \"no\" \\ and \u{1d11e}\n"],
    );
    branch(&folder.path, "3", true);
    branch(&folder.path, "4", true);
    // A folder of a view is named by a person's machine: any character a file name may hold.
    let state = common::folder();
    let name = "v\"q\\b\u{1}\u{1d11e}";
    let view = state.path.join("watchbill/views").join(name);
    fs::create_dir_all(&view).unwrap();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(
        &state.path,
        "coder",
        "3",
        1,
        ENDED,
        Some(&format!(
            "uncommitted: a\"b\\c\u{7}\u{1d11e}.c\nview: kept {}\n",
            view.display()
        )),
    );
    let (out, status, _) = json_of(&folder.path, Some(&state.path), &[]);
    assert_eq!(status, Some(0), "{}", out);
    // The reader fails on anything that is not valid JSON: a raw control character, a lone surrogate, a bad escape.
    let lines = json::lines(&out);
    assert!(!out.bytes().any(|byte| byte < 0x20 && byte != b'\n'), "{:?}", out);
    let kept = plan_line(&lines, "3").at("kept").as_array().unwrap();
    assert_eq!(kept.len(), 1, "{}", out);
    assert_eq!(kept[0].at("view").as_str(), Some(view.to_str().unwrap()));
    assert_eq!(kept[0].at("uncommitted").strings(), ["a\"b\\c\u{7}\u{1d11e}.c"]);
    // The words of the session are not in the line: the role and the round of the session that asked.
    let who = plan_line(&lines, "4").at("needs_person");
    assert_eq!(who.at("role").as_str(), Some("coder"), "{}", out);
    assert_eq!(who.at("round").as_u64(), Some(1), "{}", out);
    assert!(!out.contains("say"), "{}", out);
}

#[test]
fn json_reader_of_the_tests_takes_valid_json_and_refuses_the_rest() {
    let good = json::parse("{\"a\":[1,-2.5e3,true,false,null,\"\\\"\\\\\\n\\u0007\\ud834\\udd1e\"],\"b\":{}}").unwrap();
    assert_eq!(good.at("a").as_array().unwrap().len(), 6);
    assert_eq!(
        good.at("a").as_array().unwrap()[5].as_str(),
        Some("\"\\\n\u{7}\u{1d11e}")
    );
    assert_eq!(good.at("b"), &Json::Object(Vec::new()));
    for bad in [
        "",
        "{",
        "{\"a\":1,}",
        "{\"a\":1}x",
        "{\"a\":1,\"a\":2}",
        "{'a':1}",
        "[1,]",
        "\"a\u{1}b\"",
        "\"\\x\"",
        "\"\\ud834\"",
        "\"\\udd1e\"",
        "01",
        "1.",
        "+1",
        "nul",
        "{\"a\" 1}",
    ] {
        assert!(json::parse(bad).is_err(), "{:?} was read", bad);
    }
}

/// The folder of a linked worktree of `folder`, made beside it.
fn linked_worktree(folder: &Path) -> std::path::PathBuf {
    let linked = folder.with_file_name(format!("{}-linked", folder.file_name().unwrap().to_string_lossy()));
    git(
        folder,
        &["worktree", "add", "-q", "-b", "linked-work", linked.to_str().unwrap()],
    );
    linked
}

#[test]
fn test_WB_STATUS_140_in_a_linked_worktree_watch_names_its_own_head_and_the_shared_refs() {
    let (folder, state) = json_fixture();
    let linked = linked_worktree(&folder.path);
    let (out, _, _) = json_of(&linked, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let watch = lines[0].at("watch").strings();
    let own = git_text(&linked, &["rev-parse", "--path-format=absolute", "--git-dir"]);
    let shared = git_text(&linked, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    let (own, shared) = (own.trim(), shared.trim());
    assert_ne!(own, shared);
    let all: Vec<String> = watch
        .iter()
        .map(|path| {
            if Path::new(path).is_absolute() {
                path.to_string()
            } else {
                linked.join(path).display().to_string()
            }
        })
        .collect();
    // `git switch` in this worktree moves its own `HEAD`, not that of the main worktree.
    assert!(all.contains(&format!("{}/HEAD", own)), "{} not in {:?}", own, watch);
    assert!(!all.contains(&format!("{}/HEAD", shared)), "{} in {:?}", shared, watch);
    // The refs and the packed refs are shared.
    for end in [
        "refs/watchbill/jobs",
        "refs/watchbill/plans",
        "refs/heads",
        "packed-refs",
    ] {
        let path = format!("{}/{}", shared, end);
        assert!(all.contains(&path), "{} not in {:?}", path, watch);
    }
}

#[test]
fn test_WB_STATUS_140_the_watch_paths_name_the_job_refs_the_notes_ref_and_the_state_folder() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let watch = lines[0].at("watch").strings();
    let has = |end: &str| watch.iter().any(|path| path.ends_with(end));
    assert!(has("refs/watchbill/jobs"), "{:?}", watch);
    assert!(has("refs/watchbill/plans"), "{:?}", watch);
    assert!(has("refs/notes/watchbill"), "{:?}", watch);
    assert!(has("refs/heads"), "{:?}", watch);
    assert!(has("refs/remotes/origin"), "{:?}", watch);
    assert!(has("packed-refs"), "{:?}", watch);
    // The state folder of this machine, where the sessions and the views are kept, is absolute.
    let want = state.path.join("watchbill");
    assert!(
        watch.iter().any(|path| Path::new(path) == want),
        "{:?} not in {:?}",
        want,
        watch
    );
    // What `plan::state_for` and the patterns read from the working tree, and `HEAD`, which says what the default
    // branch's list and the patterns are read from.
    for path in ["watchbill.yml", ".watchbill/plans"] {
        assert!(watch.contains(&path), "{} not in {:?}", path, watch);
    }
    assert!(has("HEAD"), "{:?}", watch);
    // The paths of the repository are from its root, or absolute; none is empty.
    assert!(watch.iter().all(|path| !path.is_empty()), "{:?}", watch);
}

/// Whether `path` is one of `watch` or under one of them.
fn is_watched(watch: &[&str], path: &str) -> bool {
    watch
        .iter()
        .any(|watched| path == *watched || path.starts_with(&format!("{}/", watched.trim_end_matches('/'))))
}

#[test]
fn test_WB_STATUS_437_watch_names_the_folder_of_wbs_tags() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let watch = lines[0].at("watch").strings();
    // An acceptance and a finish are signed tags under `refs/tags/watchbill/` (#521): the folder they are under is
    // watched, from the root of the repository as the other refs are.
    assert!(watch.contains(&".git/refs/tags/watchbill"), "{:?}", watch);
    for tags in [watchbill::signers::ACCEPT_TAGS, watchbill::signers::FINISHED_TAGS] {
        let path = format!(".git/{}184/0", tags);
        assert!(is_watched(&watch, &path), "{} not under {:?}", path, watch);
    }
}

#[test]
fn test_WB_STATUS_437_in_a_linked_worktree_watch_names_the_shared_folder_of_wbs_tags() {
    let (folder, state) = json_fixture();
    let linked = linked_worktree(&folder.path);
    let (out, _, _) = json_of(&linked, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let watch = lines[0].at("watch").strings();
    let shared = git_text(&linked, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    // The tags are shared by the worktrees: the folder of the common dir, not one of the worktree's own.
    let path = format!("{}/refs/tags/watchbill", shared.trim());
    assert!(watch.contains(&path.as_str()), "{} not in {:?}", path, watch);
}

/// Each file under the paths of `watch` (from the root `folder`, or absolute), with what it holds.
fn watched_files(folder: &Path, watch: &[&str]) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    fn walk(path: &Path, into: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
        if path.is_dir() {
            let mut entries: Vec<_> = fs::read_dir(path).unwrap().map(|entry| entry.unwrap().path()).collect();
            entries.sort();
            for entry in entries {
                walk(&entry, into);
            }
        } else if let Ok(bytes) = fs::read(path) {
            into.push((path.to_path_buf(), bytes));
        }
    }
    let mut all = Vec::new();
    for path in watch {
        walk(&folder.join(path), &mut all);
    }
    all
}

#[test]
fn test_WB_STATUS_437_an_acceptance_of_a_plan_with_no_branch_changes_a_watched_path() {
    let folder = set_up_on_main();
    open(&folder.path, &["184"]);
    comments(&folder.path, "184", &[]);
    // The plan's file is on its ref, and no branch of the plan is there (#771).
    file_on_ref(&folder.path, "184", &BARE_ISSUE.replace("{issue}", "184"));
    let (out, _, run) = json_of(&folder.path, None, &[]);
    assert!(!out.is_empty(), "{}", text(&run.stderr));
    let lines = json::lines(&out);
    let watch = lines[0].at("watch").strings();
    let before = watched_files(&folder.path, &watch);

    let run = wb(&folder.path, &["accept", "--no-commit", "--", "184"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!common::acceptance_tags(&folder.path, "184").trim().is_empty());

    let after = watched_files(&folder.path, &watch);
    assert_ne!(before, after, "the acceptance changed nothing under {:?}", watch);
}

/// The `waits for:` line of `wb status <plan>`, as the role and what follows it in the brackets.
fn long_waits(folder: &Path, state: Option<&Path>, number: &str) -> Option<(String, String)> {
    let run = run_status_in(folder, state, &[number]);
    let out = text(&run.stdout);
    let line = out.lines().find_map(|line| line.strip_prefix("waits for: "))?;
    let (role, rest) = line.split_once(" (")?;
    Some((role.to_string(), rest.trim_end_matches(')').to_string()))
}

#[test]
fn test_WB_STATUS_136_waits_for_says_what_the_long_form_says_of_each_plan() {
    let folder = set_up();
    add_patterns(&folder.path, "change_of_branch: \"cat .tracker/{branch}.change\"\n");
    open(&folder.path, &["54", "55", "56", "57"]);
    comments(&folder.path, "54", &["[stamp] coder round 1"]);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[questions] 54.coder q1\n\nq1: Which one?\n",
            "[needs_person] 54.coder\n\nThe CRC part is not there.\n",
        ],
    );
    comments(
        &folder.path,
        "55",
        &["[stamp] coder round 1", "[questions] 55.coder q3"],
    );
    comments(
        &folder.path,
        "56",
        &[
            "[stamp] coder round 1",
            "[questions] 56.coder q3",
            "[answers] 56.coder q3>tester",
        ],
    );
    comments(&folder.path, "57", &["[stamp] tester round 1", "[stamp] coder round 1"]);
    for number in ["54", "55", "56", "57"] {
        put(&folder.path, &format!(".tracker/plan-{}-work.change", number), "");
        branch(&folder.path, number, true);
    }
    // The answer for a person comes after the acceptance: an acceptance after it would end the wait (WB-STATUS-441).
    stamps_on_ref(&folder.path, "55", &["[answers] 55.coder q3>person"]);
    let (out, _, _) = json_of(&folder.path, None, &[]);
    let lines = json::lines(&out);
    for number in ["54", "55", "56", "57"] {
        let json = plan_line(&lines, number).at("waits_for");
        match long_waits(&folder.path, None, number) {
            // Where the long form names who waits, the JSON names the same role.
            Some((role, name)) => {
                assert_eq!(json.at("role").as_str(), Some(role.as_str()), "{}: {}", number, out);
                if number == "56" {
                    assert_eq!(name, "56.coder.q3");
                    assert_eq!(json.at("name").as_str(), Some(name.as_str()), "{}", out);
                }
            }
            None => assert_eq!(json.at("role").as_str(), Some("reviewer"), "{}: {}", number, out),
        }
    }
    // An answer that waits for a role keeps the answer's name; one for a person has the word `answer`.
    assert_eq!(waits(plan_line(&lines, "55")), (Some("person"), Some("answer")));
    assert_eq!(waits(plan_line(&lines, "56")), (Some("tester"), Some("answer")));
    // #557: a needs_person waits for a person only while a question is open, and the question comes first.
    assert_eq!(waits(plan_line(&lines, "54")), (Some("person"), Some("question")));
}

#[test]
fn test_WB_STATUS_136_waits_for_follows_the_rounds_of_the_rule_table() {
    let folder = set_up();
    open(&folder.path, &["61", "62"]);
    comments(
        &folder.path,
        "61",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
        ],
    );
    comments(
        &folder.path,
        "62",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
            "[stamp] fixer round 2",
        ],
    );
    for number in ["61", "62"] {
        branch(&folder.path, number, true);
    }
    let (out, _, _) = json_of(&folder.path, None, &[]);
    let lines = json::lines(&out);
    // `review_rounds` is 2: after the fix of round 1 the reviewer follows, after the fix of round 2 no role does.
    assert_eq!(plan_line(&lines, "61").at("stage").as_str(), Some("fixed"), "{}", out);
    assert_eq!(waits(plan_line(&lines, "61")), (Some("reviewer"), None), "{}", out);
    assert_eq!(plan_line(&lines, "62").at("stage").as_str(), Some("fixed"), "{}", out);
    // After the fix of the last round a person looks: the most restrictive default, and `move` says so too.
    assert_eq!(
        waits(plan_line(&lines, "62")),
        (Some("person"), Some("rounds")),
        "{}",
        out
    );
    assert_eq!(plan_line(&lines, "62").at("move").as_str(), Some("person"), "{}", out);
    assert_eq!(plan_line(&lines, "61").at("move").as_str(), Some("agent"), "{}", out);
}

#[test]
fn test_WB_STATUS_136_a_commit_of_a_kept_view_is_its_short_name_alone_with_no_subject() {
    let folder = mock_up();
    let state = common::folder();
    let view = state.path.join("watchbill/views/view-1");
    fs::create_dir_all(&view).unwrap();
    session(
        &state.path,
        "coder",
        "179",
        1,
        ENDED,
        Some(&format!(
            "not taken: 1b2c3d4e5f60718293a4b5c6d7e8f90123456789 QuokkaSubject of the session\nview: kept {}\n",
            view.display()
        )),
    );
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&out);
    let kept = plan_line(&lines, "179").at("kept").as_array().unwrap();
    assert_eq!(kept.len(), 1, "{}", out);
    let commits = kept[0].at("commits").as_array().unwrap();
    assert_eq!(commits.len(), 1, "{}", out);
    assert_eq!(commits[0].keys(), ["commit"], "{}", out);
    assert_eq!(commits[0].at("commit").as_str(), Some("1b2c3d4e5f60"), "{}", out);
    assert!(!out.contains("Quokka"), "{}", out);
}

/// `move` and `waits_for` of every plan line say the same: a person moves where `waits_for` names the person, an agent
/// where it names a role, and neither where the plan is done.
fn assert_move_and_waits_agree(lines: &[Json], out: &str) {
    for line in lines.iter().filter(|line| line.at("kind").as_str() == Some("plan")) {
        let role = line.at("waits_for").get("role").and_then(Json::as_str);
        match line.at("move").as_str() {
            Some("person") => assert_eq!(role, Some("person"), "{:?}: {}", line, out),
            Some("agent") => assert!(role.is_some_and(|role| role != "person"), "{:?}: {}", line, out),
            _ => assert!(line.at("waits_for").is_null(), "{:?}: {}", line, out),
        }
    }
}

#[test]
fn test_WB_STATUS_136_move_and_waits_for_never_disagree_on_any_plan_of_the_fixtures() {
    let (folder, state) = json_fixture();
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    assert_move_and_waits_agree(&json::lines(&out), &out);
    let folder = set_up();
    open(&folder.path, &["61", "62", "63"]);
    let rounds = [
        "[stamp] tester round 1",
        "[stamp] coder round 1",
        "[stamp] reviewer round 1",
        "[stamp] fixer round 1",
        "[stamp] reviewer round 2",
        "[stamp] fixer round 2",
    ];
    comments(&folder.path, "61", &rounds[..4]);
    comments(&folder.path, "62", &rounds);
    comments(&folder.path, "63", &rounds[..3]);
    for number in ["61", "62", "63"] {
        branch(&folder.path, number, true);
    }
    let (out, _, _) = json_of(&folder.path, None, &[]);
    assert_move_and_waits_agree(&json::lines(&out), &out);
}

#[test]
fn test_WB_STATUS_136_the_model_and_the_time_a_round_ran_and_the_session_that_runs() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    let body = "[stamp] coder round 1\nmodel: claude-x\ntime: 2000-01-01T00:00:00Z\n";
    stamps_from_lines(
        &folder.path,
        "3",
        &["[stamp] tester round 1", "[stamp] coder round 1"],
        &[body],
    );
    branch(&folder.path, "3", true);
    // The whole message of the stamp's commit, as the session's `stamp` file holds it. Since #404 the plan's file is a
    // commit on the ref after it.
    let stamp = git_text(
        &folder.path,
        &[
            "log",
            "-1",
            "--format=%B",
            "--grep=^\\[stamp\\] ",
            "refs/watchbill/plans/3",
        ],
    );
    let state = common::folder();
    // A session of the round, whose stamp file is the stamp's whole text, and that ran 42 seconds.
    session(
        &state.path,
        "coder",
        "3",
        1,
        "outcome: ended\nstatus: 0\nseconds: 42\n",
        Some(TAKEN),
    );
    fs::write(
        state.path.join("watchbill/sessions/2026-11-24T100100Z-coder-3/stamp"),
        &stamp,
    )
    .unwrap();
    // A session that runs: its process is one that is read as `wb`.
    let program = state.path.join("wb");
    let mut running = stand_in("/bin/sh", &program, &["-c", "while :; do sleep 1; done"]);
    session(
        &state.path,
        "tester",
        "3",
        2,
        &format!("outcome: running\npid: {}\nsince: 1700000000\n", running.id()),
        Some(NOTHING),
    );
    // Changed by #680: the round ran 42 seconds as its signed end says, and `outcome` is not read for it.
    let coder = git_text(
        &folder.path,
        &[
            "log",
            "-1",
            "--format=%H",
            "--grep=^\\[stamp\\] coder",
            "refs/watchbill/plans/3",
        ],
    );
    stamps_on_ref(
        &folder.path,
        "3",
        &[&format!("[end] {}\nend: completed\nseconds: 42\n", coder.trim())],
    );
    let (out, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let _ = running.kill();
    let _ = running.wait();
    let lines = json::lines(&out);
    let line = plan_line(&lines, "3");
    let rounds = line.at("rounds").as_array().unwrap();
    assert_eq!(rounds.len(), 2, "{}", out);
    assert_eq!(rounds[1].at("model").as_str(), Some("claude-x"), "{}", out);
    assert_eq!(rounds[1].at("ran").as_u64(), Some(42), "{}", out);
    assert_eq!(rounds[1].at("time").as_str(), Some("2000-01-01T00:00:00Z"), "{}", out);
    let runs = line.at("running").as_array().unwrap();
    assert_eq!(runs.len(), 1, "{}", out);
    assert_eq!(runs[0].at("role").as_str(), Some("tester"), "{}", out);
    assert_eq!(runs[0].at("round").as_u64(), Some(2), "{}", out);
    assert_eq!(runs[0].at("since").as_u64(), Some(1700000000), "{}", out);
    // `quiet` needs the view of the session to be read, which a test with no sandbox has not: null, and there.
    assert!(
        runs[0].at("runner").is_null() && runs[0].get("quiet").is_some(),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_136_where_no_state_folder_is_known_running_and_kept_are_null_not_an_empty_list() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    comments(&folder.path, "3", &["[stamp] tester round 1", "[stamp] coder round 1"]);
    branch(&folder.path, "3", true);
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["status", "--format", "json"])
        .current_dir(&folder.path)
        .env_clear()
        .envs(
            env()
                .into_iter()
                .filter(|(name, _)| name != "HOME" && name != "XDG_STATE_HOME"),
        )
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started");
    let out = text(&run.stdout);
    let lines = json::lines(&out);
    let line = plan_line(&lines, "3");
    assert!(line.at("running").is_null(), "{}", out);
    assert!(line.at("kept").is_null(), "{}", out);
    // The repository's line has no path of the state folder.
    assert!(
        !lines[0]
            .at("watch")
            .strings()
            .iter()
            .any(|path| Path::new(path).is_absolute()),
        "{}",
        out
    );
}

// ---- #387: the JSON of `wb status` is held in files, `tests/golden/status/<case>.json`, byte for byte ----

/// What the output of `wb status --format json` holds that is not the same from one run to the next, each replaced by one
/// fixed word and nothing else: the version and the revision the repository is pinned to (they change with each release
/// and each change of the revision), and the commit names the case gives (each holds the time the test ran), each
/// replaced by `<commit>`. A commit not named, or another value of forty hexadecimal digits, stays and fails the
/// comparison.
fn fixed_for_golden(folder: &Path, out: &str, commits: &[String]) -> String {
    let written = read(&config(folder));
    let value = |key: &str| {
        written
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{}: ", key)))
            .map(|value| value.trim().trim_matches('\'').to_string())
            .unwrap_or_else(|| panic!("no {} in {}", key, written))
    };
    let (version, revision) = (value("watchbill"), value("revision"));
    let mut fixed = out
        .replace(&format!("\"version\":\"{}\"", version), "\"version\":\"<version>\"")
        .replace(&format!("\"revision\":\"{}\"", revision), "\"revision\":\"<revision>\"");
    for commit in commits {
        assert!(fixed.contains(commit.as_str()), "{} is not in {}", commit, out);
        fixed = fixed.replace(commit.as_str(), "<commit>");
    }
    fixed
}

/// A repository set up as `set_up` does, on a default branch named `main`, whatever git's own setting is.
fn set_up_on_main() -> Folder {
    let folder = set_up();
    git(&folder.path, &["branch", "-m", "main"]);
    folder
}

/// Compares `wb status --format json` in the folder with `tests/golden/status/<case>.json`.
fn golden_status(folder: &Folder, case: &str, commits: &[String]) {
    let (out, _, run) = json_of(&folder.path, None, &[]);
    assert!(!out.is_empty(), "{}", text(&run.stderr));
    common::golden::check("status", case, &fixed_for_golden(&folder.path, &out, commits));
}

#[test]
fn test_WB_STATUS_146_a_job_waiting_on_a_person_is_the_file_waiting_on_a_person() {
    let folder = set_up_on_main();
    open(&folder.path, &["176"]);
    comments(&folder.path, "176", &["[stamp] coder round 1"]);
    stamps_on_ref(&folder.path, "176", &["[questions] 176.coder q1\n\nq1: Which one?\n"]);
    branch(&folder.path, "176", true);
    golden_status(&folder, "waiting_on_a_person", &[]);
}

#[test]
fn test_WB_STATUS_146_a_job_in_the_flow_is_the_file_in_the_flow() {
    let folder = set_up_on_main();
    open(&folder.path, &["183"]);
    comments(&folder.path, "183", &["[stamp] tester round 1"]);
    branch(&folder.path, "183", true);
    golden_status(&folder, "in_the_flow", &[]);
}

#[test]
fn test_WB_STATUS_146_a_job_not_read_is_the_file_not_read() {
    let folder = set_up_on_main();
    open(&folder.path, &["7"]);
    comments(&folder.path, "7", &[]);
    branch(&folder.path, "7", true);
    unsigned_stamps_on_ref(
        &folder.path,
        "7",
        &["[stamp] coder round 1\ntime: 2000-01-01T00:00:00Z\n"],
    );
    let commit = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/7"])
        .trim()
        .to_string();
    golden_status(&folder, "not_read", &[commit]);
}

#[test]
fn test_WB_STATUS_146_a_repository_with_nothing_to_do_is_the_file_nothing_to_do() {
    let folder = set_up_on_main();
    golden_status(&folder, "nothing_to_do", &[]);
}

// ---- #415: how each session ended, from the record of its end on the plan's ref ----
//
// `wb start` writes the end as a line `end: <word>` in the commit `[end] <the stamp's hash>` (#366, reading 1 of #415).
// `wb status <plan>` says it under `Sessions:` as a line `end: <word>` under each session, and the JSON form as `end`
// in each entry of `rounds`; a stamp with no end that counts is `unknown`.

/// The rounds of `role` on the ref of `plan`, one for each word, in order: each a stamp, then its end with that word,
/// where one is given. The stamps' commits.
fn rounds_ended(folder: &Path, plan: &str, role: &str, words: &[Option<&str>]) -> Vec<String> {
    let full = format!("refs/watchbill/plans/{}", plan);
    let mut stamps = Vec::new();
    for (at, word) in words.iter().enumerate() {
        stamps_on_ref(
            folder,
            plan,
            &[&format!(
                "[stamp] {} round {}\ntime: 2000-01-01T00:00:00Z\n",
                role,
                at + 1
            )],
        );
        let stamp = git_text(folder, &["rev-parse", &full]).trim().to_string();
        if let Some(word) = word {
            stamps_on_ref(folder, plan, &[&format!("[end] {}\nend: {}\n", stamp, word)]);
        }
        stamps.push(stamp);
    }
    stamps
}

/// The lines of the session whose line starts with `first` under `Sessions:`: that line and those indented under it.
fn session_lines<'a>(out: &'a str, first: &str) -> Vec<&'a str> {
    out.lines()
        .skip_while(|line| *line != "Sessions:")
        .skip_while(|line| !line.starts_with(first))
        .enumerate()
        .take_while(|(at, line)| *at == 0 || line.starts_with("    "))
        .map(|(_, line)| line)
        .collect()
}

#[test]
fn test_WB_STATUS_183_status_of_a_plan_says_under_sessions_how_each_session_ended_from_its_record() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    rounds_ended(&folder.path, "3", "tester", &[Some("completed"), Some("interrupted")]);
    branch(&folder.path, "3", true);
    let (out, status) = said(&folder.path, &["3"]);
    assert_eq!(status, Some(0), "{}", out);
    let first = session_lines(&out, "  tester round 1, ");
    assert!(first.contains(&"    end: completed"), "{:?} in {}", first, out);
    let second = session_lines(&out, "  tester round 2, ");
    assert!(second.contains(&"    end: interrupted"), "{:?} in {}", second, out);
}

#[test]
fn test_WB_STATUS_182_status_of_a_plan_says_unknown_of_a_stamp_with_no_end_and_never_that_it_completed() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    rounds_ended(&folder.path, "3", "tester", &[None]);
    branch(&folder.path, "3", true);
    let (out, status) = said(&folder.path, &["3"]);
    assert_eq!(status, Some(0), "{}", out);
    let lines = session_lines(&out, "  tester round 1, ");
    assert!(lines.contains(&"    end: unknown"), "{:?} in {}", lines, out);
    assert!(!lines.contains(&"    end: completed"), "{:?} in {}", lines, out);
}

#[test]
fn test_WB_STATUS_206_status_counts_no_end_that_is_not_signed_and_says_no_session_completed() {
    // An unsigned end makes the whole ref one that is not as `wb` writes it (#323): nothing on it counts, and no round
    // says it completed. This holds before #415 too: it is the guard that the record of an end cannot be forged.
    let folder = set_up();
    open(&folder.path, &["3"]);
    let stamps = rounds_ended(&folder.path, "3", "tester", &[None]);
    unsigned_stamps_on_ref(&folder.path, "3", &[&format!("[end] {}\nend: completed\n", stamps[0])]);
    branch(&folder.path, "3", true);
    let (out, _) = said(&folder.path, &["3"]);
    assert!(!out.contains("end: completed"), "{}", out);
    assert!(
        out.contains("is not as wb writes it") && out.contains("the end of a session, and unsigned"),
        "{}",
        out
    );
    let (out, _, _) = json_of(&folder.path, None, &[]);
    assert!(!out.contains("\"end\":\"completed\""), "{}", out);
    let lines = json::lines(&out);
    assert!(!plan_line(&lines, "3").at("not_read").is_null(), "{}", out);
}

#[test]
fn test_WB_STATUS_199_each_round_of_the_json_form_holds_end_from_the_record_of_its_end_or_unknown() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    let words = [
        Some("failed"),
        Some("cancelled"),
        Some("interrupted"),
        None,
        Some("completed"),
    ];
    rounds_ended(&folder.path, "3", "tester", &words);
    branch(&folder.path, "3", true);
    let (out, _, _) = json_of(&folder.path, None, &[]);
    let lines = json::lines(&out);
    let rounds = plan_line(&lines, "3").at("rounds").as_array().unwrap();
    assert_eq!(rounds.len(), 5, "{}", out);
    for (round, word) in rounds.iter().zip(words) {
        assert_eq!(
            round.get("end").and_then(Json::as_str),
            Some(word.unwrap_or("unknown")),
            "{}",
            out
        );
    }
}

#[test]
fn test_WB_STATUS_205_a_plan_whose_rounds_ended_in_each_of_the_five_ways_is_the_file_session_ends() {
    let folder = set_up_on_main();
    open(&folder.path, &["183"]);
    rounds_ended(
        &folder.path,
        "183",
        "tester",
        &[
            Some("failed"),
            Some("cancelled"),
            Some("interrupted"),
            None,
            Some("completed"),
        ],
    );
    branch(&folder.path, "183", true);
    golden_status(&folder, "session_ends", &[]);
}

/// A plan that is done, whose one round, the coder's, was cut off and its work brought in by a take-back (#751).
fn done_after_brought(folder: &Path) {
    rounds_ended(folder, "9", "coder", &[Some("brought")]);
    branch(folder, "9", true);
    commit_on(folder, "plan-9-work", "work.txt");
    git(folder, &["merge", "-q", "--no-edit", "plan-9-work"]);
}

#[test]
fn test_WB_STATUS_443_a_round_whose_work_was_brought_in_says_brought_in_format_1() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    rounds_ended(&folder.path, "3", "tester", &[Some("interrupted"), Some("brought")]);
    branch(&folder.path, "3", true);
    let (out, _, _) = json_of(&folder.path, None, &[]);
    let lines = json::lines(&out);
    let line = plan_line(&lines, "3");
    assert_eq!(line.at("format").as_u64(), Some(1), "{}", out);
    let ends: Vec<Option<&str>> = line
        .at("rounds")
        .as_array()
        .unwrap()
        .iter()
        .map(|round| round.get("end").and_then(Json::as_str))
        .collect();
    assert_eq!(ends, [Some("interrupted"), Some("brought")], "{}", out);
}

#[test]
fn test_WB_STATUS_443_a_plan_with_a_round_brought_in_is_the_file_brought() {
    let folder = set_up_on_main();
    done_after_brought(&folder.path);
    golden_status_of(&folder, "9", "brought");
}

// ---- #531: the example files of a plan that is done, and of an open plan with no next role ----
//
// WB-STATUS-151: the file `done.json`. WB-STATUS-152: the file `no_next_role.json`. Neither line is in the list: a plan
// that is done is printed for `wb status <plan>` alone, and so is a plan with no stage and no move of a person.

/// As `golden_status`, for `wb status --format json <plan>`.
fn golden_status_of(folder: &Folder, plan: &str, case: &str) {
    let (out, _, run) = json_of(&folder.path, None, &[plan]);
    assert!(!out.is_empty(), "{}", text(&run.stderr));
    assert!(out.contains("\"kind\":\"plan\""), "{}", out);
    common::golden::check("status", case, &fixed_for_golden(&folder.path, &out, &[]));
}

#[test]
fn test_WB_STATUS_151_a_plan_that_is_done_is_the_file_done() {
    let folder = set_up_on_main();
    // A round of work after the acceptance: with the plan's file on its ref (#404), the merge is told by the work its
    // branch holds after the base of that round.
    comments(&folder.path, "9", &["[stamp] coder round 1"]);
    branch(&folder.path, "9", true);
    commit_on(&folder.path, "plan-9-work", "work.txt");
    git(&folder.path, &["merge", "-q", "--no-edit", "plan-9-work"]);
    golden_status_of(&folder, "9", "done");
}

#[test]
fn test_WB_STATUS_152_an_open_plan_with_no_next_role_is_the_file_no_next_role() {
    let folder = set_up_on_main();
    open(&folder.path, &["10"]);
    comments(&folder.path, "10", &[]);
    golden_status_of(&folder, "10", "no_next_role");
}

// ---- #657: `wb status` says the views left behind in one line naming `wb clean` (WB-STATUS-356) ----

const GIT_USER: [&str; 6] = [
    "-c",
    "user.name=Ada Lovelace",
    "-c",
    "user.email=ada@example.org",
    "-c",
    "commit.gpgsign=false",
];

/// A view of the repository made as `wb` makes it, with a commit for each subject and the folder of the lines of the
/// session that kept it (`session` is `<time>-<role>-<plan>`, its round 1). The folder of the view.
fn kept_view(folder: &Path, state: &Path, session: &str, subjects: &[&str]) -> std::path::PathBuf {
    let root = fs::canonicalize(folder).unwrap();
    let made = watchbill::view::make(
        root.to_str().unwrap(),
        &["src/brake.c".to_string()],
        &state.join("watchbill").join("views"),
        session,
    )
    .unwrap();
    for (number, subject) in subjects.iter().enumerate() {
        let path = format!("made-{}.c", number);
        put(&made.folder, &path, "int made;\n");
        git(&made.folder, &["add", "--", &path]);
        let mut args: Vec<&str> = GIT_USER.to_vec();
        args.extend(["-c", "maintenance.auto=false", "commit", "-q", "-m", subject]);
        git(&made.folder, &args);
    }
    let role = session.split("Z-").nth(1).unwrap().split('-').next().unwrap();
    let plan = session.rsplit('-').next().unwrap();
    let lines = state.join("watchbill").join("sessions").join(session);
    fs::create_dir_all(&lines).unwrap();
    fs::write(lines.join("stamp"), format!("[stamp] {} round 1\n", role)).unwrap();
    fs::write(lines.join("outcome"), "outcome: ended\nstatus: 0\nseconds: 5\n").unwrap();
    fs::write(
        lines.join("folder"),
        format!(
            "folder: {}\nbase: {}\nhead: {}\nbranch: {}\nissue: {}\n",
            made.folder.display(),
            made.base,
            made.head,
            made.branch,
            plan
        ),
    )
    .unwrap();
    made.folder
}

/// A file `src/brake.c` committed on the default branch, for the views.
fn with_a_file(folder: &Path) {
    put(folder, "src/brake.c", "int brake(void) { return 1; }\n");
    git(folder, &["add", "--", "src/brake.c"]);
    git(folder, &["commit", "-q", "-m", "The code"]);
}

/// `wb status` with these words, with the state folder given: what it printed, what it said on standard error, and
/// how it ended.
fn status_said(folder: &Path, state: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("status")
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env().into_iter().filter(|(name, _)| name != "XDG_STATE_HOME"))
        .env("XDG_STATE_HOME", state)
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started");
    (text(&run.stdout), text(&run.stderr), code(&run))
}

/// The lines of standard error that say what is left behind.
fn left_lines(err: &str) -> Vec<&str> {
    err.lines().filter(|line| line.contains("left behind")).collect()
}

const ONE_LEFT: &str =
    "wb status: 1 view left behind on this machine (use \"wb clean\" to bring in its work or remove it)";

#[test]
fn test_WB_STATUS_356_status_of_a_plan_with_a_view_left_behind_says_one_line_naming_wb_clean() {
    let (folder, state) = stamped_3();
    with_a_file(&folder.path);
    let view = kept_view(
        &folder.path,
        &state.path,
        "2026-11-22T100000Z-coder-3",
        &["Write the code"],
    );

    let (out, err, status) = status_said(&folder.path, &state.path, &["3"]);

    assert_eq!(status, Some(0), "{}{}", out, err);
    assert_eq!(left_lines(&err), vec![ONE_LEFT], "{}", err);
    // Nothing of it on standard output: no section, no line `kept:`, no hint, no folder.
    assert!(!out.contains("Left behind"), "{}", out);
    assert!(!out.lines().any(|line| line.starts_with("kept: ")), "{}", out);
    assert!(!out.contains("--ignore-kept"), "{}", out);
    assert!(!out.contains(&view.display().to_string()), "{}", out);
    assert!(!out.contains("Write the code"), "{}", out);
}

#[test]
fn test_WB_STATUS_356_status_with_no_plan_counts_every_view_left_behind_in_one_line() {
    let (folder, state) = stamped_3();
    with_a_file(&folder.path);
    kept_view(
        &folder.path,
        &state.path,
        "2026-11-22T100000Z-coder-3",
        &["Write the code"],
    );
    // A view with nothing in it is left behind too: `wb clean` removes it.
    kept_view(&folder.path, &state.path, "2026-11-22T110000Z-tester-4", &[]);

    let (out, err, _) = status_said(&folder.path, &state.path, &[]);

    assert_eq!(
        left_lines(&err),
        vec!["wb status: 2 views left behind on this machine (use \"wb clean\" to bring in their work or remove them)"],
        "{}",
        err
    );
    assert!(!out.contains("left behind") && !out.contains("kept"), "{}", out);
}

#[test]
fn test_WB_STATUS_356_status_of_a_plan_counts_the_views_of_that_plan_alone() {
    let (folder, state) = stamped_3();
    with_a_file(&folder.path);
    kept_view(
        &folder.path,
        &state.path,
        "2026-11-22T100000Z-coder-3",
        &["Write the code"],
    );
    kept_view(&folder.path, &state.path, "2026-11-22T110000Z-coder-4", &["Another"]);

    let (_, err, _) = status_said(&folder.path, &state.path, &["3"]);

    assert_eq!(left_lines(&err), vec![ONE_LEFT], "{}", err);
}

#[test]
fn test_WB_STATUS_356_with_no_view_left_behind_no_line_is_said() {
    let (folder, state) = stamped_3();

    for args in [&[][..], &["3"][..]] {
        let (out, err, _) = status_said(&folder.path, &state.path, args);
        assert!(left_lines(&err).is_empty(), "{:?}: {}", args, err);
        assert!(
            !out.contains("Left behind") && !out.contains("left behind"),
            "{:?}: {}",
            args,
            out
        );
    }
}

#[test]
fn test_WB_STATUS_356_a_round_that_brought_nothing_back_names_no_view() {
    let (folder, state) = stamped_3();
    let view = state.path.join("watchbill/views/view-1");
    fs::create_dir_all(&view).unwrap();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(
        &state.path,
        "coder",
        "3",
        1,
        ENDED,
        Some(&format!(
            "uncommitted: src/a.c\nuncommitted: src/b.c\nview: kept {}\n",
            view.display()
        )),
    );

    let (out, _, _) = status_said(&folder.path, &state.path, &["3"]);

    // The round is said as it was (WB-STATUS-82), and no view beside it.
    assert!(
        out.lines().any(|line| line == "coder round 1: no commit came back"),
        "{}",
        out
    );
    assert!(
        !out.contains("; kept:") && !out.contains(&view.display().to_string()),
        "{}",
        out
    );
}

// ---- WB-STATUS-378 (#708): the lines of a round ended and taken back are no view left behind ----

/// A round of `session` whose view was kept, then taken back: its commits on the branch, the view removed, and the lines
/// `take-back`, `took:` and `view: removed` after its `back`, as a take-back leaves them.
fn taken_back(folder: &Path, state: &Path, session: &str) {
    let view = kept_view(folder, state, session, &["Write the code"]);
    let head = git_text(&view, &["rev-parse", "HEAD"]).trim().to_string();
    let lines = state.join("watchbill").join("sessions").join(session);
    fs::write(
        lines.join("back"),
        format!(
            "not taken: {} Write the code\nview: kept {}\ntake-back\ntook: {} Write the code\nview: removed\n",
            head,
            view.display(),
            head
        ),
    )
    .unwrap();
    fs::remove_dir_all(&view).unwrap();
}

#[test]
fn test_WB_STATUS_378_a_round_ended_and_taken_back_is_not_counted_as_left_behind_and_no_rm_r_is_offered() {
    // A control where it is green before the code of #708: since #657 `wb status` has no section `Left behind:`, and a
    // view removed is not counted (`clean::left_count`); the test holds that it stays so.
    let (folder, state) = stamped_3();
    with_a_file(&folder.path);
    taken_back(&folder.path, &state.path, "2026-11-22T100000Z-coder-3");
    taken_back(&folder.path, &state.path, "2026-11-22T110000Z-tester-3");

    for args in [&[][..], &["3"][..]] {
        let (out, err, status) = status_said(&folder.path, &state.path, args);

        assert_eq!(status, Some(0), "{:?}: {}{}", args, out, err);
        assert!(left_lines(&err).is_empty(), "{:?}: {}", args, err);
        assert!(
            !out.contains("left behind") && !out.contains("Left behind"),
            "{:?}: {}",
            args,
            out
        );
        assert!(
            !out.contains("rm -r") && !err.contains("rm -r"),
            "{:?}: {}{}",
            args,
            out,
            err
        );
    }
}

#[test]
fn test_WB_STATUS_378_beside_a_round_taken_back_a_view_still_kept_is_counted_alone() {
    let (folder, state) = stamped_3();
    with_a_file(&folder.path);
    taken_back(&folder.path, &state.path, "2026-11-22T100000Z-coder-3");
    kept_view(&folder.path, &state.path, "2026-11-22T120000Z-fixer-3", &["A fix"]);

    for args in [&[][..], &["3"][..]] {
        let (out, err, _) = status_said(&folder.path, &state.path, args);

        assert_eq!(left_lines(&err), vec![ONE_LEFT], "{:?}: {}", args, err);
        assert!(
            !out.contains("rm -r") && !err.contains("rm -r"),
            "{:?}: {}{}",
            args,
            out,
            err
        );
    }
}

// ---- #516: the example files hold each move of a person and a round running; a plan's line lists its jobs ----
//
// WB-STATUS-387, 149 before #655: the files `plan_to_accept`, `needs_a_person`, `waits`, `running` and
// `named_by_its_job` of `tests/golden/status/`, each from the helper of #387. WB-STATUS-150: a plan's line holds
// `jobs`.

/// As `golden_status`, with the state folder the test gives, and the words of the output that differ from one run to the
/// next as `(what, fixed word)`: the state folder, and the name of a plan that is the hash of its first `plan.yml`.
fn golden_status_fixed(folder: &Folder, state: Option<&Path>, case: &str, fixed: &[(String, &str)]) {
    let (out, _, run) = json_of(&folder.path, state, &[]);
    assert!(!out.is_empty(), "{}", text(&run.stderr));
    let mut out = fixed_for_golden(&folder.path, &out, &[]);
    for (what, word) in fixed {
        assert!(out.contains(what.as_str()), "{} is not in {}", what, out);
        out = out.replace(what.as_str(), word);
    }
    common::golden::check("status", case, &out);
}

/// `wb plan -b <name> -m <message>`: the text taken in as a job of the plan of `name` (#655). Its whole hash.
fn taken_in(folder: &Path, name: &str, message: &str) -> String {
    let args = ["-b", name, "-m", message];
    // In this process, with an organisation's file of the test: the real `/etc/watchbill` is not read, and a machine
    // without one (a container) gives the same files.
    let words: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let org_folder = common::folder();
    let org = org_folder.path.join("organisation.yml");
    fs::write(
        &org,
        "levels: [public, internal, confidential]\nrunners:\n  stand-in:\n    tools: this machine\n    model: a stand-in\n    agreement: none\n    up_to: internal\n    start: ['/bin/true']\n    reach: []\ndefault: stand-in\n",
    )
    .unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ran = watchbill::plan_on(&words, folder, &org, &mut out, &mut err);
    assert_eq!(ran, 0, "{}{}", text(&out), text(&err));
    let hashed = git_with(
        folder,
        &["hash-object", "--stdin"],
        &[],
        format!("{}\n", message).as_bytes(),
    );
    text(&hashed.stdout).trim().to_string()
}

/// A plan of one job of the text with no name, as `wb plan <job>` of 0.13.0 wrote it: one signed commit with no parent
/// and no trailer `Name:`, whose hash names the plan's ref. `wb` makes no such plan since #655, and reads it still. The
/// plan's hash.
fn plan_with_no_name(folder: &Path, message: &str) -> String {
    let must = |args: &[&str], input: &[u8]| -> String {
        let run = git_with(folder, args, &[], input);
        assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
        text(&run.stdout).trim().to_string()
    };
    let hash = must(&["hash-object", "-w", "--stdin"], format!("{}\n", message).as_bytes());
    let jobs = must(&["mktree"], format!("100644 blob {}\t{}\n", hash, hash).as_bytes());
    let tree = must(&["mktree"], format!("040000 tree {}\tjobs\n", jobs).as_bytes());
    let level = fs::read_to_string(config(folder))
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.strip_prefix("confidentiality: ").map(str::to_string))
        .unwrap_or_else(|| "confidential".to_string());
    let message = format!("plan add new\n\njob {}\n\nSource: none\nLevel: {}\n", hash, level);
    let commit = must(&["commit-tree", "-S", &tree], message.as_bytes());
    must(
        &["update-ref", &format!("refs/watchbill/plans/{}", commit), &commit],
        b"",
    );
    commit
}

#[test]
fn test_WB_STATUS_387_a_plan_to_accept_is_the_file_plan_to_accept() {
    let folder = set_up_on_main();
    open(&folder.path, &["184"]);
    comments(&folder.path, "184", &[]);
    branch(&folder.path, "184", false);
    golden_status(&folder, "plan_to_accept", &[]);
}

#[test]
fn test_WB_STATUS_387_a_session_that_ended_needing_a_person_is_the_file_needs_a_person() {
    let folder = set_up_on_main();
    open(&folder.path, &["54"]);
    comments(&folder.path, "54", &["[stamp] coder round 1"]);
    stamps_on_ref(
        &folder.path,
        "54",
        // #557: a needs_person waits for a person only while a question is open.
        &[
            "[questions] 54.coder q1\n\nq1: Which one?\n",
            "[needs_person] 54.coder\n\nThe CRC part is not there.\n",
        ],
    );
    branch(&folder.path, "54", true);
    golden_status(&folder, "needs_a_person", &[]);
}

// WB-STATUS-158 (#557), and since #722 WB-STATUS-397: a needs_person with no question open is a person's move, the form
// of `tests/golden-proposed/status/needs_person_no_question.json` of #720, which this file now holds.
#[test]
fn test_WB_STATUS_158_a_needs_person_with_no_question_open_is_the_file_needs_person_no_question() {
    let folder = set_up_on_main();
    open(&folder.path, &["54"]);
    comments(&folder.path, "54", &["[stamp] coder round 1"]);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[needs_person] 54.coder\n\nThe CRC part is not there.\n"],
    );
    branch(&folder.path, "54", true);
    golden_status(&folder, "needs_person_no_question", &[]);
}

#[test]
fn test_WB_STATUS_387_a_plan_that_waits_for_an_answer_is_the_file_waits() {
    let folder = set_up_on_main();
    open(&folder.path, &["56"]);
    // As in WB-STATUS-118: the question and the answer are on the plan's ref (#659), with no stamp, which at the tracker
    // never counted.
    comments(&folder.path, "56", &["[questions] 56.coder q3"]);
    branch(&folder.path, "56", true);
    // The answer comes after the acceptance: an acceptance after it would end the wait (WB-STATUS-441).
    stamps_on_ref(&folder.path, "56", &["[answers] 56.coder q3>person"]);
    golden_status(&folder, "waits", &[]);
}

#[test]
fn test_WB_STATUS_387_a_plan_with_a_round_running_is_the_file_running() {
    let folder = set_up_on_main();
    open(&folder.path, &["3"]);
    comments(&folder.path, "3", &["[stamp] tester round 1", "[stamp] coder round 1"]);
    branch(&folder.path, "3", true);
    let state = common::folder();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    session(&state.path, "coder", "3", 1, ENDED, Some(TAKEN));
    // A session that runs: its process is one that is read as `wb`; its `since` is the same in each run.
    let program = state.path.join("wb");
    let mut running = stand_in("/bin/sh", &program, &["-c", "while :; do sleep 1; done"]);
    session(
        &state.path,
        "reviewer",
        "3",
        1,
        &format!("outcome: running\npid: {}\nsince: 1700000000\n", running.id()),
        Some(NOTHING),
    );
    golden_status_fixed(
        &folder,
        Some(&state.path),
        "running",
        &[(state.path.display().to_string(), "<state>")],
    );
    let _ = running.kill();
    let _ = running.wait();
}

#[test]
fn test_WB_STATUS_387_a_plan_named_by_its_hash_is_the_file_named_by_its_job() {
    let folder = set_up_on_main();
    // Since #655 a job has no name, and `wb` makes no plan with no name: the plan is one of 0.13.0.
    plan_with_no_name(&folder.path, "Brake on a command.");
    let names = git_text(
        &folder.path,
        &["for-each-ref", "--format=%(refname:strip=3)", "refs/watchbill/plans/"],
    );
    let name = names.trim().to_string();
    assert!(
        name.len() >= 7 && name.chars().all(|c| c.is_ascii_hexdigit()),
        "the plan is named by a hash: {:?}",
        names
    );
    golden_status_fixed(&folder, None, "named_by_its_job", &[(name, "<plan>")]);
}

#[test]
fn test_WB_STATUS_368_a_plans_line_holds_its_jobs_with_no_name_and_their_whole_hashes_in_the_order_of_their_intakes() {
    let folder = set_up_on_main();
    // The order of the intakes is the order the texts are taken in (#521); a job has no name since #655.
    let first = taken_in(&folder.path, "work", "Hold the brake.");
    let second = taken_in(&folder.path, "work", "Brake on a command.");
    assert_eq!(
        (second.len() >= 40, first.len() >= 40),
        (true, true),
        "{} {}",
        second,
        first
    );
    let plan = plan_hash_of(&folder.path, "work");
    let (out, _, _) = json_of(&folder.path, None, &[]);
    let lines = json::lines(&out);
    let line = plan_line(&lines, &plan);
    let jobs = line
        .at("jobs")
        .as_array()
        .unwrap_or_else(|| panic!("no jobs in {:?}", line));
    assert_eq!(jobs.len(), 2, "{}", out);
    assert!(jobs[0].at("name").is_null(), "{}", out);
    assert_eq!(jobs[0].at("hash").as_str(), Some(first.as_str()), "{}", out);
    assert!(jobs[1].at("name").is_null(), "{}", out);
    assert_eq!(jobs[1].at("hash").as_str(), Some(second.as_str()), "{}", out);
    for job in jobs {
        assert_eq!(job.keys(), ["name", "hash"], "{}", out);
    }
}

/// The patterns of a stand-in tracker that writes down each call, and refuses a name that is no number of its own as
/// a real tracker's tool does.
const TRACKER_THAT_REFUSES: &str =
    "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && cat .tracker/{issue}.comments\"
issue_address: \"mkdir -p .calls && echo {issue} >> .calls/issue_address && cat .tracker/{issue}.address\"
";

#[test]
fn test_WB_STATUS_155_one_plan_of_wb_plan_shows_its_status_and_runs_no_tracker_command() {
    let folder = set_up_with(TRACKER_THAT_REFUSES);
    git(&folder.path, &["branch", "-m", "main"]);
    taken_in(&folder.path, "303-compare-from-git", "Compare from git.");
    // The plan is named by its first commit, shown by 12 digits (#521).
    let plan = plan_hash_of(&folder.path, "303-compare-from-git");
    // The list reads it.
    let listed = wb(&folder.path, &["status"], "");
    assert_eq!(code(&listed), Some(0), "{}", text(&listed.stderr));
    assert!(text(&listed.stdout).contains(&plan[..12]), "{}", text(&listed.stdout));
    let _ = fs::remove_dir_all(folder.path.join(".calls"));

    let run = wb(&folder.path, &["status", &plan], "");

    let (out, err) = (text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), code(&listed), "{}\n{}", out, err);
    assert!(out.contains(&plan[..12]), "{}\n{}", out, err);
    assert!(!out.contains("Not read:"), "{}\n{}", out, err);
    assert!(!err.contains("issue_address"), "{}", err);
    // No tracker command is run for a plan that posts nothing to the tracker (#365).
    assert!(calls(&folder.path, "issue_address").is_empty(), "issue_address was run");
    assert!(
        calls(&folder.path, "issue_comments").is_empty(),
        "issue_comments was run"
    );
}

#[test]
fn test_WB_STATUS_156_a_failing_issue_address_leaves_the_title_out_with_one_line_and_shows_the_rest() {
    let folder = set_up_with(TRACKER_THAT_REFUSES);
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);
    put(&folder.path, ".tracker/5.address", "The brakes hold\n");
    let titled = wb(&folder.path, &["status", "5"], "");
    let with_title = text(&titled.stdout);
    assert!(
        with_title.contains("\t5  plan-5-work  The brakes hold\n"),
        "{}\n{}",
        with_title,
        text(&titled.stderr)
    );
    // The tracker's tool now fails for the issue.
    fs::remove_file(folder.path.join(".tracker/5.address")).unwrap();

    let run = wb(&folder.path, &["status", "5"], "");

    let (out, err) = (text(&run.stdout), text(&run.stderr));
    // The exit status is the one it has with the title.
    assert_eq!(code(&run), code(&titled), "{}\n{}", out, err);
    // The rest of the plan's status is shown as with the title, the title alone left out.
    assert_eq!(out, with_title.replace("  The brakes hold\n", "\n"), "{}", err);
    assert!(!out.contains("Not read:"), "{}", out);
    // One line says that the title was left out, and why: the pattern that failed. The tool's own words follow it in
    // one line of their own (#573).
    let tool = "wb status: `issue_address` said: ";
    let said: Vec<&str> = err
        .lines()
        .filter(|line| line.contains("`issue_address`") && !line.starts_with(tool))
        .collect();
    assert_eq!(said.len(), 1, "{}", err);
    assert_eq!(err.lines().filter(|line| line.starts_with(tool)).count(), 1, "{}", err);
    assert!(said[0].contains("plan 5"), "{}", err);
}

// ---- One call for many: the tracker and the git server asked once in a run (#569) ----

/// The per-plan patterns of a stand-in tracker and git server that write down each call: the comments of an issue,
/// and the open change of a branch.
const PER_PLAN: &str =
    "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && cat .tracker/{issue}.comments\"
change_of_branch: \"mkdir -p .calls && echo {branch} >> .calls/change_of_branch && cat .tracker/{branch}.change\"
";

/// The one call of the git server for every branch: `<branch> <change>` for each open change.
const CHANGES_OF_BRANCHES: &str =
    "changes_of_branches: \"mkdir -p .calls && echo x >> .calls/changes_of_branches && cat .tracker/changes\"
";

/// The one call of the tracker for every issue: `<issue>` alone, then `<issue> <first line>` for each comment.
const ISSUES_COMMENTS: &str =
    "issues_comments: \"mkdir -p .calls && echo x >> .calls/issues_comments && cat .tracker/issues.comments\"
";

/// The issues that `tracked_plans` puts in the flow.
const MANY: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"];

/// The first lines of the comments of an issue of `tracked_plans`: 5 has a stamp and a question at the tracker, which
/// since #659 opens no question.
fn many_lines(issue: &str) -> Vec<&'static str> {
    if issue == "5" {
        vec!["[stamp] coder round 1", "[questions] 5.coder q1"]
    } else {
        vec![]
    }
}

/// Twelve plans in the flow, each read from the tracker (no stamp on its ref), 2 and 7 with an open change. The
/// answers of the per-plan patterns are written, and the same answers as the one reply of each one call, with an
/// issue and a branch more that are not in the flow.
fn tracked_plans(folder: &Path) {
    for issue in MANY {
        // At the tracker alone, as a plan begun before: since #659 its question there counts for nothing.
        tracker_comments(folder, issue, &many_lines(issue));
        branch(folder, issue, true);
        let change = match issue {
            "2" => "202\n",
            "7" => "207\n",
            _ => "",
        };
        put(folder, &format!(".tracker/plan-{}-work.change", issue), change);
    }
    let mut issues = String::from("99\n99 [questions] 99.coder q1\n");
    for issue in MANY {
        issues.push_str(&format!("{}\n", issue));
        for line in many_lines(issue) {
            issues.push_str(&format!("{} {}\n", issue, line));
        }
    }
    put(
        folder,
        ".tracker/changes",
        "plan-99-work 990\nplan-2-work 202\nplan-7-work 207\n",
    );
    put(folder, ".tracker/issues.comments", &issues);
}

#[test]
fn test_WB_STATUS_161_one_status_over_many_plans_asks_the_tracker_and_the_git_server_once_and_lists_the_same() {
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    // With the per-plan patterns alone, as before.
    let before = wb(&folder.path, &["status"], "");
    let listed = text(&before.stdout);
    assert_eq!(code(&before), Some(0), "{}", text(&before.stderr));
    for (issue, change) in [("2", "#202"), ("7", "#207")] {
        let line = listed
            .lines()
            .find(|line| line.contains(&format!("plan-{}-work ", issue)))
            .unwrap_or_default();
        assert!(line.contains(change), "{}", listed);
    }
    // The check that both forms list the question of 5 is left out: since #659 a question at the tracker opens none
    // (WB-ANSWER-233), so it can no longer check what it did (#659, leave 2).
    assert_eq!(calls(&folder.path, "issue_comments").len(), MANY.len());
    assert_eq!(calls(&folder.path, "change_of_branch").len(), MANY.len());
    fs::remove_dir_all(folder.path.join(".calls")).unwrap();
    add_patterns(&folder.path, &format!("{}{}", CHANGES_OF_BRANCHES, ISSUES_COMMENTS));

    let run = wb(&folder.path, &["status"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), listed, "{}", text(&run.stderr));
    assert_eq!(calls(&folder.path, "changes_of_branches").len(), 1);
    assert_eq!(calls(&folder.path, "issues_comments").len(), 1);
    assert!(
        calls(&folder.path, "change_of_branch").is_empty(),
        "change_of_branch was run: {:?}",
        calls(&folder.path, "change_of_branch")
    );
    assert!(
        calls(&folder.path, "issue_comments").is_empty(),
        "issue_comments was run: {:?}",
        calls(&folder.path, "issue_comments")
    );
}

#[test]
fn test_WB_STATUS_161_a_one_call_that_fails_leaves_each_plan_that_needs_it_not_read_and_runs_no_per_plan_pattern() {
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    add_patterns(&folder.path, &format!("{}{}", CHANGES_OF_BRANCHES, ISSUES_COMMENTS));
    // The git server's tool fails.
    fs::remove_file(folder.path.join(".tracker/changes")).unwrap();

    let run = wb(&folder.path, &["status"], "");

    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}\n{}", out, text(&run.stderr));
    // Every plan needs the git server's answer, so nothing is listed before the heading.
    assert!(out.starts_with("Not read:\n"), "{}", out);
    for issue in MANY {
        assert!(
            out.contains(&format!(
                "\n  {}  `changes_of_branches` of watchbill.yml ended with 1\n",
                issue
            )),
            "{}: {}",
            issue,
            out
        );
    }
    assert_eq!(calls(&folder.path, "changes_of_branches").len(), 1);
    assert!(
        calls(&folder.path, "change_of_branch").is_empty(),
        "change_of_branch was run in its place: {:?}",
        calls(&folder.path, "change_of_branch")
    );
}

#[test]
fn test_WB_STATUS_162_without_changes_of_branches_change_of_branch_is_run_for_each_plan_and_issues_comments_still_once()
{
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    let listed = text(&wb(&folder.path, &["status"], "").stdout);
    fs::remove_dir_all(folder.path.join(".calls")).unwrap();
    add_patterns(&folder.path, ISSUES_COMMENTS);

    let run = wb(&folder.path, &["status"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), listed, "{}", text(&run.stderr));
    let mut branches: Vec<String> = MANY.iter().map(|issue| format!("plan-{}-work", issue)).collect();
    branches.sort();
    assert_eq!(calls(&folder.path, "change_of_branch"), branches);
    assert_eq!(calls(&folder.path, "issues_comments").len(), 1);
    assert!(
        calls(&folder.path, "issue_comments").is_empty(),
        "issue_comments was run: {:?}",
        calls(&folder.path, "issue_comments")
    );
}

#[test]
fn test_WB_STATUS_162_without_issues_comments_issue_comments_is_run_for_each_plan_and_changes_of_branches_still_once() {
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    let listed = text(&wb(&folder.path, &["status"], "").stdout);
    fs::remove_dir_all(folder.path.join(".calls")).unwrap();
    add_patterns(&folder.path, CHANGES_OF_BRANCHES);

    let run = wb(&folder.path, &["status"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), listed, "{}", text(&run.stderr));
    let mut issues: Vec<String> = MANY.iter().map(|issue| issue.to_string()).collect();
    issues.sort();
    assert_eq!(calls(&folder.path, "issue_comments"), issues);
    assert_eq!(calls(&folder.path, "changes_of_branches").len(), 1);
    assert!(
        calls(&folder.path, "change_of_branch").is_empty(),
        "change_of_branch was run: {:?}",
        calls(&folder.path, "change_of_branch")
    );
}

#[test]
fn test_WB_STATUS_162_an_issue_that_issues_comments_does_not_name_is_read_with_issue_comments_alone() {
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    let listed = text(&wb(&folder.path, &["status"], "").stdout);
    fs::remove_dir_all(folder.path.join(".calls")).unwrap();
    add_patterns(&folder.path, &format!("{}{}", CHANGES_OF_BRANCHES, ISSUES_COMMENTS));
    // The tracker's one reply does not name 5, as for a closed issue whose branch is still in the flow.
    let reply: String = read(&folder.path.join(".tracker/issues.comments"))
        .lines()
        .filter(|line| *line != "5" && !line.starts_with("5 "))
        .map(|line| format!("{}\n", line))
        .collect();
    put(&folder.path, ".tracker/issues.comments", &reply);

    let run = wb(&folder.path, &["status"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), listed, "{}", text(&run.stderr));
    assert_eq!(calls(&folder.path, "issues_comments").len(), 1);
    assert_eq!(calls(&folder.path, "issue_comments"), ["5"]);
}

/// The output of a `wb status` where every plan of `tracked_plans` is under `Not read` for the same reason, and the
/// exit status is 1: nothing comes before the heading, and each plan has its line with `why` in it.
fn all_not_read(run: &std::process::Output, why: &str) {
    let out = text(&run.stdout);
    assert_eq!(code(run), Some(1), "{}\n{}", out, text(&run.stderr));
    assert!(out.starts_with("Not read:\n"), "{}", out);
    for issue in MANY {
        let line = out
            .lines()
            .find(|line| line.starts_with(&format!("  {}  ", issue)))
            .unwrap_or_default();
        assert!(line.contains(why), "{}: {}", issue, out);
    }
}

#[test]
fn test_WB_STATUS_161_a_line_of_changes_of_branches_not_in_its_form_refuses_the_whole_reply() {
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    add_patterns(&folder.path, &format!("{}{}", CHANGES_OF_BRANCHES, ISSUES_COMMENTS));
    put(&folder.path, ".tracker/changes", "plan-2-work 202\nplan-7-work\n");

    let run = wb(&folder.path, &["status"], "");

    all_not_read(
        &run,
        "`changes_of_branches` of watchbill.yml printed a line that is not `<branch> <change>`",
    );
    assert!(
        calls(&folder.path, "change_of_branch").is_empty(),
        "change_of_branch was run in its place: {:?}",
        calls(&folder.path, "change_of_branch")
    );
}

#[test]
fn test_WB_STATUS_161_an_issues_comments_that_fails_leaves_each_plan_read_from_the_tracker_not_read() {
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    add_patterns(&folder.path, &format!("{}{}", CHANGES_OF_BRANCHES, ISSUES_COMMENTS));
    // The tracker's tool fails.
    fs::remove_file(folder.path.join(".tracker/issues.comments")).unwrap();

    let run = wb(&folder.path, &["status"], "");

    all_not_read(&run, "`issues_comments` of watchbill.yml ended with 1");
    assert_eq!(calls(&folder.path, "issues_comments").len(), 1);
    assert!(
        calls(&folder.path, "issue_comments").is_empty(),
        "issue_comments was run in its place: {:?}",
        calls(&folder.path, "issue_comments")
    );
}

#[test]
fn test_WB_STATUS_161_a_one_reply_is_read_through_the_cap_of_tool_output() {
    let folder = set_up_with(PER_PLAN);
    tracked_plans(&folder.path);
    add_patterns(&folder.path, &format!("{}{}", CHANGES_OF_BRANCHES, ISSUES_COMMENTS));
    // One comment's first line of more than 1 MiB.
    put(
        &folder.path,
        ".tracker/issues.comments",
        &format!("1\n1 {}\n", "x".repeat(1024 * 1024)),
    );

    let run = wb(&folder.path, &["status"], "");

    all_not_read(&run, "`issues_comments` of watchbill.yml printed more than 1 MiB");
    assert!(calls(&folder.path, "issue_comments").is_empty());
}

#[test]
fn test_WB_STATUS_161_the_tracker_is_not_asked_when_every_plan_is_read_from_its_ref() {
    let folder = set_up_with(PER_PLAN);
    for issue in ["1", "2", "3"] {
        // A stamp on each plan's ref: its questions and answers are read from there.
        comments(&folder.path, issue, &["[stamp] planner round 1"]);
        branch(&folder.path, issue, true);
    }
    put(&folder.path, ".tracker/changes", "plan-2-work 202\n");
    put(&folder.path, ".tracker/issues.comments", "1\n2\n3\n");
    add_patterns(&folder.path, &format!("{}{}", CHANGES_OF_BRANCHES, ISSUES_COMMENTS));

    let run = wb(&folder.path, &["status"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stdout).contains("plan-2-work"), "{}", text(&run.stdout));
    assert!(
        calls(&folder.path, "issues_comments").is_empty(),
        "issues_comments was run: {:?}",
        calls(&folder.path, "issues_comments")
    );
    assert!(calls(&folder.path, "issue_comments").is_empty());
    assert_eq!(calls(&folder.path, "changes_of_branches").len(), 1);
}

#[test]
fn test_WB_STATUS_162_with_issues_comments_and_no_issue_comments_an_issue_it_does_not_name_is_read_as_with_neither() {
    // `change_of_branch` alone of the per-plan patterns: no `issue_comments`.
    let folder = set_up_with(
        "change_of_branch: \"mkdir -p .calls && echo {branch} >> .calls/change_of_branch && cat .tracker/{branch}.change\"
",
    );
    tracked_plans(&folder.path);
    let before = wb(&folder.path, &["status"], "");
    assert_eq!(code(&before), Some(0), "{}", text(&before.stderr));
    add_patterns(&folder.path, ISSUES_COMMENTS);
    // The tracker's one reply does not name 5, as for a closed issue whose branch is still in the flow.
    let reply: String = read(&folder.path.join(".tracker/issues.comments"))
        .lines()
        .filter(|line| *line != "5" && !line.starts_with("5 "))
        .map(|line| format!("{}\n", line))
        .collect();
    put(&folder.path, ".tracker/issues.comments", &reply);

    let run = wb(&folder.path, &["status"], "");

    // Listed, with no comment of 5 read, and exit 0, as with neither pattern.
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), text(&before.stdout), "{}", text(&run.stderr));
    assert_eq!(text(&run.stderr), text(&before.stderr));
    assert_eq!(calls(&folder.path, "issues_comments").len(), 1);
}

// ---- #573: a name that is no plan, and a pattern's own words ----

/// Every pattern that asks the tracker or the git server, each writing what it was given under `.calls/`.
const RECORDED: &str =
    "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && cat .tracker/{issue}.comments\"
change_of_branch: \"mkdir -p .calls && echo {branch} >> .calls/change_of_branch\"
issue_address: \"mkdir -p .calls && echo {issue} >> .calls/issue_address && echo Title\"
issue_comment: \"mkdir -p .calls && echo x >> .calls/issue_comment\"
open_issues: \"mkdir -p .calls && echo x >> .calls/open_issues\"
";

#[test]
fn test_WB_STATUS_165_a_name_that_is_no_plan_is_said_in_one_line_ends_with_1_and_asks_no_tracker() {
    let folder = set_up_with(RECORDED);
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);

    for name in [
        "6",
        "no-such-plan",
        "71ef0a7014f24ab9ea23889153ec0fd68ae0ddc4",
        "71ef0a7",
    ] {
        for form in [&[][..], &["-s"][..], &["--porcelain"][..], &["--format", "json"][..]] {
            let mut args = vec!["status", name];
            args.extend(form);
            let run = wb(&folder.path, &args, "");
            assert_eq!(code(&run), Some(1), "{:?}: {}", args, text(&run.stderr));
            assert_eq!(text(&run.stdout), "", "{:?}", args);
            assert_eq!(
                text(&run.stderr),
                format!("wb status: no plan {}\n", name),
                "{:?}",
                args
            );
            assert!(
                !folder.path.join(".calls").exists(),
                "{:?}: a pattern was run: {:?}",
                args,
                fs::read_dir(folder.path.join(".calls")).map(|dir| dir.count())
            );
        }
    }
    // A plan whose branch is here is still read as before, with the tracker asked.
    let run = wb(&folder.path, &["status", "5"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(calls(&folder.path, "issue_address"), ["5"]);
}

/// The lines of standard error that hold `words`.
fn lines_with<'a>(err: &'a str, words: &str) -> Vec<&'a str> {
    err.lines().filter(|line| line.contains(words)).collect()
}

#[test]
fn test_WB_STATUS_167_a_failing_patterns_standard_error_is_one_line_after_wb_s_own_and_its_other_lines_are_not_said() {
    let folder = set_up();
    add_patterns(
        &folder.path,
        "issue_address: \"echo 'invalid issue format: 5' >&2; echo 'more words of the tool' >&2; exit 1\"\n",
    );
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);

    let run = wb(&folder.path, &["status", "5"], "");

    let (out, err) = (text(&run.stdout), text(&run.stderr));
    // The title is left out, and the rest shown (#558).
    assert_eq!(code(&run), Some(0), "{}\n{}", out, err);
    let lines: Vec<&str> = err.lines().collect();
    let own = lines
        .iter()
        .position(|line| line.starts_with("wb status: the title of plan 5 was not read"))
        .unwrap_or_else(|| panic!("{}", err));
    assert_eq!(
        lines.get(own + 1).copied(),
        Some("wb status: `issue_address` said: invalid issue format: 5"),
        "{}",
        err
    );
    assert_eq!(lines_with(&err, "invalid issue format").len(), 1, "{}", err);
    assert!(!err.contains("more words of the tool"), "{}", err);
    assert!(!out.contains("invalid issue format"), "{}", out);
}

#[test]
fn test_WB_STATUS_167_a_pattern_that_writes_more_than_the_cap_on_standard_error_ends_and_is_said_by_its_first_line() {
    let folder = set_up();
    // 200 KiB after the first line, more than the 64 KiB that is kept: the rest is read and dropped.
    add_patterns(
        &folder.path,
        "issue_address: \"echo 'invalid issue format: 5' >&2; yes 'more words of the tool' | head -c 204800 >&2; exit 1\"\n",
    );
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);

    let run = wb(&folder.path, &["status", "5"], "");

    let (out, err) = (text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), Some(0), "{}\n{}", out, err);
    assert_eq!(
        lines_with(&err, "said:"),
        ["wb status: `issue_address` said: invalid issue format: 5"],
        "{}",
        err
    );
    assert!(!err.contains("more words of the tool"), "{}", err);
}

#[test]
fn test_WB_STATUS_167_a_said_line_is_cut_to_200_characters() {
    let folder = set_up();
    // One line of 200 KiB, with no end of line.
    add_patterns(
        &folder.path,
        "issue_address: \"yes x | head -c 204800 | tr -d '[:space:]' >&2; exit 1\"\n",
    );
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);

    let run = wb(&folder.path, &["status", "5"], "");

    let (out, err) = (text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), Some(0), "{}\n{}", out, err);
    assert_eq!(
        lines_with(&err, "said:"),
        [format!("wb status: `issue_address` said: {}…", "x".repeat(200))],
        "{}",
        err
    );
}

#[test]
fn test_WB_STATUS_167_the_same_words_of_a_pattern_that_fails_for_many_plans_are_said_once_in_a_run() {
    let folder = set_up_with(
        "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && echo 'gh: not logged in' >&2 && echo 'run gh auth login' >&2 && exit 1\"\n",
    );
    open(&folder.path, &["1", "2"]);

    for form in [&[][..], &["-s"][..], &["--format", "json"][..]] {
        let mut args = vec!["status"];
        args.extend(form);
        let run = wb(&folder.path, &args, "");
        let (out, err) = (text(&run.stdout), text(&run.stderr));
        // Both plans are not read, and said so as before.
        assert_eq!(code(&run), Some(1), "{:?}: {}\n{}", args, out, err);
        assert_eq!(lines_with(&err, "was not read").len(), 2, "{:?}: {}", args, err);
        assert_eq!(
            lines_with(&err, "gh: not logged in"),
            ["wb status: `issue_comments` said: gh: not logged in"],
            "{:?}: {}",
            args,
            err
        );
        assert!(!err.contains("run gh auth login"), "{:?}: {}", args, err);
        assert!(!out.contains("not logged in"), "{:?}: {}", args, out);
    }
    assert_eq!(calls(&folder.path, "issue_comments").len(), 6);
}

#[test]
fn test_WB_STATUS_167_the_standard_error_of_a_pattern_that_ends_with_0_is_not_said() {
    let folder = set_up_with(
        "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && echo 'a warning of the tool' >&2 && cat .tracker/{issue}.comments\"\n",
    );
    comments(&folder.path, "5", &[]);
    open(&folder.path, &["5"]);

    for args in [&["status"][..], &["status", "5"][..]] {
        let run = wb(&folder.path, args, "");
        let err = text(&run.stderr);
        assert_eq!(code(&run), Some(0), "{:?}: {}", args, err);
        assert!(!err.contains("a warning of the tool"), "{:?}: {}", args, err);
    }
    assert_eq!(calls(&folder.path, "issue_comments"), ["5", "5"]);
}

// ---- Each plan's line as soon as it is read, in the same order (#570) ----

/// The per-plan pattern of a stand-in git server: the call for a branch held under `.hold/` waits until `.go` is there,
/// at most about two minutes, longer than a test waits, and each call that ends writes its branch to `.calls/ended`.
const HELD_CHANGE: &str = "change_of_branch: \"if [ -e .hold/{branch} ]; then i=0; while [ ! -e .go ] && [ $i -lt 2400 ]; do sleep 0.05; i=$((i+1)); done; fi; cat .tracker/{branch}.change && mkdir -p .calls && echo {branch} >> .calls/ended\"
";

/// How long a test waits for what must come, and how long it waits to see that nothing more comes.
const COMES_WITHIN: std::time::Duration = std::time::Duration::from_secs(30);
const NOTHING_MORE: std::time::Duration = std::time::Duration::from_millis(500);

/// Three plans in the flow at the same stage, each read from its ref, 2 and 3 with an open change of its own width: in
/// every form, plan 1's line comes first, then 2's, then 3's.
fn streamed_plans() -> Folder {
    let folder = set_up_with(HELD_CHANGE);
    for issue in ["1", "2", "3"] {
        comments(&folder.path, issue, &["[stamp] planner round 1"]);
        branch(&folder.path, issue, true);
    }
    put(&folder.path, ".tracker/plan-1-work.change", "");
    put(&folder.path, ".tracker/plan-2-work.change", "202\n");
    put(&folder.path, ".tracker/plan-3-work.change", "30303\n");
    folder
}

/// The branches whose call of `change_of_branch` has ended.
fn ended(folder: &Path) -> Vec<String> {
    fs::read_to_string(folder.join(".calls").join("ended"))
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// `wb` run as a child, its standard output read line by line as it comes. Dropped, it lets every held call go and
/// waits for `wb` to end, killing it after `COMES_WITHIN`, so that a test never hangs.
struct Streamed {
    child: std::process::Child,
    lines: std::sync::mpsc::Receiver<String>,
    go: std::path::PathBuf,
}

impl Streamed {
    /// Starts `wb` with the call of each branch in `held` held until `.go` is there.
    fn start(folder: &Path, args: &[&str], held: &[&str]) -> Streamed {
        let go = folder.join(".go");
        let _ = fs::remove_file(&go);
        let _ = fs::remove_dir_all(folder.join(".hold"));
        let _ = fs::remove_dir_all(folder.join(".calls"));
        for branch in held {
            put(folder, &format!(".hold/{}", branch), "");
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
            .args(args)
            .current_dir(folder)
            .env_clear()
            .envs(env())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("wb could not be started");
        let out = child.stdout.take().unwrap();
        let (send, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::BufRead;
            let mut reader = std::io::BufReader::new(out);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if send.send(line).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Streamed { child, lines, go }
    }

    /// The next line `wb` writes, or None where none comes within `wait` or standard output is closed.
    fn next(&self, wait: std::time::Duration) -> Option<String> {
        self.lines.recv_timeout(wait).ok()
    }

    /// Lets the held calls go, reads the rest of standard output to its end, and gives it with the exit status.
    fn finish(&mut self) -> (String, Option<i32>) {
        let _ = fs::write(&self.go, "");
        let mut rest = String::new();
        loop {
            match self.lines.recv_timeout(COMES_WITHIN) {
                Ok(line) => rest.push_str(&line),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("wb did not end; written so far: {:?}", rest),
            }
        }
        (rest, self.wait())
    }

    fn wait(&mut self) -> Option<i32> {
        let deadline = std::time::Instant::now() + COMES_WITHIN;
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return status.code(),
                Ok(None) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(20))
                }
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    panic!("wb did not end within {:?}", COMES_WITHIN);
                }
            }
        }
    }
}

impl Drop for Streamed {
    fn drop(&mut self) {
        let _ = fs::write(&self.go, "");
        let deadline = std::time::Instant::now() + COMES_WITHIN;
        while let Ok(None) = self.child.try_wait() {
            if std::time::Instant::now() >= deadline {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// Waits until the call of `branch` has ended, and fails where it does not within `COMES_WITHIN`.
fn wait_until_ended(folder: &Path, branch: &str) {
    let deadline = std::time::Instant::now() + COMES_WITHIN;
    while !ended(folder).iter().any(|name| name == branch) {
        assert!(
            std::time::Instant::now() < deadline,
            "the call of {} did not end",
            branch
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// What `wb status` with `args` prints when no call is held: its lines and its exit status.
fn unheld(folder: &Path, args: &[&str]) -> (String, Option<i32>) {
    let run = wb(folder, args, "");
    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(0), "{}\n{}", out, text(&run.stderr));
    (out, code(&run))
}

/// Reads the first `first` lines of a run as they come, and fails where one does not come or is not the line expected.
fn first_lines(run: &Streamed, expected: &[&str], first: usize, held: &str) -> String {
    let mut got = String::new();
    for line in &expected[..first] {
        let came = run
            .next(COMES_WITHIN)
            .unwrap_or_else(|| panic!("no line came while {} was held; written so far: {:?}", held, got));
        assert_eq!(came, *line, "written so far: {:?}", got);
        got.push_str(&came);
    }
    got
}

/// With the call of plan 3, the last, held: the lines up to plan 1's come before plan 3 is read, and with the call let
/// go, the whole output is as with no call held.
fn first_plan_before_the_last_is_read(args: &[&str], first: usize) {
    let folder = streamed_plans();
    let (all, status) = unheld(&folder.path, args);
    let expected: Vec<&str> = all.split_inclusive('\n').collect();
    assert_eq!(expected.len(), first + 2, "{}", all);
    assert!(expected[first - 1].contains("plan-1-work"), "{}", all);
    let mut run = Streamed::start(&folder.path, args, &["plan-3-work"]);

    let mut got = first_lines(&run, &expected, first, "plan-3-work");

    // Plan 3 is not read yet: its call is still held.
    assert!(
        !ended(&folder.path).iter().any(|name| name == "plan-3-work"),
        "plan 3 was read"
    );
    let (rest, code) = run.finish();
    got.push_str(&rest);
    assert_eq!(got, all);
    assert_eq!(code, status);
}

#[test]
fn test_WB_STATUS_163_the_json_form_writes_the_first_plan_s_line_before_the_last_plan_is_read() {
    // The repository's line, then plan 1's.
    first_plan_before_the_last_is_read(&["status", "--format", "json"], 2);
}

#[test]
fn test_WB_STATUS_163_the_short_form_writes_the_first_plan_s_line_before_the_last_plan_is_read() {
    first_plan_before_the_last_is_read(&["status", "--short"], 1);
}

#[test]
fn test_WB_STATUS_163_the_porcelain_form_writes_the_first_plan_s_line_before_the_last_plan_is_read() {
    first_plan_before_the_last_is_read(&["status", "--porcelain"], 1);
}

/// With the call of plan 2 held: the lines up to plan 1's come, plan 3 is read, and its line still waits for plan 2's;
/// with the call let go, the whole output is byte for byte as with no call held.
fn later_plan_waits_for_an_earlier_one(args: &[&str], first: usize) {
    let folder = streamed_plans();
    let (all, status) = unheld(&folder.path, args);
    let expected: Vec<&str> = all.split_inclusive('\n').collect();
    assert_eq!(expected.len(), first + 2, "{}", all);
    let mut run = Streamed::start(&folder.path, args, &["plan-2-work"]);

    let mut got = first_lines(&run, &expected, first, "plan-2-work");

    wait_until_ended(&folder.path, "plan-3-work");
    if let Some(line) = run.next(NOTHING_MORE) {
        panic!(
            "a line came before plan 2 was read: {:?}; written before it: {:?}",
            line, got
        );
    }
    let (rest, code) = run.finish();
    got.push_str(&rest);
    assert_eq!(got, all);
    assert_eq!(code, status);
}

#[test]
fn test_WB_STATUS_164_the_json_form_is_as_before_and_a_later_plan_read_first_waits_for_an_earlier_one() {
    later_plan_waits_for_an_earlier_one(&["status", "--format", "json"], 2);
}

#[test]
fn test_WB_STATUS_164_the_short_form_is_as_before_and_a_later_plan_read_first_waits_for_an_earlier_one() {
    later_plan_waits_for_an_earlier_one(&["status", "--short"], 1);
}

#[test]
fn test_WB_STATUS_164_the_porcelain_form_is_as_before_and_a_later_plan_read_first_waits_for_an_earlier_one() {
    later_plan_waits_for_an_earlier_one(&["status", "--porcelain"], 1);
}

#[test]
fn test_WB_STATUS_164_the_long_form_is_as_before_whichever_plan_is_read_first() {
    let folder = streamed_plans();
    let (all, status) = unheld(&folder.path, &["status"]);
    // The change column is as wide as the widest change, 3's.
    assert!(all.contains("#30303"), "{}", all);
    for held in ["plan-1-work", "plan-2-work", "plan-3-work"] {
        let mut run = Streamed::start(&folder.path, &["status"], &[held]);
        // The other two plans are read before the held one.
        for other in ["plan-1-work", "plan-2-work", "plan-3-work"]
            .iter()
            .filter(|other| **other != held)
        {
            wait_until_ended(&folder.path, other);
        }
        let (got, code) = run.finish();
        assert_eq!(got, all, "with {} held", held);
        assert_eq!(code, status);
    }
}

// ---- wb status is quick over many branches and many signed records (#681) ----

/// `count` branches of `origin`, `plan-<n>-work` for each `n` from `first` on, each one commit off the default branch's
/// tip with one file of its own, and each merged into the default branch as one commit of the same change, as the
/// branches of pull requests squashed on GitHub and never deleted. They are made in one `git fast-import`, so that two
/// hundred take no longer than a few, and the checkout is moved to the new tip.
fn squashed_in_one_import(folder: &Path, first: u32, count: u32) {
    let default = default_branch(folder);
    let base = git_text(folder, &["rev-parse", "HEAD"]).trim().to_string();
    let data = |text: &str| format!("data {}\n{}\n", text.len(), text);
    let who = "committer Ada Lovelace <ada@example.org> 1700000000 +0000\n";
    let mut stream = String::new();
    let mut tip = base.clone();
    for issue in first..first + count {
        let file = format!("done-{}.txt", issue);
        let work = data(&format!("work of {}\n", issue));
        stream.push_str(&format!(
            "commit refs/remotes/origin/plan-{}-work\n{}{}from {}\nM 100644 inline {}\n{}",
            issue,
            who,
            data("Work"),
            base,
            file,
            work
        ));
        stream.push_str(&format!(
            "commit refs/heads/{}\nmark :{}\n{}{}from {}\nM 100644 inline {}\n{}",
            default,
            issue,
            who,
            data(&format!("Issue {0} (#{0})", issue)),
            tip,
            file,
            work
        ));
        tip = format!(":{}", issue);
    }
    let run = git_with(folder, &["fast-import", "--quiet"], &[], stream.as_bytes());
    assert!(run.status.success(), "git fast-import: {}", text(&run.stderr));
    git(folder, &["reset", "-q", "--hard"]);
}

#[test]
fn test_WB_STATUS_342_the_git_processes_of_one_status_do_not_grow_with_the_branches_that_are_done() {
    let counted = |count: u32| {
        let folder = set_up();
        squashed_in_one_import(&folder.path, 100, count);
        let (out, status, calls) = status_counted(&folder.path);
        assert_eq!(status, Some(0), "{}", out);
        // Every branch is done: nothing is listed.
        assert!(!out.contains("plan-"), "{} branches: {}", count, out);
        calls
    };
    let few = counted(20);
    let many = counted(200);
    // 180 branches more, all done, ask git for nothing more than a few commands that read them all together.
    assert!(
        many.len() <= few.len() + 3,
        "200 branches done took {} git processes, against {} for 20: it grows with the branches",
        many.len(),
        few.len()
    );
}

#[test]
fn test_WB_STATUS_343_a_plan_whose_branch_is_done_has_no_issue_comments_run_for_it() {
    let folder = set_up_with(
        "issue_comments: \"mkdir -p .calls && echo {issue} >> .calls/issue_comments && cat .tracker/{issue}.comments\"
",
    );
    // Neither has a stamp on its ref, so each would be read from the tracker. 41 is squashed into the default branch
    // with its branches kept, so it is done; 42 is still in the flow.
    for issue in ["41", "42"] {
        comments(&folder.path, issue, &[]);
        branch(&folder.path, issue, true);
    }
    squash(&folder.path, "41");

    let (out, status) = stdout(&folder.path, &["status"]);

    assert_eq!(status, Some(0));
    assert_eq!(
        out,
        "Plans in the flow:\n\t42  plan-42-work  accepted, next: tester round 1 (wb start tester 42)\n"
    );
    assert_eq!(calls(&folder.path, "issue_comments"), ["42"]);
}

/// A folder with an `ssh-keygen` that writes a line to `checks` in the folder for each `-Y find-principals` and
/// `-Y verify` it is run for: the operation, the name of its list of keys (`-f`), and the SHA-256 of the signature
/// (`-s`), then runs the `ssh-keygen` of `PATH`; and the `PATH` that finds it first. The folder is held until the test
/// ends. `wb` runs `ssh-keygen` by `PATH`, as the stand-in for signing does, so the stand-in breaks no rule of trust: it
/// changes no answer, and the keys are the test's own.
fn counting_ssh_keygen() -> (Folder, String) {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var("PATH").unwrap_or_default();
    let real = path
        .split(':')
        .map(|dir| Path::new(dir).join("ssh-keygen"))
        .find(|program| program.is_file())
        .expect("no ssh-keygen on PATH");
    let folder = folder_named("counting-ssh-keygen");
    let script = folder.path.join("ssh-keygen");
    fs::write(
        &script,
        format!(
            "#!/bin/sh
if [ \"$1\" = -Y ]; then
  list=; signature=; previous=
  for word in \"$@\"; do
    [ \"$previous\" = -f ] && list=${{word##*/}}
    [ \"$previous\" = -s ] && signature=$(sha256sum < \"$word\" | cut -d' ' -f1)
    previous=$word
  done
  printf '%s %s %s\\n' \"$2\" \"$list\" \"$signature\" >> '{}'
fi
exec '{}' \"$@\"
",
            folder.path.join("checks").display(),
            real.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", folder.path.display(), path);
    (folder, path)
}

#[test]
fn test_WB_STATUS_344_one_status_checks_each_signature_once_with_each_list_of_keys() {
    let folder = at_every_step();
    let (counter, path) = counting_ssh_keygen();
    let home = folder_named("home");
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("status")
        .current_dir(&folder.path)
        .env_clear()
        .envs(env())
        .env("PATH", path)
        .env("HOME", &home.path)
        .env("XDG_CONFIG_HOME", home.path.join(".config"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let checks: Vec<String> = fs::read_to_string(counter.path.join("checks"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    let verified = checks.iter().filter(|line| line.starts_with("verify ")).count();
    assert!(verified > 0, "no signature was verified: {:?}", checks);
    let mut once = checks.clone();
    once.sort();
    once.dedup();
    let signatures = {
        let mut all: Vec<&str> = checks.iter().filter_map(|line| line.rsplit(' ').next()).collect();
        all.sort_unstable();
        all.dedup();
        all.len()
    };
    assert_eq!(
        checks.len(),
        once.len(),
        "{} runs of ssh-keygen -Y for {} signatures ({} -Y verify), where each signature is checked once with each list of keys",
        checks.len(),
        signatures,
        verified
    );
}

// ---- #639: `wb status` names the next step by the order of the roles, with the round `wb start` gives, and states the
// facts beside it ----
//
// WB-STATUS-354: the file `review_findings_open.json`, the case of #303. WB-STATUS-355: for each plan of the example
// files of `wb status`, the role `waits_for` names is one that `wb start <role> <plan> -n` would start.

/// The roles that `wb start` starts. Any other word `waits_for` names (`person`), or null, names no role to start.
const STARTED_ROLES: [&str; 5] = ["planner", "tester", "coder", "reviewer", "fixer"];

/// The patterns a start needs besides those of the stand-in tracker, each read from `.tracker/`: the text of a plan and
/// of a change, the change of a branch (none where its file is not there), and the comments of a change.
const START_PATTERNS: &str = "issue_text: \"cat .tracker/{issue}.text\"
change_of_branch: \"cat .tracker/{branch}.change 2>/dev/null || true\"
change_text: \"cat .tracker/change-{change}.text\"
change_comment_bodies: \"cat .tracker/change-{change}.bodies\"
";

/// A repository set up as `set_up_on_main` does, with `START_PATTERNS` besides, Ada's key with the role `answer` too,
/// and the files of the stand-in tracker ignored by git, so that a start sees no local change.
fn set_up_to_start() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(format!("{}{}", PATTERNS, START_PATTERNS).as_bytes())
        .unwrap();
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    git(&folder.path, &["branch", "-m", "main"]);
    signing_as(&folder.path, "accept,start,answer");
    put(&folder.path, ".git/info/exclude", ".tracker/\n.gitignore\n");
    folder
}

/// The change of the branch of `plan`, 178, as `change_of_branch` prints it, with the comments `bodies` on it, each
/// ended by a NUL as `change_comment_bodies` prints them.
fn change_with(folder: &Path, plan: &str, bodies: &[&str]) {
    put(folder, &format!(".tracker/plan-{}-work.change", plan), "178\n");
    let all: String = bodies.iter().map(|body| format!("{}\0", body)).collect();
    put(folder, ".tracker/change-178.bodies", &all);
}

/// The comment of the reviewer's round 1 of #303 on the change: two `must` findings and a note.
const REVIEW_1: &str = "[reviewer] 303 round 1 f1 f2 f3
1. must The comparison reads the working tree, not git.
2. must No test covers a tag.
3. note A shorter name would read better.
";

/// The case of #303: the coder's round 1, the reviewer's round 1, which left two `must` findings on the change and asked
/// q1, its needs_person, and a person's answer to q1. No fixer's round has come after the review.
fn reviewed_with_findings_open(folder: &Path) {
    open(folder, &["303"]);
    comments(folder, "303", &["[stamp] coder round 1", "[stamp] reviewer round 1"]);
    stamps_on_ref(
        folder,
        "303",
        &[
            "[questions] 303.reviewer q1\n\nq1: Is a tag of git a revision?\n",
            "[needs_person] 303.reviewer\n\nTwo findings, and one question for you.\n",
            "[answers] 303.reviewer q1\n\nq1: Yes.\n",
        ],
    );
    branch(folder, "303", true);
    change_with(folder, "303", &[REVIEW_1]);
}

/// The line of `plan` in the long form of `wb status`, and the heading it is under.
fn line_and_heading(folder: &Path, plan: &str) -> (String, String) {
    let (out, _) = stdout(folder, &["status"]);
    let mut heading = String::new();
    for line in out.lines() {
        if !line.starts_with('\t') && !line.starts_with("  ") && line.ends_with(':') {
            heading = line.to_string();
        }
        if line.starts_with(&format!("\t{}  ", plan)) {
            return (heading, line.to_string());
        }
    }
    panic!("{} is not listed: {}", plan, out);
}

/// The role, the reason and the name that `waits_for` of the line of `plan` names, in the JSON form of `wb status` with
/// `args`.
fn waits_for_of(folder: &Path, plan: &str, args: &[&str]) -> (Option<String>, Option<String>, Option<String>) {
    let (out, _, run) = json_of(folder, None, args);
    let lines = json::lines(&out);
    let waits = plan_line(&lines, plan).at("waits_for").clone();
    let field = |name: &str| waits.get(name).and_then(Json::as_str).map(str::to_string);
    assert!(!out.is_empty(), "{}", text(&run.stderr));
    (field("role"), field("reason"), field("name"))
}

#[test]
fn test_WB_STATUS_350_after_a_review_with_findings_open_and_an_answered_question_next_names_the_fixer_not_reviewer_round_2(
) {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);
    // The round ended: its stamp has its end, as a round leaves it, or `wb start` refuses the plan (#718).
    end_of_last_stamp(&folder.path, "303");

    // #722 (WB-STATUS-394): the long form puts the plan under the heading for a person, with the reviewer's round that
    // asked; no next round, and never the reviewer's round 2 (#303).
    let (heading, line) = line_and_heading(&folder.path, "303");
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("reviewed"), "{}", line);
    assert!(
        line.contains("needs a person (reviewer round 1: wb status 303)"),
        "{}",
        line
    );
    assert!(!line.contains("next:"), "{}", line);
    assert!(!line.contains("reviewer round 2"), "{}", line);
    assert!(!line.contains("wb start reviewer"), "{}", line);
    // The short forms: the stage, and the letter of a needs_person.
    for flag in ["-s", "--porcelain"] {
        let (out, _) = stdout(&folder.path, &["status", flag]);
        assert_eq!(out, "RN 303 plan-303-work\n", "{}", flag);
    }
    // The plan itself (WB-STATUS-395): it waits for a person, and the command to go on names the fixer's round, as the
    // order of the roles gives after a review.
    let (plan, status) = stdout(&folder.path, &["status", "303"]);
    assert_eq!(status, Some(0), "{}", plan);
    assert!(
        plan.contains("waits for: person (Two findings, and one question for you.)\n"),
        "{}",
        plan
    );
    assert!(
        plan.contains("(use \"wb start fixer 303\" to go on once a person has acted)"),
        "{}",
        plan
    );
    assert!(!plan.contains("next:"), "{}", plan);
    assert!(!plan.contains("reviewer round 2"), "{}", plan);
    // The JSON form, in the list and for the plan (WB-STATUS-396): `waits_for` names a person, for the needs_person.
    for args in [&[][..], &["303"][..]] {
        assert_eq!(
            waits_for_of(&folder.path, "303", args),
            (Some("person".to_string()), Some("needs_person".to_string()), None),
            "{:?}",
            args
        );
    }
    // `wb start` would start the fixer the hint names.
    let (code, said) = dry_start(&folder.path, "fixer", "303");
    assert_eq!(code, Some(0), "{}", said);
}

#[test]
fn test_WB_STATUS_350_after_a_tester_s_needs_person_with_no_question_next_names_the_coder_not_tester_round_3() {
    // #663, plan `crc` of the trial: the tester asked q1, a person answered it, the tester's round 2 corrected its own
    // test on the answer and ended with a needs_person that asked no question.
    let folder = set_up_to_start();
    open(&folder.path, &["663"]);
    comments(&folder.path, "663", &["[stamp] tester round 1"]);
    stamps_on_ref(
        &folder.path,
        "663",
        &[
            "[questions] 663.tester q1\n\nq1: Which polynomial?\n",
            "[answers] 663.tester q1\n\nq1: 0x1021.\n",
            "[stamp] tester round 2",
            "[needs_person] 663.tester\n\nThe test is corrected on the answer.\n",
        ],
    );
    // The round ended: its stamp has its end, as a round leaves it, or `wb start` refuses the plan (#718).
    end_of_last_stamp(&folder.path, "663");
    branch(&folder.path, "663", true);

    // #722 (WB-STATUS-394, 395, 396): the plan waits for a person; the command to go on names the coder's round 1,
    // never the tester's round 3.
    let (heading, line) = line_and_heading(&folder.path, "663");
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(
        line.contains("needs a person (tester round 2: wb status 663)"),
        "{}",
        line
    );
    assert!(!line.contains("next:"), "{}", line);
    assert!(!line.contains("tester round 3"), "{}", line);
    let (plan, _) = stdout(&folder.path, &["status", "663"]);
    assert!(
        plan.contains("(use \"wb start coder 663\" to go on once a person has acted)"),
        "{}",
        plan
    );
    assert!(!plan.contains("next:"), "{}", plan);
    assert!(!plan.contains("tester round 3"), "{}", plan);
    assert!(!plan.contains("wb start tester 663"), "{}", plan);
    assert_eq!(
        waits_for_of(&folder.path, "663", &[]),
        (Some("person".to_string()), Some("needs_person".to_string()), None)
    );
    let (code, said) = dry_start(&folder.path, "coder", "663");
    assert_eq!(code, Some(0), "{}", said);
}

#[test]
fn test_WB_STATUS_350_after_a_reviewer_s_needs_person_with_no_question_next_does_not_name_reviewer_round_2() {
    // #663: a reviewer that ended with a needs_person and asked no question.
    let folder = set_up_to_start();
    open(&folder.path, &["664"]);
    comments(
        &folder.path,
        "664",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
    );
    stamps_on_ref(
        &folder.path,
        "664",
        &["[needs_person] 664.reviewer\n\nThe findings are on the change.\n"],
    );
    // The round ended: its stamp has its end, as a round leaves it, or `wb start` refuses the plan (#718).
    end_of_last_stamp(&folder.path, "664");
    branch(&folder.path, "664", true);
    change_with(&folder.path, "664", &[]);

    // #722 (WB-STATUS-394, 395, 396): the plan waits for a person; the command to go on names the fixer's round 1,
    // never the reviewer's round 2.
    let (heading, line) = line_and_heading(&folder.path, "664");
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(
        line.contains("needs a person (reviewer round 1: wb status 664)"),
        "{}",
        line
    );
    assert!(!line.contains("next:"), "{}", line);
    assert!(!line.contains("reviewer round 2"), "{}", line);
    let (plan, _) = stdout(&folder.path, &["status", "664"]);
    assert!(!plan.contains("reviewer round 2"), "{}", plan);
    assert!(
        plan.contains("(use \"wb start fixer 664\" to go on once a person has acted)"),
        "{}",
        plan
    );
    assert!(!plan.contains("wb start reviewer 664"), "{}", plan);
    assert_eq!(
        waits_for_of(&folder.path, "664", &[]),
        (Some("person".to_string()), Some("needs_person".to_string()), None)
    );
    let (code, said) = dry_start(&folder.path, "fixer", "664");
    assert_eq!(code, Some(0), "{}", said);
}

#[test]
fn test_WB_STATUS_350_after_a_fixer_s_needs_person_on_the_last_round_of_review_a_person_looks() {
    // After the fix of round 2, the last that `review_rounds` of the rule table allows, the rule gives a person: the plan
    // waits for a person, and names no round of the fixer that asked.
    let folder = set_up_to_start();
    open(&folder.path, &["665"]);
    comments(
        &folder.path,
        "665",
        &[
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
            "[stamp] fixer round 2",
        ],
    );
    stamps_on_ref(
        &folder.path,
        "665",
        &["[needs_person] 665.fixer\n\nEach finding is answered.\n"],
    );
    branch(&folder.path, "665", true);

    let (heading, line) = line_and_heading(&folder.path, "665");
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(
        line.contains("needs a person (fixer round 2: wb status 665)"),
        "{}",
        line
    );
    assert!(!line.contains("next:"), "{}", line);
    let (short, _) = stdout(&folder.path, &["status", "-s"]);
    assert_eq!(short, "FN 665 plan-665-work\n");
    assert_eq!(
        waits_for_of(&folder.path, "665", &[]),
        (Some("person".to_string()), Some("needs_person".to_string()), None)
    );
}

#[test]
fn test_WB_STATUS_350_after_a_coder_round_that_brought_nothing_back_next_names_the_coder_again() {
    // The coder's round 1 brought nothing back (WB-STATUS-79) and ended with a needs_person that asked no question: the
    // stage is still `tested`, so the order of the roles gives the coder again, round 2, which `wb start` would start.
    let folder = set_up_to_start();
    let state = common::folder();
    open(&folder.path, &["666"]);
    comments(
        &folder.path,
        "666",
        &["[stamp] tester round 1", "[stamp] coder round 1"],
    );
    stamps_on_ref(
        &folder.path,
        "666",
        &["[needs_person] 666.coder\n\nThe part it needs is not there.\n"],
    );
    // The round ended: its stamp has its end, as a round leaves it, or `wb start` refuses the plan (#718).
    end_of_last_stamp(&folder.path, "666");
    branch(&folder.path, "666", true);
    session(&state.path, "tester", "666", 1, ENDED, Some(TAKEN));
    session(&state.path, "coder", "666", 1, ENDED, Some(NOTHING));

    // #722 (WB-STATUS-394, 395): the plan waits for a person, and the command to go on names the coder again.
    let (out, status) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(status, Some(0), "{}", out);
    // The round that brought nothing back does not count for the stage (WB-STATUS-79), but it is the round that asked:
    // the line names it (WB-STATUS-394).
    assert_eq!(
        out,
        "Plans waiting for you:\n\t666  plan-666-work  tested, needs a person (coder round 1: wb status 666)\n"
    );
    assert!(!out.contains("next:"), "{}", out);
    let (plan, status) = status_in(&folder.path, &state.path, &["666"]);
    assert_eq!(status, Some(0), "{}", plan);
    assert!(
        plan.contains("(use \"wb start coder 666\" to go on once a person has acted)"),
        "{}",
        plan
    );
    assert!(!plan.contains("next:"), "{}", plan);
    let (code, said) = dry_start(&folder.path, "coder", "666");
    assert_eq!(code, Some(0), "{}", said);
}

// ---- #722: a needs_person with no question open is a person's move; the text form names the next step ----

#[test]
fn test_WB_STATUS_395_after_a_tester_round_that_brought_nothing_back_the_command_to_go_on_names_the_tester_again() {
    // The tester's round 1 brought nothing back (WB-STATUS-79) and ended with a needs_person that asked no question: the
    // stage has not moved, so the order of the roles gives the tester again, round 2, which `wb start` would start.
    let folder = set_up_to_start();
    let state = common::folder();
    open(&folder.path, &["667"]);
    comments(&folder.path, "667", &["[stamp] tester round 1"]);
    stamps_on_ref(
        &folder.path,
        "667",
        &["[needs_person] 667.tester\n\nThe view holds no Cargo.toml.\n"],
    );
    // The round ended: its stamp has its end, as a round leaves it, or `wb start` refuses the plan (#718).
    end_of_last_stamp(&folder.path, "667");
    branch(&folder.path, "667", true);
    session(&state.path, "tester", "667", 1, ENDED, Some(NOTHING));

    let (out, status) = status_in(&folder.path, &state.path, &[]);
    assert_eq!(status, Some(0), "{}", out);
    assert!(out.starts_with("Plans waiting for you:\n"), "{}", out);
    assert!(!out.contains("next:"), "{}", out);
    let (plan, status) = status_in(&folder.path, &state.path, &["667"]);
    assert_eq!(status, Some(0), "{}", plan);
    assert!(
        plan.contains("\nwaits for: person (The view holds no Cargo.toml.)\n"),
        "{}",
        plan
    );
    assert!(
        plan.contains("(use \"wb start tester 667\" to go on once a person has acted)"),
        "{}",
        plan
    );
    assert!(!plan.contains("wb start coder 667"), "{}", plan);
    // The JSON form names the round that asked, though it brought nothing back, in the list and for the plan.
    for args in [&[][..], &["667"][..]] {
        let (json, status, _) = json_of(&folder.path, Some(&state.path), args);
        assert_eq!(status, Some(0), "{:?}: {}", args, json);
        assert!(
            json.contains("\"needs_person\":{\"role\":\"tester\",\"round\":1}"),
            "{:?}: {}",
            args,
            json
        );
    }
    let (code, said) = dry_start(&folder.path, "tester", "667");
    assert_eq!(code, Some(0), "{}", said);
}

/// The move, the person's move and `waits_for` of the line of `plan` in the JSON form of `wb status` with `args`.
fn moves_of(folder: &Path, plan: &str, args: &[&str]) -> (Json, Json, Json) {
    let (out, _, _) = json_of(folder, None, args);
    let lines = json::lines(&out);
    let line = plan_line(&lines, plan);
    (
        line.at("move").clone(),
        line.at("person_move").clone(),
        line.at("waits_for").clone(),
    )
}

#[test]
fn test_WB_STATUS_397_a_coder_s_needs_person_with_no_question_open_is_the_file_needs_person_no_question_a_person_s_move(
) {
    let folder = set_up_on_main();
    open(&folder.path, &["54"]);
    comments(&folder.path, "54", &["[stamp] coder round 1"]);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[needs_person] 54.coder\n\nThe CRC part is not there.\n"],
    );
    branch(&folder.path, "54", true);
    let (moved, person, waits) = moves_of(&folder.path, "54", &[]);
    assert_eq!(moved.as_str(), Some("person"));
    assert_eq!(person.as_str(), Some("needs_person"));
    assert_eq!(waits.get("role").and_then(Json::as_str), Some("person"));
    assert_eq!(waits.get("reason").and_then(Json::as_str), Some("needs_person"));
    golden_status(&folder, "needs_person_no_question", &[]);
}

#[test]
fn test_WB_STATUS_397_the_case_of_303_is_the_file_review_findings_open_a_person_s_move() {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);
    let (moved, person, waits) = moves_of(&folder.path, "303", &["303"]);
    assert_eq!(moved.as_str(), Some("person"));
    assert_eq!(person.as_str(), Some("needs_person"));
    assert_eq!(waits.get("role").and_then(Json::as_str), Some("person"));
    assert_eq!(waits.get("reason").and_then(Json::as_str), Some("needs_person"));
    golden_status_of(&folder, "303", "review_findings_open");
}

/// Plan 371 accepted, with the rounds `stamps` and no needs_person, as `371-tests-held` after tester round 4.
fn moved_on(folder: &Path, stamps: &[&str]) {
    open(folder, &["371"]);
    comments(folder, "371", stamps);
    branch(folder, "371", true);
}

/// Plan 371 with the rounds `stamps` and no needs_person: where the JSON form gives `move` `agent` and names `role`, the
/// plan's line and `wb status 371` say `next: <role> round <round> (wb start <role> 371)`, and `wb start` would start it.
fn next_is_named(stamps: &[&str], stage: &str, role: &str, round: u32) {
    let folder = set_up_to_start();
    moved_on(&folder.path, stamps);
    // The round ended: its stamp has its end, as a round leaves it, or `wb start` refuses the plan (#718).
    end_of_last_stamp(&folder.path, "371");
    // What the JSON form gives, the case of this row.
    let (moved, person, waits) = moves_of(&folder.path, "371", &[]);
    assert_eq!(moved.as_str(), Some("agent"), "{}", stage);
    assert!(person.is_null(), "{}", stage);
    assert_eq!(waits.get("role").and_then(Json::as_str), Some(role), "{}", stage);

    let words = format!("next: {} round {} (wb start {} 371)", role, round, role);
    let (heading, line) = line_and_heading(&folder.path, "371");
    assert_eq!(heading, "Plans in the flow:", "{}: {}", stage, line);
    assert_eq!(line, format!("\t371  plan-371-work  {}, {}", stage, words), "{}", stage);
    let (plan, status) = stdout(&folder.path, &["status", "371"]);
    assert_eq!(status, Some(0), "{}", plan);
    assert!(plan.contains(&words), "{}: {}", stage, plan);
    let (code, said) = dry_start(&folder.path, role, "371");
    assert_eq!(code, Some(0), "{}: {}", stage, said);
}

#[test]
fn test_WB_STATUS_399_after_tester_round_4_with_no_needs_person_the_line_and_the_plan_name_the_coder_s_round() {
    // Tester round 4 of `371-tests-held` ended with no needs_person: the JSON form names the coder; so does the text.
    next_is_named(
        &[
            "[stamp] tester round 1",
            "[stamp] tester round 2",
            "[stamp] tester round 3",
            "[stamp] tester round 4",
        ],
        "tested",
        "coder",
        1,
    );
}

#[test]
fn test_WB_STATUS_399_after_the_build_the_line_and_the_plan_name_the_reviewer_s_round() {
    next_is_named(
        &["[stamp] tester round 1", "[stamp] coder round 1"],
        "built",
        "reviewer",
        1,
    );
}

#[test]
fn test_WB_STATUS_399_after_the_acceptance_the_line_and_the_plan_name_the_tester_s_round() {
    next_is_named(&[], "accepted", "tester", 1);
}

#[test]
fn test_WB_STATUS_399_while_a_session_of_the_plan_runs_no_next_step_is_named() {
    let folder = set_up_to_start();
    moved_on(&folder.path, &["[stamp] tester round 1"]);
    let state = common::folder();
    let _running = running_session(&state.path, "coder", "371", 1);

    let out = status_with_state(&folder.path, &state.path, &[]);
    let (heading, line) = heading_and_line(&out, "371");
    assert_eq!(heading, "Plans in the flow:", "{}", out);
    assert!(!line.contains("next:"), "{}", line);
    let plan = status_with_state(&folder.path, &state.path, &["371"]);
    assert!(!plan.contains("next:"), "{}", plan);
}

#[test]
fn test_WB_STATUS_351_the_plan_states_the_findings_open_of_the_newest_review_and_that_no_fixer_round_came_after_it() {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);

    let (out, status) = stdout(&folder.path, &["status", "303"]);

    assert_eq!(status, Some(0), "{}", out);
    // The two `must` findings are open; the note is not counted.
    assert!(
        out.contains("\nreview round 1: 2 findings open, no fixer round after it\n"),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_351_the_newest_review_is_counted_with_its_open_findings_and_one_is_said_as_one() {
    // Round 1 left two findings, the fixer answered them, and round 2 left one `open` and a note: the newest round is said.
    let folder = set_up_to_start();
    open(&folder.path, &["303"]);
    comments(
        &folder.path,
        "303",
        &[
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    branch(&folder.path, "303", true);
    let review_2 = "[reviewer] 303 round 2 f1 f2\n1. open The tag is still read from the working tree.\n2. note The test reads well.\n";
    change_with(&folder.path, "303", &[REVIEW_1, review_2]);

    let (out, _) = stdout(&folder.path, &["status", "303"]);

    assert!(
        out.contains("\nreview round 2: 1 finding open, no fixer round after it\n"),
        "{}",
        out
    );
    assert!(!out.contains("review round 1:"), "{}", out);
}

#[test]
fn test_WB_STATUS_351_after_the_fixer_s_round_the_plan_states_it_came_after_the_review() {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);
    stamps_on_ref(&folder.path, "303", &["[stamp] fixer round 1"]);

    let (out, _) = stdout(&folder.path, &["status", "303"]);

    let line = out
        .lines()
        .find(|line| line.starts_with("review round 1: "))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.ends_with(", fixer round 1 after it"), "{}", line);
    assert!(!out.contains("no fixer round after it"), "{}", out);
}

/// Makes `change_comment_bodies` of a repository of `set_up_to_start` count its runs in `.tracker/bodies-runs`.
fn counting_bodies(folder: &Path) {
    let path = config(folder);
    let was = read(&path);
    let line = "change_comment_bodies: \"cat .tracker/change-{change}.bodies\"";
    assert!(was.contains(line), "{}", was);
    let now = was.replace(
        line,
        "change_comment_bodies: \"echo x >> .tracker/bodies-runs; cat .tracker/change-{change}.bodies\"",
    );
    fs::write(&path, now).unwrap();
    git(folder, &["add", "--", ".watchbill"]);
    git(
        folder,
        &["commit", "-q", "-m", "Count the runs of change_comment_bodies"],
    );
}

/// How many times `change_comment_bodies` ran since it was last asked, as `counting_bodies` counts them.
fn bodies_runs(folder: &Path) -> usize {
    let path = folder.join(".tracker/bodies-runs");
    let runs = fs::read_to_string(&path).map_or(0, |text| text.lines().count());
    let _ = fs::remove_file(&path);
    runs
}

#[test]
fn test_WB_STATUS_351_the_short_and_porcelain_forms_of_one_plan_run_no_change_comment_bodies() {
    // The short and porcelain forms print no line of review, and ask the tracker nothing for one: only the long form and
    // the JSON form of one plan read the findings.
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);
    counting_bodies(&folder.path);

    for (args, runs) in [
        (&["status", "-s", "303"][..], 0),
        (&["status", "--porcelain", "303"][..], 0),
        (&["status", "303"][..], 1),
        (&["status", "--format", "json", "303"][..], 1),
    ] {
        let (out, status) = stdout(&folder.path, args);
        assert_eq!(status, Some(0), "{:?}: {}", args, out);
        assert_eq!(bodies_runs(&folder.path), runs, "{:?}", args);
    }
}

#[test]
fn test_WB_STATUS_351_where_change_comment_bodies_fails_the_count_is_left_out_with_one_line_that_says_so() {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);
    let with_count = wb(&folder.path, &["status", "303"], "");
    let json_with_count = wb(&folder.path, &["status", "--format", "json", "303"], "");
    // The comments of the change cannot be read: `change_comment_bodies` fails.
    fs::remove_file(folder.path.join(".tracker/change-178.bodies")).unwrap();

    let run = wb(&folder.path, &["status", "303"], "");
    let (out, said) = (text(&run.stdout), text(&run.stderr));
    // The rest of the plan's status, and the line of review with no count. Since #722 (WB-STATUS-394, 395) the plan
    // waits for a person, and the command to go on names the fixer, in place of `next: fixer round 1`.
    assert!(
        out.contains("(use \"wb start fixer 303\" to go on once a person has acted)"),
        "{}",
        out
    );
    assert!(
        out.contains("waits for: person (Two findings, and one question for you.)\n"),
        "{}",
        out
    );
    assert!(!out.contains("next:"), "{}", out);
    assert!(out.contains("\nreview round 1: no fixer round after it\n"), "{}", out);
    // One line says so, and the exit status is the one it would have with the count (as WB-STATUS-156).
    let lines: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("wb status: the findings of plan 303 were not read"))
        .collect();
    assert_eq!(lines.len(), 1, "{}", said);
    assert!(lines[0].contains("are left out"), "{}", said);
    assert_eq!(code(&run), code(&with_count), "{}", said);

    // The JSON form: `findings_open` is null, and the same line is said.
    let (json, _, run) = json_of(&folder.path, None, &["303"]);
    let review = plan_line(&json::lines(&json), "303").at("review").clone();
    assert!(review.at("findings_open").is_null(), "{}", json);
    let said = text(&run.stderr);
    assert!(
        said.contains("wb status: the findings of plan 303 were not read, and are left out: "),
        "{}",
        said
    );
    assert_eq!(code(&run), code(&json_with_count), "{}", said);
}

#[test]
fn test_WB_STATUS_351_a_plan_with_no_review_has_no_line_of_review() {
    let folder = set_up_to_start();
    open(&folder.path, &["183"]);
    comments(
        &folder.path,
        "183",
        &["[stamp] tester round 1", "[stamp] coder round 1"],
    );
    branch(&folder.path, "183", true);
    change_with(&folder.path, "183", &[]);

    let (out, status) = stdout(&folder.path, &["status", "183"]);

    assert_eq!(status, Some(0), "{}", out);
    assert!(!out.contains("review round"), "{}", out);
    assert!(!out.contains("questions answered"), "{}", out);
}

#[test]
fn test_WB_STATUS_352_the_plan_names_each_question_open_or_answered() {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);

    let (out, _) = stdout(&folder.path, &["status", "303"]);
    assert!(out.contains("\nquestions answered: 303.reviewer.q1\n"), "{}", out);
    assert!(!out.contains("questions open:"), "{}", out);

    // A question asked after it is open, and the answered one is still named, each in the order it was asked.
    stamps_on_ref(
        &folder.path,
        "303",
        &["[questions] 303.reviewer q2 q3\n\nq2: A tag or a branch?\nq3: Annotated only?\n"],
    );
    let (out, _) = stdout(&folder.path, &["status", "303"]);
    assert!(
        out.contains("\nquestions open: 303.reviewer.q2, 303.reviewer.q3\n"),
        "{}",
        out
    );
    assert!(out.contains("\nquestions answered: 303.reviewer.q1\n"), "{}", out);
}

#[test]
fn test_WB_STATUS_353_each_plan_line_holds_its_answered_questions_and_its_newest_review_as_fields_of_format_1() {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);
    open(&folder.path, &["183"]);
    comments(&folder.path, "183", &["[stamp] tester round 1"]);
    branch(&folder.path, "183", true);

    // The list: the findings are not read for it, and the rest is known from the plan's ref.
    let (out, _, _) = json_of(&folder.path, None, &[]);
    let lines = json::lines(&out);
    let line = plan_line(&lines, "303");
    assert_eq!(line.at("format").as_u64(), Some(1), "{}", out);
    let answered: Vec<&str> = line
        .at("answered")
        .as_array()
        .unwrap_or_else(|| panic!("no answered in {}", out))
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(answered, ["303.reviewer.q1"], "{}", out);
    let review = line.at("review");
    assert_eq!(review.keys(), ["round", "findings_open", "fixer_after"], "{}", out);
    assert_eq!(review.at("round").as_u64(), Some(1), "{}", out);
    assert!(review.at("findings_open").is_null(), "{}", out);
    assert_eq!(review.at("fixer_after").as_bool(), Some(false), "{}", out);
    // Every field the line held before is still there.
    for field in PLAN_FIELDS {
        assert!(line.get(field).is_some(), "{} missing in {}", field, out);
    }
    // A plan with no review and no answered question: null and an empty list.
    let other = plan_line(&lines, "183");
    assert!(other.at("review").is_null(), "{}", out);
    assert_eq!(other.at("answered").as_array().map(Vec::len), Some(0), "{}", out);

    // One plan: its findings are read from its change.
    let (out, _, _) = json_of(&folder.path, None, &["303"]);
    let lines = json::lines(&out);
    let review = plan_line(&lines, "303").at("review");
    assert_eq!(review.at("findings_open").as_u64(), Some(2), "{}", out);
    assert_eq!(review.at("fixer_after").as_bool(), Some(false), "{}", out);

    // After the fixer's round 1.
    stamps_on_ref(&folder.path, "303", &["[stamp] fixer round 1"]);
    let (out, _, _) = json_of(&folder.path, None, &[]);
    let lines = json::lines(&out);
    let review = plan_line(&lines, "303").at("review");
    assert_eq!(review.at("round").as_u64(), Some(1), "{}", out);
    assert_eq!(review.at("fixer_after").as_bool(), Some(true), "{}", out);
}

#[test]
fn test_WB_STATUS_354_the_case_of_303_is_the_file_review_findings_open() {
    let folder = set_up_to_start();
    reviewed_with_findings_open(&folder.path);
    golden_status_of(&folder, "303", "review_findings_open");
}

/// The cases of `tests/golden/status/` made again for WB-STATUS-355, each on a repository of `set_up_to_start`, with the
/// plan of each line and the arguments of `wb status`. The case `running` is made with no session running: what
/// `waits_for` names does not follow the sessions of a machine.
fn golden_case(case: &str) -> (Folder, Vec<String>, Vec<&'static str>) {
    let folder = set_up_to_start();
    let path = folder.path.clone();
    let (plans, args): (Vec<&str>, Vec<&str>) = match case {
        "named_by_its_job" => {
            let plan = plan_with_no_name(&path, "Brake on a command.");
            return (folder, vec![plan], vec![]);
        }
        "no_file" => {
            let plan = two_jobs_no_file(&path);
            return (folder, vec![plan], vec![]);
        }
        "stale" => {
            let plan = two_jobs_stale(&path);
            return (folder, vec![plan], vec![]);
        }
        "named" => {
            let plan = ring_clear_tested(&path);
            return (folder, vec![plan], vec![]);
        }
        "in_the_flow" => {
            open(&path, &["183"]);
            comments(&path, "183", &["[stamp] tester round 1"]);
            branch(&path, "183", true);
            (vec!["183"], vec![])
        }
        "session_ends" => {
            open(&path, &["183"]);
            rounds_ended(
                &path,
                "183",
                "tester",
                &[
                    Some("failed"),
                    Some("cancelled"),
                    Some("interrupted"),
                    None,
                    Some("completed"),
                ],
            );
            branch(&path, "183", true);
            (vec!["183"], vec![])
        }
        "running" => {
            open(&path, &["3"]);
            comments(&path, "3", &["[stamp] tester round 1", "[stamp] coder round 1"]);
            branch(&path, "3", true);
            // The reviewer it waits for reads the plan's change.
            change_with(&path, "3", &[]);
            (vec!["3"], vec![])
        }
        "session_done_waiting" => {
            open(&path, &["3"]);
            comments(&path, "3", &["[stamp] planner round 1"]);
            branch(&path, "3", false);
            (vec!["3"], vec![])
        }
        "needs_person_no_question" => {
            open(&path, &["54"]);
            comments(&path, "54", &["[stamp] coder round 1"]);
            stamps_on_ref(
                &path,
                "54",
                &["[needs_person] 54.coder\n\nThe CRC part is not there.\n"],
            );
            branch(&path, "54", true);
            // The reviewer it waits for reads the plan's change.
            change_with(&path, "54", &[]);
            (vec!["54"], vec![])
        }
        "needs_a_person" => {
            open(&path, &["54"]);
            comments(&path, "54", &["[stamp] coder round 1"]);
            stamps_on_ref(
                &path,
                "54",
                &[
                    "[questions] 54.coder q1\n\nq1: Which one?\n",
                    "[needs_person] 54.coder\n\nThe CRC part is not there.\n",
                ],
            );
            branch(&path, "54", true);
            (vec!["54"], vec![])
        }
        "waiting_on_a_person" => {
            open(&path, &["176"]);
            comments(&path, "176", &["[stamp] coder round 1"]);
            stamps_on_ref(&path, "176", &["[questions] 176.coder q1\n\nq1: Which one?\n"]);
            branch(&path, "176", true);
            (vec!["176"], vec![])
        }
        "waits" => {
            open(&path, &["56"]);
            comments(&path, "56", &["[stamp] coder round 1", "[questions] 56.coder q3"]);
            branch(&path, "56", true);
            // The answer comes after the acceptance: an acceptance after it would end the wait (WB-STATUS-441).
            stamps_on_ref(&path, "56", &["[answers] 56.coder q3>person"]);
            (vec!["56"], vec![])
        }
        "plan_to_accept" => {
            open(&path, &["184"]);
            comments(&path, "184", &[]);
            branch(&path, "184", false);
            (vec!["184"], vec![])
        }
        "not_read" => {
            open(&path, &["7"]);
            comments(&path, "7", &[]);
            branch(&path, "7", true);
            unsigned_stamps_on_ref(&path, "7", &["[stamp] coder round 1\ntime: 2000-01-01T00:00:00Z\n"]);
            (vec!["7"], vec![])
        }
        "done" => {
            comments(&path, "9", &["[stamp] coder round 1"]);
            branch(&path, "9", true);
            commit_on(&path, "plan-9-work", "work.txt");
            git(&path, &["merge", "-q", "--no-edit", "plan-9-work"]);
            (vec!["9"], vec!["9"])
        }
        "brought" => {
            done_after_brought(&path);
            (vec!["9"], vec!["9"])
        }
        "no_next_role" => {
            open(&path, &["10"]);
            comments(&path, "10", &[]);
            (vec!["10"], vec!["10"])
        }
        "review_findings_open" => {
            reviewed_with_findings_open(&path);
            (vec!["303"], vec!["303"])
        }
        "answer_amended" => {
            // As `amended` of `tests/thread.rs`, with the plan's branch and its accepted file, which `wb start` of any
            // role asks for: what `waits_for` names does not follow them, as the comparison with the file checks.
            stamps_on_ref(&path, "54", &["[stamp] tester round 1", ASKED_OF_THE_TESTER]);
            for args in [
                &["answer", "54", "tester.q1", "1", "tester.q2", "millimetres"][..],
                &["answer", "54", "--amend", "tester.q2", "centimetres"][..],
            ] {
                let run = wb(&path, args, "");
                assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
            }
            open(&path, &["54"]);
            branch(&path, "54", true);
            (vec!["54"], vec!["54"])
        }
        other => panic!("WB-STATUS-355 does not make the case {}", other),
    };
    (folder, plans.iter().map(|plan| plan.to_string()).collect(), args)
}

/// The two questions of the tester of `answer_amended`, as `tests/thread.rs` asks them, the first with choices that name
/// roles.
const ASKED_OF_THE_TESTER: &str = "[questions] 54.tester q1 q2

q1: Which brake?
<details>

Why it matters: the test differs.

1. (tester) The front brake.
2. (person) Both.

Suggested: 1, because it is first.

</details>

q2: Which unit?
";

/// The cases of `tests/golden/status/` with a line of a plan, each made again by `golden_case`.
const GOLDEN_PLANS: [&str; 19] = [
    "brought",
    "answer_amended",
    "named",
    "named_by_its_job",
    "no_file",
    "stale",
    "in_the_flow",
    "session_ends",
    "running",
    "session_done_waiting",
    "needs_a_person",
    "waiting_on_a_person",
    "waits",
    "plan_to_accept",
    "not_read",
    "done",
    "no_next_role",
    "needs_person_no_question",
    "review_findings_open",
];

/// The lines of a plan of the example file `case`.
fn golden_plan_lines(case: &str) -> Vec<Json> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/status")
        .join(format!("{}.json", case));
    json::lines(&read(&file))
        .into_iter()
        .filter(|line| line.get("kind").and_then(Json::as_str) == Some("plan"))
        .collect()
}

#[test]
fn test_WB_STATUS_355_every_example_file_with_a_plan_is_checked_for_the_role_it_waits_for() {
    // A case added to `tests/golden/status/` with a line of a plan must be made again for WB-STATUS-355 by `golden_case`.
    // A case with no line of a plan (the jobs and the refs of #486, and nothing to do) names no role.
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/status");
    let mut cases: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    cases.sort();
    for case in cases {
        let with_plans = !golden_plan_lines(&case).is_empty();
        let checked = GOLDEN_PLANS.contains(&case.as_str());
        assert_eq!(
            with_plans, checked,
            "{}: a line of a plan, and checked for WB-STATUS-355",
            case
        );
    }
}

#[test]
fn test_WB_STATUS_355_for_each_plan_of_the_example_files_the_role_waits_for_names_is_one_wb_start_n_would_start() {
    let mut started = 0;
    let mut after_needs_person = 0;
    for case in GOLDEN_PLANS {
        let held = golden_plan_lines(case);
        let (folder, plans, args) = golden_case(case);
        assert_eq!(held.len(), plans.len(), "{}", case);
        // The rounds of each plan ended: the last stamp has its end, as a round leaves it, or `wb start` refuses the
        // plan (#718). The example files themselves are made by `golden_case` alone, and stay as they are.
        for plan in &plans {
            end_of_last_stamp(&folder.path, plan);
        }
        // The planner of `session_done_waiting` is named only while its session runs: with none, a person accepts (#770).
        let state = common::folder();
        let session =
            (case == "session_done_waiting").then(|| session_in_view(&folder.path, &state.path, "planner", "3", 1));
        let (out, _, run) = json_of(&folder.path, session.as_ref().map(|_| state.path.as_path()), &args);
        let lines = json::lines(&out);
        for (file_line, plan) in held.iter().zip(&plans) {
            let line = plan_line(&lines, plan);
            // `wb start -n` refuses no role by the order of the roles, only a fixer with no review (#639), so the dry
            // start below would pass the old hint too. This check holds the order on its own: after a needs_person
            // with no question open, the role named is never the one that asked, whose next round the old rule named.
            // In every example file the asking role's round brought its step, so the stage moved on from that role
            // (where it brought nothing back, the same role may follow again: WB-STATUS-350).
            let asked = line.at("needs_person").get("role").and_then(Json::as_str);
            let no_question = line.at("questions").as_array().is_some_and(|names| names.is_empty());
            if let (Some(asked), true) = (asked, no_question) {
                let role = line.at("waits_for").get("role").and_then(Json::as_str);
                assert_ne!(
                    role,
                    Some(asked),
                    "{}: the old hint, the next round of the {}",
                    case,
                    asked
                );
                after_needs_person += 1;
            }
            // The case made again names what the file names.
            assert_eq!(
                line.at("waits_for"),
                file_line.at("waits_for"),
                "{}: {}\n{}",
                case,
                out,
                text(&run.stderr)
            );
            let role = line.at("waits_for").get("role").and_then(Json::as_str);
            match role {
                Some(role) if STARTED_ROLES.contains(&role) => {
                    let (code, said) = dry_start(&folder.path, role, plan);
                    assert_eq!(code, Some(0), "{}: wb start {} {} -n\n{}", case, role, plan, said);
                    started += 1;
                }
                // A person, or no one: no role of `wb start` is named, and there is nothing to start.
                Some(role) => assert_eq!(role, "person", "{}", case),
                None => assert!(line.at("waits_for").is_null(), "{}", case),
            }
        }
    }
    // answer_amended, in_the_flow, session_ends and running name a role to start; since #722 (WB-STATUS-396)
    // needs_person_no_question and review_findings_open name a person. Since #810 (WB-STATUS-521) named_by_its_job,
    // no_file and stale, plans of `wb plan` with no file or a stale one, name the planner. Since #773 named, a plan of
    // `wb plan -b` tested, names the coder. Since #770 session_done_waiting names the planner that runs.
    assert_eq!(started, 9);
    // needs_person_no_question (the coder asked) and review_findings_open (the reviewer asked) are checked for the order.
    assert_eq!(after_needs_person, 2);
}

#[test]
fn test_WB_STATUS_355_wb_start_n_refuses_a_role_the_rule_does_not_allow_on_this_machine() {
    // The machine of `dry_start` is no reason to refuse: the fixer of a plan with no review is refused by the rule alone,
    // and the coder of the same plan is not.
    let folder = set_up_to_start();
    open(&folder.path, &["183"]);
    comments(&folder.path, "183", &["[stamp] tester round 1"]);
    // The round ended: its stamp has its end, as a round leaves it, or `wb start` refuses the plan (#718).
    end_of_last_stamp(&folder.path, "183");
    branch(&folder.path, "183", true);
    change_with(&folder.path, "183", &[]);
    let (code, said) = dry_start(&folder.path, "fixer", "183");
    assert_eq!(code, Some(1), "{}", said);
    assert!(said.contains("the fixer follows the reviewer"), "{}", said);
    let (code, said) = dry_start(&folder.path, "coder", "183");
    assert_eq!(code, Some(0), "{}", said);
}

// ---- #680: how each session ended and how long it ran, from its signed end alone ----

#[test]
fn test_WB_STATUS_347_one_issue_lists_each_session_from_its_stamp_with_no_line_ended() {
    let folder = mock_up();
    let (out, status) = said(&folder.path, &["179"]);
    assert_eq!(status, Some(0));
    assert!(out.contains("\naccepted: the plan's file "), "{}", out);
    let tip = git_text(
        &folder.path,
        &[
            "rev-list",
            "--reverse",
            "--grep=^\\[stamp\\] ",
            "refs/watchbill/plans/179",
        ],
    );
    let stamps: Vec<&str> = tip.lines().collect();
    let first: String = stamps[stamps.len() - 2].chars().take(12).collect();
    let second: String = stamps[stamps.len() - 1].chars().take(12).collect();
    let want = format!(
        "Sessions:\n  tester round 1, 2000-01-01T00:00:00Z, {}\n    end: unknown\n    came back: not known on this machine\n  coder round 1, 2000-01-01T00:00:00Z, {}\n    end: unknown\n    came back: not known on this machine\n",
        first, second
    );
    assert!(out.contains(&want), "{:?} not in {}", want, out);
    assert!(!said(&folder.path, &[]).0.contains("Sessions"));
}

#[test]
fn test_WB_STATUS_347_the_lines_of_a_start_on_this_machine_add_no_line_ended() {
    let (folder, state) = stamped_3();
    session(&state.path, "tester", "3", 1, ENDED, Some(TAKEN));
    let first = git_text(&folder.path, &["rev-list", "--reverse", "refs/watchbill/plans/3"])
        .lines()
        .next()
        .unwrap()
        .to_string();
    let message = git_text(&folder.path, &["log", "-1", "--format=%B", &first]);
    fs::write(
        state.path.join("watchbill/sessions/2026-11-24T100100Z-tester-3/stamp"),
        message,
    )
    .unwrap();
    let run = run_status_in(&folder.path, Some(&state.path), &["3"]);
    let out = text(&run.stdout);
    assert!(
        out.contains("Sessions:\n  tester round 1, 2000-01-01T00:00:00Z, "),
        "{}",
        out
    );
    // What came back is still read from the lines of the start; how it ended is not.
    assert!(
        out.contains("    came back: taken: 1a2b3c4 Write the tests; view: removed\n"),
        "{}",
        out
    );
    assert!(!out.contains("    ended: "), "{}", out);
    assert!(!out.contains("outcome: ended"), "{}", out);
}

/// The rounds of the tester on the ref of `plan`, each a stamp and its end `completed` with the line `seconds:` given.
fn rounds_that_ran(folder: &Path, plan: &str, seconds: &[u64]) -> Vec<String> {
    let full = format!("refs/watchbill/plans/{}", plan);
    let mut stamps = Vec::new();
    for (at, ran) in seconds.iter().enumerate() {
        stamps_on_ref(
            folder,
            plan,
            &[&format!(
                "[stamp] tester round {}\ntime: 2000-01-01T00:00:00Z\n",
                at + 1
            )],
        );
        let stamp = git_text(folder, &["rev-parse", &full]).trim().to_string();
        stamps_on_ref(
            folder,
            plan,
            &[&format!("[end] {}\nend: completed\nseconds: {}\n", stamp, ran)],
        );
        stamps.push(stamp);
    }
    stamps
}

#[test]
fn test_WB_STATUS_345_status_of_a_plan_says_how_long_each_session_ran_from_its_signed_end() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    rounds_that_ran(&folder.path, "3", &[7, 42]);
    branch(&folder.path, "3", true);
    let (out, status) = said(&folder.path, &["3"]);
    assert_eq!(status, Some(0), "{}", out);
    let first = session_lines(&out, "  tester round 1, ");
    assert!(first.contains(&"    end: completed"), "{:?} in {}", first, out);
    assert!(first.contains(&"    ran: 7 seconds"), "{:?} in {}", first, out);
    let second = session_lines(&out, "  tester round 2, ");
    assert!(second.contains(&"    ran: 42 seconds"), "{:?} in {}", second, out);
    assert!(!out.contains("    ended: "), "{}", out);
}

#[test]
fn test_WB_STATUS_345_the_json_form_reads_ran_from_the_signed_end_and_no_outcome() {
    let folder = set_up();
    open(&folder.path, &["3"]);
    let stamps = rounds_that_ran(&folder.path, "3", &[42]);
    branch(&folder.path, "3", true);
    // A start's lines on this machine that say another time: not read.
    let state = common::folder();
    session(
        &state.path,
        "tester",
        "3",
        1,
        "outcome: ended\nstatus: 0\nseconds: 9\n",
        Some(TAKEN),
    );
    fs::write(
        state.path.join("watchbill/sessions/2026-11-24T100100Z-tester-3/stamp"),
        git_text(&folder.path, &["log", "-1", "--format=%B", &stamps[0]]),
    )
    .unwrap();
    for state in [None, Some(state.path.as_path())] {
        let (out, _, _) = json_of(&folder.path, state, &[]);
        let lines = json::lines(&out);
        let rounds = plan_line(&lines, "3").at("rounds").as_array().unwrap();
        assert_eq!(rounds.len(), 1, "{}", out);
        assert_eq!(rounds[0].at("end").as_str(), Some("completed"), "{}", out);
        assert_eq!(rounds[0].at("ran").as_u64(), Some(42), "{}", out);
    }
}

// ---- #704: while a session of the plan runs, the plan is in the flow and nobody's move ----
//
// WB-STATUS-369 the list, WB-STATUS-370 `wb status <plan>`, WB-STATUS-371 the JSON form,
// WB-STATUS-372 the plan after the session has ended. A session runs where `clean::Starts::running` finds it: its lines
// on this machine say `running`, and its `wb` is alive (WB-STATUS-85).

/// The text of the job of plan 54.
const JOB_54: &str = "The brakes hold the train on a slope of 4 %.";

/// The lines of a start of `role` round `round` of `plan` below `state` that runs: its `wb` a stand-in that is alive,
/// its `since` the same in each run. The stand-in ends when what is given back is dropped.
fn running_session(state: &Path, role: &str, plan: &str, round: u32) -> Running {
    let program = state.join("wb");
    let running = stand_in("/bin/sh", &program, &["-c", "while :; do sleep 1; done"]);
    session(
        state,
        role,
        plan,
        round,
        &format!("outcome: running\npid: {}\nsince: 1700000000\n", running.id()),
        None,
    );
    running
}

/// Plan 54 of `wb plan`, with no plan's file on its ref: no planner round has come back. With the folder, the plan's
/// hash, which names it since #521.
fn plan_54_no_file() -> (Folder, String) {
    let folder = set_up_on_main();
    let plan = plan_named(&folder.path, "54", JOB_54);
    (folder, plan)
}

/// Plan 54 of `wb plan`, whose planner round 1 has come back with a plan's file and no question: written, to accept.
fn plan_54_written() -> (Folder, String) {
    let (folder, plan) = plan_54_no_file();
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 1"]);
    file_on_ref(&folder.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    (folder, plan)
}

/// What `wb status` with `args` printed on standard output, with the state folder `state`, as it ends with 0.
fn status_with_state(folder: &Path, state: &Path, args: &[&str]) -> String {
    let run = run_status_in(folder, Some(state), args);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    text(&run.stdout)
}

/// The heading and the line of plan `plan` in the long form of the list.
fn heading_and_line(out: &str, plan: &str) -> (String, String) {
    let mut heading = String::new();
    for line in out.lines() {
        if !line.starts_with('\t') && !line.starts_with("  ") && line.ends_with(':') {
            heading = line.to_string();
        }
        if line.starts_with(&format!("\t{}  ", plan)) || line == format!("\t{}", plan) {
            return (heading, line.to_string());
        }
    }
    panic!("{} is not listed: {}", plan, out);
}

/// The line of `plan` in a short form: the two letters, the plan and its branch.
fn short_of(out: &str, plan: &str) -> String {
    out.lines()
        .find(|line| {
            line.get(3..)
                .is_some_and(|rest| rest == plan || rest.starts_with(&format!("{} ", plan)))
        })
        .unwrap_or_else(|| panic!("{} is not in the short form: {:?}", plan, out))
        .to_string()
}

#[test]
fn test_WB_STATUS_369_a_planner_round_running_with_no_file_is_in_the_flow_with_no_hint_to_start_the_planner() {
    // The first case of #704: the planner of a plan with no file runs; the plan was listed as waiting for you, with the
    // hint to start the planner that runs.
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let _running = running_session(&state.path, "planner", &plan, 1);

    let out = status_with_state(&folder.path, &state.path, &[]);

    let (heading, line) = heading_and_line(&out, &format!("54  {}", &plan[..12]));
    assert_eq!(heading, "Plans in the flow:", "{}", out);
    assert!(line.contains("running: planner round 1"), "{}", out);
    assert!(!out.contains("Plans waiting for you:"), "{}", out);
    assert!(!out.contains("use \"wb start planner"), "{}", out);
}

#[test]
fn test_WB_STATUS_369_a_planner_round_running_over_a_written_file_is_in_the_flow_with_no_hint_to_accept() {
    // The second case of #704: planner round 2 runs over the written file of round 1, which it is about to replace.
    let (folder, plan) = plan_54_written();
    let state = common::folder();
    let _running = running_session(&state.path, "planner", &plan, 2);

    let out = status_with_state(&folder.path, &state.path, &[]);

    let (heading, line) = heading_and_line(&out, &format!("54  {}", &plan[..12]));
    assert_eq!(heading, "Plans in the flow:", "{}", out);
    assert!(line.contains("running: planner round 2"), "{}", out);
    assert!(!out.contains("Plans waiting for you:"), "{}", out);
    assert!(!out.contains("wb accept"), "{}", out);
}

#[test]
fn test_WB_STATUS_369_the_short_forms_give_a_plan_with_a_round_running_no_person_s_letter() {
    for (written, round) in [(false, 1), (true, 2)] {
        let (folder, plan) = if written { plan_54_written() } else { plan_54_no_file() };
        let state = common::folder();
        let _running = running_session(&state.path, "planner", &plan, round);
        for flag in ["-s", "--porcelain"] {
            for args in [vec![flag], vec![flag, plan.as_str()]] {
                let out = status_with_state(&folder.path, &state.path, &args);
                let line = short_of(&out, &plan[..12]);
                assert_eq!(&line[1..2], " ", "written {}, {:?}: {:?}", written, args, out);
            }
        }
    }
}

#[test]
fn test_WB_STATUS_369_a_coder_round_running_comes_before_an_open_question() {
    // Not the planner alone: a session of any role that runs comes before every person's move, here `Q`.
    let folder = set_up_on_main();
    open(&folder.path, &["176"]);
    comments(&folder.path, "176", &["[stamp] coder round 1"]);
    stamps_on_ref(&folder.path, "176", &["[questions] 176.coder q1\n\nq1: Which one?\n"]);
    branch(&folder.path, "176", true);
    let state = common::folder();
    let _running = running_session(&state.path, "coder", "176", 2);

    let out = status_with_state(&folder.path, &state.path, &[]);
    let (heading, line) = heading_and_line(&out, "176");
    assert_eq!(heading, "Plans in the flow:", "{}", out);
    assert!(line.contains("running: coder round 2"), "{}", out);
    assert!(!out.contains("use \"wb answer"), "{}", out);
    let short = status_with_state(&folder.path, &state.path, &["-s"]);
    assert_eq!(&short_of(&short, "176")[1..2], " ", "{:?}", short);

    let (json, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&json);
    let plan = plan_line(&lines, "176");
    assert_eq!(plan.at("move").as_str(), Some("agent"), "{}", json);
    assert!(plan.at("person_move").is_null(), "{}", json);
    assert_eq!(waits(plan), (Some("coder"), None), "{}", json);
}

#[test]
fn test_WB_STATUS_369_a_session_cut_off_is_not_running_and_the_plan_still_waits_for_you() {
    // The edge of the row: a start whose `wb` is gone is cut off (WB-STATUS-60), not running, and changes nothing.
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    session(
        &state.path,
        "planner",
        &plan,
        1,
        "outcome: running\npid: 999999999\nsince: 1700000000\n",
        None,
    );

    let out = status_with_state(&folder.path, &state.path, &[]);

    let (heading, line) = heading_and_line(&out, &format!("54  {}", &plan[..12]));
    assert_eq!(heading, "Plans waiting for you:", "{}", out);
    assert!(!line.contains("running:"), "{}", out);
    assert!(
        out.contains("(use \"wb start planner <plan>...\" to plan it)"),
        "{}",
        out
    );
}

/// The line after the `running:` line of `role` round `round` in `out`, and every line of `out` that names `wb start`.
fn after_running(out: &str, role: &str, round: u32) -> (String, Vec<String>) {
    let lines: Vec<&str> = out.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with(&format!("running: {} round {}", role, round)))
        .unwrap_or_else(|| panic!("no running: line of {} round {}: {}", role, round, out));
    let next = lines
        .get(at + 1)
        .map(|line| line.trim_start().to_string())
        .unwrap_or_default();
    let starts = lines
        .iter()
        .filter(|line| line.contains("wb start "))
        .map(|line| line.to_string())
        .collect();
    (next, starts)
}

#[test]
fn test_WB_STATUS_370_status_of_the_plan_says_the_work_comes_back_when_the_session_ends_and_hints_at_no_start() {
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let _running = running_session(&state.path, "planner", &plan, 1);

    let out = status_with_state(&folder.path, &state.path, &[&plan]);

    let back = "its work comes back when the session ends (exit the session, or wb start planner 54 --take-back)";
    let (next, starts) = after_running(&out, "planner", 1);
    assert_eq!(next, back, "{}", out);
    // The only line that names `wb start` is that one: no hint to start the planner that runs.
    assert_eq!(starts.len(), 1, "{}", out);
    assert!(!out.contains("wb accept"), "{}", out);
}

#[test]
fn test_WB_STATUS_370_status_of_a_written_plan_with_a_planner_round_running_hints_at_no_acceptance_and_no_role_after_it(
) {
    let (folder, plan) = plan_54_written();
    let state = common::folder();
    let _running = running_session(&state.path, "planner", &plan, 2);

    let out = status_with_state(&folder.path, &state.path, &[&plan]);

    let back = "its work comes back when the session ends (exit the session, or wb start planner 54 --take-back)";
    let (next, starts) = after_running(&out, "planner", 2);
    assert_eq!(next, back, "{}", out);
    assert_eq!(starts.len(), 1, "{}", out);
    assert!(!out.contains("wb accept"), "{}", out);
    assert!(!out.contains("wb start tester"), "{}", out);
}

#[test]
fn test_WB_STATUS_371_the_json_form_gives_the_move_to_the_role_that_runs_never_to_a_person() {
    for (written, round) in [(false, 1), (true, 2)] {
        let (folder, plan) = if written { plan_54_written() } else { plan_54_no_file() };
        let state = common::folder();
        let _running = running_session(&state.path, "planner", &plan, round);
        let (json, _, _) = json_of(&folder.path, Some(&state.path), &[]);
        let lines = json::lines(&json);
        let line_of = plan_line(&lines, &plan);
        assert_eq!(line_of.at("move").as_str(), Some("agent"), "{}", json);
        assert!(line_of.at("person_move").is_null(), "{}", json);
        assert_eq!(waits(line_of), (Some("planner"), None), "{}", json);
        assert!(line_of.at("waits_for").at("name").is_null(), "{}", json);
        // The whole of the move, as `running.json` gives it for a reviewer that runs, and never a person's.
        let line = json
            .lines()
            .find(|line| line.contains("\"kind\":\"plan\"") && line.contains(&format!("\"number\":\"{}\"", plan)))
            .unwrap_or_else(|| panic!("{}", json));
        assert!(
            line.contains(
                "\"move\":\"agent\",\"person_move\":null,\"waits_for\":{\"role\":\"planner\",\"reason\":null,\"name\":null}"
            ),
            "written {}: {}",
            written,
            line
        );
        for person in ["\"person_move\":\"accept\"", "\"person_move\":\"look\""] {
            assert!(!line.contains(person), "written {}: {}", written, line);
        }
    }
}

#[test]
fn test_WB_STATUS_372_once_the_session_has_ended_and_its_questions_came_back_the_plan_waits_for_an_answer() {
    // After the end: the session's commit came back on the plan's ref, with a plan's file that asks, and its question.
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    session(&state.path, "planner", &plan, 1, ENDED, Some(TAKEN));
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 1"]);
    file_on_ref(
        &folder.path,
        &plan,
        &BARE_ISSUE
            .replace("{issue}", &plan)
            .replace("questions: []", &format!("questions:\n  - '{}.q1: Which one?'", plan)),
    );
    stamps_on_ref(
        &folder.path,
        &plan,
        &[&format!("[questions] {} q1\n\nq1: Which one?\n", plan)],
    );

    let out = status_with_state(&folder.path, &state.path, &[]);

    let (heading, line) = heading_and_line(&out, &format!("54  {}", &plan[..12]));
    assert_eq!(heading, "Plans waiting for you:", "{}", out);
    assert!(line.contains("1 question open"), "{}", out);
    assert!(!line.contains("running:"), "{}", out);
    assert!(
        out.contains("(use \"wb answer <plan>...\" to answer its questions)"),
        "{}",
        out
    );
    let short = status_with_state(&folder.path, &state.path, &["-s"]);
    assert_eq!(&short_of(&short, &plan[..12])[1..2], "Q", "{:?}", short);
}

#[test]
fn test_WB_STATUS_369_a_coder_round_running_comes_before_an_answer_that_waits_for_a_person() {
    // The review of #704: the move `W`, an answer of q3 that waits for a person, is held back as `Q` is.
    let folder = set_up_on_main();
    open(&folder.path, &["56"]);
    comments(
        &folder.path,
        "56",
        &["[stamp] coder round 1", "[questions] 56.coder q3"],
    );
    branch(&folder.path, "56", true);
    // The answer comes after the acceptance: an acceptance after it would end the wait (WB-STATUS-441).
    stamps_on_ref(&folder.path, "56", &["[answers] 56.coder q3>person"]);
    let state = common::folder();
    let _running = running_session(&state.path, "coder", "56", 2);

    let out = status_with_state(&folder.path, &state.path, &[]);
    let (heading, line) = heading_and_line(&out, "56");
    assert_eq!(heading, "Plans in the flow:", "{}", out);
    assert!(line.contains("running: coder round 2"), "{}", out);
    assert!(!out.contains("Plans waiting for you:"), "{}", out);
    let short = status_with_state(&folder.path, &state.path, &["-s"]);
    assert_eq!(&short_of(&short, "56")[1..2], " ", "{:?}", short);

    let (json, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    let lines = json::lines(&json);
    let plan = plan_line(&lines, "56");
    assert_eq!(plan.at("move").as_str(), Some("agent"), "{}", json);
    assert!(plan.at("person_move").is_null(), "{}", json);
    assert_eq!(waits(plan), (Some("coder"), None), "{}", json);
}

#[test]
fn test_WB_STATUS_369_a_coder_round_running_comes_before_the_next_round_it_is() {
    // The review of #704: after a tester's needs_person with no question, the line names the next round, coder round 1
    // (WB-STATUS-350). While that round runs, the line names it as running, and no round to start.
    let folder = set_up_to_start();
    open(&folder.path, &["663"]);
    comments(&folder.path, "663", &["[stamp] tester round 1"]);
    stamps_on_ref(
        &folder.path,
        "663",
        &[
            "[questions] 663.tester q1\n\nq1: Which polynomial?\n",
            "[answers] 663.tester q1\n\nq1: 0x1021.\n",
            "[stamp] tester round 2",
            "[needs_person] 663.tester\n\nThe test is corrected on the answer.\n",
        ],
    );
    branch(&folder.path, "663", true);
    let state = common::folder();
    let _running = running_session(&state.path, "coder", "663", 1);

    let out = status_with_state(&folder.path, &state.path, &[]);
    let (heading, line) = heading_and_line(&out, "663");
    assert_eq!(heading, "Plans in the flow:", "{}", out);
    assert!(line.contains("running: coder round 1"), "{}", out);
    assert!(!line.contains("next:"), "{}", out);
    assert!(!out.contains("wb start coder 663"), "{}", out);
}

#[test]
fn test_WB_STATUS_370_while_a_round_of_the_plan_runs_a_needs_person_with_no_question_open_gives_no_hint_to_go_on() {
    // The review of #722: a coder's needs_person with no question open waits for a person (WB-STATUS-394), and `wb
    // status <plan>` gives the command to go on, the reviewer (WB-STATUS-395). Once a person has started that round,
    // and while it runs, no hint to start a role is given (WB-STATUS-370 comes first): not the round that runs.
    let folder = set_up_to_start();
    open(&folder.path, &["671"]);
    comments(&folder.path, "671", &["[stamp] tester round 1"]);
    stamps_on_ref(
        &folder.path,
        "671",
        &[
            "[stamp] coder round 1",
            "[needs_person] 671.coder\n\nThe view lacks it.\n",
        ],
    );
    branch(&folder.path, "671", true);
    let state = common::folder();
    let _running = running_session(&state.path, "reviewer", "671", 1);

    let out = status_with_state(&folder.path, &state.path, &["671"]);

    let back = "its work comes back when the session ends (exit the session, or wb start reviewer 671 --take-back)";
    let (next, starts) = after_running(&out, "reviewer", 1);
    assert_eq!(next, back, "{}", out);
    // The only line that names `wb start` is that one: no hint to go on with the round that runs.
    assert_eq!(starts.len(), 1, "{}", out);
    assert!(!out.contains("to go on once a person has acted"), "{}", out);
    assert!(!out.contains("next:"), "{}", out);
}

// ---- #770: a session whose commit is in its view and that has gone quiet is done, and waits for the person ----
//
// WB-STATUS-491 the list, WB-STATUS-492 the session spoken to again, WB-STATUS-493 nothing is done to the session,
// WB-STATUS-500 `done` of the JSON form. The sessions have a view of their own, made as `wb start` makes it, with the
// times of its commit and of its file set by the test. Quiet only grows while a test runs: a session that shall be done
// is quiet for longer than five minutes from the start, and one that shall not be is far below them.

/// What the line of a plan says in the place of `running: …` (WB-STATUS-491).
const DONE_WAITING: &str = "done, waiting for you: exit the session to bring its work back";

/// Quiet for longer than the five minutes of WB-STATUS-491, in seconds, by little.
const LONG_QUIET: u64 = 330;

/// Quiet for less than five minutes, in seconds, with more than a minute and a half left for the test to run in.
const SHORT_QUIET: u64 = 200;

/// The file that the view of a session of `session_in_view` has, and that the session works on.
const IN_VIEW: &str = "src/brake.c";

/// A session that runs, with its view. Its `wb` is a stand-in, which ends when this is dropped.
struct InView {
    running: Running,
    _program: Folder,
    /// The folder of its lines.
    lines: std::path::PathBuf,
    view: std::path::PathBuf,
}

/// The seconds since 1970, now.
fn seconds_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Sets the time of the file `path` of the view to `seconds` since 1970.
fn file_time(view: &Path, path: &str, seconds: u64) {
    let file = fs::OpenOptions::new().write(true).open(view.join(path)).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
        .unwrap();
}

/// `git` in the view, as the session runs it, with `seconds` since 1970 as the time of a commit.
fn git_in_view(view: &Path, seconds: u64, args: &[&str]) {
    let date = format!("@{} +0000", seconds);
    let mut all = vec![
        "-c",
        "user.name=Ada Lovelace",
        "-c",
        "user.email=ada@example.org",
        "-c",
        "commit.gpgsign=false",
    ];
    all.extend_from_slice(args);
    let run = git_with(
        view,
        &all,
        &[("GIT_COMMITTER_DATE", &date), ("GIT_AUTHOR_DATE", &date)],
        b"",
    );
    assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
}

/// The session changes its file, and commits nothing: the file's time is `ago` seconds before now.
fn changes_in_view(view: &Path, words: &str, ago: u64) {
    put(view, IN_VIEW, words);
    file_time(view, IN_VIEW, seconds_now() - ago);
}

/// The session commits its file as it is, `ago` seconds before now.
fn commits_in_view(view: &Path, ago: u64) {
    git_in_view(
        view,
        seconds_now() - ago,
        &["commit", "-q", "-m", "The role's work", "--", IN_VIEW],
    );
}

/// The session changes its file and commits it, both `ago` seconds before now: its role's commit is in its view.
fn works_in_view(view: &Path, ago: u64) {
    changes_in_view(view, "int brake(void) { return 1; }\n", ago);
    commits_in_view(view, ago);
}

/// Sets the time of every entry of the view, and of the view itself, to `seconds` since 1970, but for its `.git`.
fn view_time(view: &Path, seconds: u64) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
    let mut waiting = vec![view.to_path_buf()];
    while let Some(at) = waiting.pop() {
        if at.is_dir() {
            let below = fs::read_dir(&at).unwrap().map(|entry| entry.unwrap().path());
            waiting.extend(below.filter(|path| *path != view.join(".git")));
        }
        fs::File::open(&at).unwrap().set_modified(time).unwrap();
    }
}

/// A session of `role` round `round` of `plan` that runs, its `wb` alive, begun long ago, with a view in which nothing
/// has changed for as long. The view and the lines are as `wb start` leaves them: the planner's view is of the whole
/// tree, and its lines have no file `view`; another role's is of the one path `IN_VIEW`, which its `view` names.
fn session_in_view(folder: &Path, state: &Path, role: &str, plan: &str, round: u32) -> InView {
    if !folder.join(IN_VIEW).exists() {
        put_committed(folder, IN_VIEW, "int brake(void) { return 0; }\n");
    }
    let program = common::folder_named("running");
    let running = stand_in(
        "/bin/sh",
        &program.path.join("wb"),
        &["-c", "while :; do sleep 1; done"],
    );
    let outcome = format!("outcome: running\npid: {}\nsince: 1700000000\n", running.id());
    session(state, role, plan, round, &outcome, None);
    let name = format!("2026-11-24T10{:02}00Z-{}-{}", round, role, plan);
    let root = fs::canonicalize(folder).unwrap();
    let (root, below) = (root.to_str().unwrap(), state.join("watchbill/views"));
    let lines = state.join("watchbill/sessions").join(&name);
    let made = if role == "planner" {
        let (made, _, _) = watchbill::view::make_whole_onto(root, &below, &name, None, None).unwrap();
        made
    } else {
        fs::write(lines.join("view"), format!("{}\n", IN_VIEW)).unwrap();
        watchbill::view::make(root, &[IN_VIEW.to_string()], &below, &name).unwrap()
    };
    view_time(&made.folder, 1700000000);
    fs::write(
        lines.join("folder"),
        format!(
            "folder: {}\nbase: {}\nhead: {}\nbranch: {}\nissue: {}\n",
            made.folder.display(),
            made.base,
            made.head,
            made.branch,
            plan
        ),
    )
    .unwrap();
    InView {
        running,
        _program: program,
        lines,
        view: made.folder,
    }
}

/// Plan 183, accepted and its tests written: with no session running, the next round is the coder's, an agent's move.
fn plan_183_tested() -> Folder {
    let folder = set_up_on_main();
    open(&folder.path, &["183"]);
    comments(&folder.path, "183", &["[stamp] tester round 1"]);
    branch(&folder.path, "183", true);
    folder
}

/// The entries of `running` of the line of `plan` in the JSON form, and the output.
fn runs_of(folder: &Path, state: &Path, plan: &str) -> (Vec<Json>, String) {
    let (out, status, _) = json_of(folder, Some(state), &[]);
    assert_eq!(status, Some(0), "{}", out);
    let lines = json::lines(&out);
    let runs = plan_line(&lines, plan).at("running").as_array().unwrap().to_vec();
    (runs, out)
}

/// Checks that the list has plan 183, whose coder's round 1 runs, under `Plans in the flow`, with no word that it is
/// done. `what` names the case.
fn runs_still(folder: &Path, state: &Path, what: &str) {
    let out = status_with_state(folder, state, &[]);
    let (heading, _) = heading_and_line(&out, "183");
    assert_eq!(heading, "Plans in the flow:", "{}: {}", what, out);
    assert!(!out.contains("done, waiting for you"), "{}: {}", what, out);
    assert!(!out.contains("Plans waiting for you:"), "{}: {}", what, out);
}

/// Checks that `out` has the plan whose line begins with `words` under `Plans waiting for you`, its line ending with the
/// words of WB-STATUS-491 and saying neither that it runs nor what is next. `what` names the case.
fn is_done_waiting(out: &str, words: &str, what: &str) {
    let (heading, line) = heading_and_line(out, words);
    assert_eq!(heading, "Plans waiting for you:", "{}: {}", what, out);
    assert!(
        line.ends_with(&format!(" {}", DONE_WAITING)),
        "{}: {:?} in {}",
        what,
        line,
        out
    );
    assert!(!line.contains("running:"), "{}: {}", what, out);
    assert!(!line.contains("next:"), "{}: {}", what, out);
}

#[test]
fn test_WB_STATUS_491_a_planner_with_its_commit_in_its_view_and_quiet_is_done_and_waits_for_you() {
    // The case of #770: the planner of a plan with no file has committed it, and the person has not exited the session.
    // And its round 2 over a written file, where the hint was to accept.
    for (written, round) in [(false, 1), (true, 2)] {
        let (folder, plan) = if written { plan_54_written() } else { plan_54_no_file() };
        let state = common::folder();
        let session = session_in_view(&folder.path, &state.path, "planner", &plan, round);
        works_in_view(&session.view, LONG_QUIET);

        let out = status_with_state(&folder.path, &state.path, &[]);

        is_done_waiting(&out, &format!("54  {}", &plan[..12]), &format!("written {}", written));
        assert!(!out.contains("Plans in the flow:"), "{}", out);
        // The line holds the step: no hint to start the planner that runs, nor to accept the file it replaces.
        assert!(!out.contains("(use "), "{}", out);
    }
}

#[test]
fn test_WB_STATUS_491_a_coder_done_and_quiet_waits_for_you_where_a_person_would_move_with_no_session() {
    // A question of the round before is open, which WB-STATUS-369 holds back while the coder runs.
    let folder = set_up_on_main();
    open(&folder.path, &["176"]);
    comments(&folder.path, "176", &["[stamp] coder round 1"]);
    stamps_on_ref(&folder.path, "176", &["[questions] 176.coder q1\n\nq1: Which one?\n"]);
    branch(&folder.path, "176", true);
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "coder", "176", 2);
    works_in_view(&session.view, LONG_QUIET);

    let out = status_with_state(&folder.path, &state.path, &[]);

    is_done_waiting(&out, "176", "a question open");
    assert!(!out.contains("(use "), "{}", out);
}

#[test]
fn test_WB_STATUS_491_a_coder_done_and_quiet_waits_for_you_where_the_move_is_an_agents_anyway() {
    // Before WB-STATUS-371 too: the plan's next step with no session running is an agent's.
    let folder = plan_183_tested();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "coder", "183", 1);
    works_in_view(&session.view, LONG_QUIET);

    let out = status_with_state(&folder.path, &state.path, &[]);

    is_done_waiting(&out, "183", "an agent's move");
    assert!(!out.contains("Plans in the flow:"), "{}", out);
    assert!(!out.contains("(use "), "{}", out);
}

#[test]
fn test_WB_STATUS_491_status_of_the_plan_says_it_waits_for_you_and_keeps_the_line_of_the_session() {
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    works_in_view(&session.view, 600);

    let out = status_with_state(&folder.path, &state.path, &[&plan]);

    // The line of the session with its times (WB-STATUS-85) and the one after it (WB-STATUS-370) stay.
    let back = "its work comes back when the session ends (exit the session, or wb start planner 54 --take-back)";
    let (next, starts) = after_running(&out, "planner", 1);
    assert_eq!(next, back, "{}", out);
    assert_eq!(starts.len(), 1, "{}", out);
    assert!(
        out.lines()
            .any(|line| line.starts_with("running: planner round 1, ") && line.contains(", quiet 1")),
        "{}",
        out
    );
    is_done_waiting(&out, &format!("54  {}", &plan[..12]), "wb status <plan>");
}

#[test]
fn test_WB_STATUS_491_quiet_for_less_than_five_minutes_the_session_still_runs() {
    let folder = plan_183_tested();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "coder", "183", 1);
    works_in_view(&session.view, SHORT_QUIET);
    runs_still(&folder.path, &state.path, "a commit, quiet for less than five minutes");

    // The same commit, made longer ago.
    file_time(&session.view, IN_VIEW, seconds_now() - LONG_QUIET);
    git_in_view(
        &session.view,
        seconds_now() - LONG_QUIET,
        &["commit", "-q", "--amend", "--no-edit"],
    );
    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, "183", "a commit, quiet for longer");
}

#[test]
fn test_WB_STATUS_491_the_limit_is_five_minutes_to_the_second_and_asks_for_a_commit_and_a_quiet_that_is_read() {
    let is_done_of = |committed: bool, all_read: bool, quiet: Option<Result<u64, String>>| {
        watchbill::clean::Running {
            role: "coder".to_string(),
            round: "1".to_string(),
            ran: Some(3600),
            since: Some(1700000000),
            quiet,
            committed,
            all_read,
        }
        .is_done()
    };
    let is_done = |committed: bool, quiet: Option<Result<u64, String>>| is_done_of(committed, true, quiet);
    assert!(!is_done(true, Some(Ok(299))));
    assert!(!is_done(true, Some(Ok(300))), "five minutes are not longer than five");
    assert!(is_done(true, Some(Ok(301))));
    assert!(!is_done(false, Some(Ok(301))), "no commit");
    assert!(!is_done_of(true, false, Some(Ok(301))), "not every entry read");
    assert!(!is_done(true, Some(Err("not read".to_string()))));
    assert!(!is_done(true, None));
}

#[test]
fn test_WB_STATUS_491_with_no_commit_in_its_view_the_session_still_runs_however_quiet() {
    let folder = plan_183_tested();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "coder", "183", 1);
    runs_still(&folder.path, &state.path, "nothing done, quiet since 2023");

    // Files changed and not committed are no commit.
    changes_in_view(&session.view, "int brake(void) { return 1; }\n", 5 * 3600);
    runs_still(&folder.path, &state.path, "only an uncommitted file, quiet for hours");

    commits_in_view(&session.view, 4 * 3600);
    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, "183", "the file committed");
}

#[test]
fn test_WB_STATUS_491_where_the_quiet_cannot_be_read_the_session_still_runs() {
    let folder = plan_183_tested();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "coder", "183", 1);
    works_in_view(&session.view, LONG_QUIET);

    // A time after now is not read (WB-STATUS-86).
    file_time(&session.view, IN_VIEW, seconds_now() + 24 * 3600);
    runs_still(&folder.path, &state.path, "a time after now");
    file_time(&session.view, IN_VIEW, seconds_now() - LONG_QUIET);

    // Nor is the quiet of a session whose `outcome` has no `since:`.
    let outcome = session.lines.join("outcome");
    let with_since = read(&outcome);
    fs::write(&outcome, with_since.replace("since: 1700000000\n", "")).unwrap();
    runs_still(&folder.path, &state.path, "no since");
    fs::write(&outcome, with_since).unwrap();

    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, "183", "the quiet read");
}

#[test]
fn test_WB_STATUS_491_the_short_forms_give_a_plan_done_and_waiting_no_persons_letter() {
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    works_in_view(&session.view, LONG_QUIET);
    for flag in ["-s", "--porcelain"] {
        for args in [vec![flag], vec![flag, plan.as_str()]] {
            let out = status_with_state(&folder.path, &state.path, &args);
            let line = short_of(&out, &plan[..12]);
            assert_eq!(&line[1..2], " ", "{:?}: {:?}", args, out);
        }
    }
    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, &format!("54  {}", &plan[..12]), "the long form");
}

#[test]
fn test_WB_STATUS_492_once_the_view_changes_again_the_plan_is_in_the_flow_as_running() {
    // A plan where the line names the session that runs (WB-STATUS-369): the planner's.
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    works_in_view(&session.view, LONG_QUIET);
    let words = format!("54  {}", &plan[..12]);
    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, &words, "before it is spoken to");

    let runs_again = |what: &str| {
        let out = status_with_state(&folder.path, &state.path, &[]);
        let (heading, line) = heading_and_line(&out, &words);
        assert_eq!(heading, "Plans in the flow:", "{}: {}", what, out);
        assert!(line.contains("running: planner round 1"), "{}: {}", what, out);
        assert!(!out.contains("done, waiting for you"), "{}: {}", what, out);
        assert!(!out.contains("Plans waiting for you:"), "{}: {}", what, out);
        let (runs, json) = runs_of(&folder.path, &state.path, &plan);
        assert_eq!(runs[0].get("done"), Some(&Json::Bool(false)), "{}: {}", what, json);
    };
    // Spoken to again, the session changes a file; then it commits the change.
    changes_in_view(&session.view, "int brake(void) { return 2; }\n", 5);
    runs_again("a file changed");
    commits_in_view(&session.view, 2);
    file_time(&session.view, IN_VIEW, seconds_now() - LONG_QUIET);
    runs_again("a new commit");
}

#[test]
fn test_WB_STATUS_492_a_planner_whose_lines_name_no_path_runs_again_once_anything_in_its_view_changes() {
    // The review of #869: `wb start` writes no file `view` where the view is of the whole tree, so the whole is looked at.
    let (folder, plan) = plan_54_no_file();
    put_committed(&folder.path, "NOTES", "The brakes.\n");
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    assert!(!session.lines.join("view").exists());
    let view = &session.view;
    let file = format!(".watchbill/plans/{}.yml", plan);
    put(view, &file, "The plan.\n");
    git_in_view(view, seconds_now() - 600, &["add", "--", &file]);
    git_in_view(view, seconds_now() - 600, &["commit", "-q", "-m", "The plan's file"]);
    let words = format!("54  {}", &plan[..12]);
    let edits: [(&str, &dyn Fn()); 4] = [
        ("the plan's file edited", &|| put(view, &file, "The plan, again.\n")),
        ("a file of the tree edited", &|| {
            put(view, IN_VIEW, "int brake(void);\n")
        }),
        ("a new file in a new folder", &|| {
            put(view, "new/below/one.c", "int one;\n")
        }),
        ("a file at the top removed", &|| {
            fs::remove_file(view.join("NOTES")).unwrap()
        }),
    ];
    for (what, edit) in edits {
        view_time(view, seconds_now() - LONG_QUIET);
        let out = status_with_state(&folder.path, &state.path, &[]);
        is_done_waiting(&out, &words, &format!("before: {}", what));

        edit();

        let out = status_with_state(&folder.path, &state.path, &[]);
        let (heading, line) = heading_and_line(&out, &words);
        assert_eq!(heading, "Plans in the flow:", "{}: {}", what, out);
        assert!(line.contains("running: planner round 1"), "{}: {}", what, out);
        let out = status_with_state(&folder.path, &state.path, &[&plan]);
        assert!(
            out.lines()
                .any(|line| line.starts_with("running: planner round 1, ") && line.ends_with(", quiet 0m")),
            "{}: {}",
            what,
            out
        );
        let (runs, json) = runs_of(&folder.path, &state.path, &plan);
        assert_eq!(runs[0].get("done"), Some(&Json::Bool(false)), "{}: {}", what, json);
    }
}

#[test]
fn test_WB_STATUS_491_what_git_writes_for_itself_in_a_whole_view_and_wb_status_do_not_end_the_quiet() {
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    works_in_view(&session.view, LONG_QUIET);
    let words = format!("54  {}", &plan[..12]);
    // As an editor or a prompt that asks git for the state of the tree: the index is written again, now.
    put(&session.view, ".git/index.lock", "");
    fs::remove_file(session.view.join(".git/index.lock")).unwrap();
    git_in_view(&session.view, seconds_now(), &["update-index", "--force-write-index"]);
    for _ in 0..3 {
        let out = status_with_state(&folder.path, &state.path, &[]);
        is_done_waiting(&out, &words, "only .git was written");
        status_with_state(&folder.path, &state.path, &[&plan]);
    }
}

#[test]
fn test_WB_STATUS_491_a_view_with_more_entries_than_are_read_is_not_done() {
    // An entry past the bound may have changed: the session may be at work.
    let (folder, plan) = plan_54_no_file();
    open(&folder.path, &["183"]);
    comments(&folder.path, "183", &["[stamp] tester round 1"]);
    branch(&folder.path, "183", true);
    let state = common::folder();
    let words = format!("54  {}", &plan[..12]);
    let planner = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    let coder = session_in_view(&folder.path, &state.path, "coder", "183", 1);
    fs::write(coder.lines.join("view"), format!("{}\nmany\n", IN_VIEW)).unwrap();
    for session in [&planner, &coder] {
        works_in_view(&session.view, LONG_QUIET);
    }
    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, &words, "a small view");
    is_done_waiting(&out, "183", "a small view");

    for session in [&planner, &coder] {
        fs::create_dir(session.view.join("many")).unwrap();
        for n in 0..20_100 {
            fs::File::create(session.view.join("many").join(n.to_string())).unwrap();
        }
        view_time(&session.view, seconds_now() - LONG_QUIET);
    }

    let out = status_with_state(&folder.path, &state.path, &[]);
    for words in [words.as_str(), "183"] {
        assert_eq!(heading_and_line(&out, words).0, "Plans in the flow:", "{}", out);
    }
    assert!(!out.contains("done, waiting for you"), "{}", out);
    // Where the whole view is looked at, there is no quiet to say.
    let out = status_with_state(&folder.path, &state.path, &[&plan]);
    assert!(
        out.lines()
            .any(|line| line.starts_with("running: planner round 1, ") && line.ends_with(", quiet not read")),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_491_views_that_do_not_answer_hold_the_list_once_and_not_each_in_turn() {
    // Each such view takes the 3 seconds of one run of git: six of them in turn took 18 seconds.
    let folder = plan_183_tested();
    open(&folder.path, &["183", "184"]);
    comments(&folder.path, "184", &["[stamp] tester round 1"]);
    branch(&folder.path, "184", true);
    let state = common::folder();
    let mut sessions = Vec::new();
    for plan in ["183", "184"] {
        for round in 1..4 {
            let session = session_in_view(&folder.path, &state.path, "coder", plan, round);
            works_in_view(&session.view, LONG_QUIET);
            let head = git_text(&session.view, &["rev-parse", "HEAD"]).trim().to_string();
            let object = session.view.join(".git/objects").join(&head[..2]).join(&head[2..]);
            fs::remove_file(&object).unwrap();
            let made = std::process::Command::new("mkfifo").arg(&object).status().unwrap();
            assert!(made.success());
            sessions.push(session);
        }
    }
    let began = std::time::Instant::now();
    let out = status_with_state(&folder.path, &state.path, &[]);
    let took = began.elapsed();
    for plan in ["183", "184"] {
        assert_eq!(heading_and_line(&out, plan).0, "Plans in the flow:", "{}", out);
    }
    assert!(!out.contains("done, waiting for you"), "{}", out);
    assert!(took < std::time::Duration::from_secs(13), "{:?}", took);
}

#[test]
fn test_WB_STATUS_491_a_session_done_comes_before_a_question_asked_back() {
    // A session that runs comes before the ask-back (#732), and one that is done before one that runs: the planner that
    // was asked back has asked again, and its commit comes back when the person exits it.
    let folder = asked_by("planner");
    typed_at_answer(&folder.path, "54", "? which train\n");
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", "54", 2);
    let out = status_with_state(&folder.path, &state.path, &[]);
    assert_eq!(heading_and_line(&out, "54").0, "Plans in the flow:", "{}", out);

    works_in_view(&session.view, LONG_QUIET);

    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, "54", "asked back");
    let (json, _, _) = json_of(&folder.path, Some(&state.path), &[]);
    assert_eq!(
        waits(plan_line(&json::lines(&json), "54")),
        (Some("planner"), None),
        "{}",
        json
    );
}

/// Every entry below `folder`, by its path: its time, and its bytes where it is a file.
fn all_below(folder: &Path) -> std::collections::BTreeMap<std::path::PathBuf, (std::time::SystemTime, Vec<u8>)> {
    let mut found = std::collections::BTreeMap::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(at) = waiting.pop() {
        let meta = fs::symlink_metadata(&at).unwrap();
        let bytes = if meta.is_file() {
            fs::read(&at).unwrap()
        } else {
            Vec::new()
        };
        if meta.is_dir() {
            waiting.extend(fs::read_dir(&at).unwrap().map(|entry| entry.unwrap().path()));
        }
        found.insert(at, (meta.modified().unwrap(), bytes));
    }
    found
}

#[test]
fn test_WB_STATUS_493_status_leaves_the_session_that_is_done_alive_and_its_lines_and_view_as_they_were() {
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let mut session = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    works_in_view(&session.view, LONG_QUIET);
    let before = (all_below(&session.lines), all_below(&session.view));
    for args in [
        &[][..],
        &["-s"][..],
        &["--porcelain"][..],
        &["--format", "json"][..],
        &[plan.as_str()][..],
        &["--format", "json", plan.as_str()][..],
    ] {
        status_with_state(&folder.path, &state.path, args);
        assert!(session.running.try_wait().unwrap().is_none(), "{:?}: it ended", args);
        assert!(
            (all_below(&session.lines), all_below(&session.view)) == before,
            "{:?}: the lines or the view of the session changed",
            args
        );
    }
    // It is the session that `wb status` says is done.
    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, &format!("54  {}", &plan[..12]), "the session left alone");
}

#[test]
fn test_WB_STATUS_500_each_session_that_runs_has_done_true_or_false_and_the_move_stays_the_agents() {
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", &plan, 1);
    let held = |done: bool, what: &str| {
        let (runs, out) = runs_of(&folder.path, &state.path, &plan);
        assert_eq!(runs.len(), 1, "{}: {}", what, out);
        assert_eq!(
            runs[0].keys(),
            ["role", "round", "runner", "since", "quiet", "done"],
            "{}: {}",
            what,
            out
        );
        assert_eq!(runs[0].at("done"), &Json::Bool(done), "{}: {}", what, out);
        let lines = json::lines(&out);
        let line = plan_line(&lines, &plan);
        assert_eq!(line.at("format").as_u64(), Some(1), "{}: {}", what, out);
        assert_eq!(line.at("move").as_str(), Some("agent"), "{}: {}", what, out);
        assert!(line.at("person_move").is_null(), "{}: {}", what, out);
        assert_eq!(waits(line), (Some("planner"), None), "{}: {}", what, out);
        assert!(line.at("waits_for").at("name").is_null(), "{}: {}", what, out);
    };
    held(false, "no commit, however quiet");
    works_in_view(&session.view, SHORT_QUIET);
    held(false, "a commit, quiet for less than five minutes");
    changes_in_view(&session.view, "int brake(void) { return 2; }\n", LONG_QUIET);
    commits_in_view(&session.view, LONG_QUIET);
    held(true, "a commit, quiet for longer");
    file_time(&session.view, IN_VIEW, seconds_now() + 24 * 3600);
    held(false, "a time after now");
}

#[test]
fn test_WB_STATUS_500_of_two_sessions_each_has_its_own_done_and_the_plan_waits_where_one_is_done() {
    let folder = plan_183_tested();
    let state = common::folder();
    let done = session_in_view(&folder.path, &state.path, "coder", "183", 1);
    let at_work = session_in_view(&folder.path, &state.path, "tester", "183", 2);
    works_in_view(&done.view, LONG_QUIET);
    works_in_view(&at_work.view, SHORT_QUIET);

    let (runs, out) = runs_of(&folder.path, &state.path, "183");
    let said: Vec<(Option<&str>, Option<&Json>)> = runs
        .iter()
        .map(|run| (run.at("role").as_str(), run.get("done")))
        .collect();
    assert_eq!(
        said,
        [
            (Some("coder"), Some(&Json::Bool(true))),
            (Some("tester"), Some(&Json::Bool(false)))
        ],
        "{}",
        out
    );
    let out = status_with_state(&folder.path, &state.path, &[]);
    is_done_waiting(&out, "183", "one of two is done");
}

#[test]
fn test_WB_STATUS_500_done_is_false_for_a_plan_that_is_merged_as_the_list_does_not_have_it_waiting() {
    let folder = set_up_on_main();
    open(&folder.path, &["9"]);
    comments(&folder.path, "9", &["[stamp] coder round 1"]);
    branch(&folder.path, "9", true);
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "coder", "9", 1);
    works_in_view(&session.view, LONG_QUIET);
    let done = |what: &str| {
        let (out, _, _) = json_of(&folder.path, Some(&state.path), &["9"]);
        let lines = json::lines(&out);
        let line = plan_line(&lines, "9");
        let runs = line.at("running").as_array().unwrap();
        assert_eq!(runs.len(), 1, "{}: {}", what, out);
        let moves = line.at("move").as_str().map(str::to_string);
        (moves, runs[0].at("done") == &Json::Bool(true))
    };
    assert_eq!(done("before the merge"), (Some("agent".to_string()), true));

    git(&folder.path, &["merge", "-q", "--no-edit", "plan-9-work"]);

    let out = status_with_state(&folder.path, &state.path, &["9"]);
    assert!(out.starts_with("Done:\n"), "{}", out);
    assert!(!out.contains("done, waiting for you"), "{}", out);
    assert_eq!(done("after the merge"), (None, false));
}

#[test]
fn test_WB_STATUS_500_a_session_done_and_waiting_is_the_file_session_done_waiting() {
    let folder = set_up_on_main();
    open(&folder.path, &["3"]);
    comments(&folder.path, "3", &["[stamp] planner round 1"]);
    branch(&folder.path, "3", false);
    let state = common::folder();
    let session = session_in_view(&folder.path, &state.path, "planner", "3", 1);
    works_in_view(&session.view, 600);
    let (out, _, run) = json_of(&folder.path, Some(&state.path), &[]);
    assert!(!out.is_empty(), "{}", text(&run.stderr));
    // The quiet grows by the seconds the test takes: it is checked here, and is 600 in the file.
    let lines = json::lines(&out);
    let quiet = plan_line(&lines, "3").at("running").as_array().unwrap()[0]
        .at("quiet")
        .as_u64()
        .unwrap_or_else(|| panic!("no quiet in {}", out));
    assert!((600..900).contains(&quiet), "{}", out);
    let fixed = fixed_for_golden(&folder.path, &out, &[])
        .replace(&state.path.display().to_string(), "<state>")
        .replace(&format!("\"quiet\":{},", quiet), "\"quiet\":600,");
    common::golden::check("status", "session_done_waiting", &fixed);
}

// ---- #650: a round started with no person present ----

/// The stamp of a tester's round 1 started with `--unattended`, as `wb start` writes it since #650: the line `started:`
/// after the others.
const UNATTENDED_TESTER: &str = "[stamp] tester round 1\ntime: 2000-01-01T00:00:00Z\nstarted: unattended\n";

/// The stamp of a coder's round 1 started by a person, with no line `started:`, as every stamp before #650.
const PERSON_CODER: &str = "[stamp] coder round 1\ntime: 2000-01-01T00:00:01Z\n";

/// As `set_up`, with Ada's line of `.watchbill/signers` holding the roles given.
fn set_up_as(roles: &str) -> Folder {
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
    signing_as(&folder.path, roles);
    folder
}

/// The tip of the plan's ref of `plan`.
fn tip_of(folder: &Path, plan: &str) -> String {
    git_text(folder, &["rev-parse", &format!("refs/watchbill/plans/{}", plan)])
        .trim()
        .to_string()
}

/// The rounds of plan `plan` in the JSON form of `wb status`.
fn json_rounds(folder: &Path, plan: &str) -> (Vec<Json>, String) {
    let (out, _, _) = json_of(folder, None, &[]);
    let lines = json::lines(&out);
    let rounds = plan_line(&lines, plan).at("rounds").as_array().unwrap().to_vec();
    (rounds, out)
}

#[test]
fn test_WB_STATUS_391_one_plan_says_unattended_beside_a_round_started_unattended_and_not_beside_a_person_s() {
    let folder = set_up_as("accept,start,answer,unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER, PERSON_CODER]);

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    let tester = session_lines(&out, "  tester round 1");
    assert!(!tester.is_empty(), "{}", out);
    assert!(tester[0].contains("unattended"), "{}", out);
    let coder = session_lines(&out, "  coder round 1");
    assert!(!coder.is_empty(), "{}", out);
    assert!(coder.iter().all(|line| !line.contains("unattended")), "{}", out);
}

#[test]
fn test_WB_STATUS_392_each_round_of_the_json_form_says_started_unattended_or_person() {
    let folder = set_up_as("accept,start,answer,unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER, PERSON_CODER]);

    let (rounds, out) = json_rounds(&folder.path, "1");

    assert_eq!(rounds.len(), 2, "{}", out);
    assert_eq!(rounds[0].at("role").as_str(), Some("tester"), "{}", out);
    assert_eq!(rounds[0].at("started").as_str(), Some("unattended"), "{}", out);
    assert_eq!(rounds[1].at("role").as_str(), Some("coder"), "{}", out);
    assert_eq!(rounds[1].at("started").as_str(), Some("person"), "{}", out);
}

#[test]
fn test_WB_BUILD_410_a_stamp_with_no_line_started_is_read_as_started_person() {
    // A list and a stamp as they were before #650.
    let folder = set_up();
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[PERSON_CODER]);

    let (rounds, out) = json_rounds(&folder.path, "1");

    assert_eq!(rounds.len(), 1, "{}", out);
    assert_eq!(rounds[0].at("started").as_str(), Some("person"), "{}", out);
    let (out, _) = stdout(&folder.path, &["status", "1"]);
    let coder = session_lines(&out, "  coder round 1");
    assert!(!coder.is_empty(), "{}", out);
    assert!(!out.contains("unattended"), "{}", out);
}

#[test]
fn test_WB_BUILD_411_a_stamp_started_unattended_signed_by_a_key_with_start_alone_counts_for_nothing() {
    let folder = set_up();
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER]);

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(out.contains("without the role unattended"), "{}", out);
    assert!(session_lines(&out, "  tester round 1").is_empty(), "{}", out);
}

#[test]
fn test_WB_BUILD_411_a_stamp_started_unattended_its_end_and_its_questions_count_signed_by_a_key_with_unattended_alone()
{
    let folder = set_up_as("accept,answer,unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER]);
    let stamp = tip_of(&folder.path, "1");
    stamps_on_ref(
        &folder.path,
        "1",
        &[
            &format!("[end] {}\nend: completed\nseconds: 42\n", stamp),
            "[questions] 1.tester q1\n\nq1: Which unit?\n",
        ],
    );

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(!out.contains("without the role"), "{}", out);
    assert!(!out.contains("not counted") && !out.starts_with("Not read"), "{}", out);
    assert!(out.contains("[questions] 1.tester q1"), "{}", out);
    let (rounds, out) = json_rounds(&folder.path, "1");
    assert_eq!(rounds.len(), 1, "{}", out);
    assert_eq!(rounds[0].at("end").as_str(), Some("completed"), "{}", out);
    assert_eq!(rounds[0].at("started").as_str(), Some("unattended"), "{}", out);
}

#[test]
fn test_WB_BUILD_411_a_person_s_stamp_signed_by_a_key_with_unattended_alone_counts_for_nothing() {
    let folder = set_up_as("accept,answer,unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[PERSON_CODER]);

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(out.contains("without the role start"), "{}", out);
    assert!(session_lines(&out, "  coder round 1").is_empty(), "{}", out);
}

#[test]
fn test_WB_BUILD_411_the_end_of_an_unattended_session_signed_by_a_key_with_start_alone_counts_for_nothing() {
    // Ada's key signs the unattended stamp; Bob's, which the list holds with `start` alone, signs its end.
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(PATTERNS.as_bytes()).unwrap();
    let mut list = ada_line_with(&folder.path, "accept,answer,unattended");
    list.push_str(&format!(
        "bob@example.org roles=\"start\" {}\n",
        test_public(&folder.path, "bob")
    ));
    put(&folder.path, ".watchbill/signers", &list);
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    signing(&folder.path);
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER]);
    let stamp = tip_of(&folder.path, "1");
    let bob = test_key(&folder.path, "bob");
    git(&folder.path, &["config", "user.signingkey", bob.to_str().unwrap()]);
    stamps_on_ref(
        &folder.path,
        "1",
        &[&format!("[end] {}\nend: completed\nseconds: 42\n", stamp)],
    );

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(out.contains("without the role unattended"), "{}", out);
}

/// As `set_up_as`, with Ada's line holding `ada` and Bob's line `bob` (the review of #749): a person at a laptop and a
/// machine of CI, each with a key of its own. Ada's key signs until `signs` names another.
fn set_up_two(ada: &str, bob: &str) -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(PATTERNS.as_bytes()).unwrap();
    let mut list = ada_line_with(&folder.path, ada);
    list.push_str(&format!(
        "bob@example.org roles=\"{}\" {}\n",
        bob,
        test_public(&folder.path, "bob")
    ));
    put(&folder.path, ".watchbill/signers", &list);
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    signing(&folder.path);
    folder
}

/// Signs the commits put on a plan's ref from now on with the key of the test named `who`.
fn signs(folder: &Path, who: &str) {
    let key = test_key(folder, who);
    git(folder, &["config", "user.signingkey", key.to_str().unwrap()]);
}

/// Whether `wb status <plan>` reads the plan's ref whole: no commit on it is refused.
fn reads(out: &str) -> bool {
    !out.contains("without the role") && !out.contains("not counted") && !out.starts_with("Not read")
}

#[test]
fn test_WB_BUILD_411_a_person_s_questions_count_signed_with_start_after_an_unattended_stamp_of_another_role() {
    // Probe B of the review of #749: two sessions of one plan on two machines. Ada stamps coder round 1, Bob's machine
    // stamps tester round 1 unattended, and then Ada's coder session writes its questions: they are of her session.
    let folder = set_up_two("accept,start,answer", "unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(&folder.path, "1", &[PERSON_CODER]);
    signs(&folder.path, "bob");
    stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER]);
    signs(&folder.path, "ada");
    stamps_on_ref(&folder.path, "1", &["[questions] 1.coder q1\n\nq1: Which unit?\n"]);

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(reads(&out), "{}", out);
    assert!(out.contains("[questions] 1.coder q1"), "{}", out);
}

#[test]
fn test_WB_BUILD_411_an_unattended_session_s_needs_person_counts_signed_with_unattended_after_a_person_s_stamp_of_another_role(
) {
    // The other way round: Bob's machine stamps tester round 1 unattended, Ada stamps coder round 1, and then the
    // tester's session ends needing a person, signed by Bob's key.
    let folder = set_up_two("accept,start,answer", "unattended");
    open(&folder.path, &["1"]);
    signs(&folder.path, "bob");
    stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER]);
    signs(&folder.path, "ada");
    stamps_on_ref(&folder.path, "1", &[PERSON_CODER]);
    signs(&folder.path, "bob");
    stamps_on_ref(
        &folder.path,
        "1",
        &["[needs_person] 1.tester\n\nThe unit is not given.\n"],
    );

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(reads(&out), "{}", out);
}

#[test]
fn test_WB_BUILD_411_the_questions_and_the_needs_person_of_an_unattended_session_signed_with_start_alone_count_for_nothing(
) {
    // The review of #749, f5: as the end of an unattended session, its questions and its needs_person need `unattended`.
    for record in [
        "[questions] 1.tester q1\n\nq1: Which unit?\n",
        "[needs_person] 1.tester\n\nThe unit is not given.\n",
    ] {
        let folder = set_up_two("accept,start,answer", "unattended");
        open(&folder.path, &["1"]);
        signs(&folder.path, "bob");
        stamps_on_ref(&folder.path, "1", &[UNATTENDED_TESTER]);
        signs(&folder.path, "ada");
        stamps_on_ref(&folder.path, "1", &[record]);

        let (out, _) = stdout(&folder.path, &["status", "1"]);

        assert!(out.contains("without the role unattended"), "{}: {}", record, out);
    }
}

/// The fixer's answers of round 1 of plan 1, as `wb start` writes them after a fixer's session (#406).
const FIXER_ANSWERS: &str = "[fixer] 1 round 1\n1.review.f1: reason: the bound is the issue's\n";

#[test]
fn test_WB_BUILD_411_a_fixer_s_answers_signed_with_unattended_alone_count_for_nothing_after_a_person_s_fixer_stamp() {
    // Probe A of the review of #749: `unattended` signs the records of an unattended session alone.
    let folder = set_up_two("accept,start,answer", "unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(
        &folder.path,
        "1",
        &["[stamp] fixer round 1\ntime: 2000-01-01T00:00:02Z\n"],
    );
    signs(&folder.path, "bob");
    stamps_on_ref(&folder.path, "1", &[FIXER_ANSWERS]);

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(out.contains("without the role start"), "{}", out);
    assert!(!reads(&out), "{}", out);
}

#[test]
fn test_WB_BUILD_411_a_fixer_s_answers_after_an_unattended_fixer_stamp_count_with_unattended_or_start_and_with_neither_name_both(
) {
    // Signed by the machine's key of the session, or by a person's at a take-back of its view, they count; signed by a
    // key with neither role, the refusal names both.
    for (who, counts) in [("bob", true), ("ada", true), ("carol", false)] {
        let folder = repository(None);
        git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
        git(&folder.path, &["config", "user.email", "ada@example.org"]);
        git(&folder.path, &["config", "commit.gpgsign", "false"]);
        let run = wb(&folder.path, &["init", "--yes"], "");
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
        file.write_all(PATTERNS.as_bytes()).unwrap();
        let mut list = ada_line_with(&folder.path, "accept,start,answer");
        list.push_str(&format!(
            "bob@example.org roles=\"unattended\" {}\n",
            test_public(&folder.path, "bob")
        ));
        list.push_str(&format!(
            "carol@example.org roles=\"answer\" {}\n",
            test_public(&folder.path, "carol")
        ));
        put(&folder.path, ".watchbill/signers", &list);
        git(&folder.path, &["add", "--", ".watchbill"]);
        git(&folder.path, &["commit", "-q", "-m", "Set up"]);
        signing(&folder.path);
        open(&folder.path, &["1"]);
        signs(&folder.path, "bob");
        stamps_on_ref(
            &folder.path,
            "1",
            &["[stamp] fixer round 1\ntime: 2000-01-01T00:00:02Z\nstarted: unattended\n"],
        );
        signs(&folder.path, who);
        stamps_on_ref(&folder.path, "1", &[FIXER_ANSWERS]);

        let (out, _) = stdout(&folder.path, &["status", "1"]);

        assert_eq!(reads(&out), counts, "{}: {}", who, out);
        if !counts {
            assert!(out.contains("without the role start or unattended"), "{}: {}", who, out);
        }
    }
}

#[test]
fn test_WB_BUILD_411_a_stamp_with_two_lines_started_is_not_as_wb_writes_it() {
    // The review of #749, f3: `started:` is the stamp's last line, and there is one.
    let folder = set_up_as("accept,start,answer,unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(
        &folder.path,
        "1",
        &["[stamp] tester round 1\ntime: 2000-01-01T00:00:00Z\nstarted: unattended\nstarted: person\n"],
    );

    let (out, _) = stdout(&folder.path, &["status", "1"]);

    assert!(out.contains("more than one line started:"), "{}", out);
    assert!(session_lines(&out, "  tester round 1").is_empty(), "{}", out);
}

#[test]
fn test_WB_BUILD_411_the_records_of_an_unattended_session_read_as_not_counted_once_its_plan_is_removed() {
    // The second look of the review of #749, f7: a stamp whose signature holds sets its session's role whatever the tip,
    // so that the questions of an unattended tester and the answers of an unattended fixer, signed by the machine's key
    // with `unattended` alone, read after a person removes the plan as an attended session's records do.
    for (role, record) in [
        ("tester", "[questions] {plan}.tester q1\n\nq1: Which unit?\n"),
        (
            "fixer",
            "[fixer] {plan} round 1\n{plan}.review.f1: reason: the bound is the issue's\n",
        ),
    ] {
        let folder = set_up_two("accept,start,answer", "unattended");
        let plan = plan_named(&folder.path, "54", "The brakes hold.");
        signs(&folder.path, "bob");
        stamps_on_ref(
            &folder.path,
            &plan,
            &[
                &format!(
                    "[stamp] {} round 1\ntime: 2000-01-01T00:00:00Z\nstarted: unattended\n",
                    role
                ),
                &record.replace("{plan}", &plan),
            ],
        );
        signs(&folder.path, "ada");
        let before = wb(&folder.path, &["status", &plan], "");
        assert!(reads(&text(&before.stdout)), "{}: {}", role, text(&before.stdout));
        let removed = wb(&folder.path, &["plan", "remove", &plan], "");
        assert_eq!(code(&removed), Some(0), "{}: {}", role, text(&removed.stderr));

        let (out, _) = stdout(&folder.path, &["status", &plan]);

        assert!(!out.starts_with("Not read"), "{}: {}", role, out);
        assert!(!out.contains("repairs the ref"), "{}: {}", role, out);
        assert!(!out.contains("without the role"), "{}: {}", role, out);
        assert!(
            out.contains("not counted: made under the plan removed in"),
            "{}: {}",
            role,
            out
        );
    }
}

#[test]
fn test_WB_BUILD_410_a_stamp_whose_line_started_unattended_is_not_its_last_is_read_as_started_person() {
    let folder = set_up_as("accept,start,answer,unattended");
    open(&folder.path, &["1"]);
    stamps_on_ref(
        &folder.path,
        "1",
        &["[stamp] tester round 1\nstarted: unattended\ntime: 2000-01-01T00:00:00Z\n"],
    );

    let (rounds, out) = json_rounds(&folder.path, "1");

    assert_eq!(rounds.len(), 1, "{}", out);
    assert_eq!(rounds[0].at("started").as_str(), Some("person"), "{}", out);
}

// ---- WB-STATUS-432 to WB-STATUS-436 (#765): after a review with no must, the next step is the person's merge ----

/// The reviewer's round 1 of #303 that found nothing, as `wb` posts it: its first line names no finding.
const NO_FINDINGS: &str = "[reviewer] 303 round 1\nNo findings.\n";

/// The reviewer's round 1 of #303 that left notes alone.
const NOTES_ALONE: &str =
    "[reviewer] 303 round 1 f1 f2\n1. note A shorter name would read better.\n2. note The test reads well.\n";

/// The reviewer's round 1 of #303 that left a `must` and a note.
const ONE_MUST: &str =
    "[reviewer] 303 round 1 f1 f2\n1. must No test covers a tag.\n2. note A shorter name would read better.\n";

/// The reviewer's round 1 of #303 that left an `open` finding: it counts as a must does.
const ONE_OPEN: &str = "[reviewer] 303 round 1 f1\n1. open The tag is still read from the working tree.\n";

/// Plan 303 accepted, built by the coder's round 1 and reviewed by the reviewer's round 1, which ended with no
/// needs_person, and whose comment on the plan's change, 178, is `review`. No fixer's round has come after it.
fn reviewed_with(folder: &Path, review: &str) {
    open(folder, &["303"]);
    comments(folder, "303", &["[stamp] coder round 1", "[stamp] reviewer round 1"]);
    branch(folder, "303", true);
    end_of_last_stamp(folder, "303");
    change_with(folder, "303", &[review]);
}

/// The words of the fixer's round that `wb status` names for plan 303 after a review with a must.
const FIXER_NEXT: &str = "next: fixer round 1 (wb start fixer 303)";

/// The words of the person's merge that `wb status` names for plan 303 after a review with no must.
const MERGE_NEXT: &str = "next: you (merge #178)";

#[test]
fn test_WB_STATUS_432_after_a_review_with_no_must_the_list_has_the_plan_waiting_for_you_with_the_merge_as_next() {
    for (what, review) in [("no findings", NO_FINDINGS), ("notes alone", NOTES_ALONE)] {
        let folder = set_up_to_start();
        reviewed_with(&folder.path, review);

        let (heading, line) = line_and_heading(&folder.path, "303");

        assert_eq!(heading, "Plans waiting for you:", "{}: {}", what, line);
        assert_eq!(
            line,
            format!("\t303  plan-303-work  #178  reviewed, {}", MERGE_NEXT),
            "{}",
            what
        );
        // No hint to start a role is given for it: neither the fixer nor the planner.
        let (out, status) = stdout(&folder.path, &["status"]);
        assert_eq!(status, Some(0), "{}: {}", what, out);
        assert!(!out.contains("wb start fixer"), "{}: {}", what, out);
        assert!(!out.contains("wb start planner"), "{}: {}", what, out);
    }
}

#[test]
fn test_WB_STATUS_433_after_a_review_with_no_must_wb_status_of_the_plan_names_the_merge_and_no_fixer_round() {
    for (what, review) in [("no findings", NO_FINDINGS), ("notes alone", NOTES_ALONE)] {
        let folder = set_up_to_start();
        reviewed_with(&folder.path, review);

        let (out, status) = stdout(&folder.path, &["status", "303"]);

        assert_eq!(status, Some(0), "{}: {}", what, out);
        assert!(out.contains(MERGE_NEXT), "{}: {}", what, out);
        assert!(!out.contains("fixer round 1"), "{}: {}", what, out);
        assert!(!out.contains("wb start fixer"), "{}: {}", what, out);
        // The line of the review says its count, as WB-STATUS-351 has it.
        assert!(
            out.contains("\nreview round 1: 0 findings open, no fixer round after it\n"),
            "{}: {}",
            what,
            out
        );
    }
}

#[test]
fn test_WB_STATUS_434_after_a_review_with_no_must_the_json_form_gives_the_person_s_move_in_words_it_has() {
    for (what, review) in [("no findings", NO_FINDINGS), ("notes alone", NOTES_ALONE)] {
        let folder = set_up_to_start();
        reviewed_with(&folder.path, review);

        for args in [&[][..], &["303"][..]] {
            let (out, _, run) = json_of(&folder.path, None, args);
            let lines = json::lines(&out);
            let line = plan_line(&lines, "303");

            assert_eq!(line.at("format").as_u64(), Some(1), "{}: {}", what, out);
            assert_eq!(
                line.at("move").as_str(),
                Some("person"),
                "{}: {:?}: {}",
                what,
                args,
                out
            );
            assert_eq!(
                line.at("person_move").as_str(),
                Some("look"),
                "{}: {:?}: {}",
                what,
                args,
                out
            );
            let waits = line.at("waits_for");
            assert_eq!(
                waits.get("role").and_then(Json::as_str),
                Some("person"),
                "{}: {}",
                what,
                out
            );
            assert_eq!(
                waits.get("reason").and_then(Json::as_str),
                Some("look"),
                "{}: {}",
                what,
                out
            );
            assert!(waits.at("name").is_null(), "{}: {}", what, out);
            assert!(text(&run.stderr).is_empty(), "{}: {}", what, text(&run.stderr));
        }
        // The one plan reads the findings: the review gives the count.
        let (out, _, _) = json_of(&folder.path, None, &["303"]);
        let lines = json::lines(&out);
        let review = plan_line(&lines, "303").at("review").clone();
        assert_eq!(review.at("findings_open").as_u64(), Some(0), "{}: {}", what, out);
    }
}

#[test]
fn test_WB_STATUS_435_after_a_review_with_a_must_or_an_open_finding_the_fixer_is_named_as_now_and_with_none_the_merge()
{
    for (what, review) in [("a must", ONE_MUST), ("an open finding", ONE_OPEN)] {
        let folder = set_up_to_start();
        reviewed_with(&folder.path, review);

        let (heading, line) = line_and_heading(&folder.path, "303");
        assert_eq!(heading, "Plans in the flow:", "{}: {}", what, line);
        assert_eq!(
            line,
            format!("\t303  plan-303-work  #178  reviewed, {}", FIXER_NEXT),
            "{}",
            what
        );
        let (out, status) = stdout(&folder.path, &["status", "303"]);
        assert_eq!(status, Some(0), "{}: {}", what, out);
        assert!(out.contains(FIXER_NEXT), "{}: {}", what, out);
        assert!(!out.contains("merge #"), "{}: {}", what, out);
        let (moved, person, waits) = moves_of(&folder.path, "303", &[]);
        assert_eq!(moved.as_str(), Some("agent"), "{}", what);
        assert!(person.is_null(), "{}", what);
        assert_eq!(waits.get("role").and_then(Json::as_str), Some("fixer"), "{}", what);
    }
    // The same plan with no must is the person's: the must alone leads to the fixer.
    let folder = set_up_to_start();
    reviewed_with(&folder.path, NO_FINDINGS);
    let (_, line) = line_and_heading(&folder.path, "303");
    assert!(line.ends_with(MERGE_NEXT), "{}", line);
}

#[test]
fn test_WB_STATUS_436_where_the_findings_cannot_be_read_the_fixer_is_named_as_now_and_the_failure_said() {
    let folder = set_up_to_start();
    reviewed_with(&folder.path, NO_FINDINGS);
    let (out, _) = stdout(&folder.path, &["status", "303"]);
    assert!(out.contains(MERGE_NEXT), "{}", out);

    // `change_comment_bodies` fails: the findings are not read, and nothing changes from before #765.
    fs::remove_file(folder.path.join(".tracker/change-178.bodies")).unwrap();
    let run = wb(&folder.path, &["status", "303"], "");
    let (out, said) = (text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), Some(0), "{}{}", out, said);
    assert!(out.contains(FIXER_NEXT), "{}", out);
    assert!(!out.contains("merge #"), "{}", out);
    let lines: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("wb status: the findings of plan 303 were not read"))
        .collect();
    assert_eq!(lines.len(), 1, "{}", said);
    let (moved, _, waits) = moves_of(&folder.path, "303", &["303"]);
    assert_eq!(moved.as_str(), Some("agent"), "{}", said);
    assert_eq!(waits.get("role").and_then(Json::as_str), Some("fixer"), "{}", said);

    // The plan has no change: the findings are not read, and the fixer is named as before #765.
    fs::remove_file(folder.path.join(".tracker/plan-303-work.change")).unwrap();
    let (out, _) = stdout(&folder.path, &["status", "303"]);
    assert!(out.contains(FIXER_NEXT), "{}", out);
    let (_, line) = line_and_heading(&folder.path, "303");
    assert!(line.ends_with(FIXER_NEXT), "{}", line);
}

#[test]
fn test_WB_STATUS_438_where_no_reviewer_s_comment_of_the_round_is_on_the_change_the_fixer_is_named_as_now() {
    // The same plan with `No findings.` of its round is the person's: a comment of the round found leads to the merge.
    let folder = set_up_to_start();
    reviewed_with(&folder.path, NO_FINDINGS);
    let (_, line) = line_and_heading(&folder.path, "303");
    assert!(line.ends_with(MERGE_NEXT), "{}", line);

    // No comment of the reviewer's round 1 of 303 is on the change: one of another round, one of another plan, and a
    // comment of a person. What the round found is not known, and the fixer is named as before #765.
    let others = [
        "[reviewer] 303 round 2\nNo findings.\n",
        "[reviewer] 304 round 1\nNo findings.\n",
        "Looks good to me.\n",
    ];
    for (what, bodies) in [("no comment", &[][..]), ("others alone", &others[..])] {
        let folder = set_up_to_start();
        reviewed_with(&folder.path, NO_FINDINGS);
        change_with(&folder.path, "303", bodies);

        let (heading, line) = line_and_heading(&folder.path, "303");
        assert_eq!(heading, "Plans in the flow:", "{}: {}", what, line);
        assert!(line.ends_with(FIXER_NEXT), "{}: {}", what, line);
        let (out, status) = stdout(&folder.path, &["status", "303"]);
        assert_eq!(status, Some(0), "{}: {}", what, out);
        assert!(out.contains(FIXER_NEXT), "{}: {}", what, out);
        assert!(!out.contains("merge #"), "{}: {}", what, out);
        let (moved, person, waits) = moves_of(&folder.path, "303", &["303"]);
        assert_eq!(moved.as_str(), Some("agent"), "{}", what);
        assert!(person.is_null(), "{}", what);
        assert_eq!(waits.get("role").and_then(Json::as_str), Some("fixer"), "{}", what);
    }
}

// ---- WB-STATUS-431: the line of a plan shows its name before its 12 hex digits, and a command names it by its name ----

#[test]
fn test_WB_STATUS_431_the_line_of_a_named_plan_shows_its_name_before_its_12_hex_digits() {
    // Plan 54 of `wb plan -b 54`, with no file: as `11-keys  9634eb95c37c  no file` of #757.
    let (folder, plan) = plan_54_no_file();

    let (out, status) = stdout(&folder.path, &["status"]);

    assert_eq!(status, Some(0), "{}", out);
    let line = out
        .lines()
        .find(|line| line.starts_with('\t') && line.contains(&plan[..12]))
        .unwrap_or_else(|| panic!("{} is not listed: {}", &plan[..12], out));
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(words[..2], ["54", &plan[..12]], "{}", line);
    assert!(line.contains("no file"), "{}", line);
}

#[test]
fn test_WB_STATUS_431_a_command_the_status_of_a_named_plan_names_names_it_by_its_name() {
    // Planner round 1 of plan 54 runs: `wb status <plan>` names `wb start planner <plan> --take-back`, by the name.
    let (folder, plan) = plan_54_no_file();
    let state = common::folder();
    let _running = running_session(&state.path, "planner", &plan, 1);

    let out = status_with_state(&folder.path, &state.path, &[&plan]);

    assert!(out.contains("wb start planner 54 --take-back"), "{}", out);
    assert!(!out.contains(&format!("wb start planner {}", plan)), "{}", out);
}

#[test]
fn test_WB_STATUS_431_the_line_of_a_plan_with_no_name_shows_its_12_hex_digits_alone() {
    let folder = set_up_on_main();
    let plan = plan_with_no_name(&folder.path, JOB_54);

    let (out, status) = stdout(&folder.path, &["status"]);

    assert_eq!(status, Some(0), "{}", out);
    let line = out
        .lines()
        .find(|line| line.starts_with('\t') && line.contains(&plan[..12]))
        .unwrap_or_else(|| panic!("{} is not listed: {}", &plan[..12], out));
    assert!(line.starts_with(&format!("\t{}  ", &plan[..12])), "{}", line);
    assert!(line.contains("no file"), "{}", line);
}

#[test]
fn test_WB_STATUS_431_a_command_names_a_plan_by_its_hash_where_a_removed_plan_holds_its_name_too() {
    // Two plans of the name 54, as in WB-JOB-270: the first set aside while the second is opened, then put back and
    // removed. The name is held by two plans, so it names neither, and the command names the plan by its hash.
    let (folder, first) = plan_54_no_file();
    let full = format!("refs/watchbill/plans/{}", first);
    git(&folder.path, &["update-ref", "refs/kept/first", &full]);
    git(&folder.path, &["update-ref", "-d", &full]);
    let plan = plan_named(&folder.path, "54", "The doors close before the train moves.");
    assert_ne!(plan, first);
    git(&folder.path, &["update-ref", &full, "refs/kept/first"]);
    git(&folder.path, &["update-ref", "-d", "refs/kept/first"]);
    let removed = wb(&folder.path, &["plan", "remove", &first], "");
    assert_eq!(
        code(&removed),
        Some(0),
        "{}{}",
        text(&removed.stdout),
        text(&removed.stderr)
    );
    let state = common::folder();
    let _running = running_session(&state.path, "planner", &plan, 1);

    let out = status_with_state(&folder.path, &state.path, &[&plan]);

    assert!(
        out.contains(&format!("wb start planner {} --take-back", plan)),
        "{}",
        out
    );
    // The plan's own hash may begin with 54, so it is taken out before the name is looked for.
    assert!(!out.replace(&plan, "").contains("wb start planner 54"), "{}", out);
}

// ---- #810: a plan with no file or a stale one waits for the planner in the JSON form ----
//
// WB-STATUS-521: `waits_for` names the planner where the plan's own state gives `L`. WB-STATUS-522: the example files
// `no_file` and `stale` of `tests/golden/status/`, and `named_by_its_job` waiting for the planner.

/// The first job of the plan `brakes` of #810.
const BRAKES_FIRST: &str = "Hold the train on a slope of 4 %.";
/// Its second job.
const BRAKES_SECOND: &str = "Release the brake on a command.";

/// The plan of `wb plan -b brakes` of two jobs, with no plan's file: no planner round has come back. Its hash.
fn two_jobs_no_file(folder: &Path) -> String {
    taken_in(folder, "brakes", BRAKES_FIRST);
    taken_in(folder, "brakes", BRAKES_SECOND);
    plan_hash_of(folder, "brakes")
}

/// The plan of `wb plan -b brakes` of two jobs, whose planner round 1 wrote its file when it held the first job alone:
/// the second, taken in after, makes the file stale. Its hash.
fn two_jobs_stale(folder: &Path) -> String {
    taken_in(folder, "brakes", BRAKES_FIRST);
    let plan = plan_hash_of(folder, "brakes");
    stamps_on_ref(folder, &plan, &["[stamp] planner round 1"]);
    file_on_ref(folder, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    taken_in(folder, "brakes", BRAKES_SECOND);
    plan
}

/// The line of `plan` in the long form of the list, which must end with 0.
fn long_line_of(folder: &Path, plan: &str) -> (String, String) {
    let (out, status) = stdout(folder, &["status"]);
    assert_eq!(status, Some(0), "{}", out);
    let line = out
        .lines()
        .find(|line| line.starts_with('\t') && line.contains(&plan[..12]))
        .unwrap_or_else(|| panic!("{} is not listed: {}", &plan[..12], out))
        .to_string();
    (out, line)
}

/// Checks the JSON line of `plan`, in the list and for the one plan: the person looks, and the plan waits for the
/// planner (WB-STATUS-521).
fn waits_for_the_planner(folder: &Path, plan: &str, what: &str) {
    for args in [&[][..], &[plan][..]] {
        let (out, _, run) = json_of(folder, None, args);
        let lines = json::lines(&out);
        let line = plan_line(&lines, plan);
        assert_eq!(line.at("format").as_u64(), Some(1), "{}: {}", what, out);
        assert_eq!(
            line.at("move").as_str(),
            Some("person"),
            "{}: {:?}: {}",
            what,
            args,
            out
        );
        assert_eq!(
            line.at("person_move").as_str(),
            Some("look"),
            "{}: {:?}: {}",
            what,
            args,
            out
        );
        let waits = line.at("waits_for");
        assert_eq!(
            waits.get("role").and_then(Json::as_str),
            Some("planner"),
            "{}: {:?}: {}",
            what,
            args,
            out
        );
        assert_eq!(
            waits.get("reason").and_then(Json::as_str),
            Some("look"),
            "{}: {:?}: {}",
            what,
            args,
            out
        );
        assert!(waits.at("name").is_null(), "{}: {:?}: {}", what, args, out);
        assert_eq!(waits.keys(), ["role", "reason", "name"], "{}: {}", what, out);
        assert!(text(&run.stderr).is_empty(), "{}: {}", what, text(&run.stderr));
    }
}

#[test]
fn test_WB_STATUS_521_a_named_plan_of_two_jobs_with_no_file_waits_for_the_planner_in_the_json_form() {
    let folder = set_up_on_main();
    let plan = two_jobs_no_file(&folder.path);

    // The text form is unchanged: the plan waits for you, with the hint to start the planner.
    let (out, line) = long_line_of(&folder.path, &plan);
    assert!(line.contains("no file"), "{}", out);
    assert!(out.contains("Plans waiting for you:"), "{}", out);
    assert!(
        out.contains("(use \"wb start planner <plan>...\" to plan it)"),
        "{}",
        out
    );

    waits_for_the_planner(&folder.path, &plan, "no file");
}

#[test]
fn test_WB_STATUS_521_a_named_plan_of_two_jobs_with_a_stale_file_waits_for_the_planner_in_the_json_form() {
    let folder = set_up_on_main();
    let plan = two_jobs_stale(&folder.path);

    // The plan is stale, and the text form is unchanged: it waits for you, with the hint to start the planner.
    let (out, line) = long_line_of(&folder.path, &plan);
    assert!(line.contains("stale"), "{}", out);
    assert!(out.contains("Plans waiting for you:"), "{}", out);
    assert!(
        out.contains("(use \"wb start planner <plan>...\" to plan it)"),
        "{}",
        out
    );

    waits_for_the_planner(&folder.path, &plan, "stale");
}

// The other side of the row: an `L` that the plan's state does not give keeps `waits_for` as it is. These tests cannot be
// red before the code: they hold what is there now. Each plan is also stale or has no file, so that it is the guard of
// `planner_to_look` for its case, not the plan's state, that keeps the person.
#[test]
fn test_WB_STATUS_521_a_plan_whose_answers_are_not_folded_in_keeps_waits_for_the_person_to_look() {
    let folder = set_up_on_main();
    // As #661: planner round 1 writes the file with a question and asks it, and it is answered; no planner round has
    // folded the answer in. A second job taken in after makes the file stale too.
    let plan = plan_named(&folder.path, "54", JOB_54);
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 1"]);
    let file = BARE_ISSUE.replace("{issue}", &plan).replace(
        "questions: []\n",
        &format!("questions:\n  - '{}.q1: Which one?'\n", plan),
    );
    file_on_ref(&folder.path, &plan, &file);
    stamps_on_ref(
        &folder.path,
        &plan,
        &[
            &format!("[questions] {} q1\n\nq1: Which one?\n", plan),
            &format!("[answers] {} q1\n\nq1: 1\n", plan),
        ],
    );
    assert_eq!(plan_named(&folder.path, "54", "A second job of 54."), plan);
    let (out, line) = long_line_of(&folder.path, &plan);
    assert!(line.contains("stale"), "{}", out);
    assert!(
        out.contains("(use \"wb start planner <plan>\" to fold in the answers)"),
        "{}",
        out
    );

    for args in [&[][..], &[plan.as_str()][..]] {
        let (out, _, _) = json_of(&folder.path, None, args);
        let lines = json::lines(&out);
        let line = plan_line(&lines, &plan);
        assert_eq!(line.at("move").as_str(), Some("person"), "{:?}: {}", args, out);
        assert_eq!(line.at("person_move").as_str(), Some("look"), "{:?}: {}", args, out);
        assert_eq!(waits(line), (Some("person"), Some("look")), "{:?}: {}", args, out);
        assert!(line.at("waits_for").at("name").is_null(), "{:?}: {}", args, out);
    }
}

#[test]
fn test_WB_STATUS_521_a_plan_reviewed_with_nothing_to_fix_and_then_stale_keeps_waits_for_the_person_to_look() {
    let folder = set_up_to_start();
    // A plan of `wb plan` accepted, built by the coder's round 1 and reviewed by the reviewer's round 1, which left
    // nothing to fix on the change (#765).
    taken_in(&folder.path, "brakes", BRAKES_FIRST);
    let plan = plan_hash_of(&folder.path, "brakes");
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 1"]);
    end_of_last_stamp(&folder.path, &plan);
    file_on_ref(&folder.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    let run = wb(&folder.path, &["accept", "--no-commit", "--", &plan], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    stamps_on_ref(
        &folder.path,
        &plan,
        &["[stamp] coder round 1", "[stamp] reviewer round 1"],
    );
    end_of_last_stamp(&folder.path, &plan);
    open(&folder.path, &["brakes"]);
    let review = |on: &str| format!("[reviewer] {} round 1\nNothing to fix.\n", on);
    change_with(&folder.path, "brakes", &[&review(&plan), &review("brakes")]);
    // A second job taken in after the review makes the plan's file stale.
    taken_in(&folder.path, "brakes", BRAKES_SECOND);
    let (out, line) = long_line_of(&folder.path, &plan);
    assert!(line.contains("stale"), "{}", out);

    for args in [&[][..], &[plan.as_str()][..]] {
        let (out, _, _) = json_of(&folder.path, None, args);
        let lines = json::lines(&out);
        let line = plan_line(&lines, &plan);
        assert_eq!(line.at("move").as_str(), Some("person"), "{:?}: {}", args, out);
        assert_eq!(line.at("person_move").as_str(), Some("look"), "{:?}: {}", args, out);
        assert_eq!(waits(line), (Some("person"), Some("look")), "{:?}: {}", args, out);
        assert!(line.at("waits_for").at("name").is_null(), "{:?}: {}", args, out);
    }
}

#[test]
fn test_WB_STATUS_521_a_plan_not_of_wb_plan_with_no_file_yet_keeps_waits_for_the_person_to_look() {
    // WB-STATUS-105: a job begun by `wb start` with no plan's file yet, of no plan of `wb plan`.
    let folder = started_without_file();
    for args in [&[][..], &["7"][..]] {
        let (out, _, _) = json_of(&folder.path, None, args);
        let lines = json::lines(&out);
        let line = plan_line(&lines, "7");
        assert_eq!(line.at("move").as_str(), Some("person"), "{:?}: {}", args, out);
        assert_eq!(line.at("person_move").as_str(), Some("look"), "{:?}: {}", args, out);
        assert_eq!(waits(line), (Some("person"), Some("look")), "{:?}: {}", args, out);
        assert!(line.at("waits_for").at("name").is_null(), "{:?}: {}", args, out);
    }
}

#[test]
fn test_WB_STATUS_522_a_named_plan_of_two_jobs_with_no_file_is_the_file_no_file() {
    let folder = set_up_on_main();
    let plan = two_jobs_no_file(&folder.path);
    golden_status_fixed(&folder, None, "no_file", &[(plan, "<plan>")]);
}

#[test]
fn test_WB_STATUS_522_a_named_plan_of_two_jobs_with_a_stale_file_is_the_file_stale() {
    let folder = set_up_on_main();
    let plan = two_jobs_stale(&folder.path);
    golden_status_fixed(&folder, None, "stale", &[(plan, "<plan>")]);
}

// ---- #773: the JSON form of `wb status` gives a plan's name ----
//
// WB-STATUS-488: each plan's line holds `name` after `number`, the name the long form shows (WB-STATUS-431) or null.
// WB-STATUS-489: the example file `named.json`, and `name` in every file of `tests/golden/status/`. WB-STATUS-490: the
// short form and `--porcelain` of a named plan are as they were.

/// The text of the one job of the plan `ring-clear`.
const RING_CLEAR_JOB: &str = "Brake on a command.";

/// The plan of `wb plan -b ring-clear` of one job, which its planner's round 1 read and whose tester's round 1 ended
/// `completed`, with its branch `plan-ring-clear` and its file accepted: the coder is next. Its hash.
fn ring_clear_tested(folder: &Path) -> String {
    let plan = plan_named(folder, "ring-clear", RING_CLEAR_JOB);
    rounds_ended(folder, &plan, "planner", &[Some("completed")]);
    rounds_ended(folder, &plan, "tester", &[Some("completed")]);
    branch_as(folder, &plan, RING_CLEAR_BRANCH, true);
    plan
}

/// The branch of the plan `ring-clear`: the pattern `plan-{plan}` with the plan's name (`plan::branch_word`).
const RING_CLEAR_BRANCH: &str = "plan-ring-clear";

/// The line of `plan` in `wb status --format json` with `args`, which must end with 0 and say nothing on standard error.
fn json_line_of(folder: &Path, state: Option<&Path>, args: &[&str], plan: &str) -> (Json, String) {
    let (out, status, run) = json_of(folder, state, args);
    assert_eq!(status, Some(0), "{:?}: {}{}", args, out, text(&run.stderr));
    let lines = json::lines(&out);
    (plan_line(&lines, plan).clone(), out)
}

/// The keys of a plan's line hold `name` right after `number`.
fn name_after_number(line: &Json) -> bool {
    let keys = line.keys();
    let number = keys.iter().position(|key| *key == "number");
    number.is_some_and(|at| keys.get(at + 1) == Some(&"name"))
}

#[test]
fn test_WB_STATUS_488_a_named_plans_json_line_holds_its_name_right_after_number() {
    let (folder, plan) = plan_54_no_file();
    for args in [&[][..], &[plan.as_str()][..]] {
        let (line, out) = json_line_of(&folder.path, None, args, &plan);
        assert_eq!(
            line.get("name").and_then(Json::as_str),
            Some("54"),
            "{:?}: {}",
            args,
            out
        );
        assert!(name_after_number(&line), "{:?}: {}", args, out);
        assert_eq!(line.at("format").as_u64(), Some(1), "{:?}: {}", args, out);
    }
}

#[test]
fn test_WB_STATUS_488_a_plan_with_no_name_holds_name_null_right_after_number() {
    let folder = set_up_on_main();
    let plan = plan_with_no_name(&folder.path, JOB_54);
    for args in [&[][..], &[plan.as_str()][..]] {
        let (line, out) = json_line_of(&folder.path, None, args, &plan);
        let name = line.get("name").unwrap_or_else(|| panic!("no name in {}", out));
        assert!(name.is_null(), "{:?}: {}", args, out);
        assert!(name_after_number(&line), "{:?}: {}", args, out);
    }
    // A plan of an issue, as before #521, has no name either.
    let folder = set_up_on_main();
    open(&folder.path, &["183"]);
    comments(&folder.path, "183", &["[stamp] tester round 1"]);
    branch(&folder.path, "183", true);
    for args in [&[][..], &["183"][..]] {
        let (line, out) = json_line_of(&folder.path, None, args, "183");
        assert!(line.get("name").is_some_and(Json::is_null), "{:?}: {}", args, out);
        assert!(name_after_number(&line), "{:?}: {}", args, out);
    }
}

#[test]
fn test_WB_STATUS_488_a_plan_whose_name_a_removed_plan_holds_too_gives_the_name_its_line_shows() {
    // As the case of WB-STATUS-431: two plans of the name 54, the first removed. The long form's line shows the name
    // before the 12 hex digits, and only the command it names for the plan names it by its hash. `name` is what the
    // line shows (reading of #773): 54.
    let (folder, first) = plan_54_no_file();
    let full = format!("refs/watchbill/plans/{}", first);
    git(&folder.path, &["update-ref", "refs/kept/first", &full]);
    git(&folder.path, &["update-ref", "-d", &full]);
    let plan = plan_named(&folder.path, "54", "The doors close before the train moves.");
    assert_ne!(plan, first);
    git(&folder.path, &["update-ref", &full, "refs/kept/first"]);
    git(&folder.path, &["update-ref", "-d", "refs/kept/first"]);
    let removed = wb(&folder.path, &["plan", "remove", &first], "");
    assert_eq!(
        code(&removed),
        Some(0),
        "{}{}",
        text(&removed.stdout),
        text(&removed.stderr)
    );

    let (out, line) = long_line_of(&folder.path, &plan);
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(words[..2], ["54", &plan[..12]], "{}", out);
    for args in [&[][..], &[plan.as_str()][..]] {
        let (line, out) = json_line_of(&folder.path, None, args, &plan);
        assert_eq!(
            line.get("name").and_then(Json::as_str),
            Some("54"),
            "{:?}: {}",
            args,
            out
        );
        assert!(name_after_number(&line), "{:?}: {}", args, out);
    }
}

#[test]
fn test_WB_STATUS_489_a_named_plan_is_the_file_named() {
    let folder = set_up_on_main();
    let plan = ring_clear_tested(&folder.path);
    let state = common::folder();
    golden_status_fixed(
        &folder,
        Some(&state.path),
        "named",
        &[(state.path.display().to_string(), "<state>"), (plan, "<plan>")],
    );
}

#[test]
fn test_WB_STATUS_489_every_example_file_of_status_gives_name_right_after_number_on_each_plans_line() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/status");
    let mut cases: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    cases.sort();
    assert!(cases.iter().any(|case| case == "named"), "{:?}", cases);
    let mut lines = 0;
    for case in &cases {
        for line in golden_plan_lines(case) {
            assert!(name_after_number(&line), "{}: {:?}", case, line.keys());
            let name = line.at("name");
            assert!(name.is_null() || name.as_str().is_some(), "{}: {:?}", case, name);
            lines += 1;
        }
    }
    assert!(lines >= GOLDEN_PLANS.len(), "{} lines of a plan", lines);
}

#[test]
fn test_WB_STATUS_490_the_short_form_and_porcelain_of_a_named_plan_are_as_they_were() {
    // The short form names a plan by the word it had before #757 and its branch, with no name of its own: the
    // same lines for `-s` and `--porcelain`, in the list and for the one plan.
    let folder = set_up_on_main();
    let plan = ring_clear_tested(&folder.path);
    let branch = RING_CLEAR_BRANCH;
    for args in [&[][..], &[plan.as_str()][..]] {
        let short: Vec<&str> = ["-s"].iter().copied().chain(args.iter().copied()).collect();
        let porcelain: Vec<&str> = ["--porcelain"].iter().copied().chain(args.iter().copied()).collect();
        let (out, status) = said(&folder.path, &short);
        assert_eq!(status, Some(0), "{:?}: {}", args, out);
        assert_eq!(said(&folder.path, &porcelain).0, out, "{:?}", args);
        let line = out
            .lines()
            .find(|line| line.ends_with(&format!(" {}", branch)))
            .unwrap_or_else(|| panic!("{:?}: the plan is not listed: {}", args, out));
        let words: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(words.len(), 3, "{:?}: {}", args, line);
        assert!(plan.starts_with(words[1]), "{:?}: {}", args, line);
        assert!(!words.contains(&"ring-clear"), "{:?}: {}", args, line);
    }
}

// ---- #732 (WB-ANSWER-261, WB-ANSWER-262): a question the person asked back waits for the role that asked it ----
//
// The ask-backs of these tests are typed at `wb answer`, so that `wb status` reads what `wb answer` writes.

/// Plan 54, accepted, with its rounds and its questions on its ref: one of `role` where it is the planner, else two.
fn asked_by(role: &str) -> Folder {
    let folder = set_up();
    open(&folder.path, &["54"]);
    comments(&folder.path, "54", &[]);
    branch(&folder.path, "54", true);
    let stamp = format!("[stamp] {} round 1", role);
    let asked = match role {
        "planner" => "[questions] 54 q1\n\nq1: Which brake?\n".to_string(),
        _ => format!("[questions] 54.{} q1 q2\n\nq1: Which brake?\n<details>\n\n1. (coder) The front brake.\n\n</details>\n\nq2: Which unit?\n<details>\n\n1. (coder) The metre.\n\n</details>\n", role),
    };
    stamps_on_ref(&folder.path, "54", &[&stamp, &asked]);
    folder
}

/// `wb answer <plan>` with what a person types, ended with 0.
fn typed_at_answer(folder: &Path, plan: &str, typed: &str) {
    let run = wb(folder, &["answer", plan], typed);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
}

/// The line of `plan` in the JSON form waits for `role` to answer an ask-back to the question `name`, and for no person.
fn waits_to_answer(folder: &Path, plan: &str, role: &str, name: &str) {
    for args in [&[][..], &[plan]] {
        let (out, _, _) = json_of(folder, None, args);
        let lines = json::lines(&out);
        let line = plan_line(&lines, plan);
        assert_eq!(line.at("move").as_str(), Some("agent"), "{}", out);
        assert!(line.at("person_move").is_null(), "{}", out);
        let waits = line.at("waits_for");
        assert_eq!(waits.keys(), ["role", "reason", "name"], "{}", out);
        assert_eq!(waits.at("role").as_str(), Some(role), "{}", out);
        assert_eq!(waits.at("reason").as_str(), Some("answer"), "{}", out);
        assert_eq!(waits.at("name").as_str(), Some(name), "{}", out);
        // The question is open still.
        assert!(line.at("questions").strings().contains(&name), "{}", out);
        assert!(!line.at("answered").strings().contains(&name), "{}", out);
    }
}

#[test]
fn test_WB_ANSWER_261_a_question_asked_back_waits_for_the_role_that_asked_it_and_not_for_a_person() {
    for (role, name, typed) in [
        ("planner", "54.q1", "? which train\n"),
        ("tester", "54.tester.q2", "1\n? which train\n"),
    ] {
        let folder = asked_by(role);
        let (out, _) = stdout(&folder.path, &["status"]);
        assert!(out.contains("Plans waiting for you:\n"), "{}", out);
        let (before, _, _) = json_of(&folder.path, None, &["54"]);

        typed_at_answer(&folder.path, "54", typed);

        let (out, _) = stdout(&folder.path, &["status", "54"]);
        assert!(out.contains(&format!("\nwaits for: {} ({})\n", role, name)), "{}", out);
        assert!(out.contains(&format!("\nquestions open: {}\n", name)), "{}", out);
        waits_to_answer(&folder.path, "54", role, name);
        // The list puts it under no heading of the person's.
        let (out, _) = stdout(&folder.path, &["status"]);
        assert!(out.contains("54") && !out.contains("Plans waiting for you:"), "{}", out);
        // No field is added to the line of the plan.
        let (after, _, _) = json_of(&folder.path, None, &["54"]);
        let keys = |out: &str| -> Vec<String> {
            plan_line(&json::lines(out), "54")
                .keys()
                .iter()
                .map(|key| key.to_string())
                .collect()
        };
        assert_eq!(keys(&after), keys(&before), "{}", after);
    }
}

#[test]
fn test_WB_ANSWER_261_the_ask_back_comes_before_an_answer_of_the_same_run_that_waits_for_another_role() {
    let folder = asked_by("tester");
    typed_at_answer(&folder.path, "54", "? which train\n1\n");
    waits_to_answer(&folder.path, "54", "tester", "54.tester.q1");
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(out.contains("\nwaits for: tester (54.tester.q1)\n"), "{}", out);
    assert!(!out.contains("waits for: coder"), "{}", out);
}

#[test]
fn test_WB_ANSWER_261_an_answer_after_the_ask_back_ends_the_wait_for_the_role_that_asked() {
    let folder = asked_by("tester");
    typed_at_answer(&folder.path, "54", "1\n? which train\n");
    waits_to_answer(&folder.path, "54", "tester", "54.tester.q2");
    typed_at_answer(&folder.path, "54", "1\n");
    let (out, _) = stdout(&folder.path, &["status", "54"]);
    assert!(out.contains("\nwaits for: coder (54.tester.q2)\n"), "{}", out);
    assert!(!out.contains("questions open: "), "{}", out);
}

#[test]
fn test_WB_ANSWER_261_a_round_that_does_not_ask_again_leaves_the_plan_waiting_for_its_role() {
    let folder = asked_by("tester");
    typed_at_answer(&folder.path, "54", "1\n? which train\n");
    stamps_on_ref(&folder.path, "54", &["[stamp] tester round 2"]);
    waits_to_answer(&folder.path, "54", "tester", "54.tester.q2");
}

#[test]
fn test_WB_ANSWER_261_a_plan_of_wb_plan_whose_file_is_not_accepted_waits_for_the_planner_too() {
    let folder = set_up();
    let plan = plan_named(&folder.path, "brakes", "The brakes hold the train.");
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 1"]);
    let question = format!("questions:\n  - |\n    {}.q1: Which brake?\n", plan);
    file_on_ref(
        &folder.path,
        &plan,
        &BARE_ISSUE
            .replace("{issue}", &plan)
            .replace("questions: []\n", &question),
    );
    stamps_on_ref(
        &folder.path,
        &plan,
        &[&format!("[questions] {} q1\n\nq1: Which brake?\n", plan)],
    );
    typed_at_answer(&folder.path, &plan, "? which train\n");
    waits_to_answer(&folder.path, &plan, "planner", &format!("{}.q1", plan));
}

#[test]
fn test_WB_ANSWER_261_the_ask_back_comes_before_a_needs_person_and_after_a_session_that_runs() {
    // The fixer's round cannot start, as no reviewer's round counts: the line says the needs_person in its place.
    for (role, name, typed, last) in [
        (
            "planner",
            "54.q1",
            "? which train\n",
            "next: planner round 2 (wb start planner 54)",
        ),
        (
            "fixer",
            "54.fixer.q2",
            "1\n? which train\n",
            "needs a person (fixer round 1: wb status 54)",
        ),
    ] {
        let folder = asked_by(role);
        typed_at_answer(&folder.path, "54", typed);
        let state = common::folder();

        // With no needs_person, the move is an agent's: a session that runs leaves the line as it is (WB-STATUS-369).
        {
            let _running = running_session(&state.path, role, "54", 2);
            let out = status_with_state(&folder.path, &state.path, &[]);
            let (heading, line) = heading_and_line(&out, "54");
            assert_eq!(heading, "Plans in the flow:", "{}", out);
            assert!(!line.contains("running:") && !line.contains("next:"), "{}", out);
            let (json, _, _) = json_of(&folder.path, Some(&state.path), &[]);
            assert_eq!(
                waits(plan_line(&json::lines(&json), "54")),
                (Some(role), None),
                "{}",
                json
            );
        }

        let who = if role == "planner" {
            "54".to_string()
        } else {
            format!("54.{}", role)
        };
        let reason = format!("[needs_person] {}\n\nThe brake is not there.\n", who);
        stamps_on_ref(&folder.path, "54", &[&reason]);
        waits_to_answer(&folder.path, "54", role, name);
        let (out, _) = stdout(&folder.path, &["status"]);
        let (heading, line) = heading_and_line(&out, "54");
        assert_eq!(heading, "Plans in the flow:", "{}", out);
        assert!(line.ends_with(last), "{}", out);

        // The session that runs is said where it holds the needs_person back.
        let state = common::folder();
        let _running = running_session(&state.path, role, "54", 2);
        let out = status_with_state(&folder.path, &state.path, &[]);
        let (_, line) = heading_and_line(&out, "54");
        assert!(line.ends_with(&format!("running: {} round 2", role)), "{}", out);
    }
}

#[test]
fn test_WB_ANSWER_262_status_counts_the_question_that_another_replaces_no_more() {
    for role in ["planner", "tester"] {
        let folder = asked_by(role);
        let (prefix, old, new, typed) = match role {
            "planner" => ("54", "q1", "q2", "? which train\n"),
            _ => ("54.tester", "q2", "q3", "1\n? which train\n"),
        };
        typed_at_answer(&folder.path, "54", typed);
        stamps_on_ref(
            &folder.path,
            "54",
            &[
                &format!("[stamp] {} round 2", role),
                &format!(
                    "[questions] {} {}\n\n{}: Decide: the front brake, or both?\n<details>\n\nreplaces: {}\n\nWhy it comes up: you asked which train. Every one.\n\n</details>\n",
                    prefix, new, new, old
                ),
            ],
        );
        let name = format!("{}.{}", prefix, new);
        let (out, _) = stdout(&folder.path, &["status", "54"]);
        assert!(out.contains(&format!("\nquestions open: {}\n", name)), "{}", out);
        // The ask-back has its answer, the new question, which is the person's.
        let (out, _, _) = json_of(&folder.path, None, &["54"]);
        let lines = json::lines(&out);
        let line = plan_line(&lines, "54");
        assert_eq!(line.at("questions").strings(), [name.as_str()], "{}", out);
        assert_eq!(line.at("move").as_str(), Some("person"), "{}", out);
        assert_eq!(waits(line), (Some("person"), Some("question")), "{}", out);
        assert_eq!(line.at("waits_for").at("name").as_str(), Some(name.as_str()), "{}", out);
    }
}
