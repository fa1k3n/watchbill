//! `wb compare`.
//!
//! It is not the module `crate::compare`, which holds what the command works on.

use super::words::used;
use crate::compare;
use crate::{named, next, quiet_of, word, Quiet, Word, VERSION};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb compare [--from <path>] <revision> <revision>` (#179): what changed between two revisions. It writes
/// nothing. `package` is the folder that holds the installed `revision/`.
pub(crate) fn run_compare(parser: &mut Parser, package: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut from: Option<std::path::PathBuf> = None;
    let mut names: Vec<String> = Vec::new();
    let mut quiet: Option<&'static str> = None;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return used(err, "wb compare", &format!("'{}' is not known", refused)),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, "wb compare", &why),
            Quiet::Not => {}
        }
        match found {
            Word::Value(value) if names.len() < 2 => names.push(word(value.as_bytes())),
            Word::Long(option) if option == "from" && from.is_none() => match parser.value() {
                Ok(value) if !value.is_empty() => from = Some(std::path::PathBuf::from(value)),
                _ => return used(err, "wb compare", "'--from' needs the path of a repository"),
            },
            Word::Long(option) if option == "from" => return used(err, "wb compare", "'--from' is given twice"),
            found => {
                let refused = named(found, parser);
                return used(err, "wb compare", &format!("'{}' is not known", refused));
            }
        }
    }
    if names.len() != 2 {
        return used(err, "wb compare", "two revisions are needed, each a version or a hash");
    }
    compare::compare(package, VERSION, from.as_deref(), &names[0], &names[1], out, err)
}
