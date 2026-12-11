//! The findings of the reviewer and the fixups of the fixer (#406): each finding is named, and the fixer's round is
//! checked in code.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

use watchbill::findings::*;

#[test]
fn test_WB_ROLE_131_each_finding_is_named_plan_review_f_n() {
    let text = "1. must src/a.c:3 returns 0.\n   more of it\n2. note tests/a.rs is slow.\n3. open still open\nNot a finding.\n10. must: last\n";
    let found = findings_in(text);
    let names: Vec<String> = found.iter().map(|finding| finding.name("209")).collect();
    assert_eq!(
        names,
        ["209.review.f1", "209.review.f2", "209.review.f3", "209.review.f10"]
    );
    assert_eq!(found[0].text, "1. must src/a.c:3 returns 0.\n   more of it\n");
    assert_eq!(reviewer_line("209", "1", text), "[reviewer] 209 round 1 f1 f2 f3 f10");
    for not in ["1. fixed", "01. must", "1.must", " 1. must", "1. mustard", "x. must"] {
        assert!(findings_in(not).is_empty(), "{}", not);
    }
}

#[test]
fn test_WB_ROLE_131_the_findings_of_a_round_are_read_from_the_reviewer_s_comment_and_not_the_old_tag() {
    let bodies = vec![
        "[reviewer] 209 round 1 f1\n1. must a\n".to_string(),
        "[reviewer] 209 round 2 f2\n2. must b\n".to_string(),
        "[review] 209 round 2\n5. must e\n".to_string(),
        "[reviewer] 2090 round 1 f3\n3. must c\n".to_string(),
        "[fixer] 209 round 1\n209.review.f4: reason: x\n".to_string(),
    ];
    let numbers = |round: &str| -> Vec<u64> { of_round(&bodies, "209", round).iter().map(|f| f.number).collect() };
    assert_eq!(numbers("1"), [1]);
    assert_eq!(numbers("2"), [2]);
    assert!(numbers("3").is_empty());
}

// ---- WB-ROLE-310: the tags of a reviewer's and a fixer's comment of before 0.13.0 are not read (#656) ----

#[test]
fn test_WB_ROLE_310_a_reviewer_s_comment_under_the_old_tag_gives_no_finding() {
    let bodies = vec![
        "[review] 209 round 2\n2. must b\n".to_string(),
        "[review] 209 round 1 f1\n1. must a\n".to_string(),
    ];
    assert!(of_round(&bodies, "209", "1").is_empty());
    assert!(of_round(&bodies, "209", "2").is_empty());
    assert!(!is_review_of("[review] 209 round 2", "209", "2"));
    assert!(!is_review_of("[review] 209 round 1 f1", "209", "1"));
    assert!(is_review_of("[reviewer] 209 round 1 f1", "209", "1"));
}

#[test]
fn test_WB_ROLE_325_a_finding_with_neither_a_fixup_nor_a_reason_is_refused_naming_it() {
    let findings = findings_in("1. must src/a.c bad\n2. note src/b.c slow\n3. must src/c.c odd\n");
    let commits = vec![Commit {
        commit: "a".repeat(40),
        subject: "fixup: 209.review.f1".to_string(),
        files: vec!["src/a.c".to_string()],
    }];
    let answers = "209.review.f2: reason: it is fast enough, see src/b.c:4\n209.review.f3: reason:   \n";
    let refused = check("209", &findings, Some(answers), &commits, &[]).unwrap_err();
    assert_eq!(refused.len(), 1, "{:?}", refused);
    assert!(
        refused[0].starts_with("209.review.f3 has neither a fixup"),
        "{}",
        refused[0]
    );
    let answers = "209.review.f2: reason: fast\n209.review.f3: reason: not a fault\n";
    assert_eq!(check("209", &findings, Some(answers), &commits, &[]), Ok(Vec::new()));
}

#[test]
fn test_WB_ROLE_327_the_round_s_check_does_not_refuse_a_fixup_of_a_test_beside_one_whose_finding_names_it() {
    // Changed by #371 (WB-ROLE-327): the freeze refuses such a fixup (WB-VIEW-181), no longer the round's check.
    let findings = findings_in("1. must `src/a.c`: bad\n2. must tests/b.rs: weak\n");
    let tests = vec!["tests/a.rs".to_string(), "tests/b.rs".to_string()];
    let commits = vec![
        Commit {
            commit: "b".repeat(40),
            subject: "fixup: 209.review.f1".to_string(),
            files: vec!["src/a.c".to_string(), "tests/a.rs".to_string()],
        },
        Commit {
            commit: "c".repeat(40),
            subject: "fixup: 209.review.f2".to_string(),
            files: vec!["tests/b.rs".to_string()],
        },
    ];
    assert_eq!(check("209", &findings, None, &commits, &tests), Ok(Vec::new()));
}

#[test]
fn test_WB_ROLE_325_a_commit_that_is_no_fixup_of_a_finding_of_the_round_is_refused() {
    let findings = findings_in("1. must src/a.c bad\n");
    for subject in [
        "Mend it",
        "fixup: 209.review.f2",
        "fixup: 2091.review.f1",
        "fixup! 209.review.f1",
    ] {
        let commits = vec![Commit {
            commit: "d".repeat(40),
            subject: subject.to_string(),
            files: vec!["src/a.c".to_string()],
        }];
        let refused = check("209", &findings, Some("209.review.f1: reason: no\n"), &commits, &[]).unwrap_err();
        assert!(
            refused[0].contains("is not a fixup of a finding of this round"),
            "{}",
            subject
        );
    }
}

#[test]
fn test_WB_ROLE_326_a_fixup_beyond_its_finding_s_files_is_named() {
    let findings = findings_in("1. must src/a.c:3 bad\n");
    let commits = vec![Commit {
        commit: "e".repeat(40),
        subject: "fixup: 209.review.f1".to_string(),
        files: vec!["src/a.c".to_string(), "src/other.c".to_string(), "src/a.cc".to_string()],
    }];
    assert_eq!(
        check("209", &findings, None, &commits, &[]),
        Ok(vec![
            format!("beyond: 209.review.f1 {} src/other.c", "e".repeat(12)),
            format!("beyond: 209.review.f1 {} src/a.cc", "e".repeat(12)),
        ])
    );
}

#[test]
fn test_WB_ROLE_326_a_path_is_named_only_whole() {
    assert!(names_path("see src/a.c:3.", "src/a.c"));
    assert!(names_path("(`src/a.c`)", "src/a.c"));
    assert!(names_path("src/a.c", "src/a.c"));
    assert!(!names_path("see src/a.cc", "src/a.c"));
    assert!(!names_path("see xsrc/a.c", "src/a.c"));
    assert!(!names_path("see src/a.c/b", "src/a.c"));
}

// ---- The review of #438: where a finding ends, and an empty fixup ----

#[test]
fn test_WB_ROLE_325_a_finding_ends_at_the_next_numbered_line_of_any_kind() {
    let text = "1. fixed ok\n2. open src/a.c still wrong\n3. dismissed tests/guard.rs is right as it is\n";
    let found = findings_in(text);
    assert_eq!(found.len(), 1, "{:?}", found);
    assert_eq!(found[0].number, 2);
    assert_eq!(found[0].text, "2. open src/a.c still wrong\n");
    let commits = vec![Commit {
        commit: "f".repeat(40),
        subject: "fixup: 9.review.f2".to_string(),
        files: vec!["src/a.c".to_string(), "tests/guard.rs".to_string()],
    }];
    // Changed by #371 (WB-ROLE-327): the round's check refuses no test. That the file of the line after the finding is
    // no part of it shows in what is named beyond.
    assert_eq!(
        check("9", &found, None, &commits, &[]),
        Ok(vec![format!("beyond: 9.review.f2 {} tests/guard.rs", "f".repeat(12))])
    );
}

#[test]
fn test_WB_ROLE_325_text_after_the_last_finding_is_not_part_of_it() {
    let text = "1. must src/a.c:3 returns 0.\n   It should return 1, as\n   tests/a.rs says.\n\n   More of it, indented.\n\nWhat I ran: cargo test (tests/guard.rs).\n";
    let found = findings_in(text);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].text,
        "1. must src/a.c:3 returns 0.\n   It should return 1, as\n   tests/a.rs says.\n\n   More of it, indented.\n"
    );
    assert!(!names_path(&found[0].text, "tests/guard.rs"));
    // An unindented line, or a heading, ends it too.
    for text in [
        "1. must src/a.c bad\nWhat I ran: tests/guard.rs\n",
        "1. must src/a.c bad\n## Run\n  tests/guard.rs\n",
    ] {
        let found = findings_in(text);
        assert_eq!(found[0].text, "1. must src/a.c bad\n", "{}", text);
    }
}

#[test]
fn test_WB_ROLE_325_an_empty_fixup_does_not_answer_its_finding() {
    let findings = findings_in("1. must src/a.c bad\n");
    let commits = vec![Commit {
        commit: "e".repeat(40),
        subject: "fixup: 9.review.f1".to_string(),
        files: Vec::new(),
    }];
    let refused = check("9", &findings, None, &commits, &[]).unwrap_err();
    assert!(
        refused
            .iter()
            .any(|why| why.starts_with("9.review.f1 has neither a fixup")),
        "{:?}",
        refused
    );
}

#[test]
fn test_WB_ROLE_325_an_indented_numbered_line_or_heading_ends_a_finding_too() {
    for text in [
        "2. open src/a.c\n   3. dismissed tests/guard.rs is fine\n",
        "2. open src/a.c\n   ## Run tests/guard.rs\n",
    ] {
        let found = findings_in(text);
        assert_eq!(found.len(), 1, "{}", text);
        assert_eq!(found[0].text, "2. open src/a.c\n", "{}", text);
        assert!(!names_path(&found[0].text, "tests/guard.rs"), "{}", text);
    }
}

// ---- #371 (WB-ROLE-327): the freeze refuses a fixup of a tester's file, and the round's check no longer does ----

#[test]
fn test_WB_ROLE_327_the_round_s_check_neither_refuses_a_test_its_finding_does_not_name_nor_names_it_beyond() {
    let findings = findings_in("1. must `src/a.c`: bad\n");
    let tests = vec!["tests/a.rs".to_string()];
    let commits = vec![Commit {
        commit: "b".repeat(40),
        subject: "fixup: 209.review.f1".to_string(),
        files: vec![
            "src/a.c".to_string(),
            "tests/a.rs".to_string(),
            "src/other.c".to_string(),
        ],
    }];
    assert_eq!(
        check("209", &findings, None, &commits, &tests),
        Ok(vec![format!("beyond: 209.review.f1 {} src/other.c", "b".repeat(12))])
    );
}

#[test]
fn test_WB_ROLE_327_a_finding_with_neither_a_fixup_nor_a_reason_is_refused_naming_it() {
    // A guard: it holds before the change too.
    let findings = findings_in("1. must src/a.c bad\n2. note src/b.c slow\n");
    let commits = vec![Commit {
        commit: "a".repeat(40),
        subject: "fixup: 209.review.f1".to_string(),
        files: vec!["src/a.c".to_string()],
    }];
    let refused = check("209", &findings, None, &commits, &[]).unwrap_err();
    assert_eq!(refused.len(), 1, "{:?}", refused);
    assert!(
        refused[0].starts_with("209.review.f2 has neither a fixup"),
        "{}",
        refused[0]
    );
}
