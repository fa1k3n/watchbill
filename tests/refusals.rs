//! The rules of the layout (#180): each refusal of each command says whether it is a limit or a guard, a guard
//! names the flag that passes it, and the plumbing's standard output is fixed. Run as a person runs `wb`, in a
//! repository made for the test; the patterns are small commands over files of a folder `.tracker/` that git
//! does not see: stand-ins, never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Output;

/// The stand-in that posts: each comment is kept whole in `.tracker/posted-<on>-<n>`.
const POST: &str = "n=$(ls .tracker | grep -c \"^posted-$1-\")\ncat > \".tracker/posted-$1-$n\"\n";

/// A repository set up by `wb init --yes`, with the stand-in patterns, issue 174 accepted and committed, and a
/// folder `.tracker/` that git ignores.
fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let patterns = "issue_comments: \"cat .tracker/{issue}.comments\"
issue_comment_bodies: \"cat .tracker/{issue}.bodies\"
issue_comment: \"sh .tracker/post.sh {issue}\"
";
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(patterns.as_bytes()).unwrap();
    put(&folder.path, ".git/info/exclude", ".tracker/\n");
    put(&folder.path, ".tracker/post.sh", POST);
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    // Since #659 the questions and answers are commits on the plan's ref, and an answer is signed with the role `answer`.
    signing_as(&folder.path, "accept,start,answer");
    issues_ready(&folder.path, &["174"]);
    folder
}

/// Each of `bodies`, a questions comment as a test gave it, as a commit on the plan's ref of `plan`, where `wb answer`
/// reads it since #659: its first line, the header, an empty line, the rest.
fn asked_on_ref(folder: &Path, plan: &str, bodies: &[&str]) {
    let messages: Vec<String> = bodies
        .iter()
        .map(|body| {
            let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
            format!("{}\n\n{}", first, rest)
        })
        .collect();
    let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
    stamps_on_ref(folder, plan, &messages);
}

/// The comments posted on an issue, in the order they were posted.
fn posted(folder: &Path, on: &str) -> Vec<String> {
    (0..)
        .map_while(|n| fs::read_to_string(folder.join(".tracker").join(format!("posted-{}-{}", on, n))).ok())
        .collect()
}

/// The first line of standard error that starts with `<name>: limit: ` or `<name>: guard: `, if there is one.
fn labelled<'a>(err: &'a str, name: &str) -> Option<&'a str> {
    let (limit, guard) = (format!("{}: limit: ", name), format!("{}: guard: ", name));
    err.lines()
        .find(|line| line.starts_with(&limit) || line.starts_with(&guard))
}

/// The run ended with 1, and its standard error holds a refusal of `name` that starts with `kind`.
fn refused_as(run: &Output, name: &str, kind: &str) -> String {
    let err = text(&run.stderr);
    assert_eq!(code(run), Some(1), "{}", err);
    let line =
        labelled(&err, name).unwrap_or_else(|| panic!("no line of {} starts with limit: or guard:\n{}", name, err));
    assert!(line.starts_with(&format!("{}: {}: ", name, kind)), "{}", err);
    err
}

// ---- WB-CMD-27: each refusal of each command holds limit: or guard: ----

#[test]
fn test_WB_CMD_334_a_refusal_of_each_command_starts_with_limit_after_the_command_s_name() {
    let folder = set_up();
    let at = &folder.path;
    // init: the files are there already.
    refused_as(&wb(at, &["init", "--yes"], ""), "wb init", "limit");
    // prompt and start: a role the revision does not have, and a role started out of a person's sight.
    refused_as(&wb(at, &["prompt", "captain", "174"], ""), "wb prompt", "limit");
    let organisation = folder_named("organisation");
    let org = organisation.path.join("organisation.yml");
    fs::write(&org, "levels: [public]\nrunners:\n  stand-in:\n    tools: this machine\n    model: none\n    agreement: none\n    up_to: public\n    start: [/bin/true]\n    reach: []\n").unwrap();
    refused_as(
        &start_with(at, &org, false, &["start", "coder", "174", "--runner", "stand-in"]),
        "wb start coder",
        "limit",
    );
    // accept: no plan's file.
    refused_as(&wb(at, &["accept", "999"], ""), "wb accept", "limit");
    // view: an issue with no file.
    refused_as(&wb(at, &["view", "999", "coder"], ""), "wb view", "limit");
    // answer: no open question of that name.
    asked_on_ref(at, "174", &[PLANNER]);
    refused_as(&wb(at, &["answer", "174", "q9", "1"], ""), "wb answer", "limit");
    // upgrade: the repository is pinned to a version newer than the installed one.
    let yml = read(&config(at)).replace(&format!("watchbill: {}", REVISION), "watchbill: 999.0.0");
    fs::write(config(at), yml).unwrap();
    refused_as(&wb(at, &["upgrade"], ""), "wb upgrade", "limit");
    // status and view: watchbill.yml over its bound in HEAD (#261).
    let mut big = read(&config(at));
    big.push_str(&format!("# {}\n", "x".repeat(2 * 1024 * 1024)));
    fs::write(config(at), big).unwrap();
    commit_config(at);
    refused_as(&wb(at, &["status"], ""), "wb status", "limit");
    refused_as(&wb(at, &["view", "174", "coder"], ""), "wb view", "limit");
    // Exit 2, used wrongly or not set up, is no refusal and has no label.
    for args in [&["plan", "accept"][..], &["view", "174"], &["prompt"], &["start"]] {
        let run = wb(at, args, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        let err = text(&run.stderr);
        assert!(
            !err.contains(": limit: ") && !err.contains(": guard: "),
            "{:?}: {}",
            args,
            err
        );
    }
}

#[test]
fn test_WB_CMD_334_a_refusal_of_wb_revision_starts_with_limit() {
    let empty = folder();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = watchbill::revision(&[], &empty.path, &mut out, &mut err);
    assert_eq!(status, 1);
    let err = text(&err);
    assert!(
        labelled(&err, "wb revision").is_some_and(|line| line.starts_with("wb revision: limit: ")),
        "{}",
        err
    );
}

#[test]
fn test_WB_CMD_334_a_refusal_of_several_lines_carries_the_label_on_its_first() {
    // Since #725 (gap 19f of #721): `wb accept -v` of a plan with two questions open, whose names follow the refusal.
    let folder = set_up();
    // The plan's file is read from the plan's ref (#404), and the questions are asked on it (#659).
    file_on_ref(
        &folder.path,
        "175",
        &BARE_ISSUE.replace("{issue}", "175").replace(
            "questions: []\n",
            "questions:\n  - '175.q1: Which name?'\n  - '175.q2: Which value?'\n",
        ),
    );
    asked_on_ref(
        &folder.path,
        "175",
        &["[questions] 175 q1 q2\nq1: Which name?\n\nq2: Which value?\n"],
    );
    let err = refused_as(
        &wb(&folder.path, &["accept", "-v", "175", "--no-commit"], ""),
        "wb accept",
        "limit",
    );
    let first = err
        .lines()
        .position(|line| line.starts_with("wb accept: limit: "))
        .unwrap();
    assert!(
        err.lines().nth(first).unwrap().contains("has 2 questions open"),
        "{}",
        err
    );
    assert!(err.lines().nth(first + 1).unwrap().starts_with('\t'), "{}", err);
    assert!(err.lines().nth(first + 2).unwrap().starts_with('\t'), "{}", err);
    // The label is on the first line alone.
    assert_eq!(
        err.lines().filter(|line| line.starts_with("wb accept: ")).count(),
        1,
        "{}",
        err
    );
}

// ---- WB-CMD-28 and WB-CMD-29: a guard names its flag, and the flag passes it ----

/// A repository set up as `set_up` makes it, on `main`, with the plan's file of 54 on the plan's ref (#404) and no
/// branch of 54.
fn not_on_the_branch() -> Folder {
    let folder = set_up();
    file_on_ref(&folder.path, "54", &BARE_ISSUE.replace("{issue}", "54"));
    folder
}

#[test]
fn test_WB_CMD_28_wb_accept_of_the_plan_s_file_on_another_branch_is_no_guard_and_help_names_no_commit() {
    // Since #404 the acceptance commits nothing on the branch, and the guard of a checkout on another branch is gone.
    let folder = not_on_the_branch();
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        labelled(&text(&run.stderr), "wb accept").is_none(),
        "{}",
        text(&run.stderr)
    );
    assert!(!acceptance_tags(&folder.path, "54").is_empty());
    let help = wb(&folder.path, &["help", "accept"], "");
    assert!(text(&help.stdout).contains("--no-commit"), "{}", text(&help.stdout));
}

#[test]
fn test_WB_CMD_29_no_commit_of_wb_accept_on_another_branch_posts_no_notice_and_writes_no_file() {
    // Since #404 `wb accept` commits nothing on a branch, so `--no-commit` passes no guard.
    assert!(!watchbill::refusal::GUARDS
        .iter()
        .any(|(command, _)| *command == "accept"));
    let folder = not_on_the_branch();
    let run = wb(&folder.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        labelled(&text(&run.stderr), "wb accept").is_none(),
        "{}",
        text(&run.stderr)
    );
    // Since #404 the tag on the plan's ref is the acceptance: no `.accepted`, and `--no-commit` posts no notice.
    assert!(!folder.path.join(".watchbill/plans/54.accepted").exists());
    assert!(!acceptance_tags(&folder.path, "54").is_empty());
    assert!(posted(&folder.path, "54").is_empty());
}

#[test]
fn test_WB_CMD_28_each_flag_that_passes_a_guard_is_a_flag_of_its_command() {
    let folder = folder();
    for (command, flag) in watchbill::refusal::GUARDS {
        let help = wb(&folder.path, &["help", command], "");
        assert_eq!(code(&help), Some(0), "{}", text(&help.stderr));
        assert!(
            text(&help.stdout).contains(flag),
            "{} is not in wb help {}:\n{}",
            flag,
            command,
            text(&help.stdout)
        );
    }
    // No general `--force`: no command has it.
    assert!(!watchbill::USAGE.contains("--force"));
}

// ---- WB-CMD-30: the plumbing's standard output is fixed ----

#[test]
fn test_WB_CMD_30_a_refusal_of_the_plumbing_is_said_on_standard_error_only() {
    let folder = set_up();
    // prompt: nothing on standard output, the label on standard error.
    let run = wb(&folder.path, &["prompt", "captain", "174"], "");
    assert_eq!(text(&run.stdout), "");
    refused_as(&run, "wb prompt", "limit");
    // revision: the same.
    let empty = self::folder();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(watchbill::revision(&[], &empty.path, &mut out, &mut err), 1);
    assert!(out.is_empty());
    assert!(text(&err).starts_with("wb revision: limit: "), "{}", text(&err));
    // check: a difference is an answer, not a refusal. Its lines stay as they were, with no label on either stream.
    let file: PathBuf = folder.path.join(".watchbill/revision/models.yml");
    let mut bytes = fs::read(&file).unwrap_or_default();
    bytes.extend_from_slice(b"\n# changed\n");
    fs::write(&file, bytes).unwrap();
    let run = wb(&folder.path, &["check"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    let (out, err) = (text(&run.stdout), text(&run.stderr));
    assert!(
        out.lines()
            .last()
            .is_some_and(|line| line.starts_with("1 difference. ")),
        "{}",
        out
    );
    assert!(
        !out.contains("limit:") && !out.contains("guard:") && !err.contains("limit:") && !err.contains("guard:"),
        "{}{}",
        out,
        err
    );
}

// ---- WB-CMD-31: a refusal written without a label fails a test ----

/// The lines of `src/` that may end a command with 1 by a shape a refusal takes: `return 1`, `Err(1)`, `code = 1;`,
/// `=> 1,`, a line `1`, `{ 1 }`, `; 1 }`, `exit(1)` or `_exit(1)`, and `1 as`. Each is allowed only with a comment
/// `// not a refusal:` or a mark `refusal::answer()` on it or on the line above: every refusal goes through
/// `refusal::limit`, `refusal::guard` or `refusal::say`, which write the label and give the 1. This is the second
/// net: the first is `refusal::ended`, which every command's status passes (WB-CMD-34).
#[test]
fn test_WB_CMD_31_every_site_that_ends_with_1_writes_through_refusal_or_says_why_it_is_none() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bare = Vec::new();
    let mut files: Vec<PathBuf> = fs::read_dir(&src)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    files.sort();
    assert!(
        files.iter().any(|path| path.ends_with("refusal.rs")),
        "src/refusal.rs is not there"
    );
    for path in files
        .iter()
        .filter(|path| !path.ends_with("refusal.rs") && !path.ends_with("main.rs"))
    {
        let text = fs::read_to_string(path).unwrap();
        // The tests inside a file are no command.
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        let lines: Vec<&str> = code.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let shapes = [
                "return 1;",
                "return 1 ",
                "Err(1)",
                "code = 1;",
                "{ 1 }",
                "; 1 }",
                "exit(1)",
                "1 as ",
            ];
            let ends =
                shapes.iter().any(|shape| trimmed.contains(shape)) || trimmed.ends_with("=> 1,") || trimmed == "1";
            if !ends {
                continue;
            }
            let said = lines[at.saturating_sub(1)..=at]
                .iter()
                .any(|line| line.contains("// not a refusal:") || line.contains("refusal::answer()"));
            if !said {
                bare.push(format!(
                    "{}:{}: {}",
                    path.file_name().unwrap().to_string_lossy(),
                    at + 1,
                    trimmed
                ));
            }
        }
    }
    assert!(
        bare.is_empty(),
        "these end with 1 and neither write through refusal nor say why they are no refusal:\n{}",
        bare.join("\n")
    );
}

#[test]
fn test_WB_CMD_31_the_refusal_functions_write_the_label_and_give_1() {
    let mut err = Vec::new();
    assert_eq!(watchbill::refusal::limit(&mut err, "wb x", "it is not there."), 1);
    assert_eq!(text(&err), "wb x: limit: it is not there.\n");
    let mut err = Vec::new();
    assert_eq!(
        watchbill::refusal::guard(&mut err, "wb x", "--ignore-y", "a y is there; --ignore-y passes it."),
        1
    );
    assert_eq!(text(&err), "wb x: guard: a y is there; --ignore-y passes it.\n");
}

// ---- WB-CMD-34: every command's status passes one place, which holds that a 1 was said or marked ----

/// `refusal::ended` after `before`, in a thread of its own: whether it panicked, and what it said.
fn ended_after(before: fn(&mut Vec<u8>), code: i32) -> (bool, String) {
    std::thread::spawn(move || {
        let mut err = Vec::new();
        watchbill::refusal::begin();
        before(&mut err);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            watchbill::refusal::ended(code, &mut err)
        }));
        (caught.is_err(), text(&err))
    })
    .join()
    .unwrap()
}

#[test]
fn test_WB_CMD_34_a_1_with_no_refusal_said_and_no_answer_marked_fails_in_a_test_build() {
    // The check of `refusal::ended` is made only in a build with debug assertions, so that no abort reaches an
    // installed `wb`; the RPM's `%check` runs the tests in the release profile, where there is nothing to check.
    if !cfg!(debug_assertions) {
        eprintln!("nothing checked: this build has no debug assertions, and refusal::ended checks only in one");
        return;
    }
    let (panicked, err) = ended_after(|_| {}, 1);
    assert!(panicked, "{}", err);
    assert!(err.contains("a fault in wb") && err.contains("limit:"), "{}", err);
    // A refusal written by `refusal`, or a mark of an answer, lets the 1 through; 0 and 2 always go through.
    assert!(
        !ended_after(
            |err| {
                watchbill::refusal::limit(err, "wb x", "no.");
            },
            1
        )
        .0
    );
    assert!(
        !ended_after(
            |err| {
                watchbill::refusal::guard(err, "wb x", "--ignore-kept", "--ignore-kept passes it.");
            },
            1
        )
        .0
    );
    assert!(!ended_after(|_| watchbill::refusal::answer(), 1).0);
    assert!(!ended_after(|_| {}, 0).0 && !ended_after(|_| {}, 2).0);
    // A line written by hand is not a refusal said.
    assert!(
        ended_after(
            |err| {
                let _ = std::io::Write::write_all(err, b"wb x: no.\n");
            },
            1
        )
        .0
    );
    // `begin` forgets what the command before it said.
    assert!(
        ended_after(
            |err| {
                watchbill::refusal::limit(err, "wb x", "no.");
                watchbill::refusal::begin();
            },
            1
        )
        .0
    );
}

#[test]
fn test_WB_CMD_34_each_entry_of_a_command_passes_its_status_through_refusal_ended() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut lib = fs::read_to_string(src.join("lib.rs")).unwrap();
    let mut files: Vec<PathBuf> = fs::read_dir(src.join("command"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for file in files {
        lib.push_str(&fs::read_to_string(file).unwrap());
    }
    for entry in [
        "pub fn run(",
        "pub fn prompt(",
        "pub fn start_on(",
        "pub fn view_command(",
        "pub fn revision(",
    ] {
        let body: String = lib
            .split(entry)
            .nth(1)
            .unwrap_or_else(|| panic!("{} is not in src/lib.rs", entry))
            .split("\n}\n")
            .next()
            .unwrap_or_default()
            .to_string();
        assert!(
            body.contains("refusal::begin();") && body.contains("refusal::ended(code, err)"),
            "{}:\n{}",
            entry,
            body
        );
    }
}

// ---- WB-CMD-32: a command that posts checks every part before the first post ----

const PLANNER: &str = "[questions] 174 q1
q1: Which name does the event use?
<details>

1. `task_from`.
2. Another name.

Suggested: 1, because it is the issue's own example.

changes the plan's file: no

</details>
";

const TESTER: &str = "[questions] 174.tester q1
q1: Is a clause with no test left without one?
<details>

1. Let the tester read the two files of tests.
2. Leave the clause without a test.

Suggested: 1, because the clause needs a check.

changes the plan's file: no

</details>
";

#[test]
fn test_WB_CMD_32_wb_answer_with_one_answer_wrong_posts_none_and_says_it_as_a_limit() {
    let folder = set_up();
    asked_on_ref(&folder.path, "174", &[PLANNER, TESTER]);
    // The answer to the planner is right, and would be posted first; the tester's is no choice.
    let run = wb(&folder.path, &["answer", "174", "q1", "1", "tester.q1", "9"], "");
    refused_as(&run, "wb answer", "limit");
    assert!(
        posted(&folder.path, "174").is_empty(),
        "{:?}",
        posted(&folder.path, "174")
    );
}

// ---- WB-CMD-35: where wb accept cannot make the commit at all, it is a limit, and --no-commit skips it ----

#[test]
fn test_WB_CMD_35_with_no_pattern_branch_wb_accept_of_the_plan_s_file_commits_nothing_and_holds() {
    let folder = not_on_the_branch();
    let yml = read(&config(&folder.path));
    let without: String = yml
        .lines()
        .filter(|line| !line.starts_with("branch:"))
        .map(|line| format!("{}\n", line))
        .collect();
    assert_ne!(yml, without);
    fs::write(config(&folder.path), without).unwrap();
    commit_config(&folder.path);
    // Since #404 the acceptance of the plan's file is a tag on its ref and commits nothing: no branch is needed.
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        labelled(&text(&run.stderr), "wb accept").is_none(),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(acceptance_tags(&folder.path, "54").lines().count(), 1);
    // The work, which is accepted on the branch of the plan, cannot be: a limit, with --no-commit too.
    for words in [&["accept", "54"][..], &["accept", "54", "--no-commit"][..]] {
        let err = refused_as(&wb(&folder.path, words, ""), "wb accept", "limit");
        assert!(
            labelled(&err, "wb accept").unwrap().contains("no pattern `branch`"),
            "{}",
            err
        );
    }
}
