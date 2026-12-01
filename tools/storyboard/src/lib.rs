//! The storyboard (#506, #507): from the stories of the named releases, the acceptance tests each names, and the
//! lines the test harness printed, it gives each story its state and writes a page and a pill for each release.
//!
//! A program of this repository's CI, not part of `wb`: std only, and never in the RPM. It reads files and writes
//! files; it reaches nothing. Nothing is kept from one run to the next: each run works everything out again.

use std::collections::HashMap;

/// A named release, as `releases.tsv` gives it: the milestone of its major, its name and its purpose.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub milestone: String,
    pub name: String,
    pub purpose: String,
}

impl Release {
    /// `Eight bells (1.0)` from `Eight bells` and `1.0.0`.
    pub fn label(&self) -> String {
        let short = self.milestone.strip_suffix(".0").unwrap_or(&self.milestone);
        format!("{} ({})", self.name, short)
    }
}

/// A story, as `stories.tsv` gives it: its number, whether it is open, its milestone, its title and its tests.
#[derive(Debug, Clone, PartialEq)]
pub struct Story {
    pub number: u32,
    pub open: bool,
    pub milestone: String,
    pub title: String,
    pub tests: Vec<String>,
}

/// The state of a story, from whether it is open and whether every test it names passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Closed, and every test passes.
    Accepted,
    /// Open, and a test fails or is not coded yet: progress, not a failure.
    ExpectedRed,
    /// Open, and every test passes: a test too weak, or a story that is done.
    GreenOpen,
    /// Closed, and a test fails or is not there: it blocks.
    Regression,
    /// It names no acceptance test: it is not ready for a release.
    NoTest,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Accepted => "accepted",
            State::ExpectedRed => "expected red",
            State::GreenOpen => "green, still open",
            State::Regression => "regression",
            State::NoTest => "no test yet",
        }
    }

    fn class(self) -> &'static str {
        match self {
            State::Accepted => "ok",
            State::ExpectedRed => "red",
            State::GreenOpen => "odd",
            State::Regression => "reg",
            State::NoTest => "none",
        }
    }
}

/// Reads `releases.tsv`: one release to a line, `<milestone>\t<name>\t<purpose>`.
pub fn parse_releases(text: &str) -> Result<Vec<Release>, String> {
    let mut releases = Vec::new();
    for (index, line) in lines(text) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 || fields.iter().any(|field| field.is_empty()) {
            return Err(format!(
                "releases, line {}: three fields, separated by tabs: {:?}",
                index, line
            ));
        }
        releases.push(Release {
            milestone: fields[0].to_string(),
            name: fields[1].to_string(),
            purpose: fields[2].to_string(),
        });
    }
    Ok(releases)
}

/// Reads `stories.tsv`: one story to a line, `<number>\t<open|closed>\t<milestone>\t<title>\t<tests, by commas>`.
pub fn parse_stories(text: &str) -> Result<Vec<Story>, String> {
    let mut stories = Vec::new();
    for (index, line) in lines(text) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 5 {
            return Err(format!(
                "stories, line {}: five fields, separated by tabs: {:?}",
                index, line
            ));
        }
        let number = fields[0]
            .parse()
            .map_err(|_| format!("stories, line {}: {:?} is not the number of an issue", index, fields[0]))?;
        let open = match fields[1] {
            "open" => true,
            "closed" => false,
            other => {
                return Err(format!(
                    "stories, line {}: {:?} is neither open nor closed",
                    index, other
                ))
            }
        };
        let mut tests: Vec<String> = Vec::new();
        for test in fields[4].split(',').map(str::trim).filter(|test| !test.is_empty()) {
            if !tests.iter().any(|seen| seen == test) {
                tests.push(test.to_string());
            }
        }
        stories.push(Story {
            number,
            open,
            milestone: fields[2].to_string(),
            title: fields[3].to_string(),
            tests,
        });
    }
    Ok(stories)
}

/// Reads the lines the test harness printed, `test <name> ... ok` or `... FAILED`, of the acceptance tests only.
pub fn parse_results(text: &str) -> HashMap<String, bool> {
    let mut results = HashMap::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("test ") else {
            continue;
        };
        let Some((name, outcome)) = rest.split_once(" ... ") else {
            continue;
        };
        if !name.starts_with("acceptance_") {
            continue;
        }
        match outcome.trim() {
            "ok" => {
                results.insert(name.to_string(), true);
            }
            "FAILED" => {
                results.insert(name.to_string(), false);
            }
            _ => {}
        }
    }
    results
}

/// The state of a story. A test it names that did not run counts as failing.
pub fn state(story: &Story, results: &HashMap<String, bool>) -> State {
    if story.tests.is_empty() {
        return State::NoTest;
    }
    let all_pass = story.tests.iter().all(|test| results.get(test) == Some(&true));
    match (story.open, all_pass) {
        (false, true) => State::Accepted,
        (false, false) => State::Regression,
        (true, true) => State::GreenOpen,
        (true, false) => State::ExpectedRed,
    }
}

fn of_release<'a>(release: &Release, stories: &'a [Story]) -> Vec<&'a Story> {
    stories
        .iter()
        .filter(|story| story.milestone == release.milestone)
        .collect()
}

/// The pill of a release, in the form of shields.io's endpoint.
pub fn pill(release: &Release, stories: &[Story], results: &HashMap<String, bool>) -> String {
    let mine = of_release(release, stories);
    let states: Vec<State> = mine.iter().map(|story| state(story, results)).collect();
    let accepted = states.iter().filter(|state| **state == State::Accepted).count();
    let (message, color) = if mine.is_empty() {
        ("no stories".to_string(), "lightgrey")
    } else if states.contains(&State::Regression) {
        (format!("{} of {} accepted", accepted, mine.len()), "red")
    } else if accepted == mine.len() {
        (format!("{} of {} accepted", accepted, mine.len()), "brightgreen")
    } else {
        (format!("{} of {} accepted", accepted, mine.len()), "orange")
    };
    endpoint(&release.label(), &message, color)
}

/// The pill of the regressions of every release.
pub fn regressions_pill(stories: &[Story], results: &HashMap<String, bool>) -> String {
    let count = stories
        .iter()
        .filter(|story| state(story, results) == State::Regression)
        .count();
    if count == 0 {
        endpoint("regressions", "none", "brightgreen")
    } else {
        endpoint("regressions", &count.to_string(), "red")
    }
}

fn endpoint(label: &str, message: &str, color: &str) -> String {
    format!(
        "{{\"schemaVersion\":1,\"label\":{},\"message\":{},\"color\":{}}}\n",
        json(label),
        json(message),
        json(color)
    )
}

/// The states of every story, one JSON object to a line, for the steps that come after.
pub fn states_json(stories: &[Story], results: &HashMap<String, bool>) -> String {
    let mut out = String::new();
    for story in stories {
        let tests: Vec<String> = story
            .tests
            .iter()
            .map(|test| {
                let outcome = match results.get(test) {
                    Some(true) => "passed",
                    Some(false) => "failed",
                    None => "not coded",
                };
                format!("{{\"name\":{},\"outcome\":{}}}", json(test), json(outcome))
            })
            .collect();
        out.push_str(&format!(
            "{{\"number\":{},\"milestone\":{},\"open\":{},\"state\":{},\"tests\":[{}]}}\n",
            story.number,
            json(&story.milestone),
            story.open,
            json(state(story, results).word()),
            tests.join(",")
        ));
    }
    out
}

/// The page: each release, its purpose, a bar, and its stories with their states and tests.
pub fn page(releases: &[Release], stories: &[Story], results: &HashMap<String, bool>, run: &str) -> String {
    let mut html = String::from(HEAD);
    html.push_str(&format!(
        "<h1>Watchbill: the named releases</h1>\n<p class=\"sub\">{} · rebuilt each night from the acceptance tests and the milestones; nothing is kept</p>\n",
        escape(run)
    ));
    html.push_str(LEGEND);
    for release in releases {
        let mine = of_release(release, stories);
        let states: Vec<State> = mine.iter().map(|story| state(story, results)).collect();
        let accepted = states.iter().filter(|state| **state == State::Accepted).count();
        html.push_str(&format!(
            "<section><h2>{}: {}</h2><p class=\"count\">{} of {} accepted</p>\n",
            escape(&release.label()),
            escape(&release.purpose),
            accepted,
            mine.len()
        ));
        if mine.is_empty() {
            html.push_str("<p class=\"sub\">No story yet.</p></section>\n");
            continue;
        }
        html.push_str("<div class=\"bar\">");
        for state in [
            State::Accepted,
            State::GreenOpen,
            State::ExpectedRed,
            State::Regression,
            State::NoTest,
        ] {
            let count = states.iter().filter(|seen| **seen == state).count();
            if count > 0 {
                html.push_str(&format!(
                    "<span class=\"{}\" style=\"flex:{}\"></span>",
                    state.class(),
                    count
                ));
            }
        }
        html.push_str("</div>\n<table>\n");
        for (story, state) in mine.iter().zip(&states) {
            let tests: Vec<String> = story
                .tests
                .iter()
                .map(|test| {
                    let mark = match results.get(test) {
                        Some(true) => "✓",
                        Some(false) => "✗",
                        None => "✗ not coded",
                    };
                    format!("{} {}", escape(test), mark)
                })
                .collect();
            let tests = if tests.is_empty() {
                "no acceptance test yet".to_string()
            } else {
                tests.join(" · ")
            };
            html.push_str(&format!(
                "<tr><td class=\"n\"><a href=\"https://github.com/Fa1k3n/watchbill/issues/{n}\">#{n}</a></td><td>{title}<div class=\"t\">{tests}</div></td><td class=\"s\"><span class=\"chip {class}\">{word}</span></td></tr>\n",
                n = story.number,
                title = escape(&story.title),
                tests = tests,
                class = state.class(),
                word = state.word()
            ));
        }
        html.push_str("</table></section>\n");
    }
    html.push_str("</body></html>\n");
    html
}

fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line))
        .filter(|(_, line)| !line.trim().is_empty())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const HEAD: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Watchbill: the named releases</title>
<style>
body{max-width:900px;margin:24px auto;padding:0 12px;font:15px/1.5 -apple-system,"Segoe UI",Helvetica,Arial,sans-serif;color:#1f2328}
h1{font-size:24px;margin:0}h2{font-size:17px;margin:0;padding:12px 16px;background:#f6f8fa;border-bottom:1px solid #d0d7de}
.sub,.count{color:#59636e;font-size:13px}.count{margin:6px 16px}
section{border:1px solid #d0d7de;border-radius:8px;margin:18px 0;overflow:hidden}
.bar{display:flex;height:8px;margin:0 16px 8px;border-radius:4px;overflow:hidden;background:#e6e9ed}
.bar .ok{background:#2da44e}.bar .odd{background:#d4a72c}.bar .red{background:#fb8f44}.bar .reg{background:#cf222e}.bar .none{background:#afb8c1}
table{width:100%;border-collapse:collapse;font-size:13.5px}td{padding:8px 16px;border-top:1px solid #eaeef2;vertical-align:top}
td.n{width:52px}td.s{width:150px;text-align:right}.t{color:#59636e;font-size:12px;margin-top:2px;word-break:break-word}a{color:#0969da;text-decoration:none}
.chip{display:inline-block;border-radius:10px;padding:1px 9px;font-size:11.5px;font-weight:600;white-space:nowrap}
.chip.ok{background:#dafbe1;color:#1a7f37}.chip.red{background:#fff1e5;color:#bc4c00}.chip.reg{background:#ffebe9;color:#cf222e}.chip.odd{background:#fff8c5;color:#9a6700}.chip.none{background:#eef0f3;color:#59636e}
</style></head><body>
"#;

const LEGEND: &str = "<p class=\"sub\"><span class=\"chip ok\">accepted</span> closed, its tests pass · <span class=\"chip red\">expected red</span> open, a test fails or is not coded · <span class=\"chip odd\">green, still open</span> look: a weak test, or done · <span class=\"chip reg\">regression</span> closed, a test fails: it blocks · <span class=\"chip none\">no test yet</span> not ready for a release</p>\n";
