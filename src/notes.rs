//! The notes ref of `wb` before #680 (#237): `refs/notes/watchbill`.
//!
//! A `wb` before #680 wrote a note on each commit it took back from a view, naming the session's stamp, and pushed the
//! ref. Since #680 the signed end of a session names the commits taken back (`ends`), and `wb` writes no note and pushes
//! none (WB-BUILD-374); no command says what a note names. The ref is still named where a repository may hold it from
//! before: the fetch line `wb init` and `wb upgrade` add (WB-VIEW-38), and what `wb status` watches. Since #657 nothing
//! reads a note: what a plan left behind is no longer named by `wb status <plan>`. Nothing counts from a note.

/// The notes ref.
pub const REF: &str = "refs/notes/watchbill";
