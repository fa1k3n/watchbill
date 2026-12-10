//! The form `start` of `wb start -n --format json`, format 1 (#381): one JSON line to a role, made from what the dry
//! run of `src/command/dry.rs` worked out, with the writer of `src/json.rs`.

use crate::json::Value;

/// The number of the format of the form `start` (#381). A field that changes its meaning or goes away is the next
/// number, which the owner decides.
const FORMAT: u64 = 1;

/// A check that does not hold, or that a dry run does not make (#381): its word, `limit` or `guard` (empty for one not
/// made), the flag that passes a guard, the gate of a start with no person present (#651), and its words whole, the
/// lines of a long refusal joined by a line feed.
pub(crate) struct Check {
    pub(crate) check: &'static str,
    pub(crate) refusal: &'static str,
    pub(crate) flag: Option<&'static str>,
    /// The key of the rule table, or `question`, `needs_person` or `end`, of a check `gate` (#651); none for another.
    pub(crate) gate: Option<&'static str>,
    pub(crate) words: String,
}

/// What a line of the form `start` says.
pub(crate) struct Line<'a> {
    pub(crate) role: &'a str,
    pub(crate) plan: Option<&'a str>,
    pub(crate) change: Option<&'a str>,
    pub(crate) round: Option<u64>,
    /// Whether the start is asked for with `--unattended` (#650).
    pub(crate) unattended: bool,
    /// The runner's name, none for a role that no runner starts (the officer).
    pub(crate) runner: Option<&'a str>,
    /// The model of the runner's `start`, where it was worked out.
    pub(crate) model: Option<&'a str>,
    /// What the runner's `reach` names, where the runner is in the organisation's file.
    pub(crate) reach: &'a [String],
    /// The resources the session would take, in the order of their names.
    pub(crate) resources: &'a [String],
    /// The view's hash, as the text says it on its line `view:`, where the role would start.
    pub(crate) view: Option<&'a str>,
    /// Each check that does not hold, in the order of the checks.
    pub(crate) blocked: &'a [Check],
    /// Each check that a dry run does not make.
    pub(crate) not_checked: &'a [Check],
}

/// A line of the form `start`, format 1 (#381), its fields in the order of the files of `tests/golden/start/`.
/// `unattended` is whether `--unattended` was given (#650); `gate` is null for every check but `gate` (#651).
pub(crate) fn start_line(line: &Line) -> String {
    let blocked = line
        .blocked
        .iter()
        .map(|check| {
            Value::object(vec![
                ("check", Value::Text(check.check.to_string())),
                ("refusal", Value::Text(check.refusal.to_string())),
                ("flag", Value::text_or_null(check.flag)),
                ("gate", Value::text_or_null(check.gate)),
                ("words", Value::Text(check.words.clone())),
            ])
        })
        .collect();
    let not_checked = line
        .not_checked
        .iter()
        .map(|check| {
            Value::object(vec![
                ("check", Value::Text(check.check.to_string())),
                ("words", Value::Text(check.words.clone())),
            ])
        })
        .collect();
    let runner = match line.runner {
        None => Value::Null,
        Some(name) => Value::object(vec![
            ("name", Value::Text(name.to_string())),
            ("model", Value::text_or_null(line.model)),
            ("reach", Value::texts(line.reach)),
        ]),
    };
    let would_start = line.blocked.is_empty();
    // The resources are those the session would take: none where it would not start, as the text says them.
    let resources: &[String] = if would_start { line.resources } else { &[] };
    Value::object(vec![
        ("format", Value::Number(FORMAT)),
        ("kind", Value::Text("start".to_string())),
        ("plan", Value::text_or_null(line.plan)),
        ("change", Value::text_or_null(line.change)),
        ("role", Value::Text(line.role.to_string())),
        ("round", line.round.map_or(Value::Null, Value::Number)),
        ("unattended", Value::Bool(line.unattended)),
        ("would_start", Value::Bool(would_start)),
        ("blocked", Value::Array(blocked)),
        ("not_checked", Value::Array(not_checked)),
        ("runner", runner),
        ("resources", Value::texts(resources)),
        ("view", Value::text_or_null(line.view)),
    ])
    .line()
}
