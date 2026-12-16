//! What the sessions of this machine leave, and `wb clean`, which brings it in or removes it (#657). A view kept with
//! work not taken back, and a session cut off (#222): a start whose `wb` was ended before its session leaves a folder of
//! its lines (`sessions`) whose `outcome` still says `running`, and a view with what the session committed in it.
//! `wb start` refuses where such a view of its issue is kept, and `wb status` counts the views left behind in one line.
//! `wb clean` brings in the work of a kept view as the end of a session does, removes the views with nothing left in
//! them, and removes the start folders of the plans that are done.
//!
//! What is read is the state folder of this machine: the folders of the lines of the starts, and the views. A view is
//! hostile: a session may have written anything into it. So nothing of it is read except through `view::work_left`,
//! which reads its objects through a repository of `wb`'s own and runs no hook and no setting of the view; the files
//! of the lines are small plain files that `wb` wrote, read with a bound, and a path in them is held to a folder
//! directly below the folder of the views.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::view::{self, View};
use crate::{issue, push, refusal};

/// The most folders of the lines that are looked at.
const MOST_FOLDERS: usize = 20_000;
/// How many sessions cut off `wb status` names.
pub const MOST_CUT_OFF: usize = 5;

/// A small plain file, read with a bound (`view::small_file`: opened first, the open file looked at, read through a cap).
fn small(path: &Path) -> Option<String> {
    view::small_file(path)
}

/// The value of the line `<name>: <value>` of a text, the first one.
fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(name).and_then(|rest| rest.strip_prefix(": ")))
}

/// The start time of a process, in clock ticks since the machine started, as `/proc/<pid>/stat` has it (field 22).
pub fn start_time(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    // The name of the program may hold spaces and brackets: the fields start after the last bracket.
    let after = &stat[stat.rfind(')')? + 1..];
    after.split_whitespace().nth(19)?.parse().ok()
}

/// Whether the process is a `wb`, by the program it runs, and, where a start time is given, the one that started
/// then: process IDs are reused.
fn is_wb(pid: u32, started: Option<u64>) -> bool {
    if pid == 0 {
        return false;
    }
    let name = match fs::read_link(format!("/proc/{}/exe", pid)) {
        Ok(path) => path
            .file_name()
            .map(|name| name.to_string_lossy().trim_end_matches(" (deleted)").to_string()),
        Err(_) => fs::read_to_string(format!("/proc/{}/comm", pid))
            .ok()
            .map(|name| name.trim().to_string()),
    };
    name.as_deref() == Some("wb") && started.is_none_or(|ticks| start_time(pid) == Some(ticks))
}

/// What a start wrote in `folder`, the file naming its view: the view's folder, the commit it was made with, the
/// commit of the checkout it was made from, the branch, and the issue.
pub fn folder_text(view: &View, issue: Option<&str>) -> Option<String> {
    let folder = view.folder.to_str()?;
    Some(format!(
        "folder: {}\nbase: {}\nhead: {}\nbranch: {}\nissue: {}\n",
        folder, view.base, view.head, view.branch, issue?
    ))
}

/// The folder of the lines of one start, as it is read.
struct Session {
    folder: PathBuf,
    role: String,
    /// The round of its stamp, or none.
    round: Option<String>,
    /// What stands after the role in its name: the issue, and `-<n>` where the folder was made again.
    rest: String,
    /// The view it names, where it names one.
    place: Option<Place>,
}

/// The view that `folder` names.
struct Place {
    view: View,
    issue: String,
}

impl Session {
    /// The last change in the view of the session, read with the paths its lines name in `view`, or why it was not read.
    /// A start whose view is of the whole tree leaves no `view` (the planner's, and that of a role with no plan's file):
    /// the whole view is looked at (#770).
    fn last_change(&self, root: &str) -> Result<view::LastChange, String> {
        let place = self
            .place
            .as_ref()
            .ok_or_else(|| "its session left no file `folder`".to_string())?;
        let list = self.folder.join("view");
        let is_whole =
            matches!(fs::symlink_metadata(&list), Err(error) if error.kind() == std::io::ErrorKind::NotFound);
        if is_whole {
            return view::last_change(root, &place.view, None);
        }
        let paths: Vec<String> = small(&list)
            .ok_or_else(|| "the list of the paths of the view could not be read".to_string())?
            .lines()
            .map(str::to_string)
            .collect();
        view::last_change(root, &place.view, Some(&paths))
    }

    /// Whether the start was for `issue`.
    fn is_for(&self, issue: &str) -> bool {
        if let Some(place) = &self.place {
            return place.issue == issue;
        }
        self.rest == issue
            || self
                .rest
                .strip_prefix(issue)
                .and_then(|more| more.strip_prefix('-'))
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    }

    fn round(&self) -> String {
        self.round.clone().unwrap_or_else(|| "?".to_string())
    }

    /// Whether `outcome` still says `running`: `Some(true)` where the `wb` that wrote it is alive (the session runs),
    /// `Some(false)` where it is not (the session was cut off), none where it says anything else.
    fn running(&self) -> Option<bool> {
        let outcome = small(&self.folder.join("outcome"))?;
        if outcome.lines().next() != Some("outcome: running") {
            return None;
        }
        let Some(pid) = value(&outcome, "pid").and_then(|pid| pid.parse::<u32>().ok()) else {
            return Some(false);
        };
        let started = value(&outcome, "started").and_then(|ticks| ticks.parse::<u64>().ok());
        Some(is_wb(pid, started))
    }

    fn cut_off(&self) -> bool {
        self.running() == Some(false)
    }
}

/// The folder of the views below the state folder.
fn views_of(state: &Path) -> PathBuf {
    state.join("watchbill").join("views")
}

/// A view's folder as the lines name it: directly below the folder of the views, and a folder that is not a link.
fn held_folder(state: &Path, folder: &str) -> Option<PathBuf> {
    let path = PathBuf::from(folder);
    let views = views_of(state);
    let plain =
        path.parent() == Some(views.as_path()) && path.file_name().is_some_and(|name| name != "." && name != "..");
    (plain && fs::symlink_metadata(&path).ok()?.is_dir()).then_some(path)
}

fn place_of(state: &Path, text: &str) -> Option<Place> {
    let folder = held_folder(state, value(text, "folder")?)?;
    Some(Place {
        view: View {
            folder,
            ..named_view(text)?
        },
        issue: value(text, "issue")?.to_string(),
    })
}

/// The view as the lines of a start name it, whether its folder is still there or not: only its commits and its branch
/// are checked.
fn named_view(text: &str) -> Option<View> {
    let (folder, base, head, branch) = (
        value(text, "folder")?,
        value(text, "base")?,
        value(text, "head")?,
        value(text, "branch")?,
    );
    if !view::is_object(base) || !view::is_object(head) || !branch.starts_with("refs/heads/") {
        return None;
    }
    Some(View {
        folder: PathBuf::from(folder),
        base: base.to_string(),
        head: head.to_string(),
        branch: branch.to_string(),
    })
}

/// The folders of the lines of the starts below the state folder, newest first, of `issue` where one is given.
fn sessions(state: &Path, issue: Option<&str>) -> Vec<Session> {
    let below = state.join("watchbill").join("sessions");
    match fs::symlink_metadata(&below) {
        Ok(found) if found.is_dir() => {}
        _ => return Vec::new(),
    }
    let Ok(entries) = fs::read_dir(&below) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .take(MOST_FOLDERS)
        .collect();
    names.sort();
    names.reverse();
    let mut found = Vec::new();
    for name in names {
        // `<time>-<role>-<plan>`: the time is written `2026-11-22T100000Z`, so it ends at the first `Z-`.
        let Some((_time, after)) = name.split_once("Z-") else {
            continue;
        };
        let Some((role, rest)) = after.split_once('-') else {
            continue;
        };
        let folder = below.join(&name);
        if !fs::symlink_metadata(&folder).is_ok_and(|found| found.is_dir()) {
            continue;
        }
        let stamp = small(&folder.join("stamp")).unwrap_or_default();
        let first = stamp.lines().next().unwrap_or_default();
        let round = first
            .strip_prefix(&format!("[stamp] {} round ", role))
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            .map(str::to_string);
        let place = small(&folder.join("folder")).and_then(|text| place_of(state, &text));
        let session = Session {
            folder,
            role: role.to_string(),
            round,
            rest: rest.to_string(),
            place,
        };
        if issue.is_none_or(|issue| session.is_for(issue)) {
            found.push(session);
        }
    }
    found
}

/// A view kept with work not taken back.
#[derive(Debug)]
pub struct Kept {
    pub role: String,
    pub round: String,
    pub folder: PathBuf,
    /// The commits not taken: each its name and its subject (and, for a commit refused, why).
    pub commits: Vec<(String, String)>,
    /// The whole names of those commits, in the same order, where they are known (#282).
    pub fulls: Vec<String>,
    /// How many more commits there are than are named (#265).
    pub more: usize,
    /// The paths left uncommitted, each written escaped.
    pub uncommitted: Vec<String>,
    /// The same paths as they are, not escaped, where they are known (#378): `wb status --format json` writes them.
    pub raw_uncommitted: Vec<String>,
    /// Why the view could not be read, where it could not: what it holds is then not known.
    pub unread: Option<String>,
}

/// The lines of `back` that a take-back left last: those after the last line `take-back`, or all of it.
fn section(back: &str) -> String {
    let (mut start, mut at) = (0, 0);
    for line in back.split_inclusive('\n') {
        at += line.len();
        if line.trim_end_matches('\n') == "take-back" {
            start = at;
        }
    }
    back[start..].to_string()
}

/// The commits of the view that the take-backs of a start put on the branch (#277): the first word of each line `took:`
/// of its file `back`, where it is the name of an object.
pub fn taken_of(folder: &Path) -> Vec<String> {
    let Some(back) = small(&folder.join("back")) else {
        return Vec::new();
    };
    back.lines()
        .filter_map(|line| line.strip_prefix("took: ")?.split(' ').next())
        .filter(|commit| view::is_object(commit))
        .map(str::to_string)
        .collect()
}

/// The view that `session` kept, where it kept one with work in it.
///
/// A session that runs, with its `wb` alive, is skipped: its view is the session's own, and is not read. With `look`
/// false no git is run on any view: a view that git would have to read is counted, as `not looked at`.
fn kept_of(root: &str, state: &Path, session: &Session, look: bool) -> Option<Kept> {
    if session.running() == Some(true) {
        return None;
    }
    let made = |folder: PathBuf, commits, uncommitted, unread| Kept {
        role: session.role.clone(),
        round: session.round(),
        folder,
        commits,
        fulls: Vec::new(),
        more: 0,
        uncommitted,
        raw_uncommitted: Vec::new(),
        unread,
    };
    let back = small(&session.folder.join("back"));
    // A take-back appends its lines after a line `take-back` (#223): only they say what is left.
    let back = back.as_deref().map(section);
    let back = back.as_deref();
    // A start that ended with its view kept says so in `back`, and what was not taken.
    if let Some(back) = back.filter(|back| !back.lines().any(|line| line.starts_with("failed: "))) {
        let folder = held_folder(state, back.lines().last()?.strip_prefix("view: kept ")?)?;
        let mut commits = Vec::new();
        let mut fulls: Vec<String> = Vec::new();
        let mut uncommitted = Vec::new();
        let mut raw_uncommitted: Vec<String> = Vec::new();
        for line in back.lines() {
            if let Some(rest) = line
                .strip_prefix("refused: ")
                .or_else(|| line.strip_prefix("not taken: "))
            {
                let (commit, subject) = rest.split_once(' ').unwrap_or((rest, ""));
                commits.push((view::short(commit).to_string(), subject.to_string()));
                fulls.push(commit.to_string());
            } else if let Some(path) = line.strip_prefix("uncommitted: ") {
                uncommitted.push(path.to_string());
                raw_uncommitted.push(path.to_string());
            }
        }
        // The view is read too, where it can be: a commit made in it after a take-back is named by no line of `back`
        // (#277). What `back` names stays as it says; a commit it does not name is added, the ones taken not.
        let mut more = 0;
        let mut unread = None;
        if look {
            if let Some(place) = &session.place {
                match view::work_left(root, &place.view, &taken_of(&session.folder)) {
                    Ok(left) => {
                        for (whole, subject) in left.commits {
                            let commit = view::short(&whole).to_string();
                            if !commits.iter().any(|(named, _)| *named == commit) {
                                commits.push((commit, subject));
                                fulls.push(whole);
                            }
                        }
                        more = left.more;
                        // The paths the view holds now, beside those `back` names (#176): one written after a take-back
                        // is named by no line of `back`.
                        for path in &left.uncommitted {
                            let shown = crate::issue::shown(path);
                            if !uncommitted.contains(&shown) {
                                uncommitted.push(shown);
                                raw_uncommitted.push(path.clone());
                            }
                        }
                    }
                    // Not read: what `back` names stays, and nothing is said of what the view may hold besides.
                    Err(why) => unread = Some(crate::issue::shown(&why)),
                }
            }
        }
        return (!commits.is_empty() || !uncommitted.is_empty()).then(|| Kept {
            more,
            fulls,
            raw_uncommitted,
            ..made(folder, commits, uncommitted, unread)
        });
    }
    // No `back`, or one that failed: the view is read, as the file `folder` names it.
    let folder_of_back = back
        .and_then(|back| back.lines().last()?.strip_prefix("view: kept "))
        .and_then(|folder| held_folder(state, folder));
    let not_looked_at = |folder: PathBuf| made(folder, Vec::new(), Vec::new(), Some("not looked at".to_string()));
    if !look {
        return session
            .place
            .as_ref()
            .map(|place| place.view.folder.clone())
            .or(folder_of_back)
            .map(not_looked_at);
    }
    let Some(place) = &session.place else {
        return folder_of_back.map(|folder| {
            made(
                folder,
                Vec::new(),
                Vec::new(),
                Some("it was not read: its session left no file `folder`".to_string()),
            )
        });
    };
    match view::work_left(root, &place.view, &taken_of(&session.folder)) {
        Ok(left) => {
            let fulls: Vec<String> = left.commits.iter().map(|(commit, _)| commit.clone()).collect();
            let commits: Vec<(String, String)> = left
                .commits
                .into_iter()
                .map(|(commit, subject)| (view::short(&commit).to_string(), subject))
                .collect();
            let uncommitted: Vec<String> = left.uncommitted.iter().map(|path| crate::issue::shown(path)).collect();
            let raw_uncommitted = left.uncommitted.clone();
            (!commits.is_empty() || !uncommitted.is_empty()).then(|| Kept {
                more: left.more,
                fulls,
                raw_uncommitted,
                ..made(place.view.folder.clone(), commits, uncommitted, None)
            })
        }
        Err(why) => Some(made(
            place.view.folder.clone(),
            Vec::new(),
            Vec::new(),
            Some(crate::issue::shown(&why)),
        )),
    }
}

/// The view that a take-back takes (#223).
pub struct ToTake {
    /// The folder of the lines of the start that kept it.
    pub session: PathBuf,
    pub role: String,
    pub round: String,
    pub view: View,
}

/// The newest view of `role` for `issue` that is kept and that the lines of its start name, for a take-back. A
/// session that runs, with its `wb` alive, is not taken from: the error says so.
pub fn find(state: &Path, role: &str, issue: &str) -> Result<ToTake, String> {
    let mut runs = false;
    for session in sessions(state, Some(issue)) {
        if session.role != role {
            continue;
        }
        let Some(place) = &session.place else { continue };
        if session.running() == Some(true) {
            runs = true;
            continue;
        }
        return Ok(ToTake {
            session: session.folder.clone(),
            role: session.role.clone(),
            round: session.round(),
            view: place.view.clone(),
        });
    }
    let issue = crate::issue::shown(issue);
    if runs {
        return Err(format!(
            "the session of the {} for plan {} still runs, and its view is not taken back while it does",
            role, issue
        ));
    }
    Err(format!(
        "no kept view of the {} for plan {}",
        crate::issue::shown(role),
        issue
    ))
}

/// The views of `issue` kept with work not taken back, from any role, oldest first, each once.
pub fn scan(root: &str, state: &Path, issue: &str) -> Vec<Kept> {
    kept_all(root, state, Some(issue), true)
}

/// How many views of `issue` are kept with work, as `scan` finds them, for `--ignore-kept`: no git is run on any
/// view. A view named by `back` with work in it is counted; one named by `folder` and a `back` that failed or none
/// is counted, whatever it holds.
pub fn count(root: &str, state: &Path, issue: &str) -> usize {
    kept_all(root, state, Some(issue), false).len()
}

fn kept_all(root: &str, state: &Path, issue: Option<&str>, look: bool) -> Vec<Kept> {
    let mut found: Vec<Kept> = Vec::new();
    // Newest first: a view named by two folders is the newest one's.
    for session in sessions(state, issue) {
        if let Some(kept) = kept_of(root, state, &session, look) {
            if !found.iter().any(|one| one.folder == kept.folder) {
                found.push(kept);
            }
        }
    }
    found.reverse();
    found
}

/// A view kept on this machine for this repository, as `wb clean` chooses among them (#176, #657). Every view that a start of this repository left is one, with or without work in it.
pub struct Entry {
    pub folder: PathBuf,
    pub role: String,
    pub round: String,
    pub issue: String,
    /// Why it was kept, in words, from the file `back` of its session.
    pub why: String,
    /// What is left in it, where something is, or where it could not be read (`unread`).
    pub work: Option<Kept>,
    /// Whether the session's `wb` is alive: the view is the session's own, and is not read.
    pub runs: bool,
    /// Whether the session's `outcome` says that it ended (and not `running`, nor missing).
    pub ended: bool,
    /// Whether the session was cut off: its `outcome` says `running` and its `wb` is gone.
    pub cut_off: bool,
    /// Whether the view was read: the lines of its start name it, and what it holds was read.
    pub read: bool,
    /// Whether its job is done (#282) and every commit it holds, with nothing uncommitted, is in the default branch:
    /// what is left in it is nothing that is not already in the history.
    pub merged: bool,
    /// Whether its plan is done (#657): its work is then never brought in.
    pub done: bool,
    /// The folder of the lines of its start.
    pub session: PathBuf,
    /// The plan, as the lines of its start name it, not escaped.
    pub plan: String,
    /// The view, as the lines of its start name it, where they name one.
    pub view: Option<View>,
}

/// The most commits and the most paths that a named removal says.
const MOST_SAID: usize = 20;

/// The lines of `back` as words: why the view was kept.
fn why_of(session: &Session, back: Option<&str>, work: bool) -> String {
    let Some(back) = back else {
        return if session.cut_off() {
            "its session was cut off".to_string()
        } else {
            "its session left no `back`".to_string()
        };
    };
    let mut parts: Vec<String> = Vec::new();
    for line in back.lines() {
        if let Some(why) = line.strip_prefix("failed: ") {
            parts.push(format!("a take-back failed: {}", why));
        } else if let Some(rest) = line.strip_prefix("refused: ") {
            parts.push(format!(
                "a commit was refused: {}",
                rest.split_once(' ').map_or(rest, |(_, why)| why)
            ));
        }
    }
    if back.lines().any(|line| line.starts_with("not taken: ")) {
        parts.push("commits were not taken".to_string());
    }
    if back.lines().any(|line| line.starts_with("uncommitted: ")) {
        parts.push("paths were left uncommitted".to_string());
    }
    if parts.is_empty() {
        parts.push(if work {
            "work was left in it".to_string()
        } else {
            "nothing is left in it".to_string()
        });
    }
    crate::issue::shown(&parts.join("; "))
}

/// What is left in a view that `kept_of` found nothing in, read as it stands: a path written in it after its session
/// ended is left in it, which the lines of `back` do not say. Where it cannot be read, it is `unread`.
fn read_again(root: &str, session: &Session, place: &Place) -> Option<Kept> {
    let made = |commits, more, uncommitted, unread| Kept {
        role: session.role.clone(),
        round: session.round(),
        folder: place.view.folder.clone(),
        commits,
        fulls: Vec::new(),
        more,
        uncommitted,
        raw_uncommitted: Vec::new(),
        unread,
    };
    match view::work_left(root, &place.view, &taken_of(&session.folder)) {
        Ok(left) if left.commits.is_empty() && left.uncommitted.is_empty() => None,
        Ok(left) => {
            let fulls: Vec<String> = left.commits.iter().map(|(commit, _)| commit.clone()).collect();
            let commits = left
                .commits
                .into_iter()
                .map(|(commit, subject)| (view::short(&commit).to_string(), subject))
                .collect();
            Some(Kept {
                fulls,
                raw_uncommitted: left.uncommitted.clone(),
                ..made(
                    commits,
                    left.more,
                    left.uncommitted.iter().map(|path| crate::issue::shown(path)).collect(),
                    None,
                )
            })
        }
        Err(why) => Some(made(Vec::new(), 0, Vec::new(), Some(crate::issue::shown(&why)))),
    }
}

/// The views kept on this machine for the repository at `root`, oldest first, each once: the views of a session whose
/// checkout commit is one of this repository's, whether or not anything is left in them. A session that runs has its
/// view named, and not read.
pub fn entries(root: &str, state: &Path) -> Vec<Entry> {
    entries_of(root, state, None)
}

/// The same for the views of one plan only (#368), where `plan` is given: only the sessions of that plan are read.
pub fn entries_of(root: &str, state: &Path, plan: Option<&str>) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    for session in sessions(state, plan) {
        let running = session.running() == Some(true);
        let kept = if running {
            None
        } else {
            kept_of(root, state, &session, true)
        };
        // A view that `kept_of` finds nothing in is read once more as it stands: a path written in it after its
        // session ended is left in it, which the lines of `back` do not say.
        let kept = match (kept, &session.place) {
            (None, Some(place)) if !running => read_again(root, &session, place),
            (kept, _) => kept,
        };
        let folder = match (&kept, &session.place) {
            (Some(kept), _) => kept.folder.clone(),
            (None, Some(place)) => place.view.folder.clone(),
            (None, None) => continue,
        };
        if found.iter().any(|one| one.folder == folder) {
            continue;
        }
        if let Some(place) = &session.place {
            if !view::in_repository(root, &place.view.head) {
                continue;
            }
        }
        let outcome = small(&session.folder.join("outcome"));
        let ended = outcome
            .as_deref()
            .is_some_and(|outcome| outcome.lines().next().is_some_and(|first| first != "outcome: running"));
        let back = small(&session.folder.join("back"));
        let back = back.as_deref().map(section);
        let read = !running && session.place.is_some() && kept.as_ref().is_none_or(|kept| kept.unread.is_none());
        let why = if running {
            "its session runs".to_string()
        } else {
            why_of(&session, back.as_deref(), kept.is_some())
        };
        let issue = session
            .place
            .as_ref()
            .map(|place| place.issue.clone())
            .unwrap_or_else(|| session.rest.clone());
        found.push(Entry {
            folder,
            role: session.role.clone(),
            round: session.round(),
            issue: crate::issue::shown(&issue),
            why,
            work: kept,
            runs: running,
            ended,
            cut_off: session.cut_off(),
            read,
            merged: false,
            done: false,
            session: session.folder.clone(),
            plan: issue,
            view: session.place.as_ref().map(|place| place.view.clone()),
        });
    }
    found.reverse();
    let mut done = Done::default();
    for entry in found
        .iter_mut()
        .filter(|entry| entry.read && entry.ended && !entry.runs && !entry.cut_off)
    {
        let Some(kept) = &entry.work else { continue };
        if kept.commits.is_empty() || kept.unread.is_some() {
            continue;
        }
        entry.done = done.of(root, &entry.plan);
        if kept.more > 0 || !kept.uncommitted.is_empty() {
            continue;
        }
        entry.merged = entry.done
            && kept.fulls.len() == kept.commits.len()
            && kept.fulls.iter().all(|commit| crate::status::in_default(root, commit));
    }
    found
}

/// Whether each plan is done, each worked out once in a run.
#[derive(Default)]
struct Done(Vec<(String, bool)>);

impl Done {
    fn of(&mut self, root: &str, plan: &str) -> bool {
        if let Some((_, done)) = self.0.iter().find(|(one, _)| one == plan) {
            return *done;
        }
        let done = issue::is_name(plan) && crate::status::done_of(root, plan).is_some();
        self.0.push((plan.to_string(), done));
        done
    }
}

/// How many views are left behind on this machine for the repository at `root` (#657): kept, whose session does not
/// run, of `plan` where one is given; every view `wb clean -n` names, with or without work in it. No view is read: only
/// the files of the lines of the starts, and whether the commit a view was made from is one of this repository's.
pub fn left_count(root: &str, state: &Path, plan: Option<&str>) -> usize {
    let mut found: Vec<(PathBuf, bool)> = Vec::new();
    for session in sessions(state, plan) {
        let running = session.running() == Some(true);
        let kept = if running {
            None
        } else {
            kept_of(root, state, &session, false)
        };
        let folder = match (kept, &session.place) {
            (Some(kept), _) => kept.folder,
            (None, Some(place)) => place.view.folder.clone(),
            (None, None) => continue,
        };
        if found.iter().any(|(one, _)| *one == folder) {
            continue;
        }
        if let Some(place) = &session.place {
            if !view::in_repository(root, &place.view.head) {
                continue;
            }
        }
        found.push((folder, running));
    }
    found.iter().filter(|(_, running)| !running).count()
}

/// Whether `wb clean` removes the view without being told to: its session ended, it was read, and nothing is left
/// in it, or its job is done and what it holds is in the default branch (#282). This is the one place that says so.
pub fn removable(entry: &Entry) -> bool {
    entry.read && entry.ended && !entry.runs && !entry.cut_off && (entry.work.is_none() || entry.merged)
}

/// Why a view that is named is not removed, where it is not: its session runs, or it was not read. A view with work
/// in it is removed where it is named.
pub fn not_removable_named(entry: &Entry) -> Option<String> {
    if entry.runs {
        return Some("its session still runs, and its view is the session's own".to_string());
    }
    if !entry.read {
        let why = entry
            .work
            .as_ref()
            .and_then(|kept| kept.unread.clone())
            .unwrap_or_else(|| "its session left no file `folder`".to_string());
        return Some(format!("it was not read, and what it holds is not known: {}", why));
    }
    None
}

impl Entry {
    /// What is left in the view, in words: what keeps `wb clean` from removing it, or what a named removal loses.
    /// Empty where nothing is.
    pub fn left(&self) -> String {
        if let Some(kept) = &self.work {
            let parts = kept.parts();
            if !parts.is_empty() {
                return parts.join(", ");
            }
        }
        if self.cut_off {
            return "its session was cut off".to_string();
        }
        if !self.read {
            return "it was not read".to_string();
        }
        if !self.ended {
            return "its session left no outcome".to_string();
        }
        String::new()
    }

    /// What `wb clean` says of what a named removal loses, below the line `Removing <folder>`: each commit with its
    /// short name and subject, and each path, 20 of each at most, then `and <k> more commits` or `and <k> more paths`.
    pub fn lost(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let Some(kept) = &self.work else { return lines };
        for (commit, subject) in kept.commits.iter().take(MOST_SAID) {
            lines.push(format!("  commit {} {}", commit, crate::issue::shown(subject)));
        }
        let more = (kept.commits.len() + kept.more).saturating_sub(MOST_SAID);
        if more > 0 {
            lines.push(format!("  and {} more commits", more));
        }
        for path in kept.uncommitted.iter().take(MOST_SAID) {
            lines.push(format!("  uncommitted {}", path));
        }
        let more = kept.uncommitted.len().saturating_sub(MOST_SAID);
        if more > 0 {
            lines.push(format!("  and {} more paths", more));
        }
        lines
    }
}

/// The roles whose work comes back as commits (#300): a round of another role is held to no commit.
pub const COMMIT_ROLES: [&str; 3] = ["tester", "coder", "fixer"];

/// The time that the views of the sessions that run may take in one run of `wb`, together (#770): past it no further
/// view is read, so that views that do not answer do not hold `wb status` each in its turn.
const VIEWS_TIME: std::time::Duration = std::time::Duration::from_secs(5);

/// The folders of the lines of the starts, read once (#300): `wb status` asks it for each issue.
pub struct Starts {
    sessions: Vec<Session>,
    /// How long the views read so far took.
    took: std::cell::Cell<std::time::Duration>,
}

impl Starts {
    pub fn read(state: &Path) -> Starts {
        Starts {
            sessions: sessions(state, None),
            took: std::cell::Cell::default(),
        }
    }

    /// `Session::last_change`, while the views read before it have not taken `VIEWS_TIME` together (#770).
    fn last_change(&self, session: &Session, root: &str) -> Result<view::LastChange, String> {
        if self.took.get() >= VIEWS_TIME {
            return Err(format!(
                "the views read before it took {} seconds",
                self.took.get().as_secs()
            ));
        }
        let began = std::time::Instant::now();
        let change = session.last_change(root);
        self.took.set(self.took.get() + began.elapsed());
        change
    }

    /// The sessions of `issue` that run, oldest first: at most the newest `MOST_CUT_OFF`. The view of each is read for
    /// when it last changed (`view::last_change`), with the paths its lines name in `view`, within the bounds of a read
    /// of a view, and within `VIEWS_TIME` for all of a run; nothing is written. A session whose view cannot be read is
    /// given with why, and never left out.
    pub fn running(&self, root: &str, issue: &str) -> Vec<Running> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_secs())
            .unwrap_or(0);
        let mut found: Vec<Running> = self
            .that_run(issue)
            .map(|session| {
                let outcome = small(&session.folder.join("outcome")).unwrap_or_default();
                let since = value(&outcome, "since").and_then(|since| since.parse::<u64>().ok());
                let change = since.map(|_| self.last_change(session, root));
                Running {
                    role: session.role.clone(),
                    round: session.round(),
                    ran: since.map(|since| now.saturating_sub(since)),
                    since,
                    committed: matches!(&change, Some(Ok(change)) if change.committed),
                    all_read: matches!(&change, Some(Ok(change)) if change.all_read),
                    quiet: since.zip(change).map(|(since, change)| {
                        change.map(|change| now.saturating_sub(change.newest.map_or(since, |newest| newest.max(since))))
                    }),
                }
            })
            .collect();
        found.reverse();
        found
    }

    /// The newest `MOST_CUT_OFF` sessions of `issue` that run, their `wb` alive, newest first. A session cut off is not
    /// running.
    fn that_run<'a>(&'a self, issue: &'a str) -> impl Iterator<Item = &'a Session> {
        self.sessions
            .iter()
            .filter(move |session| session.is_for(issue) && session.running() == Some(true))
            .take(MOST_CUT_OFF)
    }

    /// The sessions of `issue` that run, as `running` finds them, each as its role and round, oldest first (#704). Only
    /// the lines of each start are read, never its view.
    pub fn running_of(&self, issue: &str) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = self
            .that_run(issue)
            .map(|session| (session.role.clone(), session.round()))
            .collect();
        found.reverse();
        found
    }

    /// The rounds of `issue` that are known to have brought nothing back: of a role of `COMMIT_ROLES`, each of
    /// whose starts on this machine ended, has a file `back` that can be read, and has no line `taken:` in it,
    /// however many takes-back it holds. A round with a start that runs, with none that left a `back`, or with no
    /// start at all is not known to have brought nothing. Each round once, oldest first, as its role and number.
    pub fn empty_rounds(&self, issue: &str) -> Vec<(String, u64)> {
        let mut rounds: Vec<(String, u64, bool)> = Vec::new();
        for session in self.sessions.iter().filter(|session| session.is_for(issue)) {
            let Some(number) = session.round.as_deref().and_then(|round| round.parse::<u64>().ok()) else {
                continue;
            };
            if !COMMIT_ROLES.contains(&session.role.as_str()) {
                continue;
            }
            // Only a start that ended and left a `back` without a commit taken speaks for its round.
            let empty = session.running().is_none()
                && small(&session.folder.join("back"))
                    .is_some_and(|back| !back.lines().any(|line| line.starts_with("taken: ")));
            match rounds
                .iter_mut()
                .find(|(role, round, _)| *role == session.role && *round == number)
            {
                Some(found) => found.2 &= empty,
                None => rounds.push((session.role.clone(), number, empty)),
            }
        }
        rounds.reverse();
        rounds
            .into_iter()
            .filter(|round| round.2)
            .map(|(role, number, _)| (role, number))
            .collect()
    }
}

/// The most lines of a `back` that `came_back` gives: `wb` writes few.
const MOST_OUTCOME: usize = 20;

/// What the start of one stamp brought back, as the lines of its `back` say (#284): `None` where no start of this machine
/// holds the stamp's text (or more than one does), else its lines, at most `MOST_OUTCOME` of them, empty where it has no
/// `back` that can be read. Diagnostics: nothing is decided from them.
pub fn came_back(state: Option<&Path>, text: &str) -> Option<Vec<String>> {
    let state = state?;
    let mut found = sessions(state, None).into_iter().filter(|session| {
        small(&session.folder.join("stamp")).is_some_and(|stamp| stamp.trim_end() == text.trim_end())
    });
    let (Some(session), None) = (found.next(), found.next()) else {
        return None;
    };
    Some(
        small(&session.folder.join("back"))
            .map(|back| back.lines().take(MOST_OUTCOME).map(str::to_string).collect())
            .unwrap_or_default(),
    )
}

/// A session of an issue that was cut off: its `outcome` says `running` and its `wb` is not alive.
pub struct CutOff {
    pub role: String,
    pub round: String,
    pub folder: PathBuf,
}

/// The sessions of `issue` that were cut off, oldest first: at most the newest `MOST_CUT_OFF`.
pub fn cut_off(state: &Path, issue: &str) -> Vec<CutOff> {
    let mut found: Vec<CutOff> = sessions(state, Some(issue))
        .iter()
        .filter(|session| session.cut_off())
        .take(MOST_CUT_OFF)
        .map(|s| CutOff {
            role: s.role.clone(),
            round: s.round(),
            folder: s.folder.clone(),
        })
        .collect();
    found.reverse();
    found
}

/// The last stamp on a plan's ref that has no end that counts (#718): its session holds the plan.
pub struct Open {
    /// The stamp's commit.
    pub commit: String,
    /// Its whole message, as the lines of its start keep it in `stamp`.
    pub message: String,
    pub role: String,
    pub round: u64,
}

/// The last stamp on the plan's ref of `issue` with no end that counts, or none: none too where the ref cannot be read
/// or is not as `wb` writes it, which the checks of the ref refuse on their own.
pub fn open_stamp(root: &str, issue: &str) -> Option<Open> {
    let ledger = crate::stamps::read(root, issue).ok()?;
    if ledger.broken.is_some() {
        return None;
    }
    let entry = ledger.open_stamp()?;
    let (role, round) = crate::starter::role_and_round("[stamp] ", &entry.first)?;
    Some(Open {
        commit: entry.commit.clone(),
        message: entry.message.clone(),
        role,
        round,
    })
}

/// Why a start of a plan is refused while the last stamp on its ref has no end (#718).
pub enum Held {
    /// Its session runs on this machine (WB-BUILD-424): a limit, that no flag passes.
    Runs(String),
    /// No session of it runs on this machine (WB-BUILD-425): a guard, that `--ignore-held` alone passes (WB-BUILD-428).
    /// The words name the flag.
    Away(String),
}

/// The flag that passes the guard of a plan held by a round with no session on this machine (WB-BUILD-428).
pub const IGNORE_HELD: &str = "--ignore-held";

/// Why a start of `issue` is refused while the last stamp on its ref has no end (#718), or none: while its session runs
/// on this machine, the start whose `stamp` holds the stamp's text, the round, its start folder and since when
/// (WB-BUILD-424), a limit; else that the round was cut off here or runs on another machine, the take-back that ends a
/// round cut off here, and `--ignore-held`, a guard (WB-BUILD-425, WB-BUILD-428).
pub fn held(root: &str, state: Option<&Path>, issue: &str) -> Option<Held> {
    let open = open_stamp(root, issue)?;
    let round = open.round.to_string();
    let plan = issue::shown(issue);
    let role = issue::shown(&open.role);
    // The session of the stamp is the start whose `stamp` holds its text, as `stopped` finds it: a session of
    // another stamp with the same role and round, from another clone or repository, is not it (the review of #752).
    let runs = state.and_then(|state| {
        sessions(state, Some(issue)).into_iter().find(|session| {
            small(&session.folder.join("stamp")).is_some_and(|stamp| stamp.trim_end() == open.message.trim_end())
                && session.running() == Some(true)
        })
    });
    Some(match runs {
        Some(session) => {
            let since = small(&session.folder.join("outcome"))
                .and_then(|outcome| value(&outcome, "since").and_then(|since| since.parse::<u64>().ok()))
                .map_or("since a time its start did not write".to_string(), |since| {
                    format!("since {}", crate::prompt::utc(since))
                });
            Held::Runs(format!(
                "{} round {} of the plan {} runs on this machine, from the start folder {}, {}: no second session is started on the plan while it runs. Let it end, or exit it, and start again",
                role,
                round,
                plan,
                issue::shown(&session.folder.display().to_string()),
                since
            ))
        }
        None => Held::Away(format!(
            "{} round {} of the plan {} has no end on the plan's ref, and no session of it runs on this machine: it was cut off here, or it runs on another machine. Where it was cut off here, take back its view and record its end with `wb start {} {} --take-back`; where it runs on another machine, let it end there. Where its end will never come, as for a round left with no end on purpose, {} goes on without it",
            role, round, plan, role, plan, IGNORE_HELD
        )),
    })
}

/// The start on this machine of a stamp, whose session no longer runs (#718, #751).
pub struct Stopped {
    /// The folder of its lines.
    pub folder: PathBuf,
    /// The view, as its lines name it, where they do.
    pub view: Option<View>,
    /// Whether the view is still there.
    pub there: bool,
    /// Whether the session was cut off: its `outcome` still says `running`, and its `wb` is gone.
    pub cut_off: bool,
}

/// The start on this machine of the stamp `message` of `issue`, its `stamp` holding the stamp's text, where its session
/// no longer runs: it was cut off, or its `outcome` says how it went. None where it runs, or where that is not known.
pub fn stopped(state: &Path, issue: &str, message: &str) -> Option<Stopped> {
    let session = sessions(state, Some(issue)).into_iter().find(|session| {
        small(&session.folder.join("stamp")).is_some_and(|stamp| stamp.trim_end() == message.trim_end())
    })?;
    let cut_off = match session.running() {
        Some(true) => return None,
        Some(false) => true,
        None => {
            small(&session.folder.join("outcome"))?;
            false
        }
    };
    Some(Stopped {
        there: session.place.is_some(),
        view: small(&session.folder.join("folder")).and_then(|text| named_view(&text)),
        cut_off,
        folder: session.folder,
    })
}

/// The last stamp of `issue` with no end that counts, where `session` is the folder of its start on this machine and its
/// session no longer runs: the round that a take-back of the view of `session` ends (#751). None for the view of another
/// stamp, of a round that has its end, or of a session that runs.
pub fn unended(root: &str, state: &Path, issue: &str, session: &Path) -> Option<(Open, Stopped)> {
    let open = open_stamp(root, issue)?;
    let start = stopped(state, issue, &open.message).filter(|start| start.folder == session)?;
    Some((open, start))
}

/// The work of a round that take-backs brought into the plan (#751).
#[derive(Default)]
pub struct Brought {
    /// The commits on the branch, oldest first; none for the planner, whose file goes on the plan's ref.
    pub commits: Vec<String>,
    /// Whether `commits` may not be all the work of the round: the branch no longer holds a commit that was taken back,
    /// or the lines of a take-back were not written.
    pub lost: bool,
}

impl Stopped {
    /// The commits that the lines `taken:` of its `back` name, oldest first, each once: two take-backs at once may both
    /// have written it.
    pub fn taken(&self) -> Vec<String> {
        let mut commits: Vec<String> = Vec::new();
        for line in small(&self.folder.join("back")).unwrap_or_default().lines() {
            let commit = line.strip_prefix("taken: ").and_then(|rest| rest.split(' ').next());
            if let Some(commit) = commit.filter(|commit| view::is_object(commit)) {
                if !commits.iter().any(|named| named == commit) {
                    commits.push(commit.to_string());
                }
            }
        }
        commits
    }

    /// The work of the round that its lines say is in the plan already (#751), or none: the commits of `taken` that its
    /// branch still holds, or the planner's file on the plan's ref, the line `file: taken`, which names no commit. Of
    /// a session that ended by itself, only where a take-back after it brought something: what its own end brought is not
    /// a take-back's, and its end says another word (WB-BUILD-218).
    /// The error says why it cannot be told: the branch is not in this repository, as after a merge that deleted it.
    pub fn brought(&self, root: &str) -> Result<Option<Brought>, String> {
        let back = small(&self.folder.join("back")).unwrap_or_default();
        let came = |line: &str| line.starts_with("taken: ") || line == "file: taken";
        let by_take_back = back.lines().skip_while(|line| *line != "take-back").any(came);
        if !by_take_back && !(self.cut_off && back.lines().any(came)) {
            return Ok(None);
        }
        let taken = self.taken();
        let git = |args: &[&str]| crate::signers::git(root, args, None).is_ok();
        if let (Some(view), false) = (&self.view, taken.is_empty()) {
            if !git(&["rev-parse", "--verify", "-q", &view.branch]) {
                return Err(format!(
                    "the branch {} is not in this repository, so whether it holds what the lines of the start name as taken back is not known",
                    view.branch_name()
                ));
            }
        }
        let (commits, lost): (Vec<String>, Vec<String>) = taken.into_iter().partition(|commit| {
            self.view
                .as_ref()
                .is_some_and(|view| git(&["merge-base", "--is-ancestor", commit, &view.branch]))
        });
        let any = !commits.is_empty() || back.lines().any(|line| line == "file: taken");
        Ok(any.then_some(Brought {
            commits,
            lost: !lost.is_empty(),
        }))
    }
}

/// The command that pushes the questions commit of the start `session` by hand, where it was left so and that push is
/// still a fast-forward (#751): an end written on the plan's ref of `issue` before it would refuse it.
pub fn questions_by_hand(root: &str, issue: &str, session: &Path) -> Option<String> {
    let text = small(&session.join(crate::sessions::QUESTIONS_BY_HAND))?;
    let commit = text.lines().next().filter(|commit| view::is_object(commit))?;
    crate::stamps::push_by_hand(root, issue, commit)
}

/// A session of an issue that runs, with its `wb` alive (#267).
pub struct Running {
    pub role: String,
    pub round: String,
    /// How long it has run, in seconds, from the line `since:` of its `outcome`, where it has one.
    pub ran: Option<u64>,
    /// When it began, in seconds since 1970, from the line `since:` of its `outcome` (#378).
    pub since: Option<u64>,
    /// How long since its view last changed, in seconds, or why it was not read; none where `ran` is none.
    pub quiet: Option<Result<u64, String>>,
    /// Whether a commit of the role is in its view (#770): false where the view was not read.
    pub committed: bool,
    /// Whether every entry of its view that counts was read (#770): where not, `quiet` is the most it can be.
    pub all_read: bool,
}

/// How long a session whose role's commit is in its view is quiet before it is done, in seconds: five minutes, fixed in
/// `wb` (#770). At this time it still runs, and past it it is done.
pub const DONE_AFTER: u64 = 5 * 60;

impl Running {
    /// Whether the session is done and waits for a person to exit it (#770): a commit of its role is in its view, and it
    /// has been quiet for longer than `DONE_AFTER`. One whose quiet could not be read, or not from every entry, is not.
    /// Every form of `wb status` asks this, and nothing else decides it.
    pub fn is_done(&self) -> bool {
        self.committed && self.all_read && matches!(self.quiet, Some(Ok(quiet)) if quiet > DONE_AFTER)
    }

    /// The line of `wb status <plan>`: `running: <role> round <n>, <run time>, quiet <quiet time>`.
    pub fn line(&self) -> String {
        let mut line = format!("running: {} round {}", crate::issue::shown(&self.role), self.round);
        if let Some(ran) = self.ran {
            line.push_str(&format!(", {}", crate::watchdog::shown(ran)));
            match &self.quiet {
                Some(Ok(quiet)) => line.push_str(&format!(", quiet {}", crate::watchdog::shown(*quiet))),
                Some(Err(_)) | None => line.push_str(", quiet not read"),
            }
        }
        line
    }
}

impl Kept {
    /// How many commits were not taken.
    pub fn count(&self) -> usize {
        self.commits.len()
    }

    /// What the view holds, in words: `1 commit not taken, 2 paths uncommitted`, or `not read: <why>`.
    fn parts(&self) -> Vec<String> {
        let mut parts = Vec::new();
        match (self.count(), &self.unread) {
            (_, Some(why)) => parts.push(format!("not read: {}", why)),
            (0, None) if !self.uncommitted.is_empty() => {
                let n = self.uncommitted.len();
                parts.push(format!("{} {} uncommitted", n, if n == 1 { "path" } else { "paths" }));
            }
            (0, None) => {}
            (1, None) => parts.push("1 commit not taken".to_string()),
            (n, None) if self.more > 0 => parts.push(format!("{} commits not taken and {} more", n, self.more)),
            (n, None) => parts.push(format!("{} commits not taken", n)),
        }
        if !self.uncommitted.is_empty() && self.count() > 0 {
            let n = self.uncommitted.len();
            parts.push(format!("{} {} uncommitted", n, if n == 1 { "path" } else { "paths" }));
        }
        parts
    }
}

impl CutOff {
    pub fn line(&self) -> String {
        format!(
            "cut off: {} round {}, {}",
            self.role,
            self.round,
            crate::issue::shown(&self.folder.display().to_string())
        )
    }
}

/// The refusal of a start for `issue` where these views are kept: each is named with its role and round, the
/// commits not taken, and what is left uncommitted; and how to go on.
pub fn refusal(issue: &str, found: &[Kept]) -> String {
    let issue = crate::issue::shown(issue);
    let mut text = match found.len() {
        1 => format!(
            "a view of plan {} is kept with work not taken back, and a session started now would not see that work:",
            issue
        ),
        n => format!(
            "{} views of plan {} are kept with work not taken back, and a session started now would not see that work:",
            n, issue
        ),
    };
    for one in found {
        text.push_str(&format!(
            "\n  {}: {} round {}",
            crate::issue::shown(&one.folder.display().to_string()),
            one.role,
            one.round
        ));
        for (commit, subject) in &one.commits {
            text.push_str(&format!("\n    {} {}", commit, subject));
        }
        if one.more > 0 {
            text.push_str(&format!("\n    and {} more", one.more));
        }
        let heading = if one.commits.is_empty() && one.unread.is_none() {
            "work left uncommitted"
        } else {
            "uncommitted"
        };
        for path in &one.uncommitted {
            text.push_str(&format!("\n    {}: {}", heading, path));
        }
        if let Some(why) = &one.unread {
            text.push_str(&format!("\n    not read: {}", why));
        }
    }
    let mut roles: Vec<&str> = Vec::new();
    for one in found {
        if !roles.contains(&one.role.as_str()) {
            roles.push(&one.role);
        }
    }
    let take: Vec<String> = roles
        .iter()
        .map(|role| format!("`wb start {} {} --take-back`", crate::issue::shown(role), issue))
        .collect();
    let remove = match found {
        [one] => format!("remove {}", crate::issue::shown(&one.folder.display().to_string())),
        _ => "remove each folder named above".to_string(),
    };
    text.push_str(&format!(
        "\nTake it back with {} (the newest of a role), or {} when its work is not wanted. `--ignore-kept` starts without looking at it, and the stamp says so.",
        take.join(" or "),
        remove
    ));
    text
}

/// What `wb clean` does with a view kept, where no view is named (#657).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Nothing is left in it, or what it holds is in the default branch of its plan that is done: it is removed.
    Remove,
    /// It holds a commit not taken, its session ended and was read, and its plan is not done: the work is brought in.
    Bring,
    /// Anything else: it is kept, and said.
    Keep,
}

/// What `wb clean` does with `entry`. A view of a session that runs is never touched; one cut off, not read, or of a
/// plan that is done is never brought in, nor one of the fixer (`fixer_kept`).
pub fn act(entry: &Entry) -> Act {
    let can = entry.read
        && entry.ended
        && !entry.runs
        && !entry.cut_off
        && !entry.done
        && entry.view.is_some()
        && entry.role != "fixer";
    if removable(entry) {
        return Act::Remove;
    }
    let holds_commit = entry
        .work
        .as_ref()
        .is_some_and(|kept| kept.unread.is_none() && kept.count() + kept.more > 0);
    if can && holds_commit {
        Act::Bring
    } else {
        Act::Keep
    }
}

/// Why a fixer's view with work is kept by `wb clean` (#657, the review of #697): its answers went with its session, so
/// what the end of its session does cannot be done here. `--take-back` is the name of a flag, said as it is.
fn fixer_kept(entry: &Entry) -> Option<String> {
    let holds_commit = entry
        .work
        .as_ref()
        .is_some_and(|kept| kept.unread.is_none() && kept.count() + kept.more > 0);
    (entry.role == "fixer" && holds_commit && !entry.done).then(|| {
        format!(
            "a fixer's work is not brought in, as its answers went with its session: see `wb start fixer {} --take-back`",
            entry.issue
        )
    })
}

/// `wb clean` (#176, #657), once its words are read: with `view`, removes that view with what is left in it; with
/// none, for each view kept for the repository at `root` whose session does not run, oldest first, brings in its work,
/// removes it or keeps it, then removes the start folders of the plans that are done. Each thing is said first, on a
/// line of its own on standard output. With `dry` it says what it would do, one to a line, and changes nothing.
pub fn run(
    name: &str,
    root: &str,
    state: &Path,
    dry: bool,
    view: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let entries = entries(root, state);
    if let Some(given) = view {
        return remove_named(name, &entries, given, dry, out, err);
    }
    let mut code = 0;
    // The views removed, or that would be: the start folders that name them go after them.
    let mut gone: Vec<PathBuf> = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.runs) {
        let folder = issue::shown(&entry.folder.display().to_string());
        match act(entry) {
            Act::Remove => {
                let say = if dry { "Would remove" } else { "Removing" };
                let line = if entry.merged {
                    format!(
                        "{} {}: its plan is done, and what it holds is in the default branch",
                        say, folder
                    )
                } else {
                    format!("{} {}", say, folder)
                };
                said(out, &line);
                if dry {
                    gone.push(entry.folder.clone());
                    continue;
                }
                match view::remove(&entry.folder) {
                    Ok(()) => gone.push(entry.folder.clone()),
                    Err(error) => {
                        code = refusal::limit(err, name, format_args!("{} could not be removed: {}.", folder, error))
                    }
                }
            }
            Act::Bring => {
                let say = if dry { "Would bring in" } else { "Bringing in" };
                said(out, &format!("{} {}: {}", say, folder, entry.left()));
                if dry {
                    if let Some(open) = would_end(root, state, entry) {
                        let role = issue::shown(&open.role);
                        said(
                            out,
                            &format!("Would write the end of {} round {}: brought", role, open.round),
                        );
                    }
                    continue;
                }
                if bring_in(name, root, state, entry, out, err) != 0 {
                    // not a refusal: what kept the view from being brought in is said by `bring_in` as a limit.
                    code = 1;
                }
                if fs::symlink_metadata(&entry.folder).is_err() {
                    gone.push(entry.folder.clone());
                }
            }
            // A view that is kept is said, unless `-q` was given (#285): it only informs.
            Act::Keep => {
                let why = match fixer_kept(entry) {
                    Some(fixer) => format!("{}; {}", entry.left(), fixer),
                    None => entry.left(),
                };
                refusal::inform(out, format_args!("Keeping {}: {}", folder, why))
            }
        }
    }
    for folder in start_folders(root, state, &gone) {
        let shown = issue::shown(&folder.display().to_string());
        said(
            out,
            &format!("{} {}", if dry { "Would remove" } else { "Removing" }, shown),
        );
        if dry {
            continue;
        }
        if let Err(error) = fs::remove_dir_all(&folder) {
            code = refusal::limit(err, name, format_args!("{} could not be removed: {}.", shown, error));
        }
    }
    code
}

/// The round whose end the bring-in of `entry` would write (WB-BUILD-466), or none. As the rest of a dry run, it does not
/// run the checks of the commits.
fn would_end(root: &str, state: &Path, entry: &Entry) -> Option<Open> {
    if !crate::prompt::is_plain_name(&entry.plan) || questions_by_hand(root, &entry.plan, &entry.session).is_some() {
        return None;
    }
    unended(root, state, &entry.plan, &entry.session).map(|(open, _)| open)
}

/// A line said before what it says is done: on standard output, at once.
fn said(out: &mut dyn Write, line: &str) {
    let _ = writeln!(out, "{}", line);
    let _ = out.flush();
}

/// `wb clean <view>` (#176): removes the view named, with what is left in it, saying first what it loses.
fn remove_named(
    name: &str,
    entries: &[Entry],
    given: &str,
    dry: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let found = entries
        .iter()
        .find(|entry| entry.folder.as_os_str() == given || entry.folder.file_name().is_some_and(|last| last == given));
    let Some(entry) = found else {
        return refusal::limit(
            err,
            name,
            format_args!(
                "'{}' is not a view kept on this machine for this repository; `wb clean -n` lists them.",
                issue::shown(given)
            ),
        );
    };
    let folder = issue::shown(&entry.folder.display().to_string());
    if let Some(why) = not_removable_named(entry) {
        return refusal::limit(
            err,
            name,
            format_args!("{} is not removed: {}.", folder, issue::shown(&why)),
        );
    }
    let say = if dry { "Would remove" } else { "Removing" };
    let left = entry.left();
    let mut lines = vec![if left.is_empty() {
        format!("{} {}", say, folder)
    } else {
        format!("{} {}: {}", say, folder, left)
    }];
    lines.extend(entry.lost());
    for line in &lines {
        let _ = writeln!(out, "{}", line);
    }
    let _ = out.flush();
    if dry {
        return 0;
    }
    match view::remove(&entry.folder) {
        Ok(()) => 0,
        Err(error) => refusal::limit(err, name, format_args!("{} could not be removed: {}.", folder, error)),
    }
}

/// Brings in the work of the kept view of `entry` as the end of a session brings it in (#657, S25; #658): the take-back
/// onto the branch of its stamp, by its stamp's `view:` (`take_back_of`, as `wb start --take-back`, in the words of a
/// bring-in), then what the end of a session says (`push::after`): the command that pushes the branch and, after the
/// coder, the command that opens the change as a draft, and the description its start kept. `wb` runs neither. The view
/// goes where all of it came back, as after a session, and is kept where anything is left. After the take-back,
/// `Brought in <k> commits from <folder> onto <branch>` on standard output. Last, where the round of the view has no end,
/// its end `brought` is written in the same act (`end_after`, WB-BUILD-466). The status: 0 where all came back and the
/// end is recorded, else 1, each thing said as a limit.
fn bring_in(name: &str, root: &str, state: &Path, entry: &Entry, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let Some(view) = &entry.view else { return 0 };
    let shown = issue::shown(&entry.folder.display().to_string());
    if !crate::prompt::is_plain_name(&entry.plan) {
        return refusal::limit(
            err,
            name,
            format_args!(
                "{} is not brought in: its plan '{}' is not a plain name",
                shown,
                issue::shown(&entry.plan)
            ),
        );
    }
    let kept = ToTake {
        session: entry.session.clone(),
        role: entry.role.clone(),
        round: entry.round.clone(),
        view: view.clone(),
    };
    let took =
        match crate::command::take_back::take_back_of(name, root, &entry.role, &entry.plan, &kept, view::BRING_IN, err)
        {
            Ok(took) => took,
            Err(code) => return code,
        };
    let brought = took.back.taken.len();
    if brought > 0 {
        refusal::inform(
            out,
            format_args!(
                "Brought in {} {} from {} onto {}",
                brought,
                if brought == 1 { "commit" } else { "commits" },
                shown,
                view.branch_name()
            ),
        );
        let _ = out.flush();
    }
    // The push and the change, as after a session (#658): said, and run by a person.
    push::after(
        &push::Ended {
            name,
            role: &entry.role,
            root,
            branch: view.branch_name(),
            back: &took.back,
        },
        err,
    );
    if entry.role == "coder" {
        say_description(name, &entry.session, !took.back.taken.is_empty(), err);
    }
    let ended = crate::command::take_back::end_after(name, root, state, &entry.plan, &kept, &took, err);
    took.code.max(ended)
}

/// Says the description the start in `start` kept, for the command that opens the change (#657, WB-PUSH-193): as the
/// end of a session says the one its session wrote, but where none was kept, it names the file it looked for.
fn say_description(name: &str, start: &Path, came_back: bool, err: &mut dyn Write) {
    match push::read_kept_description(start) {
        Ok(None) if came_back => {
            let _ = writeln!(
                err,
                "{}: no description was kept by its start in {}: write one when you open the change.",
                name,
                push::kept_description_file(start)
            );
        }
        description => push::say_description(name, &description, came_back, err),
    }
}

/// The start folders that `wb clean` removes (#657, WB-VIEW-355), oldest first: of a plan of this repository that is
/// done, as the file `folder` of each names the plan and the commit its view was made from. A start folder is kept where
/// its session runs, where the view its lines name is still kept (it is not one of `gone`), where its plan is not done,
/// and where its `folder` names no commit of this repository, or is not there.
fn start_folders(root: &str, state: &Path, gone: &[PathBuf]) -> Vec<PathBuf> {
    let mut done = Done::default();
    let mut found = Vec::new();
    for session in sessions(state, None) {
        if session.running() == Some(true) {
            continue;
        }
        let Some(text) = small(&session.folder.join("folder")) else {
            continue;
        };
        let (Some(head), Some(plan)) = (value(&text, "head"), value(&text, "issue")) else {
            continue;
        };
        if !view::in_repository(root, head) {
            continue;
        }
        // The views its lines name: the one it was made with, and the one its `back` says is kept.
        let back = small(&session.folder.join("back")).map(|back| section(&back));
        let named = [
            value(&text, "folder").map(PathBuf::from),
            back.as_deref()
                .and_then(|back| back.lines().last()?.strip_prefix("view: kept ").map(PathBuf::from)),
        ];
        let kept = named
            .iter()
            .flatten()
            .any(|folder| !gone.contains(folder) && fs::symlink_metadata(folder).is_ok());
        if kept || !done.of(root, plan) {
            continue;
        }
        found.push(session.folder);
    }
    found.reverse();
    found
}
