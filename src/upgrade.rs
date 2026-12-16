//! `wb upgrade [--dry-run]` (#174): pins a repository to the installed revision, and says what it will write
//! first.
//!
//! It makes `.watchbill/revision/` hold exactly the files of the installed revision and `.watchbill/revision.sha256`
//! its manifest, sets the lines `watchbill:` and `revision:` of `watchbill.yml`, and adds each pattern the
//! installed `wb init` would write that the file lacks, with `tests: [tests]` where `HEAD` holds that folder. It
//! writes over only what is the revision's own, and only where git holds all of `.watchbill/` as committed, so every
//! byte it writes over is in `HEAD`. It says each write before it writes, runs the check of `wb check` afterwards, and
//! commits nothing. Last, it says where no key holds the role `unattended`, and writes nothing for it.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::detect::{origin_host, Setup, NONE};
use crate::init::{self, CONFIG_FILE, CONFIG_FOLDER};
use crate::manifest::{self, MANIFEST_FILE};
use crate::yamlfile::{self, Document, Node, Part, Value};

/// The lines `wb init` writes that are settings a person decides, not patterns: `wb upgrade` never adds them. A
/// file with no `classed` takes every path as classed, and `classed: []` would lift that.
const SETTINGS: [&str; 10] = [
    "watchbill",
    "revision",
    "project",
    "git_server",
    "repository",
    "tracker",
    "requirements",
    "ci",
    "classed",
    "build_files",
];

/// Two versions compared as versions: numbers separated by dots, at least three, compared number by number, so
/// that 0.10.0 is newer than 0.0.9. `None` where either is not of that form.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    fn numbers(version: &str) -> Option<Vec<u64>> {
        let parts: Vec<&str> = version.split('.').collect();
        if parts.len() < 3 {
            return None;
        }
        parts
            .iter()
            .map(|part| {
                if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
                    part.parse().ok()
                } else {
                    None
                }
            })
            .collect()
    }
    let (a, b) = (numbers(a)?, numbers(b)?);
    for at in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(at).copied().unwrap_or(0), b.get(at).copied().unwrap_or(0));
        if x != y {
            return Some(x.cmp(&y));
        }
    }
    Some(Ordering::Equal)
}

/// One write to the files of the revision, with the path relative to `.watchbill/`.
enum Step {
    /// A role's own text of the project, under the name the role had until 0.13.0, put under its new name (#406).
    Rename {
        from: String,
        to: String,
        bytes: Vec<u8>,
    },
    RemoveFile(String),
    RemoveFolder(String),
    /// A file and its bytes; `added` where nothing is there now.
    Write {
        path: String,
        bytes: Vec<u8>,
        added: bool,
    },
}

impl Step {
    fn said(&self) -> String {
        let name = |path: &str| format!("{}/{}", CONFIG_FOLDER, path);
        match self {
            Step::Rename { from, to, .. } => format!("  rename  {} to {}", name(from), name(to)),
            Step::RemoveFile(path) => format!("  remove  {}", name(path)),
            Step::RemoveFolder(path) => format!("  remove  {}/", name(path)),
            Step::Write { path, added: true, .. } => format!("  add     {}", name(path)),
            Step::Write { path, added: false, .. } => format!("  change  {}", name(path)),
        }
    }
}

/// What is under `.watchbill/revision/`: each file with its bytes, and each folder. A link, or a thing that is
/// neither a file nor a folder, is refused by name and never followed.
/// The most the files under `.watchbill/revision/` are held in memory together.
const MOST_TOTAL: u64 = 64 * 1024 * 1024;

fn look_under(
    base: &Path,
    folder: &Path,
    files: &mut BTreeMap<String, Vec<u8>>,
    folders: &mut Vec<String>,
    total: &mut u64,
) -> Result<(), String> {
    let shown = |path: &Path| {
        let relative = path.strip_prefix(base).unwrap_or(path);
        format!("{}/{}", CONFIG_FOLDER, crate::word(relative.as_os_str().as_bytes()))
    };
    let entries = fs::read_dir(folder).map_err(|error| format!("{} cannot be listed ({})", shown(folder), error))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("{} cannot be listed ({})", shown(folder), error))?;
        let path = entry.path();
        let meta =
            fs::symlink_metadata(&path).map_err(|error| format!("{} cannot be looked at ({})", shown(&path), error))?;
        let Some(relative) = path.strip_prefix(base).ok().and_then(|relative| relative.to_str()) else {
            return Err(format!("{}: the name is not UTF-8", shown(&path)));
        };
        if meta.file_type().is_symlink() {
            return Err(format!("{} is a link, and wb upgrade never follows one", shown(&path)));
        } else if meta.is_dir() {
            folders.push(relative.to_string());
            look_under(base, &path, files, folders, total)?;
        } else if meta.is_file() {
            let bytes = crate::bounded::read_plain(&path, crate::bounded::REVISION_CAP)
                .map_err(|error| format!("{} cannot be read ({})", shown(&path), error))?;
            *total += bytes.len() as u64;
            if *total > MOST_TOTAL {
                return Err(format!("the files under {}/revision are over 64 MiB in all, which is too much to read; wb upgrade reads none of them further", CONFIG_FOLDER));
            }
            files.insert(relative.to_string(), bytes);
        } else {
            return Err(format!("{} is not a plain file", shown(&path)));
        }
    }
    Ok(())
}

/// The writes that make the files of the revision those of the installed one: the removals first, files then
/// folders below their files, then the files of the revision, then its manifest.
fn file_steps(base: &Path, pin: &[(String, Vec<u8>)]) -> Result<Vec<Step>, String> {
    let manifest = base.join(MANIFEST_FILE);
    let mut manifest_now = None;
    match fs::symlink_metadata(&manifest) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "{}/{} cannot be looked at ({})",
                CONFIG_FOLDER, MANIFEST_FILE, error
            ))
        }
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(format!(
                "{}/{} is a link, and wb upgrade never follows one",
                CONFIG_FOLDER, MANIFEST_FILE
            ))
        }
        Ok(meta) if !meta.is_file() => return Err(format!("{}/{} is not a plain file", CONFIG_FOLDER, MANIFEST_FILE)),
        Ok(_) => {
            manifest_now = Some(
                crate::bounded::read_plain(&manifest, crate::bounded::REVISION_CAP)
                    .map_err(|error| format!("{}/{} cannot be read ({})", CONFIG_FOLDER, MANIFEST_FILE, error))?,
            )
        }
    }
    let revision = base.join("revision");
    let mut files = BTreeMap::new();
    let mut folders = Vec::new();
    match fs::symlink_metadata(&revision) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{}/revision cannot be looked at ({})", CONFIG_FOLDER, error)),
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(format!(
                "{}/revision is a link, and wb upgrade never follows one",
                CONFIG_FOLDER
            ))
        }
        Ok(meta) if !meta.is_dir() => return Err(format!("{}/revision is not a folder", CONFIG_FOLDER)),
        Ok(_) => look_under(base, &revision, &mut files, &mut folders, &mut 0)?,
    }
    let installed: BTreeMap<&str, &[u8]> = pin
        .iter()
        .filter(|(path, _)| path != MANIFEST_FILE)
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let mut steps = Vec::new();
    for path in files.keys().filter(|path| !installed.contains_key(path.as_str())) {
        steps.push(Step::RemoveFile(path.clone()));
    }
    // A folder that holds no file of the installed revision goes; a folder below another comes first.
    folders.sort();
    for folder in folders.iter().rev() {
        let below = format!("{}/", folder);
        if !installed.keys().any(|path| path.starts_with(&below)) {
            steps.push(Step::RemoveFolder(folder.clone()));
        }
    }
    for (path, bytes) in &installed {
        match files.get(*path) {
            Some(now) if now.as_slice() == *bytes => {}
            now => steps.push(Step::Write {
                path: path.to_string(),
                bytes: bytes.to_vec(),
                added: now.is_none(),
            }),
        }
    }
    if let Some((_, bytes)) = pin.iter().find(|(path, _)| path == MANIFEST_FILE) {
        if manifest_now.as_deref() != Some(bytes.as_slice()) {
            steps.push(Step::Write {
                path: MANIFEST_FILE.to_string(),
                bytes: bytes.clone(),
                added: manifest_now.is_none(),
            });
        }
    }
    Ok(steps)
}

/// The roles a pinned revision holds under the names they had until 0.13.0 (#406), each said as it is renamed, from the
/// files under `.watchbill/revision/roles/` that `steps` remove.
fn renamed_roles(steps: &[Step]) -> Vec<String> {
    crate::rules::RENAMED
        .iter()
        .filter(|(old, _)| {
            steps
                .iter()
                .any(|step| matches!(step, Step::RemoveFile(path) if *path == format!("revision/roles/{}.md", old)))
        })
        .map(|(old, new)| format!("  rename  the role {} to {}", old, new))
        .collect()
}

/// The steps that put each role's own text of the project, `.watchbill/project/<role>.md` under the name the role had
/// until 0.13.0, under its new name (#406). Refused where both names are there, or the old is not a plain file.
fn project_renames(base: &Path) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (old, new) in crate::rules::RENAMED {
        let from = format!("project/{}.md", old);
        let to = format!("project/{}.md", new);
        let shown = |path: &str| format!("{}/{}", CONFIG_FOLDER, path);
        match fs::symlink_metadata(base.join(&from)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{} cannot be looked at ({})", shown(&from), error)),
            Ok(meta) if !meta.is_file() => {
                return Err(format!(
                    "{} is not a plain file, and wb upgrade renames only a plain file. Rename it {} by hand",
                    shown(&from),
                    shown(&to)
                ))
            }
            Ok(_) => {}
        }
        if fs::symlink_metadata(base.join(&to)).is_ok() {
            return Err(format!(
                "both {} and {} are there: the role {} is called {} since 0.13.0, and a person puts the two together in {}",
                shown(&from),
                shown(&to),
                old,
                new,
                shown(&to)
            ));
        }
        let bytes = crate::bounded::read_plain(&base.join(&from), crate::bounded::TEXT_CAP)
            .map_err(|error| format!("{} cannot be read ({})", shown(&from), error))?;
        steps.push(Step::Rename { from, to, bytes });
    }
    Ok(steps)
}

/// `watchbill.yml` with each role of `session_limits` under the name it had until 0.13.0 put under its new name (#406),
/// and what is said of each; the text as it is where there is none. Only a key on a line of its own is renamed: another
/// form is refused, to be renamed by hand.
fn limits_renamed(text: &str, document: &Document) -> Result<(String, Vec<String>), String> {
    let place = format!("{}/{}", CONFIG_FOLDER, CONFIG_FILE);
    let top = [Part::from(crate::watchdog::KEY)];
    if !document.has(&top) {
        return Ok((text.to_string(), Vec::new()));
    }
    let Some(Node {
        value: Value::Table(entries),
        ..
    }) = document.node(&top)
    else {
        return Ok((text.to_string(), Vec::new()));
    };
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let mut said = Vec::new();
    for (key, _) in entries {
        let Some(new) = crate::rules::renamed(&key.text) else {
            continue;
        };
        let by_hand = || {
            format!(
                "{} names the role {} under `{}`, which is the role {} since 0.13.0, not on a line of its own: rename it by hand",
                place,
                key.text,
                crate::watchdog::KEY,
                new
            )
        };
        let Some(line) = key.line.checked_sub(1).and_then(|at| lines.get(at)) else {
            return Err(by_hand());
        };
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent == 0 || !line[indent..].starts_with(&format!("{}:", key.text)) {
            return Err(by_hand());
        }
        let renamed = format!("{}{}{}", &line[..indent], new, &line[indent + key.text.len()..]);
        said.push(format!(
            "  rename  {}: {}: {} to {}",
            place,
            crate::watchdog::KEY,
            key.text,
            new
        ));
        lines[key.line - 1] = renamed;
    }
    if said.is_empty() {
        return Ok((text.to_string(), said));
    }
    let new = lines.concat();
    // What the loader reads back holds the same limits, under the new names.
    let read = yamlfile::load_bytes(document.path(), new.clone().into_bytes()).map_err(|why| {
        format!(
            "{} would not be read once the roles of {} are renamed ({}): rename them by hand",
            place,
            crate::watchdog::KEY,
            why
        )
    })?;
    for (key, node) in entries {
        let name = crate::rules::renamed(&key.text).unwrap_or(&key.text);
        let holds = read
            .node(&[Part::from(crate::watchdog::KEY), Part::from(name)])
            .is_some_and(|now| same(node, now));
        if !holds {
            return Err(format!(
                "{} would not be read back with the same limits once the roles of {} are renamed: rename them by hand",
                place,
                crate::watchdog::KEY
            ));
        }
    }
    Ok((new, said))
}

/// `watchbill.yml` with `quiet_minutes` taken out of each role under `session_limits` (#658), where `wb` no longer reads
/// it and `wb check` refuses it: the role's line too where it held nothing else, and `session_limits` where it then
/// holds no role; and what is said of each, by the role's name in `text`. The text as it is where there is none. Only a
/// key on a line of its own, with its value on that line, is taken out: another form is refused, to be taken out by hand.
fn limits_unquiet(text: &str, document: &Document) -> Result<(String, Vec<String>), String> {
    let place = format!("{}/{}", CONFIG_FOLDER, CONFIG_FILE);
    let top = [Part::from(crate::watchdog::KEY)];
    let Some(Node {
        value: Value::Table(roles),
        ..
    }) = document.node(&top)
    else {
        return Ok((text.to_string(), Vec::new()));
    };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    // Whether line `at` (from 1) is `<indent><key>:` and, where `bare`, nothing after the colon but white space.
    let holds = |at: usize, key: &str, bare: bool| {
        let Some(line) = at.checked_sub(1).and_then(|at| lines.get(at)) else {
            return false;
        };
        let indent = line.len() - line.trim_start_matches(' ').len();
        let rest = &line[indent..];
        let Some(after) = rest.strip_prefix(key).and_then(|rest| rest.strip_prefix(':')) else {
            return false;
        };
        !bare || after.trim().is_empty()
    };
    let mut gone: Vec<usize> = Vec::new();
    let mut said = Vec::new();
    let mut left = roles.len();
    for (role, node) in roles {
        let Value::Table(keys) = &node.value else {
            continue;
        };
        let Some((key, value)) = keys.iter().find(|(key, _)| key.text == QUIET) else {
            continue;
        };
        let by_hand = || {
            format!(
                "{} holds `{}` under `{}.{}`, which wb no longer reads since #658 and `wb check` refuses, not on a line of its own: take it out by hand",
                place,
                QUIET,
                crate::watchdog::KEY,
                role.text
            )
        };
        if key.line == role.line || value.line != key.line || !holds(key.line, QUIET, false) {
            return Err(by_hand());
        }
        gone.push(key.line);
        if keys.len() == 1 {
            if !holds(role.line, &role.text, true) {
                return Err(by_hand());
            }
            gone.push(role.line);
            left -= 1;
        }
        said.push(format!(
            "  unset   {}: {}.{}.{}",
            place,
            crate::watchdog::KEY,
            role.text,
            QUIET
        ));
    }
    if said.is_empty() {
        return Ok((text.to_string(), said));
    }
    if left == 0 {
        let at = entries(document)
            .iter()
            .find(|(key, _)| key.text == crate::watchdog::KEY)
            .map_or(0, |(key, _)| key.line);
        if !holds(at, crate::watchdog::KEY, true) {
            return Err(format!(
                "{} holds `{}` only under `{}`, not on a line of its own: take it out by hand",
                place,
                QUIET,
                crate::watchdog::KEY
            ));
        }
        gone.push(at);
    }
    let new: String = lines
        .iter()
        .enumerate()
        .filter(|(at, _)| !gone.contains(&(at + 1)))
        .map(|(_, line)| *line)
        .collect();
    // What the loader reads back holds the same limits, but `quiet_minutes`.
    let read = yamlfile::load_bytes(document.path(), new.clone().into_bytes()).map_err(|why| {
        format!(
            "{} would not be read once `{}` is taken out of {} ({}): take it out by hand",
            place,
            QUIET,
            crate::watchdog::KEY,
            why
        )
    })?;
    let holds_the_same = roles.iter().all(|(role, node)| {
        let now = read.node(&[Part::from(crate::watchdog::KEY), Part::from(role.text.as_str())]);
        let Value::Table(keys) = &node.value else {
            return now.is_some_and(|now| same(node, now));
        };
        let kept: Vec<_> = keys.iter().filter(|(key, _)| key.text != QUIET).collect();
        match now {
            None => kept.is_empty(),
            Some(Node {
                value: Value::Table(now),
                ..
            }) => {
                now.len() == kept.len()
                    && now
                        .iter()
                        .zip(&kept)
                        .all(|((k, x), (l, y))| k.text == l.text && same(x, y))
            }
            Some(_) => false,
        }
    });
    if !holds_the_same || (left == 0 && read.has(&top)) {
        return Err(format!(
            "{} would not be read back with the same limits once `{}` is taken out of {}: take it out by hand",
            place,
            QUIET,
            crate::watchdog::KEY
        ));
    }
    Ok((new, said))
}

/// The key of `session_limits` that `wb` read until #658.
const QUIET: &str = "quiet_minutes";

/// The same value, as the loader reads it, wherever it stands in the file.
pub(crate) fn same(a: &Node, b: &Node) -> bool {
    match (&a.value, &b.value) {
        (Value::Plain(x, r), Value::Plain(y, s)) => x == y && r == s,
        (Value::Quoted(x), Value::Quoted(y)) => x == y,
        (Value::List(x), Value::List(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Table(x), Value::Table(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|((k, x), (l, y))| k.text == l.text && same(x, y))
        }
        _ => false,
    }
}

fn entries(document: &Document) -> &[(yamlfile::Key, Node)] {
    match &document.root().value {
        Value::Table(entries) => entries,
        _ => &[],
    }
}

/// The new text of `watchbill.yml` and what is said of each line set or added, or why the lines cannot be set.
/// `wanted` are the two lines, `added` the patterns the file lacks, each with the value it is to read as, a text or a
/// list.
fn line_steps(
    text: &str,
    document: &Document,
    wanted: &[(&str, String)],
    added: &[(String, String, Node)],
) -> Result<(String, Vec<String>), String> {
    let place = format!("{}/{}", CONFIG_FOLDER, CONFIG_FILE);
    // What a person is to do where a line cannot be written: the lines to add are named whole, and the two of the pin
    // only where they are to be set, or where there is nothing else to name (the review of #789).
    let set = |key: &str, value: &str| document.text(&[Part::from(key)]).ok().as_deref() == Some(value);
    let lines_to_add: Vec<&str> = added.iter().map(|(_, line, _)| line.as_str()).collect();
    let what = if added.is_empty() {
        "set the lines watchbill: and revision: by hand".to_string()
    } else if wanted.iter().all(|(key, value)| set(key, value)) {
        format!("add {} by hand", lines_to_add.join(" and "))
    } else {
        format!(
            "set the lines watchbill: and revision:, and add {}, by hand",
            lines_to_add.join(" and ")
        )
    };
    let by_hand = |why: &str| format!("{} {}; {}", place, why, what);
    if text.contains('\r') {
        return Err(by_hand(
            "has CR in it, and wb upgrade writes lines that end with LF only",
        ));
    }
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let mut appended: Vec<(String, String)> = Vec::new();
    let mut said = Vec::new();
    for (key, value) in wanted {
        let line = format!("{}: {}", key, init::yaml_value(value));
        let found = entries(document).iter().find(|(name, _)| name.text == *key);
        match found {
            Some((name, node)) => {
                if set(key, value) {
                    continue;
                }
                let at = name.line - 1;
                let prefix = format!("{}:", key);
                let follows = lines
                    .get(at + 1)
                    .map(|next| next.starts_with([' ', '\t']) && !next.trim().is_empty())
                    .unwrap_or(false);
                if node.line != name.line || follows || !lines.get(at).is_some_and(|now| now.starts_with(&prefix)) {
                    return Err(by_hand(&format!("has the line {}: not as one line of its own", key)));
                }
                let was = lines[at][prefix.len()..].trim().to_string();
                said.push(format!("  set     {}: {} (was {})", place, line, was));
                lines[at] = format!("{}\n", line);
            }
            None => {
                said.push(format!("  add     {}: {}", place, line));
                appended.push((key.to_string(), line));
            }
        }
    }
    for (key, line, _) in added {
        said.push(format!("  add     {}: {}", place, line));
        appended.push((key.clone(), line.clone()));
    }
    if !appended.is_empty() {
        if let Some(last) = lines.last_mut() {
            if !last.ends_with('\n') {
                last.push('\n');
            }
        }
        lines.extend(appended.iter().map(|(_, line)| format!("{}\n", line)));
    }
    let new = lines.concat();
    // What the loader reads back is what was meant: the same keys, each other value the same, and the new values.
    let read = yamlfile::load_bytes(document.path(), new.clone().into_bytes())
        .map_err(|why| by_hand(&format!("would not be read once the lines are set ({})", why)))?;
    let old_keys: Vec<&str> = entries(document).iter().map(|(name, _)| name.text.as_str()).collect();
    let new_keys: Vec<&str> = entries(&read).iter().map(|(name, _)| name.text.as_str()).collect();
    let mut meant = old_keys.clone();
    meant.extend(
        appended
            .iter()
            .map(|(key, _)| key.as_str())
            .filter(|key| !old_keys.contains(key)),
    );
    let mut holds = new_keys == meant;
    for (name, node) in entries(document) {
        if !wanted.iter().any(|(key, _)| *key == name.text) {
            holds &= entries(&read)
                .iter()
                .any(|(other, value)| other.text == name.text && same(node, value));
        }
    }
    for (key, value) in wanted {
        holds &= read.text(&[Part::from(*key)]).ok().as_deref() == Some(value.as_str());
    }
    for (key, _, value) in added {
        holds &= read
            .node(&[Part::from(key.as_str())])
            .is_some_and(|now| same(value, now));
    }
    if !holds {
        return Err(by_hand(
            "would not be read back with the same keys and values once the lines are set",
        ));
    }
    Ok(if said.is_empty() {
        (text.to_string(), said)
    } else {
        (new, said)
    })
}

/// The patterns the installed `wb init` would write for this repository that the file does not have, and `tests` where
/// `HEAD` holds the folder (WB-UPGRADE-61): each key, its line as `wb init` writes it, and the value it reads as.
fn missing_patterns(
    root: &str,
    document: &Document,
    version: &str,
    hash: &str,
) -> Result<Vec<(String, String, Node)>, String> {
    let text_of = |key: &str| document.text(&[Part::from(key)]).unwrap_or_else(|_| NONE.to_string());
    let setup = Setup {
        project: text_of("project"),
        git_server: text_of("git_server"),
        repository: text_of("repository"),
        tracker: text_of("tracker"),
        requirements: text_of("requirements"),
        ci: text_of("ci"),
    };
    let host = if setup.git_server == "gitlab" {
        origin_host(root, None)
    } else {
        String::new()
    };
    let mut rendered = init::render_with(version, hash, &setup, &[], &[], &host);
    if init::holds_tests_folder(root, "HEAD") {
        rendered.push_str(&format!("{}\n", init::TESTS_LINE));
    }
    let written = yamlfile::load_bytes("wb init", rendered.clone().into_bytes())
        .map_err(|why| format!("what wb init writes cannot be read: {}", why))?;
    let mut missing = Vec::new();
    for (name, value) in entries(&written) {
        let key = name.text.as_str();
        if SETTINGS.contains(&key) || document.has(&[Part::from(key)]) {
            continue;
        }
        let line = rendered
            .lines()
            .find(|line| line.starts_with(&format!("{}: ", key)))
            .unwrap_or_default()
            .to_string();
        missing.push((key.to_string(), line, value.clone()));
    }
    Ok(missing)
}

/// The paths under `.watchbill/` that git does not hold as committed: changed, staged, not tracked or ignored. The
/// index is not written to (`--no-optional-locks`), and no replace ref is read.
fn not_committed(root: &str) -> Result<Vec<String>, String> {
    let run = Command::new("git")
        .args(["--no-optional-locks", "--no-replace-objects", "-C", root])
        .args([
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignored=matching",
            "--no-renames",
            "--",
            CONFIG_FOLDER,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match run {
        Ok(run) if run.status.success() => Ok(run
            .stdout
            .split(|byte| *byte == 0)
            .filter(|record| record.len() > 3)
            .map(|record| crate::word(&record[3..]))
            .collect()),
        _ => Err("git cannot say which files under .watchbill/ are committed".to_string()),
    }
}

/// What was done, so that a write that fails part way can be put back.
enum Done {
    Wrote(PathBuf, Option<Vec<u8>>),
    RemovedFile(PathBuf, Vec<u8>),
    RemovedFolder(PathBuf),
    MadeFolder(PathBuf),
}

/// Writes a file whole: to a new file beside it, then in its place, so that it is never half written.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let aside = path.with_file_name(format!(".{}.wb-upgrade", name));
    let written = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&aside)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    let done = written.and_then(|_| fs::rename(&aside, path));
    if done.is_err() {
        let _ = fs::remove_file(&aside);
    }
    done
}

fn apply(
    base: &Path,
    steps: &[Step],
    config: &Path,
    yml: &[u8],
    old_yml: &[u8],
    done: &mut Vec<Done>,
) -> Result<(), (PathBuf, io::Error)> {
    for step in steps {
        match step {
            Step::Rename { from, to, bytes } => {
                let (old, new) = (base.join(from), base.join(to));
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&new)
                    .and_then(|mut file| file.write_all(bytes).and_then(|_| file.sync_all()))
                    .map_err(|error| (new.clone(), error))?;
                done.push(Done::Wrote(new, None));
                fs::remove_file(&old).map_err(|error| (old.clone(), error))?;
                done.push(Done::RemovedFile(old, bytes.clone()));
            }
            Step::RemoveFile(path) => {
                let full = base.join(path);
                let old = crate::bounded::read_plain(&full, crate::bounded::REVISION_CAP)
                    .map_err(|fault| (full.clone(), fault.into_io()))?;
                fs::remove_file(&full).map_err(|error| (full.clone(), error))?;
                done.push(Done::RemovedFile(full, old));
            }
            Step::RemoveFolder(path) => {
                let full = base.join(path);
                fs::remove_dir(&full).map_err(|error| (full.clone(), error))?;
                done.push(Done::RemovedFolder(full));
            }
            Step::Write { path, bytes, .. } => {
                let full = base.join(path);
                let mut missing = Vec::new();
                let mut above = full.parent();
                while let Some(folder) = above {
                    if fs::symlink_metadata(folder).is_ok() {
                        break;
                    }
                    missing.push(folder.to_path_buf());
                    above = folder.parent();
                }
                for folder in missing.into_iter().rev() {
                    fs::create_dir(&folder).map_err(|error| (folder.clone(), error))?;
                    done.push(Done::MadeFolder(folder));
                }
                let old = crate::bounded::read_plain(&full, crate::bounded::REVISION_CAP).ok();
                replace(&full, bytes).map_err(|error| (full.clone(), error))?;
                done.push(Done::Wrote(full, old));
            }
        }
    }
    if yml != old_yml {
        replace(config, yml).map_err(|error| (config.to_path_buf(), error))?;
        done.push(Done::Wrote(config.to_path_buf(), Some(old_yml.to_vec())));
    }
    Ok(())
}

/// Puts back what `apply` did, the last first.
fn put_back(done: Vec<Done>) {
    for step in done.into_iter().rev() {
        let _ = match step {
            Done::Wrote(path, Some(old)) => replace(&path, &old),
            Done::Wrote(path, None) => fs::remove_file(&path),
            Done::RemovedFile(path, old) => fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut file| file.write_all(&old)),
            Done::RemovedFolder(path) => fs::create_dir(&path),
            Done::MadeFolder(path) => fs::remove_dir(&path),
        };
    }
}

/// The most entries of the old folder of plans that are named: a folder larger than this is not read further.
const MOST_OLD_PLANS: usize = 10_000;

/// Each entry under the folder of plans of before revision 0.13.0 in the working tree at `root` (#362), as a path from
/// the root, in order: the folder itself where it is a link or not a folder, which is never followed. None where it is
/// not there.
fn old_plans(root: &str) -> Vec<String> {
    let folder = Path::new(root).join(crate::issue::OLD_FOLDER);
    match fs::symlink_metadata(&folder) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return vec![crate::issue::OLD_FOLDER.to_string()],
        Err(_) => return Vec::new(),
    }
    let Ok(entries) = fs::read_dir(&folder) else {
        return vec![crate::issue::OLD_FOLDER.to_string()];
    };
    let mut found: Vec<String> = entries
        .take(MOST_OLD_PLANS)
        .filter_map(Result::ok)
        .map(|entry| {
            format!(
                "{}/{}",
                crate::issue::OLD_FOLDER,
                crate::word(entry.file_name().as_bytes())
            )
        })
        .collect();
    found.sort();
    found
}

/// What is left over of one kind (WB-CMD-418): a line `warning:` with how many, where and since when no command reads
/// them, and a line `hint:` with what to do. Nothing where there is none.
fn left_over(err: &mut dyn Write, count: usize, what: &str, place: &str, since: &str, hint: &str) {
    if count == 0 {
        return;
    }
    let (plural, are) = if count == 1 { ("", "is") } else { ("s", "are") };
    let _ = writeln!(
        err,
        "warning: {} {}{} {} {} not read since {}",
        count, what, plural, place, are, since
    );
    crate::refusal::hint(err, hint);
}

/// What to do with `count` refs of one kind, of which `to_take` hold a job still to be taken into a plan: the others are
/// only to be deleted, as a plan holds their job already or it was taken out.
fn left_hint(count: usize, to_take: usize) -> String {
    const DELETE: &str = "\"git update-ref -d <ref>\"";
    let each = if count == 1 { "it" } else { "each" };
    if to_take == 0 {
        format!("{} is in a plan already or was taken out: {}", each, DELETE)
    } else if to_take == count {
        format!("take {} into a plan with \"wb plan -b\", then {}", each, DELETE)
    } else {
        format!(
            "take {} of them into a plan with \"wb plan -b\", then {} for each of the {}",
            to_take, DELETE, count
        )
    }
}

fn refused(err: &mut dyn Write, why: &str) -> i32 {
    crate::refusal::limit(err, "wb upgrade", format_args!("{}. Nothing written.", why))
}

/// Says that no key of the list on the default branch holds the role `unattended`, with how to grant it (WB-UPGRADE-62):
/// granting is a person's, so nothing is written for it. Not said where the list cannot be read, as `wb` cannot tell,
/// nor with no default branch, as there is no list to look in. It only informs, so `-q` leaves it out. `apart` sets it
/// apart by an empty line, after what was written.
fn say_unattended(root: &str, apart: bool, out: &mut dyn Write) {
    use crate::signers::{self, Keys};
    let Some(default) = signers::default_branch(root) else {
        return;
    };
    let held = match signers::load_on(root, Some(&default)) {
        Keys::List(list) => list
            .signers
            .iter()
            .any(|signer| signer.roles.iter().any(|role| role == "unattended")),
        Keys::Missing(_) => false,
        Keys::Fault(_) => return,
    };
    if !held {
        crate::refusal::inform(
            out,
            format_args!(
                "{2}the role unattended is there, and no key of {0} on {1} holds it\n  (use \"unattended\" in the roles of a key of {0} to grant it)",
                signers::PATH,
                crate::issue::shown(signers::short(&default)),
                if apart { "\n" } else { "" }
            ),
        );
    }
}

/// Runs `wb upgrade` in the repository at `root`, against the installed `wb`: its `version` and the revision its
/// package holds in `package`. 0 done and the check holds, or nothing to do; 1 refused, or the check does not
/// hold; 2 the repository is not set up.
pub fn upgrade(
    root: &str,
    version: &str,
    package: &Path,
    dry_run: bool,
    verbose: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let base = Path::new(root).join(CONFIG_FOLDER);
    let config = base.join(CONFIG_FILE);
    let place = format!("{}/{}", CONFIG_FOLDER, CONFIG_FILE);
    let not_set_up = |err: &mut dyn Write| {
        let _ = writeln!(
            err,
            "wb upgrade: {} is not there. Watchbill is not set up in this repository: wb init sets it up.",
            place
        );
        2
    };
    match fs::symlink_metadata(&base) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return refused(
                err,
                &format!("{} is a link, and wb upgrade never follows one", CONFIG_FOLDER),
            )
        }
        Ok(meta) if meta.is_dir() => {}
        _ => return not_set_up(err),
    }
    match fs::symlink_metadata(&config) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return refused(err, &format!("{} is a link, and wb upgrade never follows one", place))
        }
        Ok(meta) if !meta.is_file() => return refused(err, &format!("{} is not a plain file", place)),
        Ok(_) => {}
        Err(_) => return not_set_up(err),
    }
    let pin = match init::read_pin(package) {
        Ok(pin) => pin,
        Err(why) => {
            return refused(
                err,
                &format!("the revision of the installed wb cannot be read: {}", why),
            )
        }
    };
    let old_yml = match crate::bounded::read_plain(&config, crate::bounded::TEXT_CAP) {
        Ok(bytes) => bytes,
        Err(error) => return refused(err, &format!("{} cannot be read ({})", place, error)),
    };
    let document = match yamlfile::load_bytes(&config, old_yml.clone()) {
        Ok(document) => document,
        Err(why) => return refused(err, &why.to_string()),
    };
    if !matches!(document.root().value, Value::Table(_)) {
        return refused(err, &format!("{} is not a mapping of keys and values", place));
    }
    let pinned = if document.has(&[Part::from("watchbill")]) {
        match document.text(&[Part::from("watchbill")]) {
            Ok(pinned) => Some(pinned),
            Err(why) => return refused(err, &why.to_string()),
        }
    } else {
        None
    };
    if let Some(pinned) = &pinned {
        match compare(version, pinned) {
            None => {
                return refused(
                    err,
                    &format!(
                        "the version the repository is pinned to, {}, cannot be compared with the installed version {}: a version is numbers separated by dots",
                        pinned, version
                    ),
                )
            }
            Some(Ordering::Less) => {
                return refused(
                    err,
                    &format!(
                        "the installed wb is version {}, older than version {} that the repository is pinned to. Install wb {} or newer",
                        version, pinned, pinned
                    ),
                )
            }
            _ => {}
        }
    }
    let pinned_hash = document.text(&[Part::from("revision")]).ok();
    // The plans in the folder of before revision 0.13.0 (#362) are named, each with the command that moves it, and
    // none is moved: a plan's files are on its branch, which wb upgrade does not touch.
    // A name is shown escaped, and given a command to paste only where it is a plan's plain name with one of its endings
    // (the review of #432): anyone who can push a file there writes its name.
    // By default all of them are one warning with one hint, as git's (WB-CMD-418); with `-v` each has its own line.
    let left = old_plans(root);
    if verbose {
        for path in &left {
            let how = match crate::issue::plain_old_file(path) {
                true => format!("`{}`", crate::issue::move_command(path)),
                false => "`git mv`, to a name of letters, digits, '.', '_' and '-'".to_string(),
            };
            let _ = writeln!(
                err,
                "wb upgrade: {} is under {}/, where plans were before revision 0.13.0, and wb reads no plan there. wb upgrade moves none: move it on its branch with {}.",
                crate::issue::shown(path),
                crate::issue::OLD_FOLDER,
                how
            );
        }
    } else {
        let one = left.len() == 1;
        left_over(
            err,
            left.len(),
            "file",
            &format!("under {}/", crate::issue::OLD_FOLDER),
            "0.13.0",
            &format!(
                "git mv {0} to {1}/ on {2} branch, or git rm {0}",
                if one { "it" } else { "them" },
                crate::issue::FOLDER,
                if one { "its" } else { "their" }
            ),
        );
    }

    // What there is to write: the roles renamed first (#406), then the files of the revision.
    let mut steps = match project_renames(&base) {
        Ok(steps) => steps,
        Err(why) => return refused(err, &why),
    };
    match file_steps(&base, &pin.files) {
        Ok(found) => steps.extend(found),
        Err(why) => return refused(err, &why),
    };
    let roles = renamed_roles(&steps);
    let old_text = String::from_utf8_lossy(&old_yml).into_owned();
    let (limits_text, limits_said) = match limits_renamed(&old_text, &document) {
        Ok(found) => found,
        Err(why) => return refused(err, &why),
    };
    let document = if limits_said.is_empty() {
        document
    } else {
        match yamlfile::load_bytes(&config, limits_text.clone().into_bytes()) {
            Ok(document) => document,
            Err(why) => return refused(err, &why.to_string()),
        }
    };
    // `quiet_minutes` is taken out after the roles are renamed, so it is said by the role's new name (#658).
    let (limits_text, unquiet_said) = match limits_unquiet(&limits_text, &document) {
        Ok(found) => found,
        Err(why) => return refused(err, &why),
    };
    let document = if unquiet_said.is_empty() {
        document
    } else {
        match yamlfile::load_bytes(&config, limits_text.clone().into_bytes()) {
            Ok(document) => document,
            Err(why) => return refused(err, &why.to_string()),
        }
    };
    let limits_said: Vec<String> = limits_said.into_iter().chain(unquiet_said).collect();
    let added = match missing_patterns(root, &document, version, &pin.hash) {
        Ok(added) => added,
        Err(why) => return refused(err, &why),
    };
    let wanted = [("watchbill", version.to_string()), ("revision", pin.hash.clone())];
    let (yml, set) = match line_steps(&limits_text, &document, &wanted, &added) {
        Ok(found) => found,
        Err(why) => return refused(err, &why),
    };
    // What is renamed is said first (#406).
    let lines: Vec<String> = roles.into_iter().chain(limits_said).chain(set).collect();
    // The fetch line of the jobs (#234, point 15), where the remote `origin` is there and lacks it.
    let fetch = match crate::plan::fetch_missing(root) {
        Ok(fetch) => fetch,
        Err(why) => return refused(err, &why),
    };
    // The refs of 0.12.0 are read by no command (#365): each is named, and none is changed.
    // So is a plan of the old form (#521), which `wb status` names in one line with no repair.
    let refs = crate::plan::old_refs(root);
    let old_form = crate::plan::old_form_refs(root);
    if verbose {
        for (full, why, _) in &refs {
            let _ = writeln!(err, "wb upgrade: {} is {}. It is left as it is.", full, why);
        }
        for (_, why) in &old_form {
            let _ = writeln!(err, "wb upgrade: {}. It is left as it is.", why);
        }
    } else {
        let of = |kind: crate::plan::OldRef| {
            refs.iter()
                .filter(|(full, _, _)| crate::plan::OldRef::of(full) == kind)
                .count()
        };
        let jobs = of(crate::plan::OldRef::Job);
        let to_take = refs
            .iter()
            .filter(|(full, _, to_take)| *to_take && crate::plan::OldRef::of(full) == crate::plan::OldRef::Job)
            .count();
        for (count, to_take, place, since) in [
            (jobs, to_take, format!("under {}", crate::plan::JOBS_PREFIX), "0.14.0"),
            (
                of(crate::plan::OldRef::Of0120),
                of(crate::plan::OldRef::Of0120),
                "of 0.12.0 under refs/watchbill/".to_string(),
                "0.13.0",
            ),
            (
                old_form.len(),
                old_form.len(),
                format!("of the old form under {}", crate::plan::PREFIX),
                "0.14.0",
            ),
        ] {
            let hint = left_hint(count, to_take);
            left_over(err, count, "ref", &place, since, &hint);
        }
        if !(left.is_empty() && refs.is_empty() && old_form.is_empty()) {
            crate::refusal::hint(err, "\"wb upgrade -n -v\" names each with its own command");
        }
    }
    // The line of `.gitignore` that keeps a plan's file out of a commit (#404), where it is not there.
    let ignore = match crate::issue::ignore_line_missing(Path::new(root)) {
        Ok(missing) => missing,
        Err(why) => {
            let _ = writeln!(err, "wb upgrade: {}.", why);
            false
        }
    };
    let ignore_said = format!(
        "  add     the line {} to {}",
        crate::issue::IGNORED,
        crate::issue::GITIGNORE
    );
    let add_ignore = |err: &mut dyn Write| -> Result<(), i32> {
        if !ignore {
            return Ok(());
        }
        crate::issue::add_ignore_line(Path::new(root))
            .map_err(|why| crate::refusal::limit(err, "wb upgrade", format_args!("{}", why)))
    };
    if steps.is_empty() && lines.is_empty() {
        let revision = if verbose {
            pin.hash.clone()
        } else {
            manifest::short(&pin.hash)
        };
        if fetch.is_empty() && !ignore {
            crate::refusal::inform(
                out,
                format_args!("wb upgrade: the repository is at the installed revision, version {}, revision {}. Nothing to do: nothing written.", version, revision),
            );
            say_unattended(root, false, out);
            return 0;
        }
        // Only the fetch line: nothing under .watchbill/ changes, so there is no check to run again and nothing to commit.
        let _ = writeln!(
            out,
            "wb upgrade: the repository is at the installed revision, version {}, revision {}.",
            version, revision
        );
        let _ = writeln!(
            out,
            "{}",
            if dry_run {
                "It would write this:"
            } else {
                "It writes this:"
            }
        );
        if !fetch.is_empty() {
            let _ = writeln!(out, "  add {}", crate::plan::fetch_said(root, &fetch));
        }
        if ignore {
            let _ = writeln!(out, "{}", ignore_said);
        }
        if dry_run {
            let _ = writeln!(out, "--dry-run: Nothing written.");
            say_unattended(root, false, out);
            return 0;
        }
        crate::interrupt::writing();
        if !fetch.is_empty() {
            if let Err(why) = crate::plan::add_fetch(root, &fetch) {
                return refused(
                    err,
                    &format!("the fetch line {} could not be added: {}", fetch.join(" and "), why),
                );
            }
        }
        if let Err(code) = add_ignore(err) {
            return code;
        }
        crate::refusal::inform(out, format_args!("\nWritten."));
        say_unattended(root, true, out);
        return 0;
    }
    match not_committed(root) {
        Err(why) => return refused(err, &why),
        Ok(paths) if !paths.is_empty() => {
            let code = crate::refusal::limit(
                err,
                "wb upgrade",
                format_args!(
                    "these paths under {}/ are not as git holds them committed:",
                    CONFIG_FOLDER
                ),
            );
            for path in &paths {
                let _ = writeln!(err, "  {}", path);
            }
            let _ = writeln!(
                err,
                "wb upgrade writes over the files of the revision only where git holds them, so that git gives them back. Commit each change, or take it back with git, first. Nothing written."
            );
            return code;
        }
        Ok(_) => {}
    }

    let (from, from_hash) = (
        pinned.as_deref().unwrap_or("(none)"),
        pinned_hash.as_deref().unwrap_or("(none)"),
    );
    let _ = if verbose {
        writeln!(
            out,
            "wb upgrade: the repository is pinned to version {}, revision {}; the installed wb is version {}, revision {}.",
            from, from_hash, version, pin.hash
        )
    } else {
        writeln!(
            out,
            "upgrade {} -> {} ({} -> {})",
            crate::issue::shown(from),
            version,
            manifest::short(from_hash),
            manifest::short(&pin.hash)
        )
    };
    let _ = writeln!(
        out,
        "{}",
        if dry_run {
            "It would write these, in this order:"
        } else {
            "It writes these, in this order:"
        }
    );
    // Each in the order it is written (#406, the review of #438): the roles renamed, which the files of the revision
    // and the project's text then are, then watchbill.yml, its roles of `session_limits` with its other lines.
    let role = |line: &&String| line.starts_with("  rename  the role ");
    for line in lines.iter().filter(role) {
        let _ = writeln!(out, "{}", line);
    }
    for step in &steps {
        let _ = writeln!(out, "{}", step.said());
    }
    for line in lines.iter().filter(|line| !role(line)) {
        let _ = writeln!(out, "{}", line);
    }
    if !fetch.is_empty() {
        let _ = writeln!(out, "  add {}", crate::plan::fetch_said(root, &fetch));
    }
    if ignore {
        let _ = writeln!(out, "{}", ignore_said);
    }
    if dry_run {
        let _ = writeln!(out, "--dry-run: Nothing written.");
        say_unattended(root, false, out);
        return 0;
    }

    crate::interrupt::writing();
    let mut done = Vec::new();
    if let Err((path, error)) = apply(&base, &steps, &config, yml.as_bytes(), &old_yml, &mut done) {
        put_back(done);
        let shown = path.strip_prefix(root).map(|path| path.to_path_buf()).unwrap_or(path);
        return crate::refusal::limit(
            err,
            "wb upgrade",
            format_args!(
                "cannot write {}: {}. What it had written is put back. Nothing written.",
                shown.display(),
                error
            ),
        );
    }
    if !fetch.is_empty() {
        if let Err(why) = crate::plan::add_fetch(root, &fetch) {
            return crate::refusal::limit(
                err,
                "wb upgrade",
                format_args!(
                    "the fetch line {} could not be added: {}. The files are written.",
                    fetch.join(" and "),
                    why
                ),
            );
        }
    }
    if let Err(code) = add_ignore(err) {
        return code;
    }
    crate::refusal::inform(out, format_args!("\nWritten.\n\nThe check of wb check:"));
    // not a refusal: the check after the upgrade is an answer, which `check` marks; it ends with 1 where it does not hold.
    let checked = crate::check::check(root, version, package, true, out, err);
    // Said with `-q` too: until the change is committed `wb` runs none of its patterns, and the person has to commit it.
    let _ = writeln!(
        out,
        "\nNothing is committed. Commit the change alone, with nothing else in the commit; until {} is committed, wb runs none of its patterns (#186):",
        place
    );
    let _ = writeln!(
        out,
        "  git add --all -- ':/{0}' && git commit -m 'Watchbill {1}' -- ':/{0}'",
        CONFIG_FOLDER, version
    );
    say_unattended(root, true, out);
    checked
}
