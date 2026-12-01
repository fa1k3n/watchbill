//! `storyboard <releases.tsv> <stories.tsv> <results.txt> <out> <run>`: writes `<out>/index.html`,
//! `<out>/stories.json` and `<out>/pills/<milestone>.json` and `regressions.json`. Ends with 0, with 1 where a story
//! is a regression (each named on standard error), and with 2 when used wrongly or an input cannot be read.

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use storyboard::{
    page, parse_releases, parse_results, parse_stories, pill, regressions_pill, state, states_json, State,
};

const USAGE: &str = "usage: storyboard <releases.tsv> <stories.tsv> <results.txt> <out> <run>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 5 {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    }
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("storyboard: {}", err);
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<u8, String> {
    let read = |path: &str| fs::read_to_string(path).map_err(|err| format!("{}: {}", path, err));
    let releases = parse_releases(&read(&args[0])?)?;
    let stories = parse_stories(&read(&args[1])?)?;
    let results = parse_results(&read(&args[2])?);
    let out = Path::new(&args[3]);
    let pills = out.join("pills");
    fs::create_dir_all(&pills).map_err(|err| format!("{}: {}", pills.display(), err))?;
    let write = |path: &Path, text: &str| fs::write(path, text).map_err(|err| format!("{}: {}", path.display(), err));
    write(&out.join("index.html"), &page(&releases, &stories, &results, &args[4]))?;
    write(&out.join("stories.json"), &states_json(&stories, &results))?;
    for release in &releases {
        write(
            &pills.join(format!("{}.json", release.milestone)),
            &pill(release, &stories, &results),
        )?;
    }
    write(&pills.join("regressions.json"), &regressions_pill(&stories, &results))?;
    let mut code = 0;
    for story in &stories {
        if state(story, &results) == State::Regression {
            eprintln!("regression: #{} {}", story.number, story.title);
            code = 1;
        }
    }
    Ok(code)
}
