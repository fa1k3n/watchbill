//! `wb answer`: its command line, not the module `crate::answer`.

use super::shared::whole_plan_of;
use crate::answer;
use crate::bounded;
use crate::init;
use crate::issue;
use crate::prompt;
use crate::{named, next, quiet_of, usage_of, word, Quiet, Word};
use lexopt::Parser;
use std::io::{BufRead, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb answer <plan> [--show | --suggested | [--amend] <question> <answer>]` and `wb answer --change <n> […]` (#145).
pub(crate) fn run_answer(
    parser: &mut Parser,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let used = |err: &mut dyn Write, why: String| {
        let _ = write!(err, "wb answer: {}\n\n{}", why, usage_of("answer"));
        2
    };
    let mut values: Vec<String> = Vec::new();
    let mut change: Option<String> = None;
    let mut suggested = false;
    let mut show = false;
    let mut amend = false;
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
            Word::Value(value) => values.push(word(value.as_bytes())),
            Word::Long(option) if option == "change" && change.is_none() => match parser.value() {
                Ok(value) => change = Some(word(value.as_bytes())),
                Err(_) => return used(err, "'--change' needs a change".to_string()),
            },
            Word::Long(option) if option == "suggested" && !suggested => suggested = true,
            Word::Long(option) if option == "show" && !show => show = true,
            Word::Long(option) if option == "amend" && !amend => amend = true,
            found => {
                let refused = named(found, parser);
                return used(err, format!("'{}' is not known", refused));
            }
        }
    }
    let (on_value, rest) = match (&change, values.as_slice()) {
        (Some(change), rest) => (change.clone(), rest.to_vec()),
        (None, [issue, rest @ ..]) => (issue.clone(), rest.to_vec()),
        (None, []) => return used(err, "a plan is needed, or --change and a change".to_string()),
    };
    if show && suggested {
        return used(
            err,
            "--show reads the questions and answers none, so it takes no --suggested".to_string(),
        );
    }
    if amend && (suggested || show || change.is_some()) {
        let with = match (suggested, show) {
            (true, _) => "--suggested",
            (_, true) => "--show",
            _ => "--change",
        };
        return used(
            err,
            format!("--amend amends the answers of a plan, so it takes no {}", with),
        );
    }
    if amend && rest.is_empty() {
        return used(
            err,
            "--amend needs the questions and their new answers: wb answer <plan> --amend <question> <answer>"
                .to_string(),
        );
    }
    if show && !rest.is_empty() {
        return used(
            err,
            "--show reads the questions and answers none, so it takes no question and answer".to_string(),
        );
    }
    if rest.len() % 2 == 1 {
        let why = match rest.len() {
            1 => "a question is named with its answer: wb answer <plan> <question> <answer>".to_string(),
            _ => "a question and its answer are two words, and the pairs repeat: put an answer of several words in quotes".to_string(),
        };
        return used(err, why);
    }
    let mut pairs: Vec<(String, String)> = Vec::new();
    for pair in rest.chunks(2) {
        if pair[1].chars().any(char::is_control) {
            return used(err, "an answer is one line, with no control character".to_string());
        }
        if pairs
            .iter()
            .any(|(known, _)| answer::whole_name(&on_value, known) == answer::whole_name(&on_value, &pair[0]))
        {
            return used(err, format!("the question '{}' is named twice", pair[0].escape_debug()));
        }
        pairs.push((pair[0].clone(), pair[1].clone()));
    }
    let asked = match (suggested, show, pairs.is_empty()) {
        (_, _, false) if amend => answer::Asked::Amend(pairs),
        (_, true, _) => answer::Asked::Show,
        (true, _, _) => answer::Asked::Suggested(pairs),
        (false, _, true) => answer::Asked::Each,
        (false, _, false) => answer::Asked::Pairs(pairs),
    };
    if change.is_none() && !issue::is_name(&on_value) {
        return used(
            err,
            format!(
                "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                on_value.escape_debug()
            ),
        );
    }
    if change.is_some() && !prompt::is_plain_name(&on_value) {
        return used(err, format!("'{}' is not a change: a change is letters, digits, '.', '_' and '-', and does not start with '.' or '-'", on_value.escape_debug()));
    }
    let on = match &change {
        Some(change) => answer::On::Change(change),
        None => answer::On::Issue(&on_value),
    };
    match init::repository_root(None) {
        Err(why) => {
            let _ = writeln!(err, "wb answer: {}.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb answer: this folder is not in a git repository. Watchbill is set up in one."
            );
            2
        }
        Ok(Some(root)) => {
            if bounded::is_absent(&Path::new(&root).join(init::CONFIG_FOLDER).join(init::CONFIG_FILE)) {
                let _ = writeln!(
                    err,
                    "wb answer: .watchbill/watchbill.yml is not there. Watchbill is not set up in this repository."
                );
                return 2;
            }
            // A plan named by a prefix of its hash (#365).
            let whole = match &on {
                answer::On::Issue(given) => match whole_plan_of(&root, given, "wb answer", err) {
                    // The word a pattern is given is the plan's alone (WB-JOB-283).
                    Ok(whole) => match crate::plan::word_shared(&root, &whole) {
                        Some(why) => {
                            return crate::refusal::limit(err, "wb answer", format_args!("{}. Nothing posted.", why))
                        }
                        None => Some(whole),
                    },
                    Err(code) => return code,
                },
                answer::On::Change(_) => None,
            };
            let on = match &whole {
                Some(whole) => answer::On::Issue(whole),
                None => on,
            };
            answer::answer(&root, on, &asked, input, out, err)
        }
    }
}
