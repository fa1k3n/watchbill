//! `wb plan list`, `show`, `edit` and `remove` (#290): a plan is managed as git manages a remote or a note. A plan is
//! `refs/watchbill/plans/<plan>`, as `wb plan -b <name>` writes it (#365): a test makes it so (`common::plan_named`),
//! as `wb plan -b` needs the organisation's file. Its plan's file is `.watchbill/plans/<plan>.yml`, accepted by `wb accept`
//! as point 13 has it once a planner round read every job of the plan, and its acceptance is void after a job changed
//! or a planner round after it.
//!
//! The subcommands need no organisation's file, and are run as the program, as a person runs them. The patterns of
//! `watchbill.yml` are stand-ins that read files of a folder of the test: never the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const YML: &str = ".watchbill/plans/54.yml";
const ACCEPTED: &str = ".watchbill/plans/54.accepted";

struct Bench {
    repo: Folder,
    log: Folder,
    /// Each plan `added` wrote, by the name its first commit holds, and its hash, which names it since #521.
    plans: std::cell::RefCell<Vec<(String, String)>>,
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{}", body)).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn git_text(folder: &Path, args: &[&str]) -> String {
    let run = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env_clear()
        .envs(env())
        .stderr(Stdio::null())
        .output()
        .expect("git could not be started");
    String::from_utf8_lossy(&run.stdout).to_string()
}

/// The time now, as `wb` writes it in a stamp and an acceptance.
fn now() -> String {
    let run = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .unwrap();
    text(&run.stdout).trim().to_string()
}

/// Waits until the clock has passed into the next second, so that what is written after is later to the second.
fn next_second() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

/// A repository set up by `wb init --yes` and committed on `main`, which is also `origin/main`, at the level
/// `internal`, with `issue_comments` and `issue_comment_bodies` reading `<issue>.comments` and `<issue>.bodies` of
/// the log folder.
fn bench() -> Bench {
    let repo = repository(None);
    let log = folder_named("log");
    let l = log.path.to_str().unwrap().to_string();
    script(
        &log.path.join("comments.sh"),
        &format!("cat {l}/$1.comments 2>/dev/null\nexit 0\n"),
    );
    script(
        &log.path.join("bodies.sh"),
        &format!("cat {l}/$1.bodies 2>/dev/null\nexit 0\n"),
    );
    git(&repo.path, &["config", "user.name", "Ada Lovelace"]);
    git(&repo.path, &["config", "user.email", "ada@example.org"]);
    git(&repo.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&repo.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let mut yml = read(&config(&repo.path));
    for line in [
        format!("issue_comments: '{}/comments.sh {{issue}}'", l),
        format!("issue_comment_bodies: '{}/bodies.sh {{issue}}'", l),
        "confidentiality: internal".to_string(),
    ] {
        yml.push_str(&format!("{}\n", line));
    }
    fs::write(config(&repo.path), yml).unwrap();
    git(&repo.path, &["add", "--", ".watchbill"]);
    git(&repo.path, &["commit", "-q", "-m", "Watchbill"]);
    git(&repo.path, &["branch", "-M", "main"]);
    git(&repo.path, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo.path,
        &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"],
    );
    // Nothing that needs a signature counts without `.watchbill/signers` on the default branch (#323).
    signing(&repo.path);
    Bench {
        repo,
        log,
        plans: std::cell::RefCell::new(Vec::new()),
    }
}

impl Bench {
    /// A job of the text in the plan of the name, as `wb plan -b <name>` writes it (#365, #655): the words are those
    /// of `wb plan add <name> -m <text> [--source <address>]` of 0.12.0, `add`, the name, `-m`, the text, and `--source`
    /// and the address where they are given.
    fn added(&self, args: &[&str]) {
        let (name, plan) = match args {
            [_, name, _, message] => (name, plan_named(&self.repo.path, name, message)),
            [_, name, _, message, _, source] => (name, plan_named_from(&self.repo.path, name, message, source)),
            _ => panic!("not the words of a plan: {:?}", args),
        };
        let mut plans = self.plans.borrow_mut();
        if !plans.iter().any(|(named, _)| named == name) {
            plans.push((name.to_string(), plan));
        }
    }

    /// The hash of the plan `added` wrote under `name`, which names it since #521; `name` itself where it wrote none, as
    /// for an issue.
    fn p(&self, name: &str) -> String {
        self.plans
            .borrow()
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, plan)| plan.clone())
            .unwrap_or_else(|| name.to_string())
    }

    /// `wb` as the program, in the repository.
    fn wb(&self, args: &[&str]) -> Output {
        wb(&self.repo.path, args, "")
    }

    fn git(&self, args: &[&str]) -> String {
        git_text(&self.repo.path, args)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.log.path.join(name)
    }

    /// The comments of issue 54: their first lines for `issue_comments`, and the whole of each for `issue_comment_bodies`.
    fn comments(&self, bodies: &[&str]) {
        let firsts: String = bodies
            .iter()
            .map(|body| format!("{}\n", body.lines().next().unwrap_or("")))
            .collect();
        let whole: String = bodies.iter().map(|body| format!("{}\0", body)).collect();
        // Under the number and under the plan's hash (#521).
        for name in ["54".to_string(), self.p("54")] {
            fs::write(self.at(&format!("{}.comments", name)), &firsts).unwrap();
            fs::write(self.at(&format!("{}.bodies", name)), &whole).unwrap();
        }
        // Since #236 the stamps are commits on the plan's ref, after the plan's, and `wb` reads no `[stamp]` comment. A
        // planner round that read every job comes first where none is given (#365), as `planned` writes it.
        let mut lines: Vec<&str> = bodies.iter().map(|body| body.lines().next().unwrap_or("")).collect();
        let planner = "[stamp] planner round 1";
        let plan = self.p("54");
        let has_plan = !self
            .git(&["cat-file", "-t", &format!("refs/watchbill/plans/{}:jobs", plan)])
            .is_empty();
        if has_plan && !lines.iter().any(|line| line.starts_with("[stamp] planner ")) {
            lines.insert(0, planner);
        }
        stamps_from_lines(&self.repo.path, &plan, &lines, bodies);
    }

    /// The branch `plan-54` from `main`, checked out, and a planner round: its stamp, then the plan's file on the plan's
    /// ref (#404). A planner's round lasts more than a second, and a source of the acceptance's own second voids it: the
    /// round starts in the next second.
    fn planned(&self) {
        next_second();
        git(&self.repo.path, &["checkout", "-q", "-b", "plan-54", "main"]);
        git(&self.repo.path, &["update-ref", "refs/remotes/origin/plan-54", "HEAD"]);
        // A plan's file is accepted only where the last planner round read every job of the plan (#365).
        let plan = self.p("54");
        planner_read(&self.repo.path, &plan);
        file_on_ref(&self.repo.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    }

    /// `wb accept 54`, taken: of the plan `added` wrote under 54 where it wrote one (#521).
    fn accept(&self) {
        let run = self.wb(&["accept", &self.p("54")]);
        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    }

    /// What `wb plan show 54` printed, as it ends with 0.
    fn show(&self, name: &str) -> String {
        let run = self.wb(&["plan", "show", &self.p(name)]);
        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        text(&run.stdout)
    }

    /// The line `state:` of `wb plan show`.
    fn state(&self, name: &str) -> String {
        let shown = self.show(name);
        shown
            .lines()
            .find(|line| line.starts_with("state: "))
            .unwrap_or_else(|| panic!("no state: {}", shown))
            .to_string()
    }

    fn commit_of(&self, name: &str) -> String {
        self.git(&["rev-parse", &format!("refs/watchbill/plans/{}", self.p(name))])
            .trim()
            .to_string()
    }

    fn count(&self) -> usize {
        self.git(&["rev-list", "--count", "HEAD"]).trim().parse().unwrap()
    }

    /// The commits of the plan's ref of 54.
    fn on_ref(&self) -> usize {
        self.git(&["rev-list", "--count", &format!("refs/watchbill/plans/{}", self.p("54"))])
            .trim()
            .parse()
            .unwrap()
    }

    /// The text of the newest acceptance of 54 (#404): the `sha256:`, `by:` and `time:` lines of its signed tag, as
    /// `.accepted` held them; none where no tag is there.
    fn acceptance(&self) -> Option<String> {
        let tags = self.git(&[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname)",
            &format!("refs/tags/watchbill/accept/{}/", self.p("54")),
        ]);
        let tag = tags.lines().next()?.to_string();
        let raw = self.git(&["cat-file", "tag", &tag]);
        let line = |key: &str| {
            raw.lines()
                .find(|line| line.starts_with(&format!("{}: ", key)))
                .map(str::to_string)
        };
        Some(format!("{}\n{}\n{}\n", line("sha256")?, line("by")?, line("time")?))
    }

    /// A commit of work on `plan-54`, which the default branch does not hold.
    fn worked(&self) {
        put(&self.repo.path, "src/brake.rs", "fn brake() {}\n");
        git(&self.repo.path, &["add", "--", "src/brake.rs"]);
        git(&self.repo.path, &["commit", "-q", "-m", "Work"]);
        git(&self.repo.path, &["update-ref", "refs/remotes/origin/plan-54", "HEAD"]);
    }
}

/// What the copy of an edit that was not committed holds, read from where `wb plan edit` said it is kept, and taken away.
fn kept_edit(err: &str) -> String {
    let path = err
        .split("The edit is kept in ")
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .and_then(|line| line.strip_suffix('.'))
        .unwrap_or_else(|| panic!("no edit kept: {}", err));
    let held = read(Path::new(path));
    fs::remove_dir_all(Path::new(path).parent().unwrap()).unwrap();
    held
}

/// `wb` as the program, with the editor's variables of the test only: `VISUAL` and `EDITOR` of the person who runs the
/// tests are taken out, and `GIT_*` with them (`env`); git reads no global file of theirs, so no `core.editor` of it.
fn wb_editing(folder: &Path, args: &[&str], vars: &[(&str, &str)]) -> Output {
    let base: Vec<(String, String)> = env()
        .into_iter()
        .filter(|(name, _)| name != "VISUAL" && name != "EDITOR")
        .collect();
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(base)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .envs(vars.iter().map(|(name, value)| (name.to_string(), value.to_string())))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("wb could not be started")
}

/// An editor that writes its name in the log folder and changes the interface of the file it is given.
fn editor(bench: &Bench, name: &str) -> String {
    let path = bench.at(&format!("{}.sh", name));
    script(
        &path,
        &format!(
            "echo {name} >> {}/editors\nsed -i 's/^  none$/  fn brake()/' \"$1\"\n",
            bench.log.path.display()
        ),
    );
    path.display().to_string()
}

// ---- WB-JOB-27: wb plan list prints one plan to a line and nothing else ----

#[test]
fn test_WB_JOB_27_list_prints_one_plan_to_a_line_and_nothing_else() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.added(&["add", "fixes", "-m", "The lights blink."]);
    // A second job of a plan: still one line, of the same plan.
    bench.added(&["add", "54", "-m", "On a slope too."]);
    assert_eq!(bench.p("54"), plan);
    bench.added(&["add", "horn", "-m", "The horn sounds."]);
    // Since #757 a plan is listed by the name its first commit holds, where no other plan's holds it (WB-JOB-294).
    let mut listed: Vec<String> = ["54", "fixes", "horn"]
        .iter()
        .map(|name| format!("{}\n", name))
        .collect();
    listed.sort();

    let run = bench.wb(&["plan", "list"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), listed.concat());
    assert_eq!(text(&run.stderr), "");
}

#[test]
fn test_WB_JOB_27_list_of_no_plan_prints_nothing_and_ends_with_0() {
    let bench = bench();

    let run = bench.wb(&["plan", "list"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), "");
}

// ---- WB-JOB-28: a ref that is not a job, and a plan removed, are not listed ----

#[test]
fn test_WB_JOB_28_list_passes_over_a_ref_that_is_not_a_job_and_says_it_once_and_leaves_out_a_plan_removed() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    bench.added(&["add", "57", "-m", "The doors close."]);
    let run = bench.wb(&["plan", "remove", &bench.p("57")]);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let head = bench.git(&["rev-parse", "HEAD"]);
    git(
        &bench.repo.path,
        &["update-ref", "refs/watchbill/plans/junk", head.trim()],
    );

    let run = bench.wb(&["plan", "list"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    // Listed by its name since #757 (WB-JOB-294).
    assert_eq!(text(&run.stdout), "54\n");
    let said = text(&run.stderr);
    assert_eq!(said.matches("refs/watchbill/plans/junk").count(), 1, "{}", said);
}

// ---- WB-JOB-29: wb plan show names the plan's names and each source with its hash and where it came from ----

#[test]
fn test_WB_JOB_29_show_lists_each_job_with_its_hash_source_level_who_added_it_and_when() {
    let bench = bench();
    bench.added(&[
        "add",
        "54",
        "-m",
        "The brakes hold.",
        "--source",
        "https://example.invalid/issues/54",
    ]);
    let plan = bench.p("54");
    bench.added(&["add", "54", "-m", "On a slope too."]);
    let hashes: Vec<String> = bench
        .git(&["ls-tree", "--name-only", &format!("refs/watchbill/plans/{}:jobs", plan)])
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(hashes.len(), 2);

    let shown = bench.show("54");

    assert!(
        shown.starts_with(&format!("plan {}\njob 1: ", &plan[..12])),
        "{}",
        shown
    );
    let jobs: Vec<&str> = shown.lines().filter(|line| line.starts_with("job ")).collect();
    assert_eq!(jobs.len(), 2, "{}", shown);
    assert!(
        jobs[0].starts_with("job 1: ") && jobs[0].contains("from https://example.invalid/issues/54"),
        "{}",
        shown
    );
    assert!(
        jobs[1].starts_with("job 2: ") && jobs[1].contains("from none"),
        "{}",
        shown
    );
    // A job has no name since #655: its hash is followed by where it came from.
    for hash in &hashes {
        assert!(
            jobs.iter().any(|line| line.contains(&format!(": {}  from ", hash))),
            "{}: {}",
            hash,
            shown
        );
    }
    assert!(
        jobs.iter().all(|line| !line.contains("  name ")
            && line.contains("kept")
            && line.contains("level internal")
            && line.contains("by Ada Lovelace <ada@example.org>")),
        "{}",
        shown
    );
}

// ---- WB-JOB-30: wb plan show says the plan's file and its state ----

#[test]
fn test_WB_JOB_30_show_before_the_planner_after_it_and_after_the_acceptance() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");

    assert_eq!(bench.state("54"), "state: no file");

    bench.planned();
    let shown = bench.show("54");
    assert!(
        shown.contains(&format!(
            "\nplan's file: .watchbill/plans/{0}.yml, read from refs/watchbill/plans/{0}\nstate: written\n\n",
            plan
        )),
        "{}",
        shown
    );
    assert!(
        shown.ends_with(&format!("\n\n{}", BARE_ISSUE.replace("{issue}", &plan))),
        "{}",
        shown
    );

    bench.accept();
    let state = bench.state("54");
    assert!(
        state.starts_with("state: accepted by Ada Lovelace <ada@example.org> at 20"),
        "{}",
        state
    );
}

#[test]
fn test_WB_JOB_30_show_reads_the_issue_s_file_where_wb_status_does_on_the_issue_s_branch_and_says_which_it_read() {
    let bench = bench();
    bench.comments(&[]);
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.accept();
    // The branch holds work, and is listed (#404: the plan's file is no commit of it).
    bench.worked();
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    assert!(!bench.repo.path.join(YML).exists());
    assert!(!bench.repo.path.join(format!(".watchbill/plans/{}.yml", plan)).exists());

    let shown = bench.show("54");

    assert!(
        shown.contains(&format!(
            "\nplan's file: .watchbill/plans/{0}.yml, read from refs/watchbill/plans/{0}\n",
            plan
        )),
        "{}",
        shown
    );
    assert!(bench.state("54").starts_with("state: accepted by "), "{}", shown);
    assert!(
        text(&bench.wb(&["status"]).stdout).starts_with(&format!("Plans in the flow:\n\t54  {}  plan-54", &plan[..12]))
    );
}

#[test]
fn test_WB_JOB_30_show_with_no_branch_of_the_plan_reads_the_plan_s_ref_and_not_the_working_tree() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    planner_read(&bench.repo.path, &plan);
    file_on_ref(&bench.repo.path, &plan, &BARE_ISSUE.replace("{issue}", &plan));
    // The plan's file in the working tree, where a file of the plan would be (#521: named by its hash).
    put(
        &bench.repo.path,
        &format!(".watchbill/plans/{}.yml", plan),
        &format!("{}# the working tree\n", BARE_ISSUE.replace("{issue}", &plan)),
    );

    let shown = bench.show("54");

    assert!(
        shown.contains(&format!(
            "\nplan's file: .watchbill/plans/{0}.yml, read from refs/watchbill/plans/{0}\nstate: written\n",
            plan
        )),
        "{}",
        shown
    );
    assert!(
        shown.ends_with(&format!("\n\n{}", BARE_ISSUE.replace("{issue}", &plan))),
        "{}",
        shown
    );
}

// ---- WB-JOB-31: a name that is no plan ----

#[test]
fn test_WB_JOB_31_show_edit_and_remove_of_a_name_that_is_no_plan_end_with_1_naming_list() {
    let bench = bench();
    bench.planned();

    for args in [
        &["plan", "show", "54"][..],
        &["plan", "edit", "54"][..],
        &["plan", "remove", "54"][..],
    ] {
        let run = bench.wb(args);

        assert_eq!(code(&run), Some(1), "{:?}: {}", args, text(&run.stderr));
        assert!(
            text(&run.stderr).contains("wb plan list"),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
    }
    assert!(!bench.repo.path.join(ACCEPTED).exists());
}

// ---- WB-JOB-32: wb plan edit opens the file in git's editor and commits the edit alone ----

#[test]
fn test_WB_JOB_32_edit_opens_the_editor_git_would_use_and_commits_the_edit_alone() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let (a, b, c) = (editor(&bench, "a"), editor(&bench, "b"), editor(&bench, "c"));
    let (before, on_ref) = (bench.count(), bench.on_ref());

    // VISUAL before EDITOR, as git has it: on a terminal that is not `dumb`, as git reads VISUAL only there.
    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", &plan],
        &[("TERM", "xterm"), ("EDITOR", &a), ("VISUAL", &b)],
    );

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_eq!(read(&bench.at("editors")), "b\n");
    // The edit is one commit on the plan's ref (#404), and none on the branch.
    assert_eq!(bench.count(), before);
    assert_eq!(bench.on_ref(), on_ref + 1);
    assert!(bench
        .git(&["log", "-1", "--format=%B", &format!("refs/watchbill/plans/{}", plan)])
        .starts_with(&format!("[edit] {}\n", plan)));
    assert_eq!(
        bench.git(&[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "-r",
            &format!("refs/watchbill/plans/{}", plan)
        ]),
        "file.yml\n"
    );
    assert!(bench
        .git(&["show", &format!("refs/watchbill/plans/{}:file.yml", plan)])
        .contains("  fn brake()\n"));

    // GIT_EDITOR before them both.
    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", &plan],
        &[("TERM", "xterm"), ("EDITOR", &a), ("VISUAL", &b), ("GIT_EDITOR", &c)],
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(read(&bench.at("editors")), "b\nc\n");
}

#[test]
fn test_WB_JOB_32_edit_leaves_what_is_staged_out_of_its_commit() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    put(&bench.repo.path, "staged.txt", "staged\n");
    git(&bench.repo.path, &["add", "--", "staged.txt"]);
    let a = editor(&bench, "a");

    let run = wb_editing(&bench.repo.path, &["plan", "edit", &plan], &[("EDITOR", &a)]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(
        bench.git(&[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "-r",
            &format!("refs/watchbill/plans/{}", plan)
        ]),
        "file.yml\n"
    );
    assert_eq!(bench.git(&["diff", "--cached", "--name-only"]), "staged.txt\n");
}

// ---- WB-JOB-33: an edit that changes nothing commits nothing ----

#[test]
fn test_WB_JOB_33_an_edit_that_changes_nothing_commits_nothing_and_ends_with_0() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let (before, on_ref) = (bench.count(), bench.on_ref());

    let run = wb_editing(&bench.repo.path, &["plan", "edit", &plan], &[("EDITOR", "true")]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(bench.count(), before);
    assert_eq!(bench.on_ref(), on_ref);
    assert!(text(&run.stdout).contains("nothing changed"), "{}", text(&run.stdout));
}

// ---- WB-JOB-34: an edit that fails after the editor commits nothing ----

#[test]
fn test_WB_JOB_34_an_editor_that_fails_or_a_file_that_no_longer_holds_its_form_commits_nothing_and_ends_with_1() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let before = (bench.count(), bench.on_ref());
    let failing = bench.at("failing.sh");
    script(&failing, "echo '# touched' >> \"$1\"\nexit 3\n");
    let breaking = bench.at("breaking.sh");
    script(&breaking, "echo 'nonsense: [' >> \"$1\"\n");

    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", &plan],
        &[("EDITOR", failing.to_str().unwrap())],
    );
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!((bench.count(), bench.on_ref()), before);
    // The edit is kept, and where is said (#404: it is a copy, not the working tree).
    assert!(kept_edit(&text(&run.stderr)).ends_with("# touched\n"));

    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", &plan],
        &[("EDITOR", breaking.to_str().unwrap())],
    );
    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert_eq!((bench.count(), bench.on_ref()), before);
    // The edit is kept.
    assert!(kept_edit(&text(&run.stderr)).ends_with("nonsense: [\n"));
}

#[test]
fn test_WB_JOB_34_an_edit_whose_issue_no_longer_names_the_plan_commits_nothing_and_ends_with_1() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let before = (bench.count(), bench.on_ref());
    let renaming = bench.at("renaming.sh");
    script(
        &renaming,
        &format!("sed -i \"s/^issue: '{}'$/issue: '55'/\" \"$1\"\n", plan),
    );

    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", &plan],
        &[("EDITOR", renaming.to_str().unwrap())],
    );

    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(
        text(&run.stderr).contains(&format!("not {}", plan)),
        "{}",
        text(&run.stderr)
    );
    assert_eq!((bench.count(), bench.on_ref()), before);
    assert!(kept_edit(&text(&run.stderr)).starts_with("issue: '55'\n"));
}

// ---- WB-JOB-301: wb plan edit edits the file of the plan's ref whatever branch is checked out, or none ----

/// A bench with the plan 54, its file on its ref and its branch `plan-54`, and the plan's hash. `main` is checked out,
/// and holds `src/lamp.rs`.
fn planned_on_main() -> (Bench, String) {
    let bench = bench();
    put(&bench.repo.path, "src/lamp.rs", "fn lamp() {}\n");
    git(&bench.repo.path, &["add", "--", "src/lamp.rs"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "A lamp"]);
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    (bench, plan)
}

/// A bench with a plan begun before #404: its file is committed on `branch`, a branch of the plan, with the interface
/// `fn old()`, and the plan's ref holds none. `main` is checked out, and has at the same path a file that is not the
/// plan's, with the interface `fn decoy()`. The plan's hash too.
fn legacy_on_main(branch: &str) -> (Bench, String) {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    planner_read(&bench.repo.path, &plan);
    git(&bench.repo.path, &["checkout", "-q", "-b", branch, "main"]);
    commit_file_of(&bench, &plan, "fn old()");
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    commit_file_of(&bench, &plan, "fn decoy()");
    (bench, plan)
}

/// The plan's file of `plan` with the interface given.
fn file_text(plan: &str, interface: &str) -> String {
    BARE_ISSUE
        .replace("{issue}", plan)
        .replace("\n  none\n", &format!("\n  {}\n", interface))
}

/// Commits the plan's file of `plan`, with the interface given, on the branch checked out.
fn commit_file_of(bench: &Bench, plan: &str, interface: &str) {
    let path = format!(".watchbill/plans/{}.yml", plan);
    put(&bench.repo.path, &path, &file_text(plan, interface));
    git(&bench.repo.path, &["add", "-f", "--", &path]);
    git(&bench.repo.path, &["commit", "-q", "-m", "A plan's file"]);
}

/// The text of the file on the ref of `plan`, or nothing where the ref holds none.
fn file_of(bench: &Bench, plan: &str) -> String {
    bench.git(&["show", &format!("refs/watchbill/plans/{}:file.yml", plan)])
}

/// An editor that keeps what it is given as `opened` of the log folder, then adds the line `# edited`.
fn keeping_editor(bench: &Bench) -> String {
    let path = bench.at("keeping.sh");
    script(
        &path,
        &format!(
            "cat \"$1\" > {}/opened\necho '# edited' >> \"$1\"\n",
            bench.log.path.display()
        ),
    );
    path.display().to_string()
}

/// What `wb plan edit` leaves as it was: `HEAD`, by its branch and its commit; its reflog, so that a switch of the
/// branch and back is seen; the tip of every branch; the index; what differs from it; and each untracked file.
fn checkout_of(bench: &Bench) -> Vec<String> {
    [
        &["symbolic-ref", "-q", "HEAD"][..],
        &["rev-parse", "HEAD"],
        &["reflog", "show", "--format=%H %gs", "HEAD"],
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/heads/",
            "refs/remotes/",
        ],
        &["ls-files", "--stage"],
        &["diff"],
        &["status", "--porcelain", "--untracked-files=all"],
    ]
    .iter()
    .map(|args| bench.git(args))
    .collect()
}

/// `wb plan edit` with the editor of `keeping_editor` ends with 0: it opened `opened`, the plan's ref has one commit more,
/// `[edit] <plan>` with the edit in `file.yml`, and the checkout is as it was. What it printed.
fn edits_the_ref(bench: &Bench, plan: &str, opened: &str, place: &str) -> Output {
    let (checkout, tip) = (checkout_of(bench), bench.commit_of("54"));

    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", plan],
        &[("EDITOR", &keeping_editor(bench))],
    );

    assert_eq!(
        code(&run),
        Some(0),
        "{}: {}{}",
        place,
        text(&run.stdout),
        text(&run.stderr)
    );
    assert_eq!(read(&bench.at("opened")), opened, "{}", place);
    let full = format!("refs/watchbill/plans/{}", plan);
    assert_eq!(
        bench.git(&["rev-parse", &format!("{}^", full)]).trim(),
        tip,
        "{}: not one commit on the ref",
        place
    );
    assert!(
        bench
            .git(&["log", "-1", "--format=%B", &full])
            .starts_with(&format!("[edit] {}\n", plan)),
        "{}",
        place
    );
    assert_eq!(file_of(bench, plan), format!("{}# edited\n", opened), "{}", place);
    assert_eq!(checkout_of(bench), checkout, "{}", place);
    run
}

#[test]
fn test_WB_JOB_301_edit_off_the_plan_s_branch_opens_the_file_and_commits_the_edit_on_the_ref() {
    // Was test_WB_JOB_34_edit_off_the_issue_s_branch_or_of_a_file_not_as_head_has_it_is_refused_before_the_editor: the
    // checkout on no branch and on another, refused until #797, are now edited as on the plan's branch.
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let (a, on_ref) = (editor(&bench, "a"), bench.on_ref());

    git(&bench.repo.path, &["checkout", "-q", "--detach"]);
    let run = wb_editing(&bench.repo.path, &["plan", "edit", &plan], &[("EDITOR", &a)]);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(read(&bench.at("editors")), "a\n");
    assert_eq!(bench.on_ref(), on_ref + 1);
    assert!(file_of(&bench, &plan).contains("  fn brake()\n"));

    git(&bench.repo.path, &["checkout", "-q", "main"]);
    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", &plan],
        &[("EDITOR", &keeping_editor(&bench))],
    );
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(read(&bench.at("opened")).contains("  fn brake()\n"));
    assert_eq!(bench.on_ref(), on_ref + 2);
    assert!(file_of(&bench, &plan).ends_with("# edited\n"));
}

#[test]
fn test_WB_JOB_301_edit_on_main_on_another_branch_or_on_none_writes_the_ref_and_leaves_the_checkout_as_it_was() {
    let (bench, plan) = planned_on_main();
    // What a person has under way: a file staged, a change not staged, and a file git does not track.
    git(&bench.repo.path, &["branch", "lamps", "main"]);
    put(&bench.repo.path, "staged.txt", "staged\n");
    git(&bench.repo.path, &["add", "--", "staged.txt"]);
    put(&bench.repo.path, "src/lamp.rs", "fn lamp() { on() }\n");
    put(&bench.repo.path, "untracked.txt", "untracked\n");

    for (place, switch) in [
        ("on main", &["checkout", "-q", "main"][..]),
        ("on another branch", &["checkout", "-q", "lamps"]),
        ("on no branch", &["checkout", "-q", "--detach", "main"]),
    ] {
        git(&bench.repo.path, switch);
        let opened = file_of(&bench, &plan);

        edits_the_ref(&bench, &plan, &opened, place);

        assert_eq!(read(&bench.repo.path.join("staged.txt")), "staged\n", "{}", place);
        assert_eq!(
            read(&bench.repo.path.join("src/lamp.rs")),
            "fn lamp() { on() }\n",
            "{}",
            place
        );
        assert_eq!(read(&bench.repo.path.join("untracked.txt")), "untracked\n", "{}", place);
    }
}

#[test]
fn test_WB_JOB_301_edit_of_a_plan_that_has_no_branch_writes_the_ref_and_makes_no_branch() {
    let (bench, plan) = planned_on_main();
    git(&bench.repo.path, &["branch", "-q", "-D", "plan-54"]);
    git(&bench.repo.path, &["update-ref", "-d", "refs/remotes/origin/plan-54"]);
    let opened = file_of(&bench, &plan);

    edits_the_ref(&bench, &plan, &opened, "with no branch of the plan");

    assert_eq!(bench.git(&["branch", "--all", "--list", "*plan-54*"]), "");
}

#[test]
fn test_WB_JOB_301_a_file_on_the_plan_s_branch_alone_is_read_from_that_branch_never_from_the_one_checked_out() {
    // A branch of the plan by the pattern `branch`: `plan-54`, or `plan-54-` and words after it.
    for (branch, detached) in [("plan-54", false), ("plan-54-brakes", false), ("plan-54", true)] {
        let (bench, plan) = legacy_on_main(branch);
        if detached {
            git(&bench.repo.path, &["checkout", "-q", "--detach"]);
        }
        let place = format!("the file on {}, HEAD detached: {}", branch, detached);

        let run = edits_the_ref(&bench, &plan, &file_text(&plan, "fn old()"), &place);

        // The branch it was read from is the one that is named.
        assert!(
            text(&run.stderr).contains(&format!(
                ".watchbill/plans/{}.yml on {} is no longer read",
                plan, branch
            )),
            "{}: {}",
            place,
            text(&run.stderr)
        );
    }
}

#[test]
fn test_WB_JOB_301_a_file_at_the_plan_s_path_on_a_branch_that_is_not_the_plan_s_is_not_the_plan_s_file() {
    // The plan's branch holds no file, or is not there: `main`, checked out, holds one at its path.
    for there in [true, false] {
        let bench = bench();
        bench.added(&["add", "54", "-m", "The brakes hold."]);
        let plan = bench.p("54");
        planner_read(&bench.repo.path, &plan);
        if there {
            git(&bench.repo.path, &["branch", "plan-54", "main"]);
        }
        commit_file_of(&bench, &plan, "fn decoy()");
        let (checkout, tip) = (checkout_of(&bench), bench.commit_of("54"));

        let run = wb_editing(
            &bench.repo.path,
            &["plan", "edit", &plan],
            &[("EDITOR", &keeping_editor(&bench))],
        );

        assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
        assert!(
            text(&run.stderr).contains(&format!(
                " is not on refs/watchbill/plans/{}: the planner writes it",
                plan
            )),
            "{}",
            text(&run.stderr)
        );
        assert!(!bench.at("opened").exists());
        assert_eq!((checkout_of(&bench), bench.commit_of("54")), (checkout, tip));
    }
}

/// `wb plan edit` ends with 1 for `why`, names no branch to switch to, opens nothing, and leaves the plan's ref and the
/// checkout as they were.
fn opens_nothing(bench: &Bench, plan: &str, why: &str) {
    let (checkout, tip) = (checkout_of(bench), bench.commit_of("54"));

    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", plan],
        &[("EDITOR", &keeping_editor(bench))],
    );

    let err = text(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), err);
    assert!(err.contains(why), "not refused for {:?}: {}", why, err);
    assert!(!err.contains("witch to"), "{}", err);
    assert!(!bench.at("opened").exists());
    assert_eq!((checkout_of(bench), bench.commit_of("54")), (checkout, tip));
}

#[test]
fn test_WB_JOB_301_a_file_on_two_local_branches_of_the_plan_is_not_chosen_and_both_are_named() {
    let (bench, plan) = legacy_on_main("plan-54");
    git(&bench.repo.path, &["branch", "plan-54-brakes", "plan-54"]);

    // Not where one of the two is checked out either: the checkout plays no part.
    for branch in ["main", "plan-54-brakes"] {
        git(&bench.repo.path, &["checkout", "-q", branch]);
        opens_nothing(
            &bench,
            &plan,
            "more than one local branch of the plan holds it: plan-54, plan-54-brakes.",
        );
    }

    // A second branch of the plan that holds no file is not in the way.
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    git(&bench.repo.path, &["branch", "-f", "plan-54-brakes", "main~1"]);
    let run = edits_the_ref(&bench, &plan, &file_text(&plan, "fn old()"), "one of two holds it");
    assert!(
        text(&run.stdout).contains(" from the branch plan-54 in "),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_JOB_301_a_file_on_the_plan_s_branch_at_origin_alone_is_not_read() {
    let (bench, plan) = legacy_on_main("plan-54");
    git(
        &bench.repo.path,
        &["update-ref", "refs/remotes/origin/plan-54", "refs/heads/plan-54"],
    );
    git(&bench.repo.path, &["branch", "-q", "-D", "plan-54"]);

    opens_nothing(
        &bench,
        &plan,
        &format!(" is not on refs/watchbill/plans/{}: the planner writes it", plan),
    );
}

/// Rewrites the line `branch:` of `watchbill.yml` as `line`, or takes it out where that is empty, and commits it.
fn branch_pattern(bench: &Bench, line: &str) {
    let yml = read(&config(&bench.repo.path));
    let other: String = yml
        .lines()
        .filter(|line| !line.starts_with("branch:"))
        .map(|line| format!("{}\n", line))
        .collect();
    assert_ne!(other, yml);
    fs::write(config(&bench.repo.path), format!("{}{}", other, line)).unwrap();
    git(&bench.repo.path, &["add", "--", ".watchbill/watchbill.yml"]);
    git(&bench.repo.path, &["commit", "-q", "-m", "The pattern branch"]);
}

#[test]
fn test_WB_JOB_301_a_branch_of_another_plan_whose_name_starts_the_same_is_not_the_plan_s() {
    // `plan-54-line` and `plan-54-line-lamps` start with `plan-54-`, and are of the plan 54-line.
    for other in ["plan-54-line", "plan-54-line-lamps"] {
        let (bench, plan) = legacy_on_main("plan-54");
        bench.added(&["add", "54-line", "-m", "The line holds."]);
        git(&bench.repo.path, &["branch", other, "plan-54"]);
        git(&bench.repo.path, &["branch", "old", "plan-54"]);

        // The file is on the other plan's branch alone: it is not read there.
        git(&bench.repo.path, &["branch", "-q", "-D", "plan-54"]);
        opens_nothing(
            &bench,
            &plan,
            &format!(" is not on refs/watchbill/plans/{}: the planner writes it", plan),
        );

        // It is on both: the plan's own is read.
        git(&bench.repo.path, &["branch", "plan-54", "old"]);
        edits_the_ref(&bench, &plan, &file_text(&plan, "fn old()"), other);
    }
}

#[test]
fn test_WB_JOB_301_a_file_over_1_mib_on_a_branch_of_the_plan_is_named_and_no_other_is_read_for_it() {
    let (bench, plan) = legacy_on_main("plan-54");
    git(&bench.repo.path, &["branch", "plan-54-brakes", "plan-54"]);
    git(&bench.repo.path, &["checkout", "-q", "plan-54"]);
    commit_file_of(&bench, &plan, &"x".repeat(1024 * 1024));
    git(&bench.repo.path, &["checkout", "-q", "main"]);

    // With an older one on another branch of the plan, and alone.
    let why = "on the branch plan-54 is larger than 1 MiB, and a plan's file is not";
    opens_nothing(&bench, &plan, why);
    git(&bench.repo.path, &["branch", "-q", "-D", "plan-54-brakes"]);
    opens_nothing(&bench, &plan, why);
}

#[test]
fn test_WB_JOB_301_a_file_git_cannot_read_on_a_branch_of_the_plan_is_named_and_no_other_is_read_for_it() {
    let (bench, plan) = legacy_on_main("plan-54");
    git(&bench.repo.path, &["branch", "plan-54-brakes", "plan-54"]);
    git(&bench.repo.path, &["checkout", "-q", "plan-54"]);
    commit_file_of(&bench, &plan, "fn newer()");
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    let blob = bench.git(&["rev-parse", &format!("plan-54:.watchbill/plans/{}.yml", plan)]);
    let (folder, rest) = blob.trim().split_at(2);
    fs::remove_file(bench.repo.path.join(".git/objects").join(folder).join(rest)).unwrap();

    opens_nothing(&bench, &plan, "on the branch plan-54 cannot be read with git");
}

#[test]
fn test_WB_JOB_301_with_no_pattern_branch_a_file_on_a_branch_alone_is_read_by_the_pattern_wb_init_writes() {
    let (bench, plan) = legacy_on_main("plan-54");
    branch_pattern(&bench, "");

    edits_the_ref(&bench, &plan, &file_text(&plan, "fn old()"), "with no pattern `branch`");
}

#[test]
fn test_WB_JOB_301_a_pattern_branch_without_the_plan_s_word_is_said_where_the_ref_holds_no_file() {
    let (bench, plan) = legacy_on_main("plan-54");
    branch_pattern(&bench, "branch: work\n");

    opens_nothing(
        &bench,
        &plan,
        "the pattern `branch` of watchbill.yml has no {plan}, so the branch of the plan is not known",
    );
}

#[test]
fn test_WB_JOB_301_edit_of_a_file_on_the_ref_needs_no_pattern_branch() {
    let (bench, plan) = planned_on_main();
    branch_pattern(&bench, "");
    let opened = file_of(&bench, &plan);

    edits_the_ref(&bench, &plan, &opened, "with no pattern `branch`");
}

// ---- WB-JOB-302: off the plan's branch too, an edit that does not hold commits nothing and is kept ----

/// `wb plan edit` on `main` with an editor of the body given ends with 1, says `why`, and leaves the plan's ref, the
/// branches and the checkout as they were. What the copy it kept and named holds.
fn refused_on_main(body: &str, why: &str) -> String {
    let (bench, plan) = planned_on_main();
    let path = bench.at("refused.sh");
    script(&path, &body.replace("{plan}", &plan));
    let (checkout, tip) = (checkout_of(&bench), bench.commit_of("54"));

    let run = wb_editing(
        &bench.repo.path,
        &["plan", "edit", &plan],
        &[("EDITOR", path.to_str().unwrap())],
    );

    let err = text(&run.stderr);
    assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), err);
    let why = why.replace("{plan}", &plan);
    assert!(err.contains(&why), "not refused for {:?}: {}", why, err);
    assert_eq!((checkout_of(&bench), bench.commit_of("54")), (checkout, tip));
    kept_edit(&err)
}

#[test]
fn test_WB_JOB_302_on_main_an_editor_that_ends_with_other_than_0_commits_nothing_and_the_copy_is_kept_and_named() {
    let kept = refused_on_main("echo '# touched' >> \"$1\"\nexit 3\n", "the editor ended with 3");

    assert!(kept.ends_with("# touched\n"), "{}", kept);
}

#[test]
fn test_WB_JOB_302_on_main_a_file_that_no_longer_holds_its_form_commits_nothing_and_the_copy_is_kept_and_named() {
    let kept = refused_on_main(
        "echo 'nonsense: [' >> \"$1\"\n",
        ".watchbill/plans/{plan}.yml no longer holds its form: ",
    );

    assert!(kept.ends_with("nonsense: [\n"), "{}", kept);
}

#[test]
fn test_WB_JOB_302_on_main_an_issue_that_is_not_the_plan_s_name_commits_nothing_and_the_copy_is_kept_and_named() {
    let kept = refused_on_main(
        "sed -i \"s/^issue: .*/issue: '55'/\" \"$1\"\n",
        ", not {plan}. Nothing committed.",
    );

    assert!(kept.starts_with("issue: '55'\n"), "{}", kept);
}

#[test]
fn test_WB_JOB_302_on_main_an_acceptance_holds_no_longer_is_said_only_where_one_was_there() {
    for accepted in [false, true] {
        let (bench, plan) = planned_on_main();
        if accepted {
            bench.accept();
        }

        let run = wb_editing(
            &bench.repo.path,
            &["plan", "edit", &plan],
            &[("EDITOR", &keeping_editor(&bench))],
        );

        assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
        let out = text(&run.stdout);
        assert!(out.contains("committed the edit of "), "{}", out);
        assert_eq!(
            out.contains("An acceptance of the file before holds no longer."),
            accepted,
            "{}",
            out
        );
        assert_eq!(out.contains("acceptance"), accepted, "{}", out);
    }
}

// ---- WB-JOB-35: an edit voids the acceptance ----

#[test]
fn test_WB_JOB_35_an_edit_after_the_acceptance_voids_it() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.accept();
    let a = editor(&bench, "a");

    let run = wb_editing(&bench.repo.path, &["plan", "edit", &plan], &[("EDITOR", &a)]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(bench.state("54"), "state: not accepted (edited after the acceptance)");
    assert!(
        text(&run.stdout).contains("An acceptance of the file before holds no longer."),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_JOB_35_an_edit_of_a_file_not_accepted_says_nothing_of_an_acceptance() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let a = editor(&bench, "a");

    let run = wb_editing(&bench.repo.path, &["plan", "edit", &plan], &[("EDITOR", &a)]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(!text(&run.stdout).contains("acceptance"), "{}", text(&run.stdout));
}

// ---- WB-TASK-76 (WB-JOB-36 until #365): wb accept is the acceptance of the plan's file ----

#[test]
fn test_WB_TASK_76_accept_of_a_plan_s_file_writes_and_commits_the_acceptance() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let (before, tip) = (bench.count(), bench.commit_of("54"));

    let run = bench.wb(&["accept", "-v", &plan]);

    // The acceptance is the signed tag on the ref's commit (#404): no file, and no commit.
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let body = bench.acceptance().unwrap();
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(lines.len(), 3, "{}", body);
    let file = bench.git(&["show", &format!("refs/watchbill/plans/{}:file.yml", plan)]);
    assert_eq!(
        lines[0],
        format!("sha256: {}", watchbill::manifest::hash_bytes(file.as_bytes()))
    );
    assert_eq!(lines[1], "by: Ada Lovelace <ada@example.org>");
    assert!(lines[2].starts_with("time: 20") && lines[2].ends_with('Z'), "{}", body);
    assert_eq!(bench.count(), before);
    assert_eq!(bench.commit_of("54"), tip);
    assert!(!bench.repo.path.join(ACCEPTED).exists());
    let out = text(&run.stdout);
    assert!(!out.contains("wb plan accept"), "{}", out);
    assert!(
        out.contains(&format!(
            "wb accept: will make the signed tag refs/tags/watchbill/accept/{}/",
            plan
        )),
        "{}",
        out
    );
}

#[test]
fn test_WB_TASK_76_accept_no_commit_of_a_plan_s_file_writes_it_and_commits_nothing() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let before = bench.count();

    let run = bench.wb(&["accept", &plan, "--no-commit"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(bench.acceptance().is_some());
    assert!(!bench.repo.path.join(ACCEPTED).exists());
    assert_eq!(bench.count(), before);
}

#[test]
fn test_WB_TASK_76_accept_refuses_a_plan_s_file_with_a_question_under_its_own_name() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    let asked = BARE_ISSUE
        .replace("{issue}", &plan)
        .replace("questions: []", &format!("questions:\n  - '{}.q1: Which brake?'", plan));
    file_on_ref(&bench.repo.path, &plan, &asked);

    let run = bench.wb(&["accept", &plan]);

    assert_eq!(code(&run), Some(1));
    assert!(text(&run.stderr).starts_with("wb accept: "), "{}", text(&run.stderr));
    assert!(bench.acceptance().is_none());
}

// ---- WB-JOB-37: a plan whose name is not a plan's name has no plan's file ----

#[test]
fn test_WB_JOB_37_a_plan_is_named_as_its_file_is_and_a_name_with_a_slash_is_refused_with_1() {
    let bench = bench();
    let before = bench.git(&["for-each-ref"]);

    // The name is the plan's file's (#365): letters, digits, '.', '_' and '-'. It is refused before any job is taken in.
    let run = bench.wb(&["plan", "-b", "github/55", "-m", "The brakes hold."]);

    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("letters, digits"), "{}", text(&run.stderr));
    assert_eq!(bench.git(&["for-each-ref"]), before);
    for args in [&["accept", "github/55"][..], &["plan", "edit", "github/55"][..]] {
        let run = wb_editing(&bench.repo.path, args, &[("EDITOR", "true")]);
        assert!(
            code(&run) == Some(1) || code(&run) == Some(2),
            "{:?}: {}",
            args,
            text(&run.stderr)
        );
    }
}

// ---- WB-JOB-38: wb plan remove adds a marker and rewrites nothing ----

#[test]
fn test_WB_JOB_38_remove_adds_a_commit_with_a_marker_after_the_plan_s_and_moves_its_ref() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    let before = bench.commit_of("54");

    let run = bench.wb(&["plan", "remove", &plan]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let after = bench.commit_of("54");
    assert_ne!(after, before);
    assert_eq!(bench.git(&["rev-parse", &format!("{}^", after)]).trim(), before);
    assert_eq!(
        bench.git(&["log", "-1", "--format=%s", &after]),
        format!("plan remove {}\n", plan)
    );
    let tree = bench.git(&["ls-tree", "--name-only", &after]);
    // A plan holds no `plan.yml` (#521).
    assert_eq!(tree, "jobs\nremoved\n");
    let marker = bench.git(&["cat-file", "blob", &format!("{}:removed", after)]);
    assert!(
        marker.contains("by: Ada Lovelace <ada@example.org>\n") && marker.contains("time: 20"),
        "{}",
        marker
    );
    // The jobs of the commit before are as they were.
    assert_eq!(
        bench.git(&["rev-parse", &format!("{}:jobs", after)]),
        bench.git(&["rev-parse", &format!("{}:jobs", before)])
    );
    // It says what it writes before it writes it.
    let out = text(&run.stdout);
    let says = out.find("It writes:").expect(&out);
    let wrote = out.find("Wrote ").expect(&out);
    assert!(says < wrote, "{}", out);
    // A plan removed is no plan.
    assert_eq!(code(&bench.wb(&["plan", "show", &plan])), Some(1));
    assert_eq!(code(&bench.wb(&["plan", "remove", &plan])), Some(1));
}

// ---- WB-JOB-39: wb plan remove is refused while a role's work on the plan is not done ----

#[test]
fn test_WB_JOB_39_remove_is_refused_while_a_branch_of_the_plan_holds_work_not_on_the_default_branch() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.worked();
    let before = bench.commit_of("54");

    let run = bench.wb(&["plan", "remove", &plan]);

    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("plan-54"), "{}", text(&run.stderr));
    assert_eq!(bench.commit_of("54"), before);
}

#[test]
fn test_WB_JOB_39_remove_is_refused_while_the_plan_s_branch_at_origin_alone_holds_work() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    // A plan has one name since #365: the work is on its branch at origin, and not here.
    git(&bench.repo.path, &["checkout", "-q", "-b", "plan-54", "main"]);
    git(&bench.repo.path, &["commit", "-q", "--allow-empty", "-m", "Work"]);
    git(&bench.repo.path, &["update-ref", "refs/remotes/origin/plan-54", "HEAD"]);
    git(&bench.repo.path, &["checkout", "-q", "main"]);
    git(&bench.repo.path, &["branch", "-q", "-D", "plan-54"]);
    let before = bench.commit_of("54");

    let run = bench.wb(&["plan", "remove", &plan]);

    assert_eq!(code(&run), Some(1), "{}", text(&run.stderr));
    assert!(
        text(&run.stderr).contains("refs/remotes/origin/plan-54"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(bench.commit_of("54"), before);
}

// ---- WB-JOB-41: a job added after the acceptance voids it ----

#[test]
fn test_WB_JOB_41_a_job_added_after_the_acceptance_voids_it_in_show_status_and_the_gate() {
    let bench = bench();
    bench.comments(&[]);
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.accept();
    // The branch holds work, and is listed (#404: the plan's file is no commit of it).
    bench.worked();
    assert!(bench.state("54").starts_with("state: accepted by "));
    let run = bench.wb(&["status"]);
    assert!(
        text(&run.stdout).starts_with(&format!("Plans in the flow:\n\t54  {}  plan-54", &plan[..12])),
        "{}",
        text(&run.stdout)
    );
    next_second();

    bench.added(&["add", "54", "-m", "On a slope too."]);

    // Since #365 the plan is stale: the last planner round did not read the new job, and the acceptance's tag names the
    // jobs it was made for.
    let state = bench.state("54");
    assert!(
        state.starts_with("state: stale (") && state.ends_with(" changed)"),
        "{}",
        state
    );
    let run = bench.wb(&["status"]);
    assert!(
        text(&run.stdout).starts_with("Plans waiting for you:\n")
            && text(&run.stdout).contains(&format!("\t54  {}  plan-54", &plan[..12]))
            && text(&run.stdout).contains("  planned"),
        "{}",
        text(&run.stdout)
    );
    let run = bench.wb(&["view", &plan, "tester", "--in"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    assert!(
        text(&run.stderr).contains("text was taken in after the acceptance"),
        "{}",
        text(&run.stderr)
    );
    assert!(
        text(&run.stderr).contains(&format!("wb start planner {}", plan)),
        "{}",
        text(&run.stderr)
    );
    assert!(
        text(&run.stderr).contains(&format!("wb accept {}", plan)),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_JOB_41_a_job_added_in_the_same_second_as_the_acceptance_voids_it() {
    let bench = bench();
    bench.comments(&[]);
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.accept();
    bench.worked();

    // No wait: the job is of the acceptance's own second, or of the next. The tag names the jobs, not a time.
    bench.added(&["add", "54", "-m", "On a slope too."]);

    let state = bench.state("54");
    assert!(state.starts_with("state: stale ("), "{}", state);
    let run = bench.wb(&["status"]);
    assert!(
        text(&run.stdout).starts_with("Plans waiting for you:\n")
            && text(&run.stdout).contains(&format!("\t54  {}  plan-54", &plan[..12]))
            && text(&run.stdout).contains("  planned"),
        "{}",
        text(&run.stdout)
    );
}

// ---- WB-JOB-42: a planner round after the acceptance voids it, even where the plan comes out the same ----

#[test]
fn test_WB_JOB_42_a_planner_stamp_after_the_acceptance_voids_it_and_accepting_again_restores_it() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.worked();
    // A planner round before the acceptance counts for nothing against it.
    bench.comments(&["[stamp] planner round 1\nrole: planner\ntime: 2000-01-01T00:00:00Z\n"]);
    bench.accept();
    assert!(bench.state("54").starts_with("state: accepted by "));
    assert!(
        text(&bench.wb(&["status"]).stdout).starts_with(&format!("Plans in the flow:\n\t54  {}  plan-54", &plan[..12]))
    );

    // A second round, which changed nothing: its stamp is of this second, the same as or after the acceptance, after
    // the commit the acceptance's tag is on (#404).
    stamps_on_ref(
        &bench.repo.path,
        &plan,
        &[&format!("[stamp] planner round 2\nrole: planner\ntime: {}\n", now())],
    );

    assert_eq!(
        bench.state("54"),
        "state: not accepted (planned again after the acceptance)"
    );
    let run = bench.wb(&["status"]);
    assert!(
        text(&run.stdout).starts_with("Plans waiting for you:\n")
            && text(&run.stdout).contains(&format!("\t54  {}  plan-54", &plan[..12]))
            && text(&run.stdout).contains("  planned"),
        "{}",
        text(&run.stdout)
    );

    // The person's word again: a new tag, with nothing to take out first (#404).
    next_second();
    bench.accept();

    assert!(
        bench.state("54").starts_with("state: accepted by "),
        "{}",
        bench.show("54")
    );
    assert!(
        text(&bench.wb(&["status"]).stdout).starts_with(&format!("Plans in the flow:\n\t54  {}  plan-54", &plan[..12]))
    );
}

#[test]
fn test_WB_JOB_42_a_planner_stamp_taken_back_by_a_revert_voids_nothing_in_show_or_status() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.worked();
    bench.comments(&[]);
    bench.accept();

    // After the planner round that read the jobs (#365): a build round, a planner round after the acceptance, then the
    // build round taken back with all after it, after the commit the acceptance's tag is on (#404).
    stamps_on_ref(
        &bench.repo.path,
        &plan,
        &[
            "[stamp] coder round 1\nrole: coder\ntime: 2000-01-01T00:00:00Z\n",
            &format!("[stamp] planner round 2\nrole: planner\ntime: {}\n", now()),
            "[revert] coder round 1\n",
        ],
    );

    assert!(
        bench.state("54").starts_with("state: accepted by "),
        "{}",
        bench.show("54")
    );
    let run = bench.wb(&["status"]);
    assert!(
        text(&run.stdout).starts_with(&format!("Plans in the flow:\n\t54  {}  plan-54", &plan[..12])),
        "{}",
        text(&run.stdout)
    );
}

// ---- WB-TASK-76 (WB-JOB-43 until #365): wb accept accepts what waits ----

#[test]
fn test_WB_TASK_76_wb_accept_of_a_plan_whose_file_is_written_accepts_the_file_and_says_so_first() {
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();

    let run = bench.wb(&["accept", "-v", &plan]);

    // Since #365 `wb accept` accepts what waits: here the plan's file.
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        text(&run.stdout).starts_with(&format!("wb accept: accepting the plan's file of {}.\n", &plan[..12])),
        "{}",
        text(&run.stdout)
    );
    assert!(bench.acceptance().is_some());
    assert!(!bench.repo.path.join(ACCEPTED).exists());
    assert!(!bench.repo.path.join(".watchbill/plans/54.finished").exists());
    assert!(!bench
        .git(&["log", "--format=%s", &format!("refs/watchbill/plans/{}", plan)])
        .contains("[finished] "));
}

#[test]
fn test_WB_TASK_76_wb_accept_of_a_name_with_no_plan_and_a_file_not_accepted_accepts_the_file() {
    let bench = bench();
    bench.planned();

    let run = bench.wb(&["accept", "-v", "54"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert!(
        text(&run.stdout).starts_with("wb accept: accepting the plan's file of 54.\n"),
        "{}",
        text(&run.stdout)
    );
    assert!(bench.acceptance().is_some());
    // `wb plan accept` is no longer known (#365).
    let run = bench.wb(&["plan", "accept", "54"]);
    assert_eq!(code(&run), Some(2), "{}", text(&run.stderr));
    assert!(text(&run.stderr).contains("wb accept"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_TASK_76_wb_accept_of_a_plan_whose_acceptance_a_planner_round_voided_makes_a_new_tag_and_writes_over_nothing()
{
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.comments(&[]);
    bench.accept();
    let first = bench.git(&[
        "for-each-ref",
        "--format=%(refname) %(objectname)",
        &format!("refs/tags/watchbill/accept/{}/", plan),
    ]);
    stamps_on_ref(
        &bench.repo.path,
        &plan,
        &[&format!("[stamp] planner round 2\nrole: planner\ntime: {}\n", now())],
    );
    assert!(
        bench.state("54").starts_with("state: not accepted ("),
        "{}",
        bench.show("54")
    );
    next_second();

    let run = bench.wb(&["accept", &plan]);

    // The plan's file waits again, and is accepted by a tag of its own (#404); the tag that is there is never written
    // over.
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let now = bench.git(&[
        "for-each-ref",
        "--format=%(refname) %(objectname)",
        &format!("refs/tags/watchbill/accept/{}/", plan),
    ]);
    assert_eq!(now.lines().count(), 2, "{}", now);
    assert!(now.contains(first.trim()), "{}", now);
    assert!(
        bench.state("54").starts_with("state: accepted by "),
        "{}",
        bench.show("54")
    );
}

// ---- WB-JOB-258: an intake after the acceptance voids it (#520, #633) ----

/// `wb plan` as the program, in the repository, with a home, a config folder and a global git config of the test's own
/// and no ssh agent: the repository's own config signs with Ada's key of the test (`signing`).
fn wb_at_home(bench: &Bench, args: &[&str]) -> Output {
    let home = bench.log.path.join("home");
    fs::create_dir_all(home.join(".config")).unwrap();
    fs::write(home.join(".gitconfig"), "").unwrap();
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(&bench.repo.path)
        .env_clear()
        .envs(env().into_iter().filter(|(name, _)| {
            !["HOME", "XDG_CONFIG_HOME", "SSH_AUTH_SOCK", "SSH_AGENT_PID"].contains(&name.as_str())
        }))
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started")
}

#[test]
fn test_WB_JOB_258_a_second_intake_of_a_job_after_the_acceptance_voids_it_though_the_jobs_do_not_change() {
    let bench = bench();
    bench.comments(&[]);
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    let plan = bench.p("54");
    bench.planned();
    bench.accept();
    bench.worked();
    assert!(bench.state("54").starts_with("state: accepted by "));
    let jobs = bench.git(&["ls-tree", "--name-only", &format!("refs/watchbill/plans/{}:jobs", plan)]);
    let tip = bench.commit_of("54");

    let run = wb_at_home(
        &bench,
        &[
            "plan",
            "-b",
            "54",
            "-m",
            "The brakes hold.",
            "--source",
            "https://tracker.example.org/12",
        ],
    );

    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert_ne!(bench.commit_of("54"), tip, "no intake was written");
    assert_eq!(
        bench.git(&["ls-tree", "--name-only", &format!("refs/watchbill/plans/{}:jobs", plan)]),
        jobs,
        "the plan's jobs changed"
    );
    let state = bench.state("54");
    assert!(
        state.starts_with("state: ") && !state.starts_with("state: accepted"),
        "{}",
        state
    );
    let run = bench.wb(&["view", &plan, "tester", "--in"]);
    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
}

// ---- WB-TASK-256 (#704): wb accept refuses while a planner round of the plan runs on this machine ----

/// The lines of a start of planner round `round` of the plan `plan` below `state` that runs, as `wb start` leaves them:
/// its `wb` a stand-in that is alive. The stand-in ends, and the start is then cut off, when what is given back is
/// dropped.
fn planner_running(state: &Path, plan: &str, round: u32) -> Running {
    let program = state.join("wb");
    let running = stand_in("/bin/sh", &program, &["-c", "while :; do sleep 1; done"]);
    let folder = state
        .join("watchbill/sessions")
        .join(format!("2026-12-08T10{:02}00Z-planner-{}", round, plan));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("stamp"), format!("[stamp] planner round {}\n", round)).unwrap();
    fs::write(
        folder.join("outcome"),
        format!("outcome: running\npid: {}\nsince: 1700000000\n", running.id()),
    )
    .unwrap();
    running
}

/// `wb` in the repository with the state folder `state`.
fn wb_with_state(folder: &Path, state: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env().into_iter().filter(|(name, _)| name != "XDG_STATE_HOME"))
        .env("XDG_STATE_HOME", state)
        .stdin(Stdio::null())
        .output()
        .expect("wb could not be started")
}

/// What `wb accept` could write: every ref with its object, the commits of `HEAD`, and the working tree as git sees it.
fn written(bench: &Bench) -> (String, usize, String) {
    (
        bench.git(&["for-each-ref", "--format=%(objectname) %(refname)"]),
        bench.count(),
        bench.git(&["status", "--porcelain", "--ignored"]),
    )
}

#[test]
fn test_WB_TASK_256_accept_refuses_with_1_naming_the_planner_round_that_runs_and_writes_nothing() {
    // The second case of #704: planner round 2 runs over the written file of round 1, which it is about to replace.
    let bench = bench();
    bench.added(&["add", "54", "-m", "The brakes hold."]);
    bench.planned();
    next_second();
    let state = folder_named("state");
    // The plan is named by its first commit (#521).
    let plan = bench.p("54");
    let running = planner_running(&state.path, &plan, 2);
    let before = written(&bench);

    for args in [
        vec!["accept", plan.as_str()],
        vec!["accept", "--no-commit", plan.as_str()],
    ] {
        let run = wb_with_state(&bench.repo.path, &state.path, &args);

        let err = text(&run.stderr);
        assert_eq!(code(&run), Some(1), "{:?}: {}{}", args, text(&run.stdout), err);
        assert!(err.starts_with("wb accept: "), "{:?}: {}", args, err);
        assert!(err.contains("planner round 2"), "{:?}: {}", args, err);
        assert!(bench.acceptance().is_none(), "{:?}", args);
        assert!(!bench.repo.path.join(ACCEPTED).exists(), "{:?}", args);
        assert_eq!(written(&bench), before, "{:?}", args);
    }

    // Once the session is cut off it no longer runs (WB-STATUS-60), and the file is accepted as before.
    drop(running);
    let run = wb_with_state(&bench.repo.path, &state.path, &["accept", &plan]);
    assert_eq!(code(&run), Some(0), "{}{}", text(&run.stdout), text(&run.stderr));
    assert!(bench.acceptance().is_some());
}
