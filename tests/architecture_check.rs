//! `wb check --architecture <base> <head>` (#579): the difference between two models of the architecture, from the
//! exports of LikeC4 as JSON, and the approval of the head's model, a commit of `docs/architecture/APPROVED` signed by
//! a key of `.watchbill/signers` with the role `architecture`.
//!
//! The exports are recorded in `tests/fixtures/architecture/`, made by LikeC4 1.61.1 (`npx likec4@1 export json
//! --skip-layout -o <file> <workspace>`): `single.json` of `docs/architecture/` of 3eeb0ca alone (one model), and
//! `whole.json` of the three repositories side by side as #607 has them (a list, one model for each project). The other
//! four are exports of copies of that workspace with one edit each: a component added under `wb`, the relationship
//! `wb.cli -> wb.work` taken away, the operation `issue_labels` added to the contract `adapterInterface`, and a text
//! changed (the description and title of `wb.cli`, the description of `jsonForms`, the title of `wb.cli -> wb.work`, and
//! `captain -> wb` moved to another file). No test runs LikeC4, and none asks anything of the network.
//!
//! The tests that run `wb` do so in a repository made for the test, with keys made by the test with `ssh-keygen` in a
//! home of its own: `HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` point there, and no ssh agent is handed on.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use watchbill::architecture::{difference, model_of, Difference, Model};
use watchbill::manifest::hash_bytes;

/// The hash of the model of `watchbill` in `whole.json`, and in `description-changed.json`.
const WHOLE_HASH: &str = "7ec850f3722b2c4c2be77266084542543791647b97e3532e010117945848f20f";
/// The hash of the model of `watchbill` in `component-added.json`.
const ADDED_HASH: &str = "ab68e3ccf7427d130be762328e5b3446e0b6c26af22f08a1ec5ffd78b72348a3";
/// The hash of the model of `watchbill` in `single.json`.
const SINGLE_HASH: &str = "a8660ac5add29414854816ee97ac941082ed17d342924eeb40a81a995d364d84";

const APPROVED: &str = "docs/architecture/APPROVED";
const SIGNERS: &str = ".watchbill/signers";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/architecture")
        .join(name)
}

fn export(name: &str) -> String {
    fs::read_to_string(fixture(name)).unwrap()
}

fn model(name: &str) -> Model {
    model_of(&export(name), "watchbill").unwrap_or_else(|why| panic!("{}: {}", name, why))
}

fn between(base: &str, head: &str) -> Difference {
    difference(&model(base), &model(head))
}

fn strings(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

// ---- WB-CMD-136: the model of the project watchbill, from one model or a list ----

#[test]
fn test_WB_CMD_136_the_model_of_watchbill_is_read_from_one_model_and_from_a_list_of_models() {
    let single = model("single.json");
    let whole = model("whole.json");
    assert!(single.canonical().contains("element \"wb.cli\" \"component\"\n"));
    assert!(whole.canonical().contains("element \"wb.cli\" \"component\"\n"));
    // The other projects of the list are not taken: their elements are not in the model of watchbill.
    assert!(!whole.canonical().contains("\"extension.runner\" \"component\""));
    assert!(!whole.canonical().contains("element \"conform\""));
}

#[test]
fn test_WB_CMD_136_an_export_with_no_model_of_watchbill_or_two_is_refused() {
    let other = r#"{"projectId":"vscode","elements":{},"relations":{}}"#;
    let why = model_of(other, "watchbill").unwrap_err();
    assert!(why.contains("watchbill"), "{}", why);
    let none = r#"[{"projectId":"vscode","elements":{},"relations":{}}]"#;
    assert!(model_of(none, "watchbill").is_err());
    let twice = r#"[{"projectId":"watchbill","elements":{},"relations":{}},{"projectId":"watchbill","elements":{},"relations":{}}]"#;
    let why = model_of(twice, "watchbill").unwrap_err();
    assert!(why.contains("watchbill"), "{}", why);
}

#[test]
fn test_WB_CMD_136_an_element_with_no_kind_or_a_relationship_with_no_end_is_refused() {
    let no_kind = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","title":"A"}},"relations":{}}"#;
    assert!(model_of(no_kind, "watchbill").is_err());
    let no_end = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A"}},
        "relations":{"r":{"id":"r","source":{"model":"a"},"title":""}}}"#;
    assert!(model_of(no_end, "watchbill").is_err());
}

// ---- WB-CMD-137: what counts ----

#[test]
fn test_WB_CMD_137_the_same_export_makes_no_difference() {
    assert!(between("whole.json", "whole.json").is_empty());
    assert!(between("single.json", "single.json").is_empty());
}

#[test]
fn test_WB_CMD_137_a_component_added_is_the_one_change() {
    let found = between("whole.json", "component-added.json");
    assert_eq!(found.changes, strings(&["+ element \"wb.architecture\" \"component\""]));
    assert!(found.contracts.is_empty(), "{:?}", found.contracts);
}

#[test]
fn test_WB_CMD_137_a_relationship_taken_away_is_the_one_change() {
    let found = between("whole.json", "relationship-taken-away.json");
    assert_eq!(
        found.changes,
        strings(&["- relation \"watchbill\" \"wb.cli\" \"watchbill\" \"wb.work\" \"\""])
    );
    assert!(found.contracts.is_empty(), "{:?}", found.contracts);
    // The other way, it is added.
    let back = between("relationship-taken-away.json", "whole.json");
    assert_eq!(
        back.changes,
        strings(&["+ relation \"watchbill\" \"wb.cli\" \"watchbill\" \"wb.work\" \"\""])
    );
}

#[test]
fn test_WB_CMD_137_a_relationship_with_an_end_in_another_project_counts_with_that_project() {
    // #607 draws three relationships from the other projects to the contracts; the files it moves make no difference.
    let found = between("single.json", "whole.json");
    assert_eq!(
        found.changes,
        strings(&[
            "+ relation \"adapters\" \"adaptersPackage.adapters\" \"watchbill\" \"adapterInterface\" \"\"",
            "+ relation \"adapters\" \"conform\" \"watchbill\" \"adapterInterface\" \"\"",
            "+ relation \"vscode\" \"extension.runner\" \"watchbill\" \"jsonForms\" \"\"",
        ])
    );
    assert!(found.contracts.is_empty(), "{:?}", found.contracts);
}

#[test]
fn test_WB_CMD_137_a_kind_changed_and_a_relationship_there_twice_count_and_the_lines_are_in_order() {
    let base = r#"{"projectId":"watchbill","elements":{
        "a":{"id":"a","kind":"component","title":"A"},"b":{"id":"b","kind":"component","title":"B"}},
      "relations":{
        "r1":{"id":"r1","source":{"model":"a"},"target":{"model":"b"},"title":"uses"},
        "r2":{"id":"r2","source":{"model":"a"},"target":{"model":"b"},"title":"reads"},
        "r3":{"id":"r3","source":{"model":"b"},"target":{"model":"a"},"title":"calls","kind":"async"}}}"#;
    let head = r#"{"projectId":"watchbill","elements":{
        "a":{"id":"a","kind":"container","title":"A"},"b":{"id":"b","kind":"component","title":"B"}},
      "relations":{
        "r1":{"id":"r1","source":{"model":"a"},"target":{"model":"b"},"title":"uses"},
        "r3":{"id":"r3","source":{"model":"b"},"target":{"model":"a"},"title":"calls","kind":"sync"}}}"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert_eq!(
        found.changes,
        strings(&[
            "- element \"a\" \"component\"",
            "+ element \"a\" \"container\"",
            "- relation \"watchbill\" \"a\" \"watchbill\" \"b\" \"\"",
            "- relation \"watchbill\" \"b\" \"watchbill\" \"a\" \"async\"",
            "+ relation \"watchbill\" \"b\" \"watchbill\" \"a\" \"sync\"",
        ])
    );
}

// ---- WB-CMD-138: what does not count ----

#[test]
fn test_WB_CMD_138_a_description_a_title_and_a_move_to_another_file_make_no_difference() {
    // The bytes of the two exports differ: the texts, the ids of the relationships, the order and the files.
    assert_ne!(export("whole.json"), export("description-changed.json"));
    let found = between("whole.json", "description-changed.json");
    assert!(found.is_empty(), "{:?}", found);
}

#[test]
fn test_WB_CMD_138_a_change_in_another_project_alone_makes_no_difference() {
    let base = r#"[{"projectId":"vscode","elements":{"x":{"id":"x","kind":"component","title":"X"}},"relations":{}},
        {"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A"}},"relations":{}}]"#;
    let head = r#"[{"projectId":"vscode","elements":{"x":{"id":"x","kind":"container","title":"X"},
        "y":{"id":"y","kind":"component","title":"Y"}},"relations":{"r":{"id":"r","source":{"model":"x"},"target":{"model":"y"}}}},
        {"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A"}},"relations":{}}]"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert!(found.is_empty(), "{:?}", found);
}

#[test]
fn test_WB_CMD_138_the_metadata_technology_and_tags_of_an_element_that_is_no_contract_make_no_difference() {
    let base = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A",
        "technology":"Rust","metadata":{"paths":["src/a.rs"]}}},"relations":{}}"#;
    let head = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"The A",
        "technology":"C","tags":["new"],"metadata":{"paths":["src/a.rs","src/b.rs"]}}},"relations":{}}"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert!(found.is_empty(), "{:?}", found);
}

// ---- WB-CMD-139: a contract changed, said apart ----

#[test]
fn test_WB_CMD_139_a_contract_changed_is_said_apart_from_the_other_changes() {
    let found = between("whole.json", "contract-changed.json");
    assert!(found.changes.is_empty(), "{:?}", found.changes);
    assert_eq!(
        found.contracts,
        strings(&["+ contract \"adapterInterface\" \"metadata\" \"operations\" \"issue_labels\""])
    );
}

#[test]
fn test_WB_CMD_139_a_contract_added_and_its_title_or_technology_changed_are_changes_of_a_contract() {
    let base = r#"{"projectId":"watchbill","elements":{
        "c":{"id":"c","kind":"contract","title":"C 1.0","technology":"docs/c.md","description":{"txt":"one"}}},
      "relations":{}}"#;
    let head = r#"{"projectId":"watchbill","elements":{
        "c":{"id":"c","kind":"contract","title":"C 2.0","technology":"docs/c2.md","description":{"txt":"two"}},
        "d":{"id":"d","kind":"contract","title":"D"}},
      "relations":{}}"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert!(found.changes.is_empty(), "{:?}", found.changes);
    assert_eq!(
        found.contracts,
        strings(&[
            "- contract \"c\" \"technology\" \"docs/c.md\"",
            "+ contract \"c\" \"technology\" \"docs/c2.md\"",
            "- contract \"c\" \"title\" \"C 1.0\"",
            "+ contract \"c\" \"title\" \"C 2.0\"",
            "+ contract \"d\" \"title\" \"D\"",
            "+ element \"d\" \"contract\"",
        ])
    );
}

// ---- WB-CMD-140: the canonical form and its hash ----

#[test]
fn test_WB_CMD_140_the_canonical_form_is_one_line_for_each_thing_that_counts_its_fields_JSON_strings_sorted() {
    let export = r#"[{"projectId":"other","elements":{"x":{"id":"x","kind":"component","title":"X"}},"relations":{}},
      {"projectId":"watchbill","elements":{
        "a":{"id":"a","kind":"component","title":"A","description":{"txt":"text"},"technology":"Rust","metadata":{"paths":["src/a.rs"]}},
        "b":{"id":"b","kind":"contract","title":"B 1.0","technology":"docs/b.md","description":{"txt":"b"},
             "metadata":{"forms":["status","log"],"one":"x"}}},
      "relations":{
        "r1":{"id":"r1","source":{"model":"a"},"target":{"model":"b"},"title":"calls","kind":"async"},
        "r2":{"id":"r2","source":{"project":"other","model":"x"},"target":{"model":"b"},"title":""}},
      "views":{}}]"#;
    let found = model_of(export, "watchbill").unwrap();
    assert_eq!(
        found.canonical(),
        "contract \"b\" \"metadata\" \"forms\" \"log\"\n\
         contract \"b\" \"metadata\" \"forms\" \"status\"\n\
         contract \"b\" \"metadata\" \"one\" \"x\"\n\
         contract \"b\" \"technology\" \"docs/b.md\"\n\
         contract \"b\" \"title\" \"B 1.0\"\n\
         element \"a\" \"component\"\n\
         element \"b\" \"contract\"\n\
         relation \"other\" \"x\" \"watchbill\" \"b\" \"\"\n\
         relation \"watchbill\" \"a\" \"watchbill\" \"b\" \"async\"\n"
    );
    assert_eq!(found.hash(), hash_bytes(found.canonical().as_bytes()));
}

#[test]
fn test_WB_CMD_140_a_text_with_a_quote_or_a_line_feed_stays_in_its_one_line() {
    let export = r#"{"projectId":"watchbill","elements":{
        "c":{"id":"c","kind":"contract","title":"C \"1\"\nelement \"z\" \"component\""}},"relations":{}}"#;
    let found = model_of(export, "watchbill").unwrap();
    assert_eq!(
        found.canonical(),
        "contract \"c\" \"title\" \"C \\\"1\\\"\\nelement \\\"z\\\" \\\"component\\\"\"\n\
         element \"c\" \"contract\"\n"
    );
}

#[test]
fn test_WB_CMD_140_the_hash_of_the_recorded_models_and_two_exports_that_make_no_difference_give_one_hash() {
    assert_eq!(model("whole.json").hash(), WHOLE_HASH);
    assert_eq!(model("description-changed.json").hash(), WHOLE_HASH);
    assert_eq!(model("component-added.json").hash(), ADDED_HASH);
    assert_eq!(model("single.json").hash(), SINGLE_HASH);
    assert_ne!(model("contract-changed.json").hash(), WHOLE_HASH);
    assert_ne!(model("relationship-taken-away.json").hash(), WHOLE_HASH);
}

// ---- WB-CMD-145: the reader of JSON, strict and bounded ----

#[test]
fn test_WB_CMD_145_text_that_is_not_strict_JSON_is_refused() {
    let good = r#"{"projectId":"watchbill","elements":{},"relations":{}}"#;
    assert!(model_of(good, "watchbill").is_ok());
    for bad in [
        "",
        "{",
        r#"{"projectId":"watchbill","elements":{},"relations":{}} x"#,
        r#"{"projectId":"watchbill","elements":{},"relations":{},}"#,
        r#"{"projectId":"watchbill","projectId":"other","elements":{},"relations":{}}"#,
        "{\"projectId\":\"watchbill\",\"elements\":{},\"relations\":{},\"t\":\"a\u{1}b\"}",
        r#"{"projectId":"watchbill","elements":{},"relations":{},"t":"\x"}"#,
        r#"{"projectId":"watchbill","elements":{},"relations":{},"t":"\ud800"}"#,
        r#"{"projectId":"watchbill","elements":{},"relations":{},"n":01}"#,
        r#"{'projectId':'watchbill'}"#,
    ] {
        assert!(model_of(bad, "watchbill").is_err(), "taken: {:?}", bad);
    }
}

#[test]
fn test_WB_CMD_145_numbers_escapes_and_literals_where_they_do_not_count_are_read() {
    let export = r#"{"projectId":"watchbill","n":-1.5e3,"m":[0,15,true,false,null],"t":"café 😀 \/ \\",
        "elements":{"a":{"id":"a","kind":"component","title":"A","style":{"size":2}}},"relations":{}}"#;
    let found = model_of(export, "watchbill").unwrap();
    assert_eq!(found.canonical(), "element \"a\" \"component\"\n");
}

#[test]
fn test_WB_CMD_145_nesting_deeper_than_64_is_refused_and_64_is_read() {
    let deep = |depth: usize| {
        format!(
            "{{\"projectId\":\"watchbill\",\"elements\":{{}},\"relations\":{{}},\"v\":{}{}}}",
            "[".repeat(depth),
            "]".repeat(depth)
        )
    };
    // The object of the model is one level, so 63 arrays in it are 64.
    assert!(model_of(&deep(63), "watchbill").is_ok());
    assert!(model_of(&deep(64), "watchbill").is_err());
    assert!(model_of(&deep(100_000), "watchbill").is_err());
}

// ---- The bench of `wb check --architecture` ----

/// A repository of a test, with the home folder its git and `wb` run in, and the keys made there.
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

    /// `wb` as the program, in the repository.
    fn wb(&self, args: &[&str]) -> Output {
        self.run(env!("CARGO_BIN_EXE_wb"), args, &self.repo.path)
    }

    /// `wb check --architecture` with the recorded exports `base` and `head`.
    fn check(&self, base: &str, head: &str) -> Output {
        let base = fixture(base);
        let head = fixture(head);
        self.wb(&[
            "check",
            "--architecture",
            base.to_str().unwrap(),
            head.to_str().unwrap(),
        ])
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

// ---- WB-CMD-141: no difference ----

#[test]
fn test_WB_CMD_141_no_difference_ends_with_0_says_so_and_reads_no_APPROVED() {
    let bench = Bench::new();
    // An APPROVED that would not hold, were it read.
    bench.approve("not a hash", None);
    let run = bench.check("whole.json", "description-changed.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert!(out_of(&run).contains("no difference"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_141_no_difference_holds_with_no_APPROVED_at_all() {
    let bench = Bench::new();
    let run = bench.check("whole.json", "whole.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert!(out_of(&run).contains("no difference"), "{}", said(&run));
}

// ---- WB-CMD-142: a difference, approved ----

#[test]
fn test_WB_CMD_142_a_difference_approved_by_a_key_with_the_role_architecture_ends_with_0_and_is_printed() {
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
fn test_WB_CMD_142_a_later_commit_that_leaves_APPROVED_as_it_is_keeps_the_approval() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, Some("ada"));
    bench.put("src/brake.c", "int brake(void) { return 2; }\n");
    bench.git(&["add", "--", "src/brake.c"]);
    bench.commit(None, "A change of the code alone");
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(0), "{}", said(&run));
}

#[test]
fn test_WB_CMD_139_a_contract_changed_is_printed_under_its_own_heading() {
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

// ---- WB-CMD-143: a difference, not approved, and why ----

#[test]
fn test_WB_CMD_143_a_difference_with_no_APPROVED_ends_with_1_and_names_the_head_s_hash() {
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
fn test_WB_CMD_143_an_approval_that_is_not_signed_ends_with_1() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, None);
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("is not signed"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_143_an_approval_signed_by_a_key_without_the_role_architecture_ends_with_1() {
    let bench = Bench::new();
    bench.approve(ADDED_HASH, Some("bob"));
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    let out = out_of(&run);
    assert!(out.contains("bob@example.org"), "{}", said(&run));
    assert!(out.contains("without the role architecture"), "{}", said(&run));
}

#[test]
fn test_WB_CMD_143_an_approval_signed_by_a_key_not_in_the_list_ends_with_1() {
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
fn test_WB_CMD_143_an_approval_of_another_hash_ends_with_1_and_names_the_head_s_hash() {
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
fn test_WB_CMD_143_a_later_unsigned_commit_that_changes_APPROVED_voids_the_signed_one() {
    let bench = Bench::new();
    bench.approve(WHOLE_HASH, Some("ada"));
    bench.approve(ADDED_HASH, None);
    let run = bench.check("whole.json", "component-added.json");
    assert_eq!(code(&run), Some(1), "{}", said(&run));
    assert!(out_of(&run).contains("is not signed"), "{}", said(&run));
}

// ---- WB-CMD-144: whose keys, and which commit ----

#[test]
fn test_WB_CMD_144_a_key_the_head_s_own_signers_adds_does_not_count() {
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
fn test_WB_CMD_144_a_replace_ref_does_not_make_an_unsigned_approval_count() {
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
fn test_WB_CMD_144_a_graft_does_not_make_an_unsigned_approval_count() {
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
fn test_WB_CMD_144_a_shallow_repository_is_refused_as_its_boundary_is_a_graft() {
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

// ---- WB-CMD-145: an export that cannot be read, through the command ----

#[test]
fn test_WB_CMD_145_an_export_that_cannot_be_read_ends_with_2_and_names_the_file() {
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
        for args in [
            ["check", "--architecture", file, whole],
            ["check", "--architecture", whole, file],
        ] {
            let run = bench.wb(&args);
            assert_eq!(code(&run), Some(2), "{:?}: {}", args, said(&run));
            assert!(err_of(&run).contains(file), "{:?}: {}", args, said(&run));
            assert!(err_of(&run).contains(why), "{:?}: {}", args, said(&run));
        }
    }
}

// ---- WB-CMD-146: the words of the flag ----

#[test]
fn test_WB_CMD_146_architecture_takes_two_files_and_no_other_flag() {
    let bench = Bench::new();
    let whole = fixture("whole.json");
    let whole = whole.to_str().unwrap();
    for args in [
        vec!["check", "--architecture"],
        vec!["check", "--architecture", whole],
        vec!["check", "--architecture", whole, whole, whole],
        vec!["check", "--architecture", whole, whole, "-v"],
        vec!["check", "-q", "--architecture", whole, whole],
        vec!["check", "--architecture", whole, whole, "--architecture"],
        vec!["check", whole, whole],
    ] {
        let run = bench.wb(&args);
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, said(&run));
        assert!(
            !err_of(&run).contains("'--architecture' is not known"),
            "{:?}: {}",
            args,
            said(&run)
        );
        assert!(
            err_of(&run).ends_with(&usage_alone("check")),
            "{:?}: {}",
            args,
            said(&run)
        );
        assert_eq!(out_of(&run), "", "{:?}", args);
    }
}

#[test]
fn test_WB_CMD_146_outside_a_git_repository_it_ends_with_2() {
    let bench = Bench::new();
    let outside = folder_named("outside");
    let whole = fixture("whole.json");
    let added = fixture("component-added.json");
    let run = bench.run(
        env!("CARGO_BIN_EXE_wb"),
        &[
            "check",
            "--architecture",
            whole.to_str().unwrap(),
            added.to_str().unwrap(),
        ],
        &outside.path,
    );
    assert_eq!(code(&run), Some(2), "{}", said(&run));
    assert!(err_of(&run).contains("git repository"), "{}", said(&run));
}

// ---- WB-CMD-147: it writes nothing ----

#[test]
fn test_WB_CMD_147_it_writes_nothing_whether_it_holds_or_not() {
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

// ---- WB-CMD-148: the flag in the usage and in docs/words.md ----

#[test]
fn test_WB_CMD_148_the_usage_of_check_and_docs_words_md_name_the_flag() {
    assert!(
        usage_alone("check").contains("--architecture <base> <head>"),
        "{}",
        usage_alone("check")
    );
    let words = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/words.md")).unwrap();
    assert!(words.contains("`wb check --architecture`"), "docs/words.md");
}
