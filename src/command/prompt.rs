//! `wb prompt` and the print of a prompt: the command line, not the module `crate::prompt`.

use super::handout::{hand_out, now, stamp_of, Handed};
use super::shared::whole_plan;
use super::words::{file_first, read_words, Words};
use crate::prompt::{self};
use crate::refusal;
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

/// `wb prompt`, with the words after `prompt`, in the repository of `folder`, and the organisation's file at
/// `organisation`. `run` gives the folder it runs in and the path fixed in `wb`
/// (`confidentiality::ORGANISATION_FILE`); this is so that a test can give its own, as `revision` does (#93).
/// The variables `GIT_*` of this process are not handed to git here: `folder` alone says the repository.
pub fn prompt(args: &[OsString], folder: &Path, organisation: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = run_prompt(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        organisation,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// Prints what was handed out, as `wb prompt` prints it: the stamp, the parts, or the text.
pub(crate) fn print(name: &str, words: &Words, handed: &Handed, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if words.stamp {
        match stamp_of(
            &words.role,
            handed,
            words.runner.as_deref().unwrap_or_default(),
            None,
            None,
            now(),
        ) {
            Ok(text) => {
                let _ = out.write_all(text.as_bytes());
            }
            Err(why) => return refusal::limit(err, name, why),
        }
    } else if words.parts {
        let mut lines: String = handed
            .found
            .parts
            .iter()
            .map(|part| format!("{}  {}\n", part.hash, part.path))
            .collect();
        if let (Some(cleared), Some(runner)) = (&handed.cleared, &words.runner) {
            lines.push_str(&format!("level: {}\nrunner: {}\n", cleared.level, runner));
        }
        let _ = out.write_all(lines.as_bytes());
    } else if words.show_origin {
        let _ = out.write_all(show_origin(words, handed).as_bytes());
    } else {
        let _ = out.write_all(handed.found.text.as_bytes());
    }
    0
}

/// Where the value of a placeholder in a prompt came from (#291).
fn placeholder_source(name: &str, words: &Words, handed: &Handed) -> String {
    if words.get(name).is_some() {
        return "given on the command line".to_string();
    }
    if prompt::NAMED_BY_WB.contains(&name) {
        return "named by wb".to_string();
    }
    match name {
        "checkout" => "the root of the repository".to_string(),
        "requirements" => match &handed.file {
            Some(file) => format!("the plan's file {}", file.path),
            None => "the default text, as no plan's file is used".to_string(),
        },
        "plan" | "issue_address" if words.alone() => "none: the change has no plan".to_string(),
        "issue_address"
            if words
                .get("plan")
                .is_some_and(|plan| crate::plan::posts_nothing(&handed.root, plan)) =>
        {
            "none: the plan is a plan of wb plan, which has no issue".to_string()
        }
        "issue_address" | "change_address" => format!("the pattern {} of watchbill.yml (HEAD)", name),
        "branch" if words.alone() => "the branch checked out".to_string(),
        "branch" if words.role == "planner" => "the pattern branch of watchbill.yml (HEAD)".to_string(),
        "branch" => "the pattern branch of watchbill.yml (HEAD) and the branches of the repository".to_string(),
        "round" => "worked out from the stamps on the plan's ref or the comments on the change".to_string(),
        "change" => "worked out from the branch of the plan".to_string(),
        "classed" => "classed: of watchbill.yml (HEAD)".to_string(),
        "classed_touched" => "the diff of the change's branch, and classed: of watchbill.yml (HEAD)".to_string(),
        _ => "given on the command line".to_string(),
    }
}

/// The prompt with, before each part, one line that says its kind, its path, where it was read from and its hash (the
/// hash of its `part:` line), and below it one line for each placeholder the part holds, `{name}` and where its value
/// came from (#291). The lines of the parts, put one after the other, are the prompt.
fn show_origin(words: &Words, handed: &Handed) -> String {
    let mut shown = String::new();
    for segment in &handed.found.segments {
        match &segment.part {
            Some(part) => {
                let source = match segment.kind {
                    "project" => "  (HEAD)",
                    "plan" => "  (accepted)",
                    _ => "",
                };
                shown.push_str(&format!("# {}  {}{}  {}\n", segment.kind, part.path, source, part.hash));
            }
            None => shown.push_str("# wb  the line between the revision's text and the project's\n"),
        }
        for name in &segment.used {
            shown.push_str(&format!(
                "# {{{}}}  {}\n",
                name,
                placeholder_source(name, words, handed)
            ));
        }
        shown.push_str(&segment.text);
    }
    shown
}

/// `wb prompt <role> [--<placeholder> X]... [--runner <name>] [--parts]`: the prompt of a role, filled from
/// one option for each placeholder of the list (`prompt::PLACEHOLDERS`), or with `--parts` the path and hash
/// of each of its parts. Nothing is printed unless the check of `wb check` holds and the prompt can be put
/// together. The planner is handed out only to a runner the organisation's file clears for it (#93). It
/// writes nothing.
pub(crate) fn run_prompt(
    parser: &mut Parser,
    folder: Option<&Path>,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = "wb prompt";
    if let Err(status) = file_first(name, organisation, err) {
        return status;
    }
    let mut words = match read_words(parser, None, name, None, err) {
        Ok(words) => words,
        Err(status) => return status,
    };
    if let Err(why) = whole_plan(&mut words.values, folder) {
        return refusal::limit(err, name, format_args!("{}. Nothing read.", why));
    }
    match hand_out(name, &words, folder, organisation, false, err) {
        Ok(handed) => print(name, &words, &handed, out, err),
        Err(status) => status,
    }
}
