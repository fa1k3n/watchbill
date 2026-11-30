//! The small helpers that every part of the view reads: names, small files, the view's `HEAD`, and git run on its objects.

use super::git::{git, line, run_git};
use super::make::View;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

/// A name of an object: 40 or 64 small hexadecimal digits.
pub(crate) fn is_object(name: &str) -> bool {
    (name.len() == 40 || name.len() == 64) && name.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// The most a small file of a view or of the lines of a start is read.
const MOST_BYTES: u64 = crate::bounded::TEXT_CAP;

/// A small file, read as it is by the one reader (`bounded::read_plain`): a plain file of 1 MiB or less, never
/// through a link, never waiting. What is not, or is not text, is none.
pub(crate) fn small_file(path: &Path) -> Option<String> {
    String::from_utf8(crate::bounded::read_plain(path, MOST_BYTES).ok()?).ok()
}

/// The commit the view's `HEAD` names, read from the files of its `.git`, without git: a branch, loose or packed,
/// or a commit named in `HEAD` itself.
pub(crate) fn head_of(git_dir: &Path) -> Result<String, String> {
    let none = || "the view's HEAD names no commit".to_string();
    let head = small_file(&git_dir.join("HEAD")).ok_or_else(none)?;
    let head = head.trim_end();
    let Some(name) = head.strip_prefix("ref: ") else {
        return if is_object(head) {
            Ok(head.to_string())
        } else {
            Err(none())
        };
    };
    let plain = name.starts_with("refs/heads/")
        && name
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.contains(".."));
    if !plain {
        return Err(none());
    }
    if let Some(loose) = small_file(&git_dir.join(name)) {
        let loose = loose.trim();
        return if is_object(loose) {
            Ok(loose.to_string())
        } else {
            Err(none())
        };
    }
    let packed = small_file(&git_dir.join("packed-refs")).unwrap_or_default();
    packed
        .lines()
        .find_map(|line| {
            line.split_once(' ')
                .filter(|(_, found)| *found == name)
                .map(|(object, _)| object.to_string())
        })
        .filter(|object| is_object(object))
        .ok_or_else(none)
}

/// A short name of a commit, as a person reads it.
pub(crate) fn short(commit: &str) -> &str {
    &commit[..commit.len().min(12)]
}

/// A time in whole seconds that a test sets by the variable `name`, so that a test does not race a bound of `wb`
/// (#279). It is read only by a build with debug assertions, which `cargo test` makes; `cargo build --release`, as the
/// RPM builds `wb`, has no code that reads it, so no value changes `wb` as installed.
#[cfg(debug_assertions)]
pub(super) fn test_seconds(name: &str) -> Option<std::time::Duration> {
    std::env::var(name)
        .ok()?
        .parse()
        .ok()
        .filter(|seconds| *seconds > 0)
        .map(std::time::Duration::from_secs)
}

#[cfg(not(debug_assertions))]
pub(super) fn test_seconds(_name: &str) -> Option<std::time::Duration> {
    None
}

/// The time `wb` may spend on reading one kept view, besides the bound of each git run (#265).
pub(super) const VIEW_DEADLINE: std::time::Duration = std::time::Duration::from_secs(20);

/// A git run on the objects of a view, as `work_left` makes it: through the checkout's own repository with the view's
/// objects as alternates, and no setting read. The caller holds the bound.
pub(super) fn on_view(root: &str, view: &View, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let objects = view.folder.join(".git").join("objects");
    match fs::symlink_metadata(&objects) {
        Ok(found) if found.is_dir() => {}
        _ => {
            return Err(format!(
                "{} is not the folder it was made as, and nothing of the view is read through it",
                objects.display()
            ))
        }
    }
    let gitdir = line(&git(Path::new(root), &["rev-parse", "--absolute-git-dir"], &[], None)?);
    let env = [
        ("GIT_ALTERNATE_OBJECT_DIRECTORIES", objects.as_path()),
        ("GIT_CONFIG_NOSYSTEM", Path::new("1")),
        ("GIT_CONFIG_GLOBAL", Path::new("/dev/null")),
        ("GIT_ATTR_NOSYSTEM", Path::new("1")),
    ];
    let before = [
        OsString::from("--no-replace-objects"),
        OsString::from(format!("--git-dir={}", gitdir)),
    ];
    run_git(None, &before, args, &env, input)
}

/// How many paths left uncommitted are named on the terminal; the whole list is in the file `back`.
pub(super) const SHOWN: usize = 20;
