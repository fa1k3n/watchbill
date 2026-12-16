//! `wb doctor`: its command line, not the module `crate::doctor`.

use super::color::{color_is_wanted, color_value};
use super::shared::used;
use crate::doctor::{self};
use crate::refusal;
use crate::{named, next, quiet_of, root_for, Quiet, Word};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

/// `wb doctor`, with the words after `doctor`, in the repository of `folder`, on the machine `host` says: `run` gives the
/// folder it runs in and what is fixed in `wb`; this is so that a test can give its own, as `view_command` does.
pub fn doctor(args: &[OsString], folder: &Path, host: &doctor::Host, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = run_doctor(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        host,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// Notes `-v` or `--verbose` as it was typed (#398); a second one, in either form, is used wrongly.
fn verbose_once(verbose: &mut Option<&'static str>, form: &'static str) -> Result<(), String> {
    match *verbose {
        Some(first) if first == form => Err(format!("'{}' is given twice", form)),
        Some(_) => Err("'-v' and '--verbose' are both given".to_string()),
        None => {
            *verbose = Some(form);
            Ok(())
        }
    }
}

/// `wb doctor`: what this machine needs, one line to a check. It reads only (#178).
pub(crate) fn run_doctor(
    parser: &mut Parser,
    folder: Option<&Path>,
    host: &doctor::Host,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut quiet: Option<&'static str> = None;
    // `--color[=<when>]` as `wb status` takes it (#354), given once.
    let mut color: Option<String> = None;
    // `-v` or `--verbose`, as it was typed: the ok lines too (#398).
    let mut verbose: Option<&'static str> = None;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
                Quiet::Taken => continue,
                Quiet::Twice(why) => return used(err, "wb doctor", &why),
                Quiet::Not => match found {
                    Word::Short('v') => {
                        if let Err(why) = verbose_once(&mut verbose, "-v") {
                            return used(err, "wb doctor", &why);
                        }
                        continue;
                    }
                    Word::Long(option) if option == "verbose" => {
                        if let Err(why) = verbose_once(&mut verbose, "--verbose") {
                            return used(err, "wb doctor", &why);
                        }
                        continue;
                    }
                    Word::Long(option) if option == "color" && color.is_some() => {
                        return used(err, "wb doctor", "'--color' is given once")
                    }
                    Word::Long(option) if option == "color" => match color_value(parser) {
                        Ok(when) => {
                            refusal::set_color(&when);
                            color = Some(when);
                            continue;
                        }
                        Err(why) => return used(err, "wb doctor", &why),
                    },
                    found => named(found, parser),
                },
            },
            Err(refused) => refused,
        };
        return used(err, "wb doctor", &format!("'{}' is not known", refused));
    }
    match root_for("wb doctor", folder, err) {
        Err(code) => code,
        Ok(root) => doctor::doctor(
            &root,
            host,
            verbose.is_some(),
            (
                color_is_wanted(color.as_deref(), false),
                color_is_wanted(color.as_deref(), true),
            ),
            out,
            err,
        ),
    }
}
