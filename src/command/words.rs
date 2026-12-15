//! The words of `wb start`, `wb prompt` and `wb list`, and the line that reads them.

use super::shared::{a_name, renamed_role, used, value_of};
use super::stamps::{one_line, stamp_fault};
use crate::confidentiality;
use crate::prompt;
use crate::refusal;
use crate::rules;
use crate::{named, next, quiet_of, word, Quiet, Word};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// What `wb prompt <role> …` or `wb start <role> …` was given.
pub(crate) struct Words {
    pub(crate) role: String,
    /// The value of each placeholder given, the plan word among them as `plan`.
    pub(crate) values: Vec<(&'static str, String)>,
    pub(crate) parts: bool,
    pub(crate) stamp: bool,
    /// `--show-origin`: print the prompt with a line before each part that says where it comes from (#291).
    pub(crate) show_origin: bool,
    /// `--prompt` of `wb start <role>`: print the prompt, as `wb prompt` does.
    pub(crate) print: bool,
    pub(crate) runner: Option<String>,
    /// `--ignore-local` of `wb start <role>`: a local change under `reads` does not stop the start (#172).
    pub(crate) ignore_local: bool,
    /// `--ignore-kept` of `wb start <role>`: a view kept with work not taken back does not stop the start (#222).
    pub(crate) ignore_kept: bool,
    /// `--ignore-held` of `wb start <role>`: the last stamp of the plan with no end and no session of it on this machine
    /// does not stop the start (#718).
    pub(crate) ignore_held: bool,
    /// `--ignore-no-must` of `wb start fixer`: a review that left nothing to fix (no finding of the level `must` or
    /// `open`) does not stop the start (#765).
    pub(crate) ignore_no_must: bool,
    /// `--take-back` of `wb start <role> <plan>`: take back the kept view of that role and issue (#223).
    pub(crate) take_back: bool,
    /// `-n` or `--dry-run` of `wb start <role> <plan>`: say every reason the start is refused, and write nothing (#367).
    pub(crate) dry_run: bool,
    /// `-v` or `--verbose` of `wb start <role> <plan>`: say also what is recorded on the plan's ref and not posted to the
    /// tracker (#708).
    pub(crate) verbose: bool,
    /// `--format json` of `wb start <role> <plan> -n`: the dry run as JSON lines of the form `start` (#381).
    pub(crate) json: bool,
    /// `--unattended` of `wb start <role> <plan>`: no person is present, so no terminal is asked for, and the stamp says
    /// `started: unattended` (#650).
    pub(crate) unattended: bool,
}

impl Words {
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        value_of(&self.values, name)
    }

    /// Only what `wb prompt` does: print, and post and start nothing.
    pub(crate) fn prints(&self) -> bool {
        self.print || self.stamp || self.parts || self.show_origin
    }

    /// The word of `wb start <role>` that a dry run is not used with (#367): it prints, or it takes a view back.
    pub(crate) fn dry_run_clash(&self) -> Option<&'static str> {
        if !self.dry_run {
            return None;
        }
        if self.take_back {
            Some("--take-back")
        } else if self.print {
            Some("--prompt")
        } else if self.stamp {
            Some("--stamp")
        } else if self.parts {
            Some("--parts")
        } else if self.show_origin {
            Some("--show-origin")
        } else {
            None
        }
    }

    /// A reviewer or a fixer of a change with no plan (#116).
    pub(crate) fn alone(&self) -> bool {
        self.get("plan").is_none() && prompt::ALONE.contains(&self.role.as_str()) && self.get("change").is_some()
    }
}

/// With no organisation's file no AI is allowed (docs/revision.md, point 11): `wb prompt` and `wb start` refuse for
/// the file, with 1, before they read a word, a role or a plan (#545). Where the file is there, or is a thing that
/// the checks after it refuse, nothing is said here.
pub(crate) fn file_first(name: &str, organisation: &Path, err: &mut dyn Write) -> Result<(), i32> {
    if !organisation.exists() {
        if let Err(why) = confidentiality::read(organisation) {
            return Err(refusal::limit(err, name, why));
        }
    }
    Ok(())
}

/// Reads the words of `wb prompt`, where the first word is the role, or of `wb start <role>`, where `role` is given
/// and `--prompt` is taken too. What `wb prompt` refuses as used wrongly is refused here, in its order, with
/// its words after `name`. The status of a refusal is the error.
pub(crate) fn read_words(
    parser: &mut Parser,
    mut quiet: Option<&'static str>,
    name: &str,
    role: Option<&str>,
    err: &mut dyn Write,
) -> Result<Words, i32> {
    let starter = role.is_some();
    let mut role: Option<String> = role.map(str::to_string);
    let mut issue_word: Option<String> = None;
    let mut values: Vec<(&'static str, String)> = Vec::new();
    let (mut parts, mut stamp, mut print, mut ignore_local, mut ignore_kept, mut take_back) =
        (false, false, false, false, false, false);
    let (mut show_origin, mut dry_run, mut verbose, mut json, mut unattended) = (false, false, false, false, false);
    let (mut ignore_held, mut ignore_no_must) = (false, false);
    let mut runner: Option<String> = None;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return Err(used(err, name, &format!("'{}' is not known", refused))),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return Err(used(err, name, &why)),
            Quiet::Not => {}
        }
        match found {
            // `--ignore-branch` passed the guard of a checkout on another branch (#296), which is gone with it: no start
            // asks for a checkout of the plan's branch (#299).
            Word::Long(option) if starter && option == "ignore-branch" => {
                return Err(used(
                    err,
                    name,
                    "'--ignore-branch' is no longer known (#299): wb start makes the view from the plan's branch, whatever branch is checked out, so there is nothing to pass",
                ));
            }
            // `--no-push` kept the branch from being pushed after a session (#151): `wb` pushes no branch since #658.
            Word::Long(option) if starter && option == "no-push" => {
                return Err(used(
                    err,
                    name,
                    "'--no-push' is no longer known (#658): wb pushes no branch and opens no change after a session, so there is nothing to keep from it",
                ));
            }
            Word::Long(option)
                if option == "parts"
                    || option == "stamp"
                    || option == "show-origin"
                    || (starter
                        && (option == "prompt"
                            || option == "ignore-local"
                            || option == "ignore-kept"
                            || option == "ignore-held"
                            || option == "ignore-no-must"
                            || option == "take-back"
                            || option == "dry-run"
                            || option == "verbose"
                            || option == "unattended")) =>
            {
                let flag = match option.as_str() {
                    "parts" => &mut parts,
                    "stamp" => &mut stamp,
                    "show-origin" => &mut show_origin,
                    "ignore-local" => &mut ignore_local,
                    "ignore-kept" => &mut ignore_kept,
                    "ignore-held" => &mut ignore_held,
                    "ignore-no-must" => &mut ignore_no_must,
                    "dry-run" => &mut dry_run,
                    "take-back" => &mut take_back,
                    "verbose" => &mut verbose,
                    "unattended" => &mut unattended,
                    _ => &mut print,
                };
                if *flag {
                    return Err(used(err, name, &format!("'--{}' is given twice", option)));
                }
                *flag = true;
            }
            Word::Short('n') if starter => {
                if dry_run {
                    return Err(used(err, name, "'--dry-run' is given twice"));
                }
                dry_run = true;
            }
            Word::Short('v') if starter => {
                if verbose {
                    return Err(used(err, name, "'--verbose' is given twice"));
                }
                verbose = true;
            }
            // `--format` takes `json` alone (#381), the word of `wb status` (#378).
            Word::Long(option) if starter && option == "format" => {
                let Ok(value) = parser.value() else {
                    return Err(used(err, name, "'--format' needs a value: json"));
                };
                if value.to_str() != Some("json") {
                    let why = format!(
                        "'--format' takes json alone, not '{}'",
                        word(value.as_bytes()).escape_debug()
                    );
                    return Err(used(err, name, &why));
                }
                if json {
                    return Err(used(err, name, "'--format' is given twice"));
                }
                json = true;
            }
            Word::Long(option) if option == "runner" => {
                let Ok(value) = parser.value() else {
                    return Err(used(err, name, "'--runner' needs a value"));
                };
                let Ok(value) = value.into_string() else {
                    return Err(used(err, name, "the value of '--runner' is not UTF-8 text"));
                };
                if value.is_empty() {
                    return Err(used(err, name, "the value of '--runner' is empty"));
                }
                let value = match a_name(value, "--runner") {
                    Ok(value) => value,
                    Err(why) => return Err(used(err, name, &why)),
                };
                if runner.is_some() {
                    return Err(used(err, name, "'--runner' is given twice"));
                }
                if !one_line(&value) {
                    return Err(used(
                        err,
                        name,
                        "the value of '--runner' holds a control character or a line break, or white space at its start or end, and a stamp holds it as one line",
                    ));
                }
                runner = Some(value);
            }
            Word::Long(option) if prompt::PLACEHOLDERS.contains(&option.as_str()) => {
                let placeholder = prompt::PLACEHOLDERS.iter().find(|known| **known == option).unwrap();
                // A value is whatever follows, also when it starts with `-`.
                let value = match parser.value() {
                    Ok(value) => value,
                    Err(_) => return Err(used(err, name, &format!("'--{}' needs a value", option))),
                };
                let Ok(value) = value.into_string() else {
                    return Err(used(
                        err,
                        name,
                        &format!("the value of '--{}' is not UTF-8 text", option),
                    ));
                };
                if value.is_empty() {
                    return Err(used(err, name, &format!("the value of '--{}' is empty", option)));
                }
                if values.iter().any(|(given, _)| given == placeholder) {
                    return Err(used(err, name, &format!("'--{}' is given twice", option)));
                }
                values.push((placeholder, value));
            }
            Word::Value(value) if role.is_none() => role = Some(word(value.as_bytes())),
            Word::Value(value) if issue_word.is_none() => issue_word = Some(word(value.as_bytes())),
            found => {
                let refused = named(found, parser);
                return Err(used(err, name, &format!("'{}' is not known", refused)));
            }
        }
    }
    // With no person present, a guard is not passed (#650): its flag is used wrongly, before any other check. Nor is
    // a word that only prints, or a take-back, which a person runs.
    if unattended {
        let guard = [
            ("--ignore-local", ignore_local),
            ("--ignore-kept", ignore_kept),
            ("--ignore-held", ignore_held),
            ("--ignore-no-must", ignore_no_must),
        ];
        if let Some((flag, _)) = guard.iter().find(|(_, given)| *given) {
            let why = format!(
                "'{}' and '--unattended' are not used together: a guard is a person's to pass, and no person is present",
                flag
            );
            return Err(used(err, name, &why));
        }
        let other = [
            ("--prompt", print),
            ("--stamp", stamp),
            ("--parts", parts),
            ("--show-origin", show_origin),
            ("--take-back", take_back),
        ];
        if let Some((flag, _)) = other.iter().find(|(_, given)| *given) {
            return Err(used(
                err,
                name,
                &format!("'{}' and '--unattended' are not used together", flag),
            ));
        }
    }
    let Some(role) = role else {
        return Err(used(err, name, "a role is needed"));
    };
    if rules::renamed(&role).is_some() {
        return Err(used(err, name, &renamed_role(&role)));
    }
    if stamp && parts {
        return Err(used(err, name, "'--stamp' and '--parts' are not used together"));
    }
    if show_origin && (stamp || parts) {
        let other = if stamp { "--stamp" } else { "--parts" };
        return Err(used(
            err,
            name,
            &format!("'--show-origin' and '{}' are not used together", other),
        ));
    }
    // A session that `wb start <role>` starts takes the organisation's default runner, when none is given (#84).
    let prints = !starter || print || stamp || parts || show_origin;
    if role == "planner" && runner.is_none() && prints {
        return Err(used(
            err,
            name,
            "the planner is handed out only to a runner that the organisation's file clears for it: give '--runner <name>'",
        ));
    }
    if let Some(word) = issue_word {
        if values.iter().any(|(given, _)| *given == "plan") {
            return Err(used(err, name, "the plan is given as a word and as '--plan'"));
        }
        if word.is_empty() {
            return Err(used(err, name, "the plan word is empty"));
        }
        values.push(("plan", word));
    }
    // Only the reviewer and the fixer take a change alone, with no plan (#116). The tester and the coder
    // work for a plan, and are used wrongly without one.
    let has_issue = values.iter().any(|(given, _)| *given == "plan");
    if !has_issue && (role == "tester" || role == "coder") {
        return Err(used(
            err,
            name,
            &format!(
                "the {} is handed out for a plan: give it as the word after the role, or as '--plan'",
                role
            ),
        ));
    }
    // A stamp printed, or posted by `wb start <role>`, holds each value as one line.
    if stamp || !prints {
        if let Some(why) = stamp_fault(&values) {
            return Err(used(err, name, &why));
        }
    }
    Ok(Words {
        role,
        values,
        parts,
        stamp,
        show_origin,
        print,
        runner,
        ignore_local,
        ignore_kept,
        ignore_held,
        ignore_no_must,
        take_back,
        dry_run,
        verbose,
        json,
        unattended,
    })
}
