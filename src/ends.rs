//! How a session ended (#415): the line `end: <word>` of its signed record `[end] <stamp>` on the plan's ref (#366),
//! which `wb start` writes when the session ends, and which `wb log` and `wb status` read. The word is one of `WORDS`;
//! `unknown` is worked out where a stamp has no end that counts, and is never written (WB-BUILD-221). What decides is
//! the record alone, never the lines a start leaves on a machine (WB-STATUS-184).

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

/// How the session of the stamp `session` ended, from its end on the ref of `ledger` that counts (WB-STATUS-181), or
/// `unknown` where it has none (WB-STATUS-182). An end that is not signed with the role `start` does not count
/// (WB-STATUS-206); of two ends of one session only the first counts (#366).
pub fn of_session(ledger: &Ledger, session: &str) -> &'static str {
    ledger
        .entries
        .iter()
        .filter(|entry| entry.counts.is_ok() && entry.kind == Kind::End)
        .find(|entry| stamps::session_named(&entry.first, stamps::END) == Some(session))
        .map_or(UNKNOWN, |entry| of_message(&entry.message))
}
