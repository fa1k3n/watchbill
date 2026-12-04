//! `wb check`: its command line, not the module `crate::check`.

use super::shared::used;
use crate::architecture;
use crate::bounded;
use crate::check;
use crate::init;
use crate::manifest;
use crate::refusal;
use crate::survey;
use crate::{named, next, quiet_of, usage_of, Quiet, Word, VERSION};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

/// `wb check`, with the words after `check`, in the repository of `folder`, with the organisation's file at
/// `organisation`: `run` gives the folder it runs in and the path fixed in `wb`, so that a test can give its own (#289).
pub fn check_on(
    args: &[OsString],
    folder: &Path,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    refusal::begin();
    let code = run_check(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        organisation,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// `wb check`: the repository against its pinned revision and the installed `wb`. It writes nothing.
pub(crate) fn run_check(
    parser: &mut Parser,
    folder: Option<&Path>,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut quiet: Option<&'static str> = None;
    // `-v` or `--verbose`, as it was typed: where all holds, the one line that says so (#355).
    let mut verbose: Option<&'static str> = None;
    let mut first = true;
    loop {
        let refused = match next(parser) {
            Ok(None) => break,
            Ok(Some(Word::Long(option))) if option == "architecture" => {
                if !first {
                    return used(err, "wb check", "'--architecture' stands alone, with no other flag");
                }
                return architecture(parser, folder, out, err);
            }
            Ok(Some(found)) => {
                first = false;
                let form = match &found {
                    Word::Short('v') => Some("-v"),
                    Word::Long(option) if option == "verbose" => Some("--verbose"),
                    _ => None,
                };
                if let Some(form) = form {
                    match verbose {
                        Some(first) if first == form => {
                            return used(err, "wb check", &format!("'{}' is given twice", form))
                        }
                        Some(_) => return used(err, "wb check", "'-v' and '--verbose' are both given"),
                        None => verbose = Some(form),
                    }
                    continue;
                }
                match quiet_of(&found, &mut quiet) {
                    Quiet::Taken => continue,
                    Quiet::Twice(why) => return used(err, "wb check", &why),
                    Quiet::Not => named(found, parser),
                }
            }
            Err(refused) => refused,
        };
        let _ = write!(err, "wb check: '{}' is not known\n\n{}", refused, usage_of("check"));
        return 2;
    }
    let found = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    match found {
        Err(why) => {
            let _ = writeln!(err, "wb check: {}.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb check: this folder is not in a git repository. Watchbill is set up in one."
            );
            2
        }
        Ok(Some(root)) => {
            let code = check::check(
                &root,
                VERSION,
                Path::new(manifest::PACKAGE_FOLDER),
                verbose.is_some(),
                out,
                err,
            );
            // Where it holds, the warning of `wb init` is said again while there is no draft of the code style (#289).
            if code == 0 && survey::style_is_there(&root).is_none() {
                survey::warn("wb check", organisation, err);
            }
            code
        }
    }
}

/// `wb check --architecture <base> <head>` (#579), the words after the flag: the difference between the models of
/// `watchbill` in two exports of LikeC4, and whether the head's model is approved. It takes exactly two files and
/// nothing else; it writes nothing. Ends with 0 where nothing differs or the difference is approved, 1 where it is
/// not approved, and 2 where it was used wrongly, an export cannot be read, or the folder is in no git repository.
fn architecture(parser: &mut Parser, folder: Option<&Path>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let words: Vec<OsString> = match parser.raw_args() {
        Ok(words) => words.collect(),
        Err(_) => return used(err, "wb check", "'--architecture' takes no value after '='"),
    };
    if words.len() != 2 {
        return used(
            err,
            "wb check",
            "'--architecture' takes two files, the exports of the base and of the head",
        );
    }
    if let Some(flag) = words.iter().find(|word| word.as_encoded_bytes().starts_with(b"-")) {
        return used(
            err,
            "wb check",
            &format!(
                "'{}' is not known: '--architecture' takes two files and no other flag",
                flag.to_string_lossy()
            ),
        );
    }
    let found = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    let root = match found {
        Err(why) => {
            let _ = writeln!(err, "wb check: {}.", why);
            return 2;
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb check: this folder is not in a git repository. The approval of the model is read from one."
            );
            return 2;
        }
        Ok(Some(root)) => root,
    };
    let mut models = Vec::new();
    for word in &words {
        let path = Path::new(word);
        let read = bounded::read_text(path, architecture::CAP)
            .map_err(|fault| fault.to_string())
            .and_then(|text| architecture::model_of(&text, architecture::PROJECT));
        match read {
            Ok(model) => models.push(model),
            Err(why) => {
                let _ = writeln!(
                    err,
                    "wb check: {} cannot be read as an export of LikeC4 (likec4 export json --skip-layout): {}.",
                    path.display(),
                    why
                );
                return 2;
            }
        }
    }
    let (base, head) = (&models[0], &models[1]);
    let found = architecture::difference(base, head);
    if found.is_empty() {
        let _ = writeln!(
            out,
            "no difference: the model of {} is the same in both exports, so there is nothing to approve",
            architecture::PROJECT
        );
        return 0;
    }
    for (heading, lines) in [
        ("The model differs:", &found.changes),
        ("Its contracts differ:", &found.contracts),
    ] {
        if !lines.is_empty() {
            let _ = writeln!(out, "{}", heading);
            for line in lines {
                let _ = writeln!(out, "  {}", line);
            }
        }
    }
    let hash = head.hash();
    let _ = writeln!(out, "The hash of the head's model: {}", hash);
    match architecture::approval(&root, &hash) {
        Ok(said) => {
            let _ = writeln!(out, "{}", said);
            0
        }
        Err(why) => {
            // A difference not approved is the answer of a check that does not hold, not a refusal (#180).
            crate::refusal::answer();
            let _ = writeln!(out, "not approved: {}.", why);
            let _ = writeln!(
                out,
                "A person with the role {} in {} of the default branch approves it: {} holding {} and a line feed, committed and signed on this branch.",
                architecture::ROLE,
                crate::signers::PATH,
                architecture::APPROVED,
                hash
            );
            1
        }
    }
}
