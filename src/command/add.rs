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

/// The words that give the text of a job and what is said of it: `-F`, `-m`, `--from`, `--source`, `--level` and
/// `--hash-only`, as `wb add` reads them, and `wb plan -b` takes them (#520).
#[derive(Default)]
pub(crate) struct Sources {
    files: Vec<String>,
    messages: Vec<String>,
    froms: Vec<(String, String)>,
    pub source: Option<String>,
    pub level: Option<String>,
    pub hash_only: bool,
}

/// How the text is given, said where it is given wrongly.
pub(crate) const WAYS: &str = "the text is given by exactly one of -F <file>, -m <text> and --from <adapter> <number>";

impl Sources {
    /// Takes `found` where it is one of these words, with its value from `parser`: `Ok(None)` taken, `Ok(Some(found))`
    /// where it is none of them, `Err` why it is used wrongly.
    pub(crate) fn take(&mut self, found: Word, parser: &mut Parser) -> Result<Option<Word>, String> {
        let wanted = |parser: &mut Parser, flag: &str| -> Result<String, String> {
            parser
                .value()
                .map(|value| word(value.as_bytes()))
                .map_err(|_| format!("{} needs a value", flag))
        };
        match found {
            Word::Short('F') => self.files.push(wanted(parser, "-F")?),
            Word::Long(option) if option == "file" => self.files.push(wanted(parser, "--file")?),
            Word::Short('m') => self.messages.push(wanted(parser, "-m")?),
            Word::Long(option) if option == "message" => self.messages.push(wanted(parser, "--message")?),
            Word::Long(option) if option == "from" => match (wanted(parser, "--from"), wanted(parser, "--from")) {
                (Ok(adapter), Ok(number)) => self.froms.push((adapter, number)),
                _ => return Err("--from needs an adapter and a number: --from <adapter> <number>".to_string()),
            },
            Word::Long(option) if option == "source" && self.source.is_none() => {
                self.source = Some(wanted(parser, "--source")?)
            }
            Word::Long(option) if option == "level" && self.level.is_none() => {
                self.level = Some(wanted(parser, "--level")?)
            }
            Word::Long(option) if option == "hash-only" && !self.hash_only => self.hash_only = true,
            found => return Ok(Some(found)),
        }
        Ok(None)
    }

    /// Whether any of these words was given.
    pub(crate) fn any(&self) -> bool {
        !self.files.is_empty()
            || !self.messages.is_empty()
            || !self.froms.is_empty()
            || self.source.is_some()
            || self.level.is_some()
            || self.hash_only
    }

    /// The refusal of `--hash-only`, by name, with 1 (#520): said as `command`, before any other word is held to its
    /// form, and nothing written.
    pub(crate) fn hash_only_refused(&self, command: &str, err: &mut dyn Write) -> i32 {
        refusal::limit(
            err,
            command,
            format_args!("{}. Nothing written.", job::HASH_ONLY_REFUSED),
        )
    }

    /// Whether `-F -`, standard input, was given.
    pub(crate) fn reads_input(&self) -> bool {
        self.files.iter().any(|file| file == "-")
    }

    /// The text, held to its form: exactly one way, an adapter and a number as they are written, no `--source` with
    /// `--from`, and a source of one line. `Err` why it is used wrongly.
    pub(crate) fn text(&mut self) -> Result<job::Text, String> {
        let text = match (self.files.len(), self.messages.is_empty(), self.froms.len()) {
            (1, true, 0) => job::Text::File(self.files.remove(0)),
            (0, false, 0) => job::Text::Messages(std::mem::take(&mut self.messages)),
            (0, true, 1) => {
                let (adapter, number) = self.froms.remove(0);
                if adapter.is_empty()
                    || !adapter
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    return Err(format!(
                        "'{}' is not an adapter: an adapter is letters, digits, '-' and '_'",
                        adapter.escape_debug()
                    ));
                }
                if number.is_empty() || number.len() > 20 || !number.chars().all(|c| c.is_ascii_digit()) {
                    return Err(format!(
                        "'{}' is not a number of the tracker: a number is digits",
                        number.escape_debug()
                    ));
                }
                if self.source.is_some() {
                    return Err("--from gives the source, and takes no --source".to_string());
                }
                job::Text::From(adapter, number)
            }
            _ => return Err(WAYS.to_string()),
        };
        if let Some(value) = &self.source {
            if let Some(why) = job::source_fault(value) {
                return Err(format!("the --source {}", why));
            }
        }
        Ok(text)
    }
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
    let mut quiet: Option<&'static str> = None;
    let mut given: Vec<String> = Vec::new();
    let mut edit = false;
    let mut sources = Sources::default();
    let mut job_name: Option<String> = None;
    let mut dry_run = false;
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
        let found = match sources.take(found, parser) {
            Ok(None) => continue,
            Ok(Some(found)) => found,
            Err(why) => return used(err, name, &why),
        };
        let taken: Result<(), String> = match found {
            Word::Short('e') if !edit => {
                edit = true;
                Ok(())
            }
            Word::Long(option) if option == "edit" && !edit => {
                edit = true;
                Ok(())
            }
            Word::Long(option) if option == "name" && job_name.is_none() => match parser.value() {
                Ok(value) => {
                    job_name = Some(word(value.as_bytes()));
                    Ok(())
                }
                Err(_) => Err("--name needs a value".to_string()),
            },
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
    // `--hash-only` is refused by name before any other word is held to its form (#520).
    if sources.hash_only {
        return sources.hash_only_refused(name, err);
    }
    if edit {
        let others = sources.any() || job_name.is_some() || dry_run;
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
                WAYS,
                if word.chars().all(|c| c.is_ascii_digit()) && !word.is_empty() {
                    word.as_str()
                } else {
                    "14"
                }
            ),
        );
    }
    let text = match sources.text() {
        Ok(text) => text,
        Err(why) => return used(err, name, &why),
    };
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
        source: sources.source,
        level: sources.level,
        hash_only: sources.hash_only,
        dry_run,
    };
    job::add(&root, &base, organisation, &add, input, out, err)
}
