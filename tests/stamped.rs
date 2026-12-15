//! A stamp is a signed commit on the plan's ref, and its push is the lock (#236; `docs/revision.md`, points 12 and 15).
//!
//! Each test makes its repository, its stand-ins and, where it signs, its own SSH keys, in folders of its own: `HOME`,
//! `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point at a home folder of the test, and no ssh agent is handed on, so no
//! person's key, agent or git config is ever read or touched. `wb start`, `wb prompt` and `wb plan`, which `wb` as a
//! program runs only with the organisation's file of `/etc` and at a terminal, run in a child of this test binary with
//! that same environment. The remote, where there is one, is a bare repository in a folder of the test: never the
//! network. The patterns of `watchbill.yml` are stand-ins that write what they were given in a folder of the test.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SIGNERS: &str = ".watchbill/signers";

/// The options `wb prompt` of a role needs beside the issue.
const REST: [&str; 8] = [
    "--branch",
    "plan-54",
    "--issue_address",
    "tracker 54",
    "--change",
    "34",
    "--change_address",
    "server 34",
];

/// The organisation's file: `stand-in` has `start`, with the folder of the stand-ins bound writable.
const ORG: &str = "levels: [public, internal, confidential]
runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
    start: ['{log}/start.sh', '{model}', '{effort}', '{prompt}']
    reach: []
    binds: [{writable: '{log}'}]
default: stand-in
";

/// A repository of a test, the folder of its stand-ins, the home folder its git and `wb` run in, and the
/// organisation's file.
struct Bench {
    repo: Folder,
    log: Folder,
    home: Folder,
    org: PathBuf,
    _org: Folder,
    _origin: Option<Folder>,
    /// The hash of the plan of `wb plan -b 54` once `plan` has written it, which names the plan since #521; until then
    /// the bench works on the issue 54.
    plan: std::cell::OnceCell<String>,
}

/// The environment of a test: that of `common::env`, with the home, git's config and the ssh agent of the test's own.
fn env_in(home: &Path) -> Vec<(String, String)> {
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
    let at = |below: &str| home.join(below).display().to_string();
    vars.push(("HOME".to_string(), home.display().to_string()));
    vars.push(("XDG_CONFIG_HOME".to_string(), at(".config")));
    vars.push(("GIT_CONFIG_GLOBAL".to_string(), at(".gitconfig")));
    vars.push(("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()));
    vars.push(("GNUPGHOME".to_string(), at(".gnupg")));
    vars
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The variables that make this test binary, run as a child, the runner of one command of `wb` (`Bench::child`).
const CHILD_COMMAND: &str = "WB_STAMPED_CHILD_COMMAND";
const CHILD_WORDS: &str = "WB_STAMPED_CHILD_WORDS";
const CHILD_ORG: &str = "WB_STAMPED_CHILD_ORG";
const CHILD_SAID: &str = "WB_STAMPED_CHILD_SAID";
const CHILD_TEST: &str = "a_helper_that_runs_wb_for_the_stamp_tests_and_checks_nothing";

/// The child: one command of `wb` in the folder it was started in, what it wrote in the file `CHILD_SAID` (standard
/// output, a line `--`, standard error), and its status as the status of the process. Run alone, it checks nothing.
#[test]
fn a_helper_that_runs_wb_for_the_stamp_tests_and_checks_nothing() {
    let (Ok(command), Ok(words), Ok(org), Ok(said)) = (
        std::env::var(CHILD_COMMAND),
        std::env::var(CHILD_WORDS),
        std::env::var(CHILD_ORG),
        std::env::var(CHILD_SAID),
    ) else {
        return;
    };
    let words: Vec<String> = words.split('\u{1f}').map(str::to_string).collect();
    let folder = std::env::current_dir().unwrap();
    let org = PathBuf::from(org);
    let run = match command.as_str() {
        "start" => {
            let state = folder_named("state");
            let args: Vec<&str> = std::iter::once("start")
                .chain(words.iter().map(String::as_str))
                .collect();
            start_in(&folder, &org, true, Some(&state.path), &args)
        }
        "prompt" => {
            let args: Vec<&str> = words.iter().map(String::as_str).collect();
            prompt_with(&folder, &org, &args)
        }
        _ => {
            use std::os::unix::process::ExitStatusExt;
            let words: Vec<OsString> = words.iter().map(OsString::from).collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = watchbill::plan_on(&words, &folder, &org, &mut out, &mut err);
            Output {
                status: std::process::ExitStatus::from_raw(code << 8),
                stdout: out,
                stderr: err,
            }
        }
    };
    fs::write(said, format!("{}--\n{}", text(&run.stdout), text(&run.stderr))).unwrap();
    std::process::exit(run.status.code().unwrap_or(-1));
}

/// What a child said: its status, its standard output and its standard error.
struct Said {
    code: i32,
    out: String,
    err: String,
}

impl Bench {
    fn run_in(&self, program: &str, args: &[&str], dir: &Path) -> Output {
        Command::new(program)
            .args(args)
            .current_dir(dir)
            .env_clear()
            .envs(env_in(&self.home.path))
            .stdin(Stdio::null())
            .output()
            .expect("a program could not be started")
    }

    /// git in `dir`, which must end with 0; what it printed.
    fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let run = self.run_in("git", args, dir);
        assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
        text(&run.stdout)
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.repo.path, args)
    }

    /// `wb` as the program, in the repository.
    fn wb(&self, args: &[&str]) -> Output {
        self.run_in(env!("CARGO_BIN_EXE_wb"), args, &self.repo.path)
    }

    /// One command of `wb` in a child of this test binary, in `dir`, with the bench's home and organisation's file.
    fn child_in(&self, dir: &Path, command: &str, args: &[&str]) -> Said {
        let said = self.home.path.join(format!("said-{}", std::process::id()));
        let _ = fs::remove_file(&said);
        let run = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD_TEST, "--test-threads=1", "--quiet", "--nocapture"])
            .current_dir(dir)
            .env_clear()
            .envs(env_in(&self.home.path))
            .env(CHILD_COMMAND, command)
            .env(CHILD_WORDS, args.join("\u{1f}"))
            .env(CHILD_ORG, &self.org)
            .env(CHILD_SAID, &said)
            .stdin(Stdio::null())
            .output()
            .expect("the test binary could not be started");
        let written = fs::read_to_string(&said)
            .unwrap_or_else(|_| format!("--\nthe child said nothing: {}{}", text(&run.stdout), text(&run.stderr)));
        let (out, err) = written.split_once("--\n").unwrap_or(("", &written));
        Said {
            code: run.status.code().unwrap_or(-1),
            out: out.to_string(),
            err: err.to_string(),
        }
    }

    fn start(&self, args: &[&str]) -> Said {
        self.child_in(&self.repo.path, "start", args)
    }

    fn prompt(&self, args: &[&str]) -> Said {
        self.child_in(&self.repo.path, "prompt", args)
    }

    /// A job of `text` taken into the plan of `wb plan -b 54`, as `wb plan` writes it since #521: the first makes the
    /// plan, named by the hash of its first commit, and the bench works on that plan from then on; git runs with the
    /// bench's environment.
    fn plan(&self, text: &str) {
        // The plan of the name 54 takes the place of the issue's ref: one word names one plan.
        self.git(&["update-ref", "-d", "refs/watchbill/plans/54"]);
        let hash = plan_named(self, "54", text);
        let _ = self.plan.set(hash);
    }

    /// What names the plan the bench works on: the hash of the plan of `wb plan -b 54` once `plan` has written it, and
    /// `54`, the issue, before (#521).
    fn id(&self) -> &str {
        self.plan.get().map(String::as_str).unwrap_or("54")
    }

    /// The ref of the plan the bench works on.
    fn full(&self) -> String {
        format!("refs/watchbill/plans/{}", self.id())
    }

    /// `message` with the issue 54 it names put as the plan the bench works on (#521): its lines `issue: 54` and
    /// `plan: 54`, and its first line `[<kind>] 54`.
    fn named(&self, message: &str) -> String {
        let id = self.id();
        let mut lines: Vec<String> = Vec::new();
        for line in message.split('\n') {
            lines.push(match line {
                "issue: 54" => format!("issue: {}", id),
                "plan: 54" => format!("plan: {}", id),
                _ => match line.strip_suffix(" 54") {
                    Some(kind) if kind.starts_with('[') && kind.ends_with(']') => format!("{} {}", kind, id),
                    _ => line.to_string(),
                },
            });
        }
        lines.join("\n")
    }

    /// What the stand-ins were run with, one line for each run, in order.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.log.path.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn sessions(&self) -> usize {
        self.calls().iter().filter(|call| *call == "start").count()
    }

    fn posted(&self) -> Option<String> {
        fs::read_to_string(self.log.path.join("posted-issue-54")).ok()
    }

    /// The comments on issue 54, as `issue_comments` prints them.
    fn comments(&self, lines: &[&str]) {
        fs::write(
            self.log.path.join("comments-issue-54"),
            lines.iter().map(|line| format!("{}\n", line)).collect::<String>(),
        )
        .unwrap();
    }

    /// The commits of the plan's ref, newest first, but the end of each session, which `wb start` writes after it
    /// since #366 and the tests of WB-REVERT-16 read, and the commit of the bench that makes the ref of 54 (#766).
    fn on_ref(&self) -> Vec<String> {
        let run = self.run_in(
            "git",
            &["log", "--first-parent", "--format=%H %s", &self.full()],
            &self.repo.path,
        );
        text(&run.stdout)
            .lines()
            .filter(|line| {
                !line
                    .split_once(' ')
                    .is_some_and(|(_, subject)| subject.starts_with("[end] ") || subject == "plan add 54")
            })
            .map(|line| line.split(' ').next().unwrap_or_default().to_string())
            .collect()
    }

    /// The message of a commit.
    fn message(&self, commit: &str) -> String {
        self.git(&["cat-file", "commit", commit])
            .split_once("\n\n")
            .map(|(_, message)| message.to_string())
            .unwrap_or_default()
    }

    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"]).trim().to_string()
    }

    /// The private key of `name`, made the first time it is asked for.
    fn key(&self, name: &str) -> PathBuf {
        let folder = self.home.path.join("keys");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        if !path.exists() {
            let run = self.run_in(
                "ssh-keygen",
                &[
                    "-q",
                    "-t",
                    "ed25519",
                    "-N",
                    "",
                    "-C",
                    name,
                    "-f",
                    path.to_str().unwrap(),
                ],
                &self.home.path,
            );
            assert!(run.status.success(), "ssh-keygen: {}", text(&run.stderr));
        }
        path
    }

    /// The public key of `name`, as `<type> <base64>`.
    fn public(&self, name: &str) -> String {
        let key = self.key(name);
        let line = read(&PathBuf::from(format!("{}.pub", key.display())));
        line.split_whitespace().take(2).collect::<Vec<_>>().join(" ")
    }

    /// Signs with the key of `name` from now on, as git's config of the repository.
    fn sign_with(&self, name: &str) {
        let key = self.key(name);
        self.git(&["config", "gpg.format", "ssh"]);
        self.git(&["config", "user.signingkey", key.to_str().unwrap()]);
    }

    /// The line of the key that signs the first commit of the bench's ref of 54 (#766), so that the ref stays as `wb`
    /// writes it whatever roles a test gives the person who starts.
    fn bench_line(&self) -> String {
        format!("bench@example.org roles=\"accept\" {}\n", self.public("bench"))
    }

    /// Commits `.watchbill/signers` on `main` with the line of `name` and `roles`, and comes back to `plan-54`.
    fn signers(&self, name: &str, roles: &str) {
        self.git(&["checkout", "-q", "main"]);
        put(
            &self.repo.path,
            SIGNERS,
            &format!(
                "{}@example.org roles=\"{}\" {}\n{}",
                name,
                roles,
                self.public(name),
                self.bench_line()
            ),
        );
        self.git(&["add", "--", SIGNERS]);
        self.git(&["commit", "-q", "-m", "The project's keys"]);
        self.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        self.git(&["checkout", "-q", "plan-54"]);
        self.git(&["merge", "-q", "--ff-only", "main"]);
    }

    /// A plan's file of 54 on the plan's ref (#404), accepted there; nothing is committed on `plan-54`. Where 54 is a plan
    /// of `wb plan`, a planner round read its jobs first (#365): a plan's file is accepted only after one.
    fn issue_file(&self) {
        planner_read(&self.repo.path, self.id());
        self.file_on_ref(
            &BARE_ISSUE
                .replace("{issue}", self.id())
                .replace("  tester: []", "  tester: [src/brake.c]"),
        );
        let run = self.wb(&["accept", "--no-commit", self.id()]);
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    }

    /// Writes `text` as the plan's file of 54 on its plan's ref (#404), as a planner round of `wb` writes it: one commit
    /// `[file] 54` after the tip, its tree the tip's with `file.yml` alone put in, signed with the key git signs with here.
    fn file_on_ref(&self, text: &str) {
        let full = &self.full();
        let blob = git_input(self, &["hash-object", "-w", "--no-filters", "--stdin"], text.as_bytes());
        let tip = self.run_in("git", &["rev-parse", "--verify", "-q", full], &self.repo.path);
        let tip = String::from_utf8_lossy(&tip.stdout).trim().to_string();
        let mut entries: Vec<String> = if tip.is_empty() {
            Vec::new()
        } else {
            self.git(&["ls-tree", &tip])
                .lines()
                .filter(|entry| !entry.ends_with("\tfile.yml"))
                .map(str::to_string)
                .collect()
        };
        entries.push(format!("100644 blob {}\tfile.yml", blob.trim()));
        let listed: String = entries.iter().map(|entry| format!("{}\n", entry)).collect();
        let tree = git_input(self, &["mktree"], listed.as_bytes()).trim().to_string();
        let head = self.git(&["rev-parse", "HEAD"]).trim().to_string();
        let message = format!("[file] {0}\nplan: {0}\njob: none\nbase: {1}\n", self.id(), head);
        let mut args = vec!["commit-tree", tree.as_str(), "-S", "-F", "-"];
        if !tip.is_empty() {
            args.extend(["-p", tip.as_str()]);
        }
        let commit = git_input(self, &args, message.as_bytes()).trim().to_string();
        self.git(&["update-ref", full, &commit]);
    }

    /// `wb status 54`: what it printed.
    fn status(&self) -> String {
        let run = self.wb(&["status", self.id()]);
        text(&run.stdout)
    }
}

/// A repository set up by `wb init --yes` (which writes `classed: []`), with the level `public`, the patterns of the
/// issue's text and its whole comments as stand-ins, and `tracker` the stamp's copy and the comments too; committed on
/// `main`, with `origin/HEAD` naming `main`, and the branch `plan-54` checked out. `origin` is a bare repository of the
/// test where `remote` is true, and there is none where it is false. Since #323 nothing that needs a signature counts
/// without `.watchbill/signers`: `main` holds Ada's line, with `accept` and `start`, and git signs with her key.
fn bench(tracker: bool, remote: bool) -> Bench {
    bench_listed(tracker, remote, true)
}

/// As `bench`, with no `.watchbill/signers` on `main` where `listed` is false: the list with Ada's line is then on the
/// branch `plan-54` alone, where it is not trusted, so that `wb check` of the checkout holds. Git signs with Ada's key.
fn bench_listed(tracker: bool, remote: bool, listed: bool) -> Bench {
    let repo = repository(None);
    let log = folder_named("log");
    let home = folder_named("home");
    fs::write(home.path.join(".gitconfig"), "").unwrap();
    let l = log.path.to_str().unwrap().to_string();
    let l = l.as_str();
    script(
        &log.path.join("post.sh"),
        &format!("echo \"post $1 $2\" >> {l}/calls\ncat > {l}/posted-$1-$2\nexit 0\n"),
    );
    script(
        &log.path.join("comments.sh"),
        &format!("echo \"comments $1 $2\" >> {l}/calls\ncat {l}/comments-$1-$2 2>/dev/null\nexit 0\n"),
    );
    script(
        &log.path.join("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\necho \"The text of issue $1.\"\nexit 0\n"),
    );
    script(
        &log.path.join("bodies.sh"),
        &format!("echo \"bodies $1\" >> {l}/calls\nexit 0\n"),
    );
    script(
        &log.path.join("start.sh"),
        &format!("echo start >> {l}/calls\nexit 0\n"),
    );
    let org_folder = folder_named("org");
    let org = org_folder.path.join("organisation.yml");
    fs::write(&org, ORG.replace("{log}", l)).unwrap();
    let bench = Bench {
        repo,
        log,
        home,
        org,
        _org: org_folder,
        _origin: None,
        plan: std::cell::OnceCell::new(),
    };
    for (key, value) in [
        ("user.name", "Ada Lovelace"),
        ("user.email", "ada@example.org"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
    ] {
        bench.git(&["config", key, value]);
    }
    let run = bench.wb(&["init", "--yes"]);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml = read(&config(&bench.repo.path));
    yml.push_str(&format!(
        "issue_text: '{}/text.sh {{issue}}'\nissue_comment_bodies: '{}/bodies.sh {{issue}}'\nconfidentiality: public\n",
        l, l
    ));
    if tracker {
        yml.push_str(&format!(
            "issue_comment: '{}/post.sh issue {{issue}}'\nissue_comments: '{}/comments.sh issue {{issue}}'\n",
            l, l
        ));
    }
    fs::write(config(&bench.repo.path), yml).unwrap();
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 1; }\n");
    if listed {
        put(
            &bench.repo.path,
            SIGNERS,
            &format!(
                "ada@example.org roles=\"accept,start\" {}\n{}",
                bench.public("ada"),
                bench.bench_line()
            ),
        );
    }
    bench.sign_with("ada");
    bench.git(&["add", "--", ".gitignore", ".watchbill", "src/brake.c"]);
    bench.git(&["commit", "-q", "-m", "Watchbill"]);
    bench.git(&["branch", "-M", "main"]);
    bench.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    bench.git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    bench.git(&["checkout", "-q", "-b", "plan-54"]);
    if !listed {
        put(
            &bench.repo.path,
            SIGNERS,
            &format!(
                "ada@example.org roles=\"accept,start\" {}\n{}",
                bench.public("ada"),
                bench.bench_line()
            ),
        );
        bench.git(&["add", "--", SIGNERS]);
        bench.git(&["commit", "-q", "-m", "The project's keys, on the branch alone"]);
    }
    // A start needs the plan's ref (#766).
    let vars = env_in(&bench.home.path);
    let run = |words: &[&str], input: &[u8]| git_in_env(&bench.repo.path, &vars, words, input);
    bench.sign_with("bench");
    issue_ref_by(&run, "54");
    bench.sign_with("ada");
    if !remote {
        return bench;
    }
    let origin = folder_named("origin.git");
    bench.git_in(&origin.path, &["init", "-q", "--bare"]);
    bench.git(&["remote", "add", "origin", origin.path.to_str().unwrap()]);
    bench.git(&["push", "-q", "origin", "main", "plan-54"]);
    Bench {
        _origin: Some(origin),
        ..bench
    }
}

/// The hash of the text of a source, as `wb plan add` stores it.
fn blob(bench: &Bench, text: &str) -> String {
    let path = bench.home.path.join("source");
    fs::write(&path, text).unwrap();
    bench
        .git(&["hash-object", "-t", "blob", path.to_str().unwrap()])
        .trim()
        .to_string()
}

fn ok(said: &Said) {
    assert_eq!(said.code, 0, "{}", said.err);
}

// ---- WB-BUILD-43: the stamp is a commit on the plan's ref, after the one before ----

#[test]
fn test_WB_BUILD_43_a_start_writes_one_commit_on_the_jobs_ref_with_the_stamp_job_and_base_after_the_plan() {
    let bench = bench(false, true);
    bench.plan("The brakes hold.");
    let plan = bench.on_ref()[0].clone();
    let base = bench.head();

    ok(&bench.start(&["tester", bench.id()]));

    let commits = bench.on_ref();
    assert_eq!(commits.len(), 2, "{:?}", commits);
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", commits[0])]).trim(), plan);
    let message = bench.message(&commits[0]);
    assert!(
        message.starts_with("[stamp] tester round 1\nrole: tester\n"),
        "{}",
        message
    );
    assert!(
        message.contains(&format!("\njob: {}\n", blob(&bench, "The brakes hold.\n"))),
        "{}",
        message
    );
    assert!(message.contains(&format!("\nbase: {}\n", base)), "{}", message);
    assert_eq!(bench.sessions(), 1);
}

#[test]
fn test_WB_BUILD_43_a_second_start_names_the_first_stamp_before_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let first = bench.on_ref()[0].clone();
    ok(&bench.start(&["tester", bench.id()]));
    let commits = bench.on_ref();
    assert_eq!(commits.len(), 2, "{:?}", commits);
    // Between the two stamps is the end of the first session (#366), and the second is written after it.
    let between = bench
        .git(&["rev-parse", &format!("{}^", commits[0])])
        .trim()
        .to_string();
    assert!(
        bench.message(&between).starts_with(&format!("[end] {}\n", first)),
        "{}",
        bench.message(&between)
    );
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", between)]).trim(), first);
    assert!(
        bench.message(&commits[0]).contains("\njob: none\n"),
        "{}",
        bench.message(&commits[0])
    );
}

// ---- WB-BUILD-44: the tree of a stamp holds the job's tree, the view's list and the plan's file ----

#[test]
fn test_WB_BUILD_44_the_stamps_tree_holds_the_jobs_tree_the_views_list_and_the_issues_file() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    // A source of the acceptance's own second counts as after it (#290): the acceptance comes in the next second.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    bench.issue_file();

    ok(&bench.start(&["tester", bench.id()]));

    let tree = bench.git(&["ls-tree", "-r", "--name-only", &bench.full()]);
    let names: Vec<&str> = tree.lines().collect();
    let source = format!("jobs/{}", blob(&bench, "The brakes hold.\n"));
    // Since #404 the plan's ref holds the plan's file as `file.yml`, and a stamp's tree is its parent's with its own
    // entries: the file stays beside them.
    assert_eq!(names, ["file.yml", "issue.yml", source.as_str(), "view"], "{}", tree);
    assert_eq!(
        bench.git(&["cat-file", "blob", &format!("{}:issue.yml", bench.full())]),
        bench.git(&["cat-file", "blob", &format!("{}:file.yml", bench.full())])
    );
    assert_eq!(
        bench.git(&["cat-file", "blob", &format!("{}:file.yml", bench.full())]),
        bench.git(&["cat-file", "blob", &format!("{}:issue.yml", bench.full())])
    );
    assert!(
        bench
            .git(&["cat-file", "blob", &format!("{}:view", bench.full())])
            .contains("src/brake.c"),
        "{}",
        bench.git(&["cat-file", "blob", &format!("{}:view", bench.full())])
    );
}

// ---- WB-BUILD-45: the push is the lock ----

#[test]
fn test_WB_BUILD_45_a_second_start_from_a_clone_that_did_not_fetch_the_first_is_refused_with_1_and_starts_nothing() {
    let bench = bench(false, true);
    let origin = bench._origin.as_ref().unwrap().path.clone();
    let other = folder_named("other");
    let clone = other.path.join("brake-controller");
    bench.git_in(
        &other.path,
        &[
            "clone",
            "-q",
            "-b",
            "plan-54",
            origin.to_str().unwrap(),
            clone.to_str().unwrap(),
        ],
    );
    // The clone signs its stamp with Ada's key, which the list holds with `start` (#323).
    let key = bench.key("ada");
    for (key, value) in [
        ("user.name", "Grace Hopper"),
        ("user.email", "grace@example.org"),
        ("commit.gpgsign", "false"),
        ("gpg.format", "ssh"),
        ("user.signingkey", key.to_str().unwrap()),
    ] {
        bench.git_in(&clone, &["config", key, value]);
    }

    // The clone has the plan's ref, which a start needs (#766), as it was before the first start.
    let spec = format!("{0}:{0}", bench.full());
    bench.git_in(&clone, &["fetch", "-q", bench.repo.path.to_str().unwrap(), &spec]);

    let first = bench.child_in(&clone, "start", &["tester", bench.id()]);
    ok(&first);
    assert_eq!(bench.sessions(), 1);
    let pushed = bench.git_in(&origin, &["rev-parse", &bench.full()]).trim().to_string();

    let second = bench.start(&["tester", bench.id()]);

    assert_eq!(second.code, 1, "{}", second.err);
    assert!(second.err.contains("another start went first"), "{}", second.err);
    assert!(second.err.contains("Nothing is started"), "{}", second.err);
    assert_eq!(bench.sessions(), 1, "{:?}", bench.calls());
    // Neither the remote's ref nor the local one moved.
    assert_eq!(bench.git_in(&origin, &["rev-parse", &bench.full()]).trim(), pushed);
    assert!(bench.on_ref().is_empty(), "{:?}", bench.on_ref());
}

// ---- WB-JOB-64: the push of a start takes no job with it (#364) ----

#[test]
fn test_WB_JOB_64_a_start_that_pushes_its_stamp_pushes_no_job_and_fetches_none() {
    let bench = bench(false, true);
    let origin = bench._origin.as_ref().unwrap().path.clone();
    // A job's ref here as 0.12.0 wrote it, which no command of `wb` writes since #655: the start pushes it not.
    bench.git(&[
        "update-ref",
        &format!("refs/watchbill/jobs/{}", "beef".repeat(10)),
        "main",
    ]);
    // A job's ref at origin that this repository does not hold, pushed there by a person by hand.
    let theirs = format!("refs/watchbill/jobs/{}", "cafe".repeat(10));
    bench.git(&["push", "-q", "origin", &format!("main:{}", theirs)]);
    let jobs_here = bench.git(&["for-each-ref", "--format=%(refname)", "refs/watchbill/jobs/"]);

    ok(&bench.start(&["tester", bench.id()]));

    // The plan's ref at origin is the local one: the stamp, and the end of the session after it (#366).
    assert_eq!(
        bench.git_in(&origin, &["rev-parse", &bench.full()]).trim(),
        tip_of(&bench)
    );
    bench.git_in(
        &origin,
        &["cat-file", "-e", &format!("{}^{{commit}}", bench.on_ref()[0])],
    );
    assert_eq!(
        bench.git_in(
            &origin,
            &["for-each-ref", "--format=%(refname)", "refs/watchbill/jobs/"]
        ),
        format!("{}\n", theirs)
    );
    assert_eq!(
        bench.git(&["for-each-ref", "--format=%(refname)", "refs/watchbill/jobs/"]),
        jobs_here
    );
}

#[test]
fn test_WB_BUILD_45_a_start_pushes_its_stamp_to_origin_before_the_session() {
    let bench = bench(false, true);
    let origin = bench._origin.as_ref().unwrap().path.clone();
    let said = bench.start(&["tester", bench.id(), "-v"]);
    ok(&said);
    // The plan's ref at origin is the local one: the stamp, and the end of the session after it (#366).
    assert_eq!(
        bench.git_in(&origin, &["rev-parse", &bench.full()]).trim(),
        tip_of(&bench)
    );
    bench.git_in(
        &origin,
        &["cat-file", "-e", &format!("{}^{{commit}}", bench.on_ref()[0])],
    );
    let pushed = said
        .err
        .find("pushed it to origin")
        .unwrap_or_else(|| panic!("{}", said.err));
    let started = said
        .err
        .find("starts tester on the runner")
        .unwrap_or_else(|| panic!("{}", said.err));
    assert!(pushed < started, "{}", said.err);
}

// ---- WB-BUILD-46: with no remote the stamp is local ----

#[test]
fn test_WB_BUILD_46_with_no_remote_the_stamp_is_local_the_start_goes_on_and_says_so() {
    let bench = bench(false, false);
    let said = bench.start(&["tester", bench.id(), "-v"]);
    ok(&said);
    assert_eq!(bench.on_ref().len(), 1);
    assert!(
        said.err.contains("there is no remote origin, so the stamp"),
        "{}",
        said.err
    );
    assert!(
        said.err.contains(&format!("is on the local {} alone", bench.full())),
        "{}",
        said.err
    );
    assert_eq!(bench.sessions(), 1);
}

// ---- WB-BUILD-47: the round is counted from the stamp commits ----

#[test]
fn test_WB_BUILD_47_two_stamps_of_the_tester_give_round_2_with_no_tracker_set_up() {
    let bench = bench(false, false);
    let first = bench.start(&["tester", bench.id()]);
    ok(&first);
    // What the round was worked out from is said only with `-v` (WB-CMD-405).
    let second = bench.start(&["tester", bench.id(), "-v"]);
    ok(&second);
    assert!(
        bench
            .message(&bench.on_ref()[0])
            .starts_with("[stamp] tester round 2\n"),
        "{}",
        bench.message(&bench.on_ref()[0])
    );
    assert!(
        second
            .err
            .contains(&format!("round 2 (1 tester stamp on {})", bench.full())),
        "{}",
        second.err
    );
    // Changed by #708 (WB-BUILD-393): that no copy is posted is said only with `-v`.
    for said in [&first.err, &second.err] {
        assert!(!said.contains("no copy of the stamp is posted"), "{}", said);
    }
    assert!(
        !bench
            .calls()
            .iter()
            .any(|call| call.starts_with("post ") || call.starts_with("comments ")),
        "{:?}",
        bench.calls()
    );
}

// ---- WB-BUILD-48: a stamp that does not check is not a stamp ----

#[test]
fn test_WB_BUILD_384_an_unsigned_stamp_commit_is_not_counted_and_status_says_so() {
    let bench = bench(false, false);
    bench.signers("ada", "start");
    bench.sign_with("ada");
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &[
            "[stamp] tester round 1\nrole: tester\n",
            "[stamp] reviewer round 1\nrole: reviewer\n",
        ],
    );
    let before = bench.git(&["for-each-ref"]);

    let said = bench.start(&["tester", bench.id()]);

    // Since #327 an unsigned commit makes the plan's ref not as `wb` writes it: the start is refused, and writes nothing.
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains("is not as wb writes it"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert_eq!(bench.sessions(), 0, "{:?}", bench.calls());
    let status = bench.status();
    assert!(
        !status.contains("  tested") && !status.contains("  reviewed"),
        "{}",
        status
    );
    assert!(
        status.starts_with("Not read:\n  54  ") && status.contains("and unsigned"),
        "{}",
        status
    );
    assert!(
        status.contains(&format!(
            "[stamp] tester round 1  (on {}, not counted: unsigned",
            bench.full()
        )),
        "{}",
        status
    );
}

#[test]
fn test_WB_BUILD_384_a_stamp_signed_by_a_key_not_in_the_list_with_start_is_not_counted() {
    let bench = bench(false, false);
    bench.signers("ada", "start");
    // Bob's key is in no list; Ada signs the next start.
    bench.sign_with("bob");
    let tree = bench.git(&["write-tree"]).trim().to_string();
    let forged = bench
        .git(&["commit-tree", "-S", "-m", "[stamp] tester round 1", &tree])
        .trim()
        .to_string();
    bench.git(&["update-ref", &bench.full(), &forged]);
    bench.sign_with("ada");
    let before = bench.git(&["for-each-ref"]);

    let said = bench.start(&["tester", bench.id()]);

    // Since #327 a commit signed by a key not in the list makes the plan's ref not as `wb` writes it: the start is
    // refused, and writes nothing.
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err.contains("is not as wb writes it") && said.err.contains("signed by a key that is not in"),
        "{}",
        said.err
    );
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert_eq!(bench.sessions(), 0, "{:?}", bench.calls());
    assert!(!bench.status().contains("  tested"), "{}", bench.status());
    assert!(
        bench.status().starts_with("Not read:\n  54  ")
            && bench
                .status()
                .contains("signed by a key that is not in .watchbill/signers of origin/main"),
        "{}",
        bench.status()
    );
    assert!(
        bench
            .status()
            .contains("not counted: signed by a key that is not in .watchbill/signers of origin/main"),
        "{}",
        bench.status()
    );
}

// ---- WB-BUILD-49: the comment is a copy, never read back ----

#[test]
fn test_WB_BUILD_49_the_stamp_comment_is_posted_as_a_copy_of_the_commit() {
    let bench = bench(true, false);
    ok(&bench.start(&["tester", bench.id()]));
    let posted = bench.posted().expect("no copy was posted");
    // The copy is the commit's message and a last line that names the commit (#240).
    let commit = bench.on_ref()[0].clone();
    assert_eq!(posted, format!("{}commit: {}\n", bench.message(&commit), commit));
}

// ---- WB-PUSH-13: the stamp's copy names the commit ----

#[test]
fn test_WB_PUSH_194_the_copy_of_a_stamp_ends_with_the_hash_of_its_commit() {
    let bench = bench(true, false);
    ok(&bench.start(&["tester", bench.id()]));
    let posted = bench.posted().expect("no copy was posted");
    assert_eq!(
        posted.lines().last(),
        Some(format!("commit: {}", bench.on_ref()[0]).as_str()),
        "{}",
        posted
    );
}

#[test]
fn test_WB_BUILD_49_a_forged_stamp_comment_changes_no_round() {
    let bench = bench(true, false);
    bench.comments(&[
        "[stamp] tester round 1",
        "[stamp] tester round 2",
        "[stamp] reviewer round 1",
    ]);

    let said = bench.start(&["tester", bench.id()]);

    ok(&said);
    assert!(
        bench
            .message(&bench.on_ref()[0])
            .starts_with("[stamp] tester round 1\n"),
        "{}",
        bench.message(&bench.on_ref()[0])
    );
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("comments ")),
        "{:?}",
        bench.calls()
    );
    assert!(!bench.status().contains("  reviewed"), "{}", bench.status());
}

// ---- WB-BUILD-50: the stamp is signed by the starter ----

#[test]
fn test_WB_BUILD_50_with_the_list_the_stamp_is_signed_by_the_starters_key_and_counts() {
    let bench = bench(false, false);
    bench.signers("ada", "start");
    bench.sign_with("ada");

    ok(&bench.start(&["tester", bench.id()]));

    let commit = bench.on_ref()[0].clone();
    let allowed = bench.home.path.join("allowed");
    fs::write(&allowed, format!("ada@example.org {}\n", bench.public("ada"))).unwrap();
    let setting = format!("gpg.ssh.allowedSignersFile={}", allowed.display());
    let verified = bench.run_in("git", &["-c", &setting, "verify-commit", &commit], &bench.repo.path);
    assert!(verified.status.success(), "{}", text(&verified.stderr));
    assert!(
        bench.status().contains(&format!(
            "[stamp] tester round 1  (on {}, signed by ada@example.org)",
            bench.full()
        )),
        "{}",
        bench.status()
    );
    let second = bench.start(&["tester", bench.id()]);
    ok(&second);
    assert!(bench
        .message(&bench.on_ref()[0])
        .starts_with("[stamp] tester round 2\n"));
}

// ---- WB-TASK-56, WB-TASK-58 and WB-TASK-59: with no list, no stamp is written and none counts (#323) ----

#[test]
fn test_WB_TASK_252_with_the_list_on_the_branch_alone_the_start_names_it_and_gives_no_key_line_and_with_it_in_no_tree_wb_check_refuses_first(
) {
    // Git signs with Ada's key: only the list on the default branch is missing. The branch's own is not trusted.
    let bench = bench_listed(true, false, false);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err
            .contains(".watchbill/signers is on plan-54, not on origin/main: it counts once it is merged"),
        "{}",
        said.err
    );
    assert!(!said.err.contains("roles="), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert!(bench.on_ref().is_empty(), "{:?}", bench.on_ref());
    assert!(
        bench
            .calls()
            .iter()
            .all(|call| !call.starts_with("post ") && call != "start"),
        "{:?}",
        bench.calls()
    );

    // With the list in no tree at all, the check of `wb check` refuses it first, naming the list.
    bench.git(&["rm", "-q", "--", SIGNERS]);
    bench.git(&["commit", "-q", "-m", "No keys"]);
    let before = bench.git(&["for-each-ref"]);
    let said = bench.start(&["tester", bench.id()]);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains("missing: .watchbill/signers"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert!(
        bench
            .calls()
            .iter()
            .all(|call| !call.starts_with("post ") && call != "start"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_TASK_79_a_list_on_the_branch_alone_is_said_to_be_there_and_to_count_once_it_is_merged() {
    // The list is committed on `plan-54`, which is checked out, and not on `origin/main`.
    let bench = bench_listed(true, false, false);
    let words = ".watchbill/signers is on plan-54, not on origin/main: it counts once it is merged";

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains(words), "{}", said.err);
    assert!(
        !said.err.contains("no .watchbill/signers on origin/main"),
        "{}",
        said.err
    );
    // `wb` does not read the list there: no line on how to add a key (the owner's decision on finding 8).
    assert!(!said.err.contains("roles="), "{}", said.err);
    // `wb status` says it once, with the stamps it cannot count for want of the list on `origin/main`.
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] tester round 1\nrole: tester\n"],
    );
    let status = bench.status();
    assert_eq!(status.matches(words).count(), 1, "{}", status);
}

#[test]
fn test_WB_TASK_79_a_list_on_the_branch_gives_no_line_that_says_how_to_add_a_key_to_start() {
    let bench = bench_listed(true, false, false);

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err
            .contains(".watchbill/signers is on plan-54, not on origin/main: it counts once it is merged"),
        "{}",
        said.err
    );
    assert!(!said.err.contains("roles="), "{}", said.err);
    assert!(!said.err.contains("A person adds"), "{}", said.err);
}

#[test]
fn test_WB_TASK_79_a_list_at_a_detached_head_gives_no_line_that_says_how_to_add_a_key() {
    let bench = bench_listed(true, false, false);
    bench.git(&["checkout", "-q", "--detach"]);

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err
            .contains(".watchbill/signers is at HEAD, not on origin/main: it counts once it is merged"),
        "{}",
        said.err
    );
    assert!(!said.err.contains("roles="), "{}", said.err);
    assert!(!said.err.contains("A person adds"), "{}", said.err);
}

#[test]
fn test_WB_TASK_79_a_list_committed_on_the_local_default_branch_and_not_pushed_says_the_step_is_to_push() {
    // The list is committed on `plan-54`; `main` takes it, and `origin/main` is where it was, without it.
    let bench = bench_listed(true, false, false);
    bench.git(&["checkout", "-q", "main"]);
    bench.git(&["merge", "-q", "--ff-only", "plan-54"]);
    assert_eq!(bench.git(&["symbolic-ref", "--short", "HEAD"]).trim(), "main");
    assert_ne!(
        bench.git(&["rev-parse", "main"]),
        bench.git(&["rev-parse", "origin/main"])
    );
    let words = ".watchbill/signers is on main, not on origin/main: it counts once it is pushed";

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains(words), "{}", said.err);
    // Nothing is to be merged: the step is the push.
    assert!(!said.err.contains("once it is merged"), "{}", said.err);
    assert!(
        !said.err.contains("no .watchbill/signers on origin/main"),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_TASK_79_a_list_at_a_detached_head_is_said_to_be_at_head_and_to_count_once_it_is_merged() {
    let bench = bench_listed(true, false, false);
    bench.git(&["checkout", "-q", "--detach"]);
    assert_eq!(bench.git(&["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "HEAD");
    assert!(!bench.git(&["ls-tree", "HEAD", "--", SIGNERS]).is_empty());

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err
            .contains(".watchbill/signers is at HEAD, not on origin/main: it counts once it is merged"),
        "{}",
        said.err
    );
    // It is committed: the working-tree words would be false.
    assert!(!said.err.contains("only in the working tree"), "{}", said.err);
}

#[test]
fn test_WB_TASK_253_with_no_list_a_stamp_commit_signed_or_not_counts_for_nothing() {
    let bench = bench_listed(false, false, false);
    // One stamp signed by Ada's key, which no list holds, and one unsigned after it.
    let tree = bench.git(&["write-tree"]).trim().to_string();
    let signed = bench
        .git(&[
            "commit-tree",
            "-S",
            "-m",
            "[stamp] tester round 1\nissue: 54\nrole: tester",
            &tree,
        ])
        .trim()
        .to_string();
    bench.git(&["update-ref", &bench.full(), &signed]);
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] reviewer round 1\nrole: reviewer\n"],
    );

    let status = bench.status();
    assert!(
        !status.contains("  tested") && !status.contains("  reviewed"),
        "{}",
        status
    );
    assert!(
        status.contains(&format!("[stamp] tester round 1  (on {}, not counted", bench.full())),
        "{}",
        status
    );
    assert!(
        status.contains(&format!("[stamp] reviewer round 1  (on {}, not counted", bench.full())),
        "{}",
        status
    );
    assert_eq!(
        status
            .matches(".watchbill/signers is on plan-54, not on origin/main: it counts once it is merged")
            .count(),
        1,
        "{}",
        status
    );

    // No round and no next role comes from them: a fix finds no review stamp.
    let mut args = vec!["fixer", bench.id()];
    args.extend(REST);
    let said = bench.prompt(&args);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err.contains(&format!("no reviewer stamp on {}", bench.full())),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_TASK_253_with_no_list_a_marker_takes_nothing_back() {
    let bench = bench(false, false);
    let first = session_on_ref(
        &bench.repo.path,
        bench.id(),
        "[stamp] reviewer round 1\nrole: reviewer\n",
        "plan-54",
        &bench.head(),
    );
    session_on_ref(
        &bench.repo.path,
        bench.id(),
        "[stamp] fixer round 1\nrole: fixer\n",
        "plan-54",
        &bench.head(),
    );
    // With the list gone from `main`, the stamp counts for nothing. (A checkout of `wb checkout` was checked here too,
    // until #658 cut it.)
    bench.git(&["checkout", "-q", "main"]);
    bench.git(&["rm", "-q", "--", SIGNERS]);
    bench.git(&["commit", "-q", "-m", "No keys"]);
    bench.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    bench.git(&["checkout", "-q", "plan-54"]);
    let status = bench.status();
    assert!(!first.is_empty());
    assert!(
        status.contains(&format!("[stamp] reviewer round 1  (on {}, not counted", bench.full())),
        "{}",
        status
    );
}

// ---- WB-BUILD-52 and WB-BUILD-53: refused before anything is written ----

#[test]
fn test_WB_BUILD_52_with_the_list_and_no_signing_key_the_start_is_refused_with_1_naming_the_setting() {
    let bench = bench(true, false);
    bench.signers("ada", "start");
    bench.git(&["config", "--unset", "user.signingkey"]);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains("user.signingkey"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert!(
        bench
            .calls()
            .iter()
            .all(|call| !call.starts_with("post ") && call != "start"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_TASK_88_a_key_with_architecture_alone_is_not_accepted_for_a_stamp() {
    let bench = bench(true, false);
    bench.signers("ada", "architecture");
    let before = bench.git(&["for-each-ref"]);

    bench.sign_with("ada");
    let said = bench.start(&["tester", bench.id()]);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err.contains(&bench.public("ada")) && said.err.contains("without the role start"),
        "{}",
        said.err
    );
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_BUILD_53_with_the_list_and_a_key_not_in_it_with_start_the_start_is_refused_with_1_naming_the_key() {
    let bench = bench(true, false);
    bench.signers("ada", "accept");
    let before = bench.git(&["for-each-ref"]);

    bench.sign_with("ada");
    let said = bench.start(&["tester", bench.id()]);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err.contains(&bench.public("ada")) && said.err.contains("without the role start"),
        "{}",
        said.err
    );

    bench.sign_with("bob");
    let said = bench.start(&["tester", bench.id()]);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err.contains(&bench.public("bob")) && said.err.contains("is not in .watchbill/signers"),
        "{}",
        said.err
    );

    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert!(
        bench
            .calls()
            .iter()
            .all(|call| !call.starts_with("post ") && call != "start"),
        "{:?}",
        bench.calls()
    );
}

// ---- WB-PROMPT-58 and WB-PROMPT-59: `job:` and `base:` ----

#[test]
fn test_WB_PROMPT_58_stamp_prints_the_job_none_without_a_plan_and_its_hash_with_one() {
    let bench = bench(false, false);
    let mut args = vec!["tester", bench.id(), "--stamp", "--round", "1"];
    args.extend(REST);
    let said = bench.prompt(&args);
    ok(&said);
    assert!(said.out.contains("\njob: none\n"), "{}", said.out);

    bench.plan("The brakes hold.");
    // The plan of `wb plan -b 54` is named by its hash (#521).
    let mut args = vec!["tester", bench.id(), "--stamp", "--round", "1"];
    args.extend(REST);
    let said = bench.prompt(&args);
    ok(&said);
    assert!(
        said.out
            .contains(&format!("\njob: {}\n", blob(&bench, "The brakes hold.\n"))),
        "{}",
        said.out
    );
}

#[test]
fn test_WB_PROMPT_59_stamp_prints_the_base_the_commit_of_head() {
    let bench = bench(false, false);
    let mut args = vec!["tester", bench.id(), "--stamp", "--round", "1"];
    args.extend(REST);
    let said = bench.prompt(&args);
    ok(&said);
    assert!(
        said.out.contains(&format!("\nbase: {}\n", bench.head())),
        "{}",
        said.out
    );
    let job = said.out.find("\njob: ").unwrap();
    let base = said.out.find("\nbase: ").unwrap();
    let part = said.out.find("\npart: ").unwrap_or(said.out.len());
    assert!(job < base && base < part, "{}", said.out);
}

// ---- WB-JOB-42: a planner round after the acceptance, read from the plan's ref ----

#[test]
fn test_WB_JOB_42_a_planner_round_after_the_acceptance_voids_it_for_prompt_of_an_issue_with_no_plan() {
    let bench = bench(false, false);
    bench.issue_file();
    stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] planner round 2\nrole: planner\ntime: 2999-01-01T00:00:00Z\n"],
    );

    let mut args = vec!["coder", bench.id(), "--round", "1"];
    args.extend(REST);
    let said = bench.prompt(&args);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.out.is_empty(), "{}", said.out);
    assert!(said.err.contains("wb accept 54"), "{}", said.err);
}

// ---- WB-BUILD-48: a stamp of another job is not a stamp of this one (the review of PR #322) ----

#[test]
fn test_WB_BUILD_384_a_signed_stamp_of_another_issue_under_an_unsigned_child_is_not_counted() {
    let bench = bench(false, false);
    bench.signers("ada", "start");
    bench.sign_with("ada");
    // Ada's own review stamp of issue 99, signed, on its job's ref.
    let tree = bench.git(&["write-tree"]).trim().to_string();
    let stamp = bench
        .git(&[
            "commit-tree",
            "-S",
            "-m",
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 99",
            &tree,
        ])
        .trim()
        .to_string();
    bench.git(&["update-ref", "refs/watchbill/plans/99", &stamp]);
    // Someone with no key points 54 at an unsigned child of it.
    let child = bench
        .git(&["commit-tree", "--no-gpg-sign", "-p", &stamp, "-m", "a commit", &tree])
        .trim()
        .to_string();
    bench.git(&["update-ref", &bench.full(), &child]);

    let status = bench.status();
    assert!(!status.contains("  reviewed"), "{}", status);
    assert!(
        status.starts_with(&format!("Not read:\n  {}  ", bench.id())) && status.contains("not as wb writes it"),
        "{}",
        status
    );
    assert!(
        status.contains(&format!(
            "[stamp] reviewer round 1  (on {}, not counted: a stamp of another plan",
            bench.full()
        )),
        "{}",
        status
    );

    let mut args = vec!["fixer", bench.id()];
    args.extend(REST);
    let said = bench.prompt(&args);
    assert_eq!(said.code, 1, "{}", said.err);
    // Since the review of #328 a prompt of an issue whose job's ref is not as `wb` writes it is refused first.
    assert!(
        said.err.contains(&format!("{} is not as wb writes it", bench.full()))
            && said.err.contains("No prompt is handed out"),
        "{}",
        said.err
    );
    assert!(said.out.is_empty(), "{}", said.out);
}

// ---- WB-BUILD-46: a remote that is not `origin` (the review of PR #322) ----

#[test]
fn test_WB_BUILD_46_with_remotes_and_none_named_origin_the_start_is_refused_with_1_naming_origin() {
    let bench = bench(false, false);
    let other = folder_named("upstream.git");
    bench.git_in(&other.path, &["init", "-q", "--bare"]);
    bench.git(&["remote", "add", "upstream", other.path.to_str().unwrap()]);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err.contains("origin") && said.err.contains("upstream"),
        "{}",
        said.err
    );
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert_eq!(bench.sessions(), 0, "{:?}", bench.calls());
}

// ---- the loose ends of #236 (#324) ----

/// A commit of `message` as it is, with the tree `tree` and the parents `parents`, signed by Ada's key where `signed`
/// is true. No ref is moved.
fn raw_commit(bench: &Bench, tree: &str, parents: &[&str], message: &str, signed: bool) -> String {
    use std::io::Write;
    let message = bench.named(message);
    let mut args = vec!["commit-tree", if signed { "-S" } else { "--no-gpg-sign" }, tree];
    for parent in parents {
        args.extend(["-p", parent]);
    }
    let mut child = Command::new("git")
        .args(&args)
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env_in(&bench.home.path))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(message.as_bytes()).unwrap();
    let run = child.wait_with_output().unwrap();
    assert!(run.status.success(), "git commit-tree: {}", text(&run.stderr));
    text(&run.stdout).trim().to_string()
}

/// The tip of the plan's ref of 54, or empty.
fn tip_of(bench: &Bench) -> String {
    text(
        &bench
            .run_in("git", &["rev-parse", "--verify", "-q", &bench.full()], &bench.repo.path)
            .stdout,
    )
    .trim()
    .to_string()
}

/// A signed commit on the plan's ref of 54 with `message` as it is, after the tip of the ref, with the tree of the tip.
/// The ref is moved to it. Ada's key signs it, and `.watchbill/signers` holds her line with `start`.
fn raw_stamp(bench: &Bench, message: &str) -> String {
    let tip = tip_of(bench);
    let tree = if tip.is_empty() {
        bench.git(&["mktree"]).trim().to_string()
    } else {
        bench
            .git(&["rev-parse", &format!("{}^{{tree}}", tip)])
            .trim()
            .to_string()
    };
    let parents: Vec<&str> = if tip.is_empty() { vec![] } else { vec![tip.as_str()] };
    let commit = raw_commit(bench, &tree, &parents, message, true);
    bench.git(&["update-ref", &bench.full(), &commit]);
    commit
}

fn listed() -> Bench {
    bench(false, false)
}

/// The line of `wb status 54` that holds `first`.
fn status_of(bench: &Bench, first: &str) -> String {
    bench
        .status()
        .lines()
        .find(|line| line.contains(first))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn test_WB_BUILD_161_a_stamp_with_a_space_after_its_issue_is_not_counted_and_the_text_is_not_a_riddle() {
    let bench = listed();
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54 \njob: none\nbase: {}\n",
            base
        ),
    );

    let line = status_of(&bench, "[stamp] tester round 1");

    assert!(line.contains("not counted:"), "{}", bench.status());
    assert!(!line.contains("names plan 54, not 54"), "{}", line);
    assert!(line.contains("issue: 54"), "{}", line);
    ok(&bench.start(&["tester", bench.id()]));
    assert!(
        bench
            .message(&bench.on_ref()[0])
            .starts_with("[stamp] tester round 1\n"),
        "{}",
        bench.message(&bench.on_ref()[0])
    );
}

#[test]
fn test_WB_BUILD_161_a_stamp_with_two_issue_lines_is_not_counted() {
    let bench = listed();
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 99\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );

    let status = bench.status();

    assert!(
        status_of(&bench, "[stamp] tester round 1").contains("not counted:"),
        "{}",
        status
    );
    assert!(
        status_of(&bench, "[stamp] reviewer round 1").contains("not counted:"),
        "{}",
        status
    );
    assert!(!status.contains("  reviewed"), "{}", status);
}

#[test]
fn test_WB_BUILD_161_a_stamp_with_both_a_plan_and_an_issue_line_is_not_counted() {
    let bench = listed();
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nplan: 54\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\nplan: 99\njob: none\nbase: {}\n",
            base
        ),
    );

    let status = bench.status();

    for first in ["[stamp] tester round 1", "[stamp] reviewer round 1"] {
        let line = status_of(&bench, first);
        assert!(
            line.contains("not counted:") && line.contains("no clear plan"),
            "{}",
            status
        );
    }
    assert!(
        !status.contains("  tested") && !status.contains("  reviewed"),
        "{}",
        status
    );
}

#[test]
fn test_WB_BUILD_162_a_stamp_commit_over_64_kib_is_not_counted_and_status_names_it() {
    let bench = listed();
    let base = bench.head();
    let padding = "x".repeat(70 * 1024);
    let commit = raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: none\nbase: {}\n\n{}\n",
            base, padding
        ),
    );

    let status = bench.status();

    assert!(
        status.starts_with("Not read:\n  54  ") && status.contains(&format!("{} is larger than 64 KiB (", commit)),
        "{}",
        status
    );
    assert!(status.contains("so it is not read"), "{}", status);
    // The line of the commit that says it is not counted (the reason above it names the commit too).
    let line = status
        .lines()
        .find(|line| line.contains(&commit) && line.contains("not counted:"))
        .unwrap_or_default()
        .to_string();
    assert!(
        line.contains(&format!("(on {}, not counted: larger than 64 KiB (", bench.full())),
        "{}",
        bench.status()
    );
    assert!(line.contains("so it is not read)"), "{}", line);
}

#[test]
fn test_WB_BUILD_388_a_stamp_whose_base_is_no_commit_of_this_repository_is_not_counted_as_one_of_another() {
    let bench = listed();
    let blob = blob(&bench, "not a commit\n");
    // A commit this repository does not have, a blob it has, a base that is no hash, and none.
    let bases = [
        "base: 1234567890123456789012345678901234567890\n".to_string(),
        format!("base: {}\n", blob),
        "base: not-a-hash\n".to_string(),
        String::new(),
    ];
    for (round, base) in bases.iter().enumerate() {
        raw_stamp(
            &bench,
            &format!(
                "[stamp] tester round {}\nrole: tester\nissue: 54\njob: none\n{}",
                round + 1,
                base
            ),
        );
    }

    let status = bench.status();

    for round in 1..=4 {
        let line = status_of(&bench, &format!("[stamp] tester round {}", round));
        assert!(
            line.contains("not counted: a stamp of another repository"),
            "{}",
            status
        );
        assert!(line.contains("base"), "{}", line);
    }
    ok(&bench.start(&["tester", bench.id()]));
    assert!(
        bench
            .message(&bench.on_ref()[0])
            .starts_with("[stamp] tester round 1\n"),
        "{}",
        bench.message(&bench.on_ref()[0])
    );
}

#[test]
fn test_WB_BUILD_388_a_stamp_with_two_base_lines_is_not_counted_and_one_with_this_repositorys_commit_is() {
    let bench = listed();
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: none\nbase: {}\nbase: {}\n",
            base, base
        ),
    );
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );

    assert!(
        status_of(&bench, "[stamp] tester round 1").contains("not counted: a stamp of another repository"),
        "{}",
        bench.status()
    );
    assert!(
        status_of(&bench, "[stamp] reviewer round 1").contains("signed by"),
        "{}",
        bench.status()
    );
}

#[test]
fn test_WB_BUILD_164_a_stamp_of_a_job_this_repository_has_no_plan_for_is_not_counted_as_one_of_another() {
    let bench = listed();
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: {}\nbase: {}\n",
            blob(&bench, "A plan of another repository.\n"),
            base
        ),
    );

    let line = status_of(&bench, "[stamp] tester round 1");

    assert!(
        line.contains("not counted: a stamp of another repository"),
        "{}",
        bench.status()
    );
    assert!(line.contains("job"), "{}", line);
}

#[test]
fn test_WB_BUILD_164_a_stamp_with_job_none_where_this_repository_has_a_plan_is_not_counted() {
    let bench = listed();
    bench.plan("The brakes hold.");
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: {}\nbase: {}\n",
            blob(&bench, "The brakes hold.\n"),
            base
        ),
    );

    let status = bench.status();

    assert!(
        status_of(&bench, "[stamp] tester round 1").contains("not counted: a stamp of another repository"),
        "{}",
        status
    );
    assert!(
        status_of(&bench, "[stamp] reviewer round 1").contains("signed by"),
        "{}",
        status
    );
}

#[test]
fn test_WB_BUILD_164_a_stamp_stays_counted_after_a_source_is_added_to_the_plan_later() {
    let bench = listed();
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    bench.plan("And they hold in the wet.");

    let line = status_of(&bench, "[stamp] tester round 1");

    assert!(line.contains("signed by"), "{}", bench.status());
}

#[test]
fn test_WB_BUILD_164_the_stamp_of_a_start_after_a_plan_names_its_job_and_counts() {
    let bench = listed();
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    ok(&bench.start(&["tester", bench.id()]));
    assert!(
        bench
            .message(&bench.on_ref()[0])
            .starts_with("[stamp] tester round 2\n"),
        "{}",
        bench.message(&bench.on_ref()[0])
    );
}

/// A signed stamp of 54 with `job: none` on a chain of its own, which the repository's own ref does not hold: what a
/// stamp of another repository looks like. Its commit.
fn foreign_stamp(bench: &Bench) -> String {
    let empty = bench.git(&["mktree"]).trim().to_string();
    let root = raw_commit(bench, &empty, &[], "A commit of another repository\n", false);
    let message = format!(
        "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
        bench.head()
    );
    raw_commit(bench, &empty, &[root.as_str()], &message, true)
}

#[test]
fn test_WB_BUILD_164_a_signed_job_none_stamp_spliced_in_by_an_unsigned_merge_is_not_counted_where_the_tip_holds_a_plan()
{
    let bench = listed();
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    let old = tip_of(&bench);
    let tree = bench
        .git(&["rev-parse", &format!("{}^{{tree}}", old)])
        .trim()
        .to_string();
    let foreign = foreign_stamp(&bench);
    let merge = raw_commit(&bench, &tree, &[foreign.as_str(), old.as_str()], "Merge\n", false);
    bench.git(&["update-ref", &bench.full(), &merge]);

    let status = bench.status();

    assert!(!status.contains("  reviewed"), "{}", status);
    assert!(
        status.starts_with(&format!("Not read:\n  {}  ", bench.id())) && status.contains("not as wb writes it"),
        "{}",
        status
    );
    assert!(
        status_of(&bench, "[stamp] reviewer round 1").contains("not counted: a stamp of another repository"),
        "{}",
        status
    );
}

#[test]
fn test_WB_BUILD_164_the_same_stamp_under_one_unsigned_commit_with_the_plan_on_top_is_not_counted() {
    let bench = listed();
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    let tree = bench
        .git(&["rev-parse", &format!("{}^{{tree}}", tip_of(&bench))])
        .trim()
        .to_string();
    let foreign = foreign_stamp(&bench);
    let top = raw_commit(&bench, &tree, &[foreign.as_str()], "A commit with no stamp\n", false);
    bench.git(&["update-ref", &bench.full(), &top]);

    let status = bench.status();

    assert!(!status.contains("  reviewed"), "{}", status);
    assert!(
        status.starts_with(&format!("Not read:\n  {}  ", bench.id())) && status.contains("not as wb writes it"),
        "{}",
        status
    );
    assert!(
        status_of(&bench, "[stamp] reviewer round 1").contains("not counted: a stamp of another repository"),
        "{}",
        status
    );
}

#[test]
fn test_WB_BUILD_164_the_jobs_of_a_stamp_are_a_prefix_of_the_sources_at_the_tip_and_none_only_where_there_is_no_plan() {
    let bench = listed();
    bench.plan("The brakes hold.");
    bench.plan("And they hold in the wet.");
    let (first, second) = (
        blob(&bench, "The brakes hold.\n"),
        blob(&bench, "And they hold in the wet.\n"),
    );
    let base = bench.head();
    let stamp = |round: u32, jobs: &str| {
        raw_stamp(
            &bench,
            &format!(
                "[stamp] tester round {}\nrole: tester\nissue: 54\n{}base: {}\n",
                round, jobs, base
            ),
        )
    };
    stamp(1, &format!("job: {}\n", first));
    stamp(2, &format!("job: {}\njob: {}\n", first, second));
    stamp(3, &format!("job: {}\n", second));
    stamp(4, &format!("job: {}\njob: {}\n", second, first));
    stamp(5, &format!("job: {}\njob: {}\njob: {}\n", first, second, first));
    stamp(6, "job: none\n");

    let status = bench.status();

    for (round, counts) in [(1, true), (2, true), (3, false), (4, false), (5, false), (6, false)] {
        let line = status_of(&bench, &format!("[stamp] tester round {} ", round));
        assert_eq!(line.contains("signed by"), counts, "round {}: {}", round, status);
    }
}

#[test]
fn test_WB_BUILD_164_where_the_plan_is_removed_only_job_none_counts() {
    let bench = listed();
    bench.plan("The brakes hold.");
    let base = bench.head();
    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);
    assert_eq!(said.code, 0, "{}", said.err);
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: {}\nbase: {}\n",
            blob(&bench, "The brakes hold.\n"),
            base
        ),
    );
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );

    let status = bench.status();

    assert!(
        status_of(&bench, "[stamp] tester round 1").contains("not counted: a stamp of another repository"),
        "{}",
        status
    );
    assert!(
        status_of(&bench, "[stamp] reviewer round 1").contains("signed by"),
        "{}",
        status
    );
}

// ---- WB-BUILD-163: no commit at HEAD, no stamp (the review of #326) ----

#[test]
fn test_WB_BUILD_388_a_start_with_no_commit_at_head_is_refused_with_1_before_anything_is_written() {
    let bench = listed();
    bench.git(&["checkout", "-q", "--orphan", "lone"]);
    let before = bench.git(&["for-each-ref"]);

    // Changed by #299: `--ignore-branch` is gone (WB-BUILD-189), and no checkout of the plan's branch is asked for.
    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains("HEAD"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert!(bench.on_ref().is_empty(), "{:?}", bench.on_ref());
    assert_eq!(bench.sessions(), 0, "{:?}", bench.calls());
}

// ---- WB-BUILD-165: one line, naming what fails (the review of #326) ----

#[test]
fn test_WB_BUILD_165_a_stamp_of_another_repository_is_one_line_that_names_the_line_that_fails() {
    let bench = listed();
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: none\nbase: {}\n",
            "1".repeat(40)
        ),
    );
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: {}\nbase: {}\n",
            "2".repeat(40),
            base
        ),
    );

    let status = bench.status();

    let tester = status_of(&bench, "[stamp] tester round 1");
    let review = status_of(&bench, "[stamp] reviewer round 1");
    assert!(
        tester.contains("not counted: a stamp of another repository") && tester.contains("base"),
        "{}",
        status
    );
    assert!(
        review.contains("not counted: a stamp of another repository") && review.contains("`job:`"),
        "{}",
        status
    );
    assert!(!tester.contains("`job:`") && !review.contains("its base"), "{}", status);
    // One line each: the text of the reason holds no line break.
    assert_eq!(status.matches("a stamp of another repository").count(), 2, "{}", status);
}

// ---- WB-BUILD-163: a base is a commit object, not a tag (the review of #326) ----

#[test]
fn test_WB_BUILD_388_a_base_that_is_a_tag_object_is_not_counted() {
    let bench = listed();
    bench.git(&["tag", "-a", "-m", "A tag", "tagged", "HEAD"]);
    let tag = bench.git(&["rev-parse", "refs/tags/tagged"]).trim().to_string();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: none\nbase: {}\n",
            tag
        ),
    );

    let line = status_of(&bench, "[stamp] tester round 1");

    assert!(
        line.contains("not counted: a stamp of another repository") && line.contains("base"),
        "{}",
        bench.status()
    );
}

// ---- WB-BUILD-166 to WB-BUILD-170: the plan's ref as `wb` writes it (#327) ----

/// git in the repository with `input` on standard input, which must end with 0; what it printed, trimmed.
fn git_input(bench: &Bench, args: &[&str], input: &[u8]) -> String {
    use std::io::Write;
    let mut child = Command::new("git")
        .args(args)
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env_in(&bench.home.path))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let run = child.wait_with_output().unwrap();
    assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
    text(&run.stdout).trim().to_string()
}

/// The lines of `wb status 54` that say the plan's ref is not as `wb` writes it.
fn not_as_written(bench: &Bench) -> Vec<String> {
    bench
        .status()
        .lines()
        .filter(|line| line.contains("is not as wb writes it"))
        .map(str::to_string)
        .collect()
}

/// `wb start tester 54` refused with 1 because the plan's ref is not as `wb` writes it, with nothing written: no ref
/// moves and no session starts.
fn start_refused(bench: &Bench) {
    let before = bench.git(&["for-each-ref"]);
    let sessions = bench.sessions();
    let said = bench.start(&["tester", bench.id()]);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains("is not as wb writes it"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert_eq!(bench.sessions(), sessions, "{:?}", bench.calls());
}

/// A plan of `name` with `text`, as `wb plan -b <name>` writes it (#365, `common::plan_named`).
/// A job of `text` taken into the plan of `wb plan -b <name>`, made where it is not there: the plan's hash (#521).
fn plan_named(bench: &Bench, name: &str, text: &str) -> String {
    let vars = env_in(&bench.home.path);
    let run = |words: &[&str], input: &[u8]| git_in_env(&bench.repo.path, &vars, words, input);
    plan_named_by(&run, &bench.repo.path, name, text, "none")
}

#[test]
fn test_WB_BUILD_389_a_signed_stamp_spliced_in_by_a_signed_merge_counts_for_nothing_and_the_ref_is_refused() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let old = tip_of(&bench);
    let tree = bench
        .git(&["rev-parse", &format!("{}^{{tree}}", old)])
        .trim()
        .to_string();
    let base = bench.head();
    // Every commit signed by a key with `start`: a stamp on a chain of its own, and a merge of it that is a stamp too.
    let empty = bench.git(&["mktree"]).trim().to_string();
    let other = raw_commit(
        &bench,
        &empty,
        &[],
        &format!(
            "[stamp] coder round 1\nrole: coder\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
        true,
    );
    let merge = raw_commit(
        &bench,
        &tree,
        &[old.as_str(), other.as_str()],
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
        true,
    );
    bench.git(&["update-ref", &bench.full(), &merge]);

    let status = bench.status();

    assert!(
        !status.contains("  tested") && !status.contains("  built") && !status.contains("  reviewed"),
        "{}",
        status
    );
    let lines = not_as_written(&bench);
    assert_eq!(lines.len(), 1, "{}", status);
    assert!(lines[0].contains(&merge) && lines[0].contains("merge"), "{}", lines[0]);
    start_refused(&bench);
}

#[test]
fn test_WB_BUILD_389_an_unsigned_commit_on_top_of_signed_stamps_counts_for_nothing_and_start_is_refused() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &[
            "[stamp] reviewer round 1\nrole: reviewer\n",
            "[stamp] fixer round 1\nrole: fixer\n",
        ],
    );
    let commits = bench.on_ref();
    let (newest, first_bad) = (commits[0].clone(), commits[1].clone());

    let status = bench.status();

    assert!(!status.contains("  tested"), "{}", status);
    // One line, naming the first commit that is not as `wb` writes it.
    let lines = not_as_written(&bench);
    assert_eq!(lines.len(), 1, "{}", status);
    assert!(
        lines[0].contains(&first_bad) && lines[0].contains("unsigned"),
        "{}",
        lines[0]
    );
    assert!(!lines[0].contains(&newest), "{}", lines[0]);
    start_refused(&bench);
    assert_eq!(tip_of(&bench), newest);
}

#[test]
fn test_WB_BUILD_389_an_unsigned_tip_that_sets_the_plan_lets_no_stamp_count() {
    let bench = bench(false, false);
    // The ref of 54 begins with a stamp, and no commit of `wb plan` is on it but the one below (#766).
    bench.git(&["update-ref", "-d", &bench.full()]);
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: none\nbase: {}\n",
            bench.head()
        ),
    );
    // The tree of a plan with this text, from a plan of another name.
    let other = plan_named(&bench, "other", "The brakes hold.");
    let job = blob(&bench, "The brakes hold.\n");
    let base = bench.head();
    // A signed stamp that names that job, and an unsigned commit on top whose tree holds the plan.
    let stamp = raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: {}\nbase: {}\n",
            job, base
        ),
    );
    let tree = bench
        .git(&["rev-parse", &format!("refs/watchbill/plans/{}^{{tree}}", other)])
        .trim()
        .to_string();
    let top = raw_commit(
        &bench,
        &tree,
        &[stamp.as_str()],
        &format!("plan add 54\n\njob {}\n", job),
        false,
    );
    bench.git(&["update-ref", &bench.full(), &top]);

    let status = bench.status();

    assert!(
        !status.contains("  tested") && !status.contains("  reviewed"),
        "{}",
        status
    );
    let lines = not_as_written(&bench);
    assert_eq!(lines.len(), 1, "{}", status);
    assert!(lines[0].contains(&top) && lines[0].contains("unsigned"), "{}", lines[0]);
}

#[test]
fn test_WB_BUILD_389_an_unsigned_tip_with_a_removed_plan_lets_no_stamp_count() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    let base = bench.head();
    let stamp = raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );
    // An unsigned commit on top whose tree holds the marker of a plan removed.
    let marker = git_input(
        &bench,
        &["hash-object", "-w", "--stdin"],
        b"by: Ada Lovelace <ada@example.org>\ntime: 2026-11-25T10:00:00Z\n",
    );
    let mut entries = bench.git(&["ls-tree", &format!("{}^{{tree}}", stamp)]);
    entries.push_str(&format!("100644 blob {}\tremoved\n", marker));
    let tree = git_input(&bench, &["mktree"], entries.as_bytes());
    let top = raw_commit(&bench, &tree, &[stamp.as_str()], "plan remove 54\n", false);
    bench.git(&["update-ref", &bench.full(), &top]);

    let status = bench.status();

    assert!(
        !status.contains("  tested") && !status.contains("  reviewed"),
        "{}",
        status
    );
    let lines = not_as_written(&bench);
    assert_eq!(lines.len(), 1, "{}", status);
    assert!(lines[0].contains(&top), "{}", lines[0]);
}

#[test]
fn test_WB_BUILD_169_a_plan_commit_signed_by_a_key_without_accept_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    let plan = bench.on_ref()[0].clone();
    ok(&bench.start(&["tester", bench.id()]));
    // The list now holds Ada's key with `start` alone.
    bench.signers("ada", "start");

    let status = bench.status();

    assert!(!status.contains("  tested"), "{}", status);
    let lines = not_as_written(&bench);
    assert_eq!(lines.len(), 1, "{}", status);
    assert!(
        lines[0].contains(&plan) && lines[0].contains("without the role accept"),
        "{}",
        lines[0]
    );
    start_refused(&bench);
}

#[test]
fn test_WB_BUILD_389_a_line_of_commits_as_wb_writes_them_counts_as_before_and_plan_commits_are_signed() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    // A second job, as `wb plan add` of 0.12.0 wrote it; that `wb plan -b` says how its commit is signed before it
    // writes it is WB-JOB-14's, in tests/plan.rs.
    bench.plan("And they hold in the wet.");
    ok(&bench.start(&["tester", bench.id()]));
    assert!(
        bench
            .message(&bench.on_ref()[0])
            .starts_with("[stamp] tester round 2\n"),
        "{}",
        bench.message(&bench.on_ref()[0])
    );

    let status = bench.status();

    assert!(status.contains("  tested"), "{}", status);
    assert!(not_as_written(&bench).is_empty(), "{}", status);
    // The commits of the plan are signed by Ada's key, as git checks them.
    let allowed = bench.home.path.join("allowed");
    fs::write(&allowed, format!("ada@example.org {}\n", bench.public("ada"))).unwrap();
    let setting = format!("gpg.ssh.allowedSignersFile={}", allowed.display());
    let commits = bench.on_ref();
    // The second intake names the plan by its hash; the first, which the plan is named by, cannot (#521).
    assert!(
        bench
            .message(&commits[1])
            .starts_with(&format!("plan add {}\n", bench.id())),
        "{}",
        bench.message(&commits[1])
    );
    assert_eq!(commits[3], bench.id());
    for plan in [&commits[1], &commits[3]] {
        assert!(bench.message(plan).starts_with("plan add "), "{}", bench.message(plan));
        let verified = bench.run_in("git", &["-c", &setting, "verify-commit", plan], &bench.repo.path);
        assert!(verified.status.success(), "{}", text(&verified.stderr));
    }
    // A plan removed by `wb plan remove`, and a stamp after it: the line still counts. The stamps of the plan no longer
    // do (WB-BUILD-164), so the new stamp is round 1 again, and counts.
    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);
    assert_eq!(said.code, 0, "{}", said.err);
    assert!(
        said.out
            .contains("signed by ada@example.org, with the role accept in .watchbill/signers"),
        "{}",
        said.out
    );
    let removed = bench.on_ref()[0].clone();
    let verified = bench.run_in("git", &["-c", &setting, "verify-commit", &removed], &bench.repo.path);
    assert!(verified.status.success(), "{}", text(&verified.stderr));
    ok(&bench.start(&["tester", bench.id()]));
    let status = bench.status();
    assert!(not_as_written(&bench).is_empty(), "{}", status);
    assert!(
        status.contains(&format!(
            "[stamp] tester round 1  (on {}, signed by ada@example.org)",
            bench.full()
        )),
        "{}",
        status
    );
    assert!(status.contains("  tested"), "{}", status);
}

#[test]
fn test_WB_BUILD_390_plan_remove_on_a_ref_not_as_wb_writes_it_is_refused_with_1_before_writing() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] reviewer round 1\nrole: reviewer\n"],
    );
    let before = bench.git(&["for-each-ref"]);

    // `wb plan add` writes on no plan's ref since #364.
    let removed = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(removed.code, 1, "{}", removed.err);
    assert!(removed.err.contains("is not as wb writes it"), "{}", removed.err);
    assert!(!removed.out.contains("It writes:"), "{}", removed.out);
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_BUILD_169_plan_b_and_plan_remove_are_refused_with_1_before_writing_without_a_key_with_accept() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    bench.signers("ada", "start");
    let before = bench.git(&["for-each-ref"]);

    let added = bench.child_in(
        &bench.repo.path,
        "plan",
        &["-b", "54", "-m", "And they hold in the wet."],
    );
    let removed = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);
    let other = bench.child_in(&bench.repo.path, "plan", &["-b", "55", "-m", "The doors close."]);

    for said in [&added, &removed, &other] {
        assert_eq!(said.code, 1, "{}", said.err);
        assert!(
            said.err.contains(&bench.public("ada")) && said.err.contains("without the role accept"),
            "{}",
            said.err
        );
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert_eq!(bench.git(&["for-each-ref"]), before);

    // With no signing key set, the setting is named.
    bench.git(&["config", "--unset", "user.signingkey"]);
    let said = bench.child_in(&bench.repo.path, "plan", &["-b", "55", "-m", "The doors close."]);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains("user.signingkey"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_BUILD_169_with_the_list_on_the_branch_alone_plan_b_is_refused_with_1_naming_it_giving_no_key_line_and_writing_nothing(
) {
    let bench = bench_listed(false, false, false);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.child_in(&bench.repo.path, "plan", &["-b", "54", "-m", "The brakes hold."]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err
            .contains(".watchbill/signers is on plan-54, not on origin/main: it counts once it is merged"),
        "{}",
        said.err
    );
    assert!(!said.err.contains("roles="), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_TASK_252_with_no_list_plan_b_and_plan_remove_are_refused_with_1_and_write_nothing() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    // The list gone from `main`.
    bench.git(&["checkout", "-q", "main"]);
    bench.git(&["rm", "-q", "--", SIGNERS]);
    bench.git(&["commit", "-q", "-m", "No keys"]);
    bench.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    bench.git(&["checkout", "-q", "plan-54"]);
    let before = bench.git(&["for-each-ref"]);

    let added = bench.child_in(
        &bench.repo.path,
        "plan",
        &["-b", "54", "-m", "And they hold in the wet."],
    );
    let removed = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    for said in [&added, &removed] {
        assert_eq!(said.code, 1, "{}", said.err);
        assert!(
            said.err
                .contains(".watchbill/signers is on plan-54, not on origin/main: it counts once it is merged"),
            "{}",
            said.err
        );
        assert!(!said.err.contains("roles="), "{}", said.err);
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

/// The list on `main` and `origin/main` holds no key line: it is there, so it is not "elsewhere", and the step is given.
fn list_with_no_key(bench: &Bench) {
    bench.git(&["checkout", "-q", "main"]);
    fs::write(bench.repo.path.join(SIGNERS), "# no keys yet\n").unwrap();
    bench.git(&["add", "--", SIGNERS]);
    bench.git(&["commit", "-q", "-m", "A list with no key"]);
    bench.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
}

/// The list in no tree: not on `main`, `origin/main` or `plan-54`, and not in the working tree (left on `plan-54`).
fn list_nowhere(bench: &Bench) {
    for branch in ["main", "plan-54"] {
        bench.git(&["checkout", "-q", branch]);
        if bench.repo.path.join(SIGNERS).exists() {
            bench.git(&["rm", "-q", "--", SIGNERS]);
            bench.git(&["commit", "-q", "-m", "No keys"]);
        }
        if branch == "main" {
            bench.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        }
    }
    assert!(!bench.repo.path.join(SIGNERS).exists());
}

/// The refusal is of the list that is nowhere (not "elsewhere"), and it gives the step.
fn assert_step_given(err: &str, role: &str) {
    assert!(err.contains("no .watchbill/signers on origin/main"), "{}", err);
    assert!(err.contains(&format!("roles=\"{}\"", role)), "{}", err);
    assert!(err.contains("A person adds one line"), "{}", err);
}

#[test]
fn test_WB_TASK_252_with_no_key_in_the_list_the_start_is_refused_with_1_writes_nothing_and_says_how_to_add_a_key() {
    // Only `start` has this case apart: with the list in no tree, `wb check` refuses first and no key line is given.
    let bench = bench(false, false);
    list_with_no_key(&bench);
    bench.git(&["checkout", "-q", "plan-54"]);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.start(&["tester", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains("roles=\"start\""), "{}", said.err);
    assert!(said.err.contains("A person adds one line"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
    assert!(bench.on_ref().is_empty(), "{:?}", bench.on_ref());
    assert!(
        bench
            .calls()
            .iter()
            .all(|call| !call.starts_with("post ") && call != "start"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_TASK_252_with_the_list_nowhere_plan_b_is_refused_with_1_and_says_how_to_add_a_key() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    list_nowhere(&bench);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.child_in(
        &bench.repo.path,
        "plan",
        &["-b", "54", "-m", "And they hold in the wet."],
    );

    assert_eq!(said.code, 1, "{}", said.err);
    assert_step_given(&said.err, "accept");
    assert!(!said.out.contains("It writes:"), "{}", said.out);
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_TASK_252_with_the_list_nowhere_plan_remove_is_refused_with_1_and_says_how_to_add_a_key() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    list_nowhere(&bench);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert_step_given(&said.err, "accept");
    assert!(!said.out.contains("It writes:"), "{}", said.out);
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_BUILD_170_plan_show_says_the_ref_is_not_as_wb_writes_it() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] reviewer round 1\nrole: reviewer\n"],
    );
    let top = tip_of(&bench);

    let run = bench.wb(&["plan", "show", bench.id()]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    let lines: Vec<&str> = out
        .lines()
        .filter(|line| line.contains("is not as wb writes it"))
        .collect();
    assert_eq!(lines.len(), 1, "{}", out);
    assert!(lines[0].contains(&top), "{}", out);
}

#[test]
fn test_WB_BUILD_170_the_readme_says_what_the_ref_as_wb_writes_it_is_and_how_a_person_repairs_it() {
    let readme = manual();
    assert!(readme.contains("as `wb` writes it"), "README.md");
    assert!(readme.contains("Repairing the plan's ref"), "README.md");
    assert!(readme.contains("git push --force-with-lease origin"), "README.md");
    assert!(readme.contains("holds no plan, or a removed one,"), "README.md");
}

// ---- The review of PR #328 ----

/// The tree of `commit` with an entry `name` more, a blob of `text`.
fn tree_with(bench: &Bench, commit: &str, name: &str, text: &[u8]) -> String {
    let blob = git_input(bench, &["hash-object", "-w", "--stdin"], text);
    let mut entries = bench.git(&["ls-tree", &format!("{}^{{tree}}", commit)]);
    entries.push_str(&format!("100644 blob {}\t{}\n", blob, name));
    git_input(bench, &["mktree"], entries.as_bytes())
}

/// The tree of `commit`.
fn tree_of(bench: &Bench, commit: &str) -> String {
    bench
        .git(&["rev-parse", &format!("{}^{{tree}}", commit)])
        .trim()
        .to_string()
}

#[test]
fn test_WB_BUILD_390_a_bad_ref_voids_the_acceptance_a_planner_round_voided_and_prompt_is_refused() {
    let bench = bench(false, false);
    bench.issue_file();
    // A signed planner round after the acceptance voids it.
    stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] planner round 1\nrole: planner\ntime: 2999-01-01T00:00:00Z\n"],
    );
    let mut with_round = vec!["coder", bench.id(), "--round", "1"];
    with_round.extend(REST);
    let mut without = vec!["coder", bench.id()];
    without.extend(REST);
    assert_eq!(bench.prompt(&with_round).code, 1);
    assert!(!bench.status().contains("  accepted"), "{}", bench.status());

    // One unsigned commit on top: nothing on the ref counts, and the void stays.
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] tester round 1\nrole: tester\n"],
    );
    let top = tip_of(&bench);

    for args in [&with_round, &without] {
        let said = bench.prompt(args);
        assert_eq!(said.code, 1, "{}", said.err);
        assert!(said.out.is_empty(), "{}", said.out);
        assert!(
            said.err.contains("is not as wb writes it") && said.err.contains(&top),
            "{}",
            said.err
        );
    }
    let status = bench.status();
    assert!(!status.contains("  accepted"), "{}", status);
    assert_eq!(not_as_written(&bench).len(), 1, "{}", status);
}

#[test]
fn test_WB_BUILD_390_plan_accept_on_a_bad_ref_is_refused_with_1_and_writes_nothing() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    bench.file_on_ref(&BARE_ISSUE.replace("{issue}", bench.id()));
    unsigned_stamps_on_ref(
        &bench.repo.path,
        bench.id(),
        &["[stamp] reviewer round 1\nrole: reviewer\n"],
    );
    let before = bench.git(&["for-each-ref"]);

    let run = bench.wb(&["accept", "--no-commit", bench.id()]);

    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("is not as wb writes it"),
        "{}",
        text(&run.stderr)
    );
    assert!(!bench
        .repo
        .path
        .join(format!(".watchbill/plans/{}.accepted", bench.id()))
        .exists());
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_BUILD_389_a_signed_stamp_whose_tree_marks_the_plan_removed_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    let tip = tip_of(&bench);
    // A stamp signed by a key with `start`, whose tree adds the marker of `wb plan remove`.
    let tree = tree_with(
        &bench,
        &tip,
        "removed",
        b"by: Ada Lovelace <ada@example.org>\ntime: 2026-11-26T10:00:00Z\n",
    );
    let stamp = raw_commit(
        &bench,
        &tree,
        &[tip.as_str()],
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            bench.head()
        ),
        true,
    );
    bench.git(&["update-ref", &bench.full(), &stamp]);

    let status = bench.status();

    assert!(
        !status.contains("  tested") && !status.contains("  reviewed"),
        "{}",
        status
    );
    let lines = not_as_written(&bench);
    assert_eq!(lines.len(), 1, "{}", status);
    assert!(lines[0].contains(&stamp) && lines[0].contains("tree"), "{}", lines[0]);
    start_refused(&bench);
}

#[test]
fn test_WB_BUILD_389_a_signed_marker_whose_tree_is_not_its_parents_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    ok(&bench.start(&["tester", bench.id()]));
    let tip = tip_of(&bench);
    let tree = tree_with(&bench, &tip, "extra", b"more\n");
    let marker = raw_commit(
        &bench,
        &tree,
        &[tip.as_str()],
        &format!(
            "[revert] tester round 2\nissue: 54\njob: none\nbase: {}\n",
            bench.head()
        ),
        true,
    );
    bench.git(&["update-ref", &bench.full(), &marker]);

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(lines[0].contains(&marker) && lines[0].contains("tree"), "{}", lines[0]);
}

#[test]
fn test_WB_BUILD_167_a_side_chain_is_named_by_its_merge_and_the_commit_before_it_keeps_every_genuine_stamp() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    ok(&bench.start(&["tester", bench.id()]));
    let (a2, a1) = (bench.on_ref()[0].clone(), bench.on_ref()[1].clone());
    let base = bench.head();
    // An unsigned side commit after a1, and a signed merge of a2 and it.
    let side = raw_commit(
        &bench,
        &tree_of(&bench, &a1),
        &[a1.as_str()],
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
        false,
    );
    let merge = raw_commit(
        &bench,
        &tree_of(&bench, &a2),
        &[a2.as_str(), side.as_str()],
        &format!(
            "[stamp] coder round 1\nrole: coder\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
        true,
    );
    bench.git(&["update-ref", &bench.full(), &merge]);

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(lines[0].contains(&merge) && !lines[0].contains(&side), "{}", lines[0]);
    // The repair the README gives: the ref moved to the commit before the one named holds both rounds.
    bench.git(&["update-ref", &bench.full(), &format!("{}^", merge)]);
    let status = bench.status();
    assert!(not_as_written(&bench).is_empty(), "{}", status);
    assert!(
        status.contains(&format!(
            "[stamp] tester round 2  (on {}, signed by ada@example.org)",
            bench.full()
        )),
        "{}",
        status
    );
}

#[test]
fn test_WB_BUILD_167_a_side_chain_with_its_own_root_is_named_by_its_merge() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let tip = tip_of(&bench);
    let empty = bench.git(&["mktree"]).trim().to_string();
    let root = raw_commit(&bench, &empty, &[], "A commit of another chain\n", false);
    let merge = raw_commit(
        &bench,
        &tree_of(&bench, &tip),
        &[tip.as_str(), root.as_str()],
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            bench.head()
        ),
        true,
    );
    bench.git(&["update-ref", &bench.full(), &merge]);

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(lines[0].contains(&merge) && !lines[0].contains(&root), "{}", lines[0]);
    bench.git(&["update-ref", &bench.full(), &format!("{}^", merge)]);
    assert!(not_as_written(&bench).is_empty(), "{}", bench.status());
    assert!(bench.status().contains("  tested"), "{}", bench.status());
}

#[test]
fn test_WB_BUILD_389_a_graft_of_this_machine_hides_no_stamp() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    ok(&bench.start(&["tester", bench.id()]));
    // A graft that makes the tip a commit with no parent, on this machine alone.
    let git_dir = bench.git(&["rev-parse", "--absolute-git-dir"]).trim().to_string();
    fs::create_dir_all(Path::new(&git_dir).join("info")).unwrap();
    // The stamp, before the end of the session that `wb start` writes after it (#366).
    fs::write(
        Path::new(&git_dir).join("info/grafts"),
        format!("{}\n", bench.on_ref()[0]),
    )
    .unwrap();

    let status = bench.status();

    assert!(
        status.contains(&format!(
            "[stamp] tester round 1  (on {}, signed by ada@example.org)",
            bench.full()
        )),
        "{}",
        status
    );
    ok(&bench.start(&["tester", bench.id()]));
    assert!(
        bench
            .message(&bench.on_ref()[0])
            .starts_with("[stamp] tester round 3\n"),
        "{}",
        bench.message(&bench.on_ref()[0])
    );
}

#[test]
fn test_WB_BUILD_389_in_a_shallow_repository_the_ref_is_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    ok(&bench.start(&["tester", bench.id()]));
    let git_dir = bench.git(&["rev-parse", "--absolute-git-dir"]).trim().to_string();
    fs::write(Path::new(&git_dir).join("shallow"), format!("{}\n", tip_of(&bench))).unwrap();

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(lines[0].contains("shallow"), "{}", lines[0]);
    assert!(!bench.status().contains("  tested"), "{}", bench.status());
    start_refused(&bench);
}

#[test]
fn test_WB_BUILD_389_a_ref_at_an_annotated_tag_or_a_tree_is_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let tip = tip_of(&bench);
    bench.git(&["tag", "-a", "-m", "A tag", "on-the-ref", &tip]);
    let tag = bench.git(&["rev-parse", "refs/tags/on-the-ref"]).trim().to_string();
    bench.git(&["update-ref", &bench.full(), &tag]);

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(lines[0].contains("tag"), "{}", lines[0]);
    assert!(!bench.status().contains("  tested"), "{}", bench.status());
    start_refused(&bench);

    bench.git(&["update-ref", &bench.full(), &tree_of(&bench, &tip)]);
    let lines = not_as_written(&bench);
    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(lines[0].contains("tree"), "{}", lines[0]);
}

// The cases WB-BUILD-166 lists that 3b3d8ca built with no test of their own (the review of #328, note 10).

#[test]
fn test_WB_BUILD_389_a_signed_commit_of_another_kind_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let tip = tip_of(&bench);
    let other = raw_commit(
        &bench,
        &tree_of(&bench, &tip),
        &[tip.as_str()],
        "A note on the ref\n",
        true,
    );
    bench.git(&["update-ref", &bench.full(), &other]);

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(
        lines[0].contains(&other) && lines[0].contains("neither a stamp"),
        "{}",
        lines[0]
    );
    assert!(!bench.status().contains("  tested"), "{}", bench.status());
}

#[test]
fn test_WB_BUILD_389_a_commit_over_64_kib_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let padding = "x".repeat(70 * 1024);
    let big = raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n\n{}\n",
            bench.head(),
            padding
        ),
    );

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(
        lines[0].contains(&big) && lines[0].contains("larger than 64 KiB"),
        "{}",
        lines[0]
    );
    assert!(!bench.status().contains("  tested"), "{}", bench.status());
}

#[test]
fn test_WB_BUILD_389_a_stamp_signed_by_a_key_with_accept_alone_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    // The stamp, before the end of the session that `wb start` writes after it (#366).
    let stamp = bench.on_ref()[0].clone();
    bench.signers("ada", "accept");

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(
        lines[0].contains(&stamp) && lines[0].contains("without the role start"),
        "{}",
        lines[0]
    );
}

#[test]
fn test_WB_BUILD_389_an_octopus_merge_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let tip = tip_of(&bench);
    let base = bench.head();
    let empty = bench.git(&["mktree"]).trim().to_string();
    let stamp = |role: &str| {
        format!(
            "[stamp] {} round 1\nrole: {}\nissue: 54\njob: none\nbase: {}\n",
            role, role, base
        )
    };
    let one = raw_commit(&bench, &empty, &[], &stamp("coder"), true);
    let two = raw_commit(&bench, &empty, &[], &stamp("reviewer"), true);
    let octopus = raw_commit(
        &bench,
        &tree_of(&bench, &tip),
        &[tip.as_str(), one.as_str(), two.as_str()],
        &stamp("fixer"),
        true,
    );
    bench.git(&["update-ref", &bench.full(), &octopus]);

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(
        lines[0].contains(&octopus) && lines[0].contains("merge of 3 commits"),
        "{}",
        lines[0]
    );
}

#[test]
fn test_WB_BUILD_170_the_readme_says_a_forced_push_to_a_chain_all_signed_is_not_seen() {
    let readme = manual();
    assert!(readme.contains("A forced push to another chain"), "README.md");
    assert!(readme.contains("only the holders of the keys"), "README.md");
}

// ---- WB-JOB-285 (WB-JOB-46 before #521), 47 and 48: the rounds of a plan removed (#329) ----

#[test]
fn test_WB_JOB_285_plan_remove_says_how_many_rounds_of_each_role_stop_counting_before_it_writes() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    ok(&bench.start(&["tester", bench.id()]));
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: {}\nbase: {}\n",
            blob(&bench, "The brakes hold.\n"),
            base
        ),
    );

    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(said.code, 0, "{}", said.err);
    let line = said
        .out
        .lines()
        .find(|line| line.contains("stop counting"))
        .unwrap_or_else(|| panic!("{}", said.out));
    assert!(
        line.contains(&bench.full()) && line.contains("tester 2") && line.contains("reviewer 1"),
        "{}",
        said.out
    );
    assert!(
        said.out.find("stop counting").unwrap() < said.out.find("Wrote ").unwrap(),
        "{}",
        said.out
    );
}

#[test]
fn test_WB_JOB_285_plan_remove_of_a_plan_with_no_round_says_that_none_is_counted() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");

    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(said.code, 0, "{}", said.err);
    let line = said
        .out
        .lines()
        .find(|line| line.contains(&bench.full()) && line.contains("no round"))
        .unwrap_or_default();
    assert!(!line.is_empty(), "{}", said.out);
}

#[test]
fn test_WB_JOB_47_status_names_a_stamp_of_the_plan_removed_and_a_foreign_stamp_keeps_its_line() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    let base = bench.head();
    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);
    assert_eq!(said.code, 0, "{}", said.err);
    let short = bench.git(&["rev-parse", "--short", &tip_of(&bench)]).trim().to_string();
    // A signed stamp whose `job:` line names no plan this ref ever held.
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: {}\nbase: {}\n",
            blob(&bench, "A plan of another repository.\n"),
            base
        ),
    );

    let status = bench.status();

    let own = status_of(&bench, "[stamp] tester round 1");
    assert!(
        own.contains(&format!("not counted: made under the plan removed in {}", short)),
        "{}",
        status
    );
    assert!(!own.contains("another repository"), "{}", status);
    let foreign = status_of(&bench, "[stamp] reviewer round 1");
    assert!(
        foreign.contains("not counted: a stamp of another repository"),
        "{}",
        status
    );
}

#[test]
fn test_WB_JOB_48_on_a_bad_ref_list_and_show_do_not_believe_the_tip_s_removed() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);
    assert_eq!(said.code, 0, "{}", said.err);
    // An unsigned commit on top keeps the marker in its tree, and makes the ref not as wb writes it.
    let tip = tip_of(&bench);
    let tree = bench
        .git(&["rev-parse", &format!("{}^{{tree}}", tip)])
        .trim()
        .to_string();
    let top = raw_commit(
        &bench,
        &tree,
        &[tip.as_str()],
        "[stamp] reviewer round 1\nrole: reviewer\n",
        false,
    );
    bench.git(&["update-ref", &bench.full(), &top]);

    let list = bench.wb(&["plan", "list"]);
    let show = bench.wb(&["plan", "show", bench.id()]);

    assert_eq!(code(&list), Some(0), "{}", text(&list.stderr));
    assert_eq!(text(&list.stdout), "");
    let said = text(&list.stderr);
    assert!(
        said.contains(&bench.full()) && said.contains("is not as wb writes it") && said.contains("unknown"),
        "{}",
        said
    );
    let out = text(&show.stdout);
    assert_eq!(code(&show), Some(0), "{}{}", out, text(&show.stderr));
    assert!(
        out.contains("is not as wb writes it") && out.contains("state: unknown"),
        "{}",
        out
    );
    assert!(
        !out.contains("was removed") && !text(&show.stderr).contains("was removed"),
        "{}{}",
        out,
        text(&show.stderr)
    );
}

#[test]
fn test_WB_JOB_48_the_readme_says_to_look_at_the_merges_other_parents_before_moving_the_ref() {
    let readme = manual();
    assert!(
        readme.contains("git log --graph refs/watchbill/plans/<plan>"),
        "README.md"
    );
    assert!(readme.contains("other parents"), "README.md");
}

// ---- The review of PR #330 ----

#[test]
fn test_WB_JOB_47_on_a_bad_ref_no_stamp_is_said_to_be_made_under_a_plan_removed() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));
    // An unsigned commit that only adds the marker on top of the live plan: wb did not write it.
    let tip = tip_of(&bench);
    let marker = git_input(
        &bench,
        &["hash-object", "-w", "--stdin"],
        b"by: Ada Lovelace <ada@example.org>\ntime: 2026-11-25T10:00:00Z\n",
    );
    let mut entries = bench.git(&["ls-tree", &format!("{}^{{tree}}", tip)]);
    entries.push_str(&format!("100644 blob {}\tremoved\n", marker));
    let tree = git_input(&bench, &["mktree"], entries.as_bytes());
    let top = raw_commit(&bench, &tree, &[tip.as_str()], "plan remove 54\n", false);
    bench.git(&["update-ref", &bench.full(), &top]);

    let status = bench.status();

    assert!(!status.contains("made under the plan removed"), "{}", status);
    assert!(
        status.starts_with(&format!("Not read:\n  {}  ", bench.id())) && status.contains("Nothing on it counts"),
        "{}",
        status
    );
    let line = status_of(&bench, "[stamp] tester round 1");
    assert!(line.contains("nothing on the ref counts"), "{}", status);
    assert_eq!(not_as_written(&bench).len(), 1, "{}", status);
}

#[test]
fn test_WB_JOB_47_a_stamp_after_the_removing_commit_keeps_the_line_of_another_repository() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    let base = bench.head();
    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);
    assert_eq!(said.code, 0, "{}", said.err);
    raw_stamp(
        &bench,
        &format!(
            "[stamp] tester round 1\nrole: tester\nissue: 54\njob: {}\nbase: {}\n",
            blob(&bench, "The brakes hold.\n"),
            base
        ),
    );

    let status = bench.status();

    let line = status_of(&bench, "[stamp] tester round 1");
    assert!(
        line.contains("not counted: a stamp of another repository"),
        "{}",
        status
    );
    assert!(!status.contains("made under the plan removed"), "{}", status);
}

#[test]
fn test_WB_JOB_285_plan_remove_says_no_round_counts_again_where_every_round_was_made_under_the_plan() {
    let bench = bench(false, false);
    // Since #521 a plan's ref starts with its first commit, so no round on it is made before the plan: the round under
    // the plan stops counting, and none counts again.
    bench.plan("The brakes hold.");
    ok(&bench.start(&["tester", bench.id()]));

    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(said.code, 0, "{}", said.err);
    assert!(!said.out.contains("count again"), "{}", said.out);
    let stop = said
        .out
        .lines()
        .find(|line| line.contains("stop counting"))
        .unwrap_or_else(|| panic!("{}", said.out));
    assert!(
        stop.contains(&bench.full()) && stop.contains("tester 1"),
        "{}",
        said.out
    );
    assert!(
        said.out.find("stop counting").unwrap() < said.out.find("Wrote ").unwrap(),
        "{}",
        said.out
    );
}

#[test]
fn test_WB_JOB_285_plan_remove_says_the_rounds_of_its_own_ref_and_leaves_another_plan_alone() {
    // A plan has one name since #365: another plan of the same text is a plan of its own, and keeps its ref.
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    let other_ref = format!(
        "refs/watchbill/plans/{}",
        plan_named(&bench, "other", "The brakes hold.")
    );
    let other = bench.git(&["rev-parse", &other_ref]);
    ok(&bench.start(&["tester", bench.id()]));

    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(said.code, 0, "{}", said.err);
    let first = said
        .out
        .lines()
        .find(|line| line.contains("stop counting") && line.contains(&bench.full()))
        .unwrap_or_default();
    assert!(first.contains("tester 1"), "{}", said.out);
    assert!(!said.out.contains(&other_ref), "{}", said.out);
    assert_eq!(bench.git(&["rev-parse", &other_ref]), other);
}

#[test]
fn test_WB_JOB_285_a_ledger_that_cannot_be_read_ends_plan_remove_with_1_and_writes_nothing() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    let tip = tip_of(&bench);
    // A commit whose parent is an object this repository does not have.
    let commit = format!(
        "tree {}\nparent {}\nauthor A <a@example.org> 1 +0000\ncommitter A <a@example.org> 1 +0000\n\nplan add 54\n",
        tree_of(&bench, &tip),
        "1".repeat(40)
    );
    let broken = git_input(
        &bench,
        &["hash-object", "-t", "commit", "-w", "--literally", "--stdin"],
        commit.as_bytes(),
    );
    bench.git(&["update-ref", &bench.full(), &broken]);
    let before = bench.git(&["for-each-ref"]);

    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("Nothing written"), "{}", said.err);
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

#[test]
fn test_WB_JOB_45_the_help_and_the_page_of_plan_say_unknown_the_line_of_list_and_the_rounds_of_remove() {
    let help = watchbill::layout::help_of("plan", watchbill::USAGE).unwrap();
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    let page = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/man/wb-plan.1"));
    let page = page
        .replace("\\-", "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for text in [&help, &page] {
        assert!(text.contains("state: unknown"), "{}", text);
        assert!(
            text.contains("ends with 0 as it does for a bad ref with a live plan"),
            "{}",
            text
        );
        assert!(text.contains("is said on standard error as unknown"), "{}", text);
        assert!(
            text.contains("which rounds stop counting and which count again"),
            "{}",
            text
        );
    }
}

#[test]
fn test_WB_JOB_48_the_readme_does_not_say_always_where_a_merge_may_name_a_side_chain() {
    let readme = manual();
    assert!(
        !readme.contains("is always the last that is as `wb` writes it"),
        "README.md"
    );
    assert!(
        readme
            .contains("Where a merge's first parent is a side chain, the line of first parents runs along that chain"),
        "README.md"
    );
    assert!(
        readme.contains("move the ref back to the last commit of the ref's own line"),
        "README.md"
    );
}

#[test]
fn test_WB_JOB_285_plan_remove_names_a_job_none_stamp_placed_after_the_plan_that_counts_again() {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    let base = bench.head();
    raw_stamp(
        &bench,
        &format!(
            "[stamp] reviewer round 1\nrole: reviewer\nissue: 54\njob: none\nbase: {}\n",
            base
        ),
    );

    let said = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);

    assert_eq!(said.code, 0, "{}", said.err);
    let again = said
        .out
        .lines()
        .find(|line| line.contains("count again"))
        .unwrap_or_else(|| panic!("{}", said.out));
    assert!(
        again.contains(&bench.full()) && again.contains("reviewer 1"),
        "{}",
        said.out
    );
}

// ---- WB-TASK-64 to WB-TASK-68: wb signs with a key of its own setting, `watchbill.signingkey` (#340) ----
//
// A person who signs with GPG has `gpg.format openpgp` and a GPG `user.signingkey`. No GPG key is made or needed here:
// the tests show that `wb` signs with the SSH key of `watchbill.signingkey`, checked against `.watchbill/signers`, and
// that the person's config is as it was. Every test makes its own keys and runs in the home folder of its bench.

/// The id of a GPG key, as a person who signs with GPG has it in `user.signingkey`. No such key is there.
const GPG_KEY: &str = "3AA5C34371567BD2";

/// How `watchbill.signingkey` names Ada's key: the private key's file, the public key's file, or the key itself.
#[derive(Clone, Copy)]
enum Form {
    Private,
    Public,
    Literal,
}

impl Bench {
    /// The files of git's config here, each with its bytes where it is there: the repository's, and the person's.
    fn config_files(&self) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        [
            self.repo.path.join(".git").join("config"),
            self.home.path.join(".gitconfig"),
            self.home.path.join(".config").join("git").join("config"),
        ]
        .into_iter()
        .map(|path| {
            let bytes = fs::read(&path).ok();
            (path, bytes)
        })
        .collect()
    }

    /// git's config of `scope` (`--local` or `--global`): the key set to the value.
    fn set_config(&self, scope: &str, key: &str, value: &str) {
        self.git(&["config", scope, key, value]);
    }

    /// Makes git's config that of a person who signs with GPG: the SSH setting of the bench is taken out of the
    /// repository, and `gpg.format openpgp` and a GPG `user.signingkey` are set in the person's file where `global`,
    /// else in the repository's.
    fn gpg_signer(&self, global: bool) {
        for key in ["gpg.format", "user.signingkey"] {
            let _ = self.run_in("git", &["config", "--local", "--unset", key], &self.repo.path);
        }
        let scope = if global { "--global" } else { "--local" };
        self.set_config(scope, "gpg.format", "openpgp");
        self.set_config(scope, "user.signingkey", GPG_KEY);
    }

    /// Sets `watchbill.signingkey` to Ada's key in `form`, in the person's file where `global`, else in the repository's.
    /// Where git is handed the key itself, no agent is there to sign with it: a program of the test, `gpg.ssh.program` of
    /// the repository, signs with Ada's private key instead of the agent.
    fn own_key(&self, form: Form, global: bool) {
        let private = self.key("ada");
        let value = match form {
            Form::Private => private.display().to_string(),
            Form::Public => format!("{}.pub", private.display()),
            Form::Literal => {
                let program = self.home.path.join("sign-with-ada");
                script(
                    &program,
                    &format!(
                        "unset SSH_AUTH_SOCK SSH_AGENT_PID\nn=$#\nwhile [ $n -gt 0 ]; do\n  a=$1; shift; n=$((n-1))\n  case \"$a\" in\n    -U) ;;\n    -f) grep -qF '{}' \"$1\" || {{ echo \"the key file git gave is not Ada's public key\" >&2; exit 1; }}; set -- \"$@\" -f '{}'; shift; n=$((n-1)) ;;\n    *) set -- \"$@\" \"$a\" ;;\n  esac\ndone\nexec ssh-keygen \"$@\"\n",
                        self.public("ada"),
                        private.display()
                    ),
                );
                self.set_config("--local", "gpg.ssh.program", program.to_str().unwrap());
                format!("key::{}", self.public("ada"))
            }
        };
        self.set_config(
            if global { "--global" } else { "--local" },
            "watchbill.signingkey",
            &value,
        );
    }

    /// The commits under `refs/watchbill/` (the plans' refs and the jobs'), one to a line.
    fn watchbill_commits(&self) -> Vec<String> {
        self.git(&["rev-list", "--glob=refs/watchbill/*"])
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Whether git, given Ada's key as the one that is allowed, passes `object` with `verb` (`verify-commit`, `verify-tag`).
    /// It checks with `ssh-keygen` itself: the signing program of the `key::` test, which names the private key in place of
    /// the file of the list, is not the one that verifies.
    fn passes(&self, verb: &str, object: &str) -> bool {
        let allowed = self.home.path.join("allowed");
        fs::write(&allowed, format!("ada@example.org {}\n", self.public("ada"))).unwrap();
        let setting = format!("gpg.ssh.allowedSignersFile={}", allowed.display());
        self.run_in(
            "git",
            &[
                "-c",
                "gpg.format=ssh",
                "-c",
                "gpg.ssh.program=ssh-keygen",
                "-c",
                &setting,
                verb,
                object,
            ],
            &self.repo.path,
        )
        .status
        .success()
    }
}

/// A bench with a plan of one job, its file on the plan's ref, and git signing with Ada's key as `bench` sets it: all
/// that a test needs written before the config is changed. The plan's file is not accepted yet.
fn own_bench() -> Bench {
    let bench = bench(false, false);
    bench.plan("The brakes hold.");
    // A source of the acceptance's own second counts as after it (#290): the acceptance comes in the next second.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    planner_read(&bench.repo.path, bench.id());
    bench.file_on_ref(
        &BARE_ISSUE
            .replace("{issue}", bench.id())
            .replace("  tester: []", "  tester: [src/brake.c]"),
    );
    bench
}

/// The commands that sign, each refused: `wb accept` in a bench whose plan is not accepted, and `wb start` and
/// `wb plan -b` in one whose plan is accepted already (an acceptance is not made twice, and that is looked at before
/// the signing; a start needs one). The config of each is made by `configure` after the acceptance, so that it is
/// Ada's that accepted. Each must end with 1, leave every ref as it was and start nothing; `wanted` is given the words
/// of each refusal.
fn refused(configure: &dyn Fn(&Bench), wanted: &dyn Fn(&Bench, &str)) {
    let fresh = own_bench();
    configure(&fresh);
    let before = fresh.git(&["for-each-ref"]);
    let accepted = fresh.wb(&["accept", "--no-commit", fresh.id()]);
    assert_eq!(
        code(&accepted),
        Some(1),
        "{}{}",
        text(&accepted.stdout),
        text(&accepted.stderr)
    );
    wanted(&fresh, &text(&accepted.stderr));
    assert_eq!(fresh.git(&["for-each-ref"]), before);

    let held = own_bench();
    let first = held.wb(&["accept", "--no-commit", held.id()]);
    assert_eq!(code(&first), Some(0), "{}{}", text(&first.stdout), text(&first.stderr));
    configure(&held);
    let before = held.git(&["for-each-ref"]);
    let started = held.start(&["tester", held.id()]);
    let added = held.child_in(
        &held.repo.path,
        "plan",
        &["-b", "54", "-m", "And they hold in the wet."],
    );
    assert_eq!(started.code, 1, "{}", started.err);
    assert_eq!(added.code, 1, "{}", added.err);
    wanted(&held, &started.err);
    wanted(&held, &added.err);
    assert_eq!(held.sessions(), 0);
    assert_eq!(held.git(&["for-each-ref"]), before);
}

/// What `wb` writes with a key, in one order: the acceptance of the plan, a start (its stamp), a job taken in, and the
/// plan removed (a commit of the plan). Each must end with 0. What was written after `known` is then checked: every
/// commit and the tag are signed by Ada's key, as git checks them against a list of her key alone.
fn writes_signed_by_ada(bench: &Bench) {
    let known = bench.watchbill_commits();
    let accepted = bench.wb(&["accept", "--no-commit", bench.id()]);
    assert_eq!(
        code(&accepted),
        Some(0),
        "{}{}",
        text(&accepted.stdout),
        text(&accepted.stderr)
    );
    ok(&bench.start(&["tester", bench.id()]));
    let added = bench.child_in(
        &bench.repo.path,
        "plan",
        &["-b", "54", "-m", "And they hold in the wet."],
    );
    assert_eq!(added.code, 0, "{}{}", added.out, added.err);
    let removed = bench.child_in(&bench.repo.path, "plan", &["remove", bench.id()]);
    assert_eq!(removed.code, 0, "{}{}", removed.out, removed.err);
    let fresh: Vec<String> = bench
        .watchbill_commits()
        .into_iter()
        .filter(|commit| !known.contains(commit))
        .collect();
    // The stamp and its end, the job, and the commit that removes the plan.
    assert!(fresh.len() >= 4, "{:?}", fresh);
    for commit in &fresh {
        assert!(
            bench.passes("verify-commit", commit),
            "{} is not signed by Ada's key",
            commit
        );
    }
    let tags = bench.git(&["for-each-ref", "--format=%(refname)", "refs/tags/watchbill/"]);
    let tags: Vec<&str> = tags.lines().collect();
    assert_eq!(tags.len(), 1, "{:?}", tags);
    assert!(
        bench.passes("verify-tag", tags[0]),
        "{} is not signed by Ada's key",
        tags[0]
    );
}

#[test]
fn test_WB_TASK_64_with_watchbill_signingkey_the_private_key_file_accept_start_plan_b_and_a_plan_commit_sign_with_it_whatever_gpg_says(
) {
    let bench = own_bench();
    bench.gpg_signer(false);
    bench.own_key(Form::Private, false);

    writes_signed_by_ada(&bench);
}

#[test]
fn test_WB_TASK_64_with_watchbill_signingkey_the_public_key_file_it_signs_with_that_key() {
    let bench = own_bench();
    bench.gpg_signer(false);
    bench.own_key(Form::Public, false);

    writes_signed_by_ada(&bench);
}

#[test]
fn test_WB_TASK_64_with_watchbill_signingkey_written_as_key_colon_colon_the_key_it_signs_with_that_key() {
    let bench = own_bench();
    bench.gpg_signer(false);
    bench.own_key(Form::Literal, false);

    writes_signed_by_ada(&bench);
}

#[test]
fn test_WB_TASK_64_with_watchbill_signingkey_in_the_persons_file_and_gpg_in_the_repository_it_signs_with_that_key() {
    let bench = own_bench();
    bench.gpg_signer(false);
    bench.own_key(Form::Public, true);

    writes_signed_by_ada(&bench);
}

#[test]
fn test_WB_TASK_64_the_key_of_watchbill_signingkey_is_the_one_checked_against_the_list_and_not_user_signingkey() {
    // The list holds Ada's key, which `user.signingkey` names with `gpg.format ssh`; `watchbill.signingkey` names Bob's,
    // which it does not hold: every command is refused, naming Bob's key, and nothing is written.
    refused(
        &|bench| {
            let bob = bench.key("bob");
            bench.set_config("--local", "watchbill.signingkey", &format!("{}.pub", bob.display()));
        },
        &|bench, err| {
            // Bob's public key, as the list holds a key: type and base64.
            assert!(err.contains(&bench.public("bob")), "{}", err);
            assert!(err.contains("watchbill.signingkey"), "{}", err);
        },
    );
}

#[test]
fn test_WB_TASK_65_signing_with_watchbill_signingkey_leaves_the_repository_s_and_the_persons_config_byte_for_byte_as_it_was(
) {
    // The person's GPG setting is in their own file, `watchbill.signingkey` in the repository's.
    let bench = own_bench();
    bench.gpg_signer(true);
    bench.own_key(Form::Public, false);
    let before = bench.config_files();

    writes_signed_by_ada(&bench);

    assert_eq!(bench.config_files(), before);
    assert_eq!(bench.git(&["config", "--get", "gpg.format"]).trim(), "openpgp");
    assert_eq!(bench.git(&["config", "--get", "user.signingkey"]).trim(), GPG_KEY);
}

#[test]
fn test_WB_TASK_65_with_watchbill_signingkey_in_the_persons_file_the_files_of_config_are_as_they_were_too() {
    // The person's file holds the key of `wb`, and the repository's config the GPG setting.
    let bench = own_bench();
    bench.gpg_signer(false);
    bench.own_key(Form::Private, true);
    let before = bench.config_files();

    writes_signed_by_ada(&bench);

    assert_eq!(bench.config_files(), before);
    assert_eq!(bench.git(&["config", "--get", "gpg.format"]).trim(), "openpgp");
    assert_eq!(bench.git(&["config", "--get", "user.signingkey"]).trim(), GPG_KEY);
}

#[test]
fn test_WB_TASK_66_without_watchbill_signingkey_wb_signs_as_before_with_gpg_format_ssh_and_user_signingkey() {
    // This holds before #340 and after it: it is a test that cannot be red before the code.
    let bench = own_bench();
    let before = bench.config_files();

    writes_signed_by_ada(&bench);

    assert_eq!(bench.config_files(), before);
    let set = bench.run_in(
        "git",
        &["config", "--get-all", "watchbill.signingkey"],
        &bench.repo.path,
    );
    assert!(set.stdout.is_empty(), "{}", text(&set.stdout));
}

#[test]
fn test_WB_TASK_66_without_watchbill_signingkey_and_no_ssh_key_the_refusal_names_both_ways_to_set_one() {
    // As a person who signs with GPG has it, and sets nothing for `wb`; and then with no signing key at all.
    for gpg in [true, false] {
        refused(
            &|bench| {
                if gpg {
                    bench.gpg_signer(false);
                } else {
                    for key in ["gpg.format", "user.signingkey"] {
                        let _ = bench.run_in("git", &["config", "--local", "--unset", key], &bench.repo.path);
                    }
                }
            },
            &|_, err| {
                assert!(err.contains("git config watchbill.signingkey"), "{}", err);
                assert!(err.contains("gpg.format") && err.contains("user.signingkey"), "{}", err);
            },
        );
    }
}

#[test]
fn test_WB_TASK_67_a_watchbill_signingkey_that_is_not_an_ssh_public_key_is_refused_with_1_naming_it() {
    // The config of the bench is good (`gpg.format ssh` and Ada's `user.signingkey`): the refusal is for the setting
    // of `wb` alone, whatever git could sign with otherwise. The value, in the home folder of the bench it is set in.
    let value_of = |bench: &Bench, which: usize| -> String {
        let text_file = bench.home.path.join("not-a-key");
        fs::write(&text_file, "This is a note, and no key of OpenSSH.\n").unwrap();
        [
            GPG_KEY.to_string(),
            text_file.display().to_string(),
            bench.home.path.join("keys").join("no-such-key").display().to_string(),
            "key::this is not a public key".to_string(),
        ][which]
            .clone()
    };
    for which in 0..4 {
        refused(
            &|bench| bench.set_config("--local", "watchbill.signingkey", &value_of(bench, which)),
            &|bench, err| {
                let value = value_of(bench, which);
                assert!(err.contains(value.as_str()), "{}: {}", value, err);
                assert!(err.contains("watchbill.signingkey"), "{}: {}", value, err);
            },
        );
    }
}

#[test]
fn test_WB_TASK_64_a_relative_watchbill_signingkey_is_read_from_the_top_folder_as_git_reads_it_from_any_folder() {
    // git runs in the repository's top folder (`-C`), so `.git/ada-key` is that folder's file, wherever `wb` is run from.
    let bench = own_bench();
    bench.gpg_signer(false);
    let private = bench.key("ada");
    let inside = bench.repo.path.join(".git").join("ada-key");
    fs::copy(&private, &inside).unwrap();
    fs::copy(
        format!("{}.pub", private.display()),
        bench.repo.path.join(".git").join("ada-key.pub"),
    )
    .unwrap();
    bench.set_config("--local", "watchbill.signingkey", ".git/ada-key");
    let below = bench.repo.path.join("src");
    fs::create_dir_all(&below).unwrap();

    let accepted = bench.run_in(env!("CARGO_BIN_EXE_wb"), &["accept", "--no-commit", bench.id()], &below);

    assert_eq!(
        code(&accepted),
        Some(0),
        "{}{}",
        text(&accepted.stdout),
        text(&accepted.stderr)
    );
    let tags = bench.git(&["for-each-ref", "--format=%(refname)", "refs/tags/watchbill/"]);
    assert_eq!(tags.lines().count(), 1, "{}", tags);
    assert!(
        bench.passes("verify-tag", tags.lines().next().unwrap()),
        "the tag is not signed by Ada's key"
    );
}

#[test]
fn test_WB_TASK_67_a_signing_call_that_git_refuses_names_the_git_command_and_not_the_c_that_sets_the_key() {
    // Ada's public key alone, with no private key beside it and no agent: git cannot sign, and says so. What `wb` says
    // names the command that failed (`commit-tree`), not the `-c` of `signing_args`.
    let held = own_bench();
    let first = held.wb(&["accept", "--no-commit", held.id()]);
    assert_eq!(code(&first), Some(0), "{}{}", text(&first.stdout), text(&first.stderr));
    let lone = held.home.path.join("lone.pub");
    fs::copy(format!("{}.pub", held.key("ada").display()), &lone).unwrap();
    held.set_config("--local", "watchbill.signingkey", lone.to_str().unwrap());

    let added = held.child_in(
        &held.repo.path,
        "plan",
        &["-b", "54", "-m", "And they hold in the wet."],
    );

    assert_eq!(added.code, 1, "{}{}", added.out, added.err);
    assert!(added.err.contains("git commit-tree failed"), "{}", added.err);
    assert!(!added.err.contains("git -c"), "{}", added.err);
}

// #658: `wb checkout` is cut, with the reading of its commits; a checkout is no commit `wb` writes any more.

#[test]
fn test_WB_BUILD_376_a_signed_checkout_commit_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench(false, false);
    ok(&bench.start(&["tester", bench.id()]));
    let tip = tip_of(&bench);
    assert!(not_as_written(&bench).is_empty(), "{}", bench.status());
    // The checkout as `wb checkout` of 0.13.0 wrote it: `[checkout] <the stamp's hash>`, then the lines of the plan,
    // its jobs and its base that the end of the session holds, on the tree of the commit before it.
    let end = bench.git(&["log", "-1", "--format=%B", &tip]);
    let stamp = end
        .lines()
        .next()
        .and_then(|first| first.strip_prefix("[end] "))
        .unwrap_or_else(|| panic!("{}", end))
        .to_string();
    let header: String = end
        .lines()
        .filter(|line| line.starts_with("plan:") || line.starts_with("job:") || line.starts_with("base:"))
        .map(|line| format!("{}\n", line))
        .collect();
    let checkout = raw_commit(
        &bench,
        &tree_of(&bench, &tip),
        &[tip.as_str()],
        &format!("[checkout] {}\n{}", stamp, header),
        true,
    );
    bench.git(&["update-ref", &bench.full(), &checkout]);

    let lines = not_as_written(&bench);

    assert_eq!(lines.len(), 1, "{}", bench.status());
    assert!(
        lines[0].contains(&checkout) && lines[0].contains("neither a stamp"),
        "{}",
        lines[0]
    );
    start_refused(&bench);
}
