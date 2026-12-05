//! Reading the commits of the view one by one, and putting the ones that pass on the branch.

use super::back::{Back, Taken, Vet};
use super::git::{git, line, run_git_status};
use super::make::{checked_out, checked_out_elsewhere, new_folder, remove, tip_of, View};
use super::shared::{head_of, short};
use super::vet::{
    changes_of, covered, not_allowed, not_standard, raw_of, untracked_in_checkout, Allowed, Change, Raw, Rule,
};
use crate::starter::parts;
use std::fs;
use std::path::{Path, PathBuf};

/// The subject of a commit of a view, read with a cap: a message over 64 KiB is not read, and a subject is cut at
/// 200 characters.
pub(super) fn subject_capped(on: &dyn Fn(&[&str]) -> Result<Vec<u8>, String>, commit: &str) -> Result<String, String> {
    let size: u64 = line(&on(&["cat-file", "-s", commit])?)
        .parse()
        .map_err(|_| format!("the size of the commit {} is not a number", short(commit)))?;
    if size > 64 * 1024 {
        return Ok(format!("(a commit of {} bytes, not read)", size));
    }
    let bytes = on(&["cat-file", "commit", commit])?;
    let split = bytes
        .windows(2)
        .position(|two| two == b"\n\n")
        .map(|at| at + 2)
        .unwrap_or(bytes.len());
    let first = String::from_utf8_lossy(&bytes[split..])
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .take(200)
        .collect::<String>();
    Ok(crate::issue::shown(&first))
}

/// A repository of `wb`'s own, through which the objects of a view are read, and removed when it is dropped.
pub(super) struct Store {
    pub(super) path: PathBuf,
}

impl Store {
    pub(super) fn new(view: &View) -> Result<Store, String> {
        let git_dir = view.folder.join(".git");
        let objects = git_dir.join("objects");
        for folder in [&git_dir, &objects] {
            match fs::symlink_metadata(folder) {
                Ok(found) if found.is_dir() => {}
                _ => {
                    return Err(format!(
                        "{} is not the folder it was made as, and nothing of the view is read through it",
                        folder.display()
                    ))
                }
            }
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.subsec_nanos())
            .unwrap_or(0);
        let path = new_folder(
            &std::env::temp_dir(),
            &format!("wb-view-{}-{}", std::process::id(), nanos),
        )?;
        let store = Store { path };
        git(&store.path, &["init", "-q", "--bare", "--template=", "."], &[], None)?;
        let alternates = store.path.join("objects/info");
        fs::create_dir_all(&alternates).map_err(|error| error.to_string())?;
        let line = format!("{}\n", objects.display());
        fs::write(alternates.join("alternates"), line).map_err(|error| error.to_string())?;
        Ok(store)
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = remove(&self.path);
    }
}

/// Takes the commits of the view back onto the branch, as far as they keep to the lists. The error is why none
/// could be taken.
pub(super) fn commits(
    root: &str,
    view: &View,
    store: &Path,
    allowed: &Allowed,
    build_files: &[String],
    taken: &Taken,
    vet: Option<&Vet>,
    back: &mut Back,
) -> Result<(), String> {
    let later = taken.later();
    let head = head_of(&view.folder.join(".git"))?;
    if head == view.base {
        return Ok(());
    }
    // The commits go onto the stamp's branch, whichever branch is checked out (#296). At the end of a session it is
    // as it was when the view was made; after the session (#223) it is as it is now. Where it is not there, it is
    // made at the commit the view was made from. Where it is there, its commit is that one or a descendant of it, and
    // the commits go on top of it once their paths are seen to be untouched.
    let expected = match taken {
        Taken::AtTheEnd(at) => at.clone(),
        Taken::Later(..) => tip_of(root, &view.branch)?,
    };
    let onto = expected.clone().unwrap_or_else(|| view.head.clone());
    if onto != view.head
        && git(
            Path::new(root),
            &["merge-base", "--is-ancestor", &view.head, &onto],
            &[],
            None,
        )
        .is_err()
    {
        // Behind the commit the view was made from, or gone apart from it: said as what it is (#298).
        let behind = git(
            Path::new(root),
            &["merge-base", "--is-ancestor", &onto, &view.head],
            &[],
            None,
        )
        .is_ok();
        let how = if behind { "is behind" } else { "has gone apart from" };
        return Err(format!(
            "the branch {} is at {}, which {} {}, the commit the view was made from, so nothing is taken back",
            view.branch_name(),
            short(&onto),
            how,
            short(&view.head)
        ));
    }
    let moved;
    let (view, origin) = if onto != view.head {
        moved = View {
            head: onto,
            ..view.clone()
        };
        (&moved, Some(view.head.clone()))
    } else {
        (view, None)
    };
    let rule = match allowed {
        Allowed::Changes(changes) => Rule::Changes(covered(root, &view.head, changes)?),
        Allowed::IssueFile(file) => Rule::IssueFile(file.clone()),
        Allowed::Whole => Rule::Whole,
    };
    if git(store, &["merge-base", "--is-ancestor", &view.base, &head], &[], None).is_err() {
        return Err(format!(
            "the view's HEAD, {}, does not come from the commit the view was made with",
            short(&head)
        ));
    }
    let listed = git(
        store,
        &[
            "rev-list",
            "--first-parent",
            "--reverse",
            "--parents",
            &format!("{}..{}", view.base, head),
        ],
        &[],
        None,
    )?;
    let listed = String::from_utf8_lossy(&listed).to_string();
    // The commits that an earlier take-back put on the branch come first, in a row, and are not taken again (#277).
    let mut parent = view.base.clone();
    let mut skipped = 0;
    for line in listed.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        if words.len() == 2 && words[1] == parent && taken.already().iter().any(|done| done == words[0]) {
            parent = words[0].to_string();
            skipped += 1;
        } else {
            break;
        }
    }
    // What was said is what is taken: the count found now is the one said, or nothing is taken.
    if let Some(said) = later {
        let found = listed.lines().count() - skipped;
        if found != said {
            return Err(format!(
                "the view holds {} commits now, and {} were said, so nothing is taken back",
                found, said
            ));
        }
    }
    // The working tree of the checkout is written only where the branch is checked out there (#299).
    let on_the_branch = checked_out(root).map_or(true, |found| found.as_deref() == Some(view.branch.as_str()));
    // Each commit of the view, its parent and what it changes, until one is refused.
    let mut wanted: Vec<(String, Raw, Vec<Change>)> = Vec::new();
    for line in listed.lines().skip(skipped) {
        let words: Vec<&str> = line.split(' ').collect();
        let commit = words[0].to_string();
        let raw = raw_of(store, &commit)?;
        if back.refused.is_some() {
            back.after.push((commit, raw.subject()));
            continue;
        }
        let why = if words.len() != 2 {
            Some("it has not one parent, and a merge is not taken".to_string())
        } else if words[1] != parent {
            Some(format!("its parent is not {}", short(&parent)))
        } else {
            let found = changes_of(store, &parent, &commit)?;
            let mut faults: Vec<String> = found
                .iter()
                .filter_map(|change| not_allowed(&change.path, &change.mode, &rule, build_files))
                .collect();
            faults.extend(
                found
                    .iter()
                    .filter(|change| change.mode == "160000")
                    .map(|change| format!("{} is a submodule", crate::issue::shown(&change.path))),
            );
            // A path that the checkout holds untracked, ignored or not, would be written over by the fast-forward without
            // a word (#202): it is refused, whatever may come back.
            // The planner's file goes on the plan's ref, not into the checkout (#404): nothing is written over there.
            // Nor where the branch is not checked out (#299): only its ref moves.
            if faults.is_empty() && on_the_branch && !matches!(rule, Rule::IssueFile(_)) {
                for change in found.iter().filter(|change| change.mode != "000000") {
                    if let Some(found) = untracked_in_checkout(root, &view.head, &change.path)? {
                        faults.push(format!(
                            "{} is in the checkout and not tracked there, and would be written over",
                            crate::issue::shown(&found)
                        ));
                    }
                }
            }
            // The paths are judged first: a tree that holds a path git does not take is said so, not as odd.
            if faults.is_empty() {
                if let Some(why) = not_standard(store, &parent, &commit)? {
                    faults.push(why);
                }
            }
            if faults.is_empty() {
                wanted.push((commit.clone(), raw, found));
                parent = commit;
                continue;
            }
            Some(faults.join(", "))
        };
        back.refused = Some((commit, raw.subject(), why.unwrap_or_default()));
    }
    if wanted.is_empty() {
        return Ok(());
    }
    // The check of the role's commits (#406): where it refuses, none is taken, and the first is refused with its words.
    if let Some(vet) = vet {
        let seen: Vec<(String, String, Vec<String>)> = wanted
            .iter()
            .map(|(commit, raw, found)| {
                (
                    commit.clone(),
                    raw.subject(),
                    found.iter().map(|change| change.path.clone()).collect(),
                )
            })
            .collect();
        if let Err(why) = vet(&seen) {
            let mut later_ones: Vec<(String, String)> = wanted
                .iter()
                .skip(1)
                .map(|(commit, raw, _)| (commit.clone(), raw.subject()))
                .collect();
            // A commit the rules refused already comes after them, not taken either.
            if let Some((commit, subject, _)) = back.refused.take() {
                later_ones.push((commit, subject));
            }
            later_ones.append(&mut back.after);
            back.after = later_ones;
            let (commit, raw, _) = &wanted[0];
            back.refused = Some((commit.clone(), raw.subject(), why));
            return Ok(());
        }
    }
    // The planner's commits change its plan's file alone, which lives on the plan's ref (#404): what comes back is the
    // file as the last of them holds it, which `wb start` writes there. Nothing is put on the branch.
    if let Rule::IssueFile(file) = &rule {
        let last = wanted
            .iter()
            .rev()
            .flat_map(|(_, _, found)| found.iter())
            .find(|change| parts(&change.path) == parts(file));
        back.file = match last {
            Some(change) if change.mode != "000000" => {
                let size = line(&git(store, &["cat-file", "-s", &change.object], &[], None)?);
                if size.parse::<u64>().unwrap_or(u64::MAX) > crate::issue::MAX_BYTES {
                    return Err(format!(
                        "{} is larger than 1 MiB, and a plan's file is not, so nothing is taken back",
                        crate::issue::shown(file)
                    ));
                }
                Some(git(store, &["cat-file", "blob", &change.object], &[], None)?)
            }
            _ => None,
        };
        return Ok(());
    }
    // The branch moved on since the view was made: what it changed must not meet what the commits change.
    if let Some(origin) = origin.filter(|origin| *origin != view.head) {
        let theirs = changes_of(Path::new(root), &origin, &view.head)?;
        let meets = |one: &str, other: &str| {
            one == other
                || one.strip_prefix(other).is_some_and(|rest| rest.starts_with('/'))
                || other.strip_prefix(one).is_some_and(|rest| rest.starts_with('/'))
        };
        let touched = wanted.iter().flat_map(|(_, _, found)| found.iter()).find_map(|change| {
            theirs
                .iter()
                .find(|their| meets(&their.path, &change.path))
                .map(|their| their.path.clone())
        });
        if let Some(path) = touched {
            back.after.splice(
                0..0,
                wanted.iter().map(|(commit, raw, _)| (commit.clone(), raw.subject())),
            );
            return Err(format!(
                "the branch {} has moved on from {} to {}, and a commit there changes {}, which a commit of the view changes too, so nothing is taken back",
                view.branch_name(),
                short(&origin),
                short(&view.head),
                crate::issue::shown(&path)
            ));
        }
    }
    // The branch is where it was found, or nothing is taken: made, moved or deleted since, it is not written over.
    // One that another worktree has checked out is not moved under its files.
    let not_taken = |back: &mut Back| {
        back.after.splice(
            0..0,
            wanted.iter().map(|(commit, raw, _)| (commit.clone(), raw.subject())),
        );
    };
    let since = if later.is_some() {
        "since the take-back began"
    } else {
        "since the view was made"
    };
    let now = match tip_of(root, &view.branch) {
        Ok(now) => now,
        Err(why) => {
            not_taken(back);
            return Err(format!(
                "the branch {} could not be read, so nothing is taken back: {}",
                view.branch_name(),
                why
            ));
        }
    };
    if now != expected {
        not_taken(back);
        let how = match (&expected, &now) {
            (None, Some(now)) => format!("was made, at {}, {}", short(now), since),
            (Some(was), None) => format!("was at {} and is deleted {}", short(was), since),
            (Some(was), Some(now)) => format!("has moved from {} to {} {}", short(was), short(now), since),
            (None, None) => String::new(),
        };
        return Err(format!(
            "the branch {} {}, so nothing is taken back",
            view.branch_name(),
            how
        ));
    }
    let here = match checked_out(root) {
        Ok(found) => found.as_deref() == Some(view.branch.as_str()),
        Err(why) => {
            not_taken(back);
            return Err(format!(
                "the branch checked out could not be read, so nothing is taken back: {}",
                why
            ));
        }
    };
    if !here {
        match checked_out_elsewhere(root, &view.branch) {
            Ok(None) => {}
            Ok(Some(tree)) => {
                not_taken(back);
                return Err(format!(
                    "the branch {} is checked out in the worktree {}, and moving it would leave its files behind, so nothing is taken back",
                    view.branch_name(),
                    crate::issue::shown(&tree)
                ));
            }
            Err(why) => {
                not_taken(back);
                return Err(format!(
                    "the worktrees of the repository could not be read, so nothing is taken back: {}",
                    why
                ));
            }
        }
    }
    // Where the branch is checked out, its working tree moves with it, as git would move it (#299): a local change to a
    // path the commits change is in the way, and nothing is taken back or written.
    if here {
        let mut paths: Vec<String> = wanted
            .iter()
            .flat_map(|(_, _, found)| found.iter().map(|change| change.path.clone()))
            .collect();
        paths.sort();
        paths.dedup();
        let in_the_way = match super::paths::modified(root, &paths) {
            Ok(found) => found,
            Err(why) => {
                not_taken(back);
                return Err(format!(
                    "the local changes of the checkout could not be looked at, so nothing is taken back: {}",
                    why
                ));
            }
        };
        if !in_the_way.is_empty() {
            not_taken(back);
            back.in_the_way = true;
            let named: Vec<String> = in_the_way.iter().map(|path| crate::issue::shown(path)).collect();
            return Err(format!(
                "{} is checked out, and a local change is in the way of the commits that would come back onto it, so nothing is taken back: {}. Commit the change or put it away (git stash), and take back again",
                view.branch_name(),
                named.join(", ")
            ));
        }
    }
    // The files of the commits, into the checkout's own store.
    let root = Path::new(root);
    let mut objects: Vec<u8> = Vec::new();
    for (_, _, found) in &wanted {
        for change in found.iter().filter(|change| change.mode != "000000") {
            objects.extend_from_slice(format!("{}\n", change.object).as_bytes());
        }
    }
    if !objects.is_empty() {
        let pack = git(store, &["pack-objects", "--stdout", "-q"], &[], Some(&objects))?;
        git(root, &["unpack-objects", "-q"], &[], Some(&pack))?;
    }
    // Each commit again, on the branch, by an index of `wb`'s own: the tree of the one before, with its changes.
    let index = store.join("index-of-the-checkout");
    let env = [("GIT_INDEX_FILE", index.as_path())];
    git(root, &["read-tree", &view.head], &env, None)?;
    let zero = "0".repeat(view.head.len());
    let mut tip = view.head.clone();
    let mut before = line(&git(
        root,
        &["rev-parse", &format!("{}^{{tree}}", view.head)],
        &[],
        None,
    )?);
    let mut made: Vec<(String, String)> = Vec::new();
    let mut from: Vec<String> = Vec::new();
    for (index, (commit, raw, found)) in wanted.iter().enumerate() {
        let mut info: Vec<u8> = Vec::new();
        for change in found {
            let line = if change.mode == "000000" {
                format!("0 {}\t{}", zero, change.path)
            } else {
                format!("{} {}\t{}", change.mode, change.object, change.path)
            };
            info.extend_from_slice(line.as_bytes());
            info.push(0);
        }
        git(root, &["update-index", "-z", "--index-info"], &env, Some(&info))?;
        let tree = line(&git(root, &["write-tree"], &env, None)?);
        // The commit is taken as it was made: what it changes against the one before is what the view's commit
        // changed, path for path, mode and file; or it is refused, and none after it is taken. The tree of the
        // view holds fewer paths than the checkout's, so the changes are compared, not the trees.
        let put = changes_of(root, &before, &tree)?;
        let key = |change: &Change| (change.path.clone(), change.mode.clone(), change.object.clone());
        let (mut put, mut made_in_view): (Vec<_>, Vec<_>) =
            (put.iter().map(key).collect(), found.iter().map(key).collect());
        put.sort();
        made_in_view.sort();
        if put != made_in_view {
            let mut after: Vec<(String, String)> = wanted[index + 1..]
                .iter()
                .map(|(commit, raw, _)| (commit.clone(), raw.subject()))
                .collect();
            if let Some((earlier, subject, _)) = back.refused.take() {
                after.push((earlier, subject));
            }
            after.append(&mut back.after);
            back.after = after;
            let first = put
                .iter()
                .chain(&made_in_view)
                .find(|one| !(put.contains(one) && made_in_view.contains(one)));
            let at = first
                .map(|(path, _, _)| format!(": at {}", crate::issue::shown(path)))
                .unwrap_or_default();
            let why = format!(
                "the commit that would be put on the branch differs from the one made in the view{}",
                at
            );
            back.refused = Some((commit.clone(), raw.subject(), why));
            break;
        }
        let (author, email, date) = &raw.author;
        let who = [
            ("GIT_AUTHOR_NAME", Path::new(author)),
            ("GIT_AUTHOR_EMAIL", Path::new(email)),
            ("GIT_AUTHOR_DATE", Path::new(date)),
        ];
        tip = line(&git(
            root,
            &["commit-tree", &tree, "-p", &tip],
            &who,
            Some(&raw.message),
        )?);
        before = tree;
        made.push((tip.clone(), raw.subject()));
        from.push(commit.clone());
    }
    if made.is_empty() {
        return Ok(());
    }
    // The branch checked out is read again just before the move (#298): one changed since is not moved under.
    let still = checked_out(&root.to_string_lossy()).map(|found| found.as_deref() == Some(view.branch.as_str()));
    if still != Ok(here) {
        back.after.splice(
            0..0,
            wanted
                .iter()
                .take(made.len())
                .map(|(commit, raw, _)| (commit.clone(), raw.subject())),
        );
        return Err(format!(
            "the branch checked out changed while the commits were taken, so they were made, up to {}, and not put on {}",
            tip,
            view.branch_name()
        ));
    }
    if here {
        // On the branch checked out, by a fast-forward of the checkout: git refuses it where a change of the working
        // tree would be lost.
        if let Err(why) = git(root, &["merge", "--ff-only", "-q", &tip], &[], None) {
            back.after.splice(
                0..0,
                wanted
                    .iter()
                    .take(made.len())
                    .map(|(commit, raw, _)| (commit.clone(), raw.subject())),
            );
            return Err(format!(
                "the commits were made, up to {}, and could not be put on {}: {}. Put them there with `git merge --ff-only {}`",
                tip,
                view.branch_name(),
                why,
                tip
            ));
        }
    } else {
        // On a branch that is not checked out (#296), by its ref alone, with the value it was found with: git refuses
        // it where the branch was changed since. The branch checked out, the index and the working tree are not touched.
        let old = expected.clone().unwrap_or_else(|| zero.clone());
        if let Err(why) = git(
            root,
            &["update-ref", "-m", "wb: take-back", &view.branch, &tip, &old],
            &[],
            None,
        ) {
            back.after.splice(
                0..0,
                wanted
                    .iter()
                    .take(made.len())
                    .map(|(commit, raw, _)| (commit.clone(), raw.subject())),
            );
            return Err(format!(
                "the commits were made, up to {}, and could not be put on {}: {}. Put them there with `git update-ref {} {} {}`",
                tip,
                view.branch_name(),
                why,
                view.branch,
                tip,
                old
            ));
        }
        let how = match &expected {
            Some(was) => format!("only its ref was moved, from {} to {}", short(was), short(&tip)),
            None => format!(
                "it was not there, and only its ref was made, at {}, on top of {}, the commit the view was made from",
                short(&tip),
                short(&view.head)
            ),
        };
        back.notes.push(format!(
            "{} is not checked out: {}; the branch checked out, the index and the working tree are as they were",
            view.branch_name(),
            how
        ));
    }
    back.taken = made;
    back.from = from;
    Ok(())
}

/// The ignore rules of the checkout, written in a folder of `wb`'s own below `store`: every `.gitignore` of `head`
/// at its place, and the checkout's `.git/info/exclude`. They are read from the checkout, never from the view, so
/// that a session cannot widen them. The result is the folder to take as a work tree of the store.
fn rules(root: &str, store: &Path, head: &str, notes: &mut Vec<String>) -> Result<PathBuf, String> {
    let root = Path::new(root);
    let tree = store.join("rules");
    fs::create_dir_all(&tree).map_err(|error| error.to_string())?;
    let listed = git(root, &["ls-tree", "-r", "-z", "--full-tree", head], &[], None)?;
    for entry in listed.split(|byte| *byte == 0).filter(|entry| !entry.is_empty()) {
        let text = String::from_utf8_lossy(entry);
        let Some((meta, path)) = text.split_once('\t') else {
            continue;
        };
        let words: Vec<&str> = meta.split(' ').collect();
        let [mode, kind, object] = words.as_slice() else {
            continue;
        };
        let found = parts(path);
        // A link is not read as a `.gitignore`, as git does not.
        if *kind != "blob"
            || *mode == "120000"
            || found.last() != Some(&".gitignore")
            || found.iter().any(|part| *part == ".git" || *part == "..")
        {
            continue;
        }
        let blob = git(root, &["cat-file", "blob", object], &[], None)?;
        let at = found.iter().fold(tree.clone(), |at, part| at.join(part));
        if let Some(folder) = at.parent() {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        fs::write(&at, blob).map_err(|error| error.to_string())?;
    }
    let exclude = line(&git(root, &["rev-parse", "--git-path", "info/exclude"], &[], None)?);
    let exclude = if Path::new(&exclude).is_absolute() {
        PathBuf::from(exclude)
    } else {
        root.join(exclude)
    };
    let info = store.join("info");
    fs::create_dir_all(&info).map_err(|error| error.to_string())?;
    let said = exclude.display();
    let text = match fs::symlink_metadata(&exclude) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            notes.push(format!(
                "the checkout's {} was not read, and its rules are not applied: {}",
                said, error
            ));
            String::new()
        }
        Ok(found) if found.file_type().is_symlink() => {
            notes.push(format!(
                "the checkout's {} was not read, and its rules are not applied: it is a link",
                said
            ));
            String::new()
        }
        Ok(found) if !found.is_file() || found.len() > 64 * 1024 * 1024 => {
            notes.push(format!("the checkout's {} was not read, and its rules are not applied: it is not a plain file of 64 MiB or less", said));
            String::new()
        }
        Ok(_) => crate::bounded::read_plain(&exclude, 64 * 1024 * 1024)
            .map_err(|fault| fault.to_string())
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_string()))
            .unwrap_or_else(|error| {
                notes.push(format!(
                    "the checkout's {} was not read, and its rules are not applied: {}",
                    said, error
                ));
                String::new()
            }),
    };
    fs::write(info.join("exclude"), text).map_err(|error| error.to_string())?;
    Ok(tree)
}

/// Of `paths`, those the ignore rules of the checkout ignore, by `check-ignore` in the store with `tree` as its
/// work tree. The global rules of the person are not read.
fn ignored(store: &Path, tree: &Path, paths: &[String]) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let nowhere = store.join("nowhere");
    let env = [
        ("GIT_DIR", store),
        ("GIT_WORK_TREE", tree),
        ("GIT_CONFIG_GLOBAL", Path::new("/dev/null")),
        ("GIT_CONFIG_NOSYSTEM", Path::new("1")),
        ("XDG_CONFIG_HOME", nowhere.as_path()),
        ("HOME", nowhere.as_path()),
    ];
    let input: Vec<u8> = paths
        .iter()
        .flat_map(|path| path.bytes().chain(std::iter::once(0)))
        .collect();
    let args = ["check-ignore", "--no-index", "-z", "--stdin"];
    let ran = run_git_status(Some(tree), &[], &args, &env, Some(&input))?;
    let found = match ran.code {
        0 => ran.stdout,
        // git ends with 1 where nothing is ignored.
        1 => Vec::new(),
        _ => return Err(ran.said),
    };
    Ok(found
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).to_string())
        .collect())
}

/// The paths of the view that differ from its `HEAD`, or are not in it and not ignored by the rules of the
/// checkout (`head` is the commit of the checkout the view was made from): work not committed.
pub(super) fn uncommitted(
    root: &str,
    store: &Path,
    view: &Path,
    head_of_checkout: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let head = head_of(&view.join(".git"))?;
    let index = store.join("index-of-the-view");
    // No config of the person is read, so no filter driver or textconv can be defined for the view's files, and the
    // view's own config is never read: the repository is `wb`'s own.
    let env = [
        ("GIT_INDEX_FILE", index.as_path()),
        ("GIT_WORK_TREE", view),
        ("GIT_CONFIG_NOSYSTEM", Path::new("1")),
        ("GIT_CONFIG_GLOBAL", Path::new("/dev/null")),
        ("GIT_ATTR_NOSYSTEM", Path::new("1")),
    ];
    let quiet = [
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.untrackedCache=false",
        "-c",
        "core.attributesFile=/dev/null",
    ];
    let with = |more: &[&str]| -> Vec<String> { quiet.iter().chain(more).map(|word| word.to_string()).collect() };
    let run = |more: &[&str]| -> Result<Vec<u8>, String> {
        let words = with(more);
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        git(store, &words, &env, None)
    };
    run(&["read-tree", &head])?;
    // `--refresh` ends with 1 where a file needs it; what differs is read next.
    let _ = run(&["update-index", "-q", "--refresh"]);
    let names = |listed: Vec<u8>| -> Vec<String> {
        listed
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| String::from_utf8_lossy(path).to_string())
            .collect()
    };
    let changed = names(run(&["diff-files", "--name-only", "-z"])?);
    // No `--exclude-standard`: the view's own `.gitignore` is the session's, and is not read.
    let others = names(run(&["ls-files", "--others", "-z"])?);
    let tree = rules(root, store, head_of_checkout, notes)?;
    let ignored: std::collections::HashSet<String> = ignored(store, &tree, &others)?.into_iter().collect();
    let mut found: Vec<String> = changed;
    // A path under `.watchbill/plans/` is said even where the checkout ignores the folder, as `wb init` has it do
    // (#404): a plan's file the planner wrote and did not commit is work not taken, and keeps the view (#295).
    found.extend(
        others
            .into_iter()
            .filter(|path| path.starts_with(crate::issue::IGNORED) || !ignored.contains(path)),
    );
    found.sort();
    found.dedup();
    Ok(found)
}
