//! `wb status --session <hash>` (#239; `docs/revision.md`, point 15): what one session was given, how it ended and what
//! came back, from git alone, offline. It only reads: it writes nothing, and asks nothing of the network.
//!
//! `<hash>` names the commit of a stamp on a plan's ref (#236), in full or as a unique start of 12 to 64 hex digits, and
//! only a stamp that counts: signed with `start` by a key of `.watchbill/signers`, of this issue and repository, on a
//! ref that is as `wb` writes it (`stamps::read`, #327). A stamp that does not count is refused with why, and none of it
//! is printed. What the stamp holds, its lines and its base, is what `stamps::read` found; nothing else is trusted.
//!
//! The commits of a session, how it ended and how long it ran are those its signed end names (`ends::said`, #680), on
//! any machine, with or without the folder of its start; a note of `refs/notes/watchbill` is not read. A commit the end
//! names that is no commit of this repository is left out and counted.
//!
//! Every read of git goes through `signers::git`: no replace ref, no graft, no lazy fetch, no variable `GIT_*`.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

use crate::issue::shown;
use crate::stamps::{self, Kind};
use crate::{refusal, signers};

/// The fewest hex digits of a hash given to `--session`.
pub const LEAST: usize = 12;

/// The most hex digits a hash has (SHA-256).
pub const MOST: usize = 64;

/// The most objects that a prefix is said to start, where it is not unique.
const MOST_LISTED: usize = 10;

/// The most characters of a subject that are printed.
const SUBJECT_CAP: usize = 200;

/// What `--session` is given where it is used wrongly: its words.
pub const NEEDS: &str =
    "'--session' needs the hash of a stamp, 12 to 64 hex digits (a stamp's commit on a plan's ref, or the start of it)";

/// Whether `given` is as `--session` is given: 12 to 64 hex digits is a hash, anything else is used wrongly. More
/// than 64 hex digits is a hash that names nothing, so it is for `run` to say.
pub fn is_given_rightly(given: &str) -> bool {
    given.len() >= LEAST && given.chars().all(|c| c.is_ascii_hexdigit())
}

/// The commits an end names as taken back (#680).
pub(crate) struct Named {
    /// The commits of the session, newest last, each with its subject.
    pub commits: Vec<(String, String)>,
    /// How many of the hashes the end names are no commit of this repository.
    pub left_out: usize,
    /// The listed commits that do not descend from the stamp's base, in the order listed: a hint for a person, which
    /// decides nothing and counts for nothing.
    pub not_from_base: Vec<String>,
}

/// `wb status --session <hash>` in the repository at `root`: 0 the session is printed, 1 `hash` names no stamp that
/// counts (or not one only) or git cannot say which commits its end names. The caller has held `hash` to
/// `is_given_rightly`.
pub fn run(root: &str, hash: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let name = "wb status";
    let hash = hash.to_ascii_lowercase();
    let none = |err: &mut dyn Write, why: String| {
        let _ = writeln!(err, "{}: {}", name, why);
        refusal::answer();
        1
    };
    // A prefix names an object of the repository; git lists those that start so, whatever they are.
    let found = if hash.len() > MOST {
        Ok(Vec::new())
    } else {
        objects_starting(root, &hash)
    };
    // Git cuts a prefix down to the length of its own hashes, so 41 to 64 digits in a SHA-1 repository would name the
    // object that the first 40 do: only a name that starts with the whole hash given is one.
    let found = found.map(|names| {
        names
            .into_iter()
            .filter(|name| name.starts_with(&hash))
            .collect::<Vec<String>>()
    });
    let found = match found {
        Ok(found) => found,
        Err(why) => {
            return refusal::limit(
                err,
                name,
                format_args!("git could not say what {} names: {}", hash, shown(&why)),
            )
        }
    };
    let stamp = match found.as_slice() {
        [] => {
            return none(
                err,
                format!("no stamp starts with {}: no object of this repository does.", hash),
            )
        }
        [one] => one.clone(),
        many => {
            let listed: Vec<&str> = many.iter().take(MOST_LISTED).map(String::as_str).collect();
            let more = if many.len() > MOST_LISTED {
                format!(" and {} more", many.len() - MOST_LISTED)
            } else {
                String::new()
            };
            return none(
                err,
                format!(
                    "{} is not unique: it starts {} objects of this repository: {}{}. Give more digits.",
                    hash,
                    many.len(),
                    listed.join(", "),
                    more
                ),
            );
        }
    };
    // What it is: a commit that a plan's ref holds, as a stamp that counts.
    let kind = match signers::git(root, &["cat-file", "-t", &stamp], None) {
        Ok(kind) => String::from_utf8_lossy(&kind).trim().to_string(),
        Err(why) => return refusal::limit(err, name, format_args!("{} could not be read: {}", stamp, shown(&why))),
    };
    if kind != "commit" {
        return none(
            err,
            format!(
                "{} is a {}, not a commit: a stamp is a commit of a plan's ref.",
                stamp,
                shown(&kind)
            ),
        );
    }
    let message = match message_of(root, &stamp) {
        Ok(message) => message,
        Err(why) => return none(err, format!("{} is not on a plan's ref ({}).", stamp, why)),
    };
    let Some(issue) = message
        .lines()
        .find_map(|line| crate::stamps::named_by(line).and_then(|(_, rest)| rest.strip_prefix(' ')))
        .filter(|issue| crate::issue::is_name(issue))
        .map(str::to_string)
    else {
        return none(
            err,
            format!("{} is not on a plan's ref (its message names no plan).", stamp),
        );
    };
    let ledger = match stamps::read(root, &issue) {
        Ok(ledger) => ledger,
        Err(why) => {
            return refusal::limit(
                err,
                name,
                format_args!("the plan's ref of {} cannot be read: {}", shown(&issue), shown(&why)),
            )
        }
    };
    let Some(at) = ledger.entries.iter().position(|entry| entry.commit == stamp) else {
        return none(
            err,
            format!("{} is not on a plan's ref ({} does not hold it).", stamp, ledger.full),
        );
    };
    let entry = &ledger.entries[at];
    match entry.kind {
        Kind::Stamp => {}
        Kind::Marker => {
            return none(
                err,
                format!(
                    "{} is a marker of wb revert of 0.12.0 on {}, not a stamp.",
                    stamp, ledger.full
                ),
            )
        }
        Kind::Questions => {
            return none(
                err,
                format!("{} is a questions commit on {}, not a stamp.", stamp, ledger.full),
            )
        }
        Kind::End => {
            return none(
                err,
                format!("{} is the end of a session on {}, not a stamp.", stamp, ledger.full),
            )
        }
        Kind::Checkout => {
            return none(
                err,
                format!(
                    "{} is a checkout of wb checkout on {}, not a stamp.",
                    stamp, ledger.full
                ),
            )
        }
        Kind::Answers => {
            return none(
                err,
                format!("{} is an answer commit on {}, not a stamp.", stamp, ledger.full),
            )
        }
        Kind::File | Kind::Edit => {
            return none(
                err,
                format!(
                    "{} is a commit of the plan's file on {}, not a stamp.",
                    stamp, ledger.full
                ),
            )
        }
        Kind::Finished => {
            return none(
                err,
                format!(
                    "{} is the acceptance of the work on {}, not a stamp.",
                    stamp, ledger.full
                ),
            )
        }
        Kind::NeedsPerson => {
            return none(
                err,
                format!("{} is a needs_person commit on {}, not a stamp.", stamp, ledger.full),
            )
        }
        Kind::Fixer => {
            return none(
                err,
                format!("{} is a fixer's answers commit on {}, not a stamp.", stamp, ledger.full),
            )
        }
        Kind::Unread => {
            return none(
                err,
                format!(
                    "{} is a commit on {} that is not read, not a stamp.",
                    stamp, ledger.full
                ),
            )
        }
    }
    // A stamp that does not count is refused, with why; nothing of it is printed. A ref that is not as `wb` writes it, or
    // no list of keys, is said with it.
    let signed_by = match &entry.counts {
        Ok(by) => by.clone(),
        Err(why) => {
            let mut said = format!(
                "the stamp {} on {} is a stamp that does not count: {}.",
                stamp,
                ledger.full,
                shown(why)
            );
            for more in ledger.broken.iter().chain(ledger.missing.iter()) {
                said.push_str(&format!(" {}.", shown(more)));
            }
            return refusal::limit(err, name, said);
        }
    };
    // Whether a `[revert]` marker took it back: counted among the stamps and markers that count and that no checkout took
    // back (#366), as `Ledger::said` does.
    let counting: Vec<usize> = ledger
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.counts.is_ok() && entry.gone.is_none())
        .map(|(at, _)| at)
        .collect();
    let gone = crate::starter::taken_back(&ledger.lines());
    let taken_back = counting
        .iter()
        .position(|held| *held == at)
        .and_then(|place| gone.get(place).copied())
        .unwrap_or(false);
    // Everything is read before anything is printed: commits that cannot be read leave nothing half said.
    let base = entry
        .message
        .lines()
        .find_map(|line| line.strip_prefix("base: "))
        .map(str::to_string);
    let said = crate::ends::said(&ledger, &stamp);
    let named = match named_by_end(root, &said.taken, base.as_deref()) {
        Ok(named) => named,
        Err(why) => {
            return refusal::limit(
                err,
                name,
                format_args!(
                    "the commits the end of the session names cannot be read: {}",
                    shown(&why)
                ),
            )
        }
    };

    let mut text = String::new();
    text.push_str(&format!("Session {}\n", stamp));
    text.push_str(&format!(
        "Stamp, on {}, signed by {}:\n",
        ledger.full,
        shown(&signed_by)
    ));
    for line in entry.message.trim_end().lines() {
        text.push_str(&format!("  {}\n", shown(line)));
    }
    if taken_back {
        text.push_str("Taken back: by a [revert] marker\n");
    }
    if let Some(to) = &entry.gone {
        text.push_str(&format!("After the checkout to {}: kept, and not counted\n", to));
    }
    match base {
        Some(base) => text.push_str(&format!("Base: {}\n", shown(&base))),
        None => text.push_str("Base: none\n"),
    }
    if named.commits.is_empty() {
        text.push_str("Commits: none, its end names no commit taken back\n");
    } else {
        text.push_str("Commits (taken back, as its end names them), newest last:\n");
        for (commit, subject) in &named.commits {
            if subject.is_empty() {
                text.push_str(&format!("  {}\n", commit));
            } else {
                text.push_str(&format!("  {}  {}\n", commit, shown(subject)));
            }
        }
    }
    match named.left_out {
        0 => {}
        1 => text.push_str("Left out: 1 commit its end names is not a commit of this repository, and is left out\n"),
        n => text.push_str(&format!(
            "Left out: {} commits its end names are not commits of this repository, and are left out\n",
            n
        )),
    }
    for commit in &named.not_from_base {
        text.push_str(&format!(
            "Not from Base: {}, a commit that does not descend from Base\n",
            commit
        ));
    }
    if let Some((last, _)) = named.commits.last() {
        text.push_str(&format!("Last: {}\n", last));
    }
    // How it ended and how long it ran, from its signed end alone (#680).
    text.push_str(&format!("Ended: {}\n", said.word));
    if let Some(seconds) = said.seconds {
        text.push_str(&format!("Ran: {} seconds\n", seconds));
    }
    let _ = out.write_all(text.as_bytes());
    0
}

/// The lines of the sessions of a job, for `wb status <plan>` (#284): each stamp that counts on the plan's ref, oldest
/// first, with its role and round, its time and the start of its hash; below it how it ended and how long it ran, from
/// its signed end alone (#415, #680), then what came back from the lines its start left on this machine (diagnostics,
/// nothing is decided from them; a note, which is not signed, is not read).
pub(crate) fn sessions(ledger: &stamps::Ledger, state: Option<&Path>) -> Vec<String> {
    // What a `[revert]` took back, among what no checkout took back (#366); what a checkout took back is said as kept.
    let live: Vec<&stamps::Entry> = ledger.live().collect();
    let reverted: Vec<&str> = live
        .iter()
        .zip(crate::starter::taken_back(&ledger.lines()))
        .filter(|(_, gone)| *gone)
        .map(|(entry, _)| entry.commit.as_str())
        .collect();
    let counting: Vec<&stamps::Entry> = ledger.entries.iter().filter(|entry| entry.counts.is_ok()).collect();
    let mut lines = Vec::new();
    for entry in counting {
        let gone = reverted.contains(&entry.commit.as_str());
        if entry.kind != Kind::Stamp {
            continue;
        }
        let Some((role, round)) = crate::starter::stamps_in(&format!("{}\n", entry.first))
            .into_iter()
            .next()
        else {
            continue;
        };
        let time = entry
            .message
            .lines()
            .find_map(|line| line.strip_prefix("time: "))
            .unwrap_or("");
        let short: String = entry.commit.chars().take(12).collect();
        let time = if time.is_empty() {
            String::new()
        } else {
            format!("{}, ", shown(time))
        };
        lines.push(format!(
            "  {} round {}, {}{}{}",
            shown(&role),
            round,
            time,
            short,
            match (&entry.gone, gone) {
                (Some(to), _) => format!(", after the checkout to {}: kept", stamps::short_hash(to)),
                (None, true) => ", taken back by a [revert] marker".to_string(),
                (None, false) => String::new(),
            }
        ));
        // How it ended and how long it ran, from its signed end alone (#415, #680).
        let said = crate::ends::said(ledger, &entry.commit);
        lines.push(format!("    end: {}", said.word));
        if let Some(seconds) = said.seconds {
            lines.push(format!("    ran: {} seconds", seconds));
        }
        // What came back is read from the lines of the start on this machine (diagnostics): a note says nothing here.
        let came = match crate::clean::came_back(state, &entry.message) {
            None => "not known on this machine".to_string(),
            Some(back) if back.is_empty() => {
                "not known: the lines of its start on this machine hold no back".to_string()
            }
            Some(back) => back.iter().map(|line| shown(line)).collect::<Vec<_>>().join("; "),
        };
        lines.push(format!("    came back: {}", came));
    }
    lines
}

/// The objects of the repository whose names start with `prefix`, as git lists them.
fn objects_starting(root: &str, prefix: &str) -> Result<Vec<String>, String> {
    let listed = signers::git(root, &["rev-parse", &format!("--disambiguate={}", prefix)], None)?;
    let mut found: Vec<String> = String::from_utf8_lossy(&listed)
        .lines()
        .map(str::to_string)
        .filter(|line| !line.is_empty())
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

/// The message of the commit `commit`, or why it is not read: over the cap of a stamp, or not UTF-8.
fn message_of(root: &str, commit: &str) -> Result<String, String> {
    let size = signers::git(root, &["cat-file", "-s", commit], None)?;
    match String::from_utf8_lossy(&size).trim().parse::<u64>() {
        Ok(size) if size <= stamps::CAP => {}
        Ok(_) => return Err("it is larger than 64 KiB".to_string()),
        Err(_) => return Err("git could not say its size".to_string()),
    }
    let raw = signers::git(root, &["cat-file", "commit", commit], None)?;
    let split = raw
        .windows(2)
        .position(|pair| pair == b"\n\n")
        .ok_or("it has no message")?;
    Ok(String::from_utf8_lossy(&raw[split + 2..]).to_string())
}

/// The types of `objects`, in the order given, as `git cat-file --batch-check` says them: `missing` for one it lacks.
pub(crate) fn kinds(root: &str, objects: &[String]) -> Result<Vec<(String, u64)>, String> {
    if objects.is_empty() {
        return Ok(Vec::new());
    }
    let input: String = objects.iter().map(|object| format!("{}\n", object)).collect();
    let printed = signers::git(root, &["cat-file", "--batch-check"], Some(input.as_bytes()))?;
    let printed = String::from_utf8_lossy(&printed).to_string();
    let rows: Vec<(String, u64)> = printed
        .lines()
        .map(|line| {
            let words: Vec<&str> = line.split(' ').collect();
            match words.as_slice() {
                [_, kind, size] => (kind.to_string(), size.parse().unwrap_or(0)),
                _ => ("missing".to_string(), 0),
            }
        })
        .collect();
    if rows.len() != objects.len() {
        return Err("git cat-file printed a line less or more than it was asked for".to_string());
    }
    Ok(rows)
}

/// The commits that the end of a session names as taken back (`ends::said`, #680), in its order, oldest first (newest
/// last), each once: those that are commits of this repository, each with its subject, the count of those that are not,
/// and those that do not descend from `base`.
pub(crate) fn named_by_end(root: &str, taken: &[String], base: Option<&str>) -> Result<Named, String> {
    let mut names: Vec<String> = Vec::new();
    for commit in taken {
        if !names.contains(commit) {
            names.push(commit.clone());
        }
    }
    let types = kinds(root, &names)?;
    let ordered: Vec<String> = names
        .iter()
        .zip(&types)
        .filter(|(_, (kind, _))| kind == "commit")
        .map(|(object, _)| object.clone())
        .collect();
    let left_out = names.len() - ordered.len();
    if ordered.is_empty() {
        return Ok(Named {
            commits: Vec::new(),
            left_out,
            not_from_base: Vec::new(),
        });
    }
    // The subjects, with NUL between the hash and the subject and after it, so that an empty subject cannot lose the place.
    // They are for the eye alone: where git does not print them as asked, they are left empty, and nothing else changes.
    let input: String = ordered.iter().map(|commit| format!("{}\n", commit)).collect();
    let printed = signers::git(
        root,
        &[
            "log",
            "-z",
            "--no-walk=unsorted",
            "--stdin",
            "--no-show-signature",
            "--no-notes",
            "--format=%H%x00%s",
        ],
        Some(input.as_bytes()),
    )
    .unwrap_or_default();
    let printed = String::from_utf8_lossy(&printed).to_string();
    let mut tokens = printed.split('\0');
    let mut in_place = true;
    let mut commits = Vec::new();
    for commit in &ordered {
        let mut subject = String::new();
        if in_place {
            match (tokens.next(), tokens.next()) {
                (Some(hash), Some(said)) if hash == commit => subject = said.chars().take(SUBJECT_CAP).collect(),
                _ => in_place = false,
            }
        }
        commits.push((commit.clone(), subject));
    }
    // The listed commits that do not descend from the base: those that `rev-list --ancestry-path` of `base..` does not
    // reach. A hint for a person; where git cannot say, none is marked.
    let mut not_from_base = Vec::new();
    if let Some(base) =
        base.filter(|base| !base.is_empty() && base.len() <= MOST && base.chars().all(|c| c.is_ascii_hexdigit()))
    {
        let input: String = ordered
            .iter()
            .map(|commit| format!("{}\n", commit))
            .chain(std::iter::once(format!("^{}\n", base)))
            .collect();
        if let Ok(reached) = signers::git(
            root,
            &["rev-list", "--ancestry-path", "--stdin"],
            Some(input.as_bytes()),
        ) {
            let reached: HashSet<String> = String::from_utf8_lossy(&reached).lines().map(str::to_string).collect();
            not_from_base = ordered
                .iter()
                .filter(|commit| !reached.contains(*commit))
                .cloned()
                .collect();
        }
    }
    Ok(Named {
        commits,
        left_out,
        not_from_base,
    })
}
