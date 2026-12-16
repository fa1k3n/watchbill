//! `wb start`, which makes the view, runs the session and posts what it leaves.

use super::handout::{
    allowed_of, elsewhere_of, hand_out, issue_file_of, local_of, model_of, now, outside_the_sandbox, stamp_of,
    view_paths,
};
use super::list::run_list;
use super::prepared::{prepare_view, reach_list, Prepared};
use super::prompt::print;
use super::shared::{home_folder, old_form, renamed_role, STARTED};
use super::shared::{no_plan_of, used, value_of, whole_plan};
use super::take_back::{fix_held_back, fixer_round, fixer_vet, freeze_of, name_beyond, run_take_back};
use super::words::{file_first, read_words};
use crate::brought;
use crate::clean;
use crate::confidentiality;
use crate::findings;
use crate::hooks;
use crate::init;
use crate::interrupt;
use crate::issue;
use crate::layout;
use crate::plan;
use crate::prompt;
use crate::push;
use crate::reach;
use crate::refusal;
use crate::rules;
use crate::sessions;
use crate::signers;
use crate::stamps;
use crate::starter;
use crate::view;
use crate::watchdog;
use crate::{named, next, quiet_of, word, Quiet, Word};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb start <role>`, with the role and the words after it, in the repository of `folder`, with the organisation's
/// file at `organisation`, and `terminal` the answer to whether standard input and output are a terminal
/// (#84), and `state` the state folder the lines of the start are written below, or none (#124). `run` gives
/// the folder it runs in, the path fixed in `wb`, what the terminal says, and `sessions::state_folder`; this
/// is so that a test can give its own, as `prompt` does.
pub fn start(
    args: &[OsString],
    folder: &Path,
    organisation: &Path,
    terminal: bool,
    state: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let home = home_folder();
    let machine = Machine {
        organisation,
        terminal,
        state,
        sandbox: Path::new(view::BWRAP),
        home: home.as_deref(),
    };
    start_on(args, folder, &machine, out, err)
}

/// What `wb start <role>` takes from the machine it runs on. `run` gives the path of the organisation's file fixed in
/// `wb`, what the terminal says, `sessions::state_folder`, bubblewrap at `view::BWRAP` and `$HOME`; a test gives
/// its own.
pub struct Machine<'a> {
    /// The organisation's file (#93).
    pub organisation: &'a Path,
    /// Whether standard input and output are a terminal (#84).
    pub terminal: bool,
    /// The state folder the lines of the start (#124) and the views (#126) are written below, or none.
    pub state: Option<&'a Path>,
    /// bubblewrap, which a session in a view runs in (#126).
    pub sandbox: &'a Path,
    /// The home folder that `~/` of a runner's `binds` names, or none.
    pub home: Option<&'a Path>,
}

/// `wb start <role>`, as `start` runs it, on the machine `machine` says.
pub fn start_on(args: &[OsString], folder: &Path, machine: &Machine, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = start_words(args, folder, machine, out, err);
    refusal::ended(code, err)
}

fn start_words(args: &[OsString], folder: &Path, machine: &Machine, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut parser = Parser::from_args(args.iter().cloned());
    match next(&mut parser) {
        Ok(Some(Word::Value(value))) if value.to_str() == Some("start") => {
            run_start_word(&mut parser, Some(folder), machine, out, err)
        }
        Ok(Some(Word::Value(value))) if value.to_str().is_some_and(|role| STARTED.contains(&role)) => {
            old_form(args, err)
        }
        _ => {
            let _ = write!(
                err,
                "wb: no command '{}'\n\n{}",
                word(args.first().map(|arg| arg.as_bytes()).unwrap_or_default()),
                layout::help()
            );
            2
        }
    }
}

/// Why `wb start --unattended` is refused on the runner `runner`, which has no `unattended` in the organisation's file
/// `organisation` (#788).
pub(crate) fn no_unattended(runner: &str, organisation: &Path) -> String {
    format!(
        "the runner '{}' has no unattended start: a session with no person would wait at its prompt; add 'unattended' to it in {}",
        runner,
        organisation.display()
    )
}

/// Why a start with no terminal is refused (#65), and the flag that asks for a start with no person present (#650).
pub(crate) const NO_TERMINAL: &str = "standard input or standard output is not a terminal, and no session is started out of a person's sight before a session sees only its files (#65). Use --prompt, or --unattended where no person is present.";

/// `wb start <role> …`: the word after `start` is the role, or the start is refused with 2, naming the roles.
pub(crate) fn run_start_word(
    parser: &mut Parser,
    folder: Option<&Path>,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let roles = STARTED.join(", ");
    // `-q` is taken before the role too, as git takes an option before its arguments.
    let mut quiet: Option<&'static str> = None;
    // So is `-n` (#367).
    let mut dry = false;
    let first = loop {
        match next(parser) {
            Ok(Some(Word::Short('n'))) => {
                if dry {
                    return used(err, "wb start", "'--dry-run' is given twice");
                }
                dry = true;
                continue;
            }
            Ok(Some(Word::Long(option))) if option == "dry-run" => {
                if dry {
                    return used(err, "wb start", "'--dry-run' is given twice");
                }
                dry = true;
                continue;
            }
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
                Quiet::Taken => continue,
                Quiet::Twice(why) => return used(err, "wb start", &why),
                Quiet::Not => break Ok(Some(found)),
            },
            other => break other,
        }
    };
    match first {
        // `-n` is used with a role and its plan only (#367): a list is not a start.
        Ok(Some(Word::Long(option))) if dry && (option == "list" || option == "verbose") => used(
            err,
            "wb start",
            &format!("'--{}' and '--dry-run' are not used together", option),
        ),
        Ok(Some(Word::Short('v'))) if dry => used(err, "wb start", "'-v' and '--dry-run' are not used together"),
        Ok(Some(Word::Long(option))) if option == "list" => {
            run_list((true, false), quiet, parser, folder, machine, out, err)
        }
        Ok(Some(Word::Long(option))) if option == "verbose" => {
            run_list((false, true), quiet, parser, folder, machine, out, err)
        }
        Ok(Some(Word::Short('v'))) => run_list((false, true), quiet, parser, folder, machine, out, err),
        Ok(Some(Word::Value(value))) if value.to_str().is_some_and(|role| STARTED.contains(&role)) => {
            let role = word(value.as_bytes());
            run_start(&role, quiet, dry, parser, folder, machine, out, err)
        }
        // A role named as it was until 0.13.0 is not taken (#406): the new name is said.
        Ok(Some(Word::Value(value))) if value.to_str().and_then(rules::renamed).is_some() => {
            let old = word(value.as_bytes());
            used(err, "wb start", &renamed_role(&old))
        }
        Ok(None) => used(err, "wb start", &format!("a role is needed: {}", roles)),
        // With no role, `wb start <plan> -n --format json` is a line to each role of the rule table (#381); without
        // `--format` the word is no role, as before.
        Ok(Some(Word::Value(value))) if !value.to_str().is_some_and(|role| rules::ROLES.contains(&role)) => {
            let rest: Vec<OsString> = parser.raw_args().map(|raw| raw.collect()).unwrap_or_default();
            let json = rest
                .iter()
                .any(|arg| arg.as_bytes() == b"--format" || arg.as_bytes().starts_with(b"--format="));
            if json {
                return run_every_role(value, &rest, quiet, dry, folder, machine, out, err);
            }
            used(
                err,
                "wb start",
                &format!(
                    "'{}' is not a role of the revision: {}",
                    word(value.as_bytes()).escape_debug(),
                    roles
                ),
            )
        }
        Ok(Some(found)) => {
            let given = named(found, parser);
            used(
                err,
                "wb start",
                &format!("'{}' is not a role of the revision: {}", given.escape_debug(), roles),
            )
        }
        Err(given) => used(
            err,
            "wb start",
            &format!("'{}' is not a role of the revision: {}", given.escape_debug(), roles),
        ),
    }
}

/// `wb start <plan> -n --format json` (#381): the line of `wb start <role> <plan> -n --format json` for each role of the
/// rule table, in its order, the officer last. Where the words are used wrongly, or a role gives no line, nothing is
/// said on standard output, and it ends as that role's run did. Else it ends with 1 where a role would not start.
#[allow(clippy::too_many_arguments)]
fn run_every_role(
    plan: OsString,
    rest: &[OsString],
    quiet: Option<&'static str>,
    dry: bool,
    folder: Option<&Path>,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (mut lines, mut said, mut status) = (Vec::new(), Vec::new(), 0);
    for role in rules::ROLES {
        let mut args = vec![plan.clone()];
        args.extend(rest.iter().cloned());
        let mut parser = Parser::from_args(args);
        let (mut line, mut line_err) = (Vec::new(), Vec::new());
        let code = run_start(role, quiet, dry, &mut parser, folder, machine, &mut line, &mut line_err);
        if code == 2 || line.is_empty() {
            // No role was typed: what the role's run says is said of `wb start`, as it was typed.
            let ran = format!("wb start {}: ", role);
            for said in String::from_utf8_lossy(&line_err).split_inclusive('\n') {
                let said = match said.strip_prefix(&ran) {
                    Some(rest) => format!("wb start: {}", rest),
                    None => said.to_string(),
                };
                let _ = err.write_all(said.as_bytes());
            }
            return code;
        }
        lines.extend(line);
        said.extend(line_err);
        status = status.max(code);
    }
    let _ = out.write_all(&lines);
    let _ = err.write_all(&said);
    status
}

/// Whether a round given to `wb start <role>` can stand in the first line of a stamp, to be read back: a whole
/// number from 1, with no leading zero.
fn is_round(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()) && !value.starts_with('0')
}

/// Standard error, with what is said on it kept, so that the lines of a start (#124) hold what `wb prompt`
/// refused, said as it says it.
struct Kept<'a> {
    inner: &'a mut dyn Write,
    kept: Vec<u8>,
}

impl Write for Kept<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.inner.write(bytes)?;
        self.kept.extend_from_slice(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// The refusal in what `name` said: the last line that starts with `<name>: `, without it. What was worked
/// out is said before a refusal, and what `wb check` says follows its own.
pub(crate) fn refusal_in(name: &str, said: &[u8]) -> String {
    let said = String::from_utf8_lossy(said);
    let start = format!("{}: ", name);
    said.lines()
        .filter_map(|line| line.strip_prefix(&start))
        .next_back()
        .or_else(|| said.lines().next())
        .unwrap_or_default()
        .to_string()
}

/// A gate of a start with no person present (#651): the word `wb start -n --format json` gives it under `gate`, the
/// key of the rule table where the gate is one, else `question`, `needs_person` or `end`, and its words.
pub(crate) struct Gate {
    pub(crate) gate: &'static str,
    pub(crate) words: String,
}

/// The gates of a start with no person present (#651, WB-BUILD-412 to WB-BUILD-418): every limit that a person holds
/// at a terminal and that holds here, not the first alone. Asked only with `--unattended`: a start at a terminal is
/// refused for none of them (WB-BUILD-420). `job` is the plan, none for a change with no plan; `round` the round of
/// the start, as it was given or worked out; `plan_file` whether the role has a plan's file; `onto` the stamp's branch,
/// whose commit the view is made of (the branch checked out where it is none). Nothing here refuses by
/// `may_not_also_hold`: each session holds its own role (WB-BUILD-419).
pub(crate) fn gates(
    root: &str,
    role: &str,
    job: Option<&str>,
    round: Option<u64>,
    plan_file: bool,
    onto: Option<&str>,
) -> Vec<Gate> {
    let mut found = Vec::new();
    let plan = job.unwrap_or_default();
    // WB-BUILD-412: a round of review, or the fixer's answer to one, past `review_rounds`.
    if let (true, Some(round)) = (role == "reviewer" || role == "fixer", round) {
        let allowed = crate::status::review_rounds();
        if round as i64 > allowed {
            let had = if role == "reviewer" { round - 1 } else { round };
            let on = if job.is_some() {
                format!("plan {}", plan)
            } else {
                "the change".to_string()
            };
            found.push(Gate {
                gate: "review_rounds",
                words: format!(
                    "review_rounds of the rule table is {}, and {} has had {} round{} of review: {} round {} is a person's to start",
                    allowed,
                    on,
                    had,
                    if had == 1 { "" } else { "s" },
                    role,
                    round
                ),
            });
        }
    }
    // The gates of the plan's ref, read as `wb status` reads it. A ref that cannot be read is refused by the checks
    // before this one.
    if let Some(ledger) = job
        .filter(|plan| issue::is_name(plan))
        .and_then(|plan| stamps::read(root, plan).ok())
    {
        // WB-BUILD-413: each open question, of any role, by its name.
        for question in crate::answer::open_questions(plan, &ledger.comments()) {
            let asker = match question.prefix.split_once('.') {
                Some((_, asker)) => asker.to_string(),
                None => "planner".to_string(),
            };
            found.push(Gate {
                gate: "question",
                words: format!(
                    "plan {} has an open question, q{} of the {}: wb answer {}",
                    plan, question.number, asker, plan
                ),
            });
        }
        // The rounds that count and that no marker took back, each with the commit of its stamp.
        let counting = ledger.counting();
        let rounds: Vec<(String, u64, &str)> = counting
            .iter()
            .filter(|entry| entry.kind == stamps::Kind::Stamp)
            .filter_map(|entry| {
                starter::stamps_in(&format!("{}\n", entry.first))
                    .into_iter()
                    .next()
                    .map(|(role, round)| (role, round, entry.commit.as_str()))
            })
            .collect();
        // WB-BUILD-414: a round that ended needing a person, with no stamp after it.
        if ledger.person().is_some_and(|reason| reason.trim() != "none") {
            let asker = ledger.person_role(plan).unwrap_or_else(|| "planner".to_string());
            let named = match rounds.iter().rev().find(|(name, _, _)| *name == asker) {
                Some((_, number, _)) => format!("{} round {}", asker, number),
                None => format!("a {} round", asker),
            };
            found.push(Gate {
                gate: "needs_person",
                words: format!(
                    "{} of plan {} ended with a needs_person that is not none: a person looks at it first",
                    named, plan
                ),
            });
        }
        // WB-BUILD-415: the last stamp with no record of its end, or one that failed or was interrupted, named once.
        if let Some((name, number, commit)) = rounds.last() {
            let end = crate::ends::of_session(&ledger, commit);
            let words = match end {
                crate::ends::UNKNOWN => Some(format!(
                    "{} round {} of plan {} has no record of its end: {}",
                    name, number, plan, end
                )),
                "failed" | "interrupted" => Some(format!(
                    "{} round {} of plan {} ended {}: a person looks at it first",
                    name, number, plan, end
                )),
                _ => None,
            };
            if let Some(words) = words {
                found.push(Gate { gate: "end", words });
            }
        }
    }
    // WB-BUILD-417: the tester's work is to change tests; the coder and the fixer only where the take-back holds
    // the existing tests: a plan's file, and `tests` of `watchbill.yml` naming at least one path that the commit the
    // view is made of holds, as `frozen_why` holds only a path that the commit at the start holds. What cannot be read
    // holds none, the restrictive side.
    if matches!(role, "tester" | "coder" | "fixer") {
        let commit = view::source_of(root, onto).ok().map(|source| source.commit);
        let tests = crate::starter::settings(root).and_then(|settings| crate::issue::tests_of(&settings));
        // WB-BUILD-508: the key is not there. A file that cannot be read is not this (WB-BUILD-509).
        let no_key = matches!(tests, Ok(None));
        let held = commit.as_deref().is_some_and(|commit| {
            tests.ok().flatten().unwrap_or_default().iter().any(|path| {
                let at = format!("{}:{}", commit, crate::starter::parts(path).join("/"));
                plan::git(root, &["cat-file", "-e", &at], None).is_ok()
            })
        });
        let mut why = Vec::new();
        if role != "tester" {
            if !plan_file {
                why.push("it has no plan's file, so the take-back does not know the tester's paths");
            }
            if !held && !no_key {
                why.push("`tests` of watchbill.yml names no path that the branch holds, so the take-back holds none of the project's tests");
            }
        }
        let mut said = Vec::new();
        if role == "tester" || !why.is_empty() {
            let why = if why.is_empty() {
                String::new()
            } else {
                format!(", as {}", why.join(", and "))
            };
            said.push(format!(
                "the {} may change an existing test{}, and change_to_an_existing_test of always_to_a_person keeps that for a person: a person starts it",
                role, why
            ));
        }
        // Last, so that a role with a reason of its own is not told that the key alone would let it start.
        if no_key {
            let add = if commit.is_some_and(|commit| init::holds_tests_folder(root, &commit)) {
                format!("{} (the folder this repository has)", init::TESTS_LINE)
            } else {
                "tests: with the paths of the project's tests".to_string()
            };
            let key = format!(
                "watchbill.yml has no tests: wb cannot hold the {} off the project's tests; add {}",
                role, add
            );
            // Alone, it names the gate itself, as every line of a gate does (WB-BUILD-416).
            said.push(if said.is_empty() {
                format!("change_to_an_existing_test: {}", key)
            } else {
                key
            });
        }
        if !said.is_empty() {
            found.push(Gate {
                gate: "change_to_an_existing_test",
                words: said.join("; "),
            });
        }
    }
    // WB-BUILD-418: a role with no plan's file, whose commits nothing holds out of `.watchbill/`. The planner is
    // outside it: its commit is held to the plan's file alone.
    if role != "planner" && !plan_file {
        found.push(Gate {
            gate: "change_under_watchbill_folder",
            words: format!(
                "the {} has no plan's file, so nothing holds its commits out of .watchbill/, and change_under_watchbill_folder of always_to_a_person keeps that for a person: a person starts it",
                role
            ),
        });
    }
    found
}

/// The flag that passes the refusal of a fixer after a review that left nothing to fix (#765).
pub(crate) const IGNORE_NO_MUST: &str = "--ignore-no-must";

/// The guard of a fixer of `plan` whose reviewer's round `round` left nothing to fix on `change` (#765, WB-BUILD-441),
/// as its message, from what was brought for the fixer: none where the round left a finding of the level `must` or
/// `open`, or where no reviewer's comment of the round is found.
fn no_must_guard(found: &brought::BroughtFor, plan: &str, change: &str, round: &str) -> Option<String> {
    let left = found.reviewed
        && !found
            .findings
            .iter()
            .any(|finding| finding.level == "must" || finding.level == "open");
    left.then(|| {
        refusal::guard_text(
            IGNORE_NO_MUST,
            format!(
                "the reviewer's round {} of plan {} left no finding of the level must or open on change {}: there is nothing to fix, and a person merges the change. {} starts the fixer all the same",
                round,
                issue::shown(plan),
                issue::shown(change),
                IGNORE_NO_MUST
            ),
        )
    })
}

/// `wb start <role> [<plan>] [--runner <name>] [--prompt] …` (#84): the checks of `wb prompt`, then that the rule
/// table lets the role start, that no classed code is in its way, that the runner has `start`, and that it
/// runs at a terminal, and for an issue with an accepted file that its view can be made (#126); then the stamp
/// is posted by `issue_comment` (or `change_comment`), and the session is started by the runner's `start`, in
/// its view in bubblewrap where it has one, and its commits are taken back. The first fault ends it, and nothing
/// is posted or started. With `--prompt`, `--stamp` or `--parts` it does what `wb prompt` does, and writes
/// nothing.
///
/// From the checks on, each start leaves its lines in a new folder below `state` (#124): the stamp, posted
/// or as it would have been, the outcome (`sessions`), and for a view `view` and `back`.
pub(crate) fn run_start(
    role: &str,
    quiet: Option<&'static str>,
    dry_before: bool,
    parser: &mut Parser,
    folder: Option<&Path>,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (organisation, terminal, state) = (machine.organisation, machine.terminal, machine.state);
    let name = format!("wb start {}", role);
    let name = name.as_str();
    if let Err(status) = file_first(name, organisation, err) {
        return status;
    }
    let mut words = match read_words(parser, quiet, name, Some(role), err) {
        Ok(words) => words,
        Err(status) => return status,
    };
    // `-n` taken before the role, and the words it is not used with (#367).
    words.dry_run |= dry_before;
    if let Some(clash) = words.dry_run_clash() {
        return used(err, name, &format!("'{}' and '--dry-run' are not used together", clash));
    }
    // The JSON form is a dry run's alone (#381).
    if words.json && !words.dry_run {
        return used(err, name, "'--format json' is taken only with -n (--dry-run)");
    }
    if let Err(why) = whole_plan(&mut words.values, folder) {
        return refusal::limit(err, name, format_args!("{}. Nothing written.", why));
    }
    // A word that names no plan starts nothing, in any form of the command (#766): refused before a round is said, a
    // pattern is run or a line of this start is kept. A dry run says it among its checks.
    let no_plan = no_plan_of(words.get("plan"), folder);
    if let (Some(why), false) = (&no_plan, words.dry_run) {
        return refusal::limit(err, name, why);
    }
    if words.take_back {
        return run_take_back(name, role, &words, folder, state, err);
    }
    if words.prints() {
        return match hand_out(name, &words, folder, organisation, false, err) {
            Ok(handed) => print(name, &words, &handed, out, err),
            Err(status) => status,
        };
    }
    // The file of the change's description is named by `wb` (#151): a session it starts writes it where `wb` reads it.
    if words.get("description").is_some() {
        return used(err, name, "'--description' is taken only with --prompt, --stamp or --parts: the file of the change's description is named by wb");
    }
    // So are the folder of what `wb` brings in, and the files it posts from (#153).
    if let Some(given) = prompt::NAMED_BY_WB
        .iter()
        .find(|placeholder| words.get(placeholder).is_some())
    {
        let why = format!("'--{}' is taken only with --prompt, --stamp or --parts: the files a session reads and writes are named by wb", given);
        return used(err, name, &why);
    }
    // A plan that waits for a person starts no session (WB-BUILD-461): refused before anything is posted or written,
    // so no line of this start is kept either. A dry run says it among its checks, below.
    if !words.dry_run && (role == "planner" || issue::ROLES.contains(&role)) {
        let waits = words.get("plan").filter(|plan| issue::is_name(plan)).and_then(|plan| {
            let root = match folder {
                None => init::repository_root(None),
                Some(folder) => init::repository_root_of(folder),
            };
            crate::status::waits_for_a_person(&root.ok().flatten()?, plan)
        });
        if let Some(why) = waits {
            return refusal::limit(err, name, why);
        }
    }
    // The stamp's first line is read back by the next start: the round is a whole number.
    if let Some(round) = words.get("round") {
        if !is_round(round) {
            return used(
                err,
                name,
                "the value of '--round' is a whole number from 1, written without a leading zero",
            );
        }
    }
    // The issue, or the change of a reviewer or a fixer with no plan, fills the pattern that posts the stamp.
    let alone = words.alone();
    let (post, word, on) = match (words.get("plan"), words.get("change")) {
        (Some(issue), _) => ("issue_comment", "issue", issue.to_string()),
        (None, Some(change)) if alone => ("change_comment", "change", change.to_string()),
        _ => ("issue_comment", "issue", String::new()),
    };
    // The value is named by its option: `--plan` for the plan, which fills `{issue}` of the tracker's pattern (#362).
    if !on.is_empty() && !prompt::is_plain_name(&on) {
        return used(
            err,
            name,
            &prompt::not_plain(if word == "issue" { "plan" } else { word }),
        );
    }
    // The runner: the one given, else the organisation's `default`.
    if words.runner.is_none() {
        match confidentiality::read(organisation) {
            Ok(found) => match found.default {
                Some(default) => words.runner = Some(default),
                None => {
                    let why = format!(
                        "no runner is given, and the organisation's file {} names no `default`: give '--runner <name>'",
                        organisation.display()
                    );
                    return used(err, name, &why);
                }
            },
            Err(_) if !organisation.exists() => {
                let why = format!(
                    "no runner is given, and there is no organisation's file {} to name a `default`: give '--runner <name>'",
                    organisation.display()
                );
                return used(err, name, &why);
            }
            Err(why) => return refusal::limit(err, name, why),
        }
    }
    let runner = words.runner.clone().unwrap_or_default();
    // A dry run (#367): every check, none ends it, and nothing is written, posted or started.
    if words.dry_run {
        let dry = super::dry::Dry {
            name,
            role,
            words: &words,
            runner: &runner,
            folder,
            machine,
            post,
            on: &on,
            no_plan: no_plan.as_deref(),
        };
        return super::dry::dry_start(&dry, out, err);
    }
    // What another command on this thread wrote on a plan's ref is not this start's to say (WB-CMD-409).
    stamps::take_wrote();
    // One line for each write, and the detail only with `-v` (#733): for a start of a session alone.
    if !words.verbose {
        refusal::set_terse();
    }
    // The lines of this start (#124), from here on. The clock is read once: the folder's time is the stamp's.
    let seconds = now();
    let mut lines = sessions::Lines::new(name, state, seconds.clone(), role, words.get("plan"));
    // 1. Everything `wb prompt` checks. What it refuses is said as `wb prompt` says it, and kept for the lines.
    let mut kept = Kept {
        inner: err,
        kept: Vec::new(),
    };
    let handed = hand_out(name, &words, folder, organisation, true, &mut kept);
    let said = refusal::uncolored(&kept.kept);
    let handed = match handed {
        Ok(handed) => handed,
        Err(status) => {
            let message = refusal_in(name, &said);
            lines.close(
                None,
                sessions::Outcome::Refused {
                    check: "prompt",
                    status,
                    message,
                },
                err,
            );
            return status;
        }
    };
    let root = handed.root.as_str();
    // The local changes the view would miss (#172), looked at now so that the stamp says what is ignored; they stop
    // the start at the view's check, below. Only where the branch the view is made from is checked out: a local change
    // on another branch is not in the plan's work (#299).
    let local = local_of(role, &handed, root);
    let ignored = match &local {
        Some(Ok(found)) if words.ignore_local && !found.is_empty() && found.iter().all(|local| !local.changes) => {
            Some(found.len())
        }
        _ => None,
    };
    // The views of this issue kept with work not taken back (#222), from any role: they stop the start, below, unless
    // `--ignore-kept` passes them, and then the stamp says how many.
    let kept_views = match (words.get("plan"), state) {
        (Some(issue), Some(state)) if !words.ignore_kept => clean::scan(root, state, issue),
        _ => Vec::new(),
    };
    // `--ignore-kept` runs no git on any view: it counts them, for the stamp.
    let kept_ignored = match (words.get("plan"), state) {
        (Some(issue), Some(state)) if words.ignore_kept => {
            Some(clean::count(root, state, issue)).filter(|count| *count > 0)
        }
        _ => None,
    };
    // The stamp, as it will be posted; made now, so that a start refused before it is posted leaves it.
    let round = value_of(&handed.values, "round").map(str::to_string);
    let stamp = match &round {
        Some(round) => stamp_of(role, &handed, &runner, ignored, kept_ignored, seconds, words.unattended)
            .map(|stamp| format!("[stamp] {} round {}\n{}", role, round, stamp)),
        None => Err("no round was given or worked out. Give --round".to_string()),
    };
    // A refusal at a check of the start, said and kept in the lines.
    let said = |lines: &mut sessions::Lines, err: &mut dyn Write, check: &'static str, message: String| {
        let code = refusal::say(err, name, &message);
        lines.close(
            stamp.as_deref().ok(),
            sessions::Outcome::Refused {
                check,
                status: code,
                message,
            },
            err,
        );
        code
    };
    let refused = |lines: &mut sessions::Lines, err: &mut dyn Write, check: &'static str, why: &str| {
        said(lines, err, check, refusal::limit_text(why))
    };
    // The gates of a start with no person present that hold (#651): each on a line of its own, kept as the check `gate`.
    let refuse_gates = |lines: &mut sessions::Lines, err: &mut dyn Write, found: &[Gate]| {
        for gate in found {
            refusal::limit(err, name, &gate.words);
        }
        let message = found
            .iter()
            .map(|gate| refusal::limit_text(&gate.words))
            .collect::<Vec<_>>()
            .join("\n");
        lines.close(
            stamp.as_deref().ok(),
            sessions::Outcome::Refused {
                check: "gate",
                status: 1,
                message,
            },
            err,
        );
        1
    };
    // 1a. The stamp of an issue is a commit on its job's ref (#236): git must sign it with a key that `.watchbill/signers`
    // of the default branch holds with `start`, or with `unattended` for a start with no person present (#650), and with
    // no list the start is refused (#323). Before anything is written.
    // A reviewer or a fixer of a change with no plan has no job: its stamp is posted on the change, as before.
    let job = words.get("plan").map(str::to_string);
    let signing = match &job {
        None => None,
        Some(_) => match stamps::ready_started(root, words.unattended) {
            Ok(signing) => Some(signing),
            Err(why) => {
                // A key the list holds without the role is named shortly, with the step that grants it (WB-CMD-417).
                let lacks = signers::lacks_role(root, "unattended").filter(|_| words.unattended);
                let why = format!("{}. Nothing is written, and no session is started", why);
                let why = match lacks {
                    Some(identity) => format!(
                        "{}\nhint: add \"unattended\" to its roles in {}, on a branch, and merge it",
                        if refusal::terse() {
                            format!("your key ({}) may not start unattended", identity)
                        } else {
                            why
                        },
                        signers::PATH
                    ),
                    None => why,
                };
                return refused(&mut lines, err, "sign", &why);
            }
        },
    };
    // A plan's ref that is not as `wb` writes it (#327): nothing on it counts, and no stamp is written after it until a
    // person repairs it.
    if let Some(issue) = &job {
        match stamps::not_as_written(root, issue) {
            Ok(None) => {}
            Ok(Some(why)) | Err(why) => {
                return refused(
                    &mut lines,
                    err,
                    "sign",
                    &format!("{}. Nothing is written, and no session is started", why),
                )
            }
        }
    }
    // 1a'. The last stamp on the plan's ref with no end (#718): its session holds the plan, running here or cut off, or
    // on another machine. Before anything is posted or written. While it runs here, a limit that no flag passes
    // (WB-BUILD-424); else a guard that `--ignore-held` alone passes (WB-BUILD-428): `--ignore-kept` does not.
    // With no person present, the same last stamp is the gate `end` (WB-BUILD-415, gap 16 of #721): it is named once,
    // as that gate, with every other gate that holds, and not also as `held`.
    let held = job.as_deref().and_then(|issue| clean::held(root, state, issue));
    if held.is_some() && words.unattended {
        let number = round.as_deref().and_then(|round| round.parse().ok());
        let found = gates(
            root,
            role,
            job.as_deref(),
            number,
            handed.file.is_some(),
            value_of(&handed.values, "branch"),
        );
        if found.iter().any(|gate| gate.gate == "end") {
            return refuse_gates(&mut lines, err, &found);
        }
    }
    match held {
        Some(clean::Held::Runs(why)) => return refused(&mut lines, err, "held", &why),
        Some(clean::Held::Away(why)) if !words.ignore_held => {
            return said(&mut lines, err, "held", refusal::guard_text(clean::IGNORE_HELD, why))
        }
        _ => {}
    }
    // 1b. A view kept with work not taken back (#222): what a session left there is not on the branch, and the next
    // session would not see it. Before anything is posted. Only `--ignore-kept` passes it.
    if !kept_views.is_empty() && kept_ignored.is_none() {
        let issue = words.get("plan").unwrap_or_default();
        return said(
            &mut lines,
            err,
            "kept",
            refusal::guard_text("--ignore-kept", clean::refusal(issue, &kept_views)),
        );
    }
    // 1b''. The branch the commits come back onto checked out in another worktree (#299, the review of #602): the
    // session's work could not come back there, and its local changes are not looked at. Before anything is posted.
    if let Some(why) = value_of(&handed.values, "branch").and_then(|onto| elsewhere_of(root, onto)) {
        return refused(&mut lines, err, "branch", &why);
    }
    // 2. The rule table: the fixer follows the reviewer. The number of rounds is no rule for a person (#84).
    if role == "fixer" {
        let stamps = match (&handed.stamps, &job) {
            (Some(stamps), _) => stamps.clone(),
            // From the plan's ref (#236), where the round was given.
            (None, Some(issue)) => match stamps::read(root, issue) {
                Ok(ledger) => ledger.as_stamps(),
                Err(why) => return refused(&mut lines, err, "rule", &why),
            },
            (None, None) => {
                let (key, word) = if alone {
                    ("change_comments", "change")
                } else {
                    ("issue_comments", "issue")
                };
                let line = match prompt::pattern_of(root, key) {
                    Ok(Some(line)) => line,
                    Ok(None) => {
                        let why = format!(
                            "the fixer follows the reviewer (the rule table), and that is checked from the stamps that `{}` of watchbill.yml prints, and it has none. Add the line (see /usr/share/doc/watchbill/docs/sessions.md, The patterns)",
                            key
                        );
                        return refused(&mut lines, err, "rule", &why);
                    }
                    Err(why) => return refused(&mut lines, err, "rule", &why.to_string()),
                };
                let at = format!("{} {}", word, on);
                match starter::read_stamps(root, key, &line.replace(&format!("{{{}}}", word), &on), &at) {
                    Ok(stamps) => stamps,
                    Err(why) => return refused(&mut lines, err, "rule", &why),
                }
            }
        };
        // The fixer's refusal, by the round `wb start` gives (`Stamps::round_of`), which `wb status` names its round by
        // too (#639). The order of the roles is not checked here: it is `next_role`, in `wb status` alone.
        if let Err(why) = stamps.round_of(role) {
            return refused(&mut lines, err, "rule", &why);
        }
    }
    // The limits of the session (#267): the rule table's, or lower ones of `watchbill.yml`, never higher.
    let limits = match watchdog::limits_for(root, role) {
        Ok(limits) => limits,
        Err(why) => return refused(&mut lines, err, "rule", &why),
    };
    // 3. The class: no classed code is worked on here before #65. The planner changes only the plan's file.
    if role != "planner" {
        let changes = handed.file.as_ref().map(|file| file.issue.changes.as_slice());
        if let Err(why) = starter::class(root, changes) {
            return refused(&mut lines, err, "class", &why);
        }
    }
    // 4. The runner's `start`, filled, and each word one that a program can be handed.
    let organisation_file = match confidentiality::read(organisation) {
        Ok(found) => found,
        Err(why) => return refused(&mut lines, err, "start", &why),
    };
    let Some(chosen) = organisation_file.runners.iter().find(|one| one.name == runner) else {
        let names: Vec<&str> = organisation_file.runners.iter().map(|one| one.name.as_str()).collect();
        let why = format!(
            "the organisation's file {} names no runner '{}'. Its runners are: {}.",
            organisation.display(),
            runner.escape_debug(),
            names.join(", ")
        );
        return refused(&mut lines, err, "start", &why);
    };
    let Some(start) = &chosen.start else {
        let why = format!(
            "the runner '{}' has no `start` in the organisation's file {}, so wb starts no session on it. Use --prompt, and start the session by hand.",
            runner,
            organisation.display()
        );
        return refused(&mut lines, err, "start", &why);
    };
    // A start with no person present runs the runner's `unattended` (#788): a runner with none is a limit, for a
    // session started with its `start` would wait at its prompt for a person who is not there.
    let (start, key) = if words.unattended {
        match &chosen.unattended {
            Some(unattended) => (unattended, "unattended"),
            None => return refused(&mut lines, err, "start", &no_unattended(&runner, organisation)),
        }
    } else {
        (start, "start")
    };
    // A runner with no `reach` key is not set up for a session in a view (#398): `reach: []` says no network on purpose.
    if let Some(why) = chosen.no_reach(organisation) {
        return refused(&mut lines, err, "start", &why);
    }
    // The resources the session takes (#388): the runner's `uses`, the role's and the plan's `resources`, each a
    // resource of the organisation's file, or the start is a limit.
    let resources = match starter::resources(
        root,
        role,
        organisation,
        &organisation_file,
        chosen,
        handed.file.as_ref().map(|file| file.issue.resources.as_slice()),
    ) {
        Ok(found) => found,
        Err(why) => return refused(&mut lines, err, "start", &why),
    };
    let model = match model_of(role, handed.cleared.as_ref()) {
        Ok(model) => model,
        Err(why) => return refused(&mut lines, err, "start", &why),
    };
    let filled = starter::fill(start, &model.model, &model.effort, &handed.found.text);
    if let Some((index, _)) = filled
        .iter()
        .enumerate()
        .find(|(_, word)| word.len() + 1 > starter::LONGEST_WORD)
    {
        let why = format!(
            "word {} of the runner's `{}` is {} bytes once filled, and a program is handed no word of 128 KiB or more. Use --prompt, and hand the prompt to the session another way.",
            index,
            key,
            filled[index].len()
        );
        return refused(&mut lines, err, "start", &why);
    }
    // The runner's program, past `env` and its variables as `wb doctor` reads it (#666). What is run is `filled`, whole.
    let program = confidentiality::program_in(start, &filled);
    // An `env` named by its path is run first, and is looked at first.
    let by_path = || {
        confidentiality::env_by_path(start, &filled)
            .into_iter()
            .chain([program])
    };
    // In the sandbox a program that is not there is said only on the terminal, by `env`: one named by its path is
    // looked for first, before anything is posted (#202).
    if let Some(gone) = by_path().find(|named| named.starts_with('/') && !Path::new(named).is_file()) {
        let why = format!(
            "the runner's program {} is not there, so no session can be started with it. Install it, or change `{}` of the runner '{}' in the organisation's file {}",
            gone.escape_debug(),
            key,
            runner,
            organisation.display()
        );
        return refused(&mut lines, err, "start", &why);
    }
    // 5. A terminal: no session is started out of a person's sight before the sandbox (#65), unless it is asked for by
    // name with `--unattended` (#650).
    if !terminal && !words.unattended {
        return refused(&mut lines, err, "terminal", NO_TERMINAL);
    }
    // 5a. The gates of a start with no person present (#651), in the place of the terminal: every one that holds, each
    // on a line of its own. After the rule table, the class and the runner, so that their faults come first.
    if words.unattended {
        let round = round.as_deref().and_then(|round| round.parse().ok());
        let found = gates(
            root,
            role,
            job.as_deref(),
            round,
            handed.file.is_some(),
            value_of(&handed.values, "branch"),
        );
        if !found.is_empty() {
            return refuse_gates(&mut lines, err, &found);
        }
    }
    // 6. The CI (#127): a reviewer starts only on a change whose CI is green. The word is kept in the lines of the
    // start, whatever it is. The reviewer's prompt does not get it, and never the CI's log.
    if role == "reviewer" {
        let change = value_of(&handed.values, "change");
        let found = starter::ci(root, change);
        lines.open(stamp.as_deref().ok(), err);
        let kept = match &found {
            Ok(Some(ci)) => ci.word(),
            Ok(None) => "not read",
            Err(_) => "unread",
        };
        lines.write("ci", &format!("ci: {}\n", kept), err);
        match found {
            Err(why) => return refused(&mut lines, err, "ci", &why),
            Ok(None) => {
                let _ = writeln!(err, "{}: watchbill.yml has no `change_checks`, so the CI was not read. The reviewer starts on a change whose CI nobody has looked at.", name);
            }
            Ok(Some(ci)) => {
                if let Some(why) = ci.refusal(change.unwrap_or_default()) {
                    return refused(&mut lines, err, "ci", &why);
                }
            }
        }
    }
    // 7. The view (#126): every session runs in one, in bubblewrap (#202): of the paths of its plan's file, or of
    // every file, of the plan's branch (#299). A local change to a file of it stops the start (#172) before its binds, the sandbox and
    // the view itself are made sure of; none of it is posted.
    match &local {
        Some(Err(why)) => {
            return refused(
                &mut lines,
                err,
                "local",
                &format!("the local changes to the view could not be looked at: {}", why),
            )
        }
        Some(Ok(found)) if !found.is_empty() && ignored.is_none() => {
            // Only a change under `reads` is passed, by `--ignore-local`: a change under `changes` is a limit.
            let message = view::local_message(found, words.ignore_local);
            let message = if found.iter().any(|local| local.changes) {
                refusal::limit_text(message)
            } else {
                refusal::guard_text("--ignore-local", message)
            };
            return said(&mut lines, err, "local", message);
        }
        _ => {}
    }
    let paths = view_paths(role, &handed);
    let layout = match (role, &paths) {
        ("planner", _) => view::Layout::Planner,
        (_, Some(_)) => view::Layout::Listed,
        (_, None) => view::Layout::Whole,
    };
    // The commits come back onto the stamp's branch (#296), or onto the branch checked out where it names none.
    let onto = value_of(&handed.values, "branch");
    let prepared = match prepare_view(
        root,
        role,
        words.get("plan"),
        paths.as_deref(),
        onto,
        &chosen.binds,
        machine,
    ) {
        Ok(found) => found,
        Err(why) => return refused(&mut lines, err, "view", &why),
    };
    // A view made and not run in is removed, whatever ends the start, and the folder of what the session writes for
    // `wb` with it (#151).
    let discard = |prepared: &Prepared| {
        view::discard(&prepared.view);
        push::remove_out(&prepared.out);
    };
    // What the session's commits may not change (WB-VIEW-179 to 182): where the tester's commits cannot be told from
    // the plan's ref, nothing is posted (WB-VIEW-246).
    let freeze = match freeze_of(
        root,
        role,
        words.get("plan"),
        handed.file.as_ref(),
        &prepared.view.head,
        &prepared.tests,
    ) {
        Ok(found) => found,
        Err(why) => {
            discard(&prepared);
            return refused(&mut lines, err, "view", &why);
        }
    };
    // A program named by its path lies under what the sandbox holds, as it is there: the system's folders and the
    // runner's binds, once they are made sure of (#202).
    if let Some(why) = by_path().find_map(|named| outside_the_sandbox(named, &prepared.binds)) {
        discard(&prepared);
        let why = format!(
            "{}. Bind it in `binds` of the runner '{}' in the organisation's file {}",
            why,
            runner,
            organisation.display()
        );
        return refused(&mut lines, err, "start", &why);
    }
    // The planner has no login (#295): its issue is read here, as the person and outside the sandbox, and brought into its
    // view with the questions and answers of the plan's ref, before anything is posted. The stamp holds the hash.
    let brought = match (role, value_of(&handed.values, "plan")) {
        ("planner", Some(issue)) => match brought::bring_in(root, issue, &prepared.view.folder) {
            Ok(found) => Some(found),
            Err(why) => {
                discard(&prepared);
                return refused(&mut lines, err, "issue", &why);
            }
        },
        _ => None,
    };
    // Every other role has no login either (#153): what it reads is read here, as the person and outside the sandbox,
    // and brought into the sandbox outside its view, before anything is posted.
    let session_of = || brought::Session {
        role,
        issue: value_of(&handed.values, "plan"),
        change: value_of(&handed.values, "change"),
        branch: value_of(&handed.values, "branch"),
        paths: paths.as_deref(),
        round: value_of(&handed.values, "round"),
    };
    // The findings of the fixer's round (#406), from the reviewer's comments it is brought: what its round is checked
    // against after the session.
    let mut of_round: Vec<findings::Finding> = Vec::new();
    if brought::BROUGHT_FOR.contains(&role) {
        match brought::bring_in_for(root, &session_of(), &prepared.out) {
            Ok(found) => {
                // A fixer of a plan after a review that left nothing to fix (#765): a guard that `--ignore-no-must`
                // alone passes (WB-BUILD-441, WB-BUILD-442), before anything is posted, read from the comments of the
                // change brought for it, so that they are read once. Only where a reviewer's comment of the round is
                // found: where none is, the fixer starts as before; where they cannot be read, the start is refused
                // for the read, below, as before.
                let guard = match (role, &job, value_of(&handed.values, "change"), &round) {
                    ("fixer", Some(issue), Some(change), Some(round)) if !words.ignore_no_must => {
                        no_must_guard(&found, issue, change, round)
                    }
                    _ => None,
                };
                if let Some(message) = guard {
                    discard(&prepared);
                    return said(&mut lines, err, "rule", message);
                }
                of_round = found.findings
            }
            Err(why) => {
                discard(&prepared);
                return refused(&mut lines, err, "issue", &why);
            }
        }
    }
    let stamp: Result<String, String> = match (&stamp, &brought) {
        (Ok(text), Some(found)) => Ok(prompt::with_issue_text(text, &found.hash)),
        (Ok(text), None) => Ok(text.clone()),
        (Err(why), _) => Err(why.clone()),
    };
    // What the session reaches (#195): the stamp of a start says it, before its parts.
    let stamp: Result<String, String> = stamp.map(|text| prompt::with_reach(&text, &chosen.reach));
    // The resources it takes (#388), on the line after `reach:`, where it takes any.
    let stamp: Result<String, String> = stamp.map(|text| prompt::with_resources(&text, &resources));
    // The pattern that posts the stamp. From here, a fault leaves the stamp not posted, and no view.
    let not_posted = |lines: &mut sessions::Lines, err: &mut dyn Write, why: &str| {
        discard(&prepared);
        let message = refusal::limit_text(why);
        let code = refusal::say(err, name, &message);
        lines.close(
            stamp.as_deref().ok(),
            sessions::Outcome::NotPosted { status: code, message },
            err,
        );
        code
    };
    // The stamp of an issue is a commit on its job's ref (#236), and the comment only a copy of it, posted where a
    // tracker is set up; the stamp of a change with no plan is the comment, as before.
    let quiet_plan = job.as_deref().is_some_and(|issue| plan::posts_nothing(root, issue));
    let line = match (prompt::pattern_of(root, post), &job) {
        // A plan of `wb plan` posts nothing to the tracker (#365).
        (_, Some(_)) if quiet_plan => None,
        (Ok(Some(line)), _) => Some(line),
        (Ok(None), Some(_)) => None,
        (Ok(None), None) => {
            let why = format!("watchbill.yml has no `{}`, so the stamp cannot be posted, and no session is started without it. Add the line (see /usr/share/doc/watchbill/docs/sessions.md, The patterns), or use --prompt.", post);
            return not_posted(&mut lines, err, &why);
        }
        (Err(why), _) => return not_posted(&mut lines, err, &why.to_string()),
    };
    let stamp = match &stamp {
        Ok(stamp) => stamp,
        Err(why) => return not_posted(&mut lines, err, why),
    };
    // The stamp of an issue names it, whatever the prompt holds (the review of #322): the commit, its copy and the lines
    // of the start hold the same text.
    let named_stamp = match &job {
        Some(issue) => stamps::with_issue(stamp, issue),
        None => stamp.clone(),
    };
    let stamp = &named_stamp;
    lines.open(Some(stamp), err);
    // `outcome` says `running` first (#222), before `folder` is written (#176): a view is never without the mark of a
    // `wb` that is alive, so a `wb clean` that is told its name does not take the view of a session that is starting.
    lines.running(err);
    if let Some(paths) = &paths {
        lines.write("view", &view::list(paths), err);
    }
    lines.write("reach", &reach_list(&chosen.reach), err);
    // Where the view is, and what it was made from (#222): a `wb` ended before its session leaves no `back`, and the
    // view is found by this file.
    if let Some(text) = clean::folder_text(&prepared.view, words.get("plan")) {
        lines.write("folder", &text, err);
    }
    if let (Some(Ok(found)), Some(_)) = (&local, ignored) {
        let named: String = found
            .iter()
            .map(|local| format!("{}\n", issue::shown(&local.path)))
            .collect();
        lines.write("local", &named, err);
    }
    // The way out of the view (#195), for a runner with `reach`: the proxy listens before the stamp is posted, so that a
    // proxy that cannot be started leaves the stamp not posted.
    let net = if chosen.reach.is_empty() {
        None
    } else {
        let folder = prepared.out.join(reach::SOCKET_FOLDER);
        let started = reach::program().and_then(|exe| {
            reach::Proxy::start(&folder, &chosen.reach, lines.file("refused").as_deref()).map(|proxy| (proxy, exe))
        });
        match started {
            Ok((proxy, exe)) => Some((proxy, reach::Net { folder, exe })),
            Err(why) => return not_posted(&mut lines, err, &why),
        }
    };
    // The stamp of an issue: a commit on the plan's ref, pushed with no force before the session (#236). A push that
    // another start went before is refused, and nothing is started: the push is the lock.
    // Where origin took the stamp, what a later failure says: the stamp holds the round (the review of #322).
    let mut pushed_stamp: Option<String> = None;
    // The commit of the stamp, which the end of the session names (#415): none for a stamp that is a comment.
    let mut stamp_commit: Option<String> = None;
    if let (Some(issue), Some(signing)) = (&job, &signing) {
        let view_list = paths.as_ref().map(|paths| view::list(paths));
        // The plan's file the session is handed, as the plan's ref holds it (#404).
        let file = handed
            .file
            .as_ref()
            .and_then(|_| crate::issue::on_ref(root, issue).ok().flatten())
            .map(|(_, bytes)| bytes);
        let held = stamps::Held::Stamp {
            view: view_list.as_deref(),
            issue: file.as_deref(),
        };
        match stamps::write(name, root, issue, stamp, &held, signing, err) {
            Ok((commit, local)) => {
                if !local {
                    pushed_stamp = Some(stamps::round_held(issue, &commit, stamp));
                }
                stamp_commit = Some(commit);
            }
            Err(why) => {
                discard(&prepared);
                let message = refusal::limit_text(why);
                let code = refusal::say(err, name, &message);
                lines.close(None, sessions::Outcome::NotPosted { status: code, message }, err);
                return code;
            }
        }
    }
    let posted = match &line {
        // No copy of the stamp is posted, for a plan or where no tracker is set up: said only with `-v` (#708).
        None => {
            if let (true, Some(commit)) = (words.verbose, &stamp_commit) {
                let _ = writeln!(err, "{}", plan::recorded_said(name, "stamp", commit, &on));
            }
            Ok((Vec::new(), String::new()))
        }
        Some(line) => {
            // The copy of a stamp that is a commit names it (#240); the stamp of a change with no plan is the comment.
            let copy = match &stamp_commit {
                Some(commit) => stamps::with_commit(stamp, commit),
                None => stamp.clone(),
            };
            brought::say_post(name, word, &on, post, &copy, err);
            starter::run(
                root,
                post,
                &line.replace(&format!("{{{}}}", word), &on),
                Some(copy.as_bytes()),
            )
            .map(|said| (said, copy))
        }
    };
    let posted = match posted {
        Ok((said, copy)) => line.is_some().then_some((said, copy)),
        Err(why) => {
            discard(&prepared);
            let held = pushed_stamp
                .as_deref()
                .map(|said| format!(" {}", said))
                .unwrap_or_default();
            let message = refusal::limit_text(format!(
                "{}. The stamp may not be posted, and no session is started.{}",
                why, held
            ));
            let code = refusal::say(err, name, &message);
            lines.close(None, sessions::Outcome::NotPosted { status: code, message }, err);
            return code;
        }
    };
    // The one line of the start (WB-CMD-404), once nothing before the session can refuse it any more.
    let on_said = match &job {
        Some(issue) => plan::called(root, issue),
        None => format!("change {}", issue::shown(&on)),
    };
    refusal::inform(
        err,
        format_args!(
            "{}: round {} of {}, {} ({}), in a view",
            name,
            round.as_deref().unwrap_or("1"),
            on_said,
            issue::shown(&runner),
            issue::shown(&model.model)
        ),
    );
    // The stamp is said by the line above; what is written from here on is named after the session (WB-CMD-409). With no
    // remote no start elsewhere is locked out, which is said once (WB-CMD-406).
    if stamps::take_wrote().iter().any(|stamp| stamp.local) && refusal::terse() {
        let _ = writeln!(
            err,
            "{}: there is no remote origin, so the round is on this machine alone, and no start elsewhere is locked out",
            name
        );
    }
    if let Some((said, copy)) = posted {
        brought::say_posted(name, word, &on, &copy, &said, err);
    }
    // A runner's hooks (#160) are looked at before the signals are held, so that a slow look can be ended (#317). The
    // folders of the organisation's file are covered in the sandbox, as `view::arguments_out` covers them.
    let named = {
        let path = std::env::var_os("PATH");
        let fixed = Path::new(confidentiality::ORGANISATION_FILE)
            .parent()
            .filter(|folder| folder.is_dir());
        let given = organisation.parent().filter(|folder| folder.is_dir());
        let covered: Vec<std::path::PathBuf> = [fixed, given].into_iter().flatten().map(Path::to_path_buf).collect();
        let sandbox = hooks::Sandbox {
            checkout: Path::new(root),
            view: &prepared.view.folder,
            home: machine.home,
            binds: &prepared.binds,
            covered: &covered,
            path: path.as_deref(),
        };
        hooks::said(program, root, &sandbox)
    };
    let began = std::time::Instant::now();
    // The signals stay held until the commits are taken back and `back` and `outcome` are written (#221).
    let held = interrupt::hold();
    // A view of the whole tree (#202) is said: what it holds, and for a role with no plan's file what it is not.
    if let Some(size) = &prepared.size {
        // The commit the view is made from is `HEAD` where the plan's branch is checked out, and is named where it is not
        // (#299).
        let head = signers::git(root, &["rev-parse", "--verify", "-q", "HEAD^{commit}"], None)
            .map(|printed| String::from_utf8_lossy(&printed).trim().to_string())
            .unwrap_or_default();
        let of = if head == prepared.view.head {
            "HEAD".to_string()
        } else {
            format!("the commit {}", stamps::short_hash(&prepared.view.head))
        };
        refusal::inform_detail(
            err,
            format_args!(
                "{}: the view holds the whole tree of {}: {} files, {} bytes",
                name, of, size.files, size.bytes
            ),
        );
        if layout == view::Layout::Whole {
            let _ = writeln!(
                err,
                "{}: there is no plan's file, so the session runs in a view of every file of {}, with .watchbill/ read-only and no history: a change not committed is not in it, and the limits of its prompt on what it reads rest on the prompt alone",
                name, of
            );
        }
    }
    // A runner's hooks (#160): each that will fail in the view is named before the session, which starts all the same.
    for line in &named {
        let _ = writeln!(err, "{}: {}", name, line);
    }
    if !named.is_empty() {
        refusal::detail(
            err,
            format_args!(
                "{}: the session starts all the same. A hook's program and what it reads go in `binds` of the runner '{}' in the organisation's file {}, read-only (see /usr/share/doc/watchbill/docs/view.md, A runner's hooks)",
                name,
                runner,
                organisation.display()
            ),
        );
    }
    // What the session reaches (#195), said before it starts.
    if chosen.reach.is_empty() {
        refusal::detail(
            err,
            format_args!(
                "{}: the session reaches no network: the runner '{}' has no reach",
                name, runner
            ),
        );
    } else {
        let all: Vec<String> = chosen.reach.iter().map(ToString::to_string).collect();
        refusal::detail(
            err,
            format_args!(
                "{}: the session reaches only {}, through wb's proxy (reach of the runner '{}')",
                name,
                all.join(", "),
                runner
            ),
        );
    }
    // What ran (#336), said where it is not the stamp's model: the runner's `model` line, on `ran:` of the stamp.
    if chosen.model != model.model {
        let _ = writeln!(
            err,
            "{}: the stamp's model is {}, and the runner '{}' runs {}{}",
            name,
            model.model,
            runner,
            issue::shown(&chosen.model),
            if refusal::terse() {
                ""
            } else {
                " (its model line, on ran: of the stamp)"
            }
        );
    }
    refusal::detail(
        err,
        format_args!(
            "{}: starts {} on the runner {}, in a view of {} at {}, in bubblewrap",
            name,
            role,
            runner,
            prepared.view.folder.display(),
            root
        ),
    );
    let organisation_folder = organisation.parent().filter(|folder| folder.is_dir());
    let plan = view::Plan {
        view: &prepared.view.folder,
        checkout: Path::new(root),
        binds: prepared.binds.clone(),
        organisation: organisation_folder,
        home: machine.home,
        new_session: view::new_session(),
        words: &filled,
    };
    // The `wb` that waits is the watchdog (#267): the time of the session is counted from here.
    let mut watch = watchdog::Watchdog::new(limits);
    let (proxy, net) = match net {
        Some((proxy, net)) => (Some(proxy), Some(net)),
        None => (None, None),
    };
    let ran = view::run_reaching(
        machine.sandbox,
        &plan,
        layout,
        Some(&prepared.out),
        net.as_ref(),
        Some(&mut watch),
        name,
        err,
    );
    // The proxy ends with the session (#195), before anything is taken back, and its refusals are said once.
    // What it refused goes into the end of the session too (#680).
    let refused_by_proxy = proxy.map(reach::Proxy::finish).unwrap_or_default();
    let refused_file = lines.file("refused").filter(|file| file.is_file());
    if refused_by_proxy.count > 0 && refusal::terse() {
        // The hosts are in the signed end (#680), which `wb log` says (WB-CMD-408); a change with no plan has no end.
        let see = match (&job, &refused_file) {
            (Some(issue), _) => format!("see wb log {}", plan::typed(root, issue)),
            (None, Some(file)) => format!("see {}", file.display()),
            (None, None) => "the lines of this start were not written, so they are not named".to_string(),
        };
        let _ = writeln!(
            err,
            "{}: the proxy refused {}; {}",
            name,
            crate::ends::connections(refused_by_proxy.count),
            see
        );
    } else if refused_by_proxy.count > 0 {
        let count = refused_by_proxy.count;
        let named = match &refused_file {
            Some(file) => format!("each is named in {}", file.display()),
            None => "the lines of this start were not written, so they are not named".to_string(),
        };
        let _ = writeln!(
            err,
            "{}: the proxy refused {} {} that the session asked for, as reach of the runner '{}' does not let {} through; {}",
            name,
            count,
            if count == 1 { "connection" } else { "connections" },
            runner,
            if count == 1 { "it" } else { "them" },
            named
        );
    }
    let status = match ran {
        Ok(status) => status,
        Err(why) => {
            push::remove_out(&prepared.out);
            let message = refusal::limit_text(&why);
            let code = refusal::say(err, name, &message);
            let back = view::Back {
                failed: Some(why),
                ..Default::default()
            };
            let kept = view::tidy(name, &prepared.view, &back, view::TAKE_BACK, err);
            lines.write("back", &back.text(kept.as_deref()), err);
            lines.close(
                None,
                sessions::Outcome::Refused {
                    check: "start",
                    status: code,
                    message,
                },
                err,
            );
            say_refused(&refused_by_proxy, err);
            say_unrecorded(name, &refused_by_proxy, job.is_some(), refused_file.as_deref(), err);
            return code;
        }
    };
    let seconds = began.elapsed().as_secs();
    // The signals that came to `wb` while the session ran, and whether `wb stop` asked for its termination (#415): how
    // the session ended is read from them when its end is written.
    let seen = held.seen();
    let stopped = lines.file("stop").is_some_and(|file| file.is_file());
    // Whether the session itself ended by a signal: only then does a signal that came to `wb` count (note 2 of the second
    // look at #635).
    let by_signal = {
        use std::os::unix::process::ExitStatusExt;
        status.signal().is_some()
    };
    if !status.success() {
        refusal::answer();
    }
    // not a refusal: a session that did not end with 0 is an answer, marked above, and it is said below.
    let mut code = if status.success() { 0 } else { 1 };
    if code != 0 {
        let _ = writeln!(err, "{}: the session did not end with 0", name);
    }
    // A session ended at `max_minutes` (#267) ends `wb` with 1 however it ended: the limit was said when it was met. It
    // did not end well, so nothing that waits on a good end follows from it.
    let limit = watch.ended().then_some("max_minutes");
    if limit.is_some() {
        // not a refusal: the limit is said by `view::run_watched` as a limit, when it is met.
        code = 1;
    }
    let ended_well = status.success() && limit.is_none();
    // What the session wrote for `wb` (#151), read before its folder goes, and before the take-back: the fixer's answers
    // are part of the check of its round.
    let description = push::read_description(&prepared.out);
    let mut written = brought::read_written(&prepared.out);
    // The fixer's commits are checked before any is put on the branch (#406, the review of #438): where the round does
    // not hold, none comes back, the view is kept, and the next start is stopped by it.
    let on_of_round = value_of(&handed.values, "plan")
        .or(value_of(&handed.values, "change"))
        .unwrap_or_default()
        .to_string();
    let answers_of_round: Option<String> = written.change_comment.as_ref().ok().and_then(|text| text.clone());
    let fixer_vet = fixer_vet(
        root,
        &on_of_round,
        job.as_deref(),
        value_of(&handed.values, "round").unwrap_or("1"),
        &of_round,
        answers_of_round.as_deref(),
        false,
    );
    let vet: Option<&view::Vet> = if role == "fixer" { Some(&fixer_vet) } else { None };
    // What the session committed in its view comes back onto the branch, as far as it keeps to what may come back.
    let allowed = allowed_of(role, handed.file.as_ref(), words.get("plan"));
    let list = lines.file("back");
    let mut back = view::take_back(
        name,
        root,
        &prepared.view,
        prepared.at.as_deref(),
        &allowed,
        &prepared.build_files,
        &freeze,
        list.as_deref(),
        vet,
        err,
    );
    // The planner's plan's file goes on the plan's ref after its stamp (#404), and is pushed with it; nothing goes on the
    // branch. Its questions are read from these bytes. It is written before the view is tidied: where it cannot be
    // written (signing, a push refused, origin out of reach), the view is kept and named, as work not taken back keeps
    // it, so that the take-back writes it later and nothing of the file is lost (the review of #548).
    let mut planned: Option<Vec<u8>> = None;
    if let (true, Some(issue), Some(signing), Some(_)) = (role == "planner", &job, &signing, &stamp_commit) {
        match plan_file_on_ref(
            name,
            root,
            issue,
            prepared.view.branch_name(),
            back.file.as_deref(),
            signing,
            err,
        ) {
            Ok(written) => {
                back.file_written = back.file.is_some() && written.is_some();
                planned = written;
            }
            Err(why) => {
                refusal::limit(err, name, format_args!("{}", why));
                // not a refusal: the limit is said just above, after the session; the code says it too.
                code = 1;
                if back.file.is_some() && back.failed.is_none() {
                    back.failed = Some(why);
                }
            }
        }
    }
    // The planner round makes the plan's branch where it is not there (the review of #548), as the round made it before
    // #404 with its commit, so that the roles after it find it: at the commit the round was started from, said first.
    // Nothing is committed on it, and nothing of it is pushed.
    if role == "planner" {
        if let Err(why) = make_branch(name, root, &prepared.view, err) {
            refusal::limit(err, name, format_args!("{}", why));
            // not a refusal: the limit is said just above, after the session; the code says it too.
            code = 1;
        }
    }
    let kept = view::tidy(name, &prepared.view, &back, view::TAKE_BACK, err);
    let kept_view = kept.is_some();
    lines.write("back", &back.text(kept.as_deref()), err);
    // Where the view is kept, the session's description is kept beside it, in the start's folder (#657), as the
    // session's folder goes (WB-PUSH-195): `wb clean` says it when it brings the work in, for the command that opens
    // the change (#658). It is the text `push::read_description` gave.
    if let (true, Ok(Some(text))) = (kept_view, &description) {
        lines.write("description", text, err);
    }
    if back.refused_any() {
        // not a refusal: what was refused at the take-back is said by `view::take_back` as a limit.
        code = 1;
    }
    push::remove_out(&prepared.out);
    // The fixer's round is checked in code (#406): every commit a fixup of a finding of its round, every finding answered
    // by a fixup or a reason, and no fixup on a test its finding does not name. Where it does not hold, nothing is pushed
    // and the answers are not posted; a fixup's file beyond its finding is named in the answers.
    let mut refused_round: Option<String> = None;
    if role == "fixer" && !back.refused_any() {
        match fixer_round(root, &on_of_round, job.as_deref(), &of_round, &written, &back) {
            Ok(beyond) if beyond.is_empty() => {}
            Ok(beyond) => {
                for line in &beyond {
                    let _ = writeln!(err, "{}: {}, which its finding does not name", name, line);
                }
                let named: String = beyond.iter().map(|line| format!("{}\n", line)).collect();
                written.change_comment = match written.change_comment {
                    Ok(Some(text)) => Ok(Some(format!("{}\n\n{}", text.trim_end(), named))),
                    Ok(None) => Ok(Some(named)),
                    Err(why) => Err(why),
                };
            }
            Err(why) => {
                refusal::limit(
                    err,
                    name,
                    format_args!(
                        "the fixer's round {} is refused: {}. Nothing is pushed, and its answers are not posted",
                        value_of(&handed.values, "round").unwrap_or("1"),
                        why
                    ),
                );
                // not a refusal: the limit is said just above, after the session; the code says it too.
                code = 1;
                refused_round = Some(format!("the fixer's round was refused: {}", why));
            }
        }
    }
    // Where a later commit was refused and the ones before it were taken (the second look at #438), the files of those
    // beyond their finding are said, and recorded on the plan's ref, as at the end of a round that holds.
    if role == "fixer" && back.refused_any() && !back.taken.is_empty() {
        if let Err(why) = name_beyond(
            name,
            root,
            &on_of_round,
            job.as_deref(),
            value_of(&handed.values, "round").unwrap_or("1"),
            &of_round,
            &back,
            words.unattended,
            err,
        ) {
            refusal::limit(err, name, format_args!("{}", why));
            // not a refusal: the limit is said just above, after the session; the code says it too.
            code = 1;
        }
    }
    // How to look at what was taken (#159): the commits keep who wrote them, the tests, the checks.
    for (commit, _) in &back.taken {
        refusal::inform(
            err,
            format_args!(
                "{}: to see what the commit changes, run:\n  git show --stat {}",
                name, commit
            ),
        );
    }
    // A session that ended with 0 and committed nothing (#398), said on one line: where it had no network, that may be why.
    // Not where it left something for `wb` to post: a reviewer sends its findings, and a fixer its answers, that way, not as a commit.
    let left_nothing = written.is_none() && matches!(description, Ok(None));
    if ended_well
        && left_nothing
        && back.taken.is_empty()
        && back.file.is_none()
        && back.refused.is_none()
        && back.after.is_empty()
        && back.failed.is_none()
    {
        let network = if chosen.reach.is_empty() {
            ", and the session reached no network"
        } else {
            ""
        };
        refusal::inform(err, format_args!("{}: the {} committed nothing{}", name, role, network));
    }
    // The push and the change (#151, #658): `wb` runs neither, and says the commands a person runs.
    push::after(
        &push::Ended {
            name,
            role,
            root,
            branch: prepared.view.branch_name(),
            back: &back,
        },
        err,
    );
    // The description the coder wrote, for the command that opens the change (#658): its folder goes with the session.
    if role == "coder" {
        push::say_description(name, &description, !back.taken.is_empty(), err);
    }
    // Where the questions of the plan's file are not written, the next step is the one the limit names: no hint (#299).
    let mut asked = true;
    // Where their commit is left for the person to push by hand, nothing goes on the ref after it, the end neither (#415).
    let mut by_hand: Option<String> = None;
    {
        // The planner posts nothing (#295): its new questions, written in full in the plan's file, are posted here.
        // They are read from the file the session wrote, as it went on the plan's ref (#404), not from the working tree.
        // They are written as a commit on the plan's ref after the stamp, and nothing is posted (#238, #659).
        if let (true, Some(issue), Some(bytes), Some(signing)) = (
            role == "planner",
            value_of(&handed.values, "plan"),
            planned.as_deref(),
            signing.as_ref(),
        ) {
            if let Err(not) = brought::post_questions_verbose(name, root, issue, bytes, signing, words.verbose, err) {
                refusal::limit(
                    err,
                    name,
                    format_args!("the questions of the plan's file are not written: {}", not.why),
                );
                // not a refusal: the limit is said just above, after the session; the code says it too.
                code = 1;
                asked = false;
                by_hand = not.by_hand;
            }
        }
    }
    // What the session wrote for `wb` to post (#153): its questions, the reviewer's findings or the fixer's answers, and
    // what only a person can settle. After the commits are taken back and the push.
    let posted = brought::post_written(
        &brought::Ended {
            name,
            root,
            session: session_of(),
            round: value_of(&handed.values, "round"),
            ended_well,
            held: match refused_round.clone() {
                Some(why) => brought::FixHeld {
                    whole: Some(why),
                    copy: None,
                },
                None => fix_held_back(&back, value_of(&handed.values, "plan")),
            },
            signing: signing.as_ref(),
            verbose: words.verbose,
        },
        written,
        err,
    );
    if posted.code != 0 {
        // not a refusal: what could not be posted is said by `brought::post_written` as a limit.
        code = 1;
    }
    // A role's own questions left to push by hand, as the planner's above.
    by_hand = by_hand.or(posted.by_hand);
    // Its commit is kept with the lines of the start (#751), so that a later take-back writes no end over it either.
    if let Some(commit) = &by_hand {
        lines.write(sessions::QUESTIONS_BY_HAND, &format!("{}\n", commit), err);
    }
    // The end of the session (#366, #415): how it ended, and the branch and the head the take-back left it at, the last
    // commit taken back or the head it found, as a signed commit on the plan's ref. It names the commits taken back, how long the session ran and what the proxy refused (#680). Written last, after the session's questions and answers, so that its word agrees with
    // the status `wb start` ends with (WB-BUILD-245).
    // Where the take-back kept the view, what the session did is not all on the branch yet, and a record of its head would
    // be wrong: the end names no branch and no head.
    // Where the questions commit is left to be pushed by hand, an end written over it would make that push no
    // fast-forward: none is written, and the session is unknown, never done.
    if let (Some(_), Some(_), true) = (&job, &stamp_commit, by_hand.is_some()) {
        let _ = writeln!(
            err,
            "{}: the end of the session is not recorded, so that the questions commit can still be pushed by hand as said above, and the session is unknown, never done",
            name
        );
    }
    if let (Some(issue), Some(signing), Some(stamp), None) = (&job, &signing, &stamp_commit, &by_hand) {
        // The commits taken back, oldest first, as they are on the branch (#680): the end names them, as no note does.
        let taken: Vec<String> = back.taken.iter().map(|(commit, _)| commit.clone()).collect();
        let place = if kept_view {
            refusal::detail(
                err,
                format_args!(
                    "{}: the view is kept, so the end of the session names no branch and no head",
                    name
                ),
            );
            String::new()
        } else {
            let head = back
                .taken
                .last()
                .map(|(commit, _)| commit.clone())
                .or_else(|| prepared.at.clone())
                .unwrap_or_else(|| prepared.view.head.clone());
            format!("branch: {}\nhead: {}\n", prepared.view.branch_name(), head)
        };
        let message = format!(
            "{}{}\n{}{}end: {}\n{}",
            stamps::END,
            stamp,
            stamps::header(root, issue),
            place,
            crate::ends::word(seen.terminated, seen.any, stopped, by_signal, code),
            crate::ends::lines(
                &taken,
                seconds,
                refused_by_proxy.count,
                &refused_by_proxy
                    .places
                    .iter()
                    .map(|(place, _)| issue::shown(place))
                    .collect::<Vec<_>>()
            )
        );
        if let Err(why) = stamps::write(name, root, issue, &message, &stamps::Held::End, signing, err) {
            refusal::limit(
                err,
                name,
                format_args!("the end of the session is not recorded: {}", why),
            );
            // not a refusal: the limit is said just above, after the session; the code says it too.
            code = 1;
        }
    }
    // Each commit of the round on the plan's ref, in one line (WB-CMD-409): only those that are on it.
    let wrote = stamps::take_wrote();
    if let Some(said) = stamps::wrote_said(&wrote) {
        refusal::inform(err, format_args!("{}: {}", name, said));
    }
    if !wrote.iter().any(stamps::Wrote::is_end) {
        say_unrecorded(name, &refused_by_proxy, job.is_some(), refused_file.as_deref(), err);
    }
    // The next step, where the planner's file came back onto the plan's ref (#299), and only where the start ends with 0:
    // after a limit, the next step is the one the limit names (the review of 555e031).
    if let (0, true, Some(issue), Some(bytes)) = (code, asked, &job, planned.as_deref()) {
        planner_hint(root, issue, bytes, true, err);
    }
    lines.close(None, sessions::Outcome::Ended { status, seconds, limit }, err);
    say_refused(&refused_by_proxy, err);
    code
}

/// The hosts the proxy of the session refused (#708), each with how many times, one to a line under a heading, as `git
/// status` lists: the last lines `wb start -v` says. Nothing where it refused none, and nothing without `-v`: the line
/// after the session says where they are (WB-CMD-407).
fn say_refused(refused: &reach::Refused, err: &mut dyn Write) {
    if refused.places.is_empty() || refusal::terse() {
        return;
    }
    let _ = writeln!(err, "Hosts the proxy refused:");
    for (place, times) in &refused.places {
        let _ = writeln!(
            err,
            "\t{} ({} {})",
            issue::shown(place),
            times,
            if *times == 1 { "time" } else { "times" }
        );
    }
}

/// Where the end of a session of a plan was not written, `wb log` does not know the hosts the proxy refused: the file of
/// the start that names them is said. Nothing with `-v`, which named it and them.
fn say_unrecorded(name: &str, refused: &reach::Refused, plan: bool, file: Option<&Path>, err: &mut dyn Write) {
    if let (true, true, Some(file)) = (plan && refused.count > 0, refusal::terse(), file) {
        let _ = writeln!(
            err,
            "{}: the session has no end for wb log to read: the hosts the proxy refused are in {}",
            name,
            file.display()
        );
    }
}

/// Makes the branch of the view `view` of a planner round where it is not there (the review of #548): at the commit
/// the view was made from, the round's base, and says so: in one line once it is made, or with `-v` first. Nothing is committed on it, and nothing of it is
/// pushed. A branch that is there is left as it is.
fn make_branch(name: &str, root: &str, view: &view::View, err: &mut dyn Write) -> Result<(), String> {
    let there = signers::git(
        root,
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", view.branch)],
        None,
    )
    .is_ok();
    if there {
        return Ok(());
    }
    refusal::detail(
        err,
        format_args!(
            "{}: the plan's branch {} is not there, so it is made at {}, the commit the round was started from; nothing is committed on it, and nothing of it is pushed",
            name,
            view.branch_name(),
            view::short(&view.head)
        ),
    );
    let zero = "0".repeat(view.head.len());
    signers::git(
        root,
        &["update-ref", "-m", "wb: planner round", &view.branch, &view.head, &zero],
        None,
    )
    .map(|_| {
        if refusal::terse() {
            let at = view.head.get(..12).unwrap_or(&view.head);
            refusal::inform(
                err,
                format_args!("{}: made the branch {} at {}", name, view.branch_name(), at),
            );
        }
    })
    .map_err(|why| {
        format!(
            "the plan's branch {} could not be made at {}: {}. Make it with `git branch {} {}`",
            view.branch_name(),
            view.head,
            why,
            view.branch_name(),
            view.head
        )
    })
}

/// Writes the plan's file of a planner round on the plan's ref of `issue` (#404): `written`, the file the session's
/// last commit that came back holds, as one signed commit `[file] <plan>` after the stamp, pushed with no force. Where
/// the ref holds no file yet and the plan's branch `branch` does, as a planner before #404 left it, the branch's file
/// is read once and written on the ref, unless the session wrote its own, and that is said; nothing is taken off the
/// branch. A file that is the ref's already is not written again. The bytes written, or none.
pub(crate) fn plan_file_on_ref(
    name: &str,
    root: &str,
    issue: &str,
    branch: &str,
    written: Option<&[u8]>,
    signing: &stamps::Signing,
    err: &mut dyn Write,
) -> Result<Option<Vec<u8>>, String> {
    let now = issue::on_ref(root, issue)?.map(|(_, bytes)| bytes);
    let path = issue_file_of(issue);
    // The size is checked before the branch's file is read (the review of #548): one larger than 1 MiB is not read.
    let before = match now {
        Some(_) => None,
        None => issue::blob_within(root, &format!("refs/heads/{}:{}", branch, path))
            .ok()
            .flatten(),
    };
    let Some(bytes) = written.map(<[u8]>::to_vec).or_else(|| before.clone()) else {
        return Ok(None);
    };
    if now.as_deref() == Some(bytes.as_slice()) {
        return Ok(None);
    }
    let message = stamps::thread_message(root, issue, &format!("{}{}\n", stamps::FILE, issue))
        .map_err(|why| format!("the plan's file is not written on {}: {}", stamps::full(issue), why))?;
    let held = stamps::Held::File {
        bytes: &bytes,
        edit: false,
    };
    stamps::write(name, root, issue, &message, &held, signing, err)
        .map_err(|why| format!("the plan's file is not written on {}: {}", stamps::full(issue), why))?;
    if before.is_some() {
        let _ = writeln!(
            err,
            "{}: the plan's file of {} is now on {}; {} on {} is no longer read, and may be removed",
            name,
            issue,
            stamps::full(issue),
            path,
            branch
        );
    }
    Ok(Some(bytes))
}

/// The next step after the plan's file of a planner round of `issue`, `bytes`, came back onto the plan's ref (#299,
/// WB-CMD-421): hint lines in git's form, as `wb status` has them (WB-STATUS-106), naming no checkout, and the plan by
/// its name, or by its short hash where it has none or shares it. With questions
/// in the file, answer them and plan again, where `asked` says their questions commit was written; with none, accept the
/// plan. None where `status_hints: false` is in `watchbill.yml` (#284), or a value of it is refused, or the file cannot
/// be read; none with `-q` (#285).
pub(crate) fn planner_hint(root: &str, issue: &str, bytes: &[u8], asked: bool, err: &mut dyn Write) {
    if refusal::quiet() || !crate::status::hints_on(root).unwrap_or(false) {
        return;
    }
    let Ok(questions) = brought::questions_written(issue, bytes) else {
        return;
    };
    let hint = if questions.is_empty() {
        format!("  (use \"wb accept {}\" to accept the plan)", plan::typed(root, issue))
    } else if !asked {
        return;
    } else {
        let word = plan::typed(root, issue);
        format!(
            "  (use \"wb answer {}\" to answer them, then \"wb start planner {}\" to plan again)",
            word, word
        )
    };
    refusal::inform(err, format_args!("{}", hint));
}

/// The paths that the commits of the tester's sessions on the plan's ref changed, each with the first of those commits
/// that changed it (WB-VIEW-232, WB-VIEW-245): the commits are those the signed ends of the tester's sessions name in their
/// lines `taken back:`, never a note or a subject. Each must be on the branch at `started`, the commit the session of the
/// build or the fix starts from. The paths are what `git diff --name-only` prints for each commit.
///
/// Where they cannot be told (WB-VIEW-246) the error says why: a session of the tester with no end that counts, an end
/// that names no branch and no head (the view was kept, so what it held may be taken back later), an end from before the
/// lines `taken back:` and `seconds:` (an end `brought` has no `seconds:`, WB-BUILD-466), or a commit that is not on the branch.
pub(crate) fn tester_paths(root: &str, plan: &str, started: &str) -> Result<Vec<(String, String)>, String> {
    let ledger = crate::stamps::read(root, plan)?;
    let mut found: Vec<(String, String)> = Vec::new();
    for entry in crate::findings::kept_stamps(&ledger) {
        let tester = crate::starter::role_and_round("[stamp] ", &entry.first).is_some_and(|(role, _)| role == "tester");
        if !tester {
            continue;
        }
        let session = format!("the session of the tester {}", crate::stamps::short_hash(&entry.commit));
        let Some(end) = crate::ends::end_entry(&ledger, &entry.commit) else {
            return Err(format!(
                "{} has no end that counts on the plan's ref, so the tester's commits are not known",
                session
            ));
        };
        let line = |key: &str| {
            end.message
                .lines()
                .find_map(|line| line.strip_prefix(key))
                .is_some_and(|value| !value.is_empty())
        };
        let said = crate::ends::said_of(&end.message);
        // How long a round ran that a take-back ended is not known: `brought` alone has no line `seconds:` (#751).
        let timed = said.seconds.is_some() || said.word == crate::ends::BROUGHT;
        if !line("branch: ") || !line("head: ") || said.word == crate::ends::UNKNOWN || !timed {
            return Err(format!(
                "the end of {} names no branch and head, or no way it ended, or is from before the lines `taken back:`, so the tester's commits are not known",
                session
            ));
        }
        for commit in said.taken {
            let on_the_branch =
                crate::signers::git(root, &["merge-base", "--is-ancestor", &commit, started], None).is_ok();
            if !on_the_branch {
                return Err(format!(
                    "the end of {} names the commit {}, which is not on the plan's branch, so the tester's commits are not known",
                    session,
                    crate::stamps::short_hash(&commit)
                ));
            }
            let parent = format!("{}^1", commit);
            let has_parent = crate::signers::git(root, &["rev-parse", "--verify", "-q", &parent], None).is_ok();
            let printed = if has_parent {
                crate::signers::git(
                    root,
                    &["diff", "--name-only", "-z", "--no-renames", &parent, &commit],
                    None,
                )?
            } else {
                crate::findings::files_of(root, &commit)?.join("\0").into_bytes()
            };
            for path in printed.split(|byte| *byte == 0).filter(|path| !path.is_empty()) {
                let path = String::from_utf8_lossy(path).to_string();
                if !found.iter().any(|(held, _)| *held == path) {
                    found.push((path, commit.clone()));
                }
            }
        }
    }
    Ok(found)
}
