//! `wb doctor` (#178): what this machine needs to run Watchbill for this repository, one line to a check, before a
//! session fails on it. It reads only and asks nothing of the network.
//!
//! The command is run in the test process through `watchbill::doctor`, with the machine it looks at given by the
//! test: the path of the organisation's file, bubblewrap, the home folder, `PATH` and the folder that stands in for
//! `/proc/net`. Each check has a stand-in for what it looks at.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Output;

use watchbill::doctor::Host;

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The organisation's file: `stand-in` is the default runner, starts `session` of `PATH`, and binds the folder of the
/// tools and the person's `~/.claude`.
const ORG: &str = "levels: [public, internal]
default: stand-in
runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
    start: ['session', '{model}', '{effort}', '{prompt}']
    unattended: ['session', '{model}', '{effort}', '{prompt}']
    reach: []
    binds: ['{tools}', '~/.claude']
";

/// A repository with a folder `tests` committed, set up by `wb init --yes` with its patterns committed, the folder of
/// the stand-in tools that is `PATH`, the organisation's file, a home folder with `~/.claude`, a bubblewrap that
/// works, and a folder that stands in for `/proc/net` with no listening socket.
struct Bench {
    repo: Folder,
    tools: Folder,
    org: Folder,
    home: Folder,
    net: Folder,
}

fn bench() -> Bench {
    bench_of(true)
}

/// The bench, with a folder `tests` committed before `wb init` where `tests` is true, and with none where it is false.
fn bench_of(tests: bool) -> Bench {
    let repo = repository(None);
    let tools = folder_named("tools");
    let org = folder_named("org");
    let home = folder_named("home");
    let net = folder_named("net");
    for tool in ["git", "gh", "jq", "session"] {
        script(&tools.path.join(tool), "exit 0\n");
    }
    script(&tools.path.join("bwrap"), "exit 0\n");
    fs::create_dir_all(home.path.join(".claude")).unwrap();
    fs::write(net.path.join("tcp"), HEADER).unwrap();
    fs::write(net.path.join("tcp6"), HEADER).unwrap();
    fs::write(
        org.path.join("organisation.yml"),
        ORG.replace("{tools}", tools.path.to_str().unwrap()),
    )
    .unwrap();
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    if tests {
        put(&repo.path, "tests/test_brake.c", "int main(void) { return 0; }\n");
        git(&repo.path, &["add", "tests"]);
        git(&repo.path, &["commit", "-q", "-m", "tests"]);
    }
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    commit_config(&repo.path);
    Bench {
        repo,
        tools,
        org,
        home,
        net,
    }
}

impl Bench {
    fn organisation(&self) -> PathBuf {
        self.org.path.join("organisation.yml")
    }

    fn bwrap(&self) -> PathBuf {
        self.tools.path.join("bwrap")
    }

    /// Adds lines to `watchbill.yml` and commits it.
    fn add(&self, lines: &str) {
        let mut yml = read(&config(&self.repo.path));
        yml.push_str(lines);
        fs::write(config(&self.repo.path), yml).unwrap();
        commit_config(&self.repo.path);
    }

    /// `wb doctor` with the given words, on this machine.
    fn doctor_with(&self, args: &[&str], path: &Path, organisation: &Path, sandbox: &Path) -> Output {
        let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let host = Host {
            organisation,
            sandbox,
            home: Some(&self.home.path),
            path: Some(path.as_os_str()),
            net: &self.net.path,
        };
        let status = watchbill::doctor(&args, &self.repo.path, &host, &mut out, &mut err);
        Output {
            status: std::process::ExitStatus::from_raw(status << 8),
            stdout: out,
            stderr: err,
        }
    }

    /// `wb doctor -v`: the ok lines too (#398).
    fn doctor(&self) -> Output {
        self.doctor_with(&["-v"], &self.tools.path, &self.organisation(), &self.bwrap())
    }

    /// `wb doctor` with no word: no ok line (#398).
    fn doctor_plain(&self) -> Output {
        self.doctor_with(&[], &self.tools.path, &self.organisation(), &self.bwrap())
    }
}

/// The first line of `/proc/net/tcp`.
const HEADER: &str =
    "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";

/// A line of `/proc/net/tcp` for a socket in `state` at `address` (as the kernel writes it).
fn socket(address: &str, state: &str) -> String {
    format!("   0: {} 00000000:0000 {} 00000000:00000000 00:00000000 00000000  1000        0 12345 1 0000000000000000 100 0 0 10 0\n", address, state)
}

/// The lines of the output that say the check `name`.
fn lines_of(run: &Output, name: &str) -> Vec<String> {
    let marker = format!(": {}: ", name);
    text(&run.stdout)
        .lines()
        .filter(|line| line.contains(&marker))
        .map(str::to_string)
        .collect()
}

/// The one line of the check `name`.
fn line_of(run: &Output, name: &str) -> String {
    let found = lines_of(run, name);
    assert_eq!(found.len(), 1, "{}: {:?}\n{}", name, found, text(&run.stdout));
    found[0].clone()
}

fn status_of(line: &str) -> &str {
    line.split(':').next().unwrap()
}

fn all_hold(run: &Output) {
    let out = text(&run.stdout);
    assert_eq!(code(run), Some(0), "{}\n{}", out, text(&run.stderr));
    assert!(
        out.lines()
            .all(|line| line.starts_with("ok: ") || line.starts_with("warning: ")),
        "{}",
        out
    );
}

#[test]
fn test_WB_CMD_51_q_leaves_out_the_ok_lines_and_keeps_a_warning_and_a_fault() {
    let bench = bench();
    bench.add("issue_comments: 'nowhere-wb-tool x'\n");

    let run = bench.doctor_with(&["-v", "-q"], &bench.tools.path, &bench.organisation(), &bench.bwrap());
    let long = bench.doctor_with(
        &["-v", "--quiet"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.bwrap(),
    );
    let twice = bench.doctor_with(
        &["-q", "--quiet"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.bwrap(),
    );

    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}", out);
    assert!(
        out.lines().all(|line| !line.starts_with("ok: ")) && out.contains("fault: tools: nowhere-wb-tool"),
        "{}",
        out
    );
    assert_eq!(text(&long.stdout), out);
    assert_eq!(code(&twice), Some(2), "{}", text(&twice.stderr));
    assert!(
        text(&twice.stderr).contains("'-q' and '--quiet' are both given"),
        "{}",
        text(&twice.stderr)
    );
}

#[test]
fn test_WB_CMD_51_it_ends_with_0_when_all_holds_and_says_one_line_to_a_check() {
    let bench = bench();

    let run = bench.doctor();

    all_hold(&run);
    let out = text(&run.stdout);
    for name in [
        "bubblewrap",
        "user namespaces",
        "git",
        "organisation",
        "default runner",
        "binds",
        "hooks",
        "needs",
        "ports",
    ] {
        assert!(!lines_of(&run, name).is_empty(), "{}: {}", name, out);
    }
    assert_eq!(text(&run.stderr), "");
}

#[test]
fn test_WB_CMD_51_it_ends_with_1_when_a_check_is_a_fault_and_goes_on_to_the_others() {
    let bench = bench();
    fs::remove_file(bench.organisation()).unwrap();

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    assert_eq!(status_of(&line_of(&run, "organisation")), "fault");
    assert_eq!(status_of(&line_of(&run, "git")), "ok");
    assert_eq!(status_of(&line_of(&run, "needs")), "ok");
}

#[test]
fn test_WB_CMD_51_a_warning_is_not_a_fault() {
    let bench = bench();
    // The runner names this port in `reach`, so the port is a warning.
    bench.reach("[model.example.org:8080]");
    fs::write(
        bench.net.path.join("tcp"),
        format!("{}{}", HEADER, socket("0100007F:1F90", "0A")),
    )
    .unwrap();

    let run = bench.doctor();

    all_hold(&run);
    assert!(text(&run.stdout).lines().any(|line| line.starts_with("warning: ")));
}

#[test]
fn test_WB_CMD_51_a_word_is_used_wrongly_and_ends_with_2() {
    let bench = bench();

    for args in [&["now"][..], &["--force"][..], &["-x"][..]] {
        let run = bench.doctor_with(args, &bench.tools.path, &bench.organisation(), &bench.bwrap());

        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        assert!(text(&run.stderr).starts_with("wb doctor: "), "{}", text(&run.stderr));
    }
}

#[test]
fn test_WB_CMD_51_outside_a_repository_and_where_not_set_up_it_ends_with_2() {
    let folder = folder();
    let run = wb(&folder.path, &["doctor"], "");
    assert_eq!(code(&run), Some(2), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("not in a git repository"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(text(&run.stdout), "");

    let repo = repository(None);
    let run = wb(&repo.path, &["doctor"], "");
    assert_eq!(code(&run), Some(2), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("not set up"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_CMD_51_the_program_runs_the_command() {
    // The program has no organisation's file here: it is a fault, and the fixed path is not changed by the test.
    let bench = bench();

    let run = wb(&bench.repo.path, &["doctor", "-v"], "");

    assert!(matches!(code(&run), Some(0) | Some(1)), "{}", text(&run.stderr));
    assert!(
        text(&run.stdout).lines().any(|line| line.contains(": bubblewrap: ")),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_CMD_52_bubblewrap_that_is_not_there_is_a_fault_that_names_the_package() {
    let bench = bench();

    let run = bench.doctor_with(
        &[],
        &bench.tools.path,
        &bench.organisation(),
        &bench.tools.path.join("no-bwrap"),
    );

    assert_eq!(code(&run), Some(1));
    let line = line_of(&run, "bubblewrap");
    assert!(
        line.starts_with("fault: ") && line.contains("bubblewrap") && line.contains("Install"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CMD_52_user_namespaces_that_are_off_are_a_fault_with_what_bubblewrap_said() {
    let bench = bench();
    script(
        &bench.tools.path.join("bwrap-off"),
        "echo 'bwrap: No permissions to create new namespace' >&2\nexit 1\n",
    );

    let run = bench.doctor_with(
        &["-v"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.tools.path.join("bwrap-off"),
    );

    assert_eq!(code(&run), Some(1));
    assert_eq!(status_of(&line_of(&run, "bubblewrap")), "ok");
    let line = line_of(&run, "user namespaces");
    assert!(
        line.starts_with("fault: ") && line.contains("No permissions to create new namespace"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CMD_52_bubblewrap_that_works_is_two_ok_lines() {
    let bench = bench();

    let run = bench.doctor();

    assert_eq!(status_of(&line_of(&run, "bubblewrap")), "ok");
    assert_eq!(status_of(&line_of(&run, "user namespaces")), "ok");
}

#[test]
fn test_WB_CMD_53_git_off_the_path_is_a_fault() {
    let bench = bench();
    fs::remove_file(bench.tools.path.join("git")).unwrap();

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1));
    let line = line_of(&run, "git");
    assert!(line.starts_with("fault: ") && line.contains("PATH"), "{}", line);
}

#[test]
fn test_WB_CMD_53_a_tool_a_pattern_calls_that_is_not_on_the_path_is_a_fault_naming_the_keys() {
    let bench = bench();
    bench.add("issue_comment: 'gh issue comment {issue} --body-file -'\nissue_comments: 'gh api x | jq -r .a'\nchange_comment: 'nowhere-wb-tool {change}'\nchange_text: 'nowhere-wb-tool {change} | jq .b'\n");

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let lines = lines_of(&run, "tools");
    let gh = lines
        .iter()
        .find(|line| line.contains(": gh "))
        .unwrap_or_else(|| panic!("{:?}", lines));
    assert!(
        gh.starts_with("ok: ") && gh.contains("issue_comment") && gh.contains("issue_comments"),
        "{}",
        gh
    );
    let jq = lines
        .iter()
        .find(|line| line.contains(": jq "))
        .unwrap_or_else(|| panic!("{:?}", lines));
    assert!(
        jq.starts_with("ok: ") && jq.contains("issue_comments") && jq.contains("change_text"),
        "{}",
        jq
    );
    let lost: Vec<&String> = lines.iter().filter(|line| line.contains("nowhere-wb-tool")).collect();
    assert_eq!(lost.len(), 1, "{:?}", lines);
    assert!(
        lost[0].starts_with("fault: ") && lost[0].contains("change_comment") && lost[0].contains("change_text"),
        "{}",
        lost[0]
    );
}

#[test]
fn test_WB_CMD_53_the_tools_of_issues_comments_and_changes_of_branches_are_looked_at() {
    let bench = bench();
    bench.add("issues_comments: 'nowhere-wb-many issues'\nchanges_of_branches: 'nowhere-wb-many changes'\n");

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let lines = lines_of(&run, "tools");
    let lost: Vec<&String> = lines.iter().filter(|line| line.contains("nowhere-wb-many")).collect();
    assert_eq!(lost.len(), 1, "{:?}", lines);
    assert!(
        lost[0].starts_with("fault: ")
            && lost[0].contains("issues_comments")
            && lost[0].contains("changes_of_branches"),
        "{}",
        lost[0]
    );
}

#[test]
fn test_WB_CMD_53_what_is_in_quotes_or_cannot_be_told_is_not_taken_for_a_tool() {
    let bench = bench();
    bench.add("issue_comments: 'gh api x --jq ''.[].body | split(\"a\") | nowhere-in-quotes'''\nchange_comment: '$TOOL {change}'\nissue_comment: 'gh issue comment {issue} --body \"$(nowhere-in-substitution)\"'\n");

    let run = bench.doctor();

    all_hold(&run);
    let said = lines_of(&run, "tools").join("\n");
    assert!(
        !said.contains("nowhere") && !said.contains("split") && !said.contains("$TOOL"),
        "{}",
        said
    );
}

#[test]
fn test_WB_CMD_53_an_option_after_command_and_a_loop_variable_are_not_taken_for_a_tool() {
    let bench = bench();
    bench.add("issue_comments: 'command -v jq >/dev/null; time -p gh; for f in a b; do cat $f; done; select s in a; do gh; done; case $x in a|nowhere-pat) gh;; esac'\n");

    let run = bench.doctor();

    let said = lines_of(&run, "tools").join("\n");
    for word in [": -v", ": -p", ": f ", ": s ", ": in ", ": nowhere-pat"] {
        assert!(!said.contains(word), "{} in {}", word, said);
    }
}

#[test]
fn test_WB_CMD_53_no_pattern_is_an_ok_line() {
    let bench = bench();

    let run = bench.doctor();

    let line = line_of(&run, "tools");
    assert!(line.starts_with("ok: ") && line.contains("no pattern"), "{}", line);
}

#[test]
fn test_WB_CMD_54_no_organisation_file_is_a_fault_and_a_file_that_does_not_read_is_a_fault() {
    let bench = bench();
    fs::remove_file(bench.organisation()).unwrap();
    let run = bench.doctor();
    assert_eq!(code(&run), Some(1));
    let line = line_of(&run, "organisation");
    assert!(
        line.starts_with("fault: ") && line.contains("organisation.yml"),
        "{}",
        line
    );

    fs::write(bench.organisation(), "levels: [public]\nrunners: nonsense\n").unwrap();
    let run = bench.doctor();
    assert_eq!(code(&run), Some(1));
    let line = line_of(&run, "organisation");
    assert!(line.starts_with("fault: ") && line.contains("runners"), "{}", line);
}

#[test]
fn test_WB_CMD_54_a_file_without_a_default_runner_is_a_warning_and_the_runner_checks_are_not_made() {
    let bench = bench();
    let org = read(&bench.organisation()).replace("default: stand-in\n", "");
    fs::write(bench.organisation(), org).unwrap();

    let run = bench.doctor();

    all_hold(&run);
    let line = line_of(&run, "default runner");
    assert!(
        line.starts_with("warning: ") && line.contains("--runner") && line.contains("not looked at"),
        "{}",
        line
    );
    for name in ["binds", "hooks"] {
        assert!(
            lines_of(&run, name).iter().all(|line| line.contains("not looked at")),
            "{}: {:?}",
            name,
            lines_of(&run, name)
        );
    }
}

#[test]
fn test_WB_CMD_54_a_runner_with_no_start_is_a_warning() {
    let bench = bench();
    let org = read(&bench.organisation()).replace("    start: ['session', '{model}', '{effort}', '{prompt}']\n", "");
    fs::write(bench.organisation(), org).unwrap();

    let run = bench.doctor();

    all_hold(&run);
    let line = line_of(&run, "default runner");
    assert!(line.starts_with("warning: ") && line.contains("no `start`"), "{}", line);
}

#[test]
fn test_WB_CMD_54_a_start_program_that_is_not_on_the_path_is_a_fault() {
    let bench = bench();
    fs::remove_file(bench.tools.path.join("session")).unwrap();

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1));
    let line = line_of(&run, "default runner");
    assert!(
        line.starts_with("fault: ") && line.contains("session") && line.contains("PATH"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CMD_54_a_start_program_outside_what_the_sandbox_holds_is_a_fault() {
    let bench = bench();
    let outside = folder_named("outside");
    script(&outside.path.join("session"), "exit 0\n");
    let org = read(&bench.organisation()).replace("'session'", &format!("'{}/session'", outside.path.display()));
    fs::write(bench.organisation(), org).unwrap();

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1));
    let line = line_of(&run, "default runner");
    assert!(
        line.starts_with("fault: ") && line.contains("outside what the sandbox holds"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CMD_54_a_good_default_runner_is_ok_and_names_the_runner() {
    let bench = bench();

    let run = bench.doctor();

    let line = line_of(&run, "default runner");
    assert!(
        line.starts_with("ok: ") && line.contains("stand-in") && line.contains("session"),
        "{}",
        line
    );
    assert_eq!(status_of(&line_of(&run, "organisation")), "ok");
}

#[test]
fn test_WB_CMD_55_a_bind_that_is_not_there_is_a_fault_naming_it() {
    let bench = bench();
    fs::remove_dir(bench.home.path.join(".claude")).unwrap();

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1));
    let line = lines_of(&run, "binds")
        .into_iter()
        .find(|line| line.starts_with("fault: "))
        .unwrap();
    assert!(
        line.contains(&bench.home.path.join(".claude").display().to_string()) && line.contains("not there"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CMD_55_a_bind_that_holds_a_login_of_the_code_host_is_a_fault() {
    let bench = bench();
    fs::create_dir_all(bench.home.path.join(".config/gh")).unwrap();
    let org = read(&bench.organisation()).replace("'~/.claude'", "'~/.claude', '~/.config/gh'");
    fs::write(bench.organisation(), org).unwrap();

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1));
    let line = lines_of(&run, "binds")
        .into_iter()
        .find(|line| line.starts_with("fault: "))
        .unwrap();
    assert!(line.contains(".config/gh") && line.contains("login"), "{}", line);
}

#[test]
fn test_WB_CMD_55_binds_that_are_there_are_ok() {
    let bench = bench();

    let run = bench.doctor();

    let lines = lines_of(&run, "binds");
    assert!(
        !lines.is_empty() && lines.iter().all(|line| line.starts_with("ok: ")),
        "{:?}",
        lines
    );
}

/// The person's settings of the runner, `~/.claude/settings.json`, with a hook of `command`; the runner's program
/// is made `claude`, for `wb` reads the settings of that runner alone.
fn with_hook(bench: &Bench, command: &str) {
    script(&bench.tools.path.join("claude"), "exit 0\n");
    let org = read(&bench.organisation()).replace("'session'", "'claude'");
    fs::write(bench.organisation(), org).unwrap();
    let json = format!(
        "{{\"hooks\": {{\"Stop\": [{{\"hooks\": [{{\"type\": \"command\", \"command\": \"{}\"}}]}}]}}}}",
        command
    );
    fs::write(bench.home.path.join(".claude/settings.json"), json).unwrap();
}

#[test]
fn test_WB_CMD_56_a_backslash_in_a_hook_command_is_shown_escaped_once() {
    let bench = bench();
    with_hook(&bench, "/nowhere/b\\\\c hook");

    let run = bench.doctor();

    let line = lines_of(&run, "hooks")
        .into_iter()
        .find(|line| line.starts_with("fault: "))
        .unwrap_or_else(|| panic!("{}", text(&run.stdout)));
    assert!(line.contains("b\\\\c") && !line.contains("\\\\\\"), "{}", line);
}

#[test]
fn test_WB_CMD_56_a_hook_whose_program_the_sandbox_does_not_hold_is_a_fault_naming_it() {
    let bench = bench();
    with_hook(&bench, "/nonexistent-wb-test/recorder hook");

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let line = lines_of(&run, "hooks")
        .into_iter()
        .find(|line| line.starts_with("fault: "))
        .unwrap_or_else(|| panic!("{}", text(&run.stdout)));
    assert!(
        line.contains("/nonexistent-wb-test/recorder hook")
            && line.contains("Stop")
            && line.contains("will fail in the view"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CMD_56_a_hook_whose_program_the_sandbox_holds_is_ok() {
    let bench = bench();
    with_hook(&bench, &format!("{}/claude --hook", bench.tools.path.display()));

    let run = bench.doctor();

    all_hold(&run);
    let line = line_of(&run, "hooks");
    assert!(line.starts_with("ok: "), "{}", line);
}

#[test]
fn test_WB_CMD_57_the_needs_command_is_run_once_and_a_good_one_is_ok() {
    let bench = bench();
    let log = bench.tools.path.join("needs.log");
    script(
        &bench.tools.path.join("needs.sh"),
        &format!("echo \"$1\" >> {}\nexit 0\n", log.display()),
    );
    bench.add(&format!("needs: '{}/needs.sh {{file}}'\n", bench.tools.path.display()));

    let run = bench.doctor();

    all_hold(&run);
    assert!(line_of(&run, "needs").starts_with("ok: "));
    assert_eq!(read(&log).lines().count(), 1, "{}", read(&log));
}

#[test]
fn test_WB_CMD_57_a_needs_command_that_ends_with_anything_but_0_is_a_warning() {
    let bench = bench();
    script(&bench.tools.path.join("needs.sh"), "exit 3\n");
    bench.add(&format!("needs: '{}/needs.sh {{file}}'\n", bench.tools.path.display()));

    let run = bench.doctor();

    assert_eq!(code(&run), Some(0), "{}", text(&run.stdout));
    let line = line_of(&run, "needs");
    assert!(
        line.starts_with("warning: ") && line.contains("ended with 3"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CMD_57_no_needs_is_an_ok_line_and_nothing_is_run() {
    let bench = bench();

    let run = bench.doctor();

    let line = line_of(&run, "needs");
    assert!(line.starts_with("ok: ") && line.contains("no `needs`"), "{}", line);
}

#[test]
fn test_WB_CMD_58_each_listening_port_is_named_and_one_that_reach_does_not_name_is_not_reached() {
    let bench = bench();
    let tcp = format!(
        "{}{}{}{}",
        HEADER,
        socket("0100007F:1F90", "0A"),
        socket("00000000:0016", "0A"),
        socket("0100007F:C350", "01")
    );
    let tcp6 = format!(
        "{}{}{}",
        HEADER,
        socket("00000000000000000000000001000000:0050", "0A"),
        socket("00000000000000000000000000000000:0277", "0A")
    );
    fs::write(bench.net.path.join("tcp"), tcp).unwrap();
    fs::write(bench.net.path.join("tcp6"), tcp6).unwrap();

    let run = bench.doctor();

    all_hold(&run);
    let lines = lines_of(&run, "ports");
    assert_eq!(lines.len(), 4, "{:?}", lines);
    // The runner has no `reach` (#195): a session in a view reaches none of them.
    assert!(lines.iter().all(|line| line.starts_with("ok: ")), "{:?}", lines);
    let find = |address: &str| {
        lines
            .iter()
            .find(|line| line.contains(&format!(": ports: {} ", address)))
            .unwrap_or_else(|| panic!("{}: {:?}", address, lines))
            .clone()
    };
    assert!(find("127.0.0.1:8080").contains("loopback"));
    assert!(find("0.0.0.0:22").contains("every address"));
    assert!(find("[::1]:80").contains("loopback"));
    assert!(find("[::]:631").contains("every address"));
    for line in &lines {
        assert!(
            line.contains("a session in a view does not reach it") && line.contains("a network of its own"),
            "{}",
            line
        );
    }
    // A socket that is not listening (state 01) is none.
    assert!(!lines.iter().any(|line| line.contains(":50000")), "{:?}", lines);
}

#[test]
fn test_WB_CMD_58_no_listening_port_is_an_ok_line() {
    let bench = bench();

    let run = bench.doctor();

    let line = line_of(&run, "ports");
    assert!(line.starts_with("ok: ") && line.contains("no port"), "{}", line);
}

#[test]
fn test_WB_CMD_58_a_port_that_listens_twice_is_named_once_and_twenty_are_named_at_most() {
    let bench = bench();
    let mut tcp = String::from(HEADER);
    tcp.push_str(&socket("0100007F:03E8", "0A"));
    tcp.push_str(&socket("0100007F:03E8", "0A"));
    for port in 1..=25 {
        tcp.push_str(&socket(&format!("0100007F:{:04X}", 2000 + port), "0A"));
    }
    fs::write(bench.net.path.join("tcp"), tcp).unwrap();

    let run = bench.doctor();

    all_hold(&run);
    let lines = lines_of(&run, "ports");
    assert_eq!(
        lines.iter().filter(|line| line.contains("127.0.0.1:1000")).count(),
        1,
        "{:?}",
        lines
    );
    assert_eq!(
        lines.iter().filter(|line| line.contains(" listens ")).count(),
        20,
        "{:?}",
        lines
    );
    assert!(
        lines.iter().any(|line| line.contains("and 6 more ports")),
        "{:?}",
        lines
    );
}

#[test]
fn test_WB_CMD_58_a_listing_over_the_cap_is_read_no_further_and_says_so() {
    let bench = bench();
    let mut tcp = String::from(HEADER);
    tcp.push_str(&socket("0100007F:1F90", "0A"));
    let filler = socket("0100007F:C350", "01");
    while tcp.len() < 1024 * 1024 + 1 {
        tcp.push_str(&filler);
    }
    fs::write(bench.net.path.join("tcp"), tcp).unwrap();

    let run = bench.doctor();

    all_hold(&run);
    let lines = lines_of(&run, "ports");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("warning: ") && line.contains("tcp") && line.contains("over 1 MiB")),
        "{:?}",
        lines
    );
}

#[test]
fn test_WB_CMD_58_a_listing_that_is_not_there_is_said_as_a_warning() {
    let bench = bench();
    fs::remove_file(bench.net.path.join("tcp6")).unwrap();

    let run = bench.doctor();

    all_hold(&run);
    assert!(lines_of(&run, "ports")
        .iter()
        .any(|line| line.starts_with("warning: ") && line.contains("tcp6") && line.contains("not read")));
}

/// Every plain file under a folder, with its bytes, sorted by path.
fn snapshot(folder: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, at: &Path, found: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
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

#[test]
fn test_WB_CMD_59_it_writes_nothing() {
    let bench = bench();
    let before = (
        snapshot(&bench.repo.path),
        snapshot(&bench.home.path),
        snapshot(&bench.org.path),
        snapshot(&bench.net.path),
    );

    let run = bench.doctor();

    assert!(matches!(code(&run), Some(0) | Some(1)));
    let after = (
        snapshot(&bench.repo.path),
        snapshot(&bench.home.path),
        snapshot(&bench.org.path),
        snapshot(&bench.net.path),
    );
    assert!(before == after, "doctor wrote a file");
}

#[test]
fn test_WB_CMD_59_it_runs_no_pattern_but_needs_and_reads_the_file_as_head_has_it() {
    let bench = bench();
    let log = bench.tools.path.join("calls.log");
    script(
        &bench.tools.path.join("post.sh"),
        &format!("echo post >> {}\nexit 0\n", log.display()),
    );
    bench.add(&format!(
        "issue_comment: '{}/post.sh {{issue}}'\n",
        bench.tools.path.display()
    ));
    // A pattern changed in the working tree alone is not run, and not looked at.
    let mut yml = read(&config(&bench.repo.path));
    yml.push_str("needs: 'nowhere-wb-tool {file}'\n");
    fs::write(config(&bench.repo.path), yml).unwrap();

    let run = bench.doctor();

    assert!(!log.exists(), "a pattern was run");
    assert!(!text(&run.stdout).contains("nowhere-wb-tool"), "{}", text(&run.stdout));
    assert!(text(&run.stderr).contains("differs from HEAD"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_CMD_59_it_asks_nothing_of_the_network() {
    let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/doctor.rs")).unwrap();

    for word in [
        "TcpStream",
        "TcpListener",
        "UdpSocket",
        "ToSocketAddrs",
        "Command::new",
        "std::process",
        "\"curl\"",
        "\"gh\"",
        "\"glab\"",
        "\"ssh\"",
    ] {
        assert!(!source.contains(word), "src/doctor.rs names {}", word);
    }
}

#[test]
fn test_WB_CMD_60_the_usage_and_the_help_name_the_command_and_it_takes_q() {
    let folder = folder();

    let run = wb(&folder.path, &["help", "doctor"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    assert!(
        out.starts_with("usage:\n  wb doctor [-v | --verbose] [--color[=<when>]] [-q | --quiet]\n"),
        "{}",
        out
    );
    assert!(out.contains("ports"), "{}", out);
    let help = text(&wb(&folder.path, &["help"], "").stdout);
    assert!(
        help.contains("doctor    say what on this machine Watchbill needs\n"),
        "{}",
        help
    );
    assert!(!help.contains("doctor (planned"), "{}", help);
    let usage = text(&wb(&folder.path, &["doctor", "--bogus"], "").stderr);
    assert!(
        usage
            .lines()
            .any(|line| line == "  wb doctor [-v | --verbose] [--color[=<when>]] [-q | --quiet]"),
        "{}",
        usage
    );
}

#[test]
fn test_WB_CMD_60_the_page_the_completion_the_readme_and_the_words_name_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = fs::read_to_string(root.join("packaging/man/wb-doctor.1")).unwrap();
    assert!(page.contains("wb\\-doctor") && page.contains("EXIT STATUS"), "{}", page);
    let wb_1 = fs::read_to_string(root.join("packaging/man/wb.1")).unwrap();
    assert!(wb_1.contains(".BR wb\\-doctor (1)"), "{}", wb_1);
    let spec = fs::read_to_string(root.join("packaging/watchbill.spec")).unwrap();
    assert!(
        spec.contains("packaging/man/wb-doctor.1"),
        "the spec does not install the page"
    );
    let completion = fs::read_to_string(root.join("packaging/wb.bash")).unwrap();
    assert!(
        completion.contains("_wb_commands=\"init check doctor upgrade"),
        "{}",
        completion
    );
    let readme = manual();
    assert!(
        readme.contains("`wb doctor`") && !readme.contains("`doctor` (planned"),
        "README.md"
    );
    let words = fs::read_to_string(root.join("docs/words.md")).unwrap();
    assert!(!words.contains("`doctor` (planned"), "docs/words.md");
}

// ---- WB-VIEW-152: what `wb doctor` says of the network of a view ----

impl Bench {
    /// The default runner with `reach` as written.
    fn reach(&self, reach: &str) {
        let org = read(&self.organisation()).replace("    reach: []\n", &format!("    reach: {}\n", reach));
        fs::write(self.organisation(), org).unwrap();
    }
}

#[test]
fn test_WB_VIEW_152_the_sandbox_is_said_to_have_a_network_of_its_own() {
    let bench = bench();

    let run = bench.doctor();

    let line = line_of(&run, "user namespaces");
    assert!(
        line.starts_with("ok: ") && line.contains("a network of its own"),
        "{}",
        line
    );
}

#[test]
fn test_WB_VIEW_152_each_endpoint_is_said_and_one_on_this_machine_is_a_warning() {
    let bench = bench();
    bench.reach("[api.example.org:443, localhost:11434, '127.0.0.1:8080', '[::1]:8443']");

    let run = bench.doctor();

    all_hold(&run);
    let lines = lines_of(&run, "reach");
    assert_eq!(lines.len(), 4, "{:?}", lines);
    let find = |endpoint: &str| {
        lines
            .iter()
            .find(|line| line.contains(endpoint))
            .unwrap_or_else(|| panic!("{}: {:?}", endpoint, lines))
            .clone()
    };
    assert!(
        find("api.example.org:443").starts_with("ok: ") && find("api.example.org:443").contains("through wb's proxy"),
        "{:?}",
        lines
    );
    for endpoint in ["localhost:11434", "127.0.0.1:8080", "[::1]:8443"] {
        let line = find(endpoint);
        assert!(
            line.starts_with("warning: ")
                && line.contains("this machine")
                && line.contains("cannot tell")
                && line.contains("login"),
            "{}",
            line
        );
    }
}

#[test]
fn test_WB_VIEW_152_with_no_default_runner_reach_is_not_looked_at() {
    let bench = bench();
    let org = read(&bench.organisation()).replace("default: stand-in\n", "");
    fs::write(bench.organisation(), org).unwrap();

    let run = bench.doctor();

    let line = line_of(&run, "reach");
    assert!(
        line.starts_with("warning: ") && line.contains("not looked at"),
        "{}",
        line
    );
}

#[test]
fn test_WB_VIEW_152_a_port_whose_number_reach_names_is_a_warning_whatever_the_host() {
    let bench = bench();
    bench.reach("[model.example.org:8080]");
    let tcp = format!(
        "{}{}{}",
        HEADER,
        socket("0100007F:1F90", "0A"),
        socket("00000000:0016", "0A")
    );
    fs::write(bench.net.path.join("tcp"), tcp).unwrap();

    let run = bench.doctor();

    all_hold(&run);
    let lines = lines_of(&run, "ports");
    let reached = lines
        .iter()
        .find(|line| line.contains("127.0.0.1:8080"))
        .unwrap()
        .clone();
    assert!(
        reached.starts_with("warning: ")
            && reached.contains("model.example.org:8080")
            && reached.contains("cannot tell"),
        "{}",
        reached
    );
    let other = lines.iter().find(|line| line.contains("0.0.0.0:22")).unwrap().clone();
    assert!(
        other.starts_with("ok: ") && other.contains("does not reach it"),
        "{}",
        other
    );
}

#[test]
fn test_WB_VIEW_152_the_readme_says_what_the_network_of_a_view_holds() {
    let readme = manual();
    let start = readme
        .find("### What still leaks")
        .expect("the README has no section on what still leaks");
    let leaks = &readme[start..];
    let leaks = &leaks[..leaks[4..].find("\n#").map(|end| end + 4).unwrap_or(leaks.len())];
    assert!(!leaks.contains("The network is the machine's"), "{}", leaks);
    assert!(
        !readme.contains("until #195") && !readme.contains("#195, planned"),
        "the README still says #195 is to come"
    );
    let start = readme.find("## The view").unwrap();
    let view = &readme[start..start + readme[start..].find("### Seeing a view first").unwrap()];
    for words in [
        "`reach`",
        "--unshare-net",
        "CONNECT",
        "HTTPS_PROXY",
        "refused",
        "no network",
    ] {
        assert!(view.contains(words), "the view's section does not say {:?}", words);
    }
    let start = readme.find("## Checking the machine").unwrap();
    let doctor = &readme[start..start + readme[start..].find("## Upgrading it").unwrap()];
    assert!(
        doctor.contains("**reach**"),
        "the section of wb doctor does not say reach"
    );
}

// ---- WB-VIEW-154 and 159: a plain endpoint (#336) ----

#[test]
fn test_WB_VIEW_154_a_plain_endpoint_off_this_machine_makes_the_organisation_s_file_a_fault() {
    for (bad, place) in [
        ("[api.example.org:443, 'http://model.example.org:11434']", "reach.1"),
        ("['http://192.168.1.20:11434']", "reach.0"),
        ("['http://127.0.0.2:11434']", "reach.0"),
    ] {
        let bench = bench();
        bench.reach(bad);

        let run = bench.doctor();

        assert_eq!(code(&run), Some(1), "{}: {}", bad, text(&run.stdout));
        let line = line_of(&run, "organisation");
        assert!(
            line.starts_with("fault: ")
                && line.contains(&format!("runners.stand-in.{}", place))
                && line.contains("http://"),
            "{}: {}",
            bad,
            line
        );
        assert!(
            line.contains("localhost") && line.contains("127.0.0.1") && line.contains("[::1]"),
            "{}: {}",
            bad,
            line
        );
    }
}

#[test]
fn test_WB_VIEW_159_a_plain_endpoint_is_a_warning_that_what_passes_to_it_is_not_encrypted() {
    let bench = bench();
    bench.reach("[api.example.org:443, 'http://localhost:11434', 'http://[::1]:8080', '127.0.0.1:8443']");

    let run = bench.doctor();

    all_hold(&run);
    let lines = lines_of(&run, "reach");
    assert_eq!(lines.len(), 4, "{:?}", lines);
    for endpoint in ["http://localhost:11434", "http://[::1]:8080"] {
        let line = lines
            .iter()
            .find(|line| line.contains(endpoint))
            .unwrap_or_else(|| panic!("{}: {:?}", endpoint, lines));
        assert!(
            line.starts_with("warning: ")
                && line.contains("not encrypted")
                && line.contains("this machine")
                && line.contains("cannot tell")
                && line.contains("login"),
            "{}",
            line
        );
    }
    // An endpoint by CONNECT is not said to be plain.
    for endpoint in ["api.example.org:443", "127.0.0.1:8443"] {
        let line = lines
            .iter()
            .find(|line| line.contains(endpoint))
            .unwrap_or_else(|| panic!("{}: {:?}", endpoint, lines));
        assert!(!line.contains("not encrypted") && !line.contains("http://"), "{}", line);
    }
}

// ---- WB-CMD-85 to 88: the colour of `wb doctor` (#354) ----

const GREEN: &str = "\x1b[32mok\x1b[m: ";
const YELLOW: &str = "\x1b[33mwarning\x1b[m: ";
const RED: &str = "\x1b[31mfault\x1b[m: ";

/// Without the colour codes that `wb doctor --color=always` writes.
fn plain_of(text: &str) -> String {
    text.replace("\x1b[32m", "")
        .replace("\x1b[33m", "")
        .replace("\x1b[31m", "")
        .replace("\x1b[m", "")
}

impl Bench {
    /// `wb doctor -v` with `--color` as given, with an ok line, a warning (a `reach` on this machine) and a fault (a
    /// tool that is not there).
    fn doctor_colour(&self, args: &[&str]) -> Output {
        self.add("issue_comments: 'nowhere-wb-tool x'\n");
        self.reach("[localhost:11434]");
        let mut all = vec!["-v"];
        all.extend_from_slice(args);
        self.doctor_with(&all, &self.tools.path, &self.organisation(), &self.bwrap())
    }
}

#[test]
fn test_WB_CMD_85_color_always_colours_the_first_word_of_each_line_as_git_colours_its_output() {
    let bench = bench();
    let run = bench.doctor_colour(&["--color=always"]);
    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}", out);
    let (mut ok, mut warning, mut fault) = (0, 0, 0);
    for line in out.lines() {
        if line.starts_with(GREEN) {
            ok += 1;
        } else if line.starts_with(YELLOW) {
            warning += 1;
        } else if line.starts_with(RED) {
            fault += 1;
        } else {
            panic!("a line with no coloured first word: {:?}", line);
        }
        // Only the first word: one colour and one end of it in the line.
        assert_eq!(line.matches('\x1b').count(), 2, "{:?}", line);
    }
    assert!(
        ok > 0 && warning > 0 && fault > 0,
        "{} {} {}\n{}",
        ok,
        warning,
        fault,
        out
    );
    // The rest of each line, and the words, are as without colour.
    let never = bench.doctor_with(
        &["-v", "--color=never"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.bwrap(),
    );
    assert_eq!(plain_of(&out), text(&never.stdout));
    // The closing line is red, and the status is as without colour.
    assert_eq!(code(&never), Some(1));
    let closing = text(&run.stderr);
    assert!(
        closing.contains("\x1b[31mwb doctor: 1 check is wrong, 1 warning.\x1b[m\n"),
        "{:?}",
        closing
    );
    assert_eq!(plain_of(&closing), text(&never.stderr));
}

#[test]
fn test_WB_CMD_85_color_alone_is_always_and_q_leaves_out_the_ok_lines_as_before() {
    let bench = bench();
    let always = bench.doctor_colour(&["--color=always"]);
    let alone = bench.doctor_with(
        &["-v", "--color"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.bwrap(),
    );
    assert_eq!(text(&alone.stdout), text(&always.stdout));
    let quiet = bench.doctor_with(
        &["-v", "--color=always", "-q"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.bwrap(),
    );
    let out = text(&quiet.stdout);
    assert!(
        !out.contains(GREEN) && out.contains(RED) && out.contains(YELLOW),
        "{}",
        out
    );
    assert_eq!(code(&quiet), Some(1));
}

#[test]
fn test_WB_CMD_85_a_line_whose_text_holds_an_escape_is_still_one_coloured_word_and_the_text_escaped() {
    let bench = bench();
    bench.add("issue_comments: 'nowhere-wb-tool \x1b[31m'\n");
    let run = bench.doctor_with(
        &["-v", "--color=always"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.bwrap(),
    );
    for line in text(&run.stdout).lines() {
        assert_eq!(line.matches('\x1b').count(), 2, "{:?}", line);
    }
}

#[test]
fn test_WB_CMD_86_never_and_a_pipe_print_the_plain_text() {
    let bench = bench();
    let never = bench.doctor_colour(&["--color=never"]);
    let out = text(&never.stdout);
    assert!(
        !out.contains('\x1b') && !text(&never.stderr).contains('\x1b'),
        "{:?}",
        out
    );
    assert!(
        out.lines()
            .all(|line| ["ok: ", "warning: ", "fault: "].iter().any(|w| line.starts_with(w))),
        "{}",
        out
    );
    // The program, with standard output a pipe: the same as `--color=never`, byte for byte.
    let piped = wb(&bench.repo.path, &["doctor"], "");
    let never = wb(&bench.repo.path, &["doctor", "--color=never"], "");
    assert_eq!(piped.stdout, never.stdout);
    assert_eq!(piped.stderr, never.stderr);
    assert!(!text(&piped.stdout).contains('\x1b') && !text(&piped.stderr).contains('\x1b'));
    let auto = wb(&bench.repo.path, &["doctor", "--color=auto"], "");
    assert_eq!(auto.stdout, never.stdout);
}

#[test]
fn test_WB_CMD_87_no_color_set_turns_auto_off_and_so_does_term_dumb_and_a_pipe() {
    use std::ffi::OsStr;
    let set = Some(OsStr::new("1"));
    let term = Some(OsStr::new("xterm"));
    // On a terminal, with the variables as they are.
    assert!(watchbill::color_is_on("auto", true, None, term));
    assert!(watchbill::color_is_on("auto", true, Some(OsStr::new("")), term));
    assert!(watchbill::color_is_on("auto", true, None, None));
    // NO_COLOR set, however short, turns auto off; TERM=dumb and a pipe do too.
    assert!(!watchbill::color_is_on("auto", true, set, term));
    assert!(!watchbill::color_is_on("auto", true, Some(OsStr::new("0")), term));
    assert!(!watchbill::color_is_on("auto", true, None, Some(OsStr::new("dumb"))));
    assert!(!watchbill::color_is_on("auto", false, None, term));
    // never is never; always is always, whatever the rest says.
    assert!(!watchbill::color_is_on("never", true, None, term));
    assert!(watchbill::color_is_on("always", false, set, Some(OsStr::new("dumb"))));
}

#[test]
fn test_WB_CMD_88_color_given_twice_or_with_a_value_not_known_ends_with_2() {
    let bench = bench();
    for args in [
        &["--color=never", "--color=always"][..],
        &["--color", "--color"][..],
        &["--color=sometimes"][..],
        &["--color="][..],
        &["--color=ALWAYS"][..],
    ] {
        let run = bench.doctor_with(args, &bench.tools.path, &bench.organisation(), &bench.bwrap());
        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        assert!(text(&run.stderr).starts_with("wb doctor: "), "{}", text(&run.stderr));
    }
    let run = bench.doctor_with(
        &["--color=sometimes"],
        &bench.tools.path,
        &bench.organisation(),
        &bench.bwrap(),
    );
    assert!(text(&run.stderr).contains("sometimes"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_CMD_85_the_usage_the_manual_the_completion_and_the_readme_name_the_flag() {
    let folder = folder();
    let usage = text(&wb(&folder.path, &["doctor", "--bogus"], "").stderr);
    assert!(
        usage
            .lines()
            .any(|line| line == "  wb doctor [-v | --verbose] [--color[=<when>]] [-q | --quiet]"),
        "{}",
        usage
    );
    let help = text(&wb(&folder.path, &["help", "doctor"], "").stdout);
    assert!(help.contains("--color"), "{}", help);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = fs::read_to_string(root.join("packaging/man/wb-doctor.1")).unwrap();
    assert!(page.contains("\\-\\-color"), "wb-doctor.1");
    let completion = fs::read_to_string(root.join("packaging/wb.bash")).unwrap();
    assert!(
        completion.contains("_wb_flags_doctor=\"--verbose --color --quiet\""),
        "wb.bash"
    );
    assert!(
        completion.contains("$command == status || $command == doctor"),
        "wb.bash"
    );
    let readme = manual();
    let section = readme.split("## Checking the machine").nth(1).unwrap_or("");
    assert!(section.contains("--color"), "README.md");
}

// ---- the colour as the process reads it: standard output and standard error each on their own (#354) ----

/// Runs `shell` in the bench's repository with a pseudo-terminal as its standard input, output and error (Python's
/// `pty`), with `TERM=xterm`, the variables given, and no `NO_COLOR` but what is given. Gives what was written to the
/// terminal. `HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` are the bench's home folder, and no ssh agent and no git
/// config of `/etc` is handed on, so no person's key, agent or config is read (#695).
fn on_a_terminal(bench: &Bench, shell: &str, vars: &[(&str, &str)]) -> String {
    const SCRIPT: &str = "import os, pty, select, signal, sys, time
pid, fd = pty.fork()
if pid == 0:
    os.chdir(sys.argv[1])
    os.execv('/bin/sh', ['sh', '-c', sys.argv[2]])
out = b''
deadline = time.time() + 60
while True:
    left = deadline - time.time()
    if left <= 0:
        os.kill(pid, signal.SIGKILL)
        sys.stderr.write('wb did not end in 60 seconds')
        sys.exit(1)
    if not select.select([fd], [], [], left)[0]:
        continue
    try:
        data = os.read(fd, 4096)
    except OSError:
        break
    if not data:
        break
    out += data
os.waitpid(pid, 0)
sys.stdout.buffer.write(out)
";
    let own = [
        "NO_COLOR",
        "TERM",
        "HOME",
        "XDG_CONFIG_HOME",
        "SSH_AUTH_SOCK",
        "SSH_AGENT_PID",
        "GNUPGHOME",
    ];
    let home = &bench.home.path;
    let run = std::process::Command::new("python3")
        .args(["-I", "-c", SCRIPT])
        .arg(&bench.repo.path)
        .arg(shell)
        .env_clear()
        .envs(env().into_iter().filter(|(name, _)| !own.contains(&name.as_str())))
        .env("TERM", "xterm")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GNUPGHOME", home.join(".gnupg"))
        .envs(vars.iter().copied())
        .output()
        .expect("python3 could not be started");
    assert!(run.status.success(), "{}", text(&run.stderr));
    text(&run.stdout)
}

/// Whether a pseudo-terminal can be had: `python3` starts and has `pty`. Where it does not, a test says so on standard
/// error and returns, as a test that needs a sandbox does where bubblewrap cannot make one: the build asks for no
/// python3.
fn terminal_is_there() -> bool {
    let works = std::process::Command::new("python3")
        .args(["-I", "-c", "import pty, select"])
        .output()
        .is_ok_and(|run| run.status.success());
    if !works {
        eprintln!("the test runs wb in a pseudo-terminal, and python3 cannot be started here: it is not run");
    }
    works
}

fn wb_path() -> String {
    format!("'{}'", env!("CARGO_BIN_EXE_wb"))
}

/// A bench for the tests that run `wb doctor` as a process on a terminal. That process reads the host's own
/// organisation and PATH, not the bench's, so a fault cannot come from them (#695). A pattern of
/// `watchbill.yml` calls a program by a path in the repository that is not there: a fault on any host.
fn terminal_bench() -> Bench {
    let bench = bench();
    bench.add("issue_comments: './nowhere-wb-tool x'\n");
    bench
}

/// The tests of colour on a terminal read the lines of a fault, so the `wb doctor` they run as a process must find
/// one on any host. That process reads the host's own organisation and PATH, not the bench's (#695): on a host
/// where every check holds, it writes nothing and ends with 0.
#[test]
fn the_terminal_tests_run_a_doctor_that_finds_a_fault_whatever_the_host_holds() {
    if !terminal_is_there() {
        return;
    }
    let bench = terminal_bench();
    let shell = format!("{} doctor --color=never 2>&1; echo \"status $?\"", wb_path());
    let seen = on_a_terminal(&bench, &shell, &[]);
    assert!(seen.contains("fault: ") && seen.contains("status 1"), "{:?}", seen);
}

#[test]
fn test_WB_CMD_87_the_program_reads_no_color_on_a_terminal_and_empty_is_not_set() {
    if !terminal_is_there() {
        return;
    }
    let bench = terminal_bench();
    let doctor = format!("{} doctor 2>&1", wb_path());
    let coloured = on_a_terminal(&bench, &doctor, &[]);
    assert!(coloured.contains("\x1b[3"), "{:?}", coloured);
    let plain = on_a_terminal(&bench, &doctor, &[("NO_COLOR", "1")]);
    assert!(!plain.contains('\x1b') && plain.contains("fault: "), "{:?}", plain);
    let empty = on_a_terminal(&bench, &doctor, &[("NO_COLOR", "")]);
    assert!(empty.contains("\x1b[3"), "{:?}", empty);
    let dumb = on_a_terminal(&bench, &doctor, &[("TERM", "dumb")]);
    assert!(!dumb.contains('\x1b') && dumb.contains("fault: "), "{:?}", dumb);
    // --color=always is on whatever NO_COLOR says.
    let always = format!("{} doctor --color=always 2>&1", wb_path());
    assert!(on_a_terminal(&bench, &always, &[("NO_COLOR", "1")]).contains("\x1b[3"));
}

#[test]
fn test_WB_CMD_87_the_program_reads_no_color_for_wb_status_too() {
    if !terminal_is_there() {
        return;
    }
    let bench = bench();
    // A plan in the flow: its branch holds a commit that the default branch does not.
    let back = text(
        &std::process::Command::new("git")
            .arg("-C")
            .arg(&bench.repo.path)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()
            .unwrap()
            .stdout,
    );
    git(&bench.repo.path, &["checkout", "-q", "-b", "plan-175-work"]);
    fs::write(bench.repo.path.join("work.txt"), "work\n").unwrap();
    git(&bench.repo.path, &["add", "work.txt"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "Work"]);
    git(&bench.repo.path, &["checkout", "-q", back.trim()]);
    let status = format!("{} status", wb_path());
    let coloured = on_a_terminal(&bench, &status, &[]);
    assert!(coloured.contains("\x1b["), "{:?}", coloured);
    let plain = on_a_terminal(&bench, &status, &[("NO_COLOR", "1")]);
    assert!(plain.contains("175") && !plain.contains('\x1b'), "{:?}", plain);
}

#[test]
fn test_WB_CMD_85_with_auto_each_stream_is_coloured_by_whether_it_is_a_terminal() {
    if !terminal_is_there() {
        return;
    }
    let bench = terminal_bench();
    let out = bench.repo.path.join("out.txt");
    let err = bench.repo.path.join("err.txt");
    // Standard error to a file: the closing line there is plain, and the lines on the terminal are coloured.
    let shell = format!("{} doctor 2>'{}'", wb_path(), err.display());
    let seen = on_a_terminal(&bench, &shell, &[]);
    assert!(seen.contains("\x1b[31mfault\x1b[m: "), "{:?}", seen);
    let closing = read(&err);
    assert!(
        closing.contains("wb doctor: ") && !closing.contains('\x1b'),
        "{:?}",
        closing
    );
    // Standard output to a file: the lines there are plain, and the closing line on the terminal is red.
    let shell = format!("{} doctor >'{}'", wb_path(), out.display());
    let seen = on_a_terminal(&bench, &shell, &[]);
    assert!(seen.contains("\x1b[31mwb doctor: "), "{:?}", seen);
    let plain = read(&out);
    assert!(!plain.contains('\x1b') && plain.contains("fault: "), "{:?}", plain);
    // --color=always colours both streams, and --color=never neither.
    let shell = format!(
        "{} doctor --color=always >'{}' 2>'{}'",
        wb_path(),
        out.display(),
        err.display()
    );
    on_a_terminal(&bench, &shell, &[]);
    assert!(read(&out).contains("\x1b[31mfault"), "{:?}", read(&out));
    assert!(read(&err).starts_with("\x1b[31mwb doctor: "), "{:?}", read(&err));
    let shell = format!("{} doctor --color=never", wb_path());
    let never = on_a_terminal(&bench, &shell, &[]);
    assert!(!never.contains('\x1b') && never.contains("fault: "), "{:?}", never);
}

// ---- WB-CMD-92 to 95: a runner with no `reach`, the warnings counted, the ok lines with -v (#398) ----

impl Bench {
    /// The default runner with no `reach` key at all: it is not set up for a view.
    fn no_reach(&self) {
        let org = read(&self.organisation()).replace("    reach: []\n", "");
        assert!(!org.contains("reach"), "{}", org);
        fs::write(self.organisation(), org).unwrap();
    }
}

#[test]
fn test_WB_CMD_92_a_runner_with_no_reach_is_a_fault_that_names_both_lines_to_add_and_ends_with_1() {
    let bench = bench();
    bench.no_reach();

    for run in [bench.doctor(), bench.doctor_plain()] {
        assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
        let line = line_of(&run, "reach");
        assert!(
            line.starts_with("fault: ")
                && line.contains("stand-in")
                && line.contains("reach: [<host>:<port>]")
                && line.contains("reach: []")
                && line.contains("no network"),
            "{}",
            line
        );
        assert!(
            text(&run.stderr).contains("wb doctor: 1 check is wrong."),
            "{}",
            text(&run.stderr)
        );
    }
}

#[test]
fn test_WB_CMD_93_a_runner_with_an_empty_reach_has_no_fault_and_no_warning_for_it() {
    let bench = bench();
    bench.reach("[]");

    let run = bench.doctor();

    assert_eq!(code(&run), Some(0), "{}\n{}", text(&run.stdout), text(&run.stderr));
    let lines = lines_of(&run, "reach");
    assert_eq!(lines.len(), 1, "{:?}", lines);
    assert!(
        lines[0].starts_with("ok: ") && lines[0].contains("no network"),
        "{:?}",
        lines
    );
    let plain = bench.doctor_plain();
    assert_eq!(code(&plain), Some(0));
    assert_eq!(text(&plain.stdout), "");
    assert_eq!(text(&plain.stderr), "");
}

#[test]
fn test_WB_CMD_94_the_summary_counts_the_faults_and_the_warnings_apart() {
    let bench = bench();
    bench.no_reach();
    // The listings of the sockets are not there: two warnings.
    fs::remove_file(bench.net.path.join("tcp")).unwrap();
    fs::remove_file(bench.net.path.join("tcp6")).unwrap();

    let run = bench.doctor_plain();

    assert_eq!(code(&run), Some(1));
    assert_eq!(
        text(&run.stderr),
        "wb doctor: 1 check is wrong, 2 warnings.\n",
        "{}",
        text(&run.stdout)
    );
    // One of each is said in the singular, and two faults in the plural.
    fs::write(bench.net.path.join("tcp"), HEADER).unwrap();
    let one = bench.doctor_plain();
    assert_eq!(text(&one.stderr), "wb doctor: 1 check is wrong, 1 warning.\n");
    bench.add("issue_comments: 'nowhere-wb-tool x'\n");
    let two = bench.doctor_plain();
    assert_eq!(text(&two.stderr), "wb doctor: 2 checks are wrong, 1 warning.\n");
}

#[test]
fn test_WB_CMD_94_warnings_alone_say_no_summary_and_a_fault_alone_is_as_before() {
    let bench = bench();
    fs::remove_file(bench.net.path.join("tcp")).unwrap();

    let warned = bench.doctor_plain();

    assert_eq!(code(&warned), Some(0));
    assert!(
        text(&warned.stdout).starts_with("warning: ports: "),
        "{}",
        text(&warned.stdout)
    );
    assert_eq!(text(&warned.stderr), "");
    fs::write(bench.net.path.join("tcp"), HEADER).unwrap();
    bench.add("issue_comments: 'nowhere-wb-tool x'\n");
    let wrong = bench.doctor_plain();
    assert_eq!(code(&wrong), Some(1));
    assert_eq!(text(&wrong.stderr), "wb doctor: 1 check is wrong.\n");
}

#[test]
fn test_WB_CMD_95_without_v_no_ok_line_is_printed_and_with_v_the_lines_of_before() {
    let bench = bench();
    bench.add("issue_comments: 'nowhere-wb-tool x'\n");
    fs::write(
        bench.net.path.join("tcp"),
        format!("{}{}", HEADER, socket("0100007F:1F90", "0A")),
    )
    .unwrap();

    let plain = bench.doctor_plain();
    let short = bench.doctor_with(&["-v"], &bench.tools.path, &bench.organisation(), &bench.bwrap());
    let long = bench.doctor_with(&["--verbose"], &bench.tools.path, &bench.organisation(), &bench.bwrap());

    let out = text(&plain.stdout);
    assert_eq!(code(&plain), Some(1), "{}", out);
    assert!(out.lines().all(|line| !line.starts_with("ok: ")), "{}", out);
    assert!(out.contains("fault: tools: nowhere-wb-tool"), "{}", out);
    let all = text(&short.stdout);
    assert_eq!(text(&long.stdout), all);
    assert!(all.contains("ok: bubblewrap: ") && all.contains("ok: git: "), "{}", all);
    // Each line of the plain output is there, in the same order, among those of -v.
    let kept: Vec<&str> = all.lines().filter(|line| !line.starts_with("ok: ")).collect();
    assert_eq!(kept, out.lines().collect::<Vec<_>>());
    // -q leaves out the ok lines with -v too.
    let quiet = bench.doctor_with(&["-v", "-q"], &bench.tools.path, &bench.organisation(), &bench.bwrap());
    assert_eq!(text(&quiet.stdout), out);
}

#[test]
fn test_WB_CMD_95_verbose_given_twice_is_used_wrongly() {
    let bench = bench();

    for args in [
        &["-v", "-v"][..],
        &["--verbose", "--verbose"][..],
        &["-v", "--verbose"][..],
    ] {
        let run = bench.doctor_with(args, &bench.tools.path, &bench.organisation(), &bench.bwrap());

        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        assert!(text(&run.stderr).starts_with("wb doctor: "), "{}", text(&run.stderr));
    }
}

#[test]
fn test_WB_CMD_95_the_usage_the_manual_the_completion_and_the_readme_name_the_flag() {
    let folder = folder();
    let help = text(&wb(&folder.path, &["help", "doctor"], "").stdout);
    assert!(help.contains("-v (--verbose)"), "{}", help);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = fs::read_to_string(root.join("packaging/man/wb-doctor.1")).unwrap();
    assert!(page.contains("\\-v, \\-\\-verbose"), "wb-doctor.1");
    let completion = fs::read_to_string(root.join("packaging/wb.bash")).unwrap();
    assert!(
        completion.contains("_wb_flags_doctor=\"--verbose --color --quiet\""),
        "wb.bash"
    );
    assert!(completion.contains("_wb_short_doctor=\"-q -v\""), "wb.bash");
    let readme = manual();
    let section = readme.split("## Checking the machine").nth(1).unwrap_or("");
    assert!(
        section.contains("`reach: []`") && section.contains("--verbose"),
        "README.md"
    );
}

// ---- WB-TASK-68: `wb doctor` names the key `wb` signs with, and where it was found (#340) ----
//
// The command runs as the program, in a home folder of the test: `HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point
// there, and no ssh agent and no git config of `/etc` is handed on, so no person's key, agent or config is read.
// What the machine says of its other checks is of no matter here: only the line of the key is read.

/// The first line of the check `signing` of `wb doctor -v`, run as the program in the bench's repository, with the home
/// folder of the bench as the person's.
fn signing_line(bench: &Bench) -> String {
    let home = &bench.home.path;
    let own = [
        "HOME",
        "XDG_CONFIG_HOME",
        "SSH_AUTH_SOCK",
        "SSH_AGENT_PID",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_NOSYSTEM",
        "GNUPGHOME",
    ];
    let mut vars: Vec<(String, String)> = env()
        .into_iter()
        .filter(|(name, _)| !own.contains(&name.as_str()))
        .collect();
    vars.push(("HOME".to_string(), home.display().to_string()));
    vars.push((
        "XDG_CONFIG_HOME".to_string(),
        home.join(".config").display().to_string(),
    ));
    vars.push((
        "GIT_CONFIG_GLOBAL".to_string(),
        home.join(".gitconfig").display().to_string(),
    ));
    vars.push(("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()));
    vars.push(("GNUPGHOME".to_string(), home.join(".gnupg").display().to_string()));
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["doctor", "-v"])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(vars)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("wb could not be started");
    line_of(&run, "signing")
}

/// git in the bench's repository, with the home folder of the bench as the person's; it must end with 0.
fn git_at_home(bench: &Bench, args: &[&str]) {
    let home = &bench.home.path;
    let run = std::process::Command::new("git")
        .arg("-C")
        .arg(&bench.repo.path)
        .args(args)
        .env_clear()
        .envs(env())
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("git could not be started");
    assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
}

#[test]
fn test_WB_TASK_68_doctor_names_the_key_of_watchbill_signingkey_and_that_setting_where_a_person_signs_with_gpg() {
    let bench = bench();
    let key = test_key(&bench.repo.path, "ada");
    let public = test_public(&bench.repo.path, "ada");
    git_at_home(&bench, &["config", "gpg.format", "openpgp"]);
    git_at_home(&bench, &["config", "user.signingkey", "3AA5C34371567BD2"]);
    git_at_home(
        &bench,
        &["config", "watchbill.signingkey", &format!("{}.pub", key.display())],
    );

    let line = signing_line(&bench);

    assert_eq!(status_of(&line), "ok", "{}", line);
    assert!(line.contains("watchbill.signingkey"), "{}", line);
    assert!(line.contains(&public), "{}", line);
    assert!(line.contains("in the local config"), "{}", line);
}

#[test]
fn test_WB_TASK_68_doctor_names_the_key_of_watchbill_signingkey_set_in_the_persons_file() {
    let bench = bench();
    let public = test_public(&bench.repo.path, "ada");
    git_at_home(
        &bench,
        &[
            "config",
            "--global",
            "watchbill.signingkey",
            &format!("key::{}", public),
        ],
    );

    let line = signing_line(&bench);

    assert_eq!(status_of(&line), "ok", "{}", line);
    assert!(line.contains("watchbill.signingkey"), "{}", line);
    assert!(line.contains(&public), "{}", line);
    assert!(line.contains("in the global config"), "{}", line);
}

#[test]
fn test_WB_TASK_68_doctor_names_the_key_of_user_signingkey_with_gpg_format_ssh_where_watchbill_signingkey_is_not_set() {
    let bench = bench();
    let key = test_key(&bench.repo.path, "ada");
    let public = test_public(&bench.repo.path, "ada");
    git_at_home(&bench, &["config", "gpg.format", "ssh"]);
    git_at_home(&bench, &["config", "user.signingkey", key.to_str().unwrap()]);

    let line = signing_line(&bench);

    assert_eq!(status_of(&line), "ok", "{}", line);
    assert!(line.contains("user.signingkey"), "{}", line);
    assert!(line.contains(&public), "{}", line);
    assert!(line.contains("in the local config"), "{}", line);
}

#[test]
fn test_WB_TASK_68_doctor_warns_where_wb_cannot_sign_and_says_how_to_set_a_key() {
    // GPG signs in git's config, and no watchbill.signingkey: wb cannot sign, which is a warning, not a fault.
    let gpg = bench();
    git_at_home(&gpg, &["config", "gpg.format", "openpgp"]);
    git_at_home(&gpg, &["config", "user.signingkey", "3AA5C34371567BD2"]);

    let line = signing_line(&gpg);

    assert_eq!(status_of(&line), "warning", "{}", line);
    assert!(line.contains("gpg.format"), "{}", line);
    assert!(line.contains("watchbill.signingkey"), "{}", line);

    // A watchbill.signingkey that is no public key: a warning that names the value.
    let nonsense = bench();
    git_at_home(&nonsense, &["config", "watchbill.signingkey", "key::nonsense"]);

    let line = signing_line(&nonsense);

    assert_eq!(status_of(&line), "warning", "{}", line);
    assert!(line.contains("watchbill.signingkey"), "{}", line);
    assert!(line.contains("key::nonsense"), "{}", line);
}

// ---- #371 (WB-VIEW-185): `wb doctor` warns where `watchbill.yml` has no `tests` ----

/// The warnings that speak of what is frozen.
fn frozen_warnings(run: &Output) -> Vec<String> {
    text(&run.stdout)
        .lines()
        .filter(|line| line.starts_with("warning: ") && line.contains("frozen"))
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_VIEW_185_doctor_warns_where_watchbill_yml_has_no_tests_that_only_the_tester_s_paths_are_frozen() {
    let bench = bench_of(false);
    assert!(!read(&config(&bench.repo.path))
        .lines()
        .any(|line| line.starts_with("tests:")));

    for run in [bench.doctor(), bench.doctor_plain()] {
        all_hold(&run);
        let found = frozen_warnings(&run);
        assert_eq!(found.len(), 1, "{}", text(&run.stdout));
        let line = &found[0];
        assert!(
            line.contains("tests") && line.contains("only") && line.contains("tester"),
            "{}",
            line
        );
    }
}

#[test]
fn test_WB_VIEW_185_doctor_gives_no_such_warning_where_watchbill_yml_has_tests() {
    // A guard: it holds before the change too. The bench's `wb init` wrote `tests: [tests]`.
    let bench = bench();
    assert!(read(&config(&bench.repo.path))
        .lines()
        .any(|line| line == "tests: [tests]"));

    let run = bench.doctor();

    all_hold(&run);
    assert!(frozen_warnings(&run).is_empty(), "{}", text(&run.stdout));
}

// ---- WB-CONF-252 (#708): a runner whose program is `claude` reaches its login host ----

impl Bench {
    /// The default runner starts `program`, a stand-in on `PATH` (or at the path given), with `reach` as given.
    fn claude_runner(&self, program: &str, reach: &str) {
        script(&self.tools.path.join("claude"), "exit 0\n");
        let org = read(&self.organisation())
            .replace(
                "    start: ['session', '{model}', '{effort}', '{prompt}']\n",
                &format!("    start: ['{}', '{{model}}', '{{effort}}', '{{prompt}}']\n", program),
            )
            .replace("    reach: []\n", &format!("    reach: {}\n", reach));
        fs::write(self.organisation(), org).unwrap();
    }
}

/// The warnings that name the login host of Claude Code.
fn login_warnings(run: &Output) -> Vec<String> {
    text(&run.stdout)
        .lines()
        .filter(|line| line.starts_with("warning: ") && line.contains("platform.claude.com:443"))
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_CONF_252_a_runner_whose_program_is_claude_with_no_login_host_in_reach_is_a_warning_naming_the_runner() {
    let bench = bench();
    bench.claude_runner("claude", "[api.anthropic.com:443]");

    for run in [bench.doctor(), bench.doctor_plain()] {
        // A warning: the exit status is that of doctor's other warnings.
        all_hold(&run);
        let found = login_warnings(&run);
        assert_eq!(found.len(), 1, "{}", text(&run.stdout));
        assert!(found[0].contains("stand-in"), "{}", found[0]);
    }
}

#[test]
fn test_WB_CONF_252_the_program_is_told_by_its_file_name() {
    let bench = bench();
    let program = bench.tools.path.join("claude");
    bench.claude_runner(program.to_str().unwrap(), "[api.anthropic.com:443]");

    let run = bench.doctor();

    all_hold(&run);
    let found = login_warnings(&run);
    assert_eq!(found.len(), 1, "{}", text(&run.stdout));
    assert!(found[0].contains("stand-in"), "{}", found[0]);
}

#[test]
fn test_WB_CONF_252_no_warning_where_reach_holds_the_login_host_or_the_program_is_not_claude() {
    let bench = bench();
    bench.claude_runner("claude", "[api.anthropic.com:443, platform.claude.com:443]");
    let run = bench.doctor();
    all_hold(&run);
    assert!(login_warnings(&run).is_empty(), "{}", text(&run.stdout));

    let bench = self::bench();
    bench.reach("[api.anthropic.com:443]");
    let run = bench.doctor();
    all_hold(&run);
    assert!(login_warnings(&run).is_empty(), "{}", text(&run.stdout));
}

#[test]
fn test_WB_CONF_252_no_warning_where_reach_is_empty_as_no_network_is_reached_on_purpose() {
    // The first look at #714 (f5): `reach: []` reaches no network on purpose (WB-CMD-93), and lacks no host.
    let bench = bench();
    bench.claude_runner("claude", "[]");

    for run in [bench.doctor(), bench.doctor_plain()] {
        all_hold(&run);
        assert!(login_warnings(&run).is_empty(), "{}", text(&run.stdout));
    }
}

// ---- WB-BUILD-450: whether each runner has `unattended` (#788) ----

#[test]
fn test_WB_BUILD_450_doctor_names_a_runner_with_unattended_as_ok_and_one_without_as_a_warning() {
    let bench = bench();
    // `stand-in` of `ORG` has `unattended`; `other` has none.
    let org = read(&bench.organisation()).replace(
            "runners:\n",
            "runners:\n  other:\n    tools: this machine\n    model: a stand-in\n    agreement: none\n    up_to: internal\n    start: ['session', '{prompt}']\n    reach: []\n",
        );
    assert!(org.contains("unattended:") && org.contains("  other:"), "{}", org);
    fs::write(bench.organisation(), org).unwrap();

    let run = bench.doctor();

    // A runner with none is not a fault: the status is that of the other checks.
    all_hold(&run);
    let lines = lines_of(&run, "unattended");
    assert_eq!(lines.len(), 2, "{}", text(&run.stdout));
    let with: Vec<_> = lines.iter().filter(|line| line.contains("stand-in")).collect();
    let without: Vec<_> = lines.iter().filter(|line| line.contains("other")).collect();
    assert_eq!((with.len(), without.len()), (1, 1), "{:?}", lines);
    assert_eq!(status_of(with[0]), "ok", "{}", with[0]);
    assert_eq!(status_of(without[0]), "warning", "{}", without[0]);
    assert!(without[0].contains("unattended"), "{}", without[0]);

    // Without -v the ok line is left out and the warning is said.
    let plain = bench.doctor_plain();
    assert_eq!(code(&plain), Some(0), "{}", text(&plain.stdout));
    let lines = lines_of(&plain, "unattended");
    assert_eq!(lines.len(), 1, "{}", text(&plain.stdout));
    assert!(
        lines[0].starts_with("warning: ") && lines[0].contains("other"),
        "{}",
        lines[0]
    );
}

#[test]
fn test_WB_BUILD_450_the_default_runner_s_unattended_with_another_program_is_looked_at_as_start_s() {
    let bench = bench();
    // `unattended` of the default runner names `batch`, which is on no folder of PATH; `start` names `session`, which is.
    let org = read(&bench.organisation()).replace(
        "    unattended: ['session', '{model}', '{effort}', '{prompt}']\n",
        "    unattended: ['batch', '{model}', '{effort}', '{prompt}']\n",
    );
    assert!(org.contains("unattended: ['batch'"), "{}", org);
    fs::write(bench.organisation(), org).unwrap();

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let line = line_of(&run, "unattended");
    assert!(
        line.starts_with("fault: ") && line.contains("stand-in") && line.contains("batch") && line.contains("PATH"),
        "{}",
        line
    );
    assert_eq!(status_of(&line_of(&run, "default runner")), "ok");

    // On PATH, and inside what the sandbox holds, it is ok and named.
    script(&bench.tools.path.join("batch"), "exit 0\n");
    let run = bench.doctor();
    all_hold(&run);
    let line = line_of(&run, "unattended");
    assert!(line.starts_with("ok: ") && line.contains("batch"), "{}", line);

    // Outside what the sandbox holds, it is a fault.
    let outside = folder_named("outside");
    script(&outside.path.join("batch"), "exit 0\n");
    let org = read(&bench.organisation()).replace("'batch'", &format!("'{}/batch'", outside.path.display()));
    fs::write(bench.organisation(), org).unwrap();
    let run = bench.doctor();
    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let line = line_of(&run, "unattended");
    assert!(
        line.starts_with("fault: ") && line.contains("outside what the sandbox holds"),
        "{}",
        line
    );
}

// ---- WB-CONF-309 (#666): the program of a runner whose first word is `env` ----

impl Bench {
    /// The default runner with `start` and `unattended` as given, each word as written.
    fn starts(&self, start: &[&str], unattended: &[&str]) {
        let list = |words: &[&str]| {
            let each: Vec<String> = words.iter().map(|word| format!("'{}'", word)).collect();
            format!("[{}]", each.join(", "))
        };
        let org: String = read(&self.organisation())
            .lines()
            .map(|line| match line.split_once(": [") {
                Some(("    start", _)) => format!("    start: {}\n", list(start)),
                Some(("    unattended", _)) => format!("    unattended: {}\n", list(unattended)),
                _ => format!("{}\n", line),
            })
            .collect();
        assert!(org.contains(&list(start)) && org.contains(&list(unattended)), "{}", org);
        fs::write(self.organisation(), org).unwrap();
    }

    /// A stand-in program `name` on `PATH`, in the folder that the runner binds.
    fn on_path(&self, name: &str) {
        script(&self.tools.path.join(name), "exit 0\n");
    }
}

#[test]
fn test_WB_CONF_309_claude_after_env_and_its_variables_with_no_login_host_in_reach_is_a_warning() {
    for env in ["env", "/usr/bin/env"] {
        let bench = bench();
        bench.on_path("claude");
        bench.reach("[api.anthropic.com:443]");
        let words = [env, "A=1", "B=2", "claude", "{model}", "{prompt}"];
        bench.starts(&words, &words);

        for run in [bench.doctor(), bench.doctor_plain()] {
            all_hold(&run);
            let found = login_warnings(&run);
            assert_eq!(found.len(), 1, "{}: {}", env, text(&run.stdout));
            assert!(found[0].contains("stand-in"), "{}", found[0]);
        }
    }
}

#[test]
fn test_WB_CONF_309_no_login_warning_where_reach_holds_the_host_or_the_program_after_env_is_another() {
    let bench = bench();
    bench.on_path("claude");
    bench.reach("[api.anthropic.com:443, platform.claude.com:443]");
    let words = ["env", "A=1", "claude", "{prompt}"];
    bench.starts(&words, &words);
    let run = bench.doctor();
    all_hold(&run);
    assert!(login_warnings(&run).is_empty(), "{}", text(&run.stdout));

    // `claude` is here a word given to the program, and not the program.
    let bench = self::bench();
    bench.on_path("claude");
    bench.reach("[api.anthropic.com:443]");
    let words = ["env", "A=1", "session", "claude", "{prompt}"];
    bench.starts(&words, &words);
    let run = bench.doctor();
    all_hold(&run);
    assert!(login_warnings(&run).is_empty(), "{}", text(&run.stdout));
}

#[test]
fn test_WB_CONF_309_the_default_runner_s_program_after_env_is_named_and_looked_for_on_path() {
    for env in ["env", "/usr/bin/env"] {
        let bench = bench();
        let words = [env, "A=1", "B=2", "session", "{prompt}"];
        bench.starts(&words, &words);
        let session = bench.tools.path.join("session");

        let run = bench.doctor();
        all_hold(&run);
        let line = line_of(&run, "default runner");
        assert!(
            line.starts_with("ok: ") && line.contains("starts session ") && line.contains(session.to_str().unwrap()),
            "{}: {}",
            env,
            line
        );

        fs::remove_file(&session).unwrap();
        let run = bench.doctor();
        assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
        let line = line_of(&run, "default runner");
        assert!(
            line.starts_with("fault: ") && line.contains("program session ") && line.contains("PATH"),
            "{}: {}",
            env,
            line
        );
    }
}

#[test]
fn test_WB_CONF_309_the_default_runner_s_program_after_env_named_by_its_path_is_there_and_in_the_sandbox() {
    let bench = bench();
    let tools = bench.tools.path.to_str().unwrap().to_string();
    let outside = folder_named("outside");
    script(&outside.path.join("session"), "exit 0\n");
    let look = |program: &str| {
        let words = ["env", "A=1", program, "{prompt}"];
        bench.starts(&words, &words);
        let run = bench.doctor();
        (code(&run), line_of(&run, "default runner"))
    };

    let held = format!("{}/session", tools);
    let (status, line) = look(&held);
    assert_eq!(status, Some(0), "{}", line);
    assert!(line.starts_with("ok: ") && line.contains(&held), "{}", line);

    let gone = format!("{}/gone", tools);
    let (status, line) = look(&gone);
    assert_eq!(status, Some(1), "{}", line);
    assert!(
        line.starts_with("fault: ") && line.contains(&gone) && line.contains("is not there"),
        "{}",
        line
    );

    let free = format!("{}/session", outside.path.display());
    let (status, line) = look(&free);
    assert_eq!(status, Some(1), "{}", line);
    assert!(
        line.starts_with("fault: ") && line.contains(&free) && line.contains("outside what the sandbox holds"),
        "{}",
        line
    );
}

#[test]
fn test_WB_CONF_309_the_hooks_of_claude_after_env_are_looked_at() {
    for env in ["env", "/usr/bin/env"] {
        let bench = bench();
        with_hook(&bench, "/nonexistent-wb-test/recorder hook");
        let words = [env, "A=1", "claude", "{prompt}"];
        bench.starts(&words, &words);

        let run = bench.doctor();

        assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
        let lines = lines_of(&run, "hooks");
        assert!(
            lines.iter().any(|line| line.starts_with("fault: ")
                && line.contains("/nonexistent-wb-test/recorder hook")
                && line.contains("will fail in the view")),
            "{}: {}",
            env,
            text(&run.stdout)
        );
    }
}

#[test]
fn test_WB_CONF_309_unattended_with_the_program_of_start_after_env_is_not_another_program() {
    let with = ["env", "A=1", "session", "{prompt}"];
    let with_others = ["env", "B=2", "C=3", "session", "-p", "{prompt}"];
    let without = ["session", "{prompt}"];
    for (start, unattended) in [(&with[..], &with_others[..]), (&without, &with), (&with, &without)] {
        let bench = bench();
        bench.starts(start, unattended);
        // On no folder of PATH: the line of `start` is the fault, and that of `unattended`, the same program, is not
        // looked at again (WB-BUILD-450).
        fs::remove_file(bench.tools.path.join("session")).unwrap();

        let run = bench.doctor();

        let line = line_of(&run, "unattended");
        assert!(
            line.starts_with("ok: ") && line.contains("with session"),
            "{:?} {:?}: {}",
            start,
            unattended,
            line
        );
        assert_eq!(status_of(&line_of(&run, "default runner")), "fault");
    }
}

#[test]
fn test_WB_CONF_309_unattended_with_another_program_after_env_is_looked_at_as_that_program() {
    for start in [&["session", "{prompt}"][..], &["env", "X=1", "session", "{prompt}"]] {
        let bench = bench();
        bench.starts(start, &["env", "X=1", "batch", "{prompt}"]);

        let run = bench.doctor();
        assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
        let line = line_of(&run, "unattended");
        assert!(
            line.starts_with("fault: ") && line.contains("program batch ") && line.contains("PATH"),
            "{:?}: {}",
            start,
            line
        );
        assert_eq!(status_of(&line_of(&run, "default runner")), "ok");

        bench.on_path("batch");
        let run = bench.doctor();
        all_hold(&run);
        let line = line_of(&run, "unattended");
        assert!(line.starts_with("ok: ") && line.contains("with batch"), "{}", line);
    }
}

#[test]
fn test_WB_CONF_309_an_option_of_env_is_not_read_past_and_is_taken_as_the_program() {
    let bench = bench();
    with_hook(&bench, "/nonexistent-wb-test/recorder hook");
    bench.reach("[api.anthropic.com:443]");
    let words = ["env", "-i", "claude", "{prompt}"];
    bench.starts(&words, &words);

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let line = line_of(&run, "default runner");
    assert!(
        line.starts_with("fault: ") && line.contains("program -i ") && !line.contains("claude"),
        "{}",
        line
    );
    assert!(login_warnings(&run).is_empty(), "{}", text(&run.stdout));
    assert_eq!(status_of(&line_of(&run, "hooks")), "ok");
}

#[test]
fn test_WB_CONF_309_env_with_nothing_but_variables_after_it_is_the_program_itself() {
    // A guard: it holds before the change too.
    let bench = bench();
    bench.on_path("env");
    bench.starts(&["env", "A=1", "B=2"], &["env", "A=1", "B=2"]);

    let run = bench.doctor();

    all_hold(&run);
    let line = line_of(&run, "default runner");
    assert!(line.starts_with("ok: ") && line.contains("starts env "), "{}", line);
    let line = line_of(&run, "unattended");
    assert!(line.starts_with("ok: ") && line.contains("with env"), "{}", line);
}

#[test]
fn test_WB_CONF_309_a_first_word_that_is_not_env_is_the_program_whatever_follows_it() {
    // A guard: it holds before the change too. `A=1` is no `env`, and `myenv` only ends as `env` does.
    for program in ["A=1", "myenv"] {
        let bench = bench();
        with_hook(&bench, "/nonexistent-wb-test/recorder hook");
        bench.on_path(program);
        bench.reach("[api.anthropic.com:443]");
        let words = [program, "B=2", "claude", "{prompt}"];
        bench.starts(&words, &words);

        let run = bench.doctor();

        all_hold(&run);
        let line = line_of(&run, "default runner");
        assert!(
            line.starts_with("ok: ") && line.contains(&format!("starts {} ", program)),
            "{}",
            line
        );
        assert!(login_warnings(&run).is_empty(), "{}", text(&run.stdout));
        assert_eq!(status_of(&line_of(&run, "hooks")), "ok");
    }
}

#[test]
fn test_WB_CONF_309_env_named_by_a_path_that_is_not_there_is_a_fault_besides_the_program_after_it() {
    let bench = bench();
    let gone = format!("{}/env", bench.tools.path.display());
    let words = [gone.as_str(), "A=1", "session", "{prompt}"];
    bench.starts(&words, &words);

    for run in [bench.doctor(), bench.doctor_plain()] {
        assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
        let lines = lines_of(&run, "default runner");
        assert_eq!(lines.len(), 1, "{:?}", lines);
        assert!(
            lines[0].starts_with("fault: ") && lines[0].contains(&gone) && lines[0].contains("is not there"),
            "{:?}",
            lines
        );
        // The same `env` in `unattended` is not said again.
        assert_eq!(text(&run.stdout).matches(&gone).count(), 1, "{}", text(&run.stdout));
    }

    // Both are wrong: each is said.
    fs::remove_file(bench.tools.path.join("session")).unwrap();
    let lines = lines_of(&bench.doctor(), "default runner");
    assert_eq!(lines.len(), 2, "{:?}", lines);
    assert!(lines.iter().all(|line| line.starts_with("fault: ")), "{:?}", lines);
    assert!(
        lines[0].contains(&gone) && lines[1].contains("program session "),
        "{:?}",
        lines
    );

    // With nothing but variables after it `env` is the program, and is said once.
    bench.starts(&[&gone, "A=1"], &[&gone, "A=1"]);
    let run = bench.doctor();
    assert_eq!(text(&run.stdout).matches(&gone).count(), 2, "{}", text(&run.stdout));
    assert_eq!(lines_of(&run, "default runner").len(), 1, "{}", text(&run.stdout));
}

#[test]
fn test_WB_CONF_309_env_named_by_a_path_outside_what_the_sandbox_holds_is_a_fault() {
    let bench = bench();
    let outside = folder_named("outside");
    script(&outside.path.join("env"), "exec /usr/bin/env \"$@\"\n");
    let env = format!("{}/env", outside.path.display());
    let words = [env.as_str(), "A=1", "session", "{prompt}"];
    bench.starts(&words, &words);

    let run = bench.doctor();

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let lines = lines_of(&run, "default runner");
    assert_eq!(lines.len(), 1, "{:?}", lines);
    assert!(
        lines[0].starts_with("fault: ")
            && lines[0].contains(&env)
            && lines[0].contains("outside what the sandbox holds"),
        "{:?}",
        lines
    );
}

#[test]
fn test_WB_CONF_309_env_of_unattended_named_by_a_path_is_looked_at_where_the_program_is_that_of_start() {
    let bench = bench();
    let outside = folder_named("outside");
    script(&outside.path.join("env"), "exec /usr/bin/env \"$@\"\n");
    let gone = format!("{}/env", bench.tools.path.display());
    let free = format!("{}/env", outside.path.display());
    for (env, why) in [(&gone, "is not there"), (&free, "outside what the sandbox holds")] {
        for start in [
            &["session", "{prompt}"][..],
            &["/usr/bin/env", "A=1", "session", "{prompt}"],
        ] {
            bench.starts(start, &[env, "A=1", "session", "{prompt}"]);

            let run = bench.doctor();

            assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
            let line = line_of(&run, "unattended");
            assert!(
                line.starts_with("fault: ") && line.contains(env.as_str()) && line.contains(why),
                "{:?}: {}",
                start,
                line
            );
            assert_eq!(status_of(&line_of(&run, "default runner")), "ok");
        }
    }

    // An `env` that is there and that the sandbox holds passes.
    bench.starts(
        &["session", "{prompt}"],
        &["/usr/bin/env", "A=1", "session", "{prompt}"],
    );
    let run = bench.doctor();
    all_hold(&run);
    let line = line_of(&run, "unattended");
    assert!(line.starts_with("ok: ") && line.contains("with session"), "{}", line);
}
