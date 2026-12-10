//! `wb accept`: its command line.

use crate::init;
use crate::issue;
use crate::plan;
use crate::refusal;
use crate::sessions;
use crate::signers;
use crate::{named, next, quiet_of, usage_of, word, Quiet, Word};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb accept <plan>` (#365): accepts what waits for a person, the plan's file or the work (`plan::accept`).
pub(crate) fn run_accept(parser: &mut Parser, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let used = |err: &mut dyn Write, why: String| {
        let _ = write!(err, "wb accept: {}\n\n{}", why, usage_of("accept"));
        2
    };
    let mut issue: Option<String> = None;
    let mut commit = true;
    let mut quiet: Option<&'static str> = None;
    // `-v` or `--verbose`, as it was typed (#725): the names of the questions a refusal of the plan's file counts.
    let mut verbose: Option<&'static str> = None;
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
        let form = match &found {
            Word::Short('v') => Some("-v"),
            Word::Long(option) if option == "verbose" => Some("--verbose"),
            _ => None,
        };
        if let Some(form) = form {
            match verbose {
                Some(first) if first == form => return used(err, format!("'{}' is given twice", form)),
                Some(_) => return used(err, "'-v' and '--verbose' are both given".to_string()),
                None => verbose = Some(form),
            }
            continue;
        }
        match found {
            Word::Long(option) if option == "no-commit" => {
                if !commit {
                    return used(err, "'--no-commit' is given twice".to_string());
                }
                commit = false;
            }
            Word::Short('n') => {
                if !commit {
                    return used(err, "'--no-commit' is given twice".to_string());
                }
                commit = false;
            }
            Word::Value(value) if issue.is_none() => issue = Some(word(value.as_bytes())),
            found => {
                let refused = named(found, parser);
                return used(err, format!("'{}' is not known", refused));
            }
        }
    }
    let Some(issue) = issue else {
        return used(err, "a plan is needed".to_string());
    };
    if !issue::is_name(&issue) {
        return used(
            err,
            format!(
                "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                issue
            ),
        );
    }
    match init::repository_root(None) {
        Err(why) => {
            let _ = writeln!(err, "wb accept: {}.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb accept: this folder is not in a git repository. Watchbill is set up in one."
            );
            2
        }
        Ok(Some(root)) => {
            // Without `.watchbill/signers` on the default branch no acceptance counts (#323): refused with 1 before the
            // acceptance of the file is looked at, where Watchbill is set up.
            let set_up = !crate::bounded::is_absent(&Path::new(&root).join(".watchbill").join("watchbill.yml"));
            if let Some(why) = signers::missing(&signers::load(&root), "accept").filter(|_| set_up) {
                return refusal::limit(err, "wb accept", format_args!("{}. Nothing written.", why));
            }
            // What waits for a person: the plan's file, or the work (#365).
            plan::accept(
                &root,
                &issue,
                commit,
                verbose.is_some(),
                sessions::state_folder().as_deref(),
                out,
                err,
            )
        }
    }
}
