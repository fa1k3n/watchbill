//! `wb view --kept` and `wb clean`: their command lines.

use super::shared::used;
use crate::issue;
use crate::kept;
use crate::refusal;
use crate::sessions;
use crate::view;
use crate::{named, next, quiet_of, root_for, word, Quiet, Word};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb view --kept` (#176): the views kept on this machine for this repository, each with why it was kept and what
/// is left in it. Only the state folder and the objects of a view are read. With a plan (#368), the views of that plan.
pub(crate) fn run_view_kept(
    folder: Option<&Path>,
    plan: Option<&str>,
    verbose: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let root = match root_for("wb view", folder, err) {
        Ok(root) => root,
        Err(code) => return code,
    };
    let Some(state) = sessions::state_folder() else {
        return 0;
    };
    for entry in kept::entries_of(&root, &state, plan).iter().filter(|entry| !entry.runs) {
        let _ = writeln!(out, "{}", entry.line());
        if verbose {
            for line in entry.details() {
                let _ = writeln!(out, "{}", line);
            }
        }
    }
    0
}

/// `wb clean [--dry-run | -n] [<view>]` (#176): removes the views kept on this machine for this repository that have
/// nothing left in them, saying first which. A view that is named is removed with what is left in it.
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
    let entries = kept::entries(&root, &state);
    let say = if dry { "Would remove" } else { "Removing" };
    // What is to be removed, and the lines that say so first.
    let mut chosen: Vec<&kept::Entry> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    match &view {
        Some(given) => {
            let found = entries.iter().find(|entry| {
                entry.folder.as_os_str() == given.as_str()
                    || entry.folder.file_name().is_some_and(|last| last == given.as_str())
            });
            let Some(entry) = found else {
                return refusal::limit(
                    err,
                    name,
                    format_args!(
                        "'{}' is not a view kept on this machine for this repository; `wb view --kept` lists them.",
                        issue::shown(given)
                    ),
                );
            };
            if let Some(why) = kept::not_removable_named(entry) {
                return refusal::limit(
                    err,
                    name,
                    format_args!(
                        "{} is not removed: {}.",
                        issue::shown(&entry.folder.display().to_string()),
                        issue::shown(&why)
                    ),
                );
            }
            let left = entry.left();
            let folder = issue::shown(&entry.folder.display().to_string());
            lines.push(if left.is_empty() {
                format!("{} {}", say, folder)
            } else {
                format!("{} {}: {}", say, folder, left)
            });
            lines.extend(entry.lost());
            chosen.push(entry);
        }
        None => {
            for entry in entries.iter().filter(|entry| !entry.runs) {
                let folder = issue::shown(&entry.folder.display().to_string());
                if kept::removable(entry) {
                    lines.push(if entry.merged {
                        format!(
                            "{} {}: its plan is done, and what it holds is in the default branch",
                            say, folder
                        )
                    } else {
                        format!("{} {}", say, folder)
                    });
                    chosen.push(entry);
                } else if !refusal::quiet() {
                    // A view that is kept is said as it was, unless `-q` was given (#285): it only informs.
                    lines.push(format!("Keeping {}: {}", folder, entry.left()));
                }
            }
        }
    }
    for line in &lines {
        let _ = writeln!(out, "{}", line);
    }
    let _ = out.flush();
    if dry {
        return 0;
    }
    let mut code = 0;
    for entry in chosen {
        if let Err(error) = view::remove(&entry.folder) {
            code = refusal::limit(
                err,
                name,
                format_args!(
                    "{} could not be removed: {}.",
                    issue::shown(&entry.folder.display().to_string()),
                    error
                ),
            );
        }
    }
    code
}
