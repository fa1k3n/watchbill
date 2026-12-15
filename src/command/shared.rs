//! What every command uses: the plan a prefix names, the home folder, the roles, and the words of a refusal.

use crate::init;
use crate::plan;
use crate::refusal;
use crate::rules;
use crate::{usage_of, word};
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
/// The home folder of the person who runs `wb`: `$HOME` when it is an absolute path.
pub(crate) fn home_folder() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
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
    // A branch made from a word that another plan's branch is made from too is refused (WB-JOB-283).
    match plan::word_shared(&root, &values[at].1) {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

/// Why the word `plan`, as `whole_plan` left it, names no plan, as a limit says it (WB-BUILD-464, WB-BUILD-465), or why
/// git failed. `None` where git lists the plan's ref (one it passes over as broken is not listed), and where a check
/// after this one ends with 2: outside a repository Watchbill is set up in, and for a word that is no plain name.
pub(crate) fn no_plan_of(plan: Option<&str>, folder: Option<&Path>) -> Option<String> {
    let plan = plan.filter(|plan| crate::prompt::is_plain_name(plan))?;
    let root = match folder {
        Some(folder) => init::repository_root_of(folder),
        None => init::repository_root(None),
    };
    let root = root.ok().flatten()?;
    if !Path::new(&root)
        .join(init::CONFIG_FOLDER)
        .join(init::CONFIG_FILE)
        .is_file()
    {
        return None;
    }
    match plan::no_plan_to_start(&root, plan) {
        Ok(None) => None,
        Ok(Some(why)) | Err(why) => Some(format!("{}. Nothing written.", why.trim_end_matches('.'))),
    }
}

/// The plan that `given` names in the repository at `root`, a prefix of its hash made whole (#365), or the 1 that `name`
/// ends with where the prefix names more than one plan.
pub(crate) fn whole_plan_of(root: &str, given: &str, name: &str, err: &mut dyn Write) -> Result<String, i32> {
    plan::resolve(root, given).map_err(|why| refusal::limit(err, name, format_args!("{}. Nothing read.", why)))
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
    let _ = write!(err, "{}: {}\n\n{}", name, why, usage_of(name));
    2
}

/// The value given to `flag`, as it was typed, where it is a name or a word (#754): one that begins with `-`, `-` alone
/// too, is another flag in the place of the name. `Err` why it is used wrongly. A value that is no name, as a message or
/// a path, is taken as it is and never asked here.
pub(crate) fn a_name(value: String, flag: &str) -> Result<String, String> {
    if value.starts_with('-') {
        return Err(format!(
            "'{}' is not a name for '{}': a name does not begin with '-'",
            value.escape_debug(),
            flag
        ));
    }
    Ok(value)
}

/// The value of a placeholder among the values of a prompt.
pub(crate) fn value_of<'a>(values: &'a [(&'static str, String)], name: &str) -> Option<&'a str> {
    values
        .iter()
        .find(|(given, _)| *given == name)
        .map(|(_, value)| value.as_str())
}
