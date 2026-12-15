//! `complexity [--pill] <file>...`, run by this repository's CI (#832): the cyclomatic complexity of Rust files, one
//! integer, the sum of McCabe's number of each function (`count.rs` says what counts). With `--pill` it prints the JSON
//! that shields.io reads for the pill of the README. It writes nothing. Ends with 0 where the number is printed, 1
//! where a file cannot be read, or a comment, a literal or a bracket in it does not close, and 2 where it was used
//! wrongly.

mod count;
mod tokens;

use std::ffi::OsString;
use std::path::Path;
use std::process::exit;

/// The usage, which ends what the program says after a wrong use.
const USAGE: &str = "usage: complexity [--pill] <file>...\n";

/// Says `why` after the program's name, then the usage, and ends with 2.
fn used(why: &str) -> ! {
    eprint!("complexity: {}\n\n{}", why, USAGE);
    exit(2)
}

/// The number of one file, or why it has none.
fn number_of(path: &Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(path).map_err(|why| format!("{} cannot be read: {}", path.display(), why))?;
    let tokens = tokens::read(&text).map_err(|why| format!("{} cannot be read as Rust: {}", path.display(), why))?;
    Ok(count::number(&tokens))
}

fn main() {
    let (flags, files): (Vec<OsString>, Vec<OsString>) = std::env::args_os()
        .skip(1)
        .partition(|word| word.as_encoded_bytes().starts_with(b"-"));
    if let Some(flag) = flags.iter().find(|flag| *flag != "--pill") {
        used(&format!("'{}' is not known", flag.to_string_lossy()));
    }
    if files.is_empty() {
        used("it takes one file or more");
    }
    let mut number = 0;
    for file in &files {
        match number_of(Path::new(file)) {
            Ok(found) => number += found,
            Err(why) => {
                eprintln!("complexity: {}", why);
                exit(1)
            }
        }
    }
    if flags.is_empty() {
        println!("{}", number);
    } else {
        // In the form acceptance/storyboard/storyboard.py writes. One colour for every number: the pill judges none.
        println!(
            r#"{{"schemaVersion": 1, "label": "CC (status)", "message": "{}", "color": "blue"}}"#,
            number
        );
    }
}
