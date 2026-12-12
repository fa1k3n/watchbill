//! A session that ended needing a person (#311; WB-STATUS-121 to 126): `wb status <plan>` says `waits for: person` and
//! the reason, from a signed commit on the plan's ref, until the next stamp of any role. The tests of the commit that a
//! session's `needs_person` becomes are in `tests/view.rs`, where a session runs.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::process::Output;

const TRACKER: &str = "issue_comments: \"cat .tracker/{issue}.comments\"
issue_comment_bodies: \"cat .tracker/{issue}.bodies\"
issue_comment: \"sh .tracker/post.sh {issue}\"
";

/// A repository set up by `wb init --yes` with `patterns`, committed on `main`, and Ada's key with `roles`.
fn set_up_with(patterns: &str, roles: &str) -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(patterns.as_bytes()).unwrap();
    put(&folder.path, ".git/info/exclude", ".tracker/\n");
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    git(&folder.path, &["branch", "-M", "main"]);
    signing_as(&folder.path, roles);
    folder
}

fn set_up() -> Folder {
    set_up_with("", "accept,start,answer")
}

fn status(folder: &Folder, args: &[&str]) -> Output {
    let mut all = vec!["status"];
    all.extend(args);
    wb(&folder.path, &all, "")
}

fn out_of(run: &Output) -> String {
    text(&run.stdout)
}

const REASON: &str = "The CRC part of build.rs is not there.";

/// The commit a session's `needs_person` becomes: its first line, the reason after the header.
fn needs(role: &str, reason: &str) -> String {
    format!("[needs_person] 54.{}\n\n{}\n", role, reason)
}

/// A question of the coder that no answer has closed (#557): a needs_person waits for a person only while a question is
/// open, so each test of what it says while it waits has one.
const ASKED: &str = "[questions] 54.coder q1\n\nq1: Which one?\n";

#[test]
fn test_WB_STATUS_121_status_says_it_waits_for_a_person_and_the_reason_from_the_job_s_ref() {
    let folder = set_up();
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, &needs("coder", REASON)],
    );

    let run = status(&folder, &["54"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = out_of(&run);
    assert!(out.contains(&format!("waits for: person ({})\n", REASON)), "{}", out);
    assert!(
        out.contains("[needs_person] 54.coder  (on refs/watchbill/plans/54, signed by ada@example.org)"),
        "{}",
        out
    );
    // It is not a question: the one open is the coder's.
    assert!(out.contains("questions open: 54.coder.q1\n"), "{}", out);
}

#[test]
fn test_WB_STATUS_121_a_job_with_no_needs_person_commit_does_not_wait_for_a_person() {
    let folder = set_up();
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1"]);

    let out = out_of(&status(&folder, &["54"]));

    assert!(!out.contains("waits for"), "{}", out);
}

#[test]
fn test_WB_STATUS_122_the_next_stamp_of_any_role_closes_it() {
    // Since #722 (WB-STATUS-399) a plan an agent moves names its next round as the order of the roles gives it after
    // the stage the stamp leaves, never the next round of the role that asked; none after the planner's.
    for (role, next) in [
        ("planner", None),
        ("tester", Some("next: reviewer round 1 (wb start reviewer 54)")),
        ("coder", Some("next: reviewer round 1 (wb start reviewer 54)")),
        ("reviewer", Some("next: fixer round 1 (wb start fixer 54)")),
        ("fixer", Some("next: reviewer round 1 (wb start reviewer 54)")),
    ] {
        let folder = set_up();
        stamps_on_ref(
            &folder.path,
            "54",
            &[
                "[stamp] coder round 1",
                &needs("coder", REASON),
                &format!("[stamp] {} round 2", role),
            ],
        );

        let out = out_of(&status(&folder, &["54"]));

        assert!(
            !out.contains("waits for: person") && !out.contains("needs a person"),
            "{}: {}",
            role,
            out
        );
        // Closed, not handed to the next round (#557): no round is named for it, and its reason is not printed. The
        // only next round named is the one of the stage (#722).
        assert!(!out.contains("Needs a person:"), "{}: {}", role, out);
        assert_eq!(
            out.matches("next: ").count(),
            usize::from(next.is_some()),
            "{}: {}",
            role,
            out
        );
        if let Some(next) = next {
            assert!(out.contains(next), "{}: {}", role, out);
        }
    }
}

#[test]
fn test_WB_STATUS_122_a_questions_commit_and_an_answers_commit_do_not_close_it() {
    let folder = set_up();
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1", &needs("coder", REASON)]);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[questions] 54.coder q1 q2\n\nq1: Which one?\nq2: Which other?\n",
            "[answers] 54.coder q1>coder\n\nq1: 1\n",
        ],
    );

    let out = out_of(&status(&folder, &["54"]));

    assert!(out.contains(&format!("waits for: person ({})\n", REASON)), "{}", out);
}

#[test]
fn test_WB_STATUS_122_a_stamp_a_marker_took_back_does_not_close_it() {
    let folder = set_up();
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            ASKED,
            &needs("coder", REASON),
            "[stamp] reviewer round 1",
            "[revert] reviewer round 1",
        ],
    );

    let out = out_of(&status(&folder, &["54"]));

    assert!(out.contains(&format!("waits for: person ({})\n", REASON)), "{}", out);
}

#[test]
fn test_WB_STATUS_122_a_needs_person_after_that_stamp_opens_a_new_one_and_the_older_reason_is_not_printed() {
    let folder = set_up();
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            ASKED,
            &needs("coder", REASON),
            "[stamp] fixer round 1",
            &needs("fixer", "The answer of the reviewer is not clear."),
        ],
    );

    let out = out_of(&status(&folder, &["54"]));

    assert!(
        out.contains("waits for: person (The answer of the reviewer is not clear.)\n"),
        "{}",
        out
    );
    assert!(!out.contains(&format!("waits for: person ({})", REASON)), "{}", out);
}

/// A branch of issue 54 that holds a commit `main` does not, so that the issue is in the flow.
fn in_flow(folder: &Folder) {
    git(&folder.path, &["checkout", "-q", "-b", "plan-54-work"]);
    put(&folder.path, "work.txt", "work\n");
    git(&folder.path, &["add", "--", "work.txt"]);
    git(&folder.path, &["commit", "-q", "-m", "Work"]);
    git(&folder.path, &["checkout", "-q", "main"]);
}

#[test]
fn test_WB_STATUS_118_the_list_puts_the_job_under_the_heading_for_a_person_with_the_reason_on_its_line() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, &needs("coder", REASON)],
    );

    let out = out_of(&status(&folder, &[]));

    // #368: the line says the role and the round, and holds no word of the reason.
    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t54  plan-54-work  built, 1 question open, 1 not pushed, needs a person (coder round 1: wb status 54)\n"
    );
}

#[test]
fn test_WB_STATUS_118_the_stage_word_takes_the_job_and_the_heading_of_before_is_used_wrongly() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, &needs("coder", REASON)],
    );

    for word in ["built", "Built", "BUILT"] {
        let run = status(&folder, &["--stage", word]);
        assert_eq!(
            out_of(&run),
            "Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t54  plan-54-work  built, 1 question open, 1 not pushed, needs a person (coder round 1: wb status 54)\n",
            "{}: {}",
            word,
            text(&run.stderr)
        );
    }
    // The heading of before is no stage word.
    for word in ["Needs a person", "needs a person"] {
        assert_eq!(code(&status(&folder, &["--stage", word])), Some(2), "{}", word);
    }
    // A job that waits for no one is under the other heading, and there is no heading for a person.
    let quiet = set_up();
    in_flow(&quiet);
    stamps_on_ref(&quiet.path, "54", &["[stamp] coder round 1"]);
    let out = out_of(&status(&quiet, &[]));
    assert_eq!(
        out,
        "Plans in the flow:\n\t54  plan-54-work  built, 1 not pushed, next: reviewer round 1 (wb start reviewer 54)\n"
    );
}

#[test]
fn test_WB_STATUS_118_the_reason_is_one_escaped_line_cut_at_200_characters() {
    let folder = set_up();
    in_flow(&folder);
    let long = "x".repeat(300);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            ASKED,
            &needs("coder", &format!("Line one.\n\nLine   two \u{1b}[31m\n{}", long)),
        ],
    );

    // #368: the line of the plan holds no word of the reason; and a reason that holds a character that a prompt never
    // holds (here an escape) is printed nowhere: the line `waits for:` says it is not printed (the owner, 2026-12-01).
    let out = out_of(&status(&folder, &["54"]));

    assert!(!out.contains('\u{1b}'), "{:?}", out);
    assert!(!out.contains("Line one."), "{:?}", out);
    assert!(
        out.contains("\nwaits for: person (not printed: it holds a character that a prompt never holds)\n"),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_118_a_long_reason_of_safe_characters_is_cut_at_200_characters() {
    let folder = set_up();
    in_flow(&folder);
    let long = "x".repeat(300);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            ASKED,
            &needs("coder", &format!("Line one.\n\nLine   two\n{}", long)),
        ],
    );

    let out = out_of(&status(&folder, &["54"]));

    let line = out
        .lines()
        .find(|line| line.contains("waits for: person (Line one."))
        .unwrap_or_else(|| panic!("{}", out));
    let reason = line
        .strip_prefix("waits for: person (")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("{}", line));
    assert!(reason.starts_with("Line one. Line two xxx"), "{}", reason);
    assert!(reason.ends_with("..."), "{}", reason);
    assert_eq!(reason.chars().count(), 200, "{}", reason);
}

#[test]
fn test_WB_STATUS_118_the_cut_is_not_made_inside_an_escape_for_a_character_that_is_shown_escaped() {
    let folder = set_up();
    in_flow(&folder);
    // 190 letters and then a backslash each: `shown` writes a backslash as two characters, and the cut at 197 never
    // splits one.
    let reason = format!("{}{}", "a".repeat(190), "\\".repeat(300));
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, &needs("coder", &reason)],
    );

    let out = out_of(&status(&folder, &["54"]));

    let printed = out
        .lines()
        .find(|line| line.contains("waits for: person (aaaa"))
        .unwrap_or_else(|| panic!("{}", out));
    let shown = printed
        .strip_prefix("waits for: person (")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("{}", printed));
    // Seven places are left after the letters: three whole escaped backslashes (six), and a fourth would pass 197.
    assert_eq!(shown, format!("{}{}...", "a".repeat(190), "\\\\".repeat(3)));
}

#[test]
fn test_WB_STATUS_118_an_empty_reason_says_needs_a_person_alone_with_no_trailing_space() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, "[needs_person] 54.coder\n\n \n"],
    );

    let out = out_of(&status(&folder, &[]));

    assert_eq!(
        out,
        "Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t54  plan-54-work  built, 1 question open, 1 not pushed, needs a person (coder round 1: wb status 54)\n"
    );
    // For the one issue it still says it waits.
    assert!(out_of(&status(&folder, &["54"])).contains("waits for: person ()\n"));
}

#[test]
fn test_WB_STATUS_124_a_commit_that_is_not_signed_breaks_the_ref_and_no_one_waits() {
    let folder = set_up();
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1"]);
    unsigned_stamps_on_ref(&folder.path, "54", &[&needs("coder", REASON)]);

    let out = out_of(&status(&folder, &["54"]));

    assert!(!out.contains("waits for: person"), "{}", out);
    assert!(out.contains("is not as wb writes it"), "{}", out);
    // It is the needs_person commit that breaks the ref, named as such.
    assert!(out.contains("is a needs_person commit, and"), "{}", out);
}

#[test]
fn test_WB_STATUS_124_a_commit_signed_by_a_key_without_start_counts_for_nothing() {
    let folder = set_up_with("", "accept,answer");
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1", &needs("coder", REASON)]);

    let out = out_of(&status(&folder, &["54"]));

    assert!(!out.contains("waits for: person"), "{}", out);
    assert!(out.contains("without the role start"), "{}", out);
    // The job is not read, and what is printed of the ref is the diagnosis alone (#284).
    assert!(out.starts_with("Not read:\n  54  "), "{}", out);
    // The line of the needs_person commit itself says it, not only the stamp's.
    let line = out
        .lines()
        .find(|line| line.contains("[needs_person] 54.coder  (on refs/watchbill/plans/54, not counted:"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("without the role start"), "{}", line);
}

#[test]
fn test_WB_STATUS_124_a_commit_that_names_another_issue_counts_for_nothing() {
    let folder = set_up();
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1"]);
    // The header names issue 55 alone, as a commit brought from the ref of another job does.
    let base = git_text(&folder.path, &["rev-parse", "HEAD"]).unwrap();
    stamps_on_ref_as_given(
        &folder.path,
        "54",
        &[&format!(
            "[needs_person] 54.coder\nissue: 55\njob: none\nbase: {}\n\n{}\n",
            base.trim(),
            REASON
        )],
    );

    let out = out_of(&status(&folder, &["54"]));

    assert!(!out.contains("waits for: person"), "{}", out);
    let line = out
        .lines()
        .find(|line| line.contains("[needs_person] 54.coder  (on refs/watchbill/plans/54, not counted:"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("it names plan 55, not 54"), "{}", line);
}

#[test]
fn test_WB_STATUS_124_a_commit_whose_base_is_no_commit_here_counts_for_nothing() {
    let folder = set_up();
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1"]);
    // A base of another repository: a hash that is no commit of this one.
    let other = "0123456789abcdef0123456789abcdef01234567";
    stamps_on_ref_as_given(
        &folder.path,
        "54",
        &[&format!(
            "[needs_person] 54.coder\nissue: 54\njob: none\nbase: {}\n\n{}\n",
            other, REASON
        )],
    );

    let out = out_of(&status(&folder, &["54"]));

    assert!(!out.contains("waits for: person"), "{}", out);
    let line = out
        .lines()
        .find(|line| line.contains("[needs_person] 54.coder  (on refs/watchbill/plans/54, not counted:"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("a stamp of another repository"), "{}", line);
}

#[test]
fn test_WB_STATUS_124_a_needs_person_whose_first_line_is_not_written_by_wb_start_breaks_the_ref() {
    for first in [
        "[needs_person] 55.coder",
        "[needs_person] 54.bogus",
        "[needs_person] 54.planner",
        "[needs_person] 54.",
        "[needs_person] 54.coder.q1",
        "[needs_person] 54 build",
        "[needs_person] ",
    ] {
        let folder = set_up();
        stamps_on_ref(
            &folder.path,
            "54",
            &["[stamp] coder round 1", &format!("{}\n\n{}\n", first, REASON)],
        );

        let out = out_of(&status(&folder, &["54"]));

        assert!(!out.contains("waits for: person"), "{}: {}", first, out);
        assert!(
            out.contains("is a needs_person commit, and its first line is not"),
            "{}: {}",
            first,
            out
        );
        assert!(out.contains("is not as wb writes it"), "{}: {}", first, out);
    }
}

#[test]
fn test_WB_STATUS_124_a_needs_person_of_the_issue_with_a_role_of_wb_or_none_counts() {
    for first in [
        "[needs_person] 54",
        "[needs_person] 54.tester",
        "[needs_person] 54.coder",
        "[needs_person] 54.reviewer",
        "[needs_person] 54.fixer",
    ] {
        let folder = set_up();
        stamps_on_ref(
            &folder.path,
            "54",
            &["[stamp] coder round 1", ASKED, &format!("{}\n\n{}\n", first, REASON)],
        );

        let out = out_of(&status(&folder, &["54"]));

        assert!(
            out.contains(&format!("waits for: person ({})\n", REASON)),
            "{}: {}",
            first,
            out
        );
    }
}

#[test]
fn test_WB_STATUS_124_a_comment_of_the_tracker_is_never_read_for_a_job_with_a_ref_or_without() {
    let folder = set_up_with(TRACKER, "accept,start,answer");
    put(&folder.path, ".tracker/54.comments", "[needs_person] 54.coder\n");
    put(
        &folder.path,
        ".tracker/54.bodies",
        &format!("[needs_person] 54.coder\n{}\n", REASON),
    );

    // A job begun before: no commit on its ref.
    let out = out_of(&status(&folder, &["54"]));
    assert!(!out.contains("waits for"), "{}", out);

    // A job whose ref holds a stamp.
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1"]);
    let out = out_of(&status(&folder, &["54"]));
    assert!(!out.contains("waits for"), "{}", out);
}

#[test]
fn test_WB_STATUS_119_the_usage_the_manual_and_the_readme_name_what_a_needs_person_says_and_when_it_ends() {
    let folder = set_up();
    let bad = status(&folder, &["--stage", "nosuch"]);
    assert_eq!(code(&bad), Some(2));
    assert!(text(&bad.stderr).contains("not read"), "{}", text(&bad.stderr));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for (file, needle) in [
        (
            "packaging/man/wb-status.1",
            "needs a person (<role> round <n>: wb status <plan>)",
        ),
        ("packaging/man/wb-status.1", "until the next start of any role"),
        (
            "docs/status.md",
            "`needs a person (<role> round <n>: wb status <plan>)`",
        ),
        ("docs/status.md", "until the next start of any role"),
        ("packaging/wb.bash", "\"not read\""),
    ] {
        assert!(read(&root.join(file)).contains(needle), "{} lacks {}", file, needle);
    }
}

// ---- #368: the line of a plan holds no session's words (WB-STATUS-133 to 135) ----

/// A reason that is long, in words that no line of `wb status` may say, and holds the marker `Quokka`.
fn long_reason() -> String {
    format!(
        "Quokka review of change 15, round 1: a person has to confirm both points. {}",
        "This is the second sentence of the reason and it goes on. ".repeat(12)
    )
}

#[test]
fn test_WB_STATUS_133_the_line_of_a_plan_that_needs_a_person_says_the_role_the_round_and_where_to_read_more() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, &needs("coder", &long_reason())],
    );

    let list = out_of(&status(&folder, &[]));

    assert_eq!(
        list,
        "Plans waiting for you:\n  (use \"wb answer <plan>...\" to answer its questions)\n\t54  plan-54-work  built, 1 question open, 1 not pushed, needs a person (coder round 1: wb status 54)\n"
    );
    let one = out_of(&status(&folder, &["54"]));
    assert!(
        one.lines().any(|line| line.trim_start()
            == "54  plan-54-work  built, 1 question open, 1 not pushed, needs a person (coder round 1: wb status 54)"),
        "{}",
        one
    );
}

#[test]
fn test_WB_STATUS_133_no_line_of_the_list_holds_a_word_of_the_reason() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, &needs("coder", &long_reason())],
    );

    // The list, the short form and the porcelain form: the line of a plan.
    for args in [&[][..], &["--stage", "built"][..], &["-s"][..], &["--porcelain"][..]] {
        let out = out_of(&status(&folder, args));
        assert!(
            !out.contains("Quokka") && !out.contains("review of change"),
            "{:?}: {}",
            args,
            out
        );
    }
    // In `wb status <plan>` the line of the plan holds none.
    let one = out_of(&status(&folder, &["54"]));
    let line = one
        .lines()
        .find(|line| line.contains("needs a person"))
        .unwrap_or_else(|| panic!("{}", one));
    assert!(
        !line.contains("Quokka") && !line.contains("review of change"),
        "{}",
        line
    );
}

#[test]
fn test_WB_STATUS_134_the_plan_prints_the_reason_in_full_under_a_heading_of_its_own() {
    let folder = set_up();
    in_flow(&folder);
    let reason = format!("First line of the reason.\n\n\tSecond paragraph: {}\n", "y".repeat(600));
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1", &needs("coder", &reason)]);

    let out = out_of(&status(&folder, &["54"]));

    // Each line as the session wrote it, indented by two spaces, a blank line left blank, and nothing cut.
    let block = format!(
        "\nNeeds a person:\n  First line of the reason.\n\n  \tSecond paragraph: {}\n",
        "y".repeat(600)
    );
    assert!(out.contains(&block), "{}", out);
    // The list has no such heading and no reason.
    let list = out_of(&status(&folder, &[]));
    assert!(
        !list.contains("Needs a person:") && !list.contains("First line"),
        "{}",
        list
    );
}

#[test]
fn test_WB_STATUS_134_a_reason_that_holds_a_character_a_prompt_never_holds_is_not_printed_and_the_plan_says_so() {
    for bad in ["\u{1b}[31m", "\u{202e}", "\u{7}", "\u{2028}", "\r"] {
        let folder = set_up();
        in_flow(&folder);
        let reason = format!("Quokka before {} and after\nsecond line\n", bad);
        stamps_on_ref(
            &folder.path,
            "54",
            &["[stamp] coder round 1", ASKED, &needs("coder", &reason)],
        );

        let out = out_of(&status(&folder, &["54"]));

        assert!(
            out.contains("\nNeeds a person:\n  not printed: it holds a character that a prompt never holds\n"),
            "{:?}: {}",
            bad,
            out
        );
        // Nowhere is a word of it: the line `waits for:` says it is not printed, as the block does (the owner, 2026-12-01).
        assert!(!out.contains("second line"), "{:?}: {}", bad, out);
        assert!(!out.contains("Quokka"), "{:?}: {}", bad, out);
        assert!(
            out.contains("\nwaits for: person (not printed: it holds a character that a prompt never holds)\n"),
            "{:?}: {}",
            bad,
            out
        );
        // The line of the plan says it as it says any reason: the role, the round, and where to read more.
        assert!(
            out.contains("needs a person (coder round 1: wb status 54)"),
            "{:?}: {}",
            bad,
            out
        );
    }
}

#[test]
fn test_WB_STATUS_134_a_reason_with_line_breaks_and_tabs_alone_is_printed() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", &needs("coder", "One.\n\tTwo.\n")],
    );

    let out = out_of(&status(&folder, &["54"]));

    assert!(out.contains("\nNeeds a person:\n  One.\n  \tTwo.\n"), "{}", out);
    assert!(!out.contains("not printed"), "{}", out);
}

#[test]
fn test_WB_STATUS_134_a_plan_that_waits_for_no_one_has_no_such_heading() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(&folder.path, "54", &["[stamp] coder round 1", &needs("coder", REASON)]);
    // The next stamp of any role closes it.
    stamps_on_ref(&folder.path, "54", &["[stamp] reviewer round 1"]);

    let out = out_of(&status(&folder, &["54"]));

    assert!(!out.contains("Needs a person:") && !out.contains(REASON), "{}", out);
}

#[test]
fn test_WB_STATUS_135_a_line_of_porcelain_holds_no_word_of_the_reason() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", ASKED, &needs("coder", &long_reason())],
    );

    let run = status(&folder, &["--porcelain"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    // Two columns, the stage letter and the letter of why a person must move, then the number and the branch.
    assert_eq!(out_of(&run), "BQ 54 plan-54-work\n");
    let colour = out_of(&status(&folder, &["--porcelain", "--color=always"]));
    assert!(!colour.contains("Quokka") && !colour.contains("needs"), "{}", colour);
}

// ---- #557: a needs_person with no question open is the next round's move (WB-STATUS-157) ----

/// The reason of #557: a round that read an answer that says nothing, and handed it back in words.
const HANDED_BACK: &str = "Answer q1 again with `wb answer`.";

/// The ref of #557: the coder asked q1, a person answered it, round 2 read the answer and ended with a needs_person that
/// sends the person to `wb answer`, after the commits of `asked` (its questions, where it asked any).
fn handed_back(folder: &Folder, asked: &[&str]) {
    let reason = needs("coder", HANDED_BACK);
    let mut commits = vec![
        "[stamp] coder round 1",
        ASKED,
        "[answers] 54.coder q1\n\nq1: 1\n",
        "[stamp] coder round 2",
    ];
    commits.extend_from_slice(asked);
    commits.push(&reason);
    stamps_on_ref(&folder.path, "54", &commits);
}

#[test]
fn test_WB_STATUS_157_a_needs_person_with_no_question_open_names_the_round_of_the_role_the_rule_gives_on_its_line() {
    let folder = set_up();
    in_flow(&folder);
    handed_back(&folder, &[]);

    let out = out_of(&status(&folder, &[]));

    // #722 (WB-STATUS-394): under the heading for a person, as where a question is open: the role and the round that
    // asked and where to read more; never a next round, neither the coder's, which asked, nor the reviewer's.
    assert!(out.starts_with("Plans waiting for you:\n"), "{}", out);
    assert!(!out.contains("Plans in the flow"), "{}", out);
    let line = out
        .lines()
        .find(|line| line.starts_with("\t54  "))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(
        line.contains("needs a person (coder round 2: wb status 54)"),
        "{}",
        line
    );
    assert!(!line.contains("next:"), "{}", line);
    assert!(!line.contains("reviewer round 1"), "{}", line);
    assert!(!line.contains("coder round 3"), "{}", line);
    assert!(!line.contains("wb start coder 54"), "{}", line);
    assert!(!line.contains("wb start reviewer 54"), "{}", line);
    // No word of the reason on the line, as for any needs_person (#368).
    assert!(!line.contains("Answer q1"), "{}", line);
    // The letter of a person in the short forms.
    for flag in ["-s", "--porcelain"] {
        assert_eq!(out_of(&status(&folder, &[flag])), "BN 54 plan-54-work\n", "{}", flag);
    }
}

#[test]
fn test_WB_STATUS_157_the_plan_names_the_round_of_the_role_the_rule_gives_and_still_prints_the_reason() {
    let folder = set_up();
    in_flow(&folder);
    handed_back(&folder, &[]);

    let run = status(&folder, &["54"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = out_of(&run);
    // #722 (WB-STATUS-395): the plan waits for a person, with the reason on one line, and the command to go on names the
    // round of the role the order gives after the build, the reviewer's; never the coder's next round, which asked.
    assert!(
        out.contains(&format!("waits for: person ({})\n", HANDED_BACK)),
        "{}",
        out
    );
    assert!(
        out.contains("(use \"wb start reviewer 54\" to go on once a person has acted)"),
        "{}",
        out
    );
    assert!(!out.contains("next:"), "{}", out);
    assert!(!out.contains("coder round 3"), "{}", out);
    assert!(!out.contains("wb start coder 54"), "{}", out);
    assert!(out.contains("needs a person (coder round 2: wb status 54)"), "{}", out);
    assert!(!out.contains("questions open"), "{}", out);
    // The round's work is kept: its reason is still read, in full, under its heading.
    assert!(
        out.contains(&format!("\nNeeds a person:\n  {}\n", HANDED_BACK)),
        "{}",
        out
    );
}

#[test]
fn test_WB_STATUS_157_only_a_question_still_open_keeps_the_plan_waiting_for_a_person() {
    // The round asked again, as q2: the plan waits for a person, as before #557.
    let folder = set_up();
    in_flow(&folder);
    handed_back(
        &folder,
        &["[questions] 54.coder q2\n\nq2: Which one? (q1 asked again)\n"],
    );
    assert_eq!(out_of(&status(&folder, &["-s"])), "BQ 54 plan-54-work\n");
    let out = out_of(&status(&folder, &[]));
    assert!(out.starts_with("Plans waiting for you:\n"), "{}", out);
    assert!(out.contains("needs a person (coder round 2: wb status 54)"), "{}", out);

    // Once q2 is answered no question is open: the needs_person still waits for a person (#722, WB-STATUS-394), with
    // `N` in place of `Q`, and no next round is named.
    stamps_on_ref(&folder.path, "54", &["[answers] 54.coder q2\n\nq2: 2\n"]);
    assert_eq!(out_of(&status(&folder, &["-s"])), "BN 54 plan-54-work\n");
    let out = out_of(&status(&folder, &[]));
    assert!(out.starts_with("Plans waiting for you:\n"), "{}", out);
    assert!(out.contains("needs a person (coder round 2: wb status 54)"), "{}", out);
    assert!(!out.contains("next:"), "{}", out);
    assert!(!out.contains("wb start coder 54"), "{}", out);
}

// ---- The review of #557: the round `wb start` gives, the planner's case of #303, and the case kept for `N` ----

/// The line of plan 54 in the long form of `wb status`, and the heading it is under.
fn line_of_54(folder: &Folder) -> (String, String) {
    line_of(folder, "54")
}

/// How `wb status` names `plan` (#521): a plan of `wb plan` by the first 12 digits of its hash, an issue by its number.
fn shown(plan: &str) -> &str {
    if plan.len() == 40 {
        &plan[..12]
    } else {
        plan
    }
}

/// The line of `plan` in the long form of `wb status`, and the heading it is under. A plan of `wb plan`, which these
/// benches name 54 with `wb plan -b 54`, is shown by its name before its 12 hex digits (WB-STATUS-431).
fn line_of(folder: &Folder, plan: &str) -> (String, String) {
    let out = out_of(&status(folder, &[]));
    let shown = if plan.len() == 40 {
        format!("54  {}", shown(plan))
    } else {
        plan.to_string()
    };
    let mut heading = String::new();
    for line in out.lines() {
        if !line.starts_with('\t') && !line.starts_with("  ") && line.ends_with(':') {
            heading = line.to_string();
        }
        if line.starts_with(&format!("\t{}  ", shown)) {
            return (heading, line.to_string());
        }
    }
    panic!("{} is not listed: {}", plan, out);
}

/// The JSON line of plan 54 of `wb status --format json`.
fn json_of_54(folder: &Folder) -> String {
    json_of(folder, "54")
}

/// The JSON line of `plan` of `wb status --format json`.
fn json_of(folder: &Folder, plan: &str) -> String {
    let out = out_of(&status(folder, &["--format", "json"]));
    out.lines()
        .find(|line| line.contains("\"kind\":\"plan\"") && line.contains(&format!("\"number\":\"{}\"", plan)))
        .unwrap_or_else(|| panic!("{}", out))
        .to_string()
}

/// The plan's file of `plan` as a planner writes it, holding `questions`, each a whole text after `<plan>.`.
fn planner_file(plan: &str, questions: &[&str]) -> String {
    let listed = if questions.is_empty() {
        "questions: []\n".to_string()
    } else {
        let items: String = questions
            .iter()
            .map(|question| format!("  - '{}.{}'\n", plan, question))
            .collect();
        format!("questions:\n{}", items)
    };
    BARE_ISSUE.replace("{issue}", plan).replace("questions: []\n", &listed)
}

/// The ref of #303: a plan of `wb plan`; planner round 1 asks q1 in its file, a person answers it with words that say
/// nothing, rounds 2 and 3 keep q1 in the file, and round 3 ends with a needs_person that sends the person to
/// `wb answer`, while no question is open on the ref. `questions` is what the file holds after round 3.
/// The plan's hash, which names it since #521; `questions` are each a whole text after `<plan>.`.
fn planner_handed_back(folder: &Folder, questions: &[&str]) -> String {
    let plan = plan_named(&folder.path, "54", "The brakes hold the train on a slope of 4 %.");
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 1"]);
    file_on_ref(&folder.path, &plan, &planner_file(&plan, &["q1: Which one?"]));
    stamps_on_ref(
        &folder.path,
        &plan,
        &[
            &format!("[questions] {} q1\n\nq1: Which one?\n", plan),
            &format!("[answers] {} q1\n\nq1: ..\n", plan),
            "[stamp] planner round 2",
        ],
    );
    file_on_ref(&folder.path, &plan, &planner_file(&plan, &["q1: Which one?"]));
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 3"]);
    file_on_ref(&folder.path, &plan, &planner_file(&plan, questions));
    // A planner's needs_person names the plan alone, as a planner session writes it.
    stamps_on_ref(
        &folder.path,
        &plan,
        &[&format!("[needs_person] {}\n\n{}\n", plan, HANDED_BACK)],
    );
    plan
}

#[test]
fn test_WB_STATUS_157_the_planner_s_next_round_is_a_person_s_move_and_its_round_is_the_one_wb_start_gives() {
    let folder = set_up();
    let plan = planner_handed_back(&folder, &["q1: Which one?"]);

    // As any plan whose next step is the planner: a person starts it, under the heading for a person, with its hint.
    let (heading, line) = line_of(&folder, &plan);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    // `wb start planner <plan>` gives round 4: one more than the planner's stamps.
    assert!(line.contains("next: planner round 4 (wb start planner 54)"), "{}", line);
    assert!(!line.contains("needs a person"), "{}", line);
    let out = out_of(&status(&folder, &[]));
    assert!(
        out.contains("(use \"wb start planner <plan>...\" to plan it)"),
        "{}",
        out
    );
    assert!(!out.contains("wb accept <plan>"), "{}", out);
    // The letter of a plan to be planned: never `N`, and never `P` while the plan's file holds questions.
    for flag in ["-s", "--porcelain"] {
        assert_eq!(
            out_of(&status(&folder, &[flag])),
            format!("PL {}\n", shown(&plan)),
            "{}",
            flag
        );
    }
    // The plan itself: the round and its command, the reason under its heading, and no `waits for: person`.
    let said = out_of(&status(&folder, &[&plan]));
    assert!(said.contains("next: planner round 4 (wb start planner 54)"), "{}", said);
    assert!(!said.contains("waits for: person"), "{}", said);
    assert!(
        said.contains(&format!("\nNeeds a person:\n  {}\n", HANDED_BACK)),
        "{}",
        said
    );
    // The JSON form: a person's move, to look, and it waits for the planner.
    let json = json_of(&folder, &plan);
    assert!(
        json.contains(
            "\"move\":\"person\",\"person_move\":\"look\",\"waits_for\":{\"role\":\"planner\",\"reason\":\"needs_person\",\"name\":null}"
        ),
        "{}",
        json
    );
}

#[test]
fn test_WB_STATUS_157_a_planner_s_written_file_with_no_questions_is_to_be_accepted_as_before() {
    let folder = set_up();
    let plan = planner_handed_back(&folder, &[]);

    // #722 (WB-STATUS-400, the owner's leave of 2026-12-09): the planner's needs_person waits for a person, `N`, as
    // for the other roles; the plan is not offered to accept while its planner says why a person must look.
    let (heading, line) = line_of(&folder, &plan);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("written"), "{}", line);
    assert!(!line.contains("next:"), "{}", line);
    assert!(
        line.contains("needs a person (planner round 3: wb status 54)"),
        "{}",
        line
    );
    assert!(!line.contains(HANDED_BACK), "{}", line);
    assert!(!out_of(&status(&folder, &[])).contains("wb accept <plan>"), "{}", line);
    assert_eq!(out_of(&status(&folder, &["-s"])), format!("PN {}\n", shown(&plan)));
    let said = out_of(&status(&folder, &[&plan]));
    assert!(
        said.contains(&format!("\nNeeds a person:\n  {}\n", HANDED_BACK)),
        "{}",
        said
    );
    assert!(
        said.contains(&format!("waits for: person ({})\n", HANDED_BACK)),
        "{}",
        said
    );
    assert!(!said.contains("wb accept"), "{}", said);
    let json = json_of(&folder, &plan);
    assert!(
        json.contains(
            "\"move\":\"person\",\"person_move\":\"needs_person\",\"waits_for\":{\"role\":\"person\",\"reason\":\"needs_person\",\"name\":null}"
        ),
        "{}",
        json
    );
}

#[test]
fn test_WB_STATUS_157_after_a_fixer_s_needs_person_the_next_round_is_the_reviewer_s_that_wb_start_gives() {
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &[
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            &needs("fixer", HANDED_BACK),
        ],
    );

    // #722 (WB-STATUS-394): the plan waits for a person, and its line names the fixer's round that asked, no next round.
    let (heading, line) = line_of_54(&folder);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(
        line.contains("needs a person (fixer round 1: wb status 54)"),
        "{}",
        line
    );
    assert!(!line.contains("next:"), "{}", line);
    assert!(!line.contains("fixer round 2"), "{}", line);
    assert!(!line.contains("wb start fixer 54"), "{}", line);
    // After the fix of round 1 of the two the rule table allows, the reviewer follows (#639): the command to go on is
    // `wb start reviewer 54` (WB-STATUS-395). Never the fixer's round again, which asked.
    let said = out_of(&status(&folder, &["54"]));
    assert!(
        said.contains("(use \"wb start reviewer 54\" to go on once a person has acted)"),
        "{}",
        said
    );
    assert!(!said.contains("wb start fixer 54"), "{}", said);
}

#[test]
fn test_WB_STATUS_157_where_wb_start_gives_the_role_no_round_the_plan_waits_for_a_person() {
    // A needs_person of the fixer with no reviewer stamp: `wb start fixer` refuses, so no round can be named, and a
    // person looks, as before #557.
    let folder = set_up();
    in_flow(&folder);
    stamps_on_ref(
        &folder.path,
        "54",
        &["[stamp] coder round 1", &needs("fixer", HANDED_BACK)],
    );

    let (heading, line) = line_of_54(&folder);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("needs a person ("), "{}", line);
    assert!(!line.contains("next:"), "{}", line);
    assert_eq!(out_of(&status(&folder, &["-s"])), "BN 54 plan-54-work\n");
    let plan = out_of(&status(&folder, &["54"]));
    assert!(
        plan.contains(&format!("waits for: person ({})", HANDED_BACK)),
        "{}",
        plan
    );
    let json = json_of_54(&folder);
    assert!(
        json.contains(
            "\"move\":\"person\",\"person_move\":\"needs_person\",\"waits_for\":{\"role\":\"person\",\"reason\":\"needs_person\""
        ),
        "{}",
        json
    );
}

// ---- #722: a needs_person with no question open is a person's move (WB-STATUS-394 to 400) ----

/// The roles that ask with no question open, each with the stamps up to its round 1 by the order of the roles, the
/// letter of the stage its round leaves, and the role the order gives after it with the round `wb start` gives it.
const ASKERS: [(&str, &[&str], char, &str, u32); 4] = [
    ("tester", &["[stamp] tester round 1"], 'T', "coder", 1),
    (
        "coder",
        &["[stamp] tester round 1", "[stamp] coder round 1"],
        'B',
        "reviewer",
        1,
    ),
    (
        "reviewer",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
        ],
        'R',
        "fixer",
        1,
    ),
    (
        "fixer",
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
        ],
        'F',
        "reviewer",
        2,
    ),
];

/// Plan 54 in the flow, its rounds `stamps`, and a needs_person of `role` with `reason` and no question asked.
fn asked_with_no_question(stamps: &[&str], role: &str, reason: &str) -> Folder {
    let folder = set_up();
    in_flow(&folder);
    let needs_person = needs(role, reason);
    let mut commits = stamps.to_vec();
    commits.push(&needs_person);
    stamps_on_ref(&folder.path, "54", &commits);
    folder
}

#[test]
fn test_WB_STATUS_394_a_needs_person_of_the_tester_coder_reviewer_or_fixer_with_no_question_open_waits_for_a_person() {
    for (role, stamps, letter, _, _) in ASKERS {
        let folder = asked_with_no_question(stamps, role, REASON);

        let (heading, line) = line_of_54(&folder);

        assert_eq!(heading, "Plans waiting for you:", "{}: {}", role, line);
        assert!(
            line.contains(&format!("needs a person ({} round 1: wb status 54)", role)),
            "{}: {}",
            role,
            line
        );
        assert!(!line.contains("next:"), "{}: {}", role, line);
        assert!(!line.contains("wb start"), "{}: {}", role, line);
        // No word of the reason on the line (WB-STATUS-133).
        assert!(!line.contains("CRC") && !line.contains(REASON), "{}: {}", role, line);
        let out = out_of(&status(&folder, &[]));
        assert!(!out.contains("Plans in the flow"), "{}: {}", role, out);
        for flag in ["-s", "--porcelain"] {
            assert_eq!(
                out_of(&status(&folder, &[flag])),
                format!("{}N 54 plan-54-work\n", letter),
                "{}: {}",
                role,
                flag
            );
        }
    }
}

#[test]
fn test_WB_STATUS_395_the_plan_says_it_waits_for_a_person_and_the_command_of_the_role_the_order_gives() {
    // A reason of two lines: one line on `waits for: person`, each run of white space one space (WB-STATUS-118), and the
    // whole reason under its heading (WB-STATUS-134).
    let reason = "First line.\n\tSecond   line.";
    for (role, stamps, _, next, _) in ASKERS {
        let folder = asked_with_no_question(stamps, role, reason);

        let run = status(&folder, &["54"]);

        assert_eq!(code(&run), Some(0), "{}: {}", role, text(&run.stderr));
        let out = out_of(&run);
        assert!(
            out.contains("\nwaits for: person (First line. Second line.)\n"),
            "{}: {}",
            role,
            out
        );
        assert!(
            out.contains("\nNeeds a person:\n  First line.\n  \tSecond   line.\n"),
            "{}: {}",
            role,
            out
        );
        assert!(
            out.contains(&format!(
                "(use \"wb start {} 54\" to go on once a person has acted)",
                next
            )),
            "{}: {}",
            role,
            out
        );
        assert_eq!(
            out.matches("to go on once a person has acted").count(),
            1,
            "{}: {}",
            role,
            out
        );
        assert!(!out.contains("next:"), "{}: {}", role, out);
    }
}

#[test]
fn test_WB_STATUS_395_no_command_to_go_on_where_the_order_gives_a_person_or_wb_start_gives_no_round() {
    // After the fix of the last round of review the rule table allows, the order gives a person.
    let last = asked_with_no_question(
        &[
            "[stamp] tester round 1",
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[stamp] fixer round 1",
            "[stamp] reviewer round 2",
            "[stamp] fixer round 2",
        ],
        "fixer",
        REASON,
    );
    // A fixer with no reviewer stamp that counts: `wb start fixer` gives it no round.
    let no_round = asked_with_no_question(&["[stamp] coder round 1"], "fixer", REASON);
    for (case, folder) in [("last round", &last), ("no round", &no_round)] {
        let out = out_of(&status(folder, &["54"]));
        assert!(
            out.contains(&format!("\nwaits for: person ({})\n", REASON)),
            "{}: {}",
            case,
            out
        );
        assert!(!out.contains("to go on once a person has acted"), "{}: {}", case, out);
        assert!(!out.contains("next:"), "{}: {}", case, out);
    }
}

#[test]
fn test_WB_STATUS_396_the_json_form_gives_a_person_s_move_for_the_needs_person_in_format_1() {
    for (role, stamps, _, _, _) in ASKERS {
        let folder = asked_with_no_question(stamps, role, REASON);

        for args in [&["--format", "json"][..], &["--format", "json", "54"][..]] {
            let out = out_of(&status(&folder, args));
            let json = out
                .lines()
                .find(|line| line.contains("\"kind\":\"plan\"") && line.contains("\"number\":\"54\""))
                .unwrap_or_else(|| panic!("{}: {}", role, out));
            assert!(json.starts_with("{\"format\":1,"), "{}: {}", role, json);
            assert!(
                json.contains(
                    "\"move\":\"person\",\"person_move\":\"needs_person\",\"waits_for\":{\"role\":\"person\",\"reason\":\"needs_person\",\"name\":null}"
                ),
                "{}: {:?}: {}",
                role,
                args,
                json
            );
            // The role and the round that asked are kept.
            assert!(
                json.contains(&format!("\"needs_person\":{{\"role\":\"{}\",\"round\":1}}", role)),
                "{}: {}",
                role,
                json
            );
        }
    }
}

#[test]
fn test_WB_STATUS_398_the_planner_s_needs_person_over_a_file_with_questions_is_its_next_round_a_person_starts() {
    let folder = set_up();
    let plan = planner_handed_back(&folder, &["q1: Which one?"]);

    let (heading, line) = line_of(&folder, &plan);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("next: planner round 4 (wb start planner 54)"), "{}", line);
    assert!(!line.contains("needs a person"), "{}", line);
    let out = out_of(&status(&folder, &[]));
    assert!(
        out.contains("(use \"wb start planner <plan>...\" to plan it)"),
        "{}",
        out
    );
    for flag in ["-s", "--porcelain"] {
        assert_eq!(
            out_of(&status(&folder, &[flag])),
            format!("PL {}\n", shown(&plan)),
            "{}",
            flag
        );
    }
    let json = json_of(&folder, &plan);
    assert!(
        json.contains(
            "\"move\":\"person\",\"person_move\":\"look\",\"waits_for\":{\"role\":\"planner\",\"reason\":\"needs_person\",\"name\":null}"
        ),
        "{}",
        json
    );
}

#[test]
fn test_WB_STATUS_400_the_planner_s_needs_person_over_a_file_to_accept_waits_for_a_person_and_is_not_offered_to_accept()
{
    let folder = set_up();
    let plan = planner_handed_back(&folder, &[]);

    // The list: `N`, the planner's round that asked, and no hint to accept the plan.
    let (heading, line) = line_of(&folder, &plan);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(
        line.contains("needs a person (planner round 3: wb status 54)"),
        "{}",
        line
    );
    assert!(!line.contains("next:"), "{}", line);
    assert!(!line.contains(HANDED_BACK), "{}", line);
    let out = out_of(&status(&folder, &[]));
    assert!(!out.contains("wb accept"), "{}", out);
    for flag in ["-s", "--porcelain"] {
        assert_eq!(
            out_of(&status(&folder, &[flag])),
            format!("PN {}\n", shown(&plan)),
            "{}",
            flag
        );
    }
    // The plan itself: it waits for a person, with the reason; no hint to accept it.
    let said = out_of(&status(&folder, &[&plan]));
    assert!(
        said.contains(&format!("\nwaits for: person ({})\n", HANDED_BACK)),
        "{}",
        said
    );
    assert!(
        said.contains(&format!("\nNeeds a person:\n  {}\n", HANDED_BACK)),
        "{}",
        said
    );
    assert!(!said.contains("wb accept"), "{}", said);
    // The JSON form, in the list and for the plan.
    for args in [&["--format", "json"][..], &["--format", "json", plan.as_str()][..]] {
        let out = out_of(&status(&folder, args));
        assert!(
            out.contains(
                "\"move\":\"person\",\"person_move\":\"needs_person\",\"waits_for\":{\"role\":\"person\",\"reason\":\"needs_person\",\"name\":null}"
            ),
            "{:?}: {}",
            args,
            out
        );
        assert!(!out.contains("\"person_move\":\"accept\""), "{:?}: {}", args, out);
        // The round that asked, as the line names it.
        assert!(
            out.contains("\"needs_person\":{\"role\":\"planner\",\"round\":3}"),
            "{:?}: {}",
            args,
            out
        );
    }
}

// ---- #661: a plan's file whose questions are all answered and not folded in waits for the planner (WB-STATUS-341) ----

/// The three questions of the planner's file of #661, each a whole text.
const ASKED_IN_FILE: [&str; 3] = ["q1: Which polynomial?", "q2: Which width?", "q3: Which initial value?"];

/// The ref of #661, as the shakedown left plan `crc`: a plan of `wb plan`; planner round 1 writes the plan's file with
/// three questions and asks them, and `wb answer --suggested` answers all three. No planner's round has come after the
/// answers to fold them in, and no needs_person is open: the file still holds the questions.
/// The plan's hash, which names it since #521.
fn answered_not_folded(folder: &Folder) -> String {
    let plan = plan_named(&folder.path, "54", "The brakes hold the train on a slope of 4 %.");
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 1"]);
    file_on_ref(&folder.path, &plan, &planner_file(&plan, &ASKED_IN_FILE));
    stamps_on_ref(
        &folder.path,
        &plan,
        &[
            &format!(
                "[questions] {} q1 q2 q3\n\nq1: Which polynomial?\n\nq2: Which width?\n\nq3: Which initial value?\n",
                plan
            ),
            // As `wb answer --suggested` writes a planner's answers: no role named.
            &format!("[answers] {} q1 q2 q3\n\nq1: 1\nq2: 1\nq3: 1\n", plan),
        ],
    );
    plan
}

/// The hint of WB-STATUS-341.
const FOLD_IN: &str = "(use \"wb start planner <plan>\" to fold in the answers)";

#[test]
fn test_WB_STATUS_341_the_list_puts_the_plan_under_waiting_for_you_with_the_planner_s_hint() {
    let folder = set_up();
    let plan = answered_not_folded(&folder);
    // No question is open: every one is answered.
    let show = wb(&folder.path, &["answer", &plan, "--show"], "");
    assert!(
        !text(&show.stdout).contains("Which polynomial"),
        "{}",
        text(&show.stdout)
    );

    let (heading, line) = line_of(&folder, &plan);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    let out = out_of(&status(&folder, &[]));
    assert!(out.contains(&format!("  {}\n", FOLD_IN)), "{}", out);
    // Never to be accepted while the file holds the questions.
    assert!(!out.contains("wb accept <plan>"), "{}", out);
}

#[test]
fn test_WB_STATUS_341_the_plan_itself_waits_for_the_planner_and_names_no_role_after_the_acceptance() {
    let folder = set_up();
    let plan = answered_not_folded(&folder);

    let run = status(&folder, &[&plan]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = out_of(&run);
    assert!(out.contains("Plans waiting for you:\n"), "{}", out);
    assert!(out.contains(&format!("  {}\n", FOLD_IN)), "{}", out);
    assert!(!out.contains("wb accept"), "{}", out);
    assert!(!out.contains("wb start tester"), "{}", out);
    assert!(!out.contains("questions open"), "{}", out);
}

#[test]
fn test_WB_STATUS_341_the_short_forms_give_the_letter_l_never_p() {
    let folder = set_up();
    let plan = answered_not_folded(&folder);

    for flag in ["-s", "--porcelain"] {
        assert_eq!(
            out_of(&status(&folder, &[flag])),
            format!("PL {}\n", shown(&plan)),
            "{}",
            flag
        );
        assert_eq!(
            out_of(&status(&folder, &[flag, &plan])),
            format!("PL {}\n", shown(&plan)),
            "{} <plan>",
            flag
        );
    }
}

#[test]
fn test_WB_STATUS_341_the_json_form_gives_a_person_s_move_to_look_never_to_accept() {
    let folder = set_up();
    let plan = answered_not_folded(&folder);

    let json = json_of(&folder, &plan);
    assert!(
        json.contains("\"move\":\"person\",\"person_move\":\"look\""),
        "{}",
        json
    );
    assert!(!json.contains("\"person_move\":\"accept\""), "{}", json);
    assert!(!json.contains("\"reason\":\"accept\""), "{}", json);
}

#[test]
fn test_WB_STATUS_341_once_a_planner_s_round_folds_the_answers_in_the_plan_is_to_be_accepted() {
    // The other side of the row: round 2 writes the file with no question left, and the plan's state decides (`P`).
    let folder = set_up();
    let plan = answered_not_folded(&folder);
    stamps_on_ref(&folder.path, &plan, &["[stamp] planner round 2"]);
    file_on_ref(&folder.path, &plan, &planner_file(&plan, &[]));

    assert_eq!(out_of(&status(&folder, &["-s"])), format!("PP {}\n", shown(&plan)));
    let out = out_of(&status(&folder, &[]));
    assert!(out.contains("wb accept <plan>"), "{}", out);
    assert!(!out.contains(FOLD_IN), "{}", out);
}

#[test]
fn test_WB_STATUS_341_with_a_planner_s_needs_person_open_the_plan_still_waits_for_the_planner_to_fold_in() {
    // The row holds whether or not a needs_person is open: here the planner's, after the answers.
    let folder = set_up();
    let plan = answered_not_folded(&folder);
    // A planner's needs_person names the plan alone, as a planner session writes it.
    stamps_on_ref(
        &folder.path,
        &plan,
        &[&format!("[needs_person] {}\n\n{}\n", plan, HANDED_BACK)],
    );

    assert_eq!(out_of(&status(&folder, &["-s"])), format!("PL {}\n", shown(&plan)));
    let out = out_of(&status(&folder, &[]));
    assert!(out.contains(&format!("  {}\n", FOLD_IN)), "{}", out);
    assert!(!out.contains("to plan it"), "{}", out);
    assert!(!out.contains("wb accept <plan>"), "{}", out);
}

// ---- WB-STATUS-431: the command a line names for a plan names it by its name (#757) ----

#[test]
fn test_WB_STATUS_431_the_round_and_its_command_name_a_named_plan_by_its_name() {
    // The plan of `wb plan -b 54`, its planner handed back with a question in its file: its next round is a person's
    // move, and the line names the command to start it.
    let folder = set_up();
    let plan = planner_handed_back(&folder, &["q1: Which one?"]);
    let out = out_of(&status(&folder, &[]));
    let line = out
        .lines()
        .find(|line| line.starts_with('\t') && line.contains(&plan[..12]))
        .unwrap_or_else(|| panic!("{} is not listed: {}", &plan[..12], out));
    assert!(line.contains("next: planner round 4 (wb start planner 54)"), "{}", line);
    let said = out_of(&status(&folder, &[&plan]));
    assert!(said.contains("next: planner round 4 (wb start planner 54)"), "{}", said);

    // With no question in the planner's file, a person looks first, and the line names `wb status` of the plan.
    let folder = set_up();
    let plan = planner_handed_back(&folder, &[]);
    let out = out_of(&status(&folder, &[]));
    let line = out
        .lines()
        .find(|line| line.starts_with('\t') && line.contains(&plan[..12]))
        .unwrap_or_else(|| panic!("{} is not listed: {}", &plan[..12], out));
    assert!(
        line.contains("needs a person (planner round 3: wb status 54)"),
        "{}",
        line
    );
}
