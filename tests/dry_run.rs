//! `wb add -n` and `wb plan -n` (#422): what `wb add` and `wb plan` would decide, said before anything is written, and
//! nothing written. `wb add -n` says the job's name, its level and each thing that decided it, and whether the text is a
//! job already; `wb plan -n` says the plan's name, its jobs in order, its level and the runners its planner may run on.
//! Both end with 0 where the command would go through, and with 1 and the reason where it would be refused.
//!
//! The words of the report are lines of a key and its value: `name:`, `level:`, `decided by:` and `already a job:` for
//! `wb add -n`; `plan:`, `job:`, `level:` and `runner:` for `wb plan -n`.
//!
//! Each test makes its repository, its bare `origin`, its stand-ins and its own SSH key, in folders of its own: `HOME`,
//! `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point at a home folder of the test, and no ssh agent is handed on, so no
//! person's key, agent or git config is read or touched. `wb add` and `wb plan`, which `wb` as a program runs only with
//! the organisation's file of `/etc`, run in a child of this test binary with that same environment and the
//! organisation's file of the test. Nothing reaches the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::SystemTime;

const PLANS: &str = "refs/watchbill/plans/";
const JOBS: &str = "refs/watchbill/jobs/";
const ONE: &str = "The brakes hold the train on a slope of 4 %.";
const TWO: &str = "The doors close before the train moves.";
const THREE: &str = "The horn sounds at each crossing.";

/// Three runners: `near` may run the planner up to `confidential`, `far` up to `public` only, and `plain` not at all.
const ORG: &str = "levels: [public, internal, confidential]
runners:
  near:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: confidential
    planner:
      up_to: confidential
      model: claude-opus-5-5
      effort: high
  far:
    tools: another machine
    model: a stand-in
    agreement: none
    up_to: internal
    planner:
      up_to: public
      model: claude-opus-5-5
      effort: high
  plain:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
default: near
";

struct Bench {
    repo: Folder,
    origin: Folder,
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

/// What a repository holds: every ref and what it points at, every object, and every file of the work tree and of
/// `.git`, with its bytes and the time it was last changed.
#[derive(Debug, PartialEq)]
struct Held {
    refs: String,
    objects: String,
    files: Vec<(PathBuf, Vec<u8>, Option<SystemTime>)>,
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

/// The variables that make this test binary, run as a child, the runner of one command of `wb` (`Bench::child`).
const CHILD_COMMAND: &str = "WB_DRY_RUN_CHILD_COMMAND";
const CHILD_WORDS: &str = "WB_DRY_RUN_CHILD_WORDS";
const CHILD_ORG: &str = "WB_DRY_RUN_CHILD_ORG";
const CHILD_SAID: &str = "WB_DRY_RUN_CHILD_SAID";
const CHILD_TEST: &str = "a_helper_that_runs_wb_for_the_dry_run_tests_and_checks_nothing";

/// The child: `wb add` or `wb plan` in the folder it was started in, with the organisation's file of the test; what it
/// wrote in the file `CHILD_SAID` (standard output, a line `--`, standard error), and its status as the status of the
/// process. Run alone, it checks nothing.
#[test]
fn a_helper_that_runs_wb_for_the_dry_run_tests_and_checks_nothing() {
    let (Ok(command), Ok(words), Ok(org), Ok(said)) = (
        std::env::var(CHILD_COMMAND),
        std::env::var(CHILD_WORDS),
        std::env::var(CHILD_ORG),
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
    let org = PathBuf::from(org);
    let mut input = std::io::Cursor::new(Vec::new());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = match command.as_str() {
        "add" => watchbill::add(&words, &folder, &org, &mut input, &mut out, &mut err),
        // `wb plan` with the organisation's file given, as `wb add` takes it: `-n` says the runners of its planner.
        _ => watchbill::plan_on(&words, &folder, &org, &mut out, &mut err),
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

    /// `wb` as the program, in the repository.
    fn wb(&self, args: &[&str]) -> Said {
        let run = self.run_in(env!("CARGO_BIN_EXE_wb"), args, &self.repo.path);
        Said {
            code: run.status.code().unwrap_or(-1),
            out: text(&run.stdout),
            err: text(&run.stderr),
        }
    }

    /// One command of `wb` in a child of this test binary, with the bench's home and organisation's file.
    fn child(&self, command: &str, args: &[&str]) -> Said {
        let said = self.home.path.join(format!("said-{}", std::process::id()));
        let _ = fs::remove_file(&said);
        let run = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD_TEST, "--test-threads=1", "--quiet", "--nocapture"])
            .current_dir(&self.repo.path)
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

    /// `wb add` with the words given.
    fn add(&self, words: &[&str]) -> Said {
        self.child("add", words)
    }

    /// `wb plan` with the words given.
    fn plan(&self, words: &[&str]) -> Said {
        self.child("plan", words)
    }

    /// `wb add -m <text>` with the words given after it, which must end with 0; the hash of the job.
    fn job_with(&self, text: &str, more: &[&str]) -> String {
        let mut words = vec!["-m", text];
        words.extend(more);
        let said = self.add(&words);
        ok(&said);
        self.hash_of(&format!("{}\n", text))
    }

    /// `wb add -m <text>`: the hash of the job.
    fn job(&self, text: &str) -> String {
        self.job_with(text, &[])
    }

    /// The hash git gives a text as a blob, written nowhere.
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
        common::text(&child.wait_with_output().unwrap().stdout)
            .trim()
            .to_string()
    }

    /// The refs under `prefix`, one to a line.
    fn refs(&self, prefix: &str) -> String {
        self.git(&["for-each-ref", "--format=%(refname)", prefix])
    }

    /// The hash of the one plan there is, the name of its ref (#521).
    fn the_plan(&self) -> String {
        let refs = self.refs(PLANS);
        let plans: Vec<&str> = refs.lines().filter_map(|full| full.strip_prefix(PLANS)).collect();
        assert_eq!(plans.len(), 1, "{}", refs);
        plans[0].to_string()
    }

    /// What the repository holds now: its refs, its objects, and every file of it, `.git` too.
    fn held(&self) -> Held {
        let mut files = Vec::new();
        walk(&self.repo.path, &self.repo.path, &mut files);
        files.sort();
        Held {
            refs: self.git(&["for-each-ref"]),
            objects: self.git(&["cat-file", "--batch-all-objects", "--batch-check"]),
            files,
        }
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
}

/// Every file below `folder`, by its path from `root`, with its bytes and the time it was last changed.
fn walk(root: &Path, folder: &Path, files: &mut Vec<(PathBuf, Vec<u8>, Option<SystemTime>)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let meta = fs::symlink_metadata(&path).unwrap();
        if meta.is_dir() {
            walk(root, &path, files);
        } else {
            let bytes = if meta.is_file() {
                fs::read(&path).unwrap()
            } else {
                Vec::new()
            };
            files.push((
                path.strip_prefix(root).unwrap().to_path_buf(),
                bytes,
                meta.modified().ok(),
            ));
        }
    }
}

fn ok(said: &Said) {
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
}

/// The lines of `out` that start with `key`, without it.
fn values(out: &str, key: &str) -> Vec<String> {
    out.lines()
        .filter_map(|line| line.strip_prefix(key))
        .map(|value| value.trim().to_string())
        .collect()
}

/// A repository set up by `wb init --yes` and committed on `main`, at the level `internal`; `origin` a bare repository
/// of the test, to which `main` is pushed, and `origin/HEAD` naming it. `.watchbill/signers` on `main` holds Ada's line
/// with `accept` and `start`, and git signs with her key.
fn bench() -> Bench {
    let home = folder_named("home");
    fs::write(home.path.join(".gitconfig"), "").unwrap();
    let repo = folder_named("brake-controller");
    let origin = folder_named("origin.git");
    let org_folder = folder_named("org");
    let org = org_folder.path.join("organisation.yml");
    fs::write(&org, ORG).unwrap();
    let bench = Bench {
        repo,
        origin,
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
    let mut yml = read(&config(&bench.repo.path));
    yml.push_str("confidentiality: internal\n");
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
    bench.git(&["push", "-q", "origin", "main"]);
    bench.git(&["remote", "set-head", "origin", "main"]);
    bench
}

// ---- WB-JOB-76: wb add -n says the name, the level and what decided it, and whether the text is a job already ----

#[test]
fn test_WB_JOB_76_add_n_says_the_name_by_its_hash_the_level_of_the_repository_and_that_it_is_no_job_yet() {
    let bench = bench();
    let hash = bench.hash_of(&format!("{}\n", ONE));

    let said = bench.add(&["-n", "-m", ONE]);

    ok(&said);
    assert_eq!(values(&said.out, "name:"), [hash.as_str()], "{}", said.out);
    assert_eq!(values(&said.out, "level:"), ["internal"], "{}", said.out);
    // With no --level, the repository's level decides it: the line confidentiality: of watchbill.yml.
    let decided = values(&said.out, "decided by:");
    assert!(
        decided
            .iter()
            .any(|why| why.contains("confidentiality: internal") && why.contains(".watchbill/watchbill.yml")),
        "{}",
        said.out
    );
    assert_eq!(values(&said.out, "already a job:"), ["no"], "{}", said.out);
    assert!(!said.out.contains("Wrote "), "{}", said.out);
    assert_eq!(bench.refs(JOBS), "");
}

#[test]
fn test_WB_JOB_76_add_dry_run_with_name_and_level_says_both_names_and_the_level_given_as_what_decided_it() {
    let bench = bench();
    let hash = bench.hash_of(&format!("{}\n", ONE));

    let said = bench.add(&["--dry-run", "-m", ONE, "--name", "brakes", "--level", "public"]);

    ok(&said);
    let names = values(&said.out, "name:");
    assert!(names.contains(&hash), "{}", said.out);
    assert!(names.contains(&"brakes".to_string()), "{}", said.out);
    assert_eq!(values(&said.out, "level:"), ["public"], "{}", said.out);
    assert!(
        values(&said.out, "decided by:")
            .iter()
            .any(|why| why.contains("--level public")),
        "{}",
        said.out
    );
    assert_eq!(values(&said.out, "already a job:"), ["no"], "{}", said.out);
    assert_eq!(bench.refs(JOBS), "");
}

#[test]
fn test_WB_JOB_76_add_n_of_a_text_that_is_a_job_already_says_so_and_names_that_job() {
    let bench = bench();
    let hash = bench.job_with(ONE, &["--name", "brakes"]);
    let before = bench.refs(JOBS);

    let said = bench.add(&["-n", "-m", ONE]);

    ok(&said);
    let already = values(&said.out, "already a job:");
    assert_eq!(already.len(), 1, "{}", said.out);
    assert!(already[0].starts_with("yes"), "{}", said.out);
    assert!(
        already[0].contains("brakes") || already[0].contains(&hash[..12]),
        "{}",
        said.out
    );
    assert!(values(&said.out, "name:").contains(&hash), "{}", said.out);
    assert_eq!(bench.refs(JOBS), before);
}

// ---- WB-JOB-77: wb plan -n says the plan's name, its jobs in order, its level and the runners of its planner ----

#[test]
fn test_WB_JOB_77_plan_n_says_the_name_the_jobs_in_order_the_level_and_the_runners_its_planner_may_run_on() {
    let bench = bench();
    let one = bench.job(ONE);
    let two = bench.job(TWO);

    let said = bench.plan(&["-n", "-b", "fixes", &two[..7], &one]);

    ok(&said);
    // A new plan is named by its first commit, which is not written yet, and by the name `-b` gives (#521).
    let plan = values(&said.out, "plan:");
    assert_eq!(plan.len(), 1, "{}", said.out);
    assert!(plan[0].starts_with("fixes, "), "{}", said.out);
    let jobs = values(&said.out, "job:");
    assert_eq!(jobs.len(), 2, "{}", said.out);
    assert!(jobs[0].starts_with(&two[..12]), "{}", said.out);
    assert!(jobs[1].starts_with(&one[..12]), "{}", said.out);
    assert_eq!(values(&said.out, "level:"), ["internal"], "{}", said.out);
    // `near` is cleared for the planner up to confidential; `far` up to public only, below the level; `plain` not at all.
    assert_eq!(values(&said.out, "runner:"), ["near"], "{}", said.out);
    assert!(!said.out.contains("Wrote "), "{}", said.out);
    assert_eq!(bench.refs(PLANS), "");
}

#[test]
fn test_WB_JOB_77_plan_dry_run_level_is_the_highest_of_its_jobs_and_the_runners_are_those_wb_start_planner_clears() {
    let bench = bench();
    let low = bench.job_with(ONE, &["--level", "public"]);
    let high = bench.job(TWO);

    let public = bench.plan(&["--dry-run", "-b", "low", &low]);
    let mixed = bench.plan(&["--dry-run", "-b", "mixed", &low, &high]);

    ok(&public);
    ok(&mixed);
    assert_eq!(values(&public.out, "level:"), ["public"], "{}", public.out);
    assert_eq!(values(&mixed.out, "level:"), ["internal"], "{}", mixed.out);
    // The planner is cleared against the repository's level too (`wb start planner`), which is `internal` here: `far`,
    // cleared up to public, may not run the planner of this repository even for a plan of public jobs.
    assert_eq!(values(&public.out, "runner:"), ["near"], "{}", public.out);
    assert_eq!(values(&mixed.out, "runner:"), ["near"], "{}", mixed.out);
    assert_eq!(bench.refs(PLANS), "");
}

#[test]
fn test_WB_JOB_77_plan_n_of_a_plan_that_is_there_says_its_jobs_and_then_the_new_in_order() {
    let bench = bench();
    let one = bench.job(ONE);
    let two = bench.job(TWO);
    ok(&bench.plan(&["-b", "fixes", &one]));
    let before = bench.refs(PLANS);
    let plan = bench.the_plan();

    let said = bench.plan(&["-n", "-b", "fixes", &two]);

    ok(&said);
    // The plan that is there is named by its 12 digits, and by its name (#521).
    assert_eq!(
        values(&said.out, "plan:"),
        [format!("{} fixes", &plan[..12])],
        "{}",
        said.out
    );
    let jobs = values(&said.out, "job:");
    assert_eq!(jobs.len(), 2, "{}", said.out);
    assert!(jobs[0].starts_with(&one[..12]), "{}", said.out);
    assert!(jobs[1].starts_with(&two[..12]), "{}", said.out);
    assert_eq!(bench.refs(PLANS), before);
}

// ---- WB-JOB-78: 0 where it would go through, 1 and the reason where it would be refused ----

#[test]
fn test_WB_JOB_78_add_n_ends_with_1_and_the_reason_where_add_would_be_refused() {
    let bench = bench();
    bench.job_with(ONE, &["--name", "brakes"]);
    let before = bench.refs(JOBS);

    // A level above the repository's.
    let above = bench.add(&["-n", "-m", TWO, "--level", "confidential"]);
    assert_eq!(above.code, 1, "{}{}", above.out, above.err);
    assert!(above.err.contains("above"), "{}", above.err);

    // A name taken by another job.
    let taken = bench.add(&["-n", "-m", TWO, "--name", "brakes"]);
    assert_eq!(taken.code, 1, "{}{}", taken.out, taken.err);
    assert!(taken.err.contains("taken"), "{}", taken.err);

    // No key to sign the commit with.
    bench.git(&["config", "--unset", "user.signingkey"]);
    let unsigned = bench.add(&["-n", "-m", THREE]);
    assert_eq!(unsigned.code, 1, "{}{}", unsigned.out, unsigned.err);
    assert!(unsigned.err.contains("user.signingkey"), "{}", unsigned.err);

    assert_eq!(bench.refs(JOBS), before);
}

#[test]
fn test_WB_JOB_78_add_n_and_plan_n_end_with_0_where_the_command_would_go_through() {
    let bench = bench();
    let one = bench.job(ONE);

    ok(&bench.add(&["-n", "-m", TWO]));
    ok(&bench.add(&["-n", "-m", ONE]));
    ok(&bench.plan(&["-n", "-b", "fixes", &one]));
    ok(&bench.plan(&["-n", "-a"]));
    ok(&bench.plan(&["-n", &one]));
}

#[test]
fn test_WB_JOB_78_plan_n_ends_with_1_and_the_reason_where_plan_would_be_refused() {
    let bench = bench();
    let one = bench.job(ONE);
    ok(&bench.plan(&["-b", "brakes", &one]));
    let before = bench.refs(PLANS);
    let plan = bench.the_plan();

    // A job in another plan, named by its 12 digits (#521).
    let held = bench.plan(&["-n", "-b", "fixes", &one]);
    assert_eq!(held.code, 1, "{}{}", held.out, held.err);
    assert!(held.err.contains(&plan[..12]), "{}", held.err);

    // Every job is in a plan: nothing to plan.
    let nothing = bench.plan(&["--dry-run", "-a"]);
    assert_eq!(nothing.code, 1, "{}{}", nothing.out, nothing.err);
    assert!(nothing.err.contains("nothing to plan"), "{}", nothing.err);

    // A name that is a subcommand.
    let two = bench.job(TWO);
    let reserved = bench.plan(&["-n", "-b", "list", &two]);
    assert_eq!(reserved.code, 1, "{}{}", reserved.out, reserved.err);
    assert!(reserved.err.contains("list"), "{}", reserved.err);

    assert_eq!(bench.refs(PLANS), before);
}

// ---- WB-JOB-79: neither writes a ref, an object or a file ----

#[test]
fn test_WB_JOB_79_add_n_writes_no_ref_no_object_and_no_file() {
    let bench = bench();
    bench.job(ONE);
    let before = bench.held();

    for words in [
        vec!["-n", "-m", TWO],
        vec!["--dry-run", "-m", TWO, "--name", "doors", "--level", "public"],
        vec!["-n", "-m", ONE],
        vec!["-n", "-m", THREE, "--level", "confidential"],
    ] {
        let said = bench.add(&words);
        assert!(
            said.code == 0 || said.code == 1,
            "{:?}: {}{}",
            words,
            said.out,
            said.err
        );
        assert!(!said.out.contains("Wrote "), "{:?}: {}", words, said.out);
        assert_eq!(bench.held(), before, "{:?} wrote something", words);
    }

    // Without -n the same words write: what is compared would have seen it.
    ok(&bench.add(&["-m", TWO]));
    assert_ne!(bench.held(), before);
}

#[test]
fn test_WB_JOB_79_plan_n_writes_no_ref_no_object_and_no_file() {
    let bench = bench();
    let one = bench.job(ONE);
    let two = bench.job(TWO);
    ok(&bench.plan(&["-b", "brakes", &one]));
    let three = bench.job(THREE);
    let before = bench.held();

    for words in [
        vec!["-n", "-b", "fixes", two.as_str()],
        vec!["--dry-run", "-b", "brakes", two.as_str(), three.as_str()],
        vec!["-n", two.as_str()],
        vec!["-n", "-a"],
        vec!["-n", "-b", "fixes", one.as_str()],
    ] {
        let said = bench.plan(&words);
        assert!(
            said.code == 0 || said.code == 1,
            "{:?}: {}{}",
            words,
            said.out,
            said.err
        );
        assert!(!said.out.contains("Wrote "), "{:?}: {}", words, said.out);
        assert_eq!(bench.held(), before, "{:?} wrote something", words);
    }

    // Without -n the same words write: what is compared would have seen it.
    ok(&bench.plan(&["-b", "fixes", &two]));
    assert_ne!(bench.held(), before);
}

// ---- Answers to the review of #515 (#422): the output is a key and its value to a line; two answers that had no test ----

/// Every line of what `-n` says is a key and its value: the word before the first colon is one of the keys.
fn only_keys(out: &str, keys: &[&str]) {
    assert!(!out.is_empty());
    for line in out.lines() {
        let key = line.split(':').next().unwrap_or("");
        assert!(
            keys.contains(&key) && line.contains(": "),
            "not a key and its value: {:?} in {}",
            line,
            out
        );
    }
}

#[test]
fn test_WB_JOB_76_add_n_says_a_key_and_its_value_to_every_line_and_nothing_else() {
    let bench = bench();

    let said = bench.add(&["-n", "-m", ONE, "--name", "brakes"]);

    ok(&said);
    only_keys(&said.out, &["name", "level", "decided by", "already a job"]);
}

#[test]
fn test_WB_JOB_77_plan_n_says_a_key_and_its_value_to_every_line_also_where_no_runner_may_run_the_planner() {
    let bench = bench();
    let one = bench.job(ONE);

    // The repository's level is not on the organisation's list: no runner is cleared, and the reason is the level's.
    let yml = read(&config(&bench.repo.path)).replace("confidentiality: internal", "confidentiality: secret");
    fs::write(config(&bench.repo.path), yml).unwrap();
    let said = bench.plan(&["-n", "-b", "fixes", &one]);

    ok(&said);
    only_keys(&said.out, &["plan", "job", "level", "runner"]);
    let runners = values(&said.out, "runner:");
    assert_eq!(runners.len(), 1, "{}", said.out);
    assert!(runners[0].starts_with("none, "), "{}", said.out);
    assert!(
        runners[0].contains("secret"),
        "the reason names the level: {}",
        said.out
    );
    assert!(!runners[0].contains("clears none for its level"), "{}", said.out);
    assert_eq!(bench.refs(PLANS), "");
}

// These two were written after the code, which was there already: they could not be red first.
#[test]
fn test_WB_JOB_76_add_n_with_no_confidentiality_line_says_the_most_restrictive_level_decided_it() {
    let bench = bench();
    let yml = read(&config(&bench.repo.path)).replace("confidentiality: internal\n", "");
    assert!(!yml.contains("confidentiality:"));
    fs::write(config(&bench.repo.path), yml).unwrap();

    let none = bench.add(&["-n", "-m", ONE]);

    ok(&none);
    assert_eq!(values(&none.out, "level:"), ["confidential"], "{}", none.out);
    let decided = values(&none.out, "decided by:");
    assert_eq!(decided.len(), 1, "{}", none.out);
    assert!(
        decided[0].contains("most restrictive") && decided[0].contains("no confidentiality:"),
        "{}",
        none.out
    );
    assert_eq!(bench.refs(JOBS), "");
}

#[test]
fn test_WB_JOB_78_plan_n_with_no_organisation_file_ends_with_0_and_says_no_runner_is_known() {
    let bench = bench();
    let one = bench.job(ONE);
    fs::remove_file(&bench.org).unwrap();

    let said = bench.plan(&["-n", "-b", "fixes", &one]);

    ok(&said);
    only_keys(&said.out, &["plan", "job", "level", "runner"]);
    assert_eq!(values(&said.out, "level:"), ["internal"], "{}", said.out);
    let runners = values(&said.out, "runner:");
    assert_eq!(runners.len(), 1, "{}", said.out);
    assert!(runners[0].starts_with("none, "), "{}", said.out);
    assert_eq!(bench.refs(PLANS), "");
}

// A read that `wb plan` makes after the point where it would write: the text of a job kept must be in the repository.
#[test]
fn test_WB_JOB_78_plan_n_ends_with_1_where_the_text_of_a_job_is_not_in_the_repository_as_plan_does() {
    let bench = bench();
    let one = bench.job(ONE);
    let hash = bench.hash_of(&format!("{}\n", ONE));
    let object = bench.repo.path.join(".git/objects").join(&hash[..2]).join(&hash[2..]);
    fs::remove_file(&object).unwrap();

    let said = bench.plan(&["-n", "-b", "fixes", &one]);
    let real = bench.plan(&["-b", "fixes", &one]);

    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.err.contains("not in this repository"), "{}", said.err);
    assert_eq!(real.code, said.code, "{}{}", real.out, real.err);
    assert_eq!(bench.refs(PLANS), "");
}
