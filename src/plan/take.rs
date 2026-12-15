//! The reading of a text that `wb plan -b` takes into a plan (#520, #655): its source and its level.
//! Until #655 `wb add` read it the same way, into the store of jobs under `refs/watchbill/jobs/`, which no command
//! writes now: a job is taken in only into a plan.

use std::io::Write;
use std::path::Path;

use super::{git_line, person};
use crate::yamlfile::Part;

/// Where `wb add` kept the jobs until #655. No command writes a ref there: `wb status` reads each ref there once, to
/// say how to move it into a plan (`super::old_refs`).
pub const JOBS_PREFIX: &str = "refs/watchbill/jobs/";

/// Whether a text is hex digits, as git writes them.
fn is_hex(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Whether a text is a whole hash of git, SHA-1 or SHA-256.
pub fn is_hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && is_hex(text)
}

/// How the text of a job is given: exactly one of these.
pub enum Text {
    /// `-F <file>`; `-` is standard input, which `wb plan` refuses.
    File(String),
    /// `-m <text>`, once or more.
    Messages(Vec<String>),
    /// `--from <adapter> <number>`.
    From(String, String),
}

/// Why a text cannot be a job's, if it cannot: over the cap, not UTF-8, or nothing but whitespace.
fn text_fault(bytes: &[u8], cap: u64) -> Option<&'static str> {
    if bytes.len() as u64 > cap {
        return Some("the text is over 1 MiB");
    }
    match std::str::from_utf8(bytes) {
        Err(_) => Some("the text is not UTF-8 text"),
        Ok(text) if crate::detect::strip(text).is_empty() => Some("the text is empty"),
        Ok(_) => None,
    }
}

/// The text of `-m`, as `git commit -m` makes it: each on a line of its own after the one before, so that each is a
/// paragraph, then cleaned up as git's `whitespace` clean-up does.
pub fn joined(messages: &[String]) -> String {
    let mut built = String::new();
    for message in messages {
        if !built.is_empty() {
            built.push('\n');
        }
        built.push_str(message);
        if !built.ends_with('\n') {
            built.push('\n');
        }
    }
    stripspace(&built)
}

/// git's clean-up of whitespace, as `git stripspace` does it: the whitespace at the end of each line is taken off, runs
/// of blank lines are one, and blank lines at the start and the end are taken out.
fn stripspace(text: &str) -> String {
    let mut out = String::new();
    let mut blank = false;
    for line in text.split('\n') {
        let line = line.trim_end_matches([' ', '\t', '\r', '\x0b', '\x0c']);
        if line.is_empty() {
            blank = true;
            continue;
        }
        if blank && !out.is_empty() {
            out.push('\n');
        }
        blank = false;
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// What a source given with `--source` may be: one line of text with no control character.
pub fn source_fault(source: &str) -> Option<&'static str> {
    if source.trim().is_empty() {
        return Some("is empty");
    }
    if source
        .chars()
        .any(|c| c.is_control() || c == '\u{2028}' || c == '\u{2029}')
    {
        return Some("holds a control character or a line break");
    }
    None
}

/// What `--hash-only` and the key `jobs: hash_only` are now (#520): refused by name.
pub(crate) const HASH_ONLY_REFUSED: &str = "--hash-only is refused since 0.14.0, as is the key `jobs: hash_only` of the organisation's file: a job's text is always kept, and a text that must not be kept is written as a pointer job, a text that says where the text is kept";

/// A text taken in, as `wb plan -b` reads it (#520): its bytes, its hash, its source, where `--from` took it
/// in its adapter and number, and its level.
pub(crate) struct Taken {
    pub bytes: Vec<u8>,
    pub hash: String,
    /// The `--source` given, or for `--from` its adapter and number; none where neither was given.
    pub source: Option<String>,
    /// The adapter and the number, where `--from` took the text in.
    pub from: Option<String>,
    pub level: String,
    /// The organisation's file, which ranks the levels.
    pub organisation: crate::confidentiality::Organisation,
}

/// What a text is taken in from: the text, `--source`, `--level`, `--hash-only` and `-v`, as `wb plan -b` read them.
pub(crate) struct Given<'a> {
    pub text: &'a Text,
    pub source: Option<&'a str>,
    pub level: Option<&'a str>,
    pub hash_only: bool,
    /// Whether the hash of the text is said (`-v`, #766).
    pub verbose: bool,
}

/// Reads a text as `wb plan -b` takes it in, said as `command`, in the repository at `root`, with a relative `-F` read
/// from `folder` and the organisation's file at `organisation`: `--from` runs the pattern
/// `issue_text`, and the level is the organisation's, no higher than the repository's. `fault` is asked before any text
/// is read, so that a refusal of the caller's comes before a pattern runs. It writes nothing, and says the size of the text, and with `-v` its hash (#766). `Err` is the status it ends with, said on `err`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn take(
    command: &str,
    root: &str,
    folder: &Path,
    organisation: &Path,
    given: &Given,
    fault: &dyn Fn() -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Taken, i32> {
    let limit = |err: &mut dyn Write, why: &str| {
        Err(crate::refusal::limit(
            err,
            command,
            format_args!("{}. Nothing written.", why),
        ))
    };
    if given.hash_only {
        return limit(err, HASH_ONLY_REFUSED);
    }
    let place = format!("{}/{}", crate::init::CONFIG_FOLDER, crate::init::CONFIG_FILE);
    // `--from`: until adapters are built, the adapter is the tracker of `watchbill.yml`, read by its pattern `issue_text`.
    let mut pattern = None;
    if let Text::From(adapter, number) = given.text {
        let settings = match crate::starter::settings(root) {
            Ok(settings) => settings,
            Err(why) => return limit(err, &why),
        };
        let tracker = settings.text(&[Part::from("tracker")]).ok();
        let line = settings.text(&[Part::from("issue_text")]).ok();
        match (tracker.as_deref() == Some(adapter.as_str()), line) {
            (true, Some(line)) => pattern = Some(line.replace("{issue}", number)),
            (is_adapter, line) => {
                // What is wrong here, and only that (#397): the tracker the file has, and the pattern it lacks.
                let mut wrong = Vec::new();
                match (&tracker, is_adapter) {
                    (_, true) => {}
                    (Some(have), false) => wrong.push(format!("has tracker: {}, not {}", have, adapter)),
                    (None, false) => wrong.push("has no tracker: line".to_string()),
                }
                if line.is_none() {
                    wrong.push("has no pattern issue_text".to_string());
                }
                // A file made for an older `wb` is brought up by `wb upgrade`, which comes before the pipe.
                let older = settings.text(&[Part::from("watchbill")]).ok().filter(|pinned| {
                    crate::upgrade::compare(crate::VERSION, pinned) == Some(std::cmp::Ordering::Greater)
                });
                let step = match older {
                    Some(pinned) => format!(
                        "{} is set up for watchbill {}, older than this wb ({}): wb upgrade brings it up. ",
                        place,
                        pinned,
                        crate::VERSION
                    ),
                    None => String::new(),
                };
                // `wb plan -b` reads no standard input (#520): the text is given in a file.
                let other = "Or give the text in a file: <the command that prints it> > <file>, then wb plan -b <plan> -F <file>";
                let _ = writeln!(
                    err,
                    "{}: no adapter '{}' is set up: {} {}. {}{}",
                    command,
                    adapter,
                    place,
                    wrong.join(" and "),
                    step,
                    other
                );
                return Err(2);
            }
        }
    }
    if let Some(why) = fault() {
        return limit(err, &why);
    }

    // The text of -F and -m, read before anything else is asked: a file is read only where it is a plain file, through
    // the cap, so that a FIFO or a device never makes `wb` wait or fill the memory.
    let cap = crate::bounded::TEXT_CAP;
    let read = match given.text {
        // `wb plan` reads no standard input (#520): `-F -` is refused before a text is read.
        Text::File(path) if path == "-" => return limit(err, "standard input is not read: the text is given in a file"),
        Text::File(path) => match crate::bounded::read_following(&folder.join(path), cap) {
            Ok(bytes) => Some(bytes),
            Err(crate::bounded::Fault::TooBig(_)) => return limit(err, "the text is over 1 MiB"),
            Err(crate::bounded::Fault::NotPlain) => {
                return limit(
                    err,
                    &format!(
                        "{} is not a plain file, and only a plain file is read: a text that a command prints is written to a file first",
                        path
                    ),
                )
            }
            Err(fault) => return limit(err, &format!("{} cannot be read: {}", path, fault)),
        },
        Text::Messages(messages) => Some(joined(messages).into_bytes()),
        Text::From(..) => None,
    };
    if let Some(why) = read.as_deref().and_then(|bytes| text_fault(bytes, cap)) {
        return limit(err, why);
    }

    // The level: the organisation's, no higher than the repository's.
    let found = match crate::confidentiality::read(organisation) {
        Ok(found) => found,
        Err(why) => {
            return limit(
                err,
                &format!(
                    "{} The level of a job is one of the organisation's levels",
                    why.trim_end_matches('.')
                ),
            )
        }
    };
    let (repository, _) = match crate::confidentiality::repository_level_given(Path::new(root), &found) {
        Ok(level) => level,
        Err(why) => return limit(err, &why),
    };
    let level = match given.level {
        None => repository.clone(),
        Some(level) => match found.rank(level) {
            None => {
                return limit(
                    err,
                    &format!(
                        "the level `{}` is not one of the organisation's levels: {}",
                        level,
                        found.levels.join(", ")
                    ),
                )
            }
            Some(rank) if Some(rank) > found.rank(&repository) => {
                return limit(err, &format!("the level `{}` is above `{}`, the level of the repository: a job of it would be in every clone", level, repository));
            }
            Some(_) => level.to_string(),
        },
    };
    // A text is taken in only where git has the person's identity, which the intake is written with.
    if let Err(why) = person(root) {
        return limit(err, &why);
    }

    // The text of --from, read by its pattern after the level is known.
    let (bytes, source) = match read {
        Some(bytes) => (bytes, given.source.map(str::to_string)),
        None => {
            let line = pattern.clone().unwrap_or_default();
            if let Some(why) = source_fault(&line) {
                return limit(err, &format!("the pattern issue_text, filled, {}", why));
            }
            let Text::From(adapter, number) = given.text else {
                return limit(err, "no text was given");
            };
            match crate::starter::run_capped(root, "issue_text", &line, cap) {
                Ok(bytes) => (bytes, Some(format!("{} {}", adapter, number))),
                Err(why) => return limit(err, &why),
            }
        }
    };
    if let Some(why) = text_fault(&bytes, cap) {
        return limit(err, why);
    }
    let hash = match git_line(root, &["hash-object", "-t", "blob", "--stdin"], Some(&bytes)) {
        Ok(hash) => hash,
        Err(why) => return limit(err, &why),
    };
    let hash_said = if given.verbose {
        format!(", and its hash is {}", hash)
    } else {
        String::new()
    };
    crate::refusal::inform(
        out,
        format_args!("{}: the text is {} bytes{}.", command, bytes.len(), hash_said),
    );
    let from = match given.text {
        Text::From(adapter, number) => Some(format!("{} {}", adapter, number)),
        _ => None,
    };
    Ok(Taken {
        bytes,
        hash,
        source,
        from,
        level,
        organisation: found,
    })
}
