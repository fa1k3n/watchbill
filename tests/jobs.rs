//! `wb add` and `wb rm` (#364; `docs/revision.md`, point 15): a job is a text that `wb add` takes in, named by its hash,
//! as `git add` takes content in. `wb add -e` puts a new job in the place of one, `wb rm` takes one out, and `wb status`
//! lists the jobs in no plan. The jobs are local: no command of `wb` pushes or fetches them.
//!
//! Each test makes its repository, its bare `origin`, its stand-ins and its own SSH key, in folders of its own: `HOME`,
//! `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point at a home folder of the test, and no ssh agent is handed on, so no
//! person's key, agent or git config is read or touched. `wb add`, which `wb` as a program runs only with the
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

/// The child: `wb add` or `wb plan` in the folder it was started in, with the file `CHILD_TYPED` as its standard input;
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
    let mut input = std::io::Cursor::new(fs::read(typed).unwrap_or_default());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = match command.as_str() {
        "add" => watchbill::add(&words, &folder, Path::new(&org), &mut input, &mut out, &mut err),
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

    /// `wb add` with the words given and `typed` on standard input.
    fn add(&self, args: &[&str], typed: &str) -> Said {
        self.child("add", args, typed)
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

    /// A job of `text` as `wb add --hash-only` wrote it before #520 refused it: `refs/watchbill/jobs/<hash>` at a commit
    /// signed with Ada's key, whose tree holds `job.yml` with `text: hash only`, and no blob of the text. Its hash.
    fn hash_only_job_of_before(&self, text: &str) -> String {
        let hash = self.hash_of(text);
        let yaml = |value: &str| watchbill::init::yaml_value(value);
        let yml = format!(
            "# A job of Watchbill, written by `wb add` (docs/revision.md, point 15).\nhash: {}\ntext: {}\nsource: none\nlevel: internal\nby: {}\ntime: {}\n",
            yaml(&hash),
            yaml("hash only"),
            yaml("Ada Lovelace <ada@example.org>"),
            yaml("2026-12-01T00:00:00Z")
        );
        let with_input = |args: &[&str], input: &[u8]| -> String {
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
        };
        let blob = with_input(&["hash-object", "-w", "--stdin"], yml.as_bytes());
        let tree = with_input(&["mktree"], format!("100644 blob {}\tjob.yml\n", blob).as_bytes());
        let commit = with_input(
            &["commit-tree", "-S", &tree, "-F", "-"],
            format!("add {}\n", hash).as_bytes(),
        );
        self.git(&["update-ref", &format!("{}{}", JOBS, hash), &commit]);
        assert!(
            !self.git_ok(&["cat-file", "-e", &hash]),
            "the blob of the text was written"
        );
        hash
    }

    /// `wb add -m <text>`, with the words given after it, which must end with 0.
    fn added(&self, text: &str, more: &[&str]) {
        let mut args = vec!["-m", text.trim_end()];
        args.extend(more);
        ok(&self.add(&args, ""));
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

    /// The commit a ref under `refs/watchbill/jobs/` points at.
    fn commit_of(&self, name: &str) -> String {
        self.git(&["rev-parse", &format!("{}{}", JOBS, name)])
            .trim()
            .to_string()
    }

    /// A file of the tree of a ref under `refs/watchbill/jobs/`.
    fn file_of(&self, name: &str, file: &str) -> String {
        self.git(&["cat-file", "blob", &format!("{}{}:{}", JOBS, name, file)])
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

    /// What `wb status` listed under "Jobs not planned", one line to a job, without the tab.
    fn not_planned(&self) -> Vec<String> {
        let said = self.wb(&["status"]);
        assert_eq!(said.code, 0, "{}{}", said.out, said.err);
        let Some((_, after)) = said.out.split_once("Jobs not planned:\n") else {
            return Vec::new();
        };
        after
            .lines()
            .take_while(|line| line.starts_with('\t'))
            .map(|line| line.trim_start_matches('\t').to_string())
            .collect()
    }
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

// ---- WB-JOB-53: -F, -m and --from each take one job in, named by its hash ----

#[test]
fn test_WB_JOB_53_add_F_takes_one_job_in_its_text_a_blob_named_by_its_hash_on_a_signed_commit() {
    let bench = bench();
    let file = bench.log.path.join("job.txt");
    fs::write(&file, TEXT).unwrap();

    let said = bench.add(&["-F", file.to_str().unwrap()], "");

    ok(&said);
    let hash = bench.hash_of(TEXT);
    assert_eq!(bench.refs(), format!("{}{}\n", JOBS, hash));
    assert_eq!(bench.git(&["cat-file", "-t", &hash]).trim(), "blob");
    assert_eq!(bench.git(&["cat-file", "-p", &hash]), TEXT);
    let full = format!("{}{}", JOBS, hash);
    assert_eq!(bench.git(&["ls-tree", "-r", "--name-only", &full]), "job.yml\ntext\n");
    assert_eq!(bench.git(&["rev-parse", &format!("{}:text", full)]).trim(), hash);
    let yml = bench.file_of(&hash, "job.yml");
    for line in [
        format!("hash: {}\n", watchbill::init::yaml_value(&hash)),
        "text: kept\n".to_string(),
        "source: none\n".to_string(),
        "level: internal\n".to_string(),
        "by: 'Ada Lovelace <ada@example.org>'\n".to_string(),
    ] {
        assert!(yml.contains(&line), "{}: {}", line, yml);
    }
    assert!(yml.contains("\ntime: '20"), "{}", yml);
    assert_eq!(bench.git(&["rev-list", "--count", &full]).trim(), "1");
    assert!(bench.signed_by_ada(&bench.commit_of(&hash)));
    // How the commit is signed is said before it is written.
    let signed = said
        .out
        .find("signed by ada@example.org, with the role accept in .watchbill/signers")
        .unwrap_or_else(|| panic!("{}", said.out));
    assert!(signed < said.out.find("Wrote ").unwrap(), "{}", said.out);
}

#[test]
fn test_WB_JOB_53_add_m_and_add_F_dash_take_the_same_text_in_as_the_one_job_of_its_hash() {
    let bench = bench();

    let by_message = bench.add(&["-m", TEXT.trim_end()], "");
    let by_pipe = bench.add(&["-F", "-"], TEXT);

    ok(&by_message);
    ok(&by_pipe);
    let hash = bench.hash_of(TEXT);
    assert_eq!(bench.refs(), format!("{}{}\n", JOBS, hash));
    assert_eq!(bench.git(&["cat-file", "-p", &hash]), TEXT);
}

#[test]
fn test_WB_JOB_53_add_from_takes_the_text_issue_text_prints_named_by_its_hash_with_the_adapter_and_number_as_source() {
    let bench = bench();

    let said = bench.add(&["--from", "github", "14"], "");

    ok(&said);
    assert_eq!(bench.calls(), vec!["text 14".to_string()]);
    let hash = bench.hash_of("The text of issue 14.\n");
    assert_eq!(bench.refs(), format!("{}{}\n", JOBS, hash));
    let yml = bench.file_of(&hash, "job.yml");
    assert!(yml.contains("source: 'github 14'\n"), "{}", yml);
}

#[test]
fn test_WB_JOB_53_add_with_no_signing_key_is_refused_with_1_and_writes_nothing() {
    let bench = bench();
    bench.git(&["config", "--unset", "user.signingkey"]);

    let said = bench.add(&["-m", TEXT.trim_end()], "");

    refused(&bench, &said, "wb add", "");
    assert!(said.err.contains("user.signingkey"), "{}", said.err);
    assert!(!said.out.contains("It writes:"), "{}", said.out);
    assert!(!bench.git_ok(&["cat-file", "-e", &bench.hash_of(TEXT)]));
}

// ---- WB-JOB-54: --name names the job by that name too ----

#[test]
fn test_WB_JOB_54_name_names_the_job_by_that_name_as_well_as_by_its_hash() {
    let bench = bench();

    ok(&bench.add(&["-m", TEXT.trim_end(), "--name", "brakes"], ""));

    let hash = bench.hash_of(TEXT);
    let mut wanted = [format!("{}{}", JOBS, hash), format!("{}brakes", JOBS)];
    wanted.sort();
    assert_eq!(bench.refs(), format!("{}\n{}\n", wanted[0], wanted[1]));
    assert_eq!(bench.commit_of("brakes"), bench.commit_of(&hash));
    assert_eq!(bench.not_planned(), vec!["brakes  none".to_string()]);
}

#[test]
fn test_WB_JOB_54_a_name_taken_or_not_a_plain_name_ends_with_1_and_writes_nothing() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes"]);
    let before = bench.refs();

    let taken = bench.add(&["-m", OTHER.trim_end(), "--name", "brakes"], "");
    refused(&bench, &taken, "wb add", &before);
    assert!(taken.err.contains("brakes"), "{}", taken.err);
    for name in ["a:b", ".hidden", "two words", "x.lock", "a//b", "brakes/front"] {
        let said = bench.add(&["-m", OTHER.trim_end(), "--name", name], "");
        refused(&bench, &said, "wb add", &before);
    }
    assert!(!bench.git_ok(&["cat-file", "-e", &bench.hash_of(OTHER)]));
}

#[test]
fn test_WB_JOB_54_a_hash_that_meets_a_ref_there_as_a_folder_ends_with_1_before_it_says_what_it_writes() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes"]);
    let other = bench.hash_of(OTHER);
    // A ref that is a folder of the hash of OTHER, put there by hand: git cannot hold both.
    let commit = bench.commit_of("brakes");
    bench.git(&["update-ref", &format!("{}{}/x", JOBS, other), &commit]);
    let before = bench.all_refs();
    bench.editor(&format!("printf '{}' > \"$1\"\n", OTHER.replace('\n', "\\n")));

    let added = bench.add(&["-m", OTHER.trim_end()], "");
    let edited = bench.wb(&["add", "-e", "brakes"]);

    for (said, command) in [(&added, "wb add"), (&edited, "wb add -e")] {
        assert_eq!(said.code, 1, "{}{}", said.out, said.err);
        assert!(said.err.contains(&format!("{}: limit: ", command)), "{}", said.err);
        assert!(said.err.contains("as a folder"), "{}", said.err);
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert_eq!(bench.all_refs(), before);
    assert!(!bench.git_ok(&["cat-file", "-e", &other]), "the blob was written");
}

#[test]
fn test_WB_JOB_54_a_name_is_said_in_a_refusal_with_its_control_and_bidi_characters_escaped() {
    let bench = bench();
    let name = "a\u{202e}b";
    bench.added(TEXT, &["--name", name]);

    for said in [
        bench.add(&["-m", OTHER.trim_end(), "--name", name], ""),
        bench.add(&["-m", TEXT.trim_end(), "--name", "c\u{202e}d"], ""),
        bench.add(&["-m", OTHER.trim_end(), "--name", "a\u{202e}b/c"], ""),
    ] {
        assert_eq!(said.code, 1, "{}{}", said.out, said.err);
        assert!(!said.err.contains('\u{202e}'), "{:?}", said.err);
        assert!(said.err.contains("\\u{202e}"), "{:?}", said.err);
    }
}

// ---- WB-JOB-55: a job is found by its hash or a prefix of 7 or more, and shown by its first 12 ----

#[test]
fn test_WB_JOB_55_a_job_is_found_by_a_prefix_of_7_hex_digits_or_by_its_whole_hash() {
    let bench = bench();
    bench.added(TEXT, &[]);
    bench.added(OTHER, &[]);
    let (one, two) = (bench.hash_of(TEXT), bench.hash_of(OTHER));

    ok(&bench.wb(&["rm", &one[..7]]));
    ok(&bench.wb(&["rm", &two]));

    for hash in [&one, &two] {
        assert!(
            bench.git_ok(&["cat-file", "-e", &format!("{}{}:removed", JOBS, hash)]),
            "{} was not taken out",
            hash
        );
    }
}

#[test]
fn test_WB_JOB_55_a_job_is_shown_by_its_first_12_hex_digits_and_a_prefix_of_6_finds_none() {
    let bench = bench();
    bench.added(TEXT, &[]);
    let hash = bench.hash_of(TEXT);

    assert_eq!(bench.not_planned(), vec![format!("{}  none", &hash[..12])]);
    let before = bench.refs();
    let said = bench.wb(&["rm", &hash[..6]]);
    refused(&bench, &said, "wb rm", &before);
    assert!(said.err.contains("there is no job"), "{}", said.err);
}

// ---- WB-JOB-56: a prefix two jobs share ends with 1 and lists them ----

#[test]
fn test_WB_JOB_56_a_prefix_two_jobs_share_ends_with_1_and_lists_them() {
    let bench = bench();
    bench.added(TWIN_ONE, &[]);
    bench.added(TWIN_TWO, &[]);
    let (one, two) = (bench.hash_of(TWIN_ONE), bench.hash_of(TWIN_TWO));
    assert_eq!(&one[..7], &two[..7]);
    assert_ne!(&one[..8], &two[..8]);
    let before = bench.all_refs();

    for said in [bench.wb(&["rm", &one[..7]]), bench.wb(&["add", "-e", &one[..7]])] {
        assert_eq!(said.code, 1, "{}{}", said.out, said.err);
        assert!(
            said.err.contains(&one[..12]) && said.err.contains(&two[..12]),
            "{}",
            said.err
        );
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert_eq!(bench.all_refs(), before);
    ok(&bench.wb(&["rm", &one[..8]]));
}

// ---- WB-JOB-57: a --name of 7 or more hex digits and nothing else ----

#[test]
fn test_WB_JOB_57_a_name_of_7_or_more_hex_digits_and_nothing_else_ends_with_1() {
    let bench = bench();

    for name in ["abcdef1", "1234567", "deadbeefcafe"] {
        let said = bench.add(&["-m", TEXT.trim_end(), "--name", name], "");
        refused(&bench, &said, "wb add", "");
        assert!(said.err.contains("hex digits"), "{}: {}", name, said.err);
    }
    assert!(!bench.git_ok(&["cat-file", "-e", &bench.hash_of(TEXT)]));
    // Six are fewer than a prefix that names a job.
    ok(&bench.add(&["-m", TEXT.trim_end(), "--name", "abcdef"], ""));
    assert!(bench.refs().contains(&format!("{}abcdef\n", JOBS)), "{}", bench.refs());
}

#[test]
fn test_WB_JOB_57_a_part_of_a_name_of_7_or_more_hex_digits_and_nothing_else_ends_with_1_and_writes_nothing() {
    let bench = bench();
    let other = bench.hash_of(OTHER);

    for name in [
        format!("{}/x", other),
        "brakes/abcdef1".to_string(),
        "a/1234567/b".to_string(),
    ] {
        let said = bench.add(&["-m", TEXT.trim_end(), "--name", &name], "");
        refused(&bench, &said, "wb add", "");
        assert!(said.err.contains("hex digits"), "{}: {}", name, said.err);
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert!(!bench.git_ok(&["cat-file", "-e", &bench.hash_of(TEXT)]));
    // The text whose hash the first would have held is taken in, as its own job.
    ok(&bench.add(&["-m", OTHER.trim_end()], ""));
    assert_eq!(bench.refs(), format!("{}{}\n", JOBS, other));
}

// ---- WB-JOB-58 and 59: a number alone, and wb plan add ----

#[test]
fn test_WB_JOB_58_add_of_a_number_alone_ends_with_2_and_names_from() {
    let bench = bench();

    for args in [&["14"][..], &["brakes", "-m", "The brakes hold."][..]] {
        let said = bench.add(args, "");
        assert_eq!(said.code, 2, "{:?}: {}{}", args, said.out, said.err);
        assert!(said.err.contains("--from"), "{:?}: {}", args, said.err);
    }
    let said = bench.wb(&["add", "14"]);
    assert_eq!(said.code, 2, "{}", said.err);
    assert!(said.err.contains("--from"), "{}", said.err);
    assert_eq!(bench.refs(), "");
    assert_eq!(bench.calls(), Vec::<String>::new());
}

#[test]
fn test_WB_JOB_59_plan_add_ends_with_2_and_names_wb_add() {
    let bench = bench();

    for said in [
        bench.child("plan", &["add", "54", "-m", "The brakes hold."], ""),
        bench.wb(&["plan", "add", "-m", "The brakes hold."]),
    ] {
        assert_eq!(said.code, 2, "{}{}", said.out, said.err);
        assert!(said.err.contains("wb add"), "{}", said.err);
    }
    let said = bench.wb(&["plan"]);
    assert!(said.err.contains("list, show, edit, remove"), "{}", said.err);
    assert!(!said.err.contains("edit, accept"), "{}", said.err);
    assert_eq!(said.code, 2, "{}", said.err);
    assert!(!said.err.contains("add, list"), "{}", said.err);
    assert_eq!(bench.refs(), "");
}

// ---- WB-JOB-60: the same text again ----

#[test]
fn test_WB_JOB_60_the_same_text_again_changes_nothing_and_names_the_job() {
    let bench = bench();
    bench.added(TEXT, &[]);
    bench.added(OTHER, &["--name", "doors"]);
    let before = bench.all_refs();
    let hash = bench.hash_of(TEXT);

    let again = bench.add(&["-F", "-"], TEXT);
    let named = bench.add(&["-m", OTHER.trim_end()], "");
    let same_name = bench.add(&["-m", OTHER.trim_end(), "--name", "doors"], "");

    for said in [&again, &named, &same_name] {
        ok(said);
        assert!(said.out.contains("Nothing written"), "{}", said.out);
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert!(
        again.out.contains(&format!("the job {} already", &hash[..12])),
        "{}",
        again.out
    );
    assert!(named.out.contains("the job doors already"), "{}", named.out);
    assert_eq!(bench.all_refs(), before);
}

#[test]
fn test_WB_JOB_60_the_same_text_under_another_name_ends_with_1_and_names_the_job() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes"]);
    let before = bench.refs();

    let said = bench.add(&["-m", TEXT.trim_end(), "--name", "other"], "");

    refused(&bench, &said, "wb add", &before);
    assert!(said.err.contains("the job brakes"), "{}", said.err);
}

// ---- WB-JOB-61: wb add -e ----

#[test]
fn test_WB_JOB_61_edit_of_a_named_job_moves_the_name_to_the_new_text_and_takes_the_old_out() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes", "--source", "https://tracker.example.org/1"]);
    let (old, old_commit) = (bench.hash_of(TEXT), bench.commit_of("brakes"));
    bench.editor(&format!("printf '{}' >> \"$1\"\n", MORE.replace('\n', "\\n")));

    let said = bench.wb(&["add", "-e", "brakes"]);

    ok(&said);
    // It says first the file it makes to edit the text in, and that it removes it after.
    let first = said.out.lines().next().unwrap_or_default();
    assert!(
        first.contains(".git/WB_JOB_EDIT") && first.contains("removes it after"),
        "{}",
        said.out
    );
    let edited = format!("{}{}", TEXT, MORE);
    let new = bench.hash_of(&edited);
    let new_commit = bench.commit_of("brakes");
    assert_eq!(bench.commit_of(&new), new_commit);
    assert_eq!(bench.file_of("brakes", "text"), edited);
    // The old text stays in the history: the new commit comes after the old one.
    assert_eq!(
        bench.git(&["rev-parse", &format!("{}^", new_commit)]).trim(),
        old_commit
    );
    let yml = bench.file_of("brakes", "job.yml");
    assert!(
        yml.contains(&format!("replaces: {}\n", watchbill::init::yaml_value(&old))),
        "{}",
        yml
    );
    assert!(yml.contains("source: 'https://tracker.example.org/1'\n"), "{}", yml);
    // The old job is taken out by a marker that names the new.
    let marker = bench.file_of(&old, "removed");
    assert!(marker.contains(&format!("replaced by: {}\n", new)), "{}", marker);
    assert_eq!(
        bench.git(&["rev-parse", &format!("{}{}^", JOBS, old)]).trim(),
        old_commit
    );
    assert!(bench.signed_by_ada(&new_commit) && bench.signed_by_ada(&bench.commit_of(&old)));
    assert_eq!(
        bench.not_planned(),
        vec!["brakes  https://tracker.example.org/1".to_string()]
    );
    // It said what it would write before it wrote it.
    let says = said.out.find("It writes:").unwrap_or_else(|| panic!("{}", said.out));
    let wrote = said.out.find("Wrote ").unwrap_or_else(|| panic!("{}", said.out));
    assert!(says < wrote, "{}", said.out);
}

#[test]
fn test_WB_JOB_61_edit_of_a_job_named_by_its_hash_gives_the_new_hash_and_marks_the_old_removed_naming_the_new() {
    let bench = bench();
    bench.added(TEXT, &[]);
    let old = bench.hash_of(TEXT);
    bench.editor(&format!("printf '{}' > \"$1\"\n", OTHER.replace('\n', "\\n")));

    ok(&bench.wb(&["add", "--edit", &old[..7]]));

    let new = bench.hash_of(OTHER);
    let mut wanted = [format!("{}{}", JOBS, old), format!("{}{}", JOBS, new)];
    wanted.sort();
    assert_eq!(bench.refs(), format!("{}\n{}\n", wanted[0], wanted[1]));
    assert_eq!(bench.file_of(&new, "text"), OTHER);
    let marker = bench.file_of(&old, "removed");
    assert!(marker.contains(&format!("replaced by: {}\n", new)), "{}", marker);
    assert_eq!(bench.not_planned(), vec![format!("{}  none", &new[..12])]);
    // The text of the old job is taken: it is not taken in again.
    let said = bench.add(&["-m", TEXT.trim_end()], "");
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
}

#[test]
fn test_WB_JOB_61_edit_with_the_text_unchanged_or_an_editor_that_fails_writes_nothing() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes"]);
    let before = bench.all_refs();
    let objects = bench.git(&["count-objects"]);

    bench.editor("exit 0\n");
    let same = bench.wb(&["add", "-e", "brakes"]);
    ok(&same);
    assert!(same.out.contains("nothing changed"), "{}", same.out);
    assert!(!same.out.contains("It writes:"), "{}", same.out);

    bench.editor("echo more >> \"$1\"\nexit 3\n");
    let failed = bench.wb(&["add", "-e", "brakes"]);
    assert_eq!(failed.code, 1, "{}{}", failed.out, failed.err);
    assert!(failed.err.contains("wb add -e: limit: "), "{}", failed.err);
    assert!(failed.err.contains("Nothing written"), "{}", failed.err);

    assert_eq!(bench.all_refs(), before);
    assert_eq!(bench.git(&["count-objects"]), objects);
    let left: Vec<String> = fs::read_dir(bench.repo.path.join(".git"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .filter(|name| name.contains("JOB"))
        .collect();
    assert!(left.is_empty(), "{:?}", left);
}

// ---- WB-JOB-62: wb rm ----

#[test]
fn test_WB_JOB_62_rm_takes_the_job_out_by_a_marker_status_lists_it_no_more_and_its_text_ends_with_1() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes"]);
    bench.added(OTHER, &[]);
    let (hash, commit) = (bench.hash_of(TEXT), bench.commit_of("brakes"));

    let said = bench.wb(&["rm", "brakes"]);

    ok(&said);
    let marker = bench.commit_of("brakes");
    assert_eq!(bench.commit_of(&hash), marker);
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", marker)]).trim(), commit);
    assert_eq!(
        bench.git(&["ls-tree", "--name-only", &marker]),
        "job.yml\nremoved\ntext\n"
    );
    let removed = bench.file_of("brakes", "removed");
    assert!(removed.contains("by: Ada Lovelace <ada@example.org>\n"), "{}", removed);
    assert!(bench.signed_by_ada(&marker));
    let says = said.out.find("It writes:").unwrap_or_else(|| panic!("{}", said.out));
    let wrote = said.out.find("Wrote ").unwrap_or_else(|| panic!("{}", said.out));
    assert!(says < wrote, "{}", said.out);
    // Listed no more; its text, its name and the job itself stay taken.
    let other = bench.hash_of(OTHER);
    assert_eq!(bench.not_planned(), vec![format!("{}  none", &other[..12])]);
    let before = bench.refs();
    let again = bench.add(&["-m", TEXT.trim_end()], "");
    refused(&bench, &again, "wb add", &before);
    assert!(again.err.contains("taken out"), "{}", again.err);
    let name = bench.add(&["-m", MORE.trim_end(), "--name", "brakes"], "");
    refused(&bench, &name, "wb add", &before);
    let twice = bench.wb(&["rm", "brakes"]);
    refused(&bench, &twice, "wb rm", &before);
}

#[test]
fn test_WB_JOB_62_rm_and_edit_of_a_job_whose_ref_is_not_as_wb_writes_it_end_with_1_and_write_nothing() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes"]);
    let hash = bench.hash_of(TEXT);
    // A commit that is not signed, put after the job's own on both its refs.
    let tree = bench.git(&["rev-parse", &format!("{}brakes^{{tree}}", JOBS)]);
    let unsigned = bench.git(&[
        "commit-tree",
        "--no-gpg-sign",
        "-p",
        &bench.commit_of("brakes"),
        "-m",
        "x",
        tree.trim(),
    ]);
    for name in ["brakes", hash.as_str()] {
        bench.git(&["update-ref", &format!("{}{}", JOBS, name), unsigned.trim()]);
    }
    bench.editor("echo more >> \"$1\"\n");
    let before = bench.all_refs();

    for said in [bench.wb(&["rm", "brakes"]), bench.wb(&["add", "-e", "brakes"])] {
        assert_eq!(said.code, 1, "{}{}", said.out, said.err);
        assert!(said.err.contains("is not as wb writes it"), "{}", said.err);
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    let again = bench.add(&["-m", TEXT.trim_end()], "");
    assert_eq!(again.code, 1, "{}{}", again.out, again.err);
    assert!(again.err.contains("is not as wb writes it"), "{}", again.err);
    assert_eq!(bench.all_refs(), before);
}

#[test]
fn test_WB_JOB_62_a_dangling_symbolic_ref_among_the_jobs_is_refused_before_it_says_what_it_writes_and_no_ref_is_written(
) {
    let bench = bench();
    bench.added(TEXT, &[]);
    // Two symbolic refs whose targets are missing: one among the jobs, one a branch.
    let dangle = format!("{}dangle", JOBS);
    let branch = format!("{}branch", JOBS);
    bench.git(&["symbolic-ref", &dangle, &format!("{}nothing", JOBS)]);
    bench.git(&["symbolic-ref", &branch, "refs/heads/nothing"]);
    bench.editor("echo more >> \"$1\"\n");
    let before = bench.all_refs();

    for said in [
        bench.add(&["-m", OTHER.trim_end(), "--name", "dangle"], ""),
        bench.add(&["-m", MORE.trim_end(), "--name", "branch"], ""),
        bench.wb(&["rm", "dangle"]),
        bench.wb(&["add", "-e", "branch"]),
    ] {
        assert_eq!(said.code, 1, "{}{}", said.out, said.err);
        assert!(said.err.contains("symbolic ref"), "{}", said.err);
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert_eq!(bench.all_refs(), before);
    for missing in [format!("{}nothing", JOBS), "refs/heads/nothing".to_string()] {
        assert!(
            !bench.git_ok(&["rev-parse", "--verify", "-q", &missing]),
            "{} was written",
            missing
        );
    }
    assert_eq!(bench.git(&["symbolic-ref", &dangle]).trim(), format!("{}nothing", JOBS));
    assert_eq!(bench.git(&["symbolic-ref", &branch]).trim(), "refs/heads/nothing");
    // wb status lists both under Not read, though git lists neither.
    let status = bench.wb(&["status"]);
    assert_eq!(status.code, 1, "{}{}", status.out, status.err);
    assert!(status.out.contains("Not read:\n"), "{}", status.out);
    assert!(
        status.out.contains("  dangle  ") && status.out.contains("  branch  "),
        "{}",
        status.out
    );
}

#[test]
fn test_WB_JOB_62_a_symbolic_ref_among_the_jobs_is_not_as_wb_writes_it_listed_under_not_read_and_refused() {
    let bench = bench();
    bench.added(TEXT, &[]);
    let hash = bench.hash_of(TEXT);
    bench.git(&["symbolic-ref", &format!("{}sym", JOBS), &format!("{}{}", JOBS, hash)]);
    bench.editor("echo more >> \"$1\"\n");
    let before = bench.all_refs();

    for said in [
        bench.wb(&["rm", "sym"]),
        bench.wb(&["rm", &hash]),
        bench.wb(&["add", "-e", "sym"]),
        bench.wb(&["add", "-e", &hash[..7]]),
    ] {
        assert_eq!(said.code, 1, "{}{}", said.out, said.err);
        assert!(said.err.contains("symbolic ref"), "{}", said.err);
        assert!(!said.out.contains("It writes:"), "{}", said.out);
    }
    assert_eq!(bench.all_refs(), before);
    let status = bench.wb(&["status"]);
    assert_eq!(status.code, 1, "{}{}", status.out, status.err);
    assert!(status.out.contains("Not read:\n"), "{}", status.out);
    assert!(status.out.contains("  sym  "), "{}", status.out);
    assert!(!status.out.contains("Jobs not planned"), "{}", status.out);
}

// ---- WB-JOB-63: wb status lists the jobs in no plan ----

#[test]
fn test_WB_JOB_63_status_lists_each_job_in_no_plan_under_jobs_not_planned_in_the_order_they_were_added() {
    let bench = bench();
    bench.added(OTHER, &[]);
    // A second later, so that the order of the times is the order they were added.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    bench.added(TEXT, &["--name", "brakes", "--source", "https://tracker.example.org/1"]);
    let other = bench.hash_of(OTHER);

    let said = bench.wb(&["status"]);

    ok(&said);
    assert_eq!(
        said.out,
        format!(
            "Jobs not planned:\n\t{}  none\n\tbrakes        https://tracker.example.org/1\n",
            &other[..12]
        )
    );
}

#[test]
fn test_WB_STATUS_136_a_job_in_no_plan_is_a_line_of_kind_job_after_the_repository_in_the_order_they_were_added() {
    let bench = bench();
    bench.added(OTHER, &[]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    bench.added(TEXT, &["--name", "brakes", "--source", "https://tracker.example.org/1"]);
    let other = bench.hash_of(OTHER);
    let brakes = bench.hash_of(TEXT);

    let said = bench.wb(&["status", "--format", "json"]);

    ok(&said);
    let lines = common::json::lines(&said.out);
    assert_eq!(lines.len(), 3, "{}", said.out);
    for line in &lines {
        assert_eq!(
            line.at("format"),
            &common::json::Json::Num("1".to_string()),
            "{}",
            said.out
        );
    }
    assert_eq!(lines[0].at("kind").as_str(), Some("repository"));
    // The name as it is, null where the job has none, the whole hash, the source: each field is there in every line.
    assert_eq!(lines[1].at("kind").as_str(), Some("job"));
    assert!(lines[1].at("name").is_null(), "{}", said.out);
    assert_eq!(lines[1].at("hash").as_str(), Some(other.as_str()));
    assert!(lines[1].at("source").as_str().is_some(), "{}", said.out);
    assert_eq!(lines[2].at("kind").as_str(), Some("job"));
    assert_eq!(lines[2].at("name").as_str(), Some("brakes"));
    assert_eq!(lines[2].at("hash").as_str(), Some(brakes.as_str()));
    assert_eq!(lines[2].at("source").as_str(), Some("https://tracker.example.org/1"));
    for line in &lines[1..] {
        assert_eq!(
            line.keys(),
            ["format", "kind", "name", "hash", "source"],
            "{}",
            said.out
        );
    }
}

#[test]
fn test_WB_STATUS_136_the_name_and_the_source_of_a_job_are_written_as_they_are_not_as_the_long_form_shows_them() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes", "--source", "a\"b\\c"]);

    let said = bench.wb(&["status", "--format", "json"]);

    ok(&said);
    let lines = common::json::lines(&said.out);
    assert_eq!(lines[1].at("source").as_str(), Some("a\"b\\c"), "{}", said.out);
}

#[test]
fn test_WB_STATUS_136_a_ref_that_is_not_a_job_is_a_line_of_kind_ref_with_its_name_and_why_it_is_not_read() {
    let bench = bench();
    bench.added(TEXT, &[]);
    let tree = bench.git(&["rev-parse", &format!("{}{}^{{tree}}", JOBS, bench.hash_of(TEXT))]);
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
    assert_eq!(refs.len(), 2, "{}", said.out);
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
    // A line of kind job is always a job that was read.
    for line in lines.iter().filter(|line| line.at("kind").as_str() == Some("job")) {
        assert!(line.at("hash").as_str().is_some(), "{}", said.out);
    }
}

// ---- #486: the lines of kinds `job` and `ref` are held in files, `tests/golden/status/<case>.json`, byte for byte ----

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
fn test_WB_STATUS_148_a_job_in_no_plan_is_the_file_job_not_planned() {
    let bench = bench();
    // The job whose hash sorts later is added first, so the order by time differs from the order by hash.
    bench.added(TEXT, &["--name", "brakes", "--source", "https://tracker.example.org/1"]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    bench.added(OTHER, &[]);
    golden_status(&bench, "job_not_planned", &[]);
}

#[test]
fn test_WB_STATUS_148_a_ref_that_is_not_a_job_is_the_file_job_ref_not_read() {
    let bench = bench();
    bench.added(TEXT, &[]);
    let tree = bench.git(&["rev-parse", &format!("{}{}^{{tree}}", JOBS, bench.hash_of(TEXT))]);
    let unsigned = bench.git(&["commit-tree", "--no-gpg-sign", "-m", "x", tree.trim()]);
    bench.git(&["update-ref", &format!("{}{}", JOBS, "feed".repeat(10)), unsigned.trim()]);
    // The job itself is left out of the case: only the ref that is not a job is its subject.
    bench.git(&["update-ref", "-d", &format!("{}{}", JOBS, bench.hash_of(TEXT))]);
    golden_status(&bench, "job_ref_not_read", &[unsigned.trim().to_string()]);
}

#[test]
fn test_WB_JOB_63_short_and_porcelain_give_one_line_to_each_job() {
    let bench = bench();
    bench.added(OTHER, &[]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    bench.added(TEXT, &["--name", "brakes"]);
    let other = bench.hash_of(OTHER);
    let wanted = format!("J  {} none\nJ  brakes none\n", &other[..12]);

    for flag in ["-s", "--short", "--porcelain"] {
        let said = bench.wb(&["status", flag]);
        ok(&said);
        assert_eq!(said.out, wanted, "{}", flag);
    }
    // A job has no stage: --stage lists none, and neither does the status of one plan.
    let said = bench.wb(&["status", "--stage", "planned"]);
    ok(&said);
    assert_eq!(said.out, "");
}

#[test]
fn test_WB_JOB_63_a_job_whose_ref_is_not_as_wb_writes_it_is_listed_under_not_read_and_status_ends_with_1() {
    let bench = bench();
    bench.added(TEXT, &[]);
    // A commit that is not signed, under the name of a hash.
    let tree = bench.git(&["rev-parse", &format!("{}{}^{{tree}}", JOBS, bench.hash_of(TEXT))]);
    let unsigned = bench.git(&["commit-tree", "--no-gpg-sign", "-m", "x", tree.trim()]);
    let fake = "feed".repeat(10);
    bench.git(&["update-ref", &format!("{}{}", JOBS, fake), unsigned.trim()]);

    let said = bench.wb(&["status"]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.out.contains("Not read:\n"), "{}", said.out);
    assert!(said.out.contains(&format!("  {}  ", &fake[..12])), "{}", said.out);
    assert!(said.err.contains("is not as wb writes it"), "{}", said.err);
    let short = bench.wb(&["status", "-s"]);
    assert!(short.out.contains(&format!("** {}\n", &fake[..12])), "{}", short.out);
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
    bench.editor(&format!("printf '{}' >> \"$1\"\n", MORE.replace('\n', "\\n")));

    bench.added(TEXT, &["--name", "brakes"]);
    bench.added(OTHER, &[]);
    ok(&bench.wb(&["add", "-e", "brakes"]));
    ok(&bench.wb(&["rm", &bench.hash_of(OTHER)]));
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

    let at_origin = bench.git_in(
        &bench.origin.path,
        &["for-each-ref", "--format=%(refname)", "refs/watchbill/"],
    );
    assert_eq!(at_origin, format!("{}\n", theirs));
    let here = bench.refs();
    assert!(!here.contains(&theirs), "{}", here);
    assert_eq!(here.lines().count(), 4, "{}", here);
    assert_eq!(
        bench.git(&["for-each-ref", "--format=%(refname)", "refs/remotes/"]),
        "refs/remotes/origin/HEAD\nrefs/remotes/origin/main\n"
    );
}

// ---- WB-STATUS-165, 166 (#573): wb status <hash> shows the job and names its plan ----

/// A text of seven lines: `wb status <hash>` shows the first five.
const LONG: &str = "Line one of the job.\nLine two.\nLine three.\nLine four.\nLine five.\nLine six.\nLine seven.\n";

/// The job as `wb status <hash>` shows it, as `git show` shows a commit: its hash, its name where it has one, its
/// source, the first five lines of its text indented by four, and the command that shows the whole text.
fn job_shown(hash: &str, name: Option<&str>, source: &str, text: &str) -> String {
    let mut shown = format!("job {}\n", hash);
    if let Some(name) = name {
        shown.push_str(&format!("Name: {}\n", name));
    }
    shown.push_str(&format!("Source: {}\n\n", source));
    for line in text.lines().take(5) {
        shown.push_str(&format!("    {}\n", line));
    }
    shown.push_str(&format!("\nThe whole text: git cat-file blob {}\n\n", hash));
    shown
}

/// The line that says a job is in no plan, and how to put it in one.
fn in_no_plan(hash: &str) -> String {
    format!(
        "{} is a job in no plan: wb plan -b <plan> {} puts it in one\n",
        &hash[..7],
        &hash[..7]
    )
}

#[test]
fn test_WB_STATUS_166_a_jobs_whole_hash_shows_the_job_names_its_plan_and_shows_the_plans_status() {
    let bench = bench();
    ok(&bench.add(&["-F", "-", "--name", "brakes"], LONG));
    let hash = bench.hash_of(LONG);
    ok(&bench.wb(&["plan", "-b", "fixes", &hash]));
    let fixes = bench.plan_hash("fixes");
    let plan = bench.wb(&["status", &fixes]);
    assert!(plan.out.contains(&fixes[..12]), "{}{}", plan.out, plan.err);

    let said = bench.wb(&["status", &hash]);

    assert_eq!(said.code, plan.code, "{}{}", said.out, said.err);
    assert_eq!(
        said.out,
        format!(
            "{}{} is a job of plan {}: wb status {}\n\n{}",
            job_shown(&hash, Some("brakes"), "none", LONG),
            &hash[..7],
            &fixes[..12],
            &fixes[..12],
            plan.out
        )
    );
    assert_eq!(said.err, plan.err);
}

#[test]
fn test_WB_STATUS_166_a_prefix_of_7_that_one_job_alone_has_is_taken_as_the_whole_hash() {
    let bench = bench();
    ok(&bench.add(&["-F", "-", "--name", "brakes"], LONG));
    let hash = bench.hash_of(LONG);
    ok(&bench.wb(&["plan", "-b", "fixes", &hash]));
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
fn test_WB_STATUS_166_a_job_in_no_plan_is_shown_and_said_to_be_in_no_plan_with_0() {
    let bench = bench();
    bench.added(OTHER, &[]);
    let hash = bench.hash_of(OTHER);

    let said = bench.wb(&["status", &hash]);

    ok(&said);
    assert_eq!(
        said.out,
        format!("{}{}", job_shown(&hash, None, "none", OTHER), in_no_plan(&hash))
    );
    assert!(!said.out.contains("Plans in the flow"), "{}", said.out);
}

#[test]
fn test_WB_STATUS_166_a_job_taken_in_with_hash_only_is_shown_with_no_text_and_says_the_text_is_not_kept() {
    let bench = bench();
    // Since #520 `--hash-only` is refused: a job of it is one taken in before, written here as `wb add --hash-only` wrote
    // it, a signed commit whose tree holds `job.yml` alone.
    let hash = bench.hash_only_job_of_before(LONG);

    let said = bench.wb(&["status", &hash]);

    ok(&said);
    assert_eq!(
        said.out,
        format!(
            "job {}\nSource: none\n\nThe text is not kept: the job was taken in with --hash-only\n\n{}",
            hash,
            in_no_plan(&hash)
        )
    );
    assert!(!said.out.contains("Line one"), "{}", said.out);
}

#[test]
fn test_WB_STATUS_166_a_prefix_two_jobs_share_is_refused_with_1_naming_both() {
    let bench = bench();
    bench.added(TWIN_ONE, &[]);
    bench.added(TWIN_TWO, &[]);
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
    ok(&said);
    assert!(
        said.out.starts_with(&format!("job {}\n", one)),
        "{}{}",
        said.out,
        said.err
    );
}

#[test]
fn test_WB_STATUS_166_the_forms_for_scripts_print_nothing_for_a_job_name_its_plan_in_one_line_and_end_with_1() {
    let bench = bench();
    ok(&bench.add(&["-F", "-", "--name", "brakes"], LONG));
    bench.added(OTHER, &[]);
    let (planned, alone) = (bench.hash_of(LONG), bench.hash_of(OTHER));
    ok(&bench.wb(&["plan", "-b", "fixes", &planned]));
    let fixes = bench.plan_hash("fixes");

    for form in [&["-s"][..], &["--porcelain"][..], &["--format", "json"][..]] {
        for (hash, line) in [
            (
                &planned,
                format!(
                    "wb status: {} is a job of plan {}: wb status {}\n",
                    &planned[..7],
                    &fixes[..12],
                    &fixes[..12]
                ),
            ),
            (&alone, format!("wb status: {}", in_no_plan(&alone))),
        ] {
            let mut args = vec!["status", hash.as_str()];
            args.extend(form);
            let said = bench.wb(&args);
            assert_eq!(said.code, 1, "{:?}: {}{}", args, said.out, said.err);
            assert_eq!(said.out, "", "{:?}", args);
            assert!(said.err.contains(&line), "{:?}: {}", args, said.err);
        }
    }
}

#[test]
fn test_WB_STATUS_165_a_jobs_name_a_job_taken_out_and_a_prefix_of_6_are_no_plan() {
    let bench = bench();
    bench.added(TEXT, &["--name", "brakes"]);
    bench.added(OTHER, &[]);
    let (named, other) = (bench.hash_of(TEXT), bench.hash_of(OTHER));
    ok(&bench.wb(&["rm", &other]));

    for name in ["brakes", &other, &other[..7], &named[..6]] {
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
fn test_WB_JOB_256_hash_only_is_refused_by_name_by_wb_plan_and_wb_add_and_names_the_pointer_job() {
    let bench = bench();
    let hash = bench.hash_of(TEXT);

    let plan = bench.plan(&["-b", "brakes", "-m", TEXT.trim_end(), "--hash-only"]);
    let add = bench.add(&["-m", TEXT.trim_end(), "--hash-only"], "");

    for (said, command) in [(&plan, "wb plan"), (&add, "wb add")] {
        refused(&bench, said, command, "");
        assert!(said.err.contains("--hash-only"), "{}: {}", command, said.err);
        assert!(said.err.contains("pointer job"), "{}: {}", command, said.err);
    }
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
        let add = bench.add(&["-m", TEXT.trim_end()], "");

        let Err(why) = read else {
            panic!("{}: the organisation's file was read", value)
        };
        assert!(why.contains("hash_only"), "{}: {}", value, why);
        assert!(why.contains("pointer job"), "{}: {}", value, why);
        for (said, command) in [(&plan, "wb plan"), (&add, "wb add")] {
            refused(&bench, said, command, "");
            assert!(said.err.contains("hash_only"), "{}: {}: {}", value, command, said.err);
            assert!(said.err.contains("pointer job"), "{}: {}: {}", value, command, said.err);
        }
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
    bench.added(OTHER, &["--name", "doors"]);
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
    bench.added(OTHER, &["--name", "doors"]);
    let before = bench.refs();

    for (said, command) in [
        (bench.plan(&["--hash-only"]), "wb plan"),
        (bench.plan(&["-a", "--hash-only"]), "wb plan"),
        (bench.plan(&["-b", "brakes", "--hash-only"]), "wb plan"),
        (bench.plan(&["-b", "brakes", "--hash-only", "doors"]), "wb plan"),
        (bench.add(&["--hash-only"], ""), "wb add"),
        (bench.add(&["--hash-only", "-e", "doors"], ""), "wb add"),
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
    assert!(
        watchbill::job::is_hash(plan),
        "the plan's ref is not named by a hash: {}",
        plan
    );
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
fn test_WB_JOB_273_a_plans_name_names_no_plan_to_plan_show_or_status() {
    let bench = bench();
    bench.taken_in("brakes", TEXT, &[]);
    let plan = bench.plan_hash("brakes");
    let before = bench.all_refs();

    for command in [&["plan", "show", "brakes"][..], &["status", "brakes"][..]] {
        let said = bench.wb(command);
        assert_eq!(said.code, 1, "{:?}: {}{}", command, said.out, said.err);
        assert_eq!(said.out, "", "{:?}", command);
        assert!(!said.err.contains(&plan[..12]), "{:?}: {}", command, said.err);
    }
    assert_eq!(bench.all_refs(), before, "a ref was written");
}

#[test]
fn test_WB_JOB_274_no_ref_under_refs_watchbill_aliases_is_written() {
    let bench = bench();

    bench.taken_in("brakes", TEXT, &[]);
    bench.taken_in("brakes", OTHER, &[]);
    bench.added(MORE, &[]);
    ok(&bench.plan(&["-b", "doors", &bench.hash_of(MORE)]));

    assert_eq!(bench.git(&["for-each-ref", "refs/watchbill/aliases/"]), "");
    let refs = bench.all_refs();
    assert!(!refs.contains("aliases"), "{}", refs);
    // Each plan is there under its hash alone.
    let plans = bench.plan_names();
    assert_eq!(plans.len(), 2, "{}", refs);
    assert!(plans.iter().all(|plan| watchbill::job::is_hash(plan)), "{:?}", plans);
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
    bench.added(OTHER, &[]);
    // The ref of the issue 54 (#282), a ref of stamps alone.
    bench.git(&["update-ref", &format!("{}54", PLANS), "main"]);
    let before = bench.all_refs();

    for args in [
        vec!["-b", "54", "-m", MORE.trim_end()],
        vec!["-b", "54", &bench.hash_of(OTHER)],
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

// ---- #655: a job is taken in only into a plan; refs/watchbill/jobs/ is read once, to say how to move it ----

impl Bench {
    /// A job of `text` as `wb add` wrote it before #655: `refs/watchbill/jobs/<hash>`, and `refs/watchbill/jobs/<name>`
    /// where `name` is given, at one commit signed with Ada's key, whose tree holds `job.yml` with `text: kept` and the
    /// blob of the text as `text`. Written by git, since `wb add` writes no job since #655. Its hash.
    fn job_of_before(&self, text: &str, name: Option<&str>) -> String {
        let yaml = |value: &str| watchbill::init::yaml_value(value);
        let with_input = |args: &[&str], input: &[u8]| -> String {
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
        };
        let hash = with_input(&["hash-object", "-w", "--stdin"], text.as_bytes());
        let yml = format!(
            "# A job of Watchbill, written by `wb add` (docs/revision.md, point 15).\nhash: {}\ntext: {}\nsource: none\nlevel: internal\nby: {}\ntime: {}\n",
            yaml(&hash),
            yaml("kept"),
            yaml("Ada Lovelace <ada@example.org>"),
            yaml("2026-12-01T00:00:00Z")
        );
        let blob = with_input(&["hash-object", "-w", "--stdin"], yml.as_bytes());
        let tree = with_input(
            &["mktree"],
            format!("100644 blob {}\tjob.yml\n100644 blob {}\ttext\n", blob, hash).as_bytes(),
        );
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
