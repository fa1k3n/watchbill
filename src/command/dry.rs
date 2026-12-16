//! `wb start <role> <plan> -n`: every reason a start is refused, said in one run, and nothing written (#367). With
//! `--format json` the same checks are one JSON line of the form `start`, format 1 (#381): made from the `Report` the
//! text is made from, never from a second set of checks, and written by `src/command/start_form.rs`.

use super::handout::{
    elsewhere_of, hand_out_in, issue_file_of, local_of, model_of, now, outside_the_sandbox, stamp_of, view_hash,
};
use super::prepared::resolve_binds;
use super::shared::value_of;
use super::start::{refusal_in, Machine};
use super::start_form::{start_line, Check, Line};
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
    /// Why the word given names no plan (#766), where it names none: the refusal of a start that is no dry run.
    pub(crate) no_plan: Option<&'a str>,
}

/// The words of the officer's line of `wb start <plan> -n --format json` (#381, gap 14i of #721): the officer is in the
/// rule table with `prompt: none`, and no session of it is started.
const OFFICER: &str =
    "the officer has no prompt in this revision (prompt: none in the rule table): no session of it is started";

/// The lines of the answer, in the order of the checks, and each check that blocks or is not made.
#[derive(Default)]
struct Report {
    lines: Vec<String>,
    blocked: Vec<Check>,
    not_checked: Vec<Check>,
    /// The resources the session would take (#388), in the order of their names: a line each, after the runner.
    resources: Vec<String>,
    /// The model of the runner's `start`, where it was worked out.
    model: Option<String>,
    /// What the runner's `reach` names, where the runner is in the organisation's file.
    reach: Vec<String>,
}

/// The lines of `message`, each without the white space at its ends, and none empty.
fn lines_of(message: &str) -> Vec<&str> {
    message.lines().map(str::trim).filter(|line| !line.is_empty()).collect()
}

impl Report {
    /// A check `check` that does not hold: `message` is a limit, as a start would say it.
    fn block(&mut self, check: &'static str, message: String) {
        self.refused(check, message, None);
    }

    fn limit(&mut self, check: &'static str, why: impl std::fmt::Display) {
        self.block(check, refusal::limit_text(why));
    }

    /// A check `check` that does not hold and that `flag` passes: a guard, as a start would say it. The flag is the one
    /// the guard is made with, never one its words happen to name (a path, say).
    fn guard(&mut self, check: &'static str, flag: &'static str, why: impl std::fmt::Display) {
        self.refused(check, refusal::guard_text(flag, why), Some(flag));
    }

    fn refused(&mut self, check: &'static str, message: String, flag: Option<&'static str>) {
        // One line to a reason, so that a script can read them: the lines of a long refusal are joined.
        self.lines.push(format!("blocked: {}", lines_of(&message).join(" ")));
        self.blocked.push(Check {
            check,
            refusal: if flag.is_some() { "guard" } else { "limit" },
            flag,
            gate: None,
            words: lines_of(refusal::unlabelled(&message)).join("\n"),
        });
    }

    /// A gate of a start with no person present (#651): a limit, the check `gate`, with its key or gate.
    fn gate(&mut self, gate: &super::start::Gate) {
        let message = refusal::limit_text(&gate.words);
        self.lines.push(format!("blocked: {}", lines_of(&message).join(" ")));
        self.blocked.push(Check {
            check: "gate",
            refusal: "limit",
            flag: None,
            gate: Some(gate.gate),
            words: lines_of(&gate.words).join("\n"),
        });
    }

    /// A check `check` that is not made, for it asks the network or writes.
    fn skip(&mut self, check: &'static str, why: &str) {
        self.lines.push(format!("not checked: {}", why));
        self.not_checked.push(Check {
            check,
            refusal: "",
            flag: None,
            gate: None,
            words: why.to_string(),
        });
    }

    /// Whether the check `check` was not made.
    fn skipped(&self, check: &str) -> bool {
        self.not_checked.iter().any(|found| found.check == check)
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
        no_plan,
    } = *dry;
    let (organisation, terminal, state) = (machine.organisation, machine.terminal, machine.state);
    let mut report = Report::default();
    // The officer has no prompt (#381, gap 14i of #721): its line of the JSON form, with no runner and no round.
    if role == "officer" && words.json {
        report.limit("prompt", OFFICER);
        // The gates of the plan (#651): no session of the officer is started, so no key of a role's session is one.
        if words.unattended {
            let found = match folder {
                None => init::repository_root(None),
                Some(folder) => init::repository_root_of(folder),
            };
            if let Ok(Some(root)) = found {
                for gate in super::start::gates(&root, role, words.get("plan"), None, true, None) {
                    report.gate(&gate);
                }
            }
        }
        let line = Line {
            role,
            plan: words.get("plan"),
            change: words.get("change"),
            round: None,
            unattended: words.unattended,
            runner: None,
            model: None,
            reach: &[],
            resources: &[],
            view: None,
            blocked: &report.blocked,
            not_checked: &report.not_checked,
        };
        let _ = out.write_all(start_line(&line).as_bytes());
        refusal::answer();
        return 1;
    }
    let job = words.get("plan").map(str::to_string);
    // 0. A plan that waits for a person (WB-BUILD-462): a start refuses it before every other check below.
    if role == "planner" || issue::ROLES.contains(&role) {
        let found = match folder {
            None => init::repository_root(None),
            Some(folder) => init::repository_root_of(folder),
        };
        if let (Ok(Some(root)), Some(plan)) = (found, job.as_deref().filter(|plan| issue::is_name(plan))) {
            if let Some(why) = crate::status::waits_for_a_person(&root, plan) {
                report.limit("waits", why);
            }
        }
    }
    // 1. Everything `wb prompt` checks. What is said of it other than the refusal is not said here.
    let mut said = Vec::new();
    // A start on a word that names no plan (#766) comes to none of it: its refusal stands in the place of theirs.
    let handed = match no_plan {
        Some(why) => Err(refusal::limit(&mut said, name, why)),
        None => hand_out_in(name, words, folder, organisation, true, true, &mut said),
    };
    let (handed, root) = match handed {
        Ok(handed) => {
            let root = handed.root.clone();
            // What a start works out by a pattern that asks the network is left: said, in the place of its check.
            for (check, why) in &handed.skipped {
                report.skip(check, why);
            }
            (Some(handed), root)
        }
        Err(2) => {
            let _ = err.write_all(&said);
            return 2;
        }
        Err(_) => {
            report.block("prompt", refusal_in(name, &refusal::uncolored(&said)));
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
    // 1a. The key that signs the stamp, with `unattended` for a start with no person present (#650), and the plan's ref
    // as `wb` writes it.
    if let Some(issue) = &job {
        match stamps::ready_started(&root, words.unattended) {
            Ok(_) => {}
            Err(why) => report.limit(
                "signers",
                format!("{}. Nothing is written, and no session is started", why),
            ),
        }
        match stamps::not_as_written(&root, issue) {
            Ok(None) => {}
            Ok(Some(why)) | Err(why) => {
                report.limit("ref", format!("{}. Nothing is written, and no session is started", why))
            }
        }
    }
    // 1a'. The last stamp on the plan's ref with no end (#718): a limit while its session runs here (WB-BUILD-424), else
    // a guard that `--ignore-held` alone passes (WB-BUILD-428). `--ignore-kept` passes neither.
    // With no person present, the same last stamp is the gate `end` (WB-BUILD-415, gap 16 of #721), listed once, at 5a.
    let held = job.as_deref().and_then(|issue| clean::held(&root, state, issue));
    let as_end = held.is_some()
        && words.unattended
        && super::start::gates(&root, role, job.as_deref(), None, true, None)
            .iter()
            .any(|gate| gate.gate == "end");
    match held {
        _ if as_end => {}
        Some(clean::Held::Runs(why)) => report.limit("held", why),
        Some(clean::Held::Away(why)) if !words.ignore_held => report.guard("held", clean::IGNORE_HELD, why),
        _ => {}
    }
    // 1b. A view kept with work not taken back (#222).
    if let (Some(issue), false) = (&job, kept_views.is_empty()) {
        report.guard("kept", "--ignore-kept", clean::refusal(issue, &kept_views));
    }
    let stamped = handed.as_ref().and_then(|handed| {
        handed
            .values
            .iter()
            .find(|(given, _)| *given == "branch")
            .map(|(_, value)| value.clone())
    });
    // 1b''. The branch the commits come back onto checked out in another worktree (#299, the review of #602).
    if let Some(why) = stamped.as_deref().and_then(|onto| elsewhere_of(&root, onto)) {
        report.limit("branch", why);
    }
    // 2. The rule table: the fixer follows the reviewer. Where the comments of a change are read by a program of the
    // project's, it is not run.
    if role == "fixer" {
        let held = match (handed.as_ref().and_then(|handed| handed.stamps.clone()), &job) {
            (Some(stamps), _) => Some(stamps),
            (None, Some(issue)) => match stamps::read(&root, issue) {
                Ok(ledger) => Some(ledger.as_stamps()),
                Err(why) => {
                    report.limit("rule", why);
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
                        Ok(Some(_)) => report.skip("rule", &format!(
                            "that a review came before the fixer is read by `{}` of watchbill.yml, which asks the network, and a dry run asks it of nothing",
                            key
                        )),
                        Ok(None) => report.limit("rule", format!(
                            "the fixer follows the reviewer (the rule table), and that is checked from the stamps that `{}` of watchbill.yml prints, and it has none. Add the line (see /usr/share/doc/watchbill/docs/sessions.md, The patterns)",
                            key
                        )),
                        Err(why) => report.limit("rule", why.to_string()),
                    }
                }
                None
            }
        };
        let mut follows = false;
        if let Some(stamps) = held {
            // The fixer's refusal, by the round `wb start` gives (`Stamps::round_of`), which `wb status` names its round
            // by too (#639). The order of the roles is not checked here: it is `next_role`, in `wb status` alone.
            match stamps.round_of(role) {
                Err(why) => report.limit("rule", why),
                Ok(_) => follows = true,
            }
        }
        // 2'. Whether the review left anything to fix (#765, WB-BUILD-444), for a fixer of a plan that follows a
        // review: read by `change_comment_bodies`, which asks the network, so not checked, and said under the check of
        // the rule, with the flag that passes it. With `--ignore-no-must` the check is not made at a start either, and
        // nothing is said.
        if follows
            && job.is_some()
            && !words.ignore_no_must
            && matches!(prompt::pattern_of(&root, "change_comment_bodies"), Ok(Some(_)))
        {
            report.skip("rule", &format!(
                "whether the reviewer's round left a finding of the level must or open is read by `change_comment_bodies` of watchbill.yml, which asks the network, and a dry run asks it of nothing; where it left none, a start is refused, and {} passes that",
                super::start::IGNORE_NO_MUST
            ));
        }
    }
    // The round the start would take: the one given or worked out, else what the stamps on the plan's ref give the
    // role, as a start would work it out; none where it is a stand-in, cannot be told, or the word names no plan.
    let round: Option<u64> = if report.skipped("round") || no_plan.is_some() {
        None
    } else {
        match &handed {
            Some(handed) => value_of(&handed.values, "round").and_then(|round| round.parse().ok()),
            None => job
                .as_deref()
                .filter(|plan| issue::is_name(plan))
                .and_then(|plan| stamps::read(&root, plan).ok())
                .and_then(|ledger| ledger.as_stamps().round_of(role).ok())
                .map(|(round, _)| round as u64),
        }
    };
    // The limits of the session (#267).
    if let Err(why) = watchdog::limits_for(&root, role) {
        report.limit("limits", why);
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
                report.limit("class", why);
            }
        }
    }
    // 4. The runner's `start`, filled.
    let mut sandbox_binds: Option<Vec<(std::path::PathBuf, bool)>> = None;
    let mut programs: Vec<String> = Vec::new();
    let mut binds_of: Option<Vec<confidentiality::Bind>> = None;
    let mut has_reach = false;
    // The resources the session would take (#388), each named after the runner.
    let mut resources: Vec<String> = Vec::new();
    match confidentiality::read(organisation) {
        Err(why) => report.limit("organisation", why),
        Ok(found) => match found.runners.iter().find(|one| one.name == runner) {
            None => {
                let names: Vec<&str> = found.runners.iter().map(|one| one.name.as_str()).collect();
                report.limit(
                    "runner",
                    format!(
                        "the organisation's file {} names no runner '{}'. Its runners are: {}.",
                        organisation.display(),
                        runner.escape_debug(),
                        names.join(", ")
                    ),
                );
            }
            Some(chosen) => {
                // A runner with no `reach` key is not set up for a session in a view (#398), said straight after its `start`.
                if let Some(why) = chosen.no_reach(organisation) {
                    report.limit("reach", why);
                }
                has_reach = !chosen.reach.is_empty();
                report.reach = chosen.reach.iter().map(ToString::to_string).collect();
                let plan: Option<&[String]> = match (&handed, &file_read) {
                    (Some(handed), _) => handed.file.as_ref().map(|file| file.issue.resources.as_slice()),
                    (None, Some(file)) => Some(file.resources.as_slice()),
                    (None, None) => None,
                };
                match starter::resources(&root, role, organisation, &found, chosen, plan) {
                    Ok(found) => resources = found,
                    Err(why) => report.limit("resources", why),
                }
                match &chosen.start {
                    None => report.limit("start", format!(
                        "the runner '{}' has no `start` in the organisation's file {}, so wb starts no session on it. Use --prompt, and start the session by hand.",
                        runner,
                        organisation.display()
                    )),
                    Some(_) if words.unattended && chosen.unattended.is_none() => {
                        report.limit("start", super::start::no_unattended(runner, organisation))
                    }
                    Some(start) => {
                        // A start with no person present runs the runner's `unattended` (#788).
                        let (start, key) = match (&chosen.unattended, words.unattended) {
                            (Some(unattended), true) => (unattended, "unattended"),
                            _ => (start, "start"),
                        };
                        let model = if role == "planner" && handed.is_none() {
                            None
                        } else {
                            match model_of(role, handed.as_ref().and_then(|handed| handed.cleared.as_ref())) {
                                Ok(model) => Some(model),
                                Err(why) => {
                                    report.limit("model", why);
                                    None
                                }
                            }
                        };
                        report.model = model.as_ref().map(|model| model.model.clone());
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
                            report.limit("start", format!(
                                "word {} of the runner's `{}` is {} bytes once filled, and a program is handed no word of 128 KiB or more. Use --prompt, and hand the prompt to the session another way.",
                                index,
                                key,
                                filled[index].len()
                            ));
                        }
                        // Past `env` and its variables, and an `env` named by its path, as `wb start` takes them (#666).
                        programs = confidentiality::env_by_path(start, &filled)
                            .into_iter()
                            .chain([confidentiality::program_in(start, &filled)])
                            .map(str::to_string)
                            .collect();
                        for named in &programs {
                            if named.starts_with('/') && !Path::new(named).is_file() {
                                report.limit("program", format!(
                                    "the runner's program {} is not there, so no session can be started with it. Install it, or change `{}` of the runner '{}' in the organisation's file {}",
                                    named.escape_debug(),
                                    key,
                                    runner,
                                    organisation.display()
                                ));
                            }
                        }
                    }
                }
                binds_of = Some(chosen.binds.clone());
            }
        },
    }
    // 5. A terminal, but for a start with no person present (#650).
    if !terminal && !words.unattended {
        report.limit("terminal", super::start::NO_TERMINAL);
    }
    // 5a. The gates of a start with no person present (#651), in the place of the terminal: every one that holds.
    if words.unattended {
        let plan_file = handed.as_ref().is_some_and(|handed| handed.file.is_some()) || file_read.is_some();
        for gate in super::start::gates(&root, role, job.as_deref(), round, plan_file, stamped.as_deref()) {
            report.gate(&gate);
        }
    }
    // 6. The CI (#127) is read by a program of the project's that asks the network: it is not run.
    if role == "reviewer" {
        match prompt::pattern_of(&root, "change_checks") {
            Err(why) => report.limit("ci", why),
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
                    report.limit("ci", "the CI is read by `change_checks` of watchbill.yml for a change, and there is none. Give --change");
                } else {
                    report.skip(
                        "ci",
                        "the CI of the change is read by `change_checks` of watchbill.yml, which asks the network, and a dry run asks it of nothing",
                    );
                }
            }
        }
    }
    // 7. The view (#126): a local change to a file of it (#172), then what a view needs before it is made.
    match &local {
        Some(Err(why)) => report.limit(
            "local",
            format!("the local changes to the view could not be looked at: {}", why),
        ),
        Some(Ok(found)) if !found.is_empty() && ignored.is_none() => {
            let message = view::local_message(found, words.ignore_local);
            if found.iter().any(|local| local.changes) {
                // A limit names no flag: the sentence that does is not said.
                let kept: Vec<&str> = message
                    .lines()
                    .filter(|line| !line.contains("--ignore-local"))
                    .collect();
                report.limit(
                    "local",
                    format!(
                    "{}\nA local change to a path of the plan's changes cannot be overridden: commit it or put it away",
                    kept.join("\n")
                ),
                );
            } else {
                report.guard("local", "--ignore-local", message);
            }
        }
        _ => {}
    }
    // The view's own checks, in the order of `prepare_view`: the runner's binds first.
    if let Some(binds) = &binds_of {
        match resolve_binds(&root, binds, machine) {
            Ok(binds) => sandbox_binds = Some(binds),
            Err(why) => report.limit("binds", why),
        }
    }
    if state.is_none() {
        report.limit("state", "neither XDG_STATE_HOME nor HOME names an absolute folder, and a view is made below the state folder of Watchbill");
    }
    if let Err(why) = view::works(machine.sandbox) {
        report.limit("sandbox", why);
    }
    match starter::settings(&root) {
        Err(why) => report.limit("settings", why),
        Ok(settings) => {
            if let Err(why) = issue::build_files_of(&settings) {
                report.limit("settings", why);
            }
            if let Err(why) = issue::tests_of(&settings) {
                report.limit("settings", why);
            }
        }
    }
    if let Some(binds) = &sandbox_binds {
        for why in programs.iter().filter_map(|named| outside_the_sandbox(named, binds)) {
            report.limit(
                "program",
                format!(
                    "{}. Bind it in `binds` of the runner '{}' in the organisation's file {}",
                    why,
                    runner,
                    organisation.display()
                ),
            );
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
            Some(Err(why)) => report.limit("bring_in", why),
            Some(Ok(would)) if !would.is_empty() => {
                let named: Vec<String> = would.iter().map(|key| format!("`{}`", key)).collect();
                report.skip("bring_in", &format!(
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
            Err(why) => report.limit("post", why),
            Ok(None) if job.is_none() => report.limit("post", format!(
                "watchbill.yml has no `{}`, so the stamp cannot be posted, and no session is started without it. Add the line (see /usr/share/doc/watchbill/docs/sessions.md, The patterns), or use --prompt.",
                post
            )),
            Ok(_) => {}
        }
        if !handed.values.iter().any(|(given, _)| *given == "round") {
            report.limit("round", "no round was given or worked out. Give --round");
        } else if let Err(why) = stamp_of(role, handed, runner, ignored, kept_ignored, now(), words.unattended) {
            report.limit("stamp", why);
        }
        // The way out of the view (#195) is a program of `wb` that is bound: where it is not there, no start goes on.
        if has_reach {
            if let Err(why) = crate::reach::program() {
                report.limit("reach", why);
            }
        }
    }
    report.resources = resources;
    if words.json {
        // The change: none where it is a stand-in for one a dry run does not work out.
        let change = if report.skipped("change") {
            None
        } else {
            handed
                .as_ref()
                .and_then(|handed| value_of(&handed.values, "change"))
                .or(words.get("change"))
        };
        let view = view_hash(role, handed.as_ref().and_then(|handed| handed.file.as_ref()));
        let line = Line {
            role,
            plan: job.as_deref(),
            change,
            round,
            unattended: words.unattended,
            runner: Some(runner),
            model: report.model.as_deref(),
            reach: &report.reach,
            resources: &report.resources,
            view: report.blocked.is_empty().then_some(view.as_str()),
            blocked: &report.blocked,
            not_checked: &report.not_checked,
        };
        let _ = out.write_all(start_line(&line).as_bytes());
        if report.blocked.is_empty() {
            return 0;
        }
        refusal::answer();
        return 1;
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
    if !report.blocked.is_empty() {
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
