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

// WB-CMD-363 holds for a name or a word alone: the path of a repository may begin with `-` (#754).
#[test]
fn test_WB_CMD_366_from_takes_the_path_of_a_repository_that_begins_with_a_dash() {
    let here = folder();
    copy_all(&pinned_with(|_| {}).path, &here.path.join("-x"));
    for given in [&["--from", "-x"][..], &["--from=-x"]] {
        // `PINNED` is found in the repository at `-x` and nowhere else.
        let run = wb(&here.path, &[&["compare"], given, &[REVISION, PINNED]].concat(), "");
        assert_eq!(code(&run), Some(0), "{:?}: {}", given, text(&run.stderr));
        assert_eq!(text(&run.stdout), "", "{:?}", given);
        assert_eq!(text(&run.stderr), "", "{:?}", given);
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
fn test_WB_REV_203_a_version_or_a_hash_that_is_not_held_ends_with_2_and_prints_nothing_on_standard_output() {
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
fn test_WB_REV_203_a_repository_that_is_not_set_up_ends_with_2() {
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
fn test_WB_REV_203_files_that_are_not_the_revision_the_repository_names_are_refused_with_1() {
    // A file changed after the pin.
    let repo = pinned_with(|_| {});
    let rules = repo.path.join(".watchbill/revision/rules.yml");
    fs::write(&rules, format!("{}# more\n", read(&rules))).unwrap();
    let run = from(&repo.path, REVISION, PINNED);
    assert_limit(&run, "revision");
}

#[test]
fn test_WB_REV_203_a_version_that_two_different_revisions_have_ends_with_2_and_the_hash_names_one() {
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
fn test_WB_REV_204_a_file_with_a_nul_byte_is_diffed_as_text_and_a_file_without_a_hunk_is_refused() {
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
fn test_WB_REV_204_the_output_does_not_change_with_the_git_configuration_of_the_person() {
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

const ADDED_EXTRA: &str = "added: revision/roles/extra.md\n";

fn in_folder(folder: &Path, args: &[&str]) -> Output {
    wb(folder, &[&["compare"], args].concat(), "")
}

/// A repository pinned to the installed revision with `roles/extra.md` holding `extra`.
fn pinned_extra(extra: &str) -> Folder {
    pinned_with(|watch| fs::write(watch.join("revision/roles/extra.md"), extra).unwrap())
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
