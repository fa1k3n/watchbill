//! `wb check`: its command line, not the module `crate::check`.

use super::shared::used;
use crate::check;
use crate::init;
use crate::manifest;
use crate::refusal;
use crate::{named, next, quiet_of, usage_of, Quiet, Word, VERSION};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

/// `wb check`, with the words after `check`, in the repository of `folder`: `run` gives the folder it runs in. `wb check`
/// reads no organisation's file (#654). `_organisation` is unread: it stays only because an existing test,
/// `test_WB_CHECK_1_a_repository_fresh_from_init_passes`, gives one, and that test is changed only with leave.
pub fn check_on(
    args: &[OsString],
    folder: &Path,
    _organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    refusal::begin();
    let code = run_check(&mut Parser::from_args(args.iter().cloned()), Some(folder), out, err);
    refusal::ended(code, err)
}

/// `wb check`: the repository against its pinned revision and the installed `wb`. It writes nothing.
pub(crate) fn run_check(parser: &mut Parser, folder: Option<&Path>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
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
        let _ = write!(err, "wb check: '{}' is not known\n\n{}", refused, usage_of("check"));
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
        Ok(Some(root)) => check::check(
            &root,
            VERSION,
            Path::new(manifest::PACKAGE_FOLDER),
            verbose.is_some(),
            out,
            err,
        ),
    }
}
