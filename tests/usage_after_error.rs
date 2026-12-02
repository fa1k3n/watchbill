//! A command given wrongly prints the error and the usage that fits it, never the usage of every
//! command (#363). A word that is no command prints what `wb --help` prints.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::path::Path;
use std::process::{Command, Output};
use watchbill::layout;
use watchbill::USAGE;

/// Every command that takes options or words and is built.
const COMMANDS: [&str; 18] = [
    "init", "check", "doctor", "upgrade", "add", "rm", "plan", "accept", "start", "status", "view", "log", "answer",
    "checkout", "clean", "prompt", "revision", "compare",
];

/// Runs `wb` in the folder with a home folder of its own: nothing of the person's is read.
fn run(folder: &Path, args: &[&str]) -> Output {
    let home = folder.join(".home");
    std::fs::create_dir_all(&home).unwrap();
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .stdin(std::process::Stdio::null())
        .output()
        .expect("wb could not be started")
}

/// A repository that `wb init --yes` has set up, so that a command fails for its use and no other reason.
fn set_up() -> Folder {
    let folder = repository(None);
    let init = run(&folder.path, &["init", "--yes"]);
    assert_eq!(code(&init), Some(0), "{}", text(&init.stderr));
    folder
}

/// The usage lines of `wb help <command>`: the lines up to the first empty one.
fn usage_of(folder: &Path, command: &str) -> String {
    let help = run(folder, &["help", command]);
    assert_eq!(code(&help), Some(0), "{}", text(&help.stderr));
    let help = text(&help.stdout);
    let end = help.find("\n\n").map(|at| at + 1).unwrap_or(help.len());
    help[..end].to_string()
}

/// The lines of a usage that open a command: `  wb <name> ...`.
fn opens_of(usage: &str) -> Vec<&str> {
    usage.lines().filter(|line| line.starts_with("  wb ")).collect()
}

/// The run ended with 2, wrote nothing to standard output, and its standard error is the error,
/// an empty line and the usage of `command` alone.
fn assert_usage_of(folder: &Path, args: &[&str], command: &str) {
    let result = run(folder, args);
    let err = text(&result.stderr);
    assert_eq!(code(&result), Some(2), "wb {}: {}", args.join(" "), err);
    assert_eq!(text(&result.stdout), "", "wb {}", args.join(" "));
    let usage = usage_of(folder, command);
    assert!(
        err.ends_with(&format!("\n\n{}", usage)),
        "wb {}: the error is not followed by the usage of {} alone:\n{}",
        args.join(" "),
        command,
        err
    );
    // No line of the usage of another command.
    let own = opens_of(&usage);
    for line in opens_of(&err) {
        assert!(
            own.contains(&line),
            "wb {}: a line of another command: {}",
            args.join(" "),
            line
        );
    }
    assert!(
        err.lines().count() < 30,
        "wb {}: {} lines",
        args.join(" "),
        err.lines().count()
    );
}

// WB-CMD-73: a word that is no command.

#[test]
fn test_WB_CMD_73_a_word_that_is_no_command_prints_what_help_prints() {
    let folder = folder();
    let help = run(&folder.path, &["--help"]);
    assert_eq!(code(&help), Some(0));
    let help = text(&help.stdout);
    assert!(help.starts_with("usage: wb <command> [<args>]\n"), "{}", help);
    let result = run(&folder.path, &["foo"]);
    assert_eq!(code(&result), Some(2));
    assert_eq!(text(&result.stdout), "");
    assert_eq!(text(&result.stderr), format!("wb: no command 'foo'\n\n{}", help));
}

#[test]
fn test_WB_CMD_73_an_option_that_is_no_command_prints_what_help_prints() {
    let folder = folder();
    let help = text(&run(&folder.path, &["--help"]).stdout);
    let result = run(&folder.path, &["--bogus"]);
    assert_eq!(code(&result), Some(2));
    assert_eq!(text(&result.stdout), "");
    assert_eq!(text(&result.stderr), format!("wb: no command '--bogus'\n\n{}", help));
}

#[test]
fn test_WB_CMD_73_the_text_after_a_wrong_word_is_short_and_has_no_usage_of_a_command() {
    let folder = folder();
    let result = run(&folder.path, &["foo"]);
    let err = text(&result.stderr);
    assert!(err.lines().count() < 40, "{} lines", err.lines().count());
    assert!(!err.contains("[-q | --quiet]"), "{}", err);
    assert!(!err.contains(USAGE), "{}", err);
}

// WB-CMD-74: a command given an option it does not know.

#[test]
fn test_WB_CMD_74_status_with_an_unknown_option_prints_its_usage_alone() {
    let folder = set_up();
    let result = run(&folder.path, &["status", "--bogus"]);
    let err = text(&result.stderr);
    assert_eq!(code(&result), Some(2), "{}", err);
    assert!(err.starts_with("wb status:"), "{}", err);
    assert!(err.contains("--bogus"), "{}", err);
    let usage = usage_of(&folder.path, "status");
    assert!(usage.contains("  wb status [<plan>]"), "{}", usage);
    assert!(err.ends_with(&format!("\n\n{}", usage)), "{}", err);
    for other in ["init", "check", "plan", "start", "view", "log", "accept", "prompt"] {
        assert!(!err.contains(&format!("\n  wb {}", other)), "{}: {}", other, err);
    }
}

#[test]
fn test_WB_CMD_74_the_usage_after_an_error_is_the_first_lines_of_help_of_the_command() {
    let folder = set_up();
    let help = text(&run(&folder.path, &["help", "status"]).stdout);
    let err = text(&run(&folder.path, &["status", "--bogus"]).stderr);
    let usage = usage_of(&folder.path, "status");
    assert!(help.starts_with(&usage), "{}", help);
    assert!(err.ends_with(&usage), "{}", err);
}

#[test]
fn test_WB_CMD_74_revert_prints_its_message_and_the_usage_of_checkout_alone() {
    let folder = set_up();
    let result = run(&folder.path, &["revert"]);
    let err = text(&result.stderr);
    assert_eq!(code(&result), Some(2), "{}", err);
    assert_eq!(text(&result.stdout), "");
    let (message, usage) = err.split_once("\n\n").expect("no empty line after the message");
    assert!(message.starts_with("wb: no command 'revert'"), "{}", err);
    assert!(message.contains("wb checkout"), "{}", err);
    assert_eq!(usage, usage_of(&folder.path, "checkout"), "{}", err);
}

// WB-CMD-75: no command appends the usage of another.

#[test]
fn test_WB_CMD_75_every_command_given_an_unknown_option_prints_its_own_usage_alone() {
    let folder = set_up();
    for command in COMMANDS {
        assert_usage_of(&folder.path, &[command, "--bogus"], command);
    }
}

#[test]
fn test_WB_CMD_75_plan_with_a_word_missing_or_too_many_prints_its_usage_alone() {
    let folder = set_up();
    for args in [
        &["plan"][..],
        &["plan", "show"],
        &["plan", "remove"],
        &["plan", "edit"],
        &["plan", "list", "bogus"],
        &["plan", "show", "a", "b"],
    ] {
        assert_usage_of(&folder.path, args, "plan");
    }
}

#[test]
fn test_WB_CMD_75_start_with_no_role_prints_its_usage_alone() {
    let folder = set_up();
    assert_usage_of(&folder.path, &["start"], "start");
}

#[test]
fn test_WB_CMD_75_a_command_with_a_word_missing_prints_its_usage_alone() {
    let folder = set_up();
    for command in ["rm", "accept", "view", "log", "checkout", "prompt", "compare"] {
        assert_usage_of(&folder.path, &[command], command);
    }
}

#[test]
fn test_WB_CMD_75_a_command_with_a_word_too_many_prints_its_usage_alone() {
    let folder = set_up();
    for command in ["check", "doctor", "upgrade", "revision"] {
        assert_usage_of(&folder.path, &[command, "one", "two", "three"], command);
    }
}

// WB-CMD-76: `wb help` and `wb help <command>` print as before.

#[test]
fn test_WB_CMD_76_help_prints_the_groups_as_before() {
    let folder = folder();
    let run_help = run(&folder.path, &["help"]);
    assert_eq!(text(&run_help.stdout), layout::help());
    assert_eq!(text(&run(&folder.path, &["--help"]).stdout), layout::help());
    assert_eq!(text(&run_help.stderr), "");
    assert!(layout::help().starts_with("usage: wb <command> [<args>]\n\nset up\n  init "));
}

#[test]
fn test_WB_CMD_76_help_of_a_command_prints_its_usage_and_paragraph_as_before() {
    let folder = folder();
    for command in COMMANDS {
        let run_help = run(&folder.path, &["help", command]);
        assert_eq!(code(&run_help), Some(0), "{}", command);
        assert_eq!(
            text(&run_help.stdout),
            layout::help_of(command, USAGE).unwrap(),
            "{}",
            command
        );
        assert_eq!(text(&run_help.stderr), "", "{}", command);
    }
    let status = text(&run(&folder.path, &["help", "status"]).stdout);
    assert!(
        status.starts_with("usage:\n  wb status [<plan>] [--stage <word>]\n"),
        "{}",
        status
    );
}
