//! Taking back what a session did: the take-back, the work left in the view, and what is said of it.

use super::commits::{commits, subject_capped, uncommitted, Store};
use super::git::{bounded, deadline, git, line, run_git, run_git_status};
use super::make::{remove, View};
use super::vet::Allowed;
use crate::starter::parts;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What was done with the commits of a view.
#[derive(Debug, Default)]
pub struct Back {
    /// Each commit put on the branch: its name there and its subject.
    pub taken: Vec<(String, String)>,
    /// The commit of the view that each of `taken` was made from, in the same order (#277).
    pub from: Vec<String>,
    /// The commit refused, its subject and why.
    pub refused: Option<(String, String, String)>,
    /// The commits after the one refused, not taken: each its name in the view and its subject.
    pub after: Vec<(String, String)>,
    /// What `wb` passed over in reading the rules, said on standard error.
    pub notes: Vec<String>,
    /// The paths left uncommitted in the view.
    pub uncommitted: Vec<String>,
    /// Why nothing of the view could be taken back, when it could not.
    pub failed: Option<String>,
}

impl Back {
    /// Whether all of the view's work is on the branch: nothing refused, failed or left uncommitted.
    pub fn all_taken(&self) -> bool {
        self.refused.is_none() && self.after.is_empty() && self.uncommitted.is_empty() && self.failed.is_none()
    }

    /// Whether anything was refused, or could not be taken back: `wb` then ends with 1.
    pub fn refused_any(&self) -> bool {
        self.refused.is_some() || self.failed.is_some()
    }

    /// The file `back` of the session's folder, with the last line `view: removed` or `view: kept <folder>`.
    pub fn text(&self, kept: Option<&Path>) -> String {
        let mut text = String::new();
        for (at, (commit, subject)) in self.taken.iter().enumerate() {
            text.push_str(&format!("taken: {} {}\n", commit, subject));
            if let Some(from) = self.from.get(at) {
                text.push_str(&format!("took: {} {}\n", from, commit));
            }
        }
        if let Some((commit, subject, why)) = &self.refused {
            text.push_str(&format!("refused: {} {}: {}\n", commit, subject, why));
        }
        for (commit, subject) in &self.after {
            text.push_str(&format!("not taken: {} {}\n", commit, subject));
        }
        for path in &self.uncommitted {
            text.push_str(&format!("uncommitted: {}\n", crate::issue::shown(path)));
        }
        if let Some(why) = &self.failed {
            text.push_str(&format!("failed: {}\n", crate::issue::shown(why)));
        }
        match kept {
            Some(folder) => text.push_str(&format!("view: kept {}\n", folder.display())),
            None => text.push_str("view: removed\n"),
        }
        text
    }
}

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

/// A check of the commits a take-back would put on the branch, before any is (#406, the review of #438): each the
/// commit of the view, its subject and the paths it changes. Where it refuses, nothing is taken, the first commit is
/// refused with its words, and the view is kept.
pub type Vet<'a> = dyn Fn(&[(String, String, Vec<String>)]) -> Result<(), String> + 'a;

/// Takes the work of the session back from `view` to the checkout at `root`: each commit, in order, while it
/// keeps to what is `allowed`, then the paths left uncommitted. A commit that does not is refused, and none after it is
/// taken. What is said goes to `err`, after `name`; `list` is where the whole list of paths left is written. `at` is
/// the commit of the view's branch when the view was made, or none where it was not there, as `make_onto` gave it:
/// the branch is found so, or nothing is taken (#296).
#[allow(clippy::too_many_arguments)]
pub fn take_back(
    name: &str,
    root: &str,
    view: &View,
    at: Option<&str>,
    allowed: &Allowed,
    build_files: &[String],
    list: Option<&Path>,
    vet: Option<&Vet>,
    err: &mut dyn Write,
) -> Back {
    take_back_in(
        name,
        root,
        view,
        allowed,
        build_files,
        list,
        Taken::AtTheEnd(at.map(str::to_string)),
        vet,
        err,
    )
}

/// When a take-back is made, and what it finds the branch at.
pub(super) enum Taken {
    /// At the end of the session: the branch is as the view was made with it, at this commit or not there.
    AtTheEnd(Option<String>),
    /// After the session (#223), the number of commits that was said.
    Later(usize, Vec<String>),
}

impl Taken {
    pub(super) fn later(&self) -> Option<usize> {
        match self {
            Taken::Later(count, _) => Some(*count),
            Taken::AtTheEnd(_) => None,
        }
    }

    /// The commits of the view that an earlier take-back put on the branch (#277).
    pub(super) fn already(&self) -> &[String] {
        match self {
            Taken::Later(_, already) => already,
            Taken::AtTheEnd(_) => &[],
        }
    }
}

/// The time a whole take-back may take, besides the 60 seconds of each git run.
const TAKE_BACK_DEADLINE: std::time::Duration = std::time::Duration::from_secs(300);

/// The same for a view kept after its session (#223), by a person who runs `wb start <role> <plan> --take-back`:
/// the checkout's `HEAD` need not be the commit the view was made from. It may be a descendant of it whose changes
/// touch none of the paths that a commit of the view changes; the commits then go on top of it. The branch must be
/// the view's. Every git run ends within a bound, for a view is hostile.
pub fn take_back_later(
    name: &str,
    root: &str,
    view: &View,
    changes: &[String],
    build_files: &[String],
    expected: usize,
    list: Option<&Path>,
    err: &mut dyn Write,
) -> Back {
    take_back_later_of(
        name,
        root,
        view,
        &Allowed::Changes(changes.to_vec()),
        build_files,
        expected,
        &[],
        list,
        None,
        err,
    )
}

/// The same, with what may come back as `allowed` (#202), and the commits of the view that an earlier take-back put on
/// the branch, which are not taken again (#277).
#[allow(clippy::too_many_arguments)]
pub fn take_back_later_of(
    name: &str,
    root: &str,
    view: &View,
    allowed: &Allowed,
    build_files: &[String],
    expected: usize,
    already: &[String],
    list: Option<&Path>,
    vet: Option<&Vet>,
    err: &mut dyn Write,
) -> Back {
    let _bound = bounded(std::time::Duration::from_secs(60));
    let _deadline = deadline(TAKE_BACK_DEADLINE, "take-back");
    take_back_in(
        name,
        root,
        view,
        allowed,
        build_files,
        list,
        Taken::Later(expected, already.to_vec()),
        vet,
        err,
    )
}

#[allow(clippy::too_many_arguments)]
fn take_back_in(
    name: &str,
    root: &str,
    view: &View,
    allowed: &Allowed,
    build_files: &[String],
    list: Option<&Path>,
    taken: Taken,
    vet: Option<&Vet>,
    err: &mut dyn Write,
) -> Back {
    let mut back = Back::default();
    let store = match Store::new(view) {
        Ok(store) => store,
        Err(why) => {
            back.failed = Some(why);
            return said(name, view, back, list, err);
        }
    };
    if let Err(why) = commits(root, view, &store.path, allowed, build_files, &taken, vet, &mut back) {
        back.failed = Some(why);
    }
    match uncommitted(root, &store.path, &view.folder, &view.head, &mut back.notes) {
        // What the planner leaves beside its plan's file can never come back: it stays in the view, and goes with
        // it (#295).
        Ok(found) => match allowed {
            Allowed::IssueFile(file) => {
                back.uncommitted = found.into_iter().filter(|path| parts(path) == parts(file)).collect()
            }
            _ => back.uncommitted = found,
        },
        Err(why) => {
            if back.failed.is_none() {
                back.failed = Some(format!(
                    "what is left uncommitted in the view could not be read: {}",
                    why
                ));
            }
        }
    }
    drop(store);
    said(name, view, back, list, err)
}

/// What a kept view holds that is not on the branch (#222), read as `take_back` reads a view and through a
/// repository of `wb`'s own, never with the settings of the view: the commits of the view after the one it was made
/// with (the first 200, the first parent only), each its name and subject, and the paths left uncommitted. Reads only.
/// A commit named in `taken` was put on the branch by a take-back, and is not listed (#277).
pub fn work_left(root: &str, view: &View, taken: &[String]) -> Result<Left, String> {
    // Every git run here ends after 3 seconds: a view is hostile, and git may wait for ever on what it holds. All of
    // them end within one deadline for the view (#265).
    let _bound = bounded(test_seconds("WB_TEST_RUN_BOUND").unwrap_or(std::time::Duration::from_secs(3)));
    let _deadline = deadline(
        test_seconds("WB_TEST_VIEW_DEADLINE").unwrap_or(VIEW_DEADLINE),
        "read of the view",
    );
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
    let head = head_of(&view.folder.join(".git"))?;
    // The commits are read through the checkout's own repository, with the view's objects as alternates: nothing is
    // written, and no setting of the view is read.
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
    let on = |args: &[&str]| run_git(None, &before, args, &env, None);
    let mut commits: Vec<(String, String)> = Vec::new();
    let mut more = 0;
    if head != view.base {
        // Git ends with 1 where the commit is not an ancestor; any other end (128 for an object it cannot read, a
        // time-out) is said as what it is.
        let ran = run_git_status(
            None,
            &before,
            &["merge-base", "--is-ancestor", &view.base, &head],
            &env,
            None,
        )?;
        match ran.code {
            0 => {}
            1 => {
                return Err(format!(
                    "the view's HEAD, {}, does not come from the commit the view was made with",
                    short(&head)
                ))
            }
            _ => return Err(ran.said),
        }
        let range = format!("{}..{}", view.base, head);
        let listed = on(&["rev-list", "--first-parent", "--reverse", &range])?;
        let listed = String::from_utf8_lossy(&listed);
        let all: Vec<&str> = listed
            .lines()
            .filter(|commit| is_object(commit) && !taken.iter().any(|done| done == commit))
            .collect();
        more = all.len().saturating_sub(MOST_COMMITS);
        for commit in all.into_iter().take(MOST_COMMITS) {
            commits.push((commit.to_string(), subject_capped(&on, commit)?));
        }
    }
    let store = Store::new(view)?;
    let mut notes = Vec::new();
    let uncommitted = uncommitted(root, &store.path, &view.folder, &view.head, &mut notes)?;
    Ok(Left {
        commits,
        more,
        uncommitted,
    })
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

/// The most commits of a kept view that are named.
const MOST_COMMITS: usize = 200;

/// What `work_left` found.
#[derive(Debug)]
pub struct Left {
    /// The first commits of the view not taken, each its name and subject.
    pub commits: Vec<(String, String)>,
    /// How many more commits there are than are named.
    pub more: usize,
    /// The paths left uncommitted.
    pub uncommitted: Vec<String>,
}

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

/// Reads the header of every commit, tree and file the view's commits add, before a take-back starts, so that an
/// object git would wait for fails here, within 3 seconds per run, and not later in the take (#223).
pub fn objects_readable(root: &str, view: &View) -> Result<(), String> {
    let _bound = bounded(test_seconds("WB_TEST_RUN_BOUND").unwrap_or(std::time::Duration::from_secs(3)));
    let _deadline = deadline(
        test_seconds("WB_TEST_VIEW_DEADLINE").unwrap_or(VIEW_DEADLINE),
        "read of the view",
    );
    let head = head_of(&view.folder.join(".git"))?;
    if head == view.base {
        return Ok(());
    }
    let listed = on_view(
        root,
        view,
        &[
            "rev-list",
            "--objects",
            "--first-parent",
            &format!("{}..{}", view.base, head),
        ],
        None,
    )?;
    let names: Vec<u8> = String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|entry| entry.split(' ').next().filter(|name| is_object(name)))
        .flat_map(|name| format!("{}\n", name).into_bytes())
        .collect();
    // The header is read where the take reads it, in `wb`'s own store with the view as its only alternate: an object
    // the checkout holds too is checked from the view's copy, which is the one the take reads (#265).
    let store = Store::new(view)?;
    let checked = git(&store.path, &["cat-file", "--batch-check"], &[], Some(&names))?;
    if String::from_utf8_lossy(&checked)
        .lines()
        .any(|entry| entry.ends_with(" missing"))
    {
        return Err("an object of the view's commits is missing".to_string());
    }
    Ok(())
}

/// Paths as `wb` says them, each with its control characters escaped (#167), joined by commas.
fn shown_all(paths: &[String]) -> String {
    paths
        .iter()
        .map(|path| crate::issue::shown(path))
        .collect::<Vec<_>>()
        .join(", ")
}

/// How many paths left uncommitted are named on the terminal; the whole list is in the file `back`.
pub(super) const SHOWN: usize = 20;

/// Says what was taken back and what was not, and removes the view when all of it was taken; else it is kept,
/// and named.
fn said(name: &str, view: &View, back: Back, list: Option<&Path>, err: &mut dyn Write) -> Back {
    for note in &back.notes {
        let _ = writeln!(err, "{}: {}", name, note);
    }
    for (commit, subject) in &back.taken {
        let _ = writeln!(
            err,
            "{}: taken onto {}: {} {}",
            name,
            view.branch_name(),
            short(commit),
            subject
        );
    }
    if let Some((commit, subject, why)) = &back.refused {
        crate::refusal::limit(
            err,
            name,
            format_args!(
                "refused, and not taken: the commit {} \"{}\" of the view: {}",
                short(commit),
                subject,
                why
            ),
        );
    }
    for (commit, subject) in &back.after {
        let _ = writeln!(
            err,
            "{}: not taken: the commit {} \"{}\" of the view",
            name,
            short(commit),
            subject
        );
    }
    if back.uncommitted.len() > SHOWN {
        let place = list
            .map(|file| file.display().to_string())
            .unwrap_or_else(|| "the file `back` of the session's folder".to_string());
        crate::refusal::limit(
            err,
            name,
            format_args!(
                "{} paths left uncommitted in the view, and not taken; the first {}: {}. The whole list is in {}",
                back.uncommitted.len(),
                SHOWN,
                shown_all(&back.uncommitted[..SHOWN]),
                place
            ),
        );
    } else if !back.uncommitted.is_empty() {
        crate::refusal::limit(
            err,
            name,
            format_args!(
                "left uncommitted in the view, and not taken: {}",
                shown_all(&back.uncommitted)
            ),
        );
    }
    if let Some(why) = &back.failed {
        crate::refusal::limit(err, name, crate::issue::shown(why));
    }
    back
}

/// Removes the view when all of its work was taken back, and keeps it otherwise. What it did is said; the result
/// is the folder kept, or none.
pub fn tidy(name: &str, view: &View, back: &Back, err: &mut dyn Write) -> Option<PathBuf> {
    if back.all_taken() {
        match remove(&view.folder) {
            Ok(()) => return None,
            Err(error) => {
                let _ = writeln!(
                    err,
                    "{}: the view {} could not be removed: {}",
                    name,
                    view.folder.display(),
                    error
                );
                return Some(view.folder.clone());
            }
        }
    }
    let _ = writeln!(
        err,
        "{}: the view is kept, with what was not taken back: {}",
        name,
        view.folder.display()
    );
    Some(view.folder.clone())
}

/// Whether `commit` is a commit of the repository at `root`: a view made from another repository is not this one's (#176).
pub fn in_repository(root: &str, commit: &str) -> bool {
    is_object(commit)
        && git(
            Path::new(root),
            &["cat-file", "-e", &format!("{}^{{commit}}", commit)],
            &[],
            None,
        )
        .is_ok()
}

/// Removes a view that no session ran in.
pub fn discard(view: &View) {
    let _ = remove(&view.folder);
}

// ---- `wb view` (#173): what a view holds, read without making it ----
