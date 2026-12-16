//! `wb start <role>`: the starter (#84). It checks what `wb prompt` checks, then the rule table, the class, the
//! runner's `start` and the terminal; it posts the stamp by `issue_comment` and starts the session by `start`.
//!
//! The commands it runs are stand-ins: small scripts the tests write, which put what they were given in a
//! folder of the test. Nothing reaches the network. The starter is run in the test process, through
//! `watchbill::start`, with the organisation's file of the test and the answer to whether standard input and
//! output are a terminal: the Fedora image the package is built in has no `script` to give `wb` a terminal.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use watchbill::USAGE;

/// A repository made for a test, the folder of its stand-ins, and the organisation's file, in a folder of its
/// own: a session in a view (#126) has the folder of the stand-ins bound, and never the organisation's.
struct Bench {
    repo: Folder,
    log: Folder,
    org: PathBuf,
    _org_folder: Folder,
}

impl Bench {
    fn root(&self) -> String {
        fs::canonicalize(&self.repo.path).unwrap().to_str().unwrap().to_string()
    }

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

    fn posted(&self, kind: &str, name: &str) -> Option<String> {
        fs::read_to_string(self.at(&format!("posted-{}-{}", kind, name))).ok()
    }

    /// The comments on an issue or a change, as `issue_comments` or `change_comments` prints them.
    fn comments(&self, kind: &str, name: &str, lines: &[&str]) {
        let text: String = lines.iter().map(|line| format!("{}\n", line)).collect();
        fs::write(self.at(&format!("comments-{}-{}", kind, name)), text).unwrap();
        // Since #236 the stamps and the markers are commits on the plan's ref, and `wb` reads no `[stamp]` comment. The
        // rounds they stand for ended: the last stamp has its end, as a round leaves it (#718).
        if kind == "issue" {
            stamps_from_lines(&self.repo.path, name, lines, &[]);
            end_of_last_stamp(&self.repo.path, name);
        }
    }

    /// The open changes of a branch, as `change_of_branch` prints them.
    fn changes(&self, branch: &str, numbers: &[&str]) {
        let text: String = numbers.iter().map(|line| format!("{}\n", line)).collect();
        fs::write(self.at(&format!("changes-{}", branch)), text).unwrap();
    }

    /// The status a stand-in ends with: `post`, `comments` or `start`.
    fn ends_with(&self, which: &str, status: i32) {
        fs::write(self.at(&format!("{}.status", which)), format!("{}\n", status)).unwrap();
    }

    fn started(&self) -> bool {
        self.calls().iter().any(|call| call == "start")
    }

    fn any_posted(&self) -> bool {
        self.calls().iter().any(|call| call.starts_with("post "))
    }

    fn start(&self, terminal: bool, args: &[&str]) -> Output {
        start_with(&self.repo.path, &self.org, terminal, args)
    }

    fn prompt(&self, args: &[&str]) -> Output {
        prompt_with(&self.repo.path, &self.org, args)
    }

    /// Replaces a line of `watchbill.yml` that starts with `key:`, or takes it out when `line` is empty.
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
        commit_config_keeping_refs(&self.repo.path);
    }

    fn organisation(&self, text: &str) {
        fs::write(&self.org, text).unwrap();
    }
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The organisation's file of the bench: `stand-in` has `start` and is cleared for the planner; `idle`
/// has no `start`. `{default}` is the line of `default`, or nothing.
const ORG: &str = "levels: [public, internal, confidential]
{default}runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
    planner:
      up_to: public
      model: claude-opus-5-5
      effort: high
    start: ['{log}/start.sh', '--model={model}', '{effort}', '{prompt}']
    unattended: ['{log}/start.sh', '--model={model}', '{effort}', '{prompt}']
    binds: [{writable: '{log}'}]
    reach: []
  idle:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
";

fn org(log: &Path, default: Option<&str>) -> String {
    let line = default.map(|name| format!("default: {}\n", name)).unwrap_or_default();
    ORG.replace("{log}", log.to_str().unwrap()).replace("{default}", &line)
}

/// A repository set up by `wb init --yes`, which writes `classed: []`, with every pattern a stand-in, the level `public`,
/// committed on `main`, with `origin/HEAD` naming `main`, the branch `feature-x`, and the branch `plan-54` checked out, where
/// the commits of its sessions come back (#296).
/// `origin` is an address no stand-in serves; git reaches it only through `ssh.sh`, which writes `network`.
/// The bench with a ref of the plan 54, which a start needs since #766.
fn bench() -> Bench {
    let bench = bench_with_no_plan();
    issue_ref(&bench.repo.path, "54");
    bench
}

fn bench_with_no_plan() -> Bench {
    let repo = repository(Some("ssh://example.invalid/brakes/controller.git"));
    // The stamp is pushed before the session (#236): to a bare repository of the test, never the network.
    push_beside(&repo.path);
    let log = folder_named("log");
    let at = |name: &str| log.path.join(name).to_str().unwrap().to_string();
    let l = log.path.to_str().unwrap();
    script(&log.path.join("post.sh"), &format!("echo \"post $1 $2\" >> {l}/calls\ncat > {l}/posted-$1-$2\nexit $(cat {l}/post.status 2>/dev/null || echo 0)\n"));
    script(
        &log.path.join("comments.sh"),
        &format!("echo \"comments $1 $2\" >> {l}/calls\npwd > {l}/comments.pwd\ncat {l}/comments-$1-$2 2>/dev/null\nexit $(cat {l}/comments.status 2>/dev/null || echo 0)\n"),
    );
    script(
        &log.path.join("changes.sh"),
        &format!("echo \"changes $1\" >> {l}/calls\ncat {l}/changes-$1 2>/dev/null\nexit 0\n"),
    );
    script(
        &log.path.join("start.sh"),
        &format!(
            "echo start >> {l}/calls\npwd > {l}/start.pwd\nprintf '%s' \"$1\" > {l}/start.model\nprintf '%s' \"$2\" > {l}/start.effort\nprintf '%s' \"$3\" > {l}/start.prompt\necho $# > {l}/start.count\nexit $(cat {l}/start.status 2>/dev/null || echo 0)\n"
        ),
    );
    script(&log.path.join("ssh.sh"), &format!("echo ssh >> {l}/network\nexit 1\n"));
    // The issue's text and its whole comments, which `wb start planner` brings into the view (#295).
    script(
        &log.path.join("address.sh"),
        &format!("echo \"address $1\" >> {l}/calls\necho \"The text of issue $1.\"\nexit 0\n"),
    );
    script(
        &log.path.join("bodies.sh"),
        &format!("echo \"bodies $1\" >> {l}/calls\nexit 0\n"),
    );
    script(
        &log.path.join("ctext.sh"),
        &format!("echo \"ctext $1\" >> {l}/calls\necho \"The description of change $1.\"\nexit 0\n"),
    );
    script(
        &log.path.join("cbodies.sh"),
        &format!("echo \"cbodies $1\" >> {l}/calls\nexit 0\n"),
    );
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    git(&repo.path, &["config", "core.sshCommand", &at("ssh.sh")]);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml = read(&config(&repo.path));
    for line in [
        format!("issue_comment: '{} issue {{issue}}'", at("post.sh")),
        format!("issue_comments: '{} issue {{issue}}'", at("comments.sh")),
        format!("change_comment: '{} change {{change}}'", at("post.sh")),
        format!("change_comments: '{} change {{change}}'", at("comments.sh")),
        format!("change_of_branch: '{} {{branch}}'", at("changes.sh")),
        format!("issue_address: '{} {{issue}}'", at("address.sh")),
        format!("issue_comment_bodies: '{} {{issue}}'", at("bodies.sh")),
        format!("issue_text: '{} {{issue}}'", at("address.sh")),
        // The change's description and its whole comments, which `wb start` brings in for the review and the fix (#153).
        format!("change_text: '{} {{change}}'", at("ctext.sh")),
        format!("change_comment_bodies: '{} {{change}}'", at("cbodies.sh")),
        "change_address: 'server {change}'".to_string(),
        "confidentiality: public".to_string(),
    ] {
        yml.push_str(&format!("{}\n", line));
    }
    fs::write(config(&repo.path), yml).unwrap();
    git(&repo.path, &["add", "--", ".gitignore", ".watchbill"]);
    git(&repo.path, &["commit", "-q", "-m", "Watchbill"]);
    git(&repo.path, &["branch", "-M", "main"]);
    git(&repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo.path,
        &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"],
    );
    // Nothing that needs a signature counts without `.watchbill/signers` on the default branch (#323).
    signing(&repo.path);
    git(&repo.path, &["branch", "plan-54"]);
    git(&repo.path, &["branch", "feature-x"]);
    git(&repo.path, &["checkout", "-q", "plan-54"]);
    let org_folder = folder_named("org");
    let path = org_folder.path.join("organisation.yml");
    fs::write(&path, org(&log.path, Some("stand-in"))).unwrap();
    Bench {
        repo,
        log,
        org: path,
        _org_folder: org_folder,
    }
}

/// The model and effort of the model table for a role.
fn table(role: &str) -> (String, String) {
    let rules = watchbill::rules::load_revision().unwrap();
    let model = &rules.models[role];
    (model.model.clone(), model.effort.clone())
}

/// A stamp without its line `time:`, which differs from one call to the next.
fn timeless(stamp: &str) -> String {
    stamp
        .lines()
        .filter(|line| !line.starts_with("time:"))
        .map(|line| format!("{}\n", line))
        .collect()
}

fn ok(run: &Output) {
    assert_eq!(code(run), Some(0), "{}", text(&run.stderr));
}

/// A start of an issue with an accepted file, which runs in a view (#126): it ends with 0, in bubblewrap where it
/// can make a sandbox, and elsewhere by the stand-in of `start_in` (#202).
fn ok_in_view(run: &Output) {
    ok(run);
}

/// Refused with `status`, with each of `named` on standard error, and nothing posted or started.
fn refused(bench: &Bench, run: &Output, status: i32, named: &[&str]) {
    assert_eq!(code(run), Some(status), "{}", text(&run.stderr));
    let err = text(&run.stderr);
    for name in named {
        assert!(err.contains(name), "{} not in: {}", name, err);
    }
    assert!(!bench.any_posted(), "posted: {:?}", bench.calls());
    assert!(!bench.started(), "started: {:?}", bench.calls());
}

/// A plan's file with the given `changes` on the plan's ref, accepted there (#404).
fn issue_file(bench: &Bench, issue: &str, changes: &str) {
    let file = BARE_ISSUE
        .replace("{issue}", issue)
        .replace("changes: []", &format!("changes: {}", changes));
    file_on_ref(&bench.repo.path, issue, &file);
    let run = wb(&bench.repo.path, &["accept", "--no-commit", "--", issue], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
}

// ---- WB-BUILD-1: what `wb prompt` refuses, `wb start <role>` refuses with the same message and status ----

fn same_as_prompt(bench: &Bench, role: &str, words: &[&str]) {
    let mut started = vec!["start", role];
    started.extend(words);
    let mut prompted = vec![role];
    prompted.extend(words);
    let by_prompt = bench.prompt(&prompted);
    let by_start = bench.start(true, &started);
    assert_ne!(code(&by_prompt), Some(0), "{:?}: wb prompt did not refuse", words);
    assert_eq!(
        code(&by_start),
        code(&by_prompt),
        "{:?}: {}",
        words,
        text(&by_start.stderr)
    );
    assert_eq!(text(&by_start.stdout), "");
    let said = text(&by_prompt.stderr)
        .replace("wb prompt:", &format!("wb start {}:", role))
        .replace(&usage_alone("prompt"), &usage_alone("start"));
    // The line that names the folder of the start's lines is the one WB-MON-2 asks for, in addition (#124); after a
    // refusal, it says where the lines of the refused start are (#299, WB-BUILD-201).
    let folder = format!("wb start {}: will write the lines of this start in ", role);
    let refused = format!("wb start {}: the lines of this refused start are in ", role);
    let by_start: String = text(&by_start.stderr)
        .lines()
        .filter(|line| !line.starts_with(&folder) && !line.starts_with(&refused))
        .map(|line| format!("{}\n", line))
        .collect();
    assert_eq!(by_start, said, "{:?}", words);
    assert!(
        !bench.any_posted() && !bench.started(),
        "{:?}: {:?}",
        words,
        bench.calls()
    );
}

#[test]
fn test_WB_BUILD_1_a_check_that_does_not_hold_is_refused_as_wb_prompt_refuses_it() {
    let bench = bench();
    let role = bench.repo.path.join(".watchbill/revision/roles/coder.md");
    let mut changed = read(&role);
    changed.push_str("\nAnother line.\n");
    fs::write(&role, changed).unwrap();
    same_as_prompt(&bench, "coder", &["54"]);
}

#[test]
fn test_WB_BUILD_1_an_issue_s_file_that_is_not_accepted_is_refused_as_wb_prompt_refuses_it() {
    let bench = bench();
    file_on_ref(&bench.repo.path, "54", &BARE_ISSUE.replace("{issue}", "54"));
    same_as_prompt(&bench, "coder", &["54"]);
}

#[test]
fn test_WB_BUILD_1_a_planner_runner_that_is_not_cleared_is_refused_as_wb_prompt_refuses_it() {
    let bench = bench();
    same_as_prompt(&bench, "planner", &["54", "--runner", "idle"]);
}

#[test]
fn test_WB_BUILD_1_words_used_wrongly_are_refused_as_wb_prompt_refuses_them() {
    let bench = bench();
    same_as_prompt(&bench, "coder", &["54", "--plan", "54"]);
    same_as_prompt(&bench, "reviewer", &["54", "--nonsense"]);
    same_as_prompt(&bench, "tester", &[]);
    same_as_prompt(&bench, "coder", &["54", "--stamp", "--parts"]);
}

// ---- WB-BUILD-2: the rule table: a fix follows a review ----

#[test]
fn test_WB_BUILD_2_a_fix_with_no_review_stamp_is_refused_and_names_the_rule_also_with_a_round_given() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    for words in [&["start", "fixer", "54"][..], &["start", "fixer", "54", "--round", "1"]] {
        let run = bench.start(true, words);
        refused(
            &bench,
            &run,
            1,
            &["the fixer follows the reviewer", "no reviewer stamp"],
        );
    }
}

#[test]
fn test_WB_BUILD_2_the_rule_of_a_fix_of_an_issue_is_checked_from_its_jobs_ref_with_no_issue_comments() {
    // Since #236 the review's stamps are commits on the plan's ref: the rule that a fix follows a review is checked from
    // them, and `issue_comments` is not needed for it.
    let bench = bench();
    bench.set("issue_comments", "");
    stamps_on_ref(&bench.repo.path, "54", &["[stamp] reviewer round 1"]);
    end_of_last_stamp(&bench.repo.path, "54");
    let run = bench.start(true, &["start", "fixer", "54", "--round", "1", "--change", "174"]);
    ok(&run);
    assert!(bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_2_the_number_of_review_rounds_is_no_rule_for_a_person() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    // The rule table's greatest number of rounds is 2: a person who starts a third has decided to.
    let rounds = watchbill::rules::load_revision().unwrap().review_rounds;
    let lines: Vec<String> = (1..=rounds).map(|n| format!("[stamp] reviewer round {}", n)).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    bench.comments("issue", "54", &lines);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    assert!(bench.started());
}

// ---- WB-BUILD-3: classed code in `changes` is refused ----

#[test]
fn test_WB_BUILD_3_an_issue_whose_changes_hold_classed_code_is_refused_naming_65() {
    let bench = bench();
    issue_file(&bench, "54", "[src/brake/pedal.c]");
    bench.set("classed", "classed: [src/brake]");
    let run = bench.start(true, &["start", "coder", "54"]);
    refused(&bench, &run, 1, &["#65", "src/brake/pedal.c"]);
}

// ---- WB-BUILD-4: the order of the checks, and nothing posted or started on a fault ----

#[test]
fn test_WB_BUILD_4_the_checks_are_made_in_order_and_the_first_fault_ends_it() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.set("classed", "classed: [src]");
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    // The rule, then the class, then the runner's `start`, then the terminal.
    let words = ["start", "fixer", "54", "--runner", "idle"];
    refused(
        &bench,
        &bench.start(false, &words),
        1,
        &["the fixer follows the reviewer"],
    );
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    refused(&bench, &bench.start(false, &words), 1, &["#65", "classed"]);
    bench.set("classed", "classed: []");
    refused(&bench, &bench.start(false, &words), 1, &["idle", "--prompt"]);
    refused(
        &bench,
        &bench.start(false, &["start", "fixer", "54"]),
        1,
        &["terminal", "#65"],
    );
    ok(&bench.start(true, &["start", "fixer", "54"]));
    assert!(bench.started());
}

#[test]
fn test_WB_BUILD_4_a_check_of_wb_prompt_comes_before_the_rule_table() {
    let bench = bench();
    file_on_ref(&bench.repo.path, "54", &BARE_ISSUE.replace("{issue}", "54"));
    // No review stamp either: the plan's file is named, not the rule.
    let run = bench.start(true, &["start", "fixer", "54", "--round", "1", "--change", "174"]);
    refused(&bench, &run, 1, &["not accepted"]);
    assert!(
        !text(&run.stderr).contains("the fixer follows the reviewer"),
        "{}",
        text(&run.stderr)
    );
}

// ---- WB-BUILD-5: the stamp is said and posted by `issue_comment`, with its first line ----

#[test]
fn test_WB_BUILD_5_the_stamp_is_posted_on_the_issue_with_its_first_line_and_the_lines_of_wb_prompt_stamp() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments(
        "issue",
        "54",
        &[
            "[reviewer] 1. A finding",
            "[stamp] reviewer round 1",
            "[stamp] coder round 1",
            "hello",
        ],
    );
    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    let posted = bench.posted("issue", "54").expect("nothing was posted on issue 54");
    let (first, rest) = posted.split_once('\n').unwrap();
    assert_eq!(first, "[stamp] reviewer round 2");
    let stamp = bench.prompt(&[
        "reviewer", "54", "--change", "174", "--round", "2", "--runner", "stand-in", "--stamp",
    ]);
    ok(&stamp);
    // The stamp of a start adds the line `reach:` (#195): `wb prompt --stamp` starts no session.
    assert!(rest.contains("\nreach: none\n"), "{}", rest);
    // The copy ends with the line that names the stamp's commit (#240), which `wb prompt --stamp` has no commit for.
    assert!(
        rest.lines().last().is_some_and(|line| line.starts_with("commit: ")),
        "{}",
        rest
    );
    let rest: String = rest
        .lines()
        .filter(|line| !line.starts_with("reach: ") && !line.starts_with("commit: "))
        .map(|line| format!("{}\n", line))
        .collect();
    assert_eq!(timeless(&rest), timeless(&text(&stamp.stdout)));
    // Posted once, then started once.
    let calls = bench.calls();
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.starts_with("post "))
            .collect::<Vec<_>>(),
        ["post issue 54"]
    );
    let posted_at = calls.iter().position(|call| call == "post issue 54").unwrap();
    assert_eq!(
        calls.iter().position(|call| call == "start"),
        Some(posted_at + 1),
        "{:?}",
        calls
    );
}

#[test]
fn test_WB_BUILD_5_what_will_be_posted_is_said_on_standard_error() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let run = bench.start(true, &["start", "reviewer", "54", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    let posted = bench.posted("issue", "54").unwrap();
    assert!(err.contains("will post"), "{}", err);
    assert!(err.contains(&posted), "{}", err);
}

#[test]
fn test_WB_BUILD_5_a_posting_that_fails_starts_nothing_and_ends_with_1() {
    let bench = bench();
    bench.ends_with("post", 1);
    let run = bench.start(true, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("issue_comment"), "{}", text(&run.stderr));
    assert!(bench.any_posted());
    assert!(!bench.started(), "{:?}", bench.calls());
}

// ---- WB-BUILD-6: the session is started by `start`, with the model, the effort and the prompt ----

#[test]
fn test_WB_BUILD_6_start_is_run_once_with_the_model_the_effort_and_the_prompt_in_the_root() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    let (model, effort) = table("reviewer");
    assert_eq!(read(&bench.at("start.model")), format!("--model={}", model));
    assert_eq!(read(&bench.at("start.effort")), effort);
    let prompt = bench.prompt(&["reviewer", "54", "--change", "174", "--round", "1"]);
    ok(&prompt);
    assert_eq!(read(&bench.at("start.prompt")), text(&prompt.stdout));
    // The prompt is one word, also with its line breaks.
    assert_eq!(read(&bench.at("start.count")).trim(), "3");
    assert_eq!(read(&bench.at("start.pwd")).trim(), bench.root());
    assert_eq!(bench.calls().iter().filter(|call| *call == "start").count(), 1);
}

#[test]
fn test_WB_BUILD_6_the_session_is_started_from_a_folder_inside_the_checkout_in_its_root() {
    let bench = bench();
    fs::create_dir_all(bench.repo.path.join("src/deep")).unwrap();
    let run = start_with(
        &bench.repo.path.join("src/deep"),
        &bench.org,
        true,
        &["start", "coder", "54"],
    );
    ok(&run);
    assert_eq!(read(&bench.at("start.pwd")).trim(), bench.root());
}

#[test]
fn test_WB_BUILD_6_the_planner_starts_with_the_model_and_effort_its_runner_is_cleared_with() {
    let bench = bench();
    ok(&bench.start(true, &["start", "planner", "54"]));
    assert_eq!(read(&bench.at("start.model")), "--model=claude-opus-5-5");
    assert_eq!(read(&bench.at("start.effort")), "high");
    assert!(bench
        .posted("issue", "54")
        .unwrap()
        .starts_with("[stamp] planner round 1\n"));
}

#[test]
fn test_WB_BUILD_6_the_status_of_the_session_is_0_for_0_and_1_otherwise() {
    let bench = bench();
    ok(&bench.start(true, &["start", "coder", "54"]));
    for status in [1, 3] {
        bench.ends_with("start", status);
        let run = bench.start(true, &["start", "coder", "54"]);
        assert_eq!(code(&run), Some(1), "{}: {}", status, text(&run.stderr));
    }
}

#[test]
fn test_WB_BUILD_6_a_start_that_cannot_be_run_ends_with_1_and_names_it() {
    let bench = bench();
    bench.organisation(&org(&bench.log.path, Some("stand-in")).replace("/start.sh", "/no-such-program"));
    let run = bench.start(true, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("no-such-program"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_BUILD_121_a_runner_s_program_that_is_not_there_is_refused_with_1_before_anything_is_posted() {
    let bench = bench();
    bench.organisation(&org(&bench.log.path, Some("stand-in")).replace("/start.sh", "/no-such-program"));
    for role in ["coder", "planner"] {
        let run = bench.start(true, &["start", role, "54"]);
        refused(&bench, &run, 1, &["no-such-program", "is not there"]);
        assert!(!text(&run.stderr).contains("bubblewrap"), "{}", text(&run.stderr));
    }
}

#[test]
fn test_WB_BUILD_122_a_runner_s_program_outside_what_the_sandbox_holds_is_refused_with_1_before_anything_is_posted() {
    let bench = bench();
    let elsewhere = folder_named("elsewhere");
    let program = elsewhere.path.join("runner.sh");
    script(&program, "exit 0\n");
    let start = format!("{}/start.sh", bench.log.path.to_str().unwrap());
    bench.organisation(&org(&bench.log.path, Some("stand-in")).replace(&start, program.to_str().unwrap()));
    for role in ["coder", "planner"] {
        let run = bench.start(true, &["start", role, "54"]);
        refused(
            &bench,
            &run,
            1,
            &[program.to_str().unwrap(), "outside what the sandbox holds"],
        );
    }
}

// ---- WB-BUILD-7: no terminal, and a runner without `start` ----

#[test]
fn test_WB_BUILD_7_with_no_terminal_it_is_refused_with_1_naming_65() {
    let bench = bench();
    let run = bench.start(false, &["start", "coder", "54"]);
    refused(&bench, &run, 1, &["terminal", "#65"]);
}

#[test]
fn test_WB_BUILD_7_a_runner_without_start_is_refused_with_1_naming_prompt() {
    let bench = bench();
    let run = bench.start(true, &["start", "coder", "54", "--runner", "idle"]);
    refused(&bench, &run, 1, &["idle", "start", "--prompt"]);
}

#[test]
fn test_WB_BUILD_7_a_runner_the_organisation_s_file_does_not_name_is_refused_with_1() {
    let bench = bench();
    let run = bench.start(true, &["start", "coder", "54", "--runner", "other"]);
    refused(&bench, &run, 1, &["other", "stand-in", "idle"]);
}

#[test]
fn test_WB_BUILD_7_the_program_refuses_without_a_terminal() {
    // Through the program, standard input and output are pipes: the organisation's file of this machine
    // decides how far it gets, and whatever it is, nothing is started and the status is not 0.
    let bench = bench();
    let run = wb(&bench.repo.path, &["start", "coder", "54", "--runner", "stand-in"], "");
    assert_ne!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!bench.started(), "{:?}", bench.calls());
}

// ---- WB-BUILD-8: `--prompt` prints what `wb prompt` prints ----

#[test]
fn test_WB_BUILD_8_prompt_prints_what_wb_prompt_prints_and_posts_and_starts_nothing() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    for words in [
        &["start", "coder", "54"][..],
        &["start", "reviewer", "54"],
        &["start", "tester", "54", "--requirements", "R-1"],
        &["start", "reviewer", "--change", "174"],
    ] {
        let mut started = words.to_vec();
        started.push("--prompt");
        let by_start = bench.start(false, &started);
        let by_prompt = bench.prompt(&words[1..]);
        ok(&by_start);
        assert_eq!(text(&by_start.stdout), text(&by_prompt.stdout), "{:?}", words);
        assert_eq!(
            text(&by_start.stderr),
            text(&by_prompt.stderr).replace("wb prompt:", &format!("wb start {}:", words[1])),
            "{:?}",
            words
        );
    }
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_8_stamp_and_parts_print_what_wb_prompt_prints() {
    let bench = bench();
    for extra in [
        &["--stamp"][..],
        &["--prompt", "--stamp"],
        &["--parts"],
        &["--prompt", "--parts"],
    ] {
        let mut started = vec!["start", "coder", "54"];
        started.extend(extra);
        let by_start = bench.start(true, &started);
        let mut prompted = vec!["coder", "54"];
        prompted.extend(extra.iter().filter(|word| **word != "--prompt"));
        let by_prompt = bench.prompt(&prompted);
        ok(&by_start);
        assert_eq!(
            timeless(&text(&by_start.stdout)),
            timeless(&text(&by_prompt.stdout)),
            "{:?}",
            extra
        );
    }
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_8_the_program_takes_each_role_as_a_command() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    for words in [
        &["coder", "54"][..],
        &["tester", "54"],
        &["reviewer", "54", "--round", "1"],
        &["fixer", "54", "--round", "1"],
    ] {
        let mut started = vec!["start"];
        started.extend(words);
        started.push("--prompt");
        let by_start = wb(&bench.repo.path, &started, "");
        let mut prompted = vec!["prompt"];
        prompted.extend(words);
        let by_prompt = wb(&bench.repo.path, &prompted, "");
        ok(&by_start);
        assert_eq!(text(&by_start.stdout), text(&by_prompt.stdout), "{:?}", words);
    }
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_8_the_usage_names_the_commands_of_the_roles() {
    assert!(USAGE.contains("wb start <role> "), "{}", USAGE);
    // The paragraph of `start` names the five roles, and no line of the usage is left with the old form.
    let paragraph = USAGE.split("\n  start ").nth(1).unwrap_or_else(|| panic!("{}", USAGE));
    let paragraph = paragraph.split("\n  revision ").next().unwrap();
    for role in ["planner", "tester", "coder", "reviewer", "fixer"] {
        assert!(paragraph.contains(role), "{}", role);
    }
    assert!(!USAGE.contains("wb <role>"), "{}", USAGE);
    for role in ["planner", "tester", "coder", "reviewer", "fixer"] {
        assert!(!USAGE.contains(&format!("wb {} ", role)), "{}", role);
    }
}

// ---- WB-BUILD-9: the network is asked only through the patterns and `start` ----

#[test]
fn test_WB_BUILD_9_a_whole_start_reaches_no_remote_of_git_and_runs_only_the_stand_ins() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    ok(&bench.start(true, &["start", "fixer", "54"]));
    assert!(!bench.at("network").exists(), "git asked origin");
    // What `wb` brings in for the session is read before the stamp is posted (#153).
    // Since #236 no comment is read for the round: the stamps are commits on the plan's ref. Since #333 the plan's ref holds
    // a stamp, so no comment is read for its questions either.
    assert_eq!(
        bench.calls(),
        [
            "changes plan-54",
            "address 54",
            "ctext 174",
            "cbodies 174",
            "post issue 54",
            "start"
        ]
    );
}

// ---- WB-BUILD-10: the runner: `--runner`, else the organisation's `default` ----

#[test]
fn test_WB_BUILD_10_with_no_runner_and_no_default_it_is_refused_with_2_and_the_usage() {
    let bench = bench();
    bench.organisation(&org(&bench.log.path, None));
    let run = bench.start(true, &["start", "coder", "54"]);
    refused(&bench, &run, 2, &["--runner", "default"]);
    assert!(
        text(&run.stderr).ends_with(&usage_alone("start")),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_10_with_no_runner_and_no_organisation_s_file_it_is_refused_with_1_naming_the_file() {
    let bench = bench();
    fs::remove_file(&bench.org).unwrap();
    let run = bench.start(true, &["start", "coder", "54"]);
    refused(&bench, &run, 1, &[bench.org.to_str().unwrap()]);
    assert!(
        !text(&run.stderr).contains(&usage_alone("start")),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_10_the_default_is_taken_and_a_runner_given_wins() {
    let bench = bench();
    ok(&bench.start(true, &["start", "coder", "54"]));
    assert!(bench.posted("issue", "54").unwrap().contains("\nrunner: stand-in\n"));
    // The default has no `start`; the runner given has, and wins.
    bench.organisation(&org(&bench.log.path, Some("idle")));
    let run = bench.start(true, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("idle"), "{}", text(&run.stderr));
    ok(&bench.start(true, &["start", "coder", "54", "--runner", "stand-in"]));
    assert!(bench.posted("issue", "54").unwrap().contains("\nrunner: stand-in\n"));
}

#[test]
fn test_WB_CONF_24_a_default_that_names_no_runner_is_refused_with_the_place() {
    let bench = bench();
    bench.organisation(&org(&bench.log.path, Some("other")));
    let run = bench.start(true, &["start", "coder", "54"]);
    refused(&bench, &run, 1, &["default", "other"]);
}

// ---- WB-BUILD-11: the round, from the stamps ----

#[test]
fn test_WB_BUILD_11_the_review_takes_one_more_than_the_review_stamps_and_the_fix_their_number() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments(
        "issue",
        "54",
        &[
            "[stamp] coder round 1",
            "[stamp] reviewer round 1",
            "[reviewer] 1. must: a finding",
        ],
    );
    ok(&bench.start(true, &["start", "reviewer", "54"]));
    assert!(bench
        .posted("issue", "54")
        .unwrap()
        .starts_with("[stamp] reviewer round 2\n"));
    ok(&bench.start(true, &["start", "fixer", "54"]));
    // Since #236 the review's own stamp is a commit on the plan's ref, and counts: the fix answers round 2.
    assert!(bench
        .posted("issue", "54")
        .unwrap()
        .starts_with("[stamp] fixer round 2\n"));
}

#[test]
fn test_WB_BUILD_11_the_tester_the_build_and_the_planner_take_one_more_than_their_own_stamps() {
    let bench = bench();
    bench.comments(
        "issue",
        "54",
        &[
            "[stamp] planner round 1",
            "[stamp] tester round 1",
            "[stamp] tester round 2",
            "[stamp] reviewer round 1",
        ],
    );
    for (role, round) in [("tester", 3), ("coder", 1), ("planner", 2)] {
        ok(&bench.start(true, &["start", role, "54"]));
        let posted = bench.posted("issue", "54").unwrap();
        assert!(
            posted.starts_with(&format!("[stamp] {} round {}\n", role, round)),
            "{}",
            posted
        );
    }
}

#[test]
fn test_WB_BUILD_11_wb_prompt_refuses_a_fix_with_no_review_stamp() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    let run = bench.prompt(&["fixer", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), "");
    assert!(text(&run.stderr).contains("no reviewer stamp"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_BUILD_11_wb_prompt_works_out_the_same_round_by_the_same_function() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    for (role, round) in [("reviewer", "2"), ("fixer", "1")] {
        let worked = bench.prompt(&[role, "54"]);
        let given = bench.prompt(&[role, "54", "--change", "174", "--round", round]);
        ok(&worked);
        assert_eq!(text(&worked.stdout), text(&given.stdout), "{}", role);
    }
}

#[test]
fn test_WB_BUILD_11_with_no_issue_comments_the_round_of_an_issue_is_worked_out_from_its_jobs_ref() {
    // Since #236 the round of an issue needs no `issue_comments`.
    let bench = bench();
    bench.set("issue_comments", "");
    let run = bench.start(true, &["start", "coder", "54", "-v"]);
    ok(&run);
    assert!(
        text(&run.stderr).contains("round 1 (no coder stamp on refs/watchbill/plans/54)"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_11_wb_prompt_asks_for_no_round_where_its_text_holds_none() {
    let bench = bench();
    ok(&bench.prompt(&["coder", "54"]));
    ok(&bench.prompt(&["tester", "54"]));
    assert_eq!(bench.calls(), Vec::<String>::new());
}

#[test]
fn test_WB_BUILD_11_a_comments_command_that_fails_is_not_run_for_the_round_of_an_issue() {
    // Since #236 the round of an issue is counted from the stamp commits on its job's ref: no comment is read for it.
    let bench = bench();
    bench.ends_with("comments", 1);
    ok(&bench.start(true, &["start", "coder", "54"]));
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("comments ")),
        "{:?}",
        bench.calls()
    );
}

// ---- WB-BUILD-12: the change, from `change_of_branch` ----

#[test]
fn test_WB_BUILD_12_the_one_open_change_of_the_branch_is_taken() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    ok(&bench.start(true, &["start", "reviewer", "54"]));
    assert!(bench.posted("issue", "54").unwrap().contains("\nchange: 174\n"));
    // No role's text names the change's address since #153: the change's number stands in the prompt.
    assert!(read(&bench.at("start.prompt")).contains("You are the reviewer of change 174,"));
}

#[test]
fn test_WB_BUILD_12_none_or_two_open_changes_are_refused_with_1_naming_what_was_found() {
    let bench = bench();
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["no open change", "plan-54", "--change"]);
    bench.changes("plan-54", &["174", "175"]);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["174", "175", "plan-54", "--change"]);
    let run = bench.prompt(&["reviewer", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("--change"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_BUILD_12_given_values_win_and_nothing_is_worked_out_for_them() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    ok(&bench.start(true, &["start", "reviewer", "54", "--round", "5", "--change", "180"]));
    let posted = bench.posted("issue", "54").unwrap();
    assert!(posted.starts_with("[stamp] reviewer round 5\n"), "{}", posted);
    assert!(
        posted.contains("\nchange: 180\n") && posted.contains("\nround: 5\n"),
        "{}",
        posted
    );
    // What `wb` brings in for the session is read before the stamp is posted (#153): nothing is worked out.
    assert_eq!(
        bench.calls(),
        ["address 54", "ctext 180", "cbodies 180", "post issue 54", "start"]
    );
}

// ---- WB-BUILD-13: what was worked out is said first ----

#[test]
fn test_WB_BUILD_13_the_round_and_the_change_and_where_they_came_from_are_said_before_the_stamp() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    let run = bench.start(true, &["start", "reviewer", "54", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    let worked = err
        .find("round 2 (1 reviewer stamp on refs/watchbill/plans/54)")
        .unwrap_or_else(|| panic!("{}", err));
    let change = err
        .find("plan 54, change 174 (from the branch plan-54)")
        .unwrap_or_else(|| panic!("{}", err));
    let post = err.find("will post").unwrap();
    assert!(worked < post && change < post, "{}", err);
}

// ---- WB-BUILD-17 and 18: a review or a fix with no issue (#116) ----

#[test]
fn test_WB_BUILD_17_a_review_with_no_issue_posts_its_stamp_on_the_change_by_change_comment() {
    let bench = bench();
    let run = bench.start(true, &["start", "reviewer", "--change", "174"]);
    ok(&run);
    let posted = bench.posted("change", "174").expect("nothing posted on change 174");
    assert!(posted.starts_with("[stamp] reviewer round 1\n"), "{}", posted);
    assert!(posted.contains("\nplan:\n"), "{}", posted);
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("post issue")),
        "{:?}",
        bench.calls()
    );
    assert!(bench.started());
}

#[test]
fn test_WB_BUILD_17_with_no_change_comment_a_review_with_no_issue_is_refused() {
    let bench = bench();
    bench.set("change_comment", "");
    let run = bench.start(true, &["start", "reviewer", "--change", "174"]);
    refused(&bench, &run, 1, &["change_comment"]);
}

#[test]
fn test_WB_BUILD_18_the_round_of_a_change_with_no_issue_is_read_from_the_stamps_on_the_change() {
    let bench = bench();
    bench.comments("change", "174", &["[stamp] reviewer round 1", "a comment"]);
    ok(&bench.start(true, &["start", "reviewer", "--change", "174"]));
    assert!(bench
        .posted("change", "174")
        .unwrap()
        .starts_with("[stamp] reviewer round 2\n"));
    ok(&bench.start(true, &["start", "fixer", "--change", "174"]));
    assert!(bench
        .posted("change", "174")
        .unwrap()
        .starts_with("[stamp] fixer round 1\n"));
    let worked = bench.prompt(&["reviewer", "--change", "174"]);
    let given = bench.prompt(&["reviewer", "--change", "174", "--round", "2"]);
    ok(&worked);
    assert_eq!(text(&worked.stdout), text(&given.stdout));
}

#[test]
fn test_WB_BUILD_18_a_fix_of_a_change_with_no_review_stamp_on_it_is_refused() {
    let bench = bench();
    let run = bench.start(true, &["start", "fixer", "--change", "174"]);
    refused(&bench, &run, 1, &["no reviewer stamp", "change 174"]);
}

// ---- WB-BUILD-19 and 20: which paths are classed ----

#[test]
fn test_WB_BUILD_19_a_path_below_a_classed_folder_or_a_folder_above_a_classed_path_is_classed() {
    let bench = bench();
    bench.set("classed", "classed: [src/brake, docs/safety.md]");
    for (n, changes) in ["[src/brake/pedal.c]", "[src]", "[docs/safety.md]", "[src/brake]"]
        .iter()
        .enumerate()
    {
        let issue = format!("{}", 60 + n);
        issue_file(&bench, &issue, changes);
        git(&bench.repo.path, &["checkout", "-q", "-b", &format!("plan-{}", issue)]);
        let run = bench.start(true, &["start", "coder", &issue]);
        refused(&bench, &run, 1, &["#65"]);
    }
    // A path beside a classed one, or whose name only starts the same, is not classed.
    issue_file(&bench, "70", "[src/brakes.c, src/other/a.c, docs]");
    git(&bench.repo.path, &["checkout", "-q", "-b", "plan-70"]);
    let run = bench.start(true, &["start", "coder", "70"]);
    assert_eq!(
        code(&run),
        Some(1),
        "docs is above docs/safety.md: {}",
        text(&run.stderr)
    );
    issue_file(&bench, "71", "[src/brakes.c, src/other/a.c, docs/other.md]");
    git(&bench.repo.path, &["checkout", "-q", "-b", "plan-71"]);
    ok_in_view(&bench.start(true, &["start", "coder", "71"]));
}

#[test]
fn test_WB_BUILD_19_with_no_classed_every_path_is_classed() {
    let bench = bench();
    bench.set("classed", "");
    issue_file(&bench, "54", "[README.md]");
    let run = bench.start(true, &["start", "coder", "54"]);
    refused(&bench, &run, 1, &["#65", "classed"]);
    // A plan's file that changes nothing touches nothing classed.
    issue_file(&bench, "55", "[]");
    git(&bench.repo.path, &["checkout", "-q", "-b", "plan-55"]);
    ok_in_view(&bench.start(true, &["start", "coder", "55"]));
}

#[test]
fn test_WB_BUILD_19_a_classed_that_is_not_a_list_of_paths_is_refused_with_its_place() {
    let bench = bench();
    for line in ["classed: src", "classed: [/etc]", "classed: [a/../b]", "classed: ['']"] {
        bench.set("classed", line);
        let run = bench.start(true, &["start", "coder", "54"]);
        refused(&bench, &run, 1, &["classed"]);
    }
}

#[test]
fn test_WB_BUILD_20_with_no_issue_s_file_a_role_is_refused_unless_classed_is_empty() {
    let bench = bench();
    for line in ["classed: [src]", ""] {
        bench.set("classed", line);
        for words in [&["start", "coder", "54"][..], &["start", "reviewer", "--change", "174"]] {
            let run = bench.start(true, words);
            refused(&bench, &run, 1, &["#65", "classed: []"]);
        }
        // The planner changes only the plan's file, and is not refused on the class.
        ok(&bench.start(true, &["start", "planner", "54"]));
        // `--prompt` is not refused on the class.
        ok(&bench.start(true, &["start", "coder", "54", "--prompt"]));
        fs::remove_file(bench.at("calls")).unwrap();
    }
}

// ---- WB-BUILD-21: the patterns are lines for the shell, filled with plain values ----

#[test]
fn test_WB_BUILD_21_a_pattern_is_run_by_the_shell_in_the_root_of_the_checkout() {
    let bench = bench();
    // Since #236 the round is read from the plan's ref: the pattern that posts the copy of the stamp is the one run.
    let post = bench.at("post.sh");
    let pwd = bench.at("post.pwd");
    bench.set(
        "issue_comment",
        &format!(
            "issue_comment: 'true && pwd > {} && {} issue {{issue}} | cat'",
            pwd.display(),
            post.display()
        ),
    );
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    fs::create_dir_all(bench.repo.path.join("src/deep")).unwrap();
    ok(&start_with(
        &bench.repo.path.join("src/deep"),
        &bench.org,
        true,
        &["start", "coder", "54"],
    ));
    assert!(bench
        .posted("issue", "54")
        .unwrap()
        .starts_with("[stamp] coder round 2\n"));
    assert_eq!(read(&pwd).trim(), bench.root());
}

#[test]
fn test_WB_BUILD_21_a_value_given_that_is_not_plain_is_used_wrongly_by_its_option() {
    let bench = bench();
    for issue in ["a b", "54;true", "$(true)"] {
        let run = bench.start(
            true,
            &["start", "coder", issue, "--branch", "plan-54", "--issue_address", "x"],
        );
        refused(&bench, &run, 2, &["--plan"]);
    }
    let run = bench.start(true, &["start", "reviewer", "--change", "1 2", "--change_address", "x"]);
    refused(&bench, &run, 2, &["--change"]);
}

#[test]
fn test_WB_BUILD_21_a_branch_worked_out_that_is_not_plain_is_refused_with_1_saying_to_give_change() {
    let bench = bench();
    git(&bench.repo.path, &["checkout", "-q", "feature-x"]);
    git(&bench.repo.path, &["branch", "-D", "plan-54"]);
    git(&bench.repo.path, &["branch", "plan-54-a/b"]);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["plan-54-a/b", "--change"]);
}

// ---- WB-BUILD-22: a round given is a whole number from 1 ----

#[test]
fn test_WB_BUILD_22_a_round_that_is_not_a_whole_number_from_1_is_used_wrongly() {
    let bench = bench();
    for round in ["0", "-1", "x", "1.5", "01", " 1"] {
        let run = bench.start(true, &["start", "coder", "54", "--round", round]);
        refused(&bench, &run, 2, &["--round"]);
        assert!(
            text(&run.stderr).ends_with(&usage_alone("start")),
            "{}: {}",
            round,
            text(&run.stderr)
        );
    }
}

// ---- WB-BUILD-23: the pattern that posts must be there ----

#[test]
fn test_WB_BUILD_23_with_no_issue_comment_no_copy_is_posted_and_the_session_starts() {
    // Since #236 the stamp of an issue is the commit on its job's ref, and the comment only a copy of it.
    let bench = bench();
    bench.set("issue_comment", "");
    let run = bench.start(true, &["start", "coder", "54"]);
    ok(&run);
    // Changed by #708 (WB-BUILD-393): that no copy is posted is said only with `-v`.
    assert!(
        !text(&run.stderr).contains("no copy of the stamp is posted")
            && !text(&run.stderr).contains("not posted to the tracker"),
        "{}",
        text(&run.stderr)
    );
    assert!(!bench.any_posted() && bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_393_with_no_issue_comment_start_v_says_the_stamp_recorded_and_not_posted_in_one_line() {
    let bench = bench();
    bench.set("issue_comment", "");

    let run = bench.start(true, &["start", "coder", "54", "-v"]);

    ok(&run);
    let stamp = git_text(
        &bench.repo.path,
        &[
            "log",
            "-1",
            "--format=%H",
            "--grep=^\\[stamp\\] coder",
            "refs/watchbill/plans/54",
        ],
    )
    .unwrap_or_default();
    let stamp = stamp.trim();
    assert_eq!(stamp.len(), 40, "no stamp on the ref: {}", text(&run.stderr));
    let tail = " recorded on refs/watchbill/plans/54 (not posted to the tracker)";
    let err = text(&run.stderr);
    let lines: Vec<&str> = err.lines().filter(|line| line.contains("not posted")).collect();
    assert_eq!(lines.len(), 1, "{}", err);
    let head = lines[0].strip_suffix(tail).unwrap_or_else(|| panic!("{}", err));
    let (before, short) = head.rsplit_once(' ').unwrap_or_else(|| panic!("{}", err));
    assert!(before == "stamp" || before.ends_with(": stamp"), "{}", lines[0]);
    assert!(
        short.len() >= 7 && stamp.starts_with(short),
        "{} of {}",
        lines[0],
        stamp
    );
    assert!(!err.contains("no copy of the stamp is posted"), "{}", err);
    assert!(!bench.any_posted() && bench.started(), "{:?}", bench.calls());
}

// ---- WB-BUILD-24: a word too long to be handed to a program ----

#[test]
fn test_WB_BUILD_24_a_prompt_of_128_kib_or_more_is_refused_before_anything_is_posted() {
    let bench = bench();
    put_committed(
        &bench.repo.path,
        ".watchbill/project/all.md",
        &format!("{}\n", "a".repeat(132 * 1024)),
    );
    let run = bench.start(true, &["start", "coder", "54"]);
    refused(&bench, &run, 1, &["--prompt"]);
}

// ---- WB-BUILD-25: an interrupt does not end `wb` while the session runs ----

#[test]
fn test_WB_BUILD_25_an_interrupt_and_a_quit_sent_while_the_session_runs_do_not_end_wb() {
    let bench = bench();
    let l = bench.log.path.to_str().unwrap();
    script(
        &bench.at("start.sh"),
        &format!("echo start >> {l}/calls\nkill -INT $PPID\nkill -QUIT $PPID\nsleep 0.2\nexit 3\n"),
    );
    let run = bench.start(true, &["start", "coder", "54"]);
    // Still here, with the session's status.
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(bench.started());
}

// ---- WB-MON: the lines a start leaves on the machine (#124) ----

/// Runs `wb start <role>` on the bench with `state` as its state folder.
fn start_at(bench: &Bench, state: &Path, terminal: bool, args: &[&str]) -> Output {
    start_in(&bench.repo.path, &bench.org, terminal, Some(state), args)
}

/// The folders of the starts' lines below `state`, by name.
fn sessions(state: &Path) -> Vec<PathBuf> {
    let Ok(found) = fs::read_dir(state.join("watchbill/sessions")) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = found.map(|entry| entry.unwrap().path()).collect();
    found.sort();
    found
}

/// The one folder below `state`.
fn only(state: &Path) -> PathBuf {
    let found = sessions(state);
    assert_eq!(found.len(), 1, "{:?}", found);
    found[0].clone()
}

/// The lines of a file of a folder of a start.
fn lines_of(folder: &Path, name: &str) -> Vec<String> {
    read(&folder.join(name)).lines().map(str::to_string).collect()
}

/// Everything below a folder, files and folders.
fn everything(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(at) = open.pop() {
        for entry in fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path.clone());
            }
            found.push(path);
        }
    }
    found
}

/// The time of a stamp as the name of a folder holds it: the line `time:`, with `:` left out.
fn time_of(stamp: &str) -> String {
    let line = stamp
        .lines()
        .find(|line| line.starts_with("time: "))
        .expect("the stamp has no time");
    line["time: ".len()..].replace(':', "")
}

/// The name of a folder.
fn name_of(folder: &Path) -> String {
    folder.file_name().unwrap().to_str().unwrap().to_string()
}

#[test]
fn test_WB_MON_1_the_folder_is_below_the_state_folder_named_after_the_time_the_role_and_the_issue() {
    let bench = bench();
    let state = folder_named("state");
    ok(&start_at(&bench, &state.path, true, &["start", "coder", "54"]));
    let folder = only(&state.path);
    let stamp = read(&folder.join("stamp"));
    assert_eq!(folder.parent().unwrap(), state.path.join("watchbill/sessions"));
    assert_eq!(name_of(&folder), format!("{}-coder-54", time_of(&stamp)));
    // UTC, as in the stamp: `2026-11-19T094959Z`.
    let time = time_of(&stamp);
    assert_eq!(time.len(), "2026-11-19T094959Z".len(), "{}", time);
    assert!(
        time.ends_with('Z') && time.contains('T') && !time.contains(':'),
        "{}",
        time
    );
}

#[test]
fn test_WB_MON_1_a_role_started_with_no_issue_has_none_for_its_issue() {
    let bench = bench();
    let state = folder_named("state");
    ok(&start_at(
        &bench,
        &state.path,
        true,
        &["start", "reviewer", "--change", "174"],
    ));
    let folder = only(&state.path);
    assert!(name_of(&folder).ends_with("-reviewer-none"), "{}", folder.display());
}

#[test]
fn test_WB_MON_1_two_starts_in_the_same_second_give_two_folders_and_none_is_written_over() {
    let bench = bench();
    let state = folder_named("state");
    // The folders a start could be named for the next seconds are there already, each with a file.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let below = state.path.join("watchbill/sessions");
    for second in now..now + 20 {
        put(
            &below,
            &format!("{}-coder-54/keep", watchbill::prompt::utc(second).replace(':', "")),
            "kept\n",
        );
    }
    ok(&start_at(&bench, &state.path, true, &["start", "coder", "54"]));
    let new: Vec<PathBuf> = sessions(&state.path)
        .into_iter()
        .filter(|path| !path.join("keep").exists())
        .collect();
    assert_eq!(new.len(), 1, "{:?}", sessions(&state.path));
    assert_eq!(
        name_of(&new[0]),
        format!("{}-coder-54-2", time_of(&read(&new[0].join("stamp"))))
    );
    // A second start in the same second as the first is `-3`, or `-2` of the next second.
    ok(&start_at(&bench, &state.path, true, &["start", "coder", "54"]));
    let new: Vec<PathBuf> = sessions(&state.path)
        .into_iter()
        .filter(|path| !path.join("keep").exists())
        .collect();
    assert_eq!(new.len(), 2, "{:?}", sessions(&state.path));
    for folder in &new {
        let time = time_of(&read(&folder.join("stamp")));
        assert!(
            [format!("{}-coder-54-2", time), format!("{}-coder-54-3", time)].contains(&name_of(folder)),
            "{}",
            folder.display()
        );
    }
    // Every folder that was there holds what it held.
    for folder in sessions(&state.path).iter().filter(|path| path.join("keep").exists()) {
        assert_eq!(read(&folder.join("keep")), "kept\n");
        assert_eq!(everything(folder).len(), 1, "{}", folder.display());
    }
}

#[test]
fn test_WB_MON_1_two_starts_one_after_the_other_give_two_folders() {
    let bench = bench();
    let state = folder_named("state");
    ok(&start_at(&bench, &state.path, true, &["start", "coder", "54"]));
    ok(&start_at(&bench, &state.path, true, &["start", "coder", "54"]));
    assert_eq!(sessions(&state.path).len(), 2);
}

/// Runs the program, as a person does, with the environment of the tests and the variables given.
fn wb_with(folder: &Path, args: &[&str], set: &[(&str, &Path)], unset: &[&str]) -> Output {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_wb"));
    command.args(args).current_dir(folder).env_clear().envs(env());
    for name in unset {
        command.env_remove(name);
    }
    for (name, value) in set {
        command.env(name, value);
    }
    command
        .stdin(std::process::Stdio::null())
        .output()
        .expect("wb could not be started")
}

#[test]
fn test_WB_MON_1_the_program_writes_below_xdg_state_home_when_it_is_set_and_else_below_the_home_folder() {
    // Through the program, standard input and output are not a terminal: the start is refused, at the
    // runner's `start` or at the terminal, and leaves its folder.
    let bench = bench();
    let (state, home) = (folder_named("state"), folder_named("home"));
    let words = ["start", "coder", "54", "--runner", "stand-in"];
    let run = wb_with(
        &bench.repo.path,
        &words,
        &[("XDG_STATE_HOME", &state.path), ("HOME", &home.path)],
        &[],
    );
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(lines_of(&only(&state.path), "outcome")[0], "outcome: refused");
    assert!(everything(&home.path).is_empty(), "{:?}", everything(&home.path));
    // With no XDG_STATE_HOME, or one that is not an absolute path, the home folder's `.local/state`.
    let run = wb_with(&bench.repo.path, &words, &[("HOME", &home.path)], &["XDG_STATE_HOME"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(sessions(&home.path.join(".local/state")).len(), 1);
    let run = wb_with(
        &bench.repo.path,
        &words,
        &[("HOME", &home.path), ("XDG_STATE_HOME", Path::new("state"))],
        &[],
    );
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!(sessions(&home.path.join(".local/state")).len(), 2);
    assert!(!bench.repo.path.join("state").exists());
    assert_eq!(sessions(&state.path).len(), 1);
}

#[test]
fn test_WB_MON_2_the_folder_is_said_on_standard_error_before_the_stamp_is_posted() {
    let bench = bench();
    let state = folder_named("state");
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54", "-v"]);
    ok(&run);
    let line = format!(
        "wb start coder: will write the lines of this start in {}",
        only(&state.path).display()
    );
    let err = text(&run.stderr);
    assert!(err.lines().any(|said| said == line), "{}", err);
    assert!(err.find(&line).unwrap() < err.find("will post").unwrap(), "{}", err);
    // And for a start that is refused: after the refusal, where the lines of the refused start are (#299, WB-BUILD-201).
    let other = folder_named("state");
    let run = start_at(&bench, &other.path, false, &["start", "coder", "54", "-v"]);
    let line = format!(
        "wb start coder: the lines of this refused start are in {}",
        only(&other.path).display()
    );
    assert!(
        text(&run.stderr).lines().any(|said| said == line),
        "{}",
        text(&run.stderr)
    );
    // That line is said before the folder is written (the review of 555e031): where the folder cannot be made, it comes
    // first, and the failure follows it.
    let place = folder_named("state");
    let below = place.path.join("watchbill").join("sessions");
    fs::create_dir_all(place.path.join("watchbill")).unwrap();
    fs::write(&below, "").unwrap();
    let run = start_at(&bench, &place.path, false, &["start", "coder", "54", "-v"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    let err = text(&run.stderr);
    let lines: Vec<&str> = err.lines().collect();
    let first = format!(
        "wb start coder: the lines of this refused start are in {}/",
        below.display()
    );
    let named = lines
        .iter()
        .position(|said| said.starts_with(&first))
        .unwrap_or_else(|| panic!("{} not in: {}", first, err));
    let failed = lines
        .iter()
        .position(|said| said.contains("could not be written"))
        .unwrap_or_else(|| panic!("no failure in: {}", err));
    assert!(named < failed, "{}", err);
    assert_eq!(read(&below), "");
}

// ---- WB-BUILD-201: a start refused before its session says where its lines are, not that it will write them ----

/// The lines of a start refused before its session, below `state`: no `will write the lines of this start in` after the
/// first line of the refusal, the one that holds `refusal`, and one line `the lines of this refused start are in
/// <folder>` after it, naming the folder that holds the record of the refusal.
fn said_as_refused(run: &Output, state: &Path, refusal: &str) {
    assert_eq!(code(run), Some(1), "{}", text(&run.stderr));
    let err = text(&run.stderr);
    let lines: Vec<&str> = err.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains(refusal))
        .unwrap_or_else(|| panic!("{} not in: {}", refusal, err));
    assert!(
        !lines[at..]
            .iter()
            .any(|line| line.contains("will write the lines of this start in")),
        "said after the refusal as if the start went on: {}",
        err
    );
    let folder = only(state);
    assert_eq!(lines_of(&folder, "outcome")[0], "outcome: refused");
    let line = format!(
        "wb start coder: the lines of this refused start are in {}",
        folder.display()
    );
    let named = lines
        .iter()
        .position(|said| *said == line)
        .unwrap_or_else(|| panic!("{} not in: {}", line, err));
    assert!(named > at, "{}", err);
    assert_eq!(lines.iter().filter(|said| **said == line).count(), 1, "{}", err);
}

#[test]
fn test_WB_BUILD_201_a_start_refused_at_the_terminal_says_where_its_lines_are_and_a_start_that_goes_on_says_it_will_write_them(
) {
    let bench = bench();
    // A start that goes on says, as before, the folder it will write, before the stamp is posted (WB-MON-2), and names no
    // refused start.
    let state = folder_named("state");
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    let line = format!(
        "wb start coder: will write the lines of this start in {}",
        only(&state.path).display()
    );
    assert!(err.lines().any(|said| said == line), "{}", err);
    assert!(err.find(&line).unwrap() < err.find("will post").unwrap(), "{}", err);
    assert!(!err.contains("the lines of this refused start"), "{}", err);

    // Refused at the terminal, before its session.
    let state = folder_named("state");
    let run = start_at(&bench, &state.path, false, &["start", "coder", "54", "-v"]);
    said_as_refused(&run, &state.path, "limit:");
}

#[test]
fn test_WB_BUILD_201_a_start_refused_at_a_check_of_wb_prompt_says_where_the_lines_of_the_refused_start_are() {
    let bench = bench();
    let role = bench.repo.path.join(".watchbill/revision/roles/coder.md");
    let mut changed = read(&role);
    changed.push_str("\nAnother line.\n");
    fs::write(&role, changed).unwrap();
    let refused = bench.prompt(&["coder", "54"]);
    assert_eq!(code(&refused), Some(1), "{}", text(&refused.stderr));
    let first = text(&refused.stderr)
        .lines()
        .next()
        .unwrap()
        .replace("wb prompt:", "wb start coder:");
    let state = folder_named("state");
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54", "-v"]);
    said_as_refused(&run, &state.path, &first);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_MON_3_the_stamp_is_byte_for_byte_what_issue_comment_was_given() {
    let bench = bench();
    let state = folder_named("state");
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    ok(&start_at(&bench, &state.path, true, &["start", "fixer", "54"]));
    let posted = fs::read(bench.at("posted-issue-54")).unwrap();
    assert_eq!(
        fs::read(only(&state.path).join("stamp")).unwrap(),
        without_commit(&posted)
    );
}

/// What was posted, but for its last line `commit: <hash>` (#240): the stamp that the start holds is the stamp alone.
fn without_commit(posted: &[u8]) -> Vec<u8> {
    let whole = String::from_utf8_lossy(posted).to_string();
    let at = whole.trim_end_matches('\n').rfind('\n').map(|at| at + 1).unwrap_or(0);
    assert!(whole[at..].starts_with("commit: "), "{}", whole);
    whole.as_bytes()[..at].to_vec()
}

#[test]
fn test_WB_MON_3_a_posting_that_fails_holds_the_stamp_that_was_given() {
    let bench = bench();
    let state = folder_named("state");
    bench.ends_with("post", 1);
    start_at(&bench, &state.path, true, &["start", "coder", "54"]);
    let posted = fs::read(bench.at("posted-issue-54")).unwrap();
    assert_eq!(
        fs::read(only(&state.path).join("stamp")).unwrap(),
        without_commit(&posted)
    );
}

#[test]
fn test_WB_MON_3_a_start_refused_after_the_checks_of_wb_prompt_holds_the_stamp_that_would_have_been_posted() {
    let bench = bench();
    let state = folder_named("state");
    let run = start_at(&bench, &state.path, false, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1));
    let stamp = read(&only(&state.path).join("stamp"));
    let (first, rest) = stamp.split_once('\n').unwrap();
    assert_eq!(first, "[stamp] coder round 1");
    let by_prompt = bench.prompt(&["coder", "54", "--round", "1", "--runner", "stand-in", "--stamp"]);
    ok(&by_prompt);
    assert_eq!(timeless(rest), timeless(&text(&by_prompt.stdout)));
    assert!(!bench.any_posted());
}

#[test]
fn test_WB_MON_3_a_start_refused_at_the_checks_of_wb_prompt_holds_no_stamp() {
    let bench = bench();
    let state = folder_named("state");
    file_on_ref(&bench.repo.path, "54", &BARE_ISSUE.replace("{issue}", "54"));
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1));
    let folder = only(&state.path);
    assert!(!folder.join("stamp").exists());
    assert_eq!(lines_of(&folder, "outcome")[..2], ["outcome: refused", "check: prompt"]);
}

/// The outcome of a start refused at `check`: status 1, and a message that starts with `message`, the first
/// line of what was said on standard error.
fn refused_at(bench: &Bench, run: &Output, state: &Path, check: &str, message: &str) {
    assert_eq!(code(run), Some(1), "{}: {}", check, text(&run.stderr));
    assert!(
        !bench.any_posted() && !bench.started(),
        "{}: {:?}",
        check,
        bench.calls()
    );
    let outcome = lines_of(&only(state), "outcome");
    assert_eq!(outcome.len(), 4, "{}: {:?}", check, outcome);
    assert_eq!(
        outcome[..3],
        [
            "outcome: refused".to_string(),
            format!("check: {}", check),
            "status: 1".to_string()
        ]
    );
    let said = outcome[3]
        .strip_prefix("message: ")
        .unwrap_or_else(|| panic!("{}: {:?}", check, outcome));
    assert!(said.starts_with(message), "{}: {:?}", check, outcome);
    let err = text(&run.stderr);
    assert!(
        err.lines().any(|line| line.ends_with(&format!(": {}", said))),
        "{}: {}",
        check,
        err
    );
}

#[test]
fn test_WB_MON_4_a_start_refused_at_the_checks_of_wb_prompt_names_prompt() {
    let bench = bench();
    let state = folder_named("state");
    let role = bench.repo.path.join(".watchbill/revision/roles/coder.md");
    let mut changed = read(&role);
    changed.push_str("\nAnother line.\n");
    fs::write(&role, changed).unwrap();
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54"]);
    refused_at(
        &bench,
        &run,
        &state.path,
        "prompt",
        "nothing printed, the check of `wb check` does not hold",
    );
}

#[test]
fn test_WB_MON_4_a_start_refused_at_the_rule_table_names_rule() {
    let bench = bench();
    let state = folder_named("state");
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    let run = start_at(&bench, &state.path, true, &["start", "fixer", "54", "--round", "1"]);
    refused_at(&bench, &run, &state.path, "rule", "the fixer follows the reviewer");
}

#[test]
fn test_WB_MON_4_a_start_refused_at_the_class_names_class() {
    let bench = bench();
    let state = folder_named("state");
    issue_file(&bench, "54", "[src/brake/pedal.c]");
    bench.set("classed", "classed: [src/brake]");
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54"]);
    refused_at(
        &bench,
        &run,
        &state.path,
        "class",
        "the plan's `changes` hold classed code",
    );
}

#[test]
fn test_WB_MON_4_a_start_refused_at_the_runner_s_start_names_start() {
    let bench = bench();
    let state = folder_named("state");
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54", "--runner", "idle"]);
    refused_at(&bench, &run, &state.path, "start", "the runner 'idle' has no `start`");
}

#[test]
fn test_WB_BUILD_195_a_runner_with_no_reach_is_refused_before_anything_is_posted_or_made() {
    let bench = bench();
    let state = folder_named("state");
    let file = bench.org.display().to_string();
    bench.organisation(&org(&bench.log.path, Some("stand-in")).replace("    reach: []\n", ""));
    let refs = || {
        git_text(
            &bench.repo.path,
            &["for-each-ref", "--format=%(refname) %(objectname)", "refs/"],
        )
    };
    let before = refs();

    let run = start_at(&bench, &state.path, true, &["start", "coder", "54"]);

    let message = format!(
        "the runner 'stand-in' has no `reach` in the organisation's file {}",
        file
    );
    refused_at(&bench, &run, &state.path, "start", &message);
    let err = text(&run.stderr);
    assert!(
        err.contains("wb start coder: limit: ") && err.contains("reach: [<host>:<port>]") && err.contains("reach: []"),
        "{}",
        err
    );
    // Nothing is posted, no session is started, and the view is not made: the branch of the plan is as it was.
    assert!(
        bench.calls().iter().all(|call| !call.starts_with("post")),
        "{:?}",
        bench.calls()
    );
    assert!(!err.contains("in a view of"), "{}", err);
    // No stamp is made on refs/watchbill/plans/54 or any ref, and no view is made below the state folder.
    assert!(before.is_some() && before == refs(), "{:?} {:?}", before, refs());
    let views = state.path.join("watchbill/views");
    assert!(
        !views.exists() || fs::read_dir(&views).unwrap().next().is_none(),
        "{:?}",
        views
    );
}

#[test]
fn test_WB_MON_4_a_start_refused_at_the_terminal_names_terminal() {
    let bench = bench();
    let state = folder_named("state");
    let run = start_at(&bench, &state.path, false, &["start", "coder", "54"]);
    refused_at(
        &bench,
        &run,
        &state.path,
        "terminal",
        "standard input or standard output is not a terminal",
    );
}

#[test]
fn test_WB_MON_4_a_posting_that_fails_gives_not_posted_and_no_session() {
    let bench = bench();
    let state = folder_named("state");
    bench.ends_with("post", 1);
    let run = start_at(&bench, &state.path, true, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1));
    assert!(!bench.started(), "{:?}", bench.calls());
    let outcome = lines_of(&only(&state.path), "outcome");
    assert_eq!(outcome.len(), 3, "{:?}", outcome);
    assert_eq!(outcome[..2], ["outcome: not posted", "status: 1"], "{:?}", outcome);
    assert!(
        outcome[2].starts_with("message: `issue_comment` of watchbill.yml ended with 1"),
        "{:?}",
        outcome
    );
}

#[test]
fn test_WB_MON_4_a_session_that_ends_with_0_or_3_gives_ended_with_that_status_and_its_seconds() {
    for status in [0, 3] {
        let bench = bench();
        let state = folder_named("state");
        bench.ends_with("start", status);
        let run = start_at(&bench, &state.path, true, &["start", "coder", "54"]);
        assert_eq!(code(&run), Some(if status == 0 { 0 } else { 1 }));
        let outcome = lines_of(&only(&state.path), "outcome");
        assert_eq!(outcome.len(), 3, "{:?}", outcome);
        assert_eq!(
            outcome[..2],
            ["outcome: ended".to_string(), format!("status: {}", status)]
        );
        let seconds = outcome[2].strip_prefix("seconds: ").unwrap();
        assert!(seconds.parse::<u64>().unwrap() < 60, "{:?}", outcome);
    }
}

#[test]
fn test_WB_MON_4_the_seconds_are_those_the_session_ran() {
    let bench = bench();
    let state = folder_named("state");
    let l = bench.log.path.to_str().unwrap();
    script(
        &bench.at("start.sh"),
        &format!("echo start >> {l}/calls\nsleep 2\nexit 0\n"),
    );
    ok(&start_at(&bench, &state.path, true, &["start", "coder", "54"]));
    let outcome = lines_of(&only(&state.path), "outcome");
    let seconds: u64 = outcome[2].strip_prefix("seconds: ").unwrap().parse().unwrap();
    assert!((2..10).contains(&seconds), "{:?}", outcome);
}

#[test]
fn test_WB_MON_5_a_state_folder_that_cannot_be_written_changes_neither_the_start_nor_the_status() {
    for status in [0, 3] {
        let bench = bench();
        let place = folder_named("state");
        // A file where the folder of the lines would be: no line can be written below it. The views have a folder
        // beside it, as every session runs in one (#202).
        let lines = place.path.join("watchbill").join("sessions");
        fs::create_dir_all(place.path.join("watchbill")).unwrap();
        fs::write(&lines, "").unwrap();
        bench.ends_with("start", status);
        let run = start_at(&bench, &place.path, true, &["start", "coder", "54"]);
        let err = text(&run.stderr);
        assert!(
            err.contains("could not be written") && err.contains(lines.to_str().unwrap()),
            "{}",
            err
        );
        assert_eq!(read(&lines), "");
        assert_eq!(code(&run), Some(if status == 0 { 0 } else { 1 }), "{}", err);
        assert!(bench.any_posted() && bench.started(), "{:?}", bench.calls());
    }
}

#[test]
fn test_WB_MON_5_a_state_folder_that_cannot_be_written_changes_no_refusal() {
    let bench = bench();
    let place = folder_named("state");
    let state = place.path.join("a-file");
    fs::write(&state, "").unwrap();
    let run = start_at(&bench, &state, false, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1));
    assert!(text(&run.stderr).contains("not a terminal"), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("could not be written"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_VIEW_90_with_no_state_folder_known_no_session_starts_and_both_are_said() {
    // A role with no plan's file runs in a view too (#202), and a view is made below the state folder.
    let bench = bench();
    let run = start_in(&bench.repo.path, &bench.org, true, None, &["start", "coder", "54"]);
    refused(
        &bench,
        &run,
        1,
        &[
            "no lines of this start are written",
            "a view is made below the state folder",
        ],
    );
    let run = start_in(&bench.repo.path, &bench.org, true, None, &["start", "planner", "54"]);
    refused(
        &bench,
        &run,
        1,
        &[
            "no lines of this start are written",
            "a view is made below the state folder",
        ],
    );
}

#[test]
fn test_WB_MON_6_wb_role_prompt_stamp_and_parts_write_nothing() {
    let bench = bench();
    let state = folder_named("state");
    for extra in [&["--prompt"][..], &["--stamp"], &["--parts"], &["--prompt", "--stamp"]] {
        let mut words = vec!["start", "coder", "54"];
        words.extend(extra);
        ok(&start_at(&bench, &state.path, true, &words));
        ok(&start_at(&bench, &state.path, false, &words));
    }
    assert!(everything(&state.path).is_empty(), "{:?}", everything(&state.path));
}

#[test]
fn test_WB_MON_6_the_program_s_wb_prompt_wb_check_and_wb_role_prompt_write_nothing_anywhere() {
    let bench = bench();
    let (state, home) = (folder_named("state"), folder_named("home"));
    let set = [("XDG_STATE_HOME", state.path.as_path()), ("HOME", home.path.as_path())];
    for words in [
        &["prompt", "coder", "54"][..],
        &["start", "coder", "54", "--prompt"],
        &["start", "coder", "54", "--parts"],
        &["check"],
    ] {
        ok(&wb_with(&bench.repo.path, words, &set, &[]));
    }
    assert!(everything(&state.path).is_empty(), "{:?}", everything(&state.path));
    assert!(everything(&home.path).is_empty(), "{:?}", everything(&home.path));
    ok(&wb_with(
        &bench.repo.path,
        &["start", "coder", "54", "--prompt"],
        &[("HOME", home.path.as_path())],
        &["XDG_STATE_HOME"],
    ));
    assert!(everything(&home.path).is_empty(), "{:?}", everything(&home.path));
}

// ---- WB-BUILD-27: the stamp's `round:` line holds the round of its first line, for every role ----

/// The first line of a posted stamp is `[stamp] <role> round <n>` and its line `round:` says `n`.
fn agree(posted: &str, role: &str, round: usize) {
    let (first, rest) = posted.split_once('\n').unwrap();
    assert_eq!(first, format!("[stamp] {} round {}", role, round), "{}", posted);
    assert!(
        rest.lines().any(|line| line == format!("round: {}", round)),
        "{}",
        posted
    );
}

#[test]
fn test_WB_BUILD_27_the_round_line_agrees_with_the_first_line_for_each_role_with_the_round_worked_out() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments(
        "issue",
        "54",
        &[
            "[stamp] planner round 1",
            "[stamp] tester round 1",
            "[stamp] tester round 2",
            "[stamp] reviewer round 1",
            "[stamp] reviewer round 2",
        ],
    );
    // Since #236 each start's own stamp is a commit on the plan's ref and counts: the fix answers the review of round 3.
    for (role, round) in [
        ("planner", 2),
        ("tester", 3),
        ("coder", 1),
        ("reviewer", 3),
        ("fixer", 3),
    ] {
        ok(&bench.start(true, &["start", role, "54"]));
        agree(&bench.posted("issue", "54").unwrap(), role, round);
    }
}

#[test]
fn test_WB_BUILD_27_the_round_line_agrees_with_the_first_line_for_a_build_with_a_round_given() {
    let bench = bench();
    ok(&bench.start(true, &["start", "coder", "54", "--round", "1"]));
    agree(&bench.posted("issue", "54").unwrap(), "coder", 1);
    let run = bench.prompt(&["coder", "54", "--round", "1", "--stamp"]);
    ok(&run);
    assert!(
        text(&run.stdout).lines().any(|line| line == "round: 1"),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_BUILD_27_the_round_line_agrees_with_the_first_line_for_a_review_of_a_change_with_no_issue() {
    let bench = bench();
    bench.comments("change", "174", &["[stamp] reviewer round 1"]);
    ok(&bench.start(true, &["start", "reviewer", "--change", "174"]));
    agree(&bench.posted("change", "174").unwrap(), "reviewer", 2);
}

// ---- WB-PROMPT-81: `--stamp` holds the round for every role, where there is one ----

#[test]
fn test_WB_PROMPT_81_a_stamp_keeps_change_empty_for_a_role_whose_text_has_no_change() {
    let bench = bench();
    let run = bench.prompt(&["coder", "54", "--round", "1", "--change", "9", "--stamp"]);
    ok(&run);
    let out = text(&run.stdout);
    assert!(
        out.lines().any(|line| line == "change:") && out.lines().any(|line| line == "round: 1"),
        "{}",
        out
    );
}

#[test]
fn test_WB_PROMPT_81_a_stamp_of_the_build_without_a_round_leaves_it_empty_and_runs_no_pattern() {
    let bench = bench();
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    let run = bench.prompt(&["coder", "54", "--stamp"]);
    ok(&run);
    assert!(
        text(&run.stdout).lines().any(|line| line == "round:"),
        "{}",
        text(&run.stdout)
    );
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("comments")),
        "{:?}",
        bench.calls()
    );
}

// ---- WB-BUILD-14 to 16 and WB-MON-8: the review starts only on a change whose CI is green (#127) ----

impl Bench {
    /// A stand-in `change_checks`: it logs the change it was run for, prints `said`, and ends with `status`.
    fn checks(&self, said: &str, status: i32) {
        let l = self.log.path.to_str().unwrap();
        script(
            &self.at("checks.sh"),
            &format!("echo \"checks $1\" >> {l}/calls\nprintf '%s' '{said}'\nexit {status}\n"),
        );
        self.set(
            "change_checks",
            &format!("change_checks: '{} {{change}}'", self.at("checks.sh").display()),
        );
    }

    fn checks_read(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|call| call.starts_with("checks "))
            .collect()
    }
}

#[test]
fn test_WB_BUILD_14_a_green_ci_starts_the_review_and_is_read_for_the_change_before_the_stamp_is_posted() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks("green\n", 0);
    ok(&bench.start(true, &["start", "reviewer", "54"]));
    let calls = bench.calls();
    let at = |call: &str| {
        calls
            .iter()
            .position(|one| one == call)
            .unwrap_or_else(|| panic!("{} not in {:?}", call, calls))
    };
    assert!(
        at("checks 174") < at("post issue 54") && at("post issue 54") < at("start"),
        "{:?}",
        calls
    );
}

#[test]
fn test_WB_BUILD_14_a_pending_ci_is_refused_with_1_saying_to_wait() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks("pending\n", 0);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["pending", "wait"]);
    assert_eq!(bench.checks_read(), ["checks 174"]);
}

#[test]
fn test_WB_BUILD_14_a_red_ci_is_refused_with_1_saying_it_goes_to_a_person_and_the_lists_or_stubs_may_be_wrong() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks("red\n", 0);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["red", "goes to a person", "lists or the stubs"]);
}

#[test]
fn test_WB_BUILD_14_a_review_of_a_change_with_no_issue_reads_the_ci_of_the_change_given() {
    let bench = bench();
    bench.checks("red\n", 0);
    let run = bench.start(true, &["start", "reviewer", "--change", "175"]);
    refused(&bench, &run, 1, &["red"]);
    assert_eq!(bench.checks_read(), ["checks 175"]);
}

#[test]
fn test_WB_BUILD_14_only_the_review_reads_the_ci() {
    let bench = bench();
    bench.checks("red\n", 0);
    ok(&bench.start(true, &["start", "coder", "54"]));
    assert!(bench.checks_read().is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_14_review_with_prompt_reads_no_ci() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks("red\n", 0);
    ok(&bench.start(true, &["start", "reviewer", "54", "--prompt"]));
    assert!(bench.checks_read().is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_15_a_word_other_than_green_red_or_pending_is_refused_naming_change_checks() {
    for said in ["", "passed\n", "GREEN\n", "green red\n", "green\ngreen\n", "greenish\n"] {
        let bench = bench();
        bench.changes("plan-54", &["174"]);
        bench.checks(said, 0);
        let run = bench.start(true, &["start", "reviewer", "54"]);
        refused(&bench, &run, 1, &["change_checks", "green, red or pending"]);
    }
}

#[test]
fn test_WB_BUILD_15_a_check_that_ends_with_anything_but_0_is_refused_naming_change_checks_also_when_it_printed_green() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks("green\n", 3);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["change_checks", "ended with 3"]);
}

#[test]
fn test_WB_BUILD_15_a_word_with_spaces_or_a_line_end_around_it_is_read() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks(" green \r\n", 0);
    ok(&bench.start(true, &["start", "reviewer", "54"]));
    assert_eq!(bench.checks_read(), ["checks 174"]);
}

#[test]
fn test_WB_BUILD_16_with_no_change_checks_the_review_starts_and_says_the_ci_was_not_read() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    assert!(bench.started());
    assert!(
        text(&run.stderr).contains("the CI was not read"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_16_a_start_that_reads_the_ci_does_not_say_it_was_not_read() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks("green\n", 0);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    assert!(!text(&run.stderr).contains("was not read"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_MON_8_the_folder_of_a_review_holds_ci_with_the_word_printed() {
    for word in ["green", "red", "pending"] {
        let bench = bench();
        let state = folder_named("state");
        bench.changes("plan-54", &["174"]);
        bench.checks(&format!("{}\n", word), 0);
        let run = start_at(&bench, &state.path, true, &["start", "reviewer", "54"]);
        assert_eq!(
            code(&run),
            Some(if word == "green" { 0 } else { 1 }),
            "{}",
            text(&run.stderr)
        );
        let folder = only(&state.path);
        assert_eq!(read(&folder.join("ci")), format!("ci: {}\n", word));
        // The stamp that would have been posted is there too, whatever the outcome.
        assert!(folder.join("stamp").exists());
    }
}

#[test]
fn test_WB_MON_8_a_review_with_no_change_checks_leaves_ci_not_read_and_another_role_leaves_no_ci() {
    let bench = bench();
    let state = folder_named("state");
    bench.changes("plan-54", &["174"]);
    ok(&start_at(&bench, &state.path, true, &["start", "reviewer", "54"]));
    assert_eq!(read(&only(&state.path).join("ci")), "ci: not read\n");
    let other = folder_named("other");
    ok(&start_at(&bench, &other.path, true, &["start", "coder", "54"]));
    assert!(!only(&other.path).join("ci").exists());
}

#[test]
fn test_WB_MON_8_a_check_that_fails_leaves_ci_with_the_fault() {
    let bench = bench();
    let state = folder_named("state");
    bench.changes("plan-54", &["174"]);
    bench.checks("passed\n", 0);
    assert_eq!(
        code(&start_at(&bench, &state.path, true, &["start", "reviewer", "54"])),
        Some(1)
    );
    assert_eq!(read(&only(&state.path).join("ci")), "ci: unread\n");
}

#[test]
fn test_WB_MON_4_a_review_refused_at_the_ci_leaves_check_ci_and_status_1_in_outcome() {
    let bench = bench();
    let state = folder_named("state");
    bench.changes("plan-54", &["174"]);
    bench.checks("red\n", 0);
    assert_eq!(
        code(&start_at(&bench, &state.path, true, &["start", "reviewer", "54"])),
        Some(1)
    );
    let lines = lines_of(&only(&state.path), "outcome");
    assert_eq!(&lines[..3], ["outcome: refused", "check: ci", "status: 1"]);
    assert!(
        lines[3].starts_with("message: the CI of change 174 is red"),
        "{:?}",
        lines
    );
}

#[test]
fn test_WB_BUILD_14_a_review_refused_at_the_ci_makes_no_view() {
    let bench = bench();
    let state = folder_named("state");
    issue_file(&bench, "54", "[]");
    bench.changes("plan-54", &["174"]);
    bench.checks("red\n", 0);
    let run = start_at(&bench, &state.path, true, &["start", "reviewer", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    let folder = only(&state.path);
    assert!(
        !folder.join("view").exists() && !folder.join("back").exists(),
        "{:?}",
        everything(&folder)
    );
    assert!(!text(&run.stderr).contains("bubblewrap"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_BUILD_14_the_prompt_of_a_started_review_carries_nothing_of_the_ci() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.checks("green\n", 0);
    let printed = bench.start(true, &["start", "reviewer", "54", "--prompt"]);
    ok(&printed);
    ok(&bench.start(true, &["start", "reviewer", "54"]));
    assert_eq!(read(&bench.at("start.prompt")), text(&printed.stdout));
}

// ---- WB-BUILD-36 to 38: `wb start <role> <issue>` starts one role (#175) ----

#[test]
fn test_WB_BUILD_36_wb_start_build_does_what_wb_build_did_the_stamp_and_the_start() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    ok(&bench.start(true, &["start", "coder", "54"]));
    // The checks read the comments and the changes, then the stamp is posted, then the session starts.
    // What `wb` brings in for the session is read before the stamp is posted (#153); since #659 that is no comment of
    // the tracker, so `issue_comment_bodies` is not run.
    assert_eq!(bench.calls(), ["address 54", "post issue 54", "start"]);
    let posted = read(&bench.at("posted-issue-54"));
    assert!(posted.starts_with("[stamp] coder round 1\n"), "{}", posted);
    assert!(posted.contains("\nrole: coder\n"), "{}", posted);
}

#[test]
fn test_WB_BUILD_36_wb_start_build_makes_the_checks_it_made_and_a_fault_ends_it_before_the_stamp() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.set("classed", "classed: [src]");
    let run = bench.start(true, &["start", "coder", "54"]);
    refused(&bench, &run, 1, &["#65", "classed"]);
}

#[test]
fn test_WB_BUILD_36_wb_start_review_with_a_change_and_no_issue_works_as_before() {
    let bench = bench();
    ok(&bench.start(true, &["start", "reviewer", "--change", "178"]));
    assert!(bench.any_posted() && bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_37_the_old_form_ends_with_2_and_says_the_new_form_with_the_same_words() {
    let bench = bench();
    for (words, form) in [
        (&["coder", "54"][..], "use: wb start coder 54"),
        (&["planner", "54"], "use: wb start planner 54"),
        (
            &["tester", "54", "--runner", "stand-in"],
            "use: wb start tester 54 --runner stand-in",
        ),
        (&["reviewer", "--change", "178"], "use: wb start reviewer --change 178"),
        (&["coder", "a b", "it's"], "use: wb start coder 'a b' 'it'\\''s'"),
        (&["fixer", "54", "--prompt"], "use: wb start fixer 54 --prompt"),
    ] {
        let run = bench.start(true, words);
        refused(&bench, &run, 2, &[form]);
        assert_eq!(text(&run.stdout), "", "{:?}", words);
        // The program says the same, as a person meets it.
        let run = wb(&bench.repo.path, words, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", words, text(&run.stderr));
        assert!(text(&run.stderr).contains(form), "{:?}: {}", words, text(&run.stderr));
        assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    }
}

#[test]
fn test_WB_BUILD_38_a_role_that_is_not_known_after_start_ends_with_2_and_names_the_roles() {
    let bench = bench();
    for words in [
        &["start", "nothing", "54"][..],
        &["start"],
        &["start", "--prompt"],
        &["start", "prompt", "54"],
    ] {
        let run = bench.start(true, words);
        refused(&bench, &run, 2, &["planner", "tester", "coder", "reviewer", "fixer"]);
        let run = wb(&bench.repo.path, words, "");
        assert_eq!(code(&run), Some(2), "{:?}: {}", words, text(&run.stderr));
        // The first line is the message of `wb start`; the usage follows it.
        let err = text(&run.stderr);
        let first = err.lines().next().unwrap();
        assert!(first.starts_with("wb start: "), "{:?}: {}", words, err);
        for role in ["planner", "tester", "coder", "reviewer", "fixer"] {
            assert!(first.contains(role), "{:?}: {}", words, err);
        }
        assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    }
}

// ---- WB-BUILD-28 and 29: the change is said, and from where (#162) ----

/// The lines of standard error that say a change: `wb start <role>: ` and then `issue ` or `change ` and a number.
fn change_lines(err: &str) -> Vec<&str> {
    err.lines()
        .filter(|line| line.contains(": change ") || line.contains(": plan "))
        .filter(|line| line.contains(", change ") || line.contains(": change "))
        .collect()
}

#[test]
fn test_WB_BUILD_28_a_review_says_the_issue_and_the_change_found_from_the_branch_once_before_the_checks() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let run = bench.start(true, &["start", "reviewer", "54", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    let said = err
        .find("plan 54, change 174 (from the branch plan-54)")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(said < err.find("will write the lines").unwrap_or(usize::MAX), "{}", err);
    assert!(said < err.find("will post").unwrap(), "{}", err);
    assert_eq!(change_lines(&err).len(), 1, "{}", err);
    assert!(!err.contains("the one open change"), "{}", err);
}

#[test]
fn test_WB_BUILD_28_a_change_given_is_said_as_given() {
    let bench = bench();
    let run = bench.start(true, &["start", "reviewer", "54", "--change", "178", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    let said = err
        .find("plan 54, change 178 (given)")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(said < err.find("will post").unwrap(), "{}", err);
    assert_eq!(change_lines(&err).len(), 1, "{}", err);
}

#[test]
fn test_WB_BUILD_28_a_fix_says_the_same() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    let run = bench.start(true, &["start", "fixer", "54"]);
    ok(&run);
    assert!(
        text(&run.stderr).contains("plan 54, change 174 (from the branch plan-54)"),
        "{}",
        text(&run.stderr)
    );
    let run = bench.start(true, &["start", "fixer", "54", "--change", "178"]);
    ok(&run);
    assert!(
        text(&run.stderr).contains("plan 54, change 178 (given)"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_28_wb_prompt_says_it_too_and_prints_the_prompt_alone_on_standard_output() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let run = bench.prompt(&["reviewer", "54"]);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("plan 54, change 174 (from the branch plan-54)"),
        "{}",
        text(&run.stderr)
    );
    let out = text(&run.stdout);
    assert!(!out.contains("(from the branch") && !out.contains("(given)"), "{}", out);
    let started = bench.start(true, &["start", "reviewer", "54"]);
    ok(&started);
    assert_eq!(out, read(&bench.at("start.prompt")));
}

#[test]
fn test_WB_BUILD_29_a_review_or_a_fix_with_no_issue_says_the_change_before_the_checks() {
    let bench = bench();
    let run = bench.start(true, &["start", "reviewer", "--change", "178", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    let said = err
        .find("wb start reviewer: change 178\n")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(said < err.find("will post").unwrap(), "{}", err);
    assert_eq!(change_lines(&err), ["wb start reviewer: change 178"], "{}", err);
    bench.comments("change", "178", &["[stamp] reviewer round 1"]);
    let run = bench.start(true, &["start", "fixer", "--change", "178", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    assert_eq!(change_lines(&err), ["wb start fixer: change 178"], "{}", err);
}

// ---- WB-PROMPT-85 and 86: the stamp says what ran (#336) ----

/// What git prints in the repository of the bench, as `wb` would read it.
fn git_out(bench: &Bench, args: &[&str]) -> String {
    let run = std::process::Command::new("git")
        .arg("-C")
        .arg(&bench.repo.path)
        .args(args)
        .env_clear()
        .envs(env())
        .output()
        .expect("git could not be started");
    text(&run.stdout)
}

/// The line that follows `model:` in a stamp.
fn after_model(stamp: &str) -> String {
    let lines: Vec<&str> = stamp.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with("model:"))
        .unwrap_or_else(|| panic!("no model: in {}", stamp));
    lines.get(at + 1).unwrap_or(&"").to_string()
}

#[test]
fn test_WB_PROMPT_85_the_stamp_has_ran_after_model_from_the_runner_s_model_line() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    let posted = bench.posted("issue", "54").unwrap();
    assert_eq!(after_model(&posted), "ran: a stand-in", "{}", posted);
    assert_eq!(
        posted.lines().filter(|line| line.starts_with("ran:")).count(),
        1,
        "{}",
        posted
    );
    // The signed commit on the plan's ref holds it.
    // The stamp, before the end of the session that `wb start` writes after it (#366).
    let message = git_out(&bench, &["log", "-1", "--format=%B", "refs/watchbill/plans/54^"]);
    assert_eq!(after_model(&message), "ran: a stand-in", "{}", message);
    // So does `wb prompt --stamp` for the runner, for every role.
    for (role, words) in [
        ("reviewer", vec!["reviewer", "54", "--change", "174", "--round", "2"]),
        ("tester", vec!["tester", "54", "--round", "1"]),
        ("planner", vec!["planner", "54", "--round", "1"]),
    ] {
        let mut args = words.clone();
        args.extend(["--runner", "stand-in", "--stamp"]);
        let stamp = bench.prompt(&args);
        ok(&stamp);
        assert_eq!(
            after_model(&text(&stamp.stdout)),
            "ran: a stand-in",
            "{}: {}",
            role,
            text(&stamp.stdout)
        );
    }
}

#[test]
fn test_WB_PROMPT_85_with_no_runner_or_one_the_file_does_not_name_ran_is_unknown() {
    let bench = bench();
    for extra in [vec![], vec!["--runner", "elsewhere"]] {
        let mut args = vec!["reviewer", "54", "--change", "174", "--round", "1", "--stamp"];
        args.extend(extra.iter());
        let stamp = bench.prompt(&args);
        ok(&stamp);
        assert_eq!(
            after_model(&text(&stamp.stdout)),
            "ran: unknown",
            "{:?}: {}",
            extra,
            text(&stamp.stdout)
        );
    }
}

#[test]
fn test_WB_PROMPT_85_the_planner_s_stamp_names_its_model_once_and_what_ran_once() {
    let bench = bench();
    ok(&bench.start(true, &["start", "planner", "54"]));
    let posted = bench.posted("issue", "54").unwrap();
    assert_eq!(
        posted
            .lines()
            .filter(|line| line.starts_with("model:"))
            .collect::<Vec<_>>(),
        ["model: claude-opus-5-5"],
        "{}",
        posted
    );
    assert_eq!(
        posted
            .lines()
            .filter(|line| line.starts_with("ran:"))
            .collect::<Vec<_>>(),
        ["ran: a stand-in"],
        "{}",
        posted
    );
    assert_eq!(after_model(&posted), "ran: a stand-in", "{}", posted);
}

#[test]
fn test_WB_PROMPT_85_a_model_line_a_stamp_cannot_hold_as_one_line_is_refused() {
    let bench = bench();
    bench.organisation(&org(&bench.log.path, Some("stand-in")).replacen(
        "model: a stand-in",
        "model: \"a stand-in\\nreach: none\"",
        1,
    ));
    let stamp = bench.prompt(&[
        "reviewer", "54", "--change", "174", "--round", "1", "--runner", "stand-in", "--stamp",
    ]);
    assert_eq!(code(&stamp), Some(1), "{}", text(&stamp.stderr));
    assert_eq!(text(&stamp.stdout), "");
    assert!(
        text(&stamp.stderr).contains("model") && text(&stamp.stderr).contains("one line"),
        "{}",
        text(&stamp.stderr)
    );
    bench.changes("plan-54", &["174"]);
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["one line"]);
}

#[test]
fn test_WB_PROMPT_85_wb_status_and_session_show_ran() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    ok(&bench.start(true, &["start", "reviewer", "54"]));
    // The stamp, before the end of the session that `wb start` writes after it (#366).
    let commit = git_out(&bench, &["rev-parse", "refs/watchbill/plans/54^"])
        .trim()
        .to_string();

    let status = wb(&bench.repo.path, &["status", "54"], "");
    let out = text(&status.stdout);
    let line = out
        .lines()
        .find(|line| line.contains("[stamp] reviewer round 1"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(
        line.contains("signed by") && line.ends_with("ran: a stand-in"),
        "{}",
        line
    );

    let session = wb(&bench.repo.path, &["status", "--session", &commit], "");
    assert_eq!(code(&session), Some(0), "{}", text(&session.stderr));
    assert!(
        text(&session.stdout).lines().any(|line| line == "  ran: a stand-in"),
        "{}",
        text(&session.stdout)
    );
}

/// The lines of standard error that say the stamp's model and what the runner runs differ.
fn differs_lines(err: &str) -> Vec<String> {
    err.lines()
        .filter(|line| line.contains("the runner 'stand-in' runs"))
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_PROMPT_86_where_ran_differs_from_model_one_line_says_so_before_the_session() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let run = bench.start(true, &["start", "reviewer", "54", "-v"]);
    ok(&run);
    let err = text(&run.stderr);
    let (model, _) = table("reviewer");
    let said = differs_lines(&err);
    assert_eq!(said.len(), 1, "{}", err);
    assert!(
        said[0].starts_with("wb start reviewer: ") && said[0].contains(&model) && said[0].contains("a stand-in"),
        "{}",
        said[0]
    );
    assert!(
        err.find(&said[0]).unwrap() < err.find("wb start reviewer: starts reviewer").unwrap(),
        "{}",
        err
    );
    // The planner too: its model is its runner's `planner` model, and what ran is the runner's `model` line.
    let run = bench.start(true, &["start", "planner", "54", "-v"]);
    ok(&run);
    let said = differs_lines(&text(&run.stderr));
    assert!(
        said.len() == 1 && said[0].contains("claude-opus-5-5") && said[0].contains("a stand-in"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_PROMPT_86_where_ran_is_the_model_nothing_is_said_of_it() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    let (model, _) = table("reviewer");
    bench.organisation(&org(&bench.log.path, Some("stand-in")).replacen(
        "model: a stand-in",
        &format!("model: {}", model),
        1,
    ));
    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    assert_eq!(
        after_model(&bench.posted("issue", "54").unwrap()),
        format!("ran: {}", model)
    );
    assert_eq!(
        differs_lines(&text(&run.stderr)),
        Vec::<String>::new(),
        "{}",
        text(&run.stderr)
    );
}

// ---- #388: the resources of a session (WB-BUILD-291, 294, 299, 301; WB-RES-6, 8) ----

/// The resources of the organisation's file of these tests: two local, one of them exclusive, and one shared.
const RESOURCES: &str = "resources:
  gpu-a:
    kind: local
    exclusive: true
  board-b:
    kind: local
  rig-c:
    kind: shared
";

/// The organisation's file of the bench with `resources` (a block of the file, or nothing) and, where given, the
/// line `uses: <uses>` on the runner `stand-in`.
fn org_with(bench: &Bench, resources: &str, uses: Option<&str>) -> String {
    let mut file = org(&bench.log.path, Some("stand-in"));
    if let Some(uses) = uses {
        assert!(file.contains("    reach: []\n"));
        file = file.replacen("    reach: []\n", &format!("    reach: []\n    uses: {}\n", uses), 1);
    }
    format!("{}{}", file, resources)
}

/// The plan's file of 54 with no requirement and `resources: <list>`, on the plan's ref, accepted there.
fn plan_with_resources(bench: &Bench, list: &str) {
    let file = format!("{}resources: {}\n", BARE_ISSUE.replace("{issue}", "54"), list);
    file_on_ref(&bench.repo.path, "54", &file);
    let run = wb(&bench.repo.path, &["accept", "--no-commit", "--", "54"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
}

/// `resources` of `watchbill.yml`, for the reviewer alone.
fn role_resources(bench: &Bench, list: &str) {
    bench.set("resources", &format!("resources:\n  reviewer: {}", list));
}

/// The lines of `text` that start with `prefix`.
fn starting(text: &str, prefix: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with(prefix))
        .map(str::to_string)
        .collect()
}

/// The line that follows the line `reach:` in a stamp.
fn after_reach(stamp: &str) -> String {
    let lines: Vec<&str> = stamp.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with("reach:"))
        .unwrap_or_else(|| panic!("no reach: in {}", stamp));
    lines.get(at + 1).unwrap_or(&"").to_string()
}

#[test]
fn test_WB_BUILD_291_the_runner_s_uses_the_role_s_and_the_plan_s_resources_are_taken_together_each_once() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, Some("[rig-c, gpu-a]")));
    role_resources(&bench, "[board-b, gpu-a]");
    plan_with_resources(&bench, "[rig-c, board-b]");

    let run = bench.start(true, &["start", "reviewer", "54"]);

    ok(&run);
    let posted = bench.posted("issue", "54").unwrap();
    // One line, after `reach:`, each name once, in the order of the names.
    assert_eq!(
        starting(&posted, "resources:"),
        ["resources: board-b gpu-a rig-c"],
        "{}",
        posted
    );
    assert_eq!(after_reach(&posted), "resources: board-b gpu-a rig-c", "{}", posted);
    // The signed stamp on the plan's ref holds it, before the end of the session that `wb start` writes after it (#366).
    let message = git_out(&bench, &["log", "-1", "--format=%B", "refs/watchbill/plans/54^"]);
    assert_eq!(after_reach(&message), "resources: board-b gpu-a rig-c", "{}", message);
}

#[test]
fn test_WB_BUILD_301_a_shared_resource_is_named_on_the_stamp() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, None));
    plan_with_resources(&bench, "[rig-c]");

    ok(&bench.start(true, &["start", "reviewer", "54"]));

    let posted = bench.posted("issue", "54").unwrap();
    assert_eq!(starting(&posted, "resources:"), ["resources: rig-c"], "{}", posted);
    assert_eq!(after_reach(&posted), "resources: rig-c", "{}", posted);
}

#[test]
fn test_WB_BUILD_301_where_the_session_takes_no_resource_the_stamp_has_no_line_of_them() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    // The organisation names resources, and neither the runner, the role nor the plan takes one.
    bench.organisation(&org_with(&bench, RESOURCES, None));

    ok(&bench.start(true, &["start", "reviewer", "54"]));

    let posted = bench.posted("issue", "54").unwrap();
    assert!(starting(&posted, "resources").is_empty(), "{}", posted);
}

/// A start refused with 1 as a limit that names `probe-x` and each of `place`, with nothing posted or started.
fn refused_unknown(bench: &Bench, place: &[&str]) {
    let run = bench.start(true, &["start", "reviewer", "54"]);
    let mut named = vec!["limit:", "probe-x"];
    named.extend(place);
    refused(bench, &run, 1, &named);
}

#[test]
fn test_WB_BUILD_294_a_runner_s_uses_that_names_no_resource_of_the_organisation_s_file_is_refused_as_a_limit() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, Some("[gpu-a, probe-x]")));
    refused_unknown(&bench, &["organisation's file", "stand-in", "uses"]);
}

#[test]
fn test_WB_BUILD_294_a_role_s_resources_that_names_no_resource_of_the_organisation_s_file_is_refused_as_a_limit() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, None));
    role_resources(&bench, "[probe-x]");
    refused_unknown(&bench, &["watchbill.yml", "resources", "reviewer"]);
}

#[test]
fn test_WB_BUILD_294_a_plan_s_resources_that_names_no_resource_of_the_organisation_s_file_is_refused_as_a_limit() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, None));
    plan_with_resources(&bench, "[board-b, probe-x]");
    refused_unknown(&bench, &["the plan's file", "resources"]);
}

#[test]
fn test_WB_BUILD_294_where_the_organisation_s_file_names_no_resource_every_name_is_refused() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, "", Some("[probe-x]")));
    refused_unknown(&bench, &["organisation's file", "stand-in", "uses"]);
}

#[test]
fn test_WB_RES_6_a_name_written_twice_in_a_role_s_resources_is_refused_naming_the_place() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, None));
    role_resources(&bench, "[gpu-a, board-b, gpu-a]");
    let run = bench.start(true, &["start", "reviewer", "54"]);
    refused(&bench, &run, 1, &["resources.reviewer", "gpu-a"]);
}

#[test]
fn test_WB_RES_6_a_role_s_resources_of_names_of_the_organisation_s_file_is_taken() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, None));
    role_resources(&bench, "[gpu-a]");
    ok(&bench.start(true, &["start", "reviewer", "54"]));
    let posted = bench.posted("issue", "54").unwrap();
    assert_eq!(starting(&posted, "resources:"), ["resources: gpu-a"], "{}", posted);
}

#[test]
fn test_WB_RES_36_a_name_of_a_role_s_resources_not_named_as_a_plan_is_refused_naming_the_place() {
    // A space and a line break are refused as names; an empty name and a number are refused by the loader, as no text.
    for (list, words) in [
        ("['gpu a']", "is not a name"),
        ("[\"gpu\\na\"]", "is not a name"),
        ("['']", "a text is expected"),
        ("[1]", "a text is expected"),
    ] {
        let bench = bench();
        bench.changes("plan-54", &["174"]);
        bench.organisation(&org_with(&bench, RESOURCES, None));
        role_resources(&bench, list);
        let run = bench.start(true, &["start", "reviewer", "54"]);
        refused(&bench, &run, 1, &["resources.reviewer.0", words]);
    }
}

/// `wb start reviewer 54 -n` for change 174, round 1.
fn dry_review(bench: &Bench) -> Output {
    bench.start(
        true,
        &["start", "reviewer", "54", "-n", "--change", "174", "--round", "1"],
    )
}

#[test]
fn test_WB_RES_8_with_no_resources_anywhere_the_start_and_the_dry_start_say_nothing_of_them() {
    // No key of them anywhere.
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    issue_file(&bench, "54", "[]");
    says_nothing_of_resources(&bench);
    // Each key there, and naming none.
    let bench = self::bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, "resources: {}\n", Some("[]")));
    bench.set("resources", "resources: {}");
    plan_with_resources(&bench, "[]");
    says_nothing_of_resources(&bench);
}

/// A dry start and a start of the reviewer of 54 that end with 0 and say no word of a resource, in what they print,
/// in the stamp posted and in the stamp on the plan's ref.
fn says_nothing_of_resources(bench: &Bench) {
    let dry = dry_review(bench);
    ok(&dry);
    let said = format!("{}{}", text(&dry.stdout), text(&dry.stderr));
    assert!(!said.contains("resource"), "{}", said);

    let run = bench.start(true, &["start", "reviewer", "54"]);
    ok(&run);
    let said = format!("{}{}", text(&run.stdout), text(&run.stderr));
    assert!(!said.contains("resource"), "{}", said);
    let posted = bench.posted("issue", "54").unwrap();
    assert!(!posted.contains("resource"), "{}", posted);
    let message = git_out(bench, &["log", "-1", "--format=%B", "refs/watchbill/plans/54^"]);
    assert!(!message.contains("resource"), "{}", message);
}

#[test]
fn test_WB_BUILD_299_a_dry_start_names_each_resource_one_to_a_line_after_the_runner_in_the_order_of_their_names() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, Some("[rig-c, gpu-a]")));
    role_resources(&bench, "[board-b, gpu-a]");
    plan_with_resources(&bench, "[rig-c, board-b]");

    let run = dry_review(&bench);

    ok(&run);
    let out = text(&run.stdout);
    let lines: Vec<&str> = out.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with("runner: "))
        .unwrap_or_else(|| panic!("no runner: in {}", out));
    assert_eq!(
        lines.get(at + 1..at + 4),
        Some(&["resource: board-b", "resource: gpu-a", "resource: rig-c"][..]),
        "{}",
        out
    );
    assert_eq!(starting(&out, "resource").len(), 3, "{}", out);
    // It writes nothing: no stamp, no session.
    assert!(!bench.any_posted(), "{:?}", bench.calls());
    assert!(!bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_294_a_dry_start_says_a_name_the_organisation_s_file_does_not_name_as_blocked() {
    let bench = bench();
    bench.changes("plan-54", &["174"]);
    bench.organisation(&org_with(&bench, RESOURCES, Some("[probe-x]")));

    let run = dry_review(&bench);

    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    let blocked = starting(&text(&run.stdout), "blocked: ");
    assert!(
        blocked
            .iter()
            .any(|line| line.contains("limit:") && line.contains("probe-x") && line.contains("uses")),
        "{}",
        text(&run.stdout)
    );
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

// ---- #650: a start with no person present, `--unattended` ----

/// `.watchbill/signers` of the default branch with Ada's line holding `roles`, in place of the bench's `accept,start`;
/// the plan's branch brought along, and checked out again.
fn listed_as(bench: &Bench, roles: &str) {
    let path = &bench.repo.path;
    git(path, &["checkout", "-q", "main"]);
    put(path, ".watchbill/signers", &ada_line_with(path, roles));
    git(path, &["add", "--", ".watchbill/signers"]);
    git(path, &["commit", "-q", "-m", "The project's keys"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(path, &["checkout", "-q", "plan-54"]);
    git(path, &["merge", "-q", "--ff-only", "main"]);
}

/// The refs of the bench's repository, one line to each.
fn refs_of(bench: &Bench) -> String {
    git_text(&bench.repo.path, &["for-each-ref"]).unwrap_or_default()
}

/// A start used wrongly: it ends with 2, and writes nothing: no line of a start in its state folder, no ref moved,
/// nothing posted and nothing started.
fn used_writing_nothing(bench: &Bench, terminal: bool, args: &[&str]) -> Output {
    let state = folder_named("state");
    let before = refs_of(bench);
    let run = start_in(&bench.repo.path, &bench.org, terminal, Some(&state.path), args);
    assert_eq!(code(&run), Some(2), "{:?}: {}", args, text(&run.stderr));
    let written: Vec<_> = fs::read_dir(&state.path).unwrap().collect();
    assert!(written.is_empty(), "{:?}: {:?}", args, written);
    assert_eq!(refs_of(bench), before, "{:?}", args);
    assert!(
        !bench.any_posted() && !bench.started(),
        "{:?}: {:?}",
        args,
        bench.calls()
    );
    run
}

/// The first line a run said on standard error.
fn first_said(run: &Output) -> String {
    text(&run.stderr).lines().next().unwrap_or_default().to_string()
}

#[test]
fn test_WB_BUILD_401_with_unattended_and_no_terminal_the_session_starts() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");

    // The planner: no gate of #651 refuses it (issue 54 has no plan's file, which refuses every other role).
    let run = bench.start(false, &["start", "planner", "54", "--unattended"]);

    ok(&run);
    assert!(bench.started(), "{:?}", bench.calls());
    let err = text(&run.stderr);
    assert!(!err.contains("#65") && !err.contains("not a terminal"), "{}", err);
}

#[test]
fn test_WB_BUILD_401_with_unattended_the_other_checks_are_made_in_their_order_and_the_first_fault_ends_it() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    bench.changes("plan-54", &["174"]);
    bench.set("classed", "classed: [src]");
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    // The rule, then the class, then the runner's `start`, as WB-BUILD-4 says; the terminal is not one of them.
    let words = ["start", "fixer", "54", "--runner", "idle", "--unattended"];
    refused(
        &bench,
        &bench.start(false, &words),
        1,
        &["the fixer follows the reviewer"],
    );
    bench.comments("issue", "54", &["[stamp] reviewer round 1"]);
    refused(&bench, &bench.start(false, &words), 1, &["#65", "classed"]);
    bench.set("classed", "classed: []");
    refused(&bench, &bench.start(false, &words), 1, &["idle", "--prompt"]);

    // Past them the fixer meets the gates of #651 (WB-BUILD-417, WB-BUILD-418), and every role of issue 54 the end of
    // its reviewer round 1, which has none (WB-BUILD-415): the planner of another issue, which no gate refuses, starts.
    refused(
        &bench,
        &bench.start(false, &["start", "fixer", "54", "--unattended"]),
        1,
        &["change_to_an_existing_test"],
    );
    issue_ref(&bench.repo.path, "55");
    ok(&bench.start(false, &["start", "planner", "55", "--unattended"]));

    assert!(bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_402_with_no_terminal_and_no_unattended_it_is_refused_with_1_naming_65_and_unattended() {
    let bench = bench();

    let run = bench.start(false, &["start", "coder", "54"]);

    refused(&bench, &run, 1, &["terminal", "#65", "--unattended"]);
}

#[test]
fn test_WB_BUILD_403_an_unattended_start_runs_the_session_with_no_terminal_and_ends_with_0_for_0_and_1_otherwise() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");

    // The planner, which no gate of #651 refuses; each start of its own issue, as a session that failed is a gate
    // (WB-BUILD-415) for the next unattended start of its plan.
    let run = bench.start(false, &["start", "planner", "54", "--unattended"]);

    ok(&run);
    // In the foreground: what the session wrote is there when the start ends.
    assert_eq!(read(&bench.at("start.count")).trim(), "3");
    for (status, issue) in [(1, "55"), (3, "56")] {
        bench.ends_with("start", status);
        issue_ref(&bench.repo.path, issue);
        let run = bench.start(false, &["start", "planner", issue, "--unattended"]);
        assert_eq!(code(&run), Some(1), "{}: {}", status, text(&run.stderr));
    }
    assert_eq!(bench.calls().iter().filter(|call| *call == "start").count(), 3);
}

#[test]
fn test_WB_BUILD_404_the_stamp_of_an_unattended_start_ends_with_started_unattended_and_any_other_with_started_person() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    ok(&bench.start(true, &["start", "coder", "54"]));
    let person = bench.posted("issue", "54").expect("nothing was posted on issue 54");
    // The planner, which no gate of #651 refuses.
    ok(&bench.start(false, &["start", "planner", "54", "--unattended"]));
    let unattended = bench.posted("issue", "54").expect("nothing was posted on issue 54");

    for (copy, word) in [(person, "person"), (unattended, "unattended")] {
        // The copy ends with the line that names the stamp's commit (#240); the line `started:` is the stamp's last.
        let lines: Vec<&str> = copy.lines().collect();
        let commit = lines
            .last()
            .and_then(|line| line.strip_prefix("commit: "))
            .unwrap_or_else(|| panic!("{}", copy));
        assert_eq!(
            lines.get(lines.len() - 2).copied(),
            Some(format!("started: {}", word).as_str()),
            "{}",
            copy
        );
        assert_eq!(
            lines.iter().filter(|line| line.starts_with("started:")).count(),
            1,
            "{}",
            copy
        );
        let message =
            git_text(&bench.repo.path, &["log", "-1", "--format=%B", commit]).expect("the stamp's commit is there");
        assert_eq!(
            message.lines().last(),
            Some(format!("started: {}", word).as_str()),
            "{}",
            message
        );
    }
}

#[test]
fn test_WB_BUILD_411_an_unattended_start_with_a_key_listed_with_unattended_alone_leaves_a_ref_that_reads() {
    // The review of #749, f4: the set-up the README gives a machine of CI, a key with `unattended` and no `start`, run
    // end to end. Every record of the session is signed with `unattended`, so the plan's ref reads.
    let bench = bench();
    listed_as(&bench, "accept,unattended");

    // The planner, which no gate of #651 refuses.
    ok(&bench.start(false, &["start", "planner", "54", "--unattended"]));

    let status = wb(&bench.repo.path, &["status", "54"], "");
    let out = text(&status.stdout);
    assert!(
        !out.contains("without the role") && !out.starts_with("Not read"),
        "{}{}",
        out,
        text(&status.stderr)
    );
    let line = out
        .lines()
        .find(|line| line.starts_with("  planner round 1"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("unattended"), "{}", out);
    let log = wb(&bench.repo.path, &["log", "54"], "");
    assert!(
        text(&log.stdout).contains("Started: unattended"),
        "{}",
        text(&log.stdout)
    );
}

#[test]
fn test_WB_BUILD_405_an_unattended_start_whose_key_the_list_holds_with_start_alone_is_refused_with_1_naming_the_key_and_unattended(
) {
    // The bench's list holds Ada's key with `accept` and `start`.
    let bench = bench();
    let key = test_public(&bench.repo.path, "ada");
    let before = refs_of(&bench);

    for terminal in [false, true] {
        let run = bench.start(terminal, &["start", "coder", "54", "--unattended", "-v"]);
        refused(&bench, &run, 1, &[key.as_str(), "unattended"]);
        assert!(!text(&run.stderr).contains("is not known"), "{}", text(&run.stderr));
    }

    assert_eq!(refs_of(&bench), before);
}

#[test]
fn test_WB_BUILD_406_a_start_whose_key_the_list_holds_with_unattended_and_not_start_is_refused_with_1_naming_the_key_and_start(
) {
    let bench = bench();
    listed_as(&bench, "accept,unattended");
    let key = test_public(&bench.repo.path, "ada");
    let before = refs_of(&bench);

    let run = bench.start(true, &["start", "coder", "54"]);

    refused(&bench, &run, 1, &[key.as_str(), "without the role start"]);
    assert_eq!(refs_of(&bench), before);
}

#[test]
fn test_WB_BUILD_407_unattended_with_a_guard_s_flag_ends_with_2_before_any_other_check_naming_the_flag() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    // A fault of the rule table, which ends a start with 1: the flag is said before it.
    bench.comments("issue", "54", &["[stamp] coder round 1"]);
    for flag in ["--ignore-local", "--ignore-kept"] {
        for words in [
            vec!["start", "fixer", "54", "--unattended", flag],
            vec!["start", "fixer", "54", flag, "--unattended"],
            vec!["start", "fixer", "54", "-n", "--unattended", flag],
        ] {
            for terminal in [false, true] {
                let run = used_writing_nothing(&bench, terminal, &words);
                let first = first_said(&run);
                assert!(
                    first.contains(flag) && first.contains("guard") && first.contains("person"),
                    "{:?}: {}",
                    words,
                    text(&run.stderr)
                );
                assert_eq!(text(&run.stdout), "", "{:?}", words);
            }
        }
    }
}

#[test]
fn test_WB_BUILD_408_unattended_with_prompt_stamp_parts_show_origin_or_take_back_ends_with_2_writing_nothing() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    for flag in ["--prompt", "--stamp", "--parts", "--show-origin", "--take-back"] {
        for words in [
            ["start", "coder", "54", "--unattended", flag],
            ["start", "coder", "54", flag, "--unattended"],
        ] {
            let run = used_writing_nothing(&bench, false, &words);
            let first = first_said(&run);
            assert!(
                first.contains(flag) && first.contains("--unattended") && !first.contains("is not known"),
                "{:?}: {}",
                words,
                text(&run.stderr)
            );
            assert_eq!(text(&run.stdout), "", "{:?}", words);
        }
    }
}

#[test]
fn test_WB_BUILD_409_a_dry_unattended_start_with_no_terminal_says_no_reason_of_the_terminal_and_ends_with_0() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    bench.changes("plan-54", &["174"]);
    // Issue 54 with its plan's file: a reviewer with none is refused by a gate of #651 (WB-BUILD-418).
    issue_file(&bench, "54", "[]");
    let words = ["start", "reviewer", "54", "-n", "--change", "174", "--round", "1"];

    let mut unattended = words.to_vec();
    unattended.push("--unattended");
    let run = bench.start(false, &unattended);

    let said = format!("{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), Some(0), "{}", said);
    assert!(!said.contains("terminal") && !said.contains("#65"), "{}", said);
    // Without `--unattended`, the same dry run with no terminal says the terminal.
    let run = bench.start(false, &words);
    let said = format!("{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), Some(1), "{}", said);
    assert!(said.contains("terminal"), "{}", said);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

// ---- #651: a role with no plan's file, with no person present ----

/// Whether a line of `said` that starts with `prefix` holds `limit:` and each of `words`.
fn a_limit_line_holds(said: &str, prefix: &str, words: &[&str]) -> bool {
    said.lines()
        .any(|line| line.starts_with(prefix) && line.contains("limit:") && words.iter().all(|word| line.contains(word)))
}

#[test]
fn test_WB_BUILD_418_an_unattended_role_with_no_plan_s_file_is_refused_with_1_naming_change_under_watchbill_folder() {
    // Issue 54 has no plan's file, and `classed: []` lets a start with none go ahead at a terminal (WB-BUILD-20).
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    bench.changes("plan-54", &["174"]);
    bench.comments("change", "174", &["[stamp] reviewer round 1"]);
    for words in [
        &["start", "reviewer", "--change", "174", "--unattended"][..],
        &["start", "reviewer", "54", "--change", "174", "--unattended"],
        &["start", "fixer", "--change", "174", "--unattended"],
        &["start", "coder", "54", "--unattended"],
    ] {
        let run = bench.start(false, words);
        let role = words[1];
        refused(&bench, &run, 1, &["change_under_watchbill_folder"]);
        assert!(
            a_limit_line_holds(
                &text(&run.stderr),
                &format!("wb start {}:", role),
                &["change_under_watchbill_folder"]
            ),
            "{:?}: {}",
            words,
            text(&run.stderr)
        );
    }
}

#[test]
fn test_WB_BUILD_418_the_planner_with_no_plan_s_file_is_outside_change_under_watchbill_folder() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    bench.changes("plan-54", &["174"]);
    // The reviewer of the same issue is refused for it: the planner alone is outside it.
    let reviewer = bench.start(
        false,
        &["start", "reviewer", "54", "--change", "174", "-n", "--unattended"],
    );
    assert_eq!(code(&reviewer), Some(1), "{}", text(&reviewer.stdout));
    assert!(
        a_limit_line_holds(&text(&reviewer.stdout), "blocked: ", &["change_under_watchbill_folder"]),
        "{}",
        text(&reviewer.stdout)
    );

    let run = bench.start(false, &["start", "planner", "54", "--unattended"]);

    ok(&run);
    let said = format!("{}{}", text(&run.stdout), text(&run.stderr));
    assert!(!said.contains("change_under_watchbill_folder"), "{}", said);
    assert!(bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_416_a_dry_unattended_fixer_of_a_change_with_no_plan_lists_both_keys_each_on_a_line_of_its_own() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    bench.comments("change", "174", &["[stamp] reviewer round 1"]);

    let run = bench.start(false, &["start", "fixer", "--change", "174", "-n", "--unattended"]);

    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", out, text(&run.stderr));
    let blocked: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("blocked: limit: "))
        .collect();
    let tests: Vec<_> = blocked
        .iter()
        .filter(|line| line.contains("change_to_an_existing_test"))
        .collect();
    let folder: Vec<_> = blocked
        .iter()
        .filter(|line| line.contains("change_under_watchbill_folder"))
        .collect();
    assert_eq!((tests.len(), folder.len()), (1, 1), "{}", out);
    assert_ne!(tests[0], folder[0], "{}", out);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

// ---- #788: a runner's own unattended start ----

/// The bench's organisation's file with `unattended` for `stand-in`: the stand-in `unattended.sh`, which writes `start`
/// to the calls, its first three words to `unattended.words`, one to a line, and its fourth to `unattended.prompt`.
fn with_unattended(bench: &Bench) {
    let l = bench.log.path.to_str().unwrap();
    script(
        &bench.at("unattended.sh"),
        &format!(
            "echo start >> {l}/calls\nprintf '%s\\n' \"$1\" \"$2\" \"$3\" > {l}/unattended.words\nprintf '%s' \"$4\" > {l}/unattended.prompt\nexit $(cat {l}/start.status 2>/dev/null || echo 0)\n"
        ),
    );
    let line = format!(
        "    unattended: ['{}/unattended.sh', '-p', '--model={{model}}', '{{effort}}', '{{prompt}}']\n",
        l
    );
    let file = org(&bench.log.path, Some("stand-in"));
    let given = format!(
        "    unattended: ['{}/start.sh', '--model={{model}}', '{{effort}}', '{{prompt}}']\n",
        l
    );
    assert!(file.contains(&given), "{}", file);
    let file = file.replace(&given, &line);
    assert!(file.contains("unattended.sh"), "{}", file);
    bench.organisation(&file);
}

/// The bench's organisation's file with no `unattended` for `stand-in`: `ORG` with that line taken out.
fn without_unattended(bench: &Bench) {
    let file = org(&bench.log.path, Some("stand-in"));
    let line = format!(
        "    unattended: ['{}/start.sh', '--model={{model}}', '{{effort}}', '{{prompt}}']\n",
        bench.log.path.to_str().unwrap()
    );
    assert!(file.contains(&line), "{}", file);
    bench.organisation(&file.replace(&line, ""));
}

/// The words of WB-BUILD-447 for the runner `stand-in` of the bench.
fn no_unattended(bench: &Bench) -> String {
    format!(
        "the runner 'stand-in' has no unattended start: a session with no person would wait at its prompt; add 'unattended' to it in {}",
        bench.org.display()
    )
}

#[test]
fn test_WB_BUILD_446_with_unattended_the_runner_s_unattended_is_run_with_its_placeholders_filled() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    with_unattended(&bench);

    // The planner, which no gate of #651 refuses; it runs with the model and effort its runner is cleared with.
    let run = bench.start(false, &["start", "planner", "54", "--unattended"]);

    ok(&run);
    assert_eq!(
        fs::read_to_string(bench.at("unattended.words")).unwrap_or_default(),
        "-p\n--model=claude-opus-5-5\nhigh\n",
        "{:?}",
        bench.calls()
    );
    assert!(
        !fs::read_to_string(bench.at("unattended.prompt"))
            .unwrap_or_default()
            .is_empty(),
        "no prompt was given"
    );
    // The runner's `start` is not run.
    assert!(!bench.at("start.model").exists(), "start was run");
    assert_eq!(bench.calls().iter().filter(|call| *call == "start").count(), 1);
}

#[test]
fn test_WB_BUILD_446_at_a_terminal_start_is_run_whether_the_runner_has_unattended_or_not() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    with_unattended(&bench);

    let run = bench.start(true, &["start", "planner", "54"]);

    ok(&run);
    assert_eq!(read(&bench.at("start.model")), "--model=claude-opus-5-5");
    assert_eq!(read(&bench.at("start.effort")), "high");
    assert!(!bench.at("unattended.words").exists(), "unattended was run");

    // A runner with no `unattended` starts at a terminal as before: it is refused for `--unattended` alone.
    let plain = self::bench();
    without_unattended(&plain);
    issue_ref(&plain.repo.path, "55");
    let run = plain.start(true, &["start", "planner", "55"]);
    ok(&run);
    assert!(plain.started(), "{:?}", plain.calls());
    assert!(
        !text(&run.stderr).contains("no unattended start"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_447_unattended_on_a_runner_with_no_unattended_is_refused_with_1_as_a_limit_writing_nothing() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    without_unattended(&bench);
    let state = folder_named("state");
    let refs = || {
        git_text(
            &bench.repo.path,
            &["for-each-ref", "--format=%(refname) %(objectname)", "refs/"],
        )
    };
    let before = refs();

    let run = start_at(&bench, &state.path, false, &["start", "planner", "54", "--unattended"]);

    let words = no_unattended(&bench);
    refused_at(&bench, &run, &state.path, "start", &words);
    let err = text(&run.stderr);
    assert!(
        err.lines()
            .any(|line| line == format!("wb start planner: limit: {}", words)),
        "{}",
        err
    );
    // No stamp is made on any ref, and no view is made below the state folder.
    assert!(before.is_some() && before == refs(), "{:?} {:?}", before, refs());
    let views = state.path.join("watchbill/views");
    assert!(
        !views.exists() || fs::read_dir(&views).unwrap().next().is_none(),
        "{:?}",
        views
    );
    assert!(bench.posted("issue", "54").is_none());
}

#[test]
fn test_WB_BUILD_448_a_dry_unattended_start_on_a_runner_with_no_unattended_lists_it_as_a_limit() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    without_unattended(&bench);

    let run = bench.start(false, &["start", "planner", "54", "-n", "--unattended"]);

    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", out, text(&run.stderr));
    let line = format!("blocked: limit: {}", no_unattended(&bench));
    assert_eq!(out.lines().filter(|said| *said == line).count(), 1, "{}", out);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());

    // At a terminal it is not listed; and with `unattended` it is not listed either.
    let run = bench.start(true, &["start", "planner", "54", "-n"]);
    assert!(
        !text(&run.stdout).contains("no unattended start"),
        "{}",
        text(&run.stdout)
    );
    with_unattended(&bench);
    let run = bench.start(false, &["start", "planner", "54", "-n", "--unattended"]);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(
        !text(&run.stdout).contains("no unattended start"),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_BUILD_446_a_refusal_of_the_filled_unattended_names_unattended_not_start() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    with_unattended(&bench);
    // `unattended` names a program that is not there; `start` names one that is.
    let file = read(&bench.org).replace("/unattended.sh", "/no-such-program");
    assert!(
        file.contains("/no-such-program") && file.contains("/start.sh"),
        "{}",
        file
    );
    bench.organisation(&file);

    let run = bench.start(false, &["start", "planner", "54", "--unattended"]);

    refused(
        &bench,
        &run,
        1,
        &[
            "no-such-program",
            "is not there",
            "change `unattended` of the runner 'stand-in'",
        ],
    );
    assert!(!text(&run.stderr).contains("change `start`"), "{}", text(&run.stderr));

    // With -n the same refusal is listed, naming `unattended`.
    let run = bench.start(false, &["start", "planner", "54", "-n", "--unattended"]);
    let out = text(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", out, text(&run.stderr));
    assert!(
        out.lines().any(|line| line.starts_with("blocked: limit: ")
            && line.contains("change `unattended` of the runner 'stand-in'")),
        "{}",
        out
    );
    assert!(!out.contains("change `start`"), "{}", out);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());

    // At a terminal `start` is run, and `unattended` is not looked at.
    let run = bench.start(true, &["start", "planner", "54"]);
    ok(&run);
}

// ---- #766: a word that names no plan ----

/// The text of the job of each test here.
const JOB: &str = "The brakes hold the train on a slope of 4 %.\n";

/// The refusal of WB-BUILD-464 after `limit: `: the words of `wb plan show` for a plan that is not there.
fn no_plan(word: &str) -> String {
    format!("there is no plan {}. wb plan list lists the plans.", word)
}

/// The refusal of WB-BUILD-465 after `limit: `, where the word is a job of the plan that `wb plan list` prints as `plan`.
fn job_of_plan(word: &str, plan: &str) -> String {
    format!(
        "there is no plan {}; it is a job of plan {}. wb plan list lists the plans.",
        word, plan
    )
}

/// The hash git gives the text as a blob: the hash of the job of it.
fn job_hash(bench: &Bench, job: &str) -> String {
    let run = git_with(&bench.repo.path, &["hash-object", "--stdin"], &[], job.as_bytes());
    assert!(run.status.success(), "{}", text(&run.stderr));
    text(&run.stdout).trim().to_string()
}

/// A plan of one job whose first commit holds no name, as another clone could write it: `wb plan list` prints its first
/// 12 hex digits. Its hash.
fn plan_with_no_name(bench: &Bench, job: &str) -> String {
    let path = &bench.repo.path;
    let made = |args: &[&str], input: &str| -> String {
        let run = git_with(path, args, &[], input.as_bytes());
        assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
        text(&run.stdout).trim().to_string()
    };
    let hash = made(&["hash-object", "-w", "--stdin"], job);
    let jobs = made(&["mktree"], &format!("100644 blob {}\t{}\n", hash, hash));
    let tree = made(&["mktree"], &format!("040000 tree {}\tjobs\n", jobs));
    let message = format!("plan add new\n\njob {}\n\nSource: none\nLevel: public\n", hash);
    let plan = made(&["commit-tree", "-S", &tree, "-F", "-"], &message);
    git(path, &["update-ref", &format!("refs/watchbill/plans/{}", plan), &plan]);
    plan
}

/// What `wb plan list` prints, one plan to an item.
fn listed_plans(bench: &Bench) -> Vec<String> {
    let run = wb(&bench.repo.path, &["plan", "list"], "");
    ok(&run);
    text(&run.stdout).lines().map(str::to_string).collect()
}

/// Runs `wb start` with `args`, which must end with 1, run no pattern and no session, move no ref and write nothing in
/// the state folder. What it said.
fn ends_with_1_doing_nothing(bench: &Bench, args: &[&str]) -> Output {
    let state = folder_named("state");
    let refs = refs_of(bench);
    let calls = bench.calls();
    let run = start_at(bench, &state.path, true, args);
    let said = format!("{:?}: {}{}", args, text(&run.stdout), text(&run.stderr));
    assert_eq!(code(&run), Some(1), "{}", said);
    assert_eq!(bench.calls(), calls, "a pattern was run: {}", said);
    assert_eq!(refs_of(bench), refs, "a ref was written: {}", said);
    assert_eq!(
        everything(&state.path),
        Vec::<PathBuf>::new(),
        "the state folder was written: {}",
        said
    );
    run
}

/// A start with `args` is refused with `why` as its one line, and does nothing.
fn refused_as(bench: &Bench, args: &[&str], why: &str) {
    let run = ends_with_1_doing_nothing(bench, args);
    assert_eq!(text(&run.stdout), "", "{:?}", args);
    assert_eq!(
        text(&run.stderr),
        format!("wb start {}: limit: {} Nothing written.\n", args[1], why),
        "{:?}",
        args
    );
}

/// The dry run with `args` lists `why` on a line `blocked: limit: ` and does nothing.
fn blocked_as(bench: &Bench, args: &[&str], why: &str) {
    let run = ends_with_1_doing_nothing(bench, args);
    let out = text(&run.stdout);
    let wanted = format!("blocked: limit: {}", why);
    assert_eq!(
        out.lines().filter(|line| line.starts_with(&wanted)).count(),
        1,
        "{:?}: {}{}",
        args,
        out,
        text(&run.stderr)
    );
    assert!(!text(&run.stderr).contains("round 1"), "{}", text(&run.stderr));
}

/// The JSON form of the dry run with `args` holds `why` once, under the check `prompt`, and does nothing.
fn blocked_in_json_as(bench: &Bench, args: &[&str], why: &str) {
    let run = ends_with_1_doing_nothing(bench, args);
    let out = text(&run.stdout);
    let lines = json::lines(&out);
    assert_eq!(lines.len(), 1, "{:?}: {}", args, out);
    let found: Vec<&json::Json> = lines[0]
        .at("blocked")
        .as_array()
        .expect("blocked is a list")
        .iter()
        .filter(|check| check.at("check").as_str() == Some("prompt"))
        .collect();
    assert_eq!(found.len(), 1, "{:?}: {}", args, out);
    assert_eq!(found[0].at("refusal").as_str(), Some("limit"), "{}", out);
    assert!(found[0].at("flag").is_null(), "{}", out);
    let words = found[0].at("words").as_str().unwrap_or_default();
    assert!(words.starts_with(why), "{:?}: {}", args, out);
    assert!(lines[0].at("round").is_null(), "{}", out);
}

const EVERY_ROLE: [&str; 5] = ["planner", "tester", "coder", "reviewer", "fixer"];

#[test]
fn test_WB_BUILD_464_a_word_that_names_no_plan_is_refused_for_every_role_before_a_round_a_pattern_or_a_write() {
    let bench = bench_with_no_plan();
    plan_named(&bench.repo.path, "fixed-round", JOB);
    let whole = "179f74aab48a216ed43b7ef520123456789abcde";

    for role in EVERY_ROLE {
        // A name, what looks like a prefix of a hash, and the number of an issue, with its branch there or not.
        for word in ["11-keys", "179f74aab48a", "179f74aab48a216ed43b7ef52", "54", "999999"] {
            refused_as(&bench, &["start", role, word], &no_plan(word));
        }
        // A whole hash is shown by its first 12 hex digits, as `wb plan show` shows it.
        refused_as(&bench, &["start", role, whole], &no_plan(&whole[..12]));
    }
    // The words are those of `wb plan show`.
    let shown = wb(&bench.repo.path, &["plan", "show", "11-keys"], "");
    assert_eq!(
        text(&shown.stderr),
        format!("wb plan show: limit: {} Nothing written.\n", no_plan("11-keys"))
    );
}

#[test]
fn test_WB_BUILD_464_a_word_that_names_no_plan_is_refused_in_every_form_of_wb_start() {
    let bench = bench_with_no_plan();

    for role in ["planner", "coder"] {
        for form in [
            &["--prompt", "--runner", "stand-in"][..],
            &["--stamp", "--runner", "stand-in"],
            &["--parts", "--runner", "stand-in"],
            &["--take-back"],
            &["--unattended"],
            &["--round", "2"],
            &["--prompt", "--runner", "stand-in", "--round", "2"],
        ] {
            for word in ["11-keys", "54"] {
                let mut args = vec!["start", role, word];
                args.extend_from_slice(form);
                refused_as(&bench, &args, &no_plan(word));
            }
        }
        refused_as(&bench, &["start", role, "--plan", "11-keys"], &no_plan("11-keys"));
    }
}

#[test]
fn test_WB_BUILD_464_a_dry_run_lists_the_word_that_names_no_plan_as_blocked_and_runs_no_pattern() {
    let bench = bench_with_no_plan();

    for role in EVERY_ROLE {
        for word in ["11-keys", "179f74aab48a", "54"] {
            blocked_as(&bench, &["start", role, word, "-n"], &no_plan(word));
            blocked_as(&bench, &["start", role, word, "-n", "--unattended"], &no_plan(word));
        }
    }
}

#[test]
fn test_WB_BUILD_464_the_json_form_says_the_word_that_names_no_plan_under_the_check_prompt() {
    let bench = bench_with_no_plan();

    for role in EVERY_ROLE {
        for word in ["11-keys", "54"] {
            blocked_in_json_as(&bench, &["start", role, word, "-n", "--format", "json"], &no_plan(word));
        }
    }
}

#[test]
fn test_WB_BUILD_464_a_plan_by_its_name_its_hash_or_a_prefix_of_7_still_starts() {
    for by in ["name", "hash", "prefix"] {
        let bench = bench_with_no_plan();
        let plan = plan_named(&bench.repo.path, "fixed-round", JOB);
        let word = match by {
            "name" => "fixed-round",
            "hash" => &plan,
            _ => &plan[..7],
        };

        let run = bench.start(true, &["start", "planner", word]);

        ok(&run);
        assert!(bench.started(), "by its {}: {:?}", by, bench.calls());
    }
}

#[test]
fn test_WB_BUILD_465_the_hash_of_a_job_or_a_prefix_of_7_names_the_plan_as_wb_plan_list_prints_it() {
    let bench = bench_with_no_plan();
    plan_named(&bench.repo.path, "fixed-round", JOB);
    let other = "The doors close before the train moves.\n";
    let unnamed = plan_with_no_name(&bench, other);
    let mut plans = vec!["fixed-round".to_string(), unnamed[..12].to_string()];
    plans.sort();
    assert_eq!(listed_plans(&bench), plans);

    for (text, plan) in [(JOB, "fixed-round"), (other, &unnamed[..12])] {
        let job = job_hash(&bench, text);
        for role in EVERY_ROLE {
            for digits in [7, 12, 25] {
                refused_as(
                    &bench,
                    &["start", role, &job[..digits]],
                    &job_of_plan(&job[..digits], plan),
                );
            }
            refused_as(&bench, &["start", role, &job], &job_of_plan(&job[..12], plan));
        }
        refused_as(
            &bench,
            &["start", "coder", &job[..12], "--prompt"],
            &job_of_plan(&job[..12], plan),
        );
    }
}

#[test]
fn test_WB_BUILD_465_a_prefix_of_a_job_shorter_than_7_hex_digits_names_no_plan_in_the_refusal() {
    let bench = bench_with_no_plan();
    plan_named(&bench.repo.path, "fixed-round", JOB);
    let job = job_hash(&bench, JOB);

    for role in ["planner", "coder"] {
        refused_as(&bench, &["start", role, &job[..6]], &no_plan(&job[..6]));
    }
}

#[test]
fn test_WB_BUILD_465_a_dry_run_names_the_plan_of_the_job_in_the_text_and_in_the_json_form() {
    let bench = bench_with_no_plan();
    plan_named(&bench.repo.path, "fixed-round", JOB);
    let job = job_hash(&bench, JOB);
    let why = job_of_plan(&job[..12], "fixed-round");

    for role in ["planner", "coder"] {
        for word in [&job[..12], &job] {
            blocked_as(&bench, &["start", role, word, "-n"], &why);
            blocked_in_json_as(&bench, &["start", role, word, "-n", "--format", "json"], &why);
        }
    }
}

#[test]
fn test_WB_BUILD_465_a_job_of_a_plan_that_was_removed_names_no_plan_in_the_refusal() {
    let bench = bench_with_no_plan();
    plan_named(&bench.repo.path, "fixed-round", JOB);
    let job = job_hash(&bench, JOB);
    let removed = wb(&bench.repo.path, &["plan", "remove", "fixed-round"], "");
    ok(&removed);

    refused_as(&bench, &["start", "coder", &job[..12]], &no_plan(&job[..12]));
}

// ---- WB-VIEW-428 (#666): the program of a runner whose first word is `env` ----

/// The bench's organisation's file with `start` and `unattended` of `stand-in` each running the program given after
/// `env` and two variables, with the same words after it as `ORG` has.
fn after_env(bench: &Bench, start: &Path, unattended: &Path) {
    let mut file = org(&bench.log.path, Some("stand-in"));
    for (key, program) in [("start", start), ("unattended", unattended)] {
        let given = format!("    {}: ['{}/start.sh', ", key, bench.log.path.display());
        assert!(file.contains(&given), "{}", file);
        let words = format!(
            "    {}: ['env', 'WB_TEST_A=one', 'WB_TEST_B=two', '{}', ",
            key,
            program.display()
        );
        file = file.replace(&given, &words);
    }
    bench.organisation(&file);
}

/// A dry run ends with 1 and lists a limit that holds each of `named`; nothing is posted and nothing started.
fn blocked_dry(bench: &Bench, run: &Output, named: &[&str]) {
    let out = text(&run.stdout);
    assert_eq!(code(run), Some(1), "{}{}", out, text(&run.stderr));
    assert!(a_limit_line_holds(&out, "blocked: ", named), "{:?}: {}", named, out);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_VIEW_428_a_program_after_env_that_is_not_there_is_refused_with_1_before_anything_is_posted() {
    let bench = bench();
    let gone = bench.at("no-such-program");
    after_env(&bench, &gone, &bench.at("start.sh"));
    let named = [gone.to_str().unwrap(), "is not there", "change `start`"];

    for role in ["coder", "planner"] {
        blocked_dry(&bench, &bench.start(true, &["start", role, "54", "-n"]), &named);
        refused(&bench, &bench.start(true, &["start", role, "54"]), 1, &named);
    }
}

#[test]
fn test_WB_VIEW_428_a_program_after_env_outside_what_the_sandbox_holds_is_refused_with_1_before_anything_is_posted() {
    let bench = bench();
    let elsewhere = folder_named("elsewhere");
    let program = elsewhere.path.join("runner.sh");
    script(&program, "exit 0\n");
    after_env(&bench, &program, &bench.at("start.sh"));
    let named = [program.to_str().unwrap(), "outside what the sandbox holds"];

    for role in ["coder", "planner"] {
        blocked_dry(&bench, &bench.start(true, &["start", role, "54", "-n"]), &named);
        refused(&bench, &bench.start(true, &["start", role, "54"]), 1, &named);
    }
}

#[test]
fn test_WB_VIEW_428_with_unattended_the_program_after_env_is_that_of_unattended() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    let gone = bench.at("no-such-program");
    // The planner, which no gate of #651 refuses.
    let dry = ["start", "planner", "54", "-n", "--unattended"];
    let words = ["start", "planner", "54", "--unattended"];

    after_env(&bench, &bench.at("start.sh"), &gone);
    let named = [gone.to_str().unwrap(), "is not there", "change `unattended`"];
    blocked_dry(&bench, &bench.start(false, &dry), &named);
    refused(&bench, &bench.start(false, &words), 1, &named);

    // The program of `start` is not looked at.
    after_env(&bench, &gone, &bench.at("start.sh"));
    let run = bench.start(false, &dry);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    ok(&bench.start(false, &words));
    assert!(bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_VIEW_428_what_is_run_is_the_whole_list_and_the_variables_reach_the_session() {
    // A guard: it holds before the change too. It fails where the words before the program are taken out of what is run.
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    let l = bench.log.path.to_str().unwrap();
    for name in ["person.sh", "alone.sh"] {
        script(
            &bench.at(name),
            &format!(
                "echo start >> {l}/calls\nprintf '%s\\n' \"$WB_TEST_A\" \"$WB_TEST_B\" \"$#\" \"$1\" > {l}/{name}.said\nexit 0\n"
            ),
        );
    }
    after_env(&bench, &bench.at("person.sh"), &bench.at("alone.sh"));

    ok(&bench.start(true, &["start", "planner", "54"]));
    ok(&bench.start(false, &["start", "planner", "54", "--unattended"]));

    for name in ["person.sh.said", "alone.sh.said"] {
        assert_eq!(
            read(&bench.at(name)),
            "one\ntwo\n3\n--model=claude-opus-5-5\n",
            "{}",
            name
        );
    }
}

/// As `after_env`, with each program the one of the bench and `env` named by the path given, in `start` or in
/// `unattended` as `key` says; the other names `/usr/bin/env`.
fn with_env_at(bench: &Bench, key: &str, env: &Path) {
    after_env(bench, &bench.at("start.sh"), &bench.at("start.sh"));
    let file: String = read(&bench.org)
        .lines()
        .map(|line| {
            let env = if line.starts_with(&format!("    {}: ", key)) {
                env
            } else {
                Path::new("/usr/bin/env")
            };
            format!("{}\n", line.replace("['env', ", &format!("['{}', ", env.display())))
        })
        .collect();
    assert!(file.contains(env.to_str().unwrap()), "{}", file);
    bench.organisation(&file);
}

#[test]
fn test_WB_VIEW_428_env_named_by_a_path_that_is_not_there_is_refused_with_1_before_anything_is_posted() {
    let bench = bench();
    let gone = bench.at("env");
    with_env_at(&bench, "start", &gone);

    for role in ["coder", "planner"] {
        let run = bench.start(true, &["start", role, "54"]);
        refused(
            &bench,
            &run,
            1,
            &[gone.to_str().unwrap(), "is not there", "change `start`"],
        );
    }
}

#[test]
fn test_WB_VIEW_428_env_named_by_a_path_that_is_not_there_is_a_limit_of_the_dry_run_said_once() {
    let bench = bench();
    let gone = bench.at("env");
    let named = gone.to_str().unwrap();

    // With nothing but variables after it, `env` is the program itself.
    for alone in [false, true] {
        with_env_at(&bench, "start", &gone);
        if alone {
            let file: String = read(&bench.org)
                .lines()
                .map(|line| match line.starts_with("    start: ") {
                    true => format!("    start: ['{}', 'A=1']\n", named),
                    false => format!("{}\n", line),
                })
                .collect();
            bench.organisation(&file);
        }
        for role in ["coder", "planner"] {
            let run = bench.start(true, &["start", role, "54", "-n"]);
            blocked_dry(&bench, &run, &[named, "is not there", "change `start`"]);
            assert_eq!(text(&run.stdout).matches(named).count(), 1, "{}", text(&run.stdout));
        }
    }
}

#[test]
fn test_WB_VIEW_428_env_named_by_a_path_outside_what_the_sandbox_holds_is_refused_with_1_before_anything_is_posted() {
    let bench = bench();
    let elsewhere = folder_named("elsewhere");
    let env = elsewhere.path.join("env");
    script(&env, "exec /usr/bin/env \"$@\"\n");
    with_env_at(&bench, "start", &env);

    for role in ["coder", "planner"] {
        let run = bench.start(true, &["start", role, "54"]);
        refused(
            &bench,
            &run,
            1,
            &[env.to_str().unwrap(), "outside what the sandbox holds"],
        );
    }
}

#[test]
fn test_WB_VIEW_428_env_named_by_a_path_outside_what_the_sandbox_holds_is_a_limit_of_the_dry_run() {
    let bench = bench();
    let elsewhere = folder_named("elsewhere");
    let env = elsewhere.path.join("env");
    script(&env, "exec /usr/bin/env \"$@\"\n");
    with_env_at(&bench, "start", &env);

    for role in ["coder", "planner"] {
        let run = bench.start(true, &["start", role, "54", "-n"]);
        blocked_dry(&bench, &run, &[env.to_str().unwrap(), "outside what the sandbox holds"]);
    }
}

#[test]
fn test_WB_VIEW_428_with_unattended_env_named_by_a_path_is_that_of_unattended_and_one_that_is_there_passes() {
    let bench = bench();
    listed_as(&bench, "accept,start,unattended");
    let gone = bench.at("env");
    let dry = ["start", "planner", "54", "-n", "--unattended"];
    let words = ["start", "planner", "54", "--unattended"];

    with_env_at(&bench, "unattended", &gone);
    let named = [gone.to_str().unwrap(), "is not there", "change `unattended`"];
    blocked_dry(&bench, &bench.start(false, &dry), &named);
    refused(&bench, &bench.start(false, &words), 1, &named);

    // The `env` of `start` is not looked at, and `/usr/bin/env` passes.
    with_env_at(&bench, "start", &gone);
    let run = bench.start(false, &dry);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    ok(&bench.start(false, &words));
    assert!(bench.started(), "{:?}", bench.calls());
}
