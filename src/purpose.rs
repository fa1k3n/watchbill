//! The purpose of a role (#370): the first line of its role file, `purpose: <one sentence>`, which `wb` reads and
//! leaves out of the prompt, and the detail of one role that `wb help <role>` prints.
//!
//! The line is the first line of the file, with a blank line after it. A file without it, or with the key and no
//! sentence, has no purpose, and `wb check` refuses it. Nothing here writes, and nothing asks the network.

use std::path::Path;

use crate::confidentiality::{self, Organisation, Runner};

/// The key that starts the first line of a role file.
pub const KEY: &str = "purpose: ";

/// The purpose of a role file and the rest of it: the sentence of its first line, and the text after that line and
/// the blank line that follows. `None` and the whole text where the first line is not `purpose: ` and a sentence.
pub fn split(text: &str) -> (Option<&str>, &str) {
    let (first, rest) = match text.split_once('\n') {
        Some(found) => found,
        None => (text, ""),
    };
    match first.strip_prefix(KEY).map(str::trim) {
        Some(sentence) if !sentence.is_empty() => (Some(sentence), rest.strip_prefix('\n').unwrap_or(rest)),
        _ => (None, text),
    }
}

/// The text of a role file as the prompt has it: without the line `purpose:` and the blank line after it.
pub fn body(text: &str) -> &str {
    split(text).1
}

/// The purpose of a role file, or none.
pub fn of(text: &str) -> Option<&str> {
    split(text).0
}

/// The roles of the revision that `wb start` starts, in the order of the flow: what comes before each, and after.
const FLOW: [(&str, &str, &str); 5] = [
    ("planner", "none", "tester"),
    ("tester", "planner", "coder"),
    ("coder", "tester", "reviewer"),
    ("reviewer", "coder", "fixer"),
    ("fixer", "reviewer", "reviewer, for a second round of the review"),
];

/// Whether the organisation's file clears the runner for the role, as `wb start <role>` needs it: for the planner a
/// `start` and a `planner` up to the level of the repository, for the others a `start`.
pub fn clears(role: &str, runner: &Runner, organisation: &Organisation, level: Option<&str>) -> bool {
    match (role, &runner.planner, level) {
        ("planner", Some(planner), Some(level)) => {
            runner.start.is_some()
                && matches!(
                    (organisation.rank(level), organisation.rank(&planner.up_to)),
                    (Some(held), Some(up_to)) if held <= up_to
                )
        }
        ("planner", _, _) => false,
        _ => runner.start.is_some(),
    }
}

/// What a role reads and changes, where it runs and what it hands back, as the revision holds them.
struct Facts {
    reads: &'static str,
    changes: &'static str,
    runs_in: &'static str,
    hands_back: &'static str,
}

fn facts(role: &str) -> Facts {
    match role {
        "planner" => Facts {
            reads: "every file of HEAD, with no history, and the issue as wb brings it in",
            changes: "the plan's file alone, .watchbill/plans/<plan>.yml",
            runs_in: "a view of the whole tree, writable but for .watchbill/ other than .watchbill/plans/ (the tree)",
            hands_back: "the plan's file, taken back as a commit on the plan's branch; wb pushes nothing and says the commands",
        },
        "tester" => Facts {
            reads: "the paths of `changes` and of `reads.tester` of the plan's file, and the issue and its own questions as wb brings them in",
            changes: "the paths of `changes` of the plan's file, as new tests",
            runs_in: "a view of the paths of its lists, with no history; of every file of HEAD where there is no plan's file",
            hands_back: "its commits, taken back where `changes` allows, and the branch, which wb pushes, never with force",
        },
        "coder" => Facts {
            reads: "the paths of `changes` and of `reads.coder` of the plan's file, and the issue and its own questions as wb brings them in",
            changes: "the paths of `changes` of the plan's file, and never a test of the tester",
            runs_in: "a view of the paths of its lists, with no history; of every file of HEAD where there is no plan's file",
            hands_back: "its commits, taken back where `changes` allows, and the branch, which wb pushes, never with force; wb then opens the change as a draft",
        },
        "reviewer" => Facts {
            reads: "the paths of `changes` and of `reads.reviewer` of the plan's file, and the change's description, comments and diff as wb brings them in",
            changes: "nothing: it writes its findings alone",
            runs_in: "a view of the paths of its lists, with no history; of every file of HEAD where there is no plan's file",
            hands_back: "its findings, which wb posts on the change under `[reviewer] <plan> round <n>`; no commit is taken back and nothing is pushed",
        },
        _ => Facts {
            reads: "the paths of `changes` and of `reads.fixer` of the plan's file, and the findings, the change's description, comments and diff as wb brings them in",
            changes: "the paths of `changes` of the plan's file, as fixups of the findings",
            runs_in: "a view of the paths of its lists, with no history; of every file of HEAD where there is no plan's file",
            hands_back: "its fixups, which wb checks against the findings before they are taken back, and the branch, which wb pushes, never with force; its answers are posted on the change",
        },
    }
}

/// When a role can start, and the roles before and after it.
fn starts(role: &str) -> String {
    let (_, before, after) = FLOW
        .iter()
        .find(|row| row.0 == role)
        .copied()
        .unwrap_or((role, "none", "none"));
    let when = match role {
        "planner" => "when a plan is added; it needs no accepted plan's file",
        "reviewer" | "fixer" => {
            "when the plan's file is accepted and a change is there; for a change with no plan it can be started alone"
        }
        _ => "when the plan's file is accepted",
    };
    format!("{}. Before it: {}. After it: {}.", capitalised(when), before, after)
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The detail of one role of the pinned revision of the repository at `root`, for `wb help <role>`: its purpose, when
/// it starts, what it reads and changes, where it runs, the runner this machine would use, what it hands back and the
/// parts of its prompt. The organisation's file at `organisation` is read; nothing is written.
pub fn detail(root: &Path, role: &str, organisation: &Path) -> String {
    let file = format!("{}/{}.md", crate::prompt::ROLES_FOLDER, role);
    let held = crate::prompt::read_role_file(root, role);
    let purpose = match held.as_deref().and_then(of) {
        Some(sentence) => sentence.to_string(),
        None => format!(
            "none: {} has no `purpose:` line as its first line, and wb check refuses it",
            file
        ),
    };
    let found = confidentiality::read(organisation);
    let level = found
        .as_ref()
        .ok()
        .and_then(|found| confidentiality::repository_level(root, found).ok());
    let runner = found.as_ref().ok().and_then(|found| {
        found
            .default
            .as_ref()
            .and_then(|name| found.runners.iter().find(|runner| &runner.name == name))
            .map(|runner| (found, runner))
    });
    let (runner_line, network) = match (&found, runner) {
        (Err(_), _) => (
            format!(
                "none: no organisation's file can be read at {}, so no runner is cleared (not cleared)",
                organisation.display()
            ),
            "no network, as no runner is known here".to_string(),
        ),
        (Ok(_), None) => (
            "none: the organisation's file names no default runner, so none is cleared (not cleared)".to_string(),
            "no network, as no runner is known here".to_string(),
        ),
        (Ok(file), Some((_, runner))) => {
            let cleared = clears(role, runner, file, level.as_deref());
            let (model, effort) = match (role, &runner.planner) {
                ("planner", Some(planner)) => (planner.model.clone(), planner.effort.clone()),
                ("planner", None) => ("none".to_string(), "none".to_string()),
                _ => match crate::rules::load_revision() {
                    Ok(rules) => rules
                        .models
                        .get(role)
                        .map(|row| (row.model.clone(), row.effort.clone()))
                        .unwrap_or_else(|| ("none".to_string(), "none".to_string())),
                    Err(_) => ("none".to_string(), "none".to_string()),
                },
            };
            let mut line = format!(
                "{}, model {}, effort {}; {} by the organisation's file",
                runner.name,
                model,
                effort,
                if cleared { "cleared" } else { "not cleared" }
            );
            if runner.no_reach(organisation).is_some() {
                line.push_str("; it has no `reach`, so wb start refuses it");
            }
            let network = if runner.reach.is_empty() {
                "no network".to_string()
            } else {
                format!(
                    "the network the runner's `reach` gives: {}",
                    runner
                        .reach
                        .iter()
                        .map(|endpoint| endpoint.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            (line, network)
        }
    };
    let facts = facts(role);
    let mut text = format!("Purpose: {}\n", purpose);
    text.push_str(&format!("Starts: {}\n", starts(role)));
    text.push_str(&format!("Reads: {}\n", facts.reads));
    text.push_str(&format!("Changes: {}\n", facts.changes));
    text.push_str(&format!("Runs in: {}; {}\n", facts.runs_in, network));
    text.push_str(&format!("Runner: {}\n", runner_line));
    text.push_str(&format!("Hands back: {}\n", facts.hands_back));
    text.push_str("Prompt: its parts, as `wb prompt <role> --show-origin` names them, in order\n");
    text.push_str(&format!("  revision  {}\n", file));
    if role != "planner" {
        text.push_str("  plan      .watchbill/plans/<plan>.yml  (accepted)\n");
    }
    text.push_str(
        "  wb        the line between the revision's text and the project's (where a project text follows)\n",
    );
    for name in crate::prompt::project_names(role) {
        text.push_str(&format!(
            "  project   {}/{}.md  (HEAD, where it is there)\n",
            crate::prompt::PROJECT_FOLDER,
            name
        ));
    }
    text
}
