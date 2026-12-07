//! The check of the model of Watchbill's architecture and of its approval (#579), run by this repository's CI as the
//! program `architecture <base> <head>` (#652): the difference between two models of the architecture, as LikeC4
//! exports them (`likec4 export json --skip-layout`), and the signed approval of the head's model in
//! `docs/architecture/APPROVED`. It was `wb check --architecture` until #652 took it out of `wb`.
//!
//! Only the model of the project `watchbill` counts. Of it, only what the issue counts is kept, as the lines of a
//! canonical form: an element by its id and kind; a relationship by its two ends, each with its project, and its kind;
//! and of a contract its title, technology and metadata as well. A description, a title of anything but a contract,
//! a view, the layout and the order of the export make no difference. Each field of a line is written as a JSON string,
//! and the lines are sorted, so that two exports of one model give one form, and one hash.
//!
//! The export is read by the reader of JSON at the end of this file, strict as RFC 8259 writes JSON and bounded: sha2
//! is the one crate of this package, as it is of `wb` for the hash.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

pub mod signers;

use signers::{Keys, Verdict};

/// The project whose model counts: the name in `docs/architecture/likec4.config.json`.
pub const PROJECT: &str = "watchbill";

/// The file of the approval, read at `HEAD`.
pub const APPROVED: &str = "docs/architecture/APPROVED";

/// The role of `.watchbill/signers` that approves a model.
pub const ROLE: &str = "architecture";

/// The largest export that is read: 16 MiB.
pub const CAP: u64 = 16 * 1024 * 1024;

/// The deepest nesting of arrays and objects that is read in an export.
pub const DEPTH: usize = 64;

/// The model of one project: the lines of its canonical form, sorted, each without its line feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    lines: Vec<String>,
}

impl Model {
    /// The canonical form: each line followed by a line feed.
    pub fn canonical(&self) -> String {
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(line);
            text.push('\n');
        }
        text
    }

    /// The SHA-256 of the canonical form, as 64 lowercase hexadecimal digits.
    pub fn hash(&self) -> String {
        Sha256::digest(self.canonical().as_bytes())
            .iter()
            .map(|byte| format!("{:02x}", byte))
            .collect()
    }
}

/// The model of `project` in an export of LikeC4: one model, or a list of them, one for each project. `Err` names
/// what is wrong: the text is not strict JSON, is nested deeper than `DEPTH`, holds no model of `project` or two, or
/// a model lacks a field that counts.
pub fn model_of(export: &str, project: &str) -> Result<Model, String> {
    let value = parse(export)?;
    let models: Vec<&Json> = match &value {
        Json::Object(_) => vec![&value],
        Json::Array(items) => items.iter().collect(),
        _ => return Err("it is neither a model nor a list of models".to_string()),
    };
    let mut found = Vec::new();
    for model in models {
        if !matches!(model, Json::Object(_)) {
            return Err("an item of the list is not a model".to_string());
        }
        match model.get("projectId") {
            Some(Json::Str(id)) if id == project => found.push(model),
            Some(Json::Str(_)) => {}
            _ => return Err("a model has no projectId".to_string()),
        }
    }
    match found.as_slice() {
        [] => Err(format!("it holds no model of the project {}", project)),
        [model] => lines_of(model, project).map(|mut lines| {
            lines.sort();
            Model { lines }
        }),
        _ => Err(format!("it holds {} models of the project {}", found.len(), project)),
    }
}

/// A field as a JSON string, quotes included, as `wb` writes one (`src/json.rs`): the short forms where JSON has them,
/// `\u00XX` for the other control characters and DEL, and every other character as it is. The hashes approved in
/// `docs/architecture/APPROVED` were made with this form, so it does not change.
fn quoted(text: &str) -> String {
    let mut into = String::with_capacity(text.len() + 2);
    into.push('"');
    for c in text.chars() {
        match c {
            '"' => into.push_str("\\\""),
            '\\' => into.push_str("\\\\"),
            '\n' => into.push_str("\\n"),
            '\r' => into.push_str("\\r"),
            '\t' => into.push_str("\\t"),
            '\u{8}' => into.push_str("\\b"),
            '\u{c}' => into.push_str("\\f"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => into.push_str(&format!("\\u{:04x}", c as u32)),
            c => into.push(c),
        }
    }
    into.push('"');
    into
}

/// The text of the export at `path`: a plain file of `CAP` bytes or fewer, as `wb` read it (`src/bounded.rs`). A link
/// is never followed, and what is not a plain file is never read: it is opened without waiting, so that a named pipe
/// does not make the check wait, and the open file is looked at again. `Err` says why it was not read.
pub fn read_export(path: &Path) -> Result<String, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let looked = std::fs::symlink_metadata(path).map_err(|error| system_words(&error))?;
    if !looked.file_type().is_file() {
        return Err("it is not a plain file".to_string());
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
        .map_err(|error| system_words(&error))?;
    let opened = file.metadata().map_err(|error| system_words(&error))?;
    if !opened.file_type().is_file() {
        return Err("it is not a plain file".to_string());
    }
    let too_big = || format!("it is over {} MiB", CAP / (1024 * 1024));
    if opened.len() > CAP {
        return Err(too_big());
    }
    let mut bytes = Vec::new();
    file.take(CAP + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| system_words(&error))?;
    if bytes.len() as u64 > CAP {
        return Err(too_big());
    }
    String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_string())
}

/// The words of an error of the system, without the number the standard library adds.
fn system_words(error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        return "it is not there".to_string();
    }
    let words = error.to_string();
    match words.find(" (os error") {
        Some(at) => words[..at].to_string(),
        None => words,
    }
}

/// `O_NONBLOCK`, the same on every architecture that Enterprise Linux 9 and Fedora are built for (x86_64, aarch64,
/// ppc64le, s390x, i686 and riscv64), as `wb` has it (`src/manifest.rs`): the standard library has no name for it. A
/// build for any other architecture is refused, where the value is not the same.
const O_NONBLOCK: i32 = 0o4000;

#[cfg(not(all(
    target_os = "linux",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "powerpc64",
        target_arch = "s390x",
        target_arch = "x86",
        target_arch = "riscv64"
    )
)))]
compile_error!("O_NONBLOCK is written out in ci/architecture/src/lib.rs and is known for Linux on x86_64, aarch64, powerpc64, s390x, x86 and riscv64 only");

/// The text of `key` of an object, where it is there; `Err` where it is there and is no string.
fn text_of<'a>(object: &'a Json, key: &str, what: &str) -> Result<Option<&'a str>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(Json::Str(text)) => Ok(Some(text)),
        Some(_) => Err(format!("{} has a {} that is no string", what, key)),
    }
}

/// The values of one key of the metadata of a contract: a string, or a list of strings.
fn metadata_values<'a>(value: &'a Json, name: &str, what: &str) -> Result<Vec<&'a str>, String> {
    let fault = || format!("{} has metadata {} that is no string", what, quoted(name));
    match value {
        Json::Str(text) => Ok(vec![text]),
        Json::Array(items) => items
            .iter()
            .map(|item| match item {
                Json::Str(text) => Ok(text.as_str()),
                _ => Err(fault()),
            })
            .collect(),
        _ => Err(fault()),
    }
}

/// The lines of the canonical form of one model, not yet sorted.
fn lines_of(model: &Json, project: &str) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    let Some(Json::Object(elements)) = model.get("elements") else {
        return Err(format!("the model of {} has no object of elements", project));
    };
    for (key, element) in elements {
        let what = format!("the element {}", quoted(key));
        if !matches!(element, Json::Object(_)) {
            return Err(format!("{} is no object", what));
        }
        let id = text_of(element, "id", &what)?.ok_or_else(|| format!("{} has no id", what))?;
        let kind = text_of(element, "kind", &what)?.ok_or_else(|| format!("{} has no kind", what))?;
        lines.push(format!("element {} {}", quoted(id), quoted(kind)));
        if kind != "contract" {
            continue;
        }
        let id = quoted(id);
        let title = text_of(element, "title", &what)?.ok_or_else(|| format!("{} has no title", what))?;
        lines.push(format!("contract {} \"title\" {}", id, quoted(title)));
        if let Some(technology) = text_of(element, "technology", &what)? {
            lines.push(format!("contract {} \"technology\" {}", id, quoted(technology)));
        }
        match element.get("metadata") {
            None => {}
            Some(Json::Object(pairs)) => {
                for (name, value) in pairs {
                    for text in metadata_values(value, name, &what)? {
                        lines.push(format!(
                            "contract {} \"metadata\" {} {}",
                            id,
                            quoted(name),
                            quoted(text)
                        ));
                    }
                }
            }
            Some(_) => return Err(format!("{} has metadata that is no object", what)),
        }
    }
    let Some(Json::Object(relations)) = model.get("relations") else {
        return Err(format!("the model of {} has no object of relations", project));
    };
    for (key, relation) in relations {
        let what = format!("the relationship {}", quoted(key));
        if !matches!(relation, Json::Object(_)) {
            return Err(format!("{} is no object", what));
        }
        let end = |name: &str| -> Result<String, String> {
            let Some(end @ Json::Object(_)) = relation.get(name) else {
                return Err(format!("{} has no {}", what, name));
            };
            let at = format!("the {} of {}", name, what);
            let element = text_of(end, "model", &at)?.ok_or_else(|| format!("{} names no element", at))?;
            let of = text_of(end, "project", &at)?.unwrap_or(project);
            Ok(format!("{} {}", quoted(of), quoted(element)))
        };
        let (source, target) = (end("source")?, end("target")?);
        let kind = text_of(relation, "kind", &what)?.unwrap_or("");
        lines.push(format!("relation {} {} {}", source, target, quoted(kind)));
    }
    Ok(lines)
}

/// What differs between two models.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Difference {
    /// The lines of the canonical form that are not of a contract: `+ <line>` where the head has it and the base has
    /// not, `- <line>` the other way, sorted by the line.
    pub changes: Vec<String>,
    /// The lines of a contract, in the same form: a line `contract …`, or the line `element "<id>" "contract"`.
    pub contracts: Vec<String>,
}

impl Difference {
    /// Whether nothing differs.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty() && self.contracts.is_empty()
    }
}

/// Whether a line of the canonical form is of a contract. The kind is the last field of a line `element`, a JSON
/// string in which a quote is escaped, so ` "contract"` ends the line only where the kind is `contract`.
fn of_a_contract(line: &str) -> bool {
    line.starts_with("contract ") || (line.starts_with("element ") && line.ends_with(" \"contract\""))
}

/// The difference from `base` to `head`, line by line, a line that is there twice counted twice.
pub fn difference(base: &Model, head: &Model) -> Difference {
    let (mut old, mut new) = (base.lines.iter().peekable(), head.lines.iter().peekable());
    let mut found = Difference::default();
    let mut put = |sign: char, line: &String| {
        let into = if of_a_contract(line) {
            &mut found.contracts
        } else {
            &mut found.changes
        };
        into.push(format!("{} {}", sign, line));
    };
    loop {
        match (old.peek(), new.peek()) {
            (None, None) => break,
            (Some(a), Some(b)) if a == b => {
                old.next();
                new.next();
            }
            (Some(a), Some(b)) if a < b => {
                put('-', a);
                old.next();
            }
            (Some(a), None) => {
                put('-', a);
                old.next();
            }
            (_, Some(b)) => {
                put('+', b);
                new.next();
            }
        }
    }
    found
}

/// Whether the head's model, of hash `hash`, is approved in the repository at `root`: `Ok` with the line that says by
/// whom, `Err` with why not. `APPROVED` is read at `HEAD`, never in the working tree, and the last commit of `HEAD`
/// that changed it must be signed by a key of `.watchbill/signers` of the default branch with the role
/// `architecture`. Every read goes through `signers::git`: no replace ref, no graft, nothing fetched. A shallow
/// repository is refused, as its boundary is a graft.
pub fn approval(root: &str, hash: &str) -> Result<String, String> {
    let git_text =
        |args: &[&str]| signers::git(root, args).map(|printed| String::from_utf8_lossy(&printed).trim().to_string());
    if git_text(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).is_err() {
        return Err(format!("there is no {}: HEAD has no commit", APPROVED));
    }
    // A shallow boundary is git's own graft (`.git/shallow`), which no variable turns off: git reads the boundary as a
    // commit with no parent, so as one that put APPROVED there. The history must be whole.
    if git_text(&["rev-parse", "--is-shallow-repository"])? != "false" {
        return Err(format!(
            "the repository is shallow, so the last commit that changed {} cannot be known: fetch the whole history \
             (git fetch --unshallow)",
            APPROVED
        ));
    }
    let object = entry(root, "HEAD")?.ok_or_else(|| format!("there is no {} at HEAD", APPROVED))?;
    let size = git_text(&["cat-file", "-s", &object])
        .ok()
        .and_then(|size| size.parse::<u64>().ok())
        .ok_or_else(|| format!("git could not say the size of {} at HEAD", APPROVED))?;
    // 64 hexadecimal digits and a line feed; what is larger is no hash and is not read.
    let held = if size <= 65 {
        signers::git(root, &["cat-file", "blob", &object])?
    } else {
        Vec::new()
    };
    if held != format!("{}\n", hash).as_bytes() {
        let is_hash =
            held.len() == 65 && held[64] == b'\n' && held[..64].iter().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
        return Err(if is_hash {
            format!(
                "{} at HEAD holds {}, not the hash of this model",
                APPROVED,
                String::from_utf8_lossy(&held[..64])
            )
        } else {
            format!(
                "{} at HEAD is not 64 lowercase hexadecimal digits and a line feed, so not the hash of this model",
                APPROVED
            )
        });
    }
    let commit = git_text(&[
        "log",
        "-1",
        "--no-show-signature",
        "--format=%H",
        "HEAD",
        "--",
        APPROVED,
    ])?;
    if commit.is_empty() {
        return Err(format!("no commit of HEAD changed {}", APPROVED));
    }
    if entry(root, &commit)?.as_deref() != Some(object.as_str()) {
        return Err(format!(
            "{}, the last commit that changed {}, does not hold it as HEAD does",
            commit, APPROVED
        ));
    }
    let raw = signers::git(root, &["cat-file", "commit", &commit])?;
    let list = match signers::load(root) {
        Keys::List(list) => list,
        Keys::Missing(why) | Keys::Fault(why) => return Err(why),
    };
    let last = format!("{}, the last commit that changed {},", commit, APPROVED);
    let of = format!("{} of {}", signers::PATH, list.on);
    match signers::verify_commit(&raw, ROLE, &list)? {
        Verdict::Good(identity) => Ok(format!(
            "approved: {} holds this hash, and {} is signed by {}, a key of {} with the role {}",
            APPROVED, last, identity, of, ROLE
        )),
        Verdict::Unsigned => Err(format!("{} is not signed", last)),
        Verdict::NotListed => Err(format!("{} is signed by a key not in {}", last, of)),
        Verdict::WithoutRole(identity) => Err(format!(
            "{} is signed by {}, a key of {} without the role {}",
            last, identity, of, ROLE
        )),
        Verdict::Broken => Err(format!("{} has a signature that does not check", last)),
    }
}

/// The object of `APPROVED` in the tree of `commit`, where it is there, as a plain file.
fn entry(root: &str, commit: &str) -> Result<Option<String>, String> {
    let printed = signers::git(root, &["ls-tree", "-z", commit, "--", APPROVED])?;
    if printed.is_empty() {
        return Ok(None);
    }
    // `<mode> <type> <object>\t<path>`
    let printed = String::from_utf8_lossy(&printed).to_string();
    let head: Vec<&str> = printed.split('\t').next().unwrap_or("").split(' ').collect();
    match head.as_slice() {
        [mode, "blob", object] if matches!(*mode, "100644" | "100755") => Ok(Some(object.to_string())),
        _ => Err(format!("{} at {} is not a plain file", APPROVED, commit)),
    }
}

// ---- The reader of JSON: strict as RFC 8259 writes it, and bounded ----

/// A value of JSON as the reader keeps it. A number, `true`, `false` and `null` are checked and not kept: none counts.
#[derive(Debug)]
enum Json {
    Object(Vec<(String, Json)>),
    Array(Vec<Json>),
    Str(String),
    Other,
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }
}

/// The one value of JSON that is the whole of `text`, or where it is not JSON.
fn parse(text: &str) -> Result<Json, String> {
    let mut reader = Reader {
        bytes: text.as_bytes(),
        text,
        at: 0,
    };
    reader.space();
    let value = reader.value(0)?;
    reader.space();
    if reader.at < reader.bytes.len() {
        return Err(reader.fault("text after the value"));
    }
    Ok(value)
}

struct Reader<'a> {
    bytes: &'a [u8],
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn fault(&self, what: &str) -> String {
        format!("it is not JSON: {}, at byte {}", what, self.at)
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn word(&mut self, word: &str) -> Result<Json, String> {
        if self.bytes[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(Json::Other)
        } else {
            Err(self.fault(&format!("`{}` expected", word)))
        }
    }

    /// A value inside `depth` arrays and objects. One more than `DEPTH` is refused before it is gone into, so that no
    /// nesting runs the stack out.
    fn value(&mut self, depth: usize) -> Result<Json, String> {
        match self.peek() {
            Some(b'{' | b'[') if depth >= DEPTH => {
                Err(format!("it is nested deeper than {}, at byte {}", DEPTH, self.at))
            }
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') => self.word("true"),
            Some(b'f') => self.word("false"),
            Some(b'n') => self.word("null"),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(self.fault("a value expected")),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.at += 1;
        let mut pairs: Vec<(String, Json)> = Vec::new();
        let mut keys: BTreeSet<String> = BTreeSet::new();
        self.space();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Json::Object(pairs));
        }
        loop {
            self.space();
            if self.peek() != Some(b'"') {
                return Err(self.fault("a key expected"));
            }
            let key = self.string()?;
            if !keys.insert(key.clone()) {
                return Err(self.fault(&format!("the key {} is written twice", quoted(&key))));
            }
            self.space();
            if self.peek() != Some(b':') {
                return Err(self.fault("`:` expected"));
            }
            self.at += 1;
            self.space();
            let value = self.value(depth)?;
            pairs.push((key, value));
            self.space();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Json::Object(pairs));
                }
                _ => return Err(self.fault("`,` or `}` expected")),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, String> {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.space();
            items.push(self.value(depth)?);
            self.space();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(self.fault("`,` or `]` expected")),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut number = 0;
        for _ in 0..4 {
            let Some(digit) = self.peek().and_then(|c| (c as char).to_digit(16)) else {
                return Err(self.fault("four hexadecimal digits expected"));
            };
            number = number * 16 + digit;
            self.at += 1;
        }
        Ok(number)
    }

    /// The character of an escape `\u` whose four digits are read: a pair of surrogates is one character, and a
    /// surrogate alone is refused.
    fn unicode(&mut self) -> Result<char, String> {
        let first = self.hex4()?;
        let code = if (0xd800..0xdc00).contains(&first) {
            if !self.bytes[self.at..].starts_with(b"\\u") {
                return Err(self.fault("a high surrogate with no low one"));
            }
            self.at += 2;
            let low = self.hex4()?;
            if !(0xdc00..0xe000).contains(&low) {
                return Err(self.fault("a high surrogate with no low one"));
            }
            0x10000 + ((first - 0xd800) << 10) + (low - 0xdc00)
        } else if (0xdc00..0xe000).contains(&first) {
            return Err(self.fault("a lone low surrogate"));
        } else {
            first
        };
        char::from_u32(code).ok_or_else(|| self.fault("a code that is no character"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut text = String::new();
        loop {
            // The run up to the next quote, backslash or control character is taken as it is: the text is UTF-8, and
            // none of those is a byte of a character of more than one byte.
            let start = self.at;
            while matches!(self.peek(), Some(c) if c != b'"' && c != b'\\' && c >= 0x20) {
                self.at += 1;
            }
            text.push_str(&self.text[start..self.at]);
            match self.peek() {
                None => return Err(self.fault("a string is not ended")),
                Some(b'"') => {
                    self.at += 1;
                    return Ok(text);
                }
                Some(b'\\') => {
                    self.at += 1;
                    let escaped = match self.peek() {
                        Some(b'"') => '"',
                        Some(b'\\') => '\\',
                        Some(b'/') => '/',
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'n') => '\n',
                        Some(b'r') => '\r',
                        Some(b't') => '\t',
                        Some(b'u') => {
                            self.at += 1;
                            text.push(self.unicode()?);
                            continue;
                        }
                        _ => return Err(self.fault("an escape JSON does not have")),
                    };
                    self.at += 1;
                    text.push(escaped);
                }
                Some(_) => return Err(self.fault("a raw control character in a string")),
            }
        }
    }

    fn digits(&mut self) -> Result<(), String> {
        if !matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err(self.fault("a digit expected"));
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Json, String> {
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => self.at += 1,
            Some(b'1'..=b'9') => self.digits()?,
            _ => return Err(self.fault("a digit expected")),
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        Ok(Json::Other)
    }
}
