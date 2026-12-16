//! `wb log <plan>` (#177; `docs/revision.md`, point 15): the history of an issue in the flow, as `git log` prints a
//! branch's, from the plan's ref and git alone, offline. It only reads: it writes nothing, and asks nothing of the
//! network or of a tracker.
//!
//! One entry for each commit of `refs/watchbill/<plan>` that counts (`stamps::read`, #327): a stamp, a marker of
//! `wb revert`, a commit of questions or of answers, oldest first (git's own log is newest first: this one is read
//! as a story, from the first step on). A commit that does not count is no entry: it is said on standard error, with
//! why, and the command ends with 1. On a ref that is not as `wb` writes it nothing counts, so nothing is printed
//! and the line that `wb status` gives is said.
//!
//! A stamp says its role, round, model, effort, revision and time, as it holds them, and by whom it is signed. How its
//! session ended, how long it ran and the commits taken back from it are read from its signed end alone (`ends::said`,
//! #680), the same on any machine: no `outcome` and no note is read. The commits taken back are listed under the stamp,
//! never as an entry (`session_status::named_by_end`). A marker says which commits it took back; a commit it took back
//! stays in the history and is said to be taken back.
//!
//! What a question or an answer says counts for nothing and is not printed: only which questions or answers. A
//! needs_person commit (#311) is an entry with its role and its reason, cut as `wb status` cuts it.
//!
//! `--oneline` gives one line to each entry. Every read of git goes through `stamps::read` and `signers::git`: no
//! replace ref, no graft, no lazy fetch, no variable `GIT_*`.

use std::io::Write;

use crate::issue::shown;
use crate::session_status::{named_by_end, Named};
use crate::stamps::{self, Entry, Kind};
use crate::{refusal, starter};

/// The value of the line `name:` of a message, or none where it has none or it is empty: as one line, escaped and cut
/// after the escape as `wb status` cuts a reason (`status::reason_line`, #311), never inside an escape.
fn field(message: &str, name: &str) -> Option<String> {
    let prefix = format!("{}:", name);
    message
        .lines()
        .find_map(|line| line.strip_prefix(prefix.as_str()))
        .map(|value| crate::status::reason_line(value.trim()))
        .filter(|value| !value.is_empty())
}

/// What a first line says after the tag that names its kind: `[questions] 54.tester q1 q2` is `54.tester q1 q2`.
fn after_tag(first: &str) -> String {
    shown(first.split_once("] ").map(|(_, rest)| rest).unwrap_or(first).trim())
}

/// The role of a needs_person commit, from its first line (`[needs_person] <plan>.<role>`; none for the planner's), and
/// its reason: what follows its header, as one line, escaped and cut as `wb status` cuts it.
fn needs_person(entry: &Entry, issue: &str) -> (Option<String>, String) {
    let who = stamps::needs_person_role(&entry.first, issue)
        .flatten()
        .map(str::to_string);
    let reason = stamps::copy_of(&entry.message)
        .split_once('\n')
        .map(|(_, reason)| crate::status::reason_line(reason))
        .unwrap_or_default();
    (who, reason)
}

/// The entries that took back others: for the marker at place `at` of `counting` (the first lines of the commits that
/// count), the places it took back.
fn took_back(counting: &[&Entry], at: usize) -> Vec<usize> {
    let upto = |end: usize| -> Vec<bool> {
        let text: String = counting[..end]
            .iter()
            .map(|entry| format!("{}\n", entry.first))
            .collect();
        starter::taken_back(&text)
    };
    let with = upto(at + 1);
    let before = upto(at);
    (0..at).filter(|place| with[*place] && !before[*place]).collect()
}

/// Why the marker at place `at` of `counting` took nothing back, in words true of its case: a planner's marker takes none
/// (`starter::taken_back`), a second marker for a stamp already taken back is told by which, else no stamp is before it.
fn nothing_because(counting: &[&Entry], at: usize, role: &str, round: u64) -> (String, String) {
    if role == "planner" {
        return (
            "nothing, a planner's marker takes nothing back".to_string(),
            "a planner's marker takes nothing back".to_string(),
        );
    }
    let earlier = (0..at).find(|place| {
        counting[*place].kind == Kind::Marker
            && starter::role_and_round("[revert] ", &counting[*place].first) == Some((role.to_string(), round))
            && !took_back(counting, *place).is_empty()
    });
    match earlier {
        Some(place) => {
            let by = &counting[place].commit;
            (
                format!(
                    "nothing more, [stamp] {} round {} is already taken back by {}",
                    role, round, by
                ),
                format!(
                    "nothing more, already taken back by {}",
                    by.chars().take(12).collect::<String>()
                ),
            )
        }
        None => (
            format!("nothing, no [stamp] {} round {} before it", role, round),
            "nothing".to_string(),
        ),
    }
}

/// `wb log <plan> [--oneline]` in the repository at `root`: 0 the history is printed, 1 the issue has none or a commit
/// does not count, or git could not be read.
pub fn run(root: &str, issue: &str, oneline: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let name = "wb log";
    let ledger = match stamps::read(root, issue) {
        Ok(ledger) => ledger,
        Err(why) => {
            return refusal::limit(
                err,
                name,
                format_args!("the plan's ref of {} cannot be read: {}", shown(issue), shown(&why)),
            )
        }
    };
    if let Some(broken) = &ledger.broken {
        // Nothing on a ref that is not as `wb` writes it counts: none of it is printed.
        let _ = writeln!(err, "{}: {}", name, shown(broken));
        refusal::answer();
        return 1;
    }
    if ledger.entries.is_empty() {
        let _ = writeln!(
            err,
            "{}: {} holds no commit of wb: nothing has been done to {} that the plan's ref says",
            name,
            ledger.full,
            shown(issue)
        );
        if let Some(missing) = &ledger.missing {
            let _ = writeln!(err, "{}: {}", name, shown(missing));
        }
        refusal::answer();
        return 1;
    }
    let counting: Vec<&Entry> = ledger.entries.iter().filter(|entry| entry.counts.is_ok()).collect();
    let mut not_counted = 0;
    for entry in ledger.entries.iter().filter(|entry| entry.counts.is_err()) {
        not_counted += 1;
        let why = entry.counts.as_ref().err().map(String::as_str).unwrap_or("");
        let _ = writeln!(
            err,
            "{}: {} on {} is not counted, and is no entry: {}",
            name,
            entry.commit,
            ledger.full,
            shown(why)
        );
    }
    if not_counted > 0 {
        if let Some(missing) = &ledger.missing {
            let _ = writeln!(err, "{}: {}", name, shown(missing));
        }
    }
    // What a `[revert]` marker took back, among the commits that count, as before #366.
    let firsts: String = counting.iter().map(|entry| format!("{}\n", entry.first)).collect();
    let gone = starter::taken_back(&firsts);
    // Everything is read before anything is printed: commits that cannot be read leave nothing half said.
    let mut ends: Vec<Option<(crate::ends::Said, Named)>> = Vec::new();
    for entry in &counting {
        if entry.kind != Kind::Stamp {
            ends.push(None);
            continue;
        }
        let base = entry
            .message
            .lines()
            .find_map(|line| line.strip_prefix("base: "))
            .map(str::to_string);
        let said = crate::ends::said(&ledger, &entry.commit);
        match named_by_end(root, &said.taken, base.as_deref()) {
            Ok(named) => ends.push(Some((said, named))),
            Err(why) => {
                return refusal::limit(
                    err,
                    name,
                    format_args!(
                        "the commits the end of {} names cannot be read: {}",
                        entry.commit,
                        shown(&why)
                    ),
                )
            }
        }
    }
    let mut text = String::new();
    // The answers that a later one took the place of (#553), marked where they are shown.
    let amended = ledger.amended();
    let marked = |entry: &Entry| match amended.iter().find(|(commit, _)| *commit == entry.commit) {
        Some((_, names)) => format!(" (amended: {})", shown(&names.join(", "))),
        None => String::new(),
    };
    for (at, entry) in counting.iter().enumerate() {
        let taken = gone.get(at).copied().unwrap_or(false);
        let said = ends[at].as_ref().map(|(said, _)| said);
        let named = ends[at].as_ref().map(|(_, named)| named);
        let dropped: Vec<usize> = if entry.kind == Kind::Marker {
            took_back(&counting, at)
        } else {
            Vec::new()
        };
        let commit = entry.commit.as_str();
        let by = entry.counts.as_ref().map(String::as_str).unwrap_or("");
        let (role, round) = match entry.kind {
            Kind::Stamp => starter::role_and_round("[stamp] ", &entry.first),
            Kind::Marker => starter::role_and_round("[revert] ", &entry.first),
            _ => None,
        }
        .map(|(role, round)| (shown(&role), round))
        .unwrap_or_default();
        if oneline {
            let short: String = commit.chars().take(12).collect();
            let mut line = match entry.kind {
                Kind::Stamp => {
                    let mut line = format!("{} stamp {} round {}", short, role, round);
                    if let Some(model) = field(&entry.message, "model") {
                        line.push_str(&format!(", model {}", model));
                    }
                    if let Some(effort) = field(&entry.message, "effort") {
                        line.push_str(&format!(", effort {}", effort));
                    }
                    if let Some(revision) = field(&entry.message, "revision") {
                        line.push_str(&format!(", revision {}", revision.chars().take(12).collect::<String>()));
                    }
                    if let Some(time) = field(&entry.message, "time") {
                        line.push_str(&format!(", time {}", time));
                    }
                    if stamps::is_unattended(&entry.message) {
                        line.push_str(", started unattended");
                    }
                    if let Some(said) = said {
                        line.push_str(&format!(", ended {}", said.word));
                        if let Some(seconds) = said.seconds {
                            line.push_str(&format!(", ran {} seconds", seconds));
                        }
                    }
                    line
                }
                Kind::Marker if dropped.is_empty() => {
                    let (_, brief) = nothing_because(&counting, at, &role, round);
                    if brief == "nothing" {
                        format!("{} marker {} round {}, took back nothing", short, role, round)
                    } else if brief.starts_with("nothing more") {
                        format!("{} marker {} round {}, took back {}", short, role, round, brief)
                    } else {
                        format!(
                            "{} marker {} round {}, took back nothing, {}",
                            short, role, round, brief
                        )
                    }
                }
                Kind::Marker => format!("{} marker {} round {}, took back {}", short, role, round, dropped.len()),
                Kind::Questions => format!("{} questions {}", short, after_tag(&entry.first)),
                Kind::Answers => format!("{} answers {}{}", short, after_tag(&entry.first), marked(entry)),
                Kind::Fixer => format!("{} fixer answers {}", short, after_tag(&entry.first)),
                Kind::Unread => format!("{} commit that is not read", short),
                Kind::File => format!("{} plan's file", short),
                Kind::Edit => format!("{} edit of the plan's file", short),
                Kind::Finished => format!("{} acceptance of the work", short),
                Kind::End => match (field(&entry.message, "branch"), field(&entry.message, "head")) {
                    (Some(branch), Some(head)) => format!(
                        "{} end of {}, {}, on {} at {}",
                        short,
                        stamps::short_hash(&after_tag(&entry.first)),
                        crate::ends::of_message(&entry.message),
                        shown(&branch),
                        stamps::short_hash(&head)
                    ),
                    _ => format!(
                        "{} end of {}, {}, on no branch",
                        short,
                        stamps::short_hash(&after_tag(&entry.first)),
                        crate::ends::of_message(&entry.message)
                    ),
                },
                Kind::NeedsPerson => {
                    let (who, reason) = needs_person(entry, issue);
                    let mut line = format!("{} needs_person", short);
                    if let Some(who) = who {
                        line.push_str(&format!(" {}", who));
                    }
                    if !reason.is_empty() {
                        line.push_str(&format!(", reason {}", reason));
                    }
                    line
                }
            };
            if let Some(named) = named.filter(|named| !named.commits.is_empty()) {
                let n = named.commits.len();
                line.push_str(&format!(", {} commit{} taken back", n, if n == 1 { "" } else { "s" }));
                if !named.not_from_base.is_empty() {
                    line.push_str(&format!(", {} not from Base", named.not_from_base.len()));
                }
            }
            if taken {
                line.push_str(", taken back by a [revert] marker");
            }
            text.push_str(&line);
            text.push('\n');
            continue;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        match entry.kind {
            Kind::Stamp => {
                text.push_str(&format!("stamp {}\n", commit));
                text.push_str(&format!("    Role: {} round {}\n", role, round));
                let model = field(&entry.message, "model").unwrap_or_else(|| "none".to_string());
                let effort = field(&entry.message, "effort").unwrap_or_else(|| "none".to_string());
                text.push_str(&format!("    Model: {}, effort {}\n", model, effort));
                text.push_str(&format!(
                    "    Revision: {}\n",
                    field(&entry.message, "revision").unwrap_or_else(|| "none".to_string())
                ));
                text.push_str(&format!(
                    "    Time: {}\n",
                    field(&entry.message, "time").unwrap_or_else(|| "none".to_string())
                ));
                // A stamp no person started says so (#650); a person's says nothing of it.
                if stamps::is_unattended(&entry.message) {
                    text.push_str("    Started: unattended\n");
                }
            }
            Kind::Marker => {
                text.push_str(&format!("marker {}\n", commit));
                text.push_str(&format!("    Role: {} round {}\n", role, round));
            }
            Kind::Questions => {
                text.push_str(&format!("questions {}\n", commit));
                text.push_str(&format!("    Questions: {}\n", after_tag(&entry.first)));
            }
            Kind::Answers => {
                text.push_str(&format!("answers {}\n", commit));
                text.push_str(&format!("    Answers: {}{}\n", after_tag(&entry.first), marked(entry)));
            }
            Kind::Unread => text.push_str(&format!("commit {}\n    A commit that is not read\n", commit)),
            Kind::File => text.push_str(&format!("file {}\n    The plan's file of a planner round\n", commit)),
            Kind::Edit => text.push_str(&format!("edit {}\n    The plan's file as a person edited it\n", commit)),
            Kind::Finished => text.push_str(&format!("finished {}\n    The acceptance of the work\n", commit)),
            Kind::End => {
                text.push_str(&format!("end {}\n", commit));
                text.push_str(&format!("    Session: {}\n", after_tag(&entry.first)));
                text.push_str(&format!("    End: {}\n", crate::ends::of_message(&entry.message)));
                text.push_str(&format!(
                    "    Branch: {}\n",
                    shown(&field(&entry.message, "branch").unwrap_or_else(|| "none".to_string()))
                ));
                text.push_str(&format!(
                    "    Head: {}\n",
                    field(&entry.message, "head").unwrap_or_else(|| "none".to_string())
                ));
            }
            Kind::Fixer => {
                text.push_str(&format!("fixer answers {}\n", commit));
                text.push_str(&format!("    Answers: {}\n", after_tag(&entry.first)));
            }
            Kind::NeedsPerson => {
                text.push_str(&format!("needs_person {}\n", commit));
                let (who, reason) = needs_person(entry, issue);
                if let Some(who) = who {
                    text.push_str(&format!("    Role: {}\n", who));
                }
                text.push_str(&format!("    Reason: {}\n", reason));
            }
        }
        text.push_str(&format!("    Signed: by {} (on {})\n", shown(by), ledger.full));
        if taken {
            text.push_str("    Taken back: by a [revert] marker\n");
        }
        if entry.kind == Kind::Marker && dropped.is_empty() {
            let (full, _) = nothing_because(&counting, at, &role, round);
            text.push_str(&format!("    Took back: {}\n", full));
        }
        if !dropped.is_empty() {
            text.push_str(&format!("    Took back {}:\n", dropped.len()));
            for place in &dropped {
                text.push_str(&format!(
                    "      {}  {}\n",
                    counting[*place].commit,
                    shown(&counting[*place].first)
                ));
            }
        }
        if let Some(said) = said {
            // How it ended and how long it ran, from its signed end alone (#415, #680).
            text.push_str(&format!("    Ended: {}\n", said.word));
            if let Some(seconds) = said.seconds {
                text.push_str(&format!("    Ran: {} seconds\n", seconds));
            }
            // What the proxy refused (WB-CMD-408): the count is the session's, as the end holds none for each host.
            if said.refused > 0 {
                text.push_str(&format!(
                    "    Proxy refused: {}\n",
                    crate::ends::connections(said.refused)
                ));
                for host in &said.refused_to {
                    text.push_str(&format!("      {}\n", shown(host)));
                }
                // The end names no more than this, and does not say whether it left any out.
                if said.refused_to.len() >= crate::stamps::MOST_PLACES {
                    text.push_str(&format!("      (at most {} are named)\n", crate::stamps::MOST_PLACES));
                }
            }
        }
        if let Some(named) = named {
            if !named.commits.is_empty() {
                text.push_str("    Taken back (as its end names them), newest last:\n");
                for (commit, subject) in &named.commits {
                    if subject.is_empty() {
                        text.push_str(&format!("      {}\n", commit));
                    } else {
                        text.push_str(&format!("      {}  {}\n", commit, shown(subject)));
                    }
                }
            }
            for commit in &named.not_from_base {
                text.push_str(&format!(
                    "    Not from Base: {}, a commit that does not descend from Base\n",
                    commit
                ));
            }
            match named.left_out {
                0 => {}
                1 => text.push_str("    Left out: 1 commit its end names is not a commit of this repository\n"),
                n => text.push_str(&format!(
                    "    Left out: {} commits its end names are not commits of this repository\n",
                    n
                )),
            }
        }
    }
    let _ = out.write_all(text.as_bytes());
    if not_counted > 0 {
        let _ = writeln!(
            err,
            "{}: {} commit{} of {} not counted, and not shown",
            name,
            not_counted,
            if not_counted == 1 { "" } else { "s" },
            ledger.full
        );
        refusal::answer();
        return 1;
    }
    0
}
