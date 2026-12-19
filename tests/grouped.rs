//! `wb plan` groups jobs into a plan, the planner is started on it, and `wb accept` accepts what waits (#365;
//! `docs/revision.md`, point 15). A plan is `refs/watchbill/plans/<hash>`, named by its first commit, a line of signed
//! intakes whose tree holds the text of each job under `jobs/` (#521). `wb plan -b` and `wb plan remove` push it to
//! `origin` after they write it (#790), as every other writer of the plan's ref does.
//!
//! Each test makes its repository, its bare `origin`, its stand-ins and its own SSH key, in folders of its own: `HOME`,
//! `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point at a home folder of the test, and no ssh agent is handed on, so no
//! person's key, agent or git config is read or touched. `wb plan -b` with a text, `wb start` and `wb prompt`, which
//! `wb` as a program runs only with the organisation's file of `/etc` and at a terminal, run in a child of this test
//! binary with that same environment; the other commands run as the program. The patterns of `watchbill.yml` are stand-ins that write
//! what they were given in a folder of the test: never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PLANS: &str = "refs/watchbill/plans/";
const JOBS: &str = "refs/watchbill/jobs/";
const ONE: &str = "The brakes hold the train on a slope of 4 %.";
const TWO: &str = "The doors close before the train moves.";
const THREE: &str = "The horn sounds at each crossing.";
const FETCH: &str = "+refs/watchbill/plans/*:refs/watchbill/plans/*";
const OLD_FETCH: &str = "+refs/watchbill/*:refs/watchbill/*";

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
    planner:
      up_to: internal
      model: claude-opus-5-5
      effort: high
default: stand-in
";

struct Bench {
    repo: Folder,
    origin: Folder,
    log: Folder,
    home: Folder,
    org: PathBuf,
    _org: Folder,
}

/// What a command said: its status, its standard output and its standard error.
struct Said {
    code: i32,
    out: String,
    err: String,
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
const CHILD_COMMAND: &str = "WB_GROUPED_CHILD_COMMAND";
const CHILD_WORDS: &str = "WB_GROUPED_CHILD_WORDS";
const CHILD_ORG: &str = "WB_GROUPED_CHILD_ORG";
const CHILD_SAID: &str = "WB_GROUPED_CHILD_SAID";
const CHILD_STATE: &str = "WB_GROUPED_CHILD_STATE";
const CHILD_TEST: &str = "a_helper_that_runs_wb_for_the_plan_tests_and_checks_nothing";

/// The child: one command of `wb` in the folder it was started in, what it wrote in the file `CHILD_SAID` (standard
/// output, a line `--`, standard error), and its status as the status of the process. Run alone, it checks nothing.
#[test]
fn a_helper_that_runs_wb_for_the_plan_tests_and_checks_nothing() {
    let (Ok(command), Ok(words), Ok(org), Ok(said), Ok(state)) = (
        std::env::var(CHILD_COMMAND),
        std::env::var(CHILD_WORDS),
        std::env::var(CHILD_ORG),
        std::env::var(CHILD_SAID),
        std::env::var(CHILD_STATE),
    ) else {
        return;
    };
    let words: Vec<String> = words
        .split('\u{1f}')
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    let folder = std::env::current_dir().unwrap();
    let org = PathBuf::from(org);
    let run = match command.as_str() {
        "start" => {
            let args: Vec<&str> = std::iter::once("start")
                .chain(words.iter().map(String::as_str))
                .collect();
            watchbill::reach::use_forwarder(Path::new(env!("CARGO_BIN_EXE_wb")));
            start_in(&folder, &org, true, Some(Path::new(&state)), &args)
        }
        // The work of `fixes` accepted with no remote, then, in the same process and with origin set up again at the
        // first of the words, a start.
        "accept, then start" => {
            let accept: Vec<OsString> = ["accept", "fixes"].iter().map(OsString::from).collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = watchbill::run(&accept, &mut std::io::empty(), &mut out, &mut err);
            assert_eq!(code, 0, "{}{}", text(&out), text(&err));
            assert!(text(&out).contains("there is no remote"), "{}", text(&out));
            let added = Command::new("git")
                .args(["remote", "add", "origin", &words[0]])
                .status()
                .unwrap();
            assert!(added.success());
            let args: Vec<&str> = std::iter::once("start")
                .chain(words[1..].iter().map(String::as_str))
                .collect();
            start_in(&folder, &org, true, Some(Path::new(&state)), &args)
        }
        "prompt" => {
            use std::os::unix::process::ExitStatusExt;
            let words: Vec<OsString> = words.iter().map(OsString::from).collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = watchbill::prompt(&words, &folder, &org, &mut out, &mut err);
            Output {
                status: std::process::ExitStatus::from_raw(code << 8),
                stdout: out,
                stderr: err,
            }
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

    /// Whether git ends with 0 in the repository.
    fn git_ok(&self, args: &[&str]) -> bool {
        self.run_in("git", args, &self.repo.path).status.success()
    }

    /// `wb` as the program, in the repository.
    fn wb(&self, args: &[&str]) -> Said {
        let run = self.run_in(env!("CARGO_BIN_EXE_wb"), args, &self.repo.path);
        Said {
            code: run.status.code().unwrap_or(-1),
            out: text(&run.stdout),
            err: text(&run.stderr),
        }
    }

    /// One command of `wb` in a child of this test binary, with the bench's home, organisation's file and state folder.
    fn child(&self, command: &str, args: &[&str]) -> Said {
        let said = self.home.path.join(format!("said-{}", std::process::id()));
        let _ = fs::remove_file(&said);
        let state = self.home.path.join("state");
        fs::create_dir_all(&state).unwrap();
        let run = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD_TEST, "--test-threads=1", "--quiet", "--nocapture"])
            .current_dir(&self.repo.path)
            .env_clear()
            .envs(env_in(&self.home.path))
            .env(CHILD_COMMAND, command)
            .env(CHILD_WORDS, args.join("\u{1f}"))
            .env(CHILD_ORG, &self.org)
            .env(CHILD_SAID, &said)
            .env(CHILD_STATE, &state)
            .stdin(Stdio::null())
            .output()
            .expect("the test binary could not be started");
        let written = fs::read_to_string(&said)
            .unwrap_or_else(|_| format!("--\nthe child said nothing: {}{}", text(&run.stdout), text(&run.stderr)));
        let (out, err) = written.split_once("--\n").unwrap_or(("", &written));
        // Where the child did not end with 0, what the test binary itself printed is said too: a panic is there.
        let mut err = err.to_string();
        if !run.status.success() {
            err.push_str(&format!(
                "\n(the child ended with {:?}: {}{})",
                run.status.code(),
                text(&run.stdout),
                text(&run.stderr)
            ));
        }
        Said {
            code: run.status.code().unwrap_or(-1),
            out: out.to_string(),
            err,
        }
    }

    /// `wb plan -b <plan>` with the words given after the name, in a child with the organisation's file of the test: a
    /// text taken into the plan of that name (#655).
    fn take(&self, plan: &str, words: &[&str]) -> Said {
        let mut args = vec!["-b", plan];
        args.extend(words);
        self.child("plan", &args)
    }

    /// `wb plan -b <plan>` with the words given after the name, which must end with 0; the hash of the job, as the
    /// message of the intake it says it writes names it with `-v` (#766).
    fn add(&self, plan: &str, words: &[&str]) -> String {
        let mut words = words.to_vec();
        words.push("-v");
        let said = self.take(plan, &words);
        ok(&said);
        said.out
            .lines()
            .find_map(|line| line.trim().strip_prefix("job "))
            .unwrap_or_else(|| panic!("{}", said.out))
            .to_string()
    }

    /// `wb plan -b <plan> -m <text>`: the hash of the job.
    fn job(&self, plan: &str, text: &str) -> String {
        self.add(plan, &["-m", text])
    }

    /// A plan with no name, of one job of `text`, as `wb plan <job>...` made it before #655: its first commit has no
    /// trailer `Name:`. No command makes one now, and one is still read: it is made here as `wb plan -b` makes a plan,
    /// and its first commit made again with no `Name:`, signed by Ada. Its hash, which names it.
    fn unnamed(&self, text: &str) -> String {
        let made = "made-to-lose-its-name";
        self.job(made, text);
        let named = self.h(made);
        let tree = self.git(&["rev-parse", &format!("{}^{{tree}}", named)]);
        let message: String = self
            .message(&named)
            .lines()
            .filter(|line| !line.starts_with("Name: "))
            .map(|line| format!("{}\n", line))
            .collect();
        let path = self.home.path.join("unnamed.txt");
        fs::write(&path, message).unwrap();
        let plan = self
            .git(&["commit-tree", "-S", "-F", path.to_str().unwrap(), tree.trim()])
            .trim()
            .to_string();
        self.git(&["update-ref", "-d", &format!("{}{}", PLANS, named)]);
        self.git(&["update-ref", &format!("{}{}", PLANS, plan), &plan]);
        plan
    }

    fn start(&self, args: &[&str]) -> Said {
        self.child("start", args)
    }

    /// What the stand-ins were run with, one line for each run, in order.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.log.path.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The refs under `prefix`, one to a line.
    fn refs(&self, prefix: &str) -> String {
        self.git(&["for-each-ref", "--format=%(refname)", prefix])
    }

    /// The hash of the plan whose first commit names `name` (`Name:`), which names the plan since #521; `name` itself
    /// where no plan's first commit names it, as for a plan with no name, named by its hash already.
    fn h(&self, name: &str) -> String {
        self.refs(PLANS)
            .lines()
            .filter_map(|full| full.strip_prefix(PLANS))
            .find(|plan| {
                let first = self.git(&[
                    "rev-list",
                    "--first-parent",
                    "--max-parents=0",
                    &format!("{}{}", PLANS, plan),
                ]);
                first.trim() == *plan
                    && self
                        .git(&["log", "-1", "--format=%(trailers:key=Name,valueonly)", plan])
                        .trim()
                        == name
            })
            .map(str::to_string)
            .unwrap_or_else(|| name.to_string())
    }

    /// The commit a plan's ref points at: the plan of the name `plan`, or of that hash.
    fn tip(&self, plan: &str) -> String {
        self.git(&["rev-parse", &format!("{}{}", PLANS, self.h(plan))])
            .trim()
            .to_string()
    }

    /// The hashes of the jobs a plan holds under `jobs/` at its tip, in the order of their intakes on its first-parent
    /// line (#521): the line `job <hash>` of each intake, a job taken out by the line `job <hash>` of `plan rm`, and a
    /// job put in the place of another by the line `job <old> by <new>` of `wb add -e`.
    fn jobs_of(&self, plan: &str) -> Vec<String> {
        let full = format!("{}{}", PLANS, self.h(plan));
        let mut jobs: Vec<String> = Vec::new();
        for commit in self.git(&["rev-list", "--reverse", "--first-parent", &full]).lines() {
            let message = self.message(commit);
            let removes = message.starts_with("plan rm ");
            for line in message.lines() {
                let Some(named) = line.strip_prefix("job ") else {
                    continue;
                };
                match named.split_once(" by ") {
                    None if removes => jobs.retain(|job| job != named),
                    Some((old, new)) => {
                        if let Some(job) = jobs.iter_mut().find(|job| *job == old) {
                            *job = new.to_string();
                        }
                    }
                    None if !jobs.iter().any(|job| job == named) => jobs.push(named.to_string()),
                    None => {}
                }
            }
        }
        let held = self.git(&["ls-tree", "--name-only", &format!("{}:jobs", full)]);
        jobs.retain(|job| held.lines().any(|held| held == job));
        jobs
    }

    /// The message of a commit.
    fn message(&self, commit: &str) -> String {
        self.git(&["cat-file", "commit", commit])
            .split_once("\n\n")
            .map(|(_, message)| message.to_string())
            .unwrap_or_default()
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

    /// Whether the commit is signed by Ada's key, as git checks it.
    fn signed_by_ada(&self, commit: &str) -> bool {
        let allowed = self.home.path.join("allowed");
        fs::write(&allowed, format!("ada@example.org {}\n", self.public("ada"))).unwrap();
        let setting = format!("gpg.ssh.allowedSignersFile={}", allowed.display());
        self.git_ok(&["-c", &setting, "verify-commit", commit])
    }

    /// The editor of the repository: a stand-in that runs `body` on the file it is given, `$1`.
    fn editor(&self, body: &str) {
        let path = self.log.path.join("edit.sh");
        script(&path, body);
        self.git(&["config", "core.editor", path.to_str().unwrap()]);
    }

    /// The plan's file of `plan`, with no question, written in the working tree on the branch `plan-<plan>`.
    fn plan_file(&self, plan: &str) {
        let plan = self.h(plan);
        put(
            &self.repo.path,
            &format!(".watchbill/plans/{}.yml", plan),
            &BARE_ISSUE.replace("{issue}", &plan),
        );
    }

    /// The branch `plan-<plan>` checked out, made at `main` where it is not there.
    fn on_branch(&self, plan: &str) {
        let branch = format!("plan-{}", plan);
        if self.git_ok(&["rev-parse", "--verify", "-q", &format!("refs/heads/{}", branch)]) {
            self.git(&["checkout", "-q", &branch]);
        } else {
            self.git(&["checkout", "-q", "-b", &branch, "main"]);
        }
    }

    /// A commit on the branch of `plan` that the default branch does not hold: the plan's work has started.
    fn commit_work(&self, plan: &str) {
        self.on_branch(plan);
        put(&self.repo.path, "work.txt", "Work.\n");
        self.git(&["add", "--", "work.txt"]);
        self.git(&["commit", "-q", "-m", "Work"]);
    }

    /// A planner round of `plan` whose session writes the plan's file with no question, which goes on the plan's ref
    /// (#404); the session after it commits nothing again.
    fn planner_round(&self, plan: &str) {
        self.on_branch(plan);
        let hash = self.h(plan);
        self.planner_writes(plan, &BARE_ISSUE.replace("{issue}", &hash));
        ok(&self.start(&["planner", &hash]));
        let l = self.log.path.display().to_string();
        script(
            &self.log.path.join("start.sh"),
            &format!("echo start >> {l}/calls\ncat .watchbill/issue/*.md >> {l}/brought 2>/dev/null\nexit 0\n"),
        );
    }

    /// The acceptance tags of the plan's file of `plan`.
    fn accept_tags(&self, plan: &str) -> usize {
        self.git(&[
            "for-each-ref",
            "--format=%(refname)",
            &format!("refs/tags/watchbill/accept/{}/", self.h(plan)),
        ])
        .lines()
        .count()
    }

    /// Whether the plan's ref of `plan` holds an acceptance of the work, `[finished] <plan>` (#404).
    fn finished_on_ref(&self, plan: &str) -> bool {
        let plan = self.h(plan);
        self.git(&["log", "--format=%s", &format!("{}{}", PLANS, plan)])
            .lines()
            .any(|first| first.split(" plan: ").next() == Some(format!("[finished] {}", plan).as_str()))
    }

    /// The plan's file of `plan` committed alone on its branch, as a planner before #404 left it.
    fn commit_plan_file(&self, plan: &str) {
        self.on_branch(plan);
        self.plan_file(plan);
        self.git(&["add", "-f", "--", &format!(".watchbill/plans/{}.yml", self.h(plan))]);
        self.git(&["commit", "-q", "-m", "The plan's file"]);
    }

    /// The text of `wb plan show <plan>`, which must end with 0.
    fn show(&self, plan: &str) -> String {
        let said = self.wb(&["plan", "show", &self.h(plan)]);
        ok(&said);
        said.out
    }

    /// The line `state: ...` of `wb plan show <plan>`.
    fn state(&self, plan: &str) -> String {
        self.show(plan)
            .lines()
            .find(|line| line.starts_with("state: "))
            .unwrap_or_default()
            .to_string()
    }

    /// The refs that `origin` holds under `refs/watchbill/`.
    fn at_origin(&self) -> String {
        self.git_in(
            &self.origin.path,
            &["for-each-ref", "--format=%(refname)", "refs/watchbill/"],
        )
    }
}

/// Waits until the clock has passed into the next second: a planner round of the acceptance's own second voids it
/// (#290), so an acceptance comes in the second after the round.
fn next_second() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

fn ok(said: &Said) {
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
}

/// Whether a text is a whole hash of git, SHA-1 or SHA-256.
fn is_hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// A repository set up by `wb init --yes` and committed on `main`, at the level `internal`, with the tracker `github`,
/// `issue_text` a stand-in that prints `The text of issue <n>.`, and `issue_comment` and `issue_comment_bodies`
/// stand-ins that write what they are given; `origin` a bare repository of the test, to which `main` is pushed, and
/// `origin/HEAD` naming it. `.watchbill/signers` on `main` holds Ada's line with `accept` and `start`, and git signs with
/// her key. The runner's `start` is a stand-in that writes `start` and copies what the planner was brought.
fn bench() -> Bench {
    let home = folder_named("home");
    fs::write(home.path.join(".gitconfig"), "").unwrap();
    let repo = folder_named("brake-controller");
    let origin = folder_named("origin.git");
    let log = folder_named("log");
    let org_folder = folder_named("org");
    let l = log.path.to_str().unwrap().to_string();
    let org = org_folder.path.join("organisation.yml");
    fs::write(&org, ORG.replace("{log}", &l)).unwrap();
    script(
        &log.path.join("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\necho \"The text of issue $1.\"\nexit 0\n"),
    );
    script(
        &log.path.join("post.sh"),
        &format!("echo \"post $1 $2\" >> {l}/calls\ncat >> {l}/posted-$1-$2\nexit 0\n"),
    );
    script(
        &log.path.join("bodies.sh"),
        &format!("echo \"bodies $1\" >> {l}/calls\nexit 0\n"),
    );
    script(
        &log.path.join("start.sh"),
        &format!("echo start >> {l}/calls\ncat .watchbill/issue/*.md >> {l}/brought 2>/dev/null\nexit 0\n"),
    );
    let bench = Bench {
        repo,
        origin,
        log,
        home,
        org,
        _org: org_folder,
    };
    bench.git_in(&bench.origin.path, &["init", "-q", "--bare"]);
    bench.git(&["init", "-q"]);
    for (key, value) in [
        ("user.name", "Ada Lovelace"),
        ("user.email", "ada@example.org"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
        ("gc.auto", "0"),
        ("maintenance.auto", "false"),
    ] {
        bench.git(&["config", key, value]);
    }
    bench.git(&["remote", "add", "origin", bench.origin.path.to_str().unwrap()]);
    let run = bench.wb(&["init", "--yes"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let mut yml: String = read(&config(&bench.repo.path))
        .lines()
        .filter(|line| !line.starts_with("tracker:"))
        .map(|line| format!("{}\n", line))
        .collect();
    yml.push_str(&format!(
        "tracker: github\nissue_text: '{l}/text.sh {{issue}}'\nissue_comment: '{l}/post.sh issue {{issue}}'\nissue_comment_bodies: '{l}/bodies.sh {{issue}}'\nconfidentiality: internal\n"
    ));
    fs::write(config(&bench.repo.path), yml).unwrap();
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 1; }\n");
    put(
        &bench.repo.path,
        ".watchbill/signers",
        &format!("ada@example.org roles=\"accept,start\" {}\n", bench.public("ada")),
    );
    let key = bench.key("ada");
    bench.git(&["config", "gpg.format", "ssh"]);
    bench.git(&["config", "user.signingkey", key.to_str().unwrap()]);
    bench.git(&["add", "--", ".gitignore", ".watchbill", "src/brake.c"]);
    bench.git(&["commit", "-q", "-m", "Watchbill"]);
    bench.git(&["branch", "-M", "main"]);
    bench.git(&["push", "-q", "origin", "main"]);
    bench.git(&["remote", "set-head", "origin", "main"]);
    bench
}

// ---- WB-JOB-65: wb plan -b <name> makes the plan on a signed commit, pushes it (#790), and starts nothing ----

// Since #655 a job is taken in only into a plan: each text is an intake of `wb plan -b`, in the order of the jobs.
#[test]
fn test_WB_JOB_65_plan_b_makes_the_plan_of_the_jobs_locally_on_a_signed_commit_and_starts_and_pushes_nothing() {
    let bench = bench();

    let first = bench.take("fixes", &["-m", ONE, "-v"]);
    let second = bench.take("fixes", &["-m", TWO, "-v"]);

    ok(&first);
    ok(&second);
    let (one, two) = (bench.jobs_of("fixes")[0].clone(), bench.jobs_of("fixes")[1].clone());
    assert_eq!(bench.refs(PLANS), format!("{}{}\n", PLANS, bench.h("fixes")));
    assert_eq!(bench.jobs_of("fixes"), [one.clone(), two.clone()]);
    assert_eq!(bench.git(&["cat-file", "blob", &one]), format!("{}\n", ONE));
    assert_eq!(bench.git(&["cat-file", "blob", &two]), format!("{}\n", TWO));
    let full = format!("{}{}", PLANS, bench.h("fixes"));
    let listed = bench.git(&["ls-tree", "-r", "--name-only", &full]);
    let mut sorted = [one.clone(), two.clone()];
    sorted.sort();
    assert_eq!(
        listed,
        format!("jobs/{}\njobs/{}\n", sorted[0], sorted[1]),
        "{}",
        listed
    );
    assert_eq!(bench.git(&["rev-parse", &format!("{}:jobs/{}", full, one)]).trim(), one);
    assert!(bench.signed_by_ada(&bench.tip("fixes")));
    // It says first the plan's name and its job, then writes.
    for (said, job) in [(&first, &one), (&second, &two)] {
        // The line `Wrote` names the plan too since #766: what is said first is looked for before it.
        let wrote = said.out.find("Wrote ").unwrap_or_else(|| panic!("{}", said.out));
        let named = said.out[..wrote]
            .find("fixes")
            .or_else(|| said.out[..wrote].find(&bench.h("fixes")[..12]))
            .unwrap_or_else(|| panic!("{}", said.out));
        assert!(named < wrote, "{}", said.out);
        assert!(said.out[..wrote].contains(&job[..12]), "{}", said.out);
    }
    // Changed by #790 (WB-JOB-297, the owner's leave of 2026-12-13): the plan goes to origin; no session.
    assert_eq!(bench.at_origin(), format!("{}{}\n", PLANS, bench.h("fixes")));
    assert!(!bench.calls().iter().any(|call| call == "start"), "{:?}", bench.calls());
    // The jobs are in a plan: no longer listed as not planned.
    let status = bench.wb(&["status"]);
    assert!(!status.out.contains("Jobs not planned"), "{}", status.out);
}

#[test]
fn test_WB_JOB_65_plan_b_of_a_plan_that_is_there_adds_the_jobs_to_it_in_order() {
    let bench = bench();
    let one = bench.job("fixes", ONE);
    let first = bench.tip("fixes");

    let said = bench.child("plan", &["--name", "fixes", "-m", TWO, "-v"]);

    ok(&said);
    let two = said
        .out
        .lines()
        .find_map(|line| line.trim().strip_prefix("job "))
        .unwrap_or_else(|| panic!("{}", said.out))
        .to_string();

    assert_eq!(bench.jobs_of("fixes"), [one, two]);
    assert_eq!(
        bench.git(&["rev-parse", &format!("{}^", bench.tip("fixes"))]).trim(),
        first
    );
    assert!(bench.signed_by_ada(&bench.tip("fixes")));
}

// ---- WB-JOB-66: the plan is named by its hash ----

// Since #655 no command makes a plan with no name: a plan of a name is named by its hash all the same (#521).
#[test]
fn test_WB_JOB_66_a_plan_is_named_by_its_hash_shown_by_12_and_found_by_a_prefix() {
    let bench = bench();
    let one = bench.job("fixes", ONE);

    let said = bench.take("fixes", &["-m", TWO]);

    ok(&said);
    let two = bench.jobs_of("fixes")[1].clone();
    let refs = bench.refs(PLANS);
    let name = refs
        .trim()
        .strip_prefix(PLANS)
        .unwrap_or_else(|| panic!("{}", refs))
        .to_string();
    assert!(is_hash(&name), "{}", name);
    assert_eq!(bench.jobs_of(&name), [one, two]);
    assert!(said.out.contains(&name[..12]), "{}", said.out);
    let listed = bench.wb(&["plan", "list"]);
    ok(&listed);
    // Listed by the name its first commit holds since #757 (WB-JOB-294).
    assert_eq!(listed.out, "fixes\n");
    let shown = bench.show(&name[..7]);
    assert!(shown.contains(&name[..12]), "{}", shown);
}

// ---- WB-JOB-70: no text ----

// Since #655 `-a` and a job named are gone: `wb plan` with no text, with or without a name, is used wrongly.
#[test]
fn test_WB_JOB_70_plan_with_no_text_ends_with_2() {
    let bench = bench();

    for args in [
        &["plan"][..],
        &["plan", "-b", "fixes"][..],
        &["plan", "--name", "fixes"][..],
    ] {
        let said = bench.wb(args);
        assert_eq!(said.code, 2, "{:?}: {}{}", args, said.out, said.err);
    }
    assert_eq!(bench.refs(PLANS), "");
}

// ---- WB-JOB-71: a plan may not be named list, show, edit or remove ----

#[test]
fn test_WB_JOB_71_a_plan_named_list_show_edit_or_remove_ends_with_1() {
    let bench = bench();

    for name in ["list", "show", "edit", "remove"] {
        let said = bench.take(name, &["-m", ONE]);
        assert_eq!(said.code, 1, "{}: {}{}", name, said.out, said.err);
        assert!(said.err.contains(name), "{}", said.err);
    }
    assert_eq!(bench.refs(PLANS), "");
}

// ---- WB-JOB-72: a job is in one plan at a time ----

#[test]
fn test_WB_JOB_72_a_job_in_a_plan_is_refused_with_1_naming_that_plan() {
    let bench = bench();
    let one = bench.job("brakes", ONE);
    let before = bench.refs("refs/watchbill/");

    // Since #655 the text of the job is taken in, into another plan. The same text into its own plan again is no
    // refusal but nothing to do (WB-JOB-254), and a plan with no name is made no more.
    let said = bench.take("fixes", &["-m", ONE]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains(&bench.h("brakes")[..12]), "{}", said.err);
    assert_eq!(bench.refs("refs/watchbill/"), before);
    assert_eq!(bench.jobs_of("brakes"), [one]);
}

#[test]
fn test_WB_JOB_72_a_job_of_a_plan_removed_may_be_planned_again() {
    let bench = bench();
    let one = bench.job("brakes", ONE);
    ok(&bench.wb(&["plan", "remove", &bench.h("brakes")]));

    ok(&bench.take("fixes", &["-m", ONE]));

    assert_eq!(bench.jobs_of("fixes"), [one]);
}

// ---- WB-JOB-74: the fetch line of the plans ----

fn fetch_lines(bench: &Bench) -> Vec<String> {
    bench
        .git(&["config", "--get-all", "remote.origin.fetch"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// `.watchbill/` as `wb upgrade` sees it: the old fetch line in place of the one `wb init` wrote.
fn with_old_line(bench: &Bench) {
    bench.git(&[
        "config",
        "--unset-all",
        "remote.origin.fetch",
        r"^\+refs/watchbill/plans/",
    ]);
    bench.git(&["config", "--add", "remote.origin.fetch", OLD_FETCH]);
}

#[test]
fn test_WB_JOB_74_init_writes_the_fetch_line_of_the_plans_alone() {
    let bench = bench();

    let lines = fetch_lines(&bench);

    assert!(lines.iter().any(|line| line == FETCH), "{:?}", lines);
    assert!(!lines.iter().any(|line| line == OLD_FETCH), "{:?}", lines);
}

#[test]
fn test_WB_JOB_74_upgrade_replaces_the_old_fetch_line_with_the_line_of_the_plans_saying_so_first() {
    let bench = bench();
    with_old_line(&bench);

    let dry = bench.wb(&["upgrade", "--dry-run"]);
    assert!(dry.out.contains(OLD_FETCH) && dry.out.contains(FETCH), "{}", dry.out);
    assert!(fetch_lines(&bench).iter().any(|line| line == OLD_FETCH));

    let said = bench.wb(&["upgrade"]);

    assert!(said.code == 0 || said.code == 1, "{}{}", said.out, said.err);
    let lines = fetch_lines(&bench);
    assert!(lines.iter().any(|line| line == FETCH), "{:?}", lines);
    assert!(!lines.iter().any(|line| line == OLD_FETCH), "{:?}", lines);
    // Said before it is written: the new line, in place of the old one.
    let written = said.out.find("Written").unwrap_or_else(|| panic!("{}", said.out));
    let before = &said.out[..written];
    assert!(before.contains(&format!("{} ", FETCH)), "{}", said.out);
    assert!(
        before.contains(&format!("in place of the line {}", OLD_FETCH)),
        "{}",
        said.out
    );
}

#[test]
fn test_WB_JOB_74_a_forced_fetch_with_prune_by_the_line_of_the_plans_leaves_the_jobs_alone() {
    let bench = bench();
    // A job of `wb add` before #655, which no command writes now: its ref made by hand.
    let one = "feed".repeat(10);
    bench.git(&["update-ref", &format!("{}{}", JOBS, one), "main"]);
    bench.job("fixes", TWO);
    let jobs = bench.refs(JOBS);
    assert!(jobs.contains(&one), "{}", jobs);

    bench.git(&["-c", "fetch.prune=true", "fetch", "-q", "--prune", "origin"]);

    assert_eq!(bench.refs(JOBS), jobs);
}

// ---- WB-JOB-75: a ref of 0.12.0 is read by no command ----

/// A ref of 0.12.0, `refs/watchbill/<name>`, with `job.yml` and the text under `sources/`, as `wb plan add` of 0.12.0
/// wrote it.
fn old_ref(bench: &Bench, name: &str) -> String {
    plan_of_0_12_by(
        &|args: &[&str], input: &[u8]| git_in_env(&bench.repo.path, &env_in(&bench.home.path), args, input),
        &bench.repo.path,
        name,
        "The brakes hold.",
        "none",
    );
    format!("refs/watchbill/{}", name)
}

#[test]
fn test_WB_JOB_75_a_ref_of_0_12_is_listed_under_not_read_saying_how_to_take_its_text_in_again() {
    let bench = bench();
    old_ref(&bench, "54");

    let said = bench.wb(&["status"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let (_, below) = said
        .out
        .split_once("Not read:\n")
        .unwrap_or_else(|| panic!("{}", said.out));
    // Below the hint that names `wb upgrade` (WB-CMD-420).
    let line = below.lines().nth(1).unwrap_or_default();
    assert!(line.contains("refs/watchbill/54"), "{}", line);
    // How to take its text in again is said with why by the forms with no Not read (WB-CMD-420).
    let porcelain = bench.wb(&["status", "--porcelain"]);
    let line = porcelain
        .err
        .lines()
        .find(|line| line.contains("refs/watchbill/54"))
        .unwrap_or_else(|| panic!("{}", porcelain.err));
    assert!(line.contains("wb plan -b <plan> -F <file>"), "{}", line);
    assert!(porcelain.out.contains("** refs/watchbill/54"), "{}", porcelain.out);
    // No command reads it as a plan.
    let shown = bench.wb(&["plan", "show", "54"]);
    assert_eq!(shown.code, 1, "{}{}", shown.out, shown.err);
}

#[test]
fn test_WB_JOB_75_upgrade_names_each_ref_of_0_12_and_changes_none() {
    let bench = bench();
    let full = old_ref(&bench, "54");
    let before = bench.git(&["for-each-ref"]);

    let said = bench.wb(&["upgrade", "-v"]);

    assert!(said.code == 0 || said.code == 1, "{}{}", said.out, said.err);
    let all = format!("{}{}", said.out, said.err);
    assert!(all.contains(&full), "{}", all);
    assert_eq!(bench.git(&["for-each-ref"]), before);
}

// ---- WB-TASK-74 and 75: stale after a job changed, accepted after a new planner round ----

/// A plan `fixes` of the texts, one intake to each, its branch checked out, and its planner round run, which writes its
/// plan's file on the plan's ref (#404).
fn planned(bench: &Bench, texts: &[&str]) {
    for text in texts {
        bench.job("fixes", text);
    }
    bench.planner_round("fixes");
    next_second();
}

fn accept_refused_stale(bench: &Bench) {
    let fixes = bench.h("fixes");
    let said = bench.wb(&["accept", "-n", &fixes]);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("`wb start planner fixes`"), "{}", said.err);
    assert_eq!(bench.accept_tags("fixes"), 0);
}

#[test]
fn test_WB_TASK_74_a_job_added_after_the_planner_round_makes_the_plan_stale_and_accept_ends_with_1() {
    let bench = bench();
    planned(&bench, &[ONE]);
    assert!(
        bench.state("fixes").starts_with("state: written"),
        "{}",
        bench.show("fixes")
    );
    bench.job("fixes", TWO);

    let state = bench.state("fixes");

    assert!(state.starts_with("state: stale ("), "{}", state);
    assert!(state.contains("changed"), "{}", state);
    accept_refused_stale(&bench);
}

// `wb rm` and `wb add -e`, which this test found refused once work had started, are gone since #655.
#[test]
fn test_WB_TASK_74_once_the_planner_s_file_is_committed_a_job_added_by_name_makes_it_stale() {
    let bench = bench();
    planned(&bench, &[ONE, TWO]);
    // The planner commits nothing on the branch (#404): a commit of work there is work started.
    bench.commit_work("fixes");
    assert!(
        bench.state("fixes").starts_with("state: written"),
        "{}",
        bench.show("fixes")
    );

    ok(&bench.child("plan", &["--name", "fixes", "-m", THREE]));

    let state = bench.state("fixes");
    assert!(
        state.starts_with("state: stale (") && state.contains("changed"),
        "{}",
        state
    );
    accept_refused_stale(&bench);
}

#[test]
fn test_WB_TASK_74_an_acceptance_made_before_a_job_changed_is_void() {
    let bench = bench();
    planned(&bench, &[ONE]);
    ok(&bench.wb(&["accept", &bench.h("fixes")]));
    assert!(
        bench.state("fixes").starts_with("state: accepted by "),
        "{}",
        bench.show("fixes")
    );

    bench.job("fixes", TWO);

    assert!(
        bench.state("fixes").starts_with("state: stale ("),
        "{}",
        bench.show("fixes")
    );
}

#[test]
fn test_WB_TASK_75_after_a_new_planner_round_of_a_stale_plan_accept_accepts_it() {
    let bench = bench();
    planned(&bench, &[ONE]);
    bench.job("fixes", TWO);
    accept_refused_stale(&bench);

    ok(&bench.start(&["planner", &bench.h("fixes")]));
    next_second();
    assert!(
        bench.state("fixes").starts_with("state: written"),
        "{}",
        bench.show("fixes")
    );
    let said = bench.wb(&["accept", &bench.h("fixes")]);

    ok(&said);
    assert_eq!(bench.accept_tags("fixes"), 1);
    assert!(
        bench.state("fixes").starts_with("state: accepted by "),
        "{}",
        bench.show("fixes")
    );
}

// ---- WB-TASK-76: wb accept accepts the plan's file while it is written, and the work once it is there ----

#[test]
fn test_WB_TASK_76_accept_of_a_written_plan_accepts_its_file_and_makes_its_tag_and_then_accepts_the_work() {
    let bench = bench();
    ok(&bench.take("fixes", &["-m", ONE]));
    bench.planner_round("fixes");
    next_second();

    let said = bench.wb(&["accept", "-v", &bench.h("fixes")]);

    ok(&said);
    let first = said.out.lines().next().unwrap_or_default();
    assert!(first.contains("plan's file"), "{}", said.out);
    assert!(!bench
        .repo
        .path
        .join(format!(".watchbill/plans/{}.accepted", bench.h("fixes")))
        .exists());
    let tags = bench.git(&["for-each-ref", "--format=%(refname)", "refs/tags/watchbill/accept/"]);
    assert_eq!(tags.lines().count(), 1, "{}", tags);
    assert!(
        bench.state("fixes").starts_with("state: accepted by "),
        "{}",
        bench.show("fixes")
    );

    // The work: a tester's round, then wb accept accepts it, with its own tag.
    ok(&bench.start(&["tester", &bench.h("fixes")]));
    let said = bench.wb(&["accept", "-v", &bench.h("fixes")]);

    ok(&said);
    let first = said.out.lines().next().unwrap_or_default();
    assert!(first.contains("work"), "{}", said.out);
    assert!(bench.finished_on_ref("fixes"), "{}{}", said.out, said.err);
    assert!(!bench
        .repo
        .path
        .join(format!(".watchbill/plans/{}.finished", bench.h("fixes")))
        .exists());
    let tags = bench.git(&["for-each-ref", "--format=%(refname)", "refs/tags/watchbill/finished/"]);
    assert_eq!(tags.lines().count(), 1, "{}", tags);
}

// ---- WB-TASK-77: nothing waits ----

#[test]
fn test_WB_TASK_77_accept_with_nothing_waiting_ends_with_1_and_says_the_state() {
    let bench = bench();
    bench.job("fixes", ONE);
    bench.on_branch("fixes");

    let said = bench.wb(&["accept", &bench.h("fixes")]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("no file"), "{}", said.err);

    bench.planner_round("fixes");
    next_second();
    ok(&bench.wb(&["accept", &bench.h("fixes")]));
    let said = bench.wb(&["accept", &bench.h("fixes")]);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("accepted by "), "{}", said.err);
}

// ---- WB-TASK-78: wb plan accept is no longer known ----

#[test]
fn test_WB_TASK_78_plan_accept_ends_with_2_and_names_wb_accept() {
    let bench = bench();
    bench.plan_file("54");

    let said = bench.wb(&["plan", "accept", "54"]);

    assert_eq!(said.code, 2, "{}{}", said.out, said.err);
    assert!(said.err.contains("wb accept"), "{}", said.err);
    assert!(!bench.repo.path.join(".watchbill/plans/54.accepted").exists());
}

// ---- WB-BUILD-174: the planner reads every job of the plan, and its stamp's push takes the plan to origin ----

#[test]
fn test_WB_BUILD_174_start_planner_gives_the_planner_every_job_and_its_push_takes_the_plan_to_origin() {
    let bench = bench();
    let one = bench.job("fixes", ONE);
    let two = bench.add("fixes", &["--from", "github", "14"]);
    let plan = bench.tip("fixes");
    bench.on_branch("fixes");

    let said = bench.start(&["planner", &bench.h("fixes")]);

    ok(&said);
    // What the planner was brought is in its view, which only a sandbox that bubblewrap makes puts where its session
    // runs; under the stand-in for it, the stamp's lines `job:` below say what it read.
    match watchbill::view::works(Path::new(watchbill::view::BWRAP)) {
        Ok(()) => {
            let brought = fs::read_to_string(bench.log.path.join("brought")).unwrap_or_default();
            assert!(brought.contains(ONE), "{}", brought);
            assert!(brought.contains("The text of issue 14."), "{}", brought);
        }
        Err(why) => eprintln!(
            "what the planner was brought is not read: bubblewrap cannot make a sandbox here: {}",
            why
        ),
    }
    // And the same with no sandbox: what wb brings into the planner's view, read from a folder of the test.
    let view = folder_named("view");
    fs::create_dir_all(view.path.join(".watchbill")).unwrap();
    watchbill::brought::bring_in(bench.repo.path.to_str().unwrap(), &bench.h("fixes"), &view.path).unwrap();
    let brought = read(&view.path.join(format!(".watchbill/issue/{}.md", bench.h("fixes"))));
    assert!(brought.contains(ONE), "{}", brought);
    assert!(brought.contains("The text of issue 14."), "{}", brought);
    // The stamp, before the end of the session that `wb start` writes after it (#366).
    let stamp = bench
        .git(&["rev-parse", &format!("{}^", bench.tip("fixes"))])
        .trim()
        .to_string();
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", stamp)]).trim(), plan);
    let message = bench.message(&stamp);
    assert!(message.starts_with("[stamp] planner round 1\n"), "{}", message);
    assert!(
        message.contains(&format!("\njob: {}\njob: {}\n", one, two)),
        "{}",
        message
    );
    assert_eq!(bench.at_origin(), format!("{}{}\n", PLANS, bench.h("fixes")));
    assert_eq!(
        bench
            .git_in(
                &bench.origin.path,
                &["rev-parse", &format!("{}{}^", PLANS, bench.h("fixes"))]
            )
            .trim(),
        stamp
    );
    // The jobs stay local.
    assert!(!bench.at_origin().contains(JOBS));
}

// ---- WB-BUILD-175: a plan posts nothing to the tracker ----

#[test]
fn test_WB_BUILD_175_a_plan_posts_no_copy_of_a_stamp_and_no_accepted_where_issue_comment_is_set_up() {
    let bench = bench();
    bench.job("fixes", ONE);

    bench.planner_round("fixes");
    next_second();
    ok(&bench.wb(&["accept", &bench.h("fixes")]));

    assert!(
        !bench.calls().iter().any(|call| call.starts_with("post ")),
        "{:?}",
        bench.calls()
    );
    assert!(!bench.log.path.join("posted-issue-fixes").exists());
}

// ---- WB-BUILD-176: a job is known to be of --from by what its commit records ----

// Since #655 a job has no `job.yml` of its own: what records `--from` is the trailer of its intake alone.
#[test]
fn test_WB_JOB_3_a_job_of_from_records_it_beside_its_text_and_the_plan_carries_it() {
    let bench = bench();
    let fourteen = bench.add("fixes", &["--from", "github", "14"]);
    let typed = bench.add("fixes", &["-m", "As if from the tracker.", "--source", "github 99"]);

    // The text is the tracker's, byte for byte: the record is not in it, and its hash is that of the text.
    assert_eq!(bench.git(&["cat-file", "blob", &fourteen]), "The text of issue 14.\n");
    assert_eq!(bench.jobs_of("fixes"), [fourteen.clone(), typed]);
    // The plan carries it as the trailer `From:` of the job's intake (#521).
    let intakes = bench.git(&[
        "log",
        "--first-parent",
        "--format=%B",
        &format!("{}{}", PLANS, bench.h("fixes")),
    ]);
    assert_eq!(intakes.matches("\nFrom: github 14\n").count(), 1, "{}", intakes);
    assert!(!intakes.contains("From: github 99"), "{}", intakes);
}

// ---- WB-BUILD-175: a plan removed posts nothing either ----

#[test]
fn test_WB_BUILD_175_a_plan_removed_posts_no_copy_of_a_stamp() {
    let bench = bench();
    bench.job("fixes", ONE);
    ok(&bench.wb(&["plan", "remove", &bench.h("fixes")]));
    bench.on_branch("fixes");

    let said = bench.start(&["tester", &bench.h("fixes")]);

    assert!(
        !bench.calls().iter().any(|call| call.starts_with("post ")),
        "{:?}: {}",
        bench.calls(),
        said.err
    );
}

// ---- WB-JOB-74: wb upgrade takes the line of 0.12.0 out where the line of the plans is there ----

#[test]
fn test_WB_JOB_74_upgrade_takes_out_the_old_line_where_the_line_of_the_plans_is_there_too() {
    let bench = bench();
    bench.git(&["config", "--add", "remote.origin.fetch", OLD_FETCH]);
    assert!(fetch_lines(&bench).iter().any(|line| line == FETCH));

    let said = bench.wb(&["upgrade"]);

    assert!(said.code == 0 || said.code == 1, "{}{}", said.out, said.err);
    let lines = fetch_lines(&bench);
    assert_eq!(lines.iter().filter(|line| *line == FETCH).count(), 1, "{:?}", lines);
    assert!(!lines.iter().any(|line| line == OLD_FETCH), "{:?}", lines);
    let written = said.out.find("Written").unwrap_or_else(|| panic!("{}", said.out));
    assert!(said.out[..written].contains(OLD_FETCH), "{}", said.out);
}

// ---- WB-JOB-75: Not read says the old ref may be deleted ----

#[test]
fn test_WB_JOB_75_not_read_says_the_ref_of_0_12_is_deleted_with_git_update_ref_d() {
    let bench = bench();
    old_ref(&bench, "54");

    // The long form names it in one line, and the forms with no Not read say how it is deleted (WB-CMD-420).
    let said = bench.wb(&["status", "--porcelain"]);

    assert!(said.err.contains("git update-ref -d refs/watchbill/54"), "{}", said.err);
}

// ---- WB-JOB-65 and 72: only a plan's own ref is a plan; a copy or a symbolic ref is not as wb writes it ----

/// A plan `fixes` of one job, a copy of its ref as `copy`, and a symbolic ref `sym` to it.
fn copied() -> Bench {
    let bench = bench();
    bench.job("fixes", ONE);
    let tip = bench.tip("fixes");
    bench.git(&["update-ref", &format!("{}copy", PLANS), &tip]);
    bench.git(&[
        "symbolic-ref",
        &format!("{}sym", PLANS),
        &format!("{}{}", PLANS, bench.h("fixes")),
    ]);
    bench
}

#[test]
fn test_WB_JOB_65_a_copy_or_a_symbolic_ref_of_a_plan_is_no_plan_and_list_passes_it_over() {
    let bench = copied();

    let said = bench.wb(&["plan", "list"]);

    ok(&said);
    let fixes = bench.h("fixes");
    // Listed by the name its first commit holds since #757 (WB-JOB-294), the plan of `fixes` alone.
    assert_eq!(said.out, "fixes\n");
    assert!(!said.out.contains(&fixes[..12]), "{}", said.out);
    assert!(said.err.contains("copy") && said.err.contains("sym"), "{}", said.err);
    // One job is in one plan: the copy holds it in no plan of its own.
    let refused = bench.take("other", &["-m", ONE]);
    assert_eq!(refused.code, 1, "{}{}", refused.out, refused.err);
    assert!(
        refused.err.contains(&fixes[..12]) && !refused.err.contains("copy"),
        "{}",
        refused.err
    );
    // Neither is listed as a plan: each is under Not read, as a job's ref not as wb writes it is (#364).
    let status = bench.wb(&["status"]);
    assert_eq!(status.code, 1, "{}{}", status.out, status.err);
    let (_, below) = status
        .out
        .split_once("Not read:\n")
        .unwrap_or_else(|| panic!("{}", status.out));
    assert!(
        below.contains("refs/watchbill/plans/copy") && below.contains("refs/watchbill/plans/sym"),
        "{}",
        below
    );
    assert!(
        !status.out.contains("\tcopy") && !status.out.contains("\tsym"),
        "{}",
        status.out
    );
}

#[test]
fn test_WB_BUILD_174_a_start_on_a_copy_or_a_symbolic_ref_writes_nothing_and_a_start_moves_the_plan_s_ref_alone() {
    let bench = copied();
    bench.on_branch("fixes");
    let tip = bench.tip("fixes");

    for plan in ["copy", "sym"] {
        let said = bench.start(&["planner", plan]);
        assert_eq!(said.code, 1, "{}: {}{}", plan, said.out, said.err);
        assert_eq!(bench.tip("fixes"), tip, "{}", plan);
    }
    assert_eq!(bench.tip("copy"), tip);
    assert_eq!(
        bench.git(&["symbolic-ref", &format!("{}sym", PLANS)]).trim(),
        format!("{}{}", PLANS, bench.h("fixes"))
    );

    // The plan's own start moves its own ref, and no copy of it.
    ok(&bench.start(&["planner", &bench.h("fixes")]));
    assert_ne!(bench.tip("fixes"), tip);
    assert_eq!(bench.tip("copy"), tip);
    assert_eq!(bench.at_origin(), format!("{}{}\n", PLANS, bench.h("fixes")));
}

// ---- WB-JOB-75 and the states in wb status: each plan is listed by its name, with its state ----

/// The line of `wb status` of the plan `fixes`, under its heading: the heading and the line. The plan is listed by
/// the first 12 hex digits of its hash, which names it since #521, after its name since #757 (WB-STATUS-431).
fn listed(bench: &Bench) -> (String, String) {
    let said = bench.wb(&["status"]);
    let shown = format!("\tfixes  {}", &bench.h("fixes")[..12]);
    let mut heading = String::new();
    for line in said.out.lines() {
        if !line.starts_with('\t') && !line.starts_with("  ") && line.ends_with(':') {
            heading = line.to_string();
        }
        if line.starts_with(&shown) {
            return (heading, line.to_string());
        }
    }
    panic!("fixes is not listed: {}{}", said.out, said.err);
}

#[test]
fn test_WB_STATUS_105_status_lists_a_plan_named_by_b_in_each_state_with_its_letter_and_hint() {
    let bench = bench();
    bench.job("fixes", ONE);

    // No file: a person runs the planner.
    let (heading, line) = listed(&bench);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("no file"), "{}", line);
    let short = bench.wb(&["status", "--porcelain"]);
    assert!(
        short.out.contains(&format!(" L {}", &bench.h("fixes")[..12])),
        "{}",
        short.out
    );
    // WB-STATUS-106: the hint of the planner.
    assert!(
        bench
            .wb(&["status"])
            .out
            .contains("(use \"wb start planner <plan>...\" to plan it)"),
        "{}",
        bench.wb(&["status"]).out
    );

    // Written: a person accepts it.
    bench.planner_round("fixes");
    next_second();
    let (heading, line) = listed(&bench);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("written"), "{}", line);
    assert!(bench
        .wb(&["status"])
        .out
        .contains("(use \"wb accept <plan>...\" to accept the plan)"));
    // WB-STATUS-109: planned (P), and a plan's file to accept (P).
    let short = bench.wb(&["status", "--porcelain"]);
    assert!(
        short.out.contains(&format!("PP {}", &bench.h("fixes")[..12])),
        "{}",
        short.out
    );

    // Accepted: an agent moves.
    ok(&bench.wb(&["accept", &bench.h("fixes")]));
    let (heading, line) = listed(&bench);
    assert_eq!(heading, "Plans in the flow:", "{}", line);
    assert!(line.contains("accepted by "), "{}", line);

    // A reason of #235: the plan's file changed after its acceptance, by `wb plan edit` on the plan's ref (#404).
    bench.editor("printf '# changed\\n' >> \"$1\"\n");
    ok(&bench.wb(&["plan", "edit", &bench.h("fixes")]));
    let (heading, line) = listed(&bench);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("not accepted (edited after the acceptance)"), "{}", line);

    // Stale: a job added after the planner round.
    ok(&bench.child("plan", &["--name", "fixes", "-m", TWO]));
    let (heading, line) = listed(&bench);
    assert_eq!(heading, "Plans waiting for you:", "{}", line);
    assert!(line.contains("stale ("), "{}", line);
}

#[test]
fn test_WB_STATUS_105_status_lists_a_plan_named_by_its_hash_by_its_first_12_hex_digits() {
    let bench = bench();
    // Every plan is named by its hash (#521); a plan of a name since #655, as no command makes one with no name.
    bench.job("fixes", ONE);
    let name = bench.refs(PLANS).trim().strip_prefix(PLANS).unwrap().to_string();

    let said = bench.wb(&["status"]);

    assert!(said.out.contains(&format!("\tfixes  {}", &name[..12])), "{}", said.out);
    assert!(!said.out.contains(&name), "{}", said.out);
}

// ---- WB-STATUS-116 and WB-JOB-72: a plan's ref replaced by a copy is said, and its job is held ----

#[test]
fn test_WB_STATUS_116_a_plan_s_ref_replaced_by_a_copy_is_listed_under_not_read_and_status_ends_with_1() {
    let bench = bench();
    bench.job("fixes", ONE);
    bench.job("other", TWO);
    // The hashes are taken before the ref is replaced: the ref of `fixes` no longer names it after.
    let (fixes, other) = (bench.h("fixes"), bench.h("other"));
    // What a forced fetch does where someone pushed the tip of `other` to the ref of `fixes`.
    bench.git(&["update-ref", &format!("{}{}", PLANS, fixes), &bench.tip(&other)]);

    let said = bench.wb(&["status"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let (_, below) = said
        .out
        .split_once("Not read:\n")
        .unwrap_or_else(|| panic!("{}", said.out));
    let line = below
        .lines()
        .find(|line| line.contains(&format!("refs/watchbill/plans/{}", fixes)))
        .unwrap_or_else(|| panic!("{}", below));
    assert!(line.contains(&other[..12]), "{}", line);
    let porcelain = bench.wb(&["status", "--porcelain"]);
    assert!(
        porcelain.out.contains(&format!("** refs/watchbill/plans/{}", fixes)),
        "{}",
        porcelain.out
    );
}

// What `wb plan -a` left out, which this test checked too, is gone with `-a` since #655.
#[test]
fn test_WB_JOB_72_a_job_that_a_copy_of_a_plan_s_ref_holds_is_refused_naming_the_ref() {
    let bench = bench();
    bench.job("other", TWO);
    bench.git(&["update-ref", &format!("{}fixes", PLANS), &bench.tip("other")]);
    // `other` removed, the copy alone holds the job.
    ok(&bench.wb(&["plan", "remove", &bench.h("other")]));

    let before = bench.refs(PLANS);

    let said = bench.take("third", &["-m", TWO]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("refs/watchbill/plans/fixes"), "{}", said.err);
    // No plan `third` is written: no ref under `plans/` came, and no plan's first commit names it.
    assert_eq!(bench.refs(PLANS), before);
    assert_eq!(bench.h("third"), "third");
}

// ---- WB-BUILD-182: `wb status <plan>` hints at `wb start <role> <plan> -n` under a plan that is blocked (#367) ----
//
// A plan is blocked where its first agent step, the tester, cannot start for the plan's own state: it is stale, or its
// file is written and not accepted. The hint is a line of git's form, under the plan's line, and only for one plan.

/// The hint under the plan `fixes`, which names it by its name since #757 (WB-STATUS-431), as it names it alone.
fn hint() -> String {
    "  (use \"wb start tester fixes -n\" to see why it cannot start)".to_string()
}

/// The lines of `wb status fixes` that hint at a dry run.
fn dry_run_hints(bench: &Bench, args: &[&str]) -> Vec<String> {
    let said = bench.wb(args);
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    said.out
        .lines()
        .filter(|line| line.contains("wb start ") && line.contains(" -n\""))
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_BUILD_182_status_of_a_stale_plan_hints_at_the_dry_run_under_the_plan() {
    let bench = bench();
    planned(&bench, &[ONE]);
    bench.job("fixes", TWO);
    assert!(
        bench.state("fixes").starts_with("state: stale ("),
        "{}",
        bench.show("fixes")
    );

    let said = bench.wb(&["status", &bench.h("fixes")]);

    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    let lines: Vec<&str> = said.out.lines().collect();
    let hint = lines
        .iter()
        .position(|line| *line == hint())
        .unwrap_or_else(|| panic!("{}", said.out));
    // Under the plan's line, which names its state.
    assert!(hint > 0 && lines[hint - 1].contains("stale ("), "{}", said.out);
    assert_eq!(dry_run_hints(&bench, &["status", &bench.h("fixes")]).len(), 1);
}

#[test]
fn test_WB_BUILD_182_status_of_a_written_plan_hints_and_of_an_accepted_plan_does_not() {
    let bench = bench();
    planned(&bench, &[ONE]);
    assert_eq!(dry_run_hints(&bench, &["status", &bench.h("fixes")]), [hint()]);

    ok(&bench.wb(&["accept", &bench.h("fixes")]));

    assert_eq!(
        dry_run_hints(&bench, &["status", &bench.h("fixes")]),
        Vec::<String>::new()
    );
}

#[test]
fn test_WB_BUILD_182_the_list_has_no_hint_at_a_dry_run_and_status_hints_false_turns_it_off() {
    let bench = bench();
    planned(&bench, &[ONE]);
    // The list is not of one plan: its hints are those of the heading.
    assert_eq!(dry_run_hints(&bench, &["status"]), Vec::<String>::new());
    assert_eq!(dry_run_hints(&bench, &["status", &bench.h("fixes")]).len(), 1);

    let mut yml = read(&config(&bench.repo.path));
    yml.push_str("status_hints: false\n");
    fs::write(config(&bench.repo.path), yml).unwrap();
    // `wb status` reads the settings as `HEAD` has them (#254): the line is committed.
    bench.git(&["commit", "-q", "-a", "-m", "No hints"]);

    assert_eq!(
        dry_run_hints(&bench, &["status", &bench.h("fixes")]),
        Vec::<String>::new()
    );
}

// ---- #404: the plan's file lives on the plan's ref, not on the plan's branch ----

/// The entry of the tree of the plan's ref that holds the plan's file (#404). Not `<plan>.yml`, as the issue first had
/// it: a plan may be named `plan` or `issue`, and `plan.yml` and `issue.yml` are entries of that tree already (the
/// session note on #404 says so).
const FILE_ON_REF: &str = "file.yml";

/// What is said where a plan's file of `fixes` is read once from its branch and written on its ref (#404). The plan is
/// named by its hash, and its branch by its name (#521).
fn moved(bench: &Bench) -> String {
    let fixes = bench.h("fixes");
    format!(
        "the plan's file of {0} is now on refs/watchbill/plans/{0}; .watchbill/plans/{0}.yml on plan-fixes is no longer read, and may be removed",
        fixes
    )
}

/// Whether bubblewrap can make a sandbox here: the planner's stand-in commits in its view, and under the stand-in for
/// bubblewrap it would commit in the checkout. A test that needs a sandbox says on standard error that it checked
/// nothing, and why.
fn sandboxed(test: &str) -> bool {
    match watchbill::view::works(Path::new(watchbill::view::BWRAP)) {
        Ok(()) => true,
        Err(why) if std::env::var_os("WB_TEST_REQUIRE_SANDBOX").is_some_and(|value| value == "1") => {
            panic!(
                "{}: WB_TEST_REQUIRE_SANDBOX=1, and bubblewrap cannot make a sandbox here: {}",
                test, why
            )
        }
        Err(why) => {
            eprintln!(
                "{}: nothing checked, bubblewrap cannot make a sandbox here: {}",
                test, why
            );
            false
        }
    }
}

/// A plan's file of `plan` as a planner writes it, with `interface` as its interface.
/// `plan` is the plan's hash, which its file names since #521.
fn plan_text(plan: &str, interface: &str) -> String {
    BARE_ISSUE
        .replace("{issue}", plan)
        .replace("  none\n", &format!("  {}\n", interface))
}

impl Bench {
    /// The runner's session from now on writes `text` as the plan's file of `plan` in its view, and commits that file
    /// alone, as the planner does.
    fn planner_writes(&self, plan: &str, text: &str) {
        let l = self.log.path.display().to_string();
        fs::write(self.log.path.join("planned.yml"), text).unwrap();
        let path = format!(".watchbill/plans/{}.yml", self.h(plan));
        script(
            &self.log.path.join("start.sh"),
            &format!(
                "echo start >> {l}/calls\nexec 2>> {l}/session.err\nmkdir -p .watchbill/plans\ncp {l}/planned.yml {path}\ngit add -f -- {path}\ngit -c user.name=Planner -c user.email=planner@example.org -c commit.gpgsign=false commit -q -m \"The plan's file of {plan}\"\nexit 0\n"
            ),
        );
    }

    /// The runner's session from now on commits nothing.
    fn session_commits_nothing(&self) {
        let l = self.log.path.display().to_string();
        script(
            &self.log.path.join("start.sh"),
            &format!("echo start >> {l}/calls\nexit 0\n"),
        );
    }

    /// The plan `fixes` of one job, its branch checked out, and a planner round whose session writes the plan's file
    /// with the interface `interface` (`plan_text`, which names the plan by its hash, #521): what the round said.
    fn round_one(&self, interface: &str) -> Said {
        self.job("fixes", ONE);
        let plan = self.h("fixes");
        self.on_branch("fixes");
        self.planner_writes("fixes", &plan_text(&plan, interface));
        self.start(&["planner", &plan])
    }

    /// The paths a commit changes against its parent, one to a line.
    fn changed_by(&self, commit: &str) -> String {
        self.git(&["diff-tree", "--no-commit-id", "--name-only", "-r", "--root", commit])
    }

    /// The commits of the plan's ref that change its plan's file, newest first.
    fn file_commits(&self, plan: &str) -> Vec<String> {
        self.git(&["rev-list", &format!("{}{}", PLANS, self.h(plan))])
            .lines()
            .filter(|commit| self.changed_by(commit).lines().any(|path| path == FILE_ON_REF))
            .map(str::to_string)
            .collect()
    }

    /// The one commit of the plan's ref that changes its plan's file.
    fn file_commit(&self, plan: &str) -> String {
        let found = self.file_commits(plan);
        assert_eq!(
            found.len(),
            1,
            "{:?}: the ref holds\n{}\nthe session said: {}",
            found,
            self.git(&["log", "--format=%H %s", &format!("{}{}", PLANS, self.h(plan))]),
            fs::read_to_string(self.log.path.join("session.err")).unwrap_or_default()
        );
        found[0].clone()
    }

    /// The plan's file that a commit of the plan's ref holds, where it holds one.
    fn file_at(&self, commit: &str) -> Option<String> {
        let run = self.run_in(
            "git",
            &["cat-file", "blob", &format!("{}:{}", commit, FILE_ON_REF)],
            &self.repo.path,
        );
        run.status.success().then(|| text(&run.stdout))
    }

    /// The commit of the plan's ref whose message starts with `first` and a line break, newest first.
    fn commit_starting(&self, plan: &str, first: &str) -> Option<String> {
        self.git(&["rev-list", &format!("{}{}", PLANS, self.h(plan))])
            .lines()
            .find(|commit| self.message(commit).starts_with(&format!("{}\n", first)))
            .map(str::to_string)
    }

    /// Whether the commit or the tag `object` is signed by the key of `name`, as git's `verb` (`verify-commit`,
    /// `verify-tag`) checks it.
    fn signed_by(&self, name: &str, verb: &str, object: &str) -> bool {
        let allowed = self.home.path.join(format!("allowed-{}", name));
        fs::write(&allowed, format!("{}@example.org {}\n", name, self.public(name))).unwrap();
        let setting = format!("gpg.ssh.allowedSignersFile={}", allowed.display());
        self.git_ok(&["-c", &setting, verb, object])
    }

    /// git in the repository with `input` on standard input, which must end with 0; what it printed, trimmed.
    fn git_input(&self, args: &[&str], input: &[u8]) -> String {
        use std::io::Write as _;
        let mut child = Command::new("git")
            .args(args)
            .current_dir(&self.repo.path)
            .env_clear()
            .envs(env_in(&self.home.path))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("git could not be started");
        child.stdin.take().unwrap().write_all(input).unwrap();
        let run = child.wait_with_output().unwrap();
        assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
        text(&run.stdout).trim().to_string()
    }

    /// `.watchbill/signers` on `main`, which is checked out, committed and pushed: Ada with `accept` and `start`, and Bob
    /// with `accept` alone.
    fn with_bob(&self) {
        put(
            &self.repo.path,
            ".watchbill/signers",
            &format!(
                "ada@example.org roles=\"accept,start\" {}\nbob@example.org roles=\"accept\" {}\n",
                self.public("ada"),
                self.public("bob")
            ),
        );
        self.git(&["commit", "-q", "-m", "Bob's key", "--", ".watchbill/signers"]);
        self.git(&["push", "-q", "origin", "main"]);
    }

    /// `wb accept fixes` with `main` checked out, which must end with 0.
    fn accept_on_main(&self) {
        self.git(&["checkout", "-q", "main"]);
        ok(&self.wb(&["accept", &self.h("fixes")]));
    }
}

// ---- WB-TASK-80: a planner round commits the plan's file on the plan's ref, after its stamp, and nothing on the branch ----

#[test]
fn test_WB_TASK_80_a_planner_round_commits_the_plan_s_file_on_the_plan_s_ref_after_its_stamp_and_nothing_on_the_branch()
{
    if !sandboxed("test_WB_TASK_80") {
        return;
    }
    let bench = bench();
    let main = bench.git(&["rev-parse", "main"]).trim().to_string();
    let said = bench.round_one("fn brake()");
    let text = plan_text(&bench.h("fixes"), "fn brake()");

    ok(&said);
    // One commit of the plan's ref holds the file, signed, after the round's stamp, and changes nothing else.
    let file = bench.file_commit("fixes");
    assert_eq!(bench.file_at(&file).as_deref(), Some(text.as_str()));
    assert_eq!(bench.changed_by(&file), format!("{}\n", FILE_ON_REF));
    assert!(bench.signed_by_ada(&file));
    let stamp = bench
        .commit_starting("fixes", "[stamp] planner round 1")
        .expect("no stamp of the planner on the plan's ref");
    assert_ne!(stamp, file);
    assert!(bench.git_ok(&["merge-base", "--is-ancestor", &stamp, &file]));
    // Nothing on the plan's branch: it stands where it was made, and holds no plan's file.
    assert_eq!(bench.git(&["rev-parse", "plan-fixes"]).trim(), main);
    let held = bench.git(&["ls-tree", "-r", "--name-only", "plan-fixes"]);
    assert!(!held.contains(".watchbill/plans/"), "{}", held);
    // What reads the plan's file reads it from the ref, whatever the working tree holds.
    let _ = fs::remove_file(
        bench
            .repo
            .path
            .join(format!(".watchbill/plans/{}.yml", bench.h("fixes"))),
    );
    assert!(
        bench.state("fixes").starts_with("state: written"),
        "{}",
        bench.show("fixes")
    );
}

// ---- WB-TASK-81: the push of the plan's ref carries the stamp and the file's commit; nothing is said for a person ----

#[test]
fn test_WB_TASK_81_the_push_of_the_plan_s_ref_carries_the_stamp_and_the_file_s_commit_and_nothing_is_said_to_push() {
    if !sandboxed("test_WB_TASK_81") {
        return;
    }
    let bench = bench();

    let said = bench.round_one("fn brake()");

    ok(&said);
    let file = bench.file_commit("fixes");
    let stamp = bench
        .commit_starting("fixes", "[stamp] planner round 1")
        .expect("no stamp of the planner on the plan's ref");
    let at_origin = bench
        .git_in(
            &bench.origin.path,
            &["rev-parse", &format!("{}{}", PLANS, bench.h("fixes"))],
        )
        .trim()
        .to_string();
    for commit in [&stamp, &file] {
        let held = bench
            .run_in(
                "git",
                &["merge-base", "--is-ancestor", commit, &at_origin],
                &bench.origin.path,
            )
            .status
            .success();
        assert!(held, "origin's ref {} does not hold {}", at_origin, commit);
    }
    // Nothing is said for a person to push, and nothing of the plan's branch went to origin.
    let all = format!("{}{}", said.out, said.err);
    assert!(!all.contains("git push"), "{}", all);
    assert_eq!(
        bench.git_in(
            &bench.origin.path,
            &["for-each-ref", "--format=%(refname)", "refs/heads/plan-fixes"]
        ),
        ""
    );
}

// ---- WB-TASK-81: a file's commit that cannot be pushed keeps the view, and the take-back writes it later ----

#[test]
fn test_WB_TASK_81_a_file_s_commit_that_origin_refuses_keeps_the_view_and_the_take_back_writes_it_later() {
    if !sandboxed("test_WB_TASK_81") {
        return;
    }
    let bench = bench();
    // origin lets the stamp through, and refuses the commit of the plan's file.
    let hook = bench.origin.path.join("hooks").join("pre-receive");
    script(
        &hook,
        "while read old new ref; do\n  if git log -1 --format=%s \"$new\" | grep -q '^\\[file\\]'; then echo 'no files here' >&2; exit 1; fi\ndone\nexit 0\n",
    );

    let said = bench.round_one("fn brake()");
    let text = plan_text(&bench.h("fixes"), "fn brake()");

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(bench.file_commits("fixes").is_empty());
    assert!(!said.err.contains("holds no lock"), "{}", said.err);
    // The view is kept and named, with the file in it: nothing of the file is lost.
    let kept = said
        .err
        .lines()
        .find_map(|line| line.split_once("the view is kept, with what was not taken back: "))
        .map(|(_, folder)| PathBuf::from(folder.trim()))
        .unwrap_or_else(|| panic!("the view is not named as kept: {}", said.err));
    assert!(kept.is_dir(), "{}", kept.display());

    fs::remove_file(&hook).unwrap();
    let again = bench.start(&["planner", &bench.h("fixes"), "--take-back"]);

    ok(&again);
    let file = bench.file_commit("fixes");
    assert_eq!(bench.file_at(&file).as_deref(), Some(text.as_str()));
    assert!(bench.signed_by_ada(&file));
    let at_origin = bench
        .git_in(
            &bench.origin.path,
            &["rev-parse", &format!("{}{}", PLANS, bench.h("fixes"))],
        )
        .trim()
        .to_string();
    assert_eq!(at_origin, file);
    assert!(!kept.exists(), "{}", kept.display());
}

// ---- WB-TASK-82: a commit on the ref that changes the file and more, or is signed without start, breaks the ref ----

#[test]
fn test_WB_TASK_82_a_file_commit_that_changes_more_than_the_file_or_is_signed_without_start_makes_the_ref_not_as_wb_writes_it(
) {
    if !sandboxed("test_WB_TASK_82") {
        return;
    }
    let bench = bench();
    bench.with_bob();
    ok(&bench.round_one("fn brake()"));
    let file = bench.file_commit("fixes");
    let parent = bench.git(&["rev-parse", &format!("{}^", file)]).trim().to_string();
    let tree = bench
        .git(&["rev-parse", &format!("{}^{{tree}}", file)])
        .trim()
        .to_string();
    let message = bench.message(&file);
    let full = format!("{}{}", PLANS, bench.h("fixes"));
    // The file's commit made again on its parent, with its message, a tree and the key of `who`; the ref moved to it.
    let remade = |tree: &str, who: &str| {
        let key = bench.key(who);
        let commit = bench.git_input(
            &[
                "-c",
                &format!("user.signingkey={}", key.display()),
                "commit-tree",
                tree,
                "-p",
                &parent,
                "-S",
                "-F",
                "-",
            ],
            message.as_bytes(),
        );
        bench.git(&["update-ref", &full, &commit]);
    };

    // Made again as wb made it, signed by Ada, who holds start: the ref is as wb writes it.
    remade(&tree, "ada");
    let log = bench.wb(&["log", &bench.h("fixes")]);
    assert_eq!(log.code, 0, "{}{}", log.out, log.err);
    assert!(!log.err.contains("not as wb writes it"), "{}", log.err);

    // The file and another entry changed.
    let listed = bench.git(&["ls-tree", &tree]);
    let blob = bench.git_input(&["hash-object", "-w", "--stdin"], b"more\n");
    let more = bench.git_input(
        &["mktree"],
        format!("{}100644 blob {}\tmore\n", listed, blob).as_bytes(),
    );
    remade(&more, "ada");
    let log = bench.wb(&["log", &bench.h("fixes")]);
    assert_eq!(log.code, 1, "{}{}", log.out, log.err);
    assert!(
        log.err.contains(&format!(
            "refs/watchbill/plans/{} is not as wb writes it",
            bench.h("fixes")
        )),
        "{}",
        log.err
    );

    // The file alone, signed by Bob, who holds accept and not start.
    remade(&tree, "bob");
    let log = bench.wb(&["log", &bench.h("fixes")]);
    assert_eq!(log.code, 1, "{}{}", log.out, log.err);
    assert!(
        log.err.contains(&format!(
            "refs/watchbill/plans/{} is not as wb writes it",
            bench.h("fixes")
        )),
        "{}",
        log.err
    );
}

#[test]
fn test_WB_TASK_82_a_commit_of_wb_plan_that_changes_the_plan_s_file_makes_the_ref_not_as_wb_writes_it() {
    if !sandboxed("test_WB_TASK_82") {
        return;
    }
    let bench = bench();
    ok(&bench.round_one("fn brake()"));
    bench.job("fixes", TWO);
    // The commit of wb plan, as wb wrote it: the ref holds.
    let added = bench.tip("fixes");
    let log = bench.wb(&["log", &bench.h("fixes")]);
    assert_eq!(log.code, 0, "{}{}", log.out, log.err);
    assert!(!log.err.contains("not as wb writes it"), "{}", log.err);
    // The same commit made again with another plan's file in its tree, signed by Ada, who holds accept.
    let parent = bench.git(&["rev-parse", &format!("{}^", added)]).trim().to_string();
    let tree = bench
        .git(&["rev-parse", &format!("{}^{{tree}}", added)])
        .trim()
        .to_string();
    let blob = bench.git_input(
        &["hash-object", "-w", "--stdin"],
        plan_text(&bench.h("fixes"), "fn brake(void)").as_bytes(),
    );
    let entries: String = bench
        .git(&["ls-tree", &tree])
        .lines()
        .map(|entry| match entry.ends_with(&format!("\t{}", FILE_ON_REF)) {
            true => format!("100644 blob {}\t{}\n", blob, FILE_ON_REF),
            false => format!("{}\n", entry),
        })
        .collect();
    assert!(entries.contains(&blob), "{}", entries);
    let changed = bench.git_input(&["mktree"], entries.as_bytes());
    let key = bench.key("ada");
    let commit = bench.git_input(
        &[
            "-c",
            &format!("user.signingkey={}", key.display()),
            "commit-tree",
            &changed,
            "-p",
            &parent,
            "-S",
            "-F",
            "-",
        ],
        bench.message(&added).as_bytes(),
    );
    bench.git(&["update-ref", &format!("{}{}", PLANS, bench.h("fixes")), &commit]);

    let log = bench.wb(&["log", &bench.h("fixes")]);

    assert_eq!(log.code, 1, "{}{}", log.out, log.err);
    assert!(
        log.err.contains(&format!(
            "refs/watchbill/plans/{} is not as wb writes it",
            bench.h("fixes")
        )),
        "{}",
        log.err
    );
    assert!(log.err.contains(FILE_ON_REF), "{}", log.err);
}

// ---- WB-TASK-83: wb plan edit commits on the plan's ref, signed with accept ----

#[test]
fn test_WB_TASK_83_plan_edit_commits_the_edit_on_the_plan_s_ref_signed_by_the_person_with_accept() {
    if !sandboxed("test_WB_TASK_83") {
        return;
    }
    let bench = bench();
    bench.with_bob();
    let main = bench.git(&["rev-parse", "main"]).trim().to_string();
    ok(&bench.round_one("fn brake()"));
    let before = bench.tip("fixes");
    bench.editor("sed -i 's/^  fn brake()$/  fn brake(void)/' \"$1\"\n");
    // The person signs with Bob's key, which holds accept and not start.
    let bob = bench.key("bob");
    bench.git(&["config", "user.signingkey", bob.to_str().unwrap()]);

    let said = bench.wb(&["plan", "edit", &bench.h("fixes")]);

    ok(&said);
    let tip = bench.tip("fixes");
    assert_ne!(tip, before);
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", tip)]).trim(), before);
    assert_eq!(bench.changed_by(&tip), format!("{}\n", FILE_ON_REF));
    assert_eq!(
        bench.file_at(&tip),
        Some(plan_text(&bench.h("fixes"), "fn brake(void)"))
    );
    assert!(bench.signed_by("bob", "verify-commit", &tip));
    let log = bench.wb(&["log", &bench.h("fixes")]);
    assert_eq!(log.code, 0, "{}{}", log.out, log.err);
    assert!(!log.err.contains("not as wb writes it"), "{}", log.err);
    // Nothing on the plan's branch.
    assert_eq!(bench.git(&["rev-parse", "plan-fixes"]).trim(), main);
}

// ---- WB-TASK-84: wb accept with the default branch checked out signs a tag on the ref's commit, and writes no file ----

#[test]
fn test_WB_TASK_84_accept_on_the_default_branch_signs_a_tag_on_the_ref_s_commit_and_writes_no_file() {
    if !sandboxed("test_WB_TASK_84") {
        return;
    }
    let bench = bench();
    ok(&bench.round_one("fn brake()"));
    let text = plan_text(&bench.h("fixes"), "fn brake()");
    next_second();
    bench.git(&["checkout", "-q", "main"]);
    let head = bench.git(&["rev-parse", "HEAD"]);
    let status = bench.git(&["status", "--porcelain"]);

    let said = bench.wb(&["accept", &bench.h("fixes")]);

    ok(&said);
    let tags = bench.git(&[
        "for-each-ref",
        "--format=%(refname) %(*objecttype) %(*objectname)",
        &format!("refs/tags/watchbill/accept/{}/", bench.h("fixes")),
    ]);
    let found: Vec<&str> = tags.lines().collect();
    assert_eq!(found.len(), 1, "{}", tags);
    let parts: Vec<&str> = found[0].split(' ').collect();
    assert_eq!(parts.get(1), Some(&"commit"), "{}", tags);
    let accepted = parts[2];
    assert!(bench.git_ok(&[
        "merge-base",
        "--is-ancestor",
        accepted,
        &format!("{}{}", PLANS, bench.h("fixes"))
    ]));
    assert_eq!(bench.file_at(accepted), Some(text));
    assert!(bench.signed_by("ada", "verify-tag", parts[0]));
    // No file is written, and nothing is committed.
    assert_eq!(bench.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(bench.git(&["status", "--porcelain"]), status);
    assert!(!bench
        .repo
        .path
        .join(format!(".watchbill/plans/{}.accepted", bench.h("fixes")))
        .exists());
    assert!(
        bench.state("fixes").starts_with("state: accepted by "),
        "{}",
        bench.show("fixes")
    );
}

// ---- WB-TASK-85: a planner round after the acceptance's tag voids it ----

#[test]
fn test_WB_TASK_85_a_planner_round_after_the_acceptance_s_tag_voids_it() {
    if !sandboxed("test_WB_TASK_85") {
        return;
    }
    let bench = bench();
    ok(&bench.round_one("fn brake()"));
    next_second();
    bench.accept_on_main();
    assert!(
        bench.state("fixes").starts_with("state: accepted by "),
        "{}",
        bench.show("fixes")
    );
    next_second();
    bench.on_branch("fixes");
    bench.planner_writes("fixes", &plan_text(&bench.h("fixes"), "fn brake(void)"));

    ok(&bench.start(&["planner", &bench.h("fixes")]));

    let state = bench.state("fixes");
    assert!(!state.starts_with("state: accepted"), "{}", state);
    // No tester is handed out on it.
    bench.session_commits_nothing();
    let said = bench.start(&["tester", &bench.h("fixes")]);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(bench.commit_starting("fixes", "[stamp] tester round 1").is_none());
    // Accepted again, the new file holds.
    next_second();
    bench.accept_on_main();
    assert!(
        bench.state("fixes").starts_with("state: accepted by "),
        "{}",
        bench.show("fixes")
    );
}

// ---- WB-BUILD-200: the tester starts from the plan's file on the ref, with no .watchbill/plans/ in HEAD ----

#[test]
fn test_WB_BUILD_200_the_tester_starts_from_the_plan_s_file_on_the_ref_with_no_plans_folder_in_head() {
    if !sandboxed("test_WB_BUILD_200") {
        return;
    }
    let bench = bench();
    ok(&bench.round_one("fn brake()"));
    let text = plan_text(&bench.h("fixes"), "fn brake()");
    next_second();
    bench.accept_on_main();
    bench.on_branch("fixes");
    let held = bench.git(&["ls-tree", "-r", "--name-only", "HEAD"]);
    assert!(!held.contains(".watchbill/plans/"), "{}", held);
    // A file left in the working tree is not what is read.
    let _ = fs::remove_file(
        bench
            .repo
            .path
            .join(format!(".watchbill/plans/{}.yml", bench.h("fixes"))),
    );
    bench.session_commits_nothing();

    let said = bench.start(&["tester", &bench.h("fixes")]);

    ok(&said);
    assert_eq!(
        bench.calls().iter().filter(|call| *call == "start").count(),
        2,
        "{:?}",
        bench.calls()
    );
    // The tester's stamp holds the plan's file it was handed: the one on the ref.
    let stamp = bench
        .commit_starting("fixes", "[stamp] tester round 1")
        .expect("no stamp of the tester on the plan's ref");
    assert_eq!(bench.git(&["cat-file", "blob", &format!("{}:issue.yml", stamp)]), text);
}

#[test]
fn test_WB_BUILD_200_from_the_default_branch_the_planner_round_makes_the_plan_s_branch_and_the_tester_needs_no_branch()
{
    if !sandboxed("test_WB_BUILD_200") {
        return;
    }
    let bench = bench();
    let main = bench.git(&["rev-parse", "main"]).trim().to_string();
    bench.job("fixes", ONE);
    assert!(!bench.git_ok(&["rev-parse", "--verify", "-q", "refs/heads/plan-fixes"]));
    bench.planner_writes("fixes", &plan_text(&bench.h("fixes"), "fn brake()"));

    let said = bench.start(&["planner", &bench.h("fixes"), "-v"]);

    ok(&said);
    let all = format!("{}{}", said.out, said.err);
    assert!(
        all.contains("the plan's branch plan-fixes is not there, so it is made at"),
        "{}",
        all
    );
    // Made at the round's base, with nothing committed on it, and nothing of it pushed; main is still checked out.
    assert_eq!(bench.git(&["rev-parse", "plan-fixes"]).trim(), main);
    assert_eq!(bench.git(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/main");
    assert_eq!(
        bench.git_in(
            &bench.origin.path,
            &["for-each-ref", "--format=%(refname)", "refs/heads/plan-fixes"]
        ),
        ""
    );

    // The start of work as the README gives it: accept, then the tester with no --branch. From main it finds the
    // branch. Changed by #299: no checkout of it is asked for (WB-BUILD-187, which replaces the guard of #296), so the
    // tester starts from main, on the plan's branch, and main stays checked out.
    next_second();
    bench.accept_on_main();
    bench.session_commits_nothing();
    let tester = bench.start(&["tester", &bench.h("fixes")]);

    ok(&tester);
    assert!(!tester.err.contains("Give --branch"), "{}", tester.err);
    assert!(!tester.err.contains("Check out"), "{}", tester.err);
    let stamp = bench
        .commit_starting("fixes", "[stamp] tester round 1")
        .expect("no stamp of the tester on the plan's ref");
    let message = bench.git(&["log", "-1", "--format=%B", &stamp]);
    assert!(message.contains("\nbranch: plan-fixes\n"), "{}", message);
    assert_eq!(bench.git(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/main");
    assert_eq!(bench.git(&["rev-parse", "plan-fixes"]).trim(), main);
}

// ---- WB-TASK-86: a plan whose file is on its branch alone has it read once by the next round, and written on the ref ----

#[test]
fn test_WB_TASK_86_a_plan_s_file_on_its_branch_alone_is_read_once_by_the_next_round_and_written_on_the_ref() {
    if !sandboxed("test_WB_TASK_86") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    // A plan begun before: its file committed on its branch, as a planner before #404 left it.
    bench.commit_plan_file("fixes");
    let branch = bench.git(&["rev-parse", "plan-fixes"]).trim().to_string();
    let text = BARE_ISSUE.replace("{issue}", &bench.h("fixes"));
    bench.session_commits_nothing();

    let said = bench.start(&["planner", &bench.h("fixes")]);

    ok(&said);
    let all = format!("{}{}", said.out, said.err);
    assert!(all.contains(&moved(&bench)), "{}", all);
    let file = bench.file_commit("fixes");
    assert_eq!(bench.file_at(&file), Some(text.clone()));
    assert!(bench.signed_by_ada(&file));
    // The branch is not changed: wb removes nothing from it.
    assert_eq!(bench.git(&["rev-parse", "plan-fixes"]).trim(), branch);
    assert_eq!(
        bench.git(&[
            "cat-file",
            "blob",
            &format!("plan-fixes:.watchbill/plans/{}.yml", bench.h("fixes"))
        ]),
        text
    );

    // Once: the next round reads it from the ref, and says nothing of the branch.
    next_second();
    let again = bench.start(&["planner", &bench.h("fixes")]);
    ok(&again);
    let all = format!("{}{}", again.out, again.err);
    assert!(!all.contains("is no longer read"), "{}", all);
    assert_eq!(bench.file_commits("fixes").len(), 1);
}

#[test]
fn test_WB_TASK_86_a_plan_s_file_on_its_branch_larger_than_1_mib_is_not_read_and_nothing_is_written_on_the_ref() {
    if !sandboxed("test_WB_TASK_86") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    bench.on_branch("fixes");
    let path = format!(".watchbill/plans/{}.yml", bench.h("fixes"));
    put(&bench.repo.path, &path, &"#".repeat(1024 * 1024 + 1));
    bench.git(&["add", "-f", "--", &path]);
    bench.git(&["commit", "-q", "-m", "A plan's file too large"]);
    bench.session_commits_nothing();

    let said = bench.start(&["planner", &bench.h("fixes")]);

    let all = format!("{}{}", said.out, said.err);
    assert!(!all.contains("is no longer read"), "{}", all);
    assert!(bench.file_commits("fixes").is_empty());
}

// ---- WB-BUILD-203, WB-BUILD-204: a plan of `wb plan` is no issue of the tracker, for every role after the planner ----

/// The tracker's `issue_text` from now on is a stand-in that refuses a name that is not a number, as `gh` does, ending
/// with 1 and `invalid issue format: "<name>"`; it logs each run as `text <name>` in the calls.
fn tracker_that_refuses_a_name(bench: &Bench) {
    let l = bench.log.path.display().to_string();
    script(
        &bench.log.path.join("text.sh"),
        &format!(
            "echo \"text $1\" >> {l}/calls\ncase \"$1\" in\n  ''|*[!0-9]*) echo \"invalid issue format: \\\"$1\\\"\" >&2; exit 1;;\nesac\necho \"The text of issue $1.\"\nexit 0\n"
        ),
    );
}

/// The plan `fixes` of one job, planned and accepted, the checkout on `main`, and the tracker refusing a name.
fn accepted_plan_with_a_tracker_that_refuses_a_name(bench: &Bench) {
    ok(&bench.round_one("fn brake()"));
    next_second();
    bench.accept_on_main();
    tracker_that_refuses_a_name(bench);
}

#[test]
fn test_WB_BUILD_203_a_role_after_the_planner_of_a_plan_of_wb_plan_runs_no_issue_text_with_the_plan_s_name_and_is_brought_the_planner_s_text(
) {
    if !sandboxed("test_WB_BUILD_203") {
        return;
    }
    let bench = bench();
    accepted_plan_with_a_tracker_that_refuses_a_name(&bench);
    let l = bench.log.path.display().to_string();
    // The session copies what it is brought, which the sandbox holds at /run/watchbill/in.
    script(
        &bench.log.path.join("start.sh"),
        &format!(
            "echo start >> {l}/calls\ncp {}/issue.text {l}/seen 2>> {l}/session.err\nexit 0\n",
            watchbill::view::BROUGHT
        ),
    );

    for role in ["tester", "coder"] {
        let _ = fs::remove_file(bench.log.path.join("seen"));
        let said = bench.start(&[role, &bench.h("fixes")]);

        let all = format!("{}{}", said.out, said.err);
        assert!(!all.contains("invalid issue format"), "{}: {}", role, all);
        assert!(!all.contains("`issue_text`"), "{}: {}", role, all);
        ok(&said);
        assert!(
            !bench.calls().iter().any(|call| call == "text fixes"),
            "{}: issue_text was run with the plan's name: {:?}",
            role,
            bench.calls()
        );
        let seen = fs::read_to_string(bench.log.path.join("seen")).unwrap_or_default();
        assert!(seen.contains(ONE), "{}: issue.text holds {:?}", role, seen);
    }
}

#[test]
fn test_WB_BUILD_203_bring_in_for_of_a_plan_of_wb_plan_writes_the_planner_s_text_as_issue_text_and_runs_no_issue_text()
{
    let bench = bench();
    accepted_plan_with_a_tracker_that_refuses_a_name(&bench);
    let root = bench.repo.path.to_str().unwrap();
    // The reviewer and the fixer are brought a change too: the bench's patterns of the change.
    let mut yml = read(&config(&bench.repo.path));
    yml.push_str("change_text: 'echo The text of the change.'\nchange_comment_bodies: 'true'\n");
    fs::write(config(&bench.repo.path), yml).unwrap();
    bench.git(&["add", "--", ".watchbill/watchbill.yml"]);
    bench.git(&["commit", "-q", "-m", "The patterns of the change"]);
    let fixes = bench.h("fixes");
    for role in ["tester", "coder", "reviewer", "fixer"] {
        let out = folder_named("brought");
        let alone = ["reviewer", "fixer"].contains(&role);
        let session = watchbill::brought::Session {
            role,
            issue: Some(&fixes),
            change: alone.then_some("7"),
            branch: alone.then_some("main"),
            paths: None,
            round: alone.then_some("1"),
        };

        let brought = watchbill::brought::bring_in_for(root, &session, &out.path);

        if let Err(why) = &brought {
            panic!("{}: {}", role, why);
        }
        let text = read(&out.path.join("in/issue.text"));
        assert!(text.contains(ONE), "{}: {}", role, text);
        assert!(
            !bench
                .calls()
                .iter()
                .any(|call| call == "text fixes" || *call == format!("text {}", fixes)),
            "{}: {:?}",
            role,
            bench.calls()
        );
    }
}

#[test]
fn test_WB_BUILD_204_a_dry_start_of_a_plan_of_wb_plan_names_no_issue_text_and_says_it_brings_in_the_plan_s_own_text() {
    let bench = bench();
    accepted_plan_with_a_tracker_that_refuses_a_name(&bench);

    let said = bench.start(&["tester", &bench.h("fixes"), "-n"]);

    let all = format!("{}{}", said.out, said.err);
    assert!(!all.contains("issue_text"), "{}", all);
    assert!(all.contains("the plan's own text"), "{}", all);
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("text ")),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_BUILD_203_a_start_of_a_plan_of_wb_plan_removed_runs_no_issue_text_with_the_plan_s_name() {
    let bench = bench();
    accepted_plan_with_a_tracker_that_refuses_a_name(&bench);
    // A plan is removed only where no work of it has started: the branch of the planner's round is dropped first.
    bench.git_ok(&["branch", "-D", "plan-fixes"]);
    ok(&bench.wb(&["plan", "remove", &bench.h("fixes")]));

    let said = bench.start(&["tester", &bench.h("fixes")]);

    // Refused by `issue::for_prompt`: the jobs the acceptance names are none now, so it counts for nothing.
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("is not accepted"), "{}", said.err);
    assert!(
        !bench.calls().iter().any(|call| call == "text fixes"),
        "{:?}: {}{}",
        bench.calls(),
        said.out,
        said.err
    );
}

// ---- WB-PROMPT-95: `{issue_address}` of a plan of `wb plan` is `none`, never a link made of the plan's name ----

/// The pattern the project's text of `{issue_address}` is filled from: a link made of the issue.
const LINK: &str = "https://tracker.example/issues/";

/// The bench with the pattern `issue_address` and a project text that names `{issue_address}`, on `main` and pushed.
fn with_an_address_in_the_project_text(bench: &Bench) {
    let mut yml = read(&config(&bench.repo.path));
    yml.push_str(&format!("issue_address: '{}{{issue}}'\n", LINK));
    fs::write(config(&bench.repo.path), yml).unwrap();
    put(
        &bench.repo.path,
        ".watchbill/project/all.md",
        "The issue is at: {issue_address}\n",
    );
    bench.git(&["add", "--", ".watchbill/watchbill.yml", ".watchbill/project/all.md"]);
    bench.git(&["commit", "-q", "-m", "The address of the issue"]);
    bench.git(&["push", "-q", "origin", "main"]);
}

/// The plan `fixes` of `wb plan`, planned and accepted, with the pattern and the project's text of the address.
fn accepted_plan_with_an_address(bench: &Bench) {
    with_an_address_in_the_project_text(bench);
    ok(&bench.round_one("fn brake()"));
    next_second();
    bench.accept_on_main();
}

/// The line of the project's text that holds the address, in what was printed.
fn address_line(printed: &str) -> String {
    printed
        .lines()
        .find(|line| line.starts_with("The issue is at:"))
        .unwrap_or_else(|| panic!("the project's text is not in the prompt: {}", printed))
        .to_string()
}

#[test]
fn test_WB_PROMPT_95_a_prompt_of_a_plan_of_wb_plan_holds_none_for_the_issue_address_and_no_link_of_its_name() {
    if !sandboxed("test_WB_PROMPT_95") {
        return;
    }
    let bench = bench();
    accepted_plan_with_an_address(&bench);
    for role in ["tester", "coder", "reviewer", "fixer"] {
        let fixes = bench.h("fixes");
        let mut args = vec![role, fixes.as_str()];
        if ["reviewer", "fixer"].contains(&role) {
            args.extend(["--change", "7", "--branch", "main", "--round", "1"]);
        }
        let said = bench.child("prompt", &args);
        ok(&said);
        assert_eq!(
            address_line(&said.out),
            "The issue is at: none",
            "{}: {}",
            role,
            said.out
        );
        assert!(!said.out.contains(LINK), "{}: {}", role, said.out);
    }
}

#[test]
fn test_WB_PROMPT_95_show_origin_names_a_plan_of_wb_plan_as_the_source_of_none_for_the_issue_address() {
    if !sandboxed("test_WB_PROMPT_95") {
        return;
    }
    let bench = bench();
    accepted_plan_with_an_address(&bench);

    let said = bench.child("prompt", &["tester", &bench.h("fixes"), "--show-origin"]);

    ok(&said);
    let line = said
        .out
        .lines()
        .find(|line| line.starts_with("# {issue_address}"))
        .unwrap_or_else(|| panic!("no origin line of issue_address: {}", said.out));
    // Changed by #708 (WB-BUILD-394): no line names "a plan of wb plan"; it says "a plan".
    assert!(line.contains("none") && line.contains("a plan"), "{}", line);
    assert!(
        !line.contains("plan of wb plan") && !line.contains("wb plan"),
        "{}",
        line
    );
    assert!(!line.contains("pattern"), "{}", line);
}

/// A control, not red without the code: the stamp never held `issue_address` (`prompt::STAMPED`), before this change too.
#[test]
fn test_WB_PROMPT_95_control_a_stamp_of_a_plan_of_wb_plan_holds_no_link_of_its_name() {
    if !sandboxed("test_WB_PROMPT_95") {
        return;
    }
    let bench = bench();
    accepted_plan_with_an_address(&bench);

    let said = bench.child("prompt", &["tester", &bench.h("fixes"), "--stamp"]);

    ok(&said);
    assert!(!said.out.contains(LINK), "{}", said.out);
}

/// Of the roles, only the planner's prompt is handed out for a removed plan: the others are refused, as the plan's file
/// is not accepted any more.
#[test]
fn test_WB_PROMPT_95_the_planner_s_prompt_of_a_plan_of_wb_plan_removed_holds_none_for_the_issue_address() {
    if !sandboxed("test_WB_PROMPT_95") {
        return;
    }
    let bench = bench();
    accepted_plan_with_an_address(&bench);
    // A plan is removed only where no work of it has started: the branch of the planner's round is dropped first.
    bench.git_ok(&["branch", "-D", "plan-fixes"]);
    ok(&bench.wb(&["plan", "remove", &bench.h("fixes")]));

    let said = bench.child("prompt", &["planner", &bench.h("fixes"), "--runner", "stand-in"]);

    ok(&said);
    assert_eq!(address_line(&said.out), "The issue is at: none", "{}", said.out);
    assert!(!said.out.contains(LINK), "{}", said.out);
    let tester = bench.child("prompt", &["tester", &bench.h("fixes"), "--branch", "main"]);
    assert_eq!(tester.code, 1, "{}", tester.err);
    assert!(tester.out.is_empty(), "{}", tester.out);
}

#[test]
fn test_WB_PROMPT_95_a_start_of_a_plan_of_wb_plan_hands_out_no_link_of_its_name() {
    if !sandboxed("test_WB_PROMPT_95") {
        return;
    }
    let bench = bench();
    accepted_plan_with_an_address(&bench);
    let l = bench.log.path.display().to_string();
    // The runner's `start` is given the whole prompt as its last word: it writes that word in a file.
    script(
        &bench.log.path.join("start.sh"),
        &format!("echo start >> {l}/calls\nprintf '%s\\n' \"$3\" > {l}/prompt-seen\nexit 0\n"),
    );

    let said = bench.start(&["tester", &bench.h("fixes")]);

    ok(&said);
    let seen = fs::read_to_string(bench.log.path.join("prompt-seen")).unwrap_or_default();
    assert_eq!(address_line(&seen), "The issue is at: none", "{}", seen);
    assert!(!seen.contains(LINK), "{}", seen);
}

#[test]
fn test_WB_PROMPT_95_an_issue_address_given_is_used_as_it_is_for_a_plan_of_wb_plan() {
    if !sandboxed("test_WB_PROMPT_95") {
        return;
    }
    let bench = bench();
    accepted_plan_with_an_address(&bench);

    let said = bench.child(
        "prompt",
        &["tester", &bench.h("fixes"), "--issue_address", "given-by-hand"],
    );

    ok(&said);
    assert_eq!(
        address_line(&said.out),
        "The issue is at: given-by-hand",
        "{}",
        said.out
    );
}

#[test]
fn test_WB_PROMPT_95_the_plan_of_an_issue_is_still_filled_from_the_pattern_with_its_number() {
    let bench = bench();
    with_an_address_in_the_project_text(&bench);
    // `303` is no plan of `wb plan`: no ref of it is there.
    let said = bench.child("prompt", &["tester", "303", "--branch", "main"]);

    ok(&said);
    assert_eq!(
        address_line(&said.out),
        format!("The issue is at: {}303", LINK),
        "{}",
        said.out
    );
}

// ---- #521: a plan's tree is its jobs, and a plan is named by its first commit ----
//
// The owner's choice of 2026-12-08 (#521): `wb plan <job>... [-b <name>]` writes the plan in the form of an intake of
// #520, one signed commit to a job on the plan's first-parent line, the first with no parent; the ref is named by the
// hash of that first commit, and `-b <name>` is written once in it, as its trailer `Name:`. The record is read with git
// alone.

impl Bench {
    /// The names under `refs/watchbill/plans/`, one to an item.
    fn plan_names(&self) -> Vec<String> {
        self.refs(PLANS)
            .lines()
            .filter_map(|full| full.strip_prefix(PLANS))
            .map(str::to_string)
            .collect()
    }

    /// The commits of a ref's first-parent line, oldest first.
    fn first_parents(&self, full: &str) -> Vec<String> {
        self.git(&["rev-list", "--reverse", "--first-parent", full])
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The values of the trailer `key` of a commit's message, as git reads its trailers.
    fn trailer(&self, commit: &str, key: &str) -> Vec<String> {
        self.git(&[
            "log",
            "-1",
            &format!("--format=%(trailers:key={},valueonly,unfold)", key),
            commit,
        ])
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
    }

    /// The hash of the one plan, which must be the hash of its ref's first commit, with no parent.
    fn only_plan(&self) -> String {
        let names = self.plan_names();
        assert_eq!(names.len(), 1, "{}", self.refs(PLANS));
        let plan = names[0].clone();
        let firsts = self.first_parents(&format!("{}{}", PLANS, plan));
        assert_eq!(
            firsts.first(),
            Some(&plan),
            "the plan's ref is not named by its first commit"
        );
        let parents = self.git(&["rev-list", "--parents", "-n", "1", &plan]);
        assert_eq!(
            parents.split_whitespace().count(),
            1,
            "the first commit has a parent: {}",
            parents
        );
        plan
    }
}

// Since #655 no command makes a plan with no name: `wb plan <job>...` with no `-b`, which this test ran too, is gone.
#[test]
fn test_WB_JOB_266_wb_plan_b_is_named_by_its_first_commit_with_no_plan_yml() {
    let bench = bench();
    let (one, two) = (bench.job("fixes", ONE), bench.job("fixes", TWO));

    let plan = bench.only_plan();
    assert!(is_hash(&plan), "{}", plan);
    let mut sorted = [one.clone(), two.clone()];
    sorted.sort();
    let listed = bench.git(&["ls-tree", "-r", "--name-only", &format!("{}{}", PLANS, plan)]);
    assert_eq!(listed, format!("jobs/{}\njobs/{}\n", sorted[0], sorted[1]));
    let first = bench.first_parents(&format!("{}{}", PLANS, plan))[0].clone();
    assert_eq!(bench.trailer(&first, "Name"), vec!["fixes".to_string()]);
    assert_eq!(bench.git(&["for-each-ref", "refs/watchbill/aliases/"]), "");
}

#[test]
fn test_WB_JOB_276_wb_plan_of_jobs_writes_one_signed_intake_to_a_job_in_the_order_given_with_its_source_and_level() {
    let bench = bench();
    let three = bench.job("fixes", THREE);
    let one = bench.add(
        "fixes",
        &["-m", ONE, "--source", "requirements/brake.md:42", "--level", "public"],
    );
    let two = bench.add("fixes", &["--from", "github", "14"]);

    let plan = bench.only_plan();
    let commits = bench.first_parents(&format!("{}{}", PLANS, plan));
    assert_eq!(commits.len(), 3, "{:?}", commits);
    let mut before: Vec<String> = Vec::new();
    for ((commit, job), (source, level, from)) in commits.iter().zip([&three, &one, &two]).zip([
        ("none", "internal", None),
        ("requirements/brake.md:42", "public", None),
        ("none", "internal", Some("github 14")),
    ]) {
        let message = bench.message(commit);
        assert!(
            message.lines().any(|line| line == format!("job {}", job)),
            "{}",
            message
        );
        assert_eq!(bench.trailer(commit, "Source"), vec![source.to_string()], "{}", message);
        assert_eq!(bench.trailer(commit, "Level"), vec![level.to_string()], "{}", message);
        assert_eq!(
            bench.trailer(commit, "From"),
            from.map(|from| vec![from.to_string()]).unwrap_or_default(),
            "{}",
            message
        );
        assert!(bench.signed_by_ada(commit), "{} is not signed", commit);
        // Each commit adds its own job, and no other.
        let held: Vec<String> = bench
            .git(&["ls-tree", "--name-only", &format!("{}:jobs", commit)])
            .lines()
            .map(str::to_string)
            .collect();
        let added: Vec<&String> = held.iter().filter(|hash| !before.contains(hash)).collect();
        assert_eq!(added, vec![job], "{}", commit);
        before = held;
    }
}

#[test]
fn test_WB_JOB_278_the_stamp_of_a_session_on_a_plan_holds_the_plans_whole_hash() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.only_plan();
    bench.on_branch("fixes");

    let said = bench.start(&["planner", &plan[..7]]);

    ok(&said);
    let full = format!("{}{}", PLANS, plan);
    let stamp = bench
        .git(&["rev-list", &full])
        .lines()
        .find(|commit| bench.message(commit).starts_with("[stamp] planner round 1\n"))
        .map(str::to_string)
        .unwrap_or_else(|| panic!("no stamp of the planner: {}", bench.git(&["log", "--format=%s", &full])));
    let message = bench.message(&stamp);
    assert!(
        message.lines().any(|line| line == format!("plan: {}", plan)),
        "{}",
        message
    );
    assert!(!message.lines().any(|line| line == "plan: fixes"), "{}", message);
}

#[test]
fn test_WB_JOB_279_the_plans_branch_is_made_from_its_name_through_the_pattern_branch_and_from_its_hash_with_no_name() {
    let bench = bench();
    bench.job("fixes", ONE);
    let named = bench.only_plan();

    let said = bench.start(&["planner", &named]);

    ok(&said);
    assert!(bench.git_ok(&["rev-parse", "--verify", "-q", "refs/heads/plan-fixes"]));
    assert!(!bench.git_ok(&["rev-parse", "--verify", "-q", &format!("refs/heads/plan-{}", named)]));

    // A plan with no name, which no command makes since #655 and is still read: its branch is made from its hash.
    bench.git(&["checkout", "-q", "main"]);
    let hashed = bench.unnamed(TWO);

    let said = bench.start(&["planner", &hashed]);

    ok(&said);
    assert!(bench.git_ok(&["rev-parse", "--verify", "-q", &format!("refs/heads/plan-{}", hashed)]));
}

// ---- WB-JOB-282: a pattern that asks the tracker about a plan is given its name, and its hash where it has none ----

#[test]
fn test_WB_JOB_282_a_pattern_that_asks_the_tracker_of_a_plan_is_given_its_name_and_its_whole_hash_where_it_has_none() {
    let bench = bench();
    bench.job("fixes", ONE);
    let fixes = bench.h("fixes");
    // A plan with no name, which no command makes since #655 and is still read.
    let unnamed = bench.unnamed(TWO);
    // Changed by #659: a start reads no `issue_comment_bodies`, and a plan of `wb plan` brings in its planner's text in
    // place of `issue_text`. A plan removed by `wb plan remove` has no planner's text, so its planner start runs
    // `issue_text`, and that is the pattern held to the plan's word here.
    ok(&bench.wb(&["plan", "remove", &fixes]));
    ok(&bench.wb(&["plan", "remove", &unnamed]));

    // A planner start runs `issue_text` once: with the name `-b` gave.
    bench.on_branch("fixes");
    ok(&bench.start(&["planner", &fixes]));
    let calls = bench.calls();
    assert_eq!(
        calls.iter().filter(|call| *call == "text fixes").count(),
        1,
        "{:?}",
        calls
    );
    assert!(!calls.iter().any(|call| call.contains(&fixes)), "{:?}", calls);

    // A plan with no name: with its whole hash.
    bench.on_branch(&unnamed);
    ok(&bench.start(&["planner", &unnamed]));
    let calls = bench.calls();
    assert_eq!(
        calls
            .iter()
            .filter(|call| **call == format!("text {}", unnamed))
            .count(),
        1,
        "{:?}",
        calls
    );
}

// ---- WB-JOB-283: a plan whose branch is made from the word of another's is refused where its branch or word is used ----

/// Two plans whose first commits both name `fixes`, as two people make them before a fetch: the first is set aside while
/// the second is made, then put back. Their hashes, the first's first.
fn two_plans_named_fixes(bench: &Bench) -> (String, String) {
    bench.job("fixes", ONE);
    let first = bench.h("fixes");
    let full = format!("{}{}", PLANS, first);
    bench.git(&["update-ref", "refs/kept/first", &full]);
    bench.git(&["update-ref", "-d", &full]);
    bench.job("fixes", TWO);
    let second = bench.h("fixes");
    bench.git(&["update-ref", &full, "refs/kept/first"]);
    bench.git(&["update-ref", "-d", "refs/kept/first"]);
    assert_ne!(first, second);
    (first, second)
}

/// Each command that makes, uses or accepts a plan's branch, or fills a pattern with its word, given `plan`: it ends with
/// 1, names `plan` and each of `others`, and writes no ref.
fn refused_for_a_word_shared(bench: &Bench, plan: &str, others: &[&str]) {
    let before = bench.git(&["for-each-ref", "--format=%(refname) %(objectname)"]);
    let shown = |name: &str| name.chars().take(12).collect::<String>();
    for (command, args) in [
        ("start", vec!["planner", plan]),
        ("start", vec!["tester", plan]),
        ("prompt", vec!["tester", plan]),
        ("wb", vec!["accept", plan]),
        ("wb", vec!["status", plan]),
        ("wb", vec!["answer", plan]),
    ] {
        let said = if command == "wb" {
            bench.wb(&args)
        } else {
            bench.child(command, &args)
        };
        assert_eq!(said.code, 1, "{} {:?}: {}{}", command, args, said.out, said.err);
        for name in std::iter::once(plan).chain(others.iter().copied()) {
            assert!(
                said.err.contains(&shown(name)),
                "{} {:?} does not name {}: {}",
                command,
                args,
                name,
                said.err
            );
        }
        assert_eq!(
            bench.git(&["for-each-ref", "--format=%(refname) %(objectname)"]),
            before,
            "{} {:?} wrote a ref",
            command,
            args
        );
    }
}

#[test]
fn test_WB_JOB_283_two_plans_of_one_name_are_each_refused_by_start_prompt_accept_status_and_answer_naming_both() {
    let bench = bench();
    let (first, second) = two_plans_named_fixes(&bench);

    refused_for_a_word_shared(&bench, &first, &[&second]);
    refused_for_a_word_shared(&bench, &second, &[&first]);
    assert!(!bench.git_ok(&["rev-parse", "--verify", "-q", "refs/heads/plan-fixes"]));

    // The whole list reads neither: each is under Not read, and the status is 1.
    let status = bench.wb(&["status"]);
    assert_eq!(status.code, 1, "{}{}", status.out, status.err);
    for plan in [&first, &second] {
        assert!(
            status.err.contains(&format!("plan {} was not read", plan)),
            "{}",
            status.err
        );
    }
}

#[test]
fn test_WB_JOB_283_a_plan_removed_shares_its_word_no_more() {
    let bench = bench();
    let (first, second) = two_plans_named_fixes(&bench);

    ok(&bench.wb(&["plan", "remove", &first]));

    ok(&bench.start(&["planner", &second]));
    assert!(bench.git_ok(&["rev-parse", "--verify", "-q", "refs/heads/plan-fixes"]));
}

#[test]
fn test_WB_JOB_283_a_plan_named_as_the_ref_of_an_issue_is_refused_and_so_is_the_issue() {
    let bench = bench();
    bench.job("54", ONE);
    let plan = bench.h("54");
    // The ref of the issue 54 (#282), made after the plan, as by a fetch: a ref of stamps alone.
    bench.git(&["update-ref", &format!("{}54", PLANS), "main"]);

    refused_for_a_word_shared(&bench, &plan, &["54"]);
    refused_for_a_word_shared(&bench, "54", &[&plan]);
    assert!(!bench.git_ok(&["rev-parse", "--verify", "-q", "refs/heads/plan-54"]));
}

// ---- #708: wb accept pushes its tag (WB-TASK-257); no line of what is not posted (WB-BUILD-393, WB-BUILD-394) ----

/// The refs under `prefix` that `origin` holds, one to a line.
fn at_origin_under(bench: &Bench, prefix: &str) -> String {
    bench.git_in(&bench.origin.path, &["for-each-ref", "--format=%(refname)", prefix])
}

/// The plan `fixes` of one job, its planner round done, and the second after it: its file waits to be accepted. It
/// gives the plan's hash, which names it (#521).
fn written_plan(bench: &Bench) -> String {
    bench.job("fixes", ONE);
    bench.planner_round("fixes");
    next_second();
    bench.h("fixes")
}

/// Whether what was said names `tag` and `origin` on one line: the push, said as git says it.
fn says_the_push(said: &Said, tag: &str) -> bool {
    let name = tag.trim_start_matches("refs/tags/");
    format!("{}{}", said.out, said.err)
        .lines()
        .any(|line| line.contains(name) && line.ends_with(", pushed"))
}

#[test]
fn test_WB_TASK_257_accept_pushes_the_tag_of_the_plan_s_file_and_of_the_work_to_origin_and_says_it() {
    let bench = bench();
    let plan = written_plan(&bench);

    let said = bench.wb(&["accept", &plan]);

    ok(&said);
    let tag = bench.git(&[
        "for-each-ref",
        "--format=%(refname)",
        &format!("refs/tags/watchbill/accept/{}/", plan),
    ]);
    assert_eq!(tag.lines().count(), 1, "{}", tag);
    assert_eq!(at_origin_under(&bench, "refs/tags/"), tag, "{}{}", said.out, said.err);
    let tag = tag.trim();
    assert_eq!(
        bench.git_in(&bench.origin.path, &["rev-parse", tag]),
        bench.git(&["rev-parse", tag]),
        "origin's tag is not the one made"
    );
    assert!(
        !said.out.contains("wb pushes nothing") && !said.err.contains("wb pushes nothing"),
        "{}{}",
        said.out,
        said.err
    );
    assert!(says_the_push(&said, tag), "{}{}", said.out, said.err);

    // The work: its tag goes to origin too.
    ok(&bench.start(&["tester", &plan]));
    let said = bench.wb(&["accept", &plan]);

    ok(&said);
    let tag = bench.git(&[
        "for-each-ref",
        "--format=%(refname)",
        &format!("refs/tags/watchbill/finished/{}/", plan),
    ]);
    assert_eq!(tag.lines().count(), 1, "{}", tag);
    assert_eq!(
        at_origin_under(&bench, "refs/tags/watchbill/finished/"),
        tag,
        "{}{}",
        said.out,
        said.err
    );
    assert!(!said.out.contains("wb pushes nothing"), "{}", said.out);
    assert!(says_the_push(&said, tag.trim()), "{}{}", said.out, said.err);
}

#[test]
fn test_WB_TASK_257_a_push_that_fails_leaves_the_acceptance_made_says_the_command_and_ends_with_1() {
    let bench = bench();
    let plan = written_plan(&bench);
    // origin refuses every tag, and takes the rest.
    let hook = bench.origin.path.join("hooks").join("pre-receive");
    script(
        &hook,
        "while read old new ref; do case \"$ref\" in refs/tags/*) echo \"no tags here\" >&2; exit 1;; esac; done\nexit 0\n",
    );

    let said = bench.wb(&["accept", &plan]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let tag = bench.git(&[
        "for-each-ref",
        "--format=%(refname)",
        &format!("refs/tags/watchbill/accept/{}/", plan),
    ]);
    assert_eq!(
        tag.lines().count(),
        1,
        "the acceptance is not made: {}{}",
        said.out,
        said.err
    );
    let tag = tag.trim();
    assert!(
        bench.state("fixes").starts_with("state: accepted by "),
        "{}",
        bench.show("fixes")
    );
    assert_eq!(at_origin_under(&bench, "refs/tags/"), "");
    assert!(
        format!("{}{}", said.out, said.err).contains(&format!("git push origin {}", tag)),
        "{}{}",
        said.out,
        said.err
    );
}

#[test]
fn test_WB_TASK_257_with_n_nothing_is_pushed() {
    let bench = bench();
    let plan = written_plan(&bench);
    let before = bench.git_in(&bench.origin.path, &["for-each-ref"]);

    let said = bench.wb(&["accept", "-n", &plan]);

    ok(&said);
    assert_eq!(at_origin_under(&bench, "refs/tags/"), "", "{}{}", said.out, said.err);
    assert_eq!(bench.git_in(&bench.origin.path, &["for-each-ref"]), before);
}

/// The words of a line that says a copy is not posted, or names a plan of `wb plan` (#708).
const NOT_POSTED: [&str; 5] = [
    "no copy",
    "posts nothing",
    "plan of wb plan",
    "not posted to the tracker",
    "notice is posted",
];

/// The lines of what was said that hold one of `NOT_POSTED`.
fn not_posted_lines(said: &Said) -> Vec<String> {
    format!("{}{}", said.out, said.err)
        .lines()
        .filter(|line| NOT_POSTED.iter().any(|words| line.contains(words)))
        .map(str::to_string)
        .collect()
}

/// Whether one line of `text` is `<what> <short> recorded on refs/watchbill/plans/<plan> (not posted to the tracker)`,
/// after the name of the command where it is put first, `<short>` 7 hex digits or more of `commit`.
fn recorded(text: &str, what: &str, commit: &str, plan: &str) -> bool {
    let tail = format!(" recorded on {}{} (not posted to the tracker)", PLANS, plan);
    text.lines().any(|line| {
        let Some(head) = line.strip_suffix(&tail) else {
            return false;
        };
        let Some((before, short)) = head.rsplit_once(' ') else {
            return false;
        };
        (before == what || before.ends_with(&format!(": {}", what))) && short.len() >= 7 && commit.starts_with(short)
    })
}

/// The newest commit of the plan's ref whose first line starts with `first`.
fn newest_on_ref(bench: &Bench, plan: &str, first: &str) -> String {
    bench
        .git(&["log", "--format=%H %s", &format!("{}{}", PLANS, plan)])
        .lines()
        .find_map(|line| {
            let (commit, subject) = line.split_once(' ')?;
            subject.starts_with(first).then(|| commit.to_string())
        })
        .unwrap_or_else(|| panic!("no commit {} on the ref of {}", first, plan))
}

#[test]
fn test_WB_BUILD_393_start_says_nothing_by_default_of_the_stamp_not_posted() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    bench.on_branch("fixes");
    bench.planner_writes("fixes", &BARE_ISSUE.replace("{issue}", &plan));

    let said = bench.start(&["planner", &plan]);

    ok(&said);
    assert_eq!(not_posted_lines(&said), Vec::<String>::new(), "{}", said.err);
}

#[test]
fn test_WB_BUILD_393_start_v_says_the_stamp_recorded_on_the_plan_s_ref_and_not_posted_in_one_line() {
    let bench = bench();
    let plan = written_plan(&bench);
    ok(&bench.wb(&["accept", &plan]));

    let said = bench.start(&["tester", &plan, "-v"]);

    ok(&said);
    let stamp = newest_on_ref(&bench, &plan, "[stamp] tester");
    let all = format!("{}{}", said.out, said.err);
    assert!(recorded(&all, "stamp", &stamp, &plan), "{}", all);
    // One line, and no other line of what is not posted.
    assert_eq!(not_posted_lines(&said).len(), 1, "{:?}", not_posted_lines(&said));
}

/// The plan's file of the plan `plan` with one question.
fn with_a_question(plan: &str) -> String {
    BARE_ISSUE.replace("{issue}", plan).replace(
        "questions: []\n",
        &format!(
            "questions:
  - |
    {plan}.q1: Which brake does the plan mean?
    Why it matters: the tests check one brake or the other.

    1. (planner) The front brake.
    2. (planner) The rear brake.

    Suggested: 1, because the plan names the front brake first.
"
        ),
    )
}

#[test]
fn test_WB_BUILD_394_start_planner_says_nothing_by_default_of_the_questions_not_posted() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    bench.on_branch("fixes");
    bench.planner_writes("fixes", &with_a_question(&plan));

    let said = bench.start(&["planner", &plan]);

    ok(&said);
    newest_on_ref(&bench, &plan, "[questions] ");
    assert_eq!(not_posted_lines(&said), Vec::<String>::new(), "{}", said.err);
}

#[test]
fn test_WB_BUILD_394_start_planner_v_says_the_questions_recorded_and_not_posted_in_the_form_of_the_stamp() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    bench.on_branch("fixes");
    bench.planner_writes("fixes", &with_a_question(&plan));

    let said = bench.start(&["planner", &plan, "-v"]);

    ok(&said);
    let all = format!("{}{}", said.out, said.err);
    let stamp = newest_on_ref(&bench, &plan, "[stamp] planner");
    let questions = newest_on_ref(&bench, &plan, "[questions] ");
    assert!(recorded(&all, "stamp", &stamp, &plan), "{}", all);
    assert!(recorded(&all, "questions", &questions, &plan), "{}", all);
    // Only those two lines say what is not posted, in that form.
    assert_eq!(not_posted_lines(&said).len(), 2, "{:?}", not_posted_lines(&said));
}

#[test]
fn test_WB_BUILD_394_accept_of_a_plan_says_nothing_of_a_notice_not_posted() {
    let bench = bench();
    let plan = written_plan(&bench);

    let said = bench.wb(&["accept", &plan]);

    ok(&said);
    assert_eq!(
        not_posted_lines(&said),
        Vec::<String>::new(),
        "{}{}",
        said.out,
        said.err
    );
    ok(&bench.start(&["tester", &plan]));
    let said = bench.wb(&["accept", &plan]);
    ok(&said);
    assert_eq!(
        not_posted_lines(&said),
        Vec::<String>::new(),
        "{}{}",
        said.out,
        said.err
    );
}

#[test]
fn test_WB_BUILD_394_a_plan_s_ref_that_holds_no_plan_is_said_as_holding_no_plan_not_a_plan_of_wb_plan() {
    let bench = bench();
    // A ref of the plans that is not as `wb plan` writes it: the commit of `main`.
    bench.git(&["update-ref", &format!("{}fixes", PLANS), "main"]);

    // `wb plan -b <plan> <job>`, which this test ran too, is gone since #655: a text in a file is taken in its place.
    let file = bench.home.path.join("job.txt");
    fs::write(&file, format!("{}\n", ONE)).unwrap();
    for words in [
        &["plan", "-b", "fixes", "-m", TWO][..],
        &["plan", "-b", "fixes", "-F", file.to_str().unwrap()][..],
    ] {
        let said = bench.wb(words);

        assert_eq!(said.code, 1, "{:?}: {}{}", words, said.out, said.err);
        // Changed by #521 (WB-JOB-284): the ref of the name is refused as one the plan would share its word with, and
        // it is named; it is never said to be a plan of wb plan.
        assert!(
            said.err.contains(&format!("{}fixes is there", PLANS)),
            "{:?}: {}",
            words,
            said.err
        );
        assert!(!said.err.contains("plan of wb plan"), "{:?}: {}", words, said.err);
    }
}

// ---- #708, the first look (f6): the line of the push only confirms, so `-q` leaves it out ----

#[test]
fn test_WB_TASK_257_q_leaves_out_the_line_of_the_push_and_the_tag_is_pushed_all_the_same() {
    let bench = bench();
    let plan = written_plan(&bench);

    let said = bench.wb(&["accept", "-q", &plan]);

    ok(&said);
    let tag = bench.git(&[
        "for-each-ref",
        "--format=%(refname)",
        &format!("refs/tags/watchbill/accept/{}/", plan),
    ]);
    assert_eq!(tag.lines().count(), 1, "{}", tag);
    assert_eq!(at_origin_under(&bench, "refs/tags/"), tag, "{}{}", said.out, said.err);
    assert!(!says_the_push(&said, tag.trim()), "{}{}", said.out, said.err);
    assert!(
        !said.out.contains("Pushed it to origin") && !said.err.contains("Pushed it to origin"),
        "{}{}",
        said.out,
        said.err
    );
}

// ---- #708, the first look (f8): `wb start -v` says the needs_person recorded on the plan's ref ----

/// The runner's session from now on writes `text` as its needs_person, and commits nothing.
fn session_needs_person(bench: &Bench, text: &str) {
    let l = bench.log.path.display().to_string();
    fs::write(bench.log.path.join("needs_person"), text).unwrap();
    script(
        &bench.log.path.join("start.sh"),
        &format!("echo start >> {l}/calls\ncat {l}/needs_person > /run/watchbill/needs_person\nexit 0\n"),
    );
}

#[test]
fn test_WB_BUILD_394_start_v_says_the_needs_person_recorded_and_not_posted_in_the_form_of_the_stamp() {
    if !sandboxed("test_WB_BUILD_394") {
        return;
    }
    for verbose in [false, true] {
        let bench = bench();
        let plan = written_plan(&bench);
        ok(&bench.wb(&["accept", &plan]));
        session_needs_person(&bench, "The part is not there.\n");

        let said = if verbose {
            bench.start(&["tester", &plan, "-v"])
        } else {
            bench.start(&["tester", &plan])
        };

        ok(&said);
        let all = format!("{}{}", said.out, said.err);
        let person = newest_on_ref(&bench, &plan, "[needs_person] ");
        if verbose {
            let stamp = newest_on_ref(&bench, &plan, "[stamp] tester");
            assert!(recorded(&all, "stamp", &stamp, &plan), "{}", all);
            assert!(recorded(&all, "needs_person", &person, &plan), "{}", all);
            assert_eq!(not_posted_lines(&said).len(), 2, "{:?}", not_posted_lines(&said));
        } else {
            assert_eq!(not_posted_lines(&said), Vec::<String>::new(), "{}", all);
        }
    }
}

// ---- #790: every writer of a plan's ref pushes what it wrote to origin (WB-JOB-295 to WB-JOB-299) ----

/// The commit `origin` holds on the plan's ref of the hash `plan`, or none.
fn origin_tip(bench: &Bench, plan: &str) -> Option<String> {
    let run = bench.run_in(
        "git",
        &["rev-parse", "--verify", "-q", &format!("{}{}", PLANS, plan)],
        &bench.origin.path,
    );
    run.status.success().then(|| text(&run.stdout).trim().to_string())
}

/// Deletes the plan's ref of the hash `plan` in origin itself, the local ref left as it is.
fn off_origin(bench: &Bench, plan: &str) {
    let run = bench.run_in(
        "git",
        &["update-ref", "-d", &format!("{}{}", PLANS, plan)],
        &bench.origin.path,
    );
    assert!(run.status.success(), "{}", text(&run.stderr));
}

/// The commit the local plan's ref of the hash `plan` points at.
fn local_tip(bench: &Bench, plan: &str) -> String {
    bench
        .git(&["rev-parse", &format!("{}{}", PLANS, plan)])
        .trim()
        .to_string()
}

/// `origin` refuses every ref under `refs/watchbill/plans/`, and takes the rest.
fn origin_refuses_plans(bench: &Bench) {
    script(
        &bench.origin.path.join("hooks").join("pre-receive"),
        "while read old new ref; do case \"$ref\" in refs/watchbill/plans/*) echo \"no plans here\" >&2; exit 1;; esac; done\nexit 0\n",
    );
}

/// The repository with no remote at all: `origin` is gone, and `origin/main` and `origin/HEAD` are set by hand, as a
/// clone that never had a remote would hold them for `wb` to find the default branch.
fn no_remote(bench: &Bench) {
    bench.git(&["remote", "remove", "origin"]);
    bench.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    bench.git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    assert_eq!(bench.git(&["remote"]), "");
}

/// Whether what a command says before its line `Wrote ` names the push to origin, in what it writes: a line that names
/// a push and `origin`, and is not the line of 0.14.0 that says it pushes nothing.
fn says_the_push_first(said: &Said) -> bool {
    let wrote = said.out.find("Wrote ").unwrap_or(said.out.len());
    said.out[..wrote].lines().any(|line| {
        let lower = line.to_lowercase();
        lower.contains("push") && lower.contains("origin") && !lower.contains("pushes nothing")
    })
}

/// Whether what a command said, on either stream, says that it pushed to origin.
fn says_it_pushed(said: &Said) -> bool {
    format!("{}{}", said.out, said.err)
        .to_lowercase()
        .contains("pushed it to origin")
}

/// The command that pushes the plan's ref of the hash `plan` by hand.
fn push_by_hand(plan: &str) -> String {
    format!("git push origin {}{}", PLANS, plan)
}

// ---- WB-JOB-295: wb plan remove pushes the plan's ref, and a forced fetch keeps the plan removed ----

#[test]
fn test_WB_JOB_295_plan_remove_pushes_the_removal_to_origin_and_a_forced_fetch_with_prune_keeps_the_plan_removed() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    // origin holds the plan as it was before the removal, as a planner's stamp would have taken it there.
    bench.git(&["push", "-q", "origin", &format!("{0}{1}:{0}{1}", PLANS, plan)]);
    let before = local_tip(&bench, &plan);

    let said = bench.wb(&["plan", "remove", &plan]);

    ok(&said);
    let removal = local_tip(&bench, &plan);
    assert_ne!(removal, before);
    assert_eq!(bench.message(&removal), format!("plan remove {}\n", plan));
    assert_eq!(
        origin_tip(&bench, &plan),
        Some(removal.clone()),
        "{}{}",
        said.out,
        said.err
    );
    // It says the push in what it writes, before it writes, and then that it pushed.
    assert!(says_the_push_first(&said), "{}", said.out);
    assert!(says_it_pushed(&said), "{}{}", said.out, said.err);

    // The fetch line of `wb init`, forced, with --prune: the plan stays removed.
    assert!(fetch_lines(&bench).iter().any(|line| line == FETCH));
    bench.git(&["fetch", "-q", "--prune", "origin"]);

    assert_eq!(local_tip(&bench, &plan), removal);
    let list = bench.wb(&["plan", "list"]);
    assert!(
        !list.out.contains("fixes") && !list.out.contains(&plan[..12]),
        "{}",
        list.out
    );
    let status = bench.wb(&["status"]);
    assert!(!status.out.contains(&plan[..12]), "{}", status.out);
}

#[test]
fn test_WB_JOB_295_plan_remove_of_a_plan_origin_does_not_hold_pushes_it_with_the_removal() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    // A plan of `wb plan -b` before #790, which was never pushed: it is taken off origin again, in origin itself, as a
    // push that deletes it would delete the local ref too, by the fetch line of `wb init`.
    off_origin(&bench, &plan);
    assert_eq!(origin_tip(&bench, &plan), None);
    assert!(is_hash(&local_tip(&bench, &plan)));

    let said = bench.wb(&["plan", "remove", &plan]);

    ok(&said);
    let removal = local_tip(&bench, &plan);
    assert_eq!(origin_tip(&bench, &plan), Some(removal), "{}{}", said.out, said.err);
    bench.git(&["fetch", "-q", "--prune", "origin"]);
    let list = bench.wb(&["plan", "list"]);
    assert!(!list.out.contains("fixes"), "{}", list.out);
}

// ---- WB-JOB-296: a push of wb plan remove that fails says so, names the push, keeps the removal and ends with 1 ----

#[test]
fn test_WB_JOB_296_plan_remove_whose_push_origin_refuses_names_the_push_keeps_the_removal_and_ends_with_1() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    let before = local_tip(&bench, &plan);
    // Since #790 the intake took the plan to origin: it is taken off again, so that origin holds no plan to keep.
    off_origin(&bench, &plan);
    origin_refuses_plans(&bench);

    let said = bench.wb(&["plan", "remove", &plan]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains(&push_by_hand(&plan)), "{}", said.err);
    // The removal is kept here.
    let removal = local_tip(&bench, &plan);
    assert_ne!(removal, before);
    assert_eq!(bench.message(&removal), format!("plan remove {}\n", plan));
    assert_eq!(origin_tip(&bench, &plan), None);
    let list = bench.wb(&["plan", "list"]);
    assert!(!list.out.contains("fixes"), "{}", list.out);
}

/// Moves origin's ref of the plan of the hash `plan` to a commit after the local one that this repository does not hold,
/// as another machine's write would, and puts the local ref back where it was. The commit origin holds.
fn origin_moved_ahead(bench: &Bench, plan: &str) -> String {
    let before = local_tip(bench, plan);
    let tree = bench.git(&["rev-parse", &format!("{}^{{tree}}", before)]);
    let ahead = bench
        .git(&[
            "commit-tree",
            tree.trim(),
            "-p",
            &before,
            "-m",
            "A commit of another machine",
        ])
        .trim()
        .to_string();
    bench.git(&["push", "-q", "origin", &format!("{}:{}{}", ahead, PLANS, plan)]);
    // The push moves the local ref too, by the fetch line of `wb init`: it is put back, as this repository never held it.
    bench.git(&["update-ref", &format!("{}{}", PLANS, plan), &before]);
    assert_eq!(local_tip(bench, plan), before);
    ahead
}

/// Whether a command refused where origin's ref of the plan of the hash `plan` moved ahead, as it should since the
/// review of #790: it says that origin holds a commit this does not, names `git fetch origin` and the same command
/// again, says nothing is written, and names no push, which origin would refuse again.
fn says_origin_moved_ahead(said: &Said, plan: &str) -> bool {
    let all = format!("{}{}", said.out, said.err);
    said.err.contains("origin holds a commit on")
        && said.err.contains("git fetch origin")
        && said.err.contains("the same command again")
        && said.err.contains("not written")
        && !all.contains(&push_by_hand(plan))
        && !all.contains("Wrote ")
}

// Changed in the answer to the review of #790 (f1): where origin moved ahead, nothing is written here.
#[test]
fn test_WB_JOB_296_plan_remove_where_origin_s_ref_moved_ahead_writes_nothing_says_to_fetch_and_ends_with_1() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    let before = local_tip(&bench, &plan);
    let ahead = origin_moved_ahead(&bench, &plan);

    let said = bench.wb(&["plan", "remove", &plan]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    // Pushed with no force: origin keeps its commit.
    assert_eq!(origin_tip(&bench, &plan), Some(ahead));
    // Nothing is written here: a fetch would undo it.
    assert_eq!(local_tip(&bench, &plan), before);
    assert!(says_origin_moved_ahead(&said, &plan), "{}{}", said.out, said.err);
    let list = bench.wb(&["plan", "list"]);
    assert!(list.out.contains("fixes"), "{}", list.out);
}

#[test]
fn test_WB_JOB_296_plan_remove_with_no_remote_keeps_the_removal_names_the_push_and_ends_with_0() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    no_remote(&bench);

    let said = bench.wb(&["plan", "remove", &plan]);

    ok(&said);
    let removal = local_tip(&bench, &plan);
    assert_eq!(bench.message(&removal), format!("plan remove {}\n", plan));
    assert!(
        format!("{}{}", said.out, said.err).contains(&push_by_hand(&plan)),
        "{}{}",
        said.out,
        said.err
    );
}

// ---- WB-JOB-297: wb plan -b pushes the plan's ref, and a forced fetch keeps the plan and its intake ----

#[test]
fn test_WB_JOB_297_plan_b_of_a_new_plan_pushes_it_to_origin_and_says_the_push_in_what_it_writes() {
    let bench = bench();

    let said = bench.take("fixes", &["-m", ONE, "-v"]);

    ok(&said);
    let plan = bench.h("fixes");
    let tip = local_tip(&bench, &plan);
    assert_eq!(origin_tip(&bench, &plan), Some(tip.clone()), "{}{}", said.out, said.err);
    assert!(says_the_push_first(&said), "{}", said.out);
    assert!(says_it_pushed(&said), "{}{}", said.out, said.err);
    assert!(!said.out.contains("pushes nothing"), "{}", said.out);

    bench.git(&["fetch", "-q", "--prune", "origin"]);

    assert_eq!(local_tip(&bench, &plan), tip);
    assert_eq!(bench.jobs_of("fixes").len(), 1);
}

#[test]
fn test_WB_JOB_297_plan_b_into_a_plan_origin_holds_pushes_the_intake_and_a_forced_fetch_with_prune_keeps_it() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    bench.git(&["push", "-q", "origin", &format!("{0}{1}:{0}{1}", PLANS, plan)]);
    let before = local_tip(&bench, &plan);

    let said = bench.take("fixes", &["-m", TWO, "-v"]);

    ok(&said);
    let tip = local_tip(&bench, &plan);
    assert_ne!(tip, before);
    assert_eq!(origin_tip(&bench, &plan), Some(tip.clone()), "{}{}", said.out, said.err);
    assert!(says_the_push_first(&said), "{}", said.out);
    assert!(says_it_pushed(&said), "{}{}", said.out, said.err);

    bench.git(&["fetch", "-q", "--prune", "origin"]);

    assert_eq!(local_tip(&bench, &plan), tip);
    assert_eq!(bench.jobs_of("fixes").len(), 2);
}

// ---- WB-JOB-298: a push of wb plan -b that fails says so, names the push, keeps the intake and ends with 1 ----

#[test]
fn test_WB_JOB_298_plan_b_whose_push_origin_refuses_names_the_push_keeps_the_intake_and_ends_with_1() {
    let bench = bench();
    origin_refuses_plans(&bench);

    let said = bench.take("fixes", &["-m", ONE]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let plan = bench.h("fixes");
    assert!(is_hash(&plan), "no plan is kept: {}{}", said.out, said.err);
    assert_eq!(bench.jobs_of("fixes").len(), 1);
    assert_eq!(origin_tip(&bench, &plan), None);
    assert!(said.err.contains(&push_by_hand(&plan)), "{}", said.err);

    // An intake into a plan that is there: the same.
    let before = local_tip(&bench, &plan);
    let said = bench.take("fixes", &["-m", TWO]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert_ne!(local_tip(&bench, &plan), before);
    assert_eq!(bench.jobs_of("fixes").len(), 2);
    assert!(said.err.contains(&push_by_hand(&plan)), "{}", said.err);
}

#[test]
fn test_WB_JOB_298_plan_b_into_a_plan_whose_ref_origin_moved_ahead_takes_nothing_in_says_to_fetch_and_ends_with_1() {
    let bench = bench();
    bench.job("fixes", ONE);
    let plan = bench.h("fixes");
    let before = local_tip(&bench, &plan);
    let ahead = origin_moved_ahead(&bench, &plan);

    let said = bench.take("fixes", &["-m", TWO]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert_eq!(origin_tip(&bench, &plan), Some(ahead));
    // No intake here: the plan holds its one job.
    assert_eq!(local_tip(&bench, &plan), before);
    assert_eq!(bench.jobs_of("fixes").len(), 1);
    assert!(says_origin_moved_ahead(&said, &plan), "{}{}", said.out, said.err);
}

#[test]
fn test_WB_JOB_298_plan_b_with_no_remote_keeps_the_intake_names_the_push_and_ends_with_0() {
    let bench = bench();
    no_remote(&bench);

    let said = bench.take("fixes", &["-m", ONE]);

    ok(&said);
    let plan = bench.h("fixes");
    assert!(is_hash(&plan), "no plan is kept: {}{}", said.out, said.err);
    assert!(
        format!("{}{}", said.out, said.err).contains(&push_by_hand(&plan)),
        "{}{}",
        said.out,
        said.err
    );
}

// ---- WB-JOB-299: every other writer of a ref of wb pushes what it wrote ----
//
// Held by tests already, and not repeated here: the stamps of `wb start` and the end of its session
// (test_WB_BUILD_45_a_start_pushes_its_stamp_to_origin_before_the_session in tests/stamped.rs,
// test_WB_BUILD_174_start_planner_gives_the_planner_every_job_and_its_push_takes_the_plan_to_origin); the planner's
// `[file]` commit (test_WB_TASK_81_the_push_of_the_plan_s_ref_carries_the_stamp_and_the_file_s_commit_and_nothing_is_said_to_push);
// `wb answer` (test_WB_ANSWER_22_the_commit_is_pushed_to_origin_with_no_force in tests/thread.rs); the questions
// (test_WB_ANSWER_21_the_planner_s_questions_are_a_commit_on_the_job_s_ref_after_its_stamp_signed_and_pushed in
// tests/view.rs); the needs_person (test_WB_ANSWER_244_a_needs_person_is_a_signed_commit_on_the_job_s_ref_after_the_stamp_and_pushed);
// the fixer's answers (test_WB_PUSH_192_the_fix_s_answers_are_a_signed_commit_on_the_plan_s_ref_and_their_copy_is_held_back_where_its_commits_came_back);
// the end of a round cut off, written by the take-back
// (test_WB_BUILD_426_a_take_back_of_a_round_cut_off_here_whose_view_holds_nothing_writes_the_end_interrupted_and_pushes_it);
// the signed tags of `wb accept` and of the final acceptance
// (test_WB_TASK_257_accept_pushes_the_tag_of_the_plan_s_file_and_of_the_work_to_origin_and_says_it).

#[test]
fn test_WB_JOB_299_plan_edit_pushes_its_commit_to_origin() {
    if !sandboxed("test_WB_JOB_299") {
        return;
    }
    let bench = bench();
    ok(&bench.round_one("fn brake()"));
    let plan = bench.h("fixes");
    let before = local_tip(&bench, &plan);
    bench.editor("sed -i 's/^  fn brake()$/  fn brake(void)/' \"$1\"\n");

    let said = bench.wb(&["plan", "edit", &plan]);

    ok(&said);
    let tip = local_tip(&bench, &plan);
    assert_ne!(tip, before);
    assert_eq!(origin_tip(&bench, &plan), Some(tip), "{}{}", said.out, said.err);
}

#[test]
fn test_WB_JOB_299_the_finished_commit_of_wb_accept_is_pushed_to_origin() {
    let bench = bench();
    let plan = written_plan(&bench);
    ok(&bench.wb(&["accept", &plan]));
    ok(&bench.start(&["tester", &plan]));

    let said = bench.wb(&["accept", &plan]);

    ok(&said);
    assert!(bench.finished_on_ref("fixes"), "{}{}", said.out, said.err);
    let tip = local_tip(&bench, &plan);
    assert_eq!(origin_tip(&bench, &plan), Some(tip), "{}{}", said.out, said.err);
}

// ---- #733: one line for each write, and the rest with -v (WB-CMD-404 to WB-CMD-420) ----

/// What runs on the stand-in of the bench, where the stamp's model is `model`: a fact of WB-CMD-406.
fn model_line(role: &str, model: &str) -> String {
    format!(
        "wb start {}: the stamp's model is {}, and the runner 'stand-in' runs a stand-in\n",
        role, model
    )
}

impl Bench {
    /// The first 12 hex digits of the newest commit on the ref of `plan` whose first line starts with `first`.
    fn newest(&self, plan: &str, first: &str) -> String {
        let full = format!("{}{}", PLANS, self.h(plan));
        let all = self.git(&["log", "--first-parent", "--format=%H %s", &full]);
        all.lines()
            .filter_map(|line| line.split_once(' '))
            .find(|(_, subject)| subject.starts_with(first))
            .map(|(hash, _)| hash[..12].to_string())
            .unwrap_or_else(|| panic!("no {} in: {}", first, all))
    }

    /// The tag of `kind` (`accept` or `finished`) of the plan, with no `refs/tags/`.
    fn tag_of(&self, kind: &str, plan: &str) -> String {
        let tags = self.git(&[
            "for-each-ref",
            "--format=%(refname:lstrip=2)",
            &format!("refs/tags/watchbill/{}/{}/", kind, self.h(plan)),
        ]);
        assert_eq!(tags.lines().count(), 1, "{}", tags);
        tags.trim().to_string()
    }

    /// A planner round of `plan` whose session writes a plan's file with one question, which is then open.
    fn asked(&self, plan: &str) {
        self.on_branch(plan);
        self.planner_writes(plan, &with_a_question(&self.h(plan)));
        ok(&self.start(&["planner", plan]));
    }

    /// A pre-receive hook at origin that refuses every push that names `word`.
    fn origin_refuses(&self, word: &str) {
        let hook = self.origin.path.join("hooks").join("pre-receive");
        fs::create_dir_all(hook.parent().unwrap()).unwrap();
        script(
            &hook,
            &format!(
                "if grep -q '{}'; then echo 'the disk is full' >&2; exit 1; fi\nexit 0\n",
                word
            ),
        );
    }

    /// The repository pinned to `version` and to a revision of its own, committed: the revision's hash.
    fn pinned_to(&self, version: &str) -> String {
        let base = self.repo.path.join(".watchbill");
        let role = base.join("revision/roles/coder.md");
        fs::write(&role, format!("{}\nA line of another revision.\n", read(&role))).unwrap();
        let manifest = watchbill::manifest::manifest(&base).unwrap();
        fs::write(base.join("revision.sha256"), &manifest).unwrap();
        let hash = watchbill::manifest::hash_of(&manifest);
        let yml: String = read(&config(&self.repo.path))
            .lines()
            .map(|line| {
                if line.starts_with("watchbill: ") {
                    format!("watchbill: {}\n", version)
                } else if line.starts_with("revision: ") {
                    format!("revision: '{}'\n", hash)
                } else {
                    format!("{}\n", line)
                }
            })
            .collect();
        fs::write(config(&self.repo.path), yml).unwrap();
        self.git(&["add", "--", ".watchbill"]);
        self.git(&["commit", "-q", "-m", "Another revision"]);
        hash.to_string()
    }
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

#[test]
fn test_WB_CMD_404_a_planner_round_says_one_line_before_the_session_and_one_line_after_it_and_the_hint() {
    if !sandboxed("test_WB_CMD_404") {
        return;
    }
    let bench = bench();

    let said = bench.round_one("fn brake()");

    ok(&said);
    assert_eq!(said.out, "");
    let plan = bench.h("fixes");
    let hint = said.err.lines().last().unwrap_or_default().to_string();
    assert!(hint.starts_with("  (use \"wb accept "), "{}", said.err);
    assert_eq!(
        said.err,
        format!(
            "wb start planner: round 1 of fixes, stand-in (claude-opus-5-5), in a view\n{}\
             wb start planner: wrote the plan's file {} and the end {} on {}{}, and pushed them\n{}\n",
            model_line("planner", "claude-opus-5-5"),
            bench.newest("fixes", "[file] "),
            bench.newest("fixes", "[end] "),
            PLANS,
            plan,
            hint
        )
    );
}

/// The last line a command said on standard error: the hint of the next step.
fn last_line(said: &Said) -> &str {
    said.err.lines().last().unwrap_or_default()
}

#[test]
fn test_WB_CMD_421_the_hint_after_a_planner_round_names_the_plan_by_its_name() {
    if !sandboxed("test_WB_CMD_421") {
        return;
    }
    let bench = bench();

    let said = bench.round_one("fn brake()");

    ok(&said);
    assert_eq!(
        last_line(&said),
        "  (use \"wb accept fixes\" to accept the plan)",
        "{}",
        said.err
    );

    let plan = bench.h("fixes");
    bench.planner_writes(&plan, &with_a_question(&plan));
    let said = bench.start(&["planner", "fixes"]);

    ok(&said);
    assert_eq!(
        last_line(&said),
        "  (use \"wb answer fixes\" to answer them, then \"wb start planner fixes\" to plan again)",
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_421_the_hint_names_a_plan_by_its_short_hash_where_a_removed_plan_holds_its_name() {
    if !sandboxed("test_WB_CMD_421") {
        return;
    }
    let bench = bench();
    let (first, second) = two_plans_named_fixes(&bench);
    ok(&bench.wb(&["plan", "remove", &first]));
    bench.planner_writes(&second, &plan_text(&second, "fn brake()"));

    let said = bench.start(&["planner", &second]);

    ok(&said);
    assert_eq!(
        last_line(&said),
        format!("  (use \"wb accept {}\" to accept the plan)", &second[..12]),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_421_the_hint_after_a_planner_round_names_a_plan_with_no_name_by_its_short_hash() {
    if !sandboxed("test_WB_CMD_421") {
        return;
    }
    let bench = bench();
    let plan = bench.unnamed(ONE);
    let short = &plan[..12];
    bench.planner_writes(&plan, &with_a_question(&plan));

    let said = bench.start(&["planner", &plan]);

    ok(&said);
    assert_eq!(
        last_line(&said),
        format!(
            "  (use \"wb answer {}\" to answer them, then \"wb start planner {}\" to plan again)",
            short, short
        ),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_404_a_plan_with_no_name_is_said_by_its_first_12_hex_digits() {
    if !sandboxed("test_WB_CMD_404") {
        return;
    }
    let bench = bench();
    let plan = bench.unnamed(ONE);
    bench.session_commits_nothing();

    let said = bench.start(&["planner", &plan]);

    ok(&said);
    assert_eq!(
        said.err.lines().next(),
        Some(
            format!(
                "wb start planner: round 1 of {}, stand-in (claude-opus-5-5), in a view",
                &plan[..12]
            )
            .as_str()
        ),
        "{}",
        said.err
    );
}

/// What `wb start` says only with `-v` (WB-CMD-405), each a part of a line of 0.14.0.
const ONLY_WITH_V: [&str; 5] = [
    "will write the lines of this start in ",
    "the view holds the whole tree of ",
    "the session reaches no network: the runner 'stand-in' has no reach",
    "will write the stamp as a commit on ",
    "will write the end of the session as a commit on ",
];

#[test]
fn test_WB_CMD_405_what_wb_start_says_of_its_work_is_said_only_with_v() {
    if !sandboxed("test_WB_CMD_405") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    bench.on_branch("fixes");
    bench.session_commits_nothing();

    let plain = bench.start(&["planner", "fixes"]);
    let verbose = bench.start(&["planner", "fixes", "-v"]);

    ok(&plain);
    ok(&verbose);
    for part in ONLY_WITH_V {
        assert!(!plain.err.contains(part), "{}: {}", part, plain.err);
        assert!(verbose.err.contains(part), "{}: {}", part, verbose.err);
    }
}

#[test]
fn test_WB_CMD_405_a_refused_start_says_the_refusal_alone_and_with_v_where_its_lines_are() {
    let bench = bench();
    bench.job("fixes", ONE);

    // Refused at the runner, which the organisation's file does not name.
    let plain = bench.start(&["planner", "fixes", "--runner", "nobody"]);
    let verbose = bench.start(&["planner", "fixes", "--runner", "nobody", "-v"]);

    assert_eq!((plain.code, verbose.code), (1, 1), "{}{}", plain.err, verbose.err);
    assert!(plain.err.contains("nobody"), "{}", plain.err);
    let line = "the lines of this refused start are in ";
    assert!(!plain.err.contains(line), "{}", plain.err);
    assert!(verbose.err.contains(line), "{}", verbose.err);
}

#[test]
fn test_WB_CMD_405_the_branch_a_planner_round_makes_is_said_in_one_line() {
    if !sandboxed("test_WB_CMD_405") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    bench.session_commits_nothing();

    let said = bench.start(&["planner", "fixes"]);

    ok(&said);
    let at = bench.git(&["rev-parse", "plan-fixes"]);
    let lines: Vec<&str> = said.err.lines().filter(|line| line.contains("plan-fixes")).collect();
    assert_eq!(
        lines,
        [format!("wb start planner: made the branch plan-fixes at {}", &at[..12])],
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_406_with_no_remote_the_start_says_so_once_in_one_sentence_that_names_no_document() {
    if !sandboxed("test_WB_CMD_406") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    bench.on_branch("fixes");
    bench.session_commits_nothing();
    bench.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    no_remote(&bench);

    let said = bench.start(&["planner", "fixes"]);

    ok(&said);
    let of_remote: Vec<&str> = said.err.lines().filter(|line| line.contains("no remote")).collect();
    assert_eq!(
        of_remote,
        ["wb start planner: there is no remote origin, so the round is on this machine alone, and no start elsewhere is locked out"],
        "{}",
        said.err
    );
    assert!(!said.err.contains("/usr/share/doc"), "{}", said.err);
    assert!(!said.err.contains("pushed"), "{}", said.err);
    assert!(
        said.err.contains(&format!(
            "wb start planner: wrote the end {} on {}{}\n",
            bench.newest("fixes", "[end] "),
            PLANS,
            bench.h("fixes")
        )),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_406_a_start_after_another_command_with_no_remote_says_nothing_of_that_command_s_write() {
    if !sandboxed("test_WB_CMD_406") {
        return;
    }
    let bench = bench();
    worked(&bench);
    bench.job("doors", TWO);
    bench.on_branch("doors");
    bench.session_commits_nothing();
    let url = bench.git(&["remote", "get-url", "origin"]);
    no_remote(&bench);

    let said = bench.child("accept, then start", &[url.trim(), "planner", "doors"]);

    ok(&said);
    assert!(said.err.contains("round 1 of doors, "), "{}", said.err);
    assert!(!said.err.contains("no remote"), "{}", said.err);
}

/// A session of `bench` that asks the proxy for one host it does not reach, and ends with 0.
fn session_asks_for_a_host(bench: &Bench) {
    let reach = read(&bench.org).replace("reach: []", "reach: ['127.0.0.1:9']");
    assert!(reach.contains("reach: ['127.0.0.1:9']"), "{}", reach);
    fs::write(&bench.org, reach).unwrap();
    script(
        &bench.log.path.join("start.sh"),
        "bash -c \"exec 3<>/dev/tcp/127.0.0.1/3128 && printf 'CONNECT example.org:443 HTTP/1.1\\\\r\\\\n\\\\r\\\\n' >&3 && read -r -t 15 status <&3\"\nexit 0\n",
    );
}

#[test]
fn test_WB_CMD_407_the_line_gives_wb_log_a_word_it_takes_where_a_removed_plan_holds_the_name_too() {
    if !sandboxed("test_WB_CMD_407") {
        return;
    }
    let bench = bench();
    let (first, second) = two_plans_named_fixes(&bench);
    ok(&bench.wb(&["plan", "remove", &first]));
    session_asks_for_a_host(&bench);

    let said = bench.start(&["planner", &second]);

    ok(&said);
    let line = said
        .err
        .lines()
        .find(|line| line.contains("the proxy refused"))
        .unwrap_or_else(|| panic!("{}", said.err));
    assert_eq!(
        line,
        format!(
            "wb start planner: the proxy refused 1 connection; see wb log {}",
            &second[..12]
        )
    );
    // The command printed is one wb takes, and it names the host.
    let word = line.rsplit(' ').next().unwrap();
    let log = bench.wb(&["log", word]);
    ok(&log);
    assert!(log.out.contains("      example.org:443\n"), "{}", log.out);
}

#[test]
fn test_WB_CMD_406_a_model_other_than_the_stamp_s_is_one_sentence_by_default() {
    if !sandboxed("test_WB_CMD_406") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    bench.on_branch("fixes");
    bench.session_commits_nothing();

    let said = bench.start(&["planner", "fixes"]);

    ok(&said);
    assert!(
        said.err.contains(&model_line("planner", "claude-opus-5-5")),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_409_a_round_that_writes_its_end_alone_names_it_and_the_plan_s_ref() {
    if !sandboxed("test_WB_CMD_409") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    bench.on_branch("fixes");
    bench.session_commits_nothing();

    let said = bench.start(&["planner", "fixes"]);

    ok(&said);
    let wrote: Vec<&str> = said.err.lines().filter(|line| line.contains(": wrote ")).collect();
    assert_eq!(
        wrote,
        [format!(
            "wb start planner: wrote the end {} on {}{}, and pushed it",
            bench.newest("fixes", "[end] "),
            PLANS,
            bench.h("fixes")
        )],
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_409_where_the_push_after_the_session_fails_no_line_says_it_was_pushed() {
    if !sandboxed("test_WB_CMD_409") {
        return;
    }
    let bench = bench();
    bench.job("fixes", ONE);
    bench.on_branch("fixes");
    // The session itself has origin refuse every push after it: the stamp went before, the end comes after.
    let flag = bench.log.path.join("refuse");
    let hook = bench.origin.path.join("hooks").join("pre-receive");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    script(
        &hook,
        &format!(
            "if [ -e {} ]; then echo 'the disk is full' >&2; exit 1; fi\nexit 0\n",
            flag.display()
        ),
    );
    script(
        &bench.log.path.join("start.sh"),
        &format!("touch {}\nexit 0\n", flag.display()),
    );

    let said = bench.start(&["planner", "fixes"]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.err
            .lines()
            .next()
            .is_some_and(|line| line.starts_with("wb start planner: round 1 of fixes, ")),
        "{}",
        said.err
    );
    assert!(
        said.err.contains("the end of the session is not recorded"),
        "{}",
        said.err
    );
    assert!(
        !said.err.contains("pushed it") && !said.err.contains("pushed them"),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_410_accept_of_the_plan_s_file_says_one_line_with_its_tag() {
    let bench = bench();
    written_plan(&bench);

    let said = bench.wb(&["accept", "fixes"]);

    ok(&said);
    assert_eq!(
        (said.out.as_str(), said.err.as_str()),
        (
            format!(
                "wb accept: accepted fixes: tag {}, pushed\n",
                bench.tag_of("accept", "fixes")
            )
            .as_str(),
            "wb accept: nothing checks that these lists build: add needs to watchbill.yml\n"
        )
    );
}

#[test]
fn test_WB_CMD_410_accept_with_no_remote_says_the_command_that_pushes_the_tag() {
    let bench = bench();
    written_plan(&bench);
    no_remote(&bench);

    let said = bench.wb(&["accept", "fixes"]);

    ok(&said);
    let tag = bench.tag_of("accept", "fixes");
    assert_eq!(
        (said.out.as_str(), said.err.as_str()),
        (
            format!(
                "wb accept: accepted fixes: tag {0}, not pushed: there is no remote\n  (use \"git push origin refs/tags/{0}\" once origin is set up)\n",
                tag
            )
            .as_str(),
            "wb accept: nothing checks that these lists build: add needs to watchbill.yml\n"
        )
    );
}

#[test]
fn test_WB_CMD_410_accept_whose_push_fails_says_the_tag_is_not_pushed_and_the_command_that_pushes_it() {
    let bench = bench();
    written_plan(&bench);
    bench.origin_refuses("refs/tags/");

    let said = bench.wb(&["accept", "fixes"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let tag = bench.tag_of("accept", "fixes");
    assert_eq!(
        said.out,
        format!("wb accept: accepted fixes: tag {}, not pushed\n", tag)
    );
    assert!(
        said.err.starts_with("wb accept: limit: ") && said.err.contains(&format!("git push origin refs/tags/{}", tag)),
        "{}",
        said.err
    );
}

/// The plan `fixes`, accepted, and a round of its tester, whose work waits for a person.
fn worked(bench: &Bench) {
    let plan = written_plan(bench);
    ok(&bench.wb(&["accept", &plan]));
    ok(&bench.start(&["tester", &plan]));
}

#[test]
fn test_WB_CMD_411_accept_of_the_work_says_one_line_with_the_head_and_the_roles_not_run() {
    let bench = bench();
    worked(&bench);
    let head = bench.git(&["rev-parse", "plan-fixes"]);

    let said = bench.wb(&["accept", "fixes"]);

    ok(&said);
    assert_eq!(
        (said.out.as_str(), said.err.as_str()),
        (
            format!(
                "wb accept: accepted the work {} of fixes (not run: coder, reviewer, fixer): tag {}, pushed\n",
                &head[..12],
                bench.tag_of("finished", "fixes")
            )
            .as_str(),
            ""
        )
    );
    assert!(bench.finished_on_ref("fixes"));
}

#[test]
fn test_WB_CMD_411_accept_of_the_work_with_no_remote_says_that_its_record_is_local_too_and_pushes_both() {
    let bench = bench();
    worked(&bench);
    let url = bench.git(&["remote", "get-url", "origin"]);
    no_remote(&bench);
    let head = bench.git(&["rev-parse", "plan-fixes"]);

    let said = bench.wb(&["accept", "fixes"]);

    ok(&said);
    let (full, tag) = (
        format!("{}{}", PLANS, bench.h("fixes")),
        bench.tag_of("finished", "fixes"),
    );
    let push = format!("git push origin {} refs/tags/{}", full, tag);
    assert_eq!(
        (said.out, said.err),
        (
            format!(
                "wb accept: accepted the work {} of fixes (not run: coder, reviewer, fixer): tag {} and the acceptance on {}, not pushed: there is no remote\n  (use \"{}\" once origin is set up)\n",
                &head[..12],
                tag,
                full,
                push
            ),
            String::new()
        )
    );
    // The command printed takes the record and the tag to origin.
    bench.git(&["remote", "add", "origin", url.trim()]);
    bench.git(&push.split(' ').skip(1).collect::<Vec<_>>());
    let at_origin = bench.git(&["ls-remote", "origin"]);
    assert!(
        at_origin.contains(&format!("{}\t{}\n", bench.tip("fixes"), full)),
        "{}",
        at_origin
    );
    assert!(at_origin.contains(&format!("refs/tags/{}\n", tag)), "{}", at_origin);
}

#[test]
fn test_WB_CMD_412_accept_v_says_the_tag_s_message_and_that_the_lists_were_not_checked() {
    let bench = bench();
    let plan = written_plan(&bench);
    let held = bench.git(&["for-each-ref", "--format=%(objectname)", PLANS]);

    let said = bench.wb(&["accept", "-v", "fixes"]);

    ok(&said);
    for part in [
        format!("wb accept: accepting the plan's file of {}.\n", &plan[..12]),
        format!(
            "will make the signed tag refs/tags/{} on the commit {}, with the message:\n",
            bench.tag_of("accept", "fixes"),
            held.trim()
        ),
        "\nsha256: ".to_string(),
        "\nby: Ada Lovelace <ada@example.org>\n".to_string(),
    ] {
        assert!(said.out.contains(&part), "{}: {}", part, said.out);
    }
    // The line on the lists is on standard error, with -v too (WB-TASK-383).
    assert!(said.err.contains("wb accept: nothing checks that these lists build: add needs to watchbill.yml"), "{}", said.err);
    // The same plan with no -v says none of it.
    let other = self::bench();
    written_plan(&other);
    let said = other.wb(&["accept", "fixes"]);
    ok(&said);
    assert_eq!(said.out.lines().count(), 1, "{}", said.out);
}

#[test]
fn test_WB_CMD_412_accept_n_of_the_work_says_what_it_would_write_and_writes_nothing() {
    let bench = bench();
    worked(&bench);
    let refs = bench.git(&["for-each-ref"]);

    let said = bench.wb(&["accept", "-n", "fixes"]);

    ok(&said);
    assert!(said.out.contains("would write the acceptance on "), "{}", said.out);
    assert!(said.out.contains("\nnot run: coder, reviewer, fixer\n"), "{}", said.out);
    assert_eq!(bench.git(&["for-each-ref"]), refs);
}

/// `wb accept` refused: one line on standard error that starts with `limit:`, and nothing on standard output.
fn refused_alone(bench: &Bench) -> String {
    let said = bench.wb(&["accept", "fixes"]);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert_eq!(said.out, "", "{}", said.err);
    assert!(said.err.starts_with("wb accept: limit: "), "{}", said.err);
    assert_eq!(said.err.lines().count(), 1, "{}", said.err);
    said.err
}

#[test]
fn test_WB_CMD_413_a_refused_accept_says_the_refusal_alone() {
    let bench = bench();
    bench.job("fixes", ONE);
    bench.asked("fixes");

    let err = refused_alone(&bench);

    assert!(err.contains("1 question open"), "{}", err);
    assert!(err.contains("\"wb answer fixes\""), "{}", err);
}

/// `wb accept <words>` refused: nothing on standard output, and standard error starts with its refusal, which holds
/// `part`. A refusal that lists what it is of has a line for each after it, and no other line of `wb accept`.
fn refused_first(bench: &Bench, words: &[&str], part: &str) {
    for flag in [None, Some("-n")] {
        let mut args = vec!["accept"];
        args.extend(words);
        args.extend(flag);
        let said = bench.wb(&args);
        assert_eq!(said.code, 1, "{:?}: {}{}", args, said.out, said.err);
        assert_eq!(said.out, "", "{:?}: {}", args, said.err);
        assert!(said.err.starts_with("wb accept: limit: "), "{:?}: {}", args, said.err);
        assert!(said.err.contains(part), "{:?}: {}: {}", args, part, said.err);
        assert_eq!(said.err.matches("wb accept: ").count(), 1, "{:?}: {}", args, said.err);
    }
}

/// `watchbill.yml` with `line` after it, committed.
fn with_setting(bench: &Bench, line: &str) {
    let path = config(&bench.repo.path);
    fs::write(&path, format!("{}{}\n", read(&path), line)).unwrap();
    bench.git(&["commit", "-q", "-a", "-m", "A setting"]);
}

/// The plan `fixes` whose plan's file changes `src/brake.c`, written and waiting to be accepted.
fn written_with_a_change(bench: &Bench) {
    bench.job("fixes", ONE);
    bench.on_branch("fixes");
    let text = BARE_ISSUE.replace("{issue}", &bench.h("fixes"));
    bench.planner_writes("fixes", &text.replace("changes: []", "changes: ['src/brake.c']"));
    ok(&bench.start(&["planner", "fixes"]));
}

#[test]
fn test_WB_CMD_413_each_other_reason_wb_accept_refuses_stands_alone_too() {
    // No such plan; a plan accepted with no work; a plan removed.
    let bench = bench();
    refused_first(&bench, &["nosuch"], "nosuch");
    written_plan(&bench);
    ok(&bench.wb(&["accept", "fixes"]));
    refused_first(
        &bench,
        &["fixes"],
        "No tester, coder or fixer has committed work on it yet.",
    );

    // The plan's file is stale: a job came after the planner's round.
    let stale = self::bench();
    written_plan(&stale);
    next_second();
    stale.job("fixes", TWO);
    refused_first(&stale, &["fixes"], "the plan fixes is stale");

    // `watchbill.yml` is not as HEAD has it.
    let changed = self::bench();
    written_plan(&changed);
    let path = config(&changed.repo.path);
    fs::write(&path, format!("{}# by hand\nclassed: ['secret']\n", read(&path))).unwrap();
    refused_first(&changed, &["fixes"], "Nothing read, nothing written.");

    // A path of `changes` is a file of the build.
    let build = self::bench();
    written_with_a_change(&build);
    with_setting(&build, "build_files: ['src']");
    refused_first(&build, &["fixes"], "holds a file of the build");

    // `needs` fails, and `needs` names a file that no list holds.
    let needs = self::bench();
    written_with_a_change(&needs);
    with_setting(&needs, "needs: 'echo other/place.h; echo {file} > /dev/null'");
    refused_first(&needs, &["fixes"], "leave out files that are needed to build");
    let fails = self::bench();
    written_with_a_change(&fails);
    with_setting(&fails, "needs: 'false {file}'");
    refused_first(&fails, &["fixes"], "Nothing written.");

    // Git has no name for the person.
    let nobody = self::bench();
    written_plan(&nobody);
    nobody.git(&["config", "user.name", ""]);
    refused_first(&nobody, &["fixes"], "Nothing written.");
}

#[test]
fn test_WB_CMD_413_a_refused_accept_of_the_work_says_the_refusal_alone() {
    // The work is accepted already, and no commit came after it.
    let bench = bench();
    worked(&bench);
    ok(&bench.wb(&["accept", "fixes"]));
    refused_first(&bench, &["fixes"], "Nothing written.");

    // The change touches classed code, which needs a person as verifier.
    let classed = self::bench();
    worked(&classed);
    let path = config(&classed.repo.path);
    let yml: String = read(&path)
        .lines()
        .filter(|line| !line.starts_with("classed:"))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(&path, yml).unwrap();
    with_setting(&classed, "classed: ['.watchbill']");
    refused_first(&classed, &["fixes"], "classed code");
}

#[test]
fn test_WB_CMD_414_a_refusal_of_accept_names_the_plan_and_its_command_by_the_plan_s_name() {
    let bench = bench();
    bench.job("fixes", ONE);

    let err = refused_alone(&bench);

    assert!(err.contains("the plan fixes "), "{}", err);
    assert!(err.contains("wb start planner fixes"), "{}", err);
    assert!(
        !err.contains(&format!("wb start planner {}", &bench.h("fixes")[..12])),
        "{}",
        err
    );
}

#[test]
fn test_WB_CMD_414_where_a_removed_plan_holds_the_name_too_the_refusal_gives_a_command_that_wb_takes() {
    let bench = bench();
    let (first, second) = two_plans_named_fixes(&bench);
    ok(&bench.wb(&["plan", "remove", &first]));
    // With no sandbox the stand-in runs the session in the checkout, so the plan's branch is checked out.
    bench.on_branch("fixes");
    bench.planner_writes(&second, &with_a_question(&second));
    ok(&bench.start(&["planner", &second]));

    let said = bench.wb(&["accept", &second]);

    assert_eq!((said.code, said.out.as_str()), (1, ""), "{}", said.err);
    let command = format!("wb answer {}", &second[..12]);
    assert!(said.err.contains(&format!("\"{}\"", command)), "{}", said.err);
    // With no terminal to answer on, wb answer still reads the plan the word names: no refusal of the word itself.
    let answer = bench.wb(&["answer", &second[..12]]);
    assert!(!answer.err.contains("hold the name"), "{}", answer.err);
    assert!(!answer.err.contains("there is no plan"), "{}", answer.err);
}

#[test]
fn test_WB_CMD_414_with_no_name_a_refusal_of_accept_names_the_plan_by_its_first_12_hex_digits() {
    let bench = bench();
    let plan = bench.unnamed(ONE);
    bench.asked(&plan);

    let said = bench.wb(&["accept", &plan]);

    assert_eq!((said.code, said.out.as_str()), (1, ""), "{}", said.err);
    assert!(
        said.err.contains(&format!("\"wb answer {}\"", &plan[..12])),
        "{}",
        said.err
    );
    assert!(!said.err.contains(&plan), "{}", said.err);
}

extern "C" {
    fn posix_openpt(flags: i32) -> i32;
    fn grantpt(fd: i32) -> i32;
    fn unlockpt(fd: i32) -> i32;
    fn ptsname(fd: i32) -> *const std::os::raw::c_char;
}

/// One pair of a terminal is made at a time: `ptsname` gives a place that the next call writes over.
static TERMINAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What `wb` says on standard error where that is a terminal, with `more` in its environment, and the status.
fn on_a_terminal(bench: &Bench, args: &[&str], more: &[(&str, &str)]) -> (Option<i32>, String) {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    const NOCTTY: i32 = 0o400;
    let (mut master, slave) = {
        let _one = TERMINAL.lock().unwrap_or_else(|held| held.into_inner());
        // SAFETY: each call is given the descriptor the first one made, which the file owns from here on.
        unsafe {
            let fd = posix_openpt(2 | NOCTTY);
            assert!(
                fd >= 0 && grantpt(fd) == 0 && unlockpt(fd) == 0,
                "no terminal could be made"
            );
            let name = std::ffi::CStr::from_ptr(ptsname(fd)).to_str().unwrap().to_string();
            let slave = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(NOCTTY)
                .open(name)
                .unwrap();
            (fs::File::from_raw_fd(fd), slave)
        }
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .args(args)
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env_in(&bench.home.path))
        .env("TERM", "xterm-256color")
        .envs(more.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(slave));
    let mut child = command.spawn().unwrap();
    // The parent's copy of the other end goes with the command, so that the read ends when `wb` does.
    drop(command);
    let mut said = Vec::new();
    let mut part = [0u8; 4096];
    while let Ok(read) = master.read(&mut part) {
        if read == 0 {
            break;
        }
        said.extend_from_slice(&part[..read]);
    }
    let status = child.wait().unwrap();
    (status.code(), text_of(&said).replace("\r\n", "\n"))
}

const RED_LIMIT: &str = "\x1b[31mlimit:\x1b[m ";
const HINT: &str = "\x1b[33mhint:\x1b[m ";

#[test]
fn test_WB_CMD_415_on_a_terminal_the_word_of_a_refusal_is_red_and_the_hint_is_in_git_s_hint_colour() {
    let bench = bench();
    bench.job("fixes", ONE);

    let (status, said) = on_a_terminal(&bench, &["accept", "fixes"], &[]);

    assert_eq!(status, Some(1), "{}", said);
    assert!(said.starts_with(&format!("wb accept: {}", RED_LIMIT)), "{:?}", said);
    assert_eq!(said.matches('\x1b').count(), 2, "{:?}", said);

    bench.pinned_to("0.13.0");
    let (status, said) = on_a_terminal(&bench, &["start", "tester", "fixes", "--runner", "stand-in"], &[]);
    assert_eq!(status, Some(1), "{}", said);
    assert!(
        said.contains(&format!(": {}the repository is pinned to ", RED_LIMIT)),
        "{:?}",
        said
    );
    assert!(said.contains(&format!("\n{}run \"wb upgrade\"", HINT)), "{:?}", said);
}

#[test]
fn test_WB_CMD_415_no_color_a_dumb_terminal_and_no_terminal_have_no_colour() {
    let bench = bench();
    bench.job("fixes", ONE);

    for more in [("NO_COLOR", "1"), ("TERM", "dumb")] {
        let (status, said) = on_a_terminal(&bench, &["accept", "fixes"], &[more]);
        assert_eq!(status, Some(1), "{:?}: {}", more, said);
        assert!(said.starts_with("wb accept: limit: "), "{:?}: {:?}", more, said);
        assert!(!said.contains('\x1b'), "{:?}: {:?}", more, said);
    }
    // An empty NO_COLOR is not set, as `wb status` reads it.
    let (_, said) = on_a_terminal(&bench, &["accept", "fixes"], &[("NO_COLOR", "")]);
    assert!(said.contains(RED_LIMIT), "{:?}", said);
    let piped = bench.wb(&["accept", "fixes"]);
    assert!(piped.err.starts_with("wb accept: limit: "), "{:?}", piped.err);
    assert!(!piped.err.contains('\x1b'), "{:?}", piped.err);
}

/// `wb start planner fixes` in a repository pinned to `version`: what it said, refused, and the hash of the pin.
fn start_pinned_to(version: &str, more: &[&str]) -> (String, String) {
    let bench = bench();
    bench.job("fixes", ONE);
    let hash = bench.pinned_to(version);
    let mut words = vec!["planner", "fixes"];
    words.extend(more);
    let said = bench.start(&words);
    assert_eq!((said.code, said.out.as_str()), (1, ""), "{}", said.err);
    assert!(!bench.calls().iter().any(|call| call == "start"), "{:?}", bench.calls());
    // What the helper of the tests adds for a status that is not 0 is no word of wb.
    let err = said
        .err
        .split("\n(the child ended with ")
        .next()
        .unwrap_or_default()
        .to_string();
    (err, hash)
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[test]
fn test_WB_CMD_416_a_start_in_a_repository_of_an_older_pin_says_one_line_and_the_hint_of_wb_upgrade() {
    let (err, _) = start_pinned_to("0.13.0", &[]);
    assert_eq!(
        err,
        format!(
            "wb start planner: limit: the repository is pinned to 0.13.0, and wb is {}\nhint: run \"wb upgrade\" to move the pin, on a branch of its own\n",
            VERSION
        )
    );
}

#[test]
fn test_WB_CMD_416_where_the_installed_wb_is_the_older_one_the_hint_is_to_install() {
    let (err, _) = start_pinned_to("99.0.0", &[]);
    assert_eq!(
        err,
        format!(
            "wb start planner: limit: the repository is pinned to 99.0.0, and wb is {}\nhint: install wb 99.0.0 or newer\n",
            VERSION
        )
    );
}

#[test]
fn test_WB_CMD_416_the_same_version_of_another_revision_is_said_with_both_revisions_short() {
    let (err, hash) = start_pinned_to(VERSION, &[]);
    let installed = watchbill::manifest::revision_hash(Path::new(watchbill::manifest::PACKAGE_FOLDER)).unwrap();
    assert_eq!(
        err,
        format!(
            "wb start planner: limit: the repository is pinned to {0} ({1}), and wb is {0} ({2})\nhint: run \"wb upgrade\" to move the pin, on a branch of its own\n",
            VERSION,
            &hash[..8],
            &installed.to_string()[..8]
        )
    );
}

#[test]
fn test_WB_CMD_416_with_v_both_revisions_are_whole_and_the_lines_of_the_start_are_named() {
    let (plain, _) = start_pinned_to("0.13.0", &[]);
    assert_eq!(plain.lines().count(), 2, "{}", plain);
    let (err, hash) = start_pinned_to("0.13.0", &["-v"]);
    assert!(
        err.contains(&format!(
            "the repository is pinned to version 0.13.0, revision {}; the installed wb is version ",
            hash
        )),
        "{}",
        err
    );
    assert!(
        err.contains("nothing printed, the check of `wb check` does not hold"),
        "{}",
        err
    );
    assert!(err.contains("the lines of this refused start are in "), "{}", err);
}

#[test]
fn test_WB_CMD_416_another_difference_is_said_with_its_lines_as_before() {
    let bench = bench();
    bench.job("fixes", ONE);
    bench.pinned_to("0.13.0");
    let role = bench.repo.path.join(".watchbill/revision/roles/tester.md");
    fs::write(&role, "Changed by hand.\n").unwrap();
    bench.git(&["commit", "-q", "-a", "-m", "By hand"]);

    let said = bench.start(&["planner", "fixes"]);

    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.err.contains(".watchbill/revision/roles/tester.md"), "{}", said.err);
    assert!(
        said.err.contains("the check of `wb check` does not hold"),
        "{}",
        said.err
    );
}

#[test]
fn test_WB_CMD_417_a_key_without_the_role_unattended_is_named_shortly_with_the_hint_that_grants_it() {
    let bench = bench();
    bench.job("fixes", ONE);

    let plain = bench.start(&["planner", "fixes", "--unattended"]);
    let verbose = bench.start(&["planner", "fixes", "--unattended", "-v"]);

    assert_eq!((plain.code, verbose.code), (1, 1), "{}{}", plain.err, verbose.err);
    let err = plain.err.split("\n(the child ended with ").next().unwrap_or_default();
    assert_eq!(
        err,
        "wb start planner: limit: your key (ada@example.org) may not start unattended\nhint: add \"unattended\" to its roles in .watchbill/signers, on a branch, and merge it\n"
    );
    let key = bench.public("ada");
    assert!(verbose.err.contains(&key), "{}", verbose.err);
    assert!(verbose.err.contains("hint: add \"unattended\""), "{}", verbose.err);
}

#[test]
fn test_WB_CMD_419_plan_b_says_one_line_and_the_hint_that_names_the_plan() {
    let bench = bench();

    let first = bench.take("fixes", &["-m", ONE]);
    let second = bench.take("fixes", &["-m", TWO, "--source", "a letter"]);

    ok(&first);
    ok(&second);
    let short = bench.h("fixes")[..12].to_string();
    let hint = "  (use \"wb start planner fixes\" to plan it)\n";
    assert_eq!(
        (first.out, first.err),
        (
            format!("plan fixes ({}): 1 job, pushed\n{}", short, hint),
            String::new()
        )
    );
    assert_eq!(
        (second.out, second.err),
        (
            format!("plan fixes ({}): 2 jobs, from a letter, pushed\n{}", short, hint),
            String::new()
        )
    );
}

#[test]
fn test_WB_CMD_419_plan_b_from_the_tracker_names_the_adapter_and_the_number() {
    let bench = bench();

    let said = bench.take("fixes", &["--from", "github", "11"]);

    ok(&said);
    assert_eq!(
        said.out.lines().next(),
        Some(
            format!(
                "plan fixes ({}): 1 job, from github 11, pushed",
                &bench.h("fixes")[..12]
            )
            .as_str()
        ),
        "{}",
        said.out
    );
}

#[test]
fn test_WB_CMD_419_plan_b_with_no_remote_or_a_push_that_fails_says_so_and_the_command_that_pushes() {
    let alone = bench();
    no_remote(&alone);
    let said = alone.take("fixes", &["-m", ONE]);
    ok(&said);
    let plan = alone.h("fixes");
    assert_eq!(
        said.out,
        format!(
            "plan fixes ({}): 1 job, not pushed: there is no remote\n  (use \"{}\" once origin is set up)\n  (use \"wb start planner fixes\" to plan it)\n",
            &plan[..12],
            push_by_hand(&plan)
        )
    );

    let refusing = bench();
    refusing.origin_refuses("refs/watchbill/plans/");
    let said = refusing.take("fixes", &["-m", ONE]);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let plan = refusing.h("fixes");
    assert_eq!(said.out, format!("plan fixes ({}): 1 job, not pushed\n", &plan[..12]));
    assert!(said.err.contains(&push_by_hand(&plan)), "{}", said.err);
}

#[test]
fn test_WB_CMD_419_plan_b_v_says_what_it_writes() {
    let bench = bench();

    let plain = bench.take("doors", &["-m", TWO]);
    let verbose = bench.take("fixes", &["-m", ONE, "-v"]);

    ok(&plain);
    ok(&verbose);
    for part in [
        "It writes:\n",
        "  a tree of the text of each job",
        "    Name: fixes\n",
        "the text is ",
    ] {
        assert!(verbose.out.contains(part), "{}: {}", part, verbose.out);
        assert!(
            !plain.out.contains(&part.replace("fixes", "doors")),
            "{}: {}",
            part,
            plain.out
        );
    }
}

#[test]
fn test_WB_CMD_420_a_ref_that_is_not_read_is_said_once_in_one_line_under_not_read() {
    let bench = bench();
    old_ref(&bench, "54");

    let said = bench.wb(&["status"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert_eq!(said.err, "");
    assert!(
        said.out.contains(
            "Not read:\n  (use \"wb upgrade -n -v\" to see what to do with each old ref)\n  refs/watchbill/54  a ref of 0.12.0\n"
        ),
        "{}",
        said.out
    );
    assert_eq!(said.out.matches("refs/watchbill/54").count(), 1, "{}", said.out);
    // The way to mend it is what wb upgrade says with -v, and the porcelain form still says why on standard error.
    let porcelain = bench.wb(&["status", "--porcelain"]);
    assert!(
        porcelain.err.contains("the ref refs/watchbill/54 was not read"),
        "{}",
        porcelain.err
    );
}

#[test]
fn test_WB_CMD_420_status_hints_false_leaves_out_the_hint_under_not_read() {
    let bench = bench();
    old_ref(&bench, "54");
    let path = config(&bench.repo.path);
    fs::write(&path, format!("{}status_hints: false\n", read(&path))).unwrap();
    bench.git(&["commit", "-q", "-m", "No hints", "--", ".watchbill/watchbill.yml"]);

    let said = bench.wb(&["status"]);

    assert!(
        said.out.contains("Not read:\n  refs/watchbill/54  a ref of 0.12.0\n"),
        "{}",
        said.out
    );
}

#[test]
fn test_WB_CMD_420_a_copy_of_a_plan_s_ref_keeps_its_repair_in_its_one_line() {
    let bench = bench();
    bench.job("fixes", ONE);
    let copy = format!("{}{}", PLANS, "a".repeat(40));
    bench.git(&["update-ref", &copy, &bench.tip("fixes")]);

    let said = bench.wb(&["status"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert_eq!(said.err, "");
    let lines: Vec<&str> = said
        .out
        .lines()
        .filter(|line| line.starts_with(&format!("  {}  ", copy)))
        .collect();
    assert_eq!(lines.len(), 1, "{}", said.out);
    assert!(
        lines[0].contains(&format!("git update-ref -d {}", copy)),
        "{}",
        said.out
    );
    // wb upgrade does not name it, so nothing sends the person there.
    assert!(!said.out.contains("wb upgrade"), "{}", said.out);
}
