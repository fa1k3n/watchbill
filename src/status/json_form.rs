//! `wb status --format json` (#378), format 1: one JSON object to a line. It gathers what the long form does, from the
//! same `Found` of each plan, and writes it with `crate::json`; there is no second way of finding a fact. The strings
//! are the values as they are, never as the long form escapes them: JSON escapes every character itself. The one
//! exception is the reason of a needs_person, which the long form already cuts to one line (#311), and the text of a job's
//! source.
//!
//! The first line is the repository. Then each plan, in the order of the long form (the plans that wait for a person,
//! then those in the flow, then those done), then the jobs in no plan, then what could not be read, each as a line of
//! its kind. No colour, no hint: the form is plumbing, and a later `wb` only adds fields.

use super::Found;
use crate::json::Value;
use crate::kept::Ended;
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
    /// The plans, sorted as the long form sorts them, with the plans that are done among them.
    pub jobs: &'a [&'a Found],
    /// The plans that could not be read.
    pub failed: &'a [NotRead],
    /// The jobs in no plan.
    pub added: &'a [crate::job::Listed],
    /// The refs of jobs that could not be read, each as how it is shown and why.
    pub added_failed: &'a [(String, String)],
}

/// Every line of the form, each ending in a line feed.
pub(super) fn lines(gathered: &Gathered) -> String {
    let mut text = repository(gathered).line();
    // The headings of the long form, in its order.
    for heading in [super::WAITING, super::FLOW, super::DONE] {
        for found in gathered.jobs.iter().filter(|found| heading_of(found) == heading) {
            text.push_str(&plan(gathered, found).line());
        }
    }
    for job in gathered.added {
        text.push_str(&job_line(&job.shown, Some(&job.source), None).line());
    }
    for failed in gathered.failed {
        text.push_str(&not_read_plan(failed).line());
    }
    for (name, why) in gathered.added_failed {
        text.push_str(&job_line(name, None, Some(why)).line());
    }
    text
}

fn heading_of(found: &Found) -> &'static str {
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
/// notes ref, the file of packed refs, and the state folder of this machine, where the sessions and the views are kept.
/// From the root of the repository where they are in it, else absolute.
fn watch(root: &str, state: Option<&Path>) -> Vec<String> {
    let folder = super::git(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
        .filter(|folder| !folder.is_empty())
        .unwrap_or_else(|| format!("{}/.git", root));
    let folder = match folder.strip_prefix(&format!("{}/", root.trim_end_matches('/'))) {
        Some(inside) => inside.to_string(),
        None => folder,
    };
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
    if let Some(state) = state {
        paths.push(state.join("watchbill").display().to_string());
    }
    paths
}

/// One line of a plan that was read.
fn plan(gathered: &Gathered, found: &Found) -> Value {
    let (root, number_of) = (gathered.root, found.number.as_str());
    let person = found.person_move();
    let (running, kept) = match gathered.state {
        Some(state) => (
            crate::kept::running(root, state, number_of)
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
            crate::kept::scan(root, state, number_of)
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
                                    .map(|(commit, subject)| {
                                        Value::object(vec![("commit", text(commit)), ("subject", text(subject))])
                                    })
                                    .collect(),
                            ),
                        ),
                        ("unread", Value::text_or_null(view.unread.as_deref())),
                    ])
                })
                .collect(),
        ),
        None => (Vec::new(), Vec::new()),
    };
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("plan")),
        ("number", text(number_of)),
        ("branch", Value::text_or_null(found.branch.as_deref())),
        ("stage", Value::text_or_null(found.stage().map(|stage| stage.0))),
        (
            "move",
            match (&found.closed, person) {
                (Some(_), _) => Value::Null,
                (None, Some(_)) => text("person"),
                (None, None) => text("agent"),
            },
        ),
        ("person_move", Value::text_or_null(person.map(person_word))),
        ("waits_for", waits_for(found)),
        ("changes", Value::texts(&found.changes)),
        ("questions", Value::texts(&found.questions)),
        ("needs_person", Value::text_or_null(found.person.as_deref())),
        ("unpushed", Value::Number(found.unpushed)),
        (
            "rounds",
            Value::Array(
                found
                    .rounds
                    .iter()
                    .map(|(role, round, message)| round_line(gathered.state, role, *round, message))
                    .collect(),
            ),
        ),
        ("running", Value::Array(running)),
        ("kept", Value::Array(kept)),
        ("not_read", Value::Null),
    ])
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

/// Who the plan waits for: the role that the rule table names next, with no reason, or `person` with the reason that
/// the long form's line `waits for:` gives. None where the plan is done or has no next role.
fn waits_for(found: &Found) -> Value {
    let of = |role: &str, reason: Option<&str>| {
        Value::object(vec![
            ("role", text(role)),
            (
                "reason",
                Value::text_or_null(reason.filter(|reason| !reason.is_empty())),
            ),
        ])
    };
    if found.closed.is_some() {
        return Value::Null;
    }
    let state = found.plan_state.as_ref().map(|state| state.words());
    match found.person_move() {
        Some('Q') => of("person", found.questions.first().map(String::as_str)),
        Some('N') => of("person", found.person.as_deref()),
        Some('W') => of("person", found.waits.as_ref().map(|(_, name)| name.as_str())),
        Some('P') => of(
            "person",
            Some(state.as_deref().unwrap_or("the plan awaits its acceptance")),
        ),
        Some(_) => of("person", Some(state.as_deref().unwrap_or("no plan's file yet"))),
        None => match (&found.waits, found.step) {
            (Some((role, _)), _) => of(role, None),
            (None, "Accepted") => of("tester", None),
            (None, "Tested") => of("coder", None),
            (None, "Built") => of("reviewer", None),
            (None, "Reviewed") => of("fixer", None),
            // The second round of the review.
            (None, "Fixed") => of("reviewer", None),
            _ => Value::Null,
        },
    }
}

/// One round that counts: its role and number, the model and the time its stamp holds, and how long it ran, from the
/// lines of its start on this machine where they are there.
fn round_line(state: Option<&Path>, role: &str, round: u64, message: &str) -> Value {
    let field = |name: &str| {
        let prefix = format!("{}:", name);
        message
            .lines()
            .find_map(|line| line.strip_prefix(prefix.as_str()))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let ran = match crate::kept::ended(state, message) {
        Ended::Lines(_, lines) => lines
            .iter()
            .find_map(|line| line.strip_prefix("seconds: "))
            .and_then(|seconds| seconds.trim().parse::<u64>().ok()),
        _ => None,
    };
    Value::object(vec![
        ("role", text(role)),
        ("round", Value::Number(round)),
        ("model", Value::text_or_null(field("model").as_deref())),
        ("ran", ran.map_or(Value::Null, Value::Number)),
        ("time", Value::text_or_null(field("time").as_deref())),
    ])
}

/// A plan that could not be read: nothing on its ref counts, and a person must look.
fn not_read_plan(failed: &NotRead) -> Value {
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("plan")),
        ("number", text(&failed.number)),
        ("branch", Value::text_or_null(failed.branch.as_deref())),
        ("stage", Value::Null),
        ("move", text("person")),
        ("person_move", text("look")),
        ("waits_for", Value::Null),
        ("changes", Value::Array(Vec::new())),
        ("questions", Value::Array(Vec::new())),
        ("needs_person", Value::Null),
        ("unpushed", Value::Number(0)),
        ("rounds", Value::Array(Vec::new())),
        ("running", Value::Array(Vec::new())),
        ("kept", Value::Array(Vec::new())),
        ("not_read", text(&failed.why)),
    ])
}

/// A job in no plan, or the ref of one that could not be read.
fn job_line(name: &str, source: Option<&str>, not_read: Option<&str>) -> Value {
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", text("job")),
        ("name", text(name)),
        ("source", Value::text_or_null(source)),
        ("not_read", Value::text_or_null(not_read)),
    ])
}
