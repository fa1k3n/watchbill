//! `wb plan`: its command line, not the module `crate::plan`.

use super::shared::{a_name, used};
use super::sources::{set_up_root, Sources};
use crate::init;
use crate::plan::{self};
use crate::refusal;
use crate::sessions;
use crate::{named, next, quiet_of, root_for, word, Quiet, Word};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb plan`, with the words after `plan`, in the repository of `folder`. `run` gives the folder it runs in; this is so
/// that a test can give its own, as `prompt` does.
pub fn plan(args: &[OsString], folder: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    plan_on(
        args,
        folder,
        Path::new(crate::confidentiality::ORGANISATION_FILE),
        out,
        err,
    )
}

/// `wb plan` as `plan` runs it, with the organisation's file at `organisation`: `-n` says from it the runners its
/// planner may run on (#422). This is so that a test can give its own, as `add` takes it.
pub fn plan_on(args: &[OsString], folder: &Path, organisation: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = run_plan(
        &mut Parser::from_args(args.iter().cloned()),
        Some(folder),
        organisation,
        out,
        err,
    );
    refusal::ended(code, err)
}

/// The subcommands of `wb plan` (#290), in the order the usage gives them.
const PLAN_SUBCOMMANDS: &str = "list, show, edit, remove";

/// How a job is taken into a plan (#520, #655).
const FORM: &str =
    "wb plan -b <plan> (-F <file> | -m <text>... | --from <adapter> <number>) [--source <address>] [--level <level>] [-v]";

/// `wb plan list`, `show`, `edit` and `remove` (#290): the words after the subcommand, a name for all but `list`.
fn run_plan_of(
    sub: &str,
    mut quiet: Option<&'static str>,
    parser: &mut Parser,
    folder: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = format!("wb plan {}", sub);
    let mut given: Option<String> = None;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return used(err, &name, &format!("'{}' is not known", refused)),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, &name, &why),
            Quiet::Not => {}
        }
        match found {
            Word::Value(value) if sub != "list" && given.is_none() => given = Some(word(value.as_bytes())),
            found => {
                return used(
                    err,
                    &name,
                    &format!("'{}' is not known", named(found, parser).escape_debug()),
                )
            }
        }
    }
    if sub != "list" && given.is_none() {
        return used(err, &name, "the name of a plan is needed: wb plan list lists them");
    }
    let root = match root_for(&name, folder, err) {
        Ok(root) => root,
        Err(code) => return code,
    };
    if !Path::new(&root)
        .join(init::CONFIG_FOLDER)
        .join(init::CONFIG_FILE)
        .is_file()
    {
        let _ = writeln!(
            err,
            "{}: {}/{} is not there. Watchbill is not set up in this repository: wb init sets it up.",
            name,
            init::CONFIG_FOLDER,
            init::CONFIG_FILE
        );
        return 2;
    }
    let plan_name = given.unwrap_or_default();
    match sub {
        "list" => plan::list(&root, out, err),
        "show" => plan::show(&root, &plan_name, out, err),
        "edit" => plan::edit(&root, &plan_name, out, err),
        _ => plan::remove(&root, &plan_name, sessions::state_folder().as_deref(), out, err),
    }
}

/// `wb plan -b <plan>` with a text (#520), which takes a job into a plan, or `wb plan <subcommand>` (#290): a word of
/// `PLAN_SUBCOMMANDS` first is the subcommand. `wb plan <job>...` and `-a`, which made a plan of the jobs of `wb add`,
/// went with `wb add` (#655): a job is taken in only into a plan.
pub(crate) fn run_plan(
    parser: &mut Parser,
    folder: Option<&Path>,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    const NAME: &str = "wb plan";
    // `-q` is taken before the subcommand too, as git takes an option before its arguments.
    let mut quiet: Option<&'static str> = None;
    let first = loop {
        match next(parser) {
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
                Quiet::Taken => continue,
                Quiet::Twice(why) => return used(err, NAME, &why),
                Quiet::Not => break Ok(Some(found)),
            },
            other => break other,
        }
    };
    let mut found = match first {
        // `wb plan add` took a job in until #364.
        Ok(Some(Word::Value(value))) if value == "add" => {
            return used(
                err,
                NAME,
                &format!("wb plan add is no longer known: a job is taken into a plan by {}", FORM),
            )
        }
        // `wb plan accept` accepted the plan's file until #365.
        Ok(Some(Word::Value(value))) if value == "accept" => {
            return used(
                err,
                NAME,
                "wb plan accept is no longer known: wb accept <plan> accepts what waits for a person, the plan's file or the work",
            )
        }
        Ok(Some(Word::Value(value))) if ["list", "show", "edit", "remove"].contains(&value.to_string_lossy().as_ref()) => {
            let sub = value.to_string_lossy().to_string();
            return run_plan_of(&sub, quiet, parser, folder, out, err);
        }
        Ok(None) => {
            return used(
                err,
                NAME,
                &format!("a job is taken into a plan by {}; or a subcommand: {}", FORM, PLAN_SUBCOMMANDS),
            )
        }
        Ok(Some(found)) => Some(found),
        Err(given) => return used(err, NAME, &format!("'{}' is not known: wb plan takes -b with -F, -m or --from, or a subcommand: {}", given.escape_debug(), PLAN_SUBCOMMANDS)),
    };
    let mut all = false;
    let mut dry_run = false;
    let mut plan_name: Option<String> = None;
    // `-v` or `--verbose`, as it was typed (#766): the hash of the job is said.
    let mut verbose: Option<&'static str> = None;
    let mut jobs: Vec<String> = Vec::new();
    // A text taken in by `-b <plan>` (#520), with the words of `wb add` that give it.
    let mut sources = Sources::default();
    loop {
        let word_found = match found.take() {
            Some(word_found) => word_found,
            None => match next(parser) {
                Ok(None) => break,
                Ok(Some(word_found)) => word_found,
                Err(refused) => {
                    return used(
                        err,
                        NAME,
                        &format!(
                            "'{}' is not known: wb plan takes -b with -F, -m or --from, or a subcommand: {}",
                            refused.escape_debug(),
                            PLAN_SUBCOMMANDS
                        ),
                    )
                }
            },
        };
        match quiet_of(&word_found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, NAME, &why),
            Quiet::Not => {}
        }
        let word_found = match sources.take(word_found, parser) {
            Ok(None) => continue,
            Ok(Some(word_found)) => word_found,
            Err(why) => {
                return used(
                    err,
                    NAME,
                    &format!(
                        "{}: wb plan takes -b with -F, -m or --from, or a subcommand: {}",
                        why, PLAN_SUBCOMMANDS
                    ),
                )
            }
        };
        let form = match &word_found {
            Word::Short('v') => Some("-v"),
            Word::Long(option) if option == "verbose" => Some("--verbose"),
            _ => None,
        };
        if let Some(form) = form {
            match verbose {
                Some(first) if first == form => return used(err, NAME, &format!("'{}' is given twice", form)),
                Some(_) => return used(err, NAME, "'-v' and '--verbose' are both given"),
                None => verbose = Some(form),
            }
            continue;
        }
        match word_found {
            Word::Short('a') if !all => all = true,
            Word::Long(option) if option == "all" && !all => all = true,
            Word::Short('n') if !dry_run => dry_run = true,
            Word::Long(option) if option == "dry-run" && !dry_run => dry_run = true,
            Word::Short('b') if plan_name.is_some() => return used(err, NAME, "the name of the plan is given twice"),
            Word::Long(ref option) if option == "name" && plan_name.is_some() => {
                return used(err, NAME, "the name of the plan is given twice")
            }
            Word::Short('b') => match parser.value() {
                Ok(value) => match a_name(word(value.as_bytes()), "-b") {
                    Ok(name) => plan_name = Some(name),
                    Err(why) => return used(err, NAME, &why),
                },
                Err(_) => return used(err, NAME, "-b needs the name of the plan"),
            },
            Word::Long(option) if option == "name" => match parser.value() {
                Ok(value) => match a_name(word(value.as_bytes()), "--name") {
                    Ok(name) => plan_name = Some(name),
                    Err(why) => return used(err, NAME, &why),
                },
                Err(_) => return used(err, NAME, "--name needs the name of the plan"),
            },
            Word::Value(value) => jobs.push(word(value.as_bytes())),
            other => {
                let refused = named(other, parser);
                return used(
                    err,
                    NAME,
                    &format!(
                        "'{}' is not known: wb plan takes -b with -F, -m or --from, or a subcommand: {}",
                        refused.escape_debug(),
                        PLAN_SUBCOMMANDS
                    ),
                );
            }
        }
    }
    // `-v` is a flag of `-b` alone.
    if let (Some(form), None) = (verbose, &plan_name) {
        return used(
            err,
            NAME,
            &format!(
                "'{}' is not known: wb plan takes -b with -F, -m or --from, or a subcommand: {}",
                form, PLAN_SUBCOMMANDS
            ),
        );
    }
    let verbose = verbose.is_some();
    intake(
        sources,
        all,
        dry_run,
        verbose,
        plan_name,
        &jobs,
        folder,
        organisation,
        out,
        err,
    )
}

/// `wb plan -b <plan> (-F <file> | -m <text>... | --from <adapter> <number>) [--source <address>] [--level <level>] [-v]`
/// (#520): a text taken into the plan, and nothing beside it: no `-a`, no job named, no `-n` and no `-F -`, as `wb plan`
/// reads no standard input.
#[allow(clippy::too_many_arguments)]
fn intake(
    mut sources: Sources,
    all: bool,
    dry_run: bool,
    verbose: bool,
    plan_name: Option<String>,
    jobs: &[String],
    folder: Option<&Path>,
    organisation: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    const NAME: &str = "wb plan";
    // `--hash-only` is refused by name before any other word is held to its form (#520).
    if sources.hash_only {
        return sources.hash_only_refused(NAME, err);
    }
    // `wb plan <job>...` and `-a` made a plan of the jobs of `wb add` until #655: a job is taken in only by its text.
    if all || !jobs.is_empty() {
        return used(
            err,
            NAME,
            &format!(
                "a job is taken into a plan by its text alone, with no -a and no job named: {}",
                FORM
            ),
        );
    }
    if !sources.any() {
        return used(err, NAME, &format!("a job is taken into a plan by its text: {}", FORM));
    }
    if dry_run {
        return used(err, NAME, &format!("-n is not taken with a text: {}", FORM));
    }
    let Some(name) = plan_name else {
        return used(
            err,
            NAME,
            &format!("a text is taken into the plan that -b names: {}", FORM),
        );
    };
    if sources.reads_input() {
        return used(
            err,
            NAME,
            "-F - reads standard input, which wb plan does not read: the text is given in a file, with -F <file>",
        );
    }
    let text = match sources.text() {
        Ok(text) => text,
        Err(why) => return used(err, NAME, &why),
    };
    let root = match set_up_root(NAME, folder, err) {
        Ok(root) => root,
        Err(code) => return code,
    };
    let base = match folder {
        Some(folder) => folder.to_path_buf(),
        None => std::env::current_dir().unwrap_or_default(),
    };
    let given = plan::Intake {
        name,
        text,
        source: sources.source,
        level: sources.level,
        hash_only: sources.hash_only,
        verbose,
    };
    plan::intake(&root, &base, organisation, &given, out, err)
}
