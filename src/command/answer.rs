//! `wb answer`: its command line, not the module `crate::answer`.

use super::shared::whole_plan_of;
use crate::answer;
use crate::bounded;
use crate::init;
use crate::issue;
use crate::{named, next, quiet_of, usage_of, word, Quiet, Word};
use lexopt::Parser;
use std::io::{BufRead, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb answer <plan> [--details] [--show | --suggested | [--amend] <question> <answer>]` (#145). A change with no plan has no
/// questions to answer, so `--change` is no word of it (#659).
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
    let mut suggested = false;
    let mut show = false;
    let mut amend = false;
    let mut details = false;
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
            Word::Long(option) if option == "suggested" && !suggested => suggested = true,
            Word::Long(option) if option == "show" && !show => show = true,
            Word::Long(option) if option == "amend" && !amend => amend = true,
            Word::Long(option) if option == "details" && !details => details = true,
            found => {
                let refused = named(found, parser);
                return used(err, format!("'{}' is not known", refused));
            }
        }
    }
    let (on_value, rest) = match values.as_slice() {
        [issue, rest @ ..] => (issue.clone(), rest.to_vec()),
        [] => return used(err, "a plan is needed".to_string()),
    };
    if show && suggested {
        return used(
            err,
            "--show reads the questions and answers none, so it takes no --suggested".to_string(),
        );
    }
    if amend && (suggested || show) {
        let with = if suggested { "--suggested" } else { "--show" };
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
    // The details are of a question that is shown (#732).
    if details && (suggested || amend || !rest.is_empty()) {
        return used(
            err,
            "--details goes with the questions shown, so it takes no --suggested, no --amend and no question and answer"
                .to_string(),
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
        (_, true, _) => answer::Asked::Show { details },
        (true, _, _) => answer::Asked::Suggested(pairs),
        (false, _, true) => answer::Asked::Each { details },
        (false, _, false) => answer::Asked::Pairs(pairs),
    };
    if !issue::is_name(&on_value) {
        return used(
            err,
            format!(
                "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                on_value.escape_debug()
            ),
        );
    }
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
            let whole = match whole_plan_of(&root, &on_value, "wb answer", err) {
                // A branch made from a word that another plan's branch is made from too is refused (WB-JOB-283).
                Ok(whole) => match crate::plan::word_shared(&root, &whole) {
                    Some(why) => {
                        return crate::refusal::limit(err, "wb answer", format_args!("{}. Nothing is written.", why))
                    }
                    None => whole,
                },
                Err(code) => return code,
            };
            answer::answer(&root, &whole, &asked, input, out, err)
        }
    }
}
