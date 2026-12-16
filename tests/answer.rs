//! `wb answer` (#145): the open questions of a plan shown in full in the terminal, one at a time, and the answers
//! written as one signed commit per role on the plan's ref (#238). It is run as a person runs it, in a repository made
//! for the test, with what a person types on standard input. Since #659 the questions and answers are read from the
//! plan's ref alone, and nothing is posted: the patterns of `watchbill.yml` are still set up, as small commands over
//! files of a folder `.tracker/` that git does not see (stand-ins, never the network), so that a test sees that none
//! is run.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The stand-in that posts: each comment is kept whole in a file of its own, `.tracker/posted-<on>-<n>`, and
/// it says on standard error that it posted.
const POST: &str =
    "n=$(ls .tracker | grep -c \"^posted-$1-\")\ncat > \".tracker/posted-$1-$n\"\necho \"POSTED $1\" >&2\n";

/// A repository set up by `wb init --yes`, with the stand-in patterns and a folder `.tracker/` that git ignores.
fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let patterns = "issue_comment_bodies: \"cat .tracker/{issue}.bodies\"
issue_comment: \"sh .tracker/post.sh {issue}\"
change_comment_bodies: \"cat .tracker/change-{change}.bodies\"
change_comment: \"sh .tracker/post.sh change-{change}\"
";
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(patterns.as_bytes()).unwrap();
    put(&folder.path, ".git/info/exclude", ".tracker/\n");
    put(&folder.path, ".tracker/post.sh", POST);
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    // Since #659 the questions and answers are commits on the plan's ref alone, signed: Ada's key holds the roles.
    git(&folder.path, &["branch", "-M", "main"]);
    signing_as(&folder.path, "accept,start,answer");
    folder
}

/// Whether a comment of a test is a commit `wb` writes on a plan's ref: a stamp, a marker, a question or an answer.
fn on_the_ref(body: &str) -> bool {
    ["[stamp] ", "[revert] ", "[questions] ", "[answers] "]
        .iter()
        .any(|start| body.starts_with(start))
}

/// The comments of a test, put where `wb` reads them since #659: each stamp, marker, question and answer as a commit on
/// the plan's ref of `on`, in order, a question or an answer in the form `wb` writes it (its first line, the header, an
/// empty line, the rest); any other comment, as a form of revision 0.0.8, on the tracker, where `wb` reads nothing of
/// it. The tip of the ref is kept, so that `posted` reads what `wb answer` wrote after it.
fn bodies(folder: &Path, on: &str, all: &[&str]) {
    let commits: Vec<String> = all
        .iter()
        .filter(|body| on_the_ref(body))
        .map(|body| match body.split_once('\n') {
            Some((first, rest)) if !body.starts_with("[stamp] ") && !body.starts_with("[revert] ") => {
                format!("{}\n\n{}", first, rest.trim_start_matches('\n'))
            }
            _ => body.to_string(),
        })
        .collect();
    let commits: Vec<&str> = commits.iter().map(String::as_str).collect();
    stamps_on_ref(folder, on, &commits);
    let tip = git_text(
        folder,
        &["rev-parse", "-q", "--verify", &format!("refs/watchbill/plans/{}", on)],
    )
    .unwrap_or_default();
    tracker_bodies(
        folder,
        on,
        &all.iter().copied().filter(|body| !on_the_ref(body)).collect::<Vec<_>>(),
    );
    fs::write(folder.join(".tracker").join(format!("tip-{}", on)), tip.trim()).unwrap();
}

/// The whole comments of an issue (or `change-<n>`), as `issue_comment_bodies` prints them: each body and a NUL
/// byte. After every second one a line break follows, as `gh --jq` prints one.
fn tracker_bodies(folder: &Path, on: &str, all: &[&str]) {
    let mut bytes: Vec<u8> = Vec::new();
    for (at, body) in all.iter().enumerate() {
        bytes.extend_from_slice(body.as_bytes());
        bytes.push(0);
        if at % 2 == 1 {
            bytes.push(b'\n');
        }
    }
    fs::create_dir_all(folder.join(".tracker")).unwrap();
    fs::write(folder.join(".tracker").join(format!("{}.bodies", on)), bytes).unwrap();
}

/// What `wb answer` wrote on the plan's ref of `on` since `bodies` set it up, each commit in the form of its copy (its first
/// line, then what follows its header), in the order written: since #659 the answers are these commits, and nothing is
/// posted. Anything the stand-in that posts kept is among them too, so that a test that finds none finds no post either.
fn posted(folder: &Path, on: &str) -> Vec<String> {
    let mut found = Vec::new();
    let full = format!("refs/watchbill/plans/{}", on);
    let since = fs::read_to_string(folder.join(".tracker").join(format!("tip-{}", on))).unwrap_or_default();
    let range = if since.is_empty() {
        full.clone()
    } else {
        format!("{}..{}", since, full)
    };
    let listed = git_text(folder, &["rev-list", "--reverse", &range]).unwrap_or_default();
    for commit in listed.lines().filter(|line| !line.is_empty()) {
        let raw = git_text(folder, &["cat-file", "commit", commit]).unwrap_or_default();
        let message = raw.split_once("\n\n").map(|(_, message)| message).unwrap_or("");
        let (first, rest) = message.split_once('\n').unwrap_or((message, ""));
        let body = rest.split_once("\n\n").map(|(_, body)| body).unwrap_or("");
        // `git_text` trims the last line break, which every message of `wb` ends with.
        found.push(if body.is_empty() {
            format!("{}\n", first)
        } else {
            format!("{}\n{}\n", first, body)
        });
    }
    for n in 0.. {
        match fs::read_to_string(folder.join(".tracker").join(format!("posted-{}-{}", on, n))) {
            Ok(body) => found.push(body),
            Err(_) => break,
        }
    }
    found
}

/// Two questions of the planner, in one comment, each changing the plan's file.
const PLANNER: &str = "[questions] 175 q1 q2
q1: Which name does the event use for where its task came from?
<details>

Why it matters: the name goes into the schema of every event.

1. `task_from`, with the values `env` and `branch`.
2. Another name.

Suggested: 1, because it is the issue's own example.

changes the plan's file: yes

</details>

q2: How is an event with no source read?
<details>

Why it matters: every older event has none.

1. As named by the session.
2. As from the branch.

Suggested: 2, because the branch is newer.

changes the plan's file: yes

</details>
";

/// One question of the tester, which does not change the plan's file.
const TESTER: &str = "[questions] 175.tester q1
q1: Is a clause with no test the tester may write left without one?
<details>

Why it matters: nothing fails if the clause breaks.

1. Let the tester read the two files of tests.
2. Leave the clause without a test.

Suggested: 1, because the clause needs a check.

changes the plan's file: no

</details>
";

const STAMP: &str = "[stamp] tester round 1\nrole: tester\nmodel: claude-opus-5-5\n";

/// Issue 175 with the questions of two roles, and a stamp between them.
fn two_roles() -> Folder {
    let folder = set_up();
    bodies(&folder.path, "175", &[PLANNER, STAMP, TESTER]);
    folder
}

fn answer(folder: &Path, args: &[&str], typed: &str) -> std::process::Output {
    let mut all = vec!["answer"];
    all.extend(args);
    wb(folder, &all, typed)
}

// ---- WB-ANSWER-2: Enter, a number and words ----

#[test]
fn test_WB_ANSWER_2_enter_takes_the_suggestion_a_number_that_choice_and_other_text_the_words() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175"], "\n1\nonly for the first command\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        [
            "[answers] 175 q1 q2\nq1: 1\nq2: 1\n",
            "[answers] 175.tester q1\nq1: only for the first command\n"
        ]
    );
}

#[test]
fn test_WB_ANSWER_2_text_that_starts_with_a_number_is_words() {
    let folder = set_up();
    bodies(&folder.path, "175", &[TESTER]);
    let run = answer(&folder.path, &["175"], "2, but only for the first command\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175.tester q1\nq1: 2, but only for the first command\n"]
    );
}

// ---- WB-ANSWER-3: a number that is not a choice is asked again ----

#[test]
fn test_WB_ANSWER_3_a_number_that_is_not_one_of_the_choices_is_asked_again() {
    let folder = set_up();
    bodies(&folder.path, "175", &[TESTER]);
    let run = answer(&folder.path, &["175"], "7\n0\n2\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    assert!(out.contains("7 is not one of the choices"), "{}", out);
    assert!(out.contains("0 is not one of the choices"), "{}", out);
    assert_eq!(posted(&folder.path, "175"), ["[answers] 175.tester q1\nq1: 2\n"]);
}

// ---- WB-ANSWER-5: nothing is posted before every question is answered, nor after Ctrl-C ----

#[test]
fn test_WB_ANSWER_5_input_that_ends_before_every_question_is_answered_posts_nothing() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175"], "\n\n");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(posted(&folder.path, "175").is_empty());
    assert!(text(&run.stderr).contains("nothing is posted"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_ANSWER_5_ctrl_c_posts_nothing() {
    let folder = two_roles();
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["answer", "175"])
        .current_dir(&folder.path)
        .env_clear()
        .envs(env())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("wb could not be started");
    let shown = Arc::new(Mutex::new(Vec::new()));
    let mut out = child.stdout.take().unwrap();
    let kept = Arc::clone(&shown);
    let reader = std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = out.read(&mut chunk) {
            if n == 0 {
                break;
            }
            kept.lock().unwrap().extend_from_slice(&chunk[..n]);
        }
    });
    let mut stdin = child.stdin.take().unwrap();
    // Two of the three answered; then, at the third, Ctrl-C.
    stdin.write_all(b"\n\n").unwrap();
    stdin.flush().unwrap();
    let waited = Instant::now();
    while !String::from_utf8_lossy(&shown.lock().unwrap()).contains("Is a clause with no test") {
        assert!(
            waited.elapsed() < Duration::from_secs(20),
            "the third question was not shown: {}",
            String::from_utf8_lossy(&shown.lock().unwrap())
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let killed = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let status = child.wait().unwrap();
    drop(stdin);
    reader.join().unwrap();
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(status.signal(), Some(2), "{:?}", status);
    assert!(posted(&folder.path, "175").is_empty());
}

// ---- WB-ANSWER-6: --suggested ----

#[test]
fn test_WB_ANSWER_6_suggested_takes_every_suggestion_and_names_the_questions_with_none() {
    let folder = set_up();
    let none = "[questions] 175.coder q1\nq1: Which file holds the stub?\n<details>\n\nWhy it matters: the tests call it.\n\n1. A file of its own.\n2. The header.\n\nchanges the plan's file: yes\n\n</details>\n";
    bodies(&folder.path, "175", &[PLANNER, none, TESTER]);
    let run = answer(&folder.path, &["175", "--suggested"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        [
            "[answers] 175 q1 q2\nq1: 1\nq2: 2\n",
            "[answers] 175.tester q1\nq1: 1\n"
        ]
    );
    let err = text(&run.stderr);
    assert!(
        err.contains("175.coder.q1") && err.contains("no suggested answer"),
        "{}",
        err
    );
    assert!(!err.contains("175.tester.q1 has no"), "{}", err);
}

#[test]
fn test_WB_ANSWER_6_a_suggestion_in_words_is_posted_in_words() {
    let folder = set_up();
    let words = "[questions] 175.reviewer q1\nq1: What does the message say?\n<details>\n\nWhy it matters: a person reads it.\n\nSuggested: the file is not there, because that is what happened.\n\nchanges the plan's file: no\n\n</details>\n";
    bodies(&folder.path, "175", &[words]);
    let run = answer(&folder.path, &["175", "--suggested"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175.reviewer q1\nq1: the file is not there\n"]
    );
}

// ---- WB-ANSWER-7: one question answered without asking ----

#[test]
fn test_WB_ANSWER_7_one_question_is_answered_without_asking() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175", "tester.q1", "2"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(posted(&folder.path, "175"), ["[answers] 175.tester q1\nq1: 2\n"]);
    assert!(
        !text(&run.stdout).contains("Which name does the event use"),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_ANSWER_7_a_question_of_the_planner_is_named_by_its_number() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175", "q2", "as from the branch, for now"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175 q2\nq2: as from the branch, for now\n"]
    );
}

#[test]
fn test_WB_ANSWER_7_a_number_that_is_not_a_choice_or_a_question_not_open_is_refused() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175", "tester.q1", "9"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    let run = answer(&folder.path, &["175", "tester.q7", "1"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("175.tester.q7"), "{}", text(&run.stderr));
    assert!(posted(&folder.path, "175").is_empty());
}

// ---- WB-ANSWER-8: an answer that changes the plan's file ----

#[test]
fn test_WB_ANSWER_8_after_posting_it_says_the_issue_s_file_is_to_be_changed_and_accepted_again() {
    let folder = set_up();
    let changes = TESTER.replace("changes the plan's file: no", "changes the plan's file: yes");
    bodies(&folder.path, "175", &[&changes]);
    let run = answer(&folder.path, &["175"], "\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let err = text(&run.stderr);
    let said = err.find("changes the plan's file").unwrap_or_else(|| panic!("{}", err));
    // Since #659 the answers are written, never posted: it is said after they are written.
    assert!(err.find("wb answer: wrote ").unwrap() < said, "{}", err);
    let after = &err[said..];
    assert!(after.contains(".watchbill/plans/175.yml"), "{}", err);
    assert!(after.contains("wb accept 175"), "{}", err);
    assert!(after.contains("wb start tester 175"), "{}", err);
}

#[test]
fn test_WB_ANSWER_8_an_answer_that_does_not_change_the_file_says_nothing_of_it() {
    let folder = set_up();
    bodies(&folder.path, "175", &[TESTER]);
    let run = answer(&folder.path, &["175"], "\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!text(&run.stderr).contains("wb accept"), "{}", text(&run.stderr));
}

// ---- WB-ROLE-303: `wb answer` reads none of the forms of revision 0.0.8 (#656) ----

/// Questions as the planner and the tester of revision 0.0.8 posted them: one comment each, which `wb` reads no more.
const OLD_PLANNER: &str = "[question] 175.q1

What is unclear: which name and values does the event use?

Why it matters: they go onto every event.

1. `task_from`, with the values `env` and `branch`.
2. Another name.

Suggested: 1, because it is the issue's own example.
";

const OLD_TESTER: &str = "[question] 175.tester.q8

What is unclear: may the tester read the two files of tests?

Why it matters: without a test, nothing fails.

1. Let the tester read them.
2. Leave the clause without a test.

Suggested: 2, because the clause is small.
";

#[test]
fn test_WB_ROLE_303_a_question_comment_of_revision_0_0_8_is_not_shown_by_wb_answer() {
    let folder = set_up();
    bodies(&folder.path, "175", &[OLD_PLANNER, STAMP, OLD_TESTER]);
    let run = answer(&folder.path, &["175", "--suggested"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    for never in [
        "which name and values does the event use?",
        "may the tester read the two files of tests?",
    ] {
        assert!(!out.contains(never), "{}: {}", never, out);
    }
    assert!(
        posted(&folder.path, "175").is_empty(),
        "{:?}",
        posted(&folder.path, "175")
    );
}

#[test]
fn test_WB_ROLE_303_an_answer_line_of_revision_0_0_8_answers_no_question() {
    for old in ["[answer] 175.tester.q1 2", "[answer] 175 suggested"] {
        let folder = set_up();
        bodies(&folder.path, "175", &[TESTER, old]);
        let run = answer(&folder.path, &["175", "--suggested"], "");
        assert_eq!(code(&run), Some(0), "{}: {}", old, text(&run.stderr));
        assert_eq!(
            posted(&folder.path, "175"),
            ["[answers] 175.tester q1\nq1: 1\n"],
            "{}",
            old
        );
    }
}

// ---- WB-ANSWER-19: used wrongly ----

#[test]
fn test_WB_ANSWER_19_help_names_answer() {
    let folder = set_up();
    let run = wb(&folder.path, &["help", "answer"], "");
    assert!(text(&run.stdout).contains("wb answer <plan>"), "{}", text(&run.stdout));
}

// ---- WB-ANSWER-20: no open question ----

#[test]
fn test_WB_ANSWER_20_an_issue_with_no_open_question_ends_with_0_and_posts_nothing() {
    let folder = set_up();
    bodies(&folder.path, "175", &[TESTER, "[answers] 175.tester q1\nq1: 1\n"]);
    let run = answer(&folder.path, &["175"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("no open question"), "{}", text(&run.stderr));
    assert!(posted(&folder.path, "175").is_empty());
}

// ---- WB-ANSWER-29 to 32: --show reads the questions and answers none (#225) ----

#[test]
fn test_WB_ANSWER_29_show_prints_each_open_question_in_full_and_posts_nothing() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175", "--show"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    for part in [
        "Which name does the event use for where its task came from?",
        "the name goes into the schema of every event.",
        "`task_from`, with the values `env` and `branch`.",
        "Suggested: 1, because it is the issue's own example.",
        "Is a clause with no test the tester may write left without one?",
        "Leave the clause without a test.",
    ] {
        assert!(out.contains(part), "{}: {}", part, out);
    }
    assert!(
        out.find("\nq1 (1 of 3): ").unwrap() < out.find("\ntester.q1 (3 of 3): ").unwrap(),
        "{}",
        out
    );
    assert!(out.contains("changes the plan's file: yes"), "{}", out);
    assert!(out.contains("changes the plan's file: no"), "{}", out);
    assert!(!out.contains("> "), "it asks nothing: {}", out);
    assert!(
        out.contains("\n\ntester.q1 (3 of 3): "),
        "the questions are apart by an empty line: {}",
        out
    );
    assert!(!out.contains("\n\n\n"), "and by no more than one: {}", out);
    assert!(posted(&folder.path, "175").is_empty());
}

#[test]
fn test_WB_ANSWER_30_show_prints_only_the_open_questions() {
    let folder = two_roles();
    bodies(
        &folder.path,
        "175",
        &[PLANNER, STAMP, TESTER, "[answers] 175 q1 q2\nq1: 1\nq2: 1\n"],
    );
    let run = answer(&folder.path, &["175", "--show"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    // Since #732 a question is named without its plan.
    assert!(out.contains("\ntester.q1 (1 of 1): "), "{}", out);
    assert!(!out.contains("\nq1 (") && !out.contains("175.q1"), "{}", out);
    assert!(!out.contains("task came from"), "{}", out);
    assert!(posted(&folder.path, "175").is_empty());
}

#[test]
fn test_WB_ANSWER_31_show_says_so_and_ends_with_0_when_no_question_is_open() {
    let folder = set_up();
    bodies(&folder.path, "175", &[TESTER, "[answers] 175.tester q1\nq1: 1\n"]);
    let run = answer(&folder.path, &["175", "--show"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("no open question"), "{}", text(&run.stderr));
    assert!(posted(&folder.path, "175").is_empty());
}

#[test]
fn test_WB_ANSWER_32_show_with_suggested_or_an_answer_ends_with_2() {
    let folder = two_roles();
    for args in [
        vec!["175", "--show", "--suggested"],
        vec!["175", "--show", "tester.q1", "2"],
        vec!["175", "tester.q1", "2", "--show"],
    ] {
        let run = answer(&folder.path, &args, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        assert!(
            text(&run.stderr).starts_with("wb answer: "),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
        assert!(
            !text(&run.stderr).contains("is not known"),
            "--show is a known option: {:?}: {}",
            args,
            text(&run.stderr)
        );
        assert!(posted(&folder.path, "175").is_empty(), "{:?}", args);
    }
}

// ---- WB-ANSWER-35 to 38: several answers in one call (#181) ----

#[test]
fn test_WB_ANSWER_35_two_pairs_of_two_roles_post_two_comments() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175", "q1", "2", "tester.q1", "as it is"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175 q1\nq1: 2\n", "[answers] 175.tester q1\nq1: as it is\n"]
    );
    assert!(
        !text(&run.stdout).contains("Which name does the event use"),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_ANSWER_35_two_pairs_of_one_role_post_one_comment() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175", "q1", "2", "q2", "1"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(posted(&folder.path, "175"), ["[answers] 175 q1 q2\nq1: 2\nq2: 1\n"]);
}

#[test]
fn test_WB_ANSWER_36_suggested_with_one_pair_takes_the_suggestion_of_every_other_question() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175", "--suggested", "q1", "2"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        [
            "[answers] 175 q1 q2\nq1: 2\nq2: 2\n",
            "[answers] 175.tester q1\nq1: 1\n"
        ]
    );
}

#[test]
fn test_WB_ANSWER_37_a_wrong_pair_posts_nothing() {
    let folder = two_roles();
    for args in [
        vec!["175", "q1", "2", "tester.q1", "9"],
        vec!["175", "q1", "2", "tester.q7", "1"],
        vec!["175", "--suggested", "q1", "2", "tester.q1", "9"],
    ] {
        let run = answer(&folder.path, &args, "");
        assert_eq!(code(&run), Some(1), "{:?}: {}", args, text(&run.stderr));
        assert!(
            text(&run.stderr).starts_with("wb answer: "),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
        assert!(posted(&folder.path, "175").is_empty(), "{:?}", args);
    }
}

#[test]
fn test_WB_ANSWER_38_a_question_named_twice_ends_with_2_and_posts_nothing() {
    let folder = two_roles();
    for args in [
        vec!["175", "q1", "1", "q1", "2"],
        vec!["175", "q1", "1", "planner.q1", "2"],
        vec!["175", "q1", "1", "175.q1", "1"],
        vec!["175", "--suggested", "tester.q1", "1", "tester.q1", "2"],
        // Named twice wins over a question that is not open or a number that is not a choice.
        vec!["175", "q1", "1", "tester.q7", "1", "planner.q1", "2"],
        vec!["175", "q9", "1", "planner.q9", "2"],
        vec!["175", "q1", "9", "q1", "2"],
    ] {
        let run = answer(&folder.path, &args, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        assert!(
            text(&run.stderr).contains("named twice"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
        assert!(
            text(&run.stderr).contains("usage:"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
        assert!(
            text(&run.stderr).starts_with("wb answer: "),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
        assert!(posted(&folder.path, "175").is_empty(), "{:?}", args);
    }
}

// ---- WB-ANSWER-39 to 42: the role that acts on an answer (#226) ----

/// Two questions of the build, whose choices name the role that acts on each.
const ROLED: &str = "[questions] 54.coder q3 q4
q3: A test of the tester's is broader than its requirement. What is changed?
<details>

Why it matters: the test fails for a case the requirement does not name.

1. (tester) Narrow the test to the function.
2. (person) Change the plan's file and accept it again.

Suggested: 1, because the requirement is the issue's own.

</details>

q4: Which message does the refusal say?
<details>

Why it matters: a person reads it.

1. (coder) The file is not there.
2. The file cannot be read.

Suggested: 1, because it says what happened.

</details>
";

fn roled() -> Folder {
    let folder = set_up();
    bodies(&folder.path, "54", &[ROLED]);
    folder
}

#[test]
fn test_WB_ANSWER_39_the_role_of_the_choice_is_written_after_the_question_in_the_first_line() {
    let folder = roled();
    let run = answer(&folder.path, &["54", "coder.q3", "1"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(posted(&folder.path, "54"), ["[answers] 54.coder q3>tester\nq3: 1\n"]);
}

#[test]
fn test_WB_ANSWER_39_several_pairs_give_each_its_role_in_one_line() {
    let folder = roled();
    let run = answer(&folder.path, &["54", "coder.q3", "2", "coder.q4", "1"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>person q4>coder\nq3: 2\nq4: 1\n"]
    );
}

#[test]
fn test_WB_ANSWER_39_the_questions_one_by_one_take_the_role_of_the_choice_without_asking() {
    let folder = roled();
    let run = answer(&folder.path, &["54"], "1\n1\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>tester q4>coder\nq3: 1\nq4: 1\n"]
    );
    assert!(!text(&run.stdout).contains("which role acts"), "{}", text(&run.stdout));
}

#[test]
fn test_WB_ANSWER_39_suggested_takes_the_role_of_the_suggested_choice() {
    let folder = roled();
    let run = answer(&folder.path, &["54", "--suggested"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>tester q4>coder\nq3: 1\nq4: 1\n"]
    );
}

#[test]
fn test_WB_ANSWER_40_an_answer_in_words_asks_which_role_acts_and_enter_takes_the_asking_role() {
    let folder = roled();
    let run = answer(
        &folder.path,
        &["54"],
        "Narrow it, but only for the first command\n\n1\n",
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stdout).contains("which role acts"), "{}", text(&run.stdout));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>coder q4>coder\nq3: Narrow it, but only for the first command\nq4: 1\n"]
    );
}

#[test]
fn test_WB_ANSWER_40_the_role_that_is_typed_is_taken_and_a_word_that_is_no_role_asks_again() {
    let folder = roled();
    let run = answer(&folder.path, &["54"], "In words\nnobody\ntester\n1\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        text(&run.stdout).contains("nobody is not a role"),
        "{}",
        text(&run.stdout)
    );
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>tester q4>coder\nq3: In words\nq4: 1\n"]
    );
}

#[test]
fn test_WB_ANSWER_40_a_choice_with_no_role_asks_which_role_acts() {
    let folder = roled();
    let run = answer(&folder.path, &["54"], "1\n2\nreviewer\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>tester q4>reviewer\nq3: 1\nq4: 2\n"]
    );
}

#[test]
fn test_WB_ANSWER_40_a_pair_in_words_or_with_a_choice_of_no_role_takes_the_asking_role() {
    let folder = roled();
    let run = answer(&folder.path, &["54", "coder.q3", "words of mine", "coder.q4", "2"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>coder q4>coder\nq3: words of mine\nq4: 2\n"]
    );
}

#[test]
fn test_WB_ANSWER_41_a_person_answer_says_the_file_is_to_be_changed_and_accepted_again() {
    let folder = roled();
    let run = answer(&folder.path, &["54", "coder.q3", "2"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let err = text(&run.stderr);
    let said = err.find("changes the plan's file").unwrap_or_else(|| panic!("{}", err));
    // Since #659 the answers are written, never posted: it is said after they are written.
    assert!(err.find("wb answer: wrote ").unwrap() < said, "{}", err);
    assert!(err[said..].contains("wb accept 54"), "{}", err);
}

#[test]
fn test_WB_ANSWER_41_an_answer_to_another_role_says_nothing_of_the_file() {
    let folder = roled();
    let run = answer(&folder.path, &["54", "coder.q3", "1"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!text(&run.stderr).contains("wb accept"), "{}", text(&run.stderr));
    assert!(
        !text(&run.stderr).contains("changes the plan's file"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_ANSWER_41_a_line_on_the_file_in_the_question_is_not_read_where_the_choices_name_roles() {
    let folder = set_up();
    let line = ROLED.replace("</details>\n\nq4", "changes the plan's file: yes\n\n</details>\n\nq4");
    bodies(&folder.path, "54", &[&line]);
    let run = answer(&folder.path, &["54", "coder.q3", "1"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!text(&run.stderr).contains("wb accept"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_ANSWER_42_a_question_of_0_10_0_is_answered_with_no_role_and_none_asked() {
    let folder = set_up();
    bodies(&folder.path, "175", &[TESTER]);
    let run = answer(&folder.path, &["175"], "In words\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(posted(&folder.path, "175"), ["[answers] 175.tester q1\nq1: In words\n"]);
    assert!(!text(&run.stdout).contains("which role acts"), "{}", text(&run.stdout));
}

#[test]
fn test_WB_ANSWER_44_an_answer_that_names_a_role_closes_its_question() {
    let folder = set_up();
    let tester = ROLED.replace("54.coder", "54.tester");
    bodies(
        &folder.path,
        "54",
        &[&tester, "[answers] 54.tester q3>tester q4>coder\nq3: 1\nq4: 1\n"],
    );
    let run = answer(&folder.path, &["54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("no open question"), "{}", text(&run.stderr));
    assert!(posted(&folder.path, "54").is_empty());
}

#[test]
fn test_WB_ANSWER_45_a_word_in_brackets_that_is_no_role_is_a_choice_with_no_role() {
    let folder = set_up();
    let other = ROLED.replace("1. (coder) The file", "1. (optional) The file");
    bodies(&folder.path, "54", &[&other]);
    // A pair takes the asking role for it.
    let run = answer(&folder.path, &["54", "coder.q3", "1", "coder.q4", "1"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>tester q4>coder\nq3: 1\nq4: 1\n"]
    );
    // One by one, the person is asked.
    let folder = set_up();
    bodies(&folder.path, "54", &[&other]);
    let run = answer(&folder.path, &["54"], "1\n1\nreviewer\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "54"),
        ["[answers] 54.coder q3>tester q4>reviewer\nq3: 1\nq4: 1\n"]
    );
}

// ---- #553: an answer is amended until the next round reads it; an answer with no letter or digit is not taken ----
//
// The answers of these tests are commits on the plan's ref (#238), with no tracker. An amended answer is a new signed
// commit on the ref whose message holds a line `amends: <the commit it takes the place of>`; the old commit stays.

const R_ASKED: &str = "[questions] 54.tester q1 q2

q1: Which brake?
<details>

Why it matters: the test differs.

1. (tester) The front brake.
2. (tester) Both.

Suggested: 1, because it is first.

</details>

q2: Which unit?
";

/// A repository with Ada's key holding `roles`, and no tracker.
fn r_set_up_with(roles: &str) -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    git(&folder.path, &["branch", "-M", "main"]);
    signing_as(&folder.path, roles);
    folder
}

/// The plan 54 with its tester's round 1 and its two questions asked.
fn r_asked() -> Folder {
    let folder = r_set_up_with("accept,start,answer");
    stamps_on_ref(&folder.path, "54", &["[stamp] tester round 1", R_ASKED]);
    folder
}

/// As `r_asked`, and both questions answered with `wb answer`.
fn r_answered() -> Folder {
    let folder = r_asked();
    let run = answer(&folder.path, &["54", "tester.q1", "1", "tester.q2", "millimetres"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    folder
}

fn r_git(folder: &Path, args: &[&str]) -> String {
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

fn r_tip(folder: &Path) -> String {
    r_git(folder, &["rev-parse", "-q", "--verify", "refs/watchbill/plans/54"])
}

/// The message of a commit, from its blank line on.
fn r_message(folder: &Path, commit: &str) -> String {
    let raw = r_git(folder, &["cat-file", "commit", commit]);
    raw.split_once("\n\n")
        .map(|(_, message)| format!("{}\n", message))
        .unwrap_or_default()
}

fn r_err(run: &std::process::Output) -> String {
    text(&run.stderr)
}

// ---- WB-ANSWER-57: --amend writes a new signed record that names the one it replaces ----

#[test]
fn test_WB_ANSWER_57_amend_writes_a_new_signed_commit_that_names_the_commit_it_takes_the_place_of() {
    let folder = r_answered();
    let old = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    let now = r_tip(&folder.path);
    assert_ne!(now, old);
    assert_eq!(r_git(&folder.path, &["rev-parse", &format!("{}^", now)]), old);
    assert!(
        r_git(&folder.path, &["cat-file", "commit", &now]).contains("\ngpgsig "),
        "the amended answer is signed"
    );
    let message = r_message(&folder.path, &now);
    assert!(message.starts_with("[answers] 54.tester q2>tester\n"), "{}", message);
    assert!(message.contains(&format!("\namends: {}\n", old)), "{}", message);
    assert!(message.contains("q2: centimetres\n"), "{}", message);
    assert!(
        !message.contains("q1:"),
        "only the answer amended is written: {}",
        message
    );
}

#[test]
fn test_WB_ANSWER_57_the_old_answer_is_left_where_it_is() {
    let folder = r_answered();
    let old = r_tip(&folder.path);
    let before = r_message(&folder.path, &old);

    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    assert_eq!(r_message(&folder.path, &old), before);
    let held = Command::new("git")
        .arg("-C")
        .arg(&folder.path)
        .args(["merge-base", "--is-ancestor", &old, "refs/watchbill/plans/54"])
        .env_clear()
        .envs(env())
        .output()
        .unwrap();
    assert!(held.status.success(), "the old answer is on the ref still");
}

#[test]
fn test_WB_ANSWER_57_several_pairs_amend_several_answers_in_one_commit() {
    let folder = r_answered();
    let old = r_tip(&folder.path);

    let run = answer(
        &folder.path,
        &["54", "--amend", "tester.q1", "2", "tester.q2", "centimetres"],
        "",
    );

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    let now = r_tip(&folder.path);
    assert_eq!(r_git(&folder.path, &["rev-parse", &format!("{}^", now)]), old);
    let message = r_message(&folder.path, &now);
    assert!(
        message.contains("q1: 2\n") && message.contains("q2: centimetres\n"),
        "{}",
        message
    );
}

// ---- WB-ANSWER-59: after a round has read the answer, --amend is refused ----

#[test]
fn test_WB_ANSWER_59_amend_after_the_round_of_the_role_that_asked_has_read_the_answer_is_refused_with_1() {
    let folder = r_answered();
    stamps_on_ref(&folder.path, "54", &["[stamp] tester round 2"]);
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");

    assert_eq!(code(&run), Some(1), "{}", r_err(&run));
    assert!(
        r_err(&run).contains("round 2") && r_err(&run).contains("tester"),
        "the round that read it is named: {}",
        r_err(&run)
    );
    assert_eq!(r_tip(&folder.path), before, "nothing is written");
}

#[test]
fn test_WB_ANSWER_59_a_round_of_another_role_has_read_nothing_of_it() {
    let folder = r_answered();
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1"]);

    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
}

#[test]
fn test_WB_ANSWER_59_a_question_that_is_still_open_is_not_amended() {
    let folder = r_asked();
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "tester.q1", "1"], "");

    assert_eq!(code(&run), Some(1), "{}", r_err(&run));
    assert_eq!(r_tip(&folder.path), before, "nothing is written");
}

#[test]
fn test_WB_ANSWER_59_an_amends_record_written_after_the_round_read_the_answer_amends_nothing() {
    let folder = r_answered();
    let old = r_tip(&folder.path);
    stamps_on_ref(&folder.path, "54", &["[stamp] tester round 2"]);
    // A commit as wb never writes it: an answer that amends the one the round read.
    stamps_on_ref(
        &folder.path,
        "54",
        &[&format!(
            "[answers] 54.tester q2>tester\namends: {}\n\nq2: centimetres\n",
            old
        )],
    );

    let run = wb(&folder.path, &["status", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    assert!(!text(&run.stdout).contains("amended"), "{}", text(&run.stdout));

    let run = wb(&folder.path, &["status", "54", "--format", "json"], "");
    assert!(!text(&run.stdout).contains("amended"), "{}", text(&run.stdout));

    let run = answer(&folder.path, &["54", "--show"], "");
    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    assert!(
        !text(&run.stdout).contains("amended") && !text(&run.stdout).contains("changed"),
        "{}",
        text(&run.stdout)
    );
}

// ---- WB-ANSWER-60: where the round read the answer and the question is open again, it is amended (#303) ----

/// The state of #303's plan: q1 and q2 answered ".." and "...", the tester's next round could not use them and asked
/// again what `kept` says.
fn r_kept_open(kept: &str) -> Folder {
    let folder = r_asked();
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[answers] 54.tester q1>tester q2>tester\n\nq1: ..\nq2: ...\n",
            "[stamp] tester round 2",
            kept,
        ],
    );
    folder
}

#[test]
fn test_WB_ANSWER_60_an_answer_the_round_read_and_kept_open_again_is_amended() {
    let folder = r_kept_open("[questions] 54.tester q1 q2\n\nq1: Which brake?\n\nq2: Which unit?\n");
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "q1", "1", "q2", "2"], "");

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    let now = r_tip(&folder.path);
    assert_ne!(now, before);
    let message = r_message(&folder.path, &now);
    assert!(
        message.contains("q1: 1\n") && message.contains("q2: 2\n"),
        "{}",
        message
    );
    assert!(message.contains("\namends: "), "{}", message);
}

#[test]
fn test_WB_ANSWER_60_an_answer_the_round_read_and_used_is_refused_naming_the_round_and_nothing_is_written() {
    // Only q1 is asked again: the round used the answer of q2.
    let folder = r_kept_open("[questions] 54.tester q1\n\nq1: Which brake?\n");
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "q1", "1", "q2", "2"], "");

    assert_eq!(code(&run), Some(1), "{}", r_err(&run));
    assert!(r_err(&run).contains("round 2"), "{}", r_err(&run));
    assert_eq!(r_tip(&folder.path), before, "no pair is amended where one is refused");

    let run = answer(&folder.path, &["54", "--amend", "q1", "1"], "");

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    assert_ne!(r_tip(&folder.path), before);
}

// ---- WB-ANSWER-61: --show shows both ----

#[test]
fn test_WB_ANSWER_61_show_prints_the_amended_answer_marked_and_the_answer_that_took_its_place() {
    let folder = r_answered();
    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");
    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--show"], "");

    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    assert!(out.contains("millimetres") && out.contains("centimetres"), "{}", out);
    let marked: Vec<&str> = out.lines().filter(|line| line.contains("amended")).collect();
    assert_eq!(marked.len(), 1, "one answer is marked: {}", out);
    assert_eq!(r_tip(&folder.path), before, "--show writes nothing");
}

// ---- WB-ANSWER-62: an answer with no letter or digit is not taken ----

#[test]
fn test_WB_ANSWER_62_an_answer_typed_with_no_letter_or_digit_is_asked_again() {
    let folder = r_asked();

    let run = answer(&folder.path, &["54"], "..\n...\n   \n.\n1\nmillimetres\n\n");

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    let message = r_message(&folder.path, &r_tip(&folder.path));
    assert!(message.contains("q1: 1\nq2: millimetres\n"), "{}", message);
    assert!(!message.contains(".."), "{}", message);
}

#[test]
fn test_WB_ANSWER_62_a_pair_with_no_letter_or_digit_ends_with_1_and_writes_nothing() {
    let folder = r_asked();
    let before = r_tip(&folder.path);
    for given in ["..", "...", ".", "   "] {
        let run = answer(&folder.path, &["54", "tester.q1", given], "");
        assert_eq!(code(&run), Some(1), "{:?}: {}", given, r_err(&run));
        assert_eq!(r_tip(&folder.path), before, "{:?}", given);
    }
    // One such pair holds back the others.
    let run = answer(&folder.path, &["54", "tester.q1", "1", "tester.q2", ".."], "");
    assert_eq!(code(&run), Some(1), "{}", r_err(&run));
    assert_eq!(r_tip(&folder.path), before);
}

#[test]
fn test_WB_ANSWER_62_an_amended_answer_with_no_letter_or_digit_is_refused_too() {
    let folder = r_answered();
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "tester.q2", ".."], "");

    assert_eq!(code(&run), Some(1), "{}", r_err(&run));
    assert_eq!(r_tip(&folder.path), before);
}

#[test]
fn test_WB_ANSWER_62_an_empty_answer_under_amend_is_refused_with_1_and_writes_nothing() {
    let folder = r_answered();
    let before = r_tip(&folder.path);

    for empty in ["", "  "] {
        let run = answer(&folder.path, &["54", "--amend", "tester.q1", empty], "");
        assert_eq!(code(&run), Some(1), "{:?}: {}", empty, r_err(&run));
        assert_eq!(r_tip(&folder.path), before, "{:?}", empty);
    }
}

#[test]
fn test_WB_ANSWER_62_an_answer_in_words_with_a_letter_or_a_digit_is_still_taken() {
    let folder = r_asked();

    let run = answer(&folder.path, &["54", "tester.q2", "..mm"], "");

    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
    assert!(r_message(&folder.path, &r_tip(&folder.path)).contains("q2: ..mm\n"));
}

// ---- WB-ANSWER-63: the same signing and roles as an answer ----

#[test]
fn test_WB_ANSWER_63_a_key_the_list_holds_without_answer_cannot_amend() {
    let folder = r_set_up_with("accept,start");
    stamps_on_ref(&folder.path, "54", &["[stamp] tester round 1", R_ASKED]);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[answers] 54.tester q2>tester\n\nq2: millimetres\n"],
    );
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");

    assert_eq!(code(&run), Some(1), "{}", r_err(&run));
    assert!(r_err(&run).contains("answer"), "{}", r_err(&run));
    assert_eq!(r_tip(&folder.path), before);
}

#[test]
fn test_WB_ANSWER_63_with_no_signing_key_amend_is_refused_naming_the_setting() {
    let folder = r_answered();
    git(&folder.path, &["config", "--unset", "user.signingkey"]);
    let before = r_tip(&folder.path);

    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");

    assert_eq!(code(&run), Some(1), "{}", r_err(&run));
    assert!(r_err(&run).contains("user.signingkey"), "{}", r_err(&run));
    assert_eq!(r_tip(&folder.path), before);
}

// ---- WB-ANSWER-66: the command line of --amend, and where it is said ----

#[test]
fn test_WB_ANSWER_66_amend_used_wrongly_ends_with_2_and_writes_nothing() {
    let folder = r_answered();
    let before = r_tip(&folder.path);
    for args in [
        vec!["54", "--amend"],
        vec!["54", "--amend", "tester.q2"],
        vec!["54", "--amend", "tester.q1", "1", "tester.q2"],
        vec!["54", "--amend", "--suggested", "tester.q2", "centimetres"],
        vec!["54", "--amend", "--show"],
        vec!["54", "--amend", "--show", "tester.q2", "centimetres"],
        vec!["--change", "7", "--amend", "q1", "1"],
        vec!["54", "--amend", "tester.q2", "a", "tester.q2", "b"],
        vec!["54", "--amend", "--amend", "tester.q2", "b"],
    ] {
        let run = answer(&folder.path, &args, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, r_err(&run));
        assert_eq!(r_tip(&folder.path), before, "{:?}", args);
    }
    // Used rightly, it is no usage error.
    let run = answer(&folder.path, &["54", "--amend", "tester.q2", "centimetres"], "");
    assert_eq!(code(&run), Some(0), "{}", r_err(&run));
}

#[test]
fn test_WB_ANSWER_66_the_usage_the_man_page_the_completion_and_the_readme_offer_amend() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let usage: Vec<&str> = watchbill::USAGE
        .lines()
        .skip_while(|line| !line.starts_with("  wb answer"))
        .take_while(|line| line.starts_with("  wb answer") || line.starts_with("      "))
        .collect();
    assert!(usage.join("\n").contains("--amend"), "{:?}", usage);
    let page = fs::read_to_string(root.join("packaging/man/wb-answer.1")).unwrap();
    assert!(page.contains("\\-\\-amend"), "the man page of wb answer names --amend");
    let completion = fs::read_to_string(root.join("packaging/wb.bash")).unwrap();
    let flags = completion
        .lines()
        .find(|line| line.starts_with("_wb_flags_answer=\""))
        .unwrap();
    assert!(
        flags.split_whitespace().any(|word| word.ends_with("--amend")),
        "{}",
        flags
    );
    let readme = manual();
    assert!(
        readme
            .lines()
            .any(|line| line.contains("wb answer") && line.contains("--amend")),
        "the README names wb answer --amend"
    );
}

// ---- WB-ANSWER-234 and 235: `--change` is no word of `wb answer` (#659) ----

#[test]
fn test_WB_ANSWER_234_change_is_refused_as_not_known_with_2_and_nothing_is_posted() {
    let folder = set_up();
    bodies(
        &folder.path,
        "change-7",
        &[TESTER.replace("175.tester", "7.tester").as_str()],
    );
    for args in [
        &["--change", "7"][..],
        &["--change", "7", "--show"],
        &["--change", "7", "--suggested"],
        &["--change", "7", "tester.q1", "1"],
        &["175", "--change", "7"],
    ] {
        let run = answer(&folder.path, args, "1\n");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        let err = text(&run.stderr);
        assert!(err.contains("'--change' is not known"), "{:?}: {}", args, err);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        assert!(posted(&folder.path, "change-7").is_empty(), "{:?}", args);
    }
}

#[test]
fn test_WB_ANSWER_234_with_no_plan_it_ends_with_2_and_names_no_change() {
    let folder = set_up();
    let run = answer(&folder.path, &[], "");
    assert_eq!(code(&run), Some(2), "{}", text(&run.stderr));
    assert!(!text(&run.stderr).contains("--change"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_ANSWER_235_the_usage_and_the_help_of_wb_answer_do_not_name_change() {
    let folder = set_up();
    let help = wb(&folder.path, &["help", "answer"], "");
    assert!(
        text(&help.stdout).contains("wb answer <plan>"),
        "{}",
        text(&help.stdout)
    );
    assert!(!text(&help.stdout).contains("--change"), "{}", text(&help.stdout));
    let usage = answer(&folder.path, &["--no-such-word"], "");
    assert_eq!(code(&usage), Some(2));
    assert!(!text(&usage.stderr).contains("--change"), "{}", text(&usage.stderr));
}

// ---- #732: a question says what the person decides, its details are shown on request, and the person may ask back ----
//
// A question in the form of WB-ROLE-341 is, in its commit, `q<n>: Decide: …`, and under `<details>` its `Why it comes up:`,
// its options, its suggestion and, last, its `Details:`, which go on to the end of the question.

/// Two questions of the planner in the form: the first with details of several lines, which look like an option and a
/// suggestion, and the second with none. Every option is the planner's.
const FORMED: &str = "[questions] 175 q1 q2
q1: Decide: who builds the release half, the agents or you?
<details>

Why it comes up: the issue changes how wb is packaged. A plan may not touch that, so one half is left open.

1. (planner) Split it in two, and you review the build half yourself.
2. (planner) Leave the build half out, and say so in the issue.

Suggested: 1, because each half is then reviewed by the one who may change it.

Details: `packaging/rpm.sh` is not in `changes`, row WB-RPM-1.

7. `tests/pin.rs` reads it.

Suggested: 7 is what `build.rs` says.

</details>

q2: Decide: is a build kept for a month or for a year?
<details>

Why it comes up: the issue wants old builds to go. It does not say when.

1. (planner) A month, which is enough to go back one release.
2. (planner) A year, which takes more room.

Suggested: 2, because a release is asked for long after.

</details>
";

/// One question of the tester in the form, whose options name other roles than the tester.
const FORMED_TESTER: &str = "[questions] 175.tester q1
q1: Decide: is a slow brake an error or a warning?
<details>

Why it comes up: the issue wants the driver told. It leaves open how loudly.

1. (coder) An error, which stops the train.
2. (person) A warning, which you write into the issue first.

Suggested: 1, because a slow brake is a danger.

Details: `src/brake.c`, row TR-3.

</details>
";

/// What the details of `FORMED` and `FORMED_TESTER` hold, and nothing else of them does.
const DETAILS: [&str; 5] = [
    "packaging/rpm.sh",
    "WB-RPM-1",
    "`tests/pin.rs` reads it.",
    "Suggested: 7 is what `build.rs` says.",
    "src/brake.c",
];

/// Plan 175 with the three questions in the form, two of the planner and one of the tester.
fn formed() -> Folder {
    let folder = set_up();
    bodies(&folder.path, "175", &[FORMED, STAMP, FORMED_TESTER]);
    folder
}

/// Plan 175 with the two questions of the planner in the form alone.
fn formed_planner() -> Folder {
    let folder = set_up();
    bodies(&folder.path, "175", &[FORMED]);
    folder
}

/// `wb answer` with `args`, ended with 0: what it showed.
fn shown(folder: &Path, args: &[&str], typed: &str) -> String {
    let run = answer(folder, args, typed);
    assert_eq!(
        code(&run),
        Some(0),
        "{:?}: {}{}",
        args,
        text(&run.stdout),
        text(&run.stderr)
    );
    text(&run.stdout)
}

/// The comment of one question of `prefix`, `q1`: its line and what is folded under it.
fn one_question(prefix: &str, short: &str, rest: &str) -> String {
    format!(
        "[questions] {} q1\nq1: {}\n<details>\n\n{}\n\n</details>\n",
        prefix, short, rest
    )
}

// ---- WB-ANSWER-251: Decide, Why it comes up and the options, and not the details ----

#[test]
fn test_WB_ANSWER_251_a_question_in_the_form_is_shown_with_no_details() {
    for (args, typed) in [(&["175"][..], "\n\n\n"), (&["175", "--show"][..], "")] {
        let folder = formed();
        let out = shown(&folder.path, args, typed);
        for part in [
            "Decide: who builds the release half, the agents or you?",
            "Why it comes up: the issue changes how wb is packaged. A plan may not touch that, so one half is left open.",
            "1. Split it in two, and you review the build half yourself.",
            "2. Leave the build half out, and say so in the issue.",
            "Suggested: 1, because each half is then reviewed by the one who may change it.",
            "Decide: is a slow brake an error or a warning?",
            "2. (person) A warning, which you write into the issue first.",
        ] {
            assert!(out.contains(part), "{:?}: {}: {}", args, part, out);
        }
        for never in DETAILS.iter().chain(&["Details:", "not in the form"]) {
            assert!(!out.contains(never), "{:?}: {}: {}", args, never, out);
        }
    }
}

#[test]
fn test_WB_ANSWER_251_a_number_or_a_suggestion_in_the_details_is_no_option_and_no_suggestion() {
    let folder = formed_planner();
    let out = shown(&folder.path, &["175"], "7\n1\n\n");
    assert!(
        out.contains("7 is not one of the choices of q1 (1, 2)."),
        "the choices are those above the details: {}",
        out
    );
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175 q1>planner q2>planner\nq1: 1\nq2: 2\n"]
    );
}

#[test]
fn test_WB_ANSWER_251_a_decide_on_a_line_of_its_own_is_in_the_form_too() {
    let folder = set_up();
    let question = one_question(
        "175",
        "",
        "Decide: a month or a year?\n\nWhy it comes up: the issue does not say.\n\nDetails: `build.rs` holds it.",
    );
    bodies(&folder.path, "175", &[&question]);
    let out = shown(&folder.path, &["175", "--show"], "");
    assert!(out.contains("Decide: a month or a year?"), "{}", out);
    assert!(!out.contains("build.rs") && !out.contains("not in the form"), "{}", out);
}

#[test]
fn test_WB_ANSWER_251_the_options_of_a_question_that_has_them_below_its_details_alone_are_shown_and_taken() {
    let folder = set_up();
    let question = one_question(
        "175",
        "Decide: a month or a year?",
        "Why it comes up: the issue does not say.\n\nDetails: `build.rs` holds it.\n\n3. a line of the code\n\n1. (planner) A month.\n2. (planner) A year.\n\nSuggested: 2, because a release is asked for long after.",
    );
    bodies(&folder.path, "175", &[&question]);
    let out = shown(&folder.path, &["175", "--show"], "");
    for part in ["  1. A month.\n", "  2. A year.\n", "  Suggested: 2, because"] {
        assert!(out.contains(part), "{}: {}", part, out);
    }
    // What stands before the options is the details still.
    assert!(
        !out.contains("build.rs") && !out.contains("a line of the code"),
        "{}",
        out
    );
    let out = shown(&folder.path, &["175"], "d\n3\n\n");
    assert!(out.contains("build.rs"), "{}", out);
    assert!(out.contains("3 is not one of the choices of q1 (1, 2)."), "{}", out);
    assert_eq!(posted(&folder.path, "175"), ["[answers] 175 q1>planner\nq1: 2\n"]);
}

// ---- WB-ANSWER-252: `d` shows the details of the question in front ----

#[test]
fn test_WB_ANSWER_252_d_shows_the_details_records_nothing_and_asks_the_same_question_again() {
    let folder = formed();
    let out = shown(&folder.path, &["175"], "d\n1\n\nd\n1\n");
    // The details of the first question stand between its first prompt and its second, whole.
    let asked: Vec<&str> = out.split("\nq2 (2 of 3): ").next().unwrap().split("q1> ").collect();
    assert_eq!(asked.len(), 3, "q1 is asked twice: {}", out);
    for part in &DETAILS[..4] {
        assert!(!asked[0].contains(part), "{}: {}", part, out);
        assert!(asked[1].contains(part), "{}: {}", part, out);
        assert_eq!(out.matches(part).count(), 1, "{}: {}", part, out);
    }
    // Of the question in front alone.
    let last = out.split("\ntester.q1 (3 of 3): ").nth(1).unwrap();
    assert!(
        last.contains("src/brake.c") && !asked[1].contains("src/brake.c"),
        "{}",
        out
    );
    assert_eq!(last.matches("tester.q1> ").count(), 2, "{}", out);
    // `d` is in no record.
    assert_eq!(
        posted(&folder.path, "175"),
        [
            "[answers] 175 q1>planner q2>planner\nq1: 1\nq2: 2\n",
            "[answers] 175.tester q1>coder\nq1: 1\n"
        ]
    );
}

#[test]
fn test_WB_ANSWER_252_d_alone_before_the_input_ends_writes_nothing() {
    let folder = set_up();
    bodies(&folder.path, "175", &[FORMED_TESTER]);
    let run = answer(&folder.path, &["175"], "d\n");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stdout).contains("src/brake.c"), "{}", text(&run.stdout));
    assert!(
        !text(&run.stdout).contains("which role acts"),
        "`d` is no answer in words: {}",
        text(&run.stdout)
    );
    assert!(posted(&folder.path, "175").is_empty());
}

#[test]
fn test_WB_ANSWER_252_d_for_a_question_with_no_details_says_so_and_asks_it_again() {
    // In the form with no `Details:`, and not in the form: that one is shown whole already.
    let bare = one_question(
        "175",
        "Decide: a month or a year?",
        "Why it comes up: the issue does not say.\n\n1. (planner) A month.\n2. (planner) A year.",
    );
    let old = one_question(
        "175",
        "A month or a year?",
        "Why it matters: the room it takes.\n\n1. (planner) A month.\n2. (planner) A year.",
    );
    for question in [&bare, &old] {
        let folder = set_up();
        bodies(&folder.path, "175", &[question]);
        let out = shown(&folder.path, &["175"], "d\n2\n");
        assert!(out.contains("q1 has no details"), "{}", out);
        assert_eq!(out.matches("q1> ").count(), 2, "{}", out);
        assert_eq!(posted(&folder.path, "175"), ["[answers] 175 q1>planner\nq1: 2\n"]);
    }
}

#[test]
fn test_WB_ANSWER_252_words_that_start_with_d_are_an_answer_in_words() {
    let folder = set_up();
    bodies(&folder.path, "175", &[FORMED_TESTER]);
    let out = shown(&folder.path, &["175"], "d\nd, but louder\n\n");
    assert_eq!(out.matches("tester.q1> ").count(), 2, "{}", out);
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175.tester q1>tester\nq1: d, but louder\n"]
    );
}

// ---- WB-ANSWER-253: --details ----

#[test]
fn test_WB_ANSWER_253_details_shows_the_details_of_each_question_with_the_rest_of_it() {
    let folder = formed();
    for (args, typed) in [
        (&["175", "--show", "--details"][..], ""),
        (&["175", "--details"][..], "\n\n\n"),
    ] {
        let out = shown(&folder.path, args, typed);
        let first = out.split("\nq2 (2 of 3): ").next().unwrap();
        let last = out.split("\ntester.q1 (3 of 3): ").nth(1).unwrap();
        for part in &DETAILS[..4] {
            assert!(first.contains(part), "{:?}: {}: {}", args, part, out);
        }
        assert!(last.contains(DETAILS[4]), "{:?}: {}", args, out);
        assert!(
            first.find("Suggested: 1, because").unwrap() < first.find("Details: `packaging").unwrap(),
            "{:?}: {}",
            args,
            out
        );
        assert!(
            first.contains("Why it comes up: the issue changes"),
            "{:?}: {}",
            args,
            out
        );
        if !typed.is_empty() {
            assert!(
                first.find("Details: `packaging").unwrap() < first.find("q1> ").unwrap(),
                "the details come before the prompt: {}",
                out
            );
        }
    }
    assert_eq!(posted(&folder.path, "175").len(), 2, "answered as without it");
}

#[test]
fn test_WB_ANSWER_253_details_where_no_question_is_shown_ends_with_2() {
    let folder = formed();
    for args in [
        &["175", "--details", "--suggested"][..],
        &["175", "--details", "q1", "1"],
        &["175", "--details", "--amend", "q1", "1"],
        &["175", "--details", "--suggested", "q1", "1"],
    ] {
        let run = answer(&folder.path, args, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        assert!(
            text(&run.stderr).starts_with("wb answer: ") && !text(&run.stderr).contains("is not known"),
            "--details is a known option: {:?}: {}",
            args,
            text(&run.stderr)
        );
        assert!(posted(&folder.path, "175").is_empty(), "{:?}", args);
    }
}

#[test]
fn test_WB_ANSWER_253_the_usage_the_man_page_the_completion_and_the_manual_offer_details() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let usage: Vec<&str> = watchbill::USAGE
        .lines()
        .skip_while(|line| !line.starts_with("  wb answer"))
        .take_while(|line| line.starts_with("  wb answer") || line.starts_with("      "))
        .collect();
    assert!(usage.join("\n").contains("--details"), "{:?}", usage);
    let page = fs::read_to_string(root.join("packaging/man/wb-answer.1")).unwrap();
    assert!(
        page.contains("\\-\\-details"),
        "the man page of wb answer names --details"
    );
    let completion = fs::read_to_string(root.join("packaging/wb.bash")).unwrap();
    let flags = completion
        .lines()
        .find(|line| line.starts_with("_wb_flags_answer=\""))
        .unwrap();
    assert!(
        flags.split_whitespace().any(|word| word.ends_with("--details")),
        "{}",
        flags
    );
    assert!(
        manual()
            .lines()
            .any(|line| line.contains("wb answer") && line.contains("--details")),
        "the manual names wb answer --details"
    );
}

// ---- WB-ANSWER-254: `?` and words ask back ----

#[test]
fn test_WB_ANSWER_254_an_ask_back_is_a_line_of_the_signed_answers_commit_and_its_question_stays_open() {
    let folder = formed_planner();
    let run = answer(&folder.path, &["175"], "1\n?which build is meant?\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    // The answer and the ask-back of one role are one commit. Its first line names each, the ask-back as `q2?planner`.
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175 q1>planner q2?planner\nq1: 1\nq2?planner: which build is meant?\n"]
    );
    let commit = git_text(&folder.path, &["cat-file", "commit", "refs/watchbill/plans/175"]).unwrap();
    assert!(commit.contains("\ngpgsig "), "{}", commit);
    // q1 is answered, and q2 is asked still.
    let out = shown(&folder.path, &["175", "--show"], "");
    assert!(out.contains("\nq2 (1 of 1): "), "{}", out);
    assert!(!out.contains("\nq1 ("), "{}", out);
}

#[test]
fn test_WB_ANSWER_254_each_role_that_asked_gets_its_ask_back_in_a_commit_of_its_own() {
    let folder = formed();
    // A space after the `?` is no part of the words.
    let run = answer(&folder.path, &["175"], "?  who may review it\n2\n? what is slow\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        posted(&folder.path, "175"),
        [
            "[answers] 175 q1?planner q2>planner\nq1?planner: who may review it\nq2: 2\n",
            "[answers] 175.tester q1?tester\nq1?tester: what is slow\n"
        ]
    );
    let out = shown(&folder.path, &["175", "--show"], "");
    assert!(
        out.contains("\nq1 (1 of 2): ") && out.contains("\ntester.q1 (2 of 2): "),
        "{}",
        out
    );
}

#[test]
fn test_WB_ANSWER_254_a_question_mark_with_no_words_is_a_slip_and_is_asked_again() {
    let folder = set_up();
    bodies(&folder.path, "175", &[FORMED_TESTER]);
    let out = shown(&folder.path, &["175"], "?\n?  \n??\n? ...\n? what is slow\n");
    assert_eq!(out.matches("tester.q1> ").count(), 5, "{}", out);
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175.tester q1?tester\nq1?tester: what is slow\n"]
    );
}

#[test]
fn test_WB_ANSWER_254_an_ask_back_with_a_control_character_is_asked_again() {
    let folder = set_up();
    bodies(&folder.path, "175", &[FORMED_TESTER]);
    let out = shown(&folder.path, &["175"], "? what\u{1b}[2J is slow\n? what is slow\n");
    assert!(!out.contains('\u{1b}'), "{:?}", out);
    assert_eq!(out.matches("tester.q1> ").count(), 2, "{}", out);
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175.tester q1?tester\nq1?tester: what is slow\n"]
    );
}

#[test]
fn test_WB_ANSWER_254_an_ask_back_asks_for_no_role_and_says_nothing_of_the_plan_s_file() {
    // The options of `ROLED` name roles; the questions of `PLANNER` say that they change the plan's file.
    for (on, body, typed) in [
        ("54", ROLED, "? which test\n? which file\n"),
        ("175", PLANNER, "? which event\n? how old\n"),
    ] {
        let folder = set_up();
        bodies(&folder.path, on, &[body]);
        let run = answer(&folder.path, &[on], typed);
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        assert!(!text(&run.stdout).contains("which role acts"), "{}", text(&run.stdout));
        let err = text(&run.stderr);
        assert!(
            !err.contains("changes the plan's file") && !err.contains("wb accept"),
            "{}",
            err
        );
        assert_eq!(posted(&folder.path, on).len(), 1, "{:?}", posted(&folder.path, on));
    }
}

#[test]
fn test_WB_ANSWER_254_an_input_that_ends_after_an_ask_back_writes_nothing() {
    let folder = formed_planner();
    let run = answer(&folder.path, &["175"], "? who may review it\n");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(
        !text(&run.stdout).contains("which role acts"),
        "it is no answer in words: {}",
        text(&run.stdout)
    );
    assert!(posted(&folder.path, "175").is_empty());
}

#[test]
fn test_WB_ANSWER_254_a_question_asked_back_is_answered_or_asked_back_again_in_a_later_run() {
    let folder = set_up();
    bodies(&folder.path, "175", &[FORMED_TESTER]);
    for typed in ["? what is slow\n", "? and who says so\n", "1\n"] {
        shown(&folder.path, &["175"], typed);
    }
    assert_eq!(
        posted(&folder.path, "175"),
        [
            "[answers] 175.tester q1?tester\nq1?tester: what is slow\n",
            "[answers] 175.tester q1?tester\nq1?tester: and who says so\n",
            "[answers] 175.tester q1>coder\nq1: 1\n"
        ]
    );
    let run = answer(&folder.path, &["175"], "");
    assert!(text(&run.stderr).contains("no open question"), "{}", text(&run.stderr));
}

// ---- WB-ANSWER-256: the names without the plan's hash ----

#[test]
fn test_WB_ANSWER_256_the_plan_is_named_once_at_the_top_and_no_heading_or_prompt_names_it() {
    let folder = set_up();
    let plan = plan_named(&folder.path, "brakes", "The brakes hold the train.");
    let planner = FORMED.replace("175", &plan);
    let tester = FORMED_TESTER.replace("175", &plan);
    stamps_on_ref(
        &folder.path,
        &plan,
        &[
            "[stamp] planner round 1",
            &planner.replacen("q2\n", "q2\n\n", 1),
            "[stamp] tester round 1",
            &tester.replacen("q1\n", "q1\n\n", 1),
        ],
    );
    // With a number that is no choice, the details, words (which ask for the role that acts) and a slip.
    for (args, typed) in [
        (&[plan.as_str(), "--show"][..], ""),
        (&[plan.as_str()][..], "9\nd\nin words\n\n..\n2\n1\n"),
    ] {
        let out = shown(&folder.path, args, typed);
        let first = out.lines().next().unwrap_or_default();
        assert!(first.contains(&plan) || first.contains("brakes"), "{}", out);
        assert!(
            !out.lines().skip(1).any(|line| line.contains(&plan)),
            "the plan is named once: {}",
            out
        );
        for heading in [
            "\nq1 (1 of 3): Decide: who builds",
            "\nq2 (2 of 3): Decide: is a build",
            "\ntester.q1 (3 of 3): Decide: is a slow",
        ] {
            assert!(out.contains(heading), "{}: {}", heading, out);
        }
        if !typed.is_empty() {
            for prompt in ["\nq1> ", "\nq2> ", "\ntester.q1> "] {
                assert!(out.contains(prompt), "{:?}: {}", prompt, out);
            }
        }
    }
}

// ---- WB-ANSWER-257: how to answer is said once ----

#[test]
fn test_WB_ANSWER_257_how_to_answer_is_said_once_before_the_first_question() {
    let folder = formed();
    let out = shown(&folder.path, &["175"], "\n\n\n");
    let (head, rest) = out
        .split_once("\nq1 (1 of 3): ")
        .unwrap_or_else(|| panic!("no heading of q1: {}", out));
    let head = head.to_lowercase().replace('`', "");
    assert!(head.contains('?') && head.contains("back"), "{}", out);
    for words in [
        "enter takes the suggestion",
        "a number takes that choice",
        "other text is the answer in words",
        "d shows the details",
    ] {
        assert!(head.contains(words), "{}: {}", words, out);
        assert!(
            !rest.to_lowercase().replace('`', "").contains(words),
            "{}: {}",
            words,
            out
        );
    }
}

#[test]
fn test_WB_ANSWER_257_a_question_with_no_suggestion_or_no_choice_has_no_help_of_its_own() {
    let folder = set_up();
    let none = one_question(
        "175",
        "Decide: what is the release called?",
        "Why it comes up: the issue gives it no name.",
    );
    bodies(&folder.path, "175", &[&none, STAMP, FORMED_TESTER]);
    let out = shown(&folder.path, &["175"], "\nEight Bells\n\n");
    assert!(!out.contains("There is no suggestion"), "{}", out);
    assert_eq!(
        out.to_lowercase().matches("is the answer in words").count(),
        1,
        "{}",
        out
    );
    // Enter, with nothing to take, says so and asks again.
    assert!(out.contains("q1 has no suggested answer."), "{}", out);
}

// ---- WB-ANSWER-258: the role in brackets only where the options do not all name the role that asked ----

#[test]
fn test_WB_ANSWER_258_the_role_that_asked_is_not_shown_where_every_option_names_it() {
    let tester = FORMED_TESTER
        .replace("(coder)", "(tester)")
        .replace("(person)", "(tester)");
    let old = ROLED.replace("(tester)", "(coder)").replace("(person)", "(coder)");
    for (on, body, gone, kept) in [
        (
            "175",
            FORMED,
            "(planner)",
            "  1. Split it in two, and you review the build half yourself.\n",
        ),
        (
            "175",
            tester.as_str(),
            "(tester)",
            "  2. A warning, which you write into the issue first.\n",
        ),
        // Not in the form: the role that asked says no more there.
        (
            "54",
            old.split("\nq4: ").next().unwrap(),
            "(coder)",
            "  1. Narrow the test to the function.\n",
        ),
    ] {
        let folder = set_up();
        let body = body.replacen("54.coder q3 q4", "54.coder q3", 1);
        bodies(&folder.path, on, &[&body]);
        let out = shown(&folder.path, &[on, "--show"], "");
        assert!(!out.contains(gone), "{}: {}", gone, out);
        assert!(out.contains(kept), "{}: {}", kept, out);
    }
    // It is written in the answer as before.
    let folder = formed_planner();
    shown(&folder.path, &["175"], "\n\n");
    assert_eq!(
        posted(&folder.path, "175"),
        ["[answers] 175 q1>planner q2>planner\nq1: 1\nq2: 2\n"]
    );
}

#[test]
fn test_WB_ANSWER_258_every_role_is_shown_where_an_option_names_another_and_a_word_that_is_no_role_stays() {
    let folder = set_up();
    let mixed = FORMED.replacen("2. (planner) Leave", "2. (person) Leave", 1).replacen(
        "1. (planner) A month,",
        "1. (optional) A month,",
        1,
    );
    bodies(&folder.path, "175", &[&mixed, STAMP, FORMED_TESTER]);
    let out = shown(&folder.path, &["175", "--show"], "");
    for kept in [
        "\n  1. (planner) Split it",
        "\n  2. (person) Leave",
        "\n  1. (optional) A month,",
        "\n  2. (planner) A year,",
        "\n  1. (coder) An error,",
        "\n  2. (person) A warning,",
    ] {
        assert!(out.contains(kept), "{:?}: {}", kept, out);
    }
}

// ---- WB-ANSWER-259: a question is one block ----

/// The three questions of `formed` as they are laid out, each with its heading and no prompt.
const BLOCKS: [&str; 3] = [
    "q1 (1 of 3): Decide: who builds the release half, the agents or you?
  Why it comes up: the issue changes how wb is packaged. A plan may not touch that, so one half is left open.
  1. Split it in two, and you review the build half yourself.
  2. Leave the build half out, and say so in the issue.
  Suggested: 1, because each half is then reviewed by the one who may change it.
",
    "q2 (2 of 3): Decide: is a build kept for a month or for a year?
  Why it comes up: the issue wants old builds to go. It does not say when.
  1. A month, which is enough to go back one release.
  2. A year, which takes more room.
  Suggested: 2, because a release is asked for long after.
",
    "tester.q1 (3 of 3): Decide: is a slow brake an error or a warning?
  Why it comes up: the issue wants the driver told. It leaves open how loudly.
  1. (coder) An error, which stops the train.
  2. (person) A warning, which you write into the issue first.
  Suggested: 1, because a slow brake is a danger.
",
];

#[test]
fn test_WB_ANSWER_259_a_question_is_one_block_with_one_blank_line_between_two() {
    let folder = formed();
    let out = shown(&folder.path, &["175", "--show"], "");
    assert!(out.ends_with(&format!("\n\n{}", BLOCKS.join("\n"))), "{}", out);
    assert!(!out.contains("\n\n\n"), "{}", out);

    // Asked: the prompt stands under the block. What is typed ends its line, and is not in what `wb` writes.
    let out = shown(&folder.path, &["175"], "\n\n\n");
    let asked = format!("\n\n{}q1> \n{}q2> \n{}tester.q1> ", BLOCKS[0], BLOCKS[1], BLOCKS[2]);
    assert!(out.contains(&asked), "{}", out);
    assert!(!out.contains("\n\n\n"), "{}", out);
}

#[test]
fn test_WB_ANSWER_259_a_question_not_in_the_form_is_one_block_too() {
    let folder = two_roles();
    let out = shown(&folder.path, &["175", "--show"], "");
    let from = out
        .find("\nq1 (1 of 3): ")
        .unwrap_or_else(|| panic!("no heading of q1: {}", out));
    // Two blank lines: the one before q2 and the one before the tester's.
    assert_eq!(out[from + 1..].matches("\n\n").count(), 2, "{}", out);
}

// ---- WB-ANSWER-260: a question not in the form is shown whole, and it is said ----

#[test]
fn test_WB_ANSWER_260_a_question_with_no_decide_or_no_why_it_comes_up_is_shown_whole_and_said_not_in_the_form() {
    let no_decide = one_question(
        "175",
        "Who builds the release half?",
        "Why it comes up: a plan may not touch it.\n\n1. (planner) The agents.\n\nDetails: `build.rs` holds it.",
    );
    let no_why = one_question(
        "175",
        "Decide: who builds the release half?",
        "1. (planner) The agents.\n\nDetails: `build.rs` holds it.",
    );
    let old = one_question(
        "175",
        "Who builds the release half?",
        "Why it matters: a plan may not touch it.\n\n1. (planner) The agents.\n\nSuggested: 1, because `build.rs` holds it.\n\nchanges the plan's file: yes",
    );
    let bare = "[questions] 175 q1\nq1: Who builds the release half? `build.rs` holds it.\n".to_string();
    for question in [&no_decide, &no_why, &old, &bare] {
        let folder = set_up();
        bodies(&folder.path, "175", &[question, STAMP, FORMED_TESTER]);
        for (args, typed) in [(&["175", "--show"][..], ""), (&["175"][..], "the agents\n\n1\n")] {
            let typed = if *question == bare && !typed.is_empty() {
                "the agents\n1\n"
            } else {
                typed
            };
            let out = shown(&folder.path, args, typed);
            let (first, second) = out
                .split_once("\ntester.q1 (2 of 2): ")
                .unwrap_or_else(|| panic!("no heading of tester.q1: {}", out));
            let first = first
                .split_once("\nq1 (1 of 2): ")
                .map(|(_, block)| block)
                .unwrap_or("");
            assert!(first.contains("not in the form"), "{}", out);
            // The question beside it is in the form, and nothing is said of it.
            assert!(!second.contains("not in the form"), "{}", out);
            // Whole: every line of it but its first, the folding and the roles that say no more.
            for line in question.lines().skip(1) {
                let line = line.trim_start_matches("q1: ").replace("(planner) ", "");
                if line.is_empty() || line == "<details>" || line == "</details>" {
                    continue;
                }
                assert!(first.contains(&line), "{}: {}", line, out);
            }
        }
        // It is answered as any other.
        assert!(posted(&folder.path, "175")[0].contains("\nq1: the agents\n"));
    }
}

// ---- WB-ANSWER-262: the question that another replaces is closed ----

/// The questions commit of one question of `prefix`, `name`, whose line `replaces:` names `replaced`.
fn asked_again(prefix: &str, name: &str, replaced: &str) -> String {
    format!(
        "[questions] {} {}\n\n{}: Decide: who signs the release half?\n<details>\n\nreplaces: {}\n\nWhy it comes up: you asked who may review it. The one who signs it does.\n\n1. ({role}) You sign it.\n2. ({role}) The agents sign it.\n\nSuggested: 1, because only you may.\n\n</details>\n",
        prefix,
        name,
        name,
        replaced,
        role = prefix.split_once('.').map_or("planner", |(_, role)| role)
    )
}

#[test]
fn test_WB_ANSWER_262_wb_answer_does_not_ask_the_question_that_another_replaces() {
    let folder = formed_planner();
    shown(&folder.path, &["175"], "? who may review it\n2\n");
    stamps_on_ref(
        &folder.path,
        "175",
        &["[stamp] planner round 2", &asked_again("175", "q3", "q1")],
    );
    let out = shown(&folder.path, &["175", "--show"], "");
    assert!(
        out.contains("\nq3 (1 of 1): Decide: who signs the release half?"),
        "{}",
        out
    );
    assert!(!out.contains("who builds the release half"), "{}", out);
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/175"]);
    // It takes no answer either.
    let run = answer(&folder.path, &["175", "q1", "1"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("no open question"), "{}", text(&run.stderr));
    assert_eq!(git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/175"]), tip);
    // The new one is answered, and none is left.
    shown(&folder.path, &["175"], "1\n");
    let run = answer(&folder.path, &["175"], "");
    assert!(text(&run.stderr).contains("no open question"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_ANSWER_262_a_line_replaces_closes_only_a_question_of_its_own_role_that_was_asked_back() {
    // q1 of the planner and q1 of the tester are asked back; then a question that says it replaces one is asked.
    for (prefix, name, replaced, open) in [
        ("175", "q3", "q1", &["tester.q1", "q3"][..]),
        ("175.tester", "q2", "q1", &["q1", "tester.q2"]),
        // Another role's, one that was never asked, itself, and one that was answered and not asked back.
        ("175", "q3", "tester.q1", &["q1", "tester.q1", "q3"]),
        ("175", "q3", "q9", &["q1", "tester.q1", "q3"]),
        ("175", "q3", "q3", &["q1", "tester.q1", "q3"]),
        ("175", "q3", "q2", &["q1", "tester.q1", "q3"]),
    ] {
        let folder = formed();
        shown(&folder.path, &["175"], "? who may review it\n2\n? what is slow\n");
        stamps_on_ref(&folder.path, "175", &[&asked_again(prefix, name, replaced)]);
        let out = shown(&folder.path, &["175", "--show"], "");
        let headings: Vec<&str> = out
            .lines()
            .filter(|line| line.contains(&format!(" of {}): ", open.len())))
            .filter_map(|line| line.split(' ').next())
            .collect();
        assert_eq!(headings, open, "{} {} replaces {}: {}", prefix, name, replaced, out);
    }
}

#[test]
fn test_WB_ANSWER_262_the_line_replaces_reads_a_name_as_wb_answer_does_held_to_the_role_that_asks() {
    const PLANNER: [&str; 2] = ["tester.q1", "q3"];
    const TESTER: [&str; 2] = ["q1", "tester.q2"];
    const NONE: [&str; 3] = ["q1", "tester.q1", "q3"];
    const NONE_OF_TESTER: [&str; 3] = ["q1", "tester.q1", "tester.q2"];
    for (prefix, name, replaced, open) in [
        ("175", "q3", "planner.q1", &PLANNER[..]),
        ("175", "q3", "175.q1", &PLANNER),
        ("175", "q3", "`q1`", &PLANNER),
        ("175", "q3", "`175.q1`.", &PLANNER),
        ("175.tester", "q2", "tester.q1", &TESTER),
        ("175.tester", "q2", "175.tester.q1", &TESTER),
        ("175.tester", "q2", "`tester.q1`", &TESTER),
        // Another role's or another plan's, whatever form it has.
        ("175", "q3", "175.tester.q1", &NONE),
        ("175", "q3", "coder.q1", &NONE),
        ("175", "q3", "176.q1", &NONE),
        ("175.tester", "q2", "planner.q1", &NONE_OF_TESTER),
        ("175.tester", "q2", "175.q1", &NONE_OF_TESTER),
        ("175.tester", "q2", "176.tester.q1", &NONE_OF_TESTER),
        // One name and nothing else: a line of two, or of a name and words, closes none.
        ("175", "q3", "q1, q2", &NONE),
        ("175", "q3", "q1 q2", &NONE),
        ("175", "q3", "q1 (who builds it)", &NONE),
        ("175", "q3", "", &NONE),
    ] {
        let folder = formed();
        shown(&folder.path, &["175"], "? who may review it\n2\n? what is slow\n");
        stamps_on_ref(&folder.path, "175", &[&asked_again(prefix, name, replaced)]);
        let out = shown(&folder.path, &["175", "--show"], "");
        let headings: Vec<&str> = out
            .lines()
            .filter(|line| line.contains(&format!(" of {}): ", open.len())))
            .filter_map(|line| line.split(' ').next())
            .collect();
        assert_eq!(headings, open, "{} {} replaces {}: {}", prefix, name, replaced, out);
    }
}

#[test]
fn test_WB_ANSWER_262_amend_of_a_question_that_another_replaces_does_not_say_that_it_is_open() {
    let folder = formed_planner();
    shown(&folder.path, &["175"], "? who may review it\n2\n");
    // Asked back, it is open still, and the refusal says so.
    let run = answer(&folder.path, &["175", "--amend", "q1", "1"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("175.q1 is open"), "{}", text(&run.stderr));
    stamps_on_ref(
        &folder.path,
        "175",
        &["[stamp] planner round 2", &asked_again("175", "q3", "q1")],
    );
    let tip = git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/175"]);

    let run = answer(&folder.path, &["175", "--amend", "q1", "1"], "");

    let said = text(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", said);
    assert!(!said.contains("is open"), "{}", said);
    assert!(
        said.contains("the question 175.q1 was replaced by a later question, and has no answer to amend"),
        "{}",
        said
    );
    assert_eq!(git_text(&folder.path, &["rev-parse", "refs/watchbill/plans/175"]), tip);
}

#[test]
fn test_WB_ANSWER_262_a_question_the_person_did_not_ask_back_is_not_closed_by_a_round() {
    // No model takes a question from the person: only an ask-back opens the way for another in its place.
    let folder = formed_planner();
    stamps_on_ref(
        &folder.path,
        "175",
        &["[stamp] planner round 2", &asked_again("175", "q3", "q1")],
    );
    let out = shown(&folder.path, &["175", "--show"], "");
    for heading in ["\nq1 (1 of 3): ", "\nq2 (2 of 3): ", "\nq3 (3 of 3): "] {
        assert!(out.contains(heading), "{}: {}", heading, out);
    }
}
