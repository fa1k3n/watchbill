//! `wb upgrade`: its command line, not the module `crate::upgrade`.

use super::shared::used;
use crate::init;
use crate::interrupt;
use crate::manifest;
use crate::upgrade;
use crate::{named, next, quiet_of, Quiet, Word, VERSION};
use lexopt::Parser;
use std::io::Write;
use std::path::Path;

/// `wb upgrade [--dry-run] [-v]`: pins the repository to the installed revision, saying each write first (#174).
pub(crate) fn run_upgrade(parser: &mut Parser, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut dry_run = false;
    let mut quiet: Option<&'static str> = None;
    // `-v` or `--verbose`, as it was typed (#733): each leftover with its own command, and the whole revisions.
    let mut verbose: Option<&'static str> = None;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
                Quiet::Taken => continue,
                Quiet::Twice(why) => return used(err, "wb upgrade", &why),
                Quiet::Not => match found {
                    Word::Short('v') if verbose.is_none() => {
                        verbose = Some("-v");
                        continue;
                    }
                    Word::Long(option) if option == "verbose" && verbose.is_none() => {
                        verbose = Some("--verbose");
                        continue;
                    }
                    Word::Short('v') if verbose == Some("-v") => {
                        return used(err, "wb upgrade", "'-v' is given twice");
                    }
                    Word::Long(option) if option == "verbose" && verbose == Some("--verbose") => {
                        return used(err, "wb upgrade", "'--verbose' is given twice");
                    }
                    Word::Short('v') => return used(err, "wb upgrade", "'-v' and '--verbose' are both given"),
                    Word::Long(option) if option == "verbose" => {
                        return used(err, "wb upgrade", "'-v' and '--verbose' are both given");
                    }
                    Word::Short('n') => {
                        if dry_run {
                            return used(err, "wb upgrade", "'--dry-run' is given twice");
                        }
                        dry_run = true;
                        continue;
                    }
                    Word::Long(option) if option == "dry-run" => {
                        if dry_run {
                            return used(err, "wb upgrade", "'--dry-run' is given twice");
                        }
                        dry_run = true;
                        continue;
                    }
                    found => named(found, parser),
                },
            },
            Err(refused) => refused,
        };
        return used(err, "wb upgrade", &format!("'{}' is not known", refused));
    }
    match init::repository_root(None) {
        Err(why) => {
            let _ = writeln!(err, "wb upgrade: {}. Nothing written.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb upgrade: this folder is not in a git repository. Watchbill is set up in one, by wb init."
            );
            2
        }
        Ok(Some(root)) => {
            interrupt::install();
            upgrade::upgrade(
                &root,
                VERSION,
                Path::new(manifest::PACKAGE_FOLDER),
                dry_run,
                verbose.is_some(),
                out,
                err,
            )
        }
    }
}
