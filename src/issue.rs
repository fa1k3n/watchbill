//! The plan's file and its acceptance (`docs/revision.md`, point 13): `.watchbill/plans/<plan>.yml`
//! read through the one loader and held to its form, and `wb accept <plan>`.

use crate::yamlfile::{load, Document, Part, Value, YamlError};
use std::fs;
use std::io::Write;
use std::path::Path;

/// Where the plans' files are, below the root of the repository (#362).
pub const FOLDER: &str = ".watchbill/plans";

/// Where the plans' files were before revision 0.13.0 (#362): a file there is refused by name, with the command
/// that moves it, and never read.
pub const OLD_FOLDER: &str = ".watchbill/issues";

/// What stands for the plan in the pattern `branch` of `watchbill.yml` (#362).
pub const PLAN_WORD: &str = "{plan}";

/// The pattern `branch` that `wb init` writes, and that holds where `watchbill.yml` has none (#362).
pub const DEFAULT_BRANCH: &str = "plan-{plan}";

/// The line of `.gitignore` that `wb init` and `wb upgrade` write (#404): a plan's file lives on the plan's ref, and one
/// left in the working tree by a view or by hand is not committed.
pub const IGNORED: &str = ".watchbill/plans/";

/// The path of the file of git's ignore rules, from the root.
pub const GITIGNORE: &str = ".gitignore";

/// Whether `.gitignore` at `root` lacks the line `IGNORED` (#404): `Ok(true)` where it must be added (no file, or no line
/// equal to it), `Ok(false)` where a line is it already, `Err` where `.gitignore` is there and is not a plain file, which
/// is never written through.
pub fn ignore_line_missing(root: &Path) -> Result<bool, String> {
    let path = root.join(GITIGNORE);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(format!("{} cannot be looked at: {}", GITIGNORE, error)),
        Ok(found) if !found.is_file() => Err(format!(
            "{} is not a plain file, so the line {} is not added to it",
            GITIGNORE, IGNORED
        )),
        Ok(_) => {
            let bytes = crate::bounded::read_plain(&path, 64 * 1024 * 1024)
                .map_err(|error| format!("{} cannot be read: {}", GITIGNORE, error))?;
            Ok(!bytes
                .split(|byte| *byte == b'\n')
                .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == IGNORED.as_bytes()))
        }
    }
}

/// Adds the line `IGNORED` at the end of `.gitignore` at `root`, after a line break where the file lacks one at its end,
/// or makes the file with that line alone where there is none (#404). No line that is there is changed.
pub fn add_ignore_line(root: &Path) -> Result<(), String> {
    let path = root.join(GITIGNORE);
    let failed = |error: std::io::Error| format!("{} could not be written: {}", GITIGNORE, error);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(failed)?;
            file.write_all(format!("{}\n", IGNORED).as_bytes()).map_err(failed)
        }
        Err(error) => Err(failed(error)),
        Ok(found) if !found.is_file() => Err(format!("{} is not a plain file", GITIGNORE)),
        Ok(_) => {
            let bytes = crate::bounded::read_plain(&path, 64 * 1024 * 1024)
                .map_err(|error| format!("{} cannot be read: {}", GITIGNORE, error))?;
            let before = if bytes.is_empty() || bytes.ends_with(b"\n") {
                ""
            } else {
                "\n"
            };
            let mut file = fs::OpenOptions::new().append(true).open(&path).map_err(failed)?;
            file.write_all(format!("{}{}\n", before, IGNORED).as_bytes())
                .map_err(failed)
        }
    }
}

/// The files of a plan, by their endings: the plan's file, its acceptance and the record of the work.
const ENDINGS: [&str; 3] = ["yml", "accepted", "finished"];

/// The files of the plan `plan` under `OLD_FOLDER` in the working tree at `root`, each as a path from the root: none
/// where there is none. A link or a folder of the name counts as there, and is not followed.
pub fn old_files(root: &Path, plan: &str) -> Vec<String> {
    if !is_name(plan) {
        return Vec::new();
    }
    ENDINGS
        .iter()
        .map(|ending| format!("{}/{}.{}", OLD_FOLDER, plan, ending))
        .filter(|path| fs::symlink_metadata(root.join(path)).is_ok())
        .collect()
}

/// Whether `path` is a file of a plan under `OLD_FOLDER` whose name is plain: `<plan>.<ending>`, `<plan>` a plan's name
/// and the ending one of `ENDINGS`. Only such a path is put in a command to paste (the review of #432).
pub fn plain_old_file(path: &str) -> bool {
    path.strip_prefix(OLD_FOLDER)
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(plan, ending)| is_name(plan) && ENDINGS.contains(&ending))
}

/// The command that moves a file of `OLD_FOLDER` to `FOLDER`, as a refusal and `wb upgrade` say it (#362). It is given
/// only for a path that `plain_old_file` holds.
pub fn move_command(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    format!("mkdir -p {} && git mv {} {}/{}", FOLDER, path, FOLDER, name)
}

/// Why the plan `plan` is refused where a file of it is under `OLD_FOLDER` (#362): each file is named, with the
/// command that moves it. None where there is none.
pub fn old_place(root: &Path, plan: &str) -> Option<String> {
    let found = old_files(root, plan);
    if found.is_empty() {
        return None;
    }
    let moves: Vec<String> = found.iter().map(|path| format!("`{}`", move_command(path))).collect();
    Some(format!(
        "the plan {} has {} under {}/, where plans were before revision 0.13.0; a plan is read only under {}/, and nothing is read or written for it until it is moved. Move {} with git: {}",
        plan,
        found.join(" and "),
        OLD_FOLDER,
        FOLDER,
        if found.len() == 1 { "it" } else { "them" },
        moves.join(", then ")
    ))
}

/// The keys of the file, in the order they stand. Each is needed but the last, `resources` (#388).
const KEYS: [&str; 10] = [
    "issue",
    "from",
    "requirements",
    "interface",
    "changes",
    "reads",
    "existing_tests_changed",
    "tests_in_source",
    "questions",
    "resources",
];

/// The keys of `reads`, in the order they stand.
const READS: [&str; 4] = ["tester", "coder", "reviewer", "fixer"];

/// The keys of a requirement, in the order they stand. The last, `guard`, may be left out.
const REQUIREMENT: [&str; 4] = ["id", "text", "source", "guard"];

/// One requirement of an issue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub id: String,
    pub text: String,
    pub source: String,
    pub guard: Option<String>,
}

/// A plan's file, held to its form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub issue: String,
    pub from: String,
    pub requirements: Vec<Requirement>,
    pub interface: String,
    pub changes: Vec<String>,
    /// The lists of `reads`, by the name of the role, in the order of the file.
    pub reads: Vec<(String, Vec<String>)>,
    pub existing_tests_changed: Vec<String>,
    /// The files of source in which a person accepted that the plan's tests sit (WB-VIEW-375): the freeze passes them.
    /// Empty where the file has none.
    pub tests_in_source: Vec<String>,
    pub questions: Vec<String>,
    /// The names of the resources the plan's jobs need (#388), in the file's order, each once. None where the file has
    /// no `resources`. `wb start` refuses a name the organisation's file does not name.
    pub resources: Vec<String>,
}

/// An issue is named by letters, digits, `.`, `_` and `-`, at most 64 of them, and not by a name that starts with `.`.
pub fn is_name(issue: &str) -> bool {
    !issue.is_empty()
        && issue.len() <= 64
        && !issue.starts_with('.')
        && issue.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Text of the file as `wb` shows what it did not make: a control character, U+2028, U+2029 and the bidi
/// controls (U+202A to U+202E, U+2066 to U+2069) are written escaped, and so is a backslash, so that one line
/// stays one line, text keeps its order, and an escape cannot be forged by writing it out.
pub fn shown(text: &str) -> String {
    let odd = |c: char| {
        c.is_control()
            || c == '\\'
            || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    text.chars()
        .map(|c| {
            if odd(c) {
                c.escape_default().to_string()
            } else {
                c.to_string()
            }
        })
        .collect()
}

fn fault(error: YamlError) -> String {
    error.to_string()
}

/// Holds the keys of a table to the list: none that is not known, each required one there, and the
/// ones that are there in the order of the list. `required` is how many of the list must be there.
/// The keys of the file that may be left out although a later key may not: a file written before them is read.
const OPTIONAL: [&str; 1] = ["tests_in_source"];

fn keys_of(document: &Document, place: &[Part], keys: &[&str], required: usize) -> Result<(), String> {
    let present = document.table(place).map_err(fault)?;
    let at = |name: &str| {
        let mut at = place.to_vec();
        at.push(Part::from(name));
        at
    };
    for key in &present {
        if !keys.contains(&key.as_str()) {
            let known = keys
                .iter()
                .map(|name| format!("`{}`", name))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(document
                .fail(
                    &at(key),
                    &format!("the key `{}` is not known here; the keys are: {}", key, known),
                    true,
                )
                .to_string());
        }
    }
    for key in keys[..required]
        .iter()
        .filter(|key| !(place.is_empty() && OPTIONAL.contains(key)))
    {
        if !present.iter().any(|found| found == key) {
            return Err(document
                .fail(place, &format!("the key `{}` is missing", key), false)
                .to_string());
        }
    }
    let wanted: Vec<&&str> = keys
        .iter()
        .filter(|key| present.iter().any(|found| found == **key))
        .collect();
    for (found, want) in present.iter().zip(wanted) {
        if found != *want {
            return Err(document
                .fail(
                    &at(found),
                    &format!("the key `{}` is out of order; `{}` comes before it", found, want),
                    true,
                )
                .to_string());
        }
    }
    Ok(())
}

/// What is wrong with a path of the file, if anything: it is relative to the root of the repository,
/// has no `..`, and names nothing under `.watchbill/`.
fn path_fault(path: &str) -> Option<&'static str> {
    if path.starts_with('/') {
        return Some("is absolute; a path is relative to the root of the repository");
    }
    if path.split('/').any(|part| part == "..") {
        return Some("holds `..`");
    }
    match path.split('/').find(|part| !part.is_empty() && *part != ".") {
        None => Some("names the root of the repository, not a file of the change"),
        Some(".watchbill") => Some("lies under .watchbill/, which a plan does not name"),
        _ => None,
    }
}

fn paths(document: &Document, place: &[Part]) -> Result<Vec<String>, String> {
    let list = document.texts(place, true).map_err(fault)?;
    for (index, path) in list.iter().enumerate() {
        if let Some(why) = path_fault(path) {
            let mut at = place.to_vec();
            at.push(Part::Index(index));
            return Err(document
                .fail(&at, &format!("the path '{}' {}", path, why), false)
                .to_string());
        }
    }
    Ok(list)
}

fn text(document: &Document, place: &[&str]) -> Result<String, String> {
    let place: Vec<Part> = place.iter().map(|name| Part::from(*name)).collect();
    document.text(&place).map_err(fault)
}

/// Reads a plan's file through the one loader and holds it to its form. The error names the first
/// fault, with the file and the line.
pub fn read(path: impl AsRef<Path>) -> Result<Issue, String> {
    let document = load(path).map_err(fault)?;
    issue_of(&document)
}

/// As `read`, for the bytes of a plan's file that is not in the working tree (#404), named `shown` in what is said.
pub fn read_text(shown: &str, bytes: &[u8]) -> Result<Issue, String> {
    read_bytes(Path::new(shown), bytes.to_vec()).map(|(issue, _)| issue)
}

/// As `read`, for the bytes of the file that were read already, with where each path of its lists stands.
fn read_bytes(path: &Path, bytes: Vec<u8>) -> Result<(Issue, Vec<Listed>), String> {
    let document = crate::yamlfile::load_bytes(path, bytes).map_err(fault)?;
    let issue = issue_of(&document)?;
    let mut listed = Vec::new();
    let lists = std::iter::once(("changes".to_string(), vec![Part::from("changes")], &issue.changes)).chain(
        issue.reads.iter().map(|(role, list)| {
            (
                format!("reads.{}", role),
                vec![Part::from("reads"), Part::from(role.as_str())],
                list,
            )
        }),
    );
    for (list, place, paths) in lists {
        for (index, path) in paths.iter().enumerate() {
            let mut at = place.clone();
            at.push(Part::Index(index));
            listed.push(Listed {
                list: list.clone(),
                path: path.clone(),
                line: document.line(&at).unwrap_or(0),
            });
        }
    }
    Ok((issue, listed))
}

/// Where a path of a list stands in the plan's file (#173): the list, `changes` or `reads.<role>`, the path as
/// the file writes it, and the line it is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub list: String,
    pub path: String,
    pub line: usize,
}

fn issue_of(document: &Document) -> Result<Issue, String> {
    keys_of(document, &[], &KEYS, KEYS.len() - 1)?;

    let issue = text(document, &["issue"])?;
    let from = text(document, &["from"])?;

    let items = match &document.root().value {
        Value::Table(entries) => match entries.iter().find(|(key, _)| key.text == "requirements") {
            Some((_, node)) => match &node.value {
                Value::List(items) => items.len(),
                _ => {
                    return Err(document
                        .fail(
                            &[Part::from("requirements")],
                            "a list of requirements is expected",
                            false,
                        )
                        .to_string())
                }
            },
            None => 0,
        },
        _ => 0,
    };
    let mut requirements: Vec<Requirement> = Vec::new();
    for index in 0..items {
        let place = [Part::from("requirements"), Part::Index(index)];
        keys_of(document, &place, &REQUIREMENT, 3)?;
        let field = |name: &str| {
            let mut at = place.to_vec();
            at.push(Part::from(name));
            at
        };
        let id = document.text(&field("id")).map_err(fault)?;
        if requirements.iter().any(|before| before.id == id) {
            return Err(document
                .fail(&field("id"), &format!("the requirement ID {} stands twice", id), false)
                .to_string());
        }
        let guard = if document.has(&field("guard")) {
            Some(document.text(&field("guard")).map_err(fault)?)
        } else {
            None
        };
        requirements.push(Requirement {
            id,
            text: document.text(&field("text")).map_err(fault)?,
            source: document.text(&field("source")).map_err(fault)?,
            guard,
        });
    }

    let interface = text(document, &["interface"])?;
    let changes = paths(document, &[Part::from("changes")])?;

    // A key of `reads` under a name a role had until 0.13.0 is not known, and is refused (#656).
    keys_of(document, &[Part::from("reads")], &READS, READS.len())?;
    let mut reads = Vec::new();
    for role in READS {
        reads.push((
            role.to_string(),
            paths(document, &[Part::from("reads"), Part::from(role)])?,
        ));
    }

    let existing_tests_changed = document
        .texts(&[Part::from("existing_tests_changed")], true)
        .map_err(fault)?;
    let tests_in_source = if document.has(&[Part::from("tests_in_source")]) {
        document.texts(&[Part::from("tests_in_source")], true).map_err(fault)?
    } else {
        Vec::new()
    };
    let questions = document.texts(&[Part::from("questions")], true).map_err(fault)?;
    let resources = resources(document)?;
    Ok(Issue {
        issue,
        from,
        requirements,
        interface,
        changes,
        reads,
        existing_tests_changed,
        tests_in_source,
        questions,
        resources,
    })
}

/// The plan's `resources` (#388): a list of names, maybe empty, each once and in the form of a name (WB-RES-36). None
/// where the key is not there.
fn resources(document: &Document) -> Result<Vec<String>, String> {
    let place = [Part::from("resources")];
    if !document.has(&place) {
        return Ok(Vec::new());
    }
    let names = document.texts(&place, true).map_err(fault)?;
    for (index, name) in names.iter().enumerate() {
        if let Some(why) = crate::confidentiality::name_fault(name) {
            return Err(document
                .fail(&[Part::from("resources"), Part::Index(index)], &why, false)
                .to_string());
        }
        if names[..index].contains(name) {
            return Err(document
                .fail(
                    &[Part::from("resources"), Part::Index(index)],
                    &format!(
                        "the resource `{}` is written twice in `resources`; each is written once",
                        shown(name)
                    ),
                    false,
                )
                .to_string());
        }
    }
    Ok(names)
}

/// The plan's file of `plan` where it lives (#404): `file.yml` of the tip of the plan's ref, read with no replace
/// object, no graft and no fetch, within `MAX_BYTES`. The commit of the tip and the bytes; `Ok(None)` where there is no
/// ref or its tip holds no file.
pub fn on_ref(root: &str, plan: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    let full = crate::stamps::full(plan);
    let Ok(tip) = crate::signers::git(
        root,
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
        None,
    ) else {
        return Ok(None);
    };
    let tip = String::from_utf8_lossy(&tip).trim().to_string();
    file_at(root, &tip).map(|found| found.map(|bytes| (tip, bytes)))
}

/// The plan's file that the commit `commit` of a plan's ref holds, within `MAX_BYTES`, or none.
pub fn file_at(root: &str, commit: &str) -> Result<Option<Vec<u8>>, String> {
    let entry = format!("{}:{}", commit, crate::stamps::FILE_ENTRY);
    blob_within(root, &entry).map_err(|why| match why {
        Within::Larger => format!(
            "the plan's file on {} is larger than 1 MiB, and a plan's file is not",
            crate::view::short(commit)
        ),
        Within::Failed(why) => why,
    })
}

/// Why `blob_within` read no blob.
pub enum Within {
    /// The blob is larger than `MAX_BYTES`, and was not read.
    Larger,
    /// git could not tell its size or read it.
    Failed(String),
}

/// The blob that `entry` (`<commit>:<path>`) names, read only after its size is seen to be within `MAX_BYTES`
/// (the review of #548): none where it names nothing or no blob, and `Within::Larger` where it is larger, unread.
pub fn blob_within(root: &str, entry: &str) -> Result<Option<Vec<u8>>, Within> {
    let Ok(kind) = crate::signers::git(root, &["cat-file", "-t", entry], None) else {
        return Ok(None);
    };
    if String::from_utf8_lossy(&kind).trim() != "blob" {
        return Ok(None);
    }
    let size = crate::signers::git(root, &["cat-file", "-s", entry], None).map_err(Within::Failed)?;
    if String::from_utf8_lossy(&size).trim().parse::<u64>().unwrap_or(u64::MAX) > MAX_BYTES {
        return Err(Within::Larger);
    }
    crate::signers::git(root, &["cat-file", "blob", entry], None)
        .map(Some)
        .map_err(Within::Failed)
}

/// The text of the newest acceptance of the plan's file `bytes` of `plan` (#404): the `sha256:`, `by:` and `time:` of
/// the message of a tag under `refs/tags/watchbill/accept/<plan>/`, which is named by them and whose SHA-256 is that of
/// `bytes`. Whether its signature and its commit hold is `signers::file_signed`'s.
pub fn accepted_on_ref(root: &str, plan: &str, bytes: &[u8]) -> Option<String> {
    newest_acceptance(root, plan, Some(&crate::manifest::hash_bytes(bytes)))
}

/// The tags under `refs/tags/watchbill/accept/<plan>/` that are no tag object, so hold no message and no signature (#404):
/// with no `.accepted` to name a tag, these are said, as unsigned, where no acceptance holds.
pub fn unsigned_acceptances(root: &str, plan: &str) -> Vec<String> {
    let prefix = format!("{}{}/", crate::signers::ACCEPT_TAGS, plan);
    let Ok(listed) = crate::signers::git(
        root,
        &["for-each-ref", "--format=%(objecttype) %(refname)", &prefix],
        None,
    ) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(kind, _)| *kind != "tag")
        .map(|(_, tag)| tag.to_string())
        .collect()
}

/// Whether a tag of an acceptance of the plan's file of `plan` is on one of `commits` and checks against `keys`
/// (WB-STATUS-441): its body is an acceptance that names the tag, and it is signed by a key of the list with the role
/// `accept`. Whether the file it accepts still stands is not asked here.
pub fn accepted_at(root: &str, plan: &str, keys: &crate::signers::Keys, commits: &[&str]) -> bool {
    let crate::signers::Keys::List(list) = keys else {
        return false;
    };
    let prefix = format!("{}{}/", crate::signers::ACCEPT_TAGS, plan);
    let Ok(listed) = crate::signers::git(
        root,
        &[
            "for-each-ref",
            "--format=%(objecttype) %(objectsize) %(refname)",
            &prefix,
        ],
        None,
    ) else {
        return false;
    };
    String::from_utf8_lossy(&listed).lines().any(|line| {
        let mut words = line.splitn(3, ' ');
        let (Some("tag"), Some(size), Some(tag)) = (words.next(), words.next(), words.next()) else {
            return false;
        };
        if !size.parse::<u64>().is_ok_and(|size| size <= crate::signers::TAG_CAP) {
            return false;
        }
        let Ok(raw) = crate::signers::git(root, &["cat-file", "tag", tag], None) else {
            return false;
        };
        let text = String::from_utf8_lossy(&raw);
        let head = text.split_once("\n\n").map_or("", |(head, _)| head);
        let header = |key: &str| {
            head.lines()
                .find_map(|line| line.strip_prefix(key).and_then(|rest| rest.strip_prefix(' ')))
        };
        header("type") == Some("commit")
            && header("object").is_some_and(|commit| commits.contains(&commit))
            && header("tag") == tag.strip_prefix("refs/tags/")
            && acceptance_in(&text, plan, tag).is_some()
            && matches!(
                crate::signers::verify(&raw, "accept", list),
                Ok(crate::signers::Verdict::Good(_))
            )
    })
}

/// The body of the acceptance of `plan` that the tag object `text` holds, its lines `sha256:`, `by:` and `time:`, or none
/// where they do not give the name of the tag, `tag`: it is no acceptance that `wb accept` made.
fn acceptance_in(text: &str, plan: &str, tag: &str) -> Option<String> {
    let line = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key).and_then(|rest| rest.strip_prefix(": ")))
    };
    let body = format!(
        "sha256: {}\nby: {}\ntime: {}\n",
        line("sha256")?,
        line("by")?,
        line("time")?
    );
    (crate::signers::tag_of(crate::signers::ACCEPT_TAGS, plan, body.as_bytes()) == tag).then_some(body)
}

/// The text of the newest acceptance of `plan` whose tag its body names, of the file whose SHA-256 is `hash` where one
/// is given, else of any file: an acceptance of a file edited since is said as void, not passed over.
///
/// The newest is the one whose tag is on the commit nearest the tip of the plan's ref, on its first-parent line: the ref
/// only grows, so that is the order of the records (#621). The `time:` line, of whole seconds, decides only between two
/// on one commit, and then the tag's name, so that the choice is the same on every run. A tag on no commit of that line,
/// or on an object that is not a commit, comes before every one that is. Where that line cannot be read, none is the
/// newest, so no acceptance counts until it can be read (the review of #621).
fn newest_acceptance(root: &str, plan: &str, hash: Option<&str>) -> Option<String> {
    let prefix = format!("{}{}/", crate::signers::ACCEPT_TAGS, plan);
    let listed = crate::signers::git(root, &["for-each-ref", "--format=%(refname)", &prefix], None).ok()?;
    // Each commit of the line, by how far it is from the first: the tip is the farthest. The `--` keeps git from
    // reading the name of the ref as a file of the working tree.
    let printed = crate::signers::git(
        root,
        &["rev-list", "--first-parent", &crate::stamps::full(plan), "--"],
        None,
    )
    .ok()?;
    let printed = String::from_utf8_lossy(&printed);
    let commits: Vec<&str> = printed.lines().collect();
    let place: std::collections::HashMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(from_tip, commit)| (*commit, commits.len() - from_tip))
        .collect();
    let mut found: Vec<(Option<usize>, String, String, String)> = String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|tag| {
            let raw = crate::signers::git(root, &["cat-file", "tag", tag], None).ok()?;
            let text = String::from_utf8_lossy(&raw).to_string();
            let body = acceptance_in(&text, plan, tag)?;
            if hash.is_some_and(|hash| body.lines().next() != Some(&format!("sha256: {}", hash))) {
                return None;
            }
            // The tag's commit, from the `object` and `type` lines of its header.
            let head = text.split_once("\n\n").map_or(text.as_str(), |(head, _)| head);
            let header = |key: &str| {
                head.lines()
                    .find_map(|line| line.strip_prefix(key).and_then(|rest| rest.strip_prefix(' ')))
            };
            let commit = header("object")
                .filter(|_| header("type") == Some("commit"))
                .and_then(|commit| place.get(commit).copied());
            Some((commit, crate::plan::accepted_time(&body), tag.to_string(), body))
        })
        .collect();
    found.sort();
    found.pop().map(|(_, _, _, body)| body)
}

/// The name the plan's file of `plan` is said by: its path in a planner's view, which is where a planner writes it
/// (#404); `wb` reads it from the plan's ref alone.
pub fn shown_on_ref(plan: &str) -> String {
    format!("{}/{}.yml", FOLDER, plan)
}

/// The plan's file of `plan` on its ref and the text of its newest acceptance there, where there is one (#404): of this
/// file or of one before it, so that a reader holds its SHA-256 and its tag to the file.
pub fn file_and_acceptance(root: &str, plan: &str) -> Option<(Vec<u8>, Option<String>)> {
    let (_, bytes) = on_ref(root, plan).ok().flatten()?;
    let body = newest_acceptance(root, plan, None);
    Some((bytes, body))
}

/// A folder on the way to the issue files that is a link, or is there and is not a folder: it is named,
/// and nothing is read or written through it.
pub(crate) fn way_fault(root: &Path) -> Option<String> {
    for name in [".watchbill", FOLDER] {
        match fs::symlink_metadata(root.join(name)) {
            Ok(found) if found.file_type().is_symlink() => {
                return Some(format!("{} is a link, and a link is never followed", name))
            }
            Ok(found) if !found.is_dir() => return Some(format!("{} is not a folder", name)),
            _ => {}
        }
    }
    None
}

/// Whether a plan's file is accepted: an acceptance's tag is on the plan's ref, the SHA-256 in it is that of the file
/// on the ref's tip (#404), and the tag checks against `.watchbill/signers` of the default branch (#235); with no list, never (#323).
/// Nothing else is looked at.
pub fn is_accepted(root: &Path, issue: &str) -> bool {
    if !is_name(issue) || way_fault(root).is_some() || old_place(root, issue).is_some() {
        return false;
    }
    let root = root.display().to_string();
    let Some((bytes, Some(text))) = file_and_acceptance(&root, issue) else {
        return false;
    };
    !matches!(
        crate::signers::file_signed(&root, &crate::signers::load(&root), issue, &bytes, &text),
        crate::signers::Signed::Void(_)
    )
}

/// Where a plan's file of `plan` is left off its plan's ref (#404): "in HEAD" where `HEAD` holds it, "in the working
/// tree" where only the working tree does, else none.
fn left_off_ref(root: &Path, plan: &str) -> Option<&'static str> {
    let path = shown_on_ref(plan);
    let root_text = root.display().to_string();
    if crate::signers::git(&root_text, &["cat-file", "-e", &format!("HEAD:{}", path)], None).is_ok() {
        return Some("in HEAD");
    }
    fs::symlink_metadata(root.join(&path))
        .is_ok()
        .then_some("in the working tree")
}

/// The roles that are given the plan's file in their prompts.
pub const ROLES: [&str; 4] = ["tester", "coder", "reviewer", "fixer"];

/// A plan's file that a prompt is made from: read, held to its form, and accepted as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub issue: Issue,
    /// The path from the root of the repository.
    pub path: String,
    /// The SHA-256 of the file as it was read.
    pub hash: String,
    /// Each path of `changes` and of `reads`, with its list and its line, in the order of the file.
    pub listed: Vec<Listed>,
    /// The `time:` of its acceptance, which a planner round after it voids (#290).
    pub accepted_time: String,
}

/// The most a plan's file may be: it is read whole, and a file larger than a plan needs is refused.
pub const MAX_BYTES: u64 = 1024 * 1024;

/// A character that a value in a prompt never holds: a control character (a line break and a tab
/// are let through where `block` is true, as in the interface), a line or paragraph separator, or a
/// bidirectional control (U+202A to U+202E, U+2066 to U+2069, among them the right-to-left override).
pub(crate) fn is_unsafe(c: char, block: bool) -> bool {
    if block && (c == '\n' || c == '\t') {
        return false;
    }
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// The plan's file for a prompt of a role (`wb prompt`, #76). `Ok(None)` when the issue has no file, so
/// a project goes on without one. When there is one it is used only if it is accepted as it is and
/// holds to its form; else the reason is the error, and no prompt is handed out.
pub fn for_prompt(root: &Path, issue: &str) -> Result<Option<Used>, String> {
    // A name that is not a plan's name (`a/b`, `..`) cannot be the name of an accepted file: `wb accept`
    // refuses it, and the files are looked for by name only. So there is no file to look for, and the
    // prompt goes on as for an issue with none. An issue that fills a pattern is refused by #72 on its own.
    if !is_name(issue) {
        return Ok(None);
    }
    if let Some(why) = way_fault(root) {
        return Err(format!("{}. No prompt is handed out.", why));
    }
    if let Some(why) = old_place(root, issue) {
        return Err(format!("{}. No prompt is handed out.", why));
    }
    // The plan's file lives on the plan's ref (#404), never in the working tree. It is read once: these bytes give the
    // hash, the form and the prompt, so what was checked is what is handed out.
    let shown = shown_on_ref(issue);
    let root_text = root.display().to_string();
    let bytes = match on_ref(&root_text, issue) {
        Ok(Some((_, bytes))) => bytes,
        Ok(None) => {
            // A plan's file left where it was before #404, in the working tree or committed on the branch, is not
            // read; nor is the role handed out as for a plan with none, so that it never runs without the plan.
            return match left_off_ref(root, issue) {
                Some(place) => Err(format!(
                    "the plan's file of {0} is not on {1}, and {2} is {3}: a plan's file is read from {1} alone. The next planner round, or `wb plan edit {0}`, writes it there. No prompt is handed out.",
                    self::shown(issue),
                    crate::stamps::full(issue),
                    shown,
                    place
                )),
                None => Ok(None),
            };
        }
        Err(why) => return Err(format!("{}. No prompt is handed out.", why)),
    };
    let hash = crate::manifest::hash_bytes(&bytes);
    let body = accepted_on_ref(&root_text, issue, &bytes);
    // The command that accepts it: `wb accept`, plan or not (#365).
    let accepting = "wb accept";
    let Some(body) = body else {
        // An acceptance of a file before this one: the file was written again on the ref after it (#404).
        let changed = if newest_acceptance(&root_text, issue, None).is_some() {
            ": it was changed after its acceptance"
        } else {
            ""
        };
        return Err(format!(
            "the plan's file {} is not accepted{}. To accept it, run `{} {}`. No prompt is handed out.",
            shown, changed, accepting, issue
        ));
    };
    let file = Path::new(&shown).to_path_buf();
    // The acceptance is its signed tag, which must check (#235); with no `.watchbill/signers` nothing counts (#323).
    // The tag names the jobs of the plan, so a job added, edited or taken out after the acceptance voids it (#365).
    let keys = crate::signers::load(&root_text);
    match crate::signers::file_signed(&root_text, &keys, issue, &bytes, &body) {
        crate::signers::Signed::Void(why) => {
            let add = crate::signers::step_to_add(&keys, "accept")
                .map(|step| format!(" {}.", step))
                .unwrap_or_default();
            // A job of the plan changed after the acceptance (#365): the planner reads the jobs again first.
            let again = if crate::plan::is_plan(&root_text, issue) && why.contains("after the acceptance") {
                format!(
                    " Run `wb start planner {}`, and run `wb accept {}` again.",
                    issue, issue
                )
            } else if why.contains("planned again after the acceptance") {
                // A planner round after the tag (WB-JOB-42): the person accepts the file again.
                format!(" Run `wb accept {}` again.", issue)
            } else {
                String::new()
            };
            return Err(format!(
                "the plan's file {} is not accepted: {}.{}{} No prompt is handed out.",
                shown, why, add, again
            ));
        }
        crate::signers::Signed::Good(_) => {}
    }
    let prefix = format!("{}/", root.display().to_string().trim_end_matches('/'));
    let (read, listed) =
        read_bytes(&file, bytes).map_err(|why| format!("{}. No prompt is handed out.", why.replace(&prefix, "")))?;
    if read.issue != issue {
        return Err(format!(
            "{} says the plan is {}, not {}. No prompt is handed out.",
            shown,
            self::shown(&read.issue),
            issue
        ));
    }
    if !read.questions.is_empty() {
        return Err(format!(
            "{} holds a question, and a file with one is not used. No prompt is handed out.",
            shown
        ));
    }
    // Every value that reaches a prompt is held to be plain text, and the field is named, never the character.
    let unsafe_in = |name: &str| {
        format!(
            "{}: `{}` holds a control character, a line or paragraph separator or a bidirectional control (such as the right-to-left override). No prompt is handed out.",
            shown, name
        )
    };
    if read.interface.chars().any(|c| is_unsafe(c, true)) {
        return Err(unsafe_in("interface"));
    }
    for (index, requirement) in read.requirements.iter().enumerate() {
        for (field, value) in [("id", &requirement.id), ("text", &requirement.text)] {
            if value.chars().any(|c| is_unsafe(c, false)) {
                return Err(unsafe_in(&format!("requirements[{}].{}", index, field)));
            }
        }
    }
    let lists = std::iter::once(("changes".to_string(), &read.changes))
        .chain(read.reads.iter().map(|(role, list)| (format!("reads.{}", role), list)));
    for (name, list) in lists {
        if list.iter().any(|path| path.chars().any(|c| is_unsafe(c, false))) {
            return Err(unsafe_in(&name));
        }
    }
    let accepted_time = crate::plan::accepted_time(&body);
    Ok(Some(Used {
        issue: read,
        path: shown,
        hash,
        listed,
        accepted_time,
    }))
}

/// The gate of a planner round after the acceptance (#290), for a command that hands out a prompt of the issue or
/// starts its session, after `for_prompt` found `used` accepted: a planner round started at or after the acceptance
/// voids it, as `wb status` reads it. The planner's stamps are read from the plan's ref (#236), for every issue, with or
/// without a plan, and never from a comment. `Err` with why, which names `wb accept`, where it is void or the ref
/// cannot be read.
pub fn planner_gate(root: &Path, issue: &str, used: &Used) -> Result<(), String> {
    let root_text = root.display().to_string();
    if !crate::plan::planned_again(&root_text, issue, &used.accepted_time)
        .map_err(|why| format!("{}. No prompt is handed out.", why))?
    {
        return Ok(());
    }
    Err(format!(
        "the plan's file {} is not accepted: a planner round started at or after its acceptance, so it was planned again after it. Run `wb accept {}` again. No prompt is handed out.",
        used.path, issue
    ))
}

impl Used {
    /// What `{requirements}` is filled with: each ID and its text, one to a line.
    pub fn requirements(&self) -> String {
        if self.issue.requirements.is_empty() {
            return "none: the plan's file holds no requirement".to_string();
        }
        let lines: Vec<String> = self
            .issue
            .requirements
            .iter()
            .map(|r| format!("- {}: {}", r.id, r.text))
            .collect();
        format!("\n{}", lines.join("\n"))
    }

    /// The two parts of a prompt the plan's file adds for a role: the interface, and what the role may
    /// change and read. It is put in as it is, and is never read for placeholders.
    pub fn text(&self, role: &str) -> String {
        let list = |paths: &[String]| -> String {
            if paths.is_empty() {
                return "- none\n".to_string();
            }
            paths.iter().map(|path| format!("- {}\n", path)).collect()
        };
        let reads = self
            .issue
            .reads
            .iter()
            .find(|(name, _)| name == role)
            .map(|(_, paths)| paths.as_slice())
            .unwrap_or(&[]);
        let interface = if self.issue.interface.ends_with('\n') {
            self.issue.interface.clone()
        } else {
            format!("{}\n", self.issue.interface)
        };
        format!(
            "## The interface\n\n{}\n## What you may change and read\n\nYou may change:\n\n{}\nYou may read, besides those:\n\n{}",
            interface,
            list(&self.issue.changes),
            list(reads)
        )
    }
}

/// One value of `git config`, or why there is none.
pub(crate) fn git_value(root: &str, key: &str) -> Result<String, String> {
    let none = || {
        format!(
            "git has no {} for this repository. Set it with `git config {} <value>`.",
            key, key
        )
    };
    let run = crate::detect::git_output(&["-C", root, "config", key], None)
        .ok_or_else(|| "git could not be run.".to_string())?;
    if !run.status.success() {
        return Err(none());
    }
    let value = String::from_utf8(run.stdout).map_err(|_| format!("the {} of git is not UTF-8 text.", key))?;
    let value = value.trim();
    if value.is_empty() {
        return Err(none());
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!("the {} of git holds a control character.", key));
    }
    if value.contains(['<', '>']) {
        return Err(format!(
            "the {} of git holds '<' or '>', and the line `by:` could not be read back one way.",
            key
        ));
    }
    Ok(value.to_string())
}

/// The roles whose lists are checked by `needs` (#125): they build and run the tests from their view. The
/// reviewer and the fixer read the diff, which the view holds.
const BUILDING: [&str; 2] = ["tester", "coder"];

/// The list `build_files` of `watchbill.yml` (#125), or `None` when it has none. Each is a file or a folder from
/// the root of the repository, not `/` at its start, with no `..`, and not the root.
pub(crate) fn build_files_of(settings: &Document) -> Result<Option<Vec<String>>, String> {
    paths_of(settings, "build_files")
}

/// The list `tests` of `watchbill.yml` (WB-VIEW-182, WB-VIEW-248), read as `build_files` is: each a file or a folder.
pub(crate) fn tests_of(settings: &Document) -> Result<Option<Vec<String>>, String> {
    paths_of(settings, "tests")
}

fn paths_of(settings: &Document, key: &str) -> Result<Option<Vec<String>>, String> {
    let place = [Part::from(key)];
    if !settings.has(&place) {
        return Ok(None);
    }
    let paths = settings.texts(&place, true).map_err(fault)?;
    for (index, path) in paths.iter().enumerate() {
        let parts = crate::starter::parts(path);
        if path.starts_with('/') || parts.is_empty() || parts.contains(&"..") {
            let at = [Part::from(key), Part::Index(index)];
            let why = format!("a path of `{}` is a file or a folder from the root of the repository, not `/` at its start, with no `..`, and not the root", key);
            return Err(settings.fail(&at, &why, false).to_string());
        }
    }
    Ok(Some(paths))
}

/// The pattern `needs` of `watchbill.yml` (#125), or `None` when it has none.
fn needs_of(settings: &Document) -> Result<Option<String>, String> {
    let place = [Part::from("needs")];
    if !settings.has(&place) {
        return Ok(None);
    }
    settings.text(&place).map(Some).map_err(fault)
}

/// Each path of `changes` that is a file of the build, with the path of `build_files` it meets: it is one,
/// lies under one, or is a folder that holds one.
fn build_hits<'a>(changes: &'a [String], build_files: &'a [String]) -> Vec<(&'a str, &'a str)> {
    changes
        .iter()
        .filter_map(|path| {
            build_files
                .iter()
                .find(|build| crate::starter::meet(path, build))
                .map(|build| (path.as_str(), build.as_str()))
        })
        .collect()
}

/// A path as `/bin/sh` reads one word: in single quotes, and a quote in it written `'\''`.
pub(crate) fn quoted(path: &str) -> String {
    format!("'{}'", path.replace('\'', "'\\''"))
}

/// A path that `needs` printed, as its parts from the root: `.` and empty parts left out, and `..` taken back
/// with the part before it, as `cc -MM` prints `src/../include/brake.h`. `None` for a path that is not below
/// the root: one that starts with `/`, or goes above the root.
fn worked_out(path: &str) -> Option<Vec<&str>> {
    if path.starts_with('/') {
        return None;
    }
    let mut found: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                found.pop()?;
            }
            _ => found.push(part),
        }
    }
    (!found.is_empty()).then_some(found)
}

/// What the check of `needs` found: how many files it was run for, and each path printed that is not in the
/// view of a role that sees the file, as the role, the file and the path.
struct Needs {
    run: usize,
    missing: Vec<(&'static str, String, String)>,
}

/// Runs `needs`, filled with each path of `changes` and of the tester's and the coder's `reads`, in the root of
/// the checkout (#125). A path it prints is in the view of a role when it is a path of `changes` or of that
/// role's `reads`, or lies under one. A command that ends with anything but 0 is refused with the file named.
fn check_needs(root: &str, pattern: &str, issue: &Issue) -> Result<Needs, String> {
    let reads_of = |role: &str| {
        issue
            .reads
            .iter()
            .find(|(name, _)| name == role)
            .map(|(_, list)| list.as_slice())
            .unwrap_or(&[])
    };
    let mut files: Vec<&String> = Vec::new();
    for path in issue
        .changes
        .iter()
        .chain(BUILDING.iter().flat_map(|role| reads_of(role)))
    {
        if !files.contains(&path) {
            files.push(path);
        }
    }
    let mut missing: Vec<(&'static str, String, String)> = Vec::new();
    for file in &files {
        let line = pattern.replace("{file}", &quoted(file));
        let printed =
            crate::starter::run(root, "needs", &line, None).map_err(|why| format!("{} for {}", why, shown(file)))?;
        let printed = String::from_utf8_lossy(&printed);
        for path in printed.lines().map(str::trim).filter(|line| !line.is_empty()) {
            for role in BUILDING {
                let list = reads_of(role);
                if !issue.changes.contains(file) && !list.contains(file) {
                    continue;
                }
                let held = worked_out(path).is_some_and(|path| {
                    issue.changes.iter().chain(list).any(|entry| {
                        let entry = crate::starter::parts(entry);
                        path.len() >= entry.len() && path[..entry.len()] == entry[..]
                    })
                });
                // The path is named as it is from the root, the way it goes in a list.
                let named = worked_out(path).map_or(path.to_string(), |parts| parts.join("/"));
                let miss = (role, file.to_string(), named);
                if !held && !missing.contains(&miss) {
                    missing.push(miss);
                }
            }
        }
    }
    Ok(Needs {
        run: files.len(),
        missing,
    })
}

/// The refusal of a plan's file of `issue` that holds `held` questions (#725): one line, with the command that moves
/// the plan on, by what the plan's ref holds, read as `wb answer --show` and `wb status` read it. A ref that is not as
/// `wb` writes it is refused with why, as `wb answer` refuses it (WB-BUILD-390). A question open asks for `wb answer`
/// (WB-TASK-263); else answers after the planner's last round ask for the planner to fold them in (WB-TASK-264); else
/// the planner is to plan again (WB-TASK-265). No question's text is printed. With `verbose` the names of the questions
/// it counts follow, one to a line after a tab, as `git status` lists files (WB-TASK-266).
fn questions_refused(name: &str, root: &str, issue: &str, held: usize, verbose: bool, err: &mut dyn Write) -> i32 {
    let counted = match crate::stamps::read(root, issue) {
        // Nothing on a ref that is not as `wb` writes it counts: why is said, as `wb answer` says it (WB-BUILD-390).
        Ok(ledger) if ledger.broken.is_some() => {
            let why = ledger.broken.unwrap_or_default();
            return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why));
        }
        Ok(ledger) if ledger.on_ref() => crate::starter::counted(&ledger.lines()),
        Ok(_) => Vec::new(),
        Err(why) => return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why)),
    };
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let open = crate::answer::open_names(issue, &counted);
    let (code, names) = if !open.is_empty() {
        let code = crate::refusal::limit(
            err,
            name,
            format_args!(
                "{0} has {1} question{2} open. Nothing written. Answer them with \"wb answer {0}\".",
                issue,
                open.len(),
                plural(open.len())
            ),
        );
        (code, open)
    } else if crate::answer::answers_after_planner(&counted) {
        let code = crate::refusal::limit(
            err,
            name,
            format_args!(
                "the answers of {0} are not folded in yet. Nothing written. Fold them in with \"wb start planner {0}\".",
                issue
            ),
        );
        (code, crate::answer::unfolded_names(issue, &counted))
    } else {
        let code = crate::refusal::limit(
            err,
            name,
            format_args!(
                "the plan's file of {0} holds {1} question{2} and none is open. Nothing written. Plan again with \"wb start planner {0}\".",
                issue,
                held,
                plural(held)
            ),
        );
        (code, Vec::new())
    };
    if verbose {
        for question in names {
            let _ = writeln!(err, "\t{}", question);
        }
    }
    code
}

/// The fault `why` of a file under `root` as a refusal says it: each path from the root, and no full stop at the end.
pub(crate) fn from_root(root: &str, why: &str) -> String {
    why.replace(&format!("{}/", root.trim_end_matches('/')), "")
        .trim_end_matches('.')
        .to_string()
}

/// The acceptance of the plan's file of `<plan>` (`wb accept`, #365) in the repository at `root`, with every line said
/// under the command `name`: 0 it is accepted,
/// 1 it is refused, 2 Watchbill is not set up here. The plan's file is read from the plan's ref, and the acceptance is a
/// signed tag on the commit of the ref that holds it (#404), said before it is made; nothing is written in the working
/// tree or committed. A word that is no plan is refused first (`plan::no_plan`, #818). With `commit`
/// the `[accepted]` notice is posted; without it (`--no-commit`) it is not. With `verbose` (`-v`) a refusal of a file with questions is followed by the names of the questions it counts (#725).
pub(crate) fn accept_as(
    name: &str,
    root: &str,
    issue: &str,
    commit: bool,
    verbose: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let base = Path::new(root);
    if let Some(why) = way_fault(base) {
        return crate::refusal::limit(err, name, format_args!("{}. Nothing read, nothing written.", why));
    }
    if crate::bounded::is_absent(&base.join(".watchbill").join("watchbill.yml")) {
        let _ = writeln!(
            err,
            "{}: .watchbill/watchbill.yml is not there. Watchbill is not set up in this repository.",
            name
        );
        return 2;
    }
    if let Err(why) = crate::starter::held(root) {
        return crate::refusal::limit(err, name, format_args!("{}. Nothing read, nothing written.", why));
    }
    if let Some(why) = old_place(base, issue) {
        return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why));
    }
    // A word that is no plan is refused before anything is said to be accepted (#818).
    if let Some(why) = crate::plan::no_plan(root, issue) {
        return crate::refusal::limit(err, name, format_args!("{}", why));
    }
    let _ = writeln!(
        out,
        "{}: accepting the plan's file of {}.",
        name,
        crate::plan::shown(issue)
    );
    let _ = out.flush();
    // The plan's file lives on the plan's ref (#404): it is read there, whichever branch is checked out.
    let shown = shown_on_ref(issue);
    let (tip, bytes) = match on_ref(root, issue) {
        Ok(Some(found)) => found,
        Ok(None) => {
            return crate::refusal::limit(
                err,
                name,
                format_args!(
                    "the plan's file of {} is not on {}: no planner round has written it. Nothing written.",
                    issue,
                    crate::stamps::full(issue)
                ),
            );
        }
        Err(why) => return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why)),
    };
    let hash = crate::manifest::hash_bytes(&bytes);
    let read = match read_bytes(Path::new(&shown), bytes.clone()) {
        Ok((read, _)) => read,
        Err(why) => return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why)),
    };
    if read.issue != issue {
        return crate::refusal::limit(
            err,
            name,
            format_args!(
                "{} says the plan is {}, not {}. Nothing written.",
                shown,
                self::shown(&read.issue),
                issue
            ),
        );
    }
    if !read.questions.is_empty() {
        return questions_refused(name, root, issue, read.questions.len(), verbose, err);
    }
    // `watchbill.yml`, through the one loader, for the files of the build and the pattern `needs` (#125).
    let settings = match crate::starter::settings(root) {
        Ok(document) => document,
        Err(why) => {
            return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", from_root(root, &why)));
        }
    };
    let (build_files, needs) =
        match build_files_of(&settings).and_then(|files| needs_of(&settings).map(|needs| (files, needs))) {
            Ok(both) => both,
            Err(why) => {
                return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", from_root(root, &why)));
            }
        };
    if let Some(build_files) = &build_files {
        let hits = build_hits(&read.changes, build_files);
        if !hits.is_empty() {
            let said: String = hits
                .iter()
                .map(|(path, build)| {
                    format!(
                        "\n  - {} (under `build_files` of watchbill.yml: {})",
                        self::shown(path),
                        self::shown(build)
                    )
                })
                .collect();
            return crate::refusal::limit(
                err,
                name,
                format_args!("`changes` of {} holds a file of the build, and a change never changes the build. Nothing written. Take each out of `changes`:{}", shown, said),
            );
        }
    }
    // An acceptance that holds for the file as it is now is not made twice (#404).
    if let Some(body) = accepted_on_ref(root, issue, &bytes) {
        if let crate::signers::Signed::Good(by) =
            crate::signers::file_signed(root, &crate::signers::load(root), issue, &bytes, &body)
        {
            return crate::refusal::limit(
                err,
                name,
                format_args!(
                    "the plan's file of {} is accepted already ({}). Nothing written.",
                    issue, by
                ),
            );
        }
    }
    // The acceptance is also a signed tag (#235): git must sign with an SSH key. Without `.watchbill/signers` on the
    // default branch nothing that needs a signature counts, so it is refused (#323).
    let keys = crate::signers::load(root);
    match &keys {
        crate::signers::Keys::Fault(why) => {
            return crate::refusal::limit(
                err,
                name,
                format_args!("{}, so no acceptance counts. Nothing written.", why),
            )
        }
        crate::signers::Keys::List(list) => {
            // Where the key is that of `watchbill.signingkey` it must hold `accept` in the list, and is refused before the
            // tag is made (#340); where it is git's, the tag is made and checked, as it was.
            if let Err(why) = crate::signers::accept_ready(root, crate::signers::ACCEPTANCE_SIGNED, list) {
                return crate::refusal::limit(
                    err,
                    name,
                    format_args!("{}. Nothing written.", why.trim_end_matches('.')),
                );
            }
        }
        crate::signers::Keys::Missing(_) => {
            let why = crate::signers::missing(&keys, "accept").unwrap_or_default();
            return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why));
        }
    }
    let identity =
        git_value(root, "user.name").and_then(|name| git_value(root, "user.email").map(|email| (name, email)));
    let (user, email) = match identity {
        Ok(identity) => identity,
        Err(why) => {
            return crate::refusal::limit(err, name, format_args!("{} Nothing written.", why));
        }
    };
    let seconds = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(since) => since.as_secs(),
        Err(_) => {
            return crate::refusal::limit(
                err,
                name,
                format_args!("the clock of this machine reads before 1970 or cannot be read. Nothing written."),
            );
        }
    };
    let body = format!(
        "sha256: {}\nby: {} <{}>\ntime: {}\n",
        hash,
        user,
        email,
        crate::prompt::utc(seconds)
    );

    // What each file needs to build is in the view of each role that sees it (#125), by the project's own command.
    match &needs {
        None => {
            let _ = writeln!(
                out,
                "{}: watchbill.yml has no `needs`, so the lists were not checked for what each file needs to build.",
                name
            );
        }
        Some(pattern) => match check_needs(root, pattern, &read) {
            Err(why) => {
                return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why));
            }
            Ok(Needs { run, missing }) if missing.is_empty() => {
                let files = if run == 1 {
                    "1 file".to_string()
                } else {
                    format!("{} files", run)
                };
                crate::refusal::inform(
                    out,
                    format_args!("{}: the lists were checked by `needs` of watchbill.yml, for {}: each file the tester and the coder see has what it needs to build.", name, files),
                );
            }
            Ok(Needs { missing, .. }) => {
                let said: String = missing
                    .iter()
                    .map(|(role, file, path)| {
                        format!("\n  - {}: {} needs {}", role, self::shown(file), self::shown(path))
                    })
                    .collect();
                return crate::refusal::limit(
                    err,
                    name,
                    format_args!("the lists of {} leave out files that are needed to build, by `needs` of watchbill.yml. Nothing written. Add each to `changes` or to the role's `reads`:{}", shown, said),
                );
            }
        },
    }
    if build_files.is_some() {
        let _ = writeln!(
            out,
            "{}: no path of `changes` is under `build_files` of watchbill.yml.",
            name
        );
    }

    // The file is the one that was read and held to its form: the ref has not moved since.
    if on_ref(root, issue).ok().flatten().map(|(now, _)| now).as_deref() != Some(tip.as_str()) {
        return crate::refusal::limit(
            err,
            name,
            format_args!(
                "{} moved while the plan's file was read. Nothing written.",
                crate::stamps::full(issue)
            ),
        );
    }
    // The acceptance is a signed tag on the commit of the plan's ref that holds the file (#235, #404); no file is
    // written and nothing is committed.
    let made = crate::signers::tag_of(crate::signers::ACCEPT_TAGS, issue, body.as_bytes());
    let message = crate::signers::file_message(issue, &body, &crate::plan::source_hashes(root, issue));
    if let Err(why) = crate::signers::make(root, &keys, name, &made, "commit", &tip, &message, out) {
        return crate::refusal::limit(err, name, format_args!("{}. Nothing written.", why));
    }
    crate::refusal::inform(out, format_args!("{}: the plan's file of {} is accepted.", name, issue));
    if !commit {
        // Said with `-q` too: with `--no-commit` nothing is pushed, and the person pushes the tag.
        let _ = writeln!(
            out,
            "{}: made the signed tag {}. --no-commit pushes nothing: push it with\n  git push origin {}",
            name, made, made
        );
        let _ = writeln!(
            out,
            "{}: no [accepted] notice is posted, as --no-commit was given.",
            name
        );
        return 0;
    }
    let pushed = push_tag(name, root, &made, out, err);
    // The commit of the acceptance, which the notice names (#240).
    notice(name, root, issue, &hash, &made, Some(&tip), &body, out, err);
    pushed
}

/// Pushes the signed tag `tag` that `wb accept` made to `origin`, the tag alone and with no force, as `wb start` pushes
/// its stamps (#708), and says it in one line: 0 where it was pushed or there is no remote at all, 1 where the push
/// failed. The line of a push that holds only confirms, and `-q` leaves it out; where the tag is not pushed, the command
/// that pushes it is said, with `-q` too. The tag stays made either way.
pub(crate) fn push_tag(name: &str, root: &str, tag: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match crate::stamps::push_refs(root, &[format!("{0}:{0}", tag)]) {
        crate::stamps::Pushed::Remote => {
            crate::refusal::inform(
                out,
                format_args!("{}: made the signed tag {}. Pushed it to origin.", name, tag),
            );
            0
        }
        crate::stamps::Pushed::Local => {
            let _ = writeln!(
                out,
                "{}: made the signed tag {}. There is no remote: once origin is set up, push it with\n  git push origin {}",
                name, tag, tag
            );
            0
        }
        crate::stamps::Pushed::Lost(why) | crate::stamps::Pushed::Failed(why) => {
            let _ = writeln!(out, "{}: made the signed tag {}.", name, tag);
            crate::refusal::limit(
                err,
                name,
                format_args!(
                    "the signed tag {} is not pushed to origin: {}. The acceptance holds: push it with\n  git push origin {}",
                    tag, why, tag
                ),
            )
        }
    }
}

/// Posts the `[accepted]` notice of a signed acceptance that is committed (#235), by `issue_comment` of `watchbill.yml`,
/// after it is said on `out`. It is a copy, posted out and never read back: a post that fails is said on `err`, and the
/// acceptance holds all the same.
fn notice(
    name: &str,
    root: &str,
    issue: &str,
    hash: &str,
    tag: &str,
    commit: Option<&str>,
    body: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) {
    // A plan posts nothing to the tracker (#365): the acceptance is its signed tag, and `wb status` says it. Nothing is
    // said of the notice not posted (#708).
    if crate::plan::posts_nothing(root, issue) {
        return;
    }
    let line = match crate::prompt::pattern_of(root, "issue_comment") {
        Ok(Some(line)) => line,
        // No tracker is set up: nothing is said of the notice not posted (#708).
        Ok(None) => return,
        Err(why) => {
            let _ = writeln!(
                err,
                "{}: no [accepted] notice is posted: {}. The acceptance holds.",
                name, why
            );
            return;
        }
    };
    if !crate::prompt::is_plain_name(issue) {
        let _ = writeln!(err, "{}: no [accepted] notice is posted: {} is not a plain name that fills `issue_comment`. The acceptance holds.", name, shown(issue));
        return;
    }
    let value = |key: &str| {
        body.lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap_or("")
            .to_string()
    };
    // The commit is named where it can be: a line with no hash is never posted.
    let mut comment = format!(
        "[accepted] {}\nsha256: {}\ntag: {}\nby: {}\ntime: {}\n",
        issue,
        hash,
        tag,
        value("by: "),
        value("time: ")
    );
    if let Some(commit) = commit {
        comment.push_str(&format!("commit: {}\n", commit));
    }
    let _ = write!(
        out,
        "{}: will post on issue {}, by `issue_comment` of watchbill.yml:\n{}",
        name, issue, comment
    );
    let _ = out.flush();
    match crate::starter::run(
        root,
        "issue_comment",
        &line.replace("{issue}", &crate::plan::branch_word(root, issue)),
        Some(comment.as_bytes()),
    ) {
        Ok(said) => {
            let _ = out.write_all(&said);
        }
        Err(why) => {
            let _ = writeln!(err, "{}: the [accepted] notice was not posted: {}. The acceptance holds: the notice is a copy, and wb never reads it back.", name, why);
        }
    }
}

/// The branch the checkout is on, or none when it is detached or git could not be run.
pub(crate) fn current_branch(root: &str) -> Option<String> {
    let run = crate::detect::git_output(&["-C", root, "symbolic-ref", "--short", "-q", "HEAD"], None)?;
    if !run.status.success() {
        return None;
    }
    let name = String::from_utf8(run.stdout).ok()?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// What must hold before the acceptance is written, when it is to be committed (#157): the checkout is on
/// the branch of the plan, by the pattern `branch`, and the plan's file is committed in `HEAD` and the
/// same in the working tree.
pub(crate) fn ready_to_commit(root: &str, issue: &str) -> Result<(), NotReady> {
    let pattern = crate::prompt::pattern_of(root, "branch")
        .map_err(|why| NotReady::Fault(why.to_string().replace(&format!("{}/", root.trim_end_matches('/')), "")))?
        .filter(|pattern| pattern.contains(PLAN_WORD))
        .ok_or_else(|| {
            NotReady::Fault(
                "watchbill.yml has no pattern `branch` with {plan}, so the branch of the plan is not known."
                    .to_string(),
            )
        })?;
    let word = crate::plan::branch_word(root, issue);
    let expected = pattern.replace(PLAN_WORD, &word);
    match current_branch(root) {
        Some(branch) if crate::status::is_of(&pattern, &word, &branch) => {}
        Some(branch) => {
            return Err(NotReady::Guard(format!(
                "the checkout is on the branch {}, not on the branch of the plan, {} (the pattern `branch`: {}). Switch to it first.",
                shown(&branch),
                expected,
                pattern
            )))
        }
        None => {
            return Err(NotReady::Guard(format!(
                "the checkout is on no branch, not on the branch of the plan, {} (the pattern `branch`: {}). Switch to it first.",
                expected, pattern
            )))
        }
    }
    Ok(())
}

/// Why `wb accept` of the work or `wb plan edit` cannot go on in this checkout: a fault, where it cannot be done here at
/// all, or a guard, where the checkout is not on the plan's branch. Both are refused as a limit since #404.
pub(crate) enum NotReady {
    Fault(String),
    Guard(String),
}

/// Refuses the key `breakdown` of `watchbill.yml` by name (#116). Until revision 0.0.8, `breakdown: none`
/// let a project hand out roles with no plan's file (#97). Since then a role is handed out without one,
/// and nothing reads the key. The line is named, with the words to remove it. `wb check` and `wb prompt`
/// both judge `watchbill.yml` with this and no other.
pub fn no_breakdown(document: &Document) -> Result<(), String> {
    let place = [Part::from("breakdown")];
    if !document.has(&place) {
        return Ok(());
    }
    // The line as it is written, where it is one plain text, so that the person finds it.
    let line = match document.text(&place) {
        Ok(value) if !value.is_empty() && !value.chars().any(|c| c.is_control() || c == '`') => {
            format!(" `breakdown: {}`", value)
        }
        _ => String::new(),
    };
    let why = format!(
        "the key `breakdown` is no longer read: since revision 0.0.8 a role is handed out with no plan's file, and a file that is there must be accepted and committed. Remove the line{}.",
        line
    );
    Err(document.fail(&place, &why, true).to_string())
}
