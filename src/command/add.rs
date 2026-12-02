//! `wb add`: its command line.

use super::shared::used;
use crate::init;
use crate::job;
use crate::refusal;
use crate::{named, next, quiet_of, root_for, word, Quiet, Word};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb add`, with the words after `add`, in the repository of `folder`, with the organisation's file at `organisation`
/// and `input` as standard input. `run` gives the folder it runs in and the path fixed in `wb`; this is so that a test
/// can give its own, as `plan` does. A relative `-F` is read from `folder`.
pub fn add(
    args: &[OsString],
    folder: &Path,
    organisation: &Path,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    refusal::begin();
    let code = run_add(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        organisation,
        input,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// The root of the repository of `folder` (or of the folder `wb` runs in) where Watchbill is set up there, or the 2 it
/// ends with, said as `name`.
pub(crate) fn set_up_root(name: &str, folder: Option<&Path>, err: &mut dyn Write) -> Result<String, i32> {
    let root = root_for(name, folder, err)?;
    if !Path::new(&root)
        .join(init::CONFIG_FOLDER)
        .join(init::CONFIG_FILE)
        .is_file()
    {
        let _ = writeln!(
            err,
            "{}: {}/{} is not there. Watchbill is not set up in this repository: wb init sets it up.",
            name,
            init::CONFIG_FOLDER,
            init::CONFIG_FILE
        );
        return Err(2);
    }
    Ok(root)
}

/// `wb add` (#364): a job taken in, by `-F`, `-m` or `--from`, or edited with `-e <job>`.
pub(crate) fn run_add(
    parser: &mut Parser,
    folder: Option<&Path>,
    organisation: &Path,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = "wb add";
    let ways = "the text is given by exactly one of -F <file>, -m <text> and --from <adapter> <number>";
    let mut quiet: Option<&'static str> = None;
    let mut given: Vec<String> = Vec::new();
    let mut edit = false;
    let mut files: Vec<String> = Vec::new();
    let mut messages: Vec<String> = Vec::new();
    let mut froms: Vec<(String, String)> = Vec::new();
    let mut job_name: Option<String> = None;
    let mut source: Option<String> = None;
    let mut level: Option<String> = None;
    let mut hash_only = false;
    let mut dry_run = false;
    let wanted = |parser: &mut Parser, flag: &str| -> Result<String, String> {
        parser
            .value()
            .map(|value| word(value.as_bytes()))
            .map_err(|_| format!("{} needs a value", flag))
    };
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
        let taken: Result<(), String> = match found {
            Word::Short('e') if !edit => {
                edit = true;
                Ok(())
            }
            Word::Long(option) if option == "edit" && !edit => {
                edit = true;
                Ok(())
            }
            Word::Short('F') => wanted(parser, "-F").map(|value| files.push(value)),
            Word::Long(option) if option == "file" => wanted(parser, "--file").map(|value| files.push(value)),
            Word::Short('m') => wanted(parser, "-m").map(|value| messages.push(value)),
            Word::Long(option) if option == "message" => wanted(parser, "--message").map(|value| messages.push(value)),
            Word::Long(option) if option == "from" => match (wanted(parser, "--from"), wanted(parser, "--from")) {
                (Ok(adapter), Ok(number)) => {
                    froms.push((adapter, number));
                    Ok(())
                }
                _ => Err("--from needs an adapter and a number: --from <adapter> <number>".to_string()),
            },
            Word::Long(option) if option == "name" && job_name.is_none() => {
                wanted(parser, "--name").map(|value| job_name = Some(value))
            }
            Word::Long(option) if option == "source" && source.is_none() => {
                wanted(parser, "--source").map(|value| source = Some(value))
            }
            Word::Long(option) if option == "level" && level.is_none() => {
                wanted(parser, "--level").map(|value| level = Some(value))
            }
            Word::Long(option) if option == "hash-only" && !hash_only => {
                hash_only = true;
                Ok(())
            }
            Word::Short('n') if !dry_run => {
                dry_run = true;
                Ok(())
            }
            Word::Long(option) if option == "dry-run" && !dry_run => {
                dry_run = true;
                Ok(())
            }
            Word::Value(value) => {
                given.push(word(value.as_bytes()));
                Ok(())
            }
            found => Err(format!("'{}' is not known", named(found, parser).escape_debug())),
        };
        if let Err(why) = taken {
            return used(err, name, &why);
        }
    }
    if edit {
        let others = !files.is_empty()
            || !messages.is_empty()
            || !froms.is_empty()
            || job_name.is_some()
            || source.is_some()
            || level.is_some()
            || hash_only
            || dry_run;
        if others {
            return used(
                err,
                "wb add -e",
                "-e takes the job alone: its text comes from the editor, and its name, source and level stay",
            );
        }
        let job = match given.as_slice() {
            [one] => one.clone(),
            [] => {
                return used(
                    err,
                    "wb add -e",
                    "the job is needed: its hash, a prefix of it, or its name",
                )
            }
            _ => return used(err, "wb add -e", "one job is edited at a time"),
        };
        let root = match set_up_root("wb add -e", folder, err) {
            Ok(root) => root,
            Err(code) => return code,
        };
        return job::edit(&root, &job, out, err);
    }
    // A word on its own is no way of giving the text: a tracker's issue is taken in with --from.
    if let Some(word) = given.first() {
        return used(
            err,
            name,
            &format!(
                "'{}' is not taken: {}. A number of the tracker is taken in with --from <adapter> <number>, as wb add --from github {}",
                word.escape_debug(),
                ways,
                if word.chars().all(|c| c.is_ascii_digit()) && !word.is_empty() {
                    word.as_str()
                } else {
                    "14"
                }
            ),
        );
    }
    let text = match (files.len(), messages.is_empty(), froms.len()) {
        (1, true, 0) => job::Text::File(files.remove(0)),
        (0, false, 0) => job::Text::Messages(messages),
        (0, true, 1) => {
            let (adapter, number) = froms.remove(0);
            if adapter.is_empty()
                || !adapter
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return used(
                    err,
                    name,
                    &format!(
                        "'{}' is not an adapter: an adapter is letters, digits, '-' and '_'",
                        adapter.escape_debug()
                    ),
                );
            }
            if number.is_empty() || number.len() > 20 || !number.chars().all(|c| c.is_ascii_digit()) {
                return used(
                    err,
                    name,
                    &format!(
                        "'{}' is not a number of the tracker: a number is digits",
                        number.escape_debug()
                    ),
                );
            }
            if source.is_some() {
                return used(err, name, "--from gives the source, and takes no --source");
            }
            job::Text::From(adapter, number)
        }
        _ => return used(err, name, ways),
    };
    if let Some(value) = &source {
        if let Some(why) = job::source_fault(value) {
            return used(err, name, &format!("the --source {}", why));
        }
    }
    let root = match set_up_root(name, folder, err) {
        Ok(root) => root,
        Err(code) => return code,
    };
    let base = match folder {
        Some(folder) => folder.to_path_buf(),
        None => std::env::current_dir().unwrap_or_default(),
    };
    let add = job::Add {
        name: job_name,
        text,
        source,
        level,
        hash_only,
        dry_run,
    };
    job::add(&root, &base, organisation, &add, input, out, err)
}
