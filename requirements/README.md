# Requirements

What `wb` and its package shall do, one row per behaviour. Watchbill is a tool a team has to argue confidence in, so each row is tied to the tests that show it.

## Where they are

One file per area, `requirements/<area>.md`, named after the area in lower case. Each file holds one table.

## Two levels

- **A story's rows** say what the story promises, as a team meets it. They are in `requirements/story.md`, area `STORY`, and are written with the story, as Draft, before any child is planned. Each names its story, as `Story: #<number>`. They are verified by the story's acceptance tests (Ver `R`).
- **A child's rows** say what one piece builds, as rows always have. Each names the story row it comes from, as `From: WB-STORY-<number>`. A row may come from more than one, and a row of `wb`'s own upkeep may come from none.
- **Rows are found as the work goes.** A story holds the rows that can be seen when it is written. A child adds the rows it finds when it is planned, each from a story row. A child that finds a story row wrong says so on the story, and the row is replaced (below).

## The form of an ID

`WB-<AREA>-<number>`, for example `WB-INIT-3`.

- `AREA` is two to eight capital letters, and names the command or the part: `INIT`, `CHECK`, `PKG`. A story's rows are `STORY`.
- The number starts at 1 within its area and has no leading zero.
- An ID is never used again and a row is never removed. A requirement that no longer applies is set to Deprecated and names the one that replaces it, if there is one.

As a pattern: `WB-[A-Z]{2,8}-[1-9][0-9]*`.

## The form of a row

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-XX-1 | `wb example` shall end with 2 when it is given an option it does not know. From: WB-STORY-0. Issue: #0. | T | Draft |

The row above is an example and no requirement.

- **Requirement:** one "shall" per row, about one thing that can be seen from outside: what a command prints, writes, refuses or ends with. A row that needs "and" between two behaviours is two rows.
- **Cases:** a requirement that says "the same as" or "any" names its cases, so that its tests reach each of them. A requirement about a message gives its words, or says that any words do.
- **From:** a child's row names the story rows it comes from, as `From: WB-STORY-<number>`, before its issue.
- **Issue:** a row names the issue that asked for it, as `Issue: #<number>`, at the end of its text. A story row names its story as `Story: #<number>`, which is also its issue.
- **Ver** is how the requirement is verified:

| Ver | Means |
|---|---|
| T | A test in `tests/` |
| R | An acceptance test in `acceptance/` (Robot Framework) |
| I | Inspection: someone reads the code or the document |
| A | Analysis: a written argument |
| D | Demonstration: it is shown working, by hand |

- **Status:**

| Status | Means | Set by |
|---|---|---|
| Draft | Written and its ID reserved, not built | The session that writes the issue |
| Implemented | Built, with its verification in place | The session that builds the piece |
| Verified | The verification has been looked at and holds | A person, and no one else |
| Deprecated | No longer applies | A person, or the session whose issue says so |

- **A story row** is Implemented when none of its acceptance tests is `ongoing` and every row from it is Implemented or Deprecated. It is set Verified by the person who closes the story, having checked that its goal holds.

## A change is a new row

- Where a behaviour changes, the old row is set Deprecated and names the new row, and the new row says the behaviour as it now is. The old row is not rewritten.
- A row is not amended with "Since #…" or "Replaced by …" in its text, beyond the one line that names its replacement. Its history is in git and in its issues.
- Rows amended before this rule are left as they are.

## Tests carry the ID

- The name of a test in `tests/` starts with the ID of the requirement it covers, with `_` for `-`: `test_WB_INIT_2_a_file_that_is_there_is_left_as_it_is`.
- An acceptance test carries the ID of the requirement it covers as a tag: `[Tags]    WB-STORY-3`.
- A test covers one requirement. A requirement may have several tests.
- A test that only names an ID does not cover it: the test has to fail when the requirement is not met.

## What has to hold

- Every row with Ver `T` and Status Implemented or Verified is named by at least one test in `tests/`.
- Every row with Ver `R` and Status Implemented or Verified is the tag of at least one acceptance test, and none of them is `ongoing`.
- Every test names a row that exists.
- Every `From:` names a story row that exists.
- A story row is Implemented only where every row from it is Implemented or Deprecated.
- A Draft row names an issue.
- A session never sets Verified, and never moves a row back from Verified.
