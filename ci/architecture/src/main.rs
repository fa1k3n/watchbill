//! `architecture <base> <head>`, run by this repository's CI (#652; it was `wb check --architecture`, #579): the
//! difference between the models of `watchbill` in two exports of LikeC4, and whether the head's model is approved.
//! It takes exactly two files and nothing else; it writes nothing. Ends with 0 where nothing differs or the difference
//! is approved, 1 where it is not approved, and 2 where it was used wrongly, an export cannot be read, or the folder is
//! in no git repository.

use architecture::{approval, difference, model_of, read_export, signers, APPROVED, PROJECT, ROLE};
use std::ffi::OsString;
use std::path::Path;
use std::process::exit;

/// The usage, which ends what the program says after a wrong use.
const USAGE: &str = "usage: architecture <base> <head>\n";

/// Says `why` after the program's name, then the usage, and ends with 2.
fn used(why: &str) -> ! {
    eprint!("architecture: {}\n\n{}", why, USAGE);
    exit(2)
}

fn main() {
    let words: Vec<OsString> = std::env::args_os().skip(1).collect();
    if words.len() != 2 {
        used("it takes two files, the exports of the base and of the head");
    }
    if let Some(flag) = words.iter().find(|word| word.as_encoded_bytes().starts_with(b"-")) {
        used(&format!(
            "'{}' is not known: it takes two files and no flag",
            flag.to_string_lossy()
        ));
    }
    let root = std::env::current_dir()
        .ok()
        .and_then(|folder| folder.to_str().and_then(signers::root_of));
    let Some(root) = root else {
        eprintln!("architecture: this folder is not in a git repository. The approval of the model is read from one.");
        exit(2)
    };
    let mut models = Vec::new();
    for word in &words {
        let path = Path::new(word);
        match read_export(path).and_then(|text| model_of(&text, PROJECT)) {
            Ok(model) => models.push(model),
            Err(why) => {
                eprintln!(
                    "architecture: {} cannot be read as an export of LikeC4 (likec4 export json --skip-layout): {}.",
                    path.display(),
                    why
                );
                exit(2)
            }
        }
    }
    let (base, head) = (&models[0], &models[1]);
    let found = difference(base, head);
    if found.is_empty() {
        println!(
            "no difference: the model of {} is the same in both exports, so there is nothing to approve",
            PROJECT
        );
        exit(0)
    }
    for (heading, lines) in [
        ("The model differs:", &found.changes),
        ("Its contracts differ:", &found.contracts),
    ] {
        if !lines.is_empty() {
            println!("{}", heading);
            for line in lines {
                println!("  {}", line);
            }
        }
    }
    let hash = head.hash();
    println!("The hash of the head's model: {}", hash);
    match approval(&root, &hash) {
        Ok(said) => {
            println!("{}", said);
            exit(0)
        }
        Err(why) => {
            println!("not approved: {}.", why);
            println!(
                "A person with the role {} in {} of the default branch approves it: {} holding {} and a line feed, committed and signed on this branch.",
                ROLE,
                signers::PATH,
                APPROVED,
                hash
            );
            exit(1)
        }
    }
}
