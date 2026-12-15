//! The words that give the text of a job, which `wb plan -b` takes (#520), and the root of a repository where Watchbill
//! is set up. `wb add` read the same words until #655, when it went: a job is taken in only into a plan.

use super::shared::a_name;
use crate::init;
use crate::plan;
use crate::root_for;
use crate::{word, Word};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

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
/// `--hash-only`, as `wb plan -b` takes them (#520).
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
                (Ok(adapter), Ok(number)) => self.froms.push((a_name(adapter, "--from")?, number)),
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
        crate::refusal::limit(
            err,
            command,
            format_args!("{}. Nothing written.", plan::HASH_ONLY_REFUSED),
        )
    }

    /// Whether `-F -`, standard input, was given.
    pub(crate) fn reads_input(&self) -> bool {
        self.files.iter().any(|file| file == "-")
    }

    /// The text, held to its form: exactly one way, an adapter and a number as they are written, no `--source` with
    /// `--from`, and a source of one line. `Err` why it is used wrongly.
    pub(crate) fn text(&mut self) -> Result<plan::Text, String> {
        let text = match (self.files.len(), self.messages.is_empty(), self.froms.len()) {
            (1, true, 0) => plan::Text::File(self.files.remove(0)),
            (0, false, 0) => plan::Text::Messages(std::mem::take(&mut self.messages)),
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
                plan::Text::From(adapter, number)
            }
            _ => return Err(WAYS.to_string()),
        };
        if let Some(value) = &self.source {
            if let Some(why) = plan::source_fault(value) {
                return Err(format!("the --source {}", why));
            }
        }
        Ok(text)
    }
}
