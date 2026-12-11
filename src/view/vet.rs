//! The checks of what a commit of the view changes: its paths, names, modes and the lists of the plan.

use super::git::git;
use super::shared::short;
use crate::starter::parts;
use std::fs;
use std::path::{Path, PathBuf};

/// One change of a commit, as `diff-tree --raw` gives it.
pub(super) struct Change {
    pub(super) mode: String,
    pub(super) object: String,
    pub(super) path: String,
}

/// What a commit of the view changes, against its parent.
pub(super) fn changes_of(store: &Path, parent: &str, commit: &str) -> Result<Vec<Change>, String> {
    let raw = git(
        store,
        &["diff-tree", "-r", "-z", "--no-renames", "--raw", parent, commit],
        &[],
        None,
    )?;
    let mut found = Vec::new();
    let mut fields = raw.split(|byte| *byte == 0).filter(|field| !field.is_empty());
    while let (Some(head), Some(path)) = (fields.next(), fields.next()) {
        let head = String::from_utf8_lossy(head);
        let words: Vec<&str> = head.trim_start_matches(':').split(' ').collect();
        let [_, mode, _, object, _] = words.as_slice() else {
            return Err(format!("git said a change of {} in a form not known: {}", commit, head));
        };
        let path = String::from_utf8(path.to_vec())
            .map_err(|_| format!("a path of the commit {} is not UTF-8 text", commit))?;
        found.push(Change {
            mode: mode.to_string(),
            object: object.to_string(),
            path,
        });
    }
    Ok(found)
}

/// Characters HFS+ ignores in a name, so that `.g<one of them>it` is `.git` there (git's `is_hfs_dotgit`).
fn hfs_ignorable(c: char) -> bool {
    matches!(c, '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{206a}'..='\u{206f}' | '\u{feff}')
}

/// What follows a name NTFS reads as the name: nothing, dots and spaces, and then nothing or a stream (`:`).
fn ntfs_tail(rest: &str) -> bool {
    let rest = rest.trim_start_matches([' ', '.']);
    rest.is_empty() || rest.starts_with(':')
}

/// Whether `lower` (in lower case) is the NTFS short name of a file called `.<dot>`, as git's
/// `is_ntfs_dot_generic` has it: the first 6 letters of `dot` and `~1` to `~4`, or the fall-back name, 8
/// characters with the first of `prefix` (6 letters), a `~` and digits, which NTFS gives when the short names
/// of the first kind are taken.
fn ntfs_short(lower: &str, dot: &str, prefix: &str) -> bool {
    let bytes = lower.as_bytes();
    if lower.len() >= 8
        && dot.len() >= 6
        && lower.is_char_boundary(6)
        && lower[..6] == dot[..6]
        && bytes[6] == b'~'
        && (b'1'..=b'4').contains(&bytes[7])
    {
        return lower.is_char_boundary(8) && ntfs_tail(&lower[8..]);
    }
    let prefix = prefix.as_bytes();
    let mut tilde = false;
    let mut at = 0;
    while at < 8 {
        let Some(&c) = bytes.get(at) else { return false };
        if tilde {
            if !c.is_ascii_digit() {
                return false;
            }
        } else if c == b'~' {
            at += 1;
            if !matches!(bytes.get(at), Some(b'1'..=b'9')) {
                return false;
            }
            tilde = true;
        } else if at >= 6 || c != prefix[at] {
            return false;
        }
        at += 1;
    }
    ntfs_tail(&lower[8..])
}

/// Whether `name` is `.<dot>` in a form git refuses: in any case, with the characters HFS+ ignores, as NTFS has
/// it (trailing dots and spaces, a stream after a colon), or as its short name. `short` is the prefix of the
/// fall-back short names, or none where only the name itself counts.
fn is_dot(name: &str, dot: &str, short: Option<&str>) -> bool {
    let plain: String = name
        .chars()
        .filter(|c| !hfs_ignorable(*c))
        .collect::<String>()
        .to_ascii_lowercase();
    if plain.strip_prefix('.') == Some(dot) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if lower
        .strip_prefix('.')
        .and_then(|rest| rest.strip_prefix(dot))
        .is_some_and(ntfs_tail)
    {
        return true;
    }
    short.is_some_and(|prefix| ntfs_short(&lower, dot, prefix))
}

/// Why git does not take `path` as it is in a commit, if it does not: the rule of git's own `verify_path`, as it
/// is when `core.protectNTFS` and `core.protectHFS` are on, which `wb` holds for every checkout. An empty part,
/// `.` and `..`; a part `.git` in any case, or in a form HFS+ or NTFS reads as it; and `.gitmodules` as a link
/// (`mode` is that of the entry). The backslash separates parts, as it does for NTFS.
pub fn refused_by_git(path: &str, mode: &str) -> Option<String> {
    for part in path.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            return Some("it has an empty part, `.` or `..`".to_string());
        }
        if is_dot(part, "git", None) || part.to_ascii_lowercase().strip_prefix("git~1").is_some_and(ntfs_tail) {
            return Some("it has a part .git".to_string());
        }
        if mode == "120000" && is_dot(part, "gitmodules", Some("gi7eba")) {
            return Some("it is a link named .gitmodules".to_string());
        }
    }
    None
}

/// What an entry of `changes` covers: its parts, and whether it is a folder (every path below it) or a file
/// (that path only).
pub struct Covered {
    pub(super) parts: Vec<String>,
    pub(super) folder: bool,
}

/// Reads the entries of `changes` as the checkout's `head` has them (the trusted side, never the view): `head` is
/// asked first. An entry that is a folder there is a folder; a file (or a link, or a submodule) there is a file,
/// also when it is written with a `/`. For an entry that is not there, the `/` at its end decides: with it a
/// folder, without it a file.
pub fn covered(root: &str, head: &str, changes: &[String]) -> Result<Vec<Covered>, String> {
    let mut found = Vec::new();
    for entry in changes {
        let names: Vec<String> = parts(entry).into_iter().map(str::to_string).collect();
        if names.is_empty() {
            continue;
        }
        let wanted = names.join("/");
        let args = ["ls-tree", "-z", "--full-tree", head, "--", wanted.as_str()];
        let listed = git(
            Path::new(root),
            &args,
            &[("GIT_LITERAL_PATHSPECS", Path::new("1"))],
            None,
        )?;
        let text = String::from_utf8_lossy(&listed);
        let there = text.split('\0').find_map(|line| {
            line.split_once('\t')
                .filter(|(_, path)| *path == wanted)
                .map(|(meta, _)| meta.split(' ').nth(1) == Some("tree"))
        });
        found.push(Covered {
            parts: names,
            folder: there.unwrap_or_else(|| entry.ends_with('/')),
        });
    }
    Ok(found)
}

/// What is wrong with the raw bytes of a tree, if anything: an entry in a mode git does not write (`100664` is
/// rewritten as `100644`), an empty name or one with a `/`, a name twice, or entries not in the order git sorts
/// them (by name, a folder as if its name ended with `/`). Such a tree is not the one git would write from its
/// entries. `width` is the length of an object's name in bytes.
fn tree_fault(bytes: &[u8], width: usize) -> Option<String> {
    let mut names: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    let mut last: Option<Vec<u8>> = None;
    let mut rest = bytes;
    while !rest.is_empty() {
        let Some(space) = rest.iter().position(|byte| *byte == b' ') else {
            return Some("an entry is cut short".to_string());
        };
        let (mode, after) = (&rest[..space], &rest[space + 1..]);
        let Some(nul) = after.iter().position(|byte| *byte == 0) else {
            return Some("an entry is cut short".to_string());
        };
        let (name, after) = (&after[..nul], &after[nul + 1..]);
        if after.len() < width {
            return Some("an entry is cut short".to_string());
        }
        rest = &after[width..];
        let folder = mode == b"40000";
        if ![&b"100644"[..], b"100755", b"120000", b"40000", b"160000"].contains(&mode) {
            return Some(format!(
                "the mode {} of {} is one git rewrites",
                String::from_utf8_lossy(mode),
                crate::issue::shown(&String::from_utf8_lossy(name))
            ));
        }
        if name.is_empty() || name.contains(&b'/') {
            return Some(format!(
                "{} is not a name of a tree's entry",
                crate::issue::shown(&String::from_utf8_lossy(name))
            ));
        }
        if !names.insert(name.to_vec()) {
            return Some(format!(
                "the name {} is there twice",
                crate::issue::shown(&String::from_utf8_lossy(name))
            ));
        }
        let mut key = name.to_vec();
        key.push(if folder { b'/' } else { 0 });
        if last.as_ref().is_some_and(|before| *before >= key) {
            return Some(format!(
                "{} is not in the order git sorts the entries",
                crate::issue::shown(&String::from_utf8_lossy(name))
            ));
        }
        last = Some(key);
    }
    None
}

/// Why the trees that `commit` of the view brings, against `parent`, are not in the form git writes, if they are
/// not (see `tree_fault`). The trees are read through `wb`'s own store, never with the view's settings. Without
/// it the commit `wb` puts together from the changes would not be the one the session made, and `diff-tree`
/// does not always show it.
pub(super) fn not_standard(store: &Path, parent: &str, commit: &str) -> Result<Option<String>, String> {
    let listed = git(
        store,
        &["rev-list", "--objects", commit, &format!("^{}", parent)],
        &[],
        None,
    )?;
    let names: Vec<u8> = String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|line| line.split(' ').next())
        .flat_map(|id| format!("{}\n", id).into_bytes())
        .collect();
    let kinds = git(
        store,
        &["cat-file", "--batch-check=%(objectname) %(objecttype)"],
        &[],
        Some(&names),
    )?;
    let trees: Vec<u8> = String::from_utf8_lossy(&kinds)
        .lines()
        .filter_map(|line| {
            line.split_once(' ')
                .filter(|(_, kind)| *kind == "tree")
                .map(|(id, _)| format!("{}\n", id))
        })
        .flat_map(String::into_bytes)
        .collect();
    if trees.is_empty() {
        return Ok(None);
    }
    let width = commit.len() / 2;
    let all = git(store, &["cat-file", "--batch"], &[], Some(&trees))?;
    let mut rest = all.as_slice();
    while !rest.is_empty() {
        let end = rest
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or("git said a tree in a form not known")?;
        let head = String::from_utf8_lossy(&rest[..end]).to_string();
        let words: Vec<&str> = head.split(' ').collect();
        let size: usize = words
            .get(2)
            .and_then(|size| size.parse().ok())
            .ok_or("git said a tree in a form not known")?;
        let body = rest
            .get(end + 1..end + 1 + size)
            .ok_or("git said a tree in a form not known")?;
        if let Some(fault) = tree_fault(body, width) {
            return Ok(Some(format!(
                "a tree of it, {}, is not in the form git writes: {}",
                short(words[0]),
                fault
            )));
        }
        rest = rest.get(end + 2 + size..).unwrap_or_default();
    }
    Ok(None)
}

/// What a session of the build or the fix, or of a role with no plan's file, may not change (WB-VIEW-179 to 182, 231, 249): the
/// paths a commit of the tester changed, each with that commit; the entries of `tests` of `watchbill.yml`; and the
/// paths of `tests_in_source` of the plan's file, which the freeze passes.
#[derive(Clone, Debug, Default)]
pub struct Freeze {
    pub tester: Vec<(String, String)>,
    pub tests: Vec<String>,
    pub in_source: Vec<String>,
}

/// Why `path` is frozen, if it is: a path of the tester (any change of it, an addition or a deletion), or a path under
/// `tests` that the commit `started` of the branch holds. `inside` is `tests` as `covered` reads it at `started`.
pub(super) fn frozen_why(
    root: &str,
    started: &str,
    freeze: &Freeze,
    inside: &[Covered],
    path: &str,
) -> Result<Option<String>, String> {
    if freeze.in_source.iter().any(|kept| parts(kept) == parts(path)) {
        return Ok(None);
    }
    let found = parts(path);
    if let Some((_, commit)) = freeze.tester.iter().find(|(held, _)| parts(held) == found) {
        return Ok(Some(format!(
            "{} is a path of the tester, changed by its commit {}",
            crate::issue::shown(path),
            short(commit)
        )));
    }
    let under = inside.iter().any(|entry| {
        let n = entry.parts.len();
        found.len() >= n
            && found[..n].iter().zip(&entry.parts).all(|(a, b)| a == b)
            && (entry.folder || found.len() == n)
    });
    if under
        && git(
            Path::new(root),
            &["cat-file", "-e", &format!("{}:{}", started, found.join("/"))],
            &[],
            None,
        )
        .is_ok()
    {
        return Ok(Some(format!(
            "{} is under `tests` of watchbill.yml, and the branch holds it",
            crate::issue::shown(path)
        )));
    }
    Ok(None)
}

/// What may come back from a view: the paths of `changes` of a plan's file; for the planner, its plan's file
/// alone; for a role with no plan's file, any path (#202). Never a path under `.watchbill/` but the planner's
/// plan's file, never one under `build_files`, never one git does not take.
#[derive(Clone, Debug, PartialEq)]
pub enum Allowed {
    Changes(Vec<String>),
    /// `.watchbill/plans/<plan>.yml`, as a plain file.
    IssueFile(String),
    Whole,
}

/// `Allowed`, as the checkout's `HEAD` reads it.
pub(super) enum Rule {
    Changes(Vec<Covered>),
    IssueFile(String),
    Whole,
}

/// Why a path that a commit changes is not taken, if it is not: for the planner, any path but its plan's file,
/// and that file as anything but a plain file; otherwise under `.watchbill/`, a file of the build, a path git does
/// not take, or outside `changes`.
pub(super) fn not_allowed(path: &str, mode: &str, rule: &Rule, build_files: &[String]) -> Option<String> {
    let found = parts(path);
    if let Rule::IssueFile(file) = rule {
        if found != parts(file) {
            return Some(format!(
                "{} is not {}, the one file the planner's work comes back as",
                crate::issue::shown(path),
                file
            ));
        }
        if mode == "000000" {
            return Some(format!(
                "{} is deleted, and the planner's work comes back only as that file, written",
                crate::issue::shown(path)
            ));
        }
        if mode != "100644" {
            return Some(format!("{} comes back only as a plain file", crate::issue::shown(path)));
        }
    } else if found.first() == Some(&".watchbill") {
        return Some(format!("{} is under .watchbill/", crate::issue::shown(path)));
    }
    if let Some(build) = build_files.iter().find(|build| crate::starter::meet(path, build)) {
        return Some(format!(
            "{} is under `build_files` of watchbill.yml: {}",
            crate::issue::shown(path),
            build
        ));
    }
    if let Some(why) = refused_by_git(path, mode) {
        return Some(format!(
            "{} is a path git does not take: {}",
            crate::issue::shown(path),
            why
        ));
    }
    let Rule::Changes(changes) = rule else { return None };
    let inside = changes.iter().any(|entry| {
        let n = entry.parts.len();
        found.len() >= n
            && found[..n].iter().zip(&entry.parts).all(|(a, b)| a == b)
            && (entry.folder || found.len() == n)
    });
    if !inside {
        return Some(format!("{} is outside `changes`", crate::issue::shown(path)));
    }
    None
}

/// The first of `path` and its leading parts that the working tree of the checkout at `root` holds untracked, ignored
/// or not, if any: the path itself, there as anything at all, or a leading part that is there as anything but a
/// folder (a file, a link), and that is not in its `head`. Each part is looked at, never followed: a link is a link.
/// The fast-forward would write over it, or delete it to make a folder.
pub(super) fn untracked_in_checkout(root: &str, head: &str, path: &str) -> Result<Option<String>, String> {
    let parts = parts(path);
    let mut at = PathBuf::from(root);
    for (index, part) in parts.iter().enumerate() {
        at.push(part);
        let last = index + 1 == parts.len();
        let in_the_way = match fs::symlink_metadata(&at) {
            Err(_) => return Ok(None),
            Ok(found) => last || !found.file_type().is_dir(),
        };
        if in_the_way {
            let shown = parts[..=index].join("/");
            let listed = git(
                Path::new(root),
                &["ls-tree", "-z", "--full-tree", head, "--", &shown],
                &[("GIT_LITERAL_PATHSPECS", Path::new("1"))],
                None,
            )?;
            return Ok(listed.is_empty().then_some(shown));
        }
    }
    Ok(None)
}

/// A commit of the view as git keeps it: its author, as `name`, `email` and `date`, and its message.
pub(super) struct Raw {
    pub(super) author: (String, String, String),
    pub(super) message: Vec<u8>,
}

impl Raw {
    pub(super) fn subject(&self) -> String {
        crate::issue::shown(String::from_utf8_lossy(&self.message).lines().next().unwrap_or(""))
    }
}

pub(super) fn raw_of(store: &Path, commit: &str) -> Result<Raw, String> {
    let bytes = git(store, &["cat-file", "commit", commit], &[], None)?;
    let split = bytes
        .windows(2)
        .position(|two| two == b"\n\n")
        .map(|at| at + 2)
        .unwrap_or(bytes.len());
    let head = String::from_utf8_lossy(&bytes[..split]);
    let author = head
        .lines()
        .find_map(|line| line.strip_prefix("author "))
        .ok_or_else(|| format!("the commit {} has no author", commit))?;
    let (name, rest) = author
        .split_once(" <")
        .ok_or_else(|| format!("the author of {} is not in its form", commit))?;
    let (email, date) = rest
        .split_once("> ")
        .ok_or_else(|| format!("the author of {} is not in its form", commit))?;
    Ok(Raw {
        author: (name.to_string(), email.to_string(), date.to_string()),
        message: bytes[split..].to_vec(),
    })
}
