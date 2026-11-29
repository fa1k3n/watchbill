//! The purpose of each role, and the detail of one (#370): the line `purpose:` of each role file, which `wb` reads and
//! leaves out of the prompt; `wb start --list -v`, which gives it on each line; `wb help <role>`, which prints the
//! detail of one role and reads only; and `wb check`, which refuses a role file with no purpose and a role named as
//! a command. Run as a person runs them, in a repository made for the test.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};
use watchbill::manifest;

const ROLES: [&str; 5] = ["planner", "tester", "coder", "reviewer", "fixer"];

/// The words that say where the work is, as the prompt of a role needs them.
const WHERE: [&str; 8] = [
    "--checkout",
    "/work/brakes",
    "--branch",
    "plan-1",
    "--issue_address",
    "tracker T-1",
    "--change_address",
    "tracker C-1",
];

fn set_up() -> Folder {
    let folder = repository(None);
    let run = wb(&folder.path, &["init", "--yes"], "");
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    issues_ready(&folder.path, &["54"]);
    folder
}

fn shipped(role: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("share/watchbill/revision/roles/{}.md", role));
    fs::read_to_string(path).expect("the role file could not be read")
}

/// The sentence after `purpose: ` on the first line of a text.
fn purpose_of(file: &str) -> Option<String> {
    file.lines()
        .next()
        .and_then(|line| line.strip_prefix("purpose: "))
        .map(String::from)
}

fn role_file(folder: &Folder, role: &str) -> PathBuf {
    folder.path.join(format!(".watchbill/revision/roles/{}.md", role))
}

/// The manifest written again for the files as they are now, and the line `revision:` made to match.
fn pin_again(folder: &Folder) {
    let base = folder.path.join(".watchbill");
    let manifest_text = manifest::manifest(&base).expect("the revision could not be listed");
    fs::write(base.join("revision.sha256"), &manifest_text).unwrap();
    let file = config(&folder.path);
    let changed: String = read(&file)
        .lines()
        .map(|line| {
            if line.starts_with("revision: ") {
                format!("revision: {}\n", manifest::hash_of(&manifest_text))
            } else {
                format!("{}\n", line)
            }
        })
        .collect();
    fs::write(file, changed).unwrap();
}

/// Runs `wb help <word>` in the test process, through `watchbill::help_on`, with the organisation's file at
/// `organisation` in place of the path fixed in `wb`, so that no test reads the real `/etc`.
fn help_with(folder: &Path, organisation: &Path, args: &[&str]) -> std::process::Output {
    use std::os::unix::process::ExitStatusExt;
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = watchbill::help_on(&args, folder, organisation, &mut out, &mut err);
    std::process::Output {
        status: std::process::ExitStatus::from_raw(status << 8),
        stdout: out,
        stderr: err,
    }
}

fn lines_of(run: &std::process::Output) -> Vec<String> {
    text(&run.stdout).lines().map(String::from).collect()
}

fn snapshot(at: &Path) -> Vec<String> {
    let run = std::process::Command::new("find")
        .arg(at)
        .args(["-not", "-path", "*/.git/*", "-printf", "%p %s %T@\\n"])
        .output()
        .unwrap();
    let mut found: Vec<String> = text(&run.stdout).lines().map(String::from).collect();
    found.sort();
    found
}

#[test]
fn test_WB_ROLE_120_every_role_file_of_the_revision_starts_with_a_one_sentence_purpose() {
    for role in ROLES {
        let file = shipped(role);
        let mut lines = file.lines();
        let first = lines.next().unwrap_or_default();
        let purpose = first
            .strip_prefix("purpose: ")
            .unwrap_or_else(|| panic!("{}.md does not start with `purpose: `: {:?}", role, first));
        assert!(purpose.ends_with('.') && purpose.len() > 20, "{}: {:?}", role, purpose);
        assert_eq!(
            purpose.matches(". ").count(),
            0,
            "{}: one sentence: {:?}",
            role,
            purpose
        );
        assert_eq!(lines.next(), Some(""), "{}.md: a blank line follows the purpose", role);
    }
}

#[test]
fn test_WB_ROLE_120_the_purpose_is_not_in_the_prompt_and_the_hash_of_the_part_is_the_file_s() {
    let folder = set_up();
    let (_place, organisation) = cleared(&folder.path);
    // The fixer follows a reviewer's stamp.
    stamps_on_ref(&folder.path, "54", &["[stamp] reviewer round 1"]);
    for role in ROLES {
        let purpose = purpose_of(&shipped(role)).expect("a purpose");
        let mut args = vec![role, "54", "--runner", "claude-code"];
        args.extend(WHERE);
        if ["reviewer", "fixer"].contains(&role) {
            args.extend(["--change", "9"]);
        }
        let printed = prompt_with(&folder.path, &organisation, &args);
        assert_eq!(code(&printed), Some(0), "{}: {}", role, text(&printed.stderr));
        let prompt = text(&printed.stdout);
        assert!(!prompt.contains("purpose:"), "{}", role);
        assert!(!prompt.contains(&purpose), "{}", role);
        let after = shipped(role).split_once("\n\n").unwrap().1.to_string();
        assert!(prompt.starts_with(after.lines().next().unwrap()), "{}", role);

        args.push("--parts");
        let parts = prompt_with(&folder.path, &organisation, &args);
        let first = text(&parts.stdout).lines().next().unwrap().to_string();
        let want = manifest::hash_of(&shipped(role));
        assert_eq!(first, format!("{}  .watchbill/revision/roles/{}.md", want, role));
    }
}

#[test]
fn test_WB_ROLE_121_wb_check_refuses_a_role_file_with_no_purpose_naming_the_file() {
    let tester = shipped("tester");
    let sentence = purpose_of(&tester).unwrap();
    for (case, file) in [
        ("none", tester.split_once("\n\n").unwrap().1.to_string()),
        (
            "empty",
            tester.replacen(&format!("purpose: {}", sentence), "purpose:", 1),
        ),
        ("not first", format!("# Tester\n\n{}", tester)),
    ] {
        let folder = set_up();
        fs::write(role_file(&folder, "tester"), file).unwrap();
        pin_again(&folder);

        let run = wb(&folder.path, &["check"], "");

        assert_eq!(
            code(&run),
            Some(1),
            "{}: {}{}",
            case,
            text(&run.stdout),
            text(&run.stderr)
        );
        let out = text(&run.stdout);
        assert!(
            out.lines()
                .any(|line| line.contains(".watchbill/revision/roles/tester.md") && line.contains("purpose")),
            "{}: {}",
            case,
            out
        );
    }
    // The shipped files hold: a repository fresh from init is not refused for it.
    let folder = set_up();
    let run = wb(&folder.path, &["check"], "");
    assert!(!text(&run.stdout).contains("purpose"), "{}", text(&run.stdout));
}

#[test]
fn test_WB_ROLE_122_start_list_with_v_gives_the_purpose_of_each_role_after_what_it_said() {
    let folder = set_up();
    let (_place, organisation) = cleared(&folder.path);

    for flag in ["-v", "--verbose"] {
        let run = start_with(&folder.path, &organisation, false, &["start", "--list", flag]);

        assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
        let lines = lines_of(&run);
        assert_eq!(lines.len(), 5, "{:?}", lines);
        for (line, role) in lines.iter().zip(ROLES) {
            let purpose = purpose_of(&shipped(role)).unwrap();
            let words: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(words[0], role, "{}", line);
            assert!(["view", "tree"].contains(&words[1]), "{}", line);
            assert!(["cleared", "not-cleared"].contains(&words[2]), "{}", line);
            assert!(line.ends_with(&format!(" {}", purpose)), "{}", line);
        }
    }
    // Without -v the roles alone, as before.
    let run = start_with(&folder.path, &organisation, false, &["start", "--list"]);
    assert_eq!(lines_of(&run), ROLES);
}

/// An organisation's file with one runner of its own, the default, that has `start` and `reach: []`.
fn organisation_with_default(folder: &Folder) -> (Folder, PathBuf) {
    let place = folder_named("organisation");
    let path = place.path.join("organisation.yml");
    fs::write(
        &path,
        "levels: [public, internal]\nrunners:\n  stand-in:\n    tools: this machine\n    model: a stand-in\n    agreement: none\n    up_to: internal\n    start: ['/bin/true', '{model}', '{effort}', '{prompt}']\n    reach: []\ndefault: stand-in\n",
    )
    .unwrap();
    let mut yml = read(&config(&folder.path));
    yml.push_str("confidentiality: public\n");
    fs::write(config(&folder.path), yml).unwrap();
    commit_config(&folder.path);
    (place, path)
}

const HEADINGS: [&str; 8] = [
    "Purpose:",
    "Starts:",
    "Reads:",
    "Changes:",
    "Runs in:",
    "Runner:",
    "Hands back:",
    "Prompt:",
];

#[test]
fn test_WB_ROLE_123_the_detail_of_the_tester_prints_each_heading_in_order_and_writes_nothing() {
    let folder = set_up();
    let (_place, organisation) = organisation_with_default(&folder);
    let before = snapshot(&folder.path);

    let run = help_with(&folder.path, &organisation, &["help", "tester"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    assert_eq!(text(&run.stderr), "");
    let lines = lines_of(&run);
    let at: Vec<usize> = HEADINGS
        .iter()
        .map(|heading| {
            lines
                .iter()
                .position(|line| line.starts_with(heading))
                .unwrap_or_else(|| panic!("no line starts with {}: {:?}", heading, lines))
        })
        .collect();
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{:?}", at);
    assert_eq!(at[0], 0, "the purpose comes first");
    let purpose = purpose_of(&shipped("tester")).unwrap();
    assert!(lines[0].ends_with(&purpose), "{}", lines[0]);
    // The roles before and after it in the flow, and what it waits for.
    let starts = &lines[at[1]];
    assert!(
        starts.contains("planner") && starts.contains("coder") && starts.contains("accepted"),
        "{}",
        starts
    );
    // A view of its lists, and the network.
    assert!(
        lines[at[4]].contains("view") && lines[at[4]].contains("no network"),
        "{}",
        lines[at[4]]
    );
    // The runner of this machine, its model and effort, and that the organisation's file clears it.
    let runner = &lines[at[5]];
    assert!(
        runner.contains("stand-in") && runner.contains("claude-sonnet-5-5") && runner.contains("medium"),
        "{}",
        runner
    );
    assert!(
        runner.contains("cleared") && !runner.contains("not cleared"),
        "{}",
        runner
    );
    // The prompt's parts, as `wb prompt --show-origin` names them.
    let parts: String = lines[at[7]..].join("\n");
    assert!(parts.contains(".watchbill/revision/roles/tester.md"), "{}", parts);
    assert!(parts.contains(".watchbill/project/tester.md"), "{}", parts);
    assert_eq!(snapshot(&folder.path), before);
}

#[test]
fn test_WB_ROLE_123_with_no_organisation_file_the_runner_says_none_and_not_cleared_and_the_planner_runs_in_the_tree() {
    let folder = set_up();
    let place = folder_named("nothing");

    let run = help_with(&folder.path, &place.path.join("organisation.yml"), &["help", "planner"]);

    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    let lines = lines_of(&run);
    let runner = lines.iter().find(|line| line.starts_with("Runner:")).unwrap();
    assert!(runner.contains("none") && runner.contains("not cleared"), "{}", runner);
    let runs = lines.iter().find(|line| line.starts_with("Runs in:")).unwrap();
    assert!(runs.contains("tree"), "{}", runs);
    for heading in HEADINGS {
        assert!(lines.iter().any(|line| line.starts_with(heading)), "{}", heading);
    }
}

#[test]
fn test_WB_ROLE_123_wb_help_of_each_role_starts_with_its_purpose() {
    let folder = set_up();
    // The organisation's file is one of the test's own, never the machine's /etc.
    let place = folder_named("nothing");
    let organisation = place.path.join("organisation.yml");
    for role in ROLES {
        let run = help_with(&folder.path, &organisation, &["help", role]);
        assert_eq!(code(&run), Some(0), "{}: {}", role, text(&run.stderr));
        let want = format!("Purpose: {}", purpose_of(&shipped(role)).unwrap());
        assert!(text(&run.stdout).starts_with(&want), "{}", text(&run.stdout));
    }
}

#[test]
fn test_WB_ROLE_124_the_detail_of_a_role_not_in_the_revision_ends_with_1_and_names_the_roles() {
    let folder = set_up();
    let manifest_file = folder.path.join(".watchbill/revision.sha256");
    let kept: String = read(&manifest_file)
        .lines()
        .filter(|line| !line.ends_with("revision/roles/fixer.md"))
        .map(|line| format!("{}\n", line))
        .collect();
    fs::write(&manifest_file, kept).unwrap();
    fs::remove_file(role_file(&folder, "fixer")).unwrap();

    let run = wb(&folder.path, &["help", "fixer"], "");

    assert_eq!(code(&run), Some(1), "{}", text(&run.stdout));
    assert_eq!(text(&run.stdout), "");
    let err = text(&run.stderr);
    assert!(
        err.contains("fixer") && err.contains("planner, tester, coder, reviewer"),
        "{}",
        err
    );
}

#[test]
fn test_WB_ROLE_124_a_word_that_is_neither_a_command_nor_a_role_is_still_no_command() {
    let folder = set_up();
    let run = wb(&folder.path, &["help", "wizard"], "");
    assert_eq!(code(&run), Some(2));
    assert!(
        text(&run.stderr).contains("no command 'wizard'"),
        "{}",
        text(&run.stderr)
    );
}

#[test]
fn test_WB_ROLE_125_wb_check_refuses_a_role_named_as_a_command_of_wb() {
    for name in ["status", "help", "version"] {
        let folder = set_up();
        fs::write(
            role_file(&folder, name),
            "purpose: Shows where the plans stand.\n\n# Role\n\nYou show the plans.\n",
        )
        .unwrap();
        pin_again(&folder);

        let run = wb(&folder.path, &["check"], "");

        assert_eq!(code(&run), Some(1), "{}{}", text(&run.stdout), text(&run.stderr));
        let out = text(&run.stdout);
        assert!(
            out.lines().any(|line| line.contains("role named as a command")
                && line.contains(&format!("role {} ", name))
                && line.contains(&format!("roles/{}.md", name))),
            "{}: {}",
            name,
            out
        );
    }
}
