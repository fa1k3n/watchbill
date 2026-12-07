//! The notes ref of `wb` before #680 (#237): `refs/notes/watchbill`.
//!
//! A `wb` before #680 wrote a note on each commit it took back from a view, naming the session's stamp, and pushed the
//! ref. Since #680 the signed end of a session names the commits taken back (`ends`), and `wb` writes no note and pushes
//! none (WB-BUILD-374); no command says what a note names. The ref is still named where a repository may hold it from
//! before: the fetch line `wb init` and `wb upgrade` add (WB-VIEW-38), what `wb status` watches, and, where a note names
//! a stamp of a plan, what the plan leaves behind (`names`, WB-STATUS-127). Nothing counts from a note.

use std::collections::{HashMap, HashSet};

use crate::issue::shown;
use crate::signers;

/// The notes ref.
pub const REF: &str = "refs/notes/watchbill";

/// The most notes that are read: far above the commits of any project.
const MOST_NOTES: usize = 200_000;

/// The most a note is read at, in bytes: a `wb` before #680 wrote two short lines.
const NOTE_CAP: u64 = 1024;

/// Whether a note of `REF` names `stamp`: its first line is `stamp: <stamp>`, and it is on a commit of this repository.
/// A notes ref that is not there names none.
pub fn names(root: &str, stamp: &str) -> Result<bool, String> {
    if signers::git(root, &["rev-parse", "--verify", "-q", REF], None).is_err() {
        return Ok(false);
    }
    let ref_arg = format!("--ref={}", REF);
    let listed = signers::git(root, &["notes", &ref_arg, "list"], None)?;
    let listed = String::from_utf8_lossy(&listed).to_string();
    // `<note blob> <annotated object>`
    let pairs: Vec<(&str, &str)> = listed.lines().filter_map(|line| line.split_once(' ')).collect();
    if pairs.len() > MOST_NOTES {
        return Err(format!("it holds more than {} notes, and no more are read", MOST_NOTES));
    }
    // Each distinct note once: notes of one text are one blob.
    let mut blobs: Vec<String> = pairs
        .iter()
        .map(|(blob, _)| blob.to_string())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    blobs.sort();
    let sizes = crate::session_status::kinds(root, &blobs)?;
    let small: Vec<String> = blobs
        .iter()
        .zip(&sizes)
        .filter(|(_, (kind, size))| kind == "blob" && *size <= NOTE_CAP)
        .map(|(blob, _)| blob.clone())
        .collect();
    let first_lines = first_lines_of(root, &small)?;
    let wanted = format!("stamp: {}", stamp);
    let mut named: Vec<String> = pairs
        .iter()
        .filter(|(blob, _)| first_lines.get(*blob).is_some_and(|first| *first == wanted))
        .map(|(_, object)| object.to_string())
        .collect();
    named.sort();
    named.dedup();
    let types = crate::session_status::kinds(root, &named)?;
    Ok(types.iter().any(|(kind, _)| kind == "commit"))
}

/// The first line of each blob of `blobs` (note blobs, each of `NOTE_CAP` bytes or less), by the blob.
fn first_lines_of(root: &str, blobs: &[String]) -> Result<HashMap<String, String>, String> {
    let mut found = HashMap::new();
    if blobs.is_empty() {
        return Ok(found);
    }
    let input: String = blobs.iter().map(|blob| format!("{}\n", blob)).collect();
    let printed = signers::git(root, &["cat-file", "--batch"], Some(input.as_bytes()))?;
    let mut at = 0;
    while at < printed.len() {
        let end = printed[at..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|end| at + end)
            .ok_or("git cat-file printed what is not an object")?;
        let head = String::from_utf8_lossy(&printed[at..end]).to_string();
        let words: Vec<&str> = head.split(' ').collect();
        let [object, "blob", size] = words.as_slice() else {
            return Err(format!(
                "git cat-file printed {} where a note was asked for",
                shown(&head)
            ));
        };
        let size: usize = size
            .parse()
            .map_err(|_| "git cat-file printed a size that is not a number".to_string())?;
        let body = printed
            .get(end + 1..end + 1 + size)
            .ok_or("git cat-file printed less than the size it gave")?;
        let first = String::from_utf8_lossy(body)
            .lines()
            .next()
            .unwrap_or("")
            .trim_end_matches('\r')
            .to_string();
        found.insert(object.to_string(), first);
        at = end + 1 + size + 1;
    }
    Ok(found)
}
