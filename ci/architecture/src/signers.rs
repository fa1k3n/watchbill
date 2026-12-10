//! The few lines of `wb`'s `src/signers.rs` that the check of the approval needs (#652): git read so that nothing but
//! the repository's own objects decides, the list `.watchbill/signers` of the tip of the default branch, and the check
//! of a signed commit with `ssh-keygen`. They are taken in, not shared: this package needs nothing of `wb`.
//!
//! A line of the list is `<identity> roles="<role>,..." <key type> <base64 key> [comment]`, held to its form as `wb`
//! holds it: a role is one of `wb`'s roles (`ROLES`), so that a list counts here only where it counts in `wb`. A list
//! with a line that does not hold counts for nothing, nor does a list with no key. Only the role this check asks for,
//! `architecture`, gives a key any weight.

use std::io::Write;
use std::process::{Command, Stdio};

/// The roles a key may hold: `wb`'s `ROLES` of `src/signers.rs`, as they are. They must follow it: a role `wb` adds is
/// added here in the same pull request, and until then a list that names it counts for nothing here, as any list `wb`
/// would refuse.
const ROLES: [&str; 6] = ["accept", "start", "handover", "answer", "architecture", "unattended"];

/// The list, from the root of the repository.
pub const PATH: &str = ".watchbill/signers";

/// The most the list may be.
const CAP: u64 = 64 * 1024;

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

/// The graft file every read gives git: below a file, so it cannot be there.
const NO_GRAFTS: &str = "/dev/null/wb-no-grafts";

/// Runs git in `root` with no variable `GIT_*` of this process and with no replace ref, no graft and no lazy fetch, as
/// `wb`'s `signers::git` does: what a replace ref or a graft says an object is never decides, and nothing is fetched.
/// What it printed, or what it said.
pub fn git(root: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = Command::new("git");
    command.arg("--no-replace-objects").arg("-C").arg(root).args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command.env("GIT_NO_LAZY_FETCH", "1");
    command.env("GIT_GRAFT_FILE", NO_GRAFTS);
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("git could not be run: {}", error))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said: String = said.trim().chars().filter(|c| !c.is_control() || *c == '\n').collect();
    Err(if said.is_empty() {
        format!("git {} failed", args.first().copied().unwrap_or(""))
    } else {
        said
    })
}

fn git_line(root: &str, args: &[&str]) -> Result<String, String> {
    git(root, args).map(|printed| String::from_utf8_lossy(&printed).trim().to_string())
}

/// The root of the repository that holds `folder`, as `git rev-parse --show-toplevel` says it; `None` outside one.
pub fn root_of(folder: &str) -> Option<String> {
    git_line(folder, &["rev-parse", "--show-toplevel"])
        .ok()
        .filter(|root| !root.is_empty())
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    pub identity: String,
    pub roles: Vec<String>,
    /// The key type.
    pub kind: String,
    /// The key, in base64.
    pub key: String,
}

/// The list as the default branch has it.
pub struct List {
    /// The default branch, as a person writes it (`main`, `origin/main`).
    pub on: String,
    pub signers: Vec<Signer>,
}

/// What a signature is checked against.
pub enum Keys {
    /// No list on the default branch, one with no key, or no default branch: nothing counts.
    Missing(String),
    List(List),
    /// A list that cannot be read: nothing counts.
    Fault(String),
}

/// What a signature says.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Signed by a key of the list that holds the role, of this identity.
    Good(String),
    Unsigned,
    /// Signed by a key that is not in the list, or not with SSH.
    NotListed,
    /// Signed by a key of the list, of this identity, that does not hold the role.
    WithoutRole(String),
    /// Signed by a key of the list, and the signature does not check.
    Broken,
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

/// Whether the base64 `key` holds a public key of the type `kind`: its first field, a length and a text, is the type.
fn holds_kind(key: &str, kind: &str) -> bool {
    let Some(bytes) = base64(key) else { return false };
    if bytes.len() < 4 {
        return false;
    }
    let length = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    bytes.len() > 4 + length && &bytes[4..4 + length] == kind.as_bytes()
}

/// One line of the list, or why it is not one.
fn line_of(text: &str) -> Result<Signer, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 4 {
        return Err("a line is an identity, roles=\"<role>,...\", a key type and a key".to_string());
    }
    let identity = words[0];
    if identity.len() > 254 || identity.chars().any(|c| c.is_control() || "*?!,\"'\\".contains(c)) {
        return Err("the identity is not one principal".to_string());
    }
    let Some(inner) = words[1]
        .strip_prefix("roles=\"")
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return Err("after the identity comes the option roles=\"<role>,...\"".to_string());
    };
    let mut roles: Vec<String> = Vec::new();
    for role in inner.split(',') {
        if !ROLES.contains(&role) {
            return Err(format!(
                "the role `{}` is not known; the roles are: {}",
                role.escape_default(),
                ROLES.join(", ")
            ));
        }
        if roles.iter().any(|before| before == role) {
            return Err(format!("the role `{}` stands twice", role));
        }
        roles.push(role.to_string());
    }
    let kind = words[2];
    if !KINDS.contains(&kind) {
        return Err("the key type is not one of OpenSSH".to_string());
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
    })
}

/// Reads the list: every line that is not empty or a comment, each held to its form. The faults, as `line <n>: <why>`.
fn parse(text: &str) -> Result<Vec<Signer>, Vec<String>> {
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
        match line_of(trimmed) {
            Ok(signer) if signers.iter().any(|before| before.key == signer.key) => {
                faults.push(format!("line {}: the key stands on two lines", number))
            }
            Ok(signer) => signers.push(signer),
            Err(why) => faults.push(format!("line {}: {}", number, why)),
        }
    }
    if faults.is_empty() {
        Ok(signers)
    } else {
        Err(faults)
    }
}

/// The default branch: `refs/remotes/origin/HEAD`, else `origin/main`, `main`, `origin/master`, `master`, as `wb`
/// finds it.
fn default_branch(root: &str) -> Option<String> {
    let exists = |full: &str| {
        git(
            root,
            &["rev-parse", "--verify", "--quiet", &format!("{}^{{commit}}", full)],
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

/// The list of the tip of the default branch of the repository at `root`. A missing list is never skipped: with no
/// default branch, or none on it, nothing counts.
pub fn load(root: &str) -> Keys {
    let Some(default) = default_branch(root) else {
        return Keys::Missing(format!(
            "no default branch was found, so there is no {}: nothing is signed, so nothing counts",
            PATH
        ));
    };
    let on = default
        .strip_prefix("refs/heads/")
        .or_else(|| default.strip_prefix("refs/remotes/"))
        .unwrap_or(&default)
        .to_string();
    let fault = |why: String| Keys::Fault(format!("{} of {} cannot be read: {}", PATH, on, why));
    let entry = match git(root, &["ls-tree", "-z", &default, "--", PATH]) {
        Ok(entry) => entry,
        Err(why) => return fault(why),
    };
    if entry.is_empty() {
        return Keys::Missing(format!("no {} on {}: nothing is signed, so nothing counts", PATH, on));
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
    let text = match git(root, &["cat-file", "blob", object]).map(String::from_utf8) {
        Ok(Ok(text)) => text,
        Ok(Err(_)) => return fault("it is not UTF-8 text".to_string()),
        Err(why) => return fault(why),
    };
    match parse(&text) {
        Ok(signers) if signers.is_empty() => Keys::Missing(format!(
            "{} on {} holds no key: nothing is signed, so nothing counts",
            PATH, on
        )),
        Ok(signers) => Keys::List(List { on, signers }),
        Err(faults) => fault(faults.join("; ")),
    }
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

/// A folder of its own under `$TMPDIR`, readable by this user alone, removed when it is dropped.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, String> {
        use std::os::unix::fs::DirBuilderExt;
        let base = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.subsec_nanos())
            .unwrap_or(0);
        for attempt in 0..100u32 {
            let path = base.join(format!("architecture-{}-{}-{}", std::process::id(), nanos, attempt));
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

    fn write(&self, name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).map_err(|error| format!("{} could not be written ({})", path.display(), error))?;
        Ok(path)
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

/// Checks the signature of the commit `raw` (as `git cat-file commit` prints it), as git signs one with SSH (the
/// namespace `git`), against the keys of `list` that hold `role`. `ssh-keygen` checks it, against files of git's form
/// made from the list in a folder of its own: no setting of git decides what is trusted. `Err` where it could not be
/// checked.
pub fn verify_commit(raw: &[u8], role: &str, list: &List) -> Result<Verdict, String> {
    let Some((payload, signature)) = commit_parts(raw) else {
        return Ok(Verdict::Unsigned);
    };
    if signature.is_empty() {
        return Ok(Verdict::Broken);
    }
    if !signature.starts_with(b"-----BEGIN SSH SIGNATURE-----") {
        return Ok(Verdict::NotListed);
    }
    let scratch = Scratch::new()?;
    let sig = scratch.write("signature", &signature)?;
    let all = scratch.write("all", allowed(&list.signers, &|_| true).as_bytes())?;
    let with_role = scratch.write(
        "role",
        allowed(&list.signers, &|signer| signer.roles.iter().any(|held| held == role)).as_bytes(),
    )?;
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
            Some(&payload),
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
