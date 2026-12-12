//! The findings of the reviewer and the fixups of the fixer (#406).
//!
//! The reviewer writes its findings, each starting with its number and its level: `<n>. must`, `<n>. note`, or, in
//! round 2, `<n>. open` for one that is still open, and the rest of it on lines indented under it. A finding's name is `<plan>.review.f<n>`, with the change in place of
//! the plan where there is none. `wb` posts them on the change under the first line `[reviewer] <plan> round <r> f1 f2 …`,
//! which names each.
//!
//! The fixer answers every finding of its round: by a fixup, a commit whose subject is `fixup: <plan>.review.f<n>`, as
//! `git commit --fixup` names the commit it mends, or by a reason, a line `<plan>.review.f<n>: reason: <words>` of its
//! answers. After the session, and before anything of it is put on the branch, `wb` checks its commits, in code, and
//! so does a take-back of its view:
//!
//! - every commit of the session is a fixup of a finding of the round;
//! - every finding of the round has a fixup that changes a file, or a reason;
//!
//! A fixup that changes a path of the tester or under `tests` is refused earlier by the freeze of the take-back
//! (WB-VIEW-181), whatever its finding names; this check neither refuses nor names it.
//!
//! Where one of these does not hold, the round is refused as a limit, naming the finding or the file: no commit of it
//! comes back onto the branch, the view is kept, nothing is pushed and the answers are not posted. A file of a fixup
//! that its finding does not name, and that is not a test, is not refused: it is named in the answers, `beyond:
//! <finding> <commit> <path>`, so that it is never let through without a word. For a plan, the answers are written as
//! a signed commit on the plan's ref, its first line `[fixer] <plan> round <r>`, and the comment on the change is its
//! copy. The plan's `changes` hold every file that comes back, as the take-back checks.
//!
//! A finding names a file where its text holds the path whole: at the start of the text or after a space, a backtick, a
//! quote or a bracket, and at its end or before one of those, a colon, a comma or a full stop.

/// The levels a finding is written with.
pub const LEVELS: [&str; 3] = ["must", "note", "open"];

/// The tag of the first line of a reviewer's comment. `[review] `, as `wb` wrote it until 0.13.0, is not read (#656).
const REVIEWER_TAG: &str = "[reviewer] ";

/// One finding of a reviewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub number: u64,
    pub level: String,
    /// The whole of it, from its first line to the next finding.
    pub text: String,
}

impl Finding {
    /// Its whole name: `209.review.f3`.
    pub fn name(&self, on: &str) -> String {
        name_of(on, self.number)
    }
}

/// The name of finding `number` of `on`, the plan or the change.
pub fn name_of(on: &str, number: u64) -> String {
    format!("{}.review.f{}", on, number)
}

/// The number and the level of a line that starts a finding: `<n>. <level>`, then the end, a space, a colon or a
/// full stop.
fn starts(line: &str) -> Option<(u64, String)> {
    let (digits, rest) = line.split_once(". ")?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) || digits.starts_with('0') {
        return None;
    }
    let level = LEVELS.iter().find(|level| {
        rest.strip_prefix(**level)
            .is_some_and(|after| after.is_empty() || after.starts_with([' ', ':', '.', '\r']))
    })?;
    Some((digits.parse().ok()?, level.to_string()))
}

/// Whether a line is numbered as a finding or an outcome is, `<n>. ` then anything: it ends the finding before it.
fn numbered(line: &str) -> bool {
    line.split_once(". ")
        .is_some_and(|(digits, _)| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
}

/// The findings of a text a reviewer wrote, in order (the review of #438). A finding is its line `<n>. <level>` and the
/// lines indented under it; a blank line goes on with it only where an indented line follows. It ends at the next
/// numbered line of any kind (`1. fixed` too), at a line that is not indented, or at a heading. A number written twice
/// is a finding once, as it was first written.
pub fn findings_in(text: &str) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    let mut current: Option<Finding> = None;
    // The blank lines met under a finding, kept only where an indented line follows them.
    let mut blanks = 0;
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        if let Some((number, level)) = starts(line) {
            found.extend(current.take());
            blanks = 0;
            current = Some(Finding {
                number,
                level,
                text: format!("{}\n", line),
            });
            continue;
        }
        if current.is_none() {
            continue;
        }
        if line.trim().is_empty() {
            blanks += 1;
            continue;
        }
        // An indented numbered line or heading ends it too (the second look at #438).
        let indented = line.starts_with([' ', '\t']);
        let bare = line.trim_start();
        if !indented || numbered(bare) || bare.starts_with('#') {
            found.extend(current.take());
            blanks = 0;
            continue;
        }
        if let Some(finding) = current.as_mut() {
            finding.text.push_str(&"\n".repeat(blanks));
            finding.text.push_str(line);
            finding.text.push('\n');
        }
        blanks = 0;
    }
    found.extend(current);
    let mut kept: Vec<Finding> = Vec::new();
    for finding in found {
        if !kept.iter().any(|held| held.number == finding.number) {
            kept.push(finding);
        }
    }
    kept
}

/// The first line of the comment `wb` posts for the reviewer: `[reviewer] <on> round <r>`, then the short name of each
/// finding, `f1 f2 …`.
pub fn reviewer_line(on: &str, round: &str, text: &str) -> String {
    let mut line = format!("[reviewer] {} round {}", on, round);
    for finding in findings_in(text) {
        line.push_str(&format!(" f{}", finding.number));
    }
    line
}

/// Whether `first` is the first line of a reviewer's comment of round `round` on `on`, as `reviewer_line` writes it.
pub fn is_review_of(first: &str, on: &str, round: &str) -> bool {
    let first = first.trim_end_matches('\r');
    first.strip_prefix(REVIEWER_TAG).is_some_and(|rest| {
        let words: Vec<&str> = rest.split(' ').collect();
        matches!(words.as_slice(), [named, "round", n, names @ ..]
            if *named == on && *n == round && names.iter().all(|name| short_number(name).is_some()))
    })
}

/// The number of a short name `f<n>`.
fn short_number(word: &str) -> Option<u64> {
    let digits = word.strip_prefix('f')?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// The findings of round `round` on `on`, from the whole comments of the change, oldest first: those of every reviewer's
/// comment of that round, each number once, as it was first written.
pub fn of_round(bodies: &[String], on: &str, round: &str) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    for body in bodies {
        let (first, rest) = body.split_once('\n').unwrap_or((body.as_str(), ""));
        if !is_review_of(first, on, round) {
            continue;
        }
        for finding in findings_in(rest) {
            if !found.iter().any(|held| held.number == finding.number) {
                found.push(finding);
            }
        }
    }
    found
}

/// Whether a reviewer's comment of round `round` on `on` is among the whole comments of the change (#765): where none
/// is, what the round found is not known, and a round with no finding is never read from its absence.
pub fn has_review_of(bodies: &[String], on: &str, round: &str) -> bool {
    bodies.iter().any(|body| {
        let first = body.split_once('\n').map_or(body.as_str(), |(first, _)| first);
        is_review_of(first, on, round)
    })
}

/// The number of the finding that a commit's subject names as a fixup of `on`: `fixup: <on>.review.f<n>`, whole.
pub fn fixup_of(subject: &str, on: &str) -> Option<u64> {
    let rest = subject.trim_end().strip_prefix("fixup: ")?;
    let digits = rest.strip_prefix(&format!("{}.review.f", on))?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && !digits.starts_with('0'))
        .then(|| digits.parse().ok())
        .flatten()
}

/// The numbers of the findings that the fixer's answers give a reason for: each line `<on>.review.f<n>: reason: <words>`,
/// the words not empty.
pub fn reasons_in(answers: &str, on: &str) -> Vec<u64> {
    let start = format!("{}.review.f", on);
    answers
        .lines()
        .filter_map(|line| {
            let rest = line.trim_end().strip_prefix(&start)?;
            let (digits, why) = rest.split_once(": reason: ")?;
            (!digits.is_empty()
                && digits.chars().all(|c| c.is_ascii_digit())
                && !digits.starts_with('0')
                && !why.trim().is_empty())
            .then(|| digits.parse().ok())
            .flatten()
        })
        .collect()
}

/// Whether `text` names `path` whole (see the module).
pub fn names_path(text: &str, path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let before = |c: char| c.is_whitespace() || "`'\"([{<".contains(c);
    let after = |c: char| c.is_whitespace() || "`'\")]}>:,.;".contains(c);
    text.match_indices(path).any(|(at, _)| {
        let open = text[..at].chars().next_back().is_none_or(before);
        let close = text[at + path.len()..].chars().next().is_none_or(after);
        open && close
    })
}

/// One commit of the fixer's session: its name on the branch, its subject, and the files it changes.
#[derive(Clone, Debug)]
pub struct Commit {
    pub commit: String,
    pub subject: String,
    pub files: Vec<String>,
}

/// What the check of a fixer's round found: why it is refused, each naming the commit, the finding or the file; else the
/// files of a fixup that its finding does not name, each `beyond: <finding> <commit> <path>`.
pub fn check(
    on: &str,
    findings: &[Finding],
    answers: Option<&str>,
    commits: &[Commit],
    tests: &[String],
) -> Result<Vec<String>, Vec<String>> {
    let mut refused = Vec::new();
    let mut beyond = Vec::new();
    let mut fixed: Vec<u64> = Vec::new();
    let short = |commit: &str| commit.chars().take(12).collect::<String>();
    for commit in commits {
        let finding =
            fixup_of(&commit.subject, on).and_then(|number| findings.iter().find(|finding| finding.number == number));
        let Some(finding) = finding else {
            refused.push(format!(
                "the commit {} is not a fixup of a finding of this round: its subject is {}, and a fixer's commit is named `fixup: {}` and nothing else",
                short(&commit.commit),
                crate::issue::shown(&commit.subject),
                name_of(on, findings.first().map_or(1, |finding| finding.number))
            ));
            continue;
        };
        // A fixup that changes no file answers nothing (the review of #438).
        if !commit.files.is_empty() {
            fixed.push(finding.number);
        }
        let name = finding.name(on);
        for file in &commit.files {
            if names_path(&finding.text, file) {
                continue;
            }
            // A file of the tester is held by the freeze of the view (WB-VIEW-181), not by this check (WB-ROLE-327).
            if !tests.contains(file) {
                beyond.push(format!(
                    "beyond: {} {} {}",
                    name,
                    short(&commit.commit),
                    crate::issue::shown(file)
                ));
            }
        }
    }
    let reasons = answers.map(|answers| reasons_in(answers, on)).unwrap_or_default();
    for finding in findings {
        if !fixed.contains(&finding.number) && !reasons.contains(&finding.number) {
            refused.push(format!(
                "{} has neither a fixup (a commit `fixup: {}`) nor a reason (a line `{}: reason: <words>` of the answers)",
                finding.name(on),
                finding.name(on),
                finding.name(on)
            ));
        }
    }
    if refused.is_empty() {
        Ok(beyond)
    } else {
        Err(refused)
    }
}

/// The files of the fixups of `commits` that their finding does not name and that are no test, each
/// `beyond: <finding> <commit> <path>`, as `check` names them: what is said and recorded of the commits that came
/// back where the round is not checked whole, at a take-back or before a commit refused (the second look at #438).
pub fn beyond_of(on: &str, findings: &[Finding], commits: &[Commit], tests: &[String]) -> Vec<String> {
    let mut beyond = Vec::new();
    for commit in commits {
        let Some(finding) =
            fixup_of(&commit.subject, on).and_then(|number| findings.iter().find(|finding| finding.number == number))
        else {
            continue;
        };
        for file in &commit.files {
            if !names_path(&finding.text, file) && !tests.contains(file) {
                beyond.push(format!(
                    "beyond: {} {} {}",
                    finding.name(on),
                    commit.commit.chars().take(12).collect::<String>(),
                    crate::issue::shown(file)
                ));
            }
        }
    }
    beyond
}

/// The stamps of the ledger that count and that no marker took back, oldest first.
pub(crate) fn kept_stamps(ledger: &crate::stamps::Ledger) -> Vec<&crate::stamps::Entry> {
    let counting: Vec<&crate::stamps::Entry> = ledger
        .live()
        .filter(|entry| entry.kind == crate::stamps::Kind::Stamp)
        .collect();
    let firsts: String = counting.iter().map(|entry| format!("{}\n", entry.first)).collect();
    let gone = crate::starter::taken_back(&firsts);
    counting
        .into_iter()
        .zip(gone)
        .filter(|(_, gone)| !gone)
        .map(|(entry, _)| entry)
        .collect()
}

/// The files the tester's commits brought on the plan's ref `ledger`: for each tester's stamp that counts and that no
/// marker took back, what changed from its base to the base of the stamp after it. None where a base cannot be read.
pub fn tests_of(root: &str, ledger: &crate::stamps::Ledger) -> Result<Vec<String>, String> {
    let kept = kept_stamps(ledger);
    let base = |entry: &crate::stamps::Entry| {
        entry
            .message
            .lines()
            .find_map(|line| line.strip_prefix("base: "))
            .map(str::to_string)
            .filter(|base| crate::finished::is_object(base))
    };
    let mut tests: Vec<String> = Vec::new();
    for (at, entry) in kept.iter().enumerate() {
        let tester = crate::starter::role_and_round("[stamp] ", &entry.first).is_some_and(|(role, _)| role == "tester");
        let Some(next) = kept.get(at + 1) else { continue };
        if !tester {
            continue;
        }
        let (Some(from), Some(to)) = (base(entry), base(next)) else {
            return Err(format!(
                "the base of a stamp on {} cannot be read, so the tester's tests are not known",
                ledger.full
            ));
        };
        let printed = crate::signers::git(root, &["diff", "--name-only", "-z", "--no-renames", &from, &to], None)?;
        for path in printed.split(|byte| *byte == 0).filter(|path| !path.is_empty()) {
            let path = String::from_utf8_lossy(path).to_string();
            if !tests.contains(&path) {
                tests.push(path);
            }
        }
    }
    Ok(tests)
}

/// The files a commit changes, with no renames, as git names them.
pub fn files_of(root: &str, commit: &str) -> Result<Vec<String>, String> {
    let printed = crate::signers::git(
        root,
        &[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "-r",
            "-z",
            "--no-renames",
            "--root",
            commit,
        ],
        None,
    )?;
    Ok(printed
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).to_string())
        .collect())
}
