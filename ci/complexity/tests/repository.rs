//! The files of this repository that run `complexity` and show its number (#832): `ci.yml` measures the targets on
//! every push to `main`, the board of `stories.yml` writes what the pill reads, the README shows the pill, and the note
//! `ci/complexity/README.md` says what is counted.
//!
//! The steps of the workflows that measure are not only read but run, in a folder made for the test that holds the
//! targets, with a `cargo` of the test's own on the path: its `run` runs the built `complexity`, or one that fails, and
//! its `build` puts that program at `ci/complexity/target/debug/` and `release/`. So a step may be written in any way
//! that builds or runs the package with `cargo`, and one that hides a failure is seen.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

const CI: &str = ".github/workflows/ci.yml";
const STORIES: &str = ".github/workflows/stories.yml";
const NOTE: &str = "ci/complexity/README.md";
const MANIFEST: &str = "--manifest-path ci/complexity/Cargo.toml";
const PILLS: &str = "site/stories/pills";

// ---- A workflow, read as text ----

/// The spaces a line starts with.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// A block of YAML, its comments and blank lines left out, and the indent of its keys.
struct Block {
    lines: Vec<String>,
    keys: usize,
}

impl Block {
    /// What is under a key of this block: the rest of its line, and the lines deeper than it.
    fn under(&self, key: &str) -> Option<(String, Vec<String>)> {
        let start = format!("{}:", key);
        let at = self
            .lines
            .iter()
            .position(|line| indent(line) == self.keys && line.trim_start().starts_with(&start))?;
        let first = self.lines[at].trim_start()[start.len()..].trim().to_string();
        let deeper = self.lines[at + 1..]
            .iter()
            .take_while(|line| indent(line) > self.keys)
            .cloned()
            .collect();
        Some((first, deeper))
    }

    fn value(&self, key: &str) -> Option<String> {
        self.under(key).map(|found| found.0)
    }

    /// The script of a step's `run`.
    fn script(&self) -> Option<String> {
        let (first, deeper) = self.under("run")?;
        match first.as_str() {
            "|" | "|-" | "|+" => {
                let least = deeper.iter().map(|line| indent(line)).min().unwrap_or(0);
                Some(deeper.iter().map(|line| format!("{}\n", &line[least..])).collect())
            }
            _ => {
                assert!(
                    !first.starts_with(['>', '"', '\'']) && deeper.is_empty(),
                    "write run: as one plain line or as a block with |: {}",
                    first
                );
                Some(format!("{}\n", first))
            }
        }
    }
}

/// The whole of a workflow.
fn workflow(path: &str) -> Block {
    let lines = of_the_repository(path)
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .map(str::to_string)
        .collect();
    Block { lines, keys: 0 }
}

/// The job of that name.
fn job(path: &str, name: &str) -> Block {
    let (_, lines) = workflow(path).under("jobs").expect("no jobs");
    let (_, lines) = Block { lines, keys: 2 }.under(name).expect("no such job");
    Block { lines, keys: 4 }
}

/// The steps of a job, in their order.
fn steps(job: &Block) -> Vec<Block> {
    let (_, lines) = job.under("steps").expect("no steps");
    let mut found: Vec<Block> = Vec::new();
    for line in lines {
        if let Some(rest) = line.strip_prefix("      - ") {
            found.push(Block {
                lines: vec![format!("        {}", rest)],
                keys: 8,
            });
        } else {
            found.last_mut().expect("no step before this line").lines.push(line);
        }
    }
    found
}

/// Where in `steps` the targets are measured: the one step that runs `complexity` on the two files.
#[track_caller]
fn measuring(steps: &[Block]) -> Option<usize> {
    let found: Vec<usize> = (0..steps.len())
        .filter(|at| {
            let script = steps[*at].script().unwrap_or_default();
            script.contains("complexity") && TARGETS.iter().all(|target| script.contains(target))
        })
        .collect();
    assert!(found.len() < 2, "more than one step of a job measures the targets");
    found.first().copied()
}

/// The name of the job of `ci.yml` that measures, its steps and the step that does.
#[track_caller]
fn measured_by_ci() -> (Block, Vec<Block>, usize) {
    for name in ["test", "lint", "documents", "complexity"] {
        let (_, jobs) = workflow(CI).under("jobs").expect("no jobs");
        if (Block { lines: jobs, keys: 2 }).under(name).is_none() {
            continue;
        }
        let job = job(CI, name);
        let steps = steps(&job);
        if let Some(at) = measuring(&steps) {
            return (job, steps, at);
        }
    }
    panic!("no job of {} runs complexity on {:?}", CI, TARGETS);
}

/// The steps of the job `board`, and the one that measures.
#[track_caller]
fn measured_by_the_board() -> (Block, Vec<Block>, usize) {
    let board = job(STORIES, "board");
    let steps = steps(&board);
    let at =
        measuring(&steps).unwrap_or_else(|| panic!("the board of {} runs complexity on no {:?}", STORIES, TARGETS));
    (board, steps, at)
}

// ---- A step, run ----

/// How the test's own `cargo` and the program it builds behave.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    /// The built `complexity`.
    Works,
    /// `complexity` cannot read a target: it ends with 1, and prints nothing on standard output.
    Fails,
    /// `cargo` cannot build it.
    IsNotBuilt,
}

struct Ran {
    folder: Folder,
    ended_well: bool,
    /// Standard output and the summary of the run.
    shown: String,
    /// Standard error.
    complained: String,
}

impl Ran {
    /// The files in `site/stories/pills/`, sorted.
    fn pills(&self) -> Vec<String> {
        let Ok(found) = fs::read_dir(self.folder.path.join(PILLS)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = found
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

/// Runs the step `at` of `job` as GitHub does, after the steps before it that build the package.
fn run_step(job: &Block, steps: &[Block], at: usize, tool: Tool) -> Ran {
    let folder = folder();
    let here = folder.path.clone();
    let here = here.as_path();
    for target in TARGETS {
        put(here, target, of_the_repository(target));
    }
    put(
        here,
        "ci/complexity/Cargo.toml",
        of_the_repository("ci/complexity/Cargo.toml"),
    );
    // The pills are there once the storyboard is written.
    let after_the_board = steps[..at]
        .iter()
        .any(|step| step.script().unwrap_or_default().contains("storyboard.py"));
    if after_the_board {
        fs::create_dir_all(here.join(PILLS)).unwrap();
    }
    let program = match tool {
        Tool::Works => format!("#!/bin/sh\nexec '{}' \"$@\"\n", env!("CARGO_BIN_EXE_complexity")),
        _ => "#!/bin/sh\necho 'complexity: a target cannot be read' >&2\nexit 1\n".to_string(),
    };
    let cargo = match tool {
        Tool::IsNotBuilt => "#!/bin/sh\necho 'error: could not compile' >&2\nexit 101\n".to_string(),
        _ => format!(
            "#!/bin/sh\n\
             case \" $* \" in\n\
             *' run '*)\n\
             while [ $# -gt 0 ] && [ \"$1\" != -- ]; do shift; done\n\
             [ $# -gt 0 ] && shift\n\
             exec '{0}/own/complexity' \"$@\";;\n\
             *' build '*)\n\
             for profile in debug release; do\n\
             mkdir -p '{0}/ci/complexity/target/'$profile\n\
             cp '{0}/own/complexity' '{0}/ci/complexity/target/'$profile/complexity\n\
             done;;\n\
             *) echo \"the test's cargo knows run and build alone: $*\" >&2; exit 64;;\n\
             esac\n",
            here.display()
        ),
    };
    for (name, body) in [("own/complexity", program), ("own/cargo", cargo)] {
        let file = put(here, name, body);
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let summary = put(here, "tmp/summary", "");
    let output = put(here, "tmp/output", "");
    let mut ran = Ran {
        folder,
        ended_well: true,
        shown: String::new(),
        complained: String::new(),
    };
    let builds = |step: &&Block| {
        let script = step.script().unwrap_or_default();
        script.contains("ci/complexity") && script.contains("cargo build")
    };
    for step in steps[..at].iter().filter(builds).chain([&steps[at]]) {
        // GitHub runs a step with `bash -e`, in a container with `sh -e`, and with pipefail only where it says bash.
        let shell: &[&str] = match step.value("shell").as_deref() {
            Some("bash") => &["bash", "--noprofile", "--norc", "-eo", "pipefail"],
            Some(other) => panic!("the test knows no shell {}", other),
            None if job.under("container").is_some() => &["sh", "-e"],
            None => &["bash", "-e"],
        };
        let script = put(here, "tmp/step", step.script().unwrap());
        let run = Command::new(shell[0])
            .args(&shell[1..])
            .arg(script)
            .current_dir(here)
            .env("PATH", format!("{}/own:/usr/bin:/bin", here.display()))
            .env("GITHUB_WORKSPACE", here)
            .env("GITHUB_STEP_SUMMARY", &summary)
            .env("GITHUB_OUTPUT", &output)
            .env("RUNNER_TEMP", here.join("tmp"))
            .env_remove("CARGO_TARGET_DIR")
            .stdin(Stdio::null())
            .output()
            .expect("the shell could not be started");
        ran.shown.push_str(&text(&run.stdout));
        ran.complained.push_str(&text(&run.stderr));
        if !run.status.success() {
            ran.ended_well = false;
            break;
        }
    }
    ran.shown.push_str(&fs::read_to_string(&summary).unwrap());
    ran
}

// ---- ci.yml ----

#[test]
fn test_WB_STATUS_523_ci_measures_the_targets_on_every_push_to_main_and_prints_the_number() {
    let (job, steps, at) = measured_by_ci();
    let (_, on) = workflow(CI).under("on").expect("no on:");
    let (_, push) = Block { lines: on, keys: 2 }.under("push").expect("not run on a push");
    let push = push.join("\n");
    assert!(push.contains("main"), "not run on a push to main");
    assert!(
        !push.contains("paths"),
        "a push to main that changes other files is not measured"
    );
    for condition in [job.value("if"), steps[at].value("if")].into_iter().flatten() {
        assert!(
            condition.contains("push") && !condition.contains("!="),
            "not run on every push: if: {}",
            condition
        );
    }

    let number = text(&complexity_in(&root(), &TARGETS).stdout);
    let number = number.trim();
    assert!(!number.is_empty(), "complexity gives no number of the targets");
    let ran = run_step(&job, &steps, at, Tool::Works);
    assert!(ran.ended_well, "{}{}", ran.shown, ran.complained);
    let printed = ran
        .shown
        .split(|letter: char| !letter.is_ascii_digit())
        .any(|digits| digits == number);
    assert!(printed, "{} is not in what the step prints:\n{}", number, ran.shown);
}

#[test]
fn test_WB_STATUS_523_ci_prints_the_number_before_it_builds_and_tests_wb() {
    // A step that fails ends the job, so a number after the tests is not printed where one of them fails.
    let (job, steps, at) = measured_by_ci();
    assert!(job.under("needs").is_none(), "the job waits for another");
    for step in &steps[..at] {
        let script = step.script().unwrap_or_default();
        for command in ["cargo build", "cargo test", "cargo clippy", "cargo fmt", "cargo doc"] {
            let builds_the_tool = command == "cargo build" && script.contains("ci/complexity");
            assert!(
                !script.contains(command) || builds_the_tool,
                "no number where this fails: {}",
                script
            );
        }
    }
}

#[test]
fn test_WB_STATUS_523_a_tool_that_fails_fails_the_run_of_ci() {
    let (job, steps, at) = measured_by_ci();
    assert!(
        job.under("continue-on-error").is_none(),
        "the job goes on after a failure"
    );
    assert!(
        steps[at].under("continue-on-error").is_none(),
        "the step's failure is passed over"
    );
    for tool in [Tool::Fails, Tool::IsNotBuilt] {
        let ran = run_step(&job, &steps, at, tool);
        assert!(!ran.ended_well, "{:?}, and the step ends with 0:\n{}", tool, ran.shown);
    }
}

/// Holds the job `name` of `ci.yml` to run each of `commands`, with nothing that hides a failure.
#[track_caller]
fn assert_ci_runs(name: &str, commands: &[String]) {
    let steps = steps(&job(CI, name));
    for command in commands {
        let step = steps
            .iter()
            .find(|step| {
                step.script()
                    .unwrap_or_default()
                    .lines()
                    .any(|line| line.trim() == command)
            })
            .unwrap_or_else(|| panic!("the job {} does not run `{}`", name, command));
        assert!(step.under("continue-on-error").is_none(), "{}", command);
        assert!(step.under("if").is_none(), "{}", command);
    }
}

#[test]
fn test_WB_STATUS_523_ci_runs_the_tests_of_the_tool_in_both_containers() {
    // The job `test` is the one of both containers, as for ci/architecture/.
    assert_ci_runs("test", &[format!("cargo test {}", MANIFEST)]);
}

#[test]
fn test_WB_STATUS_523_ci_holds_the_tool_to_the_formatting_and_the_lints() {
    assert_ci_runs(
        "lint",
        &[
            format!("cargo fmt --check {}", MANIFEST),
            format!("cargo clippy {} --all-targets -- -D warnings", MANIFEST),
        ],
    );
}

// ---- stories.yml ----

/// The one file the board writes for the pill, and its text.
#[track_caller]
fn written_by_the_board() -> (String, String) {
    let (board, steps, at) = measured_by_the_board();
    let ran = run_step(&board, &steps, at, Tool::Works);
    assert!(ran.ended_well, "{}{}", ran.shown, ran.complained);
    let pills = ran.pills();
    assert_eq!(pills.len(), 1, "one file for the pill: {:?}", pills);
    let body = fs::read_to_string(ran.folder.path.join(PILLS).join(&pills[0])).unwrap();
    (pills[0].clone(), body)
}

#[test]
fn test_WB_STATUS_524_the_board_writes_the_pill_of_the_targets_among_the_pills() {
    let mut args = vec!["--pill"];
    args.extend(TARGETS);
    let pill = complexity_in(&root(), &args);
    assert_eq!(code(&pill), Some(0), "{}", said(&pill));
    let (name, body) = written_by_the_board();
    assert!(name.ends_with(".json"), "{}", name);
    assert_eq!(body, text(&pill.stdout));
}

#[test]
fn test_WB_STATUS_524_the_pill_is_written_before_the_site_is_uploaded() {
    let (_, steps, at) = measured_by_the_board();
    let upload = steps
        .iter()
        .position(|step| step.value("uses").unwrap_or_default().contains("upload-pages-artifact"))
        .expect("the board uploads no site");
    assert!(at < upload, "the pill is written after the site is uploaded");
}

#[test]
fn test_WB_STATUS_524_a_tool_that_fails_at_night_leaves_no_file_of_the_pill() {
    let (board, steps, at) = measured_by_the_board();
    for tool in [Tool::Fails, Tool::IsNotBuilt] {
        let ran = run_step(&board, &steps, at, tool);
        assert!(!ran.ended_well, "{:?}, and the step ends with 0:\n{}", tool, ran.shown);
        assert_eq!(ran.pills(), Vec::<String>::new(), "{:?}", tool);
    }
}

#[test]
fn test_WB_STATUS_524_a_tool_that_fails_at_night_fails_the_night_after_the_stories_are_published() {
    let (_, steps, at) = measured_by_the_board();
    assert_eq!(
        steps[at].value("continue-on-error").as_deref(),
        Some("true"),
        "a tool that fails stops the stories being published"
    );
    let id = steps[at]
        .value("id")
        .expect("the step that measures has no id to ask after");
    let deploy = steps
        .iter()
        .position(|step| step.value("uses").unwrap_or_default().contains("deploy-pages"))
        .expect("the board deploys no site");
    let outcome = format!("steps.{}.outcome == 'failure'", id);
    let last = steps[deploy + 1..]
        .iter()
        .find(|step| step.value("if").unwrap_or_default().contains(&outcome))
        .unwrap_or_else(|| panic!("no step after the deploy asks for {}", outcome));
    assert!(last.under("continue-on-error").is_none(), "its failure is passed over");
    let run = Command::new("bash")
        .args(["-e", "-c", &last.script().expect("it runs nothing")])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!run.status.success(), "the last step ends with 0");
}

// ---- The README and the note ----

/// The text with each `%XX` as its byte.
fn decoded(url: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = url.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let pair = [rest.next().unwrap(), rest.next().unwrap()];
            let pair = std::str::from_utf8(&pair).unwrap();
            bytes.push(u8::from_str_radix(pair, 16).expect("no %XX"));
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).unwrap()
}

/// The pill of the README: its words, its image and its link.
#[track_caller]
fn pill_of_the_readme() -> (String, String, String) {
    let readme = of_the_repository("README.md");
    // The row of pills is the paragraph of the story pills, at the top: before any heading but the name.
    let row = readme
        .split("\n\n")
        .take_while(|paragraph| !paragraph.starts_with("## "))
        .find(|paragraph| paragraph.contains("pills%2Ffailing.json"))
        .expect("the README has no row of pills at its top");
    let found: Vec<&str> = row.split("[![").skip(1).filter(|pill| pill.contains(NOTE)).collect();
    assert_eq!(found.len(), 1, "one pill of the top row links to {}:\n{}", NOTE, row);
    let (words, rest) = found[0].split_once("](").unwrap();
    let (image, rest) = rest.split_once(")](").expect("the pill is no image in a link");
    let (link, _) = rest.split_once(')').unwrap();
    (words.to_string(), image.to_string(), link.to_string())
}

#[test]
fn test_WB_STATUS_524_the_readme_has_the_pill_in_its_top_row_and_it_links_to_the_note() {
    let (words, _, link) = pill_of_the_readme();
    assert!(words.contains("CC (status)"), "{}", words);
    assert!(
        !words.bytes().any(|byte| byte.is_ascii_digit()),
        "a number by hand: {}",
        words
    );
    assert!(link.ends_with(NOTE), "{}", link);
    of_the_repository(NOTE);
}

#[test]
fn test_WB_STATUS_524_the_pill_of_the_readme_reads_the_file_the_board_writes() {
    let (_, image, _) = pill_of_the_readme();
    let url = image
        .strip_prefix("https://img.shields.io/endpoint?url=")
        .unwrap_or_else(|| panic!("no endpoint of shields.io: {}", image));
    let (name, _) = written_by_the_board();
    assert_eq!(
        decoded(url),
        format!("https://fa1k3n.github.io/watchbill/stories/pills/{}", name)
    );
}

#[test]
fn test_WB_STATUS_524_the_note_names_the_tool_and_the_files_and_says_no_gate_is_set() {
    let note = of_the_repository(NOTE);
    for word in ["complexity", "McCabe"].iter().chain(&TARGETS) {
        assert!(note.contains(word), "{} does not name {}", NOTE, word);
    }
    let says_no_gate = note.to_lowercase().split(['.', '\n']).any(|sentence| {
        sentence.contains("gate") && sentence.split_whitespace().any(|word| word == "no" || word == "not")
    });
    assert!(says_no_gate, "{} does not say that no gate is set", NOTE);
}

#[test]
fn test_WB_STATUS_563_the_note_names_per_function_and_says_what_the_two_numbers_are() {
    let note = of_the_repository(NOTE).to_lowercase();
    assert!(note.contains("--per-function"), "{} does not name --per-function", NOTE);
    let says = |words: [&str; 2]| {
        note.split("\n\n")
            .any(|paragraph| words.iter().all(|word| paragraph.contains(word)))
    };
    assert!(
        says(["highest", "sum"]),
        "{} does not say what the two numbers are",
        NOTE
    );
    assert!(
        says(["highest", "watch"]),
        "{} does not say that the highest is the one to watch",
        NOTE
    );
}
