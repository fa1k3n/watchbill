# `job.md` as StrictDoc

An exploration (#538, #539): one area file of `requirements/` written as SDoc, the format of StrictDoc, so that its rows can be exported and looked at. The Markdown stays what counts. `job.sdoc` is a copy, made by the script, and is not edited by hand.

## Running it

From the top of the repository:

    python3 explore/reqif/to_sdoc.py requirements/job.md > explore/reqif/job.sdoc

This is the command that made `job.sdoc`. The script uses Python's standard library only. It ends with 0 when it wrote the SDoc, with 1 when a row's Ver or Status is not in its list (the message names the row) or the file cannot be read, and with 2 when it is not given one path.

The tests:

    python3 -m unittest discover -s explore/reqif

The export, by hand:

    strictdoc export explore/reqif --output-dir /var/tmp/wb-539-html

The HTML of the document is `html/reqif/job.sdoc.html` under the output folder. Nothing of the export is kept in the repository.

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
