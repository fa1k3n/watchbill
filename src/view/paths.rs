//! The paths of a view, and the local changes in the checkout that a view would not carry.

use super::git::{git, line};
use super::shared::SHOWN;
use std::fs;
use std::path::Path;

/// The paths of the view of `role`: those of `changes`, then those of the role's `reads`, each once, as the
/// plan's file writes them.
pub fn paths(issue: &crate::issue::Issue, role: &str) -> Vec<String> {
    let reads = issue
        .reads
        .iter()
        .find(|(name, _)| name == role)
        .map(|(_, list)| list.as_slice())
        .unwrap_or(&[]);
    let mut found: Vec<String> = Vec::new();
    for path in issue.changes.iter().chain(reads) {
        if !found.contains(path) {
            found.push(path.clone());
        }
    }
    found
}

/// A local change that a view would miss (#172): a path of the view whose file in the working tree differs from
/// `HEAD`, or an untracked file under a path of `changes`.
#[derive(Clone, Debug, PartialEq)]
pub struct Local {
    pub path: String,
    /// It is under a path of `changes`, and no flag passes it. Otherwise it is under `reads` only.
    pub changes: bool,
}

/// Whether `path` is `listed` or lies under it.
fn under(path: &str, listed: &str) -> bool {
    let listed = listed.trim_end_matches('/');
    path == listed || path.strip_prefix(listed).is_some_and(|rest| rest.starts_with('/'))
}

/// The local changes the view of `role` would miss, sorted: a view is made from `HEAD`, so a path of its paths that
/// differs from `HEAD` in the index or in the working tree (changed, staged, deleted, a rename as both its
/// paths), a file marked `assume-unchanged` or `skip-worktree` that is changed, and any untracked file under a path
/// of `changes`, would not be in it. An untracked file is named whatever ignores it, by the rules of the checkout
/// or of the person's global file: the fast-forward at the end writes over an ignored file without a word. Reads
/// only: git is told not to take its optional locks. Each path is as the working tree says it, not escaped.
pub fn local_changes(root: &str, issue: &crate::issue::Issue, role: &str) -> Result<Vec<Local>, String> {
    let listed = paths(issue, role);
    // No path, no view to guard: git would take an empty list of paths as the whole checkout.
    if listed.is_empty() {
        return Ok(Vec::new());
    }
    let names = changed(root, Some(&listed), &issue.changes)?;
    Ok(names
        .into_iter()
        .map(|path| {
            let changes = issue.changes.iter().any(|listed| under(&path, listed));
            Local { path, changes }
        })
        .collect())
}

/// The local changes a view of the whole tree would miss (#202), sorted: as `local_changes`, over every path of the
/// checkout, with every untracked file that git does not ignore. `file`, the planner's plan's file, stands as
/// `changes`: it is named also where it is untracked and ignored, and no flag passes it. With none, for a role with
/// no plan's file, `--ignore-local` passes every one.
pub fn local_changes_whole(root: &str, file: Option<&str>) -> Result<Vec<Local>, String> {
    let others: Vec<String> = file.map(str::to_string).into_iter().collect();
    let names = changed(root, None, &others)?;
    Ok(names
        .into_iter()
        .map(|path| {
            let changes = file.is_some_and(|file| under(&path, file));
            Local { path, changes }
        })
        .collect())
}

/// The paths of `listed`, or of the whole checkout where it is none, that differ from `HEAD` in the index or the
/// working tree, or are marked unchanged and are changed; with the whole checkout, every untracked file that git
/// does not ignore; and every untracked file under `others`, ignored or not. Sorted, each once.
fn changed(root: &str, listed: Option<&[String]>, others: &[String]) -> Result<Vec<String>, String> {
    let root_path = Path::new(root);
    let split = |output: Vec<u8>| -> Vec<String> {
        output
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty())
            .map(|name| String::from_utf8_lossy(name).to_string())
            .collect()
    };
    let with = |first: &[&'static str], paths: Option<&[String]>| -> Result<Vec<u8>, String> {
        let mut command: Vec<&str> = vec!["--no-optional-locks", "--literal-pathspecs"];
        command.extend(first);
        if let Some(paths) = paths {
            command.push("--");
            command.extend(paths.iter().map(String::as_str));
        }
        git(root_path, &command, &[], None)
    };
    // Index and working tree against `HEAD`, both columns; a rename is two entries. Over the whole checkout, an
    // untracked file that is not ignored is named too, each file of a new folder on its own.
    let untracked = if listed.is_some() {
        "--untracked-files=no"
    } else {
        "--untracked-files=all"
    };
    let status = with(&["status", "--porcelain=v1", "-z", "--no-renames", untracked], listed)?;
    let mut names: Vec<String> = split(status)
        .into_iter()
        .filter_map(|entry| entry.get(3..).map(str::to_string))
        .collect();
    // A file marked as unchanged is not looked at by status: compare it with `HEAD` here.
    let marked: Vec<(char, String)> = split(with(&["ls-files", "-v", "-z"], listed)?)
        .into_iter()
        .filter_map(|entry| {
            let tag = entry.chars().next()?;
            (tag.is_ascii_lowercase() || tag == 'S').then(|| (tag, entry.get(2..).unwrap_or_default().to_string()))
        })
        .collect();
    if !marked.is_empty() {
        let names_marked: Vec<String> = marked.iter().map(|(_, path)| path.clone()).collect();
        let tree = split(with(&["ls-tree", "-r", "-z", "HEAD"], Some(&names_marked))?);
        for (tag, path) in &marked {
            let at_head = tree.iter().find_map(|entry| {
                let (meta, name) = entry.split_once('\t')?;
                (name == path).then(|| meta.split(' ').collect::<Vec<_>>())
            });
            let in_tree = root_path.join(path);
            let now = match fs::symlink_metadata(&in_tree) {
                // A path the sparse checkout leaves out is not a change.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    if matches!(tag, 'S' | 's') && at_head.is_some() {
                        continue;
                    }
                    None
                }
                Err(_) => None,
                Ok(found) if found.file_type().is_symlink() => {
                    let target = fs::read_link(&in_tree)
                        .map(|target| target.into_os_string().into_encoded_bytes())
                        .unwrap_or_default();
                    git(root_path, &["hash-object", "--stdin"], &[], Some(&target))
                        .ok()
                        .map(|oid| line(&oid))
                }
                Ok(_) => git(root_path, &["hash-object", "--", path], &[], None)
                    .ok()
                    .map(|oid| line(&oid)),
            };
            let same = match (&at_head, &now) {
                (Some(meta), Some(now)) => meta.get(2) == Some(&now.as_str()),
                _ => false,
            };
            if !same {
                names.push(path.clone());
            }
        }
    }
    if !others.is_empty() {
        names.extend(split(with(&["ls-files", "--others", "-z"], Some(others))?));
    }
    names.sort();
    names.dedup();
    Ok(names)
}

/// What the start says of local changes it refuses (#172), after `wb start <role>:`. `ignore` is whether
/// `--ignore-local` was given.
pub fn local_message(found: &[Local], ignore: bool) -> String {
    let list = |changes: bool| -> String {
        let of: Vec<&Local> = found.iter().filter(|local| local.changes == changes).collect();
        let mut named: Vec<String> = of
            .iter()
            .take(SHOWN)
            .map(|local| crate::issue::shown(&local.path))
            .collect();
        if of.len() > SHOWN {
            named.push(format!("and {} more", of.len() - SHOWN));
        }
        named.join(", ")
    };
    let (changes, reads) = (list(true), list(false));
    let mut text = String::from(
        "a local change to a file of the view stops the start: the view is made from HEAD, and a session in it would not see the change",
    );
    if !changes.is_empty() {
        text.push_str(&format!("\n  changes: {}", changes));
    }
    if !reads.is_empty() {
        text.push_str(&format!("\n  reads: {}", reads));
    }
    if changes.is_empty() {
        text.push_str(
            "\nCommit or put the change away, or give --ignore-local to start without it: the session sees HEAD",
        );
    } else if ignore {
        text.push_str("\nA local change under changes cannot be overridden, with --ignore-local or otherwise: the session's commits would not come back over it. Commit it or put it away");
    } else {
        text.push_str("\nA local change under changes cannot be overridden: commit it or put it away. --ignore-local passes a change under reads only");
    }
    text
}

/// The list of paths as the session folder holds it and the stamp hashes it: one to a line.
pub fn list(paths: &[String]) -> String {
    paths.iter().map(|path| format!("{}\n", path)).collect()
}

/// The stamp's `view:`: the SHA-256 of the list.
pub fn hash(paths: &[String]) -> String {
    crate::manifest::hash_bytes(list(paths).as_bytes())
}
