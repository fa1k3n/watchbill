//! `wb init`.
//!
//! It is not the module `crate::init`, which holds what the command works on.

use super::words::{used, Machine};
use crate::init;
use crate::interrupt;
use crate::manifest;
use crate::refusal;
use crate::survey;
use crate::{named, next, quiet_of, Quiet, Word, USAGE, VERSION};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::Path;

/// `wb init`, with the words after `init`, in the repository of `folder`, on the machine `machine` says: `run` gives the
/// folder it runs in and what is fixed in `wb`; this is so that a test can give its own organisation's file, state
/// folder and bubblewrap (#289), as `start_on` does.
pub fn init_on(
    args: &[OsString],
    folder: &Path,
    machine: &Machine,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    refusal::begin();
    let code = run_init(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        machine,
        input,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// `wb init [--yes]`, or `wb init --survey [--runner <name>]` (#289).
pub(crate) fn run_init(
    parser: &mut Parser,
    folder: Option<&Path>,
    machine: &Machine,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut yes = false;
    let mut survey = false;
    let mut runner: Option<String> = None;
    let mut quiet: Option<&'static str> = None;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => {
                match quiet_of(&found, &mut quiet) {
                    Quiet::Taken => continue,
                    Quiet::Twice(why) => return used(err, "wb init", &why),
                    Quiet::Not => match found {
                        Word::Short('y') => {
                            yes = true;
                            continue;
                        }
                        Word::Long(option) if option == "yes" => {
                            yes = true;
                            continue;
                        }
                        Word::Long(option) if option == "survey" => {
                            if survey {
                                return used(err, "wb init", "'--survey' is given twice");
                            }
                            survey = true;
                            continue;
                        }
                        Word::Long(option) if option == "runner" => {
                            if runner.is_some() {
                                return used(err, "wb init", "'--runner' is given twice");
                            }
                            match parser.value() {
                            Ok(value) => match value.into_string() {
                                Ok(name) if !name.is_empty() && !name.chars().any(|c| c.is_control() || c == '\u{2028}' || c == '\u{2029}') && name.trim() == name => {
                                    runner = Some(name);
                                    continue;
                                }
                                _ => return used(err, "wb init", "--runner takes the name of a runner of the organisation's file, as one plain line"),
                            },
                            Err(_) => return used(err, "wb init", "--runner takes the name of a runner"),
                        }
                        }
                        found => named(found, parser),
                    },
                }
            }
            Err(refused) => refused,
        };
        let _ = write!(err, "wb init: '{}' is not known\n\n{}", refused, USAGE);
        return 2;
    }
    if survey && yes {
        return used(
            err,
            "wb init",
            "--survey asks nothing and writes only the draft, and is not taken with --yes",
        );
    }
    if runner.is_some() && !survey {
        return used(err, "wb init", "--runner is taken only with --survey");
    }

    if folder.is_none() {
        interrupt::install();
    }
    let found = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    let root = match found {
        Err(why) => return crate::refusal::limit(err, "wb init", format_args!("{}. Nothing written.", why)),
        Ok(None) => {
            return crate::refusal::limit(
                err,
                "wb init",
                format_args!("this folder is not in a git repository. Watchbill is set up in one."),
            )
        }
        Ok(Some(root)) => root,
    };
    if survey {
        return survey::survey(&root, runner.as_deref(), machine, out, err);
    }
    let code = init::init(
        &root,
        VERSION,
        Path::new(manifest::PACKAGE_FOLDER),
        yes,
        input,
        out,
        err,
        None,
    );
    // Where no runner is local, the survey cannot run: said as git says an identity that is not set (#289).
    if code == 0 {
        survey::warn("wb init", machine.organisation, err);
    }
    code
}
