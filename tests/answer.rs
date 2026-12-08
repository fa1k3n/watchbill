//! `wb answer` (#145): the open questions of an issue shown in full in the terminal, one at a time, and the answers
//! posted in one comment per role. It is run as a person runs it, in a repository made for the test, with what
//! a person types on standard input. The patterns of `watchbill.yml` are small commands over files of a folder
//! `.tracker/` that git does not see: stand-ins, never the network.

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
    folder
}

/// The whole comments of an issue (or `change-<n>`), as `issue_comment_bodies` prints them: each body and a NUL
/// byte. After every second one a line break follows, as `gh --jq` prints one.
fn bodies(folder: &Path, on: &str, all: &[&str]) {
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

/// The comments posted on an issue (or `change-<n>`), in the order they were posted.
fn posted(folder: &Path, on: &str) -> Vec<String> {
    let mut found = Vec::new();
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

// ---- WB-ANSWER-1: each open question shown in full, one at a time ----

#[test]
fn test_WB_ANSWER_1_each_open_question_is_shown_in_full() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175"], "\n\n\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    for what in [
        "175.q1",
        "Which name does the event use for where its task came from?",
        "Why it matters: the name goes into the schema of every event.",
        "1. `task_from`, with the values `env` and `branch`.",
        "2. Another name.",
        "Suggested: 1, because it is the issue's own example.",
        "175.q2",
        "How is an event with no source read?",
        "Suggested: 2, because the branch is newer.",
        "175.tester.q1",
        "Is a clause with no test the tester may write left without one?",
        "Why it matters: nothing fails if the clause breaks.",
        "2. Leave the clause without a test.",
    ] {
        assert!(out.contains(what), "{}: {}", what, out);
    }
    // Laid out plainly: the folding of the tracker is not shown.
    assert!(!out.contains("<details>") && !out.contains("</details>"), "{}", out);
}

#[test]
fn test_WB_ANSWER_1_the_questions_are_shown_one_at_a_time_in_the_order_they_were_asked() {
    let folder = two_roles();
    // Nothing is typed: the first question is shown, and the next is not.
    let run = answer(&folder.path, &["175"], "");
    let out = text(&run.stdout);
    assert!(out.contains("Which name does the event use"), "{}", out);
    assert!(!out.contains("How is an event with no source read?"), "{}", out);
    assert!(!out.contains("Is a clause with no test"), "{}", out);
    // Answered one by one, they come in the order they were asked.
    let run = answer(&folder.path, &["175"], "\n\n\n");
    let out = text(&run.stdout);
    let at = |what: &str| out.find(what).unwrap_or_else(|| panic!("{}: {}", what, out));
    assert!(
        at("Which name does the event use") < at("How is an event with no source read?"),
        "{}",
        out
    );
    assert!(
        at("How is an event with no source read?") < at("Is a clause with no test"),
        "{}",
        out
    );
}

#[test]
fn test_WB_ANSWER_1_a_question_that_is_answered_is_not_shown() {
    let folder = set_up();
    bodies(&folder.path, "175", &[PLANNER, "[answers] 175 q1\nq1: 2\n", TESTER]);
    let run = answer(&folder.path, &["175"], "\n\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    assert!(!out.contains("Which name does the event use"), "{}", out);
    assert!(out.contains("How is an event with no source read?"), "{}", out);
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

// ---- WB-ANSWER-4: what it will post is said, then one comment per role ----

#[test]
fn test_WB_ANSWER_4_it_says_what_it_will_post_before_it_posts() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175"], "\n\n\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let err = text(&run.stderr);
    let said = err
        .find("[answers] 175 q1 q2\nq1: 1\nq2: 2\n")
        .unwrap_or_else(|| panic!("{}", err));
    let first = err.find("POSTED 175").unwrap_or_else(|| panic!("{}", err));
    assert!(said < first, "{}", err);
    let said = err
        .find("[answers] 175.tester q1\nq1: 1\n")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(said < err.rfind("POSTED 175").unwrap(), "{}", err);
    assert!(err.contains("issue_comment"), "{}", err);
}

#[test]
fn test_WB_ANSWER_4_one_comment_is_posted_per_role_its_first_line_naming_the_questions() {
    let folder = two_roles();
    let run = answer(&folder.path, &["175"], "\n\n\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let all = posted(&folder.path, "175");
    assert_eq!(all.len(), 2, "{:?}", all);
    assert_eq!(all[0], "[answers] 175 q1 q2\nq1: 1\nq2: 2\n");
    assert_eq!(all[1], "[answers] 175.tester q1\nq1: 1\n");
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
    assert!(err.find("POSTED 175").unwrap() < said, "{}", err);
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

// ---- WB-ANSWER-13: a change with no plan ----

#[test]
fn test_WB_ANSWER_13_the_questions_of_a_change_are_answered_on_the_change() {
    let folder = set_up();
    let review = "[questions] 9.reviewer q1\nq1: Is the message right?\n<details>\n\n1. Yes.\n2. No.\n\nSuggested: 1, because it says what happened.\n\nchanges the plan's file: no\n\n</details>\n";
    bodies(&folder.path, "change-9", &[review]);
    let run = answer(&folder.path, &["--change", "9"], "2\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(posted(&folder.path, "change-9"), ["[answers] 9.reviewer q1\nq1: 2\n"]);
    assert!(text(&run.stderr).contains("change_comment"), "{}", text(&run.stderr));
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

// ---- WB-ANSWER-17: what a marker took back ----

#[test]
fn test_WB_ANSWER_17_a_question_taken_back_by_a_marker_is_not_shown() {
    let folder = set_up();
    bodies(&folder.path, "175", &[STAMP, TESTER, "[revert] tester round 1\n"]);
    let run = answer(&folder.path, &["175"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        !text(&run.stdout).contains("Is a clause with no test"),
        "{}",
        text(&run.stdout)
    );
    assert!(posted(&folder.path, "175").is_empty());
}

#[test]
fn test_WB_ANSWER_17_an_answer_taken_back_by_a_marker_leaves_its_question_open() {
    let folder = set_up();
    bodies(
        &folder.path,
        "175",
        &[
            TESTER,
            STAMP,
            "[answers] 175.tester q1\nq1: 2\n",
            "[revert] tester round 1\n",
        ],
    );
    let run = answer(&folder.path, &["175"], "\n");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        text(&run.stdout).contains("Is a clause with no test"),
        "{}",
        text(&run.stdout)
    );
    assert_eq!(posted(&folder.path, "175"), ["[answers] 175.tester q1\nq1: 1\n"]);
}

// ---- WB-ANSWER-18: a pattern that is not there ----

#[test]
fn test_WB_ANSWER_18_without_issue_comment_bodies_or_issue_comment_it_ends_with_1_and_posts_nothing() {
    for key in ["issue_comment_bodies", "issue_comment"] {
        let folder = two_roles();
        let kept: String = read(&config(&folder.path))
            .lines()
            .filter(|line| !line.starts_with(&format!("{}:", key)))
            .map(|line| format!("{}\n", line))
            .collect();
        fs::write(config(&folder.path), kept).unwrap();
        commit_config(&folder.path);
        let run = answer(&folder.path, &["175", "--suggested"], "");
        assert_eq!(code(&run), Some(1), "{}: {}", key, text(&run.stderr));
        assert!(
            text(&run.stderr).contains(&format!("`{}`", key)),
            "{}: {}",
            key,
            text(&run.stderr)
        );
        assert!(posted(&folder.path, "175").is_empty(), "{}", key);
    }
}

#[test]
fn test_WB_ANSWER_18_a_failing_pattern_ends_with_1_and_posts_nothing() {
    let folder = two_roles();
    let run = answer(&folder.path, &["176", "--suggested"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("issue_comment_bodies"),
        "{}",
        text(&run.stderr)
    );
}

// ---- WB-ANSWER-19: used wrongly ----

#[test]
fn test_WB_ANSWER_19_it_used_wrongly_ends_with_2_and_posts_nothing() {
    let folder = two_roles();
    for args in [
        vec![],
        vec!["175", "--change", "9"],
        vec!["175", "--suggested", "tester.q1"],
        vec!["175", "tester.q1"],
        vec!["175", "q1", "1", "tester.q1"],
        vec!["175", "tester.q1", "2", "more"],
        vec![".175"],
        vec!["175", "--soon"],
        vec!["175", "tester.q1", "two\nlines"],
    ] {
        let run = answer(&folder.path, &args, "\n\n\n");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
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

// ---- WB-ANSWER-29 to 33: --show reads the questions and answers none (#225) ----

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
        out.find("175.q1").unwrap() < out.find("175.tester.q1").unwrap(),
        "{}",
        out
    );
    assert!(out.contains("changes the plan's file: yes"), "{}", out);
    assert!(out.contains("changes the plan's file: no"), "{}", out);
    assert!(!out.contains("> "), "it asks nothing: {}", out);
    assert!(
        out.contains("\n\n175.tester.q1"),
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
    assert!(out.contains("175.tester.q1"), "{}", out);
    assert!(!out.contains("175.q1"), "{}", out);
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

#[test]
fn test_WB_ANSWER_33_show_with_change_prints_the_open_questions_of_the_change() {
    let folder = set_up();
    bodies(&folder.path, "change-9", &[&TESTER.replace("175.", "9.")]);
    let run = answer(&folder.path, &["--show", "--change", "9"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    assert!(
        out.contains("Is a clause with no test the tester may write left without one?"),
        "{}",
        out
    );
    assert!(posted(&folder.path, "change-9").is_empty());
}

#[test]
fn test_WB_ANSWER_34_show_needs_no_post_pattern() {
    let folder = set_up();
    bodies(&folder.path, "175", &[PLANNER, STAMP, TESTER]);
    let file = config(&folder.path);
    let kept: String = fs::read_to_string(&file)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with("issue_comment:"))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(&file, kept).unwrap();
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "No post pattern"]);
    let run = answer(&folder.path, &["175", "--show"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(text(&run.stdout).contains("175.tester.q1"), "{}", text(&run.stdout));
    let asked = answer(&folder.path, &["175"], "\n\n\n");
    assert_eq!(
        code(&asked),
        Some(1),
        "answering still needs it: {}",
        text(&asked.stderr)
    );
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
    assert!(err.find("POSTED 54").unwrap() < said, "{}", err);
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
    let readme = fs::read_to_string(root.join("README.md")).unwrap();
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
