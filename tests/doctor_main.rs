//! `wb doctor` and `origin`'s default branch (#822): the local default branch behind `origin`'s or parted from it, a
//! plan whose base is behind it, and a plan's file that was written from an older tree. Each is a warning that names
//! a `wb` step and never a git command or a ref (#784).
//!
//! The command is run in the test process through `watchbill::doctor`, with the machine it looks at given by the
//! test, as `tests/doctor.rs` does. `origin` is a bare repository of the test; `wb doctor` reads it as the last fetch
//! left it.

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

const HEADER: &str =
    "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";

/// A repository on the branch `main`, set up by `wb init --yes`, with a bare `origin` that holds the same, as the last
/// fetch left it, and the stand-in machine of `tests/doctor.rs`.
struct Bench {
    repo: Folder,
    _origin: Folder,
    tools: Folder,
    org: Folder,
    home: Folder,
    net: Folder,
}

fn bench() -> Bench {
    let repo = repository(None);
    let tools = folder_named("tools");
    let org = folder_named("org");
    let home = folder_named("home");
    let net = folder_named("net");
    for tool in ["git", "gh", "jq", "session", "bwrap"] {
        script(&tools.path.join(tool), "exit 0\n");
    }
    fs::create_dir_all(home.path.join(".claude")).unwrap();
    fs::write(net.path.join("tcp"), HEADER).unwrap();
    fs::write(net.path.join("tcp6"), HEADER).unwrap();
    fs::write(
        org.path.join("organisation.yml"),
        ORG.replace("{tools}", tools.path.to_str().unwrap()),
    )
    .unwrap();
    git(&repo.path, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    put(&repo.path, "tests/test_brake.c", "int main(void) { return 0; }\n");
    git(&repo.path, &["add", "tests"]);
    git(&repo.path, &["commit", "-q", "-m", "tests"]);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    commit_config(&repo.path);
    let origin = folder_named("origin");
    git(
        &repo.path,
        &["clone", "-q", "--bare", ".", origin.path.to_str().unwrap()],
    );
    git(&repo.path, &["remote", "add", "origin", origin.path.to_str().unwrap()]);
    git(&repo.path, &["fetch", "-q", "origin"]);
    Bench {
        repo,
        _origin: origin,
        tools,
        org,
        home,
        net,
    }
}

impl Bench {
    fn doctor_with(&self, args: &[&str]) -> Output {
        let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
        let organisation: PathBuf = self.org.path.join("organisation.yml");
        let bwrap = self.tools.path.join("bwrap");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let host = Host {
            organisation: &organisation,
            sandbox: &bwrap,
            home: Some(&self.home.path),
            path: Some(self.tools.path.as_os_str()),
            net: &self.net.path,
        };
        let status = watchbill::doctor(&args, &self.repo.path, &host, &mut out, &mut err);
        Output {
            status: std::process::ExitStatus::from_raw(status << 8),
            stdout: out,
            stderr: err,
        }
    }

    /// `wb doctor` with no word: the warnings and the faults.
    fn doctor(&self) -> Output {
        self.doctor_with(&[])
    }

    /// `wb doctor -v`: the ok lines too.
    fn doctor_v(&self) -> Output {
        self.doctor_with(&["-v"])
    }

    fn head(&self) -> String {
        git_text(&self.repo.path, &["rev-parse", "HEAD"]).unwrap()
    }

    /// A commit on `main` that `origin` has too (pushed): the local default branch stays level with it. The commit.
    fn commit_and_push(&self, file: &str) -> String {
        put(&self.repo.path, file, "x\n");
        git(&self.repo.path, &["add", file]);
        git(&self.repo.path, &["commit", "-q", "-m", file]);
        git(&self.repo.path, &["push", "-q", "origin", "main"]);
        self.head()
    }

    /// A commit on `main` that `origin` does not have.
    fn commit_local(&self, file: &str) {
        put(&self.repo.path, file, "y\n");
        git(&self.repo.path, &["add", file]);
        git(&self.repo.path, &["commit", "-q", "-m", file]);
    }

    /// The local default branch put back at `commit`, where `origin` has gone on: it is behind.
    fn put_back(&self, commit: &str) {
        git(&self.repo.path, &["reset", "-q", "--hard", commit]);
    }
}

/// The lines of `after` that `before` has not, on standard output.
fn new_lines(before: &Output, after: &Output) -> Vec<String> {
    let old = text(&before.stdout);
    text(&after.stdout)
        .lines()
        .filter(|line| !old.lines().any(|one| one == *line))
        .map(str::to_string)
        .collect()
}

/// A warning: it is the only line `wb doctor` has new, and the status stays 0 (WB-CMD-51). The line.
fn the_warning(before: &Output, after: &Output) -> String {
    assert_eq!(
        code(after),
        Some(0),
        "{}\n{}",
        text(&after.stdout),
        text(&after.stderr)
    );
    let found = new_lines(before, after);
    assert_eq!(found.len(), 1, "one new line wanted: {:?}\n{}", found, text(&after.stdout));
    assert!(found[0].starts_with("warning: "), "{}", found[0]);
    found[0].clone()
}

/// The commands of `wb`, as `wb help` lists them.
const COMMANDS: [&str; 17] = [
    "init", "check", "doctor", "upgrade", "plan", "accept", "start", "run", "status", "view", "log", "answer",
    "checkout", "clean", "prompt", "revision", "compare",
];

/// Whether `line` names a `wb` command, as `wb <command>`.
fn names_a_step(line: &str) -> bool {
    let words: Vec<&str> = line
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .filter(|word| !word.is_empty())
        .collect();
    words
        .windows(2)
        .any(|pair| pair[0] == "wb" && COMMANDS.contains(&pair[1]))
}

fn names_git_or_a_ref(line: &str) -> bool {
    line.contains("git ") || line.contains("refs/") || line.contains("origin/") || line.contains("git fetch")
}

/// A plan of the name `name`, taken in from the tracker issue `from` (`github 822`), with the stamp of a planner round
/// whose base is `base`. The plan's hash.
fn plan_based_on(bench: &Bench, name: &str, from: &str, base: &str) -> String {
    let repo = &bench.repo.path;
    signing(repo);
    let hash = plan_named_from_tracker(repo, name, "A job of the plan.", from);
    planner_stamp(repo, &hash, base);
    hash
}

fn planner_stamp(repo: &Path, hash: &str, base: &str) {
    stamps_on_ref(
        repo,
        hash,
        &[&format!(
            "[stamp] planner round 1\nrole: planner\ntime: 2000-01-01T00:00:00Z\nbase: {}\n",
            base
        )],
    );
}

fn stamp_of(repo: &Path, hash: &str, role: &str, base: &str) {
    stamps_on_ref(
        repo,
        hash,
        &[&format!(
            "[stamp] {0} round 1\nrole: {0}\ntime: 2000-01-02T00:00:00Z\nbase: {1}\n",
            role, base
        )],
    );
}

/// The line is about the plan `name` (`hash`): its name or the first 12 hex digits.
fn about_plan(line: &str, name: &str, hash: &str) -> bool {
    line.contains(name) || line.contains(&hash[..12])
}

/// The line holds the step `wb start planner <plan>`, the plan by its name or its hash.
fn has_planner_step(line: &str, name: &str, hash: &str) -> bool {
    line.contains(&format!("wb start planner {}", name))
        || line.contains(&format!("wb start planner {}", &hash[..12]))
        || line.contains(&format!("wb start planner {}", hash))
}

/// A plan removed: a commit on its ref whose tree holds the marker `removed`, signed.
fn remove_plan(repo: &Path, hash: &str) {
    signing(repo);
    let full = format!("refs/watchbill/plans/{}", hash);
    let tip = git_text(repo, &["rev-parse", &full]).unwrap();
    let listed = git_text(repo, &["ls-tree", &tip]).unwrap();
    let blob = git_with(repo, &["hash-object", "-w", "--stdin"], &[], b"removed\n");
    let blob = text(&blob.stdout).trim().to_string();
    let tree = git_with(
        repo,
        &["mktree"],
        &[],
        format!("{}\n100644 blob {}\tremoved\n", listed, blob).as_bytes(),
    );
    let tree = text(&tree.stdout).trim().to_string();
    let message = format!("plan rm {}\n\nplan: {}\n", hash, hash);
    let commit = git_with(
        repo,
        &["commit-tree", "-S", &tree, "-p", &tip],
        &[],
        message.as_bytes(),
    );
    assert!(commit.status.success(), "{}", text(&commit.stderr));
    let commit = text(&commit.stdout).trim().to_string();
    git(repo, &["update-ref", &full, &commit]);
}

// ---- WB-CMD-402: the local default branch is behind origin's

/// The doctor of a repository whose local default branch is behind `origin`'s: before and after.
fn behind() -> (Bench, Output, Output) {
    let bench = bench();
    let old = bench.head();
    let before = bench.doctor();
    bench.commit_and_push("more.txt");
    bench.put_back(&old);
    let after = bench.doctor();
    (bench, before, after)
}

#[test]
fn test_WB_CMD_402_doctor_warns_that_the_local_default_branch_is_behind_origins() {
    let (_bench, before, after) = behind();

    let line = the_warning(&before, &after);

    assert!(line.contains("main"), "the line names the branch: {}", line);
}

#[test]
fn test_WB_CMD_402_the_warning_says_that_wb_has_no_step_for_it_yet_and_names_none() {
    let (_bench, before, after) = behind();

    let line = the_warning(&before, &after);

    assert!(line.contains("no step"), "{}", line);
    assert!(line.contains("yet"), "{}", line);
    assert!(!names_a_step(&line), "{}", line);
}

#[test]
fn test_WB_CMD_402_a_local_default_branch_that_is_ahead_of_origins_is_no_warning() {
    let bench = bench();
    let before = bench.doctor();
    bench.commit_local("ahead.txt");

    let after = bench.doctor();

    assert_eq!(new_lines(&before, &after), Vec::<String>::new());
}

#[test]
fn test_WB_CMD_402_the_warning_is_said_with_no_word_and_with_v() {
    let (bench, before, after) = behind();
    let line = the_warning(&before, &after);

    let verbose = bench.doctor_v();

    assert!(text(&verbose.stdout).lines().any(|one| one == line), "{}", text(&verbose.stdout));
}

// ---- WB-CMD-403: the local default branch has parted from origin's

fn parted() -> (Bench, Output, Output) {
    let bench = bench();
    let old = bench.head();
    let before = bench.doctor();
    bench.commit_and_push("theirs.txt");
    bench.put_back(&old);
    bench.commit_local("mine.txt");
    let after = bench.doctor();
    (bench, before, after)
}

#[test]
fn test_WB_CMD_403_doctor_warns_that_the_local_default_branch_has_parted_from_origins() {
    let (_bench, before, after) = parted();

    let line = the_warning(&before, &after);

    assert!(line.contains("main"), "the line names the branch: {}", line);
}

#[test]
fn test_WB_CMD_403_the_warning_says_that_a_person_decides_what_becomes_of_the_local_work() {
    let (_bench, before, after) = parted();

    let line = the_warning(&before, &after);

    assert!(line.contains("person"), "{}", line);
}

#[test]
fn test_WB_CMD_403_the_warning_says_that_wb_has_no_step_for_it_yet_and_names_none() {
    let (_bench, before, after) = parted();

    let line = the_warning(&before, &after);

    assert!(line.contains("no step"), "{}", line);
    assert!(line.contains("yet"), "{}", line);
    assert!(!names_a_step(&line), "{}", line);
}

// ---- WB-CMD-404: a plan's base is behind origin's default branch

/// A bench whose `origin` has gone on one commit past `old`, and the local default branch with it: the plan `person-wait`
/// of the issue 822, with a planner round whose base is `old`. The doctor before the plan's base was behind, the one after.
fn plan_behind() -> (Bench, String, String, Output, Output) {
    let bench = bench();
    let old = bench.head();
    let hash = plan_based_on(&bench, "person-wait", "github 822", &old);
    let before = bench.doctor();
    bench.commit_and_push("more.txt");
    let after = bench.doctor();
    (bench, old, hash, before, after)
}

#[test]
fn test_WB_CMD_404_doctor_warns_that_a_plans_base_is_behind_origins_default_branch() {
    let (_bench, _old, hash, before, after) = plan_behind();

    let line = the_warning(&before, &after);

    assert!(about_plan(&line, "person-wait", &hash), "{}", line);
}

#[test]
fn test_WB_CMD_404_the_warning_names_the_step_wb_start_planner_and_the_plan() {
    let (_bench, _old, hash, before, after) = plan_behind();

    let line = the_warning(&before, &after);

    assert!(has_planner_step(&line, "person-wait", &hash), "{}", line);
}

#[test]
fn test_WB_CMD_404_the_warning_names_no_step_for_the_plans_branch() {
    let (_bench, _old, hash, before, after) = plan_behind();

    let line = the_warning(&before, &after);

    let steps: Vec<&str> = line.split("wb ").skip(1).collect();
    assert!(
        steps.iter().all(|step| step.starts_with("start planner ")),
        "only the step wb start planner: {}",
        line
    );
    assert!(!line.contains("wb checkout"), "{}", line);
    assert!(has_planner_step(&line, "person-wait", &hash), "{}", line);
}

#[test]
fn test_WB_CMD_404_a_plan_whose_base_is_origins_default_branch_is_no_warning() {
    let bench = bench();
    let tip = bench.head();
    plan_based_on(&bench, "person-wait", "github 822", &tip);
    let before = bench.doctor();
    // origin is not changed: a second look says the same.
    let after = bench.doctor();

    assert_eq!(new_lines(&before, &after), Vec::<String>::new());
    assert!(
        !text(&after.stdout).contains("wb start planner"),
        "{}",
        text(&after.stdout)
    );
}

#[test]
fn test_WB_CMD_404_the_base_is_that_of_the_last_planner_stamp_an_older_base_before_it_is_not_looked_at() {
    let bench = bench();
    let old = bench.head();
    let hash = plan_based_on(&bench, "person-wait", "github 822", &old);
    bench.commit_and_push("more.txt");
    let tip = bench.head();
    // The last planner round started from the tip.
    stamps_on_ref(
        &bench.repo.path,
        &hash,
        &[&format!(
            "[stamp] planner round 2\nrole: planner\ntime: 2000-01-03T00:00:00Z\nbase: {}\n",
            tip
        )],
    );

    let run = bench.doctor();

    assert_eq!(code(&run), Some(0));
    assert!(!text(&run.stdout).contains("wb start planner"), "{}", text(&run.stdout));
}

#[test]
fn test_WB_CMD_404_the_last_planner_stamp_counts_and_not_an_earlier_one_with_a_newer_base() {
    let bench = bench();
    let old = bench.head();
    bench.commit_and_push("more.txt");
    let tip = bench.head();
    let hash = plan_based_on(&bench, "person-wait", "github 822", &tip);
    let before = bench.doctor();
    // The last planner round started from the old commit.
    stamps_on_ref(
        &bench.repo.path,
        &hash,
        &[&format!(
            "[stamp] planner round 2\nrole: planner\ntime: 2000-01-03T00:00:00Z\nbase: {}\n",
            old
        )],
    );

    let after = bench.doctor();

    let line = the_warning(&before, &after);
    assert!(has_planner_step(&line, "person-wait", &hash), "{}", line);
}

#[test]
fn test_WB_CMD_404_a_stamp_of_another_role_is_not_the_planners_base() {
    let bench = bench();
    let old = bench.head();
    let hash = plan_based_on(&bench, "person-wait", "github 822", &old);
    bench.commit_and_push("more.txt");
    let tip = bench.head();
    // A later tester session started from the tip: the planner's base is still the old one.
    stamp_of(&bench.repo.path, &hash, "tester", &tip);

    let run = bench.doctor();

    let out = text(&run.stdout);
    let line = out
        .lines()
        .find(|line| line.starts_with("warning: ") && has_planner_step(line, "person-wait", &hash));
    assert!(line.is_some(), "{}", out);
}

#[test]
fn test_WB_CMD_404_each_plan_that_is_behind_has_a_line_of_its_own() {
    let bench = bench();
    let old = bench.head();
    let first = plan_based_on(&bench, "first-plan", "github 1", &old);
    let second = plan_based_on(&bench, "second-plan", "github 2", &old);
    let before = bench.doctor();
    bench.commit_and_push("more.txt");

    let after = bench.doctor();

    let found = new_lines(&before, &after);
    assert_eq!(found.len(), 2, "{:?}", found);
    assert!(found.iter().any(|line| has_planner_step(line, "first-plan", &first)));
    assert!(found.iter().any(|line| has_planner_step(line, "second-plan", &second)));
}

// ---- WB-CMD-407: the plans looked at

#[test]
fn test_WB_CMD_407_a_plan_that_is_removed_is_not_looked_at() {
    let bench = bench();
    let old = bench.head();
    let hash = plan_based_on(&bench, "person-wait", "github 822", &old);
    remove_plan(&bench.repo.path, &hash);
    bench.commit_and_push("more.txt");

    let run = bench.doctor();

    assert_eq!(code(&run), Some(0));
    assert!(!text(&run.stdout).contains("person-wait"), "{}", text(&run.stdout));
    assert!(!text(&run.stdout).contains(&hash[..12]), "{}", text(&run.stdout));
}

#[test]
fn test_WB_CMD_407_a_plan_that_is_not_removed_and_not_done_is_looked_at_and_one_removed_beside_it_is_not() {
    let bench = bench();
    let old = bench.head();
    let kept = plan_based_on(&bench, "kept-plan", "github 1", &old);
    let gone = plan_based_on(&bench, "gone-plan", "github 2", &old);
    remove_plan(&bench.repo.path, &gone);
    bench.commit_and_push("more.txt");

    let run = bench.doctor();

    let out = text(&run.stdout);
    assert!(
        out.lines()
            .any(|line| line.starts_with("warning: ") && has_planner_step(line, "kept-plan", &kept)),
        "{}",
        out
    );
    assert!(!out.contains("gone-plan"), "{}", out);
    assert!(!out.contains(&gone[..12]), "{}", out);
}

// ---- WB-CMD-409: no git command and no ref

#[test]
fn test_WB_CMD_409_no_line_for_the_default_branch_prints_a_git_command_or_a_ref() {
    let (_b, before, after) = behind();
    let behind = new_lines(&before, &after);
    let (_p, before, after) = parted();
    let parted = new_lines(&before, &after);

    assert!(!behind.is_empty() && !parted.is_empty());
    for line in behind.iter().chain(parted.iter()) {
        assert!(!names_git_or_a_ref(line), "{}", line);
        assert!(!line.contains("fetch"), "{}", line);
        assert!(!line.contains("refs"), "{}", line);
    }
}

#[test]
fn test_WB_CMD_409_no_line_for_a_plans_base_prints_a_git_command_or_a_ref() {
    let (_bench, _old, hash, before, after) = plan_behind();

    let found = new_lines(&before, &after);

    assert!(!found.is_empty());
    for line in &found {
        assert!(!names_git_or_a_ref(line), "{}", line);
        assert!(!line.contains("refs"), "{}", line);
        assert!(!line.contains(&hash), "the whole hash is not a ref to print: {}", line);
    }
}

#[test]
fn test_WB_CMD_409_every_step_a_line_names_is_a_wb_command() {
    let (_bench, _old, hash, before, after) = plan_behind();

    let line = the_warning(&before, &after);

    assert!(has_planner_step(&line, "person-wait", &hash), "{}", line);
    assert!(!line.contains("git"), "{}", line);
}
