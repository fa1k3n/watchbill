//! The view (#126): a session of the tester, the coder, the reviewer or the fixer of an issue with an accepted file
//! sees only the paths its plan's file lists for it, and the program keeps that limit, not the prompt.
//!
//! - **The view** is a new git repository, made by `wb` from the trusted side: the paths of `changes` and of the
//!   role's `reads`, as they are on the plan's branch, or on the default branch before it is there, whatever is
//!   checked out (#299), in one commit, with no remote and no history.
//! - **The sandbox** is bubblewrap: the view at the path of the checkout, writable; the system read-only; `/tmp`
//!   and `/run` of its own; the home folder empty but for the runner's `binds`; the folder of the organisation's
//!   file covered. A network of its own, with a way out to the runner's `reach` alone, through `wb`'s proxy (#195).
//! - **What comes back**: each commit of the view, in order, put on the plan's branch when it keeps to
//!   `changes`, and refused, with every commit after it, when it does not. `wb` pushes nothing: `wb start <role>` says
//!   the command that pushes, and a person runs it (#145).
//! - **Every other session** (#202): the planner, and a role with no plan's file, run in a view of every file
//!   of that commit, made the same way. The planner's is writable but for `.watchbill/` other than `.watchbill/plans/`
//!   (#295), and only its plan's file comes back; that of a role with no plan's file is writable but for
//!   `.watchbill/`, and what comes back keeps out of `.watchbill/` and `build_files`.
//!
//! Once the session has run, what is in the view is the session's. `wb` never runs git with the view's own
//! settings, which would run a command the session wrote there outside the sandbox: it reads the view's objects
//! from a repository of its own, through `alternates`, and reads the view's `HEAD` from its files.

mod back;
mod commits;
mod git;
mod judge;
mod make;
mod paths;
mod run;
mod sandbox;
mod shared;
mod vet;

pub use back::{
    in_repository, objects_readable, take_back, take_back_later, take_back_later_of, tidy, work_left, Back, Left, Verb,
    Vet, BRING_IN, TAKE_BACK,
};
pub use judge::{by_folder, facts, judge, Facts, Folder, Verdict};
pub(crate) use make::remove;
pub use make::{
    branch_of, checked_out_elsewhere, discard, make, make_onto, make_whole_onto, source_of, Size, Source, View,
};
pub use paths::{hash, list, local_changes, local_changes_whole, local_message, paths, Kind, Local};
pub use run::{
    last_change, new_session, run, run_in, run_out, run_reaching, run_saying, run_watched, works, LastChange,
};
pub use sandbox::{
    arguments, arguments_in, arguments_out, arguments_reaching, without_logins, Layout, Plan, BROUGHT, BROUGHT_FOLDER,
    CHANGE_COMMENT, DESCRIPTION, LOGINS, NEEDS_PERSON, OUT_FOLDER, QUESTIONS, SYSTEM,
};
pub(crate) use shared::{is_object, short, small_file};
pub use vet::{covered, refused_by_git, Allowed, Covered, Freeze};

/// bubblewrap, at the path the distribution's package puts it. It is fixed in `wb`, as the organisation's file
/// is: it is not looked for on the `PATH`, so that nothing put there stands in for it.
pub const BWRAP: &str = "/usr/bin/bwrap";
