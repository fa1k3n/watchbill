//! Each refusal of each command is a limit or a guard (#180), and says which.
//!
//! A limit is what no flag of `wb` passes: the view, classed code, the acceptance, the rule table, the checks
//! that a file is as `HEAD` has it, the bounded reads, the sandbox, the checks of a take-back, and a fault `wb`
//! cannot go past. A guard protects a person's time, and names the flag that passes it, and that flag passes it
//! alone. There is no general `--force`.
//!
//! A refusal is written on standard error, after the command's name as every line of `wb` is:
//! `<command>: limit: <why>` or `<command>: guard: <why>`. A message of several lines has the label on its first.
//! Standard output does not change: the plumbing's output is fixed. Every place that ends a command with 1 for a
//! refusal writes it here. A 1 that is an answer, not a refusal, is marked by `answer` where it is given. Every
//! command's status passes `ended`, which in a test build holds that a 1 came with one or the other.

use std::cell::Cell;
use std::fmt::Display;
use std::io::Write;

thread_local! {
    /// Whether a refusal was written since the command began, on this thread.
    static SAID: Cell<bool> = const { Cell::new(false) };
    /// Whether a 1 was marked as an answer since the command began, on this thread.
    static ANSWERED: Cell<bool> = const { Cell::new(false) };
    /// Whether `-q` was given to the command that is running, on this thread (#285).
    static QUIET: Cell<bool> = const { Cell::new(false) };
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
    QUIET.with(|quiet| quiet.set(false));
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
    QUIET.with(|quiet| quiet.set(false));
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
