//! Where the tests of `wb` run: the jobs of `.github/workflows/` that run them, the build of the RPM
//! (`%check` of `packaging/watchbill.spec`, and `packaging/rpm.sh`), and the check at the head in
//! `docs/working.md`. Each has a sandbox, and a sandbox that cannot be made is a failure (#828). No
//! test runs GitHub and none asks anything of the network.

#![allow(non_snake_case)]
use std::fs;
use std::path::PathBuf;
use yaml_rust2::{Yaml, YamlLoader};

const REQUIRE: &str = "WB_TEST_REQUIRE_SANDBOX";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A workflow as YAML, which leaves its comments out.
fn workflow(name: &str) -> Yaml {
    let path = root().join(".github/workflows").join(name);
    let text = fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {}", path.display(), why));
    YamlLoader::load_from_str(&text)
        .unwrap_or_else(|why| panic!("{}: {}", name, why))
        .remove(0)
}

/// The text of a value, or nothing where it is not there.
fn text(value: &Yaml) -> String {
    match value {
        Yaml::String(s) => s.clone(),
        Yaml::Integer(n) => n.to_string(),
        Yaml::Boolean(b) => b.to_string(),
        Yaml::BadValue | Yaml::Null => String::new(),
        other => panic!("not a plain value: {:?}", other),
    }
}

/// One step of a job, with the values of one row of its matrix put in.
struct Step {
    name: String,
    /// The script, without the comments of the shell.
    run: String,
    condition: String,
    may_fail: bool,
    folder: String,
    /// `WB_TEST_REQUIRE_SANDBOX` as the step has it, from its own `env`, its job's or the workflow's.
    require: String,
}

/// A job on one image: a job with a matrix is one of these for each row of it.
struct Job {
    name: String,
    image: String,
    options: Vec<String>,
    condition: String,
    may_fail: bool,
    /// Whether the job or the workflow has `defaults`: a folder or a shell for every step.
    defaults: bool,
    steps: Vec<Step>,
}

/// Whether `continue-on-error` is anything but off. An expression counts as on.
fn may_fail(of: &Yaml) -> bool {
    !matches!(text(&of["continue-on-error"]).as_str(), "" | "false")
}

/// The jobs of a workflow.
fn jobs(file: &str) -> Vec<Job> {
    let whole = workflow(file);
    let mut found = Vec::new();
    for (key, job) in whole["jobs"].as_hash().expect("no jobs") {
        let matrix = &job["strategy"]["matrix"];
        let rows = match matrix.as_hash() {
            None => vec![Yaml::Null],
            Some(hash) => {
                assert_eq!(hash.len(), 1, "{}: a matrix of more than `include`", text(key));
                matrix["include"].as_vec().expect("no include").clone()
            }
        };
        for row in &rows {
            let fill = |value: &Yaml| {
                let mut filled = text(value);
                for (name, value) in row.as_hash().into_iter().flatten() {
                    filled = filled.replace(&format!("${{{{ matrix.{} }}}}", text(name)), &text(value));
                }
                filled
            };
            let container = &job["container"];
            let image = match container.as_hash() {
                Some(_) => fill(&container["image"]),
                None => fill(container),
            };
            let steps = job["steps"].as_vec().expect("no steps").iter().map(|step| Step {
                name: text(&step["name"]),
                run: fill(&step["run"])
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty() && !line.starts_with('#'))
                    .collect::<Vec<_>>()
                    .join("\n"),
                condition: text(&step["if"]),
                may_fail: may_fail(step),
                folder: text(&step["working-directory"]),
                require: [step, job, &whole]
                    .iter()
                    .map(|level| text(&level["env"][REQUIRE]))
                    .find(|value| !value.is_empty())
                    .unwrap_or_default(),
            });
            found.push(Job {
                name: format!("{} of {} on {}", text(key), file, image),
                options: fill(&container["options"])
                    .split_whitespace()
                    .map(String::from)
                    .collect(),
                image,
                condition: text(&job["if"]),
                may_fail: may_fail(job),
                defaults: [job, &whole].iter().any(|level| !level["defaults"].is_badvalue()),
                steps: steps.collect(),
            });
        }
    }
    found
}

/// The commands of a script: its lines, parted at `&&` and `;`.
fn commands(script: &str) -> Vec<Vec<&str>> {
    script
        .split(['\n', ';'])
        .flat_map(|line| line.split("&&"))
        .map(|command| command.split_whitespace().collect())
        .collect()
}

/// Whether a step runs the tests of `wb`. The packages of `ci/architecture/` and `ci/complexity/` are others, each
/// with its own tests.
fn runs_the_tests(step: &Step) -> bool {
    commands(&step.run).iter().any(|words| {
        let cargo = words.contains(&"cargo") && (words.contains(&"test") || words.contains(&"t"));
        let another = words.windows(2).any(|w| {
            w[0] == "--manifest-path" && ["ci/architecture/Cargo.toml", "ci/complexity/Cargo.toml"].contains(&w[1])
        });
        (cargo && !another) || words.iter().any(|w| w.ends_with("packaging/rpm.sh"))
    })
}

/// Each job of the two workflows that runs the tests of `wb`, with the place of the step that does. It is
/// found by what its steps run, so that a job added later is held too.
fn testing() -> Vec<(Job, usize)> {
    let mut found = Vec::new();
    for file in ["ci.yml", "release.yml"] {
        for job in jobs(file) {
            let at: Vec<usize> = (0..job.steps.len())
                .filter(|&at| runs_the_tests(&job.steps[at]))
                .collect();
            assert!(at.len() <= 1, "{}: more than one step runs the tests", job.name);
            if let Some(&at) = at.first() {
                found.push((job, at));
            }
        }
    }
    for known in ["test of ci.yml", "rpm of ci.yml", "build of release.yml"] {
        assert!(
            found.iter().any(|(job, _)| job.name.starts_with(known)),
            "the search does not find {}",
            known
        );
    }
    found
}

/// What lets a failure of the tests pass, or leaves them out.
fn passes_a_failure(job: &Job, at: usize) -> Vec<String> {
    let step = &job.steps[at];
    let mut faults = Vec::new();
    // One command, first in its step: nothing after it, and no pipe, takes its exit status.
    let alone = !step.run.contains(['\n', ';', '&', '|']);
    if !alone || !(step.run.starts_with("cargo test") || step.run.starts_with("packaging/rpm.sh")) {
        faults.push(format!(
            "{}: the tests are not the one command of their step: {}",
            job.name, step.run
        ));
    }
    if job.may_fail || step.may_fail {
        faults.push(format!("{}: continue-on-error lets a failure pass", job.name));
    }
    // The RPM is built in ci.yml only where packaging/ changed. No other condition may leave the tests out.
    if !job.condition.is_empty() || !["", "steps.changed.outputs.build == 'yes'"].contains(&step.condition.as_str()) {
        faults.push(format!("{}: an `if` may leave the tests out", job.name));
    }
    if job.defaults {
        faults.push(format!(
            "{}: `defaults` may run other tests, or drop the exit status",
            job.name
        ));
    }
    faults
}

/// Whether bubblewrap is installed by dnf in a step before `at`, which runs whenever `at` does and whose failure
/// stops the job.
fn has_bubblewrap(job: &Job, at: usize) -> bool {
    job.steps[..at].iter().any(|step| {
        let installs = commands(&step.run).iter().any(|words| {
            words.starts_with(&["dnf", "install"]) && words.contains(&"bubblewrap") && !words.join(" ").contains('|')
        });
        let runs = step.condition.is_empty() || step.condition == job.steps[at].condition;
        installs && runs && !step.may_fail
    })
}

/// The options of the container that a sandbox needs and the job does not give.
fn options_left_out(job: &Job) -> Vec<&'static str> {
    ["--privileged", "--init"]
        .into_iter()
        .filter(|option| !job.options.iter().any(|given| given == option))
        .collect()
}

/// The two jobs `test` of ci.yml, each with the place of the step that runs the tests.
fn test_jobs() -> Vec<(Job, usize)> {
    testing()
        .into_iter()
        .filter(|(job, _)| job.name.starts_with("test of ci.yml"))
        .collect()
}

fn none(faults: Vec<String>) {
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[test]
fn test_WB_PKG_201_the_job_test_runs_the_whole_suite_on_both_images_with_bubblewrap_installed_before() {
    let jobs = test_jobs();
    for image in ["registry.fedoraproject.org/fedora:", "docker.io/library/almalinux:9"] {
        assert!(jobs.iter().any(|(job, _)| job.image.starts_with(image)), "no {}", image);
    }
    let mut faults = Vec::new();
    for (job, at) in &jobs {
        let step = &job.steps[*at];
        if step.run != "cargo test" || !step.folder.is_empty() || !step.condition.is_empty() {
            faults.push(format!("{}: not the whole suite, each time: {}", job.name, step.run));
        }
        faults.extend(passes_a_failure(job, *at));
        if !has_bubblewrap(job, *at) {
            faults.push(format!("{}: no bubblewrap before \"{}\"", job.name, step.name));
        }
    }
    none(faults);
}

#[test]
fn test_WB_PKG_201_ci_runs_on_every_pull_request() {
    let on = &workflow("ci.yml")["on"];
    // A filter (`paths`, `branches`, `types`) is a value of the key: with none, the key is there and empty.
    assert!(
        on["pull_request"].is_null(),
        "no `pull_request`, or one with a filter: {:?}",
        on
    );
}

#[test]
fn test_WB_PKG_201_the_container_of_the_job_test_lets_bubblewrap_make_a_sandbox_and_reaps_orphans() {
    let mut faults = Vec::new();
    for (job, _) in test_jobs() {
        for option in options_left_out(&job) {
            faults.push(format!("{}: the container has no {}", job.name, option));
        }
    }
    none(faults);
}

#[test]
fn test_WB_PKG_202_every_job_that_runs_the_tests_requires_a_sandbox_and_lets_no_failure_pass() {
    let mut faults = Vec::new();
    for (job, at) in testing() {
        let step = &job.steps[at];
        if step.require != "1" {
            faults.push(format!("{}: no {}=1 for \"{}\"", job.name, REQUIRE, step.name));
        }
        faults.extend(passes_a_failure(&job, at));
    }
    none(faults);
}

#[test]
fn test_WB_PKG_202_every_job_that_runs_the_tests_can_make_a_sandbox() {
    let mut faults = Vec::new();
    for (job, at) in testing() {
        if !has_bubblewrap(&job, at) {
            faults.push(format!("{}: no bubblewrap before \"{}\"", job.name, job.steps[at].name));
        }
        for option in options_left_out(&job) {
            faults.push(format!("{}: the container has no {}", job.name, option));
        }
    }
    none(faults);
}

/// Every value a workflow gives `WB_TEST_REQUIRE_SANDBOX`, wherever it is set. A script that names it counts as
/// another value: it could unset it, or write it to `GITHUB_ENV`.
fn values(of: &Yaml, found: &mut Vec<String>) {
    match of {
        Yaml::Hash(hash) => {
            for (key, value) in hash {
                if key.as_str() == Some(REQUIRE) {
                    found.push(text(value));
                } else {
                    values(value, found);
                }
            }
        }
        Yaml::Array(list) => list.iter().for_each(|value| values(value, found)),
        Yaml::String(script) => found.extend(
            script
                .lines()
                .filter(|line| line.contains(REQUIRE) && !line.trim_start().starts_with('#'))
                .map(String::from),
        ),
        _ => {}
    }
}

#[test]
fn test_WB_PKG_202_no_workflow_gives_the_variable_another_value() {
    let mut found = Vec::new();
    for entry in fs::read_dir(root().join(".github/workflows")).unwrap() {
        values(&workflow(entry.unwrap().file_name().to_str().unwrap()), &mut found);
    }
    assert!(!found.is_empty(), "no workflow sets {}", REQUIRE);
    assert!(found.iter().all(|value| value == "1"), "{:?}", found);
}

/// The lines of a file of `packaging/`, without the comments and the empty lines.
fn packaging(name: &str) -> Vec<String> {
    fs::read_to_string(root().join("packaging").join(name))
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect()
}

#[test]
fn test_WB_PKG_202_the_build_of_the_rpm_runs_the_whole_suite_and_keeps_the_variable() {
    let spec = packaging("watchbill.spec");
    let check: Vec<&String> = spec
        .iter()
        .skip_while(|line| *line != "%check")
        .skip(1)
        .take_while(|line| *line != "%files")
        .collect();
    assert_eq!(check, ["%cargo_test"], "%check is not the whole suite and nothing more");
    for line in packaging("rpm.sh") {
        for word in [REQUIRE, "--nocheck"] {
            assert!(!line.contains(word), "rpm.sh names {}: {}", word, line);
        }
    }
}

#[test]
fn test_WB_PKG_203_the_check_at_the_head_requires_a_sandbox_in_a_container_with_an_init() {
    let whole = fs::read_to_string(root().join("docs/working.md")).unwrap();
    let brief = whole
        .split("\n## ")
        .find(|section| section.starts_with("The builder's brief\n"))
        .expect("no section \"The builder's brief\"");
    let check = brief
        .split("\n- ")
        .find_map(|item| item.find("At the head, run the full suite").map(|at| &item[at..]))
        .expect("the brief has no check at the head");
    let mut faults = Vec::new();
    for word in ["WB_TEST_REQUIRE_SANDBOX=1", "--init"] {
        if !check.contains(word) {
            faults.push(format!("the check at the head does not name {}", word));
        }
    }
    none(faults);
}
