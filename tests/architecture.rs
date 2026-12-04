//! The model of the architecture names the code as it is (#575, #576): each component of `docs/architecture/*.c4`
//! names its files under `paths`, each file it names is there, and each file of `src/` is named by one component.

#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The files each component of a model names, by the line it starts on, from every `paths [ '…', … ]`.
fn named_paths(model: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = model;
    while let Some(at) = rest.find("paths [") {
        let after = &rest[at + "paths [".len()..];
        let end = after.find(']').unwrap_or(after.len());
        for part in after[..end].split(',') {
            let part = part.trim();
            if let Some(path) = part.strip_prefix('\'').and_then(|p| p.strip_suffix('\'')) {
                found.push(path.to_string());
            }
        }
        rest = &after[end..];
    }
    found
}

fn model_text(root: &Path) -> String {
    let folder = root.join("docs/architecture");
    let mut text = String::new();
    let mut names: Vec<_> = fs::read_dir(&folder)
        .unwrap_or_else(|err| panic!("{}: {}", folder.display(), err))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "c4"))
        .collect();
    names.sort();
    for name in names {
        text.push_str(&fs::read_to_string(&name).unwrap());
        text.push('\n');
    }
    text
}

fn files_of_src(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &root.join("src"), &mut out);
    out.sort();
    out
}

/// What is wrong between a model and the files: a file of src/ no component names, a file named twice, a path named
/// that is not there.
fn faults(model: &str, files: &[String], exists: impl Fn(&str) -> bool) -> Vec<String> {
    let named = named_paths(model);
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for path in &named {
        *count.entry(path.as_str()).or_default() += 1;
    }
    let mut faults = Vec::new();
    for file in files {
        if !count.contains_key(file.as_str()) {
            faults.push(format!("{} belongs to no component", file));
        }
    }
    for (path, times) in &count {
        if *times > 1 {
            faults.push(format!("{} is named by {} components", path, times));
        }
        if !exists(path) {
            faults.push(format!("{} is named, and is not there", path));
        }
    }
    faults
}

#[test]
fn test_WB_CMD_107_the_model_names_every_file_of_src_once_and_nothing_that_is_not_there() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let faults = faults(&model_text(root), &files_of_src(root), |path| root.join(path).is_file());
    assert!(
        faults.is_empty(),
        "docs/architecture/ and src/ differ:\n{}",
        faults.join("\n")
    );
}

#[test]
fn test_WB_CMD_107_a_file_left_out_named_twice_or_gone_is_found() {
    let model = "a = component 'A' {\n  metadata {\n    paths ['src/a.rs', 'src/gone.rs']\n  }\n}\n\
                 b = component 'B' {\n  metadata {\n    paths ['src/a.rs']\n  }\n}\n";
    let files = ["src/a.rs".to_string(), "src/new.rs".to_string()];
    let found = faults(model, &files, |path| path != "src/gone.rs");
    assert_eq!(
        found,
        vec![
            "src/new.rs belongs to no component".to_string(),
            "src/a.rs is named by 2 components".to_string(),
            "src/gone.rs is named, and is not there".to_string(),
        ]
    );
}

// #578: what the code shows is what the model says.

/// The component of each file of `src/`, by the `paths` of the component that names it.
fn owners(model: &str) -> BTreeMap<String, String> {
    let mut owners = BTreeMap::new();
    let mut rest = model;
    while let Some(at) = rest.find(" = component '") {
        let name = rest[..at]
            .rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
            .next()
            .unwrap_or("")
            .to_string();
        let block = &rest[at..];
        let end = block[1..].find(" = component '").map(|e| e + 1).unwrap_or(block.len());
        for path in named_paths(&block[..end]) {
            owners.insert(path, name.clone());
        }
        rest = &block[1..];
    }
    owners
}

/// The names a `crate::` or `super::` path reaches: one, or each of a group in braces.
fn reached(after: &str) -> Vec<String> {
    let ident = |s: &str| -> String {
        s.trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
            .collect()
    };
    if let Some(group) = after.strip_prefix('{') {
        let (mut depth, mut current, mut out) = (0, String::new(), Vec::new());
        for c in group.chars() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    out.push(ident(&current));
                    break;
                }
                '}' => depth -= 1,
                ',' if depth == 0 => {
                    out.push(ident(&current));
                    current.clear();
                    continue;
                }
                _ => {}
            }
            current.push(c);
        }
        out
    } else {
        vec![ident(after)]
    }
}

/// The file a module path names: `src/a/b.rs`, `src/a/b/mod.rs`, then shorter.
fn file_of(segments: &[&str], owners: &BTreeMap<String, String>) -> Option<String> {
    for n in (1..=segments.len()).rev() {
        let base = format!("src/{}", segments[..n].join("/"));
        for candidate in [format!("{}.rs", base), format!("{}/mod.rs", base)] {
            if owners.contains_key(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// The uses between components that the code shows: (from, to), a component's use of itself left out.
fn uses_in_code(owners: &BTreeMap<String, String>, read: impl Fn(&str) -> String) -> BTreeSet<(String, String)> {
    let mut uses = BTreeSet::new();
    for (file, owner) in owners {
        let text: String = read(file)
            .lines()
            .map(|line| line.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
        let folder: Vec<&str> = file
            .trim_start_matches("src/")
            .rsplit_once('/')
            .map(|(f, _)| f.split('/').collect())
            .unwrap_or_default();
        for (word, from_super) in [("crate::", false), ("super::", true)] {
            let mut at = 0;
            while let Some(found) = text[at..].find(word) {
                let start = at + found;
                at = start + word.len();
                let before = text[..start].chars().last();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                for name in reached(&text[at..]) {
                    let mut segments: Vec<&str> = if from_super { folder.clone() } else { Vec::new() };
                    segments.extend(name.split("::").filter(|s| !s.is_empty()));
                    if let Some(target) = file_of(&segments, owners) {
                        if owners[&target] != *owner {
                            uses.insert((owner.clone(), owners[&target].clone()));
                        }
                    }
                }
            }
        }
    }
    uses
}

/// The uses between components that the model says: each `wb.<a> -> wb.<b>`.
fn uses_in_model(model: &str) -> BTreeSet<(String, String)> {
    model
        .lines()
        .filter_map(|line| {
            let (from, to) = line.trim().split_once("->")?;
            let from = from.trim().strip_prefix("wb.")?;
            let to = to.trim().strip_prefix("wb.")?.split_whitespace().next()?;
            Some((from.to_string(), to.to_string()))
        })
        .collect()
}

fn differences(code: &BTreeSet<(String, String)>, model: &BTreeSet<(String, String)>) -> Vec<String> {
    let mut out: Vec<String> = code
        .difference(model)
        .map(|(a, b)| format!("{} uses {} in the code, and the model has no such relationship", a, b))
        .collect();
    out.extend(
        model
            .difference(code)
            .map(|(a, b)| format!("the model says {} uses {}, and the code does not", a, b)),
    );
    out
}

/// The strings of every metadata list `<key> [ '…', … ]` of the model.
fn listed(model: &str, key: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let opening = format!("{} [", key);
    let mut rest = model;
    while let Some(at) = rest.find(&opening) {
        let after = &rest[at + opening.len()..];
        let end = after.find(']').unwrap_or(after.len());
        for part in after[..end].split(',') {
            if let Some(item) = part.trim().strip_prefix('\'').and_then(|p| p.strip_suffix('\'')) {
                out.insert(item.to_string());
            }
        }
        rest = &after[end..];
    }
    out
}

fn not_alike(what: &str, in_code: &BTreeSet<String>, in_model: &BTreeSet<String>) -> Vec<String> {
    let mut out: Vec<String> = in_code
        .difference(in_model)
        .map(|x| format!("the {} {} is not in the model", what, x))
        .collect();
    out.extend(
        in_model
            .difference(in_code)
            .map(|x| format!("the model names the {} {}, which the code has not", what, x)),
    );
    out
}

fn commands_of_layout(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("name: \"")?.split('"').next().map(String::from))
        .collect()
}

fn operations_of_adapters(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|l| l.starts_with('|') && !l.starts_with("|---"))
        .filter_map(|l| l.split('|').nth(2)?.split('`').nth(1).map(String::from))
        .collect()
}

fn crates_of_cargo(text: &str) -> BTreeSet<String> {
    let mut inside = false;
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[dependencies]";
            continue;
        }
        if inside && !line.starts_with('#') {
            if let Some((name, _)) = line.split_once('=') {
                out.insert(name.trim().to_string());
            }
        }
    }
    out
}

fn forms_of_golden(root: &Path) -> BTreeSet<String> {
    fs::read_dir(root.join("tests/golden"))
        .map(|d| {
            d.filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn crates_in_model(model: &str) -> BTreeSet<String> {
    model
        .lines()
        .filter_map(|l| l.trim().strip_prefix("crate '")?.strip_suffix('\'').map(String::from))
        .collect()
}

#[test]
fn test_WB_CMD_109_each_use_between_components_is_a_relationship_of_the_model_and_each_relationship_a_use() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let model = model_text(root);
    let owners = owners(&model);
    let code = uses_in_code(&owners, |file| fs::read_to_string(root.join(file)).unwrap_or_default());
    let found = differences(&code, &uses_in_model(&model));
    assert!(
        found.is_empty(),
        "the uses of the code and the model differ:\n{}",
        found.join("\n")
    );
}

#[test]
fn test_WB_CMD_109_a_use_the_model_lacks_and_a_relationship_the_code_lacks_are_found() {
    let model = "a = component 'A' {\n metadata {\n paths ['src/a.rs', 'src/x/one.rs']\n }\n}\n\
                 b = component 'B' {\n metadata {\n paths ['src/b.rs', 'src/x/two.rs']\n }\n}\n\
                 c = component 'C' {\n metadata {\n paths ['src/c.rs']\n }\n}\n\
                 wb.a -> wb.c 'uses'\n";
    let code = |file: &str| match file {
        "src/a.rs" => "use crate::{b::Thing, a};\n// crate::c in a comment is no use\n".to_string(),
        "src/x/one.rs" => "use super::two;\n".to_string(),
        _ => String::new(),
    };
    let owners = owners(model);
    let found = differences(&uses_in_code(&owners, code), &uses_in_model(model));
    assert_eq!(
        found,
        vec![
            "a uses b in the code, and the model has no such relationship".to_string(),
            "the model says a uses c, and the code does not".to_string(),
        ]
    );
}

#[test]
fn test_WB_CMD_111_each_command_of_the_layout_is_named_by_the_model() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let model = model_text(root);
    let found = not_alike(
        "command",
        &commands_of_layout(&fs::read_to_string(root.join("src/layout.rs")).unwrap()),
        &listed(&model, "commands"),
    );
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn test_WB_CMD_112_each_json_form_of_tests_golden_is_a_form_of_the_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = not_alike("JSON form", &forms_of_golden(root), &listed(&model_text(root), "forms"));
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn test_WB_CMD_113_each_operation_of_the_adapters_is_an_operation_of_the_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = not_alike(
        "adapter operation",
        &operations_of_adapters(&fs::read_to_string(root.join("docs/adapters.md")).unwrap()),
        &listed(&model_text(root), "operations"),
    );
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn test_WB_CMD_114_each_crate_wb_is_built_from_is_an_element_of_the_model() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = not_alike(
        "crate",
        &crates_of_cargo(&fs::read_to_string(root.join("Cargo.toml")).unwrap()),
        &crates_in_model(&model_text(root)),
    );
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn test_WB_CMD_111_to_114_a_command_a_form_an_operation_or_a_crate_not_in_the_model_is_found() {
    let model =
        "x = component 'X' {\n metadata {\n commands ['init']\n forms ['status']\n operations ['issue_text']\n }\n}\n\
                 y = library 'sha2' {\n metadata {\n crate 'sha2'\n }\n}\n";
    assert_eq!(
        not_alike(
            "command",
            &commands_of_layout("name: \"init\",\nname: \"plan\","),
            &listed(model, "commands")
        ),
        vec!["the command plan is not in the model".to_string()]
    );
    assert_eq!(
        not_alike(
            "adapter operation",
            &operations_of_adapters(
                "| Kind | Operation |\n|---|---|\n| tracker | `issue_text` |\n| ci | `change_checks` |\n"
            ),
            &listed(model, "operations")
        ),
        vec!["the adapter operation change_checks is not in the model".to_string()]
    );
    assert_eq!(
        not_alike("crate", &crates_of_cargo("[package]\nname = \"wb\"\n[dependencies]\nsha2 = \"0.10\"\nlexopt = \"0.3\"\n[dev-dependencies]\nzz = \"1\"\n"), &crates_in_model(model)),
        vec!["the crate lexopt is not in the model".to_string()]
    );
    let forms: BTreeSet<String> = ["status".to_string(), "log".to_string()].into();
    assert_eq!(
        not_alike("JSON form", &forms, &listed(model, "forms")),
        vec!["the JSON form log is not in the model".to_string()]
    );
}

/// The library element of each crate: `<id> = library '…' { … crate '<name>' … }`.
fn libraries(model: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut rest = model;
    while let Some(at) = rest.find(" = library '") {
        let id = rest[..at]
            .rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
            .next()
            .unwrap_or("")
            .to_string();
        let block = &rest[at..];
        let end = block[1..].find(" = ").map(|e| e + 1).unwrap_or(block.len());
        if let Some(name) = crates_in_model(&block[..end]).into_iter().next() {
            out.insert(name, id);
        }
        rest = &block[1..];
    }
    out
}

/// The uses of crates that the code shows: (component, library), from each `<crate>::` in a file.
fn crate_uses_in_code(
    owners: &BTreeMap<String, String>,
    libraries: &BTreeMap<String, String>,
    read: impl Fn(&str) -> String,
) -> BTreeSet<(String, String)> {
    let mut uses = BTreeSet::new();
    for (file, owner) in owners {
        let text = read(file);
        for (name, id) in libraries {
            let word = format!("{}::", name.replace('-', "_"));
            if text
                .lines()
                .any(|line| line.split("//").next().unwrap_or("").contains(&word))
            {
                uses.insert((owner.clone(), id.clone()));
            }
        }
    }
    uses
}

/// The uses of crates that the model says: each `wb.<a> -> <library>`.
fn crate_uses_in_model(model: &str, libraries: &BTreeMap<String, String>) -> BTreeSet<(String, String)> {
    let ids: BTreeSet<&String> = libraries.values().collect();
    model
        .lines()
        .filter_map(|line| {
            let (from, to) = line.trim().split_once("->")?;
            let from = from.trim().strip_prefix("wb.")?;
            let to = to.split_whitespace().next()?;
            ids.contains(&to.to_string())
                .then(|| (from.to_string(), to.to_string()))
        })
        .collect()
}

#[test]
fn test_WB_CMD_114_each_use_of_a_crate_is_a_relationship_of_the_model_and_each_relationship_a_use() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let model = model_text(root);
    let libraries = libraries(&model);
    let code = crate_uses_in_code(&owners(&model), &libraries, |file| {
        fs::read_to_string(root.join(file)).unwrap_or_default()
    });
    let found = differences(&code, &crate_uses_in_model(&model, &libraries));
    assert!(
        found.is_empty(),
        "the uses of crates in the code and the model differ:\n{}",
        found.join("\n")
    );
}

// #607: the repositories meet in the model only through a contract (WB-CMD-121).

/// The names the model imports from the projects `vscode` and `adapters`: each name of `import { a, b } from 'vscode'`.
fn imported_names(model: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in model.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("import {") else {
            continue;
        };
        let Some((list, from)) = rest.split_once('}') else {
            continue;
        };
        let from = from.trim().strip_prefix("from").unwrap_or("").trim();
        if from == "'vscode'" || from == "'adapters'" {
            names.extend(
                list.split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(String::from),
            );
        }
    }
    names
}

/// The ids of the elements `<id> = contract '…'` that a text defines.
fn contracts_of(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| {
            let (id, rest) = line.trim().split_once('=')?;
            let id = id.trim();
            let plain = !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || c == '_');
            (plain && rest.trim_start().starts_with("contract '")).then(|| id.to_string())
        })
        .collect()
}

/// The relationships of `model` with an end in an imported name (or an element under it), comments left out, and the
/// faults among them: each one whose other end is not a contract defined in `interfaces`.
/// Returns how many cross, and the faults, each naming both ends.
fn crossing_faults(model: &str, interfaces: &str) -> (usize, Vec<String>) {
    let imported = imported_names(model);
    let contracts = contracts_of(interfaces);
    let is_imported = |end: &str| imported.contains(end.split('.').next().unwrap_or(end));
    let (mut crossing, mut faults) = (0, Vec::new());
    for line in model.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let Some((from, rest)) = line.split_once("->") else {
            continue;
        };
        let from = from.trim();
        let to = rest.split_whitespace().next().unwrap_or("");
        if !(is_imported(from) || is_imported(to)) {
            continue;
        }
        crossing += 1;
        let ends = [from, to];
        if let Some(bad) = ends.iter().find(|end| !is_imported(end) && !contracts.contains(**end)) {
            faults.push(format!("{} -> {}: {} is no contract of interfaces.c4", from, to, bad));
        } else if is_imported(from) && is_imported(to) {
            faults.push(format!("{} -> {}: both ends are in another repository", from, to));
        }
    }
    (crossing, faults)
}

#[test]
fn test_WB_CMD_121_each_relationship_between_repositories_names_a_contract_of_interfaces_c4() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let interfaces_file = root.join("docs/architecture/interfaces.c4");
    let interfaces =
        fs::read_to_string(&interfaces_file).unwrap_or_else(|err| panic!("{}: {}", interfaces_file.display(), err));
    let (crossing, faults) = crossing_faults(&model_text(root), &interfaces);
    assert!(
        crossing > 0,
        "no relationship of docs/architecture/*.c4 crosses to the project vscode or adapters"
    );
    assert!(
        faults.is_empty(),
        "a relationship between repositories names no contract of interfaces.c4:\n{}",
        faults.join("\n")
    );
}

#[test]
fn test_WB_CMD_121_a_crossing_that_names_no_contract_of_interfaces_c4_is_found() {
    let interfaces = "jsonForms = contract 'JSON forms' {\n}\nadapterInterface = contract 'Adapter interface' {\n}\n";
    let model = "import { extension } from 'vscode'\n\
                 import { adaptersPackage, conform } from 'adapters'\n\
                 other = contract 'Defined outside interfaces.c4'\n\
                 extension.runner -> jsonForms 'runs wb and reads'\n\
                 extension.runner -> wb 'runs'\n\
                 extension.panel -> other 'reads'\n\
                 wb.prompts -> adaptersPackage 'uses'\n\
                 conform -> adapterInterface 'conforms to'\n\
                 // extension.runner -> wb 'a comment is no relationship'\n\
                 wb.cli -> wb.work 'uses'\n";
    let (crossing, faults) = crossing_faults(model, interfaces);
    assert_eq!(crossing, 5, "the crossings are counted: {:?}", faults);
    assert_eq!(faults.len(), 3, "{:?}", faults);
    assert!(
        faults[0].contains("extension.runner") && faults[0].contains("wb"),
        "{:?}",
        faults
    );
    assert!(
        faults[1].contains("extension.panel") && faults[1].contains("other"),
        "{:?}",
        faults
    );
    assert!(
        faults[2].contains("wb.prompts") && faults[2].contains("adaptersPackage"),
        "{:?}",
        faults
    );
}

#[test]
fn test_WB_CMD_121_a_model_with_no_crossing_relationship_is_counted_as_none() {
    let interfaces = "jsonForms = contract 'JSON forms' {\n}\n";
    let (crossing, faults) = crossing_faults(
        "wb.cli -> wb.work 'uses'\nimport { extension } from 'vscode'\n",
        interfaces,
    );
    assert_eq!((crossing, faults.len()), (0, 0));
}

#[test]
fn test_WB_CMD_121_the_imports_and_the_contracts_are_read_from_the_text() {
    let imports = "import { extension } from 'vscode'\nimport { adaptersPackage, conform } from 'adapters'\nimport { x } from 'other'\n";
    let expected: BTreeSet<String> = ["extension", "adaptersPackage", "conform"].map(String::from).into();
    assert_eq!(imported_names(imports), expected);
    let contracts: BTreeSet<String> = ["a", "b"].map(String::from).into();
    assert_eq!(
        contracts_of("a = contract 'A'\nb = contract 'B' {\n}\nc = component 'C'\n"),
        contracts
    );
}
