//! A wait for a person from an answer that names `person` (#796, #799): `wb start` refuses while `wb status` says the
//! plan waits, and the wait ends with the person's `[edit]` or acceptance after the answer, and with nothing else.
//!
//! `wb start` runs in the test process, through `watchbill::start_on`, with an organisation's file of the test's
//! own, as in `tests/start_json.rs`. Every pattern of `watchbill.yml` is a stand-in that writes a line to the log
//! folder when it is run, and so does the runner's program. Nothing asks the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::json::{self, Json};
use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Output;

const ROLES: [&str; 5] = ["planner", "tester", "coder", "reviewer", "fixer"];

/// The name of the plan of each test, as in the words of the requirement.
const NAME: &str = "fixed-round";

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

/// The organisation's file of `tests/golden/start/`, with no resource.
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
    reach: [api.anthropic.com:443]
    binds: [{writable: '{log}'}]
";

/// A repository set up by `wb init --yes`, whose patterns are stand-ins and whose tests are in `tests/`. Ada's key may
/// accept, start, start unattended and answer.
fn bench() -> Bench {
    let repo = repository(None);
    let log = folder_named("log");
    let org = folder_named("org");
    let home = folder_named("home");
    let state = folder_named("state");
    let l = log.path.to_str().unwrap();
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
    for (key, what) in [
        ("issue_comment", "post.sh issue {issue}"),
        ("issue_comments", "comments.sh issue {issue}"),
        ("change_comment", "post.sh change {change}"),
        ("change_comments", "comments.sh change {change}"),
        ("change_of_branch", "changes.sh {branch}"),
        ("change_text", "ctext.sh {change}"),
        ("change_comment_bodies", "cbodies.sh {change}"),
    ] {
        yml.push_str(&format!("{}: '{}/{}'\n", key, l, what));
    }
    yml.push_str("confidentiality: internal\ntests: [tests]\n");
    fs::write(config(&repo.path), yml).unwrap();
    put(&repo.path, "brake.c", "int brake(void) { return 1; }\n");
    put(&repo.path, "tests/brake_test.c", "int test_brake(void) { return 0; }\n");
    git(
        &repo.path,
        &["add", "--", ".gitignore", ".watchbill", "brake.c", "tests/brake_test.c"],
    );
    git(&repo.path, &["commit", "-q", "-m", "Watchbill"]);
    git(&repo.path, &["branch", "-M", "main"]);
    git(&repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo.path,
        &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"],
    );
    signing_as(&repo.path, "accept,start,unattended,answer");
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
    /// The plan `NAME` of one job, read by a planner round 1, with its plan's file accepted and its branch. Its hash.
    fn plan(&self) -> String {
        let path = &self.repo.path;
        let plan = plan_named(path, NAME, "The brakes hold the train on a slope of 4 %.");
        planner_read(path, &plan);
        file_on_ref(path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
        git(path, &["branch", &format!("plan-{}", NAME), "main"]);
        self.accept(&plan);
        plan
    }

    /// The same, with round 1 of each of `roles` ended.
    fn plan_after(&self, roles: &[&str]) -> String {
        let plan = self.plan();
        for role in roles {
            self.round(&plan, role, 1);
        }
        plan
    }

    fn accept(&self, plan: &str) {
        let run = wb(&self.repo.path, &["accept", "--no-commit", plan], "");
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    }

    /// An acceptance of the plan's file and no `[edit]`: the file is put on the plan's ref anew, as a planner round
    /// writes it, and `wb accept` makes its tag on that commit. (`wb accept` of a file that is accepted already would
    /// accept the work.)
    fn accept_anew(&self, plan: &str, from: &str) {
        let file = BARE_ISSUE.replace("{issue}", plan).replace("3f0c1d9e", from);
        file_on_ref(&self.repo.path, plan, &file);
        let before = acceptance_tags(&self.repo.path, plan).lines().count();
        self.accept(plan);
        let after = acceptance_tags(&self.repo.path, plan).lines().count();
        assert_eq!(after, before + 1, "wb accept made no tag");
    }

    /// A round of `role` on the plan's ref, its stamp and its end as `wb start` writes them (#366, #680): the session
    /// completed on the branch of the plan and brought nothing back.
    fn round(&self, plan: &str, role: &str, number: u64) {
        let branch = format!("plan-{}", NAME);
        let head = common::git_text(&self.repo.path, &["rev-parse", &branch]).expect("the branch of the plan");
        stamps_on_ref(
            &self.repo.path,
            plan,
            &[&format!(
                "[stamp] {0} round {1}\nrole: {0}\ntime: 2000-01-01T00:00:00Z\n",
                role, number
            )],
        );
        let stamp = common::git_text(
            &self.repo.path,
            &["rev-parse", &format!("refs/watchbill/plans/{}", plan)],
        )
        .expect("the stamp is on the plan's ref");
        stamps_on_ref(
            &self.repo.path,
            plan,
            &[&format!(
                "[end] {}\nbranch: {}\nhead: {}\nend: completed\nseconds: 5\n",
                stamp, branch, head
            )],
        );
    }

    /// The question `name` of `role`, as `wb` records it after a session, with the choices of a person and of the
    /// coder.
    fn ask(&self, plan: &str, role: &str, name: &str) {
        let who = match role {
            "planner" => plan.to_string(),
            _ => format!("{}.{}", plan, role),
        };
        stamps_on_ref(
            &self.repo.path,
            plan,
            &[&format!(
                "[questions] {0} {1}\n\n{1}: Which tests does the plan change?\n<details>\n\n1. (person) Change the \
                 plan's file.\n2. (coder) Keep them.\n\n</details>\n",
                who, name
            )],
        );
    }

    /// `wb answer` of the question: choice 1 hands the step to a person, choice 2 to the coder.
    fn answer(&self, plan: &str, role: &str, name: &str, choice: &str) {
        let question = match role {
            "planner" => name.to_string(),
            _ => format!("{}.{}", role, name),
        };
        let run = wb(&self.repo.path, &["answer", plan, &question, choice], "");
        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    }

    /// The question of `role`, answered so that the next step is a person's.
    fn handed_to_a_person(&self, plan: &str, role: &str, name: &str) {
        self.ask(plan, role, name);
        self.answer(plan, role, name, "1");
    }

    /// `wb plan edit <plan>`, with an editor that changes the line `from:` of the file.
    fn edit(&self, plan: &str) {
        let editor = self.log.path.join("editor.sh");
        script(&editor, "sed -i 's/^from: .*/from: 4a1d2e8b/' \"$1\"\n");
        git(&self.repo.path, &["config", "core.editor", editor.to_str().unwrap()]);
        git(&self.repo.path, &["checkout", "-q", &format!("plan-{}", NAME)]);
        let run = wb(&self.repo.path, &["plan", "edit", plan], "");
        git(&self.repo.path, &["checkout", "-q", "main"]);
        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        assert!(
            self.log_of(plan).lines().any(|line| line.starts_with("[edit] ")),
            "wb plan edit wrote no [edit]: {}{}",
            text(&run.stdout),
            text(&run.stderr)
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
        let organisation = self.org.path.join("organisation.yml");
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

    /// The first lines of the commits of the plan's ref, the newest first.
    fn log_of(&self, plan: &str) -> String {
        common::git_text(
            &self.repo.path,
            &["log", "--format=%s", &format!("refs/watchbill/plans/{}", plan)],
        )
        .unwrap_or_default()
    }

    /// What a refused start must leave as it was: the refs, the views and the stand-ins run (a poster or a session).
    fn everything(&self) -> [String; 3] {
        [
            common::git_text(&self.repo.path, &["for-each-ref"]).unwrap_or_default(),
            format!("{:?}", files_below(&self.state.path.join("watchbill").join("views"))),
            fs::read_to_string(self.log.path.join("calls")).unwrap_or_default(),
        ]
    }

    fn status(&self, args: &[&str]) -> String {
        let mut words = vec!["status"];
        words.extend_from_slice(args);
        let run: Output = wb(&self.repo.path, &words, "");
        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        text(&run.stdout)
    }

    /// The line of the plan in `wb status`.
    fn line(&self) -> String {
        let out = self.status(&[]);
        out.lines()
            .find(|line| line.starts_with(&format!("\t{} ", NAME)))
            .unwrap_or_else(|| panic!("no line of {}: {}", NAME, out))
            .to_string()
    }

    /// Whether `wb status <plan>` prints `waits for: person (<question>)` of an answer for a person.
    fn says_waits(&self, plan: &str) -> bool {
        self.status(&[plan])
            .lines()
            .any(|line| line.starts_with(&format!("waits for: person ({}.", plan)))
    }

    /// The object of the plan in `wb status --format json`.
    fn json(&self, plan: &str) -> Json {
        let out = self.status(&["--format", "json"]);
        json::lines(&out)
            .into_iter()
            .find(|line| line.get("number").and_then(Json::as_str) == Some(plan))
            .unwrap_or_else(|| panic!("no line of the plan {}: {}", plan, out))
    }
}

/// Every path below `folder`, in order.
fn files_below(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(at) = open.pop() {
        let Ok(entries) = fs::read_dir(&at) else { continue };
        for entry in entries {
            let path = entry.unwrap().path();
            found.push(path.display().to_string());
            if path.is_dir() {
                open.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The words of the refusal, after `limit: `.
fn words(asking: &str, question: &str) -> String {
    format!(
        "{0} waits for you: {1} {2} asks to change the plan's file (wb plan edit {0}, then wb accept {0}).",
        NAME, asking, question
    )
}

/// The arguments of `wb start <role> <plan>`, the plan by its name.
fn start_of<'a>(role: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["start", role, NAME];
    args.extend_from_slice(more);
    args
}

fn has_line(said: &str, wanted: &str) -> bool {
    said.lines().any(|line| line == wanted)
}

// ---- WB-BUILD-461: the refusal ----

#[test]
fn test_WB_BUILD_461_start_of_every_role_attended_or_unattended_is_refused_naming_the_plan_the_question_and_the_step_and_writes_nothing(
) {
    let bench = bench();
    let plan = bench.plan_after(&["tester", "coder", "reviewer"]);
    bench.handed_to_a_person(&plan, "tester", "q1");
    let before = bench.everything();

    for role in ROLES {
        for more in [&[][..], &["--unattended"]] {
            let args = start_of(role, more);
            let (status, out, err) = bench.start(&args);
            assert_eq!(status, 1, "{:?}: {}{}", args, out, err);
            assert!(
                has_line(&err, &format!("wb start {}: limit: {}", role, words("tester", "q1"))),
                "{:?}: {}{}",
                args,
                out,
                err
            );
            assert_eq!(bench.everything(), before, "{:?} wrote: {}{}", args, out, err);
        }
    }
}

#[test]
fn test_WB_BUILD_461_the_refusal_names_the_role_that_asked_and_the_number_of_its_question() {
    for (asking, question) in [("coder", "q2"), ("reviewer", "q3"), ("planner", "q1")] {
        let bench = bench();
        let plan = bench.plan_after(&["tester", "coder", "reviewer"]);
        bench.handed_to_a_person(&plan, asking, question);
        assert!(bench.says_waits(&plan), "{}", bench.status(&[&plan]));

        let (status, out, err) = bench.start(&start_of("coder", &[]));

        assert_eq!(status, 1, "{}: {}{}", asking, out, err);
        assert!(
            has_line(&err, &format!("wb start coder: limit: {}", words(asking, question))),
            "{}: {}{}",
            asking,
            out,
            err
        );
    }
}

/// For each state of the plan's ref, `wb start` refuses where `wb status <plan>` says the wait, and not where it does
/// not.
#[test]
fn test_WB_BUILD_461_start_refuses_for_the_wait_exactly_where_wb_status_says_it() {
    let refused = |bench: &Bench| {
        let (_, out, err) = bench.start(&start_of("coder", &["-n"]));
        format!("{}{}", out, err).contains("waits for you")
    };
    let check = |bench: &Bench, plan: &str, state: &str, waits: bool| {
        assert_eq!(bench.says_waits(plan), waits, "{}: {}", state, bench.status(&[plan]));
        assert_eq!(refused(bench), waits, "{}: wb start and wb status disagree", state);
    };

    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    check(&bench, &plan, "no question", false);
    bench.ask(&plan, "tester", "q1");
    check(&bench, &plan, "an open question", false);
    bench.answer(&plan, "tester", "q1", "2");
    check(&bench, &plan, "an answer for a role", false);
    bench.handed_to_a_person(&plan, "tester", "q2");
    check(&bench, &plan, "an answer for a person", true);
    bench.ask(&plan, "tester", "q3");
    bench.answer(&plan, "tester", "q3", "2");
    check(&bench, &plan, "a newer answer for a role", false);
    bench.handed_to_a_person(&plan, "tester", "q4");
    check(&bench, &plan, "a newer answer for a person", true);
    bench.accept_anew(&plan, "4a1d2e8b");
    check(&bench, &plan, "an acceptance after the answer", false);
    bench.handed_to_a_person(&plan, "tester", "q5");
    check(&bench, &plan, "an answer after that acceptance", true);
}

/// A question that the person asked back (#732) lifts no refusal: whichever came first, an answer that names `person`
/// is shown and enforced until the person has acted, and then the plan waits for the role that was asked.
#[test]
fn test_WB_BUILD_461_an_ask_back_beside_an_answer_for_a_person_does_not_lift_the_refusal() {
    for ask_back_first in [true, false] {
        let bench = bench();
        let plan = bench.plan_after(&["tester", "coder"]);
        let ask_back = || {
            bench.ask(&plan, "tester", "q1");
            let run = wb(&bench.repo.path, &["answer", &plan], "? which tests\n");
            assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        };
        if ask_back_first {
            ask_back();
            bench.handed_to_a_person(&plan, "coder", "q1");
        } else {
            bench.handed_to_a_person(&plan, "coder", "q1");
            ask_back();
        }

        assert_waits(&bench, &plan, "coder.q1");
        let json = bench.json(&plan);
        let name = format!("{}.coder.q1", plan);
        assert_eq!(json.at("move").as_str(), Some("person"), "{:?}", json);
        assert_eq!(json.at("waits_for").at("reason").as_str(), Some("answer"), "{:?}", json);
        assert_eq!(
            json.at("waits_for").at("name").as_str(),
            Some(name.as_str()),
            "{:?}",
            json
        );
        assert!(bench.status(&[]).contains("Plans waiting for you:\n"));
        let before = bench.everything();
        for role in ROLES {
            for more in [&[][..], &["-n"]] {
                let args = start_of(role, more);
                let (status, out, err) = bench.start(&args);
                assert_eq!(status, 1, "{:?}: {}{}", args, out, err);
                assert!(
                    format!("{}{}", out, err).contains(&words("coder", "q1")),
                    "{:?}: {}{}",
                    args,
                    out,
                    err
                );
                assert_eq!(bench.everything(), before, "{:?} wrote: {}{}", args, out, err);
            }
        }

        // The person acts: that wait ends, and the question asked back is the tester's to ask again.
        bench.accept_anew(&plan, "4a1d2e8b");
        assert!(!bench.says_waits(&plan), "{}", bench.status(&[&plan]));
        let json = bench.json(&plan);
        assert_eq!(json.at("move").as_str(), Some("agent"), "{:?}", json);
        assert_eq!(json.at("waits_for").at("role").as_str(), Some("tester"), "{:?}", json);
        let (_, out, err) = bench.start(&start_of("tester", &["-n"]));
        assert!(!format!("{}{}", out, err).contains("waits for you"), "{}{}", out, err);
    }
}

/// The same with a third question open, that nobody has answered: the answer that waits for a person decides, not the
/// question open; and once the person has acted, the ask-back does.
#[test]
fn test_WB_ANSWER_261_an_answer_for_a_person_comes_before_the_ask_back_and_a_third_question_that_is_open() {
    let bench = bench();
    let plan = bench.plan_after(&["tester", "coder"]);
    bench.handed_to_a_person(&plan, "coder", "q1");
    bench.ask(&plan, "tester", "q1");
    let run = wb(&bench.repo.path, &["answer", &plan], "? which tests\n");
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    bench.ask(&plan, "coder", "q2");

    assert_waits(&bench, &plan, "coder.q1");
    let json = bench.json(&plan);
    assert_eq!(json.at("move").as_str(), Some("person"), "{:?}", json);
    assert_eq!(json.at("waits_for").at("reason").as_str(), Some("answer"), "{:?}", json);
    let list = bench.status(&[]);
    assert!(list.contains("Plans waiting for you:\n"), "{}", list);
    assert!(list.contains("2 questions open"), "{}", list);
    assert!(list.contains("to answer its questions)"), "{}", list);
    let short = bench.status(&["-s"]);
    assert_eq!(short.get(1..2), Some("W"), "{}", short);

    bench.accept_anew(&plan, "4a1d2e8b");
    let json = bench.json(&plan);
    assert_eq!(json.at("move").as_str(), Some("agent"), "{:?}", json);
    assert_eq!(json.at("waits_for").at("role").as_str(), Some("tester"), "{:?}", json);
    let name = format!("{}.tester.q1", plan);
    assert_eq!(
        json.at("waits_for").at("name").as_str(),
        Some(name.as_str()),
        "{:?}",
        json
    );
}

#[test]
fn test_WB_BUILD_461_a_plan_that_is_done_is_not_refused_for_a_wait() {
    let bench = bench();
    let plan = bench.plan_after(&["tester", "coder"]);
    bench.handed_to_a_person(&plan, "coder", "q1");
    let branch = format!("plan-{}", NAME);
    git(&bench.repo.path, &["checkout", "-q", &branch]);
    put(&bench.repo.path, "brake.c", "int brake(void) { return 2; }\n");
    git(&bench.repo.path, &["add", "--", "brake.c"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "The brakes"]);
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    git(&bench.repo.path, &["merge", "-q", "--no-edit", &branch]);
    git(&bench.repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert!(!bench.says_waits(&plan), "{}", bench.status(&[&plan]));

    let (_, out, err) = bench.start(&start_of("coder", &["-n"]));

    assert!(!format!("{}{}", out, err).contains("waits for you"), "{}{}", out, err);
}

/// A session's `needs_person` with no stamp after it is a wait too in `wb status`, but not this refusal.
#[test]
fn test_WB_BUILD_461_a_needs_person_is_not_refused_as_a_wait_and_keeps_its_hint_and_its_gate() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    stamps_on_ref(
        &bench.repo.path,
        &plan,
        &[&format!(
            "[needs_person] {}.tester\n\nThe bench gives a torque the requirement does not name.\n",
            plan
        )],
    );
    let status = bench.status(&[&plan]);
    assert!(status.contains("\nwaits for: person (The bench gives"), "{}", status);
    assert!(
        status.contains(&format!(
            "(use \"wb start coder {}\" to go on once a person has acted)",
            NAME
        )),
        "{}",
        status
    );

    let (code, out, err) = bench.start(&start_of("coder", &["-n"]));
    assert_eq!(code, 0, "{}{}", out, err);
    assert!(!format!("{}{}", out, err).contains("waits for you"), "{}{}", out, err);

    let (code, out, err) = bench.start(&start_of("coder", &["-n", "--unattended", "--format", "json"]));
    assert_eq!(code, 1, "{}{}", out, err);
    let line = json::parse(out.trim_end()).unwrap_or_else(|e| panic!("{:?}: {}", e, out));
    let entries = line.at("blocked").as_array().unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry.at("gate").as_str() == Some("needs_person")),
        "{}",
        out
    );
    assert!(
        entries.iter().all(|entry| entry.at("check").as_str() != Some("waits")),
        "{}",
        out
    );
}

#[test]
fn test_WB_BUILD_461_take_back_prompt_stamp_and_parts_go_on_as_before_while_the_plan_waits() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    let flags = ["--prompt", "--parts", "--take-back", "--stamp"];
    let before: Vec<i32> = flags
        .iter()
        .map(|flag| bench.start(&start_of("coder", &[flag])).0)
        .collect();
    bench.handed_to_a_person(&plan, "tester", "q1");
    assert!(bench.says_waits(&plan), "{}", bench.status(&[&plan]));

    for (flag, status) in flags.iter().zip(before) {
        let (code, out, err) = bench.start(&start_of("coder", &[flag]));
        assert_eq!(code, status, "{}: {}{}", flag, out, err);
        assert!(!err.contains("waits for you"), "{}: {}", flag, err);
        assert!(!out.contains("limit: fixed-round waits"), "{}: {}", flag, out);
    }
}

// ---- WB-BUILD-462: the dry run ----

#[test]
fn test_WB_BUILD_462_a_dry_run_lists_the_wait_on_a_blocked_line_ends_with_1_and_writes_nothing() {
    let bench = bench();
    let plan = bench.plan_after(&["tester", "coder", "reviewer"]);
    bench.handed_to_a_person(&plan, "tester", "q1");
    let before = bench.everything();

    for role in ROLES {
        for more in [&["-n"][..], &["-n", "--unattended"]] {
            let args = start_of(role, more);
            let (status, out, err) = bench.start(&args);
            assert_eq!(status, 1, "{:?}: {}{}", args, out, err);
            assert!(
                has_line(&out, &format!("blocked: limit: {}", words("tester", "q1"))),
                "{:?}: {}{}",
                args,
                out,
                err
            );
        }
    }
    assert_eq!(bench.everything(), before);
}

#[test]
fn test_WB_BUILD_462_the_json_form_of_the_wait_is_the_file_waits_for_a_person() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");

    let (status, out, err) = bench.start(&start_of("coder", &["-n", "--unattended", "--format", "json"]));

    assert_eq!(status, 1, "{}{}", out, err);
    // The plan's hash and its name are each `<plan>` in the file.
    common::golden::check(
        "start",
        "waits_for_a_person",
        &out.replace(&plan, "<plan>").replace(NAME, "<plan>"),
    );
}

// ---- WB-BUILD-463: once the wait has ended ----

#[test]
fn test_WB_BUILD_463_after_the_person_s_edit_and_the_new_acceptance_the_role_that_follows_starts() {
    let bench = bench();
    // A session starts here, in the test program, and only the program `wb` runs the proxy: the runner reaches no host.
    let file = bench.org.path.join("organisation.yml");
    let org = read(&file).replace("reach: [api.anthropic.com:443]", "reach: []");
    assert!(org.contains("reach: []"), "{}", org);
    fs::write(&file, org).unwrap();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");
    let (status, out, err) = bench.start(&start_of("coder", &["--unattended"]));
    assert_eq!(status, 1, "{}{}", out, err);
    assert!(err.contains("waits for you"), "{}{}", out, err);
    bench.edit(&plan);
    bench.accept(&plan);

    let (status, out, err) = bench.start(&start_of("coder", &[]));

    assert_eq!(status, 0, "{}{}", out, err);
    assert!(!err.contains("waits for you"), "{}", err);
    assert!(
        bench.everything()[2].lines().any(|line| line.starts_with("session ")),
        "no session was started: {}{}",
        out,
        err
    );
    assert!(
        bench
            .log_of(&plan)
            .lines()
            .any(|line| line.starts_with("[stamp] coder round 1")),
        "{}",
        bench.log_of(&plan)
    );
}

// ---- WB-STATUS-441: what ends the wait ----

/// The plan's line, the long form and the JSON form say no wait for a person, and name `role` next.
fn assert_ended(bench: &Bench, plan: &str, role: &str) {
    let line = bench.line();
    assert!(!line.contains("waits for person"), "{}", line);
    assert!(
        line.ends_with(&format!("next: {0} round 1 (wb start {0} {1})", role, NAME)),
        "{}",
        line
    );
    assert!(!bench.says_waits(plan), "{}", bench.status(&[plan]));
    let json = bench.json(plan);
    assert_ne!(json.at("person_move").as_str(), Some("waits"), "{:?}", json);
    assert_eq!(
        json.at("waits_for").get("role").and_then(Json::as_str),
        Some(role),
        "{:?}",
        json
    );
}

/// The wait holds on the plan's line, in the long form and in the JSON form.
fn assert_waits(bench: &Bench, plan: &str, question: &str) {
    let line = bench.line();
    let name = format!("{}.{}", plan, question);
    assert!(line.contains(&format!("waits for person ({})", name)), "{}", line);
    let long = bench.status(&[plan]);
    assert!(long.contains(&format!("\nwaits for: person ({})\n", name)), "{}", long);
    let json = bench.json(plan);
    assert_eq!(json.at("person_move").as_str(), Some("waits"), "{:?}", json);
    assert_eq!(json.at("waits_for").at("role").as_str(), Some("person"), "{:?}", json);
}

#[test]
fn test_WB_STATUS_441_an_acceptance_after_the_answer_ends_the_wait_and_status_names_the_next_role() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");
    assert_waits(&bench, &plan, "tester.q1");

    bench.accept_anew(&plan, "4a1d2e8b");

    assert_ended(&bench, &plan, "coder");
}

#[test]
fn test_WB_STATUS_441_an_edit_after_the_answer_ends_the_wait_with_no_acceptance_yet() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");
    assert_waits(&bench, &plan, "tester.q1");

    bench.edit(&plan);

    let line = bench.line();
    assert!(!line.contains("waits for person"), "{}", line);
    assert!(!bench.says_waits(&plan), "{}", bench.status(&[&plan]));
    let json = bench.json(&plan);
    let waits_for = json.at("waits_for");
    let said = |key: &str| waits_for.get(key).and_then(Json::as_str);
    assert_ne!(
        (said("role"), said("reason")),
        (Some("person"), Some("answer")),
        "{:?}",
        json
    );
}

#[test]
fn test_WB_STATUS_441_after_an_edit_and_a_new_acceptance_status_names_the_next_role() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");

    bench.edit(&plan);
    bench.accept(&plan);

    assert_ended(&bench, &plan, "coder");
}

/// Guard: a stamp on the ref after the answer, of a person or unattended, does not end the wait, and neither does a
/// planner round's plan's file.
#[test]
fn test_WB_STATUS_441_a_round_s_stamp_or_a_planner_s_file_after_the_answer_does_not_end_the_wait() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");

    bench.round(&plan, "coder", 1);
    assert_waits(&bench, &plan, "tester.q1");

    stamps_on_ref(
        &bench.repo.path,
        &plan,
        &["[stamp] reviewer round 1\nrole: reviewer\ntime: 2000-01-01T00:00:00Z\nstarted: unattended\n"],
    );
    end_of_last_stamp(&bench.repo.path, &plan);
    assert_waits(&bench, &plan, "tester.q1");

    bench.round(&plan, "planner", 2);
    file_on_ref(&bench.repo.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    let line = bench.line();
    assert!(
        line.contains(&format!("waits for person ({}.tester.q1)", plan)),
        "{}",
        line
    );
}

/// Guard: an `[edit]` and an acceptance before the answer leave the wait.
#[test]
fn test_WB_STATUS_441_an_edit_or_an_acceptance_before_the_answer_leaves_the_wait() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.ask(&plan, "tester", "q1");
    bench.edit(&plan);
    bench.accept(&plan);

    bench.answer(&plan, "tester", "q1", "1");

    assert_waits(&bench, &plan, "tester.q1");
}

/// Guard: an acceptance's tag that does not check against `.watchbill/signers` leaves the wait.
#[test]
fn test_WB_STATUS_441_an_acceptance_that_does_not_count_leaves_the_wait() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");
    let before = acceptance_tags(&bench.repo.path, &plan);
    // An acceptance as `wb accept` makes it, then its tag signed again by a key that is not in the list.
    bench.accept_anew(&plan, "4a1d2e8b");
    let tags = acceptance_tags(&bench.repo.path, &plan);
    let made = tags
        .lines()
        .find(|tag| !before.lines().any(|old| old == *tag))
        .expect("the tag of the new acceptance");
    let raw = common::git_text(&bench.repo.path, &["cat-file", "tag", made]).unwrap();
    let message = raw.split_once("\n\n").unwrap().1.split("-----BEGIN ").next().unwrap();
    let signing_key = format!("user.signingkey={}", test_key(&bench.repo.path, "eve").display());
    let short = made.strip_prefix("refs/tags/").unwrap();
    let target = format!("refs/watchbill/plans/{}", plan);
    let run = git_with(
        &bench.repo.path,
        &[
            "-c",
            &signing_key,
            "tag",
            "-s",
            "-f",
            "--cleanup=verbatim",
            "-F",
            "-",
            short,
            &target,
        ],
        &[],
        message.as_bytes(),
    );
    assert!(run.status.success(), "{}", text(&run.stderr));

    let line = bench.line();
    assert!(
        line.contains(&format!("waits for person ({}.tester.q1)", plan)),
        "{}",
        line
    );
    assert!(bench.says_waits(&plan), "{}", bench.status(&[&plan]));
}

/// A tag in the folder of the plan's acceptances, signed by a key that may accept, whose message is not an acceptance
/// `wb accept` wrote: it accepts nothing, and leaves the wait (the review of #830, f1).
#[test]
fn test_WB_STATUS_441_a_signed_tag_whose_message_is_no_acceptance_leaves_the_wait() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");
    let tag = format!("watchbill/accept/{}/z", plan);
    let target = format!("refs/watchbill/plans/{}", plan);

    git(&bench.repo.path, &["tag", "-s", "-m", "anything", &tag, &target]);

    assert_waits(&bench, &plan, "tester.q1");
    let (status, out, err) = bench.start(&start_of("coder", &[]));
    assert_eq!(status, 1, "{}{}", out, err);
    assert!(err.contains("waits for you"), "{}{}", out, err);
}

/// Guard: a comment of the tracker that says `[accepted]` is a copy, and ends nothing.
#[test]
fn test_WB_STATUS_441_an_accepted_comment_of_the_tracker_does_not_end_the_wait() {
    let bench = bench();
    let plan = bench.plan_after(&["tester"]);
    bench.handed_to_a_person(&plan, "tester", "q1");

    script(
        &bench.log.path.join("comments.sh"),
        &format!("echo '[accepted] {}'\n", plan),
    );

    assert_waits(&bench, &plan, "tester.q1");
}
