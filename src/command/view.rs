//! `wb view`: its command line, not the module `crate::view`.

use super::clean::run_view_kept;
use super::shared::{used, STARTED};
use crate::init;
use crate::issue;
use crate::refusal;
use crate::starter;
use crate::view;
use crate::{named, next, quiet_of, word, Quiet, Word};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb view`, with the words after `view`, in the repository of `folder`, with the organisation's file at
/// `organisation`: `run` gives the folder it runs in and the path fixed in `wb`; this is so that a test can give
/// its own, as `prompt` does.
pub fn view_command(
    args: &[OsString],
    folder: &Path,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    refusal::begin();
    let code = run_view(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        organisation,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// `wb view <plan> <role> [--in | --out]` and `wb view <plan> <path>` (#173): what a session of a role will see,
/// and for one path whether it is in the view of each role, and why. It only reads: it makes no view, runs no
/// pattern, writes nothing and asks nothing of the network.
pub(crate) fn run_view(
    parser: &mut Parser,
    folder: Option<&Path>,
    _organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = "wb view";
    let mut words: Vec<String> = Vec::new();
    let (mut inside, mut outside, mut kept, mut verbose) = (false, false, false, false);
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
            Word::Long(option) if option == "verbose" => {
                if verbose {
                    return used(err, name, "'--verbose' is given twice");
                }
                verbose = true;
            }
            Word::Short('v') => {
                if verbose {
                    return used(err, name, "'--verbose' is given twice");
                }
                verbose = true;
            }
            Word::Long(option) if option == "kept" => {
                if kept {
                    return used(err, name, "'--kept' is given twice");
                }
                kept = true;
            }
            Word::Long(option) if option == "in" || option == "out" => {
                let flag = if option == "in" { &mut inside } else { &mut outside };
                if *flag {
                    return used(err, name, &format!("'--{}' is given twice", option));
                }
                *flag = true;
            }
            // The third word is the folder of `--in` or `--out`, and is checked below.
            Word::Value(value) if words.len() < 3 => words.push(word(value.as_bytes())),
            found => {
                let refused = named(found, parser);
                return used(err, name, &format!("'{}' is not known", refused));
            }
        }
    }
    if kept {
        if inside || outside || words.len() > 1 {
            return used(err, name, "'--kept' takes no other word but a plan and '-v'");
        }
        // One plan after it (#368): its views alone.
        if let Some(plan) = words.first() {
            if !issue::is_name(plan) {
                return used(
                    err,
                    name,
                    &format!(
                        "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                        plan.escape_debug()
                    ),
                );
            }
        }
        return run_view_kept(folder, words.first().map(String::as_str), verbose, out, err);
    }
    if verbose {
        return used(err, name, "'--verbose' goes with '--kept'");
    }
    if inside && outside {
        return used(err, name, "'--in' and '--out' are not used together");
    }
    let (issue, second, folder_given) = match words.as_slice() {
        [issue, second] => (issue, second, None),
        [issue, second, folder] if inside || outside => (issue, second, Some(folder.as_str())),
        [_, _, third] => {
            return used(
                err,
                name,
                &format!(
                    "'{}' is not known: a folder goes with '--in' or '--out'",
                    third.escape_debug()
                ),
            )
        }
        _ => return used(err, name, "a plan and a role or a path are needed"),
    };
    if !issue::is_name(issue) {
        return used(
            err,
            name,
            &format!(
                "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                issue.escape_debug()
            ),
        );
    }
    let role = STARTED.contains(&second.as_str()).then_some(second.as_str());
    if role.is_none() {
        if inside || outside {
            return used(err, name, "'--in' and '--out' go with a role, not with a path");
        }
        let found = starter::parts(second);
        if second.starts_with('/') || found.contains(&"..") || found.is_empty() {
            return used(
                err,
                name,
                &format!("'{}' is not a path from the root of the repository: it does not start with '/', holds no '..', and is not the root", second.escape_debug()),
            );
        }
    }
    let at = match folder_given {
        None => String::new(),
        Some(given) => {
            let found = starter::parts(given);
            if given.starts_with('/') || found.contains(&"..") {
                return used(
                    err,
                    name,
                    &format!("'{}' is not a folder from the root of the repository: it does not start with '/' and holds no '..'", given.escape_debug()),
                );
            }
            found.join("/")
        }
    };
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
    // `wb view` only reads (#254): a file that differs from `HEAD` is said, and `HEAD`'s file is the one read.
    let _read_only = match starter::read_only(&root) {
        // Not set up is 2, and no refusal; a file of `HEAD` over its bound is a limit (#261).
        Err(not_read) if not_read.status == 2 => {
            let _ = writeln!(err, "{}: {}.", name, not_read.why);
            return not_read.status;
        }
        Err(not_read) => return refusal::limit(err, name, format_args!("{}.", not_read.why)),
        Ok((guard, differs)) => {
            if differs {
                let _ = writeln!(err, "{}", starter::drift_line(name));
            }
            guard
        }
    };
    let refused = |err: &mut dyn Write, why: &str| refusal::limit(err, name, why);
    if role == Some("planner") {
        return refused(err, "the planner runs in a view of every file of HEAD, writable, with .watchbill/ read-only but for .watchbill/plans/: it reads the whole code by its role, and has no list of paths");
    }
    let settings = match starter::settings(&root) {
        Ok(settings) => settings,
        Err(why) => return refused(err, &why),
    };
    let who = match role {
        Some(role) => format!("a session of the {}", role),
        None => "a session of any role".to_string(),
    };
    let not_started = "No prompt is handed out.";
    let file = match issue::for_prompt(Path::new(&root), issue) {
        Ok(Some(file)) => file,
        Ok(None) => {
            let why = format!(
                "the plan {} has no file {}/{}.yml, so {} would run in a view of every file of HEAD, with .watchbill/ read-only and no history",
                issue,
                issue::FOLDER,
                issue,
                who
            );
            return refused(err, &why);
        }
        Err(why) => {
            return refused(
                err,
                &why.replace(not_started, "wb start refuses it, so no session of it runs."),
            )
        }
    };
    // A planner round after the acceptance is not read here: `wb view` runs no pattern (WB-VIEW-31); `wb start` and
    // `wb prompt` hold it (#290).
    if let Err(why) = issue::committed(Path::new(&root), issue) {
        return refused(
            err,
            &why.replace(not_started, "wb start refuses it, so no session of it runs."),
        );
    }
    let Some(role) = role else {
        // `wb view <plan> <path>`: for each role with a view, in or out, and why.
        let build_files = match issue::build_files_of(&settings) {
            Ok(found) => found.unwrap_or_default(),
            Err(why) => return refused(err, &why),
        };
        let facts = match view::facts(&root, second) {
            Ok(facts) => facts,
            Err(why) => return refused(err, &why),
        };
        let mut any = false;
        let mut text = String::new();
        for role in issue::ROLES {
            match view::judge(&root, &file, role, &facts, &build_files) {
                Ok(view::Verdict::In { list, line, entry }) => {
                    any = true;
                    text.push_str(&format!(
                        "{}: in: {}, line {} of {}: {}\n",
                        role, list, line, file.path, entry
                    ));
                }
                Ok(view::Verdict::Out(why)) => text.push_str(&format!("{}: out: {}\n", role, why)),
                Err(why) => return refused(err, &why),
            }
        }
        let _ = out.write_all(text.as_bytes());
        if !any {
            refusal::answer();
        }
        // not a refusal: in no view is the answer, marked above.
        return if any { 0 } else { 1 };
    };
    let paths = view::paths(&file.issue, role);
    if !inside && !outside {
        // Only the paths: why a file is in or out is `wb view <plan> <path>`, the level and `view:` are in the stamp.
        let _ = out.write_all(view::list(&paths).as_bytes());
        return 0;
    }
    match view::by_folder(&root, &paths, &at, inside) {
        Ok(view::Folder::Listed(text)) => {
            let _ = out.write_all(text.as_bytes());
            0
        }
        Ok(view::Folder::Missing) => refused(
            err,
            &format!(
                "'{}' is not in HEAD, so it is not a folder to look into.",
                issue::shown(&at)
            ),
        ),
        Ok(view::Folder::File) => used(
            err,
            name,
            &format!(
                "'{}' is a file, not a folder. Use `wb view {} {}` to see whether it is in a view.",
                issue::shown(&at),
                issue,
                issue::shown(&at)
            ),
        ),
        Err(why) => refused(err, &why),
    }
}
