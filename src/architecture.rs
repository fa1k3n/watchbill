//! `wb check --architecture <base> <head>` (#579): the difference between two models of the architecture, as LikeC4
//! exports them (`likec4 export json --skip-layout`), and the signed approval of the head's model in
//! `docs/architecture/APPROVED`.
//!
//! Only the model of the project `watchbill` counts. Of it, only what the issue counts is kept, as the lines of a
//! canonical form: an element by its id and kind; a relationship by its two ends, each with its project, and its kind;
//! and of a contract its title, technology and metadata as well. A description, a title of anything but a contract,
//! a view, the layout and the order of the export make no difference. Each field of a line is written as a JSON string,
//! and the lines are sorted, so that two exports of one model give one form, and one hash.
//!
//! The skeleton of the tests (#579, phase 1): the code fills it.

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
        let _ = &self.lines;
        unimplemented!("#579: the canonical form of a model")
    }

    /// The SHA-256 of the canonical form, as 64 lowercase hexadecimal digits.
    pub fn hash(&self) -> String {
        unimplemented!("#579: the hash of a model")
    }
}

/// The model of `project` in an export of LikeC4: one model, or a list of them, one for each project. `Err` names
/// what is wrong: the text is not strict JSON, is nested deeper than `DEPTH`, holds no model of `project` or two, or
/// a model lacks a field that counts.
pub fn model_of(export: &str, project: &str) -> Result<Model, String> {
    let _ = (export, project);
    unimplemented!("#579: the model of a project in an export")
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

/// The difference from `base` to `head`, line by line, a line that is there twice counted twice.
pub fn difference(base: &Model, head: &Model) -> Difference {
    let _ = (base, head);
    unimplemented!("#579: the difference of two models")
}
