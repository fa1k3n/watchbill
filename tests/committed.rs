//! No role after the planner until the plan's file and its acceptance are committed (#97), run as a
//! person runs it, in a repository made for the test. Since #404 they are committed on the plan's ref: the file a
//! `[file]` commit there, its acceptance a signed tag on that commit; nothing in the working tree or `HEAD` is read.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::path::Path;
use std::process::Output;

const GOOD: &str = "issue: '54'
from: 3f0c1d9e
requirements:
  - id: '54.1'
    text: The tool reads the file.
    source: the goal
interface: |
  fn read(path: &str) -> String
changes: [src/issue.rs]
reads:
  tester: []
  coder: []
  reviewer: []
  fixer: []
existing_tests_changed: []
questions: []
";

const ROLES: [&str; 4] = ["tester", "coder", "reviewer", "fixer"];
const YML: &str = ".watchbill/plans/54.yml";
const ACCEPTED: &str = ".watchbill/plans/54.accepted";

const REST: [&str; 10] = [
    "--branch",
    "plan-54",
    "--issue_address",
    "tracker 54",
    "--change",
    "34",
    "--round",
    "1",
    "--change_address",
    "server 34",
];

fn set_up() -> Folder {
    let folder = repository(None);
    git(&folder.path, &["config", "user.name", "Ada Lovelace"]);
    git(&folder.path, &["config", "user.email", "ada@example.org"]);
    git(&folder.path, &["config", "commit.gpgsign", "false"]);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    commit_config(&folder.path);
    folder
}

/// Forced: `wb init` ignores `.watchbill/plans/` since #404, and a test puts a file there as a branch made before it.
fn commit(folder: &Path, files: &[&str]) {
    let mut add = vec!["add", "-f", "--"];
    add.extend(files);
    git(folder, &add);
    git(folder, &["commit", "-q", "-m", "x"]);
}

/// The revision's files are committed, and the file of plan 54 is on its plan's ref and accepted there (#404).
fn accepted_apart() -> Folder {
    let folder = set_up();
    commit(&folder.path, &[".watchbill"]);
    file_on_ref(&folder.path, "54", GOOD);
    let run = wb(&folder.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    folder
}

fn prompt(folder: &Path, role: &str, extra: &[&str]) -> Output {
    let mut args = vec!["prompt", role, "54"];
    args.extend(REST);
    args.extend(extra);
    wb(folder, &args, "")
}

fn refused(run: &Output, named: &str) {
    assert_eq!(code(run), Some(1), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), "");
    assert!(text(&run.stderr).contains(named), "{}", text(&run.stderr));
}

#[test]
fn test_WB_TASK_13_a_file_and_an_acceptance_that_are_committed_hand_out_the_prompt() {
    let folder = accepted_apart();
    for role in ROLES {
        let run = prompt(&folder.path, role, &[]);
        assert_eq!(code(&run), Some(0), "{}: {}", role, text(&run.stderr));
        // The text of the fix holds no requirements, so only the others show them.
        assert!(
            role == "fixer" || text(&run.stdout).contains("54.1: The tool reads the file."),
            "{}",
            role
        );
        assert!(text(&run.stdout).contains("fn read(path: &str) -> String"), "{}", role);
    }
}

#[test]
fn test_WB_TASK_13_an_acceptance_that_is_written_and_not_committed_is_refused_with_its_name() {
    // Since #404 the acceptance is a tag on the plan's ref: a `.accepted` written in the working tree, as before, and
    // committed in `HEAD`, is not one.
    let folder = set_up();
    commit(&folder.path, &[".watchbill"]);
    file_on_ref(&folder.path, "54", GOOD);
    put(
        &folder.path,
        ACCEPTED,
        &format!(
            "sha256: {}\nby: Ada Lovelace <ada@example.org>\ntime: 2026-11-18T10:00:00Z\n",
            watchbill::manifest::hash_bytes(GOOD.as_bytes())
        ),
    );
    for committed in [false, true] {
        if committed {
            commit(&folder.path, &[ACCEPTED]);
        }
        for role in ROLES {
            for extra in [&[][..], &["--parts"], &["--stamp"]] {
                let run = prompt(&folder.path, role, extra);
                refused(&run, "is not accepted");
                assert!(text(&run.stderr).contains("wb accept 54"), "{}", text(&run.stderr));
            }
        }
    }
}

#[test]
fn test_WB_TASK_13_a_file_that_is_not_committed_is_refused_with_its_name() {
    // Since #404 a file is committed on the plan's ref: one in the working tree or in `HEAD` alone is named, and the
    // role is not handed out as for a plan with no file.
    let folder = set_up();
    commit(&folder.path, &[".watchbill"]);
    put(&folder.path, YML, GOOD);
    for role in ROLES {
        refused(
            &prompt(&folder.path, role, &[]),
            &format!("{} is in the working tree", YML),
        );
    }
    commit(&folder.path, &[YML]);
    for role in ROLES {
        let run = prompt(&folder.path, role, &[]);
        refused(&run, &format!("{} is in HEAD", YML));
        assert!(
            text(&run.stderr).contains("not on refs/watchbill/plans/54"),
            "{}",
            text(&run.stderr)
        );
    }
}

#[test]
fn test_WB_TASK_13_nothing_is_committed_when_the_repository_has_no_commit_yet() {
    let folder = set_up();
    put(&folder.path, YML, GOOD);
    // Since #404 there is no plan's ref to accept on: `wb accept` refuses, and nothing is committed or tagged.
    let head = git_text(&folder.path, &["rev-parse", "HEAD"]);
    assert_eq!(code(&wb(&folder.path, &["accept", "54", "--no-commit"], "")), Some(1));
    assert_eq!(git_text(&folder.path, &["rev-parse", "HEAD"]), head);
    assert_eq!(acceptance_tags(&folder.path, "54"), "");
    refused(&prompt(&folder.path, "coder", &[]), YML);
}

#[test]
fn test_WB_TASK_13_a_file_changed_in_the_working_tree_after_its_commit_is_refused() {
    let folder = accepted_apart();
    // Since #404 the working tree is not read: what is handed out is the file of the plan's ref, as accepted.
    put(&folder.path, YML, &GOOD.replace("reads the file", "reads a file"));
    for role in ROLES {
        let run = prompt(&folder.path, role, &[]);
        assert_eq!(code(&run), Some(0), "{}: {}", role, text(&run.stderr));
        assert!(!text(&run.stdout).contains("reads a file"), "{}", role);
    }
    // Written again on the plan's ref, it is refused until it is accepted again.
    file_on_ref(&folder.path, "54", &GOOD.replace("reads the file", "reads a file"));
    for role in ROLES {
        refused(&prompt(&folder.path, role, &[]), "is not accepted");
    }
}

#[test]
fn test_WB_TASK_13_a_checkout_that_git_calls_clean_is_not_refused_for_its_line_ends() {
    // Since #404 the file is read from the plan's ref as its bytes are there, whatever `.gitattributes` makes of a
    // checkout: no line end is changed on the way.
    let folder = set_up();
    commit(&folder.path, &[".watchbill"]);
    put(&folder.path, ".gitattributes", ".watchbill/plans/* text eol=crlf\n");
    commit(&folder.path, &[".gitattributes"]);
    file_on_ref(&folder.path, "54", GOOD);
    let run = wb(&folder.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    for role in ROLES {
        let run = prompt(&folder.path, role, &[]);
        assert_eq!(code(&run), Some(0), "{}: {}", role, text(&run.stderr));
    }
}

#[test]
fn test_WB_TASK_13_an_acceptance_changed_in_the_working_tree_after_its_commit_is_refused_with_its_name() {
    let folder = accepted_apart();
    // Since #404 the acceptance is its tag: a `.accepted` written beside it, changed or not, is not read.
    put(&folder.path, ACCEPTED, "sha256: 0\nnote: changed later\n");
    for role in ROLES {
        let run = prompt(&folder.path, role, &[]);
        assert_eq!(code(&run), Some(0), "{}: {}", role, text(&run.stderr));
    }
    // A tag whose lines are changed after it was signed is not an acceptance.
    let tag = acceptance_tags(&folder.path, "54").trim().to_string();
    let short = tag.strip_prefix("refs/tags/").unwrap().to_string();
    let raw = git_text(&folder.path, &["cat-file", "tag", &tag]).unwrap();
    let forged = raw.replace("Ada Lovelace", "Eve");
    let made = git_with(&folder.path, &["mktag"], &[], format!("{}\n", forged).as_bytes());
    assert!(made.status.success(), "{}", text(&made.stderr));
    let object = text(&made.stdout).trim().to_string();
    git(&folder.path, &["update-ref", &format!("refs/tags/{}", short), &object]);
    for role in ROLES {
        refused(&prompt(&folder.path, role, &[]), "is not accepted");
    }
}

#[test]
fn test_WB_TASK_13_the_planner_is_never_asked_for_an_acceptance() {
    let folder = set_up();
    // The planner is handed out only to a runner the organisation cleared for it (#93).
    let (_place, organisation) = cleared(&folder.path);
    let planner = |folder: &Path| {
        let mut args = vec!["planner", "54"];
        args.extend(REST);
        args.extend(["--runner", "claude-code"]);
        prompt_with(folder, &organisation, &args)
    };
    let run = planner(&folder.path);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    put(&folder.path, YML, GOOD);
    let run = planner(&folder.path);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
}

#[test]
fn test_WB_TASK_17_an_issue_with_no_file_is_handed_out_to_each_role_and_no_file_is_named() {
    // Was test_WB_TASK_14_an_issue_with_no_file_is_refused_with_the_file_named. Since #116 an issue with
    // no file is handed out.
    let folder = set_up();
    commit(&folder.path, &[".watchbill"]);
    for role in ROLES {
        for extra in [&[][..], &["--parts"], &["--stamp"]] {
            let run = prompt(&folder.path, role, extra);
            assert_eq!(code(&run), Some(0), "{} {:?}: {}", role, extra, text(&run.stderr));
            // No part of the plan's file is printed, whatever the role: its headings are only in that part (#227).
            for heading in ["## The interface", "## What you may change and read"] {
                assert!(
                    !text(&run.stdout).contains(heading),
                    "{} {:?}: {}",
                    role,
                    extra,
                    heading
                );
            }
            // The review's text names the plan's file as a file of the process, and says it is no finding (#227).
            assert!(
                role == "reviewer" && extra.is_empty() || !text(&run.stdout).contains(YML),
                "{} {:?}",
                role,
                extra
            );
            assert_eq!(text(&run.stderr), "", "{} {:?}", role, extra);
        }
    }
}

#[test]
fn test_WB_TASK_17_where_breakdown_is_not_written_no_file_is_needed() {
    // Was test_WB_TASK_14_where_breakdown_is_not_written_the_file_is_needed.
    let folder = set_up();
    let before = read(&config(&folder.path));
    assert!(!before.contains("breakdown"));
    let run = prompt(&folder.path, "coder", &[]);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
}

// test_WB_PROMPT_50_breakdown_none_means_no_file_is_needed_where_the_rule_table_lacks_the_breakdown is
// removed with `issue::file_needed`, which it called (#116). WB-PROMPT-50 is replaced by WB-TASK-17.

#[test]
fn test_WB_TASK_18_a_breakdown_that_is_not_none_is_refused_by_its_name() {
    // Was test_WB_TASK_14_a_breakdown_that_is_not_none_is_refused_by_its_name: any value is refused now.
    let folder = set_up();
    let mut yml = read(&config(&folder.path));
    yml.push_str("breakdown: sometimes\n");
    put(&folder.path, ".watchbill/watchbill.yml", &yml);
    commit_config(&folder.path);
    let run = prompt(&folder.path, "coder", &[]);
    refused(&run, "breakdown: sometimes");
    assert!(text(&run.stderr).contains("Remove the line"), "{}", text(&run.stderr));
}

#[test]
fn test_WB_TASK_18_breakdown_none_is_refused_for_each_role() {
    // Was test_WB_TASK_15_breakdown_none_is_refused_when_the_rule_table_holds_the_breakdown: refused
    // whatever the rule table holds.
    let folder = set_up();
    commit(&folder.path, &[".watchbill"]);
    let mut yml = read(&config(&folder.path));
    yml.push_str("breakdown: none\n");
    put(&folder.path, ".watchbill/watchbill.yml", &yml);
    commit_config(&folder.path);
    for role in ROLES {
        let run = prompt(&folder.path, role, &[]);
        refused(&run, "breakdown: none");
        assert!(text(&run.stderr).contains("Remove the line"), "{}", text(&run.stderr));
    }
}

#[test]
fn test_WB_TASK_16_wb_accept_says_that_the_acceptance_is_committed_alone_with_the_command() {
    // Since #404 the acceptance is a signed tag on the plan's ref and nothing is committed: the command said is the
    // push of that tag alone, after the acceptance.
    let folder = set_up();
    file_on_ref(&folder.path, "54", GOOD);
    let run = wb(&folder.path, &["accept", "54", "--no-commit"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let said = text(&run.stdout);
    let tag = acceptance_tags(&folder.path, "54").trim().to_string();
    assert!(said.contains(&format!("git push origin {}", tag)), "{}", said);
    assert!(!said.contains("git add") && !said.contains("git commit"), "{}", said);
    assert!(
        said.find("is accepted").unwrap() < said.find("git push").unwrap(),
        "{}",
        said
    );
}

#[test]
fn test_WB_TASK_18_wb_check_refuses_breakdown_none_and_any_other_value() {
    // Was test_WB_TASK_15_wb_check_refuses_breakdown_none_when_the_rule_table_holds_the_breakdown.
    let folder = set_up();
    assert_eq!(code(&wb(&folder.path, &["check"], "")), Some(0));
    let mut yml = read(&config(&folder.path));
    yml.push_str("breakdown: none\n");
    put(&folder.path, ".watchbill/watchbill.yml", &yml);
    commit_config(&folder.path);
    let run = wb(&folder.path, &["check"], "");
    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    let said = text(&run.stdout) + &text(&run.stderr);
    assert!(
        said.contains("breakdown: none") && said.contains("Remove the line"),
        "{}",
        said
    );
    let mut other = read(&config(&folder.path)).replace("breakdown: none", "breakdown: sometimes");
    other.push('\n');
    put(&folder.path, ".watchbill/watchbill.yml", &other);
    assert_eq!(code(&wb(&folder.path, &["check"], "")), Some(1));
}

#[test]
fn test_WB_TASK_17_with_no_file_requirements_is_the_numbered_requirements_of_the_issue_in_derive() {
    // Was test_WB_PROMPT_51_with_breakdown_none_and_no_file_requirements_is_the_numbered_requirements_of_the_issue.
    // Since #116 no line of `watchbill.yml` is needed for it.
    let folder = set_up();
    let root = folder.path.to_str().unwrap();
    let given = [("plan", "54".to_string()), ("branch", "plan-54".to_string())];
    let values = watchbill::prompt::derive(root, "coder", &given).expect("derive");
    let found = values
        .iter()
        .find(|(name, _)| *name == "requirements")
        .map(|(_, value)| value.as_str());
    assert_eq!(found, Some("the numbered requirements of plan 54"));
    let given = [
        ("plan", "54".to_string()),
        ("branch", "plan-54".to_string()),
        ("requirements", "R".to_string()),
    ];
    let values = watchbill::prompt::derive(root, "coder", &given).expect("derive");
    assert_eq!(values.iter().filter(|(name, _)| *name == "requirements").count(), 1);
    assert!(values.contains(&("requirements", "R".to_string())));
}

#[test]
fn test_WB_BUILD_38_wb_start_breakdown_is_not_a_role_and_ends_with_2() {
    // The role was called breakdown until revision 0.12.0 (#290); there is no deprecation, so the old name is
    // an unknown role, as any other.
    let folder = set_up();
    let run = wb(&folder.path, &["start", "breakdown", "54"], "");
    assert_eq!(code(&run), Some(2), "{}", text(&run.stderr));
    let said = text(&run.stderr);
    assert!(
        said.contains("'breakdown' is not a role of the revision: planner"),
        "{}",
        said
    );
    assert_eq!(text(&run.stdout), "");
}
