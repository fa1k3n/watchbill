//! The table of rules that decides the situation of a plan (#843): each rule names the row of `requirements/` it
//! implements, and no two rules name the same one.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use watchbill::status::rule_rows;

/// The rows of a file of `requirements/`, each ID with its status: the first and the last cell of a line of its table.
fn rows_of(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('|')?.strip_suffix('|'))
        .filter_map(|line| Some((line.split_once('|')?.0.trim(), line.rsplit_once('|')?.1.trim())))
        .filter(|(id, _)| id.starts_with("WB-"))
        .map(|(id, status)| (id.to_string(), status.to_string()))
        .collect()
}

/// Every row of `requirements/`. The README of the folder holds an example, which is no row.
fn rows() -> BTreeMap<String, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("requirements");
    let mut rows = BTreeMap::new();
    for entry in fs::read_dir(&folder).expect("requirements/ cannot be read") {
        let path = entry.expect("requirements/ cannot be read").path();
        if path.extension().is_some_and(|extension| extension == "md") && !path.ends_with("README.md") {
            let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {}", path.display(), error));
            rows.extend(rows_of(&text));
        }
    }
    rows
}

/// The IDs that a rule cannot implement, each with why.
fn no_row(named: &[&str], rows: &BTreeMap<String, String>) -> Vec<String> {
    named
        .iter()
        .filter_map(|id| match rows.get(*id).map(String::as_str) {
            None => Some(format!("{}: no row of requirements/", id)),
            Some("Deprecated") => Some(format!("{}: Deprecated", id)),
            Some(_) => None,
        })
        .collect()
}

/// The IDs that are there more than once, each named once.
fn twice<'a>(named: &[&'a str]) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::new();
    named.iter().copied().filter(|id| !seen.insert(*id)).collect()
}

#[test]
fn test_WB_CMD_402_each_rule_of_the_situation_names_a_row_that_applies() {
    let named = rule_rows();
    assert!(!named.is_empty(), "the table of the situation has no rule");
    let wrong = no_row(&named, &rows());
    assert!(
        wrong.is_empty(),
        "rules of the situation that name no row that applies:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn test_WB_CMD_402_a_rule_with_no_row_or_a_deprecated_one_is_found() {
    let text = "Text that names WB-XX-3.\n\n| ID | Requirement | Ver | Status |\n|---|---|---|---|\n\
                | WB-XX-1 | One, as WB-XX-4 was. | T | Implemented |\n| WB-XX-2 | Two. | T | Deprecated |\n";
    let rows = rows_of(text).into_iter().collect();
    assert_eq!(
        no_row(&["WB-XX-1", "WB-XX-2", "WB-XX-3", "WB-XX-4"], &rows),
        [
            "WB-XX-2: Deprecated",
            "WB-XX-3: no row of requirements/",
            "WB-XX-4: no row of requirements/"
        ]
    );
}

#[test]
fn test_WB_CMD_403_no_two_rules_of_the_situation_name_the_same_row() {
    let twice: Vec<&str> = twice(&rule_rows()).into_iter().collect();
    assert!(
        twice.is_empty(),
        "rows that two rules of the situation name:\n{}",
        twice.join("\n")
    );
}

#[test]
fn test_WB_CMD_403_each_row_named_twice_is_found() {
    let named = ["WB-XX-2", "WB-XX-1", "WB-XX-3", "WB-XX-1", "WB-XX-2", "WB-XX-1"];
    assert_eq!(twice(&named), BTreeSet::from(["WB-XX-1", "WB-XX-2"]));
}
