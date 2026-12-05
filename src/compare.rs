//! `wb compare`: what changed between two revisions (#179).
//!
//! `wb` holds the installed revision, and with `--from <path>` the one the repository at `<path>` is
//! pinned to (its `.watchbill/revision/`). A name that is neither is searched in the history of the
//! repository of the folder `wb` runs in, where that is a checkout of Watchbill (#303). A revision is
//! named by its version or by its full hash. The files on disk are read through the manifest, and those
//! of history from git's objects with the same checks: a link, a hidden file and a file not in the fixed
//! form are refused by name. The output is fixed: nothing when they are the same, else one line for each
//! file added, removed or changed, sorted by path, then an empty line and the unified diff of each
//! changed file. The diff is `git diff --no-index` run as a process with fixed options and no
//! configuration of the person; nothing is written and nothing asks the network.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::bounded::REVISION_CAP;
use crate::init::{CONFIG_FILE, CONFIG_FOLDER};
use crate::manifest::{self, ManifestError};
use crate::yamlfile::{load, Part};

/// A revision `wb` can read: its version (for one found in history, the name it was found by), its
/// hash, where its files are and the hash of each file.
struct Held {
    version: String,
    hash: String,
    source: Source,
    files: BTreeMap<String, String>,
}

/// Where the files of a revision are.
enum Source {
    /// The folder that holds its `revision/`.
    Folder(PathBuf),
    /// Git's objects: the object of each file.
    History(BTreeMap<String, String>),
}

/// The files of a manifest as path and hash.
fn files_of(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once("  "))
        .map(|(hash, path)| (path.to_string(), hash.to_string()))
        .collect()
}

fn installed(package: &Path, version: &str) -> Result<Held, Fail> {
    let text = manifest::manifest(package)
        .map_err(|why| Fail::Limit(format!("the installed revision cannot be read: {}", why)))?;
    Ok(Held {
        version: version.to_string(),
        hash: manifest::hash_of(&text),
        source: Source::Folder(package.to_path_buf()),
        files: files_of(&text),
    })
}

/// The revision the repository at `root` is pinned to, read from its files. A link is never followed.
fn pinned(root: &Path) -> Result<Held, Fail> {
    let folder = root.join(CONFIG_FOLDER);
    let shown = format!("{}/{}", crate::word(root.as_os_str().as_encoded_bytes()), CONFIG_FOLDER);
    match fs::symlink_metadata(&folder) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(Fail::Limit(format!(
                "{} is a symbolic link, which is never followed",
                shown
            )))
        }
        Ok(meta) if meta.is_dir() => {}
        _ => {
            return Err(Fail::Name(format!(
                "{} is not there: Watchbill is not set up in that repository",
                shown
            )))
        }
    }
    let document = load(folder.join(CONFIG_FILE)).map_err(|why| Fail::Limit(why.to_string()))?;
    let version = document
        .text(&[Part::from("watchbill")])
        .map_err(|why| Fail::Limit(why.to_string()))?;
    if !document.has(&[Part::from("revision")]) {
        return Err(Fail::Name(format!(
            "{}/{} pins no revision: the line `revision:` is not there",
            shown, CONFIG_FILE
        )));
    }
    let line = document
        .text(&[Part::from("revision")])
        .map_err(|why| Fail::Limit(why.to_string()))?;
    let text = manifest::manifest(&folder).map_err(|why| Fail::Limit(format!("{}/{}", shown, why)))?;
    let hash = manifest::hash_of(&text);
    if hash != line {
        return Err(Fail::Limit(format!(
            "the files under {}/revision/ are not the revision that {} names ({}): they are {}. `wb check` says which differ",
            shown, CONFIG_FILE, line, hash
        )));
    }
    Ok(Held {
        version,
        hash,
        source: Source::Folder(folder),
        files: files_of(&text),
    })
}

/// The revision a name stands for among those held, or `None` where it is none of them.
fn resolve<'a>(name: &str, held: &'a [(&'static str, Held)]) -> Result<Option<&'a Held>, Fail> {
    let found: Vec<&(&str, Held)> = held
        .iter()
        .filter(|(_, one)| one.version == name || one.hash == name)
        .collect();
    match found.as_slice() {
        [] => Ok(None),
        [(_, one)] => Ok(Some(one)),
        [(first, one), (second, other)] if one.hash != other.hash => Err(Fail::Name(format!(
            "'{}' names two revisions, the {} and the {}: name one by its hash",
            name.escape_debug(),
            first,
            second
        ))),
        [(_, one), ..] => Ok(Some(one)),
    }
}

/// A name that is neither held nor, where `searched`, in history.
fn unknown(name: &str, held: &[(&'static str, Held)], searched: bool) -> Fail {
    let mut said = String::new();
    for (what, one) in held {
        said.push_str(&format!("{} is version {}, revision {}; ", what, one.version, one.hash));
    }
    if held.len() == 1 {
        said.push_str("no repository is given with --from; ");
    }
    if searched {
        said.push_str("the history of HEAD in this checkout of Watchbill does not have it; ");
    } else {
        said.push_str("the folder wb runs in is no checkout of Watchbill, whose history could be searched; ");
    }
    Fail::Name(format!(
        "'{}' is not a revision that wb finds: {}a version is its own, a hash is the whole 64 digits",
        name.escape_debug(),
        said
    ))
}

/// The folder of a checkout of Watchbill that holds `revision/` and `revisions.txt`, from its root.
const SHARE: &str = "share/watchbill";

/// git on the repository of the folder `wb` runs in, to read its objects: no variable `GIT_*` of this
/// process, no replace ref and no graft, no object asked of a remote (no protocol is allowed at all, for a
/// git that does not know `GIT_NO_LAZY_FETCH`), and no lock taken to write.
fn reader() -> Command {
    let mut command = Command::new("git");
    command.arg("--no-replace-objects");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_GRAFT_FILE", crate::signers::NO_GRAFTS)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stderr(Stdio::null());
    command
}

/// Whether the folder `wb` runs in is in a repository whose tree at HEAD holds the revision and the list of
/// releases. Where git gives no answer, it is not.
fn is_checkout() -> bool {
    [("revision", "tree"), (manifest::RELEASED_FILE, "blob")]
        .iter()
        .all(|(name, kind)| {
            reader()
                .args(["cat-file", "-t", &format!("HEAD:{}/{}", SHARE, name)])
                .stdin(Stdio::null())
                .output()
                .map(|run| run.status.success() && run.stdout.strip_suffix(b"\n") == Some(kind.as_bytes()))
                .unwrap_or(false)
        })
}

/// The commits of the history of HEAD that change `share/watchbill/`, each with its parents, a parent before
/// its child. All of them: no side of a merge is left out.
fn commits() -> Result<Vec<(String, Vec<String>)>, Fail> {
    let run = reader()
        // The word before `%P` keeps the line of a commit with no parent from being left out.
        .args([
            "rev-list",
            "--full-history",
            "--date-order",
            "--reverse",
            "--format=parents %P",
        ])
        .args(["HEAD", "--", &format!(":(top){}", SHARE)])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| Fail::Limit(format!("git cannot be run to read the history ({})", error)))?;
    if !run.status.success() {
        return Err(Fail::Limit("git could not list the history".to_string()));
    }
    let text = String::from_utf8_lossy(&run.stdout);
    let mut lines = text.lines();
    let mut found = Vec::new();
    while let Some(commit) = lines.next().and_then(|line| line.strip_prefix("commit ")) {
        let parents = lines
            .next()
            .and_then(|line| line.strip_prefix("parents"))
            .ok_or_else(unread)?;
        found.push((
            commit.to_string(),
            parents.split_whitespace().map(String::from).collect(),
        ));
    }
    Ok(found)
}

/// An object of git as it is named, before its content is read.
struct Object {
    id: String,
    kind: String,
    size: u64,
}

/// One `git cat-file` that answers for every object read.
struct Objects {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Drop for Objects {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn unread() -> Fail {
    Fail::Limit("git could not read an object of the history".to_string())
}

impl Objects {
    fn start() -> Result<Objects, Fail> {
        let mut child = reader()
            .args(["cat-file", "--batch-command"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| Fail::Limit(format!("git cannot be run to read the history ({})", error)))?;
        match (child.stdin.take(), child.stdout.take()) {
            (Some(input), Some(output)) => Ok(Objects {
                child,
                input,
                output: BufReader::new(output),
            }),
            _ => Err(unread()),
        }
    }

    /// Asks one line and reads the line that answers: the object, or `None` where git has none of that name.
    fn ask(&mut self, what: &str, name: &str) -> Result<Option<Object>, Fail> {
        writeln!(self.input, "{} {}", what, name)
            .and_then(|()| self.input.flush())
            .map_err(|_| unread())?;
        let mut line = String::new();
        if self.output.read_line(&mut line).map_err(|_| unread())? == 0 {
            return Err(unread());
        }
        let line = line.trim_end_matches('\n');
        if line.ends_with(" missing") {
            return Ok(None);
        }
        match line.split(' ').collect::<Vec<_>>().as_slice() {
            [id, kind, size] => Ok(Some(Object {
                id: id.to_string(),
                kind: kind.to_string(),
                size: size.parse().map_err(|_| unread())?,
            })),
            _ => Err(unread()),
        }
    }

    /// The type and the size of an object, with nothing of its content.
    fn info(&mut self, name: &str) -> Result<Option<Object>, Fail> {
        self.ask("info", name)
    }

    /// The content of an object whose size `info` gave, which is never asked for over the cap.
    fn content(&mut self, object: &Object) -> Result<Vec<u8>, Fail> {
        if object.size > REVISION_CAP || self.ask("contents", &object.id)?.is_none() {
            return Err(unread());
        }
        // The content, and the line break git puts after it.
        let mut data = vec![0; object.size as usize + 1];
        self.output.read_exact(&mut data).map_err(|_| unread())?;
        data.pop();
        Ok(data)
    }
}

/// The `revision/` of one commit as its trees have it.
#[derive(Default)]
struct Listing {
    /// The first name refused, in the order the manifest looks at them.
    refused: Option<ManifestError>,
    /// The path of that name, where it is a folder's.
    refused_folder: Option<Vec<u8>>,
    /// A link or what is no plain file is in it: its files give no hash.
    not_all_plain: bool,
    /// The path and the object of each plain file, sorted by path.
    files: BTreeMap<Vec<u8>, String>,
}

/// One entry of a tree: its mode, its name and its object.
fn entries(tree: &[u8], id_bytes: usize) -> Result<Vec<(&[u8], &[u8], String)>, Fail> {
    let mut rest = tree;
    let mut found = Vec::new();
    while !rest.is_empty() {
        let space = rest.iter().position(|byte| *byte == b' ').ok_or_else(unread)?;
        let nul = rest.iter().position(|byte| *byte == 0).ok_or_else(unread)?;
        let end = nul + 1 + id_bytes;
        if space > nul || end > rest.len() {
            return Err(unread());
        }
        let id = rest[nul + 1..end]
            .iter()
            .map(|byte| format!("{:02x}", byte))
            .collect();
        found.push((&rest[..space], &rest[space + 1..nul], id));
        rest = &rest[end..];
    }
    Ok(found)
}

fn list(objects: &mut Objects, root: &str) -> Result<Listing, Fail> {
    let mut listing = Listing::default();
    // The folders still to list, the next one last.
    let mut folders = vec![(b"revision".to_vec(), root.to_string())];
    while let Some((folder, id)) = folders.pop() {
        let tree = objects.info(&id)?.ok_or_else(unread)?;
        if tree.kind != "tree" || tree.size > REVISION_CAP {
            return Err(Fail::Limit(
                "git gave a folder of the history that cannot be read".to_string(),
            ));
        }
        let data = objects.content(&tree)?;
        let mut found = entries(&data, tree.id.len() / 2)?;
        // Folders first, then the rest, each by the bytes of the name, as the manifest looks at a folder.
        found.sort_by_key(|(mode, name, _)| (*mode != b"40000", *name));
        let mut below = Vec::new();
        for (mode, name, id) in found {
            let path = [&folder[..], b"/", name].concat();
            let is_folder = mode == b"40000";
            let is_plain = mode.starts_with(b"100");
            let checked = match std::str::from_utf8(&path) {
                Err(_) => Err(manifest::name_not_utf8(&path)),
                Ok(text) if mode == b"120000" => Err(manifest::link(text)),
                Ok(text) if !is_folder && !is_plain => Err(manifest::not_plain(text)),
                Ok(text) => manifest::check_name(text, &String::from_utf8_lossy(name), is_folder),
            };
            if listing.refused.is_none() {
                listing.refused = checked.err();
                if listing.refused.is_some() && is_folder {
                    listing.refused_folder = Some(path.clone());
                }
            }
            if is_folder {
                below.push((path, id));
            } else if is_plain {
                listing.files.insert(path, id);
            } else {
                listing.not_all_plain = true;
            }
        }
        folders.extend(below.into_iter().rev());
    }
    Ok(listing)
}

/// What was seen of one file of history, kept so that an object is read once.
#[derive(Clone)]
enum Seen {
    OverCap,
    Read {
        hash: String,
        fault: Option<&'static str>,
    },
}

struct History {
    objects: Objects,
    seen: HashMap<String, Seen>,
}

impl History {
    /// The size of a file is looked at, and its content read only where it is within the cap.
    fn file(&mut self, id: &str) -> Result<Seen, Fail> {
        if let Some(seen) = self.seen.get(id) {
            return Ok(seen.clone());
        }
        let object = self.objects.info(id)?.ok_or_else(unread)?;
        let seen = if object.size > REVISION_CAP {
            Seen::OverCap
        } else {
            let data = self.objects.content(&object)?;
            Seen::Read {
                hash: manifest::hash_bytes(&data),
                fault: manifest::form_fault(&data),
            }
        };
        self.seen.insert(id.to_string(), seen.clone());
        Ok(seen)
    }

    /// The tree of `share/watchbill/revision/` in a commit, where it is a folder there.
    fn revision_of(&mut self, commit: &str) -> Result<Option<String>, Fail> {
        let found = self.objects.info(&format!("{}:{}/revision", commit, SHARE))?;
        Ok(found.filter(|object| object.kind == "tree").map(|object| object.id))
    }

    /// The hash the files of a listing give, whatever their form: none with a link, a file over the cap or
    /// no file. No file is read where one of them is over the cap.
    fn hash_of_all(&mut self, listing: &Listing) -> Result<Option<String>, Fail> {
        if listing.not_all_plain || listing.files.is_empty() {
            return Ok(None);
        }
        for id in listing.files.values() {
            let over = match self.seen.get(id) {
                Some(seen) => matches!(seen, Seen::OverCap),
                None => self.objects.info(id)?.ok_or_else(unread)?.size > REVISION_CAP,
            };
            if over {
                return Ok(None);
            }
        }
        let mut text = Vec::new();
        for (path, id) in &listing.files {
            match self.file(id)? {
                Seen::OverCap => return Ok(None),
                Seen::Read { hash, .. } => {
                    text.extend_from_slice(format!("{}  ", hash).as_bytes());
                    text.extend_from_slice(path);
                    text.push(b'\n');
                }
            }
        }
        Ok(Some(manifest::hash_bytes(&text)))
    }

    /// The revision of a listing, held to the checks of the manifest.
    fn held(&mut self, name: &str, listing: Listing) -> Result<Held, Fail> {
        let refused = |why: String| {
            Fail::Limit(format!(
                "the revision '{}' in history cannot be read: {}",
                name.escape_debug(),
                why
            ))
        };
        if let Some(why) = listing.refused {
            // git holds a folder only for the files in it: where a folder is refused, one of them is named too.
            let inside = listing.refused_folder.as_ref().and_then(|folder| {
                let below = [&folder[..], b"/"].concat();
                listing.files.keys().find(|path| path.starts_with(&below))
            });
            let held = inside.map(|file| format!(" (it holds {})", crate::word(file)));
            return Err(refused(format!("{}{}", why, held.unwrap_or_default())));
        }
        if listing.files.is_empty() {
            return Err(refused(manifest::no_file().to_string()));
        }
        let mut text = String::new();
        let mut files = BTreeMap::new();
        let mut ids = BTreeMap::new();
        for (path, id) in listing.files {
            let path = String::from_utf8(path)
                .map_err(|error| refused(manifest::name_not_utf8(error.as_bytes()).to_string()))?;
            match self.file(&id)? {
                Seen::OverCap => return Err(refused(manifest::too_big(&path).to_string())),
                Seen::Read { fault: Some(fault), .. } => {
                    return Err(refused(manifest::not_in_form(&path, fault).to_string()))
                }
                Seen::Read { hash, .. } => {
                    text.push_str(&format!("{}  {}\n", hash, path));
                    files.insert(path.clone(), hash);
                    ids.insert(path, id);
                }
            }
        }
        Ok(Held {
            version: name.to_string(),
            hash: manifest::hash_of(&text),
            source: Source::History(ids),
            files,
        })
    }

    /// The object of `revisions.txt` as the tree of a commit names it, where it is a plain file there. An
    /// object that the tree names and git does not have is a failure, not a list that is not there.
    fn list_of_releases(&mut self, commit: &str) -> Result<Option<Object>, Fail> {
        let Some(folder) = self.objects.info(&format!("{}:{}", commit, SHARE))? else {
            return Ok(None);
        };
        if folder.kind != "tree" || folder.size > REVISION_CAP {
            return Ok(None);
        }
        let data = self.objects.content(&folder)?;
        let named = entries(&data, folder.id.len() / 2)?
            .into_iter()
            .find(|(mode, name, _)| mode.starts_with(b"100") && *name == manifest::RELEASED_FILE.as_bytes());
        match named {
            Some((_, _, id)) => self.objects.info(&id)?.map(Some).ok_or_else(unread),
            None => Ok(None),
        }
    }

    /// The hash on the line of `version` in `revisions.txt` of a commit. A list that is not there or is over
    /// the cap holds no line. `lists` keeps the line of each list read.
    fn line_of(
        &mut self,
        commit: &str,
        version: &str,
        lists: &mut HashMap<String, Option<String>>,
    ) -> Result<Option<String>, Fail> {
        let Some(list) = self.list_of_releases(commit)? else {
            return Ok(None);
        };
        if list.size > REVISION_CAP {
            return Ok(None);
        }
        if let Some(line) = lists.get(&list.id) {
            return Ok(line.clone());
        }
        let data = self.objects.content(&list)?;
        let line = String::from_utf8_lossy(&data)
            .split('\n')
            .filter_map(|line| line.split_once("  "))
            .find(|(found, _)| *found == version)
            .map(|(_, hash)| hash.to_string());
        lists.insert(list.id, line.clone());
        Ok(line)
    }

    /// The revision of a version: that of the first commit that adds its line to `revisions.txt`, which
    /// must give the hash on that line.
    fn by_version(&mut self, version: &str) -> Result<Option<Held>, Fail> {
        let mut lists = HashMap::new();
        for (commit, parents) in commits()? {
            let Some(said) = self.line_of(&commit, version, &mut lists)? else {
                continue;
            };
            let mut there = false;
            for parent in &parents {
                there |= self.line_of(parent, version, &mut lists)?.as_deref() == Some(said.as_str());
            }
            if there {
                continue;
            }
            let Some(tree) = self.revision_of(&commit)? else {
                return Err(Fail::Limit(format!(
                    "commit {} adds the line of version {} and has no folder {}/revision/",
                    commit,
                    version.escape_debug(),
                    SHARE
                )));
            };
            let listing = list(&mut self.objects, &tree)?;
            let one = self.held(version, listing)?;
            if one.hash != said {
                return Err(Fail::Limit(format!(
                    "the line of version {} that commit {} adds to {} names {}, and its files give {}",
                    version.escape_debug(),
                    commit,
                    manifest::RELEASED_FILE,
                    said.escape_debug(),
                    one.hash
                )));
            }
            return Ok(Some(one));
        }
        Ok(None)
    }

    /// The revision of a hash: that of a commit whose files give it. A commit that cannot be read does not
    /// hide one that can; where none is found, it cannot be said that the hash is not there.
    fn by_hash(&mut self, wanted: &str) -> Result<Option<Held>, Fail> {
        let mut tried = HashSet::new();
        let mut failed = None;
        for (commit, _) in commits()?.into_iter().rev() {
            let found = (|| -> Result<Option<Listing>, Fail> {
                let Some(tree) = self.revision_of(&commit)? else {
                    return Ok(None);
                };
                if !tried.insert(tree.clone()) {
                    return Ok(None);
                }
                let listing = list(&mut self.objects, &tree)?;
                Ok((self.hash_of_all(&listing)?.as_deref() == Some(wanted)).then_some(listing))
            })();
            match found {
                Ok(Some(listing)) => return self.held(wanted, listing).map(Some),
                Ok(None) => {}
                Err(why) => {
                    // git may have ended on what it could not read.
                    self.objects = Objects::start()?;
                    failed = Some(why);
                }
            }
        }
        failed.map_or(Ok(None), Err)
    }
}

/// The revision a name stands for in the history of the checkout `wb` runs in.
fn in_history(name: &str) -> Result<Option<Held>, Fail> {
    let mut history = History {
        objects: Objects::start()?,
        seen: HashMap::new(),
    };
    if manifest::is_hash(name) {
        history.by_hash(name)
    } else {
        history.by_version(name)
    }
}

/// One side of a diff.
enum Side {
    File(PathBuf),
    /// An object of git, within the cap.
    Object(String),
}

fn side(one: &Held, path: &str) -> Result<Side, Fail> {
    match &one.source {
        Source::Folder(base) => Ok(Side::File(base.join(path))),
        Source::History(ids) => ids.get(path).cloned().map(Side::Object).ok_or_else(unread),
    }
}

/// A `git cat-file` that writes one object to a pipe.
fn piped(id: &str) -> Result<Child, Fail> {
    reader()
        .args(["cat-file", "blob", id])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| Fail::Limit(format!("git cannot be run to read the history ({})", error)))
}

/// The unified diff of one file, from the first hunk on, or the reason `git` gave none.
///
/// An object of git is never written to a file: it goes from `git cat-file` to the diff through a pipe, on
/// its standard input (`-`), and the first of two objects by the name Linux gives the pipe of this process.
fn diff(first: &Side, second: &Side) -> Result<String, Fail> {
    let mut input = None;
    // Each `git cat-file` that writes an object, with its pipe while this process holds it.
    let mut writers: Vec<(Child, Option<ChildStdout>)> = Vec::new();
    let mut paths = Vec::new();
    for one in [first, second] {
        paths.push(match one {
            Side::File(path) => path.clone(),
            Side::Object(id) => {
                let mut writer = piped(id)?;
                let pipe = writer.stdout.take().ok_or_else(unread)?;
                if input.is_none() {
                    input = Some(Stdio::from(pipe));
                    writers.push((writer, None));
                    PathBuf::from("-")
                } else {
                    let path = format!("/proc/{}/fd/{}", std::process::id(), pipe.as_raw_fd());
                    writers.push((writer, Some(pipe)));
                    PathBuf::from(path)
                }
            }
        });
    }
    let mut command = Command::new("git");
    command
        .args([
            "diff",
            "--no-index",
            "--no-color",
            "--text",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
        ])
        .args([
            "--diff-algorithm=myers",
            "--no-indent-heuristic",
            "-U3",
            "--inter-hunk-context=0",
            "--",
        ])
        .args(&paths)
        .current_dir("/")
        .env_clear()
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("LC_ALL", "C")
        .stdin(input.unwrap_or_else(Stdio::null))
        .stderr(Stdio::null());
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    let run = command.output();
    // The command holds the pipe of its standard input: with it and the other pipe closed, no writer waits.
    drop(command);
    let mut written = true;
    for (mut writer, pipe) in writers {
        drop(pipe);
        written &= writer.wait().is_ok_and(|status| status.success());
    }
    let run = run.map_err(|error| Fail::Limit(format!("git cannot be run for the diff ({})", error)))?;
    if !written {
        return Err(unread());
    }
    // `--no-index` ends with 1 where the files differ.
    if !matches!(run.status.code(), Some(0) | Some(1)) {
        return Err(Fail::Limit("git could not make the diff".to_string()));
    }
    let text =
        String::from_utf8(run.stdout).map_err(|_| Fail::Limit("git made a diff that is not UTF-8".to_string()))?;
    // From the first hunk on. The words git adds after a hunk's range name the function it guesses from the
    // text, which a version of git may change: they are left out, so that the output is fixed.
    let mut hunks = String::new();
    for line in text.split_inclusive('\n').skip_while(|line| !line.starts_with("@@ ")) {
        match line
            .strip_prefix("@@ ")
            .and_then(|rest| rest.find(" @@").map(|at| at + 6))
        {
            Some(end) => hunks.push_str(&format!("{}\n", &line[..end])),
            None => hunks.push_str(line),
        }
    }
    if hunks.is_empty() {
        return Err(Fail::Limit(
            "git gave no hunk for a file that changed, so the diff would be left out".to_string(),
        ));
    }
    Ok(hunks)
}

/// Why `wb compare` stopped. A name that is not held, an ambiguous one and a repository that is not set up
/// are the person's to put right and end with 2; what is read and refused is a limit and ends with 1.
enum Fail {
    Name(String),
    Limit(String),
}

/// The hash of the revision in `base` as it is now.
fn hash_now(base: &Path) -> Result<String, Fail> {
    manifest::revision_hash(base).map_err(|why| Fail::Limit(why.to_string()))
}

/// `wb compare`: `package` is the folder that holds the installed `revision/`, `from` the root of a
/// repository, `first` and `second` the names of the revisions. A name that is neither is searched in the
/// history of the checkout of Watchbill that the process runs in. 0 the same, 1 they differ, 2 a revision
/// is not found.
pub fn compare(
    package: &Path,
    version: &str,
    from: Option<&Path>,
    first: &str,
    second: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let found = (|| -> Result<(Vec<u8>, bool), Fail> {
        let mut held = vec![("installed revision", installed(package, version)?)];
        if let Some(root) = from {
            held.push(("revision at --from", pinned(root)?));
        }
        // What is held is looked at first: history is searched only for a name that is none of it.
        let mut older = [None, None];
        let mut known = [None, None];
        for (at, name) in [first, second].into_iter().enumerate() {
            known[at] = resolve(name, &held)?;
            if known[at].is_none() {
                let checkout = is_checkout();
                let found = if checkout { in_history(name)? } else { None };
                older[at] = Some(found.ok_or_else(|| unknown(name, &held, checkout))?);
            }
        }
        let (Some(a), Some(b)) = (known[0].or(older[0].as_ref()), known[1].or(older[1].as_ref())) else {
            return Err(unread());
        };
        if a.hash == b.hash {
            return Ok((Vec::new(), false));
        }
        let mut lines: Vec<(&str, &str)> = Vec::new();
        for (path, hash) in &a.files {
            match b.files.get(path) {
                None => lines.push((path, "removed")),
                Some(other) if other != hash => lines.push((path, "changed")),
                _ => {}
            }
        }
        lines.extend(
            b.files
                .keys()
                .filter(|path| !a.files.contains_key(*path))
                .map(|path| (path.as_str(), "added")),
        );
        lines.sort();
        let mut text = String::new();
        for (path, kind) in &lines {
            text.push_str(&format!("{}: {}\n", kind, path));
        }
        let mut first_diff = true;
        for (path, _) in lines.iter().filter(|(_, kind)| *kind == "changed") {
            let hunks = diff(&side(a, path)?, &side(b, path)?)?;
            if first_diff {
                text.push('\n');
                first_diff = false;
            }
            text.push_str(&format!("--- a/{}\n+++ b/{}\n{}", path, path, hunks));
        }
        // git opened the files again after the manifest was made: what was diffed is what was hashed only
        // while no file moved, so each side on disk is read once more. An object of git cannot move.
        for one in [a, b] {
            let Source::Folder(base) = &one.source else {
                continue;
            };
            if hash_now(base)? != one.hash {
                return Err(Fail::Limit(format!(
                    "the files of the revision of version {} changed while they were read",
                    one.version
                )));
            }
        }
        Ok((text.into_bytes(), true))
    })();
    match found {
        Err(Fail::Name(why)) => {
            let _ = writeln!(err, "wb compare: {}", why);
            2
        }
        Err(Fail::Limit(why)) => crate::refusal::limit(err, "wb compare", why),
        Ok((_, false)) => 0,
        Ok((text, true)) => {
            let _ = out.write_all(&text);
            // A difference is the answer of the command, on standard output, as the plumbing has it.
            crate::refusal::answer();
            1
        }
    }
}
