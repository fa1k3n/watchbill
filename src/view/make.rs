//! Making a view: its folder, its branch and its repository, filled from the objects of `HEAD`.

use super::git::{git, line, run_git_status};
use super::shared::short;
use crate::starter::parts;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A folder of its own, new, readable by its owner alone: `<base>`, or `<base>-2`, `-3` and on when it is there.
pub(super) fn new_folder(below: &Path, base: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(below).map_err(|error| format!("{} could not be made: {}", below.display(), error))?;
    for number in 1..10_000 {
        let folder = if number == 1 {
            below.join(base)
        } else {
            below.join(format!("{}-{}", base, number))
        };
        match fs::DirBuilder::new().mode(0o700).create(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("{} could not be made: {}", folder.display(), error)),
        }
    }
    Err(format!("no new folder could be made in {}", below.display()))
}

/// Removes a folder and all below it, also folders the session left without write permission.
pub(crate) fn remove(folder: &Path) -> std::io::Result<()> {
    let mut open = vec![folder.to_path_buf()];
    while let Some(at) = open.pop() {
        if let Ok(found) = fs::symlink_metadata(&at) {
            if found.is_dir() {
                let _ = fs::set_permissions(&at, fs::Permissions::from_mode(0o700));
                if let Ok(entries) = fs::read_dir(&at) {
                    open.extend(entries.filter_map(|entry| entry.ok()).map(|entry| entry.path()));
                }
            }
        }
    }
    fs::remove_dir_all(folder)
}

/// Removes a view that no session ran in.
pub fn discard(view: &View) {
    let _ = remove(&view.folder);
}

/// A view made: its folder, the one commit it was made with, the commit of the checkout it was made from, and
/// the branch its commits go back to: the stamp's branch, or the one checked out where the stamp names none (#296).
#[derive(Clone, Debug)]
pub struct View {
    pub folder: PathBuf,
    pub base: String,
    pub head: String,
    /// The branch, as `refs/heads/<name>`.
    pub branch: String,
}

impl View {
    /// The branch's name, as a person writes it.
    pub fn branch_name(&self) -> &str {
        self.branch.strip_prefix("refs/heads/").unwrap_or(&self.branch)
    }
}

/// The checkout's branch, as `refs/heads/<name>`, and the commit `HEAD` names. A `HEAD` that names no branch is
/// refused: the commits of the view go back onto the branch.
pub fn branch_of(root: &str) -> Result<(String, String), String> {
    let root = Path::new(root);
    let branch = git(root, &["symbolic-ref", "-q", "HEAD"], &[], None).map(|out| line(&out)).map_err(|_| {
        "the checkout's HEAD names no branch, and the commits of the view go back onto the branch HEAD names. Check out the plan's branch".to_string()
    })?;
    let head = git(root, &["rev-parse", "--verify", "-q", "HEAD^{commit}"], &[], None)
        .map(|out| line(&out))
        .map_err(|_| "the checkout's HEAD names no commit, and the view is made from it".to_string())?;
    Ok((branch, head))
}

/// The ref of the branch named `name`, as `refs/heads/<name>`, where git takes it as the name of a branch.
fn branch_ref(root: &str, name: &str) -> Result<String, String> {
    let full = format!("refs/heads/{}", name);
    let fine = !name.starts_with('-')
        && run_git_status(Some(Path::new(root)), &[], &["check-ref-format", &full], &[], None)?.code == 0;
    if !fine {
        return Err(format!(
            "the branch '{}' that the commits of the view go back onto is not a name git takes for a branch",
            name.escape_debug()
        ));
    }
    Ok(full)
}

/// The commit the branch `branch` (`refs/heads/<name>`) of the checkout names, or none where it is not there.
pub(super) fn tip_of(root: &str, branch: &str) -> Result<Option<String>, String> {
    let ran = run_git_status(
        Some(Path::new(root)),
        &[],
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", branch)],
        &[],
        None,
    )?;
    match ran.code {
        0 => Ok(Some(line(&ran.stdout))),
        1 => Ok(None),
        _ => Err(ran.said),
    }
}

/// The branch checked out in the checkout at `root`, as `refs/heads/<name>`, or none where `HEAD` names none.
pub(super) fn checked_out(root: &str) -> Result<Option<String>, String> {
    let ran = run_git_status(Some(Path::new(root)), &[], &["symbolic-ref", "-q", "HEAD"], &[], None)?;
    match ran.code {
        0 => Ok(Some(line(&ran.stdout))),
        1 => Ok(None),
        _ => Err(ran.said),
    }
}

/// The worktree of the repository, other than the checkout at `root`, that has `branch` checked out, if any.
pub(super) fn checked_out_elsewhere(root: &str, branch: &str) -> Result<Option<String>, String> {
    let listed = git(Path::new(root), &["worktree", "list", "--porcelain", "-z"], &[], None)?;
    let here = fs::canonicalize(root).ok();
    let mut tree: Option<String> = None;
    for entry in listed
        .split(|byte| *byte == 0)
        .map(|entry| String::from_utf8_lossy(entry).to_string())
    {
        if let Some(path) = entry.strip_prefix("worktree ") {
            tree = Some(path.to_string());
        } else if entry.strip_prefix("branch ") == Some(branch) {
            if let Some(path) = &tree {
                if fs::canonicalize(path).ok() != here {
                    return Ok(Some(path.clone()));
                }
            }
        }
    }
    Ok(None)
}

/// How the branch checked out stands to `stamped`, the stamp's branch that the commits of the session come back onto,
/// before a start (#296, #298).
#[derive(Debug, PartialEq)]
pub enum OnBranch {
    /// The start goes on.
    Fine,
    /// A limit: the stamp's branch is there, and the checkout's `HEAD` is not its commit, so the view, made from `HEAD`,
    /// would not be the branch's tree.
    Limit(String),
    /// A guard, passed by `--ignore-branch`: the checkout is on another branch at the same tree, or on a branch that is
    /// neither the default branch nor the stamp's, where that is not there yet. The person may mean it.
    Guard(String),
}

/// How the checkout at `root` stands to `stamped` (`OnBranch`). A checkout on no branch, or a name git does not take,
/// is `Fine` here: the view refuses it, as before. Reads only.
pub fn on_branch(root: &str, stamped: &str) -> OnBranch {
    let (Ok(Some(checked)), Ok(full)) = (checked_out(root), branch_ref(root, stamped)) else {
        return OnBranch::Fine;
    };
    let Ok(Some(head)) = tip_of(root, "HEAD") else {
        return OnBranch::Fine;
    };
    let Ok(tip) = tip_of(root, &full) else {
        return OnBranch::Fine;
    };
    let name = checked.strip_prefix("refs/heads/").unwrap_or(&checked).to_string();
    let (shown, branch) = (crate::issue::shown(stamped), crate::issue::shown(&name));
    if let Some(tip) = &tip {
        if *tip != head {
            return OnBranch::Limit(format!(
                "the checkout is on {} at {}, and {}, the branch of the stamp that the commits of the session come back onto, is at {}: the session would run in the tree of {}, not of {}. Check out {}",
                branch,
                short(&head),
                shown,
                short(tip),
                branch,
                shown,
                shown
            ));
        }
    }
    if name == stamped {
        return OnBranch::Fine;
    }
    // The default branch is where a planner starts, before the stamp's branch is there.
    let default = crate::status::default_branch(root).map(|full| {
        let short = full
            .strip_prefix("refs/remotes/origin/")
            .or_else(|| full.strip_prefix("refs/heads/"))
            .unwrap_or(&full);
        short.to_string()
    });
    if tip.is_none() && default.as_deref() == Some(name.as_str()) {
        return OnBranch::Fine;
    }
    let why = match (&tip, &default) {
        (Some(_), _) => format!("the checkout is on {}, not on {}, the branch of the stamp that the commits of the session come back onto, though both are at {}", branch, shown, short(&head)),
        (None, Some(default)) => format!(
            "the checkout is on {}, which is neither {}, the branch of the stamp that the commits of the session come back onto, nor {}, the default branch",
            branch,
            shown,
            crate::issue::shown(default)
        ),
        (None, None) => format!(
            "the checkout is on {}, which is neither {}, the branch of the stamp that the commits of the session come back onto, nor the default branch, which is not found",
            branch, shown
        ),
    };
    OnBranch::Guard(format!(
        "{}. The commits would go onto {}, and {} would not move. Check out {}, or give --ignore-branch to go on",
        why, shown, branch, shown
    ))
}

/// Makes the view of `paths` from `HEAD` of the checkout at `root`, in a new folder below `below` named `base`.
/// A path that is not in `HEAD` is not made: the session may make it. A folder that cannot be made, or a git that
/// fails, is the error, and nothing is left.
pub fn make(root: &str, paths: &[String], below: &Path, base: &str) -> Result<View, String> {
    make_onto(root, paths, below, base, None).map(|(view, _)| view)
}

/// The same, with its commits to go back onto the branch `onto`, by its name, where one is given (#296): the
/// stamp's branch, which need not be the one checked out, nor be there yet. The view's own branch has its name.
/// Besides the view, the commit of that branch as the view is made, or none where it is not there: the take-back
/// at the end of the session finds it so, or takes nothing.
pub fn make_onto(
    root: &str,
    paths: &[String],
    below: &Path,
    base: &str,
    onto: Option<&str>,
) -> Result<(View, Option<String>), String> {
    make_of(root, Some(paths), below, base, onto, None).map(|(view, _, at)| (view, at))
}

/// How much a view of the whole tree holds: its files and their bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub files: usize,
    pub bytes: u64,
}

/// Makes the view of every file of `HEAD` of the checkout at `root` (#202), as `make` makes a view of paths, for the
/// planner and for a role with no plan's file. The files are copied by git's own checkout from the view's index,
/// never one `git show` for each. `.watchbill/` and `.watchbill/plans/` are folders of the view, made where they
/// are not there, as the sandbox binds over them; one of them that is anything else, a link above all, is the error.
pub fn make_whole(root: &str, below: &Path, base: &str) -> Result<(View, Size), String> {
    make_whole_onto(root, below, base, None, None).map(|(view, size, _)| (view, size))
}

/// The same, with its commits to go back onto the branch `onto`, as `make_onto` says, and the commit of that branch.
/// `extra`, a path and its bytes, is a file of the view's first commit beside those of `HEAD`, in place of one of
/// `HEAD` at that path: the plan's file of the plan's ref, for the planner (#404).
pub fn make_whole_onto(
    root: &str,
    below: &Path,
    base: &str,
    onto: Option<&str>,
    extra: Option<(&str, &[u8])>,
) -> Result<(View, Size, Option<String>), String> {
    let (view, size, at) = make_of(root, None, below, base, onto, extra)?;
    match bind_points(&view.folder) {
        Ok(()) => Ok((view, size, at)),
        Err(why) => {
            let _ = remove(&view.folder);
            Err(format!("the view could not be made: {}", why))
        }
    }
}

/// Makes sure that `.watchbill/` and `.watchbill/plans/` of a view of the whole tree are its own folders.
fn bind_points(folder: &Path) -> Result<(), String> {
    for name in [".watchbill", crate::issue::FOLDER] {
        let path = folder.join(name);
        match fs::symlink_metadata(&path) {
            Ok(found) if found.is_dir() => {}
            Ok(_) => {
                return Err(format!(
                    "{} of HEAD is not a folder, and the sandbox binds a folder there",
                    name
                ))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&path)
                    .map_err(|error| format!("{} could not be made: {}", name, error))?;
            }
            Err(error) => return Err(format!("{} could not be looked at: {}", name, error)),
        }
    }
    Ok(())
}

/// The work of `make` and `make_whole`: the listed paths, or every file of `HEAD` where `paths` is none.
fn make_of(
    root: &str,
    paths: Option<&[String]>,
    below: &Path,
    base: &str,
    onto: Option<&str>,
    extra: Option<(&str, &[u8])>,
) -> Result<(View, Size, Option<String>), String> {
    let (checked, head) = branch_of(root)?;
    let branch = match onto {
        Some(name) => branch_ref(root, name)?,
        None => checked,
    };
    let at = tip_of(root, &branch)?;
    let folder = new_folder(below, base)?;
    match fill(Path::new(root), paths, &folder, &branch, &head, extra) {
        Ok((commit, size)) => Ok((
            View {
                folder,
                base: commit,
                head,
                branch,
            },
            size,
            at,
        )),
        Err(why) => {
            let _ = remove(&folder);
            Err(format!("the view could not be made: {}", why))
        }
    }
}

/// A git command in `at`, with no variable `GIT_*` of this process, for a run whose input or output is a pipe.
fn git_command(at: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(at).args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
}

/// Copies the objects named in `blobs`, one to a line, from the checkout at `root` into the repository of the view
/// at `folder`, as one pack streamed from one git to the other: a whole tree is never held in `wb`'s memory, and no
/// delta is looked for.
fn copy_objects(root: &Path, blobs: &[u8], folder: &Path) -> Result<(), String> {
    let first = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes)
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut packer = git_command(root, &["pack-objects", "--stdout", "-q", "--window=0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("git could not be run: {}", error))?;
    let packed = packer.stdout.take().ok_or("git gave no pipe")?;
    let indexer = git_command(folder, &["index-pack", "--stdin"])
        .stdin(Stdio::from(packed))
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let indexer = match indexer {
        Ok(indexer) => indexer,
        Err(error) => {
            let _ = packer.kill();
            let _ = packer.wait();
            return Err(format!("git could not be run: {}", error));
        }
    };
    let mut stdin = packer.stdin.take().ok_or("git gave no pipe")?;
    let (packed, indexed) = std::thread::scope(|scope| {
        scope.spawn(move || {
            let _ = stdin.write_all(blobs);
        });
        let indexed = scope.spawn(move || indexer.wait_with_output());
        let packed = packer.wait_with_output();
        (
            packed,
            indexed
                .join()
                .unwrap_or_else(|_| Err(std::io::Error::other("the wait for git failed"))),
        )
    });
    let packed = packed.map_err(|error| format!("git could not be waited for: {}", error))?;
    let indexed = indexed.map_err(|error| format!("git could not be waited for: {}", error))?;
    if !packed.status.success() {
        return Err(format!(
            "`git pack-objects` ended with {}: {}",
            packed.status.code().unwrap_or(-1),
            first(&packed.stderr)
        ));
    }
    if !indexed.status.success() {
        return Err(format!(
            "`git index-pack` ended with {}: {}",
            indexed.status.code().unwrap_or(-1),
            first(&indexed.stderr)
        ));
    }
    Ok(())
}

/// The work of `make` once the folder is there: a repository with the listed files of `HEAD`, or all of them, and
/// one commit. The result is the commit, and the files and bytes of the view.
fn fill(
    root: &Path,
    paths: Option<&[String]>,
    folder: &Path,
    branch: &str,
    head: &str,
    extra: Option<(&str, &[u8])>,
) -> Result<(String, Size), String> {
    let short = branch.strip_prefix("refs/heads/").unwrap_or(branch);
    let literal = [("GIT_LITERAL_PATHSPECS", Path::new("1"))];
    // The entries of `HEAD` below each path, or all of them, as `ls-tree` gives them with their sizes; a submodule
    // is left out.
    let listed = match paths {
        Some(paths) => {
            let wanted: Vec<String> = paths
                .iter()
                .map(|path| parts(path).join("/"))
                .filter(|path| !path.is_empty())
                .collect();
            let mut args = vec!["ls-tree", "-r", "-z", "-l", "--full-tree", head, "--"];
            args.extend(wanted.iter().map(String::as_str));
            if wanted.is_empty() {
                Vec::new()
            } else {
                git(root, &args, &literal, None)?
            }
        }
        None => git(root, &["ls-tree", "-r", "-z", "-l", "--full-tree", head], &[], None)?,
    };
    let mut entries: Vec<u8> = Vec::new();
    let mut blobs: Vec<u8> = Vec::new();
    let mut size = Size { files: 0, bytes: 0 };
    for entry in listed.split(|byte| *byte == 0).filter(|entry| !entry.is_empty()) {
        let Some(tab) = entry.iter().position(|byte| *byte == b'\t') else {
            continue;
        };
        let meta = String::from_utf8_lossy(&entry[..tab]);
        let words: Vec<&str> = meta.split_whitespace().collect();
        let [mode, kind, object, bytes] = words.as_slice() else {
            continue;
        };
        if *kind != "blob" {
            continue;
        }
        entries.extend_from_slice(format!("{} {} {}\t", mode, kind, object).as_bytes());
        entries.extend_from_slice(&entry[tab + 1..]);
        entries.push(0);
        blobs.extend_from_slice(object.as_bytes());
        blobs.push(b'\n');
        size.files += 1;
        size.bytes += bytes.parse::<u64>().unwrap_or(0);
    }
    let at = folder.to_str().ok_or("the folder of the view is not UTF-8 text")?;
    git(
        root,
        &["init", "-q", "--template=", &format!("--initial-branch={}", short), at],
        &[],
        None,
    )?;
    // The session commits as the person: the identity of the checkout, where it has one.
    for key in ["user.name", "user.email"] {
        if let Ok(value) = git(root, &["config", "--get", key], &[], None) {
            git(folder, &["config", key, &line(&value)], &[], None)?;
        }
    }
    if !blobs.is_empty() {
        if paths.is_some() {
            let pack = git(root, &["pack-objects", "--stdout", "-q"], &[], Some(&blobs))?;
            git(folder, &["unpack-objects", "-q"], &[], Some(&pack))?;
        } else {
            copy_objects(root, &blobs, folder)?;
        }
        git(
            folder,
            &["update-index", "--add", "-z", "--index-info"],
            &[],
            Some(&entries),
        )?;
        git(folder, &["checkout-index", "--all", "--force"], &[], None)?;
    }
    if let Some((path, bytes)) = extra {
        let blob = line(&git(
            folder,
            &["hash-object", "-w", "--no-filters", "--stdin"],
            &[],
            Some(bytes),
        )?);
        git(
            folder,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("100644,{},{}", blob, path),
            ],
            &literal,
            None,
        )?;
        git(folder, &["checkout-index", "--force", "--", path], &literal, None)?;
    }
    let tree = line(&git(folder, &["write-tree"], &[], None)?);
    let who = [
        ("GIT_AUTHOR_NAME", Path::new("Watchbill")),
        ("GIT_AUTHOR_EMAIL", Path::new("watchbill@localhost")),
        ("GIT_COMMITTER_NAME", Path::new("Watchbill")),
        ("GIT_COMMITTER_EMAIL", Path::new("watchbill@localhost")),
    ];
    let message: &[u8] = match paths {
        Some(_) => b"The view: the paths of the plan's file for this role, as they are in HEAD of the checkout.\n",
        None => b"The view: every file of HEAD of the checkout.\n",
    };
    let commit = line(&git(
        folder,
        &["commit-tree", "--no-gpg-sign", &tree],
        &who,
        Some(message),
    )?);
    git(folder, &["update-ref", branch, &commit], &[], None)?;
    Ok((commit, size))
}
