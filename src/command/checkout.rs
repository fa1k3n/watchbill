//! `wb checkout`: its command line, not the module `crate::checkout`.

use super::shared::{renamed_role, whole_plan_of, STARTED};
use crate::bounded;
use crate::checkout;
use crate::init;
use crate::issue;
use crate::prompt;
use crate::rules;
use crate::{named, next, quiet_of, word, Quiet, Word, usage_of};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// The role and the round of a session of a change with no plan, `<role>.<round>`, where it is one: the role one that
/// starts a session, the round a whole number from 1.
fn role_round(given: &str) -> Result<(String, u64), String> {
    let (role, round) = given.rsplit_once('.').ok_or_else(|| {
        format!(
            "the session of a change is <role>.<round>, not '{}'",
            given.escape_debug()
        )
    })?;
    // A role named as it was until 0.13.0 is not taken (#406): the new name is said.
    if rules::renamed(role).is_some() {
        return Err(renamed_role(role));
    }
    if !STARTED.contains(&role) {
        return Err(format!(
            "'{}' is not a role of the revision: {}",
            role.escape_debug(),
            STARTED.join(", ")
        ));
    }
    match round.parse::<u64>() {
        Ok(n) if n >= 1 && round.chars().all(|c| c.is_ascii_digit()) && !round.starts_with('0') => {
            Ok((role.to_string(), n))
        }
        _ => Err(format!(
            "the round of a session of a change is a whole number from 1, not '{}'",
            round.escape_debug()
        )),
    }
}

/// `wb checkout <plan> <session>` and `wb checkout --change <n> <role>.<round>` (#366).
pub(crate) fn run_checkout(parser: &mut Parser, err: &mut dyn Write) -> i32 {
    let used = |err: &mut dyn Write, why: String| {
        let _ = write!(err, "wb checkout: {}\n\n{}", why, usage_of("checkout"));
        2
    };
    let mut values: Vec<String> = Vec::new();
    let mut change: Option<String> = None;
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
            found => {
                let refused = named(found, parser);
                return used(err, format!("'{}' is not known", refused));
            }
        }
    }
    let on = match (&change, values.as_slice()) {
        (Some(change), [session]) => {
            if !prompt::is_plain_name(change) {
                return used(err, format!("'{}' is not a change: a change is letters, digits, '.', '_' and '-', and does not start with '.' or '-'", change.escape_debug()));
            }
            match role_round(session) {
                Ok((role, round)) => Err((change.clone(), role, round)),
                Err(why) => return used(err, why),
            }
        }
        (Some(_), _) => {
            return used(
                err,
                "a change is checked out with one session, <role>.<round>, and no plan".to_string(),
            )
        }
        (None, [plan, session]) => {
            if !issue::is_name(plan) {
                return used(
                    err,
                    format!(
                        "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                        plan.escape_debug()
                    ),
                );
            }
            if !checkout::is_session(session) {
                return used(
                    err,
                    format!(
                        "'{}' is not a session: a session is the hash of its stamp, or 7 or more of its first lower-case hex digits (`wb log {} --oneline` lists them)",
                        session.escape_debug(),
                        plan
                    ),
                );
            }
            Ok((plan.clone(), session.clone()))
        }
        (None, _) => {
            return used(
                err,
                "a plan and a session are needed, or --change and a session".to_string(),
            )
        }
    };
    match init::repository_root(None) {
        Err(why) => {
            let _ = writeln!(err, "wb checkout: {}.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb checkout: this folder is not in a git repository. Watchbill is set up in one."
            );
            2
        }
        Ok(Some(root)) => {
            if bounded::is_absent(&Path::new(&root).join(init::CONFIG_FOLDER).join(init::CONFIG_FILE)) {
                let _ = writeln!(
                    err,
                    "wb checkout: .watchbill/watchbill.yml is not there. Watchbill is not set up in this repository."
                );
                return 2;
            }
            match &on {
                // A plan named by a prefix of its hash (#365).
                Ok((given, session)) => match whole_plan_of(&root, given, "wb checkout", err) {
                    Ok(whole) => checkout::checkout(&root, checkout::On::Plan(&whole), session, err),
                    Err(code) => code,
                },
                Err((change, role, round)) => {
                    checkout::checkout(&root, checkout::On::Change(change, role, *round), "", err)
                }
            }
        }
    }
}
