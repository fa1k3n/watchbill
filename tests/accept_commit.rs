//! `wb accept` of a plan's file commits nothing (#404): the file is on the plan's ref, and the acceptance is the signed
//! tag on the ref's commit that holds it. Run as a person runs it, in a repository made for the test. Before #404 it
//! committed `.accepted` alone on the plan's branch (#157), and refused a checkout on another branch: that refusal goes.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::Path;
use std::process::Command;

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

const YML: &str = ".watchbill/plans/54.yml";
const ACCEPTED: &str = ".watchbill/plans/54.accepted";
const TAGS: &str = "refs/tags/watchbill/accept/54/";

/// What git says, as the repository's own git, with its output.
fn say(folder: &Path, args: &[&str]) -> String {
    let run = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(env())
        .output()
        .expect("git could not be started");
    assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
    text(&run.stdout)
}

/// A repository set up by `wb init --yes`, on the branch `plan-54`, with the plan's file on the plan's ref (#404).
fn on_the_branch() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    git(&folder.path, &["add", "--", ".gitignore", ".watchbill"]);
    git(&folder.path, &["commit", "-q", "-m", "Set up"]);
    // An acceptance is refused without `.watchbill/signers` on the default branch (#323).
    signing(&folder.path);
    git(&folder.path, &["checkout", "-q", "-b", "plan-54"]);
    file_on_ref(&folder.path, "54", GOOD);
    folder
}

fn count(folder: &Path) -> usize {
    say(folder, &["rev-list", "--count", "HEAD"]).trim().parse().unwrap()
}

/// The acceptance tags of plan 54, one to a line.
fn tags(folder: &Path) -> String {
    say(folder, &["for-each-ref", "--format=%(refname)", TAGS])
}

/// Every file under a folder with its bytes, apart from `.git`.
fn files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, at: &Path, found: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().map(|name| name == ".git").unwrap_or(false) {
                continue;
            }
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

/// A hook of git that writes `ran` beside the repository where it runs, and ends with `code`.
fn hook(folder: &Path, name: &str, code: u8) -> std::path::PathBuf {
    let ran = folder.join("..").join(format!("{}-ran", name));
    let path = folder.join(".git/hooks").join(name);
    fs::write(&path, format!("#!/bin/sh\ntouch {}\nexit {}\n", ran.display(), code)).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    ran
}

#[test]
fn test_WB_TASK_23_the_acceptance_is_a_tag_signed_as_the_person_and_nothing_is_committed() {
    let folder = on_the_branch();
    let (before, head) = (count(&folder.path), say(&folder.path, &["rev-parse", "HEAD"]));

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(count(&folder.path), before);
    assert_eq!(say(&folder.path, &["rev-parse", "HEAD"]), head);
    let tag = tags(&folder.path);
    assert_eq!(tag.lines().count(), 1, "{}", tag);
    assert_eq!(
        say(
            &folder.path,
            &["for-each-ref", "--format=%(taggername) %(taggeremail)", TAGS]
        )
        .trim(),
        "Ada Lovelace <ada@example.org>"
    );
    assert!(
        say(&folder.path, &["cat-file", "tag", tag.trim()]).contains("by: Ada Lovelace <ada@example.org>\n"),
        "{}",
        tag
    );
    assert_eq!(say(&folder.path, &["status", "--porcelain"]), "");
    let status = wb(&folder.path, &["status", "54"], "");
    let said = text(&status.stdout);
    assert!(said.contains("  accepted"), "{}", said);
}

#[test]
fn test_WB_TASK_23_wb_accept_pushes_nothing_and_says_the_tag_is_to_be_pushed() {
    let folder = on_the_branch();
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let said = text(&run.stdout);
    assert!(said.contains(&format!("git push origin {}", TAGS)), "{}", said);
}

#[test]
fn test_WB_TASK_24_what_was_staged_before_stays_staged_and_nothing_is_committed() {
    let folder = on_the_branch();
    put(&folder.path, "src/other.rs", "fn other() {}\n");
    git(&folder.path, &["add", "--", "src/other.rs"]);
    let commits = count(&folder.path);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(count(&folder.path), commits);
    assert_eq!(
        say(&folder.path, &["diff", "--cached", "--name-only"]).trim(),
        "src/other.rs"
    );
}

#[test]
fn test_WB_TASK_25_it_says_what_it_will_make_before_it_says_it_is_made() {
    let folder = on_the_branch();

    let run = wb(&folder.path, &["accept", "-v", "54"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let said = text(&run.stdout);
    let will = said
        .find("will make the signed tag")
        .unwrap_or_else(|| panic!("{}", said));
    let done = said.find("is accepted").unwrap_or_else(|| panic!("{}", said));
    assert!(will < done, "{}", said);
    assert!(said[will..].contains(TAGS), "{}", said);
}

#[test]
fn test_WB_TASK_27_a_plan_s_file_in_the_working_tree_or_on_the_branch_is_not_read() {
    let folder = on_the_branch();
    // The branch and the working tree hold another file: the ref's is the one accepted (#404).
    let other = GOOD.replace("The tool reads the file.", "The tool reads it.");
    put(&folder.path, YML, &other);
    git(&folder.path, &["add", "-f", "--", YML]);
    git(&folder.path, &["commit", "-q", "-m", "Another file"]);
    put(
        &folder.path,
        YML,
        &GOOD.replace("The tool reads the file.", "The tool reads none."),
    );
    let before = files(&folder.path);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let tag = tags(&folder.path);
    let hash = watchbill::manifest::hash_bytes(GOOD.as_bytes());
    assert!(
        say(&folder.path, &["cat-file", "tag", tag.trim()]).contains(&format!("sha256: {}\n", hash)),
        "{}",
        tag
    );
    assert_eq!(files(&folder.path), before);
}

#[test]
fn test_WB_TASK_28_no_hook_of_a_commit_runs_and_a_failing_one_changes_nothing() {
    let folder = on_the_branch();
    let ran = hook(&folder.path, "pre-commit", 1);
    let commits = count(&folder.path);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(!ran.exists(), "a hook of a commit ran");
    assert_eq!(count(&folder.path), commits);
    assert_eq!(tags(&folder.path).lines().count(), 1);
}

#[test]
fn test_WB_TASK_28_what_was_staged_before_stays_staged_with_a_failing_hook() {
    let folder = on_the_branch();
    put(&folder.path, "src/other.rs", "fn other() {}\n");
    git(&folder.path, &["add", "--", "src/other.rs"]);
    hook(&folder.path, "pre-commit", 1);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        say(&folder.path, &["diff", "--cached", "--name-only"]).trim(),
        "src/other.rs"
    );
}

#[test]
fn test_WB_TASK_28_a_hook_that_would_add_a_file_adds_nothing() {
    let folder = on_the_branch();
    put(&folder.path, "src/z.rs", "fn z() {}\n");
    let path = folder.path.join(".git/hooks/pre-commit");
    fs::write(&path, "#!/bin/sh\ngit add -- src/z.rs\nexit 0\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    let commits = count(&folder.path);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(count(&folder.path), commits);
    assert_eq!(say(&folder.path, &["diff", "--cached", "--name-only"]), "");
}

/// `wb accept 54` run with more of the environment set.
fn wb_with(folder: &Path, extra: &[(&str, &str)]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["accept", "54"])
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .envs(extra.iter().copied())
        .output()
        .unwrap()
}

#[test]
fn test_WB_TASK_23_the_acceptance_names_the_identity_of_git_whatever_the_environment_says() {
    let folder = on_the_branch();
    let run = wb_with(
        &folder.path,
        &[
            ("GIT_AUTHOR_NAME", "Mallory"),
            ("GIT_AUTHOR_EMAIL", "m@example.org"),
            ("GIT_COMMITTER_NAME", "Mallory"),
            ("GIT_COMMITTER_EMAIL", "m@example.org"),
        ],
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let tag = tags(&folder.path);
    let body = say(&folder.path, &["cat-file", "tag", tag.trim()]);
    assert!(body.contains("by: Ada Lovelace <ada@example.org>\n"), "{}", body);
    assert!(!body.contains("by: Mallory"), "{}", body);
}

#[test]
fn test_WB_TASK_6_a_refusal_on_the_plain_path_says_nothing_of_a_write_and_commits_nothing() {
    let folder = on_the_branch();
    let asking = GOOD.replace("questions: []", "questions: [what?]");
    file_on_ref(&folder.path, "54", &asking);
    let before = files(&folder.path);
    let commits = count(&folder.path);

    let run = wb(&folder.path, &["accept", "-v", "54"], "");

    assert_eq!(code(&run), Some(1));
    assert!(!text(&run.stdout).contains("will make"), "{}", text(&run.stdout));
    assert_eq!(files(&folder.path), before);
    assert_eq!(count(&folder.path), commits);
    assert_eq!(tags(&folder.path), "");
}

#[test]
fn test_WB_TASK_8_on_the_plain_path_an_acceptance_that_is_there_is_never_made_again() {
    let folder = on_the_branch();
    // A `.accepted` of before #404 is neither read nor written over.
    put(&folder.path, ACCEPTED, "sha256: old\n");
    let run = wb(&folder.path, &["accept", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let (listed, commits) = (tags(&folder.path), count(&folder.path));

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(1));
    assert_eq!(tags(&folder.path), listed);
    assert_eq!(read(&folder.path.join(ACCEPTED)), "sha256: old\n");
    assert_eq!(count(&folder.path), commits);
}

#[test]
fn test_WB_TASK_9_on_the_plain_path_no_identity_refuses_with_1_and_writes_nothing() {
    let folder = on_the_branch();
    git(&folder.path, &["config", "--unset", "user.name"]);
    git(&folder.path, &["config", "--unset", "user.email"]);
    let home = folder.path.join("..").join("no-home");
    fs::create_dir_all(&home).unwrap();
    let before = files(&folder.path);
    let commits = count(&folder.path);

    let run = wb_with(
        &folder.path,
        &[
            ("HOME", home.to_str().unwrap()),
            ("XDG_CONFIG_HOME", home.to_str().unwrap()),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ],
    );

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    assert_eq!(files(&folder.path), before);
    assert_eq!(count(&folder.path), commits);
    assert_eq!(tags(&folder.path), "");
}

#[test]
fn test_WB_TASK_30_the_plain_path_writes_nothing_in_the_checkout_and_commits_nothing() {
    let folder = on_the_branch();
    let before = files(&folder.path);
    let head = say(&folder.path, &["rev-parse", "HEAD"]);

    let run = wb(&folder.path, &["accept", "54"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(files(&folder.path), before);
    assert_eq!(say(&folder.path, &["rev-parse", "HEAD"]), head);
    assert_eq!(say(&folder.path, &["status", "--porcelain"]), "");
    assert_eq!(tags(&folder.path).lines().count(), 1);
}

#[test]
fn test_WB_TASK_29_no_commit_makes_the_tag_commits_nothing_and_prints_no_command_to_commit() {
    let folder = on_the_branch();
    let commits = count(&folder.path);

    let run = wb(&folder.path, &["accept", "54", "--no-commit"], "");

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(tags(&folder.path).lines().count(), 1);
    assert!(!folder.path.join(ACCEPTED).exists());
    assert_eq!(count(&folder.path), commits);
    let said = text(&run.stdout);
    assert!(!said.contains("git commit"), "{}", said);
}
