//! The section `Left behind:` of `wb status <plan>` (#368): what the plan leaves on this machine and at `origin`, and how
//! each thing is removed. It only reads: the state folder, the objects of a view, the refs as they are here (the branches
//! of `origin` as of the last fetch), and `change_of_branch` for an old line. Nothing is fetched, nothing is written,
//! and `wb` removes nothing.
//!
//! Each line is `<what>  (<how>)`, in this order: the views kept, the old lines (the branch here, the branch at
//! `origin`, the change open on it), the branches of a plan that is done, the refs of the plan, the lines of its
//! sessions. The jobs' refs and the notes ref are not said.

use super::{git, is_of, Branch, Found, Patterns};
use crate::{issue, prompt, signers, starter};
use std::path::Path;

/// The lines of the section, without the indent. `nothing` alone where nothing is left.
pub(super) fn lines(
    root: &str,
    number: &str,
    found: Option<&Found>,
    patterns: &Patterns,
    all: &[Branch],
    state: Option<&Path>,
    entries: &[crate::kept::Entry],
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.runs) {
        lines.push(format!(
            "view: {}  (remove with: wb clean {})",
            entry.line(),
            issue::shown(&entry.folder.display().to_string())
        ));
    }
    let done = found.is_some_and(|found| found.closed.is_some());
    let mut names: Vec<String> = Vec::new();
    if done {
        // Every branch of the plan, here and then at `origin`: all of them are left, the job being done.
        let mine: Vec<&Branch> = all
            .iter()
            .filter(|branch| is_of(&patterns.branch, number, &branch.name))
            .collect();
        for branch in &mine {
            if branch.full.starts_with("refs/heads/") {
                lines.push(local(&branch.name));
            }
        }
        for branch in &mine {
            if branch.full.starts_with("refs/remotes/origin/") {
                lines.push(remote(&branch.name));
            }
        }
    } else if let Some(ledger) = found.and_then(|found| found.ledger.as_ref()) {
        // The lines that the records name and that the next start does not go on.
        let current = match crate::checkout::next_line(root, number, ledger) {
            Ok(Some(line)) => Some(line.branch),
            Ok(None) => Some(patterns.branch.replace(issue::PLAN_WORD, number)),
            Err(_) => None,
        };
        if let Some(current) = current {
            names = ledger.branches().into_iter().filter(|name| *name != current).collect();
        }
        for name in &names {
            let here = all.iter().any(|branch| branch.full == format!("refs/heads/{}", name));
            let there = all
                .iter()
                .any(|branch| branch.full == format!("refs/remotes/origin/{}", name));
            if here {
                lines.push(local(name));
            }
            if there {
                lines.push(remote(name));
            }
            if here || there {
                if let (Some(command), true) = (&patterns.change_of_branch, prompt::is_plain_name(name)) {
                    let open = starter::open_changes(root, &command.replace("{branch}", name)).unwrap_or_default();
                    for change in open {
                        lines.push(format!(
                            "change: #{} open on {}  (close it at the tracker)",
                            issue::shown(&change),
                            issue::shown(name)
                        ));
                    }
                }
            }
        }
    }
    // The refs of the plan: kept on purpose.
    for prefix in [
        crate::stamps::full(number),
        format!("{}{}", signers::ACCEPT_TAGS, number),
        format!("{}{}", signers::FINISHED_TAGS, number),
    ] {
        if let Some(listed) = git(root, &["for-each-ref", "--format=%(refname)", &prefix]) {
            for full in String::from_utf8_lossy(&listed).lines() {
                lines.push(format!("ref: {}  (kept on purpose)", issue::shown(full)));
            }
        }
    }
    if let Some(state) = state {
        for folder in crate::kept::session_folders(state, number) {
            let shown = issue::shown(&folder.display().to_string());
            lines.push(format!("session: {}  (remove with: rm -r {})", shown, shown));
        }
    }
    if lines.is_empty() {
        lines.push("nothing".to_string());
    }
    lines
}

fn local(name: &str) -> String {
    format!(
        "branch: {}  (remove with: git branch -d {})",
        issue::shown(name),
        issue::shown(name)
    )
}

fn remote(name: &str) -> String {
    format!(
        "branch: origin/{}, as of the last fetch  (remove with: git push origin --delete {})",
        issue::shown(name),
        issue::shown(name)
    )
}
