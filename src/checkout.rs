//! `wb checkout` (#366): moves a plan back to where a session left it, as `git checkout <commit>` does, by one signed
//! commit on the plan's ref, `[checkout] <the session's stamp>`. Nothing is undone and nothing is deleted: what was
//! written after the session stays on the ref, kept, and counts again where a later checkout comes back to it
//! (`stamps::Ledger::take_back_checkouts`). It moves no branch.
//!
//! The end of each session is recorded by `wb start` (`stamps::Kind::End`): the branch and the head the take-back left.
//! A checkout reads only those records, never the notes of #237, which are unsigned. Where the session is not the last
//! of its branch, the next start makes a new line from its head: the pattern `branch` with `-<n>` added (`next_line`).
//!
//! For a change with no plan, whose stamps are comments, the checkout is the comment `[checkout] <role> round <n>`,
//! posted by `change_comment`, and no branch is made.

use std::io::Write;

use crate::stamps::{self, Ended, Next};
use crate::{prompt, starter};

/// The fewest hex digits that name a session.
pub const SHORTEST: usize = 7;

/// Where the checkout is written: a plan, or a change with no plan and the role and round of its session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On<'a> {
    Plan(&'a str),
    Change(&'a str, &'a str, u64),
}

/// Whether `given` can name a session: 7 to 64 lower-case hex digits.
pub fn is_session(given: &str) -> bool {
    (SHORTEST..=64).contains(&given.len()) && given.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The one session of `sessions` that `given`, a whole hash or a prefix of one, names; else why not, in words: none
/// starts with it, or more than one does, and then each is named.
pub fn find(sessions: &[String], given: &str) -> Result<String, String> {
    let found: Vec<&String> = sessions.iter().filter(|session| session.starts_with(given)).collect();
    match found.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(format!("no session starts with {}", given)),
        many => Err(format!(
            "{} sessions start with {}: {}. Give more of the hash",
            many.len(),
            given,
            many.iter().map(|one| one.as_str()).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// The start of the branch of `plan` by the pattern `branch` of `watchbill.yml`, `plan-<plan>` where there is none.
fn start_of(root: &str, plan: &str) -> Result<String, String> {
    let pattern = prompt::pattern_of(root, "branch")
        .map_err(|why| why.to_string())?
        .unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string());
    Ok(pattern.replace(crate::issue::PLAN_WORD, plan))
}

/// The commit `full` names in the checkout at `root`, where it is there.
fn tip(root: &str, full: &str) -> Option<String> {
    crate::signers::git(
        root,
        &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)],
        None,
    )
    .ok()
    .map(|printed| String::from_utf8_lossy(&printed).trim().to_string())
    .filter(|commit| !commit.is_empty())
}

/// Where the next start of a plan goes, once a checkout counts on its ref (#366).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The branch the next start goes on.
    pub branch: String,
    /// Where it is a new line: the session it is made from, the head it left, and the branch it left it on.
    pub from: Option<Ended>,
    /// Whether the branch of a new line is there, at the head it is made from.
    pub made: bool,
}

/// The new line made from `from`: the pattern's branch with `-<n>` added, the lowest `n` from 2 that no stamp or end
/// on the ref names and that is no branch here or at `origin`, unless it is a branch here at the head it is made from.
fn new_line(root: &str, plan: &str, ledger: &stamps::Ledger, from: &Ended) -> Result<Line, String> {
    let start = start_of(root, plan)?;
    let named = ledger.branches();
    for n in 2..10_000u32 {
        let name = format!("{}-{}", start, n);
        if named.contains(&name) || tip(root, &format!("refs/remotes/origin/{}", name)).is_some() {
            continue;
        }
        match tip(root, &format!("refs/heads/{}", name)) {
            None => {
                return Ok(Line {
                    branch: name,
                    from: Some(from.clone()),
                    made: false,
                })
            }
            Some(at) if at == from.head => {
                return Ok(Line {
                    branch: name,
                    from: Some(from.clone()),
                    made: true,
                })
            }
            Some(_) => continue,
        }
    }
    Err(format!("no name for a new line of {} is free", start))
}

/// Where the next start of `plan` goes, from the records on its ref (#366): none where no checkout counts there, and
/// the pattern `branch` says it, as before.
pub fn next_line(root: &str, plan: &str, ledger: &stamps::Ledger) -> Result<Option<Line>, String> {
    match ledger.next() {
        None => Ok(None),
        Some(Next::On(branch)) => Ok(Some(Line {
            branch,
            from: None,
            made: false,
        })),
        Some(Next::New(from)) => new_line(root, plan, ledger, &from).map(Some),
    }
}

/// The lines `wb status <plan>` says of a checkout (#366): the session the plan is at, each session kept after it, and
/// where the next start goes. None where no checkout counts.
pub fn said(root: &str, plan: &str, ledger: &stamps::Ledger) -> Vec<String> {
    let Some(at) = ledger.checked_out() else {
        return Vec::new();
    };
    let role_round = |session: &str| {
        ledger
            .stamp_of(session)
            .and_then(|entry| starter::role_and_round("[stamp] ", &entry.first))
            .map(|(role, round)| format!("{} round {}", role, round))
            .unwrap_or_default()
    };
    let mut lines = vec![format!(
        "checked out: {} {}, on {} at {}",
        stamps::short_hash(&at.session),
        role_round(&at.session),
        crate::issue::shown(&at.branch),
        stamps::short_hash(&at.head)
    )];
    for entry in ledger
        .entries
        .iter()
        .filter(|entry| entry.gone.is_some() && entry.kind == stamps::Kind::Stamp)
    {
        let on = ledger
            .end_of(&entry.commit)
            .map(|ended| format!(", on {}", crate::issue::shown(&ended.branch)))
            .unwrap_or_default();
        lines.push(format!(
            "after it, kept: {} {}{}",
            stamps::short_hash(&entry.commit),
            role_round(&entry.commit),
            on
        ));
    }
    match next_line(root, plan, ledger) {
        Ok(Some(Line { branch, from: None, .. })) | Ok(Some(Line { branch, made: true, .. })) => {
            lines.push(format!("next start: on {}", crate::issue::shown(&branch)))
        }
        Ok(Some(Line {
            branch,
            from: Some(from),
            ..
        })) => lines.push(format!(
            "next start: makes {} from {}",
            crate::issue::shown(&branch),
            stamps::short_hash(&from.head)
        )),
        Ok(None) => {}
        Err(why) => lines.push(format!("next start: {}", why)),
    }
    lines
}

/// The header of a commit `wb` writes on the plan's ref of `plan` after a session's records: `plan:`, the `job:` lines
/// of the plan as it is, and `base:`, as a marker holds them.
pub fn header(root: &str, plan: &str) -> String {
    let jobs = crate::plan::source_hashes(root, plan);
    let job_lines: String = if jobs.is_empty() {
        "job: none\n".to_string()
    } else {
        jobs.iter().map(|job| format!("job: {}\n", job)).collect()
    };
    format!("{}\n{}{}", stamps::issue_line(plan), job_lines, stamps::base_line(root))
}

/// Makes the branch `name` at `head` in the checkout at `root`, as the person: `git branch`, which never moves a branch
/// that is there. What git said goes to `err`.
pub fn make_branch(root: &str, name: &str, head: &str, err: &mut dyn Write) -> Result<(), String> {
    let output = std::process::Command::new("git")
        .args(["branch", "--no-track", name, head])
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| format!("git could not be run: {}", error))?;
    for said in [&output.stdout, &output.stderr] {
        for line in String::from_utf8_lossy(said).lines() {
            let _ = writeln!(err, "  {}", crate::issue::shown(line));
        }
    }
    match output.status.code() {
        Some(0) => Ok(()),
        Some(code) => Err(format!("git branch ended with {}", code)),
        None => Err("git branch was ended by a signal".to_string()),
    }
}

/// What is said of the line a new line leaves (#366): it stays as it is, with its change, and `wb` closes nothing.
pub fn old_line_said(old: &str) -> String {
    format!(
        "the line of {} stays as it is, with its change: that change may be closed, and wb closes nothing. Deleting the branch is the person's, with git or at the git server",
        crate::issue::shown(old)
    )
}

/// `wb checkout` of `session` (7 to 64 hex digits, or for a change the role and round of its stamp) in the repository
/// at `root`: 0 the checkout is written, 1 it was refused or the posting failed.
pub fn checkout(root: &str, on: On, session: &str, err: &mut dyn Write) -> i32 {
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, "wb checkout", why);
    // A plan whose work is accepted, or merged, is not moved back by a checkout (#282).
    if let On::Plan(plan) = on {
        if let Some(why) = crate::status::done_of(root, plan) {
            return limit(
                err,
                format!(
                    "plan {} is done: {}, and there is no going back by a checkout. Nothing is written.",
                    crate::issue::shown(plan),
                    why
                ),
            );
        }
    }
    if let Err(why) = starter::held(root) {
        return limit(err, format!("{}.", why));
    }
    match on {
        On::Plan(plan) => on_ref(root, plan, session, err),
        On::Change(change, role, round) => on_change(root, change, role, round, err),
    }
}

/// The checkout of a plan: a commit on its ref after the records, signed and pushed as a stamp is. Its copy is posted
/// by `issue_comment`, where `watchbill.yml` has it and the plan posts; `wb` never reads it back.
fn on_ref(root: &str, plan: &str, given: &str, err: &mut dyn Write) -> i32 {
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, "wb checkout", why);
    if !prompt::is_plain_name(plan) {
        return limit(err, format!("'{}' is not the name of a plan.", plan.escape_debug()));
    }
    // A plan of `wb plan` posts nothing to the tracker (#365).
    let quiet_plan = crate::plan::posts_nothing(root, plan);
    let post = match prompt::pattern_of(root, "issue_comment") {
        Ok(_) if quiet_plan => None,
        Ok(post) => post,
        Err(why) => return limit(err, format!("{}", why)),
    };
    let signing = match stamps::ready(root) {
        Ok(signing) => signing,
        Err(why) => return limit(err, format!("{}. Nothing is written.", why)),
    };
    let ledger = match stamps::read(root, plan) {
        Ok(ledger) => ledger,
        Err(why) => return limit(err, format!("{}.", why)),
    };
    // A plan's ref that is not as `wb` writes it (#327): nothing is written after it until a person repairs it.
    if let Some(why) = &ledger.broken {
        return limit(err, format!("{}. Nothing is written.", why));
    }
    let session = match find(&ledger.sessions(), given) {
        Ok(session) => session,
        Err(why) => {
            return limit(
                err,
                format!(
                    "{} on {}: `wb log {} --oneline` lists them. Nothing is written.",
                    why, ledger.full, plan
                ),
            )
        }
    };
    let Some(ended) = ledger.end_of(&session) else {
        // An end with no branch and no head is one whose view was kept (#415): it is recorded, and names no place.
        let why = if ledger.has_end(&session) {
            "its end names no branch and no head: the view was kept when it ended, so what it did is not all on a branch and wb checkout cannot go back to it"
        } else {
            "its end is not recorded: it is a session of 0.12.0 or before, or one that did not end, so where it left the branch is not known"
        };
        return limit(
            err,
            format!(
                "the session {} is on {}, and {}. Nothing is written.",
                session, ledger.full, why
            ),
        );
    };
    let marker = format!("{}{}\n{}", stamps::CHECKOUT, session, header(root, plan));
    let _ = write!(
        err,
        "wb checkout: will write on {}:\n{}After it, nothing written after the session {} counts: it is kept on the ref, and nothing is deleted. wb checkout moves no branch.\n",
        ledger.full,
        marker,
        stamps::short_hash(&session)
    );
    let commit = match stamps::write(
        "wb checkout",
        root,
        plan,
        &marker,
        &stamps::Held::Checkout,
        &signing,
        err,
    ) {
        Ok((commit, _)) => commit,
        Err(why) => return limit(err, format!("{}.", why)),
    };
    match post {
        None if quiet_plan => {
            let _ = writeln!(
                err,
                "{}: the checkout is the commit on {}.",
                crate::plan::posts_nothing_said("wb checkout", "checkout", plan),
                ledger.full
            );
        }
        None => {
            let _ = writeln!(err, "wb checkout: watchbill.yml has no `issue_comment`, so no copy of the checkout is posted: the checkout is the commit on {}.", ledger.full);
        }
        Some(line) => {
            // The copy names the commit it copies (#240), and is said as it will be posted.
            let copy = stamps::with_commit(&marker, &commit);
            let _ = write!(
                err,
                "wb checkout: will post on issue {}, by `issue_comment` of watchbill.yml, a copy of the checkout:\n{}",
                plan, copy
            );
            match starter::run(
                root,
                "issue_comment",
                &line.replace("{issue}", plan),
                Some(copy.as_bytes()),
            ) {
                Ok(said) => {
                    let _ = err.write_all(&said);
                }
                Err(why) => {
                    return limit(
                        err,
                        format!(
                            "{}. The checkout is on {}; its copy may not be posted.",
                            why, ledger.full
                        ),
                    )
                }
            }
        }
    }
    // Where the next start goes, read again with the checkout on the ref.
    let next = stamps::read(root, plan).and_then(|ledger| next_line(root, plan, &ledger));
    match next {
        Ok(Some(Line {
            from: Some(from),
            branch,
            made: false,
        })) => {
            let _ = writeln!(
                err,
                "wb checkout: the plan is where the session {} left {}, at {}. The next start makes the branch {} from there; {}.",
                stamps::short_hash(&session),
                crate::issue::shown(&ended.branch),
                stamps::short_hash(&ended.head),
                crate::issue::shown(&branch),
                old_line_said(&from.branch)
            );
        }
        Ok(Some(Line { branch, .. })) => {
            let _ = writeln!(
                err,
                "wb checkout: the plan is where the session {} left {}, at {}. The next start goes on on {}.",
                stamps::short_hash(&session),
                crate::issue::shown(&ended.branch),
                stamps::short_hash(&ended.head),
                crate::issue::shown(&branch)
            );
        }
        Ok(None) => {}
        Err(why) => {
            let _ = writeln!(err, "wb checkout: where the next start goes cannot be told: {}.", why);
        }
    }
    0
}

/// The checkout of a change with no plan: the comment `[checkout] <role> round <n>`, after the last `[stamp] <role>
/// round <n>` that counts in its comments, posted by `change_comment`. No branch is made.
fn on_change(root: &str, change: &str, role: &str, round: u64, err: &mut dyn Write) -> i32 {
    let limit = |err: &mut dyn Write, why: String| crate::refusal::limit(err, "wb checkout", why);
    let mut commands = Vec::new();
    for key in ["change_comments", "change_comment"] {
        match prompt::pattern_of(root, key) {
            Ok(Some(line)) if prompt::is_plain_name(change) => commands.push(line.replace("{change}", change)),
            Ok(Some(_)) => {
                return limit(
                    err,
                    format!("'{}' is not a plain name that fills `{}`.", change.escape_debug(), key),
                )
            }
            Ok(None) => {
                return limit(
                    err,
                    format!("watchbill.yml has no `{}`. Add the line (see the README).", key),
                )
            }
            Err(why) => return limit(err, format!("{}", why)),
        }
    }
    let printed = match starter::run(root, "change_comments", &commands[0], None) {
        Ok(printed) => printed,
        Err(why) => return limit(err, why),
    };
    let stamps = starter::stamps_in(&String::from_utf8_lossy(&printed));
    if !stamps.iter().any(|(name, n)| name == role && *n == round) {
        return limit(
            err,
            format!(
                "there is no `[stamp] {} round {}` that still counts on change {} (from `change_comments` of watchbill.yml), so there is no session to go back to.",
                role, round, change
            ),
        );
    }
    let marker = format!("{}{} round {}\n", stamps::CHECKOUT, role, round);
    let _ = write!(
        err,
        "wb checkout: will post on change {}, by `change_comment` of watchbill.yml:\n{}After the stamp `{} round {}`, no stamp, question or answer before this marker counts. Nothing is deleted, and no branch is made.\n",
        change, marker, role, round
    );
    match starter::run(root, "change_comment", &commands[1], Some(marker.as_bytes())) {
        Ok(said) => {
            let _ = err.write_all(&said);
        }
        Err(why) => return limit(err, format!("{}. The marker may not be posted.", why)),
    }
    0
}
