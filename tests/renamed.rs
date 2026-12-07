//! Every role is named for the one who does it (#406): planner, tester, coder, reviewer, fixer. What was written under
//! the old names, build, review and fix, is still read as the new, and `wb` takes no old name on its command line.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::PathBuf;

fn revision() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("share/watchbill/revision")
}

// ---- WB-ROLE-126: the new names everywhere ----

#[test]
fn test_WB_ROLE_126_the_revision_holds_a_prompt_for_the_coder_the_reviewer_and_the_fixer_and_none_under_the_old_names()
{
    let mut names: Vec<String> = fs::read_dir(revision().join("roles"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "coder.md",
            "fixer.md",
            "placeholders.md",
            "planner.md",
            "reviewer.md",
            "tester.md"
        ]
    );
}

#[test]
fn test_WB_ROLE_126_the_rule_table_and_the_model_table_name_the_new_roles() {
    let table = watchbill::rules::load_revision().unwrap();
    let roles: Vec<&str> = table.roles.keys().map(String::as_str).collect();
    assert_eq!(roles, ["coder", "fixer", "officer", "planner", "reviewer", "tester"]);
    let models: Vec<&str> = table.models.keys().map(String::as_str).collect();
    assert_eq!(models, ["coder", "fixer", "reviewer", "tester"]);
    assert_eq!(table.added_requirement_goes_to, ["tester", "coder"]);
    assert_eq!(table.roles["coder"].prompt, "roles/coder.md");
    assert_eq!(table.roles["reviewer"].prompt, "roles/reviewer.md");
    assert_eq!(table.roles["fixer"].prompt, "roles/fixer.md");
    for row in table.roles.values() {
        for old in ["build", "review", "fix"] {
            assert!(!row.may_not_also_hold.iter().any(|name| name == old), "{}", row.name);
        }
    }
}

#[test]
fn test_WB_ROLE_126_every_prompt_names_the_roles_by_their_new_names() {
    for role in ["planner", "tester", "coder", "reviewer", "fixer"] {
        let text = read(&revision().join(format!("roles/{}.md", role)));
        assert!(
            text.contains("(`planner`, `tester`, `coder`, `reviewer`, `fixer`)"),
            "{}",
            role
        );
        for old in [
            "`build`",
            "`review`",
            "`fix`",
            "{plan}.build",
            "{plan}.fix.",
            "[review] {plan}",
            "[fix] {plan}",
        ] {
            assert!(!text.contains(old), "{} names {}", role, old);
        }
    }
    let planner = read(&revision().join("roles/planner.md"));
    assert!(
        planner.contains("  coder: [<paths>]\n  reviewer: [<paths>]\n  fixer: [<paths>]\n"),
        "{}",
        planner
    );
}

#[test]
fn test_WB_ROLE_126_wb_start_list_names_the_new_roles() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let run = wb(&folder.path, &["start", "--list"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stdout), "planner\ntester\ncoder\nreviewer\nfixer\n");
}

// ---- WB-ROLE-127: what was written under the old names is read as the new ----

#[test]
fn test_WB_ROLE_127_a_stamp_or_a_marker_under_an_old_name_is_read_as_the_new() {
    assert_eq!(
        watchbill::starter::stamps_in("[stamp] build round 1\n[stamp] review round 1\n[stamp] fix round 1\n"),
        [
            ("coder".to_string(), 1),
            ("reviewer".to_string(), 1),
            ("fixer".to_string(), 1)
        ]
    );
    // A marker of either name takes back a stamp of either.
    assert_eq!(
        watchbill::starter::counted("[stamp] build round 1\n[stamp] reviewer round 1\n[revert] coder round 1\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        watchbill::starter::counted("[stamp] coder round 1\n[revert] build round 1\n"),
        Vec::<String>::new()
    );
    // The name `breakdown` stays as it was read before: no role.
    assert_eq!(
        watchbill::starter::stamps_in("[stamp] breakdown round 1\n"),
        [("breakdown".to_string(), 1)]
    );
}

#[test]
fn test_WB_ROLE_127_an_answer_that_names_an_old_role_waits_for_the_new_and_its_stamp_closes_it() {
    let lines = |given: &[&str]| -> Vec<String> { given.iter().map(|line| line.to_string()).collect() };
    assert_eq!(
        watchbill::answer::waits_for(
            "54",
            &lines(&["[questions] 54.build q1", "[answers] 54.build q1>build"])
        ),
        Some(("coder".to_string(), "54.build.q1".to_string()))
    );
    assert_eq!(
        watchbill::answer::waits_for("54", &lines(&["[answers] 54.review q1>fix", "[stamp] fixer round 1"])),
        None
    );
    assert_eq!(
        watchbill::answer::waits_for(
            "54",
            &lines(&["[answers] 54.reviewer q1>coder", "[stamp] build round 2"])
        ),
        None
    );
}

#[test]
fn test_WB_ROLE_127_a_plan_s_file_with_the_old_keys_of_reads_is_read_under_the_new_and_a_mix_is_refused() {
    let folder = folder();
    let file = |reads: &str| {
        format!(
            "issue: '54'\nfrom: 3f0c1d9e\nrequirements: []\ninterface: |\n  none\nchanges: [src/a.c]\nreads:\n{}existing_tests_changed: []\nquestions: []\n",
            reads
        )
    };
    let path = folder.path.join("54.yml");
    fs::write(&path, file("  tester: [t]\n  build: [b]\n  review: [r]\n  fix: [f]\n")).unwrap();
    let read = watchbill::issue::read(&path).unwrap();
    let want: Vec<(String, Vec<String>)> = [("tester", "t"), ("coder", "b"), ("reviewer", "r"), ("fixer", "f")]
        .iter()
        .map(|(role, path)| (role.to_string(), vec![path.to_string()]))
        .collect();
    assert_eq!(read.reads, want);

    fs::write(
        &path,
        file("  tester: [t]\n  coder: [b]\n  reviewer: [r]\n  fixer: [f]\n"),
    )
    .unwrap();
    assert_eq!(watchbill::issue::read(&path).unwrap().reads, want);

    fs::write(&path, file("  tester: [t]\n  coder: [b]\n  review: [r]\n  fix: [f]\n")).unwrap();
    let why = watchbill::issue::read(&path).unwrap_err();
    assert!(why.contains("coder"), "{}", why);
}

#[test]
fn test_WB_ROLE_127_the_roles_not_run_of_an_old_acceptance_of_the_work_are_read_under_the_new_names() {
    let record = format!(
        "commit: {}\nby: Ada <ada@example.org>\ntime: 2026-11-20T10:00:00Z\nnot run: review, fix\n",
        "a".repeat(40)
    );
    let read = watchbill::finished::parse(&record).unwrap();
    assert_eq!(read.not_run, ["reviewer", "fixer"]);
}

// ---- WB-ROLE-308: what was written under the old names is not read as the new (#656) ----

const NEW: [&str; 3] = ["coder", "reviewer", "fixer"];

#[test]
fn test_WB_ROLE_308_a_stamp_under_an_old_name_is_not_read_as_the_new() {
    let stamps = watchbill::starter::stamps_in("[stamp] build round 1\n[stamp] review round 1\n[stamp] fix round 1\n");
    assert!(
        !stamps.iter().any(|(role, _)| NEW.contains(&role.as_str())),
        "{:?}",
        stamps
    );
}

#[test]
fn test_WB_ROLE_308_a_marker_under_an_old_name_takes_back_no_stamp_of_the_new() {
    assert_eq!(
        watchbill::starter::counted("[stamp] coder round 1\n[revert] build round 1\n"),
        ["[stamp] coder round 1"]
    );
    assert_eq!(
        watchbill::starter::stamps_in("[stamp] reviewer round 1\n[revert] review round 1\n"),
        [("reviewer".to_string(), 1)]
    );
}

#[test]
fn test_WB_ROLE_308_an_answer_that_names_an_old_role_waits_for_no_new_role() {
    let lines = |given: &[&str]| -> Vec<String> { given.iter().map(|line| line.to_string()).collect() };
    let waits = watchbill::answer::waits_for(
        "54",
        &lines(&["[questions] 54.build q1", "[answers] 54.build q1>build"]),
    );
    assert!(
        !waits.as_ref().is_some_and(|(role, _)| NEW.contains(&role.as_str())),
        "{:?}",
        waits
    );
    // A stamp under an old name closes no answer that waits for the new.
    assert_eq!(
        watchbill::answer::waits_for(
            "54",
            &lines(&["[answers] 54.reviewer q1>coder", "[stamp] build round 2"])
        ),
        Some(("coder".to_string(), "54.reviewer.q1".to_string()))
    );
}

#[test]
fn test_WB_ROLE_308_a_plan_s_file_with_the_old_keys_of_reads_is_refused() {
    let folder = folder();
    let path = folder.path.join("54.yml");
    fs::write(
        &path,
        "issue: '54'\nfrom: 3f0c1d9e\nrequirements: []\ninterface: |\n  none\nchanges: [src/a.c]\nreads:\n  tester: [t]\n  build: [b]\n  review: [r]\n  fix: [f]\nexisting_tests_changed: []\nquestions: []\n",
    )
    .unwrap();
    let read = watchbill::issue::read(&path);
    assert!(read.is_err(), "{:?}", read.map(|file| file.reads));
}

#[test]
fn test_WB_ROLE_308_the_roles_not_run_of_an_old_acceptance_of_the_work_are_not_read_under_the_new_names() {
    let record = format!(
        "commit: {}\nby: Ada <ada@example.org>\ntime: 2026-11-20T10:00:00Z\nnot run: review, fix\n",
        "a".repeat(40)
    );
    let read = watchbill::finished::parse(&record);
    assert!(
        !read
            .as_ref()
            .is_some_and(|record| record.not_run.iter().any(|role| NEW.contains(&role.as_str()))),
        "{:?}",
        read.map(|record| record.not_run)
    );
}

// ---- WB-ROLE-130: an old name on the command line is used wrongly, naming the new ----

#[test]
fn test_WB_ROLE_130_wb_start_build_is_used_wrongly_and_names_coder() {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    for (old, new) in [("build", "coder"), ("review", "reviewer"), ("fix", "fixer")] {
        let run = wb(&folder.path, &["start", old, "209"], "");
        assert_eq!(code(&run), Some(2), "{}", old);
        let err = text(&run.stderr);
        assert!(
            err.contains(&format!("'{}' is the role {} since 0.13.0: use {}", old, new, new)),
            "{}",
            err
        );
        let run = wb(&folder.path, &["prompt", old, "209"], "");
        assert_eq!(code(&run), Some(2), "{}", old);
        assert!(
            text(&run.stderr).contains(&format!("use {}", new)),
            "{}",
            text(&run.stderr)
        );
    }
}
