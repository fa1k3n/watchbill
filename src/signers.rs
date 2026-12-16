//! The project's keys and the signed tags of the acceptances (#235; `docs/revision.md`, point 15).
//!
//! `.watchbill/signers` holds one line for each key a person signs with, in the form of git's allowed signers file with
//! one option of `wb`'s own: `<identity> roles="<role>,..." <key type> <base64 key> [comment]`. It is read only as the
//! tip of the default branch has it, so a branch cannot add a key for itself; `wb check` reads the one of the working
//! tree, to say what does not hold before it is merged.
//!
//! A person's acceptance is a tag signed with an SSH key, on one exact object: for `wb accept` of the plan's file the
//! commit of the plan's ref that holds it, for `wb accept` of the work the commit its record names (#404). `wb` checks the signature
//! itself, with `ssh-keygen -Y find-principals` and `ssh-keygen -Y verify`, against files of git's form made from the
//! list in a folder of its own under `$TMPDIR`, removed after: no setting of git decides what is trusted. A signature
//! that does not check counts for nothing.
//!
//! A missing list is refused, never skipped (#323): where the default branch holds none, or there is no default branch,
//! nothing that needs a signature counts, and every command that would make one refuses before it writes anything.

use std::io::Write;
use std::process::{Command, Stdio};

/// The list, from the root of the repository.
pub const PATH: &str = ".watchbill/signers";

/// The roles a key may sign as: an acceptance, a stamp (#236), a handover, and the answers (#238). `architecture` is
/// the approval of a change of the architecture model (#579): `wb` signs nothing with it and asks it of nothing, and
/// knows it so that the list is read and the check of this repository's CI, `ci/architecture/`, can ask for it (#593,
/// #652). `unattended` signs the stamp of a start with no person present, and the end, the questions and the
/// needs_person of its session, in place of `start` (#650). `ci/architecture/src/signers.rs` holds a copy of this list: a
/// role added here is added there too.
pub const ROLES: [&str; 6] = ["accept", "start", "handover", "answer", "architecture", "unattended"];

/// The most the list may be.
pub const CAP: u64 = 64 * 1024;

/// The folder of the tags of `wb`: `ACCEPT_TAGS` and `FINISHED_TAGS` are under it.
pub const TAGS: &str = "refs/tags/watchbill/";

/// Where the tags of the acceptances of the plans' files are.
pub const ACCEPT_TAGS: &str = "refs/tags/watchbill/accept/";

/// Where the tags of the acceptances of the work are.
pub const FINISHED_TAGS: &str = "refs/tags/watchbill/finished/";

/// The key types of OpenSSH that a line may name.
const KINDS: [&str; 7] = [
    "ssh-ed25519",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
    "sk-ssh-ed25519@openssh.com",
    "sk-ecdsa-sha2-nistp256@openssh.com",
    "ssh-rsa",
];

/// One line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    pub identity: String,
    pub roles: Vec<String>,
    /// The key type.
    pub kind: String,
    /// The key, in base64.
    pub key: String,
    /// The line it is on, from 1.
    pub line: usize,
}

/// The bytes of base64 text, or none where it is not base64 with its padding.
fn base64(text: &str) -> Option<Vec<u8>> {
    let value = |byte: u8| match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let padding = bytes.iter().rev().take_while(|byte| **byte == b'=').count();
    if padding > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (at, chunk) in bytes.chunks(4).enumerate() {
        let last = at == bytes.len() / 4 - 1;
        let mut word: u32 = 0;
        for (index, byte) in chunk.iter().enumerate() {
            let part = if *byte == b'=' && last && index >= 4 - padding {
                0
            } else {
                value(*byte)?
            };
            word = (word << 6) | u32::from(part);
        }
        let three = [(word >> 16) as u8, (word >> 8) as u8, word as u8];
        let keep = if last { 3 - padding } else { 3 };
        out.extend_from_slice(&three[..keep]);
    }
    Some(out)
}

/// Whether the base64 `key` holds a public key of the type `kind`: its first field, a length of four bytes and a
/// text, is the type.
fn holds_kind(key: &str, kind: &str) -> bool {
    let Some(bytes) = base64(key) else { return false };
    if bytes.len() < 4 {
        return false;
    }
    let length = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    bytes.len() > 4 + length && &bytes[4..4 + length] == kind.as_bytes()
}

/// What is wrong with an identity, if anything: it is one principal, with no pattern, comma, quote or space.
fn identity_fault(identity: &str) -> Option<String> {
    if identity.len() > 254 {
        return Some("the identity is longer than 254 bytes".to_string());
    }
    if let Some(c) = identity.chars().find(|c| c.is_control() || "*?!,\"'\\".contains(*c)) {
        return Some(format!(
            "the identity {} holds {}, and an identity is one principal, with no pattern, comma, quote or backslash",
            crate::issue::shown(identity),
            crate::issue::shown(&c.to_string())
        ));
    }
    None
}

/// The roles of the option `roles="..."`, or why it is not one.
fn roles_of(option: &str) -> Result<Vec<String>, String> {
    let known = || ROLES.join(", ");
    let Some(inner) = option.strip_prefix("roles=\"").and_then(|rest| rest.strip_suffix('"')) else {
        return Err(format!(
            "after the identity comes the option roles=\"<role>,...\", not {}; no other option of ssh-keygen is taken",
            crate::issue::shown(option)
        ));
    };
    let mut roles: Vec<String> = Vec::new();
    for role in inner.split(',') {
        if !ROLES.contains(&role) {
            return Err(format!(
                "the role `{}` is not known; the roles are: {}",
                crate::issue::shown(role),
                known()
            ));
        }
        if roles.iter().any(|before| before == role) {
            return Err(format!("the role `{}` stands twice", role));
        }
        roles.push(role.to_string());
    }
    Ok(roles)
}

/// One line of the list, or why it is not one.
fn line_of(text: &str, line: usize) -> Result<Signer, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 4 {
        return Err("a line is an identity, roles=\"<role>,...\", a key type and a key".to_string());
    }
    let identity = words[0];
    if let Some(why) = identity_fault(identity) {
        return Err(why);
    }
    let roles = roles_of(words[1])?;
    let kind = words[2];
    if !KINDS.contains(&kind) {
        return Err(format!(
            "{} is not a key type of OpenSSH; the types are: {}",
            crate::issue::shown(kind),
            KINDS.join(", ")
        ));
    }
    let key = words[3];
    if !holds_kind(key, kind) {
        return Err(format!("the key is not a public key of the type {} in base64", kind));
    }
    Ok(Signer {
        identity: identity.to_string(),
        roles,
        kind: kind.to_string(),
        key: key.to_string(),
        line,
    })
}

/// Reads the list: every line that is not empty or a comment, each held to its form. The faults, one for each line
/// that does not hold, as `line <n>: <why>`.
pub fn parse(text: &str) -> Result<Vec<Signer>, Vec<String>> {
    let mut signers: Vec<Signer> = Vec::new();
    let mut faults = Vec::new();
    for (index, line) in text.split('\n').enumerate() {
        let number = index + 1;
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if line.chars().any(|c| c.is_control() && c != '\t') {
            faults.push(format!("line {}: the line holds a control character", number));
            continue;
        }
        match line_of(trimmed, number) {
            Ok(signer) => match signers.iter().find(|before| before.key == signer.key) {
                Some(before) => faults.push(format!(
                    "line {}: the key is on line {} already; a key stands on one line",
                    number, before.line
                )),
                None => signers.push(signer),
            },
            Err(why) => faults.push(format!("line {}: {}", number, why)),
        }
    }
    if faults.is_empty() {
        Ok(signers)
    } else {
        Err(faults)
    }
}

/// The line of `wb check` for a list that is not in the working tree (#323).
pub const ABSENT: &str =
    "missing: .watchbill/signers (without it on the default branch, nothing that needs a signature counts)";

/// The line of `wb check` for a list of the working tree that holds no key line (#323): it is as missing.
pub const NO_KEY: &str =
    ".watchbill/signers: it holds no key (without one on the default branch, nothing that needs a signature counts)";

/// The faults of the list of the working tree at `root`, each as a line that names the file, for `wb check`: `ABSENT`
/// where the file is not there, and `NO_KEY` where it holds no key line (#323).
pub fn check(root: &std::path::Path) -> Vec<String> {
    let path = root.join(PATH);
    match std::fs::symlink_metadata(&path) {
        Err(_) => vec![ABSENT.to_string()],
        Ok(found) if found.file_type().is_symlink() => vec![format!("link: {} (a link is never followed)", PATH)],
        Ok(found) if !found.is_file() => vec![format!("{}: it is not a plain file", PATH)],
        Ok(_) => match crate::bounded::read_plain(&path, CAP) {
            Err(error) => vec![format!("{}: it cannot be read ({}); it is at most 64 KiB", PATH, error)],
            Ok(bytes) => match String::from_utf8(bytes) {
                Err(_) => vec![format!("{}: it is not UTF-8 text", PATH)],
                Ok(text) => match parse(&text) {
                    Ok(signers) if signers.is_empty() => vec![NO_KEY.to_string()],
                    Ok(_) => Vec::new(),
                    Err(faults) => faults.into_iter().map(|why| format!("{}: {}", PATH, why)).collect(),
                },
            },
        },
    }
}

/// The list as the default branch has it.
#[derive(Clone)]
pub struct List {
    /// The default branch, as a person writes it (`main`, `origin/main`).
    pub on: String,
    pub signers: Vec<Signer>,
}

/// What `wb` checks a signature against.
pub enum Keys {
    /// No list on the default branch, or no default branch (#323): nothing is signed, so nothing that needs a signature
    /// counts, and every command that would make one refuses. The words say which, as `wb status <plan>` says it.
    Missing(String),
    List(List),
    /// A list that cannot be read: no signature counts.
    Fault(String),
}

/// How a person adds a key to the list, for a refusal where it is missing: the role is the one the command needs.
pub fn add_a_key(role: &str) -> String {
    format!(
        "A person adds one line for each SSH key to {} and commits it on the default branch: `<identity> roles=\"{}\" <key type> <key>`, the key as its public key file has it (as ~/.ssh/id_ed25519.pub)",
        PATH, role
    )
}

/// Whether the words of a missing list say where it is, in the commit checked out or in the working tree (#397),
/// as `elsewhere` words them: they all start with the file and `is`.
fn is_elsewhere(why: &str) -> bool {
    why.strip_prefix(PATH).is_some_and(|rest| rest.starts_with(" is "))
}

/// How to add a key that holds `role`, where the list is missing and is nowhere (#397). Where it is on a branch, at
/// `HEAD` or in the working tree `wb` does not read it, so it cannot say whether the key is in it: `None`.
pub fn step_to_add(keys: &Keys, role: &str) -> Option<String> {
    match keys {
        Keys::Missing(why) if !is_elsewhere(why) => Some(add_a_key(role)),
        _ => None,
    }
}

/// Where the list is missing (#323), why, with how to add a key that holds `role` where it is nowhere: what a command
/// that would sign refuses with, before it writes anything.
pub fn missing(keys: &Keys, role: &str) -> Option<String> {
    match keys {
        Keys::Missing(why) => Some(match step_to_add(keys, role) {
            Some(step) => format!("{}. {}", why, step),
            None => why.clone(),
        }),
        _ => None,
    }
}

/// The graft file every read that decides trust gives git: below a file, so it cannot be there.
pub(crate) const NO_GRAFTS: &str = "/dev/null/wb-no-grafts";

/// Sets `command`, a git process, as every read that decides trust runs: with no variable `GIT_*` of this process, no
/// lazy fetch and no graft. `git` and the pipe of `status::patch_ids` use it (#701).
pub(crate) fn read_only(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    // A read that decides trust never fetches: in a partial clone git would ask the promisor remote for a missing object,
    // such as the `base:` of a stamp of another repository. Older git does not know the variable and ignores it.
    command.env("GIT_NO_LAZY_FETCH", "1");
    // Nor does a graft of this machine (`.git/info/grafts`), which `--no-replace-objects` leaves on: the graft file is
    // one that cannot be there (the review of #328).
    command.env("GIT_GRAFT_FILE", NO_GRAFTS);
}

/// Runs git in `root` with no variable `GIT_*` of this process, as `plan` does, and with no replace ref: what a replace
/// ref says an object is never decides what the list, a tag or its object is. What it printed, or what it said.
pub(crate) fn git(root: &str, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut command = Command::new("git");
    command.arg("--no-replace-objects").arg("-C").arg(root).args(args);
    read_only(&mut command);
    command
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("git could not be run: {}", error))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(input);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("git could not be waited for: {}", error))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said: String = said.trim().chars().filter(|c| !c.is_control() || *c == '\n').collect();
    Err(if said.is_empty() {
        format!("git {} failed", verb(args))
    } else {
        said
    })
}

/// The git command of `args`, after the `-c <name>=<value>` pairs that `signing_args` puts first (#340): the word a
/// refusal names when git said nothing.
pub(crate) fn verb<'a>(args: &[&'a str]) -> &'a str {
    let mut rest = args;
    while let [flag, _, tail @ ..] = rest {
        if *flag != "-c" {
            break;
        }
        rest = tail;
    }
    rest.first().copied().unwrap_or("")
}

fn git_line(root: &str, args: &[&str]) -> Result<String, String> {
    git(root, args, None).map(|printed| String::from_utf8_lossy(&printed).trim().to_string())
}

/// The default branch as a person writes it.
pub(crate) fn short(full: &str) -> &str {
    full.strip_prefix("refs/heads/")
        .or_else(|| full.strip_prefix("refs/remotes/"))
        .unwrap_or(full)
}

/// The default branch: `refs/remotes/origin/HEAD`, else `origin/main`, `main`, `origin/master`, `master`, read with no
/// replace ref. `status::default_branch` is this one. `wb status` reads it once a run, for its own list and for the list
/// of keys (#565).
pub(crate) fn default_branch(root: &str) -> Option<String> {
    let exists = |full: &str| {
        git(
            root,
            &["rev-parse", "--verify", "--quiet", &format!("{}^{{commit}}", full)],
            None,
        )
        .is_ok()
    };
    if let Ok(target) = git_line(root, &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]) {
        if !target.is_empty() && exists(&target) {
            return Some(target);
        }
    }
    [
        "refs/remotes/origin/main",
        "refs/heads/main",
        "refs/remotes/origin/master",
        "refs/heads/master",
    ]
    .iter()
    .find(|full| exists(full))
    .map(|full| full.to_string())
}

/// The list of the tip of the default branch of the repository at `root`. A missing list is never skipped (#323): with
/// no default branch, or none on it, nothing is signed, so nothing counts.
pub fn load(root: &str) -> Keys {
    load_on(root, default_branch(root).as_deref())
}

/// The list of the tip of `default`, the default branch as `default_branch` read it, as `load` reads it: `wb status`
/// reads the default branch once a run and the list once from it (#565).
pub(crate) fn load_on(root: &str, default: Option<&str>) -> Keys {
    let Some(default) = default else {
        return Keys::Missing(format!(
            "no default branch was found, so there is no {}: nothing is signed, so nothing counts",
            PATH
        ));
    };
    let on = short(default).to_string();
    let fault = |why: String| Keys::Fault(format!("{} of {} cannot be read: {}", PATH, on, why));
    let entry = match git(root, &["ls-tree", "-z", default, "--", PATH], None) {
        Ok(entry) => entry,
        Err(why) => return fault(why),
    };
    if entry.is_empty() {
        return Keys::Missing(
            elsewhere(root, &on)
                .unwrap_or_else(|| format!("no {} on {}: nothing is signed, so nothing counts", PATH, on)),
        );
    }
    // `<mode> <type> <object>\t<path>`
    let entry = String::from_utf8_lossy(&entry).to_string();
    let head: Vec<&str> = entry.split('\t').next().unwrap_or("").split(' ').collect();
    let [mode, kind, object] = head.as_slice() else {
        return fault("git ls-tree printed what is not an entry".to_string());
    };
    if !matches!(*mode, "100644" | "100755") || *kind != "blob" {
        return fault("it is not a plain file".to_string());
    }
    match git_line(root, &["cat-file", "-s", object]).map(|size| size.parse::<u64>()) {
        Ok(Ok(size)) if size <= CAP => {}
        Ok(Ok(_)) => return fault("it is larger than 64 KiB".to_string()),
        Ok(Err(_)) | Err(_) => return fault("git could not say its size".to_string()),
    }
    let text = match git(root, &["cat-file", "blob", object], None).map(String::from_utf8) {
        Ok(Ok(text)) => text,
        Ok(Err(_)) => return fault("it is not UTF-8 text".to_string()),
        Err(why) => return fault(why),
    };
    match parse(&text) {
        // A list with no key line signs nothing: it is missing, and no tag is made to be removed again (#323).
        Ok(signers) if signers.is_empty() => Keys::Missing(format!(
            "{} on {} holds no key: nothing is signed, so nothing counts",
            PATH, on
        )),
        Ok(signers) => Keys::List(List { on, signers }),
        Err(faults) => fault(faults.join("; ")),
    }
}

/// Where the list is, where it is not on `on`, the default branch (#397): in the commit checked out, or only in the
/// working tree. Neither counts, and each says what puts it right. `None` where it is in neither place, and the words
/// of a list that is nowhere are used. Read as the rest is: the commit with no replace ref, the working tree as a
/// plain file only, and nothing is fetched or read from it.
///
/// A list in the commit checked out is on the branch checked out, or at `HEAD` where it is detached. On the local
/// copy of the default branch (`on` is `origin/<branch>` and `<branch>` is checked out) nothing is to be merged:
/// the step is to push.
fn elsewhere(root: &str, on: &str) -> Option<String> {
    if git(root, &["ls-tree", "-z", "HEAD", "--", PATH], None).is_ok_and(|entry| !entry.is_empty()) {
        let branch = git_line(root, &["symbolic-ref", "--quiet", "--short", "HEAD"])
            .ok()
            .filter(|branch| !branch.is_empty());
        match branch {
            Some(branch) if branch == on => {}
            Some(branch) if on.strip_prefix("origin/") == Some(branch.as_str()) => {
                return Some(format!(
                    "{} is on {}, not on {}: it counts once it is pushed",
                    PATH, branch, on
                ));
            }
            Some(branch) => {
                return Some(format!(
                    "{} is on {}, not on {}: it counts once it is merged",
                    PATH, branch, on
                ));
            }
            None => {
                return Some(format!(
                    "{} is at HEAD, not on {}: it counts once it is merged",
                    PATH, on
                ));
            }
        }
    }
    let there = std::fs::symlink_metadata(std::path::Path::new(root).join(PATH)).is_ok_and(|meta| meta.is_file());
    there.then(|| {
        format!(
            "{} is only in the working tree, not on {}: it counts once it is committed and merged",
            PATH, on
        )
    })
}

/// What a signature says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Signed by a key of the list that holds the role, of this identity.
    Good(String),
    Unsigned,
    /// Signed by a key that is not in the list, or not with SSH.
    NotListed,
    /// Signed by a key of the list, of this identity, that does not hold the role.
    WithoutRole(String),
    /// Signed by a key of the list, and the signature does not check: what was signed is not what is there.
    Broken,
}

/// Where the signature of a signed object of git starts, as git finds it: the last line that starts a signature.
fn signature_start(raw: &[u8]) -> Option<usize> {
    const STARTS: [&[u8]; 4] = [
        b"-----BEGIN PGP SIGNATURE-----",
        b"-----BEGIN PGP MESSAGE-----",
        b"-----BEGIN SIGNED MESSAGE-----",
        b"-----BEGIN SSH SIGNATURE-----",
    ];
    let mut found = None;
    let mut at = 0;
    while at < raw.len() {
        if STARTS.iter().any(|start| raw[at..].starts_with(start)) {
            found = Some(at);
        }
        at = match raw[at..].iter().position(|byte| *byte == b'\n') {
            Some(end) => at + end + 1,
            None => raw.len(),
        };
    }
    found
}

/// A folder of its own under `$TMPDIR`, readable by this user alone, removed when it is dropped.
pub(crate) struct Scratch(pub(crate) std::path::PathBuf);

impl Scratch {
    pub(crate) fn new() -> Result<Scratch, String> {
        use std::os::unix::fs::DirBuilderExt;
        let base = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.subsec_nanos())
            .unwrap_or(0);
        for attempt in 0..100u32 {
            let path = base.join(format!("wb-signers-{}-{}-{}", std::process::id(), nanos, attempt));
            match std::fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Scratch(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Err(format!(
                        "a folder for the check could not be made in {} ({})",
                        base.display(),
                        error
                    ))
                }
            }
        }
        Err(format!(
            "a folder for the check could not be made in {}",
            base.display()
        ))
    }

    pub(crate) fn write(&self, name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).map_err(|error| format!("{} could not be written ({})", path.display(), error))?;
        Ok(path)
    }
}

impl Scratch {
    /// Keeps the folder and what it holds: it is not removed when the scratch is dropped.
    pub(crate) fn keep(self) {
        std::mem::forget(self);
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs `ssh-keygen` with `args`, and `input` on standard input: whether it ended with 0, and what it printed.
fn ssh_keygen(args: &[&std::ffi::OsStr], input: Option<&[u8]>) -> Result<(bool, String), String> {
    let mut command = Command::new("ssh-keygen");
    command
        .args(args)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| format!("ssh-keygen could not be run ({})", error))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(input);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("ssh-keygen could not be waited for ({})", error))?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
    ))
}

/// The lines of git's allowed signers form for the keys of `signers` that `keep` keeps.
fn allowed(signers: &[Signer], keep: &dyn Fn(&Signer) -> bool) -> String {
    signers
        .iter()
        .filter(|signer| keep(signer))
        .map(|signer| format!("{} {} {}\n", signer.identity, signer.kind, signer.key))
        .collect()
}

/// Checks the signature of the signed object `raw` (a tag as `git cat-file tag` prints it), as git signs one with SSH
/// (the namespace `git`), against the keys of `list` that hold `role`. `Err` where it could not be checked.
pub fn verify(raw: &[u8], role: &str, list: &List) -> Result<Verdict, String> {
    let Some(start) = signature_start(raw) else {
        return Ok(Verdict::Unsigned);
    };
    let (payload, signature) = raw.split_at(start);
    verify_parts(payload, signature, role, list)
}

/// The payload of a commit `raw` (as `git cat-file commit` prints it) and its signature, as git splits them: the
/// signature is the value of the header `gpgsig` (or `gpgsig-sha256`), each line after its first starting with a space,
/// and the payload is the commit without that header. `None` where the commit is not signed. A commit with more than
/// one such header gives an empty signature, which does not check.
fn commit_parts(raw: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let end = raw
        .windows(2)
        .position(|pair| pair == b"\n\n")
        .map_or(raw.len(), |at| at + 1);
    let (header, rest) = raw.split_at(end);
    let mut payload = Vec::with_capacity(raw.len());
    let mut signature: Option<Vec<u8>> = None;
    let mut found = 0;
    let mut inside = false;
    for line in header.split_inclusive(|byte| *byte == b'\n') {
        if inside && line.starts_with(b" ") {
            if let Some(signature) = signature.as_mut() {
                signature.extend_from_slice(&line[1..]);
            }
            continue;
        }
        inside = false;
        match line
            .strip_prefix(b"gpgsig ")
            .or_else(|| line.strip_prefix(b"gpgsig-sha256 "))
        {
            Some(value) => {
                found += 1;
                inside = true;
                signature = Some(value.to_vec());
            }
            None => payload.extend_from_slice(line),
        }
    }
    payload.extend_from_slice(rest);
    match found {
        0 => None,
        1 => signature.map(|signature| (payload, signature)),
        _ => Some((payload, Vec::new())),
    }
}

/// Checks the signature of the commit `raw` (as `git cat-file commit` prints it), as git signs one with SSH (the
/// namespace `git`), against the keys of `list` that hold `role` (#236). `Err` where it could not be checked.
pub fn verify_commit(raw: &[u8], role: &str, list: &List) -> Result<Verdict, String> {
    let Some((payload, signature)) = commit_parts(raw) else {
        return Ok(Verdict::Unsigned);
    };
    if signature.is_empty() {
        return Ok(Verdict::Broken);
    }
    verify_parts(&payload, &signature, role, list)
}

/// The verdicts of the signatures checked while `wb status` runs (#681), each under all that decides it: the signed
/// bytes, the signature and both lists of keys it is checked against, compared whole. `None` where no run holds them. A
/// verdict is never kept after the run, nor written anywhere, and a check that could not be made is not held.
static VERDICTS: std::sync::Mutex<Option<std::collections::HashMap<Vec<u8>, Verdict>>> = std::sync::Mutex::new(None);

/// Holds each verdict of `verify_parts` from now until `held_for_run(false)`: `wb status` checks the same signature
/// once, however many times it reads the record (#681).
pub(crate) fn held_for_run(hold: bool) {
    if let Ok(mut held) = VERDICTS.lock() {
        *held = hold.then(std::collections::HashMap::new);
    }
}

/// The key a verdict is held under: each part whole, each after its length, so that no two different sets of bytes
/// give the same key.
fn verdict_key(parts: &[&[u8]]) -> Vec<u8> {
    let mut key = Vec::with_capacity(parts.iter().map(|part| part.len() + 8).sum());
    for part in parts {
        key.extend_from_slice(&(part.len() as u64).to_be_bytes());
        key.extend_from_slice(part);
    }
    key
}

/// Checks `signature`, made of `payload`, against the keys of `list` that hold `role`. While a run holds the verdicts
/// (`held_for_run`), a signature already checked against the same lists, of the same bytes, is not checked again.
fn verify_parts(payload: &[u8], signature: &[u8], role: &str, list: &List) -> Result<Verdict, String> {
    if !signature.starts_with(b"-----BEGIN SSH SIGNATURE-----") {
        return Ok(Verdict::NotListed);
    }
    let all = allowed(&list.signers, &|_| true);
    let with_role = allowed(&list.signers, &|signer| signer.roles.iter().any(|held| held == role));
    let key = verdict_key(&[payload, signature, all.as_bytes(), with_role.as_bytes()]);
    if let Some(verdict) = VERDICTS
        .lock()
        .ok()
        .and_then(|held| held.as_ref().and_then(|held| held.get(&key).cloned()))
    {
        return Ok(verdict);
    }
    let verdict = check_parts(payload, signature, &all, &with_role)?;
    if let Ok(mut held) = VERDICTS.lock() {
        if let Some(held) = held.as_mut() {
            held.insert(key, verdict.clone());
        }
    }
    Ok(verdict)
}

/// Checks `signature`, made of `payload`, with `ssh-keygen`: against the lists `all` and `with_role`, in git's allowed
/// signers form.
fn check_parts(payload: &[u8], signature: &[u8], all: &str, with_role: &str) -> Result<Verdict, String> {
    let scratch = Scratch::new()?;
    let sig = scratch.write("signature", signature)?;
    let all = scratch.write("all", all.as_bytes())?;
    let with_role = scratch.write("role", with_role.as_bytes())?;
    let os = |text: &'static str| std::ffi::OsStr::new(text);
    let (found, printed) = ssh_keygen(
        &[
            os("-Y"),
            os("find-principals"),
            os("-s"),
            sig.as_os_str(),
            os("-f"),
            all.as_os_str(),
        ],
        None,
    )?;
    let Some(principal) = printed
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .filter(|_| found)
        .map(str::to_string)
    else {
        return Ok(Verdict::NotListed);
    };
    let check = |file: &std::path::Path| {
        ssh_keygen(
            &[
                os("-Y"),
                os("verify"),
                os("-f"),
                file.as_os_str(),
                os("-I"),
                std::ffi::OsStr::new(&principal),
                os("-n"),
                os("git"),
                os("-s"),
                sig.as_os_str(),
            ],
            Some(payload),
        )
        .map(|(good, _)| good)
    };
    if check(&with_role)? {
        return Ok(Verdict::Good(principal));
    }
    if check(&all)? {
        return Ok(Verdict::WithoutRole(principal));
    }
    Ok(Verdict::Broken)
}

/// What the signature of an acceptance comes to.
#[derive(Debug, PartialEq, Eq)]
pub enum Signed {
    /// It checks; the words say by whom.
    Good(String),
    /// It counts for nothing; the words say why.
    Void(String),
}

/// The tag of an acceptance: under `prefix`, the name, and the first 12 hex digits of the SHA-256 of `body`, the
/// text of the acceptance or of the record it is made with.
pub fn tag_of(prefix: &str, name: &str, body: &[u8]) -> String {
    format!("{}{}/{}", prefix, name, &crate::manifest::hash_bytes(body)[..12])
}

/// The value of the line `<key>: ` of a text.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(key).and_then(|rest| rest.strip_prefix(": ")))
}

/// The message of the tag of the acceptance of a plan's file: its SHA-256, a line `job:` for each hash of the plan's
/// jobs (`none` where there is none), and the identity and the time of the acceptance `body`. Its first line keeps the
/// words of before revision 0.13.0, `Accept the issue's file`: the message is checked whole against the signed tag, so
/// an acceptance made before #362 still counts.
pub fn file_message(name: &str, body: &str, jobs: &[String]) -> String {
    let mut message = format!(
        "Accept the issue's file ({})\n\nsha256: {}\n",
        name,
        value(body, "sha256").unwrap_or("")
    );
    if jobs.is_empty() {
        message.push_str("job: none\n");
    }
    for job in jobs {
        message.push_str(&format!("job: {}\n", job));
    }
    message.push_str(&format!(
        "by: {}\ntime: {}\n",
        value(body, "by").unwrap_or(""),
        value(body, "time").unwrap_or("")
    ));
    message
}

/// The message of the tag of the acceptance of the work: the lines of the record `body`.
pub fn work_message(name: &str, body: &str) -> String {
    format!("Accept the work ({})\n\n{}", name, body)
}

/// The hashes of a job that a message of the tag of a plan's file names.
fn jobs_in(message: &str) -> Vec<&str> {
    message.lines().filter_map(|line| line.strip_prefix("job: ")).collect()
}

/// What an acceptance is, as `signing_ready` says it.
pub const ACCEPTANCE_SIGNED: &str = "an acceptance is a signed tag";

/// The setting of git that is `wb`'s own: the SSH key `wb` signs with (#340). Where it is set, `wb` alone signs with it
/// (`signing_args`), and `gpg.format`, `user.signingkey` and `commit.gpgsign` are not read. `wb` never writes it.
pub const OWN_KEY: &str = "watchbill.signingkey";

/// The setting git signs with where `OWN_KEY` is not set.
const GIT_KEY: &str = "user.signingkey";

/// The value of `watchbill.signingkey` in git's config of `root`, where it is set and not empty.
fn own_key(root: &str) -> Option<String> {
    git_line(root, &["config", OWN_KEY])
        .ok()
        .filter(|value| !value.is_empty())
}

/// The setting the key of `root` is found in, and its value: `watchbill.signingkey` where it is set, else
/// `user.signingkey` (set or not: the value is then empty).
fn key_setting(root: &str) -> (&'static str, String) {
    match own_key(root) {
        Some(value) => (OWN_KEY, value),
        None => (GIT_KEY, git_line(root, &["config", GIT_KEY]).unwrap_or_default()),
    }
}

/// The scope of git's config that holds `setting` for `root`: `local`, `global`, `system` or `worktree`; none where it
/// cannot be told.
fn scope_of(root: &str, setting: &str) -> Option<String> {
    let line = git(root, &["config", "--show-scope", "--get", setting], None).ok()?;
    let line = String::from_utf8_lossy(&line);
    line.split_once('\t')
        .map(|(scope, _)| scope.trim().to_string())
        .filter(|scope| !scope.is_empty())
}

/// The arguments of one git call that signs, with `args` after them. Where `watchbill.signingkey` is set, git is told
/// to sign with that SSH key by `-c` for this call alone, whatever `gpg.format`, `user.signingkey` and `commit.gpgsign`
/// say: nothing of the person's config is read or written. Every call of `wb` that signs takes its arguments from here,
/// so none can be missed (#340).
pub(crate) fn signing_args(root: &str, args: &[&str]) -> Vec<String> {
    let mut all = Vec::new();
    if let Some(value) = own_key(root) {
        all.extend(["-c".to_string(), "gpg.format=ssh".to_string()]);
        all.extend(["-c".to_string(), format!("{}={}", GIT_KEY, value)]);
    }
    all.extend(args.iter().map(|arg| arg.to_string()));
    all
}

/// Where a person sets the key `wb` signs with, said in a refusal: both ways.
fn both_ways() -> String {
    format!(
        "Set a key with `git config {} <the path of your SSH key>`, or with `git config gpg.format ssh` and `git config {} <the path of your SSH key>`.",
        OWN_KEY, GIT_KEY
    )
}

/// Whether `wb` can sign with an SSH key in git's config of `root`: `watchbill.signingkey` is set and holds a public
/// key of OpenSSH, or else `user.signingkey` is set and `gpg.format` is `ssh`. The setting that is not, named, with how
/// to set it; `what` says what is signed.
pub fn signing_ready(root: &str, what: &str) -> Result<(), String> {
    if own_key(root).is_some() {
        // Where it is set it is the only one looked at, and a value that is no public key is refused, even where the
        // other settings would serve.
        return signing_key(root).map(|_| ());
    }
    let key = git_line(root, &["config", GIT_KEY]).unwrap_or_default();
    if key.is_empty() {
        return Err(format!(
            "git has no signing key set ({} or {}), and {}, checked against {}. {}",
            OWN_KEY,
            GIT_KEY,
            what,
            PATH,
            both_ways()
        ));
    }
    let format = git_line(root, &["config", "gpg.format"]).unwrap_or_default();
    if format != "ssh" {
        let now = if format.is_empty() {
            "not set, so git signs with OpenPGP".to_string()
        } else {
            crate::issue::shown(&format).to_string()
        };
        return Err(format!(
            "git signs with an SSH key only where gpg.format is ssh, and it is {}. {}",
            now,
            both_ways()
        ));
    }
    Ok(())
}

/// `signing_ready` for an acceptance, which is a tag made first and checked after: where the key is that of
/// `watchbill.signingkey`, it is also looked up in `list` for the role `accept` before anything is made, as a start and
/// a commit of a job do (`signer_for`).
pub fn accept_ready(root: &str, what: &str, list: &List) -> Result<(), String> {
    signing_ready(root, what)?;
    if own_key(root).is_some() {
        signer_for(root, list, "accept")?;
    }
    Ok(())
}

/// The key `wb` signs with, for `wb doctor`: the setting it was found in, the scope of git's config that holds it,
/// and the key as its type and base64. Else why `wb` cannot sign (`signing_ready`, then `signing_key`).
pub fn signing_found(root: &str) -> Result<(&'static str, Option<String>, String, String), String> {
    signing_ready(root, "an acceptance is a signed tag")?;
    let (setting, _) = key_setting(root);
    let (kind, key) = signing_key(root)?;
    Ok((setting, scope_of(root, setting), kind, key))
}

/// The public key `wb` signs with, from `watchbill.signingkey` of `root` where it is set, else from `user.signingkey`
/// (#236, #340): the key itself where it is written as
/// `key::<type> <key>`, else the file it names where that holds a public key, else that file with `.pub` after its
/// name. As its type and its key in base64, or why it cannot be told.
pub fn signing_key(root: &str) -> Result<(String, String), String> {
    let (setting, set) = key_setting(root);
    let public = |text: &str| -> Option<(String, String)> {
        let words: Vec<&str> = text.split_whitespace().collect();
        match words.as_slice() {
            [kind, key, ..] if KINDS.contains(kind) && holds_kind(key, kind) => {
                Some((kind.to_string(), key.to_string()))
            }
            _ => None,
        }
    };
    if let Some(literal) = set.strip_prefix("key::") {
        return public(literal).ok_or_else(|| {
            format!(
                "{} of git holds key:: and no public key of OpenSSH after it, as {}",
                setting,
                crate::issue::shown(&set)
            )
        });
    }
    let path = match set.strip_prefix("~/") {
        Some(rest) => match std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .filter(|home| home.is_absolute())
        {
            Some(home) => home.join(rest),
            None => {
                return Err(format!(
                    "{} of git is {}, and HOME names no folder",
                    setting,
                    crate::issue::shown(&set)
                ))
            }
        },
        // A relative path is read as git reads it: from the folder of `root`, where it runs (`-C root`).
        None => std::path::Path::new(root).join(&set),
    };
    let read = |path: &std::path::Path| {
        crate::bounded::read_plain(path, CAP)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
    };
    if let Some(found) = read(&path).as_deref().and_then(public) {
        return Ok(found);
    }
    let mut with_pub = path.clone().into_os_string();
    with_pub.push(".pub");
    let with_pub = std::path::PathBuf::from(with_pub);
    read(&with_pub).as_deref().and_then(public).ok_or_else(|| {
        format!(
            "the public key git signs with cannot be told: {} names {}, which is not a public key, and {} is not one either",
            setting,
            path.display(),
            with_pub.display()
        )
    })
}

/// The identity that the list gives the key git signs with (`signing_key`), where it holds `role`; else why not: the
/// key cannot be told, it is not in the list, or the list holds it without the role. The key is named.
pub fn signer_for(root: &str, list: &List, role: &str) -> Result<String, String> {
    let (kind, key) = signing_key(root)?;
    let shown = format!("{} {}", kind, key);
    match list
        .signers
        .iter()
        .find(|signer| signer.key == key && signer.kind == kind)
    {
        None => Err(format!(
            "the key git signs with, {} ({}), is not in {} of {}, which a person adds by a change that a person merges",
            shown,
            key_setting(root).0,
            PATH,
            list.on
        )),
        Some(signer) if !signer.roles.iter().any(|held| held == role) => Err(format!(
            "the key git signs with, {} ({}), is that of {}, which {} of {} holds without the role {}",
            shown,
            key_setting(root).0,
            crate::issue::shown(&signer.identity),
            PATH,
            list.on,
            role
        )),
        Some(signer) => Ok(signer.identity.clone()),
    }
}

/// The identity of the key git signs with, where the list of the default branch holds it without the role `role`
/// (WB-CMD-417): escaped, as a line shows it.
pub(crate) fn lacks_role(root: &str, role: &str) -> Option<String> {
    let Keys::List(list) = load(root) else {
        return None;
    };
    let (kind, key) = signing_key(root).ok()?;
    list.signers
        .iter()
        .find(|signer| signer.key == key && signer.kind == kind)
        .filter(|signer| !signer.roles.iter().any(|held| held == role))
        .map(|signer| crate::issue::shown(&signer.identity))
}

/// The id of the blob of `bytes`, as git would write it with no filter.
pub fn blob_of(root: &str, bytes: &[u8], write: bool) -> Result<String, String> {
    let args: &[&str] = if write {
        &["hash-object", "-w", "--no-filters", "--stdin"]
    } else {
        &["hash-object", "--no-filters", "--stdin"]
    };
    git(root, args, Some(bytes)).map(|printed| String::from_utf8_lossy(&printed).trim().to_string())
}

/// Makes the signed tag `tag` on `target` with `message`, by `git tag -s`, as the person's git signs. Never over a tag
/// that is there.
pub fn sign(root: &str, tag: &str, target: &str, message: &str) -> Result<(), String> {
    let short = tag.strip_prefix("refs/tags/").unwrap_or(tag);
    let args = signing_args(root, &["tag", "-s", "--cleanup=verbatim", "-F", "-", short, target]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    git(root, &args, Some(message.as_bytes())).map(|_| ())
}

/// Removes the tag `tag` that `wb` made at `object`, where it is still there.
pub fn unmake(root: &str, tag: &str, object: &str) {
    let _ = git(root, &["update-ref", "-d", tag, object], None);
}

/// The object of the tag `tag`, where it is an annotated tag.
pub fn object_of(root: &str, tag: &str) -> Option<String> {
    git_line(root, &["rev-parse", "--verify", "-q", tag]).ok()
}

/// The most a tag of an acceptance may be: far above any message `wb` writes.
pub const TAG_CAP: u64 = 64 * 1024;

/// The tag object `tag` as `git cat-file tag` prints it, where it is no larger than `TAG_CAP`; else why not.
fn read_tag(root: &str, tag: &str) -> Result<Vec<u8>, String> {
    // The object is named once, so that the size asked is that of the object read.
    let object = git_line(root, &["rev-parse", "--verify", "-q", tag]).map_err(|_| "it cannot be read".to_string())?;
    let tag = object.as_str();
    match git_line(root, &["cat-file", "-s", tag]).map(|size| size.parse::<u64>()) {
        Ok(Ok(size)) if size <= TAG_CAP => {}
        Ok(Ok(_)) => return Err("it is larger than 64 KiB, and the tag of an acceptance is not".to_string()),
        Ok(Err(_)) | Err(_) => return Err("git could not say its size".to_string()),
    }
    let raw = git(root, &["cat-file", "tag", tag], None).map_err(|why| format!("it cannot be read ({})", why))?;
    if raw.len() as u64 > TAG_CAP {
        return Err("it is larger than 64 KiB, and the tag of an acceptance is not".to_string());
    }
    Ok(raw)
}

/// Checks the tag `tag` of an acceptance against `keys`: it is there, is a tag signed by a key of the list with the
/// role `accept`, on the object `target` of the type `kind`, named `tag`, and its message is `message`. Where the
/// message differs in its `job:` lines alone, the words say how the job differs.
fn checked(root: &str, keys: &Keys, tag: &str, kind: &str, target: &str, message: &str) -> Signed {
    let list = match keys {
        Keys::Missing(why) => return Signed::Void(why.clone()),
        Keys::Fault(why) => return Signed::Void(format!("{}, so no acceptance counts", why)),
        Keys::List(list) => list,
    };
    let void = |why: String| Signed::Void(format!("{}: {}, so the acceptance counts for nothing", tag, why));
    match git_line(root, &["cat-file", "-t", tag]) {
        Err(_) => return Signed::Void(format!("{} is not there, so the acceptance counts for nothing", tag)),
        Ok(found) if found != "tag" => return void("unsigned".to_string()),
        Ok(_) => {}
    }
    let raw = match read_tag(root, tag) {
        Ok(raw) => raw,
        Err(why) => return void(why),
    };
    match verify(&raw, "accept", list) {
        Err(why) => void(format!("its signature could not be checked: {}", why)),
        Ok(Verdict::Unsigned) => void("unsigned".to_string()),
        Ok(Verdict::NotListed) => void(format!("signed by a key that is not in {} of {}", PATH, list.on)),
        Ok(Verdict::WithoutRole(identity)) => void(format!(
            "signed by the key of {}, which {} of {} holds without the role accept",
            crate::issue::shown(&identity),
            PATH,
            list.on
        )),
        Ok(Verdict::Broken) => {
            void("its signature does not check: what was signed is not what the tag holds".to_string())
        }
        Ok(Verdict::Good(identity)) => {
            // The header, and the message up to where the signature starts as git finds it: the last line that starts
            // one. Text after an earlier marker is a part of the message.
            let end = signature_start(&raw).unwrap_or(raw.len());
            let text = String::from_utf8_lossy(&raw[..end]).to_string();
            let Some((head, found)) = text.split_once("\n\n") else {
                return void("it is not a tag of an acceptance".to_string());
            };
            let header = |key: &str| {
                head.lines()
                    .find_map(|line| line.strip_prefix(key).and_then(|rest| rest.strip_prefix(' ')))
            };
            let short = tag.strip_prefix("refs/tags/").unwrap_or(tag);
            if header("object") != Some(target) || header("type") != Some(kind) || header("tag") != Some(short) {
                return void(format!(
                    "it is not on the {} {} of the acceptance",
                    kind,
                    crate::view::short(target)
                ));
            }
            if found != message {
                let (then, now) = (jobs_in(found), jobs_in(message));
                let without = |text: &str| {
                    text.lines()
                        .filter(|line| !line.starts_with("job: "))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                if then != now && without(found) == without(message) {
                    let shown = |jobs: &[&str]| {
                        jobs.iter()
                            .map(|job| crate::issue::shown(job))
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    return void(format!(
                        "names the jobs {}, and the plan's jobs are now {}: text was taken in after the acceptance",
                        shown(&then),
                        shown(&now)
                    ));
                }
                return void("its message is not that of the acceptance".to_string());
            }
            Signed::Good(format!(
                "{}: signed by {}, with the role accept in {} of {}",
                tag,
                crate::issue::shown(&identity),
                PATH,
                list.on
            ))
        }
    }
}

/// The signature of the acceptance `body` (the message of its tag) of the plan's file of `name`, whose bytes are
/// `bytes`, against `keys`. `keys` must be the list `load` or `load_on` read in this same run: the stamps of the plan's
/// ref are checked against them too, and no second list is read (#565).
pub(crate) fn file_signed(root: &str, keys: &Keys, name: &str, bytes: &[u8], body: &str) -> Signed {
    if let Keys::Missing(why) = keys {
        return Signed::Void(why.clone());
    }
    let jobs = crate::plan::source_hashes(root, name);
    let tag = tag_of(ACCEPT_TAGS, name, body.replace("\r\n", "\n").as_bytes());
    // The tag is on a commit of the plan's ref that holds the file it accepts (#404); the ref goes on from it, and no
    // planner round and no edit came after it.
    if git_line(root, &["rev-parse", "--verify", "-q", &tag]).is_err() {
        return Signed::Void(format!("{} is not there, so the acceptance counts for nothing", tag));
    }
    let void = |why: &str| Signed::Void(format!("{}: {}, so the acceptance counts for nothing", tag, why));
    let Ok(commit) = git_line(root, &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", tag)]) else {
        return void("it is not on a commit of the plan's ref");
    };
    if crate::issue::file_at(root, &commit).ok().flatten().as_deref() != Some(bytes) {
        return void("its commit does not hold the plan's file as it is now");
    }
    let full = crate::stamps::full(name);
    if git(root, &["merge-base", "--is-ancestor", &commit, &full], None).is_err() {
        return void(&format!("its commit is not on {}", full));
    }
    let after = git_line(root, &["log", "--format=%H %s", &format!("{}..{}", commit, full)]).unwrap_or_default();
    let after: Vec<(&str, &str)> = after.lines().filter_map(|line| line.split_once(' ')).collect();
    if after
        .iter()
        .any(|(_, first)| first.starts_with(crate::stamps::FILE) || first.starts_with(crate::stamps::EDIT))
    {
        return void("the plan's file was written again since the acceptance");
    }
    // A planner round after it voids it, unless a `[revert]` took the round back (WB-JOB-42). The ref is read against
    // `keys`, which every caller has from `load` in the same run (#565).
    let Ok(ledger) = crate::stamps::read_with(root, name, keys) else {
        return void(&format!("{} cannot be read", full));
    };
    let counted = ledger.stamps();
    let planned = ledger.live().any(|entry| {
        after.iter().any(|(hash, _)| *hash == entry.commit)
            && crate::starter::role_and_round("[stamp] ", &entry.first)
                .is_some_and(|(role, round)| role == "planner" && counted.contains(&(role.clone(), round)))
    });
    if planned {
        return void("planned again after the acceptance");
    }
    let verdict = checked(root, keys, &tag, "commit", &commit, &file_message(name, body, &jobs));
    // An intake after it voids it, also one that leaves the plan's jobs as they were (#520, #633): it is a commit of
    // `wb plan` that adds to the plan, signed as every commit that counts on the ref is.
    if matches!(verdict, Signed::Good(_)) && after.iter().any(|(_, first)| first.starts_with(crate::plan::ADDS)) {
        return void("a job was taken in on the plan's ref after the acceptance");
    }
    verdict
}

/// The signature of the acceptance of the work of `name`, whose record is `body` and names `commit`, against `keys`.
pub fn work_signed(root: &str, keys: &Keys, name: &str, commit: &str, body: &str) -> Signed {
    let tag = tag_of(FINISHED_TAGS, name, body.as_bytes());
    checked(root, keys, &tag, "commit", commit, &work_message(name, body))
}

/// Makes and checks the signed tag of an acceptance, after it is said on `out` under `command` (with `-v` alone, #733): `Ok` with the tag where
/// it checks, else why, with the tag it made removed again.
pub fn make(
    root: &str,
    keys: &Keys,
    command: &str,
    tag: &str,
    kind: &str,
    target: &str,
    message: &str,
    out: &mut dyn Write,
) -> Result<(), String> {
    crate::refusal::detail(
        out,
        format_args!(
            "{}: will make the signed tag {} on the {} {}, with the message:\n{}",
            command, tag, kind, target, message
        ),
    );
    let _ = out.flush();
    sign(root, tag, target, message).map_err(|why| format!("the signed tag {} could not be made: {}", tag, why))?;
    let made = object_of(root, tag).unwrap_or_default();
    let raw = read_tag(root, tag).unwrap_or_default();
    let list = match keys {
        Keys::List(list) => list,
        _ => {
            unmake(root, tag, &made);
            return Err(format!("{} could not be read again", PATH));
        }
    };
    let verdict = verify(&raw, "accept", list);
    let why = match verdict {
        Ok(Verdict::Good(_)) => return Ok(()),
        Ok(Verdict::Unsigned) => "git made it unsigned".to_string(),
        Ok(Verdict::NotListed) => format!(
            "it is signed by a key that is not in {} of {}, which a person adds by a change that a person merges",
            PATH, list.on
        ),
        Ok(Verdict::WithoutRole(identity)) => format!(
            "it is signed by the key of {}, which {} of {} holds without the role accept",
            crate::issue::shown(&identity),
            PATH,
            list.on
        ),
        Ok(Verdict::Broken) => "its signature does not check".to_string(),
        Err(why) => format!("its signature could not be checked: {}", why),
    };
    unmake(root, tag, &made);
    Err(format!("the tag {} does not check: {}. It is removed again", tag, why))
}
