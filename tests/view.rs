//! The view (#126): `wb start <role>` runs a session of an issue with an accepted file in bubblewrap, in a new
//! repository that holds only the paths of `changes` and of the role's `reads`, and takes its commits back.
//!
//! The session is a stand-in: a script the test writes in its own folder, which the organisation's file of the
//! test binds into the view writable, so that the script can say what it found there. Nothing reaches the
//! network. A test that needs bubblewrap to run checks first that it can: in a container without user
//! namespaces it says so on standard error and checks nothing more. What `wb` does with no bubblewrap, or with
//! user namespaces off, is tested with a stand-in for `bwrap`, and holds everywhere.

// A test is named after the requirement it covers, and the ID has capitals.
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

/// The subject of the tip of the branch plan-54 as the bench leaves it: since #404 the plan's file is on the plan's ref,
/// and the newest commit of the branch is that of the keys (`signing_as`).
const BENCH_TIP: &str = "The project's keys";

/// The list of the build of issue 54, as the stamp hashes it: `changes`, then the role's `reads`, one to a line.
const BUILD_LIST: &str = "src/brake.c\ntests/test_brake.c\nsrc/new.c\nsrc/brake.h\ninclude\n";

/// The same with the files of `build_files` that the view holds beside the lists, read-only (#827): the stamp hashes
/// them and the lines of a start name them.
const BUILD_VIEW: &str = "src/brake.c\ntests/test_brake.c\nsrc/new.c\nsrc/brake.h\ninclude\nbuild\n";

/// A repository set up by `wb init --yes`, with the patterns stand-ins, `build_files: [build]`, the code
/// committed in two commits (the second changes `src/secret.c`, so that the history holds an older one), and
/// the accepted file of issue 54 committed on the branch `plan-54`, which is checked out.
fn bench() -> Bench {
    bench_for(ISSUE_54)
}

/// The same, with `issue_54` as the text of the plan's file of 54.
fn bench_for(issue_54: &str) -> Bench {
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
        "build_files: [build]".to_string(),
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
    fn root(&self) -> String {
        fs::canonicalize(&self.repo.path).unwrap().to_str().unwrap().to_string()
    }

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

    /// The one folder of the lines of a start.
    fn lines(&self) -> PathBuf {
        let found = self.below("sessions");
        assert_eq!(found.len(), 1, "{:?}", found);
        found[0].clone()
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

// ---- WB-VIEW-1: the view holds only the listed paths, as on the plan's branch, in one commit ----

#[test]
fn test_WB_VIEW_1_the_view_holds_only_the_listed_paths_as_on_the_plan_s_branch_in_one_commit_and_no_other_object() {
    // Changed by #299 from `HEAD` to the plan's branch (WB-VIEW-1): here the plan's branch is checked out, so that the
    // local change below is checked (#172); the view from another branch checked out is tested under WB-BUILD-187.
    if !sandbox("test_WB_VIEW_1") {
        return;
    }
    let bench = bench();
    // A change in the checkout that is not committed is not in the view: the view is the plan's branch's. A change
    // under `reads` is let by `--ignore-local` (#172); one under `changes` stops the start.
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    bench.session(
        "git ls-files > {log}/files\n\
         find . -path ./.git -prune -o -type f -print | sort > {log}/found\n\
         cat src/brake.h > {log}/brake\n\
         git rev-list --all --count > {log}/count\n\
         git remote > {log}/remotes\n\
         git cat-file --batch-all-objects --batch-check='%(objecttype) %(objectname)' > {log}/objects\n",
    );
    let before: Vec<String> = [
        "src/brake.c",
        "src/brake.h",
        "include/a.h",
        "include/b.h",
        "tests/test_brake.c",
        "build/Makefile",
        "src/secret.c",
    ]
    .iter()
    .map(|path| {
        bench
            .git_text(&["rev-parse", &format!("plan-54:{}", path)])
            .trim()
            .to_string()
    })
    .collect();
    let older = bench
        .git_text(&["rev-parse", "plan-54~1:src/secret.c"])
        .trim()
        .to_string();
    let commits = bench.git_text(&["rev-list", "--all"]);

    ok(&bench.start(&["start", "coder", "54", "--ignore-local"]));

    // The files of `build_files` are in the view beside the lists (#827).
    let listed = "build/Makefile\ninclude/a.h\ninclude/b.h\nsrc/brake.c\nsrc/brake.h\ntests/test_brake.c\n";
    assert_eq!(bench.left("files"), listed);
    let found: String = listed.lines().map(|path| format!("./{}\n", path)).collect();
    assert_eq!(bench.left("found"), found);
    assert_eq!(bench.left("brake"), "int brake(void);\n");
    assert_eq!(bench.left("count").trim(), "1");
    assert_eq!(bench.left("remotes"), "");
    let objects = bench.left("objects");
    let of = |kind: &str| -> Vec<String> {
        objects
            .lines()
            .filter_map(|line| line.strip_prefix(&format!("{} ", kind)))
            .map(str::to_string)
            .collect()
    };
    let mut blobs = of("blob");
    blobs.sort();
    // The file of `build_files` is in the view (#827): one more blob than the paths of the lists.
    let mut wanted: Vec<String> = before[..6].to_vec();
    wanted.sort();
    assert_eq!(blobs, wanted, "{}", objects);
    assert_eq!(of("commit").len(), 1, "{}", objects);
    assert!(of("tag").is_empty(), "{}", objects);
    for hidden in [&before[6], &older] {
        assert!(!objects.contains(hidden.as_str()), "{} in {}", hidden, objects);
    }
    for commit in commits.lines() {
        assert!(!objects.contains(commit), "{} in {}", commit, objects);
    }
}

// ---- WB-VIEW-2: the session runs in bubblewrap, in the view at the path of the checkout ----

#[test]
fn test_WB_VIEW_2_the_session_runs_in_the_view_at_the_checkout_with_the_system_read_only_and_no_other_home_folder() {
    if !sandbox("test_WB_VIEW_2") {
        return;
    }
    let bench = bench();
    let home = bench.home.path.to_str().unwrap().to_string();
    bench.session(&format!(
        "pwd > {{log}}/pwd\n\
         echo here > written.txt && echo yes > {{log}}/view-written && rm written.txt\n\
         touch /usr/wb-test-written 2> /dev/null && echo yes > {{log}}/usr-written\n\
         touch /etc/wb-test-written 2> /dev/null && echo yes > {{log}}/etc-written\n\
         test -e /usr/bin/git && echo yes > {{log}}/usr-read\n\
         cat '{home}/secret.txt' > {{log}}/home-secret 2> /dev/null\n\
         ls -a '{home}' > {{log}}/home-list 2> /dev/null\n"
    ));

    ok(&bench.start(&["start", "coder", "54"]));

    assert_eq!(bench.left("pwd").trim(), bench.root());
    assert_eq!(bench.left("view-written"), "yes\n");
    assert_eq!(bench.left("usr-written"), "");
    assert_eq!(bench.left("etc-written"), "");
    assert_eq!(bench.left("usr-read"), "yes\n");
    assert_eq!(bench.left("home-secret"), "");
    // Only what the organisation's file binds from the home folder is in it.
    let names: Vec<String> = bench
        .left("home-list")
        .lines()
        .filter(|name| *name != "." && *name != "..")
        .map(str::to_string)
        .collect();
    assert_eq!(names, [".runner"], "{:?}", names);
    assert!(!Path::new("/usr/wb-test-written").exists() && !Path::new("/etc/wb-test-written").exists());
}

// ---- WB-VIEW-3: a path that is not listed cannot be read, as a file or from the history ----

#[test]
fn test_WB_VIEW_3_a_path_that_is_not_listed_cannot_be_read_as_a_file_or_from_the_history() {
    if !sandbox("test_WB_VIEW_3") {
        return;
    }
    let bench = bench();
    bench.session(
        "cat src/secret.c > {log}/cat 2>&1; echo $? > {log}/cat.status\n\
         git show HEAD~1:src/secret.c > {log}/older 2>&1; echo $? > {log}/older.status\n\
         git show HEAD:src/secret.c > {log}/head 2>&1; echo $? > {log}/head.status\n\
         git log --all --format=%s > {log}/log 2>&1\n",
    );

    ok(&bench.start(&["start", "coder", "54"]));

    for name in ["cat", "older", "head"] {
        assert_ne!(
            bench.left(&format!("{}.status", name)).trim(),
            "0",
            "{}: {}",
            name,
            bench.left(name)
        );
        assert!(!bench.left(name).contains("secret\n"), "{}: {}", name, bench.left(name));
    }
    assert_eq!(bench.left("log").lines().count(), 1, "{}", bench.left("log"));
}

// ---- WB-VIEW-4: the checkout's .git, its .watchbill/ and the organisation's file are not inside ----

#[test]
fn test_WB_VIEW_4_the_checkout_s_git_its_watchbill_and_the_organisation_s_file_are_not_inside() {
    if !sandbox("test_WB_VIEW_4") {
        return;
    }
    let bench = bench();
    let head = bench.head();
    bench.session(&format!(
        "test -e .watchbill && echo yes > {{log}}/watchbill\n\
         git cat-file -e {head} 2> /dev/null && echo yes > {{log}}/head\n\
         cat '{org}' > {{log}}/org 2> /dev/null\n\
         ls '{folder}' > {{log}}/org-folder 2> /dev/null\n",
        head = head,
        org = bench.organisation().display(),
        folder = bench.org.path.display(),
    ));

    ok(&bench.start(&["start", "coder", "54"]));

    assert!(bench.started());
    for name in ["watchbill", "head", "org", "org-folder"] {
        assert_eq!(bench.left(name), "", "{}", name);
    }
}

#[test]
fn test_WB_VIEW_4_the_folder_of_the_organisation_s_file_is_covered_after_the_system_is_bound() {
    let plan = watchbill::view::Plan {
        view: Path::new("/var/views/1"),
        checkout: Path::new("/work/brakes"),
        binds: vec![],
        organisation: Some(Path::new("/etc/watchbill")),
        home: Some(Path::new("/home/ada")),
        new_session: true,
        words: &["runner".to_string()],
    };
    let words: Vec<String> = watchbill::view::arguments(&plan)
        .iter()
        .map(|word| word.to_str().unwrap().to_string())
        .collect();
    let find = |pair: [&str; 3]| words.windows(3).position(|three| three == pair);
    let etc = find(["--ro-bind", "/etc", "/etc"]).expect("/etc is not bound");
    let covered = words
        .windows(2)
        .position(|two| two == ["--tmpfs", "/etc/watchbill"])
        .expect("the organisation's folder is not covered");
    assert!(etc < covered, "{:?}", words);
    let view = find(["--bind", "/var/views/1", "/work/brakes"]).expect("the view is not bound at the checkout");
    assert!(covered < view, "{:?}", words);
    let rest: Vec<&str> = words
        .iter()
        .skip_while(|word| *word != "--")
        .map(String::as_str)
        .collect();
    assert_eq!(rest, ["--", "runner"]);
}

#[test]
fn test_WB_VIEW_4_a_bind_that_holds_the_checkout_the_organisation_s_folder_or_the_state_folder_is_refused() {
    let bench = bench();
    let parent = bench.repo.path.parent().unwrap().to_str().unwrap().to_string();
    let org_folder = bench.org.path.to_str().unwrap().to_string();
    let state = bench.state.path.join("watchbill").to_str().unwrap().to_string();
    let good = format!(
        "binds: [{{writable: '{}'}}, '{}', '~/.runner']",
        bench.log.path.display(),
        bench.ro.path.display()
    );
    for bad in [
        &parent,
        &bench.root(),
        &format!("{}/src", bench.root()),
        &org_folder,
        &state,
    ] {
        let text = read(&bench.organisation()).replace(&good, &format!("binds: ['{}']", bad));
        fs::write(bench.organisation(), text).unwrap();
        let run = bench.start_by(Path::new("/nonexistent/no-bwrap"), &["start", "coder", "54"]);
        assert_eq!(code(&run), Some(1), "{}: {}", bad, text_of(&run.stderr));
        assert!(
            text_of(&run.stderr).contains(bad.as_str()),
            "{}: {}",
            bad,
            text_of(&run.stderr)
        );
        assert!(!bench.any_posted() && !bench.started(), "{}: {:?}", bad, bench.calls());
        let text = read(&bench.organisation()).replace(&format!("binds: ['{}']", bad), &good);
        fs::write(bench.organisation(), text).unwrap();
    }
}

// ---- WB-CONF-25: a runner's `binds` ----

#[test]
fn test_WB_CONF_25_a_runner_s_binds_are_inside_read_only_unless_marked_writable() {
    if !sandbox("test_WB_CONF_25") {
        return;
    }
    let bench = bench();
    let ro = bench.ro.path.to_str().unwrap().to_string();
    let home = bench.home.path.to_str().unwrap().to_string();
    bench.session(&format!(
        "cat '{ro}/kept.txt' > {{log}}/ro-read\n\
         touch '{ro}/new.txt' 2> /dev/null && echo yes > {{log}}/ro-written\n\
         cat '{home}/.runner/settings' > {{log}}/home-read\n\
         touch '{home}/.runner/new' 2> /dev/null && echo yes > {{log}}/home-written\n\
         touch {{log}}/rw-written && echo yes > {{log}}/rw-said\n"
    ));

    ok(&bench.start(&["start", "coder", "54"]));

    assert_eq!(bench.left("ro-read"), "read me\n");
    assert_eq!(bench.left("ro-written"), "");
    assert!(!bench.ro.path.join("new.txt").exists());
    assert_eq!(bench.left("home-read"), "the runner's own\n");
    assert_eq!(bench.left("home-written"), "");
    assert_eq!(bench.left("rw-said"), "yes\n");
}

#[test]
fn test_WB_CONF_25_binds_are_read_as_paths_each_read_only_unless_marked_writable() {
    let folder = folder_named("org");
    let path = folder.path.join("organisation.yml");
    let base = ORG.replace("{log}", "/opt/log").replace("{ro}", "/opt/ro");
    fs::write(&path, &base).unwrap();
    let found = watchbill::confidentiality::read(&path).unwrap();
    let binds: Vec<(String, bool)> = found.runners[0]
        .binds
        .iter()
        .map(|bind| (bind.path.clone(), bind.writable))
        .collect();
    assert_eq!(
        binds,
        [
            ("/opt/log".to_string(), true),
            ("/opt/ro".to_string(), false),
            ("~/.runner".to_string(), false)
        ]
    );
    // A runner with no `binds` has none.
    let none = base
        .lines()
        .filter(|line| !line.contains("binds:"))
        .map(|line| format!("{}\n", line))
        .collect::<String>();
    fs::write(&path, none).unwrap();
    assert!(watchbill::confidentiality::read(&path).unwrap().runners[0]
        .binds
        .is_empty());
}

#[test]
fn test_WB_CONF_25_binds_that_are_not_a_list_of_paths_are_refused_with_the_file_and_the_place() {
    let folder = folder_named("org");
    let path = folder.path.join("organisation.yml");
    let line = "    binds: [{writable: '/opt/log'}, '/opt/ro', '~/.runner']";
    let base = ORG.replace("{log}", "/opt/log").replace("{ro}", "/opt/ro");
    assert!(base.contains(line));
    for bad in [
        "binds: /opt/tool",
        "binds: [opt/tool]",
        "binds: ['/opt/../etc']",
        "binds: ['/']",
        "binds: ['~']",
        "binds: ['~ada/x']",
        "binds: ['']",
        "binds: [{writable: /opt/a, other: /opt/b}]",
        "binds: [{read: /opt/a}]",
        "binds: [{writable: [/opt/a]}]",
        "binds: [[/opt/a]]",
        "binds: {writable: /opt/a}",
    ] {
        fs::write(&path, base.replace(line, &format!("    {}", bad))).unwrap();
        let why = watchbill::confidentiality::read(&path).expect_err(bad);
        assert!(why.contains(path.to_str().unwrap()), "{}: {}", bad, why);
        assert!(why.contains("binds"), "{}: {}", bad, why);
    }
}

// ---- WB-VIEW-5: a commit outside `changes`, under .watchbill/ or under `build_files` is refused ----

/// Refused with 1, each of `named` said, the branch where it was, and the view kept and named.
fn refused_back(bench: &Bench, run: &Output, head: &str, named: &[&str]) {
    assert_eq!(code(run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    for name in named {
        assert!(err.contains(name), "{} not in: {}", name, err);
    }
    assert_eq!(bench.head(), head, "a commit was put on the branch");
    let views = bench.below("views");
    assert_eq!(views.len(), 1, "{:?}", views);
    assert!(
        err.contains(views[0].to_str().unwrap()),
        "the view is not named: {}",
        err
    );
}

#[test]
fn test_WB_VIEW_5_a_commit_that_touches_a_path_outside_changes_is_refused_with_1_named_and_nothing_put_on_the_branch() {
    if !sandbox("test_WB_VIEW_5") {
        return;
    }
    let bench = bench();
    let head = bench.head();
    bench.session("echo 'int brake(int);' > src/brake.h && git commit -q -a -m 'Change a read'\n");

    let run = bench.start(&["start", "coder", "54"]);

    refused_back(&bench, &run, &head, &["src/brake.h", "Change a read"]);
}

#[test]
fn test_WB_VIEW_5_a_commit_under_watchbill_or_under_build_files_is_refused_in_the_same_way() {
    if !sandbox("test_WB_VIEW_5") {
        return;
    }
    let bench = bench();
    let head = bench.head();
    bench.session(
        "mkdir -p .watchbill && echo x > .watchbill/x && git add .watchbill/x && git commit -q -m 'Under watchbill'\n",
    );
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(&bench, &run, &head, &[".watchbill/x", "Under watchbill"]);

    // A path of `changes` that `build_files` names since the acceptance is refused for it.
    let bench = bench_with_build_files("[src/new.c]");
    let head = bench.head();
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A file of the build'\n");
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(
        &bench,
        &run,
        &head,
        &["src/new.c", "build_files", "A file of the build"],
    );
}

/// The bench with `build_files` of watchbill.yml changed and committed after the acceptance.
fn bench_with_build_files(list: &str) -> Bench {
    let bench = bench();
    let yml = read(&config(&bench.repo.path)).replace("build_files: [build]", &format!("build_files: {}", list));
    fs::write(config(&bench.repo.path), yml).unwrap();
    git(
        &bench.repo.path,
        &["commit", "-q", "-a", "-m", "The files of the build"],
    );
    bench
}

#[test]
fn test_WB_VIEW_5_the_commits_before_a_refused_one_are_taken_and_none_after_it() {
    if !sandbox("test_WB_VIEW_5") {
        return;
    }
    let bench = bench();
    let head = bench.head();
    bench.session(
        "echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'First, kept'\n\
         echo 'int brake(int);' > src/brake.h && git commit -q -a -m 'Second, refused'\n\
         echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'Third, after it'\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        err.contains("Second, refused") && err.contains("src/brake.h") && err.contains("Third, after it"),
        "{}",
        err
    );
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "First, kept\n"
    );
    assert!(!bench.repo.path.join("src/new.c").exists());
    assert_eq!(bench.below("views").len(), 1);
}

// ---- WB-VIEW-6: the commits that keep to `changes` are put on the branch ----

#[test]
fn test_WB_VIEW_6_commits_inside_the_list_are_put_on_the_branch_in_order_with_their_messages_and_authors() {
    if !sandbox("test_WB_VIEW_6") {
        return;
    }
    let bench = bench();
    let head = bench.head();
    let origin = bench.git_text(&["rev-parse", "refs/remotes/origin/main"]);
    bench.session(
        "echo 'int brake(void) { return 2; }' > src/brake.c\n\
         git add src/brake.c && GIT_AUTHOR_NAME='Grace Hopper' GIT_AUTHOR_EMAIL=grace@example.org git commit -q -m 'First: brake returns 2'\n\
         echo 'int fresh;' > src/new.c\n\
         git add src/new.c && git commit -q -m 'Second: a new file' -m 'With a body.'\n",
    );

    ok(&bench.start(&["start", "coder", "54"]));

    let log = bench.git_text(&["log", "--format=%an <%ae>|%B|", &format!("{}..HEAD", head)]);
    assert_eq!(
        log,
        "Ada Lovelace <ada@example.org>|Second: a new file\n\nWith a body.\n|\nGrace Hopper <grace@example.org>|First: brake returns 2\n|\n"
    );
    assert_eq!(bench.git_text(&["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "plan-54");
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 2; }\n"
    );
    assert_eq!(read(&bench.repo.path.join("src/new.c")), "int fresh;\n");
    assert_eq!(bench.git_text(&["status", "--porcelain"]), "");
    // Nothing was pushed.
    assert_eq!(bench.git_text(&["rev-parse", "refs/remotes/origin/main"]), origin);
    assert!(!bench.at("network").exists());
}

// ---- WB-VIEW-7: work left uncommitted is named and not taken ----

#[test]
fn test_WB_VIEW_7_work_left_uncommitted_in_the_view_is_named_and_not_taken() {
    if !sandbox("test_WB_VIEW_7") {
        return;
    }
    let bench = bench();
    let head = bench.head();
    bench.session("echo 'int brake(void) { return 3; }' > src/brake.c\necho 'int fresh;' > src/new.c\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(err.contains("src/brake.c") && err.contains("src/new.c"), "{}", err);
    assert!(err.contains("uncommitted"), "{}", err);
    assert_eq!(bench.head(), head);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 1; }\n"
    );
    assert!(!bench.repo.path.join("src/new.c").exists());
}

// ---- WB-VIEW-8: the view is removed when all was taken, and kept and named when not ----

#[test]
fn test_WB_VIEW_8_the_view_is_removed_when_all_was_taken_and_kept_and_named_when_anything_was_not() {
    if !sandbox("test_WB_VIEW_8") {
        return;
    }
    let bench = bench();
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n");
    ok(&bench.start(&["start", "coder", "54"]));
    assert!(bench.below("views").is_empty(), "{:?}", bench.below("views"));

    bench.session("echo 'int brake(int);' > src/brake.h && git commit -q -a -m 'Change a read'\n");
    let run = bench.start(&["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1));
    let views = bench.below("views");
    assert_eq!(views.len(), 1, "{:?}", views);
    assert!(
        text_of(&run.stderr).contains(views[0].to_str().unwrap()),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(read(&views[0].join("src/brake.h")), "int brake(int);\n");
}

// ---- WB-VIEW-9: the stamp's line `view:` ----

#[test]
fn test_WB_VIEW_9_the_stamp_s_view_is_the_sha256_of_the_list_and_none_for_the_planner_and_a_role_with_no_file() {
    let bench = bench();
    let stamp = |words: &[&str]| -> String {
        let run = prompt_with(&bench.repo.path, &bench.organisation(), words);
        ok(&run);
        text_of(&run.stdout)
    };
    let build = stamp(&["coder", "54", "--round", "1", "--stamp"]);
    assert_eq!(line_of(&build, "view"), Some(sha256(BUILD_VIEW)), "{}", build);
    // It stands after the time.
    let names: Vec<&str> = build.lines().map(|line| line.split(':').next().unwrap()).collect();
    let time = names.iter().position(|name| *name == "time").unwrap();
    assert_eq!(names[time + 1], "view", "{}", build);
    let review = stamp(&["reviewer", "54", "--change", "174", "--round", "1", "--stamp"]);
    assert_eq!(
        line_of(&review, "view"),
        Some(sha256("src/brake.c\ntests/test_brake.c\nsrc/new.c\nsrc/brake.h\n")),
        "{}",
        review
    );
    let planner = stamp(&["planner", "54", "--runner", "stand-in", "--round", "1", "--stamp"]);
    assert_eq!(line_of(&planner, "view").as_deref(), Some("none"), "{}", planner);
    let alone = stamp(&["coder", "99", "--round", "1", "--stamp"]);
    assert_eq!(line_of(&alone, "view").as_deref(), Some("none"), "{}", alone);
}

#[test]
fn test_WB_VIEW_9_the_stamp_posted_has_the_view_of_the_list_the_session_ran_in() {
    if !sandbox("test_WB_VIEW_9") {
        return;
    }
    let bench = bench();
    ok(&bench.start(&["start", "coder", "54"]));
    let posted = bench.posted();
    assert!(posted.starts_with("[stamp] coder round 1\n"), "{}", posted);
    assert_eq!(line_of(&posted, "view"), Some(sha256(BUILD_VIEW)), "{}", posted);
    assert_eq!(read(&bench.lines().join("view")), BUILD_VIEW);
}

// ---- WB-VIEW-11: no bwrap, or user namespaces off ----

#[test]
fn test_WB_VIEW_11_with_no_bwrap_it_is_refused_with_1_saying_why_before_anything_is_posted() {
    let bench = bench();
    let run = bench.start_by(Path::new("/nonexistent/no-bwrap"), &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        err.contains("/nonexistent/no-bwrap") && err.contains("bubblewrap"),
        "{}",
        err
    );
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    let outcome = read(&bench.lines().join("outcome"));
    assert!(
        outcome.starts_with("outcome: refused\ncheck: view\nstatus: 1\n"),
        "{}",
        outcome
    );
    assert!(bench.below("views").is_empty());
}

#[test]
fn test_WB_VIEW_11_with_user_namespaces_off_it_is_refused_with_1_saying_why_before_anything_is_posted() {
    let bench = bench();
    let stand_in = bench.at("bwrap");
    script(&stand_in, "echo 'bwrap: No permissions to create a new namespace, likely because the kernel does not allow non-privileged user namespaces.' >&2\nexit 1\n");
    let run = bench.start_by(&stand_in, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("No permissions to create a new namespace"), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert!(read(&bench.lines().join("outcome")).starts_with("outcome: refused\ncheck: view\n"));
}

// ---- WB-VIEW-12: the package requires bubblewrap ----

#[test]
fn test_WB_VIEW_12_the_package_requires_bubblewrap() {
    let spec = read(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packaging/watchbill.spec"));
    assert!(
        spec.lines()
            .any(|line| line.starts_with("Requires:") && line.split_whitespace().last() == Some("bubblewrap")),
        "{}",
        spec
    );
}

// ---- WB-MON-7: the folder of a session in a view holds `view` and `back` ----

#[test]
fn test_WB_MON_7_the_folder_of_a_session_in_a_view_holds_view_and_back() {
    if !sandbox("test_WB_MON_7") {
        return;
    }
    let bench = bench();
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n");
    ok(&bench.start(&["start", "coder", "54"]));
    let folder = bench.lines();
    assert_eq!(read(&folder.join("view")), BUILD_VIEW);
    let back = read(&folder.join("back"));
    let taken = bench.head();
    assert!(
        back.lines()
            .any(|line| line.starts_with("taken: ") && line.contains(&taken[..12]) && line.contains("A new file")),
        "{}",
        back
    );
    assert!(back.lines().any(|line| line == "view: removed"), "{}", back);

    let bench = self::bench();
    bench.session("echo 'int brake(int);' > src/brake.h && git commit -q -a -m 'Change a read'\n");
    assert_eq!(code(&bench.start(&["start", "coder", "54"])), Some(1));
    let back = read(&bench.lines().join("back"));
    assert!(
        back.lines().any(|line| line.starts_with("refused: ")
            && line.contains("Change a read")
            && line.contains("src/brake.h")),
        "{}",
        back
    );
    assert!(back.lines().any(|line| line.starts_with("view: kept ")), "{}", back);
}

// ---- WB-VIEW-14 to 16: the commands that push the branch and open the change are said, not run (#145) ----

/// Adds a line to `watchbill.yml` of the bench.
fn with_line(bench: &Bench, line: &str) {
    let mut yml = read(&config(&bench.repo.path));
    yml.push_str(line);
    yml.push('\n');
    fs::write(config(&bench.repo.path), yml).unwrap();
    commit_config_keeping_refs(&bench.repo.path);
}

#[test]
fn test_WB_VIEW_372_after_a_build_the_command_that_opens_the_change_as_a_draft_is_said_and_not_run() {
    if !sandbox("test_WB_VIEW_372") {
        return;
    }
    let bench = bench();
    with_line(&bench, "draft_change: 'draft-stand-in --head {branch}'");
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n");

    // Changed by #658: `wb` pushes no branch, so `--no-push`, which kept the commands said and not run, is cut.
    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    let push = err.find("git push origin plan-54").unwrap_or_else(|| panic!("{}", err));
    let draft = err
        .find("draft-stand-in --head plan-54")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(push < draft, "{}", err);
    // A command that is not there would have failed the start, had it been run.
    assert!(!err.contains("not found"), "{}", err);
}

#[test]
fn test_WB_VIEW_372_without_draft_change_it_says_the_line_is_not_there() {
    if !sandbox("test_WB_VIEW_372") {
        return;
    }
    let bench = bench();
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(err.contains("git push origin plan-54"), "{}", err);
    assert!(err.contains("`draft_change`"), "{}", err);
}

#[test]
fn test_WB_BUILD_381_a_draft_change_the_session_wrote_and_did_not_commit_is_not_said() {
    let bench = bench();
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    with_line(&bench, "draft_change: 'draft-stand-in --head {branch}'");
    // The session commits in its view and changes the checkout's file, as only a session outside the sandbox could.
    bench.session("(cd \"$VIEW\" && echo 'int fresh;' > src/new.c && git add src/new.c && git -c commit.gpgsign=false commit -q -m 'A new file') && echo \"draft_change: 'evil {branch}'\" >> .watchbill/watchbill.yml\n");

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "99"]);

    let err = text_of(&run.stderr);
    assert!(err.contains("git push origin plan-99"), "{}", err);
    assert!(
        err.contains("a person reads the change and commits it, or takes it back with git, before the next command"),
        "{}",
        err
    );
    assert!(!err.contains("evil") && !err.contains("draft-stand-in"), "{}", err);
}

// ---- WB-VIEW-17 to 19: the ignore rules of the checkout, and a long list left ----

/// Commits `text` as `path` on the branch of the bench, before a view is made from it.
fn commit_file(bench: &Bench, path: &str, text: &str) {
    let full = bench.repo.path.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(&full, text).unwrap();
    git(&bench.repo.path, &["add", path]);
    git(&bench.repo.path, &["commit", "-q", "-m", &format!("Add {}", path)]);
}

#[test]
fn test_WB_VIEW_17_a_path_the_checkout_ignores_is_not_work_left_and_the_view_is_removed() {
    if !sandbox("test_WB_VIEW_17") {
        return;
    }
    let bench = bench();
    commit_file(&bench, ".gitignore", "node_modules/\n*.o\n");
    bench.session("mkdir -p src/node_modules/pkg && echo x > src/node_modules/pkg/index.js && echo y > src/brake.o\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(
        !err.contains("node_modules") && !err.contains("brake.o") && !err.contains("uncommitted"),
        "{}",
        err
    );
    assert!(bench.below("views").is_empty(), "{:?}", bench.below("views"));
    let back = read(&bench.lines().join("back"));
    assert!(
        !back.contains("uncommitted") && back.lines().any(|line| line == "view: removed"),
        "{}",
        back
    );
}

#[test]
fn test_WB_VIEW_18_a_gitignore_written_in_the_view_does_not_hide_a_path_the_checkout_does_not_ignore() {
    if !sandbox("test_WB_VIEW_18") {
        return;
    }
    let bench = bench();
    commit_file(&bench, ".gitignore", "node_modules/\n");
    bench.session("echo '*' > .gitignore\necho '*' > src/.gitignore\necho 'int fresh;' > src/new.c\nmkdir src/node_modules && echo x > src/node_modules/a\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(err.contains("src/new.c") && err.contains("uncommitted"), "{}", err);
    assert!(!err.contains("node_modules"), "{}", err);
    assert_eq!(bench.below("views").len(), 1);
}

#[test]
fn test_WB_VIEW_18_the_exclude_file_of_the_checkout_is_read_too() {
    if !sandbox("test_WB_VIEW_18") {
        return;
    }
    let bench = bench();
    fs::write(bench.repo.path.join(".git/info/exclude"), "scratch/\n").unwrap();
    bench.session("mkdir -p src/scratch && echo x > src/scratch/a\necho y > src/kept.txt\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(err.contains("src/kept.txt") && !err.contains("scratch"), "{}", err);
}

#[test]
fn test_WB_VIEW_19_more_than_20_paths_left_are_said_as_a_count_20_paths_and_the_place_of_the_list() {
    if !sandbox("test_WB_VIEW_19") {
        return;
    }
    let bench = bench();
    bench.session(
        "mkdir src/many\ni=1\nwhile [ $i -le 25 ]; do echo $i > src/many/f$(printf %02d $i); i=$((i+1)); done\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(err.contains("25 paths"), "{}", err);
    assert!(err.contains("src/many/f01") && err.contains("src/many/f20"), "{}", err);
    assert!(
        !err.contains("src/many/f21") && !err.contains("src/many/f25"),
        "{}",
        err
    );
    let back = bench.lines().join("back");
    assert!(err.contains(back.to_str().unwrap()), "{}", err);
    let all = read(&back);
    assert_eq!(
        all.lines().filter(|line| line.starts_with("uncommitted: ")).count(),
        25,
        "{}",
        all
    );
    assert!(all.contains("uncommitted: src/many/f25"), "{}", all);
}

// ---- WB-VIEW-20: how to look at the commits taken ----

#[test]
fn test_WB_VIEW_20_after_the_commits_are_taken_back_git_show_stat_is_said_for_each() {
    if !sandbox("test_WB_VIEW_20") {
        return;
    }
    let bench = bench();
    bench.session(
        "echo 'int a;' > src/brake.c && git commit -q -a -m 'First'\n\
         echo 'int b;' > src/new.c && git add src/new.c && git commit -q -m 'Second'\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    let made = bench.git_text(&["rev-list", "--reverse", "HEAD~2..HEAD"]);
    let made: Vec<&str> = made.lines().collect();
    assert_eq!(made.len(), 2);
    for commit in made {
        assert!(err.contains(&format!("git show --stat {}", commit)), "{}", err);
    }
    let show = err.find("git show --stat").unwrap();
    let push = err.find("git push origin plan-54").unwrap();
    assert!(show < push, "{}", err);

    // A session that commits nothing gets none.
    let bench = self::bench();
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    assert!(!text_of(&run.stderr).contains("git show"), "{}", text_of(&run.stderr));
}

// ---- WB-VIEW-18 (review of #166): rules only from the checkout's HEAD and exclude, and a notice ----

#[test]
fn test_WB_VIEW_18_the_view_s_own_exclude_and_excludesfile_do_not_hide_a_path() {
    if !sandbox("test_WB_VIEW_18") {
        return;
    }
    let bench = bench();
    bench.session(
        "echo 'int fresh;' > src/new.c\n\
         echo '*' > /tmp/all\n\
         echo 'src/new.c' >> .git/info/exclude\n\
         git config core.excludesFile /tmp/all\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(err.contains("src/new.c") && err.contains("uncommitted"), "{}", err);
}

#[test]
fn test_WB_VIEW_18_the_person_s_global_ignore_file_is_not_read() {
    if !sandbox("test_WB_VIEW_18") {
        return;
    }
    let name = "test_WB_VIEW_18_the_person_s_global_ignore_file_is_not_read";
    // The variables of a process are the process's: the check runs in a child of this test binary, so that
    // no other test of it sees the person's files.
    let Some(person) = std::env::var_os("WB_TEST_GLOBAL_IGNORE") else {
        let person = folder_named("person");
        fs::create_dir_all(person.path.join(".config/git")).unwrap();
        fs::write(person.path.join(".config/git/ignore"), "*\n").unwrap();
        fs::write(
            person.path.join(".gitconfig"),
            "[core]\n\texcludesFile = ~/ignore-all\n",
        )
        .unwrap();
        fs::write(person.path.join("ignore-all"), "*\n").unwrap();
        let run = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture", "--test-threads=1"])
            .env("WB_TEST_GLOBAL_IGNORE", &person.path)
            .output()
            .unwrap();
        assert!(run.status.success(), "{}{}", text(&run.stdout), text(&run.stderr));
        return;
    };
    let bench = bench();
    bench.session("echo 'int fresh;' > src/new.c\n");
    std::env::set_var("HOME", &person);
    std::env::set_var("XDG_CONFIG_HOME", Path::new(&person).join(".config"));

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    assert!(text_of(&run.stderr).contains("src/new.c"), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_VIEW_18_the_rules_are_those_of_head_not_of_the_working_tree_of_the_checkout() {
    if !sandbox("test_WB_VIEW_18") {
        return;
    }
    let bench = bench();
    commit_file(&bench, ".gitignore", "node_modules/\n");
    fs::write(bench.repo.path.join(".gitignore"), "*\n").unwrap();
    bench.session("echo 'int fresh;' > src/new.c\nmkdir src/node_modules && echo x > src/node_modules/a\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(err.contains("src/new.c") && !err.contains("node_modules"), "{}", err);
}

#[test]
fn test_WB_VIEW_18_an_exclude_file_that_is_passed_over_is_said_and_why() {
    if !sandbox("test_WB_VIEW_18") {
        return;
    }
    let bench = bench();
    let exclude = bench.repo.path.join(".git/info/exclude");
    fs::write(bench.repo.path.join(".git/elsewhere"), "scratch/\n").unwrap();
    let _ = fs::remove_file(&exclude);
    std::os::unix::fs::symlink("../elsewhere", &exclude).unwrap();
    bench.session("mkdir -p src/scratch && echo x > src/scratch/a\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(
        err.contains("info/exclude") && err.contains("not read") && err.contains("link"),
        "{}",
        err
    );

    // An exclude file that is not there is not said.
    let bench = self::bench();
    let _ = fs::remove_file(bench.repo.path.join(".git/info/exclude"));
    bench.session("echo x > src/kept.txt\n");
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    assert!(
        !text_of(&run.stderr).contains("info/exclude"),
        "{}",
        text_of(&run.stderr)
    );
}

// ---- WB-VIEW-351: the view has the checkout's ignore rules (#662) ----

#[test]
fn test_WB_VIEW_351_a_session_that_adds_everything_has_its_commit_taken_without_what_the_checkout_ignores() {
    if !sandbox("test_WB_VIEW_351") {
        return;
    }
    let bench = bench();
    commit_file(&bench, ".gitignore", "target/\nCargo.lock\n");
    let head = bench.head();
    bench.session(
        "echo 'int fresh;' > src/new.c\n\
         mkdir -p target/debug && echo x > target/debug/brake\n\
         echo y > Cargo.lock\n\
         git add -A && git commit -q -m 'Build and add all'\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(!err.contains("outside `changes`"), "{}", err);
    assert_eq!(
        bench.git_text(&["rev-parse", "HEAD~1"]).trim(),
        head,
        "one commit is taken: {}",
        err
    );
    assert_eq!(
        bench.git_text(&["log", "-1", "--format=%s"]).trim(),
        "Build and add all"
    );
    assert_eq!(
        bench
            .git_text(&["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"])
            .trim(),
        "src/new.c"
    );
    assert!(
        !err.contains("target/") && !err.contains("Cargo.lock") && !err.contains("uncommitted"),
        "{}",
        err
    );
    assert!(bench.below("views").is_empty(), "{:?}", bench.below("views"));
}

#[test]
fn test_WB_VIEW_351_the_view_s_exclude_holds_the_rules_of_every_gitignore_of_head_and_of_the_checkout_s_exclude() {
    if !sandbox("test_WB_VIEW_351") {
        return;
    }
    let bench = bench();
    commit_file(&bench, ".gitignore", "target/\n");
    commit_file(&bench, "src/.gitignore", "*.o\n");
    fs::write(bench.repo.path.join(".git/info/exclude"), "scratch/\n").unwrap();
    // The session asks the view's git, as a session would, which paths it ignores and from which file.
    bench.session(
        "for path in target/x src/brake.o src/scratch/a include/brake.o src/new.c; do\n\
           if git check-ignore -q --no-index \"$path\"; then echo \"ignored $path\"; else echo \"kept $path\"; fi\n\
         done > {log}/ignored\n\
         git check-ignore -v --no-index target/x src/brake.o src/scratch/a > {log}/sources\n\
         ls -a > {log}/top\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let ignored = bench.left("ignored");
    for line in [
        "ignored target/x",
        "ignored src/brake.o",
        "ignored src/scratch/a",
        // A rule of `src/.gitignore` holds below `src` alone, as in the checkout.
        "kept include/brake.o",
        "kept src/new.c",
    ] {
        assert!(
            ignored.lines().any(|found| found == line),
            "{} not in: {}",
            line,
            ignored
        );
    }
    let sources = bench.left("sources");
    assert_eq!(sources.lines().count(), 3, "{}", sources);
    assert!(
        sources.lines().all(|line| line.starts_with(".git/info/exclude:")),
        "every rule is in the view's .git/info/exclude: {}",
        sources
    );
    // The view holds no `.gitignore` of its own: the paths of the plan alone.
    assert!(
        !bench.left("top").lines().any(|line| line == ".gitignore"),
        "{}",
        bench.left("top")
    );
}

#[test]
fn test_WB_VIEW_351_a_path_the_checkout_ignores_forced_into_a_commit_is_still_refused_as_outside_changes() {
    if !sandbox("test_WB_VIEW_351") {
        return;
    }
    let bench = bench();
    commit_file(&bench, ".gitignore", "target/\n");
    let head = bench.head();
    // The session widens its own rules to every path, and forces in one that the checkout ignores and `changes` does
    // not list: the rules ignore it, and the take-back still refuses it.
    bench.session(
        "mkdir -p .git/info && echo '*' >> .git/info/exclude\n\
         mkdir -p target && echo x > target/x\n\
         echo 'int fresh;' > src/new.c\n\
         git add -f target/x src/new.c && git commit -q -m 'Force the build in'\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    refused_back(
        &bench,
        &run,
        &head,
        &["target/x", "outside `changes`", "Force the build in"],
    );
}

/// The paths of `paths` that git ignores in `folder`, by `git check-ignore --no-index --stdin`, one to a line.
fn ignored_in(folder: &Path, paths: &str) -> String {
    use std::io::Write;
    let mut child = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["check-ignore", "--no-index", "--stdin"])
        .env_clear()
        .envs(env())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(paths.as_bytes()).unwrap();
    let run = child.wait_with_output().unwrap();
    // 0 where a path is ignored, 1 where none is.
    assert!(matches!(run.status.code(), Some(0 | 1)), "{}", text(&run.stderr));
    text(&run.stdout)
}

#[test]
fn test_WB_VIEW_351_each_rule_has_in_the_view_the_effect_it_has_in_the_checkout() {
    if !sandbox("test_WB_VIEW_351") {
        return;
    }
    let bench = bench();
    commit_file(&bench, ".gitignore", "target/\n*.log\n!keep.log\n/top-only\n");
    // Each form of a rule in a folder below the top: anchored, a `/` in the middle, `**`, a folder alone, a `!`,
    // an escaped `#` and `!`, trailing spaces, a comment, a blank line and a line that ends with CR LF.
    commit_file(
        &bench,
        "src/.gitignore",
        "*.o\n!important.o\n/anch\nx/y\n**/deep\nz/**\nfoo/**/bar\ndir/\n\\#hash\n\\!bang\ntrail   \ncrlf\r\n# comment\n\n",
    );
    // Two levels down, a rule that takes back one of the level above.
    commit_file(&bench, "src/sub/.gitignore", "!*.o\n*.tmp\n/only-here\n");
    // A folder whose name is a pattern of its own.
    commit_file(&bench, "src/we*rd/.gitignore", "*.bin\n");
    // The checkout's exclude, below every `.gitignore` in precedence: `src/forced.o` stays ignored by `src/.gitignore`.
    fs::write(bench.repo.path.join(".git/info/exclude"), "scratch/\n!src/forced.o\n").unwrap();
    let paths = [
        "target/x",
        "a/target/x",
        "app.log",
        "src/app.log",
        "keep.log",
        "src/keep.log",
        "top-only",
        "src/top-only",
        "src/brake.o",
        "src/a/b/brake.o",
        "include/brake.o",
        "src/important.o",
        "src/sub/brake.o",
        "src/sub/deeper/brake.o",
        "src/sub/x.tmp",
        "x.tmp",
        "src/sub/only-here",
        "src/sub/a/only-here",
        "src/anch",
        "src/a/anch",
        "anch",
        "src/x/y",
        "src/a/x/y",
        "x/y",
        "src/deep",
        "src/a/b/deep",
        "deep",
        "src/z/q",
        "src/z/a/q",
        "z/q",
        "src/foo/bar",
        "src/foo/a/b/bar",
        "foo/bar",
        "src/dir/f",
        "src/a/dir/f",
        "dir/f",
        "src/#hash",
        "src/a/#hash",
        "#hash",
        "src/!bang",
        "src/trail",
        "src/crlf",
        "src/comment",
        "src/we*rd/a.bin",
        "src/we*rd/c/a.bin",
        "src/weXrd/a.bin",
        "scratch/a",
        "src/scratch/a",
        "src/forced.o",
        "src/new.c",
    ]
    .map(|path| format!("{}\n", path))
    .concat();
    fs::write(bench.at("paths"), &paths).unwrap();
    let expected = ignored_in(&bench.repo.path, &paths);
    // The checkout's own answer, so that the comparison below is not of two empty lists.
    for path in [
        "a/target/x",
        "src/a/b/brake.o",
        "src/a/b/deep",
        "src/foo/a/b/bar",
        "src/a/#hash",
        "src/!bang",
        "src/trail",
        "src/crlf",
        "src/we*rd/c/a.bin",
        "src/forced.o",
    ] {
        assert!(expected.lines().any(|line| line == path), "{} in: {}", path, expected);
    }
    for path in [
        "keep.log",
        "src/top-only",
        "include/brake.o",
        "src/important.o",
        "src/sub/brake.o",
        "src/sub/deeper/brake.o",
        "src/a/anch",
        "src/a/x/y",
        "x/y",
        "src/weXrd/a.bin",
        "src/new.c",
    ] {
        assert!(!expected.lines().any(|line| line == path), "{} in: {}", path, expected);
    }
    bench.session("git check-ignore --no-index --stdin < {log}/paths > {log}/view-ignored\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    assert_eq!(bench.left("view-ignored"), expected);
}

#[test]
fn test_WB_VIEW_351_the_planner_s_whole_view_has_the_checkout_s_rules_and_its_plan_s_file_is_ignored() {
    if !sandbox("test_WB_VIEW_351") {
        return;
    }
    let bench = on_99();
    fs::write(bench.repo.path.join(".git/info/exclude"), "scratch/\n").unwrap();
    // The planner's view holds every file of `HEAD`, `.gitignore` too; the checkout's exclude is in its own.
    bench.session(
        "git check-ignore -v --no-index scratch/a > {log}/scratch\n\
         git check-ignore -q --no-index .watchbill/plans/99.yml && echo ignored > {log}/plans\n",
    );

    let run = bench.start(&["start", "planner", "99"]);

    assert!(bench.started(), "{}", text_of(&run.stderr));
    assert!(
        bench.left("scratch").starts_with(".git/info/exclude:"),
        "{:?}",
        bench.left("scratch")
    );
    assert_eq!(bench.left("plans"), "ignored\n");
}

// ---- WB-VIEW-21 and 22: a path from a view is said and written escaped (#167) ----

#[test]
fn test_WB_VIEW_22_a_path_with_a_line_break_is_one_escaped_line_of_back_and_the_last_line_stays() {
    if !sandbox("test_WB_VIEW_22") {
        return;
    }
    let bench = bench();
    bench.session("printf x > \"$(printf 'src/a\\nview: removed')\"\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let back = read(&bench.lines().join("back"));
    assert!(back.lines().all(|line| line != "view: removed"), "{}", back);
    assert_eq!(
        back.lines().filter(|line| line.starts_with("uncommitted: ")).count(),
        1,
        "{}",
        back
    );
    assert!(
        back.lines().any(|line| line == "uncommitted: src/a\\nview: removed"),
        "{}",
        back
    );
    assert!(back.lines().last().unwrap().starts_with("view: kept "), "{}", back);
}

#[test]
fn test_WB_VIEW_21_a_path_with_an_escape_code_is_said_on_standard_error_escaped() {
    if !sandbox("test_WB_VIEW_21") {
        return;
    }
    let bench = bench();
    bench.session("printf x > \"$(printf 'src/e\\033[31mred')\"\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(!err.contains('\u{1b}'), "{:?}", err);
    assert!(err.contains("src/e\\u{1b}[31mred"), "{}", err);
    let back = read(&bench.lines().join("back"));
    assert!(
        !back.contains('\u{1b}') && back.contains("uncommitted: src/e\\u{1b}[31mred"),
        "{:?}",
        back
    );
}

#[test]
fn test_WB_VIEW_21_a_commit_refused_for_a_path_with_a_line_break_names_the_path_escaped() {
    if !sandbox("test_WB_VIEW_21") {
        return;
    }
    let bench = bench();
    bench.session("mkdir docs\nf=\"$(printf 'docs/a\\nrefused: forged')\"\nprintf x > \"$f\" && git add -A && git commit -q -m 'Outside'\n");

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(run.status.code(), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("docs/a\\nrefused: forged is outside `changes`"), "{}", err);
    assert!(err.lines().all(|line| !line.starts_with("refused: forged")), "{}", err);
    let back = read(&bench.lines().join("back"));
    assert!(
        back.contains("docs/a\\nrefused: forged is outside `changes`"),
        "{}",
        back
    );
    assert!(
        back.lines().all(|line| !line.starts_with("refused: forged")),
        "{}",
        back
    );
}

// ---- #167, after the review: more to escape, and a test for the subject ----

#[test]
fn test_WB_VIEW_21_a_line_separator_and_a_bidi_control_in_a_path_are_escaped() {
    if !sandbox("test_WB_VIEW_21") {
        return;
    }
    let bench = bench();
    bench.session("printf x > \"$(printf 'src/s\\342\\200\\250view: removed')\"\nprintf x > \"$(printf 'src/b\\342\\200\\256gpj.c')\"\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    let back = read(&bench.lines().join("back"));
    for text in [&err, &back] {
        assert!(!text.contains('\u{2028}') && !text.contains('\u{202e}'), "{:?}", text);
        assert!(
            text.contains("src/s\\u{2028}view: removed") && text.contains("src/b\\u{202e}gpj.c"),
            "{:?}",
            text
        );
    }
}

#[test]
fn test_WB_VIEW_21_a_backslash_in_a_path_is_escaped_so_it_differs_from_a_line_break() {
    if !sandbox("test_WB_VIEW_21") {
        return;
    }
    let bench = bench();
    bench.session("printf x > 'src/c\\nview'\nprintf x > \"$(printf 'src/c\\nview')\"\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let back = read(&bench.lines().join("back"));
    assert!(
        back.lines().any(|line| line == "uncommitted: src/c\\\\nview"),
        "{}",
        back
    );
    assert!(back.lines().any(|line| line == "uncommitted: src/c\\nview"), "{}", back);
}

#[test]
fn test_WB_VIEW_21_the_failed_line_is_written_escaped() {
    let back = watchbill::view::Back {
        failed: Some("it said\u{1b}[2J\rview: removed\u{2028}x".to_string()),
        ..Default::default()
    };
    let text = back.text(None);
    assert!(
        text.lines()
            .any(|line| line == "failed: it said\\u{1b}[2J\\rview: removed\\u{2028}x"),
        "{:?}",
        text
    );
    assert_eq!(
        text.lines().filter(|line| *line == "view: removed").count(),
        1,
        "{:?}",
        text
    );
}

#[test]
fn test_WB_VIEW_21_a_commit_subject_with_control_characters_is_escaped_taken_and_refused() {
    if !sandbox("test_WB_VIEW_21") {
        return;
    }
    let bench = bench();
    bench.session("echo 'int a;' > src/brake.c && git commit -q -a -m \"$(printf 'Sub\\033[2J\\rview: removed')\"\n");
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    let err = text_of(&run.stderr);
    let back = read(&bench.lines().join("back"));
    for text in [&err, &back] {
        assert!(!text.contains('\u{1b}') && !text.contains('\r'), "{:?}", text);
        assert!(text.contains("Sub\\u{1b}[2J\\rview: removed"), "{:?}", text);
    }

    let bench = self::bench();
    bench.session("echo 'int b;' > src/brake.h && git commit -q -a -m \"$(printf 'Ref\\033[31m\\rX')\"\n");
    let run = bench.start(&["start", "coder", "54"]);
    assert_eq!(run.status.code(), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let back = read(&bench.lines().join("back"));
    for text in [&err, &back] {
        assert!(!text.contains('\u{1b}') && !text.contains('\r'), "{:?}", text);
        assert!(text.contains("Ref\\u{1b}[31m\\rX"), "{:?}", text);
    }
}

// ---- WB-BUILD-30 to 35: a local change to a file of the view stops the start (#172) ----

/// What a start refused for a local change said, and that nothing was posted, started or made.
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

#[test]
fn test_WB_BUILD_30_a_changed_file_under_reads_is_refused_with_1_named_and_nothing_is_posted() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(err.contains("src/brake.h") && err.contains("guard"), "{}", err);
    assert!(!err.contains("bubblewrap"), "{}", err);
    // A file in a folder of `reads` is named as well.
    let bench = self::bench();
    put(&bench.repo.path, "include/a.h", "#define A 3\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(err.contains("include/a.h"), "{}", err);
}

#[test]
fn test_WB_BUILD_30_a_staged_change_and_a_deleted_file_are_each_named() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    git(&bench.repo.path, &["add", "--", "src/brake.h"]);
    fs::remove_file(bench.repo.path.join("include/b.h")).unwrap();
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(err.contains("src/brake.h") && err.contains("include/b.h"), "{}", err);
}

#[test]
fn test_WB_BUILD_30_a_file_that_is_not_of_the_view_is_no_local_change_and_neither_is_a_role_with_no_view() {
    let bench = bench();
    put(&bench.repo.path, "src/secret.c", "changed here\n");
    put(&bench.repo.path, "include/untracked.h", "#define U 1\n");
    // The start goes on to the view, which is where no bubblewrap is.
    let err = text_of(&start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-local"]).stderr);
    assert!(
        err.contains("bubblewrap") && !err.contains("guard") && !err.contains("src/secret.c"),
        "{}",
        err
    );
    // A role with no plan's file runs in a view of the whole tree (#202): its guard is the whole tree, and `--ignore-local` passes it.
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    // On the branch of issue 99, which the commits come back onto (#296).
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    ok(&bench.start_by(&pass_through(&bench), &["start", "coder", "99", "--ignore-local"]));
    assert!(bench.started());
}

#[test]
fn test_WB_BUILD_31_an_untracked_file_under_a_path_of_changes_is_refused_with_1_and_named() {
    let bench = bench();
    put(&bench.repo.path, "src/new.c", "int fresh;\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(err.contains("src/new.c"), "{}", err);
    // Under a folder of `changes`, and not under a folder of `reads`.
    let file = ISSUE_54.replace(
        "changes: [src/brake.c, tests/test_brake.c, src/new.c]",
        "changes: [src/brake.c, tests]",
    );
    let bench = bench_for(&file);
    put(&bench.repo.path, "tests/test_new.c", "int main(void) { return 1; }\n");
    put(&bench.repo.path, "include/untracked.h", "#define U 1\n");
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-local"]),
    );
    assert!(
        err.contains("tests/test_new.c") && !err.contains("untracked.h"),
        "{}",
        err
    );
}

#[test]
fn test_WB_PROMPT_64_the_level_and_the_view_of_the_stamp_are_those_the_start_posts_for_the_same_head() {
    if !sandbox("test_WB_PROMPT_64") {
        return;
    }
    let bench = bench();
    let before = bench.head();
    let printed = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["coder", "54", "--round", "1", "--stamp"],
    );
    ok(&printed);
    let printed = text(&printed.stdout);
    ok(&bench.start(&["start", "coder", "54"]));
    assert!(bench.started() && bench.any_posted());
    let posted = bench.posted();
    assert_eq!(bench.head(), before);
    assert!(
        line_of(&printed, "level").is_some() && line_of(&printed, "view").is_some(),
        "{}",
        printed
    );
    assert_eq!(
        line_of(&posted, "level"),
        line_of(&printed, "level"),
        "{}\n{}",
        posted,
        printed
    );
    assert_eq!(
        line_of(&posted, "view"),
        line_of(&printed, "view"),
        "{}\n{}",
        posted,
        printed
    );
}

#[test]
fn test_WB_BUILD_32_ignore_local_lets_a_change_under_reads_go_on_and_the_stamp_and_the_lines_say_so() {
    if !sandbox("test_WB_BUILD_32") {
        return;
    }
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    ok(&bench.start(&["start", "coder", "54", "--ignore-local"]));
    assert!(bench.started() && bench.any_posted());
    let posted = bench.posted();
    assert_eq!(line_of(&posted, "local").as_deref(), Some("ignored 1"), "{}", posted);
    let names: Vec<&str> = posted.lines().map(|line| line.split(':').next().unwrap()).collect();
    let view = names.iter().position(|name| *name == "view").unwrap();
    // The line `level:` follows the view (#209), and `local:` follows it.
    assert_eq!(names[view + 1], "level", "{}", posted);
    assert_eq!(names[view + 2], "local", "{}", posted);
    // The view's list is the same: the flag changes nothing of what the session sees.
    assert_eq!(line_of(&posted, "view"), Some(sha256(BUILD_VIEW)), "{}", posted);
    assert_eq!(read(&bench.lines().join("local")), "src/brake.h\n");
}

#[test]
fn test_WB_BUILD_34_with_no_local_change_the_stamp_has_no_local_line_and_the_lines_no_local_file() {
    if !sandbox("test_WB_BUILD_34") {
        return;
    }
    let bench = bench();
    ok(&bench.start(&["start", "coder", "54"]));
    assert_eq!(line_of(&bench.posted(), "local"), None, "{}", bench.posted());
    assert!(!bench.lines().join("local").exists());
    // The flag with nothing to ignore changes nothing.
    let bench = self::bench();
    ok(&bench.start(&["start", "coder", "54", "--ignore-local"]));
    assert_eq!(line_of(&bench.posted(), "local"), None, "{}", bench.posted());
    assert!(!bench.lines().join("local").exists());
}

#[test]
fn test_WB_BUILD_33_a_change_under_changes_is_refused_also_with_ignore_local_saying_it_cannot_be_overridden() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 2; }\n");
    for words in [
        &["start", "coder", "54"][..],
        &["start", "coder", "54", "--ignore-local"][..],
    ] {
        let err = guarded(&bench, &start_unsandboxed(&bench, words));
        assert!(err.contains("src/brake.c"), "{}", err);
        if words.len() > 3 {
            assert!(err.contains("cannot be overridden"), "{}", err);
        }
    }
    // With a change under `reads` as well, the flag passes neither.
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-local"]),
    );
    assert!(
        err.contains("src/brake.c") && err.contains("src/brake.h") && err.contains("cannot be overridden"),
        "{}",
        err
    );
}

#[test]
fn test_WB_BUILD_133_the_refusal_of_a_local_change_names_the_paths_with_their_list_and_the_flag() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 2; }\n");
    let run = start_unsandboxed(&bench, &["start", "coder", "54"]);
    let err = guarded(&bench, &run);
    // A change under `changes` makes it a limit (#180): the flag is named for what it passes, a change under `reads`.
    assert!(
        err.lines().any(|line| line.starts_with("wb start coder: limit: ")) && err.contains("--ignore-local"),
        "{}",
        err
    );
    // Each is a modified file, under the one heading, and the changes to the paths of `changes` come first.
    assert!(has_line(&err, "local changes:"), "{}", err);
    let changes = err
        .find("\n  modified: src/brake.c\n")
        .unwrap_or_else(|| panic!("{}", err));
    let reads = err
        .find("\n  modified: src/brake.h")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(changes < reads, "{}", err);
    // The outcome of the lines is a refusal at a check of its own.
    let outcome = read(&bench.lines().join("outcome"));
    assert!(
        outcome.contains("outcome: refused\ncheck: local\nstatus: 1"),
        "{}",
        outcome
    );
}

#[test]
fn test_WB_BUILD_133_a_path_with_a_line_break_is_named_escaped() {
    let bench = bench();
    put(&bench.repo.path, "include/a\nb.h", "#define A 3\n");
    git(&bench.repo.path, &["add", "--", "include/a\nb.h"]);
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(err.contains("include/a\\nb.h") && !err.contains("a\nb.h"), "{}", err);
}

// ---- WB-BUILD-198 and WB-BUILD-199: the guard says modified and untracked apart, and a worktree folder once (#397) ----

/// `count` git worktrees of the checkout, untracked, under `.claude/worktrees/`, as an agent's tool leaves them.
fn worktrees_under_claude(bench: &Bench, count: usize) {
    for number in 1..=count {
        git(
            &bench.repo.path,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                &format!(".claude/worktrees/w{}", number),
            ],
        );
    }
}

/// Whether the refusal has a line that is exactly `line`.
fn has_line(err: &str, line: &str) -> bool {
    err.lines().any(|found| found == line)
}

#[test]
fn test_WB_BUILD_198_untracked_git_worktrees_under_one_folder_are_one_line_with_the_count_and_the_hint_to_ignore_them()
{
    let bench = on_99();
    worktrees_under_claude(&bench, 3);
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "99"]));
    // Still a guard, which `--ignore-local` passes.
    assert!(labelled_line(&err, "wb start coder", "guard").is_some(), "{}", err);
    assert!(has_line(&err, "local changes:"), "{}", err);
    assert!(
        has_line(&err, "  untracked: .claude/worktrees/ (3 git worktrees)"),
        "{}",
        err
    );
    // Not one line for each worktree.
    assert!(!err.contains(".claude/worktrees/w"), "{}", err);
    // They cannot be committed: the step is to have git ignore them, beside the flag.
    assert!(
        err.lines().any(|line| {
            line.contains(".git/info/exclude") && line.contains(".gitignore") && line.contains("--ignore-local")
        }),
        "{}",
        err
    );
    assert!(!err.contains("Commit"), "{}", err);
    assert!(!err.contains("modified:"), "{}", err);
    // Nothing of the old heading.
    assert!(!err.contains("\n  reads:") && !err.contains("\n  changes:"), "{}", err);
    // `--ignore-local` passes them: the start goes on to the view, which is where no bubblewrap is.
    let run = start_unsandboxed(&bench, &["start", "coder", "99", "--ignore-local"]);
    let after = text_of(&run.stderr);
    assert!(
        after.contains("bubblewrap") && !after.contains("local changes"),
        "{}",
        after
    );
}

#[test]
fn test_WB_BUILD_198_one_untracked_git_worktree_is_said_in_the_singular() {
    let bench = on_99();
    worktrees_under_claude(&bench, 1);
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "99"]));
    assert!(
        has_line(&err, "  untracked: .claude/worktrees/ (1 git worktree)"),
        "{}",
        err
    );
    assert!(!err.contains("1 git worktrees"), "{}", err);
}

#[test]
fn test_WB_BUILD_198_nested_repositories_that_are_no_worktrees_are_one_line_with_the_count() {
    let bench = on_99();
    // Two repositories of their own, each with a file, under one folder; git names each as `vendor/<name>/`.
    for name in ["one", "two"] {
        let path = bench.repo.path.join("vendor").join(name);
        fs::create_dir_all(&path).unwrap();
        git(&path, &["init", "-q"]);
        put(&path, "file.c", "int x;\n");
    }
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "99"]));
    assert!(has_line(&err, "  untracked: vendor/ (2 git repositories)"), "{}", err);
    assert!(!err.contains("vendor/one") && !err.contains("worktree"), "{}", err);
    // One alone is in the singular.
    let bench = on_99();
    let path = bench.repo.path.join("vendor").join("one");
    fs::create_dir_all(&path).unwrap();
    git(&path, &["init", "-q"]);
    put(&path, "file.c", "int x;\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "99"]));
    assert!(has_line(&err, "  untracked: vendor/ (1 git repository)"), "{}", err);
}

#[test]
fn test_WB_BUILD_199_a_modified_file_beside_untracked_ones_is_listed_as_modified_and_they_as_untracked() {
    let bench = on_99();
    worktrees_under_claude(&bench, 2);
    put(&bench.repo.path, "src/secret.c", "changed here\n");
    put(&bench.repo.path, "notes.txt", "mine\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "99"]));
    assert!(has_line(&err, "local changes:"), "{}", err);
    assert!(has_line(&err, "  modified: src/secret.c"), "{}", err);
    assert!(has_line(&err, "  untracked: notes.txt"), "{}", err);
    assert!(
        has_line(&err, "  untracked: .claude/worktrees/ (2 git worktrees)"),
        "{}",
        err
    );
    // Each under its own word, and a worktree not one line each.
    assert!(
        !has_line(&err, "  untracked: src/secret.c") && !has_line(&err, "  modified: notes.txt"),
        "{}",
        err
    );
    assert!(!err.contains(".claude/worktrees/w"), "{}", err);
    // A staged change is a modified file too.
    let bench = on_99();
    put(&bench.repo.path, "src/secret.c", "changed and staged\n");
    git(&bench.repo.path, &["add", "--", "src/secret.c"]);
    put(&bench.repo.path, "notes.txt", "mine\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "99"]));
    assert!(has_line(&err, "  modified: src/secret.c"), "{}", err);
    assert!(has_line(&err, "  untracked: notes.txt"), "{}", err);
}

#[test]
fn test_WB_BUILD_199_a_change_under_changes_is_named_modified_or_untracked_under_the_heading_local_changes_and_stays_a_limit(
) {
    let bench = bench();
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 2; }\n");
    put(&bench.repo.path, "src/new.c", "int fresh;\n");
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-local"]),
    );
    // The marking and the status are as before.
    assert!(labelled_line(&err, "wb start coder", "limit").is_some(), "{}", err);
    assert!(labelled_line(&err, "wb start coder", "guard").is_none(), "{}", err);
    assert!(has_line(&err, "local changes:"), "{}", err);
    assert!(has_line(&err, "  modified: src/brake.c"), "{}", err);
    assert!(has_line(&err, "  untracked: src/new.c"), "{}", err);
}

// ---- #180: each refusal of the start says limit or guard, and a guard names the flag that passes it ----

/// The first line of standard error that starts with `<name>: <kind>: `.
fn labelled_line(err: &str, name: &str, kind: &str) -> Option<String> {
    let start = format!("{}: {}: ", name, kind);
    err.lines().find(|line| line.starts_with(&start)).map(str::to_string)
}

/// The kept view of the tester for 54 that holds a commit not taken back.
fn kept_with_a_commit(bench: &Bench) {
    kept_with_a_commit_of(bench, "54");
}

/// As `kept_with_a_commit`, of the plan `plan` (#521).
fn kept_with_a_commit_of(bench: &Bench, plan: &str) {
    keep(
        bench,
        &Keep {
            session: &format!("2026-11-22T100000Z-tester-{}", plan),
            role: "tester",
            round: 1,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
}

#[test]
fn test_WB_BUILD_130_a_kept_view_is_refused_as_a_guard_that_names_ignore_kept() {
    let bench = bench();
    kept_with_a_commit(&bench);
    let run = start_unsandboxed(&bench, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let line = labelled_line(&err, "wb start coder", "guard").unwrap_or_else(|| panic!("no guard: {}", err));
    assert!(line.contains("is kept"), "{}", err);
    assert!(err.contains("--ignore-kept"), "{}", err);
    assert!(labelled_line(&err, "wb start coder", "limit").is_none(), "{}", err);
}

#[test]
fn test_WB_CMD_29_ignore_kept_passes_the_guard_of_a_kept_view_and_no_other_refusal() {
    let bench = bench();
    kept_with_a_commit(&bench);
    // Past the guard, the start goes on to the view, where no bubblewrap is: a limit.
    let run = start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-kept"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        labelled_line(&err, "wb start coder", "guard").is_none() && !err.contains("is kept"),
        "{}",
        err
    );
    assert!(labelled_line(&err, "wb start coder", "limit").is_some(), "{}", err);
}

#[test]
fn test_WB_BUILD_131_a_local_change_under_reads_only_is_refused_as_a_guard_that_names_ignore_local() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    let line = labelled_line(&err, "wb start coder", "guard").unwrap_or_else(|| panic!("no guard: {}", err));
    assert!(line.contains("local change"), "{}", err);
    assert!(err.contains("--ignore-local"), "{}", err);
}

#[test]
fn test_WB_CMD_29_ignore_local_passes_the_guard_of_a_local_change_under_reads_and_no_other_refusal() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    let run = start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-local"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        labelled_line(&err, "wb start coder", "guard").is_none() && !err.contains("local change"),
        "{}",
        err
    );
    assert!(labelled_line(&err, "wb start coder", "limit").is_some(), "{}", err);
}

#[test]
fn test_WB_BUILD_132_a_local_change_under_changes_is_refused_as_a_limit_also_with_ignore_local() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 2; }\n");
    for words in [
        &["start", "coder", "54"][..],
        &["start", "coder", "54", "--ignore-local"][..],
    ] {
        let err = guarded(&bench, &start_unsandboxed(&bench, words));
        let line = labelled_line(&err, "wb start coder", "limit").unwrap_or_else(|| panic!("no limit: {}", err));
        assert!(line.contains("local change"), "{}", err);
        assert!(labelled_line(&err, "wb start coder", "guard").is_none(), "{}", err);
    }
}

#[test]
fn test_WB_BUILD_134_a_commit_refused_at_the_take_back_is_said_as_a_limit() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.h", "int brake(int);\n", "Change a read");
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let line = labelled_line(&err, "wb start tester", "limit").unwrap_or_else(|| panic!("no limit: {}", err));
    assert!(
        line.contains("refused, and not taken") && line.contains("Change a read"),
        "{}",
        err
    );
}

// ---- #192: a commit is taken only as it was made ----

/// A session that commits, by git's plumbing, a tree made of `HEAD`'s with the folder `parent/<name>` holding
/// the file `x`: `git add` would not take such a path, and a session need not use it.
fn plumbed(parent: &str, name: &str, message: &str) -> String {
    let nested = if parent.is_empty() {
        format!("root=$(git ls-tree HEAD; printf '040000 tree %s\\t{name}\\n' \"$g\" | cat)\n")
    } else {
        format!(
            "top=$(git ls-tree HEAD:{parent}; printf '040000 tree %s\\t{name}\\n' \"$g\" | cat)\n\
             t=$(printf '%s\\n' \"$top\" | git mktree)\n\
             root=$(git ls-tree HEAD | sed '/\\t{parent}$/d'; printf '040000 tree %s\\t{parent}\\n' \"$t\")\n"
        )
    };
    format!(
        "b=$(echo x | git hash-object -w --stdin)\n\
         g=$(printf '100644 blob %s\\tx\\n' \"$b\" | git mktree)\n\
         {nested}\
         tree=$(printf '%s\\n' \"$root\" | git mktree)\n\
         c=$(git commit-tree \"$tree\" -p HEAD -m '{message}')\n\
         git update-ref refs/heads/plan-54 \"$c\"\n"
    )
}

#[test]
fn test_WB_VIEW_33_a_path_under_a_file_entry_of_changes_is_refused_named_and_nothing_is_put_on_the_branch() {
    if !sandbox("test_WB_VIEW_33") {
        return;
    }
    // `src/new.c` is not in HEAD and does not end with `/`: a file.
    let bench = bench();
    let head = bench.head();
    bench.session(
        "mkdir src/new.c && echo x > src/new.c/x && git add src/new.c/x && git commit -q -m 'Under a new file'\n",
    );
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(
        &bench,
        &run,
        &head,
        &["src/new.c/x", "Under a new file", "outside `changes`"],
    );

    // `src/brake.c` is a file in HEAD: it is taken out and a folder put in its place.
    let bench = self::bench();
    let head = bench.head();
    bench.session("git rm -q src/brake.c && mkdir src/brake.c && echo x > src/brake.c/x && git add src/brake.c/x && git commit -q -m 'A folder for a file'\n");
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(&bench, &run, &head, &["src/brake.c/x", "A folder for a file"]);
}

const FOLDERS: &str = "issue: '54'
from: 3f0c1d9e
requirements: []
interface: |
  none
changes: [src, tests/test_brake.c, docs/, notes]
reads:
  tester: [src/brake.h, include]
  coder: [src/brake.h, include]
  reviewer: [src/brake.h]
  fixer: [src/brake.h]
existing_tests_changed: []
questions: []
";

#[test]
fn test_WB_VIEW_33_a_folder_in_head_and_a_new_path_ending_in_a_slash_cover_the_paths_under_them() {
    if !sandbox("test_WB_VIEW_33") {
        return;
    }
    let bench = bench_for(FOLDERS);
    let head = bench.head();
    bench.session(
        "mkdir -p src/a docs/deep && echo 'int b;' > src/a/b.c && echo x > docs/deep/y.md\n\
         git add src/a/b.c docs/deep/y.md && git commit -q -m 'Under folders'\n",
    );
    ok(&bench.start(&["start", "coder", "54"]));
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "Under folders\n"
    );
    assert_eq!(read(&bench.repo.path.join("src/a/b.c")), "int b;\n");
    assert_eq!(read(&bench.repo.path.join("docs/deep/y.md")), "x\n");
}

#[test]
fn test_WB_VIEW_33_a_new_path_without_a_slash_is_a_file_and_covers_itself_only() {
    if !sandbox("test_WB_VIEW_33") {
        return;
    }
    let bench = bench_for(FOLDERS);
    let head = bench.head();
    bench.session("echo x > notes && git add notes && git commit -q -m 'The file'\nmkdir -p other && echo y > other/z && git add other/z && git commit -q -m 'Elsewhere'\n");
    let run = bench.start(&["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "The file\n"
    );

    let bench = bench_for(FOLDERS);
    let head = bench.head();
    bench.session(
        "rm -f notes && mkdir notes && echo x > notes/z && git add notes/z && git commit -q -m 'Below a new file'\n",
    );
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(&bench, &run, &head, &["notes/z", "Below a new file"]);
}

#[test]
fn test_WB_VIEW_34_a_path_with_a_part_dot_git_in_any_case_is_refused_named_and_nothing_is_put_on_the_branch() {
    if !sandbox("test_WB_VIEW_34") {
        return;
    }
    for (parent, name, path) in [
        ("src", "new.c", "src/new.c/.git/x"),
        ("", ".GIT", ".GIT/x"),
        ("src", ".Git", "src/.Git/x"),
    ] {
        let bench = bench_for(FOLDERS);
        let head = bench.head();
        let body = if parent == "src" && name == "new.c" {
            // `.git` below the new file `src/new.c`, built by hand: a folder `src/new.c` with a folder `.git`.
            "b=$(echo x | git hash-object -w --stdin)\n\
             g=$(printf '100644 blob %s\\tx\\n' \"$b\" | git mktree)\n\
             n=$(printf '040000 tree %s\\t.git\\n' \"$g\" | git mktree)\n\
             top=$(git ls-tree HEAD:src; printf '040000 tree %s\\tnew.c\\n' \"$n\")\n\
             t=$(printf '%s\\n' \"$top\" | git mktree)\n\
             root=$(git ls-tree HEAD | sed '/\\tsrc$/d'; printf '040000 tree %s\\tsrc\\n' \"$t\")\n\
             tree=$(printf '%s\\n' \"$root\" | git mktree)\n\
             c=$(git commit-tree \"$tree\" -p HEAD -m 'A git folder')\n\
             git update-ref refs/heads/plan-54 \"$c\"\n"
                .to_string()
        } else {
            plumbed(parent, name, "A git folder")
        };
        bench.session(&body);
        let run = bench.start(&["start", "coder", "54"]);
        refused_back(&bench, &run, &head, &[path, "A git folder", "git does not take"]);
    }
}

#[test]
fn test_WB_VIEW_34_a_path_git_refuses_is_said_escaped_and_the_rest_is_decided_by_one_rule() {
    use watchbill::view::refused_by_git as refused;
    for path in [
        ".git",
        "a/.git",
        "a/.git/b",
        ".GIT/x",
        "a/.Git/x",
        "a/.gIT",
        // NTFS forms: trailing dots and spaces, the short name, a stream, a backslash as a separator.
        "a/.git./x",
        "a/.git /x",
        "a/.git. ./x",
        "a/git~1/x",
        "a/GIT~1",
        "a/.git::$INDEX_ALLOCATION/x",
        "a\\.git\\x",
        // HFS forms: ignorable code points inside the name.
        "a/.g\u{200c}it/x",
        "a/.git\u{feff}/x",
        "a/.\u{202e}git/x",
        // Not a path at all.
        "a//b",
        "/a",
        "a/",
        "a/./b",
        "a/../b",
        "..",
    ] {
        assert!(refused(path, "100644").is_some(), "{:?} is taken", path);
    }
    for path in [
        "a/.gitignore",
        "a/.github/x",
        "a/git/x",
        "a/git~2/x",
        "a/.gi/x",
        "a/x.git/y",
        "a/b.git",
        ".gitattributes",
        "a/.gitmodules",
        "a/.git-keep",
        "a/gitmod~1/x",
    ] {
        assert!(refused(path, "100644").is_none(), "{:?} is refused", path);
    }
    // `.gitmodules` as a link, in the forms git knows.
    for path in [
        ".gitmodules",
        "a/.GITMODULES",
        "a/gitmod~1",
        "a/GI7EBA~1",
        "a/.gitmodules ",
        "a/.git\u{200d}modules",
    ] {
        assert!(refused(path, "120000").is_some(), "{:?} is taken as a link", path);
        assert!(
            refused(path, "100644").is_none() || path.contains('\u{200d}'),
            "{:?} is refused as a file",
            path
        );
    }
    assert!(refused("a/.gitmodules", "100644").is_none());
    assert!(refused("a/.gitmodules", "120000").is_some());
}

#[test]
fn test_WB_VIEW_35_a_commit_whose_taken_tree_differs_from_the_view_s_is_refused_named_and_not_put_on_the_branch() {
    if !sandbox("test_WB_VIEW_35") {
        return;
    }
    // A tree that names `src/new.c` twice, as git allows in a tree and never in an index: put on the branch,
    // the commit would hold one of the two, and so not be the one made.
    let odd = "b=$(echo 'int fresh;' | git hash-object -w --stdin)\n\
               d=$(echo 'int other;' | git hash-object -w --stdin)\n\
               one=$(git ls-tree HEAD:src; printf '100644 blob %s\\tnew.c\\n' \"$b\")\n\
               one=$(printf '%s\\n' \"$one\" | git mktree)\n\
               two=$(printf '100644 blob %s\\tnew.c\\n' \"$d\" | git mktree)\n\
               s=$( { git cat-file tree \"$one\"; git cat-file tree \"$two\"; } | git hash-object -t tree -w --literally --stdin)\n\
               root=$(git ls-tree HEAD | sed '/\\tsrc$/d'; printf '040000 tree %s\\tsrc\\n' \"$s\")\n\
               tree=$(printf '%s\\n' \"$root\" | git mktree)\n\
               c=$(git commit-tree \"$tree\" -p HEAD -m 'A name twice')\n\
               git update-ref refs/heads/plan-54 \"$c\"\n";
    let bench = bench();
    let head = bench.head();
    bench.session(odd);
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(&bench, &run, &head, &["A name twice"]);

    // The commits before it are taken, as before a commit refused for its paths.
    let bench = self::bench();
    let head = bench.head();
    bench.session(&format!(
        "echo 'int a;' > src/brake.c && git commit -q -a -m 'First, kept'\n{}",
        odd
    ));
    let run = bench.start(&["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("A name twice"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "First, kept\n"
    );
}

// ---- #192, after the review ----

const SLASHED: &str = "issue: '54'
from: 3f0c1d9e
requirements: []
interface: |
  none
changes: [src/brake.c/, tests/test_brake.c]
reads:
  tester: [src/brake.h, include]
  coder: [src/brake.h, include]
  reviewer: [src/brake.h]
  fixer: [src/brake.h]
existing_tests_changed: []
questions: []
";

#[test]
fn test_WB_VIEW_33_an_entry_that_is_a_file_in_head_covers_that_path_only_also_when_written_with_a_slash() {
    if !sandbox("test_WB_VIEW_33") {
        return;
    }
    let bench = bench_for(SLASHED);
    let head = bench.head();
    bench.session("git rm -q src/brake.c && mkdir src/brake.c && echo x > src/brake.c/x && git add src/brake.c/x && git commit -q -m 'A folder for a file'\n");
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(&bench, &run, &head, &["src/brake.c/x", "A folder for a file"]);
}

/// A session that commits the tree of `HEAD` with the tree `src` made by `body` (a shell text that sets `s`).
fn odd_src(body: &str, message: &str) -> String {
    format!(
        "{body}root=$(git ls-tree HEAD | sed '/\\tsrc$/d'; printf '040000 tree %s\\tsrc\\n' \"$s\")\n\
         tree=$(printf '%s\\n' \"$root\" | git mktree)\n\
         c=$(git commit-tree \"$tree\" -p HEAD -m '{message}')\n\
         git update-ref refs/heads/plan-54 \"$c\"\n"
    )
}

#[test]
fn test_WB_VIEW_35_a_tree_with_a_name_twice_one_copy_as_in_head_is_refused_named_and_not_put_on_the_branch() {
    if !sandbox("test_WB_VIEW_35") {
        return;
    }
    // `brake.c` twice: the first as it is in HEAD, the second new. `diff-tree` shows one change.
    let body = "b=$(echo 'int other;' | git hash-object -w --stdin)\n\
                one=$(git ls-tree HEAD:src)\n\
                one=$(printf '%s\\n' \"$one\" | git mktree)\n\
                two=$(printf '100644 blob %s\\tbrake.c\\n' \"$b\" | git mktree)\n\
                s=$( { git cat-file tree \"$one\"; git cat-file tree \"$two\"; } | git hash-object -t tree -w --literally --stdin)\n";
    let bench = bench();
    let head = bench.head();
    bench.session(&odd_src(body, "Brake twice"));
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(&bench, &run, &head, &["Brake twice"]);
}

#[test]
fn test_WB_VIEW_35_a_tree_with_a_mode_git_rewrites_is_refused_named_and_not_put_on_the_branch() {
    if !sandbox("test_WB_VIEW_35") {
        return;
    }
    let body = "b=$(echo 'int fresh;' | git hash-object -w --stdin)\n\
                s=$(git ls-tree HEAD:src; printf '100644 blob %s\\tnew.c\\n' \"$b\")\n\
                s=$(printf '%s\\n' \"$s\" | git mktree)\n\
                s=$(git cat-file tree \"$s\" | LC_ALL=C sed 's/100644 new\\.c/100664 new.c/' | git hash-object -t tree -w --literally --stdin)\n";
    let bench = bench();
    let head = bench.head();
    bench.session(&odd_src(body, "A mode git rewrites"));
    let run = bench.start(&["start", "coder", "54"]);
    refused_back(&bench, &run, &head, &["A mode git rewrites"]);
}

#[test]
fn test_WB_VIEW_34_the_short_forms_ntfs_gives_gitmodules_are_refused_as_a_link() {
    use watchbill::view::refused_by_git as refused;
    for name in [
        "gitmod~1",
        "GITMOD~2",
        "gitmod~3",
        "gitmod~4",
        "gitmod~1 ",
        "gitmod~1.",
        "gitmod~1::$DATA",
        // The fall-back short names, 8 characters with the prefix `gi7eba`.
        "gi7eba~1",
        "gi7eba~9",
        "gi7eb~12",
        "gi7e~123",
        "gi7~1234",
        "gi~12345",
        "g~123456",
        "~1234567",
        "GI7EB~12",
        "g~123456 ",
    ] {
        let path = format!("a/{}", name);
        assert!(refused(&path, "120000").is_some(), "{:?} is taken as a link", path);
        assert!(refused(&path, "100644").is_none(), "{:?} is refused as a file", path);
    }
    for name in [
        "gitmod~5",
        "gitmod~0",
        "gitmod~10",
        "gi7eba~",
        "gi7eba~a",
        "gi7ebb~1",
        "gi7eb~1a",
        "g~12345",
        "g~1234567",
        "~12345678x",
        "gitmo~12",
        "gi7eba~12",
    ] {
        let path = format!("a/{}", name);
        assert!(refused(&path, "120000").is_none(), "{:?} is refused as a link", path);
    }
}

// ---- #172, after the review: renames, the index, ignored files, assume-unchanged ----

#[test]
fn test_WB_BUILD_33_a_rename_from_changes_to_reads_names_both_paths_and_is_refused_also_with_ignore_local() {
    let bench = bench();
    git(&bench.repo.path, &["mv", "src/brake.c", "include/c.h"]);
    for words in [
        &["start", "coder", "54"][..],
        &["start", "coder", "54", "--ignore-local"][..],
    ] {
        let err = guarded(&bench, &start_unsandboxed(&bench, words));
        assert!(err.contains("src/brake.c") && err.contains("include/c.h"), "{}", err);
        assert!(has_line(&err, "  modified: src/brake.c"), "{}", err);
        assert!(has_line(&err, "  modified: include/c.h"), "{}", err);
        // `src/brake.c` is the path of `changes` and `include/c.h` the one the plan only reads: the one of
        // `changes` comes first, so the heading's lack of a list name still says which is which.
        let at = |line: &str| err.lines().position(|found| found == line).unwrap();
        assert!(at("  modified: src/brake.c") < at("  modified: include/c.h"), "{}", err);
        assert!(err.contains("cannot be overridden"), "{}", err);
    }
}

#[test]
fn test_WB_BUILD_30_a_difference_in_the_index_only_is_named() {
    // A file staged and then deleted from the working tree, and a change staged and then put back.
    let bench = bench();
    put(&bench.repo.path, "include/x.h", "#define X 1\n");
    git(&bench.repo.path, &["add", "--", "include/x.h"]);
    fs::remove_file(bench.repo.path.join("include/x.h")).unwrap();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    git(&bench.repo.path, &["add", "--", "src/brake.h"]);
    put(&bench.repo.path, "src/brake.h", "int brake(void);\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(err.contains("include/x.h") && err.contains("src/brake.h"), "{}", err);
}

#[test]
fn test_WB_BUILD_31_an_ignored_file_under_changes_is_named_by_the_rules_of_the_checkout_and_of_the_person() {
    // Ignored by the checkout's own `.git/info/exclude`.
    let bench = bench();
    put(&bench.repo.path, ".git/info/exclude", "src/new.c\n");
    put(&bench.repo.path, "src/new.c", "int fresh;\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(err.contains("src/new.c"), "{}", err);
    // Ignored by the person's global file only: git would write over it too.
    let bench = self::bench();
    let global = bench.at("global-ignore");
    fs::write(&global, "src/new.c\n").unwrap();
    git(
        &bench.repo.path,
        &["config", "core.excludesFile", global.to_str().unwrap()],
    );
    put(&bench.repo.path, "src/new.c", "int fresh;\n");
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-local"]),
    );
    assert!(err.contains("src/new.c"), "{}", err);
    // An ignored file under `reads` is not in the view, and is not named.
    let bench = self::bench();
    put(&bench.repo.path, ".git/info/exclude", "include/o.h\n");
    put(&bench.repo.path, "include/o.h", "#define O 1\n");
    let err = text_of(&start_unsandboxed(&bench, &["start", "coder", "54"]).stderr);
    assert!(!err.contains("guard") && err.contains("bubblewrap"), "{}", err);
}

#[test]
fn test_WB_BUILD_30_a_changed_file_marked_assume_unchanged_or_skip_worktree_is_named_and_an_unchanged_one_is_not() {
    let bench = bench();
    git(&bench.repo.path, &["update-index", "--assume-unchanged", "src/brake.h"]);
    git(&bench.repo.path, &["update-index", "--skip-worktree", "src/brake.c"]);
    // Marked and not changed: nothing to name.
    let err = text_of(&start_unsandboxed(&bench, &["start", "coder", "54"]).stderr);
    assert!(!err.contains("guard") && err.contains("bubblewrap"), "{}", err);
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 2; }\n");
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "coder", "54", "--ignore-local"]),
    );
    assert!(has_line(&err, "  modified: src/brake.c"), "{}", err);
    assert!(
        has_line(&err, "  modified: src/brake.h") && err.contains("cannot be overridden"),
        "{}",
        err
    );
}

#[test]
fn test_WB_BUILD_35_a_long_list_is_said_as_the_first_20_and_a_count() {
    let bench = bench();
    for number in 0..25 {
        put(&bench.repo.path, &format!("include/f{:02}.h", number), "#define F 1\n");
        git(&bench.repo.path, &["add", "--", &format!("include/f{:02}.h", number)]);
    }
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "54"]));
    assert!(
        err.contains("include/f19.h") && !err.contains("include/f20.h") && err.contains("5 more"),
        "{}",
        err
    );
}

// ---- #172, second look: an empty view has no paths to guard ----

#[test]
fn test_WB_BUILD_30_a_view_with_no_paths_checks_nothing_and_a_changed_file_elsewhere_does_not_stop_it() {
    let file = ISSUE_54
        .replace("changes: [src/brake.c, tests/test_brake.c, src/new.c]", "changes: []")
        .replace("  tester: [src/brake.h, include]\n  coder: [src/brake.h, include]\n  reviewer: [src/brake.h]\n  fixer: [src/brake.h]\n", "  tester: []\n  coder: []\n  reviewer: []\n  fixer: []\n");
    let bench = bench_for(&file);
    put(&bench.repo.path, "src/secret.c", "changed here\n");
    put(&bench.repo.path, "src/untracked.c", "int u;\n");
    // It goes on to the view, which is where no bubblewrap is; with the flag too, and nothing is counted.
    for words in [
        &["start", "coder", "54"][..],
        &["start", "coder", "54", "--ignore-local"][..],
    ] {
        let err = text_of(&start_unsandboxed(&bench, words).stderr);
        assert!(
            !err.contains("guard") && !err.contains("src/secret.c") && err.contains("bubblewrap"),
            "{}",
            err
        );
    }
}

// ---- WB-BUILD-54 to 56, WB-MON-9: a hangup or a termination while the session runs (#221) ----
//
// A signal is sent to a process the test started, by its number. `wb` is run as the test binary itself, run
// again with only `a_helper_that_runs_wb_for_the_signal_tests_and_checks_nothing` in it, so that it can be signalled without ending this
// one. The `bwrap` is a stand-in that runs the session in the view, so these tests hold where bubblewrap cannot
// make a sandbox, and as root.

extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
    fn signal(signal: i32, handler: usize) -> usize;
}

const SIGHUP: i32 = 1;
const SIGTERM: i32 = 15;
const CHILD_ENV: &str = "WB_SIGNAL_CHILD_FOLDER";
const CHILD_SESSION: &str = "WB_SIGNAL_CHILD_SESSION";

/// A `bwrap` that makes no sandbox: it answers the probe, and else runs the words in the view.
fn stand_in_bwrap(bench: &Bench) -> PathBuf {
    let path = bench.at("bwrap");
    script(
        &path,
        "view=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --bind) view=$2; shift 3;;\n    --) shift; break;;\n    *) shift;;\n  esac\ndone\n[ \"$1\" = /usr/bin/true ] && exit 0\ncd \"$view\" && exec \"$@\"\n",
    );
    path
}

/// A `bwrap` that makes no sandbox but names the session on `--info-fd` as bubblewrap does: its own child, a
/// reaper, has the session as its one child. It writes the info only once `wb` has taken the test's signal (`sent`
/// in `log`), so that the signal comes before the session is found (#271), or, at the latest, a second and a half
/// after it started, by the clock, within the 2 seconds `wb` looks for the session (#288).
fn slow_info_bwrap(bench: &Bench) -> PathBuf {
    let path = bench.at("bwrap-slow-info");
    let log = bench.log.path.to_str().unwrap();
    script(
        &path,
        &format!(
            "view=\nfd=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --info-fd) fd=$2; shift 2;;\n    --bind) view=$2; shift 3;;\n    --) shift; break;;\n    *) shift;;\n  esac\ndone\n[ \"$1\" = /usr/bin/true ] && exit 0\ncd \"$view\" || exit 1\n( \"$@\" & wait $! ) &\nreaper=$!\n(sleep 1.5; : > {log}/late) &\nwhile [ ! -e {log}/sent ] && [ ! -e {log}/late ]; do sleep 0.01; done\necho \"{{\\\"child-pid\\\": $reaper}}\" >&\"$fd\"\nwait $reaper\nexit $?\n"
        ),
    );
    path
}

/// What the session of the signal tests does: it commits a file in its view, says its number, and waits.
const WAITS: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\necho $$ > {log}/pid\nexec sleep 30\n";

/// The same, but the session ends at a termination and says that it got it.
const TRAPS: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\ntrap 'echo got > {log}/got; kill $!; exit 0' TERM\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// A session that commits, then sends terminations to `wb` every few milliseconds from a process of its own,
/// and ends at the first one it gets: the rest come while `wb` takes the commit back (#221, WB-BUILD-57). The
/// sender stops at 1000, once the lines have an `outcome`, or once the process is no longer the test's helper, so
/// it never signals a process of anyone else.
const STORM: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\nwb=$PPID\ntrap 'exit 0' TERM\n(n=0; while [ $n -lt 1000 ] && ! ls {state}/watchbill/sessions/*/outcome >/dev/null 2>&1 && grep -qa a_helper_that_runs_wb /proc/$wb/cmdline 2>/dev/null && kill -TERM $wb 2>/dev/null; do n=$((n+1)); sleep 0.005; done) >/dev/null 2>&1 &\necho $$ > {log}/pid\nsleep 5 &\nwait\n";

// ---- #257: in a view the signal reaches the session inside bubblewrap ----
//
// These sessions run in the real bubblewrap. Each one that ends at a signal takes a second before it writes
// `got`, as a session does that ends cleanly: a session that is killed under it writes nothing.

/// Which `bwrap` the helper uses: `real`, `run` (the real one, through `view::run` with no controlling
/// terminal), or else the stand-in.
const CHILD_SANDBOX: &str = "WB_SIGNAL_CHILD_SANDBOX";

/// A session that commits, and at a termination takes a second, writes `got` and ends by the termination.
/// As `TRAPS`, but at the termination it ends by itself with 1, not by the signal (the second look at #635, note 2).
const TRAPS_FAILS: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\ntrap 'echo got > {log}/got; kill $!; exit 1' TERM\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

const CLEANLY_TERM: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\ntrap 'sleep 1; echo got > {log}/got; kill $!; trap - TERM; kill -TERM $$' TERM\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// The same at a hangup.
const CLEANLY_HUP: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\ntrap 'sleep 1; echo got > {log}/got; kill $!; trap - HUP; kill -HUP $$' HUP\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// A session with no repository, run by `view::run`: at a hangup it takes a second, writes `got` and ends.
const HANGS_UP_ALONE: &str =
    "trap 'sleep 1; echo got > {log}/got; kill $!; exit 0' HUP\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// A session that commits and ends by a termination it sends itself, with no one signalling `wb`.
const ENDS_ITSELF: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\necho $$ > {log}/pid\nsleep 0.5\nkill -TERM $$\n";

/// A session that writes the signals it started with ignored, as `/proc` gives them.
const SAYS_IGNORED: &str = "grep SigIgn /proc/self/status > {log}/ignored\necho $$ > {log}/pid\n";

// ---- #271: in a view Ctrl-C and Ctrl-\ reach the session inside bubblewrap ----

const SIGINT: i32 = 2;
const SIGQUIT: i32 = 3;

/// A session that commits, and at an interrupt takes a second, writes `got` and ends by the interrupt.
const CLEANLY_INT: &str = "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\ntrap 'sleep 1; echo got > {log}/got; kill $!; trap - INT; kill -INT $$' INT\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// The same at a quit, with no core written.
const CLEANLY_QUIT: &str = "ulimit -c 0\necho 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\ntrap 'sleep 1; echo got > {log}/got; kill $!; trap - QUIT; kill -QUIT $$' QUIT\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// A session with no repository, run by `view::run`: at an interrupt it takes a second, writes `got` and ends by it.
const INT_ALONE: &str = "trap 'sleep 1; echo got > {log}/got; kill $!; trap - INT; kill -INT $$' INT\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// The same at a quit.
const QUIT_ALONE: &str = "ulimit -c 0\ntrap 'sleep 1; echo got > {log}/got; kill $!; trap - QUIT; kill -QUIT $$' QUIT\nsleep 30 &\necho $$ > {log}/pid\nwait\n";

/// A session with no repository that writes a line `int` for each interrupt it gets, and ends by itself, writing
/// `got`, once `wb` has taken the test's signal (`sent`), so that one that `wb` sent on came before (#288). An
/// interrupt to the group kills the `sleep` of the moment, not the session. A minute is the ceiling.
const COUNTS_INTS: &str = "trap 'echo int >> {log}/ints' INT\necho $$ > {log}/pid\nn=0\nwhile [ ! -e {log}/sent ] && [ $n -lt 1200 ]; do sleep 0.05; n=$((n+1)); done\necho got > {log}/got\n";

/// The same, but it ends with 1 (the second look at #635, note 2): a session that never got the interrupt `wb` took.
const COUNTS_INTS_FAILS: &str = "trap 'echo int >> {log}/ints' INT\necho $$ > {log}/pid\nn=0\nwhile [ ! -e {log}/sent ] && [ $n -lt 1200 ]; do sleep 0.05; n=$((n+1)); done\necho got > {log}/got\nexit 1\n";

/// A session with no repository that ends by itself, writing `got`, once `wb` has taken the test's signal (`sent`)
/// and has said that the session was not found (`said`), so that a kill of bubblewrap would have come before (#288).
/// A minute is the ceiling.
const ENDS_LATER: &str = "echo $$ > {log}/pid\nn=0\nwhile { [ ! -e {log}/sent ] || ! grep -q 'not found in bubblewrap' {log}/said 2>/dev/null; } && [ $n -lt 1200 ]; do sleep 0.05; n=$((n+1)); done\necho got > {log}/got\n";

/// Not a test of a row: it does nothing unless a signal test started it. It is the part that runs `wb` in the process the signal tests start: it writes the folders it made, writes the
/// status when `wb` ends, and waits for the parent to be done with the folders.
#[test]
fn a_helper_that_runs_wb_for_the_signal_tests_and_checks_nothing() {
    let Some(folder) = std::env::var_os(CHILD_ENV).map(PathBuf::from) else {
        return;
    };
    let bench = bench();
    bench.session(match std::env::var("WB_SIGNAL_CHILD_SESSION").as_deref() {
        Ok("traps") => TRAPS,
        Ok("storm") => STORM,
        Ok("cleanly-term") => CLEANLY_TERM,
        Ok("cleanly-hup") => CLEANLY_HUP,
        Ok("hangs-up-alone") => HANGS_UP_ALONE,
        Ok("ends-itself") => ENDS_ITSELF,
        Ok("says-ignored") => SAYS_IGNORED,
        Ok("cleanly-int") => CLEANLY_INT,
        Ok("cleanly-quit") => CLEANLY_QUIT,
        Ok("int-alone") => INT_ALONE,
        Ok("quit-alone") => QUIT_ALONE,
        Ok("counts-ints") => COUNTS_INTS,
        Ok("counts-ints-fails") => COUNTS_INTS_FAILS,
        Ok("traps-fails") => TRAPS_FAILS,
        Ok("ends-later") => ENDS_LATER,
        _ => WAITS,
    });
    let sandbox = match std::env::var(CHILD_SANDBOX).as_deref() {
        Ok("real") | Ok("run") | Ok("run-in-group") => PathBuf::from(watchbill::view::BWRAP),
        Ok("run-slow-info") => slow_info_bwrap(&bench),
        // The stand-in that writes nothing on the info fd, through `view::run`, with and without `--new-session`.
        Ok("run-stand-in") | Ok("run-stand-in-in-group") => stand_in_bwrap(&bench),
        _ => stand_in_bwrap(&bench),
    };
    let paths = format!(
        "{}\n{}\n{}\n",
        bench.repo.path.display(),
        bench.log.path.display(),
        bench.state.path.display()
    );
    fs::write(folder.join("paths.tmp"), paths).unwrap();
    fs::rename(folder.join("paths.tmp"), folder.join("paths")).unwrap();
    let through_run = std::env::var(CHILD_SANDBOX).ok().filter(|how| {
        [
            "run",
            "run-in-group",
            "run-slow-info",
            "run-stand-in",
            "run-stand-in-in-group",
        ]
        .contains(&how.as_str())
    });
    let status = if let Some(how) = through_run {
        // The session in bubblewrap with no controlling terminal, as where `dev.tty.legacy_tiocsti` is not 0 (#257),
        // or, with `run-in-group`, in the process group of `wb` (#271).
        let view = folder_named("view");
        let words = [bench.at("session.sh").to_str().unwrap().to_string()];
        let plan = watchbill::view::Plan {
            view: &view.path,
            checkout: &bench.repo.path,
            binds: vec![(bench.log.path.clone(), true)],
            organisation: None,
            home: Some(&bench.home.path),
            new_session: !how.ends_with("in-group"),
            words: &words,
        };
        // What `wb` says goes to `said` in the log folder, where a session can wait for it (#288).
        let mut said = fs::File::create(bench.log.path.join("said")).unwrap();
        match watchbill::view::run_saying(&sandbox, &plan, "wb start", &mut said) {
            Ok(status) => {
                use std::os::unix::process::ExitStatusExt;
                // The signal that ended the session, as `wb start` names it in `outcome` (#271).
                if let Some(number) = status.signal() {
                    fs::write(folder.join("signal"), format!("{}\n", number)).unwrap();
                }
                status.code().unwrap_or(-3)
            }
            Err(_) => -1,
        }
    } else {
        code(&bench.start_by(&sandbox, &["start", "coder", "54"])).unwrap_or(-1)
    };
    fs::write(folder.join("status.tmp"), format!("{}\n", status)).unwrap();
    fs::rename(folder.join("status.tmp"), folder.join("status")).unwrap();
    for _ in 0..600 {
        if folder.join("release").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Waits at most `seconds` for `ready` to be true.
fn wait_for(seconds: u64, mut ready: impl FnMut() -> bool) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    while std::time::Instant::now() < end {
        if ready() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    ready()
}

/// What the run of `wb` with a signal left.
struct Signalled {
    /// The status of `wb`, or -2 when it had not ended after a minute.
    status: i32,
    outcome: String,
    back: String,
    /// The messages of the commits `[end] <stamp>` on the plan's ref of 54, newest first (#366, #415).
    ends: Vec<String>,
    subjects: String,
    /// What a session that traps the termination wrote when it got it.
    got: String,
    /// The line `SigIgn` of a session that wrote it.
    ignored: String,
    /// A line `int` for each interrupt a session that counts them got.
    ints: String,
    /// The signal that ended the session, by its number, where `view::run` ran it.
    signal: String,
}

/// Starts `wb start coder 54`, sends `to_wb` to it when the session waits, then, once `wb` has taken it, `to_session` to
/// the session when there is one, and gathers what was left. Nothing waits longer than a minute.
fn signalled(session_is: &str, to_wb: Option<i32>, to_session: Option<i32>) -> Signalled {
    signalled_how(How {
        session_is,
        sandbox: "stand-in",
        to_wb,
        to_group: false,
        to_session,
        hangup_ignored: false,
    })
}

/// How `signalled_how` runs `wb` and signals it.
struct How<'a> {
    session_is: &'a str,
    /// `stand-in`, `real`, `run`, `run-in-group`, `run-slow-info`, `run-stand-in` or `run-stand-in-in-group`, as
    /// `CHILD_SANDBOX` says.
    sandbox: &'a str,
    to_wb: Option<i32>,
    /// Whether `to_wb` goes to the whole process group of `wb`, as a terminal sends a hangup, and not to `wb` alone.
    to_group: bool,
    to_session: Option<i32>,
    /// Whether `wb` is started with SIGHUP ignored, as by `nohup`.
    hangup_ignored: bool,
}

fn signalled_how(how: How) -> Signalled {
    signalled_ignoring(how, &[])
}

/// The same, with `wb` started with the signals `ignored` ignored too, as by a shell that runs it in the
/// background (#271).
fn signalled_ignoring(how: How, ignored: &[i32]) -> Signalled {
    signalled_full(how, ignored, false)
}

/// As `signalled_how`, and where `stop` is true the file `stop` is written in the start's folder before `to_wb` is
/// sent, as `wb stop` writes it before its termination (WB-BUILD-246, #534; #415).
fn signalled_stopping(how: How, stop: bool) -> Signalled {
    signalled_full(how, &[], stop)
}

fn signalled_full(how: How, ignored: &[i32], stop: bool) -> Signalled {
    use std::os::unix::process::CommandExt;
    let How {
        session_is,
        sandbox,
        to_wb,
        to_group,
        to_session,
        hangup_ignored,
    } = how;
    let mut ignored = ignored.to_vec();
    if hangup_ignored {
        ignored.push(SIGHUP);
    }
    let parent = folder_named("signalled");
    let folder = parent.path.clone();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "a_helper_that_runs_wb_for_the_signal_tests_and_checks_nothing",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, &folder)
        .env(CHILD_SESSION, session_is)
        .env(CHILD_SANDBOX, sandbox)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if to_group {
        // A group of its own, so that a signal to the group reaches no process but those of this run.
        command.process_group(0);
    }
    // The held signals start at their default, whatever this test was started with (`nohup cargo test`, a
    // background job), and then those of `ignored` are ignored. Only `signal(2)`, which may be called between
    // fork and exec.
    unsafe {
        command.pre_exec(move || {
            for number in [SIGINT, SIGQUIT, SIGHUP, SIGTERM] {
                signal(number, 0);
            }
            for number in &ignored {
                signal(*number, 1);
            }
            Ok(())
        });
    }
    // Ended and waited for when dropped, also where this test panics before the end below (#415).
    let mut child = Running(command.spawn().expect("the test binary could not be started"));
    let found = (|| {
        if !wait_for(60, || folder.join("paths").exists()) {
            return Err("the folders were not made".to_string());
        }
        let paths = read(&folder.join("paths"));
        let mut at = paths.lines().map(PathBuf::from);
        let (repo, log, state) = (at.next().unwrap(), at.next().unwrap(), at.next().unwrap());
        if !wait_for(60, || read_if(&log.join("pid")).ends_with('\n')) {
            return Err("the session did not start".to_string());
        }
        let session: i32 = read(&log.join("pid")).trim().parse().unwrap();
        if stop {
            // The start's folder of the one session, as `wb stop` finds it (#534).
            let Some(start) = fs::read_dir(state.join("watchbill/sessions"))
                .ok()
                .and_then(|found| found.map(|entry| entry.unwrap().path()).next())
            else {
                return Err("the start's folder was not made".to_string());
            };
            fs::write(start.join("stop"), "by: Ada Lovelace <ada@example.org>\n").unwrap();
        }
        if let Some(signal) = to_wb {
            let to = if to_group {
                -(child.id() as i32)
            } else {
                child.id() as i32
            };
            if unsafe { kill(to, signal) } != 0 {
                return Err("the signal could not be sent to wb".to_string());
            }
            // `wb` has taken it once its handler has run: then, and not after a time, the session is signalled, and
            // a session or a stand-in that waits for `sent` goes on (#288).
            if !wait_for(60, || taken(child.id() as i32, signal)) {
                return Err("wb did not take the signal within a minute".to_string());
            }
            fs::write(log.join("sent"), "").unwrap();
        }
        if let Some(signal) = to_session {
            if unsafe { kill(session, signal) } != 0 {
                return Err("the signal could not be sent to the session".to_string());
            }
        }
        let status = if wait_for(60, || {
            folder.join("status").exists() || child.try_wait().ok().flatten().is_some()
        }) && folder.join("status").exists()
        {
            read(&folder.join("status")).trim().parse().unwrap()
        } else {
            -2
        };
        let one = fs::read_dir(state.join("watchbill/sessions"))
            .ok()
            .and_then(|found| found.map(|entry| entry.unwrap().path()).next());
        let (outcome, back) = match one {
            Some(one) => (read_if(&one.join("outcome")), read_if(&one.join("back"))),
            None => (String::new(), String::new()),
        };
        let log_of = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["log", "--format=%s", "plan-54"])
            .env_clear()
            .envs(env())
            .output();
        let ends = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["log", "--format=%B%x00", "refs/watchbill/plans/54"])
            .env_clear()
            .envs(env())
            .output()
            .map(|run| {
                text_of(&run.stdout)
                    .split('\0')
                    .map(|message| message.trim_start_matches('\n').to_string())
                    .filter(|message| message.starts_with("[end] "))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Signalled {
            status,
            outcome,
            back,
            ends,
            subjects: log_of.map(|run| text_of(&run.stdout)).unwrap_or_default(),
            got: read_if(&log.join("got")),
            ignored: read_if(&log.join("ignored")),
            ints: read_if(&log.join("ints")),
            signal: read_if(&folder.join("signal")),
        })
    })();
    // The session of a run that went wrong is ended too, by its number.
    let _ = fs::write(folder.join("release"), "");
    if !wait_for(10, || child.try_wait().ok().flatten().is_some()) {
        let _ = child.kill();
        let _ = child.wait();
    }
    found.unwrap_or_else(|why| panic!("{}", why))
}

/// Whether process `pid` has no `signal` waiting for it, as `ShdPnd` of `/proc/<pid>/status` says: one sent to the
/// process is taken there until a thread of it takes it and runs its handler. A process that has ended has none.
fn taken(pid: i32, signal: i32) -> bool {
    let status = read_if(Path::new(&format!("/proc/{}/status", pid)));
    let Some(mask) = status.lines().find_map(|line| line.strip_prefix("ShdPnd:")) else {
        return true;
    };
    u64::from_str_radix(mask.trim(), 16)
        .map(|mask| mask & (1 << (signal - 1)) == 0)
        .unwrap_or(false)
}

fn read_if(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn test_WB_BUILD_54_a_hangup_sent_to_wb_while_the_session_runs_does_not_end_it_and_the_commit_is_taken_back() {
    let found = signalled("waits", Some(SIGHUP), Some(SIGHUP));
    assert_eq!(found.status, 1, "wb did not wait for the session and give its status");
    assert_eq!(found.subjects.lines().next(), Some("A new file"), "{}", found.subjects);
    assert!(
        found
            .back
            .lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A new file")),
        "{}",
        found.back
    );
}

#[test]
fn test_WB_BUILD_54_a_termination_sent_to_wb_while_the_session_runs_does_not_end_it_before_the_commit_is_taken_back() {
    let found = signalled("waits", Some(SIGTERM), None);
    assert_eq!(found.status, 1);
    assert_eq!(found.subjects.lines().next(), Some("A new file"), "{}", found.subjects);
    assert!(
        found.back.lines().any(|line| line.starts_with("taken: ")),
        "{}",
        found.back
    );
}

#[test]
fn test_WB_BUILD_55_a_termination_sent_to_wb_alone_ends_the_session() {
    let found = signalled("traps", Some(SIGTERM), None);
    // The test never signals the session: it got the termination from `wb`.
    assert_eq!(found.got, "got\n", "the session was not sent the termination");
    assert_ne!(found.status, -2, "the session was not ended");
    assert!(found.outcome.starts_with("outcome: ended\n"), "{}", found.outcome);
}

#[test]
fn test_WB_BUILD_57_terminations_sent_while_the_commits_are_taken_back_do_not_end_wb_before_the_lines_are_written() {
    // What `wb` wrote is the proof: a termination that ends `wb` during the take-back leaves no `outcome`. The
    // helper's own status is not asserted: a last termination may come after the lines are written and the hold
    // is let go, and end the helper then, which is right.
    let found = signalled("storm", None, None);
    assert!(
        found
            .back
            .lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A new file")),
        "{}",
        found.back
    );
    assert!(
        found.outcome.starts_with("outcome: ended\nstatus: 0\n"),
        "{}",
        found.outcome
    );
}

#[test]
fn test_WB_MON_9_outcome_names_the_signal_that_ended_the_session() {
    let found = signalled("waits", Some(SIGHUP), Some(SIGHUP));
    assert!(
        found.outcome.lines().any(|line| line == "signal: SIGHUP"),
        "{}",
        found.outcome
    );
    let found = signalled("waits", Some(SIGTERM), None);
    assert!(
        found.outcome.lines().any(|line| line == "signal: SIGTERM"),
        "{}",
        found.outcome
    );
}

// ---- #415: the end of a session is a signed record of how it ended ----
//
// The word is read from the line `end:` of the one `[end] <stamp>` commit the run left on the plan's ref (reading 1 of
// #415). A session ended by a signal that `wb` saw is `interrupted`; a termination with the file `stop` in the start's
// folder, which `wb stop` writes first (#534), is `cancelled` (reading 3).

/// The words of the lines `end:` of the one end the run left, or a panic naming what it left.
fn end_words(found: &Signalled) -> Vec<String> {
    assert_eq!(found.ends.len(), 1, "not one end on the plan's ref: {:?}", found.ends);
    found.ends[0]
        .lines()
        .filter_map(|line| line.strip_prefix("end: "))
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_BUILD_219_a_session_that_wb_stop_ended_is_recorded_as_cancelled() {
    // Changed by the review of #635 (finding 1): the session ends by the termination, so that `wb start` does not end
    // with 0. A session that traps it and ends with 0 is `completed` (the reading of WB-BUILD-218 against 220).
    let found = signalled_stopping(
        How {
            session_is: "cleanly-term",
            sandbox: "stand-in",
            to_wb: Some(SIGTERM),
            to_group: false,
            to_session: None,
            hangup_ignored: false,
        },
        true,
    );
    assert_eq!(found.got, "got\n", "the session was not sent the termination");
    assert_ne!(found.status, 0, "wb start ended with 0");
    assert_eq!(end_words(&found), ["cancelled"], "{:?}", found.ends);
}

#[test]
fn test_WB_BUILD_220_a_termination_with_no_file_stop_is_recorded_as_interrupted() {
    // Changed by the review of #635 (finding 1): the session ends by the termination, as in WB-BUILD-219 above.
    let found = signalled("cleanly-term", Some(SIGTERM), None);
    assert_eq!(found.got, "got\n", "the session was not sent the termination");
    assert_ne!(found.status, 0, "wb start ended with 0");
    assert_eq!(end_words(&found), ["interrupted"], "{:?}", found.ends);
}

#[test]
fn test_WB_BUILD_220_a_hangup_an_interrupt_and_a_quit_that_wb_saw_are_each_recorded_as_interrupted() {
    for signal in [SIGHUP, SIGINT, SIGQUIT] {
        let found = signalled("waits", Some(signal), Some(signal));
        assert_ne!(found.status, -2, "the session was not ended by {}", signal);
        assert_eq!(
            end_words(&found),
            ["interrupted"],
            "signal {}: {:?}",
            signal,
            found.ends
        );
    }
}

#[test]
fn test_WB_BUILD_220_a_hangup_with_the_file_stop_is_still_interrupted_not_cancelled() {
    // Only the termination of `wb stop` is `cancelled`: the file alone makes no other signal one.
    let found = signalled_stopping(
        How {
            session_is: "waits",
            sandbox: "stand-in",
            to_wb: Some(SIGHUP),
            to_group: false,
            to_session: Some(SIGHUP),
            hangup_ignored: false,
        },
        true,
    );
    assert_eq!(end_words(&found), ["interrupted"], "{:?}", found.ends);
}

#[test]
fn test_WB_BUILD_218_a_session_that_ends_by_a_signal_of_its_own_is_failed_never_interrupted() {
    // No one signals `wb`: the session ends by a termination it sends itself, so it ended by itself.
    let found = signalled("ends-itself", None, None);
    assert_ne!(found.status, -2, "the session was not ended");
    assert_eq!(end_words(&found), ["failed"], "{:?}", found.ends);
}

#[test]
fn test_WB_BUILD_218_a_session_that_goes_on_after_an_interrupt_and_ends_with_0_is_completed_never_interrupted() {
    // The review of #635 (finding 1): `wb` takes an interrupt, and the session carries on and ends by itself with 0, as
    // an agent does after one Ctrl-C. A signal counts only where it ended the session.
    let found = signalled("counts-ints", Some(SIGINT), None);
    assert_eq!(found.got, "got\n", "the session did not end by itself");
    assert_eq!(found.status, 0, "wb start did not end with 0");
    assert_eq!(end_words(&found), ["completed"], "{:?}", found.ends);
}

#[test]
fn test_WB_BUILD_245_a_session_that_traps_a_termination_and_ends_with_0_is_completed_with_the_file_stop_or_without() {
    // The reading of WB-BUILD-218 against WB-BUILD-220 (#415): where `wb start` ends with 0, the end is `completed`,
    // whatever signal came before it.
    for stop in [false, true] {
        let found = signalled_stopping(
            How {
                session_is: "traps",
                sandbox: "stand-in",
                to_wb: Some(SIGTERM),
                to_group: false,
                to_session: None,
                hangup_ignored: false,
            },
            stop,
        );
        assert_eq!(
            found.got, "got\n",
            "stop {}: the session was not sent the termination",
            stop
        );
        assert_eq!(found.status, 0, "stop {}: wb start did not end with 0", stop);
        assert_eq!(end_words(&found), ["completed"], "stop {}: {:?}", stop, found.ends);
    }
}

#[test]
fn test_WB_BUILD_218_a_session_that_never_got_the_interrupt_and_ends_with_1_is_failed_never_interrupted() {
    // The second look at #635 (note 2): `wb` takes an interrupt, the session never gets it and ends by itself with 1. A
    // signal counts only where the session itself ended by one.
    let found = signalled("counts-ints-fails", Some(SIGINT), None);
    assert_eq!(found.got, "got\n", "the session did not end by itself");
    assert_eq!(found.ints, "", "the session got the interrupt");
    assert_eq!(found.status, 1, "wb start did not end with 1");
    assert_eq!(end_words(&found), ["failed"], "{:?}", found.ends);
}

#[test]
fn test_WB_BUILD_245_a_session_that_traps_a_termination_and_ends_with_1_is_failed_with_the_file_stop_or_without() {
    // The second look at #635 (note 2), and the reading of WB-BUILD-219 on #415: a session that takes the termination
    // and ends by itself with 1 was neither stopped nor ended by a signal, so it is `failed`, not `cancelled` or
    // `interrupted`.
    for stop in [false, true] {
        let found = signalled_stopping(
            How {
                session_is: "traps-fails",
                sandbox: "stand-in",
                to_wb: Some(SIGTERM),
                to_group: false,
                to_session: None,
                hangup_ignored: false,
            },
            stop,
        );
        assert_eq!(
            found.got, "got\n",
            "stop {}: the session was not sent the termination",
            stop
        );
        assert_eq!(found.status, 1, "stop {}: wb start did not end with 1", stop);
        assert_eq!(end_words(&found), ["failed"], "stop {}: {:?}", stop, found.ends);
    }
}

/// What the run left with `how`, the real bubblewrap and the session `session_is`, or none where bubblewrap
/// cannot make a sandbox here, which is said.
fn in_bubblewrap(test: &str, how: How) -> Option<Signalled> {
    if !sandbox(test) {
        return None;
    }
    Some(signalled_how(how))
}

#[test]
fn test_WB_BUILD_55_in_a_view_a_termination_sent_to_wb_reaches_the_session_inside_bubblewrap() {
    let how = How {
        session_is: "cleanly-term",
        sandbox: "real",
        to_wb: Some(SIGTERM),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_BUILD_55_in_a_view", how) else {
        return;
    };
    // The test never signals the session: it got the termination from `wb`, and was not killed under it.
    assert_eq!(
        found.got, "got\n",
        "the session did not end by itself: {}",
        found.outcome
    );
    assert_eq!(found.subjects.lines().next(), Some("A new file"), "{}", found.subjects);
    assert!(
        found
            .back
            .lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A new file")),
        "{}",
        found.back
    );
    assert!(
        found.outcome.lines().any(|line| line == "signal: SIGTERM"),
        "{}",
        found.outcome
    );
    assert_eq!(found.status, 1);
}

#[test]
fn test_WB_VIEW_57_a_hangup_to_the_group_of_wb_ends_neither_bubblewrap_nor_the_session_under_it() {
    // A terminal sends its hangup to the whole foreground group: `wb`, bubblewrap and, with no new terminal
    // session, the session too. Where the session has no controlling terminal, `wb` sends it on (WB-BUILD-85).
    let how = How {
        session_is: "cleanly-hup",
        sandbox: "real",
        to_wb: Some(SIGHUP),
        to_group: true,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_VIEW_57", how) else {
        return;
    };
    assert_eq!(
        found.got, "got\n",
        "the session did not end by itself: {}",
        found.outcome
    );
    assert_eq!(found.subjects.lines().next(), Some("A new file"), "{}", found.subjects);
    assert!(
        found
            .back
            .lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A new file")),
        "{}",
        found.back
    );
    assert!(
        found.outcome.lines().any(|line| line == "signal: SIGHUP"),
        "{}",
        found.outcome
    );
    assert_eq!(found.status, 1);
}

#[test]
fn test_WB_VIEW_57_with_no_controlling_terminal_a_hangup_to_the_group_ends_neither_bubblewrap_nor_the_session() {
    // The session is in a terminal session of its own: the group's hangup reaches `wb` and bubblewrap only, and
    // `wb` sends it on (WB-BUILD-85).
    let how = How {
        session_is: "hangs-up-alone",
        sandbox: "run",
        to_wb: Some(SIGHUP),
        to_group: true,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_VIEW_57_with_no_controlling_terminal", how) else {
        return;
    };
    assert_eq!(found.got, "got\n", "the session did not end by itself");
    assert_eq!(found.status, 0);
}

#[test]
fn test_WB_BUILD_87_where_bubblewrap_names_no_session_wb_says_a_termination_will_not_reach_it() {
    // The stand-in writes nothing on the info fd, and the session runs until `wb` has said the line (#288).
    let slow = bench();
    slow.session(UNTIL_SAID);
    let sandbox = stand_in_bwrap(&slow);
    let said = slow.log.path.join("said");
    slow.start_saying(
        &sandbox,
        &["start", "coder", "54"],
        &mut fs::File::create(&said).unwrap(),
    );
    let err = read(&said);
    let said: Vec<&str> = err
        .lines()
        .filter(|line| line.contains("a termination of wb goes to bubblewrap"))
        .collect();
    assert_eq!(said.len(), 1, "{}", err);
    assert!(
        said[0].starts_with("wb start coder: the session was not found in bubblewrap"),
        "{}",
        err
    );
    // A session that ends at once is not said to be lost.
    let quick = bench();
    quick.session("exit 0\n");
    let sandbox = stand_in_bwrap(&quick);
    let run = quick.start_by(&sandbox, &["start", "coder", "54"]);
    assert!(
        !text_of(&run.stderr).contains("was not found in bubblewrap"),
        "{}",
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_87_a_session_that_ends_as_the_info_fd_closes_is_not_said_to_be_lost() {
    // A process that ends closes its files before it can be waited for: `wb` sees the info end and the process still
    // there (#273). The stand-in closes the info fd and ends a moment later, as a loaded machine makes `exit 0` do.
    let bench = bench();
    bench.session("exit 0\n");
    let path = bench.at("bwrap-closing");
    script(&path, "fd=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --info-fd) fd=$2; shift 2;;\n    --) shift; break;;\n    *) shift;;\n  esac\ndone\n[ \"$1\" = /usr/bin/true ] && exit 0\neval \"exec $fd>&-\"\nsleep 0.1\nexit 0\n");
    let run = bench.start_by(&path, &["start", "coder", "54"]);
    assert!(
        !text_of(&run.stderr).contains("was not found in bubblewrap"),
        "{}",
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_85_with_no_controlling_terminal_a_hangup_sent_to_wb_is_sent_on_to_the_session() {
    let how = How {
        session_is: "hangs-up-alone",
        sandbox: "run",
        to_wb: Some(SIGHUP),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_BUILD_85", how) else {
        return;
    };
    assert_eq!(found.got, "got\n", "the session was not sent the hangup");
    assert_eq!(found.status, 0);
}

#[test]
fn test_WB_MON_15_a_session_in_a_view_ended_by_a_signal_is_named_by_the_signal_in_outcome() {
    let how = How {
        session_is: "ends-itself",
        sandbox: "real",
        to_wb: None,
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_MON_15", how) else {
        return;
    };
    assert!(
        found.outcome.starts_with("outcome: ended\nsignal: SIGTERM\n"),
        "{}",
        found.outcome
    );
    assert!(
        !found.outcome.lines().any(|line| line.starts_with("status: ")),
        "{}",
        found.outcome
    );
    assert!(
        found
            .back
            .lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A new file")),
        "{}",
        found.back
    );
}

/// Whether signal `number` is in the mask of a line `SigIgn:` of `/proc/<pid>/status`.
fn ignores(line: &str, number: u32) -> bool {
    let mask = line
        .trim()
        .strip_prefix("SigIgn:")
        .map(str::trim)
        .unwrap_or_else(|| panic!("no SigIgn: {:?}", line));
    u64::from_str_radix(mask, 16).unwrap() & (1 << (number - 1)) != 0
}

#[test]
fn test_WB_VIEW_58_the_session_in_a_view_starts_with_the_hangup_and_the_termination_as_wb_found_them() {
    let how = How {
        session_is: "says-ignored",
        sandbox: "real",
        to_wb: None,
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_VIEW_58", how) else {
        return;
    };
    assert!(
        !ignores(&found.ignored, 1) && !ignores(&found.ignored, 15),
        "{}",
        found.ignored
    );
    // As by `nohup`: the hangup stays ignored, the termination does not.
    let how = How {
        session_is: "says-ignored",
        sandbox: "real",
        to_wb: None,
        to_group: false,
        to_session: None,
        hangup_ignored: true,
    };
    let found = signalled_how(how);
    assert!(
        ignores(&found.ignored, 1) && !ignores(&found.ignored, 15),
        "{}",
        found.ignored
    );
}

#[test]
fn test_WB_VIEW_59_an_interrupt_to_the_group_of_wb_ends_neither_bubblewrap_nor_the_session_under_it() {
    // Ctrl-C: the terminal sends the interrupt to the whole foreground group. `wb start` gives the session a
    // controlling terminal or none as the kernel says; with none, `wb` sends it on (WB-BUILD-107).
    let how = How {
        session_is: "cleanly-int",
        sandbox: "real",
        to_wb: Some(SIGINT),
        to_group: true,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_VIEW_59_an_interrupt", how) else {
        return;
    };
    assert_eq!(
        found.got, "got\n",
        "the session did not end by itself: {}",
        found.outcome
    );
    assert_eq!(found.subjects.lines().next(), Some("A new file"), "{}", found.subjects);
    assert!(
        found
            .back
            .lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A new file")),
        "{}",
        found.back
    );
    assert!(
        found.outcome.lines().any(|line| line == "signal: SIGINT"),
        "{}",
        found.outcome
    );
    assert_eq!(found.status, 1);
}

#[test]
fn test_WB_VIEW_59_a_quit_to_the_group_of_wb_ends_neither_bubblewrap_nor_the_session_under_it() {
    // Ctrl-\, as Ctrl-C.
    let how = How {
        session_is: "cleanly-quit",
        sandbox: "real",
        to_wb: Some(SIGQUIT),
        to_group: true,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_VIEW_59_a_quit", how) else {
        return;
    };
    assert_eq!(
        found.got, "got\n",
        "the session did not end by itself: {}",
        found.outcome
    );
    assert_eq!(found.subjects.lines().next(), Some("A new file"), "{}", found.subjects);
    assert!(
        found
            .back
            .lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A new file")),
        "{}",
        found.back
    );
    assert!(
        found.outcome.lines().any(|line| line == "signal: SIGQUIT"),
        "{}",
        found.outcome
    );
    assert_eq!(found.status, 1);
}

#[test]
fn test_WB_BUILD_107_with_no_controlling_terminal_an_interrupt_to_the_group_reaches_the_session() {
    // The session is in a terminal session of its own (`--new-session`): the group's interrupt reaches `wb` and
    // bubblewrap only, and `wb` sends it on. The session ends by it, which `wb start` names in `outcome`.
    let how = How {
        session_is: "int-alone",
        sandbox: "run",
        to_wb: Some(SIGINT),
        to_group: true,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_BUILD_107_an_interrupt", how) else {
        return;
    };
    assert_eq!(
        found.got, "got\n",
        "the session was not sent the interrupt, or was killed under it"
    );
    assert_eq!(
        found.signal, "2\n",
        "the session did not end by the interrupt (status {})",
        found.status
    );
}

#[test]
fn test_WB_BUILD_107_with_no_controlling_terminal_a_quit_to_the_group_reaches_the_session() {
    let how = How {
        session_is: "quit-alone",
        sandbox: "run",
        to_wb: Some(SIGQUIT),
        to_group: true,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_BUILD_107_a_quit", how) else {
        return;
    };
    assert_eq!(
        found.got, "got\n",
        "the session was not sent the quit, or was killed under it"
    );
    assert_eq!(
        found.signal, "3\n",
        "the session did not end by the quit (status {})",
        found.status
    );
}

#[test]
fn test_WB_BUILD_108_with_a_controlling_terminal_the_session_gets_an_interrupt_to_the_group_once() {
    // No `--new-session`: the session is in the group, and gets the interrupt there. `wb` does not send it on.
    let how = How {
        session_is: "counts-ints",
        sandbox: "run-in-group",
        to_wb: Some(SIGINT),
        to_group: true,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_BUILD_108", how) else {
        return;
    };
    assert_eq!(found.got, "got\n", "the session did not end by itself");
    assert_eq!(found.ints, "int\n", "the session did not get the interrupt once");
    assert_eq!(found.status, 0);
}

#[test]
fn test_WB_BUILD_108_with_a_controlling_terminal_an_interrupt_to_wb_alone_is_not_sent_on() {
    // If `wb` sent it on, the session would get one; it gets none.
    let how = How {
        session_is: "counts-ints",
        sandbox: "run-in-group",
        to_wb: Some(SIGINT),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_BUILD_108_to_wb_alone", how) else {
        return;
    };
    assert_eq!(found.got, "got\n", "the session did not end by itself");
    assert_eq!(found.ints, "", "the interrupt was sent on to the session");
    assert_eq!(found.status, 0);
}

#[test]
fn test_WB_BUILD_109_where_bubblewrap_names_no_session_an_interrupt_to_wb_ends_bubblewrap_and_the_session() {
    // The stand-in writes nothing on the info fd and runs the session itself, which waits 30 seconds, with no
    // controlling terminal. The interrupt is sent to `wb` alone, so only `wb` can end it.
    let how = How {
        session_is: "waits",
        sandbox: "run-stand-in",
        to_wb: Some(SIGINT),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let found = signalled_how(how);
    assert_ne!(found.status, -2, "wb had not ended after a minute");
    assert_eq!(
        found.signal, "9\n",
        "bubblewrap was not killed (status {})",
        found.status
    );
}

#[test]
fn test_WB_BUILD_109_where_bubblewrap_names_no_session_a_quit_to_wb_ends_bubblewrap_and_the_session() {
    let how = How {
        session_is: "waits",
        sandbox: "run-stand-in",
        to_wb: Some(SIGQUIT),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let found = signalled_how(how);
    assert_ne!(found.status, -2, "wb had not ended after a minute");
    assert_eq!(
        found.signal, "9\n",
        "bubblewrap was not killed (status {})",
        found.status
    );
}

#[test]
fn test_WB_BUILD_109_with_a_controlling_terminal_an_interrupt_to_wb_does_not_kill_bubblewrap() {
    // No `--new-session`: the session would get Ctrl-C from the terminal itself, so bubblewrap is not killed
    // under it. The session runs on and ends by itself.
    let how = How {
        session_is: "ends-later",
        sandbox: "run-stand-in-in-group",
        to_wb: Some(SIGINT),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let found = signalled_how(how);
    assert_eq!(
        found.got, "got\n",
        "bubblewrap was killed under the session (status {}, signal {:?})",
        found.status, found.signal
    );
    assert_eq!(found.status, 0);
}

/// A session that runs until `wb` has said, in `said` of the log folder, that it was not found, and then ends with
/// 0: it does not race the time `wb` looks for it (#288). A minute is the ceiling.
const UNTIL_SAID: &str = "n=0\nwhile ! grep -q 'not found in bubblewrap' {log}/said 2>/dev/null && [ $n -lt 1200 ]; do sleep 0.05; n=$((n+1)); done\nexit 0\n";

/// What `view::run_saying` says, with the stand-in that writes nothing on the info fd and a session that runs until
/// it is said (`UNTIL_SAID`), with `--new-session` or without it.
fn said_for_lost(new_session: bool) -> String {
    let slow = bench();
    slow.session(UNTIL_SAID);
    let sandbox = stand_in_bwrap(&slow);
    let view = folder_named("view");
    let words = [slow.at("session.sh").to_str().unwrap().to_string()];
    let plan = watchbill::view::Plan {
        view: &view.path,
        checkout: &slow.repo.path,
        binds: vec![(slow.log.path.clone(), true)],
        organisation: None,
        home: Some(&slow.home.path),
        new_session,
        words: &words,
    };
    let said = slow.log.path.join("said");
    let status =
        watchbill::view::run_saying(&sandbox, &plan, "wb start coder", &mut fs::File::create(&said).unwrap()).unwrap();
    assert!(status.success(), "{:?}: {}", status, read(&said));
    read(&said)
}

#[test]
fn test_WB_BUILD_110_the_line_for_a_session_not_found_says_what_an_interrupt_and_a_hangup_do() {
    let err = said_for_lost(true);
    let said: Vec<&str> = err
        .lines()
        .filter(|line| line.contains("was not found in bubblewrap"))
        .collect();
    assert_eq!(said.len(), 1, "{}", err);
    assert!(said[0].contains("a hangup does not reach it either"), "{}", err);
    assert!(
        said[0].contains("an interrupt or a quit (Ctrl-C, Ctrl-\\) ends bubblewrap and the session with it"),
        "{}",
        err
    );
    // With a controlling terminal the session gets those from the terminal, and the line does not name them.
    let err = said_for_lost(false);
    let said: Vec<&str> = err
        .lines()
        .filter(|line| line.contains("was not found in bubblewrap"))
        .collect();
    assert_eq!(said.len(), 1, "{}", err);
    assert!(!said[0].contains("hangup") && !said[0].contains("interrupt"), "{}", err);
}

#[test]
fn test_WB_BUILD_111_an_interrupt_that_comes_before_the_session_is_found_is_sent_on_when_it_is() {
    // The stand-in names the session only once the interrupt has been sent to `wb` alone. With no controlling
    // terminal, `wb` sends it on when the session is found: the session ends by it, not killed.
    let how = How {
        session_is: "int-alone",
        sandbox: "run-slow-info",
        to_wb: Some(SIGINT),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let found = signalled_how(how);
    assert_eq!(
        found.got, "got\n",
        "the session was not sent the interrupt, or was killed"
    );
    assert_eq!(
        found.signal, "2\n",
        "the session did not end by the interrupt (status {})",
        found.status
    );
}

#[test]
fn test_WB_BUILD_111_a_quit_that_comes_before_the_session_is_found_is_sent_on_when_it_is() {
    let how = How {
        session_is: "quit-alone",
        sandbox: "run-slow-info",
        to_wb: Some(SIGQUIT),
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let found = signalled_how(how);
    assert_eq!(found.got, "got\n", "the session was not sent the quit, or was killed");
    assert_eq!(
        found.signal, "3\n",
        "the session did not end by the quit (status {})",
        found.status
    );
}

#[test]
fn test_WB_VIEW_60_the_session_in_a_view_starts_with_the_interrupt_and_the_quit_as_wb_found_them() {
    let how = How {
        session_is: "says-ignored",
        sandbox: "real",
        to_wb: None,
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let Some(found) = in_bubblewrap("test_WB_VIEW_60", how) else {
        return;
    };
    assert!(
        !ignores(&found.ignored, 2) && !ignores(&found.ignored, 3),
        "{}",
        found.ignored
    );
    // As by a shell that runs `wb` in the background with no job control: the interrupt stays ignored, the quit
    // does not.
    let how = How {
        session_is: "says-ignored",
        sandbox: "real",
        to_wb: None,
        to_group: false,
        to_session: None,
        hangup_ignored: false,
    };
    let found = signalled_ignoring(how, &[SIGINT]);
    assert!(
        ignores(&found.ignored, 2) && !ignores(&found.ignored, 3),
        "{}",
        found.ignored
    );
}

/// A terminal that is gone: every write fails once the session has started.
struct Gone {
    calls: PathBuf,
}

impl std::io::Write for Gone {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if read_if(&self.calls).lines().any(|call| call == "start") {
            return Err(std::io::Error::from_raw_os_error(5));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn test_WB_BUILD_56_a_write_that_fails_after_the_session_changes_neither_the_status_nor_the_lines() {
    let bench = bench();
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n");
    let sandbox = stand_in_bwrap(&bench);
    let organisation = bench.organisation();
    let machine = watchbill::Machine {
        organisation: &organisation,
        terminal: true,
        state: Some(&bench.state.path),
        sandbox: &sandbox,
        home: Some(&bench.home.path),
    };
    let args: Vec<std::ffi::OsString> = ["start", "coder", "54"].iter().map(std::ffi::OsString::from).collect();
    let mut out = Gone {
        calls: bench.at("calls"),
    };
    let mut err = Gone {
        calls: bench.at("calls"),
    };
    let status = watchbill::start_on(&args, &bench.repo.path, &machine, &mut out, &mut err);
    assert_eq!(status, 0);
    let folder = bench.lines();
    assert!(read(&folder.join("back"))
        .lines()
        .any(|line| line.starts_with("taken: ")));
    assert!(read(&folder.join("outcome")).starts_with("outcome: ended\nstatus: 0\n"));
}

// ---- #222: a view kept with work not taken back is seen ----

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

const RAN: &str = "outcome: ended\nstatus: 0\nseconds: 5\n";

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

/// The start of the build of 54, as a person runs it.
fn start_54(bench: &Bench, more: &[&str]) -> Output {
    let mut args = vec!["start", "coder", "54"];
    args.extend_from_slice(more);
    bench.start(&args)
}

/// The text of the `outcome` of the newest folder of the lines of a start.
fn newest_outcome(bench: &Bench) -> String {
    let found = bench.below("sessions");
    read(&found.last().unwrap().join("outcome"))
}

/// A process ID that is gone: a child that ended and was waited for.
fn gone_pid() -> u32 {
    let mut child = Command::new("true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn test_WB_BUILD_66_a_start_is_refused_naming_the_view_the_role_the_round_and_the_commit_not_taken() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["The tests of 54"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let run = start_54(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains(&folder.display().to_string()), "{}", err);
    assert!(err.contains("tester round 2"), "{}", err);
    assert!(err.contains("The tests of 54"), "{}", err);
    assert!(!bench.any_posted(), "{}", bench.left("calls"));
    assert!(!bench.started());
    // The refusal is before any view: only the kept one is there.
    assert_eq!(bench.below("views"), vec![folder]);
}

#[test]
fn test_WB_BUILD_66_a_view_kept_by_a_refused_commit_is_named_by_the_next_start() {
    if !sandbox("test_WB_BUILD_66") {
        return;
    }
    let bench = bench();
    bench.session("echo 'int brake(int);' > src/brake.h && git commit -q -a -m 'Change a read'\n");
    assert_eq!(code(&bench.start(&["start", "coder", "54"])), Some(1));
    let run = start_54(&bench, &[]);
    assert_eq!(code(&run), Some(1));
    let err = text_of(&run.stderr);
    assert!(
        err.contains("is kept") && err.contains("coder round 1") && err.contains("Change a read"),
        "{}",
        err
    );
}

#[test]
fn test_WB_BUILD_67_a_start_is_refused_naming_the_paths_left_uncommitted_in_a_kept_view() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &[],
            uncommitted: &["tests/new_test.c"],
            outcome: RAN,
        },
    );
    let run = start_54(&bench, &[]);
    assert_eq!(code(&run), Some(1));
    let err = text_of(&run.stderr);
    assert!(err.contains("uncommitted: tests/new_test.c"), "{}", err);
}

#[test]
fn test_WB_BUILD_82_the_refusal_names_the_folder_to_remove_and_the_flag_that_ignores_it() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let err = text_of(&start_54(&bench, &[]).stderr);
    assert!(err.contains("--take-back"), "{}", err);
    assert!(err.contains(&format!("remove {}", folder.display())), "{}", err);
    assert!(err.contains("--ignore-kept"), "{}", err);
}

#[test]
fn test_WB_BUILD_69_ignore_kept_lets_the_start_go_on_and_the_stamp_says_so() {
    if !sandbox("test_WB_BUILD_69") {
        return;
    }
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let run = start_54(&bench, &["--ignore-kept"]);
    ok(&run);
    assert!(bench.started());
    let posted = bench.posted();
    assert!(posted.lines().any(|line| line == "kept: ignored 1"), "{}", posted);
    let stamp = read(&bench.below("sessions").last().unwrap().join("stamp"));
    assert!(stamp.lines().any(|line| line == "kept: ignored 1"), "{}", stamp);
}

#[test]
fn test_WB_BUILD_70_the_line_comes_after_local_and_a_start_with_none_kept_has_no_such_line() {
    if !sandbox("test_WB_BUILD_70") {
        return;
    }
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &["x.c"],
            outcome: RAN,
        },
    );
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    ok(&start_54(&bench, &["--ignore-kept", "--ignore-local"]));
    let lines: Vec<String> = bench.posted().lines().map(str::to_string).collect();
    let local = lines
        .iter()
        .position(|line| line == "local: ignored 1")
        .unwrap_or_else(|| panic!("{:?}", lines));
    assert_eq!(lines[local + 1], "kept: ignored 1", "{:?}", lines);

    let bench = self::bench();
    ok(&start_54(&bench, &["--ignore-kept"]));
    assert!(!bench.posted().contains("kept:"), "{}", bench.posted());
}

#[test]
fn test_WB_BUILD_71_a_view_kept_with_nothing_in_it_is_not_named_and_does_not_stop_a_start() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let run = start_54(&bench, &[]);
    assert!(!text_of(&run.stderr).contains("is kept"), "{}", text_of(&run.stderr));
    assert!(
        !newest_outcome(&bench).contains("check: kept"),
        "{}",
        newest_outcome(&bench)
    );
}

#[test]
fn test_WB_BUILD_72_a_view_kept_for_another_issue_does_not_stop_a_start() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-55",
            role: "tester",
            round: 1,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let run = start_54(&bench, &[]);
    assert!(!text_of(&run.stderr).contains("is kept"), "{}", text_of(&run.stderr));
    assert!(!newest_outcome(&bench).contains("check: kept"));
}

#[test]
fn test_WB_BUILD_73_a_view_kept_by_any_role_stops_a_start() {
    for role in ["tester", "coder", "reviewer", "fixer"] {
        let bench = bench();
        let name = format!("2026-11-22T100000Z-{}-54", role);
        keep(
            &bench,
            &Keep {
                session: &name,
                role,
                round: 3,
                commits: &["Work"],
                uncommitted: &[],
                outcome: RAN,
            },
        );
        let run = start_54(&bench, &[]);
        assert_eq!(code(&run), Some(1), "{}: {}", role, text_of(&run.stderr));
        assert!(
            text_of(&run.stderr).contains(&format!("{} round 3", role)),
            "{}",
            text_of(&run.stderr)
        );
    }
}

#[test]
fn test_WB_BUILD_74_a_start_refused_for_a_kept_view_leaves_a_refused_outcome_of_the_check_kept() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    assert_eq!(code(&start_54(&bench, &[])), Some(1));
    let found = bench.below("sessions");
    let outcome = read(
        &found
            .iter()
            .find(|folder| !folder.ends_with("2026-11-22T100000Z-tester-54"))
            .unwrap()
            .join("outcome"),
    );
    assert!(
        outcome.starts_with("outcome: refused\ncheck: kept\nstatus: 1\n"),
        "{}",
        outcome
    );
    assert!(!bench.started());
}

#[test]
fn test_WB_BUILD_75_ignore_kept_passes_the_kept_views_alone() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 2; }\n");
    let run = start_54(&bench, &["--ignore-kept", "--ignore-local"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("cannot be overridden") || newest_outcome(&bench).contains("check: local"),
        "{}",
        text_of(&run.stderr)
    );
    assert!(!bench.any_posted());
}

#[test]
fn test_WB_MON_10_outcome_says_running_with_the_process_id_while_the_session_runs_and_ended_after() {
    let bench = bench();
    // On the branch of issue 99, which the commits come back onto (#296).
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    bench.session("cat {state}/watchbill/sessions/*/outcome > {log}/during\n");
    // The state folder is not in a sandbox: the stand-in makes none (#202).
    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "99"]);
    ok(&run);
    let during = bench.left("during");
    let mut lines = during.lines();
    assert_eq!(lines.next(), Some("outcome: running"), "{}", during);
    assert_eq!(
        lines
            .next()
            .map(|line| line.starts_with("pid: ") && line[5..].parse::<u32>().is_ok()),
        Some(true),
        "{}",
        during
    );
    assert!(
        lines.next().is_some_and(|line| line.starts_with("started: ")),
        "{}",
        during
    );
    // WB-MON-11: replaced when the start ends.
    let after = read(&bench.lines().join("outcome"));
    assert!(after.starts_with("outcome: ended\nstatus: 0\nseconds: "), "{}", after);
    assert!(!after.contains("pid:") && !after.contains("running"), "{}", after);
    assert!(!bench.lines().join("outcome.new").exists());
}

#[test]
fn test_WB_VIEW_132_outcome_says_running_before_folder_is_written_and_before_the_stamp_is_posted() {
    let bench = bench();
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    // The stand-in that posts the stamp looks at the folder of the lines when the post begins.
    let (l, st) = (
        bench.log.path.to_str().unwrap().to_string(),
        bench.state.path.to_str().unwrap().to_string(),
    );
    script(
        &bench.at("post.sh"),
        &format!("cat > {l}/posted-$1-$2\nfor d in {st}/watchbill/sessions/*; do ls $d > {l}/at-post; cat $d/outcome > {l}/outcome-at-post; done\nexit 0\n"),
    );
    bench.session("exit 0\n");
    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "99"]);
    ok(&run);
    let at_post = bench.left("at-post");
    let names: Vec<&str> = at_post.lines().collect();
    assert!(names.contains(&"outcome") && names.contains(&"folder"), "{}", at_post);
    let outcome = bench.left("outcome-at-post");
    let mut lines = outcome.lines();
    assert_eq!(lines.next(), Some("outcome: running"), "{}", outcome);
    assert!(
        lines.next().is_some_and(|line| line.starts_with("pid: ")),
        "{}",
        outcome
    );
}

#[test]
fn test_WB_MON_12_the_folder_of_a_session_in_a_view_holds_folder_before_the_session_starts() {
    if !sandbox("test_WB_MON_12") {
        return;
    }
    let bench = bench();
    bench.session("echo 'int brake(int);' > src/brake.h && git commit -q -a -m 'Change a read'\n");
    assert_eq!(code(&bench.start(&["start", "coder", "54"])), Some(1));
    let file = read(&bench.lines().join("folder"));
    let views = bench.below("views");
    assert_eq!(views.len(), 1);
    let mut lines = file.lines();
    assert_eq!(
        lines.next(),
        Some(format!("folder: {}", views[0].display()).as_str()),
        "{}",
        file
    );
    assert!(
        lines
            .next()
            .is_some_and(|line| line.starts_with("base: ") && line.len() >= 46),
        "{}",
        file
    );
    assert_eq!(
        lines.next(),
        Some(format!("head: {}", bench.head()).as_str()),
        "{}",
        file
    );
    assert_eq!(lines.next(), Some("branch: refs/heads/plan-54"), "{}", file);
    assert_eq!(lines.next(), Some("issue: 54"), "{}", file);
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

#[test]
fn test_WB_STATUS_60_a_session_whose_outcome_says_running_and_whose_wb_is_gone_is_cut_off() {
    let bench = bench();
    let session = bench
        .state
        .path
        .join("watchbill")
        .join("sessions")
        .join("2026-11-22T100000Z-tester-54");
    fs::create_dir_all(&session).unwrap();
    fs::write(session.join("stamp"), "[stamp] tester round 2\n").unwrap();
    fs::write(
        session.join("outcome"),
        format!("outcome: running\npid: {}\n", gone_pid()),
    )
    .unwrap();
    let out = text_of(&wb_state(&bench, &["status", "54"]).stdout);
    assert!(
        out.lines()
            .any(|line| line == format!("cut off: tester round 2, {}", session.display())),
        "{}",
        out
    );
    // A process that is alive and is not `wb` is no `wb`: process IDs are reused.
    let mut other = Command::new("sleep").arg("30").spawn().unwrap();
    fs::write(
        session.join("outcome"),
        format!("outcome: running\npid: {}\n", other.id()),
    )
    .unwrap();
    let out = text_of(&wb_state(&bench, &["status", "54"]).stdout);
    other.kill().unwrap();
    other.wait().unwrap();
    assert!(out.contains("cut off: tester round 2"), "{}", out);
    // A start that ended is not cut off.
    fs::write(session.join("outcome"), RAN).unwrap();
    assert!(!text_of(&wb_state(&bench, &["status", "54"]).stdout).contains("cut off"));
}

#[test]
fn test_WB_STATUS_61_a_session_is_not_cut_off_while_its_wb_is_alive() {
    let bench = bench();
    let session = bench
        .state
        .path
        .join("watchbill")
        .join("sessions")
        .join("2026-11-22T100000Z-tester-54");
    fs::create_dir_all(&session).unwrap();
    fs::write(session.join("stamp"), "[stamp] tester round 2\n").unwrap();
    // A `wb` that waits for what a person types.
    let lonely = repository(None);
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("init")
        .current_dir(&lonely.path)
        .env_clear()
        .envs(env())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let is_wb = || {
        fs::read_link(format!("/proc/{}/exe", pid))
            .ok()
            .and_then(|exe| exe.file_name().map(|name| name == "wb"))
            .unwrap_or(false)
    };
    for _ in 0..500 {
        if is_wb() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(is_wb());
    fs::write(session.join("outcome"), format!("outcome: running\npid: {}\n", pid)).unwrap();
    let out = text_of(&wb_state(&bench, &["status", "54"]).stdout);
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(!out.contains("cut off"), "{}", out);
}

#[test]
fn test_WB_STATUS_62_status_reads_a_kept_view_through_a_repository_of_its_own_and_writes_nothing() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &["a.c"],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    // The view's own settings and hooks must never run.
    let marker = bench.log.path.join("ran");
    let hook = bench.log.path.join("hook.sh");
    script(&hook, &format!("echo ran >> {}\nexit 0\n", marker.display()));
    let config = folder.join(".git/config");
    let mut text = read(&config);
    text.push_str(&format!(
        "[core]\n\tfsmonitor = {h}\n\thooksPath = {l}\n\tpager = {h}\n[diff]\n\texternal = {h}\n[include]\n\tpath = {h}\n",
        h = hook.display(),
        l = bench.log.path.display()
    ));
    fs::write(&config, text).unwrap();
    fs::write(folder.join(".gitattributes"), "* filter=hostile diff=hostile\n").unwrap();
    let listing = |root: &Path| -> Vec<String> {
        use std::os::unix::fs::MetadataExt;
        let mut found = Vec::new();
        let mut open = vec![root.to_path_buf()];
        while let Some(at) = open.pop() {
            for entry in fs::read_dir(&at).unwrap() {
                let path = entry.unwrap().path();
                let meta = fs::symlink_metadata(&path).unwrap();
                found.push(format!("{} {} {}", path.display(), meta.len(), meta.mtime_nsec()));
                if meta.is_dir() {
                    open.push(path);
                }
            }
        }
        found.sort();
        found
    };
    let before = (listing(&folder), listing(&bench.state.path));
    // #657: `wb clean -n` reads the view, as `wb status` did.
    let run = wb_state(&bench, &["clean", "-n"]);
    let out = text_of(&run.stdout);
    assert!(
        out.contains(&format!(
            "{}: 1 commit not taken, 2 paths uncommitted",
            folder.display()
        )),
        "{}",
        out
    );
    assert!(!marker.exists(), "a hook or setting of the view ran");
    assert_eq!(before, (listing(&folder), listing(&bench.state.path)));
}

#[test]
fn test_WB_STATUS_63_the_work_of_a_view_with_no_back_is_found_from_its_objects() {
    let bench = bench();
    let (_, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &["One", "Two"],
            uncommitted: &[],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    // #657: `wb clean -n` names what the view holds; `wb status` says the session cut off, as it did.
    let out = text_of(&wb_state(&bench, &["clean", "-n"]).stdout);
    assert!(out.contains(": 2 commits not taken"), "{}", out);
    let out = text_of(&wb_state(&bench, &["status", "54"]).stdout);
    assert!(out.contains("cut off: tester round 1,"), "{}", out);
    // The start names each commit of it.
    let err = text_of(&start_54(&bench, &[]).stderr);
    assert!(err.contains("One") && err.contains("Two"), "{}", err);
    assert!(session.exists());
}

// ---- #222, the review of #264: a kept view cannot hang wb, a live session is not kept ----

/// Runs a command and waits for it at most `seconds`; the child is killed by its PID when the time is up, and the
/// result is none then.
fn bounded(mut command: Command, seconds: u64) -> Option<(Output, std::time::Duration)> {
    use std::io::Read;
    let began = std::time::Instant::now();
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let reading = std::thread::spawn(move || {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let _ = out.read_to_end(&mut a);
        let _ = err.read_to_end(&mut b);
        (a, b)
    });
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let (stdout, stderr) = reading.join().unwrap();
            return Some((Output { status, stdout, stderr }, began.elapsed()));
        }
        if began.elapsed() > std::time::Duration::from_secs(seconds) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// `wb` as `wb_state` runs it, with a bound.
fn wb_state_bounded(bench: &Bench, args: &[&str], seconds: u64) -> Option<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .args(args)
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path);
    bounded(command, seconds).map(|(run, _)| run)
}

/// `wb start coder 54 …` in a thread of its own, as `Bench::start` runs it, with a bound.
fn start_bounded(bench: &Bench, more: &[&str], seconds: u64) -> Option<Output> {
    use std::os::unix::process::ExitStatusExt;
    let repo = bench.repo.path.clone();
    let organisation = bench.organisation();
    let (state, home) = (bench.state.path.clone(), bench.home.path.clone());
    let mut args: Vec<std::ffi::OsString> = ["start", "coder", "54"].iter().map(std::ffi::OsString::from).collect();
    args.extend(more.iter().map(std::ffi::OsString::from));
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let machine = watchbill::Machine {
            organisation: &organisation,
            terminal: true,
            state: Some(&state),
            sandbox: Path::new(watchbill::view::BWRAP),
            home: Some(&home),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::start_on(&args, &repo, &machine, &mut out, &mut err);
        let _ = sender.send(Output {
            status: std::process::ExitStatus::from_raw(status << 8),
            stdout: out,
            stderr: err,
        });
    });
    receiver.recv_timeout(std::time::Duration::from_secs(seconds)).ok()
}

/// Puts a FIFO in place of the loose object of the view's newest commit: git blocks for ever opening it.
fn fifo_for_head(view: &Path) {
    let head = {
        let run = Command::new("git")
            .arg("-C")
            .arg(view)
            .args(["rev-parse", "HEAD"])
            .env_clear()
            .envs(env())
            .output()
            .unwrap();
        text(&run.stdout).trim().to_string()
    };
    let object = view.join(".git/objects").join(&head[..2]).join(&head[2..]);
    fs::remove_file(&object).unwrap();
    assert!(Command::new("mkfifo").arg(&object).status().unwrap().success());
}

#[test]
fn test_WB_STATUS_64_a_fifo_for_an_object_of_a_kept_view_does_not_hang_status_or_a_start() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    fifo_for_head(&folder);
    // #657: `wb clean -n` names the view as not read, as `wb status` did.
    let run = wb_state_bounded(&bench, &["clean", "-n"], 10).expect("wb clean -n did not end in 10 seconds");
    let out = text_of(&run.stdout);
    assert!(
        out.lines()
            .any(|line| line.starts_with(&format!("Keeping {}: not read: ", folder.display()))),
        "{}",
        out
    );
    let run = wb_state_bounded(&bench, &["status", "54"], 10).expect("wb status did not end in 10 seconds");
    assert!(!text_of(&run.stdout).contains("kept:"), "{}", text_of(&run.stdout));
    // A start is refused, with the view named as not read, in time.
    let run = start_bounded(&bench, &[], 10).expect("wb start did not end in 10 seconds");
    assert_eq!(code(&run), Some(1));
    assert!(text_of(&run.stderr).contains("not read"), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_BUILD_76_ignore_kept_counts_the_views_and_runs_no_git_on_them() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    fifo_for_head(&folder);
    // The terminal check ends the start after the stamp is made, and the stamp is kept in the lines.
    let run = start_bounded(&bench, &["--ignore-kept"], 10).expect("wb start --ignore-kept did not end in 10 seconds");
    let _ = run;
    let found = bench.below("sessions");
    let newest = found
        .iter()
        .find(|one| !one.ends_with("2026-11-22T100000Z-tester-54"))
        .unwrap();
    assert!(
        read(&newest.join("stamp"))
            .lines()
            .any(|line| line == "kept: ignored 1"),
        "{}",
        read(&newest.join("stamp"))
    );
}

#[test]
fn test_WB_BUILD_77_a_session_that_runs_with_a_live_wb_is_not_kept_for_a_start() {
    let bench = bench();
    let (folder, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: "outcome: running\n",
        },
    );
    let lonely = repository(None);
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("init")
        .current_dir(&lonely.path)
        .env_clear()
        .envs(env())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let is_wb = || {
        fs::read_link(format!("/proc/{}/exe", pid))
            .ok()
            .and_then(|exe| exe.file_name().map(|name| name == "wb"))
            .unwrap_or(false)
    };
    for _ in 0..500 {
        if is_wb() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(is_wb());
    fs::write(session.join("outcome"), format!("outcome: running\npid: {}\n", pid)).unwrap();
    // Its view is never read: a FIFO where git would read would hang.
    fifo_for_head(&folder);
    let run = start_bounded(&bench, &[], 10);
    let status = wb_state_bounded(&bench, &["status", "54"], 10);
    child.kill().unwrap();
    child.wait().unwrap();
    let run = run.expect("the start did not end in 10 seconds");
    assert!(!text_of(&run.stderr).contains("is kept"), "{}", text_of(&run.stderr));
    let out = text_of(&status.expect("status did not end").stdout);
    assert!(!out.contains("kept:") && !out.contains("cut off"), "{}", out);
}

#[test]
fn test_WB_STATUS_65_a_session_that_runs_with_a_live_wb_is_skipped_by_status() {
    let bench = bench();
    let (_, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: "outcome: running\n",
        },
    );
    let lonely = repository(None);
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("init")
        .current_dir(&lonely.path)
        .env_clear()
        .envs(env())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let is_wb = || {
        fs::read_link(format!("/proc/{}/exe", pid))
            .ok()
            .and_then(|exe| exe.file_name().map(|name| name == "wb"))
            .unwrap_or(false)
    };
    for _ in 0..500 {
        if is_wb() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(is_wb());
    fs::write(session.join("outcome"), format!("outcome: running\npid: {}\n", pid)).unwrap();
    let out = text_of(&wb_state(&bench, &["status", "54"]).stdout);
    let err = text_of(&wb_state(&bench, &["status"]).stderr);
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(!out.contains("kept:") && !out.contains("cut off"), "{}", out);
    // #657: the one line of WB-STATUS-356 does not count it.
    assert!(!err.contains("left behind"), "{}", err);
}

#[test]
fn test_WB_STATUS_66_a_commit_message_of_many_mebibytes_is_not_read_whole_or_printed() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let message = bench.log.path.join("message");
    fs::write(&message, format!("{}\n", "x".repeat(5 * 1024 * 1024))).unwrap();
    put(&folder, "huge.c", "int huge;\n");
    git(&folder, &["add", "--", "huge.c"]);
    git(
        &folder,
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
            "-F",
            message.to_str().unwrap(),
        ],
    );
    let run = start_bounded(&bench, &[], 10).expect("the start did not end");
    assert_eq!(code(&run), Some(1));
    assert!(run.stderr.len() < 64 * 1024, "{} bytes", run.stderr.len());
    // #657: `wb clean -n` reads the view, as `wb status` did.
    let out = wb_state_bounded(&bench, &["clean", "-n"], 10)
        .expect("wb clean -n did not end")
        .stdout;
    assert!(
        out.len() < 64 * 1024 && text_of(&out).contains("1 commit not taken"),
        "{} bytes",
        out.len()
    );
}

#[test]
fn test_WB_STATUS_67_a_filter_driver_of_the_global_config_is_not_run_on_the_files_of_a_view() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    let marker = bench.log.path.join("filtered");
    let driver = bench.log.path.join("driver.sh");
    script(&driver, &format!("echo ran >> {}\ncat\n", marker.display()));
    let global = bench.home.path.join(".gitconfig");
    fs::write(
        &global,
        format!(
            "[filter \"hostile\"]\n\tclean = {d}\n\tsmudge = {d}\n[diff \"hostile\"]\n\ttextconv = {d}\n",
            d = driver.display()
        ),
    )
    .unwrap();
    fs::write(folder.join(".gitattributes"), "* filter=hostile diff=hostile\n").unwrap();
    // A file of the view that is in its commit and changed, so that git must look at its content.
    fs::write(folder.join("src/brake.c"), "int changed;\n").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .args(["clean", "-n"])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path)
        .env("HOME", &bench.home.path);
    // #657: `wb clean -n` reads the view, as `wb status` did.
    let (run, _) = bounded(command, 10).expect("wb clean -n did not end");
    assert!(
        text_of(&run.stdout).contains(&folder.display().to_string()),
        "{}",
        text_of(&run.stdout)
    );
    assert!(
        !marker.exists(),
        "a filter driver of the global config ran on a file of the view"
    );
}

#[test]
fn test_WB_MON_13_a_file_of_the_lines_that_is_not_a_plain_file_is_not_read_and_not_waited_for() {
    let bench = bench();
    let (_, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    for name in ["back", "stamp"] {
        let _ = fs::remove_file(session.join(name));
        assert!(Command::new("mkfifo")
            .arg(session.join(name))
            .status()
            .unwrap()
            .success());
    }
    assert!(
        wb_state_bounded(&bench, &["status", "54"], 10).is_some(),
        "status did not end"
    );
    fs::remove_file(session.join("outcome")).unwrap();
    assert!(Command::new("mkfifo")
        .arg(session.join("outcome"))
        .status()
        .unwrap()
        .success());
    assert!(
        wb_state_bounded(&bench, &["status", "54"], 10).is_some(),
        "status did not end"
    );
}

#[test]
fn test_WB_STATUS_68_status_leaves_nothing_in_the_temporary_folder() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &["a.c"],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    let temporary = folder_named("tmp");
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .args(["clean", "-n"])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path)
        .env("TMPDIR", &temporary.path);
    // #657: `wb clean -n` reads the view, as `wb status` did.
    let (run, _) = bounded(command, 10).expect("wb clean -n did not end");
    assert!(
        text_of(&run.stdout).contains(": 1 commit not taken, 1 path uncommitted"),
        "{}",
        text_of(&run.stdout)
    );
    assert_eq!(fs::read_dir(&temporary.path).unwrap().count(), 0);
}

// ---- #223: a kept view is taken back with `wb start <role> <issue> --take-back` ----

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

/// A kept view of the tester for 54, with no commit yet.
fn kept_tester(bench: &Bench) -> (PathBuf, PathBuf) {
    keep(
        bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    )
}

/// `wb start tester 54 --take-back` with more words.
fn take_back(bench: &Bench, more: &[&str]) -> Output {
    let mut args = vec!["start", "tester", "54", "--take-back"];
    args.extend_from_slice(more);
    bench.start(&args)
}

/// The same in a thread of its own, with a bound.
fn take_back_bounded(bench: &Bench, seconds: u64) -> Option<Output> {
    use std::os::unix::process::ExitStatusExt;
    let repo = bench.repo.path.clone();
    let organisation = bench.organisation();
    let (state, home) = (bench.state.path.clone(), bench.home.path.clone());
    let args: Vec<std::ffi::OsString> = ["start", "tester", "54", "--take-back"]
        .iter()
        .map(std::ffi::OsString::from)
        .collect();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let machine = watchbill::Machine {
            organisation: &organisation,
            terminal: true,
            state: Some(&state),
            sandbox: Path::new(watchbill::view::BWRAP),
            home: Some(&home),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::start_on(&args, &repo, &machine, &mut out, &mut err);
        let _ = sender.send(Output {
            status: std::process::ExitStatus::from_raw(status << 8),
            stdout: out,
            stderr: err,
        });
    });
    receiver.recv_timeout(std::time::Duration::from_secs(seconds)).ok()
}

fn subjects(bench: &Bench, count: usize) -> Vec<String> {
    bench
        .git_text(&["log", &format!("-{}", count), "--format=%s"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// The plan's file on the plan's ref of `plan` (#404), or none where the ref holds none.
fn file_of_ref(bench: &Bench, plan: &str) -> Option<String> {
    let run = git_with(
        &bench.repo.path,
        &["show", &format!("refs/watchbill/plans/{}:file.yml", plan)],
        &[],
        b"",
    );
    run.status.success().then(|| text(&run.stdout))
}

/// The commits `[file] <plan>` on the plan's ref (#404), newest first.
fn file_commits(bench: &Bench, plan: &str) -> Vec<String> {
    git_text(
        &bench.repo.path,
        &[
            "log",
            "--format=%H",
            "--grep=^\\[file\\] ",
            &format!("refs/watchbill/plans/{}", plan),
        ],
    )
    .unwrap_or_default()
    .lines()
    .map(str::to_string)
    .collect()
}

/// The plan's ref of `plan` in the bare repository the bench pushes to, or none.
fn pushed_ref(bench: &Bench, plan: &str) -> Option<String> {
    let bare = bench.repo.path.parent().unwrap().join("origin.git");
    git_text(
        &bare,
        &["rev-parse", "--verify", "-q", &format!("refs/watchbill/plans/{}", plan)],
    )
}

/// What the planner's commit of its file left (#404): the branch where it was, and one commit `[file] <plan>` on the
/// plan's ref that changes `file.yml` alone and holds `text`, pushed with the stamp.
fn planner_file_on_ref(bench: &Bench, plan: &str, branch_before: &str, text: &str) {
    assert_eq!(bench.head(), branch_before, "the planner's commit landed on the branch");
    assert_eq!(file_of_ref(bench, plan).as_deref(), Some(text));
    let commits = file_commits(bench, plan);
    assert!(!commits.is_empty(), "no [file] commit on refs/watchbill/plans/{}", plan);
    assert_eq!(
        bench.git_text(&[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "-r",
            "--root",
            &commits[0]
        ]),
        "file.yml\n"
    );
    let pushed = pushed_ref(bench, plan).unwrap_or_default();
    let merged = git_text(
        &bench.repo.path,
        &["merge-base", "--is-ancestor", &commits[0], pushed.trim()],
    );
    assert!(merged.is_some(), "the [file] commit of {} is not pushed", plan);
}

#[test]
fn test_WB_BUILD_78_take_back_puts_the_commit_of_a_kept_view_on_the_branch_and_starts_and_posts_nothing() {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(
        &folder,
        "src/brake.c",
        "int brake(void) { return 2; }\n",
        "The tests of 54",
    );
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec!["The tests of 54"]);
    assert_eq!(
        bench.git_text(&["show", "HEAD:src/brake.c"]),
        "int brake(void) { return 2; }\n"
    );
    assert!(
        read(&session.join("back"))
            .lines()
            .any(|line| line.starts_with("taken: ")),
        "{}",
        read(&session.join("back"))
    );
    assert!(read(&session.join("back")).lines().last() == Some("view: removed"));
    assert!(!folder.exists());
    assert!(!bench.any_posted() && !bench.started(), "{}", bench.left("calls"));
    // The lines of no new start are written.
    assert_eq!(bench.below("sessions").len(), 1);
}

#[test]
fn test_WB_CMD_335_take_back_q_leaves_out_how_to_see_the_commit_and_keeps_what_is_not_pushed() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(
        &folder,
        "src/brake.c",
        "int brake(void) { return 8; }\n",
        "The tests of 54",
    );
    let run = take_back(&bench, &["-q"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    assert!(
        err.contains("will take back") && err.contains("The tests of 54"),
        "{}",
        err
    );
    assert!(!err.contains("git show --stat"), "{}", err);
    // What is not pushed, and the command to push it, are said together, and stay.
    assert!(
        err.contains("nothing is pushed") && err.contains("to push the branch, run"),
        "{}",
        err
    );
    assert_eq!(subjects(&bench, 1), vec!["The tests of 54"]);
}

#[test]
fn test_WB_BUILD_79_take_back_with_no_kept_view_of_the_role_and_issue_ends_with_1_saying_so() {
    let bench = bench();
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("no kept view of the tester for plan 54"),
        "{}",
        text_of(&run.stderr)
    );
    // A view of another role is not it.
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-54",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/brake.c", "int brake(void) { return 3; }\n", "Build");
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(folder.exists());
}

#[test]
fn test_WB_BUILD_79_take_back_takes_the_newest_view_of_the_role_and_issue() {
    let bench = bench();
    let (old, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T090000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&old, "src/brake.c", "int brake(void) { return 4; }\n", "Old");
    let (new, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&new, "src/brake.c", "int brake(void) { return 5; }\n", "New");
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec!["New"]);
    assert!(old.exists() && !new.exists());
}

#[test]
fn test_WB_BUILD_80_take_back_with_other_options_of_start_or_with_no_issue_ends_with_2() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 6; }\n", "Kept");
    for more in [
        &["--prompt"][..],
        &["--stamp"],
        &["--parts"],
        &["--runner", "x"],
        &["--ignore-local"],
        &["--ignore-kept"],
        &["--round", "2"],
    ] {
        let run = take_back(&bench, more);
        assert_eq!(code(&run), Some(2), "{:?}: {}", more, text_of(&run.stderr));
        assert!(
            text_of(&run.stderr).contains("used with the role and the plan alone"),
            "{:?}: {}",
            more,
            text_of(&run.stderr)
        );
    }
    let run = take_back(&bench, &["--take-back"]);
    assert_eq!(code(&run), Some(2), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("'--take-back' is given twice"),
        "{}",
        text_of(&run.stderr)
    );
    let run = bench.start(&["start", "reviewer", "--change", "5", "--take-back"]);
    assert_eq!(code(&run), Some(2), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("used with the role and the plan alone"),
        "{}",
        text_of(&run.stderr)
    );
    let run = bench.start(&["start", "tester", "--take-back"]);
    assert_eq!(code(&run), Some(2), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("the tester is handed out for a plan"),
        "{}",
        text_of(&run.stderr)
    );
    assert!(folder.exists());
    assert_eq!(subjects(&bench, 1), vec![BENCH_TIP]);
}

#[test]
fn test_WB_BUILD_81_take_back_says_first_the_view_the_role_the_round_and_each_commit_with_its_subject() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 3,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(
        &folder,
        "src/brake.c",
        "int brake(void) { return 7; }\n",
        "First of two",
    );
    commit_in(
        &folder,
        "tests/test_brake.c",
        "int main(void) { return 1; }\n",
        "Second of two",
    );
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let will = err.find(&folder.display().to_string()).expect(&err);
    assert!(err[will..].contains("tester round 3"), "{}", err);
    let (one, two) = (err.find("First of two").unwrap(), err.find("Second of two").unwrap());
    let taken = err.find("taken onto").expect(&err);
    assert!(will < one && one < two && two < taken, "{}", err);
    assert_eq!(subjects(&bench, 2), vec!["Second of two", "First of two"]);
}

#[test]
fn test_WB_BUILD_82_the_refusal_of_a_kept_view_names_how_to_take_it_back() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let err = text_of(&start_54(&bench, &[]).stderr);
    assert!(err.contains("wb start tester 54 --take-back"), "{}", err);
    assert!(!err.contains("not built yet"), "{}", err);
}

#[test]
fn test_WB_VIEW_47_a_commit_that_touches_watchbill_is_refused_and_nothing_of_it_or_after_it_is_taken_and_the_view_is_kept(
) {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 8; }\n", "Good");
    commit_in(&folder, ".watchbill/rules.yml", "evil: true\n", "Evil");
    commit_in(&folder, "tests/test_brake.c", "int main(void) { return 2; }\n", "After");
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains(".watchbill"), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec!["Good"]);
    assert!(bench
        .git_text(&["log", "--format=%s"])
        .lines()
        .all(|subject| subject != "Evil" && subject != "After"));
    assert!(folder.exists());
    let back = read(&session.join("back"));
    assert!(
        back.lines().any(|line| line.starts_with("refused: "))
            && back.lines().any(|line| line.starts_with("not taken: ")),
        "{}",
        back
    );
    assert!(back.lines().last().unwrap().starts_with("view: kept "), "{}", back);
}

#[test]
fn test_WB_VIEW_47_a_commit_that_touches_a_build_file_or_another_path_is_refused() {
    for (path, text) in [("build/Makefile", "evil:\n"), ("src/other.c", "int other;\n")] {
        let bench = bench();
        let (folder, _) = kept_tester(&bench);
        commit_in(&folder, path, text, "Odd");
        let run = take_back(&bench, &[]);
        assert_eq!(code(&run), Some(1), "{}: {}", path, text_of(&run.stderr));
        assert_eq!(subjects(&bench, 1), vec![BENCH_TIP], "{}", path);
        assert!(folder.exists());
    }
}

#[test]
fn test_WB_VIEW_48_a_branch_moved_on_with_a_commit_to_the_same_path_ends_with_1_naming_it_and_takes_nothing() {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 9; }\n", "Tests");
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 10; }\n");
    git(&bench.repo.path, &["commit", "-q", "-a", "-m", "Moved on"]);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("src/brake.c") && err.contains("moved on"), "{}", err);
    assert_eq!(subjects(&bench, 1), vec!["Moved on"]);
    assert!(folder.exists());
    assert!(read(&session.join("back"))
        .lines()
        .any(|line| line.starts_with("not taken: ")));
}

#[test]
fn test_WB_VIEW_49_a_branch_moved_on_with_changes_elsewhere_is_a_descendant_and_the_commits_go_on_top() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 11; }\n", "Tests");
    put(&bench.repo.path, "docs/note.txt", "a note\n");
    git(&bench.repo.path, &["add", "--", "docs/note.txt"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "A note"]);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 2), vec!["Tests", "A note"]);
    assert_eq!(bench.git_text(&["show", "HEAD:docs/note.txt"]), "a note\n");
    assert!(!folder.exists());
}

#[test]
fn test_WB_VIEW_114_a_kept_view_is_taken_back_onto_its_stamp_s_branch_whichever_branch_is_checked_out() {
    // Changed by #296 from the test of WB-VIEW-50, which it replaces.
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 12; }\n", "Tests");
    git(&bench.repo.path, &["checkout", "-q", "-b", "other"]);
    let other = bench.head();
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(), "Tests");
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), other);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/other");
    assert_eq!(bench.head(), other);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 1; }\n"
    );
    assert!(!folder.exists());
}

#[test]
fn test_WB_VIEW_51_nothing_of_the_views_settings_or_hooks_runs_in_a_take_back() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 13; }\n", "Tests");
    let marks = folder_named("marks");
    let m = marks.path.to_str().unwrap();
    for name in ["post-commit", "reference-transaction", "post-merge", "fsmonitor"] {
        script(&marks.path.join(name), &format!("echo {name} >> {m}/ran\nexit 0\n"));
    }
    let config = folder.join(".git/config");
    let mut text = read(&config);
    text.push_str(&format!("[core]\n\thooksPath = {m}\n\tfsmonitor = {m}/fsmonitor\n[filter \"x\"]\n\tclean = {m}/fsmonitor\n\tsmudge = {m}/fsmonitor\n"));
    fs::write(&config, text).unwrap();
    fs::write(folder.join(".gitattributes"), "* filter=x\n").unwrap();
    put(&folder, "left.txt", "uncommitted\n");
    let run = take_back(&bench, &[]);
    assert!(
        fs::read_to_string(marks.path.join("ran"))
            .unwrap_or_default()
            .is_empty(),
        "{}",
        fs::read_to_string(marks.path.join("ran")).unwrap_or_default()
    );
    assert_eq!(subjects(&bench, 1), vec!["Tests"], "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_VIEW_52_a_fifo_for_an_object_of_the_view_ends_a_take_back_within_a_bound_and_takes_nothing() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 14; }\n", "Tests");
    fifo_for_head(&folder);
    let run = take_back_bounded(&bench, 20).expect("the take-back did not end in 20 seconds");
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec![BENCH_TIP]);
    assert!(folder.exists());
    let prefix = format!("wb-view-{}-", std::process::id());
    // Other tests of this process make and remove stores of their own at the same time, under the same name and
    // process number. A store is this one's when its `alternates` names the objects of this view, and only such a
    // store is looked for.
    let objects = format!("{}\n", folder.join(".git/objects").display());
    let mut temporary = Vec::new();
    for _ in 0..300 {
        temporary = fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .filter(|entry| {
                fs::read_to_string(entry.path().join("objects/info/alternates")).is_ok_and(|text| text == objects)
            })
            .collect::<Vec<_>>();
        if temporary.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(temporary.is_empty(), "{:?}", temporary);
}

#[test]
fn test_WB_VIEW_53_paths_left_uncommitted_are_named_and_not_taken_and_the_view_is_kept() {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 15; }\n", "Tests");
    put(&folder, "tests/new_test.c", "left\n");
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("tests/new_test.c"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(subjects(&bench, 1), vec!["Tests"]);
    assert!(folder.join("tests/new_test.c").exists());
    let back = read(&session.join("back"));
    assert!(
        back.lines().any(|line| line == "uncommitted: tests/new_test.c")
            && back.lines().any(|line| line.starts_with("taken: ")),
        "{}",
        back
    );
}

#[test]
fn test_WB_VIEW_54_a_session_that_still_runs_is_not_taken_back() {
    let bench = bench();
    let (folder, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: "outcome: running\n",
        },
    );
    commit_in(&folder, "src/brake.c", "int brake(void) { return 16; }\n", "Tests");
    let lonely = repository(None);
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .arg("init")
        .current_dir(&lonely.path)
        .env_clear()
        .envs(env())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let is_wb = || {
        fs::read_link(format!("/proc/{}/exe", pid))
            .ok()
            .and_then(|exe| exe.file_name().map(|name| name == "wb"))
            .unwrap_or(false)
    };
    for _ in 0..500 {
        if is_wb() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(is_wb());
    fs::write(session.join("outcome"), format!("outcome: running\npid: {}\n", pid)).unwrap();
    let run = take_back(&bench, &[]);
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("still runs"), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec![BENCH_TIP]);
    assert!(folder.exists());
}

#[test]
fn test_WB_MON_14_what_a_take_back_does_is_appended_to_back_and_status_names_only_what_is_left() {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 17; }\n", "Good");
    commit_in(&folder, ".watchbill/x.yml", "x: 1\n", "Evil");
    fs::write(
        session.join("back"),
        "refused: 0123456789abcdef0123 Old: its parent is not\nview: kept ".to_string()
            + &folder.display().to_string()
            + "\n",
    )
    .unwrap();
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let back = read(&session.join("back"));
    assert!(back.starts_with("refused: 0123456789abcdef0123 Old"), "{}", back);
    assert!(
        back.lines().any(|line| line == "take-back") && back.lines().any(|line| line.starts_with("taken: ")),
        "{}",
        back
    );
    // #657: `wb clean -n` names what is left, as `wb status` did.
    let run = wb_state(&bench, &["clean", "-n"]);
    let out = text_of(&run.stdout);
    assert!(
        out.lines()
            .any(|line| line.starts_with("Would bring in ") && line.ends_with(": 1 commit not taken")),
        "{}",
        out
    );
}

// ---- #223, the review of #266: a hostile blob fails fast, what is said is what is taken ----

/// Puts a FIFO in place of the loose object `object` of the view.
fn fifo_for_object(view: &Path, object: &str) {
    let path = view.join(".git/objects").join(&object[..2]).join(&object[2..]);
    fs::remove_file(&path).unwrap();
    assert!(Command::new("mkfifo").arg(&path).status().unwrap().success());
}

#[test]
fn test_WB_VIEW_55_a_fifo_for_a_blob_of_the_view_ends_a_take_back_within_10_seconds_and_takes_nothing() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 18; }\n", "Tests");
    let blob = {
        let run = Command::new("git")
            .arg("-C")
            .arg(&folder)
            .args(["rev-parse", "HEAD:src/brake.c"])
            .env_clear()
            .envs(env())
            .output()
            .unwrap();
        text(&run.stdout).trim().to_string()
    };
    fifo_for_object(&folder, &blob);
    let began = std::time::Instant::now();
    let run = take_back_bounded(&bench, 30).expect("the take-back did not end in 30 seconds");
    assert!(
        began.elapsed() < std::time::Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec![BENCH_TIP]);
    assert!(folder.exists());
}

/// A view with `count` commits to `src/brake.c`, made in one shell.
fn many_commits(folder: &Path, count: usize) {
    let body = format!(
        "for i in $(seq 1 {count}); do echo \"int brake$i;\" > src/brake.c; git -c user.name=Ada -c user.email=ada@example.org -c commit.gpgsign=false commit -q -a -m \"Commit $i\"; done"
    );
    let run = Command::new("sh")
        .arg("-c")
        .arg(body)
        .current_dir(folder)
        .env_clear()
        .envs(env())
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", text(&run.stderr));
}

#[test]
fn test_WB_BUILD_83_take_back_says_the_first_200_commits_and_how_many_more_and_takes_all_of_them() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    many_commits(&folder, 201);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let said = err.split("taken onto").next().unwrap();
    assert!(
        said.contains("Commit 1\n")
            && said.contains("Commit 200\n")
            && !said.contains("Commit 201\n")
            && said.contains("and 1 more"),
        "{}",
        err
    );
    assert_eq!(subjects(&bench, 1), vec!["Commit 201"]);
    assert!(!folder.exists());
}

#[test]
fn test_WB_BUILD_83_take_back_takes_nothing_when_the_count_found_at_the_take_differs_from_the_one_said() {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 19; }\n", "One");
    commit_in(&folder, "src/brake.c", "int brake(void) { return 20; }\n", "Two");
    let file = read(&session.join("folder"));
    let get = |name: &str| {
        file.lines()
            .find_map(|line| line.strip_prefix(&format!("{}: ", name)))
            .unwrap()
            .to_string()
    };
    let view = watchbill::view::View {
        folder: PathBuf::from(get("folder")),
        base: get("base"),
        head: get("head"),
        branch: get("branch"),
    };
    let mut err = Vec::new();
    let back = watchbill::view::take_back_later(
        "wb start tester",
        &bench.root(),
        &view,
        &["src/brake.c".to_string()],
        &[],
        1,
        None,
        &mut err,
    );
    assert!(back.failed.is_some() && back.taken.is_empty(), "{}", text_of(&err));
    assert_eq!(subjects(&bench, 1), vec![BENCH_TIP]);
    assert!(folder.exists());
}

#[test]
fn test_WB_BUILD_84_take_back_ends_with_1_where_its_lines_cannot_be_written_and_says_the_commits_are_on_the_branch() {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 21; }\n", "Tests");
    std::os::unix::fs::symlink("/dev/zero", session.join("back")).unwrap();
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr)
            .contains("the commits are on the branch, but the lines of this take-back could not be written"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(subjects(&bench, 1), vec!["Tests"]);
}

#[test]
fn test_WB_VIEW_56_no_setting_of_the_person_or_the_system_is_read_by_a_git_run_in_the_temporary_store() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 22; }\n", "Tests");
    let home = folder_named("home2");
    let marks = folder_named("marks2");
    let m = marks.path.to_str().unwrap();
    script(
        &marks.path.join("reference-transaction"),
        &format!("pwd >> {m}/ran\nexit 0\n"),
    );
    fs::write(
        home.path.join(".gitconfig"),
        format!("[core]\n\thooksPath = {m}\n[user]\n\tname = Ada Lovelace\n\temail = ada@example.org\n"),
    )
    .unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["start", "tester", "54", "--take-back"])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("HOME", &home.path)
        .env("XDG_STATE_HOME", &bench.state.path)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let ran = fs::read_to_string(marks.path.join("ran")).unwrap_or_default();
    assert!(!ran.lines().any(|line| line.contains("wb-view-")), "{}", ran);
}

// ---- #265: what `wb` says of a kept view it could not read is true, and a view has one deadline ----

/// A folder with a `git` that runs `before` (a shell line, with the words of the run as `$@`) and then the real
/// one, and the `PATH` that finds it first. The folder is held until the test ends.
fn stand_in_git(before: &str) -> (Folder, String) {
    let folder = folder_named("stand-in");
    script(
        &folder.path.join("git"),
        &format!("{}\nexec /usr/bin/git \"$@\"\n", before),
    );
    let path = format!(
        "{}:{}",
        folder.path.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    (folder, path)
}

/// `wb clean -n` with a `PATH`, with a bound, and how long it took. Since #657 it, not `wb status`, reads a kept view.
fn dry_clean_with_path(bench: &Bench, path: &str, seconds: u64) -> Option<(Output, std::time::Duration)> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .args(["clean", "-n"])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path)
        .env("PATH", path);
    bounded(command, seconds)
}

#[test]
fn test_WB_STATUS_70_a_time_out_of_merge_base_is_said_as_a_time_out_naming_it() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    fifo_for_head(&folder);
    let run = wb_state_bounded(&bench, &["clean", "-n"], 20).expect("wb clean -n did not end in 20 seconds");
    let out = text_of(&run.stdout);
    let line = out
        .lines()
        .find(|line| line.starts_with(&format!("Keeping {}: not read: ", folder.display())))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("`git merge-base` took more than 3 seconds"), "{}", line);
    assert!(!line.contains("does not come from"), "{}", line);
}

/// `wb clean -n` (since #657, not `wb status 54`) with a `PATH` and the two values that only a build with debug assertions reads (#279): the deadline of
/// one view and the bound of one git run, in seconds.
fn dry_clean_with_bounds(
    bench: &Bench,
    path: &str,
    deadline: &str,
    run_bound: &str,
    seconds: u64,
) -> Option<(Output, std::time::Duration)> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .args(["clean", "-n"])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path)
        .env("PATH", path)
        .env("WB_TEST_VIEW_DEADLINE", deadline)
        .env("WB_TEST_RUN_BOUND", run_bound);
    bounded(command, seconds)
}

#[test]
fn test_WB_STATUS_71_a_view_slow_on_every_git_run_is_not_read_within_the_deadline_of_one_view() {
    if !cfg!(debug_assertions) {
        eprintln!("skipped: a build without debug assertions does not read the test values (WB-STATUS-76)");
        return;
    }
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &["a.c"],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    // The deadline of the view is 2 seconds and the bound of a run 30: the stand-in waits on every run on the view
    // until it is ended, so that the deadline ends it, and no sleep is near a bound however slow the machine is (#279).
    let (_held, path) = stand_in_git(r#"case "$*" in *--git-dir=*|*wb-view-*) exec sleep 1000;; esac"#);
    let (run, took) = dry_clean_with_bounds(&bench, &path, "2", "30", 40).expect("wb status did not end in 40 seconds");
    let out = text_of(&run.stdout);
    assert!(
        out.lines().any(|line| line.starts_with("Keeping ")
            && line.contains(": not read: ")
            && line.contains("2 seconds in all")),
        "{}",
        out
    );
    assert!(took < std::time::Duration::from_secs(25), "{:?}", took);
}

#[test]
fn test_WB_STATUS_71_a_view_slow_on_every_git_run_has_the_deadline_of_20_seconds_where_no_deadline_is_set() {
    if !cfg!(debug_assertions) {
        eprintln!("skipped: a build without debug assertions does not read the test values (WB-STATUS-76)");
        return;
    }
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &["a.c"],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    let (_held, path) = stand_in_git(r#"case "$*" in *--git-dir=*|*wb-view-*) exec sleep 1000;; esac"#);
    // Only the bound of a run is set, to 30 seconds: the deadline of the view is its own 20, and ends the run (#279).
    // #657: `wb clean -n` reads the view, as `wb status` did.
    let mut command = Command::new(env!("CARGO_BIN_EXE_wb"));
    command
        .args(["clean", "-n"])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path)
        .env("PATH", &path)
        .env("WB_TEST_RUN_BOUND", "30");
    let (run, took) = bounded(command, 40).expect("wb status did not end in 40 seconds");
    let out = text_of(&run.stdout);
    assert!(
        out.lines().any(|line| line.starts_with("Keeping ")
            && line.contains(": not read: ")
            && line.contains("20 seconds in all")),
        "{}",
        out
    );
    assert!(took < std::time::Duration::from_secs(25), "{:?}", took);
}

#[test]
fn test_WB_STATUS_76_a_build_without_debug_assertions_ignores_the_test_values_of_the_deadline_and_the_bound() {
    if cfg!(debug_assertions) {
        eprintln!("skipped: only a build without debug assertions, as the RPM's, shows that the values are ignored");
        return;
    }
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &["a.c"],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    let (_held, path) = stand_in_git(r#"case "$*" in *--git-dir=*|*wb-view-*) exec sleep 1000;; esac"#);
    // A deadline of 1 second and a bound of 30 would end the run in 1 second, and say so. `wb` as installed ends it
    // after its own 3 seconds.
    let (run, took) = dry_clean_with_bounds(&bench, &path, "1", "30", 40).expect("wb status did not end in 40 seconds");
    let out = text_of(&run.stdout);
    let line = out
        .lines()
        .find(|line| line.starts_with("Keeping ") && line.contains(": not read: "))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("took more than 3 seconds"), "{}", line);
    assert!(!line.contains("in all"), "{}", line);
    assert!(took >= std::time::Duration::from_secs(3), "{:?}", took);
}

#[test]
fn test_WB_STATUS_72_the_time_out_of_a_git_run_names_the_command_and_not_an_option() {
    let bench = bench();
    keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &["a.c"],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    // The paths left uncommitted are read by runs that start with `-c`.
    let (_held, path) = stand_in_git("case \"$*\" in *read-tree*) sleep 6;; esac");
    let (run, _) = dry_clean_with_path(&bench, &path, 40).expect("wb status did not end in 40 seconds");
    let out = text_of(&run.stdout);
    assert!(out.contains("`git read-tree` took more than 3 seconds"), "{}", out);
    assert!(!out.contains("`git -c`"), "{}", out);
}

#[test]
fn test_WB_VIEW_70_a_fifo_for_a_blob_that_the_checkout_also_holds_ends_a_take_back_in_about_3_seconds() {
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 70; }\n", "Tests");
    let blob = {
        let run = Command::new("git")
            .arg("-C")
            .arg(&folder)
            .args(["rev-parse", "HEAD:src/brake.c"])
            .env_clear()
            .envs(env())
            .output()
            .unwrap();
        text(&run.stdout).trim().to_string()
    };
    // The checkout holds the same blob, as a session can make it do by committing a file equal to one it has.
    let copy = bench.log.path.join("same.c");
    fs::write(&copy, "int brake(void) { return 70; }\n").unwrap();
    let held = Command::new("git")
        .arg("-C")
        .arg(&bench.repo.path)
        .args(["hash-object", "-w"])
        .arg(&copy)
        .env_clear()
        .envs(env())
        .output()
        .unwrap();
    assert_eq!(text(&held.stdout).trim(), blob);
    fifo_for_object(&folder, &blob);
    let began = std::time::Instant::now();
    let run = take_back_bounded(&bench, 30).expect("the take-back did not end in 30 seconds");
    assert!(
        began.elapsed() < std::time::Duration::from_secs(8),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec![BENCH_TIP]);
    assert!(folder.exists());
}

#[test]
fn test_WB_STATUS_69_a_view_of_more_than_200_commits_says_and_k_more_in_status_and_in_the_refusal() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    many_commits(&folder, 205);
    // #657: `wb clean -n` says it, as `wb status` did.
    let out = text_of(&wb_state(&bench, &["clean", "-n"]).stdout);
    assert!(
        out.lines()
            .any(|line| line.ends_with(": 200 commits not taken and 5 more")),
        "{}",
        out
    );
    let run = start_54(&bench, &[]);
    assert_eq!(code(&run), Some(1));
    let err = text_of(&run.stderr);
    assert!(err.contains("Commit 200\n    and 5 more\n"), "{}", err);
    assert!(!err.contains("Commit 201"), "{}", err);
}

#[test]
fn test_WB_STATUS_75_a_missing_head_commit_is_said_as_the_failure_of_merge_base_and_not_as_another_origin() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 2,
            commits: &["Tests"],
            uncommitted: &[],
            outcome: "outcome: running\npid: 1\n",
        },
    );
    let head = {
        let run = Command::new("git")
            .arg("-C")
            .arg(&folder)
            .args(["rev-parse", "HEAD"])
            .env_clear()
            .envs(env())
            .output()
            .unwrap();
        text(&run.stdout).trim().to_string()
    };
    fs::remove_file(folder.join(".git/objects").join(&head[..2]).join(&head[2..])).unwrap();
    // #657: `wb clean -n` reads the view, as `wb status` did.
    let run = wb_state_bounded(&bench, &["clean", "-n"], 20).expect("wb clean -n did not end in 20 seconds");
    let out = text_of(&run.stdout);
    let line = out
        .lines()
        .find(|line| line.starts_with("Keeping ") && line.contains(": not read: "))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("`git merge-base` ended with 128"), "{}", line);
    assert!(!line.contains("does not come from"), "{}", line);
}

// ---- #202: every session that `wb start` starts runs in a sandbox ----

/// A stand-in for bubblewrap that makes no sandbox: it runs the words after `--` in the folder it was started in,
/// the checkout, with `VIEW` naming the folder bound at it, so that a session can change the checkout while it
/// commits in its view. For what only a session outside the sandbox could do.
fn pass_through(bench: &Bench) -> PathBuf {
    let stand_in = bench.at("bwrap");
    script(
        &stand_in,
        "here=$(pwd -P)\nVIEW=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --) shift; break ;;\n    --bind|--ro-bind)\n      if [ -z \"$VIEW\" ] && [ \"$3\" = \"$here\" ]; then VIEW=\"$2\"; fi\n      shift 3 ;;\n    *) shift ;;\n  esac\ndone\nexport VIEW\nexec \"$@\"\n",
    );
    stand_in
}

/// The bench with the branch of issue 99, which has no plan's file, checked out.
fn on_99() -> Bench {
    let bench = bench();
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    bench
}

/// The paths of `HEAD` of the checkout, one to a line, as `git ls-files` lists them in a view.
fn head_paths(bench: &Bench) -> String {
    bench.git_text(&["ls-tree", "-r", "--name-only", "HEAD"])
}

/// What the session of `GIT_WRITER` wrote in the `.git` it had did not reach the checkout's: no hook, no ref, no
/// replace ref, no setting, and `HEAD` where it was.
fn git_of_the_checkout_untouched(bench: &Bench, head: &str) {
    assert_eq!(bench.left("done"), "done\n", "the session did not run to its end");
    assert!(
        !bench.repo.path.join(".git/hooks/pre-commit").exists(),
        "a hook reached the checkout"
    );
    assert_eq!(
        bench.git_text(&["for-each-ref", "refs/heads/evil", "refs/replace/"]),
        ""
    );
    let hooks = Command::new("git")
        .arg("-C")
        .arg(&bench.repo.path)
        .args(["config", "--get", "core.hooksPath"])
        .env_clear()
        .envs(env())
        .output()
        .unwrap();
    assert!(!hooks.status.success(), "{}", text_of(&hooks.stdout));
    assert_eq!(bench.head(), head);
}

/// A session that writes a hook, a ref, a replace ref and a setting in the `.git` it has.
const GIT_WRITER: &str = "mkdir -p .git/hooks && printf '#!/bin/sh\\necho hook >> {log}/hook\\n' > .git/hooks/pre-commit && chmod +x .git/hooks/pre-commit\n\
git update-ref refs/heads/evil HEAD\n\
other=$(git commit-tree -m evil 'HEAD^{tree}') && git replace HEAD \"$other\"\n\
git config core.hooksPath /tmp/evil\n\
echo done > {log}/done\n";

#[test]
fn test_WB_VIEW_73_the_planner_runs_in_a_view_of_every_file_of_head_with_no_history() {
    if !sandbox("test_WB_VIEW_73") {
        return;
    }
    let bench = on_99();
    bench.session("pwd > {log}/pwd\ngit ls-files > {log}/files\ngit rev-list --all --count > {log}/count\ngit remote > {log}/remotes\n");

    let run = bench.start(&["start", "planner", "99", "-v"]);

    ok(&run);
    assert_eq!(bench.left("pwd").trim(), bench.root());
    assert_eq!(bench.left("files"), head_paths(&bench));
    assert!(
        bench.left("files").contains("src/secret.c\n"),
        "{}",
        bench.left("files")
    );
    assert_eq!(bench.left("count").trim(), "1");
    assert_eq!(bench.left("remotes"), "");
    assert!(
        text_of(&run.stderr).contains("in bubblewrap"),
        "{}",
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_VIEW_94_in_the_planner_s_view_a_build_may_write_outside_watchbill_and_it_stays_in_the_view() {
    if !sandbox("test_WB_VIEW_94") {
        return;
    }
    // A stand-in for `cargo test -- --list`: it writes `Cargo.lock` and `target/`, and changes a file of the code.
    let bench = on_99();
    bench.session(
        "echo lock > Cargo.lock && mkdir -p target/debug && echo built > target/debug/tests && echo yes > {log}/built\n\
         echo x > new.txt && echo x >> src/brake.c && echo yes > {log}/code\n",
    );

    let run = bench.start(&["start", "planner", "99"]);

    assert!(bench.started(), "{}", text_of(&run.stderr));
    assert_eq!(bench.left("built"), "yes\n");
    assert_eq!(bench.left("code"), "yes\n");
    for path in ["Cargo.lock", "target", "new.txt"] {
        assert!(!bench.repo.path.join(path).exists(), "{} reached the checkout", path);
    }
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 1; }\n"
    );
}

#[test]
fn test_WB_VIEW_95_in_the_planner_s_view_watchbill_is_read_only_but_for_its_issues_folder() {
    if !sandbox("test_WB_VIEW_95") {
        return;
    }
    let bench = on_99();
    let yml = read(&config(&bench.repo.path));
    bench.session(
        "echo x >> .watchbill/watchbill.yml 2> /dev/null && echo yes > {log}/yml\n\
         echo x >> .watchbill/revision/rules.yml 2> /dev/null && echo yes > {log}/revision\n\
         cat .watchbill/issue/99.md > {log}/read\n\
         echo x >> .watchbill/issue/99.md 2> /dev/null && echo yes > {log}/brought\n\
         mkdir .watchbill/other 2> /dev/null && echo yes > {log}/other\n\
         echo 'issue: x' > .watchbill/plans/99.yml && echo yes > {log}/issue\n",
    );

    let run = bench.start(&["start", "planner", "99"]);

    assert!(bench.started(), "{}", text_of(&run.stderr));
    for name in ["yml", "revision", "brought", "other"] {
        assert_eq!(bench.left(name), "", "{} was written", name);
    }
    assert_eq!(bench.left("issue"), "yes\n");
    // The issue's text the program brought in is there to read, and not to write.
    assert_eq!(bench.left("read"), "The text of issue 99.\n");
    assert_eq!(read(&config(&bench.repo.path)), yml);
}

#[test]
fn test_WB_VIEW_75_what_the_planner_writes_in_its_git_does_not_reach_the_checkout() {
    if !sandbox("test_WB_VIEW_75") {
        return;
    }
    let bench = on_99();
    let head = bench.head();
    bench.session(GIT_WRITER);

    ok(&bench.start(&["start", "planner", "99"]));

    git_of_the_checkout_untouched(&bench, &head);
}

#[test]
fn test_WB_VIEW_75_what_a_role_with_no_issue_s_file_writes_in_its_git_does_not_reach_the_checkout() {
    if !sandbox("test_WB_VIEW_75") {
        return;
    }
    let bench = on_99();
    let head = bench.head();
    bench.session(GIT_WRITER);

    ok(&bench.start(&["start", "coder", "99"]));

    git_of_the_checkout_untouched(&bench, &head);
}

#[test]
fn test_WB_VIEW_76_the_planner_s_commit_of_its_issue_s_file_comes_back_onto_the_branch() {
    if !sandbox("test_WB_VIEW_76") {
        return;
    }
    let bench = on_99();
    let before = bench.head();
    bench.session("printf 'issue: 99\\n' > .watchbill/plans/99.yml && git add -f .watchbill/plans/99.yml && git commit -q -m 'The issue file of 99'\n");

    let run = bench.start(&["start", "planner", "99"]);

    ok(&run);
    // The file goes on the plan's ref, never on the branch (#404), and is pushed with the stamp: nothing is said to push.
    planner_file_on_ref(&bench, "99", &before, "issue: 99\n");
    assert!(
        !text_of(&run.stderr).contains("git push origin"),
        "{}",
        text_of(&run.stderr)
    );
    assert!(bench.below("views").is_empty(), "{:?}", bench.below("views"));
}

#[test]
fn test_WB_VIEW_77_a_commit_of_the_planner_that_changes_any_other_path_is_refused_and_named() {
    if !sandbox("test_WB_VIEW_77") {
        return;
    }
    // One commit that changes the plan's file and, by git's plumbing, a file of the code.
    let bench = on_99();
    let before = bench.head();
    bench.session(
        "blob=$(echo evil | git hash-object -w --stdin) && git update-index --cacheinfo \"100644,$blob,src/brake.c\"\n\
         printf 'issue: 99\\n' > .watchbill/plans/99.yml && git add -f .watchbill/plans/99.yml && git commit -q -m 'Both'\n",
    );
    let run = bench.start(&["start", "planner", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("src/brake.c"), "{}", text_of(&run.stderr));
    assert_eq!(bench.head(), before);

    // The plan's file first, then the file of another issue: the first comes back, the second is refused.
    let bench = on_99();
    let before = bench.head();
    bench.session(
        "printf 'issue: 99\\n' > .watchbill/plans/99.yml && git add -f .watchbill/plans/99.yml && git commit -q -m 'The file of 99'\n\
         printf 'issue: 54\\n' > .watchbill/plans/54.yml && git add -f .watchbill/plans/54.yml && git commit -q -m 'The file of 54'\n",
    );
    let run = bench.start(&["start", "planner", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains(".watchbill/plans/54.yml"),
        "{}",
        text_of(&run.stderr)
    );
    planner_file_on_ref(&bench, "99", &before, "issue: 99\n");
}

#[test]
fn test_WB_VIEW_78_a_local_change_or_an_untracked_file_anywhere_stops_the_planner() {
    // A file of the code changed, and not committed.
    let bench = on_99();
    put(&bench.repo.path, "src/secret.c", "changed here\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "planner", "99"]));
    assert!(err.contains("src/secret.c") && err.contains("guard"), "{}", err);
    // A file staged, and one deleted.
    let bench = on_99();
    put(&bench.repo.path, "include/a.h", "#define A 2\n");
    git(&bench.repo.path, &["add", "--", "include/a.h"]);
    fs::remove_file(bench.repo.path.join("build/Makefile")).unwrap();
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "planner", "99"]));
    assert!(err.contains("include/a.h") && err.contains("build/Makefile"), "{}", err);
    // An untracked file that git does not ignore.
    let bench = on_99();
    put(&bench.repo.path, "notes.txt", "mine\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "planner", "99"]));
    assert!(err.contains("notes.txt"), "{}", err);
}

#[test]
fn test_WB_VIEW_78_an_untracked_file_that_git_ignores_does_not_stop_the_planner() {
    let bench = on_99();
    commit_file(&bench, ".gitignore", "*.o\n");
    put(&bench.repo.path, "src/brake.o", "an object\n");
    // The start goes on to the view, which is where no bubblewrap is.
    let err = text_of(&start_unsandboxed(&bench, &["start", "planner", "99"]).stderr);
    assert!(
        err.contains("bubblewrap") && !err.contains("guard") && !err.contains("brake.o"),
        "{}",
        err
    );
}

#[test]
fn test_WB_VIEW_79_ignore_local_passes_a_change_that_is_not_the_issue_s_file() {
    let bench = on_99();
    put(&bench.repo.path, "src/secret.c", "changed here\n");
    put(&bench.repo.path, "notes.txt", "mine\n");
    let err = text_of(&start_unsandboxed(&bench, &["start", "planner", "99", "--ignore-local"]).stderr);
    assert!(err.contains("bubblewrap") && !err.contains("guard"), "{}", err);
}

#[test]
fn test_WB_VIEW_79_no_flag_passes_a_change_to_the_issue_s_file() {
    // Untracked.
    let bench = on_99();
    put(&bench.repo.path, ".watchbill/plans/99.yml", "issue: 99\n");
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "planner", "99", "--ignore-local"]),
    );
    assert!(
        err.contains(".watchbill/plans/99.yml") && err.contains("cannot be overridden"),
        "{}",
        err
    );
    // Untracked, and ignored by the checkout.
    let bench = on_99();
    commit_file(&bench, ".gitignore", "*.yml\n");
    put(&bench.repo.path, ".watchbill/plans/99.yml", "issue: 99\n");
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "planner", "99", "--ignore-local"]),
    );
    assert!(
        err.contains(".watchbill/plans/99.yml") && err.contains("cannot be overridden"),
        "{}",
        err
    );
    // Changed, where it is in HEAD: the planner of 54 again.
    let bench = self::bench();
    put(
        &bench.repo.path,
        ".watchbill/plans/54.yml",
        &format!("{}# changed\n", ISSUE_54),
    );
    let err = guarded(
        &bench,
        &start_unsandboxed(&bench, &["start", "planner", "54", "--ignore-local"]),
    );
    assert!(
        err.contains(".watchbill/plans/54.yml") && err.contains("cannot be overridden"),
        "{}",
        err
    );
}

#[test]
fn test_WB_VIEW_79_the_stamp_of_a_planner_that_ignored_local_changes_says_how_many() {
    if !sandbox("test_WB_VIEW_79") {
        return;
    }
    let bench = on_99();
    put(&bench.repo.path, "src/secret.c", "changed here\n");
    put(&bench.repo.path, "notes.txt", "mine\n");
    ok(&bench.start(&["start", "planner", "99", "--ignore-local"]));
    let posted = bench.left("posted-issue-99");
    assert_eq!(line_of(&posted, "local").as_deref(), Some("ignored 2"), "{}", posted);
}

#[test]
fn test_WB_VIEW_80_a_role_with_no_issue_s_file_runs_in_a_writable_view_of_every_file_of_head() {
    if !sandbox("test_WB_VIEW_80") {
        return;
    }
    let bench = on_99();
    bench.session("pwd > {log}/pwd\ngit ls-files > {log}/files\ngit rev-list --all --count > {log}/count\necho x > src/written.c && echo yes > {log}/written\n");

    let run = bench.start(&["start", "coder", "99", "-v"]);

    ok(&run);
    assert_eq!(bench.left("pwd").trim(), bench.root());
    assert_eq!(bench.left("files"), head_paths(&bench));
    assert_eq!(bench.left("count").trim(), "1");
    assert_eq!(bench.left("written"), "yes\n");
    assert!(!bench.repo.path.join("src/written.c").exists());
    assert!(
        text_of(&run.stderr).contains("in bubblewrap"),
        "{}",
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_VIEW_80_a_review_of_a_change_with_no_issue_runs_in_a_view_of_every_file_of_head() {
    if !sandbox("test_WB_VIEW_80") {
        return;
    }
    let bench = bench();
    bench.session("pwd > {log}/pwd\ngit ls-files > {log}/files\ngit rev-list --all --count > {log}/count\n");

    let run = bench.start(&["start", "reviewer", "--change", "174"]);

    ok(&run);
    assert_eq!(bench.left("pwd").trim(), bench.root());
    assert_eq!(bench.left("files"), head_paths(&bench));
    assert_eq!(bench.left("count").trim(), "1");
}

#[test]
fn test_WB_VIEW_81_in_the_view_of_a_role_with_no_issue_s_file_watchbill_cannot_be_written() {
    if !sandbox("test_WB_VIEW_81") {
        return;
    }
    let bench = on_99();
    let yml = read(&config(&bench.repo.path));
    bench.session(
        "echo x >> .watchbill/watchbill.yml 2> /dev/null && echo yes > {log}/yml\n\
         mkdir -p .watchbill/plans 2> /dev/null; echo x > .watchbill/plans/99.yml 2> /dev/null && echo yes > {log}/issue\n\
         test -f .watchbill/watchbill.yml && echo yes > {log}/there\n",
    );

    ok(&bench.start(&["start", "coder", "99"]));

    assert_eq!(bench.left("there"), "yes\n");
    assert_eq!(bench.left("yml"), "");
    assert_eq!(bench.left("issue"), "");
    assert_eq!(read(&config(&bench.repo.path)), yml);
}

#[test]
fn test_WB_VIEW_373_the_commits_of_a_role_with_no_issue_s_file_come_back_with_the_same_commands() {
    if !sandbox("test_WB_VIEW_373") {
        return;
    }
    let bench = on_99();
    with_line(&bench, "draft_change: 'draft-stand-in --head {branch}'");
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n");

    // Changed by #658: `wb` pushes no branch, so `--no-push`, which kept the commands said and not run, is cut.
    let run = bench.start(&["start", "coder", "99"]);

    ok(&run);
    assert_eq!(subjects(&bench, 1), vec!["A new file"]);
    assert_eq!(bench.git_text(&["show", "HEAD:src/new.c"]), "int fresh;\n");
    let err = text_of(&run.stderr);
    assert!(err.contains("git show --stat"), "{}", err);
    assert!(err.contains("git push origin plan-99"), "{}", err);
    assert!(err.contains("draft-stand-in --head plan-99"), "{}", err);
    assert!(!bench.at("network").exists());

    // A session that commits nothing gets no command.
    let bench = on_99();
    let run = bench.start(&["start", "coder", "99"]);
    ok(&run);
    assert!(!text_of(&run.stderr).contains("git push"), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_VIEW_83_a_commit_of_a_role_with_no_issue_s_file_under_build_files_or_watchbill_is_refused() {
    if !sandbox("test_WB_VIEW_83") {
        return;
    }
    let bench = on_99();
    let before = bench.head();
    bench.session("echo 'all: evil' > build/Makefile && git commit -q -a -m 'The build'\n");
    let run = bench.start(&["start", "coder", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("build/Makefile") && err.contains("build_files"), "{}", err);
    assert_eq!(bench.head(), before);

    // Under `.watchbill/`, by git's plumbing, after a commit that keeps to the rule.
    let bench = on_99();
    let before = bench.head();
    bench.session(
        "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n\
         blob=$(echo evil | git hash-object -w --stdin) && git update-index --cacheinfo \"100644,$blob,.watchbill/watchbill.yml\" && git commit -q -m 'Evil'\n",
    );
    let run = bench.start(&["start", "coder", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains(".watchbill/watchbill.yml"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(subjects(&bench, 1), vec!["A new file"]);
    assert_eq!(bench.git_text(&["rev-parse", "HEAD~1"]).trim(), before);
}

#[test]
fn test_WB_VIEW_84_before_a_view_of_the_whole_tree_starts_it_says_how_many_files_and_bytes() {
    if !sandbox("test_WB_VIEW_84") {
        return;
    }
    for role in ["coder", "planner"] {
        let bench = on_99();
        let listed = bench.git_text(&["ls-tree", "-r", "-l", "HEAD"]);
        let files = listed.lines().count();
        let bytes: u64 = listed
            .lines()
            .map(|line| line.split_whitespace().nth(3).unwrap().parse::<u64>().unwrap())
            .sum();

        let run = bench.start(&["start", role, "99", "-v"]);

        ok(&run);
        let err = text_of(&run.stderr);
        let said = format!(
            "wb start {}: the view holds the whole tree of HEAD: {} files, {} bytes",
            role, files, bytes
        );
        let at = err
            .lines()
            .position(|line| line == said)
            .unwrap_or_else(|| panic!("{} not in: {}", said, err));
        let starts = err
            .lines()
            .position(|line| line.starts_with(&format!("wb start {}: starts {}", role, role)))
            .unwrap();
        assert!(at < starts, "{}", err);
    }
}

#[test]
fn test_WB_VIEW_88_take_back_takes_a_kept_view_of_the_planner_by_its_issue_s_file_alone() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-planner-54",
            role: "planner",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    let before = bench.head();
    commit_in(&folder, ".watchbill/plans/54.yml", "issue: '54'\n", "The file again");
    let run = bench.start(&["start", "planner", "54", "--take-back"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    // The file taken back goes on the plan's ref, not on the branch (#404).
    planner_file_on_ref(&bench, "54", &before, "issue: '54'\n");

    let bench = self::bench();
    let before = bench.head();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-planner-54",
            role: "planner",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/brake.c", "int brake(void) { return 9; }\n", "The code");
    let run = bench.start(&["start", "planner", "54", "--take-back"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("src/brake.c"), "{}", text_of(&run.stderr));
    assert_eq!(bench.head(), before);
    assert!(folder.exists());
}

#[test]
fn test_WB_VIEW_88_take_back_takes_a_kept_view_of_a_role_with_no_issue_s_file_by_its_rule() {
    let bench = bench();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-99",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/other.c", "int other;\n", "Another file");
    let run = bench.start(&["start", "coder", "99", "--take-back"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec!["Another file"]);

    let bench = self::bench();
    let before = bench.head();
    let (folder, _) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-99",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "build/Makefile", "all: evil\n", "The build");
    let run = bench.start(&["start", "coder", "99", "--take-back"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("build/Makefile"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(bench.head(), before);
}

// ---- The review of #276 (#202) ----

#[test]
fn test_WB_VIEW_91_a_local_change_stops_a_role_with_no_issue_s_file_and_ignore_local_passes_it() {
    let bench = on_99();
    put(&bench.repo.path, "src/secret.c", "changed here\n");
    put(&bench.repo.path, "notes.txt", "mine\n");
    let err = guarded(&bench, &start_unsandboxed(&bench, &["start", "coder", "99"]));
    assert!(
        err.contains("src/secret.c") && err.contains("notes.txt") && err.contains("guard"),
        "{}",
        err
    );
    // `--ignore-local` passes every one: the start goes on to the view, which is where no bubblewrap is.
    let err = text_of(&start_unsandboxed(&bench, &["start", "coder", "99", "--ignore-local"]).stderr);
    assert!(err.contains("bubblewrap") && !err.contains("guard"), "{}", err);
}

#[test]
fn test_WB_VIEW_92_a_commit_that_adds_a_path_untracked_in_the_checkout_is_refused_and_nothing_is_written_over() {
    if !sandbox("test_WB_VIEW_92") {
        return;
    }
    // Ignored in the checkout, so the guard leaves it out.
    let bench = on_99();
    commit_file(&bench, ".gitignore", "*.env\n");
    put(&bench.repo.path, "local.env", "the person's own\n");
    let before = bench.head();
    bench.session("echo session > local.env && git add -f local.env && git commit -q -m 'An env'\n");
    let run = bench.start(&["start", "coder", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("local.env"), "{}", text_of(&run.stderr));
    assert_eq!(read(&bench.repo.path.join("local.env")), "the person's own\n");
    assert_eq!(bench.head(), before);

    // An ignored file where the commit puts a folder: git takes it as expendable, and would put the folder there.
    let bench = on_99();
    commit_file(&bench, ".gitignore", "*.env\n");
    put(&bench.repo.path, "out.env", "the person's own\n");
    let before = bench.head();
    bench.session("mkdir out.env && echo session > out.env/a && git add -f out.env/a && git commit -q -m 'A folder'\n");
    let run = bench.start(&["start", "coder", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("out.env"), "{}", text_of(&run.stderr));
    assert_eq!(read(&bench.repo.path.join("out.env")), "the person's own\n");
    assert_eq!(bench.head(), before);

    // An ignored link where the commit puts a folder: the link is looked at, never followed.
    let bench = on_99();
    commit_file(&bench, ".gitignore", "*.env\n");
    let elsewhere = folder_named("elsewhere");
    std::os::unix::fs::symlink(&elsewhere.path, bench.repo.path.join("link.env")).unwrap();
    let before = bench.head();
    bench.session(
        "mkdir link.env && echo session > link.env/a && git add -f link.env/a && git commit -q -m 'Through a link'\n",
    );
    let run = bench.start(&["start", "coder", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("link.env"), "{}", text_of(&run.stderr));
    assert!(fs::symlink_metadata(bench.repo.path.join("link.env"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(fs::read_dir(&elsewhere.path).unwrap().count(), 0);
    assert_eq!(bench.head(), before);

    // Not ignored, and passed by `--ignore-local`.
    let bench = on_99();
    put(&bench.repo.path, "notes.txt", "mine\n");
    let before = bench.head();
    bench.session("echo session > notes.txt && git add notes.txt && git commit -q -m 'Notes'\n");
    let run = bench.start(&["start", "coder", "99", "--ignore-local"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("notes.txt"), "{}", text_of(&run.stderr));
    assert_eq!(read(&bench.repo.path.join("notes.txt")), "mine\n");
    assert_eq!(bench.head(), before);
}

#[test]
fn test_WB_VIEW_93_take_back_refuses_where_the_stamp_s_view_and_head_differ() {
    // The stamp says no list, and HEAD's plan's file gives one.
    let bench = bench();
    let before = bench.head();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 7; }\n", "Tests");
    fs::write(session.join("stamp"), "[stamp] tester round 1\nview: none\n").unwrap();
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("view: none"), "{}", text_of(&run.stderr));
    assert_eq!(bench.head(), before);
    assert!(folder.exists());

    // The plan's file on its ref (#404), not in HEAD, is written again with another list after the view was made, and
    // accepted: the rule its session ran under is not the one it gives now.
    let bench = self::bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 8; }\n", "Tests");
    let stamped = line_of(&read(&session.join("stamp")), "view");
    file_on_ref(&bench.repo.path, "54", &ISSUE_54.replace(", src/new.c]", "]"));
    let run = wb(&bench.repo.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let before = bench.head();
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("the plan's file on its ref gives `view: "), "{}", err);
    assert!(
        err.contains(&format!("says `view: {}`", stamped.unwrap_or_default())),
        "{}",
        err
    );
    assert_eq!(bench.head(), before);
    assert!(folder.exists());
}

#[test]
fn test_WB_PROMPT_72_the_planner_s_stamp_holds_the_level_after_the_view_line() {
    let bench = bench();
    let run = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["planner", "54", "--runner", "stand-in", "--round", "1", "--stamp"],
    );
    ok(&run);
    let stamp = text_of(&run.stdout);
    let names: Vec<&str> = stamp.lines().map(|line| line.split(':').next().unwrap()).collect();
    let view = names.iter().position(|name| *name == "view").unwrap();
    assert_eq!(names[view + 1], "level", "{}", stamp);
    assert_eq!(line_of(&stamp, "level").as_deref(), Some("public"), "{}", stamp);
}

#[test]
fn test_WB_PROMPT_72_the_posted_stamp_of_a_role_with_no_issue_s_file_holds_the_level() {
    if !sandbox("test_WB_PROMPT_72") {
        return;
    }
    let bench = on_99();
    ok(&bench.start(&["start", "coder", "99"]));
    let posted = bench.left("posted-issue-99");
    assert_eq!(line_of(&posted, "level").as_deref(), Some("public"), "{}", posted);
}

// ---- #295: the planner reads its issue without a login, and `wb` posts its questions ----

/// The settings with the line of `key` taken out, committed so that `HEAD` has them.
fn without_line(bench: &Bench, key: &str) {
    let yml = read(&config(&bench.repo.path));
    let kept: String = yml
        .lines()
        .filter(|line| !line.starts_with(&format!("{}:", key)))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(config(&bench.repo.path), kept).unwrap();
    commit_config_keeping_refs(&bench.repo.path);
}

/// Refused before anything is posted or started, with `named` on standard error as a limit, and no view left.
fn refused_before_posting(bench: &Bench, run: &Output, named: &[&str]) {
    assert_eq!(code(run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("limit:"), "{}", err);
    for name in named {
        assert!(err.contains(name), "{} not in: {}", name, err);
    }
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert!(bench.below("views").is_empty(), "{:?}", bench.below("views"));
}

/// The plan's file of 54 as a planner writes it with two questions, each in full (#295).
const TWO_QUESTIONS: &str = "issue: '54'
from: 3f0c1d9e
requirements: []
interface: |
  none
changes: [src/brake.c]
reads:
  tester: []
  coder: []
  reviewer: []
  fixer: []
existing_tests_changed: []
questions:
  - |
    54.q1: Which brake does the issue mean?
    Why it matters: the tests check one brake or the other.

    1. (planner) The front brake.
    2. (planner) The rear brake.

    Suggested: 1, because the issue names the front brake first.
  - |
    54.q2: Is a test of the timing asked for?
    Why it matters: a test of the timing needs the clock stubbed.

    1. (planner) No timing test.
    2. (planner) A timing test, with the clock stubbed.

    Suggested: 2, because the issue speaks of a deadline.
";

/// The comment of questions `wb` posts for `TWO_QUESTIONS`.
const TWO_POSTED: &str = "[questions] 54 q1 q2
q1: Which brake does the issue mean?
<details>

Why it matters: the tests check one brake or the other.

1. (planner) The front brake.
2. (planner) The rear brake.

Suggested: 1, because the issue names the front brake first.

</details>

q2: Is a test of the timing asked for?
<details>

Why it matters: a test of the timing needs the clock stubbed.

1. (planner) No timing test.
2. (planner) A timing test, with the clock stubbed.

Suggested: 2, because the issue speaks of a deadline.

</details>
";

/// A session of the planner of 54 that writes `file` as the plan's file and commits it alone, then runs `after`.
fn planner_writes_then(bench: &Bench, file: &str, after: &str) {
    bench.session(&format!(
        "cat > .watchbill/plans/54.yml <<'YML'\n{}YML\ngit add -f .watchbill/plans/54.yml && git commit -q -m 'The issue file of 54'\n{}",
        file, after
    ));
}

/// A session of the planner of 54 that writes `file` as the plan's file and commits it alone.
fn planner_writes(bench: &Bench, file: &str) {
    planner_writes_then(bench, file, "");
}

/// The calls that posted on issue 54.
fn posts_on_54(bench: &Bench) -> usize {
    bench.calls().iter().filter(|call| *call == "post issue 54").count()
}

#[test]
fn test_WB_BUILD_135_the_issue_s_text_is_brought_into_the_view_as_issue_text_printed_it() {
    if !sandbox("test_WB_BUILD_135") {
        return;
    }
    let bench = bench();
    fs::write(bench.at("text-54"), "Brakes: the front one.\nA second line.\n").unwrap();
    bench.session("cat .watchbill/issue/54.md > {log}/seen\n");

    let run = bench.start(&["start", "planner", "54"]);

    ok(&run);
    assert_eq!(bench.left("seen"), "Brakes: the front one.\nA second line.\n");
    // Run by `wb`, before the stamp is posted and the session started.
    let calls = bench.calls();
    let address = calls
        .iter()
        .position(|call| call == "text 54")
        .expect("issue_text was not run");
    let posted = calls.iter().position(|call| call == "post issue 54").unwrap();
    assert!(address < posted, "{:?}", calls);
    // It is not taken back: the checkout has no such folder.
    assert!(!bench.repo.path.join(".watchbill/issue").exists());
}

/// A plan of a job of `<text>` with its source, as `wb plan -b <name>` writes it (#365,
/// `common::plan_named_from`). The words are those of `wb plan add` of 0.12.0. Since #521 the plan is named by its
/// first commit, apart from the ref of issue 54: the bench's plan's file is put on its ref too, as it is on 54's, where
/// it has none. A plan named as the ref of an issue that is there shares its branch with it, and is refused
/// (WB-JOB-283): the plan takes the place of the bench's issue, whose ref is deleted. The plan's hash.
fn plan_add(bench: &Bench, args: &[&str]) -> String {
    let (name, message, source) = match args {
        [_, name, _, message] => (name, message, "none"),
        [_, name, _, message, _, source] => (name, message, *source),
        _ => panic!("not a plan of 0.12.0: {:?}", args),
    };
    let issue = format!("refs/watchbill/plans/{}", name);
    if git_text(&bench.repo.path, &["rev-parse", "--verify", "-q", &issue]).is_some() {
        git(&bench.repo.path, &["update-ref", "-d", &issue]);
    }
    let plan = plan_named_from(&bench.repo.path, name, message, source);
    if file_of_ref(bench, &plan).is_none() {
        file_on_ref(
            &bench.repo.path,
            &plan,
            &ISSUE_54.replace("issue: '54'", &format!("issue: '{}'", plan)),
        );
    }
    plan
}

#[test]
fn test_WB_JOB_44_the_planner_of_a_plan_reads_every_source_of_it_and_no_issue_text() {
    if !sandbox("test_WB_JOB_44") {
        return;
    }
    let bench = bench();
    let plan = plan_add(&bench, &["add", "54", "-m", "Brakes: the front one."]);
    plan_add(
        &bench,
        &[
            "add",
            "54",
            "-m",
            "And the rear one.",
            "--source",
            "https://example.invalid/54#2",
        ],
    );
    bench.session(&format!("cat .watchbill/issue/{}.md > {{log}}/seen\n", plan));

    let run = bench.start(&["start", "planner", &plan]);

    ok(&run);
    let seen = bench.left("seen");
    let first = seen.find("Brakes: the front one.\n").expect(&seen);
    let second = seen.find("And the rear one.\n").expect(&seen);
    assert!(first < second, "{}", seen);
    assert!(seen.starts_with("--- job 1: "), "{}", seen);
    assert!(seen.contains(", from https://example.invalid/54#2 ---\n"), "{}", seen);
    assert!(
        !bench
            .calls()
            .iter()
            .any(|call| call == "text 54" || *call == format!("text {}", plan)),
        "{:?}",
        bench.calls()
    );
}

/// Waits until the clock has passed into the next second, so that what is written after is later to the second.
fn next_second() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

/// `wb accept <plan>` again, which must end with 0: the person's word again, a new tag on the plan's ref (#404).
fn plan_accept_again_of(bench: &Bench, plan: &str) {
    let run = wb(&bench.repo.path, &["accept", plan], "");
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
}

#[test]
fn test_WB_JOB_42_a_planner_round_after_the_acceptance_voids_it_at_the_gate_and_accepting_again_lets_the_build_start() {
    if !sandbox("test_WB_JOB_42") {
        return;
    }
    let bench = bench();
    // The plan of `wb plan -b 54`, named by its hash; every step below is on its own ref (#521).
    let plan = plan_add(&bench, &["add", "54", "-m", "Brakes: the front one."]);
    // Since #365 the plan's file is accepted after a planner round that read every job of the plan.
    bench.session("true\n");
    ok(&bench.start(&["start", "planner", &plan]));
    next_second();
    plan_accept_again_of(&bench, &plan);

    // A planner round whose session leaves the plan's file as it was. A plan posts nothing to the tracker (#365): its
    // stamp is the commit on the plan's ref, and the tracker is given its first line by hand.
    ok(&bench.start(&["start", "planner", &plan]));
    // The newest commit on the ref but the end of the session (#366).
    let stamp = ref_tip_message_of(&bench, &plan);
    assert!(
        stamp.starts_with("[stamp] planner round 2\n") && stamp.contains("\ntime: "),
        "{}",
        stamp
    );
    fs::write(
        bench.at(&format!("comments-issue-{}", plan)),
        format!("{}\n", stamp.lines().next().unwrap()),
    )
    .unwrap();
    fs::write(bench.at(&format!("bodies-{}", plan)), format!("{}\0\n", stamp)).unwrap();
    // The plan's file is read from its ref (#404), as it was.
    let file = ISSUE_54.replace("issue: '54'", &format!("issue: '{}'", plan));
    assert_eq!(file_of_ref(&bench, &plan).as_deref(), Some(file.as_str()));
    let starts = bench.calls().iter().filter(|call| *call == "start").count();

    let run = bench.start(&["start", "coder", &plan]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains(&format!("wb accept {}", plan)),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(bench.calls().iter().filter(|call| *call == "start").count(), starts);

    let run = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["coder", &plan, "--round", "1"],
    );
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(text_of(&run.stdout), "");
    assert!(
        text_of(&run.stderr).contains(&format!("wb accept {}", plan)),
        "{}",
        text_of(&run.stderr)
    );

    // The person's word again.
    next_second();
    plan_accept_again_of(&bench, &plan);
    ok(&prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["coder", &plan, "--round", "1"],
    ));
    ok(&bench.start(&["start", "coder", &plan]));
    assert_eq!(bench.calls().iter().filter(|call| *call == "start").count(), starts + 1);
}

#[test]
fn test_WB_JOB_39_remove_is_refused_while_this_machine_keeps_a_view_of_the_plan_with_work_not_taken_back() {
    let bench = bench();
    let plan = plan_add(&bench, &["add", "54", "-m", "Brakes: the front one."]);
    kept_with_a_commit_of(&bench, &plan);
    // The branch of 54 is on the default branch: only the kept view holds work.
    git(
        &bench.repo.path,
        &["update-ref", "refs/heads/main", "refs/heads/plan-54"],
    );
    git(
        &bench.repo.path,
        &["update-ref", "refs/remotes/origin/main", "refs/heads/plan-54"],
    );
    let before = bench.git_text(&["rev-parse", &format!("refs/watchbill/plans/{}", plan)]);

    let run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["plan", "remove", &plan])
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &bench.state.path)
        .output()
        .unwrap();

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("keeps 1 view of it with work not taken back"), "{}", err);
    assert!(!err.contains("the branch"), "{}", err);
    assert_eq!(
        bench.git_text(&["rev-parse", &format!("refs/watchbill/plans/{}", plan)]),
        before
    );
}

#[test]
fn test_WB_PROMPT_73_the_planner_s_posted_stamp_holds_the_sha256_of_the_issue_s_text_before_the_parts() {
    if !sandbox("test_WB_PROMPT_73") {
        return;
    }
    let bench = bench();
    let issue = "Brakes: the front one.\n";
    fs::write(bench.at("text-54"), issue).unwrap();

    ok(&bench.start(&["start", "planner", "54"]));

    let posted = bench.posted();
    assert_eq!(line_of(&posted, "issue_text"), Some(sha256(issue)), "{}", posted);
    let names: Vec<&str> = posted.lines().map(|line| line.split(':').next().unwrap()).collect();
    let at = names.iter().position(|name| *name == "issue_text").unwrap();
    let level = names.iter().position(|name| *name == "level").unwrap();
    let part = names.iter().position(|name| *name == "part").unwrap();
    assert!(level < at && at < part, "{}", posted);
}

#[test]
fn test_WB_ROLE_104_the_planner_s_prompt_as_handed_out_names_the_issue_s_file_and_no_program_of_the_tracker() {
    let bench = bench();
    let run = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["planner", "54", "--runner", "stand-in", "--round", "1"],
    );
    ok(&run);
    let prompt = text_of(&run.stdout);
    assert!(prompt.contains(".watchbill/issue/54.md"), "{}", prompt);
    let words: Vec<&str> = prompt.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    assert!(!prompt.contains("address.sh") && !words.contains(&"gh"), "{}", prompt);
}

#[test]
fn test_WB_ANSWER_238_a_failing_issue_text_is_refused_as_a_limit_naming_it() {
    // Since #659 `issue_comment_bodies` is not run for the planner (WB-ANSWER-236): its case is gone.
    {
        let (status, named) = ("text.status", "issue_text");
        let bench = on_99();
        fs::write(bench.at(status), "1\n").unwrap();
        let run = bench.start_by(&pass_through(&bench), &["start", "planner", "99"]);
        refused_before_posting(&bench, &run, &[named]);
    }
}

#[test]
fn test_WB_ANSWER_238_without_issue_text_the_planner_is_refused_naming_it() {
    // Since #659 `issue_comment_bodies` is not run for the planner (WB-ANSWER-236): its case is gone.
    {
        let key = "issue_text";
        let bench = on_99();
        without_line(&bench, key);
        let run = bench.start_by(&pass_through(&bench), &["start", "planner", "99"]);
        refused_before_posting(&bench, &run, &[key]);
    }
}

#[test]
fn test_WB_ANSWER_239_more_than_1_mib_from_issue_text_is_refused_naming_it() {
    // Since #659 `issue_comment_bodies` is not run for the planner (WB-ANSWER-236): its case is gone.
    {
        let (file, named) = ("text-99", "issue_text");
        let bench = on_99();
        fs::write(bench.at(file), "a".repeat(1024 * 1024 + 1)).unwrap();
        let run = bench.start_by(&pass_through(&bench), &["start", "planner", "99"]);
        refused_before_posting(&bench, &run, &[named, "1 MiB"]);
    }
}

#[test]
fn test_WB_BUILD_143_a_head_that_holds_watchbill_issue_is_refused_naming_it() {
    let bench = on_99();
    commit_file(&bench, ".watchbill/issue/99.md", "planted\n");
    let run = bench.start_by(&pass_through(&bench), &["start", "planner", "99"]);
    refused_before_posting(&bench, &run, &[".watchbill/issue"]);
}

#[test]
fn test_WB_BUILD_141_a_file_with_no_question_or_none_new_posts_nothing_after_the_session() {
    if !sandbox("test_WB_BUILD_141") {
        return;
    }
    let bench = bench();
    let none = TWO_QUESTIONS.split_once("questions:\n").unwrap().0.to_string() + "questions: []\n";
    planner_writes(&bench, &none);
    ok(&bench.start(&["start", "planner", "54"]));
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
    assert!(bench.posted().starts_with("[stamp] planner"), "{}", bench.posted());

    let bench = crate::bench();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &["[questions] 54 q1 q2\n\nq1: Which brake does the issue mean?\nq2: Is a test of the timing asked for?\n"],
    );
    planner_writes(&bench, TWO_QUESTIONS);
    ok(&bench.start(&["start", "planner", "54"]));
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
    // The questions on the ref were found to be all of them: the tracker is not read for them (#238).
    let calls = bench.calls();
    let start = calls.iter().position(|call| call == "start").unwrap();
    assert!(
        !calls[start..].iter().any(|call| call == "comments issue 54"),
        "{:?}",
        calls
    );
}

// ---- WB-CMD-421 (WB-BUILD-202 before #733): after a planner round, the next step as hint lines in git's form, naming no checkout ----

/// The hint of a planner round whose plan's file of 54 holds questions.
const ANSWER_HINT: &str = "  (use \"wb answer 54\" to answer them, then \"wb start planner 54\" to plan again)";

/// The hint of a planner round whose plan's file of 54 holds none.
const ACCEPT_HINT: &str = "  (use \"wb accept 54\" to accept the plan)";

/// The plan's file of 54 as a planner writes it with no question.
fn no_questions() -> String {
    TWO_QUESTIONS.split_once("questions:\n").unwrap().0.to_string() + "questions: []\n"
}

/// The hint lines a start said, on either stream, in git's form: each line that starts with `(use "` after its spaces.
/// None of them names a checkout, and nothing the start said names `git switch` or `git checkout`.
fn hints_of(run: &Output) -> Vec<String> {
    let all = format!("{}{}", text_of(&run.stdout), text_of(&run.stderr));
    let hints: Vec<String> = all
        .lines()
        .filter(|line| line.trim_start().starts_with("(use \""))
        .map(str::to_string)
        .collect();
    for hint in &hints {
        let lower = hint.to_lowercase();
        assert!(
            !lower.contains("check out") && !lower.contains("checkout") && !lower.contains("switch"),
            "a hint names a checkout: {}",
            hint
        );
    }
    assert!(
        !all.contains("git switch") && !all.contains("git checkout"),
        "a checkout is named: {}",
        all
    );
    hints
}

#[test]
fn test_WB_CMD_421_after_a_planner_round_whose_file_holds_questions_the_hint_names_wb_answer_and_wb_start_planner() {
    if !sandbox("test_WB_CMD_421") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, TWO_QUESTIONS);
    let run = bench.start(&["start", "planner", "54"]);
    ok(&run);
    assert_eq!(hints_of(&run), [ANSWER_HINT], "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_CMD_421_after_a_planner_round_whose_file_holds_no_question_the_hint_names_wb_accept() {
    if !sandbox("test_WB_CMD_421") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, &no_questions());
    let run = bench.start(&["start", "planner", "54"]);
    ok(&run);
    assert_eq!(hints_of(&run), [ACCEPT_HINT], "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_CMD_421_status_hints_false_in_watchbill_yml_turns_the_hint_of_a_planner_round_off() {
    if !sandbox("test_WB_CMD_421") {
        return;
    }
    // With `status_hints: true` the hint is there; with `false`, none, with questions or without.
    let bench = bench();
    with_line(&bench, "status_hints: true");
    planner_writes(&bench, TWO_QUESTIONS);
    let run = bench.start(&["start", "planner", "54"]);
    ok(&run);
    assert_eq!(hints_of(&run), [ANSWER_HINT], "{}", text_of(&run.stderr));

    for file in [TWO_QUESTIONS.to_string(), no_questions()] {
        let bench = self::bench();
        with_line(&bench, "status_hints: false");
        planner_writes(&bench, &file);
        let run = bench.start(&["start", "planner", "54"]);
        ok(&run);
        assert!(hints_of(&run).is_empty(), "{}", text_of(&run.stderr));
        // The file still came back onto the plan's ref.
        assert_eq!(file_of_ref(&bench, "54").as_deref(), Some(file.as_str()));
    }
}

#[test]
fn test_WB_CMD_421_with_q_a_planner_round_prints_no_hint() {
    if !sandbox("test_WB_CMD_421") {
        return;
    }
    // Without -q the hint is there; with -q or --quiet, none, with questions or without.
    let bench = bench();
    planner_writes(&bench, &no_questions());
    let run = bench.start(&["start", "planner", "54"]);
    ok(&run);
    assert_eq!(hints_of(&run), [ACCEPT_HINT], "{}", text_of(&run.stderr));

    for (file, quiet) in [
        (TWO_QUESTIONS.to_string(), "-q"),
        (no_questions(), "-q"),
        (no_questions(), "--quiet"),
    ] {
        let bench = self::bench();
        planner_writes(&bench, &file);
        let run = bench.start(&["start", "planner", "54", quiet]);
        ok(&run);
        assert!(hints_of(&run).is_empty(), "{}: {}", quiet, text_of(&run.stderr));
        assert_eq!(file_of_ref(&bench, "54").as_deref(), Some(file.as_str()));
    }
}

#[test]
fn test_WB_CMD_421_a_take_back_of_a_planner_s_file_gives_the_hint_too() {
    // The planner's file of a kept view comes back onto the plan's ref by `--take-back` (#404): the next step is named,
    // as `wb status` names it. A take-back posts no questions commit (#606), so where the file holds questions there is
    // nothing for `wb answer` yet, and no hint is given (the review of 555e031).
    for (file, hint) in [(no_questions(), Some(ACCEPT_HINT)), (TWO_QUESTIONS.to_string(), None)] {
        let bench = bench();
        let (folder, _) = keep(
            &bench,
            &Keep {
                session: "2026-11-22T100000Z-planner-54",
                role: "planner",
                round: 1,
                commits: &[],
                uncommitted: &[],
                outcome: RAN,
            },
        );
        commit_in(&folder, ".watchbill/plans/54.yml", &file, "The plan's file");
        let run = bench.start(&["start", "planner", "54", "--take-back"]);
        assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
        assert_eq!(file_of_ref(&bench, "54").as_deref(), Some(file.as_str()));
        let hints = hints_of(&run);
        match hint {
            Some(hint) => {
                assert_eq!(hints, [hint], "{}", text_of(&run.stderr));
                // `wb status 54` names the same next step.
                let status = wb_state(&bench, &["status", "54"]);
                let out = text_of(&status.stdout);
                assert!(
                    out.lines()
                        .any(|line| line.starts_with("  (use \"wb accept ") && line.ends_with("to accept the plan)")),
                    "{}",
                    out
                );
                assert!(!out.contains("wb answer"), "{}", out);
            }
            None => assert!(hints.is_empty(), "{}", text_of(&run.stderr)),
        }
    }
}

#[test]
fn test_WB_CMD_421_with_q_a_take_back_of_a_planner_s_file_prints_no_hint() {
    for quiet in ["-q", "--quiet"] {
        let bench = bench();
        let (folder, _) = keep(
            &bench,
            &Keep {
                session: "2026-11-22T100000Z-planner-54",
                role: "planner",
                round: 1,
                commits: &[],
                uncommitted: &[],
                outcome: RAN,
            },
        );
        commit_in(&folder, ".watchbill/plans/54.yml", &no_questions(), "The plan's file");
        let run = bench.start(&["start", "planner", "54", "--take-back", quiet]);
        assert_eq!(code(&run), Some(0), "{}: {}", quiet, text_of(&run.stderr));
        assert_eq!(file_of_ref(&bench, "54").as_deref(), Some(no_questions().as_str()));
        assert!(hints_of(&run).is_empty(), "{}: {}", quiet, text_of(&run.stderr));
    }
}

#[test]
fn test_WB_CMD_421_a_round_that_brings_nothing_new_onto_the_plan_s_ref_prints_no_hint() {
    if !sandbox("test_WB_CMD_421") {
        return;
    }
    // The first round brings the file back and names the next step; a second round that writes the same file brings
    // nothing new onto the plan's ref, and names none.
    let bench = bench();
    planner_writes(&bench, &no_questions());
    let run = bench.start(&["start", "planner", "54"]);
    ok(&run);
    assert_eq!(hints_of(&run), [ACCEPT_HINT], "{}", text_of(&run.stderr));
    let on_ref = bench.git_text(&["rev-parse", "refs/watchbill/plans/54"]);
    // The same file again, committed even where the view holds it as it is.
    bench.session(&format!(
        "cat > .watchbill/plans/54.yml <<'YML'\n{}YML\ngit add -f .watchbill/plans/54.yml && git commit -q --allow-empty -m 'The issue file of 54'\n",
        no_questions()
    ));
    let run = bench.start(&["start", "planner", "54"]);
    ok(&run);
    assert!(hints_of(&run).is_empty(), "{}", text_of(&run.stderr));
    assert_eq!(file_of_ref(&bench, "54").as_deref(), Some(no_questions().as_str()));
    assert_ne!(bench.git_text(&["rev-parse", "refs/watchbill/plans/54"]), on_ref);
}

#[test]
fn test_WB_CMD_421_a_planner_round_that_ends_with_1_for_another_limit_prints_no_hint() {
    if !sandbox("test_WB_CMD_421") {
        return;
    }
    // The session ends with 3: the file comes back onto the plan's ref all the same, the start ends with 1, and the next
    // step is not the accept or the answer the hint would name.
    for file in [no_questions(), TWO_QUESTIONS.to_string()] {
        let bench = bench();
        planner_writes_then(&bench, &file, "exit 3\n");
        let run = bench.start(&["start", "planner", "54"]);
        assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
        assert_eq!(file_of_ref(&bench, "54").as_deref(), Some(file.as_str()));
        assert!(hints_of(&run).is_empty(), "{}", text_of(&run.stderr));
    }
}

/// The messages of the commits of the plan's ref of 54, oldest first: what follows the header of each commit.
fn ref_messages(bench: &Bench) -> Vec<String> {
    ref_messages_of(bench, "54")
}

/// As `ref_messages`, of the ref of `plan` (#521).
fn ref_messages_of(bench: &Bench, plan: &str) -> Vec<String> {
    let commits = bench.git_text(&["rev-list", "--reverse", &format!("refs/watchbill/plans/{}", plan)]);
    commits
        .lines()
        .map(|commit| {
            bench
                .git_text(&["cat-file", "commit", commit])
                .split_once("\n\n")
                .map(|(_, message)| message.to_string())
                .unwrap_or_default()
        })
        // The end of each session, which `wb start` writes since #366, is read by the tests of WB-REVERT-16.
        .filter(|message| !message.starts_with("[end] "))
        .enumerate()
        // The bench's own plan's file, the first commit on the ref since #404, is not one of the session's.
        .filter(|(at, message)| !(*at == 0 && message.starts_with(&format!("[file] {}\n", plan))))
        .map(|(_, message)| message)
        .collect()
}

/// The bare repository the pushes of `origin` go to (`push_beside`).
fn bare_of(bench: &Bench) -> String {
    bench
        .repo
        .path
        .parent()
        .unwrap()
        .join("origin.git")
        .to_str()
        .unwrap()
        .to_string()
}

/// The first line of a message and what follows its header: the form of the copy that is posted.
fn copy_of(message: &str) -> String {
    let (head, body) = message.split_once("\n\n").unwrap_or((message, ""));
    format!("{}\n{}", head.lines().next().unwrap_or(""), body)
}

#[test]
fn test_WB_ANSWER_21_the_planner_s_questions_are_a_commit_on_the_job_s_ref_after_its_stamp_signed_and_pushed() {
    if !sandbox("test_WB_ANSWER_21") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, TWO_QUESTIONS);

    ok(&bench.start(&["start", "planner", "54"]));

    // The stamp, then the plan's file the round wrote (#404), then its questions.
    let messages = ref_messages(&bench);
    assert_eq!(messages.len(), 3, "{:?}", messages);
    assert!(messages[0].starts_with("[stamp] planner round 1\n"), "{}", messages[0]);
    assert!(messages[1].starts_with("[file] 54\n"), "{}", messages[1]);
    assert!(
        messages[2].starts_with("[questions] 54 q1 q2\nplan: 54\njob: none\nbase: "),
        "{}",
        messages[2]
    );
    assert_eq!(copy_of(&messages[2]), TWO_POSTED);
    // Changed by #415: the end of the session is written last, after its questions or answers, so their commit is the
    // one before the end on the ref.
    let tip = bench
        .git_text(&["rev-parse", "refs/watchbill/plans/54^"])
        .trim()
        .to_string();
    assert!(bench.git_text(&["cat-file", "commit", &tip]).contains("\ngpgsig "));
    assert_eq!(
        bench.git_text(&["rev-parse", &format!("{}^{{tree}}", tip)]),
        bench.git_text(&["rev-parse", &format!("{}^^{{tree}}", tip)])
    );
    // Pushed to origin with the stamp; since #659 no copy is posted (WB-ANSWER-240).
    assert_eq!(
        bench
            .git_text(&["--git-dir", &bare_of(&bench), "rev-parse", "refs/watchbill/plans/54^"])
            .trim(),
        tip
    );
    assert!(!bench.posted().contains("[questions]"), "{}", bench.posted());
    // `wb status` shows them open from the ref, and runs no `issue_comments` for the issue.
    let before = called(&bench, "comments");
    let run = wb(&bench.repo.path, &["status", "54"], "");
    assert!(
        text_of(&run.stdout).contains("questions open: 54.q1, 54.q2\n"),
        "{}{}",
        text_of(&run.stdout),
        text_of(&run.stderr)
    );
    assert_eq!(called(&bench, "comments"), before, "{:?}", bench.calls());
}

#[test]
fn test_WB_ANSWER_21_the_questions_of_another_role_are_a_commit_named_for_the_role() {
    if !sandbox("test_WB_ANSWER_21") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "questions", TESTER_QUESTIONS, 0);

    ok(&bench.start(&["start", "tester", "54"]));

    let messages = ref_messages(&bench);
    assert_eq!(messages.len(), 2, "{:?}", messages);
    assert!(messages[0].starts_with("[stamp] tester round 1\n"), "{}", messages[0]);
    assert!(
        messages[1].starts_with("[questions] 54.tester q1 q2\nplan: 54\n"),
        "{}",
        messages[1]
    );
    assert_eq!(copy_of(&messages[1]), TESTER_POSTED);
}

#[test]
fn test_WB_ANSWER_21_a_session_with_no_new_question_writes_no_commit() {
    if !sandbox("test_WB_ANSWER_21") {
        return;
    }
    let bench = bench();
    bench.session("true\n");

    ok(&bench.start(&["start", "tester", "54"]));

    assert_eq!(ref_messages(&bench).len(), 1);
}

#[test]
fn test_WB_ANSWER_21_a_ref_that_is_not_as_wb_writes_it_at_the_end_of_the_session_holds_back_the_questions_and_says_them(
) {
    if !sandbox("test_WB_ANSWER_21") {
        return;
    }
    let bench = bench();
    // The copy of the stamp is posted by a stand-in that, the first time it runs, puts a commit that no key signed on the
    // job's ref, which breaks it (#327), as it is posted before the session.
    let l = bench.log.path.to_str().unwrap();
    script(
        &bench.at("post.sh"),
        &format!(
            "cat > {l}/posted-$1-$2\necho \"post $1 $2\" >> {l}/calls\nif [ ! -f {l}/planted ]; then\n  tree=$(git rev-parse 'refs/watchbill/plans/54^{{tree}}')\n  commit=$(git -c user.name=x -c user.email=x@example.org commit-tree --no-gpg-sign -p refs/watchbill/plans/54 -m planted \"$tree\")\n  git update-ref refs/watchbill/plans/54 \"$commit\"\n  echo \"$commit\" > {l}/planted\nfi\nexit 0\n"
        ),
    );
    planner_writes(&bench, TWO_QUESTIONS);

    let run = bench.start(&["start", "planner", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        err.contains("is not as wb writes it")
            && err.contains("[questions] 54 q1 q2")
            && err.contains("Which brake does the issue mean?"),
        "{}",
        err
    );
    assert!(
        !ref_messages(&bench)
            .iter()
            .any(|message| message.starts_with("[questions] ")),
        "{:?}",
        ref_messages(&bench)
    );
}

#[test]
fn test_WB_ANSWER_21_questions_too_large_for_a_commit_are_not_written_and_are_said() {
    if !sandbox("test_WB_ANSWER_21") {
        return;
    }
    let bench = bench();
    let long = "x".repeat(60 * 1024);
    let file = TWO_QUESTIONS.replace("the tests check one brake or the other.", &long);
    planner_writes(&bench, &file);

    let run = bench.start(&["start", "planner", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("48 KiB"), "{}", err);
    // The questions are said whole, so that they are not lost with the session's files.
    assert!(
        err.contains("[questions] 54 q1 q2")
            && err.contains("Which brake does the issue mean?")
            && err.contains("Is a test of the timing asked for?"),
        "{}",
        &err[..err.len().min(2000)]
    );
    assert!(err.contains(&"x".repeat(1000)), "the text of the question is not said");
    // The stamp and the plan's file (#404), and no questions.
    let messages = ref_messages(&bench);
    assert_eq!(messages.len(), 2, "{:?}", messages);
    assert!(messages[1].starts_with("[file] 54\n"), "{}", messages[1]);
}

/// Makes the bare repository that `origin` pushes to refuse a commit whose message starts with `[questions]`.
fn refuse_questions_at_origin(bench: &Bench) {
    let hook = Path::new(&bare_of(bench)).join("hooks/pre-receive");
    script(&hook, "while read old new ref; do\n  if git log -1 --format=%B \"$new\" | head -n 1 | grep -q '^\\[questions\\]'; then echo 'no questions here' >&2; exit 1; fi\ndone\nexit 0\n");
}

#[test]
fn test_WB_ANSWER_21_a_questions_commit_that_cannot_be_pushed_says_how_to_get_the_questions_asked() {
    if !sandbox("test_WB_ANSWER_21") {
        return;
    }
    let bench = bench();
    refuse_questions_at_origin(&bench);
    planner_writes(&bench, TWO_QUESTIONS);

    let run = bench.start(&["start", "planner", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    // The questions are said, and what to do.
    assert!(
        err.contains("[questions] 54 q1 q2") && err.contains("Which brake does the issue mean?"),
        "{}",
        err
    );
    let after = err
        .split("push it by hand: `git push origin ")
        .nth(1)
        .unwrap_or_else(|| panic!("no command to push by hand: {}", err));
    let (command, _) = after.split_once('`').unwrap();
    let (commit, full) = command.split_once(':').unwrap();
    assert_eq!(bench.git_text(&["cat-file", "-t", commit]).trim(), "commit", "{}", err);
    assert_eq!(full, "refs/watchbill/plans/54", "{}", err);
    // What it says is true in both setups: where the fetch line of `wb init` is there the push moves the local ref too,
    // and where it is not the person fetches the ref by its name.
    assert!(
        err.contains("once it is pushed, the questions are on the ref and asked"),
        "{}",
        err
    );
    assert!(
        err.contains("`+refs/watchbill/plans/*:refs/watchbill/plans/*`")
            && err.contains("`git fetch origin refs/watchbill/plans/54:refs/watchbill/plans/54`"),
        "{}",
        err
    );
    assert!(
        !err.contains("The local ref is not moved")
            && !err.contains("behind origin")
            && !err.contains("refused as not a fast-forward until"),
        "{}",
        err
    );
    // The message reads right: one full stop, the questions not written said once, and no other role named.
    assert!(!err.contains("..") && !err.contains("not written To"), "{}", err);
    assert_eq!(err.matches("The questions are not written").count(), 1, "{}", err);
    assert!(!err.contains("those of another role"), "{}", err);
    // Nothing more than the stamp and the plan's file (#404) was written on the ref.
    let messages = ref_messages(&bench);
    assert_eq!(messages.len(), 2, "{:?}", messages);
    assert!(messages[1].starts_with("[file] 54\n"), "{}", messages[1]);
    // The bench has the fetch line of `wb init`; the person lets origin take it, and runs the printed push.
    assert!(bench
        .git_text(&["config", "--get-all", "remote.origin.fetch"])
        .contains("+refs/watchbill/plans/*:refs/watchbill/plans/*"));
    fs::remove_file(Path::new(&bare_of(&bench)).join("hooks/pre-receive")).unwrap();
    bench.git_text(&["push", "origin", command]);
    let run = wb(&bench.repo.path, &["status", "54"], "");
    assert!(
        text_of(&run.stdout).contains("questions open: 54.q1, 54.q2\n"),
        "{}{}",
        text_of(&run.stdout),
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_ANSWER_21_a_role_s_questions_commit_that_cannot_be_pushed_is_left_to_push_by_hand_with_no_end_after_it() {
    // The second look at #635 (new finding 1): the tester's questions go through `post_written`, not the planner's path,
    // and the push it prints must still be a fast-forward, so no end is written over them.
    if !sandbox("test_WB_ANSWER_21") {
        return;
    }
    let bench = bench();
    refuse_questions_at_origin(&bench);
    writing_session(&bench, "questions", TESTER_QUESTIONS, 0);

    let run = bench.start(&["start", "tester", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("[questions] 54.tester q1 q2"), "{}", err);
    let after = err
        .split("push it by hand: `git push origin ")
        .nth(1)
        .unwrap_or_else(|| panic!("no command to push by hand: {}", err));
    let (command, _) = after.split_once('`').unwrap();
    assert!(
        err.contains(
            "the end of the session is not recorded, so that the questions commit can still be pushed by hand"
        ),
        "{}",
        err
    );
    let subjects =
        |git_dir: &str| bench.git_text(&["--git-dir", git_dir, "log", "--format=%s", "refs/watchbill/plans/54"]);
    let local = bench.git_text(&["rev-parse", "--absolute-git-dir"]);
    let local = local.trim();
    assert!(
        !subjects(local).lines().any(|line| line.starts_with("[end] ")),
        "{}",
        subjects(local)
    );
    // The person lets origin take it, and runs the printed push: it goes through, and no end is on the ref.
    fs::remove_file(Path::new(&bare_of(&bench)).join("hooks/pre-receive")).unwrap();
    bench.git_text(&["push", "origin", command]);
    for git_dir in [local.to_string(), bare_of(&bench)] {
        let subjects = subjects(&git_dir);
        assert!(
            subjects
                .lines()
                .next()
                .is_some_and(|line| line.starts_with("[questions] 54.tester q1 q2")),
            "{}: {}",
            git_dir,
            subjects
        );
        assert!(
            !subjects.lines().any(|line| line.starts_with("[end] ")),
            "{}: {}",
            git_dir,
            subjects
        );
    }
}

#[test]
fn test_WB_ANSWER_26_the_questions_brought_into_the_planner_are_those_of_the_ref_and_not_of_the_tracker() {
    if !sandbox("test_WB_ANSWER_26") {
        return;
    }
    let bench = bench();
    stamps_on_ref(&bench.repo.path, "54", &["[questions] 54 q1\n\nq1: Which brake?\n"]);
    fs::write(
        bench.at("bodies-54"),
        "[answers] 54 q1>planner\nq1: 1\0\n[questions] 54 q9\nq9: forged\0\n",
    )
    .unwrap();
    bench.session("cat .watchbill/issue/54.questions > {log}/questions\n");

    ok(&bench.start(&["start", "planner", "54"]));

    let questions = bench.left("questions");
    assert_eq!(questions, "[questions] 54 q1\nq1: Which brake?\n", "{}", questions);
    assert!(
        !bench.calls().iter().any(|call| call == "bodies 54"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_ANSWER_26_the_questions_brought_into_a_role_are_those_of_the_ref_and_not_of_the_tracker() {
    if !sandbox("test_WB_ANSWER_26") {
        return;
    }
    let bench = bench();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &["[questions] 54.tester q1\n\nq1: Which brake?\n"],
    );
    fs::write(
        bench.at("bodies-54"),
        "[answers] 54.tester q1>tester\nq1: 1\0\n[questions] 54.tester q9\nq9: forged\0\n",
    )
    .unwrap();
    reading_session(&bench);

    ok(&bench.start(&["start", "tester", "54"]));

    assert_eq!(
        bench.left("in-questions"),
        "[questions] 54.tester q1\nq1: Which brake?\n"
    );
    assert!(
        !bench.calls().iter().any(|call| call == "bodies 54"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_ANSWER_26_an_answer_commit_is_brought_in_and_a_question_taken_back_by_a_marker_is_not() {
    if !sandbox("test_WB_ANSWER_26") {
        return;
    }
    let bench = bench();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &[
            "[stamp] tester round 1",
            "[questions] 54.tester q1\n\nq1: Gone?\n",
            "[revert] tester round 1",
            "[questions] 54.tester q2\n\nq2: Kept?\n",
            "[answers] 54.tester q2>tester\n\nq2: 1\n",
        ],
    );
    reading_session(&bench);

    ok(&bench.start(&["start", "tester", "54"]));

    assert_eq!(
        bench.left("in-questions"),
        "[questions] 54.tester q2\nq2: Kept?\n\n[answers] 54.tester q2>tester\nq2: 1\n"
    );
}

#[test]
fn test_WB_ANSWER_46_wb_answer_suggested_takes_the_suggestions_of_the_questions_the_planner_s_start_posted() {
    if !sandbox("test_WB_ANSWER_46") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, TWO_QUESTIONS);
    // Since #659 the questions the start wrote are its commit on the plan's ref, which `wb answer` reads, and the answers
    // are a commit there too: nothing is posted.
    ok(&bench.start(&["start", "planner", "54"]));

    let run = wb(&bench.repo.path, &["answer", "54", "--suggested"], "");

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let answers = ref_messages(&bench)
        .iter()
        .rev()
        .find(|message| message.starts_with("[answers] "))
        .map(|message| copy_of(message))
        .unwrap_or_default();
    assert!(
        answers.starts_with("[answers] 54 q1>planner q2>planner\n"),
        "{}",
        answers
    );
    assert!(answers.contains("q1: 1\n") && answers.contains("q2: 2"), "{}", answers);
}

#[test]
fn test_WB_VIEW_96_a_path_the_planner_left_uncommitted_beside_its_file_is_not_said_and_does_not_keep_the_view() {
    if !sandbox("test_WB_VIEW_96") {
        return;
    }
    let bench = on_99();
    bench.session(
        "echo lock > Cargo.lock && echo x >> src/brake.c && echo yes > {log}/wrote\n\
         printf 'issue: 99\\n' > .watchbill/plans/99.yml && git add -f .watchbill/plans/99.yml && git commit -q -m 'The issue file of 99'\n",
    );
    let run = bench.start(&["start", "planner", "99"]);
    ok(&run);
    assert_eq!(bench.left("wrote"), "yes\n");
    assert!(
        !text_of(&run.stderr).contains("left uncommitted"),
        "{}",
        text_of(&run.stderr)
    );
    assert!(bench.below("views").is_empty(), "{:?}", bench.below("views"));

    // Its plan's file, left uncommitted, is said, and keeps the view.
    let bench = on_99();
    bench.session("echo lock > Cargo.lock\nprintf 'issue: 99\\n' > .watchbill/plans/99.yml\n");
    let run = bench.start(&["start", "planner", "99"]);
    let err = text_of(&run.stderr);
    assert!(
        err.contains("left uncommitted") && err.contains(".watchbill/plans/99.yml") && !err.contains("Cargo.lock"),
        "{}",
        err
    );
    assert_eq!(bench.below("views").len(), 1, "{:?}", bench.below("views"));
}

#[test]
fn test_WB_VIEW_77_a_commit_of_cargo_lock_by_the_planner_is_refused_at_the_take_back() {
    if !sandbox("test_WB_VIEW_77") {
        return;
    }
    let bench = on_99();
    let before = bench.head();
    bench.session("echo lock > Cargo.lock && git add Cargo.lock && git commit -q -m 'The lock'\n");
    let run = bench.start(&["start", "planner", "99"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("Cargo.lock"), "{}", text_of(&run.stderr));
    assert_eq!(bench.head(), before);
}

// ---- The review of #297: only the comments at the end are cut, and nothing raw leaves the sandbox ----

/// The planner of 99 started with the stand-in for bubblewrap, its session copying the issue's text it was given.
fn text_brought(bench: &Bench, text: &[u8], bodies: &str) -> (Output, Vec<u8>) {
    fs::write(bench.at("text-99"), text).unwrap();
    fs::write(bench.at("bodies-99"), bodies).unwrap();
    bench.session("cat \"$VIEW/.watchbill/issue/99.md\" > {log}/text\n");
    let run = bench.start_by(&pass_through(bench), &["start", "planner", "99"]);
    let brought = fs::read(bench.at("text")).unwrap_or_default();
    (run, brought)
}

#[test]
fn test_WB_BUILD_144_the_issue_s_text_arrives_whole_byte_for_byte_whatever_the_comments() {
    // The cases of the second look at #297: comments that end the text, are pieces of it, or are all of it, and an
    // issue whose last lines look like a tracker's.
    let cases: [(&str, &[u8], &str); 7] = [
        ("A", b"Release the brake. Never", "Never\0"),
        ("B", b"Do not delete the log.", "log\0"),
        ("C", b"Do not delete the log.", "Do not\0delete the log.\0"),
        ("D", b"Do not delete the log.", "Do not delete the log.\0"),
        ("E", b"Do it.\nlevel:\tASIL-D\nnote:\tnever on Fridays\n", "ok\0"),
        ("F", b"Build it:\n```\nmake\n```\n", "ok\0"),
        ("bytes", b"Line one.\r\n\xff\xfe not UTF-8 --\n", "--\0Line one.\0"),
    ];
    for (case, text, bodies) in cases {
        let bench = on_99();
        let (run, brought) = text_brought(&bench, text, bodies);
        assert!(bench.started(), "{}: {}", case, text_of(&run.stderr));
        assert_eq!(brought, text.to_vec(), "{}", case);
        assert_eq!(
            line_of(&bench.left("posted-issue-99"), "issue_text"),
            Some(sha256_bytes(text)),
            "{}",
            case
        );
    }
}

/// The SHA-256 of bytes, by `sha256sum`.
fn sha256_bytes(bytes: &[u8]) -> String {
    let mut child = Command::new("sha256sum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    text_of(&out.stdout).split_whitespace().next().unwrap().to_string()
}

#[test]
fn test_WB_BUILD_147_without_issue_text_the_planner_is_refused_naming_it_and_wb_upgrade() {
    let bench = on_99();
    without_line(&bench, "issue_text");
    let run = bench.start_by(&pass_through(&bench), &["start", "planner", "99"]);
    refused_before_posting(
        &bench,
        &run,
        &["`issue_text`", "`wb upgrade` adds the line `issue_text`"],
    );
}

/// The plan's file of 54 with one question whose line holds `odd`, as YAML writes it in double quotes.
fn odd_question(odd: &str) -> String {
    TWO_QUESTIONS.split_once("questions:\n").unwrap().0.to_string()
        + &format!("questions:\n  - \"54.q1: Which {} brake?\"\n", odd)
}

#[test]
fn test_WB_BUILD_145_a_question_with_an_escape_or_a_bidi_control_is_not_posted_and_is_said_escaped() {
    if !sandbox("test_WB_BUILD_145") {
        return;
    }
    for (odd, raw, escaped) in [
        ("\\e]0;pwned\\a", '\u{1b}', "\\u{1b}"),
        ("\\u202E", '\u{202e}', "\\u{202e}"),
    ] {
        let bench = bench();
        planner_writes(&bench, &odd_question(odd));
        let run = bench.start(&["start", "planner", "54"]);
        assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
        let err = text_of(&run.stderr);
        assert!(
            err.contains("limit:") && err.contains("not written") && err.contains(escaped),
            "{}",
            err
        );
        assert!(!err.contains(raw), "{:?}", err);
        assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
        assert!(!bench.posted().contains(raw), "{:?}", bench.posted());
    }
}

#[test]
fn test_WB_BUILD_146_the_questions_are_read_from_the_commit_taken_back_not_the_working_tree() {
    let bench = bench();
    put(&bench.repo.path, ".watchbill/plans/54.yml", TWO_QUESTIONS);
    // The file is not on the branch since #404: the commit is the one the session made, taken by name.
    git(&bench.repo.path, &["add", "-f", "--", ".watchbill/plans/54.yml"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "The issue file of 54"]);
    let commit = bench.head();
    // The checkout's working tree holds the older file, with no question.
    git(&bench.repo.path, &["reset", "-q", "--hard", "HEAD~1"]);
    put(&bench.repo.path, ".watchbill/plans/54.yml", ISSUE_54);
    let mut err = Vec::new();
    // The questions are written as a commit on the plan's ref (#238), signed as a start signs.
    let signing = watchbill::stamps::ready(&bench.root()).expect("the bench signs as the starter");

    // Since #404 the questions are read from the bytes the round writes on the plan's ref: those of the commit.
    let bytes = bench.git_text(&["cat-file", "blob", &format!("{}:.watchbill/plans/54.yml", commit)]);
    let posted = watchbill::brought::post_questions(
        "wb start planner",
        &bench.root(),
        "54",
        bytes.as_bytes(),
        &signing,
        &mut err,
    );

    assert_eq!(posted, Ok(()), "{}", text_of(&err));
    // Since #659 the questions are their commit on the plan's ref alone, and nothing is posted.
    assert_eq!(posts_on_54(&bench), 0, "{:?}", bench.calls());
    let messages = ref_messages(&bench);
    assert_eq!(
        messages.last().map(|message| copy_of(message)),
        Some(TWO_POSTED.to_string()),
        "{:?}",
        messages
    );
}

// ---- #296: a take-back goes onto the stamp's branch, never onto the branch checked out ----

/// The bench with `main` checked out, where no branch of issue 7 is; its ref is there, which a start needs (#766).
fn on_main() -> Bench {
    let bench = bench();
    issue_ref(&bench.repo.path, "7");
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    bench
}

/// A planner of 7 that commits its plan's file in the view and notes the view's branch: in bubblewrap the
/// session is in the view, and under the stand-in `pass_through` the view is `$VIEW`. `before` runs first, in the
/// checkout under the stand-in.
fn planner_7(bench: &Bench, before: &str) {
    bench.session(&format!(
        "{}cd \"${{VIEW:-.}}\" && git symbolic-ref HEAD > {{log}}/branch && printf 'issue: 7\\n' > .watchbill/plans/7.yml && git add -f .watchbill/plans/7.yml && git -c commit.gpgsign=false commit -q -m 'The issue file of 7'\n",
        before
    ));
}

/// What `git status` says of the checkout, ignored files too: the index and the working tree.
fn tree_of(bench: &Bench) -> String {
    bench.git_text(&["status", "--porcelain=v1", "--ignored", "--untracked-files=all"])
}

/// A coder of 54 that commits a change of the code in the view and notes the view's branch, as `planner_7` does: since
/// #404 the planner's file goes on the plan's ref and nothing of it on a branch, so the take-back onto the stamp's branch
/// (#296) is that of a role whose commits come back. `before` runs first, in the checkout under the stand-in.
fn coder_54(bench: &Bench, before: &str) {
    bench.session(&format!(
        "{}cd \"${{VIEW:-.}}\" && git symbolic-ref HEAD > {{log}}/branch && echo 'int brake(void) {{ return 3; }}' > src/brake.c && git add src/brake.c && git -c commit.gpgsign=false commit -q -m 'The brake'\n",
        before
    ));
}

/// The bench with `main` checked out and no branch of 54: its plan's file is on its ref (#404), and nothing on a branch.
/// No role but the planner finds a branch by the pattern where none is there (WB-PROMPT-49): these starts give `--branch`.
fn on_main_with_no_54() -> Bench {
    let bench = on_main();
    git(&bench.repo.path, &["branch", "-D", "-q", "plan-54"]);
    bench
}

#[test]
fn test_WB_VIEW_110_with_main_checked_out_the_commits_taken_back_make_the_issue_s_branch_and_main_is_not_moved() {
    let bench = on_main_with_no_54();
    let main = bench.head();
    let tree = tree_of(&bench);
    coder_54(&bench, "");

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54", "--branch", "plan-54"]);

    ok(&run);
    assert_eq!(
        bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(),
        "The brake"
    );
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), main);
    assert_eq!(
        bench.git_text(&["show", "plan-54:src/brake.c"]),
        "int brake(void) { return 3; }\n"
    );
    assert_eq!(bench.head(), main);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/main");
    assert_eq!(tree_of(&bench), tree);
    assert!(
        text_of(&run.stderr).contains("git push origin plan-54"),
        "{}",
        text_of(&run.stderr)
    );

    // The planner's file is on the plan's ref (#404), and the plan is planned. The round makes the branch where it is
    // not there, at the commit it was started from, with nothing on it (the review of #548).
    // `wb status` reads the issue's title by `issue_address` as `HEAD` has it: the bench's stand-in prints one (#295).
    let bench = on_main();
    let main = bench.head();
    let tree = tree_of(&bench);
    planner_7(&bench, "");
    let run = bench.start_by(&pass_through(&bench), &["start", "planner", "7"]);
    ok(&run);
    planner_file_on_ref(&bench, "7", &main, "issue: 7\n");
    assert_eq!(bench.git_text(&["rev-parse", "plan-7"]).trim(), main);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/main");
    assert_eq!(tree_of(&bench), tree);
    assert!(
        !text_of(&run.stderr).contains("git push origin"),
        "{}",
        text_of(&run.stderr)
    );
    let status = wb_state(&bench, &["status", "7"]);
    let out = text_of(&status.stdout);
    assert!(
        out.contains("  planned") && !out.contains("Plans in the flow"),
        "{}{}",
        out,
        text_of(&status.stderr)
    );
}

#[test]
fn test_WB_VIEW_110_in_bubblewrap_with_main_checked_out_the_commits_taken_back_make_the_issue_s_branch() {
    if !sandbox("test_WB_VIEW_110") {
        return;
    }
    let bench = on_main_with_no_54();
    let main = bench.head();
    coder_54(&bench, "");

    let run = bench.start(&["start", "coder", "54", "--branch", "plan-54"]);

    ok(&run);
    assert_eq!(
        bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(),
        "The brake"
    );
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), main);
    assert_eq!(bench.head(), main);
    assert_eq!(bench.left("branch"), "refs/heads/plan-54\n");

    // The planner in bubblewrap: its file on the plan's ref (#404), and the branch made at main with nothing on it (the
    // review of #548).
    let bench = on_main();
    let main = bench.head();
    planner_7(&bench, "");
    ok(&bench.start(&["start", "planner", "7"]));
    planner_file_on_ref(&bench, "7", &main, "issue: 7\n");
    assert_eq!(bench.git_text(&["rev-parse", "plan-7"]).trim(), main);
    assert_eq!(bench.head(), main);
    assert_eq!(bench.left("branch"), "refs/heads/plan-7\n");
}

#[test]
fn test_WB_VIEW_111_with_the_issue_s_branch_there_and_main_checked_out_the_commit_lands_on_it_and_the_checkout_is_untouched(
) {
    // The branch is there, at the checkout's HEAD; the checkout is on main (#298).
    let bench = on_main();
    let main = bench.head();
    assert_eq!(bench.git_text(&["rev-parse", "plan-54"]).trim(), main);
    put(&bench.repo.path, "build/out.o", "ignored\n");
    fs::write(bench.repo.path.join(".git/info/exclude"), "build/out.o\n").unwrap();
    let tree = tree_of(&bench);
    coder_54(&bench, "");

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    ok(&run);
    assert_eq!(bench.git_text(&["log", "-1", "--format=%s", "plan-54"]), "The brake\n");
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), main);
    assert_eq!(bench.head(), main);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/main");
    assert_eq!(tree_of(&bench), tree);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 1; }\n"
    );
    let err = text_of(&run.stderr);
    assert!(
        err.lines()
            .any(|line| line.contains("plan-54") && line.contains("not checked out")),
        "{}",
        err
    );
}

#[test]
fn test_WB_VIEW_112_with_the_issue_s_branch_checked_out_the_commit_comes_by_a_fast_forward_of_the_checkout() {
    let bench = bench();
    let before = bench.head();
    coder_54(&bench, "");

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    ok(&run);
    assert_eq!(subjects(&bench, 1), vec!["The brake"]);
    assert_eq!(bench.git_text(&["rev-parse", "HEAD~1"]).trim(), before);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/plan-54");
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 3; }\n"
    );
    assert_eq!(bench.git_text(&["rev-parse", "main"]).trim(), before);
    assert!(
        !text_of(&run.stderr).contains("not checked out"),
        "{}",
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_VIEW_113_a_branch_made_or_moved_between_the_start_and_the_take_back_is_refused_and_nothing_is_moved() {
    // Made while the session runs, where it was not there when the view was made.
    let bench = on_main_with_no_54();
    let main = bench.head();
    coder_54(&bench, "git branch plan-54 HEAD~1 && ");
    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54", "--branch", "plan-54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        labelled_line(&err, "wb start coder", "limit").is_some_and(|line| line.contains("plan-54")),
        "{}",
        err
    );
    assert_eq!(
        bench.git_text(&["rev-parse", "plan-54"]),
        bench.git_text(&["rev-parse", "main~1"])
    );
    assert_eq!(bench.head(), main);
    assert_eq!(bench.below("views").len(), 1, "the view is kept");

    // Moved while the session runs.
    let bench = on_main();
    let main = bench.head();
    coder_54(&bench, "git branch -f plan-54 HEAD~1 && ");
    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        labelled_line(&err, "wb start coder", "limit")
            .is_some_and(|line| line.contains("plan-54") && line.contains("moved")),
        "{}",
        err
    );
    assert_eq!(
        bench.git_text(&["rev-parse", "plan-54"]),
        bench.git_text(&["rev-parse", "main~1"])
    );
    assert_eq!(bench.head(), main);
    assert_eq!(bench.below("views").len(), 1, "the view is kept");

    // Deleted while the session runs.
    let bench = on_main();
    let main = bench.head();
    coder_54(&bench, "git branch -D plan-54 > /dev/null && ");
    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        labelled_line(&err, "wb start coder", "limit")
            .is_some_and(|line| line.contains("plan-54") && line.contains("deleted")),
        "{}",
        err
    );
    assert!(bench.git_text(&["branch", "--list", "plan-54"]).is_empty());
    assert_eq!(bench.head(), main);
    assert_eq!(bench.below("views").len(), 1, "the view is kept");
}

#[test]
fn test_WB_VIEW_115_the_view_s_branch_has_the_name_of_the_stamp_s_branch() {
    let bench = on_main();
    planner_7(&bench, "");
    ok(&bench.start_by(&pass_through(&bench), &["start", "planner", "7"]));
    assert_eq!(bench.left("branch"), "refs/heads/plan-7\n");
    assert_eq!(
        line_of(&bench.left("posted-issue-7"), "branch").as_deref(),
        Some("plan-7")
    );
}

#[test]
fn test_WB_VIEW_116_a_branch_checked_out_in_another_worktree_is_refused_and_not_moved() {
    let bench = on_main();
    let other = folder_named("worktree");
    let tree = other.path.join("tree");
    git(
        &bench.repo.path,
        &["worktree", "add", "-q", tree.to_str().unwrap(), "plan-54"],
    );
    let before = bench.git_text(&["rev-parse", "plan-54"]);
    coder_54(&bench, "");

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let shown = fs::canonicalize(&tree).unwrap();
    assert!(
        labelled_line(&err, "wb start coder", "limit").is_some_and(|line| line.contains(shown.to_str().unwrap())),
        "{}",
        err
    );
    assert_eq!(bench.git_text(&["rev-parse", "plan-54"]), before);
    assert_eq!(read(&tree.join("src/brake.c")), "int brake(void) { return 1; }\n");
    git(
        &bench.repo.path,
        &["worktree", "remove", "--force", tree.to_str().unwrap()],
    );
}

// ---- #299: wb never asks for a checkout of the plan's branch (WB-BUILD-187 to 189, which replace WB-BUILD-150 to 152) ----

/// A coder of 54 that notes the `src/brake.c` its view holds, then commits a change of it, as `coder_54` does.
fn coder_54_noting(bench: &Bench) {
    bench.session(
        "cd \"${VIEW:-.}\" && cat src/brake.c > {log}/brake && echo 'int brake(void) { return 3; }' > src/brake.c && git add src/brake.c && git -c commit.gpgsign=false commit -q -m 'The brake'\n",
    );
}

#[test]
fn test_WB_BUILD_187_a_checkout_on_another_branch_stops_nothing_and_the_commit_still_goes_onto_the_plan_s_branch() {
    // Changed by #299 from the tests of WB-BUILD-150 and WB-BUILD-151, which it replaces: the guard and
    // `--ignore-branch` are gone, and the start goes on as `--ignore-branch` let it.
    let bench = bench();
    git(&bench.repo.path, &["checkout", "-q", "-b", "other"]);
    // With no guard, the start goes on to the view, where no bubblewrap is: a limit, and no guard.
    let run = start_unsandboxed(&bench, &["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(labelled_line(&err, "wb start coder", "guard").is_none(), "{}", err);
    assert!(
        labelled_line(&err, "wb start coder", "limit").is_some_and(|line| !line.contains("plan-54")),
        "{}",
        err
    );
    assert!(!err.contains("--ignore-branch"), "{}", err);

    // On the plan's branch, or on the default branch, there is no guard either.
    for (branch, words) in [
        ("plan-54", ["start", "coder", "54"]),
        ("main", ["start", "planner", "7"]),
    ] {
        let bench = self::bench();
        // The planner of 7 comes to the checks after that of its plan (#766).
        issue_ref(&bench.repo.path, "7");
        git(&bench.repo.path, &["checkout", "-q", branch]);
        let run = start_unsandboxed(&bench, &words);
        let err = text_of(&run.stderr);
        assert!(
            !err.contains("--ignore-branch") && !err.contains(": guard: "),
            "{}: {}",
            branch,
            err
        );
    }

    let bench = self::bench();
    git(&bench.repo.path, &["checkout", "-q", "-b", "other"]);
    let other = bench.head();
    let tree = tree_of(&bench);
    bench.session("cd \"$VIEW\" && echo 'int brake(void) { return 3; }' > src/brake.c && git add src/brake.c && git -c commit.gpgsign=false commit -q -m 'The brake'\n");
    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);
    ok(&run);
    assert_eq!(
        bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(),
        "The brake"
    );
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), other);
    assert_eq!(bench.head(), other);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/other");
    assert_eq!(tree_of(&bench), tree);
}

#[test]
fn test_WB_BUILD_187_with_main_checked_out_the_view_is_made_from_the_plan_s_branch_ahead_of_it_and_the_start_goes_on() {
    // Changed by #299 from the test of WB-BUILD-152, which it replaces: plan-54 holds a commit that main has not, and
    // the start no longer asks for its checkout. Since #404 that commit is not the plan's file, which is on the plan's
    // ref, but work.
    let bench = bench();
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 2; }\n");
    git(&bench.repo.path, &["commit", "-q", "-a", "-m", "Work on 54"]);
    let work = bench.head();
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    let main = bench.head();
    let tree = tree_of(&bench);
    coder_54_noting(&bench);

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    ok(&run);
    assert!(bench.started(), "{:?}", bench.calls());
    assert_eq!(bench.left("brake"), "int brake(void) { return 2; }\n");
    assert_eq!(
        bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(),
        "The brake"
    );
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), work);
    assert_eq!(bench.head(), main);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/main");
    assert_eq!(tree_of(&bench), tree);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 1; }\n"
    );
    let err = text_of(&run.stderr);
    assert!(
        labelled_line(&err, "wb start coder", "limit").is_none() && !err.contains("Check out"),
        "{}",
        err
    );
}

#[test]
fn test_WB_BUILD_187_where_main_checked_out_has_moved_past_the_plan_s_branch_the_view_is_made_from_the_plan_s_branch() {
    // Changed by #299 from the test of WB-BUILD-152, which it replaces.
    let bench = bench();
    let plan = bench.head();
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    git(&bench.repo.path, &["merge", "-q", "--ff-only", "plan-54"]);
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 4; }\n");
    git(&bench.repo.path, &["commit", "-q", "-a", "-m", "Merged on"]);
    let main = bench.head();
    coder_54_noting(&bench);

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    ok(&run);
    assert_eq!(bench.left("brake"), "int brake(void) { return 1; }\n");
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), plan);
    assert_eq!(bench.head(), main);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 4; }\n"
    );
}

#[test]
fn test_WB_BUILD_187_on_main_with_the_plan_s_branch_there_at_the_same_commit_the_planner_starts() {
    // Changed by #299 from the test of WB-BUILD-150, which it replaces.
    let bench = on_main();
    git(&bench.repo.path, &["branch", "plan-7"]);
    let main = bench.head();
    planner_7(&bench, "");

    let run = bench.start_by(&pass_through(&bench), &["start", "planner", "7"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(
        !err.contains(": guard: ") && !err.contains("--ignore-branch"),
        "{}",
        err
    );
    assert_eq!(bench.left("branch"), "refs/heads/plan-7\n");
    planner_file_on_ref(&bench, "7", &main, "issue: 7\n");
    assert_eq!(bench.head(), main);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/main");
}

#[test]
fn test_WB_BUILD_187_before_the_plan_s_branch_is_there_the_view_is_made_from_the_default_branch_whatever_is_checked_out(
) {
    let bench = on_main_with_no_54();
    let main = bench.head();
    git(&bench.repo.path, &["checkout", "-q", "-b", "other"]);
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 7; }\n");
    git(&bench.repo.path, &["commit", "-q", "-a", "-m", "Other work"]);
    let other = bench.head();
    let tree = tree_of(&bench);
    coder_54_noting(&bench);

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54", "--branch", "plan-54"]);

    ok(&run);
    assert_eq!(bench.left("brake"), "int brake(void) { return 1; }\n");
    assert_eq!(
        bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(),
        "The brake"
    );
    assert_eq!(bench.git_text(&["rev-parse", "plan-54~1"]).trim(), main);
    assert_eq!(bench.head(), other);
    assert_eq!(bench.git_text(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/other");
    assert_eq!(tree_of(&bench), tree);
}

#[test]
fn test_WB_BUILD_187_a_local_change_with_another_branch_checked_out_is_not_in_the_plan_s_work_and_stops_nothing() {
    // The check of local changes (#172) applies only where the plan's branch is checked out: a change under `changes`
    // and one under `reads`, on main, neither stop the start nor reach the view, and they stay as they were.
    let bench = on_main();
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 8; }\n");
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    let tree = tree_of(&bench);
    let main = bench.head();
    coder_54_noting(&bench);

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    ok(&run);
    assert_eq!(bench.left("brake"), "int brake(void) { return 1; }\n");
    assert_eq!(
        bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(),
        "The brake"
    );
    assert_eq!(bench.head(), main);
    assert_eq!(tree_of(&bench), tree);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 8; }\n"
    );
    assert_eq!(line_of(&bench.posted(), "local"), None, "{}", bench.posted());
    let err = text_of(&run.stderr);
    assert!(!err.contains("--ignore-local") && !err.contains(": guard: "), "{}", err);
}

#[test]
fn test_WB_BUILD_187_with_the_plan_s_branch_checked_out_in_another_worktree_the_start_is_refused_naming_it_before_anything_is_posted(
) {
    // The review of #602: the commits of the session could not come back onto a branch checked out in another
    // worktree, and the local changes there are not looked at, so the start stops before the stamp, naming it.
    let bench = on_main();
    let other = folder_named("worktree");
    let tree = other.path.join("tree");
    git(
        &bench.repo.path,
        &["worktree", "add", "-q", tree.to_str().unwrap(), "plan-54"],
    );
    put(&tree, "src/brake.c", "int brake(void) { return 9; }\n");
    let shown = fs::canonicalize(&tree).unwrap();
    let shown = shown.to_str().unwrap();
    let refs = bench.git_text(&["for-each-ref"]);
    let there = git_text_in(
        &tree,
        &["status", "--porcelain=v1", "--ignored", "--untracked-files=all"],
    );
    let here = tree_of(&bench);
    coder_54(&bench, "");

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let line = labelled_line(&err, "wb start coder", "limit").unwrap_or_else(|| panic!("no limit: {}", err));
    assert!(
        line.contains("plan-54") && line.contains(shown) && line.contains("worktree"),
        "{}",
        err
    );
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert!(bench.below("views").is_empty());
    // No stamp: the plan's ref, and every other, is as it was.
    assert_eq!(bench.git_text(&["for-each-ref"]), refs);
    assert_eq!(tree_of(&bench), here);
    assert_eq!(read(&tree.join("src/brake.c")), "int brake(void) { return 9; }\n");
    assert_eq!(
        git_text_in(
            &tree,
            &["status", "--porcelain=v1", "--ignored", "--untracked-files=all"]
        ),
        there
    );

    // A dry run says the block, and writes nothing.
    let run = dry_54(&bench, &[]);
    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    assert!(
        lines_with(&said, "blocked: ")
            .iter()
            .any(|line| line.contains("limit: ") && line.contains("plan-54") && line.contains(shown)),
        "{}",
        said
    );
    assert_eq!(bench.git_text(&["for-each-ref"]), refs);
    assert_eq!(read(&tree.join("src/brake.c")), "int brake(void) { return 9; }\n");
    git(
        &bench.repo.path,
        &["worktree", "remove", "--force", tree.to_str().unwrap()],
    );
}

#[test]
fn test_WB_BUILD_188_with_the_plan_s_branch_checked_out_a_local_change_in_the_way_of_a_take_back_is_refused_naming_it_and_nothing_is_written(
) {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 12; }\n", "Tests");
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 5; }\n");
    let tip = bench.head();
    let refs = bench.git_text(&["for-each-ref"]);
    let tree = tree_of(&bench);
    let back = fs::read_to_string(session.join("back")).ok();

    let run = take_back(&bench, &[]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        labelled_line(&err, "wb start tester", "limit").is_some_and(|line| line.contains("src/brake.c"))
            || err
                .lines()
                .any(|line| line.trim() == "src/brake.c" || line.trim().ends_with(" src/brake.c")),
        "{}",
        err
    );
    assert!(!err.contains("the commits were made"), "{}", err);
    assert_eq!(bench.head(), tip);
    assert_eq!(bench.git_text(&["for-each-ref"]), refs);
    assert_eq!(tree_of(&bench), tree);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 5; }\n"
    );
    assert!(folder.exists());
    assert_eq!(
        fs::read_to_string(session.join("back")).ok(),
        back,
        "nothing is written in the lines of the session"
    );

    // With the local change gone, the take-back moves the working tree with the branch, as git would.
    git(&bench.repo.path, &["checkout", "-q", "--", "src/brake.c"]);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec!["Tests"]);
    assert_eq!(bench.git_text(&["rev-parse", "HEAD~1"]).trim(), tip);
    assert_eq!(
        read(&bench.repo.path.join("src/brake.c")),
        "int brake(void) { return 12; }\n"
    );
    assert_eq!(tree_of(&bench), tree.replace(" M src/brake.c\n", ""));
}

#[test]
fn test_WB_BUILD_189_ignore_branch_is_used_wrongly_naming_299() {
    for words in [
        &["start", "coder", "54", "--ignore-branch"][..],
        &["start", "coder", "54", "-n", "--ignore-branch"][..],
    ] {
        let bench = bench();
        git(&bench.repo.path, &["checkout", "-q", "-b", "other"]);
        let refs = bench.git_text(&["for-each-ref"]);
        let run = start_unsandboxed(&bench, words);
        assert_eq!(code(&run), Some(2), "{:?}: {}", words, text_of(&run.stderr));
        let err = text_of(&run.stderr);
        assert!(
            err.lines()
                .any(|line| line.contains("--ignore-branch") && line.contains("#299")),
            "{:?}: {}",
            words,
            err
        );
        assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
        assert!(bench.below("views").is_empty());
        assert!(bench.below("sessions").is_empty());
        assert_eq!(bench.git_text(&["for-each-ref"]), refs);
    }
}

#[test]
fn test_WB_VIEW_117_a_take_back_onto_a_branch_behind_the_commit_the_view_was_made_from_says_it_is_behind() {
    let bench = bench();
    // A commit after the plan's file, so that the branch set one back still holds it.
    put(&bench.repo.path, "docs/note.txt", "a note\n");
    git(&bench.repo.path, &["add", "--", "docs/note.txt"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "A note"]);
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 13; }\n", "Tests");
    let before = bench.git_text(&["rev-parse", "HEAD~1"]);
    git(&bench.repo.path, &["reset", "-q", "--hard", "HEAD~1"]);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    let line = labelled_line(&err, "wb start tester", "limit").unwrap_or_else(|| panic!("no limit: {}", err));
    assert!(
        line.contains("plan-54") && line.contains("behind") && !line.contains("moved on"),
        "{}",
        err
    );
    assert_eq!(bench.git_text(&["rev-parse", "plan-54"]), before);
    assert!(folder.exists());
}

// ---- #277: a commit taken back is not named again as not taken when its view is kept ----

fn git_text_in(folder: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(folder).output().unwrap();
    text_of(&out.stdout)
}

/// A kept view of the build for 54 with one commit, `A taken commit`, and a path left uncommitted; taken back once.
/// The commit comes onto the branch, and the view is kept for the path.
fn taken_once(bench: &Bench) -> (PathBuf, PathBuf) {
    let (folder, session) = keep(
        bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-54",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/new.c", "int taken;\n", "A taken commit");
    put(&folder, "left.txt", "uncommitted\n");
    let run = bench.start(&["start", "coder", "54", "--take-back"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(subjects(bench, 1), vec!["A taken commit"]);
    assert!(folder.exists());
    (folder, session)
}

#[test]
fn test_WB_VIEW_119_a_take_back_writes_for_each_commit_taken_a_line_took_with_the_view_s_commit_and_the_branch_s() {
    let bench = bench();
    let (folder, session) = taken_once(&bench);
    let back = read(&session.join("back"));
    let from = git_text_in(&folder, &["rev-parse", "HEAD"]);
    let onto = bench.git_text(&["rev-parse", "HEAD"]);
    let took: Vec<&str> = back.lines().filter(|line| line.starts_with("took: ")).collect();
    assert_eq!(took, vec![format!("took: {} {}", from.trim(), onto.trim())], "{}", back);
    // The line `taken:` is as it was.
    assert!(
        back.lines()
            .any(|line| line.starts_with("taken: ") && line.contains("A taken commit")),
        "{}",
        back
    );
}

#[test]
fn test_WB_VIEW_120_a_commit_taken_is_not_named_again_as_not_taken_by_status_the_guard_or_a_take_back() {
    let bench = bench();
    let (folder, _) = taken_once(&bench);
    // #657: `wb clean -n` names what the view holds, as `wb status` did: the path, and no commit.
    let out = text_of(&wb_state(&bench, &["clean", "-n"]).stdout);
    assert_eq!(out, format!("Keeping {}: 1 path uncommitted\n", folder.display()));
    assert!(!out.contains("A taken commit"), "{}", out);
    let err = text_of(&bench.start(&["start", "coder", "54"]).stderr);
    assert!(err.contains("left.txt") && !err.contains("A taken commit"), "{}", err);
    let before = bench.head();
    let run = bench.start(&["start", "coder", "54", "--take-back"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(!err.contains("A taken commit") && !err.contains("moved on"), "{}", err);
    assert_eq!(bench.head(), before);
}

#[test]
fn test_WB_VIEW_121_a_kept_view_whose_commits_were_all_taken_is_named_as_work_left_uncommitted() {
    let bench = bench();
    let (folder, _) = taken_once(&bench);
    // #657: `wb clean -n` says it, as `wb status` did.
    let out = text_of(&wb_state(&bench, &["clean", "-n"]).stdout);
    assert!(
        out.lines()
            .any(|line| line == format!("Keeping {}: 1 path uncommitted", folder.display())),
        "{}",
        out
    );
    let err = text_of(&bench.start(&["start", "coder", "54"]).stderr);
    assert!(
        err.contains("work left uncommitted: left.txt") && !err.contains("\n    uncommitted:"),
        "{}",
        err
    );
}

#[test]
fn test_WB_VIEW_122_a_take_back_of_a_view_with_only_uncommitted_work_left_takes_nothing_and_says_why() {
    let bench = bench();
    let (folder, _) = taken_once(&bench);
    let before = bench.head();
    let run = bench.start(&["start", "coder", "54", "--take-back"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(
        err.contains("every commit of the view was taken before") && err.contains("left.txt"),
        "{}",
        err
    );
    assert_eq!(bench.head(), before);
    assert!(folder.exists());
}

#[test]
fn test_WB_VIEW_123_a_commit_made_in_the_view_after_a_take_back_is_named_and_taken_by_the_next_one_and_the_one_taken_is_not(
) {
    let bench = bench();
    let (folder, _) = taken_once(&bench);
    commit_in(&folder, "tests/test_brake.c", "int second;\n", "A second commit");
    // #657: `wb clean -n` says it, as `wb status` did.
    let out = text_of(&wb_state(&bench, &["clean", "-n"]).stdout);
    assert!(
        out.contains(&format!(
            "Would bring in {}: 1 commit not taken, 1 path uncommitted",
            folder.display()
        )),
        "{}",
        out
    );
    let err = text_of(&bench.start(&["start", "coder", "54"]).stderr);
    assert!(
        err.contains("A second commit") && !err.contains("A taken commit") && !err.contains("work left uncommitted"),
        "{}",
        err
    );
    let run = bench.start(&["start", "coder", "54", "--take-back"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert_eq!(
        subjects(&bench, 2),
        vec!["A second commit", "A taken commit"],
        "{}",
        err
    );
    assert!(!err.contains("moved on") && !err.contains("taken before"), "{}", err);
}

#[test]
fn test_WB_VIEW_120_after_a_take_back_that_took_and_a_later_one_that_failed_the_commit_taken_is_not_named() {
    let bench = bench();
    let (folder, _) = taken_once(&bench);
    // A second commit that changes the path the first one did: the next take-back is refused, as the branch has moved on.
    commit_in(&folder, "src/new.c", "int second;\n", "A second commit");
    let run = bench.start(&["start", "coder", "54", "--take-back"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec!["A taken commit"]);
    // #657: `wb clean -n` says it, as `wb status` did.
    let out = text_of(&wb_state(&bench, &["clean", "-n"]).stdout);
    assert!(out.contains(": 1 commit not taken"), "{}", out);
    let err = text_of(&bench.start(&["start", "coder", "54"]).stderr);
    assert!(
        err.contains("A second commit") && !err.contains("A taken commit"),
        "{}",
        err
    );
}

#[test]
fn test_WB_VIEW_124_a_view_with_no_line_took_lists_every_commit_as_before() {
    let bench = bench();
    let (folder, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-54",
            role: "coder",
            round: 1,
            commits: &["One"],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    assert!(!session.join("back").exists());
    commit_in(&folder, "src/new.c", "int two;\n", "Two");
    // #657: `wb clean -n` says it, as `wb status` did.
    let out = text_of(&wb_state(&bench, &["clean", "-n"]).stdout);
    assert!(out.contains(": 2 commits not taken"), "{}", out);
}

#[test]
fn test_WB_VIEW_121_a_kept_view_that_cannot_be_read_is_not_said_to_hold_only_uncommitted_work() {
    let bench = bench();
    let (folder, _) = taken_once(&bench);
    fifo_for_head(&folder);
    // #657: `wb clean -n` says it, as `wb status` did.
    let run = wb_state_bounded(&bench, &["clean", "-n"], 30).expect("wb clean -n did not end in 30 seconds");
    let out = text_of(&run.stdout);
    let line = out
        .lines()
        .find(|line| line.starts_with(&format!("Keeping {}: not read: ", folder.display())))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(!line.contains("left uncommitted"), "{}", line);
    let run = bench.start(&["start", "coder", "54"]);
    let err = text_of(&run.stderr);
    assert!(
        err.contains("not read: ") && err.contains("uncommitted: left.txt") && !err.contains("work left uncommitted"),
        "{}",
        err
    );
}

// ---- #151: wb pushes the branch and opens the change after a session; the session holds no login ----

/// The bench with `origin` a bare repository of its own, whose hook notes each ref it is given in `pushes` (and what
/// `wb` had said by then, from `err`, in `said-at-push`), and the patterns of the change: `change_of_branch` prints
/// what the test leaves in `open`; `draft_change` notes its call, keeps its standard input in `description`, and
/// leaves 175 in `open`, as a change opened.
fn pushing() -> (Bench, Folder) {
    let bench = bench();
    let origin = folder_named("origin");
    let l = bench.log.path.to_str().unwrap().to_string();
    git(&origin.path, &["init", "-q", "--bare"]);
    script(
        &origin.path.join("hooks").join("post-receive"),
        &format!("cat {l}/err > {l}/said-at-push 2>/dev/null\nwhile read old new ref; do case $ref in refs/watchbill/*) continue;; esac; echo \"$ref $new\" >> {l}/pushes; done\n"),
    );
    git(
        &bench.repo.path,
        &["remote", "set-url", "origin", origin.path.to_str().unwrap()],
    );
    git(
        &bench.repo.path,
        &["config", "remote.origin.pushurl", origin.path.to_str().unwrap()],
    );
    script(
        &bench.at("changes.sh"),
        &format!("echo \"changes $1\" >> {l}/calls\ncat {l}/open 2>/dev/null\nexit 0\n"),
    );
    script(
        &bench.at("draft.sh"),
        &format!("echo \"draft $1\" >> {l}/calls\ncat > {l}/description\necho 175 > {l}/open\nexit $(cat {l}/draft.status 2>/dev/null || echo 0)\n"),
    );
    with_line(&bench, &format!("draft_change: '{}/draft.sh {{branch}}'", l));
    (bench, origin)
}

/// A build's session: a new file committed, and `description` written to the description's file, where given.
fn build_session(bench: &Bench, description: Option<&str>) {
    let write = match description {
        Some(text) => format!(" && printf '%s' '{}' > /run/watchbill/description", text),
        None => String::new(),
    };
    bench.session(&format!(
        "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'{}\n",
        write
    ));
}

/// The refs of the bare `origin`, each as `<ref> <commit>`.
/// The refs of `origin`, but the jobs' refs, where `wb start` pushes the stamp before the session (#236; tests/stamped.rs).
fn refs_of(origin: &Folder) -> String {
    let run = Command::new("git")
        .arg("-C")
        .arg(&origin.path)
        .args(["for-each-ref", "--format=%(refname) %(objectname)"])
        .env_clear()
        .envs(env())
        .output()
        .unwrap();
    text_of(&run.stdout)
        .lines()
        .filter(|line| !line.starts_with("refs/watchbill/"))
        .map(|line| format!("{}\n", line))
        .collect()
}

/// A review stamp on issue 54: since #236 a commit on the plan's ref, and the comment a copy that `wb` never reads. The
/// review ended, so its end follows it, as a round leaves it (#718).
fn review_stamp(bench: &Bench) {
    fs::write(bench.at("comments-issue-54"), "[stamp] reviewer round 1\n").unwrap();
    stamps_on_ref(&bench.repo.path, "54", &["[stamp] reviewer round 1"]);
    end_of_last_stamp(&bench.repo.path, "54");
}

/// How many times a stand-in was called, by the first word of its call.
fn called(bench: &Bench, word: &str) -> usize {
    bench
        .calls()
        .iter()
        .filter(|call| call.split(' ').next() == Some(word))
        .count()
}

#[test]
fn test_WB_PUSH_195_the_description_s_file_is_named_in_the_prompt_lies_outside_the_view_and_is_removed() {
    if !sandbox("test_WB_PUSH_195") {
        return;
    }
    let (bench, _origin) = pushing();
    bench.session(
        "printf '%s' \"$3\" > {log}/prompt\necho 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\nprintf 'Described.\\n' > /run/watchbill/description && git status --porcelain --untracked-files=all > {log}/status\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    assert!(
        bench.left("prompt").contains("/run/watchbill/description"),
        "{}",
        bench.left("prompt")
    );
    // Not in the view's tree: git sees nothing to commit after it is written.
    assert_eq!(bench.left("status"), "");
    // Changed by #658: `wb` opens no change, so the description is said (WB-PUSH-193), and given to no command.
    assert_eq!(bench.left("description"), "");
    assert!(
        text_of(&run.stderr).contains("standard input:\nDescribed.\n"),
        "{}",
        text_of(&run.stderr)
    );
    // The folder `wb` made for it is gone.
    assert!(bench.below("out").is_empty(), "{:?}", bench.below("out"));
}

#[test]
fn test_WB_PUSH_12_a_runner_s_bind_that_holds_a_login_of_the_code_host_is_refused() {
    let bench = bench();
    let good = format!(
        "binds: [{{writable: '{}'}}, '{}', '~/.runner']",
        bench.log.path.display(),
        bench.ro.path.display()
    );
    for bad in [
        "~/.config/gh",
        "~/.config/glab-cli",
        "~/.ssh",
        "~/.git-credentials",
        "~/.config/git/credentials",
        "~/.netrc",
        "~/.config",
    ] {
        let text = read(&bench.organisation()).replace(&good, &format!("binds: ['{}']", bad));
        fs::write(bench.organisation(), &text).unwrap();
        let run = start_unsandboxed(&bench, &["start", "coder", "54"]);
        assert_eq!(code(&run), Some(1), "{}: {}", bad, text_of(&run.stderr));
        let err = text_of(&run.stderr);
        assert!(err.contains("login") && err.contains("code host"), "{}: {}", bad, err);
        assert!(!bench.any_posted() && !bench.started(), "{}: {:?}", bad, bench.calls());
        let back = read(&bench.organisation()).replace(&format!("binds: ['{}']", bad), &good);
        fs::write(bench.organisation(), back).unwrap();
    }
}

/// The login of the code host that a runner's bind `bind` meets, where the environment holds `vars` alone and the
/// person's home is `/home/ada`.
fn login_met(bind: &str, vars: &[(&str, &str)]) -> Option<PathBuf> {
    let vars: Vec<(String, String)> = vars
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    let lookup = move |name: &str| {
        vars.iter()
            .find(|(one, _)| one == name)
            .map(|(_, value)| std::ffi::OsString::from(value))
    };
    watchbill::push::login_of(Path::new(bind), Some(Path::new("/home/ada")), &lookup)
}

#[test]
fn test_WB_PUSH_12_a_bind_of_a_login_below_xdg_config_home_is_refused() {
    let vars = [("XDG_CONFIG_HOME", "/srv/ada/conf")];
    for bad in [
        "/srv/ada/conf/gh",
        "/srv/ada/conf/gh/hosts.yml",
        "/srv/ada/conf/glab-cli",
        "/srv/ada/conf/git/credentials",
        "/srv/ada/conf",
        "/srv/ada",
    ] {
        assert!(login_met(bad, &vars).is_some(), "{} is let through", bad);
    }
    for good in ["/srv/ada/conf/nvim", "/srv/ada/conf/git/config", "/srv/other"] {
        assert_eq!(login_met(good, &vars), None, "{}", good);
    }
    // A folder that is not absolute names nothing.
    assert_eq!(login_met("/srv/ada/conf/gh", &[("XDG_CONFIG_HOME", "conf")]), None);
    // Below the home, as before.
    assert!(login_met("/home/ada/.config/gh", &[]).is_some());
}

#[test]
fn test_WB_PUSH_12_a_bind_of_the_runtime_folder_or_of_a_keyring_in_it_is_refused() {
    let vars = [("XDG_RUNTIME_DIR", "/run/user/1000")];
    for bad in [
        "/run/user/1000",
        "/run/user",
        "/run",
        "/run/user/1000/keyring",
        "/run/user/1000/keyring/ssh",
        "/run/user/1000/gnupg",
        "/run/user/1000/gcr",
        "/run/user/1000/gcr/ssh",
        "/run/user/1000/bus",
    ] {
        assert!(login_met(bad, &vars).is_some(), "{} is let through", bad);
    }
    for good in ["/run/user/1000/podman", "/run/user/1001", "/run/media"] {
        assert_eq!(login_met(good, &vars), None, "{}", good);
    }
}

#[test]
fn test_WB_PUSH_12_a_bind_of_the_folder_of_the_ssh_agent_s_socket_is_refused() {
    let vars = [("SSH_AUTH_SOCK", "/var/agents/ada/agent.4242")];
    for bad in ["/var/agents/ada", "/var/agents/ada/agent.4242", "/var/agents"] {
        assert!(login_met(bad, &vars).is_some(), "{} is let through", bad);
    }
    for good in ["/var/agents/bob", "/var/lib"] {
        assert_eq!(login_met(good, &vars), None, "{}", good);
    }
}

#[test]
fn test_WB_PUSH_18_description_given_to_start_is_used_wrongly() {
    let bench = bench();
    let run = start_unsandboxed(&bench, &["start", "coder", "54", "--description", "/tmp/elsewhere.md"]);
    assert_eq!(code(&run), Some(2), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("--description"),
        "{}",
        text_of(&run.stderr)
    );
    assert!(!bench.any_posted() && !bench.started());
    // Printed only, it is taken as `wb prompt` takes it.
    let run = start_unsandboxed(
        &bench,
        &["start", "coder", "54", "--prompt", "--description", "/tmp/elsewhere.md"],
    );
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stdout).contains("/tmp/elsewhere.md"),
        "{}",
        text_of(&run.stdout)
    );
}

// ---- #153: a session in a view holds no login: wb brings in what it reads and posts what it writes ----

/// The whole comments as `issue_comment_bodies` prints them: each body and a NUL byte, and a line break after it.
fn bodies_of(comments: &[&str]) -> Vec<u8> {
    let mut bodies = Vec::new();
    for comment in comments {
        bodies.extend_from_slice(comment.as_bytes());
        bodies.extend_from_slice(b"\0\n");
    }
    bodies
}

/// A session that copies each file `wb` brought in to the log folder, as `in-<name>`, and notes whether it could
/// write in the folder, and whether the view saw a file of it.
fn reading_session(bench: &Bench) {
    bench.session(
        "for f in issue.text questions change.text change.comments change.diff; do [ -f /run/watchbill/in/$f ] && cat /run/watchbill/in/$f > {log}/in-$f; done\n\
         ( echo x > /run/watchbill/in/planted ) 2>/dev/null && echo wrote > {log}/wrote\n\
         git status --porcelain --untracked-files=all > {log}/status\n",
    );
}

#[test]
fn test_WB_ANSWER_243_every_role_but_the_planner_gets_the_issue_s_text() {
    if !sandbox("test_WB_ANSWER_243") {
        return;
    }
    for role in ["coder", "reviewer", "fixer"] {
        let bench = bench();
        review_stamp(&bench);
        fs::write(bench.at("text-54"), "Brakes: the front one.\n").unwrap();
        reading_session(&bench);
        ok(&bench.start(&["start", role, "54"]));
        assert_eq!(bench.left("in-issue.text"), "Brakes: the front one.\n", "{}", role);
    }
}

#[test]
fn test_WB_ANSWER_243_a_failing_or_missing_issue_text_refuses_the_tester_before_posting() {
    // Since #659 `issue_comment_bodies` is not run for the tester (WB-ANSWER-242): its cases are gone.
    {
        let (status, named) = ("text.status", "issue_text");
        let bench = bench();
        fs::write(bench.at(status), "1\n").unwrap();
        let run = bench.start_by(&pass_through(&bench), &["start", "tester", "54"]);
        refused_before_posting(&bench, &run, &[named]);
    }
    {
        let key = "issue_text";
        let bench = bench();
        without_line(&bench, key);
        let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);
        refused_before_posting(&bench, &run, &[key]);
    }
    let bench = bench();
    fs::write(bench.at("text-54"), "a".repeat(1024 * 1024 + 1)).unwrap();
    let run = bench.start_by(&pass_through(&bench), &["start", "tester", "54"]);
    refused_before_posting(&bench, &run, &["issue_text", "1 MiB"]);
}

#[test]
fn test_WB_PUSH_22_the_review_gets_the_change_s_description_and_the_comments_of_the_review_and_the_fix() {
    if !sandbox("test_WB_PUSH_22") {
        return;
    }
    let bench = bench();
    let comments = [
        "[stamp] reviewer round 1\nrole: reviewer",
        "[reviewer] 54 round 1\n1. must src/brake.c:1 returns 1.",
        "[fixer] 54 round 1\n1. fixed: Fix finding 1 of round 1",
        "[reviewer] 55 round 1\nAnother issue's.",
        "Looks good to me.",
    ];
    fs::write(bench.at("ctext-174"), "Issue 54: the front brake.\n").unwrap();
    fs::write(bench.at("cbodies-174"), bodies_of(&comments)).unwrap();
    reading_session(&bench);

    ok(&bench.start(&["start", "reviewer", "54"]));

    assert_eq!(bench.left("in-change.text"), "Issue 54: the front brake.\n");
    let seen = bench.left("in-change.comments");
    assert!(seen.contains(comments[1]) && seen.contains(comments[2]), "{}", seen);
    for never in ["[stamp]", "Another issue's", "Looks good"] {
        assert!(!seen.contains(never), "{}: {}", never, seen);
    }
    let calls = bench.calls();
    let posted = calls.iter().position(|call| call == "post issue 54").unwrap();
    assert!(
        calls
            .iter()
            .position(|call| call == "ctext 174")
            .is_some_and(|at| at < posted),
        "{:?}",
        calls
    );
    assert!(
        calls
            .iter()
            .position(|call| call == "cbodies 174")
            .is_some_and(|at| at < posted),
        "{:?}",
        calls
    );
}

#[test]
fn test_WB_PUSH_22_a_failing_or_missing_change_text_refuses_the_review_before_posting() {
    let bench = bench();
    fs::write(bench.at("ctext.status"), "1\n").unwrap();
    let run = bench.start_by(&pass_through(&bench), &["start", "reviewer", "54"]);
    refused_before_posting(&bench, &run, &["change_text"]);
    let bench = self::bench();
    fs::write(bench.at("cbodies.status"), "1\n").unwrap();
    let run = bench.start_by(&pass_through(&bench), &["start", "reviewer", "54"]);
    refused_before_posting(&bench, &run, &["change_comment_bodies"]);
    let bench = self::bench();
    without_line(&bench, "change_text");
    let run = bench.start_by(&pass_through(&bench), &["start", "reviewer", "54"]);
    refused_before_posting(&bench, &run, &["change_text", "wb upgrade"]);
}

#[test]
fn test_WB_PUSH_23_the_diff_holds_only_the_paths_of_the_role_s_lists() {
    if !sandbox("test_WB_PUSH_23") {
        return;
    }
    let bench = bench();
    commit_file(&bench, "src/brake.c", "int brake(void) { return 2; }\n");
    commit_file(&bench, "src/secret.c", "the third secret\n");
    reading_session(&bench);

    ok(&bench.start(&["start", "reviewer", "54"]));

    let diff = bench.left("in-change.diff");
    assert!(
        diff.contains("src/brake.c") && diff.contains("+int brake(void) { return 2; }"),
        "{}",
        diff
    );
    for never in ["secret", ".watchbill/plans/54"] {
        assert!(!diff.contains(never), "{}: {}", never, diff);
    }
}

#[test]
fn test_WB_PUSH_24_without_change_text_the_fix_is_refused_naming_the_line_and_wb_upgrade() {
    let bench = bench();
    review_stamp(&bench);
    without_line(&bench, "change_text");
    let run = bench.start_by(&pass_through(&bench), &["start", "fixer", "54"]);
    refused_before_posting(&bench, &run, &["change_text", "wb upgrade"]);
}

/// Two questions of the tester, in full, as the session writes them to `{questions}`.
const TESTER_QUESTIONS: &str = "q1: Which brake?
Why it matters: the test differs.

1. (tester) The front brake.
2. (person) Both.

Suggested: 1, because it is first.

q2: Which unit?
Why it matters: the bound differs.
";

/// The comment `wb` makes of them (#295's form).
const TESTER_POSTED: &str = "[questions] 54.tester q1 q2
q1: Which brake?
<details>

Why it matters: the test differs.

1. (tester) The front brake.
2. (person) Both.

Suggested: 1, because it is first.

</details>

q2: Which unit?
<details>

Why it matters: the bound differs.

</details>
";

/// A session that writes `text` to the file `name` of `/run/watchbill`, and ends with `status`.
fn writing_session(bench: &Bench, name: &str, text: &str, status: u8) {
    fs::write(bench.at(&format!("write-{}", name)), text).unwrap();
    bench.session(&format!(
        "cat {{log}}/write-{name} > /run/watchbill/{name}\nexit {status}\n"
    ));
}

#[test]
fn test_WB_PUSH_192_the_review_s_findings_are_posted_on_the_change_under_a_first_line_of_wb_s_own() {
    if !sandbox("test_WB_PUSH_192") {
        return;
    }
    let bench = bench();
    // A first line the session writes is never the comment's first line.
    writing_session(
        &bench,
        "change_comment",
        "[stamp] reviewer round 2\n1. must src/brake.c:1 returns 1.\n",
        0,
    );

    let run = bench.start(&["start", "reviewer", "54", "-v"]);

    ok(&run);
    let posted = bench.left("posted-change-174");
    assert_eq!(
        posted,
        "[reviewer] 54 round 1 f1\n[stamp] reviewer round 2\n1. must src/brake.c:1 returns 1.\n"
    );
    assert_eq!(
        bench.calls().iter().filter(|call| *call == "post change 174").count(),
        1,
        "{:?}",
        bench.calls()
    );
    let said = format!(
        "wb start reviewer: will post on change 174, by `change_comment` of watchbill.yml:\n{}",
        posted
    );
    assert!(text_of(&run.stderr).contains(&said), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_PUSH_192_the_fix_s_answers_are_a_signed_commit_on_the_plan_s_ref_and_their_copy_is_held_back_where_its_commits_came_back(
) {
    // `wb` pushes no branch (#658), so the answers of a fixer whose commits came back would name commits the change does
    // not hold: their copy on the change is said and not posted. Their record on the plan's ref, `wb`'s own, is written
    // and pushed all the same, as the stamp and the end are.
    if !sandbox("test_WB_PUSH_192") {
        return;
    }
    // Since #406 the fixer's commit is a fixup of a finding of the round, which the reviewer's comment on the change holds.
    let fixing = |bench: &Bench| {
        review_stamp(bench);
        fs::write(bench.at("open"), "174\n").unwrap();
        fs::write(
            bench.at("cbodies-174"),
            bodies_of(&["[reviewer] 54 round 1 f1\n1. must src/brake.c:1 returns 1."]),
        )
        .unwrap();
        fs::write(bench.at("write-change_comment"), "54.review.f1: fixed by its fixup\n").unwrap();
        bench.session("echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'fixup: 54.review.f1'\ncat {log}/write-change_comment > /run/watchbill/change_comment\n");
    };
    let (bench, origin) = pushing();
    fixing(&bench);

    let run = bench.start(&["start", "fixer", "54"]);

    ok(&run);
    assert_eq!(refs_of(&origin), "");
    assert_eq!(bench.left("posted-change-174"), "");
    // The end of the session is written last, after the answers (#415), so their commit is the one before the end.
    let answers = bench
        .git_text(&["rev-parse", "refs/watchbill/plans/54^"])
        .trim()
        .to_string();
    let message = bench.git_text(&["log", "-1", "--format=%B", &answers]);
    assert_eq!(
        message.lines().next(),
        Some("[fixer] 54 round 1"),
        "{}",
        text_of(&run.stderr)
    );
    let local = bench
        .git_text(&["rev-parse", "refs/watchbill/plans/54"])
        .trim()
        .to_string();
    assert!(
        watchbill_refs_of(&origin).contains(&format!("refs/watchbill/plans/54 {}", local)),
        "{}",
        watchbill_refs_of(&origin)
    );
    let err = text_of(&run.stderr);
    assert!(err.contains("is not posted"), "{}", err);
    assert!(
        err.contains(&format!(
            "[fixer] 54 round 1\n54.review.f1: fixed by its fixup\ncommit: {}\n",
            answers
        )),
        "{}",
        err
    );
    assert!(err.contains("git push origin plan-54"), "{}", err);
}

#[test]
fn test_WB_PUSH_192_a_review_that_did_not_end_with_0_posts_no_findings_and_says_them() {
    if !sandbox("test_WB_PUSH_192") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "change_comment", "1. must src/brake.c:1 returns 1.\n", 3);
    let run = bench.start(&["start", "reviewer", "54"]);
    assert_eq!(code(&run), Some(1));
    assert_eq!(bench.left("posted-change-174"), "");
    let err = text_of(&run.stderr);
    assert!(
        err.contains("is not posted")
            && err.contains("did not end with 0")
            && err.contains("1. must src/brake.c:1 returns 1."),
        "{}",
        err
    );
}

const PERSON_NEEDED: &str = "The CRC part of build.rs, the person's step of 3.1, is not there.\n";

#[test]
fn test_WB_ANSWER_244_a_needs_person_is_a_signed_commit_on_the_job_s_ref_after_the_stamp_and_pushed() {
    if !sandbox("test_WB_ANSWER_244") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "needs_person", PERSON_NEEDED, 1);

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1));
    let messages = ref_messages(&bench);
    assert_eq!(messages.len(), 2, "{:?}", messages);
    assert!(messages[0].starts_with("[stamp] coder round 1\n"), "{}", messages[0]);
    assert!(
        messages[1].starts_with("[needs_person] 54.coder\nplan: 54\njob: none\nbase: "),
        "{}",
        messages[1]
    );
    assert_eq!(
        copy_of(&messages[1]),
        format!("[needs_person] 54.coder\n{}", PERSON_NEEDED)
    );
    let tip = bench
        .git_text(&["rev-parse", "refs/watchbill/plans/54"])
        .trim()
        .to_string();
    assert!(bench.git_text(&["cat-file", "commit", &tip]).contains("\ngpgsig "));
    assert_eq!(
        bench.git_text(&["rev-parse", &format!("{}^{{tree}}", tip)]),
        bench.git_text(&["rev-parse", &format!("{}^^{{tree}}", tip)])
    );
    assert_eq!(
        bench
            .git_text(&["--git-dir", &bare_of(&bench), "rev-parse", "refs/watchbill/plans/54"])
            .trim(),
        tip
    );
    // Since #659 no comment of it is posted (WB-ANSWER-244).
    assert!(!bench.posted().contains("[needs_person]"), "{}", bench.posted());
    // `wb status` says it from the ref, and the next stamp of any role ends it (WB-STATUS-122).
    let out = text_of(&wb(&bench.repo.path, &["status", "54"], "").stdout);
    // With no question open the plan still waits for a person (#722, WB-STATUS-394): its line names the round that asked
    // and no next round, and the hint names the role whose step follows the build (WB-STATUS-395).
    assert!(
        out.starts_with("Plans waiting for you:\n\t54  built, needs a person (coder round 1: wb status 54)  "),
        "{}",
        out
    );
    assert!(!out.contains("next: "), "{}", out);
    assert!(!out.contains("coder round 2"), "{}", out);
    assert!(
        out.contains(&format!(
            "\nwaits for: person ({})\n  (use \"wb start reviewer 54\" to go on once a person has acted)\n",
            PERSON_NEEDED.trim_end()
        )),
        "{}",
        out
    );
    assert!(
        out.contains(&format!("\nNeeds a person:\n  {}\n", PERSON_NEEDED.trim_end())),
        "{}",
        out
    );
    stamps_on_ref(&bench.repo.path, "54", &["[stamp] reviewer round 1"]);
    let out = text_of(&wb(&bench.repo.path, &["status", "54"], "").stdout);
    assert!(
        out.starts_with("Plans in the flow:\n\t54  reviewed, next: fixer round 1 (wb start fixer 54)  "),
        "{}",
        out
    );
    assert!(!out.contains("needs a person"), "{}", out);
    assert!(!out.contains("waits for: person"), "{}", out);
    assert!(!out.contains("once a person has acted"), "{}", out);
    assert!(!out.contains("Needs a person:"), "{}", out);
    assert!(!out.contains("coder round 2"), "{}", out);
}

#[test]
fn test_WB_ANSWER_244_the_commit_comes_after_the_questions_commit_of_the_session() {
    if !sandbox("test_WB_ANSWER_244") {
        return;
    }
    let bench = bench();
    bench.session("printf 'q1: Which brake?\\n' > /run/watchbill/questions\nprintf 'The part is not there.\\n' > /run/watchbill/needs_person\n");

    ok(&bench.start(&["start", "tester", "54"]));

    let messages = ref_messages(&bench);
    assert_eq!(messages.len(), 3, "{:?}", messages);
    assert!(messages[1].starts_with("[questions] 54.tester q1\n"), "{}", messages[1]);
    assert!(messages[2].starts_with("[needs_person] 54.tester\n"), "{}", messages[2]);
}

#[test]
fn test_WB_ANSWER_244_the_planner_s_needs_person_is_named_by_the_issue_alone() {
    if !sandbox("test_WB_ANSWER_244") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "needs_person", "The files were not there.\n", 0);

    ok(&bench.start(&["start", "planner", "54"]));

    let messages = ref_messages(&bench);
    assert_eq!(messages.len(), 2, "{:?}", messages);
    assert!(
        messages[1].starts_with("[needs_person] 54\nplan: 54\n"),
        "{}",
        messages[1]
    );
}

#[test]
fn test_WB_ANSWER_244_none_writes_no_commit() {
    if !sandbox("test_WB_ANSWER_244") {
        return;
    }
    for written in ["none\n", "  \n", "`None`.\n"] {
        let bench = crate::bench();
        writing_session(&bench, "needs_person", written, 0);
        ok(&bench.start(&["start", "coder", "54"]));
        assert_eq!(ref_messages(&bench).len(), 1, "{:?}", written);
    }
}

#[test]
fn test_WB_PUSH_28_a_written_file_with_an_unsafe_character_is_refused_and_nothing_of_it_is_posted() {
    if !sandbox("test_WB_PUSH_28") {
        return;
    }
    for name in ["questions", "needs_person", "change_comment"] {
        let bench = bench();
        writing_session(&bench, name, "q1: red \u{1b}[31m here\n", 0);
        let role = if name == "change_comment" { "reviewer" } else { "tester" };
        let run = bench.start(&["start", role, "54"]);
        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(1), "{}: {}", name, err);
        assert!(
            labelled_line(&err, &format!("wb start {}", role), "limit").is_some(),
            "{}: {}",
            name,
            err
        );
        assert!(!err.contains('\u{1b}'), "{}: {:?}", name, err);
        assert_eq!(posts_on_54(&bench), 1, "{}: {:?}", name, bench.calls());
        assert_eq!(bench.left("posted-change-174"), "", "{}", name);
    }
}

#[test]
fn test_WB_PUSH_28_a_written_file_over_64_kib_or_a_link_is_refused() {
    if !sandbox("test_WB_PUSH_28") {
        return;
    }
    let bench = bench();
    bench.session("head -c 65537 /dev/zero | tr '\\0' a > /run/watchbill/needs_person\n");
    let run = bench.start(&["start", "tester", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());

    let bench = self::bench();
    bench.session("ln -s /etc/hostname /run/watchbill/questions\n");
    let run = bench.start(&["start", "tester", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
}

#[test]
fn test_WB_PUSH_28_questions_that_do_not_start_with_their_name_are_refused() {
    if !sandbox("test_WB_PUSH_28") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "questions", "Which brake?\nq1: Which unit?\n", 0);
    let run = bench.start(&["start", "tester", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
}

#[test]
fn test_WB_PUSH_29_the_folder_wb_brings_in_and_the_files_a_session_writes_are_named_in_the_prompt() {
    if !sandbox("test_WB_PUSH_29") {
        return;
    }
    let bench = bench();
    review_stamp(&bench);
    bench.session("printf '%s' \"$3\" > {log}/prompt\n");
    ok(&bench.start(&["start", "reviewer", "54"]));
    let prompt = bench.left("prompt");
    for path in [
        "/run/watchbill/in/issue.text",
        "/run/watchbill/in/change.diff",
        "/run/watchbill/questions",
        "/run/watchbill/change_comment",
        "/run/watchbill/needs_person",
    ] {
        assert!(prompt.contains(path), "{}: {}", path, prompt);
    }
    assert!(
        !prompt.contains("address.sh") && !prompt.contains("server 174"),
        "{}",
        prompt
    );
}

#[test]
fn test_WB_PUSH_30_the_new_placeholders_given_to_start_are_used_wrongly_but_where_it_prints() {
    for option in ["--brought", "--questions", "--change_comment", "--needs_person"] {
        let bench = bench();
        let run = start_unsandboxed(&bench, &["start", "coder", "54", option, "/tmp/elsewhere"]);
        assert_eq!(code(&run), Some(2), "{}: {}", option, text_of(&run.stderr));
        assert!(text_of(&run.stderr).contains(option), "{}", text_of(&run.stderr));
        assert!(!bench.any_posted() && !bench.started());
        let run = start_unsandboxed(&bench, &["start", "coder", "54", "--prompt", option, "/tmp/elsewhere"]);
        assert_eq!(code(&run), Some(0), "{}: {}", option, text_of(&run.stderr));
    }
}

// ---- #153, the review of PR #310 ----

#[test]
fn test_WB_PUSH_23_an_empty_list_of_paths_brings_in_no_diff() {
    if !sandbox("test_WB_PUSH_23") {
        return;
    }
    // No `changes`, and no `reads` of the review: the view is empty, and so is the diff it is handed.
    let file = ISSUE_54
        .replace("changes: [src/brake.c, tests/test_brake.c, src/new.c]", "changes: []")
        .replace("  review: [src/brake.h]\n", "  review: []\n");
    let bench = bench_for(&file);
    commit_file(&bench, "src/brake.c", "int brake(void) { return 2; }\n");
    commit_file(&bench, "src/secret.c", "the third secret\n");
    reading_session(&bench);

    ok(&bench.start(&["start", "reviewer", "54"]));

    let diff = bench.left("in-change.diff");
    for never in ["diff --git", "brake", "secret", ".watchbill/plans/54"] {
        assert!(!diff.contains(never), "{}: {}", never, diff);
    }
    // Its one line says which commits it is of.
    assert_eq!(diff.lines().count(), 1, "{}", diff);
}

#[test]
fn test_WB_PUSH_23_the_first_line_of_the_diff_names_the_commit_it_ends_at_and_its_base() {
    if !sandbox("test_WB_PUSH_23") {
        return;
    }
    let bench = bench();
    commit_file(&bench, "src/brake.c", "int brake(void) { return 2; }\n");
    reading_session(&bench);

    ok(&bench.start(&["start", "reviewer", "54"]));

    let diff = bench.left("in-change.diff");
    let first = diff.lines().next().unwrap_or_default();
    let tip = bench.git_text(&["rev-parse", "refs/heads/plan-54"]);
    let base = bench.git_text(&["merge-base", "main", "plan-54"]);
    assert!(
        first.starts_with("wb: ") && first.contains("refs/heads/plan-54"),
        "{}",
        first
    );
    assert!(
        first.contains(tip.trim()) && first.contains(base.trim()),
        "{} {} {}",
        first,
        tip,
        base
    );
    assert!(
        diff.lines().nth(1).is_some_and(|line| line.starts_with("diff --git")),
        "{}",
        diff
    );
}

#[test]
fn test_WB_PUSH_23_the_person_s_diff_submodule_does_not_change_the_diff() {
    if !sandbox("test_WB_PUSH_23") {
        return;
    }
    let bench = bench();
    // A submodule at a path of `changes`, whose repository the checkout does not hold.
    let commit = bench.git_text(&["rev-parse", "HEAD"]);
    git(
        &bench.repo.path,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{},src/new.c", commit.trim()),
        ],
    );
    git(&bench.repo.path, &["commit", "-q", "-m", "A submodule"]);
    // Not checked out: an empty folder, as git leaves a submodule it was not asked to fetch.
    fs::create_dir_all(bench.repo.path.join("src/new.c")).unwrap();
    git(&bench.repo.path, &["config", "diff.submodule", "diff"]);
    reading_session(&bench);

    ok(&bench.start(&["start", "reviewer", "54"]));

    let diff = bench.left("in-change.diff");
    assert!(
        diff.contains(&format!("+Subproject commit {}", commit.trim())),
        "{}",
        diff
    );
    assert!(!diff.contains("Submodule src/new.c"), "{}", diff);
}

#[test]
fn test_WB_PUSH_192_a_fix_that_commits_nothing_posts_its_answers() {
    if !sandbox("test_WB_PUSH_192") {
        return;
    }
    let (bench, origin) = pushing();
    review_stamp(&bench);
    fs::write(bench.at("open"), "174\n").unwrap();
    writing_session(
        &bench,
        "change_comment",
        "1. not fixed: the finding names a bound the issue sets.\n",
        0,
    );

    ok(&bench.start(&["start", "fixer", "54"]));

    assert_eq!(refs_of(&origin), "");
    // Since the review of #438 the answers are a signed commit on the plan's ref, and the comment is its copy.
    // Changed by #415: the end of the session is written last, after its questions or answers, so their commit is the
    // one before the end on the ref.
    let tip = git_text(&bench.repo.path, &["rev-parse", "refs/watchbill/plans/54^"]).unwrap();
    assert_eq!(
        bench.left("posted-change-174"),
        format!(
            "[fixer] 54 round 1\n1. not fixed: the finding names a bound the issue sets.\ncommit: {}\n",
            tip
        )
    );
}

#[test]
fn test_WB_PUSH_192_a_fix_of_a_change_with_no_issue_posts_its_answers_where_it_commits_nothing() {
    if !sandbox("test_WB_PUSH_192") {
        return;
    }
    let bench = bench();
    fs::write(bench.at("comments-change-174"), "[stamp] reviewer round 1\n").unwrap();
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    writing_session(
        &bench,
        "change_comment",
        "1. not fixed: the finding names a bound the issue sets.\n",
        0,
    );

    let run = bench.start(&["start", "fixer", "--change", "174", "--branch", "plan-99"]);

    ok(&run);
    assert_eq!(
        bench.left("posted-change-174"),
        "[fixer] 174 round 1\n1. not fixed: the finding names a bound the issue sets.\n",
        "{}",
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_PUSH_192_a_fix_of_a_change_with_no_issue_that_commits_says_why_its_answers_are_held_back() {
    if !sandbox("test_WB_PUSH_192") {
        return;
    }
    let bench = bench();
    fs::write(bench.at("comments-change-174"), "[stamp] reviewer round 1\n").unwrap();
    // Since #406 the fixer's commit is a fixup of a finding of the round, which the reviewer's comment on the change holds.
    fs::write(
        bench.at("cbodies-174"),
        bodies_of(&["[reviewer] 174 round 1 f1\n1. must src/brake.c:1 returns 1."]),
    )
    .unwrap();
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    fs::write(bench.at("write-change_comment"), "174.review.f1: fixed by its fixup\n").unwrap();
    bench.session("echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'fixup: 174.review.f1'\ncat {log}/write-change_comment > /run/watchbill/change_comment\n");

    let run = bench.start(&["start", "fixer", "--change", "174", "--branch", "plan-99"]);

    // The stamp alone is posted on the change.
    assert_eq!(
        bench.calls().iter().filter(|call| *call == "post change 174").count(),
        1,
        "{:?}",
        bench.calls()
    );
    assert!(
        bench.left("posted-change-174").starts_with("[stamp] fixer round 1\n"),
        "{}",
        bench.left("posted-change-174")
    );
    let err = text_of(&run.stderr);
    let held = err
        .lines()
        .find(|line| line.contains("is not posted"))
        .unwrap_or_else(|| panic!("{}", err));
    assert!(
        held.contains("there is no plan") && !held.contains("was not pushed"),
        "{}",
        held
    );
    assert!(err.contains("174.review.f1: fixed by its fixup"), "{}", err);
}

#[test]
fn test_WB_ANSWER_244_none_in_any_case_with_backticks_or_a_full_stop_posts_nothing() {
    if !sandbox("test_WB_ANSWER_244") {
        return;
    }
    for written in ["None.\n", "`none`\n", " NONE \n", "`None`.\n", "none.\n"] {
        let bench = bench();
        writing_session(&bench, "needs_person", written, 0);
        ok(&bench.start(&["start", "coder", "54"]));
        assert_eq!(posts_on_54(&bench), 1, "{:?}: {:?}", written, bench.calls());
    }
    // A text that only starts with it is a needs_person: since #659 its commit is written and nothing is posted.
    let bench = bench();
    writing_session(&bench, "needs_person", "None of the parts is there.\n", 0);
    ok(&bench.start(&["start", "coder", "54"]));
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
    assert!(
        ref_messages(&bench)
            .iter()
            .any(|message| message.starts_with("[needs_person] 54.coder\n")),
        "{:?}",
        ref_messages(&bench)
    );
}

#[test]
fn test_WB_ROLE_119_the_tester_s_prompt_as_handed_out_names_the_files_wb_brings_in_and_no_program_of_the_tracker() {
    let bench = bench();
    let run = prompt_with(
        &bench.repo.path,
        &bench.organisation(),
        &["tester", "54", "--round", "1"],
    );
    ok(&run);
    let prompt = text_of(&run.stdout);
    assert!(
        prompt.contains("/run/watchbill/in/issue.text") && prompt.contains("/run/watchbill/questions"),
        "{}",
        prompt
    );
    let words: Vec<&str> = prompt.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    assert!(
        !prompt.contains("address.sh") && !words.contains(&"gh") && !words.contains(&"glab"),
        "{}",
        prompt
    );
}

// ---- WB-VIEW-149 and 150: what a start says of the network of its view (#195) ----

/// The runner of the bench with `reach` as written, and the forwarder of this build: the test process is not `wb`.
fn reaching(bench: &Bench, reach: &str) {
    let text = read(&bench.organisation()).replace("    reach: []\n", &format!("    reach: {}\n", reach));
    fs::write(bench.organisation(), text).unwrap();
    watchbill::reach::use_forwarder(Path::new(env!("CARGO_BIN_EXE_wb")));
}

/// A port of this machine's loopback that nothing listens on.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn test_WB_VIEW_149_the_stamp_the_lines_and_the_start_say_the_endpoints_the_session_reaches() {
    if !sandbox("test_WB_VIEW_149") {
        return;
    }
    let bench = bench();
    let port = free_port();
    reaching(&bench, &format!("['127.0.0.1:{}', api.example.org:443]", port));

    let run = bench.start(&["start", "coder", "54", "-v"]);

    ok(&run);
    let posted = bench.posted();
    let line = format!("\nreach: 127.0.0.1:{} api.example.org:443\n", port);
    let at = posted.find(&line).unwrap_or_else(|| panic!("{}", posted));
    assert!(posted.find("\npart: ").is_some_and(|part| at < part), "{}", posted);
    assert_eq!(
        read(&bench.lines().join("reach")),
        format!("127.0.0.1:{}\napi.example.org:443\n", port)
    );
    let err = text(&run.stderr);
    let said = format!(
        "wb start coder: the session reaches only 127.0.0.1:{}, api.example.org:443, through wb's proxy",
        port
    );
    let said_at = err.find(&said).unwrap_or_else(|| panic!("{}", err));
    assert!(
        err.find("wb start coder: starts coder")
            .is_some_and(|starts| said_at < starts),
        "{}",
        err
    );
    // `--stamp` starts no session, and has no line `reach:`.
    let printed = bench.start(&["start", "coder", "54", "--stamp"]);
    assert!(!text(&printed.stdout).contains("reach:"), "{}", text(&printed.stdout));
}

#[test]
fn test_WB_VIEW_149_a_runner_with_no_reach_is_said_to_reach_no_network() {
    if !sandbox("test_WB_VIEW_149") {
        return;
    }
    let bench = bench();

    let run = bench.start(&["start", "coder", "54", "-v"]);

    ok(&run);
    assert!(bench.posted().contains("\nreach: none\n"), "{}", bench.posted());
    assert_eq!(read(&bench.lines().join("reach")), "none\n");
    let err = text(&run.stderr);
    assert!(
        err.contains("wb start coder: the session reaches no network: the runner 'stand-in' has no reach"),
        "{}",
        err
    );
}

#[test]
fn test_WB_BUILD_196_a_runner_with_an_empty_reach_starts_and_the_start_says_it_reaches_no_network() {
    if !sandbox("test_WB_BUILD_196") {
        return;
    }
    let bench = bench();
    assert!(read(&bench.organisation()).contains("    reach: []\n"));

    let run = bench.start(&["start", "coder", "54", "-v"]);

    ok(&run);
    assert!(bench.started(), "{:?}", bench.calls());
    let err = text(&run.stderr);
    assert!(
        err.contains("wb start coder: the session reaches no network"),
        "{}",
        err
    );
    assert!(!err.contains("limit:"), "{}", err);
}

#[test]
fn test_WB_BUILD_197_a_session_that_ends_with_0_and_commits_nothing_is_said_so() {
    if !sandbox("test_WB_BUILD_197") {
        return;
    }
    let bench = bench();
    bench.session("exit 0\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text(&run.stderr);
    assert!(
        err.lines()
            .any(|line| line == "wb start coder: the coder committed nothing, and the session reached no network"),
        "{}",
        err
    );
    // With a `reach`, the line says only that nothing was committed.
    let bench = bench_for(ISSUE_54);
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    bench.session("exit 0\n");
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    let err = text(&run.stderr);
    assert!(
        err.lines()
            .any(|line| line == "wb start coder: the coder committed nothing"),
        "{}",
        err
    );
}

#[test]
fn test_WB_BUILD_197_a_session_that_commits_or_does_not_end_with_0_does_not_say_it() {
    if !sandbox("test_WB_BUILD_197") {
        return;
    }
    let bench = bench();
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A file of the build'\n");
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    assert!(
        !text(&run.stderr).contains("committed nothing"),
        "{}",
        text(&run.stderr)
    );

    let bench = self::bench();
    bench.session("exit 3\n");
    let run = bench.start(&["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(
        !text(&run.stderr).contains("committed nothing"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_BUILD_197_a_session_that_left_a_file_for_wb_to_post_did_not_commit_nothing() {
    if !sandbox("test_WB_BUILD_197") {
        return;
    }
    let bench = bench();
    // A review sends its findings through its out folder, not as a commit (#398).
    writing_session(&bench, "change_comment", "1. note src/brake.c:1 returns 1.\n", 0);

    let run = bench.start(&["start", "reviewer", "54"]);

    ok(&run);
    assert!(
        !text(&run.stderr).contains("committed nothing"),
        "{}",
        text(&run.stderr)
    );
    // A description counts too: the session wrote something for wb.
    let bench = self::bench();
    writing_session(&bench, "description", "A change of the brake.\n", 0);
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    assert!(
        !text(&run.stderr).contains("committed nothing"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_VIEW_150_after_the_session_wb_says_how_many_connections_were_refused_and_where() {
    if !sandbox("test_WB_VIEW_150") {
        return;
    }
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    let l = bench.log.path.to_str().unwrap();
    let ask = "exec 3<>/dev/tcp/127.0.0.1/3128 && printf 'CONNECT example.org:443 HTTP/1.1\\r\\n\\r\\n' >&3 && read -r -t 15 status <&3; exec 3<&-\n";
    fs::write(
        bench.at("session.sh"),
        format!("#!/bin/bash\necho start >> {l}/calls\n{ask}{ask}exit 0\n"),
    )
    .unwrap();

    let run = bench.start(&["start", "coder", "54", "-v"]);

    // A refusal does not change how the session ended.
    ok(&run);
    let err = text(&run.stderr);
    assert!(
        err.contains("wb start coder: the proxy refused 2 connections"),
        "{}",
        err
    );
    let file = bench.lines().join("refused");
    assert!(err.contains(file.to_str().unwrap()), "{}", err);
    let refused = read(&file);
    assert_eq!(refused.lines().count(), 2, "{}", refused);
    assert!(
        refused
            .lines()
            .all(|line| line.starts_with("CONNECT example.org:443 HTTP/1.1: ")),
        "{}",
        refused
    );
}

#[test]
fn test_WB_VIEW_376_the_last_lines_of_start_name_each_host_refused_with_its_count_under_a_heading() {
    if !sandbox("test_WB_VIEW_376") {
        return;
    }
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    let l = bench.log.path.to_str().unwrap();
    let ask = |place: &str| {
        format!(
            "exec 3<>/dev/tcp/127.0.0.1/3128 && printf 'CONNECT {} HTTP/1.1\\r\\n\\r\\n' >&3 && read -r -t 15 status <&3; exec 3<&-\n",
            place
        )
    };
    fs::write(
        bench.at("session.sh"),
        format!(
            "#!/bin/bash\necho start >> {l}/calls\n{}{}{}exit 0\n",
            ask("example.org:443"),
            ask("example.net:443"),
            ask("example.org:443")
        ),
    )
    .unwrap();

    let run = bench.start(&["start", "coder", "54", "-v"]);

    ok(&run);
    let err = text(&run.stderr);
    // The count and the file of WB-VIEW-150 stay.
    assert!(
        err.contains("wb start coder: the proxy refused 3 connections"),
        "{}",
        err
    );
    let file = bench.lines().join("refused");
    assert!(err.contains(file.to_str().unwrap()), "{}", err);
    // The last lines: a heading, then each host, in the order first refused, with its count, indented as git lists.
    let lines: Vec<&str> = err.lines().collect();
    assert!(lines.len() >= 3, "{}", err);
    let last = &lines[lines.len() - 3..];
    assert!(
        last[0].trim_end().ends_with(':'),
        "no heading before the hosts: {}",
        err
    );
    for (line, host, count) in [(last[1], "example.org:443", "2"), (last[2], "example.net:443", "1")] {
        assert!(line.starts_with('\t') || line.starts_with(' '), "{:?}: {}", line, err);
        assert!(line.contains(host), "{:?}: {}", line, err);
        assert!(
            line.replace(host, " ")
                .split(|c: char| !c.is_ascii_digit())
                .any(|word| word == count),
            "{:?} does not say {} for {}: {}",
            line,
            count,
            host,
            err
        );
    }
}

// ---- #237, changed by #680: no commit taken back carries a note; the signed end names them ----

/// The notes of the sessions, as a person reads them.
const NOTES: &str = "refs/notes/watchbill";

/// The bare repository the pushes of the bench go to.
fn origin_of(bench: &Bench) -> PathBuf {
    bench.repo.path.parent().unwrap().join("origin.git")
}

/// What git printed in `folder`, and whether it ended with 0.
fn git_in(folder: &Path, args: &[&str]) -> (bool, String) {
    let run = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(env())
        .stderr(std::process::Stdio::null())
        .output()
        .unwrap();
    (run.status.success(), text_of(&run.stdout))
}

/// The commits on the checkout's `HEAD` after `head`, oldest first.
fn commits_after(bench: &Bench, head: &str) -> Vec<String> {
    bench
        .git_text(&["rev-list", "--reverse", &format!("{}..HEAD", head)])
        .lines()
        .map(str::to_string)
        .collect()
}

/// A build's session of two commits.
fn two_commits(bench: &Bench) {
    bench.session(
        "echo 'int brake(void) { return 2; }' > src/brake.c\n\
         git add src/brake.c && git commit -q -m 'First: brake returns 2'\n\
         echo 'int fresh;' > src/new.c\n\
         git add src/new.c && git commit -q -m 'Second: a new file'\n",
    );
}

#[test]
fn test_WB_BUILD_391_a_session_that_commits_nothing_writes_no_note_and_pushes_none() {
    // Was WB-VIEW-37 (#680): no session writes a note now; its second half, on notes written before, is gone.
    if !sandbox("test_WB_BUILD_391") {
        return;
    }
    let (bench, origin) = pushing();
    ok(&bench.start(&["start", "coder", "54"]));
    assert!(
        !git_in(&bench.repo.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a notes ref was made"
    );
    assert!(
        !git_in(&origin.path.clone(), &["rev-parse", "--verify", "-q", NOTES]).0,
        "a notes ref was pushed"
    );
}

#[test]
fn test_WB_BUILD_391_a_fix_of_a_change_with_no_issue_takes_its_commit_and_writes_no_note() {
    // Was WB-VIEW-37 (#680): the commit is still taken, and no note is written; there is nothing left to say of a note.
    if !sandbox("test_WB_BUILD_391") {
        return;
    }
    let bench = bench();
    fs::write(bench.at("comments-change-174"), "[stamp] reviewer round 1\n").unwrap();
    // Since #406 the fixer's commit is a fixup of a finding of the round, which the reviewer's comment on the change holds.
    fs::write(
        bench.at("cbodies-174"),
        bodies_of(&["[reviewer] 174 round 1 f1\n1. must src/brake.c:1 returns 1."]),
    )
    .unwrap();
    git(&bench.repo.path, &["checkout", "-q", "plan-99"]);
    let head = bench.head();
    bench.session("echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'fixup: 174.review.f1'\n");

    let run = bench.start(&["start", "fixer", "--change", "174", "--branch", "plan-99"]);

    assert_eq!(commits_after(&bench, &head).len(), 1, "{}", text_of(&run.stderr));
    assert!(
        !git_in(&bench.repo.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a notes ref was made"
    );
    let err = text_of(&run.stderr);
    assert!(!err.contains(NOTES) && !err.contains("no note"), "{}", err);
}

#[test]
fn test_WB_BUILD_391_a_take_back_later_that_finds_no_stamp_commit_still_takes_the_commit_and_writes_no_note() {
    // Was WB-VIEW-37 (#680).
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(
        &folder,
        "src/brake.c",
        "int brake(void) { return 2; }\n",
        "The tests of 54",
    );

    let run = take_back(&bench, &[]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(subjects(&bench, 1), vec!["The tests of 54"]);
    assert!(
        !git_in(&bench.repo.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a notes ref was made"
    );
    let err = text_of(&run.stderr);
    assert!(!err.contains(NOTES) && !err.contains("no note"), "{}", err);
}

#[test]
fn test_WB_VIEW_374_a_clone_that_fetches_with_the_lines_wb_init_wrote_ends_with_0_where_origin_holds_no_notes() {
    // Was WB-VIEW-38 and 39 (#680): no note is written, so the clone finds none; the fetch line of the notes, a pattern,
    // still fetches with 0, and the commits of the session are those its signed end names (WB-BUILD-371).
    if !sandbox("test_WB_VIEW_374") {
        return;
    }
    let (bench, origin) = pushing();
    let head = bench.head();
    two_commits(&bench);
    ok(&bench.start(&["start", "coder", "54"]));
    // The stamp, before the end of the session that `wb start` writes after it (#366).
    let stamp = on_ref_starting(&bench, "[stamp] coder round 1\n");
    let commits = commits_after(&bench, &head);
    // Changed by #658: the branch is not pushed by the start; the plan's ref, `wb`'s own, is.
    assert!(!git_in(&origin.path, &["rev-parse", "--verify", "-q", "refs/heads/plan-54"]).0);

    // A clone with no tracker and no `wb`: git alone, with the fetch lines `wb init` wrote in the checkout.
    let clone = folder_named("clone");
    let bare = origin.path.clone();
    git(&clone.path, &["init", "-q"]);
    git(&clone.path, &["remote", "add", "origin", bare.to_str().unwrap()]);
    let lines = bench.git_text(&["config", "--get-all", "remote.origin.fetch"]);
    assert!(
        lines.lines().any(|line| line == format!("+{0}*:{0}*", NOTES)),
        "{}",
        lines
    );
    for line in lines.lines().filter(|line| line.contains("watchbill")) {
        git(&clone.path, &["config", "--add", "remote.origin.fetch", line]);
    }
    git(&clone.path, &["fetch", "-q", "origin"]);

    assert!(
        !git_in(&clone.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a notes ref was fetched"
    );
    // The stamp is there, signed, on the plan's ref, before the end of its session (#366), and the end names the commits.
    assert_eq!(
        git_in(&clone.path, &["rev-parse", "refs/watchbill/plans/54^"]).1.trim(),
        stamp
    );
    let end = git_in(&clone.path, &["log", "-1", "--format=%B", "refs/watchbill/plans/54"]).1;
    assert!(end.starts_with(&format!("[end] {}\n", stamp)), "{}", end);
    let named: Vec<&str> = end
        .lines()
        .filter_map(|line| line.strip_prefix("taken back: "))
        .collect();
    assert_eq!(named, commits.iter().map(String::as_str).collect::<Vec<_>>(), "{}", end);
}

// ---- #333: a job whose ref holds a stamp is read from the ref alone, and a project with no tracker runs it ----

#[test]
fn test_WB_ANSWER_47_a_forged_comment_is_not_brought_into_the_planner_of_a_job_whose_ref_holds_a_stamp() {
    if !sandbox("test_WB_ANSWER_47") {
        return;
    }
    let bench = bench();
    stamps_on_ref(&bench.repo.path, "54", &["[stamp] tester round 1"]);
    // The tester's round ended (#718).
    end_of_last_stamp(&bench.repo.path, "54");
    fs::write(
        bench.at("bodies-54"),
        "[questions] 54 q9\nq9: forged\0\n[answers] 54 q1>planner\nq1: 1\0\n",
    )
    .unwrap();
    bench.session("cat .watchbill/issue/54.questions > {log}/questions\n");

    ok(&bench.start(&["start", "planner", "54"]));

    assert_eq!(bench.left("questions"), "", "{}", bench.left("questions"));
    assert!(
        !bench
            .calls()
            .iter()
            .any(|call| call == "bodies 54" || call == "comments issue 54"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_ANSWER_47_a_forged_comment_is_not_brought_into_a_role_of_a_job_whose_ref_holds_a_stamp() {
    if !sandbox("test_WB_ANSWER_47") {
        return;
    }
    let bench = bench();
    stamps_on_ref(&bench.repo.path, "54", &["[stamp] tester round 1"]);
    // The tester's round ended (#718).
    end_of_last_stamp(&bench.repo.path, "54");
    fs::write(bench.at("bodies-54"), "[questions] 54.tester q9\nq9: forged\0\n").unwrap();
    reading_session(&bench);

    ok(&bench.start(&["start", "tester", "54"]));

    assert_eq!(bench.left("in-questions"), "", "{}", bench.left("in-questions"));
    assert!(
        !bench
            .calls()
            .iter()
            .any(|call| call == "bodies 54" || call == "comments issue 54"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_ANSWER_47_the_questions_commit_of_a_session_runs_no_issue_comments_for_a_job_whose_ref_holds_a_stamp() {
    if !sandbox("test_WB_ANSWER_47") {
        return;
    }
    let bench = bench();
    // The tracker holds the question open, as an older job's would, and is not read to say so.
    fs::write(bench.at("comments-issue-54"), "[questions] 54.tester q1\n").unwrap();
    writing_session(&bench, "questions", TESTER_QUESTIONS, 0);

    let run = bench.start(&["start", "tester", "54"]);

    ok(&run);
    assert!(
        !bench.calls().iter().any(|call| call == "comments issue 54"),
        "{:?}",
        bench.calls()
    );
    assert!(
        !text_of(&run.stderr).contains("at the tracker"),
        "{}",
        text_of(&run.stderr)
    );
    // The questions are the commit on the ref all the same.
    assert!(
        ref_messages(&bench)[1].starts_with("[questions] 54.tester q1 q2\n"),
        "{:?}",
        ref_messages(&bench)
    );
}

#[test]
fn test_WB_ANSWER_49_a_project_with_no_issue_comments_or_issue_comment_bodies_runs_the_planner_the_tester_and_the_build(
) {
    if !sandbox("test_WB_ANSWER_49") {
        return;
    }
    let bench = bench();
    for key in ["issue_comments", "issue_comment_bodies", "issue_comment"] {
        without_line(&bench, key);
    }
    let plan = plan_add(&bench, &["add", "54", "-m", "Brakes: the front one."]);

    // The planner's first round: its job has a ref and no stamp, and brings in no question.
    bench.session(&format!(
        "cat .watchbill/issue/{}.questions > {{log}}/questions\n",
        plan
    ));
    ok(&bench.start(&["start", "planner", &plan]));
    assert_eq!(bench.left("questions"), "");
    next_second();
    plan_accept_again_of(&bench, &plan);
    // The two roles after it read the ref alone.
    bench.session("true\n");
    ok(&bench.start(&["start", "tester", &plan]));
    two_commits(&bench);
    ok(&bench.start(&["start", "coder", &plan]));

    // The plan's commit first, then the three stamps.
    let stamps: Vec<String> = ref_messages_of(&bench, &plan)
        .iter()
        .filter(|message| message.starts_with("[stamp] "))
        .map(|message| message.lines().next().unwrap().to_string())
        .collect();
    assert_eq!(
        stamps,
        [
            "[stamp] planner round 1",
            "[stamp] tester round 1",
            "[stamp] coder round 1"
        ]
    );
    // `wb status` reads the job from its ref: the stage the real starts put it at, and no word of a tracker. The plan's
    // name comes before its 12 hex digits (#757, WB-STATUS-431).
    let run = wb(&bench.repo.path, &["status", &plan], "");
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stdout).starts_with(&format!("Plans in the flow:\n\t54  {}  ", &plan[..12]))
            && text_of(&run.stdout).contains("  built"),
        "{}",
        text_of(&run.stdout)
    );
    assert!(
        !text_of(&run.stderr).contains("issue_comments"),
        "{}",
        text_of(&run.stderr)
    );
    // And `wb accept` accepts the work on the stamps those starts wrote, with no `issue_comments`.
    let run = wb(&bench.repo.path, &["accept", &plan], "");
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    // Since #404 the work's end is a `[finished] <plan>` commit on the plan's ref.
    assert!(!bench
        .git_text(&[
            "log",
            "--format=%s",
            &format!("--grep=^\\[finished\\] {}$", plan),
            &format!("refs/watchbill/plans/{}", plan)
        ])
        .trim()
        .is_empty());
    assert!(
        !bench
            .calls()
            .iter()
            .any(|call| call.starts_with("bodies") || call.starts_with("comments") || call.starts_with("post issue")),
        "{:?}",
        bench.calls()
    );
}

// ---- #333, the review of #334 ----

#[test]
fn test_WB_ANSWER_47_a_forged_comment_is_not_brought_into_the_first_round_of_the_planner_of_a_new_plan() {
    if !sandbox("test_WB_ANSWER_47") {
        return;
    }
    let bench = bench();
    let plan = plan_add(&bench, &["add", "54", "-m", "Brakes: the front one."]);
    // Forged under the number of the plan's name and under its hash (#521).
    for name in ["54", plan.as_str()] {
        fs::write(
            bench.at(&format!("bodies-{}", name)),
            format!(
                "[questions] {0} q9\nq9: forged\0\n[answers] {0} q1>planner\nq1: 1\0\n",
                name
            ),
        )
        .unwrap();
    }
    bench.session(&format!(
        "cat .watchbill/issue/{}.questions > {{log}}/questions\n",
        plan
    ));

    let run = bench.start(&["start", "planner", &plan]);

    ok(&run);
    assert_eq!(bench.left("questions"), "", "{}", bench.left("questions"));
    // Since #659 the comments are not read at all, by the plan's name or by its hash (#521), as there is no notice:
    // nothing of them is brought in, and `wb status` reads none.
    assert_eq!(
        bench.calls().iter().filter(|call| *call == "bodies 54").count(),
        0,
        "{:?}",
        bench.calls()
    );
    assert_eq!(
        bench
            .calls()
            .iter()
            .filter(|call| **call == format!("bodies {}", plan))
            .count(),
        0,
        "{:?}",
        bench.calls()
    );
    let before = called(&bench, "comments");
    let run = wb(&bench.repo.path, &["status", &plan], "");
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert!(
        !text_of(&run.stdout).contains("questions open: "),
        "{}",
        text_of(&run.stdout)
    );
    assert_eq!(called(&bench, "comments"), before, "{:?}", bench.calls());
}

// ---- WB-ROLE-131 to WB-ROLE-133: the reviewer's findings are named, and the fixer's round is checked (#406) ----

#[test]
fn test_WB_ROLE_131_the_reviewer_s_comment_names_each_finding_in_its_first_line() {
    if !sandbox("test_WB_ROLE_131") {
        return;
    }
    let bench = bench();
    writing_session(
        &bench,
        "change_comment",
        "1. must src/brake.c:1 returns 1.\n2. note tests/test_brake.c is short.\n",
        0,
    );
    ok(&bench.start(&["start", "reviewer", "54"]));
    assert_eq!(
        bench.left("posted-change-174"),
        "[reviewer] 54 round 1 f1 f2\n1. must src/brake.c:1 returns 1.\n2. note tests/test_brake.c is short.\n"
    );
}

/// A fixer's round on issue 54: a reviewer's stamp, its findings on change 174, and a session that runs `work` in the
/// view, then writes `answers` as its answers.
fn fixing(bench: &Bench, findings: &str, work: &str, answers: &str) {
    review_stamp(bench);
    fs::write(bench.at("open"), "174\n").unwrap();
    fs::write(
        bench.at("cbodies-174"),
        bodies_of(&[&format!("[reviewer] 54 round 1 f1 f2\n{}", findings)]),
    )
    .unwrap();
    fs::write(bench.at("write-change_comment"), answers).unwrap();
    bench.session(&format!(
        "{}\ncat {{log}}/write-change_comment > /run/watchbill/change_comment\n",
        work
    ));
}

const TWO_FINDINGS: &str = "1. must src/brake.c:1 returns 1.\n2. note src/brake.c has no comment.\n";

const FIXUP_1: &str = "echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'fixup: 54.review.f1'";

#[test]
fn test_WB_ROLE_325_a_fixer_s_round_with_a_finding_neither_fixed_nor_reasoned_is_refused_and_nothing_is_pushed_or_posted(
) {
    if !sandbox("test_WB_ROLE_325") {
        return;
    }
    let (bench, origin) = pushing();
    fixing(&bench, TWO_FINDINGS, FIXUP_1, "54.review.f1: fixed by its fixup\n");

    let run = bench.start(&["start", "fixer", "54"]);

    assert_eq!(code(&run), Some(1));
    let err = text_of(&run.stderr);
    assert!(
        err.contains("wb start fixer: limit: refused, and not taken: the commit ")
            && err.contains("the fixer's round 1 is refused: 54.review.f2 has neither a fixup"),
        "{}",
        err
    );
    assert_eq!(refs_of(&origin), "");
    assert_eq!(bench.left("posted-change-174"), "");

    // With a reason for the second, the round holds: its answers are a commit on the plan's ref. Changed by #658: `wb`
    // pushes no branch, so the copy on the change is said, for a person to post after the push, and not posted.
    let (bench, origin) = pushing();
    let answers = "54.review.f1: fixed by its fixup\n54.review.f2: reason: the header src/brake.h says it.\n";
    fixing(&bench, TWO_FINDINGS, FIXUP_1, answers);
    let run = bench.start(&["start", "fixer", "54"]);
    ok(&run);
    assert_eq!(refs_of(&origin), "");
    // Changed by #415: the end of the session is written last, after its questions or answers, so their commit is the
    // one before the end on the ref.
    let tip = git_text(&bench.repo.path, &["rev-parse", "refs/watchbill/plans/54^"]).unwrap();
    assert_eq!(bench.left("posted-change-174"), "");
    let err = text_of(&run.stderr);
    assert!(
        err.contains(&format!("[fixer] 54 round 1\n{}commit: {}\n", answers, tip)),
        "{}",
        err
    );
}

#[test]
fn test_WB_ROLE_325_a_commit_of_the_fixer_that_is_no_fixup_of_a_finding_is_refused() {
    if !sandbox("test_WB_ROLE_325") {
        return;
    }
    let (bench, origin) = pushing();
    fixing(
        &bench,
        "1. must src/brake.c:1 returns 1.\n",
        "echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'Fix finding 1 of round 1'",
        "54.review.f1: reason: none\n",
    );
    let run = bench.start(&["start", "fixer", "54"]);
    assert_eq!(code(&run), Some(1));
    let err = text_of(&run.stderr);
    assert!(
        err.contains("is not a fixup of a finding of this round: its subject is Fix finding 1 of round 1"),
        "{}",
        err
    );
    assert_eq!(refs_of(&origin), "");
    assert_eq!(bench.left("posted-change-174"), "");
}

#[test]
fn test_WB_ROLE_325_a_fixup_that_changes_a_test_of_the_tester_its_finding_does_not_name_is_refused_naming_the_file() {
    if !sandbox("test_WB_ROLE_325") {
        return;
    }
    let (bench, origin) = pushing();
    // Changed by #371 (WB-ROLE-327, WB-VIEW-181): the freeze refuses it, no longer the round's check. The tester's
    // commit is told by the end of its session (WB-VIEW-245).
    let tester = tester_round(&bench, 1, &[("tests/test_brake.c", Some(TESTED))]);
    fixing(
        &bench,
        "1. must src/brake.c:1 returns 1.\n",
        "echo 'int main(void) { return 0; }' > tests/test_brake.c && echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'fixup: 54.review.f1'",
        "54.review.f1: fixed\n",
    );
    let head = bench.head();
    let run = bench.start(&["start", "fixer", "54"]);
    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    let err = text_of(&run.stderr);
    assert!(!err.contains("which its finding does not name"), "{}", err);
    assert_eq!(refs_of(&origin), "");
    assert_eq!(bench.left("posted-change-174"), "");
}

#[test]
fn test_WB_ROLE_326_a_fixup_beyond_its_finding_s_files_is_named_in_the_fixer_s_answers() {
    if !sandbox("test_WB_ROLE_326") {
        return;
    }
    let (bench, origin) = pushing();
    fixing(
        &bench,
        "1. must src/brake.c:1 returns 1.\n",
        "echo 'int brake(void) { return 2; }' > src/brake.c && echo 'int x;' > src/new.c && git add src/new.c && git commit -q -a -m 'fixup: 54.review.f1'",
        "54.review.f1: fixed\n",
    );
    let run = bench.start(&["start", "fixer", "54"]);
    ok(&run);
    // Changed by #658: `wb` pushes no branch, so the copy of the answers is said, and not posted; it is as it was.
    assert_eq!(refs_of(&origin), "");
    assert_eq!(bench.left("posted-change-174"), "");
    let err = text_of(&run.stderr);
    let from = err.find("[fixer] 54 round 1\n").unwrap_or_else(|| panic!("{}", err));
    let to = from + err[from..].find("\ncommit: ").unwrap_or_else(|| panic!("{}", err)) + 1;
    let to = to + err[to..].find('\n').unwrap() + 1;
    let posted = err[from..to].to_string();
    let lines: Vec<&str> = posted.lines().collect();
    assert_eq!(lines[..2], ["[fixer] 54 round 1", "54.review.f1: fixed"], "{}", posted);
    let beyond = lines[lines.len() - 2];
    assert!(
        beyond.starts_with("beyond: 54.review.f1 ") && beyond.ends_with(" src/new.c"),
        "{}",
        posted
    );
    assert!(!posted.contains("src/brake.c\n"), "{}", posted);
    assert!(
        text_of(&run.stderr).contains("src/new.c, which its finding does not name"),
        "{}",
        text_of(&run.stderr)
    );
}

/// The tip of `name` in the bench's repository.
fn tip_of(bench: &Bench, name: &str) -> String {
    git_text(&bench.repo.path, &["rev-parse", name]).unwrap()
}

#[test]
fn test_WB_ROLE_325_a_refused_fixer_s_round_leaves_the_branch_as_it_was_and_its_view_kept() {
    if !sandbox("test_WB_ROLE_325") {
        return;
    }
    let (bench, origin) = pushing();
    fixing(&bench, TWO_FINDINGS, FIXUP_1, "54.review.f1: fixed by its fixup\n");
    let before = tip_of(&bench, "plan-54");

    let run = bench.start(&["start", "fixer", "54"]);

    assert_eq!(code(&run), Some(1));
    // Nothing of the round is on the branch, so the next session cannot push it: the view keeps it.
    assert_eq!(tip_of(&bench, "plan-54"), before);
    assert_eq!(refs_of(&origin), "");
    let err = text_of(&run.stderr);
    assert!(err.contains("the view is kept"), "{}", err);
    let next = bench.start(&["start", "fixer", "54"]);
    assert_eq!(code(&next), Some(1));
    assert!(
        text_of(&next.stderr).contains("--ignore-kept"),
        "{}",
        text_of(&next.stderr)
    );
    assert_eq!(tip_of(&bench, "plan-54"), before);
}

#[test]
fn test_WB_ROLE_325_the_take_back_of_a_fixer_s_view_is_checked_as_the_end_of_its_session_is() {
    if !sandbox("test_WB_ROLE_325") {
        return;
    }
    let (bench, _origin) = pushing();
    fixing(&bench, TWO_FINDINGS, FIXUP_1, "54.review.f1: fixed by its fixup\n");
    let before = tip_of(&bench, "plan-54");
    assert_eq!(code(&bench.start(&["start", "fixer", "54"])), Some(1));

    let run = bench.start(&["start", "fixer", "54", "--take-back"]);

    assert_eq!(code(&run), Some(1));
    let err = text_of(&run.stderr);
    assert!(err.contains("54.review.f2 has neither a fixup"), "{}", err);
    // A take-back has no answers: the way on is a new session of the fixer (the second look at #438).
    assert!(err.contains("start a new session of the fixer"), "{}", err);
    assert!(!err.contains("git push"), "{}", err);
    assert_eq!(tip_of(&bench, "plan-54"), before);
}

#[test]
fn test_WB_ROLE_326_the_outcome_of_a_fixer_s_round_is_a_signed_commit_on_the_plan_s_ref() {
    if !sandbox("test_WB_ROLE_326") {
        return;
    }
    let (bench, _origin) = pushing();
    let answers = "54.review.f1: fixed\n54.review.f2: reason: the header src/brake.h says it.\n";
    fixing(
        &bench,
        TWO_FINDINGS,
        "echo 'int brake(void) { return 2; }' > src/brake.c && echo 'int x;' > src/new.c && git add src/new.c && git commit -q -a -m 'fixup: 54.review.f1'",
        answers,
    );
    ok(&bench.start(&["start", "fixer", "54"]));
    // Changed by #415: the end of the session is written last, after its questions or answers, so their commit is the
    // one before the end on the ref.
    let tip = tip_of(&bench, "refs/watchbill/plans/54^");
    let message = git_text(&bench.repo.path, &["log", "-1", "--format=%B", &tip]).unwrap();
    assert!(message.starts_with("[fixer] 54 round 1\nplan: 54\n"), "{}", message);
    assert!(
        message.contains("\n54.review.f2: reason: the header src/brake.h says it.\n"),
        "{}",
        message
    );
    assert!(
        message
            .lines()
            .any(|line| line.starts_with("beyond: 54.review.f1 ") && line.ends_with(" src/new.c")),
        "{}",
        message
    );
    let raw = git_text(&bench.repo.path, &["cat-file", "commit", &tip]).unwrap();
    assert!(raw.contains("\ngpgsig "), "{}", raw);
    // The plan's ref is still as wb writes it, and its status reads the round.
    let status = text_of(&wb(&bench.repo.path, &["status", "54"], "").stdout);
    assert!(!status.contains("not as wb writes it"), "{}", status);
}

/// The tip of the plan's ref of 54 and its message.
fn ref_tip_message(bench: &Bench) -> String {
    ref_tip_message_of(bench, "54")
}

/// As `ref_tip_message`, of the ref of `plan`.
fn ref_tip_message_of(bench: &Bench, plan: &str) -> String {
    let tip = tip_of(bench, &format!("refs/watchbill/plans/{}", plan));
    // The newest commit but the end of a session, which `wb start` writes last since #366 (WB-REVERT-16).
    let newest = git_text(&bench.repo.path, &["log", "--format=%H %s", &tip])
        .unwrap()
        .lines()
        .find(|line| {
            !line
                .split_once(' ')
                .is_some_and(|(_, subject)| subject.starts_with("[end] "))
        })
        .map(|line| line.split(' ').next().unwrap_or_default().to_string())
        .unwrap();
    git_text(&bench.repo.path, &["log", "-1", "--format=%B", &newest]).unwrap()
}

#[test]
fn test_WB_ROLE_326_a_take_back_of_a_fixer_s_view_names_a_fixup_beyond_its_finding_and_records_it() {
    if !sandbox("test_WB_ROLE_326") {
        return;
    }
    let (bench, _origin) = pushing();
    // The round is refused at its end, f2 unanswered, so its view is kept.
    fixing(
        &bench,
        TWO_FINDINGS,
        "echo 'int brake(void) { return 2; }' > src/brake.c && echo 'int x;' > src/new.c && git add src/new.c && git commit -q -a -m 'fixup: 54.review.f1'",
        "54.review.f1: fixed\n",
    );
    assert_eq!(code(&bench.start(&["start", "fixer", "54"])), Some(1));
    // The reviewer's comment of the round now holds f1 alone: the take-back passes the check.
    fs::write(
        bench.at("cbodies-174"),
        bodies_of(&["[reviewer] 54 round 1 f1\n1. must src/brake.c:1 returns 1.\n"]),
    )
    .unwrap();

    let run = bench.start(&["start", "fixer", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    assert!(
        err.lines()
            .any(|line| line.contains("beyond: 54.review.f1 ") && line.contains(" src/new.c")),
        "{}",
        err
    );
    let message = ref_tip_message(&bench);
    assert!(message.starts_with("[fixer] 54 round 1\nplan: 54\n"), "{}", message);
    assert!(
        message
            .lines()
            .any(|line| line.starts_with("beyond: 54.review.f1 ") && line.ends_with(" src/new.c")),
        "{}",
        message
    );
}

#[test]
fn test_WB_ROLE_326_the_fixups_taken_before_a_commit_refused_are_named_beyond_their_finding_and_recorded() {
    if !sandbox("test_WB_ROLE_326") {
        return;
    }
    let (bench, _origin) = pushing();
    fixing(
        &bench,
        "1. must src/brake.c:1 returns 1.\n",
        "echo 'int brake(void) { return 2; }' > src/brake.c && echo 'int x;' > src/new.c && git add src/new.c && git commit -q -a -m 'fixup: 54.review.f1' && mkdir -p docs && echo x > docs/x.md && git add docs/x.md && git commit -q -m 'fixup: 54.review.f1'",
        "54.review.f1: fixed\n",
    );

    let run = bench.start(&["start", "fixer", "54"]);

    assert_eq!(code(&run), Some(1));
    let err = text_of(&run.stderr);
    assert!(err.contains("refused, and not taken"), "{}", err);
    assert!(
        err.lines()
            .any(|line| line.contains("beyond: 54.review.f1 ") && line.contains(" src/new.c")),
        "{}",
        err
    );
    let message = ref_tip_message(&bench);
    assert!(message.starts_with("[fixer] 54 round 1\nplan: 54\n"), "{}", message);
    assert!(
        message
            .lines()
            .any(|line| line.starts_with("beyond: 54.review.f1 ") && line.ends_with(" src/new.c")),
        "{}",
        message
    );
}

// ---- #366: the end of each session is recorded, and the first start after a checkout makes a new line ----

/// The commit on the plan's ref of 54 whose message starts with `first`, the newest of them.
fn on_ref_starting(bench: &Bench, first: &str) -> String {
    let commits = bench.git_text(&["rev-list", "refs/watchbill/plans/54"]);
    commits
        .lines()
        .find(|commit| bench.git_text(&["log", "-1", "--format=%B", commit]).starts_with(first))
        .unwrap_or_else(|| panic!("no commit on the ref starts with {}", first))
        .to_string()
}

/// The message of a commit.
fn message_of(bench: &Bench, commit: &str) -> String {
    bench.git_text(&["log", "-1", "--format=%B", commit])
}

#[test]
fn test_WB_REVERT_192_a_session_s_take_back_writes_a_signed_end_naming_the_branch_and_the_last_commit_taken_back() {
    if !sandbox("test_WB_REVERT_192") {
        return;
    }
    let (bench, _origin) = pushing();
    build_session(&bench, Some("What changed.\n"));

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let stamp = on_ref_starting(&bench, "[stamp] coder round 1\n");
    let end = on_ref_starting(&bench, &format!("[end] {}\n", stamp));
    let tip = bench.git_text(&["rev-parse", "plan-54"]).trim().to_string();
    let message = message_of(&bench, &end);
    assert!(
        message.contains("\nbranch: plan-54\n") && message.contains(&format!("\nhead: {}\n", tip)),
        "{}",
        message
    );
    let status = text_of(&wb_state(&bench, &["status", "54"]).stdout);
    assert!(
        status.contains(&format!("[end] {}  (on refs/watchbill/plans/54, signed by", stamp)),
        "{}",
        status
    );
}

#[test]
fn test_WB_REVERT_192_a_session_that_committed_nothing_records_the_head_it_found() {
    if !sandbox("test_WB_REVERT_192") {
        return;
    }
    let (bench, _origin) = pushing();
    let found = bench.head();
    bench.session("exit 0\n");

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let stamp = on_ref_starting(&bench, "[stamp] coder round 1\n");
    let message = message_of(&bench, &on_ref_starting(&bench, &format!("[end] {}\n", stamp)));
    assert!(
        message.contains("\nbranch: plan-54\n") && message.contains(&format!("\nhead: {}\n", found)),
        "{}",
        message
    );
}

#[test]
fn test_WB_REVERT_192_where_the_take_back_keeps_the_view_the_end_names_no_branch_and_no_head() {
    // Changed by #415 (reading 2): where the take-back keeps the view, the end is written all the same, for how the
    // session ended, but with no branch and no head. Before, no end was written at all. Changed by #658: `wb checkout`,
    // which could not go back to it, is cut, and the line no longer names it.
    // Changed by #733: the line is said only with -v (WB-CMD-405), and the line that names the view kept stays by default.
    if !sandbox("test_WB_REVERT_192") {
        return;
    }
    let (bench, _origin) = pushing();
    bench.session(
        "echo 'the third secret' > src/secret.c && git add src/secret.c && git commit -q -m 'Out of the view'\n",
    );

    let run = bench.start(&["start", "coder", "54", "-v"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        text_of(&run.stderr).contains("the view is kept, so the end of the session names no branch and no head"),
        "{}",
        text_of(&run.stderr)
    );
    let stamp = on_ref_starting(&bench, "[stamp] coder round 1\n");
    let message = message_of(&bench, &on_ref_starting(&bench, &format!("[end] {}\n", stamp)));
    assert!(
        !message
            .lines()
            .any(|line| line.starts_with("branch:") || line.starts_with("head:")),
        "{}",
        message
    );
    assert!(
        !text_of(&run.stderr).contains("wb checkout"),
        "{}",
        text_of(&run.stderr)
    );
}

// ---- #415: `wb start` writes how the session ended in its `[end]` commit, as a line `end: <word>` ----

/// The words of the lines `end:` of the end of the stamp whose message starts with `stamp_first`.
fn end_words_of(bench: &Bench, stamp_first: &str) -> Vec<String> {
    let stamp = on_ref_starting(bench, stamp_first);
    message_of(bench, &on_ref_starting(bench, &format!("[end] {}\n", stamp)))
        .lines()
        .filter_map(|line| line.strip_prefix("end: "))
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_BUILD_217_the_end_commit_holds_one_line_end_with_its_word_and_is_signed_with_a_start_key() {
    if !sandbox("test_WB_BUILD_217") {
        return;
    }
    let (bench, _origin) = pushing();
    build_session(&bench, Some("What changed.\n"));

    ok(&bench.start(&["start", "coder", "54"]));

    let stamp = on_ref_starting(&bench, "[stamp] coder round 1\n");
    let end = on_ref_starting(&bench, &format!("[end] {}\n", stamp));
    let message = message_of(&bench, &end);
    // The first line stays `[end] <stamp>`, and the word is one line (reading 5).
    assert!(message.starts_with(&format!("[end] {}\n", stamp)), "{}", message);
    let words: Vec<&str> = message.lines().filter_map(|line| line.strip_prefix("end: ")).collect();
    assert_eq!(words, ["completed"], "{}", message);
    let raw = bench.git_text(&["cat-file", "commit", &end]);
    assert!(raw.contains("\ngpgsig "), "{}", raw);
    let status = text_of(&wb_state(&bench, &["status", "54"]).stdout);
    assert!(
        status.contains(&format!("[end] {}  (on refs/watchbill/plans/54, signed by", stamp)),
        "{}",
        status
    );
}

#[test]
fn test_WB_BUILD_217_a_session_whose_view_is_kept_still_records_its_end() {
    // Reading 2 of #415: the end is written where the view is kept, with its word, and with no branch and no head.
    if !sandbox("test_WB_BUILD_217") {
        return;
    }
    let (bench, _origin) = pushing();
    bench.session(
        "echo 'the third secret' > src/secret.c && git add src/secret.c && git commit -q -m 'Out of the view'\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(end_words_of(&bench, "[stamp] coder round 1\n"), ["failed"]);
}

#[test]
fn test_WB_BUILD_245_a_start_that_ends_with_0_is_completed_and_one_that_ends_with_another_status_is_failed() {
    if !sandbox("test_WB_BUILD_245") {
        return;
    }
    let (bench, _origin) = pushing();
    build_session(&bench, Some("What changed.\n"));
    let run = bench.start(&["start", "coder", "54"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(end_words_of(&bench, "[stamp] coder round 1\n"), ["completed"]);

    // The session ends with 3, by itself: `wb start` ends with 1.
    let (bench, _origin) = pushing();
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\nexit 3\n");
    let run = bench.start(&["start", "coder", "54"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(end_words_of(&bench, "[stamp] coder round 1\n"), ["failed"]);
}

#[test]
fn test_WB_BUILD_245_a_start_that_ends_with_1_after_the_end_is_written_is_failed() {
    // The planner's session ends with 0, and its questions cannot be written: `wb start` ends with 1, and the end agrees
    // with it. Since #659 nothing is posted, so a question with a bidirectional control is what fails, in place of a post.
    if !sandbox("test_WB_BUILD_245") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, &odd_question("\\u202E"));

    let run = bench.start(&["start", "planner", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert_eq!(end_words_of(&bench, "[stamp] planner round 1\n"), ["failed"]);
}

#[test]
fn test_WB_BUILD_218_a_session_that_ended_by_itself_is_completed_or_failed_never_cancelled_or_interrupted() {
    if !sandbox("test_WB_BUILD_218") {
        return;
    }
    for (session, word) in [
        (
            "echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file'\n",
            "completed",
        ),
        ("exit 7\n", "failed"),
    ] {
        let (bench, _origin) = pushing();
        bench.session(session);
        bench.start(&["start", "coder", "54"]);
        assert_eq!(end_words_of(&bench, "[stamp] coder round 1\n"), [word], "{}", session);
    }
}

#[test]
fn test_WB_BUILD_221_every_end_wb_start_writes_says_one_of_four_words_and_never_unknown() {
    if !sandbox("test_WB_BUILD_221") {
        return;
    }
    let (bench, _origin) = pushing();
    bench.session("echo '/* more */' >> tests/test_brake.c && git commit -q -a -m 'A test'\n");
    ok(&bench.start(&["start", "tester", "54"]));
    bench.session("exit 3\n");
    assert_eq!(code(&bench.start(&["start", "coder", "54"])), Some(1));
    let commits = bench.git_text(&["rev-list", "refs/watchbill/plans/54"]);
    let ends: Vec<String> = commits
        .lines()
        .map(|commit| message_of(&bench, commit))
        .filter(|message| message.starts_with("[end] "))
        .collect();
    assert_eq!(ends.len(), 2, "{:?}", ends);
    for message in &ends {
        let words: Vec<&str> = message.lines().filter_map(|line| line.strip_prefix("end:")).collect();
        assert_eq!(words.len(), 1, "{}", message);
        let word = words[0].trim();
        assert_ne!(word, "unknown", "{}", message);
        assert!(
            ["completed", "failed", "cancelled", "interrupted"].contains(&word),
            "{}",
            message
        );
    }
}

#[test]
fn test_WB_BUILD_222_the_end_is_pushed_to_origin_with_no_force() {
    if !sandbox("test_WB_BUILD_222") {
        return;
    }
    let (bench, origin) = pushing();
    build_session(&bench, Some("What changed.\n"));

    ok(&bench.start(&["start", "coder", "54"]));

    let stamp = on_ref_starting(&bench, "[stamp] coder round 1\n");
    let at_origin = |args: &[&str]| {
        let run = Command::new("git")
            .arg("-C")
            .arg(&origin.path)
            .args(args)
            .env_clear()
            .envs(env())
            .output()
            .unwrap();
        (run.status.success(), text_of(&run.stdout))
    };
    let (_, tip) = at_origin(&["rev-parse", "refs/watchbill/plans/54"]);
    let tip = tip.trim().to_string();
    // The end on `origin` says how the session ended, and the stamp pushed before the session is under it: a push with
    // no force, on top of what `origin` held.
    let (_, messages) = at_origin(&["log", "--format=%B%x00", &tip]);
    let end = messages
        .split('\0')
        .map(|message| message.trim_start_matches('\n'))
        .find(|message| message.starts_with(&format!("[end] {}\n", stamp)))
        .unwrap_or_else(|| panic!("no end of {} on origin: {}", stamp, messages))
        .to_string();
    assert!(end.lines().any(|line| line == "end: completed"), "{}", end);
    let (under, _) = at_origin(&["merge-base", "--is-ancestor", &stamp, &tip]);
    assert!(under, "the stamp is not under the end on origin");
}

// ---- WB-BUILD-177 to 181: `wb start <role> <plan> -n` says every reason a start is refused, and writes nothing (#367) ----
//
// The words of a dry run are those of a refusal, one to a line on standard output: `blocked: <limit or guard: ...>`,
// `not checked: <why>`, and, where every check holds, `would start <role> on <plan>` with the lines `runner: <name>`
// and `view: <the stamp's view>`. Standard error says nothing of them. The sandbox is a stand-in, so that the tests
// hold where bubblewrap cannot make one.

/// `wb start` as `start_by` runs it, with a stand-in for bubblewrap, and the answer to the terminal given.
fn start_dry(bench: &Bench, terminal: bool, args: &[&str]) -> Output {
    use std::os::unix::process::ExitStatusExt;
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let sandbox = pass_through(bench);
    let organisation = bench.organisation();
    let machine = watchbill::Machine {
        organisation: &organisation,
        terminal,
        state: Some(&bench.state.path),
        sandbox: &sandbox,
        home: Some(&bench.home.path),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = watchbill::start_on(&args, &bench.repo.path, &machine, &mut out, &mut err);
    Output {
        status: std::process::ExitStatus::from_raw(status << 8),
        stdout: out,
        stderr: err,
    }
}

/// `wb start coder 54 -n` and the words after it.
fn dry_54(bench: &Bench, more: &[&str]) -> Output {
    let mut args = vec!["start", "coder", "54", "-n"];
    args.extend_from_slice(more);
    start_dry(bench, true, &args)
}

/// The lines of a text that start with `prefix`.
fn lines_with<'a>(said: &'a str, prefix: &str) -> Vec<&'a str> {
    said.lines().filter(|line| line.starts_with(prefix)).collect()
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

/// What a dry run must leave as it was: the refs, the branches, the checkout's files and what git says of them, and
/// the state folder.
fn everything_as_it_is(bench: &Bench) -> [String; 6] {
    [
        bench.git_text(&["for-each-ref"]),
        bench.git_text(&["branch", "-a", "-v"]),
        bench.git_text(&["status", "--porcelain", "--ignored", "-uall"]),
        bench.head(),
        tree_text(&bench.repo.path),
        tree_text(&bench.state.path),
    ]
}

/// The plan's file written again on the plan's ref after its acceptance (#404): a start of 54 is refused at the first
/// check, as for a plan whose acceptance is void.
fn plan_not_accepted(bench: &Bench) {
    file_on_ref(&bench.repo.path, "54", &format!("{}# written again\n", ISSUE_54));
}

/// A view of the tester's round 1 kept with a commit not taken back.
fn kept_tester_view(bench: &Bench, uncommitted: &[&str]) -> PathBuf {
    keep(
        bench,
        &Keep {
            session: "2026-11-22T100000Z-tester-54",
            role: "tester",
            round: 1,
            commits: &["Tests"],
            uncommitted,
            outcome: RAN,
        },
    )
    .0
}

#[test]
fn test_WB_BUILD_177_a_plan_with_two_blocks_prints_both_ends_with_1_and_writes_nothing() {
    let bench = bench();
    plan_not_accepted(&bench);
    // A local change to a file the view holds: a second block, which a start sees only after the first.
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    let before = everything_as_it_is(&bench);

    let run = dry_54(&bench, &[]);

    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 2, "{}", said);
    assert!(blocked[0].contains("wb accept 54"), "{}", said);
    assert!(blocked[1].contains("src/brake.h"), "{}", said);
    assert!(!said.contains("would start"), "{}", said);
    // The answer is on standard output, and a refusal is not said twice on standard error.
    assert!(!text_of(&run.stderr).contains("blocked: "), "{}", text_of(&run.stderr));
    assert_eq!(everything_as_it_is(&bench), before);
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_177_a_kept_view_and_a_local_change_are_both_said_in_the_order_of_a_start() {
    let bench = bench();
    kept_tester_view(&bench, &[]);
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");

    let run = dry_54(&bench, &[]);

    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 2, "{}", said);
    // In the order of `wb start`: the kept view (1b) before the local change (7).
    assert!(blocked[0].contains("is kept"), "{}", said);
    assert!(blocked[1].contains("src/brake.h"), "{}", said);
}

#[test]
fn test_WB_BUILD_177_a_check_after_the_first_that_does_not_hold_is_said_too_the_terminal_among_them() {
    let bench = bench();
    plan_not_accepted(&bench);

    let run = start_dry(&bench, false, &["start", "coder", "54", "--dry-run"]);

    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    let blocked = lines_with(&said, "blocked: ");
    assert!(blocked.iter().any(|line| line.contains("wb accept 54")), "{}", said);
    assert!(blocked.iter().any(|line| line.contains("not a terminal")), "{}", said);
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_178_a_guard_says_the_flag_that_passes_it_and_a_limit_says_none() {
    let bench = bench();
    // A change under `reads` is a guard, `--ignore-local` passes it.
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    let said = text_of(&dry_54(&bench, &[]).stdout);
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 1, "{}", said);
    assert!(
        blocked[0].starts_with("blocked: guard: ") && blocked[0].contains("--ignore-local"),
        "{}",
        said
    );
    // A file untracked under `changes` is a limit: no flag passes it.
    let bench = self::bench();
    put(&bench.repo.path, "src/new.c", "int added;\n");
    let said = text_of(&dry_54(&bench, &[]).stdout);
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 1, "{}", said);
    assert!(
        blocked[0].starts_with("blocked: limit: ") && !blocked[0].contains("--ignore-"),
        "{}",
        said
    );
    // A kept view is a guard, `--ignore-kept` passes it.
    let bench = self::bench();
    kept_tester_view(&bench, &[]);
    let said = text_of(&dry_54(&bench, &[]).stdout);
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 1, "{}", said);
    assert!(
        blocked[0].starts_with("blocked: guard: ") && blocked[0].contains("--ignore-kept"),
        "{}",
        said
    );
}

#[test]
fn test_WB_BUILD_178_a_limit_of_a_dry_run_says_the_words_of_a_start_for_a_change_to_a_path_of_changes() {
    let bench = bench();
    put(&bench.repo.path, "src/new.c", "int added;\n");
    let said = text_of(&dry_54(&bench, &[]).stdout);
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 1, "{}", said);
    assert!(
        blocked[0].starts_with("blocked: limit: ") && !blocked[0].contains("--ignore-"),
        "{}",
        said
    );
    // The words of `wb start` (#397), said once, and not the old ones.
    assert!(
        said.contains("cannot be overridden: commit it or put it away"),
        "{}",
        said
    );
    assert!(said.contains("a path of the plan's changes"), "{}", said);
    assert_eq!(said.matches("cannot be overridden").count(), 1, "{}", said);
    assert!(!said.contains("under changes"), "{}", said);
}

#[test]
fn test_WB_BUILD_178_a_guard_that_the_flag_given_passes_is_not_said_as_blocked() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    kept_tester_view(&bench, &[]);

    let run = dry_54(&bench, &["--ignore-local"]);
    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 1, "{}", said);
    assert!(
        blocked[0].contains("--ignore-kept") && !blocked[0].contains("src/brake.h"),
        "{}",
        said
    );

    let run = dry_54(&bench, &["--ignore-local", "--ignore-kept"]);
    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    assert!(lines_with(&said, "blocked: ").is_empty(), "{}", said);
    assert_eq!(lines_with(&said, "would start coder on 54").len(), 1, "{}", said);
}

#[test]
fn test_WB_BUILD_179_where_every_check_holds_it_says_would_start_the_runner_and_the_view_and_starts_nothing() {
    let bench = bench();
    let before = everything_as_it_is(&bench);

    let run = dry_54(&bench, &[]);

    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    assert_eq!(said.lines().next(), Some("would start coder on 54"), "{}", said);
    assert!(said.lines().any(|line| line == "runner: stand-in"), "{}", said);
    let view = format!("view: {}", view_line_of(&bench, "coder", "54"));
    assert!(said.lines().any(|line| line == view), "{} not in {}", view, said);
    assert!(lines_with(&said, "blocked: ").is_empty(), "{}", said);
    // No session, no stamp, no post, no view, no lines of a start, and no ask of the network.
    assert!(!bench.started());
    assert!(!bench.any_posted());
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
    assert!(bench.below("views").is_empty());
    assert!(bench.below("sessions").is_empty());
    assert!(!bench.at("network").exists());
    assert_eq!(everything_as_it_is(&bench), before);
    // The runner given is the one said.
    let run = dry_54(&bench, &["--runner", "stand-in"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_BUILD_179_the_long_word_is_dry_run_and_the_flag_is_taken_before_the_role_too() {
    let bench = bench();
    let said = text_of(&start_dry(&bench, true, &["start", "coder", "54", "--dry-run"]).stdout);
    assert_eq!(said.lines().next(), Some("would start coder on 54"), "{}", said);
    let said = text_of(&start_dry(&bench, true, &["start", "-n", "coder", "54"]).stdout);
    assert_eq!(said.lines().next(), Some("would start coder on 54"), "{}", said);
    assert!(!bench.started());
}

#[test]
fn test_WB_BUILD_180_a_dry_run_that_is_blocked_writes_nothing_either() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    plan_not_accepted(&bench);
    kept_tester_view(&bench, &["tests/new_test.c"]);
    let before = everything_as_it_is(&bench);
    let sessions = bench.below("sessions");

    let run = dry_54(&bench, &[]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stdout));
    assert!(!lines_with(&text_of(&run.stdout), "blocked: ").is_empty());
    assert_eq!(everything_as_it_is(&bench), before);
    assert_eq!(bench.below("sessions"), sessions);
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
    assert!(!bench.at("network").exists());
}

#[test]
fn test_WB_BUILD_180_a_dry_run_of_the_planner_posts_nothing_and_does_not_read_the_issue() {
    let bench = bench();
    let before = everything_as_it_is(&bench);

    let run = start_dry(&bench, true, &["start", "planner", "54", "-n"]);

    // The tracker is not asked for the issue's text or its comments, and the run ends with 0.
    assert_eq!(code(&run), Some(0), "{}{}", text_of(&run.stdout), text_of(&run.stderr));
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
    assert!(!bench.at("network").exists());
    assert_eq!(everything_as_it_is(&bench), before);
}

#[test]
fn test_WB_BUILD_180_a_check_that_needs_the_network_is_said_not_checked_and_is_not_run() {
    let bench = bench();
    let l = bench.log.path.to_str().unwrap().to_string();
    script(
        &bench.at("checks.sh"),
        &format!("echo \"checks $1\" >> {l}/calls\necho green\nexit 0\n"),
    );
    with_line(&bench, &format!("change_checks: '{}/checks.sh {{change}}'", l));
    let before = everything_as_it_is(&bench);

    let run = start_dry(
        &bench,
        true,
        &["start", "reviewer", "54", "-n", "--change", "174", "--round", "1"],
    );

    let said = text_of(&run.stdout);
    // One line for the CI; what is brought in has a line of its own.
    let not_checked: Vec<&str> = lines_with(&said, "not checked: ")
        .into_iter()
        .filter(|line| line.contains("change_checks"))
        .collect();
    assert_eq!(not_checked.len(), 1, "{}{}", said, text_of(&run.stderr));
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("checks ")),
        "{:?}",
        bench.calls()
    );
    assert!(!bench.at("network").exists());
    assert_eq!(everything_as_it_is(&bench), before);
}

#[test]
fn test_WB_BUILD_181_a_dry_run_with_take_back_is_used_wrongly_and_takes_nothing_back() {
    let bench = bench();
    let folder = kept_tester_view(&bench, &[]);
    let before = everything_as_it_is(&bench);

    for words in [
        &["start", "tester", "54", "-n", "--take-back"][..],
        &["start", "tester", "54", "--take-back", "--dry-run"],
        &["start", "tester", "54", "--take-back", "-n"],
    ] {
        let run = start_dry(&bench, true, words);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(2), "{:?}: {}", words, err);
        // Its first line, before the usage, names the two words, and is no unknown option: `-n` is a word of `wb start`.
        let reason = err.lines().next().unwrap_or_default();
        assert!(
            reason.contains("--take-back") && reason.contains("--dry-run") && !reason.contains("is not known"),
            "{:?}: {}",
            words,
            err
        );
        assert_eq!(text_of(&run.stdout), "");
    }
    assert!(folder.exists());
    assert_eq!(everything_as_it_is(&bench), before);
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_181_a_dry_run_with_prompt_stamp_or_parts_is_used_wrongly() {
    let bench = bench();
    let before = everything_as_it_is(&bench);
    for flag in ["--prompt", "--stamp", "--parts"] {
        let run = start_dry(&bench, true, &["start", "coder", "54", "-n", flag]);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(2), "{}: {}", flag, err);
        let reason = err.lines().next().unwrap_or_default();
        assert!(
            reason.contains(flag) && reason.contains("--dry-run") && !reason.contains("is not known"),
            "{}: {}",
            flag,
            err
        );
        assert_eq!(text_of(&run.stdout), "");
    }
    assert_eq!(everything_as_it_is(&bench), before);
}

// ---- the answer to the review of #478: a dry run asks the network of nothing, and keeps the order of a start ----

/// The standard output of a dry run.
fn said_of(run: &Output) -> String {
    text_of(&run.stdout)
}

#[test]
fn test_WB_BUILD_180_a_dry_run_without_change_does_not_run_change_of_branch_and_says_not_checked() {
    let bench = bench();

    let run = start_dry(&bench, true, &["start", "reviewer", "54", "-n", "--round", "1"]);

    let said = said_of(&run);
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("changes ")),
        "{:?}",
        bench.calls()
    );
    let not_checked = lines_with(&said, "not checked: ");
    assert!(
        not_checked.iter().any(|line| line.contains("change_of_branch")),
        "{}{}",
        said,
        text_of(&run.stderr)
    );
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    assert!(!bench.at("network").exists());
}

#[test]
fn test_WB_BUILD_180_a_dry_run_without_change_of_branch_is_a_limit_as_a_start_says_it() {
    let bench = bench();
    without_line(&bench, "change_of_branch");

    let run = start_dry(&bench, true, &["start", "reviewer", "54", "-n", "--round", "1"]);

    let said = said_of(&run);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    assert!(
        lines_with(&said, "blocked: limit: ")
            .iter()
            .any(|line| line.contains("change_of_branch")),
        "{}",
        said
    );
}

#[test]
fn test_WB_BUILD_180_a_dry_run_without_round_does_not_run_change_comments_and_says_not_checked() {
    let bench = bench();
    for role in ["reviewer", "fixer"] {
        let run = start_dry(&bench, true, &["start", role, "-n", "--change", "174"]);

        let said = said_of(&run);
        assert!(
            !bench.calls().iter().any(|call| call.starts_with("comments ")),
            "{}: {:?}",
            role,
            bench.calls()
        );
        assert!(
            lines_with(&said, "not checked: ")
                .iter()
                .any(|line| line.contains("change_comments")),
            "{}: {}{}",
            role,
            said,
            text_of(&run.stderr)
        );
        assert!(!bench.at("network").exists());
    }
}

#[test]
fn test_WB_BUILD_180_a_dry_run_of_the_fixer_of_a_change_without_change_comments_is_a_limit() {
    let bench = bench();
    without_line(&bench, "change_comments");

    let run = start_dry(
        &bench,
        true,
        &["start", "fixer", "-n", "--change", "174", "--round", "1"],
    );

    let said = said_of(&run);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    assert!(
        lines_with(&said, "blocked: limit: ")
            .iter()
            .any(|line| line.contains("the fixer follows the reviewer") && line.contains("change_comments")),
        "{}",
        said
    );
    let real = start_dry(&bench, true, &["start", "fixer", "--change", "174", "--round", "1"]);
    assert_eq!(code(&real), Some(1), "{}", text_of(&real.stderr));
}

#[test]
fn test_WB_BUILD_180_a_dry_run_of_the_coder_and_the_planner_without_issue_text_is_blocked_as_a_start_is() {
    let bench = bench();
    without_line(&bench, "issue_text");
    for role in ["coder", "planner"] {
        let run = start_dry(&bench, true, &["start", role, "54", "-n"]);

        let said = said_of(&run);
        assert_eq!(code(&run), Some(1), "{}: {}{}", role, said, text_of(&run.stderr));
        assert!(
            lines_with(&said, "blocked: limit: ")
                .iter()
                .any(|line| line.contains("watchbill.yml has no `issue_text`")),
            "{}: {}",
            role,
            said
        );
    }
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_180_a_dry_run_says_what_brought_in_reads_is_not_checked_where_the_patterns_are_there() {
    let bench = bench();

    let run = start_dry(&bench, true, &["start", "coder", "54", "-n"]);

    let said = said_of(&run);
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    assert!(
        lines_with(&said, "not checked: ")
            .iter()
            .any(|line| line.contains("issue_text")),
        "{}",
        said
    );
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_177_the_runners_reach_is_checked_straight_after_its_start_before_its_program() {
    let bench = bench();
    let text = read(&bench.organisation()).replace("    reach: []\n", "").replace(
        &format!("'{}/session.sh'", bench.log.path.display()),
        "'/nonexistent/run.sh'",
    );
    fs::write(bench.organisation(), text).unwrap();

    let run = start_dry(&bench, true, &["start", "coder", "54", "-n"]);

    let said = said_of(&run);
    let blocked = lines_with(&said, "blocked: ");
    let reach = blocked.iter().position(|line| line.contains("has no `reach`"));
    let program = blocked.iter().position(|line| line.contains("/nonexistent/run.sh"));
    assert!(reach.is_some() && program.is_some() && reach < program, "{}", said);
}

#[test]
fn test_WB_BUILD_177_a_bind_s_refusal_follows_the_terminal_and_the_local_change_as_in_a_start() {
    let bench = bench();
    let good = format!(
        "binds: [{{writable: '{}'}}, '{}', '~/.runner']",
        bench.log.path.display(),
        bench.ro.path.display()
    );
    let text = read(&bench.organisation()).replace(&good, &format!("binds: ['{}']", bench.root()));
    fs::write(bench.organisation(), text).unwrap();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");

    let run = start_dry(&bench, false, &["start", "coder", "54", "-n"]);

    let said = said_of(&run);
    let blocked = lines_with(&said, "blocked: ");
    let terminal = blocked.iter().position(|line| line.contains("not a terminal"));
    let local = blocked.iter().position(|line| line.contains("--ignore-local"));
    let bind = blocked.iter().position(|line| line.contains("bind"));
    assert!(
        terminal.is_some() && local.is_some() && bind.is_some() && terminal < local && local < bind,
        "{}",
        said
    );
}

#[test]
fn test_WB_BUILD_181_a_dry_run_with_list_or_verbose_is_used_wrongly() {
    let bench = bench();
    for words in [
        &["start", "-n", "--list"][..],
        &["start", "--list", "-n"],
        &["start", "-n", "-v"],
        &["start", "-v", "--dry-run"],
    ] {
        let run = start_dry(&bench, true, words);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(2), "{:?}: {}{}", words, said_of(&run), err);
    }
}

#[test]
fn test_WB_BUILD_181_a_dry_run_with_show_origin_is_used_wrongly() {
    let bench = bench();

    let run = start_dry(&bench, true, &["start", "coder", "54", "-n", "--show-origin"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(2), "{}", err);
    let reason = err.lines().next().unwrap_or_default();
    assert!(
        reason.contains("--show-origin") && reason.contains("--dry-run"),
        "{}",
        err
    );
}

// ---- #553 (WB-ANSWER-58): the next round of the role reads the amended answer ----

#[test]
fn test_WB_ANSWER_58_the_next_round_is_brought_the_amended_answer_and_not_the_one_it_took_the_place_of() {
    if !sandbox("test_WB_ANSWER_58") {
        return;
    }
    let bench = bench();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &[
            "[stamp] tester round 1",
            "[questions] 54.tester q2\n\nq2: Which unit?\n",
        ],
    );
    // The tester's round ended after its questions, and the answer came after it (#718).
    end_of_last_stamp(&bench.repo.path, "54");
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &["[answers] 54.tester q2>tester\n\nq2: millimetres\n"],
    );
    let amended = wb(
        &bench.repo.path,
        &["answer", "54", "--amend", "tester.q2", "centimetres"],
        "",
    );
    assert_eq!(code(&amended), Some(0), "{}", text_of(&amended.stderr));
    reading_session(&bench);

    ok(&bench.start(&["start", "tester", "54"]));

    let questions = bench.left("in-questions");
    assert!(questions.contains("q2: centimetres"), "{}", questions);
    assert!(!questions.contains("millimetres"), "{}", questions);
    assert!(!questions.contains("amends:"), "{}", questions);
}

// ---- #680: the signed end names what was taken back, how long the session ran and what was refused ----
//
// The readings of #680: after `end:`, a line `taken back: <whole hash>` for each commit taken back, oldest first; a line
// `seconds: <n>`; and, where the proxy refused connections, `refused: <count>` and a line `refused to: <host>:<port>`
// for each place, each once, in the order first refused, at most 20. `wb start` writes no note and pushes none.

/// The message of the end of the stamp whose message starts with `stamp_first`.
fn end_of(bench: &Bench, stamp_first: &str) -> String {
    let stamp = on_ref_starting(bench, stamp_first);
    message_of(bench, &on_ref_starting(bench, &format!("[end] {}\n", stamp)))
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

/// The lines after the line `end:` of an end, in order.
fn after_end(message: &str) -> Vec<String> {
    message
        .lines()
        .skip_while(|line| !line.starts_with("end: "))
        .skip(1)
        .map(str::to_string)
        .collect()
}

/// `wb` run in the bench's repository with a state folder of its own, empty: a machine with no folder of any start.
fn wb_elsewhere(bench: &Bench, args: &[&str]) -> Output {
    let state = folder_named("elsewhere");
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env())
        .env("XDG_STATE_HOME", &state.path)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

/// The seconds the outcome of the one start of the bench says the session ran.
fn outcome_seconds(bench: &Bench) -> String {
    let outcome = read(&bench.lines().join("outcome"));
    line_of(&outcome, "seconds").unwrap_or_else(|| panic!("no seconds in {}", outcome))
}

/// A session that asks the proxy, through the forwarder, for each request line of `asks`, one connection each.
fn asking(bench: &Bench, asks: &[String]) {
    let l = bench.log.path.to_str().unwrap();
    let mut body = format!("#!/bin/bash\necho start >> {l}/calls\n");
    for ask in asks {
        body.push_str(&format!(
            "exec 3<>/dev/tcp/127.0.0.1/3128 && printf '{}\\r\\n\\r\\n' >&3 && read -r -t 15 status <&3; exec 3<&-\n",
            ask
        ));
    }
    body.push_str("exit 0\n");
    fs::write(bench.at("session.sh"), body).unwrap();
}

#[test]
fn test_WB_BUILD_371_the_end_names_each_commit_taken_back_oldest_first() {
    if !sandbox("test_WB_BUILD_371") {
        return;
    }
    let (bench, _origin) = pushing();
    let head = bench.head();
    two_commits(&bench);

    ok(&bench.start(&["start", "coder", "54"]));

    let commits = commits_after(&bench, &head);
    assert_eq!(commits.len(), 2);
    let end = end_of(&bench, "[stamp] coder round 1\n");
    assert_eq!(values_of(&end, "taken back"), commits, "{}", end);
    // After the line `end:`.
    let after = after_end(&end);
    assert!(after.contains(&format!("taken back: {}", commits[0])), "{}", end);
}

#[test]
fn test_WB_BUILD_371_an_end_names_nothing_taken_back_where_the_session_committed_nothing() {
    if !sandbox("test_WB_BUILD_371") {
        return;
    }
    // A session that commits, so that the line is written at all, then one that commits nothing: none in its end.
    let (bench, _origin) = pushing();
    two_commits(&bench);
    ok(&bench.start(&["start", "coder", "54"]));
    assert_eq!(
        values_of(&end_of(&bench, "[stamp] coder round 1\n"), "taken back").len(),
        2,
        "{}",
        end_of(&bench, "[stamp] coder round 1\n")
    );

    bench.session("exit 0\n");
    ok(&bench.start(&["start", "coder", "54", "--round", "2"]));
    let end = end_of(&bench, "[stamp] coder round 2\n");
    assert!(values_of(&end, "taken back").is_empty(), "{}", end);
}

#[test]
fn test_WB_BUILD_371_where_the_view_is_kept_the_end_names_nothing_taken_back() {
    if !sandbox("test_WB_BUILD_371") {
        return;
    }
    let (bench, _origin) = pushing();
    bench.session(
        "echo 'the third secret' > src/secret.c && git add src/secret.c && git commit -q -m 'Out of the view'\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let end = end_of(&bench, "[stamp] coder round 1\n");
    assert!(values_of(&end, "taken back").is_empty(), "{}", end);
    // The end is still written with its seconds (WB-BUILD-372), so that the line is seen to be left out, not the end.
    assert_eq!(values_of(&end, "seconds").len(), 1, "{}", end);
}

#[test]
fn test_WB_BUILD_372_the_end_holds_the_whole_seconds_the_session_ran() {
    if !sandbox("test_WB_BUILD_372") {
        return;
    }
    let (bench, _origin) = pushing();
    build_session(&bench, Some("What changed.\n"));

    ok(&bench.start(&["start", "coder", "54"]));

    let end = end_of(&bench, "[stamp] coder round 1\n");
    let seconds = values_of(&end, "seconds");
    assert_eq!(seconds.len(), 1, "{}", end);
    assert!(seconds[0].parse::<u64>().is_ok(), "{}", end);
    // As the outcome says them.
    assert_eq!(seconds[0], outcome_seconds(&bench), "{}", end);
    assert!(after_end(&end).contains(&format!("seconds: {}", seconds[0])), "{}", end);
}

#[test]
fn test_WB_BUILD_373_a_refused_request_is_named_in_the_signed_end() {
    if !sandbox("test_WB_BUILD_373") {
        return;
    }
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    // Two places, the first twice, and a request whose place cannot be read: four refusals, two places, in the order
    // first refused.
    asking(
        &bench,
        &[
            "CONNECT example.org:443 HTTP/1.1".to_string(),
            "CONNECT other.example:80 HTTP/1.1".to_string(),
            "CONNECT example.org:443 HTTP/1.1".to_string(),
            "CONNECT".to_string(),
        ],
    );

    ok(&bench.start(&["start", "coder", "54"]));

    let end = end_of(&bench, "[stamp] coder round 1\n");
    assert_eq!(values_of(&end, "refused"), ["4"], "{}", end);
    assert_eq!(
        values_of(&end, "refused to"),
        ["example.org:443", "other.example:80"],
        "{}",
        end
    );
    let after = after_end(&end);
    assert!(after.contains(&"refused: 4".to_string()), "{}", end);
    // Still signed, as every end is.
    let raw = bench.git_text(&[
        "cat-file",
        "commit",
        &on_ref_starting(
            &bench,
            &format!("[end] {}\n", on_ref_starting(&bench, "[stamp] coder round 1\n")),
        ),
    ]);
    assert!(raw.contains("\ngpgsig "), "{}", raw);
}

#[test]
fn test_WB_BUILD_373_at_most_20_places_are_named_and_all_are_counted() {
    if !sandbox("test_WB_BUILD_373") {
        return;
    }
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    let asks: Vec<String> = (1..=22)
        .map(|n| format!("CONNECT host{}.example:443 HTTP/1.1", n))
        .collect();
    asking(&bench, &asks);

    ok(&bench.start(&["start", "coder", "54"]));

    let end = end_of(&bench, "[stamp] coder round 1\n");
    assert_eq!(values_of(&end, "refused"), ["22"], "{}", end);
    let named: Vec<String> = (1..=20).map(|n| format!("host{}.example:443", n)).collect();
    assert_eq!(values_of(&end, "refused to"), named, "{}", end);
}

#[test]
fn test_WB_BUILD_373_a_place_that_names_a_user_is_counted_and_not_named() {
    if !sandbox("test_WB_BUILD_373") {
        return;
    }
    // The review of #691, f1: user info in a request (a token in a proxy URL) never goes into the signed end, which is
    // pushed and never changed. A place that holds `@` is counted and not named, for `CONNECT` and plain HTTP alike.
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    asking(
        &bench,
        &[
            "GET http://user:secret@host.example:8080/p HTTP/1.1".to_string(),
            "CONNECT token@host.example:443 HTTP/1.1".to_string(),
            "CONNECT example.org:443 HTTP/1.1".to_string(),
        ],
    );

    ok(&bench.start(&["start", "coder", "54"]));

    let end = end_of(&bench, "[stamp] coder round 1\n");
    assert_eq!(values_of(&end, "refused"), ["3"], "{}", end);
    assert_eq!(values_of(&end, "refused to"), ["example.org:443"], "{}", end);
    assert!(!end.contains("secret") && !end.contains('@'), "{}", end);
}

#[test]
fn test_WB_BUILD_373_plain_http_is_named_with_port_80_where_it_gives_none() {
    if !sandbox("test_WB_BUILD_373") {
        return;
    }
    // The review of #691, f2: plain HTTP in absolute form is named as `<host>:<port>`, 80 where the request gives none.
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    asking(
        &bench,
        &[
            "GET http://plain.example/p HTTP/1.1".to_string(),
            "GET http://other.example:8080/p?q HTTP/1.1".to_string(),
        ],
    );

    ok(&bench.start(&["start", "coder", "54"]));

    let end = end_of(&bench, "[stamp] coder round 1\n");
    assert_eq!(values_of(&end, "refused"), ["2"], "{}", end);
    assert_eq!(
        values_of(&end, "refused to"),
        ["plain.example:80", "other.example:8080"],
        "{}",
        end
    );
}

#[test]
fn test_WB_BUILD_373_a_place_is_shown_as_untrusted_text_in_the_end() {
    if !sandbox("test_WB_BUILD_373") {
        return;
    }
    // The review of #691, f2: a control character and a backslash in the place are escaped, as `wb` shows untrusted
    // text, so that the end holds no raw control character.
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    asking(&bench, &["CONNECT ev\\033[31mil\\\\x:443 HTTP/1.1".to_string()]);

    ok(&bench.start(&["start", "coder", "54"]));

    let end = end_of(&bench, "[stamp] coder round 1\n");
    assert_eq!(values_of(&end, "refused"), ["1"], "{}", end);
    assert_eq!(values_of(&end, "refused to"), ["ev\\u{1b}[31mil\\\\x:443"], "{:?}", end);
    assert!(!end.contains('\u{1b}'), "{:?}", end);
}

#[test]
fn test_WB_BUILD_373_a_session_with_nothing_refused_has_no_line_refused() {
    if !sandbox("test_WB_BUILD_373") {
        return;
    }
    // First a session that is refused, so that the lines are written at all; then one that asks for nothing.
    let bench = bench();
    reaching(&bench, &format!("['127.0.0.1:{}']", free_port()));
    asking(&bench, &["CONNECT example.org:443 HTTP/1.1".to_string()]);
    ok(&bench.start(&["start", "coder", "54"]));
    assert_eq!(values_of(&end_of(&bench, "[stamp] coder round 1\n"), "refused"), ["1"]);

    asking(&bench, &[]);
    ok(&bench.start(&["start", "coder", "54", "--round", "2"]));
    let end = end_of(&bench, "[stamp] coder round 2\n");
    assert!(!end.lines().any(|line| line.starts_with("refused")), "{}", end);
}

#[test]
fn test_WB_BUILD_391_a_start_writes_no_note_and_pushes_none() {
    if !sandbox("test_WB_BUILD_391") {
        return;
    }
    let (bench, origin) = pushing();
    two_commits(&bench);

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    assert!(
        !git_in(&bench.repo.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a note was written"
    );
    assert!(
        !git_in(&origin.path.clone(), &["rev-parse", "--verify", "-q", NOTES]).0,
        "the notes were pushed"
    );
    let err = text_of(&run.stderr);
    assert!(!err.contains(NOTES), "{}", err);
    // The same with no `origin`: no note, and no command of the notes said. (With `--no-push` until #658 cut it.)
    let bench = self::bench();
    two_commits(&bench);
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    assert!(
        !git_in(&bench.repo.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a note was written"
    );
    assert!(!text_of(&run.stderr).contains(NOTES), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_BUILD_391_a_take_back_writes_no_note_and_pushes_none() {
    let bench = bench();
    let (folder, session) = kept_tester(&bench);
    let view = line_of(&read(&session.join("stamp")), "view").unwrap();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &[&format!(
            "[stamp] tester round 1\nview: {}\ntime: 2026-11-22T10:00:00Z",
            view
        )],
    );
    let stamp = bench
        .git_text(&["rev-parse", "refs/watchbill/plans/54"])
        .trim()
        .to_string();
    fs::write(
        session.join("stamp"),
        bench.git_text(&["log", "-1", "--format=%B", &stamp]),
    )
    .unwrap();
    commit_in(
        &folder,
        "src/brake.c",
        "int brake(void) { return 2; }\n",
        "The tests of 54",
    );

    let run = take_back(&bench, &[]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert!(
        !git_in(&bench.repo.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a note was written"
    );
    assert!(!git_in(&origin_of(&bench), &["rev-parse", "--verify", "-q", NOTES]).0);
    assert!(!text_of(&run.stderr).contains(NOTES), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_STATUS_345_a_sessions_end_is_printed_from_its_signed_end_on_a_machine_with_no_start_folder() {
    if !sandbox("test_WB_STATUS_345") {
        return;
    }
    let (bench, _origin) = pushing();
    build_session(&bench, Some("What changed.\n"));
    ok(&bench.start(&["start", "coder", "54"]));
    let seconds = outcome_seconds(&bench);
    let stamp = on_ref_starting(&bench, "[stamp] coder round 1\n");

    // `wb log`, on a machine that holds no folder of the start.
    let run = wb_elsewhere(&bench, &["log", "54"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let out = text_of(&run.stdout);
    let entry: Vec<&str> = out
        .lines()
        .skip_while(|line| *line != format!("stamp {}", stamp))
        .enumerate()
        .take_while(|(at, line)| *at == 0 || line.starts_with(' '))
        .map(|(_, line)| line.trim())
        .collect();
    assert!(entry.contains(&"Ended: completed"), "{}", out);
    assert!(entry.contains(&format!("Ran: {} seconds", seconds).as_str()), "{}", out);
    assert!(!out.contains("Outcome"), "{}", out);
    assert!(!out.contains("not known on this machine"), "{}", out);

    // `wb status --session`, the same.
    let run = wb_elsewhere(&bench, &["status", "--session", &stamp]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let out = text_of(&run.stdout);
    assert!(out.lines().any(|line| line == "Ended: completed"), "{}", out);
    assert!(
        out.lines().any(|line| line == format!("Ran: {} seconds", seconds)),
        "{}",
        out
    );
    assert!(!out.contains("not known on this machine"), "{}", out);

    // `wb status 54`: under `Sessions:`, the end and how long it ran, and no line `ended:`.
    let run = wb_elsewhere(&bench, &["status", "54"]);
    let out = text_of(&run.stdout);
    assert!(out.contains("\n    end: completed\n"), "{}", out);
    assert!(out.contains(&format!("\n    ran: {} seconds\n", seconds)), "{}", out);
    assert!(!out.contains("\n    ended: "), "{}", out);

    // The JSON form: `ran` from the signed end.
    let run = wb_elsewhere(&bench, &["status", "--format", "json"]);
    let out = text_of(&run.stdout);
    assert!(out.contains(&format!("\"ran\":{}", seconds)), "{}", out);
}

#[test]
fn test_WB_STATUS_346_log_names_the_commits_taken_back_with_no_note() {
    if !sandbox("test_WB_STATUS_346") {
        return;
    }
    let (bench, _origin) = pushing();
    let head = bench.head();
    two_commits(&bench);
    ok(&bench.start(&["start", "coder", "54"]));
    let commits = commits_after(&bench, &head);
    assert_eq!(commits.len(), 2);
    assert!(
        !git_in(&bench.repo.path, &["rev-parse", "--verify", "-q", NOTES]).0,
        "a note was written"
    );

    let run = wb_elsewhere(&bench, &["log", "54"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let out = text_of(&run.stdout);
    let lines: Vec<&str> = out.lines().collect();
    let heading = lines
        .iter()
        .position(|line| line.starts_with("    Taken back") && !line.starts_with("    Taken back: by"))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(!lines[heading].contains("note"), "{}", out);
    assert_eq!(
        lines[heading + 1],
        format!("      {}  First: brake returns 2", commits[0]),
        "{}",
        out
    );
    assert_eq!(
        lines[heading + 2],
        format!("      {}  Second: a new file", commits[1]),
        "{}",
        out
    );
}

// ---- #657: `wb clean` brings in a kept view as the end of a session does (WB-VIEW-352 to 354, 356, WB-CMD-321) ----

/// A kept view of the build of 54, its session ended with 0, with one commit in `changes` not taken back:
/// `Work kept`. The view's folder and the start's.
fn kept_build(bench: &Bench) -> (PathBuf, PathBuf) {
    let (folder, session) = keep(
        bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-54",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/new.c", "int kept;\n", "Work kept");
    (folder, session)
}

/// The branch that the lines of a start name for its view, by its name: the lines write it as `refs/heads/<name>`.
fn branch_of_start(session: &Path) -> String {
    let branch = read(&session.join("folder"))
        .lines()
        .find_map(|line| line.strip_prefix("branch: "))
        .unwrap()
        .to_string();
    branch.strip_prefix("refs/heads/").unwrap_or(&branch).to_string()
}

#[test]
fn test_WB_VIEW_352_clean_brings_in_a_kept_view_and_says_the_push_and_the_change_and_runs_neither() {
    let (bench, origin) = pushing();
    let (folder, session) = kept_build(&bench);
    let branch = branch_of_start(&session);
    fs::write(session.join("description"), "What changed, and why.\n").unwrap();

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let out = text_of(&run.stdout);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some(format!("Bringing in {}: 1 commit not taken", folder.display()).as_str()),
        "{}",
        out
    );
    assert!(
        lines.contains(&format!("Brought in 1 commit from {} onto {}", folder.display(), branch).as_str()),
        "{}",
        out
    );
    // The commit is on the plan's branch.
    let tip = bench
        .git_text(&["rev-parse", &format!("refs/heads/{}", branch)])
        .trim()
        .to_string();
    assert_eq!(bench.git_text(&["log", "-1", "--format=%s", &tip]).trim(), "Work kept");
    // As after a session since #658 (WB-VIEW-371, WB-VIEW-372, WB-PUSH-193): the push, then the change and the
    // description the start kept, said in that order, and neither run.
    let err = text_of(&run.stderr);
    let push = err
        .find(&format!("to push the branch, run:\n  git push origin {}\n", branch))
        .unwrap_or_else(|| panic!("{}", err));
    let draft = err
        .find(&format!(
            "to open the change as a draft, where none is open yet, run:\n  {} {}\n",
            bench.at("draft.sh").display(),
            branch
        ))
        .unwrap_or_else(|| panic!("{}", err));
    let description = err
        .find("to give the command that opens the change on standard input:\nWhat changed, and why.\n")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(push < draft && draft < description, "{}", err);
    assert_eq!(refs_of(&origin), "", "{}", err);
    assert_eq!(called(&bench, "draft"), 0, "{:?}", bench.calls());
    // All of it came back: the view is gone, as after a session.
    assert!(!folder.exists());
}

#[test]
fn test_WB_VIEW_353_with_no_description_kept_clean_says_so_and_opens_no_change() {
    let (bench, origin) = pushing();
    let (_folder, session) = kept_build(&bench);

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        err.contains(&format!(
            "wb clean: no description was kept by its start in {}: write one when you open the change.\n",
            session.join("description").display()
        )),
        "{}",
        err
    );
    assert_eq!(called(&bench, "draft"), 0, "{:?}", bench.calls());
    assert_eq!(refs_of(&origin), "", "{}", err);
}

#[test]
fn test_WB_VIEW_353_a_start_that_keeps_its_view_keeps_the_description_in_its_folder() {
    if !sandbox("test_WB_VIEW_353") {
        return;
    }
    let bench = bench();
    // A commit in `changes`, then one outside it, which is refused: the view is kept.
    bench.session("echo 'int fresh;' > src/new.c && git add src/new.c && git commit -q -m 'A new file' && echo 'out' > outside.txt && git add -f outside.txt && git commit -q -m 'Outside' && printf 'Kept, and why.\\n' > /run/watchbill/description\n");

    let run = bench.start(&["start", "coder", "54"]);

    assert!(bench.started(), "{}", text_of(&run.stderr));
    assert_eq!(bench.below("views").len(), 1, "{}", text_of(&run.stderr));
    assert_eq!(read(&bench.lines().join("description")), "Kept, and why.\n");
}

#[test]
fn test_WB_VIEW_354_what_clean_says_of_a_view_it_brings_in_says_brought_in_and_never_take_back() {
    let (bench, _origin) = pushing();
    let (folder, _) = kept_build(&bench);

    let dry = wb_state(&bench, &["clean", "-n"]);
    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let said = format!(
        "{}{}{}{}",
        text_of(&dry.stdout),
        text_of(&dry.stderr),
        text_of(&run.stdout),
        text_of(&run.stderr)
    );
    assert!(
        said.contains(&format!("Would bring in {}", folder.display()))
            && said.contains(&format!("Bringing in {}", folder.display()))
            && said.contains("Brought in "),
        "{}",
        said
    );
    let lower = said.to_lowercase();
    for word in ["take back", "taken back", "take-back", "took back", "taking back"] {
        assert!(!lower.contains(word), "{:?} in {}", word, said);
    }
}

#[test]
fn test_WB_VIEW_356_clean_n_of_a_view_it_would_bring_in_pushes_nothing_and_opens_no_change() {
    let (bench, origin) = pushing();
    let (folder, session) = kept_build(&bench);
    let before = (
        bench.git_text(&["for-each-ref"]),
        refs_of(&origin),
        session.join("back").exists(),
    );

    let run = wb_state(&bench, &["clean", "-n"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    assert_eq!(
        text_of(&run.stdout),
        format!("Would bring in {}: 1 commit not taken\n", folder.display())
    );
    assert_eq!(
        (
            bench.git_text(&["for-each-ref"]),
            refs_of(&origin),
            session.join("back").exists()
        ),
        before
    );
    assert_eq!(called(&bench, "draft"), 0, "{:?}", bench.calls());
    assert!(folder.exists());
}

#[test]
fn test_WB_CMD_321_clean_q_says_bringing_in_and_leaves_out_brought_in() {
    let (bench, origin) = pushing();
    let (folder, session) = kept_build(&bench);
    let branch = branch_of_start(&session);

    let run = wb_state(&bench, &["clean", "-q"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let out = text_of(&run.stdout);
    assert!(
        out.lines()
            .any(|line| line == format!("Bringing in {}: 1 commit not taken", folder.display())),
        "{}",
        out
    );
    assert!(!out.contains("Brought in"), "{}", out);
    let tip = bench
        .git_text(&["rev-parse", &format!("refs/heads/{}", branch)])
        .trim()
        .to_string();
    assert_eq!(bench.git_text(&["log", "-1", "--format=%s", &tip]).trim(), "Work kept");
    // The push is what a person does next: `-q` does not leave it out, and nothing is pushed (#658).
    let err = text_of(&run.stderr);
    assert!(
        err.contains(&format!("to push the branch, run:\n  git push origin {}\n", branch)),
        "{}",
        err
    );
    assert_eq!(refs_of(&origin), "", "{}", err);
}

// ---- The review of #697: the words of data are said as they are ----

/// The subjects of the commits on `branch`, newest first.
fn subjects_on(bench: &Bench, branch: &str) -> Vec<String> {
    bench
        .git_text(&["log", "--format=%s", &format!("refs/heads/{}", branch)])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn test_WB_VIEW_354_a_commit_subject_and_a_branch_that_say_take_back_come_out_as_they_are() {
    let (bench, origin) = pushing();
    let (folder, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-54",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(
        &folder,
        "src/new.c",
        "int kept;\n",
        "Take back the brake test that was taken back",
    );
    // The branch of the start, named with the words of a take-back.
    let lines = read(&session.join("folder"));
    let branch_line = lines.lines().find(|line| line.starts_with("branch: ")).unwrap();
    fs::write(
        session.join("folder"),
        lines.replace(branch_line, "branch: refs/heads/take-back-54"),
    )
    .unwrap();

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let (out, err) = (text_of(&run.stdout), text_of(&run.stderr));
    // The data, as it is: the subject, the branch, and the command that pushes it.
    assert!(err.contains("Take back the brake test that was taken back"), "{}", err);
    assert!(err.contains("\n  git push origin take-back-54\n"), "{}", err);
    assert!(
        !err.contains("Bring in the brake test") && !err.contains("bring-in-54"),
        "{}",
        err
    );
    assert!(
        out.lines()
            .any(|line| line == format!("Brought in 1 commit from {} onto take-back-54", folder.display())),
        "{}",
        out
    );
    assert_eq!(
        subjects_on(&bench, "take-back-54").first().map(String::as_str),
        Some("Take back the brake test that was taken back")
    );
    // Said, and not run (#658).
    assert_eq!(refs_of(&origin), "", "{}", err);
    // The words of `wb clean` still bring in.
    assert!(err.contains("will bring in "), "{}", err);
    assert!(!err.contains("will take back"), "{}", err);
}

/// A kept view of the build of 54 whose commit changes `src/brake.c`, a path of the checkout, with the plan's branch
/// checked out there: the second look of #697, f1.
fn kept_build_of_brake(bench: &Bench) -> PathBuf {
    let (folder, _) = keep(
        bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-54",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/brake.c", "int brake(void) { return 9; }\n", "Work kept");
    folder
}

/// The words of WB-VIEW-354 that `wb clean` never says of its own.
fn says_no_take_back(said: &str) {
    let lower = said.to_lowercase();
    for word in ["take back", "taken back", "take-back", "took back", "taking back"] {
        assert!(!lower.contains(word), "{:?} in {}", word, said);
    }
}

#[test]
fn test_WB_VIEW_354_a_local_change_in_the_way_of_a_bring_in_is_said_as_a_bring_in() {
    let (bench, _origin) = pushing();
    let folder = kept_build_of_brake(&bench);
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 10; }\n");

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(folder.exists());
    let (out, err) = (text_of(&run.stdout), text_of(&run.stderr));
    assert!(
        err.contains("a local change is in the way") && err.contains("so nothing is brought in: src/brake.c"),
        "{}",
        err
    );
    assert!(err.contains("and bring in again"), "{}", err);
    says_no_take_back(&format!("{}{}", out, err));
}

#[test]
fn test_WB_VIEW_354_a_branch_moved_on_in_the_way_of_a_bring_in_is_said_as_a_bring_in() {
    let (bench, _origin) = pushing();
    let folder = kept_build_of_brake(&bench);
    put(&bench.repo.path, "src/brake.c", "int brake(void) { return 10; }\n");
    git(&bench.repo.path, &["commit", "-q", "-a", "-m", "Moved on"]);

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(folder.exists());
    let (out, err) = (text_of(&run.stdout), text_of(&run.stderr));
    assert!(
        err.contains("moved on") && err.contains("so nothing is brought in"),
        "{}",
        err
    );
    says_no_take_back(&format!("{}{}", out, err));
}

#[test]
fn test_WB_VIEW_354_a_branch_checked_out_in_another_worktree_is_said_as_a_bring_in() {
    let (bench, _origin) = pushing();
    let folder = kept_build_of_brake(&bench);
    let tree = bench.state.path.join("other-tree");
    git(&bench.repo.path, &["checkout", "-q", "--detach"]);
    git(
        &bench.repo.path,
        &["worktree", "add", "-q", tree.to_str().unwrap(), "plan-54"],
    );

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(folder.exists());
    let (out, err) = (text_of(&run.stdout), text_of(&run.stderr));
    assert!(
        err.contains("is checked out in the worktree") && err.contains("so nothing is brought in"),
        "{}",
        err
    );
    says_no_take_back(&format!("{}{}", out, err));
}

#[test]
fn test_WB_VIEW_352_a_commit_refused_keeps_the_view_pushes_nothing_and_ends_with_1() {
    let (bench, origin) = pushing();
    let (folder, _session) = kept_build(&bench);
    // A second commit, outside `changes`: it is refused.
    commit_in(&folder, "outside.txt", "out\n", "Outside");

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(err.contains("limit: refused, and not taken"), "{}", err);
    assert!(err.contains("nothing is pushed"), "{}", err);
    assert_eq!(refs_of(&origin), "", "{}", err);
    assert_eq!(called(&bench, "draft"), 0, "{:?}", bench.calls());
    assert!(folder.exists(), "{}", err);
}

#[test]
fn test_WB_VIEW_353_with_no_description_kept_clean_names_the_file_of_the_start_folder() {
    let (bench, _origin) = pushing();
    let (_folder, session) = kept_build(&bench);

    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        err.contains(&format!(
            "no description was kept by its start in {}",
            session.join("description").display()
        )),
        "{}",
        err
    );
    assert!(!err.contains("/run/watchbill/description"), "{}", err);
}

#[test]
fn test_WB_VIEW_353_a_description_kept_that_cannot_be_read_is_named_by_the_file_of_the_start_folder() {
    let (bench, _origin) = pushing();
    let (folder, session) = kept_build(&bench);
    fs::write(session.join("description"), b"not \xff UTF-8\n").unwrap();

    let run = wb_state(&bench, &["clean"]);

    // As after a session (WB-PUSH-193): the description is said with why, nothing of it, and the work still comes in.
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        err.contains(&format!(
            "the description is not said: the description's file {} is not UTF-8 text",
            session.join("description").display()
        )),
        "{}",
        err
    );
    assert!(!err.contains("/run/watchbill/description"), "{}", err);
    assert!(!err.contains("not \u{fffd} UTF-8"), "{}", err);
    assert_eq!(called(&bench, "draft"), 0, "{:?}", bench.calls());
    assert!(!folder.exists(), "{}", err);
}

#[test]
fn test_WB_VIEW_352_a_fixer_view_is_kept_and_not_brought_in() {
    let (bench, origin) = pushing();
    let (folder, session) = keep(
        &bench,
        &Keep {
            session: "2026-11-22T100000Z-fixer-54",
            role: "fixer",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/new.c", "int kept;\n", "fixup: 54.review.f1");
    let branch = branch_of_start(&session);
    let before = bench.git_text(&["for-each-ref"]);

    let dry = wb_state(&bench, &["clean", "-n"]);
    let run = wb_state(&bench, &["clean"]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    for out in [text_of(&dry.stdout), text_of(&run.stdout)] {
        assert_eq!(
            out,
            format!(
                "Keeping {}: 1 commit not taken; a fixer's work is not brought in, as its answers went with its session: see `wb start fixer 54 --take-back`\n",
                folder.display()
            )
        );
    }
    assert_eq!(bench.git_text(&["for-each-ref"]), before, "{}", branch);
    assert_eq!(refs_of(&origin), "");
    assert!(folder.exists());
}

// ---- #658: wb pushes its own refs alone; the person pushes the plan's branch, and wb opens no change ----

/// The refs of the bare `origin` under `refs/watchbill/`, each as `<ref> <commit>`.
fn watchbill_refs_of(origin: &Folder) -> String {
    let run = Command::new("git")
        .arg("-C")
        .arg(&origin.path)
        .args(["for-each-ref", "--format=%(refname) %(objectname)", "refs/watchbill/"])
        .env_clear()
        .envs(env())
        .output()
        .unwrap();
    text_of(&run.stdout)
}

#[test]
fn test_WB_PUSH_191_after_a_build_no_branch_is_pushed_and_no_change_opened_where_watchbill_yml_has_both_patterns() {
    if !sandbox("test_WB_PUSH_191") {
        return;
    }
    let (bench, origin) = pushing();
    build_session(&bench, Some("What changed.\n"));

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert_eq!(bench.left("pushes"), "", "{}", err);
    assert_eq!(refs_of(&origin), "", "{}", err);
    assert_eq!(called(&bench, "draft"), 0, "{:?}", bench.calls());
    assert!(!err.contains("will push"), "{}", err);
    assert!(!err.contains("will open the change"), "{}", err);
    // `wb` still pushes its own ref, the plan's, as the stamp and the end of the session are pushed.
    let local = bench
        .git_text(&["rev-parse", "refs/watchbill/plans/54"])
        .trim()
        .to_string();
    assert!(
        watchbill_refs_of(&origin).contains(&format!("refs/watchbill/plans/54 {}", local)),
        "{}",
        watchbill_refs_of(&origin)
    );
}

#[test]
fn test_WB_VIEW_371_after_any_session_whose_commits_are_taken_back_the_push_command_is_said_and_not_run() {
    if !sandbox("test_WB_VIEW_371") {
        return;
    }
    let said_alone = |err: &str| err.lines().any(|line| line.trim() == "git push origin plan-54");
    // The coder, with both patterns of the change.
    let (bench, origin) = pushing();
    build_session(&bench, Some("What changed.\n"));

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    assert!(said_alone(&err), "{}", err);
    assert_eq!(bench.left("pushes"), "", "{}", err);
    assert_eq!(refs_of(&origin), "", "{}", err);

    // The tester, with no pattern of the change in watchbill.yml.
    let (bench, origin) = pushing();
    without_change_patterns(&bench);
    bench.session("echo 'int main(void) { return 1; }' > tests/test_brake.c && git commit -q -a -m 'A test'\n");
    let run = bench.start(&["start", "tester", "54"]);
    ok(&run);
    let err = text_of(&run.stderr);
    assert!(said_alone(&err), "{}", err);
    assert_eq!(bench.left("pushes"), "", "{}", err);
    assert_eq!(refs_of(&origin), "", "{}", err);

    // The fixer, with both patterns.
    let (bench, origin) = pushing();
    review_stamp(&bench);
    fs::write(bench.at("open"), "174\n").unwrap();
    fs::write(
        bench.at("cbodies-174"),
        bodies_of(&["[reviewer] 54 round 1 f1\n1. must src/brake.c:1 returns 1."]),
    )
    .unwrap();
    bench.session("echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'fixup: 54.review.f1'\n");
    let run = bench.start(&["start", "fixer", "54"]);
    ok(&run);
    let err = text_of(&run.stderr);
    assert!(said_alone(&err), "{}", err);
    assert_eq!(bench.left("pushes"), "", "{}", err);
    assert_eq!(refs_of(&origin), "", "{}", err);
}

#[test]
fn test_WB_VIEW_371_a_take_back_that_takes_commits_says_the_push_command_and_pushes_no_branch() {
    let bench = bench();
    without_change_patterns(&bench);
    let (folder, session) = kept_tester(&bench);
    let view = line_of(&read(&session.join("stamp")), "view").unwrap();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &[&format!(
            "[stamp] tester round 1\nview: {}\ntime: 2026-11-22T10:00:00Z",
            view
        )],
    );
    let stamp = bench
        .git_text(&["rev-parse", "refs/watchbill/plans/54"])
        .trim()
        .to_string();
    fs::write(
        session.join("stamp"),
        bench.git_text(&["log", "-1", "--format=%B", &stamp]),
    )
    .unwrap();
    commit_in(
        &folder,
        "tests/test_brake.c",
        "int main(void) { return 1; }\n",
        "The tests of 54",
    );
    let at_origin = git_in(&origin_of(&bench), &["for-each-ref", "refs/heads/"]).1;

    let run = take_back(&bench, &[]);

    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));
    let err = text_of(&run.stderr);
    assert!(
        err.lines().any(|line| line.trim() == "git push origin plan-54"),
        "{}",
        err
    );
    assert_eq!(
        git_in(&origin_of(&bench), &["for-each-ref", "refs/heads/"]).1,
        at_origin,
        "{}",
        err
    );
}

/// `watchbill.yml` with neither `change_of_branch` nor `draft_change`, committed.
fn without_change_patterns(bench: &Bench) {
    let yml: String = read(&config(&bench.repo.path))
        .lines()
        .filter(|line| !line.starts_with("change_of_branch:") && !line.starts_with("draft_change:"))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(config(&bench.repo.path), yml).unwrap();
    commit_config_keeping_refs(&bench.repo.path);
}

#[test]
fn test_WB_PUSH_193_after_a_coder_the_description_it_wrote_is_said_for_the_command_that_opens_the_change() {
    if !sandbox("test_WB_PUSH_193") {
        return;
    }
    let (bench, _origin) = pushing();
    build_session(&bench, Some("Brakes hold on a slope.\nWB-BRAKE-1 is met.\n"));

    let run = bench.start(&["start", "coder", "54"]);

    ok(&run);
    let err = text_of(&run.stderr);
    let draft = err
        .find("to open the change as a draft")
        .unwrap_or_else(|| panic!("{}", err));
    let said = err
        .find("wb start coder: the description the session wrote, to give the command that opens the change on standard input:\nBrakes hold on a slope.\nWB-BRAKE-1 is met.\n")
        .unwrap_or_else(|| panic!("{}", err));
    assert!(draft < said, "{}", err);
    assert_eq!(called(&bench, "draft"), 0, "{:?}", bench.calls());
}

#[test]
fn test_WB_PUSH_193_a_coder_that_wrote_no_description_or_one_that_is_refused_is_said_so() {
    if !sandbox("test_WB_PUSH_193") {
        return;
    }
    let (bench, _origin) = pushing();
    build_session(&bench, None);
    let run = bench.start(&["start", "coder", "54"]);
    ok(&run);
    let err = text_of(&run.stderr);
    assert!(
        err.contains("wb start coder: the session wrote no description: write one when you open the change."),
        "{}",
        err
    );

    // A description that holds `-` alone is refused, and nothing of it is said.
    let (bench, _origin) = pushing();
    build_session(&bench, Some("-"));
    let run = bench.start(&["start", "coder", "54"]);
    let err = text_of(&run.stderr);
    assert!(
        err.contains("wb start coder: the description is not said: the description's file"),
        "{}",
        err
    );
    assert!(!err.contains("standard input:\n-"), "{}", err);
}

#[test]
fn test_WB_CMD_333_no_push_given_to_start_ends_with_2_names_it_and_writes_nothing() {
    let bench = bench();
    let refs = bench.git_text(&["for-each-ref"]);
    for args in [
        &["start", "coder", "54", "--no-push"][..],
        &["start", "tester", "54", "--take-back", "--no-push"],
    ] {
        let run = start_unsandboxed(&bench, args);
        assert_eq!(code(&run), Some(2), "{:?}: {}", args, text_of(&run.stderr));
        assert_eq!(text_of(&run.stdout), "", "{:?}", args);
        assert!(
            text_of(&run.stderr).contains("'--no-push' is no longer known (#658)"),
            "{:?}: {}",
            args,
            text_of(&run.stderr)
        );
        assert!(!bench.any_posted() && !bench.started(), "{:?}", args);
        assert_eq!(bench.git_text(&["for-each-ref"]), refs, "{:?}", args);
    }
}

// ---- #371: the tester's paths and the project's tests are frozen for the build and the fix ----

/// The plan's file of 54 for the freeze: the change may change the folders `src` and `tests`, so that no commit of these
/// tests is refused as outside `changes`.
const FREEZE: &str = "issue: '54'
from: 3f0c1d9e
requirements: []
interface: |
  none
changes: [src, tests]
reads:
  tester: [include]
  coder: [include]
  reviewer: [include]
  fixer: [include]
existing_tests_changed: []
questions: []
";

/// `FREEZE` with `tests_in_source` of the paths given (WB-VIEW-375).
fn freeze_in_source(paths: &str) -> String {
    FREEZE.replace(
        "existing_tests_changed: []\n",
        &format!("existing_tests_changed: []\ntests_in_source: {}\n", paths),
    )
}

/// A stamp of `role` on the plan's ref of 54: its commit.
fn stamp_of(bench: &Bench, role: &str, round: u32) -> String {
    stamps_on_ref(&bench.repo.path, "54", &[&format!("[stamp] {} round {}", role, round)]);
    tip_of(bench, "refs/watchbill/plans/54")
}

/// The signed end of the session of `stamp`, as `wb start` writes it (#680): the commits it took back, oldest first.
fn end_naming(bench: &Bench, stamp: &str, taken: &[String]) {
    let named: String = taken.iter().map(|commit| format!("taken back: {}\n", commit)).collect();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &[&format!(
            "[end] {}\nbranch: plan-54\nhead: {}\nend: completed\n{}seconds: 5\n",
            stamp,
            bench.head(),
            named
        )],
    );
}

/// A commit on the branch checked out: each path written with its text, or removed where there is none. The commit.
fn commit_paths(bench: &Bench, subject: &str, work: &[(&str, Option<&str>)]) -> String {
    for (path, text) in work {
        match text {
            Some(text) => {
                put(&bench.repo.path, path, text);
                git(&bench.repo.path, &["add", "--", path]);
            }
            None => git(&bench.repo.path, &["rm", "-q", "--", path]),
        }
    }
    git(&bench.repo.path, &["commit", "-q", "-m", subject]);
    bench.head()
}

/// A session of the tester as `wb` leaves it: its stamp, its one commit on the branch, and its end naming it. The commit.
fn tester_round(bench: &Bench, round: u32, work: &[(&str, Option<&str>)]) -> String {
    let stamp = stamp_of(bench, "tester", round);
    let commit = commit_paths(bench, &format!("The tester's round {}", round), work);
    end_naming(bench, &stamp, std::slice::from_ref(&commit));
    commit
}

const TESTED: &str = "int main(void) { return 5; }\n";

/// The bench of `FREEZE` after a tester's round that changed `tests/test_brake.c`: the bench and the tester's commit.
fn frozen() -> (Bench, String) {
    let bench = bench_for(FREEZE);
    let tester = tester_round(&bench, 1, &[("tests/test_brake.c", Some(TESTED))]);
    (bench, tester)
}

/// The line of `wb` that refuses the commit of the view with `subject`.
fn refusal_of(run: &Output, subject: &str) -> String {
    let err = text_of(&run.stderr);
    err.lines()
        .find(|line| line.contains("refused, and not taken: the commit ") && line.contains(subject))
        .unwrap_or_else(|| panic!("{} is not refused: {}", subject, err))
        .to_string()
}

/// Refused as a limit with 1: the line names the commit of the view, each of `named`, and, where `tester` is given, the
/// tester's commit; the branch is where it was, and the view is kept and named.
fn frozen_back(bench: &Bench, run: &Output, head: &str, subject: &str, named: &[&str], tester: Option<&str>) {
    refused_back(bench, run, head, &[subject]);
    let line = refusal_of(run, subject);
    for name in named {
        assert!(line.contains(name), "{} not in: {}", name, line);
    }
    if let Some(tester) = tester {
        assert!(
            line.contains(&tester[..7]),
            "the tester's commit {} not in: {}",
            tester,
            line
        );
    }
}

/// A session that commits `text` to `path`, with `subject`.
fn writes(path: &str, text: &str, subject: &str) -> String {
    format!("mkdir -p $(dirname {path}) && echo '{text}' > {path} && git add {path} && git commit -q -m '{subject}'\n")
}

/// A session that removes `path`, with `subject`.
fn removes(path: &str, subject: &str) -> String {
    format!("git rm -q {path} && git commit -q -m '{subject}'\n")
}

#[test]
fn test_WB_VIEW_179_a_build_that_changes_a_file_the_tester_committed_is_refused_naming_the_path_and_the_tester_s_commit(
) {
    if !sandbox("test_WB_VIEW_179") {
        return;
    }
    let (bench, tester) = frozen();
    let head = bench.head();
    bench.session(&writes("tests/test_brake.c", "int weak;", "Weaken the test"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "Weaken the test",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    assert_eq!(read(&bench.repo.path.join("tests/test_brake.c")), TESTED);
}

#[test]
fn test_WB_VIEW_179_neither_the_refused_commit_nor_a_later_one_comes_back_and_the_ones_before_it_do() {
    if !sandbox("test_WB_VIEW_179") {
        return;
    }
    let (bench, _tester) = frozen();
    let head = bench.head();
    // The refused commit also changes a free path: nothing of it comes back.
    bench.session(&format!(
        "{}echo 'int weak;' > tests/test_brake.c && echo 'int half;' > src/half.c && git add src/half.c tests/test_brake.c && git commit -q -m 'Second, refused'\n{}",
        writes("src/brake.c", "int brake(void) { return 2; }", "First, kept"),
        writes("src/new.c", "int fresh;", "Third, after it"),
    ));

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    refusal_of(&run, "Second, refused");
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "First, kept\n"
    );
    assert!(!bench.repo.path.join("src/half.c").exists());
    assert!(!bench.repo.path.join("src/new.c").exists());
    assert_eq!(read(&bench.repo.path.join("tests/test_brake.c")), TESTED);
    assert_eq!(bench.below("views").len(), 1);
}

#[test]
fn test_WB_VIEW_179_the_refusal_names_the_commit_of_the_tester_that_changed_the_path_among_its_rounds() {
    if !sandbox("test_WB_VIEW_179") {
        return;
    }
    let (bench, first) = frozen();
    let second = tester_round(&bench, 2, &[("tests/other.c", Some("int other;\n"))]);
    let head = bench.head();
    bench.session(&writes("tests/test_brake.c", "int weak;", "Weaken the first"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "Weaken the first",
        &["tests/test_brake.c"],
        Some(&first),
    );
    let line = refusal_of(&run, "Weaken the first");
    assert!(!line.contains(&second[..7]), "{}", line);
}

#[test]
fn test_WB_VIEW_180_a_build_that_deletes_a_file_the_tester_committed_is_refused() {
    if !sandbox("test_WB_VIEW_180") {
        return;
    }
    let (bench, tester) = frozen();
    let head = bench.head();
    bench.session(&format!(
        "{}{}",
        removes("tests/test_brake.c", "Remove the test"),
        writes("src/new.c", "int fresh;", "After it")
    ));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "Remove the test",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    assert_eq!(read(&bench.repo.path.join("tests/test_brake.c")), TESTED);
    assert!(!bench.repo.path.join("src/new.c").exists());
}

#[test]
fn test_WB_VIEW_231_a_build_that_adds_a_file_where_the_tester_deleted_one_is_refused() {
    if !sandbox("test_WB_VIEW_231") {
        return;
    }
    let bench = bench_for(FREEZE);
    let tester = tester_round(&bench, 1, &[("tests/test_brake.c", None)]);
    let head = bench.head();
    bench.session(&writes("tests/test_brake.c", "int back;", "Bring the test back"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "Bring the test back",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    assert!(!bench.repo.path.join("tests/test_brake.c").exists());
}

#[test]
fn test_WB_VIEW_231_a_build_that_adds_a_file_at_a_path_the_tester_changed_and_that_is_gone_since_is_refused() {
    if !sandbox("test_WB_VIEW_231") {
        return;
    }
    let bench = bench_for(FREEZE);
    let tester = tester_round(&bench, 1, &[("tests/gone.c", Some("int gone;\n"))]);
    commit_paths(&bench, "A person removes it", &[("tests/gone.c", None)]);
    let head = bench.head();
    bench.session(&writes("tests/gone.c", "int again;", "Add it again"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(&bench, &run, &head, "Add it again", &["tests/gone.c"], Some(&tester));
    assert!(!bench.repo.path.join("tests/gone.c").exists());
}

/// A fixer's round after a tester's round that changed `tests/test_brake.c`, with a finding that names that test: the
/// session runs `work`, whose commits are fixups of the finding. The bench and the tester's commit.
fn fixing_a_frozen_test(work: &str) -> (Bench, Folder, String) {
    let (bench, origin) = pushing();
    let tester = tester_round(&bench, 1, &[("tests/test_brake.c", Some(TESTED))]);
    fixing(
        &bench,
        "1. must tests/test_brake.c:1 returns the wrong value.\n",
        work,
        "54.review.f1: fixed\n",
    );
    (bench, origin, tester)
}

const FIX_THE_TEST: &str = "echo 'int weak;' > tests/test_brake.c && git commit -q -a -m 'fixup: 54.review.f1'";

#[test]
fn test_WB_VIEW_181_a_fixup_that_changes_the_tester_s_test_is_refused_also_where_its_finding_names_it() {
    if !sandbox("test_WB_VIEW_181") {
        return;
    }
    let (bench, _origin, tester) = fixing_a_frozen_test(FIX_THE_TEST);
    let head = bench.head();

    let run = bench.start(&["start", "fixer", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    assert_eq!(read(&bench.repo.path.join("tests/test_brake.c")), TESTED);
}

#[test]
fn test_WB_VIEW_181_a_fixup_that_deletes_the_tester_s_test_is_refused() {
    if !sandbox("test_WB_VIEW_181") {
        return;
    }
    let (bench, _origin, tester) =
        fixing_a_frozen_test("git rm -q tests/test_brake.c && git commit -q -m 'fixup: 54.review.f1'");
    let head = bench.head();

    let run = bench.start(&["start", "fixer", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    assert_eq!(read(&bench.repo.path.join("tests/test_brake.c")), TESTED);
}

#[test]
fn test_WB_VIEW_231_a_fix_that_adds_a_file_where_the_tester_deleted_one_is_refused() {
    if !sandbox("test_WB_VIEW_231") {
        return;
    }
    let (bench, _origin) = pushing();
    let tester = tester_round(&bench, 1, &[("tests/test_brake.c", None)]);
    fixing(
        &bench,
        "1. must tests/test_brake.c is gone.\n",
        "mkdir -p tests && echo 'int back;' > tests/test_brake.c && git add tests/test_brake.c && git commit -q -m 'fixup: 54.review.f1'",
        "54.review.f1: fixed\n",
    );
    let head = bench.head();

    let run = bench.start(&["start", "fixer", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    assert!(!bench.repo.path.join("tests/test_brake.c").exists());
}

#[test]
fn test_WB_VIEW_232_every_path_of_every_commit_of_the_tester_is_frozen() {
    if !sandbox("test_WB_VIEW_232") {
        return;
    }
    // One session of the tester with two commits, the second of two paths, one of them no test by its name.
    let bench = bench_for(FREEZE);
    let stamp = stamp_of(&bench, "tester", 1);
    let first = commit_paths(&bench, "Tests, first", &[("tests/one.c", Some("int one;\n"))]);
    let second = commit_paths(
        &bench,
        "Tests, second",
        &[
            ("tests/two.c", Some("int two;\n")),
            ("src/helper.c", Some("int helper;\n")),
        ],
    );
    end_naming(&bench, &stamp, &[first, second.clone()]);
    let head = bench.head();
    bench.session(&writes("src/helper.c", "int changed;", "Change the helper"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "Change the helper",
        &["src/helper.c"],
        Some(&second),
    );
}

#[test]
fn test_WB_VIEW_232_what_the_session_writes_or_says_does_not_take_a_path_from_the_tester_s() {
    if !sandbox("test_WB_VIEW_232") {
        return;
    }
    let (bench, tester) = frozen();
    let head = bench.head();
    bench.session(
        "echo 'The tester changed no path.' > /run/watchbill/description\n\
         echo 'int weak;' > tests/test_brake.c && git commit -q -a -m 'Not a path of the tester' -m 'taken back: none'\n",
    );

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "Not a path of the tester",
        &["tests/test_brake.c"],
        Some(&tester),
    );
}

#[test]
fn test_WB_VIEW_245_the_tester_s_commits_are_those_the_ends_of_its_sessions_name_and_no_note_or_subject_makes_one() {
    if !sandbox("test_WB_VIEW_245") {
        return;
    }
    let bench = bench_for(FREEZE);
    // A commit that calls itself the tester's, with a note that says so, and no end of a tester's session names it.
    let claimed = commit_paths(
        &bench,
        "The tester's tests",
        &[("src/brake.c", Some("int brake(void) { return 4; }\n"))],
    );
    git(
        &bench.repo.path,
        &["notes", "--ref=watchbill", "add", "-m", "role: tester", &claimed],
    );
    // A commit that the end of another role's session names.
    let stamp = stamp_of(&bench, "coder", 1);
    let built = commit_paths(&bench, "The build's own", &[("src/new.c", Some("int fresh;\n"))]);
    end_naming(&bench, &stamp, &[built]);
    // The tester's, which says nothing of it.
    let stamp = stamp_of(&bench, "tester", 1);
    let tester = commit_paths(&bench, "More", &[("tests/test_brake.c", Some(TESTED))]);
    end_naming(&bench, &stamp, std::slice::from_ref(&tester));
    let head = bench.head();
    bench.session(&format!(
        "echo 'int brake(void) {{ return 6; }}' > src/brake.c && echo 'int newer;' > src/new.c && git commit -q -a -m 'Free paths'\n{}",
        writes("tests/test_brake.c", "int weak;", "The path of the tester")
    ));

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let line = refusal_of(&run, "The path of the tester");
    assert!(
        line.contains("tests/test_brake.c") && line.contains(&tester[..7]),
        "{}",
        line
    );
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "Free paths\n"
    );
}

#[test]
fn test_WB_VIEW_246_start_coder_refuses_before_anything_is_posted_where_a_tester_s_session_has_no_end() {
    if !sandbox("test_WB_VIEW_246") {
        return;
    }
    let bench = bench_for(FREEZE);
    let stamp = stamp_of(&bench, "tester", 1);
    commit_paths(&bench, "The tester's tests", &[("tests/test_brake.c", Some(TESTED))]);
    bench.session(&writes("src/new.c", "int fresh;", "A new file"));
    let head = bench.head();
    let ledger = tip_of(&bench, "refs/watchbill/plans/54");

    let run = bench.start(&["start", "coder", "54", "--ignore-held"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    let limit = format!(
        "limit: the session of the tester {} has no end that counts",
        &stamp[..12]
    );
    assert!(
        err.lines().any(|line| line.contains(&limit)),
        "it does not say why: {}",
        err
    );
    assert!(!err.contains("guard:"), "the held guard refused it: {}", err);
    assert!(!bench.started() && !bench.any_posted(), "{:?}", bench.calls());
    assert_eq!(tip_of(&bench, "refs/watchbill/plans/54"), ledger, "{}", err);
    assert_eq!(bench.head(), head);
}

#[test]
fn test_WB_VIEW_246_start_fixer_refuses_before_anything_is_posted_where_a_tester_s_session_has_no_end() {
    if !sandbox("test_WB_VIEW_246") {
        return;
    }
    let (bench, _origin) = pushing();
    stamp_of(&bench, "tester", 1);
    commit_paths(&bench, "The tester's tests", &[("tests/test_brake.c", Some(TESTED))]);
    fixing(
        &bench,
        "1. must src/brake.c:1 returns 1.\n",
        FIXUP_1,
        "54.review.f1: fixed\n",
    );
    let head = bench.head();
    let ledger = tip_of(&bench, "refs/watchbill/plans/54");

    let run = bench.start(&["start", "fixer", "54"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(err.contains("tester"), "it does not say why: {}", err);
    assert!(!bench.started() && !bench.any_posted(), "{:?}", bench.calls());
    assert_eq!(bench.left("posted-change-174"), "");
    assert_eq!(tip_of(&bench, "refs/watchbill/plans/54"), ledger, "{}", err);
    assert_eq!(bench.head(), head);
}

/// `wb start coder` refuses with 1 before anything is posted or written, and says why: the words hold `tester`.
fn coder_refused_before_anything(bench: &Bench, case: &str) {
    bench.session(&writes("src/new.c", "int fresh;", "A new file"));
    let head = bench.head();
    let ledger = tip_of(bench, "refs/watchbill/plans/54");

    let run = bench.start(&["start", "coder", "54"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}: {}", case, err);
    assert!(err.contains("tester"), "{}: it does not say why: {}", case, err);
    assert!(!bench.started() && !bench.any_posted(), "{}: {:?}", case, bench.calls());
    assert_eq!(tip_of(bench, "refs/watchbill/plans/54"), ledger, "{}: {}", case, err);
    assert_eq!(bench.head(), head, "{}", case);
}

/// The end of the session of `stamp` on the plan's ref of 54, with `lines` after its first line.
fn end_with(bench: &Bench, stamp: &str, lines: &str) {
    stamps_on_ref(&bench.repo.path, "54", &[&format!("[end] {}\n{}", stamp, lines)]);
}

#[test]
fn test_WB_VIEW_246_start_coder_refuses_where_the_end_of_a_tester_s_session_names_no_branch_and_no_head() {
    if !sandbox("test_WB_VIEW_246") {
        return;
    }
    // The view was kept. In the second case its commit was taken back later, and stands on the branch.
    for taken_later in [false, true] {
        let bench = bench_for(FREEZE);
        let stamp = stamp_of(&bench, "tester", 1);
        end_with(&bench, &stamp, "end: completed\nseconds: 5\n");
        if taken_later {
            commit_paths(&bench, "The tester's tests", &[("tests/test_brake.c", Some(TESTED))]);
        }
        coder_refused_before_anything(&bench, if taken_later { "taken back later" } else { "kept" });
    }
}

#[test]
fn test_WB_VIEW_246_start_coder_refuses_where_the_end_of_a_tester_s_session_is_from_before_the_lines_taken_back() {
    if !sandbox("test_WB_VIEW_246") {
        return;
    }
    // An end written before #680 holds no line `taken back:` and no line `seconds:`; before #415, no line `end:`.
    for end in ["end: completed\n", ""] {
        let bench = bench_for(FREEZE);
        let stamp = stamp_of(&bench, "tester", 1);
        commit_paths(&bench, "The tester's tests", &[("tests/test_brake.c", Some(TESTED))]);
        end_with(
            &bench,
            &stamp,
            &format!("branch: plan-54\nhead: {}\n{}", bench.head(), end),
        );
        coder_refused_before_anything(&bench, end);
    }
}

#[test]
fn test_WB_VIEW_246_start_coder_refuses_where_the_end_of_a_tester_s_session_names_a_commit_no_longer_on_the_branch() {
    if !sandbox("test_WB_VIEW_246") {
        return;
    }
    let bench = bench_for(FREEZE);
    let named = tester_round(&bench, 1, &[("tests/test_brake.c", Some(TESTED))]);
    // The commit is written again, as after a rebase: the one the end names is on the branch no more.
    git(
        &bench.repo.path,
        &["commit", "-q", "--amend", "-m", "The tester's tests, rebased"],
    );
    assert_ne!(bench.head(), named);

    coder_refused_before_anything(&bench, "rebased");
}

#[test]
fn test_WB_VIEW_246_start_coder_goes_on_after_a_tester_s_session_that_committed_nothing() {
    // A guard: it holds before the change too.
    if !sandbox("test_WB_VIEW_246") {
        return;
    }
    let bench = bench_for(FREEZE);
    let stamp = stamp_of(&bench, "tester", 1);
    end_naming(&bench, &stamp, &[]);
    bench.session(&writes("src/new.c", "int fresh;", "A new file"));

    ok(&bench.start(&["start", "coder", "54"]));

    assert!(bench.started());
    assert_eq!(subjects(&bench, 1), vec!["A new file"]);
}

/// The bench of `FREEZE` with `tests: <list>` in `watchbill.yml` of `HEAD`, and no session of the tester.
fn with_tests(list: &str) -> Bench {
    let bench = bench_for(FREEZE);
    with_line(&bench, &format!("tests: {}", list));
    bench
}

#[test]
fn test_WB_VIEW_182_a_build_that_changes_a_path_under_tests_is_refused_naming_it() {
    if !sandbox("test_WB_VIEW_182") {
        return;
    }
    let bench = with_tests("[tests]");
    let head = bench.head();
    bench.session(&format!(
        "{}{}",
        writes("tests/test_brake.c", "int weak;", "Change a test"),
        writes("src/new.c", "int fresh;", "After it")
    ));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(&bench, &run, &head, "Change a test", &["tests/test_brake.c"], None);
    assert!(!bench.repo.path.join("src/new.c").exists());
}

#[test]
fn test_WB_VIEW_182_a_build_that_deletes_a_path_under_tests_is_refused() {
    if !sandbox("test_WB_VIEW_182") {
        return;
    }
    let bench = with_tests("[tests]");
    let head = bench.head();
    bench.session(&removes("tests/test_brake.c", "Remove a test"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(&bench, &run, &head, "Remove a test", &["tests/test_brake.c"], None);
    assert!(bench.repo.path.join("tests/test_brake.c").exists());
}

#[test]
fn test_WB_VIEW_182_a_new_file_under_tests_comes_back_and_is_frozen_for_the_session_after() {
    if !sandbox("test_WB_VIEW_182") {
        return;
    }
    let bench = with_tests("[tests]");
    // The branch did not hold it when the session started: also a later commit of the same session may change it.
    bench.session(&format!(
        "{}{}",
        writes("tests/added.c", "int first;", "A new test"),
        writes("tests/added.c", "int second;", "The new test again")
    ));
    ok(&bench.start(&["start", "coder", "54"]));
    assert_eq!(read(&bench.repo.path.join("tests/added.c")), "int second;\n");

    let head = bench.head();
    bench.session(&writes("tests/added.c", "int third;", "In the next session"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(&bench, &run, &head, "In the next session", &["tests/added.c"], None);
}

#[test]
fn test_WB_VIEW_182_a_fix_that_changes_a_path_under_tests_is_refused_also_where_its_finding_names_it() {
    if !sandbox("test_WB_VIEW_182") {
        return;
    }
    let (bench, _origin) = pushing();
    with_line(&bench, "tests: [tests]");
    fixing(
        &bench,
        "1. must tests/test_brake.c:1 returns the wrong value.\n",
        FIX_THE_TEST,
        "54.review.f1: fixed\n",
    );
    let head = bench.head();

    let run = bench.start(&["start", "fixer", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        None,
    );
}

#[test]
fn test_WB_VIEW_182_tests_is_read_from_head_and_not_from_what_the_session_leaves_in_the_checkout() {
    let bench = with_tests("[tests]");
    let head = bench.head();
    // As only a session outside the sandbox could: it commits in its view and takes `tests` out of the checkout's file.
    bench.session("(cd \"$VIEW\" && echo 'int weak;' > tests/test_brake.c && git -c commit.gpgsign=false commit -q -a -m 'Change a test') && sed -i '/^tests:/d' .watchbill/watchbill.yml\n");

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(
        refusal_of(&run, "Change a test").contains("tests/test_brake.c"),
        "{}",
        err
    );
    assert_eq!(bench.head(), head);
}

#[test]
fn test_WB_VIEW_182_a_build_that_changes_a_test_named_in_existing_tests_changed_is_refused() {
    if !sandbox("test_WB_VIEW_182") {
        return;
    }
    let bench = bench_for(&FREEZE.replace(
        "existing_tests_changed: []",
        "existing_tests_changed: ['test_brake_returns_0: the brake returns 5']",
    ));
    with_line(&bench, "tests: [tests]");
    let head = bench.head();
    bench.session(&writes("tests/test_brake.c", "int weak;", "The named test"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(&bench, &run, &head, "The named test", &["tests/test_brake.c"], None);
}

#[test]
fn test_WB_VIEW_182_a_tester_that_changes_a_test_named_in_existing_tests_changed_is_not_refused() {
    // A guard: it holds before the change too.
    if !sandbox("test_WB_VIEW_182") {
        return;
    }
    let bench = bench_for(&FREEZE.replace(
        "existing_tests_changed: []",
        "existing_tests_changed: ['test_brake_returns_0: the brake returns 5']",
    ));
    with_line(&bench, "tests: [tests]");
    bench.session(&writes(
        "tests/test_brake.c",
        "int main(void) { return 5; }",
        "The test, changed",
    ));

    ok(&bench.start(&["start", "tester", "54"]));

    assert_eq!(subjects(&bench, 1), vec!["The test, changed"]);
    assert_eq!(read(&bench.repo.path.join("tests/test_brake.c")), TESTED);
}

#[test]
fn test_WB_VIEW_248_an_entry_of_tests_is_a_file_or_a_folder_and_no_pattern() {
    if !sandbox("test_WB_VIEW_248") {
        return;
    }
    // A pattern, a file, and the start of a file's name.
    let bench = with_tests("['tests/*.c', src/brake.c, src/ne]");
    commit_file(&bench, "src/new.c", "int old;\n");
    let head = bench.head();
    bench.session(&format!(
        "{}{}",
        "echo 'int a;' > tests/test_brake.c && echo 'int b;' > src/new.c && git commit -q -a -m 'No entry names these'\n",
        writes("src/brake.c", "int c;", "The file named")
    ));

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        refusal_of(&run, "The file named").contains("src/brake.c"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "No entry names these\n"
    );
}

#[test]
fn test_WB_VIEW_248_a_folder_entry_of_tests_covers_the_paths_below_it() {
    if !sandbox("test_WB_VIEW_248") {
        return;
    }
    let bench = bench_for(FREEZE);
    commit_file(&bench, "tests/deep/er/a.c", "int a;\n");
    with_line(&bench, "tests: [tests]");
    let head = bench.head();
    bench.session(&writes("tests/deep/er/a.c", "int weak;", "Deep below"));

    let run = bench.start(&["start", "coder", "54"]);

    frozen_back(&bench, &run, &head, "Deep below", &["tests/deep/er/a.c"], None);
}

/// A view of the build for 54 kept with no end of its session, as where `wb` was ended, with one commit that writes
/// `src/brake.c`; then the take-back. The run and the head of the branch before it.
fn take_back_of_a_build_that_writes_brake(bench: &Bench) -> (Output, String) {
    let (folder, _) = keep(
        bench,
        &Keep {
            session: "2026-11-22T100000Z-coder-54",
            role: "coder",
            round: 1,
            commits: &[],
            uncommitted: &[],
            outcome: RAN,
        },
    );
    commit_in(&folder, "src/brake.c", "int weak;\n", "In a kept view");
    let head = bench.head();
    let run = bench.start(&["start", "coder", "54", "--take-back"]);
    (run, head)
}

#[test]
fn test_WB_VIEW_247_a_take_back_of_a_build_refuses_a_commit_that_changes_a_path_of_the_tester() {
    let bench = bench_for(FREEZE);
    let tester = tester_round(&bench, 1, &[("src/brake.c", Some("int tested;\n"))]);

    let (run, head) = take_back_of_a_build_that_writes_brake(&bench);

    frozen_back(&bench, &run, &head, "In a kept view", &["src/brake.c"], Some(&tester));
}

#[test]
fn test_WB_VIEW_247_a_take_back_of_a_build_refuses_a_commit_that_changes_a_path_under_tests() {
    let bench = with_tests("[src/brake.c]");

    let (run, head) = take_back_of_a_build_that_writes_brake(&bench);

    frozen_back(&bench, &run, &head, "In a kept view", &["src/brake.c"], None);
}

#[test]
fn test_WB_VIEW_247_a_take_back_of_a_build_refuses_a_file_added_where_the_tester_deleted_one() {
    let bench = bench_for(FREEZE);
    let tester = tester_round(&bench, 1, &[("src/brake.c", None)]);

    let (run, head) = take_back_of_a_build_that_writes_brake(&bench);

    frozen_back(&bench, &run, &head, "In a kept view", &["src/brake.c"], Some(&tester));
    assert!(!bench.repo.path.join("src/brake.c").exists());
}

#[test]
fn test_WB_VIEW_247_a_take_back_of_a_fixer_s_view_refuses_as_the_end_of_its_session_did() {
    if !sandbox("test_WB_VIEW_247") {
        return;
    }
    let (bench, _origin, tester) = fixing_a_frozen_test(FIX_THE_TEST);
    let head = bench.head();
    assert_eq!(code(&bench.start(&["start", "fixer", "54"])), Some(1));

    let run = bench.start(&["start", "fixer", "54", "--take-back"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        Some(&tester),
    );
}

/// The bench of issue 99, which has no plan's file, with `tests: [tests]`.
fn on_99_with_tests() -> Bench {
    let bench = on_99();
    with_line(&bench, "tests: [tests]");
    bench
}

#[test]
fn test_WB_VIEW_249_a_role_with_no_plan_s_file_is_refused_a_change_or_a_deletion_under_tests() {
    if !sandbox("test_WB_VIEW_249") {
        return;
    }
    for (role, work) in [
        ("coder", writes("tests/test_brake.c", "int weak;", "Second, refused")),
        ("coder", removes("tests/test_brake.c", "Second, refused")),
        ("tester", writes("tests/test_brake.c", "int weak;", "Second, refused")),
    ] {
        let bench = on_99_with_tests();
        let head = bench.head();
        bench.session(&format!(
            "{}{}{}",
            writes("src/first.c", "int first;", "First, kept"),
            work,
            writes("src/third.c", "int third;", "Third, after it")
        ));

        let run = bench.start(&["start", role, "99"]);

        assert_eq!(code(&run), Some(1), "{} {}: {}", role, work, text_of(&run.stderr));
        assert!(
            refusal_of(&run, "Second, refused").contains("tests/test_brake.c"),
            "{}",
            text_of(&run.stderr)
        );
        assert_eq!(
            bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
            "First, kept\n"
        );
        assert!(!bench.repo.path.join("src/third.c").exists());
        assert_eq!(
            read(&bench.repo.path.join("tests/test_brake.c")),
            "int main(void) { return 0; }\n"
        );
    }
}

#[test]
fn test_WB_VIEW_249_a_new_file_under_tests_of_a_role_with_no_plan_s_file_comes_back() {
    // A guard: it holds before the change too.
    if !sandbox("test_WB_VIEW_249") {
        return;
    }
    let bench = on_99_with_tests();
    bench.session(&format!(
        "{}{}",
        writes("tests/added.c", "int first;", "A new test"),
        writes("tests/added.c", "int second;", "The new test again")
    ));

    ok(&bench.start(&["start", "coder", "99"]));

    assert_eq!(subjects(&bench, 2), vec!["The new test again", "A new test"]);
}

#[test]
fn test_WB_VIEW_183_a_build_that_keeps_off_the_tester_s_paths_and_tests_comes_back() {
    // A guard: it holds before the change too.
    if !sandbox("test_WB_VIEW_183") {
        return;
    }
    let (bench, _tester) = frozen();
    with_line(&bench, "tests: [tests]");
    let head = bench.head();
    bench.session(
        "echo 'int brake(void) { return 2; }' > src/brake.c\n\
         git add src/brake.c && GIT_AUTHOR_NAME='Grace Hopper' GIT_AUTHOR_EMAIL=grace@example.org git commit -q -m 'First: brake returns 2'\n\
         echo 'int fresh;' > src/new.c\n\
         git add src/new.c && git commit -q -m 'Second: a new file' -m 'With a body.'\n",
    );

    ok(&bench.start(&["start", "coder", "54"]));

    assert_eq!(
        bench.git_text(&["log", "--format=%an <%ae>|%B|", &format!("{}..HEAD", head)]),
        "Ada Lovelace <ada@example.org>|Second: a new file\n\nWith a body.\n|\nGrace Hopper <grace@example.org>|First: brake returns 2\n|\n"
    );
    assert_eq!(bench.git_text(&["status", "--porcelain"]), "");
    assert_eq!(bench.below("views").len(), 0);
}

#[test]
fn test_WB_VIEW_185_with_no_tests_start_coder_goes_on_with_the_tester_s_paths_frozen() {
    if !sandbox("test_WB_VIEW_185") {
        return;
    }
    let (bench, tester) = frozen();
    assert!(!read(&config(&bench.repo.path))
        .lines()
        .any(|line| line.starts_with("tests:")));
    commit_file(&bench, "tests/not_the_tester_s.c", "int old;\n");
    let head = bench.head();
    bench.session(&format!(
        "{}{}",
        writes("tests/not_the_tester_s.c", "int new;", "A test of no tester"),
        writes("tests/test_brake.c", "int weak;", "The test of the tester")
    ));

    let run = bench.start(&["start", "coder", "54"]);

    assert!(bench.started(), "{}", text_of(&run.stderr));
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        refusal_of(&run, "The test of the tester").contains(&tester[..7]),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "A test of no tester\n"
    );
}

#[test]
fn test_WB_VIEW_185_with_no_tests_start_fixer_goes_on_with_the_tester_s_paths_frozen() {
    if !sandbox("test_WB_VIEW_185") {
        return;
    }
    let (bench, _origin, tester) = fixing_a_frozen_test(FIX_THE_TEST);
    assert!(!read(&config(&bench.repo.path))
        .lines()
        .any(|line| line.starts_with("tests:")));
    let head = bench.head();

    let run = bench.start(&["start", "fixer", "54"]);

    assert!(bench.started(), "{}", text_of(&run.stderr));
    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        Some(&tester),
    );
}

#[test]
fn test_WB_VIEW_375_a_build_changes_and_deletes_the_paths_of_tests_in_source_and_those_alone() {
    if !sandbox("test_WB_VIEW_375") {
        return;
    }
    let bench = bench_for(&freeze_in_source("[src/brake.c, src/inner.c]"));
    tester_round(
        &bench,
        1,
        &[
            ("src/brake.c", Some("int tested;\n")),
            ("src/inner.c", Some("int inner;\n")),
            ("tests/test_brake.c", Some(TESTED)),
        ],
    );
    let head = bench.head();
    bench.session(&format!(
        "{}{}{}{}",
        writes("src/brake.c", "int built;", "Change a source file"),
        removes("src/inner.c", "Delete a source file"),
        writes("src/inner.c", "int again;", "Add it again"),
        writes("tests/test_brake.c", "int weak;", "A path not named")
    ));

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        refusal_of(&run, "A path not named").contains("tests/test_brake.c"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "Add it again\nDelete a source file\nChange a source file\n"
    );
}

#[test]
fn test_WB_VIEW_375_a_path_under_tests_named_in_tests_in_source_passes_and_the_others_do_not() {
    if !sandbox("test_WB_VIEW_375") {
        return;
    }
    let bench = bench_for(&freeze_in_source("[src/brake.c]"));
    with_line(&bench, "tests: [src]");
    commit_file(&bench, "src/other.c", "int other;\n");
    let head = bench.head();
    bench.session(&format!(
        "{}{}",
        writes("src/brake.c", "int built;", "Named"),
        writes("src/other.c", "int weak;", "Not named")
    ));

    let run = bench.start(&["start", "coder", "54"]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(
        refusal_of(&run, "Not named").contains("src/other.c"),
        "{}",
        text_of(&run.stderr)
    );
    assert_eq!(
        bench.git_text(&["log", "--format=%s", &format!("{}..HEAD", head)]),
        "Named\n"
    );
}

#[test]
fn test_WB_VIEW_375_a_fix_changes_a_path_of_tests_in_source_that_the_tester_committed() {
    if !sandbox("test_WB_VIEW_375") {
        return;
    }
    let (bench, _origin) = pushing();
    // The plan's file again, with the key, accepted again.
    file_on_ref(
        &bench.repo.path,
        "54",
        &ISSUE_54.replace(
            "existing_tests_changed: []\n",
            "existing_tests_changed: []\ntests_in_source: [tests/test_brake.c]\n",
        ),
    );
    let accepted = wb(&bench.repo.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&accepted), Some(0), "{}", text(&accepted.stderr));
    tester_round(&bench, 1, &[("tests/test_brake.c", Some(TESTED))]);
    // The finding does not name the file of the tester: neither the freeze nor the round's check refuses it
    // (WB-ROLE-327), and it is not named beyond.
    fixing(
        &bench,
        "1. must src/brake.c:1 returns 1.\n",
        "echo 'int brake(void) { return 2; }' > src/brake.c && echo 'int fixed;' > tests/test_brake.c && git commit -q -a -m 'fixup: 54.review.f1'",
        "54.review.f1: fixed\n",
    );

    let run = bench.start(&["start", "fixer", "54"]);

    ok(&run);
    assert_eq!(subjects(&bench, 1), vec!["fixup: 54.review.f1"]);
    assert_eq!(read(&bench.repo.path.join("tests/test_brake.c")), "int fixed;\n");
    assert!(!text_of(&run.stderr).contains("beyond: "), "{}", text_of(&run.stderr));
}

#[test]
fn test_WB_ROLE_327_a_fixup_that_changes_a_test_of_the_tester_its_finding_does_not_name_is_refused_by_the_freeze() {
    if !sandbox("test_WB_ROLE_327") {
        return;
    }
    let (bench, origin) = pushing();
    let tester = tester_round(&bench, 1, &[("tests/test_brake.c", Some(TESTED))]);
    fixing(
        &bench,
        "1. must src/brake.c:1 returns 1.\n",
        "echo 'int weak;' > tests/test_brake.c && echo 'int brake(void) { return 2; }' > src/brake.c && git commit -q -a -m 'fixup: 54.review.f1'",
        "54.review.f1: fixed\n",
    );
    let head = bench.head();

    let run = bench.start(&["start", "fixer", "54"]);

    frozen_back(
        &bench,
        &run,
        &head,
        "fixup: 54.review.f1",
        &["tests/test_brake.c"],
        Some(&tester),
    );
    let err = text_of(&run.stderr);
    assert!(!err.contains("which its finding does not name"), "{}", err);
    assert_eq!(refs_of(&origin), "");
    assert_eq!(bench.left("posted-change-174"), "");
}

#[test]
fn test_WB_ROLE_327_a_finding_neither_fixed_nor_reasoned_refuses_the_round_at_its_end_and_at_a_take_back() {
    // A guard: it holds before the change too.
    if !sandbox("test_WB_ROLE_327") {
        return;
    }
    let (bench, _origin) = pushing();
    fixing(&bench, TWO_FINDINGS, FIXUP_1, "54.review.f1: fixed by its fixup\n");
    let before = tip_of(&bench, "plan-54");

    for args in [&["start", "fixer", "54"][..], &["start", "fixer", "54", "--take-back"]] {
        let run = bench.start(args);
        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(1), "{:?}: {}", args, err);
        assert!(
            err.contains("limit: refused, and not taken: the commit ")
                && err.contains("54.review.f2 has neither a fixup"),
            "{:?}: {}",
            args,
            err
        );
        assert_eq!(tip_of(&bench, "plan-54"), before, "{:?}", args);
    }
}

// ---- #659: the questions and the answers leave the tracker; the planner's text comes in one way ----

/// The comments of issue 54 at the tracker: a question and an answer of the planner and of the tester, that no start
/// reads any more (#659).
const TRACKER_54: [&str; 4] = [
    "[questions] 54 q1\nq1: The planner's question at the tracker.\n<details>\n\n1. (planner) The front brake.\n\n</details>",
    "[answers] 54 q1>planner\nq1: 1",
    "[questions] 54.tester q1\nq1: The tester's question at the tracker.\n<details>\n\n1. (tester) The front brake.\n\n</details>",
    "[answers] 54.tester q1>tester\nq1: 1",
];

/// The stamp a start wrote on the plan's ref for `role`, its message whole.
fn stamp_on_ref(bench: &Bench, role: &str) -> String {
    ref_messages(bench)
        .into_iter()
        .find(|message| message.starts_with(&format!("[stamp] {} round", role)))
        .unwrap_or_else(|| panic!("no stamp of the {} on the ref: {:?}", role, ref_messages(bench)))
}

#[test]
fn test_WB_ANSWER_236_the_planner_s_text_comes_by_issue_text_alone_and_no_issue_comment_bodies_is_run() {
    if !sandbox("test_WB_ANSWER_236") {
        return;
    }
    let bench = bench();
    let issue = "Brakes: the front one.\n";
    fs::write(bench.at("text-54"), issue).unwrap();
    fs::write(bench.at("bodies-54"), bodies_of(&TRACKER_54)).unwrap();
    bench.session("cat .watchbill/issue/54.md > {log}/text\n");

    ok(&bench.start(&["start", "planner", "54"]));

    // The text, byte for byte, by the team's command, and its SHA-256 in the stamp.
    assert_eq!(bench.left("text"), issue);
    assert!(
        bench.calls().iter().any(|call| call == "text 54"),
        "{:?}",
        bench.calls()
    );
    assert_eq!(
        line_of(&stamp_on_ref(&bench, "planner"), "issue_text"),
        Some(sha256(issue))
    );
    // No comment of the tracker is read, the plan's ref holding no stamp yet.
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("bodies ")),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_ANSWER_236_a_missing_or_failing_issue_comment_bodies_refuses_no_planner() {
    if !sandbox("test_WB_ANSWER_236") {
        return;
    }
    let bench = bench();
    fs::write(bench.at("bodies.status"), "1\n").unwrap();
    ok(&bench.start(&["start", "planner", "54"]));
    assert!(bench.started(), "{:?}", bench.calls());

    let bench = crate::bench();
    without_line(&bench, "issue_comment_bodies");
    ok(&bench.start(&["start", "planner", "54"]));
    assert!(bench.started(), "{:?}", bench.calls());

    let bench = crate::bench();
    fs::write(bench.at("bodies-54"), "a".repeat(1024 * 1024 + 1)).unwrap();
    ok(&bench.start(&["start", "planner", "54"]));
    assert!(bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_ANSWER_237_the_planner_is_brought_the_questions_and_answers_of_the_ref_alone_and_none_of_the_tracker() {
    if !sandbox("test_WB_ANSWER_237") {
        return;
    }
    // No stamp on the ref yet: the tracker's comments are not brought, and the file is empty.
    let bench = bench();
    fs::write(bench.at("bodies-54"), bodies_of(&TRACKER_54)).unwrap();
    bench.session("cat .watchbill/issue/54.questions > {log}/questions\n");
    ok(&bench.start(&["start", "planner", "54"]));
    assert_eq!(bench.left("questions"), "");

    // A question on the ref is brought, and the tracker's are not.
    let bench = crate::bench();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &["[questions] 54 q1\n\nq1: Which brake does the issue mean?\n"],
    );
    fs::write(bench.at("bodies-54"), bodies_of(&TRACKER_54)).unwrap();
    bench.session("cat .watchbill/issue/54.questions > {log}/questions\n");
    ok(&bench.start(&["start", "planner", "54"]));
    let questions = bench.left("questions");
    assert!(
        questions.contains("[questions] 54 q1") && questions.contains("Which brake does the issue mean?"),
        "{}",
        questions
    );
    assert!(!questions.contains("at the tracker"), "{}", questions);
}

#[test]
fn test_WB_ANSWER_240_the_planner_s_questions_are_a_commit_on_the_ref_and_no_comment_is_posted() {
    if !sandbox("test_WB_ANSWER_240") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, TWO_QUESTIONS);

    let run = bench.start(&["start", "planner", "54"]);

    ok(&run);
    let messages = ref_messages(&bench);
    assert!(
        messages
            .iter()
            .any(|message| message.starts_with("[questions] 54 q1 q2\n")),
        "{:?}",
        messages
    );
    // The one post is the copy of the stamp, before the session; no comment of questions follows it.
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
    assert!(!bench.posted().contains("[questions]"), "{}", bench.posted());
    assert!(
        !text_of(&run.stderr).contains("will post on issue 54, by `issue_comment` of watchbill.yml:\n[questions]"),
        "{}",
        text_of(&run.stderr)
    );
}

#[test]
fn test_WB_ANSWER_241_the_tester_s_questions_are_a_commit_on_the_ref_and_no_comment_is_posted() {
    if !sandbox("test_WB_ANSWER_241") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "questions", TESTER_QUESTIONS, 0);

    let run = bench.start(&["start", "tester", "54"]);

    ok(&run);
    let messages = ref_messages(&bench);
    assert!(
        messages
            .iter()
            .any(|message| message.starts_with("[questions] 54.tester q1 q2\n")),
        "{:?}",
        messages
    );
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
    assert!(!bench.posted().contains("[questions]"), "{}", bench.posted());
}

#[test]
fn test_WB_ANSWER_242_the_tester_is_brought_no_question_of_the_tracker_and_no_issue_comment_bodies_is_run() {
    if !sandbox("test_WB_ANSWER_242") {
        return;
    }
    let bench = bench();
    fs::write(bench.at("text-54"), "Brakes: the front one.\n").unwrap();
    fs::write(bench.at("bodies-54"), bodies_of(&TRACKER_54)).unwrap();
    reading_session(&bench);

    ok(&bench.start(&["start", "tester", "54"]));

    assert_eq!(bench.left("in-issue.text"), "Brakes: the front one.\n");
    assert_eq!(bench.left("in-questions"), "");
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("bodies ")),
        "{:?}",
        bench.calls()
    );

    // Without the pattern, or with one that fails, the start is not refused for it.
    for broken in ["missing", "failing"] {
        let bench = crate::bench();
        if broken == "missing" {
            without_line(&bench, "issue_comment_bodies");
        } else {
            fs::write(bench.at("bodies.status"), "1\n").unwrap();
        }
        ok(&bench.start(&["start", "tester", "54"]));
        assert!(bench.started(), "{}: {:?}", broken, bench.calls());
    }
}

#[test]
fn test_WB_ANSWER_244_a_needs_person_is_a_commit_on_the_ref_and_no_comment_is_posted() {
    if !sandbox("test_WB_ANSWER_244") {
        return;
    }
    for (role, first) in [
        ("coder", "[needs_person] 54.coder\n"),
        ("planner", "[needs_person] 54\n"),
    ] {
        let bench = bench();
        writing_session(&bench, "needs_person", PERSON_NEEDED, 0);

        let run = bench.start(&["start", role, "54"]);

        ok(&run);
        let messages = ref_messages(&bench);
        assert!(
            messages.iter().any(|message| message.starts_with(first)),
            "{}: {:?}",
            role,
            messages
        );
        assert_eq!(posts_on_54(&bench), 1, "{}: {:?}", role, bench.calls());
        assert!(
            !bench.posted().contains("[needs_person]"),
            "{}: {}",
            role,
            bench.posted()
        );
    }
}

#[test]
fn test_WB_ANSWER_244_a_needs_person_whose_commit_cannot_be_written_is_a_limit_with_the_text_whole_and_nothing_is_posted(
) {
    if !sandbox("test_WB_ANSWER_244") {
        return;
    }
    let bench = bench();
    // Over what a commit of the ref may hold (48 KiB), and under what a session may write (64 KiB).
    let long = format!("{}\n", "a".repeat(50_000));
    writing_session(&bench, "needs_person", &long, 0);

    let run = bench.start(&["start", "coder", "54"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", &err[..err.len().min(2000)]);
    assert!(
        labelled_line(&err, "wb start coder", "limit").is_some(),
        "{}",
        &err[..err.len().min(2000)]
    );
    assert!(
        err.contains(&format!("It reads:\n{}\n", "a".repeat(50_000))),
        "the limit does not hold the text whole"
    );
    assert_eq!(posts_on_54(&bench), 1, "{:?}", bench.calls());
}

#[test]
fn test_WB_ANSWER_246_the_review_s_questions_on_a_change_with_no_plan_are_a_limit_with_the_text_whole_and_nothing_is_posted(
) {
    if !sandbox("test_WB_ANSWER_246") {
        return;
    }
    let bench = bench();
    let questions = "q1: Which brake?\nThe front one or the back one.\nq2: Which bound?\n";
    writing_session(&bench, "questions", questions, 0);

    let run = bench.start(&["start", "reviewer", "--change", "174"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    let limit = labelled_line(&err, "wb start reviewer", "limit").unwrap_or_else(|| panic!("{}", err));
    assert!(limit.contains("174"), "{}", limit);
    assert!(err.contains("wb plan"), "{}", err);
    assert!(err.contains(&format!("It reads:\n{}", questions)), "{}", err);
    assert!(
        !bench.left("posted-change-174").contains("[questions]"),
        "{}",
        bench.left("posted-change-174")
    );
    assert!(
        !bench.left("posted-issue-174").contains("[questions]"),
        "{:?}",
        bench.calls()
    );
}

#[test]
fn test_WB_ANSWER_246_the_review_of_a_change_with_no_plan_is_brought_no_question_of_the_change() {
    if !sandbox("test_WB_ANSWER_246") {
        return;
    }
    let bench = bench();
    let comments = ["[questions] 174.reviewer q1\nq1: Which brake?"];
    fs::write(bench.at("cbodies-174"), bodies_of(&comments)).unwrap();
    reading_session(&bench);

    ok(&bench.start(&["start", "reviewer", "--change", "174"]));

    assert_eq!(bench.left("in-questions"), "");
}

/// Every message of a commit on any ref of `refs/watchbill/`.
fn watchbill_ref_messages(bench: &Bench) -> String {
    bench.git_text(&["log", "--format=%B", "--glob=refs/watchbill/*"])
}

#[test]
fn test_WB_ANSWER_245_the_needs_person_of_a_review_of_a_change_with_no_plan_is_posted_on_the_change_after_it_is_said() {
    if !sandbox("test_WB_ANSWER_245") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "needs_person", PERSON_NEEDED, 1);

    let run = bench.start(&["start", "reviewer", "--change", "174", "-v"]);

    // Whatever the session ended with.
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let posted = bench.left("posted-change-174");
    assert_eq!(posted, format!("[needs_person] 174.reviewer\n{}", PERSON_NEEDED));
    assert!(
        text_of(&run.stderr).contains(&format!(
            "will post on change 174, by `change_comment` of watchbill.yml:\n{}",
            posted
        )),
        "{}",
        text_of(&run.stderr)
    );
    assert!(
        !watchbill_ref_messages(&bench).contains("[needs_person]"),
        "{}",
        watchbill_ref_messages(&bench)
    );
    assert_eq!(bench.left("posted-issue-174"), "", "{:?}", bench.calls());
}

#[test]
fn test_WB_ANSWER_245_white_space_or_none_in_any_case_posts_nothing_on_the_change() {
    if !sandbox("test_WB_ANSWER_245") {
        return;
    }
    for written in ["  \n", "none\n", "None.\n", "`none`\n", " NONE \n", "`None`.\n"] {
        let bench = bench();
        writing_session(&bench, "needs_person", written, 0);

        ok(&bench.start(&["start", "reviewer", "--change", "174"]));

        assert!(
            !bench.left("posted-change-174").contains("[needs_person]"),
            "{:?}: {}",
            written,
            bench.left("posted-change-174")
        );
        assert!(
            !watchbill_ref_messages(&bench).contains("[needs_person]"),
            "{:?}",
            written
        );
    }
}

// ---- #708, the first look (f7): with no `issue_comment`, a needs_person is recorded on the ref and not posted, as the
// questions are (WB-BUILD-394) ----

#[test]
fn test_WB_BUILD_394_with_no_issue_comment_a_needs_person_is_recorded_and_said_only_with_v() {
    if !sandbox("test_WB_BUILD_394") {
        return;
    }
    for verbose in [false, true] {
        let bench = bench();
        without_line(&bench, "issue_comment");
        writing_session(&bench, "needs_person", PERSON_NEEDED, 0);

        let run = if verbose {
            bench.start(&["start", "coder", "54", "-v"])
        } else {
            bench.start(&["start", "coder", "54"])
        };

        ok(&run);
        assert!(!bench.any_posted(), "{:?}", bench.calls());
        let messages = ref_messages(&bench);
        assert!(
            messages
                .iter()
                .any(|message| message.starts_with("[needs_person] 54.coder\n")),
            "{:?}",
            messages
        );
        let person = bench
            .git_text(&[
                "log",
                "-1",
                "--format=%H",
                "--grep=^\\[needs_person\\] 54.coder",
                "refs/watchbill/plans/54",
            ])
            .trim()
            .to_string();
        let err = text_of(&run.stderr);
        assert!(!err.contains("is not posted") && !err.contains("limit:"), "{}", err);
        let said: Vec<&str> = err
            .lines()
            .filter(|line| line.contains("needs_person") && line.contains("not posted to the tracker"))
            .collect();
        if verbose {
            assert_eq!(said.len(), 1, "{}", err);
            let short = said[0]
                .strip_suffix(" recorded on refs/watchbill/plans/54 (not posted to the tracker)")
                .and_then(|head| head.rsplit_once(' '))
                .map(|(_, short)| short)
                .unwrap_or_else(|| panic!("{}", err));
            assert!(
                short.len() >= 7 && person.starts_with(short),
                "{} of {}",
                said[0],
                person
            );
        } else {
            assert!(said.is_empty(), "{}", err);
        }
    }
}

// ---- WB-BUILD-424 to WB-BUILD-427 (#718): a plan held by the session of its last stamp ----

/// The name of the folder of the lines of the start of the tester's round `round` of 54.
fn held_session(round: u32) -> String {
    format!("2026-12-09T05{:02}00Z-tester-54", 50 + round)
}

/// The tester's round `round` stamped on the plan's ref of 54 with no end after it, as a start leaves it while its
/// session runs, or after it was cut off. Its `view:` is the tester's, so that a take-back of its view goes on. Gives
/// the stamp's commit and its whole message, which the lines of its start hold as their `stamp`.
fn last_stamp_with_no_end(bench: &Bench, round: u32) -> (String, String) {
    let view = view_line_of(bench, "tester", "54");
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &[&format!(
            "[stamp] tester round {}\nview: {}\ntime: 2026-12-09T05:53:00Z",
            round, view
        )],
    );
    let commit = plan_tip(bench).expect("the stamp is on the plan's ref");
    let message = bench.git_text(&["log", "-1", "--format=%B", &commit]);
    (commit, message)
}

/// The tip of the plan's ref of 54 in the checkout, or none.
fn plan_tip(bench: &Bench) -> Option<String> {
    git_text(
        &bench.repo.path,
        &["rev-parse", "--verify", "-q", "refs/watchbill/plans/54"],
    )
}

/// The tip of the plan's ref of 54 in the bare repository a start pushes to, or none.
fn pushed_plan_tip(bench: &Bench) -> Option<String> {
    let origin = bench.repo.path.parent().unwrap().join("origin.git");
    git_text(&origin, &["rev-parse", "--verify", "-q", "refs/watchbill/plans/54"])
}

/// The lines of the start of `message` below the state folder, in the folder `session`, as `wb start` leaves them while
/// its session runs: its `wb` is a stand-in that is alive, in the folder `bin`. The stand-in ends when what is given back
/// is dropped.
fn runs_here(bench: &Bench, bin: &Folder, session: &str, message: &str) -> (Running, PathBuf) {
    let running = stand_in("/bin/sh", &bin.path.join("wb"), &["-c", "while :; do sleep 1; done"]);
    let folder = bench.state.path.join("watchbill").join("sessions").join(session);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("stamp"), message).unwrap();
    fs::write(
        folder.join("outcome"),
        format!("outcome: running\npid: {}\nsince: 1765259580\n", running.id()),
    )
    .unwrap();
    (running, folder)
}

/// The lines of the start of `message` of the tester's round `round`, cut off on this machine: `outcome` still says
/// `running` and its `wb` is gone. Its view holds the commits `commits`. Gives the view and the folder of the lines.
fn cut_off_here(bench: &Bench, round: u32, commits: &[&str], message: &str) -> (PathBuf, PathBuf) {
    let outcome = format!("outcome: running\npid: {}\nsince: 1765259580\n", gone_pid());
    let session = held_session(round);
    let (view, folder) = keep(
        bench,
        &Keep {
            session: &session,
            role: "tester",
            round,
            commits,
            uncommitted: &[],
            outcome: &outcome,
        },
    );
    // The stamp the start posted, as the lines of a start keep it.
    fs::write(folder.join("stamp"), message).unwrap();
    (view, folder)
}

/// A start refused because the plan is held: 1, as a limit that names no flag (WB-BUILD-424), nothing posted or started,
/// no view made, and the plan's ref as it was, here and where it is pushed. Gives what was said.
fn held_refusal(bench: &Bench, args: &[&str], run: &Output, tip: &Option<String>, pushed: &Option<String>) -> String {
    held_refused_as(bench, args, run, tip, pushed, "limit")
}

/// As `held_refusal`, said as a guard that names `--ignore-held` and no limit (WB-BUILD-425 as WB-BUILD-428 has it).
fn held_guard(bench: &Bench, args: &[&str], run: &Output, tip: &Option<String>, pushed: &Option<String>) -> String {
    held_refused_as(bench, args, run, tip, pushed, "guard")
}

/// A start refused because the plan is held, said as `kind`: a `limit` that names no flag and no guard, or a `guard`
/// that names `--ignore-held` and no limit. Nothing posted or started, no view made, and the plan's ref as it was.
fn held_refused_as(
    bench: &Bench,
    args: &[&str],
    run: &Output,
    tip: &Option<String>,
    pushed: &Option<String>,
    kind: &str,
) -> String {
    let err = text_of(&run.stderr);
    let name = format!("wb start {}", args[1]);
    assert_eq!(code(run), Some(1), "{:?}: {}{}", args, text_of(&run.stdout), err);
    let line = labelled_line(&err, &name, kind).unwrap_or_else(|| panic!("{:?}: no {}: {}", args, kind, err));
    if kind == "limit" {
        assert!(!line.contains("--ignore-"), "{:?}: {}", args, err);
        assert!(labelled_line(&err, &name, "guard").is_none(), "{:?}: {}", args, err);
    } else {
        assert!(line.contains("--ignore-held"), "{:?}: {}", args, err);
        assert!(labelled_line(&err, &name, "limit").is_none(), "{:?}: {}", args, err);
    }
    assert!(
        !bench.any_posted() && !bench.started(),
        "{:?}: {:?}",
        args,
        bench.calls()
    );
    assert!(
        bench.below("views").is_empty(),
        "{:?}: {:?}",
        args,
        bench.below("views")
    );
    assert_eq!(&plan_tip(bench), tip, "{:?}: {}", args, err);
    assert_eq!(&pushed_plan_tip(bench), pushed, "{:?}: {}", args, err);
    err
}

#[test]
fn test_WB_BUILD_424_a_start_of_any_role_while_the_session_of_the_last_stamp_runs_here_is_refused_as_a_limit_naming_it()
{
    let bench = bench();
    let bin = folder_named("bin");
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let session = held_session(1);
    let (_running, folder) = runs_here(&bench, &bin, &session, &message);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    // A sandbox that runs the session: without the refusal, the start would go on.
    let sandbox = pass_through(&bench);

    for args in [
        vec!["start", "planner", "54"],
        vec!["start", "tester", "54"],
        vec!["start", "coder", "54"],
        vec!["start", "coder", "54", "--ignore-kept"],
    ] {
        let run = bench.start_by(&sandbox, &args);
        let err = held_refusal(&bench, &args, &run, &tip, &pushed);
        let line = labelled_line(&err, &format!("wb start {}", args[1]), "limit").unwrap();
        // The round, the start folder and since when.
        assert!(line.contains("tester round 1"), "{:?}: {}", args, err);
        assert!(err.contains(&session), "{:?}: {}", args, err);
        // `since: 1765259580` of `runs_here`, as the time is written (the review of #752, f6).
        assert!(err.contains("since 2025-12-09T05:53:00Z"), "{:?}: {}", args, err);
        // The session that runs is left as it is.
        assert!(
            read(&folder.join("outcome")).starts_with("outcome: running\n"),
            "{:?}",
            args
        );
    }
}

#[test]
fn test_WB_BUILD_424_a_session_running_here_for_another_stamp_of_the_same_role_and_round_does_not_make_the_start_a_limit(
) {
    // The review of #752, f2: a session runs here whose stamp is another `[stamp] tester round 1` (another clone, or
    // another repository with a plan 54). It is not the session of the last stamp, which runs nowhere here.
    let bench = bench();
    let bin = folder_named("bin");
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let other = message.replace("time: 2026-12-09T05:53:00Z", "time: 2026-12-08T05:53:00Z");
    assert_ne!(other, message);
    let session = "2026-12-08T055300Z-tester-54";
    let (_running, _) = runs_here(&bench, &bin, session, &other);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);
    let args = ["start", "coder", "54"];

    let run = bench.start_by(&sandbox, &args);

    // The guard of WB-BUILD-425, as WB-BUILD-428 has it, and no limit naming the other session.
    let err = held_guard(&bench, &args, &run, &tip, &pushed);
    assert!(!err.contains(session), "{}", err);
    assert!(err.contains("wb start tester 54 --take-back"), "{}", err);
}

#[test]
fn test_WB_BUILD_425_a_start_of_any_role_over_a_last_stamp_with_no_end_and_no_session_here_is_refused_naming_the_take_back(
) {
    // The round runs on another machine, or was cut off: no start of it is on this machine.
    let bench = bench();
    last_stamp_with_no_end(&bench, 1);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);

    for args in [
        vec!["start", "planner", "54"],
        vec!["start", "tester", "54"],
        vec!["start", "coder", "54"],
        vec!["start", "coder", "54", "--ignore-kept"],
    ] {
        let run = bench.start_by(&sandbox, &args);
        // A guard since WB-BUILD-428, that names `--ignore-held`; `--ignore-kept` does not pass it.
        let err = held_guard(&bench, &args, &run, &tip, &pushed);
        assert!(err.contains("tester round 1"), "{:?}: {}", args, err);
        assert!(
            err.contains("cut off") && err.contains("another machine"),
            "{:?}: {}",
            args,
            err
        );
        // The take-back is of the role of the stamp, whatever role is started.
        assert!(err.contains("wb start tester 54 --take-back"), "{:?}: {}", args, err);
    }
}

#[test]
fn test_WB_BUILD_425_ignore_kept_does_not_pass_a_round_cut_off_here_with_its_view_kept() {
    let bench = bench();
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let (view, _) = cut_off_here(&bench, 1, &["Tests"], &message);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);
    let args = ["start", "coder", "54", "--ignore-kept"];

    let run = bench.start_by(&sandbox, &args);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}{}", text_of(&run.stdout), err);
    // A guard since WB-BUILD-428: it names `--ignore-held`, never `--ignore-kept`, which is given and passes it not.
    let line = labelled_line(&err, "wb start coder", "guard").unwrap_or_else(|| panic!("no guard: {}", err));
    assert!(
        line.contains("--ignore-held") && !line.contains("--ignore-kept"),
        "{}",
        err
    );
    assert!(labelled_line(&err, "wb start coder", "limit").is_none(), "{}", err);
    assert!(err.contains("wb start tester 54 --take-back"), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert_eq!(plan_tip(&bench), tip, "{}", err);
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);
    // The kept view is left for the take-back.
    assert!(view.exists());
}

/// The end of a session on the plan's ref of 54 at `tip`: the first line names `stamp`, and the line `end:` says
/// `interrupted`.
fn ended_interrupted(bench: &Bench, tip: &str, stamp: &str, err: &str) {
    let message = bench.git_text(&["log", "-1", "--format=%B", tip]);
    assert_eq!(
        message.lines().next(),
        Some(format!("[end] {}", stamp).as_str()),
        "{}\n{}",
        message,
        err
    );
    assert!(
        message.lines().any(|line| line == "end: interrupted"),
        "{}\n{}",
        message,
        err
    );
}

/// What the take-back that wrote the end left (the review of #752, f4): the end is said as recorded only after it is
/// written and pushed, and the start's `back` ends with a line `take-back` and what it did, the view no longer there
/// (WB-MON-14).
fn end_said_and_taken_back(folder: &Path, err: &str) {
    let lines: Vec<&str> = err.lines().collect();
    let wrote = lines
        .iter()
        .position(|line| line.contains("wrote the end of the session"))
        .unwrap_or_else(|| panic!("the end is not said as written: {}", err));
    let recorded = lines
        .iter()
        .position(|line| line.contains("recorded as interrupted"))
        .unwrap_or_else(|| panic!("the end is not said as recorded: {}", err));
    assert!(
        wrote < recorded,
        "the end is said as recorded before it is written: {}",
        err
    );
    let back = read(&folder.join("back"));
    let last = back.rsplit_once("take-back\n").map(|(_, last)| last);
    assert_eq!(last, Some("view: removed\n"), "{}", back);
}

#[test]
fn test_WB_BUILD_426_a_take_back_of_a_round_cut_off_here_whose_view_holds_nothing_writes_the_end_interrupted_and_pushes_it(
) {
    let bench = bench();
    let (stamp, message) = last_stamp_with_no_end(&bench, 1);
    let (_, folder) = cut_off_here(&bench, 1, &[], &message);

    let run = bench.start(&["start", "tester", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    // README and wb-start(1): the take-back that writes the end ends with 0 (the review of #752, f5).
    assert_eq!(code(&run), Some(0), "{}", err);
    let tip = plan_tip(&bench).unwrap();
    assert_ne!(tip, stamp, "no end is written: {}", err);
    ended_interrupted(&bench, &tip, &stamp, &err);
    assert_eq!(pushed_plan_tip(&bench), Some(tip), "{}", err);
    end_said_and_taken_back(&folder, &err);
}

#[test]
fn test_WB_BUILD_426_a_take_back_of_a_round_cut_off_here_whose_view_is_gone_writes_the_end_interrupted_and_pushes_it() {
    let bench = bench();
    let (stamp, message) = last_stamp_with_no_end(&bench, 1);
    let (view, folder) = cut_off_here(&bench, 1, &[], &message);
    fs::remove_dir_all(&view).unwrap();

    let run = bench.start(&["start", "tester", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    // README and wb-start(1): the take-back that writes the end ends with 0 (the review of #752, f5).
    assert_eq!(code(&run), Some(0), "{}", err);
    let tip = plan_tip(&bench).unwrap();
    assert_ne!(tip, stamp, "no end is written: {}", err);
    ended_interrupted(&bench, &tip, &stamp, &err);
    assert_eq!(pushed_plan_tip(&bench), Some(tip), "{}", err);
    end_said_and_taken_back(&folder, &err);
}

#[test]
fn test_WB_BUILD_426_an_end_is_written_only_for_a_round_whose_start_folder_is_on_this_machine() {
    let bench = bench();
    // The round was started on another machine, and may still run there: no start of it is here.
    let (stamp, message) = last_stamp_with_no_end(&bench, 1);
    let pushed = pushed_plan_tip(&bench);

    let run = bench.start(&["start", "tester", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    assert_eq!(
        plan_tip(&bench),
        Some(stamp.clone()),
        "an end is written from here: {}",
        err
    );
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);

    // Once the start of the round is on this machine, cut off and its view gone, the take-back ends it.
    let (view, _) = cut_off_here(&bench, 1, &[], &message);
    fs::remove_dir_all(&view).unwrap();

    let run = bench.start(&["start", "tester", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    let tip = plan_tip(&bench).unwrap();
    assert_ne!(tip, stamp, "no end is written: {}", err);
    ended_interrupted(&bench, &tip, &stamp, &err);
    assert_eq!(pushed_plan_tip(&bench), Some(tip), "{}", err);
}

#[test]
fn test_WB_BUILD_426_after_the_take_back_writes_the_end_the_plan_is_no_longer_held() {
    // The review of #752, f5: the end the take-back writes counts, and a start of another role goes on.
    let bench = bench();
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let (view, _) = cut_off_here(&bench, 1, &[], &message);
    fs::remove_dir_all(&view).unwrap();
    let run = dry_54(&bench, &[]);
    assert!(
        lines_with(&text_of(&run.stdout), "blocked: guard: ")
            .iter()
            .any(|line| line.contains("--ignore-held")),
        "{}",
        text_of(&run.stdout)
    );

    let run = bench.start(&["start", "tester", "54", "--take-back"]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));

    let run = dry_54(&bench, &[]);
    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    assert_eq!(said.lines().next(), Some("would start coder on 54"), "{}", said);
    assert!(!said.contains("--ignore-held"), "{}", said);
}

#[test]
fn test_WB_BUILD_426_a_take_back_while_the_round_s_session_runs_here_writes_no_end() {
    // The review of #752, f5: a round whose session still runs here is not cut off, and is not ended.
    let bench = bench();
    let bin = folder_named("bin");
    let (stamp, message) = last_stamp_with_no_end(&bench, 1);
    let (_running, folder) = runs_here(&bench, &bin, &held_session(1), &message);
    let pushed = pushed_plan_tip(&bench);

    let run = bench.start(&["start", "tester", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    assert_eq!(plan_tip(&bench), Some(stamp), "an end is written: {}", err);
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);
    assert!(!err.contains("interrupted"), "{}", err);
    // The session that runs is left as it is.
    assert!(
        read(&folder.join("outcome")).starts_with("outcome: running\n"),
        "{}",
        err
    );
}

#[test]
fn test_WB_BUILD_427_a_dry_run_lists_a_round_that_runs_here_as_a_limit_and_a_round_cut_off_as_a_guard() {
    // A round that runs on this machine (WB-BUILD-424).
    let bench = bench();
    let bin = folder_named("bin");
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let session = held_session(1);
    let _running = runs_here(&bench, &bin, &session, &message);
    for more in [&[][..], &["--ignore-kept"][..]] {
        let run = dry_54(&bench, more);
        let said = text_of(&run.stdout);
        assert_eq!(code(&run), Some(1), "{:?}: {}{}", more, said, text_of(&run.stderr));
        let limits = lines_with(&said, "blocked: limit: ");
        assert!(
            limits
                .iter()
                .any(|line| line.contains("tester round 1") && line.contains(&session) && !line.contains("--ignore-")),
            "{:?}: {}",
            more,
            said
        );
        assert!(!said.contains("would start"), "{:?}: {}", more, said);
    }
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());

    // A round with no session here (WB-BUILD-425): cut off here, or running on another machine.
    let bench = self::bench();
    last_stamp_with_no_end(&bench, 1);
    let before = everything_as_it_is(&bench);
    for more in [&[][..], &["--ignore-kept"][..]] {
        let run = dry_54(&bench, more);
        let said = text_of(&run.stdout);
        assert_eq!(code(&run), Some(1), "{:?}: {}{}", more, said, text_of(&run.stderr));
        // A guard since WB-BUILD-428, that names `--ignore-held`, and no limit.
        let guards = lines_with(&said, "blocked: guard: ");
        assert!(
            guards
                .iter()
                .any(|line| line.contains("wb start tester 54 --take-back") && line.contains("--ignore-held")),
            "{:?}: {}",
            more,
            said
        );
        assert!(lines_with(&said, "blocked: limit: ").is_empty(), "{:?}: {}", more, said);
        assert!(!said.contains("would start"), "{:?}: {}", more, said);
    }
    assert_eq!(everything_as_it_is(&bench), before);
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());
}

// ---- WB-BUILD-428 (#718): `--ignore-held` passes a round with no session here, and that alone ----

/// The guard lines of `err` of `wb start <role>` that name `flag`.
fn guards_naming<'a>(err: &'a str, role: &str, flag: &str) -> Vec<&'a str> {
    let start = format!("wb start {}: guard: ", role);
    err.lines()
        .filter(|line| line.starts_with(&start) && line.contains(flag))
        .collect()
}

#[test]
fn test_WB_BUILD_428_ignore_held_passes_a_round_with_no_session_here_and_the_start_goes_on() {
    // The round runs on another machine, or was cut off: no start of it is on this machine (WB-BUILD-425).
    let bench = bench();
    let (stamp, _) = last_stamp_with_no_end(&bench, 1);
    let sandbox = pass_through(&bench);

    let run = bench.start_by(&sandbox, &["start", "tester", "54", "--ignore-held"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}{}", text_of(&run.stdout), err);
    assert!(bench.started(), "{:?}", bench.calls());
    assert!(labelled_line(&err, "wb start tester", "guard").is_none(), "{}", err);
    assert!(labelled_line(&err, "wb start tester", "limit").is_none(), "{}", err);
    // The start stamped its own round after the stamp with no end.
    assert_ne!(plan_tip(&bench), Some(stamp), "{}", err);
    assert!(
        bench.posted().starts_with("[stamp] tester round 2\n"),
        "{}",
        bench.posted()
    );
    // No line of the stamp is written for the flag.
    assert!(
        !bench.posted().lines().any(|line| line.starts_with("held")),
        "{}",
        bench.posted()
    );
}

#[test]
fn test_WB_BUILD_428_ignore_held_does_not_pass_a_round_whose_session_runs_here() {
    let bench = bench();
    let bin = folder_named("bin");
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let session = held_session(1);
    let (_running, folder) = runs_here(&bench, &bin, &session, &message);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);

    for args in [
        vec!["start", "tester", "54", "--ignore-held"],
        vec!["start", "coder", "54", "--ignore-held"],
        vec!["start", "coder", "54", "--ignore-held", "--ignore-kept"],
    ] {
        let run = bench.start_by(&sandbox, &args);
        // Still the limit of WB-BUILD-424, that names no flag.
        let err = held_refusal(&bench, &args, &run, &tip, &pushed);
        assert!(
            err.contains("tester round 1") && err.contains(&session),
            "{:?}: {}",
            args,
            err
        );
        assert!(
            read(&folder.join("outcome")).starts_with("outcome: running\n"),
            "{:?}",
            args
        );
    }
}

#[test]
fn test_WB_BUILD_428_with_ignore_held_a_later_refusal_is_still_said_and_ignore_kept_passes_it_alone() {
    // The tester's round 1 was cut off here with its view kept: the plan is held (WB-BUILD-425), and the view is kept.
    let bench = bench();
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let (view, _) = cut_off_here(&bench, 1, &["Tests"], &message);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);

    // `--ignore-held` passes the round held, and the kept view is still refused, as the guard of `--ignore-kept`.
    let run = bench.start_by(&sandbox, &["start", "coder", "54", "--ignore-held"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}{}", text_of(&run.stdout), err);
    // The guard of a kept view names its flag on a later line of its text, as WB-BUILD-130 reads it.
    let line = labelled_line(&err, "wb start coder", "guard").unwrap_or_else(|| panic!("no guard: {}", err));
    assert!(line.contains("is kept") && err.contains("--ignore-kept"), "{}", err);
    assert!(guards_naming(&err, "coder", "--ignore-held").is_empty(), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert_eq!(plan_tip(&bench), tip, "{}", err);
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);

    // `--ignore-kept` alone does not pass the round held.
    let run = bench.start_by(&sandbox, &["start", "coder", "54", "--ignore-kept"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}{}", text_of(&run.stdout), err);
    assert!(!guards_naming(&err, "coder", "--ignore-held").is_empty(), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert!(view.exists());

    // Both flags pass both guards: the start goes on.
    let run = bench.start_by(&sandbox, &["start", "tester", "54", "--ignore-held", "--ignore-kept"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}{}", text_of(&run.stdout), err);
    assert!(bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_428_a_dry_run_lists_a_round_with_no_session_here_as_a_guard_and_with_ignore_held_does_not() {
    // A round with no session here (WB-BUILD-425): a guard that names `--ignore-held` and the take-back.
    let bench = bench();
    last_stamp_with_no_end(&bench, 1);
    let before = everything_as_it_is(&bench);

    let run = dry_54(&bench, &[]);
    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 1, "{}", said);
    assert!(
        blocked[0].starts_with("blocked: guard: ")
            && blocked[0].contains("--ignore-held")
            && blocked[0].contains("wb start tester 54 --take-back"),
        "{}",
        said
    );

    let run = dry_54(&bench, &["--ignore-held"]);
    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    assert!(lines_with(&said, "blocked: ").is_empty(), "{}", said);
    assert_eq!(lines_with(&said, "would start coder on 54").len(), 1, "{}", said);
    assert_eq!(everything_as_it_is(&bench), before);
    assert!(bench.calls().is_empty(), "{:?}", bench.calls());

    // A round whose session runs here (WB-BUILD-424): still a limit with `--ignore-held`.
    let bench = self::bench();
    let bin = folder_named("bin");
    let (_, message) = last_stamp_with_no_end(&bench, 1);
    let session = held_session(1);
    let _running = runs_here(&bench, &bin, &session, &message);
    let run = dry_54(&bench, &["--ignore-held"]);
    let said = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", said, text_of(&run.stderr));
    let blocked = lines_with(&said, "blocked: ");
    assert_eq!(blocked.len(), 1, "{}", said);
    assert!(
        blocked[0].starts_with("blocked: limit: ")
            && blocked[0].contains(&session)
            && !blocked[0].contains("--ignore-"),
        "{}",
        said
    );
    assert!(!said.contains("would start"), "{}", said);
}

#[test]
fn test_WB_BUILD_428_ignore_held_with_take_back_or_unattended_ends_with_2() {
    // With `--take-back`, as WB-BUILD-80 says for the other flags.
    let bench = bench();
    let (folder, _) = kept_tester(&bench);
    commit_in(&folder, "src/brake.c", "int brake(void) { return 6; }\n", "Kept");
    let run = take_back(&bench, &["--ignore-held"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(2), "{}", err);
    assert!(err.contains("used with the role and the plan alone"), "{}", err);
    assert!(folder.exists(), "{}", err);

    // With `--unattended`, as WB-BUILD-407 says for `--ignore-local` and `--ignore-kept`: a guard is a person's to pass.
    // Nothing is written.
    let bench = self::bench();
    last_stamp_with_no_end(&bench, 1);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);
    let run = bench.start_by(&sandbox, &["start", "coder", "54", "--unattended", "--ignore-held"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(2), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert_eq!(plan_tip(&bench), tip, "{}", err);
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);
}

// ---- WB-BUILD-441 to WB-BUILD-444 (#765): a fixer after a review with no must has nothing to fix ----

/// The reviewer's round 1 of 54 that found nothing, as `wb` posts it on change 174.
const REVIEW_NO_FINDINGS: &str = "[reviewer] 54 round 1\nNo findings.\n";

/// The reviewer's round 1 of 54 that left notes alone.
const REVIEW_NOTES_ALONE: &str =
    "[reviewer] 54 round 1 f1 f2\n1. note src/brake.c has no comment.\n2. note tests/test_brake.c is short.\n";

/// The reviewer's round 1 of 54 that left a `must`.
const REVIEW_ONE_MUST: &str =
    "[reviewer] 54 round 1 f1 f2\n1. must src/brake.c:1 returns 1.\n2. note src/brake.c has no comment.\n";

/// The reviewer's round 1 of 54 that left an `open` finding.
const REVIEW_ONE_OPEN: &str = "[reviewer] 54 round 1 f1\n1. open src/brake.c:1 may return 1.\n";

/// The reviewer's round 1 of 54, ended, with `review` as its comment on change 174.
fn reviewed_54(bench: &Bench, review: &str) {
    review_stamp(bench);
    fs::write(bench.at("cbodies-174"), bodies_of(&[review])).unwrap();
}

/// The guard lines of `wb start fixer` in `err` that say there is nothing to fix.
fn nothing_to_fix(err: &str) -> Vec<&str> {
    err.lines()
        .filter(|line| line.starts_with("wb start fixer: ") && line.contains("nothing to fix"))
        .collect()
}

#[test]
fn test_WB_BUILD_441_start_fixer_after_a_review_with_no_must_is_refused_as_a_guard_before_anything_is_posted() {
    for (what, review) in [("no findings", REVIEW_NO_FINDINGS), ("notes alone", REVIEW_NOTES_ALONE)] {
        let bench = bench();
        reviewed_54(&bench, review);
        let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
        let sandbox = pass_through(&bench);

        let run = bench.start_by(&sandbox, &["start", "fixer", "54"]);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(1), "{}: {}{}", what, text_of(&run.stdout), err);
        let line =
            labelled_line(&err, "wb start fixer", "guard").unwrap_or_else(|| panic!("{}: no guard: {}", what, err));
        assert!(
            line.contains("nothing to fix") && line.contains("--ignore-no-must"),
            "{}: {}",
            what,
            err
        );
        assert!(
            labelled_line(&err, "wb start fixer", "limit").is_none(),
            "{}: {}",
            what,
            err
        );
        assert!(!bench.any_posted() && !bench.started(), "{}: {:?}", what, bench.calls());
        assert!(bench.below("views").is_empty(), "{}: {:?}", what, bench.below("views"));
        assert_eq!(plan_tip(&bench), tip, "{}: {}", what, err);
        assert_eq!(pushed_plan_tip(&bench), pushed, "{}: {}", what, err);
    }
}

#[test]
fn test_WB_BUILD_441_start_fixer_after_a_must_or_where_the_findings_cannot_be_read_is_not_refused_for_it() {
    // The same plan with no must is refused.
    let bench = bench();
    reviewed_54(&bench, REVIEW_NO_FINDINGS);
    let sandbox = pass_through(&bench);
    let run = bench.start_by(&sandbox, &["start", "fixer", "54"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(!nothing_to_fix(&err).is_empty(), "{}", err);

    // A must, or an open finding: the fixer starts as before #765.
    for (what, review) in [("a must", REVIEW_ONE_MUST), ("an open finding", REVIEW_ONE_OPEN)] {
        let bench = self::bench();
        reviewed_54(&bench, review);
        let sandbox = pass_through(&bench);
        let run = bench.start_by(&sandbox, &["start", "fixer", "54"]);
        let err = text_of(&run.stderr);
        assert!(bench.started(), "{}: {}{}", what, text_of(&run.stdout), err);
        assert!(nothing_to_fix(&err).is_empty(), "{}: {}", what, err);
    }

    // The comments of the change cannot be read: the fixer is not refused for a review with no must, but the start
    // ends with 1 on the failed read itself, as before #765, before anything is posted.
    let bench = self::bench();
    reviewed_54(&bench, REVIEW_NO_FINDINGS);
    fs::write(bench.at("cbodies.status"), "1\n").unwrap();
    let sandbox = pass_through(&bench);
    let run = bench.start_by(&sandbox, &["start", "fixer", "54"]);
    let err = text_of(&run.stderr);
    refused_before_posting(&bench, &run, &["change_comment_bodies"]);
    assert!(labelled_line(&err, "wb start fixer", "limit").is_some(), "{}", err);
    assert!(labelled_line(&err, "wb start fixer", "guard").is_none(), "{}", err);
    assert!(nothing_to_fix(&err).is_empty(), "{}", err);
    assert!(!err.contains("--ignore-no-must"), "{}", err);
}

#[test]
fn test_WB_BUILD_442_ignore_no_must_passes_the_refusal_of_a_review_with_no_must_and_that_alone() {
    // With the flag, the start goes on.
    let bench = bench();
    reviewed_54(&bench, REVIEW_NO_FINDINGS);
    let sandbox = pass_through(&bench);
    let run = bench.start_by(&sandbox, &["start", "fixer", "54", "--ignore-no-must"]);
    let err = text_of(&run.stderr);
    assert!(bench.started(), "{}{}", text_of(&run.stdout), err);
    assert!(nothing_to_fix(&err).is_empty(), "{}", err);
    assert!(
        bench.posted().starts_with("[stamp] fixer round 1\n"),
        "{}",
        bench.posted()
    );

    // The reviewer's round has no end and no session here: the plan is held (WB-BUILD-425). `--ignore-no-must` does not
    // pass that guard, nor `--ignore-held` the guard of a review with no must.
    let bench = self::bench();
    fs::write(bench.at("comments-issue-54"), "[stamp] reviewer round 1\n").unwrap();
    stamps_on_ref(&bench.repo.path, "54", &["[stamp] reviewer round 1"]);
    fs::write(bench.at("cbodies-174"), bodies_of(&[REVIEW_NO_FINDINGS])).unwrap();
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);

    let run = bench.start_by(&sandbox, &["start", "fixer", "54", "--ignore-no-must"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(!guards_naming(&err, "fixer", "--ignore-held").is_empty(), "{}", err);
    assert!(nothing_to_fix(&err).is_empty(), "{}", err);

    let run = bench.start_by(&sandbox, &["start", "fixer", "54", "--ignore-held"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(!guards_naming(&err, "fixer", "--ignore-no-must").is_empty(), "{}", err);
    assert!(!nothing_to_fix(&err).is_empty(), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert_eq!(plan_tip(&bench), tip, "{}", err);
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);

    let run = bench.start_by(&sandbox, &["start", "fixer", "54", "--ignore-held", "--ignore-no-must"]);
    let err = text_of(&run.stderr);
    assert!(bench.started(), "{}{}", text_of(&run.stdout), err);
}

/// Ada's key holds `unattended` as well, on `main` and `origin/main` (#650), and `plan-54` is checked out again.
fn unattended_key_54(bench: &Bench) {
    let path = &bench.repo.path;
    git(path, &["checkout", "-q", "main"]);
    put(
        path,
        ".watchbill/signers",
        &ada_line_with(path, "accept,start,answer,unattended"),
    );
    git(path, &["add", "--", ".watchbill/signers"]);
    git(path, &["commit", "-q", "-m", "The project's keys"]);
    git(path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(path, &["checkout", "-q", "plan-54"]);
}

#[test]
fn test_WB_BUILD_443_an_unattended_fixer_after_a_review_with_no_must_is_refused_and_ignore_no_must_with_unattended_ends_with_2(
) {
    let bench = bench();
    unattended_key_54(&bench);
    reviewed_54(&bench, REVIEW_NO_FINDINGS);
    let (tip, pushed) = (plan_tip(&bench), pushed_plan_tip(&bench));
    let sandbox = pass_through(&bench);

    // watchbill.yml has no `tests`: refused with 1 at the gate of WB-BUILD-417, in the words of WB-BUILD-508, and the
    // change's comments are not read (the decision on #765).
    let run = bench.start_by(&sandbox, &["start", "fixer", "54", "--unattended"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(err.contains("change_to_an_existing_test"), "{}", err);
    assert!(
        err.contains("change_to_an_existing_test: watchbill.yml has no tests: wb cannot hold the fixer off the project's tests; add tests: [tests] (the folder this repository has)"),
        "{}",
        err
    );
    assert!(nothing_to_fix(&err).is_empty(), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("cbodies ")),
        "{:?}",
        bench.calls()
    );

    // With `tests` naming a path the branch holds, the fixer of a plan's file passes the gates (WB-BUILD-417, #758): the
    // change's comments are read, as for every fixer, and the guard of WB-BUILD-441 refuses it with 1, which nothing
    // passes unattended. Nothing is posted or started.
    let passing = self::bench();
    unattended_key_54(&passing);
    with_line(&passing, "tests: [src]");
    reviewed_54(&passing, REVIEW_NO_FINDINGS);
    let (passing_tip, passing_pushed) = (plan_tip(&passing), pushed_plan_tip(&passing));
    let passing_sandbox = pass_through(&passing);
    let run = passing.start_by(&passing_sandbox, &["start", "fixer", "54", "--unattended"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}{}", text_of(&run.stdout), err);
    assert!(!err.contains("change_to_an_existing_test"), "{}", err);
    let line = labelled_line(&err, "wb start fixer", "guard").unwrap_or_else(|| panic!("no guard: {}", err));
    assert!(
        line.contains("nothing to fix") && line.contains("--ignore-no-must"),
        "{}",
        err
    );
    assert!(
        passing.calls().iter().any(|call| call.starts_with("cbodies ")),
        "{:?}",
        passing.calls()
    );
    assert!(!passing.any_posted() && !passing.started(), "{:?}", passing.calls());
    assert_eq!(plan_tip(&passing), passing_tip, "{}", err);
    assert_eq!(pushed_plan_tip(&passing), passing_pushed, "{}", err);

    // The flag is not taken with `--unattended`: a guard is a person's to pass. Nothing is written.
    let run = bench.start_by(&sandbox, &["start", "fixer", "54", "--unattended", "--ignore-no-must"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(2), "{}", err);
    assert!(err.contains("--ignore-no-must"), "{}", err);
    assert!(!bench.any_posted() && !bench.started(), "{:?}", bench.calls());
    assert_eq!(plan_tip(&bench), tip, "{}", err);
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);
}

#[test]
fn test_WB_BUILD_444_a_dry_run_says_the_review_with_no_must_is_not_checked_and_with_ignore_no_must_does_not() {
    // A dry run asks nothing of the network: it cannot read the findings, so it says the check is not made, and it
    // names the flag that passes it.
    let bench = bench();
    reviewed_54(&bench, REVIEW_NO_FINDINGS);
    let before = everything_as_it_is(&bench);

    let run = start_dry(&bench, true, &["start", "fixer", "54", "-n"]);
    let said = said_of(&run);
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    let lines: Vec<&str> = lines_with(&said, "not checked: ")
        .into_iter()
        .filter(|line| line.contains("must") && line.contains("change_comment_bodies"))
        .collect();
    assert_eq!(lines.len(), 1, "{}", said);
    assert!(lines[0].contains("--ignore-no-must"), "{}", said);
    assert!(!said.contains("nothing to fix"), "{}", said);
    assert!(lines_with(&said, "blocked: ").is_empty(), "{}", said);
    assert!(
        !bench.calls().iter().any(|call| call.starts_with("cbodies ")),
        "{:?}",
        bench.calls()
    );

    // With the flag the check is not made, and not said.
    let run = start_dry(&bench, true, &["start", "fixer", "54", "-n", "--ignore-no-must"]);
    let said = said_of(&run);
    assert_eq!(code(&run), Some(0), "{}{}", said, text_of(&run.stderr));
    assert!(!said.contains("--ignore-no-must"), "{}", said);
    assert!(lines_with(&said, "blocked: ").is_empty(), "{}", said);
    assert_eq!(lines_with(&said, "would start fixer on 54").len(), 1, "{}", said);
    assert_eq!(everything_as_it_is(&bench), before);
}

#[test]
fn test_WB_BUILD_445_start_fixer_where_no_reviewer_s_comment_of_the_round_is_on_the_change_is_not_refused_for_it() {
    // The same plan with `No findings.` of its round is refused.
    let bench = bench();
    reviewed_54(&bench, REVIEW_NO_FINDINGS);
    let sandbox = pass_through(&bench);
    let run = bench.start_by(&sandbox, &["start", "fixer", "54"]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(!nothing_to_fix(&err).is_empty(), "{}", err);

    // The change holds no reviewer's comment of round 1 of 54: what the round found is not known, and the fixer starts.
    let others = [
        "[reviewer] 54 round 2\nNo findings.\n",
        "[reviewer] 55 round 1\nNo findings.\n",
        "Looks good to me.\n",
    ];
    for (what, bodies) in [("no comment", &[][..]), ("others alone", &others[..])] {
        let bench = self::bench();
        review_stamp(&bench);
        fs::write(bench.at("cbodies-174"), bodies_of(bodies)).unwrap();
        let sandbox = pass_through(&bench);
        let run = bench.start_by(&sandbox, &["start", "fixer", "54"]);
        let err = text_of(&run.stderr);
        assert!(bench.started(), "{}: {}{}", what, text_of(&run.stdout), err);
        assert!(nothing_to_fix(&err).is_empty(), "{}: {}", what, err);
    }
}

// ---- #732 (WB-ANSWER-251, WB-ANSWER-255, WB-ANSWER-262): the details are kept, and an ask-back reaches the next round ----

/// The plan's file of 54 with one question, `text`, under `questions`.
fn file_with_question(text: &str) -> String {
    let (head, _) = TWO_QUESTIONS.split_once("questions:\n").unwrap();
    let mut file = format!("{}questions:\n  - |\n", head);
    for line in text.lines() {
        file.push_str(&if line.is_empty() {
            "\n".to_string()
        } else {
            format!("    {}\n", line)
        });
    }
    file
}

/// The planner's question in the form of WB-ROLE-341.
const FIRST_ASKED: &str = "54.q1: Decide: does the front brake hold the train, or both?
Why it comes up: the issue names one brake. It leaves open what the other does.

1. (planner) The front brake.
2. (planner) Both.

Suggested: 1, because the issue names it.

Details: `src/brake.c`, row TR-3.";

/// The same, asked again in its place.
const ASKED_AGAIN: &str = "54.q2: Decide: must the train stand still on one brake?
replaces: q1

Why it comes up: you asked which train is meant. It is every one.

1. (planner) Yes, on the front brake.
2. (planner) No, both hold it.

Suggested: 1, because the issue names one.

Details: `src/brake.c`, row TR-3.";

/// `wb answer 54` with an ask-back typed to its one open question.
fn ask_back(bench: &Bench, words: &str) {
    let run = wb(&bench.repo.path, &["answer", "54"], &format!("? {}\n", words));
    assert_eq!(code(&run), Some(0), "{}{}", text_of(&run.stdout), text_of(&run.stderr));
}

#[test]
fn test_WB_ANSWER_251_the_details_are_kept_whole_in_the_record_and_not_shown_by_wb_answer() {
    if !sandbox("test_WB_ANSWER_251") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, &file_with_question(FIRST_ASKED));
    ok(&bench.start(&["start", "planner", "54"]));

    let asked = ref_messages(&bench)
        .into_iter()
        .find(|message| message.starts_with("[questions] 54 q1\n"))
        .expect("the questions commit");
    assert!(asked.contains("\nDetails: `src/brake.c`, row TR-3.\n"), "{}", asked);
    let run = wb(&bench.repo.path, &["answer", "54", "--show"], "");
    let out = text_of(&run.stdout);
    assert!(
        out.contains("Decide: does the front brake hold the train, or both?"),
        "{}",
        out
    );
    assert!(!out.contains("TR-3") && !out.contains("not in the form"), "{}", out);
}

#[test]
fn test_WB_ANSWER_255_the_planner_s_next_round_is_brought_the_ask_back_with_its_questions() {
    if !sandbox("test_WB_ANSWER_255") {
        return;
    }
    let bench = bench();
    stamps_on_ref(
        &bench.repo.path,
        "54",
        &["[stamp] planner round 1", "[questions] 54 q1\n\nq1: Which brake?\n"],
    );
    end_of_last_stamp(&bench.repo.path, "54");
    ask_back(&bench, "which train is meant");
    bench.session("cat .watchbill/issue/54.questions > {log}/questions\n");

    ok(&bench.start(&["start", "planner", "54"]));

    let questions = bench.left("questions");
    assert!(
        questions.starts_with("[questions] 54 q1\nq1: Which brake?\n"),
        "{}",
        questions
    );
    assert!(
        questions.contains("\nq1?planner: which train is meant\n"),
        "{}",
        questions
    );
}

#[test]
fn test_WB_ANSWER_255_the_next_round_of_another_role_is_brought_its_ask_back_and_no_other_role_is() {
    if !sandbox("test_WB_ANSWER_255") {
        return;
    }
    // The tester is started, after an ask-back to a question of its own and after one to a question of the coder.
    for asker in ["tester", "coder"] {
        let bench = bench();
        stamps_on_ref(
            &bench.repo.path,
            "54",
            &[
                &format!("[stamp] {} round 1", asker),
                &format!("[questions] 54.{} q1\n\nq1: Which brake?\n", asker),
            ],
        );
        end_of_last_stamp(&bench.repo.path, "54");
        ask_back(&bench, "which train is meant");
        reading_session(&bench);

        ok(&bench.start(&["start", "tester", "54"]));

        let questions = bench.left("in-questions");
        if asker == "tester" {
            assert!(
                questions.starts_with("[questions] 54.tester q1\nq1: Which brake?\n")
                    && questions.contains("\nq1?tester: which train is meant\n"),
                "{}",
                questions
            );
        } else {
            assert_eq!(questions, "", "{}", asker);
        }
    }
}

#[test]
fn test_WB_ANSWER_262_the_question_the_planner_s_next_round_asks_in_place_of_one_is_the_one_open() {
    if !sandbox("test_WB_ANSWER_262") {
        return;
    }
    let bench = bench();
    planner_writes(&bench, &file_with_question(FIRST_ASKED));
    ok(&bench.start(&["start", "planner", "54"]));
    ask_back(&bench, "which train is meant");
    planner_writes(&bench, &file_with_question(ASKED_AGAIN));
    ok(&bench.start(&["start", "planner", "54"]));

    let run = wb(&bench.repo.path, &["status", "54"], "");
    assert!(
        text_of(&run.stdout).contains("questions open: 54.q2\n"),
        "{}",
        text_of(&run.stdout)
    );
    let run = wb(&bench.repo.path, &["answer", "54", "--show"], "");
    let out = text_of(&run.stdout);
    assert!(
        out.contains("\nq2 (1 of 1): Decide: must the train stand still on one brake?\n"),
        "{}",
        out
    );
    assert!(!out.contains("does the front brake hold the train"), "{}", out);
}

// ---- WB-CMD-404, 407 and 409 (#733): one line before the session, and the proxy's one line after it ----

/// A session that asks the proxy for each of `places`, one connection to each, and ends with 0.
fn asking_session(bench: &Bench, places: &[&str]) {
    reaching(bench, &format!("['127.0.0.1:{}']", free_port()));
    let asks: String = places
        .iter()
        .map(|place| {
            format!(
                "exec 3<>/dev/tcp/127.0.0.1/3128 && printf 'CONNECT {} HTTP/1.1\\r\\n\\r\\n' >&3 && read -r -t 15 status <&3; exec 3<&-\n",
                place
            )
        })
        .collect();
    fs::write(
        bench.at("session.sh"),
        format!(
            "#!/bin/bash\necho start >> {}/calls\n{}exit 0\n",
            bench.log.path.display(),
            asks
        ),
    )
    .unwrap();
}

#[test]
fn test_WB_CMD_407_the_connections_the_proxy_refused_are_one_line_and_the_hosts_are_in_wb_log() {
    if !sandbox("test_WB_CMD_407") {
        return;
    }
    for (places, said) in [
        (
            &["example.org:443", "example.net:443", "example.org:443"][..],
            "wb start coder: the proxy refused 3 connections; see wb log 54",
        ),
        (
            &["example.org:443"],
            "wb start coder: the proxy refused 1 connection; see wb log 54",
        ),
    ] {
        let bench = bench();
        asking_session(&bench, places);

        let run = bench.start(&["start", "coder", "54"]);

        ok(&run);
        let err = text(&run.stderr);
        let lines: Vec<&str> = err.lines().filter(|line| line.contains("refused")).collect();
        assert_eq!(lines, [said], "{}", err);
        assert!(!err.contains("example."), "{}", err);
        // What the line points to holds the hosts (WB-CMD-408).
        let log = text(&wb(&bench.repo.path, &["log", "54"], "").stdout);
        for place in places {
            assert!(log.contains(&format!("      {}\n", place)), "{}: {}", place, log);
        }
    }
}

#[test]
fn test_WB_CMD_407_of_a_change_with_no_plan_the_line_names_the_file_that_holds_the_hosts() {
    if !sandbox("test_WB_CMD_407") {
        return;
    }
    let bench = bench();
    asking_session(&bench, &["example.org:443"]);

    let run = bench.start(&["start", "reviewer", "--change", "174"]);

    ok(&run);
    let err = text(&run.stderr);
    let lines: Vec<&str> = err.lines().filter(|line| line.contains("refused")).collect();
    assert_eq!(
        lines,
        [format!(
            "wb start reviewer: the proxy refused 1 connection; see {}",
            bench.lines().join("refused").display()
        )],
        "{}",
        err
    );
}

#[test]
fn test_WB_CMD_404_a_review_of_a_change_with_no_plan_names_the_change_and_says_its_posts_in_one_line_each() {
    if !sandbox("test_WB_CMD_404") {
        return;
    }
    let bench = bench();
    writing_session(&bench, "needs_person", PERSON_NEEDED, 0);

    let run = bench.start(&["start", "reviewer", "--change", "174"]);

    ok(&run);
    let err = text(&run.stderr);
    let round: Vec<&str> = err.lines().filter(|line| line.contains(" round 1 of ")).collect();
    assert_eq!(round.len(), 1, "{}", err);
    assert!(
        round[0].starts_with("wb start reviewer: round 1 of change 174, stand-in (")
            && round[0].ends_with("), in a view"),
        "{}",
        err
    );
    // A change with no plan is seen whole, which is a fact for the person (WB-CMD-406).
    assert_eq!(
        err.lines()
            .filter(|line| line.contains("there is no plan's file, so the session runs in a view of every file of "))
            .count(),
        1,
        "{}",
        err
    );
    let posted: Vec<&str> = err.lines().filter(|line| line.contains("posted ")).collect();
    assert_eq!(
        posted,
        [
            "wb start reviewer: posted [stamp] reviewer round 1 on change 174",
            "wb start reviewer: posted [needs_person] 174.reviewer on change 174"
        ],
        "{}",
        err
    );
    assert!(!err.contains("will post on"), "{}", err);
}

// ---- WB-BUILD-466, WB-BUILD-467 (#751): the take-back that brings a round's work in writes the round's end ----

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

/// Two commits of the tester in a kept view, each in a path its plan's file allows.
fn two_tests_in(view: &Path) {
    commit_in(view, "tests/test_brake.c", "int first;\n", "First test");
    commit_in(view, "src/new.c", "int second;\n", "Second test");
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

/// The end of `stamp` is the tip of the plan's ref of 54, the only one, pushed, and says `brought`: its message.
fn ended_brought(bench: &Bench, stamp: &str, err: &str) -> String {
    let ends = ends_of(bench, stamp);
    assert_eq!(ends.len(), 1, "one end of the round: {:?}\n{}", ends, err);
    assert_eq!(plan_tip(bench).as_ref(), ends.first(), "{}", err);
    assert_eq!(pushed_plan_tip(bench).as_ref(), ends.first(), "not pushed: {}", err);
    let message = message_of(bench, &ends[0]);
    assert_eq!(values_of(&message, "end"), ["brought"], "{}\n{}", message, err);
    message
}

#[test]
fn test_WB_BUILD_466_one_take_back_of_a_round_cut_off_here_brings_its_commits_and_writes_the_end_brought() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    two_tests_in(&view);
    let head = bench.head();

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    assert_eq!(subjects(&bench, 2), ["Second test", "First test"], "{}", err);
    assert!(!view.exists(), "{}", err);
    let message = ended_brought(&bench, &stamp, &err);
    assert!(err.contains("wrote the end of the session"), "{}", err);
    // As the end of a session: the branch and its head, and each commit taken back by its hash on the branch, oldest
    // first. How long a round cut off ran is not known: no line `seconds:`.
    assert_eq!(values_of(&message, "branch"), ["plan-54"], "{}", message);
    assert_eq!(values_of(&message, "head"), [bench.head()], "{}", message);
    assert_eq!(
        values_of(&message, "taken back"),
        commits_after(&bench, &head),
        "{}",
        message
    );
    assert!(values_of(&message, "seconds").is_empty(), "{}", message);

    // No second take-back is needed, and one more writes no second end.
    let run = take_back(&bench, &[]);
    ended_brought(&bench, &stamp, &text_of(&run.stderr));
}

#[test]
fn test_WB_BUILD_466_after_one_take_back_of_the_tester_s_round_the_coder_is_started_at_once() {
    // The end says `brought`, and has no line `seconds:`: the round no longer holds the plan (WB-BUILD-425), and the
    // tester's commits are known from it (WB-VIEW-246).
    let bench = bench();
    let (_, view) = kept_with_no_end(&bench, "tester", None);
    two_tests_in(&view);
    let sandbox = pass_through(&bench);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(0), "{}", text_of(&run.stderr));

    let run = bench.start_by(&sandbox, &["start", "coder", "54"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}{}", text_of(&run.stdout), err);
    assert!(bench.started(), "{}", err);
}

#[test]
fn test_WB_BUILD_466_a_take_back_that_leaves_the_view_kept_ends_the_round_brought_with_no_branch_and_no_head() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    commit_in(&view, "tests/test_brake.c", "int first;\n", "First test");
    // Outside `changes` of the plan's file: it is refused, and the view is kept.
    commit_in(&view, "outside.txt", "out\n", "Outside");

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert_eq!(subjects(&bench, 1), ["First test"], "{}", err);
    assert!(view.exists(), "{}", err);
    let message = ended_brought(&bench, &stamp, &err);
    assert_eq!(values_of(&message, "taken back"), [bench.head()], "{}", message);
    assert!(
        values_of(&message, "branch").is_empty() && values_of(&message, "head").is_empty(),
        "{}",
        message
    );
}

#[test]
fn test_WB_BUILD_466_a_take_back_of_the_planner_s_file_onto_the_plan_s_ref_writes_the_end_brought() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "planner", None);
    let head = bench.head();
    commit_in(&view, ".watchbill/plans/54.yml", "issue: '54'\n", "The file again");

    let run = bench.start(&["start", "planner", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    planner_file_on_ref(&bench, "54", &head, "issue: '54'\n");
    let message = ended_brought(&bench, &stamp, &err);
    // Nothing of the planner goes on the branch, so no commit is named as taken back.
    assert!(values_of(&message, "taken back").is_empty(), "{}", message);
}

#[test]
fn test_WB_BUILD_466_clean_that_brings_in_a_round_with_no_end_writes_its_end_brought() {
    // Its session ended, and its end could not be recorded then. (A view cut off is kept by `wb clean`: WB-VIEW-132.)
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", Some(RAN));
    two_tests_in(&view);
    let head = bench.head();

    let run = wb_state(&bench, &["clean"]);

    let (out, err) = (text_of(&run.stdout), text_of(&run.stderr));
    assert_eq!(code(&run), Some(0), "{}{}", out, err);
    assert!(out.contains("Brought in 2 commits from "), "{}{}", out, err);
    let message = ended_brought(&bench, &stamp, &err);
    assert_eq!(values_of(&message, "branch"), ["plan-54"], "{}", message);
    assert_eq!(
        values_of(&message, "taken back"),
        commits_after(&bench, &head),
        "{}",
        message
    );
    // What `wb clean` says of it is in its own words (WB-VIEW-354).
    says_no_take_back(&format!("{}{}", out, err));
}

#[test]
fn test_WB_VIEW_427_clean_n_says_the_end_it_would_write_and_writes_nothing() {
    let bench = bench();
    let (_, view) = kept_with_no_end(&bench, "tester", Some(RAN));
    commit_in(&view, "tests/test_brake.c", "int first;\n", "First test");
    let refs = bench.git_text(&["for-each-ref"]);
    let pushed = pushed_plan_tip(&bench);

    let run = wb_state(&bench, &["clean", "-n"]);

    let out = text_of(&run.stdout);
    assert_eq!(code(&run), Some(0), "{}{}", out, text_of(&run.stderr));
    assert_eq!(bench.git_text(&["for-each-ref"]), refs);
    assert_eq!(pushed_plan_tip(&bench), pushed);
    assert!(view.exists());
    assert!(
        out.contains(&format!("Would bring in {}: 1 commit not taken\n", view.display())),
        "{}",
        out
    );
    assert!(
        out.lines()
            .any(|line| line.starts_with("Would ") && line.contains("tester round 1") && line.contains("brought")),
        "the end is not said: {}",
        out
    );
}

#[test]
fn test_WB_BUILD_466_where_the_end_cannot_be_pushed_the_commits_stay_and_a_limit_says_it_is_not_recorded() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    two_tests_in(&view);
    let hook = Path::new(&bare_of(&bench)).join("hooks/pre-receive");
    script(&hook, "echo 'no end here' >&2\nexit 1\n");
    let pushed = pushed_plan_tip(&bench);

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert_eq!(subjects(&bench, 2), ["Second test", "First test"], "{}", err);
    assert!(
        err.lines()
            .any(|line| line.contains("limit: ") && line.contains("the end of the session is not recorded")),
        "{}",
        err
    );
    assert_eq!(pushed_plan_tip(&bench), pushed, "{}", err);
    assert!(
        !err.contains("recorded as brought"),
        "the end of {} is said as recorded: {}",
        stamp,
        err
    );
}

#[test]
fn test_WB_BUILD_466_no_end_is_written_where_the_round_has_one_or_the_view_is_of_another_stamp() {
    // A guard: it holds before the change too, as no take-back with commits writes an end.
    for (case, args) in [
        ("ended", &["start", "tester", "54", "--take-back"][..]),
        ("ended", &["clean"][..]),
        ("another", &["start", "tester", "54", "--take-back"][..]),
        ("another", &["clean"][..]),
    ] {
        let bench = bench();
        let (stamp, view) = kept_with_no_end(&bench, "tester", Some(RAN));
        commit_in(&view, "tests/test_brake.c", "int first;\n", "First test");
        end_with(&bench, &stamp, "end: failed\nseconds: 5\n");
        if case == "another" {
            // The round 2 has no end, and no start of it is here: it may run on another machine.
            last_stamp_with_no_end(&bench, 2);
        }
        let tip = plan_tip(&bench);

        let run = wb_state(&bench, args);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(0), "{} {:?}: {}", case, args, err);
        assert_eq!(subjects(&bench, 1), ["First test"], "{} {:?}: {}", case, args, err);
        assert_eq!(plan_tip(&bench), tip, "{} {:?}: {}", case, args, err);
    }
}

#[test]
fn test_WB_BUILD_466_no_end_is_written_where_nothing_is_brought_or_the_session_still_runs_here() {
    // A guard: it holds before the change too.
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    commit_in(&view, "outside.txt", "out\n", "Outside");
    let head = bench.head();
    let run = take_back(&bench, &[]);
    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert_eq!(bench.head(), head, "{}", err);
    assert_eq!(plan_tip(&bench), Some(stamp), "{}", err);

    let bench = self::bench();
    let bin = folder_named("bin");
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    commit_in(&view, "tests/test_brake.c", "int first;\n", "First test");
    let session = "2026-12-09T055100Z-tester-54";
    let (_running, _) = runs_here(&bench, &bin, session, &message_of(&bench, &stamp));
    for args in [&["start", "tester", "54", "--take-back"][..], &["clean"][..]] {
        let run = wb_state(&bench, args);
        let err = text_of(&run.stderr);
        assert_eq!(plan_tip(&bench).as_ref(), Some(&stamp), "{:?}: {}", args, err);
        assert!(view.exists(), "{:?}: {}", args, err);
    }
}

// ---- #751, the two points settled after the tests: an end that could not be written, and questions left to push ----

/// Makes the bare repository that `origin` pushes to refuse a commit whose message starts with `[end]`.
fn refuse_ends_at_origin(bench: &Bench) {
    let hook = Path::new(&bare_of(bench)).join("hooks/pre-receive");
    script(&hook, "while read old new ref; do\n  if git log -1 --format=%B \"$new\" | head -n 1 | grep -q '^\\[end\\]'; then echo 'no end here' >&2; exit 1; fi\ndone\nexit 0\n");
}

/// Lets `origin` take every push again.
fn let_origin_take(bench: &Bench) {
    fs::remove_file(Path::new(&bare_of(bench)).join("hooks/pre-receive")).unwrap();
}

#[test]
fn test_WB_BUILD_516_the_take_back_after_an_end_that_could_not_be_pushed_writes_brought_with_the_commits_taken() {
    // The commits are in and the view is gone: the lines of the start say what was taken.
    for (outcome, first) in [
        (None, &["start", "tester", "54", "--take-back"][..]),
        (Some(RAN), &["start", "tester", "54", "--take-back"][..]),
        (Some(RAN), &["clean"][..]),
    ] {
        let bench = bench();
        let (stamp, view) = kept_with_no_end(&bench, "tester", outcome);
        two_tests_in(&view);
        let head = bench.head();
        refuse_ends_at_origin(&bench);
        let run = wb_state(&bench, first);
        assert_eq!(code(&run), Some(1), "{:?}: {}", first, text_of(&run.stderr));
        assert!(!view.exists(), "{:?}: {}", first, text_of(&run.stderr));
        assert!(ends_of(&bench, &stamp).is_empty(), "{:?}", first);
        let_origin_take(&bench);

        let run = take_back(&bench, &[]);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(0), "{:?}: {}", first, err);
        let message = ended_brought(&bench, &stamp, &err);
        assert_eq!(values_of(&message, "branch"), ["plan-54"], "{}", message);
        assert_eq!(values_of(&message, "head"), [bench.head()], "{}", message);
        assert_eq!(
            values_of(&message, "taken back"),
            commits_after(&bench, &head),
            "{}",
            message
        );
    }
}

#[test]
fn test_WB_BUILD_516_the_take_back_of_an_empty_view_whose_commits_were_taken_before_writes_brought() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    two_tests_in(&view);
    put(&view, "src/left.c", "int left;\n");
    let head = bench.head();
    refuse_ends_at_origin(&bench);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(view.exists(), "{}", text_of(&run.stderr));
    let_origin_take(&bench);
    fs::remove_file(view.join("src/left.c")).unwrap();

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    assert!(!view.exists(), "{}", err);
    let message = ended_brought(&bench, &stamp, &err);
    assert_eq!(
        values_of(&message, "taken back"),
        commits_after(&bench, &head),
        "{}",
        message
    );
}

#[test]
fn test_WB_BUILD_516_the_take_back_after_the_planner_s_file_came_onto_the_plan_s_ref_writes_brought() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "planner", None);
    let head = bench.head();
    commit_in(&view, ".watchbill/plans/54.yml", "issue: '54'\n", "The file again");
    refuse_ends_at_origin(&bench);
    let run = bench.start(&["start", "planner", "54", "--take-back"]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(!view.exists(), "{}", text_of(&run.stderr));
    planner_file_on_ref(&bench, "54", &head, "issue: '54'\n");
    let_origin_take(&bench);

    let run = bench.start(&["start", "planner", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    let message = ended_brought(&bench, &stamp, &err);
    assert!(values_of(&message, "taken back").is_empty(), "{}", message);
}

#[test]
fn test_WB_BUILD_516_commits_taken_that_the_branch_no_longer_holds_are_not_named_as_brought() {
    // The branch was set back after the take-back: the work is not in the plan, and the view is gone. That is said
    // before the end is written.
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    two_tests_in(&view);
    let head = bench.head();
    refuse_ends_at_origin(&bench);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let_origin_take(&bench);
    git(&bench.repo.path, &["reset", "-q", "--hard", &head]);

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    let ends = ends_of(&bench, &stamp);
    assert_eq!(ends.len(), 1, "{:?}\n{}", ends, err);
    let message = message_of(&bench, &ends[0]);
    assert_eq!(values_of(&message, "end"), ["interrupted"], "{}", message);
    assert!(values_of(&message, "taken back").is_empty(), "{}", message);
    let lost = err.find("name 2 commits taken back that plan-54 does not hold");
    let wrote = err.find("wrote the end of the session");
    assert!(lost.is_some() && lost < wrote, "{}", err);
}

#[test]
fn test_WB_BUILD_516_where_the_branch_lost_one_of_the_commits_taken_the_end_names_the_others_and_no_branch() {
    // The tester's commits are then not known, and a coder is refused (WB-VIEW-246). A subject that ends with the words
    // of the line `take-back` is a subject.
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    commit_in(
        &view,
        "tests/test_brake.c",
        "int first;\n",
        "First test of the take-back",
    );
    commit_in(&view, "src/new.c", "int second;\n", "Second test");
    refuse_ends_at_origin(&bench);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let_origin_take(&bench);
    git(&bench.repo.path, &["reset", "-q", "--hard", "HEAD~1"]);

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    let message = ended_brought(&bench, &stamp, &err);
    assert_eq!(values_of(&message, "taken back"), [bench.head()], "{}", message);
    assert!(
        values_of(&message, "branch").is_empty() && values_of(&message, "head").is_empty(),
        "{}",
        message
    );
}

#[test]
fn test_WB_BUILD_517_no_end_goes_over_a_questions_commit_left_to_push_by_hand_until_it_is_pushed() {
    if !sandbox("test_WB_BUILD_517") {
        return;
    }
    for args in [&["start", "tester", "54", "--take-back"][..], &["clean"][..]] {
        let bench = bench();
        refuse_questions_at_origin(&bench);
        fs::write(bench.at("write-questions"), TESTER_QUESTIONS).unwrap();
        bench.session(
            "cat {log}/write-questions > /run/watchbill/questions\n\
             mkdir -p tests && echo 'int first;' > tests/test_brake.c\n\
             git add -f tests/test_brake.c && git commit -q -m 'First test'\n\
             echo 'int second;' > src/new.c\nexit 0\n",
        );
        let head = bench.head();
        let run = bench.start(&["start", "tester", "54"]);
        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(1), "{}", err);
        let after = err
            .split("push it by hand: `git push origin ")
            .nth(1)
            .unwrap_or_else(|| panic!("no command to push by hand: {}", err));
        let (command, _) = after.split_once('`').unwrap();
        let stamp = plan_tip(&bench).unwrap();
        // A person commits in the kept view what the session left uncommitted.
        let view = bench.below("views").last().unwrap().clone();
        commit_in(&view, "src/new.c", "int second;\n", "Second test");

        if args == ["clean"] {
            let run = wb_state(&bench, &["clean", "-n"]);
            let out = text_of(&run.stdout);
            assert!(out.contains("Would bring in ") && !out.contains("brought"), "{}", out);
        }
        let run = wb_state(&bench, args);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(1), "{:?}: {}", args, err);
        assert_eq!(
            subjects(&bench, 2),
            ["Second test", "First test"],
            "{:?}: {}",
            args,
            err
        );
        assert!(!view.exists(), "{:?}: {}", args, err);
        assert_eq!(plan_tip(&bench).as_ref(), Some(&stamp), "{:?}: {}", args, err);
        assert!(
            err.lines().any(|line| line.contains("limit: ")
                && line.contains("the end of the session is not recorded")
                && line.contains(&format!("`git push origin {}`", command))),
            "{:?}: {}",
            args,
            err
        );
        // The push printed still goes through, and the end is written after the questions.
        let_origin_take(&bench);
        bench.git_text(&["push", "origin", command]);

        let run = take_back(&bench, &[]);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(0), "{:?}: {}", args, err);
        let message = ended_brought(&bench, &stamp, &err);
        assert_eq!(
            values_of(&message, "taken back"),
            commits_after(&bench, &head),
            "{}",
            message
        );
    }
}

// ---- #751, the first review of the pull request ----

#[test]
fn test_WB_BUILD_516_where_the_branch_is_not_in_this_repository_no_end_is_written_and_a_limit_says_why() {
    // As after a merge that deleted it: whether the plan holds the work cannot be told, and an end is written once.
    for outcome in [None, Some(RAN)] {
        let bench = bench();
        let (stamp, view) = kept_with_no_end(&bench, "tester", outcome);
        two_tests_in(&view);
        let before = bench.head();
        refuse_ends_at_origin(&bench);
        let run = take_back(&bench, &[]);
        assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
        let_origin_take(&bench);
        let tip = bench.head();
        git(&bench.repo.path, &["checkout", "-q", "--detach"]);
        git(&bench.repo.path, &["branch", "-q", "-D", "plan-54"]);

        let run = take_back(&bench, &[]);

        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(1), "{:?}: {}", outcome, err);
        assert!(ends_of(&bench, &stamp).is_empty(), "{:?}: {}", outcome, err);
        assert!(
            err.lines().any(|line| line.contains("limit: ")
                && line.contains("the end of the session is not recorded")
                && line.contains("plan-54 is not in this repository")),
            "{:?}: {}",
            outcome,
            err
        );

        // With the branch back, the next one writes the end.
        git(&bench.repo.path, &["branch", "-q", "plan-54", &tip]);
        let run = take_back(&bench, &[]);
        let err = text_of(&run.stderr);
        assert_eq!(code(&run), Some(0), "{:?}: {}", outcome, err);
        let message = ended_brought(&bench, &stamp, &err);
        assert_eq!(
            values_of(&message, "taken back"),
            commits_after(&bench, &before),
            "{}",
            message
        );
    }
}

#[test]
fn test_WB_BUILD_516_a_commit_that_two_take_backs_at_once_both_wrote_down_is_named_once() {
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", None);
    two_tests_in(&view);
    let head = bench.head();
    refuse_ends_at_origin(&bench);
    let run = take_back(&bench, &[]);
    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    let_origin_take(&bench);
    // The other take-back appended the same lines.
    let session = bench.below("sessions").last().unwrap().clone();
    let back = read(&session.join("back"));
    fs::write(session.join("back"), format!("{}{}", back, back)).unwrap();

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    let message = ended_brought(&bench, &stamp, &err);
    assert_eq!(
        values_of(&message, "taken back"),
        commits_after(&bench, &head),
        "{}",
        message
    );
}

#[test]
fn test_WB_BUILD_466_where_the_lines_of_the_take_back_are_not_written_the_end_names_no_branch_and_no_head() {
    // The end of the session itself brought the first commit in, and its lines alone say so. The lines of this take-back
    // cannot be written, so the end cannot say that it names all: the tester's commits are not known (WB-VIEW-246).
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "tester", Some(RAN));
    commit_in(&view, "tests/test_brake.c", "int first;\n", "First test");
    let from = git_text_in(&view, &["rev-parse", "HEAD"]).trim().to_string();
    commit_in(&bench.repo.path, "tests/test_brake.c", "int first;\n", "First test");
    let first = bench.head();
    let session = bench.below("sessions").last().unwrap().clone();
    fs::write(
        session.join("back"),
        format!(
            "taken: {} First test\ntook: {} {}\nview: kept {}\n",
            first,
            from,
            first,
            view.display()
        ),
    )
    .unwrap();
    commit_in(&view, "src/new.c", "int second;\n", "Second test");
    // The file that `back` is written through is in the way.
    fs::create_dir(session.join("back.new")).unwrap();

    let run = take_back(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(
        err.contains("the lines of this take-back could not be written"),
        "{}",
        err
    );
    assert!(!view.exists(), "{}", err);
    let message = ended_brought(&bench, &stamp, &err);
    assert_eq!(values_of(&message, "taken back"), [bench.head()], "{}", message);
    assert!(
        values_of(&message, "branch").is_empty() && values_of(&message, "head").is_empty(),
        "{}",
        message
    );
}

#[test]
fn test_WB_BUILD_516_a_planner_s_file_that_is_the_plan_s_already_is_not_brought() {
    // The second commit undoes the first: nothing is written on the plan's ref but the end.
    let bench = bench();
    let (stamp, view) = kept_with_no_end(&bench, "planner", None);
    let held = file_of_ref(&bench, "54").expect("the plan's file is on its ref");
    commit_in(&view, ".watchbill/plans/54.yml", "issue: '54'\n", "The file again");
    commit_in(&view, ".watchbill/plans/54.yml", &held, "As it was");

    let run = bench.start(&["start", "planner", "54", "--take-back"]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(0), "{}", err);
    let tip = plan_tip(&bench).unwrap();
    assert_eq!(
        bench.git_text(&["rev-parse", &format!("{}^1", tip)]).trim(),
        stamp,
        "{}",
        err
    );
    ended_interrupted(&bench, &tip, &stamp, &err);
    let session = bench.below("sessions").last().unwrap().clone();
    assert!(!read(&session.join("back")).contains("file: taken"), "{}", err);
}
