//! How a session ended (#415): the line `end: <word>` of its signed record `[end] <stamp>` on the plan's ref (#366),
//! which `wb start` writes when the session ends, and which `wb log` and `wb status` read. A round with no end, whose
//! session no longer runs, gets its end from a take-back (`wb start --take-back`, `wb clean`): `brought` where its work
//! was brought into the plan (WB-BUILD-466), else `interrupted` (WB-BUILD-516). The word is one of `WORDS`;
//! `unknown` is worked out where a stamp has no end that counts, and is never written (WB-BUILD-221). What decides is
//! the record alone, never the lines a start leaves on a machine (WB-STATUS-184).
//!
//! After the line `end:` the end holds (#680), in this order: a line `taken back: <whole hash>` for each commit taken
//! back from the view, oldest first (WB-BUILD-371); `seconds: <n>`, the whole seconds the session ran (WB-BUILD-372),
//! which an end by a take-back has not, as they are not known;
//! and, where the proxy of `reach` refused connections, `refused: <count>` and a line `refused to: <host>:<port>` for
//! each place it refused, at most 20 (WB-BUILD-373). `wb log` and `wb status` read how a session
//! ended, how long it ran and what was taken back from these lines alone (`said`, WB-STATUS-345), never from `outcome`
//! or a note.

use crate::stamps::{self, Kind, Ledger};

/// The words of the line `end:`, the only ones `wb` writes (WB-BUILD-467, WB-BUILD-221).
pub const WORDS: [&str; 5] = ["completed", "failed", "cancelled", "interrupted", BROUGHT];

/// The word of the end of a round whose work a take-back brought into the plan (WB-BUILD-466): neither `failed` nor
/// `interrupted`, so no gate of an unattended start holds for it (WB-BUILD-467).
pub const BROUGHT: &str = "brought";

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
    let mut text = taken_lines(taken);
    text.push_str(&format!("seconds: {}\n", seconds));
    if refused > 0 {
        text.push_str(&format!("refused: {}\n", refused));
        for place in places {
            text.push_str(&format!("refused to: {}\n", place));
        }
    }
    text
}

/// `1 connection`, `3 connections`: how many the proxy refused, as a line says it.
pub(crate) fn connections(count: usize) -> String {
    format!("{} connection{}", count, if count == 1 { "" } else { "s" })
}

/// The line `taken back: <hash>` of each of the commits `taken`, in their order.
pub fn taken_lines(taken: &[String]) -> String {
    taken.iter().map(|commit| format!("taken back: {}\n", commit)).collect()
}

/// What the end of a session says (#680): how it ended, how long it ran, and the commits taken back, oldest first.
pub struct Said {
    pub word: &'static str,
    /// The whole seconds of the line `seconds:`, where the end holds one.
    pub seconds: Option<u64>,
    /// The whole hashes of the lines `taken back:`, as written: oldest first.
    pub taken: Vec<String>,
    /// How many connections the proxy refused, the line `refused:`, 0 where the end holds none.
    pub refused: usize,
    /// The hosts of the lines `refused to:`, as written, in the order the end names them.
    pub refused_to: Vec<String>,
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
        refused: after
            .iter()
            .find_map(|line| line.strip_prefix("refused: "))
            .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse().ok())
            .unwrap_or_default(),
        refused_to: after
            .iter()
            .filter_map(|line| line.strip_prefix("refused to: "))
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
            refused: 0,
            refused_to: Vec::new(),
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

/// How the session of the stamp `session` ended, from its end on the ref of `ledger` that counts (WB-STATUS-442), or
/// `unknown` where it has none (WB-STATUS-182). An end that is not signed with the role `start` does not count
/// (WB-STATUS-206); of two ends of one session only the first counts (#366).
pub fn of_session(ledger: &Ledger, session: &str) -> &'static str {
    end_of(ledger, session).map_or(UNKNOWN, |entry| of_message(&entry.message))
}

/// The end that counts of `session` on the ledger, if there is one.
pub(crate) fn end_entry<'a>(ledger: &'a Ledger, session: &str) -> Option<&'a stamps::Entry> {
    end_of(ledger, session)
}
