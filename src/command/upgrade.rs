//! `wb upgrade`.
//!
//! It is not the module `crate::upgrade`, which holds what the command works on.

use super::words::used;
use crate::init;
use crate::interrupt;
use crate::manifest;
use crate::upgrade;
use crate::{named, next, quiet_of, Quiet, Word, VERSION};
use lexopt::Parser;
use std::io::Write;
use std::path::Path;

/// `wb upgrade [--dry-run]`: pins the repository to the installed revision, saying each write first (#174).
pub(crate) fn run_upgrade(parser: &mut Parser, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut dry_run = false;
    let mut quiet: Option<&'static str> = None;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
                Quiet::Taken => continue,
                Quiet::Twice(why) => return used(err, "wb upgrade", &why),
                Quiet::Not => match found {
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
            upgrade::upgrade(&root, VERSION, Path::new(manifest::PACKAGE_FOLDER), dry_run, out, err)
        }
    }
}
