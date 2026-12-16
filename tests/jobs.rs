//! The jobs (#364, #655; `docs/revision.md`, point 15): a job is a text taken into a plan, named by its hash. `wb add`
//! and `wb rm`, and the store of jobs they kept under `refs/watchbill/jobs/`, went with #655: each use ends with 2, no
//! command writes a ref there, and `wb status` lists each ref there under Not read, with how to take it into a plan.
//!
//! Each test makes its repository, its bare `origin`, its stand-ins and its own SSH key, in folders of its own: `HOME`,
//! `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point at a home folder of the test, and no ssh agent is handed on, so no
//! person's key, agent or git config is read or touched. `wb plan`, which `wb` as a program runs only with the
//! organisation's file of `/etc`, runs in a child of this test binary with that same environment; the other commands
//! run as the program. The patterns of `watchbill.yml` are stand-ins that write what they were given in a folder of the
//! test: never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const TEXT: &str = "The brakes hold the train on a slope of 4 %.\n";
const OTHER: &str = "The doors close before the train moves.\n";
const MORE: &str = "They are tested at 80 km/h.\n";
const JOBS: &str = "refs/watchbill/jobs/";

/// Two texts whose blobs share the first 7 hex digits of their hashes, `76b0370`, and no more.
const TWIN_ONE: &str = "Job 499: the doors close.\n";
const TWIN_TWO: &str = "Job 3496: the doors close.\n";

const ORG: &str = "levels: [public, internal, confidential]
runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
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

/// The variables that make this test binary, run as a child, the runner of one command of `wb`.
const CHILD_COMMAND: &str = "WB_JOBS_CHILD_COMMAND";
const CHILD_WORDS: &str = "WB_JOBS_CHILD_WORDS";
const CHILD_ORG: &str = "WB_JOBS_CHILD_ORG";
const CHILD_TYPED: &str = "WB_JOBS_CHILD_TYPED";
const CHILD_SAID: &str = "WB_JOBS_CHILD_SAID";
const CHILD_TEST: &str = "a_helper_that_runs_wb_for_the_job_tests_and_checks_nothing";

/// The child: `wb plan` in the folder it was started in, with the file `CHILD_TYPED` as its standard input;
/// what it wrote in the file `CHILD_SAID` (standard output, a line `--`, standard error), and its status as the status
/// of the process. Run alone, it checks nothing.
#[test]
fn a_helper_that_runs_wb_for_the_job_tests_and_checks_nothing() {
    let (Ok(command), Ok(words), Ok(org), Ok(typed), Ok(said)) = (
        std::env::var(CHILD_COMMAND),
        std::env::var(CHILD_WORDS),
        std::env::var(CHILD_ORG),
        std::env::var(CHILD_TYPED),
        std::env::var(CHILD_SAID),
    ) else {
        return;
    };
    let words: Vec<OsString> = words
        .split('\u{1f}')
        .filter(|word| !word.is_empty())
        .map(OsString::from)
        .collect();
    let folder = std::env::current_dir().unwrap();
    let _ = typed;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = match command.as_str() {
        // `wb plan` with the organisation's file of the test, which an intake reads for its level (#520).
        "plan-on" => watchbill::plan_on(&words, &folder, Path::new(&org), &mut out, &mut err),
        _ => watchbill::plan(&words, &folder, &mut out, &mut err),
    };
    fs::write(said, format!("{}--\n{}", text(&out), text(&err))).unwrap();
    std::process::exit(code);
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

    /// One command of `wb` in a child of this test binary, with `typed` on its standard input.
    fn child(&self, command: &str, args: &[&str], typed: &str) -> Said {
        let said = self.home.path.join(format!("said-{}", std::process::id()));
        let input = self.home.path.join(format!("typed-{}", std::process::id()));
        let _ = fs::remove_file(&said);
        fs::write(&input, typed).unwrap();
        let run = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD_TEST, "--test-threads=1", "--quiet", "--nocapture"])
            .current_dir(&self.repo.path)
            .env_clear()
            .envs(env_in(&self.home.path))
            .env(CHILD_COMMAND, command)
            .env(CHILD_WORDS, args.join("\u{1f}"))
            .env(CHILD_ORG, &self.org)
            .env(CHILD_TYPED, &input)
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

    /// `wb add` with the words given, as the program: it is gone since #655, and reads nothing of `typed`.
    fn add(&self, args: &[&str], _typed: &str) -> Said {
        let mut words = vec!["add"];
        words.extend(args);
        self.wb(&words)
    }

    /// `wb plan` with the words given, with the organisation's file of the test (#520).
    fn plan(&self, args: &[&str]) -> Said {
        self.child("plan-on", args, "")
    }

    /// `wb plan -b <plan> -m <text>`, with the words given after it, which must end with 0 (#520).
    fn taken_in(&self, plan: &str, text: &str, more: &[&str]) {
        let mut args = vec!["-b", plan, "-m", text.trim_end()];
        args.extend(more);
        ok(&self.plan(&args));
    }

    /// The commit the ref of the plan whose first commit names `plan` points at, none where there is none: since #521 a
    /// plan's ref is named by the hash of its first commit, which holds the name of `-b` as its trailer `Name:`.
    fn tip_of(&self, plan: &str) -> Option<String> {
        let hash = self.plans_named(plan).pop()?;
        let run = self.run_in(
            "git",
            &["rev-parse", "--verify", "-q", &format!("refs/watchbill/plans/{}", hash)],
            &self.repo.path,
        );
        run.status.success().then(|| text(&run.stdout).trim().to_string())
    }

    /// The values of the trailer `key` of a commit's message, as git reads its trailers, one to an item.
    fn trailers(&self, commit: &str, key: &str) -> Vec<String> {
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

    /// The names under `jobs/` of a commit's tree, one to an item, in git's order.
    fn jobs_of(&self, commit: &str) -> Vec<String> {
        self.git(&["ls-tree", "--name-only", &format!("{}:jobs", commit)])
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// What the stand-ins were run with, one line for each run, in order.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.log.path.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The refs under `refs/watchbill/`, one to a line.
    fn refs(&self) -> String {
        self.git(&["for-each-ref", "--format=%(refname)", "refs/watchbill/"])
    }

    /// Every ref and what it points at.
    fn all_refs(&self) -> String {
        self.git(&["for-each-ref"])
    }

    /// The hash git gives a text as a blob.
    fn hash_of(&self, text: &str) -> String {
        let mut child = Command::new("git")
            .args(["hash-object", "--stdin"])
            .current_dir(&self.repo.path)
            .env_clear()
            .envs(env_in(&self.home.path))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        text_of(&child.wait_with_output().unwrap().stdout).trim().to_string()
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
}

/// Whether a text is a whole hash of git, SHA-1 or SHA-256, in lower-case hex digits.
fn is_hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

fn ok(said: &Said) {
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
}

/// Refused with 1, as a limit of `command`, and no ref under `refs/watchbill/` changed from `before`.
fn refused(bench: &Bench, said: &Said, command: &str, before: &str) {
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains(&format!("{}: limit: ", command)), "{}", said.err);
    assert_eq!(bench.refs(), before, "a ref was written");
}

/// A repository set up by `wb init --yes` and committed on `main`, at the level `internal`, with the tracker `github`
/// and `issue_text` a stand-in that prints `The text of issue <n>.`; `origin` a bare repository of the test, to which
/// `main` is pushed, and `origin/HEAD` naming it. `.watchbill/signers` on `main` holds Ada's line with `accept` and
/// `start`, and git signs with her key.
fn bench() -> Bench {
    let home = folder_named("home");
    fs::write(home.path.join(".gitconfig"), "").unwrap();
    let repo = folder_named("brake-controller");
    let origin = folder_named("origin.git");
    let log = folder_named("log");
    let org_folder = folder_named("org");
    let org = org_folder.path.join("organisation.yml");
    fs::write(&org, ORG).unwrap();
    let l = log.path.to_str().unwrap().to_string();
    script(
        &log.path.join("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\necho \"The text of issue $1.\"\nexit 0\n"),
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
    let run = bench.wb(&["init", "--yes"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let mut yml: String = read(&config(&bench.repo.path))
        .lines()
        .filter(|line| !line.starts_with("tracker:"))
        .map(|line| format!("{}\n", line))
        .collect();
    yml.push_str(&format!(
        "tracker: github\nissue_text: '{}/text.sh {{issue}}'\nconfidentiality: internal\n",
        l
    ));
    fs::write(config(&bench.repo.path), yml).unwrap();
    put(
        &bench.repo.path,
        ".watchbill/signers",
        &format!("ada@example.org roles=\"accept,start\" {}\n", bench.public("ada")),
    );
    let key = bench.key("ada");
    bench.git(&["config", "gpg.format", "ssh"]);
    bench.git(&["config", "user.signingkey", key.to_str().unwrap()]);
    bench.git(&["add", "--", ".watchbill"]);
    bench.git(&["commit", "-q", "-m", "Watchbill"]);
    bench.git(&["branch", "-M", "main"]);
    bench.git(&["remote", "add", "origin", bench.origin.path.to_str().unwrap()]);
    bench.git(&["push", "-q", "origin", "main"]);
    bench.git(&["remote", "set-head", "origin", "main"]);
    bench
}

// ---- WB-JOB-290: wb plan add ----

#[test]
fn test_WB_JOB_290_plan_add_ends_with_2_and_names_wb_plan_b() {
    let bench = bench();

    for said in [
        bench.child("plan", &["add", "54", "-m", "The brakes hold."], ""),
        bench.wb(&["plan", "add", "-m", "The brakes hold."]),
    ] {
        assert_eq!(said.code, 2, "{}{}", said.out, said.err);
        assert!(said.err.contains("wb plan -b <plan>"), "{}", said.err);
        assert!(!said.err.contains("wb add"), "{}", said.err);
    }
    let said = bench.wb(&["plan"]);
    assert!(said.err.contains("list, show, edit, remove"), "{}", said.err);
    assert!(!said.err.contains("edit, accept"), "{}", said.err);
    assert_eq!(said.code, 2, "{}", said.err);
    assert!(!said.err.contains("add, list"), "{}", said.err);
    assert_eq!(bench.refs(), "");
}

#[test]
fn test_WB_STATUS_136_a_ref_that_is_not_a_job_is_a_line_of_kind_ref_with_its_name_and_why_it_is_not_read() {
    let bench = bench();
    let hash = bench.job_of_before(TEXT, None);
    let tree = bench.git(&["rev-parse", &format!("{}{}^{{tree}}", JOBS, hash)]);
    let unsigned = bench.git(&["commit-tree", "--no-gpg-sign", "-m", "x", tree.trim()]);
    let fake = "feed".repeat(10);
    bench.git(&["update-ref", &format!("{}{}", JOBS, fake), unsigned.trim()]);
    // A ref of 0.12.0.
    bench.git(&["update-ref", "refs/watchbill/old/jobs", unsigned.trim()]);

    let said = bench.wb(&["status", "--format", "json"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let lines = common::json::lines(&said.out);
    let refs: Vec<_> = lines
        .iter()
        .filter(|line| line.at("kind").as_str() == Some("ref"))
        .collect();
    // The job of before #655 too is a ref that is not read.
    assert_eq!(refs.len(), 3, "{}", said.out);
    for line in &refs {
        assert_eq!(line.keys(), ["format", "kind", "ref", "not_read"], "{}", said.out);
        assert!(
            line.at("not_read").as_str().is_some_and(|why| !why.is_empty()),
            "{}",
            said.out
        );
    }
    assert!(
        refs.iter()
            .any(|line| line.at("ref").as_str() == Some(&format!("{}{}", JOBS, fake))),
        "{}",
        said.out
    );
    assert!(
        refs.iter()
            .any(|line| line.at("ref").as_str() == Some("refs/watchbill/old/jobs")),
        "{}",
        said.out
    );
    // No line is of kind job since #655.
    assert!(
        !lines.iter().any(|line| line.at("kind").as_str() == Some("job")),
        "{}",
        said.out
    );
}

// ---- #486: the line of kind `ref` is held in a file, `tests/golden/status/<case>.json`, byte for byte ----

/// `wb status --format json` in the repository, compared with `tests/golden/status/<case>.json`. The version and the
/// revision the repository is pinned to change with each release, each replaced by one fixed word as the cases of
/// #387 do (`fixed_for_golden` of `tests/status.rs`); the lines of a job hold no time.
///
/// This follows `fixed_for_golden` in `tests/status.rs` and must stay in step with it: a fixed word added to one is
/// added to the other, or the two sets of example files disagree on what is fixed.
fn golden_status(bench: &Bench, case: &str, commits: &[String]) {
    let said = bench.wb(&["status", "--format", "json"]);
    assert!(!said.out.is_empty(), "{}", said.err);
    let written = read(&config(&bench.repo.path));
    let value = |key: &str| {
        written
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{}: ", key)))
            .map(|value| value.trim().trim_matches('\'').to_string())
            .unwrap_or_else(|| panic!("no {} in {}", key, written))
    };
    let mut fixed = said
        .out
        .replace(
            &format!("\"version\":\"{}\"", value("watchbill")),
            "\"version\":\"<version>\"",
        )
        .replace(
            &format!("\"revision\":\"{}\"", value("revision")),
            "\"revision\":\"<revision>\"",
        );
    // The commits the case names hold the time the test ran: each is one fixed word.
    for commit in commits {
        assert!(fixed.contains(commit.as_str()), "{} is not in {}", commit, said.out);
        fixed = fixed.replace(commit.as_str(), "<commit>");
    }
    common::golden::check("status", case, &fixed);
}

#[test]
fn test_WB_STATUS_383_a_ref_under_refs_watchbill_jobs_is_the_file_job_ref_not_read() {
    let bench = bench();
    let hash = bench.job_of_before(TEXT, None);
    let tree = bench.git(&["rev-parse", &format!("{}{}^{{tree}}", JOBS, hash)]);
    let unsigned = bench.git(&["commit-tree", "--no-gpg-sign", "-m", "x", tree.trim()]);
    bench.git(&["update-ref", &format!("{}{}", JOBS, "feed".repeat(10)), unsigned.trim()]);
    // The job itself is left out of the case: only the one ref is its subject.
    bench.git(&["update-ref", "-d", &format!("{}{}", JOBS, hash)]);
    golden_status(&bench, "job_ref_not_read", &[]);
}

// ---- WB-JOB-64: no command of wb pushes or fetches refs/watchbill/jobs/ ----

#[test]
fn test_WB_JOB_64_no_command_pushes_or_fetches_the_jobs() {
    let bench = bench();
    // A job's ref that a person pushed to origin by hand, which this repository does not hold.
    let theirs = format!("{}{}", JOBS, "cafe".repeat(10));
    bench.git(&["push", "-q", "origin", &format!("main:{}", theirs)]);
    bench.git(&[
        "config",
        "--add",
        "remote.origin.fetch",
        "+refs/watchbill/*:refs/watchbill/*",
    ]);
    // Jobs of `wb add` before #655, and a plan of `wb plan -b`.
    bench.job_of_before(TEXT, Some("brakes"));
    bench.job_of_before(OTHER, None);
    bench.taken_in("doors", MORE, &[]);
    for args in [
        &["status"][..],
        &["status", "--porcelain"][..],
        &["plan", "list"][..],
        &["check"][..],
        &["upgrade", "--dry-run"][..],
    ] {
        let said = bench.wb(args);
        assert!(said.code == 0 || said.code == 1, "{:?}: {}", args, said.err);
    }

    // Changed by #790: `wb plan -b` pushes the plan's ref, so origin holds `doors` too; under `refs/watchbill/jobs/`, the
    // ref of this row, it still holds the one pushed by hand and nothing else.
    let at_origin = bench.git_in(&bench.origin.path, &["for-each-ref", "--format=%(refname)", JOBS]);
    assert_eq!(at_origin, format!("{}\n", theirs));
    let here = bench.refs();
    assert!(!here.contains(&theirs), "{}", here);
    assert_eq!(
        here.lines().filter(|line| line.starts_with(JOBS)).count(),
        3,
        "{}",
        here
    );
    assert_eq!(
        bench.git(&["for-each-ref", "--format=%(refname)", "refs/remotes/"]),
        "refs/remotes/origin/HEAD\nrefs/remotes/origin/main\n"
    );
}

// ---- WB-STATUS-165, 382 (#573, #655): wb status <hash> shows the job of a plan and names its plan ----

/// A text of seven lines: `wb status <hash>` shows the first five.
const LONG: &str = "Line one of the job.\nLine two.\nLine three.\nLine four.\nLine five.\nLine six.\nLine seven.\n";

/// The job as `wb status <hash>` shows it, as `git show` shows a commit: its hash, its source, the first five lines of
/// its text indented by four, and the command that shows the whole text. A job has no name since #655.
fn job_shown(hash: &str, source: &str, text: &str) -> String {
    let mut shown = format!("job {}\n", hash);
    shown.push_str(&format!("Source: {}\n\n", source));
    for line in text.lines().take(5) {
        shown.push_str(&format!("    {}\n", line));
    }
    shown.push_str(&format!("\nThe whole text: git cat-file blob {}\n\n", hash));
    shown
}

impl Bench {
    /// `wb plan -b <plan> -F <file>` of `text`, a file of the test, which must end with 0: the text as it is, whatever
    /// its lines.
    fn taken_in_file(&self, plan: &str, text: &str) {
        let file = self.log.path.join("taken.txt");
        fs::write(&file, text).unwrap();
        ok(&self.plan(&["-b", plan, "-F", file.to_str().unwrap()]));
    }
}

#[test]
fn test_WB_STATUS_382_a_jobs_whole_hash_shows_the_job_names_its_plan_and_shows_the_plans_status() {
    let bench = bench();
    bench.taken_in_file("fixes", LONG);
    let hash = bench.hash_of(LONG);
    let fixes = bench.plan_hash("fixes");
    let plan = bench.wb(&["status", &fixes]);
    assert!(plan.out.contains(&fixes[..12]), "{}{}", plan.out, plan.err);

    let said = bench.wb(&["status", &hash]);

    assert_eq!(said.code, plan.code, "{}{}", said.out, said.err);
    assert_eq!(
        said.out,
        format!(
            "{}{} is a job of plan {}: wb status {}\n\n{}",
            job_shown(&hash, "none", LONG),
            &hash[..7],
            &fixes[..12],
            &fixes[..12],
            plan.out
        )
    );
    assert_eq!(said.err, plan.err);
}

#[test]
fn test_WB_STATUS_382_a_prefix_of_7_that_one_job_alone_has_is_taken_as_the_whole_hash() {
    let bench = bench();
    bench.taken_in_file("fixes", LONG);
    let hash = bench.hash_of(LONG);
    let whole = bench.wb(&["status", &hash]);
    assert!(
        whole.out.starts_with(&format!("job {}\n", hash)),
        "{}{}",
        whole.out,
        whole.err
    );

    for prefix in [&hash[..7], &hash[..12]] {
        let said = bench.wb(&["status", prefix]);
        assert_eq!(said.code, whole.code, "{}: {}{}", prefix, said.out, said.err);
        assert_eq!(said.out, whole.out, "{}", prefix);
    }
}

#[test]
fn test_WB_STATUS_382_a_prefix_two_jobs_share_is_refused_with_1_naming_both() {
    let bench = bench();
    bench.taken_in("fixes", TWIN_ONE, &[]);
    bench.taken_in("doors", TWIN_TWO, &[]);
    let (one, two) = (bench.hash_of(TWIN_ONE), bench.hash_of(TWIN_TWO));
    assert_eq!(&one[..7], &two[..7]);

    let said = bench.wb(&["status", &one[..7]]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert_eq!(said.out, "");
    assert!(said.err.contains(&one[..12]), "{}", said.err);
    assert!(said.err.contains(&two[..12]), "{}", said.err);
    assert!(!said.err.contains("no plan"), "{}", said.err);
    assert_eq!(bench.calls(), Vec::<String>::new());
    // One digit more, and it is one job's alone.
    let said = bench.wb(&["status", &one[..8]]);
    assert!(
        said.out.starts_with(&format!("job {}\n", one)),
        "{}{}",
        said.out,
        said.err
    );
}

#[test]
fn test_WB_STATUS_382_the_forms_for_scripts_print_nothing_for_a_job_name_its_plan_in_one_line_and_end_with_1() {
    let bench = bench();
    bench.taken_in_file("fixes", LONG);
    let planned = bench.hash_of(LONG);
    let fixes = bench.plan_hash("fixes");
    let line = format!(
        "wb status: {} is a job of plan {}: wb status {}\n",
        &planned[..7],
        &fixes[..12],
        &fixes[..12]
    );

    for form in [&["-s"][..], &["--porcelain"][..], &["--format", "json"][..]] {
        let mut args = vec!["status", planned.as_str()];
        args.extend(form);
        let said = bench.wb(&args);
        assert_eq!(said.code, 1, "{:?}: {}{}", args, said.out, said.err);
        assert_eq!(said.out, "", "{:?}", args);
        assert!(said.err.contains(&line), "{:?}: {}", args, said.err);
    }
}

#[test]
fn test_WB_STATUS_165_a_job_of_before_655_by_its_name_or_hash_and_a_prefix_of_6_are_no_plan() {
    let bench = bench();
    // The jobs of `wb add` before #655 are read by no command but `wb status`, which lists their refs under Not read.
    let named = bench.job_of_before(TEXT, Some("brakes"));
    let other = bench.job_of_before(OTHER, None);
    bench.taken_in("fixes", MORE, &[]);
    let planned = bench.hash_of(MORE);

    for name in ["brakes", &other, &other[..7], &named, &planned[..6]] {
        let said = bench.wb(&["status", name]);
        assert_eq!(said.code, 1, "{}: {}{}", name, said.out, said.err);
        assert_eq!(said.out, "", "{}", name);
        assert_eq!(said.err, format!("wb status: no plan {}\n", name), "{}", name);
    }
    assert_eq!(bench.calls(), Vec::<String>::new());
}

// ---- #520: a job is taken into a plan by `wb plan -b <plan>`, each intake a signed commit on the plan's ref ----

const PLANS: &str = "refs/watchbill/plans/";

/// The organisation's file of the test with the key `jobs` of before #520, `jobs: hash_only: <value>`.
fn org_with_hash_only(bench: &Bench, value: &str) {
    fs::write(&bench.org, format!("{}jobs:\n  hash_only: {}\n", ORG, value)).unwrap();
}

#[test]
fn test_WB_JOB_252_a_name_that_is_a_plan_gets_an_intake_one_commit_after_its_tip_and_the_job_after_its_jobs() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let before = bench.tip_of("brakes").unwrap();
    let shown_before = bench.wb(&["plan", "show", &bench.plan_hash("brakes")]);
    ok(&shown_before);

    bench.taken_in("brakes", OTHER, &["--source", "requirements/doors.md:7"]);

    let tip = bench.tip_of("brakes").unwrap();
    assert_ne!(tip, before);
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", tip)]).trim(), before);
    let mut both = vec![bench.hash_of(TEXT), bench.hash_of(OTHER)];
    both.sort();
    assert_eq!(bench.jobs_of(&tip), both);
    let shown = bench.wb(&["plan", "show", &bench.plan_hash("brakes")]);
    ok(&shown);
    let jobs: Vec<&str> = shown.out.lines().filter(|line| line.starts_with("job ")).collect();
    assert_eq!(jobs.len(), 2, "{}", shown.out);
    assert!(jobs[0].contains(&bench.hash_of(TEXT)[..12]), "{}", shown.out);
    assert!(jobs[1].contains(&bench.hash_of(OTHER)[..12]), "{}", shown.out);
}

#[test]
fn test_WB_JOB_253_an_intake_is_a_signed_commit_whose_tree_holds_the_blob_of_git_hash_object_with_its_trailers() {
    let bench = bench();
    let hash = bench.hash_of(TEXT);

    bench.taken_in(
        "brakes",
        TEXT,
        &["--source", "requirements/brake.md:42", "--level", "public"],
    );

    let tip = bench.tip_of("brakes").unwrap();
    assert!(bench.signed_by_ada(&tip), "the intake is not signed by Ada's key");
    assert_eq!(
        bench.git(&["rev-parse", &format!("{}:jobs/{}", tip, hash)]).trim(),
        hash
    );
    assert_eq!(bench.git(&["cat-file", "-t", &hash]).trim(), "blob");
    assert_eq!(bench.trailers(&tip, "Source"), vec!["requirements/brake.md:42"]);
    assert_eq!(bench.trailers(&tip, "Level"), vec!["public"]);
    assert_eq!(bench.trailers(&tip, "From"), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_253_an_intake_on_a_plan_keeps_what_the_tip_held_and_with_no_source_says_none() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let before = bench.tip_of("brakes").unwrap();
    let held: Vec<String> = bench
        .git(&["ls-tree", "-r", "--name-only", &before])
        .lines()
        .map(str::to_string)
        .collect();

    bench.taken_in("brakes", OTHER, &[]);

    let tip = bench.tip_of("brakes").unwrap();
    assert!(bench.signed_by_ada(&tip), "the intake is not signed by Ada's key");
    let now = bench.git(&["ls-tree", "-r", "--name-only", &tip]);
    for path in &held {
        assert!(now.lines().any(|line| line == path), "{} is gone: {}", path, now);
    }
    let other = bench.hash_of(OTHER);
    assert_eq!(
        bench.git(&["rev-parse", &format!("{}:jobs/{}", tip, other)]).trim(),
        other
    );
    assert_eq!(bench.trailers(&tip, "Source"), vec!["none"]);
    assert_eq!(bench.trailers(&tip, "Level"), vec!["internal"]);
}

#[test]
fn test_WB_JOB_254_the_same_text_from_a_second_source_is_a_second_intake_of_the_same_job_and_wb_plan_says_so() {
    let bench = bench();
    let hash = bench.hash_of(TEXT);
    bench.taken_in("brakes", TEXT, &["--source", "requirements/brake.md:42"]);
    let first = bench.tip_of("brakes").unwrap();
    let jobs_before = bench.jobs_of(&first);

    let said = bench.plan(&[
        "-b",
        "brakes",
        "-m",
        TEXT.trim_end(),
        "--source",
        "https://tracker.example.org/12",
        "-v",
    ]);

    ok(&said);
    let second = bench.tip_of("brakes").unwrap();
    assert_ne!(second, first, "no second intake was written");
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", second)]).trim(), first);
    assert!(
        bench.signed_by_ada(&second),
        "the second intake is not signed by Ada's key"
    );
    assert_eq!(bench.jobs_of(&second), jobs_before, "the plan's jobs changed");
    assert_eq!(bench.trailers(&first, "Source"), vec!["requirements/brake.md:42"]);
    assert_eq!(
        bench.trailers(&second, "Source"),
        vec!["https://tracker.example.org/12"]
    );
    assert!(said.out.contains(&hash[..12]), "{}", said.out);
    assert!(said.out.contains("already"), "{}", said.out);
    let shown = bench.wb(&["plan", "show", &bench.plan_hash("brakes")]);
    ok(&shown);
    assert_eq!(
        shown.out.lines().filter(|line| line.starts_with("job ")).count(),
        1,
        "{}",
        shown.out
    );
}

#[test]
fn test_WB_JOB_254_the_same_text_at_another_level_is_a_second_intake_and_from_the_same_source_and_level_writes_nothing()
{
    let bench = bench();
    bench.taken_in("brakes", TEXT, &["--level", "public"]);
    let first = bench.tip_of("brakes").unwrap();

    bench.taken_in("brakes", TEXT, &["--level", "internal"]);
    let second = bench.tip_of("brakes").unwrap();
    assert_ne!(second, first, "no second intake was written");
    assert_eq!(bench.jobs_of(&second), bench.jobs_of(&first));

    let all = bench.all_refs();
    let said = bench.plan(&["-b", "brakes", "-m", TEXT.trim_end(), "--level", "internal"]);
    ok(&said);
    assert_eq!(bench.all_refs(), all, "the same intake again wrote a ref");
}

#[test]
fn test_WB_JOB_255_the_level_of_a_job_is_the_most_restrictive_of_its_intakes() {
    let level_shown = |bench: &Bench| -> String {
        let shown = bench.wb(&["plan", "show", &bench.plan_hash("brakes")]);
        ok(&shown);
        let job = shown
            .out
            .lines()
            .find(|line| line.starts_with("job 1: "))
            .unwrap_or_else(|| panic!("no job: {}", shown.out))
            .to_string();
        job
    };
    for order in [["public", "internal"], ["internal", "public"]] {
        let bench = bench();
        bench.taken_in("brakes", TEXT, &["--level", order[0], "--source", "one"]);
        bench.taken_in("brakes", TEXT, &["--level", order[1], "--source", "two"]);

        let job = level_shown(&bench);

        assert!(job.contains("level internal"), "{:?}: {}", order, job);
        assert!(!job.contains("level public"), "{:?}: {}", order, job);
    }
}

#[test]
fn test_WB_JOB_256_hash_only_is_refused_by_name_by_wb_plan_and_names_the_pointer_job() {
    let bench = bench();
    let hash = bench.hash_of(TEXT);

    let plan = bench.plan(&["-b", "brakes", "-m", TEXT.trim_end(), "--hash-only"]);

    refused(&bench, &plan, "wb plan", "");
    assert!(plan.err.contains("--hash-only"), "{}", plan.err);
    assert!(plan.err.contains("pointer job"), "{}", plan.err);
    assert!(
        !bench.git_ok(&["cat-file", "-e", &hash]),
        "the blob of the text was written"
    );
}

#[test]
fn test_WB_JOB_257_the_key_jobs_hash_only_of_the_organisations_file_is_refused_by_name_whatever_its_value() {
    for value in ["allowed", "refused"] {
        let bench = bench();
        org_with_hash_only(&bench, value);
        let hash = bench.hash_of(TEXT);

        let read = watchbill::confidentiality::read(&bench.org);
        let plan = bench.plan(&["-b", "brakes", "-m", TEXT.trim_end()]);

        let Err(why) = read else {
            panic!("{}: the organisation's file was read", value)
        };
        assert!(why.contains("hash_only"), "{}: {}", value, why);
        assert!(why.contains("pointer job"), "{}: {}", value, why);
        refused(&bench, &plan, "wb plan", "");
        assert!(plan.err.contains("hash_only"), "{}: {}", value, plan.err);
        assert!(plan.err.contains("pointer job"), "{}: {}", value, plan.err);
        assert!(
            !bench.git_ok(&["cat-file", "-e", &hash]),
            "the blob of the text was written"
        );
    }
    let bench = bench();
    assert!(watchbill::confidentiality::read(&bench.org).is_ok());
}

#[test]
fn test_WB_JOB_259_an_intake_of_from_holds_the_adapter_and_the_number_once() {
    let bench = bench();

    ok(&bench.plan(&["-b", "issue", "--from", "github", "3"]));

    let tip = bench.tip_of("issue").unwrap();
    assert_eq!(bench.trailers(&tip, "From"), vec!["github 3"]);
    assert_eq!(bench.trailers(&tip, "Source"), vec!["none"]);
    let message = bench.git(&["log", "-1", "--format=%B", &tip]);
    assert_eq!(message.matches("github 3").count(), 1, "{}", message);
}

#[test]
fn test_WB_JOB_259_from_with_source_ends_with_2_and_writes_nothing() {
    let bench = bench();

    let said = bench.plan(&["-b", "issue", "--from", "github", "3", "--source", "elsewhere"]);

    assert_eq!(said.code, 2, "{}{}", said.out, said.err);
    assert!(said.err.contains("--source"), "{}", said.err);
    assert_eq!(bench.refs(), "");
    assert_eq!(bench.calls(), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_260_a_source_with_no_b_or_with_a_or_a_job_named_ends_with_2_and_writes_nothing() {
    let bench = bench();
    let all = bench.all_refs();

    for args in [
        &["-m", "The brakes hold."][..],
        &["-a", "-b", "brakes", "-m", "The brakes hold."][..],
        &["-b", "brakes", "-m", "The brakes hold.", "doors"][..],
        &["-b", "brakes", "--from", "github", "3", "doors"][..],
    ] {
        let said = bench.plan(args);
        assert_eq!(said.code, 2, "{:?}: {}{}", args, said.out, said.err);
        assert_eq!(bench.all_refs(), all, "{:?}: a ref was written", args);
    }
    assert_eq!(bench.calls(), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_261_plan_b_with_a_text_takes_no_n_and_no_F_dash_and_writes_nothing() {
    let bench = bench();
    let file = bench.log.path.join("job.txt");
    fs::write(&file, OTHER).unwrap();
    let all = bench.all_refs();

    for args in [
        &["-b", "brakes", "-m", "The brakes hold.", "-n"][..],
        &["-b", "brakes", "-m", "The brakes hold.", "--dry-run"][..],
        &["-b", "brakes", "-F", "-"][..],
        &["-n", "-b", "doors", "-F", file.to_str().unwrap()][..],
    ] {
        let said = bench.plan(args);
        assert_eq!(said.code, 2, "{:?}: {}{}", args, said.out, said.err);
        assert_eq!(said.out, "", "{:?}", args);
        assert_eq!(bench.all_refs(), all, "{:?}: a ref was written", args);
    }
    assert_eq!(bench.calls(), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_262_wb_plan_and_wb_plan_show_print_the_source_of_from_as_the_adapter_and_the_number() {
    let bench = bench();

    let said = bench.plan(&["-b", "issue", "--from", "github", "3"]);

    ok(&said);
    assert!(said.out.contains("from github 3"), "{}", said.out);
    assert!(!said.out.contains("from none"), "{}", said.out);
    let shown = bench.wb(&["plan", "show", &bench.plan_hash("issue")]);
    ok(&shown);
    let job = shown
        .out
        .lines()
        .find(|line| line.starts_with("job 1: "))
        .unwrap_or_else(|| panic!("no job: {}", shown.out));
    assert!(job.contains("from github 3"), "{}", job);
}

#[test]
fn test_WB_JOB_263_a_text_of_another_plan_or_of_a_ref_not_as_wb_writes_it_is_refused_with_only_its_own_step() {
    let bench = bench();
    let hash = bench.hash_of(TEXT);
    bench.taken_in("doors", TEXT, &[]);
    let before = bench.refs();

    // A plan not removed holds the text: refused, naming that plan and `wb plan remove`, and nothing of a ref.
    let live = bench.plan(&["-b", "brakes", "-m", TEXT.trim_end()]);

    refused(&bench, &live, "wb plan", &before);
    assert!(live.err.contains(&hash[..12]), "{}", live.err);
    let doors = bench.plan_hash("doors");
    assert!(live.err.contains(&doors[..12]), "{}", live.err);
    assert!(live.err.contains("wb plan remove"), "{}", live.err);
    assert!(!live.err.contains("wb status"), "{}", live.err);
    assert!(!live.err.contains("not as wb writes it"), "{}", live.err);

    // The plan removed, and a copy of its ref of before under another name, which is not as `wb` writes it: refused,
    // naming that ref and `wb status`, and not `wb plan remove`.
    let tip = bench.tip_of("doors").unwrap();
    ok(&bench.wb(&["plan", "remove", &doors]));
    let copy = format!("{}copy", PLANS);
    bench.git(&["update-ref", &copy, &tip]);
    let before = bench.refs();

    let copied = bench.plan(&["-b", "brakes", "-m", TEXT.trim_end()]);

    refused(&bench, &copied, "wb plan", &before);
    assert!(copied.err.contains(&copy), "{}", copied.err);
    assert!(copied.err.contains("wb status"), "{}", copied.err);
    assert!(!copied.err.contains("wb plan remove"), "{}", copied.err);

    // With the copy gone, the text of a plan removed is taken in again.
    bench.git(&["update-ref", "-d", &copy]);

    ok(&bench.plan(&["-b", "brakes", "-m", TEXT.trim_end()]));
    assert_eq!(bench.jobs_of(&bench.tip_of("brakes").unwrap()), vec![hash]);
}

#[test]
fn test_WB_JOB_256_hash_only_is_refused_by_name_before_the_other_words_are_held_to_their_form() {
    let bench = bench();
    let before = bench.refs();

    for (said, command) in [
        (bench.plan(&["--hash-only"]), "wb plan"),
        (bench.plan(&["-a", "--hash-only"]), "wb plan"),
        (bench.plan(&["-b", "brakes", "--hash-only"]), "wb plan"),
        (bench.plan(&["-b", "brakes", "--hash-only", "doors"]), "wb plan"),
    ] {
        refused(&bench, &said, command, &before);
        assert!(said.err.contains("--hash-only"), "{}: {}", command, said.err);
        assert!(said.err.contains("pointer job"), "{}: {}", command, said.err);
    }
    assert_eq!(bench.calls(), Vec::<String>::new());
}

// ---- #521: a plan's tree is its jobs, and a plan is named by its first commit ----
//
// The owner's choice of 2026-12-08 (#521): the plan's ref is `refs/watchbill/plans/<hash>`, the hash of its first
// commit, which has no parent and is its first intake; `-b <name>` writes the name once, as the trailer `Name:` of that
// commit, and a later `-b <name>` finds the one plan whose first commit names it; no alias ref; no `plan.yml`. Every
// check of the record here is made with git alone.

impl Bench {
    /// git with `input` on its standard input, which must end with 0; what it printed, trimmed.
    fn git_with(&self, args: &[&str], input: &[u8]) -> String {
        let mut child = Command::new("git")
            .args(args)
            .current_dir(&self.repo.path)
            .env_clear()
            .envs(env_in(&self.home.path))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child.stdin.take().unwrap().write_all(input).unwrap();
        let run = child.wait_with_output().unwrap();
        assert!(run.status.success(), "git {:?}: {}", args, text_of(&run.stderr));
        text_of(&run.stdout).trim().to_string()
    }

    /// The names under `refs/watchbill/plans/`, one to an item.
    fn plan_names(&self) -> Vec<String> {
        self.git(&["for-each-ref", "--format=%(refname)", PLANS])
            .lines()
            .filter_map(|full| full.strip_prefix(PLANS))
            .map(str::to_string)
            .collect()
    }

    /// The first commit of a ref, as `git rev-list --first-parent` ends there: the one commit of its first-parent line
    /// that has no parent.
    fn first_commit(&self, full: &str) -> String {
        let roots = self.git(&["rev-list", "--first-parent", "--max-parents=0", full]);
        let roots: Vec<&str> = roots.lines().collect();
        assert_eq!(roots.len(), 1, "{}: {:?}", full, roots);
        roots[0].to_string()
    }

    /// The hashes of the plans whose first commit names `name` by its trailer `Name:`, read with git alone.
    fn plans_named(&self, name: &str) -> Vec<String> {
        self.plan_names()
            .into_iter()
            .filter(|plan| {
                let first = self.first_commit(&format!("{}{}", PLANS, plan));
                self.trailers(&first, "Name") == vec![name.to_string()]
            })
            .collect()
    }

    /// The hash of the one plan whose first commit names `name`, and which its ref is named by.
    fn plan_hash(&self, name: &str) -> String {
        let named = self.plans_named(name);
        assert_eq!(
            named.len(),
            1,
            "not one plan whose first commit names {}: {:?}; the refs: {}",
            name,
            named,
            self.refs()
        );
        let hash = named[0].clone();
        assert_eq!(self.first_commit(&format!("{}{}", PLANS, hash)), hash);
        hash
    }

    /// The commits of a plan's first-parent line, oldest first.
    fn first_parents(&self, hash: &str) -> Vec<String> {
        let listed = self.git(&["rev-list", "--reverse", "--first-parent", &format!("{}{}", PLANS, hash)]);
        listed.lines().map(str::to_string).collect()
    }

    /// The parents of a commit, in order.
    fn parents_of(&self, commit: &str) -> Vec<String> {
        self.git(&["rev-list", "--parents", "-n", "1", commit])
            .split_whitespace()
            .skip(1)
            .map(str::to_string)
            .collect()
    }

    /// The names under `jobs/` of a commit's tree, none where it has no `jobs/`.
    fn jobs_at(&self, commit: &str) -> Vec<String> {
        if !self.git_ok(&["cat-file", "-e", &format!("{}:jobs", commit)]) {
            return Vec::new();
        }
        self.jobs_of(commit)
    }

    /// A plan as `wb plan -b <name>` wrote it before #521, `refs/watchbill/plans/<name>`: a commit signed with Ada's key,
    /// whose tree holds `plan.yml` and the text at `jobs/<hash>`. Its ref.
    fn plan_of_before(&self, name: &str, text: &str) -> String {
        let hash = self.git_with(&["hash-object", "-w", "--stdin"], text.as_bytes());
        let yml = format!(
            "# A plan of Watchbill, written by `wb plan` (docs/revision.md, point 15).\nby: 'Ada Lovelace <ada@example.org>'\ntime: '2026-12-01T00:00:00Z'\njobs:\n  - hash: '{}'\n    text: kept\n    source: none\n    level: internal\n    by: 'Ada Lovelace <ada@example.org>'\n    time: '2026-12-01T00:00:00Z'\n",
            hash
        );
        let blob = self.git_with(&["hash-object", "-w", "--stdin"], yml.as_bytes());
        let jobs = self.git_with(&["mktree"], format!("100644 blob {}\t{}\n", hash, hash).as_bytes());
        let tree = self.git_with(
            &["mktree"],
            format!("040000 tree {}\tjobs\n100644 blob {}\tplan.yml\n", jobs, blob).as_bytes(),
        );
        let name = if name.is_empty() {
            blob.clone()
        } else {
            name.to_string()
        };
        let commit = self.git_with(
            &["commit-tree", "-S", &tree, "-F", "-"],
            format!("plan add {}\n\njob {}\n\nSource: none\nLevel: internal\n", name, hash).as_bytes(),
        );
        let full = format!("{}{}", PLANS, name);
        self.git(&["update-ref", &full, &commit]);
        full
    }
}

#[test]
fn test_WB_JOB_265_plan_b_with_m_F_or_from_opens_a_new_plan_whose_first_commit_is_the_intake_of_the_job() {
    let bench = bench();
    let file = bench.log.path.join("job.txt");
    fs::write(&file, OTHER).unwrap();

    ok(&bench.plan(&["-b", "brakes", "-m", TEXT.trim_end()]));
    ok(&bench.plan(&["-b", "doors", "-F", file.to_str().unwrap()]));
    ok(&bench.plan(&["-b", "issue", "--from", "github", "3"]));

    assert_eq!(bench.plan_names().len(), 3, "{}", bench.refs());
    for (name, text) in [("brakes", TEXT), ("doors", OTHER), ("issue", "The text of issue 3.\n")] {
        let plan = bench.plan_hash(name);
        let hash = bench.hash_of(text);
        // One commit, the first: the intake itself, with its job and its trailers; no empty root before it.
        assert_eq!(bench.first_parents(&plan), vec![plan.clone()], "{}", name);
        assert_eq!(bench.jobs_of(&plan), vec![hash.clone()], "{}", name);
        assert_eq!(bench.git(&["cat-file", "-p", &format!("{}:jobs/{}", plan, hash)]), text);
        let message = bench.git(&["log", "-1", "--format=%B", &plan]);
        assert!(
            message.lines().any(|line| line == format!("job {}", hash)),
            "{}",
            message
        );
        assert_eq!(bench.trailers(&plan, "Level"), vec!["internal"], "{}", name);
        assert!(bench.signed_by_ada(&plan), "{}", name);
    }
    assert_eq!(bench.calls(), vec!["text 3".to_string()]);
}

#[test]
fn test_WB_JOB_266_the_plans_ref_is_named_by_the_hash_of_its_first_commit_which_has_no_parent() {
    let bench = bench();

    bench.taken_in("brakes", TEXT, &[]);
    bench.taken_in("brakes", OTHER, &[]);

    let names = bench.plan_names();
    assert_eq!(names.len(), 1, "{}", bench.refs());
    let plan = &names[0];
    assert!(is_hash(plan), "the plan's ref is not named by a hash: {}", plan);
    let full = format!("{}{}", PLANS, plan);
    let firsts = bench.git(&["rev-list", "--first-parent", &full]);
    let first = firsts.lines().last().unwrap().to_string();
    assert_eq!(&first, plan, "{}", firsts);
    assert_eq!(bench.parents_of(&first), Vec::<String>::new());
    assert!(!bench.git_ok(&["rev-parse", "--verify", "-q", &format!("{}brakes", PLANS)]));
}

#[test]
fn test_WB_JOB_267_each_commit_of_a_plan_holds_its_jobs_as_blobs_under_jobs_and_no_plan_yml() {
    let bench = bench();
    let (one, two) = (bench.hash_of(TEXT), bench.hash_of(OTHER));

    bench.taken_in("brakes", TEXT, &["--source", "requirements/brake.md:42"]);
    bench.taken_in("brakes", OTHER, &[]);
    ok(&bench.plan(&["-b", "brakes", "--from", "github", "3"]));

    let plan = bench.plan_hash("brakes");
    let three = bench.hash_of("The text of issue 3.\n");
    let commits = bench.first_parents(&plan);
    assert_eq!(commits.len(), 3, "{:?}", commits);
    for commit in &commits {
        let held = bench.git(&["ls-tree", "-r", "--name-only", commit]);
        assert!(!held.lines().any(|path| path == "plan.yml"), "{}: {}", commit, held);
        assert!(
            held.lines().all(|path| path.starts_with("jobs/")),
            "{}: {}",
            commit,
            held
        );
    }
    let tip = commits.last().unwrap();
    let mut all = vec![one, two, three];
    all.sort();
    assert_eq!(bench.jobs_of(tip), all);
    for hash in &all {
        assert_eq!(
            bench.git(&["cat-file", "-t", &format!("{}:jobs/{}", tip, hash)]).trim(),
            "blob"
        );
        assert_eq!(
            bench.git(&["rev-parse", &format!("{}:jobs/{}", tip, hash)]).trim(),
            hash
        );
    }
}

#[test]
fn test_WB_JOB_268_the_name_is_written_once_as_the_trailer_name_of_the_plans_first_commit() {
    let bench = bench();

    bench.taken_in("brakes", TEXT, &[]);
    bench.taken_in("brakes", OTHER, &[]);

    let plan = bench.plan_hash("brakes");
    let commits = bench.first_parents(&plan);
    assert_eq!(commits.len(), 2, "{:?}", commits);
    assert_eq!(bench.trailers(&commits[0], "Name"), vec!["brakes"]);
    assert_eq!(bench.trailers(&commits[1], "Name"), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_269_a_later_plan_b_of_the_same_name_takes_the_text_into_the_plan_whose_first_commit_names_it() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    let before = bench.first_parents(&plan);

    bench.taken_in("brakes", OTHER, &[]);

    assert_eq!(bench.plan_names(), vec![plan.clone()], "{}", bench.refs());
    let after = bench.first_parents(&plan);
    assert_eq!(after.len(), 2, "{:?}", after);
    assert_eq!(after[0], before[0]);
    assert_eq!(bench.parents_of(&after[1]), vec![after[0].clone()]);
    let mut both = vec![bench.hash_of(TEXT), bench.hash_of(OTHER)];
    both.sort();
    assert_eq!(bench.jobs_of(&after[1]), both);
}

#[test]
fn test_WB_JOB_270_where_two_plans_first_commits_name_it_plan_b_ends_with_1_writes_nothing_and_names_each() {
    let bench = bench();
    // Two plans of one name, each written by `wb plan`: the first set aside while the second is opened, then put back.
    bench.taken_in("brakes", TEXT, &[]);
    let first = bench.plan_hash("brakes");
    let full = format!("{}{}", PLANS, first);
    bench.git(&["update-ref", "refs/kept/first", &full]);
    bench.git(&["update-ref", "-d", &full]);
    bench.taken_in("brakes", OTHER, &[]);
    let second = bench.plan_hash("brakes");
    bench.git(&["update-ref", &full, "refs/kept/first"]);
    bench.git(&["update-ref", "-d", "refs/kept/first"]);
    assert_eq!(bench.plans_named("brakes").len(), 2, "{}", bench.refs());
    let before = bench.all_refs();
    let objects = bench.git(&["count-objects", "-v"]);

    let said = bench.plan(&["-b", "brakes", "-m", MORE.trim_end()]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("wb plan: limit: "), "{}", said.err);
    assert!(said.err.contains(&first[..12]), "{}", said.err);
    assert!(said.err.contains(&second[..12]), "{}", said.err);
    assert_eq!(bench.all_refs(), before, "a ref was written");
    assert_eq!(bench.git(&["count-objects", "-v"]), objects, "an object was written");
    assert!(
        !bench.git_ok(&["cat-file", "-e", &bench.hash_of(MORE)]),
        "the text was written"
    );
}

#[test]
fn test_WB_JOB_271_the_whole_hash_or_a_prefix_of_7_names_the_plan_in_plan_show_and_status() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");

    for given in [&plan[..], &plan[..7], &plan[..12]] {
        let shown = bench.wb(&["plan", "show", given]);
        ok(&shown);
        assert!(
            shown.out.starts_with(&format!("plan {}\n", &plan[..12])),
            "{}: {}",
            given,
            shown.out
        );
        assert!(shown.out.contains(&bench.hash_of(TEXT)), "{}: {}", given, shown.out);
        let status = bench.wb(&["status", given]);
        assert_eq!(status.code, 0, "{}: {}{}", given, status.out, status.err);
        assert!(status.out.contains(&plan[..12]), "{}: {}", given, status.out);
    }
}

#[test]
fn test_WB_JOB_272_a_prefix_of_6_or_one_two_refs_of_plans_share_ends_with_1_and_writes_nothing() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    // A ref under `refs/watchbill/plans/` whose name shares the first 7 hex digits of the plan's hash, and no more.
    let flipped = if plan.as_bytes()[7] == b'0' { '1' } else { '0' };
    let twin = format!("{}{}{}", &plan[..7], flipped, &plan[8..]);
    bench.git(&["update-ref", &format!("{}{}", PLANS, twin), &plan]);
    let before = bench.all_refs();

    let short = bench.wb(&["plan", "show", &plan[..6]]);
    assert_eq!(short.code, 1, "{}{}", short.out, short.err);
    assert_eq!(short.out, "");

    for command in [&["plan", "show"][..], &["status"][..]] {
        let mut args = command.to_vec();
        args.push(&plan[..7]);
        let shared = bench.wb(&args);
        assert_eq!(shared.code, 1, "{:?}: {}{}", args, shared.out, shared.err);
        assert_eq!(shared.out, "", "{:?}", args);
        assert!(shared.err.contains(&plan[..12]), "{:?}: {}", args, shared.err);
        assert!(shared.err.contains(&twin[..12]), "{:?}: {}", args, shared.err);
    }
    assert_eq!(bench.all_refs(), before, "a ref was written");
    // One digit more, and it is the plan's alone.
    let one = bench.wb(&["plan", "show", &plan[..8]]);
    ok(&one);
    assert!(one.out.starts_with(&format!("plan {}\n", &plan[..12])), "{}", one.out);
}

#[test]
fn test_WB_JOB_274_no_ref_under_refs_watchbill_aliases_is_written() {
    let bench = bench();

    bench.taken_in("brakes", TEXT, &[]);
    bench.taken_in("brakes", OTHER, &[]);
    bench.taken_in("doors", MORE, &[]);

    assert_eq!(bench.git(&["for-each-ref", "refs/watchbill/aliases/"]), "");
    let refs = bench.all_refs();
    assert!(!refs.contains("aliases"), "{}", refs);
    // Each plan is there under its hash alone.
    let plans = bench.plan_names();
    assert_eq!(plans.len(), 2, "{}", refs);
    assert!(plans.iter().all(|plan| is_hash(plan)), "{:?}", plans);
}

#[test]
fn test_WB_JOB_275_each_blob_under_jobs_came_in_through_a_signed_intake_on_the_plans_first_parent_line() {
    let bench = bench();

    bench.taken_in("brakes", TEXT, &["--source", "requirements/brake.md:42"]);
    bench.taken_in("brakes", OTHER, &["--level", "public"]);
    ok(&bench.plan(&["-b", "brakes", "--from", "github", "3"]));

    let plan = bench.plan_hash("brakes");
    let mut seen: Vec<String> = Vec::new();
    for commit in bench.first_parents(&plan) {
        let parents = bench.parents_of(&commit);
        assert!(parents.len() <= 1, "{} has a second parent: {:?}", commit, parents);
        let before = parents.first().map(|parent| bench.jobs_at(parent)).unwrap_or_default();
        let message = bench.git(&["log", "-1", "--format=%B", &commit]);
        for hash in bench.jobs_at(&commit).into_iter().filter(|hash| !before.contains(hash)) {
            assert!(
                message.lines().any(|line| line == format!("job {}", hash)),
                "{}",
                message
            );
            assert_eq!(bench.trailers(&commit, "Source").len(), 1, "{}", message);
            assert_eq!(bench.trailers(&commit, "Level").len(), 1, "{}", message);
            assert!(bench.signed_by_ada(&commit), "{} is not signed", commit);
            seen.push(hash);
        }
    }
    seen.sort();
    assert_eq!(seen, bench.jobs_of(&plan_tip(&bench, &plan)));
    assert_eq!(seen.len(), 3, "{:?}", seen);
}

/// The commit the plan's ref of `hash` points at.
fn plan_tip(bench: &Bench, hash: &str) -> String {
    bench
        .git(&["rev-parse", &format!("{}{}", PLANS, hash)])
        .trim()
        .to_string()
}

#[test]
fn test_WB_JOB_277_an_intake_after_the_first_names_the_plan_by_its_whole_hash() {
    let bench = bench();

    bench.taken_in("brakes", TEXT, &[]);
    bench.taken_in("brakes", OTHER, &[]);
    bench.taken_in("brakes", OTHER, &["--source", "requirements/doors.md:7"]);

    let plan = bench.plan_hash("brakes");
    let commits = bench.first_parents(&plan);
    assert_eq!(commits.len(), 3, "{:?}", commits);
    for commit in &commits[1..] {
        let subject = bench.git(&["log", "-1", "--format=%s", commit]);
        assert_eq!(subject.trim(), format!("plan add {}", plan), "{}", commit);
    }
    let all = bench.git(&["log", "--format=%B", &format!("{}{}", PLANS, plan)]);
    assert!(!all.contains("plan add brakes"), "{}", all);
}

#[test]
fn test_WB_JOB_280_a_plan_of_the_old_form_with_plan_yml_is_refused_by_name_and_nothing_is_written() {
    let bench = bench();
    let named = bench.plan_of_before("brakes", TEXT);
    let hashed = bench.plan_of_before("", OTHER);
    let before = bench.all_refs();

    // Shown by its name of before, or its hash of before: refused, saying what it is.
    for (given, full) in [("brakes", &named), (hashed.strip_prefix(PLANS).unwrap(), &hashed)] {
        let said = bench.wb(&["plan", "show", given]);
        assert_eq!(said.code, 1, "{}: {}{}", given, said.out, said.err);
        assert_eq!(said.out, "", "{}", given);
        assert!(said.err.contains("plan.yml"), "{}: {}", given, said.err);
        assert!(said.err.contains(full.as_str()), "{}: {}", given, said.err);
    }
    // A text taken in under the name of a plan of before: refused, and nothing written.
    let taken = bench.plan(&["-b", "brakes", "-m", MORE.trim_end()]);
    assert_eq!(taken.code, 1, "{}{}", taken.out, taken.err);
    assert!(taken.err.contains("wb plan: limit: "), "{}", taken.err);
    assert!(taken.err.contains("plan.yml"), "{}", taken.err);
    assert!(taken.err.contains(named.as_str()), "{}", taken.err);
    assert_eq!(bench.all_refs(), before, "a ref was written");
    assert!(
        !bench.git_ok(&["cat-file", "-e", &bench.hash_of(MORE)]),
        "the text was written"
    );
}

#[test]
fn test_WB_STATUS_368_a_plans_line_holds_its_jobs_in_the_order_of_their_intakes() {
    let bench = bench();
    let (one, two) = (bench.hash_of(TEXT), bench.hash_of(OTHER));
    // Taken in in the order that is not git's order of their names.
    let (first, second) = if one > two { (TEXT, OTHER) } else { (OTHER, TEXT) };
    bench.taken_in("brakes", first, &[]);
    bench.taken_in("brakes", second, &[]);
    let plan = bench.plan_hash("brakes");

    let said = bench.wb(&["status", "--format", "json"]);

    ok(&said);
    let line = said
        .out
        .lines()
        .find(|line| line.contains(&format!("\"number\":\"{}\"", plan)))
        .unwrap_or_else(|| panic!("no line of the plan {}: {}", plan, said.out));
    assert!(
        line.contains(&format!(
            "\"jobs\":[{{\"name\":null,\"hash\":\"{}\"}},{{\"name\":null,\"hash\":\"{}\"}}]",
            bench.hash_of(first),
            bench.hash_of(second)
        )),
        "{}",
        line
    );
}

// ---- WB-JOB-284: `wb plan -b <name>` where a ref under refs/watchbill/plans/ is named by the name ----

#[test]
fn test_WB_JOB_284_plan_b_of_the_name_of_a_ref_of_an_issue_ends_with_1_names_the_ref_and_writes_nothing() {
    let bench = bench();
    // The ref of the issue 54 (#282), a ref of stamps alone.
    bench.git(&["update-ref", &format!("{}54", PLANS), "main"]);
    let before = bench.all_refs();

    for args in [
        vec!["-b", "54", "-m", MORE.trim_end()],
        vec!["-b", "54", "--from", "github", "3"],
    ] {
        let said = bench.plan(&args);
        assert_eq!(said.code, 1, "{:?}: {}{}", args, said.out, said.err);
        assert!(said.err.contains("wb plan: limit: "), "{:?}: {}", args, said.err);
        assert!(said.err.contains("refs/watchbill/plans/54"), "{:?}: {}", args, said.err);
        assert_eq!(bench.all_refs(), before, "{:?} wrote a ref", args);
    }
    assert!(
        !bench.git_ok(&["cat-file", "-e", &bench.hash_of(MORE)]),
        "the text was written"
    );
}

// ---- WB-JOB-286: a plan's ref whose tree holds a blob under jobs/ that no intake names is not as wb writes it ----

#[test]
fn test_WB_JOB_286_a_blob_under_jobs_that_no_intake_names_makes_the_ref_not_as_wb_writes_it() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    let full = format!("{}{}", PLANS, plan);
    let tip = plan_tip(&bench, &plan);
    // A commit signed by Ada, as `wb plan` signs, whose tree adds a blob under jobs/ that its message names in no intake.
    let stray = bench.git_with(&["hash-object", "-w", "--stdin"], MORE.as_bytes());
    let mut jobs = bench.git(&["ls-tree", &format!("{}:jobs", tip)]);
    jobs.push_str(&format!("100644 blob {}\t{}\n", stray, stray));
    let jobs = bench.git_with(&["mktree"], jobs.as_bytes());
    let tree = bench.git_with(&["mktree"], format!("040000 tree {}\tjobs\n", jobs).as_bytes());
    let commit = bench.git_with(
        &["commit-tree", "-S", &tree, "-p", &tip, "-F", "-"],
        format!("plan rm {}\n", plan).as_bytes(),
    );
    bench.git(&["update-ref", &full, &commit]);
    let before = bench.all_refs();

    // `wb plan show` shows what the ref holds, and says it is not as wb writes it, naming the blob.
    let show = bench.wb(&["plan", "show", &plan]);
    let line = show
        .out
        .lines()
        .find(|line| line.contains("is not as wb writes it"))
        .unwrap_or_else(|| panic!("{}{}", show.out, show.err));
    assert!(
        line.contains(&stray) && !line.contains(&bench.hash_of(TEXT)),
        "{}",
        line
    );

    let status = bench.wb(&["status"]);
    assert_eq!(status.code, 1, "{}{}", status.out, status.err);
    assert!(status.err.contains(&stray), "{}", status.err);

    let taken = bench.plan(&["-b", "brakes", "-m", OTHER.trim_end()]);
    assert_eq!(taken.code, 1, "{}{}", taken.out, taken.err);
    assert_eq!(bench.all_refs(), before, "a ref was written");
}

// ---- WB-JOB-271, WB-JOB-272 and WB-JOB-280 for every command that takes a plan ----

/// The commands that take a plan, each with `plan` in its place.
fn taking(plan: &str) -> Vec<Vec<String>> {
    [
        &["plan", "show"][..],
        &["plan", "edit"],
        &["plan", "remove"],
        &["status"],
        &["log"],
        &["answer"],
        &["accept"],
        &["start", "-n", "planner"],
        &["prompt", "tester"],
    ]
    .iter()
    .map(|words| {
        let mut words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        words.push(plan.to_string());
        words
    })
    .collect()
}

#[test]
fn test_WB_JOB_271_every_command_that_takes_a_plan_takes_a_prefix_of_7_as_the_whole_hash() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    // An editor that fails, so that `wb plan edit` ends as it would for the whole hash, and writes nothing.
    bench.git(&["config", "core.editor", "false"]);
    let before = bench.all_refs();

    // Each command but `wb plan remove`, which writes, ends as it does for the whole hash and says the same.
    let writes = |words: &[String]| words[..2] == ["plan".to_string(), "remove".to_string()];
    for (whole, prefix) in taking(&plan)
        .into_iter()
        .zip(taking(&plan[..7]))
        .filter(|(whole, _)| !writes(whole))
    {
        let whole_args: Vec<&str> = whole.iter().map(String::as_str).collect();
        let prefix_args: Vec<&str> = prefix.iter().map(String::as_str).collect();
        let by_hash = bench.wb(&whole_args);
        let by_prefix = bench.wb(&prefix_args);
        assert_eq!(
            by_prefix.code, by_hash.code,
            "{:?}: {}{}",
            prefix_args, by_prefix.out, by_prefix.err
        );
        assert_eq!(
            by_prefix.out.replace(&plan[..7], ""),
            by_hash.out.replace(&plan[..7], ""),
            "{:?}",
            prefix_args
        );
        assert!(
            !by_prefix.err.contains("prefix"),
            "{:?}: {}",
            prefix_args,
            by_prefix.err
        );
        assert_eq!(bench.all_refs(), before, "{:?} wrote a ref", prefix_args);
    }
    // `wb plan remove` of the prefix removes the plan of the whole hash.
    let removed = bench.wb(&["plan", "remove", &plan[..7]]);
    ok(&removed);
    assert!(bench.git_ok(&["cat-file", "-e", &format!("{}:removed", plan_tip(&bench, &plan))]));
}

#[test]
fn test_WB_JOB_272_every_command_that_takes_a_plan_refuses_a_prefix_two_refs_share_and_writes_nothing() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    let flipped = if plan.as_bytes()[7] == b'0' { '1' } else { '0' };
    let twin = format!("{}{}{}", &plan[..7], flipped, &plan[8..]);
    bench.git(&["update-ref", &format!("{}{}", PLANS, twin), &plan]);
    let before = bench.all_refs();

    for words in taking(&plan[..7]) {
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let said = bench.wb(&args);
        assert_eq!(said.code, 1, "{:?}: {}{}", args, said.out, said.err);
        assert!(said.err.contains(&plan[..12]), "{:?}: {}", args, said.err);
        assert!(said.err.contains(&twin[..12]), "{:?}: {}", args, said.err);
        assert_eq!(bench.all_refs(), before, "{:?} wrote a ref", args);
    }
}

#[test]
fn test_WB_JOB_280_every_command_that_takes_a_plan_refuses_a_plan_of_the_old_form_by_name() {
    let bench = bench();
    let named = bench.plan_of_before("brakes", TEXT);
    let before = bench.all_refs();

    for words in taking("brakes") {
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let said = bench.wb(&args);
        assert_eq!(said.code, 1, "{:?}: {}{}", args, said.out, said.err);
        assert!(said.err.contains("plan.yml"), "{:?}: {}", args, said.err);
        assert!(said.err.contains(named.as_str()), "{:?}: {}", args, said.err);
        assert_eq!(bench.all_refs(), before, "{:?} wrote a ref", args);
    }
}

// ---- WB-JOB-292, WB-JOB-293 and WB-JOB-294: a plan's name names it to every command that takes a plan (#757) ----

/// The words of `said`, standard output alone, with the plan's whole hash and its name `name` each read as `<plan>`: what
/// a command says of a plan given by its name, and of the plan given by its hash, are then the same.
fn plan_words(said: &Said, plan: &str, name: &str) -> String {
    said.out.replace(plan, "<plan>").replace(name, "<plan>")
}

/// A plan whose first commit holds `name` as its trailer `Name:`, or no `Name:` at all, with a job of `text`, at the
/// level `internal`: as `wb plan -b` writes a first commit, signed with Ada's key, but written by git, since `wb plan -b`
/// always gives a name and takes none of 7 hex digits or more. Another clone could write such a plan. Its hash.
fn plan_by_git(bench: &Bench, name: Option<&str>, text: &str) -> String {
    let job = bench.git_with(&["hash-object", "-w", "--stdin"], text.as_bytes());
    let jobs = bench.git_with(&["mktree"], format!("100644 blob {}\t{}\n", job, job).as_bytes());
    let tree = bench.git_with(&["mktree"], format!("040000 tree {}\tjobs\n", jobs).as_bytes());
    let named = name.map(|name| format!("Name: {}\n", name)).unwrap_or_default();
    let message = format!(
        "plan add new\n\njob {}\n\n{}Source: none\nLevel: internal\n",
        job, named
    );
    let commit = bench.git_with(&["commit-tree", "-S", &tree, "-F", "-"], message.as_bytes());
    bench.git(&["update-ref", &format!("{}{}", PLANS, commit), &commit]);
    commit
}

#[test]
fn test_WB_JOB_292_every_command_that_takes_a_plan_takes_its_name_as_the_whole_hash() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    // An editor that fails, so that `wb plan edit` ends as it would for the whole hash, and writes nothing.
    bench.git(&["config", "core.editor", "false"]);
    let before = bench.all_refs();

    // Each command but `wb plan remove`, which writes, ends as it does for the whole hash and says the same.
    let writes = |words: &[String]| words[..2] == ["plan".to_string(), "remove".to_string()];
    for (whole, named) in taking(&plan)
        .into_iter()
        .zip(taking("brakes"))
        .filter(|(whole, _)| !writes(whole))
    {
        let whole_args: Vec<&str> = whole.iter().map(String::as_str).collect();
        let named_args: Vec<&str> = named.iter().map(String::as_str).collect();
        let by_hash = bench.wb(&whole_args);
        let by_name = bench.wb(&named_args);
        assert_eq!(
            by_name.code, by_hash.code,
            "{:?}: {}{}\nby the hash: {}{}",
            named_args, by_name.out, by_name.err, by_hash.out, by_hash.err
        );
        assert_eq!(
            plan_words(&by_name, &plan, "brakes"),
            plan_words(&by_hash, &plan, "brakes"),
            "{:?}",
            named_args
        );
        assert!(
            !by_name.err.contains("there is no plan"),
            "{:?}: {}",
            named_args,
            by_name.err
        );
        assert!(
            !by_name.err.contains("they would work on one branch"),
            "{:?}: {}",
            named_args,
            by_name.err
        );
        assert_eq!(bench.all_refs(), before, "{:?} wrote a ref", named_args);
    }
    // `wb plan remove` of the name removes the plan of the whole hash.
    let removed = bench.wb(&["plan", "remove", "brakes"]);
    ok(&removed);
    assert!(bench.git_ok(&["cat-file", "-e", &format!("{}:removed", plan_tip(&bench, &plan))]));
}

#[test]
fn test_WB_JOB_292_a_plan_made_with_b_11_keys_is_shown_and_started_by_11_keys() {
    // The case of #757, as the owner met it on 0.14.0.
    let bench = bench();
    bench.taken_in("11-keys", TEXT, &[]);
    let plan = bench.plan_hash("11-keys");
    let before = bench.all_refs();

    let shown = bench.wb(&["plan", "show", "11-keys"]);
    ok(&shown);
    assert!(shown.out.contains(&plan[..12]), "{}", shown.out);
    assert!(shown.out.contains(&bench.hash_of(TEXT)), "{}", shown.out);

    let by_hash = bench.wb(&["start", "-n", "planner", &plan]);
    let by_name = bench.wb(&["start", "-n", "planner", "11-keys"]);
    assert!(
        !by_name.err.contains("they would work on one branch"),
        "{}",
        by_name.err
    );
    assert!(!by_name.err.contains("there is no plan"), "{}", by_name.err);
    assert_eq!(
        by_name.code, by_hash.code,
        "{}{}\nby the hash: {}{}",
        by_name.out, by_name.err, by_hash.out, by_hash.err
    );
    assert_eq!(
        plan_words(&by_name, &plan, "11-keys"),
        plan_words(&by_hash, &plan, "11-keys")
    );
    assert_eq!(bench.all_refs(), before, "a ref was written");
}

/// Each command that takes a plan, given `word`, ends with 1, writes nothing, and names each plan of `plans` by its first
/// 12 hex digits.
fn refuses_naming_each(bench: &Bench, word: &str, plans: &[&str]) {
    bench.git(&["config", "core.editor", "false"]);
    let before = bench.all_refs();
    let objects = bench.git(&["count-objects", "-v"]);
    for words in taking(word) {
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let said = bench.wb(&args);
        assert_eq!(said.code, 1, "{:?}: {}{}", args, said.out, said.err);
        for plan in plans {
            assert!(
                said.err.contains(&plan[..12]),
                "{:?}: {} not named: {}",
                args,
                &plan[..12],
                said.err
            );
        }
        assert_eq!(bench.all_refs(), before, "{:?} wrote a ref", args);
        assert_eq!(
            bench.git(&["count-objects", "-v"]),
            objects,
            "{:?} wrote an object",
            args
        );
    }
}

#[test]
fn test_WB_JOB_293_a_name_the_first_commits_of_two_plans_hold_is_refused_naming_each() {
    let bench = bench();
    // Two plans of one name, as in WB-JOB-270: the first set aside while the second is opened, then put back.
    bench.taken_in("brakes", TEXT, &[]);
    let first = bench.plan_hash("brakes");
    let full = format!("{}{}", PLANS, first);
    bench.git(&["update-ref", "refs/kept/first", &full]);
    bench.git(&["update-ref", "-d", &full]);
    bench.taken_in("brakes", OTHER, &[]);
    let second = bench.plan_hash("brakes");
    bench.git(&["update-ref", &full, "refs/kept/first"]);
    bench.git(&["update-ref", "-d", "refs/kept/first"]);
    assert_eq!(bench.plans_named("brakes").len(), 2, "{}", bench.refs());

    refuses_naming_each(&bench, "brakes", &[&first, &second]);
}

/// What each command of `taking(word)` but `wb plan remove`, which writes, ends with and prints on standard output.
fn said_by_each(bench: &Bench, word: &str) -> Vec<(Vec<String>, i32, String)> {
    bench.git(&["config", "core.editor", "false"]);
    taking(word)
        .into_iter()
        .filter(|words| words[..2] != ["plan".to_string(), "remove".to_string()])
        .map(|words| {
            let args: Vec<&str> = words.iter().map(String::as_str).collect();
            let said = bench.wb(&args);
            (words.clone(), said.code, said.out)
        })
        .collect()
}

#[test]
fn test_WB_JOB_292_a_name_of_8_hex_digits_names_no_plan_and_is_read_as_a_prefix_of_a_hash() {
    // A name `wb plan -b` would refuse names no plan (#757, reading 6): the word reads as it did with no such name.
    let bench = bench();
    bench.taken_in("doors", OTHER, &[]);
    let doors = bench.plan_hash("doors");
    let word = doors[..8].to_string();
    let before = said_by_each(&bench, &word);

    // A plan named by the first 8 hex digits of the hash of `doors`: `wb plan -b` takes no such name, another clone may.
    let named = plan_by_git(&bench, Some(&word), TEXT);
    assert_eq!(bench.plans_named(&word), vec![named.clone()], "{}", bench.refs());

    assert_eq!(said_by_each(&bench, &word), before);
    let shown = bench.wb(&["plan", "show", &word]);
    ok(&shown);
    assert!(shown.out.contains(&doors[..12]), "{}", shown.out);
    assert!(!shown.out.contains(&named[..12]), "{}", shown.out);
}

#[test]
fn test_WB_JOB_292_a_name_that_is_the_whole_hash_of_another_plan_names_no_plan_and_the_hash_names_that_plan() {
    let bench = bench();
    bench.taken_in("doors", OTHER, &[]);
    let doors = bench.plan_hash("doors");
    let before = said_by_each(&bench, &doors);

    // A plan named by the whole hash of `doors`, as another clone could write it.
    let named = plan_by_git(&bench, Some(&doors), TEXT);
    assert_eq!(bench.plans_named(&doors), vec![named.clone()], "{}", bench.refs());

    assert_eq!(said_by_each(&bench, &doors), before);
    let shown = bench.wb(&["plan", "show", &doors]);
    ok(&shown);
    assert!(!shown.out.contains(&named[..12]), "{}", shown.out);
}

#[test]
fn test_WB_JOB_293_a_name_one_plan_holds_that_is_also_the_ref_of_an_issue_is_refused_naming_the_plan() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    // The ref of an issue named `brakes` (#282), made after the plan, as another clone could.
    bench.git(&["update-ref", &format!("{}brakes", PLANS), "main"]);

    refuses_naming_each(&bench, "brakes", &[&plan]);
}

#[test]
fn test_WB_JOB_294_plan_list_prints_a_name_one_plan_holds_and_else_the_12_hex_digits() {
    let bench = bench();
    bench.taken_in("doors", OTHER, &[]);
    // Two plans of the name `brakes`, as in WB-JOB-270.
    bench.taken_in("brakes", TEXT, &[]);
    let first = bench.plan_hash("brakes");
    let full = format!("{}{}", PLANS, first);
    bench.git(&["update-ref", "refs/kept/first", &full]);
    bench.git(&["update-ref", "-d", &full]);
    bench.taken_in("brakes", MORE, &[]);
    let second = bench.plan_hash("brakes");
    bench.git(&["update-ref", &full, "refs/kept/first"]);
    bench.git(&["update-ref", "-d", "refs/kept/first"]);
    // A plan whose first commit holds no name.
    let unnamed = plan_by_git(&bench, None, "The horn sounds before the train moves.\n");

    let listed = bench.wb(&["plan", "list"]);

    ok(&listed);
    let mut lines: Vec<&str> = listed.out.lines().collect();
    lines.sort();
    let mut expected = vec!["doors", &first[..12], &second[..12], &unnamed[..12]];
    expected.sort();
    assert_eq!(lines, expected, "{}", listed.out);
}

// ---- #655: a job is taken in only into a plan; refs/watchbill/jobs/ is read once, to say how to move it ----

impl Bench {
    /// git in the repository with `input` on its standard input, which must end with 0: what it printed, trimmed.
    fn git_input(&self, args: &[&str], input: &[u8]) -> String {
        let mut child = Command::new("git")
            .args(args)
            .current_dir(&self.repo.path)
            .env_clear()
            .envs(env_in(&self.home.path))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child.stdin.take().unwrap().write_all(input).unwrap();
        let run = child.wait_with_output().unwrap();
        assert!(run.status.success(), "git {:?}: {}", args, text_of(&run.stderr));
        text_of(&run.stdout).trim().to_string()
    }

    /// Takes out the job of before #655 whose hash is `hash`, as `wb rm` did: a signed commit after its own, whose tree
    /// adds the marker `removed`, on `refs/watchbill/jobs/<hash>` and each name ref of it.
    fn taken_out_before(&self, hash: &str) {
        let full = format!("{}{}", JOBS, hash);
        let tip = self.git(&["rev-parse", &full]).trim().to_string();
        let listed = self.git(&["ls-tree", &tip]);
        let marker = self.git_input(&["hash-object", "-w", "--stdin"], b"wb rm\n");
        let entries = format!("{}100644 blob {}\tremoved\n", listed, marker);
        let tree = self.git_input(&["mktree"], entries.as_bytes());
        let removed = self.git_input(
            &["commit-tree", "-S", &tree, "-p", &tip, "-F", "-"],
            format!("rm {}\n", hash).as_bytes(),
        );
        let pointing = self.git(&["for-each-ref", "--format=%(refname)", "--points-at", &tip, JOBS]);
        for each in pointing.lines() {
            self.git(&["update-ref", each, &removed]);
        }
    }

    /// A job of `text` as `wb add` wrote it before #655: `refs/watchbill/jobs/<hash>`, and `refs/watchbill/jobs/<name>`
    /// where `name` is given, at one commit signed with Ada's key, whose tree holds `job.yml` with `text: kept` and the
    /// blob of the text as `text`. Written by git, since `wb add` writes no job since #655. Its hash.
    fn job_of_before(&self, text: &str, name: Option<&str>) -> String {
        self.job_of_before_with(text, name, "none", None, "internal", true)
    }

    /// A job of `text` as `job_of_before` writes it, its `job.yml` holding `source`, `from` where it is given, and
    /// `level`; where `kept` is false, as `wb add --hash-only` wrote it: `text: hash only` and no blob `text` in its
    /// tree. Its hash.
    fn job_of_before_with(
        &self,
        text: &str,
        name: Option<&str>,
        source: &str,
        from: Option<&str>,
        level: &str,
        kept: bool,
    ) -> String {
        let yaml = |value: &str| watchbill::init::yaml_value(value);
        let with_input = |args: &[&str], input: &[u8]| self.git_input(args, input);
        let hash = if kept {
            with_input(&["hash-object", "-w", "--stdin"], text.as_bytes())
        } else {
            with_input(&["hash-object", "--stdin"], text.as_bytes())
        };
        let yml = format!(
            "# A job of Watchbill, written by `wb add` (docs/revision.md, point 15).\nhash: {}\ntext: {}\nsource: {}\n{}level: {}\nby: {}\ntime: {}\n",
            yaml(&hash),
            yaml(if kept { "kept" } else { "hash only" }),
            yaml(source),
            from.map(|from| format!("from: {}\n", yaml(from))).unwrap_or_default(),
            yaml(level),
            yaml("Ada Lovelace <ada@example.org>"),
            yaml("2026-12-01T00:00:00Z")
        );
        let blob = with_input(&["hash-object", "-w", "--stdin"], yml.as_bytes());
        let mut entries = format!("100644 blob {}\tjob.yml\n", blob);
        if kept {
            entries.push_str(&format!("100644 blob {}\ttext\n", hash));
        }
        let tree = with_input(&["mktree"], entries.as_bytes());
        let mut message = format!("add {}\n", hash);
        if let Some(name) = name {
            message.push_str(&format!("\nname {}\n", name));
        }
        let commit = with_input(&["commit-tree", "-S", &tree, "-F", "-"], message.as_bytes());
        self.git(&["update-ref", &format!("{}{}", JOBS, hash), &commit]);
        if let Some(name) = name {
            self.git(&["update-ref", &format!("{}{}", JOBS, name), &commit]);
        }
        hash
    }

    /// Every ref and what it points at, and the working tree as `git status` lists it with the files it ignores.
    fn written(&self) -> String {
        format!(
            "{}--\n{}",
            self.all_refs(),
            self.git(&["status", "--porcelain", "--ignored", "--untracked-files=all"])
        )
    }
}

/// Ended with 2, its first line said as `command` and naming `wb plan`, as a command used wrongly.
fn names_wb_plan(said: &Said, command: &str, what: &str) {
    assert_eq!(said.code, 2, "{}: {}{}", what, said.out, said.err);
    let first = said.err.lines().next().unwrap_or("");
    assert!(first.starts_with(&format!("{}: ", command)), "{}: {}", what, said.err);
    assert!(first.contains("wb plan"), "{}: {}", what, said.err);
}

#[test]
fn test_WB_JOB_287_add_of_a_text_with_no_plan_ends_with_2_names_wb_plan_and_writes_nothing() {
    let bench = bench();
    let file = bench.log.path.join("job.txt");
    fs::write(&file, TEXT).unwrap();
    let before = bench.written();

    for args in [
        &["-m", TEXT.trim_end()][..],
        &["-F", file.to_str().unwrap()],
        &["-F", "-"],
        &["--from", "github", "14"],
        &["-m", TEXT.trim_end(), "--name", "brakes"],
    ] {
        let said = bench.add(args, TEXT);
        names_wb_plan(&said, "wb add", &format!("{:?}", args));
        assert!(!said.out.contains("Wrote "), "{:?}: {}", args, said.out);
        assert_eq!(bench.written(), before, "{:?} wrote", args);
    }
    assert_eq!(bench.refs(), "");
}

#[test]
fn test_WB_JOB_287_add_e_of_a_job_in_no_plan_ends_with_2_names_wb_plan_and_writes_nothing() {
    let bench = bench();
    let hash = bench.job_of_before(TEXT, Some("brakes"));
    bench.editor("echo more >> \"$1\"\n");
    let before = bench.written();

    for given in [hash.as_str(), &hash[..7], "brakes"] {
        let said = bench.wb(&["add", "-e", given]);
        names_wb_plan(&said, "wb add", given);
        assert!(!said.out.contains("It writes:"), "{}: {}", given, said.out);
        assert_eq!(bench.written(), before, "wb add -e {} wrote", given);
    }
}

#[test]
fn test_WB_JOB_288_rm_of_a_job_in_no_plan_ends_with_2_names_wb_plan_and_writes_nothing() {
    let bench = bench();
    let hash = bench.job_of_before(TEXT, Some("brakes"));
    let before = bench.written();

    for given in [hash.as_str(), &hash[..7], "brakes"] {
        let said = bench.wb(&["rm", given]);
        names_wb_plan(&said, "wb rm", given);
        assert!(!said.out.contains("It writes:"), "{}: {}", given, said.out);
        assert_eq!(bench.written(), before, "wb rm {} wrote", given);
    }
}

#[test]
fn test_WB_JOB_289_no_command_writes_a_ref_under_refs_watchbill_jobs() {
    let bench = bench();
    let file = bench.log.path.join("job.txt");
    fs::write(&file, OTHER).unwrap();
    bench.editor("echo more >> \"$1\"\n");

    // Each way a job was taken in, edited or taken out before #655, and each way a plan takes one in now.
    let _ = bench.add(&["-m", TEXT.trim_end(), "--name", "brakes"], "");
    let _ = bench.add(&["-F", file.to_str().unwrap()], "");
    let _ = bench.add(&["--from", "github", "14"], "");
    let _ = bench.wb(&["add", "-e", "brakes"]);
    let _ = bench.wb(&["rm", "brakes"]);
    bench.taken_in("doors", MORE, &[]);
    let _ = bench.plan(&["-b", "doors", "-m", TEXT.trim_end()]);
    let _ = bench.wb(&["status"]);

    assert_eq!(
        bench.git(&["for-each-ref", "--format=%(refname)", JOBS]),
        "",
        "a ref was written under {}",
        JOBS
    );
}

/// The ref names of the jobs of `job_of_before(TEXT, Some("brakes"))`: by its hash and by its name.
fn refs_of_before(hash: &str) -> [String; 2] {
    [format!("{}{}", JOBS, hash), format!("{}brakes", JOBS)]
}

#[test]
fn test_WB_STATUS_379_a_ref_under_refs_watchbill_jobs_is_not_read_says_how_to_move_it_into_a_plan_and_nothing_is_written(
) {
    let bench = bench();
    let hash = bench.job_of_before(TEXT, Some("brakes"));
    let before = bench.written();

    let said = bench.wb(&["status"]);

    // Listed under Not read, as a ref of 0.12.0 is, and so ended with 1.
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.out.contains("Not read:\n"), "{}", said.out);
    assert!(!said.out.contains("Jobs not planned"), "{}", said.out);
    // Each is one line there, and why is said by the forms with no Not read (WB-CMD-420).
    let said = bench.wb(&["status", "--porcelain"]);
    // One line for each ref says how to move it into a plan: take its text in with `wb plan -b`, then delete the ref.
    for full in refs_of_before(&hash) {
        assert!(
            said.err.lines().any(|line| line.contains(&full)
                && line.contains("wb plan -b")
                && line.contains(&format!("git update-ref -d {}", full))),
            "{}: {}",
            full,
            said.err
        );
    }
    for flag in ["-s", "--porcelain"] {
        let short = bench.wb(&["status", flag]);
        assert!(
            !short.out.lines().any(|line| line.starts_with("J ")),
            "{}: {}",
            flag,
            short.out
        );
    }
    assert_eq!(bench.written(), before, "wb status wrote");
}

#[test]
fn test_WB_STATUS_380_a_ref_under_refs_watchbill_jobs_is_a_line_of_kind_ref_whose_not_read_says_how_to_move_it() {
    let bench = bench();
    let hash = bench.job_of_before(TEXT, Some("brakes"));
    let before = bench.written();

    let said = bench.wb(&["status", "--format", "json"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let lines = common::json::lines(&said.out);
    for full in refs_of_before(&hash) {
        let line = lines
            .iter()
            .find(|line| line.at("kind").as_str() == Some("ref") && line.at("ref").as_str() == Some(full.as_str()))
            .unwrap_or_else(|| panic!("no line of kind ref for {}: {}", full, said.out));
        assert_eq!(line.keys(), ["format", "kind", "ref", "not_read"], "{}", said.out);
        let why = line.at("not_read").as_str().unwrap_or("");
        assert!(why.contains("wb plan -b"), "{}: {}", full, why);
        assert!(
            why.contains(&format!("git update-ref -d {}", full)),
            "{}: {}",
            full,
            why
        );
    }
    assert_eq!(bench.written(), before, "wb status --format json wrote");
}

#[test]
fn test_WB_STATUS_381_status_format_json_with_a_ref_under_refs_watchbill_jobs_has_no_line_of_kind_job() {
    let bench = bench();
    bench.job_of_before(TEXT, Some("brakes"));
    bench.job_of_before(OTHER, None);

    let said = bench.wb(&["status", "--format", "json"]);

    let lines = common::json::lines(&said.out);
    assert_eq!(lines[0].at("kind").as_str(), Some("repository"), "{}", said.out);
    for line in &lines {
        assert_eq!(
            line.at("format"),
            &common::json::Json::Num("1".to_string()),
            "{}",
            said.out
        );
        assert_ne!(line.at("kind").as_str(), Some("job"), "{}", said.out);
    }
}

/// The line on standard error of `wb status` that names the whole refname `full`.
fn line_of<'a>(said: &'a Said, full: &str) -> &'a str {
    said.err
        .lines()
        .find(|line| line.contains(&format!("{} ", full)) || line.ends_with(full))
        .unwrap_or_else(|| panic!("no line names {}: {}", full, said.err))
}

#[test]
fn test_WB_STATUS_384_a_ref_under_refs_watchbill_jobs_whose_text_is_a_job_of_a_plan_says_so_and_only_to_delete_the_ref()
{
    let bench = bench();
    // A job of `wb add`, then planned by `wb plan <job>` before #655: its text is a job of the plan already.
    let hash = bench.job_of_before(TEXT, Some("brakes"));
    bench.taken_in_file("doors", TEXT);
    let plan = bench.plan_hash("doors");
    let before = bench.written();

    let said = bench.wb(&["status", "--porcelain"]);
    let json = bench.wb(&["status", "--format", "json"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let lines = common::json::lines(&json.out);
    for full in refs_of_before(&hash) {
        let line = line_of(&said, &full).to_string();
        let ref_line = lines
            .iter()
            .find(|line| line.at("kind").as_str() == Some("ref") && line.at("ref").as_str() == Some(full.as_str()))
            .unwrap_or_else(|| panic!("no line of kind ref for {}: {}", full, json.out));
        let why = ref_line.at("not_read").as_str().unwrap_or("").to_string();
        for words in [line, why] {
            assert!(words.contains(&hash[..12]), "{}: {}", full, words);
            assert!(words.contains(&plan[..12]), "{}: {}", full, words);
            assert!(words.contains("already"), "{}: {}", full, words);
            assert!(
                words.contains(&format!("git update-ref -d {}", full)),
                "{}: {}",
                full,
                words
            );
            assert!(!words.contains("wb plan -b"), "{}: {}", full, words);
            assert!(!words.contains("git cat-file"), "{}: {}", full, words);
        }
    }
    assert_eq!(bench.written(), before, "wb status wrote");
}

#[test]
fn test_WB_STATUS_385_a_ref_under_refs_watchbill_jobs_taken_out_by_wb_rm_says_so_and_only_to_delete_the_ref() {
    let bench = bench();
    let hash = bench.job_of_before(TEXT, Some("brakes"));
    bench.taken_out_before(&hash);
    let before = bench.written();

    let said = bench.wb(&["status", "--porcelain"]);
    let json = bench.wb(&["status", "--format", "json"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let lines = common::json::lines(&json.out);
    for full in refs_of_before(&hash) {
        let line = line_of(&said, &full).to_string();
        let ref_line = lines
            .iter()
            .find(|line| line.at("kind").as_str() == Some("ref") && line.at("ref").as_str() == Some(full.as_str()))
            .unwrap_or_else(|| panic!("no line of kind ref for {}: {}", full, json.out));
        let why = ref_line.at("not_read").as_str().unwrap_or("").to_string();
        for words in [line, why] {
            assert!(words.contains("taken out"), "{}: {}", full, words);
            assert!(
                words.contains(&format!("git update-ref -d {}", full)),
                "{}: {}",
                full,
                words
            );
            assert!(!words.contains("wb plan -b"), "{}: {}", full, words);
            assert!(!words.contains("git cat-file"), "{}: {}", full, words);
        }
    }
    assert_eq!(bench.written(), before, "wb status wrote");
}

#[test]
fn test_WB_STATUS_386_a_ref_under_refs_watchbill_jobs_in_no_plan_names_its_source_and_level_or_its_from() {
    let bench = bench();
    let given = bench.job_of_before_with(TEXT, None, "ticket-14", None, "public", true);
    let issue = bench.job_of_before_with(OTHER, None, "github 14", Some("github 14"), "confidential", true);
    let plain = bench.job_of_before(MORE, None);
    let before = bench.written();

    let said = bench.wb(&["status", "--porcelain"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let given_line = line_of(&said, &format!("{}{}", JOBS, given));
    assert!(
        given_line.contains("wb plan -b <plan> -F <file> --source ticket-14 --level public"),
        "{}",
        given_line
    );
    let issue_line = line_of(&said, &format!("{}{}", JOBS, issue));
    assert!(
        issue_line.contains("wb plan -b <plan> --from github 14 --level confidential"),
        "{}",
        issue_line
    );
    assert!(!issue_line.contains("--source"), "{}", issue_line);
    assert!(!issue_line.contains("git cat-file"), "{}", issue_line);
    let plain_line = line_of(&said, &format!("{}{}", JOBS, plain));
    assert!(
        plain_line.contains("wb plan -b <plan> -F <file> --level internal"),
        "{}",
        plain_line
    );
    assert!(!plain_line.contains("--source"), "{}", plain_line);
    for (hash, line) in [(&given, given_line), (&issue, issue_line), (&plain, plain_line)] {
        assert!(
            line.contains(&format!("git update-ref -d {}{}", JOBS, hash)),
            "{}",
            line
        );
    }
    assert_eq!(bench.written(), before, "wb status wrote");
}

#[test]
fn test_WB_STATUS_386_a_ref_under_refs_watchbill_jobs_whose_text_was_not_kept_says_to_give_it_again() {
    let bench = bench();
    let hash = bench.job_of_before_with(TEXT, None, "none", None, "internal", false);
    let before = bench.written();

    let said = bench.wb(&["status", "--porcelain"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    let full = format!("{}{}", JOBS, hash);
    let line = line_of(&said, &full);
    assert!(line.contains("not kept"), "{}", line);
    assert!(!line.contains("git cat-file"), "{}", line);
    assert!(line.contains("wb plan -b <plan>"), "{}", line);
    assert!(line.contains(&format!("git update-ref -d {}", full)), "{}", line);
    assert_eq!(bench.written(), before, "wb status wrote");
}

#[test]
fn test_WB_JOB_291_add_and_rm_say_gone_once_and_wb_help_of_them_says_the_same_line_with_2() {
    let bench = bench();
    let before = bench.written();
    for command in ["add", "rm"] {
        let used = bench.wb(&[command, "-m", "x"]);
        let first = used.err.lines().next().unwrap_or("").to_string();
        assert_eq!(used.code, 2, "{}{}", used.out, used.err);
        assert!(
            first.starts_with(&format!("wb {}: gone since 0.14.0 (#655): ", command)),
            "{}",
            first
        );
        assert!(first.contains("wb plan -b"), "{}", first);

        let help = bench.wb(&["help", command]);
        assert_eq!(help.code, 2, "{}{}", help.out, help.err);
        assert_eq!(help.out, "", "{}", help.out);
        assert_eq!(help.err.lines().next().unwrap_or(""), first, "{}", help.err);
    }
    assert_eq!(bench.written(), before, "wb wrote");
}

// ---- #766: what `wb plan -b` says names the plan, and the job's hash only with -v ----

/// The one line of `wb plan -b` that says what it wrote.
fn wrote_line(said: &Said) -> String {
    let lines: Vec<&str> = said.out.lines().filter(|line| line.starts_with("plan ")).collect();
    assert_eq!(lines.len(), 1, "not one line says what was written: {}", said.out);
    lines[0].to_string()
}

/// Whether `line` holds `word` as a word of its own, apart from the punctuation around it, as a person copies it.
fn holds_word(line: &str, word: &str) -> bool {
    line.split_whitespace()
        .any(|found| found.trim_matches(|c: char| !c.is_ascii_alphanumeric()) == word)
}

#[test]
fn test_WB_JOB_303_the_line_that_says_what_plan_b_wrote_holds_the_plans_name_and_its_first_12_hex_digits() {
    let bench = bench();

    // A new plan, a job added to it, and a second intake of its first job; the last plan is of a tracker's text.
    for args in [
        &["-b", "10-branch-word", "-m", TEXT.trim_end()][..],
        &["-b", "10-branch-word", "-m", OTHER.trim_end()],
        &["-b", "10-branch-word", "-m", TEXT.trim_end(), "--source", "brake.md:42"],
        &["-b", "11-keys", "--from", "github", "10"],
    ] {
        let said = bench.plan(args);

        ok(&said);
        let plan = bench.plan_hash(args[1]);
        let line = wrote_line(&said);
        assert!(holds_word(&line, args[1]), "{:?}: no name in: {}", args, line);
        assert!(
            holds_word(&line, &plan[..12]),
            "{:?}: no {} in: {}",
            args,
            &plan[..12],
            line
        );
    }
}

#[test]
fn test_WB_JOB_304_plan_b_prints_the_hash_of_the_job_only_with_v() {
    let tracker = "The text of issue 10.\n";
    let takes: [(&[&str], &str); 4] = [
        (&["-b", "brakes", "-m", TEXT.trim_end()], TEXT),
        (&["-b", "brakes", "-m", OTHER.trim_end()], OTHER),
        // A second intake of the first job.
        (
            &["-b", "brakes", "-m", TEXT.trim_end(), "--source", "brake.md:42"],
            TEXT,
        ),
        (&["-b", "issue", "--from", "github", "10"], tracker),
    ];
    for flag in [None, Some("-v"), Some("--verbose")] {
        let bench = bench();
        for (args, text) in takes {
            let mut args = args.to_vec();
            args.extend(flag);

            let said = bench.plan(&args);

            ok(&said);
            let hash = bench.hash_of(text);
            let all = format!("{}{}", said.out, said.err);
            match flag {
                None => assert!(!all.contains(&hash[..7]), "{:?}: the job {}: {}", args, hash, all),
                Some(_) => assert!(said.out.contains(&hash), "{:?}: no job {}: {}", args, hash, all),
            }
        }
    }
}

#[test]
fn test_WB_JOB_304_v_is_taken_once_and_with_b_alone_and_q_leaves_out_what_it_adds() {
    let bench = bench();
    let text = TEXT.trim_end();

    for (args, why) in [
        (&["-b", "brakes", "-m", text, "-v", "-v"][..], "'-v' is given twice"),
        (
            &["-b", "brakes", "-m", text, "-v", "--verbose"],
            "'-v' and '--verbose' are both given",
        ),
        (&["-m", text, "-v"], "'-v' is not known"),
        (&["-v", "list"], "'-v' is not known"),
    ] {
        let said = bench.plan(args);
        assert_eq!(said.code, 2, "{:?}: {}", args, said.err);
        assert!(said.err.contains(why), "{:?}: {}", args, said.err);
    }

    let said = bench.plan(&["-b", "brakes", "-m", text, "-v", "-q"]);

    ok(&said);
    assert!(!said.out.contains(&bench.hash_of(TEXT)[..7]), "{}", said.out);
}

// ---- #733: a second intake of a job in the one line of `wb plan -b` ----

#[test]
fn test_WB_CMD_419_plan_b_of_a_text_the_plan_holds_already_says_so_in_its_one_line() {
    let bench = bench();
    ok(&bench.plan(&["-b", "brakes", "-m", TEXT.trim_end()]));

    let said = bench.plan(&["-b", "brakes", "-m", TEXT.trim_end(), "--source", "brake.md:42"]);

    ok(&said);
    assert_eq!(
        said.out.lines().next(),
        Some(
            format!(
                "plan brakes ({}): 1 job, from brake.md:42, already a job of it, pushed",
                &bench.plan_hash("brakes")[..12]
            )
            .as_str()
        ),
        "{}",
        said.out
    );
}
