//! `wb upgrade` (#174): pins a repository to the installed revision, and says what it will write first. The
//! repositories are made for the test, set up by `wb init --yes` and then put back to an older stand-in revision.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const GITHUB: &str = "https://github.com/acme/brake-controller.git";
const GITLAB: &str = "https://gitlab.example.com/brakes/controller.git";

fn package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("share/watchbill")
}

/// What git prints, as text.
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

fn commit_all(folder: &Path, message: &str) {
    git(folder, &["add", "--all", "--", ".watchbill"]);
    git(folder, &["commit", "-q", "-m", message]);
}

/// A repository with `origin` at `address`, set up by `wb init --yes` and committed, with a git identity.
fn set_up(address: &str) -> Folder {
    let folder = repository(Some(address));
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    // The `.gitignore` that `wb init` writes (#404) is committed with the rest.
    git(&folder.path, &["add", "--", ".gitignore"]);
    commit_all(&folder.path, "Watchbill");
    // `wb check`, which the upgrade runs after its writes, holds only with `.watchbill/signers` (#323).
    signing(&folder.path);
    folder
}

/// The value of the line `key:` of a text of `watchbill.yml`, as it is written.
fn line_of<'a>(yml: &'a str, key: &str) -> Option<&'a str> {
    yml.lines().find_map(|line| line.strip_prefix(&format!("{}: ", key)))
}

/// Writes the file with each line `key: …` given replaced, or removed where the value is none.
fn with_lines(yml: &str, lines: &[(&str, Option<&str>)]) -> String {
    let mut out = String::new();
    for line in yml.lines() {
        let found = lines.iter().find(|(key, _)| line.starts_with(&format!("{}: ", key)));
        match found {
            Some((key, Some(value))) => out.push_str(&format!("{}: {}\n", key, value)),
            Some((_, None)) => {}
            None => out.push_str(&format!("{}\n", line)),
        }
    }
    out
}

/// The older stand-in revision: one file changed, one missing, one the installed revision has not, in a
/// folder of its own; the manifest made for those files; the version 0.0.1 and the hash of that manifest.
/// The lines given are then set or removed, and all of it is committed. The file as `wb init` wrote it is
/// given back.
fn make_older(folder: &Path, lines: &[(&str, Option<&str>)]) -> String {
    let fresh = read(&config(folder));
    let base = folder.join(".watchbill");
    let mut models = read(&base.join("revision/models.yml"));
    models.push_str("# an older text\n");
    fs::write(base.join("revision/models.yml"), models).unwrap();
    fs::remove_file(base.join("revision/roles/fixer.md")).unwrap();
    put(&base, "revision/old/notes.md", "An old note.\n");
    let manifest = watchbill::manifest::manifest(&base).unwrap();
    fs::write(base.join("revision.sha256"), &manifest).unwrap();
    let hash = watchbill::manifest::hash_of(&manifest);
    let pin = format!("'{}'", hash);
    let mut all: Vec<(&str, Option<&str>)> = vec![("watchbill", Some("0.0.1")), ("revision", Some(&pin))];
    all.extend_from_slice(lines);
    fs::write(config(folder), with_lines(&fresh, &all)).unwrap();
    commit_all(folder, "Watchbill 0.0.1");
    fresh
}

/// The usual older repository: GitHub, `draft_change` missing and `branch` of another value.
fn older() -> (Folder, String) {
    let folder = set_up(GITHUB);
    let fresh = make_older(
        &folder.path,
        &[("draft_change", None), ("branch", Some("'work-{issue}'"))],
    );
    (folder, fresh)
}

/// Every file of the repository but `.git`, with its bytes.
fn snapshot(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, folder: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(base).unwrap().to_str().unwrap().to_string();
            if relative == ".git" {
                continue;
            }
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                found.insert(format!("{}/", relative), Vec::new());
                walk(base, &path, found);
            } else {
                found.insert(relative, fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(folder, folder, &mut found);
    found
}

/// Every plain file under a folder, as a path relative to it, sorted.
fn files_under(folder: &Path) -> Vec<String> {
    snapshot(folder)
        .into_keys()
        .filter(|path| !path.ends_with('/'))
        .collect()
}

fn installed_hash(folder: &Path) -> String {
    let printed = text(&wb(folder, &["revision"], "").stdout);
    printed
        .lines()
        .find_map(|line| line.strip_prefix("revision "))
        .unwrap()
        .to_string()
}

fn upgrade(folder: &Path, args: &[&str]) -> Output {
    let mut all = vec!["upgrade"];
    all.extend_from_slice(args);
    wb(folder, &all, "")
}

/// The lines of the plan: those that say a write, indented by two spaces. A hint in brackets, `  (use "…" to …)`, says
/// none (WB-UPGRADE-62).
fn plan(run: &Output) -> Vec<String> {
    text(&run.stdout)
        .lines()
        .filter(|line| line.starts_with("  ") && !line.starts_with("  git ") && !line.starts_with("  ("))
        .map(str::to_string)
        .collect()
}

/// Whether the plan has a line of this verb and this path.
fn says(plan: &[String], verb: &str, path: &str) -> bool {
    plan.iter().any(|line| {
        let mut words = line.split_whitespace();
        words.next() == Some(verb) && words.next() == Some(path)
    })
}

#[test]
fn test_WB_UPGRADE_1_the_files_and_the_manifest_are_those_of_the_installed_revision() {
    let (folder, _) = older();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let theirs = files_under(&package().join("revision"));
    assert!(!theirs.is_empty());
    assert_eq!(files_under(&folder.path.join(".watchbill/revision")), theirs);
    for path in &theirs {
        let mine = fs::read(folder.path.join(".watchbill/revision").join(path)).unwrap();
        assert_eq!(
            mine,
            fs::read(package().join("revision").join(path)).unwrap(),
            "{}",
            path
        );
    }
    assert_eq!(
        fs::read(folder.path.join(".watchbill/revision.sha256")).unwrap(),
        fs::read(package().join("revision.sha256")).unwrap()
    );
}

#[test]
fn test_WB_UPGRADE_1_a_file_the_older_revision_had_and_the_installed_has_not_is_removed() {
    let (folder, _) = older();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(!folder.path.join(".watchbill/revision/old/notes.md").exists());
    // Its folder holds no file of the installed revision, and goes with it.
    assert!(!folder.path.join(".watchbill/revision/old").exists());
    // The project's own text is not the revision's, and stays.
    assert!(folder.path.join(".watchbill/project/README.md").is_file());
}

#[test]
fn test_WB_UPGRADE_1_a_link_under_the_revision_is_refused_and_never_followed() {
    let folder = set_up(GITHUB);
    let elsewhere = folder_named("elsewhere");
    fs::write(elsewhere.path.join("fixer.md"), "Not the revision's.\n").unwrap();
    let roles = folder.path.join(".watchbill/revision/roles");
    fs::remove_file(roles.join("fixer.md")).unwrap();
    std::os::unix::fs::symlink(elsewhere.path.join("fixer.md"), roles.join("fixer.md")).unwrap();
    fs::write(
        config(&folder.path),
        with_lines(&read(&config(&folder.path)), &[("watchbill", Some("0.0.1"))]),
    )
    .unwrap();
    commit_all(&folder.path, "A link");
    let before = snapshot(&folder.path);

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(
        text(&run.stderr).contains(".watchbill/revision/roles/fixer.md"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(snapshot(&folder.path), before);
    assert_eq!(read(&elsewhere.path.join("fixer.md")), "Not the revision's.\n");
}

#[test]
fn test_WB_UPGRADE_2_the_lines_watchbill_and_revision_are_set_to_the_installed_version_and_hash() {
    let (folder, _) = older();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let yml = read(&config(&folder.path));
    assert_eq!(line_of(&yml, "watchbill"), Some(REVISION), "{}", yml);
    let hash = installed_hash(&folder.path);
    assert_eq!(
        line_of(&yml, "revision").map(|value| value.trim_matches('\'')),
        Some(hash.as_str()),
        "{}",
        yml
    );
    assert_eq!(
        yml.lines()
            .filter(|line| line.starts_with("watchbill:") || line.starts_with("revision:"))
            .count(),
        2,
        "{}",
        yml
    );
}

#[test]
fn test_WB_UPGRADE_3_a_pattern_the_file_lacks_is_added_as_wb_init_writes_it() {
    let (folder, fresh) = older();
    assert!(line_of(&read(&config(&folder.path)), "draft_change").is_none());

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let yml = read(&config(&folder.path));
    assert_eq!(
        line_of(&yml, "draft_change"),
        line_of(&fresh, "draft_change"),
        "{}",
        yml
    );
    assert!(line_of(&yml, "draft_change").is_some());
}

#[test]
fn test_WB_UPGRADE_3_a_gitlab_pattern_the_file_lacks_is_added_with_the_host_of_origin() {
    let folder = set_up(GITLAB);
    let fresh = make_older(&folder.path, &[("change_checks", None), ("issue_comment_bodies", None)]);

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let yml = read(&config(&folder.path));
    for key in ["change_checks", "issue_comment_bodies"] {
        assert!(line_of(&fresh, key).unwrap().contains("gitlab.example.com"), "{}", key);
        assert_eq!(line_of(&yml, key), line_of(&fresh, key), "{}", key);
    }
}

#[test]
fn test_WB_UPGRADE_4_a_pattern_the_file_has_with_another_value_is_kept_as_it_is() {
    let (folder, _) = older();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let yml = read(&config(&folder.path));
    assert_eq!(line_of(&yml, "branch"), Some("'work-{issue}'"), "{}", yml);
    assert_eq!(
        yml.lines().filter(|line| line.starts_with("branch:")).count(),
        1,
        "{}",
        yml
    );
}

#[test]
fn test_WB_UPGRADE_4_every_other_line_of_the_file_is_left_as_it_is() {
    let (folder, _) = older();
    let mut before = read(&config(&folder.path));
    before.push_str("# A line of the team's own.\nneeds: 'true'\n");
    fs::write(config(&folder.path), &before).unwrap();
    commit_all(&folder.path, "The team's lines");

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let after = read(&config(&folder.path));
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    assert!(new.len() > old.len(), "{}", after);
    for (index, line) in old.iter().enumerate() {
        if line.starts_with("watchbill:") || line.starts_with("revision:") {
            continue;
        }
        assert_eq!(new[index], *line, "line {} of\n{}", index + 1, after);
    }
}

#[test]
fn test_WB_UPGRADE_4_no_line_classed_or_build_files_is_added() {
    let folder = repository(Some(GITHUB));
    put(&folder.path, ".github/workflows/ci.yml", "on: push\n");
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(line_of(&read(&config(&folder.path)), "build_files").is_some());
    commit_all(&folder.path, "Watchbill");
    // `wb check`, which the upgrade runs after its writes, holds only with `.watchbill/signers` (#323).
    signing(&folder.path);
    make_older(&folder.path, &[("classed", None), ("build_files", None)]);

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let yml = read(&config(&folder.path));
    assert!(line_of(&yml, "classed").is_none(), "{}", yml);
    assert!(line_of(&yml, "build_files").is_none(), "{}", yml);
}

#[test]
fn test_WB_UPGRADE_5_each_write_is_said_before_it_is_written() {
    let (folder, _) = older();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let said = plan(&run);
    assert!(says(&said, "add", ".watchbill/revision/roles/fixer.md"), "{:?}", said);
    assert!(says(&said, "change", ".watchbill/revision/models.yml"), "{:?}", said);
    assert!(says(&said, "remove", ".watchbill/revision/old/notes.md"), "{:?}", said);
    assert!(says(&said, "change", ".watchbill/revision.sha256"), "{:?}", said);
    assert!(says(&said, "set", ".watchbill/watchbill.yml:"), "{:?}", said);
    assert!(
        said.iter()
            .any(|line| line.contains("set") && line.contains(&format!("watchbill: {}", REVISION))),
        "{:?}",
        said
    );
    assert!(
        said.iter()
            .any(|line| line.contains("set") && line.contains("revision: ")),
        "{:?}",
        said
    );
    assert!(
        said.iter()
            .any(|line| line.contains("add") && line.contains("draft_change: ")),
        "{:?}",
        said
    );
    // A file that is the same is not said.
    assert!(
        !said.iter().any(|line| line.contains("revision/rules.yml")),
        "{:?}",
        said
    );
    // All of it before the line that says it is written.
    let out = text(&run.stdout);
    let written = out.find("\nWritten.").unwrap_or_else(|| panic!("{}", out));
    for line in &said {
        assert!(out.find(line.as_str()).unwrap() < written, "{}", line);
    }
}

#[test]
fn test_WB_UPGRADE_6_dry_run_says_the_same_and_writes_nothing() {
    let (folder, _) = older();
    let (other, _) = older();
    let before = snapshot(&folder.path);

    let dry = upgrade(&folder.path, &["--dry-run"]);

    assert_eq!(code(&dry), Some(0), "{}{}", text(&dry.stdout), text(&dry.stderr));
    assert_eq!(snapshot(&folder.path), before);
    assert_eq!(git_text(&folder.path, &["status", "--porcelain", "--ignored"]), "");
    let run = upgrade(&other.path, &[]);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let (dry_plan, run_plan) = (plan(&dry), plan(&run));
    assert!(!dry_plan.is_empty());
    assert_eq!(dry_plan, run_plan);
    assert!(text(&dry.stdout).contains("Nothing written"), "{}", text(&dry.stdout));
}

#[test]
fn test_WB_UPGRADE_7_at_the_installed_revision_already_it_ends_with_0_and_writes_nothing() {
    let folder = set_up(GITHUB);
    let before = snapshot(&folder.path);

    for args in [&[][..], &["--dry-run"][..]] {
        let run = upgrade(&folder.path, args);

        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        assert!(text(&run.stdout).contains("Nothing to do"), "{}", text(&run.stdout));
        assert!(plan(&run).is_empty(), "{:?}", plan(&run));
        assert_eq!(snapshot(&folder.path), before);
    }
}

#[test]
fn test_WB_UPGRADE_7_a_second_upgrade_before_the_commit_has_nothing_to_do() {
    let (folder, _) = older();
    assert_eq!(code(&upgrade(&folder.path, &[])), Some(0));
    let before = snapshot(&folder.path);

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(text(&run.stdout).contains("Nothing to do"), "{}", text(&run.stdout));
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_UPGRADE_8_a_change_under_watchbill_that_is_not_committed_is_refused_and_named() {
    type Change = fn(&Path) -> &'static str;
    let changes: [Change; 5] = [
        |folder| {
            fs::write(folder.join(".watchbill/revision/rules.yml"), "changed: true\n").unwrap();
            ".watchbill/revision/rules.yml"
        },
        |folder| {
            let mut yml = read(&config(folder));
            yml.push_str("needs: 'true'\n");
            fs::write(config(folder), yml).unwrap();
            git(folder, &["add", "--", ".watchbill/watchbill.yml"]);
            ".watchbill/watchbill.yml"
        },
        |folder| {
            put(folder, ".watchbill/project/all.md", "Our words.\n");
            ".watchbill/project/all.md"
        },
        |folder| {
            fs::write(folder.join(".git/info/exclude"), "*.orig\n").unwrap();
            put(folder, ".watchbill/revision/rules.yml.orig", "kept aside\n");
            ".watchbill/revision/rules.yml.orig"
        },
        |folder| {
            fs::remove_file(folder.join(".watchbill/revision.sha256")).unwrap();
            ".watchbill/revision.sha256"
        },
    ];
    for change in changes {
        let (folder, _) = older();
        let named = change(&folder.path);
        let before = snapshot(&folder.path);
        let status = git_text(&folder.path, &["status", "--porcelain"]);

        for args in [&[][..], &["--dry-run"][..]] {
            let run = upgrade(&folder.path, args);

            assert_eq!(
                code(&run),
                Some(1),
                "{}: {}{}",
                named,
                text(&run.stdout),
                text(&run.stderr)
            );
            assert!(text(&run.stderr).contains(named), "{}: {}", named, text(&run.stderr));
            assert!(plan(&run).is_empty(), "{}: {:?}", named, plan(&run));
            assert_eq!(snapshot(&folder.path), before, "{}", named);
            assert_eq!(git_text(&folder.path, &["status", "--porcelain"]), status, "{}", named);
        }
    }
}

#[test]
fn test_WB_UPGRADE_9_an_installed_version_older_than_the_pinned_one_is_refused() {
    let folder = set_up(GITHUB);
    fs::write(
        config(&folder.path),
        with_lines(&read(&config(&folder.path)), &[("watchbill", Some("99.0.0"))]),
    )
    .unwrap();
    commit_all(&folder.path, "A newer pin");
    let before = snapshot(&folder.path);

    for args in [&[][..], &["--dry-run"][..]] {
        let run = upgrade(&folder.path, args);

        assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
        let err = text(&run.stderr);
        assert!(err.contains("99.0.0") && err.contains(REVISION), "{}", err);
        assert!(plan(&run).is_empty(), "{:?}", plan(&run));
        assert_eq!(snapshot(&folder.path), before);
    }
}

#[test]
fn test_WB_UPGRADE_9_versions_compare_as_numbers_and_not_as_text() {
    use watchbill::upgrade::compare;
    assert_eq!(compare("0.10.0", "0.0.9"), Some(Ordering::Greater));
    assert_eq!(compare("0.0.10", "0.0.9"), Some(Ordering::Greater));
    assert_eq!(compare("0.9.0", "0.10.0"), Some(Ordering::Less));
    assert_eq!(compare("0.12.0", "0.11.0"), Some(Ordering::Greater));
    assert_eq!(compare("1.0.0", "0.12.0"), Some(Ordering::Greater));
    assert_eq!(compare("0.0.9", "0.0.9"), Some(Ordering::Equal));
    assert_eq!(compare("0.0.9", "0.0.10"), Some(Ordering::Less));
    for odd in ["next", "", "0.0", "0..9", "0.0.9-rc1", "v0.0.9", "0.0.9 "] {
        assert_eq!(compare("0.0.9", odd), None, "{:?}", odd);
    }
}

#[test]
fn test_WB_UPGRADE_9_a_pinned_version_that_cannot_be_compared_is_refused_by_name() {
    let folder = set_up(GITHUB);
    fs::write(
        config(&folder.path),
        with_lines(&read(&config(&folder.path)), &[("watchbill", Some("next"))]),
    )
    .unwrap();
    commit_all(&folder.path, "A pin that is no version");
    let before = snapshot(&folder.path);

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(text(&run.stderr).contains("next"), "{}", text(&run.stderr));
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_UPGRADE_10_the_check_of_wb_check_runs_after_the_writes_and_is_said() {
    let (folder, _) = older();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    let sentence = "ok: the repository is at its pinned revision, and wb is that revision";
    let at = out.find(sentence).unwrap_or_else(|| panic!("{}", out));
    assert!(out.find("\nWritten.").unwrap() < at, "{}", out);
    assert_eq!(code(&wb(&folder.path, &["check"], "")), Some(0));
}

#[test]
fn test_WB_UPGRADE_10_a_check_that_does_not_hold_after_the_writes_is_said_with_1() {
    let (folder, _) = older();
    put(&folder.path, ".watchbill/project/all.md", "Use {task}.\n");
    commit_all(&folder.path, "The project's text");

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    assert!(out.contains("{task}"), "{}", out);
    // The writes stay.
    assert_eq!(line_of(&read(&config(&folder.path)), "watchbill"), Some(REVISION));
}

#[test]
fn test_WB_UPGRADE_11_it_commits_nothing_and_says_the_command_that_commits_the_change() {
    let (folder, _) = older();
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]);

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(git_text(&folder.path, &["rev-parse", "HEAD"]), head);
    assert_eq!(git_text(&folder.path, &["diff", "--cached", "--name-only"]), "");
    assert!(git_text(&folder.path, &["status", "--porcelain"]).contains(".watchbill/"));
    // The command said is one line, and commits the change and nothing else.
    let out = text(&run.stdout);
    let command = out
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .find(|line| line.starts_with("git add"))
        .map(str::to_string)
        .unwrap_or_else(|| panic!("{}", out));
    put(&folder.path, "src/brake.c", "int brake;\n");
    let status = Command::new("/bin/sh")
        .arg("-c")
        .arg(&command)
        .current_dir(&folder.path)
        .env_clear()
        .envs(env())
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "{}", command);
    assert_ne!(git_text(&folder.path, &["rev-parse", "HEAD"]), head);
    assert_eq!(git_text(&folder.path, &["status", "--porcelain"]), "?? src/\n");
    assert_eq!(code(&wb(&folder.path, &["check"], "")), Some(0));
}

#[test]
fn test_WB_UPGRADE_12_with_no_watchbill_yml_it_ends_with_2_naming_wb_init() {
    let folder = repository(Some(GITHUB));
    for args in [&[][..], &["--dry-run"][..]] {
        let run = upgrade(&folder.path, args);

        assert_eq!(code(&run), Some(2), "{}{}", text(&run.stdout), text(&run.stderr));
        assert!(text(&run.stderr).contains("wb init"), "{}", text(&run.stderr));
        assert!(!folder.path.join(".watchbill").exists());
    }
    // Outside a repository, too.
    let plain = common::folder();
    let run = upgrade(&plain.path, &[]);
    assert_eq!(code(&run), Some(2), "{}", text(&run.stderr));
    assert_eq!(fs::read_dir(&plain.path).unwrap().count(), 0);
}

#[test]
fn test_WB_UPGRADE_12_it_runs_anywhere_inside_the_repository() {
    let (folder, _) = older();
    put(&folder.path, "src/brake.c", "int brake;\n");

    let run = upgrade(&folder.path.join("src"), &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(line_of(&read(&config(&folder.path)), "watchbill"), Some(REVISION));
    assert!(!folder.path.join("src/.watchbill").exists());
}

#[test]
fn test_WB_BUILD_42_wb_upgrade_is_not_held_and_says_that_the_file_is_to_be_committed() {
    let (folder, _) = older();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let all = format!("{}{}", text(&run.stdout), text(&run.stderr));
    assert!(!all.contains("a person reads the change"), "{}", all);
    let tail = &text(&run.stdout)[text(&run.stdout).find("\nWritten.").unwrap()..];
    assert!(tail.contains(".watchbill/watchbill.yml"), "{}", tail);
    assert!(tail.contains("commit"), "{}", tail);
    // The file now differs from HEAD, and wb upgrade is still not held by it.
    let again = upgrade(&folder.path, &[]);
    assert_eq!(code(&again), Some(0), "{}", text(&again.stderr));
    assert!(!text(&again.stderr).contains("a person reads the change"));
}

#[test]
fn test_WB_PIN_11_a_command_after_an_upgrade_that_is_not_committed_names_each_key_and_says_it_is_the_upgrade() {
    let (folder, _) = older();
    let run = upgrade(&folder.path, &[]);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));

    let run = wb(&folder.path, &["answer", "54", "--suggested"], "");

    let err = text(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    // Each key the upgrade changed or added, one to a line, under its word.
    for line in ["  changed: watchbill", "  changed: revision", "  added: draft_change"] {
        assert!(err.lines().any(|found| found == line), "{}: {}", line, err);
    }
    // `branch` was in `HEAD` with its value, and the upgrade leaves it: it is not named.
    assert!(!err.lines().any(|found| found.ends_with(": branch")), "{}", err);
    assert!(err.contains("git diff .watchbill/watchbill.yml"), "{}", err);
    // `watchbill:` is among them and the tree is what `wb upgrade` wrote: the step is to commit it.
    assert!(err.contains("the output of `wb upgrade`, not yet committed"), "{}", err);
}

#[test]
fn test_WB_PIN_11_a_hand_edit_of_the_watchbill_line_to_this_version_is_not_said_to_be_the_upgrade() {
    // `watchbill:` is this wb's version, as `wb upgrade` writes it, but `revision:` is not the package's: no upgrade.
    let (folder, _) = older();
    let yml = read(&config(&folder.path));
    let edited: Vec<String> = yml
        .lines()
        .map(|line| {
            if line.starts_with("watchbill:") {
                format!("watchbill: {}", watchbill::VERSION)
            } else {
                line.to_string()
            }
        })
        .collect();
    fs::write(config(&folder.path), format!("{}\n", edited.join("\n"))).unwrap();

    let run = wb(&folder.path, &["answer", "54", "--suggested"], "");

    let err = text(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(err.lines().any(|found| found == "  changed: watchbill"), "{}", err);
    assert!(
        !err.lines().any(|found| found.starts_with("  changed: revision")),
        "{}",
        err
    );
    assert!(!err.contains("wb upgrade"), "{}", err);
}

#[test]
fn test_WB_BUILD_105_a_revision_folder_over_64_mib_in_all_is_refused_by_upgrade_with_1() {
    let folder = set_up(GITHUB);
    let extra = folder.path.join(".watchbill/revision/extra");
    fs::create_dir(&extra).unwrap();
    // Each file is within the cap of one file (16 MiB); the five together are over 64 MiB.
    for number in 0..5 {
        fs::write(
            extra.join(format!("{}.md", number)),
            "x".repeat(15 * 1024 * 1024) + "\n",
        )
        .unwrap();
    }
    fs::write(
        config(&folder.path),
        with_lines(&read(&config(&folder.path)), &[("watchbill", Some("0.0.1"))]),
    )
    .unwrap();
    commit_all(&folder.path, "A big revision folder");
    let before = snapshot(&folder.path);

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(text(&run.stderr).contains("64 MiB"), "{}", text(&run.stderr));
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_UPGRADE_13_issue_text_is_added_where_it_is_missing_and_said_first() {
    for origin in [GITHUB, GITLAB] {
        let folder = set_up(origin);
        let fresh = make_older(&folder.path, &[("issue_text", None)]);
        assert!(line_of(&read(&config(&folder.path)), "issue_text").is_none());

        let run = upgrade(&folder.path, &[]);

        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        assert!(
            format!("{}{}", text(&run.stdout), text(&run.stderr)).contains("issue_text"),
            "{}",
            text(&run.stdout)
        );
        let yml = read(&config(&folder.path));
        assert!(line_of(&fresh, "issue_text").is_some(), "{}", fresh);
        assert_eq!(line_of(&yml, "issue_text"), line_of(&fresh, "issue_text"), "{}", yml);
    }
}

// ---- WB-ROLE-128: the roles of a project are renamed, and what is renamed is said first (#406) ----

/// A repository pinned to a stand-in revision of before 0.13.0: the role files under their old names, a limit of
/// `session_limits` for the build and the review, and the build's own text of the project, all committed.
fn with_old_names() -> Folder {
    let folder = set_up(GITHUB);
    let base = folder.path.join(".watchbill");
    for (old, new) in [("build", "coder"), ("review", "reviewer"), ("fix", "fixer")] {
        fs::rename(
            base.join(format!("revision/roles/{}.md", new)),
            base.join(format!("revision/roles/{}.md", old)),
        )
        .unwrap();
    }
    let manifest = watchbill::manifest::manifest(&base).unwrap();
    fs::write(base.join("revision.sha256"), &manifest).unwrap();
    let pin = format!("'{}'", watchbill::manifest::hash_of(&manifest));
    let mut yml = with_lines(
        &read(&config(&folder.path)),
        &[("watchbill", Some("0.12.0")), ("revision", Some(&pin))],
    );
    // `quiet_minutes` of `build` is no key since #658: `wb upgrade` takes it out (WB-RULE-228) and keeps `max_minutes`.
    yml.push_str("session_limits:\n  build:\n    quiet_minutes: 20\n    max_minutes: 20\n  tester:\n    max_minutes: 100\n  review:\n    max_minutes: 60\n");
    fs::write(config(&folder.path), yml).unwrap();
    put(&base, "project/build.md", "Build with make.\n");
    commit_all(&folder.path, "Watchbill 0.12.0");
    folder
}

#[test]
fn test_WB_ROLE_323_wb_upgrade_says_what_it_renames_first_and_dry_run_writes_nothing() {
    let folder = with_old_names();
    let before = snapshot(&folder.path);
    let run = wb(&folder.path, &["upgrade", "--dry-run"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    let lines: Vec<&str> = out.lines().collect();
    let renames = [
        "  rename  the role build to coder",
        "  rename  the role review to reviewer",
        "  rename  the role fix to fixer",
        "  rename  .watchbill/watchbill.yml: session_limits: build to coder",
        "  rename  .watchbill/watchbill.yml: session_limits: review to reviewer",
        "  rename  .watchbill/project/build.md to .watchbill/project/coder.md",
    ];
    let at: Vec<usize> = renames
        .iter()
        .map(|wanted| {
            lines
                .iter()
                .position(|line| line == wanted)
                .unwrap_or_else(|| panic!("{} is not in {}", wanted, out))
        })
        .collect();
    // Each is said in the order it is written (the review of #438): the roles and the project's text before the files
    // of the revision, and the roles of `session_limits` with the other lines of watchbill.yml, which is written last.
    let is_step = |line: &&str| {
        line.starts_with("  remove  ") || line.starts_with("  add     ") || line.starts_with("  change  ")
    };
    let first_step = lines.iter().position(&is_step).unwrap();
    let last_step = lines.iter().rposition(&is_step).unwrap();
    let first_set = lines.iter().position(|line| line.starts_with("  set     ")).unwrap();
    for at in [at[0], at[1], at[2], at[5]] {
        assert!(at < first_step, "{}", out);
    }
    for at in [at[3], at[4]] {
        assert!(last_step < at && at < first_set, "{}", out);
    }
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_ROLE_323_wb_upgrade_renames_the_roles_of_a_project_and_keeps_their_limits_and_text() {
    let folder = with_old_names();
    let run = wb(&folder.path, &["upgrade"], "");
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let base = folder.path.join(".watchbill");
    for (old, new) in [("build", "coder"), ("review", "reviewer"), ("fix", "fixer")] {
        assert!(!base.join(format!("revision/roles/{}.md", old)).exists(), "{}", old);
        assert!(base.join(format!("revision/roles/{}.md", new)).is_file(), "{}", new);
    }
    assert!(!base.join("project/build.md").exists());
    assert_eq!(read(&base.join("project/coder.md")), "Build with make.\n");
    let yml = read(&config(&folder.path));
    assert!(
        yml.contains("session_limits:\n  coder:\n    max_minutes: 20\n  tester:\n    max_minutes: 100\n  reviewer:\n    max_minutes: 60\n"),
        "{}",
        yml
    );
}

#[test]
fn test_WB_ROLE_323_an_old_role_of_session_limits_or_an_old_project_text_is_not_read_and_names_wb_upgrade() {
    let folder = with_old_names();
    let run = wb(&folder.path, &["check"], "");
    assert_eq!(code(&run), Some(1));
    let said = format!("{}{}", text(&run.stdout), text(&run.stderr));
    assert!(
        said.contains("`build` is the role coder since 0.13.0, and is not read: wb upgrade renames it"),
        "{}",
        said
    );
    // Where both names are there, nothing is written: a person puts them together.
    put(
        &folder.path.join(".watchbill"),
        "project/coder.md",
        "Build with cmake.\n",
    );
    commit_all(&folder.path, "Both");
    let before = snapshot(&folder.path);
    let run = wb(&folder.path, &["upgrade"], "");
    assert_eq!(code(&run), Some(1));
    assert!(
        text(&run.stderr).contains("both .watchbill/project/build.md and .watchbill/project/coder.md are there"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(snapshot(&folder.path), before);
}

// ---- WB-UPGRADE-16: wb upgrade adds .watchbill/plans/ to .gitignore, saying so first, and writes over no line (#404) ----

/// An older repository whose `.gitignore` is `text`, committed, or which has none.
fn older_with_gitignore(text: Option<&str>) -> Folder {
    let folder = set_up(GITHUB);
    let path = folder.path.join(".gitignore");
    match text {
        Some(text) => {
            fs::write(&path, text).unwrap();
            git(&folder.path, &["add", "--", ".gitignore"]);
            git(&folder.path, &["commit", "-q", "-m", "What git ignores"]);
        }
        None => {
            // What `wb init` wrote, and `set_up` committed, taken away: there is none.
            let _ = fs::remove_file(&path);
        }
    }
    make_older(&folder.path, &[]);
    folder
}

#[test]
fn test_WB_UPGRADE_16_upgrade_adds_the_line_after_those_there_and_says_so_first() {
    for (before, expected) in [
        (Some("build/\n"), "build/\n.watchbill/plans/\n"),
        (Some("build/\n*.o"), "build/\n*.o\n.watchbill/plans/\n"),
        (None, ".watchbill/plans/\n"),
    ] {
        let folder = older_with_gitignore(before);

        let run = upgrade(&folder.path, &[]);

        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        assert_eq!(read(&folder.path.join(".gitignore")), expected, "{:?}", before);
        // Said before it is written.
        let out = text(&run.stdout);
        let written = out.find("\nWritten.").unwrap_or_else(|| panic!("{}", out));
        let said = plan(&run);
        let line = said
            .iter()
            .find(|line| line.contains(".gitignore") && line.contains(".watchbill/plans/"))
            .unwrap_or_else(|| panic!("{:?}", said));
        assert!(out.find(line.as_str()).unwrap() < written, "{}", out);
    }
}

#[test]
fn test_WB_UPGRADE_16_dry_run_says_the_line_and_writes_no_gitignore() {
    let folder = older_with_gitignore(Some("build/\n"));
    let before = snapshot(&folder.path);

    let dry = upgrade(&folder.path, &["--dry-run"]);

    assert_eq!(code(&dry), Some(0), "{}{}", text(&dry.stdout), text(&dry.stderr));
    assert!(
        plan(&dry)
            .iter()
            .any(|line| line.contains(".gitignore") && line.contains(".watchbill/plans/")),
        "{}",
        text(&dry.stdout)
    );
    assert_eq!(snapshot(&folder.path), before);
    assert_eq!(read(&folder.path.join(".gitignore")), "build/\n");
}

#[test]
fn test_WB_UPGRADE_16_a_gitignore_that_holds_the_line_is_neither_said_nor_changed() {
    let held = "build/\n.watchbill/plans/\n# the end\n";
    let folder = older_with_gitignore(Some(held));

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(read(&folder.path.join(".gitignore")), held);
    assert!(
        !plan(&run).iter().any(|line| line.contains(".gitignore")),
        "{:?}",
        plan(&run)
    );
    // The same upgrade of a repository whose .gitignore lacks it says and adds it: the line is left out above
    // because it is there, not because no upgrade writes it.
    let other = older_with_gitignore(Some("build/\n"));
    let run = upgrade(&other.path, &[]);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(read(&other.path.join(".gitignore")), "build/\n.watchbill/plans/\n");
}

// ---- WB-RULE-228: `wb upgrade` takes `quiet_minutes` out of `session_limits` (#658) ----

/// A repository of an older revision whose `session_limits` holds `quiet_minutes`: alone under `coder`, beside
/// `max_minutes` under `tester`.
fn with_quiet() -> Folder {
    let (folder, _) = older();
    let mut yml = read(&config(&folder.path));
    yml.push_str(
        "session_limits:\n  coder:\n    quiet_minutes: 30\n  tester:\n    quiet_minutes: 10\n    max_minutes: 100\n",
    );
    fs::write(config(&folder.path), yml).unwrap();
    commit_all(&folder.path, "Quiet limits");
    folder
}

const UNSET_CODER: &str = "  unset   .watchbill/watchbill.yml: session_limits.coder.quiet_minutes";
const UNSET_TESTER: &str = "  unset   .watchbill/watchbill.yml: session_limits.tester.quiet_minutes";

#[test]
fn test_WB_RULE_228_a_dry_run_says_each_quiet_minutes_it_would_take_out_and_writes_nothing() {
    let folder = with_quiet();
    let before = snapshot(&folder.path);

    let run = upgrade(&folder.path, &["--dry-run"]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    let lines: Vec<&str> = out.lines().collect();
    for wanted in [UNSET_CODER, UNSET_TESTER] {
        assert!(lines.contains(&wanted), "{} is not in {}", wanted, out);
    }
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_RULE_228_the_upgrade_takes_quiet_minutes_out_says_it_first_and_its_check_holds() {
    let folder = with_quiet();

    let run = upgrade(&folder.path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    let said = out.find(UNSET_CODER).unwrap_or_else(|| panic!("{}", out));
    assert!(said < out.find("\nWritten.").unwrap(), "{}", out);
    let yml = read(&config(&folder.path));
    assert!(!yml.contains("quiet_minutes"), "{}", yml);
    // A role that held nothing else goes with it; the others keep their limits.
    assert!(!yml.contains("  coder:"), "{}", yml);
    assert!(
        yml.contains("session_limits:\n  tester:\n    max_minutes: 100\n"),
        "{}",
        yml
    );
    assert!(!out.contains("unknown key"), "{}", out);
    commit_all(&folder.path, "Upgraded");
    let run = wb(&folder.path, &["check"], "");
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
}

#[test]
fn test_WB_RULE_228_session_limits_that_held_only_quiet_minutes_goes_and_a_quiet_not_on_a_line_of_its_own_is_refused() {
    let (folder, _) = older();
    let mut yml = read(&config(&folder.path));
    yml.push_str("session_limits:\n  coder:\n    quiet_minutes: 30\n");
    fs::write(config(&folder.path), &yml).unwrap();
    commit_all(&folder.path, "Quiet limits");
    let run = upgrade(&folder.path, &[]);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let yml = read(&config(&folder.path));
    assert!(!yml.contains("session_limits"), "{}", yml);

    // Written in flow, it is not taken out: the upgrade writes nothing and says to take it out by hand.
    let (folder, _) = older();
    let mut yml = read(&config(&folder.path));
    yml.push_str("session_limits:\n  coder: {quiet_minutes: 30}\n");
    fs::write(config(&folder.path), &yml).unwrap();
    commit_all(&folder.path, "Quiet limits");
    let before = snapshot(&folder.path);
    let run = upgrade(&folder.path, &[]);
    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(
        text(&run.stderr).contains("quiet_minutes") && text(&run.stderr).contains("by hand"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(snapshot(&folder.path), before);
}

// ---- WB-CMD-418 (#733): the leftovers by kind, and the pin in one line ----

/// A repository pinned to a revision of 0.12.0, with `files` under `.watchbill/issues/` and `jobs` refs under
/// `refs/watchbill/jobs/`, and its pinned hash.
fn with_leftovers(files: usize, jobs: usize) -> (Folder, String) {
    let folder = with_old_names();
    for n in 0..files {
        put(
            &folder.path,
            &format!(".watchbill/issues/{}.yml", 50 + n),
            "issue: old\n",
        );
    }
    if files > 0 {
        commit_all(&folder.path, "Plans of before");
    }
    for n in 0..jobs {
        let name = format!("refs/watchbill/jobs/{}", format!("{:x}", n + 10).repeat(40));
        git(&folder.path, &["update-ref", &name, "HEAD"]);
    }
    let hash = line_of(&read(&config(&folder.path)), "revision")
        .unwrap()
        .trim_matches('\'')
        .to_string();
    (folder, hash)
}

/// The line of the pin, from 0.12.0 at `hash` to the installed revision.
fn pin_line(hash: &str) -> String {
    let installed = watchbill::manifest::revision_hash(Path::new(watchbill::manifest::PACKAGE_FOLDER))
        .unwrap()
        .to_string();
    format!(
        "upgrade 0.12.0 -> {} ({} -> {})",
        env!("CARGO_PKG_VERSION"),
        &hash[..8],
        &installed[..8]
    )
}

#[test]
fn test_WB_CMD_418_upgrade_says_its_leftovers_by_kind_with_one_hint_each_and_the_pin_short() {
    for flag in ["-n", "--dry-run"] {
        let (folder, hash) = with_leftovers(5, 4);

        let run = wb(&folder.path, &["upgrade", flag], "");

        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        assert_eq!(
            text(&run.stderr),
            "warning: 5 files under .watchbill/issues/ are not read since 0.13.0\n\
             hint: git mv them to .watchbill/plans/ on their branch, or git rm them\n\
             warning: 4 refs under refs/watchbill/jobs/ are not read since 0.14.0\n\
             hint: take each into a plan with \"wb plan -b\", then \"git update-ref -d <ref>\"\n\
             hint: \"wb upgrade -n -v\" names each with its own command\n"
        );
        let out = text(&run.stdout);
        assert_eq!(out.lines().next(), Some(pin_line(&hash).as_str()), "{}", out);
        // Each file and line it writes is still said, the revision whole, as it is written (WB-UPGRADE-5).
        let installed = watchbill::manifest::revision_hash(Path::new(watchbill::manifest::PACKAGE_FOLDER)).unwrap();
        assert!(
            out.lines().any(|line| line.starts_with("  set     ")
                && line.contains(&format!(" revision: '{}' ", installed))
                && line.contains(&hash)),
            "{}",
            out
        );
    }
}

#[test]
fn test_WB_CMD_418_one_leftover_of_a_kind_is_said_as_one() {
    let (folder, _) = with_leftovers(1, 1);

    let run = wb(&folder.path, &["upgrade", "-n"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        text(&run.stderr),
        "warning: 1 file under .watchbill/issues/ is not read since 0.13.0\n\
         hint: git mv it to .watchbill/plans/ on its branch, or git rm it\n\
         warning: 1 ref under refs/watchbill/jobs/ is not read since 0.14.0\n\
         hint: take it into a plan with \"wb plan -b\", then \"git update-ref -d <ref>\"\n\
         hint: \"wb upgrade -n -v\" names each with its own command\n"
    );
}

#[test]
fn test_WB_CMD_418_a_job_taken_out_is_only_to_be_deleted_and_the_hint_says_how_many_are_to_be_taken_in() {
    // Each case: how many jobs are still to be taken in, how many were taken out, and the hint of the refs.
    for (kept, out, hint) in [
        (
            0,
            1,
            "hint: it is in a plan already or was taken out: \"git update-ref -d <ref>\"",
        ),
        (
            0,
            2,
            "hint: each is in a plan already or was taken out: \"git update-ref -d <ref>\"",
        ),
        (
            2,
            1,
            "hint: take 2 of them into a plan with \"wb plan -b\", then \"git update-ref -d <ref>\" for each of the 3",
        ),
    ] {
        let (folder, _) = with_leftovers(0, kept);
        put(&folder.path, "removed", "");
        git(&folder.path, &["add", "--", "removed"]);
        git(&folder.path, &["commit", "-q", "-m", "The marker of a job taken out"]);
        for n in 0..out {
            let name = format!("refs/watchbill/jobs/{}", format!("{}", n + 1).repeat(40));
            git(&folder.path, &["update-ref", &name, "HEAD"]);
        }

        let run = wb(&folder.path, &["upgrade", "-n"], "");

        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        let err = text(&run.stderr);
        assert_eq!(err.lines().nth(1), Some(hint), "{}", err);
        assert_eq!(err.lines().count(), 3, "{}", err);
    }
}

#[test]
fn test_WB_CMD_418_with_nothing_left_over_upgrade_says_the_pin_and_no_warning() {
    let (folder, hash) = with_leftovers(0, 0);

    let run = wb(&folder.path, &["upgrade"], "");

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!text(&run.stderr).contains("warning: "), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    assert_eq!(out.lines().next(), Some(pin_line(&hash).as_str()), "{}", out);
}

#[test]
fn test_WB_CMD_418_with_v_each_path_and_ref_has_its_own_command_and_the_revisions_are_whole() {
    for flag in ["-v", "--verbose"] {
        let (folder, hash) = with_leftovers(2, 2);

        let run = wb(&folder.path, &["upgrade", "-n", flag], "");

        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        let err = text(&run.stderr);
        for name in ["50.yml", "51.yml"] {
            assert!(
                err.contains(&format!("git mv .watchbill/issues/{0} .watchbill/plans/{0}", name)),
                "{}",
                err
            );
        }
        for digit in ["a", "b"] {
            let full = format!("refs/watchbill/jobs/{}", digit.repeat(40));
            assert!(err.contains(&format!("git update-ref -d {}", full)), "{}", err);
        }
        assert!(text(&run.stdout).contains(&hash), "{}", text(&run.stdout));
    }
    // The usage names it, and given twice it is used wrongly, as `-v` of every command.
    assert!(
        usage_alone("upgrade").contains("[-v | --verbose]"),
        "{}",
        usage_alone("upgrade")
    );
    let (folder, _) = with_leftovers(0, 0);
    let run = wb(&folder.path, &["upgrade", "-v", "-v"], "");
    assert_eq!(code(&run), Some(2));
    assert!(
        text(&run.stderr).contains("'-v' is given twice"),
        "{}",
        text(&run.stderr)
    );
}

// ---- WB-UPGRADE-61: wb upgrade adds `tests: [tests]` where the key is missing and the branch holds tests/ (#789) ----

/// The line the upgrade says for the key.
const ADD_TESTS: &str = "  add     .watchbill/watchbill.yml: tests: [tests]";

/// Commits a test in the folder `tests/`.
fn commit_tests(folder: &Path) {
    put(folder, "tests/brake_test.c", "int test_brake(void) { return 0; }\n");
    git(folder, &["add", "--", "tests/brake_test.c"]);
    git(folder, &["commit", "-q", "-m", "The project's tests"]);
}

/// How many times the run says it adds the key.
fn adds_tests(run: &Output) -> usize {
    text(&run.stdout).lines().filter(|line| *line == ADD_TESTS).count()
}

/// The paths of `tests`, as the loader reads the file.
fn tests_read(folder: &Path) -> Vec<String> {
    let place = config(folder);
    let document = watchbill::yamlfile::load_bytes(&place, fs::read(&place).unwrap()).unwrap();
    document
        .texts(&[watchbill::yamlfile::Part::from("tests")], true)
        .unwrap_or_else(|why| panic!("{}: {}", why, read(&place)))
}

#[test]
fn test_WB_UPGRADE_61_tests_is_added_as_wb_init_writes_it_said_first_and_every_other_line_is_kept() {
    let (folder, _) = older();
    let path = &folder.path;
    commit_tests(path);
    let mut old = read(&config(path));
    old.push_str("# A line of the team's own.\nneeds: 'true'\n");
    fs::write(config(path), &old).unwrap();
    commit_all(path, "The team's lines");
    let before = snapshot(path);

    let dry = upgrade(path, &["-n"]);

    assert_eq!(code(&dry), Some(0), "{}{}", text(&dry.stdout), text(&dry.stderr));
    assert_eq!(adds_tests(&dry), 1, "{}", text(&dry.stdout));
    assert_eq!(snapshot(path), before);

    let run = upgrade(path, &[]);

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    let out = text(&run.stdout);
    assert_eq!(adds_tests(&run), 1, "{}", out);
    assert!(
        out.find(ADD_TESTS).unwrap() < out.find("\nWritten.").unwrap(),
        "{}",
        out
    );
    assert_eq!(plan(&run), plan(&dry));
    // Every line that was there is there still, in its place, but the two of the pin; the new ones come after them.
    let new = read(&config(path));
    let (old, lines): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    for (at, line) in old.iter().enumerate() {
        if !line.starts_with("watchbill:") && !line.starts_with("revision:") {
            assert_eq!(lines[at], *line, "{}", new);
        }
    }
    assert!(lines[old.len()..].contains(&"tests: [tests]"), "{}", new);
    assert_eq!(new.matches("tests: [tests]").count(), 1, "{}", new);
    assert_eq!(tests_read(path), ["tests"]);
    // It is the line `wb init` writes in a repository with the folder.
    let fresh = repository(Some(GITHUB));
    put(
        &fresh.path,
        "tests/brake_test.c",
        "int test_brake(void) { return 0; }\n",
    );
    assert_eq!(code(&wb(&fresh.path, &["init", "--yes"], "")), Some(0));
    assert_eq!(line_of(&read(&config(&fresh.path)), "tests"), line_of(&new, "tests"));

    // Committed, `wb check` holds, and a second run has nothing to do.
    commit_all(path, "Upgraded");
    let check = wb(path, &["check"], "");
    assert_eq!(code(&check), Some(0), "{}{}", text(&check.stdout), text(&check.stderr));
    let before = snapshot(path);
    let again = upgrade(path, &[]);
    assert_eq!(code(&again), Some(0), "{}{}", text(&again.stdout), text(&again.stderr));
    assert!(text(&again.stdout).contains("Nothing to do"), "{}", text(&again.stdout));
    assert_eq!(snapshot(path), before);
}

#[test]
fn test_WB_UPGRADE_61_tests_is_added_at_the_installed_revision_as_well_and_nothing_else_is() {
    // With a last line that ends with LF, and with one that does not: the key gets a line of its own.
    for ended in [true, false] {
        let folder = set_up(GITHUB);
        let path = &folder.path;
        commit_tests(path);
        let whole = read(&config(path));
        if !ended {
            fs::write(config(path), whole.trim_end_matches('\n')).unwrap();
            commit_all(path, "No LF at the end");
        }
        let before = snapshot(path);

        let dry = upgrade(path, &["--dry-run"]);

        assert_eq!(code(&dry), Some(0), "{}{}", text(&dry.stdout), text(&dry.stderr));
        assert_eq!(plan(&dry), [ADD_TESTS], "{}", text(&dry.stdout));
        assert_eq!(snapshot(path), before);

        let run = upgrade(path, &[]);

        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        assert_eq!(plan(&run), [ADD_TESTS], "{}", text(&run.stdout));
        assert_eq!(read(&config(path)), format!("{}tests: [tests]\n", whole));
        assert_eq!(tests_read(path), ["tests"]);
        let mut after = snapshot(path);
        after.insert(
            ".watchbill/watchbill.yml".to_string(),
            before[".watchbill/watchbill.yml"].clone(),
        );
        assert_eq!(after, before, "another file was written");
    }
}

#[test]
fn test_WB_UPGRADE_61_tests_is_not_added_where_the_key_is_there_or_the_branch_holds_no_folder_tests() {
    // Each case, at the older revision and at the installed one: what makes it, and how its `watchbill.yml` ends.
    type Make = fn(&Path);
    let cases: [(&str, Make, &str); 7] = [
        ("another path", commit_tests, "tests: [src]\n"),
        ("no path", commit_tests, "tests: []\n"),
        ("no folder", |_| {}, ""),
        (
            "not tracked",
            |path| put(path, "tests/brake_test.c", "int test_brake(void) { return 0; }\n"),
            "",
        ),
        (
            "staged alone",
            |path| {
                put(path, "tests/brake_test.c", "int test_brake(void) { return 0; }\n");
                git(path, &["add", "--", "tests/brake_test.c"]);
            },
            "",
        ),
        (
            "a file",
            |path| {
                put(path, "tests", "Run them by hand.\n");
                git(path, &["add", "--", "tests"]);
                git(path, &["commit", "-q", "-m", "A file named tests", "--", "tests"]);
            },
            "",
        ),
        (
            "a link to a folder",
            |path| {
                put(path, "src/brake_test.c", "int test_brake(void) { return 0; }\n");
                std::os::unix::fs::symlink("src", path.join("tests")).unwrap();
                git(path, &["add", "--", "src/brake_test.c", "tests"]);
                git(path, &["commit", "-q", "-m", "A link named tests"]);
            },
            "",
        ),
    ];
    for (name, make, line) in cases {
        for old in [true, false] {
            let folder = if old { older().0 } else { set_up(GITHUB) };
            let path = &folder.path;
            if !line.is_empty() {
                fs::write(config(path), format!("{}{}", read(&config(path)), line)).unwrap();
                commit_all(path, "The project's paths");
            }
            make(path);

            for args in [&["-n"][..], &[][..]] {
                let run = upgrade(path, args);

                assert_eq!(
                    code(&run),
                    Some(0),
                    "{}: {}{}",
                    name,
                    text(&run.stdout),
                    text(&run.stderr)
                );
                let out = text(&run.stdout);
                assert!(!out.contains("tests: ["), "{}: {}", name, out);
            }
            let yml = read(&config(path));
            let lines: Vec<&str> = yml.lines().filter(|line| line.starts_with("tests:")).collect();
            assert_eq!(lines, line.lines().collect::<Vec<_>>(), "{}: {}", name, yml);
        }
    }
    // The folder committed and no key: added. The line is left out above for what each case is, not because no upgrade
    // writes it.
    let folder = set_up(GITHUB);
    commit_tests(&folder.path);
    assert_eq!(adds_tests(&upgrade(&folder.path, &[])), 1);
}

/// What `wb upgrade` says it refused for, on one line.
fn refused_for(run: &Output) -> String {
    assert_eq!(code(run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    let lines: Vec<String> = text(&run.stderr)
        .lines()
        .filter(|line| line.starts_with("wb upgrade: limit: "))
        .map(str::to_string)
        .collect();
    assert_eq!(lines.len(), 1, "{}", text(&run.stderr));
    lines[0].clone()
}

#[test]
fn test_WB_UPGRADE_61_where_the_line_cannot_be_added_the_refusal_names_it_and_the_pin_only_where_it_is_to_be_set() {
    // A line put after the end of the document, by its marker or by its bracket, is not in it.
    let marked = |yml: &str| format!("{}...\n", yml);
    let flow = |yml: &str| {
        let lines: Vec<&str> = yml
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect();
        format!("{{{}}}\n", lines.join(",\n "))
    };
    let forms: [(&str, &dyn Fn(&str) -> String); 2] = [("marker", &marked), ("flow", &flow)];
    for (name, form) in forms {
        for old in [false, true] {
            let folder = set_up(GITHUB);
            let path = &folder.path;
            if old {
                make_older(path, &[]);
            }
            fs::write(config(path), form(&read(&config(path)))).unwrap();
            commit_all(path, "Another form");
            if !old {
                // With no folder there is no line to add, and nothing to do.
                let run = upgrade(path, &[]);
                assert_eq!(
                    code(&run),
                    Some(0),
                    "{}: {}{}",
                    name,
                    text(&run.stdout),
                    text(&run.stderr)
                );
                assert!(
                    text(&run.stdout).contains("Nothing to do"),
                    "{}: {}",
                    name,
                    text(&run.stdout)
                );
            }
            commit_tests(path);
            let before = snapshot(path);

            for args in [&["-n"][..], &[][..], &["-q"][..]] {
                let said = refused_for(&upgrade(path, args));

                let end = if old {
                    "; set the lines watchbill: and revision:, and add tests: [tests], by hand. Nothing written."
                } else {
                    "; add tests: [tests] by hand. Nothing written."
                };
                assert!(said.ends_with(end), "{} {:?}: {}", name, args, said);
                assert_eq!(snapshot(path), before, "{} {:?}", name, args);
            }
        }
    }
}

// ---- WB-UPGRADE-62: wb upgrade says that no key holds the role `unattended`, and grants nothing (#789) ----

/// What the upgrade says where no key of the list on `branch` holds `unattended`: a line, and its hint in brackets.
fn no_key_holds(branch: &str) -> String {
    format!(
        "the role unattended is there, and no key of .watchbill/signers on {} holds it\n  (use \"unattended\" in the roles of a key of .watchbill/signers to grant it)\n",
        branch
    )
}

/// How many times the run says that no key holds the role, on any branch; on standard output alone.
fn says_no_key(run: &Output) -> usize {
    assert!(!text(&run.stderr).contains("unattended"), "{}", text(&run.stderr));
    text(&run.stdout).matches("the role unattended is there").count()
}

/// The default branch of a repository of these tests, as a person writes it.
fn branch_name(folder: &Path) -> String {
    let full = default_branch(folder).expect("there is a default branch");
    full.trim_start_matches("refs/heads/")
        .trim_start_matches("refs/remotes/")
        .to_string()
}

const SIGNERS: &str = ".watchbill/signers";

/// Commits `list` as `.watchbill/signers` on the branch checked out.
fn commit_signers(folder: &Path, list: &str) {
    put(folder, SIGNERS, list);
    git(folder, &["add", "--", SIGNERS]);
    git(folder, &["commit", "-q", "-m", "The project's keys"]);
}

#[test]
fn test_WB_UPGRADE_62_where_no_key_holds_unattended_it_is_said_with_the_hint_after_the_writes_and_nothing_is_granted() {
    // An older revision; the installed one; the installed one with a line of .gitignore alone to write.
    for case in ["older", "installed", "gitignore"] {
        let folder = match case {
            "older" => older().0,
            _ => set_up(GITHUB),
        };
        let path = &folder.path;
        if case == "gitignore" {
            fs::write(path.join(".gitignore"), "build/\n").unwrap();
            git(path, &["commit", "-q", "-m", "What git ignores", "--", ".gitignore"]);
        }
        let signers = fs::read(path.join(SIGNERS)).unwrap();
        let wanted = no_key_holds(&branch_name(path));

        // The last run but one writes, so the last has nothing to do in any case.
        for args in [&["-n"][..], &["-n", "-v"][..], &[][..], &[][..]] {
            let before = snapshot(path);
            let run = upgrade(path, args);

            let out = text(&run.stdout);
            assert_eq!(code(&run), Some(0), "{} {:?}: {}{}", case, args, out, text(&run.stderr));
            assert_eq!(says_no_key(&run), 1, "{} {:?}: {}", case, args, out);
            let at = out
                .find(&wanted)
                .unwrap_or_else(|| panic!("{} {:?}: {}", case, args, out));
            // After the pin, which is the first line, and after each write that is said.
            assert!(at > 0, "{} {:?}: {}", case, args, out);
            for line in plan(&run) {
                assert!(out.find(&line).unwrap() < at, "{} {:?}: {}", case, args, out);
            }
            if args.contains(&"-n") {
                assert_eq!(snapshot(path), before, "{} {:?}", case, args);
            }
            assert_eq!(fs::read(path.join(SIGNERS)).unwrap(), signers, "{} {:?}", case, args);
        }
        assert_eq!(git_text(path, &["status", "--porcelain", "--", SIGNERS]), "");
        // It only informs: -q leaves it out.
        let quiet = upgrade(path, &["-q"]);
        assert_eq!(code(&quiet), Some(0), "{}{}", text(&quiet.stdout), text(&quiet.stderr));
        assert_eq!(says_no_key(&quiet), 0, "{}", text(&quiet.stdout));
    }
}

#[test]
fn test_WB_UPGRADE_62_where_a_key_on_the_default_branch_holds_unattended_it_is_not_said() {
    for old in [true, false] {
        let folder = if old { older().0 } else { set_up(GITHUB) };
        let path = &folder.path;
        assert_eq!(says_no_key(&upgrade(path, &["-n"])), 1);

        // Any line of the list may hold it: here the second.
        let list = format!(
            "{}grace@example.org roles=\"unattended\" {}\n",
            ada_line(path),
            test_public(path, "grace")
        );
        commit_signers(path, &list);
        // Another branch that is checked out, whose list does not hold it, does not count against it.
        for branch in ["", "other"] {
            if !branch.is_empty() {
                git(path, &["checkout", "-q", "-b", branch]);
                commit_signers(path, &ada_line(path));
            }
            for args in [&["-n"][..], &["-n", "-v"][..], &[][..]] {
                let run = upgrade(path, args);

                assert_eq!(
                    code(&run),
                    Some(0),
                    "{:?}: {}{}",
                    args,
                    text(&run.stdout),
                    text(&run.stderr)
                );
                assert_eq!(says_no_key(&run), 0, "{:?}: {}", args, text(&run.stdout));
            }
            // What the last run wrote is taken back, so that the next has the same to write.
            git(path, &["checkout", "-q", "--", ".watchbill"]);
            git(path, &["clean", "-fdq", "--", ".watchbill"]);
        }
    }
}

#[test]
fn test_WB_UPGRADE_62_a_key_that_holds_unattended_in_the_working_tree_or_on_another_branch_alone_does_not_count() {
    let granted = |path: &Path| ada_line_with(path, "accept,start,unattended");
    let said_on = |path: &Path, branch: &str, list: &str| {
        for args in [&["-n"][..], &[][..]] {
            let run = upgrade(path, args);
            let out = text(&run.stdout);
            assert_eq!(code(&run), Some(0), "{:?}: {}{}", args, out, text(&run.stderr));
            assert_eq!(says_no_key(&run), 1, "{:?}: {}", args, out);
            assert!(out.contains(&no_key_holds(branch)), "{:?}: {}", args, out);
            assert_eq!(read(&path.join(SIGNERS)), list, "{:?}", args);
        }
    };

    // In the working tree alone.
    let folder = set_up(GITHUB);
    let path = &folder.path;
    let name = branch_name(path);
    let list = granted(path);
    put(path, SIGNERS, &list);
    said_on(path, &name, &list);

    // Committed on another branch, which is checked out.
    let folder = set_up(GITHUB);
    let path = &folder.path;
    git(path, &["checkout", "-q", "-b", "grants"]);
    let list = granted(path);
    commit_signers(path, &list);
    said_on(path, &name, &list);

    // Committed here and not on the branch of origin, which is the default one.
    let folder = set_up(GITHUB);
    let path = &folder.path;
    git(path, &["branch", "-M", "main"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let list = granted(path);
    commit_signers(path, &list);
    said_on(path, "origin/main", &list);
}

#[test]
fn test_WB_UPGRADE_62_with_no_signers_on_the_default_branch_it_is_said_and_with_a_list_that_cannot_be_read_it_is_not() {
    // No list: no line of it holds the role. None is written.
    let folder = set_up(GITHUB);
    let path = &folder.path;
    git(path, &["rm", "-q", "--", SIGNERS]);
    git(path, &["commit", "-q", "-m", "No keys"]);
    for args in [&["-n"][..], &[][..]] {
        let run = upgrade(path, args);

        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        assert_eq!(says_no_key(&run), 1, "{}", text(&run.stdout));
        assert!(
            text(&run.stdout).contains(&no_key_holds(&branch_name(path))),
            "{}",
            text(&run.stdout)
        );
        assert!(!path.join(SIGNERS).exists());
    }

    // A list with a fault: wb cannot tell, says nothing of the role, and ends as without it.
    commit_signers(path, "ada@example.org\n");
    let run = upgrade(path, &[]);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(says_no_key(&run), 0, "{}", text(&run.stdout));
    assert_eq!(read(&path.join(SIGNERS)), "ada@example.org\n");

    // A run that is refused says the refusal alone.
    let (folder, _) = older();
    put(&folder.path, ".watchbill/revision/models.yml", "changed\n");
    let run = upgrade(&folder.path, &[]);
    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(says_no_key(&run), 0, "{}", text(&run.stdout));
}

#[test]
fn test_WB_UPGRADE_62_after_the_writes_an_empty_line_sets_the_role_apart_and_q_leaves_out_both() {
    // The whole upgrade, which ends with the command that commits it; a line of .gitignore alone, which ends with
    // "Written.".
    for old in [true, false] {
        let make = || {
            let folder = if old { older().0 } else { set_up(GITHUB) };
            fs::write(folder.path.join(".gitignore"), "build/\n").unwrap();
            git(
                &folder.path,
                &["commit", "-q", "-m", "What git ignores", "--", ".gitignore"],
            );
            folder
        };
        let folder = make();
        let run = upgrade(&folder.path, &[]);

        let out = text(&run.stdout);
        assert_eq!(code(&run), Some(0), "{}{}", out, text(&run.stderr));
        let wanted = no_key_holds(&branch_name(&folder.path));
        let before = out
            .strip_suffix(wanted.as_str())
            .unwrap_or_else(|| panic!("the role is not last: {}", out));
        assert!(before.ends_with("\n\n") && !before.ends_with("\n\n\n"), "{}", out);

        let folder = make();
        let quiet = upgrade(&folder.path, &["-q"]);
        let out = text(&quiet.stdout);
        assert_eq!(code(&quiet), Some(0), "{}{}", out, text(&quiet.stderr));
        assert!(!out.ends_with("\n\n"), "{}", out);
    }
}

#[test]
fn test_WB_UPGRADE_62_with_no_default_branch_it_is_not_said() {
    for old in [true, false] {
        let folder = if old { older().0 } else { set_up(GITHUB) };
        let path = &folder.path;
        assert_eq!(says_no_key(&upgrade(path, &["-n"])), 1);
        git(path, &["branch", "-M", "trunk"]);
        assert_eq!(default_branch(path), None);

        for args in [&["-n"][..], &[][..]] {
            let run = upgrade(path, args);

            assert_eq!(
                code(&run),
                Some(0),
                "{:?}: {}{}",
                args,
                text(&run.stdout),
                text(&run.stderr)
            );
            assert_eq!(says_no_key(&run), 0, "{:?}: {}", args, text(&run.stdout));
        }
    }
}
