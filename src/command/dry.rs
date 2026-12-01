//! `wb start <role> <plan> -n`: every reason a start is refused, said in one run, and nothing written (#367).

use super::handout::{hand_out, issue_file_of, local_of, model_of, now, outside_the_sandbox, stamp_of, view_hash};
use super::prepared::resolve_binds;
use super::start::{refusal_in, Machine};
use super::words::Words;
use crate::confidentiality;
use crate::init;
use crate::issue;
use crate::kept;
use crate::prompt;
use crate::refusal;
use crate::stamps;
use crate::starter;
use crate::view;
use crate::watchdog;
use std::io::Write;
use std::path::Path;

/// What a dry run is told by `run_start`: the words, the runner, and what the start worked out of them.
pub(crate) struct Dry<'a> {
    pub(crate) name: &'a str,
    pub(crate) role: &'a str,
    pub(crate) words: &'a Words,
    pub(crate) runner: &'a str,
    pub(crate) folder: Option<&'a Path>,
    pub(crate) machine: &'a Machine<'a>,
    /// The pattern and the value that post the stamp, as `run_start` worked them out.
    pub(crate) post: &'a str,
    pub(crate) on: &'a str,
}

/// The lines of the answer, in the order of the checks, and how many of them block.
#[derive(Default)]
struct Report {
    lines: Vec<String>,
    blocked: usize,
}

impl Report {
    /// A check that does not hold: `message` is a limit or a guard, as a start would say it.
    fn block(&mut self, message: String) {
        self.blocked += 1;
        // One line to a reason, so that a script can read them: the lines of a long refusal are joined.
        let one: Vec<&str> = message.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
        self.lines.push(format!("blocked: {}", one.join(" ")));
    }

    fn limit(&mut self, why: impl std::fmt::Display) {
        self.block(refusal::limit_text(why));
    }

    /// A check that is not made, for it asks the network or writes.
    fn skip(&mut self, why: &str) {
        self.lines.push(format!("not checked: {}", why));
    }
}

/// Every check of `run_start`, in its order, and none ends the run. Writes nothing on disk: no line of a start, no view,
/// no stamp, no post, no branch, and no program of the project's is run that asks the network. Ends with 1 where one
/// check blocks, and 0 where none does.
pub(crate) fn dry_start(dry: &Dry, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let Dry {
        name,
        role,
        words,
        runner,
        folder,
        machine,
        post,
        on,
    } = *dry;
    let (organisation, terminal, state) = (machine.organisation, machine.terminal, machine.state);
    let mut report = Report::default();
    let job = words.get("plan").map(str::to_string);
    // 1. Everything `wb prompt` checks. What is said of it other than the refusal is not said here.
    let mut said = Vec::new();
    let handed = hand_out(name, words, folder, organisation, true, &mut said);
    let (handed, root) = match handed {
        Ok(handed) => {
            let root = handed.root.clone();
            (Some(handed), root)
        }
        Err(2) => {
            let _ = err.write_all(&said);
            return 2;
        }
        Err(_) => {
            report.block(refusal_in(name, &said));
            let found = match folder {
                None => init::repository_root(None),
                Some(folder) => init::repository_root_of(folder),
            };
            match found {
                Ok(Some(root)) => (None, root),
                _ => {
                    let _ = err.write_all(&said);
                    return 2;
                }
            }
        }
    };
    // The plan's file, for what a start reads from it where the acceptance does not hold: its paths and its `changes`.
    let file_read = match (&handed, &job) {
        (None, Some(plan)) if issue::is_name(plan) && issue::ROLES.contains(&role) => {
            issue::read(Path::new(&root).join(issue_file_of(plan))).ok()
        }
        _ => None,
    };
    // The local changes the view would miss (#172).
    let local = match &handed {
        Some(handed) => local_of(role, handed, &root),
        None => match (&file_read, &job) {
            (Some(file), _) => Some(view::local_changes(&root, file, role)),
            (None, Some(plan)) if role == "planner" => {
                Some(view::local_changes_whole(&root, Some(&issue_file_of(plan))))
            }
            _ => None,
        },
    };
    let ignored = match &local {
        Some(Ok(found)) if words.ignore_local && !found.is_empty() && found.iter().all(|local| !local.changes) => {
            Some(found.len())
        }
        _ => None,
    };
    let kept_views = match (&job, state) {
        (Some(issue), Some(state)) if !words.ignore_kept => kept::scan(&root, state, issue),
        _ => Vec::new(),
    };
    let kept_ignored = match (&job, state) {
        (Some(issue), Some(state)) if words.ignore_kept => {
            Some(kept::count(&root, state, issue)).filter(|count| *count > 0)
        }
        _ => None,
    };
    // 1a. The key that signs the stamp, and the plan's ref as `wb` writes it.
    if let Some(issue) = &job {
        match stamps::ready(&root) {
            Ok(_) => {}
            Err(why) => report.limit(format!("{}. Nothing is written, and no session is started", why)),
        }
        match stamps::not_as_written(&root, issue) {
            Ok(None) => {}
            Ok(Some(why)) | Err(why) => report.limit(format!("{}. Nothing is written, and no session is started", why)),
        }
    }
    // 1b. A view kept with work not taken back (#222).
    if let (Some(issue), false) = (&job, kept_views.is_empty()) {
        report.block(refusal::guard_text("--ignore-kept", kept::refusal(issue, &kept_views)));
    }
    // 1b'. A new line after a checkout (#366): a start would make its branch and stop. Nothing is made here.
    let stamped = handed.as_ref().and_then(|handed| {
        handed
            .values
            .iter()
            .find(|(given, _)| *given == "branch")
            .map(|(_, value)| value.clone())
    });
    let mut on_the_line = false;
    if let (Some(issue), Some(stamped)) = (&job, &stamped) {
        let line = stamps::read(&root, issue).and_then(|ledger| crate::checkout::next_line(&root, issue, &ledger));
        match line {
            Ok(Some(crate::checkout::Line {
                branch,
                from: Some(from),
                made: false,
            })) if branch == *stamped => {
                on_the_line = true;
                report.limit(format!(
                    "the first start after a checkout makes the branch {0} at {1}, where the session {2} left {3}, and stops: check out {0}, and start again",
                    issue::shown(&branch),
                    from.head,
                    stamps::short_hash(&from.session),
                    issue::shown(&from.branch)
                ));
            }
            Ok(Some(line)) if line.branch != *stamped => {
                on_the_line = true;
                report.limit(format!(
                    "after a checkout, the next start of plan {} goes on {}, not on {}: a session on {} would run on what the checkout took back. Give no --branch, or --branch {}",
                    issue::shown(issue),
                    issue::shown(&line.branch),
                    issue::shown(stamped),
                    issue::shown(stamped),
                    issue::shown(&line.branch)
                ));
            }
            Ok(_) => {}
            Err(why) => {
                on_the_line = true;
                report.limit(why);
            }
        }
    }
    // 1c. The branch checked out (#296, #298).
    if let (Some(stamped), false) = (&stamped, on_the_line) {
        match view::on_branch(&root, stamped) {
            view::OnBranch::Fine => {}
            view::OnBranch::Limit(why) => report.limit(why),
            view::OnBranch::Guard(_) if words.ignore_branch => {}
            view::OnBranch::Guard(why) => report.block(refusal::guard_text("--ignore-branch", why)),
        }
    }
    // 2. The rule table: the fixer follows the reviewer. Where the comments of a change are read by a program of the
    // project's, it is not run.
    if role == "fixer" {
        let held = match (handed.as_ref().and_then(|handed| handed.stamps.clone()), &job) {
            (Some(stamps), _) => Some(stamps),
            (None, Some(issue)) => match stamps::read(&root, issue) {
                Ok(ledger) => Some(ledger.as_stamps()),
                Err(why) => {
                    report.limit(why);
                    None
                }
            },
            (None, None) => {
                if handed.is_some() {
                    let key = if words.alone() {
                        "change_comments"
                    } else {
                        "issue_comments"
                    };
                    report.skip(&format!(
                        "that a review came before the fixer is read by `{}` of watchbill.yml, which asks the network, and a dry run asks it of nothing",
                        key
                    ));
                }
                None
            }
        };
        if let Some(stamps) = held {
            if stamps.count("reviewer") == 0 {
                report.limit(starter::no_review(&stamps.on, &stamps.key));
            }
        }
    }
    // The limits of the session (#267).
    if let Err(why) = watchdog::limits_for(&root, role) {
        report.limit(why);
    }
    // 3. The class: no classed code is worked on here before #65.
    if role != "planner" {
        let changes: Option<Vec<String>> = match (&handed, &file_read) {
            (Some(handed), _) => handed.file.as_ref().map(|file| file.issue.changes.clone()),
            (None, Some(file)) => Some(file.changes.clone()),
            (None, None) => None,
        };
        if handed.is_some() || file_read.is_some() {
            if let Err(why) = starter::class(&root, changes.as_deref()) {
                report.limit(why);
            }
        }
    }
    // 4. The runner's `start`, filled.
    let mut sandbox_binds: Option<Vec<(std::path::PathBuf, bool)>> = None;
    let mut program: Option<String> = None;
    match confidentiality::read(organisation) {
        Err(why) => report.limit(why),
        Ok(found) => match found.runners.iter().find(|one| one.name == runner) {
            None => {
                let names: Vec<&str> = found.runners.iter().map(|one| one.name.as_str()).collect();
                report.limit(format!(
                    "the organisation's file {} names no runner '{}'. Its runners are: {}.",
                    organisation.display(),
                    runner.escape_debug(),
                    names.join(", ")
                ));
            }
            Some(chosen) => {
                match &chosen.start {
                    None => report.limit(format!(
                        "the runner '{}' has no `start` in the organisation's file {}, so wb starts no session on it. Use --prompt, and start the session by hand.",
                        runner,
                        organisation.display()
                    )),
                    Some(start) => {
                        let model = if role == "planner" && handed.is_none() {
                            None
                        } else {
                            match model_of(role, handed.as_ref().and_then(|handed| handed.cleared.as_ref())) {
                                Ok(model) => Some(model),
                                Err(why) => {
                                    report.limit(why);
                                    None
                                }
                            }
                        };
                        let text = handed.as_ref().map(|handed| handed.found.text.as_str()).unwrap_or_default();
                        let (model_name, effort) = model
                            .as_ref()
                            .map(|model| (model.model.as_str(), model.effort.as_str()))
                            .unwrap_or(("", ""));
                        let filled = starter::fill(start, model_name, effort, text);
                        if let Some((index, _)) = filled
                            .iter()
                            .enumerate()
                            .find(|(_, word)| word.len() + 1 > starter::LONGEST_WORD)
                        {
                            report.limit(format!(
                                "word {} of the runner's `start` is {} bytes once filled, and a program is handed no word of 128 KiB or more. Use --prompt, and hand the prompt to the session another way.",
                                index,
                                filled[index].len()
                            ));
                        }
                        if let Some(first) = filled.first().filter(|first| first.starts_with('/')) {
                            if !Path::new(first).is_file() {
                                report.limit(format!(
                                    "the runner's program {} is not there, so no session can be started with it. Install it, or change `start` of the runner '{}' in the organisation's file {}",
                                    first.escape_debug(),
                                    runner,
                                    organisation.display()
                                ));
                            }
                        }
                        program = filled.first().cloned();
                    }
                }
                if let Some(why) = chosen.no_reach(organisation) {
                    report.limit(why);
                }
                match resolve_binds(&root, &chosen.binds, machine) {
                    Ok(binds) => sandbox_binds = Some(binds),
                    Err(why) => report.limit(why),
                }
            }
        },
    }
    // 5. A terminal.
    if !terminal {
        report.limit("standard input or standard output is not a terminal, and no session is started out of a person's sight before a session sees only its files (#65). Use --prompt.");
    }
    // 6. The CI (#127) is read by a program of the project's that asks the network: it is not run.
    if role == "reviewer" {
        match prompt::pattern_of(&root, "change_checks") {
            Err(why) => report.limit(why),
            Ok(None) => {}
            Ok(Some(_)) => {
                let change = handed.as_ref().and_then(|handed| {
                    handed
                        .values
                        .iter()
                        .find(|(given, _)| *given == "change")
                        .map(|(_, value)| value.as_str())
                });
                if handed.is_some() && !change.is_some_and(prompt::is_plain_name) {
                    report.limit("the CI is read by `change_checks` of watchbill.yml for a change, and there is none. Give --change");
                } else {
                    report.skip(
                        "the CI of the change is read by `change_checks` of watchbill.yml, which asks the network, and a dry run asks it of nothing",
                    );
                }
            }
        }
    }
    // 7. The view (#126): a local change to a file of it (#172), then what a view needs before it is made.
    match &local {
        Some(Err(why)) => report.limit(format!("the local changes to the view could not be looked at: {}", why)),
        Some(Ok(found)) if !found.is_empty() && ignored.is_none() => {
            let message = view::local_message(found, words.ignore_local);
            report.block(if found.iter().any(|local| local.changes) {
                // A limit names no flag: the sentence that does is not said.
                let kept: Vec<&str> = message
                    .lines()
                    .filter(|line| !line.contains("--ignore-local"))
                    .collect();
                refusal::limit_text(format!(
                    "{}\nA local change under changes cannot be overridden: commit it or put it away",
                    kept.join("\n")
                ))
            } else {
                refusal::guard_text("--ignore-local", message)
            });
        }
        _ => {}
    }
    if state.is_none() {
        report.limit("neither XDG_STATE_HOME nor HOME names an absolute folder, and a view is made below the state folder of Watchbill");
    }
    if let Err(why) = view::works(machine.sandbox) {
        report.limit(why);
    }
    match starter::settings(&root) {
        Err(why) => report.limit(why),
        Ok(settings) => {
            if let Err(why) = issue::build_files_of(&settings) {
                report.limit(why);
            }
        }
    }
    if let (Some(program), Some(binds)) = (&program, &sandbox_binds) {
        if let Some(why) = outside_the_sandbox(program, binds) {
            report.limit(format!(
                "{}. Bind it in `binds` of the runner '{}' in the organisation's file {}",
                why,
                runner,
                organisation.display()
            ));
        }
    }
    // The stamp, and the pattern that posts it. Neither is written or run.
    if let Some(handed) = &handed {
        if !handed.values.iter().any(|(given, _)| *given == "round") {
            report.limit("no round was given or worked out. Give --round");
        } else if let Err(why) = stamp_of(role, handed, runner, ignored, kept_ignored, now()) {
            report.limit(why);
        }
        match prompt::pattern_of(&root, post) {
            Err(why) => report.limit(why),
            Ok(None) if job.is_none() => report.limit(format!(
                "watchbill.yml has no `{}`, so the stamp cannot be posted, and no session is started without it. Add the line (see the README), or use --prompt.",
                post
            )),
            Ok(_) => {}
        }
    }
    finish(role, &job, on, handed.as_ref(), runner, report, out)
}

/// Says the lines, and ends with 1 where a check blocks.
fn finish(
    role: &str,
    job: &Option<String>,
    on: &str,
    handed: Option<&super::handout::Handed>,
    runner: &str,
    report: Report,
    out: &mut dyn Write,
) -> i32 {
    if report.blocked > 0 {
        for line in &report.lines {
            let _ = writeln!(out, "{}", line);
        }
        refusal::answer();
        return 1;
    }
    let _ = match (job, on.is_empty()) {
        (Some(plan), _) => writeln!(out, "would start {} on {}", role, issue::shown(plan)),
        (None, false) => writeln!(out, "would start {} on change {}", role, issue::shown(on)),
        (None, true) => writeln!(out, "would start {}", role),
    };
    let _ = writeln!(out, "runner: {}", runner);
    let _ = writeln!(
        out,
        "view: {}",
        view_hash(role, handed.and_then(|handed| handed.file.as_ref()))
    );
    for line in &report.lines {
        let _ = writeln!(out, "{}", line);
    }
    0
}
