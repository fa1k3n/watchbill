//! The plans (#365; `docs/revision.md`, point 15): a plan groups one job or more under one name, as `git commit` groups
//! what was added. A plan is the ref `refs/watchbill/plans/<plan>`, a signed commit whose tree holds `plan.yml`, listing
//! its jobs by hash in their order, each with its name, source, level, who added it and when, and the text of each job
//! kept, under `jobs/<hash>`. Its name is `--name` (`-b`), else the hash of its first `plan.yml`, shown by its first 12
//! hex digits and named by a prefix of 7 or more that one plan alone has.
//!
//! `wb plan` writes the plan's ref locally only, and starts nothing. The planner's stamp, pushed as the lock (#236), takes
//! it to `origin`. Every commit on it is signed by a key that `.watchbill/signers` of the default branch holds with
//! `accept` (#327), and the stamps are on it. A job is in one plan at a time; `wb rm` and `wb add -e` of a job in a plan
//! take it out, or put the new job in its place, by a signed commit on the plan's ref, until the plan's work starts.
//! `wb plan -b <plan>` with a text takes it in by an intake (#520): a signed commit with the trailers `Source:`, `Level:`
//! and, for `--from`, `From:`; the same text again from another source or at another level is a second intake.
//!
//! `wb plan list`, `show`, `edit` and `remove` (#290) manage a plan as git manages a remote or a note. Its plan's file is
//! `.watchbill/plans/<plan>.yml`, which the planner writes and `wb accept` accepts while the last planner round read
//! every job of the plan as it is now. A plan of 0.12.0, a ref `refs/watchbill/<name>` with `job.yml` and `sources/`, is
//! read by no command. Here also the fetch line that `wb init` and `wb upgrade` add to the remote `origin`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::init::yaml_value;
use crate::yamlfile::{self, Part};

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

/// What the tree of a plan's commit holds: the plan, the texts of its jobs, and the marker of a plan removed.
const FILE: &str = "plan.yml";
const JOBS: &str = "jobs";
const REMOVED: &str = "removed";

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

/// The refs of 0.12.0 under `refs/watchbill/`, which no command reads: each that is neither a job's nor a plan's, with
/// how to take its text in again.
pub fn old_refs(root: &str) -> Vec<(String, String)> {
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", OLD_PREFIX], None).unwrap_or_default();
    listed
        .lines()
        .filter(|full| !full.starts_with(PREFIX) && !full.starts_with(crate::job::PREFIX))
        .map(|full| {
            (
                full.to_string(),
                format!(
                    "a ref of 0.12.0, which no command reads: take the text of each of its jobs in again with `git cat-file blob {}:sources/<hash> | wb add -F -`, group them with wb plan, then delete the ref with `git update-ref -d {}`",
                    crate::issue::shown(full),
                    crate::issue::shown(full)
                ),
            )
        })
        .collect()
}

// ---- The store ----

/// A job of a plan, as `plan.yml` holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanJob {
    pub hash: String,
    pub name: Option<String>,
    pub kept: bool,
    pub source: String,
    /// Where `wb add --from` took it in, as its job's commit records it (#365): what the plan's change closes.
    pub from: Option<String>,
    pub level: String,
    pub by: String,
    pub time: String,
}

impl PlanJob {
    /// How the job is shown: by its name, else by its first 12 hex digits.
    pub fn shown(&self) -> String {
        match &self.name {
            Some(name) => crate::issue::shown(name),
            None => self.hash.chars().take(SHOWN).collect(),
        }
    }
}

/// A plan as the newest commit of its ref holds it.
struct Plan {
    commit: String,
    by: String,
    time: String,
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
    crate::job::is_hash(text)
}

/// How a plan is shown: by its name, or by the first 12 hex digits where its name is its hash.
pub fn shown(name: &str) -> String {
    if is_hash(name) {
        name.chars().take(SHOWN).collect()
    } else {
        crate::issue::shown(name)
    }
}

/// `plan.yml` of a plan made by `by` at `time`, of `jobs` in their order.
fn plan_yml(by: &str, time: &str, jobs: &[PlanJob]) -> String {
    let mut text = String::from("# A plan of Watchbill, written by `wb plan` (docs/revision.md, point 15).\n");
    text.push_str(&format!("by: {}\n", yaml_value(by)));
    text.push_str(&format!("time: {}\n", yaml_value(time)));
    text.push_str("jobs:\n");
    for job in jobs {
        text.push_str(&format!("  - hash: {}\n", yaml_value(&job.hash)));
        if let Some(name) = &job.name {
            text.push_str(&format!("    name: {}\n", yaml_value(name)));
        }
        text.push_str(&format!(
            "    text: {}\n",
            yaml_value(if job.kept { "kept" } else { "hash only" })
        ));
        // The adapter and the number of a job of `--from` are held once, as `from:`, with `source: none` (#520).
        let source = match &job.from {
            Some(from) if *from == job.source => "none",
            _ => job.source.as_str(),
        };
        text.push_str(&format!("    source: {}\n", yaml_value(source)));
        if let Some(from) = &job.from {
            text.push_str(&format!("    from: {}\n", yaml_value(from)));
        }
        text.push_str(&format!("    level: {}\n", yaml_value(&job.level)));
        text.push_str(&format!("    by: {}\n", yaml_value(&job.by)));
        text.push_str(&format!("    time: {}\n", yaml_value(&job.time)));
    }
    text
}

/// Reads `plan.yml` of the tree-ish `at` through the one loader: who made the plan, when, and its jobs. `label` names
/// it in a refusal. `Ok(None)` where `at` holds no `plan.yml`.
fn read_plan_at(root: &str, at: &str, label: &str) -> Result<Option<(String, String, Vec<PlanJob>)>, String> {
    let Ok(bytes) = git(root, &["cat-file", "blob", &format!("{}:{}", at, FILE)], None) else {
        return Ok(None);
    };
    let doc = yamlfile::load_bytes(format!("{}:{}", label, FILE), bytes).map_err(|why| why.to_string())?;
    let fail = |why: yamlfile::YamlError| why.to_string();
    doc.only(&[], &["by", "time", "jobs"]).map_err(fail)?;
    doc.need(&[], &["by", "time", "jobs"]).map_err(fail)?;
    let by = doc.text(&[Part::from("by")]).map_err(fail)?;
    let time = doc.text(&[Part::from("time")]).map_err(fail)?;
    let mut jobs: Vec<PlanJob> = Vec::new();
    let mut index = 0;
    while doc.has(&[Part::from("jobs"), Part::from(index)]) {
        let place = [Part::from("jobs"), Part::from(index)];
        const FIELDS: [&str; 6] = ["hash", "text", "source", "level", "by", "time"];
        doc.only(
            &place,
            &["hash", "name", "text", "source", "from", "level", "by", "time"],
        )
        .map_err(fail)?;
        doc.need(&place, &FIELDS).map_err(fail)?;
        let field = |key: &str| {
            doc.text(&[Part::from("jobs"), Part::from(index), Part::from(key)])
                .map_err(fail)
        };
        let kept = match field("text")?.as_str() {
            "kept" => true,
            "hash only" => false,
            other => {
                let place = [Part::from("jobs"), Part::from(index), Part::from("text")];
                return Err(doc
                    .fail(&place, &format!("`{}` is not `kept` or `hash only`", other), false)
                    .to_string());
            }
        };
        let hash = field("hash")?;
        if !is_hash(&hash) || jobs.iter().any(|job| job.hash == hash) {
            let place = [Part::from("jobs"), Part::from(index), Part::from("hash")];
            return Err(doc
                .fail(&place, "is not the hash of a job, or is listed twice", false)
                .to_string());
        }
        let name = if doc.has(&[Part::from("jobs"), Part::from(index), Part::from("name")]) {
            Some(field("name")?)
        } else {
            None
        };
        let from = if doc.has(&[Part::from("jobs"), Part::from(index), Part::from("from")]) {
            Some(field("from")?)
        } else {
            None
        };
        // `source: none` with `from:` is a job of `--from`, whose source is its adapter and number (#520), as a
        // `plan.yml` of before holds it in both.
        let source = match (field("source")?, &from) {
            (source, Some(from)) if source == "none" => from.clone(),
            (source, _) => source,
        };
        jobs.push(PlanJob {
            hash,
            name,
            kept,
            source,
            from,
            level: field("level")?,
            by: field("by")?,
            time: field("time")?,
        });
        index += 1;
    }
    if jobs.is_empty() {
        doc.texts(&[Part::from("jobs")], false).map_err(fail)?;
    }
    Ok(Some((by, time, jobs)))
}

/// Whether the tree of a plan's commit holds the marker of `wb plan remove`.
fn is_removed(root: &str, commit: &str) -> bool {
    git(root, &["cat-file", "-e", &format!("{}:{}", commit, REMOVED)], None).is_ok()
}

/// Whether `name` could be the name of a plan's ref.
fn ref_fits(root: &str, name: &str) -> bool {
    !name.is_empty() && git(root, &["check-ref-format", &format!("{}{}", PREFIX, name)], None).is_ok()
}

/// The plan of `name`, or `None` where its ref is not there, or holds no plan (a ref of a plan's file written by hand,
/// which holds stamps alone), or a `plan.yml` that is not as `wb` writes it.
fn plan_of(root: &str, name: &str) -> Option<Plan> {
    if !ref_fits(root, name) {
        return None;
    }
    let full = format!("{}{}", PREFIX, name);
    // A symbolic ref is never followed (#365, as #364 has it for a job).
    if is_symbolic(root, &full) {
        return None;
    }
    let commit = git_line(
        root,
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
        None,
    )
    .ok()?;
    // A plan is its own ref: the newest commit of `wb plan` on it names it. A copy of another plan's ref is no plan.
    if named_plan(root, &commit).is_some_and(|named| named != name) {
        return None;
    }
    let (by, time, jobs) = read_plan_at(root, &commit, &full).ok()??;
    let removed = is_removed(root, &commit);
    Some(Plan {
        commit,
        by,
        time,
        jobs,
        removed,
    })
}

/// Whether `full` is a symbolic ref, which `wb` never writes nor follows under `PREFIX`.
fn is_symbolic(root: &str, full: &str) -> bool {
    git(root, &["symbolic-ref", "-q", full], None).is_ok()
}

/// The refs under `PREFIX` that are not as `wb` writes a plan's ref (#365): a symbolic ref, or a copy of another plan's
/// ref, whose newest commit of `wb plan` names another plan. Each as its full name, why, and the hashes of the jobs that
/// the plan it reaches holds, which no other plan may take. A ref of stamps alone, of a plan's file written by hand
/// (#282), is no plan and is not among them.
pub(crate) fn not_plans(root: &str) -> Vec<(String, String, Vec<String>)> {
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None).unwrap_or_default();
    let jobs_at = |at: &str| -> Vec<String> {
        match read_plan_at(root, at, at) {
            Ok(Some((_, _, jobs))) if !is_removed(root, at) => jobs.into_iter().map(|job| job.hash).collect(),
            _ => Vec::new(),
        }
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
                if commit.is_empty() { Vec::new() } else { jobs_at(&commit) },
            ));
            continue;
        }
        if commit.is_empty() {
            continue;
        }
        if let Some(other) = named_plan(root, &commit).filter(|other| other != name) {
            found.push((
                full.to_string(),
                format!(
                    "{} is not as wb writes it: it is a copy of the plan {}, as its newest commit of wb plan names that plan. A person repairs it: back to the plan's own commit, or deleted with `git update-ref -d {}`",
                    full,
                    crate::issue::shown(&other),
                    full
                ),
                jobs_at(&commit),
            ));
        }
    }
    found
}

/// The plan that the newest commit of `wb plan` that `commit` reaches by its first parents names: `plan add <name>`,
/// `plan rm <name>`, `plan replace <name>` or `plan remove <name>`.
fn named_plan(root: &str, commit: &str) -> Option<String> {
    let most = format!("--max-count={}", crate::stamps::MOST);
    let firsts = git_line(root, &["log", "--first-parent", "--format=%s", &most, commit], None).ok()?;
    firsts.lines().find_map(|first| {
        ["plan add ", "plan rm ", "plan replace ", "plan remove "]
            .iter()
            .find_map(|start| first.strip_prefix(start))
            .map(str::to_string)
    })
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

/// The words that say a copy is not posted for a plan, after `name` of the command.
pub(crate) fn posts_nothing_said(name: &str, what: &str, plan: &str) -> String {
    format!(
        "{}: no copy of the {} is posted to the tracker: {} is a plan of wb plan, and a plan posts nothing (#365)",
        name,
        what,
        shown(plan)
    )
}

/// The plan's name that `given` names: the name itself where a plan's ref of it is there, else the one plan whose name
/// is a hash that starts with `given`, 7 hex digits or more, as git names a commit. `Err` where a prefix names more than
/// one, listing them; `given` as it is where it names none.
pub fn resolve(root: &str, given: &str) -> Result<String, String> {
    if !ref_fits(root, given) {
        return Ok(given.to_string());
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
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None)?;
    let matching: Vec<&str> = listed
        .lines()
        .filter_map(|full| full.strip_prefix(PREFIX))
        .filter(|name| is_hash(name) && name.starts_with(given))
        .collect();
    match matching.as_slice() {
        [] => Ok(given.to_string()),
        [one] => Ok(one.to_string()),
        many => Err(format!(
            "{} is a prefix of {} plans: {}. Give more of the hash",
            given,
            many.len(),
            many.iter().map(|name| shown(name)).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// Every plan that is there and not removed, by name, each with the hashes of its jobs.
fn live_plans(root: &str) -> Result<Vec<(String, Vec<PlanJob>)>, String> {
    let listed = git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None)?;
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

/// The plan, not removed, that holds the job of `hash`, where one does.
pub(crate) fn holding(root: &str, hash: &str) -> Result<Option<String>, String> {
    Ok(live_plans(root)?
        .into_iter()
        .find(|(_, jobs)| jobs.iter().any(|job| job.hash == hash))
        .map(|(name, _)| name))
}

/// The hashes of every job in a plan that is not removed.
pub(crate) fn planned_hashes(root: &str) -> Vec<String> {
    live_plans(root)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|(_, jobs)| jobs.into_iter().map(|job| job.hash))
        .collect()
}

/// The hash of each job of the plan of `name`, in its order: the hashes a stamp and the tag of an acceptance name
/// (#235, #236). None where there is no plan of the name, or it is removed.
pub(crate) fn source_hashes(root: &str, name: &str) -> Vec<String> {
    match plan_of(root, name) {
        Some(plan) if !plan.removed => plan.hashes(),
        _ => Vec::new(),
    }
}

/// The name (where it has one) and the hash of each job of the plan of `name`, in its order (#516). None where there
/// is no plan of the name, or it is removed.
pub(crate) fn named_sources(root: &str, name: &str) -> Vec<(Option<String>, String)> {
    match plan_of(root, name) {
        Some(plan) if !plan.removed => plan.jobs.into_iter().map(|job| (job.name, job.hash)).collect(),
        _ => Vec::new(),
    }
}

/// The hash of each job of the plan that the commit `commit` holds, in its order: none where it holds no plan, or a
/// removed one. Read by the commit's id, so that what `stamps::read` walked is what is read (the review of #328).
pub(crate) fn source_hashes_at(root: &str, commit: &str) -> Vec<String> {
    match read_plan_at(root, commit, commit) {
        Ok(Some((_, _, jobs))) if !is_removed(root, commit) => jobs.into_iter().map(|job| job.hash).collect(),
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

/// The tree of a plan of `jobs`: the tree of `base`, where there is one, with `plan.yml` and `jobs/` in place of what it
/// held under those names and the marker of a removal left out, so that what a stamp put in stays. The text of each job
/// kept must be in this repository.
fn plan_tree(root: &str, base: Option<&str>, yml: &str, jobs: &[PlanJob]) -> Result<String, String> {
    let mut top = match base {
        Some(commit) => entries(root, &format!("{}^{{tree}}", commit), &[FILE, JOBS, REMOVED])?,
        None => Vec::new(),
    };
    let blob = git_line(
        root,
        &["hash-object", "-t", "blob", "-w", "--stdin"],
        Some(yml.as_bytes()),
    )?;
    top.push(format!("100644 blob {}\t{}", blob, FILE));
    let mut texts = Vec::new();
    for job in jobs.iter().filter(|job| job.kept) {
        if git(root, &["cat-file", "-e", &format!("{}^{{blob}}", job.hash)], None).is_err() {
            return Err(format!("the text of the job {} is not in this repository", job.shown()));
        }
        texts.push(format!("100644 blob {}\t{}", job.hash, job.hash));
    }
    if !texts.is_empty() {
        top.push(format!("040000 tree {}\t{}", mktree(root, &texts)?, JOBS));
    }
    mktree(root, &top)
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

/// A job as a plan holds it, from what its refs hold.
fn plan_job(info: &crate::job::Info) -> PlanJob {
    PlanJob {
        hash: info.hash.clone(),
        name: info.names.first().cloned(),
        kept: info.kept,
        source: info.source.clone(),
        from: info.from.clone(),
        level: info.level.clone(),
        by: info.by.clone(),
        time: info.time.clone(),
    }
}

/// Why a name given with `--name` cannot be a plan's, if it cannot.
fn name_fault(root: &str, name: &str) -> Option<String> {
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
    if !crate::issue::is_name(name) || !ref_fits(root, name) {
        return Some(format!(
            "'{}' is not the name of a plan: a plan is named by letters, digits, '.', '_' and '-', at most 64 of them, and not by a name that starts with '.', as its plan's file .watchbill/plans/<plan>.yml is",
            crate::issue::shown(name)
        ));
    }
    None
}

/// What `wb plan` was given: `-a`, `--name`, and the jobs named.
pub struct Make {
    pub all: bool,
    pub name: Option<String>,
    pub jobs: Vec<String>,
    /// `-n` (`--dry-run`, #422): every check is made, what it would make is said, and nothing is written.
    pub dry_run: bool,
}

/// What `wb plan -n` (#422) says, a key and its value to a line: the plan's name (`named` false: it is named by its hash
/// when it is written, and that hash holds the time), its jobs in order, its level, the highest of its jobs', and the
/// runners of the organisation's file at `organisation` that `wb start planner` would clear for this repository.
fn say_dry_run(root: &str, named: bool, name: &str, jobs: &[PlanJob], organisation: &Path, out: &mut dyn Write) {
    if named {
        let _ = writeln!(out, "plan: {}", crate::issue::shown(name));
    } else {
        let _ = writeln!(
            out,
            "plan: named by its hash when it is written, and that hash holds the time"
        );
    }
    for job in jobs {
        let _ = writeln!(
            out,
            "job: {}  {}  level {}",
            job.hash.chars().take(SHOWN).collect::<String>(),
            job.name
                .as_deref()
                .map(crate::issue::shown)
                .unwrap_or_else(|| "-".to_string()),
            crate::issue::shown(&job.level)
        );
    }
    let found = match crate::confidentiality::read(organisation) {
        Ok(found) => found,
        Err(why) => {
            // `wb plan` needs no organisation's file, and `-n` goes through without one: it ranks no level, and clears
            // no runner.
            let mut levels: Vec<&str> = jobs.iter().map(|job| job.level.as_str()).collect();
            levels.sort_unstable();
            levels.dedup();
            match levels.as_slice() {
                [one] => {
                    let _ = writeln!(out, "level: {}", crate::issue::shown(one));
                }
                _ => {
                    let _ = writeln!(out, "level: not known: the organisation's file ranks the levels");
                }
            }
            let _ = writeln!(out, "runner: none, {}", why.trim_end_matches('.'));
            return;
        }
    };
    let highest = jobs
        .iter()
        .map(|job| job.level.as_str())
        .max_by_key(|level| found.rank(level).unwrap_or(usize::MAX));
    if let Some(level) = highest {
        let _ = writeln!(out, "level: {}", crate::issue::shown(level));
    }
    // Where none is cleared, the reason is the one `clear_planner` gives for the first runner: the repository's level
    // that the organisation's file does not list, or what that runner lacks.
    let mut cleared = false;
    let mut why = None;
    for runner in &found.runners {
        match crate::confidentiality::clear_planner(organisation, Path::new(root), &runner.name) {
            Ok(_) => {
                let _ = writeln!(out, "runner: {}", runner.name);
                cleared = true;
            }
            Err(refused) => {
                why.get_or_insert(refused);
            }
        }
    }
    if !cleared {
        let why = why.unwrap_or_else(|| format!("the organisation's file {} names no runner", organisation.display()));
        let _ = writeln!(out, "runner: none, {}", why.trim_end_matches('.'));
    }
}

/// `wb plan [-a | <job>...] [-b <name>]` in the repository at `root`: makes the plan of the jobs, or adds them to the plan
/// of the name that is there, locally, by a signed commit on its ref. It says first the plan's name and its jobs, and
/// starts and pushes nothing. 0 when it is made, 1 when it is refused. With `-n`, the organisation's file at
/// `organisation` gives the runners its planner may run on.
pub fn make(root: &str, made: &Make, organisation: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    const COMMAND: &str = "wb plan";
    let limit = |err: &mut dyn Write, why: &str| {
        crate::refusal::limit(
            err,
            COMMAND,
            format_args!("{}. Nothing written.", why.trim_end_matches('.')),
        )
    };
    if let Some(name) = &made.name {
        if let Some(why) = name_fault(root, name) {
            return limit(err, &why);
        }
    }
    // Every commit is signed, and every job read is checked against the list (#327): before anything else.
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, &why),
    };
    let planned = match live_plans(root) {
        Ok(planned) => planned,
        Err(why) => return limit(err, &why),
    };
    // A ref that is not as `wb` writes a plan's ref holds its jobs too, until a person repairs it (#365).
    let bad = not_plans(root);
    let in_plan = |hash: &str| {
        planned
            .iter()
            .find(|(_, jobs)| jobs.iter().any(|job| job.hash == hash))
            .map(|(name, _)| shown(name))
            .or_else(|| {
                bad.iter()
                    .find(|(_, _, jobs)| jobs.iter().any(|job| job == hash))
                    .map(|(full, _, _)| format!("of the ref {}, which is not as wb writes it", full))
            })
    };
    // The jobs: every job in no plan, in the order they were added, or those named.
    let mut jobs: Vec<crate::job::Info> = Vec::new();
    if made.all {
        let all = match crate::job::live(root, &signing.list) {
            Ok(all) => all,
            Err(why) => return limit(err, &why),
        };
        jobs = all.into_iter().filter(|job| in_plan(&job.hash).is_none()).collect();
        if jobs.is_empty() {
            return crate::refusal::limit(
                err,
                COMMAND,
                format_args!("nothing to plan: every job is in a plan, or there is none. wb add takes a job in. Nothing written."),
            );
        }
    } else {
        for given in &made.jobs {
            let job = match crate::job::lookup(root, given, &signing.list) {
                Ok(job) => job,
                Err(why) => return limit(err, &why),
            };
            if job.removed {
                return limit(
                    err,
                    &format!("the job {} was taken out, and is planned no more", job.shown()),
                );
            }
            if jobs.iter().any(|other| other.hash == job.hash) {
                return limit(err, &format!("the job {} is named twice", job.shown()));
            }
            jobs.push(job);
        }
    }
    // A job is in one plan at a time.
    for job in &jobs {
        if let Some(plan) = in_plan(&job.hash) {
            return limit(
                err,
                &format!(
                    "the job {} is in the plan {}, and a job is in one plan at a time: wb rm takes it out of it, or wb plan remove removes that plan; wb status says a ref that is not as wb writes it",
                    job.shown(),
                    plan
                ),
            );
        }
    }
    let (by, time) = match (person(root), now()) {
        (Ok(by), Ok(time)) => (by, time),
        (Err(why), _) | (_, Err(why)) => return limit(err, &why),
    };
    let added: Vec<PlanJob> = jobs.iter().map(plan_job).collect();
    // The plan of the name that is there takes the jobs after its own; else a new plan, of the name or of its hash.
    let (name, base, all_jobs, yml) = match &made.name {
        Some(name)
            if git(
                root,
                &["rev-parse", "--verify", "-q", &format!("{}{}", PREFIX, name)],
                None,
            )
            .is_ok() =>
        {
            let Some(plan) = plan_of(root, name) else {
                return limit(
                    err,
                    &format!(
                        "{}{} is there and holds no plan of wb plan, or one that is not as wb writes it: name the plan otherwise",
                        PREFIX,
                        crate::issue::shown(name)
                    ),
                );
            };
            if plan.removed {
                return limit(
                    err,
                    &format!(
                        "the plan {} was removed (commit {}), and its name stays taken: name the plan otherwise",
                        crate::issue::shown(name),
                        plan.commit
                    ),
                );
            }
            if let Err(why) = ref_fault(root, name) {
                return limit(err, &why);
            }
            let mut all_jobs = plan.jobs.clone();
            all_jobs.extend(added.iter().cloned());
            let yml = plan_yml(&plan.by, &plan.time, &all_jobs);
            (name.clone(), Some(plan.commit), all_jobs, yml)
        }
        Some(name) => {
            let yml = plan_yml(&by, &time, &added);
            (name.clone(), None, added.clone(), yml)
        }
        None => {
            let yml = plan_yml(&by, &time, &added);
            match git_line(root, &["hash-object", "-t", "blob", "--stdin"], Some(yml.as_bytes())) {
                Ok(hash) => (hash, None, added.clone(), yml),
                Err(why) => return limit(err, &why),
            }
        }
    };
    let full = format!("{}{}", PREFIX, name);
    if base.is_none() && git(root, &["rev-parse", "--verify", "-q", &full], None).is_ok() {
        return limit(err, &format!("{} is there already", full));
    }
    if made.dry_run {
        // The refusal that `plan_tree` makes, a read: the text of each job kept must be in this repository.
        for job in all_jobs.iter().filter(|job| job.kept) {
            if git(root, &["cat-file", "-e", &format!("{}^{{blob}}", job.hash)], None).is_err() {
                return limit(
                    err,
                    &format!("the text of the job {} is not in this repository", job.shown()),
                );
            }
        }
        say_dry_run(root, made.name.is_some(), &name, &all_jobs, organisation, out);
        return 0;
    }
    // It says first the plan's name and its jobs, then what it writes.
    let _ = writeln!(
        out,
        "{}: {} the plan {}, of the job{}:",
        COMMAND,
        if base.is_some() { "adds to" } else { "makes" },
        shown(&name),
        if added.len() == 1 { "" } else { "s" }
    );
    for job in &added {
        let _ = writeln!(
            out,
            "  {}  {}  from {}",
            job.hash.chars().take(SHOWN).collect::<String>(),
            job.name
                .as_deref()
                .map(crate::issue::shown)
                .unwrap_or_else(|| "-".to_string()),
            crate::issue::shown(&job.source)
        );
    }
    let _ = writeln!(out, "It writes:");
    let _ = writeln!(out, "  {}:", FILE);
    for line in yml.lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(
        out,
        "  a tree of {} and the text of each job kept, under {}/",
        FILE, JOBS
    );
    match &base {
        Some(commit) => {
            let _ = writeln!(out, "  a commit after {}, {}", commit, signed_line(&signing));
            let _ = writeln!(out, "  the ref {} moved to it", full);
        }
        None => {
            let _ = writeln!(out, "  a commit, the first of the plan, {}", signed_line(&signing));
            let _ = writeln!(out, "  the ref {} made at it", full);
        }
    }
    let _ = writeln!(
        out,
        "It starts nothing and pushes nothing: the planner's stamp takes the plan to origin, with wb start planner {}.",
        shown(&name)
    );
    crate::interrupt::writing();
    let failed = |err: &mut dyn Write, why: String| {
        crate::refusal::limit(err, COMMAND, format_args!("{}. No ref is written.", why))
    };
    let message = format!(
        "plan add {}\n\n{}",
        name,
        added
            .iter()
            .map(|job| format!("job {}\n", job.hash))
            .collect::<String>()
    );
    let made_commit = match plan_tree(root, base.as_deref(), &yml, &all_jobs)
        .and_then(|tree| commit(root, &tree, base.as_deref(), &message, &signing.list))
    {
        Ok(made_commit) => made_commit,
        Err(why) => return failed(err, why),
    };
    let line = match &base {
        Some(old) => format!("update {} {} {}\n", full, made_commit, old),
        None => format!("create {} {}\n", full, made_commit),
    };
    if let Err(why) = git(root, &["update-ref", "--no-deref", "--stdin"], Some(line.as_bytes())) {
        return failed(err, why);
    }
    crate::refusal::inform(
        out,
        format_args!(
            "Wrote {}: {} commit {}.",
            full,
            if base.is_some() { "moved to" } else { "made at" },
            made_commit
        ),
    );
    0
}

/// What `wb plan -b <plan>` with a text was given (#520): the plan's name, the text and what is said of it.
pub struct Intake {
    pub name: String,
    pub text: crate::job::Text,
    pub source: Option<String>,
    pub level: Option<String>,
    /// `--hash-only`, refused by name.
    pub hash_only: bool,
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

/// The message of an intake of the job `hash` into the plan `name` (#520): the first line of a commit of `wb plan` that
/// adds to a plan, the job, and the trailers `Source:`, `Level:` and, for `--from`, `From:`, which holds the adapter and
/// the number once (`Source: none`).
fn intake_message(name: &str, hash: &str, took: &Took) -> String {
    let mut message = format!(
        "{}{}\n\njob {}\n\n{}: {}\n{}: {}\n",
        ADDS, name, hash, SOURCE, took.source, LEVEL, took.level
    );
    if let Some(from) = &took.from {
        message.push_str(&format!("{}: {}\n", FROM, from));
    }
    message
}

/// The intakes of the job `hash` on the plan's ref at `tip` (#520), oldest first: each commit of `wb plan` on its first
/// parents that names the job, by its trailers; a commit of `wb plan <job>`, which has none, by the job as the
/// `plan.yml` it wrote holds it. Where none names it (a job that `wb add -e` put in its place), the job as `now` holds it.
fn intakes_of(root: &str, tip: &str, hash: &str, now: &PlanJob) -> Result<Vec<Took>, String> {
    let most = format!("--max-count={}", crate::stamps::MOST);
    let listed = git(
        root,
        &["log", "--first-parent", "--format=%H%x00%B%x00", &most, tip, "--"],
        None,
    )?;
    let listed = String::from_utf8_lossy(&listed).to_string();
    let parts: Vec<&str> = listed.split('\0').collect();
    let named = format!("job {}", hash);
    let mut found = Vec::new();
    for pair in parts.chunks(2) {
        let [commit, message] = pair else { continue };
        let commit = commit.trim();
        if !message.starts_with(ADDS) || !message.lines().any(|line| line == named) {
            continue;
        }
        let paragraphs: Vec<&str> = message.trim_end().split("\n\n").collect();
        let last = paragraphs.last().copied().unwrap_or("");
        let trailer = |key: &str| {
            last.lines()
                .find_map(|line| line.strip_prefix(key).and_then(|rest| rest.strip_prefix(": ")))
                .map(str::to_string)
        };
        let took = match (paragraphs.len() > 2, trailer(SOURCE), trailer(LEVEL)) {
            (true, Some(source), Some(level)) => Took {
                source,
                level,
                from: trailer(FROM),
            },
            _ => match read_plan_at(root, commit, commit)?
                .and_then(|(_, _, jobs)| jobs.into_iter().find(|job| job.hash == hash))
            {
                Some(job) => took_of(&job),
                None => continue,
            },
        };
        found.push(took);
    }
    if found.is_empty() {
        found.push(took_of(now));
    }
    found.reverse();
    Ok(found)
}

/// A job of `plan.yml` as an intake would say it: a source of `--from` is its `From:`, with `Source: none`.
fn took_of(job: &PlanJob) -> Took {
    match &job.from {
        Some(from) if *from == job.source => Took {
            source: "none".to_string(),
            level: job.level.clone(),
            from: Some(from.clone()),
        },
        from => Took {
            source: job.source.clone(),
            level: job.level.clone(),
            from: from.clone(),
        },
    }
}

/// `wb plan -b <plan>` with a text (#520) in the repository at `root`, with a relative `-F` read from `folder` and the
/// organisation's file at `organisation`: takes the text in as a job of the plan, by an intake, one signed commit on its
/// ref with the trailers `Source:`, `Level:` and, for `--from`, `From:`. A name with no plan opens the plan with it. The
/// same text again, from another source or at another level, is a second intake of the same job: the plan's jobs stay,
/// and the job's level in `plan.yml` is the most restrictive of its intakes; from the same source at the same level it
/// writes nothing. It says first what it writes, and starts and pushes nothing. 0 when it is taken in or nothing
/// changes, 1 when it is refused, 2 where `--from` has no adapter.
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
    let reading = crate::job::Given {
        text: &given.text,
        source: given.source.as_deref(),
        level: given.level.as_deref(),
        hash_only: given.hash_only,
    };
    let fault = || name_fault(root, name);
    let taken = match crate::job::take(
        COMMAND,
        root,
        folder,
        organisation,
        &reading,
        &fault,
        &mut std::io::empty(),
        false,
        out,
        err,
    ) {
        Ok(taken) => taken,
        Err(code) => return code,
    };
    // Every commit is signed, and the plan's ref is read only where it is as `wb` writes it (#327).
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, &why),
    };
    let full = format!("{}{}", PREFIX, name);
    let there = git(root, &["rev-parse", "--verify", "-q", &full], None).is_ok();
    let plan = if there {
        let Some(plan) = plan_of(root, name) else {
            return limit(
                err,
                &format!(
                    "{} is there and holds no plan of wb plan, or one that is not as wb writes it: name the plan otherwise",
                    crate::issue::shown(&full)
                ),
            );
        };
        if plan.removed {
            return limit(
                err,
                &format!(
                    "the plan {} was removed (commit {}), and its name stays taken: name the plan otherwise",
                    crate::issue::shown(name),
                    plan.commit
                ),
            );
        }
        if let Err(why) = ref_fault(root, name) {
            return limit(err, &why);
        }
        Some(plan)
    } else {
        None
    };
    // A job is in one plan at a time: the text of a job of another plan, or of a ref not as `wb` writes it, is refused.
    let hash = taken.hash.clone();
    let planned = match live_plans(root) {
        Ok(planned) => planned,
        Err(why) => return limit(err, &why),
    };
    // Each case says only its own step: a plan is removed by `wb plan remove`, and a ref not as `wb` writes it is named
    // by `wb status`, which says what is wrong with it.
    let shown_hash = hash.chars().take(SHOWN).collect::<String>();
    let elsewhere = planned
        .iter()
        .find(|(other, jobs)| other != name && jobs.iter().any(|job| job.hash == hash))
        .map(|(other, _)| {
            format!(
                "the text is the job {} of the plan {}, and a job is in one plan at a time: wb plan remove {} removes that plan",
                shown_hash,
                shown(other),
                shown(other)
            )
        })
        .or_else(|| {
            not_plans(root)
                .into_iter()
                .find(|(other, _, jobs)| *other != full && jobs.contains(&hash))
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
    let time = match now() {
        Ok(time) => time,
        Err(why) => return limit(err, &why),
    };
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
        .and_then(|plan| plan.jobs.iter().position(|job| job.hash == hash));
    // The jobs of the plan after the intake, and the job as `plan.yml` holds it.
    let (all_jobs, job, again) = match (&plan, held) {
        (Some(plan), Some(at)) => {
            let intakes = match intakes_of(root, &plan.commit, &hash, &plan.jobs[at]) {
                Ok(intakes) => intakes,
                Err(why) => return limit(err, &why),
            };
            let job = plan.jobs[at].clone();
            if intakes.contains(&took) {
                crate::refusal::inform(
                    out,
                    format_args!(
                        "{}: the text is the job {} of the plan {} already, taken in from {} at the level {}. Nothing to do. Nothing written.",
                        COMMAND,
                        job.shown(),
                        shown(name),
                        crate::issue::shown(took.from.as_deref().unwrap_or(&took.source)),
                        crate::issue::shown(&took.level)
                    ),
                );
                return 0;
            }
            let mut all_jobs = plan.jobs.clone();
            if rank(&took.level) > rank(&job.level) {
                all_jobs[at].level = took.level.clone();
            }
            let job = all_jobs[at].clone();
            (all_jobs, job, true)
        }
        (plan, _) => {
            let job = PlanJob {
                hash: hash.clone(),
                name: None,
                kept: true,
                source: taken.source.clone().unwrap_or_else(|| "none".to_string()),
                from: taken.from.clone(),
                level: taken.level.clone(),
                by: taken.by.clone(),
                time: time.clone(),
            };
            let mut all_jobs = plan.as_ref().map(|plan| plan.jobs.clone()).unwrap_or_default();
            all_jobs.push(job.clone());
            (all_jobs, job, false)
        }
    };
    let yml = match &plan {
        Some(plan) => plan_yml(&plan.by, &plan.time, &all_jobs),
        None => plan_yml(&taken.by, &time, &all_jobs),
    };
    let base = plan.as_ref().map(|plan| plan.commit.clone());
    let message = intake_message(name, &hash, &took);
    // It says first the plan's name and the job, then what it writes.
    let from = crate::issue::shown(took.from.as_deref().unwrap_or(&took.source));
    if again {
        let _ = writeln!(
            out,
            "{}: the text is the job {} of the plan {} already: a second intake of it, from {} at the level {}. The plan's jobs stay as they are; the job's level is {}, the most restrictive of its intakes.",
            COMMAND,
            job.shown(),
            shown(name),
            from,
            crate::issue::shown(&took.level),
            crate::issue::shown(&job.level)
        );
    } else {
        let _ = writeln!(
            out,
            "{}: {} the plan {}, of the job:",
            COMMAND,
            if base.is_some() { "adds to" } else { "makes" },
            shown(name)
        );
        let _ = writeln!(out, "  {}  -  from {}", job.shown(), from);
    }
    let _ = writeln!(out, "It writes:");
    let _ = writeln!(out, "  the blob {} of the text", hash);
    let _ = writeln!(out, "  {}:", FILE);
    for line in yml.lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(
        out,
        "  a tree of {} and the text of each job kept, under {}/",
        FILE, JOBS
    );
    match &base {
        Some(commit) => {
            let _ = writeln!(
                out,
                "  a commit after {}, {}, with the message:",
                commit,
                signed_line(&signing)
            );
        }
        None => {
            let _ = writeln!(
                out,
                "  a commit, the first of the plan, {}, with the message:",
                signed_line(&signing)
            );
        }
    }
    for line in message.lines() {
        let _ = writeln!(out, "    {}", line);
    }
    match &base {
        Some(_) => {
            let _ = writeln!(out, "  the ref {} moved to it", full);
        }
        None => {
            let _ = writeln!(out, "  the ref {} made at it", full);
        }
    }
    let _ = writeln!(
        out,
        "It starts nothing and pushes nothing: the planner's stamp takes the plan to origin, with wb start planner {}.",
        shown(name)
    );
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
    let made_commit = match plan_tree(root, base.as_deref(), &yml, &all_jobs)
        .and_then(|tree| commit(root, &tree, base.as_deref(), &message, &signing.list))
    {
        Ok(made_commit) => made_commit,
        Err(why) => return failed(err, why),
    };
    let line = match &base {
        Some(old) => format!("update {} {} {}\n", full, made_commit, old),
        None => format!("create {} {}\n", full, made_commit),
    };
    if let Err(why) = git(root, &["update-ref", "--no-deref", "--stdin"], Some(line.as_bytes())) {
        return failed(err, why);
    }
    crate::refusal::inform(
        out,
        format_args!(
            "Wrote {}: {} commit {}.",
            full,
            if base.is_some() { "moved to" } else { "made at" },
            made_commit
        ),
    );
    0
}

/// A change to the jobs of a plan that `wb rm` or `wb add -e` makes (#365): the commit made on the plan's ref, not yet
/// moved to, and the line of `update-ref` that moves it.
pub(crate) struct Changed {
    pub plan: String,
    pub commit: String,
    pub line: String,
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
    let mut holding: Vec<String> = flow
        .iter()
        .filter_map(|full| {
            full.strip_prefix("refs/heads/")
                .or_else(|| full.strip_prefix("refs/remotes/origin/"))
                .map(|branch| (full, branch))
        })
        .filter(|(_, branch)| crate::issue::is_name(name) && crate::status::is_of(&pattern, name, branch))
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

/// The change to the plan that holds the job of `old`, where one does: the job taken out where `new` is none, else the
/// job `new` in its place, in the same order. Refused once the plan's work has started, where it would leave the plan
/// with no job, or where its ref is not as `wb` writes it. Said on `out` before anything is written; the commit is made,
/// and the ref is moved by the caller, in one transaction with the job's own refs.
pub(crate) fn change_job(
    root: &str,
    old: &str,
    new: Option<&crate::job::Info>,
    list: &crate::signers::List,
    out: &mut dyn Write,
) -> Result<Option<Changed>, String> {
    let Some(name) = holding(root, old)? else {
        return Ok(None);
    };
    let plan = plan_of(root, &name).ok_or_else(|| format!("the plan {} cannot be read", shown(&name)))?;
    let started = work_started(root, &name, crate::sessions::state_folder().as_deref())?;
    if !started.is_empty() {
        return Err(format!(
            "the job is in the plan {}, whose work has started: {}. A job of a plan is changed only before its work starts",
            shown(&name),
            started.join("; ")
        ));
    }
    ref_fault(root, &name)?;
    let jobs: Vec<PlanJob> = match new {
        None => plan.jobs.iter().filter(|job| job.hash != old).cloned().collect(),
        Some(info) => plan
            .jobs
            .iter()
            .map(|job| if job.hash == old { plan_job(info) } else { job.clone() })
            .collect(),
    };
    if jobs.is_empty() {
        return Err(format!(
            "the job is the last of the plan {}, and a plan holds one job or more: wb plan remove {} removes the plan first",
            shown(&name),
            shown(&name)
        ));
    }
    let yml = plan_yml(&plan.by, &plan.time, &jobs);
    let full = format!("{}{}", PREFIX, name);
    let _ = writeln!(
        out,
        "  {} the job {} of the plan {}: a commit after {} on {} whose {} lists",
        if new.is_some() { "replaces" } else { "takes out" },
        old.chars().take(SHOWN).collect::<String>(),
        shown(&name),
        plan.commit,
        full,
        FILE
    );
    for job in &jobs {
        let _ = writeln!(out, "    {}", job.hash);
    }
    let message = match new {
        None => format!("plan rm {}\n\njob {}\n", name, old),
        Some(info) => format!("plan replace {}\n\njob {} by {}\n", name, old, info.hash),
    };
    let made = plan_tree(root, Some(&plan.commit), &yml, &jobs)
        .and_then(|tree| self::commit(root, &tree, Some(&plan.commit), &message, list))?;
    Ok(Some(Changed {
        plan: full.clone(),
        line: format!("update {} {} {}", full, made, plan.commit),
        commit: made,
    }))
}

// ---- `wb plan list`, `show`, `edit` and `remove` (#290) ----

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
            format_args!(
                "there is no plan {}. wb plan list lists the plans. Nothing written.",
                shown(name)
            ),
        )),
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

/// `wb plan list` in the repository at `root`: each plan once, by its name, or its first 12 hex digits where its name is
/// its hash, one to a line, and nothing else.
pub fn list(root: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let listed = match git_line(root, &["for-each-ref", "--format=%(refname)", PREFIX], None) {
        Ok(listed) => listed,
        Err(why) => return crate::refusal::limit(err, "wb plan list", format_args!("{}.", why)),
    };
    let mut names: Vec<String> = Vec::new();
    let mut passed: Vec<String> = Vec::new();
    for full in listed.lines() {
        let name = full.strip_prefix(PREFIX).unwrap_or(full);
        match plan_of(root, name) {
            Some(plan) if !plan.removed => names.push(shown(name)),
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
/// `<tracker> <number>`, as `wb add --from` writes it, or the pattern filled, as a person who pipes the text in gives it
/// with `--source`. The pattern is run as `wb add --from` runs it, through the cap of a text file, and its text is hashed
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
    let read_by = |job: &PlanJob| -> Option<String> {
        if let Some((adapter, number)) = job.source.split_once(' ') {
            if Some(adapter) == tracker.as_deref() && crate::prompt::is_plain_name(number) {
                return Some(pattern.replace("{issue}", number));
            }
        }
        if crate::prompt::is_plain_name(issue) && job.source == pattern.replace("{issue}", issue) {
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
        "job changed: `issue_text` prints other text now than the job {} of the plan {}, taken in on {}. wb status takes nothing in: `wb add` takes the new text in as a job",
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
            "job {}: {}  name {}  from {}  {}  level {}  by {}  {}\n",
            at + 1,
            job.hash,
            job.name.as_deref().map(esc).unwrap_or_else(|| "-".to_string()),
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

/// `wb accept <plan> [--no-commit]` (#365): accepts what waits for a person. Of a plan of `wb plan`: its plan's file while
/// it is `written`, the work once the plan is accepted and the work is there; where nothing waits, 1 and the plan's
/// state. Of a name with no plan, as #282 has it: its plan's file where it is not accepted as it stands, else the work.
/// It says first which it accepts. `state` is this machine's state folder, where the views kept are.
pub fn accept(
    root: &str,
    given: &str,
    commit: bool,
    state: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    const COMMAND: &str = "wb accept";
    let name = match resolve(root, given) {
        Ok(name) => name,
        Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}. Nothing written.", why)),
    };
    let name = name.as_str();
    let file_said = |out: &mut dyn Write| {
        let _ = writeln!(out, "{}: accepting the plan's file of {}.", COMMAND, shown(name));
        let _ = out.flush();
    };
    let Some(plan) = plan_of(root, name) else {
        // A plan's file written by hand, with no plan (#282).
        if crate::issue::is_accepted(Path::new(root), name) {
            return crate::finished::accept(root, name, commit, state, out, err);
        }
        file_said(out);
        return crate::issue::accept_as(COMMAND, root, name, commit, out, err);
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
            file_said(out);
            crate::issue::accept_as(COMMAND, root, name, commit, out, err)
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

/// `wb plan edit <name>`: opens the plan's plan's file in the editor git would use, and commits the edit alone.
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
    // The plan's file lives on the plan's ref (#404). A plan begun before has it on its branch alone: it is read from
    // there once, and the edit goes on the ref.
    let full = crate::stamps::full(name);
    let on_ref = match crate::issue::on_ref(root, name) {
        Ok(found) => found.map(|(_, bytes)| bytes),
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let branch = crate::issue::current_branch(root).unwrap_or_default();
    let from_branch = match &on_ref {
        Some(_) => None,
        // The size is checked before the branch's file is read (the review of #548): one larger than 1 MiB is not read.
        None => crate::issue::blob_within(root, &format!("refs/heads/{}:{}", branch, file))
            .ok()
            .flatten(),
    };
    let Some(before) = on_ref.clone().or_else(|| from_branch.clone()) else {
        return limit(
            err,
            format!(
                "the plan's file of {} is not on {}: the planner writes it, with wb start planner {}. Nothing opened.",
                shown(name),
                full,
                shown(name)
            ),
        );
    };
    // It is edited with the plan's branch checked out, as `wb accept` was before #404.
    if let Err(crate::issue::NotReady::Fault(why) | crate::issue::NotReady::Guard(why)) =
        crate::issue::ready_to_commit(root, name)
    {
        return limit(err, format!("{} Nothing opened, nothing written.", why.trim_end()));
    }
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
        full,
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
    if from_branch.is_some() {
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
    let line = format!("update {} {} {}\n", full, made, plan.commit);
    if let Err(why) = git(root, &["update-ref", "--no-deref", "--stdin"], Some(line.as_bytes())) {
        return failed(err, why);
    }
    crate::refusal::inform(out, format_args!("Wrote {}: moved to commit {}.", full, made));
    0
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

/// The lines that tie the change of a plan back to the tracker (#365): `Closes #<n>` for each job of the plan that its
/// commit records as taken in by `wb add --from <adapter> <number>`, where the adapter is `tracker:` of `watchbill.yml`,
/// one line each, in its order, in the closing form of
/// the git server, so that it closes the tracker's issue when the change is merged. A job of `-F` or `-m` is not named,
/// whatever its source says, and neither is a job whose record does not say. Empty where there is no plan of `name`.
pub fn closing_lines(root: &str, name: &str) -> String {
    let Some(plan) = plan_of(root, name).filter(|plan| !plan.removed) else {
        return String::new();
    };
    // Only a job of the repository's tracker: its issue is the one the git server closes (#365).
    let Some(tracker) = crate::starter::settings(root)
        .ok()
        .and_then(|settings| settings.text(&[Part::from("tracker")]).ok())
    else {
        return String::new();
    };
    let mut lines = String::new();
    for job in &plan.jobs {
        let number = job
            .from
            .as_deref()
            .and_then(|from| from.split_once(' '))
            .filter(|(adapter, _)| *adapter == tracker)
            .map(|(_, number)| number)
            .filter(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()));
        if let Some(number) = number {
            let line = format!("Closes #{}\n", number);
            if !lines.contains(&line) {
                lines.push_str(&line);
            }
        }
    }
    lines
}
