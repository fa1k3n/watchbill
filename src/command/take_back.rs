//! The take-back of a session and the fixer, which work from what a session leaves.

use super::handout::{allowed_of, view_hash};
use super::shared::used;
use super::words::Words;
use crate::brought;
use crate::clean;
use crate::ends;
use crate::findings;
use crate::init;
use crate::issue;
use crate::prompt;
use crate::push;
use crate::refusal;
use crate::sessions;
use crate::stamps;
use crate::starter;
use crate::view;
use std::io::Write;
use std::path::Path;

/// What the commits of a session of `role` may not change (WB-VIEW-179 to 182, 231, 249): for the build and the fix of a
/// plan's file, the tester's paths and `tests`, but for the plan's `tests_in_source`; for a role with no plan's file,
/// `tests`; for the tester, with its plan's file, and the planner, nothing. `started` is the commit of the branch the
/// session started from. The error says why the tester's commits are not known (WB-VIEW-246).
pub(crate) fn freeze_of(
    root: &str,
    role: &str,
    plan: Option<&str>,
    file: Option<&issue::Used>,
    started: &str,
    tests: &[String],
) -> Result<view::Freeze, String> {
    if role == "planner" || (role == "tester" && file.is_some()) {
        return Ok(view::Freeze::default());
    }
    let mut freeze = view::Freeze {
        tests: tests.to_vec(),
        ..Default::default()
    };
    if let (Some(file), Some(plan), true) = (file, plan, role == "coder" || role == "fixer") {
        freeze.in_source = file.issue.tests_in_source.clone();
        freeze.tester = super::start::tester_paths(root, plan, started)?;
    }
    Ok(freeze)
}

/// The check of a fixer's commits before they are taken back (#406, the review of #438), as `view::Vet`: for the plan or
/// the change `on` and its `round`, against the findings of the round, the reasons of `answers`, and the tester's tests of
/// the plan's ref `job`. Where the tests cannot be read, it refuses.
pub(crate) fn fixer_vet<'a>(
    root: &'a str,
    on: &'a str,
    job: Option<&'a str>,
    round: &'a str,
    of_round: &'a [findings::Finding],
    answers: Option<&'a str>,
    taking_back: bool,
) -> impl Fn(&[(String, String, Vec<String>)]) -> Result<(), String> + 'a {
    move |seen: &[(String, String, Vec<String>)]| {
        let tests = match job {
            Some(job) => stamps::read(root, job).and_then(|ledger| findings::tests_of(root, &ledger)),
            None => Ok(Vec::new()),
        }
        .map_err(|why| {
            format!(
                "the tester's tests of the plan could not be read, so the fixer's round {} is refused: {}",
                round, why
            )
        })?;
        let commits: Vec<findings::Commit> = seen
            .iter()
            .map(|(commit, subject, files)| findings::Commit {
                commit: commit.clone(),
                subject: subject.clone(),
                files: files.clone(),
            })
            .collect();
        // A take-back has no answers, so no reason (the second look at #438): the way on is said.
        let way_on = if taking_back {
            ". A take-back has no answers, so every finding needs a fixup here: start a new session of the fixer, with --ignore-kept, to answer it again"
        } else {
            ""
        };
        findings::check(on, of_round, answers, &commits, &tests)
            .map(|_| ())
            .map_err(|why| format!("the fixer's round {} is refused: {}{}", round, why.join("; "), way_on))
    }
}

/// The files of the fixups taken back that their finding does not name (`findings::beyond_of`), where the round was not
/// checked whole: at a take-back, or before a commit refused (the second look at #438). Each is said, and for a plan they
/// are written as a signed commit `[fixer] <plan> round <n>` on its ref, as the answers of a round are. None, nothing.
#[allow(clippy::too_many_arguments)]
pub(crate) fn name_beyond(
    name: &str,
    root: &str,
    on: &str,
    job: Option<&str>,
    round: &str,
    of_round: &[findings::Finding],
    back: &view::Back,
    unattended: bool,
    err: &mut dyn Write,
) -> Result<(), String> {
    let mut commits = Vec::new();
    for (commit, subject) in &back.taken {
        commits.push(findings::Commit {
            commit: commit.clone(),
            subject: subject.clone(),
            files: findings::files_of(root, commit)?,
        });
    }
    let tests = match job {
        Some(job) => findings::tests_of(root, &stamps::read(root, job)?)?,
        None => Vec::new(),
    };
    let beyond = findings::beyond_of(on, of_round, &commits, &tests);
    if beyond.is_empty() {
        return Ok(());
    }
    for line in &beyond {
        let _ = writeln!(err, "{}: {}, which its finding does not name", name, line);
    }
    let Some(plan) = job else { return Ok(()) };
    // Signed as the session's stamp is: with `unattended` after a start with no person present (#650).
    let signing = stamps::ready_started(root, unattended)?;
    let ledger = stamps::read(root, plan)?;
    if let Some(why) = &ledger.broken {
        return Err(why.clone());
    }
    let copy = format!(
        "[fixer] {} round {}\n{}",
        plan,
        round,
        beyond.iter().map(|line| format!("{}\n", line)).collect::<String>()
    );
    let message = stamps::thread_message(root, plan, &copy)?;
    stamps::write(name, root, plan, &message, &stamps::Held::Fixer, &signing, err)
        .map(|_| ())
        .map_err(|why| {
            format!(
                "the files beyond their finding are not written on the plan's ref: {}",
                why
            )
        })
}

/// The check of the fixer's round (#406, `findings::check`), for the plan or the change `on`: the commits taken back, the
/// findings of its round, the reasons of its answers and the tester's tests of the plan's ref `job`. The lines that name
/// a fixup's file beyond its finding, or why the round is refused, in one line.
pub(crate) fn fixer_round(
    root: &str,
    on: &str,
    job: Option<&str>,
    of_round: &[findings::Finding],
    written: &brought::Written,
    back: &view::Back,
) -> Result<Vec<String>, String> {
    let mut commits = Vec::new();
    for (commit, subject) in &back.taken {
        commits.push(findings::Commit {
            commit: commit.clone(),
            subject: subject.clone(),
            files: findings::files_of(root, commit)?,
        });
    }
    let tests = match job {
        Some(job) => findings::tests_of(root, &stamps::read(root, job)?)?,
        None => Vec::new(),
    };
    let answers = written.change_comment.as_ref().ok().and_then(|text| text.as_deref());
    findings::check(on, of_round, answers, &commits, &tests).map_err(|why| why.join("; "))
}

/// Why the fixer's answers are held back after its session (#153), whole or the copy on the change alone, or neither.
/// Where a commit was refused, the round's commits are not all on the branch: nothing of the answers is written, as
/// before #658. Where commits came back and none was refused, `wb` pushes no branch (#658), so the change does not hold
/// them yet: the answers are written on the plan's ref all the same, `wb`'s own, and only their copy is held back, for a
/// person to post after the push. A fixer that commits nothing answers with reasons alone, and they are posted.
pub(crate) fn fix_held_back(back: &view::Back, issue: Option<&str>) -> brought::FixHeld {
    if back.refused_any() {
        return brought::FixHeld {
            whole: Some(
                "a commit of the fixer was refused, so its answers would name commits the branch does not hold"
                    .to_string(),
            ),
            copy: None,
        };
    }
    if back.taken.is_empty() {
        return brought::FixHeld::default();
    }
    let copy = match issue {
        None => "there is no plan, so there is no plan's branch to push the fixer's commits to, and its answers would name commits the change does not hold".to_string(),
        Some(_) => "wb pushes no branch, and the change does not hold the fixer's commits until a person pushes them: post it on the change after the push".to_string(),
    };
    brought::FixHeld {
        whole: None,
        copy: Some(copy),
    }
}

/// `wb start <role> <plan> --take-back` (#223): takes back the commits of the newest kept view of that role and
/// issue, through the checks of the end of a session (`view::take_back_later`), and starts and posts nothing. What it
/// will take is said first. Ends with 0 when all of the view was taken and it is removed, 1 when anything was refused
/// or left, 2 when it is used wrongly.
pub(crate) fn run_take_back(
    name: &str,
    role: &str,
    words: &Words,
    folder: Option<&Path>,
    state: Option<&Path>,
    err: &mut dyn Write,
) -> i32 {
    let others = words.print
        || words.stamp
        || words.parts
        || words.runner.is_some()
        || words.ignore_local
        || words.ignore_kept
        || words.ignore_held
        || words.ignore_no_must
        || words.values.iter().any(|(given, _)| *given != "plan");
    if others {
        return used(
            err,
            name,
            "'--take-back' is used with the role and the plan alone: it starts and posts nothing",
        );
    }
    let Some(issue) = words.get("plan") else {
        return used(
            err,
            name,
            "'--take-back' needs the plan: give it as the word after the role, or as '--plan'",
        );
    };
    if !prompt::is_plain_name(issue) {
        return used(err, name, &prompt::not_plain("plan"));
    }
    let found_root = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    let root = match found_root {
        Err(why) => {
            let _ = writeln!(err, "{}: {}.", name, why);
            return 2;
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "{}: this folder is not in a git repository. Watchbill is set up in one.",
                name
            );
            return 2;
        }
        Ok(Some(root)) => root,
    };
    let refuse = |err: &mut dyn Write, why: &str| refusal::limit(err, name, why);
    let Some(state) = state else {
        return refuse(err, "neither XDG_STATE_HOME nor HOME names an absolute folder, and the views are kept below the state folder of Watchbill");
    };
    // The last stamp of the plan with no end, of this role, whose session on this machine no longer runs (#718): where its
    // view is gone, its end is written: `brought` where its lines say that its work is in the plan (#751), else
    // `interrupted` where it was cut off. A round with no start here may still run on another machine, and is never ended
    // from here.
    let gone = clean::open_stamp(&root, issue)
        .filter(|open| open.role == role)
        .and_then(|open| clean::stopped(state, issue, &open.message).map(|start| (open, start)))
        .filter(|(_, start)| !start.there);
    if let Some((open, start)) = &gone {
        let brought = match start.brought(&root) {
            Ok(brought) => brought,
            Err(why) => return not_recorded(name, issue, open, &why, err),
        };
        if brought.is_some() || start.cut_off {
            let code = end_round(
                name,
                &root,
                issue,
                open,
                start,
                brought.as_ref(),
                "its view is gone",
                err,
            );
            if code != 0 {
                return code;
            }
            // The view is no longer there for `take_back_of` to append what was done (WB-MON-14).
            if let Err(error) = sessions::append_back(&start.folder, "take-back\nview: removed\n") {
                return refusal::limit(
                    err,
                    name,
                    format_args!(
                        "the end is recorded, but the lines of this take-back could not be written in {}: {}",
                        start.folder.display(),
                        error
                    ),
                );
            }
            return 0;
        }
    }
    let kept = match clean::find(state, role, issue) {
        Ok(kept) => kept,
        Err(why) => return refuse(err, &why),
    };
    let took = match take_back_of(name, &root, role, issue, &kept, view::TAKE_BACK, err) {
        Ok(took) => took,
        Err(code) => return code,
    };
    // `wb` pushes no branch (#658): the person pushes it, with the command said.
    push::after(
        &push::Ended {
            name,
            role,
            root: &root,
            branch: kept.view.branch_name(),
            back: &took.back,
        },
        err,
    );
    let code = took.code.max(end_after(name, &root, state, issue, &kept, &took, err));
    // The next step, where the planner's file came back onto the plan's ref (#299), and only where the take-back ends
    // with 0. A take-back writes no questions commit (#606): where the file holds questions, `wb answer` finds none yet
    // and `wb status` names no answer, so no hint is given for them.
    if let (0, Some(bytes)) = (code, &took.planned) {
        super::start::planner_hint(&root, issue, bytes, false, err);
    }
    code
}

/// Writes the end of the round of the view `kept` after its take-back `took`, where the round has none (WB-BUILD-466):
/// `brought` where this take-back or one before it brought its work into the plan, and `interrupted` where the session was
/// cut off and its view held nothing (WB-BUILD-516). `wb start --take-back` and `wb clean` both end a round through it, as
/// the last thing they write. Nothing is written for a round that has its end, for a view of
/// another stamp than the last, for a session that runs, or where nothing was brought and something was refused. The
/// status: 0 where nothing is left to record, else 1, said as a limit.
pub(crate) fn end_after(
    name: &str,
    root: &str,
    state: &Path,
    issue: &str,
    kept: &clean::ToTake,
    took: &TakenBack,
    err: &mut dyn Write,
) -> i32 {
    let Some((open, start)) = clean::unended(root, state, issue, &kept.session) else {
        return 0;
    };
    let back = &took.back;
    let now = !back.taken.is_empty() || back.file_written;
    if !now && (back.failed.is_some() || back.in_the_way) {
        return 0;
    }
    let mut brought = match start.brought(root) {
        Ok(brought) => brought,
        Err(why) => return not_recorded(name, issue, &open, &why, err),
    };
    // The lines of the start hold this take-back too, unless they could not be written: what they then give may not be
    // all that came before it.
    if now && !took.written {
        let brought = brought.get_or_insert_with(clean::Brought::default);
        brought.lost = true;
        for (commit, _) in &back.taken {
            if !brought.commits.contains(commit) {
                brought.commits.push(commit.clone());
            }
        }
    }
    if brought.is_none() && !(start.cut_off && took.code == 0) {
        return 0;
    }
    end_round(
        name,
        root,
        issue,
        &open,
        &start,
        brought.as_ref(),
        "its view held nothing to take back",
        err,
    )
}

/// Writes the end of the round of the stamp `open`, whose start here is `start`, on the plan's ref of `issue`, signed,
/// and pushes it. With `brought`, the commits a take-back brought onto the branch, oldest first, it is `brought`
/// (WB-BUILD-467): it names them, and, where the view went, the branch and the last of them, as the end of a session does;
/// not where it may not name all that was taken (`Brought::lost`), so that the tester's commits are not read as known
/// (WB-VIEW-246).
/// With none it is `interrupted` (WB-BUILD-516), for a round cut off here whose view `how`: gone, or held nothing; it names
/// no branch and no head, and where the lines of the start name commits that the branch does not hold, that is said first.
/// How long the session ran is not known, and neither says it. The end is said as recorded only once it is written and
/// pushed (the review of #752). It is not written over a questions commit that can still be pushed
/// by hand (WB-BUILD-517). 0 where it is written, else 1, said as a limit.
#[allow(clippy::too_many_arguments)]
fn end_round(
    name: &str,
    root: &str,
    issue: &str,
    open: &clean::Open,
    start: &clean::Stopped,
    brought: Option<&clean::Brought>,
    how: &str,
    err: &mut dyn Write,
) -> i32 {
    let role = issue::shown(&open.role);
    let again = format!("`wb start {} {} --take-back`", role, issue::shown(issue));
    let (word, place, taken) = match brought {
        None => {
            let _ = writeln!(
                err,
                "{}: {} round {} was cut off on this machine, and {}",
                name, role, open.round, how
            );
            if let (count @ 1.., Some(view)) = (start.taken().len(), &start.view) {
                let _ = writeln!(
                    err,
                    "{}: the lines of its start name {} {} taken back that {} does not hold",
                    name,
                    count,
                    if count == 1 { "commit" } else { "commits" },
                    view.branch_name()
                );
            }
            ("interrupted", String::new(), &[][..])
        }
        Some(brought) => {
            let gone = start
                .view
                .as_ref()
                .filter(|view| std::fs::symlink_metadata(&view.folder).is_err());
            let (place, why) = match gone {
                Some(_) if brought.lost => (
                    String::new(),
                    "not every commit taken from the view is known to be on the branch",
                ),
                Some(view) => {
                    let head = brought.commits.last().unwrap_or(&view.head);
                    (format!("branch: {}\nhead: {}\n", view.branch_name(), head), "")
                }
                None => (String::new(), "the view is kept"),
            };
            if place.is_empty() {
                let _ = writeln!(
                    err,
                    "{}: {}, so the end of the session names no branch and no head",
                    name, why
                );
            }
            (ends::BROUGHT, place, &brought.commits[..])
        }
    };
    if let Some(command) = clean::questions_by_hand(root, issue, &start.folder) {
        let full = stamps::full(issue);
        return refusal::limit(
            err,
            name,
            format_args!(
                "the end of the session is not recorded, so that its questions commit can still be pushed by hand: `{}`. Once it is pushed and {} holds it here (`git fetch origin {}:{}`), {} records the end",
                command, full, full, full, again
            ),
        );
    }
    let message = format!(
        "{}{}\n{}{}end: {}\n{}",
        stamps::END,
        open.commit,
        stamps::header(root, issue),
        place,
        word,
        ends::taken_lines(taken)
    );
    let written = stamps::ready(root)
        .and_then(|signing| stamps::write(name, root, issue, &message, &stamps::Held::End, &signing, err));
    match written {
        Ok(_) => {
            refusal::inform(
                err,
                format_args!(
                    "{}: the end of {} round {} is recorded as {}",
                    name, role, open.round, word
                ),
            );
            0
        }
        Err(why) => not_recorded(name, issue, open, &why, err),
    }
}

/// Says as a limit that the end of the round of the stamp `open` is not recorded, and `why`. The status, 1.
fn not_recorded(name: &str, issue: &str, open: &clean::Open, why: &str, err: &mut dyn Write) -> i32 {
    refusal::limit(
        err,
        name,
        format_args!(
            "the end of the session is not recorded: {}. Once that is mended, `wb start {} {} --take-back` records it",
            why.trim_end_matches('.'),
            issue::shown(&open.role),
            issue::shown(issue)
        ),
    )
}

/// What a take-back of a kept view did: what came back, the status it ends with (0 where all of the view was taken and
/// its lines written, else 1, each thing said as a limit), and the planner's file where it went on the plan's ref.
pub(crate) struct TakenBack {
    pub back: view::Back,
    pub code: i32,
    /// Whether its lines were written in the file `back` of the start.
    pub written: bool,
    pub planned: Option<Vec<u8>>,
}

/// Takes back the commits of the kept view `kept` of `role` for `issue` (#223), through the checks of the end of a
/// session (`view::take_back_later_of`): what will be taken is said first, and the lines of the take-back are appended
/// to the file `back` of its start. Nothing is pushed here, nor anywhere (#658): `wb start --take-back` and `wb clean`
/// say the commands, as the end of a session does (#657). What is said is said in the words of `verb`: `wb clean` brings
/// in (the review of #697). A view whose work all came back goes, as after a session. The error is the status of a
/// refusal said before anything was taken.
pub(crate) fn take_back_of(
    name: &str,
    root: &str,
    role: &str,
    issue: &str,
    kept: &clean::ToTake,
    verb: view::Verb,
    err: &mut dyn Write,
) -> Result<TakenBack, i32> {
    let refuse = |err: &mut dyn Write, why: &str| refusal::limit(err, name, why);
    // What may come back, as at the end of a session: by the issue's accepted file, or by the rule of the planner
    // or of a role with no plan's file (#202); never the build files of watchbill.yml. The rule is the one the
    // session ran under, as its stamp's `view:` says it: where the plan's file on its ref now gives another (#404),
    // nothing is taken.
    let file = if role == "planner" {
        None
    } else {
        match issue::for_prompt(Path::new(root), issue) {
            Ok(file) => file,
            Err(why) => return Err(refuse(err, &why)),
        }
    };
    let stamp_text = crate::bounded::read_plain(&kept.session.join("stamp"), crate::bounded::TEXT_CAP)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok());
    let stamped = stamp_text.as_deref().and_then(|text| {
        text.lines()
            .find_map(|line| line.strip_prefix("view: ").map(str::to_string))
    });
    let now = view_hash(role, file.as_ref());
    match stamped {
        Some(stamped) if stamped == now => {}
        Some(stamped) => {
            return Err(refuse(
                err,
                &format!(
                    "the stamp of the kept view says `view: {}`, and the plan's file on its ref gives `view: {}`: the rule its session ran under is not the one the plan's file gives now, so nothing is {}",
                    issue::shown(&stamped),
                    now,
                    verb.done
                ),
            ))
        }
        None => return Err(refuse(err, &format!("the stamp of the kept view has no line `view:` that can be read, so what may come back is not known, and nothing is {}", verb.done))),
    }
    let allowed = allowed_of(role, file.as_ref(), Some(issue));
    let (build_files, tests) = match starter::settings(root).and_then(|settings| {
        let build_files = issue::build_files_of(&settings)?.unwrap_or_default();
        issue::tests_of(&settings).map(|tests| (build_files, tests.unwrap_or_default()))
    }) {
        Ok(found) => found,
        Err(why) => return Err(refuse(err, &why)),
    };
    let freeze = match freeze_of(root, role, Some(issue), file.as_ref(), &kept.view.head, &tests) {
        Ok(found) => found,
        Err(why) => return Err(refuse(err, &why)),
    };
    // What will be taken, said first: the view, its role and round, each commit with its subject.
    let shown_view = issue::shown(&kept.view.folder.display().to_string());
    let taken = clean::taken_of(&kept.session);
    let (commits, more, left) = match view::work_left(root, &kept.view, &taken) {
        Ok(found) => (found.commits, found.more, found.uncommitted),
        Err(why) => {
            return Err(refuse(
                err,
                &format!(
                    "the view {} was not read, and nothing is {}: {}",
                    shown_view,
                    verb.done,
                    issue::shown(&why)
                ),
            ))
        }
    };
    // The count is the one `work_left` made: the commits named and the ones more.
    let total = commits.len() + more;
    match view::objects_readable(root, &kept.view) {
        Ok(()) => {}
        Err(why) => {
            return Err(refuse(
                err,
                &format!(
                    "the view {} was not read, and nothing is {}: {}",
                    shown_view,
                    verb.done,
                    issue::shown(&why)
                ),
            ))
        }
    };
    let _ = writeln!(
        err,
        "{}: will {} {}, kept by the {} round {}, onto {}:",
        name,
        verb.base,
        shown_view,
        issue::shown(role),
        kept.round,
        kept.view.branch_name()
    );
    for (commit, subject) in &commits {
        let _ = writeln!(err, "{}:   {} {}", name, view::short(commit), subject);
    }
    if commits.is_empty() {
        let _ = writeln!(
            err,
            "{}:   no commit{}",
            name,
            if taken.is_empty() {
                ""
            } else {
                ": every commit of the view was taken before"
            }
        );
    }
    if total > commits.len() {
        let _ = writeln!(err, "{}:   and {} more", name, total - commits.len());
    }
    for path in &left {
        let _ = writeln!(err, "{}:   uncommitted, and not taken: {}", name, issue::shown(path));
    }
    // A fixer's view is checked as the end of its session checks it (#406, the review of #438), against the findings of
    // its round on its change. Its answers went with its session, so every finding needs a fixup here.
    let change_of_stamp = stamp_text.as_deref().and_then(|text| {
        text.lines()
            .find_map(|line| line.strip_prefix("change: ").map(str::to_string))
    });
    let of_round = match (role, change_of_stamp.as_deref()) {
        ("fixer", Some(change)) if prompt::is_plain_name(change) => {
            match brought::findings_of(root, issue, change, &kept.round) {
                Ok(found) => found,
                Err(why) => {
                    return Err(refuse(
                        err,
                        &format!("the findings of the fixer's round could not be read, so nothing is {}: {}", verb.done, why),
                    ))
                }
            }
        }
        ("fixer", _) => {
            return Err(refuse(
                err,
                &format!("the stamp of the kept view names no change, so the findings of the fixer's round cannot be read, and nothing is {}", verb.done),
            ))
        }
        _ => Vec::new(),
    };
    let fixer_vet = fixer_vet(root, issue, Some(issue), &kept.round, &of_round, None, true);
    let vet: Option<&view::Vet> = if role == "fixer" { Some(&fixer_vet) } else { None };
    let list = kept.session.join("back");
    let mut back = view::take_back_later_of(
        name,
        root,
        &kept.view,
        &allowed,
        &build_files,
        &freeze,
        total,
        &taken,
        Some(&list),
        vet,
        verb,
        err,
    );
    // The fixups taken back are named where they go beyond their finding, and recorded, as at the end of a session
    // (the second look at #438).
    let mut beyond_failed = false;
    if role == "fixer" && !back.taken.is_empty() {
        if let Err(why) = name_beyond(
            name,
            root,
            issue,
            Some(issue),
            &kept.round,
            &of_round,
            &back,
            false,
            err,
        ) {
            refusal::limit(err, name, format_args!("{}", why));
            beyond_failed = true;
        }
    }
    // The planner's file goes on the plan's ref, as at the end of a session (#404); nothing goes on the branch. Where it
    // cannot be written, the view is still kept, and the file is not lost (the review of #548).
    let mut planned: Option<Vec<u8>> = None;
    if let (true, Some(file)) = (role == "planner", back.file.clone()) {
        let written = stamps::ready(root).and_then(|signing| {
            super::start::plan_file_on_ref(name, root, issue, kept.view.branch_name(), Some(&file), &signing, err)
        });
        match written {
            Ok(bytes) => {
                back.file_written = bytes.is_some();
                planned = bytes;
            }
            Err(why) => {
                refusal::limit(err, name, format_args!("{}", why));
                beyond_failed = true;
                if back.failed.is_none() {
                    back.failed = Some(why);
                }
            }
        }
    }
    let still = view::tidy(name, &kept.view, &back, verb, err);
    // A local change in the way of a branch checked out writes nothing (#299): the take-back is as if not run.
    let written = if back.in_the_way {
        Ok(())
    } else {
        sessions::append_back(&kept.session, &format!("take-back\n{}", back.text(still.as_deref())))
    };
    if let Err(error) = &written {
        let held = if back.taken.is_empty() {
            ""
        } else {
            "the commits are on the branch, but "
        };
        refusal::limit(
            err,
            name,
            format_args!(
                "{}the lines of this {} could not be written in {}: {}",
                held,
                verb.noun,
                kept.session.display(),
                error
            ),
        );
    }
    for (commit, _) in &back.taken {
        refusal::inform(
            err,
            format_args!(
                "{}: to see what the commit changes, run:\n  git show --stat {}",
                name, commit
            ),
        );
    }
    let code = if back.all_taken() && written.is_ok() && !beyond_failed {
        0
    } else {
        // not a refusal: each thing not taken and the lines not written is said above as a limit.
        1
    };
    Ok(TakenBack {
        back,
        code,
        written: written.is_ok(),
        planned,
    })
}
