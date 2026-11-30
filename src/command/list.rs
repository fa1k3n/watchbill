//! `wb list`: its command line.

use super::shared::{used, STARTED};
use super::start::Machine;
use crate::confidentiality;
use crate::init;
use crate::issue;
use crate::prompt;
use crate::purpose;
use crate::{named, next, quiet_of, Quiet, Word};
use lexopt::Parser;
use std::io::Write;
use std::path::Path;

/// `wb start --list [-v | --verbose]` (#291): the roles of the pinned revision that `wb start` starts a session of,
/// in the order of `STARTED`, one to a line and nothing else. With `-v` each line holds two words more: whether the
/// role runs in a view of its lists (`view`) or of the whole tree (`tree`, #202), and whether the organisation's file
/// clears a runner for it (`cleared`, else `not-cleared`): for the planner one runner with both `start` and `planner`
/// up to the level of the repository, as `wb start planner` needs, for the others a runner with `start`. It reads the manifest and the organisation's file, writes
/// nothing and asks nothing of the network. `given` is what the first word was: (`--list`, `--verbose`).
pub(crate) fn run_list(
    given: (bool, bool),
    mut quiet: Option<&'static str>,
    parser: &mut Parser,
    folder: Option<&Path>,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = "wb start";
    let (mut list, mut verbose) = given;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(given) => {
                return used(
                    err,
                    name,
                    &format!("'{}' is not taken with --list", given.escape_debug()),
                )
            }
        };
        // `-q` is taken with `--list` and changes nothing: the roles are what a script reads.
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, name, &why),
            Quiet::Not => {}
        }
        match found {
            Word::Long(option) if option == "list" || option == "verbose" => {
                let flag = if option == "list" { &mut list } else { &mut verbose };
                if *flag {
                    return used(err, name, &format!("'--{}' is given twice", option));
                }
                *flag = true;
            }
            Word::Short('v') => {
                if verbose {
                    return used(err, name, "'-v' is given twice");
                }
                verbose = true;
            }
            found => {
                let given = named(found, parser);
                return used(
                    err,
                    name,
                    &format!("'{}' is not taken with --list", given.escape_debug()),
                );
            }
        }
    }
    if !list {
        return used(err, name, "'-v' and '--verbose' are taken only with --list");
    }
    let found_root = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    let root = match found_root {
        Err(why) => {
            let _ = writeln!(err, "{}: {}.", name, why);
            return 2;
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "{}: this folder is not in a git repository. Watchbill is set up in one.",
                name
            );
            return 2;
        }
        Ok(Some(root)) => root,
    };
    let have = match prompt::role_names(Path::new(&root)) {
        Ok(have) => have,
        Err(why) => {
            let _ = writeln!(err, "{}: {}. Watchbill is not set up here: run wb init.", name, why);
            return 2;
        }
    };
    let roles: Vec<&str> = STARTED
        .iter()
        .copied()
        .filter(|role| have.iter().any(|one| one == role))
        .collect();
    // The organisation's file is read for `-v` alone. One that is not there, or does not hold, clears no runner.
    let organisation = if verbose {
        confidentiality::read(machine.organisation).ok()
    } else {
        None
    };
    let level = organisation
        .as_ref()
        .and_then(|found| confidentiality::repository_level(Path::new(&root), found).ok());
    let width = roles.iter().map(|role| role.len()).max().unwrap_or(0);
    let purposes = if verbose {
        prompt::role_purposes(Path::new(&root))
    } else {
        Vec::new()
    };
    let mut lines = String::new();
    for role in roles {
        if !verbose {
            lines.push_str(&format!("{}\n", role));
            continue;
        }
        let view = if issue::ROLES.contains(&role) { "view" } else { "tree" };
        // A session of the planner needs one runner that has `start` and is cleared for it up to the level.
        let cleared = organisation.as_ref().is_some_and(|found| {
            found
                .runners
                .iter()
                .any(|runner| purpose::clears(role, runner, found, level.as_deref()))
        });
        // The purpose of the role file follows what the line said before (#370).
        let purpose = purposes
            .iter()
            .find(|(name, _)| name == role)
            .and_then(|(_, purpose)| purpose.as_deref())
            .unwrap_or("(no purpose)");
        lines.push_str(&format!(
            "{:width$} {} {} {}\n",
            role,
            view,
            if cleared { "cleared" } else { "not-cleared" },
            purpose,
            width = width
        ));
    }
    let _ = out.write_all(lines.as_bytes());
    0
}
