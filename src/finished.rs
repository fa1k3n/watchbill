//! The final acceptance (#282): `wb accept <name>` where the plan's file is accepted accepts the work. A person says
//! that the work is as wanted, at any stage after a role has committed; the job is then done.
//!
//! The record is a signed commit on the plan's ref (#404), `[finished] <plan>`, its tree its parent's and its record
//! after the header. It names the head commit of the branch, who accepted and when, and the roles that did not run. It
//! holds while the tip of a branch of the plan is the commit it names: a later commit voids it. A signed tag on that
//! commit beside it is #235's. Nothing is written on the branch.
//!
//! The command refuses where a limit is not passed: an open question, a kept view holding work, no role that has
//! committed work, a change that touches classed code (a person is the verifier, `classed_code.verifier` of the rule
//! table), a file of the checkout that differs from the head of the plan's branch where that branch is checked out. The
//! work is the head of the plan's branch, read whatever branch is checked out (#299).

use std::io::Write;
use std::path::Path;

use crate::issue::{self, FOLDER};

/// The path the record of `issue` had on the plan's branch before #404, from the root of the repository: a branch that
/// still holds it holds it as a file of the plan's, not as work.
pub fn path_of(issue: &str) -> String {
    format!("{}/{}.finished", FOLDER, issue)
}

/// What the record says.
#[derive(Debug, PartialEq, Eq)]
pub struct Record {
    pub commit: String,
    pub by: String,
    pub time: String,
    pub not_run: Vec<String>,
}

pub(crate) fn is_object(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The record from its text, or none where a line it needs is not there.
pub fn parse(text: &str) -> Option<Record> {
    let value = |key: &str| text.lines().find_map(|line| line.strip_prefix(key)).map(str::to_string);
    let commit = value("commit: ").filter(|commit| is_object(commit))?;
    let not_run = value("not run: ")
        .map(|roles| roles.split(", ").map(str::to_string).collect())
        .unwrap_or_default();
    Some(Record {
        commit,
        by: value("by: ")?,
        time: value("time: ")?,
        not_run,
    })
}

/// The words that say the acceptance, as `wb accept` says it first and `wb status` says it: the commit by its first 12
/// digits, and the roles that did not run.
pub fn said(commit: &str, not_run: &[String]) -> String {
    let short: String = commit.chars().take(12).collect();
    if not_run.is_empty() {
        format!("the work {}", short)
    } else {
        format!("the work {} (not run: {})", short, not_run.join(", "))
    }
}

/// The text of the record of a `[finished]` commit's message: what follows the header, after its first blank line.
fn record_of(message: &str) -> String {
    message
        .replace("\r\n", "\n")
        .split_once("\n\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or_default()
}

/// The newest acceptance of the work of `issue` that counts on the plan's ref (#404), with its text. Its tag is not
/// looked at here.
pub fn newest(root: &str, issue: &str) -> Option<(Record, String)> {
    newest_with(root, issue, &crate::signers::load(root))
}

/// As `newest`, with the plan's ref read against `keys`, the list `signers::load` read in the same run (#565).
pub(crate) fn newest_with(root: &str, issue: &str, keys: &crate::signers::Keys) -> Option<(Record, String)> {
    newest_in(&crate::stamps::read_with(root, issue, keys).ok()?)
}

/// As `newest_with`, from the plan's ref already read as `ledger`.
pub(crate) fn newest_in(ledger: &crate::stamps::Ledger) -> Option<(Record, String)> {
    let entry = ledger
        .live()
        .filter(|entry| entry.kind == crate::stamps::Kind::Finished)
        .last()?;
    let body = record_of(&entry.message);
    parse(&body).map(|record| (record, body))
}

/// Whether the record names the tip of the ref `full`: the acceptance holds there, and no commit came after it.
pub fn names_tip(root: &str, record: &Record, full: &str) -> bool {
    crate::status::git(root, &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)])
        .is_some_and(|tip| String::from_utf8_lossy(&tip).trim() == record.commit)
}

/// The record that holds on the ref `full`, with its text: the newest on the plan's ref, which names the tip of `full`.
pub fn holding(root: &str, issue: &str, full: &str) -> Option<(Record, String)> {
    newest(root, issue).filter(|(record, _)| names_tip(root, record, full))
}

/// `wb accept <plan>` where the plan's file is accepted: 0 the work is accepted, 1 it is refused, 2 Watchbill is not
/// set up here. It says first which acceptance it writes, and refuses where one holds already. The acceptance is a
/// commit on the plan's ref (#404); with `commit` false (`--no-commit`) it is said, and neither made nor pushed.
pub fn accept(
    root: &str,
    issue: &str,
    commit: bool,
    state: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    const NAME: &str = "wb accept";
    let base = Path::new(root);
    if let Some(why) = issue::way_fault(base) {
        return crate::refusal::limit(err, NAME, format_args!("{}. Nothing read, nothing written.", why));
    }
    if crate::bounded::is_absent(&base.join(".watchbill").join("watchbill.yml")) {
        let _ = writeln!(
            err,
            "{}: .watchbill/watchbill.yml is not there. Watchbill is not set up in this repository.",
            NAME
        );
        return 2;
    }
    if let Err(why) = crate::starter::held(root) {
        return crate::refusal::limit(err, NAME, format_args!("{}. Nothing read, nothing written.", why));
    }
    if let Some(why) = issue::old_place(base, issue) {
        return crate::refusal::limit(err, NAME, format_args!("{}. Nothing written.", why));
    }
    let _ = commit;
    // The acceptance is also a signed tag (#235); without `.watchbill/signers` on the default branch it is refused (#323).
    let keys = crate::signers::load(root);
    match &keys {
        crate::signers::Keys::Fault(why) => {
            return crate::refusal::limit(
                err,
                NAME,
                format_args!("{}, so no acceptance counts. Nothing written.", why),
            )
        }
        crate::signers::Keys::List(list) => {
            // Where the key is that of `watchbill.signingkey` it must hold `accept` in the list, and is refused before the
            // tag is made (#340); where it is git's, the tag is made and checked, as it was.
            if let Err(why) = crate::signers::accept_ready(root, crate::signers::ACCEPTANCE_SIGNED, list) {
                return crate::refusal::limit(
                    err,
                    NAME,
                    format_args!("{}. Nothing written.", why.trim_end_matches('.')),
                );
            }
        }
        crate::signers::Keys::Missing(_) => {
            let why = crate::signers::missing(&keys, "accept").unwrap_or_default();
            return crate::refusal::limit(err, NAME, format_args!("{}. Nothing written.", why));
        }
    }
    // The plan's branch is known by the pattern `branch` (#157).
    let pattern = match crate::prompt::pattern_of(root, "branch") {
        Ok(Some(pattern)) if pattern.contains(issue::PLAN_WORD) => pattern,
        Ok(_) => {
            return crate::refusal::limit(
                err,
                NAME,
                format_args!("watchbill.yml has no pattern `branch` with {{plan}}, so the branch of the plan is not known. Nothing written."),
            )
        }
        Err(why) => {
            return crate::refusal::limit(
                err,
                NAME,
                format_args!(
                    "{}. Nothing written.",
                    why.to_string()
                        .replace(&format!("{}/", root.trim_end_matches('/')), "")
                        .trim_end_matches('.')
                ),
            )
        }
    };
    let signing = match crate::stamps::ready_for_finished(root) {
        Ok(signing) => signing,
        Err(why) => return crate::refusal::limit(err, NAME, format_args!("{}. Nothing written.", why)),
    };
    let seen = match crate::status::inspect(root, issue, state) {
        Ok(seen) => seen,
        Err(why) => return crate::refusal::limit(err, NAME, format_args!("{}. Nothing written.", why)),
    };
    // The work is the head of the plan's branch as `wb status` shows it (#299): the first of the plan's branches in the
    // flow, its own before the one at `origin`; where none is in the flow, the one the pattern names. It is read whatever branch is checked out, and the checkout plays
    // no part but where it is that branch.
    let branch = seen
        .branch
        .clone()
        .unwrap_or_else(|| pattern.replace(issue::PLAN_WORD, &crate::plan::branch_word(root, issue)));
    // The work is that of a branch of this repository, as a start runs on one: a branch only at `origin` is not
    // accepted under the local name (the review of #602).
    let full = format!("refs/heads/{}", branch);
    let there = |full: &str| {
        crate::status::git(root, &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)]).is_some()
    };
    if !there(&full) {
        let why = if there(&format!("refs/remotes/origin/{}", branch)) {
            format!(
                "no local branch is named {}, the branch of plan {}: it is only at origin, and the work accepted is that of a branch of this repository, as a start runs on one. Nothing written. Make it with `git branch {} origin/{}`",
                issue::shown(&branch),
                issue::shown(issue),
                branch,
                branch
            )
        } else {
            format!(
                "the branch of plan {}, {}, is not there, so there is no work to accept. Nothing written.",
                issue::shown(issue),
                issue::shown(&branch)
            )
        };
        return crate::refusal::limit(err, NAME, why);
    }
    let Some(head) = crate::status::git(root, &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", full)])
        .map(|head| String::from_utf8_lossy(&head).trim().to_string())
        .filter(|head| is_object(head))
    else {
        return crate::refusal::limit(
            err,
            NAME,
            format_args!(
                "git gave no head of the branch {}. Nothing written.",
                issue::shown(&branch)
            ),
        );
    };
    // Where the plan's branch is checked out, here or in another worktree, that checkout is the work: a file of it that
    // differs from its head stops the acceptance, named (#299; the review of #602, as the take-back counts a worktree).
    // On another branch a local change is not in the plan's work.
    let checkout = if issue::current_branch(root).is_some_and(|current| format!("refs/heads/{}", current) == full) {
        Some((root.to_string(), None))
    } else {
        match crate::view::checked_out_elsewhere(root, &full) {
            Ok(found) => found.map(|tree| (tree.clone(), Some(tree))),
            Err(why) => {
                return crate::refusal::limit(
                    err,
                    NAME,
                    format_args!(
                        "the worktrees of the repository could not be read, to know whether {} is checked out in one: {}. Nothing written.",
                        issue::shown(&branch),
                        why
                    ),
                )
            }
        }
    };
    if let Some((folder, tree)) = checkout {
        let wherein = tree
            .map(|tree| format!(" in the worktree {}", issue::shown(&tree)))
            .unwrap_or_default();
        match crate::status::git(
            &folder,
            &["status", "--porcelain=v1", "-z", "--no-renames", "--untracked-files=no"],
        ) {
            Some(changed) if changed.is_empty() => {}
            Some(changed) => {
                let named: Vec<String> = changed
                    .split(|byte| *byte == 0)
                    .filter_map(|entry| entry.get(3..))
                    .filter(|path| !path.is_empty())
                    .map(|path| issue::shown(&String::from_utf8_lossy(path)))
                    .collect();
                return crate::refusal::limit(
                    err,
                    NAME,
                    format_args!(
                        "{} is checked out{}, and a file of the checkout differs from its head, and the work is accepted as the history has it: {}. Commit it or put it away. Nothing written.",
                        issue::shown(&branch),
                        wherein,
                        named.join(", ")
                    ),
                );
            }
            None => {
                return crate::refusal::limit(
                    err,
                    NAME,
                    format_args!("git could not say what the checkout{} holds. Nothing written.", wherein),
                )
            }
        }
    }
    if let Some((record, _)) = holding(root, issue, &full) {
        return crate::refusal::limit(
            err,
            NAME,
            format_args!(
                "{} is accepted already, and holds while no commit comes after it: to accept the work again, commit after it on the branch and run wb accept again. Nothing written.",
                said(&record.commit, &record.not_run)
            ),
        );
    }
    if !seen
        .roles
        .iter()
        .any(|role| crate::clean::COMMIT_ROLES.contains(&role.as_str()))
    {
        return crate::refusal::limit(
            err,
            NAME,
            format_args!(
                "no role has committed work on the branch {} (no tester, coder or fixer stamp counts for plan {}), so there is no work to accept. Nothing written.",
                issue::shown(&branch),
                issue::shown(issue)
            ),
        );
    }
    if !seen.questions.is_empty() {
        let said: String = seen
            .questions
            .iter()
            .map(|name| format!("\n  - {}", issue::shown(name)))
            .collect();
        return crate::refusal::limit(
            err,
            NAME,
            format_args!(
                "plan {} has a question that no answer has closed. Nothing written. Answer them first:{}",
                issue::shown(issue),
                said
            ),
        );
    }
    if let Some(state) = state {
        let found = crate::clean::scan(root, state, issue);
        if !found.is_empty() {
            return crate::refusal::limit(
                err,
                NAME,
                format_args!("{}\nNothing written.", crate::clean::refusal(issue, &found)),
            );
        }
    }
    let classed = match crate::starter::classed(root) {
        Ok(classed) => classed,
        Err(why) => return crate::refusal::limit(err, NAME, format_args!("{}. Nothing written.", why)),
    };
    // The rule table of revision 1 has one rule on classed code, WB-RULE-5: a person is the verifier. This follows it by
    // hand until the table has more than one rule.
    let touched = crate::prompt::touched_text(root, &classed, Some(&branch), Some(issue));
    if touched != "none" {
        return crate::refusal::limit(
            err,
            NAME,
            format_args!(
                "the change of the branch {} touches classed code, or whether it does cannot be told, and the rule table needs a person as verifier (`classed_code.verifier` of the rule table), which no accept passes: {}. Nothing written.",
                issue::shown(&branch),
                touched.replace('\n', ", ")
            ),
        );
    }
    let (user, email) = match issue::git_value(root, "user.name")
        .and_then(|name| issue::git_value(root, "user.email").map(|email| (name, email)))
    {
        Ok(identity) => identity,
        Err(why) => return crate::refusal::limit(err, NAME, format_args!("{} Nothing written.", why)),
    };
    let Ok(seconds) = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
    else {
        return crate::refusal::limit(
            err,
            NAME,
            format_args!("the clock of this machine reads before 1970 or cannot be read. Nothing written."),
        );
    };
    let not_run: Vec<String> = issue::ROLES
        .iter()
        .filter(|role| !seen.roles.iter().any(|ran| ran == *role))
        .map(|role| role.to_string())
        .collect();
    let mut body = format!(
        "commit: {}\nby: {} <{}>\ntime: {}\n",
        head,
        user,
        email,
        crate::prompt::utc(seconds)
    );
    if !not_run.is_empty() {
        body.push_str(&format!("not run: {}\n", not_run.join(", ")));
    }
    crate::refusal::detail(out, format_args!("{}: accepting {}", NAME, said(&head, &not_run)));
    crate::refusal::detail(
        out,
        format_args!(
            "{}: the work is the head of the branch {}, whatever branch is checked out",
            NAME,
            issue::shown(&branch)
        ),
    );
    // `--no-commit` keeps git's meaning (the review of #548): no commit is made and nothing is pushed. What would be
    // written is said, and the plan is not done.
    if !commit {
        let _ = writeln!(
            out,
            "{}: would write the acceptance on {}:\n{}{}: --no-commit: nothing is written, nothing is pushed, and the work is not accepted. Run `wb accept {}` to write it.",
            NAME,
            crate::stamps::full(issue),
            body,
            NAME,
            issue::shown(issue)
        );
        return 0;
    }
    // The signed tag on the commit the record names, made and checked before the record is written (#235).
    let mut tag: Option<(String, String)> = None;
    if let crate::signers::Keys::List(_) = &keys {
        let made = crate::signers::tag_of(crate::signers::FINISHED_TAGS, issue, body.as_bytes());
        if let Err(why) = crate::signers::make(
            root,
            &keys,
            NAME,
            &made,
            "commit",
            &head,
            &crate::signers::work_message(issue, &body),
            out,
        ) {
            return crate::refusal::limit(err, NAME, format_args!("{}. Nothing written.", why));
        }
        let object = crate::signers::object_of(root, &made).unwrap_or_default();
        tag = Some((made, object));
    }
    let unmake = |tag: &Option<(String, String)>| {
        if let Some((made, object)) = tag {
            crate::signers::unmake(root, made, object);
        }
    };
    let message =
        match crate::stamps::thread_message(root, issue, &format!("{}{}\n{}", crate::stamps::FINISHED, issue, body)) {
            Ok(message) => message,
            Err(why) => {
                unmake(&tag);
                return crate::refusal::limit(
                    err,
                    NAME,
                    format_args!("the acceptance is not written: {}. Nothing written.", why),
                );
            }
        };
    crate::refusal::detail(
        out,
        format_args!(
            "{}: will write the acceptance on {}:\n{}",
            NAME,
            crate::stamps::full(issue),
            body
        ),
    );
    let _ = out.flush();
    crate::interrupt::writing();
    if let Err(why) = crate::stamps::write(
        NAME,
        root,
        issue,
        &message,
        &crate::stamps::Held::Finished,
        &signing,
        err,
    ) {
        unmake(&tag);
        return crate::refusal::limit(err, NAME, format_args!("{}", why));
    }
    crate::refusal::inform_detail(
        out,
        format_args!("{}: the work of plan {} is accepted.", NAME, issue::shown(issue)),
    );
    if let Some((made, _)) = &tag {
        // Pushed as `wb start` pushes its stamps (#708): `-q` leaves out the line of a push that holds, and not the command
        // that pushes the tag where it is not pushed.
        let left = if not_run.is_empty() {
            String::new()
        } else {
            format!(" (not run: {})", not_run.join(", "))
        };
        let accepted = format!(
            "the work {} of {}{}",
            crate::stamps::short_hash(&head),
            crate::plan::called(root, issue),
            left
        );
        let record = crate::stamps::full(issue);
        return issue::push_tag(NAME, root, &accepted, made, Some(&record), out, err);
    }
    0
}
