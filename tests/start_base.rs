//! The base of `wb start` (#820): the commit the view, and then the branch, is made from, and the line that says it:
//! `base: <short commit> (<where it comes from>), <n> commits behind origin/<default>, as last fetched, <time>`.
//!
//! `wb` runs in the test process, through `watchbill::start_on`, in a repository of the test's own with a stand-in for
//! the session and for bubblewrap, as `tests/view.rs` does (the bench below is made as that file's). Nothing reaches
//! the network: `origin` is a bare repository beside the checkout, which a test fetches from by its path and then
//! gives back its address of `example.invalid`, whose `ssh` is a stand-in that writes `network` where it is run.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]
#![allow(dead_code)]

mod common;

use common::json::{self, Json};
use common::*;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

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
    // Issue 99 has no file: its branch is there for a role started alone.
    git(&repo.path, &["branch", "plan-99"]);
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

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

/// A stand-in for bubblewrap that makes no sandbox: it runs the words after `--` in the checkout, with `VIEW` naming
/// the folder bound at it.
fn pass_through(bench: &Bench) -> PathBuf {
    let stand_in = bench.at("bwrap");
    script(
        &stand_in,
        "here=$(pwd -P)\nVIEW=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --) shift; break ;;\n    --bind|--ro-bind)\n      if [ -z \"$VIEW\" ] && [ \"$3\" = \"$here\" ]; then VIEW=\"$2\"; fi\n      shift 3 ;;\n    *) shift ;;\n  esac\ndone\nexport VIEW\nexec \"$@\"\n",
    );
    stand_in
}

/// The bench with `main` checked out and no branch of 54: the starts of a coder give `--branch plan-54`.
fn on_main_with_no_54() -> Bench {
    let bench = bench();
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    git(&bench.repo.path, &["branch", "-D", "-q", "plan-54"]);
    bench
}

/// The same, with the local `main` a commit ahead of `origin/main`, which the bench has at the same commit.
fn on_main_ahead_of_origin() -> Bench {
    let bench = on_main_with_no_54();
    put(&bench.repo.path, "NOTES.txt", "a note of the team\n");
    git(&bench.repo.path, &["add", "NOTES.txt"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "A note"]);
    assert!(!bench.git_text(&["rev-list", "origin/main..main"]).trim().is_empty());
    bench
}

/// A coder that notes the file `src/brake.c` it finds in its view and commits a change of it there.
fn coder_noting(bench: &Bench) {
    bench.session(
        "cd \"${VIEW:-.}\" && cat src/brake.c > {log}/brake && echo 'int brake(void) { return 3; }' > src/brake.c && git add src/brake.c && git -c commit.gpgsign=false commit -q -m 'The brake'\n",
    );
}

const BRAKE_OF_ORIGIN: &str = "int brake(void) { return 9; }\n";
const BRAKE_OF_PLAN: &str = "int brake(void) { return 2; }\n";

fn start_coder(bench: &Bench, more: &[&str]) -> Output {
    let mut args = vec!["start", "coder", "54", "--branch", "plan-54"];
    args.extend_from_slice(more);
    bench.start_by(&pass_through(bench), &args)
}

fn dry_coder(bench: &Bench, more: &[&str]) -> Output {
    let mut args = vec!["start", "coder", "54", "--branch", "plan-54", "-n"];
    args.extend_from_slice(more);
    bench.start_by(&pass_through(bench), &args)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

impl Bench {
    fn bare(&self) -> PathBuf {
        self.repo.path.parent().unwrap().join("origin.git")
    }

    /// `n` commits made on `parent`, the last of which has `src/brake.c` as `brake`, made in a worktree of its own and
    /// not in the checkout. The last commit.
    fn commits_on(&self, parent: &str, brake: &str, n: usize) -> String {
        self.commits_on_with(parent, brake, n, false)
    }

    /// As `commits_on`, the first commit holding the list of signers of `main` where `signers` is true: origin's
    /// default branch must hold it for the plan's file to count.
    fn commits_on_with(&self, parent: &str, brake: &str, n: usize, signers: bool) -> String {
        let work = folder_named("work");
        let dir = work.path.join("tree");
        git(&self.repo.path, &["worktree", "add", "-q", "--detach", dir.to_str().unwrap(), parent]);
        for i in 0..n {
            let text = if i + 1 == n {
                brake.to_string()
            } else {
                format!("int brake(void) {{ return {}; }}\n", 100 + i)
            };
            put(&dir, "src/brake.c", &text);
            if signers && i == 0 {
                git(&dir, &["checkout", "-q", "main", "--", ".watchbill/signers"]);
            }
            git(&dir, &["commit", "-q", "-a", "-m", &format!("Origin {}", i)]);
        }
        let tip = git_text(&dir, &["rev-parse", "HEAD"]).unwrap();
        git(&self.repo.path, &["worktree", "remove", "--force", dir.to_str().unwrap()]);
        tip
    }

    /// Origin's `main` is `tip`, as a fetch left it: the commit pushed to the bare repository beside the checkout, and
    /// fetched by its path; `origin` gets its address back. The seconds before and after the fetch.
    fn origin_at(&self, tip: &str) -> (u64, u64) {
        let bare = self.bare();
        let bare = bare.to_str().unwrap();
        git(&self.repo.path, &["push", "-q", "--force", bare, &format!("{}:refs/heads/main", tip)]);
        git(&self.repo.path, &["config", "remote.origin.url", bare]);
        let before = now();
        git(&self.repo.path, &["fetch", "-q", "origin"]);
        let after = now();
        git(&self.repo.path, &["config", "remote.origin.url", "ssh://example.invalid/brakes/controller.git"]);
        (before, after)
    }

    /// Origin's `main` `n` commits ahead of the local `main`, the last with `brake` as `src/brake.c`.
    fn origin_ahead(&self, n: usize) -> (u64, u64) {
        let tip = self.commits_on("main", BRAKE_OF_ORIGIN, n);
        self.origin_at(&tip)
    }

    /// Origin's `main` and the local `main` parted: origin's one commit past the parent of the local one.
    fn origin_parted(&self) {
        let tip = self.commits_on_with("main~1", BRAKE_OF_ORIGIN, 1, true);
        self.origin_at(&tip);
    }

    fn no_origin_main(&self) {
        git(&self.repo.path, &["update-ref", "-d", "refs/remotes/origin/main"]);
        git(&self.repo.path, &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"]);
    }

    fn rev(&self, name: &str) -> String {
        self.git_text(&["rev-parse", name]).trim().to_string()
    }

    fn fetch_head(&self) -> PathBuf {
        let path = self.git_text(&["rev-parse", "--git-path", "FETCH_HEAD"]).trim().to_string();
        let path = PathBuf::from(path);
        if path.is_absolute() { path } else { self.repo.path.join(path) }
    }

    /// What is written of a start: the folders of the state, the calls of the stand-ins, every ref of the checkout and
    /// of the bare repository.
    fn written(&self) -> String {
        self.written_with(true)
    }

    /// The same, without the folder of the lines of a start, which a refused start writes too (#124).
    fn written_but_the_lines(&self) -> String {
        self.written_with(false)
    }

    fn written_with(&self, lines: bool) -> String {
        let sessions = if lines { self.below("sessions") } else { Vec::new() };
        format!(
            "sessions {:?}\nviews {:?}\ncalls {:?}\nrefs\n{}\nbare\n{}",
            sessions,
            self.below("views"),
            self.calls(),
            self.git_text(&["for-each-ref"]),
            git_text(&self.bare(), &["for-each-ref"]).unwrap_or_default(),
        )
    }
}

/// The line of the base in what a start said on standard error, without `wb start coder: `.
fn base_said(err: &str) -> String {
    err.lines()
        .find_map(|line| line.strip_prefix("wb start coder: base: "))
        .unwrap_or_else(|| panic!("no line `wb start coder: base: …` in:\n{}", err))
        .to_string()
}

/// The line of the base in what a dry run said on standard output.
fn base_dry(out: &str) -> String {
    out.lines()
        .find_map(|line| line.strip_prefix("base: "))
        .unwrap_or_else(|| panic!("no line `base: …` in:\n{}", out))
        .to_string()
}

/// A line of the base cut into its short commit and the rest: `<where>), …` after ` (`. The short commit is the start
/// of the hash of `commit`, 7 characters or more.
fn cut(line: &str, commit: &str) -> String {
    let (short, rest) = line.split_once(' ').unwrap_or_else(|| panic!("no short commit in `{}`", line));
    assert!(short.len() >= 7 && commit.starts_with(short), "`{}` is no start of {}", short, commit);
    rest.to_string()
}

/// The times of the seconds `before` to `after`, as `wb` writes them, and 1 second of leeway on either side.
fn times(before: u64, after: u64) -> Vec<String> {
    (before.saturating_sub(1)..=after + 1).map(watchbill::prompt::utc).collect()
}

fn fetched_in(rest: &str, window: &[String]) -> bool {
    window.iter().any(|time| rest.ends_with(&format!(", as last fetched, {}", time)))
}

// ---- WB-BUILD-516: the newer of the local default branch and origin's is the base ----

#[test]
fn test_WB_BUILD_516_origin_s_default_branch_ahead_of_the_local_one_is_the_commit_the_view_and_the_branch_are_made_from(
) {
    let bench = on_main_with_no_54();
    let main = bench.rev("main");
    let tip = bench.commits_on("main", BRAKE_OF_ORIGIN, 3);
    bench.origin_at(&tip);
    coder_noting(&bench);

    let run = start_coder(&bench, &[]);

    ok(&run);
    assert_eq!(bench.left("brake"), BRAKE_OF_ORIGIN, "the view is not made from origin's commit");
    assert_eq!(bench.rev("plan-54~1"), tip, "the branch is not made from origin's commit");
    // The local branch is not moved, and nothing of origin's is brought into the checkout.
    assert_eq!(bench.rev("main"), main);
    assert_eq!(bench.head(), main);
    assert_eq!(read(&bench.repo.path.join("src/brake.c")), "int brake(void) { return 1; }\n");
}

#[test]
fn test_WB_BUILD_516_the_local_default_branch_that_holds_origin_s_is_the_commit_the_view_and_the_branch_are_made_from(
) {
    let bench = on_main_ahead_of_origin();
    let main = bench.rev("main");
    coder_noting(&bench);

    let run = start_coder(&bench, &[]);

    ok(&run);
    assert_eq!(bench.left("brake"), "int brake(void) { return 1; }\n");
    assert_eq!(bench.rev("plan-54~1"), main);
}

#[test]
fn test_WB_BUILD_516_the_line_of_the_base_names_origin_s_branch_where_it_is_the_base_and_the_local_one_where_it_is() {
    let bench = on_main_ahead_of_origin();
    let main = bench.rev("main");
    let run = start_coder(&bench, &[]);
    ok(&run);
    let said = cut(&base_said(&text_of(&run.stderr)), &main);
    assert!(said.starts_with("(main), "), "{}", said);

    let bench = on_main_with_no_54();
    let tip = bench.commits_on("main", BRAKE_OF_ORIGIN, 2);
    bench.origin_at(&tip);
    let run = start_coder(&bench, &[]);
    ok(&run);
    let said = cut(&base_said(&text_of(&run.stderr)), &tip);
    assert!(said.starts_with("(origin/main), "), "{}", said);
}

// ---- WB-BUILD-517: default branches that have parted are refused ----

fn parted() -> Bench {
    let bench = on_main_with_no_54();
    bench.origin_parted();
    assert!(!bench.git_text(&["rev-list", "main..origin/main"]).trim().is_empty());
    assert!(!bench.git_text(&["rev-list", "origin/main..main"]).trim().is_empty());
    bench
}

#[test]
fn test_WB_BUILD_517_default_branches_that_have_parted_end_the_start_with_1_as_a_limit_naming_both_and_git_pull() {
    let bench = parted();

    let run = start_coder(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    let line = err
        .lines()
        .find(|line| line.starts_with("wb start coder: limit: "))
        .unwrap_or_else(|| panic!("no limit in:\n{}", err));
    assert!(line.contains("origin/main"), "{}", line);
    assert!(line.replace("origin/main", "").contains("main"), "{}", line);
    assert!(line.contains("git pull"), "{}", line);
    assert!(!bench.started(), "{:?}", bench.calls());
}

#[test]
fn test_WB_BUILD_517_the_refusal_is_before_anything_is_written_or_posted() {
    let bench = parted();
    let before = bench.written_but_the_lines();

    let run = start_coder(&bench, &[]);

    assert_eq!(code(&run), Some(1), "{}", text_of(&run.stderr));
    assert!(text_of(&run.stderr).contains("git pull"), "{}", text_of(&run.stderr));
    assert_eq!(bench.written_but_the_lines(), before);
    assert!(bench.git_text(&["branch", "--list", "plan-54"]).is_empty());
    assert!(!bench.any_posted());
}

#[test]
fn test_WB_BUILD_517_with_the_plan_s_branch_there_default_branches_that_have_parted_do_not_refuse() {
    let bench = bench();
    bench.origin_parted();
    git(&bench.repo.path, &["checkout", "-q", "plan-54"]);

    let run = bench.start_by(&pass_through(&bench), &["start", "coder", "54"]);

    ok(&run);
    assert!(bench.started());
}

// ---- WB-BUILD-518 and WB-BUILD-522: the plan's branch behind origin's default branch ----

#[test]
fn test_WB_BUILD_518_a_base_that_lacks_commits_of_origin_says_how_many_and_as_last_fetched() {
    let bench = bench();
    let plan = bench.rev("plan-54");
    let (before, after) = bench.origin_ahead(4);

    let run = start_coder(&bench, &[]);

    ok(&run);
    let rest = cut(&base_said(&text_of(&run.stderr)), &plan);
    assert!(rest.starts_with("(plan-54), 4 commits behind origin/main, as last fetched, "), "{}", rest);
    assert!(fetched_in(&rest, &times(before, after)), "{}", rest);
}

#[test]
fn test_WB_BUILD_518_the_count_is_of_the_commits_of_origin_that_the_base_does_not_hold() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.c", BRAKE_OF_PLAN);
    git(&bench.repo.path, &["commit", "-q", "-a", "-m", "Work on 54"]);
    let plan = bench.rev("plan-54");
    // Two commits of origin's, past the commit where the plan's branch has its own work, and one of the plan's own.
    bench.origin_at(&bench.commits_on("plan-54~1", BRAKE_OF_ORIGIN, 2));

    let run = start_coder(&bench, &[]);

    ok(&run);
    let rest = cut(&base_said(&text_of(&run.stderr)), &plan);
    assert!(rest.starts_with("(plan-54), 2 commits behind origin/main, as last fetched, "), "{}", rest);
}

#[test]
fn test_WB_BUILD_522_where_the_plan_s_branch_is_behind_origin_s_default_branch_the_same_line_says_so_with_the_branch_as_its_source(
) {
    let bench = bench();
    let plan = bench.rev("plan-54");
    bench.origin_ahead(3);

    let run = start_coder(&bench, &[]);

    ok(&run);
    let err = text_of(&run.stderr);
    let lines: Vec<&str> = err.lines().filter(|line| line.contains("commits behind origin/main")).collect();
    assert_eq!(lines.len(), 1, "{}", err);
    let line = base_said(&err);
    assert!(line.starts_with(&plan[..7]), "{}", line);
    assert!(line.contains("(plan-54), 3 commits behind origin/main"), "{}", line);
}

// ---- WB-BUILD-519: a base that lacks nothing of origin's ----

#[test]
fn test_WB_BUILD_519_a_local_default_branch_that_holds_origin_s_says_up_to_date_in_the_place_of_the_count() {
    let bench = on_main_ahead_of_origin();
    let main = bench.rev("main");

    let run = start_coder(&bench, &[]);

    ok(&run);
    let rest = cut(&base_said(&text_of(&run.stderr)), &main);
    assert!(rest.starts_with("(main), up to date with origin/main, as last fetched, "), "{}", rest);
    assert!(!rest.contains("behind"), "{}", rest);
}

#[test]
fn test_WB_BUILD_519_origin_s_default_branch_as_the_base_says_up_to_date() {
    let bench = on_main_with_no_54();
    let tip = bench.commits_on("main", BRAKE_OF_ORIGIN, 2);
    let (before, after) = bench.origin_at(&tip);

    let run = start_coder(&bench, &[]);

    ok(&run);
    let rest = cut(&base_said(&text_of(&run.stderr)), &tip);
    assert!(rest.starts_with("(origin/main), up to date with origin/main, as last fetched, "), "{}", rest);
    assert!(fetched_in(&rest, &times(before, after)), "{}", rest);
}

#[test]
fn test_WB_BUILD_519_a_plan_s_branch_that_holds_origin_s_default_branch_says_up_to_date() {
    let bench = bench();
    let plan = bench.rev("plan-54");

    let run = start_coder(&bench, &[]);

    ok(&run);
    let rest = cut(&base_said(&text_of(&run.stderr)), &plan);
    assert!(rest.starts_with("(plan-54), up to date with origin/main, as last fetched, "), "{}", rest);
}

// ---- WB-BUILD-520: no default branch of origin here ----

#[test]
fn test_WB_BUILD_520_where_origin_holds_no_default_branch_the_line_says_so_and_the_start_goes_on() {
    let bench = on_main_with_no_54();
    bench.no_origin_main();
    let main = bench.rev("main");
    coder_noting(&bench);

    let run = start_coder(&bench, &[]);

    ok(&run);
    let said = base_said(&text_of(&run.stderr));
    assert_eq!(cut(&said, &main), "(main), no origin/main here to compare with", "{}", said);
    assert_eq!(bench.rev("plan-54~1"), main);
    assert!(bench.started());
}

#[test]
fn test_WB_BUILD_520_the_plan_s_branch_is_the_source_where_it_is_there_and_origin_holds_no_default_branch() {
    let bench = bench();
    bench.no_origin_main();
    let plan = bench.rev("plan-54");

    let run = start_coder(&bench, &[]);

    ok(&run);
    let said = base_said(&text_of(&run.stderr));
    assert_eq!(cut(&said, &plan), "(plan-54), no origin/main here to compare with", "{}", said);
}

// ---- WB-BUILD-521: the line of the base is said before anything is written ----

/// A writer for standard error that notes what was written of the start when the line of the base is said.
struct Watch<'a> {
    bench: &'a Bench,
    said: String,
    when: Option<String>,
}

impl Write for Watch<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.said.push_str(&String::from_utf8_lossy(buf));
        if self.when.is_none() && self.said.contains("wb start coder: base: ") {
            self.when = Some(self.bench.written());
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn test_WB_BUILD_521_nothing_is_written_when_the_line_of_the_base_is_said() {
    let bench = on_main_with_no_54();
    bench.origin_ahead(2);
    let before = bench.written();
    let mut watch = Watch { bench: &bench, said: String::new(), when: None };

    let run = bench.start_saying(
        &pass_through(&bench),
        &["start", "coder", "54", "--branch", "plan-54"],
        &mut watch,
    );

    assert_eq!(code(&run), Some(0), "{}", watch.said);
    let when = watch.when.unwrap_or_else(|| panic!("no line of the base in:\n{}", watch.said));
    assert_eq!(when, before, "something was written before the line of the base was said");
    assert_ne!(bench.written(), before, "the start wrote nothing");
}

#[test]
fn test_WB_BUILD_521_the_line_of_the_base_comes_before_the_line_of_the_lines_of_the_start() {
    let bench = on_main_with_no_54();

    let run = start_coder(&bench, &[]);

    ok(&run);
    let err = text_of(&run.stderr);
    let lines: Vec<&str> = err.lines().collect();
    let base = lines
        .iter()
        .position(|line| line.starts_with("wb start coder: base: "))
        .unwrap_or_else(|| panic!("{}", err));
    let writes = lines
        .iter()
        .position(|line| line.starts_with("wb start coder: ") && line.contains("will write the lines of this start in"))
        .unwrap_or_else(|| panic!("{}", err));
    assert!(base < writes, "{}", err);
}

// ---- WB-BUILD-523: the plan's branch is the base where it is there, and takes nothing of the default branch ----

#[test]
fn test_WB_BUILD_523_where_the_plan_s_branch_is_behind_origin_the_start_goes_on_from_the_plan_s_branch() {
    let bench = bench();
    put(&bench.repo.path, "src/brake.c", BRAKE_OF_PLAN);
    git(&bench.repo.path, &["commit", "-q", "-a", "-m", "Work on 54"]);
    let plan = bench.rev("plan-54");
    let tip = bench.commits_on("plan-54~1", BRAKE_OF_ORIGIN, 3);
    bench.origin_at(&tip);
    coder_noting(&bench);

    let run = start_coder(&bench, &[]);

    ok(&run);
    assert!(bench.started());
    assert_eq!(bench.left("brake"), BRAKE_OF_PLAN, "the view is not made from the plan's branch");
    assert_eq!(bench.rev("plan-54~1"), plan);
    assert_eq!(bench.git_text(&["log", "-1", "--format=%s", "plan-54"]).trim(), "The brake");
}

#[test]
fn test_WB_BUILD_523_nothing_of_origin_s_default_branch_is_brought_into_the_plan_s_branch() {
    let bench = bench();
    let tip = bench.commits_on("main", BRAKE_OF_ORIGIN, 3);
    bench.origin_at(&tip);
    coder_noting(&bench);

    let run = start_coder(&bench, &[]);

    ok(&run);
    for commit in bench.git_text(&["rev-list", "main..origin/main"]).lines() {
        let run = std::process::Command::new("git")
            .arg("-C")
            .arg(&bench.repo.path)
            .args(["merge-base", "--is-ancestor", commit, "plan-54"])
            .env_clear()
            .envs(env())
            .status()
            .unwrap();
        assert!(!run.success(), "{} of origin's is in plan-54", commit);
    }
    assert_eq!(bench.left("brake"), "int brake(void) { return 1; }\n");
    assert_eq!(bench.git_text(&["show", "plan-54~1:src/brake.c"]), "int brake(void) { return 1; }\n");
}

// ---- WB-BUILD-524: wb start -n says the same line ----

#[test]
fn test_WB_BUILD_524_a_dry_run_says_the_line_of_the_base_as_the_start_does_where_the_plan_s_branch_is_behind() {
    let bench = bench();
    let plan = bench.rev("plan-54");
    bench.origin_ahead(3);
    let before = bench.written();

    let dry = dry_coder(&bench, &[]);

    assert_eq!(code(&dry), Some(0), "{}{}", text_of(&dry.stdout), text_of(&dry.stderr));
    let out = text_of(&dry.stdout);
    assert_eq!(out.lines().next(), Some("would start coder on 54"), "{}", out);
    let said = base_dry(&out);
    assert!(cut(&said, &plan).starts_with("(plan-54), 3 commits behind origin/main, as last fetched, "), "{}", said);
    assert_eq!(bench.written(), before);
    let run = start_coder(&bench, &[]);
    ok(&run);
    assert_eq!(base_said(&text_of(&run.stderr)), said);
}

#[test]
fn test_WB_BUILD_524_a_dry_run_says_the_line_of_the_base_as_the_start_does_where_the_plan_s_branch_is_not_there() {
    let bench = on_main_with_no_54();
    let tip = bench.commits_on("main", BRAKE_OF_ORIGIN, 2);
    bench.origin_at(&tip);

    let dry = dry_coder(&bench, &[]);

    assert_eq!(code(&dry), Some(0), "{}{}", text_of(&dry.stdout), text_of(&dry.stderr));
    let said = base_dry(&text_of(&dry.stdout));
    assert!(cut(&said, &tip).starts_with("(origin/main), up to date with origin/main, as last fetched, "), "{}", said);
    let run = start_coder(&bench, &[]);
    ok(&run);
    assert_eq!(base_said(&text_of(&run.stderr)), said);
}

#[test]
fn test_WB_BUILD_524_a_dry_run_says_the_line_where_origin_holds_no_default_branch() {
    let bench = on_main_with_no_54();
    bench.no_origin_main();
    let main = bench.rev("main");

    let dry = dry_coder(&bench, &[]);

    assert_eq!(code(&dry), Some(0), "{}{}", text_of(&dry.stdout), text_of(&dry.stderr));
    assert_eq!(cut(&base_dry(&text_of(&dry.stdout)), &main), "(main), no origin/main here to compare with");
}

// ---- WB-BUILD-525: nothing asks the network (the code is read in the review for the whole of it) ----

#[test]
fn test_WB_BUILD_525_a_start_and_a_dry_run_ask_no_network_to_choose_the_base_or_say_its_line() {
    let bench = bench();
    bench.origin_ahead(3);
    let tip = bench.rev("origin/main");

    let dry = dry_coder(&bench, &[]);
    assert_eq!(code(&dry), Some(0), "{}", text_of(&dry.stderr));
    base_dry(&text_of(&dry.stdout));
    let run = start_coder(&bench, &[]);
    ok(&run);
    base_said(&text_of(&run.stderr));

    assert!(!bench.at("network").exists(), "ssh was run");
    // Origin's default branch is as it was last fetched.
    assert_eq!(bench.rev("origin/main"), tip);
}

// ---- WB-BUILD-526 and WB-BUILD-527: as last fetched ----

#[test]
fn test_WB_BUILD_526_the_line_says_the_time_of_the_last_fetch_in_utc() {
    let bench = bench();
    let (before, after) = bench.origin_ahead(2);

    let run = start_coder(&bench, &[]);
    ok(&run);
    let said = base_said(&text_of(&run.stderr));
    let (_, time) = said.rsplit_once(", as last fetched, ").unwrap_or_else(|| panic!("{}", said));
    assert!(time.ends_with('Z') && time.len() == 20 && time.as_bytes()[10] == b'T', "{}", time);
    assert!(fetched_in(&said, &times(before, after)), "{} is not of {}..{}", said, before, after);

    let dry = dry_coder(&bench, &[]);
    assert!(fetched_in(&base_dry(&text_of(&dry.stdout)), &times(before, after)));
}

#[test]
fn test_WB_BUILD_527_where_git_holds_no_time_of_a_fetch_the_line_says_the_time_is_not_known() {
    let bench = on_main_with_no_54();
    assert!(!bench.fetch_head().exists(), "the bench has fetched");

    let run = start_coder(&bench, &[]);
    ok(&run);
    let said = base_said(&text_of(&run.stderr));
    assert!(said.ends_with(", up to date with origin/main, as last fetched, time not known"), "{}", said);

    let dry = dry_coder(&bench, &[]);
    let said = base_dry(&text_of(&dry.stdout));
    assert!(said.ends_with(", as last fetched, time not known"), "{}", said);
}

// ---- WB-BUILD-528: a local change of the checkout stops the start where the base is origin's ----

fn on_main_behind_origin_with_a_local_change() -> Bench {
    let bench = on_main_with_no_54();
    let tip = bench.commits_on("main", BRAKE_OF_ORIGIN, 2);
    bench.origin_at(&tip);
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");
    bench
}

#[test]
fn test_WB_BUILD_528_a_local_change_stops_the_start_where_the_base_is_origin_s_newer_default_branch() {
    let bench = on_main_behind_origin_with_a_local_change();
    let before = bench.written_but_the_lines();

    let run = start_coder(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(err.contains("src/brake.h") && err.contains("--ignore-local"), "{}", err);
    assert!(!bench.started());
    assert_eq!(bench.written_but_the_lines(), before);
}

#[test]
fn test_WB_BUILD_528_ignore_local_passes_it_where_the_base_is_origin_s_newer_default_branch() {
    let bench = on_main_behind_origin_with_a_local_change();
    coder_noting(&bench);

    let run = start_coder(&bench, &["--ignore-local"]);

    ok(&run);
    assert_eq!(bench.left("brake"), BRAKE_OF_ORIGIN);
    assert_eq!(bench.rev("plan-54~1"), bench.rev("origin/main"));
    assert_eq!(read(&bench.repo.path.join("src/brake.h")), "int brake(int);\n");
}

#[test]
fn test_WB_BUILD_528_a_local_change_stops_the_start_where_the_base_is_the_local_default_branch_and_ignore_local_passes_it(
) {
    let bench = on_main_ahead_of_origin();
    put(&bench.repo.path, "src/brake.h", "int brake(int);\n");

    let run = start_coder(&bench, &[]);

    let err = text_of(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}", err);
    assert!(err.contains("src/brake.h") && err.contains("--ignore-local"), "{}", err);
    ok(&start_coder(&bench, &["--ignore-local"]));
}

// ---- WB-BUILD-529 and WB-BUILD-530: the JSON of a dry run ----

fn json_of(run: &Output) -> Vec<Json> {
    json::lines(&text_of(&run.stdout))
}

#[test]
fn test_WB_BUILD_529_the_json_of_a_dry_run_holds_no_field_for_the_base_and_no_line_of_it() {
    let bench = bench();
    bench.origin_ahead(3);

    let run = dry_coder(&bench, &["--format", "json"]);

    assert_eq!(code(&run), Some(0), "{}{}", text_of(&run.stdout), text_of(&run.stderr));
    let out = text_of(&run.stdout);
    assert_eq!(json_of(&run).len(), 1, "{}", out);
    assert!(!out.contains("\"base"), "{}", out);
    assert!(!out.contains("behind") && !out.contains("last fetched"), "{}", out);
    assert!(!out.lines().any(|line| line.starts_with("base: ")), "{}", out);
    // The same keys with the plan's branch up to date.
    let plain = bench_json_keys(&out);
    let other = bench_json_keys(&text_of(&dry_coder(&on_main_with_no_54(), &["--format", "json"]).stdout));
    assert_eq!(plain, other);
}

/// The text of a JSON line with its values taken out: the keys, in order.
fn bench_json_keys(out: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut rest = out;
    while let Some(at) = rest.find('"') {
        let tail = &rest[at + 1..];
        let end = tail.find('"').unwrap();
        if tail[end + 1..].starts_with(':') {
            keys.push(tail[..end].to_string());
        }
        rest = &tail[end + 1..];
    }
    keys
}

#[test]
fn test_WB_BUILD_530_default_branches_that_have_parted_are_listed_under_blocked_with_the_check_branch_and_the_refusal_limit(
) {
    let bench = parted();

    let run = dry_coder(&bench, &["--format", "json"]);

    let out = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", out, text_of(&run.stderr));
    let lines = json_of(&run);
    assert_eq!(lines.len(), 1, "{}", out);
    assert_eq!(lines[0].at("would_start").as_bool(), Some(false), "{}", out);
    let blocked = lines[0].at("blocked").as_array().unwrap();
    let entry = blocked
        .iter()
        .find(|entry| entry.at("check").as_str() == Some("branch"))
        .unwrap_or_else(|| panic!("no check branch: {}", out));
    assert_eq!(entry.at("refusal").as_str(), Some("limit"), "{}", out);
    assert!(entry.at("flag").is_null(), "{}", out);
    assert!(entry.at("gate").is_null(), "{}", out);
    let words = entry.at("words").as_str().unwrap();
    assert!(words.contains("origin/main") && words.contains("git pull"), "{}", out);
    assert!(!out.contains("\"base"), "{}", out);
}

#[test]
fn test_WB_BUILD_517_a_dry_run_says_the_refusal_as_blocked_limit_and_ends_with_1() {
    let bench = parted();
    let before = bench.written();

    let run = dry_coder(&bench, &[]);

    let out = text_of(&run.stdout);
    assert_eq!(code(&run), Some(1), "{}{}", out, text_of(&run.stderr));
    let line = out
        .lines()
        .find(|line| line.starts_with("blocked: limit: "))
        .unwrap_or_else(|| panic!("{}", out));
    assert!(line.contains("origin/main") && line.contains("git pull"), "{}", line);
    assert_eq!(bench.written(), before);
}
