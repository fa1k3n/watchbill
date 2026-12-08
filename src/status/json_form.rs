//! `wb status --format json` (#378), format 1: one JSON object to a line. It gathers what the long form does, from the
//! same `Found` of each plan, and writes it with `crate::json`; there is no second way of finding a fact. The strings
//! are the values as they are, never as the long form escapes them: JSON escapes every character itself. No word of a
//! session is in a line (the owner, 2026-11-30): a needs_person is the role and the round of the session that asked, and
//! a reason is a fixed word; `wb status <plan>` gives the words.
//!
//! The first line is the repository. Then each plan, in the order of the long form (the plans that wait for a person,
//! then those in the flow, then those done), then the jobs in no plan, then the plans that could not be read, then the
//! refs that are not jobs, each as a line of its kind. No colour, no hint: the form is plumbing, and a later `wb` only
//! adds fields.

use super::Found;
use crate::json::Value;
use std::path::Path;

/// The number of the format. A field that changes its meaning or goes away is the next number, which the owner decides.
const FORMAT: u64 = 1;

/// A plan that could not be read, as it is and not escaped.
pub(super) struct NotRead {
    pub number: String,
    pub why: String,
    /// Its branch, where it has one.
    pub branch: Option<String>,
}

/// What `status` gathered, as the long form prints it.
pub(super) struct Gathered<'a> {
    pub root: &'a str,
    /// The ref of the default branch.
    pub default: &'a str,
    pub state: Option<&'a Path>,
    /// The plans that could not be read.
    pub failed: &'a [NotRead],
    /// The jobs in no plan.
    pub added: &'a [crate::job::Listed],
    /// The refs that are not jobs that were read, each as how it is shown, why, and its whole refname as git lists it.
    pub added_failed: &'a [(String, String, String)],
}

/// The first line of the form, the repository, ending in a line feed.
pub(super) fn repository_line(gathered: &Gathered) -> String {
    repository(gathered).line()
}

/// The line of one plan that was read, ending in a line feed. `status` writes the plans by heading, in the order of
/// the long form, then by stage and number, each as soon as every plan before it is read (#570).
pub(super) fn plan_line(gathered: &Gathered, found: &Found) -> String {
    plan(gathered, found).line()
}

/// The lines after the plans, each ending in a line feed: the jobs in no plan, the plans that could not be read, and
/// the refs that are not jobs.
pub(super) fn tail(gathered: &Gathered) -> String {
    let mut text = String::new();
    for job in gathered.added {
        text.push_str(&job_line(job).line());
    }
    for failed in gathered.failed {
        text.push_str(&not_read_plan(failed, gathered.state.is_some()).line());
    }
    for (_, why, full) in gathered.added_failed {
        text.push_str(&ref_line(full, why).line());
    }
    text
}

/// The heading of the long form that a plan is under.
pub(super) fn heading_of(found: &Found) -> &'static str {
    if found.closed.is_some() {
        super::DONE
    } else if found.person_move().is_some() {
        super::WAITING
    } else {
        super::FLOW
    }
}

fn text(text: &str) -> Value {
    Value::Text(text.to_string())
}

fn number(value: &str) -> Value {
    value.parse::<u64>().map_or(Value::Null, Value::Number)
}

/// The first line: the default branch, what the repository is pinned to and whether the installed `wb` is that, and the
/// paths whose change can change what `wb status` prints.
fn repository(gathered: &Gathered) -> Value {
    let root = gathered.root;
    let default = gathered
        .default
        .strip_prefix("refs/remotes/origin/")
        .or_else(|| gathered.default.strip_prefix("refs/heads/"))
        .unwrap_or(gathered.default);
    let document = crate::starter::settings(root).ok();
    let read = |key: &str| {
        document
            .as_ref()
            .and_then(|document| document.text(&[crate::yamlfile::Part::from(key)]).ok())
    };
    let (version, revision) = (read("watchbill"), read("revision"));
    let installed = crate::manifest::revision_hash(crate::manifest::PACKAGE_FOLDER).ok();
    let is_pinned = version.as_deref() == Some(crate::VERSION) && installed.is_some() && installed == revision;
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("repository")),
        ("default_branch", text(default)),
        (
            "pinned",
            Value::object(vec![
                ("version", Value::text_or_null(version.as_deref())),
                ("revision", Value::text_or_null(revision.as_deref())),
            ]),
        ),
        ("installed_is_pinned", Value::Bool(is_pinned)),
        ("watch", Value::texts(&watch(root, gathered.state))),
    ])
}

/// The paths whose change can change what `wb status` prints: the refs of the jobs, the plans and the branches, the
/// notes ref, the file of packed refs (shared by the worktrees), the `HEAD` of the worktree `wb` runs in, `watchbill.yml` and the plans' folder of the working tree (what
/// `plan::state_for` reads), and the state folder of this machine, where the sessions and the views are kept. From the
/// root of the repository where they are in it, else absolute.
fn watch(root: &str, state: Option<&Path>) -> Vec<String> {
    // The refs are shared by the worktrees of a repository; `HEAD` is the one of the worktree `wb` runs in.
    let dir = |flag: &str| {
        super::git(root, &["rev-parse", "--path-format=absolute", flag])
            .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
            .filter(|folder| !folder.is_empty())
            .unwrap_or_else(|| format!("{}/.git", root))
    };
    let inside_root = |folder: String| match folder.strip_prefix(&format!("{}/", root.trim_end_matches('/'))) {
        Some(inside) => inside.to_string(),
        None => folder,
    };
    let (folder, own) = (inside_root(dir("--git-common-dir")), inside_root(dir("--git-dir")));
    let mut paths: Vec<String> = [
        crate::job::PREFIX,
        crate::plan::PREFIX,
        crate::notes::REF,
        "refs/heads/",
        "refs/remotes/origin/",
    ]
    .iter()
    .map(|name| format!("{}/{}", folder, name.trim_end_matches('/')))
    .collect();
    paths.push(format!("{}/packed-refs", folder));
    paths.push(format!("{}/HEAD", own));
    paths.push("watchbill.yml".to_string());
    paths.push(".watchbill/plans".to_string());
    if let Some(state) = state {
        paths.push(state.join("watchbill").display().to_string());
    }
    paths
}

/// One line of a plan that was read.
fn plan(gathered: &Gathered, found: &Found) -> Value {
    let (root, number_of) = (gathered.root, found.number.as_str());
    let person = found.person_move();
    // Where no state folder is known, nothing of the sessions is: null, not an empty list.
    let (running, kept) = match gathered.state {
        Some(state) => (running_of(root, state, number_of), kept_of(root, state, number_of)),
        None => (Value::Null, Value::Null),
    };
    let mut fields = vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("plan")),
        ("number", text(number_of)),
        ("branch", Value::text_or_null(found.branch.as_deref())),
        ("stage", Value::text_or_null(found.stage().map(|stage| stage.0))),
        (
            "move",
            // The same word as `waits_for` names: a person moves where it names the person.
            match (&found.closed, person, found.next) {
                (Some(_), _, _) => Value::Null,
                // A session of the plan runs: its role moves, never a person (#704).
                (None, _, _) if !found.running.is_empty() => text("agent"),
                // A needs_person with no question open is the next round's move (#557).
                (None, None, _) if found.next_round().is_some() => text("agent"),
                (None, Some(_), _) | (None, None, Some(super::PERSON)) => text("person"),
                (None, None, _) => text("agent"),
            },
        ),
        ("person_move", Value::text_or_null(person.map(person_word))),
        ("waits_for", waits_for(found)),
        ("changes", Value::texts(&found.changes)),
        ("questions", Value::texts(&found.questions)),
        ("answered", Value::texts(&found.answered)),
        (
            "needs_person",
            found.asked_by.as_ref().map_or(Value::Null, |(role, round)| {
                Value::object(vec![
                    ("role", text(role)),
                    ("round", round.map_or(Value::Null, Value::Number)),
                ])
            }),
        ),
        // The newest review (#639): its round, the findings open where they were read, and whether a fixer's round of
        // its number came after it.
        (
            "review",
            found.review.map_or(Value::Null, |(round, fixed)| {
                Value::object(vec![
                    ("round", Value::Number(round)),
                    ("findings_open", found.findings_open.map_or(Value::Null, Value::Number)),
                    ("fixer_after", Value::Bool(fixed)),
                ])
            }),
        ),
        ("unpushed", Value::Number(found.unpushed)),
        ("jobs", jobs_of(root, number_of)),
        (
            "rounds",
            Value::Array(
                found
                    .rounds
                    .iter()
                    .map(|(role, round, message, end)| round_line(role, *round, message, end))
                    .collect(),
            ),
        ),
        ("running", running),
        ("kept", kept),
        ("not_read", Value::Null),
    ];
    // A field only a plan with an amended answer has (#553): the names of the questions, as `54.tester.q2`.
    if !found.amended.is_empty() {
        let at = fields
            .iter()
            .position(|(name, _)| *name == "questions")
            .map_or(0, |at| at + 1);
        fields.insert(at, ("amended", Value::texts(&found.amended)));
    }
    Value::object(fields)
}

/// The jobs of the plan as its `plan.yml` lists them, in its order: the name, or null, and the whole hash (#516).
fn jobs_of(root: &str, number_of: &str) -> Value {
    Value::Array(
        crate::plan::named_sources(root, number_of)
            .iter()
            .map(|(name, hash)| {
                Value::object(vec![
                    ("name", Value::text_or_null(name.as_deref())),
                    ("hash", text(hash)),
                ])
            })
            .collect(),
    )
}

/// The sessions of this machine that run on the plan.
fn running_of(root: &str, state: &Path, number_of: &str) -> Value {
    Value::Array(
        crate::clean::running(root, state, number_of)
            .iter()
            .map(|running| {
                Value::object(vec![
                    ("role", text(&running.role)),
                    ("round", number(&running.round)),
                    // The lines of a start hold no runner: it is not known here.
                    ("runner", Value::Null),
                    ("since", running.since.map_or(Value::Null, Value::Number)),
                    (
                        "quiet",
                        match &running.quiet {
                            Some(Ok(quiet)) => Value::Number(*quiet),
                            _ => Value::Null,
                        },
                    ),
                ])
            })
            .collect(),
    )
}

/// The views of this machine kept with work not taken back.
fn kept_of(root: &str, state: &Path, number_of: &str) -> Value {
    Value::Array(
        crate::clean::scan(root, state, number_of)
            .iter()
            .map(|view| {
                Value::object(vec![
                    ("role", text(&view.role)),
                    ("round", number(&view.round)),
                    ("view", text(&view.folder.display().to_string())),
                    ("uncommitted", Value::texts(&view.raw_uncommitted)),
                    (
                        "commits",
                        Value::Array(
                            view.commits
                                .iter()
                                .map(|(commit, _)| Value::object(vec![("commit", text(commit))]))
                                .collect(),
                        ),
                    ),
                    ("unread", Value::text_or_null(view.unread.as_deref())),
                ])
            })
            .collect(),
    )
}

/// The word for why a person must move, where the short form has a letter (#284).
fn person_word(letter: char) -> &'static str {
    match letter {
        'Q' => "question",
        'N' => "needs_person",
        'W' => "waits",
        'P' => "accept",
        _ => "look",
    }
}

/// Who the plan waits for: `person` with a fixed word for why (`question`, `needs_person`, `answer`, `accept`, `look`)
/// and, where one names it, the question or the answer; or the role a needs_person with no question open hands the
/// plan to, by the order of the roles with the round `wb start` gives it (#639), with the word `needs_person` (#557); or
/// the role that an answer waits for, with the word `answer` and its name; or the role whose step follows the stage (`Found::next`, from the rule table), with no reason; or `person`
/// with the reason `rounds` after the fix of the last round of review. Null where the plan is done or no role follows.
/// It agrees with `move`, but for the planner's next round after a needs_person: a person starts it (`move` is
/// `person`, `person_move` `look`), and it names the planner, whose round it is (#557). While a session of the plan
/// runs, it names that session's role, with no reason and no name (#704); no other word of a session is here.
fn waits_for(found: &Found) -> Value {
    let of = |role: &str, reason: Option<&str>, name: Option<&str>| {
        Value::object(vec![
            ("role", text(role)),
            ("reason", Value::text_or_null(reason)),
            ("name", Value::text_or_null(name)),
        ])
    };
    if found.closed.is_some() {
        return Value::Null;
    }
    // A session of the plan runs: the plan waits for its role, the newest that runs, with no reason (#704).
    if let Some((role, _)) = found.running.last() {
        return of(role, None, None);
    }
    // The planner's next round, which a person starts (#557).
    if let (Some('L'), Some((role @ "planner", _))) = (found.person_move(), found.next_round()) {
        return of(role, Some("needs_person"), None);
    }
    match found.person_move() {
        Some('Q') => of("person", Some("question"), found.questions.first().map(String::as_str)),
        Some('N') => of("person", Some("needs_person"), None),
        Some('W') => of(
            "person",
            Some("answer"),
            found.waits.as_ref().map(|(_, name)| name.as_str()),
        ),
        Some('P') => of("person", Some("accept"), None),
        Some(_) => of("person", Some("look"), None),
        // A needs_person with no question open waits for the role the order of the roles gives, as `wb start` would
        // start it (#557, #639).
        None if found.next_round().is_some() => of(
            found.next_round().map_or(super::PERSON, |(role, _)| role),
            Some("needs_person"),
            None,
        ),
        None => match (&found.waits, found.next) {
            (Some((role, name)), _) => of(role, Some("answer"), Some(name)),
            (None, Some(super::PERSON)) => of(super::PERSON, Some("rounds"), None),
            (None, Some(role)) => of(role, None, None),
            (None, None) => Value::Null,
        },
    }
}

/// One round that counts: its role and number, the model and the time its stamp holds, and from its signed end how long
/// it ran (`ran`, null where the end holds no `seconds:`, #680) and how it ended (`end`, #415).
fn round_line(role: &str, round: u64, message: &str, end: &crate::ends::Said) -> Value {
    let field = |name: &str| {
        let prefix = format!("{}:", name);
        message
            .lines()
            .find_map(|line| line.strip_prefix(prefix.as_str()))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    Value::object(vec![
        ("role", text(role)),
        ("round", Value::Number(round)),
        ("model", Value::text_or_null(field("model").as_deref())),
        ("ran", end.seconds.map_or(Value::Null, Value::Number)),
        ("time", Value::text_or_null(field("time").as_deref())),
        ("end", text(end.word)),
    ])
}

/// A plan that could not be read: nothing on its ref counts, and a person must look.
fn not_read_plan(failed: &NotRead, state_known: bool) -> Value {
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("plan")),
        ("number", text(&failed.number)),
        ("branch", Value::text_or_null(failed.branch.as_deref())),
        ("stage", Value::Null),
        ("move", text("person")),
        ("person_move", text("look")),
        (
            "waits_for",
            Value::object(vec![
                ("role", text(super::PERSON)),
                ("reason", text("look")),
                ("name", Value::Null),
            ]),
        ),
        ("changes", Value::Array(Vec::new())),
        ("questions", Value::Array(Vec::new())),
        ("answered", Value::Array(Vec::new())),
        ("needs_person", Value::Null),
        ("review", Value::Null),
        ("unpushed", Value::Number(0)),
        ("jobs", Value::Array(Vec::new())),
        ("rounds", Value::Array(Vec::new())),
        (
            "running",
            if state_known {
                Value::Array(Vec::new())
            } else {
                Value::Null
            },
        ),
        (
            "kept",
            if state_known {
                Value::Array(Vec::new())
            } else {
                Value::Null
            },
        ),
        ("not_read", text(&failed.why)),
    ])
}

/// A job in no plan: its name as it is (null where it has none), its whole hash and its source as they are.
fn job_line(job: &crate::job::Listed) -> Value {
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("job")),
        ("name", Value::text_or_null(job.name.as_deref())),
        ("hash", text(&job.hash)),
        ("source", text(&job.raw_source)),
    ])
}

/// A ref that is not a job that was read, with its whole refname as git lists it, raw, and why it is not read. Where the
/// refs of the jobs cannot be listed at all, the name is the prefix `refs/watchbill/jobs/`.
fn ref_line(name: &str, why: &str) -> Value {
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("ref")),
        ("ref", text(name)),
        ("not_read", text(why)),
    ])
}
