//! `wb clean`: its command line. What it does is in `src/clean.rs` (#657).

use super::shared::used;
use crate::sessions;
use crate::{named, next, quiet_of, root_for, word, Quiet, Word};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;

/// `wb clean [--dry-run | -n] [<view>]` (#176, #657): brings in the work of the views kept on this machine for this
/// repository, removes those with nothing left in them and the start folders of the plans that are done, saying first
/// which. A view that is named is removed with what is left in it.
pub(crate) fn run_clean(parser: &mut Parser, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let name = "wb clean";
    let mut dry = false;
    let mut view: Option<String> = None;
    let mut quiet: Option<&'static str> = None;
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
            Word::Short('n') => {
                if dry {
                    return used(err, name, "'--dry-run' is given twice");
                }
                dry = true;
            }
            Word::Long(option) if option == "dry-run" => {
                if dry {
                    return used(err, name, "'--dry-run' is given twice");
                }
                dry = true;
            }
            Word::Value(value) if view.is_none() => view = Some(word(value.as_bytes())),
            found => {
                let refused = named(found, parser);
                return used(err, name, &format!("'{}' is not known", refused));
            }
        }
    }
    let root = match root_for(name, None, err) {
        Ok(root) => root,
        Err(code) => return code,
    };
    let Some(state) = sessions::state_folder() else {
        return 0;
    };
    crate::clean::run(name, &root, &state, dry, view.as_deref(), out, err)
}
