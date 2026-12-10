//! How a session ended (#415): the line `end: <word>` of its signed record `[end] <stamp>` on the plan's ref (#366),
//! which `wb start` writes when the session ends, and which `wb log` and `wb status` read. The word is one of `WORDS`;
//! `unknown` is worked out where a stamp has no end that counts, and is never written (WB-BUILD-221). What decides is
//! the record alone, never the lines a start leaves on a machine (WB-STATUS-184).
//!
//! After the line `end:` the end holds (#680), in this order: a line `taken back: <whole hash>` for each commit taken
//! back from the view, oldest first (WB-BUILD-371); `seconds: <n>`, the whole seconds the session ran (WB-BUILD-372);
//! and, where the proxy of `reach` refused connections, `refused: <count>` and a line `refused to: <host>:<port>` for
//! each place it refused, at most 20 (WB-BUILD-373). `wb log` and `wb status` read how a session
//! ended, how long it ran and what was taken back from these lines alone (`said`, WB-STATUS-345), never from `outcome`
//! or a note.

use crate::stamps::{self, Kind, Ledger};

/// The words of the line `end:`, the only ones `wb start` writes (WB-BUILD-217, WB-BUILD-221).
pub const WORDS: [&str; 4] = ["completed", "failed", "cancelled", "interrupted"];

/// How a session with no end that counts ended, as `wb log` and `wb status` say it (WB-STATUS-182).
pub const UNKNOWN: &str = "unknown";

/// The word of the end of a session that `wb start` ran: `completed` where `wb start` ends with 0, whatever signal came
/// before (WB-BUILD-245; the reading of WB-BUILD-218 against WB-BUILD-220 on #415: a signal counts only where it ended
/// the session). Where it ends with another status and the session itself ended by a signal (`by_signal`, its own
/// status): `cancelled` where a termination came to `wb` and `wb stop` had written the file `stop` first (`stopped`,
/// WB-BUILD-219); `interrupted` where any other held signal came to it (a hangup, an interrupt, a quit, or a termination
/// with no file `stop`, WB-BUILD-220). Else, as the session ended by itself, `failed` (WB-BUILD-218), whatever signal
/// came to `wb` before.
pub fn word(terminated: bool, signalled: bool, stopped: bool, by_signal: bool, code: i32) -> &'static str {
    if code == 0 {
        "completed"
    } else if by_signal && terminated && stopped {
        "cancelled"
    } else if by_signal && signalled {
        "interrupted"
    } else {
        "failed"
    }
}

/// The word of the line `end: <word>` of the message of an end, read as exactly the form `wb start` writes, or
/// `unknown` where it holds no such line with one of `WORDS`, as an end written before #415 does.
pub fn of_message(message: &str) -> &'static str {
    message
        .lines()
        .find_map(|line| line.strip_prefix("end: "))
        .and_then(|word| WORDS.iter().find(|one| **one == word))
        .copied()
        .unwrap_or(UNKNOWN)
}

/// The lines of an end after its line `end:` (#680), as `wb start` writes them: the commits `taken` back, oldest first,
/// the `seconds` the session ran, and, where the proxy refused anything, how many it `refused` and the `places`, each
/// already shown as `wb` shows untrusted text, on one line.
pub fn lines(taken: &[String], seconds: u64, refused: usize, places: &[String]) -> String {
    let mut text: String = taken.iter().map(|commit| format!("taken back: {}\n", commit)).collect();
    text.push_str(&format!("seconds: {}\n", seconds));
    if refused > 0 {
        text.push_str(&format!("refused: {}\n", refused));
        for place in places {
            text.push_str(&format!("refused to: {}\n", place));
        }
    }
    text
}

/// What the end of a session says (#680): how it ended, how long it ran, and the commits taken back, oldest first.
pub struct Said {
    pub word: &'static str,
    /// The whole seconds of the line `seconds:`, where the end holds one.
    pub seconds: Option<u64>,
    /// The whole hashes of the lines `taken back:`, as written: oldest first.
    pub taken: Vec<String>,
}

/// What the message of an end says, read as exactly the form `wb start` writes: only the lines after `end:`, a hash
/// as 40 or 64 hex digits in lower case and the seconds as digits alone; a line not in that form says nothing.
pub fn said_of(message: &str) -> Said {
    let after: Vec<&str> = message
        .lines()
        .skip_while(|line| !line.starts_with("end: "))
        .skip(1)
        .collect();
    let is_hash = |value: &&str| {
        (value.len() == 40 || value.len() == 64) && value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    };
    Said {
        word: of_message(message),
        seconds: after
            .iter()
            .find_map(|line| line.strip_prefix("seconds: "))
            .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse().ok()),
        taken: after
            .iter()
            .filter_map(|line| line.strip_prefix("taken back: "))
            .filter(is_hash)
            .map(str::to_string)
            .collect(),
    }
}

/// What the end of the session of the stamp `session` that counts says, as `of_session` finds it: `unknown`, no
/// seconds and nothing taken back where it has none.
pub fn said(ledger: &Ledger, session: &str) -> Said {
    end_of(ledger, session).map_or(
        Said {
            word: UNKNOWN,
            seconds: None,
            taken: Vec::new(),
        },
        |entry| said_of(&entry.message),
    )
}

/// The end of the session of the stamp `session` that counts: signed with the role `start`, and the first of two.
fn end_of<'a>(ledger: &'a Ledger, session: &str) -> Option<&'a stamps::Entry> {
    ledger
        .entries
        .iter()
        .filter(|entry| entry.counts.is_ok() && entry.kind == Kind::End)
        .find(|entry| stamps::session_named(&entry.first, stamps::END) == Some(session))
}

/// How the session of the stamp `session` ended, from its end on the ref of `ledger` that counts (WB-STATUS-181), or
/// `unknown` where it has none (WB-STATUS-182). An end that is not signed with the role `start` does not count
/// (WB-STATUS-206); of two ends of one session only the first counts (#366).
pub fn of_session(ledger: &Ledger, session: &str) -> &'static str {
    end_of(ledger, session).map_or(UNKNOWN, |entry| of_message(&entry.message))
}

/// The paths that the commits of the tester's sessions on the plan's ref changed, each with the first of those commits
/// that changed it (WB-VIEW-232, WB-VIEW-245): the commits are those the signed ends of the tester's sessions name in their
/// lines `taken back:`, never a note or a subject. Each must be on the branch at `started`, the commit the session of the
/// build or the fix starts from. The paths are what `git diff --name-only` prints for each commit.
///
/// Where they cannot be told (WB-VIEW-246) the error says why: a session of the tester with no end that counts, an end
/// that names no branch and no head (the view was kept, so what it held may be taken back later), an end from before the
/// lines `taken back:` and `seconds:`, or a commit that is not on the branch.
pub fn tester_paths(root: &str, plan: &str, started: &str) -> Result<Vec<(String, String)>, String> {
    let ledger = stamps::read(root, plan)?;
    let mut found: Vec<(String, String)> = Vec::new();
    for entry in crate::findings::kept_stamps(&ledger) {
        let tester = crate::starter::role_and_round("[stamp] ", &entry.first).is_some_and(|(role, _)| role == "tester");
        if !tester {
            continue;
        }
        let session = format!("the session of the tester {}", stamps::short_hash(&entry.commit));
        let Some(end) = end_of(&ledger, &entry.commit) else {
            return Err(format!(
                "{} has no end that counts on the plan's ref, so the tester's commits are not known",
                session
            ));
        };
        let line = |key: &str| {
            end.message
                .lines()
                .find_map(|line| line.strip_prefix(key))
                .is_some_and(|value| !value.is_empty())
        };
        let said = said_of(&end.message);
        if !line("branch: ") || !line("head: ") || said.word == UNKNOWN || said.seconds.is_none() {
            return Err(format!(
                "the end of {} names no branch and head, or no way it ended, or is from before the lines `taken back:`, so the tester's commits are not known",
                session
            ));
        }
        for commit in said.taken {
            let on_the_branch =
                crate::signers::git(root, &["merge-base", "--is-ancestor", &commit, started], None).is_ok();
            if !on_the_branch {
                return Err(format!(
                    "the end of {} names the commit {}, which is not on the plan's branch, so the tester's commits are not known",
                    session,
                    stamps::short_hash(&commit)
                ));
            }
            let parent = format!("{}^1", commit);
            let has_parent = crate::signers::git(root, &["rev-parse", "--verify", "-q", &parent], None).is_ok();
            let printed = if has_parent {
                crate::signers::git(
                    root,
                    &["diff", "--name-only", "-z", "--no-renames", &parent, &commit],
                    None,
                )?
            } else {
                crate::findings::files_of(root, &commit)?.join("\0").into_bytes()
            };
            for path in printed.split(|byte| *byte == 0).filter(|path| !path.is_empty()) {
                let path = String::from_utf8_lossy(path).to_string();
                if !found.iter().any(|(held, _)| *held == path) {
                    found.push((path, commit.clone()));
                }
            }
        }
    }
    Ok(found)
}
