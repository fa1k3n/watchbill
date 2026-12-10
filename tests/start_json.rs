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

    let (status, out, err) = bench.start(&["start", "coder", &plan, "-n", "--unattended", "--format", "json"]);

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
