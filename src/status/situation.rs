//! The situation of a plan (#843): whose move it is, why, whom it waits for and what is next, worked out from the facts
//! that `wb status` read (`Found`) and from nothing else. It is decided by one ordered table, `RULES`: the first rule
//! that holds decides. Each rule names the row of `requirements/` it implements, and no two name the same one
//! (WB-CMD-402, 403). The forms of `wb status` read the situation, and hold no condition on the facts.
//!
//! A value a rule gives may not be there, as the round of a role that `wb start` would refuse: a form then leaves it out.

use super::{Found, PERSON};
use crate::plan::State;

/// What a plan's facts come to, with all that a form of `wb status` needs to know.
pub(super) struct Situation {
    pub heading: Heading,
    /// Whether the list has a line for the plan (#284).
    pub listed: bool,
    /// Whose move it is, or none where the plan is done.
    pub whose: Option<Whose>,
    /// Why a person moves, or none where none does.
    pub why: Option<Why>,
    /// Whom the plan waits for, or none where it is done or no role follows.
    pub waits_for: Option<Waits>,
    /// The step that is next, where it is known.
    pub next: Option<Next>,
    /// What the plan's line says last.
    pub says: Says,
    pub hint: Option<Hint>,
    /// The question whose answer waits for a person, which the plan's line names whoever moves (#284).
    pub answer_of_person: Option<String>,
    /// Whether the plan's line says that there is no plan's file yet (#284).
    pub no_file: bool,
    /// Whether the reason of a needs_person is said as what the plan waits for (#311).
    pub reason_said: bool,
    /// Whether the tester, the first agent step after the acceptance, cannot start for the plan's own state (#367).
    pub tester_held: bool,
}

/// The heading a plan is under, in the order they are printed (#284).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Heading {
    Waiting,
    Flow,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Whose {
    Person,
    Agent,
}

/// Why a person moves, or why the plan waits for the one it waits for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Why {
    /// A question is open.
    Question,
    /// A session ended needing a person.
    NeedsPerson,
    /// An answer names who acts.
    Answer,
    /// The plan's file is to be accepted.
    Accept,
    /// There is something to look at, to plan or to merge.
    Look,
    /// The last round of review is taken (#378). The plan stays in the flow, and no form of the list has a letter for it.
    Rounds,
}

/// Whom a plan waits for: a role or `person`, why, and the question or the answer that says so.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Waits {
    pub role: String,
    pub why: Option<Why>,
    pub name: Option<String>,
}

/// The next step of a plan.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Next {
    /// A round of a role, with the number `wb start` gives it.
    Round(String, u64),
    /// A person's merge of the change (#765).
    Merge(String),
}

/// What a plan's line says last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Says {
    Nothing,
    /// The sessions that run (#704).
    Running,
    /// That a session is done, and that the person exits it (#770).
    DoneWaiting,
    /// The next step (#557, #722), or the needs_person, where one is open, if no step is known.
    Next,
    /// The needs_person, where one is open (#368).
    NeedsPerson,
}

/// The command that a person is told to use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hint {
    /// `wb answer`, for the questions open.
    Answer,
    /// `wb accept`, for the plan's file.
    Accept,
    /// `wb start planner`, to plan.
    Plan,
    /// `wb start planner`, to fold in the answers (#661).
    Fold,
    /// `wb start` of the next role, once a person has acted (#722). Only `wb status <plan>` says it.
    GoOn,
}

/// One rule of the table.
struct Rule {
    /// The row of `requirements/` that the rule implements.
    row: &'static str,
    holds: fn(&Found) -> bool,
    gives: Outcome,
}

/// What a rule gives where it decides.
struct Outcome {
    heading: Heading,
    whose: Option<Whose>,
    why: Option<Why>,
    waits_for: fn(&Found) -> Option<Waits>,
    next: fn(&Found) -> Option<Next>,
    says: Says,
    hint: Option<Hint>,
}

/// A person moves, and the plan is under `Plans waiting for you`.
const fn person(
    why: Why,
    waits_for: fn(&Found) -> Option<Waits>,
    next: fn(&Found) -> Option<Next>,
    says: Says,
    hint: Option<Hint>,
) -> Outcome {
    Outcome {
        heading: Heading::Waiting,
        whose: Some(Whose::Person),
        why: Some(why),
        waits_for,
        next,
        says,
        hint,
    }
}

/// An agent moves, and the plan is under `Plans in the flow`.
const fn agent(waits_for: fn(&Found) -> Option<Waits>, next: fn(&Found) -> Option<Next>, says: Says) -> Outcome {
    Outcome {
        heading: Heading::Flow,
        whose: Some(Whose::Agent),
        why: None,
        waits_for,
        next,
        says,
        hint: None,
    }
}

/// The rules, in the order they are asked: the first that holds decides, and the last always holds. A rule may take it
/// that none before it holds. The plan that is done comes first. Then come the three of a session that runs: the one
/// that is done puts the plan under `Plans waiting for you`, and the two others leave it in the flow, as the one of a
/// question asked back after them does. Then come the others that put a plan under `Plans waiting for you`, together,
/// and last those that leave it in the flow.
static RULES: [Rule; 21] = [
    // The plan is done: nobody moves (#531).
    Rule {
        row: "WB-STATUS-151",
        holds: is_done,
        gives: Outcome {
            heading: Heading::Done,
            whose: None,
            why: None,
            waits_for: nobody,
            next: no_step,
            says: Says::Nothing,
            hint: None,
        },
    },
    // A session of the plan is done and quiet: the plan waits for the person to exit it. The move stays the agent's, whose
    // session still runs, and the short forms have no letter for it (#770).
    Rule {
        row: "WB-STATUS-491",
        holds: has_a_session_done,
        gives: Outcome {
            heading: Heading::Waiting,
            whose: Some(Whose::Agent),
            why: None,
            waits_for: the_role_that_runs,
            next: no_step,
            says: Says::DoneWaiting,
            hint: None,
        },
    },
    // A session of the plan runs where a person would move with none running: no person moves until it ends (#704).
    Rule {
        row: "WB-STATUS-369",
        holds: holds_a_person_back,
        gives: agent(the_role_that_runs, no_step, Says::Running),
    },
    // A session runs on a plan whose move is an agent's anyway: its line stays as it is (#704).
    Rule {
        row: "WB-STATUS-371",
        holds: runs,
        gives: agent(the_role_that_runs, no_step, Says::Nothing),
    },
    // A question that the person asked back waits for the role that asked it, before every other question open, a
    // needs_person and an answer that waits for a role (#732).
    Rule {
        row: "WB-ANSWER-261",
        holds: is_asked_back,
        gives: agent(the_answered, step_of_the_answered, Says::Next),
    },
    // An answer waits for a person while a question is asked back: the person acts first, as `wb start` refuses every
    // role until then (WB-BUILD-461), and so before the question that is open (#732).
    Rule {
        row: "WB-STATUS-441",
        holds: is_a_persons_before_the_ask_back,
        gives: person(
            Why::Answer,
            the_answered,
            no_step,
            Says::NeedsPerson,
            Some(Hint::Answer),
        ),
    },
    // A question is open (#284).
    Rule {
        row: "WB-STATUS-103",
        holds: has_a_question,
        gives: person(
            Why::Question,
            person_for_a_question,
            no_step,
            Says::NeedsPerson,
            Some(Hint::Answer),
        ),
    },
    // A session of another role than the planner needs a person, and a role can go on once the person has acted (#722).
    Rule {
        row: "WB-STATUS-395",
        holds: goes_on_after_a_person,
        gives: person(
            Why::NeedsPerson,
            person_for_a_session,
            step_after_the_stage,
            Says::NeedsPerson,
            Some(Hint::GoOn),
        ),
    },
    // The planner needs a person, over a file that is to be accepted: a person looks before it is (#722).
    Rule {
        row: "WB-STATUS-400",
        holds: planner_asks_over_its_file,
        gives: person(Why::NeedsPerson, person_for_a_session, no_step, Says::NeedsPerson, None),
    },
    // Any other needs_person, but one that the planner's next round follows: no role can go on, or the questions of the
    // plan are not known (#722).
    Rule {
        row: "WB-STATUS-394",
        holds: needs_a_person,
        gives: person(Why::NeedsPerson, person_for_a_session, no_step, Says::NeedsPerson, None),
    },
    // An answer waits for a person (#226, #284).
    Rule {
        row: "WB-STATUS-118",
        holds: answer_is_a_persons,
        gives: person(Why::Answer, the_answered, planner_step, Says::Next, None),
    },
    // The answers are not folded into the plan's file yet: the planner's round, which a person starts (#661).
    Rule {
        row: "WB-STATUS-341",
        holds: answers_not_folded_in,
        gives: person(Why::Look, planner_or_person, planner_step, Says::Next, Some(Hint::Fold)),
    },
    // A review left nothing to fix: a person looks at the change and merges it, and no role is hinted at (#765).
    Rule {
        row: "WB-STATUS-432",
        holds: nothing_to_fix,
        gives: person(Why::Look, planner_or_person, planner_step_or_merge, Says::Next, None),
    },
    // The planner's next round after its needs_person, which a person starts (#557, #722).
    Rule {
        row: "WB-STATUS-398",
        holds: planner_goes_on,
        gives: person(Why::Look, planner_or_person, planner_step, Says::Next, Some(Hint::Plan)),
    },
    // A plan of `wb plan` with no file or a stale one: a person runs the planner, whose round it is (#365, #810).
    Rule {
        row: "WB-STATUS-521",
        holds: has_no_file_that_stands,
        gives: person(Why::Look, planner_to_plan, no_step, Says::Nothing, Some(Hint::Plan)),
    },
    // The plan's file waits for its acceptance (#284, #365).
    Rule {
        row: "WB-STATUS-106",
        holds: is_to_accept,
        gives: person(
            Why::Accept,
            person_to_accept,
            no_step,
            Says::Nothing,
            Some(Hint::Accept),
        ),
    },
    // No plan's file yet, but `wb` has begun the plan or work is not pushed: a person must look (#284).
    Rule {
        row: "WB-STATUS-105",
        holds: is_begun_with_no_file,
        gives: person(Why::Look, planner_or_person, no_step, Says::Nothing, None),
    },
    // The fix of the last round of review is a person's to check (#378). A person moves also where an answer names a
    // role: only whom the plan waits for and the next step follow the answer.
    Rule {
        row: "WB-RULE-37",
        holds: last_round_is_taken,
        gives: Outcome {
            heading: Heading::Flow,
            whose: Some(Whose::Person),
            why: Some(Why::Rounds),
            waits_for: the_answered_or_person,
            next: step_of_the_answered,
            says: Says::Next,
            hint: None,
        },
    },
    // An answer waits for a role (#226).
    Rule {
        row: "WB-STATUS-53",
        holds: answer_is_a_roles,
        gives: agent(the_answered, step_of_the_answered, Says::Next),
    },
    // The role whose step follows the stage (#378, #722).
    Rule {
        row: "WB-STATUS-399",
        holds: a_role_follows,
        gives: agent(the_role_after_the_stage, step_after_the_stage, Says::Next),
    },
    // No role follows (#531).
    Rule {
        row: "WB-STATUS-152",
        holds: always,
        gives: agent(nobody, no_step, Says::Nothing),
    },
];

/// The row of each rule, in the order of the table.
pub(super) fn rows() -> Vec<&'static str> {
    RULES.iter().map(|rule| rule.row).collect()
}

/// The situation of the plan whose facts are `found`.
pub(super) fn of(found: &Found) -> Situation {
    let gives = &deciding(found).gives;
    Situation {
        heading: gives.heading,
        listed: is_listed(found, gives.heading),
        whose: gives.whose,
        why: gives.why,
        waits_for: (gives.waits_for)(found),
        next: (gives.next)(found),
        says: gives.says,
        hint: gives.hint,
        answer_of_person: answer_for(found, true).map(|(_, name)| name.clone()),
        no_file: gives.why == Some(Why::Look) && has_no_file_yet(found),
        reason_said: needs_a_person(found),
        tester_held: is_tester_held(found),
    }
}

/// The first rule that holds. The last one always does.
fn deciding(found: &Found) -> &'static Rule {
    RULES
        .iter()
        .find(|rule| (rule.holds)(found))
        .unwrap_or(&RULES[RULES.len() - 1])
}

// What is decided apart from whose move it is.

/// Whether the list has a line for the plan (#284): it is not done, and has a stage or a person to move. A plan of
/// `wb plan` is listed in every state (#365), as `wb status` says what waits for a person.
fn is_listed(found: &Found, heading: Heading) -> bool {
    heading != Heading::Done && (heading == Heading::Waiting || found.stage().is_some() || found.plan_state.is_some())
}

/// Whether a plan of `wb plan` is stale, or written and not accepted (#367), whoever moves. Not while a session of the
/// plan runs (#704), nor where its answers are not folded in: then it waits for the planner, not for its acceptance
/// (#661).
fn is_tester_held(found: &Found) -> bool {
    !is_done(found)
        && !runs(found)
        && !answers_not_folded_in(found)
        && matches!(found.plan_state, Some(State::Stale(_) | State::Written))
}

/// Whether the next step of the plan would be the fixer's, going by the stamps alone (#639, #765): what the findings of
/// the review are read for.
pub(super) fn is_review_to_fix(found: &Found) -> bool {
    found.step == "Reviewed" && found.review.is_some_and(|(_, fixed)| !fixed)
}

/// The role whose step follows the stage (#378): the tester after the acceptance, the coder after the tests, the reviewer
/// after the build, the fixer after a review, and the reviewer again after a fix while the rounds taken are below those
/// that the rule table allows. `person` after a review that left nothing to fix (#765), and after the fix of the last
/// round, which a person checks (`always_to_a_person`): the most restrictive default. None where the plan has no stage
/// yet, or is done.
fn next_role(found: &Found) -> Option<&'static str> {
    match found.step {
        "Accepted" => Some("tester"),
        "Tested" => Some("coder"),
        "Built" => Some("reviewer"),
        "Reviewed" if nothing_to_fix(found) => Some(PERSON),
        "Reviewed" => Some("fixer"),
        "Fixed" if found.reviews < found.reviews_allowed => Some("reviewer"),
        "Fixed" => Some(PERSON),
        _ => None,
    }
}

// The predicates of the rules.

fn always(_: &Found) -> bool {
    true
}

fn is_done(found: &Found) -> bool {
    found.closed.is_some()
}

fn runs(found: &Found) -> bool {
    !found.running.is_empty()
}

/// Whether any session that runs is done and waits for a person to exit it (#770).
fn has_a_session_done(found: &Found) -> bool {
    found.running.iter().any(crate::clean::Running::is_done)
}

/// Whether a session runs, and a rule that puts the plan under `Plans waiting for you` would hold without it. Where a
/// question is asked back, an agent would move without it too: the session then holds back a needs_person alone (#732).
fn holds_a_person_back(found: &Found) -> bool {
    runs(found)
        && (found.person.is_some() || !is_asked_back(found))
        && RULES
            .iter()
            .any(|rule| rule.gives.heading == Heading::Waiting && (rule.holds)(found))
}

/// Whether a question is asked back (#732), and no answer waits for a person, whom the plan then waits for.
fn is_asked_back(found: &Found) -> bool {
    found.asked_back && !answer_is_a_persons(found)
}

fn is_a_persons_before_the_ask_back(found: &Found) -> bool {
    found.asked_back && answer_is_a_persons(found)
}

fn has_a_question(found: &Found) -> bool {
    !found.questions.is_empty()
}

/// Whether a needs_person is open that the planner's next round does not follow.
fn needs_a_person(found: &Found) -> bool {
    found.person.is_some() && !planner_goes_on(found)
}

/// Whether a needs_person is open whose role `wb start` would give a round, with no question open, as `wb answer
/// --show` finds none (#557, #722): the planner's where `planner`, else another role's. Not where the questions of the
/// plan are not known.
fn asked_with_no_question(found: &Found, planner: bool) -> bool {
    found.person.is_some()
        && !has_a_question(found)
        && !found.tracker_unread
        && found
            .asked_by
            .as_ref()
            .is_some_and(|(role, _)| (role == "planner") == planner && found.round_to_start(role).is_some())
}

fn goes_on_after_a_person(found: &Found) -> bool {
    asked_with_no_question(found, false) && step_after_the_stage(found).is_some()
}

fn planner_asks_over_its_file(found: &Found) -> bool {
    asked_with_no_question(found, true) && !found.file_questions && is_to_accept(found)
}

/// Whether the plan's next step is the planner's next round after its needs_person (#557): its file holds questions, or
/// is not one to accept.
fn planner_goes_on(found: &Found) -> bool {
    asked_with_no_question(found, true) && !planner_asks_over_its_file(found)
}

/// The answer that waits, with the role it names: a person's where `of_person`, else another role's.
fn answer_for(found: &Found, of_person: bool) -> Option<&(String, String)> {
    found.waits.as_ref().filter(|(role, _)| (role == PERSON) == of_person)
}

fn answer_is_a_persons(found: &Found) -> bool {
    answer_for(found, true).is_some()
}

fn answer_is_a_roles(found: &Found) -> bool {
    answer_for(found, false).is_some()
}

/// Whether a plan of `wb plan` has a file that holds questions, every question is answered, and no planner's round has
/// come after the answers to fold them in (#661).
fn answers_not_folded_in(found: &Found) -> bool {
    !has_a_question(found) && found.answers_since_planner && found.plan_state.is_some() && found.file_questions
}

fn nothing_to_fix(found: &Found) -> bool {
    is_review_to_fix(found) && found.review_clean
}

fn has_no_file_that_stands(found: &Found) -> bool {
    matches!(found.plan_state, Some(State::NoFile | State::Stale(_)))
}

/// Whether the plan's file waits for its acceptance: of a plan of `wb plan` by its state, else by the stage.
fn is_to_accept(found: &Found) -> bool {
    match &found.plan_state {
        Some(state) => matches!(state, State::Written | State::Void(_)),
        None => found.step == "Planned",
    }
}

/// Whether a plan that is not of `wb plan` has no plan's file yet.
fn has_no_file_yet(found: &Found) -> bool {
    found.plan_state.is_none() && found.step == "Not planned"
}

fn is_begun_with_no_file(found: &Found) -> bool {
    has_no_file_yet(found) && (found.started || found.unpushed > 0)
}

fn last_round_is_taken(found: &Found) -> bool {
    next_role(found) == Some(PERSON)
}

fn a_role_follows(found: &Found) -> bool {
    next_role(found).is_some()
}

// The steps that the rules give as next.

fn no_step(_: &Found) -> Option<Next> {
    None
}

/// A round of `role`, where `wb start` would give it one.
fn round_of(found: &Found, role: &str) -> Option<Next> {
    found
        .round_to_start(role)
        .map(|round| Next::Round(role.to_string(), round))
}

fn planner_step(found: &Found) -> Option<Next> {
    planner_goes_on(found).then(|| round_of(found, "planner")).flatten()
}

fn planner_step_or_merge(found: &Found) -> Option<Next> {
    planner_step(found).or_else(|| found.changes.first().cloned().map(Next::Merge))
}

fn step_after_the_stage(found: &Found) -> Option<Next> {
    round_of(found, next_role(found)?)
}

fn step_of_the_answered(found: &Found) -> Option<Next> {
    round_of(found, &found.waits.as_ref()?.0)
}

// Whom the rules say the plan waits for.

fn waits(role: &str, why: Option<Why>, name: Option<&String>) -> Option<Waits> {
    Some(Waits {
        role: role.to_string(),
        why,
        name: name.cloned(),
    })
}

fn nobody(_: &Found) -> Option<Waits> {
    None
}

/// The role of the newest session that runs, with no reason (#704).
fn the_role_that_runs(found: &Found) -> Option<Waits> {
    waits(&found.running.last()?.role, None, None)
}

fn person_for_a_question(found: &Found) -> Option<Waits> {
    waits(PERSON, Some(Why::Question), found.questions.first())
}

fn person_for_a_session(_: &Found) -> Option<Waits> {
    waits(PERSON, Some(Why::NeedsPerson), None)
}

fn person_to_accept(_: &Found) -> Option<Waits> {
    waits(PERSON, Some(Why::Accept), None)
}

/// The one that the answer names, a role or a person, with the question it answers; or the role that a question is asked
/// back to, with that question (#732).
fn the_answered(found: &Found) -> Option<Waits> {
    let (role, name) = found.waits.as_ref()?;
    waits(role, Some(Why::Answer), Some(name))
}

fn the_answered_or_person(found: &Found) -> Option<Waits> {
    the_answered(found).or_else(|| waits(PERSON, Some(Why::Rounds), None))
}

/// The planner where its next round follows its needs_person, whose round it is (#557), else the person who looks.
fn planner_or_person(found: &Found) -> Option<Waits> {
    planner_step(found)
        .and_then(|_| waits("planner", Some(Why::NeedsPerson), None))
        .or_else(|| waits(PERSON, Some(Why::Look), None))
}

fn planner_to_plan(_: &Found) -> Option<Waits> {
    waits("planner", Some(Why::Look), None)
}

fn the_role_after_the_stage(found: &Found) -> Option<Waits> {
    waits(next_role(found)?, None, None)
}
