//! `wb start <role> <plan> -n`: every reason a start is refused, said in one run, and nothing written (#367).

use super::handout::{
    elsewhere_of, hand_out_in, issue_file_of, local_of, model_of, now, outside_the_sandbox, stamp_of, view_hash,
};
use super::prepared::resolve_binds;
use super::shared::value_of;
use super::start::{refusal_in, Machine};
use super::words::Words;
use crate::brought;
use crate::clean;
use crate::confidentiality;
use crate::init;
use crate::issue;
use crate::plan;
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
    /// The resources the session would take (#388), in the order of their names: a line each, after the runner.
    resources: Vec<String>,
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
    let handed = hand_out_in(name, words, folder, organisation, true, true, &mut said);
    let (handed, root) = match handed {
        Ok(handed) => {
            let root = handed.root.clone();
            // What a start works out by a pattern that asks the network is left: said, in the place of its check.
            for why in &handed.skipped {
                report.skip(why);
            }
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
    // Read from the plan's ref, where it lives (#404), never from the working tree.
    let file_read = match (&handed, &job) {
        (None, Some(plan)) if issue::is_name(plan) && issue::ROLES.contains(&role) => issue::on_ref(&root, plan)
            .ok()
            .flatten()
            .and_then(|(_, bytes)| issue::read_text(&issue::shown_on_ref(plan), &bytes).ok()),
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
        (Some(issue), Some(state)) if !words.ignore_kept => clean::scan(&root, state, issue),
        _ => Vec::new(),
    };
    let kept_ignored = match (&job, state) {
        (Some(issue), Some(state)) if words.ignore_kept => {
            Some(clean::count(&root, state, issue)).filter(|count| *count > 0)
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
        report.block(refusal::guard_text("--ignore-kept", clean::refusal(issue, &kept_views)));
    }
    // 1b'. A new line after a checkout (#366): a start would make its branch and go on (#299). Nothing is made here.
    let stamped = handed.as_ref().and_then(|handed| {
        handed
            .values
            .iter()
            .find(|(given, _)| *given == "branch")
            .map(|(_, value)| value.clone())
    });
    if let (Some(issue), Some(stamped)) = (&job, &stamped) {
        let line = stamps::read(&root, issue).and_then(|ledger| crate::checkout::next_line(&root, issue, &ledger));
        match line {
            Ok(Some(line)) if line.branch != *stamped => {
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
            Err(why) => report.limit(why),
        }
    }
    // 1b''. The branch the commits come back onto checked out in another worktree (#299, the review of #602).
    if let Some(why) = stamped.as_deref().and_then(|onto| elsewhere_of(&root, onto)) {
        report.limit(why);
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
                    // The pattern being there is no question of the network: a start refuses it as a limit.
                    match prompt::pattern_of(&root, key) {
                        Ok(Some(_)) => report.skip(&format!(
                            "that a review came before the fixer is read by `{}` of watchbill.yml, which asks the network, and a dry run asks it of nothing",
                            key
                        )),
                        Ok(None) => report.limit(format!(
                            "the fixer follows the reviewer (the rule table), and that is checked from the stamps that `{}` of watchbill.yml prints, and it has none. Add the line (see the README)",
                            key
                        )),
                        Err(why) => report.limit(why.to_string()),
                    }
                }
                None
            }
        };
        if let Some(stamps) = held {
            // The fixer's refusal, by the round `wb start` gives (`Stamps::round_of`), which `wb status` names its round
            // by too (#639). The order of the roles is not checked here: it is `next_role`, in `wb status` alone.
            if let Err(why) = stamps.round_of(role) {
                report.limit(why);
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
    let mut binds_of: Option<Vec<confidentiality::Bind>> = None;
    let mut has_reach = false;
    // The resources the session would take (#388), each named after the runner.
    let mut resources: Vec<String> = Vec::new();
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
                // A runner with no `reach` key is not set up for a session in a view (#398), said straight after its `start`.
                if let Some(why) = chosen.no_reach(organisation) {
                    report.limit(why);
                }
                has_reach = !chosen.reach.is_empty();
                let plan: Option<&[String]> = match (&handed, &file_read) {
                    (Some(handed), _) => handed.file.as_ref().map(|file| file.issue.resources.as_slice()),
                    (None, Some(file)) => Some(file.resources.as_slice()),
                    (None, None) => None,
                };
                match starter::resources(&root, role, organisation, &found, chosen, plan) {
                    Ok(found) => resources = found,
                    Err(why) => report.limit(why),
                }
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
                binds_of = Some(chosen.binds.clone());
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
                    "{}\nA local change to a path of the plan's changes cannot be overridden: commit it or put it away",
                    kept.join("\n")
                ))
            } else {
                refusal::guard_text("--ignore-local", message)
            });
        }
        _ => {}
    }
    // The view's own checks, in the order of `prepare_view`: the runner's binds first.
    if let Some(binds) = &binds_of {
        match resolve_binds(&root, binds, machine) {
            Ok(binds) => sandbox_binds = Some(binds),
            Err(why) => report.limit(why),
        }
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
    // What is brought in (#295, #153): the checks that ask nothing of the network are made, in `bring_in`'s words; the
    // patterns it would run are not.
    if let Some(handed) = &handed {
        let issue = value_of(&handed.values, "plan");
        let would = match (role, issue) {
            ("planner", Some(issue)) => Some(brought::check_bring_in(&root, issue)),
            _ if brought::BROUGHT_FOR.contains(&role) => Some(brought::check_bring_in_for(
                &root,
                &brought::Session {
                    role,
                    issue,
                    change: value_of(&handed.values, "change"),
                    branch: value_of(&handed.values, "branch"),
                    paths: None,
                    round: value_of(&handed.values, "round"),
                },
            )),
            _ => None,
        };
        if let (Some(Ok(_)), Some(issue), true) = (&would, issue, role != "planner") {
            if matches!(plan::planner_text(&root, issue), Ok(Some(_))) {
                report
                    .lines
                    .push("brought in: the plan's own text, which no pattern of watchbill.yml reads".to_string());
            }
        }
        match would {
            Some(Err(why)) => report.limit(why),
            Some(Ok(would)) if !would.is_empty() => {
                let named: Vec<String> = would.iter().map(|key| format!("`{}`", key)).collect();
                report.skip(&format!(
                    "what wb brings into the session is read by {} of watchbill.yml, which ask the network, and a dry run asks it of nothing",
                    named.join(", ")
                ));
            }
            _ => {}
        }
    }
    // The pattern that posts the stamp comes before the stamp itself. Neither is written or run.
    if let Some(handed) = &handed {
        let quiet_plan = job.as_deref().is_some_and(|issue| plan::posts_nothing(&root, issue));
        match prompt::pattern_of(&root, post) {
            _ if quiet_plan => {}
            Err(why) => report.limit(why),
            Ok(None) if job.is_none() => report.limit(format!(
                "watchbill.yml has no `{}`, so the stamp cannot be posted, and no session is started without it. Add the line (see the README), or use --prompt.",
                post
            )),
            Ok(_) => {}
        }
        if !handed.values.iter().any(|(given, _)| *given == "round") {
            report.limit("no round was given or worked out. Give --round");
        } else if let Err(why) = stamp_of(role, handed, runner, ignored, kept_ignored, now()) {
            report.limit(why);
        }
        // The way out of the view (#195) is a program of `wb` that is bound: where it is not there, no start goes on.
        if has_reach {
            if let Err(why) = crate::reach::program() {
                report.limit(why);
            }
        }
    }
    report.resources = resources;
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
    for resource in &report.resources {
        let _ = writeln!(out, "resource: {}", resource);
    }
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
