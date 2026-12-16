//! Flags take git's short forms (#285): `-n` for `--dry-run` of `wb upgrade` and `--no-commit` of `wb accept`,
//! and `-q` / `--quiet` for every command, which leaves out the lines that only inform and never a
//! refusal, what a command says before it writes, or the output a script reads.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const GOOD: &str = "issue: '54'
from: 3f0c1d9e
requirements:
  - id: '54.1'
    text: The tool reads the file.
    source: the goal
interface: |
  fn read(path: &str) -> String
changes: [src/issue.rs]
reads:
  tester: []
  coder: []
  reviewer: []
  fixer: []
existing_tests_changed: []
questions: []
";

const ACCEPTED: &str = ".watchbill/plans/54.accepted";
const ORG: &str = "levels: [public, internal, confidential]
runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
default: stand-in
";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn out_of(run: &Output) -> String {
    text(&run.stdout)
}

fn err_of(run: &Output) -> String {
    String::from_utf8_lossy(&run.stderr).to_string()
}

fn say(folder: &Path, args: &[&str]) -> String {
    let run = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(env())
        .stderr(Stdio::null())
        .output()
        .expect("git could not be started");
    text(&run.stdout)
}

fn count(folder: &Path) -> usize {
    say(folder, &["rev-list", "--count", "HEAD"]).trim().parse().unwrap()
}

/// A repository set up by `wb init --yes` and committed, with a git identity.
fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    git(&folder.path, &["add", "--all", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Watchbill"]);
    // An acceptance is refused, and `wb check` does not hold, without `.watchbill/signers` (#323).
    signing(&folder.path);
    folder
}

/// A set-up repository on the branch `plan-54`, with the plan's file on the plan's ref (#404), and nothing of it on the
/// branch.
fn on_the_branch() -> Folder {
    let folder = set_up();
    git(&folder.path, &["checkout", "-q", "-b", "plan-54"]);
    file_on_ref(&folder.path, "54", GOOD);
    folder
}

/// A set-up repository where a file of the revision is gone and committed, so that `wb upgrade` has a write to say.
fn upgradable() -> Folder {
    let folder = set_up();
    fs::remove_file(folder.path.join(".watchbill/revision/roles/fixer.md")).unwrap();
    git(&folder.path, &["add", "--all", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "A file of the revision is gone"]);
    folder
}

fn files(folder: &Path) -> BTreeSet<String> {
    let found = say(folder, &["ls-files", "--others", "--cached", "--modified", "--deleted"]);
    found.lines().map(str::to_string).collect()
}

// ---- WB-CMD-37: wb upgrade -n ----

#[test]
fn test_WB_CMD_37_upgrade_n_does_what_dry_run_does() {
    let folder = upgradable();
    let before = files(&folder.path);

    let long = wb(&folder.path, &["upgrade", "--dry-run"], "");
    let short = wb(&folder.path, &["upgrade", "-n"], "");

    assert_eq!(code(&long), Some(0), "{}", err_of(&long));
    assert_eq!(code(&short), Some(0), "{}", err_of(&short));
    assert_eq!(out_of(&short), out_of(&long));
    assert!(
        out_of(&short)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains("add .watchbill/revision/roles/fixer.md"),
        "{}",
        out_of(&short)
    );
    assert!(
        out_of(&short).contains("--dry-run: Nothing written."),
        "{}",
        out_of(&short)
    );
    assert!(!folder.path.join(".watchbill/revision/roles/fixer.md").exists());
    assert_eq!(files(&folder.path), before);
}

#[test]
fn test_WB_CMD_37_upgrade_n_and_dry_run_together_are_given_twice() {
    let folder = upgradable();

    for args in [
        &["upgrade", "-n", "--dry-run"][..],
        &["upgrade", "--dry-run", "-n"][..],
        &["upgrade", "-n", "-n"][..],
    ] {
        let run = wb(&folder.path, args, "");
        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert!(err_of(&run).contains("is given twice"), "{:?}: {}", args, err_of(&run));
    }
    assert!(!folder.path.join(".watchbill/revision/roles/fixer.md").exists());
}

// ---- WB-CMD-38: wb accept -n ----

#[test]
fn test_WB_CMD_38_accept_n_does_what_no_commit_does() {
    let folder = on_the_branch();
    let before = count(&folder.path);

    let run = wb(&folder.path, &["accept", "-n", "54"], "");

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    // Since #404 the acceptance is the tag on the plan's ref: no `.accepted`, no commit, and no notice, as with
    // `--no-commit`.
    assert!(!folder.path.join(ACCEPTED).exists());
    assert!(!acceptance_tags(&folder.path, "54").is_empty());
    assert_eq!(count(&folder.path), before);
    assert!(
        out_of(&run).contains("no [accepted] notice is posted, as --no-commit was given"),
        "{}",
        out_of(&run)
    );
}

#[test]
fn test_WB_CMD_38_accept_n_passes_the_commit_checks_as_no_commit_does_and_no_other() {
    // As `--no-commit`, it passes the checks of the commit alone: a file staged before does not stop it.
    let folder = on_the_branch();
    put(&folder.path, "other.txt", "staged\n");
    git(&folder.path, &["add", "--", "other.txt"]);

    let long = wb(&folder.path, &["accept", "--no-commit", "54"], "");
    let long_out = out_of(&long);
    // Since #404 no `.accepted` is written: the tag is the acceptance.
    assert!(!folder.path.join(ACCEPTED).exists());
    // Since #323 each acceptance is a signed tag too, named by the acceptance: the first run's goes with it.
    for tag in say(&folder.path, &["tag", "--list", "watchbill/accept/54/*"]).lines() {
        git(&folder.path, &["tag", "-d", tag]);
    }
    let short = wb(&folder.path, &["accept", "-n", "54"], "");

    // The time of the acceptance is the one thing that differs between two runs, and with it the name of its tag.
    let tag = "refs/tags/watchbill/accept/54/";
    let untagged = |line: &str| match line.find(tag) {
        Some(at) => format!(
            "{}{}",
            &line[..at + tag.len()],
            &line[(at + tag.len() + 12).min(line.len())..]
        ),
        None => line.to_string(),
    };
    let untimed = |out: &str| {
        out.lines()
            .filter(|line| !line.starts_with("time: "))
            .map(untagged)
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(code(&long), code(&short));
    assert_eq!(untimed(&long_out), untimed(&out_of(&short)));
}

/// A repository for `wb plan -b`, in the test process, as `tests/plan.rs` makes it, and for a plan of 0.12.0.
struct Bench {
    repo: Folder,
    org: PathBuf,
    _org_folder: Folder,
}

fn bench() -> Bench {
    let repo = repository(None);
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml = read(&config(&repo.path));
    yml.push_str("confidentiality: internal\n");
    fs::write(config(&repo.path), yml).unwrap();
    git(&repo.path, &["add", "--", ".watchbill"]);
    git(&repo.path, &["commit", "-q", "-m", "Watchbill"]);
    git(&repo.path, &["branch", "-M", "main"]);
    git(&repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo.path,
        &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"],
    );
    // Nothing that needs a signature counts without `.watchbill/signers` on the default branch (#323).
    signing(&repo.path);
    let org_folder = folder_named("org");
    let org = org_folder.path.join("organisation.yml");
    fs::write(&org, ORG).unwrap();
    Bench {
        repo,
        org,
        _org_folder: org_folder,
    }
}

impl Bench {
    /// `wb plan` with the words after `plan`, in the test process: its status, standard output and standard error.
    fn plan(&self, args: &[&str]) -> (i32, String, String) {
        let words: Vec<OsString> = args.iter().map(OsString::from).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::plan_on(&words, &self.repo.path, &self.org, &mut out, &mut err);
        (status, text(&out), text(&err))
    }

    /// The branch `plan-54` from `main`, checked out, and the plan's file on the plan's ref (#404). A planner's round
    /// lasts more than a second: the round starts in the next second.
    fn planned(&self) {
        let plan = plan_hash_of(&self.repo.path, "54");
        std::thread::sleep(std::time::Duration::from_millis(1100));
        git(&self.repo.path, &["checkout", "-q", "-b", "plan-54", "main"]);
        git(&self.repo.path, &["update-ref", "refs/remotes/origin/plan-54", "HEAD"]);
        // Since #365 a plan's file is accepted only after a planner round that read every job of its plan; the round
        // writes the file on the ref after its stamp.
        planner_read(&self.repo.path, &plan);
        file_on_ref(&self.repo.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    }
}

#[test]
fn test_WB_CMD_38_accept_n_of_a_plan_s_file_does_what_no_commit_does() {
    let bench = bench();
    let plan = plan_named(&bench.repo.path, "54", "The brakes hold.");
    bench.planned();
    let before = count(&bench.repo.path);

    let run = wb(&bench.repo.path, &["accept", "-n", &plan], "");

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    // Since #404 the acceptance is the tag on the plan's ref, and nothing is written on the branch.
    assert!(!bench.repo.path.join(ACCEPTED).exists());
    assert!(!acceptance_tags(&bench.repo.path, &plan).is_empty());
    assert_eq!(count(&bench.repo.path), before);
}

// ---- WB-CMD-39: -q / --quiet is taken by every command, by one reading ----

/// Each command with the words it needs, run in a folder that is no repository.
// `wb add` and `wb rm` went with #655: a job is taken in by `wb plan -b`.
const COMMANDS: [&[&str]; 18] = [
    &["init"],
    &["check"],
    &["upgrade"],
    &["plan", "list"],
    &["plan", "show", "54"],
    &["plan", "edit", "54"],
    &["plan", "-b", "fixes", "-m", "x"],
    &["plan", "remove", "54"],
    &["accept", "54"],
    &["start", "coder", "54"],
    &["start", "--list"],
    &["status"],
    &["view", "54", "coder"],
    &["answer", "54"],
    &["clean"],
    &["prompt", "coder", "54"],
    &["revision"],
    &["compare", "a", "b"],
];

#[test]
fn test_WB_CMD_39_each_command_takes_q_and_quiet() {
    let folder = folder();
    for flag in ["-q", "--quiet"] {
        for words in COMMANDS {
            let mut args: Vec<&str> = words.to_vec();
            args.push(flag);
            let run = wb(&folder.path, &args, "");
            let said = err_of(&run);
            assert!(
                !said.contains("is not known") && !said.contains("is not taken") && !said.contains("not a role"),
                "{:?}: {}",
                args,
                said
            );
            assert!(!said.contains("a fault in wb"), "{:?}: {}", args, said);
            // Used rightly, or refused for another reason: not a word of the command line that was wrong.
            assert!(matches!(code(&run), Some(0..=2)), "{:?}", args);
        }
    }
}

#[test]
fn test_WB_CMD_39_q_given_twice_or_with_a_value_ends_with_2_and_the_usage() {
    let folder = folder();
    for words in COMMANDS {
        for twice in [
            ["-q", "-q"],
            ["-q", "--quiet"],
            ["--quiet", "-q"],
            ["--quiet", "--quiet"],
        ] {
            let mut args: Vec<&str> = words.to_vec();
            args.extend(twice);
            let run = wb(&folder.path, &args, "");
            assert_eq!(code(&run), Some(2), "{:?}", args);
            let said = if twice[0] == twice[1] {
                format!("'{}' is given twice", twice[0])
            } else {
                "'-q' and '--quiet' are both given".to_string()
            };
            assert!(err_of(&run).contains(&said), "{:?}: {}", args, err_of(&run));
            assert!(err_of(&run).contains("usage:"), "{:?}", args);
        }
        let mut args: Vec<&str> = words.to_vec();
        args.push("--quiet=yes");
        let run = wb(&folder.path, &args, "");
        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert!(err_of(&run).contains("--quiet=yes"), "{:?}: {}", args, err_of(&run));
    }
}

#[test]
fn test_WB_CMD_39_q_stands_with_the_other_flags_in_any_place() {
    let folder = upgradable();

    let before = wb(&folder.path, &["upgrade", "-q", "-n"], "");
    let after = wb(&folder.path, &["upgrade", "-n", "-q"], "");

    assert_eq!(code(&before), Some(0), "{}", err_of(&before));
    assert_eq!(out_of(&before), out_of(&after));
}

#[test]
fn test_WB_CMD_39_the_short_form_is_read_once_in_the_source() {
    // One parser of -q for all commands: the word is matched in one place of `src/lib.rs`.
    let source = fs::read_to_string(root().join("src/lib.rs")).unwrap();
    let places = source
        .lines()
        .filter(|line| line.contains("Word::Short('q')") || line.contains("option == \"quiet\""))
        .count();
    assert!(places <= 2, "{} places read -q", places);
    assert!(places >= 1);
}

// ---- WB-CMD-40: -q leaves out the lines that only inform ----

#[test]
fn test_WB_CMD_335_init_q_leaves_out_what_it_wrote_and_says_what_it_will_write() {
    let folder = repository(None);

    let plain = wb(&folder.path, &["init", "--yes"], "");
    let again = repository(None);
    let quiet = wb(&again.path, &["init", "--yes", "-q"], "");

    assert_eq!(code(&plain), Some(0));
    assert_eq!(code(&quiet), Some(0), "{}", err_of(&quiet));
    assert!(
        out_of(&plain).contains("Wrote ") && out_of(&plain).contains("Keep them under version control"),
        "{}",
        out_of(&plain)
    );
    assert!(out_of(&quiet).contains("About to write"), "{}", out_of(&quiet));
    assert!(
        !out_of(&quiet).contains("Wrote ") && out_of(&quiet).contains("Keep them under version control"),
        "{}",
        out_of(&quiet)
    );
    assert!(config(&again.path).exists());
}

#[test]
fn test_WB_CMD_335_check_q_says_nothing_where_it_holds_and_everything_where_it_does_not() {
    let folder = set_up();

    let holds = wb(&folder.path, &["check", "-q"], "");

    assert_eq!(code(&holds), Some(0), "{}", out_of(&holds));
    assert_eq!(out_of(&holds), "");
    fs::write(folder.path.join(".watchbill/revision/roles/fixer.md"), "changed\n").unwrap();
    let plain = wb(&folder.path, &["check"], "");
    let quiet = wb(&folder.path, &["check", "-q"], "");
    assert_eq!(code(&quiet), Some(1));
    assert_eq!(out_of(&quiet), out_of(&plain));
}

#[test]
fn test_WB_CMD_335_upgrade_q_says_each_write_first_and_leaves_out_what_follows() {
    let folder = upgradable();

    let run = wb(&folder.path, &["upgrade", "-q"], "");

    assert_eq!(code(&run), Some(0), "{}{}", out_of(&run), err_of(&run));
    let out = out_of(&run);
    assert!(
        out.contains("It writes these, in this order:")
            && out
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("add .watchbill/revision/roles/fixer.md"),
        "{}",
        out
    );
    assert!(
        !out.contains("Written.") && !out.contains("The check of wb check"),
        "{}",
        out
    );
    assert!(
        out.contains("Nothing is committed.") && out.contains("(#186)") && out.contains("git add --all"),
        "{}",
        out
    );
    assert!(folder.path.join(".watchbill/revision/roles/fixer.md").exists());
}

#[test]
fn test_WB_CMD_335_upgrade_q_leaves_out_nothing_to_do() {
    let folder = set_up();

    let plain = wb(&folder.path, &["upgrade"], "");
    let quiet = wb(&folder.path, &["upgrade", "-q"], "");

    assert!(out_of(&plain).contains("Nothing to do"), "{}", out_of(&plain));
    assert_eq!(code(&quiet), Some(0));
    assert_eq!(out_of(&quiet), "");
}

#[test]
fn test_WB_CMD_335_a_refusal_is_said_with_q() {
    let folder = upgradable();
    put(
        &folder.path,
        ".watchbill/revision/models.yml",
        "changed, not committed\n",
    );

    let run = wb(&folder.path, &["upgrade", "-q"], "");

    assert_eq!(code(&run), Some(1));
    assert!(err_of(&run).contains("wb upgrade: limit: "), "{}", err_of(&run));
    let outside = wb(&self::folder().path, &["check", "-q"], "");
    assert_eq!(code(&outside), Some(2));
    assert!(
        err_of(&outside).contains("not in a git repository"),
        "{}",
        err_of(&outside)
    );
}

#[test]
fn test_WB_CMD_335_accept_q_says_what_it_will_write_and_leaves_out_the_rest() {
    let folder = on_the_branch();
    let head = say(&folder.path, &["rev-parse", "HEAD"]);

    let run = wb(&folder.path, &["accept", "-v", "-q", "54"], "");

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    let out = out_of(&run);
    // Since #404 what it writes is the signed tag on the plan's ref, said first; nothing is committed.
    let tag = acceptance_tags(&folder.path, "54");
    assert!(
        out.contains(&format!("will make the signed tag {} on the commit", tag)),
        "{}",
        out
    );
    assert!(
        !out.contains("is accepted.") && !out.contains("committed .watchbill"),
        "{}",
        out
    );
    // Changed by #708 (WB-TASK-257): `wb accept` pushes its tag, and no longer says that it pushes nothing. The bench
    // has no remote, so the command that pushes the tag is still said, with `-q` too.
    assert!(!out.contains("wb pushes nothing"), "{}", out);
    assert!(out.contains(&format!("git push origin {}", tag)), "{}", out);
    assert!(!folder.path.join(ACCEPTED).exists());
    assert_eq!(say(&folder.path, &["rev-parse", "HEAD"]), head);
}

#[test]
fn test_WB_CMD_335_accept_n_q_keeps_the_command_to_commit_the_acceptance() {
    let folder = on_the_branch();

    let run = wb(&folder.path, &["accept", "-n", "-q", "54"], "");

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    // Since #404 nothing is committed: `-n` keeps the push of the tag and that no notice is posted.
    let tag = acceptance_tags(&folder.path, "54");
    assert!(out_of(&run).contains("will make the signed tag"), "{}", out_of(&run));
    assert!(
        out_of(&run).contains("no [accepted] notice is posted, as --no-commit was given")
            && out_of(&run).contains(&format!("git push origin {}", tag)),
        "{}",
        out_of(&run)
    );
    assert!(!out_of(&run).contains("is accepted."), "{}", out_of(&run));
}

#[test]
fn test_WB_CMD_335_accept_q_of_a_file_that_is_not_there_is_refused_and_said() {
    let folder = set_up();

    let run = wb(&folder.path, &["accept", "-q", "54"], "");

    assert_ne!(code(&run), Some(0));
    assert!(!err_of(&run).is_empty());
    assert!(!err_of(&run).contains("is not known"), "{}", err_of(&run));
}

#[test]
fn test_WB_CMD_335_plan_b_q_says_what_it_writes_and_leaves_out_what_it_wrote() {
    let bench = bench();

    let (status, out, err) = bench.plan(&["-b", "54", "-m", "The brakes hold.", "-v", "-q"]);

    assert_eq!(status, 0, "{}{}", out, err);
    assert!(
        out.contains("It writes:") && out.contains("the ref refs/watchbill/plans/<the hash of the commit> made at it"),
        "{}",
        out
    );
    assert!(!out.contains("Wrote ") && !out.contains("the text is "), "{}", out);
    let plan = plan_hash_of(&bench.repo.path, "54");
    assert!(!say(
        &bench.repo.path,
        &["rev-parse", &format!("refs/watchbill/plans/{}", plan)]
    )
    .is_empty());
    // The same text again is nothing to do, which only informs.
    let (status, out, _) = bench.plan(&["-b", "54", "-m", "The brakes hold.", "-q"]);
    assert_eq!(status, 0);
    assert_eq!(out, "");
}

#[test]
fn test_WB_CMD_335_plan_remove_q_says_what_it_writes_and_leaves_out_what_it_wrote() {
    let bench = bench();
    let plan = plan_named(&bench.repo.path, "54", "The brakes hold.");

    let run = wb(&bench.repo.path, &["plan", "remove", "-q", &plan], "");

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(out_of(&run).contains("It writes:"), "{}", out_of(&run));
    assert!(!out_of(&run).contains("Wrote "), "{}", out_of(&run));
}

#[test]
fn test_WB_CMD_335_plan_accept_q_leaves_out_what_follows_the_write() {
    let bench = bench();
    let plan = plan_named(&bench.repo.path, "54", "The brakes hold.");
    bench.planned();

    let run = wb(&bench.repo.path, &["accept", &plan, "-v", "-q"], "");

    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(
        out_of(&run).contains("wb accept: will make the signed tag"),
        "{}",
        out_of(&run)
    );
    assert!(
        !out_of(&run).contains("is accepted.") && !out_of(&run).contains("committed .watchbill"),
        "{}",
        out_of(&run)
    );
}

// ---- WB-CMD-41: where a command prints nothing that only informs, -q changes nothing ----

#[test]
fn test_WB_CMD_336_where_nothing_only_informs_q_changes_nothing() {
    let bench = bench();
    let plan = plan_named(&bench.repo.path, "54", "The brakes hold.");
    for words in [
        &["status"][..],
        &["plan", "list"][..],
        &["plan", "show", &plan][..],
        &["start", "--list"][..],
        &["revision"][..],
        &["prompt", "coder", &plan, "--parts"][..],
    ] {
        let plain = wb(&bench.repo.path, words, "");
        let mut args = words.to_vec();
        args.push("-q");
        let quiet = wb(&bench.repo.path, &args, "");
        assert_eq!(code(&quiet), code(&plain), "{:?}", words);
        assert_eq!(out_of(&quiet), out_of(&plain), "{:?}", words);
        assert_eq!(err_of(&quiet), err_of(&plain), "{:?}", words);
    }
}

// ---- WB-CMD-42, 43 and 44: the usage, the man pages and the completion name each ----

fn built() -> Vec<String> {
    watchbill::layout::COMMANDS
        .iter()
        .filter(|command| watchbill::layout::planned(command.name).is_none())
        .map(|command| command.name.to_string())
        .collect()
}

/// The commands whose usage names `-n`, with the flag of each.
// `wb plan accept` and its `-n` went with #365: `wb accept` accepts the plan's file.
const WITH_N: [&str; 3] = ["upgrade", "accept", "clean"];

fn help(command: &str) -> String {
    watchbill::layout::help_of(command, watchbill::USAGE).unwrap()
}

#[test]
fn test_WB_CMD_337_the_usage_and_the_help_of_each_command_name_q_and_quiet() {
    // 17 since #658 cut `wb checkout`, 15 since #655 cut `wb add` and `wb rm`.
    assert_eq!(built().len(), 15);
    for command in built() {
        let words: Vec<String> = help(&command)
            .split(|c: char| c.is_whitespace() || "[]()|".contains(c))
            .map(String::from)
            .collect();
        assert!(words.iter().any(|word| word == "-q"), "{}", command);
        assert!(words.iter().any(|word| word == "--quiet"), "{}", command);
    }
}

#[test]
fn test_WB_CMD_337_the_usage_names_n_for_dry_run_and_no_commit() {
    for command in WITH_N {
        let words: Vec<String> = help(command)
            .split(|c: char| c.is_whitespace() || "[]()|".contains(c))
            .map(String::from)
            .collect();
        assert!(words.iter().any(|word| word == "-n"), "{}: {}", command, help(command));
    }
    assert!(help("upgrade").contains("[--dry-run | -n]"), "{}", help("upgrade"));
    assert!(help("accept").contains("[--no-commit | -n]"), "{}", help("accept"));
    // No `-n` is left in `wb plan`: its `-b` is git's `checkout -b` (#365), and a job is taken in only by it (#655).
    assert!(!help("plan").contains("--no-commit"), "{}", help("plan"));
    assert!(
        help("plan").contains("wb plan -b <plan> (-F <file> | -m <text>... | --from <adapter> <number>)"),
        "{}",
        help("plan")
    );
    assert!(help("clean").contains("[--dry-run | -n]"), "{}", help("clean"));
}

#[test]
fn test_WB_CMD_337_each_command_says_in_its_paragraph_what_q_leaves_out() {
    for command in built() {
        let paragraph = help(&command)
            .split("\n\n")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(paragraph.contains("-q (--quiet)"), "{}: {}", command, paragraph);
    }
}

/// A flag as roff has it.
fn roff(flag: &str) -> String {
    flag.replace('-', "\\-")
}

#[test]
fn test_WB_CMD_43_each_man_page_names_q_and_quiet_and_n_where_the_usage_does() {
    for command in built() {
        let text = fs::read_to_string(root().join(format!("packaging/man/wb-{}.1", command))).unwrap();
        // The option line is `.B \-q, \-\-quiet`: the short form as a word of its own, not inside the long one.
        assert!(
            text.lines().any(|line| line == ".B \\-q, \\-\\-quiet"),
            "wb-{}.1",
            command
        );
        let synopsis = section(&text, "SYNOPSIS").join(" ");
        assert!(
            words_of_roff(&synopsis).contains(&"-q".to_string()),
            "wb-{}.1: {}",
            command,
            synopsis
        );
    }
    // `wb plan accept -n` went with #365: `wb accept -n` takes its place.
    for (command, long) in [("upgrade", "--dry-run"), ("accept", "--no-commit")] {
        let text = fs::read_to_string(root().join(format!("packaging/man/wb-{}.1", command))).unwrap();
        let line = format!(".B {}, \\-n", roff(long));
        assert!(
            text.lines().any(|found| found == line),
            "wb-{}.1 lacks {}",
            command,
            line
        );
        assert!(
            words_of_roff(&section(&text, "SYNOPSIS").join(" ")).contains(&"-n".to_string()),
            "wb-{}.1",
            command
        );
    }
}

/// The lines of a section of a page, up to the next `.SH`.
fn section(text: &str, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix(".SH ") {
            inside = heading == name;
        } else if inside {
            found.push(line.to_string());
        }
    }
    found
}

/// The words of a text of roff, with the escapes out and the brackets and bars apart: `\-q` is the word `-q`.
fn words_of_roff(text: &str) -> Vec<String> {
    let plain = text
        .replace("\\&", "")
        .replace("\\fB", " ")
        .replace("\\fR", " ")
        .replace("\\-", "-");
    plain
        .split(|c: char| c.is_whitespace() || "[]()|,".contains(c))
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

fn completion() -> String {
    fs::read_to_string(root().join("packaging/wb.bash")).unwrap()
}

fn words_of(text: &str, name: &str) -> BTreeSet<String> {
    let start = format!("{}=\"", name);
    match text.lines().find(|line| line.starts_with(&start)) {
        Some(line) => line[start.len()..]
            .trim_end_matches('"')
            .split_whitespace()
            .map(String::from)
            .collect(),
        None => BTreeSet::new(),
    }
}

/// The short flags that `USAGE` names for a command: a word of `-` and one letter, in its lines.
fn usage_shorts(command: &str) -> BTreeSet<String> {
    let block = watchbill::USAGE.split("\n\n").next().unwrap();
    let mut found = BTreeSet::new();
    let mut inside = false;
    let mut needs_prompt = false;
    for line in block.lines().skip(1) {
        if line.starts_with("  wb ") {
            inside = line.split_whitespace().nth(1) == Some(command);
        }
        if inside {
            needs_prompt |= line.contains("the options of prompt");
            for word in line.split(|c: char| c.is_whitespace() || "[]()|<>".contains(c)) {
                if word.len() == 2 && word.starts_with('-') && !word.starts_with("--") {
                    found.insert(word.to_string());
                }
            }
        }
    }
    if needs_prompt {
        found.extend(usage_shorts("prompt"));
    }
    found
}

#[test]
fn test_WB_CMD_44_the_completion_offers_quiet_for_each_command() {
    let text = completion();
    for command in built() {
        assert!(
            words_of(&text, &format!("_wb_flags_{}", command)).contains("--quiet"),
            "{}",
            command
        );
    }
}

#[test]
fn test_WB_CMD_44_the_completion_offers_the_short_forms_the_usage_names_and_no_other() {
    let text = completion();
    for command in built() {
        let found = words_of(&text, &format!("_wb_short_{}", command));
        assert_eq!(found, usage_shorts(&command), "{}", command);
        assert!(found.contains("-q"), "{}", command);
    }
    assert!(usage_shorts("upgrade").contains("-n") && usage_shorts("clean").contains("-n"));
}

#[test]
fn test_WB_CMD_44_a_single_dash_word_is_completed_from_the_short_forms() {
    let text = completion();
    assert!(
        text.contains("_wb_short_$command"),
        "the completion does not read the short forms of the command"
    );
    assert!(text.lines().any(|line| line.contains("$cur == -*")), "{}", text);
}

// ---- WB-CMD-39: -q is taken among the options, before or after the role or the subcommand ----

#[test]
fn test_WB_CMD_39_q_before_the_role_or_the_subcommand_is_taken() {
    let bench = bench();
    plan_named(&bench.repo.path, "54", "The brakes hold.");

    let before = wb(&bench.repo.path, &["start", "-q", "--list"], "");
    let after = wb(&bench.repo.path, &["start", "--list", "-q"], "");
    assert_eq!(code(&before), Some(0), "{}", err_of(&before));
    assert_eq!(out_of(&before), out_of(&after));
    assert!(
        out_of(&before).lines().any(|line| line == "coder"),
        "{}",
        out_of(&before)
    );

    let plain = wb(&bench.repo.path, &["plan", "list"], "");
    let early = wb(&bench.repo.path, &["plan", "-q", "list"], "");
    assert_eq!(code(&early), Some(0), "{}", err_of(&early));
    assert_eq!(out_of(&early), out_of(&plain));

    // A role given after -q is the role: the start goes on to its own checks, and none of them is about -q.
    let run = wb(&bench.repo.path, &["start", "-q", "coder", "54"], "");
    assert!(
        !err_of(&run).contains("not a role") && !err_of(&run).contains("'-q'"),
        "{}",
        err_of(&run)
    );
    let twice = wb(&bench.repo.path, &["start", "-q", "coder", "54", "-q"], "");
    assert_eq!(code(&twice), Some(2));
    assert!(err_of(&twice).contains("'-q' is given twice"), "{}", err_of(&twice));
    let twice = wb(&bench.repo.path, &["plan", "-q", "list", "--quiet"], "");
    assert_eq!(code(&twice), Some(2));
    assert!(
        err_of(&twice).contains("'-q' and '--quiet' are both given"),
        "{}",
        err_of(&twice)
    );
}

// ---- WB-CMD-38: a repeated --no-commit or -n of wb accept ends with 2, as in the others ----

#[test]
fn test_WB_CMD_38_accept_refuses_a_repeated_no_commit_or_n() {
    let folder = on_the_branch();
    for args in [
        &["accept", "-n", "-n", "54"][..],
        &["accept", "--no-commit", "-n", "54"][..],
        &["accept", "--no-commit", "--no-commit", "54"][..],
    ] {
        let run = wb(&folder.path, args, "");
        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert!(err_of(&run).contains("is given twice"), "{:?}: {}", args, err_of(&run));
    }
    assert!(!folder.path.join(ACCEPTED).exists());
}

// ---- WB-CMD-40: the lines -q leaves out of wb answer, wb plan edit, wb start and wb revert ----

const QUESTION: &str = "[questions] 175.tester q1
q1: Is a clause with no test left without one?
<details>

Why it matters: nothing fails if the clause breaks.

1. Let the tester read the two files of tests.
2. Leave the clause without a test.

Suggested: 1, because the clause needs a check.

changes the plan's file: no

</details>
";

/// A set-up repository with stand-in patterns that post into `.tracker/`, and one open question on issue 175.
fn asked() -> Folder {
    let folder = set_up();
    let patterns =
        "issue_comment_bodies: \"cat .tracker/{issue}.bodies\"\nissue_comment: \"sh .tracker/post.sh {issue}\"\n";
    let mut yml = read(&config(&folder.path));
    yml.push_str(patterns);
    fs::write(config(&folder.path), yml).unwrap();
    put(&folder.path, ".git/info/exclude", ".tracker/\n");
    put(&folder.path, ".tracker/post.sh", "cat > \".tracker/posted-$1\"\n");
    git(&folder.path, &["add", "--", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Patterns"]);
    // Since #659 the question is a commit on the plan's ref, and the answers are signed with the role `answer`.
    put(
        &folder.path,
        ".watchbill/signers",
        &ada_line_with(&folder.path, "accept,start,answer"),
    );
    git(&folder.path, &["add", "--", ".watchbill/signers"]);
    git(&folder.path, &["commit", "-q", "-m", "Signers"]);
    let (first, rest) = QUESTION.split_once('\n').unwrap();
    stamps_on_ref(&folder.path, "175", &[&format!("{}\n\n{}", first, rest)]);
    folder
}

#[test]
fn test_WB_CMD_335_answer_q_says_what_it_will_write_and_leaves_out_that_it_is_written() {
    // Since #659 `wb answer` writes its answers as commits on the plan's ref and posts nothing: what was the line that
    // says they are posted is the line that says they are written.
    let full = "refs/watchbill/plans/175";
    let (one, two) = (asked(), asked());
    let before = git_text(&two.path, &["rev-parse", full]).unwrap();
    let plain = wb(&one.path, &["answer", "175", "--suggested"], "");
    let quiet = wb(&two.path, &["answer", "175", "--suggested", "-q"], "");
    let folder = two;

    assert_eq!(code(&plain), Some(0), "{}", err_of(&plain));
    assert!(err_of(&plain).contains("wb answer: wrote "), "{}", err_of(&plain));
    assert_eq!(code(&quiet), Some(0), "{}", err_of(&quiet));
    assert!(err_of(&quiet).contains("will write on"), "{}", err_of(&quiet));
    assert!(!err_of(&quiet).contains("wb answer: wrote "), "{}", err_of(&quiet));
    assert_ne!(git_text(&folder.path, &["rev-parse", full]).unwrap(), before);
    assert!(!folder.path.join(".tracker/posted-175").exists());
}

#[test]
fn test_WB_CMD_335_answer_q_leaves_out_that_there_is_no_open_question() {
    // Since #659 the plan's ref is what holds the questions: a stamp and no question.
    let folder = set_up();
    put(
        &folder.path,
        ".watchbill/signers",
        &ada_line_with(&folder.path, "accept,start,answer"),
    );
    git(&folder.path, &["add", "--", ".watchbill/signers"]);
    git(&folder.path, &["commit", "-q", "-m", "Signers"]);
    stamps_on_ref(&folder.path, "175", &["[stamp] tester round 1"]);

    let plain = wb(&folder.path, &["answer", "175"], "");
    let quiet = wb(&folder.path, &["answer", "175", "-q"], "");

    assert!(
        err_of(&plain).contains("there is no open question"),
        "{}",
        err_of(&plain)
    );
    assert_eq!(code(&quiet), Some(0));
    assert_eq!(err_of(&quiet), "");
}

/// `wb` with the editor `editor` (run by the shell with the file as its argument, as git runs it).
fn editing(folder: &Path, editor: &str, args: &[&str]) -> Output {
    let base: Vec<(String, String)> = env()
        .into_iter()
        .filter(|(name, _)| name != "VISUAL" && name != "EDITOR")
        .collect();
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(base)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_EDITOR", editor)
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started")
}

/// A bench with a plan of `wb plan -b 54` that a planner round has written the file of, and the plan's hash (#521).
fn planned_bench() -> (Bench, String) {
    let bench = bench();
    let plan = plan_named(&bench.repo.path, "54", "The brakes hold.");
    bench.planned();
    (bench, plan)
}

#[test]
fn test_WB_CMD_335_plan_edit_q_leaves_out_that_nothing_changed() {
    let (bench, plan) = planned_bench();

    let plain = editing(&bench.repo.path, "true", &["plan", "edit", &plan]);
    let quiet = editing(&bench.repo.path, "true", &["plan", "edit", &plan, "-q"]);

    assert_eq!(code(&plain), Some(0), "{}", err_of(&plain));
    assert!(out_of(&plain).contains("nothing changed in"), "{}", out_of(&plain));
    assert_eq!(code(&quiet), Some(0), "{}", err_of(&quiet));
    assert!(out_of(&quiet).contains("opens "), "{}", out_of(&quiet));
    assert!(!out_of(&quiet).contains("nothing changed"), "{}", out_of(&quiet));
}

const CHANGE: &str = "sed -i 's/^  none$/  none, changed/'";

#[test]
fn test_WB_CMD_335_plan_edit_q_says_what_it_will_commit_and_leaves_out_that_it_is_committed() {
    let (bench, plan) = planned_bench();
    let before = count(&bench.repo.path);
    let on_ref = |folder: &Path| -> usize {
        say(
            folder,
            &["rev-list", "--count", &format!("refs/watchbill/plans/{}", plan)],
        )
        .trim()
        .parse()
        .unwrap()
    };
    let ref_before = on_ref(&bench.repo.path);

    let run = editing(&bench.repo.path, CHANGE, &["plan", "edit", &plan, "-q"]);

    assert_eq!(code(&run), Some(0), "{}{}", out_of(&run), err_of(&run));
    // Since #404 the edit is a commit on the plan's ref, said first, and nothing is committed on the branch.
    assert!(
        err_of(&run).contains(&format!(
            "will write the edit of the plan's file as a commit on refs/watchbill/plans/{}",
            plan
        )),
        "{}",
        err_of(&run)
    );
    assert!(!out_of(&run).contains("committed the edit"), "{}", out_of(&run));
    assert_eq!(count(&bench.repo.path), before);
    assert_eq!(on_ref(&bench.repo.path), ref_before + 1);
}

#[test]
fn test_WB_CMD_335_plan_edit_q_keeps_that_an_acceptance_before_holds_no_longer() {
    let (bench, plan) = planned_bench();
    let run = wb(&bench.repo.path, &["accept", &plan], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));

    let run = editing(&bench.repo.path, CHANGE, &["plan", "edit", &plan, "-q"]);

    assert_eq!(code(&run), Some(0), "{}{}", out_of(&run), err_of(&run));
    assert!(
        out_of(&run).contains("acceptance") && out_of(&run).contains("no longer"),
        "{}",
        out_of(&run)
    );
    assert!(!out_of(&run).contains("committed .watchbill"), "{}", out_of(&run));
}

// ---- WB-CMD-42 and 44: wb init names -y ----

#[test]
fn test_WB_CMD_337_init_takes_y_and_the_usage_names_it() {
    assert!(help("init").contains("[--yes | -y]"), "{}", help("init"));
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "-y"], "");
    assert_eq!(code(&run), Some(0), "{}", err_of(&run));
    assert!(config(&folder.path).exists());
    assert!(usage_shorts("init").contains("-y"));
}
