//! `wb check`.
//!
//! It is not the module `crate::check`, which holds what the command works on.

use super::words::used;
use crate::check;
use crate::init;
use crate::manifest;
use crate::refusal;
use crate::survey;
use crate::{named, next, quiet_of, Quiet, Word, USAGE, VERSION};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

/// `wb check`, with the words after `check`, in the repository of `folder`, with the organisation's file at
/// `organisation`: `run` gives the folder it runs in and the path fixed in `wb`, so that a test can give its own (#289).
pub fn check_on(
    args: &[OsString],
    folder: &Path,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    refusal::begin();
    let code = run_check(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        organisation,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// `wb check`: the repository against its pinned revision and the installed `wb`. It writes nothing.
pub(crate) fn run_check(
    parser: &mut Parser,
    folder: Option<&Path>,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut quiet: Option<&'static str> = None;
    // `-v` or `--verbose`, as it was typed: where all holds, the one line that says so (#355).
    let mut verbose: Option<&'static str> = None;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => {
                let form = match &found {
                    Word::Short('v') => Some("-v"),
                    Word::Long(option) if option == "verbose" => Some("--verbose"),
                    _ => None,
                };
                if let Some(form) = form {
                    match verbose {
                        Some(first) if first == form => {
                            return used(err, "wb check", &format!("'{}' is given twice", form))
                        }
                        Some(_) => return used(err, "wb check", "'-v' and '--verbose' are both given"),
                        None => verbose = Some(form),
                    }
                    continue;
                }
                match quiet_of(&found, &mut quiet) {
                    Quiet::Taken => continue,
                    Quiet::Twice(why) => return used(err, "wb check", &why),
                    Quiet::Not => named(found, parser),
                }
            }
            Err(refused) => refused,
        };
        let _ = write!(err, "wb check: '{}' is not known\n\n{}", refused, USAGE);
        return 2;
    }
    let found = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    match found {
        Err(why) => {
            let _ = writeln!(err, "wb check: {}.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb check: this folder is not in a git repository. Watchbill is set up in one."
            );
            2
        }
        Ok(Some(root)) => {
            let code = check::check(
                &root,
                VERSION,
                Path::new(manifest::PACKAGE_FOLDER),
                verbose.is_some(),
                out,
                err,
            );
            // Where it holds, the warning of `wb init` is said again while there is no draft of the code style (#289).
            if code == 0 && survey::style_is_there(&root).is_none() {
                survey::warn("wb check", organisation, err);
            }
            code
        }
    }
}
