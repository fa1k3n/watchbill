//! The plans (#365; `docs/revision.md`, point 15): a plan groups one job or more, as `git commit` groups what was added.
//! A plan is the ref `refs/watchbill/plans/<hash>`, named by the hash of its first commit (#521), which has no parent and
//! is the intake of its first job; each job comes in by an intake, a signed commit on the plan's first-parent line whose
//! message holds `job <hash>` and the trailers `Source:`, `Level:` and, for `--from`, `From:`; the first holds the name
//! `-b` gave as the trailer `Name:`, from which the plan's branch is made. The tree of each commit holds the text of each
//! of the plan's jobs under `jobs/<hash>`, and nothing else of the plan: what `plan.yml` held before #521 is read from the
//! intakes. A plan is shown by the first 12 hex digits of its hash and named by a prefix of 7 or more that one ref of a
//! plan alone has; its name names it to `wb plan -b` alone. A plan of the old form, whose tip holds `plan.yml`, is
//! refused by name.
//!
//! `wb plan -b` and `wb plan remove` push the plan's ref to `origin` after they write it, with no force (#790), and start
//! nothing; every other writer of the ref pushes it too, the planner's stamp as the lock (#236). Every commit on it is signed by a key that `.watchbill/signers` of the default branch holds with
//! `accept` (#327), and the stamps are on it. A job is in one plan at a time. Until #655, `wb rm` and `wb add -e` of a job
//! in a plan took it out, or put a new job in its place, by a commit on the plan's ref: such a commit is still read.
//!
//! `wb plan list`, `show`, `edit` and `remove` (#290) manage a plan as git manages a remote or a note. Its plan's file is
//! `.watchbill/plans/<plan>.yml`, which the planner writes and `wb accept` accepts while the last planner round read
//! every job of the plan as it is now. A plan of 0.12.0, a ref `refs/watchbill/<name>` with `job.yml` and `sources/`, is
//! read by no command. Here also the fetch line that `wb init` and `wb upgrade` add to the remote `origin`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::yamlfile::Part;

mod take;
pub(crate) use take::{source_fault, Text, HASH_ONLY_REFUSED, JOBS_PREFIX};

/// The fetch line of the plans, which `wb init` and `wb upgrade` add to the remote `origin`, so that a clone and the
/// build server see them (point 15). It leaves `refs/watchbill/jobs/` out: a forced fetch with `fetch.prune` deletes a
/// local ref under its pattern that `origin` does not hold, and the jobs are local (#364).
pub const FETCH: &str = "+refs/watchbill/plans/*:refs/watchbill/plans/*";

/// The fetch line of 0.12.0, which held the jobs too: `wb upgrade` replaces it with `FETCH`.
pub const FETCH_OLD: &str = "+refs/watchbill/*:refs/watchbill/*";

/// The fetch line of the notes that name the commits of each session (#237, point 15), added in the same places. The
/// notes are one ref, which `wb start` writes and pushes with no force. The line is a pattern, so that a fetch ends with
/// 0 where `origin` holds no notes yet: a line that names the one ref makes git refuse the whole fetch, branches included.
pub const FETCH_NOTES: &str = "+refs/notes/watchbill*:refs/notes/watchbill*";

/// The line that #237 first wrote, which names the one ref: `wb upgrade` replaces it with `FETCH_NOTES`.
pub const FETCH_NOTES_OLD: &str = "+refs/notes/watchbill:refs/notes/watchbill";

/// Where the refs of the plans are.
pub const PREFIX: &str = "refs/watchbill/plans/";

/// Where the refs of 0.12.0 were: a ref under it that is neither a job's nor a plan's is read by no command.
pub const OLD_PREFIX: &str = "refs/watchbill/";

/// What the tree of a plan's commit holds: the text of each of its jobs, and the marker of a plan removed. `plan.yml` is
/// what the tree of a plan of the old form, before #521, holds: such a plan is refused by name.
const FILE: &str = "plan.yml";
const JOBS: &str = "jobs";
const REMOVED: &str = "removed";

/// The trailer of the first commit of a plan that holds the name `-b` gave (#521).
const NAME: &str = "Name";

/// The first line of the first commit of a plan, the intake of its first job, which cannot hold its own hash (#521).
const FIRST: &str = "plan add new";

/// The first lines of the commits of `wb rm` and `wb add -e`, until #655, that took a job out of a plan, or put another
/// in its place: still read.
const RM: &str = "plan rm ";
const REPLACE: &str = "plan replace ";

/// The words that name a subcommand of `wb plan`, which no plan is named.
pub const RESERVED: [&str; 4] = ["list", "show", "edit", "remove"];

/// The fewest hex digits that name a plan by a prefix of its hash, and the hex digits it is shown by, as for a job.
const SHORTEST: usize = 7;
const SHOWN: usize = 12;

/// Runs git in `root`, with no variable `GIT_*` of this process, and `input` on standard input. What it printed, or why
/// it failed, with the first line of what git said.
pub(crate) fn git(root: &str, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut command = Command::new("git");
    // No replace ref decides what a plan holds: the hashes of its jobs are what an acceptance's tag names (#235).
    command.arg("--no-replace-objects").arg("-C").arg(root).args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    // As `signers::git`: what the plan's ref holds decides which stamps count (#324, #327), and a read never fetches.
    command.env("GIT_NO_LAZY_FETCH", "1");
    command.env("GIT_GRAFT_FILE", crate::signers::NO_GRAFTS);
    command
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("git could not be run: {}", error))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(input);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("git could not be waited for: {}", error))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let said = String::from_utf8_lossy(&output.stderr);
        let first = said.lines().next().unwrap_or("").trim();
        Err(format!(
            "git {} failed{}",
            crate::signers::verb(args),
            if first.is_empty() {
                String::new()
            } else {
                format!(": {}", first)
            }
        ))
    }
}

/// What git printed, as one line of text with no line break at its end.
pub(crate) fn git_line(root: &str, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
    let printed = git(root, args, input)?;
    String::from_utf8(printed)
        .map(|text| text.trim_end_matches('\n').to_string())
        .map_err(|_| format!("git {} printed what is not UTF-8 text", args[0]))
}

// ---- The fetch lines ----

/// The fetch lines of the plans and of the notes that the remote `origin` lacks, in that order: none where there is no
/// remote `origin`, or where it has both.
pub fn fetch_missing(root: &str) -> Result<Vec<&'static str>, String> {
    if git(root, &["config", "--get", "remote.origin.url"], None).is_err() {
        return Ok(Vec::new());
    }
    // `--get-all` ends with 1 where there is no line at all.
    let lines = git(root, &["config", "--get-all", "remote.origin.fetch"], None).unwrap_or_default();
    let lines = String::from_utf8_lossy(&lines);
    // The line of the plans is also written where the line of 0.12.0 is there beside it: it goes, said first.
    Ok([FETCH, FETCH_NOTES]
        .into_iter()
        .filter(|wanted| {
            !lines.lines().any(|line| line == *wanted)
                || (*wanted == FETCH && lines.lines().any(|line| line == FETCH_OLD))
        })
        .collect())
}

/// Whether the remote `origin` has the fetch line `old`.
fn has_line(root: &str, old: &str) -> bool {
    let lines = git(root, &["config", "--get-all", "remote.origin.fetch"], None).unwrap_or_default();
    String::from_utf8_lossy(&lines).lines().any(|line| line == old)
}

/// Adds each of `lines` to the remote `origin`, after the lines that are there. Where it adds the line of the plans, the
/// line of 0.12.0 goes; where it adds the line of the notes, the old line that names the one ref goes, whichever place
/// it is in: the new line holds what it fetched, and the old one of the plans would fetch the jobs too.
pub fn add_fetch(root: &str, lines: &[&str]) -> Result<(), String> {
    for line in lines {
        // The value is a regular expression: the whole of the old line, with the characters that mean more escaped.
        let old = match *line {
            FETCH if has_line(root, FETCH_OLD) => Some(r"^\+refs/watchbill/\*:refs/watchbill/\*$"),
            FETCH_NOTES if has_line(root, FETCH_NOTES_OLD) => Some(r"^\+refs/notes/watchbill:refs/notes/watchbill$"),
            _ => None,
        };
        if let Some(old) = old {
            git(root, &["config", "--unset-all", "remote.origin.fetch", old], None)?;
        }
        if !has_line(root, line) {
            git(root, &["config", "--add", "remote.origin.fetch", line], None)?;
        }
    }
    Ok(())
}

/// What is said of the fetch lines `lines` before they are written, and of each old line where it is replaced.
pub fn fetch_said(root: &str, lines: &[&str]) -> String {
    let purpose = match lines {
        [FETCH] => "the plans",
        [FETCH_NOTES] => "the notes that a wb before #680 wrote on the commits of each session",
        _ => "the plans and the notes that a wb before #680 wrote on the commits of each session",
    };
    let mut said = format!(
        "the fetch line{} {} of the remote origin, in .git/config, so that a clone fetches {}",
        if lines.len() == 1 { "" } else { "s" },
        lines.join(" and "),
        purpose
    );
    if lines.contains(&FETCH) && has_line(root, FETCH_OLD) {
        said.push_str(&format!(
            ", in place of the line {} of 0.12.0, by which a forced fetch with fetch.prune deletes the local jobs that origin does not hold",
            FETCH_OLD
        ));
    }
    if lines.contains(&FETCH_NOTES) && has_line(root, FETCH_NOTES_OLD) {
        said.push_str(&format!(
            ", in place of the line {}, which names the one ref and makes a fetch fail where origin holds no notes",
            FETCH_NOTES_OLD
        ));
    }
    said
}

// ---- The refs of 0.12.0 ----

/// The refs of 0.12.0 under `refs/watchbill/`, which no command reads: each that is not a plan's, with how to take its
/// text in again. A ref under `refs/watchbill/jobs/`, a job of `wb add` before #655, is read here alone, to say how to
/// move it into a plan, and never written on (#655). With each, whether there is a job in it still to be taken into a
/// plan: not of a job that a plan holds already, or that was taken out (WB-CMD-418).
pub(crate) fn old_refs(root: &str) -> Vec<(String, String, bool)> {
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", OLD_PREFIX], None).unwrap_or_default();
    // The plans not removed, read once, only where there is a job of before #655 to look for in them.
    let live = if listed.lines().any(|full| full.starts_with(take::JOBS_PREFIX)) {
        live_plans(root).unwrap_or_default()
    } else {
        Vec::new()
    };
    listed
        .lines()
        .filter(|full| !full.starts_with(PREFIX))
        .map(|full| {
            let shown = crate::issue::shown(full);
            let (why, to_take) = if full.starts_with(take::JOBS_PREFIX) {
                job_of_before(root, &shown, &live)
            } else {
                let why = format!(
                    "a ref of 0.12.0, which no command reads: write the text of each of its jobs to a file with `git cat-file blob {}:sources/<hash> > <file>`, take it into a plan with `wb plan -b <plan> -F <file>`, then delete the ref with `git update-ref -d {}`",
                    shown, shown
                );
                (why, true)
            };
            (full.to_string(), why, to_take)
        })
        .collect()
}

/// The kinds of refs under `refs/watchbill/` that no command reads, as one line names them (WB-CMD-418, WB-CMD-420).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OldRef {
    /// A job of `wb add` before #655.
    Job,
    /// A ref of 0.12.0.
    Of0120,
}

impl OldRef {
    pub(crate) fn of(full: &str) -> OldRef {
        if full.starts_with(take::JOBS_PREFIX) {
            OldRef::Job
        } else {
            OldRef::Of0120
        }
    }

    /// What the long form of `wb status` says of the ref, in one line.
    pub(crate) fn said(self) -> &'static str {
        match self {
            OldRef::Job => "a job of wb add (before #655)",
            OldRef::Of0120 => "a ref of 0.12.0",
        }
    }
}

/// The plans of the old form under `PREFIX` (#521), which no command reads: each as its full name and how to take its
/// jobs in again.
pub(crate) fn old_form_refs(root: &str) -> Vec<(String, String)> {
    not_plans(root)
        .into_iter()
        .filter(|(full, why, _)| *why == old_form_said(full))
        .map(|(full, why, _)| (full, why))
        .collect()
}

/// What the long form of `wb status` says of a plan of the old form.
const OLD_FORM: &str = "a plan of the old form (before #521)";

/// Whether `wb upgrade -v` names the ref `full`, of which the long form of `wb status` says `short`, with its own command:
/// a ref of `old_refs`, or a plan of the old form.
pub(crate) fn upgrade_names(full: &str, short: &str) -> bool {
    !full.starts_with(PREFIX) || short == OLD_FORM
}

/// What the long form of `wb status` says of a ref of `not_plans` whose whole words are `why` (WB-CMD-420): a plan of
/// the old form shortly, as `wb upgrade -v` says how to mend it; a symbolic ref or a copy with its repair, and without
/// the ref, which the line names.
pub(crate) fn not_plan_short(full: &str, why: &str) -> String {
    if why == old_form_said(full) {
        return OLD_FORM.to_string();
    }
    why.strip_prefix(&format!("{} is not as wb writes it: it is ", full))
        .unwrap_or(why)
        .to_string()
}

/// How to move the job of `wb add` before #655 that the ref `shown` holds, by what its commit holds (#655): a job taken
/// out by `wb rm` or `wb add -e` has the marker `removed` and is only deleted; a job whose text is a job of a plan of
/// `live` already (planned by `wb plan <job>`) is only deleted; any other is taken into a plan with what its `job.yml`
/// holds, by `--from` where it was taken in by `--from`, and by its text in a file otherwise, where the text was kept.
/// With it, whether the job is to be taken into a plan, and not only deleted.
fn job_of_before(root: &str, shown: &str, live: &[(String, Vec<PlanJob>)]) -> (String, bool) {
    let delete = format!("delete the ref with `git update-ref -d {}`", shown);
    if git(root, &["cat-file", "-e", &format!("{}:removed", shown)], None).is_ok() {
        let why = format!(
            "a job of wb add before #655, taken out by wb rm or wb add -e, which no command reads: there is nothing to move, so {}",
            delete
        );
        return (why, false);
    }
    let yml = git(root, &["cat-file", "blob", &format!("{}:job.yml", shown)], None)
        .ok()
        .and_then(|bytes| crate::yamlfile::load_bytes(format!("{}:job.yml", shown), bytes).ok());
    let field = |key: &str| yml.as_ref().and_then(|doc| doc.text(&[Part::from(key)]).ok());
    let text = git_line(root, &["rev-parse", "--verify", "-q", &format!("{}:text", shown)], None).ok();
    let hash = field("hash").or_else(|| text.clone());
    if let Some(hash) = &hash {
        if let Some((plan, job)) = live
            .iter()
            .find_map(|(plan, jobs)| jobs.iter().find(|job| job.hash == *hash).map(|job| (plan, job)))
        {
            let why = format!(
                "a job of wb add before #655, which no command reads: its text is the job {} of the plan {} already, so there is nothing to move: {}",
                job.shown(),
                self::shown(plan),
                delete
            );
            return (why, false);
        }
    }
    let mut flags = String::new();
    let from = field("from");
    match (&from, field("source")) {
        (Some(from), _) => flags.push_str(&format!(" --from {}", from)),
        (None, Some(source)) if source != "none" => flags.push_str(&format!(" --source {}", quoted(&source))),
        _ => {}
    }
    if let Some(level) = field("level") {
        flags.push_str(&format!(" --level {}", quoted(&level)));
    }
    let why = if from.is_some() {
        format!(
            "a job of wb add before #655, which no command reads: a job is taken in only into a plan. Take it in again from its issue with `wb plan -b <plan>{}`, then {}",
            flags, delete
        )
    } else if text.is_none() {
        format!(
            "a job of wb add before #655, which no command reads, whose text was not kept (--hash-only): a job is taken in only into a plan, and its text is given again, written as a pointer job where it must not be kept, with `wb plan -b <plan> -F <file>{}`, then {}",
            flags, delete
        )
    } else {
        format!(
            "a job of wb add before #655, which no command reads: a job is taken in only into a plan. Write its text to a file with `git cat-file blob {}:text > <file>`, take it into a plan with `wb plan -b <plan> -F <file>{}`, then {}",
            shown, flags, delete
        )
    };
    (why, true)
}

/// A word as a shell takes it: as it is where it holds only letters, digits and `-_.,:/@+#`, in single quotes otherwise.
fn quoted(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.,:/@+#".contains(c))
    {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

// ---- The store ----

/// A job of a plan, as the intakes on the plan's first-parent line say it (#521): the first intake gives its source,
/// who took it in and when; its level is the most restrictive of its intakes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanJob {
    pub hash: String,
    pub kept: bool,
    pub source: String,
    /// Where `--from` took it in (#365): what the plan's change closes.
    pub from: Option<String>,
    pub level: String,
    pub by: String,
    pub time: String,
    /// What each intake of it took in, oldest first.
    intakes: Vec<Took>,
}

impl PlanJob {
    /// How the job is shown: by its first 12 hex digits, as a job has no name since #655.
    pub fn shown(&self) -> String {
        self.hash.chars().take(SHOWN).collect()
    }
}

/// A plan as the newest commit of its ref holds it.
struct Plan {
    commit: String,
    /// The name its first commit holds, as its trailer `Name:`, where `-b` gave one (#521).
    name: Option<String>,
    jobs: Vec<PlanJob>,
    removed: bool,
}

impl Plan {
    fn hashes(&self) -> Vec<String> {
        self.jobs.iter().map(|job| job.hash.clone()).collect()
    }
}

/// Whether a text is a whole hash of git, SHA-1 or SHA-256.
fn is_hash(text: &str) -> bool {
    take::is_hash(text)
}

/// How a plan is shown: by the first 12 hex digits of its hash, or by its name where it is not named by a hash (the ref
/// of an issue, #282).
pub fn shown(name: &str) -> String {
    if is_hash(name) {
        name.chars().take(SHOWN).collect()
    } else {
        crate::issue::shown(name)
    }
}

/// What a person calls a plan in a sentence (#733): its name, or its first 12 hex digits where it has none. A command
/// that is printed takes `typed`, as two plans may hold one name.
pub(crate) fn called(root: &str, plan: &str) -> String {
    let word = branch_word(root, plan);
    if word == plan {
        shown(plan)
    } else {
        word
    }
}

/// The word every command that is printed gives for a plan (#733), one that `resolve` takes: what a person calls it,
/// where that names it alone; else its first 12 hex digits, as where another plan, removed or not, holds the same name
/// (WB-JOB-293).
pub(crate) fn typed(root: &str, plan: &str) -> String {
    let word = called(root, plan);
    if resolve(root, &word).is_ok_and(|found| found == plan) {
        word
    } else {
        shown(plan)
    }
}

/// The trailers of a commit's message: the lines `<key>: <value>` of its last paragraph, where it has three paragraphs or
/// more (the first line, the job, the trailers), as an intake is written.
fn trailers_of(message: &str) -> Vec<(String, String)> {
    let paragraphs: Vec<&str> = message.trim_end().split("\n\n").collect();
    if paragraphs.len() < 3 {
        return Vec::new();
    }
    paragraphs
        .last()
        .copied()
        .unwrap_or("")
        .lines()
        .filter_map(|line| line.split_once(": "))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

/// The value of the trailer `key` among `trailers`, the first where it is there twice.
fn trailer(trailers: &[(String, String)], key: &str) -> Option<String> {
    trailers
        .iter()
        .find(|(each, _)| each == key)
        .map(|(_, value)| value.clone())
}

/// What an intake took in, by its trailers: none where it has no `Source:` or no `Level:`.
fn took_in(trailers: &[(String, String)]) -> Option<Took> {
    Some(Took {
        source: trailer(trailers, SOURCE)?,
        level: trailer(trailers, LEVEL)?,
        from: trailer(trailers, FROM),
    })
}

/// A job of a plan as its first intake `took` says it, taken in by `by` at `time`.
fn job_of(hash: &str, took: Took, by: &str, time: &str) -> PlanJob {
    let source = match &took.from {
        Some(from) if took.source == "none" => from.clone(),
        _ => took.source.clone(),
    };
    PlanJob {
        hash: hash.to_string(),
        kept: true,
        source,
        from: took.from.clone(),
        level: took.level.clone(),
        by: by.to_string(),
        time: time.to_string(),
        intakes: vec![took],
    }
}

/// The rank of a level in the organisation's file at `organisation`: a level it does not rank, or where it cannot be
/// read, is the most restrictive, as a level not given is.
fn ranker(organisation: &Path) -> impl Fn(&str) -> usize {
    let found = crate::confidentiality::read(organisation).ok();
    move |level: &str| found.as_ref().and_then(|found| found.rank(level)).unwrap_or(usize::MAX)
}

/// The most restrictive level of a job's intakes, by `rank`: of two as restrictive, the newer.
fn level_of(intakes: &[Took], rank: &dyn Fn(&str) -> usize) -> String {
    let mut level = String::new();
    for took in intakes {
        if level.is_empty() || rank(&took.level) >= rank(&level) {
            level = took.level.clone();
        }
    }
    level
}

/// Whether the tree of the commit `at` holds `plan.yml`, as a plan of the old form does, before #521.
fn holds_plan_yml(root: &str, at: &str) -> bool {
    git(root, &["cat-file", "-e", &format!("{}:{}", at, FILE)], None).is_ok()
}

/// The plan that the commit `at` holds (#521), read from its first-parent line: the hash of its first commit, which has
/// no parent and is a commit of `wb plan`; the name that commit holds as its trailer `Name:`; and the plan's jobs, the
/// blobs under `jobs/` of the tree of `at`, in the order their intakes came in, each with what its intakes say. `None`
/// where `at` holds no plan: its line does not begin with a commit of `wb plan`, or its tree holds `plan.yml`, as a plan
/// of the old form does. The levels are ranked by the organisation's file at `organisation`.
fn read_at(
    root: &str,
    at: &str,
    organisation: &Path,
) -> Result<Option<(String, Option<String>, Vec<PlanJob>)>, String> {
    if holds_plan_yml(root, at) {
        return Ok(None);
    }
    let most = format!("--max-count={}", crate::stamps::MOST);
    let listed = git(
        root,
        &[
            "log",
            "--first-parent",
            "--format=%H%x00%P%x00%an <%ae>%x00%at%x00%B%x00",
            &most,
            at,
            "--",
        ],
        None,
    )?;
    let listed = String::from_utf8_lossy(&listed).to_string();
    let fields: Vec<&str> = listed.split('\0').collect();
    let mut commits: Vec<(&str, &str, &str, String, &str)> = fields
        .chunks(5)
        .filter_map(|chunk| match chunk {
            [commit, parents, by, time, message] => Some((
                commit.trim(),
                parents.trim(),
                *by,
                time.trim().parse::<u64>().map(crate::prompt::utc).unwrap_or_default(),
                *message,
            )),
            _ => None,
        })
        .collect();
    commits.reverse();
    let Some((first, parents, _, _, message)) = commits.first() else {
        return Ok(None);
    };
    if !parents.is_empty() || !message.starts_with(ADDS) {
        return Ok(None);
    }
    let first = first.to_string();
    let name = trailer(&trailers_of(message), NAME);
    let mut order: Vec<PlanJob> = Vec::new();
    for (_, _, by, time, message) in &commits {
        let head = message.lines().next().unwrap_or("");
        let trailers = trailers_of(message);
        let named = |line: &str| line.strip_prefix("job ").map(str::to_string);
        if head.starts_with(ADDS) {
            let Some(took) = took_in(&trailers) else { continue };
            for hash in message.lines().filter_map(named).filter(|hash| is_hash(hash)) {
                match order.iter_mut().find(|job| job.hash == hash) {
                    Some(job) => job.intakes.push(took.clone()),
                    None => order.push(job_of(&hash, took.clone(), by, time)),
                }
            }
        } else if head.starts_with(RM) {
            for hash in message.lines().filter_map(named) {
                order.retain(|job| job.hash != hash);
            }
        } else if head.starts_with(REPLACE) {
            for line in message.lines().filter_map(named) {
                let Some((old, new)) = line.split_once(" by ") else {
                    continue;
                };
                // A replace with no `Source:` and `Level:` is no intake: the blob it puts in came in through none.
                let Some(took) = took_in(&trailers) else { continue };
                if let Some(job) = order.iter_mut().find(|job| job.hash == old) {
                    *job = job_of(new, took, by, time);
                }
            }
        }
    }
    // The tree is the plan's membership: a job is the plan's while its blob is under `jobs/`.
    let held: Vec<String> = match git_line(root, &["ls-tree", "--name-only", &format!("{}:{}", at, JOBS)], None) {
        Ok(listed) => listed.lines().map(str::to_string).collect(),
        Err(_) => Vec::new(),
    };
    let rank = ranker(organisation);
    let mut jobs: Vec<PlanJob> = order.into_iter().filter(|job| held.contains(&job.hash)).collect();
    // A blob that no intake on the line names came in through none (WB-JOB-286): a job with no intake, which makes the
    // ref not as `wb` writes it (`stray_jobs`).
    for hash in &held {
        if !jobs.iter().any(|job| job.hash == *hash) {
            let took = Took {
                source: "none".to_string(),
                level: String::new(),
                from: None,
            };
            let mut job = job_of(hash, took, "", "");
            job.intakes.clear();
            jobs.push(job);
        }
    }
    for job in &mut jobs {
        job.level = level_of(&job.intakes, &rank);
    }
    Ok(Some((first, name, jobs)))
}

/// The blobs under `jobs/` of the commit `at`, which holds a plan, that no intake on its first-parent line names
/// (WB-JOB-275, WB-JOB-286): a plan's ref whose tip holds one is not as `wb` writes it.
pub(crate) fn stray_jobs(root: &str, at: &str) -> Vec<String> {
    match read_at(root, at, Path::new("")) {
        Ok(Some((_, _, jobs))) => jobs
            .into_iter()
            .filter(|job| job.intakes.is_empty())
            .map(|job| job.hash)
            .collect(),
        _ => Vec::new(),
    }
}

/// The plan's jobs that `at` holds, with the levels ranked by the organisation's file of this machine.
fn jobs_at(root: &str, at: &str) -> Option<(String, Option<String>, Vec<PlanJob>)> {
    read_at(root, at, Path::new(crate::confidentiality::ORGANISATION_FILE))
        .ok()
        .flatten()
}

/// Whether the tree of a plan's commit holds the marker of `wb plan remove`.
pub(crate) fn is_removed(root: &str, commit: &str) -> bool {
    git(root, &["cat-file", "-e", &format!("{}:{}", commit, REMOVED)], None).is_ok()
}

/// Whether `name` could be the name of a plan's ref.
fn ref_fits(root: &str, name: &str) -> bool {
    !name.is_empty() && git(root, &["check-ref-format", &format!("{}{}", PREFIX, name)], None).is_ok()
}

/// The commit the ref `full` names, not followed where it is symbolic.
fn tip_of(root: &str, full: &str) -> Option<String> {
    if is_symbolic(root, full) {
        return None;
    }
    git_line(
        root,
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
        None,
    )
    .ok()
}

/// The plan of `name`, the hash of its first commit (#521), or `None` where its ref is not there, is not named by the
/// hash of the first commit of its line (a copy of another plan's ref, or a ref of an issue, which holds stamps alone,
/// #282), or holds a plan of the old form.
fn plan_of(root: &str, name: &str) -> Option<Plan> {
    if !ref_fits(root, name) || !is_hash(name) {
        return None;
    }
    // A symbolic ref is never followed (#365, as #364 has it for a job).
    let commit = tip_of(root, &format!("{}{}", PREFIX, name))?;
    let (first, plan_name, jobs) = jobs_at(root, &commit)?;
    // A plan is its own ref: its first commit names it. A copy of another plan's ref is no plan.
    if first != name {
        return None;
    }
    let removed = is_removed(root, &commit);
    Some(Plan {
        commit,
        name: plan_name,
        jobs,
        removed,
    })
}

/// The word that stands for `{plan}` in the pattern `branch` for the plan `plan` (#521): the name its first commit
/// holds, where `-b` gave one, else `plan` as it is (its whole hash, or the number of an issue). It is also the word
/// every pattern that asks the tracker or the git server about the plan is given for `{issue}` (WB-JOB-282).
pub(crate) fn branch_word(root: &str, plan: &str) -> String {
    held_name(root, plan)
        .filter(|name| name_fault_of(name).is_none())
        .unwrap_or_else(|| plan.to_string())
}

/// The name the first commit of the plan of the whole hash `plan` holds as its trailer `Name:`, as it is written, where
/// its ref holds a plan of `wb plan` whose first commit is `plan` (#757). Worked out once a run of `wb status`.
fn held_name(root: &str, plan: &str) -> Option<String> {
    if !is_hash(plan) {
        return None;
    }
    let key = (root.to_string(), plan.to_string());
    if let Some(name) = WORDS.lock().ok().and_then(|held| held.as_ref()?.get(&key).cloned()) {
        return name;
    }
    let name = name_read(root, plan);
    if let Ok(mut held) = WORDS.lock() {
        if let Some(held) = held.as_mut() {
            held.insert(key, name.clone());
        }
    }
    name
}

/// The names the first commits of the plans hold, worked out while `wb status` runs (#681, #757), under the root and
/// the plan: each is worked out once a run. `None` where no run holds them; nothing is kept after the run.
static WORDS: std::sync::Mutex<Option<std::collections::HashMap<(String, String), Option<String>>>> =
    std::sync::Mutex::new(None);

/// The refs under `PREFIX` and the name each commit that a ref is named by holds, as `listing` reads them, held while
/// `wb status` runs (#757), under the root. `None` where no run holds them.
static LISTINGS: std::sync::Mutex<Option<std::collections::HashMap<String, Listing>>> = std::sync::Mutex::new(None);

/// Holds the names of the plans for a run (`on`), or drops them at its end (`stamps::HeldForRun`).
pub(crate) fn held_for_run(on: bool) {
    if let Ok(mut held) = WORDS.lock() {
        *held = on.then(std::collections::HashMap::new);
    }
    if let Ok(mut held) = LISTINGS.lock() {
        *held = on.then(std::collections::HashMap::new);
    }
}

/// Why the branch of `plan`, and its word at the tracker, cannot be told from another's (WB-JOB-283): another ref under
/// `PREFIX` makes its branch from the same word, a plan not removed whose first commit holds the same name, or the ref
/// of an issue (#282) named by it. Each is named by its first 12 hex digits, or by its name. `None` where the word is
/// the plan's alone. The program refuses here; it does not choose a branch.
pub(crate) fn word_shared(root: &str, plan: &str) -> Option<String> {
    let word = branch_word(root, plan);
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None).unwrap_or_default();
    let others: Vec<String> = listed
        .lines()
        .filter_map(|full| full.strip_prefix(PREFIX))
        .filter(|other| *other != plan && branch_word(root, other) == word)
        .filter(|other| {
            !is_hash(other) || tip_of(root, &format!("{}{}", PREFIX, other)).is_none_or(|tip| !is_removed(root, &tip))
        })
        .map(shown)
        .collect();
    if others.is_empty() {
        return None;
    }
    Some(format!(
        "the branch of {} is made from the word {}, as the branch of {} is: they would work on one branch, and be one plan to the tracker. A person removes all but one with `wb plan remove <hash>`, or the ref of an issue with `git update-ref -d {}<issue>`",
        shown(plan),
        crate::issue::shown(&word),
        others.join(" and of "),
        PREFIX
    ))
}

/// The name the first commit of the plan of the whole hash `plan` holds, as `held_name` says it, read from its ref.
fn name_read(root: &str, plan: &str) -> Option<String> {
    let full = format!("{}{}", PREFIX, plan);
    let tip = tip_of(root, &full)?;
    let first = git_line(root, &["rev-list", "--first-parent", "--max-parents=0", &tip], None).unwrap_or_default();
    if first != plan || holds_plan_yml(root, &tip) {
        return None;
    }
    let message = git(root, &["cat-file", "commit", plan], None).unwrap_or_default();
    let message = String::from_utf8_lossy(&message);
    let message = message.split_once("\n\n").map_or("", |(_, message)| message);
    if !message.starts_with(ADDS) {
        return None;
    }
    trailer(&trailers_of(message), NAME)
}

/// Why the ref of `name` is a plan of the old form (#521), where its tip holds `plan.yml`: it is refused by name.
pub(crate) fn old_form(root: &str, name: &str) -> Option<String> {
    if !ref_fits(root, name) {
        return None;
    }
    let full = format!("{}{}", PREFIX, name);
    let tip = tip_of(root, &full)?;
    holds_plan_yml(root, &tip).then(|| old_form_said(&full))
}

/// The words that refuse the plan of the old form of the ref `full`.
fn old_form_said(full: &str) -> String {
    let full = crate::issue::shown(full);
    format!(
        "{} is a plan of the old form: its tip holds {}, which wb reads no more since #521, as a plan is now named by the hash of its first commit. Take each of its jobs in again with `wb plan -b <name> -F <file>`, the text of each from `git cat-file blob {}:jobs/<hash>`, then delete the ref with `git update-ref -d {}`",
        full, FILE, full, full
    )
}

/// Whether `full` is a symbolic ref, which `wb` never writes nor follows under `PREFIX`.
fn is_symbolic(root: &str, full: &str) -> bool {
    git(root, &["symbolic-ref", "-q", full], None).is_ok()
}

/// The refs under `PREFIX` that are not as `wb` writes a plan's ref (#365): a symbolic ref, a copy of another plan's ref,
/// whose first commit names another plan, or a plan of the old form (#521). Each as its full name, why, and the hashes
/// of the jobs that the plan it reaches holds, which no other plan may take. A ref of stamps alone, of a plan's file
/// written by hand (#282), is no plan and is not among them.
pub(crate) fn not_plans(root: &str) -> Vec<(String, String, Vec<String>)> {
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None).unwrap_or_default();
    let jobs_of = |at: &str| -> Vec<String> {
        if is_removed(root, at) {
            return Vec::new();
        }
        git_line(root, &["ls-tree", "--name-only", &format!("{}:{}", at, JOBS)], None)
            .map(|listed| listed.lines().map(str::to_string).collect())
            .unwrap_or_default()
    };
    let mut found = Vec::new();
    // `for-each-ref` lists a symbolic ref whose target is there; one whose target is missing reaches no job.
    for full in listed.lines() {
        let name = full.strip_prefix(PREFIX).unwrap_or(full);
        let commit = git_line(
            root,
            &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
            None,
        )
        .unwrap_or_default();
        if let Ok(target) = git_line(root, &["symbolic-ref", "-q", full], None) {
            found.push((
                full.to_string(),
                format!(
                    "{} is not as wb writes it: it is a symbolic ref, to {}, and is never followed. Repair it with `git update-ref -d --no-deref {}`",
                    full,
                    crate::issue::shown(&target),
                    full
                ),
                if commit.is_empty() { Vec::new() } else { jobs_of(&commit) },
            ));
            continue;
        }
        if commit.is_empty() {
            continue;
        }
        if holds_plan_yml(root, &commit) {
            found.push((full.to_string(), old_form_said(full), jobs_of(&commit)));
            continue;
        }
        if let Some((other, _, _)) = jobs_at(root, &commit).filter(|(other, _, _)| other != name) {
            found.push((
                full.to_string(),
                format!(
                    "{} is not as wb writes it: it is a copy of the plan {}, as its first commit names that plan. A person repairs it: back to the plan's own commit, or deleted with `git update-ref -d {}`",
                    full,
                    shown(&other),
                    full
                ),
                jobs_of(&commit),
            ));
        }
    }
    found
}

/// Whether a plan of `name` is there, not removed.
pub(crate) fn is_plan(root: &str, name: &str) -> bool {
    plan_of(root, name).is_some_and(|plan| !plan.removed)
}

/// Whether nothing is posted to the tracker for `name` (#365): it is a plan of `wb plan`, removed or not. A plan posts no
/// `[accepted]` notice and no copy of a stamp, a marker, a question or an answer, whatever `issue_comment` holds. A name
/// with no plan, whose file is written by hand (#282), is no plan, and its copies are posted as before.
pub(crate) fn posts_nothing(root: &str, name: &str) -> bool {
    plan_of(root, name).is_some()
}

/// The line of `wb start -v` that says `what`, the commit `commit` on the plan's ref of `plan`, is not posted to the
/// tracker (#708), after `name` of the command: `<what> <short> recorded on refs/watchbill/plans/<plan> (not posted to
/// the tracker)`. Nothing else says it: without `-v`, and in a command with no `-v`, no line is said.
pub(crate) fn recorded_said(name: &str, what: &str, commit: &str, plan: &str) -> String {
    let short: String = commit.chars().take(7).collect();
    format!(
        "{}: {} {} recorded on {} (not posted to the tracker)",
        name,
        what,
        short,
        crate::stamps::full(plan)
    )
}

/// The refs under `PREFIX`, each by its name under it, and for each named by a whole hash of a commit, the name that
/// commit's message holds as its trailer `Name:` (#757): read with one `git cat-file --batch`, not yet checked to be a
/// plan's first commit.
#[derive(Clone, Default)]
struct Listing {
    refs: Vec<String>,
    names: Vec<(String, String)>,
}

/// The refs under `PREFIX` and the names their hashes hold, as `Listing` says, held once a run of `wb status`.
fn listing(root: &str) -> Result<Listing, String> {
    if let Some(listing) = LISTINGS.lock().ok().and_then(|held| held.as_ref()?.get(root).cloned()) {
        return Ok(listing);
    }
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None)?;
    let refs: Vec<String> = listed
        .lines()
        .filter_map(|full| full.strip_prefix(PREFIX))
        .map(str::to_string)
        .collect();
    let hashes: Vec<&str> = refs.iter().map(String::as_str).filter(|name| is_hash(name)).collect();
    let mut names = Vec::new();
    if !hashes.is_empty() {
        let asked: String = hashes.iter().map(|hash| format!("{}\n", hash)).collect();
        let printed = git(root, &["cat-file", "--batch"], Some(asked.as_bytes()))?;
        let mut rest: &[u8] = &printed;
        // Each object as `<hash> <type> <size>`, its bytes and a newline; `<hash> missing` where it is not there.
        while let Some(end) = rest.iter().position(|byte| *byte == b'\n') {
            let head = String::from_utf8_lossy(&rest[..end]).to_string();
            rest = &rest[end + 1..];
            let words: Vec<&str> = head.split(' ').collect();
            let [hash, kind, size] = words[..] else { continue };
            let Ok(size) = size.parse::<usize>() else { break };
            if rest.len() < size {
                break;
            }
            let body = String::from_utf8_lossy(&rest[..size]).to_string();
            rest = rest.get(size + 1..).unwrap_or_default();
            if kind != "commit" {
                continue;
            }
            let message = body.split_once("\n\n").map_or("", |(_, message)| message);
            if let Some(name) = trailer(&trailers_of(message), NAME) {
                names.push((hash.to_string(), name));
            }
        }
    }
    let listing = Listing { refs, names };
    if let Ok(mut held) = LISTINGS.lock() {
        if let Some(held) = held.as_mut() {
            held.insert(root.to_string(), listing.clone());
        }
    }
    Ok(listing)
}

/// The plan that `word` names by its name (#757): the one plan, removed or not, whose first commit holds `word` as its
/// trailer `Name:`. `Ok(None)` where no plan's first commit holds it, or where `word` is a name `wb plan -b` would
/// refuse (`name_fault_of`): such a name names no plan, and the word is read as a hash or a prefix. `Err` where the
/// word could name more than one plan (WB-JOB-293): the first commits of two plans or more hold it, or a ref under
/// `PREFIX` is named by the word, as the ref of an issue is. Each plan it could be is named by its first 12 hex digits.
/// The program refuses here; it does not choose. A name that passes `name_fault_of` is never 7 hex digits or more, so
/// it is never a prefix of a plan's hash, nor a whole hash.
fn named_by(root: &str, word: &str) -> Result<Option<String>, String> {
    if name_fault_of(word).is_some() {
        return Ok(None);
    }
    let listing = listing(root)?;
    let holders: Vec<&str> = listing
        .names
        .iter()
        .filter(|(_, name)| name == word)
        .map(|(hash, _)| hash.as_str())
        .filter(|hash| held_name(root, hash).as_deref() == Some(word))
        .collect();
    let one = match holders.as_slice() {
        [] => return Ok(None),
        [one] => one.to_string(),
        many => {
            return Err(format!(
                "the first commits of {} plans hold the name {}: {}. Give the hash of the plan meant",
                many.len(),
                crate::issue::shown(word),
                many.iter().map(|hash| shown(hash)).collect::<Vec<_>>().join(", ")
            ))
        }
    };
    if listing.refs.iter().any(|name| name == word) {
        return Err(format!(
            "{} is the name of the plan {}, and also the name of the ref {}{}, as the ref of an issue is. Give the hash of the plan meant",
            crate::issue::shown(word),
            shown(&one),
            PREFIX,
            crate::issue::shown(word)
        ));
    }
    Ok(Some(one))
}

/// The word a person names the plan `plan` by (#757): its name, where its first commit holds one that names it alone
/// (`named_by`), else `plan` as it is. Every command that takes a plan takes it.
pub(crate) fn word_for(root: &str, plan: &str) -> String {
    match name_of(root, plan) {
        Some(name) if named_by(root, &name).ok().flatten().as_deref() == Some(plan) => name,
        _ => plan.to_string(),
    }
}

/// The name the first commit of the plan `plan` holds, where it holds one that `wb plan -b` could have given (#757):
/// what the line of the plan in `wb status` shows before its hash.
pub(crate) fn name_of(root: &str, plan: &str) -> Option<String> {
    held_name(root, plan).filter(|name| name_fault_of(name).is_none())
}

/// The plan's ref that `given` names (#521, #757): the plan whose first commit holds `given` as its name, where one
/// alone could be meant (`named_by`); else `given` itself where a ref under `PREFIX` of it is there (the whole hash of a
/// plan, or the number of an issue); else the one ref whose name starts with `given`, 7 hex digits or more, as git
/// names a commit. `Err` where the word could name more than one plan, or a prefix names more than one ref, listing
/// them, or where the ref named holds a plan of the old form; `given` as it is where it names none.
pub fn resolve(root: &str, given: &str) -> Result<String, String> {
    if !ref_fits(root, given) {
        return Ok(given.to_string());
    }
    if let Some(why) = old_form(root, given) {
        return Err(why);
    }
    if let Some(plan) = named_by(root, given)? {
        return Ok(plan);
    }
    let full = format!("{}{}", PREFIX, given);
    if git(root, &["rev-parse", "--verify", "-q", &full], None).is_ok() {
        return Ok(given.to_string());
    }
    let hex = given.len() >= SHORTEST
        && given
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !hex {
        return Ok(given.to_string());
    }
    let listed = listing(root)?;
    let matching: Vec<&str> = listed
        .refs
        .iter()
        .map(String::as_str)
        .filter(|name| name.starts_with(given))
        .collect();
    match matching.as_slice() {
        [] => Ok(given.to_string()),
        [one] => match old_form(root, one) {
            Some(why) => Err(why),
            None => Ok(one.to_string()),
        },
        many => Err(format!(
            "{} is a prefix of {} refs of plans: {}. Give more of the hash",
            given,
            many.len(),
            many.iter().map(|name| shown(name)).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// Every plan that is there and not removed, by its hash, each with its jobs.
fn live_plans(root: &str) -> Result<Vec<(String, Vec<PlanJob>)>, String> {
    live_plans_at(root, PREFIX)
}

/// The plans of `live_plans` among the refs `at` names: `PREFIX` for every plan, or the ref of one.
fn live_plans_at(root: &str, at: &str) -> Result<Vec<(String, Vec<PlanJob>)>, String> {
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", at], None)?;
    Ok(listed
        .lines()
        .filter_map(|full| full.strip_prefix(PREFIX))
        .filter_map(|name| {
            plan_of(root, name)
                .filter(|plan| !plan.removed)
                .map(|plan| (name.to_string(), plan.jobs))
        })
        .collect())
}

/// Each job of a plan, not removed, whose hash `given` is, whole or a prefix of `SHORTEST` hex digits or more, with the
/// plan that holds it: none where `given` is no such word.
fn jobs_fitting(root: &str, given: &str) -> Result<Vec<(PlanJob, String)>, String> {
    let mut fitting: Vec<(PlanJob, String)> = Vec::new();
    if given.len() < SHORTEST
        || !given
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Ok(fitting);
    }
    for (plan, jobs) in live_plans(root)? {
        for job in jobs {
            if job.hash.starts_with(given) && !fitting.iter().any(|(other, _)| other.hash == job.hash) {
                fitting.push((job, plan.clone()));
            }
        }
    }
    Ok(fitting)
}

/// The job of a plan, not removed, whose hash `given` is (#573, #655): whole, or a prefix of `SHORTEST` hex digits or
/// more that one job alone has, as git takes an abbreviated hash. A job is named by its hash alone. `Ok(None)` where no
/// job of a plan has it; `Err` where a prefix fits two jobs or more, each named by its first `SHOWN` hex digits. With
/// the job, the plan that holds it and its text.
pub(crate) fn job_by_hash(root: &str, given: &str) -> Result<Option<(PlanJob, String, Vec<u8>)>, String> {
    let mut fitting = jobs_fitting(root, given)?;
    match fitting.len() {
        0 => Ok(None),
        1 => {
            let (job, plan) = fitting.remove(0);
            let text = git(root, &["cat-file", "blob", &job.hash], None)?;
            Ok(Some((job, plan, text)))
        }
        many => Err(format!(
            "{} is a prefix of {} jobs: {}. Give more of the hash",
            given,
            many,
            fitting
                .iter()
                .map(|(job, _)| job.shown())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The hash of each job of the plan of `name`, in its order: the hashes a stamp and the tag of an acceptance name
/// (#235, #236). None where there is no plan of the name, or it is removed.
pub(crate) fn source_hashes(root: &str, name: &str) -> Vec<String> {
    match plan_of(root, name) {
        Some(plan) if !plan.removed => plan.hashes(),
        _ => Vec::new(),
    }
}

/// The hash of each job of the plan that the commit `commit` holds, in its order: none where it holds no plan, or a
/// removed one. Read by the commit's id, so that what `stamps::read` walked is what is read (the review of #328).
pub(crate) fn source_hashes_at(root: &str, commit: &str) -> Vec<String> {
    if is_removed(root, commit) {
        return Vec::new();
    }
    match read_at(root, commit, Path::new("")) {
        Ok(Some((_, _, jobs))) => jobs.into_iter().map(|job| job.hash).collect(),
        _ => Vec::new(),
    }
}

/// Where the commit `tip` holds the marker of a plan removed: the commit that removed it, its short id, and the hash
/// of each job of the plan the commit before held (#329). The commit is found by following the first parents while
/// they hold the marker. `None` where `tip` is not removed, or no such commit is found.
pub(crate) fn removed_plan(root: &str, tip: &str) -> Option<(String, String, Vec<String>)> {
    let mut at = tip.to_string();
    for _ in 0..crate::stamps::MOST {
        if !is_removed(root, &at) {
            return None;
        }
        let parent = git_line(root, &["rev-parse", "--verify", "-q", &format!("{}^", at)], None).ok()?;
        if !is_removed(root, &parent) {
            let short = git_line(root, &["rev-parse", "--short", &at], None).ok()?;
            return Some((at, short, source_hashes_at(root, &parent)));
        }
        at = parent;
    }
    None
}

/// The editor git would use: `GIT_EDITOR`, `core.editor`, `VISUAL`, `EDITOR`, then git's own default, as `git var
/// GIT_EDITOR` gives it. `Err` says why there is none.
pub(crate) fn editor(root: &str) -> Result<String, String> {
    match Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["var", "GIT_EDITOR"])
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(run) if run.status.success() => Ok(String::from_utf8_lossy(&run.stdout).trim_end_matches('\n').to_string()),
        Ok(run) => {
            let said = String::from_utf8_lossy(&run.stderr)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            Err(format!("git var GIT_EDITOR gives no editor: {}", said))
        }
        Err(error) => Err(format!("git could not be run: {}", error)),
    }
}

/// Runs `editor` on the file `path`, as git runs it: by the shell, with the file as its argument, in `root`. `Err` says
/// how it ended where that was not with 0.
pub(crate) fn run_editor(root: &str, editor: &str, path: &Path) -> Result<(), String> {
    let ran = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("{} \"$@\"", editor))
        .arg(editor)
        .arg(path)
        .current_dir(root)
        .status();
    match ran {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!(
            "the editor ended with {}",
            status
                .code()
                .map_or_else(|| "a signal".to_string(), |code| code.to_string())
        )),
        Err(error) => Err(format!("the editor could not be run: {}", error)),
    }
}

/// The entries of a tree, each as `mktree` reads it, but those named in `leave`.
pub(crate) fn entries(root: &str, tree: &str, leave: &[&str]) -> Result<Vec<String>, String> {
    let listed = git(root, &["ls-tree", "-z", tree], None)?;
    let mut kept = Vec::new();
    for entry in listed.split(|byte| *byte == 0).filter(|entry| !entry.is_empty()) {
        let entry = String::from_utf8(entry.to_vec())
            .map_err(|_| format!("the tree {} holds a name that is not UTF-8 text", tree))?;
        let name = entry.split_once('\t').map(|(_, name)| name).unwrap_or("");
        if !leave.contains(&name) {
            kept.push(entry);
        }
    }
    Ok(kept)
}

/// Makes a tree of entries, as `ls-tree -z` gives them.
pub(crate) fn mktree(root: &str, entries: &[String]) -> Result<String, String> {
    let mut input = Vec::new();
    for entry in entries {
        input.extend_from_slice(entry.as_bytes());
        input.push(0);
    }
    git_line(root, &["mktree", "-z"], Some(&input))
}

/// What a commit of `wb plan` is, as `signers::signing_ready` says it.
const PLAN_SIGNED: &str = "a commit of wb plan is signed by a key with the role accept";

/// How a commit on a plan's ref is signed (#327): by the key git signs with, which the list of the default branch holds
/// with `accept`, for this identity.
pub(crate) struct Signing {
    pub list: crate::signers::List,
    identity: String,
}

/// What a commit on a plan's ref is signed with, worked out before anything is written (#327), as a stamp's is (#236):
/// git must sign with an SSH key that `.watchbill/signers` of the default branch holds with `accept`. A list that is
/// missing (#323) or cannot be read is refused. `Err` says why, and names the setting, the key, or how to add one.
pub(crate) fn signing(root: &str) -> Result<Signing, String> {
    use crate::signers::{self, Keys};
    match signers::load(root) {
        keys @ Keys::Missing(_) => Err(signers::missing(&keys, "accept").unwrap_or_default()),
        Keys::Fault(why) => Err(format!("{}, so no commit of wb plan would count", why)),
        Keys::List(list) => {
            signers::signing_ready(root, PLAN_SIGNED)?;
            let identity = signers::signer_for(root, &list, "accept")?;
            Ok(Signing { list, identity })
        }
    }
}

/// The words of what is written that say how the commit is signed.
pub(crate) fn signed_line(signing: &Signing) -> String {
    format!(
        "signed by {}, with the role accept in {}",
        crate::issue::shown(&signing.identity),
        crate::signers::PATH
    )
}

/// Makes the signed commit of `tree` after `parent`, and checks it against the list it was signed for.
fn commit(
    root: &str,
    tree: &str,
    parent: Option<&str>,
    message: &str,
    list: &crate::signers::List,
) -> Result<String, String> {
    use crate::signers::{self, Verdict};
    let mut args = vec!["commit-tree", "-S", tree];
    if let Some(parent) = parent {
        args.push("-p");
        args.push(parent);
    }
    let args = signers::signing_args(root, &args);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let made = git_line(root, &args, Some(message.as_bytes()))?;
    let raw = signers::git(root, &["cat-file", "commit", &made], None)?;
    match signers::verify_commit(&raw, "accept", list) {
        Ok(Verdict::Good(_)) => Ok(made),
        Ok(Verdict::Unsigned) => Err(format!("git made the commit {} unsigned", made)),
        Ok(_) => Err(format!(
            "the commit {} does not check against {} of {}",
            made,
            signers::PATH,
            list.on
        )),
        Err(why) => Err(format!(
            "the signature of the commit {} could not be checked: {}",
            made, why
        )),
    }
}

/// Where the plan's ref of `name` is there and not as `wb` writes it (#327), why: nothing is written on it then.
fn ref_fault(root: &str, name: &str) -> Result<(), String> {
    match crate::stamps::not_as_written(root, name) {
        Ok(None) => Ok(()),
        Ok(Some(why)) | Err(why) => Err(why),
    }
}

/// The tree of a plan's commit that holds the jobs `jobs` (#521): the tree of `base`, where there is one, with `jobs/` in
/// place of what it held under that name and the marker of a removal left out, so that what a stamp put in stays. The
/// text of each job must be in this repository.
fn plan_tree(root: &str, base: Option<&str>, jobs: &[String]) -> Result<String, String> {
    let mut top = match base {
        Some(commit) => entries(root, &format!("{}^{{tree}}", commit), &[FILE, JOBS, REMOVED])?,
        None => Vec::new(),
    };
    let mut texts = Vec::new();
    for hash in jobs {
        if git(root, &["cat-file", "-e", &format!("{}^{{blob}}", hash)], None).is_err() {
            return Err(format!(
                "the text of the job {} is not in this repository",
                hash.chars().take(SHOWN).collect::<String>()
            ));
        }
        texts.push(format!("100644 blob {}\t{}", hash, hash));
    }
    if !texts.is_empty() {
        top.push(format!("040000 tree {}\t{}", mktree(root, &texts)?, JOBS));
    }
    mktree(root, &top)
}

/// Writes one intake to each of `added`, in its order (#521), each a signed commit after the one before: after `base`,
/// the plan's hash and its tip, where the plan is there; else the first is the plan's first commit, with no parent, and
/// holds `name` as its trailer `Name:` where there is one. `held` are the plan's jobs before. The plan's hash and the
/// last commit.
fn write_intakes(
    root: &str,
    base: Option<(&str, &str)>,
    name: Option<&str>,
    held: &[String],
    added: &[(String, Took)],
    list: &crate::signers::List,
) -> Result<(String, String), String> {
    let mut plan = base.map(|(plan, _)| plan.to_string());
    let mut tip = base.map(|(_, tip)| tip.to_string());
    let mut jobs: Vec<String> = held.to_vec();
    for (hash, took) in added {
        if !jobs.contains(hash) {
            jobs.push(hash.clone());
        }
        let message = intake_message(plan.as_deref(), name.filter(|_| plan.is_none()), hash, took);
        let tree = plan_tree(root, tip.as_deref(), &jobs)?;
        let made = commit(root, &tree, tip.as_deref(), &message, list)?;
        plan.get_or_insert_with(|| made.clone());
        tip = Some(made);
    }
    match (plan, tip) {
        (Some(plan), Some(tip)) => Ok((plan, tip)),
        _ => Err("there is no job to take in".to_string()),
    }
}

/// The plan that `wb plan -b <name>` takes into (#521): the one whose first commit holds `name`, with its hash, or none
/// where no plan's first commit holds it. `Err` says why it is refused: the name is the ref of a plan of the old form,
/// the plan of the name was removed, its ref is not as `wb` writes it, or two plans or more hold the name.
fn plan_named(root: &str, name: &str) -> Result<Option<(String, Plan)>, String> {
    if let Some(why) = old_form(root, name) {
        return Err(why);
    }
    // A ref named by the name, as the ref of an issue is (#282), makes its branch from the same word (WB-JOB-284).
    let full = format!("{}{}", PREFIX, name);
    if ref_fits(root, name) && git(root, &["rev-parse", "--verify", "-q", &full], None).is_ok() {
        return Err(format!(
            "{} is there, as the ref of an issue is, and a plan named {} would make its branch, and its word at the tracker, from the same word: name the plan otherwise",
            crate::issue::shown(&full),
            crate::issue::shown(name)
        ));
    }
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None)?;
    let mut named: Vec<(String, Plan)> = listed
        .lines()
        .filter_map(|full| full.strip_prefix(PREFIX))
        .filter(|hash| is_hash(hash))
        .filter_map(|hash| plan_of(root, hash).map(|plan| (hash.to_string(), plan)))
        .filter(|(_, plan)| plan.name.as_deref() == Some(name))
        .collect();
    match named.len() {
        0 => Ok(None),
        1 => {
            let (hash, plan) = named.remove(0);
            if plan.removed {
                return Err(format!(
                    "the plan {} of the name {} was removed (commit {}), and its name stays taken: name the plan otherwise",
                    shown(&hash),
                    crate::issue::shown(name),
                    plan.commit
                ));
            }
            ref_fault(root, &hash)?;
            Ok(Some((hash, plan)))
        }
        many => Err(format!(
            "the first commits of {} plans name {}: {}. wb plan -b takes a text into the one plan of a name: a person removes the other with wb plan remove <hash>, or names the plan otherwise",
            many,
            crate::issue::shown(name),
            named
                .iter()
                .map(|(hash, _)| shown(hash))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The person's git identity, as `<name> <email>`.
fn person(root: &str) -> Result<String, String> {
    let value = |key: &str| -> Result<String, String> {
        let value = git_line(root, &["config", key], None).unwrap_or_default();
        let value = value.trim();
        if value.is_empty() {
            return Err(format!(
                "git has no {} for this repository. Set it with `git config {} <value>`",
                key, key
            ));
        }
        if value.chars().any(|c| c.is_control()) || value.contains(['<', '>']) {
            return Err(format!("the {} of git holds a control character, '<' or '>'", key));
        }
        Ok(value.to_string())
    };
    Ok(format!("{} <{}>", value("user.name")?, value("user.email")?))
}

/// The time now, as `wb` writes it. A false time is worse than none.
fn now() -> Result<String, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| crate::prompt::utc(time.as_secs()))
        .map_err(|_| "the clock of this machine reads before 1970 or cannot be read".to_string())
}

/// Why a name given with `--name` cannot be a plan's, if it cannot.
fn name_fault(root: &str, name: &str) -> Option<String> {
    name_fault_of(name).or_else(|| {
        (!ref_fits(root, name)).then(|| {
            format!(
                "'{}' is not the name of a plan: a plan is named by letters, digits, '.', '_' and '-', at most 64 of them, and not by a name that starts with '.', as its branch is made from it",
                crate::issue::shown(name)
            )
        })
    })
}

/// Why `name` cannot be a plan's, by its words alone, if it cannot.
fn name_fault_of(name: &str) -> Option<String> {
    if RESERVED.contains(&name) {
        return Some(format!(
            "a plan is not named {}: it is a subcommand of wb plan ({})",
            name,
            RESERVED.join(", ")
        ));
    }
    if name.len() >= SHORTEST && name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Some(format!(
            "the name '{}' is {} hex digits and nothing else, and would read as the hash of a plan: a name holds a letter past f, or fewer than {} hex digits",
            crate::issue::shown(name),
            name.len(),
            SHORTEST
        ));
    }
    if !crate::issue::is_name(name) {
        return Some(format!(
            "'{}' is not the name of a plan: a plan is named by letters, digits, '.', '_' and '-', at most 64 of them, and not by a name that starts with '.', as its branch is made from it",
            crate::issue::shown(name)
        ));
    }
    None
}

/// What `wb plan -b <plan>` with a text was given (#520): the plan's name, the text and what is said of it.
pub struct Intake {
    pub name: String,
    pub text: take::Text,
    pub source: Option<String>,
    pub level: Option<String>,
    /// `--hash-only`, refused by name.
    pub hash_only: bool,
    /// `-v`: the hash of the job taken in is said (WB-JOB-304). `-q` leaves it out again, as `wb doctor -v -q` does its lines.
    pub verbose: bool,
}

/// The first line of the message of a commit of `wb plan` that adds to a plan, and of an intake.
pub(crate) const ADDS: &str = "plan add ";

/// The trailers of an intake's message (#520): its source, its level and, for `--from`, its adapter and number.
const SOURCE: &str = "Source";
const LEVEL: &str = "Level";
const FROM: &str = "From";

/// What an intake took in, as its trailers say it: the source (`none` where none was given), the level, and for
/// `--from` the adapter and the number.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Took {
    source: String,
    level: String,
    from: Option<String>,
}

/// The message of an intake of the job `hash` (#520, #521): the first line, `plan add <plan>` with the plan's whole hash,
/// or `plan add new` for the plan's first commit (`plan` none), which cannot hold its own hash; the job; and the trailers:
/// `Name:` of the first commit where `-b` gave a name, `Source:`, `Level:` and, for `--from`, `From:`, which holds the
/// adapter and the number once (`Source: none`).
fn intake_message(plan: Option<&str>, name: Option<&str>, hash: &str, took: &Took) -> String {
    let mut message = match plan {
        Some(plan) => format!("{}{}\n\njob {}\n\n", ADDS, plan, hash),
        None => format!("{}\n\njob {}\n\n", FIRST, hash),
    };
    if let (None, Some(name)) = (plan, name) {
        message.push_str(&format!("{}: {}\n", NAME, name));
    }
    message.push_str(&format!("{}: {}\n{}: {}\n", SOURCE, took.source, LEVEL, took.level));
    if let Some(from) = &took.from {
        message.push_str(&format!("{}: {}\n", FROM, from));
    }
    message
}

/// `wb plan -b <name>` with a text (#520, #521) in the repository at `root`, with a relative `-F` read from `folder` and
/// the organisation's file at `organisation`: takes the text in as a job of the plan whose first commit holds the name,
/// by an intake, one signed commit on its ref with the trailers `Source:`, `Level:` and, for `--from`, `From:`. Where no
/// plan's first commit holds the name, the intake opens a plan: it is the plan's first commit, with no parent and the
/// trailer `Name:`, and the plan's ref is named by its hash. The same text again, from another source or at another
/// level, is a second intake of the same job: the plan's jobs stay, and the job's level is the most restrictive of its
/// intakes; from the same source at the same level it writes nothing. It says first what it writes, and starts and pushes
/// nothing. The hash of the job taken in is said only with `-v`; the line of what was written names the plan (#766).
/// Where nothing is taken in, as the job is there already or is one of another plan, the line that says so names the job
/// by its hash. 0 when it is taken in or nothing changes, 1 when it is refused, 2 where `--from` has no adapter.
pub fn intake(
    root: &str,
    folder: &Path,
    organisation: &Path,
    given: &Intake,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    const COMMAND: &str = "wb plan";
    let limit = |err: &mut dyn Write, why: &str| {
        crate::refusal::limit(
            err,
            COMMAND,
            format_args!("{}. Nothing written.", why.trim_end_matches('.')),
        )
    };
    let name = &given.name;
    let verbose = given.verbose && !crate::refusal::quiet();
    let reading = take::Given {
        text: &given.text,
        source: given.source.as_deref(),
        level: given.level.as_deref(),
        hash_only: given.hash_only,
        verbose,
    };
    let fault = || name_fault(root, name);
    let mut detail = Vec::new();
    let taken = match take::take(COMMAND, root, folder, organisation, &reading, &fault, &mut detail, err) {
        Ok(taken) => taken,
        Err(code) => return code,
    };
    // Every commit is signed, and the plan's ref is read only where it is as `wb` writes it (#327).
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, &why),
    };
    let plan = match plan_named(root, name) {
        Ok(plan) => plan,
        Err(why) => return limit(err, &why),
    };
    // A job is in one plan at a time: the text of a job of another plan, or of a ref not as `wb` writes it, is refused.
    let hash = taken.hash.clone();
    let planned = match live_plans(root) {
        Ok(planned) => planned,
        Err(why) => return limit(err, &why),
    };
    let this = plan.as_ref().map(|(hash, _)| hash.as_str());
    // Each case says only its own step: a plan is removed by `wb plan remove`, and a ref not as `wb` writes it is named
    // by `wb status`, which says what is wrong with it.
    let shown_hash = hash.chars().take(SHOWN).collect::<String>();
    let elsewhere = planned
        .iter()
        .find(|(other, jobs)| Some(other.as_str()) != this && jobs.iter().any(|job| job.hash == hash))
        .map(|(other, _)| {
            format!(
                "the text is the job {} of the plan {}, and a job is in one plan at a time: wb plan remove {} removes that plan",
                shown_hash,
                shown(other),
                shown(other)
            )
        })
        .or_else(|| {
            let full = this.map(|this| format!("{}{}", PREFIX, this));
            not_plans(root)
                .into_iter()
                .find(|(other, _, jobs)| Some(other) != full.as_ref() && jobs.contains(&hash))
                .map(|(other, _, _)| {
                    format!(
                        "the text is the job {} of the ref {}, which is not as wb writes it, and a job is in one plan at a time: wb status says what is wrong with that ref",
                        shown_hash, other
                    )
                })
        });
    if let Some(why) = elsewhere {
        return limit(err, &why);
    }
    let took = Took {
        source: if taken.from.is_some() {
            "none".to_string()
        } else {
            taken.source.clone().unwrap_or_else(|| "none".to_string())
        },
        level: taken.level.clone(),
        from: taken.from.clone(),
    };
    let rank = |level: &str| taken.organisation.rank(level).unwrap_or(usize::MAX);
    let held = plan
        .as_ref()
        .and_then(|(_, plan)| plan.jobs.iter().find(|job| job.hash == hash));
    // A second intake of a job of the plan: the job as it is after it.
    let again = match held {
        Some(job) if job.intakes.contains(&took) => {
            if given.verbose {
                let _ = out.write_all(&detail);
            }
            crate::refusal::inform(
                out,
                format_args!(
                    "{}: the text is the job {} of the plan {} already, taken in from {} at the level {}. Nothing to do. Nothing written.",
                    COMMAND,
                    job.shown(),
                    shown(this.unwrap_or_default()),
                    crate::issue::shown(took.from.as_deref().unwrap_or(&took.source)),
                    crate::issue::shown(&took.level)
                ),
            );
            return 0;
        }
        Some(job) => {
            let mut intakes = job.intakes.clone();
            intakes.push(took.clone());
            Some((job.shown(), level_of(&intakes, &rank)))
        }
        None => None,
    };
    let from = crate::issue::shown(took.from.as_deref().unwrap_or(&took.source));
    let plan_said = this.map_or_else(|| "<the hash of its first commit>".to_string(), shown);
    let said = &mut detail;
    match &again {
        Some((job, level)) => {
            let _ = writeln!(
                said,
                "{}: the text is {} of the plan {} already: a second intake of it, from {} at the level {}. The plan's jobs stay as they are; the job's level is {}, the most restrictive of its intakes.",
                COMMAND,
                if verbose {
                    format!("the job {}", job)
                } else {
                    "a job".to_string()
                },
                plan_said,
                from,
                crate::issue::shown(&took.level),
                crate::issue::shown(level)
            );
        }
        None => {
            let _ = writeln!(
                said,
                "{}: {}, of the job:",
                COMMAND,
                match this {
                    Some(this) => format!("adds to the plan {}", shown(this)),
                    None => format!("makes a plan of the name {}", crate::issue::shown(name)),
                }
            );
            let _ = if verbose {
                writeln!(said, "  {}  -  from {}", shown_hash, from)
            } else {
                writeln!(said, "  a text of {} bytes  -  from {}", taken.bytes.len(), from)
            };
        }
    }
    // The job's hash is no word for a plan, so it is said only where it is asked for (WB-JOB-304).
    let hash_said = if verbose {
        hash.as_str()
    } else {
        "<the hash of the text>"
    };
    let message = intake_message(this, Some(name), hash_said, &took);
    let _ = writeln!(said, "It writes:");
    if verbose {
        let _ = writeln!(said, "  the blob {} of the text", hash);
    } else {
        let _ = writeln!(said, "  the blob of the text");
    }
    let _ = writeln!(said, "  a tree of the text of each job of the plan, under {}/", JOBS);
    match &plan {
        Some((_, plan)) => {
            let _ = writeln!(
                said,
                "  a commit after {}, {}, with the message:",
                plan.commit,
                signed_line(&signing)
            );
        }
        None => {
            let _ = writeln!(
                said,
                "  a commit, the first of the plan, with no parent, {}, with the message:",
                signed_line(&signing)
            );
        }
    }
    for line in message.lines() {
        let _ = writeln!(said, "    {}", line);
    }
    match this {
        Some(this) => {
            let _ = writeln!(said, "  the ref {}{} moved to it", PREFIX, this);
        }
        None => {
            let _ = writeln!(
                said,
                "  the ref {}<the hash of the commit> made at it: the plan is named by its first commit",
                PREFIX
            );
        }
    }
    let _ = writeln!(said, "  that ref pushed to origin, with no force");
    let _ = writeln!(
        said,
        "It starts nothing: wb start planner {} starts the planner.",
        crate::issue::shown(name)
    );
    // Said first with `-v` alone (#733); without it, the one line of what was written says it.
    if given.verbose {
        let _ = out.write_all(&detail);
    }
    crate::interrupt::writing();
    let failed = |err: &mut dyn Write, why: String| {
        crate::refusal::limit(err, COMMAND, format_args!("{}. No ref is written.", why))
    };
    match git_line(
        root,
        &["hash-object", "-t", "blob", "-w", "--stdin"],
        Some(&taken.bytes),
    ) {
        Ok(written) if written == hash => {}
        Ok(written) => return failed(err, format!("git wrote the text as {}, not {}", written, hash)),
        Err(why) => return failed(err, why),
    }
    let held: Vec<String> = plan.as_ref().map(|(_, plan)| plan.hashes()).unwrap_or_default();
    let tip = plan.as_ref().map(|(_, plan)| plan.commit.clone());
    let written = write_intakes(
        root,
        plan.as_ref().map(|(hash, plan)| (hash.as_str(), plan.commit.as_str())),
        Some(name),
        &held,
        &[(hash.clone(), took)],
        &signing.list,
    );
    let (made, last) = match written {
        Ok(written) => written,
        Err(why) => return failed(err, why),
    };
    let full = format!("{}{}", PREFIX, made);
    // The one line of what was written (WB-CMD-419): the plan with its jobs as they are now, and this intake's source.
    let jobs = held.len() + usize::from(again.is_none());
    let wrote = format!(
        "plan {} ({}): {} job{}{}{}",
        crate::issue::shown(name),
        shown(&made),
        jobs,
        if jobs == 1 { "" } else { "s" },
        if from == "none" {
            String::new()
        } else {
            format!(", from {}", from)
        },
        if again.is_some() { ", already a job of it" } else { "" }
    );
    let wrote = if given.verbose {
        Said::Whole(format!(
            "Wrote {}: {} commit {}, of the plan {} ({}).",
            full,
            if tip.is_some() { "moved to" } else { "made at" },
            last,
            crate::issue::shown(name),
            shown(&made)
        ))
    } else {
        Said::Short(wrote)
    };
    let code = push_plan(
        COMMAND,
        root,
        &full,
        &last,
        tip.as_deref(),
        &wrote,
        ("The intake holds", "The intake is not written"),
        out,
        err,
    );
    if code == 0 {
        crate::refusal::inform(
            out,
            format_args!("  (use \"wb start planner {}\" to plan it)", typed(root, &made)),
        );
    }
    code
}

/// Why the work of the plan of `name` has started, if it has: its branch, local or at `origin`, holds a commit that the
/// default branch does not, or this machine keeps a view of it with work not taken back (`state`). Each reason, or `Err`
/// where it cannot be told.
pub(crate) fn work_started(root: &str, name: &str, state: Option<&Path>) -> Result<Vec<String>, String> {
    let pattern = crate::prompt::pattern_of(root, "branch")
        .map_err(|why| why.to_string())?
        .unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string());
    let Some(default) = crate::status::default_branch(root) else {
        return Err("no default branch was found, so whether work on the plan is not done cannot be told".to_string());
    };
    let flow = crate::status::in_flow(root, &default, &pattern)?;
    let word = branch_word(root, name);
    let mut holding: Vec<String> = flow
        .iter()
        .filter_map(|full| {
            full.strip_prefix("refs/heads/")
                .or_else(|| full.strip_prefix("refs/remotes/origin/"))
                .map(|branch| (full, branch))
        })
        .filter(|(_, branch)| crate::issue::is_name(&word) && crate::status::is_of(&pattern, &word, branch))
        .map(|(full, _)| format!("the branch {} holds work that {} does not", full, default))
        .collect();
    if let Some(state) = state {
        let kept = crate::clean::count(root, state, name);
        if kept > 0 {
            holding.push(format!(
                "this machine keeps {} view{} of it with work not taken back",
                kept,
                if kept == 1 { "" } else { "s" }
            ));
        }
    }
    Ok(holding)
}

// ---- `wb plan list`, `show`, `edit` and `remove` (#290) ----

/// What is said of a word that names no plan, `word` as it is shown, with `of`, what the word is to a plan, where it is
/// something: `a job` (#766) or `the branch` (#818), and the plan.
fn no_plan_said(word: &str, of: Option<(&str, &str)>) -> String {
    format!(
        "there is no plan {}{}. wb plan list lists the plans",
        word,
        of.map(|(what, plan)| format!("; it is {} of plan {}", what, plan))
            .unwrap_or_default()
    )
}

/// Why `wb start` refuses `word`, as `resolve` gave it back, as no plan (WB-BUILD-464): no ref under `PREFIX` is named
/// by it. Where it is the hash of one job of a plan not removed, whole or a prefix of `SHORTEST` hex digits or more, the
/// plan is named as `wb plan list` prints it (WB-BUILD-465). `Ok(None)` where the ref is there, of a removed plan and of
/// an issue too; `Err`, with what git said, where git fails to list the refs. A loose ref that git passes over as broken
/// is not listed, so it reads as a plan that is not there, as it does for `wb plan show`; the start is refused either
/// way. A branch with no ref makes no plan here, as it does for `no_plan`.
pub(crate) fn no_plan_to_start(root: &str, word: &str) -> Result<Option<String>, String> {
    if listing(root)?.refs.iter().any(|name| name == word) {
        return Ok(None);
    }
    let holder = match jobs_fitting(root, word)?.as_slice() {
        [(_, plan)] => Some(shown(&word_for(root, plan))),
        _ => None,
    };
    Ok(Some(no_plan_said(
        &shown(word),
        holder.as_deref().map(|plan| ("a job", plan)),
    )))
}

/// The plan of `name` that is there and not removed, or the refusal that names `wb plan list`.
fn live_plan(root: &str, name: &str, command: &str, err: &mut dyn Write) -> Result<Plan, i32> {
    match plan_of(root, name) {
        Some(plan) if !plan.removed => Ok(plan),
        Some(plan) => Err(crate::refusal::limit(
            err,
            command,
            format_args!(
                "the plan {} was removed (commit {}). wb plan list lists the plans. Nothing written.",
                shown(name),
                plan.commit
            ),
        )),
        None => Err(crate::refusal::limit(
            err,
            command,
            format_args!("{}. Nothing written.", no_plan_said(&shown(name), None)),
        )),
    }
}

/// Why `word`, as `resolve` gives it back, is refused by `wb answer` and `wb accept` where it is no plan (#818): it has
/// neither a ref nor a branch (`status::is_plan_here`). Where it is the branch of a plan, the plan is named. `None`
/// where it is a plan.
pub(crate) fn no_plan(root: &str, word: &str) -> Option<String> {
    // Its ref alone first: a plan with one needs no pattern to be told.
    if crate::status::is_plan_here(root, word, "", &[]) {
        return None;
    }
    let pattern = match crate::prompt::pattern_of(root, "branch") {
        Ok(pattern) => pattern.unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string()),
        Err(why) => {
            return Some(format!(
                "{}. Nothing written.",
                crate::issue::from_root(root, &why.to_string())
            ));
        }
    };
    let all = crate::status::branches(root);
    if crate::status::is_plan_here(root, word, &pattern, &all) {
        return None;
    }
    let of = plan_of_branch(root, word, &pattern, &all).map(|plan| shown(&word_for(root, &plan)));
    Some(format!(
        "{}. Nothing written.",
        no_plan_said(
            &crate::issue::shown(word),
            of.as_deref().map(|plan| ("the branch", plan))
        )
    ))
}

/// The plan, not removed, whose branch `name` is by `pattern` (#818): the pattern filled with its word, there or not,
/// before a longer branch, which must be one of `all`. `None` where more than one plan is left: `wb` does not choose.
fn plan_of_branch(root: &str, name: &str, pattern: &str, all: &[crate::status::Branch]) -> Option<String> {
    let there = all.iter().any(|branch| branch.name == name);
    let (exact, longer): (Vec<_>, Vec<_>) = live_names(root)
        .into_iter()
        .map(|plan| (branch_word(root, &plan), plan))
        .filter(|(word, _)| crate::status::is_of(pattern, word, name))
        .partition(|(word, _)| pattern.replace(crate::issue::PLAN_WORD, word) == name);
    let found = if exact.is_empty() && there { longer } else { exact };
    match found.as_slice() {
        [(_, plan)] => Some(plan.clone()),
        _ => None,
    }
}

/// Whether a text is a time as `wb` writes it: `2026-11-24T10:00:00Z`, which sorts as the time does.
fn is_time(time: &str) -> bool {
    let bytes = time.as_bytes();
    bytes.len() == 20
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            10 => *byte == b'T',
            13 | 16 => *byte == b':',
            19 => *byte == b'Z',
            _ => byte.is_ascii_digit(),
        })
}

/// The value of the line `<key>: ` of a text.
fn line_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.trim_end_matches('\r').strip_prefix(&format!("{}: ", key)))
}

/// Whether one of the whole comments `bodies` is a `[stamp] planner` whose time is the same as or later than the
/// acceptance's, `accepted`: the stamp is written as the round starts, so a round of the same second ends after it.
/// A time that cannot be read counts as after. A stamp that a `[revert]` took back counts for nothing, as in the
/// first lines that `wb status` reads (`starter::counted`).
pub(crate) fn planner_after(bodies: &[String], accepted: &str) -> bool {
    let firsts: Vec<&str> = bodies
        .iter()
        .map(|body| body.split('\n').next().unwrap_or("").trim_end_matches('\r'))
        .collect();
    // One line for each body: a first line is never empty in the text that is read, so the lines stay in step.
    let marked: Vec<String> = firsts
        .iter()
        .map(|first| {
            if first.is_empty() {
                " ".to_string()
            } else {
                first.to_string()
            }
        })
        .collect();
    let gone = crate::starter::taken_back(&marked.join("\n"));
    bodies.iter().zip(&firsts).enumerate().any(|(at, (body, first))| {
        let is_planner = first
            .strip_prefix("[stamp] planner round ")
            .is_some_and(|round| !round.is_empty() && round.chars().all(|c| c.is_ascii_digit()));
        is_planner
            && !gone.get(at).copied().unwrap_or(false)
            && line_of(body, "time").is_none_or(|time| !is_time(time) || !is_time(accepted) || time >= accepted)
    })
}

/// Whether a planner round voids the acceptance written at `accepted` (#290): the stamp commits on the plan's ref of
/// `issue` that count (#236) hold a `[stamp] planner`, not taken back, that is not before it. A `[stamp]` comment is
/// never read.
pub(crate) fn planned_again(root: &str, issue: &str, accepted: &str) -> Result<bool, String> {
    let ledger = crate::stamps::read(root, issue)?;
    // Where the ref is not as `wb` writes it, a planner round on it cannot be told: the acceptance counts as void, and
    // the line that names the commit is why (the review of #328).
    if let Some(why) = ledger.broken {
        return Err(why);
    }
    Ok(planner_after(&ledger.bodies(), accepted))
}

/// The time an acceptance was written, from the text of `.accepted`.
pub(crate) fn accepted_time(accepted: &str) -> String {
    line_of(accepted, "time").unwrap_or("").to_string()
}

/// `wb plan list` in the repository at `root`: each plan not removed once, one to a line, and nothing else: by its name
/// where its first commit holds one that names it alone (`word_for`, WB-JOB-294), else by its first 12 hex digits.
pub fn list(root: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // The names of the plans are read once for the list, not once a plan.
    held_for_run(true);
    let said = list_held(root, out, err);
    held_for_run(false);
    said
}

/// `wb plan list`, with the names of the plans held (`list`).
fn list_held(root: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let listed = match git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None) {
        Ok(listed) => listed,
        Err(why) => return crate::refusal::limit(err, "wb plan list", format_args!("{}.", why)),
    };
    let mut names: Vec<String> = Vec::new();
    let mut passed: Vec<String> = Vec::new();
    for full in listed.lines() {
        let name = full.strip_prefix(PREFIX).unwrap_or(full);
        match plan_of(root, name) {
            Some(plan) if !plan.removed => names.push(shown(&word_for(root, name))),
            Some(_) => {
                // A tip that says removed is not believed on a ref that is not as `wb` writes it (#329).
                let unknown = match crate::stamps::not_as_written(root, name) {
                    Ok(None) => continue,
                    Ok(Some(why)) | Err(why) => why,
                };
                let _ = writeln!(
                    err,
                    "wb plan list: whether the plan {} is removed is unknown: {}.",
                    shown(name),
                    unknown
                );
            }
            None => passed.push(full.to_string()),
        }
    }
    names.sort();
    for name in &names {
        let _ = writeln!(out, "{}", name);
    }
    if !passed.is_empty() {
        let _ = writeln!(err, "wb plan list: passed over, as not plans: {}.", passed.join(", "));
    }
    0
}

/// The plan's file of a plan and its acceptance, from the root.
fn files_of(name: &str) -> (String, String) {
    (
        format!("{}/{}.yml", crate::issue::FOLDER, name),
        format!("{}/{}.accepted", crate::issue::FOLDER, name),
    )
}

/// Reads a plain file of the working tree, through the cap of a plan's file, or `None`.
fn plain(root: &str, path: &str) -> Option<Vec<u8>> {
    let full = Path::new(root).join(path);
    match std::fs::symlink_metadata(&full) {
        Ok(found) if found.is_file() => crate::bounded::read_plain(&full, crate::issue::MAX_BYTES).ok(),
        _ => None,
    }
}

/// The state of a plan (#365), as `wb plan show`, `wb status` and `wb accept` say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// No planner round has written its plan's file.
    NoFile,
    /// Its plan's file waits for a person's acceptance.
    Written,
    /// A job changed after its last planner round, or no planner round read the jobs: what is said in brackets.
    Stale(String),
    /// Accepted, by whom and when.
    Accepted(String, String),
    /// Not accepted, for the reason given: an acceptance that is there and does not hold, or a ref not as `wb` writes it.
    Void(String),
}

impl State {
    pub fn words(&self) -> String {
        match self {
            State::NoFile => "no file".to_string(),
            State::Written => "written".to_string(),
            State::Stale(why) => format!("stale ({})", why),
            State::Accepted(by, time) => format!(
                "accepted by {} at {}",
                crate::issue::shown(by),
                crate::issue::shown(time)
            ),
            State::Void(why) => format!("not accepted ({})", why),
        }
    }
}

/// The job that changed since the planner's last round read `read`, of the plan's jobs `now`: one added or put in a
/// place, else one taken out. `None` where they are the same, in the same order.
fn changed_job(read: &[String], now: &[PlanJob]) -> Option<String> {
    let hashes: Vec<&str> = now.iter().map(|job| job.hash.as_str()).collect();
    if read.iter().map(String::as_str).eq(hashes.iter().copied()) {
        return None;
    }
    if let Some(job) = now.iter().find(|job| !read.contains(&job.hash)) {
        return Some(job.shown());
    }
    read.iter()
        .find(|hash| !hashes.contains(&hash.as_str()))
        .map(|hash| hash.chars().take(SHOWN).collect())
        .or_else(|| now.first().map(PlanJob::shown))
}

/// The state of the plan `plan` of `name`, whose plan's file is `bytes` (none where it is not there) and whose
/// acceptance is `body`.
fn state_of(root: &str, name: &str, plan: &Plan, bytes: Option<&[u8]>, body: Option<&str>) -> Result<State, String> {
    state_of_with(root, name, plan, bytes, body, &crate::signers::load(root))
}

/// As `state_of`, with the plan's ref and the acceptance checked against `keys`, the list `signers::load` read in the
/// same run (#565).
fn state_of_with(
    root: &str,
    name: &str,
    plan: &Plan,
    bytes: Option<&[u8]>,
    body: Option<&str>,
    keys: &crate::signers::Keys,
) -> Result<State, String> {
    let ledger = crate::stamps::read_with(root, name, keys)?;
    if ledger.broken.is_some() {
        return Ok(State::Void(
            "nothing on the plan's ref counts, as the line above says".to_string(),
        ));
    }
    let Some(bytes) = bytes else {
        return Ok(State::NoFile);
    };
    // The plan's file holds where the last planner round read every job of the plan as it is now.
    match ledger.planner_jobs() {
        None => {
            let first = plan.jobs.first().map(PlanJob::shown).unwrap_or_default();
            return Ok(State::Stale(format!("no planner round has read {}", first)));
        }
        Some(read) => {
            if let Some(job) = changed_job(&read, &plan.jobs) {
                return Ok(State::Stale(format!("{} changed", job)));
            }
        }
    }
    let Some(body) = body else {
        return Ok(State::Written);
    };
    if line_of(body, "sha256") != Some(crate::manifest::hash_bytes(bytes).as_str()) {
        return Ok(State::Void("edited after the acceptance".to_string()));
    }
    let time = accepted_time(body);
    if planner_after(&ledger.bodies(), &time) {
        return Ok(State::Void("planned again after the acceptance".to_string()));
    }
    // The acceptance is its signed tag (#235), which names the jobs, and counts for nothing without
    // `.watchbill/signers` (#323).
    if let crate::signers::Signed::Void(why) = crate::signers::file_signed(root, keys, name, bytes, body) {
        return Ok(State::Void(why));
    }
    Ok(State::Accepted(line_of(body, "by").unwrap_or("").to_string(), time))
}

/// The names of the plans that are there and not removed, as their refs name them (#365): what `wb status` lists.
pub(crate) fn live_names(root: &str) -> Vec<String> {
    live_plans(root)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// `live_names` for the plan `name` alone, which reads no other plan (#671): its name, or nothing where it is no plan or
/// is removed. `Err` where git could not list its ref.
pub(crate) fn live_name(root: &str, name: &str) -> Result<Vec<String>, String> {
    let live = live_plans_at(root, &format!("{}{}", PREFIX, name))?;
    Ok(live.into_iter().map(|(name, _)| name).collect())
}

/// The state of the plan of `name` (#365), with its plan's file where `wb status` reads it: `None` where there is no
/// plan of the name, it is removed, or its state cannot be read.
pub(crate) fn state_for(root: &str, name: &str) -> Option<State> {
    let plan = plan_of(root, name).filter(|plan| !plan.removed)?;
    let (bytes, body) = file_on_ref(root, name);
    state_of(root, name, &plan, bytes.as_deref(), body.as_deref()).ok()
}

/// The plan's file of `name` and its acceptance, as the plan's ref holds them (#404), or none.
fn file_on_ref(root: &str, name: &str) -> (Option<Vec<u8>>, Option<String>) {
    match crate::issue::file_and_acceptance(root, name) {
        Some((bytes, body)) => (Some(bytes), body),
        None => (None, None),
    }
}

/// The state of the plan of `name` (#365), with its plan's file where `wb status` reads it, for `wb status <plan>`:
/// `None` where there is no plan of the name, or it is removed.
/// The keys are `keys`, the list `signers::load` read in the same run (#565).
pub(crate) fn state_said(root: &str, name: &str, keys: &crate::signers::Keys) -> Option<String> {
    let plan = plan_of(root, name).filter(|plan| !plan.removed)?;
    let (bytes, body) = file_on_ref(root, name);
    state_of_with(root, name, &plan, bytes.as_deref(), body.as_deref(), keys)
        .ok()
        .map(|state| state.words())
}

/// The newest job of the plan of `issue` whose text `issue_text` of `watchbill.yml` read, where it prints other text now
/// than when it was taken in (#240): the line that says so, or `None`. A job is one `issue_text` read where its source is
/// `<tracker> <number>`, as `wb plan -b --from` writes it, or the pattern filled, as a person who gives the text in a
/// file gives it with `--source`. The pattern is run as `wb plan -b --from` runs it, through the cap of a text file, and its text is hashed
/// as a blob; nothing is written, and nothing is taken in. `run` runs the pattern, with its key, its line filled and the
/// cap: `wb status` reads its standard error through it (#573).
pub(crate) fn changed_source(
    root: &str,
    issue: &str,
    run: &dyn Fn(&str, &str, u64) -> Result<Vec<u8>, String>,
) -> Result<Option<String>, String> {
    let Some(plan) = plan_of(root, issue).filter(|plan| !plan.removed) else {
        return Ok(None);
    };
    let Some(pattern) = crate::prompt::pattern_of(root, "issue_text").map_err(|why| why.to_string())? else {
        return Ok(None);
    };
    let tracker = crate::starter::settings(root)?.text(&[Part::from("tracker")]).ok();
    // The plan's name, as `-b` gave it, is what a person who piped the text in filled the pattern with (#521).
    let name = branch_word(root, issue);
    let read_by = |job: &PlanJob| -> Option<String> {
        if let Some((adapter, number)) = job.source.split_once(' ') {
            if Some(adapter) == tracker.as_deref() && crate::prompt::is_plain_name(number) {
                return Some(pattern.replace("{issue}", number));
            }
        }
        if crate::prompt::is_plain_name(&name) && job.source == pattern.replace("{issue}", &name) {
            return Some(job.source.clone());
        }
        None
    };
    let Some((job, filled)) = plan
        .jobs
        .iter()
        .rev()
        .find_map(|job| read_by(job).map(|filled| (job, filled)))
    else {
        return Ok(None);
    };
    let bytes = run("issue_text", &filled, crate::bounded::TEXT_CAP)?;
    let now = git_line(root, &["hash-object", "-t", "blob", "--stdin"], Some(&bytes))?;
    if now == job.hash {
        return Ok(None);
    }
    Ok(Some(format!(
        "job changed: `issue_text` prints other text now than the job {} of the plan {}, taken in on {}. wb status takes nothing in: `wb plan -b <plan> --from <adapter> <number>` takes the new text into a plan",
        job.hash.chars().take(SHOWN).collect::<String>(),
        shown(issue),
        job.time
    )))
}

/// `wb plan show <name>` in the repository at `root`: the plan's jobs, its plan's file and its state.
pub fn show(root: &str, name: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    const COMMAND: &str = "wb plan show";
    // It only reads (#254): every pattern is read from the file of `HEAD`.
    let _read_only = match crate::starter::read_only(root) {
        Err(not_read) if not_read.status == 2 => {
            let _ = writeln!(err, "{}: {}.", COMMAND, not_read.why);
            return 2;
        }
        Err(not_read) => return crate::refusal::limit(err, COMMAND, format_args!("{}.", not_read.why)),
        Ok((guard, differs)) => {
            if differs {
                let _ = writeln!(err, "{}", crate::starter::drift_line(COMMAND));
            }
            guard
        }
    };
    let name = match resolve(root, name) {
        Ok(name) => name,
        Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}.", why)),
    };
    let name = name.as_str();
    // A tip that says removed is not believed on a ref that is not as `wb` writes it (#329): the plan is unknown.
    if plan_of(root, name).is_some_and(|plan| plan.removed) {
        match crate::stamps::not_as_written(root, name) {
            Ok(None) => {}
            Ok(Some(why)) => {
                let _ = write!(
                    out,
                    "plan {}\n{}\nstate: unknown (whether the plan is removed cannot be told from a ref that is not as wb writes it)\n",
                    shown(name),
                    why
                );
                return 0;
            }
            Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}", why)),
        }
    }
    let plan = match live_plan(root, name, COMMAND, err) {
        Ok(plan) => plan,
        Err(code) => return code,
    };
    let esc = crate::issue::shown;
    let mut text = format!("plan {}\n", shown(name));
    for (at, job) in plan.jobs.iter().enumerate() {
        text.push_str(&format!(
            "job {}: {}  from {}  {}  level {}  by {}  {}\n",
            at + 1,
            job.hash,
            esc(&job.source),
            if job.kept { "kept" } else { "hash only" },
            esc(&job.level),
            esc(&job.by),
            esc(&job.time)
        ));
    }
    // Where the plan's ref is not as `wb` writes it, nothing on it counts (#327): said on one line.
    let broken = match crate::stamps::not_as_written(root, name) {
        Ok(broken) => broken,
        Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}", why)),
    };
    if let Some(why) = &broken {
        text.push_str(&format!("{}\n", why));
    }
    let (file, _) = files_of(name);
    // Where it lives: the plan's ref (#404), never a branch or the working tree.
    let full = crate::stamps::full(name);
    let (bytes, body) = match crate::issue::file_and_acceptance(root, name) {
        Some((bytes, body)) => {
            text.push_str(&format!("plan's file: {}, read from {}\n", file, esc(&full)));
            (Some(bytes), body)
        }
        None => {
            text.push_str(&format!("plan's file: {}, not on {}\n", file, esc(&full)));
            (None, None)
        }
    };
    if bytes
        .as_ref()
        .is_some_and(|bytes| bytes.len() as u64 > crate::issue::MAX_BYTES)
    {
        return crate::refusal::limit(
            err,
            COMMAND,
            format_args!("{} is larger than 1 MiB, and a plan's file is not", file),
        );
    }
    let state = match state_of(root, name, &plan, bytes.as_deref(), body.as_deref()) {
        Ok(state) => state,
        Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}", why)),
    };
    text.push_str(&format!("state: {}\n", state.words()));
    if let Some(bytes) = &bytes {
        text.push('\n');
        let file_text = String::from_utf8_lossy(bytes);
        for line in file_text.split_inclusive('\n') {
            let (body, end) = match line.strip_suffix('\n') {
                Some(body) => (body, "\n"),
                None => (line, ""),
            };
            if body.chars().any(|c| crate::issue::is_unsafe(c, true) && c != '\t') {
                text.push_str(&esc(body));
            } else {
                text.push_str(body);
            }
            text.push_str(end);
        }
    }
    let _ = out.write_all(text.as_bytes());
    0
}

/// `wb accept <plan> [--no-commit] [-v]` (#365): accepts what waits for a person. Of a plan of `wb plan`: its plan's file while
/// it is `written`, the work once the plan is accepted and the work is there; where nothing waits, 1 and the plan's
/// state. Of a name with no plan, as #282 has it: its plan's file where it is not accepted as it stands, else the work.
/// It says one line for what it wrote, and with `verbose` (`-v`) what it accepts first and each step (#733). `state` is this machine's state folder, where the views kept are. `verbose`
/// names also the questions a refusal of the plan's file counts (#725).
pub fn accept(
    root: &str,
    given: &str,
    commit: bool,
    verbose: bool,
    state: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = match resolve(root, given) {
        Ok(name) => name,
        Err(why) => return crate::refusal::limit(err, ACCEPT, format_args!("{}. Nothing written.", why)),
    };
    // Named by the word its commands take: by its short hash where another plan, removed or not, holds its name
    // (WB-CMD-414). A word that names no plan is said as it was given (WB-TASK-351).
    if is_hash(&name) && tip_of(root, &format!("{}{}", PREFIX, name)).is_some() {
        crate::refusal::name_plan(&name, &typed(root, &name));
    }
    if verbose {
        return accept_named(root, &name, commit, verbose, state, out, err);
    }
    if commit {
        crate::refusal::set_terse();
        return accept_named(root, &name, commit, verbose, state, out, err);
    }
    // `-n` says what it would write, and a refusal stands alone (WB-CMD-413): what it says waits for how it ends.
    let mut said = Vec::new();
    let code = accept_named(root, &name, commit, verbose, state, &mut said, err);
    if code == 0 {
        let _ = out.write_all(&said);
    }
    code
}

/// The name of the command, as its lines start.
const ACCEPT: &str = "wb accept";

/// `accept`, of the plan of the whole name `name`.
fn accept_named(
    root: &str,
    name: &str,
    commit: bool,
    verbose: bool,
    state: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    const COMMAND: &str = ACCEPT;
    // While a planner round of the plan runs on this machine, what would be accepted is about to be replaced: nothing
    // is accepted until the session ends (#704). A session cut off is not running.
    let planner = state
        .map(|state| crate::clean::Starts::read(state).running_of(name))
        .unwrap_or_default()
        .into_iter()
        .find(|(role, _)| role == "planner");
    if let Some((_, round)) = planner {
        return crate::refusal::limit(
            err,
            COMMAND,
            format_args!(
                "planner round {} of the plan {} runs on this machine: its work comes back when the session ends (exit the session, or wb start planner {} --take-back). Nothing written.",
                crate::issue::shown(&round),
                shown(name),
                shown(name)
            ),
        );
    }
    // The branch accepted is the plan's alone (WB-JOB-283).
    if let Some(why) = word_shared(root, name) {
        return crate::refusal::limit(err, COMMAND, format_args!("{}. Nothing written.", why));
    }
    let Some(plan) = plan_of(root, name) else {
        // A plan's file written by hand, with no plan (#282).
        if crate::issue::is_accepted(Path::new(root), name) {
            return crate::finished::accept(root, name, commit, state, out, err);
        }
        return crate::issue::accept_as(COMMAND, root, name, commit, verbose, out, err);
    };
    if plan.removed {
        return crate::refusal::limit(
            err,
            COMMAND,
            format_args!(
                "the plan {} was removed (commit {}). wb plan list lists the plans. Nothing written.",
                shown(name),
                plan.commit
            ),
        );
    }
    // On a plan's ref that is not as `wb` writes it, an acceptance would count for nothing at once (the review of #328).
    if let Err(why) = ref_fault(root, name) {
        return crate::refusal::limit(
            err,
            COMMAND,
            format_args!("{}. An acceptance would count for nothing. Nothing written.", why),
        );
    }
    let (file, _) = files_of(name);
    let (bytes, body) = match crate::issue::file_and_acceptance(root, name) {
        Some((bytes, body)) => (Some(bytes), body),
        None => (None, None),
    };
    let found = match state_of(root, name, &plan, bytes.as_deref(), body.as_deref()) {
        Ok(found) => found,
        Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}. Nothing written.", why)),
    };
    let nothing = |err: &mut dyn Write, why: String| {
        crate::refusal::limit(
            err,
            COMMAND,
            format_args!(
                "nothing of the plan {} waits for a person: its state is {}. {} Nothing written.",
                shown(name),
                found.words(),
                why
            ),
        )
    };
    match &found {
        State::NoFile => nothing(
            err,
            format!(
                "The planner writes {}, with wb start planner {}.",
                file,
                shown(name)
            ),
        ),
        State::Stale(_) => crate::refusal::limit(
            err,
            COMMAND,
            format_args!(
                "the plan {} is {}: its last planner round did not read every job of the plan as it is now, so its file is not accepted. Run `wb start planner {}` again. Nothing written.",
                shown(name),
                found.words(),
                shown(name)
            ),
        ),
        State::Written | State::Void(_) => {
            crate::issue::accept_as(COMMAND, root, name, commit, verbose, out, err)
        }
        State::Accepted(..) => {
            let worked = match crate::stamps::read(root, name) {
                Ok(ledger) => ledger
                    .stamps()
                    .iter()
                    .any(|(role, _)| crate::clean::COMMIT_ROLES.contains(&role.as_str())),
                Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}. Nothing written.", why)),
            };
            if !worked {
                return nothing(
                    err,
                    "No tester, coder or fixer has committed work on it yet.".to_string(),
                );
            }
            crate::finished::accept(root, name, commit, state, out, err)
        }
    }
}

/// The plan's file of `plan` on each local branch of the plan, by the pattern `branch` (the one `wb init` writes where
/// `watchbill.yml` has none), that holds one: the branch's name and the bytes. A plan begun before #404 has it there
/// alone. A branch that a longer word of another plan, not removed, fits is that plan's. A branch only at `origin` is
/// not read, as a planner round does not read it. `Err` where a file on one of them is larger than 1 MiB or cannot be
/// read: it is never passed over for an older one.
fn file_on_branches(root: &str, plan: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let pattern = crate::prompt::pattern_of(root, "branch")
        .map_err(|why| crate::issue::from_root(root, &why.to_string()))?
        .unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string());
    let full = crate::stamps::full(plan);
    if !pattern.contains(crate::issue::PLAN_WORD) {
        return Err(format!(
            "the plan's file of {} is not on {}, and the pattern `branch` of watchbill.yml has no {}, so the branch of the plan is not known",
            shown(plan),
            full,
            crate::issue::PLAN_WORD
        ));
    }
    let word = branch_word(root, plan);
    let longer: Vec<String> = live_plans(root)?
        .iter()
        .map(|(other, _)| branch_word(root, other))
        .filter(|other| other.len() > word.len())
        .collect();
    let (file, _) = files_of(plan);
    let mut held = Vec::new();
    for branch in crate::prompt::local_branches(root).map_err(|why| why.to_string())? {
        if !crate::status::is_of(&pattern, &word, &branch)
            || longer
                .iter()
                .any(|other| crate::status::is_of(&pattern, other, &branch))
        {
            continue;
        }
        let fault = |why: &str| {
            format!(
                "the plan's file of {} is not on {}, and the one on the branch {} {}: the planner writes it on the ref, with wb start planner {}",
                shown(plan),
                full,
                crate::issue::shown(&branch),
                why,
                shown(plan)
            )
        };
        let unread = || fault("cannot be read with git");
        // The entry of the tree tells a branch that holds no file from one whose file git cannot read.
        let commit = format!("refs/heads/{}", branch);
        let entry = crate::signers::git(root, &["ls-tree", "-z", "--full-tree", &commit, "--", &file], None)
            .map_err(|_| unread())?;
        let entry = String::from_utf8_lossy(&entry);
        let Some(blob) = entry
            .split_once('\t')
            .and_then(|(what, _)| what.split_once(" blob "))
            .map(|(_, blob)| blob)
        else {
            continue;
        };
        // The size is checked before the file is read (the review of #548): one larger than 1 MiB is not read.
        let bytes = match crate::issue::blob_within(root, blob) {
            Ok(Some(bytes)) => bytes,
            Err(crate::issue::Within::Larger) => return Err(fault("is larger than 1 MiB, and a plan's file is not")),
            Ok(None) | Err(crate::issue::Within::Failed(_)) => return Err(unread()),
        };
        held.push((branch, bytes));
    }
    Ok(held)
}

/// `wb plan edit <name>`: opens the plan's file in the editor git would use, and commits the edit alone, on the plan's
/// ref. Any branch may be checked out, or none: `HEAD`, the branches, the index and the working tree are left as they
/// are (#797).
pub fn edit(root: &str, name: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    const COMMAND: &str = "wb plan edit";
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, COMMAND, why);
    let name = match resolve(root, name) {
        Ok(name) => name,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let name = name.as_str();
    if let Err(code) = live_plan(root, name, COMMAND, err) {
        return code;
    }
    if let Err(why) = crate::starter::held(root) {
        return limit(err, format!("{}. Nothing opened, nothing written.", why));
    }
    let (file, _) = files_of(name);
    // The plan's file lives on the plan's ref (#404), and is read there whatever branch is checked out (#797). A plan
    // begun before has it on its branch alone: it is read from there once, and the edit goes on the ref.
    let full = crate::stamps::full(name);
    let on_ref = match crate::issue::on_ref(root, name) {
        Ok(found) => found.map(|(_, bytes)| bytes),
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let (before, from_branch) = match on_ref {
        Some(bytes) => (bytes, None),
        None => {
            let mut held = match file_on_branches(root, name) {
                Ok(held) => held,
                Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
            };
            if held.len() > 1 {
                let names: Vec<String> = held.iter().map(|(branch, _)| crate::issue::shown(branch)).collect();
                return limit(
                    err,
                    format!(
                        "the plan's file of {} is not on {}, and more than one local branch of the plan holds it: {}. wb does not choose one: the planner writes it on the ref, with wb start planner {}. Nothing opened.",
                        shown(name),
                        full,
                        names.join(", "),
                        shown(name)
                    ),
                );
            }
            match held.pop() {
                Some((branch, bytes)) => (bytes, Some(crate::issue::shown(&branch))),
                None => {
                    return limit(
                        err,
                        format!(
                            "the plan's file of {} is not on {}: the planner writes it, with wb start planner {}. Nothing opened.",
                            shown(name),
                            full,
                            shown(name)
                        ),
                    )
                }
            }
        }
    };
    if let Some(why) = not_as_written(root, name) {
        return limit(err, format!("{}. Nothing opened, nothing written.", why));
    }
    let signing = match crate::stamps::ready_for_edit(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, format!("{} Nothing opened, nothing written.", why.trim_end())),
    };
    let editor = match editor(root) {
        Ok(editor) => editor,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    // A copy of its own, under `$TMPDIR`: the working tree is not written.
    let scratch = match crate::signers::Scratch::new() {
        Ok(scratch) => scratch,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let path = match scratch.write(&format!("{}.yml", name), &before) {
        Ok(path) => path,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let _ = writeln!(
        out,
        "{}: opens the plan's file of {} from {} in {}.",
        COMMAND,
        shown(name),
        from_branch
            .as_ref()
            .map_or_else(|| full.clone(), |branch| format!("the branch {}", branch)),
        crate::issue::shown(&editor)
    );
    let _ = out.flush();
    // Where the edit is not committed, it is kept, and where is said.
    let kept = |scratch: crate::signers::Scratch| {
        scratch.keep();
        format!(
            "The edit is kept in {}.",
            crate::issue::shown(&path.display().to_string())
        )
    };
    if let Err(why) = run_editor(root, &editor, &path) {
        return limit(err, format!("{}. Nothing committed. {}", why, kept(scratch)));
    }
    let Some(after) = plain(root, &path.display().to_string()) else {
        return limit(
            err,
            format!(
                "the copy of {} is not a plain file after the editor. Nothing committed.",
                file
            ),
        );
    };
    if after == before && from_branch.is_none() {
        crate::refusal::inform(
            out,
            format_args!(
                "{}: nothing changed in the plan's file of {}. Nothing committed.",
                COMMAND,
                shown(name)
            ),
        );
        return 0;
    }
    match crate::issue::read_text(&file, &after) {
        Err(why) => {
            return limit(
                err,
                format!(
                    "{} no longer holds its form: {}. Nothing committed. {}",
                    file,
                    why.trim_end_matches('.'),
                    kept(scratch)
                ),
            );
        }
        // As `wb accept` holds it: the file names the plan.
        Ok(read) if read.issue != name => {
            return limit(
                err,
                format!(
                    "{} says the plan is {}, not {}. Nothing committed. {}",
                    file,
                    crate::issue::shown(&read.issue),
                    name,
                    kept(scratch)
                ),
            );
        }
        Ok(_) => {}
    }
    let held_before = crate::issue::is_accepted(Path::new(root), name);
    let message = match crate::stamps::thread_message(root, name, &format!("{}{}\n", crate::stamps::EDIT, name)) {
        Ok(message) => message,
        Err(why) => return limit(err, format!("the edit is not written: {}. Nothing committed.", why)),
    };
    crate::interrupt::writing();
    let held = crate::stamps::Held::File {
        bytes: &after,
        edit: true,
    };
    let commit = match crate::stamps::write(COMMAND, root, name, &message, &held, &signing, err) {
        Ok((commit, _)) => commit,
        Err(why) => return limit(err, format!("{}. Nothing committed.", why)),
    };
    if let Some(branch) = &from_branch {
        let _ = writeln!(
            err,
            "{}: the plan's file of {} is now on {}; {} on {} is no longer read, and may be removed",
            COMMAND, name, full, file, branch
        );
    }
    let short: String = commit.chars().take(12).collect();
    if held_before {
        if crate::refusal::quiet() {
            // Said with `-q` too: the acceptance no longer holds, and the person has to accept again.
            let _ = writeln!(out, "{}: an acceptance of {} before holds no longer.", COMMAND, file);
        }
        crate::refusal::inform(
            out,
            format_args!(
                "{}: committed the edit of {} on {} ({}). An acceptance of the file before holds no longer.",
                COMMAND, file, full, short
            ),
        );
    } else {
        crate::refusal::inform(
            out,
            format_args!("{}: committed the edit of {} on {} ({}).", COMMAND, file, full, short),
        );
    }
    0
}

/// Why the plan's ref of `name` is not as `wb` writes it, where it is not.
fn not_as_written(root: &str, name: &str) -> Option<String> {
    crate::stamps::not_as_written(root, name).unwrap_or_else(Some)
}

/// `wb plan remove <name>`: a marker added after the plan's commit, its ref moved to it, nothing rewritten. `state` is
/// this machine's state folder, where the views kept are.
pub fn remove(root: &str, name: &str, state: Option<&Path>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    const COMMAND: &str = "wb plan remove";
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, COMMAND, why);
    let name = match resolve(root, name) {
        Ok(name) => name,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let name = name.as_str();
    let plan = match live_plan(root, name, COMMAND, err) {
        Ok(plan) => plan,
        Err(code) => return code,
    };
    if let Err(why) = crate::starter::held(root) {
        return limit(err, format!("{}. Nothing written.", why));
    }
    // A role's work on it that is not done: a branch of the name in the flow, or a view kept on this machine.
    let holding = match work_started(root, name, state) {
        Ok(holding) => holding,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    if !holding.is_empty() {
        return limit(
            err,
            format!(
                "a role's work on the plan {} is not done: {}. Nothing written.",
                shown(name),
                holding.join("; ")
            ),
        );
    }
    let by = match person(root) {
        Ok(by) => by,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let time = match now() {
        Ok(time) => time,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    // The commit is signed by a key with `accept`, and the ref is as `wb` writes it (#327): before anything is written.
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, format!("{}. Nothing written.", why.trim_end_matches('.'))),
    };
    if let Err(why) = ref_fault(root, name) {
        return limit(err, format!("{}. Nothing written.", why));
    }
    let marker = format!("by: {}\ntime: {}\n", by, time);
    let full = format!("{}{}", PREFIX, name);
    let _ = writeln!(out, "It writes:");
    let _ = writeln!(out, "  the marker {} of the plan:", REMOVED);
    for line in marker.lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(out, "  a tree of what the plan's commit holds, and {}", REMOVED);
    let _ = writeln!(out, "  a commit after {}, {}", plan.commit, signed_line(&signing));
    let _ = writeln!(out, "  the ref {} moved to it from that commit", full);
    // The stamps of a plan removed do not count (WB-BUILD-164): said before anything is written (#329).
    let ledger = match crate::stamps::read(root, name) {
        Ok(ledger) => ledger,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let mut roles: Vec<(String, u64)> = Vec::new();
    for (role, _) in ledger.stamps() {
        match roles.iter_mut().find(|(each, _)| *each == role) {
            Some((_, count)) => *count += 1,
            None => roles.push((role, 1)),
        }
    }
    if roles.is_empty() {
        let _ = writeln!(out, "  no round on {} is counted now, so none stops counting", full);
    } else {
        let _ = writeln!(
            out,
            "  the rounds on {} stop counting, as the plan is removed: {}",
            full,
            per_role(&roles)
        );
    }
    // The rounds made before the plan was made, with `job: none`, count again once it is removed.
    let mut again: Vec<(String, u64)> = Vec::new();
    for (role, _) in ledger.counting_again() {
        match again.iter_mut().find(|(each, _)| *each == role) {
            Some((_, count)) => *count += 1,
            None => again.push((role, 1)),
        }
    }
    if !again.is_empty() {
        let _ = writeln!(
            out,
            "  the rounds on {} count again, as the plan is removed: {}",
            full,
            per_role(&again)
        );
    }
    // The push is said after the rounds, as the intake says it last (the review of #790).
    let _ = writeln!(out, "  that ref pushed to origin, with no force");
    crate::interrupt::writing();
    let failed = |err: &mut dyn Write, why: String| {
        crate::refusal::limit(err, COMMAND, format_args!("{}. No ref is written.", why))
    };
    let blob = match git_line(
        root,
        &["hash-object", "-t", "blob", "-w", "--stdin"],
        Some(marker.as_bytes()),
    ) {
        Ok(blob) => blob,
        Err(why) => return failed(err, why),
    };
    let mut top = match entries(root, &format!("{}^{{tree}}", plan.commit), &[REMOVED]) {
        Ok(top) => top,
        Err(why) => return failed(err, why),
    };
    top.push(format!("100644 blob {}\t{}", blob, REMOVED));
    let made = match mktree(root, &top).and_then(|tree| {
        commit(
            root,
            &tree,
            Some(&plan.commit),
            &format!("plan remove {}\n", name),
            &signing.list,
        )
    }) {
        Ok(made) => made,
        Err(why) => return failed(err, why),
    };
    push_plan(
        COMMAND,
        root,
        &full,
        &made,
        Some(&plan.commit),
        &Said::Whole(format!("Wrote {}: moved to commit {}.", full, made)),
        ("The removal holds", "The removal is not written"),
        out,
        err,
    )
}

/// The line of what `push_plan` pushes, and how its push is said.
enum Said {
    /// A sentence, after which the push is another.
    Whole(String),
    /// The one line of `wb plan -b` (WB-CMD-419), which ends with whether it is pushed.
    Short(String),
}

/// Pushes `commit` to the plan's ref `full` at `origin`, with no force, before the local ref moves to it from `old` (or
/// is made, where `old` is none), as `stamps::write` pushes a stamp (#790 and its review): 0 where origin took it or there
/// is no remote at all, 1 where it did not. Where origin holds a commit on the ref that this repository does not, the
/// local ref is not moved and nothing is written that stays: a fetch would undo it. Where the push fails otherwise, the
/// local ref moves all the same and the command that pushes it is said. `command` is the command that wrote; `wrote` is the line of what was written; `said`
/// is the sentence that the write holds here and the one that it is not written. The line of a push that holds only
/// confirms, and `-q` leaves it out; every other line is said with `-q` too.
#[allow(clippy::too_many_arguments)]
fn push_plan(
    command: &str,
    root: &str,
    full: &str,
    commit: &str,
    old: Option<&str>,
    wrote: &Said,
    said: (&str, &str),
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (holds, not_written) = said;
    let pushed = crate::stamps::push_refs(root, &[format!("{}:{}", commit, full)]);
    if let crate::stamps::Pushed::Lost(why) = &pushed {
        return crate::refusal::limit(
            err,
            command,
            format_args!(
                "origin holds a commit on {} that this repository does not: {}. {}: fetch it with\n  git fetch origin\nand run the same command again",
                full,
                why.trim_end_matches('.'),
                not_written
            ),
        );
    }
    // The push moves a ref that the fetch line of the plans maps back onto itself (`wb init`): it may be there already.
    let there = git_line(root, &["rev-parse", "--verify", "-q", full], None).is_ok_and(|now| now == commit);
    if !there {
        let line = match old {
            Some(old) => format!("update {} {} {}\n", full, commit, old),
            None => format!("create {} {}\n", full, commit),
        };
        if let Err(why) = git(root, &["update-ref", "--no-deref", "--stdin"], Some(line.as_bytes())) {
            let fetch = if matches!(pushed, crate::stamps::Pushed::Remote) {
                ", though origin holds it: git fetch origin brings it here"
            } else {
                ""
            };
            return crate::refusal::limit(
                err,
                command,
                format_args!(
                    "{} could not be moved to {}: {}. {}{}",
                    full,
                    commit,
                    why.trim_end_matches('.'),
                    not_written,
                    fetch
                ),
            );
        }
    }
    match pushed {
        crate::stamps::Pushed::Remote => {
            match wrote {
                Said::Whole(wrote) => crate::refusal::inform(out, format_args!("{} Pushed it to origin.", wrote)),
                Said::Short(wrote) => crate::refusal::inform(out, format_args!("{}, pushed", wrote)),
            }
            0
        }
        crate::stamps::Pushed::Local => {
            match wrote {
                Said::Whole(wrote) => {
                    crate::refusal::inform(out, format_args!("{}", wrote));
                    let _ = writeln!(
                        out,
                        "{}: there is no remote: once origin is set up, push the plan with\n  git push origin {}",
                        command, full
                    );
                }
                Said::Short(wrote) => {
                    let _ = writeln!(
                        out,
                        "{}, not pushed: there is no remote\n  (use \"git push origin {}\" once origin is set up)",
                        wrote, full
                    );
                }
            }
            0
        }
        crate::stamps::Pushed::Lost(why) | crate::stamps::Pushed::Failed(why) => {
            let _ = match wrote {
                Said::Whole(wrote) => writeln!(out, "{}", wrote),
                Said::Short(wrote) => writeln!(out, "{}, not pushed", wrote),
            };
            crate::refusal::limit(
                err,
                command,
                format_args!(
                    "the ref {} is not pushed to origin: {}. {}: push it with\n  git push origin {}",
                    full,
                    why.trim_end_matches('.'),
                    holds,
                    full
                ),
            )
        }
    }
}

/// `tester 2, reviewer 1`: each role with its number of rounds.
fn per_role(roles: &[(String, u64)]) -> String {
    roles
        .iter()
        .map(|(role, count)| format!("{} {}", crate::issue::shown(role), count))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The text of a plan for its planner (#290, decision 1; #365): every job in its order. One job whose text is kept is
/// that text as it is; otherwise each is under a line that names it, and a job not kept says so. `None` where there is
/// no plan of `name`, or it is removed.
pub(crate) fn planner_text(root: &str, name: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(plan) = plan_of(root, name).filter(|plan| !plan.removed) else {
        return Ok(None);
    };
    let text_of = |hash: &str| {
        git(
            root,
            &["cat-file", "blob", &format!("{}:{}/{}", plan.commit, JOBS, hash)],
            None,
        )
    };
    if let [job] = plan.jobs.as_slice() {
        if job.kept {
            return text_of(&job.hash)
                .map(Some)
                .map_err(|why| format!("the text of the plan {} cannot be read: {}", shown(name), why));
        }
    }
    let mut text = Vec::new();
    for (at, job) in plan.jobs.iter().enumerate() {
        let source = crate::issue::shown(&job.source);
        if !job.kept {
            text.extend_from_slice(
                format!(
                    "--- job {}: {}, from {}: hash only: its text is not kept ---\n",
                    at + 1,
                    job.hash,
                    source
                )
                .as_bytes(),
            );
            continue;
        }
        text.extend_from_slice(format!("--- job {}: {}, from {} ---\n", at + 1, job.hash, source).as_bytes());
        let body = text_of(&job.hash)
            .map_err(|why| format!("the text of the plan {} cannot be read: {}", shown(name), why))?;
        text.extend_from_slice(&body);
        if !body.ends_with(b"\n") {
            text.push(b'\n');
        }
    }
    if text.len() as u64 > crate::bounded::TEXT_CAP {
        return Err(format!("the jobs of the plan {} are over 1 MiB together", shown(name)));
    }
    Ok(Some(text))
}
