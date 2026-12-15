//! What the tests of `wb init` share: folders made for the test, repositories, and the program run as a person runs it.

#![allow(dead_code)]

pub mod golden;
pub mod json;

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The version of the package, which `wb init` writes as the line `watchbill:`.
pub const REVISION: &str = env!("CARGO_PKG_VERSION");

pub const HEAD: [&str; 2] = [
    "# How Watchbill is set up in this repository. Written by `wb init`.",
    "# `watchbill` is the version of the package the repository is set up for.",
];

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// A folder made for one test, removed when the test is over.
pub struct Folder {
    base: PathBuf,
    pub path: PathBuf,
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A folder of the given name in a folder of its own.
pub fn folder_named(name: impl AsRef<OsStr>) -> Folder {
    let base = std::env::temp_dir().join(format!(
        "wb-test-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::SeqCst)
    ));
    let path = base.join(name.as_ref());
    fs::create_dir_all(&path).expect("the folder could not be made");
    Folder { base, path }
}

pub fn folder() -> Folder {
    folder_named("brake-controller")
}

/// A state folder that cannot be made, below a file that is not a folder: a test that runs the program
/// writes no lines of a start (#124) in the real home folder. A test of those lines gives its own.
pub const NO_STATE: &str = "/dev/null/wb-test-state";

/// The environment of the tests. A hook of git hands its children GIT_DIR and the like. With them,
/// the `git init` of a test would act on the repository the tests are run from, so they never reach a child.
/// `XDG_STATE_HOME` is `NO_STATE`.
pub fn env() -> Vec<(String, String)> {
    let mut vars: Vec<(String, String)> = std::env::vars()
        .filter(|(name, _)| !name.starts_with("GIT_") && name != "XDG_STATE_HOME")
        .collect();
    vars.push(("XDG_STATE_HOME".to_string(), NO_STATE.to_string()));
    vars
}

pub fn git(folder: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(env())
        .stdout(Stdio::null())
        .status()
        .expect("git could not be started");
    assert!(status.success(), "git {:?} failed", args);
}

/// A repository with `origin` at the given address, when one is given.
pub fn repository_named(name: impl AsRef<OsStr>, origin: Option<&str>) -> Folder {
    let folder = folder_named(name);
    git(&folder.path, &["init", "-q"]);
    // A commit may start `git maintenance run --auto` in the background, which makes and removes
    // `.git/objects/maintenance.lock` while a test compares the files of the repository (#135).
    git(&folder.path, &["config", "gc.auto", "0"]);
    git(&folder.path, &["config", "maintenance.auto", "false"]);
    if let Some(origin) = origin {
        git(&folder.path, &["remote", "add", "origin", origin]);
    }
    folder
}

pub fn repository(origin: Option<&str>) -> Folder {
    repository_named("brake-controller", origin)
}

/// Puts a file in a folder, and the folders above it.
pub fn put(folder: &Path, path: &str, text: &str) {
    let file = folder.join(path);
    fs::create_dir_all(file.parent().unwrap()).expect("the folder could not be made");
    fs::write(file, text).expect("the file could not be written");
}

pub fn config(folder: &Path) -> PathBuf {
    folder.join(".watchbill").join("watchbill.yml")
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("the file could not be read")
}

/// The parts of the manual in `docs/`, in the order of the README's list "Read on" (#777).
pub const MANUAL: [&str; 7] = [
    "docs/goals.md",
    "docs/setting-up.md",
    "docs/plans.md",
    "docs/sessions.md",
    "docs/view.md",
    "docs/status.md",
    "docs/commands.md",
];

/// The manual: the README and each part of `docs/`, joined in that order (#777). A test that once read
/// the README for a section of the manual reads this.
pub fn manual() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut whole = read(&root.join("README.md"));
    for part in MANUAL {
        whole.push('\n');
        whole.push_str(&read(&root.join(part)));
    }
    whole
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("wb wrote text that is not UTF-8")
}

/// What a person would type, one answer per line.
pub fn lines(answers: &[&str]) -> String {
    answers.iter().map(|answer| format!("{}\n", answer)).collect()
}

/// Runs `wb` in the folder with the given bytes on standard input.
pub fn wb_bytes(folder: &Path, args: &[&str], typed: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("wb could not be started");
    // The program may end before it has read all of it.
    let _ = child.stdin.take().unwrap().write_all(typed);
    child.wait_with_output().expect("wb could not be waited for")
}

/// Runs `wb` in the folder; `typed` is what a person would type, one answer per line.
pub fn wb(folder: &Path, args: &[&str], typed: &str) -> Output {
    wb_bytes(folder, args, typed.as_bytes())
}

pub fn code(run: &Output) -> Option<i32> {
    run.status.code()
}

/// A plan's file with no requirement, as a planner might leave it.
pub const BARE_ISSUE: &str = "issue: '{issue}'
from: 3f0c1d9e
requirements: []
interface: |
  none
changes: []
reads:
  tester: []
  coder: []
  reviewer: []
  fixer: []
existing_tests_changed: []
questions: []
";

/// Commits `.watchbill/watchbill.yml` as it is in the working tree, when `HEAD` has it otherwise or has none:
/// `wb` runs a pattern of the file only while it is as `HEAD` has it (#186). The commit has an identity of
/// its own, given for it alone, so that a test of a missing identity is not spoilt. Since #323 a repository set up
/// with no `.watchbill/signers` refuses every role and every acceptance, so the repository also signs with Ada's key
/// of the test and has her line in the list (`signing`), where the default branch holds none.
pub fn commit_config(folder: &Path) {
    commit_config_alone(folder);
    signing(folder);
}

/// As `commit_config`, with no list and no signing: `.watchbill/watchbill.yml` alone.
pub fn commit_config_alone(folder: &Path) {
    let held = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["show", "HEAD:.watchbill/watchbill.yml"])
        .env_clear()
        .envs(env())
        .stderr(Stdio::null())
        .output()
        .expect("git could not be started");
    if held.status.success() && held.stdout == fs::read(config(folder)).expect("watchbill.yml could not be read") {
        return;
    }
    git(folder, &["add", "--", ".watchbill/watchbill.yml"]);
    git(
        folder,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "The patterns",
        ],
    );
}

/// As `commit_config`, and every other branch that stood at `HEAD` moves with it, so that the branches stand
/// as they did: the one a test checked out is the only one that has the commit.
pub fn commit_config_keeping_refs(folder: &Path) {
    let text_of = |args: &[&str]| {
        let run = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .env_clear()
            .envs(env())
            .stderr(Stdio::null())
            .output()
            .expect("git could not be started");
        String::from_utf8_lossy(&run.stdout).to_string()
    };
    let old = text_of(&["rev-parse", "HEAD"]).trim().to_string();
    let current = text_of(&["symbolic-ref", "-q", "HEAD"]).trim().to_string();
    commit_config(folder);
    let new = text_of(&["rev-parse", "HEAD"]).trim().to_string();
    if old == new || old.is_empty() {
        return;
    }
    for name in text_of(&["for-each-ref", "--points-at", &old, "--format=%(refname)"]).lines() {
        if name != current && !name.ends_with("/HEAD") {
            git(folder, &["update-ref", name, &new, &old]);
        }
    }
}

/// Gives each of the issues a file with no requirement on its plan's ref, accepted, so that a role may be handed out
/// for the issue. Gives git an identity. Since #323 nothing that needs a signature counts without
/// `.watchbill/signers`: the repository signs with Ada's key of the test (`signing`). Since #404 the file is a signed
/// commit `[file] <issue>` on `refs/watchbill/plans/<issue>`, as a planner round writes it, and each acceptance is
/// the signed tag that `wb accept` makes on that commit; nothing is committed on the branch.
pub fn issues_ready(folder: &Path, issues: &[&str]) {
    git(folder, &["config", "user.name", "Ada Lovelace"]);
    git(folder, &["config", "user.email", "ada@example.org"]);
    git(folder, &["config", "commit.gpgsign", "false"]);
    commit_config(folder);
    signing(folder);
    for issue in issues {
        file_on_ref(folder, issue, &BARE_ISSUE.replace("{issue}", issue));
        let run = wb(folder, &["accept", "--no-commit", "--", issue], "");
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    }
}

/// Gives the issue `issue` a ref `refs/watchbill/plans/<issue>` with nothing of a session on it: since #766 `wb start`
/// refuses a word that names no plan, and a test of what comes after that needs the ref. It is one commit of `wb plan`
/// with an empty tree, signed with the key git signs with, so that the ref is as `wb` writes it and holds no job, no
/// round and no plan's file.
pub fn issue_ref(folder: &Path, issue: &str) {
    let run = |args: &[&str], input: &[u8]| -> Option<String> {
        let run = git_with(folder, args, &[], input);
        run.status
            .success()
            .then(|| String::from_utf8_lossy(&run.stdout).trim_end().to_string())
    };
    issue_ref_by(&run, issue);
}

/// As `issue_ref`, with git run by `run`, as `plan_named_by` takes it.
pub fn issue_ref_by(run: &dyn Fn(&[&str], &[u8]) -> Option<String>, issue: &str) {
    let must =
        |args: &[&str], input: &[u8]| -> String { run(args, input).unwrap_or_else(|| panic!("git {:?} failed", args)) };
    let tree = must(&["mktree"], b"");
    let message = format!("plan add {}\n", issue);
    let commit = must(&["commit-tree", "-S", "-F", "-", tree.trim()], message.as_bytes());
    let full = format!("refs/watchbill/plans/{}", issue);
    must(&["update-ref", &full, commit.trim()], b"");
}

/// The names of the tags of the acceptances of the plan's file of `plan` (#404), one to a line: empty where there is none.
pub fn acceptance_tags(folder: &Path, plan: &str) -> String {
    git_text(
        folder,
        &[
            "for-each-ref",
            "--format=%(refname)",
            &format!("refs/tags/watchbill/accept/{}/", plan),
        ],
    )
    .unwrap_or_default()
}

/// Writes `text` as the plan's file of `issue` on its plan's ref (#404), as a planner round of `wb` writes it: one
/// commit `[file] <issue>` after the tip, its tree the tip's with `file.yml` alone put in, signed with the key git signs
/// with (`signing`, which this runs first). The commit.
pub fn file_on_ref(folder: &Path, issue: &str, text: &str) -> String {
    signing(folder);
    let full = format!("refs/watchbill/plans/{}", issue);
    let out = |args: &[&str], input: &[u8]| -> String {
        let run = git_with(folder, args, &[], input);
        assert!(
            run.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8_lossy(&run.stdout).trim_end().to_string()
    };
    let blob = out(&["hash-object", "-w", "--no-filters", "--stdin"], text.as_bytes());
    let tip = git_text(folder, &["rev-parse", "--verify", "-q", &full]).map(|tip| tip.trim().to_string());
    let mut entries: Vec<String> = match &tip {
        Some(tip) => out(&["ls-tree", tip], b"")
            .lines()
            .filter(|entry| !entry.ends_with("\tfile.yml"))
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    };
    entries.push(format!("100644 blob {}\tfile.yml", blob));
    let mut listed = entries.join("\n");
    listed.push('\n');
    let tree = out(&["mktree"], listed.as_bytes());
    let head = out(&["rev-parse", "HEAD"], b"");
    let message = format!("[file] {0}\nplan: {0}\njob: none\nbase: {1}\n", issue, head);
    let mut args = vec!["commit-tree", tree.as_str(), "-S", "-F", "-"];
    if let Some(tip) = &tip {
        args.extend(["-p", tip.as_str()]);
    }
    // A repository with no identity of git (WB-TASK-9) still gets its file: git then takes one from the machine, and a
    // machine with none (a container) refuses the commit, so the bench names one there.
    let named = ["user.name", "user.email"]
        .iter()
        .all(|key| git_text(folder, &["config", key]).is_some_and(|value| !value.trim().is_empty()));
    let who: &[(&str, &str)] = if named {
        &[]
    } else {
        &[
            ("GIT_AUTHOR_NAME", "Ada Lovelace"),
            ("GIT_AUTHOR_EMAIL", "ada@example.org"),
            ("GIT_COMMITTER_NAME", "Ada Lovelace"),
            ("GIT_COMMITTER_EMAIL", "ada@example.org"),
        ]
    };
    let run = git_with(folder, &args, who, message.as_bytes());
    assert!(
        run.status.success(),
        "git {:?}: {}",
        args,
        String::from_utf8_lossy(&run.stderr)
    );
    let commit = String::from_utf8_lossy(&run.stdout).trim_end().to_string();
    out(&["update-ref", &full, &commit], b"");
    commit
}

/// Runs `wb prompt` in the test process, through `watchbill::prompt`, with the organisation's file at
/// `organisation` in place of the path fixed in `wb` (#93), so that no test reads the real `/etc`.
/// `args` are the words after `prompt`. The result is as the program gives it.
pub fn prompt_with(folder: &Path, organisation: &Path, args: &[&str]) -> Output {
    use std::os::unix::process::ExitStatusExt;
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = watchbill::prompt(&args, folder, organisation, &mut out, &mut err);
    Output {
        status: std::process::ExitStatus::from_raw(status << 8),
        stdout: out,
        stderr: err,
    }
}

/// Runs `wb start <role>` in the test process, through `watchbill::start`, with the organisation's file at
/// `organisation` (#93) and `terminal` as the answer to whether standard input and output are a terminal
/// (#84). `args` are the role and the words after it. The result is as the program gives it. The lines of
/// the start (#124) are written in a state folder of the call's own, removed after it.
pub fn start_with(folder: &Path, organisation: &Path, terminal: bool, args: &[&str]) -> Output {
    let state = folder_named("state");
    start_in(folder, organisation, terminal, Some(&state.path), args)
}

/// Runs `wb start <role>` as `start_with` does, with `state` the state folder the lines of the start are written
/// below (#124), or none.
///
/// Every session runs in a view, in bubblewrap (#202). Where bubblewrap cannot make a sandbox here, as in a
/// container, the session is run by a stand-in for it that makes none and runs the session in the checkout, and
/// the test says so on standard error: these tests are of the starter, and `tests/view.rs` those of the sandbox.
pub fn start_in(folder: &Path, organisation: &Path, terminal: bool, state: Option<&Path>, args: &[&str]) -> Output {
    use std::os::unix::process::ExitStatusExt;
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let stand_in = folder_named("bwrap");
    let sandbox = match watchbill::view::works(Path::new(watchbill::view::BWRAP)) {
        Ok(()) => PathBuf::from(watchbill::view::BWRAP),
        // For the container and release checks (#202): no stand-in, a failure.
        Err(why) if std::env::var_os("WB_TEST_REQUIRE_SANDBOX").is_some_and(|value| value == "1") => {
            panic!(
                "WB_TEST_REQUIRE_SANDBOX=1, and bubblewrap cannot make a sandbox here: {}",
                why
            )
        }
        Err(why) => {
            eprintln!(
                "the session runs by a stand-in for bubblewrap, which cannot make a sandbox here: {}",
                why
            );
            let path = stand_in.path.join("bwrap");
            fs::write(
                &path,
                "#!/bin/sh\nwhile [ $# -gt 0 ] && [ \"$1\" != -- ]; do shift; done\nshift\nexec \"$@\"\n",
            )
            .expect("the stand-in could not be written");
            fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
                .expect("the stand-in could not be made a program");
            path
        }
    };
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let machine = watchbill::Machine {
        organisation,
        terminal,
        state,
        sandbox: &sandbox,
        home: home.as_deref(),
    };
    let status = watchbill::start_on(&args, folder, &machine, &mut out, &mut err);
    Output {
        status: std::process::ExitStatus::from_raw(status << 8),
        stdout: out,
        stderr: err,
    }
}

/// `wb start <role> <plan> -n` in the test process, as a person at a terminal runs it, on a machine of the test's own:
/// an organisation's file with one runner, cleared for every role up to `confidential`, whose program does nothing. Its status and what it
/// said, on standard output and then standard error (#639).
pub fn dry_start(repo: &Path, role: &str, plan: &str) -> (Option<i32>, String) {
    let org_folder = folder();
    let org = org_folder.path.join("organisation.yml");
    fs::write(
        &org,
        "levels: [public, internal, confidential]\nrunners:\n  stand-in:\n    tools: this machine\n    model: a stand-in\n    agreement: none\n    up_to: confidential\n    start: ['/bin/true']\n    reach: []\n    planner:\n      up_to: confidential\n      model: stand-in-1-0\n      effort: high\ndefault: stand-in\n",
    )
    .unwrap();
    let run = start_with(repo, &org, true, &["start", role, plan, "-n"]);
    (code(&run), format!("{}{}", text(&run.stdout), text(&run.stderr)))
}

/// An organisation's file that clears the runner `claude-code` for the planner up to `public`.
pub const ORGANISATION: &str = "levels: [public, internal, confidential]
runners:
  claude-code:
    tools: this machine
    model: Anthropic, under the organisation's agreement
    agreement: EU, no retention, no training
    up_to: internal
    planner:
      up_to: public
      model: claude-opus-5-5
      effort: high
";

/// Writes `ORGANISATION` in a folder of its own, and gives `.watchbill/watchbill.yml` of the repository
/// the level `public`, so that the planner is handed out to `claude-code`. The folder is kept by the caller.
pub fn cleared(repository: &Path) -> (Folder, PathBuf) {
    let place = folder_named("organisation");
    let path = place.path.join("organisation.yml");
    fs::write(&path, ORGANISATION).expect("the organisation's file could not be written");
    let mut yml = read(&config(repository));
    yml.push_str("confidentiality: public\n");
    fs::write(config(repository), yml).expect("watchbill.yml could not be written");
    commit_config(repository);
    (place, path)
}

/// As `put`, and the file is committed alone: `wb prompt` and `wb start` take the project's text as `HEAD` has it
/// (#211). The commit has an identity of its own, given for it alone.
pub fn put_committed(folder: &Path, path: &str, text: &str) {
    put(folder, path, text);
    commit_path(folder, path);
}

/// Commits `path` alone as it is in the working tree: added, changed or, where the file is gone, removed.
pub fn commit_path(folder: &Path, path: &str) {
    git(folder, &["add", "-A", "--", path]);
    git(
        folder,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "The project's text",
        ],
    );
}

/// A process a test started, ended and waited for when it is dropped, so that it never outlives the test, also where the
/// test fails or panics before it ends it itself. A run of the tests once left a stand-in for `wb` running for 18 hours
/// (the shakedown of 0.13.0, #415). It is used as the `Child` it holds.
pub struct Running(pub std::process::Child);

impl std::ops::Deref for Running {
    type Target = std::process::Child;
    fn deref(&self) -> &std::process::Child {
        &self.0
    }
}

impl std::ops::DerefMut for Running {
    fn deref_mut(&mut self) -> &mut std::process::Child {
        &mut self.0
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // One that has ended is only waited for: it is never killed, as its number may be another's by then.
        if let Ok(None) = self.0.try_wait() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

/// A stand-in for a running `wb`: the program at `source` copied to `program`, written, closed and synced, then
/// started with `args` and no input. Where another thread of the test has forked while the file was open for
/// writing, the start fails with `ETXTBSY` ("text file busy"); it is tried again, a short wait between. It is ended
/// when it is dropped (`Running`).
pub fn stand_in(source: &str, program: &Path, args: &[&str]) -> Running {
    fs::copy(source, program).expect("the stand-in could not be copied");
    fs::File::open(program)
        .expect("the stand-in could not be opened")
        .sync_all()
        .expect("the stand-in could not be synced");
    for attempt in 0..100 {
        match Command::new(program).args(args).stdin(Stdio::null()).spawn() {
            Ok(child) => return Running(child),
            Err(error) if error.raw_os_error() == Some(26) && attempt < 99 => {
                std::thread::sleep(std::time::Duration::from_millis(50))
            }
            Err(error) => panic!("the stand-in for wb could not be started: {}", error),
        }
    }
    unreachable!()
}

/// Writes each of `messages` as a commit on the plan's ref of `issue`, `refs/watchbill/plans/<issue>` (#365), after the
/// one before,
/// with the tree of the commit before (empty for the first), signed with the key git signs with: a stamp or a marker as
/// `wb start` and `wb revert` write one (#236). Since #323 an unsigned one counts for nothing, so the repository signs
/// with Ada's key of the test, and has her line in `.watchbill/signers` where it has no list (`signing`). A message is a
/// first line such as `[stamp] reviewer round 1` and any lines after it. The ref is moved with no check of what it was.
pub fn stamps_on_ref(folder: &Path, issue: &str, messages: &[&str]) {
    signing(folder);
    commits_on_ref(folder, issue, messages, true, false);
}

/// As `stamps_on_ref`, and each message is the whole commit message as given: no line `issue:`, `job:` or `base:` is put
/// in, so that a test can write a commit that names another issue alone, or a base of another repository (#311).
pub fn stamps_on_ref_as_given(folder: &Path, issue: &str, messages: &[&str]) {
    signing(folder);
    commits_on_ref(folder, issue, messages, true, true);
}

/// As `stamps_on_ref`, and each commit unsigned: a stamp that counts for nothing (WB-BUILD-48, WB-TASK-58).
pub fn unsigned_stamps_on_ref(folder: &Path, issue: &str, messages: &[&str]) {
    commits_on_ref(folder, issue, messages, false, false);
}

fn commits_on_ref(folder: &Path, issue: &str, messages: &[&str], signed: bool, as_given: bool) {
    let full = format!("refs/watchbill/plans/{}", issue);
    let run = |args: &[&str], input: &[u8]| -> String {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .env_clear()
            .envs(env())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("git could not be started");
        child.stdin.take().unwrap().write_all(input).unwrap();
        let output = child.wait_with_output().expect("git could not be waited for");
        assert!(
            output.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    };
    let parent = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["rev-parse", "--verify", "-q", &full])
        .env_clear()
        .envs(env())
        .stderr(Stdio::null())
        .output()
        .expect("git could not be started");
    let mut parent =
        Some(String::from_utf8_lossy(&parent.stdout).trim().to_string()).filter(|commit| !commit.is_empty());
    for message in messages {
        let tree = match &parent {
            Some(commit) => run(&["rev-parse", &format!("{}^{{tree}}", commit)], b""),
            None => run(&["mktree"], b""),
        };
        let sign = if signed { "-S" } else { "--no-gpg-sign" };
        let mut args = vec![
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "commit-tree",
            sign,
            tree.as_str(),
        ];
        if let Some(commit) = &parent {
            args.push("-p");
            args.push(commit);
        }
        let mut body = if message.ends_with('\n') {
            message.to_string()
        } else {
            format!("{}\n", message)
        };
        // Every stamp and marker names its plan, as `wb` writes it since #362: a commit counts only on the ref of its
        // plan. A message that names it already, as `plan:` or as `issue:` of the stamps before #362, is left as it is.
        let named = format!("plan: {}", issue);
        let old = format!("issue: {}", issue);
        if !as_given && !body.lines().any(|line| line == named || line == old) {
            let (first, rest) = body.split_once('\n').unwrap_or((body.as_str(), ""));
            body = format!("{}\n{}\n{}", first, named, rest);
        }
        // And its job and its base (#324), as `wb` writes them: the hashes of the plan the commit before holds, `none`
        // where there is none, and the commit `HEAD` is at.
        if !as_given && !body.lines().any(|line| line.starts_with("job:")) {
            let ask = |args: &[String]| {
                Command::new("git")
                    .arg("-C")
                    .arg(folder)
                    .args(args)
                    .env_clear()
                    .envs(env())
                    .stderr(Stdio::null())
                    .output()
                    .expect("git could not be started")
            };
            let hashes: String = match &parent {
                Some(commit)
                    if ask(&["cat-file".to_string(), "-e".to_string(), format!("{}:removed", commit)])
                        .status
                        .success() =>
                {
                    String::new()
                }
                Some(commit) => {
                    // The plan's jobs since #521: the blobs under `jobs/`, in the order their intakes came in on the
                    // first-parent line.
                    let held = ask(&[
                        "ls-tree".to_string(),
                        "--name-only".to_string(),
                        format!("{}:jobs", commit),
                    ]);
                    let held = String::from_utf8_lossy(&held.stdout).to_string();
                    let log = ask(&[
                        "log".to_string(),
                        "--first-parent".to_string(),
                        "--reverse".to_string(),
                        "--format=%B".to_string(),
                        commit.clone(),
                    ]);
                    let mut order: Vec<String> = Vec::new();
                    for line in String::from_utf8_lossy(&log.stdout).lines() {
                        let hash = line
                            .strip_prefix("job ")
                            .map(|rest| rest.split(' ').next_back().unwrap_or(rest));
                        if let Some(hash) = hash {
                            if held.lines().any(|one| one == hash) && !order.iter().any(|one| one == hash) {
                                order.push(hash.to_string());
                            }
                        }
                    }
                    order.iter().map(|hash| format!("job: {}\n", hash)).collect()
                }
                None => String::new(),
            };
            let hashes = if hashes.is_empty() {
                "job: none\n".to_string()
            } else {
                hashes
            };
            let (first, rest) = body.split_once('\n').unwrap_or((body.as_str(), ""));
            body = format!("{}\n{}{}", first, hashes, rest);
        }
        if !as_given && !body.lines().any(|line| line.starts_with("base:")) {
            let head = Command::new("git")
                .arg("-C")
                .arg(folder)
                .args(["rev-parse", "--verify", "-q", "HEAD"])
                .env_clear()
                .envs(env())
                .output()
                .expect("git could not be started");
            let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
            let (first, rest) = body.split_once('\n').unwrap_or((body.as_str(), ""));
            body = format!("{}\nbase: {}\n{}", first, head, rest);
        }
        let commit = run(&args, body.as_bytes());
        run(&["update-ref", &full, &commit], b"");
        parent = Some(commit);
    }
}

/// Sends the pushes of `origin` to a bare repository beside the checkout `repo`, in the folder of the test, while its
/// fetch address stays as it is: `wb start` pushes the stamp to `origin` before the session (#236), and no push of a
/// test reaches the network. The bare repository's path.
pub fn push_beside(repo: &Path) -> PathBuf {
    let bare = repo
        .parent()
        .expect("the checkout is in a folder of the test")
        .join("origin.git");
    git(repo, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    git(repo, &["config", "remote.origin.pushurl", bare.to_str().unwrap()]);
    bare
}

/// The stamps and the markers among `lines`, first lines of comments as a test of an earlier revision gave them, put
/// where `wb` reads them since #236: as the commits on the plan's ref of `issue`, in their order, in place of what the ref
/// held. A line of another kind is left to the comments. `bodies` gives a whole message for a first line where it has
/// one (a planner's `time:`); a line with none is given a time long past, as a stamp whose time is not read stood.
pub fn stamps_from_lines(folder: &Path, issue: &str, lines: &[&str], bodies: &[&str]) {
    entries_from_lines(folder, issue, lines, bodies, false);
}

/// As `stamps_from_lines`, and the questions and the answers among `lines` too (`[questions] …`, `[answers] …`), each a
/// commit on the plan's ref in its place among the stamps and markers: where `wb` reads them since #659, which reads no
/// question or answer of the tracker. Ada's key must hold `answer` for an answer to count (`signing_as`).
pub fn thread_from_lines(folder: &Path, issue: &str, lines: &[&str], bodies: &[&str]) {
    entries_from_lines(folder, issue, lines, bodies, true);
}

fn entries_from_lines(folder: &Path, issue: &str, lines: &[&str], bodies: &[&str], thread: bool) {
    let asks = |line: &str| thread && (line.starts_with("[questions] ") || line.starts_with("[answers] "));
    let full = format!("refs/watchbill/plans/{}", issue);
    // The stamps and markers on the ref go; a plan's commits under them stay.
    let read = |args: &[&str]| {
        let run = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .env_clear()
            .envs(env())
            .stderr(Stdio::null())
            .output()
            .expect("git could not be started");
        Some(String::from_utf8_lossy(&run.stdout).trim().to_string())
            .filter(|out| run.status.success() && !out.is_empty())
    };
    // Since #404 the plan's file is a `[file]` commit on the ref too, with the tags of its acceptances on it: one among
    // the stamps is taken off with them, and put back after the new ones, its tags made again on it as they were.
    let mut files: Vec<(Vec<u8>, Vec<(String, Vec<u8>)>)> = Vec::new();
    while let Some(tip) = read(&["rev-parse", "--verify", "-q", &full]) {
        let first = read(&["log", "-1", "--format=%s", &tip]).unwrap_or_default();
        if first.starts_with("[file] ") {
            let bytes = git_with(folder, &["cat-file", "blob", &format!("{}:file.yml", tip)], &[], b"").stdout;
            let listed = read(&[
                "for-each-ref",
                "--format=%(refname)",
                "--points-at",
                &tip,
                &format!("refs/tags/watchbill/accept/{}/", issue),
            ])
            .unwrap_or_default();
            let tags = listed
                .lines()
                .map(|tag| {
                    let raw = git_with(folder, &["cat-file", "tag", tag], &[], b"").stdout;
                    let raw = String::from_utf8_lossy(&raw).to_string();
                    let message = raw.split_once("\n\n").map(|(_, rest)| rest).unwrap_or("");
                    let message = message.split("-----BEGIN ").next().unwrap_or("");
                    (tag.to_string(), message.as_bytes().to_vec())
                })
                .collect();
            files.insert(0, (bytes, tags));
        } else if !first.starts_with("[stamp] ") && !first.starts_with("[revert] ") && !asks(&first) {
            break;
        }
        match read(&["rev-parse", "--verify", "-q", &format!("{}^", tip)]) {
            Some(parent) => git(folder, &["update-ref", &full, &parent]),
            None => git(folder, &["update-ref", "-d", &full]),
        }
    }
    let is_entry = |line: &str| line.starts_with("[stamp] ") || line.starts_with("[revert] ") || asks(line);
    let messages: Vec<String> = lines
        .iter()
        .filter(|line| is_entry(line))
        .map(|line| {
            bodies
                .iter()
                .find(|body| body.split('\n').next() == Some(*line))
                .map_or_else(
                    || format!("{}\ntime: 2000-01-01T00:00:00Z\n", line),
                    |body| body.to_string(),
                )
        })
        .collect();
    let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
    stamps_on_ref(folder, issue, &messages);
    for (bytes, tags) in files {
        let commit = file_on_ref(folder, issue, &String::from_utf8_lossy(&bytes));
        for (tag, message) in tags {
            let short = tag.strip_prefix("refs/tags/").unwrap_or(&tag);
            let run = git_with(
                folder,
                &["tag", "-s", "-f", "--cleanup=verbatim", "-F", "-", short, &commit],
                &[],
                &message,
            );
            assert!(
                run.status.success(),
                "git tag: {}",
                String::from_utf8_lossy(&run.stderr)
            );
        }
    }
}

/// The output of git in `folder` with `envs` beside those of `env`, and `input` on standard input.
pub fn git_with(folder: &Path, args: &[&str], envs: &[(&str, &str)], input: &[u8]) -> Output {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(env())
        .envs(envs.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("git could not be started");
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().expect("git could not be waited for")
}

/// What git printed in `folder`, trimmed, where it ended with 0.
pub fn git_text(folder: &Path, args: &[&str]) -> Option<String> {
    let run = git_with(folder, args, &[], b"");
    run.status
        .success()
        .then(|| String::from_utf8_lossy(&run.stdout).trim().to_string())
}

/// The folder of the keys of a test of the repository `folder`: in its `.git`, so that it goes with the repository and
/// is never committed. Beside the keys, a home of its own, which every run of `ssh-keygen` for them is given.
fn keys_folder(folder: &Path) -> PathBuf {
    let git_dir = git_text(folder, &["rev-parse", "--absolute-git-dir"]).expect("the repository has no git folder");
    let keys = PathBuf::from(git_dir).join("wb-test-keys");
    fs::create_dir_all(keys.join("home")).expect("the folder of the keys could not be made");
    keys
}

/// The private key `name` of a test of the repository `folder`, made the first time it is asked for, by an
/// `ssh-keygen` with a home of its own and no ssh agent: no person's key, agent or config is read or touched.
pub fn test_key(folder: &Path, name: &str) -> PathBuf {
    let keys = keys_folder(folder);
    let path = keys.join(name);
    if !path.exists() {
        let home = keys.join("home");
        let run = Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
            .arg(&path)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .stdin(Stdio::null())
            .output()
            .expect("ssh-keygen could not be started");
        assert!(
            run.status.success(),
            "ssh-keygen: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    path
}

/// The public key of `test_key`, as `<type> <base64>`.
pub fn test_public(folder: &Path, name: &str) -> String {
    let key = test_key(folder, name);
    let line = read(&PathBuf::from(format!("{}.pub", key.display())));
    line.split_whitespace().take(2).collect::<Vec<_>>().join(" ")
}

/// Ada's line of `.watchbill/signers`, with the roles `accept` and `start`.
pub fn ada_line(folder: &Path) -> String {
    ada_line_with(folder, "accept,start")
}

/// Ada's line of `.watchbill/signers` with the roles given, as `accept,start,answer` (#238).
pub fn ada_line_with(folder: &Path, roles: &str) -> String {
    format!("ada@example.org roles=\"{}\" {}\n", roles, test_public(folder, "ada"))
}

/// Writes `.watchbill/signers` with Ada's line in the working tree alone, as a person writes it after `wb init`:
/// `wb check` holds only where it is there (#323).
pub fn put_signers(folder: &Path) {
    put(folder, ".watchbill/signers", &ada_line(folder));
}

/// The default branch as `wb` finds it: `refs/remotes/origin/HEAD`, else `origin/main`, `main`, `origin/master`, `master`.
pub fn default_branch(folder: &Path) -> Option<String> {
    let exists = |full: &str| {
        git_text(
            folder,
            &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
        )
        .is_some()
    };
    if let Some(target) = git_text(folder, &["symbolic-ref", "-q", "refs/remotes/origin/HEAD"])
        .filter(|target| !target.is_empty() && exists(target))
    {
        return Some(target);
    }
    [
        "refs/remotes/origin/main",
        "refs/heads/main",
        "refs/remotes/origin/master",
        "refs/heads/master",
    ]
    .iter()
    .find(|full| exists(full))
    .map(|full| full.to_string())
}

/// Signs with Ada's key of the test from now on, as git's config of the repository: `gpg.format` ssh, `user.signingkey`
/// her key, and `gpg.ssh.program` a wrapper that runs `ssh-keygen` with the home of the keys and no ssh agent; and,
/// as the default branch holds no `.watchbill/signers` (#323), commits one there with Ada's line alone: in the checkout
/// where that branch is checked out (or no branch is there yet), else onto the branch's ref, the checkout left as it
/// is. Where the default branch holds a list, it is the test's own, and nothing is done.
pub fn signing(folder: &Path) {
    signing_as(folder, "accept,start");
}

/// As `signing`, with Ada's line holding the roles given: `accept,start,answer` for a test of the answers (#238).
pub fn signing_as(folder: &Path, roles: &str) {
    let key = test_key(folder, "ada");
    let keys = keys_folder(folder);
    let program = keys.join("ssh-keygen");
    if !program.exists() {
        let home = keys.join("home");
        let quoted = |path: &Path| format!("'{}'", path.display().to_string().replace('\'', "'\\''"));
        let body = format!(
            "#!/bin/sh\nunset SSH_AUTH_SOCK SSH_AGENT_PID\nHOME={}\nXDG_CONFIG_HOME={}\nexport HOME XDG_CONFIG_HOME\nexec ssh-keygen \"$@\"\n",
            quoted(&home),
            quoted(&home.join(".config"))
        );
        fs::write(&program, body).expect("the wrapper of ssh-keygen could not be written");
        fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .expect("the wrapper could not be made a program");
    }
    // The repository signs with a key of the test in any case (the review of #325, note 5), never by the person's
    // config: with Ada's key here, unless the test set a key of its own in the repository's config.
    if git_text(folder, &["config", "--local", "--get", "user.signingkey"]).is_none() {
        git(folder, &["config", "gpg.format", "ssh"]);
        git(folder, &["config", "user.signingkey", key.to_str().unwrap()]);
        git(folder, &["config", "gpg.ssh.program", program.to_str().unwrap()]);
    }
    // A list that is there is the test's own: it is not changed.
    let default = default_branch(folder);
    if let Some(default) = &default {
        if git_text(folder, &["cat-file", "-e", &format!("{}:.watchbill/signers", default)]).is_some() {
            return;
        }
    }
    let line = ada_line_with(folder, roles);
    let head = git_text(folder, &["symbolic-ref", "-q", "HEAD"]);
    let identity = [
        "-c",
        "user.name=Ada Lovelace",
        "-c",
        "user.email=ada@example.org",
        "-c",
        "commit.gpgsign=false",
    ];
    // The checkout's commit where it is that of the default branch (as after a clone): the list is committed in the
    // checkout, and the default branch moved along with it.
    let commit_of = |name: &str| {
        git_text(
            folder,
            &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", name)],
        )
    };
    let along = match (&default, &head) {
        (Some(default), Some(head))
            if default != head && commit_of(default).is_some() && commit_of(default) == commit_of(head) =>
        {
            Some(default.clone())
        }
        _ => None,
    };
    if let Some(default) = along {
        let old = commit_of(&default).unwrap();
        put(folder, ".watchbill/signers", &line);
        git(folder, &["add", "--", ".watchbill/signers"]);
        let mut args: Vec<&str> = identity.to_vec();
        args.extend(["commit", "-q", "-m", "The project's keys", "--", ".watchbill/signers"]);
        git(folder, &args);
        let new = commit_of("HEAD").unwrap();
        git(folder, &["update-ref", &default, &new, &old]);
        return;
    }
    match default {
        Some(default) if head.as_deref() != Some(default.as_str()) => {
            let blob = String::from_utf8_lossy(
                &git_with(folder, &["hash-object", "-w", "--stdin"], &[], line.as_bytes()).stdout,
            )
            .trim()
            .to_string();
            let index = keys.join("index");
            let index = index.to_str().unwrap();
            let with_index = |args: &[&str]| {
                let run = git_with(folder, args, &[("GIT_INDEX_FILE", index)], b"");
                assert!(
                    run.status.success(),
                    "git {:?}: {}",
                    args,
                    String::from_utf8_lossy(&run.stderr)
                );
                String::from_utf8_lossy(&run.stdout).trim().to_string()
            };
            with_index(&["read-tree", &default]);
            with_index(&[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("100644,{},.watchbill/signers", blob),
            ]);
            let tree = with_index(&["write-tree"]);
            let _ = fs::remove_file(index);
            let mut args: Vec<&str> = identity.to_vec();
            args.extend([
                "commit-tree",
                "--no-gpg-sign",
                tree.as_str(),
                "-p",
                default.as_str(),
                "-m",
                "The project's keys",
            ]);
            let commit = git_text(folder, &args).expect("the commit of the keys could not be made");
            git(folder, &["update-ref", &default, &commit]);
        }
        _ => {
            put(folder, ".watchbill/signers", &line);
            git(folder, &["add", "--", ".watchbill/signers"]);
            let mut args: Vec<&str> = identity.to_vec();
            args.extend(["commit", "-q", "-m", "The project's keys", "--", ".watchbill/signers"]);
            git(folder, &args);
        }
    }
}

/// The signed tag of the acceptance `.watchbill/plans/<issue>.accepted` that a test wrote by hand, as `wb accept`
/// makes it (#235): since #404 the plan's file the test wrote is put on the plan's ref (`file_on_ref`) and the tag is on
/// that commit, signed with the key git signs with (`signing`, which this runs first). Since #323 an acceptance with no
/// tag counts for nothing.
pub fn sign_acceptance(folder: &Path, issue: &str) {
    signing(folder);
    let file = read(&folder.join(format!(".watchbill/plans/{}.yml", issue)));
    let body = read(&folder.join(format!(".watchbill/plans/{}.accepted", issue)));
    // Since #404 the file is read from the plan's ref and its tag is on the commit there that holds it: the file the test
    // wrote is put there, and the `.accepted` it wrote gives the tag's lines alone.
    let commit = file_on_ref(folder, issue, &file);
    let tag = watchbill::signers::tag_of(watchbill::signers::ACCEPT_TAGS, issue, body.as_bytes());
    let message = watchbill::signers::file_message(issue, &body, &[]);
    let short = tag.strip_prefix("refs/tags/").unwrap();
    let run = git_with(
        folder,
        &["tag", "-s", "-f", "--cleanup=verbatim", "-F", "-", short, &commit],
        &[],
        message.as_bytes(),
    );
    assert!(
        run.status.success(),
        "git tag: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// git in `folder` with the environment `vars` alone and `input` on standard input: what it printed, without the line
/// breaks at its end, where it ended with 0.
pub fn git_in_env(folder: &Path, vars: &[(String, String)], args: &[&str], input: &[u8]) -> Option<String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(vars.iter().cloned())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("git could not be started");
    let _ = child.stdin.take().unwrap().write_all(input);
    let run = child.wait_with_output().expect("git could not be waited for");
    run.status
        .success()
        .then(|| String::from_utf8_lossy(&run.stdout).trim_end_matches('\n').to_string())
}

/// A plan as `wb plan add <name> -m <message>` of 0.12.0 wrote it (#234, #290), which no command writes since #364 and no
/// command reads since #365: the ref `refs/watchbill/<name>`, a commit signed with the key git signs with, whose tree
/// holds `job.yml` and the text under `sources/<hash>`. Other text under a name that is there is a commit after the one before, every ref of it
/// moved; a ref that holds stamps and no job gets the job after them; text that is a job of another plan, not removed,
/// gives that plan the name too; the same text again changes nothing. git runs in `folder` with the tests' environment.
pub fn plan_of_0_12(folder: &Path, name: &str, message: &str) {
    plan_of_0_12_from(folder, name, message, "none");
}

/// As `plan_of_0_12`, with the source given, as `--source` or `--from` of 0.12.0 gave it.
pub fn plan_of_0_12_from(folder: &Path, name: &str, message: &str, source: &str) {
    let run = |args: &[&str], input: &[u8]| -> Option<String> {
        let run = git_with(folder, args, &[], input);
        run.status
            .success()
            .then(|| String::from_utf8_lossy(&run.stdout).trim_end_matches('\n').to_string())
    };
    plan_of_0_12_by(&run, folder, name, message, source);
}

/// As `plan_of_0_12_from`, with git run by `run`, which gives what git printed where it ended with 0: a test whose git
/// runs with an environment of its own gives its own.
pub fn plan_of_0_12_by(
    run: &dyn Fn(&[&str], &[u8]) -> Option<String>,
    folder: &Path,
    name: &str,
    message: &str,
    source: &str,
) {
    let must =
        |args: &[&str], input: &[u8]| -> String { run(args, input).unwrap_or_else(|| panic!("git {:?} failed", args)) };
    let yaml = |value: &str| watchbill::init::yaml_value(value);
    let text = format!("{}\n", message.trim_end());
    let hash = must(&["hash-object", "-w", "--stdin"], text.as_bytes());
    let full = format!("refs/watchbill/{}", name);
    let level = fs::read_to_string(config(folder))
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.strip_prefix("confidentiality: ").map(str::to_string))
        .unwrap_or_else(|| "confidential".to_string());
    let by = format!(
        "{} <{}>",
        must(&["config", "user.name"], b""),
        must(&["config", "user.email"], b"")
    );
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let entry = format!(
        "  - hash: {}\n    text: kept\n    source: {}\n    level: {}\n    by: {}\n    time: {}\n",
        yaml(&hash),
        yaml(source),
        yaml(&level),
        yaml(&by),
        yaml(&watchbill::prompt::utc(seconds))
    );
    let head = "# A job of Watchbill, written by `wb plan add` (docs/revision.md, point 15).\n";
    let new_yml = format!(
        "{}name: {}\nnames:\n  - {}\nsources:\n{}",
        head,
        yaml(name),
        yaml(name),
        entry
    );
    let tree_of = |commit: &str, leave: &[&str]| -> Vec<String> {
        must(&["ls-tree", &format!("{}^{{tree}}", commit)], b"")
            .lines()
            .filter(|line| !leave.iter().any(|name| line.ends_with(&format!("\t{}", name))))
            .map(str::to_string)
            .collect()
    };
    let mktree = |entries: &[String]| -> String {
        let input: String = entries.iter().map(|entry| format!("{}\n", entry)).collect();
        must(&["mktree"], input.as_bytes())
    };
    let sources_of = |commit: Option<&str>| -> Vec<String> {
        let mut texts: Vec<String> = commit
            .and_then(|commit| run(&["ls-tree", &format!("{}:sources", commit)], b""))
            .map(|listed| listed.lines().map(str::to_string).collect())
            .unwrap_or_default();
        texts.push(format!("100644 blob {}\t{}", hash, hash));
        texts
    };
    // The commit after `parent`, of the tree `top` with `yml`: the refs that point at `parent` are moved to it, and
    // `made` is made at it.
    let write = |parent: Option<&str>, mut top: Vec<String>, yml: &str, message: &str, made: Option<&str>| {
        let blob = must(&["hash-object", "-w", "--stdin"], yml.as_bytes());
        top.push(format!("100644 blob {}\tjob.yml", blob));
        let tree = mktree(&top);
        let mut args = vec!["commit-tree", "-S", tree.as_str()];
        if let Some(parent) = parent {
            args.push("-p");
            args.push(parent);
        }
        let commit = must(&args, message.as_bytes());
        let mut lines = String::new();
        if let Some(parent) = parent {
            let at = must(
                &[
                    "for-each-ref",
                    "--points-at",
                    parent,
                    "--format=%(refname)",
                    "refs/watchbill/",
                ],
                b"",
            );
            for moved in at.lines().filter(|moved| !moved.starts_with("refs/watchbill/jobs/")) {
                lines.push_str(&format!("update {} {} {}\n", moved, commit, parent));
            }
        }
        if let Some(made) = made {
            lines.push_str(&format!("create {} {}\n", made, commit));
        }
        must(&["update-ref", "--stdin"], lines.as_bytes());
    };
    let source_message = format!("plan add {}\n\nsource {}\n", name, hash);
    if let Some(tip) = run(&["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)], b"") {
        match run(&["cat-file", "blob", &format!("{}:job.yml", tip)], b"") {
            Some(old) => {
                if old.contains(&format!("hash: {}\n", yaml(&hash))) {
                    return;
                }
                let mut top = tree_of(&tip, &["job.yml", "sources"]);
                top.push(format!("040000 tree {}\tsources", mktree(&sources_of(Some(&tip)))));
                write(Some(&tip), top, &format!("{}\n{}", old, entry), &source_message, None);
            }
            None => {
                let mut top = tree_of(&tip, &[]);
                top.push(format!("040000 tree {}\tsources", mktree(&sources_of(None))));
                write(Some(&tip), top, &new_yml, &source_message, None);
            }
        }
        return;
    }
    let listed = must(&["for-each-ref", "--format=%(objectname)", "refs/watchbill/"], b"");
    for object in listed.lines() {
        let Some(old) = run(&["cat-file", "blob", &format!("{}:job.yml", object)], b"") else {
            continue;
        };
        let removed = run(&["cat-file", "-e", &format!("{}:removed", object)], b"").is_some();
        if removed || !old.contains(&format!("hash: {}\n", yaml(&hash))) || !old.contains("\nnames:\n") {
            continue;
        }
        let yml = format!(
            "{}\n",
            old.replacen("sources:\n", &format!("  - {}\nsources:\n", yaml(name)), 1)
        );
        let message = format!("plan add {}\n\nname {} for the job {}\n", name, name, hash);
        write(Some(object), tree_of(object, &["job.yml"]), &yml, &message, Some(&full));
        return;
    }
    let top = vec![format!("040000 tree {}\tsources", mktree(&sources_of(None)))];
    write(None, top, &new_yml, &source_message, Some(&full));
}

/// A plan of `name` as `wb plan -b <name> -m <message>` writes it since #521, with a job of the text `message` after the
/// jobs it holds: the plan whose first commit holds `name` as its trailer `Name:`, or a new one, whose ref is
/// `refs/watchbill/plans/<the hash of its first commit>`; each intake a commit signed with the key git signs with, whose
/// tree holds the text of each job under `jobs/<hash>`, with the trailers `Source:`, `Level:` and, for `--from`, `From:`.
/// The text is a blob of the repository, and no ref of the job is written. The same text again changes nothing. git
/// runs in `folder` with the tests' environment. The plan's hash.
pub fn plan_named(folder: &Path, name: &str, message: &str) -> String {
    plan_named_from(folder, name, message, "none")
}

/// As `plan_named`, with the source of the job given, as `wb plan -b --source` or `--from` gives it.
pub fn plan_named_from(folder: &Path, name: &str, message: &str, source: &str) -> String {
    let run = |args: &[&str], input: &[u8]| -> Option<String> {
        let run = git_with(folder, args, &[], input);
        run.status
            .success()
            .then(|| String::from_utf8_lossy(&run.stdout).trim_end_matches('\n').to_string())
    };
    plan_named_by(&run, folder, name, message, source)
}

/// As `plan_named_from`, with git run by `run`, which gives what git printed where it ended with 0: a test whose git
/// runs with an environment of its own gives its own.
pub fn plan_named_by(
    run: &dyn Fn(&[&str], &[u8]) -> Option<String>,
    folder: &Path,
    name: &str,
    message: &str,
    source: &str,
) -> String {
    plan_named_with(run, folder, name, message, source, None)
}

/// As `plan_named`, with a job taken in by `wb plan -b --from <adapter> <number>` (#365): its source and its record `from:`
/// are `from`, as `wb plan -b --from` writes them.
pub fn plan_named_from_tracker(folder: &Path, name: &str, message: &str, from: &str) -> String {
    let run = |args: &[&str], input: &[u8]| -> Option<String> {
        let run = git_with(folder, args, &[], input);
        run.status
            .success()
            .then(|| String::from_utf8_lossy(&run.stdout).trim_end_matches('\n').to_string())
    };
    plan_named_with(&run, folder, name, message, from, Some(from))
}

fn plan_named_with(
    run: &dyn Fn(&[&str], &[u8]) -> Option<String>,
    folder: &Path,
    name: &str,
    message: &str,
    source: &str,
    from: Option<&str>,
) -> String {
    let must =
        |args: &[&str], input: &[u8]| -> String { run(args, input).unwrap_or_else(|| panic!("git {:?} failed", args)) };
    let text = format!("{}\n", message.trim_end());
    let hash = must(&["hash-object", "-w", "--stdin"], text.as_bytes());
    let level = fs::read_to_string(config(folder))
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.strip_prefix("confidentiality: ").map(str::to_string))
        .unwrap_or_else(|| "confidential".to_string());
    // The plan whose first commit names `name`: the ref named by the hash of the first commit of its line.
    let plan = run(&["for-each-ref", "--format=%(refname)", "refs/watchbill/plans/"], b"")
        .unwrap_or_default()
        .lines()
        .filter_map(|full| full.strip_prefix("refs/watchbill/plans/"))
        .find(|plan| {
            let full = format!("refs/watchbill/plans/{}", plan);
            let first = run(&["rev-list", "--first-parent", "--max-parents=0", &full], b"").unwrap_or_default();
            let named = run(&["log", "-1", "--format=%(trailers:key=Name,valueonly)", plan], b"").unwrap_or_default();
            first == *plan && named.trim() == name
        })
        .map(str::to_string);
    let tip = plan.as_deref().and_then(|plan| {
        run(
            &[
                "rev-parse",
                "--verify",
                "-q",
                &format!("refs/watchbill/plans/{}^{{commit}}", plan),
            ],
            b"",
        )
    });
    let mut texts: Vec<String> = tip
        .as_deref()
        .and_then(|tip| run(&["ls-tree", &format!("{}:jobs", tip)], b""))
        .map(|listed| listed.lines().map(str::to_string).collect())
        .unwrap_or_default();
    if let Some(plan) = &plan {
        if texts.iter().any(|entry| entry.ends_with(&format!("\t{}", hash))) {
            return plan.clone();
        }
    }
    let mut top: Vec<String> = match &tip {
        Some(tip) => must(&["ls-tree", &format!("{}^{{tree}}", tip)], b"")
            .lines()
            .filter(|line| !line.ends_with("\tjobs") && !line.ends_with("\tremoved"))
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    };
    texts.push(format!("100644 blob {}\t{}", hash, hash));
    let mktree = |entries: &[String]| -> String {
        let input: String = entries.iter().map(|entry| format!("{}\n", entry)).collect();
        must(&["mktree"], input.as_bytes())
    };
    top.push(format!("040000 tree {}\tjobs", mktree(&texts)));
    let tree = mktree(&top);
    let trailers = match from {
        Some(from) => format!("Source: none\nLevel: {}\nFrom: {}\n", level, from),
        None => format!("Source: {}\nLevel: {}\n", source, level),
    };
    let message = match &plan {
        Some(plan) => format!("plan add {}\n\njob {}\n\n{}", plan, hash, trailers),
        None => format!("plan add new\n\njob {}\n\nName: {}\n{}", hash, name, trailers),
    };
    let mut args = vec!["commit-tree", "-S", tree.as_str()];
    if let Some(tip) = &tip {
        args.push("-p");
        args.push(tip);
    }
    let commit = must(&args, message.as_bytes());
    let plan = plan.unwrap_or_else(|| commit.clone());
    let full = format!("refs/watchbill/plans/{}", plan);
    let line = match &tip {
        Some(tip) => format!("update {} {} {}\n", full, commit, tip),
        None => format!("create {} {}\n", full, commit),
    };
    must(&["update-ref", "--stdin"], line.as_bytes());
    plan
}

/// The hash of the plan whose first commit names `name` by its trailer `Name:`, as `wb plan -b <name>` writes it
/// (#521): the name of its ref under `refs/watchbill/plans/`. It panics where not one plan is so named.
pub fn plan_hash_of(folder: &Path, name: &str) -> String {
    let refs = git_text(
        folder,
        &["for-each-ref", "--format=%(refname)", "refs/watchbill/plans/"],
    )
    .unwrap_or_default();
    let named: Vec<String> = refs
        .lines()
        .filter_map(|full| full.strip_prefix("refs/watchbill/plans/"))
        .filter(|plan| {
            let full = format!("refs/watchbill/plans/{}", plan);
            let first = git_text(folder, &["rev-list", "--first-parent", "--max-parents=0", &full]).unwrap_or_default();
            let named =
                git_text(folder, &["log", "-1", "--format=%(trailers:key=Name,valueonly)", plan]).unwrap_or_default();
            first == *plan && named.trim() == name
        })
        .map(str::to_string)
        .collect();
    assert_eq!(
        named.len(),
        1,
        "not one plan named {}: {:?}; the refs: {}",
        name,
        named,
        refs
    );
    named[0].clone()
}

/// A planner round on the plan of `name`, its hash (#365, #521), where its ref holds a plan of `wb plan`: a `[stamp] planner round 1`
/// whose `job:` lines are the jobs the plan holds now and whose `time:` is long past, signed with the key git signs
/// with, as `wb start planner` writes it. A plan's file is accepted only where the last planner round read every job of
/// the plan as it is now. The round ended, so its end follows it, as a round leaves it (`end_of_last_stamp`, #718).
/// Where the ref holds no plan, nothing is written.
pub fn planner_read(folder: &Path, name: &str) {
    let held = git_with(
        folder,
        &["cat-file", "-e", &format!("refs/watchbill/plans/{}:jobs", name)],
        &[],
        b"",
    );
    if !held.status.success() {
        return;
    }
    commits_on_ref(
        folder,
        name,
        &["[stamp] planner round 1\nrole: planner\ntime: 2000-01-01T00:00:00Z\n"],
        true,
        false,
    );
    end_of_last_stamp(folder, name);
}

/// The end that a round `wb start` ran leaves after its stamp (#366, #415, #680), written on the plan's ref of `plan`
/// after its last stamp where that stamp has none yet: `[end] <the stamp's hash>`, the lines `plan:`, `job:` and
/// `base:` that `commits_on_ref` puts in, then `end: completed` and `seconds: 0`, signed with the key git signs with. It
/// names no branch and no head, as the end of a round whose view is kept. Since #718 a start is refused while the last
/// stamp on the ref has no end (WB-BUILD-424, WB-BUILD-425): a test whose last stamp stands for a round that ended gives
/// it this end. Where the ref holds no stamp, or its last stamp has its end, nothing is written.
pub fn end_of_last_stamp(folder: &Path, plan: &str) {
    let full = format!("refs/watchbill/plans/{}", plan);
    let log = git_text(folder, &["log", "--first-parent", "--format=%H %s", &full]).unwrap_or_default();
    let mut ended: Vec<&str> = Vec::new();
    for line in log.lines() {
        let (hash, first) = line.split_once(' ').unwrap_or((line, ""));
        // `%s` joins the lines of a first paragraph: the stamp's hash is the first word after `[end] `.
        if let Some(stamp) = first.strip_prefix("[end] ") {
            ended.push(stamp.split(' ').next().unwrap_or(stamp));
        } else if first.starts_with("[stamp] ") {
            if !ended.contains(&hash) {
                let end = format!("[end] {}\nend: completed\nseconds: 0\n", hash);
                commits_on_ref(folder, plan, &[&end], true, false);
            }
            return;
        }
    }
}

/// A session on the plan's ref of `plan` as `wb start` leaves it since #366: its stamp, the first line `stamp` and any
/// lines after it, then its end, `[end] <the stamp's hash>` with the branch it left and the head of that branch, as
/// `stamps_on_ref` writes them. The stamp's commit, by which `wb checkout` names the session.
pub fn session_on_ref(folder: &Path, plan: &str, stamp: &str, branch: &str, head: &str) -> String {
    stamps_on_ref(folder, plan, &[stamp]);
    let full = format!("refs/watchbill/plans/{}", plan);
    let hash = git_text(folder, &["rev-parse", &full]).expect("the stamp is on the plan's ref");
    stamps_on_ref(
        folder,
        plan,
        &[&format!("[end] {}\nbranch: {}\nhead: {}\n", hash, branch, head)],
    );
    hash
}

/// A stamp on the plan's ref of `plan` with no end after it, as a session of 0.12.0 left it: its commit.
pub fn stamp_with_no_end(folder: &Path, plan: &str, stamp: &str) -> String {
    stamps_on_ref(folder, plan, &[stamp]);
    git_text(folder, &["rev-parse", &format!("refs/watchbill/plans/{}", plan)]).expect("the stamp is on the plan's ref")
}

/// The usage of one command alone: the usage lines of `wb help <command>`, up to the first empty line.
/// This is what an error of the command prints after its message (#363).
pub fn usage_alone(command: &str) -> String {
    let help = watchbill::layout::help_of(command, watchbill::USAGE).unwrap();
    help.split_inclusive('\n').take_while(|line| *line != "\n").collect()
}
