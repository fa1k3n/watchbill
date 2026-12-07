//! What the tests of the program `architecture` share: folders made for the test, the recorded exports, and the
//! hash of bytes, taken from `wb`'s own tests (#652) so that this package needs nothing of `wb`.

#![allow(dead_code)]

use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// A folder made for one test, removed when the test is over.
pub struct Folder {
    base: PathBuf,
    pub path: PathBuf,
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A folder of the given name in a folder of its own.
pub fn folder_named(name: impl AsRef<OsStr>) -> Folder {
    let base = std::env::temp_dir().join(format!(
        "wb-architecture-test-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::SeqCst)
    ));
    let path = base.join(name.as_ref());
    fs::create_dir_all(&path).expect("the folder could not be made");
    Folder { base, path }
}

/// The environment of the tests. A hook of git hands its children GIT_DIR and the like. With them, the `git init`
/// of a test would act on the repository the tests are run from, so they never reach a child.
pub fn env() -> Vec<(String, String)> {
    std::env::vars().filter(|(name, _)| !name.starts_with("GIT_")).collect()
}

pub fn put(folder: &Path, path: &str, text: &str) {
    let file = folder.join(path);
    fs::create_dir_all(file.parent().unwrap()).expect("the folder could not be made");
    fs::write(file, text).expect("the file could not be written");
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("the file could not be read")
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("the program wrote text that is not UTF-8")
}

pub fn code(run: &Output) -> Option<i32> {
    run.status.code()
}

/// A recorded export of LikeC4, in `tests/fixtures/`.
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// The SHA-256 of bytes as they are, in lower-case hex, as `wb` writes it.
pub fn hash_bytes(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{:02x}", byte))
        .collect()
}

/// The hash of the model of `watchbill` in `whole.json`, and in `description-changed.json`.
pub const WHOLE_HASH: &str = "7ec850f3722b2c4c2be77266084542543791647b97e3532e010117945848f20f";
/// The hash of the model of `watchbill` in `component-added.json`.
pub const ADDED_HASH: &str = "ab68e3ccf7427d130be762328e5b3446e0b6c26af22f08a1ec5ffd78b72348a3";
/// The hash of the model of `watchbill` in `single.json`.
pub const SINGLE_HASH: &str = "a8660ac5add29414854816ee97ac941082ed17d342924eeb40a81a995d364d84";
