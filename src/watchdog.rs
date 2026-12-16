//! The watchdog (#267): the `wb` that waits for a session is the one that sees it run long. There is no command and no
//! daemon of its own.
//!
//! Each role has a limit in the rule table, `max_minutes`, and `watchbill.yml` may set it lower for a role under
//! `session_limits`, never higher. While `wb start` waits, it counts the time by its own clock: past `max_minutes` it
//! ends the session as a termination of `wb` does (#221), and kills it after a grace. A session that does nothing is
//! not said to be quiet: that limit was cut (#658).
//!
//! `wb status` reads how long the view of a session has been quiet (`newest_within`): the entries under the paths of
//! its list, or every entry but its `.git` where the view is of the whole tree and has no list (#770), by their metadata
//! alone. No file of the view is opened, no link is followed in any part of a path, and at most 20000 entries are read,
//! within 5 seconds, in a thread of its own.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::rules::{self, Rules};
use crate::yamlfile::{Document, Part, YamlError};

/// The key of `watchbill.yml` under which a team sets lower limits for a role.
pub const KEY: &str = "session_limits";

/// How many entries under the paths of a view are looked at, at most, in one look.
const MOST_ENTRIES: usize = 20_000;

/// The most time a look at the view takes: past it, what it read is not taken.
const LOOK_DEADLINE: Duration = Duration::from_secs(5);

/// The time a session is given to end after the termination, before it is killed.
const GRACE: Duration = Duration::from_secs(10);

/// The limits of a session of one role, in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_minutes: u64,
}

/// The limits of `role`: those of the rule table `table`, or a lower one that `session_limits` of `watchbill.yml`
/// (`document`) sets. A role or a key that is not known, a value that is not a whole number of at least 1, or one
/// higher than the table's, is refused, naming its place.
pub fn limits_of(document: &Document, table: &Rules, role: &str) -> Result<Limits, YamlError> {
    let set = read(document, table)?;
    let max = set.get(role).copied().unwrap_or_else(|| match table.roles.get(role) {
        Some(row) => row.max_minutes,
        None => rules::DEFAULT_MAX_MINUTES,
    });
    Ok(Limits {
        max_minutes: max.max(1) as u64,
    })
}

/// The limits that `session_limits` of `watchbill.yml` sets, by role: the most, where it is given. A key other than
/// `max_minutes`, `quiet_minutes` among them since #658, is refused as one not known.
fn read(document: &Document, table: &Rules) -> Result<BTreeMap<String, i64>, YamlError> {
    let mut set = BTreeMap::new();
    let top = [Part::from(KEY)];
    if !document.has(&top) {
        return Ok(set);
    }
    for role in document.table(&top)? {
        let place = [Part::from(KEY), Part::from(role.as_str())];
        let Some(row) = table.roles.get(&role) else {
            // A role named as it was until 0.13.0 is said with its new name, which `wb upgrade` writes (#406).
            let why = match rules::renamed(&role) {
                Some(new) => format!(
                    "`{}` is the role {} since 0.13.0, and is not read: wb upgrade renames it",
                    role, new
                ),
                None => format!("`{}` is not one of the roles: {}", role, rules::ROLES.join(", ")),
            };
            return Err(document.fail(&place, &why, true));
        };
        document.only(&place, &rules::LIMIT_FIELDS)?;
        let here = [Part::from(KEY), Part::from(role.as_str()), Part::from("max_minutes")];
        if !document.has(&here) {
            continue;
        }
        let value = document.whole(&here, Some(1))?;
        if value > row.max_minutes {
            return Err(document.fail(
                &here,
                &format!("{} minutes is higher than the {} minutes of the rule table, and watchbill.yml may set a limit lower, never higher", value, row.max_minutes),
                false,
            ));
        }
        set.insert(role, value);
    }
    Ok(set)
}

/// The fault of `session_limits` in `watchbill.yml`, against the rule table of the installed revision, for `wb check`;
/// none where it holds.
pub fn fault(document: &Document) -> Option<String> {
    let table = match rules::load_revision() {
        Ok(table) => table,
        Err(why) => {
            return document
                .has(&[Part::from(KEY)])
                .then(|| format!("{} cannot be checked, as the rule table cannot be read: {}", KEY, why))
        }
    };
    read(document, &table).err().map(|why| why.to_string())
}

/// The limits of `role` for a start in the repository at `root`: the rule table of the installed revision and
/// `watchbill.yml` as `HEAD` has it. The error is why not, naming the key.
pub fn limits_for(root: &str, role: &str) -> Result<Limits, String> {
    let table = rules::load_revision().map_err(|why| why.to_string())?;
    let document = crate::starter::settings(root)?;
    limits_of(&document, &table, role).map_err(|why| why.to_string())
}

/// A time in whole seconds that a test sets by the variable `name` (#279): only a build with debug assertions, which
/// `cargo test` makes, reads it; `cargo build --release`, as the RPM builds `wb`, has no code that reads it.
#[cfg(debug_assertions)]
fn test_seconds(name: &str) -> Option<Duration> {
    std::env::var(name)
        .ok()?
        .parse()
        .ok()
        .filter(|seconds| *seconds > 0)
        .map(Duration::from_secs)
}

#[cfg(not(debug_assertions))]
fn test_seconds(_name: &str) -> Option<Duration> {
    None
}

/// How long a minute of the limits lasts: 60 seconds, or, in a test build, what `WB_TEST_MINUTE` says.
pub fn minute() -> Duration {
    test_seconds("WB_TEST_MINUTE").unwrap_or(Duration::from_secs(60))
}

/// The grace after the termination: 10 seconds, or, in a test build, what `WB_TEST_GRACE` says.
pub fn grace() -> Duration {
    test_seconds("WB_TEST_GRACE").unwrap_or(GRACE)
}

/// `O_DIRECTORY` and `O_NOFOLLOW` of Linux on the architectures that `crate::manifest` allows: the standard library
/// has no name for them. A folder opened with both is a folder, and its last part no link.
#[cfg(any(target_arch = "aarch64", target_arch = "powerpc64"))]
const O_DIRECTORY_NOFOLLOW: i32 = 0o40000 | 0o100000;
#[cfg(not(any(target_arch = "aarch64", target_arch = "powerpc64")))]
const O_DIRECTORY_NOFOLLOW: i32 = 0o200000 | 0o400000;

/// The folder at `path`, opened without following a link in its last part and without waiting; none where it is
/// not a folder.
fn open_folder(path: &Path) -> Option<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_DIRECTORY_NOFOLLOW | crate::manifest::O_NONBLOCK)
        .open(path)
        .ok()
}

/// The path through which what `folder` holds is reached, whatever its own path has become: each name below it is
/// looked up in that folder itself, and no link on the way to it is followed again.
fn through(folder: &fs::File) -> PathBuf {
    use std::os::unix::io::AsRawFd;
    PathBuf::from(format!("/proc/self/fd/{}", folder.as_raw_fd()))
}

/// A folder found under a path of the list, waiting to be read: the folder it is in (none for a path of the list),
/// its name (the path of the list, for one), and its device and inode as it was found.
struct Found {
    parent: Option<usize>,
    name: std::ffi::OsString,
    place: (u64, u64),
}

/// The most bytes of a path that a folder waiting to be read is opened by, as Linux takes it (`PATH_MAX`).
const PATH_MAX: usize = 4096;

/// What a look at the entries of a view found.
pub(crate) struct Looked {
    /// The newest time of change of the entries read, where there is one.
    pub newest: Option<SystemTime>,
    /// Whether every entry was read: false past `MOST_ENTRIES`, and where a folder or an entry in it could not be read.
    pub all: bool,
}

/// The newest time of change of the entries under `paths` in the folder `view`, or, where `paths` is none, of the
/// folder itself and every entry in it but its `.git` (#770), which git writes when nothing of the work changes; none
/// where the look was not over by `until`.
///
/// Each entry is looked at by its metadata alone and never opened. No link is followed in any part of a path: each
/// part of a path of the list before the last is opened from the view's own folder down as a plain folder, through
/// the one before it, and the path is passed over where one is a link or no folder. A folder under it is opened
/// without following a link and read only where it is still the folder that was found (its device and inode), so
/// that one swapped for a link is passed over. A path that is absolute or has a part `..` is passed over. Every path
/// of the list is looked at first, then what is under the folders among them: at most `MOST_ENTRIES` entries are read
/// in all, an entry that cannot be read counted with them, so that what a look reads and holds is bounded.
fn files_of(view: &Path, paths: Option<&[String]>, until: Instant) -> Option<Looked> {
    use std::os::unix::fs::MetadataExt;
    let mut newest: Option<SystemTime> = None;
    let mut count = 0;
    let mut all = true;
    let mut note = |meta: &fs::Metadata| {
        if let Ok(time) = meta.modified() {
            newest = Some(newest.map_or(time, |before: SystemTime| before.max(time)));
        }
    };
    let mut found: Vec<Found> = Vec::new();
    let mut waiting: Vec<usize> = Vec::new();
    let Some(root) = open_folder(view) else {
        return Some(Looked {
            newest: None,
            all: false,
        });
    };
    if paths.is_none() {
        let Ok(meta) = root.metadata() else {
            return Some(Looked {
                newest: None,
                all: false,
            });
        };
        note(&meta);
        found.push(Found {
            parent: None,
            name: std::ffi::OsString::new(),
            place: (meta.dev(), meta.ino()),
        });
        waiting.push(0);
    }
    'paths: for path in paths.unwrap_or_default() {
        if count >= MOST_ENTRIES {
            all = false;
            break;
        }
        if Instant::now() >= until {
            return None;
        }
        let parts = crate::starter::parts(path);
        if path.starts_with('/') || parts.is_empty() || parts.contains(&"..") {
            continue;
        }
        let Some((last, before)) = parts.split_last() else {
            continue;
        };
        let Ok(mut at) = root.try_clone() else { continue };
        for part in before {
            match open_folder(&through(&at).join(part)) {
                Some(next) => at = next,
                None => continue 'paths,
            }
        }
        count += 1;
        let Ok(meta) = fs::symlink_metadata(through(&at).join(last)) else {
            continue;
        };
        note(&meta);
        if meta.file_type().is_dir() {
            found.push(Found {
                parent: None,
                name: parts.join("/").into(),
                place: (meta.dev(), meta.ino()),
            });
            waiting.push(found.len() - 1);
        }
    }
    while let Some(index) = waiting.pop() {
        if count >= MOST_ENTRIES {
            all = false;
            break;
        }
        if Instant::now() >= until {
            return None;
        }
        let folder = path_of(view, &found, index)
            .and_then(|path| open_folder(&path))
            .filter(|folder| {
                folder
                    .metadata()
                    .is_ok_and(|meta| (meta.dev(), meta.ino()) == found[index].place)
            });
        let Some(folder) = folder else {
            all = false;
            continue;
        };
        let at = through(&folder);
        let Ok(entries) = fs::read_dir(&at) else {
            all = false;
            continue;
        };
        let is_whole_view = paths.is_none() && index == 0;
        for entry in entries {
            if count >= MOST_ENTRIES {
                all = false;
                break;
            }
            if count % 256 == 0 && Instant::now() >= until {
                return None;
            }
            count += 1;
            let Ok(entry) = entry else {
                all = false;
                continue;
            };
            if is_whole_view && entry.file_name() == ".git" {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(at.join(entry.file_name())) else {
                all = false;
                continue;
            };
            note(&meta);
            if meta.file_type().is_dir() {
                found.push(Found {
                    parent: Some(index),
                    name: entry.file_name(),
                    place: (meta.dev(), meta.ino()),
                });
                waiting.push(found.len() - 1);
            }
        }
    }
    Some(Looked { newest, all })
}

/// The path of the folder `index` of `found` under `view`; none where it is longer than `PATH_MAX`.
fn path_of(view: &Path, found: &[Found], index: usize) -> Option<PathBuf> {
    let mut names = Vec::new();
    let mut length = view.as_os_str().len();
    let mut at = Some(index);
    while let Some(here) = at {
        length += found[here].name.len() + 1;
        if length > PATH_MAX {
            return None;
        }
        names.push(&found[here].name);
        at = found[here].parent;
    }
    Some(
        names
            .iter()
            .rev()
            .fold(view.to_path_buf(), |path, name| path.join(name)),
    )
}

/// The newest time of change of the entries under `paths` in the folder `view`, or of the whole of it where `paths` is
/// none, as `wb status` reads it (#267, #770): read in a thread of its own, so that a read that waits does not hold
/// `wb`, within `LOOK_DEADLINE`. The error is why not.
pub(crate) fn newest_within(view: &Path, paths: Option<&[String]>) -> Result<Looked, String> {
    let (view, paths) = (view.to_path_buf(), paths.map(<[String]>::to_vec));
    let (send, receive) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new().name("look".to_string()).spawn(move || {
        let _ = send.send(files_of(&view, paths.as_deref(), Instant::now() + LOOK_DEADLINE));
    });
    if spawned.is_err() {
        return Err("the entries of the view could not be read".to_string());
    }
    match receive.recv_timeout(LOOK_DEADLINE + Duration::from_secs(1)) {
        Ok(Some(looked)) => Ok(looked),
        _ => Err(format!(
            "the entries of the view were not read within {} seconds",
            LOOK_DEADLINE.as_secs()
        )),
    }
}

/// What a look found that `wb` says.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The session has run for `max_minutes`.
    Max,
}

/// The watchdog of one session.
pub struct Watchdog {
    limits: Limits,
    minute: Duration,
    began: Instant,
    ended: bool,
}

impl Watchdog {
    /// The watchdog of a session, before it starts: its time is counted from now.
    pub fn new(limits: Limits) -> Watchdog {
        Watchdog {
            limits,
            minute: minute(),
            began: Instant::now(),
            ended: false,
        }
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Whether the session was ended at `max_minutes`.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// What is to be said now, if anything: `Max` once, when the session has run for `max_minutes`.
    pub fn look(&mut self) -> Option<Event> {
        if self.ended {
            return None;
        }
        let most = self
            .minute
            .saturating_mul(self.limits.max_minutes.min(u32::MAX as u64) as u32);
        if Instant::now().duration_since(self.began) >= most {
            self.ended = true;
            return Some(Event::Max);
        }
        None
    }
}

/// A time of `seconds` as `wb status` says it (#267): `12m` under an hour, else `7h05m`.
pub fn shown(seconds: u64) -> String {
    let minutes = seconds / 60;
    if minutes < 60 {
        format!("{}m", minutes)
    } else {
        format!("{}h{:02}m", minutes / 60, minutes % 60)
    }
}
