//! `wb compare` (#179): what changed between two revisions, in the files, as fixed output. The installed
//! revision is the one of the checkout; the other is read from a repository pinned to it, made in a folder
//! of the test. `wb` is run as a person runs it.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Output;
use watchbill::manifest;

const PINNED: &str = "0.9.0";

fn share() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("share/watchbill")
}

fn installed_hash() -> String {
    manifest::revision_hash(share()).unwrap()
}

/// Copies the files of a folder, as they are.
fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_all(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A repository pinned to a copy of the installed revision, with the lines `watchbill:` and `revision:`
/// that its files give. `edit` changes the files first.
fn pinned_with(edit: impl FnOnce(&Path)) -> Folder {
    let repo = folder_named("pinned");
    let watch = repo.path.join(".watchbill");
    copy_all(&share().join("revision"), &watch.join("revision"));
    edit(&watch);
    pin(&repo.path, PINNED);
    repo
}

/// Writes the manifest and `watchbill.yml` of the files that are there, for the version given.
fn pin(repo: &Path, version: &str) {
    let watch = repo.join(".watchbill");
    let text = manifest::manifest(&watch).unwrap();
    fs::write(watch.join("revision.sha256"), &text).unwrap();
    fs::write(
        watch.join("watchbill.yml"),
        format!("watchbill: {}\nrevision: {}\n", version, manifest::hash_of(&text)),
    )
    .unwrap();
}

fn pinned_hash(repo: &Path) -> String {
    manifest::revision_hash(repo.join(".watchbill")).unwrap()
}

fn compare(args: &[&str]) -> Output {
    let here = folder();
    wb(&here.path, &[&["compare"], args].concat(), "")
}

fn from(repo: &Path, a: &str, b: &str) -> Output {
    compare(&["--from", repo.to_str().unwrap(), a, b])
}

fn lines_of(path: &Path) -> Vec<String> {
    read(path).lines().map(String::from).collect()
}

#[test]
fn test_WB_REV_27_the_same_revision_named_by_version_and_by_hash_prints_nothing_and_ends_with_0() {
    let hash = installed_hash();
    for (a, b) in [
        (REVISION, REVISION),
        (hash.as_str(), hash.as_str()),
        (REVISION, hash.as_str()),
        (hash.as_str(), REVISION),
    ] {
        let run = compare(&[a, b]);
        assert_eq!(code(&run), Some(0), "{} {}: {}", a, b, text(&run.stderr));
        assert_eq!(text(&run.stdout), "", "{} {}", a, b);
        assert_eq!(text(&run.stderr), "", "{} {}", a, b);
    }
}

#[test]
fn test_WB_REV_27_a_repository_pinned_to_the_installed_revision_is_the_same() {
    let repo = pinned_with(|_| {});
    let hash = installed_hash();
    for (a, b) in [(REVISION, PINNED), (PINNED, hash.as_str()), (hash.as_str(), PINNED)] {
        let run = from(&repo.path, a, b);
        assert_eq!(code(&run), Some(0), "{} {}: {}", a, b, text(&run.stderr));
        assert_eq!(text(&run.stdout), "", "{} {}", a, b);
    }
}

/// A pinned repository that changes `rules.yml` (its first line), `roles/coder.md` (a line added at the end),
/// adds `roles/extra.md` and removes `models.yml`.
fn changed_repo() -> Folder {
    pinned_with(|watch| {
        let revision = watch.join("revision");
        let rules = read(&revision.join("rules.yml"));
        fs::write(
            revision.join("rules.yml"),
            format!("# changed\n{}", rules.split_once('\n').unwrap().1),
        )
        .unwrap();
        let build = read(&revision.join("roles/coder.md"));
        fs::write(revision.join("roles/coder.md"), format!("{}A new last line.\n", build)).unwrap();
        fs::write(revision.join("roles/extra.md"), "Extra.\n").unwrap();
        fs::remove_file(revision.join("models.yml")).unwrap();
    })
}

fn expected_diff(repo: &Folder) -> String {
    let rules = lines_of(&share().join("revision/rules.yml"));
    let build = lines_of(&share().join("revision/roles/coder.md"));
    let n = build.len();
    let mut out = String::from("removed: revision/models.yml\nchanged: revision/roles/coder.md\nadded: revision/roles/extra.md\nchanged: revision/rules.yml\n\n");
    out.push_str("--- a/revision/roles/coder.md\n+++ b/revision/roles/coder.md\n");
    out.push_str(&format!("@@ -{},3 +{},4 @@\n", n - 2, n - 2));
    for line in &build[n - 3..] {
        out.push_str(&format!(" {}\n", line));
    }
    out.push_str("+A new last line.\n");
    out.push_str("--- a/revision/rules.yml\n+++ b/revision/rules.yml\n@@ -1,4 +1,4 @@\n");
    out.push_str(&format!("-{}\n+# changed\n", rules[0]));
    for line in &rules[1..4] {
        out.push_str(&format!(" {}\n", line));
    }
    let _ = repo;
    out
}

#[test]
fn test_WB_REV_28_a_changed_added_and_removed_file_is_a_line_each_in_the_order_of_the_paths_and_the_status_is_1() {
    let repo = changed_repo();
    let run = from(&repo.path, REVISION, PINNED);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(text(&run.stderr), "");
    let out = text(&run.stdout);
    let head: Vec<&str> = out.lines().take_while(|line| !line.is_empty()).collect();
    assert_eq!(
        head,
        [
            "removed: revision/models.yml",
            "changed: revision/roles/coder.md",
            "added: revision/roles/extra.md",
            "changed: revision/rules.yml"
        ]
    );
}

#[test]
fn test_WB_REV_28_the_unified_diff_of_a_changed_file_follows_the_lines_with_the_names_a_and_b_in_the_order_given() {
    let repo = changed_repo();
    let run = from(&repo.path, REVISION, PINNED);
    assert_eq!(code(&run), Some(1));
    assert_eq!(text(&run.stdout), expected_diff(&repo));

    // Swapped, a is the pinned revision: what was added is removed, and the diff goes the other way.
    let run = from(&repo.path, PINNED, REVISION);
    assert_eq!(code(&run), Some(1));
    let out = text(&run.stdout);
    assert!(out.starts_with("added: revision/models.yml\nchanged: revision/roles/coder.md\nremoved: revision/roles/extra.md\nchanged: revision/rules.yml\n\n"), "{}", out);
    assert!(
        out.contains("--- a/revision/roles/coder.md\n+++ b/revision/roles/coder.md\n"),
        "{}",
        out
    );
    assert!(out.contains("-A new last line.\n"), "{}", out);
    assert!(!out.contains("+# changed\n") && out.contains("-# changed\n"), "{}", out);
}

#[test]
fn test_WB_REV_28_a_diff_has_only_the_files_that_changed() {
    let repo = pinned_with(|watch| {
        fs::write(watch.join("revision/roles/extra.md"), "Extra.\n").unwrap();
    });
    let run = from(&repo.path, REVISION, PINNED);
    assert_eq!(code(&run), Some(1));
    assert_eq!(text(&run.stdout), "added: revision/roles/extra.md\n");
}

#[test]
fn test_WB_REV_29_a_version_or_a_hash_that_is_not_held_ends_with_2_and_prints_nothing_on_standard_output() {
    let repo = pinned_with(|_| {});
    let unknown_hash = "0".repeat(64);
    let released = manifest::released(share().join("revisions.txt")).unwrap();
    let old = released
        .iter()
        .find(|(version, _)| version != REVISION)
        .unwrap()
        .clone();
    for args in [
        vec![REVISION, "9.9.9"],
        vec!["9.9.9", REVISION],
        vec![REVISION, unknown_hash.as_str()],
        vec![REVISION, old.0.as_str()],
        vec![REVISION, old.1.as_str()],
        // Without `--from`, the version of a repository is not held.
        vec![REVISION, PINNED],
    ] {
        let run = compare(&args);
        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        let said = text(&run.stderr);
        assert!(said.starts_with("wb compare: "), "{:?}: {}", args, said);
        assert!(said.contains(args[1]) || said.contains(args[0]), "{:?}: {}", args, said);
        assert!(!said.contains("usage:"), "{:?}: {}", args, said);
    }
    // With `--from`, a version it does not have is not held either.
    let run = from(&repo.path, REVISION, "9.9.9");
    assert_eq!(code(&run), Some(2));
    assert_eq!(text(&run.stdout), "");
}

#[test]
fn test_WB_REV_29_a_repository_that_is_not_set_up_ends_with_2() {
    // No `.watchbill/` at all.
    let empty = folder_named("empty");
    let run = from(&empty.path, REVISION, PINNED);
    assert_eq!(code(&run), Some(2));
    assert_eq!(text(&run.stdout), "");
    assert!(text(&run.stderr).contains(".watchbill"), "{}", text(&run.stderr));

    // A `watchbill.yml` with no line `revision:`.
    let repo = pinned_with(|_| {});
    fs::write(
        repo.path.join(".watchbill/watchbill.yml"),
        format!("watchbill: {}\n", PINNED),
    )
    .unwrap();
    let run = from(&repo.path, REVISION, PINNED);
    assert_eq!(code(&run), Some(2));
    assert_eq!(text(&run.stdout), "");
    assert!(text(&run.stderr).contains("revision"), "{}", text(&run.stderr));
}

/// A refusal of what is read ends with 1, says `limit:` after the name of the command and prints nothing.
fn assert_limit(run: &Output, named: &str) {
    assert_eq!(code(run), Some(1), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), "");
    let said = text(&run.stderr);
    assert!(said.starts_with("wb compare: limit: "), "{}", said);
    assert!(said.contains(named), "{}", said);
}

#[test]
fn test_WB_REV_29_files_that_are_not_the_revision_the_repository_names_are_refused_with_1() {
    // A file changed after the pin.
    let repo = pinned_with(|_| {});
    let rules = repo.path.join(".watchbill/revision/rules.yml");
    fs::write(&rules, format!("{}# more\n", read(&rules))).unwrap();
    let run = from(&repo.path, REVISION, PINNED);
    assert_limit(&run, "revision");
}

#[test]
fn test_WB_REV_29_a_version_that_two_different_revisions_have_ends_with_2_and_the_hash_names_one() {
    let repo = pinned_with(|watch| fs::write(watch.join("revision/roles/extra.md"), "Extra.\n").unwrap());
    pin(&repo.path, REVISION);
    let run = from(&repo.path, REVISION, REVISION);
    assert_eq!(code(&run), Some(2));
    assert_eq!(text(&run.stdout), "");
    assert!(text(&run.stderr).contains("two revisions"), "{}", text(&run.stderr));

    let there = pinned_hash(&repo.path);
    let here = installed_hash();
    let run = from(&repo.path, &here, &there);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), "added: revision/roles/extra.md\n");
}

#[test]
fn test_WB_REV_30_a_revision_named_by_version_or_by_hash_gives_the_same_output() {
    let repo = changed_repo();
    let there = pinned_hash(&repo.path);
    let here = installed_hash();
    let by_version = from(&repo.path, REVISION, PINNED);
    for (a, b) in [
        (here.as_str(), PINNED),
        (REVISION, there.as_str()),
        (here.as_str(), there.as_str()),
    ] {
        let run = from(&repo.path, a, b);
        assert_eq!(code(&run), Some(1));
        assert_eq!(run.stdout, by_version.stdout, "{} {}", a, b);
    }
}

#[test]
fn test_WB_REV_31_a_link_a_hidden_file_or_a_file_not_in_the_fixed_form_in_the_pinned_revision_is_refused_by_name_with_1(
) {
    let repo = pinned_with(|_| {});
    let watch = repo.path.join(".watchbill/revision");
    symlink("rules.yml", watch.join("roles/link.md")).unwrap();
    assert_limit(&from(&repo.path, REVISION, PINNED), "roles/link.md");

    let repo = pinned_with(|_| {});
    fs::write(repo.path.join(".watchbill/revision/roles/crlf.md"), "a\r\nb\r\n").unwrap();
    assert_limit(&from(&repo.path, REVISION, PINNED), "roles/crlf.md");

    let repo = pinned_with(|_| {});
    fs::write(repo.path.join(".watchbill/revision/roles/.hidden.md"), "Hidden.\n").unwrap();
    assert_limit(&from(&repo.path, REVISION, PINNED), "roles/.hidden.md");

    // `.watchbill` itself as a link is never followed.
    let real = pinned_with(|_| {});
    let outer = folder_named("outer");
    symlink(real.path.join(".watchbill"), outer.path.join(".watchbill")).unwrap();
    assert_limit(&from(&outer.path, REVISION, PINNED), "symbolic link");
}

#[test]
fn test_WB_REV_32_a_file_with_a_nul_byte_is_diffed_as_text_and_a_file_without_a_hunk_is_refused() {
    let repo = pinned_with(|watch| {
        let file = watch.join("revision/roles/coder.md");
        fs::write(&file, format!("{}\0 after a nul byte\n", read(&file))).unwrap();
    });
    let run = from(&repo.path, REVISION, PINNED);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    let out = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(
        out.starts_with(
            "changed: revision/roles/coder.md\n\n--- a/revision/roles/coder.md\n+++ b/revision/roles/coder.md\n@@ "
        ),
        "{}",
        out
    );
    assert!(out.contains("+\0 after a nul byte\n"), "{}", out);
    assert!(!out.contains("Binary"), "{}", out);

    // The system attributes file of git cannot be given from a test: the source turns it off, and asks git for text.
    let source = fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/compare.rs")).unwrap();
    assert!(
        source.contains("\"GIT_ATTR_NOSYSTEM\""),
        "the system attributes of git are read"
    );
    assert!(source.contains("\"--text\""), "git is not asked for text");
}

#[test]
fn test_WB_REV_32_the_output_does_not_change_with_the_git_configuration_of_the_person() {
    let repo = changed_repo();
    let plain = from(&repo.path, REVISION, PINNED);
    assert_eq!(code(&plain), Some(1));

    let home = folder_named("home");
    let config = home.path.join("config");
    fs::write(
        &config,
        "[diff]\n\tnoprefix = true\n\tcontext = 0\n\talgorithm = patience\n\tmnemonicPrefix = true\n\tcolorMoved = zebra\n\texternal = /bin/false\n\tinterHunkContext = 5\n[color]\n\tui = always\n\tdiff = always\n[core]\n\tabbrev = 4\n\tattributesFile = /nonexistent\n[diff \"x\"]\n\ttextconv = /bin/false\n",
    )
    .unwrap();
    // The configuration is given in the environment of the program, where git looks for it.
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["compare", "--from", repo.path.to_str().unwrap(), REVISION, PINNED])
        .current_dir(&home.path)
        .env_clear()
        .envs(env())
        .env("HOME", &home.path)
        .env("XDG_CONFIG_HOME", &home.path)
        .env("GIT_CONFIG_GLOBAL", &config)
        .env("GIT_CONFIG_SYSTEM", &config)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "diff.noprefix")
        .env("GIT_CONFIG_VALUE_0", "true")
        .env("GIT_EXTERNAL_DIFF", "/bin/false")
        .env("GIT_DIFF_OPTS", "--unified=0")
        .output()
        .unwrap();
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(run.stdout, plain.stdout);
}

/// Every file below a folder with its bytes, to hold that nothing was written.
fn tree(folder: &Path, found: &mut Vec<(String, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap()).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            found.push((format!("{}/", path.display()), Vec::new()));
            tree(&path, found);
        } else {
            found.push((path.display().to_string(), fs::read(&path).unwrap()));
        }
    }
}

#[test]
fn test_WB_REV_33_it_writes_nothing_and_asks_nothing_of_the_network() {
    let repo = changed_repo();
    let here = folder();
    let mut before = Vec::new();
    tree(&repo.path, &mut before);
    tree(&share(), &mut before);
    tree(&here.path, &mut before);
    let run = wb(
        &here.path,
        &["compare", "--from", repo.path.to_str().unwrap(), REVISION, PINNED],
        "",
    );
    assert_eq!(code(&run), Some(1));
    let mut after = Vec::new();
    tree(&repo.path, &mut after);
    tree(&share(), &mut after);
    tree(&here.path, &mut after);
    assert!(before == after, "a file was written");

    // The command has no network in it: no word of the sources that connects or asks a server.
    let source = fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/compare.rs")).unwrap();
    for word in ["TcpStream", "UdpSocket", "curl", "ssh", "http", "fetch"] {
        assert!(!source.contains(word), "src/compare.rs names {}", word);
    }
}

#[test]
fn test_WB_REV_34_a_wrong_use_ends_with_2_and_prints_the_usage() {
    let repo = pinned_with(|_| {});
    let path = repo.path.to_str().unwrap();
    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec![REVISION],
        vec![REVISION, REVISION, REVISION],
        vec!["--from"],
        vec!["--from", path],
        vec!["--from", path, "--from", path, REVISION, PINNED],
        vec!["--nothing", REVISION, REVISION],
        vec!["-x", REVISION, REVISION],
        vec!["--from=", REVISION, REVISION],
    ];
    for args in cases {
        let run = compare(&args);
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        let said = text(&run.stderr);
        assert!(said.starts_with("wb compare: "), "{:?}: {}", args, said);
        assert!(
            said.contains(&format!("\n\n{}", usage_alone("compare"))),
            "{:?}: {}",
            args,
            said
        );
    }
}

// A revision read from the history of a checkout of Watchbill (#303). The checkout is a stand-in made by the
// test: a git repository with `share/watchbill/revision/` and `share/watchbill/revisions.txt` committed. Its
// revisions are the installed one with a file `roles/extra.md` that tells them apart.

const EXTRA: &str = "share/watchbill/revision/roles/extra.md";

/// The most a file of the revision is read, as `REVISION_CAP` has it.
const CAP: usize = 16 * 1024 * 1024;

fn commit(repo: &Path) {
    git(repo, &["add", "-A", "-f"]);
    git(
        repo,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--no-verify",
            "--allow-empty",
            "-m",
            "A step",
        ],
    );
}

/// A repository with the files of the installed revision under `share/watchbill/`, an empty list of releases
/// but for a line of its own, and nothing committed.
fn uncommitted_checkout() -> Folder {
    let repo = repository_named("watchbill", None);
    git(&repo.path, &["config", "core.autocrlf", "false"]);
    git(&repo.path, &["config", "core.symlinks", "true"]);
    copy_all(&share().join("revision"), &repo.path.join("share/watchbill/revision"));
    put(
        &repo.path,
        "share/watchbill/revisions.txt",
        &format!("0.0.1  {}\n", "1".repeat(64)),
    );
    repo
}

fn checkout() -> Folder {
    let repo = uncommitted_checkout();
    commit(&repo.path);
    repo
}

/// The hash of the revision as it is on disk in the checkout.
fn disk_hash(repo: &Path) -> String {
    manifest::revision_hash(repo.join("share/watchbill")).unwrap()
}

fn add_line(repo: &Path, version: &str, hash: &str) {
    let path = repo.join("share/watchbill/revisions.txt");
    fs::write(&path, format!("{}{}  {}\n", read(&path), version, hash)).unwrap();
}

fn remove_line(repo: &Path, version: &str) {
    let path = repo.join("share/watchbill/revisions.txt");
    let kept: String = read(&path)
        .lines()
        .filter(|line| !line.starts_with(&format!("{} ", version)))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(path, kept).unwrap();
}

/// Commits a revision with `roles/extra.md` holding `extra`, and no new line in `revisions.txt`. Its hash.
fn step(repo: &Path, extra: &str) -> String {
    put(repo, EXTRA, extra);
    let hash = disk_hash(repo);
    commit(repo);
    hash
}

/// Commits a revision with the line of its version. Its hash.
fn release(repo: &Path, version: &str, extra: &str) -> String {
    put(repo, EXTRA, extra);
    let hash = disk_hash(repo);
    add_line(repo, version, &hash);
    commit(repo);
    hash
}

fn two_releases() -> (Folder, String, String) {
    let repo = checkout();
    let one = release(&repo.path, "9.1.0", "One.\n");
    let two = release(&repo.path, "9.2.0", "Two.\n");
    (repo, one, two)
}

const ONE_TO_TWO: &str = "changed: revision/roles/extra.md\n\n--- a/revision/roles/extra.md\n+++ b/revision/roles/extra.md\n@@ -1 +1 @@\n-One.\n+Two.\n";

const ADDED_EXTRA: &str = "added: revision/roles/extra.md\n";

fn in_folder(folder: &Path, args: &[&str]) -> Output {
    wb(folder, &[&["compare"], args].concat(), "")
}

/// A repository pinned to the installed revision with `roles/extra.md` holding `extra`.
fn pinned_extra(extra: &str) -> Folder {
    pinned_with(|watch| fs::write(watch.join("revision/roles/extra.md"), extra).unwrap())
}

/// The revision of the version `name` in the history of `repo` has the files of the installed one and `extra`.
fn assert_holds(repo: &Path, name: &str, extra: &str) {
    let expected = pinned_extra(extra);
    let run = in_folder(repo, &["--from", expected.path.to_str().unwrap(), name, PINNED]);
    assert_eq!(
        code(&run),
        Some(0),
        "{} {:?}: {}{}",
        name,
        extra,
        text(&run.stdout),
        text(&run.stderr)
    );
    assert_eq!(text(&run.stdout), "");
}

fn assert_differs(run: &Output, expected: &str) {
    assert_eq!(code(run), Some(1), "{}", text(&run.stderr));
    assert_eq!(text(&run.stderr), "");
    assert_eq!(text(&run.stdout), expected);
}

fn assert_not_found(run: &Output) {
    assert_eq!(code(run), Some(2), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(text(&run.stdout), "");
    let said = text(&run.stderr);
    assert!(said.starts_with("wb compare: "), "{}", said);
    assert!(!said.starts_with("wb compare: limit: "), "{}", said);
}

#[test]
fn test_WB_REV_35_a_revision_neither_installed_nor_pinned_is_found_by_version_in_the_history_of_a_checkout() {
    let (repo, _, _) = two_releases();
    assert_differs(&in_folder(&repo.path, &["9.1.0", "9.2.0"]), ONE_TO_TWO);
    assert_differs(&in_folder(&repo.path, &[REVISION, "9.1.0"]), ADDED_EXTRA);
}

#[test]
fn test_WB_REV_35_a_revision_neither_installed_nor_pinned_is_found_by_hash_in_the_history_of_a_checkout() {
    let (repo, one, two) = two_releases();
    assert_differs(&in_folder(&repo.path, &[&one, &two]), ONE_TO_TWO);
    assert_differs(&in_folder(&repo.path, &[REVISION, &one]), ADDED_EXTRA);
}

#[test]
fn test_WB_REV_35_the_repository_is_that_of_a_folder_below_the_root_that_wb_runs_in() {
    let (repo, _, _) = two_releases();
    assert_differs(
        &in_folder(&repo.path.join("share/watchbill/revision/roles"), &["9.1.0", "9.2.0"]),
        ONE_TO_TWO,
    );
}

#[test]
fn test_WB_REV_35_the_history_of_the_folder_wb_runs_in_is_searched_beside_the_repository_at_from() {
    let (repo, _, _) = two_releases();
    let other = pinned_extra("Two.\n");
    let run = in_folder(&repo.path, &["--from", other.path.to_str().unwrap(), "9.1.0", PINNED]);
    assert_differs(&run, ONE_TO_TWO);
}

#[test]
fn test_WB_REV_35_the_history_of_the_repository_at_from_is_not_searched() {
    let (repo, one, _) = two_releases();
    copy_all(
        &pinned_extra("Pinned.\n").path.join(".watchbill"),
        &repo.path.join(".watchbill"),
    );
    commit(&repo.path);
    let path = repo.path.to_str().unwrap();
    // A folder in no repository, and a repository that is not a checkout of Watchbill.
    let plain = folder();
    let other = repository_named("other", None);
    put(&other.path, "a.txt", "a\n");
    commit(&other.path);
    for here in [&plain.path, &other.path] {
        assert_not_found(&in_folder(here, &["--from", path, REVISION, "9.1.0"]));
        assert_not_found(&in_folder(here, &["--from", path, REVISION, &one]));
    }
}

#[test]
fn test_WB_REV_35_a_checkout_that_holds_the_files_only_on_disk_at_head_is_not_one() {
    for gone in [
        &["share/watchbill/revision", "share/watchbill/revisions.txt"][..],
        &["share/watchbill/revision"][..],
        &["share/watchbill/revisions.txt"][..],
    ] {
        let (repo, one, _) = two_releases();
        // HEAD no longer holds them; they stay on disk, and then are staged and not committed.
        git(&repo.path, &[&["rm", "-r", "-q", "--cached", "--"], gone].concat());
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
                "-m",
                "Gone",
            ],
        );
        assert_not_found(&in_folder(&repo.path, &[REVISION, "9.1.0"]));
        assert_not_found(&in_folder(&repo.path, &[REVISION, &one]));
        git(&repo.path, &["add", "-A", "-f"]);
        assert_not_found(&in_folder(&repo.path, &[REVISION, "9.1.0"]));
        assert_not_found(&in_folder(&repo.path, &[REVISION, &one]));
    }
}

#[test]
fn test_WB_REV_43_a_version_is_read_from_the_commit_that_adds_its_line_not_from_one_before_or_after() {
    let repo = checkout();
    step(&repo.path, "Before.\n");
    release(&repo.path, "9.1.0", "At the line.\n");
    step(&repo.path, "After.\n");
    release(&repo.path, "9.2.0", "Later.\n");
    assert_holds(&repo.path, "9.1.0", "At the line.\n");
}

#[test]
fn test_WB_REV_43_the_first_commit_that_adds_the_line_of_a_version_counts_when_a_later_one_adds_it_again() {
    let repo = checkout();
    release(&repo.path, "9.1.0", "First.\n");
    remove_line(&repo.path, "9.1.0");
    commit(&repo.path);
    release(&repo.path, "9.1.0", "Added again.\n");
    remove_line(&repo.path, "9.1.0");
    release(&repo.path, "9.1.0", "Changed in place.\n");
    assert_holds(&repo.path, "9.1.0", "First.\n");
}

#[test]
fn test_WB_REV_43_a_version_whose_line_was_added_on_a_branch_that_is_merged_is_found() {
    let repo = checkout();
    let main = git_text(&repo.path, &["symbolic-ref", "--short", "HEAD"]).unwrap();
    git(&repo.path, &["checkout", "-q", "-b", "side"]);
    release(&repo.path, "9.1.0", "On the side.\n");
    step(&repo.path, "Further on the side.\n");
    git(&repo.path, &["checkout", "-q", &main]);
    put(&repo.path, "a.txt", "a\n");
    commit(&repo.path);
    git(
        &repo.path,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge",
            "side",
        ],
    );
    assert_holds(&repo.path, "9.1.0", "On the side.\n");
}

#[test]
fn test_WB_REV_44_a_hash_is_read_from_a_commit_whose_files_give_it_also_where_no_line_names_it() {
    let repo = checkout();
    release(&repo.path, "9.1.0", "One.\n");
    let between = step(&repo.path, "Between.\n");
    release(&repo.path, "9.2.0", "Two.\n");
    assert_differs(
        &in_folder(&repo.path, &[&between, "9.2.0"]),
        &ONE_TO_TWO.replace("-One.", "-Between."),
    );
}

#[test]
fn test_WB_REV_35_the_history_searched_is_that_of_head_and_not_of_other_branches_tags_or_refs() {
    let repo = checkout();
    let main = git_text(&repo.path, &["symbolic-ref", "--short", "HEAD"]).unwrap();
    git(&repo.path, &["checkout", "-q", "-b", "side"]);
    let side = release(&repo.path, "9.1.0", "On the side.\n");
    let only = release(&repo.path, "9.3.0", "Only on the side.\n");
    git(&repo.path, &["tag", "kept"]);
    git(&repo.path, &["update-ref", "refs/remotes/origin/side", "HEAD"]);
    git(&repo.path, &["checkout", "-q", &main]);
    let head = release(&repo.path, "9.1.0", "On HEAD.\n");
    // The line of 9.1.0 was added on the side first, which HEAD does not reach.
    assert_holds(&repo.path, "9.1.0", "On HEAD.\n");
    for name in ["9.3.0", only.as_str(), side.as_str()] {
        assert_not_found(&in_folder(&repo.path, &[REVISION, name]));
        assert_not_found(&in_folder(&repo.path, &[name, REVISION]));
    }
    // With the side checked out, HEAD reaches its commits and no longer those of the other branch.
    git(&repo.path, &["checkout", "-q", "side"]);
    assert_holds(&repo.path, "9.3.0", "Only on the side.\n");
    assert_not_found(&in_folder(&repo.path, &[REVISION, &head]));
}

#[test]
fn test_WB_REV_36_the_files_of_a_revision_in_history_are_not_those_of_the_working_tree() {
    let (repo, one, _) = two_releases();
    // The disk differs from every commit, also from HEAD, which holds 9.2.0.
    put(&repo.path, EXTRA, "On disk.\n");
    put(&repo.path, "share/watchbill/revision/roles/disk.md", "Disk.\n");
    assert_differs(&in_folder(&repo.path, &["9.1.0", "9.2.0"]), ONE_TO_TWO);
    assert_differs(&in_folder(&repo.path, &[REVISION, &one]), ADDED_EXTRA);
    // Nothing of them on disk at all: HEAD holds them.
    fs::remove_dir_all(repo.path.join("share")).unwrap();
    assert_differs(&in_folder(&repo.path, &["9.1.0", "9.2.0"]), ONE_TO_TWO);
}

/// Runs `wb compare` in `folder` with a `git` first in `PATH` that runs the real one and keeps its arguments
/// and what it prints. The run, the arguments and the number of bytes git printed.
fn watched(folder: &Path, args: &[&str]) -> (Output, String, u64) {
    let (run, asked, bytes, _) = watched_output(folder, args);
    (run, asked, bytes)
}

/// As `watched`, with what git printed as well.
fn watched_output(folder: &Path, args: &[&str]) -> (Output, String, u64, String) {
    let vars = env();
    let path = vars
        .iter()
        .find(|(name, _)| name == "PATH")
        .map(|(_, v)| v.clone())
        .unwrap();
    let real = std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .expect("git is not in PATH");
    let kept = folder_named("watched");
    let script = kept.path.join("git");
    fs::write(
        &script,
        format!(
            "#!/bin/bash\nprintf '%s\\n' \"$*\" >> '{0}/args'\nset -o pipefail\n'{1}' \"$@\" | tee -a '{0}/printed'\n",
            kept.path.display(),
            real.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("compare")
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(vars)
        .env("PATH", format!("{}:{}", kept.path.display(), path))
        .output()
        .unwrap();
    let asked = fs::read_to_string(kept.path.join("args")).unwrap_or_default();
    let printed = fs::read(kept.path.join("printed")).unwrap_or_default();
    let said = String::from_utf8_lossy(&printed).into_owned();
    (run, asked, printed.len() as u64, said)
}

#[test]
fn test_WB_REV_36_the_files_of_a_revision_in_history_are_read_with_git_cat_file() {
    let (repo, _, _) = two_releases();
    let (run, asked, _) = watched(&repo.path, &["9.1.0", "9.2.0"]);
    assert_differs(&run, ONE_TO_TWO);
    assert!(asked.contains("cat-file"), "git was asked:\n{}", asked);
}

/// A checkout whose version 9.1.0 has a file `roles/big.md` of `size` bytes. The line of the version has the
/// hash of all the files where the file is within the cap, and of the others where it is over.
fn with_big_file(size: usize) -> Folder {
    let repo = checkout();
    put(&repo.path, EXTRA, "One.\n");
    let without = disk_hash(&repo.path);
    let big = format!("{}\n", "a".repeat(size - 1));
    put(&repo.path, "share/watchbill/revision/roles/big.md", &big);
    let hash = if size <= CAP { disk_hash(&repo.path) } else { without };
    add_line(&repo.path, "9.1.0", &hash);
    commit(&repo.path);
    fs::remove_file(repo.path.join("share/watchbill/revision/roles/big.md")).unwrap();
    commit(&repo.path);
    repo
}

#[test]
fn test_WB_REV_37_a_file_in_history_of_the_size_of_the_cap_is_read() {
    let repo = with_big_file(CAP);
    assert_differs(
        &in_folder(&repo.path, &[REVISION, "9.1.0"]),
        "added: revision/roles/big.md\nadded: revision/roles/extra.md\n",
    );
}

#[test]
fn test_WB_REV_37_a_file_in_history_over_the_cap_is_refused_and_its_content_is_never_taken_from_git() {
    let repo = with_big_file(CAP + 1);
    let (run, asked, printed) = watched(&repo.path, &[REVISION, "9.1.0"]);
    assert_limit(&run, "roles/big.md");
    assert!(asked.contains("cat-file"), "git was asked:\n{}", asked);
    assert!(printed < 1024 * 1024, "git printed {} bytes", printed);
}

#[test]
fn test_WB_REV_37_a_list_of_releases_in_history_over_the_cap_is_never_taken_from_git() {
    let repo = checkout();
    put(&repo.path, EXTRA, "One.\n");
    let path = repo.path.join("share/watchbill/revisions.txt");
    let small = read(&path);
    add_line(&repo.path, "9.1.0", &disk_hash(&repo.path));
    let mut big = read(&path);
    let other = "1".repeat(64);
    let mut n = 0;
    while big.len() <= CAP {
        big.push_str(&format!("1.0.{}  {}\n", n, other));
        n += 1;
    }
    fs::write(&path, big).unwrap();
    commit(&repo.path);
    fs::write(&path, small).unwrap();
    commit(&repo.path);
    let (run, asked, printed) = watched(&repo.path, &[REVISION, "9.1.0"]);
    // The line stands only in the list that is over the cap: that list is passed over, and the version is not found.
    assert_not_found(&run);
    assert!(asked.contains("cat-file"), "git was asked:\n{}", asked);
    assert!(printed < 1024 * 1024, "git printed {} bytes", printed);
}

#[test]
fn test_WB_REV_37_a_list_of_releases_in_history_over_the_cap_is_passed_over_in_the_search_for_a_version() {
    let repo = checkout();
    release(&repo.path, "9.1.0", "One.\n");
    // A commit whose list is over the cap, with a line that no other list has, and then the list as it was.
    let path = repo.path.join("share/watchbill/revisions.txt");
    let small = read(&path);
    add_line(&repo.path, "9.5.0", &disk_hash(&repo.path));
    let mut big = read(&path);
    let other = "1".repeat(64);
    let mut n = 0;
    while big.len() <= CAP {
        big.push_str(&format!("1.0.{}  {}\n", n, other));
        n += 1;
    }
    fs::write(&path, big).unwrap();
    commit(&repo.path);
    fs::write(&path, small).unwrap();
    commit(&repo.path);
    release(&repo.path, "9.2.0", "Two.\n");
    // The versions that other commits add a line for, one before that list and one after it, are found.
    let (run, _, printed) = watched(&repo.path, &["9.1.0", "9.2.0"]);
    assert_differs(&run, ONE_TO_TWO);
    assert!(printed < CAP as u64, "git printed {} bytes", printed);
    assert_not_found(&in_folder(&repo.path, &[REVISION, "9.5.0"]));
    assert_not_found(&in_folder(&repo.path, &["9.5.0", REVISION]));
    assert_not_found(&in_folder(&repo.path, &[REVISION, "9.9.9"]));
}

#[test]
fn test_WB_REV_37_there_is_no_cap_on_how_many_commits_that_change_the_revision_are_looked_at() {
    let repo = checkout();
    let one = release(&repo.path, "9.1.0", "One.\n");
    let branch = git_text(&repo.path, &["symbolic-ref", "HEAD"]).unwrap();
    let mut stream = String::new();
    for n in 0..2500 {
        let content = format!("Step {}.\n", n);
        stream.push_str(&format!(
            "commit {}\ncommitter Ada Lovelace <ada@example.org> {} +0000\ndata 5\nStep\n",
            branch,
            2_000_000_000u64 + n
        ));
        if n == 0 {
            stream.push_str(&format!("from {}^0\n", branch));
        }
        stream.push_str(&format!(
            "M 100644 inline {}\ndata {}\n{}\n",
            EXTRA,
            content.len(),
            content
        ));
    }
    let run = git_with(&repo.path, &["fast-import", "--quiet"], &[], stream.as_bytes());
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_differs(&in_folder(&repo.path, &[REVISION, "9.1.0"]), ADDED_EXTRA);
    assert_differs(&in_folder(&repo.path, &[REVISION, &one]), ADDED_EXTRA);
}

#[test]
fn test_WB_REV_37_only_the_commits_that_change_share_watchbill_are_looked_at() {
    let repo = checkout();
    let one = release(&repo.path, "9.1.0", "One.\n");
    let mut others = Vec::new();
    for n in 0..3 {
        put(&repo.path, "a.txt", &format!("{}\n", n));
        commit(&repo.path);
        others.push(git_text(&repo.path, &["rev-parse", "HEAD"]).unwrap());
    }
    release(&repo.path, "9.2.0", "Two.\n");
    // The middle one of the three is neither HEAD nor the parent of a commit that changes `share/watchbill/`:
    // git has no reason to print its name, also in a search that goes through all that is looked at.
    for (args, status) in [
        ([REVISION, one.as_str()], 1),
        ([REVISION, "9.1.0"], 1),
        ([REVISION, &"0".repeat(64)], 2),
    ] {
        let (run, asked, _, printed) = watched_output(&repo.path, &args);
        assert_eq!(code(&run), Some(status), "{:?}: {}", args, text(&run.stderr));
        assert!(!printed.contains(&others[1]), "{:?}: git was asked:\n{}", args, asked);
    }
}

/// A checkout whose version 9.1.0 is committed with what `spoil` puts in its `revision/`. The line of the
/// version has the hash of the files without it, so that a file left out in silence would pass.
fn spoiled(spoil: impl FnOnce(&Path)) -> Folder {
    let repo = checkout();
    put(&repo.path, EXTRA, "One.\n");
    let hash = disk_hash(&repo.path);
    add_line(&repo.path, "9.1.0", &hash);
    spoil(&repo.path.join("share/watchbill/revision"));
    commit(&repo.path);
    // HEAD is in order again, and so is the disk.
    fs::remove_dir_all(repo.path.join("share/watchbill/revision")).unwrap();
    copy_all(&share().join("revision"), &repo.path.join("share/watchbill/revision"));
    commit(&repo.path);
    repo
}

/// The files that are not in the fixed form: the path of each below `revision/`, and its bytes.
const NOT_FIXED: [(&str, &[u8]); 4] = [
    ("roles/.hidden.md", b"Hidden.\n"),
    ("roles/latin.md", b"\xe5\n"),
    ("roles/crlf.md", b"a\r\nb\r\n"),
    ("roles/open.md", b"No line break"),
];

fn assert_refused_in_history(path: &str, bytes: &[u8]) {
    let repo = spoiled(|revision| {
        let file = revision.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    });
    assert_limit(&in_folder(&repo.path, &[REVISION, "9.1.0"]), path);
    assert_limit(&in_folder(&repo.path, &["9.1.0", REVISION]), path);
}

#[test]
fn test_WB_REV_38_a_link_in_a_revision_read_from_git_is_refused_by_name_with_1() {
    let repo = spoiled(|revision| symlink("../rules.yml", revision.join("roles/link.md")).unwrap());
    assert_limit(&in_folder(&repo.path, &[REVISION, "9.1.0"]), "roles/link.md");
}

#[test]
fn test_WB_REV_38_a_file_not_in_the_fixed_form_in_a_revision_read_from_git_is_refused_by_name_with_1() {
    for (path, bytes) in NOT_FIXED {
        assert_refused_in_history(path, bytes);
    }
}

#[test]
fn test_WB_REV_38_what_wb_revision_refuses_besides_is_refused_in_a_revision_read_from_git() {
    // An empty file (WB-REV-11), a hidden folder and a name that ends with `~` (WB-REV-18).
    assert_refused_in_history("roles/empty.md", b"");
    assert_refused_in_history("roles/.folder/a.md", b"A.\n");
    assert_refused_in_history("roles/old.md~", b"Old.\n");
    // A name with a backslash (WB-REV-17).
    let repo = spoiled(|revision| fs::write(revision.join("roles/back\\slash.md"), "A.\n").unwrap());
    assert_limit(&in_folder(&repo.path, &[REVISION, "9.1.0"]), "roles/back");
}

#[test]
fn test_303_compare_from_git_12_files_read_from_git_are_held_to_the_checks_of_the_fixed_form_as_pinned_ones_are() {
    for (path, bytes) in NOT_FIXED {
        let pinned = pinned_with(|_| {});
        fs::write(pinned.path.join(".watchbill/revision").join(path), bytes).unwrap();
        assert_limit(&from(&pinned.path, REVISION, PINNED), path);
        assert_refused_in_history(path, bytes);
    }
}

/// Files that are not as `wb revision` reads them, beside a link: the path of each below `revision/`, and its
/// bytes.
const REFUSED: [(&str, &[u8]); 8] = [
    NOT_FIXED[0],
    NOT_FIXED[1],
    NOT_FIXED[2],
    NOT_FIXED[3],
    ("roles/empty.md", b""),
    ("roles/.folder/a.md", b"A.\n"),
    ("roles/old.md~", b"Old.\n"),
    ("roles/back\\slash.md", b"A.\n"),
];

/// Commits the revision with what `spoil` puts in its `revision/`, and then the revision as it was before.
fn spoiled_step(repo: &Path, spoil: impl FnOnce(&Path)) {
    let revision = repo.join("share/watchbill/revision");
    let kept = folder_named("kept");
    copy_all(&revision, &kept.path);
    spoil(&revision);
    commit(repo);
    fs::remove_dir_all(&revision).unwrap();
    copy_all(&kept.path, &revision);
    commit(repo);
}

fn write_below(revision: &Path, path: &str, bytes: &[u8]) {
    let file = revision.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, bytes).unwrap();
}

/// A commit for each kind of file that is refused, a link among them, each followed by one that takes it out.
fn every_spoiled_step(repo: &Path) {
    spoiled_step(repo, |revision| {
        symlink("../rules.yml", revision.join("roles/link.md")).unwrap()
    });
    for (path, bytes) in REFUSED {
        spoiled_step(repo, |revision| write_below(revision, path, bytes));
    }
}

#[test]
fn test_WB_REV_44_a_commit_with_files_not_in_the_fixed_form_is_passed_over_in_the_search_for_a_hash() {
    let repo = checkout();
    every_spoiled_step(&repo.path);
    let one = release(&repo.path, "9.1.0", "One.\n");
    every_spoiled_step(&repo.path);
    let two = release(&repo.path, "9.2.0", "Two.\n");
    every_spoiled_step(&repo.path);
    assert_differs(&in_folder(&repo.path, &[&one, &two]), ONE_TO_TWO);
    assert_differs(&in_folder(&repo.path, &[&two, REVISION]), &removed_extra());
    // A hash that no commit gives: the search passes every one of them and finds nothing.
    let unknown = "0".repeat(64);
    assert_not_found(&in_folder(&repo.path, &[REVISION, &unknown]));
    assert_not_found(&in_folder(&repo.path, &[&unknown, REVISION]));
}

fn removed_extra() -> String {
    ADDED_EXTRA.replace("added:", "removed:")
}

/// The hash of every file under `revision/` in `share/watchbill/`, whatever its form: that of the lines
/// `sha256sum` prints, sorted by path. `wb` and `manifest` give none for files they refuse.
fn hash_of_all(base: &Path) -> String {
    fn walk(base: &Path, below: &str, found: &mut Vec<String>) {
        for entry in fs::read_dir(base.join(below)).unwrap() {
            let entry = entry.unwrap();
            let path = format!("{}/{}", below, entry.file_name().to_str().unwrap());
            if entry.file_type().unwrap().is_dir() {
                walk(base, &path, found);
            } else {
                found.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    walk(base, "revision", &mut paths);
    paths.sort();
    let run = std::process::Command::new("sha256sum")
        .arg("--")
        .args(&paths)
        .current_dir(base)
        .output()
        .expect("sha256sum could not be started");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    manifest::hash_of(&text(&run.stdout))
}

#[test]
fn test_WB_REV_38_a_hash_that_the_files_of_a_commit_give_which_are_not_in_the_fixed_form_is_refused_by_name_with_1() {
    // The hash made here is the one of `wb` for files that it reads.
    assert_eq!(hash_of_all(&share()), installed_hash());
    // A name with a backslash is left out: `sha256sum` writes its line in another form.
    for (path, bytes) in REFUSED.iter().filter(|(path, _)| !path.contains('\\')) {
        let repo = checkout();
        // Other commits that are not in the fixed form, before and after, do not answer for this one.
        spoiled_step(&repo.path, |revision| write_below(revision, "roles/aaa.md", b"a\r\n"));
        let mut hash = String::new();
        spoiled_step(&repo.path, |revision| {
            write_below(revision, path, bytes);
            hash = hash_of_all(revision.parent().unwrap());
        });
        spoiled_step(&repo.path, |revision| write_below(revision, "roles/zzz.md", b"z\r\n"));
        assert_limit(&in_folder(&repo.path, &[REVISION, &hash]), path);
        assert_limit(&in_folder(&repo.path, &[&hash, REVISION]), path);
    }
}

#[test]
fn test_WB_REV_44_a_commit_with_a_link_gives_no_hash_and_is_passed_over_in_the_search_for_one() {
    // Beside the link, once nothing else is wrong, and once a file that is not in the fixed form.
    for beside in [None, Some(("roles/crlf.md", &b"a\r\n"[..]))] {
        let repo = checkout();
        let one = release(&repo.path, "9.1.0", "One.\n");
        // The only commit with these files. The hashes a search could make of them: with the link left out, with
        // the link as a file that holds the path it points at, and with the link followed.
        let mut hashes = Vec::new();
        spoiled_step(&repo.path, |revision| {
            write_below(revision, "roles/extra.md", b"Beside a link.\n");
            if let Some((path, bytes)) = beside {
                write_below(revision, path, bytes);
            }
            let base = revision.parent().unwrap();
            hashes.push(hash_of_all(base));
            let link = revision.join("roles/link.md");
            fs::write(&link, "../rules.yml").unwrap();
            hashes.push(hash_of_all(base));
            fs::remove_file(&link).unwrap();
            symlink("../rules.yml", &link).unwrap();
            hashes.push(hash_of_all(base));
        });
        let two = release(&repo.path, "9.2.0", "Two.\n");
        // The search passes the commit with the link and finds what is older.
        assert_differs(&in_folder(&repo.path, &[&one, &two]), ONE_TO_TWO);
        for hash in &hashes {
            assert_not_found(&in_folder(&repo.path, &[REVISION, hash]));
            assert_not_found(&in_folder(&repo.path, &[hash, REVISION]));
        }
    }
}

#[test]
fn test_WB_REV_37_a_commit_with_a_file_over_the_cap_is_passed_over_in_the_search_for_a_hash() {
    let repo = checkout();
    let one = release(&repo.path, "9.1.0", "One.\n");
    // The only commit with these files. Its hash with the big file, and with the big file left out.
    let mut hashes = Vec::new();
    spoiled_step(&repo.path, |revision| {
        write_below(revision, "roles/extra.md", b"Beside a big file.\n");
        let base = revision.parent().unwrap();
        hashes.push(hash_of_all(base));
        let big = format!("{}\n", "a".repeat(CAP));
        write_below(revision, "roles/big.md", big.as_bytes());
        hashes.push(hash_of_all(base));
    });
    let two = release(&repo.path, "9.2.0", "Two.\n");
    // The search passes that commit and finds what is older, without taking the big file from git.
    let (run, asked, printed) = watched(&repo.path, &[&one, &two]);
    assert_differs(&run, ONE_TO_TWO);
    assert!(printed < CAP as u64, "git printed {} bytes:\n{}", printed, asked);
    hashes.push("0".repeat(64));
    for hash in &hashes {
        for args in [[REVISION, hash.as_str()], [hash.as_str(), REVISION]] {
            let (run, asked, printed) = watched(&repo.path, &args);
            assert_not_found(&run);
            assert!(printed < CAP as u64, "git printed {} bytes:\n{}", printed, asked);
        }
    }
}

#[test]
fn test_WB_REV_39_a_version_whose_line_has_a_hash_that_its_commit_does_not_give_is_refused_with_1() {
    let repo = checkout();
    // The hash on the line is that of files that only a later commit has, and a later commit sets the line right.
    put(&repo.path, EXTRA, "Said.\n");
    let said = disk_hash(&repo.path);
    put(&repo.path, EXTRA, "Given.\n");
    let given = disk_hash(&repo.path);
    add_line(&repo.path, "9.1.0", &said);
    commit(&repo.path);
    step(&repo.path, "Said.\n");
    remove_line(&repo.path, "9.1.0");
    release(&repo.path, "9.1.0", "Given.\n");
    assert_eq!(disk_hash(&repo.path), given);
    for args in [[REVISION, "9.1.0"], ["9.1.0", REVISION]] {
        assert_limit(&in_folder(&repo.path, &args), "");
    }
}

#[test]
fn test_WB_REV_40_a_version_that_no_commit_adds_a_line_for_ends_with_2() {
    let (repo, _, _) = two_releases();
    // A line on disk alone is in no commit.
    add_line(&repo.path, "9.3.0", &disk_hash(&repo.path));
    for name in ["9.9.9", "9.3.0", "9.1", "1.0"] {
        assert_not_found(&in_folder(&repo.path, &[REVISION, name]));
        assert_not_found(&in_folder(&repo.path, &[name, REVISION]));
    }
}

#[test]
fn test_WB_REV_40_a_hash_that_no_commit_gives_ends_with_2() {
    let (repo, _, _) = two_releases();
    put(&repo.path, EXTRA, "On disk alone.\n");
    for hash in ["0".repeat(64), disk_hash(&repo.path)] {
        assert_not_found(&in_folder(&repo.path, &[REVISION, &hash]));
        assert_not_found(&in_folder(&repo.path, &[&hash, REVISION]));
    }
}

#[test]
fn test_WB_REV_41_it_writes_nothing_when_it_reads_a_revision_from_git() {
    let (repo, one, _) = two_releases();
    // The same bytes written again: a git that refreshes the index would write it.
    let rules = repo.path.join("share/watchbill/revision/rules.yml");
    fs::write(&rules, read(&rules)).unwrap();
    let beside = folder_named("beside");
    let snapshot = || {
        let mut found = Vec::new();
        tree(&repo.path, &mut found);
        tree(&share(), &mut found);
        tree(&beside.path, &mut found);
        found
    };
    let before = snapshot();
    for args in [[one.as_str(), "9.2.0"], ["9.1.0", "9.2.0"]] {
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
            .arg("compare")
            .args(args)
            .current_dir(&repo.path)
            .env_clear()
            .envs(env())
            .env("HOME", &beside.path)
            .env("TMPDIR", &beside.path)
            .output()
            .unwrap();
        assert_differs(&run, ONE_TO_TWO);
    }
    assert!(before == snapshot(), "a file was written");
}

#[test]
fn test_WB_REV_41_an_object_that_a_partial_clone_lacks_is_not_asked_of_the_network() {
    let (repo, _, _) = two_releases();
    let blob = git_text(&repo.path, &["rev-parse", &format!("HEAD~1:{}", EXTRA)]).unwrap();
    fs::remove_file(repo.path.join(".git/objects").join(&blob[..2]).join(&blob[2..])).unwrap();
    // The repository is a partial clone: git asks its remote for an object it lacks. What would reach the
    // network is a program of the test, which only leaves a mark.
    let net = folder_named("net");
    let mark = net.path.join("asked");
    let ssh = net.path.join("ssh");
    fs::write(&ssh, format!("#!/bin/sh\n: > '{}'\nexit 1\n", mark.display())).unwrap();
    fs::set_permissions(&ssh, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    for (name, value) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.url", "ssh://nowhere.invalid/watchbill.git"),
        ("remote.origin.promisor", "true"),
        ("core.sshCommand", ssh.to_str().unwrap()),
    ] {
        git(&repo.path, &["config", name, value]);
    }
    // The stand-in is sound: git left to itself asks.
    let own = git_with(&repo.path, &["cat-file", "blob", &blob], &[], b"");
    assert!(!own.status.success() && mark.exists(), "git did not ask the remote");
    fs::remove_file(&mark).unwrap();

    let run = in_folder(&repo.path, &[REVISION, "9.1.0"]);
    assert!(!mark.exists(), "the remote was asked");
    assert_limit(&run, "");
}

#[test]
fn test_WB_REV_42_the_installed_revision_answers_as_without_history_when_the_history_says_otherwise() {
    let hash = installed_hash();
    let right = checkout();
    release(&right.path, REVISION, "Another under the installed version.\n");
    // A line of the installed version whose hash its commit does not give.
    let wrong = checkout();
    add_line(&wrong.path, REVISION, &"2".repeat(64));
    step(&wrong.path, "Wrong.\n");
    for repo in [&right, &wrong] {
        for args in [
            [REVISION, REVISION],
            [REVISION, hash.as_str()],
            [hash.as_str(), REVISION],
        ] {
            let run = in_folder(&repo.path, &args);
            assert_eq!(code(&run), Some(0), "{:?}: {}", args, text(&run.stderr));
            assert_eq!(text(&run.stdout), "", "{:?}", args);
            assert_eq!(text(&run.stderr), "", "{:?}", args);
        }
    }
}

#[test]
fn test_WB_REV_42_the_revision_at_from_answers_as_without_history_when_the_history_says_otherwise() {
    let repo = checkout();
    release(&repo.path, PINNED, "In history.\n");
    let pinned = pinned_extra("At from.\n");
    let path = pinned.path.to_str().unwrap();
    let there = pinned_hash(&pinned.path);
    for name in [PINNED, there.as_str()] {
        let run = in_folder(&repo.path, &["--from", path, REVISION, name]);
        assert_differs(&run, ADDED_EXTRA);
    }
    // A version that two revisions have, the installed and the pinned one, stays so.
    pin(&pinned.path, REVISION);
    release(&repo.path, "9.1.0", "One.\n");
    let run = in_folder(&repo.path, &["--from", path, REVISION, REVISION]);
    assert_not_found(&run);
    assert!(text(&run.stderr).contains("two revisions"), "{}", text(&run.stderr));
}

/// A checkout whose version 9.1.0 has the files of `changed_repo`.
fn changed_in_history() -> Folder {
    let repo = checkout();
    let changed = changed_repo();
    let revision = repo.path.join("share/watchbill/revision");
    fs::remove_dir_all(&revision).unwrap();
    copy_all(&changed.path.join(".watchbill/revision"), &revision);
    add_line(&repo.path, "9.1.0", &disk_hash(&repo.path));
    commit(&repo.path);
    fs::remove_dir_all(&revision).unwrap();
    copy_all(&share().join("revision"), &revision);
    commit(&repo.path);
    repo
}

#[test]
fn test_WB_REV_32_the_output_with_a_side_read_from_git_does_not_change_with_configuration_attributes_or_external_diff()
{
    let repo = changed_in_history();
    let expected = expected_diff(&repo);
    assert_differs(&in_folder(&repo.path, &[REVISION, "9.1.0"]), &expected);
    let reverse = in_folder(&repo.path, &["9.1.0", REVISION]);
    assert_eq!(code(&reverse), Some(1), "{}", text(&reverse.stderr));

    let settings = "[diff]\n\tnoprefix = true\n\tcontext = 0\n\talgorithm = patience\n\tmnemonicPrefix = true\n\tcolorMoved = zebra\n\texternal = /bin/false\n\tinterHunkContext = 5\n[color]\n\tui = always\n\tdiff = always\n[core]\n\tabbrev = 4\n\tautocrlf = true\n[log]\n\tdecorate = full\n\tshowSignature = true\n[diff \"x\"]\n\ttextconv = /bin/false\n\tcommand = /bin/false\n[filter \"x\"]\n\tsmudge = /bin/false\n\trequired = true\n";
    let attributes = "* -text diff=x filter=x\n";
    let home = folder_named("home");
    let config = home.path.join("config");
    fs::write(&config, settings).unwrap();
    put(&home.path, "git/attributes", attributes);
    put(&repo.path, ".gitattributes", attributes);
    commit(&repo.path);
    put(&repo.path, ".git/info/attributes", attributes);
    let local = repo.path.join(".git/config");
    fs::write(&local, format!("{}{}", read(&local), settings)).unwrap();
    for (args, wanted) in [
        ([REVISION, "9.1.0"], expected.as_bytes()),
        (["9.1.0", REVISION], reverse.stdout.as_slice()),
    ] {
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
            .arg("compare")
            .args(args)
            .current_dir(&repo.path)
            .env_clear()
            .envs(env())
            .env("HOME", &home.path)
            .env("XDG_CONFIG_HOME", &home.path)
            .env("GIT_CONFIG_GLOBAL", &config)
            .env("GIT_CONFIG_SYSTEM", &config)
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "diff.noprefix")
            .env("GIT_CONFIG_VALUE_0", "true")
            .env("GIT_EXTERNAL_DIFF", "/bin/false")
            .env("GIT_DIFF_OPTS", "--unified=0")
            .output()
            .unwrap();
        assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
        assert_eq!(text(&run.stdout), text(wanted), "{:?}", args);
    }
}

#[test]
fn test_WB_REV_32_a_file_read_from_git_is_diffed_against_the_installed_file_as_text_with_nothing_written() {
    let repo = checkout();
    let file = repo.path.join("share/watchbill/revision/roles/coder.md");
    let installed = read(&file);
    fs::write(&file, format!("{}\0 after a nul byte\n", installed)).unwrap();
    add_line(&repo.path, "9.1.0", &disk_hash(&repo.path));
    commit(&repo.path);
    fs::write(&file, &installed).unwrap();
    put(&repo.path, ".gitattributes", "*.md binary\n");
    commit(&repo.path);
    // No folder for a temporary file can be made or used.
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["compare", REVISION, "9.1.0"])
        .current_dir(&repo.path)
        .env_clear()
        .envs(env())
        .env("TMPDIR", "/dev/null/no-folder")
        .output()
        .unwrap();
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    assert!(
        out.starts_with(
            "changed: revision/roles/coder.md\n\n--- a/revision/roles/coder.md\n+++ b/revision/roles/coder.md\n@@ "
        ),
        "{}",
        out
    );
    assert!(out.ends_with("+\0 after a nul byte\n"), "{}", out);
}

/// The words of `wb help compare` below its usage, on one line.
fn help_words() -> String {
    let here = folder();
    let run = wb(&here.path, &["help", "compare"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let out = text(&run.stdout);
    let (_, below) = out.split_once("\n\n").expect("the help has no text below its usage");
    let words = below.split_whitespace().collect::<Vec<_>>().join(" ");
    words.strip_prefix("compare ").unwrap_or(&words).to_string()
}

#[test]
fn test_303_compare_from_git_11_the_help_no_longer_says_that_the_other_revision_is_that_of_the_repository_at_from() {
    let help = help_words();
    assert!(
        !help.contains("The installed revision is one; the other is that of the repository at --from"),
        "{}",
        help
    );
}

#[test]
fn test_303_compare_from_git_11_the_help_says_a_revision_can_be_read_from_the_history_of_a_checkout() {
    let help = help_words();
    let says_it = |sentence: &str| {
        sentence.contains("revision")
            && sentence.contains("read")
            && sentence.contains("history")
            && sentence.contains("checkout of Watchbill")
    };
    assert!(help.split(". ").any(says_it), "{}", help);
}

#[test]
fn test_303_compare_from_git_11_each_sentence_of_the_help_is_in_the_man_page() {
    let page = read(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packaging/man/wb-compare.1"));
    let page = page.replace("\\-", "-").replace("\\fB", "").replace("\\fR", "");
    let page = page.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    for sentence in help_words().split(". ") {
        let sentence = sentence.trim_end_matches('.').to_lowercase();
        assert!(page.contains(&sentence), "not in the man page: {}", sentence);
    }
}

// ---- #658: `wb compare` compares two revisions that are installed or pinned; history is not read (#303 cut) ----

#[test]
fn test_WB_REV_201_in_a_checkout_of_watchbill_a_revision_found_only_in_its_history_ends_with_2() {
    let (repo, one, two) = two_releases();
    for args in [
        vec!["9.1.0", "9.2.0"],
        vec![one.as_str(), two.as_str()],
        vec![REVISION, "9.1.0"],
        vec![REVISION, two.as_str()],
    ] {
        assert_not_found(&in_folder(&repo.path, &args));
    }
    // From below its root too.
    assert_not_found(&in_folder(
        &repo.path.join("share/watchbill/revision/roles"),
        &["9.1.0", "9.2.0"],
    ));
    // The installed revision and the one pinned at `--from` still compare there.
    let pinned = pinned_extra("One.\n");
    assert_differs(
        &in_folder(&repo.path, &["--from", pinned.path.to_str().unwrap(), REVISION, PINNED]),
        ADDED_EXTRA,
    );
}

#[test]
fn test_WB_REV_202_the_help_and_the_page_of_compare_say_nothing_of_reading_a_revision_from_history() {
    let help = help_words();
    assert!(!help.contains("history"), "{}", help);
    assert!(!help.contains("checkout of Watchbill"), "{}", help);
    let page = read(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packaging/man/wb-compare.1"));
    let page = page.replace("\\-", "-").replace("\\fB", "").replace("\\fR", "");
    let page = page.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(!page.contains("history"), "{}", page);
    assert!(!page.contains("checkout of Watchbill"), "{}", page);
}
