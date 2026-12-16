//! `wb status`: its command line, not the module `crate::status`.

use super::color::{color_is_wanted, color_value};
use super::shared::{a_name, whole_plan_of};
use crate::init;
use crate::issue;
use crate::refusal;
use crate::session_status;
use crate::sessions;
use crate::status;
use crate::{given_once, named, next, quiet_of, usage_of, word, Quiet, Word};
use lexopt::Parser;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;

/// `wb status [<plan>] [--stage <word>] [-s | --porcelain | --format json] [--color[=<when>]]` (#139, #284): where each job stands, as
/// `git status` says it, and `wb status --session <hash>` (#239): what one session was given, how it ended and what came
/// back. It only reads.
pub(crate) fn run_status(parser: &mut Parser, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let used = |err: &mut dyn Write, why: String| {
        let _ = write!(err, "wb status: {}\n\n{}", why, usage_of("status"));
        2
    };
    let mut issue: Option<String> = None;
    let mut stage: Option<&'static str> = None;
    let mut session: Option<String> = None;
    let mut quiet: Option<&'static str> = None;
    // `-s` or `--short`, `--porcelain` and `--color`, each given once (#284).
    let mut short: Option<&'static str> = None;
    let mut porcelain = false;
    // Of `--short` and `--porcelain` the one given last wins, as in git.
    let mut last: Option<status::Form> = None;
    let mut color: Option<String> = None;
    // `--format json` (#378), given once.
    let mut format = false;
    loop {
        let found = match next(parser) {
            Ok(None) => break,
            Ok(Some(found)) => found,
            Err(refused) => return used(err, format!("'{}' is not known", refused)),
        };
        match quiet_of(&found, &mut quiet) {
            Quiet::Taken => continue,
            Quiet::Twice(why) => return used(err, why),
            Quiet::Not => {}
        }
        match found {
            Word::Value(value) if issue.is_none() => issue = Some(word(value.as_bytes())),
            Word::Short('s') => match given_once(&mut short, "-s") {
                Ok(()) => last = Some(status::Form::Short),
                Err(why) => return used(err, why),
            },
            Word::Long(option) if option == "short" => match given_once(&mut short, "--short") {
                Ok(()) => last = Some(status::Form::Short),
                Err(why) => return used(err, why),
            },
            Word::Long(option) if option == "porcelain" && porcelain => {
                return used(err, "'--porcelain' is given once".to_string())
            }
            Word::Long(option) if option == "porcelain" => {
                porcelain = true;
                last = Some(status::Form::Porcelain);
            }
            Word::Long(option) if option == "format" && format => {
                return used(err, "'--format' is given once".to_string())
            }
            Word::Long(option) if option == "format" => {
                // The only value is `json`: the word is docker's, as git has none (#280).
                match parser.value() {
                    Ok(value) if value.as_bytes() == b"json" => format = true,
                    Ok(value) => {
                        return used(
                            err,
                            format!(
                                "'--format' takes 'json' alone, not '{}'",
                                word(value.as_bytes()).escape_debug()
                            ),
                        )
                    }
                    Err(_) => return used(err, "'--format' needs a format: json".to_string()),
                }
            }
            Word::Long(option) if option == "color" && color.is_some() => {
                return used(err, "'--color' is given once".to_string())
            }
            Word::Long(option) if option == "color" => match color_value(parser) {
                Ok(when) => {
                    refusal::set_color(&when);
                    color = Some(when)
                }
                Err(why) => return used(err, why),
            },
            Word::Long(option) if option == "session" && session.is_some() => {
                return used(err, "'--session' is given once".to_string())
            }
            Word::Long(option) if option == "session" => {
                let Ok(value) = parser.value() else {
                    return used(err, "'--session' needs a hash".to_string());
                };
                let given = match a_name(word(value.as_bytes()), "--session") {
                    Ok(given) => given,
                    Err(why) => return used(err, why),
                };
                if !session_status::is_given_rightly(&given) {
                    return used(err, session_status::NEEDS.to_string());
                }
                session = Some(given);
            }
            Word::Long(option) if option == "stage" && stage.is_none() => {
                let Ok(value) = parser.value() else {
                    return used(err, "'--stage' needs a word".to_string());
                };
                let given = match a_name(word(value.as_bytes()), "--stage") {
                    Ok(given) => given,
                    Err(why) => return used(err, why),
                };
                match status::stage_word_of(&given) {
                    Some(word) => stage = Some(word),
                    None => {
                        return used(
                            err,
                            format!(
                                "'{}' is not a stage word of `wb status`: {}",
                                given.escape_debug(),
                                status::stage_words().join(", ")
                            ),
                        )
                    }
                }
            }
            found => {
                let refused = named(found, parser);
                return used(err, format!("'{}' is not known", refused));
            }
        }
    }
    if session.is_some() && (issue.is_some() || stage.is_some()) {
        return used(err, "'--session' takes no plan and no --stage".to_string());
    }
    if format && (short.is_some() || porcelain) {
        return used(err, "'--format' takes no --short and no --porcelain".to_string());
    }
    if format && session.is_some() {
        return used(err, "'--session' takes no --format".to_string());
    }
    if session.is_some() && (short.is_some() || porcelain || color.is_some()) {
        return used(
            err,
            "'--session' takes no --short, no --porcelain and no --color".to_string(),
        );
    }
    // Whether the lines are coloured (#284): as git, only on a terminal for `auto`, which is the default; never in the porcelain form.
    let form = if format {
        status::Form::Json
    } else {
        last.unwrap_or(status::Form::Long)
    };
    // `--color` is given and checked all the same, but the JSON form holds no colour (#378).
    let colored = color_is_wanted(color.as_deref(), false);
    let look = status::Look {
        form,
        color: colored && !matches!(form, status::Form::Porcelain | status::Form::Json),
    };
    if let Some(issue) = &issue {
        if !issue::is_name(issue) {
            return used(
                err,
                format!(
                    "'{}' is not a plan: a plan is letters, digits, '.', '_' and '-', and does not start with '.'",
                    issue.escape_debug()
                ),
            );
        }
    }
    match init::repository_root(None) {
        Err(why) => {
            let _ = writeln!(err, "wb status: {}.", why);
            2
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "wb status: this folder is not in a git repository. Watchbill is set up in one."
            );
            2
        }
        Ok(Some(root)) => match &session {
            // One session, from git alone (#239): the repository is set up as for every `wb status`.
            Some(hash) => match status::read_only(&root, err) {
                Ok(_guard) => session_status::run(&root, hash, out, err),
                Err(code) => code,
            },
            None => {
                let issue = match issue
                    .as_deref()
                    .map(|given| whole_plan_of(&root, given, "wb status", err))
                {
                    Some(Ok(whole)) => Some(whole),
                    Some(Err(code)) => return code,
                    None => None,
                };
                status::status(
                    &root,
                    issue.as_deref(),
                    stage,
                    look,
                    sessions::state_folder().as_deref(),
                    out,
                    err,
                )
            }
        },
    }
}
