//! `wb log`.
//!
//! It is not the module `crate::log`, which holds what the command works on.

use super::words::{used, whole_plan_of};
use crate::init;
use crate::issue;
use crate::log;
use crate::sessions;
use crate::status;
use crate::{named, next, quiet_of, word, Quiet, Word};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;

/// `wb log <plan> [--oneline]` (#177): what was done to an issue, from the plan's ref and git alone. It only reads.
pub(crate) fn run_log(parser: &mut Parser, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let name = "wb log";
    let mut issue: Option<String> = None;
    let mut oneline = false;
    let mut quiet: Option<&'static str> = None;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return used(err, name, &format!("'{}' is not known", refused)),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, name, &why),
            Quiet::Not => {}
        }
        match found {
            Word::Value(value) if issue.is_none() => issue = Some(word(value.as_bytes())),
            Word::Value(value) => {
                return used(
                    err,
                    name,
                    &format!(
                        "one plan is taken, and '{}' is a second",
                        word(value.as_bytes()).escape_debug()
                    ),
                )
            }
            Word::Long(option) if option == "oneline" && oneline => {
                return used(err, name, "'--oneline' is given twice")
            }
            Word::Long(option) if option == "oneline" => match parser.optional_value() {
                Some(value) => {
                    return used(
                        err,
                        name,
                        &format!(
                            "'--oneline={}' is not known: it takes no value",
                            word(value.as_bytes()).escape_debug()
                        ),
                    )
                }
                None => oneline = true,
            },
            found => {
                let refused = named(found, parser);
                return used(err, name, &format!("'{}' is not known", refused));
            }
        }
    }
    let Some(issue) = issue else {
        return used(err, name, "a plan is needed");
    };
    if !issue::is_name(&issue) {
        return used(
            err,
            name,
            &format!(
                "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                issue.escape_debug()
            ),
        );
    }
    match init::repository_root(None) {
        Err(why) => {
            let _ = writeln!(err, "{}: {}.", name, why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "{}: this folder is not in a git repository. Watchbill is set up in one.",
                name
            );
            2
        }
        Ok(Some(root)) => match status::read_only_as(name, &root, err) {
            Ok(_guard) => match whole_plan_of(&root, &issue, name, err) {
                Ok(issue) => log::run(&root, &issue, oneline, sessions::state_folder().as_deref(), out, err),
                Err(code) => code,
            },
            Err(code) => code,
        },
    }
}
