//! Running the sandbox: starting bubblewrap, watching the session, and finding the last change in the view.

use super::git::{bounded, deadline, line};
use super::make::View;
use super::sandbox::{arguments_reaching, system, without_logins, Layout, Plan, UNSHARE};
use super::shared::{head_of, on_view, short, test_seconds, VIEW_DEADLINE};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

/// Whether a session in a sandbox has a controlling terminal: only where the kernel refuses a program the
/// injection of input into its terminal (`TIOCSTI`), as `dev.tty.legacy_tiocsti = 0` says. Elsewhere a session
/// could type into the person's shell after it ends, and it is given no controlling terminal.
pub fn new_session() -> bool {
    fs::read_to_string("/proc/sys/dev/tty/legacy_tiocsti")
        .map(|text| text.trim() != "0")
        .unwrap_or(true)
}

/// Whether bubblewrap at `bwrap` can make a sandbox on this machine: it is there, and runs `/usr/bin/true` in
/// the namespaces and the system of a view. The error says why not.
pub fn works(bwrap: &Path) -> Result<(), String> {
    if !bwrap.is_file() {
        return Err(format!(
            "there is no {}, and every session that wb start starts runs in a view, in bubblewrap. Install the package bubblewrap",
            bwrap.display()
        ));
    }
    let mut command = Command::new(bwrap);
    command.args(UNSHARE).args(system()).args(["--", "/usr/bin/true"]);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let output = command
        .output()
        .map_err(|error| format!("{} could not be run: {}", bwrap.display(), error))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let first = said
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("it said nothing")
        .trim()
        .to_string();
    let off = match fs::read_to_string("/proc/sys/user/max_user_namespaces") {
        Ok(text) if text.trim() == "0" => {
            " User namespaces are off on this machine: /proc/sys/user/max_user_namespaces is 0."
        }
        _ => " Unprivileged user namespaces may be off on this machine.",
    };
    Err(format!(
        "bubblewrap ({}) could not make a sandbox here: {}.{} Every session that wb start starts runs in a view",
        bwrap.display(),
        first.trim_end_matches('.'),
        off
    ))
}

/// Runs the session in its view, in bubblewrap at `bwrap`, in the foreground, with the person's standard
/// input, output and error, and no variable `GIT_*` of this process. While it runs, an interrupt, a quit or a hangup at the
/// terminal does not end `wb`, and a termination is sent on to the session (`interrupt::hold`).
///
/// bubblewrap passes no signal on and dies of an interrupt, a quit, a hangup or a termination, and the session
/// with it (#257, #271). So it is started with all four ignored, the session is started with them as `wb` found
/// them (`env --default-signal`), and `wb` sends them on to the session itself, which bubblewrap names on
/// `--info-fd` (`session_of`): the termination always, the others only where the session has no controlling
/// terminal, as elsewhere it gets them from the terminal.
pub fn run(bwrap: &Path, plan: &Plan) -> Result<ExitStatus, String> {
    run_saying(bwrap, plan, "wb start", &mut std::io::sink())
}

/// The same, saying on `err`, as `name`, where the session was not found in bubblewrap (WB-BUILD-87).
pub fn run_saying(bwrap: &Path, plan: &Plan, name: &str, err: &mut dyn Write) -> Result<ExitStatus, String> {
    run_in(bwrap, plan, Layout::Listed, name, err)
}

/// The same, in a view laid out as `layout` (#202).
pub fn run_in(
    bwrap: &Path,
    plan: &Plan,
    layout: Layout,
    name: &str,
    err: &mut dyn Write,
) -> Result<ExitStatus, String> {
    run_out(bwrap, plan, layout, None, name, err)
}

/// The same, with `out` bound at `OUT_FOLDER` (#151).
pub fn run_out(
    bwrap: &Path,
    plan: &Plan,
    layout: Layout,
    out: Option<&Path>,
    name: &str,
    err: &mut dyn Write,
) -> Result<ExitStatus, String> {
    run_watched(bwrap, plan, layout, out, None, name, err)
}

/// The same, with the session watched by `watch` while `wb` waits for it (#267): past
/// `max_minutes` the session is sent the termination, and killed after the grace.
pub fn run_watched(
    bwrap: &Path,
    plan: &Plan,
    layout: Layout,
    out: Option<&Path>,
    watch: Option<&mut crate::watchdog::Watchdog>,
    name: &str,
    err: &mut dyn Write,
) -> Result<ExitStatus, String> {
    run_reaching(bwrap, plan, layout, out, None, watch, name, err)
}

/// The same, with the way out of `net` where the runner has `reach` (#195): the forwarder runs first in the sandbox,
/// and runs the session in its own place, so that the session is still bubblewrap's one child.
#[allow(clippy::too_many_arguments)]
pub fn run_reaching(
    bwrap: &Path,
    plan: &Plan,
    layout: Layout,
    out: Option<&Path>,
    net: Option<&crate::reach::Net>,
    watch: Option<&mut crate::watchdog::Watchdog>,
    name: &str,
    err: &mut dyn Write,
) -> Result<ExitStatus, String> {
    use std::os::fd::AsRawFd;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    let held = crate::interrupt::hold();
    let (reader, writer) =
        std::io::pipe().map_err(|error| format!("the session could not be started: no pipe: {}", error))?;
    let info = writer.as_raw_fd();
    // The signals the session gets back: those that were not ignored when `wb` started.
    let back: Vec<&str> = crate::interrupt::NAMED
        .into_iter()
        .filter(|(number, _)| !crate::interrupt::was_ignored(*number))
        .map(|(_, name)| name)
        .collect();
    let mut words = arguments_reaching(plan, layout, out, net);
    // Without `env` the signals cannot be given back to the session, and bubblewrap ignores none, as before #257.
    let ignore = back.is_empty() || Path::new(ENV).is_file();
    if ignore && !back.is_empty() {
        let at = words.len() - plan.words.len();
        words.splice(
            at..at,
            [
                OsString::from(ENV),
                OsString::from(format!("--default-signal={}", back.join(","))),
                OsString::from("--"),
            ],
        );
    }
    words.splice(0..0, [OsString::from("--info-fd"), OsString::from(info.to_string())]);
    let mut command = Command::new(bwrap);
    command.args(words).current_dir(plan.checkout);
    without_logins(&mut command);
    command
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    // Only `signal(2)` and `fcntl(2)` run between fork and exec.
    unsafe {
        command.pre_exec(move || crate::interrupt::before_bubblewrap(info, ignore));
    }
    if plan.new_session {
        held.terminal_sent_on();
    }
    let spawned = command.spawn();
    drop(writer);
    let mut child = spawned.map_err(|error| {
        format!(
            "the session could not be started: {} could not be run: {}",
            bwrap.display(),
            error
        )
    })?;
    let session = session_of(reader, child.id());
    match &session {
        Some(fd) => held.session_held(fd),
        // No session found: a termination and a hangup go to bubblewrap, which ignores them where it was started
        // so, and, with no controlling terminal, an interrupt or a quit kills bubblewrap, and the session with it
        // (#271). With one, the session gets those from the terminal.
        None => {
            held.session_lost(child.id());
            // A session that has ended already is not said to be lost, and bubblewrap's number, waited for now and
            // free for another, is let go at once.
            match ended_within(&mut child, ENDING) {
                Ok(None) => {
                    let more = if plan.new_session {
                        ", and a hangup does not reach it either; an interrupt or a quit (Ctrl-C, Ctrl-\\) ends bubblewrap and the session with it"
                    } else {
                        ""
                    };
                    let _ = writeln!(err, "{}: the session was not found in bubblewrap, so a termination of wb goes to bubblewrap, not to the session{}", name, more);
                }
                Ok(Some(_)) => held.ended(),
                Err(_) => {}
            }
        }
    }
    let status = match watch {
        Some(watch) => wait_watched(&mut child, watch, name, err),
        None => child.wait(),
    };
    held.ended();
    drop(session);
    let status = status.map_err(|error| format!("the session could not be waited for: {}", error))?;
    // bubblewrap gives a session ended by signal n as 128 + n.
    Ok(match status.code() {
        Some(code) if (129..=192).contains(&code) => ExitStatus::from_raw(code - 128),
        _ => status,
    })
}

/// Waits for bubblewrap as the watchdog (#267): past `max_minutes` it says the limit, sends the termination on to the
/// session as a termination of `wb` is (#221), and after the grace kills the session and bubblewrap.
fn wait_watched(
    child: &mut std::process::Child,
    watch: &mut crate::watchdog::Watchdog,
    name: &str,
    err: &mut dyn Write,
) -> std::io::Result<ExitStatus> {
    use crate::watchdog::Event;
    let mut kill_at: Option<std::time::Instant> = None;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        match watch.look() {
            Some(Event::Max) => {
                crate::refusal::limit(
                    err,
                    name,
                    format_args!(
                        "the session has run for {} minutes, the `max_minutes` of its role, and is ended as a termination of wb ends it: it is sent the termination, and killed if it has not ended {} seconds after. Its commits are taken back.",
                        watch.limits().max_minutes,
                        crate::watchdog::grace().as_secs()
                    ),
                );
                crate::interrupt::terminate_session();
                kill_at = Some(std::time::Instant::now() + crate::watchdog::grace());
            }
            None => {}
        }
        if kill_at.is_some_and(|at| std::time::Instant::now() >= at) {
            kill_at = None;
            crate::interrupt::kill_session();
            // bubblewrap itself, and with it what it runs (`--die-with-parent`).
            let _ = child.kill();
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// What a read of a view that a session runs in finds of its last change (#267).
pub struct LastChange {
    /// The time of the newest change, in seconds since 1970, or none where nothing was found.
    pub newest: Option<u64>,
    /// Whether a commit of the session is in the view: its `HEAD` is not the commit it was made with (#770).
    pub committed: bool,
    /// Whether every entry that counts was read (#770): where not, one that was not read may have changed later.
    pub all_read: bool,
}

/// The last change in a view that a session runs in (#267), as `wb status` reads it: its time is the newer of the time
/// of the commit its `HEAD` names, where that is not the commit it was made with, and the newest time of the entries
/// under `paths`, or of the whole view but its `.git` where `paths` is none (#770). The commit is read as `work_left`
/// reads a view: through the checkout's own repository with the view's objects as alternates, each git run within its
/// bound; the entries by their metadata alone (`watchdog::files_of`), within its deadline. An error where a time is after now, and where a whole view has more than the entries that are
/// read: its newest time is then not known.
pub fn last_change(root: &str, view: &View, paths: Option<&[String]>) -> Result<LastChange, String> {
    let _bound = bounded(test_seconds("WB_TEST_RUN_BOUND").unwrap_or(std::time::Duration::from_secs(3)));
    let _deadline = deadline(
        test_seconds("WB_TEST_VIEW_DEADLINE").unwrap_or(VIEW_DEADLINE),
        "read of the view",
    );
    let head = head_of(&view.folder.join(".git"))?;
    let mut newest: Option<u64> = None;
    let committed = head != view.base;
    if committed {
        let size: u64 = line(&on_view(root, view, &["cat-file", "-s", &head], None)?)
            .parse()
            .map_err(|_| format!("the size of the commit {} is not a number", short(&head)))?;
        if size > 64 * 1024 {
            return Err(format!(
                "the commit {} is of {} bytes, and is not read",
                short(&head),
                size
            ));
        }
        let bytes = on_view(root, view, &["cat-file", "commit", &head], None)?;
        let header = &bytes[..bytes.windows(2).position(|two| two == b"\n\n").unwrap_or(bytes.len())];
        let time = String::from_utf8_lossy(header)
            .lines()
            .find_map(|line| line.strip_prefix("committer "))
            .and_then(|rest| rest.rsplit(' ').nth(1).and_then(|seconds| seconds.parse::<u64>().ok()))
            .ok_or_else(|| format!("the commit {} names no time it was committed", short(&head)))?;
        newest = Some(time);
    }
    let files = crate::watchdog::newest_within(&view.folder, paths)?;
    if paths.is_none() && !files.all {
        return Err("not every entry of the view could be read".to_string());
    }
    if let Some(seconds) = files
        .newest
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_secs())
    {
        newest = Some(newest.map_or(seconds, |before| before.max(seconds)));
    }
    // A time after now is one a session wrote, not when it worked: the quiet is not read from it.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);
    if newest.is_some_and(|newest| newest > now) {
        return Err("a time in the view is after now".to_string());
    }
    Ok(LastChange {
        newest,
        committed,
        all_read: files.all,
    })
}

/// `env` of the system, which the sandbox has read-only under `/usr`.
const ENV: &str = "/usr/bin/env";

/// How long `wb` waits for bubblewrap to name its child, and then for that child's own child, the session.
const FIND_SESSION: std::time::Duration = std::time::Duration::from_secs(2);

/// How long a child is given to be waited for after the info of bubblewrap ended with no session in it: a process
/// that ends closes its files, the info fd among them, before it can be waited for (#273).
const ENDING: std::time::Duration = std::time::Duration::from_millis(500);

/// `child.try_wait()`, repeated for `grace` while the child still runs.
fn ended_within(child: &mut std::process::Child, grace: std::time::Duration) -> std::io::Result<Option<ExitStatus>> {
    let end = std::time::Instant::now() + grace;
    loop {
        match child.try_wait() {
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(5)),
            other => return other,
        }
    }
}

/// The session that bubblewrap at `bwrap` (its process number) started, held by a pidfd, or none (#257).
///
/// With `--unshare-pid` the `child-pid` of `--info-fd` is bubblewrap's own reaper, process 1 of the sandbox, and
/// the session is its one child. Each step is checked before the next: the reaper's parent is `bwrap`, it has one
/// child, that child's parent is the reaper, and it still is after the pidfd is open, so that the pidfd is of
/// the session and of no other process. The info is read for 2 seconds and 4 KiB at most.
fn session_of(reader: std::io::PipeReader, bwrap: u32) -> Option<std::os::fd::OwnedFd> {
    use std::io::Read;
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = reader;
        let mut info = Vec::new();
        let mut buffer = [0u8; 512];
        while info.len() < 4096 && !info.contains(&b'}') {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => info.extend_from_slice(&buffer[..count]),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        let _ = send.send(info);
    });
    let info = receive.recv_timeout(FIND_SESSION).ok()?;
    let reaper = child_pid(&info)?;
    if parent_of(reaper)? != bwrap as i32 {
        return None;
    }
    let end = std::time::Instant::now() + FIND_SESSION;
    let session = loop {
        let children = children_of(reaper)?;
        match children.as_slice() {
            [one] => break *one,
            [] if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(5)),
            _ => return None,
        }
    };
    if parent_of(session)? != reaper {
        return None;
    }
    let fd = crate::interrupt::pidfd(session)?;
    // The parent is checked again, and the pidfd's process found alive: a live process keeps its number, so the
    // process whose parent was checked is the pidfd's own.
    if parent_of(session)? != reaper || !crate::interrupt::alive(&fd) {
        return None;
    }
    Some(fd)
}

/// The number after `"child-pid":` in bubblewrap's info, when it is a process other than the first.
fn child_pid(info: &[u8]) -> Option<i32> {
    let text = std::str::from_utf8(info).ok()?;
    let rest = text[text.find("\"child-pid\"")? + "\"child-pid\"".len()..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 10 {
        return None;
    }
    digits.parse::<i32>().ok().filter(|pid| *pid > 1)
}

/// A file of `/proc`, 4 KiB at most.
fn proc_file(path: &str) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    fs::File::open(path).ok()?.take(4096).read_to_string(&mut text).ok()?;
    Some(text)
}

/// The parent of process `pid`, from `/proc/<pid>/stat`, unless it has ended (a zombie).
fn parent_of(pid: i32) -> Option<i32> {
    let stat = proc_file(&format!("/proc/{}/stat", pid))?;
    // The name of the program, in brackets, may hold anything: the fields after it are read.
    let mut fields = stat[stat.rfind(')')? + 1..].split_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    fields.next()?.parse().ok()
}

/// The children of process `pid` (of its first thread), from `/proc`.
fn children_of(pid: i32) -> Option<Vec<i32>> {
    let text = proc_file(&format!("/proc/{}/task/{}/children", pid, pid))?;
    text.split_whitespace().map(|word| word.parse().ok()).collect()
}
