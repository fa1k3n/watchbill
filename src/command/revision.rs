//! `wb revision`: its command line.

use super::shared::used;
use crate::manifest;
use crate::refusal;
use crate::{named, next, quiet_of, usage_of, Quiet, VERSION};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

/// `wb revision`: the version of the package, the hash of the revision and the manifest. It writes
/// nothing. The folder that holds `revision/` is an argument so that a test can give its own; `run`
/// gives the one fixed when `wb` was built.
pub fn revision(args: &[OsString], base: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = run_revision(&mut Parser::from_args(args.iter().cloned()), base, out, err);
    refusal::ended(code, err)
}

pub(crate) fn run_revision(parser: &mut Parser, base: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut quiet: Option<&'static str> = None;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
                Quiet::Taken => continue,
                Quiet::Twice(why) => return used(err, "wb revision", &why),
                Quiet::Not => named(found, parser),
            },
            Err(refused) => refused,
        };
        let _ = write!(
            err,
            "wb revision: '{}' is not known\n\n{}",
            refused,
            usage_of("revision")
        );
        return 2;
    }
    match manifest::manifest(base) {
        Err(why) => crate::refusal::limit(err, "wb revision", format_args!("{}", why)),
        Ok(text) => {
            let _ = write!(
                out,
                "watchbill {}\nrevision {}\n\n{}",
                VERSION,
                manifest::hash_of(&text),
                text
            );
            0
        }
    }
}
