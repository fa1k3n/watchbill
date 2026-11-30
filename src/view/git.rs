//! Git run on the repositories of a view, with deadlines and bounds on its time and its output.

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs git in `at` with `args`, with no variable `GIT_*` of this process and with `env`, and `input` on standard
/// input. The result is standard output; a git that cannot be run, or ends with anything but 0, is the error, with
/// the first line it said.
pub(super) fn git(at: &Path, args: &[&str], env: &[(&str, &Path)], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    run_git(Some(at), &[], args, env, input)
}

thread_local! {
    /// The time a git run may take, while a `Bounded` is held: a view is hostile, and git may wait on what it holds.
    static BOUND: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

thread_local! {
    /// The time by which a whole piece of work must be over, while a `Deadline` is held (#223, #265): the instant,
    /// the time it was given, and what the work is called.
    static DEADLINE: std::cell::Cell<Option<(std::time::Instant, std::time::Duration, &'static str)>> = const { std::cell::Cell::new(None) };
}

/// Holds the deadline of a whole piece of work (a take-back, the read of one view) for this thread, until it is
/// dropped.
pub(super) struct Deadline(Option<(std::time::Instant, std::time::Duration, &'static str)>);

impl Drop for Deadline {
    fn drop(&mut self) {
        DEADLINE.with(|deadline| deadline.set(self.0));
    }
}

/// A deadline of `total` from now. Where one is held already that ends sooner, it stays; the earlier one is held
/// again when the guard is dropped (#265).
pub(super) fn deadline(total: std::time::Duration, what: &'static str) -> Deadline {
    let before = DEADLINE.with(|deadline| deadline.get());
    let new = (std::time::Instant::now() + total, total, what);
    DEADLINE.with(|deadline| deadline.set(Some(before.filter(|held| held.0 <= new.0).unwrap_or(new))));
    Deadline(before)
}

/// Holds the time bound of `git` for this thread, until it is dropped (#222).
pub(super) struct Bounded(());

impl Drop for Bounded {
    fn drop(&mut self) {
        BOUND.with(|bound| bound.set(None));
    }
}

pub(super) fn bounded(limit: std::time::Duration) -> Bounded {
    BOUND.with(|bound| bound.set(Some(limit)));
    Bounded(())
}

/// Waits for `child` at most `limit`: past it the child is killed, by its own process ID, and waited for, and the
/// result is a `TimedOut` error. The output is read through a cap.
fn wait_bounded(mut child: std::process::Child, limit: std::time::Duration) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    fn reading(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(64 * 1024 * 1024).read_to_end(&mut bytes);
            }
            bytes
        })
    }
    let (out, err) = (reading(child.stdout.take()), reading(child.stderr.take()));
    let began = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            // As on a time-out: the child is not left to run.
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
        if began.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    Ok(std::process::Output {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

/// The git command of a run: the first word that is not an option (`-c` takes a word of its own).
fn command_of<'a>(args: &[&'a str]) -> &'a str {
    let mut words = args.iter().copied();
    while let Some(word) = words.next() {
        if word == "-c" || word == "-C" {
            words.next();
        } else if !word.starts_with('-') {
            return word;
        }
    }
    ""
}

/// `git` as `git` runs it, with `before` words after `git`, in `at` where there is a folder.
pub(super) fn run_git(
    at: Option<&Path>,
    before: &[OsString],
    args: &[&str],
    env: &[(&str, &Path)],
    input: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    let ran = run_git_status(at, before, args, env, input)?;
    if ran.code == 0 {
        Ok(ran.stdout)
    } else {
        Err(ran.said)
    }
}

/// A git run that ended: its exit status, its standard output, and the words for an end that is not 0.
pub(super) struct Ran {
    pub(super) code: i32,
    pub(super) stdout: Vec<u8>,
    pub(super) said: String,
}

/// As `run_git`, with the exit status kept, so that a decision is made on the status and never on the words. The error
/// is a git that could not be run, or was ended after its bound.
pub(super) fn run_git_status(
    at: Option<&Path>,
    before: &[OsString],
    args: &[&str],
    env: &[(&str, &Path)],
    input: Option<&[u8]>,
) -> Result<Ran, String> {
    let mut limit = BOUND.with(|bound| bound.get());
    // What is said where the deadline, and not the bound of the run, ended it.
    let mut by_deadline = None;
    // One deadline for a whole piece of work, besides the bound of each run.
    if let Some((end, total, what)) = DEADLINE.with(|deadline| deadline.get()) {
        let left = end.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(format!(
                "the {} took more than {} seconds in all, and was ended",
                what,
                total.as_secs()
            ));
        }
        if limit.is_none_or(|limit| left < limit) {
            by_deadline = Some(format!(
                "the {} took more than {} seconds in all, and was ended",
                what,
                total.as_secs()
            ));
        }
        limit = Some(limit.map_or(left, |limit| limit.min(left)));
    }
    let mut command = Command::new("git");
    if let Some(at) = at {
        command.arg("-C").arg(at);
    }
    command.args(before).args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    // A git run in the temporary store of `wb` is fully `wb`'s own: no setting of the system or of the person is read.
    if at.is_some_and(|at| {
        at.parent() == Some(std::env::temp_dir().as_path())
            && at
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("wb-view-"))
    }) {
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
    }
    for (name, value) in env {
        command.env(name, value);
    }
    command
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("git could not be run: {}", error))?;
    let stdin = child.stdin.take();
    let output = std::thread::scope(|scope| {
        if let (Some(input), Some(mut stdin)) = (input, stdin) {
            scope.spawn(move || {
                let _ = stdin.write_all(input);
            });
        }
        match limit {
            None => child.wait_with_output(),
            Some(limit) => wait_bounded(child, limit),
        }
    })
    .map_err(|error| {
        if error.kind() == std::io::ErrorKind::TimedOut {
            by_deadline.unwrap_or_else(|| {
                format!(
                    "`git {}` took more than {} seconds and was ended",
                    command_of(args),
                    limit.map_or(0, |limit| limit.as_secs())
                )
            })
        } else {
            format!("git could not be waited for: {}", error)
        }
    })?;
    if output.status.success() {
        return Ok(Ran {
            code: 0,
            stdout: output.stdout,
            said: String::new(),
        });
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let first = said
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();
    let code = output.status.code().unwrap_or(-1);
    let said = format!(
        "`git {}` ended with {}{}",
        command_of(args),
        code,
        if first.is_empty() {
            String::new()
        } else {
            format!(": {}", first)
        }
    );
    Ok(Ran {
        code,
        stdout: output.stdout,
        said,
    })
}

pub(super) fn line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(non_snake_case)]
    fn test_WB_VIEW_72_a_deadline_inside_another_keeps_the_earlier_and_restores_it_when_dropped() {
        let outer = deadline(std::time::Duration::from_secs(300), "take-back");
        let held = || {
            DEADLINE
                .with(|deadline| deadline.get())
                .map(|(_, total, what)| (total.as_secs(), what))
        };
        {
            let _inner = deadline(std::time::Duration::from_secs(20), "read of the view");
            assert_eq!(held(), Some((20, "read of the view")));
            let _longer = deadline(std::time::Duration::from_secs(100), "later");
            assert_eq!(
                held(),
                Some((20, "read of the view")),
                "a later deadline took the place of an earlier one"
            );
        }
        assert_eq!(
            held(),
            Some((300, "take-back")),
            "the deadline of the take-back was not held again"
        );
        drop(outer);
        assert_eq!(held(), None);
    }
}
