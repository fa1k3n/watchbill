//! The model of the architecture names the code as it is (#575, #576): each component of `docs/architecture/*.c4`
//! names its files under `paths`, each file it names is there, and each file of `src/` is named by one component.

#![allow(non_snake_case)]

use std::collections::BTreeMap;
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
