//! What the tests of the program `complexity` share: folders made for the test, the program run as a process, and the
//! paths of this repository.

#![allow(dead_code)]

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The files the number of the status derivation is counted over, from the root of the repository.
pub const TARGETS: [&str; 2] = ["src/status.rs", "src/status/json_form.rs"];

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// A folder made for one test, removed when the test is over.
pub struct Folder {
    pub path: PathBuf,
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn folder() -> Folder {
    let path = std::env::temp_dir().join(format!(
        "wb-complexity-test-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&path).expect("the folder could not be made");
    Folder { path }
}

pub fn put(folder: &Path, path: &str, text: impl AsRef<[u8]>) -> PathBuf {
    let file = folder.join(path);
    fs::create_dir_all(file.parent().unwrap()).expect("the folder could not be made");
    fs::write(&file, text).expect("the file could not be written");
    file
}

/// The root of this repository.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A file of this repository, or a plain failure where it is not there.
pub fn of_the_repository(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|why| panic!("{} cannot be read: {}", path, why))
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("the program wrote text that is not UTF-8")
}

pub fn code(run: &Output) -> Option<i32> {
    run.status.code()
}

/// Both streams, for a failure's message.
pub fn said(run: &Output) -> String {
    format!("stdout:\n{}\nstderr:\n{}", text(&run.stdout), text(&run.stderr))
}

/// The program `complexity` with `args`, run in `dir`.
pub fn complexity_in<S: AsRef<OsStr>>(dir: &Path, args: &[S]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_complexity"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .expect("complexity could not be started")
}

/// Holds the program to the whole of its answer for one file of `rust`: the number, a line feed, and status 0.
#[track_caller]
pub fn assert_count(rust: &str, expected: u32) {
    let folder = folder();
    put(&folder.path, "lib.rs", rust);
    let run = complexity_in(&folder.path, &["lib.rs"]);
    assert_eq!(code(&run), Some(0), "{}\nof:\n{}", said(&run), rust);
    assert_eq!(text(&run.stdout), format!("{}\n", expected), "of:\n{}", rust);
}
