//! What a session ran to test (#827): `wb start` of the tester, the coder and the fixer gives the session the file
//! `/run/watchbill/tests_run`, `{tests_run}` of its prompt, and the signed end of its round holds a line
//! `tests run:` for each command the session wrote there, or `tests run: none`; `wb status` says of a round that ran
//! none that it ran none.
//!
//! The session is a stand-in, as in tests/view.rs. A test that needs bubblewrap checks first that it can.

#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Whether bubblewrap can make a sandbox on this machine, by the check `wb` makes itself. A test that needs
/// it says on standard error that it checked nothing, and why.
fn sandbox(test: &str) -> bool {
    match watchbill::view::works(Path::new(watchbill::view::BWRAP)) {
        Ok(()) => true,
        // For the container and release checks (#202): a sandbox that cannot be made is a failure, not a skip.
        Err(why) if std::env::var_os("WB_TEST_REQUIRE_SANDBOX").is_some_and(|value| value == "1") => {
            panic!(
                "{}: WB_TEST_REQUIRE_SANDBOX=1, and bubblewrap cannot make a sandbox here: {}",
                test, why
            )
        }
        Err(why) => {
            eprintln!(
                "{}: nothing checked, bubblewrap cannot make a sandbox here: {}",
                test, why
            );
            false
        }
    }
}

/// A repository made for a test, the folder of its stand-ins, the organisation's file in a folder of its own,
/// a home folder, a folder bound read-only, and the state folder.
struct Bench {
    repo: Folder,
    log: Folder,
    org: Folder,
    home: Folder,
    #[allow(dead_code)]
    ro: Folder,
    state: Folder,
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The organisation's file: `stand-in` starts `session.sh` of the log folder, bound writable, with the folder
/// `ro` bound read-only and `~/.runner` bound from the home folder; it is cleared for the planner.
const ORG: &str = "levels: [public, internal]
default: stand-in
runners:
  stand-in:
    tools: this machine
    model: a stand-in
    agreement: none
    up_to: internal
    planner:
      up_to: public
      model: claude-opus-5-5
      effort: high
    start: ['{log}/session.sh', '{model}', '{effort}', '{prompt}']
    unattended: ['{log}/session.sh', '{model}', '{effort}', '{prompt}']
    reach: []
    binds: [{writable: '{log}'}, '{ro}', '~/.runner']
";

/// The plan's file of issue 54: it may change `src/brake.c`, `tests/test_brake.c` and `src/new.c`, which is
/// not there yet; the tester and the build read `src/brake.h` and the folder `include`.
const ISSUE_54: &str = "issue: '54'
from: 3f0c1d9e
requirements: []
interface: |
  none
changes: [src/brake.c, tests/test_brake.c, src/new.c]
reads:
  tester: [src/brake.h, include]
  coder: [src/brake.h, include]
  reviewer: [src/brake.h]
  fixer: [src/brake.h]
existing_tests_changed: []
questions: []
";

/// A repository set up by `wb init --yes`, with the patterns stand-ins, `build_files: [build]`, the code
/// committed in two commits (the second changes `src/secret.c`, so that the history holds an older one), and
/// the accepted file of issue 54 committed on the branch `plan-54`, which is checked out.
fn bench() -> Bench {
    bench_for(ISSUE_54, BUILD_FILES)
}

/// `build_files` of the bench: a folder, a file under a folder of its own, and a file that `reads` lists too.
const BUILD_FILES: &str = "[build, tools/flags.mk, src/brake.h]";

/// The same, with `issue_54` as the text of the plan's file of 54.
fn bench_for(issue_54: &str, build_files: &str) -> Bench {
    let repo = repository(Some("ssh://example.invalid/brakes/controller.git"));
    // The stamp is pushed before the session (#236): to a bare repository of the test, never the network.
    push_beside(&repo.path);
    let log = folder_named("log");
    let org = folder_named("org");
    let home = folder_named("home");
    let ro = folder_named("ro");
    let state = folder_named("state");
    let l = log.path.to_str().unwrap();
    script(&log.path.join("post.sh"), &format!("echo \"post $1 $2\" >> {l}/calls\ncat > {l}/posted-$1-$2\nexit $(cat {l}/post.status 2>/dev/null || echo 0)\n"));
    script(
        &log.path.join("comments.sh"),
        &format!("echo \"comments $1 $2\" >> {l}/calls\ncat {l}/comments-$1-$2 2>/dev/null\nexit 0\n"),
    );
    // The issue's text alone, by `issue_text`, and its whole comments, for the planner (#295): what the test leaves in
    // `text-<issue>` and `bodies-<issue>`, else a line of text and no comment. `issue_address` prints a line for a title.
    script(
        &log.path.join("text.sh"),
        &format!("echo \"text $1\" >> {l}/calls\nif [ -f {l}/text-$1 ]; then cat {l}/text-$1; else echo \"The text of issue $1.\"; fi\nexit $(cat {l}/text.status 2>/dev/null || echo 0)\n"),
    );
    // What the test leaves in `address-<issue>` and
    // `bodies-<issue>`, else a line of text and no comment.
    script(
        &log.path.join("address.sh"),
        &format!("echo \"address $1\" >> {l}/calls\nif [ -f {l}/address-$1 ]; then cat {l}/address-$1; else echo \"The text of issue $1.\"; fi\nexit $(cat {l}/address.status 2>/dev/null || echo 0)\n"),
    );
    script(&log.path.join("bodies.sh"), &format!("echo \"bodies $1\" >> {l}/calls\ncat {l}/bodies-$1 2>/dev/null\nexit $(cat {l}/bodies.status 2>/dev/null || echo 0)\n"));
    // The change's description alone, by `change_text`, and its whole comments, for the review and the fix (#153): what
    // the test leaves in `ctext-<change>` and `cbodies-<change>`, else a line of text and no comment.
    script(
        &log.path.join("ctext.sh"),
        &format!("echo \"ctext $1\" >> {l}/calls\nif [ -f {l}/ctext-$1 ]; then cat {l}/ctext-$1; else echo \"The description of change $1.\"; fi\nexit $(cat {l}/ctext.status 2>/dev/null || echo 0)\n"),
    );
    script(&log.path.join("cbodies.sh"), &format!("echo \"cbodies $1\" >> {l}/calls\ncat {l}/cbodies-$1 2>/dev/null\nexit $(cat {l}/cbodies.status 2>/dev/null || echo 0)\n"));
    script(
        &log.path.join("changes.sh"),
        &format!("echo \"changes $1\" >> {l}/calls\necho 174\nexit 0\n"),
    );
    script(&log.path.join("ssh.sh"), &format!("echo ssh >> {l}/network\nexit 1\n"));
    script(
        &log.path.join("session.sh"),
        &format!("echo start >> {l}/calls\nexit 0\n"),
    );
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    git(&repo.path, &["config", "core.sshCommand", &format!("{}/ssh.sh", l)]);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml = read(&config(&repo.path));
    for line in [
        format!("issue_comment: '{}/post.sh issue {{issue}}'", l),
        format!("issue_comments: '{}/comments.sh issue {{issue}}'", l),
        format!("change_comment: '{}/post.sh change {{change}}'", l),
        format!("change_comments: '{}/comments.sh change {{change}}'", l),
        format!("change_of_branch: '{}/changes.sh {{branch}}'", l),
        format!("issue_address: '{}/address.sh {{issue}}'", l),
        format!("issue_text: '{}/text.sh {{issue}}'", l),
        format!("issue_comment_bodies: '{}/bodies.sh {{issue}}'", l),
        format!("change_text: '{}/ctext.sh {{change}}'", l),
        format!("change_comment_bodies: '{}/cbodies.sh {{change}}'", l),
        "change_address: 'server {change}'".to_string(),
        "confidentiality: public".to_string(),
        format!("build_files: {}", build_files),
    ] {
        yml.push_str(&format!("{}\n", line));
    }
    fs::write(config(&repo.path), yml).unwrap();
    put(&repo.path, "src/brake.c", "int brake(void) { return 1; }\n");
    put(&repo.path, "src/brake.h", "int brake(void);\n");
    put(&repo.path, "src/secret.c", "the first secret\n");
    put(&repo.path, "include/a.h", "#define A 1\n");
    put(&repo.path, "include/b.h", "#define B 2\n");
    put(&repo.path, "tests/test_brake.c", "int main(void) { return 0; }\n");
    put(&repo.path, "build/Makefile", "all:\n");
    put(&repo.path, "tools/flags.mk", "FLAGS = -O2\n");
    git(
        &repo.path,
        &[
            "add",
            "--",
            ".gitignore",
            ".watchbill",
            "src",
            "include",
            "tests",
            "build",
            "tools",
        ],
    );
    git(&repo.path, &["commit", "-q", "-m", "Watchbill and the code"]);
    put(&repo.path, "src/secret.c", "the second secret\n");
    git(&repo.path, &["commit", "-q", "-a", "-m", "The secret, again"]);
    git(&repo.path, &["branch", "-M", "main"]);
    git(&repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo.path,
        &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"],
    );
    // Nothing that needs a signature counts without `.watchbill/signers` on the default branch (#323). Ada also holds
    // the role `answer`, for the tests of `wb answer` after a start (#238).
    signing_as(&repo.path, "accept,start,answer");
    // Issue 99 has no file: its branch is there for a role started alone, and its ref, which a start needs (#766).
    git(&repo.path, &["branch", "plan-99"]);
    issue_ref(&repo.path, "99");
    git(&repo.path, &["checkout", "-q", "-b", "plan-54"]);
    // The plan's file is on the plan's ref, accepted there; nothing is committed on the branch (#404).
    file_on_ref(&repo.path, "54", issue_54);
    let run = wb(&repo.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    put(&ro.path, "kept.txt", "read me\n");
    put(&home.path, "secret.txt", "the home's own\n");
    put(&home.path, ".runner/settings", "the runner's own\n");
    let text = ORG.replace("{log}", l).replace("{ro}", ro.path.to_str().unwrap());
    fs::write(org.path.join("organisation.yml"), text).unwrap();
    Bench {
        repo,
        log,
        org,
        home,
        ro,
        state,
    }
}

#[allow(dead_code)]
impl Bench {
    fn at(&self, name: &str) -> PathBuf {
        self.log.path.join(name)
    }

    fn organisation(&self) -> PathBuf {
        self.org.path.join("organisation.yml")
    }

    /// What a stand-in left in the log folder, or an empty text.
    fn left(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_default()
    }

    fn calls(&self) -> Vec<String> {
        self.left("calls").lines().map(str::to_string).collect()
    }

    fn started(&self) -> bool {
        self.calls().iter().any(|call| call == "start")
    }

    fn any_posted(&self) -> bool {
        self.calls().iter().any(|call| call.starts_with("post "))
    }

    fn posted(&self) -> String {
        self.left("posted-issue-54")
    }

    /// The session: a script run in the view, after it notes that it started. `{log}` is the log folder.
    fn session(&self, body: &str) {
        let l = self.log.path.to_str().unwrap();
        let s = self.state.path.to_str().unwrap();
        script(
            &self.at("session.sh"),
            &format!(
                "echo start >> {l}/calls\n{}",
                body.replace("{log}", l).replace("{state}", s)
            ),
        );
    }

    fn start_by(&self, sandbox: &Path, args: &[&str]) -> Output {
        let mut err = Vec::new();
        let mut run = self.start_saying(sandbox, args, &mut err);
        run.stderr = err;
        run
    }

    /// The same, with standard error written to `err` as it is said, where a session can wait for it (#288); the
    /// `stderr` of the output is empty.
    fn start_saying(&self, sandbox: &Path, args: &[&str], err: &mut dyn std::io::Write) -> Output {
        use std::os::unix::process::ExitStatusExt;
        let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
        let organisation = self.organisation();
        let machine = watchbill::Machine {
            organisation: &organisation,
            terminal: true,
            state: Some(&self.state.path),
            sandbox,
            home: Some(&self.home.path),
        };
        let mut out = Vec::new();
        let status = watchbill::start_on(&args, &self.repo.path, &machine, &mut out, err);
        Output {
            status: std::process::ExitStatus::from_raw(status << 8),
            stdout: out,
            stderr: Vec::new(),
        }
    }

    fn start(&self, args: &[&str]) -> Output {
        self.start_by(Path::new(watchbill::view::BWRAP), args)
    }

    fn git_text(&self, args: &[&str]) -> String {
        let run = Command::new("git")
            .arg("-C")
            .arg(&self.repo.path)
            .args(args)
            .env_clear()
            .envs(env())
            .output()
            .unwrap();
        assert!(run.status.success(), "git {:?}: {}", args, text(&run.stderr));
        text(&run.stdout)
    }

    fn head(&self) -> String {
        self.git_text(&["rev-parse", "HEAD"]).trim().to_string()
    }

    /// The folders below `<state>/watchbill/<kind>`, by name.
    fn below(&self, kind: &str) -> Vec<PathBuf> {
        let Ok(found) = fs::read_dir(self.state.path.join("watchbill").join(kind)) else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = found.map(|entry| entry.unwrap().path()).collect();
        found.sort();
        found
    }
}


/// What a kept view is made with in a test.
struct Keep<'a> {
    /// The name of the session's folder, `<time>-<role>-<issue>`.
    session: &'a str,
    role: &'a str,
    round: u32,
    /// The subjects of the commits made in the view.
    commits: &'a [&'a str],
    /// The paths left uncommitted in the view.
    uncommitted: &'a [&'a str],
    /// The text of `outcome`.
    outcome: &'a str,
}

/// A view of the bench made as `wb` makes it, with what `keep` says in it, and the session's folder as a start
/// leaves it, with no `back`: the `wb` that ran it was ended.
fn keep(bench: &Bench, keep: &Keep) -> (PathBuf, PathBuf) {
    let below = bench.state.path.join("watchbill").join("views");
    let made = watchbill::view::make(&bench.root(), &["src/brake.c".to_string()], &below, keep.session).unwrap();
    for (number, subject) in keep.commits.iter().enumerate() {
        let path = format!("made-{}.c", number);
        put(&made.folder, &path, "int made;\n");
        git(&made.folder, &["add", "--", &path]);
        git(
            &made.folder,
            &[
                "-c",
                "user.name=Ada Lovelace",
                "-c",
                "user.email=ada@example.org",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "maintenance.auto=false",
                "commit",
                "-q",
                "-m",
                subject,
            ],
        );
    }
    for path in keep.uncommitted {
        put(&made.folder, path, "left\n");
    }
    let session = bench.state.path.join("watchbill").join("sessions").join(keep.session);
    fs::create_dir_all(&session).unwrap();
    // The stamp's `view:`, as the start of that role would have posted it: a take-back decides by it (#202).
    let issue = keep.session.rsplit('-').next().unwrap();
    let view = view_line_of(bench, keep.role, issue);
    fs::write(
        session.join("stamp"),
        format!("[stamp] {} round {}\nview: {}\n", keep.role, keep.round, view),
    )
    .unwrap();
    fs::write(session.join("outcome"), keep.outcome).unwrap();
    fs::write(
        session.join("folder"),
        format!(
            "folder: {}\nbase: {}\nhead: {}\nbranch: {}\nissue: {}\n",
            made.folder.display(),
            made.base,
            made.head,
            made.branch,
            keep.session.rsplit('-').next().unwrap()
        ),
    )
    .unwrap();
    (made.folder, session)
}

/// The line `view:` of the stamp of `role` for `issue`, as `wb prompt --stamp` gives it, or `none`.
fn view_line_of(bench: &Bench, role: &str, issue: &str) -> String {
    let mut words = vec![role, issue, "--round", "1", "--stamp"];
    match role {
        "planner" => words.extend(["--runner", "stand-in"]),
        "reviewer" | "fixer" => words.extend(["--change", "174"]),
        _ => {}
    }
    let run = prompt_with(&bench.repo.path, &bench.organisation(), &words);
    line_of(&text_of(&run.stdout), "view").unwrap_or_else(|| "none".to_string())
}

/// A commit made in a kept view, as a session makes it. The path is added with `-f`, as the planner adds its plan's
/// file, which the view ignores as the checkout does (WB-ROLE-50, #662).
fn commit_in(view: &Path, path: &str, text: &str, subject: &str) {
    put(view, path, text);
    git(view, &["add", "-f", "--", path]);
    git(
        view,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
            "commit",
            "-q",
            "-m",
            subject,
        ],
    );
}

/// A process ID that is gone: a child that ended and was waited for.
fn gone_pid() -> u32 {
    let mut child = Command::new("true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

/// The tip of the plan's ref of 54 in the checkout, or none.
fn plan_tip(bench: &Bench) -> Option<String> {
    git_text(
        &bench.repo.path,
        &["rev-parse", "--verify", "-q", "refs/watchbill/plans/54"],
    )
}

/// The message of a commit.
fn message_of(bench: &Bench, commit: &str) -> String {
    bench.git_text(&["log", "-1", "--format=%B", commit])
}

/// The commit on the plan's ref of 54 whose message starts with `first`, the newest of them.
fn on_ref_starting(bench: &Bench, first: &str) -> String {
    let commits = bench.git_text(&["rev-list", "refs/watchbill/plans/54"]);
    commits
        .lines()
        .find(|commit| bench.git_text(&["log", "-1", "--format=%B", commit]).starts_with(first))
        .unwrap_or_else(|| panic!("no commit on the ref starts with {}", first))
        .to_string()
}

/// The commits `[end] <stamp>` on the plan's ref of 54.
fn ends_of(bench: &Bench, stamp: &str) -> Vec<String> {
    let grep = format!("--grep=^\\[end\\] {}", stamp);
    bench
        .git_text(&["log", "--format=%H", &grep, "refs/watchbill/plans/54"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// The values of the lines `<name>: ` of a message, in order.
fn values_of(message: &str, name: &str) -> Vec<String> {
    let prefix = format!("{}: ", name);
    message
        .lines()
        .filter_map(|line| line.strip_prefix(prefix.as_str()))
        .map(str::to_string)
        .collect()
}

/// The last stamp of 54 with no end, of round 1 of `role`, and its start on this machine with its view kept, with no
/// commit yet: cut off, or, where `outcome` is `RAN`, ended with its end not recorded. Gives the stamp's commit and the
/// view.
fn kept_with_no_end(bench: &Bench, role: &str, outcome: Option<&str>) -> (String, PathBuf) {
    let view = view_line_of(bench, role, "54");
    let first = format!("[stamp] {} round 1\nview: {}\ntime: 2026-12-09T05:53:00Z", role, view);
    stamps_on_ref(&bench.repo.path, "54", &[&first]);
    let stamp = plan_tip(bench).expect("the stamp is on the plan's ref");
    let message = message_of(bench, &stamp);
    let cut_off = format!("outcome: running\npid: {}\nsince: 1765259580\n", gone_pid());
    let (folder, session) = keep(
        bench,
        &Keep {
            session: &format!("2026-12-09T055100Z-{}-54", role),
            role,
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: outcome.unwrap_or(&cut_off),
        },
    );
    fs::write(session.join("stamp"), message).unwrap();
    (stamp, folder)
}

/// `wb start tester 54 --take-back` with more words.
fn take_back(bench: &Bench, more: &[&str]) -> Output {
    let mut args = vec!["start", "tester", "54", "--take-back"];
    args.extend_from_slice(more);
    bench.start(&args)
}

/// The lines after the line `end:` of an end, in order.
fn after_end(message: &str) -> Vec<String> {
    message
        .lines()
        .skip_while(|line| !line.starts_with("end: "))
        .skip(1)
        .map(str::to_string)
        .collect()
}

/// The message of the end of the stamp whose message starts with `stamp_first`.
fn end_of(bench: &Bench, stamp_first: &str) -> String {
    let stamp = on_ref_starting(bench, stamp_first);
    message_of(bench, &on_ref_starting(bench, &format!("[end] {}\n", stamp)))
}


fn ok(run: &Output) {
    assert_eq!(code(run), Some(0), "{}", text(&run.stderr));
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

/// `wb` run as a person runs it in the bench's repository, with the state folder of the bench.
fn wb_state(bench: &Bench, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

/// The value of a line `name: value` of a stamp.
fn line_of(stamp: &str, name: &str) -> Option<String> {
    stamp
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{}: ", name)).map(str::to_string))
}

/// The roles that build, the ones whose session is given the file `{tests_run}`.
const BUILDERS: [&str; 3] = ["tester", "coder", "fixer"];

/// The words of a start of `role` for plan 54.
fn words(role: &str) -> Vec<&str> {
    vec!["start", role, "54"]
}

/// The lines `tests run:` of a message, in order.
fn tests_run_of(message: &str) -> Vec<String> {
    message
        .lines()
        .filter(|line| line.starts_with("tests run:"))
        .map(str::to_string)
        .collect()
}

/// The signed end of round 1 of `role` on the plan's ref of 54.
fn end_of_round(bench: &Bench, role: &str) -> String {
    end_of(bench, &format!("[stamp] {} round 1\n", role))
}

/// A tester's session that writes `body` to the file of the tests it ran, then ends with 0.
fn writing(bench: &Bench, body: &str) {
    bench.session(&format!("{}\ntrue\n", body));
}

/// A run of the tester that wrote `body`, and its end.
fn ended_after(bench: &Bench, role: &str, body: &str) -> String {
    writing(bench, body);
    let run = bench.start(&words(role));
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    end_of_round(bench, role)
}

// ---- WB-BUILD-561: the file {tests_run} is given to the session, and the prompt says what to write there ----

#[test]
fn test_WB_BUILD_561_the_session_of_the_tester_the_coder_and_the_fixer_is_given_the_file_tests_run_and_its_prompt_names_it() {
    if !sandbox("test_WB_BUILD_561") {
        return;
    }
    for role in BUILDERS {
        let bench = bench();
        writing(
            &bench,
            "test -f /run/watchbill/tests_run && echo yes > {log}/there\n\
             test -w /run/watchbill/tests_run && echo yes > {log}/writable\n\
             wc -c < /run/watchbill/tests_run > {log}/size\n\
             printf '%s' \"$3\" > {log}/prompt",
        );

        ok(&bench.start(&words(role)));

        assert_eq!(bench.left("there"), "yes\n", "{}", role);
        assert_eq!(bench.left("writable"), "yes\n", "{}", role);
        assert_eq!(bench.left("size").trim(), "0", "{}", role);
        let prompt = bench.left("prompt");
        assert!(prompt.contains("/run/watchbill/tests_run"), "{}: {}", role, prompt);
        assert!(!prompt.contains("{tests_run}"), "{}: {}", role, prompt);
    }
}

#[test]
fn test_WB_BUILD_561_the_prompt_says_to_write_each_command_that_ran_tests_one_to_a_line_and_nothing_where_none_ran() {
    let bench = bench();
    for role in BUILDERS {
        let run = prompt_with(&bench.repo.path, &bench.organisation(), &[role, "54"]);
        ok(&run);
        let prompt = text_of(&run.stdout);
        let paragraph = prompt
            .split("\n\n")
            .find(|part| part.contains("/run/watchbill/tests_run"))
            .unwrap_or_else(|| panic!("{}: the prompt does not name the file: {}", role, prompt));
        for word in ["command", "line", "nothing"] {
            assert!(paragraph.contains(word), "{}: no `{}` in: {}", role, word, paragraph);
        }
    }
}

#[test]
fn test_WB_BUILD_561_the_prompt_of_the_reviewer_names_no_such_file() {
    let bench = bench();
    let run = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["reviewer", "54", "--change", "174"],
    );
    ok(&run);
    let prompt = text_of(&run.stdout);
    assert!(!prompt.contains("tests_run"), "{}", prompt);
}

// ---- WB-BUILD-568: the placeholder {tests_run} ----

#[test]
fn test_WB_BUILD_568_the_list_of_placeholders_holds_tests_run_last_and_the_revision_names_it_with_its_file() {
    assert_eq!(watchbill::prompt::PLACEHOLDERS.len(), 16);
    assert_eq!(watchbill::prompt::PLACEHOLDERS.last(), Some(&"tests_run"));
    let text = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("share/watchbill/revision/roles/placeholders.md"),
    )
    .unwrap();
    let line = text
        .lines()
        .find(|line| line.starts_with("- `{tests_run}`"))
        .unwrap_or_else(|| panic!("placeholders.md names no {{tests_run}}: {}", text));
    assert!(line.contains("`/run/watchbill/tests_run`"), "{}", line);
}

#[test]
fn test_WB_BUILD_568_wb_prompt_takes_tests_run_as_it_takes_the_other_placeholders() {
    let bench = bench();
    for role in BUILDERS {
        let run = prompt_with(
            &bench.repo.path,
            &bench.organisation(),
            &[role, "54", "--tests_run", "/elsewhere/ran"],
        );
        ok(&run);
        let prompt = text_of(&run.stdout);
        assert!(prompt.contains("/elsewhere/ran"), "{}: {}", role, prompt);
        assert!(!prompt.contains("/run/watchbill/tests_run"), "{}: {}", role, prompt);
    }
}

#[test]
fn test_WB_BUILD_568_show_origin_says_tests_run_as_named_by_wb() {
    let bench = bench();
    for role in BUILDERS {
        let run = prompt_with(&bench.repo.path, &bench.organisation(), &[role, "54", "--show-origin"]);
        ok(&run);
        let out = text_of(&run.stdout);
        let line = out
            .lines()
            .find(|line| line.starts_with("# {tests_run}"))
            .unwrap_or_else(|| panic!("{}: no origin line of tests_run: {}", role, out));
        assert!(line.ends_with("named by wb"), "{}: {}", role, line);
        // As for the others of the same kind.
        let other = out.lines().find(|line| line.starts_with("# {needs_person}")).unwrap();
        assert_eq!(line.replace("tests_run", "needs_person"), other);
    }
}

// ---- WB-BUILD-562: the signed end holds a line `tests run:` for each command ----

#[test]
fn test_WB_BUILD_562_the_end_holds_a_line_for_each_command_in_the_file_in_its_order_after_seconds() {
    if !sandbox("test_WB_BUILD_562") {
        return;
    }
    for role in BUILDERS {
        let bench = bench();

        let end = ended_after(
            &bench,
            role,
            "printf '%s\\n' 'cargo test' '' 'cargo test --test needs -- --nocapture' > /run/watchbill/tests_run",
        );

        assert_eq!(
            tests_run_of(&end),
            ["tests run: cargo test", "tests run: cargo test --test needs -- --nocapture"],
            "{}: {}",
            role,
            end
        );
        let after = after_end(&end);
        let seconds = after.iter().position(|line| line.starts_with("seconds: ")).expect("seconds");
        let first = after.iter().position(|line| line.starts_with("tests run: ")).unwrap();
        assert!(seconds < first, "{}: {}", role, end);
    }
}

/// A session that writes `count` commands, `ran 1` to `ran <count>`.
fn commands(count: usize) -> String {
    format!(
        "i=1; while [ $i -le {count} ]; do echo \"ran $i\"; i=$((i+1)); done > /run/watchbill/tests_run"
    )
}

#[test]
fn test_WB_BUILD_562_at_most_20_commands_are_said_and_the_rest_are_counted_in_one_line() {
    if !sandbox("test_WB_BUILD_562") {
        return;
    }
    let bench = bench();
    let end = ended_after(&bench, "tester", &commands(23));
    let found = tests_run_of(&end);
    assert_eq!(found.len(), 21, "{}", end);
    for (at, line) in found[..20].iter().enumerate() {
        assert_eq!(line, &format!("tests run: ran {}", at + 1), "{}", end);
    }
    assert_eq!(found[20], "tests run: and 3 more", "{}", end);
}

#[test]
fn test_WB_BUILD_562_20_commands_are_said_and_no_count_follows_and_21_have_one_more() {
    if !sandbox("test_WB_BUILD_562") {
        return;
    }
    let bench = bench();
    let end = ended_after(&bench, "tester", &commands(20));
    let found = tests_run_of(&end);
    assert_eq!(found.len(), 20, "{}", end);
    assert!(found.iter().all(|line| !line.contains("more")), "{}", end);

    let bench = self::bench();
    let end = ended_after(&bench, "tester", &commands(21));
    let found = tests_run_of(&end);
    assert_eq!(found.len(), 21, "{}", end);
    assert_eq!(found[20], "tests run: and 1 more", "{}", end);
}

#[test]
fn test_WB_BUILD_562_a_command_is_shown_as_untrusted_text_on_one_line() {
    if !sandbox("test_WB_BUILD_562") {
        return;
    }
    let bench = bench();
    let end = ended_after(
        &bench,
        "tester",
        "printf 'echo \\033[31mred\\033[0m\\nbefore\\rafter\\n' > /run/watchbill/tests_run",
    );
    assert!(!end.contains('\u{1b}') && !end.contains('\r'), "{:?}", end);
    let found = tests_run_of(&end);
    assert_eq!(found.len(), 2, "{:?}", end);
    assert!(found[0].starts_with("tests run: echo ") && found[0].contains("red"), "{:?}", found);
    assert!(
        found[1].starts_with("tests run: before") && found[1].ends_with("after"),
        "{:?}",
        found
    );
}

// ---- WB-BUILD-563: none ----

#[test]
fn test_WB_BUILD_563_a_file_with_nothing_in_it_gives_the_one_line_none() {
    if !sandbox("test_WB_BUILD_563") {
        return;
    }
    for role in BUILDERS {
        let bench = bench();
        let end = ended_after(&bench, role, "true");
        assert_eq!(tests_run_of(&end), ["tests run: none"], "{}: {}", role, end);
    }
}

#[test]
fn test_WB_BUILD_563_a_file_that_holds_only_white_space_gives_none() {
    if !sandbox("test_WB_BUILD_563") {
        return;
    }
    let bench = bench();
    let end = ended_after(&bench, "coder", "printf '  \\n\\t\\n\\n' > /run/watchbill/tests_run");
    assert_eq!(tests_run_of(&end), ["tests run: none"], "{}", end);
}

#[test]
fn test_WB_BUILD_563_a_file_that_is_not_there_or_cannot_be_read_gives_none() {
    if !sandbox("test_WB_BUILD_563") {
        return;
    }
    for body in [
        "rm -f /run/watchbill/tests_run",
        "echo cargo test > /run/watchbill/tests_run; chmod 000 /run/watchbill/tests_run",
    ] {
        let bench = bench();
        let end = ended_after(&bench, "tester", body);
        assert_eq!(tests_run_of(&end), ["tests run: none"], "{}: {}", body, end);
    }
}

// ---- WB-BUILD-564: a take-back writes no line `tests run:` ----

#[test]
fn test_WB_BUILD_564_the_end_a_take_back_writes_for_a_round_with_none_holds_no_line_tests_run() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    commit_in(&view, "tests/test_brake.c", "int first;\n", "First test");

    let run = take_back(&bench, &[]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let ends = ends_of(&bench, &stamp);
    assert_eq!(ends.len(), 1, "{}", text_of(&run.stderr));
    let message = message_of(&bench, &ends[0]);
    assert_eq!(values_of(&message, "end"), ["brought"], "{}", message);
    assert!(tests_run_of(&message).is_empty(), "{}", message);
}

#[test]
fn test_WB_BUILD_564_an_interrupted_round_taken_back_holds_no_line_tests_run() {
    let bench = bench();
    let (stamp, _view) = kept_with_no_end(&bench, "tester", None);

    let run = take_back(&bench, &[]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let ends = ends_of(&bench, &stamp);
    assert_eq!(ends.len(), 1, "{}", text_of(&run.stderr));
    let message = message_of(&bench, &ends[0]);
    assert_eq!(values_of(&message, "end"), ["interrupted"], "{}", message);
    assert!(tests_run_of(&message).is_empty(), "{}", message);
}

// ---- WB-STATUS-560, WB-STATUS-561: wb status says of a round that ran no test that it ran none ----

/// A round of `role` on the plan's ref of 54: its stamp, and its end `completed` with `seconds: 7` and the lines given.
fn round_with(bench: &Bench, role: &str, number: u32, lines: &[&str]) {
    let folder = &bench.repo.path;
    stamps_on_ref(
        folder,
        "54",
        &[&format!("[stamp] {} round {}\ntime: 2000-01-01T00:00:00Z\n", role, number)],
    );
    let stamp = git_text(folder, &["rev-parse", "refs/watchbill/plans/54"])
        .unwrap()
        .trim()
        .to_string();
    let mut end = format!("[end] {}\nend: completed\nseconds: 7\n", stamp);
    for line in lines {
        end.push_str(line);
        end.push('\n');
    }
    stamps_on_ref(folder, "54", &[&end]);
}

/// The lines of the round of `first` under `Sessions:` in what `wb status 54` says.
fn session_lines(out: &str, first: &str) -> Vec<String> {
    out.lines()
        .skip_while(|line| *line != "Sessions:")
        .skip_while(|line| !line.starts_with(first))
        .enumerate()
        .take_while(|(at, line)| *at == 0 || line.starts_with("    "))
        .map(|(_, line)| line.to_string())
        .collect()
}

fn status_of(bench: &Bench) -> String {
    let run = wb_state(bench, &["status", "54"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    text_of(&run.stdout)
}

#[test]
fn test_WB_STATUS_560_a_round_whose_end_says_none_gets_the_line_tests_none_run_below_ran() {
    let bench = bench();
    round_with(&bench, "tester", 1, &["tests run: none"]);

    let out = status_of(&bench);

    let lines = session_lines(&out, "  tester round 1, ");
    let ran = lines.iter().position(|line| line == "    ran: 7 seconds").unwrap_or_else(|| panic!("{}", out));
    assert_eq!(lines.get(ran + 1).map(String::as_str), Some("    tests: none run"), "{}", out);
}

#[test]
fn test_WB_STATUS_561_no_line_tests_is_said_for_a_round_with_a_command_or_with_no_line_tests_run() {
    let bench = bench();
    round_with(&bench, "tester", 1, &["tests run: cargo test"]);
    round_with(&bench, "tester", 2, &["tests run: cargo test", "tests run: and 2 more"]);
    // An end written before #827, and an end that a take-back wrote, hold no such line.
    round_with(&bench, "coder", 1, &[]);

    let out = status_of(&bench);

    for first in ["  tester round 1, ", "  tester round 2, ", "  coder round 1, "] {
        let lines = session_lines(&out, first);
        assert!(lines.iter().any(|line| line.starts_with("    ran: ")), "{}: {}", first, out);
        assert!(!lines.iter().any(|line| line.starts_with("    tests:")), "{}: {}", first, out);
    }
}

#[test]
fn test_WB_STATUS_560_a_round_that_ran_none_in_a_real_start_is_said_by_status() {
    if !sandbox("test_WB_STATUS_560") {
        return;
    }
    let bench = bench();
    let end = ended_after(&bench, "tester", "true");
    assert_eq!(tests_run_of(&end), ["tests run: none"], "{}", end);

    let out = status_of(&bench);

    let lines = session_lines(&out, "  tester round 1, ");
    assert!(lines.iter().any(|line| line == "    tests: none run"), "{}", out);
}

impl Bench {
    fn root(&self) -> String {
        fs::canonicalize(&self.repo.path).unwrap().to_str().unwrap().to_string()
    }
}
