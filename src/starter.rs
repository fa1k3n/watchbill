//! The starter (#84): what `wb start <role>` does after the checks of `wb prompt`. It reads the stamps on the issue,
//! finds the change of a branch, checks the class of the paths a session may change, posts the stamp and
//! starts the session with the runner's `start`.
//!
//! The patterns of `watchbill.yml` that ask the tracker and the git server (`issue_comment`, `issue_comments`,
//! `change_comment`, `change_comments`, `change_of_branch`) are the team's own commands. Each is one line for
//! `/bin/sh -c`, as an agent runs the addresses, run in the root of the checkout, with the values filled in
//! before: each is a plain name (`prompt::is_plain_name`), so no value carries shell into it. The runner's
//! `start` is a list of words, and is run with no shell.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::yamlfile::{self, Part};

/// The roles whose stamps count the rounds of their own role. The fixer counts the reviewer's.
const ROUNDS_OF_THEIR_OWN: [&str; 4] = ["planner", "tester", "coder", "reviewer"];

/// The longest word, with its closing zero byte, that Linux hands a program (`MAX_ARG_STRLEN`).
pub const LONGEST_WORD: usize = 128 * 1024;

thread_local! {
    /// Set by `read_only` for the command that only reads (#254): `held_bytes` then gives the file of `HEAD`.
    static READ_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `place` as `HEAD` has it, read with no replace refs; `None` where it is not in `HEAD`.
fn head_file(root: impl AsRef<std::ffi::OsStr>, place: &str) -> Option<Vec<u8>> {
    let output = Command::new("git")
        .arg("--no-replace-objects")
        .arg("-C")
        .arg(root)
        .arg("show")
        .arg(format!("HEAD:{}", place))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

/// The refusal where `place` is over 1 MiB in `HEAD`, from its size and before the blob is read (#261): a session
/// can commit a big file, and `git show` would hold all of it.
fn head_too_big(root: &str, place: &str) -> Result<(), String> {
    match head_size(Path::new(root), place) {
        Some(size) if size > crate::bounded::TEXT_CAP => Err(format!(
            "{} is over 1 MiB in HEAD, which is too big. A person makes it smaller and commits it",
            place
        )),
        _ => Ok(()),
    }
}

/// The size of `place` in `HEAD`, from the object database with no replace refs, without reading the file.
fn head_size(root: &Path, place: &str) -> Option<u64> {
    let output = Command::new("git")
        .arg("--no-replace-objects")
        .arg("-C")
        .arg(root)
        .arg("cat-file")
        .arg("-s")
        .arg(format!("HEAD:{}", place))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}

/// The read-only mode of `read_only`, held for the life of the command: dropping it ends the mode, so that the
/// refusal of #186 holds again for whatever runs after it on the thread.
#[must_use = "the mode ends when the guard is dropped"]
pub struct ReadOnly(());

impl Drop for ReadOnly {
    fn drop(&mut self) {
        READ_ONLY.with(|flag| flag.set(false));
    }
}

/// Why `read_only` did not begin: what the command says, and how it ends. Not set up is 2; a file that is set up
/// and refused (over 1 MiB in `HEAD`) is 1, as a refusal is in every command.
#[derive(Debug)]
pub struct NotRead {
    pub status: i32,
    pub why: String,
}

/// For a command that only reads (#254: `wb status`, `wb view`). `Err` where `watchbill.yml` is not in `HEAD` at
/// all (the repository is not set up). Otherwise, while the guard is held, every pattern and key is read from the
/// file of `HEAD`, never the working tree's, and the result says whether the working tree's file differs from
/// it (a file missing there counts as differing): the command says so on standard error and goes on.
pub fn read_only(root: &str) -> Result<(ReadOnly, bool), NotRead> {
    let place = format!("{}/{}", crate::init::CONFIG_FOLDER, crate::init::CONFIG_FILE);
    head_too_big(root, &place).map_err(|why| NotRead { status: 1, why })?;
    let Some(head) = head_file(root, &place) else {
        if !Path::new(root).join(&place).is_file() {
            return Err(NotRead {
                status: 2,
                why: format!("{} is not there. Watchbill is not set up in this repository", place),
            });
        }
        return Err(NotRead {
            status: 2,
            why: format!(
                "{} is not in HEAD. Watchbill is not set up in this repository: commit the file first",
                place
            ),
        });
    };
    READ_ONLY.with(|flag| flag.set(true));
    Ok((ReadOnly(()), working_tree_differs(&Path::new(root).join(&place), &head)))
}

/// Whether the working tree's file is not the file of `HEAD`. What is not a plain file (a FIFO, a device, a folder, a
/// symlink) or is over 1 MiB counts as differing and is never opened: reading it could wait or grow without end.
fn working_tree_differs(path: &Path, head: &[u8]) -> bool {
    match crate::bounded::read_plain(path, crate::bounded::TEXT_CAP) {
        Ok(now) => now != head,
        Err(_) => true,
    }
}

/// A file of the project's text (#211) as `HEAD` has it: `Ok(Some(bytes))` where the working tree's file is the
/// file of `HEAD`, `Ok(None)` where it is in neither, and otherwise the refusal, which names the file: it differs,
/// it is in the working tree and not in `HEAD`, or it is in `HEAD` and not in the working tree. The working tree's
/// file is compared by `working_tree_differs`, so a FIFO, a device, a folder, a link or a file over the cap counts
/// as differing and is never opened. The caller has seen that no folder on the way is a link.
pub fn project_text(root: &Path, place: &str) -> Result<Option<Vec<u8>>, String> {
    // A file of `HEAD` over the cap is refused by its size, before it is read whole.
    if head_size(root, place).is_some_and(|size| size > 1024 * 1024) {
        return Err(format!("{} is over 1 MiB in HEAD, which is too big for a part of a prompt. A person makes it smaller and commits it", place));
    }
    let head = head_file(root, place);
    let path = root.join(place);
    let there = !matches!(std::fs::symlink_metadata(&path), Err(error) if error.kind() == std::io::ErrorKind::NotFound);
    let said = match (&head, there) {
        (None, false) => return Ok(None),
        (None, true) => "is not in HEAD",
        (Some(_), false) => "is in HEAD and not in the working tree",
        (Some(bytes), true) if working_tree_differs(&path, bytes) => "differs from HEAD",
        (Some(bytes), true) => return Ok(Some(bytes.clone())),
    };
    Err(format!(
        "{} {}, and a session is told what HEAD holds: a person reads the change and commits it, or takes it back with git, before the next command. Nothing is handed out",
        place, said
    ))
}

/// The line that a command that only reads says where `read_only` found a difference.
pub fn drift_line(name: &str) -> String {
    format!(
        "{}: {}/{} differs from HEAD. It goes on with the file as HEAD has it: a pattern changed only in the working tree is not run.",
        name,
        crate::init::CONFIG_FOLDER,
        crate::init::CONFIG_FILE
    )
}

/// The limit of #186: `watchbill.yml` at `root` is held as `HEAD` has it. A pattern of the file is run as the
/// person, so a file that a session changed and nobody committed is never run. `Ok(Some(bytes))` where the file
/// in the working tree is the file of `HEAD` byte for byte: the bytes are those of `HEAD`, and every pattern is
/// parsed from them, so the file is not read again (`settings`). `Ok(None)` where there is no file in the working
/// tree (the commands say that themselves); otherwise the refusal, which names the file. `HEAD` is read with no
/// replace refs, which a session can write with nothing on the branch to show it. No flag lifts it.
pub fn held_bytes(root: &str) -> Result<Option<Vec<u8>>, String> {
    let place = format!("{}/{}", crate::init::CONFIG_FOLDER, crate::init::CONFIG_FILE);
    head_too_big(root, &place)?;
    // A command that only reads (`read_only`) goes on with the file of `HEAD`, before the working tree is looked at.
    if READ_ONLY.with(|flag| flag.get()) {
        // In this mode the working tree is never the fallback: `HEAD`'s file was there when the mode began.
        return match head_file(root, &place) {
            Some(bytes) => Ok(Some(bytes)),
            None => Err(format!(
                "{} could not be read from HEAD. Nothing is run and nothing is posted",
                place
            )),
        };
    }
    // The file is read by the one reader (#261): what is not a plain file, or is over the cap, is never opened.
    let now = match crate::bounded::read_plain(&Path::new(root).join(&place), crate::bounded::TEXT_CAP) {
        Ok(now) => Some(now),
        Err(crate::bounded::Fault::NotPlain | crate::bounded::Fault::TooBig(_)) => None,
        Err(_) => return Ok(None),
    };
    let mut keys = String::new();
    let said = match (head_file(root, &place), now) {
        (Some(bytes), Some(now)) if bytes == now => return Ok(Some(bytes)),
        (Some(head), now) => {
            if let Some(now) = now {
                keys = keys_that_differ(Path::new(root), &place, head, now);
            }
            "differs from HEAD"
        }
        (None, Some(_)) => "is not in HEAD",
        (None, None) => "is not a plain file of 1 MiB or less",
    };
    // The keys and the command come before the closing words, so that a word a command adds after the refusal does
    // not follow the command a person copies.
    let (before, after) = if keys.is_empty() {
        ("", " ")
    } else {
        (keys.as_str(), "\n")
    };
    Err(format!(
        "{} {}, and a pattern of it is run as the person: a person reads the change and commits it, or takes it back with git, before the next command.{}{}Nothing is run and nothing is posted",
        place, said, before, after
    ))
}

/// The lines that follow the refusal where the file differs from `HEAD` (#397): each top-level key that differs
/// (`changed`, `added` or `removed`), one to a line, the key as the loader reads it from both files, and
/// the command that shows the whole change. Where `watchbill:` is among them and the tree is what `wb upgrade`
/// writes, it says so: the step is then to commit it. Where either file cannot be read through the loader, the
/// keys are not named and only the command is.
fn keys_that_differ(root: &Path, place: &str, head: Vec<u8>, now: Vec<u8>) -> String {
    let path = root.join(place);
    let both = (
        yamlfile::load_bytes(&path, head).ok(),
        yamlfile::load_bytes(&path, now).ok(),
    );
    let mut lines = String::new();
    let mut upgrade = false;
    if let (Some(before), Some(after)) = (both.0, both.1) {
        let table = |document: &yamlfile::Document| match &document.root().value {
            yamlfile::Value::Table(entries) => entries.clone(),
            _ => Vec::new(),
        };
        let (before_keys, after_keys) = (table(&before), table(&after));
        let mut said = Vec::new();
        for (key, node) in &after_keys {
            match before_keys.iter().find(|(name, _)| name.text == key.text) {
                Some((_, was)) if crate::upgrade::same(was, node) => {}
                Some(_) => said.push(format!("  changed: {}", key.text)),
                None => said.push(format!("  added: {}", key.text)),
            }
        }
        for (key, _) in &before_keys {
            if !after_keys.iter().any(|(name, _)| name.text == key.text) {
                said.push(format!("  removed: {}", key.text));
            }
        }
        for line in said {
            lines.push('\n');
            lines.push_str(&line);
        }
        upgrade = lines.contains("\n  changed: watchbill") && is_the_upgrade(&before, &after);
    }
    lines.push_str(&format!("\n  the whole change: git diff {}", place));
    if upgrade {
        lines.push_str("\n  this is the output of `wb upgrade`, not yet committed: a person commits it");
    }
    lines
}

/// Whether `after` is what `wb upgrade` writes over `before`: `before` pinned to a version older than this
/// `wb`, and `after` pinned to this `wb` and to the revision its package holds.
fn is_the_upgrade(before: &yamlfile::Document, after: &yamlfile::Document) -> bool {
    let text = |document: &yamlfile::Document, key: &str| document.text(&[Part::from(key)]).ok();
    let (Some(was), Some(now)) = (text(before, "watchbill"), text(after, "watchbill")) else {
        return false;
    };
    if now != crate::VERSION || crate::upgrade::compare(crate::VERSION, &was) != Some(std::cmp::Ordering::Greater) {
        return false;
    }
    match crate::manifest::manifest(crate::manifest::PACKAGE_FOLDER) {
        Ok(manifest) => text(after, "revision").is_some_and(|hash| hash == crate::manifest::hash_of(&manifest)),
        Err(_) => false,
    }
}

/// As `held_bytes`, for the commands that read no pattern from the file themselves.
pub fn held(root: &str) -> Result<(), String> {
    held_bytes(root).map(|_| ())
}

/// `watchbill.yml` at `root`, read through the one loader from the bytes of `HEAD` that `held_bytes` read: the
/// file is held (refused where it differs) and read once. Where there is no file in the working tree, it is read
/// from there as before, and the loader says why it cannot be.
pub fn settings(root: &str) -> Result<yamlfile::Document, String> {
    let path = Path::new(root)
        .join(crate::init::CONFIG_FOLDER)
        .join(crate::init::CONFIG_FILE);
    match held_bytes(root)? {
        Some(bytes) => yamlfile::load_bytes(&path, bytes).map_err(|why| why.to_string()),
        None => yamlfile::load(&path).map_err(|why| why.to_string()),
    }
}

/// The key of `watchbill.yml` that names, by role, the resources a session of that role needs (#388).
pub const RESOURCES_KEY: &str = "resources";

/// The names of `resources.<role>` of `watchbill.yml` (#388): a list, each once and in the form of a name (WB-RES-36),
/// or none where the key is not there.
/// The key is a mapping from the roles; a key that is not a role is refused, naming its place.
pub fn role_resources(document: &yamlfile::Document, role: &str) -> Result<Vec<String>, String> {
    let top = [Part::from(RESOURCES_KEY)];
    if !document.has(&top) {
        return Ok(Vec::new());
    }
    let fault = |why: yamlfile::YamlError| why.to_string();
    let mut found = Vec::new();
    for key in document.table(&top).map_err(fault)? {
        let place = [Part::from(RESOURCES_KEY), Part::from(key.as_str())];
        if !crate::rules::ROLES.contains(&key.as_str()) {
            let why = match crate::rules::renamed(&key) {
                Some(new) => format!(
                    "`{}` is the role {} since 0.13.0, and is not read: name it {}",
                    key, new, new
                ),
                None => format!("`{}` is not one of the roles: {}", key, crate::rules::ROLES.join(", ")),
            };
            return Err(document.fail(&place, &why, true).to_string());
        }
        let names = document.texts(&place, true).map_err(fault)?;
        for (index, name) in names.iter().enumerate() {
            let mut at = place.to_vec();
            at.push(Part::Index(index));
            if let Some(why) = crate::confidentiality::name_fault(name) {
                return Err(document.fail(&at, &why, false).to_string());
            }
            if names[..index].contains(name) {
                return Err(document
                    .fail(
                        &at,
                        &format!(
                            "the resource `{}` is written twice in `{}.{}`; each is written once",
                            crate::issue::shown(name),
                            RESOURCES_KEY,
                            key
                        ),
                        false,
                    )
                    .to_string());
            }
        }
        if key == role {
            found = names;
        }
    }
    Ok(found)
}

/// The resources a session takes (#388, WB-BUILD-291): its runner's `uses`, its role's `resources` in `watchbill.yml`
/// and its plan's `resources`, together, each once, in the order of their names. A name that the organisation's file
/// (`file`, read as `organisation`) does not name is refused, naming it and where it is written (WB-BUILD-294).
pub fn resources(
    root: &str,
    role: &str,
    file: &Path,
    organisation: &crate::confidentiality::Organisation,
    runner: &crate::confidentiality::Runner,
    plan: Option<&[String]>,
) -> Result<Vec<String>, String> {
    let of_role = role_resources(&settings(root)?, role)?;
    let named: Vec<&str> = organisation
        .resources
        .iter()
        .map(|resource| resource.name.as_str())
        .collect();
    let unknown = |name: &str, place: String| {
        let have = if named.is_empty() {
            "it names none".to_string()
        } else {
            format!("its resources are: {}", named.join(", "))
        };
        format!(
            "the resource `{}` of {} is not a resource of the organisation's file {}; {}. A session takes only a resource the organisation names. Nothing is posted, and no session is started",
            crate::issue::shown(name),
            place,
            file.display(),
            have
        )
    };
    let mut all = std::collections::BTreeSet::new();
    let places = [
        (
            runner.uses.as_slice(),
            format!(
                "`uses` of the runner '{}' in the organisation's file",
                crate::issue::shown(&runner.name)
            ),
        ),
        (
            of_role.as_slice(),
            format!("`{}.{}` in watchbill.yml", RESOURCES_KEY, role),
        ),
        (plan.unwrap_or_default(), "`resources` in the plan's file".to_string()),
    ];
    for (names, place) in places {
        for name in names {
            if !named.contains(&name.as_str()) {
                return Err(unknown(name, place));
            }
            all.insert(name.clone());
        }
    }
    Ok(all.into_iter().collect())
}

/// Runs one pattern, filled, as one line of `/bin/sh -c` in `root`, with `input` on standard input or
/// nothing. Standard error is the person's. The result is what it printed on standard output; a command
/// that cannot be run, or ends with anything but 0, is refused with the key of the pattern named.
pub fn run(root: &str, key: &str, line: &str, input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    held(root)?;
    run_held(root, key, line, input)
}

/// As `run`, where `held` was checked already in this run: for the patterns that `wb status` runs side by side
/// (#569), as the mode that `held` reads belongs to the thread that set it.
pub fn run_held(root: &str, key: &str, line: &str, input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(line)
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    command.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut child = command
        .spawn()
        .map_err(|error| format!("`{}` of watchbill.yml could not be run: {}", key, error))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        // A command that does not read all of it still ends as it ends; its status says what happened.
        let _ = stdin.write_all(input);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("`{}` of watchbill.yml could not be waited for: {}", key, error))?;
    match output.status.code() {
        Some(0) => Ok(output.stdout),
        Some(code) => Err(format!("`{}` of watchbill.yml ended with {}", key, code)),
        None => Err(format!("`{}` of watchbill.yml was ended by a signal", key)),
    }
}

/// Runs one pattern as `run` does, with nothing on standard input, and reads what it prints through `cap` (#295):
/// a pattern that prints more is ended, and refused with its key named.
pub fn run_capped(root: &str, key: &str, line: &str, cap: u64) -> Result<Vec<u8>, String> {
    held(root)?;
    run_capped_held(root, key, line, cap)
}

/// As `run_capped`, where `held` was checked already in this run, as for `run_held` (#569).
pub fn run_capped_held(root: &str, key: &str, line: &str, cap: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(line)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = command
        .spawn()
        .map_err(|error| format!("`{}` of watchbill.yml could not be run: {}", key, error))?;
    let mut printed = Vec::new();
    let read = match child.stdout.take() {
        Some(out) => out.take(cap + 1).read_to_end(&mut printed).map(|_| ()),
        None => Ok(()),
    };
    if printed.len() as u64 > cap {
        // The pipe is closed with `take`: what the command starts after this gets no more room to print.
        let _ = child.kill();
        let _ = child.wait();
        let most = if cap.is_multiple_of(1024 * 1024) {
            format!("{} MiB", cap / (1024 * 1024))
        } else {
            format!("{} bytes", cap)
        };
        return Err(format!(
            "`{}` of watchbill.yml printed more than {}, and no more of it is read",
            key, most
        ));
    }
    let status = child
        .wait()
        .map_err(|error| format!("`{}` of watchbill.yml could not be waited for: {}", key, error))?;
    read.map_err(|error| format!("what `{}` of watchbill.yml printed could not be read: {}", key, error))?;
    match status.code() {
        Some(0) => Ok(printed),
        Some(code) => Err(format!("`{}` of watchbill.yml ended with {}", key, code)),
        None => Err(format!("`{}` of watchbill.yml was ended by a signal", key)),
    }
}

/// How much of a pattern's standard error `run_said_held` keeps (#573): the rest is read and dropped, so that a
/// pattern that writes without end does not fill memory.
pub const SAID_CAP: u64 = 64 * 1024;

/// A pattern that failed, run by `run_said_held` (#573): why, as `run_held` says it, and the first line of its
/// standard error that is not empty, where it wrote one.
#[derive(Debug)]
pub struct Failed {
    pub why: String,
    pub said: Option<String>,
}

/// How many characters of a pattern's line `run_said_held` hands back (#573): a longer line is cut there, and `…` put
/// after it, so that it stays one short line on the terminal.
pub const SAID_CHARS: usize = 200;

/// The first line of `bytes` that is not empty, with its `\r` and its end trimmed, as it is (not escaped), cut to
/// `SAID_CHARS` characters.
fn first_line(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let line = text
        .lines()
        .map(|line| line.trim_end())
        .find(|line| !line.trim().is_empty())?;
    Some(match line.char_indices().nth(SAID_CHARS) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_string(),
    })
}

/// As `run_held` with nothing on standard input, and `run_capped_held` where `cap` is given, for the patterns that
/// `wb status` runs (#573): the pattern's standard error is read, never passed to the terminal. Where the pattern ends
/// with 0 it is dropped; where it fails, its first line that is not empty is handed back with why. Of the standard
/// error, at most `SAID_CAP` bytes are kept.
pub fn run_said_held(root: &str, key: &str, line: &str, cap: Option<u64>) -> Result<Vec<u8>, Failed> {
    use std::io::Read;
    let failed = |why: String, said: Option<String>| Failed { why, said };
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg(line)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| failed(format!("`{}` of watchbill.yml could not be run: {}", key, error), None))?;
    // Standard error is read beside standard output, so that neither pipe fills while the other is read.
    let reader = child.stderr.take().map(|mut stderr| {
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            let _ = (&mut stderr).take(SAID_CAP).read_to_end(&mut kept);
            let _ = std::io::copy(&mut stderr, &mut std::io::sink());
            kept
        })
    });
    let mut printed = Vec::new();
    let read = match (child.stdout.take(), cap) {
        (Some(out), Some(cap)) => out.take(cap + 1).read_to_end(&mut printed).map(|_| ()),
        (Some(mut out), None) => out.read_to_end(&mut printed).map(|_| ()),
        (None, _) => Ok(()),
    };
    if let Some(cap) = cap.filter(|cap| printed.len() as u64 > *cap) {
        // As `run_capped_held`. The reader of standard error is not waited for: what the command started may hold
        // the pipe open after it is ended.
        let _ = child.kill();
        let _ = child.wait();
        let most = if cap.is_multiple_of(1024 * 1024) {
            format!("{} MiB", cap / (1024 * 1024))
        } else {
            format!("{} bytes", cap)
        };
        return Err(failed(
            format!(
                "`{}` of watchbill.yml printed more than {}, and no more of it is read",
                key, most
            ),
            None,
        ));
    }
    let status = child.wait().map_err(|error| {
        failed(
            format!("`{}` of watchbill.yml could not be waited for: {}", key, error),
            None,
        )
    })?;
    let said = reader
        .and_then(|reader| reader.join().ok())
        .and_then(|kept| first_line(&kept));
    read.map_err(|error| {
        failed(
            format!("what `{}` of watchbill.yml printed could not be read: {}", key, error),
            said.clone(),
        )
    })?;
    match status.code() {
        Some(0) => Ok(printed),
        Some(code) => Err(failed(format!("`{}` of watchbill.yml ended with {}", key, code), said)),
        None => Err(failed(
            format!("`{}` of watchbill.yml was ended by a signal", key),
            said,
        )),
    }
}

/// The stamps on an issue or a change: each `[stamp] <role> round <n>` line that a pattern printed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stamps {
    /// Where they were read: `issue 54` or `change 174`.
    pub on: String,
    /// The key of the pattern that printed them.
    pub key: String,
    /// The role and the round of each stamp, in the order they were printed.
    pub found: Vec<(String, u64)>,
}

impl Stamps {
    /// How many stamps of a role there are.
    pub fn count(&self, role: &str) -> usize {
        self.found.iter().filter(|(name, _)| name == role).count()
    }

    /// The round of a session of `role` (#84): one more than the stamps of its role, and for the fixer the
    /// number of reviewer stamps, as it answers the last review. A fixer with no reviewer before it is refused.
    /// The second value says what was worked out, and from what.
    pub fn round_of(&self, role: &str) -> Result<(usize, String), String> {
        let counted = if ROUNDS_OF_THEIR_OWN.contains(&role) {
            role
        } else {
            "reviewer"
        };
        let found = self.count(counted);
        let stamps = match found {
            0 => format!("no {} stamp", counted),
            1 => format!("1 {} stamp", counted),
            n => format!("{} {} stamps", n, counted),
        };
        if counted == role {
            return Ok((found + 1, format!("round {} ({} on {})", found + 1, stamps, self.on)));
        }
        if found == 0 {
            return Err(no_review(&self.on, &self.key));
        }
        Ok((found, format!("round {} ({} on {})", found, stamps, self.on)))
    }
}

/// Why a fixer is refused when there is no reviewer stamp: the rule table's order, the fixer follows the reviewer.
/// `key` is empty where the stamps were read from the plan's ref (#236), and no pattern printed them.
pub fn no_review(on: &str, key: &str) -> String {
    let from = if key.is_empty() {
        String::new()
    } else {
        format!(" (from `{}` of watchbill.yml)", key)
    };
    format!(
        "the fixer follows the reviewer (the rule table: the fixer answers the findings of a review), and there is no reviewer stamp on {}{}. The fixer has nothing to answer",
        on, from
    )
}

/// Reads the stamps that the pattern `key`, filled as `line`, prints for `on`: one comment's first line to a
/// line. Only the lines `[stamp] <role> round <n>` are read; every stamp is posted by `wb`, so their form is
/// known, and a line of another form is not a stamp.
pub fn read_stamps(root: &str, key: &str, line: &str, on: &str) -> Result<Stamps, String> {
    let printed = run(root, key, line, None)?;
    let found = stamps_in(&String::from_utf8_lossy(&printed));
    Ok(Stamps {
        on: on.to_string(),
        key: key.to_string(),
        found,
    })
}

/// The role and the round of a line `<start><role> round <n>`, where `start` is `[stamp] ` or `[revert] `. A role
/// named as it was until 0.13.0 is given under the name it has now (#406), so that a plan begun then goes on.
pub(crate) fn role_and_round(start: &str, line: &str) -> Option<(String, u64)> {
    let rest = line.trim_end_matches('\r').strip_prefix(start)?;
    match rest.split(' ').collect::<Vec<_>>().as_slice() {
        [role, "round", n] if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => {
            Some((crate::rules::now_named(role).to_string(), n.parse().ok()?))
        }
        _ => None,
    }
}

/// A first line of the plan's ref as `wb status` and `wb log` show it (#406): a role named as it was until 0.13.0 is
/// shown under the name it has now, in a stamp, a marker or the role after `>` in an answer. The name of a question
/// stays as it was asked, as a record is never changed.
pub fn said_now(line: &str) -> String {
    for start in ["[stamp] ", "[revert] "] {
        if let Some((role, round)) = role_and_round(start, line) {
            return format!("{}{} round {}", start, role, round);
        }
    }
    if !line.starts_with("[answers] ") {
        return line.to_string();
    }
    line.split(' ')
        .map(|word| match word.split_once('>') {
            Some((name, role)) => format!("{}>{}", name, crate::rules::now_named(role)),
            None => word.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Which of the lines of `text` are taken back (#142), one flag to a line: see `counted`. A marker is not
/// taken back itself in this list: it is what took the others back. A `[revert] planner` counts for nothing:
/// the planner is taken back with git, and `wb revert` refuses it, so one posted by hand is not read.
pub fn taken_back(text: &str) -> Vec<bool> {
    let lines: Vec<&str> = text.lines().map(|line| line.trim_end_matches('\r')).collect();
    let mut kept: Vec<usize> = Vec::new();
    let mut gone = vec![false; lines.len()];
    for (at, line) in lines.iter().enumerate() {
        // A checkout of a change with no plan (#366) keeps the stamp it names and takes back what follows it.
        if let Some((role, n)) = role_and_round("[checkout] ", line) {
            if let Some(held) = kept
                .iter()
                .rposition(|held| role_and_round("[stamp] ", lines[*held]) == Some((role.clone(), n)))
            {
                for dropped in kept.drain(held + 1..) {
                    gone[dropped] = true;
                }
            }
            continue;
        }
        match role_and_round("[revert] ", line) {
            Some((role, n)) if role != "planner" => {
                if let Some(held) = kept
                    .iter()
                    .rposition(|held| role_and_round("[stamp] ", lines[*held]) == Some((role.clone(), n)))
                {
                    for dropped in kept.drain(held..) {
                        gone[dropped] = true;
                    }
                }
            }
            _ => kept.push(at),
        }
    }
    gone
}

/// The first lines of comments that still count (#142), one to a line. A line `[revert] <role> round <n>` takes
/// back the last `[stamp] <role> round <n>` before it and every line after that stamp, up to the marker: stamps,
/// questions and answers, whatever their role. A line `[checkout] <role> round <n>` of a change (#366) keeps that
/// stamp and takes back every line after it, up to the marker. The marker goes too. A marker with no such stamp before it counts
/// for nothing. A marker is read only as the whole of a first line, as a stamp is. A marker of the planner is
/// not read (`taken_back`).
pub fn counted(text: &str) -> Vec<String> {
    let gone = taken_back(text);
    text.lines()
        .map(|line| line.trim_end_matches('\r'))
        .zip(gone)
        .filter(|(line, gone)| {
            !gone
                && role_and_round("[revert] ", line).is_none_or(|(role, _)| role == "planner")
                && role_and_round("[checkout] ", line).is_none()
        })
        .map(|(line, _)| line.to_string())
        .collect()
}

/// What the CI of a change says (#127): the word that `change_checks` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ci {
    Green,
    Red,
    Pending,
}

impl Ci {
    /// The word as `change_checks` prints it.
    pub fn word(self) -> &'static str {
        match self {
            Ci::Green => "green",
            Ci::Red => "red",
            Ci::Pending => "pending",
        }
    }

    /// Why a review is not started on a change with this CI, or none for green.
    pub fn refusal(self, change: &str) -> Option<String> {
        match self {
            Ci::Green => None,
            Ci::Pending => Some(format!("the CI of change {} is pending: wait for it to end, then start the reviewer again.", change)),
            Ci::Red => Some(format!(
                "the CI of change {} is red, so no reviewer is started: the change goes to a person. The CI builds the whole tree and runs every test after a change built in a view, so the lists or the stubs of the planner may be wrong.",
                change
            )),
        }
    }
}

/// Reads the CI of `change` by `change_checks` of `watchbill.yml` at `root`, run for the change: `None` when the
/// file has no `change_checks`. What it prints must be one word, `green`, `red` or `pending`, around which space
/// and a line end are left out; any other text, or a status but 0, is refused with the key named.
pub fn ci(root: &str, change: Option<&str>) -> Result<Option<Ci>, String> {
    let Some(line) = crate::prompt::pattern_of(root, "change_checks").map_err(|why| why.to_string())? else {
        return Ok(None);
    };
    let Some(change) = change.filter(|change| crate::prompt::is_plain_name(change)) else {
        return Err(
            "the CI is read by `change_checks` of watchbill.yml for a change, and there is none. Give --change"
                .to_string(),
        );
    };
    let printed = run(root, "change_checks", &line.replace("{change}", change), None)?;
    let printed = String::from_utf8_lossy(&printed);
    match printed.trim() {
        "green" => Ok(Some(Ci::Green)),
        "red" => Ok(Some(Ci::Red)),
        "pending" => Ok(Some(Ci::Pending)),
        other => {
            let shown: String = other.chars().take(80).collect();
            Err(format!(
                "`change_checks` of watchbill.yml printed \"{}\", and it must print one word: green, red or pending",
                shown.escape_debug()
            ))
        }
    }
}

/// The stamps in the first lines of comments, one to a line, that still count (`counted`): the role and the
/// round of each `[stamp] <role> round <n>`.
pub fn stamps_in(text: &str) -> Vec<(String, u64)> {
    counted(text)
        .iter()
        .filter_map(|line| role_and_round("[stamp] ", line))
        .collect()
}

/// The open changes that `change_of_branch`, filled as `line`, prints: one to a line, empty lines left out.
pub fn open_changes(root: &str, line: &str) -> Result<Vec<String>, String> {
    let printed = run(root, "change_of_branch", line, None)?;
    Ok(changes_in(&printed))
}

/// The open changes in what `change_of_branch` printed: one to a line, empty lines left out.
pub fn changes_in(printed: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(printed)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// A path of `classed` or of `changes`, as its parts: `.` and empty parts left out.
pub(crate) fn parts(path: &str) -> Vec<&str> {
    path.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect()
}

/// The classed paths of `watchbill.yml` at `root` (#84): the list `classed`, or `None` when the file has none,
/// and then every path is classed. A list that is not of relative paths without `..` is refused with its place.
pub fn classed(root: &str) -> Result<Option<Vec<String>>, String> {
    let document = settings(root)?;
    let place = [Part::from("classed")];
    if !document.has(&place) {
        return Ok(None);
    }
    let paths = document.texts(&place, true).map_err(|why| why.to_string())?;
    for (index, path) in paths.iter().enumerate() {
        if path.starts_with('/') || parts(path).is_empty() || parts(path).contains(&"..") {
            let at = [Part::from("classed"), Part::from(index)];
            return Err(document
                .fail(&at, "a classed path is a file or a folder from the root of the repository, not `/` at its start, with no `..`, and not the root", false)
                .to_string());
        }
    }
    Ok(Some(paths))
}

/// Whether two paths meet: one is the other, or lies below it.
pub(crate) fn meet(one: &str, other: &str) -> bool {
    let (one, other) = (parts(one), parts(other));
    let shorter = one.len().min(other.len());
    one[..shorter] == other[..shorter]
}

/// Refuses classed code (#84): a path of `changes` that meets a classed path, or, where `changes` is not known
/// (no plan's file), any classed path at all. With no `classed` in `watchbill.yml`, every path is classed:
/// where a class is not given, the most restrictive applies. A session sees the whole checkout until #65.
pub fn class(root: &str, changes: Option<&[String]>) -> Result<(), String> {
    let classed = classed(root)?;
    let until = "Classed code is not worked on by a session started here until a session sees only its files (#65)";
    match (changes, classed) {
        (None, Some(list)) if list.is_empty() => Ok(()),
        (None, None) => Err(format!(
            "watchbill.yml says no `classed`, so every path is classed, and with no plan's file the paths the session may change are not known. {}. Write the classed paths as `classed: [<paths>]`, or `classed: []` when no code is classed.",
            until
        )),
        (None, Some(list)) => Err(format!(
            "with no plan's file the paths the session may change are not known, and `classed` of watchbill.yml names {}. {}. The role is started here only with a plan's file, or with `classed: []`.",
            list.join(", "),
            until
        )),
        (Some(changes), None) => match changes.first() {
            None => Ok(()),
            Some(_) => Err(format!(
                "watchbill.yml says no `classed`, so every path is classed, and the plan's `changes` hold {}. {}. Write the classed paths as `classed: [<paths>]`, or `classed: []` when no code is classed.",
                changes.join(", "),
                until
            )),
        },
        (Some(changes), Some(list)) => {
            let hit: Vec<&str> = changes.iter().filter(|path| list.iter().any(|classed| meet(path, classed))).map(String::as_str).collect();
            if hit.is_empty() {
                return Ok(());
            }
            Err(format!("the plan's `changes` hold classed code: {} (`classed` of watchbill.yml: {}). {}.", hit.join(", "), list.join(", "), until))
        }
    }
}

/// The words of `start` with `{model}`, `{effort}` and `{prompt}` filled, in one pass over each word: what
/// is put in is not read again.
pub fn fill(words: &[String], model: &str, effort: &str, prompt: &str) -> Vec<String> {
    words
        .iter()
        .map(|word| {
            let mut out = String::new();
            let mut rest = word.as_str();
            while let Some(open) = rest.find('{') {
                out.push_str(&rest[..open]);
                let after = &rest[open..];
                let value = [("{model}", model), ("{effort}", effort), ("{prompt}", prompt)]
                    .into_iter()
                    .find(|(name, _)| after.starts_with(name) && !out.ends_with('$'));
                match value {
                    Some((name, value)) => {
                        out.push_str(value);
                        rest = &after[name.len()..];
                    }
                    None => {
                        out.push('{');
                        rest = &after[1..];
                    }
                }
            }
            out.push_str(rest);
            out
        })
        .collect()
}

/// Starts the session: the words of `start`, filled, with no shell, in `root`, in the foreground, with the
/// person's standard input, output and error. While it runs, an interrupt or a quit at the terminal goes to
/// the session and does not end `wb` (`interrupt::hold`). The result is the session's status.
pub fn session(root: &str, words: &[String]) -> Result<std::process::ExitStatus, String> {
    let (program, rest) = words.split_first().ok_or_else(|| "`start` holds no word".to_string())?;
    let held = crate::interrupt::hold();
    let mut child = Command::new(program)
        .args(rest)
        .current_dir(root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| {
            format!(
                "the session could not be started: {} could not be run: {}",
                program, error
            )
        })?;
    held.session(child.id());
    let status = child.wait();
    held.ended();
    status.map_err(|error| format!("the session could not be waited for: {}", error))
}
