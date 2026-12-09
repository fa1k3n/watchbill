//! The help of `wb`, of the commands and of the roles.

use super::shared::STARTED;
use crate::init;
use crate::layout;
use crate::prompt;
use crate::purpose;
use crate::refusal;
use crate::{named, next, word, Word, USAGE};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb help`, and `wb help <command>`. `--help` and `-h` are this command too, and read the words after them.
/// A word after the command is refused with 2.
pub(crate) fn run_help(
    parser: &mut Parser,
    folder: Option<&Path>,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = match next(parser) {
        Ok(None) => {
            let _ = out.write_all(layout::help().as_bytes());
            return 0;
        }
        Ok(Some(Word::Value(value))) => word(value.as_bytes()),
        Ok(Some(other)) => named(other, parser),
        Err(refused) => refused,
    };
    match next(parser) {
        Ok(None) => {}
        Ok(Some(found)) => {
            let extra = named(found, parser);
            let _ = write!(
                err,
                "wb help: no word is taken after '{}': '{}'\n\n{}",
                name,
                extra,
                layout::help()
            );
            return 2;
        }
        Err(refused) => {
            let _ = write!(
                err,
                "wb help: no word is taken after '{}': '{}'\n\n{}",
                name,
                refused,
                layout::help()
            );
            return 2;
        }
    }
    // A command that is gone has no help: `wb help <it>` says what `wb <it>` says, and ends with 2 (#655).
    if let Some(said) = layout::gone(&name) {
        let _ = writeln!(err, "wb {}: {}", name, said);
        return 2;
    }
    if STARTED.contains(&name.as_str()) {
        return help_of_role(&name, folder, organisation, out, err);
    }
    match layout::help_of(&name, USAGE) {
        Some(text) => {
            let _ = out.write_all(text.as_bytes());
            0
        }
        None => {
            let _ = write!(err, "wb help: no command '{}'\n\n{}", name, layout::help());
            2
        }
    }
}

/// `wb help <word>`, in the repository of `folder`, with the organisation's file at `organisation` in place of the
/// path fixed in `wb`: this is so that a test can give its own, as `prompt` does (#370). `args` start with `help`.
pub fn help_on(args: &[OsString], folder: &Path, organisation: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let mut parser = Parser::from_args(args.iter().cloned());
    let code = match next(&mut parser) {
        Ok(Some(Word::Value(value))) if value.to_str() == Some("help") => {
            run_help(&mut parser, Some(folder), organisation, out, err)
        }
        _ => {
            let _ = write!(
                err,
                "wb: no command '{}'\n\n{}",
                word(args.first().map(|arg| arg.as_bytes()).unwrap_or_default()),
                layout::help()
            );
            2
        }
    };
    refusal::ended(code, err)
}

/// `wb help <role>` (#370): the detail of one role of the pinned revision. It reads only: the manifest, the role file,
/// the organisation's file and the model table, and asks nothing of the network. A role the pinned revision does not
/// have ends with 1 and names the roles it has; a folder that is not set up ends with 2.
fn help_of_role(
    role: &str,
    folder: Option<&Path>,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = "wb help";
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
                "{}: this folder is not in a git repository. A role is read from the revision a repository is pinned to.",
                name
            );
            return 2;
        }
        Ok(Some(root)) => root,
    };
    match prompt::role_names(Path::new(&root)) {
        Err(why) => {
            let _ = writeln!(err, "{}: {}. Watchbill is not set up here: run wb init.", name, why);
            2
        }
        Ok(have) if !have.iter().any(|one| one == role) => {
            let roles: Vec<&str> = STARTED
                .iter()
                .copied()
                .filter(|one| have.iter().any(|held| held == one))
                .collect();
            refusal::limit(
                err,
                name,
                format!(
                    "the revision this repository is pinned to has no role '{}'. Its roles are: {}",
                    role,
                    roles.join(", ")
                ),
            )
        }
        Ok(_) => {
            let _ = out.write_all(purpose::detail(Path::new(&root), role, organisation).as_bytes());
            0
        }
    }
}
