//! Each refusal of each command is a limit or a guard (#180), and says which.
//!
//! A limit is what no flag of `wb` passes: the view, classed code, the acceptance, the rule table, the checks
//! that a file is as `HEAD` has it, the bounded reads, the sandbox, the checks of a take-back, and a fault `wb`
//! cannot go past. A guard protects a person's time, and names the flag that passes it, and that flag passes it
//! alone. There is no general `--force`.
//!
//! A refusal is written on standard error, after the command's name as every line of `wb` is:
//! `<command>: limit: <why>` or `<command>: guard: <why>`. A message of several lines has the label on its first, and a
//! line of it that starts with `hint:` says the step that mends it, as git's does. On a terminal the label is red and
//! `hint:` yellow (#733).
//! Standard output does not change: the plumbing's output is fixed. Every place that ends a command with 1 for a
//! refusal writes it here. A 1 that is an answer, not a refusal, is marked by `answer` where it is given. Every
//! command's status passes `ended`, which in a test build holds that a 1 came with one or the other.

use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::io::Write;

thread_local! {
    /// Whether a refusal was written since the command began, on this thread.
    static SAID: Cell<bool> = const { Cell::new(false) };
    /// Whether a 1 was marked as an answer since the command began, on this thread.
    static ANSWERED: Cell<bool> = const { Cell::new(false) };
    /// Whether `-q` was given to the command that is running, on this thread (#285).
    static QUIET: Cell<bool> = const { Cell::new(false) };
    /// Whether the command that is running says one line for each write, its detail only with `-v` (#733).
    static TERSE: Cell<bool> = const { Cell::new(false) };
    /// Whether the program writes on the real standard error, which `main` says: a library call in a test does not.
    static REAL: Cell<bool> = const { Cell::new(false) };
    /// The value of `--color` of the command that is running, where it takes the flag and was given it.
    static WHEN: Cell<Option<bool>> = const { Cell::new(None) };
    /// The plan `wb accept` is of: its whole hash, and the word its refusals name it by (#733).
    static PLAN: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// The command says one line for each write, and its detail only with `-v`, which was not given (#733): `wb start` of a
/// session, and `wb accept`. The commands that share code with them, as `wb answer`, never say this, and keep their lines.
pub fn set_terse() {
    TERSE.with(|terse| terse.set(true));
}

/// Whether the command that runs leaves out its detail.
pub fn terse() -> bool {
    TERSE.with(Cell::get)
}

/// Writes a line of detail: what is about to be written, where, and how. Left out where `set_terse` was called. Never
/// what a person must act on.
pub fn detail(out: &mut dyn Write, line: std::fmt::Arguments) {
    if !terse() {
        // A failed write, such as a closed pipe, does not change what the command ended with.
        let _ = writeln!(out, "{}", line);
    }
}

/// As `detail`, for a line that only informs: `-q` leaves it out too (#285).
pub fn inform_detail(out: &mut dyn Write, line: std::fmt::Arguments) {
    if !terse() {
        inform(out, line);
    }
}

/// `main` runs the command with the real standard error: a refusal may be coloured there (WB-CMD-415).
pub fn on_standard_error() {
    REAL.with(|real| real.set(true));
}

/// `--color=<when>` was given to a command that takes it: it decides the colour of its refusals too.
pub(crate) fn set_color(when: &str) {
    WHEN.with(|held| held.set(Some(crate::command::color::color_is_wanted(Some(when), true))));
}

/// Whether the word of a refusal and of a hint is coloured: on the real standard error alone.
fn colored() -> bool {
    REAL.with(Cell::get)
        && WHEN
            .with(Cell::get)
            .unwrap_or_else(|| crate::command::color::color_is_wanted(None, true))
}

/// The word that starts a hint, and git's colours of an error and of a hint.
const HINT: &str = "hint:";
const RED: &str = "\x1b[31m";
const YELLOW: &str = "\x1b[33m";
const NONE: &str = "\x1b[m";

/// `text`, with its first word, `word`, in `color`.
fn painted(text: &str, word: &str, color: &str) -> String {
    match text.strip_prefix(word) {
        Some(rest) => format!("{}{}{}{}", color, word, NONE, rest),
        None => text.to_string(),
    }
}

/// Writes a line `hint: <what to do>`, as git does.
pub fn hint(err: &mut dyn Write, what: impl Display) {
    let line = format!("{} {}", HINT, what);
    let _ = if colored() {
        writeln!(err, "{}", painted(&line, HINT, YELLOW))
    } else {
        writeln!(err, "{}", line)
    };
}

/// What was said on standard error, without the colour `say` gives it: the lines of a start keep the plain words.
pub(crate) fn uncolored(said: &[u8]) -> Vec<u8> {
    let mut text = String::from_utf8_lossy(said).into_owned();
    for (color, word) in [(RED, "limit:"), (RED, "guard:"), (YELLOW, HINT)] {
        text = text.replace(&format!("{}{}{}", color, word, NONE), word);
    }
    text.into_bytes()
}

/// The refusals of `wb accept` name the plan of the whole hash `hash` by `said`, its name or its short hash, and by no
/// other word (WB-CMD-414). Only a plan named by a hash has two words.
pub(crate) fn name_plan(hash: &str, said: &str) {
    PLAN.with(|plan| *plan.borrow_mut() = Some((hash.to_string(), said.to_string())));
}

/// `message` with the plan of `name_plan` named as it says: its whole hash and its first 12 hex digits, where they stand
/// as a word. A ref, the path of a file and the name of a question keep the hash.
fn with_plan_named(message: &str) -> String {
    PLAN.with(|plan| match &*plan.borrow() {
        Some((hash, said)) => named_in(message, hash, said),
        None => message.to_string(),
    })
}

fn named_in(message: &str, hash: &str, said: &str) -> String {
    let short = hash.get(..12).unwrap_or(hash);
    let mut text = String::new();
    let mut rest = message;
    while let Some(at) = rest.find(short) {
        let (before, from) = rest.split_at(at);
        let length = if from.starts_with(hash) {
            hash.len()
        } else {
            short.len()
        };
        let (word, after) = from.split_at(length);
        let last = before.chars().next_back().or_else(|| text.chars().next_back());
        let mut next = after.chars();
        let inside = last.is_some_and(|c| c.is_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'))
            || match next.next() {
                Some('.') => next.next().is_some_and(char::is_alphanumeric),
                Some(c) => c.is_alphanumeric() || matches!(c, '/' | '-' | '_'),
                None => false,
            };
        text.push_str(before);
        text.push_str(if inside { word } else { said });
        rest = after;
    }
    text.push_str(rest);
    text
}

/// `-q` or `--quiet` was given: the command leaves out the lines that only inform (#285). Never a refusal, never
/// what a command says before it writes, never the output a script reads.
pub fn set_quiet() {
    QUIET.with(|quiet| quiet.set(true));
}

/// Whether the command that runs was given `-q` or `--quiet`: it says the lines that only inform through `inform`.
pub fn quiet() -> bool {
    QUIET.with(Cell::get)
}

/// Writes a line that only informs, unless `-q` was given (#285).
pub fn inform(out: &mut dyn Write, line: std::fmt::Arguments) {
    if !quiet() {
        // A failed write, such as a closed pipe, does not change what the command ended with.
        let _ = writeln!(out, "{}", line);
    }
}

/// A command begins: nothing is said or marked yet.
pub fn begin() {
    SAID.with(|said| said.set(false));
    ANSWERED.with(|answered| answered.set(false));
    reset();
}

/// What was given to one command holds for it alone.
fn reset() {
    QUIET.with(|quiet| quiet.set(false));
    TERSE.with(|terse| terse.set(false));
    WHEN.with(|when| when.set(None));
    PLAN.with(|plan| *plan.borrow_mut() = None);
}

/// Marks the 1 a command ends with as an answer, not a refusal: a check that does not hold, a path in no view, an
/// issue not read, a session that did not end with 0, a person's own no or end of input.
pub fn answer() {
    ANSWERED.with(|answered| answered.set(true));
}

/// What `ended` panics with. `guarded` aborts on it in a test build, so that the program run by a test ends with no
/// status at all, and every test that holds a status fails.
pub const FAULT: &str = "a status of 1 with no refusal said and no answer marked (#180)";

/// The status a command ends with. In a test build (debug assertions) a 1 that came with neither a refusal
/// written here nor a mark of an answer is a fault in `wb`: it is said on `err`, and the command panics with
/// `FAULT`.
pub fn ended(code: i32, err: &mut dyn Write) -> i32 {
    reset();
    if cfg!(debug_assertions) && code == 1 && !SAID.with(Cell::get) && !ANSWERED.with(Cell::get) {
        let _ = writeln!(
            err,
            "wb: a fault in wb: it ends with 1 with no line `limit:` or `guard:` and no mark of an answer (#180)."
        );
        std::panic::panic_any(FAULT);
    }
    code
}

/// The flags that pass a guard, each with its command: `--ignore-local` a local change under `reads` (#172),
/// `--ignore-kept` a view kept with work not taken back (#222), `--ignore-held` a plan held by a round with no end and no
/// session of it on this machine (#718), `--ignore-no-must` a fixer after a review that left nothing to fix (#765).
/// `--ignore-branch` (#296) went with the guard it passed,
/// as no start asks for a checkout of the plan's branch (#299). Since #404 `wb accept` commits nothing on a branch, so
/// its `--no-commit` passes no guard.
pub const GUARDS: [(&str, &str); 4] = [
    ("start", "--ignore-local"),
    ("start", "--ignore-kept"),
    ("start", "--ignore-held"),
    ("start", "--ignore-no-must"),
];

/// The message of a limit: `limit: ` and why.
pub fn limit_text(why: impl Display) -> String {
    format!("limit: {}", why)
}

/// The message of a guard: `guard: ` and why, which names `flag`.
pub fn guard_text(flag: &str, why: impl Display) -> String {
    let why = why.to_string();
    debug_assert!(why.contains(flag), "a guard names its flag {}: {}", flag, why);
    format!("guard: {}", why)
}

/// Writes a message that `limit_text` or `guard_text` made, after `name`, and gives 1.
pub fn say(err: &mut dyn Write, name: &str, message: &str) -> i32 {
    debug_assert!(
        message.starts_with("limit: ") || message.starts_with("guard: "),
        "{}",
        message
    );
    let message = with_plan_named(message);
    let message = if colored() {
        let mut lines = message.split('\n');
        let first = lines.next().unwrap_or_default();
        let mut text = painted(&painted(first, "limit:", RED), "guard:", RED);
        for line in lines {
            text.push('\n');
            text.push_str(&painted(line, HINT, YELLOW));
        }
        text
    } else {
        message
    };
    let _ = writeln!(err, "{}: {}", name, message);
    SAID.with(|said| said.set(true));
    1
}

/// A message without its label: the lines of a start keep why it was refused, and `check:` says at which check
/// (#124), as before #180.
pub fn unlabelled(message: &str) -> &str {
    message
        .strip_prefix("limit: ")
        .or_else(|| message.strip_prefix("guard: "))
        .unwrap_or(message)
}

/// Writes a limit after `name`, and gives 1.
pub fn limit(err: &mut dyn Write, name: &str, why: impl Display) -> i32 {
    say(err, name, &limit_text(why))
}

/// Writes a guard after `name`, naming `flag`, and gives 1.
pub fn guard(err: &mut dyn Write, name: &str, flag: &str, why: impl Display) -> i32 {
    say(err, name, &guard_text(flag, why))
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn test_WB_CMD_414_the_plan_s_hash_is_its_name_where_it_stands_as_a_word_and_stays_in_a_ref_a_path_and_a_question()
    {
        let hash = "0123456789abcdef0123456789abcdef01234567";
        let of = |text: &str| named_in(text, hash, "fixes");
        for (text, said) in [
            (format!("the plan {} waits", hash), "the plan fixes waits".to_string()),
            ("wb answer 0123456789ab.".to_string(), "wb answer fixes.".to_string()),
            (format!("\"wb answer {}\".", hash), "\"wb answer fixes\".".to_string()),
        ] {
            assert_eq!(of(&text), said);
        }
        for kept in [
            format!("refs/watchbill/plans/{}", hash),
            format!(".watchbill/plans/{}.yml", hash),
            format!("{}.tester.q1", hash),
            "0123456789abc".to_string(),
            "f0123456789ab".to_string(),
        ] {
            assert_eq!(of(&kept), kept);
        }
    }
}
