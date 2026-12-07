//! The model of the project `watchbill` in an export of LikeC4 as JSON, its difference, its canonical form and hash,
//! and the strict reader of JSON: the library of the program `architecture` (#652), which runs in this repository's
//! CI. Moved from `wb`'s `tests/architecture_check.rs` (#579), each test renamed to the row that replaces its own.
//!
//! The exports are recorded in `tests/fixtures/`, made by LikeC4 1.61.1 (`npx likec4@1 export json --skip-layout -o
//! <file> <workspace>`): `single.json` of `docs/architecture/` of 3eeb0ca alone (one model), and `whole.json` of the
//! three repositories side by side as #607 has them (a list, one model for each project). The other four are exports
//! of copies of that workspace with one edit each: a component added under `wb`, the relationship `wb.cli -> wb.work`
//! taken away, the operation `issue_labels` added to the contract `adapterInterface`, and a text changed (the
//! description and title of `wb.cli`, the description of `jsonForms`, the title of `wb.cli -> wb.work`, and `captain
//! -> wb` moved to another file). No test runs LikeC4, and none asks anything of the network.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use architecture::{difference, model_of, Difference, Model};
use common::*;
use std::fs;

fn export(name: &str) -> String {
    fs::read_to_string(fixture(name)).unwrap()
}

fn model(name: &str) -> Model {
    model_of(&export(name), "watchbill").unwrap_or_else(|why| panic!("{}: {}", name, why))
}

fn between(base: &str, head: &str) -> Difference {
    difference(&model(base), &model(head))
}

fn strings(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

#[test]
fn test_WB_CMD_312_the_model_of_watchbill_is_read_from_one_model_and_from_a_list_of_models() {
    let single = model("single.json");
    let whole = model("whole.json");
    assert!(single.canonical().contains("element \"wb.cli\" \"component\"\n"));
    assert!(whole.canonical().contains("element \"wb.cli\" \"component\"\n"));
    // The other projects of the list are not taken: their elements are not in the model of watchbill.
    assert!(!whole.canonical().contains("\"extension.runner\" \"component\""));
    assert!(!whole.canonical().contains("element \"conform\""));
}

#[test]
fn test_WB_CMD_312_an_export_with_no_model_of_watchbill_or_two_is_refused() {
    let other = r#"{"projectId":"vscode","elements":{},"relations":{}}"#;
    let why = model_of(other, "watchbill").unwrap_err();
    assert!(why.contains("watchbill"), "{}", why);
    let none = r#"[{"projectId":"vscode","elements":{},"relations":{}}]"#;
    assert!(model_of(none, "watchbill").is_err());
    let twice = r#"[{"projectId":"watchbill","elements":{},"relations":{}},{"projectId":"watchbill","elements":{},"relations":{}}]"#;
    let why = model_of(twice, "watchbill").unwrap_err();
    assert!(why.contains("watchbill"), "{}", why);
}

#[test]
fn test_WB_CMD_312_an_element_with_no_kind_or_a_relationship_with_no_end_is_refused() {
    let no_kind = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","title":"A"}},"relations":{}}"#;
    assert!(model_of(no_kind, "watchbill").is_err());
    let no_end = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A"}},
        "relations":{"r":{"id":"r","source":{"model":"a"},"title":""}}}"#;
    assert!(model_of(no_end, "watchbill").is_err());
}

// ---- WB-CMD-313: what counts ----

#[test]
fn test_WB_CMD_313_the_same_export_makes_no_difference() {
    assert!(between("whole.json", "whole.json").is_empty());
    assert!(between("single.json", "single.json").is_empty());
}

#[test]
fn test_WB_CMD_313_a_component_added_is_the_one_change() {
    let found = between("whole.json", "component-added.json");
    assert_eq!(found.changes, strings(&["+ element \"wb.architecture\" \"component\""]));
    assert!(found.contracts.is_empty(), "{:?}", found.contracts);
}

#[test]
fn test_WB_CMD_313_a_relationship_taken_away_is_the_one_change() {
    let found = between("whole.json", "relationship-taken-away.json");
    assert_eq!(
        found.changes,
        strings(&["- relation \"watchbill\" \"wb.cli\" \"watchbill\" \"wb.work\" \"\""])
    );
    assert!(found.contracts.is_empty(), "{:?}", found.contracts);
    // The other way, it is added.
    let back = between("relationship-taken-away.json", "whole.json");
    assert_eq!(
        back.changes,
        strings(&["+ relation \"watchbill\" \"wb.cli\" \"watchbill\" \"wb.work\" \"\""])
    );
}

#[test]
fn test_WB_CMD_313_a_relationship_with_an_end_in_another_project_counts_with_that_project() {
    // #607 draws three relationships from the other projects to the contracts; the files it moves make no difference.
    let found = between("single.json", "whole.json");
    assert_eq!(
        found.changes,
        strings(&[
            "+ relation \"adapters\" \"adaptersPackage.adapters\" \"watchbill\" \"adapterInterface\" \"\"",
            "+ relation \"adapters\" \"conform\" \"watchbill\" \"adapterInterface\" \"\"",
            "+ relation \"vscode\" \"extension.runner\" \"watchbill\" \"jsonForms\" \"\"",
        ])
    );
    assert!(found.contracts.is_empty(), "{:?}", found.contracts);
}

#[test]
fn test_WB_CMD_313_a_kind_changed_and_a_relationship_there_twice_count_and_the_lines_are_in_order() {
    let base = r#"{"projectId":"watchbill","elements":{
        "a":{"id":"a","kind":"component","title":"A"},"b":{"id":"b","kind":"component","title":"B"}},
      "relations":{
        "r1":{"id":"r1","source":{"model":"a"},"target":{"model":"b"},"title":"uses"},
        "r2":{"id":"r2","source":{"model":"a"},"target":{"model":"b"},"title":"reads"},
        "r3":{"id":"r3","source":{"model":"b"},"target":{"model":"a"},"title":"calls","kind":"async"}}}"#;
    let head = r#"{"projectId":"watchbill","elements":{
        "a":{"id":"a","kind":"container","title":"A"},"b":{"id":"b","kind":"component","title":"B"}},
      "relations":{
        "r1":{"id":"r1","source":{"model":"a"},"target":{"model":"b"},"title":"uses"},
        "r3":{"id":"r3","source":{"model":"b"},"target":{"model":"a"},"title":"calls","kind":"sync"}}}"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert_eq!(
        found.changes,
        strings(&[
            "- element \"a\" \"component\"",
            "+ element \"a\" \"container\"",
            "- relation \"watchbill\" \"a\" \"watchbill\" \"b\" \"\"",
            "- relation \"watchbill\" \"b\" \"watchbill\" \"a\" \"async\"",
            "+ relation \"watchbill\" \"b\" \"watchbill\" \"a\" \"sync\"",
        ])
    );
}

// ---- WB-CMD-313: what does not count ----

#[test]
fn test_WB_CMD_313_a_description_a_title_and_a_move_to_another_file_make_no_difference() {
    // The bytes of the two exports differ: the texts, the ids of the relationships, the order and the files.
    assert_ne!(export("whole.json"), export("description-changed.json"));
    let found = between("whole.json", "description-changed.json");
    assert!(found.is_empty(), "{:?}", found);
}

#[test]
fn test_WB_CMD_313_a_change_in_another_project_alone_makes_no_difference() {
    let base = r#"[{"projectId":"vscode","elements":{"x":{"id":"x","kind":"component","title":"X"}},"relations":{}},
        {"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A"}},"relations":{}}]"#;
    let head = r#"[{"projectId":"vscode","elements":{"x":{"id":"x","kind":"container","title":"X"},
        "y":{"id":"y","kind":"component","title":"Y"}},"relations":{"r":{"id":"r","source":{"model":"x"},"target":{"model":"y"}}}},
        {"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A"}},"relations":{}}]"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert!(found.is_empty(), "{:?}", found);
}

#[test]
fn test_WB_CMD_313_the_metadata_technology_and_tags_of_an_element_that_is_no_contract_make_no_difference() {
    let base = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"A",
        "technology":"Rust","metadata":{"paths":["src/a.rs"]}}},"relations":{}}"#;
    let head = r#"{"projectId":"watchbill","elements":{"a":{"id":"a","kind":"component","title":"The A",
        "technology":"C","tags":["new"],"metadata":{"paths":["src/a.rs","src/b.rs"]}}},"relations":{}}"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert!(found.is_empty(), "{:?}", found);
}

// ---- WB-CMD-314: a contract changed, said apart ----

#[test]
fn test_WB_CMD_314_a_contract_changed_is_said_apart_from_the_other_changes() {
    let found = between("whole.json", "contract-changed.json");
    assert!(found.changes.is_empty(), "{:?}", found.changes);
    assert_eq!(
        found.contracts,
        strings(&["+ contract \"adapterInterface\" \"metadata\" \"operations\" \"issue_labels\""])
    );
}

#[test]
fn test_WB_CMD_314_a_contract_added_and_its_title_or_technology_changed_are_changes_of_a_contract() {
    let base = r#"{"projectId":"watchbill","elements":{
        "c":{"id":"c","kind":"contract","title":"C 1.0","technology":"docs/c.md","description":{"txt":"one"}}},
      "relations":{}}"#;
    let head = r#"{"projectId":"watchbill","elements":{
        "c":{"id":"c","kind":"contract","title":"C 2.0","technology":"docs/c2.md","description":{"txt":"two"}},
        "d":{"id":"d","kind":"contract","title":"D"}},
      "relations":{}}"#;
    let found = difference(
        &model_of(base, "watchbill").unwrap(),
        &model_of(head, "watchbill").unwrap(),
    );
    assert!(found.changes.is_empty(), "{:?}", found.changes);
    assert_eq!(
        found.contracts,
        strings(&[
            "- contract \"c\" \"technology\" \"docs/c.md\"",
            "+ contract \"c\" \"technology\" \"docs/c2.md\"",
            "- contract \"c\" \"title\" \"C 1.0\"",
            "+ contract \"c\" \"title\" \"C 2.0\"",
            "+ contract \"d\" \"title\" \"D\"",
            "+ element \"d\" \"contract\"",
        ])
    );
}

// ---- WB-CMD-315: the canonical form and its hash ----

#[test]
fn test_WB_CMD_315_the_canonical_form_is_one_line_for_each_thing_that_counts_its_fields_JSON_strings_sorted() {
    let export = r#"[{"projectId":"other","elements":{"x":{"id":"x","kind":"component","title":"X"}},"relations":{}},
      {"projectId":"watchbill","elements":{
        "a":{"id":"a","kind":"component","title":"A","description":{"txt":"text"},"technology":"Rust","metadata":{"paths":["src/a.rs"]}},
        "b":{"id":"b","kind":"contract","title":"B 1.0","technology":"docs/b.md","description":{"txt":"b"},
             "metadata":{"forms":["status","log"],"one":"x"}}},
      "relations":{
        "r1":{"id":"r1","source":{"model":"a"},"target":{"model":"b"},"title":"calls","kind":"async"},
        "r2":{"id":"r2","source":{"project":"other","model":"x"},"target":{"model":"b"},"title":""}},
      "views":{}}]"#;
    let found = model_of(export, "watchbill").unwrap();
    assert_eq!(
        found.canonical(),
        "contract \"b\" \"metadata\" \"forms\" \"log\"\n\
         contract \"b\" \"metadata\" \"forms\" \"status\"\n\
         contract \"b\" \"metadata\" \"one\" \"x\"\n\
         contract \"b\" \"technology\" \"docs/b.md\"\n\
         contract \"b\" \"title\" \"B 1.0\"\n\
         element \"a\" \"component\"\n\
         element \"b\" \"contract\"\n\
         relation \"other\" \"x\" \"watchbill\" \"b\" \"\"\n\
         relation \"watchbill\" \"a\" \"watchbill\" \"b\" \"async\"\n"
    );
    assert_eq!(found.hash(), hash_bytes(found.canonical().as_bytes()));
}

#[test]
fn test_WB_CMD_315_a_text_with_a_quote_or_a_line_feed_stays_in_its_one_line() {
    let export = r#"{"projectId":"watchbill","elements":{
        "c":{"id":"c","kind":"contract","title":"C \"1\"\nelement \"z\" \"component\""}},"relations":{}}"#;
    let found = model_of(export, "watchbill").unwrap();
    assert_eq!(
        found.canonical(),
        "contract \"c\" \"title\" \"C \\\"1\\\"\\nelement \\\"z\\\" \\\"component\\\"\"\n\
         element \"c\" \"contract\"\n"
    );
}

#[test]
fn test_WB_CMD_315_the_hash_of_the_recorded_models_and_two_exports_that_make_no_difference_give_one_hash() {
    assert_eq!(model("whole.json").hash(), WHOLE_HASH);
    assert_eq!(model("description-changed.json").hash(), WHOLE_HASH);
    assert_eq!(model("component-added.json").hash(), ADDED_HASH);
    assert_eq!(model("single.json").hash(), SINGLE_HASH);
    assert_ne!(model("contract-changed.json").hash(), WHOLE_HASH);
    assert_ne!(model("relationship-taken-away.json").hash(), WHOLE_HASH);
}

// ---- WB-CMD-318: the reader of JSON, strict and bounded ----

#[test]
fn test_WB_CMD_318_text_that_is_not_strict_JSON_is_refused() {
    let good = r#"{"projectId":"watchbill","elements":{},"relations":{}}"#;
    assert!(model_of(good, "watchbill").is_ok());
    for bad in [
        "",
        "{",
        r#"{"projectId":"watchbill","elements":{},"relations":{}} x"#,
        r#"{"projectId":"watchbill","elements":{},"relations":{},}"#,
        r#"{"projectId":"watchbill","projectId":"other","elements":{},"relations":{}}"#,
        "{\"projectId\":\"watchbill\",\"elements\":{},\"relations\":{},\"t\":\"a\u{1}b\"}",
        r#"{"projectId":"watchbill","elements":{},"relations":{},"t":"\x"}"#,
        r#"{"projectId":"watchbill","elements":{},"relations":{},"t":"\ud800"}"#,
        r#"{"projectId":"watchbill","elements":{},"relations":{},"n":01}"#,
        r#"{'projectId':'watchbill'}"#,
    ] {
        assert!(model_of(bad, "watchbill").is_err(), "taken: {:?}", bad);
    }
}

#[test]
fn test_WB_CMD_318_numbers_escapes_and_literals_where_they_do_not_count_are_read() {
    let export = r#"{"projectId":"watchbill","n":-1.5e3,"m":[0,15,true,false,null],"t":"café 😀 \/ \\",
        "elements":{"a":{"id":"a","kind":"component","title":"A","style":{"size":2}}},"relations":{}}"#;
    let found = model_of(export, "watchbill").unwrap();
    assert_eq!(found.canonical(), "element \"a\" \"component\"\n");
}

#[test]
fn test_WB_CMD_318_nesting_deeper_than_64_is_refused_and_64_is_read() {
    let deep = |depth: usize| {
        format!(
            "{{\"projectId\":\"watchbill\",\"elements\":{{}},\"relations\":{{}},\"v\":{}{}}}",
            "[".repeat(depth),
            "]".repeat(depth)
        )
    };
    // The object of the model is one level, so 63 arrays in it are 64.
    assert!(model_of(&deep(63), "watchbill").is_ok());
    assert!(model_of(&deep(64), "watchbill").is_err());
    assert!(model_of(&deep(100_000), "watchbill").is_err());
}
