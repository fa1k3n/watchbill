//! What a start or a prompt is handed: the issue, the stamp, the view and the runner.

use super::level::stamp_level;
use super::shared::{used, value_of};
use super::stamps::{one_line, stamp_fault_in};
use super::words::Words;
use crate::check;
use crate::confidentiality;
use crate::init;
use crate::issue;
use crate::manifest;
use crate::plan;
use crate::prompt;
use crate::refusal;
use crate::rules;
use crate::signers;
use crate::starter;
use crate::view;
use crate::VERSION;
use std::io::Write;
use std::path::Path;

/// A prompt handed out: the values it was filled with, what was put together, and what was read for it.
pub(crate) struct Handed {
    pub(crate) root: String,
    pub(crate) values: Vec<(&'static str, String)>,
    pub(crate) found: prompt::Prompt,
    pub(crate) cleared: Option<confidentiality::Cleared>,
    pub(crate) file: Option<issue::Used>,
    requirements_given: bool,
    pub(crate) stamps: Option<starter::Stamps>,
    /// The level of the repository, for a session that runs in a view (#209): the stamp holds it.
    pub(crate) level: Option<String>,
    /// What ran (#336): the `model` line of the runner, `unknown`, or why a stamp cannot hold it. Only for a stamp.
    ran: Result<String, String>,
    /// The hash of each source of the job (#236), none where there is no plan; and the commit of `HEAD` it is handed out
    /// from, which the view is made from.
    job: Vec<String>,
    base: String,
    /// What a dry run did not work out, for it asks the network (#367): the check's word and why (#381).
    pub(crate) skipped: Vec<(&'static str, String)>,
}

/// Everything `wb prompt` checks and does before it prints, for the words given: the check of `wb check`,
/// the role, the planner's runner (#93), the plan's file (#76, #97), the values derived (#72) and those
/// worked out from the patterns (#84), and the prompt put together. `starting` is `wb start <role>` that starts a
/// session: it always needs the round, and a pattern it needs that is not there is refused. What is
/// refused is said after `name`, and its status is the error.
pub(crate) fn hand_out(
    name: &str,
    words: &Words,
    folder: Option<&Path>,
    organisation: &Path,
    starting: bool,
    err: &mut dyn Write,
) -> Result<Handed, i32> {
    hand_out_in(name, words, folder, organisation, starting, false, err)
}

/// As `hand_out`; where `offline` is set (a dry run, #367) no pattern of the project's is run: what one would work out
/// is left, a stand-in value is put in its place, and `Handed::skipped` says why.
pub(crate) fn hand_out_in(
    name: &str,
    words: &Words,
    folder: Option<&Path>,
    organisation: &Path,
    starting: bool,
    offline: bool,
    err: &mut dyn Write,
) -> Result<Handed, i32> {
    let role = words.role.as_str();
    let found_root = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    let root = match found_root {
        Err(why) => {
            let _ = writeln!(err, "{}: {}.", name, why);
            return Err(2);
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "{}: this folder is not in a git repository. Watchbill is set up in one.",
                name
            );
            return Err(2);
        }
        Ok(Some(root)) => root,
    };
    let refused = |err: &mut dyn Write, why: &dyn std::fmt::Display| refusal::limit(err, name, why);
    // `wb prompt` and a start read the patterns of `watchbill.yml`, and only while it is as `HEAD` has it (#186).
    if let Err(why) = starter::held(&root) {
        return Err(refused(err, &format!("{}.", why)));
    }
    // The project's text goes into the prompt only as `HEAD` has it (#211): every file that is not is named, before
    // any pattern runs and before the check.
    let refusals = prompt::project_refusals(Path::new(&root), role);
    if !refusals.is_empty() {
        let mut code = 0;
        for why in &refusals {
            code = refusal::limit(err, name, why);
        }
        return Err(code);
    }
    // What `wb check` says is for standard error here: standard output holds the prompt or nothing.
    let (mut said, mut why) = (Vec::new(), Vec::new());
    let status = check::check(
        &root,
        VERSION,
        Path::new(manifest::PACKAGE_FOLDER),
        false,
        &mut said,
        &mut why,
    );
    if status != 0 {
        // A start where the pin is all that differs says it in one line, with the step that mends it (WB-CMD-416).
        let pin = check::pin_alone(&root, VERSION, Path::new(manifest::PACKAGE_FOLDER), &said).filter(|_| starting);
        match &pin {
            Some(pin) if refusal::terse() => {
                refusal::limit(err, name, format_args!("{}\nhint: {}", pin.said, pin.hint));
                return Err(status);
            }
            _ => {}
        }
        refusal::limit(err, name, "nothing printed, the check of `wb check` does not hold.");
        let _ = err.write_all(&said);
        let _ = err.write_all(&why);
        if let Some(pin) = pin {
            refusal::hint(err, pin.hint);
        }
        return Err(status);
    }
    // A role the revision does not have is refused before anything is derived for it.
    if let Err(why) = prompt::require_role(Path::new(&root), role) {
        return Err(refused(err, &why));
    }
    // The planner goes only to a runner the organisation cleared for it, up to the repository's level (#93).
    let mut cleared = None;
    if role == "planner" {
        match confidentiality::clear_planner(
            organisation,
            Path::new(&root),
            words.runner.as_deref().unwrap_or_default(),
        ) {
            Ok(found) => cleared = Some(found),
            Err(why) => return Err(refused(err, &why)),
        }
    }
    // The file of the issue (#76): used when it is accepted as it is, refused when it is there and is
    // not, and left out when there is none. An option for the requirements wins over the file.
    let mut values = words.values.clone();
    let mut file = None;
    let mut requirements_given = false;
    if let (true, Some(issue)) = (issue::ROLES.contains(&role), words.get("plan")) {
        match issue::for_prompt(Path::new(&root), issue) {
            Ok(found) => file = found,
            Err(why) => return Err(refused(err, &why)),
        }
    }
    if let Some(file) = &file {
        requirements_given = words.get("requirements").is_some();
        if !requirements_given {
            values.push(("requirements", file.requirements()));
        }
    }
    // The round and the change are worked out where the prompt holds them, and the round always for a
    // session that `wb start <role>` starts: its stamp's first line holds it (#84).
    let holds = prompt::used_by(Path::new(&root), role);
    let need = prompt::Need {
        round: starting || holds.contains(&"round"),
        change: holds.contains(&"change"),
        classed: holds.contains(&"classed") || holds.contains(&"classed_touched"),
        strict: starting,
        offline,
    };
    let before = values.len();
    let (values, worked) = match prompt::derive_with(&root, role, &values, need) {
        Ok(found) => found,
        Err(prompt::Derive::Used(why)) => return Err(used(err, name, &why)),
        Err(prompt::Derive::Refused(why)) => return Err(refused(err, &why)),
    };
    // A planner round after the acceptance voids it (#290), as `wb status` reads it: from the stamps on the plan's ref
    // (#236), with or without a plan.
    if let (Some(file), Some(issue)) = (&file, words.get("plan")) {
        if let Err(why) = issue::planner_gate(Path::new(&root), issue, file) {
            return Err(refused(err, &why));
        }
    }
    // What was worked out is said first, so that a person sees it (#84): by `wb start` with `-v` alone (#733).
    if !worked.said.is_empty() {
        refusal::detail(err, format_args!("{}: {}", name, worked.said.join(", ")));
    }
    // The change of a reviewer or a fixer, once, and from where (#162): shown to the person, never asked of them.
    // It is from the branch where `--change` was not given and the change was worked out. `wb prompt` says it
    // only for a change worked out, as before: a change given to it is not repeated.
    if (role == "reviewer" || role == "fixer") && (starting || words.get("change").is_none()) {
        if let Some(change) = value_of(&values, "change") {
            let from = match (words.get("change"), value_of(&values, "branch")) {
                (Some(_), _) => "given".to_string(),
                (None, Some(branch)) => format!("from the branch {}", branch),
                (None, None) => "worked out".to_string(),
            };
            match words.get("plan") {
                Some(issue) => {
                    let _ = writeln!(err, "{}: plan {}, change {} ({})", name, issue, change, from);
                }
                // The line of the round names it (WB-CMD-404).
                None => refusal::detail(err, format_args!("{}: change {}", name, change)),
            }
        }
    }
    // A value derived that is not one plain line is not the caller's fault: refused, with where it came from.
    if words.stamp || starting {
        let derived = &values[before..];
        if let Some(name_of) = stamp_fault_in(derived) {
            let source = match name_of {
                "checkout" => "the root of the repository",
                _ => "the pattern of watchbill.yml and the branches of the repository",
            };
            let why = format!(
                "the {} was derived from {} and holds a control character or a line break, or white space at its start or end, and a stamp holds it as one line. Give --{}.",
                name_of, source, name_of
            );
            return Err(refusal::limit(err, name, why));
        }
    }
    // The text of a reviewer or a fixer of a change with no plan says what to do where the issue is `none`
    // (#116). Only the text has it: the stamp is made from `values`, and its `issue:` is empty.
    let mut filled: Vec<(&str, &str)> = values.iter().map(|(given, value)| (*given, value.as_str())).collect();
    if words.alone() {
        for no in ["plan", "issue_address"] {
            if !filled.iter().any(|(given, _)| *given == no) {
                filled.push((no, prompt::NO_ISSUE));
            }
        }
    }
    // A plan of `wb plan` has no issue in the tracker: its text holds `none` for `issue_address`, unless the option is
    // given, and the stamp holds no link made of its name (#620).
    if words.get("plan").is_some_and(|plan| plan::posts_nothing(&root, plan))
        && !filled.iter().any(|(given, _)| *given == "issue_address")
    {
        filled.push(("issue_address", prompt::NO_ISSUE));
    }
    let text = file.as_ref().map(|file| file.text(role));
    let extra = file.as_ref().zip(text.as_deref()).map(|(file, text)| prompt::Extra {
        path: &file.path,
        hash: &file.hash,
        text,
    });
    let found = match prompt::assemble_with(Path::new(&root), role, &filled, extra.as_ref()) {
        Ok(found) => found,
        Err(why) => return Err(refused(err, &why)),
    };
    // The level goes in the stamp of every session, as every session runs in a view (#209, #202), from the same place
    // `--parts` has it.
    let level = {
        let (level, why) = stamp_level(&root, organisation);
        if let Some(why) = why {
            let _ = writeln!(err, "{}: the level of the stamp is {}: {}", name, level, why);
        }
        Some(level)
    };
    // The job and the base the stamp names (#236): read with no replace ref, as what counts is read. The base is the
    // commit the view is made from (#299): of the plan's branch, or of the default branch before it is there, whatever
    // is checked out; with no branch, or none found, `HEAD`'s.
    let job = value_of(&values, "plan")
        .map(|issue| plan::source_hashes(&root, issue))
        .unwrap_or_default();
    let head = signers::git(&root, &["rev-parse", "--verify", "-q", "HEAD^{commit}"], None)
        .map(|printed| String::from_utf8_lossy(&printed).trim().to_string())
        .unwrap_or_default();
    let base = match value_of(&values, "branch") {
        Some(branch) if !head.is_empty() => view::source_of(&root, Some(branch))
            .map(|source| source.commit)
            .unwrap_or(head),
        _ => head,
    };
    let ran = if words.stamp || starting {
        ran_of(organisation, words.runner.as_deref())
    } else {
        Ok(UNKNOWN.to_string())
    };
    Ok(Handed {
        root,
        values,
        found,
        cleared,
        file,
        requirements_given,
        stamps: worked.stamps,
        skipped: worked.skipped,
        level,
        job,
        base,
        ran,
    })
}

/// What the stamp's `ran:` says where the runner's `model` line is not known (#336).
const UNKNOWN: &str = "unknown";

/// The stamp's `ran:` (#336): the `model` line of `runner` in the organisation's file, or `unknown` where no runner is
/// given, or the file is not there, does not hold, or names no such runner. A line a stamp cannot hold as one line is
/// refused, with why.
fn ran_of(organisation: &Path, runner: Option<&str>) -> Result<String, String> {
    let Some(runner) = runner else {
        return Ok(UNKNOWN.to_string());
    };
    let Ok(found) = confidentiality::read(organisation) else {
        return Ok(UNKNOWN.to_string());
    };
    let Some(chosen) = found.runners.iter().find(|one| one.name == runner) else {
        return Ok(UNKNOWN.to_string());
    };
    if !one_line(&chosen.model) {
        return Err(format!(
            "the `model` line of the runner '{}' in the organisation's file {} holds a control character or a line break, or white space at its start or end, and a stamp holds it on `ran:` as one line",
            runner.escape_debug(),
            organisation.display()
        ));
    }
    Ok(chosen.model.clone())
}

/// The model and effort a role is handed out with: for the planner those its runner is cleared with, for
/// the others the model table's.
pub(crate) fn model_of(role: &str, cleared: Option<&confidentiality::Cleared>) -> Result<rules::Model, String> {
    if let Some(cleared) = cleared {
        return Ok(rules::Model {
            model: cleared.model.clone(),
            effort: cleared.effort.clone(),
        });
    }
    let rules = rules::load_revision().map_err(|why| why.to_string())?;
    rules
        .models
        .get(role)
        .cloned()
        .ok_or_else(|| format!("the model table has no row for '{}'", role))
}

/// The seconds since 1970 by the clock of this machine. A clock that fails, or is before 1970, gives no
/// stamp: a false time is worse than none.
pub(crate) fn now() -> Result<u64, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .map_err(|_| "the clock of this machine reads before 1970 or cannot be read. No stamp.".to_string())
}

/// The stamp of what is handed out (`docs/revision.md`, point 12), as `wb prompt --stamp` prints it, with the
/// time `seconds`, as `now` gives it.
pub(crate) fn stamp_of(
    role: &str,
    handed: &Handed,
    runner: &str,
    local: Option<usize>,
    kept: Option<usize>,
    seconds: Result<u64, String>,
    unattended: bool,
) -> Result<String, String> {
    let model = model_of(role, handed.cleared.as_ref())?;
    let ran = handed.ran.clone()?;
    let revision = manifest::revision_hash(manifest::PACKAGE_FOLDER).map_err(|why| why.to_string())?;
    let time = prompt::utc(seconds?);
    let view = view_hash(role, handed.file.as_ref());
    let said = prompt::Stamp {
        view: &view,
        level: handed.level.as_deref(),
        local,
        kept,
        role,
        model: &model.model,
        ran: &ran,
        effort: &model.effort,
        runner,
        version: VERSION,
        revision: &revision,
        time: &time,
        requirements_given: handed.requirements_given,
        job: &handed.job,
        base: &handed.base,
        unattended,
    };
    let given: Vec<(&str, &str)> = handed
        .values
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    Ok(prompt::stamp(&said, &given, &handed.found))
}

/// The local changes the view of a session of `role` would miss (#172): over the whole checkout for the planner
/// (#202), its plan's file as its `changes`, and for a role with no plan's file, which `--ignore-local` passes. None
/// where the branch the view is made from is not the one checked out (#299): a local change on another branch is not
/// in the plan's work. Where that cannot be read, the changes are looked at, and the view says what fails.
pub(crate) fn local_of(role: &str, handed: &Handed, root: &str) -> Option<Result<Vec<view::Local>, String>> {
    let onto = value_of(&handed.values, "branch");
    if onto.is_some() && view::source_of(root, onto).is_ok_and(|source| !source.local) {
        return None;
    }
    if role == "planner" {
        let issue = value_of(&handed.values, "plan")?;
        return Some(view::local_changes_whole(root, Some(&issue_file_of(issue))));
    }
    match handed.file.as_ref() {
        Some(file) if issue::ROLES.contains(&role) => Some(view::local_changes(root, &file.issue, role)),
        _ => Some(view::local_changes_whole(root, None)),
    }
}

/// Why a session whose commits go back onto the branch named `onto` cannot start, if it cannot (#299, the review of
/// #602): that branch is checked out in another worktree of the repository, where the commits could not come back
/// onto it under its files, and where its local changes are not looked at. Said before anything is written, by a
/// start and by a dry run alike. Reads only.
pub(crate) fn elsewhere_of(root: &str, onto: &str) -> Option<String> {
    match view::checked_out_elsewhere(root, &format!("refs/heads/{}", onto)) {
        Ok(None) => None,
        Ok(Some(tree)) => Some(format!(
            "the branch {} is checked out in the worktree {}: the commits of the session could not come back onto it there, and the local changes there are not looked at. Nothing is written, and no session is started. Run the start in that worktree",
            issue::shown(onto),
            issue::shown(&tree)
        )),
        Err(why) => Some(format!(
            "the worktrees of the repository could not be read, to know whether the branch {} is checked out in one: {}. Nothing is written, and no session is started",
            issue::shown(onto),
            why
        )),
    }
}

/// Why the runner's `program`, where it is named by its path, cannot be found inside the sandbox, if it cannot: it
/// lies, as written or as resolved, under none of the system's folders the sandbox holds (`view::SYSTEM`) and none of
/// the runner's `binds`.
pub(crate) fn outside_the_sandbox(program: &str, binds: &[(std::path::PathBuf, bool)]) -> Option<String> {
    if !program.starts_with('/') {
        return None;
    }
    let held: Vec<String> = view::SYSTEM
        .iter()
        .map(|folder| folder.to_string())
        .chain(binds.iter().map(|(path, _)| path.display().to_string()))
        .collect();
    let inside = |path: &str| {
        let parts = starter::parts(path);
        held.iter().any(|folder| {
            let folder = starter::parts(folder);
            !folder.is_empty() && parts.len() >= folder.len() && parts[..folder.len()] == folder[..]
        })
    };
    let real = std::fs::canonicalize(program)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| program.to_string());
    (!inside(program) || !inside(&real)).then(|| {
        format!(
            "the runner's program {} lies outside what the sandbox holds ({} and the runner's `binds`), so no session can be started with it",
            program.escape_debug(),
            view::SYSTEM.join(", ")
        )
    })
}

/// The plan's file of `issue`, from the root, as the planner writes it.
pub(crate) fn issue_file_of(issue: &str) -> String {
    format!("{}/{}.yml", issue::FOLDER, issue)
}

/// What may come back from the view of a session of `role` (#202): for the planner its plan's file alone, for a
/// role with a plan's file its `changes`, and for any other session every path but `.watchbill/` and
/// `build_files`.
pub(crate) fn allowed_of(role: &str, file: Option<&issue::Used>, issue: Option<&str>) -> view::Allowed {
    if role == "planner" {
        return view::Allowed::IssueFile(issue_file_of(issue.unwrap_or_default()));
    }
    match file {
        Some(file) if issue::ROLES.contains(&role) => view::Allowed::Changes(file.issue.changes.clone()),
        _ => view::Allowed::Whole,
    }
}

/// The paths of the view a session of `role` runs in (#126): those of the plan's file for the role, when the
/// role is one the file lists paths for and a file is used. `None`: the session runs in a view of every file of
/// `HEAD` (#202), as the planner, which reads the whole code by its role, and a role started with no plan's file
/// (#116) do.
pub(crate) fn view_paths(role: &str, handed: &Handed) -> Option<Vec<String>> {
    view_paths_of(role, handed.file.as_ref())
}

/// The paths of the view of `role` for the plan's file used, as `view_paths` gives them.
fn view_paths_of(role: &str, file: Option<&issue::Used>) -> Option<Vec<String>> {
    let file = file?;
    issue::ROLES.contains(&role).then(|| view::paths(&file.issue, role))
}

/// The stamp's `view:` (#126): the SHA-256 of the list of paths of the view, or `none` where the session runs
/// without one. `wb view` prints it by this function (#173), so the two cannot differ.
pub(crate) fn view_hash(role: &str, file: Option<&issue::Used>) -> String {
    match view_paths_of(role, file) {
        Some(paths) => view::hash(&paths),
        None => "none".to_string(),
    }
}
