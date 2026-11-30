//! `wb revert`.
//!
//! It is not the module `crate::revert`, which holds what the command works on.

use super::words::{renamed_role, whole_plan_of, STARTED};
use crate::bounded;
use crate::init;
use crate::issue;
use crate::prompt;
use crate::revert;
use crate::rules;
use crate::{named, next, quiet_of, word, Quiet, Word, USAGE};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb revert <plan> <role> [--round <n>]` and `wb revert --change <n> <role> [--round <n>]` (#142).
pub(crate) fn run_revert(parser: &mut Parser, err: &mut dyn Write) -> i32 {
    let used = |err: &mut dyn Write, why: String| {
        let _ = write!(err, "wb revert: {}\n\n{}", why, USAGE);
        2
    };
    let mut values: Vec<String> = Vec::new();
    let mut change: Option<String> = None;
    let mut round: Option<u64> = None;
    let mut quiet: Option<&'static str> = None;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return used(err, format!("'{}' is not known", refused)),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, why),
            Quiet::Not => {}
        }
        match found {
            Word::Value(value) if values.len() < 2 => values.push(word(value.as_bytes())),
            Word::Long(option) if option == "change" && change.is_none() => match parser.value() {
                Ok(value) => change = Some(word(value.as_bytes())),
                Err(_) => return used(err, "'--change' needs a change".to_string()),
            },
            Word::Long(option) if option == "round" && round.is_none() => {
                let Ok(value) = parser.value() else {
                    return used(err, "'--round' needs a round".to_string());
                };
                let given = word(value.as_bytes());
                match given.parse::<u64>() {
                    Ok(n) if n >= 1 && given.chars().all(|c| c.is_ascii_digit()) => round = Some(n),
                    _ => {
                        return used(
                            err,
                            format!(
                                "the value of '--round' is a whole number from 1, not '{}'",
                                given.escape_debug()
                            ),
                        )
                    }
                }
            }
            found => {
                let refused = named(found, parser);
                return used(err, format!("'{}' is not known", refused));
            }
        }
    }
    let (issue, role) = match (&change, values.as_slice()) {
        (Some(_), [role]) => (None, role.clone()),
        (Some(_), _) => return used(err, "a change is reverted with a role and no plan".to_string()),
        (None, [issue, role]) => (Some(issue.clone()), role.clone()),
        (None, _) => return used(err, "a plan and a role are needed, or --change and a role".to_string()),
    };
    // A role named as it was until 0.13.0 is not taken (#406): the new name is said.
    if rules::renamed(&role).is_some() {
        return used(err, renamed_role(&role));
    }
    if !STARTED.contains(&role.as_str()) {
        return used(
            err,
            format!(
                "'{}' is not a role of the revision: {}",
                role.escape_debug(),
                STARTED.join(", ")
            ),
        );
    }
    if let Some(issue) = &issue {
        if !issue::is_name(issue) {
            return used(
                err,
                format!(
                    "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                    issue.escape_debug()
                ),
            );
        }
    }
    if let Some(change) = &change {
        if !prompt::is_plain_name(change) {
            return used(err, format!("'{}' is not a change: a change is letters, digits, '.', '_' and '-', and does not start with '.' or '-'", change.escape_debug()));
        }
    }
    let on = match (&issue, &change) {
        (Some(issue), _) => revert::On::Issue(issue),
        (None, Some(change)) => revert::On::Change(change),
        (None, None) => return used(err, "a plan and a role are needed, or --change and a role".to_string()),
    };
    match init::repository_root(None) {
        Err(why) => {
            let _ = writeln!(err, "wb revert: {}.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb revert: this folder is not in a git repository. Watchbill is set up in one."
            );
            2
        }
        Ok(Some(root)) => {
            if bounded::is_absent(&Path::new(&root).join(init::CONFIG_FOLDER).join(init::CONFIG_FILE)) {
                let _ = writeln!(
                    err,
                    "wb revert: .watchbill/watchbill.yml is not there. Watchbill is not set up in this repository."
                );
                return 2;
            }
            // A plan named by a prefix of its hash (#365).
            let whole = match &on {
                revert::On::Issue(given) => match whole_plan_of(&root, given, "wb revert", err) {
                    Ok(whole) => Some(whole),
                    Err(code) => return code,
                },
                revert::On::Change(_) => None,
            };
            let on = match &whole {
                Some(whole) => revert::On::Issue(whole),
                None => on,
            };
            revert::revert(&root, on, &role, round, err)
        }
    }
}
