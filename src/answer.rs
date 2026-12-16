//! `wb answer` (#145): the open questions of a plan, shown in full in the terminal one at a time, and the
//! answers written as signed commits on the plan's ref, one per role.
//!
//! - **A question** is asked in one commit on the plan's ref per session, whose first line is
//!   `[questions] <plan>.<role> q1 q2 …` (`[questions] <plan> …` for the planner, whose questions are `<plan>.q<n>`,
//!   #95). Each question is then a line `q<n>: <what the person decides>`, with the rest below it: why it
//!   comes up, the choices numbered from 1, a line `Suggested: …` and, to 0.10.0, a line `changes the plan's file: yes`
//!   or `no`.
//! - **An answer** is a commit on the plan's ref whose first line is `[answers] <plan>.<role> q1 q2 …`, then a line
//!   `q<n>: <answer>` for each. No other form is read (#656).
//! - **The role that acts** (#226): from revision 0.11.0 each choice starts with a role in brackets, `1. (tester) …`,
//!   and the first line of an answer names it after each question: `[answers] 54.build q3>tester q4>person`. An answer
//!   in words, or a choice with no role, asks which role acts (the asking role by Enter); a pair and `--suggested`
//!   take the role of the choice, and the asking role where it has none. The file is said to be changed only for
//!   `person` (to a question of the planner, with the message of the planner); a question whose choices name no role (0.10.0 and before) is answered with no role, and its line
//!   `changes the plan's file:` is read as before. The first lines of 0.10.0, `q3` alone, close and name no role.
//! - **The form** (#732): a question says what the person decides, `q<n>: Decide: …`, then `Why it comes up:`, its
//!   choices, `Suggested:` and, last, `Details:`, which go on to its end and are shown by `d` or `--details`. A question
//!   in another form, as every one of before, is shown whole, and it is said.
//! - **An ask-back** (#732): `?` and words at the prompt are no answer but a question to the role that asked. It is a word
//!   `q2?planner` of the first line `[answers] …` and a line `q2?planner: <words>`, and the question stays open. The role
//!   asks it again as a new question whose line `replaces: q2` closes it. Only a question asked back is closed so.
//! - **Which count:** `open_names` decides from first lines alone (`first_read` puts what a question replaces
//!   on its), so that `wb status` and `wb answer` agree. What a `[revert]` marker took back counts for nothing (`starter::taken_back`).
//!
//! - **On the ref** (#238, #333, #659): the questions and the answers are the commits of the plan's ref (`stamps`), and
//!   `wb answer` reads them there alone. It writes the answers as one commit for each role, signed by the person with a
//!   key that `.watchbill/signers` holds with the role `answer`, and pushes each. Nothing is read from the tracker and
//!   nothing is posted to it: a plan whose ref holds no stamp and no questions commit has no open question, and a change
//!   with no plan has no questions to answer (#659). Nothing is written until every question shown has its answer: an
//!   input that ends, or Ctrl-C, writes nothing.

use std::io::{BufRead, Write};

use crate::{issue, prompt, starter};

/// What `wb answer` was asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Show each open question, with its details where `details` says so, and ask for its answer.
    Each { details: bool },
    /// Print each open question, with its details where `details` says so, and ask and write nothing.
    Show { details: bool },
    /// Take the suggestion of every open question but those the pairs (question, answer) answer.
    Suggested(Vec<(String, String)>),
    /// Answer the questions named, each with the text given, and no other.
    Pairs(Vec<(String, String)>),
    /// Amend the answers of the questions named (#553): a new signed commit that names the one it takes the place of.
    Amend(Vec<(String, String)>),
}

/// A question's suggested answer: one of its choices, or words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suggestion {
    Choice(u64),
    Words(String),
}

/// A question as it stands on the issue.
#[derive(Clone, Debug)]
pub struct Question {
    /// The part of its name before `q<n>`: `<plan>` for the planner, `<plan>.<role>` for the others.
    pub prefix: String,
    pub number: u64,
    /// What the person decides, from its line `q<n>: …`.
    pub short: String,
    /// The rest of the question, as it is shown: without its details and its line `replaces:` where it is in the form.
    pub lines: Vec<String>,
    /// Its details, from its line `Details:` to its end, or to its choices where they are below it (#732): none where it is not in the form, as it is shown whole.
    pub details: Vec<String>,
    /// What it lacks of the form of WB-ROLE-341, `Decide:` or `Why it comes up:`: none where it is in the form.
    pub missing: Vec<&'static str>,
    /// The number of the question of the same role that its line `replaces:` names (#732, `replaced_by`).
    pub replaces: Option<u64>,
    /// The numbers of its choices.
    pub choices: Vec<u64>,
    pub suggested: Option<Suggestion>,
    /// What its line `changes the plan's file:` says, where it has one (a question of 0.10.0 or before).
    pub changes_file: Option<bool>,
    /// The role in brackets that starts a choice, as `1. (tester) …` (#226), by the number of the choice.
    pub roles: Vec<(u64, String)>,
    /// Whether a question of its comment has a role on a choice: then each of them is asked in the form of 0.11.0.
    pub comment_roled: bool,
}

impl Question {
    /// Its whole name: `175.tester.q1`, `175.q1`.
    pub fn name(&self) -> String {
        format!("{}.q{}", self.prefix, self.number)
    }

    /// Its name without the plan, as it is shown (#732): `q1` for the planner's, `tester.q1` for another role's.
    pub fn short_name(&self) -> String {
        self.prefix
            .split_once('.')
            .map_or(format!("q{}", self.number), |(_, role)| {
                format!("{}.q{}", role, self.number)
            })
    }

    /// Whether every choice names the role that asked, so that the role says nothing to the person (#732).
    fn own_roles(&self) -> bool {
        let asked = self.role();
        self.roles.len() == self.choices.len() && self.roles.iter().all(|(_, role)| *role == asked)
    }

    /// Whether it is asked in the form of 0.11.0: a choice of it, or of a question of its comment, names a role.
    pub fn roled(&self) -> bool {
        !self.roles.is_empty() || self.comment_roled
    }

    /// Its role, or `planner` for a name with no role.
    pub fn role(&self) -> String {
        self.prefix
            .split_once('.')
            .map_or("planner".to_string(), |(_, role)| role.to_string())
    }
}

/// The roles of the revision, and `person` for a person's own step (#226).
const ROLES: [&str; 6] = ["planner", "tester", "coder", "reviewer", "fixer", "person"];

/// The role a record names: a role of the revision, or `person`. None for any other word, a name a role had until
/// 0.13.0 included (#656).
fn role_read(word: &str) -> Option<String> {
    ROLES.contains(&word).then(|| word.to_string())
}

/// The role in brackets that starts the text of a choice: `(tester) Narrow it.`
fn role_of_choice(text: &str) -> Option<String> {
    let role = text.strip_prefix('(')?.split_once(')')?.0;
    // Only a role of the revision, or `person`, is a role: any other word is a choice with no role.
    role_read(role)
}

/// The role of a first line `[stamp] <role> round <n>`, or none.
fn stamp_role(line: &str) -> Option<&str> {
    line.strip_prefix("[stamp] ")
        .and_then(|rest| rest.split_whitespace().next())
}

/// The number of a word `q<n>`, written with a comma or a full stop after it or without.
fn number_of(word: &str) -> Option<u64> {
    let digits = word.trim_end_matches([',', '.', ';']).strip_prefix('q')?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// Whether a word is the issue, or the issue and a role, `<plan>.<role>`.
fn is_prefix(issue: &str, word: &str) -> bool {
    match word.strip_prefix(issue) {
        Some("") => true,
        Some(rest) => rest.strip_prefix('.').is_some_and(|role| {
            !role.is_empty()
                && role.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                && number_of(role).is_none()
        }),
        None => false,
    }
}

/// The prefix and the number of a whole name `<plan>.q<n>` or `<plan>.<role>.q<n>`.
fn split_name(issue: &str, name: &str) -> Option<(String, u64)> {
    let (prefix, last) = name.rsplit_once('.')?;
    let number = number_of(last).filter(|_| !last.ends_with([',', '.', ';']))?;
    is_prefix(issue, prefix).then(|| (prefix.to_string(), number))
}

/// The names a first line `[questions] …` or `[answers] …` gives, after `start`: the prefix and each `q<n>`.
pub(crate) fn names_after(issue: &str, start: &str, line: &str) -> Vec<String> {
    let Some(rest) = line.strip_prefix(start) else {
        return Vec::new();
    };
    let mut words = rest.split_whitespace();
    match words.next() {
        Some(prefix) if is_prefix(issue, prefix) => words
            .filter_map(|word| number_of(word.split('>').next().unwrap_or_default()))
            .map(|n| format!("{}.q{}", prefix, n))
            .collect(),
        _ => Vec::new(),
    }
}

/// The question and the role that each word `q<n>>role` of a first line `[answers] …` gives: no role for a word
/// of 0.10.0, `q<n>` alone.
fn roles_after(issue: &str, line: &str) -> Vec<(String, Option<String>)> {
    let Some(rest) = line.strip_prefix("[answers] ") else {
        return Vec::new();
    };
    let mut words = rest.split_whitespace();
    match words.next() {
        Some(prefix) if is_prefix(issue, prefix) => words
            .filter_map(|word| {
                let (name, role) = word
                    .split_once('>')
                    .map_or((word, None), |(name, role)| (name, Some(role)));
                let role = role.and_then(role_read);
                number_of(name).map(|n| (format!("{}.q{}", prefix, n), role))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The questions that the words `q<n>?<role>` of a first line `[answers] …` ask back (#732). `names_after` reads no such
/// word, so an ask-back closes nothing.
fn asked_back_after(issue: &str, line: &str) -> Vec<String> {
    let mut words = line.strip_prefix("[answers] ").unwrap_or_default().split_whitespace();
    match words.next() {
        Some(prefix) if is_prefix(issue, prefix) => words
            .filter_map(|word| number_of(word.split_once('?')?.0))
            .map(|n| format!("{}.q{}", prefix, n))
            .collect(),
        _ => Vec::new(),
    }
}

/// The word of a first line `[questions] …` for a question that one of its commit replaces (#732). No commit holds it:
/// `first_read` puts it there, and `each_question` reads it.
const REPLACES: &str = "replaces:";

/// The first line of `copy`, a commit in the form of its copy, as `open_names` reads it: for a commit of questions, with
/// a word `replaces:q<n>` for each question that a line `replaces:` of one of them names (#732).
pub fn first_read(issue: &str, copy: &str) -> String {
    let mut first = first_line(copy);
    for number in questions_of(issue, copy)
        .iter()
        .filter_map(|question| question.replaces)
    {
        first.push_str(&format!(" {}q{}", REPLACES, number));
    }
    first
}

/// The role that asked the question `name` of the plan `on`: `planner` for a name with no role.
fn asker_of(on: &str, name: &str) -> String {
    name.strip_prefix(&format!("{}.", on))
        .and_then(|rest| rest.rsplit_once('.'))
        .map_or("planner".to_string(), |(role, _)| role.to_string())
}

/// A first line `[answers] <prefix> q1>role …` without the questions `names` (whole names, as `54.tester.q2`), for an
/// answer that a later one took the place of (#553).
pub fn first_without(line: &str, names: &[String]) -> String {
    let Some(rest) = line.strip_prefix("[answers] ") else {
        return line.to_string();
    };
    let mut words = rest.split_whitespace();
    let Some(prefix) = words.next() else {
        return line.to_string();
    };
    let mut text = format!("[answers] {}", prefix);
    for word in words {
        let taken = number_of(word.split('>').next().unwrap_or_default())
            .is_some_and(|n| names.contains(&format!("{}.q{}", prefix, n)));
        if !taken {
            text.push(' ');
            text.push_str(word);
        }
    }
    text
}

/// A copy of an answers commit (its first line, then the lines `q<n>: …`) without the answers to `names` (#553): none
/// where no answer is left in it.
pub fn copy_without(copy: &str, names: &[String]) -> Option<String> {
    let (first, rest) = copy.split_once('\n').unwrap_or((copy, ""));
    let prefix = first.strip_prefix("[answers] ")?.split_whitespace().next()?;
    let kept_first = first_without(first, names);
    kept_first.strip_prefix("[answers] ")?.split_whitespace().nth(1)?;
    let mut text = format!("{}\n", kept_first);
    for line in rest.lines() {
        let taken = line
            .split_once(':')
            .and_then(|(head, _)| number_of(head).filter(|_| head.trim() == head))
            .is_some_and(|n| names.contains(&format!("{}.q{}", prefix, n)));
        if !taken {
            text.push_str(line);
            text.push('\n');
        }
    }
    Some(text)
}

/// Whether the first line `[answers] …` names a role after one of its questions.
pub fn names_a_role(issue: &str, line: &str) -> bool {
    roles_after(issue, line).iter().any(|(_, role)| role.is_some())
}

/// The role and the question the newest answer names (#226): the last word `q<n>>role` of the last first line
/// `[answers] …` that has one, from the lines that still count. A `[stamp] <role>` after it clears it (the role has
/// acted since); `person` has no stamp, and what ends its wait is `status::waits_of` (WB-STATUS-441).
pub fn waits_for(issue: &str, lines: &[String]) -> Option<(String, String)> {
    let (at, role, name) = lines.iter().enumerate().rev().find_map(|(at, line)| {
        roles_after(issue, line)
            .into_iter()
            .rev()
            .find_map(|(name, role)| role.map(|role| (at, role, name)))
    })?;
    let stamped = lines[at + 1..]
        .iter()
        .any(|line| stamp_role(line) == Some(role.as_str()));
    (!stamped).then_some((role, name))
}

/// The role and the question of every answer that waits (#333): each word `q<n>>role` of a first line `[answers] …`
/// that names a role, from the lines that still count, that no `[stamp] <role>` after it has cleared. `person` has no
/// stamp, so it is always among them here: what ends its wait is `status::waits_of` (WB-STATUS-441). In the order the
/// answers were written.
pub fn waiting(issue: &str, lines: &[String]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        for (name, role) in roles_after(issue, line) {
            let Some(role) = role else { continue };
            let stamped = lines[at + 1..]
                .iter()
                .any(|later| stamp_role(later) == Some(role.as_str()));
            if !stamped {
                found.push((role, name));
            }
        }
    }
    found
}

/// The names of every question asked on `issue`, open or answered, from the first lines of its comments, as
/// `open_names` reads them: `[questions] <prefix> q1 …` (#295).
pub fn asked_names(issue: &str, lines: &[String]) -> Vec<String> {
    let mut asked: Vec<String> = Vec::new();
    for line in lines {
        for name in names_after(issue, "[questions] ", line) {
            if !asked.contains(&name) {
                asked.push(name);
            }
        }
    }
    asked
}

/// The names of the open questions of `issue`, in the order they were asked, from the first lines of its comments
/// that still count, one to a line (`starter::counted`). A question is asked by `[questions] <prefix> q1 …`, and
/// closed by `[answers] <prefix> q1 …`, or by a question that replaces it after an ask-back (#732). No other form opens
/// or closes one (#656).
pub fn open_names(issue: &str, lines: &[String]) -> Vec<String> {
    each_question(issue, lines)
        .into_iter()
        .filter(|(_, stands)| matches!(stands, Stands::Open | Stands::AskedBack))
        .map(|(name, _)| name)
        .collect()
}

/// The role that asked and the name of the first open question with an ask-back (#732): the plan waits for that role.
pub fn asked_back(issue: &str, lines: &[String]) -> Option<(String, String)> {
    each_question(issue, lines)
        .into_iter()
        .find(|(_, stands)| *stands == Stands::AskedBack)
        .map(|(name, _)| (asker_of(issue, &name), name))
}

/// The names of the answered questions of `issue`, in the order they were asked, read as `open_names` reads them: a
/// question that an answer closed (#639). A question handed on to a person by its answer is answered; one that another
/// replaces is not (#732).
pub fn answered_names(issue: &str, lines: &[String]) -> Vec<String> {
    each_question(issue, lines)
        .into_iter()
        .filter(|(_, stands)| *stands == Stands::Answered)
        .map(|(name, _)| name)
        .collect()
}

/// The first lines after the planner's last round that counts, from the lines that still count (`starter::counted`):
/// all of them where no planner's round counts.
fn after_planner(lines: &[String]) -> &[String] {
    let is_planner = |line: &String| {
        starter::stamps_in(&format!("{}\n", line))
            .iter()
            .any(|(role, _)| role == "planner")
    };
    let from = lines.iter().rposition(is_planner).map_or(0, |at| at + 1);
    &lines[from..]
}

/// Whether answers have come after the planner's last round that counts (#661): answers the planner has not folded in
/// yet. `wb status` and `wb accept` (#725) read it the same way.
pub fn answers_after_planner(lines: &[String]) -> bool {
    after_planner(lines).iter().any(|line| line.starts_with("[answers] "))
}

/// The names of the questions of `issue` answered after the planner's last round that counts, in the order they were
/// asked (#725): the answers the planner has not folded in yet.
pub fn unfolded_names(issue: &str, lines: &[String]) -> Vec<String> {
    let since: Vec<String> = after_planner(lines)
        .iter()
        .flat_map(|line| names_after(issue, "[answers] ", line))
        .collect();
    answered_names(issue, lines)
        .into_iter()
        .filter(|name| since.contains(name))
        .collect()
}

/// How a question stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    Open,
    /// Open, with an ask-back and no answer after it (#732).
    AskedBack,
    Answered,
    /// Closed by the question asked in its place after an ask-back (#732).
    Replaced,
}

/// Each question asked on `issue`, in the order it was asked, with how it stands: the reading of `open_names`.
fn each_question(issue: &str, lines: &[String]) -> Vec<(String, Stands)> {
    let mut asked: Vec<(String, Stands)> = Vec::new();
    let turn = |asked: &mut Vec<(String, Stands)>, name: &String, from: &[Stands], to: Stands| {
        asked
            .iter_mut()
            .filter(|(known, stands)| known == name && from.contains(stands))
            .for_each(|(_, stands)| *stands = to);
    };
    for line in lines {
        if line.starts_with("[questions] ") {
            let names = names_after(issue, "[questions] ", line);
            // Only a question that the person asked back is replaced, and never by itself (#732).
            for name in replaced_after(line).iter().filter(|name| !names.contains(name)) {
                turn(&mut asked, name, &[Stands::AskedBack], Stands::Replaced);
            }
            for name in names {
                if !asked.iter().any(|(known, _)| *known == name) {
                    asked.push((name, Stands::Open));
                }
            }
        } else if line.starts_with("[answers] ") {
            for name in names_after(issue, "[answers] ", line) {
                turn(&mut asked, &name, &[Stands::Open, Stands::AskedBack], Stands::Answered);
            }
            for name in asked_back_after(issue, line) {
                turn(&mut asked, &name, &[Stands::Open], Stands::AskedBack);
            }
        }
    }
    asked
}

/// The whole names that the words `replaces:q<n>` of a first line of `first_read` give: of the role that asks.
fn replaced_after(line: &str) -> Vec<String> {
    let mut words = line.split_whitespace().skip(1);
    let prefix = words.next().unwrap_or_default();
    words
        .filter_map(|word| number_of(word.strip_prefix(REPLACES)?))
        .map(|n| format!("{}.q{}", prefix, n))
        .collect()
}

/// The comments that `issue_comment_bodies` printed: each body followed by a NUL byte. One line break straight
/// after a NUL is not part of the next body: `gh --jq` and `jq -r` print one after each result.
pub fn split_bodies(printed: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    let parts: Vec<&[u8]> = printed.split(|byte| *byte == 0).collect();
    let last = parts.len() - 1;
    for (at, part) in parts.into_iter().enumerate() {
        let part = if at > 0 {
            part.strip_prefix(b"\r\n")
                .or_else(|| part.strip_prefix(b"\n"))
                .unwrap_or(part)
        } else {
            part
        };
        // What follows the last NUL is a body only when the pattern printed no NUL after it.
        if at == last && part.is_empty() {
            continue;
        }
        found.push(String::from_utf8_lossy(part).to_string());
    }
    found
}

/// The first line of a body, as `issue_comments` prints it.
fn first_line(body: &str) -> String {
    body.split('\n')
        .next()
        .unwrap_or_default()
        .trim_end_matches('\r')
        .to_string()
}

/// The lines of a question as they are shown: the folding of the tracker left out, no blank line at the start or
/// the end, and never two blank lines together.
fn shown_lines(lines: &[&str]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for line in lines {
        let line = line.trim_end_matches('\r').trim_end();
        let bare = line.trim();
        if bare == "<details>" || bare == "</details>" || (bare.starts_with("<summary") && bare.ends_with("</summary>"))
        {
            continue;
        }
        if bare.is_empty() && kept.last().is_none_or(|last| last.is_empty()) {
            continue;
        }
        kept.push(if bare.is_empty() {
            String::new()
        } else {
            line.to_string()
        });
    }
    while kept.last().is_some_and(|last| last.is_empty()) {
        kept.pop();
    }
    kept
}

/// The number and the text of a line that is a choice, `1. <text>`.
fn choice_of(bare: &str) -> Option<(u64, &str)> {
    let (digits, text) = bare.split_once(". ")?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| Some((digits.parse().ok()?, text.trim_start())))
        .flatten()
}

/// The number of the question that a line `replaces: <name>` of a question of `prefix` names (#732): `q2` alone, or a name
/// as `wb answer` reads one (`whole_name`) where it is of the role that asks, in backticks or not. None for any other
/// name, and for a line that holds more than one name.
fn replaced_by(prefix: &str, name: &str) -> Option<u64> {
    let name = name.trim().trim_end_matches([',', '.', ';']).trim_matches('`');
    let plan = prefix.split_once('.').map_or(prefix, |(plan, _)| plan);
    number_of(name).or_else(|| {
        split_name(plan, &whole_name(plan, name))
            .filter(|(of, _)| of == prefix)
            .map(|(_, number)| number)
    })
}

/// Reads the parts of a question from its lines: whether it is in the form, its details, the question it replaces, its
/// choices, its suggestion and the line on the plan's file. Of a question in the form the choices and the suggestion are
/// those above the details, or, where none is, those that end them (#732); one that is not is read whole, as before.
fn read_parts(prefix: &str, number: u64, short: String, mut lines: Vec<String>) -> Question {
    let starts = |line: &String, word: &str| line.trim().starts_with(word);
    let above = lines
        .iter()
        .position(|line| starts(line, "Details:"))
        .unwrap_or(lines.len());
    // The choices that stand below the details alone, the first with its role, are the question's still (WB-ANSWER-251):
    // the details end before them. With a choice or a suggestion above, what is below is the details' own.
    let is_choice = |line: &String| choice_of(line.trim()).is_some();
    let below = match lines[..above]
        .iter()
        .any(|line| is_choice(line) || starts(line, "Suggested:"))
    {
        true => None,
        false => lines[above..]
            .iter()
            .position(|line| choice_of(line.trim()).is_some_and(|(_, text)| role_of_choice(text).is_some())),
    };
    let mut missing = Vec::new();
    if !short.starts_with("Decide:") && !lines[..above].iter().any(|line| starts(line, "Decide:")) {
        missing.push("Decide:");
    }
    if !lines[..above].iter().any(|line| starts(line, "Why it comes up:")) {
        missing.push("Why it comes up:");
    }
    let replaces = lines[..above]
        .iter()
        .find_map(|line| line.trim().strip_prefix("replaces:"))
        .and_then(|name| replaced_by(prefix, name));
    let mut details = Vec::new();
    if missing.is_empty() {
        let options = below.map_or(Vec::new(), |at| lines.split_off(above + at));
        details = lines.split_off(above);
        while details.last().is_some_and(|last| last.is_empty()) {
            details.pop();
        }
        lines.extend(options);
        lines.retain(|line| !starts(line, "replaces:"));
    }
    let mut choices: Vec<u64> = Vec::new();
    let mut suggestion: Option<String> = None;
    let mut changes_file = None;
    let mut roles: Vec<(u64, String)> = Vec::new();
    for line in &lines {
        let bare = line.trim();
        if let Some((n, text)) = choice_of(bare) {
            if !choices.contains(&n) {
                choices.push(n);
                if let Some(role) = role_of_choice(text) {
                    roles.push((n, role));
                }
            }
        }
        if suggestion.is_none() {
            if let Some(rest) = bare.strip_prefix("Suggested:") {
                suggestion = Some(rest.trim().to_string());
            }
        }
        let lower = bare.to_lowercase().replace('\u{2019}', "'");
        if let Some(rest) = lower.strip_prefix("changes the plan's file:") {
            changes_file = match rest.trim().trim_end_matches('.') {
                "yes" => Some(true),
                "no" => Some(false),
                _ => changes_file,
            };
        }
    }
    let suggested = suggestion.and_then(|text| {
        let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
        let after = &text[digits.len()..];
        if !digits.is_empty() && (after.is_empty() || after.starts_with([',', ' ', '.', ';'])) {
            let n: u64 = digits.parse().ok()?;
            return choices.contains(&n).then_some(Suggestion::Choice(n));
        }
        let words = text
            .rsplit_once(", because")
            .map_or(text.as_str(), |(words, _)| words)
            .trim()
            .trim_end_matches('.')
            .trim();
        (!words.is_empty()).then(|| Suggestion::Words(words.to_string()))
    });
    Question {
        prefix: prefix.to_string(),
        number,
        short,
        lines,
        details,
        missing,
        replaces,
        choices,
        suggested,
        changes_file,
        roles,
        comment_roled: false,
    }
}

/// The questions of one comment, in the order its first line names them. A comment of another form, or of
/// another issue, holds none.
fn questions_of(issue: &str, body: &str) -> Vec<Question> {
    let first = first_line(body);
    let lines: Vec<&str> = body.split('\n').skip(1).collect();
    if !first.starts_with("[questions] ") {
        return Vec::new();
    }
    let names = names_after(issue, "[questions] ", &first);
    let Some(prefix) = first["[questions] ".len()..]
        .split_whitespace()
        .next()
        .map(str::to_string)
    else {
        return Vec::new();
    };
    let numbers: Vec<u64> = names
        .iter()
        .filter_map(|name| split_name(issue, name).map(|(_, n)| n))
        .collect();
    // Each question's lines: from its line `q<n>: …` up to the line of the next question named.
    let starts = |line: &str| -> Option<(u64, String)> {
        let (head, rest) = line.split_once(':')?;
        let n = number_of(head)
            .filter(|n| numbers.contains(n) && head.trim() == head && !head.ends_with([',', '.', ';']))?;
        Some((n, rest.trim().to_string()))
    };
    let mut found: Vec<(u64, String, Vec<&str>)> = Vec::new();
    for line in &lines {
        match starts(line.trim_end_matches('\r')) {
            Some((n, short)) if !found.iter().any(|(known, _, _)| *known == n) => found.push((n, short, Vec::new())),
            _ => {
                if let Some((_, _, kept)) = found.last_mut() {
                    kept.push(line);
                }
            }
        }
    }
    let mut questions = Vec::new();
    for n in numbers {
        match found.iter().find(|(known, _, _)| *known == n) {
            Some((_, short, kept)) => questions.push(read_parts(&prefix, n, short.clone(), shown_lines(kept))),
            None => questions.push(read_parts(&prefix, n, String::new(), Vec::new())),
        }
    }
    let roled = questions.iter().any(|question| !question.roles.is_empty());
    questions.iter_mut().for_each(|question| question.comment_roled = roled);
    questions
}

/// The open questions of `issue` in the comments, in the order they were asked. A comment that a `[revert]`
/// marker took back is not read.
pub fn open_questions(issue: &str, bodies: &[String]) -> Vec<Question> {
    let firsts: Vec<String> = bodies.iter().map(|body| first_line(body)).collect();
    let gone = starter::taken_back(&firsts.join("\n"));
    let kept: Vec<usize> = (0..bodies.len())
        .filter(|at| !gone.get(*at).copied().unwrap_or(false))
        .collect();
    let read: Vec<String> = kept.iter().map(|at| first_read(issue, &bodies[*at])).collect();
    let counted: Vec<String> = starter::counted(&read.join("\n"));
    let open = open_names(issue, &counted);
    let mut found: Vec<Question> = Vec::new();
    for at in kept {
        for question in questions_of(issue, &bodies[at]) {
            let name = question.name();
            if open.contains(&name) && !found.iter().any(|known| known.name() == name) {
                found.push(question);
            }
        }
    }
    found
}

/// What a person's text gives for a question: the line `q<n>: …` and the role of the choice taken, if it has one,
/// or why it is asked again.
fn take(question: &Question, typed: &str) -> Result<(String, Option<String>), String> {
    // Words with no letter or digit, `..` or only spaces, are a slip and not an answer (#553). Nothing typed is the
    // suggestion; spaces alone are not.
    if !typed.is_empty() && !typed.chars().any(char::is_alphanumeric) {
        return Err("An answer needs a letter or a digit.".to_string());
    }
    let typed = typed.trim();
    let line = |answer: &str| format!("q{}: {}", question.number, answer);
    let role_of = |n: u64| {
        question
            .roles
            .iter()
            .find(|(choice, _)| *choice == n)
            .map(|(_, role)| role.clone())
    };
    if typed.is_empty() {
        return match &question.suggested {
            Some(Suggestion::Choice(n)) => Ok((line(&n.to_string()), role_of(*n))),
            Some(Suggestion::Words(words)) => Ok((line(words), None)),
            None => Err(format!("{} has no suggested answer.", question.short_name())),
        };
    }
    if typed.chars().all(|c| c.is_ascii_digit()) {
        let n: Option<u64> = typed.parse().ok();
        if let Some(n) = n.filter(|n| question.choices.contains(n)) {
            return Ok((line(typed), role_of(n)));
        }
        let choices: Vec<String> = question.choices.iter().map(u64::to_string).collect();
        let which = if choices.is_empty() {
            "it has none".to_string()
        } else {
            choices.join(", ")
        };
        return Err(format!(
            "{} is not one of the choices of {} ({}).",
            typed,
            question.short_name(),
            which
        ));
    }
    if typed.chars().any(char::is_control) {
        return Err("An answer is one line, with no control character.".to_string());
    }
    Ok((line(typed), None))
}

/// What a question was given at the prompt, by a pair or by its suggestion.
enum Given {
    /// An answer, with the role that acts on it, where the question's choices name roles.
    Answer(Option<String>),
    /// An ask-back to the role that asked (#732): the question stays open.
    AskBack,
}

/// The line of the ask-back that a person's text after the `?` gives for a question (#732), or why it is asked again.
fn take_back(question: &Question, typed: &str) -> Result<String, String> {
    let words = typed.trim();
    if !words.chars().any(char::is_alphanumeric) {
        return Err("What is asked back needs a letter or a digit.".to_string());
    }
    if words.chars().any(char::is_control) {
        return Err("What is asked back is one line, with no control character.".to_string());
    }
    Ok(format!("q{}?{}: {}", question.number, question.role(), words))
}

/// One line typed in answer to `prompt`, or `None` where the input has ended.
fn ask_line(input: &mut dyn BufRead, out: &mut dyn Write, prompt: &str) -> Option<String> {
    let _ = write!(out, "{}", prompt);
    let _ = out.flush();
    let mut typed = Vec::new();
    match input.read_until(b'\n', &mut typed) {
        Ok(0) | Err(_) => {
            let _ = writeln!(out);
            None
        }
        Ok(_) => Some(
            String::from_utf8_lossy(&typed)
                .trim_end_matches('\n')
                .trim_end_matches('\r')
                .to_string(),
        ),
    }
}

/// Whether an answer says that the plan's file is to be changed: a `person` answer to a question whose choices
/// name roles, and the line of a question of 0.10.0 that says so (#226).
fn changes_file(question: &Question, role: &Option<String>) -> bool {
    if question.roled() {
        role.as_deref() == Some("person")
    } else {
        question.changes_file == Some(true)
    }
}

/// How many questions are open, and on which plan: the one line that names the plan (#732). "issue" stays in it, as the
/// test of WB-ANSWER-22 reads it; the other lines say "plan" (#659).
fn heading(value: &str, of: usize) -> String {
    format!(
        "{} open question{} on issue {}.\n",
        of,
        if of == 1 { "" } else { "s" },
        value
    )
}

/// How to answer, said once before the first question (#732).
const HOW: &str = "Enter takes the suggestion. A number takes that choice. Other text is the answer in words.
`d` shows the details. `?` and words ask back, as `? which train is meant`, and the question stays open.
";

/// The lines of a question or of its details, each indented, with no blank line between them (#732).
fn indented(lines: &[String]) -> String {
    lines
        .iter()
        .filter(|line| !line.is_empty())
        .map(|line| format!("  {}\n", issue::shown(line)))
        .collect()
}

/// A line of a question without the role in brackets that starts its choice, or the line as it is where it is no choice.
fn without_role(line: &str) -> String {
    let bare = line.trim_start();
    let digits = bare.chars().take_while(char::is_ascii_digit).count();
    let start = line.len() - bare.len() + digits;
    if digits == 0 {
        return line.to_string();
    }
    match line[start..].strip_prefix(". ").map(str::trim_start) {
        Some(text) if role_of_choice(text).is_some() => {
            let after = text.split_once(')').map_or("", |(_, after)| after).trim_start();
            format!("{}. {}", &line[..start], after)
        }
        _ => line.to_string(),
    }
}

/// How a question is shown: one block (#732), after a blank line, of its name without the plan, where it stands among
/// those shown, what the person decides, and the rest indented, with its details where `details` says so. The role before
/// a choice is left out where every choice names the role that asked.
fn show(question: &Question, at: usize, of: usize, details: bool) -> String {
    let mut text = format!("\n{} ({} of {})", question.short_name(), at, of);
    if !question.short.is_empty() {
        text.push_str(&format!(": {}", issue::shown(&question.short)));
    }
    text.push('\n');
    if !question.missing.is_empty() {
        let missing: Vec<String> = question.missing.iter().map(|part| format!("no \"{}\"", part)).collect();
        text.push_str(&format!("  (not in the form: it has {})\n", missing.join(" and ")));
    }
    if question.own_roles() {
        let lines: Vec<String> = question.lines.iter().map(|line| without_role(line)).collect();
        text.push_str(&indented(&lines));
    } else {
        text.push_str(&indented(&question.lines));
    }
    if details {
        text.push_str(&indented(&question.details));
    }
    text
}

/// The whole name a word gives a question: `tester.q1`, `q1` or `planner.q1` for the planner, or the whole name.
/// It looks at no comment, so that two words for one question are known before anything is read.
pub fn whole_name(on: &str, word: &str) -> String {
    if word.starts_with(&format!("{}.", on)) && split_name(on, word).is_some() {
        word.to_string()
    } else if let Some(rest) = word.strip_prefix("planner.") {
        format!("{}.{}", on, rest)
    } else {
        format!("{}.{}", on, word)
    }
}

/// The question a word names among the open ones.
fn named<'a>(on: &str, questions: &'a [Question], word: &str) -> Result<&'a Question, String> {
    let whole = whole_name(on, word);
    questions
        .iter()
        .find(|question| question.name() == whole)
        .ok_or_else(|| format!("there is no open question {} on {}", issue::shown(&whole), on))
}

/// An answer to amend (#553): the question, the line `q<n>: …`, the role that acts, and the commit it takes the place of.
struct Amending {
    question: Question,
    line: String,
    role: Option<String>,
    commit: String,
}

/// The text of the answer to `name` in a commit of answers: what follows `q<n>:` on its line.
fn answer_text(message: &str, name: &str) -> Option<String> {
    let copy = crate::stamps::copy_of(message);
    copy.lines().skip(1).find_map(|line| {
        let (head, rest) = line.split_once(':')?;
        let n = number_of(head).filter(|_| head.trim() == head)?;
        name.ends_with(&format!(".q{}", n)).then(|| rest.trim().to_string())
    })
}

/// The first round of the role that asked `name` that read the answer at `entries[at]`, or none where no round has (#553).
/// A round has read it where one of the role that asked started after it, unless the last such round kept the question
/// open again by its own questions (the deviation of #303). The one rule of `--amend`, for the writer and the readers.
pub fn read_by(entries: &[&crate::stamps::Entry], at: usize, on: &str, name: &str) -> Option<u64> {
    use crate::stamps::Kind;
    let asker = asker_of(on, name);
    let rounds: Vec<(usize, u64)> = entries
        .iter()
        .enumerate()
        .skip(at + 1)
        .filter(|(_, entry)| entry.kind == Kind::Stamp)
        .filter_map(|(later, entry)| {
            crate::starter::role_and_round("[stamp] ", &entry.first)
                .filter(|(role, _)| *role == asker)
                .map(|(_, round)| (later, round))
        })
        .collect();
    let ((_, first), (last, _)) = (rounds.first()?, rounds.last()?);
    let kept_open = entries[last + 1..].iter().any(|entry| {
        entry.kind == Kind::Questions && names_after(on, "[questions] ", &entry.first).contains(&name.to_string())
    });
    (!kept_open).then_some(*first)
}

/// The answers to the questions the pairs name, as `--amend` takes them (#553), or why none is: a question open or
/// never asked, one that another replaced, an answer that a round of the role that asked has read, or an answer that is
/// not taken. One pair refused holds back them all.
fn to_amend(ledger: &crate::stamps::Ledger, on: &str, pairs: &[(String, String)]) -> Result<Vec<Amending>, String> {
    use crate::stamps::Kind;
    let entries = ledger.counting();
    // The questions as they were asked last, and where the newest answer to each is.
    let mut asked: Vec<Question> = Vec::new();
    let mut answered: Vec<(String, usize)> = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        match entry.kind {
            Kind::Questions => {
                for question in questions_of(on, &crate::stamps::copy_of(&entry.message)) {
                    asked.retain(|known| known.name() != question.name());
                    asked.push(question);
                }
            }
            Kind::Answers => {
                for name in names_after(on, "[answers] ", &entry.first) {
                    answered.retain(|(known, _)| *known != name);
                    answered.push((name, at));
                }
            }
            _ => {}
        }
    }
    let mut found: Vec<Amending> = Vec::new();
    for (word, text) in pairs {
        let mut name = whole_name(on, word);
        // A bare `q<n>` that is no question of the planner names the one question of that number that was asked.
        if !asked.iter().any(|question| question.name() == name) && number_of(word).is_some() {
            let numbered: Vec<&Question> = asked
                .iter()
                .filter(|question| question.name().ends_with(&format!(".{}", word)))
                .collect();
            if let [only] = numbered.as_slice() {
                name = only.name();
            }
        }
        let Some(question) = asked.iter().find(|question| question.name() == name) else {
            return Err(format!("there is no question {} on {}", issue::shown(&name), on));
        };
        let Some((_, at)) = answered.iter().find(|(known, _)| *known == name) else {
            let replaced = each_question(on, &starter::counted(&ledger.lines()))
                .iter()
                .any(|(known, stands)| *known == name && *stands == Stands::Replaced);
            if replaced {
                return Err(format!(
                    "the question {} was replaced by a later question, and has no answer to amend: wb answer {} --show shows the open questions",
                    issue::shown(&name),
                    issue::shown(on)
                ));
            }
            return Err(format!(
                "the question {} is open, and has no answer to amend: answer it with wb answer, with no --amend",
                issue::shown(&name)
            ));
        };
        let asker = question.role();
        if let Some(first) = read_by(&entries, *at, on, &name) {
            return Err(format!(
                "the answer to {} was read by round {} of the {}, and is amended no more: the {} is asked again in its next round",
                issue::shown(&name),
                first,
                asker,
                asker
            ));
        }
        if text.trim().is_empty() {
            return Err(format!(
                "the answer to {} is empty: say what the answer is",
                issue::shown(&name)
            ));
        }
        // A number answers a question that has no choice in words, as the tests of #553 fix; one that has choices must
        // take one of them.
        let typed = text.trim();
        let (line, role) =
            if question.choices.is_empty() && !typed.is_empty() && typed.chars().all(|c| c.is_ascii_digit()) {
                (format!("q{}: {}", question.number, typed), None)
            } else {
                take(question, text).map_err(|why| why.trim_end_matches('.').to_string())?
            };
        let role = if question.roled() {
            Some(role.unwrap_or_else(|| question.role()))
        } else {
            None
        };
        found.push(Amending {
            question: question.clone(),
            line,
            role,
            commit: entries[*at].commit.clone(),
        });
    }
    Ok(found)
}

/// The answers that a later one took the place of, for `--show` (#553): each with the word that marks it, then the
/// answer that took its place. Empty where no answer was amended.
fn amended_text(ledger: &crate::stamps::Ledger, on: &str) -> String {
    let amended = ledger.amended();
    if amended.is_empty() {
        return String::new();
    }
    let entries = ledger.counting();
    let mut text = String::from("Answers that were changed after they were given:\n");
    for (commit, names) in &amended {
        let Some(old) = entries.iter().position(|entry| entry.commit == *commit) else {
            continue;
        };
        for name in names {
            let before = answer_text(&entries[old].message, name).unwrap_or_default();
            text.push_str(&format!(
                "  {}: {} (amended)\n",
                issue::shown(name),
                issue::shown(&before)
            ));
            let now = entries[old + 1..]
                .iter()
                .filter(|entry| entry.kind == crate::stamps::Kind::Answers)
                .rfind(|entry| names_after(on, "[answers] ", &entry.first).contains(name))
                .and_then(|entry| answer_text(&entry.message, name))
                .unwrap_or_default();
            text.push_str(&format!("  {}: {}\n", issue::shown(name), issue::shown(&now)));
        }
    }
    text
}

/// `wb answer` in the repository at `root`: 0 the answers are written, or there was no open question; 1 it was
/// refused, the input ended before every question was answered, or a commit could not be written. What it shows and
/// asks goes to `out`; what it will write, and what it did, to `err`. It never returns 2: a question named twice, by one word or
/// by two (`whole_name`), is refused with 2 and the usage by `run_answer` before anything is read.
pub fn answer(
    root: &str,
    value: &str,
    asked: &Asked,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if let Err(why) = starter::held(root) {
        return crate::refusal::limit(err, "wb answer", format_args!("{}.", why));
    }
    if let Some(why) = crate::plan::no_plan(root, value) {
        return crate::refusal::limit(err, "wb answer", format_args!("{}", why));
    }
    // The questions and answers of a plan are the commits of its ref (#238, #333), and the tracker is never read for them
    // (#659): the answers are written as commits, signed by the person, and nothing is posted. A plan whose ref holds no
    // stamp and no questions commit has no open question.
    let ledger = if prompt::is_plain_name(value) {
        match crate::stamps::read(root, value) {
            Ok(ledger) if ledger.on_ref() => Some(ledger),
            Ok(_) => None,
            Err(why) => return crate::refusal::limit(err, "wb answer", format_args!("{}. Nothing is written.", why)),
        }
    } else {
        None
    };
    let Some(ledger) = ledger else {
        if matches!(asked, Asked::Amend(_)) {
            return crate::refusal::limit(
                err,
                "wb answer",
                format_args!(
                    "--amend amends an answer that is a commit on the plan's ref, and plan {} has none. Nothing is written.",
                    value
                ),
            );
        }
        crate::refusal::inform(
            err,
            format_args!(
                "wb answer: there is no open question on plan {}: its ref holds no question. Nothing is written.",
                value
            ),
        );
        return 0;
    };
    // `--show` writes nothing, so it needs no key; every other way writes commits that count only if signed.
    let showing = matches!(asked, Asked::Show { .. });
    let signing = if !showing {
        match crate::stamps::ready_for_answer(root) {
            Ok(made) => Some(made),
            Err(why) => {
                return crate::refusal::limit(
                    err,
                    "wb answer",
                    format_args!("{}. Nothing is written and nothing is posted.", why),
                )
            }
        }
    } else {
        None
    };
    if let Some(why) = &ledger.broken {
        return crate::refusal::limit(
            err,
            "wb answer",
            format_args!("{}. Nothing is written and nothing is posted.", why),
        );
    }
    if let Some(why) = &ledger.missing {
        return crate::refusal::limit(
            err,
            "wb answer",
            format_args!("{}, so no question or answer on {} counts.", why, ledger.full),
        );
    }
    let questions = open_questions(value, &ledger.comments());
    if questions.is_empty() && !matches!(asked, Asked::Amend(_)) {
        if showing {
            let _ = out.write_all(amended_text(&ledger, value).as_bytes());
        }
        crate::refusal::inform(
            err,
            format_args!(
                "wb answer: there is no open question on plan {} (from {}). Nothing is written.",
                value, ledger.full
            ),
        );
        return 0;
    }
    if let Asked::Show { details } = asked {
        let _ = out.write_all(heading(value, questions.len()).as_bytes());
        for (at, question) in questions.iter().enumerate() {
            let _ = out.write_all(show(question, at + 1, questions.len(), *details).as_bytes());
        }
        let changed = amended_text(&ledger, value);
        if !changed.is_empty() {
            let _ = write!(out, "\n{}", changed);
        }
        return 0;
    }
    // The answers to amend (#553), and the commit each takes the place of.
    let mut amending: Vec<Amending> = Vec::new();
    // Each question answered or asked back, with its line `q<n>: …` or `q<n>?<role>: …`, in the order asked.
    let mut answered: Vec<(&Question, String, Given)> = Vec::new();
    // Where it is not given, the role that acts on a question whose choices name roles is the one that asked.
    let settled = |question: &Question, role: Option<String>| {
        Given::Answer(question.roled().then(|| role.unwrap_or_else(|| question.role())))
    };
    match asked {
        Asked::Pairs(pairs) | Asked::Suggested(pairs) => {
            // `run_answer` has refused a question named twice, before anything was read.
            let mut given: Vec<(&Question, &str)> = Vec::new();
            for (which, text) in pairs {
                match named(value, &questions, which) {
                    Ok(question) => given.push((question, text)),
                    Err(why) => {
                        return crate::refusal::limit(err, "wb answer", format_args!("{}. Nothing is posted.", why));
                    }
                }
            }
            let mut taken: Vec<(&Question, String, Given)> = Vec::new();
            for (question, text) in &given {
                match take(question, text) {
                    Ok((line, role)) => taken.push((question, line, settled(question, role))),
                    Err(why) => {
                        return crate::refusal::limit(err, "wb answer", format_args!("{} Nothing is posted.", why));
                    }
                }
            }
            if let Asked::Suggested(_) = asked {
                for question in &questions {
                    match taken.iter().position(|(known, _, _)| known.name() == question.name()) {
                        Some(at) => answered.push(taken.remove(at)),
                        None => match take(question, "") {
                            Ok((line, role)) => answered.push((question, line, settled(question, role))),
                            Err(_) => {
                                let _ = writeln!(
                                    err,
                                    "wb answer: {} has no suggested answer, and is not answered.",
                                    question.name()
                                );
                            }
                        },
                    }
                }
                if answered.is_empty() {
                    return crate::refusal::limit(
                        err,
                        "wb answer",
                        format_args!(
                            "no open question on plan {} has a suggested answer. Nothing is posted.",
                            value
                        ),
                    );
                }
            } else {
                answered = taken;
            }
        }
        Asked::Amend(pairs) => {
            amending = match to_amend(&ledger, value, pairs) {
                Ok(found) => found,
                Err(why) => {
                    return crate::refusal::limit(err, "wb answer", format_args!("{}. Nothing is written.", why));
                }
            };
            for one in &amending {
                answered.push((&one.question, one.line.clone(), Given::Answer(one.role.clone())));
            }
        }
        Asked::Show { .. } => unreachable!("--show returned above"),
        Asked::Each { details } => {
            let _ = write!(out, "{}{}", heading(value, questions.len()), HOW);
            for (at, question) in questions.iter().enumerate() {
                let _ = out.write_all(show(question, at + 1, questions.len(), *details).as_bytes());
                let ended = |out: &mut dyn Write, err: &mut dyn Write, answered: usize| {
                    let _ = writeln!(
                        err,
                        "wb answer: the input ended before every question was answered ({} of {}), so nothing is posted.",
                        answered,
                        questions.len()
                    );
                    let _ = out.flush();
                    // The person ended the input before every question was answered: not a refusal.
                    crate::refusal::answer();
                    1
                };
                loop {
                    let Some(typed) = ask_line(input, out, &format!("{}> ", question.short_name())) else {
                        return ended(out, err, answered.len());
                    };
                    // `d` alone is no answer, and nothing of it is written (#732).
                    if typed.trim() == "d" {
                        let said = match question.details.is_empty() {
                            true => format!("{} has no details.\n", question.short_name()),
                            false => indented(&question.details),
                        };
                        let _ = out.write_all(said.as_bytes());
                        continue;
                    }
                    // `?` and words ask the role back: no role is asked for, as the question stays open (#732).
                    if let Some(words) = typed.trim_start().strip_prefix('?') {
                        match take_back(question, words) {
                            Ok(line) => {
                                answered.push((question, line, Given::AskBack));
                                break;
                            }
                            Err(why) => {
                                let _ = writeln!(out, "{} Answer again.", why);
                                continue;
                            }
                        }
                    }
                    match take(question, &typed) {
                        Ok((line, mut role)) => {
                            // A choice with no role, and words, leave it to the person who answers.
                            while question.roled() && role.is_none() {
                                let asking = question.role();
                                let roles = ROLES.join(", ");
                                let prompt = format!(
                                    "{}: which role acts on it? Enter takes {}. The roles: {}.\n{} role> ",
                                    question.short_name(),
                                    asking,
                                    roles,
                                    question.short_name()
                                );
                                let Some(typed) = ask_line(input, out, &prompt) else {
                                    return ended(out, err, answered.len());
                                };
                                let typed = typed.trim();
                                if typed.is_empty() {
                                    role = Some(asking);
                                } else if ROLES.contains(&typed) {
                                    role = Some(typed.to_string());
                                } else {
                                    let _ = writeln!(out, "{} is not a role. Answer again.", issue::shown(typed));
                                }
                            }
                            answered.push((question, line, Given::Answer(role)));
                            break;
                        }
                        Err(why) => {
                            let _ = writeln!(out, "{} Answer again.", why);
                        }
                    }
                }
            }
        }
    }
    // One comment per role, in the order the roles first asked.
    let mut comments: Vec<(String, Vec<(&Question, String, Given)>)> = Vec::new();
    for (question, line, given) in answered {
        match comments.iter_mut().find(|(prefix, _)| *prefix == question.prefix) {
            Some((_, kept)) => kept.push((question, line, given)),
            None => comments.push((question.prefix.clone(), vec![(question, line, given)])),
        }
    }
    let texts: Vec<String> = comments
        .iter()
        .map(|(prefix, kept)| {
            let names: Vec<String> = kept
                .iter()
                .map(|(question, _, given)| match given {
                    Given::Answer(Some(role)) => format!("q{}>{}", question.number, role),
                    Given::Answer(None) => format!("q{}", question.number),
                    Given::AskBack => format!("q{}?{}", question.number, question.role()),
                })
                .collect();
            let lines: String = kept.iter().map(|(_, line, _)| format!("{}\n", line)).collect();
            format!("[answers] {} {}\n{}", prefix, names.join(" "), lines)
        })
        .collect();
    // The commits each text takes the place of (#553): none for answers that amend nothing.
    let replacing: Vec<Vec<String>> = comments
        .iter()
        .map(|(_, kept)| {
            let mut commits: Vec<String> = Vec::new();
            for (question, _, _) in kept {
                if let Some(one) = amending.iter().find(|one| one.question.name() == question.name()) {
                    if !commits.contains(&one.commit) {
                        commits.push(one.commit.clone());
                    }
                }
            }
            commits
        })
        .collect();
    // The answers are commits on the plan's ref (#238), one for each role, and nothing is posted (#659).
    let Some(signing) = &signing else {
        unreachable!("--show returned above")
    };
    let _ = writeln!(
        err,
        "wb answer: will write on plan {}, as {} on {} signed with the role answer, {}:",
        value,
        if texts.len() == 1 {
            "one commit".to_string()
        } else {
            format!("{} commits, one per role,", texts.len())
        },
        ledger.full,
        if texts.len() == 1 {
            "the answers"
        } else {
            "the answers of each"
        }
    );
    for (text, replaced) in texts.iter().zip(&replacing) {
        let _ = write!(
            err,
            "\n{}",
            text.split('\n').map(issue::shown).collect::<Vec<_>>().join("\n")
        );
        for commit in replaced {
            let _ = writeln!(err, "amends: {}", commit);
        }
    }
    let _ = writeln!(err);
    // A ref that stopped being as `wb` writes it while the answers were typed: nothing is written on it.
    match crate::stamps::not_as_written(root, value) {
        Ok(None) => {}
        Ok(Some(why)) | Err(why) => {
            return crate::refusal::limit(
                err,
                "wb answer",
                format_args!("{}. Nothing is written and nothing is posted.", why),
            )
        }
    }
    let mut messages: Vec<String> = Vec::new();
    for (text, replaced) in texts.iter().zip(&replacing) {
        match crate::stamps::thread_message(root, value, text) {
            Ok(message) => messages.push(crate::stamps::with_amends(&message, replaced)),
            Err(why) => {
                return crate::refusal::limit(
                    err,
                    "wb answer",
                    format_args!(
                        "the answers are not written: {}. Nothing is written and nothing is posted.",
                        why
                    ),
                )
            }
        }
    }
    let mut written: Vec<String> = Vec::new();
    for (at, message) in messages.iter().enumerate() {
        match crate::stamps::write(
            "wb answer",
            root,
            value,
            message,
            &crate::stamps::Held::Answers,
            signing,
            err,
        ) {
            Ok((commit, _)) => written.push(commit),
            Err(why) => {
                let done = match at {
                    0 => "No answer commit was written".to_string(),
                    n => format!(
                        "The first {} of {} answer commits were written: {}",
                        n,
                        messages.len(),
                        written.join(", ")
                    ),
                };
                return crate::refusal::limit(err, "wb answer", format_args!("{}. {}; nothing is posted.", why, done));
            }
        }
    }
    crate::refusal::inform(
        err,
        format_args!(
            "wb answer: wrote {} on {}: {}.",
            if written.len() == 1 {
                "1 answer commit".to_string()
            } else {
                format!("{} answer commits", written.len())
            },
            ledger.full,
            written.join(", ")
        ),
    );
    // An answer that changes the plan's file is taken by a person, never by `wb`.
    for (_, kept) in &comments {
        let changing: Vec<String> = kept
            .iter()
            .filter(|(question, _, given)| matches!(given, Given::Answer(role) if changes_file(question, role)))
            .map(|(question, _, _)| question.name())
            .collect();
        if changing.is_empty() {
            continue;
        }
        let role = kept[0].0.role();
        let file = format!("{}/{}.yml", issue::FOLDER, value);
        // The command that accepts it: `wb accept`, plan or not (#365).
        let accepting = "wb accept";
        let said = match role.as_str() {
            "planner" => format!(
                "the answer to {} changes the plan's file: start `wb start planner {}` again to fold it into {}, and accept the file with `{} {}`. wb answer does not change the file.",
                changing.join(", "),
                value,
                file,
                accepting,
                value
            ),
            _ => format!(
                "the answer to {} changes the plan's file: change {} to hold it and accept it again with `{} {}`, before `wb start {} {}` is started again. wb answer does not change the file.",
                changing.join(", "),
                file,
                accepting,
                value,
                role,
                value
            ),
        };
        let _ = writeln!(err, "wb answer: {}", said);
    }
    0
}
