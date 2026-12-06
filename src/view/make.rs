//! Making a view: its folder, its branch and its repository, filled from the objects of the commit of the plan's
//! branch, or of the default branch before it is there, whatever is checked out (#299).

use super::git::{git, line, run_git_status};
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

/// A view made: its folder, the one commit it was made with, the commit of the repository it was made from (#299), and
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

/// The worktree of the repository, other than the checkout at `root`, that has `branch` (`refs/heads/<name>`) checked
/// out, if any: the take-back, a start and the acceptance of the work find it so (#299, the review of #602).
pub fn checked_out_elsewhere(root: &str, branch: &str) -> Result<Option<String>, String> {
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

/// Where a view is made from (#299): the branch its commits go back onto, the commit its files are read from, the
/// commit of that branch as the view is made, and whether the local changes of the checkout are of the view.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// The branch the commits go back onto, as `refs/heads/<name>`.
    pub branch: String,
    /// The commit the view is made from.
    pub commit: String,
    /// The commit of `branch`, or none where it is not there yet.
    pub at: Option<String>,
    /// Whether the branch the view is made from is the one checked out at the root: only then is a local change of the
    /// checkout in the plan's work (#172, #299).
    pub local: bool,
}

/// Where a view whose commits go back onto the branch `onto` is made from (#299), whatever branch is checked out: the
/// commit of that branch where it is there, else the commit of the default branch, its own branch before the one of
/// `origin`. With no branch given, `HEAD` of the branch checked out, as before. Reads only.
pub fn source_of(root: &str, onto: Option<&str>) -> Result<Source, String> {
    let Some(name) = onto else {
        let (branch, head) = branch_of(root)?;
        return Ok(Source {
            at: Some(head.clone()),
            branch,
            commit: head,
            local: true,
        });
    };
    let branch = branch_ref(root, name)?;
    let checked = checked_out(root)?;
    let at = tip_of(root, &branch)?;
    if let Some(tip) = &at {
        return Ok(Source {
            local: checked.as_deref() == Some(branch.as_str()),
            commit: tip.clone(),
            at,
            branch,
        });
    }
    let Some(default) = crate::status::default_branch(root) else {
        return Err(format!(
            "the branch {} is not there yet, and no default branch is found to make the view from",
            crate::issue::shown(name)
        ));
    };
    // The default branch of this repository, before the one of `origin` it follows.
    let own = default
        .strip_prefix("refs/remotes/origin/")
        .map(|short| format!("refs/heads/{}", short))
        .filter(|own| matches!(tip_of(root, own), Ok(Some(_))))
        .unwrap_or(default);
    let commit = tip_of(root, &own)?.ok_or_else(|| {
        format!(
            "the default branch {} names no commit to make the view from",
            crate::issue::shown(&own)
        )
    })?;
    Ok(Source {
        local: checked.as_deref() == Some(own.as_str()),
        commit,
        at,
        branch,
    })
}

/// Makes the view of `paths` from `HEAD` of the checkout at `root`, in a new folder below `below` named `base`.
/// A path that is not in that commit is not made: the session may make it. A folder that cannot be made, or a git that
/// fails, is the error, and nothing is left.
pub fn make(root: &str, paths: &[String], below: &Path, base: &str) -> Result<View, String> {
    make_onto(root, paths, below, base, None).map(|(view, _)| view)
}

/// The same, with its commits to go back onto the branch `onto`, by its name, where one is given (#296): the
/// stamp's branch, which need not be the one checked out, nor be there yet. The view is then made from the commit of
/// that branch, or of the default branch before it is there (`source_of`, #299). The view's own branch has its name.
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
/// `extra`, a path and its bytes, is a file of the view's first commit beside those of the commit it is made from, in
/// place of one of them at that path: the plan's file of the plan's ref, for the planner (#404).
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

/// The work of `make` and `make_whole`: the listed paths, or every file where `paths` is none, of the commit
/// `source_of` gives.
fn make_of(
    root: &str,
    paths: Option<&[String]>,
    below: &Path,
    base: &str,
    onto: Option<&str>,
    extra: Option<(&str, &[u8])>,
) -> Result<(View, Size, Option<String>), String> {
    let Source {
        branch,
        commit: head,
        at,
        ..
    } = source_of(root, onto)?;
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

/// The work of `make` once the folder is there: a repository with the listed files of `head`, or all of them, and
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
    // The entries of `head` below each path, or all of them, as `ls-tree` gives them with their sizes; a submodule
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
    // The view ignores what the checkout ignores (#662): `--template=` makes no `info/exclude`.
    let info = folder.join(".git").join("info");
    fs::create_dir_all(&info).map_err(|error| error.to_string())?;
    fs::write(info.join("exclude"), view_exclude(root, head)?).map_err(|error| error.to_string())?;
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
        Some(_) => {
            b"The view: the paths of the plan's file for this role, as they are in the commit it is made from.\n"
        }
        None => b"The view: every file of the commit it is made from.\n",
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

/// The `.gitignore` files of the commit `head` of the checkout at `root`: the parts of each one's path, and its
/// bytes. A link is not read as one, as git does not, nor a path with a `.git` or `..` part.
pub(super) fn ignore_files(root: &Path, head: &str) -> Result<Vec<(Vec<String>, Vec<u8>)>, String> {
    let listed = git(root, &["ls-tree", "-r", "-z", "--full-tree", head], &[], None)?;
    let mut files = Vec::new();
    for entry in listed.split(|byte| *byte == 0).filter(|entry| !entry.is_empty()) {
        let text = String::from_utf8_lossy(entry);
        let Some((meta, path)) = text.split_once('\t') else {
            continue;
        };
        let words: Vec<&str> = meta.split(' ').collect();
        let [mode, kind, object] = words.as_slice() else {
            continue;
        };
        let found = parts(path);
        if *kind != "blob"
            || *mode == "120000"
            || found.last() != Some(&".gitignore")
            || found.iter().any(|part| *part == ".git" || *part == "..")
        {
            continue;
        }
        let blob = git(root, &["cat-file", "blob", object], &[], None)?;
        files.push((found.iter().map(|part| part.to_string()).collect(), blob));
    }
    Ok(files)
}

/// The text of the checkout's `.git/info/exclude`, none where it is not there. One that is a link, not a plain file
/// of 64 MiB or less, or not UTF-8 text, is not read: the error is the note that says so.
pub(super) fn checkout_exclude(root: &Path) -> Result<String, String> {
    let exclude = line(&git(root, &["rev-parse", "--git-path", "info/exclude"], &[], None)?);
    let exclude = if Path::new(&exclude).is_absolute() {
        PathBuf::from(exclude)
    } else {
        root.join(exclude)
    };
    let not_read = |why: &dyn std::fmt::Display| {
        format!(
            "the checkout's {} was not read, and its rules are not applied: {}",
            exclude.display(),
            why
        )
    };
    match fs::symlink_metadata(&exclude) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(not_read(&error)),
        Ok(found) if found.file_type().is_symlink() => Err(not_read(&"it is a link")),
        Ok(found) if !found.is_file() || found.len() > 64 * 1024 * 1024 => {
            Err(not_read(&"it is not a plain file of 64 MiB or less"))
        }
        Ok(_) => crate::bounded::read_plain(&exclude, 64 * 1024 * 1024)
            .map_err(|fault| fault.to_string())
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_string()))
            .map_err(|why| not_read(&why)),
    }
}

/// The ignore rules of the checkout as one exclude file for the view (#662): the checkout's `.git/info/exclude`
/// first, then every `.gitignore` of `head`, the shallower before the deeper, as a later rule wins in one file and a
/// deeper `.gitignore` wins in the checkout. A rule of a `.gitignore` below the top keeps its folder (`scoped`).
/// An exclude that cannot be read is left out: the take-back reads it again, and says so. `.watchbill/plans/` is let
/// through at the end.
fn view_exclude(root: &Path, head: &str) -> Result<Vec<u8>, String> {
    let mut text = checkout_exclude(root).unwrap_or_default().into_bytes();
    if !text.is_empty() && !text.ends_with(b"\n") {
        text.push(b'\n');
    }
    let mut files = ignore_files(root, head)?;
    files.sort_by_key(|(found, _)| found.len());
    for (found, blob) in files {
        text.extend(scoped(&found[..found.len() - 1], &blob));
    }
    // The plan's folder, that `wb init` has the checkout ignore, is the view's work, as the take-back has it (#404):
    // it is not ignored by this file.
    text.extend(format!("!/{}\n", crate::issue::IGNORED).as_bytes());
    Ok(text)
}

/// The rules of a `.gitignore` in `folder`, as they read in an exclude file of the top with the effect they have
/// there: a rule with a `/` before its end holds from that folder, `src/.gitignore`'s `/x` and `a/b` as `/src/x` and
/// `/src/a/b`, and one without holds at any depth below it, `*.o` as `/src/**/*.o`. A `!` stays in front. A blank
/// line and a comment are left out, and trailing spaces are taken off as git takes them off. A folder whose name has
/// a line break cannot be written so, and its rules are left out.
fn scoped(folder: &[String], blob: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if folder.iter().any(|part| part.contains(['\n', '\r'])) {
        return out;
    }
    let mut prefix = Vec::new();
    for part in folder {
        prefix.push(b'/');
        for byte in part.bytes() {
            if matches!(byte, b'*' | b'?' | b'[' | b'\\') {
                prefix.push(b'\\');
            }
            prefix.push(byte);
        }
    }
    let blob = blob.strip_prefix(b"\xef\xbb\xbf").unwrap_or(blob);
    for raw in blob.split(|byte| *byte == b'\n') {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.first() == Some(&b'#') {
            continue;
        }
        let rule = trimmed(raw);
        let (negated, pattern) = match rule.strip_prefix(b"!") {
            Some(pattern) => (true, pattern),
            None => (false, rule),
        };
        let body = pattern.strip_suffix(b"/").unwrap_or(pattern);
        if body.is_empty() {
            continue;
        }
        if negated {
            out.push(b'!');
        }
        out.extend(&prefix);
        if body.contains(&b'/') {
            if !pattern.starts_with(b"/") {
                out.push(b'/');
            }
        } else if !prefix.is_empty() {
            out.extend(b"/**/");
        }
        out.extend(pattern);
        out.push(b'\n');
    }
    out
}

/// A rule without its trailing spaces, as git takes them off: a space after a `\` stays.
fn trimmed(line: &[u8]) -> &[u8] {
    let mut space = None;
    let mut at = 0;
    while at < line.len() {
        if line[at] == b' ' {
            space.get_or_insert(at);
        } else {
            if line[at] == b'\\' {
                at += 1;
            }
            if at >= line.len() {
                break;
            }
            space = None;
        }
        at += 1;
    }
    &line[..space.unwrap_or(line.len())]
}
