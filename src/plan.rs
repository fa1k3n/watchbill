//! The plans of 0.12.0 (#234, #290; `docs/revision.md`, point 15), as `wb plan add` of 0.12.0 wrote them: a name is a
//! ref, `refs/watchbill/<name>`, that points at a commit whose tree holds `job.yml` and the text of each source under
//! `sources/<hash>`. Since #364 no command writes such a plan: `wb add` takes a job in (`job.rs`), and until #365 the
//! plans of 0.12.0 are read as they are. Here also the fetch line that `wb init` and `wb upgrade` add to the remote
//! `origin`.
//!
//! `wb plan list`, `show`, `edit`, `accept` and `remove` (#290) manage a plan as git manages a remote or a note. Its
//! plan's file is `.watchbill/plans/<name>.yml`, accepted as point 13 has it, and its acceptance is void after a source
//! added, or a planner round, later than it. A plan is removed by a marker, and nothing is rewritten.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::yamlfile::{self, Part};

/// The fetch line of the jobs, which `wb init` and `wb upgrade` add to the remote `origin`, so that a clone and the
/// build server see them (point 15).
pub const FETCH: &str = "+refs/watchbill/*:refs/watchbill/*";

/// The fetch line of the notes that name the commits of each session (#237, point 15), added in the same places. The
/// notes are one ref, which `wb start` writes and pushes with no force. The line is a pattern, so that a fetch ends with
/// 0 where `origin` holds no notes yet: a line that names the one ref makes git refuse the whole fetch, branches included.
pub const FETCH_NOTES: &str = "+refs/notes/watchbill*:refs/notes/watchbill*";

/// The line that #237 first wrote, which names the one ref: `wb upgrade` replaces it with `FETCH_NOTES`.
pub const FETCH_NOTES_OLD: &str = "+refs/notes/watchbill:refs/notes/watchbill";

/// Where the refs of the jobs are.
pub const PREFIX: &str = "refs/watchbill/";

/// One source of a job, as `job.yml` holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Source {
    hash: String,
    kept: bool,
    source: String,
    level: String,
    by: String,
    time: String,
}

/// A job as the newest commit of its ref holds it.
struct Job {
    /// The name it was first taken in under.
    name: String,
    /// Every name of the job, the first first: each is a ref that points at its newest commit.
    names: Vec<String>,
    sources: Vec<Source>,
}

/// Runs git in `root`, with no variable `GIT_*` of this process, and `input` on standard input. What it printed, or why
/// it failed, with the first line of what git said.
pub(crate) fn git(root: &str, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut command = Command::new("git");
    // No replace ref decides what a job holds: the hashes of its sources are what an acceptance's tag names (#235).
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
            args.first().copied().unwrap_or(""),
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

/// The fetch lines of the jobs and of the notes that the remote `origin` lacks, in that order: none where there is no
/// remote `origin`, or where it has both.
pub fn fetch_missing(root: &str) -> Result<Vec<&'static str>, String> {
    if git(root, &["config", "--get", "remote.origin.url"], None).is_err() {
        return Ok(Vec::new());
    }
    // `--get-all` ends with 1 where there is no line at all.
    let lines = git(root, &["config", "--get-all", "remote.origin.fetch"], None).unwrap_or_default();
    let lines = String::from_utf8_lossy(&lines);
    Ok([FETCH, FETCH_NOTES]
        .into_iter()
        .filter(|wanted| !lines.lines().any(|line| line == *wanted))
        .collect())
}

/// Whether the remote `origin` has the old line of the notes, which names the one ref.
fn has_old_notes_line(root: &str) -> bool {
    let lines = git(root, &["config", "--get-all", "remote.origin.fetch"], None).unwrap_or_default();
    String::from_utf8_lossy(&lines)
        .lines()
        .any(|line| line == FETCH_NOTES_OLD)
}

/// Adds each of `lines` to the remote `origin`, after the lines that are there. Where it adds the line of the notes, the
/// old line that names the one ref goes, whichever place it is in: the pattern holds it, and git would fetch the ref twice.
pub fn add_fetch(root: &str, lines: &[&str]) -> Result<(), String> {
    for line in lines {
        if *line == FETCH_NOTES && has_old_notes_line(root) {
            // The value is a regular expression: the whole of the old line, with the characters that mean more escaped.
            git(
                root,
                &[
                    "config",
                    "--unset-all",
                    "remote.origin.fetch",
                    r"^\+refs/notes/watchbill:refs/notes/watchbill$",
                ],
                None,
            )?;
        }
        git(root, &["config", "--add", "remote.origin.fetch", line], None)?;
    }
    Ok(())
}

/// What is said of the fetch lines `lines` before they are written, and of the old line of the notes where it is replaced.
pub fn fetch_said(root: &str, lines: &[&str]) -> String {
    let purpose = match lines {
        [FETCH] => "the plans",
        [FETCH_NOTES] => "the notes that name the commits of each session",
        _ => "the plans and the notes that name the commits of each session",
    };
    let mut said = format!(
        "the fetch line{} {} of the remote origin, in .git/config, so that a clone fetches {}",
        if lines.len() == 1 { "" } else { "s" },
        lines.join(" and "),
        purpose
    );
    if lines.contains(&FETCH_NOTES) && has_old_notes_line(root) {
        said.push_str(&format!(
            ", in place of the line {}, which names the one ref and makes a fetch fail where origin holds no notes",
            FETCH_NOTES_OLD
        ));
    }
    said
}

/// Why a name is not the name of a job, if it is not: git refuses `refs/watchbill/<name>` as a ref.
fn name_fault(root: &str, name: &str) -> Option<String> {
    let full = format!("{}{}", PREFIX, name);
    if !name.is_empty() && git(root, &["check-ref-format", &full], None).is_ok() {
        return None;
    }
    Some(format!(
        "'{}' is not the name of a plan: the name is a ref, {}<name>, and git check-ref-format refuses it. A name may hold / (github/54), and holds no ':', space, '..', '~', '^', '?', '*', '[' or '\\', no part that starts with '.' or ends with '.lock', no '//' and no '/' at its end",
        name.escape_debug(),
        PREFIX
    ))
}

/// One value of `git config`, or why there is none.
fn identity(root: &str, key: &str) -> Result<String, String> {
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
}

/// Reads `job.yml` of the commit `commit`, through the one loader. `label` names it in a refusal.
fn read_job(root: &str, commit: &str, label: &str) -> Result<Job, String> {
    let bytes = git(root, &["cat-file", "blob", &format!("{}:job.yml", commit)], None)
        .map_err(|_| format!("{} holds no job.yml", label))?;
    let doc = yamlfile::load_bytes(format!("{}:job.yml", label), bytes).map_err(|why| why.to_string())?;
    let fail = |why: yamlfile::YamlError| why.to_string();
    doc.only(&[], &["name", "names", "sources"]).map_err(fail)?;
    doc.need(&[], &["name", "names", "sources"]).map_err(fail)?;
    let name = doc.text(&[Part::from("name")]).map_err(fail)?;
    let names = doc.texts(&[Part::from("names")], false).map_err(fail)?;
    if !names.contains(&name) {
        return Err(doc
            .fail(
                &[Part::from("names")],
                &format!("the names do not hold the name `{}`", name),
                false,
            )
            .to_string());
    }
    let mut sources = Vec::new();
    let mut index = 0;
    while doc.has(&[Part::from("sources"), Part::from(index)]) {
        let place = [Part::from("sources"), Part::from(index)];
        const FIELDS: [&str; 6] = ["hash", "text", "source", "level", "by", "time"];
        doc.only(&place, &FIELDS).map_err(fail)?;
        doc.need(&place, &FIELDS).map_err(fail)?;
        let field = |key: &str| {
            doc.text(&[Part::from("sources"), Part::from(index), Part::from(key)])
                .map_err(fail)
        };
        let text = field("text")?;
        let kept = match text.as_str() {
            "kept" => true,
            "hash only" => false,
            _ => {
                let place = [Part::from("sources"), Part::from(index), Part::from("text")];
                return Err(doc
                    .fail(&place, &format!("`{}` is not `kept` or `hash only`", text), false)
                    .to_string());
            }
        };
        sources.push(Source {
            hash: field("hash")?,
            kept,
            source: field("source")?,
            level: field("level")?,
            by: field("by")?,
            time: field("time")?,
        });
        index += 1;
    }
    if sources.is_empty() {
        doc.texts(&[Part::from("sources")], false).map_err(fail)?;
    }
    Ok(Job { name, names, sources })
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

/// How a commit of `wb plan` on the plan's ref is signed (#327): by the key git signs with, which the list of the default
/// branch holds with `accept`, for this identity.
struct Signing {
    list: crate::signers::List,
    identity: String,
}

/// What a commit of `wb plan` is signed with, worked out before anything is written (#327), as a stamp's is (#236): git
/// must sign with an SSH key that `.watchbill/signers` of the default branch holds with `accept`. A list that is missing
/// (#323) or cannot be read is refused. `Err` says why, and names the setting, the key, or how to add one.
fn signing(root: &str) -> Result<Signing, String> {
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
fn signed_line(signing: &Signing) -> String {
    format!(
        "signed by {}, with the role accept in {}",
        crate::issue::shown(&signing.identity),
        crate::signers::PATH
    )
}

/// Checks the commit `commit` that `wb plan` made against the list it was signed for: `Err` says why it does not check.
fn check_signed(root: &str, commit: &str, signing: &Signing) -> Result<(), String> {
    use crate::signers::{self, Verdict};
    let raw = signers::git(root, &["cat-file", "commit", commit], None)?;
    match signers::verify_commit(&raw, "accept", &signing.list) {
        Ok(Verdict::Good(_)) => Ok(()),
        Ok(Verdict::Unsigned) => Err(format!("git made the commit {} unsigned", commit)),
        Ok(_) => Err(format!(
            "the commit {} does not check against {} of {}",
            commit,
            signers::PATH,
            signing.list.on
        )),
        Err(why) => Err(format!(
            "the signature of the commit {} could not be checked: {}",
            commit, why
        )),
    }
}

/// Where the plan's ref `full` is there and not as `wb` writes it (#327), why: nothing is written on it then.
fn ref_fault(root: &str, full: &str) -> Result<(), String> {
    let Some(name) = full.strip_prefix(PREFIX) else {
        return Ok(());
    };
    match crate::stamps::not_as_written(root, name) {
        Ok(None) => Ok(()),
        Ok(Some(why)) | Err(why) => Err(why),
    }
}

/// Moves each ref of `moved` from `old` to `new`, and makes `made` at `new`, in one transaction of `update-ref`: either
/// all of them or none, and none where a ref is no longer what it was read as.
fn move_refs(root: &str, moved: &[String], made: Option<&str>, old: &str, new: &str) -> Result<(), String> {
    let mut input = String::new();
    for name in moved {
        input.push_str(&format!("update {} {} {}\n", name, new, old));
    }
    if let Some(name) = made {
        input.push_str(&format!("create {} {}\n", name, new));
    }
    git(root, &["update-ref", "--stdin"], Some(input.as_bytes())).map(|_| ())
}

// ---- `wb plan list`, `show`, `edit`, `accept` and `remove` (#290) ----

/// The marker that `wb plan remove` adds to the tree of a plan: a plan whose newest commit holds it is removed.
const REMOVED: &str = "removed";

/// A plan as its ref has it: the commit, the job, and whether it is removed.
struct Plan {
    commit: String,
    job: Job,
    removed: bool,
}

/// The plan of `name`, or `None` where its ref is not there or is not a job.
fn plan_of(root: &str, name: &str) -> Option<Plan> {
    if name_fault(root, name).is_some() {
        return None;
    }
    let full = format!("{}{}", PREFIX, name);
    let commit = git_line(
        root,
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
        None,
    )
    .ok()?;
    let job = read_job(root, &commit, &full).ok()?;
    let removed = is_removed(root, &commit);
    Some(Plan { commit, job, removed })
}

/// Whether the tree of a plan's commit holds the marker of `wb plan remove`.
fn is_removed(root: &str, commit: &str) -> bool {
    git(root, &["cat-file", "-e", &format!("{}:{}", commit, REMOVED)], None).is_ok()
}

/// Where the commit `tip` holds the marker of a plan removed: the commit that removed it, its short id, and the hash
/// of each source of the plan the commit before held (#329). The commit is found by following the first parents while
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

/// The plan of `name` that is there and not removed, or the refusal that names `wb plan list`.
fn live_plan(root: &str, name: &str, command: &str, err: &mut dyn Write) -> Result<Plan, i32> {
    match plan_of(root, name) {
        Some(plan) if !plan.removed => Ok(plan),
        Some(plan) => Err(crate::refusal::limit(
            err,
            command,
            format_args!(
                "the plan {} was removed (commit {}). wb plan list lists the plans. Nothing written.",
                crate::issue::shown(name),
                plan.commit
            ),
        )),
        None => Err(crate::refusal::limit(
            err,
            command,
            format_args!(
                "there is no plan {}. wb plan list lists the plans. Nothing written.",
                crate::issue::shown(name)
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

/// Whether a source of the job was added after an acceptance at `accepted`: its time, to the second, is the same as or
/// later than the acceptance's. A planner round lasts longer than a second, so a source of the acceptance's own second
/// was never read by the plan that was accepted. A time that cannot be read counts as after.
fn source_after(job: &Job, accepted: &str) -> bool {
    !is_time(accepted)
        || job
            .sources
            .iter()
            .any(|source| !is_time(&source.time) || source.time.as_str() >= accepted)
}

/// Whether a plan of `name` is there, not removed.
pub(crate) fn is_plan(root: &str, name: &str) -> bool {
    plan_of(root, name).is_some_and(|plan| !plan.removed)
}

/// Whether the plan of `name`, where there is one, has a job added after the acceptance whose text is `accepted`
/// (the text of `.accepted`). `false` where there is no plan of the name.
pub(crate) fn sources_after_acceptance(root: &str, name: &str, accepted: &str) -> bool {
    match plan_of(root, name) {
        Some(plan) if !plan.removed => source_after(&plan.job, line_of(accepted, "time").unwrap_or("")),
        _ => false,
    }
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

/// `wb plan list` in the repository at `root`: each plan once, by its first name, one to a line, and nothing else.
pub fn list(root: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let listed = match git_line(
        root,
        &["for-each-ref", "--format=%(objectname) %(refname)", PREFIX],
        None,
    ) {
        Ok(listed) => listed,
        Err(why) => return crate::refusal::limit(err, "wb plan list", format_args!("{}.", why)),
    };
    // The jobs of `wb add` (#364) are under a folder of their own, and are no plans.
    let refs: Vec<(&str, &str)> = listed
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(_, full)| !full.starts_with(crate::job::PREFIX))
        .collect();
    let mut seen: Vec<&str> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut passed: Vec<&str> = Vec::new();
    for (object, full) in &refs {
        if seen.contains(object) {
            continue;
        }
        seen.push(object);
        let held = git_line(
            root,
            &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", object)],
            None,
        )
        .and_then(|commit| read_job(root, &commit, full).map(|job| (commit, job)));
        match held {
            Ok((commit, job)) => {
                if !is_removed(root, &commit) {
                    names.push(job.name);
                } else {
                    // A tip that says removed is not believed on a ref that is not as `wb` writes it (#329).
                    for (_, full) in refs.iter().filter(|(o, _)| o == object) {
                        let name = full.strip_prefix(PREFIX).unwrap_or(full);
                        let unknown = match crate::stamps::not_as_written(root, name) {
                            Ok(None) => continue,
                            Ok(Some(why)) | Err(why) => why,
                        };
                        let _ = writeln!(
                            err,
                            "wb plan list: whether the plan {} is removed is unknown: {}.",
                            crate::issue::shown(name),
                            unknown
                        );
                    }
                }
            }
            Err(_) => passed.extend(refs.iter().filter(|(o, _)| o == object).map(|(_, name)| *name)),
        }
    }
    names.sort();
    names.dedup();
    for name in &names {
        let _ = writeln!(out, "{}", crate::issue::shown(name));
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

/// The text of the acceptance of `name` in the working tree, where it is a plain file of UTF-8.
fn accepted_in_tree(root: &str, name: &str) -> Option<String> {
    let (_, accepted) = files_of(name);
    plain(root, &accepted).and_then(|body| String::from_utf8(body).ok())
}

/// The state of a plan whose plan's file is `bytes` and whose acceptance is `body`, by its acceptance and its sources;
/// the planner's stamps are read after, by the caller, where it is accepted. `Ok((by, time))` where it is accepted, else
/// the state's words.
fn state_of(root: &str, name: &str, plan: &Plan, bytes: &[u8], body: Option<&str>) -> Result<(String, String), String> {
    let Some(body) = body else {
        return Err("not accepted".to_string());
    };
    if line_of(body, "sha256") != Some(crate::manifest::hash_bytes(bytes).as_str()) {
        return Err("not accepted (edited after the acceptance)".to_string());
    }
    let time = accepted_time(body);
    if source_after(&plan.job, &time) {
        return Err("not accepted (a job added after the acceptance)".to_string());
    }
    // The acceptance is its signed tag (#235), and counts for nothing without `.watchbill/signers` (#323). A source
    // added after it is named first, as #290 says it: the tag of such an acceptance names another job too.
    if let crate::signers::Signed::Void(why) =
        crate::signers::file_signed(root, &crate::signers::load(root), name, bytes, body)
    {
        return Err(format!("not accepted ({})", why));
    }
    Ok((line_of(body, "by").unwrap_or("").to_string(), time))
}

/// Whether the newest source of the plan of `issue` has changed since `wb plan add` of 0.12.0 took it in (#240): the line that says
/// so, or `None`. Only a source that `issue_text` of `watchbill.yml` read is looked at: its source is that pattern with
/// the issue filled, as `--from` writes it, or as a person who pipes the text in gives it with `--source`. The plan is
/// the one named `issue`, or `<tracker>/<plan>` as `--from` names it. The pattern is run as `wb add --from` runs it,
/// through the cap of a text file, and its text is hashed as a blob; nothing is written, and nothing is taken in.
pub(crate) fn changed_source(root: &str, issue: &str) -> Result<Option<String>, String> {
    if !crate::prompt::is_plain_name(issue) {
        return Ok(None);
    }
    let Some(pattern) = crate::prompt::pattern_of(root, "issue_text").map_err(|why| why.to_string())? else {
        return Ok(None);
    };
    let filled = pattern.replace("{issue}", issue);
    let mut names = vec![issue.to_string()];
    if let Ok(tracker) = crate::starter::settings(root)?.text(&[Part::from("tracker")]) {
        names.push(format!("{}/{}", tracker, issue));
    }
    for name in names {
        let Some(plan) = plan_of(root, &name).filter(|plan| !plan.removed) else {
            continue;
        };
        let Some(source) = plan.job.sources.last().filter(|source| source.source == filled) else {
            continue;
        };
        let bytes = crate::starter::run_capped(root, "issue_text", &filled, crate::bounded::TEXT_CAP)?;
        let now = git_line(root, &["hash-object", "-t", "blob", "--stdin"], Some(&bytes))?;
        if now == source.hash {
            return Ok(None);
        }
        let short: String = source.hash.chars().take(12).collect();
        return Ok(Some(format!(
            "job changed: `issue_text` prints other text now than the job {} of the plan {}, taken in on {}. wb status takes nothing in: `wb add` takes the new text in as a job",
            short, name, source.time
        )));
    }
    Ok(None)
}

/// The hash of each source of the plan of `name`, in the order they were added: the job's hash, which the tag of an
/// acceptance names (#235). None where there is no plan of the name, or it is removed.
pub(crate) fn source_hashes(root: &str, name: &str) -> Vec<String> {
    match plan_of(root, name) {
        Some(plan) if !plan.removed => plan.job.sources.iter().map(|source| source.hash.clone()).collect(),
        _ => Vec::new(),
    }
}

/// The hash of each source of the plan that the commit `commit` holds, in the order they were added: none where it
/// holds no job, or a removed one. Read by the commit's id, so that what `stamps::read` walked is what is read (the
/// review of #328).
pub(crate) fn source_hashes_at(root: &str, commit: &str) -> Vec<String> {
    match read_job(root, commit, commit) {
        Ok(job) if !is_removed(root, commit) => job.sources.iter().map(|source| source.hash.clone()).collect(),
        _ => Vec::new(),
    }
}

/// `wb plan show <name>` in the repository at `root`: the plan's names, its sources, its plan's file and its state.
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
    // A tip that says removed is not believed on a ref that is not as `wb` writes it (#329): the plan is unknown.
    if plan_of(root, name).is_some_and(|plan| plan.removed) {
        match crate::stamps::not_as_written(root, name) {
            Ok(None) => {}
            Ok(Some(why)) => {
                let _ = write!(
                    out,
                    "plan {}\n{}\nstate: unknown (whether the plan is removed cannot be told from a ref that is not as wb writes it)\n",
                    crate::issue::shown(name),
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
    let shown = crate::issue::shown;
    let mut text = format!(
        "plan {}\nnames: {}\n",
        shown(name),
        plan.job
            .names
            .iter()
            .map(|name| shown(name))
            .collect::<Vec<_>>()
            .join(", ")
    );
    for (at, source) in plan.job.sources.iter().enumerate() {
        text.push_str(&format!(
            "job {}: {}  from {}  {}  level {}  by {}  {}\n",
            at + 1,
            shown(&source.hash),
            shown(&source.source),
            if source.kept { "kept" } else { "hash only" },
            shown(&source.level),
            shown(&source.by),
            shown(&source.time)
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
    if !crate::issue::is_name(name) {
        text.push_str(&format!(
            "plan's file: none, as {} is not a plan's name (letters, digits, '.', '_' and '-'), until point 15\nstate: not planned\n",
            shown(name)
        ));
        let _ = out.write_all(text.as_bytes());
        return 0;
    }
    let (file, _) = files_of(name);
    // Where `wb status` reads it: the plan's branch, by the pattern `branch`; with no branch of it, the working tree.
    let pattern = match crate::prompt::pattern_of(root, "branch") {
        Ok(pattern) => pattern.unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string()),
        Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}", why)),
    };
    let (bytes, body) = match crate::status::file_of_issue(root, name, &pattern) {
        Some((full, bytes, body)) => {
            text.push_str(&format!("plan's file: {}, read from {}\n", file, shown(&full)));
            (bytes, body)
        }
        None => match plain(root, &file) {
            Some(bytes) => {
                text.push_str(&format!("plan's file: {}, read from the working tree\n", file));
                (bytes, accepted_in_tree(root, name))
            }
            None => {
                text.push_str(&format!(
                    "plan's file: {}, on no branch of {} and not in the working tree\n",
                    file,
                    shown(name)
                ));
                text.push_str(&format!("state: not planned ({} is not there)\n", file));
                let _ = out.write_all(text.as_bytes());
                return 0;
            }
        },
    };
    if bytes.len() as u64 > crate::issue::MAX_BYTES {
        return crate::refusal::limit(
            err,
            COMMAND,
            format_args!("{} is larger than 1 MiB, and a plan's file is not", file),
        );
    }
    let state = match state_of(root, name, &plan, &bytes, body.as_deref()) {
        Err(words) => words,
        // A planner round after the acceptance voids it (the owner, 2026-11-24): its stamp is read whole, from the
        // job's ref (#236).
        // On a plan's ref that is not as `wb` writes it, the acceptance counts as void (the review of #328).
        Ok(_) if broken.is_some() => {
            "not accepted (nothing on the plan's ref counts, as the line above says)".to_string()
        }
        Ok((by, time)) => match planned_again(root, name, &time) {
            Err(why) => return crate::refusal::limit(err, COMMAND, format_args!("{}", why)),
            Ok(true) => "not accepted (planned again after the acceptance)".to_string(),
            Ok(false) => format!("accepted by {} at {}", shown(&by), shown(&time)),
        },
    };
    text.push_str(&format!("state: {}\n\n", state));
    let file_text = String::from_utf8_lossy(&bytes);
    for line in file_text.split_inclusive('\n') {
        let (body, end) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        if body.chars().any(|c| crate::issue::is_unsafe(c, true) && c != '\t') {
            text.push_str(&shown(body));
        } else {
            text.push_str(body);
        }
        text.push_str(end);
    }
    let _ = out.write_all(text.as_bytes());
    0
}

/// Refuses a plan whose name is not a plan's name: it has no plan's file until point 15.
fn issue_name(name: &str, command: &str, err: &mut dyn Write) -> Result<(), i32> {
    if crate::issue::is_name(name) {
        return Ok(());
    }
    Err(crate::refusal::limit(
        err,
        command,
        format_args!(
            "the plan {} has no plan's file: its name is not a plan's name (letters, digits, '.', '_' and '-'), and until point 15 a plan's file is named by one. Nothing written.",
            crate::issue::shown(name)
        ),
    ))
}

/// `wb plan accept <name> [--no-commit]`: the acceptance of the plan's plan's file, as `wb accept` made it (point 13).
pub fn accept(root: &str, name: &str, commit: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    const COMMAND: &str = "wb plan accept";
    // A plan that is there must not be removed; a name with no plan is a plan's file written by hand (#282).
    if plan_of(root, name).is_some() {
        if let Err(code) = live_plan(root, name, COMMAND, err) {
            return code;
        }
    }
    if let Err(code) = issue_name(name, COMMAND, err) {
        return code;
    }
    // On a plan's ref that is not as `wb` writes it, an acceptance would count for nothing at once (the review of #328).
    match crate::stamps::not_as_written(root, name) {
        Ok(None) => {}
        Ok(Some(why)) | Err(why) => {
            return crate::refusal::limit(
                err,
                COMMAND,
                format_args!("{}. An acceptance would count for nothing. Nothing written.", why),
            );
        }
    }
    crate::issue::accept_as(COMMAND, root, name, commit, out, err)
}

/// `wb accept <name>` where the plan's file is not accepted (#290, #282): `Some(2)` with the words that name
/// `wb plan accept`, where a plan of the name is there and its plan's file is not accepted (by its hash, its sources
/// and a planner round after it), or where there is no plan and the file is not accepted as it stands; `None` where it
/// is accepted, and `wb accept` accepts the work.
pub fn accept_word(root: &str, name: &str, err: &mut dyn Write) -> Option<i32> {
    let said = |err: &mut dyn Write, what: &str| {
        let _ = writeln!(
            err,
            "wb accept: {} {}. The plan's file is accepted with `wb plan accept {}`; wb accept is the acceptance of the work (#282). Nothing written.",
            crate::issue::shown(name),
            what,
            name
        );
        Some(2)
    };
    let Some(plan) = plan_of(root, name).filter(|plan| !plan.removed) else {
        return if crate::issue::is_accepted(std::path::Path::new(root), name) {
            None
        } else {
            said(err, "is not accepted")
        };
    };
    let (file, _) = files_of(name);
    let body = accepted_in_tree(root, name);
    let accepted = match plain(root, &file).map(|bytes| state_of(root, name, &plan, &bytes, body.as_deref())) {
        // A stamp that cannot be read leaves it to `wb accept`, which refuses an acceptance that is there; a plan's ref
        // that is not as `wb` writes it voids the acceptance (the review of #328).
        Some(Ok((_, time))) => match planned_again(root, name, &time) {
            Ok(again) => !again,
            Err(_) => crate::stamps::not_as_written(root, name).map_or(true, |broken| broken.is_none()),
        },
        _ => false,
    };
    if accepted {
        return None;
    }
    said(err, "is a plan, and it is not accepted")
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

/// `wb plan edit <name>`: opens the plan's plan's file in the editor git would use, and commits the edit alone.
pub fn edit(root: &str, name: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    const COMMAND: &str = "wb plan edit";
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, COMMAND, why);
    if let Err(code) = live_plan(root, name, COMMAND, err) {
        return code;
    }
    if let Err(code) = issue_name(name, COMMAND, err) {
        return code;
    }
    if let Err(why) = crate::starter::held(root) {
        return limit(err, format!("{}. Nothing opened, nothing written.", why));
    }
    let (file, _) = files_of(name);
    let Some(before) = plain(root, &file) else {
        return limit(err, format!("{} is not there, or is not a plain file: the planner writes it, with wb start planner {}. Nothing opened.", file, name));
    };
    // It is committed alone, on the plan's branch, from the file as `HEAD` has it: what `wb accept` checks before a commit.
    if let Err(crate::issue::NotReady::Fault(why) | crate::issue::NotReady::Guard(why)) =
        crate::issue::ready_to_commit(root, name)
    {
        return limit(err, format!("{} Nothing opened, nothing written.", why.trim_end()));
    }
    let editor = match editor(root) {
        Ok(editor) => editor,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let path = Path::new(root).join(&file);
    let _ = writeln!(out, "{}: opens {} in {}.", COMMAND, file, crate::issue::shown(&editor));
    let _ = out.flush();
    if let Err(why) = run_editor(root, &editor, &path) {
        let left = if why.starts_with("the editor ended") {
            format!(" Nothing committed: {} is left as the editor left it.", file)
        } else {
            " Nothing committed.".to_string()
        };
        return limit(err, format!("{}.{}", why, left));
    }
    let Some(after) = plain(root, &file) else {
        return limit(
            err,
            format!("{} is not a plain file after the editor. Nothing committed.", file),
        );
    };
    if after == before {
        crate::refusal::inform(
            out,
            format_args!("{}: nothing changed in {}. Nothing committed.", COMMAND, file),
        );
        return 0;
    }
    match crate::issue::read(&path) {
        Err(why) => {
            let why = why.replace(&format!("{}/", root.trim_end_matches('/')), "");
            return limit(
                err,
                format!(
                    "{} no longer holds its form: {}. Nothing committed: the edit is left in the working tree.",
                    file,
                    why.trim_end_matches('.')
                ),
            );
        }
        // As `wb plan accept` holds it: the file names the plan's issue.
        Ok(read) if read.issue != name => {
            return limit(
                err,
                format!(
                    "{} says the plan is {}, not {}. Nothing committed: the edit is left in the working tree.",
                    file,
                    crate::issue::shown(&read.issue),
                    name
                ),
            );
        }
        Ok(_) => {}
    }
    let held_before = accepted_in_tree(root, name).is_some();
    let message = format!("Edit the plan's file ({})", name);
    let _ = writeln!(
        out,
        "{}: will commit {} alone, with the message \"{}\".",
        COMMAND, file, message
    );
    crate::interrupt::writing();
    if let Err(why) = git(root, &["commit", "-q", "--only", "-m", &message, "--", &file], None) {
        return limit(
            err,
            format!("the commit failed: {}. The edit is left in the working tree.", why),
        );
    }
    let held = git_line(
        root,
        &["diff-tree", "--no-commit-id", "--name-only", "-r", "--root", "HEAD"],
        None,
    )
    .unwrap_or_default();
    let short = git_line(root, &["rev-parse", "--short", "HEAD"], None).unwrap_or_default();
    if held.lines().any(|path| path != file) {
        return limit(err, format!("the commit {} is not alone: a hook of git added files to it. Nothing more is done: undo or amend it as you decide.", short));
    }
    if held_before {
        if crate::refusal::quiet() {
            // Said with `-q` too: the acceptance no longer holds, and the person has to accept again.
            let _ = writeln!(out, "{}: an acceptance of {} before holds no longer.", COMMAND, file);
        }
        crate::refusal::inform(
            out,
            format_args!(
                "{}: committed {} alone ({}). An acceptance of the file before holds no longer.",
                COMMAND, file, short
            ),
        );
    } else {
        crate::refusal::inform(out, format_args!("{}: committed {} alone ({}).", COMMAND, file, short));
    }
    0
}

/// `wb plan remove <name>`: a marker added after the plan's commit, every name moved to it, nothing rewritten.
/// `state` is this machine's state folder, where the views kept are.
pub fn remove(root: &str, name: &str, state: Option<&Path>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    const COMMAND: &str = "wb plan remove";
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, COMMAND, why);
    let plan = match live_plan(root, name, COMMAND, err) {
        Ok(plan) => plan,
        Err(code) => return code,
    };
    if let Err(why) = crate::starter::held(root) {
        return limit(err, format!("{}. Nothing written.", why));
    }
    // A role's work on it that is not done: a branch of the name in the flow, or a view kept on this machine.
    let pattern = match crate::prompt::pattern_of(root, "branch") {
        Ok(pattern) => pattern.unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string()),
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let Some(default) = crate::status::default_branch(root) else {
        return limit(
            err,
            "no default branch was found, so whether work on the plan is not done cannot be told. Nothing written."
                .to_string(),
        );
    };
    let flow = match crate::status::in_flow(root, &default, &pattern) {
        Ok(flow) => flow,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    // Every name of the plan is moved, so the work under each that is a plan's name is looked at.
    let names: Vec<&String> = plan
        .job
        .names
        .iter()
        .filter(|each| crate::issue::is_name(each))
        .collect();
    let mut holding: Vec<String> = flow
        .iter()
        .filter_map(|full| {
            full.strip_prefix("refs/heads/")
                .or_else(|| full.strip_prefix("refs/remotes/origin/"))
                .map(|branch| (full, branch))
        })
        .filter(|(_, branch)| names.iter().any(|each| crate::status::is_of(&pattern, each, branch)))
        .map(|(full, _)| format!("the branch {} holds work that {} does not", full, default))
        .collect();
    if let Some(state) = state {
        for each in &names {
            let kept = crate::kept::count(root, state, each);
            if kept > 0 {
                let of = if names.len() > 1 {
                    crate::issue::shown(each)
                } else {
                    "it".to_string()
                };
                holding.push(format!(
                    "this machine keeps {} view{} of {} with work not taken back",
                    kept,
                    if kept == 1 { "" } else { "s" },
                    of
                ));
            }
        }
    }
    if !holding.is_empty() {
        return limit(
            err,
            format!(
                "a role's work on the plan {} is not done: {}. Nothing written.",
                crate::issue::shown(name),
                holding.join("; ")
            ),
        );
    }
    let by = match (identity(root, "user.name"), identity(root, "user.email")) {
        (Ok(user), Ok(email)) => format!("{} <{}>", user, email),
        (Err(why), _) | (_, Err(why)) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let Ok(seconds) = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_secs())
    else {
        return limit(
            err,
            "the clock of this machine reads before 1970 or cannot be read. Nothing written.".to_string(),
        );
    };
    // The commit is signed by a key with `accept`, and the ref is as `wb` writes it (#327): before anything is written.
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, format!("{}. Nothing written.", why.trim_end_matches('.'))),
    };
    if let Err(why) = ref_fault(root, &format!("{}{}", PREFIX, name)) {
        return limit(err, format!("{}. Nothing written.", why));
    }
    let marker = format!("by: {}\ntime: {}\n", by, crate::prompt::utc(seconds));
    let moved: Vec<String> = match git_line(
        root,
        &[
            "for-each-ref",
            "--points-at",
            &plan.commit,
            "--format=%(refname)",
            PREFIX,
        ],
        None,
    ) {
        Ok(listed) => listed.lines().map(str::to_string).collect(),
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let _ = writeln!(out, "It writes:");
    let _ = writeln!(out, "  the marker {} of the plan:", REMOVED);
    for line in marker.lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(out, "  a tree of what the plan's commit holds, and {}", REMOVED);
    let _ = writeln!(out, "  a commit after {}, {}", plan.commit, signed_line(&signing));
    for full in &moved {
        let _ = writeln!(out, "  the ref {} moved to it from that commit", full);
    }
    // The stamps of a plan removed do not count (WB-BUILD-164): said before anything is written (#329).
    for full in &moved {
        let ledger = match crate::stamps::read(root, full.strip_prefix(PREFIX).unwrap_or(full)) {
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
        // The rounds made before the plan was added, with `job: none`, count again once it is removed.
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
    let tree = match mktree(root, &top) {
        Ok(tree) => tree,
        Err(why) => return failed(err, why),
    };
    let message = format!("plan remove {}\n", name);
    let commit = match git_line(
        root,
        &["commit-tree", "-S", &tree, "-p", &plan.commit],
        Some(message.as_bytes()),
    ) {
        Ok(commit) => commit,
        Err(why) => return failed(err, why),
    };
    if let Err(why) = check_signed(root, &commit, &signing) {
        return failed(err, why);
    }
    if let Err(why) = move_refs(root, &moved, None, &plan.commit, &commit) {
        return failed(err, why);
    }
    for full in &moved {
        crate::refusal::inform(out, format_args!("Wrote {}: moved to commit {}.", full, commit));
    }
    0
}

/// `tester 2, review 1`: each role with its number of rounds.
fn per_role(roles: &[(String, u64)]) -> String {
    roles
        .iter()
        .map(|(role, count)| format!("{} {}", crate::issue::shown(role), count))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The text of a plan for its planner (#290, decision 1): every source in the order it was added. One source whose
/// text is kept is that text as it is; otherwise each is under a line that names it, and a source not kept says so.
/// `None` where there is no plan of `name`, or it is removed.
pub(crate) fn planner_text(root: &str, name: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(plan) = plan_of(root, name).filter(|plan| !plan.removed) else {
        return Ok(None);
    };
    let text_of = |hash: &str| {
        git(
            root,
            &["cat-file", "blob", &format!("{}:sources/{}", plan.commit, hash)],
            None,
        )
    };
    if let [source] = plan.job.sources.as_slice() {
        if source.kept {
            return text_of(&source.hash)
                .map(Some)
                .map_err(|why| format!("the text of the plan {} cannot be read: {}", name, why));
        }
    }
    let mut text = Vec::new();
    for (at, source) in plan.job.sources.iter().enumerate() {
        let shown = crate::issue::shown(&source.source);
        if !source.kept {
            text.extend_from_slice(
                format!(
                    "--- job {}: {}, from {}: hash only: its text is not kept ---\n",
                    at + 1,
                    source.hash,
                    shown
                )
                .as_bytes(),
            );
            continue;
        }
        text.extend_from_slice(format!("--- job {}: {}, from {} ---\n", at + 1, source.hash, shown).as_bytes());
        let body =
            text_of(&source.hash).map_err(|why| format!("the text of the plan {} cannot be read: {}", name, why))?;
        text.extend_from_slice(&body);
        if !body.ends_with(b"\n") {
            text.push(b'\n');
        }
    }
    if text.len() as u64 > crate::bounded::TEXT_CAP {
        return Err(format!("the jobs of the plan {} are over 1 MiB together", name));
    }
    Ok(Some(text))
}
