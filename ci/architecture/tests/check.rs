//! The program `architecture <base> <head>` (#652), run as a process: the difference between the models of
//! `watchbill` in two exports of LikeC4 as JSON, and the approval of the head's model, a commit of
//! `docs/architecture/APPROVED` signed by a key of `.watchbill/signers` with the role `architecture`. Moved from
//! `wb`'s `tests/architecture_check.rs` (#579), where it was `wb check --architecture`; each test is renamed to the
//! row that replaces its own. The exports are those of `tests/fixtures/` (see `tests/model.rs`).
//!
//! The tests run the program in a repository made for the test, with keys made by the test with `ssh-keygen` in a
//! home of its own: `HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point there, and no ssh agent is handed on.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const APPROVED: &str = "docs/architecture/APPROVED";
const SIGNERS: &str = ".watchbill/signers";

/// The usage of the program, which ends what it says after a wrong use.
const USAGE: &str = "usage: architecture <base> <head>\n";

// ---- The bench of the program ----

/// A repository of a test, with the home folder its git and the program run in, and the keys made there.
struct Bench {
    repo: Folder,
    home: Folder,
}

/// The environment of a test: that of `common::env`, with a home, git's config and no ssh agent of the test's own.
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

impl Bench {
    /// A repository whose `main` holds `.watchbill/signers` with Ada (the role `architecture`) and Bob (`accept` and
    /// `start`), and a branch `change` from it, checked out. Eve has a key and is in no list.
    fn new() -> Bench {
        let repo = folder_named("brake-controller");
        let home = folder_named("home");
        fs::write(home.path.join(".gitconfig"), "").unwrap();
        let bench = Bench { repo, home };
        bench.git(&["init", "-q", "-b", "main"]);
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
        let list = format!(
            "{}{}",
            bench.line("ada@example.org", "architecture", "ada"),
            bench.line("bob@example.org", "accept,start", "bob")
        );
        bench.put(SIGNERS, &list);
        bench.put("src/brake.c", "int brake(void) { return 1; }\n");
        bench.git(&["add", "--", SIGNERS, "src/brake.c"]);
        bench.git(&["commit", "-q", "-m", "The project's keys"]);
        bench.git(&["checkout", "-q", "-b", "change"]);
        bench
    }

    fn run(&self, program: &str, args: &[&str], dir: &Path) -> Output {
        Command::new(program)
            .args(args)
            .current_dir(dir)
            .env_clear()
            .envs(env_in(&self.home.path))
            .stdin(Stdio::null())
            .output()
            .expect("a program could not be started")
    }

    /// git in the repository, which must end with 0; what it printed.
    fn git(&self, args: &[&str]) -> String {
        let run = self.run("git", args, &self.repo.path);
        assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
        text(&run.stdout)
    }

    /// The private key of `name`, made the first time it is asked for.
    fn key(&self, name: &str) -> PathBuf {
        let folder = self.home.path.join("keys");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        if !path.exists() {
            let run = self.run(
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

    /// A line of `.watchbill/signers`: the identity, the roles and the public key of `name`.
    fn line(&self, identity: &str, roles: &str, name: &str) -> String {
        let key = self.key(name);
        let public = read(&PathBuf::from(format!("{}.pub", key.display())));
        let public: Vec<&str> = public.split_whitespace().take(2).collect();
        format!("{} roles=\"{}\" {}\n", identity, roles, public.join(" "))
    }

    fn put(&self, path: &str, body: &str) {
        put(&self.repo.path, path, body);
    }

    /// Commits what is staged, signed with the key of `by`, or not signed where it is `None`.
    fn commit(&self, by: Option<&str>, message: &str) {
        match by {
            None => {
                self.git(&["commit", "-q", "--no-gpg-sign", "-m", message]);
            }
            Some(name) => {
                let key = self.key(name);
                let signing = format!("user.signingkey={}", key.display());
                self.git(&[
                    "-c",
                    "gpg.format=ssh",
                    "-c",
                    &signing,
                    "commit",
                    "-q",
                    "-S",
                    "-m",
                    message,
                ]);
            }
        }
    }

    /// Commits `docs/architecture/APPROVED` holding `hash` and a line feed, signed by `by`.
    fn approve(&self, hash: &str, by: Option<&str>) -> String {
        self.put(APPROVED, &format!("{}\n", hash));
        self.git(&["add", "--", APPROVED]);
        self.commit(by, "The model is approved");
        self.git(&["rev-parse", "HEAD"]).trim().to_string()
    }

    /// The program `architecture`, in the repository.
    fn program(&self, args: &[&str]) -> Output {
        self.run(env!("CARGO_BIN_EXE_architecture"), args, &self.repo.path)
    }

    /// The program with the recorded exports `base` and `head`.
    fn check(&self, base: &str, head: &str) -> Output {
        let base = fixture(base);
        let head = fixture(head);
        self.program(&[base.to_str().unwrap(), head.to_str().unwrap()])
    }

    /// The refs, the state of the working tree and `HEAD`: what a command that only reads leaves as it is.
    fn snapshot(&self) -> (String, String, String) {
        (
            self.git(&["for-each-ref", "--format=%(refname) %(objectname)"]),
            self.git(&["status", "--porcelain", "--ignored", "--untracked-files=all"]),
            self.git(&["rev-parse", "HEAD"]),
        )
    }
}

fn out_of(run: &Output) -> String {
    text(&run.stdout)
}

fn err_of(run: &Output) -> String {
    text(&run.stderr)
}

/// Both streams, for a failure's message.
fn said(run: &Output) -> String {
    format!("stdout:\n{}\nstderr:\n{}", out_of(run), err_of(run))
}

// ---- WB-CMD-316: no difference ----

#[test]
fn test_WB_CMD_316_no_difference_ends_with_0_says_so_and_reads_no_APPROVED() {
    let bench = Bench::new();
    // An APPROVED that would not hold, were it read.
    bench.approve("not a hash", None);
    let run = bench.check("whole.json", "description-changed.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert!(out_of(&run).contains("no difference"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_316_no_difference_holds_with_no_APPROVED_at_all() {
    let bench = Bench::new();
    let run = bench.check("whole.json", "whole.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert!(out_of(&run).contains("no difference"), "{}", said(&run));
}

// ---- WB-CMD-316: a difference, approved ----

#[test]
fn test_WB_CMD_316_a_difference_approved_by_a_key_with_the_role_architecture_ends_with_0_and_is_printed() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, Some("ada"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    let out = out_of(&run);
    assert!(
        out.contains("The model differs:\n  + element \"wb.architecture\" \"component\"\n"),
        "{}",
        said(&run)
    );
    assert!(!out.contains("Its contracts differ:"), "{}", said(&run));
    assert!(out.contains(ADDED_HASH), "{}", said(&run));
    assert!(out.contains("ada@example.org"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_316_a_later_commit_that_leaves_APPROVED_as_it_is_keeps_the_approval() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, Some("ada"));
    bench.put("src/brake.c", "int brake(void) { return 2; }\n");
    bench.git(&["add", "--", "src/brake.c"]);
    bench.commit(None, "A change of the code alone");
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
}

#[test]
fn test_WB_CMD_314_a_contract_changed_is_printed_under_its_own_heading() {
    let bench = Bench::new();
    let run = bench.check("whole.json", "contract-changed.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    let out = out_of(&run);
    assert!(
        out.contains(
            "Its contracts differ:\n  + contract \"adapterInterface\" \"metadata\" \"operations\" \"issue_labels\"\n"
        ),
        "{}",
        said(&run)
    );
    assert!(!out.contains("The model differs:"), "{}", said(&run));
}

// ---- WB-CMD-316: a difference, not approved, and why ----

#[test]
fn test_WB_CMD_316_a_difference_with_no_APPROVED_ends_with_1_and_names_the_head_s_hash() {
    let bench = Bench::new();
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    let out = out_of(&run);
    assert!(
        out.contains("+ element \"wb.architecture\" \"component\""),
        "{}",
        said(&run)
    );
    assert!(out.contains("no docs/architecture/APPROVED"), "{}", said(&run));
    assert!(out.contains(ADDED_HASH), "{}", said(&run));
}

#[test]
fn test_WB_CMD_316_an_approval_that_is_not_signed_ends_with_1() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, None);
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("is not signed"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_316_an_approval_signed_by_a_key_without_the_role_architecture_ends_with_1() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, Some("bob"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    let out = out_of(&run);
    assert!(out.contains("bob@example.org"), "{}", said(&run));
    assert!(out.contains("without the role architecture"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_316_an_approval_signed_by_a_key_not_in_the_list_ends_with_1() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, Some("eve"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(
        out_of(&run).contains("not in .watchbill/signers of main"),
        "{}",
        said(&run)
    );
}

#[test]
fn test_WB_CMD_316_an_approval_of_another_hash_ends_with_1_and_names_the_head_s_hash() {
    let bench = Bench::new();
    // The base's model was approved, not the head's.
    bench.approve(WHOLE_HASH, Some("ada"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    let out = out_of(&run);
    assert!(out.contains("not the hash of this model"), "{}", said(&run));
    assert!(out.contains(ADDED_HASH), "{}", said(&run));
    // The head's hash in capitals is not the hash either.
    bench.approve(&ADDED_HASH.to_uppercase(), Some("ada"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("not the hash of this model"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_316_a_later_unsigned_commit_that_changes_APPROVED_voids_the_signed_one() {
    let bench = Bench::new();
    bench.approve(WHOLE_HASH, Some("ada"));
    bench.approve(ADDED_HASH, None);
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("is not signed"), "{}", said(&run));
}

// ---- WB-CMD-317: whose keys, and which commit ----

#[test]
fn test_WB_CMD_317_a_key_the_head_s_own_signers_adds_does_not_count() {
    let bench = Bench::new();
    let list = format!(
        "{}{}",
        read(&bench.repo.path.join(SIGNERS)),
        bench.line("eve@example.org", "architecture", "eve")
    );
    bench.put(SIGNERS, &list);
    bench.git(&["add", "--", SIGNERS]);
    bench.commit(Some("eve"), "Eve's key");
    bench.approve(ADDED_HASH, Some("eve"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(
        out_of(&run).contains("not in .watchbill/signers of main"),
        "{}",
        said(&run)
    );
}

/// Puts `list` as `.watchbill/signers` on `main`, in a commit of its own, and goes back to `change`.
fn list_on_main(bench: &Bench, list: &str) {
    bench.git(&["checkout", "-q", "main"]);
    bench.put(SIGNERS, list);
    bench.git(&["add", "--", SIGNERS]);
    bench.commit(None, "The project's keys, changed");
    bench.git(&["checkout", "-q", "change"]);
}

#[test]
fn test_WB_CMD_317_a_list_on_main_with_a_role_wb_does_not_know_counts_for_nothing() {
    let bench = Bench::new();
    let list = format!(
        "{}{}",
        bench.line("ada@example.org", "architecture,bogus", "ada"),
        bench.line("bob@example.org", "accept,start", "bob")
    );
    list_on_main(&bench, &list);
    bench.approve(ADDED_HASH, Some("ada"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(
        out_of(&run).contains("line 1: the role `bogus` is not known"),
        "{}",
        said(&run)
    );
}

#[test]
fn test_WB_CMD_317_a_list_on_main_with_a_line_that_does_not_hold_counts_for_nothing() {
    let bench = Bench::new();
    let list = format!("{}not a line\n", bench.line("ada@example.org", "architecture", "ada"));
    list_on_main(&bench, &list);
    bench.approve(ADDED_HASH, Some("ada"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("line 2: a line is an identity"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_317_a_list_on_main_with_a_key_on_two_lines_counts_for_nothing() {
    let bench = Bench::new();
    let list = format!(
        "{}{}",
        bench.line("ada@example.org", "architecture", "ada"),
        bench.line("eve@example.org", "accept", "ada")
    );
    list_on_main(&bench, &list);
    bench.approve(ADDED_HASH, Some("ada"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(
        out_of(&run).contains("line 2: the key stands on two lines"),
        "{}",
        said(&run)
    );
}

#[test]
fn test_WB_CMD_317_an_approval_with_a_second_signature_header_does_not_check() {
    let bench = Bench::new();
    let signed = bench.approve(ADDED_HASH, Some("ada"));
    let raw = bench.git(&["cat-file", "commit", &signed]);
    // The header `gpgsig` and its continued lines, written a second time after the first.
    let lines: Vec<&str> = raw.split_inclusive('\n').collect();
    let start = lines.iter().position(|line| line.starts_with("gpgsig ")).unwrap();
    let end = start
        + 1
        + lines[start + 1..]
            .iter()
            .take_while(|line| line.starts_with(' '))
            .count();
    let header: String = lines[start..end].concat();
    let twice = format!("{}{}{}", lines[..end].concat(), header, lines[end..].concat());
    let file = bench.home.path.join("twice");
    fs::write(&file, twice).unwrap();
    let forged = bench
        .git(&[
            "hash-object",
            "-t",
            "commit",
            "-w",
            "--literally",
            file.to_str().unwrap(),
        ])
        .trim()
        .to_string();
    bench.git(&["update-ref", "HEAD", &forged]);
    assert_eq!(
        bench.git(&["cat-file", "commit", "HEAD"]).matches("\ngpgsig ").count(),
        2
    );
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(
        out_of(&run).contains("has a signature that does not check"),
        "{}",
        said(&run)
    );
}

/// An approval signed by Ada on a branch of its own, `signed`, and the same approval unsigned at `HEAD` of `change`,
/// both from `main`: the commit unsigned and the commit signed.
fn signed_beside(bench: &Bench) -> (String, String) {
    bench.git(&["checkout", "-q", "-b", "signed", "main"]);
    let signed = bench.approve(ADDED_HASH, Some("ada"));
    bench.git(&["checkout", "-q", "change"]);
    let unsigned = bench.approve(ADDED_HASH, None);
    (unsigned, signed)
}

#[test]
fn test_WB_CMD_317_a_replace_ref_does_not_make_an_unsigned_approval_count() {
    let bench = Bench::new();
    let (unsigned, signed) = signed_beside(&bench);
    // Read through the replace ref, the unsigned commit would be the signed one.
    bench.git(&["replace", &unsigned, &signed]);
    assert!(bench.git(&["cat-file", "commit", &unsigned]).contains("gpgsig"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("is not signed"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_317_a_graft_does_not_make_an_unsigned_approval_count() {
    let bench = Bench::new();
    let (unsigned, signed) = signed_beside(&bench);
    // Read through the graft, the unsigned commit leaves APPROVED as its parent, the signed one, has it, and the
    // signed one would be the last that changed it.
    bench.put(".git/info/grafts", &format!("{} {}\n", unsigned, signed));
    assert_eq!(
        bench.git(&["log", "-1", "--format=%H", "HEAD", "--", APPROVED]).trim(),
        signed
    );
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("is not signed"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_317_a_shallow_repository_is_refused_as_its_boundary_is_a_graft() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, None);
    // On the unsigned approval, Ada signs a commit that changes src/brake.c alone.
    bench.put("src/brake.c", "int brake(void) { return 2; }\n");
    bench.git(&["add", "--", "src/brake.c"]);
    bench.commit(Some("ada"), "The brake");
    let signed = bench.git(&["rev-parse", "HEAD"]).trim().to_string();
    // A shallow boundary at Ada's commit: git reads it as a commit with no parent, so as the one that put APPROVED there.
    bench.put(".git/shallow", &format!("{}\n", signed));
    assert_eq!(
        bench.git(&["log", "-1", "--format=%H", "HEAD", "--", APPROVED]).trim(),
        signed
    );
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("shallow"), "{}", said(&run));
    assert!(out_of(&run).contains("not approved: "), "{}", said(&run));
    assert!(!out_of(&run).contains("signed by ada@example.org"), "{}", said(&run));
}

// ---- WB-CMD-318: an export that cannot be read, through the program ----

#[test]
fn test_WB_CMD_318_an_export_that_cannot_be_read_ends_with_2_and_names_the_file() {
    let bench = Bench::new();
    let scratch = folder_named("exports");
    let whole = fixture("whole.json");
    let whole = whole.to_str().unwrap();
    let missing = scratch.path.join("missing.json");
    let not_json = scratch.path.join("not-json.json");
    fs::write(&not_json, "{\"projectId\":").unwrap();
    let other = scratch.path.join("other.json");
    fs::write(&other, r#"{"projectId":"vscode","elements":{},"relations":{}}"#).unwrap();
    // One byte more than 16 MiB, of spaces before a model that would be read.
    let large = scratch.path.join("large.json");
    let mut body = vec![b' '; 16 * 1024 * 1024 + 1 - 54];
    body.extend_from_slice(br#"{"projectId":"watchbill","elements":{},"relations":{}}"#);
    assert_eq!(body.len(), 16 * 1024 * 1024 + 1);
    fs::write(&large, body).unwrap();
    for (file, why) in [
        (&missing, ""),
        (&not_json, ""),
        (&other, "watchbill"),
        (&large, "16 MiB"),
    ] {
        let file = file.to_str().unwrap();
        for args in [[file, whole], [whole, file]] {
            let run = bench.program(&args);
            assert_eq!(code(&run), Some(2), "{:?}: {}", args, said(&run));
            assert!(err_of(&run).contains(file), "{:?}: {}", args, said(&run));
            assert!(err_of(&run).contains(why), "{:?}: {}", args, said(&run));
        }
    }
}

// ---- WB-CMD-319: the words of the program ----

#[test]
fn test_WB_CMD_319_the_program_takes_two_files_and_no_flag() {
    let bench = Bench::new();
    let whole = fixture("whole.json");
    let whole = whole.to_str().unwrap();
    for args in [
        vec![],
        vec![whole],
        vec![whole, whole, whole],
        vec![whole, whole, "-v"],
        vec!["-q", whole, whole],
        vec!["--", whole, whole],
        vec!["--architecture", whole, whole],
        vec![whole, whole, "--architecture"],
    ] {
        let run = bench.program(&args);
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, said(&run));
        assert!(err_of(&run).starts_with("architecture: "), "{:?}: {}", args, said(&run));
        assert!(
            err_of(&run).ends_with(&format!("\n\n{}", USAGE)),
            "{:?}: {}",
            args,
            said(&run)
        );
        assert!(!err_of(&run).contains("wb check"), "{:?}: {}", args, said(&run));
        assert_eq!(out_of(&run), "", "{:?}", args);
    }
}

#[test]
fn test_WB_CMD_319_outside_a_git_repository_it_ends_with_2() {
    let bench = Bench::new();
    let outside = folder_named("outside");
    let whole = fixture("whole.json");
    let added = fixture("component-added.json");
    let run = bench.run(
        env!("CARGO_BIN_EXE_architecture"),
        &[whole.to_str().unwrap(), added.to_str().unwrap()],
        &outside.path,
    );
    assert_eq!(code(&run), Some(2), "{}", said(&run));
    assert!(err_of(&run).starts_with("architecture: "), "{}", said(&run));
    assert!(err_of(&run).contains("git repository"), "{}", said(&run));
}

// ---- WB-CMD-319: it writes nothing ----

#[test]
fn test_WB_CMD_319_it_writes_nothing_whether_it_holds_or_not() {
    let bench = Bench::new();
    let before = bench.snapshot();
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert_eq!(bench.snapshot(), before);
    bench.approve(ADDED_HASH, Some("ada"));
    let before = bench.snapshot();
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert_eq!(bench.snapshot(), before);
    let run = bench.check("whole.json", "whole.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert_eq!(bench.snapshot(), before);
}
