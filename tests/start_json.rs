//! `wb start -n --format json` (#381): for one role or for every role of the rule table, whether it would start and why
//! not, as JSON lines of the form `start`, format 1. It starts nothing and writes nothing.
//!
//! `wb` runs in the test process, through `watchbill::start_on`, with an organisation's file of the test's own: the
//! runner `claude`, `reach: [api.anthropic.com:443]`, and the resource `gpu-0`, which the files of `tests/golden/start/`
//! name. The machine's own `/etc/watchbill/organisation.yml` is never read. The sandbox is a stand-in that makes none: a
//! dry run only asks whether it would work. Nothing asks the network: every pattern of `watchbill.yml` is a stand-in that
//! writes a line to the log folder when it is run, and a dry run runs none of them.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::json::{self, Json};
use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A repository set up by `wb init --yes`, with the patterns stand-ins, a log folder, the organisation's file in a folder
/// of its own, a home folder and the state folder.
struct Bench {
    repo: Folder,
    log: Folder,
    org: Folder,
    home: Folder,
    state: Folder,
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The organisation's file of the golden files: the runner `claude`, its program a stand-in in the log folder, which a
/// dry run never runs, its `reach` the one place, and the local resource `gpu-0`.
const ORG: &str = "levels: [public, internal, confidential]
default: claude
resources:
  gpu-0:
    kind: local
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
    reach: [api.anthropic.com:443]
    binds: [{writable: '{log}'}]
";

fn bench() -> Bench {
    let repo = repository(None);
    let log = folder_named("log");
    let org = folder_named("org");
    let home = folder_named("home");
    let state = folder_named("state");
    let l = log.path.to_str().unwrap();
    // Each stand-in says it was run: a dry run runs none of them.
    for (name, body) in [
        ("post", "cat > /dev/null"),
        ("comments", "exit 0"),
        ("changes", "echo 7"),
        ("checks", "exit 0"),
        ("ctext", "echo \"The description of change $1.\""),
        ("cbodies", "exit 0"),
        ("session", "exit 0"),
    ] {
        script(
            &log.path.join(format!("{}.sh", name)),
            &format!("echo \"{} $*\" >> {}/calls\n{}\n", name, l, body),
        );
    }
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml = read(&config(&repo.path));
    for line in [
        format!("issue_comment: '{}/post.sh issue {{issue}}'", l),
        format!("issue_comments: '{}/comments.sh issue {{issue}}'", l),
        format!("change_comment: '{}/post.sh change {{change}}'", l),
        format!("change_comments: '{}/comments.sh change {{change}}'", l),
        format!("change_of_branch: '{}/changes.sh {{branch}}'", l),
        format!("change_text: '{}/ctext.sh {{change}}'", l),
        format!("change_comment_bodies: '{}/cbodies.sh {{change}}'", l),
        "confidentiality: internal".to_string(),
        "resources:".to_string(),
        "  tester: [gpu-0]".to_string(),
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
    // Nothing that needs a signature counts without `.watchbill/signers` on the default branch (#323).
    signing_as(&repo.path, "accept,start");
    fs::write(org.path.join("organisation.yml"), ORG.replace("{log}", l)).unwrap();
    Bench {
        repo,
        log,
        org,
        home,
        state,
    }
}

impl Bench {
    fn organisation(&self) -> PathBuf {
        self.org.path.join("organisation.yml")
    }

    /// The stand-ins that were run, one to a line: none, for a dry run.
    fn calls(&self) -> String {
        fs::read_to_string(self.log.path.join("calls")).unwrap_or_default()
    }

    /// A plan of one job, as `wb plan -b <name>` writes it, read by a planner round 1, with its plan's file on its ref
    /// (#404) and the branch of the plan, `plan-<name>`: its hash. The file is not accepted.
    fn plan_written(&self, name: &str) -> String {
        let plan = plan_named(
            &self.repo.path,
            name,
            &format!("The brakes of {} hold the train on a slope of 4 %.", name),
        );
        planner_read(&self.repo.path, &plan);
        file_on_ref(&self.repo.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
        git(&self.repo.path, &["branch", &format!("plan-{}", name), "main"]);
        plan
    }

    /// The same, with the plan's file accepted.
    fn plan_accepted(&self, name: &str) -> String {
        let plan = self.plan_written(name);
        let run = wb(&self.repo.path, &["accept", "--no-commit", &plan], "");
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        plan
    }

    /// A view of the planner round 1 of `plan`, `<state>/watchbill/views/2000-01-01T000000Z-planner-<plan>`, made as
    /// `wb` makes one, with the paths a planner round cut off leaves uncommitted in it, and the session's folder as a
    /// start leaves it, with no `back`: the `wb` that ran it was ended. Its folder.
    fn kept_planner_view(&self, plan: &str) -> PathBuf {
        let name = format!("2000-01-01T000000Z-planner-{}", plan);
        let root = fs::canonicalize(&self.repo.path).unwrap();
        let below = self.state.path.join("watchbill").join("views");
        let made = watchbill::view::make(root.to_str().unwrap(), &["brake.c".to_string()], &below, &name).unwrap();
        for path in [
            format!(".watchbill/issue/{}.md", plan),
            format!(".watchbill/issue/{}.questions", plan),
            "notes.txt".to_string(),
        ] {
            put(&made.folder, &path, "left\n");
        }
        let session = self.state.path.join("watchbill").join("sessions").join(&name);
        fs::create_dir_all(&session).unwrap();
        fs::write(session.join("stamp"), "[stamp] planner round 1\nview: none\n").unwrap();
        fs::write(session.join("outcome"), "outcome: ended\nstatus: 0\nseconds: 5\n").unwrap();
        fs::write(
            session.join("folder"),
            format!(
                "folder: {}\nbase: {}\nhead: {}\nbranch: {}\nissue: {}\n",
                made.folder.display(),
                made.base,
                made.head,
                made.branch,
                plan
            ),
        )
        .unwrap();
        made.folder
    }

    /// Adds `line` to `watchbill.yml` and commits it: `wb` runs a pattern only while the file is as `HEAD` has it.
    fn with_line(&self, line: &str) {
        let mut yml = read(&config(&self.repo.path));
        yml.push_str(&format!("{}\n", line));
        fs::write(config(&self.repo.path), yml).unwrap();
        git(
            &self.repo.path,
            &[
                "commit",
                "-q",
                "-m",
                "A line of watchbill.yml",
                "--",
                ".watchbill/watchbill.yml",
            ],
        );
    }

    /// `wb start` with `args`, at a terminal, in the test process: its status, standard output and standard error.
    fn start(&self, args: &[&str]) -> (i32, String, String) {
        let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
        let sandbox = self.log.path.join("bwrap");
        script(
            &sandbox,
            "while [ $# -gt 0 ] && [ \"$1\" != -- ]; do shift; done\nshift\nexec \"$@\"\n",
        );
        let organisation = self.organisation();
        let machine = watchbill::Machine {
            organisation: &organisation,
            terminal: true,
            state: Some(&self.state.path),
            sandbox: &sandbox,
            home: Some(&self.home.path),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::start_on(&args, &self.repo.path, &machine, &mut out, &mut err);
        (status, text(&out), text(&err))
    }

    /// What `wb start <role> <plan> -n` says on its line `view:`, as text: the value the line of the JSON form gives as
    /// `"view"` where the role would start.
    fn view_said(&self, role: &str, plan: &str, more: &[&str]) -> String {
        let mut args = vec!["start", role, plan, "-n"];
        args.extend_from_slice(more);
        let (status, out, err) = self.start(&args);
        assert_eq!(status, 0, "{}{}", out, err);
        out.lines()
            .find_map(|line| line.strip_prefix("view: "))
            .unwrap_or_else(|| panic!("no line view: in {}", out))
            .to_string()
    }

    /// What a dry run must leave as it was: the refs, the branches, the checkout's files and what git says of them, the
    /// state folder, and the stand-ins run.
    fn everything(&self) -> [String; 6] {
        let git_text = |args: &[&str]| common::git_text(&self.repo.path, args).unwrap_or_default();
        [
            git_text(&["for-each-ref"]),
            git_text(&["branch", "-a", "-v"]),
            git_text(&["status", "--porcelain", "--ignored", "-uall"]),
            tree_text(&self.repo.path),
            tree_text(&self.state.path),
            self.calls(),
        ]
    }
}

/// Every file below `folder` (but `.git`), with its text, and every folder, one to a line, in order.
fn tree_text(folder: &Path) -> String {
    let mut found: Vec<String> = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(at) = open.pop() {
        let Ok(entries) = fs::read_dir(&at) else { continue };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|name| name == ".git") {
                continue;
            }
            let shown = path.strip_prefix(folder).unwrap().display().to_string();
            if path.is_dir() {
                found.push(format!("{}/", shown));
                open.push(path);
            } else {
                found.push(format!(
                    "{}: {}",
                    shown,
                    String::from_utf8_lossy(&fs::read(&path).unwrap_or_default())
                ));
            }
        }
    }
    found.sort();
    found.join("\n")
}

/// What the output holds that is not the same from one run to the next, each replaced by the word the golden files
/// give: the plan's hash by `<plan>`, the state folder by `<state>`, and, on the line of each role in `views`, the value
/// `wb start <role> <plan> -n` says on its line `view:` by `<view>`. Any other value stays and fails the comparison.
fn fixed_for_golden(bench: &Bench, out: &str, plan: &str, views: &[(&str, String)]) -> String {
    let state = bench.state.path.to_str().unwrap().to_string();
    let canonical = fs::canonicalize(&bench.state.path)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let mut fixed = String::new();
    for line in out.split_inclusive('\n') {
        let role = json::parse(line.trim_end())
            .ok()
            .and_then(|value| value.get("role").and_then(Json::as_str).map(str::to_string));
        let mut line = line.to_string();
        if let Some((_, view)) = views.iter().find(|(name, _)| Some(*name) == role.as_deref()) {
            line = line.replace(&format!("\"view\":\"{}\"", view), "\"view\":\"<view>\"");
        }
        fixed.push_str(&line);
    }
    fixed
        .replace(&canonical, "<state>")
        .replace(&state, "<state>")
        .replace(plan, "<plan>")
}

/// The lines of a JSON form, each a line of the form `start`, format 1.
fn start_lines(out: &str) -> Vec<Json> {
    let lines = json::lines(out);
    for line in &lines {
        assert_eq!(line.at("format").as_u64(), Some(1), "{}", out);
        assert_eq!(line.at("kind").as_str(), Some("start"), "{}", out);
    }
    lines
}

/// The check words of the entries of `blocked` of a line.
fn checks(line: &Json) -> Vec<&str> {
    line.at("blocked")
        .as_array()
        .unwrap_or_else(|| panic!("blocked is no array: {:?}", line))
        .iter()
        .map(|entry| entry.at("check").as_str().unwrap())
        .collect()
}

// ---- WB-BUILD-191: one role, one line ----

#[test]
fn test_WB_BUILD_191_a_role_that_would_start_is_one_line_with_would_start_true_its_runner_and_its_view() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    let view = bench.view_said("coder", &plan, &[]);

    let (status, out, err) = bench.start(&["start", "coder", &plan, "-n", "--format", "json"]);

    assert_eq!(status, 0, "{}{}", out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    let line = &lines[0];
    assert_eq!(line.at("role").as_str(), Some("coder"), "{}", out);
    assert_eq!(line.at("plan").as_str(), Some(plan.as_str()), "{}", out);
    assert_eq!(line.at("would_start").as_bool(), Some(true), "{}", out);
    assert!(checks(line).is_empty(), "{}", out);
    let runner = line.at("runner");
    assert_eq!(runner.at("name").as_str(), Some("claude"), "{}", out);
    assert_eq!(runner.at("model").as_str(), Some("claude-sonnet-5-5"), "{}", out);
    assert_eq!(runner.at("reach").strings(), vec!["api.anthropic.com:443"], "{}", out);
    assert_eq!(line.at("view").as_str(), Some(view.as_str()), "{}", out);
}

#[test]
fn test_WB_BUILD_191_a_role_that_is_blocked_is_one_line_with_would_start_false_and_each_check_with_its_refusal_and_flag(
) {
    let bench = bench();
    let plan = bench.plan_written("kept");
    bench.kept_planner_view(&plan);

    let (status, out, err) = bench.start(&["start", "tester", &plan, "-n", "--format", "json"]);

    // As the text of a dry run: 1 where a check does not hold.
    assert_eq!(status, 1, "{}{}", out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    let line = &lines[0];
    assert_eq!(line.at("role").as_str(), Some("tester"), "{}", out);
    assert_eq!(line.at("would_start").as_bool(), Some(false), "{}", out);
    assert!(line.at("view").is_null(), "{}", out);
    assert_eq!(checks(line), vec!["prompt", "kept"], "{}", out);
    let blocked = line.at("blocked").as_array().unwrap();
    // The plan not accepted is a limit, which no flag passes; the kept view a guard, passed by `--ignore-kept` alone.
    assert_eq!(blocked[0].at("refusal").as_str(), Some("limit"), "{}", out);
    assert!(blocked[0].at("flag").is_null(), "{}", out);
    assert!(
        blocked[0]
            .at("words")
            .as_str()
            .unwrap()
            .contains(&format!("wb accept {}", plan)),
        "{}",
        out
    );
    assert_eq!(blocked[1].at("refusal").as_str(), Some("guard"), "{}", out);
    assert_eq!(blocked[1].at("flag").as_str(), Some("--ignore-kept"), "{}", out);
    // Nothing went to standard error that the line says.
    assert!(!err.contains("blocked"), "{}", err);
}

#[test]
fn test_WB_BUILD_191_a_guard_s_flag_is_the_flag_that_passes_it_whatever_its_words_name() {
    let bench = bench();
    let plan = bench.plan_written("kept");
    let folder = bench.kept_planner_view(&plan);
    // A path left uncommitted in the kept view, named as the flag of another guard: the guard's words name it.
    put(&folder, "--ignore-local.txt", "left\n");

    let (status, out, err) = bench.start(&["start", "tester", &plan, "-n", "--format", "json"]);

    assert_eq!(status, 1, "{}{}", out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    let blocked = lines[0].at("blocked").as_array().unwrap();
    let kept = blocked
        .iter()
        .find(|entry| entry.at("check").as_str() == Some("kept"))
        .unwrap_or_else(|| panic!("no check kept: {}", out));
    assert!(
        kept.at("words").as_str().unwrap().contains("--ignore-local.txt"),
        "{}",
        out
    );
    assert_eq!(kept.at("refusal").as_str(), Some("guard"), "{}", out);
    assert_eq!(kept.at("flag").as_str(), Some("--ignore-kept"), "{}", out);
}

#[test]
fn test_WB_BUILD_191_the_words_of_a_check_are_those_the_text_of_the_dry_run_says_its_lines_joined() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");

    let (_, text_out, _) = bench.start(&["start", "fixer", &plan, "-n"]);
    let (status, out, err) = bench.start(&["start", "fixer", &plan, "-n", "--format", "json"]);

    assert_eq!(status, 1, "{}{}", out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    let said: Vec<String> = text_out
        .lines()
        .filter_map(|line| line.strip_prefix("blocked: limit: "))
        .map(str::to_string)
        .collect();
    let words: Vec<String> = lines[0]
        .at("blocked")
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            entry
                .at("words")
                .as_str()
                .unwrap()
                .split('\n')
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert!(!said.is_empty(), "{}", text_out);
    assert_eq!(words, said, "{}\n{}", out, text_out);
}

// ---- WB-BUILD-192: no role, a line to each role of the rule table ----

#[test]
fn test_WB_BUILD_192_with_no_role_there_is_one_line_to_each_role_of_the_rule_table_in_its_order() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");

    let (status, out, err) = bench.start(&["start", &plan, "-n", "--format", "json"]);

    assert!(status == 0 || status == 1, "{}: {}{}", status, out, err);
    let lines = start_lines(&out);
    let roles: Vec<&str> = lines.iter().map(|line| line.at("role").as_str().unwrap()).collect();
    assert_eq!(roles, watchbill::rules::ROLES.to_vec(), "{}", out);
    for line in &lines {
        assert_eq!(line.at("plan").as_str(), Some(plan.as_str()), "{}", out);
    }
}

#[test]
fn test_WB_BUILD_192_the_line_of_a_role_with_no_role_given_is_the_line_of_that_role_given_alone() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");

    let (_, whole, _) = bench.start(&["start", &plan, "-n", "--format", "json"]);
    let (_, alone, _) = bench.start(&["start", "tester", &plan, "-n", "--format", "json"]);

    let tester: Vec<&str> = whole
        .lines()
        .filter(|line| line.contains("\"role\":\"tester\""))
        .collect();
    assert_eq!(tester.len(), 1, "{}", whole);
    assert_eq!(format!("{}\n", tester[0]), alone);
}

// ---- WB-BUILD-193: --format takes json alone, and only with -n ----

#[test]
fn test_WB_BUILD_193_format_json_without_n_ends_with_2_and_prints_nothing_on_standard_output() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    // With `-n` the same words are a JSON line.
    let (status, out, err) = bench.start(&["start", "coder", &plan, "-n", "--format", "json"]);
    assert_eq!(status, 0, "{}{}", out, err);
    assert_eq!(start_lines(&out).len(), 1, "{}", out);
    let before = bench.everything();

    let (status, out, err) = bench.start(&["start", "coder", &plan, "--format", "json"]);

    assert_eq!(status, 2, "{}{}", out, err);
    assert_eq!(out, "");
    assert!(err.contains("--format"), "{}", err);
    assert_eq!(bench.everything(), before);
}

#[test]
fn test_WB_BUILD_193_format_other_than_json_ends_with_2_and_prints_nothing_on_standard_output() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    let (status, out, err) = bench.start(&["start", "coder", &plan, "-n", "--format", "json"]);
    assert_eq!(status, 0, "{}{}", out, err);
    assert_eq!(start_lines(&out).len(), 1, "{}", out);

    for format in ["yaml", "JSON", "text", ""] {
        let (status, out, err) = bench.start(&["start", "coder", &plan, "-n", "--format", format]);
        assert_eq!(status, 2, "{}: {}{}", format, out, err);
        assert_eq!(out, "", "{}", format);
        assert!(err.contains("--format"), "{}: {}", format, err);
    }
    // With no role too.
    let (status, out, err) = bench.start(&["start", &plan, "-n", "--format", "yaml"]);
    assert_eq!(status, 2, "{}{}", out, err);
    assert_eq!(out, "");
}

#[test]
fn test_WB_BUILD_193_with_no_role_a_word_used_wrongly_is_said_of_wb_start_not_of_a_role() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");

    let (status, out, err) = bench.start(&["start", &plan, "-n", "--format", "yaml"]);

    assert_eq!(status, 2, "{}{}", out, err);
    assert_eq!(out, "");
    // No role was typed: what is said names `wb start`, as it was typed, and no role of the rule table.
    assert!(err.starts_with("wb start: "), "{}", err);
    assert!(err.contains("--format"), "{}", err);
    for role in watchbill::rules::ROLES {
        assert!(!err.contains(&format!("wb start {}:", role)), "{}", err);
    }
}

// ---- WB-BUILD-422: no role is only for the JSON form ----

#[test]
fn test_WB_BUILD_422_no_role_without_format_json_ends_with_2_and_prints_nothing_on_standard_output() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    // With `--format json` the same words are a line to each role.
    let (status, out, err) = bench.start(&["start", &plan, "-n", "--format", "json"]);
    assert!(status == 0 || status == 1, "{}: {}{}", status, out, err);
    assert_eq!(start_lines(&out).len(), watchbill::rules::ROLES.len(), "{}", out);
    let before = bench.everything();

    for args in [
        &["start", plan.as_str(), "-n"][..],
        &["start", "-n", plan.as_str()][..],
        &["start", plan.as_str(), "--dry-run"][..],
    ] {
        let (status, out, err) = bench.start(args);
        assert_eq!(status, 2, "{:?}: {}{}", args, out, err);
        assert_eq!(out, "", "{:?}", args);
    }
    assert_eq!(bench.everything(), before);
}

// ---- WB-BUILD-194: nothing is posted, signed, written or started ----

#[test]
fn test_WB_BUILD_194_the_json_form_of_one_role_and_of_every_role_posts_signs_writes_and_starts_nothing() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    let kept = bench.plan_written("kept");
    bench.kept_planner_view(&kept);
    let before = bench.everything();

    let mut said = Vec::new();
    for args in [
        &["start", plan.as_str(), "-n", "--format", "json"][..],
        &[
            "start",
            "reviewer",
            plan.as_str(),
            "--change",
            "7",
            "-n",
            "--format",
            "json",
        ][..],
        &["start", "planner", plan.as_str(), "-n", "--format", "json"][..],
        &["start", "tester", kept.as_str(), "-n", "--format", "json"][..],
        &["start", kept.as_str(), "-n", "--format", "json"][..],
    ] {
        let (status, out, err) = bench.start(args);
        assert!(status == 0 || status == 1, "{:?}: {}: {}{}", args, status, out, err);
        assert!(!start_lines(&out).is_empty(), "{:?}", args);
        said.push(out);
    }

    // The refs (no stamp, no tag, no ref of a plan moved), the branches, the files, the state folder (no view, no lines
    // of a start) are as before, and no stand-in was run: nothing posted, read from the tracker or started.
    assert_eq!(bench.everything(), before, "{:?}", said);
    assert_eq!(bench.calls(), "");
}

// ---- WB-BUILD-421, its part in #381: no unattended start yet ----

#[test]
fn test_WB_BUILD_421_every_line_says_unattended_false_and_each_blocked_entry_gate_null() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    let kept = bench.plan_written("kept");
    bench.kept_planner_view(&kept);

    let mut lines = Vec::new();
    for args in [
        &["start", plan.as_str(), "-n", "--format", "json"][..],
        &["start", kept.as_str(), "-n", "--format", "json"][..],
    ] {
        let (status, out, err) = bench.start(args);
        assert!(status == 0 || status == 1, "{:?}: {}: {}{}", args, status, out, err);
        lines.extend(start_lines(&out));
    }

    assert!(!lines.is_empty());
    let mut entries = 0;
    for line in &lines {
        assert_eq!(line.at("unattended").as_bool(), Some(false), "{:?}", line);
        for entry in line.at("blocked").as_array().unwrap() {
            assert!(entry.at("gate").is_null(), "{:?}", entry);
            assert_ne!(entry.at("check").as_str(), Some("gate"), "{:?}", entry);
            entries += 1;
        }
    }
    assert!(entries > 0, "no line is blocked: {:?}", lines);
}

#[test]
fn test_WB_BUILD_421_start_takes_unattended() {
    let bench = bench();
    // The stamp of an unattended start is signed with `unattended` (#650): Ada's key holds it too.
    let path = &bench.repo.path;
    put(
        path,
        ".watchbill/signers",
        &ada_line_with(path, "accept,start,unattended"),
    );
    git(path, &["add", "--", ".watchbill/signers"]);
    git(path, &["commit", "-q", "-m", "The project's keys"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let plan = bench.plan_accepted("whole");
    let (status, out, err) = bench.start(&["start", "coder", &plan, "-n", "--format", "json"]);
    assert_eq!(status, 0, "{}{}", out, err);
    // A role and a plan that no gate of #651 refuses: the planner's session ended, and the reviewer may change no test.
    let stamp = git_text(
        path,
        &[
            "log",
            "--format=%H",
            "--grep=^\\[stamp\\] planner",
            &format!("refs/watchbill/plans/{}", plan),
        ],
    )
    .expect("the planner's stamp is there");
    stamps_on_ref(
        path,
        &plan,
        &[&format!("[end] {}\nend: completed\nseconds: 60\n", stamp.trim())],
    );

    let (status, out, err) = bench.start(&[
        "start",
        "reviewer",
        &plan,
        "--change",
        "7",
        "-n",
        "--unattended",
        "--format",
        "json",
    ]);

    assert_eq!(status, 0, "{}{}", out, err);
    let lines = json::lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    assert_eq!(lines[0].at("unattended").as_bool(), Some(true), "{}", out);
}

// ---- WB-BUILD-423: the files of tests/golden/start/ ----

#[test]
fn test_WB_BUILD_423_a_reviewer_that_would_start_is_the_file_would_start() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    let l = bench.log.path.to_str().unwrap().to_string();
    bench.with_line(&format!("change_checks: '{}/checks.sh {{change}}'", l));
    let view = bench.view_said("reviewer", &plan, &["--change", "7"]);

    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--format", "json"]);

    assert_eq!(status, 0, "{}{}", out, err);
    common::golden::check(
        "start",
        "would_start",
        &fixed_for_golden(&bench, &out, &plan, &[("reviewer", view)]),
    );
}

#[test]
fn test_WB_BUILD_423_a_tester_refused_by_a_limit_and_a_guard_is_the_file_blocked() {
    let bench = bench();
    let plan = bench.plan_written("kept");
    bench.kept_planner_view(&plan);

    let (status, out, err) = bench.start(&["start", "tester", &plan, "-n", "--format", "json"]);

    assert_eq!(status, 1, "{}{}", out, err);
    common::golden::check("start", "blocked", &fixed_for_golden(&bench, &out, &plan, &[]));
}

#[test]
fn test_WB_BUILD_423_every_role_of_a_plan_is_the_file_whole_plan() {
    let bench = bench();
    let plan = bench.plan_accepted("whole");
    let views: Vec<(&str, String)> = ["planner", "tester", "coder", "reviewer"]
        .into_iter()
        .map(|role| (role, bench.view_said(role, &plan, &[])))
        .collect();

    let (status, out, err) = bench.start(&["start", &plan, "-n", "--format", "json"]);

    assert!(status == 0 || status == 1, "{}: {}{}", status, out, err);
    common::golden::check("start", "whole_plan", &fixed_for_golden(&bench, &out, &plan, &views));
}

// ---- #651: the gates of a start with no person present ----
//
// A plan here is one of `wb plan`, with its planner round 1 ended `completed` and its plan's file accepted, and its
// rounds after it written as `wb start` leaves them: each stamp, then its end where it has one. The start runs in the
// test process, as every start of this file does; an unattended start that is refused posts nothing and starts nothing.

/// Ada's key holds `unattended` as well as `accept` and `start` (#650), on `main` and `origin/main`: the stamp of an
/// unattended start is signed with it, and an end still counts only where its key holds `start`.
fn unattended_key(bench: &Bench) {
    let path = &bench.repo.path;
    put(
        path,
        ".watchbill/signers",
        &ada_line_with(path, "accept,start,unattended"),
    );
    git(path, &["add", "--", ".watchbill/signers"]);
    git(path, &["commit", "-q", "-m", "The project's keys"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
}

/// The record of the end of the session of the newest commit on the plan's ref, `[end] <its hash>` with the line
/// `end: <word>`, as `wb start` writes it when the session ends (#366, #415).
fn ended(bench: &Bench, plan: &str, word: &str) {
    let tip = git_text(
        &bench.repo.path,
        &["rev-parse", &format!("refs/watchbill/plans/{}", plan)],
    )
    .expect("the plan's ref is there");
    stamps_on_ref(
        &bench.repo.path,
        plan,
        &[&format!("[end] {}\nend: {}\nseconds: 60\n", tip.trim(), word)],
    );
}

/// A round of `role` on the plan's ref: its stamp, then its end with the word `end`, or no end where it is none.
fn round(bench: &Bench, plan: &str, role: &str, number: u64, end: Option<&str>) {
    stamps_on_ref(
        &bench.repo.path,
        plan,
        &[&format!(
            "[stamp] {0} round {1}\nrole: {0}\ntime: 2000-01-01T00:00:00Z\n",
            role, number
        )],
    );
    if let Some(word) = end {
        ended(bench, plan, word);
    }
}

/// Questions of `who` that nobody answered, as `wb` records them after a session (#659): `who` is the plan for the
/// planner, `<plan>.<role>` for another role.
fn asked(bench: &Bench, who: &str, plan: &str, names: &[&str]) {
    let bodies: String = names
        .iter()
        .map(|name| format!("{}: Which torque holds the train?\n", name))
        .collect();
    stamps_on_ref(
        &bench.repo.path,
        plan,
        &[&format!("[questions] {} {}\n\n{}", who, names.join(" "), bodies)],
    );
}

/// The needs_person of a session of `role`, as `wb` records it after the session (#311): a reason, not `none`.
fn needs_person(bench: &Bench, plan: &str, role: &str) {
    stamps_on_ref(
        &bench.repo.path,
        plan,
        &[&format!(
            "[needs_person] {}.{}\n\nThe bench gives a torque the requirement does not name.\n",
            plan, role
        )],
    );
}

/// A plan of one job whose planner round 1 ended `completed`, with its plan's file on its ref, accepted, and its
/// branch `plan-<name>`; Ada's key may start unattended. Nothing of the gates of #651 holds for it. Its hash.
fn plan_ended(bench: &Bench, name: &str) -> String {
    unattended_key(bench);
    let path = &bench.repo.path;
    let plan = plan_named(
        path,
        name,
        &format!("The brakes of {} hold the train on a slope of 4 %.", name),
    );
    planner_read(path, &plan);
    ended(bench, &plan, "completed");
    file_on_ref(path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    git(path, &["branch", &format!("plan-{}", name), "main"]);
    let run = wb(path, &["accept", "--no-commit", &plan], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    plan
}

/// The rounds of a plan built and reviewed as far as `review_rounds` of the rule table allows (2): tester and coder
/// round 1, then reviewer and fixer rounds 1 and 2, each ended `completed` but the fixer's round 2, which ends with
/// `last` (no end where it is none).
fn reviewed_twice(bench: &Bench, plan: &str, last: Option<&str>) {
    for (role, number) in [
        ("tester", 1),
        ("coder", 1),
        ("reviewer", 1),
        ("fixer", 1),
        ("reviewer", 2),
    ] {
        round(bench, plan, role, number, Some("completed"));
    }
    round(bench, plan, "fixer", 2, last);
}

/// A plan at the four gates of an unattended reviewer, as the acceptance test of the story makes it: a question of the
/// planner, `q1`, that nobody answered; two rounds of review and of the fixer; the fixer of round 2 ended needing a
/// person, and its session has no record of its end. Its hash.
fn plan_at_every_gate(bench: &Bench, name: &str) -> String {
    let plan = plan_ended(bench, name);
    asked(bench, &plan, &plan, &["q1"]);
    reviewed_twice(bench, &plan, None);
    needs_person(bench, &plan, "fixer");
    plan
}

/// The lines of `said` that start with `prefix`.
fn starting_with<'a>(said: &'a str, prefix: &str) -> Vec<&'a str> {
    said.lines().filter(|line| line.starts_with(prefix)).collect()
}

/// Each of `words` is on a line that starts with `prefix` and holds `limit:` as well; the lines that hold them are at
/// least as many as `words`: each on a line of its own.
fn each_on_a_limit_line(said: &str, prefix: &str, words: &[&str]) {
    let lines: Vec<&str> = starting_with(said, prefix)
        .into_iter()
        .filter(|line| line.contains("limit:"))
        .collect();
    for word in words {
        assert!(
            lines.iter().any(|line| line.contains(word)),
            "no line `{}…limit:…` holds {}: {}",
            prefix,
            word,
            said
        );
    }
    let holding = lines
        .iter()
        .filter(|line| words.iter().any(|word| line.contains(word)))
        .count();
    assert!(holding >= words.len(), "{:?} are on {} lines: {}", words, holding, said);
}

/// The gate words of the entries `"check":"gate"` of `blocked` of a line, in order; each such entry a limit with no flag.
fn gates(line: &Json) -> Vec<&str> {
    line.at("blocked")
        .as_array()
        .unwrap_or_else(|| panic!("blocked is no array: {:?}", line))
        .iter()
        .filter(|entry| entry.at("check").as_str() == Some("gate"))
        .map(|entry| {
            assert_eq!(entry.at("refusal").as_str(), Some("limit"), "{:?}", entry);
            assert!(entry.at("flag").is_null(), "{:?}", entry);
            entry
                .at("gate")
                .as_str()
                .unwrap_or_else(|| panic!("a gate entry with no gate: {:?}", entry))
        })
        .collect()
}

#[test]
fn test_WB_BUILD_412_an_unattended_reviewer_or_fixer_past_review_rounds_is_refused_with_1_naming_review_rounds_and_the_rounds(
) {
    let bench = bench();
    let plan = plan_ended(&bench, "rounds");
    for (role, number) in [("tester", 1), ("coder", 1), ("reviewer", 1), ("fixer", 1)] {
        round(&bench, &plan, role, number, Some("completed"));
    }
    // Round 2 is within `review_rounds`: no gate of the rounds.
    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--unattended"]);
    assert_eq!(status, 0, "{}{}", out, err);
    assert!(
        !out.contains("review_rounds") && !err.contains("review_rounds"),
        "{}{}",
        out,
        err
    );
    for (role, number) in [("reviewer", 2), ("fixer", 2)] {
        round(&bench, &plan, role, number, Some("completed"));
    }

    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "--unattended"]);

    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&err, "wb start reviewer:", &["review_rounds"]);
    assert!(
        starting_with(&err, "wb start reviewer:")
            .iter()
            .any(|line| line.contains("review_rounds") && line.contains("2 rounds")),
        "{}",
        err
    );
    assert_eq!(bench.calls(), "", "{}", err);
    // A person started round 3 of the review: its fixer, with no person present, is past the rounds too.
    round(&bench, &plan, "reviewer", 3, Some("completed"));
    let (status, out, err) = bench.start(&["start", "fixer", &plan, "--change", "7", "--unattended"]);
    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&err, "wb start fixer:", &["review_rounds"]);
    assert_eq!(bench.calls(), "", "{}", err);
}

#[test]
fn test_WB_BUILD_413_an_unattended_start_of_a_plan_with_open_questions_is_refused_with_1_naming_each_of_any_role() {
    let bench = bench();
    let plan = plan_ended(&bench, "asked");
    round(&bench, &plan, "tester", 1, Some("completed"));
    round(&bench, &plan, "coder", 1, Some("completed"));
    asked(&bench, &format!("{}.coder", plan), &plan, &["q1", "q2"]);

    for (role, words) in [
        ("tester", vec!["start", "tester", plan.as_str(), "--unattended"]),
        (
            "reviewer",
            vec!["start", "reviewer", plan.as_str(), "--change", "7", "--unattended"],
        ),
    ] {
        let (status, out, err) = bench.start(&words);
        assert_eq!(status, 1, "{:?}: {}{}", words, out, err);
        each_on_a_limit_line(&err, &format!("wb start {}:", role), &["q1", "q2"]);
    }
    assert_eq!(bench.calls(), "");
}

#[test]
fn test_WB_BUILD_414_an_unattended_start_after_a_round_that_ended_needing_a_person_is_refused_with_1_naming_the_round()
{
    let bench = bench();
    let plan = plan_ended(&bench, "person");
    for (role, number) in [("tester", 1), ("coder", 1), ("reviewer", 1), ("fixer", 1)] {
        round(&bench, &plan, role, number, Some("completed"));
    }
    needs_person(&bench, &plan, "fixer");

    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "--unattended"]);

    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&err, "wb start reviewer:", &["needs_person"]);
    assert!(
        starting_with(&err, "wb start reviewer:")
            .iter()
            .any(|line| line.contains("needs_person") && line.contains("fixer round 1")),
        "{}",
        err
    );
    assert_eq!(bench.calls(), "");
}

#[test]
fn test_WB_BUILD_415_an_unattended_start_after_a_session_with_no_end_or_one_failed_or_interrupted_is_refused_naming_the_round_and_its_end(
) {
    for (end, word) in [
        (None, "unknown"),
        (Some("failed"), "failed"),
        (Some("interrupted"), "interrupted"),
    ] {
        let bench = bench();
        let plan = plan_ended(&bench, "ends");
        round(&bench, &plan, "tester", 1, Some("completed"));
        round(&bench, &plan, "coder", 1, end);

        let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "--unattended"]);

        assert_eq!(status, 1, "{:?}: {}{}", end, out, err);
        let naming: Vec<&str> = starting_with(&err, "wb start reviewer:")
            .into_iter()
            .filter(|line| line.contains("limit:") && line.contains("coder round 1") && line.contains(word))
            .collect();
        assert!(!naming.is_empty(), "{:?}: {}", end, err);
        assert_eq!(bench.calls(), "", "{:?}", end);
        // With `-n`, the end is one line, as the gate `end`: a last stamp with no end is named once.
        let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--unattended"]);
        assert_eq!(status, 1, "{:?}: {}{}", end, out, err);
        let blocked: Vec<&str> = starting_with(&out, "blocked: limit: ")
            .into_iter()
            .filter(|line| line.contains("coder round 1") && line.contains(word))
            .collect();
        assert_eq!(blocked.len(), 1, "{:?}: {}", end, out);
    }
}

#[test]
fn test_WB_BUILD_467_an_unattended_start_after_a_round_whose_work_was_brought_in_is_not_refused_for_its_end() {
    // `brought` is neither `failed` nor `interrupted`: the start goes as after a round that ended `completed`.
    let dry = |word: &str| {
        let bench = bench();
        let plan = plan_ended(&bench, "brought");
        round(&bench, &plan, "tester", 1, Some("completed"));
        round(&bench, &plan, "coder", 1, Some(word));
        bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--unattended"])
    };
    let (completed, _, _) = dry("completed");

    let (status, out, err) = dry("brought");

    let blocked: Vec<&str> = starting_with(&out, "blocked: ")
        .into_iter()
        .filter(|line| line.contains("coder round 1"))
        .collect();
    assert!(blocked.is_empty(), "{}{}", out, err);
    assert_eq!(status, completed, "{}{}", out, err);
}

#[test]
fn test_WB_BUILD_416_an_unattended_start_names_every_gate_that_holds_each_on_a_line_of_its_own_and_n_lists_them() {
    let bench = bench();
    let plan = plan_at_every_gate(&bench, "gates");
    let gates = ["review_rounds", "q1", "needs_person", "unknown"];

    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "--unattended"]);

    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&err, "wb start reviewer:", &gates);
    assert_eq!(bench.calls(), "");
    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--unattended"]);
    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&out, "blocked: ", &gates);
    assert!(!out.contains("#65"), "{}", out);
    // The coder's line names the key of the rule table that refuses it as well, beside the gates of the plan.
    let (status, out, err) = bench.start(&["start", "coder", &plan, "-n", "--unattended"]);
    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(
        &out,
        "blocked: ",
        &["change_to_an_existing_test", "q1", "needs_person", "unknown"],
    );
}

/// `tests: [tests]` in `watchbill.yml`, with a test in the folder, committed on `main` and `origin/main`: the paths of
/// the project's tests, which the take-back of #371 holds the commits of the coder and the fixer off (WB-VIEW-182).
fn tests_named(bench: &Bench) {
    let path = &bench.repo.path;
    put(path, "tests/brake_test.c", "int test_brake(void) { return 0; }\n");
    let mut yml = read(&config(path));
    yml.push_str("tests: [tests]\n");
    fs::write(config(path), yml).unwrap();
    git(path, &["add", "--", "tests/brake_test.c", ".watchbill/watchbill.yml"]);
    git(path, &["commit", "-q", "-m", "The project's tests"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
}

/// The unattended start of `role` of `plan` (`more` after it), where `wet` (else its status is 0 and it is not run), and
/// the same with `-n` and with `-n --format json`: the statuses, all that each said, joined, and the gates of the JSON
/// line.
fn unattended_all_ways(
    bench: &Bench,
    role: &str,
    plan: &str,
    more: &[&str],
    wet: bool,
) -> ([i32; 3], String, Vec<String>) {
    let mut words = vec!["start", role, plan];
    words.extend_from_slice(more);
    words.push("--unattended");
    let (whole, mut said) = if wet {
        let (status, out, err) = bench.start(&words);
        (status, format!("{}{}", out, err))
    } else {
        (0, String::new())
    };
    words.push("-n");
    let (dry, out, err) = bench.start(&words);
    said.push_str(&format!("{}{}", out, err));
    words.extend_from_slice(&["--format", "json"]);
    let (json, out, err) = bench.start(&words);
    said.push_str(&format!("{}{}", out, err));
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}: {}{}", role, out, err);
    let found = gates(&lines[0]).into_iter().map(str::to_string).collect();
    ([whole, dry, json], said, found)
}

#[test]
fn test_WB_BUILD_417_an_unattended_tester_is_refused_naming_change_to_an_existing_test_with_no_until_and_the_coder_and_fixer_pass_it_where_the_take_back_holds(
) {
    // The tester: refused with 1, as a limit that names the gate, in words with no "until": it is its own work.
    let bench = bench();
    tests_named(&bench);
    let plan = plan_ended(&bench, "tests");
    let (status, out, err) = bench.start(&["start", "tester", &plan, "--unattended"]);
    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&err, "wb start tester:", &["change_to_an_existing_test"]);
    let (status, out, err) = bench.start(&["start", "tester", &plan, "-n", "--unattended"]);
    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&out, "blocked: ", &["change_to_an_existing_test"]);
    let (statuses, said, found) = unattended_all_ways(&bench, "tester", &plan, &[], true);
    assert_eq!(statuses, [1, 1, 1], "{}", said);
    assert_eq!(found, ["change_to_an_existing_test"], "{}", said);
    for word in ["until", "WB-STORY-41", "take-back check"] {
        assert!(!said.contains(word), "{}: {}", word, said);
    }
    assert_eq!(bench.calls(), "");

    // The coder and the fixer of a plan's file, with `tests` named: the take-back of #371 holds what the gate held, so
    // no gate is left, and each would start (with `-n`: a start that is not refused starts the session).
    let (statuses, said, found) = unattended_all_ways(&bench, "coder", &plan, &[], false);
    assert_eq!(statuses[1..], [0, 0], "{}", said);
    assert!(found.is_empty(), "{:?}: {}", found, said);
    assert!(!said.contains("change_to_an_existing_test"), "{}", said);
    for (role, number) in [("tester", 1), ("coder", 1), ("reviewer", 1)] {
        round(&bench, &plan, role, number, Some("completed"));
    }
    let (statuses, said, found) = unattended_all_ways(&bench, "fixer", &plan, &["--change", "7"], false);
    assert_eq!(statuses[1..], [0, 0], "{}", said);
    assert!(found.is_empty(), "{:?}: {}", found, said);
    assert!(!said.contains("change_to_an_existing_test"), "{}", said);
    // The reviewer was never one of them: with nothing else to hold, it would start.
    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--unattended"]);
    assert_eq!(status, 0, "{}{}", out, err);
    assert!(!out.contains("change_to_an_existing_test"), "{}{}", out, err);

    // A fixer of a change with no plan has no plan's file, so the take-back does not hold the tester's paths: with
    // `tests` named the gate still holds, beside change_under_watchbill_folder, each on a line of its own, and its words
    // give that reason alone.
    git(&bench.repo.path, &["branch", "fix-7"]);
    let (status, out, err) = bench.start(&[
        "start",
        "fixer",
        "--change",
        "7",
        "--branch",
        "fix-7",
        "-n",
        "--unattended",
    ]);
    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(
        &out,
        "blocked: ",
        &["change_to_an_existing_test", "change_under_watchbill_folder"],
    );
    let line = starting_with(&out, "blocked: ")
        .into_iter()
        .find(|line| line.contains("change_to_an_existing_test"))
        .unwrap_or_default();
    assert!(line.contains("plan's file"), "{}", out);
    assert!(!line.contains("watchbill.yml"), "{}", out);
    assert!(!line.contains("nothing takes it back"), "{}", out);

    // Every other gate of #651 still holds for them: here an open question.
    asked(&bench, &format!("{}.reviewer", plan), &plan, &["q1"]);
    for (role, more) in [("coder", vec![]), ("fixer", vec!["--change", "7"])] {
        let (statuses, said, found) = unattended_all_ways(&bench, role, &plan, &more, true);
        assert_eq!(statuses, [1, 1, 1], "{}: {}", role, said);
        assert_eq!(found, ["question"], "{}: {}", role, said);
        assert!(said.contains("q1"), "{}: {}", role, said);
        assert!(!said.contains("change_to_an_existing_test"), "{}: {}", role, said);
    }
    assert_eq!(bench.calls(), "");
}

#[test]
fn test_WB_BUILD_417_an_unattended_coder_or_fixer_with_no_tests_in_watchbill_yml_is_refused_naming_change_to_an_existing_test_with_no_until(
) {
    // `watchbill.yml` names no `tests`: the take-back holds only the tester's paths, not the project's tests, so the gate
    // still holds, and says why, with no "until".
    let bench = bench();
    let plan = plan_ended(&bench, "untested");
    round(&bench, &plan, "tester", 1, Some("completed"));
    for (role, more) in [("coder", vec![]), ("fixer", vec!["--change", "7"])] {
        if role == "fixer" {
            round(&bench, &plan, "coder", 1, Some("completed"));
            round(&bench, &plan, "reviewer", 1, Some("completed"));
        }
        let mut words = vec!["start", role, plan.as_str()];
        words.extend_from_slice(&more);
        words.push("--unattended");
        let (status, out, err) = bench.start(&words);
        assert_eq!(status, 1, "{}: {}{}", role, out, err);
        let prefix = format!("wb start {}:", role);
        each_on_a_limit_line(&err, &prefix, &["change_to_an_existing_test"]);
        assert!(
            starting_with(&err, &prefix)
                .iter()
                .any(|line| line.contains("change_to_an_existing_test")
                    && line.contains("tests")
                    && line.contains("watchbill.yml")
                    && !line.contains("plan's file")),
            "{}: {}",
            role,
            err
        );
        let (statuses, said, found) = unattended_all_ways(&bench, role, &plan, &more, true);
        assert_eq!(statuses, [1, 1, 1], "{}: {}", role, said);
        assert_eq!(found, ["change_to_an_existing_test"], "{}: {}", role, said);
        for word in ["until", "WB-STORY-41", "take-back check"] {
            assert!(!said.contains(word), "{}: {}: {}", role, word, said);
        }
    }
    assert_eq!(bench.calls(), "");
}

#[test]
fn test_WB_BUILD_417_an_unattended_coder_or_fixer_is_refused_naming_change_to_an_existing_test_where_tests_names_no_path_the_branch_holds(
) {
    // `tests: [nothere]`: a path the branch does not hold, so the take-back holds none of the project's tests, and the
    // gate holds as where `tests` names nothing.
    let bench = bench();
    let path = &bench.repo.path;
    let mut yml = read(&config(path));
    yml.push_str("tests: [nothere]\n");
    fs::write(config(path), yml).unwrap();
    git(path, &["add", "--", ".watchbill/watchbill.yml"]);
    git(path, &["commit", "-q", "-m", "Tests in a folder that is not there"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let plan = plan_ended(&bench, "nothere");
    round(&bench, &plan, "tester", 1, Some("completed"));
    for (role, more) in [("coder", vec![]), ("fixer", vec!["--change", "7"])] {
        if role == "fixer" {
            round(&bench, &plan, "coder", 1, Some("completed"));
            round(&bench, &plan, "reviewer", 1, Some("completed"));
        }
        let (statuses, said, found) = unattended_all_ways(&bench, role, &plan, &more, true);
        assert_eq!(statuses, [1, 1, 1], "{}: {}", role, said);
        assert_eq!(found, ["change_to_an_existing_test"], "{}: {}", role, said);
        assert!(
            said.lines().any(|line| line.contains("limit:")
                && line.contains("change_to_an_existing_test")
                && line.contains("watchbill.yml")
                && !line.contains("plan's file")),
            "{}: {}",
            role,
            said
        );
    }
    assert_eq!(bench.calls(), "");
}

// ---- WB-BUILD-508, 509: the gate `change_to_an_existing_test` says where the key `tests` is missing (#789) ----

/// The end of the refusal where the branch holds a folder `tests/`, and where it holds none.
const ADD_THE_FOLDER: &str = "add tests: [tests] (the folder this repository has)";
const ADD_THE_PATHS: &str = "add tests: with the paths of the project's tests";

/// What the gate says of `role` where `watchbill.yml` has no `tests`, without the gate's name, with `end` as its end.
fn no_tests_key(role: &str, end: &str) -> String {
    format!(
        "watchbill.yml has no tests: wb cannot hold the {} off the project's tests; {}",
        role, end
    )
}

/// What the gate says of `role`, with `why` after its first words: the words of before #789.
fn may_change_a_test(role: &str, why: &str) -> String {
    format!(
        "the {} may change an existing test{}, and change_to_an_existing_test of always_to_a_person keeps that for a person: a person starts it",
        role, why
    )
}

/// A test in the folder `tests/`, committed on `main` and `origin/main`, with `watchbill.yml` as it is.
fn tests_folder(bench: &Bench) {
    let path = &bench.repo.path;
    put(path, "tests/brake_test.c", "int test_brake(void) { return 0; }\n");
    git(path, &["add", "--", "tests/brake_test.c"]);
    git(path, &["commit", "-q", "-m", "The project's tests"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
}

/// `wb start` with `args` and `--unattended` is refused with 1 at the gate `change_to_an_existing_test` in exactly
/// `words`: in the start itself, with `-n` and with `-n --format json`, each time on one line or in one entry alone.
/// Nothing is posted or started.
fn refused_at_the_tests(bench: &Bench, args: &[&str], words: &str) {
    let mut all = vec!["start"];
    all.extend_from_slice(args);
    all.push("--unattended");
    let (status, out, err) = bench.start(&all);
    assert_eq!(status, 1, "{:?}: {}{}", all, out, err);
    assert_eq!(
        naming_the_gate(&err),
        [format!("wb start {}: limit: {}", args[0], words)],
        "{}",
        err
    );
    blocked_at_the_tests(bench, args, words, &[]);
}

/// The lines of `said` that name the gate.
fn naming_the_gate(said: &str) -> Vec<String> {
    said.lines()
        .filter(|line| line.contains("change_to_an_existing_test"))
        .map(str::to_string)
        .collect()
}

/// The same of the two dry forms alone, `-n` and `-n --format json`; `others` are the gates that hold beside it, after
/// it.
fn blocked_at_the_tests(bench: &Bench, args: &[&str], words: &str, others: &[&str]) {
    let mut all = vec!["start"];
    all.extend_from_slice(args);
    all.push("--unattended");
    all.push("-n");
    let (status, out, err) = bench.start(&all);
    assert_eq!(status, 1, "{:?}: {}{}", all, out, err);
    assert_eq!(naming_the_gate(&out), [format!("blocked: limit: {}", words)], "{}", out);

    all.extend_from_slice(&["--format", "json"]);
    let (status, out, err) = bench.start(&all);
    assert_eq!(status, 1, "{:?}: {}{}", all, out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    let mut expected = vec!["change_to_an_existing_test"];
    expected.extend_from_slice(others);
    assert_eq!(gates(&lines[0]), expected, "{}", out);
    let said: Vec<&str> = lines[0]
        .at("blocked")
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry.at("gate").as_str() == Some("change_to_an_existing_test"))
        .filter_map(|entry| entry.at("words").as_str())
        .collect();
    assert_eq!(said, [words], "{}", out);
    assert_eq!(bench.calls(), "");
}

/// The coder, then the fixer, of a plan of `bench` refused at the gate, each in the words `words` gives for its role.
fn coder_and_fixer_refused(bench: &Bench, plan: &str, words: &dyn Fn(&str) -> String) {
    round(bench, plan, "tester", 1, Some("completed"));
    refused_at_the_tests(bench, &["coder", plan], &words("coder"));
    round(bench, plan, "coder", 1, Some("completed"));
    round(bench, plan, "reviewer", 1, Some("completed"));
    refused_at_the_tests(bench, &["fixer", plan, "--change", "7"], &words("fixer"));
}

#[test]
fn test_WB_BUILD_508_with_no_tests_key_and_a_folder_tests_the_refusal_says_the_key_is_missing_and_the_line_to_add() {
    let bench = bench();
    tests_folder(&bench);
    let plan = plan_ended(&bench, "keyless");

    coder_and_fixer_refused(&bench, &plan, &|role| {
        format!("change_to_an_existing_test: {}", no_tests_key(role, ADD_THE_FOLDER))
    });
}

#[test]
fn test_WB_BUILD_508_with_no_tests_key_and_no_folder_tests_on_the_branch_the_refusal_asks_for_the_paths() {
    let wanted = |role: &str| format!("change_to_an_existing_test: {}", no_tests_key(role, ADD_THE_PATHS));
    // No `tests` anywhere.
    let none = bench();
    let plan = plan_ended(&none, "bare");
    coder_and_fixer_refused(&none, &plan, &wanted);

    // A file with the name `tests` is no folder.
    let file = bench();
    put(&file.repo.path, "tests", "Run them by hand.\n");
    git(&file.repo.path, &["add", "--", "tests"]);
    git(&file.repo.path, &["commit", "-q", "-m", "A file named tests"]);
    let plan = plan_ended(&file, "a-file");
    coder_and_fixer_refused(&file, &plan, &wanted);

    // A folder that `main` got after the plan's branch was made, and that the checkout has: the branch the view is made
    // of holds none.
    let later = bench();
    let plan = plan_ended(&later, "later");
    tests_folder(&later);
    coder_and_fixer_refused(&later, &plan, &wanted);
}

#[test]
fn test_WB_BUILD_508_the_tester_and_a_role_with_no_plan_s_file_are_told_their_own_reason_first_then_the_missing_key() {
    for (folder, end) in [(true, ADD_THE_FOLDER), (false, ADD_THE_PATHS)] {
        let bench = bench();
        if folder {
            tests_folder(&bench);
        }
        let plan = plan_ended(&bench, "tests-first");

        // The tester's work is to change tests: the key alone would not let it start, so that is said first.
        let words = format!("{}; {}", may_change_a_test("tester", ""), no_tests_key("tester", end));
        refused_at_the_tests(&bench, &["tester", &plan], &words);

        // A fixer of a change with no plan has no plan's file. With `-n`, as in the test of WB-BUILD-417: the start itself
        // reads the change's comments first, and finds no review there.
        git(&bench.repo.path, &["branch", "fix-7"]);
        let words = format!(
            "{}; {}",
            may_change_a_test(
                "fixer",
                ", as it has no plan's file, so the take-back does not know the tester's paths"
            ),
            no_tests_key("fixer", end)
        );
        blocked_at_the_tests(
            &bench,
            &["fixer", "--change", "7", "--branch", "fix-7"],
            &words,
            &["change_under_watchbill_folder"],
        );
    }
}

#[test]
fn test_WB_BUILD_509_where_tests_is_there_and_names_no_path_the_branch_holds_the_refusal_keeps_its_words() {
    // The folder `tests/` is there each time: the key is there, so the line to add is not said.
    for line in ["tests: [nothere]", "tests: []"] {
        let bench = bench();
        tests_folder(&bench);
        bench.with_line(line);
        let plan = plan_ended(&bench, "named");

        refused_at_the_tests(&bench, &["tester", &plan], &may_change_a_test("tester", ""));
        coder_and_fixer_refused(&bench, &plan, &|role| {
            may_change_a_test(
                role,
                ", as `tests` of watchbill.yml names no path that the branch holds, so the take-back holds none of the project's tests",
            )
        });
    }
}

#[test]
fn test_WB_BUILD_419_no_role_is_refused_because_its_key_signed_the_stamp_of_another_role_of_the_plan() {
    // Every stamp of the plan is signed with Ada's key: the planner's, the tester's and the coder's. Under
    // `may_not_also_hold` each session holds its own role, so the same key may start the next.
    let bench = bench();
    let plan = plan_ended(&bench, "one-key");
    round(&bench, &plan, "tester", 1, Some("completed"));
    for role in ["coder", "fixer"] {
        let (_, out, err) = bench.start(&["start", role, &plan, "-n", "--unattended"]);
        assert!(
            !out.contains("may_not_also_hold") && !err.contains("may_not_also_hold"),
            "{}{}",
            out,
            err
        );
    }
    round(&bench, &plan, "coder", 1, Some("completed"));

    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--unattended"]);

    assert_eq!(status, 0, "{}{}", out, err);
    assert!(
        !out.contains("may_not_also_hold") && !err.contains("may_not_also_hold"),
        "{}{}",
        out,
        err
    );
}

#[test]
fn test_WB_BUILD_420_a_start_at_a_terminal_is_refused_for_no_gate_of_an_unattended_start() {
    // The gates that a person decides at a terminal: past the rounds, a question open, a needs_person, a session that
    // failed. (A last stamp with no end is refused for every start by WB-BUILD-424 and WB-BUILD-425, so it is not here.)
    let bench = bench();
    let plan = plan_ended(&bench, "attended");
    asked(&bench, &plan, &plan, &["q1"]);
    reviewed_twice(&bench, &plan, Some("failed"));
    needs_person(&bench, &plan, "fixer");

    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n"]);
    assert_eq!(status, 0, "{}{}", out, err);
    assert!(starting_with(&out, "blocked:").is_empty(), "{}", out);
    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--format", "json"]);
    assert_eq!(status, 0, "{}{}", out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    assert!(gates(&lines[0]).is_empty(), "{}", out);

    // The same start with no person present is refused at each of them.
    let (status, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--unattended"]);

    assert_eq!(status, 1, "{}{}", out, err);
    each_on_a_limit_line(&out, "blocked: ", &["review_rounds", "q1", "needs_person", "failed"]);
}

#[test]
fn test_WB_BUILD_421_an_unattended_reviewer_at_every_gate_lists_each_as_check_gate_with_its_gate() {
    let bench = bench();
    let plan = plan_at_every_gate(&bench, "gates");

    let (status, out, err) = bench.start(&[
        "start",
        "reviewer",
        &plan,
        "--change",
        "7",
        "-n",
        "--unattended",
        "--format",
        "json",
    ]);

    assert_eq!(status, 1, "{}{}", out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    let line = &lines[0];
    assert_eq!(line.at("unattended").as_bool(), Some(true), "{}", out);
    assert_eq!(line.at("would_start").as_bool(), Some(false), "{}", out);
    assert_eq!(line.at("round").as_u64(), Some(3), "{}", out);
    let mut found = gates(line);
    found.sort_unstable();
    assert_eq!(
        found,
        vec!["end", "needs_person", "question", "review_rounds"],
        "{}",
        out
    );
    // Without `--unattended`, no entry is a gate.
    let (_, out, err) = bench.start(&["start", "reviewer", &plan, "--change", "7", "-n", "--format", "json"]);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}{}", out, err);
    assert!(gates(&lines[0]).is_empty(), "{}", out);
}

#[test]
fn test_WB_BUILD_421_every_role_of_a_plan_unattended_lists_its_gates_and_the_key_that_refuses_it() {
    let bench = bench();
    let plan = plan_at_every_gate(&bench, "gates");

    let (status, out, err) = bench.start(&["start", &plan, "-n", "--unattended", "--format", "json"]);

    assert_eq!(status, 1, "{}{}", out, err);
    let lines = start_lines(&out);
    assert!(!lines.is_empty(), "{}", out);
    for line in &lines {
        let role = line.at("role").as_str().unwrap_or_default();
        assert_eq!(line.at("unattended").as_bool(), Some(true), "{}", out);
        let found = gates(line);
        for gate in ["question", "needs_person", "end"] {
            assert_eq!(found.iter().filter(|one| **one == gate).count(), 1, "{}: {}", role, out);
        }
        let tests = found.contains(&"change_to_an_existing_test");
        assert_eq!(tests, ["tester", "coder", "fixer"].contains(&role), "{}: {}", role, out);
        if role == "reviewer" {
            assert!(found.contains(&"review_rounds"), "{}", out);
        }
    }
    let (_, out, _) = bench.start(&["start", &plan, "-n", "--format", "json"]);
    for line in start_lines(&out) {
        assert!(gates(&line).is_empty(), "{}", out);
        assert_eq!(line.at("unattended").as_bool(), Some(false), "{}", out);
    }
}

#[test]
fn test_WB_BUILD_423_an_unattended_reviewer_at_the_four_gates_is_the_file_unattended_gates() {
    let bench = bench();
    // The runner of the file is `ci`: the organisation's runner of the machine a schedule starts sessions on.
    let organisation = read(&bench.organisation())
        .replace("default: claude", "default: ci")
        .replace("  claude:\n", "  ci:\n");
    fs::write(bench.organisation(), organisation).unwrap();
    let plan = plan_at_every_gate(&bench, "gates");
    let l = bench.log.path.to_str().unwrap().to_string();
    bench.with_line(&format!("change_checks: '{}/checks.sh {{change}}'", l));
    // The last stamp has no end, and no session of it runs here: an attended dry run says its view past the guard of
    // WB-BUILD-428 (#718) alone.
    let view = bench.view_said("reviewer", &plan, &["--change", "7", "--ignore-held"]);

    let (status, out, err) = bench.start(&[
        "start",
        "reviewer",
        &plan,
        "--change",
        "7",
        "-n",
        "--unattended",
        "--format",
        "json",
    ]);

    assert_eq!(status, 1, "{}{}", out, err);
    common::golden::check(
        "start",
        "unattended_gates",
        &fixed_for_golden(&bench, &out, &plan, &[("reviewer", view)]),
    );
}

// ---- #788: a runner's own unattended start ----

#[test]
fn test_WB_BUILD_448_a_dry_unattended_start_on_a_runner_with_no_unattended_is_an_entry_with_the_check_start() {
    let bench = bench();
    // As WB-BUILD-421: a reviewer of a plan whose planner's session ended, which no gate of #651 refuses.
    unattended_key(&bench);
    // The runner `claude` of `ORG` with its `unattended` taken out.
    let file = fs::read_to_string(bench.organisation()).unwrap();
    let given = file
        .lines()
        .find(|line| line.starts_with("    unattended: "))
        .expect("the runner has an unattended")
        .to_string();
    fs::write(bench.organisation(), file.replace(&format!("{}\n", given), "")).unwrap();
    let path = &bench.repo.path;
    let plan = bench.plan_accepted("whole");
    let stamp = git_text(
        path,
        &[
            "log",
            "--format=%H",
            "--grep=^\\[stamp\\] planner",
            &format!("refs/watchbill/plans/{}", plan),
        ],
    )
    .expect("the planner's stamp is there");
    stamps_on_ref(
        path,
        &plan,
        &[&format!("[end] {}\nend: completed\nseconds: 60\n", stamp.trim())],
    );
    let words = [
        "start",
        "reviewer",
        plan.as_str(),
        "--change",
        "7",
        "-n",
        "--unattended",
        "--format",
        "json",
    ];

    let (status, out, err) = bench.start(&words);

    assert_eq!(status, 1, "{}{}", out, err);
    let lines = start_lines(&out);
    assert_eq!(lines.len(), 1, "{}", out);
    assert_eq!(checks(&lines[0]), vec!["start"], "{}", out);
    let entry = &lines[0].at("blocked").as_array().unwrap()[0];
    assert_eq!(entry.at("refusal").as_str(), Some("limit"), "{}", out);
    assert!(entry.at("flag").is_null(), "{}", out);
    assert!(entry.at("gate").is_null(), "{}", out);
    assert_eq!(
        entry.at("words").as_str(),
        Some(
            format!(
                "the runner 'claude' has no unattended start: a session with no person would wait at its prompt; add 'unattended' to it in {}",
                bench.organisation().display()
            )
            .as_str()
        ),
        "{}",
        out
    );

    // With `unattended` the runner is not refused for it.
    // Its words are those of `start`: a dry run checks the program as it does that of `start`.
    let file = fs::read_to_string(bench.organisation()).unwrap();
    let start = file
        .lines()
        .find(|line| line.starts_with("    start: "))
        .expect("the runner has a start")
        .to_string();
    let file = file.replace(
        &format!("{}\n", start),
        &format!("{}\n{}\n", start, start.replace("    start: ", "    unattended: ")),
    );
    fs::write(bench.organisation(), file).unwrap();
    let (status, out, err) = bench.start(&words);
    assert_eq!(status, 0, "{}{}", out, err);
    assert!(checks(&start_lines(&out)[0]).is_empty(), "{}", out);
}
