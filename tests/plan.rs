//! `wb plan -b <plan>` with a text (#520, #655, docs/revision.md point 15): a job is taken into a plan. `wb add` took a
//! job in until 0.14.0, into a store of its own under `refs/watchbill/jobs/` (#364), and `wb plan add` before it until
//! 0.13.0 (#234, #290). Since #655 the text, its level and its source are read by `wb plan -b`, which holds the rows of
//! `wb add` that are about them; the store of jobs is gone.
//!
//! The command is run in the test process, through `watchbill::plan_on`, with the organisation's file of the test. The
//! patterns of `watchbill.yml` are stand-ins that write what they were given in a folder of the test, and `origin` is an
//! address that only `ssh.sh` serves, which writes `network`: nothing reaches the network. `wb init` and `wb upgrade`
//! are run as the program.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FETCH: &str = "+refs/watchbill/plans/*:refs/watchbill/plans/*";
const TEXT: &str = "The brakes hold the train on a slope of 4 %.\n";

struct Bench {
    repo: Folder,
    log: Folder,
    org: PathBuf,
    _org_folder: Folder,
}

/// What `wb plan` ended with and printed.
struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Bench {
    fn at(&self, name: &str) -> PathBuf {
        self.log.path.join(name)
    }

    /// What the stand-ins were run with, one line for each run, in order.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.at("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// `wb plan -b <name>` with the words after the name: a text taken into the plan of that name (#655).
    fn plan(&self, name: &str, args: &[&str]) -> Ran {
        let mut words = vec![OsString::from("-b"), OsString::from(name)];
        words.extend(args.iter().map(OsString::from));
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = watchbill::plan_on(&words, &self.repo.path, &self.org, &mut out, &mut err);
        Ran {
            code,
            out: text(&out),
            err: text(&err),
        }
    }

    /// A file of the log folder that holds `TEXT`, for `-F`: `wb plan` reads no standard input.
    fn file(&self) -> String {
        let path = self.at("job.txt");
        fs::write(&path, TEXT).unwrap();
        path.to_str().unwrap().to_string()
    }

    /// The ref of the one plan there is.
    fn plan_ref(&self) -> String {
        let refs = self.refs();
        let plans: Vec<&str> = refs
            .lines()
            .filter(|line| line.starts_with("refs/watchbill/plans/"))
            .collect();
        assert_eq!(plans.len(), 1, "{}", refs);
        plans[0].to_string()
    }

    /// The hashes of the jobs of the one plan there is, one to a line.
    fn jobs(&self) -> String {
        self.git(&["ls-tree", "--name-only", &format!("{}:jobs", self.plan_ref())])
    }

    /// What `wb plan show` prints of the one plan there is.
    fn shown(&self) -> String {
        let plan = self.plan_ref().trim_start_matches("refs/watchbill/plans/").to_string();
        let run = wb(&self.repo.path, &["plan", "show", &plan], "");
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        text(&run.stdout)
    }

    /// Replaces a line of `watchbill.yml` that starts with `key:`, or takes it out when `line` is empty, and commits it.
    fn set(&self, key: &str, line: &str) {
        let yml = read(&config(&self.repo.path));
        let mut kept: Vec<String> = yml
            .lines()
            .filter(|l| !l.starts_with(&format!("{}:", key)))
            .map(str::to_string)
            .collect();
        if !line.is_empty() {
            kept.push(line.to_string());
        }
        fs::write(config(&self.repo.path), format!("{}\n", kept.join("\n"))).unwrap();
        git(&self.repo.path, &["add", "--", ".watchbill"]);
        git(&self.repo.path, &["commit", "-q", "-m", "watchbill.yml"]);
    }

    /// What git prints, as text.
    fn git(&self, args: &[&str]) -> String {
        git_text(&self.repo.path, args)
    }

    /// Whether git ends with 0.
    fn git_ok(&self, args: &[&str]) -> bool {
        Command::new("git")
            .arg("-C")
            .arg(&self.repo.path)
            .args(args)
            .env_clear()
            .envs(env())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    }

    /// The refs under `refs/watchbill/`, one to a line.
    fn refs(&self) -> String {
        self.git(&["for-each-ref", "--format=%(refname)", "refs/watchbill/"])
    }

    /// The hash git gives a text as a blob.
    fn hash_of(&self, text: &str) -> String {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(&self.repo.path)
            .args(["hash-object", "--stdin"])
            .env_clear()
            .envs(env())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout)
            .unwrap()
            .trim()
            .to_string()
    }

    /// The commit of the plan of 0.12.0 of a name.
    fn plan_commit_of(&self, name: &str) -> String {
        self.git(&["rev-parse", &format!("refs/watchbill/{}", name)])
            .trim()
            .to_string()
    }
}

fn git_text(folder: &Path, args: &[&str]) -> String {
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
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

const ORG: &str = "levels: [public, internal, confidential]
runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
    planner:
      up_to: internal
      model: claude-opus-5-5
      effort: high
    start: ['{log}/start.sh', '{model}', '{effort}', '{prompt}']
    reach: []
default: stand-in
";

/// A repository set up by `wb init --yes` and committed, at the level `internal`, with the tracker `github`, every
/// pattern a stand-in, and `issue_text` printing `The text of issue <n>.`; the organisation's file of `ORG` with `extra`.
fn bench_with(extra: &str) -> Bench {
    let repo = repository(Some("ssh://example.invalid/brakes/controller.git"));
    let log = folder_named("log");
    let l = log.path.to_str().unwrap().to_string();
    let at = |name: &str| format!("{}/{}", l, name);
    script(
        &log.path.join("call.sh"),
        &format!("echo \"$*\" >> {l}/calls\nexit 0\n"),
    );
    script(
        &log.path.join("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\necho \"The text of issue $1.\"\nexit 0\n"),
    );
    script(
        &log.path.join("start.sh"),
        &format!("echo start >> {l}/calls\nexit 0\n"),
    );
    script(&log.path.join("ssh.sh"), &format!("echo ssh >> {l}/network\nexit 1\n"));
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    git(&repo.path, &["config", "core.sshCommand", &at("ssh.sh")]);
    // Since #790 `wb plan -b` and `wb plan remove` push the plan's ref: a bare `origin` beside the checkout takes the
    // push, and the fetch address stays one no test reaches.
    push_beside(&repo.path);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let yml: String = read(&config(&repo.path))
        .lines()
        .filter(|line| !line.starts_with("tracker:"))
        .map(|line| format!("{}\n", line))
        .collect();
    let mut yml = yml;
    for line in [
        format!("issue_comment: '{} post {{issue}}'", at("call.sh")),
        format!("issue_comments: '{} comments {{issue}}'", at("call.sh")),
        format!("change_comment: '{} post {{change}}'", at("call.sh")),
        format!("change_comments: '{} comments {{change}}'", at("call.sh")),
        format!("change_of_branch: '{} changes {{branch}}'", at("call.sh")),
        format!("issue_address: '{} address {{issue}}'", at("call.sh")),
        format!("issue_comment_bodies: '{} bodies {{issue}}'", at("call.sh")),
        format!("issue_text: '{} {{issue}}'", at("text.sh")),
        "tracker: github".to_string(),
        "confidentiality: internal".to_string(),
    ] {
        yml.push_str(&format!("{}\n", line));
    }
    fs::write(config(&repo.path), yml).unwrap();
    git(&repo.path, &["add", "--", ".gitignore", ".watchbill"]);
    git(&repo.path, &["commit", "-q", "-m", "Watchbill"]);
    // Since #327 a commit of `wb plan -b` is signed by a key that `.watchbill/signers` of the default branch holds
    // with `accept`: Ada's key of the test, and her line.
    signing(&repo.path);
    let org_folder = folder_named("org");
    let org = org_folder.path.join("organisation.yml");
    fs::write(&org, format!("{}{}", ORG.replace("{log}", &l), extra)).unwrap();
    Bench {
        repo,
        log,
        org,
        _org_folder: org_folder,
    }
}

fn bench() -> Bench {
    bench_with("")
}

fn ok(ran: &Ran) {
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
}

/// Refused with 1, as a limit, and nothing under `refs/watchbill/`.
fn refused(bench: &Bench, ran: &Ran) {
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    assert!(ran.err.contains("wb plan: limit: "), "{}", ran.err);
    assert_eq!(bench.refs(), "", "a ref was written");
}

// ---- WB-JOB-4: -F <file> and -m give the same hash ----

#[test]
fn test_WB_JOB_4_a_file_and_a_message_give_the_same_hash() {
    let bench = bench();
    let file = bench.file();

    let by_file = bench.plan("97", &["-F", &file]);
    let by_message = bench.plan("97", &["-m", TEXT.trim_end()]);

    let hash = bench.hash_of(TEXT);
    // One job of the one hash: the message is the text taken in by the file.
    ok(&by_file);
    ok(&by_message);
    assert!(by_message.out.contains(&hash[..12]), "{}", by_message.out);
    assert!(by_message.out.contains("already"), "{}", by_message.out);
    assert_eq!(bench.jobs(), format!("{}\n", hash));
}

#[test]
fn test_WB_JOB_4_a_file_is_read_from_the_folder_wb_runs_in() {
    let bench = bench();
    fs::write(bench.repo.path.join("job.txt"), TEXT).unwrap();

    ok(&bench.plan("97", &["--file=job.txt"]));

    assert_eq!(bench.git(&["cat-file", "-p", &bench.hash_of(TEXT)]), TEXT);
    assert_eq!(bench.jobs(), format!("{}\n", bench.hash_of(TEXT)));
}

/// `wb` run as a child, as a person runs it, under a cap of 1 GiB of memory and for at most `seconds`, with `input` as
/// its standard input: a `wb` that hangs or reads without end fails the test and does not take the machine.
fn wb_child(folder: &Path, args: &[&str], input: Stdio, seconds: u64) -> std::process::Output {
    let child = Command::new("prlimit")
        .arg("--as=1073741824")
        .arg("--")
        .arg(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("wb could not be started");
    let id = child.id();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(child.wait_with_output());
    });
    match receive.recv_timeout(std::time::Duration::from_secs(seconds)) {
        Ok(done) => done.expect("wb could not be waited for"),
        Err(_) => {
            // Only the child this test started is ended.
            let _ = Command::new("kill").args(["-9", &id.to_string()]).status();
            panic!("wb {:?} did not end within {} seconds", args, seconds);
        }
    }
}

#[test]
fn test_WB_JOB_4_a_fifo_a_device_or_a_folder_as_the_file_is_refused_with_1_and_not_waited_on() {
    let bench = bench();
    let fifo = bench.log.path.join("job.fifo");
    assert!(Command::new("mkfifo").arg(&fifo).status().unwrap().success());
    let folder = bench.log.path.join("a-folder");
    fs::create_dir(&folder).unwrap();

    for path in [
        fifo.to_str().unwrap(),
        "/dev/zero",
        "/dev/null",
        folder.to_str().unwrap(),
    ] {
        let run = wb_child(&bench.repo.path, &["plan", "-b", "97", "-F", path], Stdio::null(), 20);

        assert_eq!(code(&run), Some(1), "{}: {}", path, text(&run.stderr));
        let err = text(&run.stderr);
        assert!(
            err.contains("wb plan: limit: ") && err.contains("not a plain file"),
            "{}: {}",
            path,
            err
        );
    }
    assert_eq!(bench.refs(), "");
}

#[test]
fn test_WB_JOB_4_a_text_that_is_empty_not_utf_8_or_over_1_mib_is_refused_with_1() {
    let bench = bench();
    let at = |name: &str| bench.log.path.join(name).to_str().unwrap().to_string();
    fs::write(at("big.txt"), vec![b'a'; 1024 * 1024 + 1]).unwrap();
    fs::write(at("blank.txt"), " \n\t\n\n").unwrap();
    fs::write(at("bad.txt"), b"The brakes \xff hold.\n").unwrap();
    let (big, blank, bad) = (at("big.txt"), at("blank.txt"), at("bad.txt"));
    // `-F -`, standard input, is used wrongly since #655: `wb plan` reads no standard input.
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["-F", &big], "over 1 MiB"),
        (vec!["-F", &blank], "empty"),
        (vec!["-m", "  ", "-m", "\n"], "empty"),
        (vec!["-F", &bad], "not UTF-8"),
    ];

    for (words, said) in cases {
        let mut args = vec!["plan", "-b", "97"];
        args.extend(&words);
        let run = wb_child(&bench.repo.path, &args, Stdio::null(), 20);

        assert_eq!(code(&run), Some(1), "{:?}: {}", words, text(&run.stderr));
        let err = text(&run.stderr);
        assert!(
            err.contains("wb plan: limit: ") && err.contains(said),
            "{:?}: {}",
            words,
            err
        );
    }
    assert_eq!(bench.refs(), "");
}

// ---- WB-JOB-5: exactly one way of giving the text ----

#[test]
fn test_WB_JOB_5_none_or_two_of_the_ways_of_giving_the_text_end_with_2_and_write_nothing() {
    let bench = bench();
    let file = bench.file();
    let file = file.as_str();
    let cases: [&[&str]; 6] = [
        &[],
        &["-F", file, "-m", "Brakes."],
        &["-F", file, "--from", "github", "54"],
        &["-m", "Brakes.", "--from", "github", "54"],
        &["-F", file, "-F", file],
        &["--from", "github", "54", "--from", "github", "55"],
    ];

    for args in cases {
        let ran = bench.plan("97", args);
        assert_eq!(ran.code, 2, "{:?}: {}{}", args, ran.out, ran.err);
        assert!(
            ran.err.contains("-F") && ran.err.contains("-m") && ran.err.contains("--from"),
            "{:?}: {}",
            args,
            ran.err
        );
    }
    assert_eq!(bench.refs(), "");
    assert_eq!(bench.calls(), Vec::<String>::new());
}

// ---- WB-JOB-7: the same text into the same plan again ----

#[test]
fn test_WB_JOB_7_the_same_text_into_the_same_plan_again_writes_no_commit_and_ends_with_0() {
    let bench = bench();
    let file = bench.file();
    ok(&bench.plan("97", &["-F", &file]));
    let first = bench.git(&["rev-parse", &bench.plan_ref()]);

    let ran = bench.plan("97", &["-F", &file]);

    ok(&ran);
    assert_eq!(bench.git(&["rev-parse", &bench.plan_ref()]), first);
    assert!(ran.out.contains("Nothing written"), "{}", ran.out);
}

// ---- WB-JOB-11: the level ----

#[test]
fn test_WB_JOB_11_a_level_above_the_repositorys_ends_with_1_and_writes_nothing() {
    let bench = bench();
    let file = bench.file();

    let ran = bench.plan("97", &["-F", &file, "--level", "confidential"]);

    refused(&bench, &ran);
    assert!(
        ran.err.contains("confidential") && ran.err.contains("internal"),
        "{}",
        ran.err
    );
    assert!(
        !bench.git_ok(&["cat-file", "-e", &bench.hash_of(TEXT)]),
        "the blob was written"
    );
}

#[test]
fn test_WB_JOB_11_a_level_not_on_the_organisations_list_ends_with_1() {
    let bench = bench();
    let file = bench.file();

    let ran = bench.plan("97", &["-F", &file, "--level", "secret"]);

    refused(&bench, &ran);
    assert!(ran.err.contains("secret"), "{}", ran.err);
}

#[test]
fn test_WB_JOB_11_a_level_at_or_below_the_repositorys_is_written() {
    let bench = bench();
    let file = bench.file();

    ok(&bench.plan("97", &["-F", &file, "--level", "public"]));

    let shown = bench.shown();
    let job = shown
        .lines()
        .find(|line| line.starts_with("job 1: "))
        .unwrap_or_else(|| panic!("{}", shown));
    assert!(job.contains("  level public  "), "{}", shown);
}

#[test]
fn test_WB_JOB_11_with_no_organisations_file_it_ends_with_1_and_names_the_file() {
    let bench = bench();
    fs::remove_file(&bench.org).unwrap();
    let file = bench.file();

    let ran = bench.plan("97", &["-F", &file]);

    refused(&bench, &ran);
    assert!(ran.err.contains(bench.org.to_str().unwrap()), "{}", ran.err);
}

// ---- WB-JOB-256 and 257, which replace WB-JOB-12 and 13: only the hash ----

// `--hash-only` and the key `jobs: hash_only` are refused by name, each saying that a text that must not be kept is
// written as a pointer job (WB-JOB-256, WB-JOB-257): the refusal names the one or the other. This was the test of
// WB-JOB-12, which WB-JOB-256 replaces (#520).
#[test]
fn test_WB_JOB_256_hash_only_with_no_leave_or_the_key_refused_ends_with_1_and_writes_nothing() {
    for extra in ["", "jobs:\n  hash_only: refused\n"] {
        let bench = bench_with(extra);
        let file = bench.file();

        let ran = bench.plan("97", &["-F", &file, "--hash-only"]);

        refused(&bench, &ran);
        assert!(
            ran.err.contains("hash_only") || ran.err.contains("--hash-only"),
            "{}",
            ran.err
        );
        assert!(ran.err.contains("pointer job"), "{}", ran.err);
        assert!(
            !bench.git_ok(&["cat-file", "-e", &bench.hash_of(TEXT)]),
            "the blob was written"
        );
    }
}

// WB-JOB-13 held while the organisation's file could allow `--hash-only`. Since #520 that leave is refused, and the same
// words, with the leave, are refused with 1 and write no blob and no plan (WB-JOB-257).
#[test]
fn test_WB_JOB_257_hash_only_with_the_leave_of_before_is_refused_and_writes_no_blob_and_no_job() {
    let bench = bench_with("jobs:\n  hash_only: allowed\n");
    let file = bench.file();

    let ran = bench.plan(
        "97",
        &[
            "-F",
            &file,
            "--hash-only",
            "--source",
            "https://tracker.example.org/issues/97",
        ],
    );

    refused(&bench, &ran);
    assert!(ran.err.contains("hash_only"), "{}", ran.err);
    assert!(ran.err.contains("pointer job"), "{}", ran.err);
    assert!(
        !bench.git_ok(&["cat-file", "-e", &bench.hash_of(TEXT)]),
        "the blob of the text was written"
    );
}

// ---- WB-JOB-14: it says what it will write first ----

#[test]
fn test_WB_JOB_14_it_says_the_blob_the_commit_and_the_ref_before_it_writes_them() {
    let bench = bench();
    let file = bench.file();

    let ran = bench.plan("97", &["-F", &file, "-v"]);

    ok(&ran);
    let hash = bench.hash_of(TEXT);
    let said = ran.out.find(&hash).unwrap_or_else(|| panic!("{}", ran.out));
    let commit = ran.out.find("a commit").unwrap_or_else(|| panic!("{}", ran.out));
    let wrote = ran
        .out
        .find(&format!("Wrote {}", bench.plan_ref()))
        .unwrap_or_else(|| panic!("{}", ran.out));
    assert!(said < wrote && commit < wrote, "{}", ran.out);
    assert!(
        ran.out.contains(bench.git(&["rev-parse", &bench.plan_ref()]).trim()),
        "{}",
        ran.out
    );
}

#[test]
fn test_WB_JOB_14_a_write_that_fails_was_said_first_and_ends_with_1() {
    let bench = bench();
    ok(&bench.plan("97", &["-m", "The brakes hold."]));
    let plan = bench.plan_ref();
    let before = bench.git(&["rev-parse", &plan]);
    // A lock of the ref that git keeps: `update-ref` cannot take it.
    fs::write(bench.repo.path.join(".git").join(format!("{}.lock", plan)), "").unwrap();
    let file = bench.file();

    // With -v since #733 (WB-CMD-419): by default nothing is said before the write.
    let ran = bench.plan("97", &["-F", &file, "-v"]);

    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    assert!(ran.err.contains("limit: "), "{}", ran.err);
    assert!(ran.out.contains(&plan), "{}", ran.out);
    assert_eq!(bench.git(&["rev-parse", &plan]), before);
}

// ---- WB-JOB-15 and 16: no network, no prompt, no session ----

#[test]
fn test_WB_JOB_15_it_asks_nothing_of_the_network_and_runs_no_pattern() {
    let bench = bench();
    let file = bench.file();

    ok(&bench.plan("97", &["-F", &file]));
    ok(&bench.plan("97", &["-m", "More."]));

    assert!(!bench.at("network").exists(), "git asked origin");
    assert_eq!(bench.calls(), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_16_it_only_queues_the_job_no_prompt_is_run_and_no_session_started() {
    let bench = bench();
    let file = bench.file();

    let ran = bench.plan("97", &["-F", &file]);

    ok(&ran);
    assert!(!bench.calls().iter().any(|call| call == "start"), "{:?}", bench.calls());
    // The prompt of no role is printed.
    assert!(
        !ran.out.contains("{plan}") && !ran.out.contains("# The planner"),
        "{}",
        ran.out
    );
    // Nothing of the working tree changed: no plan's file, no view.
    assert_eq!(bench.git(&["status", "--porcelain"]), "");
}

// ---- WB-JOB-17 to 19: the fetch line ----

fn fetch_lines(folder: &Path) -> Vec<String> {
    git_text(folder, &["config", "--get-all", "remote.origin.fetch"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_JOB_17_init_adds_the_fetch_line_of_the_jobs_to_origin_and_says_so_first() {
    let repo = repository(Some("https://github.com/acme/brake-controller.git"));

    let run = wb(&repo.path, &["init", "--yes"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        fetch_lines(&repo.path).contains(&FETCH.to_string()),
        "{:?}",
        fetch_lines(&repo.path)
    );
    let out = text(&run.stdout);
    let said = out.find(FETCH).unwrap_or_else(|| panic!("{}", out));
    assert!(said < out.find("Wrote ").unwrap(), "{}", out);
}

#[test]
fn test_WB_JOB_17_init_with_no_origin_writes_no_fetch_line() {
    let repo = repository(None);

    let run = wb(&repo.path, &["init", "--yes"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(git_text(&repo.path, &["config", "--get-regexp", "^remote\\."]), "");
}

/// A repository with `origin`, set up by `wb init --yes` and committed, with a git identity.
fn set_up() -> Folder {
    let folder = repository(Some("https://github.com/acme/brake-controller.git"));
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    git(&folder.path, &["add", "--all", "--", ".gitignore", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Watchbill"]);
    folder
}

#[test]
fn test_WB_JOB_18_upgrade_adds_the_fetch_line_where_it_is_missing_and_says_so_first() {
    let folder = set_up();
    git(
        &folder.path,
        &["config", "--unset-all", "remote.origin.fetch", "watchbill"],
    );
    assert!(!fetch_lines(&folder.path).contains(&FETCH.to_string()));

    let dry = wb(&folder.path, &["upgrade", "--dry-run"], "");
    assert_eq!(code(&dry), Some(0), "{}{}", text(&dry.stdout), text(&dry.stderr));
    assert!(text(&dry.stdout).contains(FETCH), "{}", text(&dry.stdout));
    assert!(
        !fetch_lines(&folder.path).contains(&FETCH.to_string()),
        "--dry-run wrote the line"
    );

    let run = wb(&folder.path, &["upgrade"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    assert!(
        out.find(FETCH).unwrap_or_else(|| panic!("{}", out)) < out.find("Written").unwrap_or_else(|| panic!("{}", out)),
        "{}",
        out
    );
    assert_eq!(
        fetch_lines(&folder.path).iter().filter(|line| *line == FETCH).count(),
        1
    );
    // The line of the branches is kept.
    assert!(
        fetch_lines(&folder.path).contains(&"+refs/heads/*:refs/remotes/origin/*".to_string()),
        "{:?}",
        fetch_lines(&folder.path)
    );
}

#[test]
fn test_WB_JOB_19_upgrade_leaves_the_fetch_line_where_it_is_there() {
    let folder = set_up();

    let run = wb(&folder.path, &["upgrade"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(text(&run.stdout).contains("Nothing to do"), "{}", text(&run.stdout));
    assert_eq!(
        fetch_lines(&folder.path).iter().filter(|line| *line == FETCH).count(),
        1
    );
}

// ---- WB-JOB-45: wb help plan says each subcommand ----

#[test]
fn test_WB_JOB_45_help_plan_says_each_subcommand_and_its_statuses() {
    let folder = folder();

    let run = wb(&folder.path, &["help", "plan"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    // The words are read across the line breaks of the usage.
    let help = text(&run.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
    for word in [
        "wb plan -b <plan> (-F <file> | -m <text>... | --from <adapter> <number>)",
        "wb plan list",
        "wb plan show <plan>",
        "wb plan edit <plan>",
        "wb plan accept is no longer known: wb accept accepts the plan's file",
        "wb plan remove <plan>",
        "GIT_EDITOR",
        "a planner round came after it",
        "stale (<job> changed) where a job was added, edited or taken out after the last planner round",
        "removed",
        "Ends with 0 when it is done or nothing changes, 1 when it is refused, 2 when it was used wrongly",
    ] {
        assert!(help.contains(word), "{}: {}", word, help);
    }
}

// ---- WB-JOB-21: -m is repeated as git repeats it ----

#[test]
fn test_WB_JOB_21_messages_are_joined_as_git_joins_them_each_a_paragraph() {
    let bench = bench();

    ok(&bench.plan("97", &["-m", "The brakes hold.", "-m", "They are tested."]));

    let joined = "The brakes hold.\n\nThey are tested.\n";
    assert_eq!(bench.git(&["cat-file", "-p", &bench.hash_of(joined)]), joined);
    assert_eq!(bench.jobs(), format!("{}\n", bench.hash_of(joined)));
}

#[test]
fn test_WB_JOB_21_messages_are_cleaned_up_as_git_commit_cleans_them() {
    let bench = bench();
    let messages = [
        "  The brakes hold.  \t",
        "",
        "\n\nThey are tested.\n\n\n\nAt 80 km/h.   \n\n",
    ];
    // What `git commit -m` builds of them: each on a line of its own after a line break, then cleaned up by
    // `git stripspace`, its clean-up of whitespace.
    let mut built = String::new();
    for message in messages {
        if !built.is_empty() {
            built.push('\n');
        }
        built.push_str(message);
        if !built.ends_with('\n') {
            built.push('\n');
        }
    }
    let mut child = Command::new("git")
        .arg("stripspace")
        .env_clear()
        .envs(env())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child.stdin.take().unwrap().write_all(built.as_bytes()).unwrap();
    let expected = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert_eq!(expected, "  The brakes hold.\n\nThey are tested.\n\nAt 80 km/h.\n");
    let mut args = Vec::new();
    for message in &messages {
        args.push("-m");
        args.push(message);
    }

    ok(&bench.plan("97", &args));

    assert_eq!(bench.git(&["cat-file", "-p", &bench.hash_of(&expected)]), expected);
    assert_eq!(bench.jobs(), format!("{}\n", bench.hash_of(&expected)));
}

// ---- WB-JOB-23 and 24: --from ----

// Since #655 the refusal says to give the text in a file, `-F <file>`: `wb plan` reads no standard input, so no pipe.
#[test]
fn test_WB_JOB_23_from_with_no_adapter_set_up_ends_with_2_and_says_to_give_the_text_in_a_file() {
    let bench = bench();

    let ran = bench.plan("54", &["--from", "jira", "54"]);

    assert_eq!(ran.code, 2, "{}{}", ran.out, ran.err);
    assert!(ran.err.contains("-F <file>"), "{}", ran.err);
    bench.set("issue_text", "");
    let ran = bench.plan("54", &["--from", "github", "54"]);
    assert_eq!(ran.code, 2, "{}{}", ran.out, ran.err);
    assert!(ran.err.contains("-F <file>"), "{}", ran.err);
    assert_eq!(bench.refs(), "");
    assert_eq!(bench.calls(), Vec::<String>::new());
}

// ---- WB-JOB-81: the refusal of --from names only what is missing, and an older file says wb upgrade (#397) ----

/// What the refusal of `--from github 54` said, ended with 2 as before, nothing taken in and no pattern run.
fn refused_from_github(bench: &Bench) -> String {
    let ran = bench.plan("54", &["--from", "github", "54"]);
    assert_eq!(ran.code, 2, "{}{}", ran.out, ran.err);
    assert!(ran.err.contains("-F <file>"), "{}", ran.err);
    assert_eq!(bench.refs(), "");
    assert_eq!(bench.calls(), Vec::<String>::new());
    ran.err
}

#[test]
fn test_WB_JOB_81_from_with_the_tracker_and_no_issue_text_names_issue_text_alone() {
    let bench = bench();
    bench.set("issue_text", "");

    let err = refused_from_github(&bench);

    assert!(err.starts_with("wb plan: no adapter 'github' is set up"), "{}", err);
    assert!(err.contains("issue_text"), "{}", err);
    // The tracker is there: it is not said to be missing, and the file is current, so no upgrade is named.
    assert!(
        !err.contains("no tracker") && !err.contains("tracker: github with"),
        "{}",
        err
    );
    assert!(!err.contains("wb upgrade"), "{}", err);
}

#[test]
fn test_WB_JOB_81_from_with_no_tracker_names_tracker_alone() {
    let bench = bench();
    bench.set("tracker", "");

    let err = refused_from_github(&bench);

    assert!(err.starts_with("wb plan: no adapter 'github' is set up"), "{}", err);
    assert!(err.contains("tracker:"), "{}", err);
    // A colon is not followed by a full stop: the file has no line of that name.
    assert!(!err.contains("tracker:."), "{}", err);
    // `issue_text` is there: it is not said to be missing.
    assert!(!err.contains("issue_text"), "{}", err);
    assert!(!err.contains("wb upgrade"), "{}", err);
}

#[test]
fn test_WB_JOB_81_from_with_a_tracker_of_another_name_names_the_tracker_the_file_has() {
    let bench = bench();
    bench.set("tracker", "tracker: gitlab");

    let err = refused_from_github(&bench);

    assert!(err.starts_with("wb plan: no adapter 'github' is set up"), "{}", err);
    assert!(err.contains("tracker: gitlab"), "{}", err);
    assert!(!err.contains("issue_text"), "{}", err);
    assert!(!err.contains("wb upgrade"), "{}", err);
}

#[test]
fn test_WB_JOB_81_from_with_an_older_watchbill_says_wb_upgrade_before_the_file_it_suggests() {
    let bench = bench();
    bench.set("issue_text", "");
    bench.set("watchbill", "watchbill: 0.10.0");

    let err = refused_from_github(&bench);

    // It names the version the file is set up for, and the one step, before the file.
    assert!(err.contains("0.10.0"), "{}", err);
    let upgrade = err
        .find("wb upgrade")
        .unwrap_or_else(|| panic!("no wb upgrade: {}", err));
    let file = err.find("-F <file>").unwrap();
    assert!(upgrade < file, "{}", err);
    // What is missing is still named.
    assert!(err.contains("issue_text"), "{}", err);
}

#[test]
fn test_WB_PIN_11_plan_from_with_a_changed_file_ends_its_refusal_with_the_words_after_the_command_and_not_the_command()
{
    let bench = bench();
    // A key added in the working tree only: the pattern would be run as the person, so `wb plan` refuses.
    let mut yml = read(&config(&bench.repo.path));
    yml.push_str("needs: 'true'\n");
    fs::write(config(&bench.repo.path), yml).unwrap();

    let ran = bench.plan("54", &["--from", "github", "54"]);

    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    let lines: Vec<&str> = ran.err.lines().collect();
    assert!(lines.contains(&"  added: needs"), "{}", ran.err);
    // The line with the command ends with it, so that it can be copied; the closing words are on a line after.
    let at = lines
        .iter()
        .position(|line| line.ends_with(": git diff .watchbill/watchbill.yml"))
        .unwrap_or_else(|| panic!("{}", ran.err));
    assert!(
        lines[at + 1..].iter().any(|line| line.contains("Nothing written.")),
        "{}",
        ran.err
    );
    assert_eq!(bench.refs(), "");
    assert_eq!(bench.calls(), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_24_from_takes_the_text_by_issue_text_and_keeps_the_adapter_and_the_number_as_the_source() {
    let bench = bench();

    let ran = bench.plan("54", &["--from", "github", "54"]);

    ok(&ran);
    assert_eq!(bench.calls(), ["text 54"]);
    let printed = "The text of issue 54.\n";
    let hash = bench.hash_of(printed);
    // A job of the plan, named by its hash, as #364 has it.
    assert_eq!(bench.jobs(), format!("{}\n", hash));
    assert_eq!(bench.git(&["cat-file", "-p", &hash]), printed);
    let shown = bench.shown();
    let job = shown
        .lines()
        .find(|line| line.starts_with("job 1: "))
        .unwrap_or_else(|| panic!("{}", shown));
    assert!(
        job.contains("  from github 54  "),
        "the source is not the adapter and the number: {}",
        shown
    );
}

#[test]
fn test_WB_JOB_24_from_with_a_number_that_is_not_one_a_word_on_its_own_or_a_source_ends_with_2() {
    let bench = bench();

    for args in [
        &["--from", "github", "5x"][..],
        &["--from", "github"][..],
        &["54", "--from", "github", "54"][..],
        &["--from", "github", "54", "--source", "https://tracker.example.org/54"][..],
    ] {
        let ran = bench.plan("54", args);
        assert_eq!(ran.code, 2, "{:?}: {}{}", args, ran.out, ran.err);
    }
    assert_eq!(bench.calls(), Vec::<String>::new());
    assert_eq!(bench.refs(), "");
}

// ---- WB-JOB-257, which replaces WB-JOB-25: the key jobs of the organisation's file ----

// This was the test of WB-JOB-25, which WB-JOB-257 replaces (#520): the key `jobs` is refused in every form.
#[test]
fn test_WB_JOB_257_the_key_jobs_of_the_organisations_file_is_refused_in_every_form_and_a_file_without_it_is_read() {
    for extra in [
        "jobs:\n  hash_only: sometimes\n",
        "jobs:\n  hash_only: true\n",
        "jobs:\n  other: allowed\n",
        "jobs: allowed\n",
    ] {
        let bench = bench_with(extra);
        let file = bench.file();

        let ran = bench.plan("97", &["-F", &file]);

        refused(&bench, &ran);
        assert!(ran.err.contains("jobs"), "{}: {}", extra, ran.err);
    }
    // The key is refused by name whatever its value, and a file without it is read.
    let path = folder_named("org");
    let file = path.path.join("organisation.yml");
    for value in ["allowed", "refused"] {
        fs::write(
            &file,
            format!("{}jobs:\n  hash_only: {}\n", ORG.replace("{log}", "/nowhere"), value),
        )
        .unwrap();
        let why = watchbill::confidentiality::read(&file).err();
        assert!(
            why.as_deref()
                .is_some_and(|why| why.contains("hash_only") && why.contains("pointer job")),
            "{}: {:?}",
            value,
            why
        );
    }
    fs::write(&file, ORG.replace("{log}", "/nowhere")).unwrap();
    assert!(watchbill::confidentiality::read(&file).is_ok());
}

// ---- WB-JOB-26: wb plan with no subcommand ----

#[test]
fn test_WB_JOB_26_plan_with_no_subcommand_or_one_not_known_ends_with_2_naming_each() {
    let folder = folder();

    // Since #365 a word that is no subcommand is a job of `wb plan`: here, where Watchbill is not set up, 2 all the same.
    for args in [&["plan"][..], &["plan", "frob"][..], &["plan", "--from"][..]] {
        let run = wb(&folder.path, args, "");

        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        if args.len() == 2 && args[1] == "frob" {
            continue;
        }
        assert!(
            text(&run.stderr).contains("list, show, edit, remove"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
    }
}

// ---- WB-VIEW-38 and 40 (#237): the fetch line of the notes that name the commits of a session ----

/// A pattern, so that a fetch ends with 0 where `origin` holds no notes yet (review of #331): a line that names the one
/// ref makes git refuse the whole fetch, branches included, until a note is pushed.
const NOTES_FETCH: &str = "+refs/notes/watchbill*:refs/notes/watchbill*";

/// The line #237 first wrote, which names the one ref.
const NOTES_FETCH_OLD: &str = "+refs/notes/watchbill:refs/notes/watchbill";

#[test]
fn test_WB_VIEW_374_after_init_a_fetch_ends_with_0_where_origin_holds_no_notes() {
    let origin = folder_named("origin");
    git(&origin.path, &["init", "-q", "--bare"]);
    let repo = repository(Some(origin.path.to_str().unwrap()));
    git(
        &repo.path,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "One",
        ],
    );
    git(&repo.path, &["push", "-q", "origin", "HEAD:refs/heads/main"]);

    let run = wb(&repo.path, &["init", "--yes"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        fetch_lines(&repo.path).contains(&NOTES_FETCH.to_string()),
        "{:?}",
        fetch_lines(&repo.path)
    );
    // `git fetch` ends with 0: it asserts so.
    git(&repo.path, &["fetch", "origin"]);
}

#[test]
fn test_WB_VIEW_374_upgrade_replaces_the_line_that_names_one_ref_with_the_pattern() {
    let folder = set_up();
    git(
        &folder.path,
        &["config", "--unset-all", "remote.origin.fetch", "refs/notes"],
    );
    git(
        &folder.path,
        &["config", "--add", "remote.origin.fetch", NOTES_FETCH_OLD],
    );

    let dry = wb(&folder.path, &["upgrade", "--dry-run"], "");
    assert_eq!(code(&dry), Some(0), "{}{}", text(&dry.stdout), text(&dry.stderr));
    assert!(
        text(&dry.stdout).contains(NOTES_FETCH_OLD) && text(&dry.stdout).contains(NOTES_FETCH),
        "{}",
        text(&dry.stdout)
    );
    assert!(
        fetch_lines(&folder.path).contains(&NOTES_FETCH_OLD.to_string()),
        "--dry-run wrote"
    );

    let run = wb(&folder.path, &["upgrade"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let lines = fetch_lines(&folder.path);
    assert!(!lines.contains(&NOTES_FETCH_OLD.to_string()), "{:?}", lines);
    assert_eq!(
        lines.iter().filter(|line| *line == NOTES_FETCH).count(),
        1,
        "{:?}",
        lines
    );
    assert!(
        lines.contains(&FETCH.to_string()) && lines.contains(&"+refs/heads/*:refs/remotes/origin/*".to_string()),
        "{:?}",
        lines
    );
}

#[test]
fn test_WB_VIEW_374_init_adds_the_fetch_line_of_the_notes_to_origin_and_says_so_first() {
    let repo = repository(Some("https://github.com/acme/brake-controller.git"));

    let run = wb(&repo.path, &["init", "--yes"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        fetch_lines(&repo.path).contains(&NOTES_FETCH.to_string()),
        "{:?}",
        fetch_lines(&repo.path)
    );
    let out = text(&run.stdout);
    let said = out.find(NOTES_FETCH).unwrap_or_else(|| panic!("{}", out));
    assert!(said < out.find("Wrote ").unwrap(), "{}", out);
    // Both lines, each once, and the line of the branches is kept.
    assert_eq!(
        fetch_lines(&repo.path)
            .iter()
            .filter(|line| *line == NOTES_FETCH)
            .count(),
        1
    );
    assert!(fetch_lines(&repo.path).contains(&FETCH.to_string()));
    assert!(
        fetch_lines(&repo.path).contains(&"+refs/heads/*:refs/remotes/origin/*".to_string()),
        "{:?}",
        fetch_lines(&repo.path)
    );
}

#[test]
fn test_WB_VIEW_374_upgrade_adds_the_fetch_line_of_the_notes_where_only_the_jobs_line_is_there_and_says_so_first() {
    let folder = set_up();
    git(
        &folder.path,
        &["config", "--unset-all", "remote.origin.fetch", "refs/notes"],
    );
    assert!(!fetch_lines(&folder.path).contains(&NOTES_FETCH.to_string()));
    assert!(fetch_lines(&folder.path).contains(&FETCH.to_string()));

    let dry = wb(&folder.path, &["upgrade", "--dry-run"], "");
    assert_eq!(code(&dry), Some(0), "{}{}", text(&dry.stdout), text(&dry.stderr));
    assert!(text(&dry.stdout).contains(NOTES_FETCH), "{}", text(&dry.stdout));
    // The line that is there is not said again.
    assert!(!text(&dry.stdout).contains(FETCH), "{}", text(&dry.stdout));
    assert!(
        !fetch_lines(&folder.path).contains(&NOTES_FETCH.to_string()),
        "--dry-run wrote the line"
    );

    let run = wb(&folder.path, &["upgrade"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    assert!(
        out.find(NOTES_FETCH).unwrap_or_else(|| panic!("{}", out))
            < out.find("Written").unwrap_or_else(|| panic!("{}", out)),
        "{}",
        out
    );
    assert_eq!(
        fetch_lines(&folder.path)
            .iter()
            .filter(|line| *line == NOTES_FETCH)
            .count(),
        1
    );
    assert_eq!(
        fetch_lines(&folder.path).iter().filter(|line| *line == FETCH).count(),
        1
    );
}

#[test]
fn test_WB_VIEW_374_upgrade_adds_both_lines_where_neither_is_there() {
    let folder = set_up();
    git(
        &folder.path,
        &["config", "--unset-all", "remote.origin.fetch", "watchbill"],
    );

    let run = wb(&folder.path, &["upgrade"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    assert!(out.contains(FETCH) && out.contains(NOTES_FETCH), "{}", out);
    assert!(
        fetch_lines(&folder.path).contains(&FETCH.to_string())
            && fetch_lines(&folder.path).contains(&NOTES_FETCH.to_string()),
        "{:?}",
        fetch_lines(&folder.path)
    );
}

#[test]
fn test_WB_VIEW_40_upgrade_leaves_the_fetch_line_of_the_notes_where_it_is_there() {
    let folder = set_up();
    assert!(
        fetch_lines(&folder.path).contains(&NOTES_FETCH.to_string()),
        "{:?}",
        fetch_lines(&folder.path)
    );

    let run = wb(&folder.path, &["upgrade"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(text(&run.stdout).contains("Nothing to do"), "{}", text(&run.stdout));
    assert_eq!(
        fetch_lines(&folder.path)
            .iter()
            .filter(|line| *line == NOTES_FETCH)
            .count(),
        1
    );
}

// ---- WB-STATUS-52: a job that changed since it was taken in is said, and nothing is taken in ----

/// What `wb status <name>` printed, and what it ended with.
fn status_of(bench: &Bench, name: &str) -> (String, i32) {
    let run = wb(&bench.repo.path, &["status", name], "");
    (
        format!("{}{}", text(&run.stdout), text(&run.stderr)),
        code(&run).unwrap_or(-1),
    )
}

/// The stand-in that `issue_text` runs now prints other text.
fn change_text(bench: &Bench) {
    let l = bench.log.path.to_str().unwrap().to_string();
    script(
        &bench.at("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\necho \"The text of issue $1, changed.\"\nexit 0\n"),
    );
}

/// The text of issue 54 as `issue_text` prints it, taken in as a job of the plan `54` with the command that read it as
/// its source, which is how a person who piped the text in named it. The plan's hash, which names it since #521.
fn taken_in(bench: &Bench) -> String {
    let command = format!("{} 54", bench.at("text.sh").display());
    plan_named_from(&bench.repo.path, "54", "The text of issue 54.", &command)
}

#[test]
fn test_WB_STATUS_52_status_says_a_source_read_by_issue_text_has_changed_and_takes_nothing_in() {
    let bench = bench();
    let plan = taken_in(&bench);
    let before = (
        bench.refs(),
        bench.plan_commit_of(&format!("plans/{}", plan)),
        bench.git(&["for-each-ref"]),
    );
    change_text(&bench);

    let (shown, status) = status_of(&bench, &plan);

    assert_eq!(status, 0, "{}", shown);
    assert!(shown.contains("job changed"), "{}", shown);
    assert!(
        shown.contains(&bench.hash_of("The text of issue 54.\n")[..12]),
        "{}",
        shown
    );
    assert!(shown.contains("wb plan -b"), "{}", shown);
    assert_eq!(
        (
            bench.refs(),
            bench.plan_commit_of(&format!("plans/{}", plan)),
            bench.git(&["for-each-ref"])
        ),
        before,
        "status took something in"
    );
}

#[test]
fn test_WB_STATUS_52_a_job_taken_in_by_from_is_looked_at_under_the_tracker_and_the_number() {
    let bench = bench();
    // As `wb plan -b brakes --from github 54` takes it in, its source the tracker and the number, in a plan of another
    // name (#365): the plan's name is no number of the tracker.
    let plan = plan_named_from(&bench.repo.path, "brakes", "The text of issue 54.", "github 54");
    change_text(&bench);

    let (shown, status) = status_of(&bench, &plan);

    assert_eq!(status, 0, "{}", shown);
    assert!(shown.contains("job changed"), "{}", shown);
}

#[test]
fn test_WB_STATUS_52_a_source_that_has_not_changed_is_not_said_to_have() {
    let bench = bench();
    let plan = taken_in(&bench);

    let (shown, status) = status_of(&bench, &plan);

    assert_eq!(status, 0, "{}", shown);
    assert!(!shown.contains("job changed"), "{}", shown);
    assert_eq!(texts_read(&bench), ["text 54"]);
}

#[test]
fn test_WB_STATUS_52_with_no_issue_text_nothing_is_said_and_nothing_is_run() {
    let bench = bench();
    let plan = taken_in(&bench);
    change_text(&bench);
    bench.set("issue_text", "");

    let (shown, status) = status_of(&bench, &plan);

    assert_eq!(status, 0, "{}", shown);
    assert!(!shown.contains("job changed"), "{}", shown);
    assert!(texts_read(&bench).is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_STATUS_52_a_source_that_issue_text_did_not_read_is_not_run_or_said_to_have_changed() {
    let bench = bench();
    let plan = plan_named_from(&bench.repo.path, "54", TEXT, "https://tracker.example/54");
    change_text(&bench);

    let (shown, status) = status_of(&bench, &plan);

    assert_eq!(status, 0, "{}", shown);
    assert!(!shown.contains("job changed"), "{}", shown);
    assert!(texts_read(&bench).is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_STATUS_52_the_list_runs_no_issue_text() {
    let bench = bench();
    taken_in(&bench);
    change_text(&bench);
    let run = wb(&bench.repo.path, &["status"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!text(&run.stdout).contains("job changed"), "{}", text(&run.stdout));
    assert!(texts_read(&bench).is_empty(), "{:?}", bench.calls());
}

/// The runs of `issue_text` so far.
fn texts_read(bench: &Bench) -> Vec<String> {
    bench
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("text "))
        .collect()
}

#[test]
fn test_WB_STATUS_52_a_pattern_that_fails_is_said_and_the_status_is_the_same() {
    let bench = bench();
    let plan = taken_in(&bench);
    let l = bench.log.path.to_str().unwrap().to_string();
    script(
        &bench.at("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\nexit 1\n"),
    );

    let (shown, status) = status_of(&bench, &plan);

    assert_eq!(status, 0, "{}", shown);
    assert!(
        shown.contains(&format!("the newest job of {} was not looked at", &plan[..12])),
        "{}",
        shown
    );
    assert!(!shown.contains("job changed"), "{}", shown);
}

#[test]
fn test_WB_STATUS_167_the_standard_error_of_issue_text_is_one_line_after_wb_s_own_and_nothing_where_it_ends_with_0() {
    let bench = bench();
    let plan = taken_in(&bench);
    let l = bench.log.path.to_str().unwrap().to_string();
    script(
        &bench.at("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\necho 'gh: not logged in' >&2\necho 'run gh auth login' >&2\nexit 1\n"),
    );

    let run = wb(&bench.repo.path, &["status", &plan], "");

    let (out, err) = (text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), Some(0), "{}\n{}", out, err);
    let lines: Vec<&str> = err.lines().collect();
    let own = lines
        .iter()
        .position(|line| {
            line.starts_with(&format!(
                "wb status: the newest job of {} was not looked at",
                &plan[..12]
            ))
        })
        .unwrap_or_else(|| panic!("{}", err));
    assert_eq!(
        lines.get(own + 1).copied(),
        Some("wb status: `issue_text` said: gh: not logged in"),
        "{}",
        err
    );
    assert_eq!(
        lines.iter().filter(|line| line.contains("not logged in")).count(),
        1,
        "{}",
        err
    );
    assert!(!err.contains("run gh auth login"), "{}", err);
    assert!(!out.contains("not logged in"), "{}", out);

    // A pattern that ends with 0 says nothing of its standard error.
    script(
        &bench.at("text.sh"),
        &format!(
            "echo \"text $1\" >> {l}/calls\necho 'a warning of the tool' >&2\necho \"The text of issue $1.\"\nexit 0\n"
        ),
    );
    let run = wb(&bench.repo.path, &["status", &plan], "");
    let err = text(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    assert!(!err.contains("a warning of the tool"), "{}", err);
    assert!(!err.contains("said:"), "{}", err);
}
