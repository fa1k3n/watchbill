//! `wb rm`: its command line.

use super::add::set_up_root;
use super::shared::used;
use crate::job;
use crate::refusal;
use crate::{named, next, quiet_of, word, Quiet, Word};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb rm`, with the words after `rm`, in the repository of `folder`, as `add` is for a test.
pub fn rm(args: &[OsString], folder: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = run_rm(&mut Parser::from_args(args.iter().cloned()), Some(folder), out, err);
    refusal::ended(code, err)
}

/// `wb rm <job>` (#364): a job taken out by a marker.
pub(crate) fn run_rm(parser: &mut Parser, folder: Option<&Path>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let name = "wb rm";
    let mut quiet: Option<&'static str> = None;
    let mut given: Vec<String> = Vec::new();
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return used(err, name, &format!("'{}' is not known", refused)),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, name, &why),
            Quiet::Not => {}
        }
        match found {
            Word::Value(value) => given.push(word(value.as_bytes())),
            found => {
                return used(
                    err,
                    name,
                    &format!("'{}' is not known", named(found, parser).escape_debug()),
                )
            }
        }
    }
    let job = match given.as_slice() {
        [one] => one.clone(),
        [] => return used(err, name, "the job is needed: its hash, a prefix of it, or its name"),
        _ => return used(err, name, "one job is taken out at a time"),
    };
    let root = match set_up_root(name, folder, err) {
        Ok(root) => root,
        Err(code) => return code,
    };
    job::rm(&root, &job, out, err)
}
