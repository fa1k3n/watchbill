//! The files of the build in the view (#827): `wb start` of the tester, the coder and the fixer of a plan with an
//! accepted file makes the view hold the files of `build_files`, read-only, whether a list names them or not;
//! `wb view` and the stamp say them. The reviewer's view holds them only where a list names them.
//!
//! The session is a stand-in, as in tests/view.rs: a script the test writes in its own folder, which the
//! organisation's file binds into the view writable. A test that needs bubblewrap checks first that it can.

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

/// The list of the build of issue 54, as the stamp hashes it: `changes`, then the role's `reads`, one to a line.
const BUILD_LIST: &str = "src/brake.c\ntests/test_brake.c\nsrc/new.c\nsrc/brake.h\ninclude\n";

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


fn ok(run: &Output) {
    assert_eq!(code(run), Some(0), "{}", text(&run.stderr));
}

/// The SHA-256 of a text, by `sha256sum`.
fn sha256(text: &str) -> String {
    let mut child = Command::new("sha256sum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), text.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    text_of(&out.stdout).split_whitespace().next().unwrap().to_string()
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

/// The value of a line `name: value` of a stamp.
fn line_of(stamp: &str, name: &str) -> Option<String> {
    stamp
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{}: ", name)).map(str::to_string))
}

/// The roles that build, the ones whose view holds the files of the build.
const BUILDERS: [&str; 3] = ["tester", "coder", "fixer"];

/// The paths of `changes` and of the role's `reads` in issue 54, one to a line.
fn listed(role: &str) -> &'static str {
    match role {
        "tester" | "coder" => BUILD_LIST,
        _ => "src/brake.c\ntests/test_brake.c\nsrc/new.c\nsrc/brake.h\n",
    }
}

/// What `wb view 54 <role>` prints for a role that builds: the lists, then the files of `build_files` that the plan's
/// branch has and no list names, each once, as `watchbill.yml` writes them.
fn with_build(role: &str) -> String {
    format!("{}build\ntools/flags.mk\n", listed(role))
}

/// The branch `elsewhere`, checked out, where `tools/flags.mk` is not.
fn elsewhere(bench: &Bench) {
    git(&bench.repo.path, &["checkout", "-q", "-b", "elsewhere"]);
    git(&bench.repo.path, &["rm", "-q", "--", "tools/flags.mk"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "No flags here"]);
}

/// `wb view` with the words after `view`, in the test process, with the organisation's file of the test.
fn view(bench: &Bench, args: &[&str]) -> Output {
    use std::os::unix::process::ExitStatusExt;
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = watchbill::view_command(&args, &bench.repo.path, &bench.organisation(), &mut out, &mut err);
    Output {
        status: std::process::ExitStatus::from_raw(status << 8),
        stdout: out,
        stderr: err,
    }
}

/// The line of a role in what `wb view <plan> <path>` printed.
fn line_for(out: &str, role: &str) -> String {
    out.lines()
        .find(|line| line.starts_with(&format!("{}: ", role)))
        .unwrap_or_else(|| panic!("no line for {}: {}", role, out))
        .to_string()
}

/// A start that stops at the guard, before bubblewrap: refused with 1, nothing posted, started or made.
fn guarded(bench: &Bench, run: &Output) -> String {
    assert_eq!(code(run), Some(1), "{}", text_of(&run.stderr));
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert!(bench.below("views").is_empty());
    text_of(&run.stderr)
}

/// The guard comes before the view, so that it is made where no bubblewrap is.
fn start_unsandboxed(bench: &Bench, args: &[&str]) -> Output {
    bench.start_by(Path::new("/nonexistent/no-bwrap"), args)
}

/// The words of a start of `role` for plan 54.
fn words(role: &str) -> Vec<&str> {
    match role {
        "reviewer" => vec!["start", "reviewer", "54", "--change", "174"],
        _ => vec!["start", role, "54"],
    }
}

// ---- WB-VIEW-440: the files of the build are in the view, whether a list names them or not ----

#[test]
fn test_WB_VIEW_440_the_view_of_the_tester_the_coder_and_the_fixer_holds_the_files_of_build_files_beside_the_lists() {
    if !sandbox("test_WB_VIEW_440") {
        return;
    }
    for role in BUILDERS {
        let bench = bench();
        bench.session(
            "git ls-files > {log}/files\n\
             cat tools/flags.mk > {log}/flags 2>&1\n\
             cat build/Makefile > {log}/make 2>&1\n\
             true\n",
        );

        ok(&bench.start(&words(role)));

        let files = bench.left("files");
        let found: Vec<&str> = files.lines().collect();
        for path in [
            "build/Makefile",
            "tools/flags.mk",
            "src/brake.c",
            "src/brake.h",
            "include/a.h",
            "include/b.h",
            "tests/test_brake.c",
        ] {
            let wanted = !(matches!(role, "fixer") && path.starts_with("include"));
            assert_eq!(found.contains(&path), wanted, "{}: {} in {:?}", role, path, found);
        }
        assert!(!found.contains(&"src/secret.c"), "{}: {:?}", role, found);
        // The files are as the plan's branch has them.
        assert_eq!(bench.left("flags"), "FLAGS = -O2\n", "{}", role);
        assert_eq!(bench.left("make"), "all:\n", "{}", role);
    }
}

#[test]
fn test_WB_VIEW_440_a_file_of_build_files_that_the_checked_out_branch_has_not_is_in_the_view_as_the_plan_s_branch_has_it() {
    if !sandbox("test_WB_VIEW_440") {
        return;
    }
    let bench = bench();
    elsewhere(&bench);
    bench.session("cat tools/flags.mk > {log}/flags 2>&1\ntrue\n");

    ok(&bench.start(&["start", "coder", "54"]));

    assert_eq!(bench.left("flags"), "FLAGS = -O2\n");
}

// ---- WB-VIEW-441: the reviewer's view holds a file of build_files only where a list names it ----

#[test]
fn test_WB_VIEW_441_the_view_of_the_reviewer_holds_a_file_of_build_files_only_where_a_list_names_it() {
    if !sandbox("test_WB_VIEW_441") {
        return;
    }
    let bench = bench();
    bench.session("git ls-files > {log}/files\n");

    ok(&bench.start(&words("reviewer")));

    // `src/brake.h` is in `build_files` and in the reviewer's `reads`: it is there. The others are not.
    assert_eq!(
        bench.left("files"),
        "src/brake.c\nsrc/brake.h\ntests/test_brake.c\n",
        "{}",
        bench.left("files")
    );
}

#[test]
fn test_WB_VIEW_441_wb_view_of_the_reviewer_prints_no_file_of_build_files_a_list_does_not_name() {
    let bench = bench();
    let run = view(&bench, &["54", "reviewer"]);
    ok(&run);
    assert_eq!(text(&run.stdout), listed("reviewer"));
}

// ---- WB-VIEW-442: the files of the build are read-only in the view ----

#[test]
fn test_WB_VIEW_442_a_session_cannot_write_delete_or_replace_a_file_of_build_files_nor_move_a_folder_above_it() {
    if !sandbox("test_WB_VIEW_442") {
        return;
    }
    for role in BUILDERS {
        let bench = bench();
        bench.session(
            "for f in build/Makefile tools/flags.mk src/brake.h; do\n\
               (echo more >> \"$f\") 2> /dev/null && echo \"write $f\" >> {log}/could\n\
               rm -f \"$f\" 2> /dev/null; test -e \"$f\" || echo \"delete $f\" >> {log}/could\n\
               echo other > .other; mv -f .other \"$f\" 2> /dev/null && echo \"replace $f\" >> {log}/could\n\
               rm -f .other\n\
             done\n\
             for d in build tools src; do\n\
               mv \"$d\" \"$d-old\" 2> /dev/null && echo \"moved $d\" >> {log}/could\n\
             done\n\
             test -d build || echo missing-build >> {log}/could\n\
             cat build/Makefile tools/flags.mk src/brake.h > {log}/after 2>&1\n\
             echo more >> src/brake.c && echo yes > {log}/changes-written\n\
             git checkout -q -- src/brake.c\n\
             echo done > {log}/done\n",
        );

        let run = bench.start(&words(role));

        assert_eq!(bench.left("done"), "done\n", "{}: {}", role, text_of(&run.stderr));
        assert_eq!(bench.left("could"), "", "{}: the session could change the files of the build", role);
        assert_eq!(bench.left("after"), "all:\nFLAGS = -O2\nint brake(void);\n", "{}", role);
        // The session could write what it may: a path of `changes`.
        assert_eq!(bench.left("changes-written"), "yes\n", "{}", role);
        ok(&run);
    }
}

// ---- WB-VIEW-443: a path of build_files that the commit does not hold is left out, and the start goes on ----

#[test]
fn test_WB_VIEW_443_a_path_of_build_files_that_the_commit_does_not_hold_is_left_out_and_the_start_goes_on() {
    if !sandbox("test_WB_VIEW_443") {
        return;
    }
    for role in BUILDERS {
        let bench = bench_for(ISSUE_54, "[build, tools/flags.mk, gone.mk, gone, tools/none.mk]");
        bench.session("git ls-files > {log}/files\nfind . -path ./.git -prune -o -print | sort > {log}/found\ntrue\n");

        let run = bench.start(&words(role));

        ok(&run);
        assert!(bench.started(), "{}", role);
        let files = bench.left("files");
        assert!(files.contains("tools/flags.mk") && files.contains("build/Makefile"), "{}", files);
        let found = bench.left("found");
        assert!(!found.contains("gone") && !found.contains("none.mk"), "{}: {}", role, found);
    }
}

#[test]
fn test_WB_VIEW_443_wb_view_leaves_out_a_path_of_build_files_that_the_commit_does_not_hold() {
    let bench = bench_for(ISSUE_54, "[build, gone.mk, tools/flags.mk]");
    let run = view(&bench, &["54", "coder"]);
    ok(&run);
    assert_eq!(text(&run.stdout), with_build("coder"));
}

// ---- WB-VIEW-444: wb view prints the paths of build_files that the view holds ----

#[test]
fn test_WB_VIEW_444_wb_view_of_a_role_that_builds_prints_the_files_of_build_files_after_changes_and_reads_each_once() {
    let bench = bench();
    for role in BUILDERS {
        let run = view(&bench, &["54", role]);
        ok(&run);
        // `src/brake.h` is named by `reads` and by `build_files`: once, in its place under `reads`.
        assert_eq!(text(&run.stdout), with_build(role), "{}", role);
    }
}

#[test]
fn test_WB_VIEW_444_the_files_are_those_of_the_commit_a_start_makes_the_view_from_whatever_branch_is_checked_out() {
    let bench = bench();
    elsewhere(&bench);
    for role in BUILDERS {
        let run = view(&bench, &["54", role]);
        ok(&run);
        assert_eq!(text(&run.stdout), with_build(role), "{}", role);
    }
}

#[test]
fn test_WB_VIEW_444_in_counts_the_files_of_build_files_as_in_the_view() {
    let bench = bench();
    let run = view(&bench, &["--in", "54", "coder"]);
    ok(&run);
    assert_eq!(text(&run.stdout), "1\tbuild/\n2\tinclude/\n2\tsrc/\n1\ttests/\n1\ttools/\n");
    assert_eq!(text(&view(&bench, &["--in", "54", "coder", "build"]).stdout), "build/Makefile\n");
    assert_eq!(text(&view(&bench, &["--in", "54", "tester", "tools"]).stdout), "tools/flags.mk\n");
    // The reviewer's view holds none of them.
    assert_eq!(text(&view(&bench, &["--in", "54", "reviewer"]).stdout), "2\tsrc/\n1\ttests/\n");
}

#[test]
fn test_WB_VIEW_444_out_does_not_count_the_files_of_build_files() {
    let bench = bench();
    for role in BUILDERS {
        let run = view(&bench, &["--out", "54", role]);
        ok(&run);
        let out = text(&run.stdout);
        assert!(!out.contains("build/") && !out.contains("tools/"), "{}: {}", role, out);
        assert!(out.lines().any(|line| line == "1\tsrc/"), "{}: {}", role, out);
        for folder in ["build", "tools"] {
            let run = view(&bench, &["--out", "54", role, folder]);
            ok(&run);
            assert_eq!(text(&run.stdout), "", "{}: {}", role, folder);
        }
    }
    // The reviewer leaves them out.
    let review = text(&view(&bench, &["--out", "54", "reviewer"]).stdout);
    assert!(review.lines().any(|line| line == "1\tbuild/"), "{}", review);
    assert!(review.lines().any(|line| line == "1\ttools/"), "{}", review);
}

// ---- WB-VIEW-445: why a path is in the view by build_files alone ----

#[test]
fn test_WB_VIEW_445_a_path_in_the_view_by_build_files_alone_says_the_entry_and_that_it_is_read_only() {
    let bench = bench();
    for (path, entry) in [("tools/flags.mk", "tools/flags.mk"), ("build/Makefile", "build")] {
        let run = view(&bench, &["54", path]);
        ok(&run);
        let out = text(&run.stdout);
        for role in BUILDERS {
            assert_eq!(
                line_for(&out, role),
                format!("{}: in: build_files of watchbill.yml: {}, read-only", role, entry)
            );
        }
        assert!(line_for(&out, "reviewer").starts_with("reviewer: out: "), "{}", out);
    }
}

#[test]
fn test_WB_VIEW_445_a_path_a_list_names_says_the_list_and_not_build_files() {
    let bench = bench();
    let run = view(&bench, &["54", "src/brake.h"]);
    ok(&run);
    let out = text(&run.stdout);
    for role in BUILDERS {
        let line = line_for(&out, role);
        assert!(line.starts_with(&format!("{}: in: reads.{}", role, role)), "{}", line);
        assert!(!line.contains("build_files"), "{}", line);
    }
}

// ---- WB-VIEW-446: the stamp's view covers the files of build_files ----

#[test]
fn test_WB_VIEW_446_the_view_of_the_stamp_covers_the_files_of_build_files_the_view_holds() {
    let bench = bench();
    for role in BUILDERS {
        let run = prompt_with(
            &bench.repo.path,
            &bench.organisation(),
            &[role, "54", "--round", "1", "--stamp"],
        );
        ok(&run);
        assert_eq!(
            line_of(&text_of(&run.stdout), "view"),
            Some(sha256(&with_build(role))),
            "{}",
            role
        );
    }
    let review = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["reviewer", "54", "--change", "174", "--round", "1", "--stamp"],
    );
    ok(&review);
    assert_eq!(
        line_of(&text_of(&review.stdout), "view"),
        Some(sha256(listed("reviewer")))
    );
}

#[test]
fn test_WB_VIEW_446_the_hash_is_of_the_commit_the_view_is_made_from_whatever_branch_is_checked_out() {
    let bench = bench();
    elsewhere(&bench);
    let run = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["coder", "54", "--round", "1", "--stamp"],
    );
    ok(&run);
    assert_eq!(
        line_of(&text_of(&run.stdout), "view"),
        Some(sha256(&with_build("coder")))
    );
}

#[test]
fn test_WB_VIEW_446_the_stamp_a_start_posts_has_the_same_hash() {
    if !sandbox("test_WB_VIEW_446") {
        return;
    }
    let bench = bench();
    ok(&bench.start(&["start", "tester", "54"]));
    assert_eq!(line_of(&bench.posted(), "view"), Some(sha256(&with_build("tester"))));
}

// ---- WB-BUILD-560: a local change to a file of build_files stops the start ----

#[test]
fn test_WB_BUILD_560_a_changed_file_of_build_files_stops_the_start_as_a_change_under_reads_does() {
    for role in BUILDERS {
        for (path, text) in [("tools/flags.mk", "FLAGS = -O3\n"), ("build/Makefile", "all: x\n")] {
            let bench = bench();
            put(&bench.repo.path, path, text);
            let err = guarded(&bench, &start_unsandboxed(&bench, &words(role)));
            assert!(err.contains(path) && err.contains("guard"), "{}: {}", role, err);
            assert!(err.contains("--ignore-local"), "{}: {}", role, err);
            assert!(!err.contains("bubblewrap"), "{}: {}", role, err);
        }
    }
}

#[test]
fn test_WB_BUILD_560_ignore_local_passes_the_guard_and_the_view_holds_the_file_as_the_commit_has_it() {
    if !sandbox("test_WB_BUILD_560") {
        return;
    }
    for role in BUILDERS {
        let bench = bench();
        put(&bench.repo.path, "tools/flags.mk", "FLAGS = -O3\n");
        bench.session("cat tools/flags.mk > {log}/flags\ntrue\n");

        ok(&bench.start(&{
            let mut w = words(role);
            w.push("--ignore-local");
            w
        }));

        assert!(bench.started(), "{}", role);
        assert_eq!(bench.left("flags"), "FLAGS = -O2\n", "{}", role);
        assert_eq!(line_of(&bench.posted(), "local").as_deref(), Some("ignored 1"), "{}", bench.posted());
    }
}

#[test]
fn test_WB_BUILD_560_a_changed_file_of_build_files_is_no_local_change_of_the_reviewer_s_view() {
    let bench = bench();
    put(&bench.repo.path, "tools/flags.mk", "FLAGS = -O3\n");
    let err = text_of(&start_unsandboxed(&bench, &words("reviewer")).stderr);
    assert!(!err.contains("guard") && !err.contains("tools/flags.mk"), "{}", err);
}

#[test]
fn test_WB_BUILD_560_a_file_of_build_files_the_commit_does_not_hold_is_no_local_change() {
    let bench = bench_for(ISSUE_54, "[build, tools/flags.mk, gone.mk]");
    put(&bench.repo.path, "gone.mk", "untracked\n");
    let err = text_of(&start_unsandboxed(&bench, &words("coder")).stderr);
    assert!(!err.contains("guard") && !err.contains("gone.mk"), "{}", err);
}

// ---- WB-VIEW-83: with no plan's file the view stays as it is ----

/// Refused with 1, each of `named` said, the branch where it was, and the view kept and named.
fn refused_back(bench: &Bench, run: &Output, head: &str, named: &[&str]) {
    assert_eq!(code(run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    for name in named {
        assert!(err.contains(name), "{} not in: {}", name, err);
    }
    assert_eq!(bench.head(), head, "a commit was put on the branch");
}

#[test]
fn test_WB_VIEW_83_with_no_plan_s_file_a_build_file_can_be_written_and_a_commit_that_changes_one_is_refused() {
    if !sandbox("test_WB_VIEW_83") {
        return;
    }
    for role in ["coder", "tester", "fixer"] {
        let bench = bench();
        git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
        let head = bench.head();
        bench.session(
            "echo more >> tools/flags.mk && echo yes > {log}/written\n\
             git commit -q -a -m 'A build file'\n",
        );

        let run = match role {
            "fixer" => {
                fs::write(bench.at("comments-change-174"), "[stamp] reviewer round 1\n").unwrap();
                bench.start(&["start", "fixer", "--change", "174", "--branch", "plan-99"])
            }
            _ => bench.start(&["start", role, "99"]),
        };

        assert_eq!(bench.left("written"), "yes\n", "{}: {}", role, text_of(&run.stderr));
        refused_back(&bench, &run, &head, &["tools/flags.mk", "build_files", "A build file"]);
    }
}
