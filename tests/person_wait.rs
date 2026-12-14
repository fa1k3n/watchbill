//! A plan that waits for a person from an answer that names `person` (WB-BUILD-451 to 455, WB-STATUS-439 to 444):
//! `wb start` refuses there, and what a person does after the answer ends the wait.
//!
//! `wb start` runs through `watchbill::start_on`, with an organisation's file of the test's own, as in
//! `tests/start_json.rs`; every other command is `wb` run as a process. No session asks the network: the
//! patterns of `watchbill.yml` and the runner are stand-ins that write a line to the log folder.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::json::{self, Json};
use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The name of the plan of every test.
const NAME: &str = "fixed-round";

const ROLES: [&str; 5] = ["planner", "tester", "coder", "reviewer", "fixer"];

const ORG: &str = "levels: [public, internal, confidential]
default: claude
runners:
  claude:
    tools: this machine
    model: Anthropic
    agreement: none
    up_to: internal
    planner:
      up_to: internal
      model: claude-opus-5-5
      effort: high
    start: ['{log}/session.sh', '{model}', '{effort}', '{prompt}']
    unattended: ['{log}/session.sh', '{model}', '{effort}', '{prompt}']
    reach: []
    binds: [{writable: '{log}'}]
";

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A repository set up by `wb init --yes` with the plan `fixed-round`: one job, read by a planner round 1, its plan's
/// file on its ref and not accepted, and its branch `plan-fixed-round`.
struct Bench {
    repo: Folder,
    log: Folder,
    org: Folder,
    home: Folder,
    state: Folder,
    origin: PathBuf,
    plan: String,
}

fn written() -> Bench {
    let repo = repository(Some("ssh://example.invalid/brakes/controller.git"));
    let origin = push_beside(&repo.path);
    let log = folder_named("log");
    let org = folder_named("org");
    let home = folder_named("home");
    let state = folder_named("state");
    let l = log.path.to_str().unwrap().to_string();
    for (name, body) in [
        ("post", "cat > /dev/null"),
        ("comments", "exit 0"),
        ("changes", "echo 7"),
        ("checks", "exit 0"),
        ("ctext", "echo \"The description of change $1.\""),
        ("cbodies", "exit 0"),
        ("session", "exit 0"),
        ("ssh", "exit 1"),
    ] {
        script(
            &log.path.join(format!("{}.sh", name)),
            &format!("echo \"{} $1\" >> {}/calls\n{}\n", name, l, body),
        );
    }
    // What `wb plan edit` opens: it adds a comment to the plan's file, which keeps its form.
    script(&log.path.join("editor.sh"), "echo '# a person was here' >> \"$1\"\n");
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    git(&repo.path, &["config", "core.sshCommand", &format!("{}/ssh.sh", l)]);
    git(&repo.path, &["config", "core.editor", &format!("{}/editor.sh", l)]);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml = read(&config(&repo.path));
    for line in [
        format!("issue_comment: '{}/post.sh {{issue}}'", l),
        format!("issue_comments: '{}/comments.sh {{issue}}'", l),
        format!("change_comment: '{}/post.sh {{change}}'", l),
        format!("change_comments: '{}/comments.sh {{change}}'", l),
        format!("change_of_branch: '{}/changes.sh {{branch}}'", l),
        format!("change_text: '{}/ctext.sh {{change}}'", l),
        format!("change_comment_bodies: '{}/cbodies.sh {{change}}'", l),
        "confidentiality: internal".to_string(),
    ] {
        yml.push_str(&format!("{}\n", line));
    }
    fs::write(config(&repo.path), yml).unwrap();
    put(&repo.path, "brake.c", "int brake(void) { return 1; }\n");
    git(&repo.path, &["add", "--", ".gitignore", ".watchbill", "brake.c"]);
    git(&repo.path, &["commit", "-q", "-m", "Watchbill"]);
    git(&repo.path, &["branch", "-M", "main"]);
    git(&repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo.path,
        &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"],
    );
    signing_as(&repo.path, "accept,start,answer,unattended");
    fs::write(org.path.join("organisation.yml"), ORG.replace("{log}", &l)).unwrap();
    let plan = plan_named(&repo.path, NAME, "The brakes hold the train on a slope of 4 %.");
    planner_read(&repo.path, &plan);
    file_on_ref(&repo.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    git(&repo.path, &["branch", &format!("plan-{}", NAME), "main"]);
    Bench {
        repo,
        log,
        org,
        home,
        state,
        origin,
        plan,
    }
}

/// As `written`, with the plan's file accepted.
fn accepted() -> Bench {
    let bench = written();
    bench.accept();
    bench
}

/// As `accepted`, with a round of the tester, the coder and the reviewer ended: every role has a round to start.
fn reviewed() -> Bench {
    let bench = accepted();
    for role in ["tester", "coder", "reviewer"] {
        bench.round(role, 1);
    }
    bench
}

/// As `reviewed`, the tester's q1 asked and handed to a person: the plan waits for a person.
fn waiting() -> Bench {
    let bench = reviewed();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    bench
}

impl Bench {
    fn accept(&self) {
        let run = wb(&self.repo.path, &["accept", NAME, "--no-commit"], "");
        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    }

    /// `wb plan edit`, with the plan's branch checked out, as it asks.
    fn edit(&self) {
        git(&self.repo.path, &["checkout", "-q", &format!("plan-{}", NAME)]);
        let run = wb(&self.repo.path, &["plan", "edit", &self.plan], "");
        git(&self.repo.path, &["checkout", "-q", "main"]);
        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        assert!(
            self.subjects().first().is_some_and(|first| first.starts_with("[edit] ")),
            "{:?}",
            self.subjects()
        );
    }

    fn record(&self, message: &str) {
        stamps_on_ref(&self.repo.path, &self.plan, &[message]);
    }

    /// A round's stamp, any lines after its first, and its end as `wb start` writes it for a session that committed
    /// nothing.
    fn stamp(&self, stamp: &str) {
        let head = git_text(&self.repo.path, &["rev-parse", "main"]).unwrap();
        session_on_ref(
            &self.repo.path,
            &self.plan,
            stamp,
            &format!("plan-{}", NAME),
            &format!("{}\nend: completed\nseconds: 0", head),
        );
    }

    /// A round's stamp of a person, and its end.
    fn round(&self, role: &str, round: u32) {
        self.stamp(&format!("[stamp] {} round {}", role, round));
    }

    /// The whole name of the asking role: the planner's questions name the plan alone.
    fn asker(&self, role: &str) -> String {
        if role == "planner" {
            self.plan.clone()
        } else {
            format!("{}.{}", self.plan, role)
        }
    }

    fn ask(&self, role: &str, n: u32) {
        self.record(&format!(
            "[questions] {} q{n}\n\nq{n}: An existing test is named for the old behaviour.\n<details>\n\n\
             1. (person) Change the plan's file.\n\n</details>\n",
            self.asker(role),
        ));
    }

    fn answer(&self, role: &str, n: u32, to: &str) {
        self.record(&format!("[answers] {} q{n}>{to}\n\nq{n}: 1\n", self.asker(role)));
    }

    /// The first lines of the commits of the plan's ref, newest first.
    fn subjects(&self) -> Vec<String> {
        let full = format!("refs/watchbill/plans/{}", self.plan);
        git_text(&self.repo.path, &["log", "--first-parent", "--format=%s", &full])
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// `wb start` with `args`, at a terminal: its status, standard output and standard error.
    fn start(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let organisation = self.org.path.join("organisation.yml");
        let mut all = vec!["start"];
        all.extend_from_slice(args);
        let all: Vec<std::ffi::OsString> = all.iter().map(std::ffi::OsString::from).collect();
        let machine = watchbill::Machine {
            organisation: &organisation,
            terminal: true,
            state: Some(&self.state.path),
            sandbox: Path::new(watchbill::view::BWRAP),
            home: Some(&self.home.path),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::start_on(&all, &self.repo.path, &machine, &mut out, &mut err);
        (Some(status), text(&out), text(&err))
    }

    fn sessions_run(&self) -> usize {
        fs::read_to_string(self.log.path.join("calls"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.starts_with("session "))
            .count()
    }

    /// What a refused start leaves as it was: the refs here and at `origin`, the files of the checkout, the folders of
    /// the views and the sessions, and what was posted or run.
    fn everything(&self) -> Vec<String> {
        let mut held = vec![
            git_text(&self.repo.path, &["for-each-ref"]).unwrap_or_default(),
            git_text(&self.origin, &["for-each-ref"]).unwrap_or_default(),
            git_text(&self.repo.path, &["status", "--porcelain", "--ignored", "-uall"]).unwrap_or_default(),
        ];
        for kind in ["views", "sessions"] {
            let folder = self.state.path.join("watchbill").join(kind);
            let mut names: Vec<String> = fs::read_dir(folder)
                .map(|found| {
                    found
                        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            held.push(names.join("\n"));
        }
        let calls = fs::read_to_string(self.log.path.join("calls")).unwrap_or_default();
        held.push(
            calls
                .lines()
                .filter(|line| line.starts_with("post ") || line.starts_with("session "))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        held
    }

    /// `wb status` with `args`: its standard output.
    fn status(&self, args: &[&str]) -> String {
        let mut all = vec!["status"];
        all.extend_from_slice(args);
        let run = wb(&self.repo.path, &all, "");
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        text(&run.stdout)
    }

    /// The line of the plan in the list of `wb status`.
    fn line(&self) -> String {
        let out = self.status(&[]);
        out.lines()
            .find(|line| line.starts_with('\t') && line.contains(&self.plan[..12]))
            .unwrap_or_else(|| panic!("{} is not listed: {}", NAME, out))
            .to_string()
    }

    /// Whether `wb status <plan>` says `waits for: person (<the question>)`.
    fn status_waits(&self, question: &str) -> bool {
        self.status(&[&self.plan])
            .contains(&format!("waits for: person ({})\n", question))
    }

    fn question(&self, role: &str, n: u32) -> String {
        format!("{}.q{}", self.asker(role), n)
    }

    /// The entry `waits` of `blocked` of `wb start <role> <plan> -n --format json`, if there is one.
    fn blocked_waits(&self, role: &str) -> Option<Json> {
        let (_, out, err) = self.start(&[role, NAME, "-n", "--format", "json"]);
        let lines = json::lines(&out);
        assert_eq!(lines.len(), 1, "{}{}", out, err);
        lines[0]
            .at("blocked")
            .as_array()
            .unwrap_or_else(|| panic!("blocked is no array: {}", out))
            .iter()
            .find(|entry| entry.at("check").as_str() == Some("waits"))
            .cloned()
    }
}

/// The words of the refusal, as the requirement gives them.
fn words(asking: &str, n: u32) -> String {
    format!(
        "{NAME} waits for you: {asking} q{n} asks to change the plan's file \
         (wb plan edit {NAME}, then wb accept {NAME})"
    )
}

/// `wb start <role>` refuses with 1 as the limit of the wait, and leaves everything as it was.
fn assert_refused(bench: &Bench, role: &str, more: &[&str], asking: &str, n: u32) {
    let before = bench.everything();
    let mut args = vec![role, NAME];
    args.extend_from_slice(more);

    let (status, out, err) = bench.start(&args);

    let line = format!("wb start {}: limit: {}\n", role, words(asking, n));
    assert!(err.contains(&line), "{}: {:?}\n{}{}", role, line, out, err);
    assert_eq!(status, Some(1), "{}: {}{}", role, out, err);
    assert_eq!(bench.everything(), before, "{}: {}{}", role, out, err);
}

// ---- WB-BUILD-451: every role is refused, before anything is posted or written ----

#[test]
fn test_WB_BUILD_451_start_of_the_planner_is_refused_while_the_plan_waits_for_a_person() {
    assert_refused(&waiting(), "planner", &[], "tester", 1);
}

#[test]
fn test_WB_BUILD_451_start_of_the_tester_is_refused_while_the_plan_waits_for_a_person() {
    assert_refused(&waiting(), "tester", &[], "tester", 1);
}

#[test]
fn test_WB_BUILD_451_start_of_the_coder_is_refused_while_the_plan_waits_for_a_person() {
    assert_refused(&waiting(), "coder", &[], "tester", 1);
}

#[test]
fn test_WB_BUILD_451_start_of_the_reviewer_is_refused_while_the_plan_waits_for_a_person() {
    assert_refused(&waiting(), "reviewer", &[], "tester", 1);
}

#[test]
fn test_WB_BUILD_451_start_of_the_fixer_is_refused_while_the_plan_waits_for_a_person() {
    assert_refused(&waiting(), "fixer", &[], "tester", 1);
}

#[test]
fn test_WB_BUILD_451_an_unattended_start_is_refused_while_the_plan_waits_for_a_person() {
    assert_refused(&waiting(), "reviewer", &["--unattended"], "tester", 1);
}

#[test]
fn test_WB_BUILD_451_the_refusal_names_the_role_that_asked_and_the_number_of_its_question() {
    for (asking, n) in [("coder", 2), ("planner", 3)] {
        let bench = reviewed();
        bench.ask(asking, n);
        bench.answer(asking, n, "person");

        assert_refused(&bench, "tester", &[], asking, n);
    }
}

// ---- WB-BUILD-452: a dry run lists the refusal ----

#[test]
fn test_WB_BUILD_452_a_dry_run_of_each_role_lists_the_wait_as_a_blocked_limit_and_ends_with_1() {
    let bench = waiting();
    let before = bench.everything();
    let line = format!("blocked: limit: {}", words("tester", 1));
    for role in ROLES {
        let (status, out, err) = bench.start(&[role, NAME, "-n"]);
        // At a terminal the text is wrapped by no one: a `blocked:` line is one line.
        assert!(out.lines().any(|said| said == line), "{}: {}{}", role, out, err);
        assert_eq!(status, Some(1), "{}: {}{}", role, out, err);
    }
    assert_eq!(bench.everything(), before);
}

#[test]
fn test_WB_BUILD_452_the_json_form_gives_the_check_waits_and_the_refusal_limit_in_format_1() {
    let bench = waiting();
    for role in ROLES {
        let (status, out, err) = bench.start(&[role, NAME, "-n", "--format", "json"]);

        let lines = json::lines(&out);
        assert_eq!(lines.len(), 1, "{}: {}{}", role, out, err);
        assert_eq!(lines[0].at("format").as_u64(), Some(1), "{}", out);
        assert_eq!(lines[0].at("would_start").as_bool(), Some(false), "{}", out);
        let entry = lines[0]
            .at("blocked")
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry.at("check").as_str() == Some("waits"))
            .unwrap_or_else(|| panic!("{}: no check waits: {}", role, out));
        assert_eq!(entry.at("refusal").as_str(), Some("limit"), "{}", out);
        assert!(entry.at("flag").is_null(), "{}", out);
        assert!(entry.at("gate").is_null(), "{}", out);
        assert_eq!(entry.at("words").as_str(), Some(words("tester", 1).as_str()), "{}", out);
        assert_eq!(status, Some(1), "{}: {}{}", role, out, err);
    }
}

// ---- WB-BUILD-453: the same rule as `wb status` ----

/// `wb status <plan>` and `wb start` agree on the tester's q1: both say the plan waits, or neither does.
fn assert_agree(bench: &Bench, waits: bool) {
    let question = bench.question("tester", 1);
    assert_eq!(
        bench.status_waits(&question),
        waits,
        "wb status: {}",
        bench.status(&[&bench.plan])
    );
    for role in ROLES {
        assert_eq!(bench.blocked_waits(role).is_some(), waits, "wb start {}", role);
    }
}

#[test]
fn test_WB_BUILD_453_with_no_answer_neither_status_nor_start_says_the_plan_waits() {
    let bench = reviewed();
    bench.ask("tester", 1);
    assert_agree(&bench, false);
}

#[test]
fn test_WB_BUILD_453_an_answer_that_names_a_role_refuses_no_start() {
    let bench = reviewed();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "tester");
    assert_agree(&bench, false);
}

#[test]
fn test_WB_BUILD_453_an_answer_that_names_person_makes_status_wait_and_start_refuse() {
    assert_agree(&waiting(), true);
}

#[test]
fn test_WB_BUILD_453_a_newer_answer_that_names_a_role_ends_the_refusal() {
    let bench = waiting();
    bench.ask("coder", 1);
    bench.answer("coder", 1, "coder");
    assert_agree(&bench, false);
    assert!(!bench.status_waits(&bench.question("coder", 1)));
}

#[test]
fn test_WB_BUILD_453_after_an_edit_neither_status_nor_start_says_the_plan_waits() {
    let bench = waiting();
    bench.edit();
    assert_agree(&bench, false);
}

#[test]
fn test_WB_BUILD_453_after_an_acceptance_neither_status_nor_start_says_the_plan_waits() {
    let bench = written();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    bench.accept();
    assert_agree(&bench, false);
}

#[test]
fn test_WB_BUILD_453_after_a_person_s_stamp_neither_status_nor_start_says_the_plan_waits() {
    let bench = waiting();
    bench.round("coder", 2);
    assert_agree(&bench, false);
}

#[test]
fn test_WB_BUILD_453_after_an_unattended_stamp_both_still_say_the_plan_waits() {
    let bench = waiting();
    bench.stamp("[stamp] coder round 2\nstarted: unattended");
    assert_agree(&bench, true);
}

#[test]
fn test_WB_BUILD_453_a_plan_that_is_done_refuses_no_start_for_a_wait() {
    let bench = waiting();
    git(&bench.repo.path, &["checkout", "-q", &format!("plan-{}", NAME)]);
    put(&bench.repo.path, "work.txt", "work\n");
    git(&bench.repo.path, &["add", "--", "work.txt"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "Work"]);
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    git(
        &bench.repo.path,
        &["merge", "-q", "--no-edit", &format!("plan-{}", NAME)],
    );
    git(&bench.repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert_agree(&bench, false);
}

#[test]
fn test_WB_BUILD_453_a_needs_person_alone_is_not_refused_as_a_wait_and_keeps_its_hint_and_its_gate() {
    let bench = accepted();
    bench.round("tester", 1);
    bench.record(&format!(
        "[needs_person] {}.tester\n\nThe test cannot be written.\n",
        bench.plan
    ));

    let said = bench.status(&[&bench.plan]);
    assert!(
        said.contains("waits for: person (The test cannot be written.)\n"),
        "{}",
        said
    );
    assert!(
        said.contains(&format!(
            "(use \"wb start coder {}\" to go on once a person has acted)",
            NAME
        )),
        "{}",
        said
    );
    for role in ROLES {
        assert!(bench.blocked_waits(role).is_none(), "{}", role);
    }

    // The reviewer: no other limit keeps it from starting with no person present.
    let (status, out, err) = bench.start(&["reviewer", NAME, "--unattended"]);
    assert_eq!(status, Some(1), "{}{}", out, err);
    let gate = format!(
        "wb start reviewer: limit: tester round 1 of plan {} ended with a needs_person that is not none",
        bench.plan
    );
    assert!(err.contains(&gate), "{}", err);
    assert!(!err.contains("waits for you"), "{}", err);
    assert_eq!(bench.sessions_run(), 0, "{}{}", out, err);
}

// ---- WB-BUILD-454: once a person has edited and accepted, the next role starts ----

#[test]
fn test_WB_BUILD_454_after_the_edit_and_the_new_acceptance_the_next_role_starts() {
    let bench = accepted();
    bench.round("tester", 1);
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    assert_refused(&bench, "coder", &[], "tester", 1);

    bench.edit();
    bench.accept();

    let (status, out, err) = bench.start(&["coder", NAME]);
    assert!(!err.contains("waits for you"), "{}", err);
    assert_eq!(status, Some(0), "{}{}", out, err);
    assert_eq!(bench.sessions_run(), 1, "{}{}", out, err);
    assert!(
        bench
            .subjects()
            .iter()
            .any(|first| first.starts_with("[stamp] coder round 1")),
        "{:?}",
        bench.subjects()
    );
}

// ---- WB-BUILD-455: what begins no session goes on as now ----

/// `wb start coder <plan> <flag>` ends the same with the plan waiting for a person as with the answer naming a role.
fn assert_goes_on(flag: &str) -> (Option<i32>, String, String) {
    let control = reviewed();
    control.ask("tester", 1);
    control.answer("tester", 1, "tester");
    let (expected, _, control_err) = control.start(&["coder", NAME, flag]);

    let bench = waiting();
    let (status, out, err) = bench.start(&["coder", NAME, flag]);

    assert!(!out.contains("limit: fixed-round waits for you"), "{}", out);
    assert!(!err.contains("waits for you"), "{}", err);
    assert_eq!(status, expected, "{}{}\ncontrol: {}", out, err, control_err);
    assert_eq!(bench.sessions_run(), 0);
    (status, out, err)
}

#[test]
fn test_WB_BUILD_455_take_back_goes_on_while_the_plan_waits_for_a_person() {
    assert_goes_on("--take-back");
}

#[test]
fn test_WB_BUILD_455_prompt_goes_on_while_the_plan_waits_for_a_person() {
    let (status, out, err) = assert_goes_on("--prompt");
    assert_eq!(status, Some(0), "{}{}", out, err);
    assert!(!out.is_empty(), "{}", err);
}

#[test]
fn test_WB_BUILD_455_stamp_goes_on_while_the_plan_waits_for_a_person() {
    let (status, out, err) = assert_goes_on("--stamp");
    assert_eq!(status, Some(0), "{}{}", out, err);
    assert!(!out.is_empty(), "{}", err);
}

#[test]
fn test_WB_BUILD_455_parts_goes_on_while_the_plan_waits_for_a_person() {
    let (status, out, err) = assert_goes_on("--parts");
    assert_eq!(status, Some(0), "{}{}", out, err);
    assert!(!out.is_empty(), "{}", err);
}

// ---- WB-STATUS-439 to 442: what ends the wait ----

/// Neither the plan's line nor `wb status <plan>` says the plan waits for a person for the tester's q1.
fn assert_ended(bench: &Bench) {
    let line = bench.line();
    assert!(!line.contains("waits for person ("), "{}", line);
    let said = bench.status(&[&bench.plan]);
    assert!(!said.contains("waits for person ("), "{}", said);
    assert!(!said.contains("waits for: person ("), "{}", said);
}

/// Both say it.
fn assert_waits(bench: &Bench) {
    let question = bench.question("tester", 1);
    let line = bench.line();
    assert!(line.contains(&format!("waits for person ({})", question)), "{}", line);
    assert!(
        bench.status_waits(&question),
        "{}",
        bench.status(&[&bench.plan])
    );
}

#[test]
fn test_WB_STATUS_439_an_edit_after_the_answer_ends_the_wait() {
    let bench = waiting();
    assert_waits(&bench);
    bench.edit();
    assert_ended(&bench);
}

#[test]
fn test_WB_STATUS_440_an_acceptance_on_the_commit_of_the_answer_ends_the_wait() {
    let bench = written();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    assert_waits(&bench);
    bench.accept();
    assert_ended(&bench);
}

#[test]
fn test_WB_STATUS_440_an_acceptance_on_a_later_commit_than_the_answer_ends_the_wait() {
    let bench = written();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    // A commit after the answer that ends no wait: the tag is on it, not on the answer's.
    bench.ask("tester", 2);
    bench.accept();
    assert_ended(&bench);
}

#[test]
fn test_WB_STATUS_441_a_person_s_stamp_of_any_role_ends_the_wait() {
    for role in ROLES {
        for started in ["\nstarted: person", ""] {
            let bench = waiting();
            bench.stamp(&format!("[stamp] {} round 2{}", role, started));
            let line = bench.line();
            assert!(!line.contains("waits for person ("), "{} {:?}: {}", role, started, line);
            assert!(
                !bench.status_waits(&bench.question("tester", 1)),
                "{} {:?}",
                role,
                started
            );
        }
    }
}

#[test]
fn test_WB_STATUS_441_an_unattended_stamp_does_not_end_the_wait() {
    for role in ROLES {
        let bench = waiting();
        bench.stamp(&format!("[stamp] {} round 2\nstarted: unattended", role));
        assert_waits(&bench);
    }
}

#[test]
fn test_WB_STATUS_442_an_edit_before_the_answer_leaves_the_wait() {
    let bench = accepted();
    bench.edit();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    assert_waits(&bench);
}

#[test]
fn test_WB_STATUS_442_an_acceptance_before_the_answer_leaves_the_wait() {
    let bench = accepted();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    assert_waits(&bench);
}

#[test]
fn test_WB_STATUS_442_a_stamp_before_the_answer_leaves_the_wait() {
    let bench = accepted();
    bench.ask("tester", 1);
    bench.round("coder", 1);
    bench.answer("tester", 1, "person");
    assert_waits(&bench);
}

#[test]
fn test_WB_STATUS_442_a_stamp_taken_back_leaves_the_wait() {
    let bench = waiting();
    bench.record("[stamp] coder round 2");
    bench.record("[revert] coder round 2");
    assert_waits(&bench);
}

#[test]
fn test_WB_STATUS_442_a_stamp_of_another_repository_leaves_the_wait() {
    let bench = waiting();
    // A base that is no commit of this repository: the commit counts for nothing (WB-STATUS-124).
    stamps_on_ref_as_given(
        &bench.repo.path,
        &bench.plan,
        &[&format!(
            "[stamp] coder round 2\nplan: {}\njob: none\nbase: 0123456789abcdef0123456789abcdef01234567\n",
            bench.plan
        )],
    );
    assert_waits(&bench);
}

#[test]
fn test_WB_STATUS_442_an_edit_of_another_repository_leaves_the_wait() {
    let bench = waiting();
    // As the stamp above: an `[edit]` whose base is no commit of this repository.
    stamps_on_ref_as_given(
        &bench.repo.path,
        &bench.plan,
        &[&format!(
            "[edit] {0}\nplan: {0}\njob: none\nbase: 0123456789abcdef0123456789abcdef01234567\n",
            bench.plan
        )],
    );
    assert_waits(&bench);
}

#[test]
fn test_WB_STATUS_442_an_acceptance_signed_by_a_key_that_is_not_in_the_signers_leaves_the_wait() {
    let bench = written();
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    bench.accept();
    // The tag `wb accept` made, made again with the key of someone `.watchbill/signers` does not name.
    let tag = acceptance_tags(&bench.repo.path, &bench.plan);
    let tag = tag.trim();
    let raw = git_text(&bench.repo.path, &["cat-file", "tag", tag]).unwrap();
    let message = raw.split_once("\n\n").unwrap().1;
    let message = message.split("-----BEGIN ").next().unwrap();
    let commit = git_text(&bench.repo.path, &["rev-parse", &format!("{}^{{commit}}", tag)]).unwrap();
    let eve = test_key(&bench.repo.path, "eve");
    let run = git_with(
        &bench.repo.path,
        &[
            "-c",
            &format!("user.signingkey={}", eve.display()),
            "tag",
            "-s",
            "-f",
            "--cleanup=verbatim",
            "-F",
            "-",
            tag.strip_prefix("refs/tags/").unwrap(),
            &commit,
        ],
        &[],
        message.as_bytes(),
    );
    assert!(run.status.success(), "{}", text(&run.stderr));
    assert_waits(&bench);
}

// ---- WB-STATUS-444: after the edit and the acceptance the line names the next round ----

#[test]
fn test_WB_STATUS_444_after_the_edit_and_the_acceptance_the_line_names_the_next_role_and_its_round() {
    let bench = accepted();
    bench.round("tester", 1);
    bench.ask("tester", 1);
    bench.answer("tester", 1, "person");
    let question = bench.question("tester", 1);
    assert!(bench.line().contains(&format!("waits for person ({})", question)));

    bench.edit();
    bench.accept();

    let line = bench.line();
    assert!(!line.contains("waits for person"), "{}", line);
    assert!(
        line.contains(&format!("next: coder round 1 (wb start coder {})", NAME)),
        "{}",
        line
    );
}
