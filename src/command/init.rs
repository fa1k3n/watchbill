//! `wb init`: its command line, not the module `crate::init`.

use super::shared::used;
use super::start::Machine;
use crate::init;
use crate::interrupt;
use crate::manifest;
use crate::refusal;
use crate::{named, next, quiet_of, usage_of, Quiet, Word, VERSION};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::Path;

/// `wb init`, with the words after `init`, in the repository of `folder`: `run` gives the folder it runs in. `wb init`
/// reads nothing of the machine (#654): `_machine` is taken so that a test gives it as to `start_on`.
pub fn init_on(
    args: &[OsString],
    folder: &Path,
    _machine: &Machine,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    refusal::begin();
    let code = run_init(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        input,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// `wb init [--yes]`.
pub(crate) fn run_init(
    parser: &mut Parser,
    folder: Option<&Path>,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut yes = false;
    let mut quiet: Option<&'static str> = None;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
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
                    found => named(found, parser),
                },
            },
            Err(refused) => refused,
        };
        let _ = write!(err, "wb init: '{}' is not known\n\n{}", refused, usage_of("init"));
        return 2;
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
    init::init(
        &root,
        VERSION,
        Path::new(manifest::PACKAGE_FOLDER),
        yes,
        input,
        out,
        err,
        None,
    )
}
