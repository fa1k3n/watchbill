//! The section `Left behind:` of `wb status <plan>` (#368): what the plan leaves on this machine and at `origin`, and how
//! each thing is removed. It only reads: the state folder, the objects of a view, the refs as they are here (the branches
//! of `origin` as of the last fetch), and `change_of_branch` for an old line. Nothing is fetched, nothing is written,
//! and `wb` removes nothing.
//!
//! Each line is `<what>  (<how>)`, in this order: the views kept, the old lines (the branch here, the branch at
//! `origin`, the change open on it), the branches of a plan that is done, the refs of the plan (its own, its jobs',
//! its tags, and the notes ref where a note names a stamp of the plan), the lines of its sessions.
//!
//! Where `change_of_branch` fails for an old line, or the next line cannot be worked out, the lines read so far are
//! given and so is why: the plan is then listed under Not read and the status is 1, as for the list.

use super::{git, is_of, Branch, Found, Patterns, Said};
use crate::{issue, prompt, signers, starter};
use std::path::Path;

/// The lines of the section, without the indent, `nothing` alone where nothing is left, and why a thing could not be
/// read, where one could not.
pub(super) fn lines(
    root: &str,
    number: &str,
    found: Option<&Found>,
    patterns: &Patterns,
    all: &[Branch],
    state: Option<&Path>,
    entries: &[crate::kept::Entry],
    said: &Said,
) -> (Vec<String>, Option<String>) {
    let mut lines: Vec<String> = Vec::new();
    let mut failed: Option<String> = None;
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
        // Every branch of the plan, here and then at `origin`: all of them are left, the job being done. The branches
        // that the records name, and those of the pattern; a branch that is another plan's by its name is not.
        let named = found
            .and_then(|found| found.ledger.as_ref())
            .map(|ledger| ledger.branches())
            .unwrap_or_default();
        let others: Vec<String> = crate::plan::live_names(root)
            .into_iter()
            .filter(|other| other != number && other.starts_with(&format!("{}-", number)))
            .collect();
        let mine: Vec<&Branch> = all
            .iter()
            .filter(|branch| {
                named.contains(&branch.name)
                    || (is_of(&patterns.branch, number, &branch.name)
                        && !others.iter().any(|other| is_of(&patterns.branch, other, &branch.name)))
            })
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
            Err(why) => {
                failed = Some(issue::shown(&why));
                None
            }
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
                    let open = match said.run(root, "change_of_branch", &command.replace("{branch}", name)) {
                        Ok(printed) => starter::changes_in(&printed),
                        Err(why) => {
                            failed.get_or_insert(issue::shown(&why));
                            Vec::new()
                        }
                    };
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
    // The refs of the plan: kept on purpose. Its own, its jobs', its tags, and the notes.
    let ref_line = |full: &str| format!("ref: {}  (kept on purpose)", issue::shown(full));
    let refs_under = |prefix: &str| -> Vec<String> {
        git(root, &["for-each-ref", "--format=%(refname)", prefix])
            .map(|listed| String::from_utf8_lossy(&listed).lines().map(str::to_string).collect())
            .unwrap_or_default()
    };
    lines.extend(
        refs_under(&crate::stamps::full(number))
            .iter()
            .map(|full| ref_line(full)),
    );
    for hash in crate::plan::source_hashes(root, number) {
        let full = format!("{}{}", crate::job::PREFIX, hash);
        let Some(at) = git(root, &["rev-parse", "--verify", "-q", &format!("{}^{{object}}", full)])
            .map(|printed| String::from_utf8_lossy(&printed).trim().to_string())
        else {
            continue;
        };
        lines.push(ref_line(&full));
        // The names of the job: the refs of its own that point at the same commit.
        let listed = git(
            root,
            &[
                "for-each-ref",
                "--format=%(objectname) %(refname) %(symref)",
                crate::job::PREFIX,
            ],
        )
        .map(|printed| String::from_utf8_lossy(&printed).to_string())
        .unwrap_or_default();
        for row in listed.lines() {
            let parts: Vec<&str> = row.split(' ').collect();
            if let [object, name, symref] = parts[..] {
                if object == at && name != full && symref.is_empty() {
                    lines.push(ref_line(name));
                }
            }
        }
    }
    for prefix in [
        format!("{}{}", signers::ACCEPT_TAGS, number),
        format!("{}{}", signers::FINISHED_TAGS, number),
    ] {
        lines.extend(refs_under(&prefix).iter().map(|full| ref_line(full)));
    }
    // The notes ref is not of one plan: it is said where a note names a stamp of this plan.
    let noted = found.and_then(|found| found.ledger.as_ref()).is_some_and(|ledger| {
        ledger
            .entries
            .iter()
            .filter(|entry| entry.kind == crate::stamps::Kind::Stamp)
            .any(|entry| {
                crate::session_status::named_by_notes(root, &entry.commit, None)
                    .is_ok_and(|named| !named.commits.is_empty())
            })
    });
    if noted {
        lines.push(ref_line(crate::notes::REF));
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
    (lines, failed)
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
