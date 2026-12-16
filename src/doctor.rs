//! `wb doctor` (#178): what this machine needs to run Watchbill for this repository, one line to a check, before a
//! session fails on it. It reads only and asks nothing of the network.
//!
//! A line is `ok: <check>: <what holds>`, `warning: <check>: <what to know>` or `fault: <check>: <what is wrong and
//! what to do>`. Only a fault ends the command with 1. The checks reuse what `wb start` does: the sandbox's own check
//! (`view::works`), the organisation's file, the runner's binds and the login of the code host (`push::login_of`),
//! the hooks of the runner (`hooks::said`, #160) and the command `needs` of `watchbill.yml`. What is new is the
//! tools the patterns call, the runner's `reach` (#195), whether each runner has `unattended` (#788), and the ports that
//! listen on this machine.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};

use crate::confidentiality::{self, Organisation, Runner};
use crate::{bounded, hooks, issue, push, starter, view, yamlfile};

/// What `wb doctor` looks at on this machine. `run` gives what is fixed in `wb` and the environment; a test gives
/// its own.
pub struct Host<'a> {
    /// The organisation's file.
    pub organisation: &'a Path,
    /// bubblewrap, which a session in a view runs in.
    pub sandbox: &'a Path,
    /// The home folder that `~/` of a runner's `binds` names, or none.
    pub home: Option<&'a Path>,
    /// `PATH`, as a session inherits it.
    pub path: Option<&'a OsStr>,
    /// The folder of the listings of the sockets, `/proc/net`, with `tcp` and `tcp6` in it.
    pub net: &'a Path,
}

/// The folder of the listings of the sockets.
pub const NET: &str = "/proc/net";

/// The patterns of `watchbill.yml` that are commands: the keys whose lines are looked at for the tools they call.
pub const PATTERNS: [&str; 16] = [
    "issue_comment",
    "issue_comments",
    "issues_comments",
    "change_comment",
    "change_comments",
    "change_of_branch",
    "changes_of_branches",
    "change_checks",
    "issue_comment_bodies",
    "change_comment_bodies",
    "change_text",
    "draft_change",
    "issue_text",
    "issue_address",
    "change_address",
    "needs",
];

/// How many ports are named at most; the rest are counted.
pub const NAMED: usize = 20;

/// The most a listing of the sockets is read.
pub const CAP: u64 = bounded::TEXT_CAP;

/// The state of a socket that listens, in `/proc/net/tcp`.
const LISTEN: &str = "0A";

/// What a check found.
enum Kind {
    Ok,
    Warning,
    Fault,
}

/// The lines of the report, in order, and whether one is a fault.
struct Report {
    lines: Vec<String>,
    faults: usize,
    warnings: usize,
    /// Whether the lines that say a check holds are printed (`-v`, #398). Never with `-q`.
    verbose: bool,
    /// Whether the first word of a line is coloured (#354): ok green, warning yellow, fault red, as git colours.
    color: bool,
}

impl Report {
    fn say(&mut self, kind: Kind, check: &str, text: &str) {
        // The lines that only say all holds are printed with `-v` (#398), and `-q` leaves them out again (#285).
        if matches!(kind, Kind::Ok) && (!self.verbose || crate::refusal::quiet()) {
            return;
        }
        let (word, code) = match kind {
            Kind::Ok => ("ok", "32"),
            Kind::Warning => {
                self.warnings += 1;
                ("warning", "33")
            }
            Kind::Fault => {
                self.faults += 1;
                ("fault", "31")
            }
        };
        // What comes from a file or a pattern is said escaped, once, so that a line stays one line. Only the word is coloured.
        let rest = issue::shown(&format!(": {}: {}", check, text));
        if self.color {
            self.lines.push(format!("\x1b[{}m{}\x1b[m{}", code, word, rest));
        } else {
            self.lines.push(format!("{}{}", word, rest));
        }
    }

    /// A line whose text is already escaped by what made it: it is not escaped again.
    fn say_shown(&mut self, kind: Kind, check: &str, text: &str) {
        let before = self.lines.len();
        self.say(kind, check, "");
        if self.lines.len() > before {
            let line = self.lines.pop().unwrap_or_default();
            self.lines.push(format!("{}{}", line, text));
        }
    }

    fn ok(&mut self, check: &str, text: &str) {
        self.say(Kind::Ok, check, text);
    }

    fn warning(&mut self, check: &str, text: &str) {
        self.say(Kind::Warning, check, text);
    }

    fn fault(&mut self, check: &str, text: &str) {
        self.say(Kind::Fault, check, text);
    }
}

/// A message of several lines, as one.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An executable file called `name` in a folder of `path`, which holds only absolute folders.
fn on_path(name: &str, path: Option<&OsStr>) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path.unwrap_or_default())
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name))
        .find(|candidate| {
            std::fs::metadata(candidate).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}

/// `wb doctor`, in the repository at `root`, on the machine `host` says, with the ok lines where `verbose` (#398), coloured where `color` says, for standard output and for standard error each on its own (#354). Gives the status.
pub fn doctor(
    root: &str,
    host: &Host,
    verbose: bool,
    color: (bool, bool),
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (_guard, differs) = match starter::read_only(root) {
        Ok(read) => read,
        Err(not) => {
            if not.status == 1 {
                return crate::refusal::limit(err, "wb doctor", not.why);
            }
            let _ = writeln!(err, "wb doctor: {}.", not.why.trim_end_matches('.'));
            return not.status;
        }
    };
    if differs {
        let _ = writeln!(err, "{}", starter::drift_line("wb doctor"));
    }
    let mut report = Report {
        lines: Vec::new(),
        faults: 0,
        warnings: 0,
        verbose,
        color: color.0,
    };
    sandbox(&mut report, host);
    git(&mut report, host);
    signing(&mut report, root, host);
    tools(&mut report, root, host);
    frozen_tests(&mut report, root);
    let organisation = organisation(&mut report, host);
    let runner = runner(&mut report, &organisation);
    let binds = binds(&mut report, host, runner);
    hooks_of(&mut report, root, host, runner, &binds);
    reach(&mut report, host, runner);
    unattended(&mut report, host, &organisation, runner, &binds);
    needs(&mut report, root);
    ports(&mut report, host, runner);
    for line in &report.lines {
        let _ = writeln!(out, "{}", line);
    }
    if report.faults > 0 {
        // The warnings are counted too (#398), where there are any.
        let warned = match report.warnings {
            0 => String::new(),
            1 => ", 1 warning".to_string(),
            many => format!(", {} warnings", many),
        };
        let closing = format!(
            "wb doctor: {} {} wrong{}.",
            report.faults,
            if report.faults == 1 { "check is" } else { "checks are" },
            warned
        );
        let _ = if color.1 {
            writeln!(err, "\x1b[31m{}\x1b[m", closing)
        } else {
            writeln!(err, "{}", closing)
        };
        crate::refusal::answer();
        return 1;
    }
    0
}

/// Bubblewrap is there, and can make a sandbox: the check that `wb start` makes (`view::works`).
fn sandbox(report: &mut Report, host: &Host) {
    if !host.sandbox.is_file() {
        let why = view::works(host.sandbox).err().unwrap_or_default();
        report.fault("bubblewrap", &flat(&why));
        report.warning("user namespaces", "not looked at: there is no bubblewrap");
        return;
    }
    report.ok("bubblewrap", &format!("{} is there", host.sandbox.display()));
    match view::works(host.sandbox) {
        Ok(()) => report.ok(
            "user namespaces",
            "bubblewrap makes a sandbox here, with a network of its own",
        ),
        Err(why) => report.fault("user namespaces", &flat(&why)),
    }
}

/// `git` is on `PATH`.
fn git(report: &mut Report, host: &Host) {
    match on_path("git", host.path) {
        Some(found) => report.ok("git", &format!("{}", found.display())),
        None => report.fault(
            "git",
            "there is no git on PATH, and wb reads and writes the repository through it. Install the package git",
        ),
    }
}

/// The key `wb` signs with (#340): the setting it was found in, the scope of git's config that holds it, and the key. Where
/// there is none that `wb` can sign with, a warning with why: only a command that signs needs one.
fn signing(report: &mut Report, root: &str, host: &Host) {
    // No git on PATH: the check of git has said so.
    if on_path("git", host.path).is_none() {
        return;
    }
    match crate::signers::signing_found(root) {
        Ok((setting, scope, kind, key)) => {
            let found = match scope {
                Some(scope) => format!("{} in the {} config", setting, scope),
                None => setting.to_string(),
            };
            report.ok(
                "signing",
                &format!("wb signs with {} {}, found in {}", kind, key, found),
            );
        }
        Err(why) => report.warning("signing", &flat(&why)),
    }
}

/// The program of each command of `line`, as the shell takes the first word of each: after `|`, `&`, `;`, a line break
/// or a parenthesis, outside quotes. A word that holds a variable, a quote, a substitution or a glob is passed over,
/// as is anything that is not a plain name or a path.
pub fn programs_of(line: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    // Words, each with whether it started a command, and whether it is plain.
    let mut words: Vec<(String, bool, bool, char)> = Vec::new();
    let (mut word, mut plain, mut open) = (String::new(), true, false);
    let mut start = true;
    // The separator that ended the command before the word, for a pattern of `case`.
    let mut sep = ' ';
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    let flush = |word: &mut String,
                 plain: &mut bool,
                 open: &mut bool,
                 start: &mut bool,
                 sep: &mut char,
                 words: &mut Vec<(String, bool, bool, char)>| {
        if *open {
            words.push((std::mem::take(word), *start, *plain, *sep));
            *start = false;
            *sep = ' ';
        }
        *plain = true;
        *open = false;
    };
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if q == '"' && c == '\\' {
                    chars.next();
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    plain = false;
                    open = true;
                }
                ' ' | '\t' => flush(&mut word, &mut plain, &mut open, &mut start, &mut sep, &mut words),
                '|' | '&' | ';' | '\n' | '(' | ')' => {
                    flush(&mut word, &mut plain, &mut open, &mut start, &mut sep, &mut words);
                    start = true;
                    sep = c;
                }
                '<' | '>' => {
                    flush(&mut word, &mut plain, &mut open, &mut start, &mut sep, &mut words);
                    // The word after a redirection is a file.
                    chars.next_if(|next| *next == c || *next == '&');
                    while chars.next_if(|next| *next == ' ').is_some() {}
                    while chars
                        .next_if(|next| !matches!(next, ' ' | '\t' | '|' | '&' | ';' | '\n' | '(' | ')'))
                        .is_some()
                    {}
                }
                '$' | '`' | '\\' | '*' | '?' | '[' | '{' | '}' | '~' | '!' | '#' => {
                    plain = false;
                    open = true;
                    word.push(c);
                }
                _ => {
                    open = true;
                    word.push(c);
                }
            },
        }
    }
    flush(&mut word, &mut plain, &mut open, &mut start, &mut sep, &mut words);
    // The words that start a command; an assignment and a keyword leave the next word at the start.
    let mut at_start = false;
    let mut cases = 0usize;
    for (at, (word, starts, plain, _)) in words.iter().enumerate() {
        let (word, starts, plain) = (word.clone(), *starts, *plain);
        if plain && starts && word == "case" {
            cases += 1;
        } else if plain && starts && word == "esac" {
            cases = cases.saturating_sub(1);
        }
        // In a `case`, a word alone before `|` or `)` is a pattern: `a|b)`.
        if cases > 0 && starts && is_pattern(&words, at) {
            at_start = false;
            continue;
        }
        if starts {
            at_start = true;
        }
        if !at_start {
            continue;
        }
        if plain && word.contains('=') && word.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') {
            continue;
        }
        if plain && matches!(word.as_str(), "for" | "select" | "case") {
            // The words up to the next command are a variable and a list, not programs.
            at_start = false;
            continue;
        }
        if plain && hooks::RUNS_ANOTHER.contains(&word.as_str()) {
            continue;
        }
        // An option of `command`, `exec` or `time` is not the program.
        if plain && word.len() > 1 && word.starts_with('-') {
            continue;
        }
        at_start = false;
        if !plain || hooks::BUILTINS.contains(&word.as_str()) || word.is_empty() {
            continue;
        }
        let name = word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-' | '/'));
        if name && !found.contains(&word) {
            found.push(word);
        }
    }
    found
}

/// Whether the word at `at` stands alone and is followed, through words alone after `|`, by `)`: a pattern of `case`.
fn is_pattern(words: &[(String, bool, bool, char)], at: usize) -> bool {
    let mut at = at;
    loop {
        match words.get(at + 1) {
            Some((_, _, _, ')')) => return true,
            Some((_, true, _, '|')) => at += 1,
            _ => return false,
        }
    }
}

/// `tests` of `watchbill.yml` (WB-VIEW-182): where it is not given, only the tester's paths are frozen (WB-VIEW-185).
fn frozen_tests(report: &mut Report, root: &str) {
    // A file that cannot be read is said by `tools`.
    let Ok(settings) = starter::settings(root) else { return };
    if settings.has(&[yamlfile::Part::from("tests")]) {
        report.ok(
            "tests",
            "watchbill.yml names the paths of the project's tests, which the build and the fix may not change",
        );
    } else {
        report.warning(
            "tests",
            "watchbill.yml has no `tests`, so only the tester's paths are frozen for the build and the fix, and the project's other tests are not",
        );
    }
}

/// The tools the patterns of `watchbill.yml` call, each on `PATH`, one line each, naming the keys that call it.
fn tools(report: &mut Report, root: &str, host: &Host) {
    let settings = match starter::settings(root) {
        Ok(settings) => settings,
        Err(why) => {
            report.fault(
                "tools",
                &format!("watchbill.yml was not read: {}", why.lines().next().unwrap_or_default()),
            );
            return;
        }
    };
    let mut calls: Vec<(String, Vec<&str>)> = Vec::new();
    for key in PATTERNS {
        let place = [yamlfile::Part::from(key)];
        if !settings.has(&place) {
            continue;
        }
        let Ok(line) = settings.text(&place) else { continue };
        for program in programs_of(&line) {
            match calls.iter_mut().find(|(name, _)| *name == program) {
                Some((_, keys)) => keys.push(key),
                None => calls.push((program, vec![key])),
            }
        }
    }
    if calls.is_empty() {
        report.ok("tools", "no pattern of watchbill.yml calls a tool");
        return;
    }
    for (program, keys) in calls {
        let named = keys.join(", ");
        let found = if program.contains('/') {
            let path = if program.starts_with('/') {
                PathBuf::from(&program)
            } else {
                Path::new(root).join(&program)
            };
            path.is_file().then_some(path)
        } else {
            on_path(&program, host.path)
        };
        match found {
            Some(path) => report.ok(
                "tools",
                &format!("{} at {}, called by {}", program, path.display(), named),
            ),
            None => {
                let where_ = if program.contains('/') {
                    "is not there"
                } else {
                    "is on no folder of PATH"
                };
                report.fault(
                    "tools",
                    &format!(
                        "{}, called by {}, {}. Install it, or change the pattern",
                        program, named, where_
                    ),
                );
            }
        }
    }
}

/// What the check of the organisation's file found: its text, or why it is not held.
fn organisation(report: &mut Report, host: &Host) -> Result<Organisation, String> {
    match confidentiality::read(host.organisation) {
        Ok(organisation) => {
            report.ok(
                "organisation",
                &format!("{} is there and reads", host.organisation.display()),
            );
            Ok(organisation)
        }
        Err(why) => {
            let one = why.split_whitespace().collect::<Vec<_>>().join(" ");
            report.fault(
                "organisation",
                &format!("{}. The organisation's own means lay it out", one.trim_end_matches('.')),
            );
            Err(one)
        }
    }
}

/// The default runner of the organisation's file, said; none where there is none.
fn runner<'a>(report: &mut Report, organisation: &'a Result<Organisation, String>) -> Option<&'a Runner> {
    let Ok(organisation) = organisation else {
        report.warning("default runner", "not looked at: the organisation's file does not hold");
        return None;
    };
    let Some(name) = &organisation.default else {
        report.warning(
            "default runner",
            "the organisation's file has no default, so wb start needs --runner <name>; the program, the binds and the hooks of a runner are not looked at",
        );
        return None;
    };
    organisation.runners.iter().find(|runner| &runner.name == name)
}

/// Whether each runner of the organisation's file has `unattended` (#788): without it `wb start --unattended` is
/// refused on the runner. A runner with none is not a fault, for a person may start its sessions at a terminal. Where
/// the default runner's `unattended` names another program than its `start`, that program is looked at as that of
/// `start` is: by its path or on `PATH`, and inside what the sandbox holds. The program is read past `env` and its
/// variables (`confidentiality::program_in`, #666), as everywhere here. An `env` named by its path is looked at too,
/// but where `start` names the same.
fn unattended(
    report: &mut Report,
    host: &Host,
    organisation: &Result<Organisation, String>,
    default: Option<&Runner>,
    binds: &[(PathBuf, bool)],
) {
    let Ok(organisation) = organisation else {
        return;
    };
    for runner in &organisation.runners {
        match &runner.unattended {
            Some(words) => {
                let program = confidentiality::program_in(words, words);
                let started = runner.start.as_ref().map(|start| confidentiality::program_in(start, start));
                let is_default = default.is_some_and(|default| default.name == runner.name);
                let env = confidentiality::env_by_path(words, words)
                    .filter(|env| runner.start.as_ref().and_then(|start| start.first()).map(String::as_str) != Some(*env));
                let others: Vec<&str> = env
                    .into_iter()
                    .chain((started != Some(program)).then_some(program))
                    .collect();
                if is_default && !others.is_empty() {
                    let mut found = String::new();
                    let mut wrong = Vec::new();
                    for other in others {
                        match program_of(other, binds, host) {
                            Ok(at) if other == program => found = at,
                            Ok(_) => {}
                            Err(why) => wrong.push(why),
                        }
                    }
                    if wrong.is_empty() {
                        report.ok(
                            "unattended",
                            &format!(
                                "the runner {} starts a session with no person present with {}{}",
                                runner.name, program, found
                            ),
                        )
                    } else {
                        report.say_shown(
                            Kind::Fault,
                            "unattended",
                            &format!(
                                "{}: {}. Install it, or change `unattended` in the organisation's file",
                                issue::shown(&runner.name),
                                wrong.join("; ")
                            ),
                        )
                    }
                } else {
                    report.ok(
                        "unattended",
                        &format!(
                            "the runner {} starts a session with no person present with {}",
                            runner.name, program
                        ),
                    )
                }
            }
            None => report.warning(
                "unattended",
                &format!(
                    "the runner {} has no `unattended`, so wb start --unattended is refused on it. Add `unattended` to it in the organisation's file for a session with no person present",
                    runner.name
                ),
            ),
        }
    }
}

/// A runner's program, looked at as `wb start` looks at it: inside what the sandbox holds, and there by its path or on
/// `PATH`. What is found is given back as words to follow the program's name (` (<path>)` for one on `PATH`); what is
/// wrong as the reason, already escaped.
fn program_of(program: &str, binds: &[(PathBuf, bool)], host: &Host) -> Result<String, String> {
    if let Some(why) = crate::outside_the_sandbox(program, binds) {
        Err(why)
    } else if program.starts_with('/') {
        if Path::new(program).is_file() {
            Ok(String::new())
        } else {
            Err(format!("the program {} is not there", issue::shown(program)))
        }
    } else {
        match on_path(program, host.path) {
            Some(found) => Ok(format!(" ({})", found.display())),
            None => Err(format!("the program {} is on no folder of PATH", issue::shown(program))),
        }
    }
}

/// The runner's `binds`, each from the root, as `wb start` resolves them; a bind in the home folder with no home is
/// said, and none is made of it.
fn resolve(runner: &Runner, host: &Host, report: &mut Report) -> Vec<(PathBuf, bool)> {
    let mut resolved = Vec::new();
    for bind in &runner.binds {
        match (bind.path.strip_prefix("~/"), host.home) {
            (None, _) => resolved.push((PathBuf::from(&bind.path), bind.writable)),
            (Some(rest), Some(home)) => resolved.push((home.join(rest), bind.writable)),
            (Some(_), None) => report.fault(
                "binds",
                &format!("the bind {} is in the home folder, and HOME names no absolute folder. Set HOME, or take it out of `binds`", bind.path),
            ),
        }
    }
    resolved
}

/// The runner's `binds` and its program; the binds are given back for the hooks.
fn binds(report: &mut Report, host: &Host, runner: Option<&Runner>) -> Vec<(PathBuf, bool)> {
    let Some(runner) = runner else {
        report.warning("binds", "not looked at: there is no default runner");
        return Vec::new();
    };
    let resolved = resolve(runner, host, report);
    match &runner.start {
        None => report.warning(
            "default runner",
            &format!(
                "the runner {} has no `start`, so wb start starts nothing on it; its program is not looked at",
                runner.name
            ),
        ),
        Some(start) => {
            let program = confidentiality::program_in(start, start);
            // An `env` named by its path is the first program that is run (#666). Where it is wrong the runner starts
            // nothing, so no ok line is said of the program after it.
            let env = confidentiality::env_by_path(start, start).and_then(|env| program_of(env, &resolved, host).err());
            if let Some(why) = &env {
                report.say_shown(
                    Kind::Fault,
                    "default runner",
                    &format!(
                        "{}: {}. Install it, or change `start` in the organisation's file",
                        issue::shown(&runner.name),
                        why
                    ),
                );
            }
            if env.is_some() && program_of(program, &resolved, host).is_ok() {
                // Said above.
            } else if let Some(why) = crate::outside_the_sandbox(program, &resolved) {
                report.say_shown(
                    Kind::Fault,
                    "default runner",
                    &format!("{}: {}", issue::shown(&runner.name), why),
                );
            } else if program.starts_with('/') {
                if Path::new(program).is_file() {
                    report.ok("default runner", &format!("{} starts {}", runner.name, program));
                } else {
                    report.fault(
                        "default runner",
                        &format!("the program {} of the runner {} is not there", program, runner.name),
                    );
                }
            } else {
                match on_path(program, host.path) {
                    Some(found) => report.ok("default runner", &format!("{} starts {} ({})", runner.name, program, found.display())),
                    None => report.fault(
                        "default runner",
                        &format!("the program {} of the runner {} is on no folder of PATH. Install it, or change `start` in the organisation's file", program, runner.name),
                    ),
                }
            }
        }
    }
    if resolved.is_empty() && runner.binds.is_empty() {
        report.ok("binds", &format!("the runner {} has none", runner.name));
    }
    for (path, _) in &resolved {
        if let Some(login) = push::login_of(path, host.home, &|name| std::env::var_os(name)) {
            report.fault(
                "binds",
                &format!(
                    "the bind {} holds or lies in {}, a login of the code host, and no session holds one: wb pushes outside the sandbox. Take it out of `binds` in the organisation's file",
                    path.display(),
                    login.display()
                ),
            );
        } else if std::fs::metadata(path).is_err() {
            report.fault(
                "binds",
                &format!(
                    "the bind {} is not there. Make it, or take it out of `binds` in the organisation's file",
                    path.display()
                ),
            );
        } else {
            report.ok("binds", &format!("{} is there", path.display()));
        }
    }
    resolved
}

/// The hooks of the runner's settings whose program the sandbox does not hold (#160), with the checkout standing in
/// for the view.
fn hooks_of(report: &mut Report, root: &str, host: &Host, runner: Option<&Runner>, binds: &[(PathBuf, bool)]) {
    let Some(runner) = runner else {
        report.warning("hooks", "not looked at: there is no default runner");
        return;
    };
    let Some(program) = runner
        .start
        .as_ref()
        .map(|start| confidentiality::program_in(start, start))
    else {
        report.warning(
            "hooks",
            "not looked at: the runner has no `start`, and its program is not known",
        );
        return;
    };
    let fixed = Path::new(confidentiality::ORGANISATION_FILE)
        .parent()
        .filter(|folder| folder.is_dir());
    let given = host.organisation.parent().filter(|folder| folder.is_dir());
    let covered: Vec<PathBuf> = [fixed, given].into_iter().flatten().map(Path::to_path_buf).collect();
    let sandbox = hooks::Sandbox {
        checkout: Path::new(root),
        view: Path::new(root),
        home: host.home,
        binds,
        covered: &covered,
        path: host.path,
    };
    let lines = hooks::said(program, root, &sandbox);
    if lines.is_empty() {
        report.ok(
            "hooks",
            "no hook of the runner's settings names a program the sandbox does not hold",
        );
    }
    for line in lines {
        if line.contains(hooks::FAILS) || line.contains("more hooks that") {
            report.say_shown(Kind::Fault, "hooks", &line);
        } else {
            report.say_shown(Kind::Warning, "hooks", &line);
        }
    }
}

/// The runner's `reach` (#195): what a session in a view reaches, through `wb`'s proxy. A name is not resolved: `wb
/// doctor` asks nothing of the network. A plain endpoint (#336) is a warning that what passes to it is not encrypted.
fn reach(report: &mut Report, host: &Host, runner: Option<&Runner>) {
    let Some(runner) = runner else {
        report.warning("reach", "not looked at: there is no default runner");
        return;
    };
    // No `reach` key is a fault (#398): `wb start` refuses the runner in the same words. `reach: []` is on purpose.
    if let Some(why) = runner.no_reach(host.organisation) {
        report.fault("reach", &flat(&why));
        return;
    }
    // `reach: []` reaches no network on purpose (WB-CMD-93), so it lacks no host (the first look at #714).
    if !runner.reach.is_empty() {
        login_host(report, runner);
    }
    if runner.reach.is_empty() {
        report.ok(
            "reach",
            &format!(
                "the runner {} has `reach: []`: a session in a view on it reaches no network",
                runner.name
            ),
        );
        return;
    }
    for endpoint in &runner.reach {
        if endpoint.is_plain() {
            // A plain endpoint is on this machine alone (#336).
            report.warning(
                "reach",
                &format!(
                    "{} is on this machine, and plain HTTP: what passes to it is not encrypted. A session in a view reaches the service there, through wb's proxy, and wb cannot tell whether it has a login",
                    endpoint
                ),
            );
        } else if endpoint.on_this_machine() {
            report.warning(
                "reach",
                &format!("{} is on this machine: a session in a view reaches the service there, through wb's proxy, and wb cannot tell whether it has a login", endpoint),
            );
        } else {
            report.ok(
                "reach",
                &format!("a session in a view reaches {}, through wb's proxy", endpoint),
            );
        }
    }
}

/// The host where Claude Code renews its login (#708).
const CLAUDE_LOGIN: &str = "platform.claude.com";

/// A runner whose program is `claude`, by the file name of the program of its `start` (`confidentiality::program_in`),
/// and whose `reach` lacks the host where Claude Code renews its login: a warning that names the runner (#708). A
/// session on it stops when its login runs out.
fn login_host(report: &mut Report, runner: &Runner) {
    let claude = runner
        .start
        .as_ref()
        .map(|start| confidentiality::program_in(start, start))
        .is_some_and(|program| Path::new(program).file_name().is_some_and(|name| name == "claude"));
    let reached = runner.reach.iter().any(|endpoint| {
        !endpoint.is_plain() && endpoint.port() == 443 && endpoint.host().eq_ignore_ascii_case(CLAUDE_LOGIN)
    });
    if claude && !reached {
        report.warning(
            "reach",
            &format!(
                "the runner {} starts claude, and its `reach` lacks {}:443, where Claude Code renews its login: a session in a view stops when its login runs out. Add {}:443 to its `reach` in the organisation's file",
                runner.name, CLAUDE_LOGIN, CLAUDE_LOGIN
            ),
        );
    }
}

/// The command `needs` of `watchbill.yml`, run once, for the file of `watchbill.yml` itself.
fn needs(report: &mut Report, root: &str) {
    let settings = match starter::settings(root) {
        Ok(settings) => settings,
        Err(why) => {
            report.fault(
                "needs",
                &format!("watchbill.yml was not read: {}", why.lines().next().unwrap_or_default()),
            );
            return;
        }
    };
    let place = [yamlfile::Part::from("needs")];
    if !settings.has(&place) {
        report.ok("needs", "watchbill.yml has no `needs`, so there is no command to run");
        return;
    }
    let pattern = match settings.text(&place) {
        Ok(pattern) => pattern,
        Err(why) => {
            report.fault("needs", &why.to_string());
            return;
        }
    };
    let file = format!("{}/{}", crate::init::CONFIG_FOLDER, crate::init::CONFIG_FILE);
    let line = pattern.replace("{file}", &issue::quoted(&file));
    // What it prints is thrown away, so it is read through the cap.
    match starter::run_capped(root, "needs", &line, bounded::TEXT_CAP) {
        Ok(_) => report.ok("needs", &format!("`needs` of watchbill.yml was run once, for {}, and ended with 0", file)),
        Err(why) => report.warning("needs", &format!("{}, run for {}. A `needs` is for the team's own language, so it may refuse this file. Mend the command, or take `needs` out of watchbill.yml", why, file)),
    }
}

/// One address and port of a socket that listens.
type Socket = (u16, String, &'static str);

/// The sockets that listen in a listing of `/proc/net/tcp` (`six` false) or `tcp6`: the port, the address as it is
/// written, and where it listens.
fn listening(text: &str, six: bool) -> Vec<Socket> {
    let mut found = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.get(3) != Some(&LISTEN) {
            continue;
        }
        let Some((address, port)) = fields.get(1).and_then(|local| local.split_once(':')) else {
            continue;
        };
        let Ok(port) = u16::from_str_radix(port, 16) else {
            continue;
        };
        let group = |at: usize| {
            u32::from_str_radix(address.get(at * 8..at * 8 + 8)?, 16)
                .ok()
                .map(u32::to_ne_bytes)
        };
        let (shown, loopback, any) = if six && address.len() == 32 {
            let mut bytes = [0u8; 16];
            let mut bad = false;
            for at in 0..4 {
                match group(at) {
                    Some(group) => bytes[at * 4..at * 4 + 4].copy_from_slice(&group),
                    None => bad = true,
                }
            }
            if bad {
                continue;
            }
            let ip = Ipv6Addr::from(bytes);
            match ip.to_ipv4_mapped() {
                Some(mapped) => (
                    format!("{}:{}", mapped, port),
                    mapped.is_loopback(),
                    mapped.is_unspecified(),
                ),
                None => (format!("[{}]:{}", ip, port), ip.is_loopback(), ip.is_unspecified()),
            }
        } else if !six && address.len() == 8 {
            let Some(bytes) = group(0) else { continue };
            let ip = Ipv4Addr::from(bytes);
            (format!("{}:{}", ip, port), ip.is_loopback(), ip.is_unspecified())
        } else {
            continue;
        };
        let at = if loopback {
            "loopback"
        } else if any {
            "every address of this machine"
        } else {
            "an address of this machine"
        };
        found.push((port, shown, at));
    }
    found
}

/// The ports that listen on this machine, from `/proc/net/tcp` and `tcp6`, read through a cap, each named. A session in
/// a view has a network of its own (#195), and reaches a port of this machine only through `reach` of its runner: a
/// port is a warning where an endpoint of the default runner's `reach` has its number, whatever its host, as no name is
/// resolved, and `wb` cannot tell whether it has a login. It refuses nothing.
fn ports(report: &mut Report, host: &Host, runner: Option<&Runner>) {
    let mut sockets: BTreeSet<Socket> = BTreeSet::new();
    for (name, six) in [("tcp", false), ("tcp6", true)] {
        let path = host.net.join(name);
        let read = bounded::open_plain(&path).and_then(|(file, _)| {
            let mut bytes = Vec::new();
            file.take(CAP + 1)
                .read_to_end(&mut bytes)
                .map_err(bounded::Fault::from)?;
            Ok(bytes)
        });
        let mut bytes = match read {
            Ok(bytes) => bytes,
            Err(why) => {
                report.warning(
                    "ports",
                    &format!("{} was not read ({}), so its ports are not named", path.display(), why),
                );
                continue;
            }
        };
        if bytes.len() as u64 > CAP {
            bytes.truncate(CAP as usize);
            // The last line may be cut short: it is dropped.
            if let Some(end) = bytes.iter().rposition(|byte| *byte == b'\n') {
                bytes.truncate(end + 1);
            }
            report.warning(
                "ports",
                &format!("{} is over 1 MiB, and no more of it is read", path.display()),
            );
        }
        sockets.extend(listening(&String::from_utf8_lossy(&bytes), six));
    }
    if sockets.is_empty() {
        report.ok("ports", "no port is listening on this machine");
        return;
    }
    let reach = runner.map(|runner| runner.reach.as_slice()).unwrap_or_default();
    for (port, shown, at) in sockets.iter().take(NAMED) {
        match reach.iter().find(|endpoint| endpoint.port() == *port) {
            Some(endpoint) => report.warning(
                "ports",
                &format!(
                    "{} listens on {}; `reach` of the runner names {}, with this port: where it leads to this machine, a session in a view reaches it, and wb cannot tell whether it has a login",
                    shown, at, endpoint
                ),
            ),
            None => report.ok("ports", &format!("{} listens on {}; a session in a view does not reach it: the view has a network of its own", shown, at)),
        }
    }
    if sockets.len() > NAMED {
        report.warning(
            "ports",
            &format!("and {} more ports are listening", sockets.len() - NAMED),
        );
    }
}
