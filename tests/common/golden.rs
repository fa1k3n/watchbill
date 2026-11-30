//! The golden files of the JSON forms (#387): the helper that compares what a command wrote with `tests/golden/<command>/<case>.json`.
//! A file is written only where `WB_GOLDEN=write` is set.

use std::fs;
use std::path::Path;

/// Compares `output` with the file `<root>/<command>/<case>.json`. Where `write` is set the folder and the file are
/// made or replaced. Otherwise nothing is written, and a difference is an error naming the file and the first line that differs.
pub fn compare(root: &Path, command: &str, case: &str, output: &str, write: bool) -> Result<(), String> {
    let file = root.join(command).join(format!("{}.json", case));
    if write {
        let folder = file.parent().expect("a file has a folder");
        fs::create_dir_all(folder).map_err(|error| format!("{} cannot be made: {}", folder.display(), error))?;
        return fs::write(&file, output).map_err(|error| format!("{} cannot be written: {}", file.display(), error));
    }
    let held = fs::read_to_string(&file).map_err(|error| {
        format!(
            "{} cannot be read ({}); WB_GOLDEN=write makes it",
            file.display(),
            error
        )
    })?;
    if held == output {
        return Ok(());
    }
    let mut held_lines = held.split('\n');
    let mut output_lines = output.split('\n');
    let mut number = 1;
    loop {
        let (a, b) = (held_lines.next(), output_lines.next());
        if a != b {
            let show = |line: Option<&str>| match line {
                None => "(no line)".to_string(),
                Some("") => "(end of file)".to_string(),
                Some(line) => line.to_string(),
            };
            return Err(format!(
                "{} differs at line {}:\n  file:   {}\n  output: {}\nWB_GOLDEN=write replaces the file",
                file.display(),
                number,
                show(a),
                show(b)
            ));
        }
        if a.is_none() {
            return Ok(());
        }
        number += 1;
    }
}

/// True only for the word `write`.
pub fn write_asked(value: Option<&str>) -> bool {
    value == Some("write")
}

/// Compares `output` with `tests/golden/<command>/<case>.json`, and panics with the difference.
pub fn check(command: &str, case: &str, output: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden");
    let asked = std::env::var("WB_GOLDEN").ok();
    if let Err(message) = compare(&root, command, case, output, write_asked(asked.as_deref())) {
        panic!("{}", message);
    }
}
