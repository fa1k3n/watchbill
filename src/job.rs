//! `wb add` and `wb rm` (#364; `docs/revision.md`, point 15): a job is a text of what is to be built, taken in as
//! `git add` takes content in. Its text is a blob, and its name is its hash: the ref `refs/watchbill/jobs/<hash>`, and
//! `refs/watchbill/jobs/<name>` too where `--name` gives one. The ref points at a commit whose tree holds `job.yml` (its
//! source, its level, who added it and when) and its text. A job is named by its full hash, by a prefix of 7 hex digits
//! or more that one job alone has, or by its name, and shown by its name or its first 12 hex digits.
//!
//! `wb add -e` puts a new job in the place of one, and `wb rm` takes one out by a marker: nothing is rewritten, and a
//! name and a hash stay taken. Every commit on these refs is signed by a key that `.watchbill/signers` of the default
//! branch holds with `accept`, as a commit of `wb plan` is (#327), and a ref that is not as `wb` writes it is neither
//! read nor written on. The jobs are local: no command of `wb` pushes or fetches them. A job in a plan (#365) is taken
//! out of it by `wb rm`, and replaced in it by `wb add -e`, by a signed commit on the plan's ref in the same transaction.

use std::io::{BufRead, Read, Write};
use std::path::Path;

use crate::init::yaml_value;
use crate::plan::{git, git_line};
use crate::yamlfile::{self, Part};

/// Where the refs of the jobs are.
pub const PREFIX: &str = "refs/watchbill/jobs/";

/// The fewest hex digits that name a job by a prefix of its hash, as git names a commit.
pub const SHORTEST: usize = 7;

/// The hex digits a job is shown by where it has no name.
pub const SHOWN: usize = 12;

/// What the tree of a job's commit holds: the job, its text, and the marker of a job taken out.
const FILE: &str = "job.yml";
const TEXT: &str = "text";
const REMOVED: &str = "removed";

const ADD: &str = "wb add";
const EDIT: &str = "wb add -e";
const RM: &str = "wb rm";

/// How the text of a job is given: exactly one of these.
pub enum Text {
    /// `-F <file>`; `-` is standard input.
    File(String),
    /// `-m <text>`, once or more.
    Messages(Vec<String>),
    /// `--from <adapter> <number>`.
    From(String, String),
}

/// What `wb add` was given.
pub struct Add {
    pub name: Option<String>,
    pub text: Text,
    pub source: Option<String>,
    pub level: Option<String>,
    /// `--hash-only`, which is refused by name since #520.
    pub hash_only: bool,
    /// `-n` (`--dry-run`, #422): every check is made, what it would take in is said, and nothing is written.
    pub dry_run: bool,
}

/// A job as `job.yml` holds it.
#[derive(Clone, Debug)]
struct Job {
    hash: String,
    kept: bool,
    source: String,
    level: String,
    by: String,
    time: String,
    /// The job whose place it took, where `wb add -e` made it.
    replaces: Option<String>,
    /// The adapter and the number, where `wb add --from` took it in (#365): what a plan's change closes. A job of `-F` or
    /// `-m` has none, whatever its source says, and so has a job taken in before #365.
    from: Option<String>,
}

/// A job as its refs hold it, read and checked.
struct Held {
    /// The commit the job's refs point at: the job's own, or the marker after it.
    tip: String,
    job: Job,
    /// The marker of `wb rm` or `wb add -e`, where the job was taken out.
    removed: Option<String>,
    /// Its names, sorted: the refs other than its hash that point at the tip.
    names: Vec<String>,
}

impl Held {
    /// How the job is shown: by its first name, else by its first 12 hex digits.
    fn shown(&self) -> String {
        match self.names.first() {
            Some(name) => crate::issue::shown(name),
            None => self.job.hash.chars().take(SHOWN).collect(),
        }
    }
}

/// A job in no plan, as `wb status` lists it: how it is shown, and its source, in the order the jobs were added.
pub struct Listed {
    pub shown: String,
    pub source: String,
    /// Its first name as it is, none where it has none; its source as it is; its whole hash (#378).
    pub name: Option<String>,
    pub raw_source: String,
    pub hash: String,
    time: String,
}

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

/// Why a name given with `--name` cannot be a job's, if it cannot: it, or a part of it between `/`, would read as a
/// hash, and could stand where the ref of a job's hash or a folder of it goes; or git refuses `refs/watchbill/jobs/<name>`
/// as a ref.
fn name_fault(root: &str, name: &str) -> Option<String> {
    let hex = |part: &str| part.len() >= SHORTEST && part.bytes().all(|byte| byte.is_ascii_hexdigit());
    if hex(name) {
        return Some(format!(
            "the name '{}' is {} hex digits and nothing else, and would read as the hash of a job: a name holds a letter past f, or fewer than {} hex digits",
            crate::issue::shown(name),
            name.len(),
            SHORTEST
        ));
    }
    if let Some(part) = name.split('/').find(|part| hex(part)) {
        return Some(format!(
            "a part of the name '{}', '{}', is {} hex digits and nothing else, and would read as the hash of a job: each part between / holds a letter past f, or fewer than {} hex digits",
            crate::issue::shown(name),
            crate::issue::shown(part),
            part.len(),
            SHORTEST
        ));
    }
    let full = format!("{}{}", PREFIX, name);
    if !name.is_empty() && git(root, &["check-ref-format", &full], None).is_ok() {
        return None;
    }
    Some(format!(
        "'{}' is not the name of a job: the name is a ref, {}<name>, and git check-ref-format refuses it. A name may hold / (github/54), and holds no ':', space, '..', '~', '^', '?', '*', '[' or '\\', no part that starts with '.' or ends with '.lock', no '//' and no '/' at its end",
        crate::issue::shown(name),
        PREFIX
    ))
}

/// `job.yml` of a job.
fn job_yml(job: &Job) -> String {
    let mut text = String::from("# A job of Watchbill, written by `wb add` (docs/revision.md, point 15).\n");
    text.push_str(&format!("hash: {}\n", yaml_value(&job.hash)));
    text.push_str(&format!(
        "text: {}\n",
        yaml_value(if job.kept { "kept" } else { "hash only" })
    ));
    text.push_str(&format!("source: {}\n", yaml_value(&job.source)));
    if let Some(from) = &job.from {
        text.push_str(&format!("from: {}\n", yaml_value(from)));
    }
    text.push_str(&format!("level: {}\n", yaml_value(&job.level)));
    text.push_str(&format!("by: {}\n", yaml_value(&job.by)));
    text.push_str(&format!("time: {}\n", yaml_value(&job.time)));
    if let Some(old) = &job.replaces {
        text.push_str(&format!("replaces: {}\n", yaml_value(old)));
    }
    text
}

/// Reads `job.yml` of the commit `commit` through the one loader. `label` names it in a refusal.
fn read_job(root: &str, commit: &str, label: &str) -> Result<Job, String> {
    let bytes = git(root, &["cat-file", "blob", &format!("{}:{}", commit, FILE)], None)
        .map_err(|_| format!("{} holds no {}", label, FILE))?;
    let doc = yamlfile::load_bytes(format!("{}:{}", label, FILE), bytes).map_err(|why| why.to_string())?;
    let fail = |why: yamlfile::YamlError| why.to_string();
    const FIELDS: [&str; 6] = ["hash", "text", "source", "level", "by", "time"];
    doc.only(
        &[],
        &["hash", "text", "source", "from", "level", "by", "time", "replaces"],
    )
    .map_err(fail)?;
    doc.need(&[], &FIELDS).map_err(fail)?;
    let field = |key: &str| doc.text(&[Part::from(key)]).map_err(fail);
    let kept = match field("text")?.as_str() {
        "kept" => true,
        "hash only" => false,
        other => {
            return Err(doc
                .fail(
                    &[Part::from("text")],
                    &format!("`{}` is not `kept` or `hash only`", other),
                    false,
                )
                .to_string())
        }
    };
    let replaces = if doc.has(&[Part::from("replaces")]) {
        Some(field("replaces")?)
    } else {
        None
    };
    let from = if doc.has(&[Part::from("from")]) {
        Some(field("from")?)
    } else {
        None
    };
    Ok(Job {
        hash: field("hash")?,
        kept,
        source: field("source")?,
        level: field("level")?,
        by: field("by")?,
        time: field("time")?,
        replaces,
        from,
    })
}

/// What `refs` gives in the place of the object for a symbolic ref, before the ref it names: `wb` never writes one.
const SYMBOLIC: &str = "symbolic:";

/// The refs under `PREFIX`, each with the object it points at, as `(object, full name)`. A symbolic ref has, in the
/// place of the object, `SYMBOLIC` and the ref it names, so that it is never taken as a name of the job it reaches.
fn refs(root: &str) -> Result<Vec<(String, String)>, String> {
    let listed = git_line(
        root,
        &["for-each-ref", "--format=%(objectname) %(refname) %(symref)", PREFIX],
        None,
    )?;
    let mut all: Vec<(String, String)> = listed
        .lines()
        .filter_map(|line| {
            let mut words = line.splitn(3, ' ');
            let (object, full, target) = (words.next()?, words.next()?, words.next().unwrap_or(""));
            let object = if target.is_empty() {
                object.to_string()
            } else {
                format!("{}{}", SYMBOLIC, target)
            };
            Some((object, full.to_string()))
        })
        .collect();
    // git lists no symbolic ref whose target is missing, and writes through one: they are read from the files.
    for (full, target) in dangling(root)? {
        if !all.iter().any(|(_, other)| *other == full) {
            all.push((format!("{}{}", SYMBOLIC, target), full));
        }
    }
    Ok(all)
}

/// The most a loose ref file is read, and the deepest folder under `PREFIX` that is looked in.
const REF_FILE_MOST: u64 = 1024;
const REF_DEPTH_MOST: usize = 32;

/// Each symbolic ref under `PREFIX` as its loose file holds it, a file `ref: <target>` or a link, with its target:
/// git lists none whose target is missing. A packed ref is never symbolic. Only the git folder is read.
fn dangling(root: &str) -> Result<Vec<(String, String)>, String> {
    let common = git_line(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"], None)?;
    let top = Path::new(&common).join(PREFIX.trim_end_matches('/'));
    let mut found = Vec::new();
    let mut folders = vec![(top, PREFIX.to_string(), 0)];
    while let Some((folder, name, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            let full = format!("{}{}", name, file);
            let Ok(kind) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if kind.file_type().is_symlink() {
                found.push((full, "a link".to_string()));
            } else if kind.is_dir() && depth < REF_DEPTH_MOST {
                folders.push((path, format!("{}/", full), depth + 1));
            } else if kind.is_file() {
                let mut head = Vec::new();
                let read =
                    std::fs::File::open(&path).and_then(|opened| opened.take(REF_FILE_MOST).read_to_end(&mut head));
                if read.is_ok() {
                    if let Some(target) = String::from_utf8_lossy(&head).strip_prefix("ref: ") {
                        found.push((full, target.trim().to_string()));
                    }
                }
            }
        }
    }
    Ok(found)
}

/// Why one of `writes` is not as `wb` writes it where git takes it as a symbolic ref, which a write would go through.
fn symbolic_on_disk(root: &str, writes: &[String]) -> Option<String> {
    writes.iter().find_map(|full| {
        git_line(root, &["symbolic-ref", "-q", full], None).ok().map(|target| {
            format!(
                "{} is not as wb writes it: it is a symbolic ref, to {}",
                crate::issue::shown(full),
                crate::issue::shown(&target)
            )
        })
    })
}

/// Why a ref of `all` is not as `wb` writes it where it is symbolic, or names `full` as a symbolic ref does.
fn symbolic_fault(all: &[(String, String)], full: &str) -> Option<String> {
    let named = format!("{}{}", SYMBOLIC, full);
    all.iter().find_map(|(object, other)| {
        if other == full && object.starts_with(SYMBOLIC) {
            Some(format!(
                "{} is not as wb writes it: it is a symbolic ref, to {}",
                crate::issue::shown(full),
                crate::issue::shown(&object[SYMBOLIC.len()..])
            ))
        } else if *object == named {
            Some(format!(
                "{} is not as wb writes it: it is a symbolic ref, to {}",
                crate::issue::shown(other),
                crate::issue::shown(full)
            ))
        } else {
            None
        }
    })
}

/// Where the ref `full` would meet a ref of `all` as a folder, which git cannot hold, why.
fn folder_fault(all: &[(String, String)], full: &str) -> Option<String> {
    all.iter()
        .find(|(_, other)| other.starts_with(&format!("{}/", full)) || full.starts_with(&format!("{}/", other)))
        .map(|(_, other)| {
            format!(
                "{} meets {} as a folder, and git cannot hold both refs",
                crate::issue::shown(full),
                crate::issue::shown(other)
            )
        })
}

/// Checks that every commit the ref `full` reaches is as `wb` writes it: one line of commits, with no merge, each signed
/// by a key of `list` with `accept`. The commits, the tip first, or why the ref is not as `wb` writes it.
fn as_written(root: &str, full: &str, list: &crate::signers::List) -> Result<Vec<String>, String> {
    use crate::signers::Verdict;
    let not = |why: String| format!("{} is not as wb writes it: {}", full, why);
    let mut at = git_line(
        root,
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
        None,
    )
    .map_err(|_| not("it does not point at a commit".to_string()))?;
    let mut commits = Vec::new();
    for _ in 0..crate::stamps::MOST {
        let raw = crate::signers::git(root, &["cat-file", "commit", &at], None)?;
        let end = raw.windows(2).position(|pair| pair == b"\n\n").unwrap_or(raw.len());
        let parents: Vec<String> = String::from_utf8_lossy(&raw[..end])
            .lines()
            .filter_map(|line| line.strip_prefix("parent "))
            .map(str::to_string)
            .collect();
        if parents.len() > 1 {
            return Err(not(format!("the commit {} is a merge", at)));
        }
        match crate::signers::verify_commit(&raw, "accept", list) {
            Ok(Verdict::Good(_)) => {}
            Ok(Verdict::Unsigned) => return Err(not(format!("the commit {} is not signed", at))),
            Ok(_) => {
                return Err(not(format!(
                    "the commit {} is not signed by a key with the role accept in {} of {}",
                    at,
                    crate::signers::PATH,
                    list.on
                )))
            }
            Err(why) => {
                return Err(not(format!(
                    "the signature of the commit {} could not be checked: {}",
                    at, why
                )))
            }
        }
        commits.push(at.clone());
        match parents.into_iter().next() {
            None => return Ok(commits),
            Some(parent) => at = parent,
        }
    }
    Err(not(format!("it holds more than {} commits", crate::stamps::MOST)))
}

/// Reads the job of the hash ref `full`, checked as `wb` writes it, with its names among `all`.
fn held(root: &str, full: &str, all: &[(String, String)], list: &crate::signers::List) -> Result<Held, String> {
    if let Some(why) = symbolic_fault(all, full) {
        return Err(why);
    }
    let commits = as_written(root, full, list)?;
    let tip = commits[0].clone();
    let not = |why: String| format!("{} is not as wb writes it: {}", full, why);
    let job = read_job(root, &tip, full).map_err(not)?;
    let hash = full.strip_prefix(PREFIX).unwrap_or(full);
    if job.hash != hash {
        return Err(not(format!(
            "its {} holds the hash {}",
            FILE,
            crate::issue::shown(&job.hash)
        )));
    }
    let removed = match git(root, &["cat-file", "blob", &format!("{}:{}", tip, REMOVED)], None) {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).to_string()),
        Err(_) => None,
    };
    let mut names: Vec<String> = all
        .iter()
        .filter(|(object, other)| *object == tip && other != full)
        .filter_map(|(_, other)| other.strip_prefix(PREFIX))
        .filter(|name| !is_hash(name))
        .map(str::to_string)
        .collect();
    names.sort();
    Ok(Held {
        tip,
        job,
        removed,
        names,
    })
}

/// The job that `given` names: a name, a full hash, or a prefix of 7 hex digits or more that one job alone has. `Err`
/// says why there is none, or lists the jobs a prefix names.
fn find(root: &str, given: &str, list: &crate::signers::List) -> Result<Held, String> {
    let all = refs(root)?;
    let none = || {
        format!(
            "there is no job {}. wb status lists the jobs not planned",
            crate::issue::shown(given)
        )
    };
    let wanted = format!("{}{}", PREFIX, given);
    if let Some(why) = symbolic_fault(&all, &wanted).filter(|_| all.iter().any(|(_, full)| *full == wanted)) {
        return Err(why);
    }
    if let Some((object, _)) = all.iter().find(|(_, full)| *full == wanted) {
        if is_hash(given) {
            return held(root, &wanted, &all, list);
        }
        // A name: it points where the hash ref of its job points.
        let job =
            read_job(root, object, &wanted).map_err(|why| format!("{} is not as wb writes it: {}", wanted, why))?;
        let hash_ref = format!("{}{}", PREFIX, job.hash);
        if !is_hash(&job.hash) || !all.iter().any(|(other, full)| *full == hash_ref && other == object) {
            return Err(format!(
                "{} is not as wb writes it: it does not point where {} points",
                wanted,
                crate::issue::shown(&hash_ref)
            ));
        }
        return held(root, &hash_ref, &all, list);
    }
    if !is_hex(given) || given.len() < SHORTEST {
        return Err(none());
    }
    let matching: Vec<&str> = all
        .iter()
        .filter_map(|(_, full)| full.strip_prefix(PREFIX))
        .filter(|name| is_hash(name) && name.starts_with(given))
        .collect();
    match matching.as_slice() {
        [] => Err(none()),
        [one] => held(root, &format!("{}{}", PREFIX, one), &all, list),
        many => Err(format!(
            "{} is a prefix of {} jobs: {}. Give more of the hash",
            given,
            many.len(),
            many.iter()
                .map(|hash| hash.chars().take(SHOWN).collect::<String>())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// A job as `wb plan` reads it (#365): its hash, names, whether its text is kept, its source, level, who added it and
/// when, and whether it was taken out.
pub(crate) struct Info {
    pub hash: String,
    pub names: Vec<String>,
    pub kept: bool,
    pub source: String,
    pub level: String,
    pub by: String,
    pub time: String,
    pub removed: bool,
    /// Where `wb add --from` took it in (#365).
    pub from: Option<String>,
}

impl Info {
    /// How the job is shown: by its first name, else by its first 12 hex digits.
    pub fn shown(&self) -> String {
        match self.names.first() {
            Some(name) => crate::issue::shown(name),
            None => self.hash.chars().take(SHOWN).collect(),
        }
    }
}

fn info_of(held: Held) -> Info {
    Info {
        hash: held.job.hash,
        names: held.names,
        kept: held.job.kept,
        source: held.job.source,
        level: held.job.level,
        by: held.job.by,
        time: held.job.time,
        removed: held.removed.is_some(),
        from: held.job.from,
    }
}

/// A job as `wb status <hash>` shows it (#573): its whole hash, its first name, its source as `job.yml` holds it, and
/// its text where it is kept.
pub(crate) struct Shown {
    pub hash: String,
    pub name: Option<String>,
    pub source: String,
    pub text: Option<Vec<u8>>,
}

/// The job whose hash `given` is (#573), whole or a prefix of `SHORTEST` hex digits or more that one job alone has, as
/// git takes an abbreviated hash. A job is named here by its hash alone, never by a name of `--name`, and a job taken
/// out is no job. `Ok(None)` where no job has it; `Err` where a prefix fits two jobs or more (each named by its first
/// `SHOWN` hex digits), or a job's ref is not as `wb` writes it. The signatures are checked against `keys`.
pub(crate) fn by_hash(root: &str, given: &str, keys: &crate::signers::Keys) -> Result<Option<Shown>, String> {
    if !is_hex(given) || given.len() < SHORTEST {
        return Ok(None);
    }
    let all = refs(root)?;
    let fitting: Vec<String> = all
        .iter()
        .filter(|(object, _)| !object.starts_with(SYMBOLIC))
        .filter_map(|(_, full)| full.strip_prefix(PREFIX))
        .filter(|name| is_hash(name) && name.starts_with(given))
        .map(str::to_string)
        .collect();
    if fitting.is_empty() {
        return Ok(None);
    }
    let list = match keys {
        crate::signers::Keys::List(list) => list,
        crate::signers::Keys::Missing(why) | crate::signers::Keys::Fault(why) => {
            return Err(format!("no signature of a job can be checked: {}", why))
        }
    };
    let mut live = Vec::new();
    for hash in &fitting {
        let job = held(root, &format!("{}{}", PREFIX, hash), &all, list)?;
        if job.removed.is_none() {
            live.push(job);
        }
    }
    match live.len() {
        0 => Ok(None),
        1 => {
            let job = live.remove(0);
            let text = if job.job.kept {
                Some(git(
                    root,
                    &["cat-file", "blob", &format!("{}:{}", job.tip, TEXT)],
                    None,
                )?)
            } else {
                None
            };
            Ok(Some(Shown {
                hash: job.job.hash,
                name: job.names.first().cloned(),
                source: job.job.source,
                text,
            }))
        }
        many => Err(format!(
            "{} is a prefix of {} jobs: {}. Give more of the hash",
            given,
            many,
            live.iter()
                .map(|job| job.job.hash.chars().take(SHOWN).collect::<String>())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The job that `given` names, checked against `list` as `wb add` checks it: `Err` says why there is none.
pub(crate) fn lookup(root: &str, given: &str, list: &crate::signers::List) -> Result<Info, String> {
    find(root, given, list).map(info_of)
}

/// Every job that is not taken out, in the order the jobs were added. A ref that is not as `wb` writes it is refused.
pub(crate) fn live(root: &str, list: &crate::signers::List) -> Result<Vec<Info>, String> {
    let all = refs(root)?;
    let mut found = Vec::new();
    for (object, full) in &all {
        let name = full.strip_prefix(PREFIX).unwrap_or(full);
        if object.starts_with(SYMBOLIC) || !is_hash(name) {
            continue;
        }
        let job = held(root, full, &all, list)?;
        if job.removed.is_none() {
            found.push(info_of(job));
        }
    }
    found.sort_by(|a, b| (a.time.as_str(), a.hash.as_str()).cmp(&(b.time.as_str(), b.hash.as_str())));
    Ok(found)
}

/// The list of keys that every commit of a job is checked against, and the identity that signs a new one (#327).
struct Signing {
    list: crate::signers::List,
    identity: String,
}

/// What a commit of a job is, as `signers::signing_ready` says it.
const JOB_SIGNED: &str = "a commit of a job is signed by a key with the role accept";

/// The key a commit of a job is signed with, worked out before anything is read or written: git must sign with an SSH
/// key that `.watchbill/signers` of the default branch holds with `accept`. A list that is missing (#323) or cannot be
/// read is refused.
fn signing(root: &str) -> Result<Signing, String> {
    use crate::signers::{self, Keys};
    match signers::load(root) {
        keys @ Keys::Missing(_) => Err(signers::missing(&keys, "accept").unwrap_or_default()),
        Keys::Fault(why) => Err(format!("{}, so no commit of a job would count", why)),
        Keys::List(list) => {
            signers::signing_ready(root, JOB_SIGNED)?;
            let identity = signers::signer_for(root, &list, "accept")?;
            Ok(Signing { list, identity })
        }
    }
}

/// The words that say how a commit is signed.
fn signed_line(signing: &Signing) -> String {
    format!(
        "signed by {}, with the role accept in {}",
        crate::issue::shown(&signing.identity),
        crate::signers::PATH
    )
}

/// Makes the commit of `tree` after `parent`, signed, and checks it against the list it is signed for.
fn commit(root: &str, tree: &str, parent: Option<&str>, message: &str, signing: &Signing) -> Result<String, String> {
    let mut args = vec!["commit-tree", "-S", tree];
    if let Some(parent) = parent {
        args.push("-p");
        args.push(parent);
    }
    let args = crate::signers::signing_args(root, &args);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let made = git_line(root, &args, Some(message.as_bytes()))?;
    use crate::signers::Verdict;
    let raw = crate::signers::git(root, &["cat-file", "commit", &made], None)?;
    match crate::signers::verify_commit(&raw, "accept", &signing.list) {
        Ok(Verdict::Good(_)) => Ok(made),
        Ok(Verdict::Unsigned) => Err(format!("git made the commit {} unsigned", made)),
        Ok(_) => Err(format!(
            "the commit {} does not check against {} of {}",
            made,
            crate::signers::PATH,
            signing.list.on
        )),
        Err(why) => Err(format!(
            "the signature of the commit {} could not be checked: {}",
            made, why
        )),
    }
}

/// Writes a blob, and gives its hash.
fn blob(root: &str, bytes: &[u8]) -> Result<String, String> {
    git_line(root, &["hash-object", "-t", "blob", "-w", "--stdin"], Some(bytes))
}

/// The tree of a job: `job.yml` and, where it is kept, its text.
fn job_tree(root: &str, job: &Job) -> Result<String, String> {
    let mut entries = vec![format!(
        "100644 blob {}\t{}",
        blob(root, job_yml(job).as_bytes())?,
        FILE
    )];
    if job.kept {
        entries.push(format!("100644 blob {}\t{}", job.hash, TEXT));
    }
    crate::plan::mktree(root, &entries)
}

/// The marker commit after `tip`: its tree is the tip's, and `removed` that holds `marker`.
fn marker_commit(root: &str, tip: &str, marker: &str, message: &str, signing: &Signing) -> Result<String, String> {
    let mut top = crate::plan::entries(root, &format!("{}^{{tree}}", tip), &[REMOVED])?;
    top.push(format!("100644 blob {}\t{}", blob(root, marker.as_bytes())?, REMOVED));
    let tree = crate::plan::mktree(root, &top)?;
    commit(root, &tree, Some(tip), message, signing)
}

/// Runs one transaction of `update-ref`: all of its lines or none.
fn update_refs(root: &str, lines: &[String]) -> Result<(), String> {
    let input: String = lines.iter().map(|line| format!("{}\n", line)).collect();
    git(root, &["update-ref", "--no-deref", "--stdin"], Some(input.as_bytes())).map(|_| ())
}

/// The person's git identity, as `<name> <email>`.
fn person(root: &str) -> Result<String, String> {
    let value = |key: &str| -> Result<String, String> {
        let value = git_line(root, &["config", key], None).unwrap_or_default();
        let value = value.trim();
        if value.is_empty() {
            return Err(format!(
                "git has no {} for this repository. Set it with `git config {} <value>`",
                key, key
            ));
        }
        if value.chars().any(|c| c.is_control()) || value.contains(['<', '>']) {
            return Err(format!("the {} of git holds a control character, '<' or '>'", key));
        }
        Ok(value.to_string())
    };
    Ok(format!("{} <{}>", value("user.name")?, value("user.email")?))
}

/// The time now, as `wb` writes it. A false time is worse than none.
fn now() -> Result<String, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| crate::prompt::utc(time.as_secs()))
        .map_err(|_| "the clock of this machine reads before 1970 or cannot be read".to_string())
}

/// Reads at most `cap` bytes and one more.
fn read_capped(reader: &mut dyn Read, cap: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(cap + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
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

/// Says what `wb add` will write: the blob of the text, `job.yml`, the tree, the commit and the refs it makes. Its text is
/// always kept since #520.
fn say_add(out: &mut dyn Write, job: &Job, made: &[String], signing: &Signing) {
    let _ = writeln!(out, "It writes:");
    let _ = writeln!(out, "  the blob {} of the text", job.hash);
    let _ = writeln!(out, "  {}:", FILE);
    for line in job_yml(job).lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(out, "  a tree of {}, {}", FILE, TEXT);
    let _ = writeln!(out, "  a commit, the first of the job, {}", signed_line(signing));
    for full in made {
        let _ = writeln!(out, "  the ref {} made at it", full);
    }
}

/// What `wb add -n` (#422) says, a key and its value to a line: the job's name by its hash and by `--name`, its level,
/// what decided it, and whether the text is a job already, shown as `already`.
fn say_dry_run(out: &mut dyn Write, hash: &str, name: Option<&str>, level: &str, decided: &str, already: Option<&str>) {
    let _ = writeln!(out, "name: {}", hash);
    if let Some(name) = name {
        let _ = writeln!(out, "name: {}", crate::issue::shown(name));
    }
    let _ = writeln!(out, "level: {}", level);
    let _ = writeln!(out, "decided by: {}", decided);
    match already {
        Some(shown) => {
            let _ = writeln!(out, "already a job: yes, {}", shown);
        }
        None => {
            let _ = writeln!(out, "already a job: no");
        }
    }
}

/// What `--hash-only` and the key `jobs: hash_only` are now (#520): refused by name.
pub(crate) const HASH_ONLY_REFUSED: &str = "--hash-only is refused since 0.14.0, as is the key `jobs: hash_only` of the organisation's file: a job's text is always kept, and a text that must not be kept is written as a pointer job, a text that says where the text is kept";

/// A text taken in, as `wb add` and `wb plan -b` read it (#520): its bytes, its hash, its source, where `--from` took it
/// in its adapter and number, its level and what decided it, and who took it in.
pub(crate) struct Taken {
    pub bytes: Vec<u8>,
    pub hash: String,
    /// The `--source` given, or for `--from` its adapter and number; none where neither was given.
    pub source: Option<String>,
    /// The adapter and the number, where `--from` took the text in.
    pub from: Option<String>,
    pub level: String,
    /// What decided the level, as `-n` says it (#422).
    pub decided: String,
    pub by: String,
    /// The organisation's file, which ranks the levels.
    pub organisation: crate::confidentiality::Organisation,
}

/// What a text is taken in from: the text, `--source`, `--level` and `--hash-only`, as `run_add` read them.
pub(crate) struct Given<'a> {
    pub text: &'a Text,
    pub source: Option<&'a str>,
    pub level: Option<&'a str>,
    pub hash_only: bool,
}

/// Reads a text as `wb add` takes it in, said as `command`, in the repository at `root`, with a relative `-F` read from
/// `folder`, standard input `input` and the organisation's file at `organisation`: `--from` runs the pattern
/// `issue_text`, and the level is the organisation's, no higher than the repository's. `fault` is asked before any text
/// is read, so that a refusal of the caller's comes before a pattern runs. It writes nothing, and says the hash where
/// `quiet_hash` is false. `Err` is the status it ends with, said on `err`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn take(
    command: &str,
    root: &str,
    folder: &Path,
    organisation: &Path,
    given: &Given,
    fault: &dyn Fn() -> Option<String>,
    input: &mut dyn BufRead,
    quiet_hash: bool,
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
                let other = if command == ADD {
                    "Or pipe the text in: <the command that prints it> | wb add -F -"
                } else {
                    "Or give the text in a file: <the command that prints it> > <file>, then wb plan -b <plan> -F <file>"
                };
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
        Text::File(path) if path == "-" => match read_capped(input, cap) {
            Ok(bytes) => Some(bytes),
            Err(error) => return limit(err, &format!("standard input cannot be read: {}", error)),
        },
        Text::File(path) => match crate::bounded::read_following(&folder.join(path), cap) {
            Ok(bytes) => Some(bytes),
            Err(crate::bounded::Fault::TooBig(_)) => return limit(err, "the text is over 1 MiB"),
            Err(crate::bounded::Fault::NotPlain) => {
                return limit(
                    err,
                    &format!(
                        "{} is not a plain file, and only a plain file is read: a pipe is read with -F -",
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
    let (repository, from_file) = match crate::confidentiality::repository_level_given(Path::new(root), &found) {
        Ok(level) => level,
        Err(why) => return limit(err, &why),
    };
    // What decided the level, said by `-n` (#422): the --level given, else the repository's level.
    let decided = match given.level {
        Some(level) => format!("--level {}, given", level),
        None if from_file => format!(
            "confidentiality: {} of {}, the level of the repository",
            repository, place
        ),
        None => format!(
            "the most restrictive level of the organisation's file {}, `{}`, as {} has no confidentiality:",
            organisation.display(),
            repository,
            place
        ),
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
    let by = match person(root) {
        Ok(by) => by,
        Err(why) => return limit(err, &why),
    };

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
    if !quiet_hash {
        crate::refusal::inform(
            out,
            format_args!(
                "{}: the text is {} bytes, and its hash is {}.",
                command,
                bytes.len(),
                hash
            ),
        );
    }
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
        decided,
        by,
        organisation: found,
    })
}

/// Runs `wb add` in the repository at `root`, with a relative `-F` read from `folder`, and the organisation's file at
/// `organisation`. 0 the job is taken in or nothing changes; 1 refused; 2 not set up, or no adapter for `--from`.
pub fn add(
    root: &str,
    folder: &Path,
    organisation: &Path,
    add: &Add,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let limit =
        |err: &mut dyn Write, why: &str| crate::refusal::limit(err, ADD, format_args!("{}. Nothing written.", why));
    let given = Given {
        text: &add.text,
        source: add.source.as_deref(),
        level: add.level.as_deref(),
        hash_only: add.hash_only,
    };
    let name_fault = || add.name.as_ref().and_then(|name| name_fault(root, name));
    // `-n` says a key and its value to a line and nothing else: the hash is `name:`.
    let Taken {
        bytes,
        hash,
        source,
        from,
        level,
        decided,
        by,
        ..
    } = match take(
        ADD,
        root,
        folder,
        organisation,
        &given,
        &name_fault,
        input,
        add.dry_run,
        out,
        err,
    ) {
        Ok(taken) => taken,
        Err(code) => return code,
    };

    // Every commit of a job is signed, and every job read is checked against the list (#327): before anything else.
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, why.trim_end_matches('.')),
    };
    let all = match refs(root) {
        Ok(all) => all,
        Err(why) => return limit(err, &why),
    };
    let full = format!("{}{}", PREFIX, hash);
    // The same text again changes nothing; the text of a job taken out stays taken.
    if all.iter().any(|(_, other)| *other == full) {
        let there = match held(root, &full, &all, &signing.list) {
            Ok(there) => there,
            Err(why) => return limit(err, &why),
        };
        if there.removed.is_some() {
            return limit(
                err,
                &format!(
                    "the text is the job {}, which was taken out (commit {}), and its text stays taken",
                    there.shown(),
                    there.tip
                ),
            );
        }
        if let Some(name) = add.name.as_ref().filter(|name| !there.names.contains(name)) {
            return limit(
                err,
                &format!(
                    "the text is the job {} already, and --name {} is not given to it: a job keeps the name it was taken in under",
                    there.shown(),
                    crate::issue::shown(name)
                ),
            );
        }
        if add.dry_run {
            // The same text again changes nothing: the job there keeps its names and its level.
            say_dry_run(
                out,
                &hash,
                add.name.as_deref(),
                &there.job.level,
                &format!("the job {} that is there, taken in at that level", there.shown()),
                Some(&there.shown()),
            );
            return 0;
        }
        crate::refusal::inform(
            out,
            format_args!(
                "{}: the text is the job {} already. Nothing to do. Nothing written.",
                ADD,
                there.shown()
            ),
        );
        return 0;
    }
    // git cannot hold a ref and a folder of one name: the hash's ref and the name's, before anything is said or written.
    if let Some(why) = folder_fault(&all, &full) {
        return limit(err, &why);
    }
    let mut made = vec![full.clone()];
    if let Some(name) = &add.name {
        let named = format!("{}{}", PREFIX, name);
        if let Some(why) = symbolic_fault(&all, &named).filter(|_| all.iter().any(|(_, other)| *other == named)) {
            return limit(err, &why);
        }
        if let Some((object, _)) = all.iter().find(|(_, other)| *other == named) {
            let shown = crate::issue::shown(name);
            return limit(
                err,
                &format!(
                    "the name {} is taken: {} points at {}. wb add -e {} gives the job other text",
                    shown,
                    crate::issue::shown(&named),
                    crate::issue::shown(object),
                    shown
                ),
            );
        }
        if let Some(why) = folder_fault(&all, &named) {
            return limit(err, &why);
        }
        made.push(named);
    }
    if let Some(why) = symbolic_on_disk(root, &made) {
        return limit(err, &why);
    }
    let time = match now() {
        Ok(time) => time,
        Err(why) => return limit(err, &why),
    };
    let job = Job {
        hash: hash.clone(),
        kept: true,
        source: source.unwrap_or_else(|| "none".to_string()),
        level,
        by,
        time,
        replaces: None,
        from,
    };
    if add.dry_run {
        say_dry_run(out, &hash, add.name.as_deref(), &job.level, &decided, None);
        return 0;
    }
    say_add(out, &job, &made, &signing);

    crate::interrupt::writing();
    let failed =
        |err: &mut dyn Write, why: String| crate::refusal::limit(err, ADD, format_args!("{}. No ref is written.", why));
    match blob(root, &bytes) {
        Ok(written) if written == hash => {}
        Ok(written) => return failed(err, format!("git wrote the text as {}, not {}", written, hash)),
        Err(why) => return failed(err, why),
    }
    let mut message = format!("add {}\n", hash);
    if let Some(name) = &add.name {
        message.push_str(&format!("\nname {}\n", name));
    }
    let commit = match job_tree(root, &job).and_then(|tree| commit(root, &tree, None, &message, &signing)) {
        Ok(commit) => commit,
        Err(why) => return failed(err, why),
    };
    let lines: Vec<String> = made.iter().map(|full| format!("create {} {}", full, commit)).collect();
    if let Err(why) = update_refs(root, &lines) {
        return failed(err, why);
    }
    for full in &made {
        crate::refusal::inform(out, format_args!("Wrote {}: made at commit {}.", full, commit));
    }
    0
}

/// The file the text of a job is edited in: in the git folder, as git edits `COMMIT_EDITMSG`.
const EDITED: &str = "WB_JOB_EDIT";

/// `wb add -e <job>`: opens the job's text in the editor git would use. A changed text is a new job that takes the old
/// one's place: its names move to it, and the old is taken out by a marker that names the new.
pub fn edit(root: &str, given: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, EDIT, why);
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why.trim_end_matches('.'))),
    };
    let old = match find(root, given, &signing.list) {
        Ok(old) => old,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    if old.removed.is_some() {
        return limit(
            err,
            format!(
                "the job {} was taken out (commit {}). Nothing opened.",
                old.shown(),
                old.tip
            ),
        );
    }
    if !old.job.kept {
        return limit(
            err,
            format!(
                "the text of the job {} is not kept (--hash-only): there is no text to edit. Nothing opened.",
                old.shown()
            ),
        );
    }
    // A job of a plan whose work has started is not changed (#365): before the editor is opened.
    let in_plan = match crate::plan::holding(root, &old.job.hash) {
        Ok(in_plan) => in_plan,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    if let Some(plan) = &in_plan {
        match crate::plan::work_started(root, plan, crate::sessions::state_folder().as_deref()) {
            Ok(started) if started.is_empty() => {}
            Ok(started) => {
                return limit(
                    err,
                    format!(
                        "the job {} is in the plan {}, whose work has started: {}. A job of a plan is changed only before its work starts. Nothing opened.",
                        old.shown(),
                        crate::plan::shown(plan),
                        started.join("; ")
                    ),
                )
            }
            Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
        }
    }
    let before = match git(root, &["cat-file", "blob", &format!("{}:{}", old.tip, TEXT)], None) {
        Ok(before) => before,
        Err(why) => {
            return limit(
                err,
                format!("the text of the job cannot be read: {}. Nothing opened.", why),
            )
        }
    };
    let editor = match crate::plan::editor(root) {
        Ok(editor) => editor,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let folder = match git_line(root, &["rev-parse", "--absolute-git-dir"], None) {
        Ok(folder) => folder,
        Err(why) => return limit(err, format!("{}. Nothing opened.", why)),
    };
    let path = Path::new(&folder).join(EDITED);
    // It says first the file it makes, which it removes after.
    let _ = writeln!(
        out,
        "{}: makes {} with the text of the job {}, opens it in {}, and removes it after.",
        EDIT,
        crate::issue::shown(&path.display().to_string()),
        old.shown(),
        crate::issue::shown(&editor)
    );
    let _ = out.flush();
    // A file that is there is never written over: it may be another edit's, or one a stopped `wb add -e` left.
    let made = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| file.write_all(&before));
    if let Err(error) = made {
        return limit(
            err,
            format!(
                "{} cannot be made: {}. A wb add -e that was stopped leaves it: where no other wb add -e has it open, remove it. Nothing opened.",
                crate::issue::shown(&path.display().to_string()),
                error
            ),
        );
    }
    let ran = crate::plan::run_editor(root, &editor, &path);
    let after = crate::bounded::read_plain(&path, crate::bounded::TEXT_CAP);
    let _ = std::fs::remove_file(&path);
    if let Err(why) = ran {
        return limit(err, format!("{}. Nothing written.", why));
    }
    let after = match after {
        Ok(after) => after,
        Err(crate::bounded::Fault::TooBig(_)) => {
            return limit(err, "the text is over 1 MiB. Nothing written.".to_string())
        }
        Err(fault) => {
            return limit(
                err,
                format!("the text cannot be read after the editor: {}. Nothing written.", fault),
            )
        }
    };
    if after == before {
        crate::refusal::inform(
            out,
            format_args!(
                "{}: nothing changed in the text of the job {}. Nothing written.",
                EDIT,
                old.shown()
            ),
        );
        return 0;
    }
    if let Some(why) = text_fault(&after, crate::bounded::TEXT_CAP) {
        return limit(err, format!("{}. Nothing written.", why));
    }
    let hash = match git_line(root, &["hash-object", "-t", "blob", "--stdin"], Some(&after)) {
        Ok(hash) => hash,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let all = match refs(root) {
        Ok(all) => all,
        Err(why) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let full = format!("{}{}", PREFIX, hash);
    if let Some((object, _)) = all.iter().find(|(_, other)| *other == full) {
        return limit(
            err,
            format!(
                "the new text is the job {} already ({} points at {}), and a text is one job. Nothing written",
                &hash[..SHOWN.min(hash.len())],
                full,
                crate::issue::shown(object)
            ),
        );
    }
    if let Some(why) = folder_fault(&all, &full) {
        return limit(err, format!("{}. Nothing written.", why));
    }
    let (by, time) = match (person(root), now()) {
        (Ok(by), Ok(time)) => (by, time),
        (Err(why), _) | (_, Err(why)) => return limit(err, format!("{}. Nothing written.", why)),
    };
    let job = Job {
        hash: hash.clone(),
        kept: true,
        source: old.job.source.clone(),
        level: old.job.level.clone(),
        by: by.clone(),
        time: time.clone(),
        replaces: Some(old.job.hash.clone()),
        // The new text takes the old job's place, and keeps where it came from.
        from: old.job.from.clone(),
    };
    let marker = format!("by: {}\ntime: {}\nreplaced by: {}\n", by, time, hash);
    let old_full = format!("{}{}", PREFIX, old.job.hash);
    let mut writes = vec![full.clone(), old_full.clone()];
    writes.extend(old.names.iter().map(|name| format!("{}{}", PREFIX, name)));
    if let Some(why) = symbolic_on_disk(root, &writes) {
        return limit(err, format!("{}. Nothing written.", why));
    }
    let _ = writeln!(out, "It writes:");
    let _ = writeln!(out, "  the blob {} of the new text", hash);
    let _ = writeln!(out, "  {}:", FILE);
    for line in job_yml(&job).lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(out, "  a tree of {}, {}", FILE, TEXT);
    let _ = writeln!(out, "  a commit after {}, {}", old.tip, signed_line(&signing));
    let _ = writeln!(out, "  the ref {} made at it", full);
    for name in &old.names {
        let _ = writeln!(out, "  the ref {}{} moved to it from {}", PREFIX, name, old.tip);
    }
    let _ = writeln!(out, "  the marker {} of the job {}:", REMOVED, old.job.hash);
    for line in marker.lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(
        out,
        "  a commit after {} whose tree adds {}, {}",
        old.tip,
        REMOVED,
        signed_line(&signing)
    );
    let _ = writeln!(out, "  the ref {} moved to it from {}", old_full, old.tip);

    crate::interrupt::writing();
    let failed = |err: &mut dyn Write, why: String| {
        crate::refusal::limit(err, EDIT, format_args!("{}. No ref is written.", why))
    };
    match blob(root, &after) {
        Ok(written) if written == hash => {}
        Ok(written) => return failed(err, format!("git wrote the text as {}, not {}", written, hash)),
        Err(why) => return failed(err, why),
    }
    // The new job takes the old one's place in its plan, in the same order (#365): said, and made, before a ref moves.
    let new_info = Info {
        hash: hash.clone(),
        names: old.names.clone(),
        kept: true,
        source: job.source.clone(),
        level: job.level.clone(),
        by: job.by.clone(),
        time: job.time.clone(),
        removed: false,
        from: job.from.clone(),
    };
    let changed = match crate::plan::change_job(root, &old.job.hash, Some(&new_info), &signing.list, out) {
        Ok(changed) => changed,
        Err(why) => return failed(err, why),
    };
    let new = match job_tree(root, &job).and_then(|tree| {
        commit(
            root,
            &tree,
            Some(&old.tip),
            &format!("add -e {}\n\nreplaces {}\n", hash, old.job.hash),
            &signing,
        )
    }) {
        Ok(new) => new,
        Err(why) => return failed(err, why),
    };
    let removed = match marker_commit(
        root,
        &old.tip,
        &marker,
        &format!("rm {}\n\nreplaced by {}\n", old.job.hash, hash),
        &signing,
    ) {
        Ok(removed) => removed,
        Err(why) => return failed(err, why),
    };
    let mut lines = vec![format!("create {} {}", full, new)];
    for name in &old.names {
        lines.push(format!("update {}{} {} {}", PREFIX, name, new, old.tip));
    }
    lines.push(format!("update {} {} {}", old_full, removed, old.tip));
    if let Some(changed) = &changed {
        lines.push(changed.line.clone());
    }
    if let Err(why) = update_refs(root, &lines) {
        return failed(err, why);
    }
    crate::refusal::inform(out, format_args!("Wrote {}: made at commit {}.", full, new));
    for name in &old.names {
        crate::refusal::inform(out, format_args!("Wrote {}{}: moved to commit {}.", PREFIX, name, new));
    }
    crate::refusal::inform(out, format_args!("Wrote {}: moved to commit {}.", old_full, removed));
    if let Some(changed) = &changed {
        crate::refusal::inform(
            out,
            format_args!("Wrote {}: moved to commit {}.", changed.plan, changed.commit),
        );
    }
    0
}

/// `wb rm <job>`: the job taken out by a marker, a commit after its own whose tree adds `removed`, and every ref of it
/// moved there. Nothing is rewritten, and its name and its hash stay taken.
pub fn rm(root: &str, given: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let limit =
        |err: &mut dyn Write, why: String| crate::refusal::limit(err, RM, format_args!("{}. Nothing written.", why));
    let signing = match signing(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, why.trim_end_matches('.').to_string()),
    };
    let job = match find(root, given, &signing.list) {
        Ok(job) => job,
        Err(why) => return limit(err, why),
    };
    if job.removed.is_some() {
        return limit(
            err,
            format!("the job {} was taken out already (commit {})", job.shown(), job.tip),
        );
    }
    let (by, time) = match (person(root), now()) {
        (Ok(by), Ok(time)) => (by, time),
        (Err(why), _) | (_, Err(why)) => return limit(err, why),
    };
    let marker = format!("by: {}\ntime: {}\n", by, time);
    let mut moved = vec![format!("{}{}", PREFIX, job.job.hash)];
    moved.extend(job.names.iter().map(|name| format!("{}{}", PREFIX, name)));
    if let Some(why) = symbolic_on_disk(root, &moved) {
        return limit(err, why);
    }
    let _ = writeln!(out, "It writes:");
    let _ = writeln!(out, "  the marker {} of the job {}:", REMOVED, job.job.hash);
    for line in marker.lines() {
        let _ = writeln!(out, "    {}", line);
    }
    let _ = writeln!(out, "  a tree of what the job's commit holds, and {}", REMOVED);
    let _ = writeln!(out, "  a commit after {}, {}", job.tip, signed_line(&signing));
    for full in &moved {
        let _ = writeln!(out, "  the ref {} moved to it from that commit", full);
    }
    // A job of a plan is taken out of it too, by a signed commit on the plan's ref (#365), until the plan's work starts.
    let changed = match crate::plan::change_job(root, &job.job.hash, None, &signing.list, out) {
        Ok(changed) => changed,
        Err(why) => return limit(err, why),
    };
    crate::interrupt::writing();
    let removed = match marker_commit(root, &job.tip, &marker, &format!("rm {}\n", job.job.hash), &signing) {
        Ok(removed) => removed,
        Err(why) => return crate::refusal::limit(err, RM, format_args!("{}. No ref is written.", why)),
    };
    let mut lines: Vec<String> = moved
        .iter()
        .map(|full| format!("update {} {} {}", full, removed, job.tip))
        .collect();
    if let Some(changed) = &changed {
        lines.push(changed.line.clone());
    }
    if let Err(why) = update_refs(root, &lines) {
        return crate::refusal::limit(err, RM, format_args!("{}. No ref is written.", why));
    }
    for full in &moved {
        crate::refusal::inform(out, format_args!("Wrote {}: moved to commit {}.", full, removed));
    }
    if let Some(changed) = &changed {
        crate::refusal::inform(
            out,
            format_args!("Wrote {}: moved to commit {}.", changed.plan, changed.commit),
        );
    }
    0
}

/// The jobs in no plan, in the order they were added, for `wb status`; and each ref under `PREFIX` that could not be
/// read, as how it is shown, why, and its whole refname as git lists it (#378; the prefix where the refs cannot be listed). A job taken out is not listed, and neither is a job in a plan that is not removed
/// (#365). The signatures are checked against `keys`, the list `wb status` read once for the run (#565).
pub fn not_planned(root: &str, keys: &crate::signers::Keys) -> (Vec<Listed>, Vec<(String, String, String)>) {
    let all = match refs(root) {
        Ok(all) => all,
        Err(why) => return (Vec::new(), vec![(PREFIX.to_string(), why, PREFIX.to_string())]),
    };
    if all.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let list = match keys {
        crate::signers::Keys::List(list) => list,
        crate::signers::Keys::Missing(why) | crate::signers::Keys::Fault(why) => {
            let why = format!("no signature of a job can be checked: {}", why);
            let failed = all
                .iter()
                .map(|(_, full)| {
                    (
                        full.strip_prefix(PREFIX).unwrap_or(full).to_string(),
                        why.clone(),
                        full.clone(),
                    )
                })
                .collect();
            return (Vec::new(), failed);
        }
    };
    let mut listed = Vec::new();
    let mut failed = Vec::new();
    // A job in a plan that is not removed is planned (#365).
    let planned = crate::plan::planned_hashes(root);
    for (object, full) in &all {
        let name = full.strip_prefix(PREFIX).unwrap_or(full);
        // A symbolic ref, or a job one names, is not as `wb` writes it.
        if object.starts_with(SYMBOLIC) {
            if let Some(why) = symbolic_fault(&all, full) {
                failed.push((crate::issue::shown(name), why, full.clone()));
            }
            continue;
        }
        if is_hash(name) {
            match held(root, full, &all, list) {
                Ok(job) if job.removed.is_none() && !planned.contains(&job.job.hash) => listed.push(Listed {
                    shown: job.shown(),
                    source: crate::issue::shown(&job.job.source),
                    name: job.names.first().cloned(),
                    raw_source: job.job.source.clone(),
                    time: job.job.time.clone(),
                    hash: job.job.hash.clone(),
                }),
                Ok(_) => {}
                Err(why) => failed.push((name.chars().take(SHOWN).collect(), why, full.clone())),
            }
            continue;
        }
        // A name: it is read with its job, where it points where the hash of its job points.
        let fits = !is_hash(name)
            && read_job(root, object, full).is_ok_and(|job| {
                let hash_ref = format!("{}{}", PREFIX, job.hash);
                is_hash(&job.hash) && all.iter().any(|(other, there)| *there == hash_ref && other == object)
            });
        if !fits {
            failed.push((
                crate::issue::shown(name),
                format!("{} is not as wb writes it: it is not the name of a job", full),
                full.clone(),
            ));
        }
    }
    listed.sort_by(|a, b| (a.time.as_str(), a.hash.as_str()).cmp(&(b.time.as_str(), b.hash.as_str())));
    (listed, failed)
}
