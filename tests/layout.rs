//! The command layout (#171): every command exists, a planned one says its release and does nothing,
//! and `wb help` shows the groups.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;

const GROUPS: [(&str, &[&str]); 5] = [
    ("set up", &["init", "check", "doctor", "upgrade"]),
    ("work", &["plan", "accept", "start", "run"]),
    ("see", &["status", "view", "log", "answer"]),
    ("take back", &["clean"]),
    ("plumbing", &["prompt", "revision", "compare"]),
];

/// The commands not built yet: the command and the issue that builds it, and no release (#384). Only `run` is not built.
const PLANNED: [(&str, &str); 1] = [("run", "#183")];

fn built() -> Vec<&'static str> {
    let planned: Vec<&str> = PLANNED.iter().map(|row| row.0).collect();
    GROUPS
        .iter()
        .flat_map(|group| group.1.iter().copied())
        .filter(|name| !planned.contains(name))
        .collect()
}

#[test]
fn test_WB_CMD_2_a_planned_command_ends_with_2_and_writes_nothing() {
    for (name, _) in PLANNED {
        let folder = folder();
        for extra in [&[][..], &["--any", "thing"][..]] {
            let mut args = vec![name];
            args.extend_from_slice(extra);
            let run = wb(&folder.path, &args, "");

            assert_eq!(code(&run), Some(2), "{:?}", args);
            assert_eq!(text(&run.stdout), "", "{:?}", args);
            assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 0, "{:?}", args);
            // Nor the state folder.
            assert!(!std::path::Path::new(NO_STATE).exists(), "{:?}", args);
        }
    }
}

#[test]
fn test_WB_CMD_90_a_planned_command_says_its_issue_and_no_release_on_standard_error() {
    for (name, issue) in PLANNED {
        let folder = folder();
        let run = wb(&folder.path, &[name], "");

        assert_eq!(
            text(&run.stderr),
            format!("wb {} is not built yet ({})\n", name, issue),
            "{}",
            name
        );
    }
}

#[test]
fn test_WB_CMD_1_every_command_of_the_layout_is_known() {
    let folder = folder();
    for (_, names) in GROUPS {
        for name in names {
            let run = wb(&folder.path, &["help", name], "");
            assert_eq!(code(&run), Some(0), "{}: {}", name, text(&run.stderr));
        }
    }
    // A role is not a command, since `wb start <role>` (#175).
    let run = wb(&folder.path, &["tester"], "");
    assert_eq!(code(&run), Some(2));
}

#[test]
fn test_WB_CMD_4_help_holds_each_group_in_order_and_each_command_under_its_group() {
    let folder = folder();
    let run = wb(&folder.path, &["help"], "");
    let help = text(&run.stdout);

    assert_eq!(code(&run), Some(0));
    assert_eq!(text(&run.stderr), "");
    let mut from = 0;
    for (group, names) in GROUPS {
        let heading = format!("\n{}\n", group);
        let at = from
            + help[from..]
                .find(&heading)
                .unwrap_or_else(|| panic!("{}: {}", group, help));
        let start = at + heading.len();
        let end = help[start..].find("\n\n").map(|n| start + n).unwrap_or(help.len());
        let found: Vec<&str> = help[start..end]
            .lines()
            .map(|line| line.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(&found, names, "{}", group);
        from = end;
    }
}

#[test]
fn test_WB_CMD_96_help_names_the_issue_of_each_planned_command() {
    let folder = folder();
    let help = text(&wb(&folder.path, &["help"], "").stdout);
    let line_of = |name: &str| {
        help.lines()
            .find(|line| line.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("{}", name))
            .to_string()
    };

    for (name, issue) in PLANNED {
        let line = line_of(name);
        assert!(line.contains(&format!("(not built yet, {})", issue)), "{}", line);
        assert!(
            !line.contains("planned") && !line.contains("))"),
            "nested parentheses: {}",
            line
        );
    }
    for name in built() {
        let line = line_of(name);
        assert!(!line.contains("planned"), "{}", line);
    }
}

#[test]
fn test_WB_CMD_6_help_of_a_built_command_prints_its_usage_line_and_its_help() {
    let folder = folder();
    for name in built() {
        let run = wb(&folder.path, &["help", name], "");
        let help = text(&run.stdout);

        assert_eq!(code(&run), Some(0), "{}", name);
        assert!(help.starts_with("usage:\n"), "{}: {}", name, help);
        assert!(help.contains(&format!("\n  wb {}", name)), "{}: {}", name, help);
        assert!(help.contains(&format!("\n  {} ", name)), "{}: {}", name, help);
        // Not the help of another command.
        for other in built().into_iter().filter(|other| *other != name) {
            assert!(!help.contains(&format!("\n  {}  ", other)), "{} holds {}", name, other);
        }
    }
}

#[test]
fn test_WB_CMD_6_help_of_a_planned_command_prints_its_issue() {
    let folder = folder();
    for (name, issue) in PLANNED {
        let run = wb(&folder.path, &["help", name], "");

        assert_eq!(code(&run), Some(0), "{}", name);
        assert!(
            text(&run.stdout).contains(&format!("wb {} is not built yet ({})", name, issue)),
            "{}",
            name
        );
    }
}

#[test]
fn test_WB_CMD_7_help_of_a_command_that_is_not_known_ends_with_2() {
    let folder = folder();
    for word in ["nothing", "Init", "--version"] {
        let run = wb(&folder.path, &["help", word], "");

        assert_eq!(code(&run), Some(2), "{}", word);
        assert_eq!(text(&run.stdout), "", "{}", word);
        assert!(
            text(&run.stderr).starts_with(&format!("wb help: no command '{}'\n", word)),
            "{}",
            text(&run.stderr)
        );
    }
}

#[test]
fn test_WB_CMD_8_dash_dash_help_and_no_command_print_what_help_prints() {
    let folder = folder();
    let help = text(&wb(&folder.path, &["help"], "").stdout);

    for args in [&["--help"][..], &["-h"][..], &[][..]] {
        let run = wb(&folder.path, args, "");
        assert_eq!(text(&run.stdout), help, "{:?}", args);
        assert_eq!(text(&run.stderr), "", "{:?}", args);
        // `wb` with no command ends with 2, as before (#25).
        assert_eq!(code(&run), Some(if args.is_empty() { 2 } else { 0 }), "{:?}", args);
    }
}

#[test]
fn test_WB_CMD_9_the_usage_the_help_and_the_commands_come_from_one_list() {
    // Each built command has its usage line and its paragraph in the usage; no other command has.
    let usage = watchbill::USAGE;
    for name in built() {
        assert!(usage.contains(&format!("\n  wb {}", name)), "{}", name);
        assert!(usage.contains(&format!("\n  {} ", name)), "{}", name);
    }
    for line in usage.lines().filter(|line| line.starts_with("  wb ")) {
        let name = line.split_whitespace().nth(1).unwrap();
        assert!(name.starts_with("--") || built().contains(&name), "{}", line);
    }
    for (name, _) in PLANNED {
        assert!(!usage.contains(&format!("\n  wb {}", name)), "{}", name);
    }
    // The list in the library is the layout.
    let layout: Vec<(&str, Vec<&str>)> = watchbill::layout::GROUPS
        .iter()
        .map(|group| {
            (
                *group,
                watchbill::layout::COMMANDS
                    .iter()
                    .filter(|c| c.group == *group)
                    .map(|c| c.name)
                    .collect(),
            )
        })
        .collect();
    let expected: Vec<(&str, Vec<&str>)> = GROUPS.iter().map(|group| (group.0, group.1.to_vec())).collect();
    assert_eq!(layout, expected);
}

#[test]
fn test_WB_CMD_9_each_command_of_the_layout_that_is_built_has_an_arm_in_the_dispatch() {
    // A command that leaves the planned list without an arm must be seen here, not run another command.
    let planned: Vec<&str> = PLANNED.iter().map(|row| row.0).collect();
    for command in watchbill::layout::COMMANDS.iter() {
        let built = !watchbill::layout::PLANNED.iter().any(|row| row.0 == command.name);
        assert_eq!(built, watchbill::ARMS.contains(&command.name), "{}", command.name);
        assert_eq!(built, !planned.contains(&command.name), "{}", command.name);
    }
}

#[test]
fn test_WB_CMD_11_help_with_a_word_more_ends_with_2_and_names_it() {
    let folder = folder();
    for args in [
        &["help", "init", "extra"][..],
        &["help", "init", "--yes"][..],
        &["help", "nothing", "extra"][..],
    ] {
        let run = wb(&folder.path, args, "");

        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        let named = args[2];
        assert!(text(&run.stderr).contains(named), "{:?}: {}", args, text(&run.stderr));
    }
}

#[test]
fn test_WB_CMD_12_dash_dash_help_reads_the_word_after_it_as_help_does() {
    let folder = folder();
    let of_init = wb(&folder.path, &["help", "init"], "");
    for args in [&["--help", "init"][..], &["-h", "init"][..]] {
        let run = wb(&folder.path, args, "");
        assert_eq!(code(&run), Some(0), "{:?}", args);
        assert_eq!(text(&run.stdout), text(&of_init.stdout), "{:?}", args);
    }
    let run = wb(&folder.path, &["--help", "nothing"], "");
    assert_eq!(code(&run), Some(2));
    assert!(
        text(&run.stderr).starts_with("wb help: no command 'nothing'\n"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_CMD_13_help_of_help_prints_its_usage() {
    let folder = folder();
    let run = wb(&folder.path, &["help", "help"], "");

    assert_eq!(code(&run), Some(0));
    assert!(
        text(&run.stdout).starts_with("usage:\n  wb help"),
        "{}",
        text(&run.stdout)
    );
    assert_eq!(text(&run.stderr), "");
}

#[test]
fn test_WB_CMD_10_help_lists_status_in_the_group_see_and_help_status_prints_its_usage() {
    let folder = folder();
    let help = text(&wb(&folder.path, &["help"], "").stdout);
    let see = help.split("\nsee\n").nth(1).unwrap().split("\n\n").next().unwrap();
    assert!(
        see.lines().any(|line| line.split_whitespace().next() == Some("status")),
        "{}",
        see
    );

    let run = wb(&folder.path, &["help", "status"], "");
    assert_eq!(code(&run), Some(0));
    assert!(
        text(&run.stdout).contains("wb status [<plan>] [--stage <word>]"),
        "{}",
        text(&run.stdout)
    );
}

#[test]
fn test_WB_CMD_14_the_usage_names_each_built_command_once_at_the_start_of_a_line() {
    let usage = watchbill::USAGE;
    let lines: Vec<&str> = usage.lines().take_while(|line| !line.is_empty()).collect();
    for name in built() {
        let opens = lines
            .iter()
            .filter(|line| **line == format!("  wb {}", name) || line.starts_with(&format!("  wb {} ", name)))
            .count();
        assert_eq!(opens, 1, "{}: {}", name, usage);
    }
}

#[test]
fn test_WB_CMD_15_the_usage_lists_the_built_commands_in_the_order_of_help() {
    let usage = watchbill::USAGE;
    let listed: Vec<&str> = usage
        .lines()
        .take_while(|line| !line.is_empty())
        .filter(|line| line.starts_with("  wb "))
        .map(|line| line.split_whitespace().nth(1).unwrap())
        .filter(|name| !name.starts_with("--"))
        .collect();
    assert_eq!(listed, built(), "{}", usage);
}

// ---- WB-CMD-97: the README says what is built ----

fn readme() -> String {
    fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap()
}

#[test]
fn test_WB_CMD_97_the_status_line_names_the_version_and_the_built_commands() {
    let readme = readme();
    let status = readme
        .lines()
        .find(|line| line.starts_with("**Status: "))
        .expect("the README has no Status line");

    assert!(
        status.starts_with(&format!("**Status: {}.", env!("CARGO_PKG_VERSION"))),
        "{}",
        status
    );
    for name in built() {
        assert!(
            status.contains(&format!("`wb {}`", name)),
            "the Status line does not name wb {}",
            name
        );
    }
}

/// The versions that follow "planned for " on a line.
fn planned_for(line: &str) -> Vec<String> {
    line.split("planned for ")
        .skip(1)
        .map(|rest| {
            rest.split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .next()
                .unwrap_or("")
                .trim_end_matches('.')
                .to_string()
        })
        .filter(|word| word.contains('.'))
        .collect()
}

/// The releases that follow "planned for" in a text, its lines joined so that a wrapped line is seen.
fn named_releases(name: &str, text: &str) -> Vec<String> {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    planned_for(&joined)
        .into_iter()
        .map(|version| format!("{}: planned for {}", name, version))
        .collect()
}

#[test]
fn test_WB_CMD_91_the_README_the_words_the_man_pages_and_help_name_no_release_that_something_is_planned_for() {
    let mut found = named_releases("README.md and docs/", &manual());
    let words = fs::read_to_string(format!("{}/docs/words.md", env!("CARGO_MANIFEST_DIR"))).unwrap();
    found.extend(named_releases("docs/words.md", &words));
    let man = format!("{}/packaging/man", env!("CARGO_MANIFEST_DIR"));
    for entry in fs::read_dir(&man).unwrap() {
        let path = entry.unwrap().path();
        found.extend(named_releases(
            &path.display().to_string(),
            &fs::read_to_string(&path).unwrap(),
        ));
    }
    let folder = folder();
    for args in [&["help"][..], &["--help"][..]] {
        found.extend(named_releases(
            &format!("wb {}", args.join(" ")),
            &text(&wb(&folder.path, args, "").stdout),
        ));
    }
    for (_, names) in GROUPS {
        for name in names {
            let run = wb(&folder.path, &["help", name], "");
            found.extend(named_releases(&format!("wb help {}", name), &text(&run.stdout)));
        }
    }
    for (name, _) in PLANNED {
        found.extend(named_releases("wb run", &text(&wb(&folder.path, &[name], "").stderr)));
    }
    assert!(found.is_empty(), "{:#?}", found);
}

#[test]
fn test_WB_CMD_91_a_line_planned_for_a_release_is_seen() {
    // The probe: the line the README had before #357, and a word that is no release.
    assert_eq!(planned_for("#83, planned for 0.12.0)."), vec!["0.12.0".to_string()]);
    assert_eq!(
        planned_for("`run` (planned for 0.13.0, #183)"),
        vec!["0.13.0".to_string()]
    );
    assert!(planned_for("planned for the officer, #86").is_empty());
    // A line that wraps between the words and the release.
    assert_eq!(
        named_releases("probe", "run is planned for\n    0.13.0 (#183)"),
        vec!["probe: planned for 0.13.0".to_string()]
    );
}

// ---- WB-CMD-98 and WB-CMD-99: docs/map.md names every file of src/ and tests/, and only those ----

/// The folders whose files the map may name by the folder alone (#455).
const NAMED_BY_FOLDER: [&str; 3] = ["tests/common/", "tests/fixtures/", "tests/golden/"];

/// The text of docs/map.md, or a plain failure where it is not there.
fn map_text() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/map.md");
    match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!(
            "docs/map.md cannot be read ({}): the map of the code is not there",
            error
        ),
    }
}

/// The words the map writes in backticks, line by line, outside fenced blocks.
fn backticked(map: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut fenced = false;
    for line in map.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        names.extend(line.split('`').skip(1).step_by(2).map(|name| name.to_string()));
    }
    names
}

/// Every file below `src/` and `tests/`, as a path from the root of the repository, sorted.
fn repository_files(root: &std::path::Path) -> Vec<String> {
    fn walk(root: &std::path::Path, folder: &str, files: &mut Vec<String>) {
        let entries =
            fs::read_dir(root.join(folder)).unwrap_or_else(|error| panic!("{} cannot be read: {}", folder, error));
        for entry in entries {
            let entry = entry.unwrap_or_else(|error| panic!("{} cannot be read: {}", folder, error));
            let name = format!("{}/{}", folder, entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                walk(root, &name, files);
            } else {
                files.push(name);
            }
        }
    }
    let mut files = Vec::new();
    for folder in ["src", "tests"] {
        walk(root, folder, &mut files);
    }
    files.sort();
    files
}

/// The files the map does not name: by their path, or by a folder of NAMED_BY_FOLDER that holds them.
fn left_out(map: &str, files: &[String]) -> Vec<String> {
    let names = backticked(map);
    let named = |name: &str| names.iter().any(|written| written == name);
    files
        .iter()
        .filter(|file| {
            !named(file)
                && !NAMED_BY_FOLDER
                    .iter()
                    .any(|folder| file.starts_with(folder) && named(folder))
        })
        .cloned()
        .collect()
}

/// The names the map writes under `src/` or `tests/` that are neither a file nor a folder below the root.
fn not_there(map: &str, root: &std::path::Path) -> Vec<String> {
    backticked(map)
        .into_iter()
        .filter(|name| name.starts_with("src/") || name.starts_with("tests/"))
        .filter(|name| !root.join(name).exists())
        .collect()
}

#[test]
fn test_WB_CMD_98_the_map_names_every_file_of_src_and_tests() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let missing = left_out(&map_text(), &repository_files(root));
    assert!(
        missing.is_empty(),
        "docs/map.md does not name these files:\n{}",
        missing.join("\n")
    );
}

#[test]
fn test_WB_CMD_98_a_file_left_out_of_the_map_is_found() {
    let map = "- `src/lib.rs`: the library.\n- `tests/fixtures/`: the files the tests read.\n- `tests/common/`.\n";
    let files = [
        "src/lib.rs".to_string(),
        "src/main.rs".to_string(),
        "tests/common/mod.rs".to_string(),
        "tests/fixtures/small/a".to_string(),
        "tests/golden/view/one.json".to_string(),
    ];
    assert_eq!(
        left_out(map, &files),
        vec!["src/main.rs".to_string(), "tests/golden/view/one.json".to_string()]
    );
    // A folder outside NAMED_BY_FOLDER does not stand for its files, and a fenced block names nothing.
    let map = "`src/command/`\n```\n`src/main.rs`\n```\n";
    let files = ["src/command/check.rs".to_string(), "src/main.rs".to_string()];
    assert_eq!(left_out(map, &files), files.to_vec());
}

#[test]
fn test_WB_CMD_99_the_map_names_no_file_that_is_not_there() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let gone = not_there(&map_text(), root);
    assert!(
        gone.is_empty(),
        "docs/map.md names what is not there:\n{}",
        gone.join("\n")
    );
}

#[test]
fn test_WB_CMD_99_a_name_in_the_map_that_is_not_there_is_found() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let map = "`src/lib.rs`, `src/nothing.rs`, `src/command/`, `tests/layout.rs`, `wb view`, `docs/nothing.md`";
    assert_eq!(not_there(map, root), vec!["src/nothing.rs".to_string()]);
}

// ---- #658: `wb checkout` is cut; a person reads a plan's ref with `git log refs/watchbill/plans/<plan>` ----

#[test]
fn test_WB_CMD_331_checkout_and_revert_are_no_command_end_with_2_and_name_no_wb_checkout() {
    for args in [
        &["checkout"][..],
        &["checkout", "54", "0123abcd"][..],
        &["checkout", "--change", "7", "reviewer.1"][..],
        &["revert"][..],
        &["revert", "54", "coder"][..],
    ] {
        let folder = folder();
        let run = wb(&folder.path, args, "");

        assert_eq!(code(&run), Some(2), "{:?}", args);
        assert_eq!(text(&run.stdout), "", "{:?}", args);
        let err = text(&run.stderr);
        assert!(
            err.starts_with(&format!("wb: no command '{}'", args[0])),
            "{:?}: {}",
            args,
            err
        );
        assert!(err.contains("usage: wb <command>"), "{:?}: {}", args, err);
        assert!(!err.contains("wb checkout"), "{:?}: {}", args, err);
        assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 0, "{:?}", args);
    }
}

#[test]
fn test_WB_CMD_332_the_help_the_usage_the_completion_and_the_man_pages_name_no_checkout_command() {
    let folder = folder();
    let help = text(&wb(&folder.path, &["help"], "").stdout);
    assert!(
        !help.lines().any(|line| line.trim_start().starts_with("checkout ")),
        "{}",
        help
    );
    let run = wb(&folder.path, &["help", "checkout"], "");
    assert_eq!(code(&run), Some(2), "{}", text(&run.stdout));
    assert!(
        !watchbill::USAGE
            .lines()
            .any(|line| line.trim_start().starts_with("wb checkout")),
        "{}",
        watchbill::USAGE
    );
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let completion = read(&root.join("packaging/wb.bash"));
    let commands = completion
        .lines()
        .find(|line| line.starts_with("_wb_commands=\""))
        .unwrap_or_else(|| panic!("{}", completion));
    assert!(
        !commands
            .split(|c: char| c == '"' || c.is_whitespace())
            .any(|word| word == "checkout"),
        "{}",
        commands
    );
    assert!(!root.join("packaging/man/wb-checkout.1").exists(), "wb-checkout.1");
    let spec = read(&root.join("packaging/watchbill.spec"));
    assert!(!spec.contains("wb-checkout"), "the spec names wb-checkout");
    let page = read(&root.join("packaging/man/wb.1")).replace("\\-", "-");
    assert!(!page.contains("wb-checkout"), "wb.1 names wb-checkout");
}

#[test]
fn test_WB_REVERT_191_the_readme_and_the_words_name_no_wb_checkout_and_say_git_log_of_the_plan_s_ref() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let readme = manual();
    assert!(!readme.contains("wb checkout"), "the README names wb checkout");
    assert!(
        readme.contains("git log refs/watchbill/plans/<plan>"),
        "the README does not say git log refs/watchbill/plans/<plan>"
    );
    let words = read(&root.join("docs/words.md"));
    assert!(!words.contains("wb checkout"), "docs/words.md names wb checkout");
    assert!(
        !words.contains("| `checkout` |"),
        "docs/words.md has a row for the word checkout"
    );
}

// ---- WB-CMD-350: the README is a short introduction, and links each part of the manual (#777) ----

#[test]
fn test_WB_CMD_350_the_readme_is_short_and_links_each_part_of_the_manual() {
    let readme = readme();
    let lines = readme.lines().count();
    assert!(lines <= 150, "the README has {} lines, more than 150", lines);
    for heading in [
        "## What it is",
        "## Who it is for",
        "## One piece of work",
        "## Installing it",
        "## Read on",
    ] {
        assert!(
            readme.lines().any(|line| line == heading),
            "the README has no {}",
            heading
        );
    }
    let read_on = &readme[readme.find("## Read on").unwrap()..];
    for part in MANUAL {
        assert!(
            read_on.contains(&format!("]({})", part)),
            "Read on does not link {}",
            part
        );
    }
    assert!(
        readme.contains("dnf install"),
        "the README does not say how to install with dnf"
    );
    for command in [
        "wb plan -b",
        "wb start planner",
        "wb accept",
        "wb start tester",
        "wb start coder",
        "wb start reviewer",
        "wb start fixer",
    ] {
        assert!(readme.contains(command), "the flow of the README has no {}", command);
    }
}

// ---- WB-PUSH-201: the README's flow opens the change with the commands the coder's last lines print (#781) ----

/// The commands `wb` prints after the coder for the branch `plan-fixes`: the push, and the `draft_change` that
/// `wb init` writes for the repository on GitHub the manual takes as its example.
fn printed_after_the_coder() -> Vec<String> {
    let folder = repository(Some("https://github.com/example/brake-controller.git"));
    assert_eq!(code(&wb(&folder.path, &["init", "--yes"], "")), Some(0));
    commit_config_alone(&folder.path);
    let mut said = Vec::new();
    watchbill::push::say_commands(
        "wb start",
        "coder",
        folder.path.to_str().unwrap(),
        "plan-fixes",
        &mut said,
    );
    let said = text(&said);
    let commands: Vec<String> = said
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .map(String::from)
        .collect();
    assert_eq!(commands.len(), 2, "the push and draft_change: {}", said);
    commands
}

/// What is wrong with how a flow opens the change. Each command that is not of `wb` is one of `printed`. Between the
/// coder and the reviewer stand all of `printed`, in order, or no command and words that say the step.
fn faults_of_the_change_step(flow: &str, printed: &[String]) -> Vec<String> {
    let command = |line: &str| line.split(" #").next().unwrap().trim().to_string();
    let is_other = |line: &str| !line.is_empty() && !line.starts_with('#') && !line.starts_with("wb ");
    let mut faults: Vec<String> = flow
        .lines()
        .map(command)
        .filter(|line| is_other(line) && !printed.contains(line))
        .map(|line| format!("wb does not print: {}", line))
        .collect();
    let rest = printed
        .iter()
        .fold(flow.to_string(), |rest, line| rest.replace(line, ""));
    if rest.contains("gh pr create") {
        faults.push("a bare gh pr create".to_string());
    }
    let coder = flow.find("wb start coder").expect("the flow has no coder");
    let reviewer = flow.find("wb start reviewer").expect("the flow has no reviewer");
    let step = &flow[coder..reviewer];
    let shown: Vec<String> = step.lines().map(command).filter(|line| is_other(line)).collect();
    if shown.is_empty() {
        if !step.contains("opens the change") {
            faults.push("nothing says that a person opens the change".to_string());
        }
    } else if shown != printed {
        faults.push(format!("the step shows {:?}, and wb prints {:?}", shown, printed));
    }
    faults
}

#[test]
fn test_WB_PUSH_201_the_flow_of_the_readme_opens_the_change_with_the_commands_wb_prints() {
    let readme = readme();
    let piece = &readme[readme.find("## One piece of work").unwrap()..];
    let flow = piece.split("```").nth(1).expect("no flow under One piece of work");
    let flow = flow.strip_prefix("sh\n").expect("the flow is not a block of sh");

    let faults = faults_of_the_change_step(flow, &printed_after_the_coder());

    assert!(faults.is_empty(), "the flow of the README:\n{}", faults.join("\n"));
}

#[test]
fn test_WB_PUSH_201_a_bare_command_is_seen_and_the_printed_ones_or_words_hold() {
    let printed = printed_after_the_coder();
    let faults = |step: &str| {
        let flow = format!(
            "wb start coder 3f2a9c8   # the code\n{}\nwb start reviewer 3f2a9c8\n",
            step
        );
        faults_of_the_change_step(&flow, &printed)
    };

    assert_eq!(faults(&printed.join("   # a person runs it\n")), Vec::<String>::new());
    assert_eq!(
        faults("# a person pushes the branch and opens the change"),
        Vec::<String>::new()
    );
    // The lines the README had before #781, a command of another git server, a bare one in words, and no step.
    for step in [
        "git push -u origin plan-fixes\ngh pr create --head plan-fixes   # opens the change",
        "glab mr create --source-branch plan-fixes   # opens the change",
        "# a person opens the change with gh pr create",
        "",
    ] {
        assert!(!faults(step).is_empty(), "{:?}", step);
    }
}

// ---- WB-CMD-351: no link of a Markdown file points at a file or a heading that is not there (#777) ----

/// The anchors GitHub makes of the headings of a Markdown text, outside fenced blocks.
fn anchors(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if fenced || hashes == 0 || hashes > 6 || !line[hashes..].starts_with(' ') {
            continue;
        }
        let slug: String = line[hashes..]
            .trim()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let seen = counts.entry(slug.clone()).or_insert(0);
        found.push(if *seen == 0 { slug } else { format!("{}-{}", slug, seen) });
        *seen += 1;
    }
    found
}

/// The targets of the links `](…)` of a Markdown text, outside fenced blocks and code spans.
fn link_targets(text: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let plain: String = line.split('`').step_by(2).collect::<Vec<_>>().join("");
        let mut rest = plain.as_str();
        while let Some(at) = rest.find("](") {
            let after = &rest[at + 2..];
            let end = after
                .find(|c: char| c == ')' || c.is_whitespace())
                .unwrap_or(after.len());
            targets.push(after[..end].to_string());
            rest = &after[end..];
        }
    }
    targets
}

/// Every link to a file of the repository that names no file there, or a heading the file has not.
fn broken_links(root: &std::path::Path, files: &[String]) -> Vec<String> {
    let mut broken = Vec::new();
    for file in files {
        let path = root.join(file);
        let text = read(&path);
        for target in link_targets(&text) {
            let scheme = target.split(':').next().unwrap_or("");
            if target.contains(':') && !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            let (place, anchor) = match target.split_once('#') {
                Some((place, anchor)) => (place, Some(anchor)),
                None => (target.as_str(), None),
            };
            let goal = if place.is_empty() {
                path.clone()
            } else {
                path.parent().unwrap().join(place)
            };
            if !goal.exists() {
                broken.push(format!("{}: {}: no such file", file, target));
                continue;
            }
            if let Some(anchor) = anchor {
                if goal.extension().is_some_and(|e| e == "md") && !anchors(&read(&goal)).iter().any(|a| a == anchor) {
                    broken.push(format!("{}: {}: no such heading", file, target));
                }
            }
        }
    }
    broken
}

/// The Markdown files git holds in this checkout, with those not yet added.
fn markdown_files(root: &std::path::Path) -> Vec<String> {
    let out = std::process::Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "*.md"])
        .current_dir(root)
        .output()
        .unwrap();
    let listed: Vec<String> = text(&out.stdout)
        .lines()
        .filter(|f| root.join(f).exists())
        .map(String::from)
        .collect();
    if !listed.is_empty() {
        return listed;
    }
    // Outside a checkout, as in the %check of the RPM, built from the tarball: the files of the tree, but
    // those that the build makes (target/, build/, and manual/, the copy of the manual that %install makes).
    let mut found = Vec::new();
    markdown_under(root, root, &mut found);
    found.sort();
    found
}

/// The Markdown files under a folder, by their paths from the root, but in the folders a build makes.
fn markdown_under(root: &std::path::Path, folder: &std::path::Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if path.is_dir() {
            let made = folder == root && ["target", "build", "manual", ".git"].contains(&name.as_str());
            if !made {
                markdown_under(root, &path, found);
            }
        } else if name.ends_with(".md") {
            found.push(path.strip_prefix(root).unwrap().to_string_lossy().to_string());
        }
    }
}

#[test]
fn test_WB_CMD_351_no_link_of_a_markdown_file_points_at_a_file_or_a_heading_that_is_not_there() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = markdown_files(root);
    assert!(files.iter().any(|f| f == "README.md"), "{:?}", files);
    let broken = broken_links(root, &files);
    assert!(broken.is_empty(), "{:#?}", broken);
}

#[test]
fn test_WB_CMD_351_a_link_to_a_heading_that_is_gone_is_seen() {
    let folder = folder();
    put(
        &folder.path,
        "a.md",
        "# A\n\n## The view\n\n## The view\n\n[b](b.md#gone) [c](#the-view-1) `[d](#no)` [e](https://x.org/#y)\n",
    );
    put(
        &folder.path,
        "b.md",
        "# B\n\n```\n## gone\n```\n\n[a](a.md#the-view) [n](nothing.md)\n",
    );
    let files = ["a.md".to_string(), "b.md".to_string()];
    assert_eq!(
        broken_links(&folder.path, &files),
        vec![
            "a.md: b.md#gone: no such heading".to_string(),
            "b.md: nothing.md: no such file".to_string()
        ]
    );
    assert_eq!(
        anchors("## What #633 cut\n## The plan's file\n## Before you start: signing"),
        vec!["what-633-cut", "the-plans-file", "before-you-start-signing"]
    );
}

// ---- WB-CMD-353: a text of wb sends a person to a part of the manual as installed, not the README (#777) ----

/// The files of a folder and of the folders under it.
fn files_under(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push(path);
        }
    }
    found
}

#[test]
fn test_WB_CMD_353_no_text_of_wb_says_see_the_readme_and_each_names_a_part_the_package_installs() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut named = 0;
    for path in files_under(&root.join("src")) {
        let source = read(&path);
        assert!(
            !source.contains("see the README"),
            "{} says see the README",
            path.display()
        );
        for (at, _) in source.match_indices("(see /usr/share/doc/watchbill/docs/") {
            let rest = &source[at + "(see /usr/share/doc/watchbill/".len()..];
            let part = &rest[..rest.find(',').unwrap()];
            let section = &rest[part.len() + 2..rest.find(')').unwrap()];
            let text = read(&root.join(part));
            assert!(
                text.lines().any(|line| line.trim_start_matches('#').trim() == section
                    || line.starts_with(&format!("- **{}", section))),
                "{}: {} has no section {}",
                path.display(),
                part,
                section
            );
            named += 1;
        }
    }
    assert!(named > 0, "no text of wb names a part of docs/");
    // The package installs the parts, in a folder docs/ beside the README, where the texts say.
    let spec = read(&root.join("packaging/watchbill.spec"));
    assert!(
        spec.contains("\n%doc README.md manual/docs\n"),
        "the spec does not install the manual"
    );
    for part in MANUAL {
        assert!(
            spec.contains(&format!(" {} ", part)) || spec.contains(&format!(" {} \\", part)),
            "the spec does not install {}",
            part
        );
    }
}
