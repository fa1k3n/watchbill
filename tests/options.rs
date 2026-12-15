//! How `wb` reads its command line: `--`, short options written together, an option given a
//! value it does not take, and words that are not UTF-8. The decisions are in #34. A name that begins with `-` is
//! refused, and any other value that does is taken as it is (#754).

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Runs `wb` in the folder with words that may not be UTF-8, and nothing on standard input.
fn wb_os(folder: &Path, args: &[&[u8]]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args.iter().map(|arg| OsStr::from_bytes(arg)))
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .stdin(std::process::Stdio::null())
        .output()
        .expect("wb could not be started")
}

fn not_known(word: &str) -> String {
    format!("wb init: '{}' is not known\n\n{}", word, usage_alone("init"))
}

fn no_command(word: &str) -> String {
    format!("wb: no command '{}'\n\n{}", word, watchbill::layout::help())
}

/// The run was refused as it was used wrongly: 2, nothing on standard output, and nothing written.
fn assert_refused(run: &Output, folder: &Path, message: &str) {
    assert_eq!(code(run), Some(2), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), "");
    assert_eq!(text(&run.stderr), message);
    assert!(!folder.join(".watchbill").exists());
}

/// The run wrote the file of `wb init --yes` and ended with 0.
fn assert_written(run: &Output, folder: &Path) {
    assert_eq!(code(run), Some(0), "{}", text(&run.stderr));
    assert!(config(folder).is_file());
}

// WB-INIT-39: `--` ends the options.

#[test]
fn test_WB_INIT_39_dash_dash_before_the_command_does_as_the_command() {
    // With no answers, `wb init` ends at the question whether it is OK and writes nothing.
    let folder = repository(None);
    let plain = wb(&folder.path, &["init"], "");
    let run = wb(&folder.path, &["--", "init"], "");
    assert_eq!(code(&run), code(&plain));
    assert_eq!(text(&run.stdout), text(&plain.stdout));
    assert_eq!(text(&run.stderr), text(&plain.stderr));
    assert!(text(&run.stdout).contains("project"), "{}", text(&run.stdout));

    // After `--` every word is a word, also those after the command.
    let run = wb(&folder.path, &["--", "init", "--yes"], "");
    assert_refused(&run, &folder.path, &not_known("--yes"));
}

#[test]
fn test_WB_INIT_39_dash_dash_after_init_does_as_init() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "--yes", "--"], "");
    assert_written(&run, &folder.path);
}

#[test]
fn test_WB_INIT_39_a_word_after_dash_dash_is_not_an_option() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "--", "--yes"], "");
    assert_refused(&run, &folder.path, &not_known("--yes"));

    let run = wb(&folder.path, &["--", "--help"], "");
    assert_refused(&run, &folder.path, &no_command("--help"));
}

#[test]
fn test_WB_INIT_39_dash_dash_alone_does_as_no_command() {
    let folder = folder();
    let run = wb(&folder.path, &["--"], "");
    assert_eq!(code(&run), Some(2));
    assert_eq!(text(&run.stdout), text(&wb(&folder.path, &["help"], "").stdout));
    assert!(
        text(&run.stdout).starts_with("usage: wb <command>"),
        "{}",
        text(&run.stdout)
    );
    assert_eq!(text(&run.stderr), "");
}

#[test]
fn test_WB_INIT_39_dash_dash_after_revision_does_as_revision() {
    let folder = folder();
    let plain = wb(&folder.path, &["revision"], "");
    let run = wb(&folder.path, &["revision", "--"], "");
    assert_eq!(code(&run), code(&plain));
    assert_eq!(text(&run.stdout), text(&plain.stdout));
    assert_eq!(text(&run.stderr), text(&plain.stderr));

    let run = wb(&folder.path, &["revision", "--", "--x"], "");
    assert_eq!(code(&run), Some(2));
    assert_eq!(
        text(&run.stderr),
        format!("wb revision: '--x' is not known\n\n{}", usage_alone("revision"))
    );
}

// WB-INIT-40: short options written together.

#[test]
fn test_WB_INIT_40_dash_yy_does_as_dash_y() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "-yy"], "");
    assert_written(&run, &folder.path);
}

#[test]
fn test_WB_INIT_40_yes_given_twice_does_as_yes() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "--yes", "-y"], "");
    assert_written(&run, &folder.path);
}

#[test]
fn test_WB_INIT_25_dash_h_and_dash_v_are_taken_only_alone() {
    let folder = folder();
    for word in ["-hv", "-vh", "-hh", "-vx"] {
        let run = wb(&folder.path, &[word], "");
        assert_refused(&run, &folder.path, &no_command(word));
    }
}

// WB-INIT-41: an option given a value it does not take.

#[test]
fn test_WB_INIT_41_yes_with_a_value_is_refused_and_named_with_it() {
    let folder = repository(None);
    for word in ["--yes=x", "--yes=", "-y=x"] {
        let run = wb(&folder.path, &["init", word], "");
        assert_refused(&run, &folder.path, &not_known(word));
    }
}

#[test]
fn test_WB_INIT_41_an_unknown_long_option_is_named_with_its_value() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "--force=1"], "");
    assert_refused(&run, &folder.path, &not_known("--force=1"));
}

#[test]
fn test_WB_INIT_41_version_and_help_with_a_value_are_not_commands() {
    let folder = folder();
    for word in ["--version=1", "--help=x", "-h=x", "-v1"] {
        let run = wb(&folder.path, &[word], "");
        assert_refused(&run, &folder.path, &no_command(word));
    }
}

#[test]
fn test_WB_INIT_41_revision_refuses_an_option_with_its_value() {
    let folder = folder();
    let run = wb(&folder.path, &["revision", "--all=yes"], "");
    assert_eq!(code(&run), Some(2));
    assert_eq!(text(&run.stdout), "");
    assert_eq!(
        text(&run.stderr),
        format!("wb revision: '--all=yes' is not known\n\n{}", usage_alone("revision"))
    );
}

// WB-INIT-42: an option that is not known is named alone.

#[test]
fn test_WB_INIT_42_an_option_written_with_others_is_named_alone() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "-yx"], "");
    assert_refused(&run, &folder.path, &not_known("-x"));

    let run = wb(&folder.path, &["init", "-xy"], "");
    assert_refused(&run, &folder.path, &not_known("-x"));
}

#[test]
fn test_WB_INIT_42_an_option_name_that_is_not_utf_8_is_written_with_the_replacement_character() {
    let folder = repository(None);
    let run = wb_os(&folder.path, &[b"init", b"-\xff"]);
    assert_refused(&run, &folder.path, &not_known("-\u{FFFD}"));

    let run = wb_os(&folder.path, &[b"init", b"--a\xffb"]);
    assert_refused(&run, &folder.path, &not_known("--a\u{FFFD}b"));
}

#[test]
fn test_WB_INIT_25_a_word_after_init_that_is_not_utf_8_is_written_as_python_writes_it() {
    let folder = repository(None);
    let run = wb_os(&folder.path, &[b"init", b"a\xffb"]);
    assert_refused(&run, &folder.path, &not_known("a\\udcffb"));

    // The value of an option keeps its bytes too.
    let run = wb_os(&folder.path, &[b"init", b"--yes=\xfe"]);
    assert_refused(&run, &folder.path, &not_known("--yes=\\udcfe"));
}

#[test]
fn test_WB_INIT_25_an_option_at_the_top_that_is_not_utf_8_is_written_as_python_writes_it() {
    let folder = folder();
    let run = wb_os(&folder.path, &[b"-\xff"]);
    assert_refused(&run, &folder.path, &no_command("-\\udcff"));
}

// Round 1 of the review of #41: the same naming in every command, and a short option keeps its value.

#[test]
fn test_WB_INIT_42_revision_names_an_option_written_with_others_alone() {
    let folder = folder();
    let run = wb(&folder.path, &["revision", "-ab"], "");
    assert_eq!(code(&run), Some(2));
    assert_eq!(text(&run.stdout), "");
    assert_eq!(
        text(&run.stderr),
        format!("wb revision: '-a' is not known\n\n{}", usage_alone("revision"))
    );
}

#[test]
fn test_WB_INIT_41_an_unknown_short_option_is_named_with_its_value() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "-x=1"], "");
    assert_refused(&run, &folder.path, &not_known("-x=1"));

    let run = wb(&folder.path, &["init", "-yx=1"], "");
    assert_refused(&run, &folder.path, &not_known("-x=1"));

    let run = wb(&folder.path, &["revision", "-y=x"], "");
    assert_eq!(code(&run), Some(2));
    assert_eq!(
        text(&run.stderr),
        format!("wb revision: '-y=x' is not known\n\n{}", usage_alone("revision"))
    );
}

// WB-CMD-363 and WB-CMD-366 (#754): a name or a word does not begin with `-`; any other value may.

const ORG: &str = "levels: [public, internal, confidential]
runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
default: stand-in
";

/// A set-up repository with the plan 54 accepted, and an organisation's file of the test's own.
struct Bench {
    repo: Folder,
    org: PathBuf,
    _org_folder: Folder,
}

fn bench() -> Bench {
    let repo = repository(None);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let yml = read(&config(&repo.path)) + "confidentiality: internal\n";
    fs::write(config(&repo.path), yml).unwrap();
    issues_ready(&repo.path, &["54"]);
    let org_folder = folder_named("org");
    let org = org_folder.path.join("organisation.yml");
    fs::write(&org, ORG).unwrap();
    Bench {
        repo,
        org,
        _org_folder: org_folder,
    }
}

impl Bench {
    /// `wb plan` with the words after `plan`, in the test process: its status, standard output and standard error.
    fn plan(&self, args: &[&str]) -> (i32, String, String) {
        let words: Vec<OsString> = args.iter().map(OsString::from).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::plan_on(&words, &self.repo.path, &self.org, &mut out, &mut err);
        (status, text(&out), text(&err))
    }
}

/// Every file under the folder with its bytes, those of `.git` (its refs and its objects) among them, sorted.
fn every_file(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                found.push((path, bytes));
            }
        }
    }
    found.sort();
    found
}

fn not_a_name(value: &str, flag: &str) -> String {
    format!(
        "'{}' is not a name for '{}': a name does not begin with '-'",
        value, flag
    )
}

#[test]
fn test_WB_CMD_363_plan_refuses_a_name_that_begins_with_a_dash_and_writes_nothing() {
    let bench = bench();
    let before = every_file(&bench.repo.path);
    // The words after `wb plan`, then the value and the flag that the message names.
    let cases: [(&[&str], &str, &str); 9] = [
        // The owner's line of #754.
        (&["-b", "--from", "github", "707"], "--from", "-b"),
        (&["--name", "-x", "-m", "text"], "-x", "--name"),
        (&["-b-x", "-m", "text"], "-x", "-b"),
        (&["--name=-x", "-m", "text"], "-x", "--name"),
        (&["-b", "-", "-m", "text"], "-", "-b"),
        // A control character is written escaped.
        (&["-b", "-\u{1b}x", "-m", "text"], "-\\u{1b}x", "-b"),
        (&["-b", "55", "--from", "-x", "707"], "-x", "--from"),
        (&["-b", "55", "--from=-x", "707"], "-x", "--from"),
        (&["-b", "55", "--from", "-", "707"], "-", "--from"),
    ];
    for (args, value, flag) in cases {
        let (status, out, err) = bench.plan(args);

        assert_eq!(status, 2, "{:?}: {}{}", args, out, err);
        assert_eq!(out, "", "{:?}", args);
        let said = format!("wb plan: {}", not_a_name(value, flag));
        let usage = format!("\n\n{}", usage_alone("plan"));
        if flag == "--from" {
            // The errors of the words that give a text end with the words `wb plan` takes.
            assert!(err.starts_with(&said) && err.ends_with(&usage), "{:?}: {}", args, err);
        } else {
            assert_eq!(err, format!("{}{}", said, usage), "{:?}", args);
        }
        assert!(every_file(&bench.repo.path) == before, "{:?} wrote", args);
    }
}

#[test]
fn test_WB_CMD_363_start_and_prompt_refuse_a_runner_that_begins_with_a_dash_and_write_nothing() {
    let bench = bench();
    let (repo, org) = (bench.repo.path.as_path(), bench.org.as_path());
    let state = folder_named("state");
    let before = every_file(repo);
    let cases: [(&[&str], &str); 3] = [
        (&["--runner", "-x"], "-x"),
        (&["--runner=-x"], "-x"),
        (&["--runner", "-"], "-"),
    ];
    for (given, value) in cases {
        let start = [&["start", "coder", "54"], given].concat();
        let prompt = [&["coder", "54"], given].concat();
        for (run, name, command) in [
            (
                start_in(repo, org, true, Some(&state.path), &start),
                "wb start coder",
                "start",
            ),
            (prompt_with(repo, org, &prompt), "wb prompt", "prompt"),
        ] {
            assert_eq!(code(&run), Some(2), "{} {:?}: {}", name, given, text(&run.stderr));
            assert_eq!(text(&run.stdout), "", "{} {:?}", name, given);
            assert_eq!(
                text(&run.stderr),
                format!(
                    "{}: {}\n\n{}",
                    name,
                    not_a_name(value, "--runner"),
                    usage_alone(command)
                ),
                "{} {:?}",
                name,
                given
            );
            assert!(every_file(repo) == before, "{} {:?} wrote", name, given);
            assert!(every_file(&state.path).is_empty(), "{} {:?} wrote", name, given);
        }
    }
}

#[test]
fn test_WB_CMD_363_status_refuses_a_session_and_a_stage_that_begin_with_a_dash_and_writes_nothing() {
    let bench = bench();
    let before = every_file(&bench.repo.path);
    for flag in ["--session", "--stage"] {
        let attached = format!("{}=-x", flag);
        let cases: [(&[&str], &str); 3] = [(&[flag, "-x"], "-x"), (&[&attached], "-x"), (&[flag, "-"], "-")];
        for (given, value) in cases {
            let run = wb(&bench.repo.path, &[&["status"], given].concat(), "");

            assert_eq!(code(&run), Some(2), "{:?}: {}", given, text(&run.stderr));
            assert_eq!(text(&run.stdout), "", "{:?}", given);
            assert_eq!(
                text(&run.stderr),
                format!("wb status: {}\n\n{}", not_a_name(value, flag), usage_alone("status")),
                "{:?}",
                given
            );
            assert!(every_file(&bench.repo.path) == before, "{:?} wrote", given);
        }
    }
}

#[test]
fn test_WB_CMD_366_plan_takes_a_message_and_a_file_that_begin_with_a_dash() {
    let bench = bench();
    put(&bench.repo.path, "-x", "The brakes hold.\n");
    for (name, given, held) in [("55", ["-m", "-x"], "-x"), ("56", ["-F", "-x"], "The brakes hold.")] {
        let (status, out, err) = bench.plan(&[&["-b", name], &given[..]].concat());

        assert_eq!(status, 0, "{:?}: {}{}", given, out, err);
        let jobs = format!("refs/watchbill/plans/{}:jobs", plan_hash_of(&bench.repo.path, name));
        let listed = git_text(&bench.repo.path, &["ls-tree", "--name-only", &jobs]).unwrap();
        let job = format!("{}/{}", jobs, listed.trim());
        let job = git_text(&bench.repo.path, &["cat-file", "blob", &job]).unwrap();
        assert_eq!(job.trim_end(), held, "{:?}", given);
    }
}

#[test]
fn test_WB_CMD_366_prompt_takes_a_value_of_a_placeholder_that_begins_with_a_dash() {
    let bench = bench();
    for given in [&["--requirements", "-x-as-given"][..], &["--requirements=-x-as-given"]] {
        let args = [&["coder", "54", "--branch", "plan-54"], given].concat();
        let run = prompt_with(&bench.repo.path, &bench.org, &args);

        assert_eq!(code(&run), Some(0), "{:?}: {}", given, text(&run.stderr));
        assert!(
            text(&run.stdout).contains("-x-as-given"),
            "{:?}: {}",
            given,
            text(&run.stdout)
        );
    }
}
