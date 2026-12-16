//! `wb status` (#139, #155, #284): the jobs in the flow, as `git status` lists files: under two headings by whose move it
//! is next, each with the stage it has reached as a word, coloured and with hint lines as git does, and in git's short and
//! porcelain forms. It only reads, and writes nothing but a temporary repository in $TMPDIR, removed after, to read a kept
//! view (#222). Where the person is to move it says what to do, in git's form, unless `status_hints: false` is written in
//! `watchbill.yml`.
//!
//! The plans in the flow are those whose branch, by the pattern `branch`, local or at `origin`, holds a commit
//! that the default branch of `origin` does not. They are found with git alone, from the refs as they are:
//! nothing is fetched. An issue that is done is not listed: its branch is merged into the default branch or
//! deleted, or (as the owner squash-merges) its whole change is one commit on the default branch, by
//! `git patch-id --stable`, or its upstream at `origin` is gone. `wb status <plan>` reads it all the same, and
//! says that it is not in the flow.
//!
//! What it reads besides: the comments of each issue from `issue_comments`, the open change of its branch from
//! `change_of_branch`, the title of one issue from `issue_address`, and the plan's file and its acceptance from
//! the branch of the plan with `git show`, never by switching branches. The list asks the tracker and the git server
//! once in a run where `watchbill.yml` has `issues_comments` and `changes_of_branches` (#569), and runs the per-plan
//! patterns in their place side by side, a few at a time.
//!
//! The questions and the answers are the commits of the plan's ref, and no `[questions]` or `[answers]` comment of
//! the tracker counts (#659). They are read from first lines alone (`answer::open_names`, #145):
//! `[questions] <plan>.<role> q1 q2` names every question of its commit, as `[answers]` names every answer.

use std::collections::{HashMap, HashSet};
use std::io::Write;

use crate::{answer, issue, prompt, starter};

mod json_form;

/// The steps of the flow, in order, as they are worked out. A step is shown to a person as its stage word.
pub const STEPS: [&str; 7] = [
    "Not planned",
    "Planned",
    "Accepted",
    "Tested",
    "Built",
    "Reviewed",
    "Fixed",
];

/// The stage words (#284): the step of a job, as a word and as the letter of the short form. A job not broken down has none.
const STAGES: [(&str, &str, char); 6] = [
    ("Planned", "planned", 'P'),
    ("Accepted", "accepted", 'A'),
    ("Tested", "tested", 'T'),
    ("Built", "built", 'B'),
    ("Reviewed", "reviewed", 'R'),
    ("Fixed", "fixed", 'F'),
];

/// The heading of a job that is done (#282): printed for `wb status <plan>` alone, never in the list, and not a stage.
pub const DONE: &str = "Done";

/// The heading of the jobs whose next move is a person's (#284).
pub const WAITING: &str = "Plans waiting for you";

/// The heading of the jobs whose next move is an agent's (#284).
pub const FLOW: &str = "Plans in the flow";

/// The most characters of a reason that a line says before it is cut (#311).
const REASON_LIMIT: usize = 200;

/// The last heading, for an issue that could not be read.
pub const NOT_READ: &str = "Not read";

/// What `--stage` takes besides the stage words: the issues that could not be read.
const NOT_READ_WORD: &str = "not read";

/// The words `--stage` takes, as a list (#284).
pub fn stage_words() -> Vec<&'static str> {
    STAGES.iter().map(|stage| stage.1).chain([NOT_READ_WORD]).collect()
}

/// The word that `word` names, matched without regard to case, or `None` when it is no stage word (#284).
pub fn stage_word_of(word: &str) -> Option<&'static str> {
    stage_words().into_iter().find(|known| known.eq_ignore_ascii_case(word))
}

/// How the jobs are printed (#284): as `git status` is, with its short and its porcelain forms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Long,
    Short,
    Porcelain,
    /// `--format json` (#378): one JSON object to a line, format 1.
    Json,
}

/// What a listing looks like: its form, and whether it is coloured (never in the porcelain form).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub form: Form,
    pub color: bool,
}

/// An issue as it was read.
struct Found {
    number: String,
    /// The name the plan's first commit holds, shown on its line before its hash (#757), where it holds one.
    name: Option<String>,
    /// The word a command that a line or a hint names takes for the plan (#757): its name where it names the plan
    /// alone, else its number as it is.
    word: String,
    /// The branch of the plan in the flow that is shown on its line, or `None` when it is not in the flow.
    branch: Option<String>,
    /// The open changes of that branch.
    changes: Vec<String>,
    /// How many commits of the local branch the branch at `origin` does not hold.
    unpushed: u64,
    /// The title, for `wb status <plan>` alone.
    title: Option<String>,
    /// Why the title could not be read, where `issue_address` failed (#558).
    title_unread: Option<String>,
    /// Why the findings open of the newest review could not be read (#639): they are left out, and this is said.
    findings_unread: Option<String>,
    step: &'static str,
    questions: Vec<String>,
    /// The answered questions (#639), by their whole names, in the order they were asked.
    answered: Vec<String>,
    /// The questions whose answer was amended (#553), by their whole names.
    amended: Vec<String>,
    /// The role and the question the plan waits for, as `waits_of` gives them: an answer that names `person`, else a
    /// question asked back (#732), else the newest answer that names a role (#226).
    waits: Option<(String, String)>,
    /// Whether a question is open that the person asked back (#732).
    asked_back: bool,
    /// The reason of a needs_person that no stamp has come after, as one line, escaped and cut (#311).
    person: Option<String>,
    /// The same reason as it was written, for the block `Needs a person:` of `wb status <plan>` (#368). It is never on a
    /// line.
    person_raw: Option<String>,
    /// The lines it was worked out from, for `wb status <plan>`.
    from: Vec<String>,
    /// The rounds that are known to have brought nothing back (#300), as the role and the number.
    empty: Vec<(String, u64)>,
    /// The roles whose stamps count, in the order of the stamps.
    roles: Vec<String>,
    /// One line for each acceptance that holds, by its object (#282).
    acceptances: Vec<String>,
    /// How the job was closed, where it was: by the acceptance of the work or by a merge (#282).
    closed: Option<Closed>,
    /// Whether the questions are not known: they are on the tracker (the ref holds no questions commit), and the
    /// pattern that reads it is not there (#238).
    tracker_unread: bool,
    /// The stamps and markers of the plan's ref, for the sessions of `wb status <plan>` (#284).
    ledger: Option<crate::stamps::Ledger>,
    /// Whether anything of `wb` is on the plan's ref: a stamp, a marker or a commit of questions or of needs_person, counted
    /// or not (#284). A job so begun has entered, with or without a plan's file.
    started: bool,
    /// Why the plan's ref is not as `wb` writes it, where it is not: nothing on it counts (#284).
    broken: Option<String>,
    /// The state of a plan of `wb plan` (#365): no file, written, stale, accepted, or not accepted and why.
    plan_state: Option<crate::plan::State>,
    /// The rounds that count (#378), each as its role, its number, the whole message of its stamp and what its signed end
    /// says: how it ended and how long it ran (#415, #680), oldest first.
    rounds: Vec<(String, u64, String, crate::ends::Said)>,
    /// The role and the round of the session whose needs_person `person` gives (#378): never its words. The round is
    /// none where no stamp of the role counts.
    asked_by: Option<(String, Option<u64>)>,
    /// The round that `wb start` gives the role of `asked_by` (#557), worked out as it works it out
    /// (`Stamps::round_of` over the stamps of the plan's ref). None where it would refuse the role, or none asked.
    start_round: Option<u64>,
    /// Whether the plan's file on the plan's ref holds questions under `questions` (#557): read only where the
    /// planner asked, as its next round is then the plan's move, or where answers have come after the last planner's
    /// round of a plan of `wb plan` (#661). False where there is no file or it cannot be read.
    file_questions: bool,
    /// Whether a plan of `wb plan` has a file that holds questions, every question is answered, and no planner's
    /// round has come after the answers to fold them in (#661): the plan waits for the planner, never for its
    /// acceptance.
    unfolded: bool,
    /// The role whose step follows the stage (#378), from the rounds of the review that the rule table allows:
    /// `person` after the fix of the last round, or after a review that left nothing to fix (#765, `no_must`), none where
    /// no role does (the plan has no stage yet).
    next: Option<&'static str>,
    /// The round that `wb start` gives the role of `next` (#639), worked out as it works it out (`Stamps::round_of`
    /// over the stamps of the plan's ref). None where it would refuse the role, or `next` names none or a person.
    next_start: Option<u64>,
    /// The round that `wb start` gives the role of `waits` (#722), where it names a role and not a person. None where
    /// it would refuse the role.
    waits_start: Option<u64>,
    /// The newest reviewer's round that counts, and whether a fixer's round of that number counts after it (#639).
    review: Option<(u64, bool)>,
    /// The findings of the level `must` or `open` of that round, read from the reviewer's comments on the plan's change
    /// (#639): for `wb status <plan>` alone, and none where they are not read.
    findings_open: Option<u64>,
    /// Whether the newest review left nothing to fix (#765): no fixer's round of its number counts after it, the plan's
    /// next step would be the fixer, a reviewer's comment of that round is found on the plan's change, and its findings
    /// hold none of the level `must` or `open`. The next step is then the person's merge of the change. False where the
    /// findings are not read.
    no_must: bool,
    /// The sessions of the plan that run on this machine (#704), as `clean::running` finds them: each as its role and
    /// round, oldest first. While one runs, the plan is nobody's move. Empty where no state folder is known.
    running: Vec<(String, String)>,
}

/// The rounds of review that the rule table allows (`review_rounds`), of the revision installed. The most restrictive,
/// one, where the table cannot be read.
pub(crate) fn review_rounds() -> i64 {
    static ROUNDS: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *ROUNDS.get_or_init(|| {
        crate::rules::load_revision()
            .map(|rules| rules.review_rounds)
            .unwrap_or(1)
    })
}

/// The word for a person where a role is named (#378).
const PERSON: &str = "person";

/// The role whose step follows `step` (#378): the tester after the acceptance, the coder after the tests, the reviewer
/// after the build, the fixer after a review, and the reviewer again after a fix while `reviews` is below the rounds of
/// review that the rule table allows. After the last round the fix is checked by a person (`always_to_a_person`):
/// `person`. Whether a review left a `must` finding to fix is on the change, not on the plan's ref.
fn next_role(step: &str, reviews: i64, allowed: i64) -> Option<&'static str> {
    match step {
        "Accepted" => Some("tester"),
        "Tested" => Some("coder"),
        "Built" => Some("reviewer"),
        "Reviewed" => Some("fixer"),
        "Fixed" if reviews < allowed => Some("reviewer"),
        // After the last round a person checks the fix (`always_to_a_person`): the most restrictive default.
        "Fixed" => Some(PERSON),
        _ => None,
    }
}

impl Found {
    /// The stage of the job as a word and a letter, or none for a job not broken down or one that is done (#284).
    fn stage(&self) -> Option<(&'static str, char)> {
        STAGES
            .iter()
            .find(|stage| stage.0 == self.step)
            .map(|stage| (stage.1, stage.2))
    }

    /// Why a person must move, as the letter of the short form: `Q` a question is open, `N` a session ended needing a
    /// person, `W` an answer waits for a person, `P` a plan awaits its acceptance, `L` a plan to look at or to plan
    /// (#284). None where an agent moves. A needs_person with no question open is a person's move (#722), but where the
    /// planner asked and its file is not to be accepted: then it is the planner's next round, which a person starts
    /// (`L`, #557). While a session of the plan runs, it comes before every one of them: no person moves until it ends
    /// (#704).
    fn person_move(&self) -> Option<char> {
        if self.running.is_empty() {
            self.move_held()
        } else {
            None
        }
    }

    /// The person's move as `person_move` gives it where no session of the plan runs (#704).
    fn move_held(&self) -> Option<char> {
        if self.closed.is_some() {
            return None;
        }
        if self.asked_back {
            // The role that asked moves, with every open question, and no person does (#732), but where an answer waits
            // for one: that comes first, as `wb start` refuses every role for it (WB-BUILD-461).
            self.waits
                .as_ref()
                .is_some_and(|(role, _)| role == PERSON)
                .then_some('W')
        } else if !self.questions.is_empty() {
            Some('Q')
        } else if self.person.is_some() && self.next_round().is_none() {
            Some('N')
        } else if self.waits.as_ref().is_some_and(|(role, _)| role == "person") {
            Some('W')
        } else if self.unfolded {
            // The answers are not folded into the plan's file yet: the planner's round, which a person starts (#661).
            Some('L')
        } else if self.next_round().is_some() {
            // As any plan whose next step is the planner: a person starts it (#557).
            Some('L')
        } else if self.no_must {
            // A review left nothing to fix: a person looks at the change and merges it (#765).
            Some('L')
        } else {
            self.state_move()
        }
    }

    /// The person's move that the plan's own state gives (#284, #365), whatever a session said.
    fn state_move(&self) -> Option<char> {
        if let Some(state) = &self.plan_state {
            // A plan of `wb plan` (#365): with no file or stale, a person runs the planner; written or not accepted, a
            // person accepts it; accepted, an agent moves.
            use crate::plan::State;
            match state {
                State::NoFile | State::Stale(_) => Some('L'),
                State::Written | State::Void(_) => Some('P'),
                State::Accepted(..) => None,
            }
        } else if self.step == "Planned" {
            Some('P')
        } else if self.step == "Not planned" && (self.started || self.unpushed > 0) {
            // No plan's file yet, but `wb` has begun the job or work is not pushed: a person must look (#284).
            Some('L')
        } else {
            None
        }
    }

    /// Whether the person's move is `L` because the plan's own state gives it (`state_move`): a plan of `wb plan` with
    /// no file or a stale one, which a person runs the planner for (#810). Not where the `L` comes from answers not
    /// folded in (#661), the planner's next round (#557) or a review that left nothing to fix (#765), and not while a
    /// session of the plan runs (#704). The guard of the planner's next round decides nothing in `waits_for`, the one
    /// caller: `next_round` is only ever the planner's, and `waits_for` names it with the reason `needs_person` before
    /// it asks here. So no test can fail without it. It is kept so that the helper says what its name says on its own.
    fn planner_to_look(&self) -> bool {
        use crate::plan::State;
        self.person_move() == Some('L')
            && !self.unfolded
            && self.next_round().is_none()
            && !self.no_must
            && matches!(self.plan_state, Some(State::NoFile | State::Stale(_)))
    }

    /// Whether a needs_person is open with no question open and its questions were read: none is open, as `wb answer
    /// --show` finds none (#557, #722).
    fn asked_with_no_question(&self) -> bool {
        self.closed.is_none() && self.person.is_some() && self.questions.is_empty() && !self.tracker_unread
    }

    /// The planner's next round after its needs_person with no question open (#557), with the round `wb start` gives
    /// it: only where the plan's next step is the planner, its file holding questions or the plan's state not one to
    /// accept. Where it is to accept, or another role asked, a person looks (`N`, #722).
    fn next_round(&self) -> Option<(&str, u64)> {
        if !self.asked_with_no_question() {
            return None;
        }
        let ((asked, _), round) = (self.asked_by.as_ref()?, self.start_round?);
        if asked != "planner" || (!self.file_questions && self.state_move() == Some('P')) {
            return None;
        }
        Some((asked.as_str(), round))
    }

    /// The role and the round to go on with once a person has acted on a needs_person of another role than the
    /// planner, with no question open (#722): the role whose step follows the stage (`next`, the order of the roles),
    /// with the round `wb start` gives it. None where `wb start` would refuse the role that asked (a fixer with no
    /// reviewer stamp), the order gives a person or no role, or `wb start` would refuse that role; and while a session of
    /// the plan runs, as no hint to start a role is given then (#704).
    fn go_on(&self) -> Option<(&str, u64)> {
        if !self.asked_with_no_question() || !self.running.is_empty() {
            return None;
        }
        let ((asked, _), _) = (self.asked_by.as_ref()?, self.start_round?);
        if asked == "planner" {
            return None;
        }
        match (self.next, self.next_start) {
            (Some(role), Some(round)) if role != PERSON => Some((role, round)),
            _ => None,
        }
    }

    /// The role and the round an agent moves with where no person does and no session of the plan runs (#722), as
    /// `waits_for` names it in the JSON form: the role an answer waits for, or the role whose step follows the stage;
    /// with the round `wb start` gives it. None where `wb start` would refuse the role, or no role follows.
    fn agent_round(&self) -> Option<(&str, u64)> {
        if self.closed.is_some() || !self.running.is_empty() || self.person_move().is_some() {
            return None;
        }
        match (&self.waits, self.next) {
            (Some((role, _)), _) => Some((role.as_str(), self.waits_start?)),
            (None, Some(role)) if role != PERSON => Some((role, self.next_start?)),
            _ => None,
        }
    }

    /// The words that name a round with its command, as `coder round 3 (wb start coder 54)`: the planner's next round
    /// (#557), or the round of the agent that moves (#722).
    fn next_round_words(&self) -> Option<String> {
        self.next_round().or_else(|| self.agent_round()).map(|(role, round)| {
            format!(
                "{} round {} (wb start {} {})",
                issue::shown(role),
                round,
                issue::shown(role),
                issue::shown(&self.word)
            )
        })
    }

    /// The words of the person's merge after a review with no must (#765), as `you (merge #26)`: where that is the
    /// person's move, and the plan has a change.
    fn merge_words(&self) -> Option<String> {
        if !self.no_must || self.person_move() != Some('L') || self.next_round().is_some() || self.unfolded {
            return None;
        }
        let change = self.changes.first()?;
        Some(format!("you (merge #{})", issue::shown(change)))
    }

    /// The line of the newest review (#639): `review round <r>: <n> findings open, no fixer round after it`, or ending
    /// `fixer round <r> after it`. Where the findings were not read, their count is left out.
    fn review_line(&self) -> Option<String> {
        let (round, fixed) = self.review?;
        let open = match self.findings_open {
            Some(1) => "1 finding open, ".to_string(),
            Some(n) => format!("{} findings open, ", n),
            None => String::new(),
        };
        let after = if fixed {
            format!("fixer round {} after it", round)
        } else {
            "no fixer round after it".to_string()
        };
        Some(format!("review round {}: {}{}\n", round, open, after))
    }

    /// Whether a plan of `wb plan` is stale, or written and not accepted: the tester, the first agent step after the
    /// acceptance, cannot start for the plan's own state (#367). Never while a session of the plan runs (#704).
    fn blocks_the_tester(&self) -> bool {
        use crate::plan::State;
        // A plan whose answers are not folded in waits for the planner, not for its acceptance (#661).
        self.closed.is_none()
            && self.running.is_empty()
            && !self.unfolded
            && matches!(self.plan_state, Some(State::Stale(_) | State::Written))
    }

    /// Whether a session of the plan runs where, with none running, a person would move, a needs_person would be
    /// said, or a next round would be named (#704).
    fn holds_back(&self) -> bool {
        !self.running.is_empty()
            && self.closed.is_none()
            && (self.move_held().is_some() || self.person.is_some() || self.next_round().is_some())
    }

    /// The words of the sessions of the plan that run (#704), as `running: planner round 2`, oldest first.
    fn running_words(&self) -> Vec<String> {
        self.running
            .iter()
            .map(|(role, round)| format!("running: {} round {}", issue::shown(role), issue::shown(round)))
            .collect()
    }

    /// Whether the list has a line for the job (#284): it has a stage or a person to move, and is not done.
    fn listed(&self) -> bool {
        // A plan of `wb plan` is listed in every state (#365), as `wb status` says what waits for a person.
        self.closed.is_none() && (self.stage().is_some() || self.person_move().is_some() || self.plan_state.is_some())
    }

    /// The text after the columns: the stage word, and what a person must do or knows (#284).
    fn text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some((word, _)) = self.stage() {
            parts.push(word.to_string());
        }
        if let Some(state) = &self.plan_state {
            parts.push(issue::shown(&state.words()));
        }
        match self.questions.len() {
            0 => {}
            1 => parts.push("1 question open".to_string()),
            n => parts.push(format!("{} questions open", n)),
        }
        if let Some((_, name)) = self.waits.as_ref().filter(|(role, _)| role == "person") {
            parts.push(format!("waits for person ({})", issue::shown(name)));
        }
        if self.person_move() == Some('L') && self.plan_state.is_none() && self.step == "Not planned" {
            parts.push("no plan's file yet".to_string());
        }
        if self.unpushed > 0 {
            parts.push(format!("{} not pushed", self.unpushed));
        }
        // The line holds no word of a session's (#368): the role, the round, and where the reason is read, with no
        // question open too (#722). It names the next round with its command where the planner's next round is the
        // move (#557), or where an agent moves, as `waits_for` names it (#722).
        // While a session of the plan runs, it names the session where the session holds back a person's move or a
        // next round, and no next round to start (#704). A plan whose move is an agent's anyway names no next round.
        if self.holds_back() {
            parts.extend(self.running_words());
        } else if let Some(words) = self.next_round_words() {
            parts.push(format!("next: {}", words));
        } else if let Some(words) = self.merge_words() {
            parts.push(format!("next: {}", words));
        } else if self.person.is_some() {
            parts.push(match &self.asked_by {
                Some((role, Some(round))) => format!(
                    "needs a person ({} round {}: wb status {})",
                    issue::shown(role),
                    round,
                    issue::shown(&self.word)
                ),
                Some((role, None)) => format!(
                    "needs a person ({}: wb status {})",
                    issue::shown(role),
                    issue::shown(&self.word)
                ),
                None => format!("needs a person (wb status {})", issue::shown(&self.word)),
            });
        }
        parts.join(", ")
    }
}

/// How a job is done (#282).
struct Closed {
    /// The line that says it, for `wb status <plan>`.
    line: String,
    /// The sentence that says it, for a refusal.
    said: String,
}

/// A branch or a remote branch: how it is read with `git show`, and the name it has.
pub(crate) struct Branch {
    full: String,
    pub(crate) name: String,
}

/// Runs git in `root`, with no replace ref: the files, the acceptances and the commits an acceptance's tag is matched
/// against are what the objects are, never what a replace ref says they are (#235).
pub(crate) fn git(root: &str, args: &[&str]) -> Option<Vec<u8>> {
    let mut all = vec!["--no-replace-objects", "-C", root];
    all.extend(args);
    crate::detect::git_output(&all, None)
        .filter(|run| run.status.success())
        .map(|run| run.stdout)
}

/// The local branches and those of `origin`, local first.
pub(crate) fn branches(root: &str) -> Vec<Branch> {
    let Ok(listed) = crate::plan::git(
        root,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes/origin",
        ],
        None,
    ) else {
        return Vec::new();
    };
    let listed = String::from_utf8_lossy(&listed).to_string();
    let mut found: Vec<Branch> = Vec::new();
    for full in listed.lines() {
        let name = full
            .strip_prefix("refs/heads/")
            .or_else(|| full.strip_prefix("refs/remotes/origin/"));
        if let Some(name) = name.filter(|name| *name != "HEAD") {
            found.push(Branch {
                full: full.to_string(),
                name: name.to_string(),
            });
        }
    }
    found.sort_by_key(|branch| !branch.full.starts_with("refs/heads/"));
    found
}

/// The ref of the default branch of `origin`: `refs/remotes/origin/HEAD`, else `origin/main`, `main`,
/// `origin/master`, `master`. `None` when none is there. It is `signers::default_branch`, read with no variable `GIT_*`
/// and no lazy fetch, so `wb status` and every other command find it in one way (#565).
pub(crate) fn default_branch(root: &str) -> Option<String> {
    crate::signers::default_branch(root)
}

/// The patch id (`git patch-id --stable`) of each diff that `git diff-tree -p --root --stdin` prints for `lines`, under
/// the commit it prints it for: the first commit of its line. A line of one commit is its diff from its parent, none
/// for a merge; a line `<tip> <base>` is the diff from `base` to `tip`. Two git processes, the one's output piped into
/// the other, however many lines there are (#681). Both are plumbing, so a setting of `diff.*` changes neither side of
/// what is compared. Empty where git could not be run.
fn patch_ids(root: &str, lines: String) -> std::collections::HashMap<String, String> {
    use std::process::{Command, Stdio};
    let run = || -> Option<Vec<u8>> {
        // Both read as `signers::git` reads: no lazy fetch, no graft, no `GIT_*` of this process (#701).
        let mut diffs = Command::new("git");
        crate::signers::read_only(&mut diffs);
        let mut diffs = diffs
            .args([
                "--no-replace-objects",
                "-C",
                root,
                "diff-tree",
                "-p",
                "--root",
                "--stdin",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let (Some(mut stdin), Some(out)) = (diffs.stdin.take(), diffs.stdout.take()) else {
            let _ = diffs.kill();
            let _ = diffs.wait();
            return None;
        };
        let mut ids = Command::new("git");
        crate::signers::read_only(&mut ids);
        let ids = ids
            .args(["--no-replace-objects", "-C", root, "patch-id", "--stable"])
            .stdin(Stdio::from(out))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        // The lines are written from a thread, so that many cannot wait for the output to be read.
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(lines.as_bytes());
        });
        let output = ids.and_then(|ids| ids.wait_with_output());
        let _ = writer.join();
        let listed = diffs.wait().ok().filter(|ended| ended.success());
        let output = output.ok().filter(|run| run.status.success())?;
        listed.map(|_| output.stdout)
    };
    run()
        .map(|out| {
            String::from_utf8_lossy(&out)
                .lines()
                .filter_map(|line| {
                    let mut words = line.split_whitespace();
                    let id = words.next()?.to_string();
                    Some((words.next()?.to_string(), id))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What `git rev-list --parents --stdin` prints for `input`, with no replace ref, as `git` runs it. `None` where git
/// could not be run or failed.
fn rev_list_parents(root: &str, input: String) -> Option<Vec<u8>> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("git")
        .args(["--no-replace-objects", "-C", root, "rev-list", "--parents", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    // Written from a thread, as in `patch_ids`, so that git never waits for its output to be read.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let output = child.wait_with_output();
    let _ = writer.join();
    output.ok().filter(|run| run.status.success()).map(|run| run.stdout)
}

/// A branch checked for a squash merge: its ref, its tip, and its merge base with the default branch.
struct Change {
    full: String,
    tip: String,
    base: String,
}

/// The merge base with the default branch of each branch of `tips` (its ref and its tip), as `git merge-base` gives
/// it, for all the branches together (#681): one `git rev-list --parents` of the commits of the branches that the
/// default branch does not hold. Where those commits of a branch have one parent that the default branch holds, that
/// commit is the merge base, as every commit the two share is behind it. Where they have more than one, `git
/// merge-base` is asked for that branch alone; where it finds none, the branch is left out.
fn bases_of(root: &str, default: &str, tips: &[(String, String)]) -> Vec<Change> {
    use std::collections::{HashMap, HashSet};
    if tips.is_empty() {
        return Vec::new();
    }
    // The tips and `^<default>` go on standard input, so that no count of branches is past the limit of a command line.
    let mut input: String = tips.iter().map(|(_, tip)| format!("{}\n", tip)).collect();
    input.push_str(&format!("^{}\n", default));
    let listed = rev_list_parents(root, input).unwrap_or_default();
    let own: HashMap<String, Vec<String>> = String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace().map(str::to_string);
            Some((words.next()?, words.collect()))
        })
        .collect();
    tips.iter()
        .filter_map(|(full, tip)| {
            let mut seen = HashSet::new();
            let mut outside = HashSet::new();
            let mut next = vec![tip.as_str()];
            while let Some(commit) = next.pop() {
                match own.get(commit) {
                    Some(parents) if seen.insert(commit) => next.extend(parents.iter().map(String::as_str)),
                    Some(_) => {}
                    None => {
                        outside.insert(commit);
                    }
                }
            }
            let base = match (outside.len(), outside.iter().next()) {
                (1, Some(base)) if !seen.is_empty() => base.to_string(),
                _ => {
                    let base = git(root, &["merge-base", default, tip])?;
                    String::from_utf8_lossy(&base).trim().to_string()
                }
            };
            Some(Change {
                full: full.clone(),
                tip: tip.clone(),
                base,
            })
        })
        .collect()
}

/// The refs of the changes whose whole change is a commit of the default branch after that branch's own merge base.
/// This finds a squash merge, whose commit is never an ancestor of the branch. A squash whose diff differs from the
/// branch's is not found. The commits of the default branch are read once for all the changes, from the merge bases
/// they share, and their patch ids, with the patch id of each branch's diff from its merge base, come from one `git
/// diff-tree` and one `git patch-id` and are held for this run alone (#559, #681). A commit of that log that a branch's
/// own merge base holds never counts for that branch.
fn squashed(root: &str, default: &str, changes: &[Change]) -> Vec<String> {
    use std::collections::{HashMap, HashSet};
    if changes.is_empty() {
        return Vec::new();
    }
    let mut bases: Vec<&str> = changes.iter().map(|change| change.base.as_str()).collect();
    bases.sort_unstable();
    bases.dedup();
    // The commits that every base holds are in no branch's range, so the log leaves them out.
    let shared: Vec<String> = if bases.len() == 1 {
        vec![bases[0].to_string()]
    } else {
        let mut args = vec!["merge-base", "--octopus", "--all"];
        args.extend(bases.iter().copied());
        git(root, &args)
            .map(|out| {
                String::from_utf8_lossy(&out)
                    .split_whitespace()
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut range = vec![default.to_string()];
    range.extend(shared.iter().map(|commit| format!("^{}", commit)));
    let mut list = vec!["rev-list", "--parents"];
    list.extend(range.iter().map(String::as_str));
    let Some(listed) = git(root, &list) else {
        return Vec::new();
    };
    let parents: HashMap<String, Vec<String>> = String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace().map(str::to_string);
            Some((words.next()?, words.collect()))
        })
        .collect();
    // Each commit of the range, diffed from its parent as `git log -p` diffs it, and each branch from its merge base.
    let mut lines = String::new();
    for commit in parents.keys() {
        lines.push_str(commit);
        lines.push('\n');
    }
    for change in changes {
        lines.push_str(&format!("{} {}\n", change.tip, change.base));
    }
    let ids = patch_ids(root, lines);
    let mut logged: Vec<(&str, &str)> = parents
        .keys()
        .filter_map(|commit| Some((ids.get(commit)?.as_str(), commit.as_str())))
        .collect();
    logged.sort_unstable();
    // The commits of the range that a base holds, found once for each base that needs them.
    let mut held_by: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut done = Vec::new();
    for change in changes {
        // A branch with no change from its merge base has no patch id, and is not done.
        let Some(id) = ids.get(&change.tip) else {
            continue;
        };
        let matching: Vec<&str> = logged
            .iter()
            .filter(|(logged, _)| logged == id)
            .map(|(_, commit)| *commit)
            .collect();
        if matching.is_empty() {
            continue;
        }
        let held = held_by.entry(change.base.as_str()).or_insert_with(|| {
            let mut held = HashSet::new();
            let mut next = vec![change.base.as_str()];
            while let Some(commit) = next.pop() {
                if let Some((own, up)) = parents.get_key_value(commit) {
                    if held.insert(own.as_str()) {
                        next.extend(up.iter().map(String::as_str));
                    }
                }
            }
            held
        });
        if matching.iter().any(|commit| !held.contains(commit)) {
            done.push(change.full.clone());
        }
    }
    done
}

/// The local branches whose upstream at `origin` is gone, as after `git fetch --prune`.
fn upstream_gone(root: &str) -> Option<Vec<String>> {
    let listed = git(
        root,
        &["for-each-ref", "--format=%(refname) %(upstream:track)", "refs/heads"],
    )?;
    Some(
        String::from_utf8_lossy(&listed)
            .lines()
            .filter_map(|line| line.strip_suffix(" [gone]"))
            .map(str::to_string)
            .collect(),
    )
}

/// The refs of the branches in the flow: those whose tip holds a commit that the default branch does not, less
/// the branches of an issue that are done (their upstream is gone, or their whole change is on the default
/// branch). `Err` when git could not list the refs.
pub(crate) fn in_flow(root: &str, default: &str, pattern: &str) -> Result<Vec<String>, String> {
    let fail = || "git could not list the branches, so no plan is read".to_string();
    let listed = git(
        root,
        &[
            "for-each-ref",
            "--no-merged",
            default,
            "--format=%(objectname) %(refname)",
            "refs/heads",
            "refs/remotes/origin",
        ],
    )
    .ok_or_else(fail)?;
    let gone = upstream_gone(root).ok_or_else(fail)?;
    let listed = String::from_utf8_lossy(&listed);
    let tips: Vec<(&str, &str)> = listed
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(tip, full)| (full, tip))
        .collect();
    let listed: String = tips.iter().map(|(full, _)| format!("{}\n", full)).collect();
    // A branch of an issue whose upstream is gone is done, and is never diffed.
    let (checked, kept): (Vec<&str>, Vec<&str>) = listed.lines().partition(|full| {
        let name = full
            .strip_prefix("refs/heads/")
            .or_else(|| full.strip_prefix("refs/remotes/origin/"))
            .unwrap_or(full);
        issue_of(pattern, name).is_some()
    });
    let checked: Vec<&str> = checked
        .into_iter()
        .filter(|full| !gone.iter().any(|branch| branch == full))
        .collect();
    let checked_tips: Vec<(String, String)> = tips
        .iter()
        .filter(|(full, _)| checked.contains(full))
        .map(|(full, tip)| (full.to_string(), tip.to_string()))
        .collect();
    let changes = bases_of(root, default, &checked_tips);
    let done = squashed(root, default, &changes);
    Ok(listed
        .lines()
        .filter(|full| kept.contains(full) || (checked.contains(full) && !done.iter().any(|branch| branch == full)))
        .map(str::to_string)
        .collect())
}

/// How many commits `local` holds that `other` does not.
fn ahead(root: &str, local: &str, other: &str) -> u64 {
    git(root, &["rev-list", "--count", local, &format!("^{}", other)])
        .and_then(|count| String::from_utf8_lossy(&count).trim().parse().ok())
        .unwrap_or(0)
}

/// Whether a branch is the plan's: it is the pattern `branch` with the plan filled, or starts with it and a `-`.
pub(crate) fn is_of(pattern: &str, issue: &str, name: &str) -> bool {
    let start = pattern.replace(issue::PLAN_WORD, issue);
    pattern.contains(issue::PLAN_WORD) && (name == start || name.starts_with(&format!("{}-", start)))
}

/// The branch of the plan that is shown: the first of the plan's branches in the flow, a local one before one at
/// `origin`. `word` stands for `{plan}` in the pattern (`plan::branch_word`).
fn shown_of<'b>(pattern: &str, word: &str, all: &'b [Branch], flow: &[String]) -> Option<&'b Branch> {
    all.iter()
        .find(|branch| is_of(pattern, word, &branch.name) && flow.contains(&branch.full))
}

/// The plan that a branch is of, by the pattern: what stands where `{plan}` stands, up to the digits' end.
fn issue_of(pattern: &str, name: &str) -> Option<String> {
    let (before, _) = pattern.split_once(issue::PLAN_WORD)?;
    let rest = name.strip_prefix(before)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = &rest[digits.len()..];
    (!digits.is_empty() && (after.is_empty() || after.starts_with('-'))).then_some(digits)
}

/// The plan's file on the plan's ref (#404) and, where its acceptance holds, the text of the acceptance. Whether the
/// plan has a branch is said in `from` too.
fn on_branches(
    root: &str,
    number: &str,
    pattern: &str,
    all: &[Branch],
    keys: &crate::signers::Keys,
    from: &mut Vec<String>,
) -> (bool, Option<String>) {
    let word = crate::plan::branch_word(root, number);
    if !all.iter().any(|branch| is_of(pattern, &word, &branch.name)) {
        from.push(format!("no branch of the plan, from the pattern `branch`: {}", pattern));
    }
    let full = crate::stamps::full(number);
    let bytes = match issue::on_ref(root, number) {
        Ok(Some((_, bytes))) => bytes,
        Ok(None) => {
            from.push(format!("{}: no plan's file", full));
            return (false, None);
        }
        Err(why) => {
            from.push(format!("{}: {}", full, why));
            return (false, None);
        }
    };
    let Some(body) = issue::accepted_on_ref(root, number, &bytes) else {
        from.push(format!("{}: the plan's file, and no acceptance holds for it", full));
        for tag in issue::unsigned_acceptances(root, number) {
            from.push(format!("{}: unsigned, so it is no acceptance", tag));
        }
        return (true, None);
    };
    from.push(format!(
        "{}: the plan's file and an acceptance, which holds for it",
        full
    ));
    match crate::signers::file_signed(root, keys, number, &bytes, &body) {
        crate::signers::Signed::Void(why) => {
            from.push(why);
            (true, None)
        }
        crate::signers::Signed::Good(said) => {
            from.push(said);
            (true, Some(body))
        }
    }
}

/// Whether the acceptance `body` of the plan's file `bytes` of `number` counts by its signature (#235): it does where
/// its signed tag checks, and never where `.watchbill/signers` is missing (#323).
fn signed_holds(root: &str, number: &str, bytes: &[u8], body: &str, keys: &crate::signers::Keys) -> bool {
    !matches!(
        crate::signers::file_signed(root, keys, number, bytes, body),
        crate::signers::Signed::Void(_)
    )
}

/// Whether the acceptance `body` of the issue `number` is void (#290): where a `[stamp] planner` counts on the plan's ref,
/// one whose time is not before it (#236). A job of its plan changed after it voids its tag (#365), which is read with
/// the file. What decided it is said in `from`.
fn voided(
    root: &str,
    number: &str,
    body: &str,
    ledger: &crate::stamps::Ledger,
    from: &mut Vec<String>,
) -> Result<bool, String> {
    // On a plan's ref that is not as `wb` writes it, a planner round cannot be told, so the acceptance counts as void
    // (the review of #328); the line of the ledger names the commit.
    if ledger.broken.is_some() {
        from.push(format!(
            "the acceptance counts for nothing: nothing on {} counts",
            ledger.full
        ));
        return Ok(true);
    }
    let planner = ledger.has_planner();
    if planner && crate::plan::planned_again(root, number, &crate::plan::accepted_time(body))? {
        from.push("a [stamp] planner not before the acceptance: planned again after it".to_string());
        return Ok(true);
    }
    Ok(false)
}

/// The value of the line `<key>: ` of an acceptance's text.
fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| line.strip_prefix(key))
}

/// The line `accepted: the plan's file ...` of an acceptance that holds, by its object (#282).
fn file_line(body: &str) -> String {
    let hash: String = value_of(body, "sha256: ").unwrap_or("").chars().take(12).collect();
    format!(
        "accepted: the plan's file {} ({}, {})",
        issue::shown(&hash),
        issue::shown(value_of(body, "by: ").unwrap_or("")),
        issue::shown(value_of(body, "time: ").unwrap_or(""))
    )
}

/// The name of a ref as a person writes it: without `refs/heads/` and `refs/remotes/`.
fn short_ref(full: &str) -> &str {
    full.strip_prefix("refs/heads/")
        .or_else(|| full.strip_prefix("refs/remotes/"))
        .unwrap_or(full)
}

/// Whether the plan's ref holds the plan's file and an acceptance that holds for it (#404).
fn default_holds(root: &str, number: &str, keys: &crate::signers::Keys) -> bool {
    let Some((bytes, Some(body))) = issue::file_and_acceptance(root, number) else {
        return false;
    };
    signed_holds(root, number, &bytes, &body, keys)
}

/// How a job is closed, from git alone (#282): the record of the acceptance of its work holds on a branch of the plan,
/// or no branch of the plan is in the flow and the default branch holds the plan's file with its acceptance. The
/// record is read on every branch of the issue, a local one before one at `origin`. A record counts only where its
/// signed tag checks against `.watchbill/signers` of the default branch (#235, #323); why one does not is said in `from`.
/// The list is `keys` where `wb status` read it once for the run (#565), else it is read here when it is first needed.
fn closing(
    root: &str,
    number: &str,
    pattern: &str,
    all: &[Branch],
    flow: &[String],
    default: &str,
    keys: Option<&crate::signers::Keys>,
    from: &mut Vec<String>,
) -> Option<Closed> {
    let loaded = std::cell::OnceCell::new();
    let keys = || keys.unwrap_or_else(|| loaded.get_or_init(|| crate::signers::load(root)));
    let word = crate::plan::branch_word(root, number);
    let mine = || all.iter().filter(|branch| is_of(pattern, &word, &branch.name));
    let work = |record: &crate::finished::Record, on: &str| {
        let said = crate::finished::said(&record.commit, &[]);
        let not_run = if record.not_run.is_empty() {
            String::new()
        } else {
            format!("; not run: {}", issue::shown(&record.not_run.join(", ")))
        };
        let line = format!(
            "accepted: {} ({}, {}{})",
            said,
            issue::shown(&record.by),
            issue::shown(&record.time),
            not_run
        );
        Closed {
            line,
            said: format!("its work is accepted ({}, on {})", said, issue::shown(on)),
        }
    };
    let signed = |record: &crate::finished::Record, body: &str, from: &mut Vec<String>| {
        let verdict = crate::signers::work_signed(root, keys(), number, &record.commit, body);
        match verdict {
            crate::signers::Signed::Void(why) => {
                from.push(why);
                false
            }
            _ => true,
        }
    };
    // The newest acceptance of the work on the plan's ref (#404): it holds on the branch whose tip is the commit it names.
    // The plan's ref is read once here: for the newest acceptance and, where no branch is left, the base of the work.
    let ledger = crate::stamps::read_with(root, number, keys()).ok();
    let newest = ledger.as_ref().and_then(crate::finished::newest_in);
    if let Some((record, body)) = &newest {
        for branch in mine() {
            if crate::finished::names_tip(root, record, &branch.full) && signed(record, body, from) {
                return Some(work(record, &branch.name));
            }
        }
    }
    // The commit it names reached the default branch with the merge of the branch: no branch is needed then, but a
    // branch of the plan in the flow, with a commit after it, puts the job back (#282). Read as `signers::git` reads: in a
    // partial clone without the commit, git would fetch it from the server (#701).
    if let Some((record, body)) = &newest {
        if !mine().any(|branch| flow.contains(&branch.full))
            && crate::signers::git(root, &["merge-base", "--is-ancestor", &record.commit, default], None).is_ok()
            && signed(record, body, from)
        {
            return Some(work(record, short_ref(default)));
        }
    }
    // No branch of the plan is left, as where a git server deletes the branch on merge: the work is merged where a
    // commit of the default branch is its squash (#701).
    if let Some((record, body)) = &newest {
        if mine().next().is_none() {
            let base = ledger.as_ref().and_then(crate::stamps::work_base);
            match squash_of(root, &record.commit, base.as_deref(), default) {
                Squash::Found if signed(record, body, from) => {
                    let into = short_ref(default);
                    return Some(Closed {
                        line: format!("merged: into {}", issue::shown(into)),
                        said: format!("its change is merged into {}", issue::shown(into)),
                    });
                }
                Squash::Missing => {
                    let line = format!(
                        "{} is not in the repository, so git cannot say whether it was merged",
                        crate::finished::said(&record.commit, &[])
                    );
                    if !from.contains(&line) {
                        from.push(line);
                    }
                    return None;
                }
                _ => {}
            }
        }
    }
    // A branch of the plan is there, none is in the flow, one holds work after the base of the plan's first round of
    // work, and the plan's file holds its acceptance. With no branch left, or one with no work, git does not say that
    // the change on the default branch was this plan's.
    if mine().next().is_none()
        || mine().any(|branch| flow.contains(&branch.full))
        || !default_holds(root, number, keys())
        || !mine().any(|branch| has_work(root, number, &branch.full, keys()))
    {
        return None;
    }
    let into = short_ref(default);
    Some(Closed {
        line: format!("merged: into {}", issue::shown(into)),
        said: format!("its change is merged into {}", issue::shown(into)),
    })
}

/// What git says of the squash of accepted work whose branch is gone (#701).
enum Squash {
    /// A commit of the default branch has the patch id of the work.
    Found,
    /// None has, or git cannot say.
    NotFound,
    /// The accepted commit is not in the repository.
    Missing,
}

/// Whether a commit of the default branch, after the merge base of `commit` and the default branch, has the patch id
/// of the accepted work: the diff from `base`, the base of the plan's first round of work, to `commit` (#701). Three git
/// processes: one `git rev-list --parents` of the default branch without the commits that `commit` holds (so without
/// what its merge base holds), and one `git diff-tree` piped into one `git patch-id` for those commits and the work
/// together, as `squashed` reads them. Where the rev-list fails, `git cat-file -e` says whether `commit` is missing.
fn squash_of(root: &str, commit: &str, base: Option<&str>, default: &str) -> Squash {
    let range = format!("^{}", commit);
    // Read as `signers::git` reads, so that a partial clone never asks its server for what is missing (WB-STATUS-376).
    let read = |args: &[&str]| crate::signers::git(root, args, None).ok();
    let Some(listed) = read(&["rev-list", "--parents", default, &range, "--"]) else {
        let there = read(&["cat-file", "-e", &format!("{}^{{commit}}", commit)]).is_some();
        return if there { Squash::NotFound } else { Squash::Missing };
    };
    let Some(base) = base else {
        return Squash::NotFound;
    };
    // Each commit of the range with one parent or none: a merge has no diff of its own in `patch_ids`.
    let listed = String::from_utf8_lossy(&listed);
    let logged: Vec<&str> = listed
        .lines()
        .filter(|line| line.split_whitespace().count() <= 2)
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    if logged.is_empty() {
        return Squash::NotFound;
    }
    let mut lines: String = logged.iter().map(|one| format!("{}\n", one)).collect();
    lines.push_str(&format!("{} {}\n", commit, base));
    let ids = patch_ids(root, lines);
    match ids.get(commit) {
        Some(work) if logged.iter().any(|one| ids.get(*one) == Some(work)) => Squash::Found,
        _ => Squash::NotFound,
    }
}

/// Whether the branch `full` holds work: a path other than the plan's own files of before #404 changes between the base
/// of the first round of work on the plan's ref (a stamp that counts, of a role after the planner) and the branch's tip.
/// Trees are compared, so a squash does not hide it.
fn has_work(root: &str, number: &str, full: &str, keys: &crate::signers::Keys) -> bool {
    let Some(added) = crate::stamps::read_with(root, number, keys)
        .ok()
        .and_then(|ledger| crate::stamps::work_base(&ledger))
    else {
        return false;
    };
    let own: Vec<String> = ["yml", "accepted", "finished"]
        .iter()
        .map(|end| format!("{}/{}.{}", issue::FOLDER, number, end))
        .collect();
    let Some(names) = git(root, &["diff", "--name-only", "--no-renames", "-z", &added, full]) else {
        return false;
    };
    names
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .any(|name| !own.iter().any(|one| one.as_bytes() == name))
}

/// Why the job `number` is done, in words, or none where it is not or git cannot say (#282): for `wb revert` and for
/// the views that `wb clean` removes.
pub(crate) fn done_of(root: &str, number: &str) -> Option<String> {
    let pattern = prompt::pattern_of(root, "branch")
        .ok()
        .flatten()
        .unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string());
    let default = default_branch(root)?;
    let flow = in_flow(root, &default, &pattern).ok()?;
    closing(
        root,
        number,
        &pattern,
        &branches(root),
        &flow,
        &default,
        None,
        &mut Vec::new(),
    )
    .map(|closed| closed.said)
}

/// Whether the commit `commit` (as the views name it) is in the default branch: git says it is an ancestor of it.
pub(crate) fn in_default(root: &str, commit: &str) -> bool {
    if !crate::finished::is_object(commit) {
        return false;
    }
    let Some(default) = default_branch(root) else {
        return false;
    };
    crate::detect::git_output(
        &[
            "--no-replace-objects",
            "-C",
            root,
            "merge-base",
            "--is-ancestor",
            &format!("{}^{{commit}}", commit),
            &default,
        ],
        None,
    )
    .is_some_and(|run| run.status.code() == Some(0))
}

/// What `wb accept` needs to know of a job (#282).
pub(crate) struct Inspected {
    /// The roles whose stamps count: after the last planner, not taken back, a round that brought nothing back left out.
    pub roles: Vec<String>,
    /// The questions no answer has closed.
    pub questions: Vec<String>,
    /// The plan's branch as the list shows it (#299): the first of the plan's branches in the flow, its own before the
    /// one at `origin`; none where no branch is in the flow.
    pub branch: Option<String>,
}

/// Reads the job `number` as `wb status` does, for `wb accept`: `Err` says why it cannot be read.
pub(crate) fn inspect(root: &str, number: &str, state: Option<&std::path::Path>) -> Result<Inspected, String> {
    let get = |key: &str| prompt::pattern_of(root, key).map_err(|why| why.to_string());
    let branch = get("branch")?.unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string());
    let comments = get("issue_comments")?;
    let patterns = Patterns {
        branch,
        comments,
        change_of_branch: None,
        issue_address: None,
        issues_comments: None,
        changes_of_branches: None,
    };
    let default = default_branch(root).ok_or_else(|| "no default branch was found".to_string())?;
    let flow = in_flow(root, &default, &patterns.branch)?;
    let starts = state.map(crate::clean::Starts::read);
    let found = read_issue(
        root,
        number,
        &patterns,
        &branches(root),
        &flow,
        &default,
        &crate::signers::load(root),
        false,
        starts.as_ref(),
        &Said::new(false),
    )?;
    // A job whose ref holds no stamp has its questions on the tracker, and they are not known without the pattern
    // (#238); one whose ref holds a stamp has them on the ref (#333).
    if found.tracker_unread {
        return Err(
            "watchbill.yml has no `issue_comments`, so the roles that ran and the questions are not known".to_string(),
        );
    }
    Ok(Inspected {
        roles: found.roles,
        questions: found.questions,
        branch: found.branch,
    })
}

/// Reads one issue, or says why it could not be read.
fn read_issue(
    root: &str,
    number: &str,
    patterns: &Patterns,
    all: &[Branch],
    flow: &[String],
    default: &str,
    keys: &crate::signers::Keys,
    with_title: bool,
    starts: Option<&crate::clean::Starts>,
    said: &Said,
) -> Result<Found, String> {
    let local = read_local(root, number, patterns, all, flow, default, keys, with_title, starts)?;
    complete(root, patterns, local, None, None, said)
}

/// The role and the question the plan `number` waits for, as its newest answer that names a role gives them (#226). A
/// wait for a person ends with that person's `[edit]` or acceptance after the answer (WB-STATUS-441), and a plan that is
/// done has none (WB-STATUS-118). A question the person asked back waits for the role that asked it (#732), before an
/// answer that waits for a role, and after one that waits for a person: an ask-back lifts no refusal of `wb start`
/// (WB-BUILD-461). Worked out from the records each time.
fn waits_of(
    root: &str,
    number: &str,
    ledger: &crate::stamps::Ledger,
    keys: &crate::signers::Keys,
    counted: &[String],
    done: bool,
) -> Option<(String, String)> {
    let answered = answer::waits_for(number, counted)
        .filter(|(role, _)| role != PERSON || !(done || acted_since_answer(root, number, ledger, keys)));
    if answered.as_ref().is_some_and(|(role, _)| role == PERSON) {
        return answered;
    }
    answer::asked_back(number, counted).filter(|_| !done).or(answered)
}

/// Whether a person has acted on the plan's file since the newest answer that names a role: a signed `[edit]` after
/// it, or a tag of `wb accept` on its commit or a later one. A round's stamp is neither.
fn acted_since_answer(root: &str, number: &str, ledger: &crate::stamps::Ledger, keys: &crate::signers::Keys) -> bool {
    let amended = ledger.amended();
    let answer = ledger.counting().into_iter().rfind(|entry| {
        entry.kind == crate::stamps::Kind::Answers
            && match amended.iter().find(|(commit, _)| *commit == entry.commit) {
                Some((_, names)) => answer::names_a_role(number, &answer::first_without(&entry.first, names)),
                None => answer::names_a_role(number, &entry.first),
            }
    });
    let Some(at) = answer.and_then(|answer| ledger.entries.iter().position(|entry| entry.commit == answer.commit))
    else {
        return false;
    };
    let since = &ledger.entries[at..];
    let commits: Vec<&str> = since.iter().map(|entry| entry.commit.as_str()).collect();
    since
        .iter()
        .any(|entry| entry.kind == crate::stamps::Kind::Edit && entry.counts.is_ok())
        || issue::accepted_at(root, number, keys, &commits)
}

/// Why `wb start` is refused where `wb status` says that the plan `number` waits for a person from an answer
/// (WB-BUILD-461), in the words of the refusal; none where it says no such wait. Reads only.
pub(crate) fn waits_for_a_person(root: &str, number: &str) -> Option<String> {
    let keys = crate::signers::load(root);
    let ledger = crate::stamps::read_with(root, number, &keys).ok()?;
    let counted = starter::counted(&ledger.lines());
    let (_, name) = waits_of(root, number, &ledger, &keys, &counted, false).filter(|(role, _)| role == PERSON)?;
    // Whether it is done is asked last, as it is the dearest to work out.
    if done_of(root, number).is_some() {
        return None;
    }
    let question = name.strip_prefix(number).and_then(|rest| rest.strip_prefix('.'))?;
    let (asker, question) = question.split_once('.').unwrap_or(("planner", question));
    let plan = crate::plan::word_for(root, number);
    Some(format!(
        "{0} waits for you: {1} {2} asks to change the plan's file (wb plan edit {0}, then wb accept {0}).",
        issue::shown(&plan),
        issue::shown(asker),
        issue::shown(question)
    ))
}

/// What a plan is, read from this repository alone (#570): all that `read_issue` reads but the comments at the tracker
/// and the open changes of its branch, which the list may still be asking for.
struct Local {
    /// The plan as it is with no comment read from the tracker and no open change.
    found: Found,
    /// Whether the questions and the answers are on the plan's ref, so that the tracker is not read for them.
    on_ref: bool,
    /// Why an acceptance could not be checked: the plan is not read, unless its comments failed first.
    voided: Option<String>,
    /// Why nothing counts where `.watchbill/signers` is missing, said once in the lines of the plan (#323).
    missing: Option<String>,
    with_title: bool,
    /// Whether the findings open of the newest review are read (#639): for the long form and the JSON form of one plan
    /// alone, which print them. The short and porcelain forms do not, and ask the tracker nothing for them.
    with_findings: bool,
    /// Whether the plan is read for the list of every plan (#765), which reads the findings of a plan whose next step
    /// would be the fixer after a review, to know whether it is the person's merge.
    listing: bool,
}

/// Reads all of a plan that is in this repository (#570): the comments of the tracker and the open changes are left
/// for `complete`. `Err` is why its ref could not be read.
fn read_local(
    root: &str,
    number: &str,
    patterns: &Patterns,
    all: &[Branch],
    flow: &[String],
    default: &str,
    keys: &crate::signers::Keys,
    with_title: bool,
    starts: Option<&crate::clean::Starts>,
) -> Result<Local, String> {
    // A plan whose branch is made from the word of another's is not read (WB-JOB-283): its branch and its word at the
    // tracker are not its own.
    if let Some(why) = crate::plan::word_shared(root, number) {
        return Err(why);
    }
    let pattern = patterns.branch.as_str();
    let mut from = Vec::new();
    // The stamps are the commits on the plan's ref that count (#236), with what a marker took back left out; a `[stamp]`
    // comment is a copy, and decides nothing.
    let ledger = crate::stamps::read_with(root, number, keys)?;
    // Where the ref holds a stamp (#333) or a questions commit (#238), the questions and the answers are on the ref too,
    // and the tracker is not read for them: no pattern is run. Else they are read from the tracker, as for a job begun
    // before.
    // A plan of `wb plan` has its plan commit on the ref, so `issue_comments` is never run for it.
    let on_ref = ledger.on_ref();
    let stamps = ledger.stamps();
    // Every stamp that counts, before the cut at the last planner and with the rounds that brought nothing back: the
    // round that asked a person is read from them (#722).
    let all_stamps = stamps.clone();
    // What a `[revert]` marker took back (#142) counts for no question: on the ref, the markers in its order; at the
    // tracker, the `[stamp]` and `[revert]` lines of the comments, which `complete` reads.
    let counted = if on_ref {
        starter::counted(&ledger.lines())
    } else {
        starter::counted("")
    };
    let (file, acceptance) = on_branches(root, number, pattern, all, keys, &mut from);
    // An acceptance is void after a source added to the plan, or a planner round, later than it (#290). Where that cannot
    // be checked, the plan is not read; the rest is still read here, and counts for nothing.
    let mut voided_by = None;
    let accepted = match &acceptance {
        None => false,
        Some(body) => match voided(root, number, body, &ledger, &mut from) {
            Ok(void) => !void,
            Err(why) => {
                voided_by = Some(why);
                false
            }
        },
    };
    let mut acceptances: Vec<String> = acceptance
        .iter()
        .filter(|_| accepted)
        .map(|body| file_line(body))
        .collect();
    // The branch that is shown: the first of the plan's branches in the flow, a local one before one at `origin`.
    let shown = shown_of(pattern, &crate::plan::branch_word(root, number), all, flow);
    let mut unpushed = 0;
    let mut not_in_flow = None;
    match shown {
        None => {
            not_in_flow = Some(format!(
                "not in the flow: no branch of the plan holds a commit that {} does not",
                default
            ))
        }
        Some(branch) => {
            if branch.full.starts_with("refs/heads/") {
                let at_origin = format!("refs/remotes/origin/{}", branch.name);
                let against = if all.iter().any(|other| other.full == at_origin) {
                    at_origin
                } else {
                    default.to_string()
                };
                unpushed = ahead(root, &branch.full, &against);
            }
        }
    }
    if let Some(line) = not_in_flow {
        from.insert(0, line);
    }
    // A new planner takes the issue back: only the stamps after the last `[stamp] planner` decide the step.
    let since = stamps
        .iter()
        .rposition(|(name, _)| name == "planner")
        .map_or(0, |at| at + 1);
    // A round of a role whose work is commits counts only where something of it came back (#300): the round that the
    // start on this machine recorded as bringing nothing back is left out. A round not recorded counts by its stamp.
    let mut empty = starts.map(|starts| starts.empty_rounds(number)).unwrap_or_default();
    // Only a round whose stamp still counts is said: not one before the last planner, nor one a `[revert]` took back.
    empty.retain(|round| {
        stamps[since..]
            .iter()
            .any(|(role, number)| *role == round.0 && *number == round.1)
    });
    let stamps: Vec<(String, u64)> = stamps[since..]
        .iter()
        .filter(|(role, round)| !empty.iter().any(|(name, number)| name == role && number == round))
        .cloned()
        .collect();
    let has = |role: &str| stamps.iter().any(|(name, _)| name == role);
    let mut roles: Vec<String> = Vec::new();
    for (name, _) in &stamps {
        if !roles.contains(name) {
            roles.push(name.clone());
        }
    }
    let closed = closing(root, number, pattern, all, flow, default, Some(keys), &mut from);
    if let Some(closed) = &closed {
        from.push(format!("done: {}", closed.said));
        if closed.line.starts_with("accepted: ") {
            acceptances.push(closed.line.clone());
        }
    }
    let step = match stamps.last().map(|(name, _)| name.as_str()) {
        _ if closed.is_some() => DONE,
        Some("fixer") => "Fixed",
        Some("reviewer") => "Reviewed",
        _ if has("coder") => "Built",
        _ if has("tester") => "Tested",
        _ if accepted => "Accepted",
        _ if file => "Planned",
        _ => "Not planned",
    };
    // The stamps and the markers on the plan's ref, each with whether it counts (#236); no question or answer of the
    // tracker's comments counts (#659).
    from.extend(ledger.said());
    // Where `.watchbill/signers` is missing, why nothing counts is said once (#323), however many things it voids.
    let missing = ledger.missing.clone();
    said_once(&mut from, missing.as_deref());
    let questions = answer::open_names(number, &counted);
    let answered = answer::answered_names(number, &counted);
    let mut amended: Vec<String> = Vec::new();
    for name in ledger.amended().into_iter().flat_map(|(_, names)| names) {
        if !amended.contains(&name) {
            amended.push(name);
        }
    }
    let waits = waits_of(root, number, &ledger, keys, &counted, closed.is_some());
    let asked_back = answer::asked_back(number, &counted).is_some();
    // Only the plan's ref says it, never a comment; a job that is done waits for no one (#311).
    let person_raw = ledger.person().filter(|_| closed.is_none());
    // A reason that holds a character that a prompt never holds is printed nowhere, and the line says so (#368).
    let person = person_raw.as_deref().map(|reason| {
        if reason.chars().any(|c| issue::is_unsafe(c, true)) {
            NOT_PRINTED.to_string()
        } else {
            reason_line(reason)
        }
    });
    // The rounds that count, for the JSON form (#378): a stamp that counts, that no checkout (#366) and no `[revert]`
    // took back, and that did not bring nothing back.
    let gone_all = starter::taken_back(&ledger.lines());
    let rounds: Vec<(String, u64, String, crate::ends::Said)> = ledger
        .live()
        .zip(gone_all)
        .filter(|(entry, gone)| entry.kind == crate::stamps::Kind::Stamp && !gone)
        .filter_map(|(entry, _)| {
            starter::stamps_in(&format!("{}\n", entry.first))
                .into_iter()
                .next()
                .map(|(role, round)| {
                    (
                        role,
                        round,
                        entry.message.clone(),
                        crate::ends::said(&ledger, &entry.commit),
                    )
                })
        })
        .filter(|(role, round, _, _)| !empty.iter().any(|(name, number)| name == role && number == round))
        .collect();
    // The round that asked is the newest stamp of its role, as the needs_person came after it (#722): the planner's
    // too, and a round that brought nothing back.
    let asked_by = ledger.person_role(number).filter(|_| closed.is_none()).map(|role| {
        let round = all_stamps
            .iter()
            .rev()
            .find(|(name, _)| *name == role)
            .map(|(_, round)| *round);
        (role, round)
    });
    // The round `wb start` gives the role that asked (#557): as `wb start` works it out, from the stamps of the ref.
    let start_round = asked_by.as_ref().and_then(|(role, _)| {
        ledger
            .as_stamps()
            .round_of(role)
            .ok()
            .and_then(|(round, _)| u64::try_from(round).ok())
    });
    // Whether answers have come after the last planner's round that counts (#661): read only on the ref, where no
    // question is open, for a plan of `wb plan`.
    let answers_since_planner = on_ref && questions.is_empty() && answer::answers_after_planner(&counted);
    let plan_state = crate::plan::state_for(root, number);
    // Whether the planner's file still holds questions (#557), read only where the planner asked, or where answers to a
    // plan of `wb plan` have come after its last planner's round (#661).
    let file_questions = (asked_by.as_ref().is_some_and(|(role, _)| role == "planner")
        || (answers_since_planner && plan_state.is_some()))
        && issue::file_and_acceptance(root, number)
            .and_then(|(bytes, _)| issue::read_text(&issue::shown_on_ref(number), &bytes).ok())
            .is_some_and(|file| !file.questions.is_empty());
    let unfolded = answers_since_planner && plan_state.is_some() && file_questions;
    let reviews = stamps.iter().filter(|(name, _)| name == "reviewer").count() as i64;
    let next = next_role(step, reviews, review_rounds());
    // The round `wb start` gives that role (#639), by the function `wb start` takes it from (`Stamps::round_of`).
    let next_start = next.filter(|role| *role != PERSON).and_then(|role| {
        ledger
            .as_stamps()
            .round_of(role)
            .ok()
            .and_then(|(round, _)| u64::try_from(round).ok())
    });
    // The round `wb start` gives the role an answer waits for (#722), where it is not a person.
    let waits_start = waits.as_ref().filter(|(role, _)| role != PERSON).and_then(|(role, _)| {
        ledger
            .as_stamps()
            .round_of(role)
            .ok()
            .and_then(|(round, _)| u64::try_from(round).ok())
    });
    // The newest reviewer's round that counts, and whether a fixer's round of its number counts after it (#639).
    let review = stamps.iter().rposition(|(role, _)| role == "reviewer").map(|at| {
        let round = stamps[at].1;
        let fixed = stamps[at + 1..]
            .iter()
            .any(|(role, number)| role == "fixer" && *number == round);
        (round, fixed)
    });
    let tracker_unread = !on_ref;
    let (started, broken) = (
        !ledger.entries.is_empty() || ledger.broken.is_some(),
        ledger.broken.clone(),
    );
    let found = Found {
        number: number.to_string(),
        name: crate::plan::name_of(root, number),
        word: crate::plan::word_for(root, number),
        branch: shown.map(|branch| branch.name.clone()),
        changes: Vec::new(),
        unpushed,
        title: None,
        title_unread: None,
        findings_unread: None,
        step,
        questions,
        answered,
        amended,
        waits,
        asked_back,
        person,
        from,
        empty,
        roles,
        acceptances,
        closed,
        tracker_unread,
        ledger: with_title.then_some(ledger),
        started,
        broken,
        plan_state,
        rounds,
        asked_by,
        start_round,
        file_questions,
        unfolded,
        person_raw,
        next,
        next_start,
        waits_start,
        review,
        findings_open: None,
        no_must: false,
        // Only the lines of the starts are read, never a view: within the bounds of `wb status` (#704).
        running: starts.map(|starts| starts.running_of(number)).unwrap_or_default(),
    };
    Ok(Local {
        found,
        on_ref,
        voided: voided_by,
        missing,
        with_title,
        with_findings: false,
        listing: false,
    })
}

/// Keeps the first line of `from` that is `missing`, and drops the others.
fn said_once(from: &mut Vec<String>, missing: Option<&str>) {
    if let Some(missing) = missing {
        let mut said = false;
        from.retain(|line| line != missing || !std::mem::replace(&mut said, true));
    }
}

/// Ends the read of a plan (#570) with its comments at the tracker and the open changes of its branch: each the answer
/// the list asked for, or, where none was, read here by its per-plan pattern. Why the plan is not read is, as before,
/// first its comments, then its acceptance, then its changes.
fn complete(
    root: &str,
    patterns: &Patterns,
    local: Local,
    comments: Option<Result<Vec<String>, String>>,
    changes: Option<Result<Vec<String>, String>>,
    said: &Said,
) -> Result<Found, String> {
    let number = local.found.number.clone();
    let lines = match (local.on_ref, comments, patterns.comments.as_deref()) {
        (true, ..) => None,
        (false, Some(answer), _) => Some(answer?),
        (false, None, Some(command)) => {
            if !prompt::is_plain_name(&number) {
                return Err(format!(
                    "{} is not a plain name that fills `issue_comments`",
                    issue::shown(&number)
                ));
            }
            let printed = said.run(
                root,
                "issue_comments",
                &command.replace("{issue}", &crate::plan::branch_word(root, &number)),
            )?;
            Some(comment_lines(&printed))
        }
        (false, None, None) => None,
    };
    if let Some(why) = local.voided {
        return Err(why);
    }
    let mut found = local.found;
    if let Some(branch) = &found.branch {
        if let Some(answer) = changes {
            found.changes = answer?;
        } else if let Some(command) = &patterns.change_of_branch {
            if !prompt::is_plain_name(branch) {
                return Err(format!(
                    "the branch {} is not a plain name that fills `change_of_branch`",
                    issue::shown(branch)
                ));
            }
            found.changes =
                starter::changes_in(&said.run(root, "change_of_branch", &command.replace("{branch}", branch))?);
        }
    }
    // The findings open of the newest review (#639), for the long form and the JSON form of one plan alone: read from the
    // reviewer's comments on the plan's change, by `change_comment_bodies`. Where they cannot be read, the count is left
    // out and said in one line, as the title is (#558): the rest is still shown, and the exit status does not change.
    // They are read too, in every form of the list, for a plan whose next step would be the fixer after a review, to
    // know whether the review left anything to fix (#765); the list still prints no count (WB-STATUS-353). The short
    // and porcelain forms of one plan read nothing for it (WB-STATUS-351).
    let to_fix = found.next == Some("fixer") && found.review.is_some_and(|(_, fixed)| !fixed);
    let for_move = to_fix && local.listing;
    if let (Some((round, _)), true, Some(change)) =
        (found.review, local.with_findings || for_move, found.changes.first())
    {
        match findings_open(root, &number, change, round, said) {
            Ok(read) => {
                if local.with_findings {
                    found.findings_open = read.map(|(open, _)| open);
                }
                // A review with no must, whose comment is found: nothing to fix, the next step is a person's (#765).
                if to_fix && read.is_some_and(|(open, of_round)| open == 0 && of_round) {
                    found.no_must = true;
                    found.next = Some(PERSON);
                    found.next_start = None;
                }
            }
            Err(why) => found.findings_unread = Some(why),
        }
    }
    // A title that cannot be read is left out, and said in one line: the rest of the status is still shown (#558).
    // A plan of `wb plan` is no issue of the tracker, and posts nothing to it (#365): `issue_address` is not run for it
    // (#558).
    if let (Some(command), true) = (&patterns.issue_address, local.with_title) {
        if !crate::plan::posts_nothing(root, &number) {
            match said.run(
                root,
                "issue_address",
                &command.replace("{issue}", &crate::plan::branch_word(root, &number)),
            ) {
                Ok(printed) => {
                    found.title = String::from_utf8_lossy(&printed)
                        .lines()
                        .next()
                        .map(|line| line.trim_end_matches('\r').to_string())
                }
                Err(why) => found.title_unread = Some(why),
            }
        }
    }
    // A plan whose ref holds none: `issue_comments` (or the one `issues_comments`) is still run for it, as WB-STATUS-161
    // and 162 count it, and where it fails the plan is not read. Since #659 nothing it prints counts: no question, no
    // answer, no stamp (WB-ANSWER-233). It says only that the plan was read from the tracker. Whether `wb status` stops
    // running it is for an issue of its own, since it changes those rows.
    if lines.is_some() {
        said_once(&mut found.from, local.missing.as_deref());
        found.tracker_unread = false;
    }
    Ok(found)
}

/// The findings of the level `must` or `open` of the reviewer's round `round` of `number`, from the comments of its change
/// `change` that `change_comment_bodies` prints (#639), with whether a reviewer's comment of that round is among them
/// (#765). None where `watchbill.yml` has no such pattern; `Err` is why they could not be read, which `wb status` says
/// (as the title, #558).
fn findings_open(
    root: &str,
    number: &str,
    change: &str,
    round: u64,
    said: &Said,
) -> Result<Option<(u64, bool)>, String> {
    let Some(line) = prompt::pattern_of(root, "change_comment_bodies").map_err(|why| why.to_string())? else {
        return Ok(None);
    };
    if !prompt::is_plain_name(change) {
        return Err(format!(
            "the change {} is not a plain name that fills `change_comment_bodies`",
            issue::shown(change)
        ));
    }
    starter::held(root)?;
    let printed = said.run_held(
        root,
        "change_comment_bodies",
        &line.replace("{change}", change),
        Some(crate::bounded::TEXT_CAP),
    )?;
    let bodies = answer::split_bodies(&printed);
    let round = round.to_string();
    let open = crate::findings::of_round(&bodies, number, &round)
        .iter()
        .filter(|finding| finding.level == "must" || finding.level == "open")
        .count();
    Ok(u64::try_from(open)
        .ok()
        .map(|open| (open, crate::findings::has_review_of(&bodies, number, &round))))
}

/// What stands where a reason is not printed (#368).
const NOT_PRINTED: &str = "not printed: it holds a character that a prompt never holds";

/// The block `Needs a person:` of `wb status <plan>` (#368): the reason line by line as it was written, each indented by
/// two spaces, a blank line left blank, nothing cut. A reason that holds a character that a prompt never holds is not
/// printed, and the block says so. None where the reason is empty.
fn reason_block(reason: &str) -> Option<String> {
    let mut lines: Vec<&str> = reason.lines().collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }
    let mut block = String::from("Needs a person:\n");
    if reason.chars().any(|c| issue::is_unsafe(c, true)) {
        block.push_str(&format!("  {}\n", NOT_PRINTED));
        return Some(block);
    }
    for line in lines {
        if line.is_empty() {
            block.push('\n');
        } else {
            block.push_str(&format!("  {}\n", line));
        }
    }
    Some(block)
}

/// A reason as one line (#311): each run of white space as one space, escaped as every text of `wb status` is, and cut
/// so that the line is at most `REASON_LIMIT` characters as printed, the `...` among them. The cut is made between the
/// escaped characters, never inside an escape.
pub(crate) fn reason_line(reason: &str) -> String {
    let one: String = reason.split_whitespace().collect::<Vec<_>>().join(" ");
    let pieces: Vec<String> = one.chars().map(|c| issue::shown(&c.to_string())).collect();
    if pieces.iter().map(|piece| piece.chars().count()).sum::<usize>() <= REASON_LIMIT {
        return pieces.concat();
    }
    let mut kept = String::new();
    let mut length = 0;
    for piece in &pieces {
        let more = piece.chars().count();
        if length + more > REASON_LIMIT - 3 {
            break;
        }
        kept.push_str(piece);
        length += more;
    }
    format!("{}...", kept)
}

/// The patterns of `watchbill.yml` that `wb status` reads.
struct Patterns {
    branch: String,
    comments: Option<String>,
    change_of_branch: Option<String>,
    issue_address: Option<String>,
    /// The one call of the tracker for the comments of every open issue (#569): read by the list alone.
    issues_comments: Option<String>,
    /// The one call of the git server for the open change of every branch (#569): read by the list alone.
    changes_of_branches: Option<String>,
}

/// What the patterns that `wb status` runs said on standard error where they failed (#573): the key and the first line
/// that is not empty, escaped. It is said after `wb`'s own line that names the pattern, once in a run for the same
/// words; nothing of a pattern that ends with 0 is said. Where `read` is false (`wb accept`, which reads a plan as `wb
/// status` does), the patterns are run as before, their standard error the person's.
pub(crate) struct Said {
    read: bool,
    failed: std::sync::Mutex<Vec<(String, String)>>,
    told: std::sync::Mutex<Vec<(String, String)>>,
}

impl Said {
    fn new(read: bool) -> Said {
        Said {
            read,
            failed: std::sync::Mutex::new(Vec::new()),
            told: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// Runs one pattern where `starter::held` was checked already in this run; with a `cap`, what it prints is read
    /// through it.
    fn run_held(&self, root: &str, key: &str, line: &str, cap: Option<u64>) -> Result<Vec<u8>, String> {
        if !self.read {
            return match cap {
                Some(cap) => starter::run_capped_held(root, key, line, cap),
                None => starter::run_held(root, key, line, None),
            };
        }
        starter::run_said_held(root, key, line, cap).map_err(|failed| {
            if let Some(said) = failed.said {
                self.failed
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push((key.to_string(), issue::shown(&said)));
            }
            failed.why
        })
    }

    /// As `run_held`, with `starter::held` checked first, as `starter::run` does.
    fn run(&self, root: &str, key: &str, line: &str) -> Result<Vec<u8>, String> {
        starter::held(root)?;
        self.run_held(root, key, line, None)
    }

    /// As `run`, with what the pattern prints read through `cap`, as `starter::run_capped` reads it.
    fn run_capped(&self, root: &str, key: &str, line: &str, cap: u64) -> Result<Vec<u8>, String> {
        starter::held(root)?;
        self.run_held(root, key, line, Some(cap))
    }

    /// After a line of `wb` that says `why`: what each pattern that `why` names said, where it was not said yet. A
    /// failure is kept by its key and its words, not by the plan it was run for: where one key fails for two plans with
    /// other words in the list, both are said after the first of `wb`'s lines that names the key.
    fn after(&self, err: &mut dyn Write, why: &str) {
        let failed = self
            .failed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let mut told = self.told.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (key, line) in failed {
            if why.contains(&format!("`{}` of watchbill.yml", key)) && !told.contains(&(key.clone(), line.clone())) {
                let _ = writeln!(err, "wb status: `{}` said: {}", key, line);
                told.push((key, line));
            }
        }
    }
}

/// The first lines of the comments that `issue_comments` printed, each without a `\r` at its end.
fn comment_lines(printed: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(printed)
        .lines()
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect()
}

/// How many per-plan patterns run at once (#569): a few, so that a tracker is not asked by a crowd.
const SIDE_BY_SIDE: usize = 4;

/// Runs each pattern of `calls` (its key and its line, filled) with `run`, side by side, at most `SIDE_BY_SIDE` at
/// once, and gives what each printed in the order of `calls`. A thread is joined on its own, so that a call whose
/// thread ends in a panic is refused alone, and the other calls are still run and answered.
fn side_by_side_with(
    calls: &[(&'static str, String)],
    run: &(dyn Fn(&str, &str) -> Result<Vec<u8>, String> + Sync),
) -> Vec<Result<Vec<u8>, String>> {
    use std::sync::Mutex;
    let answers: Vec<Mutex<Option<Result<Vec<u8>, String>>>> = calls.iter().map(|_| Mutex::new(None)).collect();
    side_by_side_each(calls, run, &|at, answer| {
        if let Ok(mut slot) = answers[at].lock() {
            *slot = Some(answer);
        }
    });
    answers
        .into_iter()
        .zip(calls)
        .map(|(slot, (key, _))| match slot.into_inner() {
            Ok(Some(answer)) => answer,
            _ => Err(format!("`{}` of watchbill.yml could not be waited for", key)),
        })
        .collect()
}

/// As `side_by_side_with`, with each answer given to `each`, with the place of its call, as soon as the call has ended
/// (#570). A call whose thread ends in a panic, in `run` or in `each`, is refused, once every thread is joined.
fn side_by_side_each(
    calls: &[(&'static str, String)],
    run: &(dyn Fn(&str, &str) -> Result<Vec<u8>, String> + Sync),
    each: &(dyn Fn(usize, Result<Vec<u8>, String>) + Sync),
) {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let answered: Vec<AtomicBool> = calls.iter().map(|_| AtomicBool::new(false)).collect();
    std::thread::scope(|scope| {
        let mut threads = Vec::new();
        for _ in 0..SIDE_BY_SIDE.min(calls.len()) {
            threads.push(scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some((key, line)) = calls.get(at) else { break };
                let answer = run(key, line);
                each(at, answer);
                // Set once `each` has returned: a panic in `each` leaves the call to be refused below.
                answered[at].store(true, Ordering::Relaxed);
            }));
        }
        // A thread that panicked leaves its call unanswered: joined here, the panic is not raised again.
        for thread in threads {
            let _ = thread.join();
        }
    });
    for (at, (key, _)) in calls.iter().enumerate() {
        if !answered[at].load(Ordering::Relaxed) {
            each(at, Err(format!("`{}` of watchbill.yml could not be waited for", key)));
        }
    }
}

/// The reply of `changes_of_branches`: a line `<branch> <change>` for each open change. A branch with no line has no
/// open change. A line not in that form is refused, as the reply cannot then be trusted for any branch.
fn changes_of_branches(printed: &[u8]) -> Result<HashMap<String, Vec<String>>, String> {
    let mut changes: HashMap<String, Vec<String>> = HashMap::new();
    for line in String::from_utf8_lossy(printed).lines().map(str::trim) {
        if line.is_empty() {
            continue;
        }
        match line.split_once(' ') {
            Some((branch, change)) if !change.trim().is_empty() => {
                let change = change.trim().to_string();
                changes.entry(branch.to_string()).or_default().push(change);
            }
            _ => {
                return Err(format!(
                    "`changes_of_branches` of watchbill.yml printed a line that is not `<branch> <change>`: {}",
                    issue::shown(line)
                ));
            }
        }
    }
    Ok(changes)
}

/// The reply of `issues_comments`: a line `<issue>` alone for each issue it covers, then `<issue> <first line>` for
/// each of its comments, oldest first. Only an issue that has its line alone is covered: one that has not is read with
/// `issue_comments` alone.
fn issues_comments(printed: &[u8]) -> HashMap<String, Vec<String>> {
    let mut covered: Vec<String> = Vec::new();
    let mut said: HashMap<String, Vec<String>> = HashMap::new();
    for line in String::from_utf8_lossy(printed).lines() {
        let line = line.trim_end_matches('\r');
        match line.split_once(' ') {
            None if !line.is_empty() => covered.push(line.to_string()),
            None => {}
            Some((issue, first)) => said.entry(issue.to_string()).or_default().push(first.to_string()),
        }
    }
    covered
        .into_iter()
        .map(|issue| {
            let lines = said.get(&issue).cloned().unwrap_or_default();
            (issue, lines)
        })
        .collect()
}

/// One answer of the tracker or the git server, sent as soon as it has come (#570): the comments of a plan by its name,
/// or the open changes of a branch by its name; each the lines read or why they were not, or none where no answer was
/// asked for it and the plan is read as `wb status <plan>` reads it.
enum Answer {
    Comments(String, Reply),
    Changes(String, Reply),
}

/// The lines an answer gave, or why it was not read; none where no answer was asked for.
type Reply = Option<Result<Vec<String>, String>>;

/// The answers that have come in this run (#570), held for this run alone.
#[derive(Default)]
struct Got {
    comments: HashMap<String, Reply>,
    changes: HashMap<String, Reply>,
    /// Whether the calls ended with an answer missing.
    lost: bool,
}

impl Got {
    fn take(&mut self, answer: Answer) {
        match answer {
            Answer::Comments(number, answer) => self.comments.insert(number, answer),
            Answer::Changes(branch, answer) => self.changes.insert(branch, answer),
        };
    }

    /// The answer of `key` for `name` in `of`: none while it has not come.
    fn of(&self, of: &HashMap<String, Reply>, key: &str, name: &str) -> Option<Reply> {
        match of.get(name) {
            Some(answer) => Some(answer.clone()),
            None if self.lost => Some(Some(Err(format!("`{}` of watchbill.yml could not be waited for", key)))),
            None => None,
        }
    }

    fn comments(&self, key: &str, number: &str) -> Option<Reply> {
        self.of(&self.comments, key, number)
    }

    fn changes(&self, key: &str, branch: &str) -> Option<Reply> {
        self.of(&self.changes, key, branch)
    }

    /// Ends the read of each plan of `locals` whose answers have all come: its comments where it is in the plans of
    /// `asked`, its open changes where its branch is in the branches of `asked`. Its place in `results` is filled.
    fn settle(
        &self,
        root: &str,
        patterns: &Patterns,
        asked: (&HashSet<&str>, &HashSet<&str>),
        locals: &mut [Option<Local>],
        results: &mut [Option<Result<Found, String>>],
        said: &Said,
    ) {
        for (at, slot) in locals.iter_mut().enumerate() {
            let Some(local) = slot.as_ref() else { continue };
            let number = local.found.number.as_str();
            let comments = if !local.on_ref && asked.0.contains(number) {
                Some(self.comments("issue_comments", number))
            } else {
                None
            };
            let changes = match local.found.branch.as_deref() {
                Some(branch) if asked.1.contains(branch) => Some(self.changes("change_of_branch", branch)),
                _ => None,
            };
            if matches!(comments, Some(None)) || matches!(changes, Some(None)) {
                continue;
            }
            if let Some(local) = slot.take() {
                let (comments, changes) = (comments.flatten().flatten(), changes.flatten().flatten());
                results[at] = Some(complete(root, patterns, local, comments, changes, said));
            }
        }
    }
}

/// The plans whose comments are read from the tracker (no stamp on the ref), and the branches whose open change is
/// asked, for the list (#569). A ref that cannot be read is said by `read_local`, and nothing is asked for it.
fn wanted_answers(
    root: &str,
    issues: &[String],
    patterns: &Patterns,
    all: &[Branch],
    flow: &[String],
    keys: &crate::signers::Keys,
) -> (Vec<String>, Vec<String>) {
    let (mut comments_of, mut changes_of) = (Vec::new(), Vec::new());
    for number in issues {
        let Ok(ledger) = crate::stamps::read_with(root, number, keys) else {
            continue;
        };
        if !ledger.on_ref() {
            comments_of.push(number.clone());
        }
        if let Some(branch) = shown_of(&patterns.branch, &crate::plan::branch_word(root, number), all, flow) {
            changes_of.push(branch.name.clone());
        }
    }
    (comments_of, changes_of)
}

/// What the plans of the list need of the tracker and the git server (#569): the one call of each kind at most once,
/// and only where a plan needs it; the per-plan pattern where there is none, or for an issue the one reply does not
/// cover; all of them side by side, a few at a time. A one call that fails is the answer of every plan that needs it:
/// no per-plan pattern is run in its place. Each answer is sent to `send` as soon as it has come (#570), one for each
/// plan of `comments_of` and each branch of `changes_of`. `held` is whether `watchbill.yml` is held, checked once
/// before: where it is not, every call is refused with why. Nothing is kept after the run.
fn ask_each(
    root: &str,
    patterns: &Patterns,
    comments_of: &[String],
    changes_of: &[String],
    held: &Result<(), String>,
    said: &Said,
    send: &(dyn Fn(Answer) + Sync),
) {
    let run = |cap: Option<u64>| {
        move |key: &str, line: &str| match held {
            Err(why) => Err(why.clone()),
            Ok(()) => said.run_held(root, key, line, cap),
        }
    };
    let mut one: Vec<(&'static str, String)> = Vec::new();
    if let (Some(line), false) = (&patterns.issues_comments, comments_of.is_empty()) {
        one.push(("issues_comments", line.clone()));
    }
    if let (Some(line), false) = (&patterns.changes_of_branches, changes_of.is_empty()) {
        one.push(("changes_of_branches", line.clone()));
    }
    let answers = side_by_side_with(&one, &run(Some(crate::bounded::TEXT_CAP)));
    let replies: HashMap<&str, Result<Vec<u8>, String>> = one.iter().map(|(key, _)| *key).zip(answers).collect();
    // The per-plan patterns that are run: the key, the plan or the branch, and the line filled.
    let mut each: Vec<(&'static str, String, String)> = Vec::new();
    match replies.get("issues_comments") {
        Some(Err(why)) => {
            for number in comments_of {
                send(Answer::Comments(number.clone(), Some(Err(why.clone()))));
            }
        }
        Some(Ok(printed)) => {
            let mut covered = issues_comments(printed);
            for number in comments_of {
                match (covered.remove(number), &patterns.comments) {
                    (Some(lines), _) => send(Answer::Comments(number.clone(), Some(Ok(lines)))),
                    (None, Some(line)) if prompt::is_plain_name(number) => {
                        each.push((
                            "issue_comments",
                            number.clone(),
                            line.replace("{issue}", &crate::plan::branch_word(root, number)),
                        ));
                    }
                    // A name that is not plain is refused by `complete`, as before. With no `issue_comments`, the
                    // plan is read as with neither pattern: its comments are not read, and `wb status` says so.
                    (None, _) => send(Answer::Comments(number.clone(), None)),
                }
            }
        }
        None => {
            for number in comments_of {
                match &patterns.comments {
                    Some(line) if prompt::is_plain_name(number) => {
                        each.push((
                            "issue_comments",
                            number.clone(),
                            line.replace("{issue}", &crate::plan::branch_word(root, number)),
                        ));
                    }
                    _ => send(Answer::Comments(number.clone(), None)),
                }
            }
        }
    }
    match replies.get("changes_of_branches") {
        Some(Err(why)) => {
            for branch in changes_of {
                send(Answer::Changes(branch.clone(), Some(Err(why.clone()))));
            }
        }
        Some(Ok(printed)) => match changes_of_branches(printed) {
            Ok(mut open) => {
                for branch in changes_of {
                    let changes = open.remove(branch).unwrap_or_default();
                    send(Answer::Changes(branch.clone(), Some(Ok(changes))));
                }
            }
            Err(why) => {
                for branch in changes_of {
                    send(Answer::Changes(branch.clone(), Some(Err(why.clone()))));
                }
            }
        },
        None => {
            for branch in changes_of {
                match &patterns.change_of_branch {
                    Some(line) if prompt::is_plain_name(branch) => {
                        each.push(("change_of_branch", branch.clone(), line.replace("{branch}", branch)));
                    }
                    _ => send(Answer::Changes(branch.clone(), None)),
                }
            }
        }
    }
    let calls: Vec<(&'static str, String)> = each.iter().map(|(key, _, line)| (*key, line.clone())).collect();
    side_by_side_each(&calls, &run(None), &|at, answer| {
        let (key, name, _) = &each[at];
        send(if *key == "issue_comments" {
            Answer::Comments(name.clone(), Some(answer.map(|printed| comment_lines(&printed))))
        } else {
            Answer::Changes(name.clone(), Some(answer.map(|printed| starter::changes_in(&printed))))
        });
    });
}

/// What the forms that stream have written of the plans (#570).
struct Stream {
    form: Form,
    color: bool,
    /// The short and the porcelain forms: the first plan, in the order read, whose line is not written yet.
    next: usize,
    /// The JSON form: the plans whose line is written.
    written: Vec<bool>,
}

impl Stream {
    /// Writes the line of each plan read, in `results`, that comes before every plan not read yet: in the short and the
    /// porcelain forms in the order read, in the JSON form by heading, stage and number. A plan of `locals` is read but
    /// for its answers; a plan from `read_up_to` on is not read at all. Each line is flushed. The long form writes
    /// nothing here.
    fn write(
        &mut self,
        head: &json_form::Gathered,
        results: &[Option<Result<Found, String>>],
        locals: &[Option<Local>],
        read_up_to: usize,
        shown: &dyn Fn(&Found) -> bool,
        out: &mut dyn Write,
    ) {
        match self.form {
            Form::Long => {}
            Form::Json => {
                // No plan can be written while one is not read at all: where it goes is not known.
                if read_up_to < results.len() {
                    return;
                }
                let bound = locals.iter().filter_map(|local| local.as_ref().map(json_bound)).min();
                let mut ready: Vec<(JsonKey, usize)> = results
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| !self.written[*at])
                    .filter_map(|(at, result)| match result {
                        Some(Ok(found)) if shown(found) => Some((json_key(found), at)),
                        _ => None,
                    })
                    .filter(|(key, _)| bound.as_ref().is_none_or(|bound| key < bound))
                    .collect();
                ready.sort();
                for (_, at) in ready {
                    if let Some(Ok(found)) = &results[at] {
                        let _ = out.write_all(json_form::plan_line(head, found).as_bytes());
                        let _ = out.flush();
                    }
                    self.written[at] = true;
                }
            }
            Form::Short | Form::Porcelain => {
                while let Some(Some(result)) = results.get(self.next) {
                    if let Ok(found) = result {
                        if shown(found) {
                            let _ = out.write_all(short_line(found, self.color).as_bytes());
                            let _ = out.flush();
                        }
                    }
                    self.next += 1;
                }
            }
        }
    }
}

/// Where a plan goes in the JSON form (#378): its heading, then its stage, then its number.
type JsonKey = (usize, (usize, (u8, u64, String)));

fn json_key(found: &Found) -> JsonKey {
    let heading = [WAITING, FLOW, DONE]
        .iter()
        .position(|heading| *heading == json_form::heading_of(found))
        .unwrap_or(0);
    (heading, sort_key(found))
}

/// The first place in the JSON form that a plan read but for its answers can take (#570). Its stage and its number are
/// known; its heading is too, unless the comments of the tracker can still give it a question or an answer that waits
/// for a person: then it may wait for a person, the first heading.
fn json_bound(local: &Local) -> JsonKey {
    let key = json_key(&local.found);
    if !local.on_ref && local.found.closed.is_none() {
        (0, key.1)
    } else {
        key
    }
}

/// The order of the jobs in the long form and the JSON form (#284): by stage, then by number, the jobs with no stage first.
fn sort_key(found: &Found) -> (usize, (u8, u64, String)) {
    (
        STAGES
            .iter()
            .position(|stage| stage.0 == found.step)
            .map_or(0, |at| at + 1),
        order(&found.number),
    )
}

/// Numbers in the order of their value, then the other names in the order of their letters.
fn order(number: &str) -> (u8, u64, String) {
    match number.parse::<u64>() {
        Ok(value) => (0, value, String::new()),
        Err(_) => (1, 0, number.to_string()),
    }
}
/// `wb status` only reads (#254): a file that is not as `HEAD` has it is said, and every pattern is read from the file of
/// `HEAD`. Where the file is not in `HEAD` at all, the repository is not set up: 2, and no refusal; a file of `HEAD` over
/// its bound is a limit (#261), 1. Shared with `wb status --session` (#239).
pub(crate) fn read_only(root: &str, err: &mut dyn Write) -> Result<starter::ReadOnly, i32> {
    read_only_as("wb status", root, err)
}

/// `read_only` for the command `name` (`wb log`, #177 reads as `wb status` does).
pub(crate) fn read_only_as(name: &str, root: &str, err: &mut dyn Write) -> Result<starter::ReadOnly, i32> {
    match starter::read_only(root) {
        Err(not_read) if not_read.status == 2 => {
            let _ = writeln!(err, "{}: {}.", name, not_read.why);
            Err(not_read.status)
        }
        Err(not_read) => Err(crate::refusal::limit(err, name, format_args!("{}.", not_read.why))),
        Ok((guard, differs)) => {
            if differs {
                let _ = writeln!(err, "{}", starter::drift_line(name));
            }
            Ok(guard)
        }
    }
}

/// Whether `name` is a plan here (#573): its ref is there (removed or not), or a branch of it by the pattern `branch`,
/// here or at `origin`. An issue that the tracker knows and that has neither is no plan here, as git says of a branch
/// it does not hold. `wb answer` and `wb accept` ask the same (`plan::no_plan`, #818).
pub(crate) fn is_plan_here(root: &str, name: &str, pattern: &str, all: &[Branch]) -> bool {
    let full = crate::stamps::full(name);
    crate::plan::git(root, &["for-each-ref", "--format=%(refname)", &full], None)
        .is_ok_and(|listed| String::from_utf8_lossy(&listed).lines().any(|line| line == full))
        || all
            .iter()
            .any(|branch| is_of(pattern, &crate::plan::branch_word(root, name), &branch.name))
}

/// The digits of a hash that `wb status` names a job by, as the issue writes it (#573).
const JOB_SHORT: usize = 7;

/// The lines of a job's text that `wb status <hash>` shows (#573).
const JOB_LINES: usize = 5;

/// `wb status <name>` where `<name>` is no plan here (#573). Where it is the hash of a job of a plan (#655), the long
/// form shows the job as `git show` shows a commit and names the plan that holds it: `Ok` with the plan, whose status
/// is shown after it. The forms for scripts print nothing for a job, and say in one line where it is, with 1. Where it
/// is no job either: `wb status: no plan <name>`, and 1.
fn not_a_plan(root: &str, name: &str, form: Form, out: &mut dyn Write, err: &mut dyn Write) -> Result<String, i32> {
    let (job, plan, bytes) = match crate::plan::job_by_hash(root, name) {
        Ok(Some(found)) => found,
        Ok(None) => {
            let _ = writeln!(err, "wb status: no plan {}", issue::shown(name));
            crate::refusal::answer();
            return Err(1);
        }
        Err(why) => {
            return Err(crate::refusal::limit(
                err,
                "wb status",
                format_args!("{}. Nothing read.", issue::shown(&why)),
            ))
        }
    };
    let short: String = job.hash.chars().take(JOB_SHORT).collect();
    let line = format!(
        "{} is a job of plan {}: wb status {}",
        short,
        crate::plan::shown(&plan),
        crate::plan::shown(&plan)
    );
    if form != Form::Long {
        let _ = writeln!(err, "wb status: {}", line);
        crate::refusal::answer();
        return Err(1);
    }
    let mut text = format!("job {}\n", job.hash);
    text.push_str(&format!("Source: {}\n\n", issue::shown(&job.source)));
    for line in String::from_utf8_lossy(&bytes).lines().take(JOB_LINES) {
        text.push_str(&format!("    {}\n", issue::shown(line)));
    }
    text.push_str(&format!("\nThe whole text: git cat-file blob {}\n\n", job.hash));
    text.push_str(&format!("{}\n\n", line));
    let _ = out.write_all(text.as_bytes());
    Ok(plan)
}

/// `wb status [<plan>] [--stage <word>]` in the repository at `root`: 0 every issue could be read, 1 a
/// pattern failed, 2 the repository is not set up or has no default branch. `stage`, when given, is a word that
/// `stage_word_of` knows. `look` says the form and the colour (#284).
pub fn status(
    root: &str,
    only: Option<&str>,
    stage: Option<&'static str>,
    look: Look,
    state: Option<&std::path::Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let _read_only = match read_only(root, err) {
        Ok(guard) => guard,
        Err(code) => return code,
    };
    // Each plan's ref is walked once a run, and each signature checked once, however many parts of the run read them;
    // nothing of it is kept after the run (#681).
    let _held = crate::stamps::HeldForRun::open();
    // The hints are on unless `status_hints: false` is written in `watchbill.yml` (#284).
    let hints = match hints_on(root) {
        Ok(on) => on,
        Err(why) => {
            // A value of `watchbill.yml` that the loader refuses ends with 1, as for `wb check` (#284).
            let _ = writeln!(err, "wb status: {}", why);
            crate::refusal::answer();
            return 1;
        }
    };
    // A `branch` that holds `{issue}` (or `{task}`) is a limit, 1, as for `wb prompt` and `wb start` (#362).
    if let Some(why) = prompt::branch_refusal(root) {
        return crate::refusal::limit(err, "wb status", format_args!("{}. Nothing read.", why));
    }
    let pattern = |key: &str| prompt::pattern_of(root, key);
    // `issue_address` is read for one issue only: the list never runs it.
    let address = if only.is_some() {
        pattern("issue_address")
    } else {
        Ok(None)
    };
    // The one calls are read by the list alone (#569): `wb status <plan>` reads one plan with the per-plan patterns.
    let list_only = |key: &str| match only {
        None => pattern(key),
        Some(_) => Ok(None),
    };
    let patterns = match (
        pattern("branch"),
        pattern("issue_comments"),
        pattern("change_of_branch"),
        address,
        list_only("issues_comments"),
        list_only("changes_of_branches"),
    ) {
        (
            Ok(branch),
            Ok(comments),
            Ok(change_of_branch),
            Ok(issue_address),
            Ok(issues_comments),
            Ok(changes_of_branches),
        ) => Patterns {
            branch: branch.unwrap_or_else(|| crate::issue::DEFAULT_BRANCH.to_string()),
            comments,
            change_of_branch,
            issue_address,
            issues_comments,
            changes_of_branches,
        },
        (Err(why), ..)
        | (_, Err(why), ..)
        | (_, _, Err(why), ..)
        | (_, _, _, Err(why), ..)
        | (.., Err(why), _)
        | (.., Err(why)) => {
            let _ = writeln!(err, "wb status: {}", why);
            return 2;
        }
    };
    // The default branch and the list of keys on it are read once a run, and held for this run alone (#565): the same
    // read with no replace ref and no graft as `signers::load` makes, for the list and for every check of a plan.
    let Some(default) = crate::signers::default_branch(root) else {
        let _ = writeln!(err, "wb status: no default branch was found: not refs/remotes/origin/HEAD, nor main nor master, at origin or here. The plans in the flow are those whose branch holds a commit that it does not.");
        return 2;
    };
    let keys = crate::signers::load_on(root, Some(&default));
    let all = branches(root);
    // A name that is no plan here is not read as one (#573): it is a job's hash, said with its plan, or no plan, and no
    // pattern is run for it.
    let plan_of_job;
    let only = match only {
        Some(name) if !is_plan_here(root, name, &patterns.branch, &all) => {
            match not_a_plan(root, name, look.form, out, err) {
                Ok(plan) => {
                    plan_of_job = plan;
                    Some(plan_of_job.as_str())
                }
                Err(code) => return code,
            }
        }
        only => only,
    };
    let said = Said::new(true);
    let flow = match in_flow(root, &default, &patterns.branch) {
        Ok(flow) => flow,
        Err(why) => {
            let _ = writeln!(err, "wb status: {}", why);
            return 2;
        }
    };
    // The plans the list reads: those of the branches in the flow, and `live`, the plans of `wb plan` not removed.
    let names_of_the_list = |live: Vec<String>| -> Vec<String> {
        flow.iter()
            .filter_map(|full| {
                full.strip_prefix("refs/heads/")
                    .or_else(|| full.strip_prefix("refs/remotes/origin/"))
            })
            .filter_map(|name| issue_of(&patterns.branch, name))
            .chain(live)
            .collect()
    };
    // The short forms of one plan print its line where the list has it, branch or none (#671).
    let read_by_the_list = match only {
        Some(one) if matches!(look.form, Form::Short | Form::Porcelain) => match crate::plan::live_name(root, one) {
            Ok(live) => names_of_the_list(live).iter().any(|name| name == one),
            Err(why) => {
                let _ = writeln!(err, "wb status: {}", issue::shown(&why));
                return 2;
            }
        },
        _ => true,
    };
    let mut issues: Vec<String> = match only {
        Some(one) => vec![one.to_string()],
        // Every plan of `wb plan` that is not removed, by its name, whatever its name (#365).
        None => names_of_the_list(crate::plan::live_names(root)),
    };
    issues.sort_by_key(|number| order(number));
    issues.dedup();

    let mut failed: Vec<(String, String)> = Vec::new();
    // The same, as they are and not escaped, for the JSON form (#378).
    let mut failed_raw: Vec<json_form::NotRead> = Vec::new();
    // For one issue whose ref is not as `wb` writes it: the diagnosis, which commit does not count and why. It is never
    // taken as counting, and no stage is said (#284).
    let mut diagnosis: Vec<String> = Vec::new();
    let mut read: Vec<Found> = Vec::new();
    // The folders of the starts are read once for every issue (#300).
    let starts = state.map(crate::clean::Starts::read);
    // Whether a plan read has a line in the list: not broken, listed (in the list), and at the stage asked for.
    let wanted = |found: &Found| stage.is_none_or(|word| found.stage().is_some_and(|(shown, _)| shown == word));
    let in_list = |found: &Found| found.broken.is_none() && (only.is_some() || found.listed()) && wanted(found);
    // The JSON form, the short form and the porcelain form write each plan's line as soon as it and every plan before
    // it are read (#570); the long form, whose columns are as wide as its widest plan, is written once all are read.
    let mut stream = Stream {
        form: look.form,
        color: look.color && look.form == Form::Short,
        next: 0,
        written: vec![false; issues.len()],
    };
    let head = json_form::Gathered {
        root,
        default: &default,
        state,
        failed: &[],
        added_failed: &[],
    };
    // The JSON form: one object to a line, the repository first (#378).
    if look.form == Form::Json {
        let _ = out.write_all(json_form::repository_line(&head).as_bytes());
        let _ = out.flush();
    }
    let shown_in_stream = |found: &Found| match look.form {
        Form::Json => in_list(found),
        // One plan has its line where the list has one for it (#671).
        _ => in_list(found) && found.listed() && read_by_the_list,
    };
    // The list asks the tracker and the git server before it reads the plans (#569), and reads each plan of this
    // repository while they answer (#570); one plan is read as before.
    let (comments_of, changes_of) = match only {
        None => wanted_answers(root, &issues, &patterns, &all, &flow, &keys),
        Some(_) => (Vec::new(), Vec::new()),
    };
    let asking = !comments_of.is_empty() || !changes_of.is_empty();
    // `held` reads a mode of this thread, so it is checked here once, before the patterns run in other threads.
    let held = if asking { starter::held(root) } else { Ok(()) };
    let mut results: Vec<Option<Result<Found, String>>> = issues.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        let (send, answers) = std::sync::mpsc::channel::<Answer>();
        if asking {
            let (patterns, comments_of, changes_of, held, said) = (&patterns, &comments_of, &changes_of, &held, &said);
            scope.spawn(move || {
                ask_each(root, patterns, comments_of, changes_of, held, said, &|answer| {
                    let _ = send.send(answer);
                })
            });
        } else {
            drop(send);
        }
        let (comment_set, change_set): (HashSet<&str>, HashSet<&str>) = (
            comments_of.iter().map(String::as_str).collect(),
            changes_of.iter().map(String::as_str).collect(),
        );
        let mut got = Got::default();
        let mut locals: Vec<Option<Local>> = issues.iter().map(|_| None).collect();
        let mut read_up_to = 0;
        for (at, number) in issues.iter().enumerate() {
            let with_title = only.is_some();
            match read_local(
                root,
                number,
                &patterns,
                &all,
                &flow,
                &default,
                &keys,
                with_title,
                starts.as_ref(),
            ) {
                Ok(mut local) => {
                    local.with_findings = with_title && matches!(look.form, Form::Long | Form::Json);
                    local.listing = only.is_none();
                    locals[at] = Some(local)
                }
                Err(why) => results[at] = Some(Err(why)),
            }
            read_up_to = at + 1;
            while let Ok(answer) = answers.try_recv() {
                got.take(answer);
            }
            got.settle(
                root,
                &patterns,
                (&comment_set, &change_set),
                &mut locals,
                &mut results,
                &said,
            );
            stream.write(&head, &results, &locals, read_up_to, &shown_in_stream, out);
        }
        while results.iter().any(Option::is_none) {
            match answers.recv() {
                Ok(answer) => got.take(answer),
                // The calls ended with an answer missing: each is refused, as a call that was not waited for.
                Err(_) => got.lost = true,
            }
            got.settle(
                root,
                &patterns,
                (&comment_set, &change_set),
                &mut locals,
                &mut results,
                &said,
            );
            stream.write(&head, &results, &locals, read_up_to, &shown_in_stream, out);
        }
    });
    for (number, result) in issues.into_iter().zip(results) {
        match result.unwrap_or_else(|| Err("it was not read".to_string())) {
            // A job whose ref is not as `wb writes it is not read: nothing on it counts, and it is never left out (#284).
            Ok(found) if found.broken.is_some() => {
                if only.is_some() {
                    // The reason is under `Not read` already, and is not said twice.
                    let reason = issue::shown(found.broken.as_deref().unwrap_or(""));
                    diagnosis = found
                        .ledger
                        .as_ref()
                        .map(|ledger| ledger.said())
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|line| *line != reason)
                        .collect();
                }
                failed_raw.push(json_form::NotRead {
                    number: number.clone(),
                    why: found.broken.clone().unwrap_or_default(),
                    branch: found.branch.clone(),
                });
                failed.push((
                    issue::shown(&number),
                    issue::shown(found.broken.as_deref().unwrap_or("")),
                ));
            }
            Ok(found) => {
                if let Some(why) = &found.title_unread {
                    let _ = writeln!(
                        err,
                        "wb status: the title of plan {} was not read, and is left out: {}",
                        issue::shown(&number),
                        issue::shown(why)
                    );
                    said.after(err, why);
                }
                if let Some(why) = &found.findings_unread {
                    let _ = writeln!(
                        err,
                        "wb status: the findings of plan {} were not read, and are left out: {}",
                        issue::shown(&number),
                        issue::shown(why)
                    );
                    said.after(err, why);
                }
                read.push(found)
            }
            Err(why) => {
                failed_raw.push(json_form::NotRead {
                    number: number.clone(),
                    why: why.clone(),
                    branch: None,
                });
                failed.push((issue::shown(&number), issue::shown(&why)));
            }
        }
    }

    // Without `issue_comments`, a job whose ref holds no stamp has no question or answer read (#333): said once. A job
    // whose ref holds a stamp is read from its ref, and there is nothing to say of it.
    if patterns.comments.is_none() && read.iter().any(|found| found.tracker_unread) {
        let _ = writeln!(err, "wb status: watchbill.yml has no `issue_comments`, so no question or answer is read from the tracker for a plan whose ref holds no stamp; the questions and answers of a plan whose ref holds a stamp are read from its ref.");
    }
    // An open question is answered with `wb answer`, as the hint under `Plans waiting for you` says: no line of the
    // tracker is said for it (#708).
    // A job that is done is not listed (#282): only `wb status <plan>`, asked by name, says it. A job not broken down has
    // no line, unless a person's move is open on it (#284).
    if only.is_none() {
        read.retain(|found| found.listed());
    }
    let jobs: Vec<&Found> = read.iter().filter(|found| wanted(found)).collect();
    let show_failed = stage.is_none_or(|word| word == NOT_READ_WORD);
    // A ref of 0.12.0, or a job of `wb add` before #655 under refs/watchbill/jobs/, is read by no command (#365, #655):
    // listed under Not read, with how to take its text into a plan.
    let mut added_failed: Vec<(String, String, String)> = Vec::new();
    if only.is_none() {
        added_failed.extend(
            crate::plan::old_refs(root)
                .into_iter()
                .map(|(full, why)| (full.clone(), why, full)),
        );
        // A ref under refs/watchbill/plans/ that is not as wb writes a plan's ref: a symbolic ref or a copy (#365).
        added_failed.extend(
            crate::plan::not_plans(root)
                .into_iter()
                .map(|(full, why, _)| (full.clone(), why, full)),
        );
    }
    for (shown, why, _) in &added_failed {
        let _ = writeln!(err, "wb status: the ref {} was not read: {}", shown, issue::shown(why));
    }
    let failed_code = if failed.is_empty() && added_failed.is_empty() {
        0
    } else {
        // The issue is listed under Not read, and the rest is printed: not a refusal.
        crate::refusal::answer();
        1
    };
    // The JSON form: after the plans, the plans and the refs that could not be read (#378).
    if look.form == Form::Json {
        let text = json_form::tail(&json_form::Gathered {
            root,
            default: &default,
            state,
            failed: if show_failed { &failed_raw } else { &[] },
            added_failed: if show_failed { &added_failed } else { &[] },
        });
        let _ = out.write_all(text.as_bytes());
        for (number, why) in &failed {
            let _ = writeln!(err, "wb status: plan {} was not read: {}", number, why);
            said.after(err, why);
        }
        kept_count(root, only, state, err);
        return failed_code;
    }
    // The short and the porcelain forms: one line for each job, and nothing else on standard output (#284). The line of
    // each plan is written already (#570).
    if look.form != Form::Long {
        let color = look.color && look.form == Form::Short;
        let mut text = String::new();
        for (number, why) in &failed {
            let _ = writeln!(err, "wb status: plan {} was not read: {}", number, why);
            said.after(err, why);
        }
        if show_failed {
            for number in failed
                .iter()
                .map(|(number, _)| number)
                .chain(added_failed.iter().map(|(shown, _, _)| shown))
            {
                text.push_str(&if color {
                    format!("\x1b[31m**\x1b[m {}\n", number)
                } else {
                    format!("** {}\n", number)
                });
            }
        }
        let _ = out.write_all(text.as_bytes());
        kept_count(root, only, state, err);
        return failed_code;
    }
    for (number, why) in &failed {
        let _ = writeln!(err, "wb status: plan {} was not read: {}", number, why);
        said.after(err, why);
    }
    let mut sections: Vec<String> = Vec::new();
    // By stage, then by number: the jobs with no stage first (#284).
    let mut jobs = jobs;
    jobs.sort_by_key(|found| sort_key(found));
    let widths = Widths::of(&jobs);
    for (heading, code) in [(WAITING, "31"), (FLOW, "32"), (DONE, "")] {
        let here: Vec<&&Found> = jobs
            .iter()
            .filter(|found| match heading {
                WAITING => found.closed.is_none() && found.person_move().is_some(),
                FLOW => found.closed.is_none() && found.person_move().is_none(),
                _ => found.closed.is_some(),
            })
            .collect();
        if here.is_empty() {
            continue;
        }
        let mut text = format!("{}:\n", heading);
        if hints && heading == WAITING {
            if here.iter().any(|found| found.person_move() == Some('P')) {
                text.push_str("  (use \"wb accept <plan>...\" to accept the plan)\n");
            }
            // A plan of `wb plan` to plan, or one whose next step is the planner's next round (#557).
            if here.iter().any(|found| {
                found.person_move() == Some('L')
                    && !found.unfolded
                    && !found.no_must
                    && (found.plan_state.is_some() || found.next_round().is_some_and(|(role, _)| role == "planner"))
            }) {
                text.push_str("  (use \"wb start planner <plan>...\" to plan it)\n");
            }
            // A plan whose answers the planner has not folded into its file yet (#661).
            if here
                .iter()
                .any(|found| found.unfolded && found.person_move() == Some('L'))
            {
                text.push_str("  (use \"wb start planner <plan>\" to fold in the answers)\n");
            }
            if here.iter().any(|found| !found.questions.is_empty()) {
                text.push_str("  (use \"wb answer <plan>...\" to answer its questions)\n");
            }
        }
        for found in here {
            let row = widths.row(found);
            if look.color && !code.is_empty() {
                text.push_str(&format!("\t\x1b[{}m{}\x1b[m\n", code, row));
            } else {
                text.push_str(&format!("\t{}\n", row));
            }
            // One plan that cannot start its first agent step for its own state (#367): stale, or written and not
            // accepted. A dry run says why, in every check of a start.
            if hints && only.is_some() && found.blocks_the_tester() {
                text.push_str(&format!(
                    "  (use \"wb start tester {} -n\" to see why it cannot start)\n",
                    issue::shown(&found.word)
                ));
            }
        }
        sections.push(text);
    }
    // One issue: each acceptance that holds, by its object, and the merge that closed it (#282).
    if let (Some(_), None, Some(found)) = (only, stage, read.first()) {
        let mut lines: Vec<String> = found.acceptances.clone();
        lines.extend(
            found
                .closed
                .iter()
                .map(|closed| closed.line.clone())
                .filter(|line| line.starts_with("merged: ")),
        );
        if !lines.is_empty() {
            sections.push(lines.iter().map(|line| format!("{}\n", line)).collect());
        }
    }
    // One issue: each session, from its stamp on the plan's ref and the lines of its start on this machine (#284).
    if let (
        Some(_),
        None,
        Some(Found {
            ledger: Some(ledger), ..
        }),
    ) = (only, stage, read.first())
    {
        let lines = crate::session_status::sessions(ledger, state);
        if !lines.is_empty() {
            sections.push(format!(
                "Sessions:\n{}",
                lines.iter().map(|line| format!("{}\n", line)).collect::<String>()
            ));
        }
    }
    // One plan of `wb plan`: its state (#365), as `wb plan show` says it.
    if let (Some(number), None, Some(_)) = (only, stage, read.first()) {
        if let Some(state) = crate::plan::state_said(root, number, &keys) {
            sections.push(format!("plan: {}\n", state));
        }
    }
    // One issue: a source that changed since `wb plan add` took it in is said, and nothing is taken in (#240). A pattern
    // that fails is said on standard error, and the status is the same.
    if let (Some(number), None) = (only, stage) {
        // `issue_text` is run through `said` as the other patterns are (#573): its standard error is not passed on.
        match crate::plan::changed_source(root, number, &|key, line, cap| said.run_capped(root, key, line, cap)) {
            Ok(Some(line)) => sections.push(format!("{}\n", line)),
            Ok(None) => {}
            Err(why) => {
                let _ = writeln!(
                    err,
                    "wb status: the newest job of {} was not looked at: {}",
                    crate::plan::shown(number),
                    issue::shown(&why)
                );
                said.after(err, &why);
            }
        }
    }
    if show_failed && !(failed.is_empty() && added_failed.is_empty()) {
        let lines: String = failed
            .iter()
            .map(|(number, why)| format!("  {}  {}\n", number, why))
            .chain(
                added_failed
                    .iter()
                    .map(|(shown, why, _)| format!("  {}  {}\n", shown, issue::shown(why))),
            )
            .collect();
        sections.push(format!("{}:\n{}", NOT_READ, lines));
    }
    if show_failed && !diagnosis.is_empty() {
        let lines: String = diagnosis.iter().map(|line| format!("  {}\n", line)).collect();
        sections.push(format!("Worked out from:\n{}", lines));
    }
    // One issue: the names of its open questions, and of its answered ones, each in the order they were asked (#284,
    // #639), and the findings open of its newest review (#639). They are facts about the issue.
    if let (Some(_), None, Some(found)) = (only, stage, read.first()) {
        let names = |names: &[String]| {
            names
                .iter()
                .map(|name| issue::shown(name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut facts = String::new();
        if !found.questions.is_empty() {
            facts.push_str(&format!("questions open: {}\n", names(&found.questions)));
        }
        if !found.answered.is_empty() {
            facts.push_str(&format!("questions answered: {}\n", names(&found.answered)));
        }
        if let Some(line) = found.review_line() {
            facts.push_str(&line);
        }
        if !facts.is_empty() {
            sections.push(facts);
        }
    }
    // One issue: who the newest answer waits for (#226). It is a fact about the issue, not a command.
    if let (
        Some(_),
        None,
        Some(Found {
            waits: Some((role, name)),
            ..
        }),
    ) = (only, stage, read.first())
    {
        sections.push(format!("waits for: {} ({})\n", issue::shown(role), issue::shown(name)));
    }
    // One issue: a session ended needing a person, and nothing has started since (#311).
    if let (
        Some(_),
        None,
        Some(Found {
            person: Some(reason), ..
        }),
    ) = (only, stage, read.first())
    {
        // Where the planner's next round is the move, the line of the plan says it (#557). Else a person moves, and
        // where no question is open, the command to go on once the person has acted names the role the order of the
        // roles gives, with its round (#722).
        if let Some(found) = read.first().filter(|found| found.next_round().is_none()) {
            let mut text = format!("waits for: person ({})\n", reason);
            if let (true, Some((role, _))) = (hints, found.go_on()) {
                text.push_str(&format!(
                    "  (use \"wb start {} {}\" to go on once a person has acted)\n",
                    issue::shown(role),
                    issue::shown(&found.word)
                ));
            }
            sections.push(text);
        }
    }
    // One issue: the reason itself, in full, as the session wrote it (#368). It is on no line of a plan.
    if let (
        Some(_),
        None,
        Some(Found {
            person_raw: Some(reason),
            ..
        }),
    ) = (only, stage, read.first())
    {
        if let Some(block) = reason_block(reason) {
            sections.push(block);
        }
    }
    // One issue: the lines it was worked out from, below what was printed of it.
    if let (Some(_), false, Some(found)) = (only, sections.is_empty(), read.first()) {
        let lines: String = found.from.iter().map(|line| format!("  {}\n", line)).collect();
        sections.push(format!("Worked out from:\n{}", lines));
    }
    // What the sessions of this machine left (#222): for one plan, a round that brought nothing back, the sessions cut
    // off and those that run. The views left behind are counted on standard error alone (#657, `left_count`).
    if let Some(state) = state {
        if let (Some(number), None) = (only, stage) {
            let mut lines: Vec<String> = Vec::new();
            for (role, round) in read.first().map(|found| found.empty.iter()).into_iter().flatten() {
                lines.push(format!("{} round {}: no commit came back", issue::shown(role), round));
            }
            lines.extend(crate::clean::cut_off(state, number).iter().map(|cut| cut.line()));
            // A session that runs, with how long it has run and been quiet (#267), and when its work comes back (#704).
            for running in crate::clean::running(root, state, number) {
                lines.push(running.line());
                lines.push(format!(
                    "  its work comes back when the session ends (exit the session, or wb start {} {} --take-back)",
                    issue::shown(&running.role),
                    issue::shown(&crate::plan::word_for(root, number))
                ));
            }
            if !lines.is_empty() {
                sections.push(lines.iter().map(|line| format!("{}\n", line)).collect());
            }
        }
    }
    // One plan: its branch and the commit at its head, whatever branch is checked out (#299): the work is there, and
    // no checkout of it is needed. A local branch before the one at `origin`.
    if let (
        Some(_),
        None,
        Some(Found {
            branch: Some(branch), ..
        }),
    ) = (only, stage, read.first())
    {
        let head = ["refs/heads/", "refs/remotes/origin/"].iter().find_map(|prefix| {
            git(
                root,
                &[
                    "rev-parse",
                    "--verify",
                    "-q",
                    &format!("{}{}^{{commit}}", prefix, branch),
                ],
            )
            .map(|tip| String::from_utf8_lossy(&tip).trim().to_string())
            .filter(|tip| !tip.is_empty())
        });
        if let Some(head) = head {
            sections.push(format!(
                "branch: {} at {}\n",
                issue::shown(branch),
                crate::stamps::short_hash(&head)
            ));
        }
    }
    kept_count(root, only, state, err);
    let _ = out.write_all(sections.join("\n").as_bytes());
    failed_code
}

/// How many views are left behind on this machine, of the plan where one is given, in one line on standard error
/// (#657): whatever `status_hints` is. No view is read to say it (`clean::left_count`).
fn kept_count(root: &str, only: Option<&str>, state: Option<&std::path::Path>, err: &mut dyn Write) {
    let Some(state) = state else { return };
    match crate::clean::left_count(root, state, only) {
        0 => {}
        1 => {
            let _ = writeln!(
                err,
                "wb status: 1 view left behind on this machine (use \"wb clean\" to bring in its work or remove it)"
            );
        }
        count => {
            let _ = writeln!(
                err,
                "wb status: {} views left behind on this machine (use \"wb clean\" to bring in their work or remove them)",
                count
            );
        }
    }
}

/// The fault of `status_hints` in `watchbill.yml`, for `wb check`; none where it holds or is not there (#284).
pub fn hints_fault(document: &crate::yamlfile::Document) -> Option<String> {
    let place = [crate::yamlfile::Part::from("status_hints")];
    document
        .has(&place)
        .then(|| document.boolean(&place).err().map(|why| why.to_string()))
        .flatten()
}

/// Whether the hints are on (#284): they are, unless `status_hints: false` is written in `watchbill.yml`. Only `true` and
/// `false` are values of it.
pub(crate) fn hints_on(root: &str) -> Result<bool, String> {
    let document = starter::settings(root)?;
    let place = [crate::yamlfile::Part::from("status_hints")];
    if !document.has(&place) {
        return Ok(true);
    }
    document.boolean(&place).map_err(|why| why.to_string())
}

/// The line of a job in the short and the porcelain forms (#284): two columns as git has them, the stage letter and why a
/// person must move, then the number and the branch. Coloured as git colours them: the first column green, the second red.
fn short_line(found: &Found, color: bool) -> String {
    let column = |letter: Option<char>, code: &str| match letter {
        None => " ".to_string(),
        Some(letter) if color => format!("\x1b[{}m{}\x1b[m", code, letter),
        Some(letter) => letter.to_string(),
    };
    let mut line = format!(
        "{}{} {}",
        column(found.stage().map(|stage| stage.1), "32"),
        column(found.person_move(), "31"),
        crate::plan::shown(&found.number)
    );
    if let Some(branch) = &found.branch {
        line.push(' ');
        line.push_str(&issue::shown(branch));
    }
    line.push('\n');
    line
}

/// How wide the columns of the long form are: as wide as the widest job on either heading (#284). A column no job has is left out.
struct Widths {
    number: usize,
    branch: usize,
    change: usize,
}

impl Widths {
    fn of(jobs: &[&Found]) -> Widths {
        let widest =
            |of: &dyn Fn(&Found) -> String| jobs.iter().map(|found| of(found).chars().count()).max().unwrap_or(0);
        Widths {
            number: widest(&number_of),
            branch: widest(&|found| found.branch.as_deref().map(issue::shown).unwrap_or_default()),
            change: widest(&changes_of),
        }
    }

    /// The line of a job, without its indent: the columns, the text, and the title last where there is one.
    fn row(&self, found: &Found) -> String {
        let pad =
            |text: String, width: usize| format!("{}{}", text, " ".repeat(width.saturating_sub(text.chars().count())));
        let mut columns = vec![pad(number_of(found), self.number)];
        if self.branch > 0 {
            columns.push(pad(
                found.branch.as_deref().map(issue::shown).unwrap_or_default(),
                self.branch,
            ));
        }
        if self.change > 0 {
            columns.push(pad(changes_of(found), self.change));
        }
        let text = found.text();
        if !text.is_empty() {
            columns.push(text);
        }
        if let Some(title) = &found.title {
            columns.push(issue::shown(title));
        }
        columns.join("  ").trim_end().to_string()
    }
}

/// The column of the plan on its line in the long form: its name, where its first commit holds one, before its first
/// 12 hex digits (#757), as `11-keys  9634eb95c37c`; the 12 hex digits alone where it holds none.
fn number_of(found: &Found) -> String {
    match &found.name {
        Some(name) => format!("{}  {}", issue::shown(name), crate::plan::shown(&found.number)),
        None => crate::plan::shown(&found.number),
    }
}

/// The open changes of a job, as `#<n>`.
fn changes_of(found: &Found) -> String {
    found
        .changes
        .iter()
        .map(|change| format!("#{}", issue::shown(change)))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn test_WB_STATUS_161_a_call_whose_thread_panics_is_refused_alone_and_the_others_are_answered() {
        let calls: Vec<(&'static str, String)> = (0..9)
            .map(|at| ("change_of_branch", format!("plan-{}-work", at)))
            .collect();
        let run = |_: &str, line: &str| -> Result<Vec<u8>, String> {
            if line == "plan-4-work" {
                panic!("a stand-in that panics");
            }
            Ok(line.as_bytes().to_vec())
        };

        let answers = side_by_side_with(&calls, &run);

        assert_eq!(answers.len(), calls.len());
        for ((_, line), answer) in calls.iter().zip(&answers) {
            if line == "plan-4-work" {
                assert_eq!(
                    answer,
                    &Err("`change_of_branch` of watchbill.yml could not be waited for".to_string())
                );
            } else {
                assert_eq!(answer, &Ok(line.as_bytes().to_vec()));
            }
        }
    }
}
