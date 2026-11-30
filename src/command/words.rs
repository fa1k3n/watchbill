//! The words of `wb start`, `wb prompt` and `wb list`, and the line that reads them.

use super::list::run_list;
use super::stamps::{one_line, stamp_fault};
use super::start::run_start;
use crate::init;
use crate::plan;
use crate::prompt;
use crate::refusal;
use crate::rules;
use crate::view;
use crate::{named, next, quiet_of, word, Quiet, Word, USAGE};
use lexopt::Parser;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `wb start <role>`, with the role and the words after it, in the repository of `folder`, with the organisation's
/// file at `organisation`, and `terminal` the answer to whether standard input and output are a terminal
/// (#84), and `state` the state folder the lines of the start are written below, or none (#124). `run` gives
/// the folder it runs in, the path fixed in `wb`, what the terminal says, and `sessions::state_folder`; this
/// is so that a test can give its own, as `prompt` does.
pub fn start(
    args: &[OsString],
    folder: &Path,
    organisation: &Path,
    terminal: bool,
    state: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let home = home_folder();
    let machine = Machine {
        organisation,
        terminal,
        state,
        sandbox: Path::new(view::BWRAP),
        home: home.as_deref(),
    };
    start_on(args, folder, &machine, out, err)
}

/// What `wb start <role>` takes from the machine it runs on. `run` gives the path of the organisation's file fixed in
/// `wb`, what the terminal says, `sessions::state_folder`, bubblewrap at `view::BWRAP` and `$HOME`; a test gives
/// its own.
pub struct Machine<'a> {
    /// The organisation's file (#93).
    pub organisation: &'a Path,
    /// Whether standard input and output are a terminal (#84).
    pub terminal: bool,
    /// The state folder the lines of the start (#124) and the views (#126) are written below, or none.
    pub state: Option<&'a Path>,
    /// bubblewrap, which a session in a view runs in (#126).
    pub sandbox: &'a Path,
    /// The home folder that `~/` of a runner's `binds` names, or none.
    pub home: Option<&'a Path>,
}

/// The home folder of the person who runs `wb`: `$HOME` when it is an absolute path.
pub(crate) fn home_folder() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// `wb start <role>`, as `start` runs it, on the machine `machine` says.
pub fn start_on(args: &[OsString], folder: &Path, machine: &Machine, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = start_words(args, folder, machine, out, err);
    refusal::ended(code, err)
}

fn start_words(args: &[OsString], folder: &Path, machine: &Machine, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut parser = Parser::from_args(args.iter().cloned());
    match next(&mut parser) {
        Ok(Some(Word::Value(value))) if value.to_str() == Some("start") => {
            run_start_word(&mut parser, Some(folder), machine, out, err)
        }
        Ok(Some(Word::Value(value))) if value.to_str().is_some_and(|role| STARTED.contains(&role)) => {
            old_form(args, err)
        }
        _ => {
            let _ = write!(
                err,
                "wb: no command '{}'\n\n{}",
                word(args.first().map(|arg| arg.as_bytes()).unwrap_or_default()),
                USAGE
            );
            2
        }
    }
}

/// A plan named by a prefix of its hash is the plan of that hash (#365): the value `plan` of `values` made whole, in the
/// repository of `folder` (or of the folder `wb` runs in). Nothing is changed outside a repository, or where no plan
/// has the prefix. `Err` where a prefix names more than one plan.
pub(crate) fn whole_plan(values: &mut [(&'static str, String)], folder: Option<&Path>) -> Result<(), String> {
    let Some(at) = values.iter().position(|(given, _)| *given == "plan") else {
        return Ok(());
    };
    let root = match folder {
        Some(folder) => init::repository_root_of(folder),
        None => init::repository_root(None),
    };
    let Ok(Some(root)) = root else {
        return Ok(());
    };
    values[at].1 = plan::resolve(&root, &values[at].1)?;
    Ok(())
}

/// The plan that `given` names in the repository at `root`, a prefix of its hash made whole (#365), or the 1 that `name`
/// ends with where the prefix names more than one plan.
pub(crate) fn whole_plan_of(root: &str, given: &str, name: &str, err: &mut dyn Write) -> Result<String, i32> {
    plan::resolve(root, given).map_err(|why| refusal::limit(err, name, format_args!("{}. Nothing read.", why)))
}

/// `wb start <role> …`: the word after `start` is the role, or the start is refused with 2, naming the roles.
pub(crate) fn run_start_word(
    parser: &mut Parser,
    folder: Option<&Path>,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let roles = STARTED.join(", ");
    // `-q` is taken before the role too, as git takes an option before its arguments.
    let mut quiet: Option<&'static str> = None;
    let first = loop {
        match next(parser) {
            Ok(Some(found)) => match quiet_of(&found, &mut quiet) {
                Quiet::Taken => continue,
                Quiet::Twice(why) => return used(err, "wb start", &why),
                Quiet::Not => break Ok(Some(found)),
            },
            other => break other,
        }
    };
    match first {
        Ok(Some(Word::Long(option))) if option == "list" => {
            run_list((true, false), quiet, parser, folder, machine, out, err)
        }
        Ok(Some(Word::Long(option))) if option == "verbose" => {
            run_list((false, true), quiet, parser, folder, machine, out, err)
        }
        Ok(Some(Word::Short('v'))) => run_list((false, true), quiet, parser, folder, machine, out, err),
        Ok(Some(Word::Value(value))) if value.to_str().is_some_and(|role| STARTED.contains(&role)) => {
            let role = word(value.as_bytes());
            run_start(&role, quiet, parser, folder, machine, out, err)
        }
        // A role named as it was until 0.13.0 is not taken (#406): the new name is said.
        Ok(Some(Word::Value(value))) if value.to_str().and_then(rules::renamed).is_some() => {
            let old = word(value.as_bytes());
            used(err, "wb start", &renamed_role(&old))
        }
        Ok(None) => used(err, "wb start", &format!("a role is needed: {}", roles)),
        Ok(Some(found)) => {
            let given = named(found, parser);
            used(
                err,
                "wb start",
                &format!("'{}' is not a role of the revision: {}", given.escape_debug(), roles),
            )
        }
        Err(given) => used(
            err,
            "wb start",
            &format!("'{}' is not a role of the revision: {}", given.escape_debug(), roles),
        ),
    }
}

/// A word as a shell takes it back as one word: as it is where it holds only plain characters, else in single quotes.
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// `wb start <role> …`, which `wb start <role> …` replaced (#175): ends with 2 and says the new form, with the words
/// as they were given.
pub(crate) fn old_form(args: &[OsString], err: &mut dyn Write) -> i32 {
    let words: Vec<String> = args.iter().map(|arg| quoted(&word(arg.as_bytes()))).collect();
    let _ = writeln!(
        err,
        "wb: {} is not a command any more: use: wb start {}",
        words[0],
        words.join(" ")
    );
    2
}

/// The roles that `wb start` starts a session of (#84, #175), each named for the one who does it (#406).
pub(crate) const STARTED: [&str; 5] = ["planner", "tester", "coder", "reviewer", "fixer"];

/// Why a role named as it was until 0.13.0 is used wrongly (#406), with the name it has now.
pub(crate) fn renamed_role(old: &str) -> String {
    let new = rules::renamed(old).unwrap_or_default();
    format!(
        "'{}' is the role {} since 0.13.0: use {}. The roles: {}",
        old,
        new,
        new,
        STARTED.join(", ")
    )
}

/// Says that a command was used wrongly, then the usage, and gives 2.
pub(crate) fn used(err: &mut dyn Write, name: &str, why: &str) -> i32 {
    let _ = write!(err, "{}: {}\n\n{}", name, why, USAGE);
    2
}

/// The value of a placeholder among the values of a prompt.
pub(crate) fn value_of<'a>(values: &'a [(&'static str, String)], name: &str) -> Option<&'a str> {
    values
        .iter()
        .find(|(given, _)| *given == name)
        .map(|(_, value)| value.as_str())
}

/// What `wb prompt <role> …` or `wb start <role> …` was given.
pub(crate) struct Words {
    pub(crate) role: String,
    /// The value of each placeholder given, the plan word among them as `plan`.
    pub(crate) values: Vec<(&'static str, String)>,
    pub(crate) parts: bool,
    pub(crate) stamp: bool,
    /// `--show-origin`: print the prompt with a line before each part that says where it comes from (#291).
    pub(crate) show_origin: bool,
    /// `--prompt` of `wb start <role>`: print the prompt, as `wb prompt` does.
    pub(crate) print: bool,
    pub(crate) runner: Option<String>,
    /// `--ignore-local` of `wb start <role>`: a local change under `reads` does not stop the start (#172).
    pub(crate) ignore_local: bool,
    /// `--ignore-kept` of `wb start <role>`: a view kept with work not taken back does not stop the start (#222).
    pub(crate) ignore_kept: bool,
    /// `--take-back` of `wb start <role> <plan>`: take back the kept view of that role and issue (#223).
    pub(crate) take_back: bool,
    /// `--ignore-branch` of `wb start <role>`: a checkout on a branch that is neither the stamp's nor the default
    /// branch does not stop the start (#296).
    pub(crate) ignore_branch: bool,
    /// `--no-push` of `wb start <role>`: the branch is not pushed and no change is opened after the session; the
    /// commands are said, as before #151.
    pub(crate) no_push: bool,
}

impl Words {
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        value_of(&self.values, name)
    }

    /// Only what `wb prompt` does: print, and post and start nothing.
    pub(crate) fn prints(&self) -> bool {
        self.print || self.stamp || self.parts || self.show_origin
    }

    /// A reviewer or a fixer of a change with no plan (#116).
    pub(crate) fn alone(&self) -> bool {
        self.get("plan").is_none() && prompt::ALONE.contains(&self.role.as_str()) && self.get("change").is_some()
    }
}

/// Reads the words of `wb prompt`, where the first word is the role, or of `wb start <role>`, where `role` is given
/// and `--prompt` is taken too. What `wb prompt` refuses as used wrongly is refused here, in its order, with
/// its words after `name`. The status of a refusal is the error.
pub(crate) fn read_words(
    parser: &mut Parser,
    mut quiet: Option<&'static str>,
    name: &str,
    role: Option<&str>,
    err: &mut dyn Write,
) -> Result<Words, i32> {
    let starter = role.is_some();
    let mut role: Option<String> = role.map(str::to_string);
    let mut issue_word: Option<String> = None;
    let mut values: Vec<(&'static str, String)> = Vec::new();
    let (mut parts, mut stamp, mut print, mut ignore_local, mut ignore_kept, mut take_back) =
        (false, false, false, false, false, false);
    let (mut ignore_branch, mut no_push, mut show_origin) = (false, false, false);
    let mut runner: Option<String> = None;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return Err(used(err, name, &format!("'{}' is not known", refused))),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return Err(used(err, name, &why)),
            Quiet::Not => {}
        }
        match found {
            Word::Long(option)
                if option == "parts"
                    || option == "stamp"
                    || option == "show-origin"
                    || (starter
                        && (option == "prompt"
                            || option == "ignore-local"
                            || option == "ignore-kept"
                            || option == "ignore-branch"
                            || option == "take-back"
                            || option == "no-push")) =>
            {
                let flag = match option.as_str() {
                    "parts" => &mut parts,
                    "stamp" => &mut stamp,
                    "show-origin" => &mut show_origin,
                    "ignore-local" => &mut ignore_local,
                    "ignore-kept" => &mut ignore_kept,
                    "ignore-branch" => &mut ignore_branch,
                    "no-push" => &mut no_push,
                    "take-back" => &mut take_back,
                    _ => &mut print,
                };
                if *flag {
                    return Err(used(err, name, &format!("'--{}' is given twice", option)));
                }
                *flag = true;
            }
            Word::Long(option) if option == "runner" => {
                let Ok(value) = parser.value() else {
                    return Err(used(err, name, "'--runner' needs a value"));
                };
                let Ok(value) = value.into_string() else {
                    return Err(used(err, name, "the value of '--runner' is not UTF-8 text"));
                };
                if value.is_empty() {
                    return Err(used(err, name, "the value of '--runner' is empty"));
                }
                if runner.is_some() {
                    return Err(used(err, name, "'--runner' is given twice"));
                }
                if !one_line(&value) {
                    return Err(used(
                        err,
                        name,
                        "the value of '--runner' holds a control character or a line break, or white space at its start or end, and a stamp holds it as one line",
                    ));
                }
                runner = Some(value);
            }
            Word::Long(option) if prompt::PLACEHOLDERS.contains(&option.as_str()) => {
                let placeholder = prompt::PLACEHOLDERS.iter().find(|known| **known == option).unwrap();
                // A value is whatever follows, also when it starts with `-`.
                let value = match parser.value() {
                    Ok(value) => value,
                    Err(_) => return Err(used(err, name, &format!("'--{}' needs a value", option))),
                };
                let Ok(value) = value.into_string() else {
                    return Err(used(
                        err,
                        name,
                        &format!("the value of '--{}' is not UTF-8 text", option),
                    ));
                };
                if value.is_empty() {
                    return Err(used(err, name, &format!("the value of '--{}' is empty", option)));
                }
                if values.iter().any(|(given, _)| given == placeholder) {
                    return Err(used(err, name, &format!("'--{}' is given twice", option)));
                }
                values.push((placeholder, value));
            }
            Word::Value(value) if role.is_none() => role = Some(word(value.as_bytes())),
            Word::Value(value) if issue_word.is_none() => issue_word = Some(word(value.as_bytes())),
            found => {
                let refused = named(found, parser);
                return Err(used(err, name, &format!("'{}' is not known", refused)));
            }
        }
    }
    let Some(role) = role else {
        return Err(used(err, name, "a role is needed"));
    };
    if rules::renamed(&role).is_some() {
        return Err(used(err, name, &renamed_role(&role)));
    }
    if stamp && parts {
        return Err(used(err, name, "'--stamp' and '--parts' are not used together"));
    }
    if show_origin && (stamp || parts) {
        let other = if stamp { "--stamp" } else { "--parts" };
        return Err(used(
            err,
            name,
            &format!("'--show-origin' and '{}' are not used together", other),
        ));
    }
    // A session that `wb start <role>` starts takes the organisation's default runner, when none is given (#84).
    let prints = !starter || print || stamp || parts || show_origin;
    if role == "planner" && runner.is_none() && prints {
        return Err(used(
            err,
            name,
            "the planner is handed out only to a runner that the organisation's file clears for it: give '--runner <name>'",
        ));
    }
    if let Some(word) = issue_word {
        if values.iter().any(|(given, _)| *given == "plan") {
            return Err(used(err, name, "the plan is given as a word and as '--plan'"));
        }
        if word.is_empty() {
            return Err(used(err, name, "the plan word is empty"));
        }
        values.push(("plan", word));
    }
    // Only the reviewer and the fixer take a change alone, with no plan (#116). The tester and the coder
    // work for a plan, and are used wrongly without one.
    let has_issue = values.iter().any(|(given, _)| *given == "plan");
    if !has_issue && (role == "tester" || role == "coder") {
        return Err(used(
            err,
            name,
            &format!(
                "the {} is handed out for a plan: give it as the word after the role, or as '--plan'",
                role
            ),
        ));
    }
    // A stamp printed, or posted by `wb start <role>`, holds each value as one line.
    if stamp || !prints {
        if let Some(why) = stamp_fault(&values) {
            return Err(used(err, name, &why));
        }
    }
    Ok(Words {
        role,
        values,
        parts,
        stamp,
        show_origin,
        print,
        runner,
        ignore_local,
        ignore_kept,
        take_back,
        ignore_branch,
        no_push,
    })
}
