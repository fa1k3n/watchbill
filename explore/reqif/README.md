# `job.md` as StrictDoc

An exploration (#538, #539): one area file of `requirements/` written as SDoc, the format of StrictDoc, so that its rows can be exported and looked at. The Markdown stays what counts. `job.sdoc` is a copy, made by the script, and is not edited by hand.

## Running it

From the top of the repository:

    python3 explore/reqif/to_sdoc.py requirements/job.md > explore/reqif/job.sdoc

This is the command that made `job.sdoc`, from `requirements/job.md` at aa5e830. When `job.md` changes, `job.sdoc` is made again with it; until then the test `test_job_sdoc_is_what_the_script_makes_of_job_md_as_it_is` is red. The tests of this folder are not run by CI, so a change to `requirements/` is never held up by this exploration.

The script uses Python's standard library only. It ends with 0 when it wrote the SDoc, with 1 when a line or a row cannot go over (see below; the message names the row, or the line by its number) or the file cannot be read, and with 2 when it is not given one path.

## What the script refuses

Every line of the file goes over, or the script ends with 1 and writes nothing. It never drops a line, and never writes what StrictDoc 0.33.0 refuses to export. It refuses:

- a file with no `# ` title, text before the title, or no table;
- a table heading other than `| ID | Requirement | Ver | Status |`, or no rule under it;
- a table line that is not a row of four cells: a cell missing or one too many (a `|` in the Requirement cell is written `\|`), an ID not of the form `WB-<AREA>-<n>` with no leading zero, or no last `|`;
- text after the table;
- a Ver or a Status out of its list;
- an empty Requirement cell, a Requirement cell or a line of the opening paragraph that starts `<<<`, which ends a text in SDoc;
- an ID written twice, a relation of a row to itself, the same row named twice in one relation, and rows that replace or come from each other in a circle.

The tests:

    python3 -m unittest discover -s explore/reqif

The export, by hand:

    strictdoc export explore/reqif --output-dir /var/tmp/wb-539-html

The HTML of the document is `html/reqif/job.sdoc.html` under the output folder. Nothing of the export is kept in the repository.

## The page with the results of a run (#744)

With the results of one run of one revision, each row of Ver `T` or `R` is coloured by its tests, the Deprecated rows can be hidden, and a tree on the left leads to any row. The results are the output of `cargo test` and Robot Framework's `output.xml` of the acceptance tests, both of the same revision. The output of `cargo test` is the plain one, with a line `test <name> ... ok` for each test: not that of `cargo test -q`, which names no test, and not the CI's log as `gh run view --log` gives it, with a job, a step and a time before each line. From the top of the repository, with the results in `$RUN` and the page made in `$OUT`:

    SRC=$OUT/src; mkdir -p "$SRC"
    python3 explore/reqif/to_sdoc.py requirements/job.md --cargo "$RUN/cargo-test.txt" --robot "$RUN/output.xml" > "$SRC/job.sdoc"
    python3 explore/reqif/to_sdoc.py requirements/job.md --cargo "$RUN/cargo-test.txt" --robot "$RUN/output.xml" --stylesheet > "$SRC/results.css"
    printf '%s\n' 'from strictdoc.core.project_config import ProjectConfig' '' '' 'def create_config():' \
        '    return ProjectConfig(project_title="Watchbill", custom_css_path="results.css")' > "$SRC/strictdoc_config.py"
    (cd "$SRC" && strictdoc export . --config strictdoc_config.py --output-dir "$OUT")

The page is `$OUT/html/src/job.sdoc.html` (StrictDoc names the folder after the source folder). `--cargo` and `--robot` go together, and `--stylesheet` only with them; used wrongly, the script ends with 2. It ends with 1 where a results file cannot be read, where `output.xml` is not XML, where the cargo output names fewer tests than its `test result:` lines count, or has no such line (the message says to give the plain output), or where a Robot test carries a tag `WB-<AREA>-<n>` of the file's area that is no row of it, naming the tag and the test. Without the two flags, the SDoc is as above, and `job.sdoc` is made without results.

`custom_css_path` is relative to the folder of the config, so the config is written beside the stylesheet, outside the repository.

### Which tests verify a row

- A row of Ver `T`: the unit tests whose name carries its ID, `test_WB_JOB_12_…`, after a module path if any. `WB_JOB_1` is not `WB_JOB_12`. An `ignored` test verifies nothing. A `#[should_panic]` test, `test <name> - should panic ... ok`, verifies its row as any other.
- A row of Ver `R`: the Robot tests that carry its ID as a tag (`acceptance/README.md`) and not `ongoing`. A test that was skipped or not run verifies nothing, but is named in `TESTS` as `skipped` or `not run`; where it is the only one, the row is red with it, not with "no test".
- A unit test of an `R` row, and a Robot test of a `T` row, verify nothing. Rows of Ver `I`, `A` and `D` are verified by a person, and get no result and no colour.
- A Robot tag of another area (`WB-STORY-3`) is left aside, since a Robot test covers rows of many areas.

### The fields

| Field | What it holds |
|---|---|
| `TITLE` | the row's ID, so that StrictDoc's tree lists the row; declared right after `UID`, as StrictDoc asks |
| `RESULT` | one of `pass`, `fail`, `not implemented`, `deprecated`, for a row of Ver `T` or `R` |
| `TESTS` | a Markdown list, one item to a test: `<name> (<file>): pass` or `FAIL` for a unit test, the file its test binary was built from (a name can be in two binaries); `<name>: pass`, `FAIL`, `skipped` or `not run` for a Robot test; `no test` where none does |

A `[TEXT]` node before the rows holds the filter: a checkbox, "Hide the Deprecated rows".

### The colours

`RESULT` is the first of these that holds:

| `RESULT` | Colour | When |
|---|---|---|
| `deprecated` | grey | the row's Status is Deprecated, whatever its tests |
| `not implemented` | yellow | Draft, or its only tests are `ongoing` |
| `fail` | red | a test that verifies it failed, or none verifies it (Implemented or Verified: "no test", the owner, 2026-12-10) |
| `pass` | green | every test that verifies it passed |

The colour is a bar at the left of the row, and at the left of its entry in the tree.

### What StrictDoc allows, and what it does not

StrictDoc 0.33.0 renders the page as it is; only a stylesheet is added, through its own option `custom_css_path`, which it copies as `_static/custom.css` and links from every page. No script, no template of our own, and nothing changed in its HTML after the export (open point 3 of #744).

- **Colour.** StrictDoc's HTML carries `data-status` from the field `STATUS`, and nothing of any other field: `RESULT` is shown as text, which a stylesheet cannot select. So the stylesheet is made from the results, one rule a row by its UID: `sdoc-node:has(> sdoc-anchor[data-uid="WB-JOB-12"])` for the row and `#toc li:has(> a[href="#WB-JOB-12"])` for its entry in the tree. It is made again for each run, with the SDoc.
- **Filter.** `--filter-nodes` and `--view` choose at the export, not on a click. The checkbox is raw HTML in a Markdown `[TEXT]` node, which StrictDoc keeps; `body:has(#hide-deprecated:checked)` hides each Deprecated row and its entry in the tree. The filter goes by Status, so a Deprecated row of Ver `I`, `A` or `D` is hidden too.
- **Tree.** StrictDoc's own table of contents, collapsible, lists only nodes with a `TITLE`, so each row's title is its ID, and the ID shows twice on the row. The stylesheet moves the tree to the left (`grid-area: bar_left`) and gives each row's anchor a `scroll-margin-top`, so that a click brings the row near the middle of the screen. The rule is `sdoc-node > sdoc-anchor[data-uid]`: StrictDoc's own `sdoc-node > sdoc-anchor` sets it to `unset`, and a less specific rule loses. StrictDoc 0.33.0 writes the tree's place, `right`, fixed in its template (`base.jinja.html`), so its resizable bar still holds `data-position="right"`: the drag handle is on the tree's left edge, against the project tree, and dragging it to the right makes the tree narrower. The tree is under the document's title, "The plan and its jobs", not a group of its own.
- **Templates.** 0.33.0 has no option for a template of our own; a custom `Format` in `strictdoc_config.py` is its internal API, and was not used.
- **Browsers.** The rules use `:has()`, which current Firefox and Chromium have. A browser without it shows neither the colours nor the filter.

## StrictDoc

StrictDoc 0.33.0, from pip into a venv of its own, apart from the system's Python. Its pin `tree-sitter==0.25.2` has no wheel for Python 3.15 and does not build without `Python.h`, so `tree-sitter` 0.27.0 was installed in its place. StrictDoc uses tree-sitter only to read source files, which this export does not do.

## Which part of a row goes where

| Row | SDoc |
|---|---|
| The `#` heading | `TITLE` of the `[DOCUMENT]` |
| The paragraph under the heading | a `[TEXT]` node before the rows |
| ID | `UID` |
| Requirement | `STATEMENT`, the cell as it is, `Issue:` sentence included, always in the `>>>` … `<<<` form |
| Ver | `VER`, a single choice of T, I, A, D, R |
| Status | `STATUS`, a single choice of Draft, Implemented, Verified, Deprecated |
| The numbers of the `Issue:` sentence | `ISSUE`, as `#234, #655` |
| `From: WB-…` | a relation of type `Parent` to that row |
| The sentence that starts "Replaced by" | a relation of type `Child`, role `Replaces`, to each row it names |

The document's markup is `Markdown` (`OPTIONS: MARKUP: Markdown`), the markup the statements are written in. Under StrictDoc's default, RST, backticks, `*` and `|` would mean something else.

## Why `Child` for Replaces

The relation is written on the old row, to the row that replaces it. As `Child`, the old row comes first and the new row comes from it, in the order the rows were written. Seen from the new row, it is a `Parent` relation of role `Replaces`: the new row replaces the old one. `Parent` without a role stays for `From:`, the row a row comes from. The grammar gives the role a reverse, `Replaced by`, so each end of the link says what it is: the old row shows the new one as `(Replaces)`, and the new row shows the old one as `(Replaced by)`.

## What the export shows

`strictdoc export` of `explore/reqif/` ends with 0, with no warning. In `html/reqif/job.sdoc.html`:

- `data-testid="node-requirement"` is there 128 times: the 127 rows, and the `[TEXT]` node (`requirement-style-plain`, once). `requirement-style-narrative` is there 127 times, and 127 distinct `WB-JOB-<n>`.
- 16 links of class `requirement__link-child` with the tag `(Replaces)`, and 16 of class `requirement__link-parent` with the tag `(Replaced by)`: the 16 Replaces relations, from each end.

## What did not fit

- **A relation goes only to a row of the same file.** StrictDoc refuses the export where a relation names a UID no document holds, and other areas are not in this piece. A target in another file stays in the statement and gives no relation.
  - WB-JOB-36 is replaced by WB-TASK-76 and WB-TASK-78, and WB-JOB-43 by WB-TASK-76 and WB-TASK-77, rows of `task.md`.
  - Seven rows, WB-JOB-91 to WB-JOB-97, say `From: WB-STORY-3`, a row of `story.md`. So `job.sdoc` has no `Parent` relation.
- **A lowercase "replaced by"** replaces a part of a row that still holds, not the row. In WB-JOB-3, WB-JOB-24 and WB-JOB-26 it gives no relation, nor does "WB-JOB-287 replaces it". Only a sentence that starts "Replaced by" gives one.
- **The link in the opening paragraph**, `[docs/revision.md](../docs/revision.md)`, is relative to `requirements/`, and does not lead anywhere from the HTML.
- **Markdown in the statements.** No statement of `job.md` has `<`, `*`, `_`, `\`, `[` or `]` outside a code span, so the Markdown markup shows each as it is written. A later area file with such a character outside backticks may show differently.
