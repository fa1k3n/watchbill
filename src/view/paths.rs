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
    /// What `git status` calls it: modified, untracked, or an untracked folder that is a git worktree or a repository.
    pub kind: Kind,
    /// It is under a path of `changes`, and no flag passes it. Otherwise it is under `reads` only.
    pub changes: bool,
}

/// What a local change is (#397).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Differs from `HEAD` in the index or the working tree, or is a marked file that does.
    Modified,
    Untracked,
    /// An untracked folder with a `.git` file: what `git worktree add` makes.
    Worktree,
    /// An untracked folder with a `.git` folder: a repository of its own.
    Repository,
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
        .map(|(path, kind)| {
            let changes = issue.changes.iter().any(|listed| under(&path, listed));
            Local { path, kind, changes }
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
        .map(|(path, kind)| {
            let changes = file.is_some_and(|file| under(&path, file));
            Local { path, kind, changes }
        })
        .collect())
}

/// The paths of `listed` that differ from `HEAD` of the checkout in the index or the working tree, or are marked
/// unchanged and are changed, sorted: those a move of the branch checked out would lose or be stopped by (#299).
pub(super) fn modified(root: &str, listed: &[String]) -> Result<Vec<String>, String> {
    if listed.is_empty() {
        return Ok(Vec::new());
    }
    Ok(changed(root, Some(listed), &[])?
        .into_iter()
        .map(|(path, _)| path)
        .collect())
}

/// The paths of `listed`, or of the whole checkout where it is none, that differ from `HEAD` in the index or the
/// working tree, or are marked unchanged and are changed; with the whole checkout, every untracked file that git
/// does not ignore; and every untracked file under `others`, ignored or not. Sorted, each once, with what it is.
fn changed(root: &str, listed: Option<&[String]>, others: &[String]) -> Result<Vec<(String, Kind)>, String> {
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
    let mut names: Vec<(String, Kind)> = split(status)
        .into_iter()
        .filter_map(|entry| {
            let path = entry.get(3..)?.to_string();
            let kind = if entry.starts_with("??") {
                untracked_kind(root_path, &path)
            } else {
                Kind::Modified
            };
            Some((path, kind))
        })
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
                names.push((path.clone(), Kind::Modified));
            }
        }
    }
    if !others.is_empty() {
        names.extend(
            split(with(&["ls-files", "--others", "-z"], Some(others))?)
                .into_iter()
                .map(|path| {
                    let kind = untracked_kind(root_path, &path);
                    (path, kind)
                }),
        );
    }
    // Stable, so that where a path is two things the first stands.
    names.sort_by(|a, b| a.0.cmp(&b.0));
    names.dedup_by(|b, a| a.0 == b.0);
    Ok(names)
}

/// What an untracked `path` is: git names a folder with a repository in it as `folder/`, and a worktree has a `.git`
/// file where a repository has a `.git` folder.
fn untracked_kind(root: &Path, path: &str) -> Kind {
    if !path.ends_with('/') {
        return Kind::Untracked;
    }
    match fs::symlink_metadata(root.join(path).join(".git")) {
        Ok(meta) if meta.is_file() => Kind::Worktree,
        Ok(meta) if meta.is_dir() => Kind::Repository,
        _ => Kind::Untracked,
    }
}

/// What the start says of local changes it refuses (#172), after `wb start <role>:`. `ignore` is whether
/// `--ignore-local` was given. One heading, `local changes:`, and a line to each change as `git status` says it,
/// `modified:` or `untracked:` (#397); the changes to the paths of `changes` come first. The worktrees and the
/// repositories of a folder are one line, with their count. The step is one: where every change is untracked, to have git
/// ignore them, and else to commit them or put them away.
pub fn local_message(found: &[Local], ignore: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    for changes in [true, false] {
        let of: Vec<&Local> = found.iter().filter(|local| local.changes == changes).collect();
        // The folders of worktrees and of repositories, folded: by the folder they stand in and what they are.
        let mut folded: Vec<(String, Kind, usize)> = Vec::new();
        for local in &of {
            match local.kind {
                Kind::Modified => lines.push(format!("  modified: {}", crate::issue::shown(&local.path))),
                Kind::Untracked => lines.push(format!("  untracked: {}", crate::issue::shown(&local.path))),
                Kind::Worktree | Kind::Repository => {
                    let folder = local.path.trim_end_matches('/');
                    let place = match folder.rsplit_once('/') {
                        Some((parent, _)) => format!("{}/", parent),
                        None => local.path.clone(),
                    };
                    match folded
                        .iter_mut()
                        .find(|(name, kind, _)| *name == place && *kind == local.kind)
                    {
                        Some((_, _, count)) => *count += 1,
                        None => folded.push((place, local.kind, 1)),
                    }
                }
            }
        }
        for (place, kind, count) in folded {
            let (one, many) = match kind {
                Kind::Worktree => ("git worktree", "git worktrees"),
                _ => ("git repository", "git repositories"),
            };
            lines.push(format!(
                "  untracked: {} ({} {})",
                crate::issue::shown(&place),
                count,
                if count == 1 { one } else { many }
            ));
        }
    }
    let shown = lines.len().min(SHOWN);
    let more = lines.len() - shown;
    lines.truncate(shown);
    if more > 0 {
        lines.push(format!("  and {} more", more));
    }
    let mut text = String::from(
        "a local change to a file of the view stops the start: the view is made from HEAD, and a session in it would not see the change\nlocal changes:",
    );
    for line in lines {
        text.push('\n');
        text.push_str(&line);
    }
    let changes = found.iter().any(|local| local.changes);
    if !changes {
        if found.iter().all(|local| local.kind != Kind::Modified) {
            text.push_str(
                "\nHave git ignore them, in .git/info/exclude or .gitignore, or give --ignore-local to start without them: the session sees HEAD",
            );
        } else {
            text.push_str(
                "\nCommit or put the change away, or give --ignore-local to start without it: the session sees HEAD",
            );
        }
    } else if ignore {
        text.push_str("\nA local change to a path of the plan's changes cannot be overridden, with --ignore-local or otherwise: the session's commits would not come back over it. Commit it or put it away");
    } else {
        text.push_str("\nA local change to a path of the plan's changes cannot be overridden: commit it or put it away. --ignore-local passes a change to a path the plan only reads");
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
