//! Whether the output is in colour.

use crate::word;
use lexopt::Parser;
use std::os::unix::ffi::OsStrExt;

/// The value of `--color[=<when>]`, as git's (#284, #354): alone it is `always`; `always`, `never` and `auto` are known.
/// `wb status` and `wb doctor` take the flag alike, through this.
pub(crate) fn color_value(parser: &mut Parser) -> Result<String, String> {
    let when = parser
        .optional_value()
        .map(|value| word(value.as_bytes()))
        .unwrap_or_else(|| "always".to_string());
    if ["always", "never", "auto"].contains(&when.as_str()) {
        Ok(when)
    } else {
        Err(format!(
            "'--color={}' is not known: the value is always, never or auto",
            when.escape_debug()
        ))
    }
}

/// Whether the colour is on for `--color=<when>` (#284, #354). `always` and `never` are what they say. `auto` is on
/// only where standard output is a terminal, `NO_COLOR` is not set or is empty, and `TERM` is not `dumb`. It is a
/// function of what it is given, so that a test gives its own.
pub fn color_is_on(
    when: &str,
    terminal: bool,
    no_color: Option<&std::ffi::OsStr>,
    term: Option<&std::ffi::OsStr>,
) -> bool {
    match when {
        "always" => true,
        "never" => false,
        _ => terminal && no_color.is_none_or(|set| set.is_empty()) && term.is_none_or(|term| term != "dumb"),
    }
}

/// `color_is_on` for this process: `NO_COLOR` and `TERM` as they are, and whether standard output (or, where `err`,
/// standard error) is a terminal, as git decides for each stream on its own. No `--color` is `auto`.
pub(crate) fn color_is_wanted(when: Option<&str>, err: bool) -> bool {
    use std::io::IsTerminal;
    color_is_on(
        when.unwrap_or("auto"),
        if err {
            std::io::stderr().is_terminal()
        } else {
            std::io::stdout().is_terminal()
        },
        std::env::var_os("NO_COLOR").as_deref(),
        std::env::var_os("TERM").as_deref(),
    )
}
