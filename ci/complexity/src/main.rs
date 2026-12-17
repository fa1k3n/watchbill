//! `complexity [--pill | --per-function] <file>...`, run by this repository's CI (#832): the cyclomatic complexity of
//! Rust files, one integer, the sum of McCabe's number of each function (`count.rs` says what counts). With
//! `--per-function` it prints a line for each function instead, the highest first, and with `--pill` the JSON that
//! shields.io reads for the pill of the README: the highest function and the sum (#878). It writes nothing. Ends with 0
//! where it printed what was asked, 1 where a file cannot be read, or a comment, a literal or a bracket in it does not
//! close, and 2 where it was used wrongly.

mod count;
mod tokens;

use count::Function;
use std::cmp::Reverse;
use std::ffi::OsString;
use std::path::Path;
use std::process::exit;

/// The usage, which ends what the program says after a wrong use.
const USAGE: &str = "usage: complexity [--pill | --per-function] <file>...\n";

/// Says `why` after the program's name, then the usage, and ends with 2.
fn used(why: &str) -> ! {
    eprint!("complexity: {}\n\n{}", why, USAGE);
    exit(2)
}

/// The functions of one file, or why it cannot be read.
fn functions_of(path: &Path) -> Result<Vec<Function>, String> {
    let text = std::fs::read_to_string(path).map_err(|why| format!("{} cannot be read: {}", path.display(), why))?;
    let tokens = tokens::read(&text).map_err(|why| format!("{} cannot be read as Rust: {}", path.display(), why))?;
    Ok(count::functions(&tokens))
}

/// What the pill says, and its colour. The colour is a hint by the highest number alone: no gate is set.
fn message_and_colour(highest: Option<&Function>, sum: usize) -> (String, &'static str) {
    let Some(highest) = highest else {
        return (sum.to_string(), "blue");
    };
    let colour = match highest.number {
        ..=25 => "blue",
        // Amber, which shields.io has no name for.
        26..=50 => "ffbf00",
        _ => "red",
    };
    (format!("max {} {}() · {}", highest.number, highest.name, sum), colour)
}

fn main() {
    let (flags, files): (Vec<OsString>, Vec<OsString>) = std::env::args_os()
        .skip(1)
        .partition(|word| word.as_encoded_bytes().starts_with(b"-"));
    if let Some(flag) = flags.iter().find(|flag| *flag != "--pill" && *flag != "--per-function") {
        used(&format!("'{}' is not known", flag.to_string_lossy()));
    }
    let asked = |flag: &str| flags.iter().any(|given| given == flag);
    let (pill, per_function) = (asked("--pill"), asked("--per-function"));
    if pill && per_function {
        used("it takes --pill or --per-function, not both");
    }
    if files.is_empty() {
        used("it takes one file or more");
    }
    // Each function with the file it is in. The sum, the list and the pill are all worked out from these.
    let mut all: Vec<(&Path, Function)> = Vec::new();
    for file in files.iter().map(Path::new) {
        match functions_of(file) {
            Ok(functions) => all.extend(functions.into_iter().map(|function| (file, function))),
            Err(why) => {
                eprintln!("complexity: {}", why);
                exit(1)
            }
        }
    }
    // The sort is stable: equal numbers stay in the order of the files, then of the lines.
    all.sort_by_key(|(_, function)| Reverse(function.number));
    let sum: usize = all.iter().map(|(_, function)| function.number).sum();
    if per_function {
        for (file, function) in &all {
            println!(
                "{} {}:{} {}",
                function.number,
                file.display(),
                function.line,
                function.name
            );
        }
    } else if pill {
        let (message, colour) = message_and_colour(all.first().map(|(_, function)| function), sum);
        // In the form acceptance/storyboard/storyboard.py writes.
        println!(
            r#"{{"schemaVersion": 1, "label": "CC (status)", "message": "{}", "color": "{}"}}"#,
            message, colour
        );
    } else {
        println!("{}", sum);
    }
}
