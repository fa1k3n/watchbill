//! `wb accept` checks the lists of a plan's file for a build (#827): `needs` of `watchbill.yml` is run for each path
//! of `changes` and of the coder's and the fixer's `reads`, which must hold what it prints, or what `build_files`
//! holds; the tester's lists are not refused, and `wb accept` says in one line where the tester cannot build, and where
//! nothing checks that a list builds. The `needs` and the `build_files` of this repository's own `watchbill.yml`.
//!
//! Run as a person runs it, in a repository made for the test.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ISSUE: &str = "issue: '54'
from: 3f0c1d9e
requirements:
  - id: '54.1'
    text: The brake holds.
    source: the goal
interface: |
  int brake_hold(void);
changes: [src/brake.c, tests/test_brake.c]
reads:
  tester: [include/brake.h]
  coder: [include/brake.h]
  reviewer: [docs/reviewer.md]
  fixer: [include/brake.h]
existing_tests_changed: []
questions: []
";

/// A repository set up by `wb init --yes`, with a git identity of its own.
fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    commit_config(&folder.path);
    folder
}

/// Adds lines to `watchbill.yml`.
fn add(folder: &Folder, lines: &str) {
    let mut file = fs::OpenOptions::new().append(true).open(config(&folder.path)).unwrap();
    file.write_all(lines.as_bytes()).unwrap();
    commit_config(&folder.path);
}

/// Gives `watchbill.yml` the pattern `needs`, written in single quotes.
fn needs(folder: &Folder, command: &str) {
    add(folder, &format!("needs: '{}'\n", command.replace('\'', "''")));
}

/// The plan's file of 54 on its plan's ref (#404).
fn with_issue(folder: &Folder, issue_file: &str) {
    file_on_ref(&folder.path, "54", issue_file);
}

/// Whether the plan's file of 54 is accepted: a tag of its acceptance is there (#404).
fn accepted(folder: &Folder) -> bool {
    !acceptance_tags(&folder.path, "54").trim().is_empty()
}

/// Every plain file under a folder, with its bytes, sorted by path.
fn snapshot(folder: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, at: &Path, found: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().map(|name| name == ".git").unwrap_or(false) {
                continue;
            }
            if path.is_dir() {
                walk(base, &path, found);
            } else {
                found.push((
                    path.strip_prefix(base).unwrap().to_str().unwrap().to_string(),
                    fs::read(&path).unwrap(),
                ));
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, folder, &mut found);
    found.sort();
    found
}

/// `wb accept 54` with the flags given. Not with `--no-commit`: it says all that `-v` says.
fn accept(folder: &Folder, flags: &[&str]) -> Output {
    let mut args = vec!["accept", "54"];
    args.extend_from_slice(flags);
    wb(&folder.path, &args, "")
}

/// `wb accept 54` refused: status 1, nothing written. What it said on standard error is the result.
fn refused(folder: &Folder, flags: &[&str]) -> String {
    let before = snapshot(&folder.path);
    let run = accept(folder, flags);
    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(snapshot(&folder.path), before, "something was written");
    assert!(!accepted(folder));
    text(&run.stderr)
}

/// `wb accept 54` taken: status 0, and the acceptance written. What it said, standard output and then standard error.
fn taken(folder: &Folder, flags: &[&str]) -> (String, String) {
    let run = accept(folder, flags);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(accepted(folder));
    (text(&run.stdout), text(&run.stderr))
}

/// The lines of a refusal that name a missing path.
fn misses(said: &str) -> Vec<String> {
    said.lines()
        .filter(|line| line.starts_with("  - "))
        .map(String::from)
        .collect()
}

/// How many times a whole line is said, with or without a full stop at its end: the words given hold none.
fn said(err: &str, line: &str) -> usize {
    err.lines()
        .filter(|one| *one == line || one.strip_suffix('.') == Some(line))
        .count()
}

const NO_NEEDS: &str = "wb accept: nothing checks that these lists build: add needs to watchbill.yml";
const NO_TESTS: &str = "wb accept: wb cannot tell whether the tester can build: add tests to watchbill.yml";

/// The line that says the tester does not build, for `files` files.
fn not_built(files: usize) -> String {
    let words = if files == 1 {
        "1 file".to_string()
    } else {
        format!("{} files", files)
    };
    format!(
        "wb accept: the tester does not build: its list leaves out {} that its tests need (it writes the tests and runs none)",
        words
    )
}

/// The first of the lines that say the tester cannot build, whatever its count, or none.
fn says_not_built(err: &str) -> Vec<String> {
    err.lines()
        .filter(|line| line.starts_with("wb accept: the tester does not build"))
        .map(String::from)
        .collect()
}

// ---- WB-TASK-380: the coder's and the fixer's lists are held against `needs`, and `build_files` is not missing ----

#[test]
fn test_WB_TASK_380_a_path_missing_from_the_fixer_s_reads_is_refused_with_the_role_the_file_and_the_path() {
    let folder = set_up();
    with_issue(&folder, &ISSUE.replace("fixer: [include/brake.h]", "fixer: []"));
    needs(&folder, "case {file} in src/brake.c) echo include/brake.h;; esac");

    let err = refused(&folder, &[]);

    let lines = misses(&err);
    assert_eq!(lines.len(), 1, "{}", err);
    for what in ["fixer", "src/brake.c", "include/brake.h"] {
        assert!(lines[0].contains(what), "{} is not named: {}", what, err);
    }
    assert!(!lines[0].contains("coder") && !lines[0].contains("tester"), "{}", err);
}

#[test]
fn test_WB_TASK_380_a_file_of_the_fixer_s_reads_is_run_and_what_it_prints_is_held_against_the_fixer_s_list() {
    let folder = set_up();
    with_issue(
        &folder,
        &ISSUE.replace("fixer: [include/brake.h]", "fixer: [include/brake.h, src/extra.c]"),
    );
    needs(&folder, "case {file} in src/extra.c) echo src/other.h;; esac");

    let err = refused(&folder, &[]);

    let lines = misses(&err);
    assert_eq!(lines.len(), 1, "{}", err);
    for what in ["fixer", "src/extra.c", "src/other.h"] {
        assert!(lines[0].contains(what), "{} is not named: {}", what, err);
    }
}

#[test]
fn test_WB_TASK_380_a_file_of_the_coder_s_reads_is_run_and_what_it_prints_is_held_against_the_coder_s_list() {
    let folder = set_up();
    with_issue(
        &folder,
        &ISSUE.replace("coder: [include/brake.h]", "coder: [include/brake.h, src/extra.c]"),
    );
    needs(&folder, "case {file} in src/extra.c) echo src/other.h;; esac");

    let err = refused(&folder, &[]);

    let lines = misses(&err);
    assert_eq!(lines.len(), 1, "{}", err);
    for what in ["coder", "src/extra.c", "src/other.h"] {
        assert!(lines[0].contains(what), "{} is not named: {}", what, err);
    }
}

#[test]
fn test_WB_TASK_380_a_path_of_build_files_that_needs_prints_is_not_missing_from_a_list() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    add(&folder, "build_files: [Makefile, ci]\n");
    needs(
        &folder,
        "case {file} in src/brake.c) echo include/brake.h; echo Makefile; echo ci/build.sh;; esac",
    );

    let (_, err) = taken(&folder, &[]);

    assert!(!err.contains("Makefile") && !err.contains("ci/build.sh"), "{}", err);
}

#[test]
fn test_WB_TASK_380_a_path_in_neither_a_list_nor_changes_nor_build_files_is_still_refused() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    add(&folder, "build_files: [Makefile]\n");
    needs(
        &folder,
        "case {file} in src/brake.c) echo Makefile; echo include/regs.h;; esac",
    );

    let err = refused(&folder, &[]);

    let lines = misses(&err);
    assert_eq!(lines.len(), 2, "{}", err);
    for role in ["coder", "fixer"] {
        assert!(
            lines.iter().any(|line| line.contains(role) && line.contains("include/regs.h")),
            "{}: {}",
            role,
            err
        );
    }
    assert!(!err.contains("Makefile"), "{}", err);
}

#[test]
fn test_WB_TASK_380_the_reads_of_the_review_are_not_run() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    needs(&folder, "case {file} in docs/reviewer.md) echo secret/key.h;; esac");

    let (_, err) = taken(&folder, &[]);

    assert!(!err.contains("secret/key.h"), "{}", err);
}

// ---- WB-TASK-381: the tester's lists are run, and a path missing from them does not refuse the file ----

#[test]
fn test_WB_TASK_381_a_path_missing_from_the_tester_s_list_does_not_refuse_the_plan_s_file() {
    let folder = set_up();
    // The coder and the fixer hold what `needs` prints; the tester's reads and `changes` do not.
    let file = ISSUE
        .replace("coder: [include/brake.h]", "coder: [include/brake.h, include/regs.h]")
        .replace("fixer: [include/brake.h]", "fixer: [include/brake.h, include/regs.h]");
    with_issue(&folder, &file);
    needs(&folder, "case {file} in src/brake.c) echo include/regs.h;; esac");

    let (out, err) = taken(&folder, &[]);

    assert!(!err.contains("refused") && misses(&err).is_empty(), "{}{}", out, err);
}

#[test]
fn test_WB_TASK_381_needs_is_run_for_each_path_of_the_tester_s_reads_too() {
    let folder = set_up();
    // `tests/fixture.c` is the tester's alone: a person sees what needs says of it only through the tester's line.
    let file = ISSUE.replace("tester: [include/brake.h]", "tester: [include/brake.h, tests/fixture.c]");
    with_issue(&folder, &file);
    needs(&folder, "case {file} in tests/fixture.c) echo tests/helpers.h;; esac");

    let (_, err) = taken(&folder, &[]);

    assert_eq!(said(&err, &not_built(1)), 1, "{}", err);
}

// ---- WB-TASK-382: one line where the tester does not build ----

/// The plan's file where the coder and the fixer hold `include/regs.h` and `include/units.h`, and the tester's list
/// has neither; `tests/test_brake.c` of `changes` needs both.
fn tester_cannot_build(folder: &Folder) {
    let file = ISSUE
        .replace("coder: [include/brake.h]", "coder: [include/brake.h, include/regs.h, include/units.h]")
        .replace("fixer: [include/brake.h]", "fixer: [include/brake.h, include/regs.h, include/units.h]");
    with_issue(folder, &file);
    add(folder, "tests: [tests]\n");
    needs(
        folder,
        "case {file} in tests/test_brake.c) echo include/brake.h; echo include/regs.h; echo include/units.h;; esac",
    );
}

#[test]
fn test_WB_TASK_382_a_test_of_changes_that_needs_what_the_tester_s_list_leaves_out_is_said_in_one_line_with_and_without_q() {
    for flags in [&[][..], &["-q"], &["-v"]] {
        let folder = set_up();
        tester_cannot_build(&folder);

        let (_, err) = taken(&folder, flags);

        assert_eq!(said(&err, &not_built(2)), 1, "{:?}: {}", flags, err);
        assert_eq!(says_not_built(&err).len(), 1, "{:?}: {}", flags, err);
        assert!(!err.contains(NO_TESTS) && !err.contains(NO_NEEDS), "{:?}: {}", flags, err);
    }
}

#[test]
fn test_WB_TASK_382_with_v_each_path_follows_on_a_line_of_its_own_after_a_tab_as_the_file_needs_the_path() {
    let folder = set_up();
    tester_cannot_build(&folder);

    let (_, err) = taken(&folder, &["-v"]);

    let lines: Vec<&str> = err.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.trim_end_matches('.') == not_built(2))
        .expect(&err);
    let after: Vec<&str> = lines[at + 1..].iter().copied().filter(|line| line.starts_with('\t')).collect();
    for line in ["\ttests/test_brake.c needs include/regs.h", "\ttests/test_brake.c needs include/units.h"] {
        assert!(after.contains(&line), "{:?} not in {:?}", line, after);
    }
    // Not said without `-v`.
    let (_, quiet) = {
        let folder = set_up();
        tester_cannot_build(&folder);
        taken(&folder, &[])
    };
    assert!(quiet.lines().all(|line| !line.starts_with('\t')), "{}", quiet);
}

#[test]
fn test_WB_TASK_382_a_path_two_files_need_is_counted_once_and_one_file_is_said_in_the_singular() {
    let folder = set_up();
    let file = ISSUE
        .replace("tester: [include/brake.h]", "tester: [include/brake.h, tests/fixture.c]")
        .replace("coder: [include/brake.h]", "coder: [include/brake.h, include/regs.h]")
        .replace("fixer: [include/brake.h]", "fixer: [include/brake.h, include/regs.h]");
    with_issue(&folder, &file);
    add(&folder, "tests: [tests]\n");
    needs(
        &folder,
        "case {file} in tests/test_brake.c|tests/fixture.c) echo include/regs.h;; esac",
    );

    let (_, err) = taken(&folder, &[]);

    assert_eq!(said(&err, &not_built(1)), 1, "{}", err);
}

#[test]
fn test_WB_TASK_382_a_path_needed_only_by_a_file_of_changes_that_is_no_test_is_not_counted() {
    let folder = set_up();
    let file = ISSUE
        .replace("coder: [include/brake.h]", "coder: [include/brake.h, include/regs.h]")
        .replace("fixer: [include/brake.h]", "fixer: [include/brake.h, include/regs.h]");
    with_issue(&folder, &file);
    add(&folder, "tests: [tests]\n");
    needs(&folder, "case {file} in src/brake.c) echo include/regs.h;; esac");

    let (_, err) = taken(&folder, &["-v"]);

    assert!(says_not_built(&err).is_empty(), "{}", err);
    assert!(!err.contains(NO_TESTS), "{}", err);
}

#[test]
fn test_WB_TASK_382_a_file_of_the_tester_s_reads_is_counted_where_watchbill_yml_has_no_tests() {
    let folder = set_up();
    let file = ISSUE.replace("tester: [include/brake.h]", "tester: [include/brake.h, tests/fixture.c]");
    with_issue(&folder, &file);
    needs(&folder, "case {file} in tests/fixture.c) echo tests/helpers.h;; esac");

    let (_, err) = taken(&folder, &[]);

    assert_eq!(said(&err, &not_built(1)), 1, "{}", err);
    assert!(!err.contains(NO_TESTS), "{}", err);
}

#[test]
fn test_WB_TASK_382_where_the_tester_builds_the_line_is_not_said() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    add(&folder, "tests: [tests]\n");
    needs(&folder, "case {file} in tests/test_brake.c) echo include/brake.h;; esac");

    for flags in [&[][..], &["-v"]] {
        let folder = set_up();
        with_issue(&folder, ISSUE);
        add(&folder, "tests: [tests]\n");
        needs(&folder, "case {file} in tests/test_brake.c) echo include/brake.h;; esac");
        let (_, err) = taken(&folder, flags);
        assert!(says_not_built(&err).is_empty() && !err.contains(NO_TESTS), "{}", err);
    }
}

// ---- WB-TASK-383: where nothing checks that the lists build ----

#[test]
fn test_WB_TASK_383_with_no_needs_one_line_on_standard_error_says_so_with_and_without_q_and_v() {
    for flags in [&[][..], &["-q"], &["-v"], &["-q", "-v"]] {
        let folder = set_up();
        with_issue(&folder, ISSUE);

        let (_, err) = taken(&folder, flags);

        assert_eq!(said(&err, NO_NEEDS), 1, "{:?}: {}", flags, err);
    }
}

#[test]
fn test_WB_TASK_383_with_needs_the_line_is_not_said() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    needs(&folder, "true");

    let (out, err) = taken(&folder, &["-v"]);

    assert!(!err.contains("nothing checks") && !out.contains("nothing checks"), "{}{}", out, err);
}

// ---- WB-TASK-384: a refused wb accept says none of these lines ----

#[test]
fn test_WB_TASK_384_a_refusal_says_none_of_the_lines_of_the_checks_of_the_lists() {
    // No `needs`, and the plan's file refused for a path of `changes` under `build_files`.
    let folder = set_up();
    with_issue(
        &folder,
        &ISSUE.replace(
            "changes: [src/brake.c, tests/test_brake.c]",
            "changes: [src/brake.c, Makefile]",
        ),
    );
    add(&folder, "build_files: [Makefile]\n");
    let err = refused(&folder, &["-v"]);
    assert!(!err.contains("nothing checks") && !err.contains("cannot tell"), "{}", err);

    // `needs`, the tester cannot build and the coder's list is missing a path.
    let folder = set_up();
    with_issue(&folder, ISSUE);
    add(&folder, "tests: [tests]\n");
    needs(
        &folder,
        "case {file} in tests/test_brake.c) echo include/regs.h;; src/brake.c) echo include/regs.h;; esac",
    );
    for flags in [&[][..], &["-v"], &["-q"]] {
        let err = refused(&folder, flags);
        assert!(says_not_built(&err).is_empty(), "{:?}: {}", flags, err);
        assert!(!err.contains(NO_TESTS) && !err.contains(NO_NEEDS), "{:?}: {}", flags, err);
    }
}

// ---- WB-TASK-386: needs and no tests ----

#[test]
fn test_WB_TASK_386_with_needs_and_no_tests_a_path_the_tester_lacks_for_a_path_of_changes_says_it_cannot_tell() {
    for flags in [&[][..], &["-q"], &["-v"]] {
        let folder = set_up();
        let file = ISSUE
            .replace("coder: [include/brake.h]", "coder: [include/brake.h, include/regs.h]")
            .replace("fixer: [include/brake.h]", "fixer: [include/brake.h, include/regs.h]");
        with_issue(&folder, &file);
        needs(&folder, "case {file} in tests/test_brake.c) echo include/regs.h;; esac");

        let (_, err) = taken(&folder, flags);

        assert_eq!(said(&err, NO_TESTS), 1, "{:?}: {}", flags, err);
        assert!(says_not_built(&err).is_empty(), "{:?}: {}", flags, err);
    }
}

#[test]
fn test_WB_TASK_386_where_the_tester_lacks_nothing_the_line_is_not_said() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    needs(&folder, "case {file} in tests/test_brake.c) echo include/brake.h;; esac");

    let (_, err) = taken(&folder, &["-v"]);

    assert!(!err.contains(NO_TESTS) && says_not_built(&err).is_empty(), "{}", err);
}

// ---- WB-TASK-387: with -v, the lists that pass are said as checked ----

/// The lines of both streams.
fn both((out, err): (String, String)) -> String {
    format!("{}{}", out, err)
}

#[test]
fn test_WB_TASK_387_with_v_a_plan_whose_lists_pass_says_that_each_file_the_coder_and_the_fixer_see_has_what_it_needs() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    needs(&folder, "true");

    let said_all = both(taken(&folder, &["-v"]));

    // `src/brake.c`, `tests/test_brake.c` and `include/brake.h`, each once.
    let line = "wb accept: the lists were checked by needs of watchbill.yml, for 3 files: each file the coder and the fixer see has what it needs to build";
    assert_eq!(said(&said_all, line), 1, "{}", said_all);
    assert!(!said_all.contains("by `needs`"), "{}", said_all);
}

#[test]
fn test_WB_TASK_387_one_file_is_said_in_the_singular() {
    let folder = set_up();
    let file = ISSUE
        .replace("changes: [src/brake.c, tests/test_brake.c]", "changes: [src/brake.c]")
        .replace("[include/brake.h]", "[]")
        .replace("reviewer: [docs/reviewer.md]", "reviewer: []");
    with_issue(&folder, &file);
    needs(&folder, "true");

    let said_all = both(taken(&folder, &["-v"]));

    let line = "wb accept: the lists were checked by needs of watchbill.yml, for 1 file: each file the coder and the fixer see has what it needs to build";
    assert_eq!(said(&said_all, line), 1, "{}", said_all);
}

#[test]
fn test_WB_TASK_387_without_v_it_is_not_said() {
    let folder = set_up();
    with_issue(&folder, ISSUE);
    needs(&folder, "true");

    let said_all = both(taken(&folder, &[]));

    assert!(!said_all.contains("were checked by"), "{}", said_all);
}

// ---- WB-TASK-385, WB-BUILD-565: the words of the prompts of the planner and the tester ----

/// The text of the prompt of `role` as the package's revision holds it, its placeholders not filled in.
fn prompt_of(role: &str) -> String {
    fs::read_to_string(repository_root().join("share/watchbill/revision/roles").join(format!("{}.md", role))).unwrap()
}

/// The paragraphs of a prompt, split at the blank line, and the bullets, one to a line.
fn parts(prompt: &str) -> Vec<String> {
    prompt
        .split("\n\n")
        .flat_map(|part| part.lines().map(String::from).collect::<Vec<_>>())
        .collect()
}

#[test]
fn test_WB_TASK_385_the_planner_s_prompt_says_needs_is_run_for_the_changes_and_the_coder_s_and_the_fixer_s_reads() {
    let prompt = prompt_of("planner");
    let lines = parts(&prompt);
    let said = lines
        .iter()
        .find(|line| line.contains("`needs`") && line.contains("`wb accept` runs it"))
        .unwrap_or_else(|| panic!("no line says what `wb accept` runs needs for: {}", prompt));
    assert!(said.contains("coder's and the fixer's"), "{}", said);
    assert!(said.contains("`changes`") && said.contains("`reads`"), "{}", said);
    assert!(!said.contains("tester's and the coder's"), "{}", said);
}

#[test]
fn test_WB_TASK_385_the_planner_s_prompt_says_the_tester_s_reads_get_a_header_or_a_stub_and_never_the_code_under_test() {
    let prompt = prompt_of("planner");
    let lines = parts(&prompt);
    let said = lines
        .iter()
        .find(|line| {
            line.contains("header") && line.contains("stub") && line.contains("tester") && line.contains("never")
        })
        .unwrap_or_else(|| {
            panic!(
                "no line says that the tester's reads get a header or a stub, never the code: {}",
                prompt
            )
        });
    assert!(said.contains("`reads`"), "{}", said);
}

#[test]
fn test_WB_BUILD_565_the_tester_s_prompt_says_to_write_the_tests_run_none_give_the_missing_files_under_red_and_set_no_needs_person() {
    let prompt = prompt_of("tester");
    let lines = parts(&prompt);
    let said = lines.iter().find(|line| {
        line.contains("`red`")
            && line.contains("`needs_person`")
            && line.contains("build")
            && (line.contains("runs none") || line.contains("run none"))
    });
    assert!(
        said.is_some(),
        "no line says that where the view lacks what the tests need to build, the tester runs none, says why under `red` and sets no `needs_person`: {}",
        prompt
    );
}

// ---- WB-BUILD-566, WB-BUILD-567: the `needs` and the `build_files` of this repository ----

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The `watchbill.yml` of this repository, where the whole repository is checked out; no view of a session holds it.
fn own_settings(test: &str) -> Option<yaml_rust2::Yaml> {
    let path = repository_root().join(".watchbill/watchbill.yml");
    let Ok(text) = fs::read_to_string(&path) else {
        eprintln!("{}: nothing checked, {} is not here: only a whole checkout holds it", test, path.display());
        return None;
    };
    Some(yaml_rust2::YamlLoader::load_from_str(&text).unwrap().remove(0))
}

/// What `needs` of this repository prints for `path`, run at the root, as `wb accept` runs it.
fn printed_for(pattern: &str, path: &str) -> Vec<String> {
    let run = Command::new("sh")
        .arg("-c")
        .arg(pattern.replace("{file}", &format!("'{}'", path)))
        .current_dir(repository_root())
        .output()
        .unwrap();
    assert!(run.status.success(), "needs for {}: {}", path, text(&run.stderr));
    text(&run.stdout).lines().map(String::from).collect()
}

/// The files that git tracks in each folder, one list.
fn tracked_in(folders: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for folder in folders {
        let run = Command::new("git")
            .arg("-c")
            .arg(format!("safe.directory={}", repository_root().display()))
            .arg("ls-files")
            .arg("--")
            .arg(folder)
            .current_dir(repository_root())
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", text(&run.stderr));
        let listed: Vec<String> = text(&run.stdout).lines().map(String::from).collect();
        assert!(!listed.is_empty(), "git tracks no file in {}", folder);
        found.extend(listed);
    }
    found
}

#[test]
fn test_WB_BUILD_566_needs_of_this_repository_prints_the_files_the_tests_read_for_a_rust_file_of_src_or_tests_and_nothing_else() {
    let Some(settings) = own_settings("test_WB_BUILD_566") else {
        return;
    };
    let pattern = settings["needs"].as_str().expect("watchbill.yml of this repository has no `needs`");
    let mut wanted = tracked_in(&["src", "tests/common", "share/watchbill"]);
    wanted.sort();
    for path in [
        "src/view.rs",
        "src/view/paths.rs",
        "tests/view.rs",
        "tests/a_test_not_yet_there.rs",
        "src/not_yet_there.rs",
    ] {
        let mut printed = printed_for(pattern, path);
        let count = printed.len();
        printed.sort();
        printed.dedup();
        assert_eq!(printed.len(), count, "{}: a path is printed twice", path);
        assert_eq!(printed, wanted, "for {}", path);
    }
    for path in [
        "docs/view.md",
        "tests/golden/status/done.json",
        "src/notes.txt",
        "Cargo.toml",
        "acceptance/WbLibrary.py",
        "share/watchbill/revisions.txt",
    ] {
        assert_eq!(printed_for(pattern, path), Vec::<String>::new(), "for {}", path);
    }
}

#[test]
fn test_WB_BUILD_567_a_folder_of_tests_needs_what_needs_prints_and_the_build_files_passes_cargo_test_with_no_network() {
    let Some(settings) = own_settings("test_WB_BUILD_567") else {
        return;
    };
    let pattern = settings["needs"].as_str().expect("watchbill.yml of this repository has no `needs`");
    let entries: Vec<String> = settings["build_files"]
        .as_vec()
        .expect("watchbill.yml of this repository has no `build_files`")
        .iter()
        .map(|entry| entry.as_str().unwrap().to_string())
        .collect();
    assert!(entries.iter().any(|entry| entry == ".cargo/config.toml"), "{:?}", entries);

    let folder = folder_named("needs-only");
    let mut files = printed_for(pattern, "tests/needs.rs");
    files.push("tests/needs.rs".to_string());
    for entry in &entries {
        let tracked = tracked_in(&[entry.as_str()]);
        files.extend(tracked);
    }
    files.sort();
    files.dedup();
    for path in &files {
        let to = folder.path.join(path);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(repository_root().join(path), &to).unwrap_or_else(|why| panic!("{}: {}", path, why));
    }

    let target = folder_named("needs-only-target");
    let run = Command::new(env!("CARGO"))
        .args(["test", "--offline", "--test", "needs"])
        .current_dir(&folder.path)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", &target.path)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "cargo test --test needs in a folder of {} files:\n{}\n{}",
        files.len(),
        text(&run.stdout),
        text(&run.stderr)
    );
}

