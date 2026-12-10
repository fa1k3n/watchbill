"""The tests of to_sdoc (#539): python3 -m unittest discover -s explore/reqif

The interface they expect of explore/reqif/to_sdoc.py, Python's standard
library only:

- convert(text) -> str: the text of one area file of requirements/ (a table
  | ID | Requirement | Ver | Status |) in, its SDoc out. One [REQUIREMENT]
  block per row, in the order of the file, with the fields UID, STATEMENT,
  VER, STATUS and ISSUE. STATEMENT is the Requirement cell as it is (the
  one-line form or the >>> ... <<< form). ISSUE holds the numbers of the
  row's "Issue:" sentence, and no other number.
- Relations, under RELATIONS:, each a "- TYPE:" line with "VALUE:" and,
  where it has one, "ROLE:" lines under it:
  - the sentence that starts "Replaced by" (capital R) gives one relation
    of ROLE Replaces to each row it names; the TYPE is the coder's choice;
  - "From: WB-..." gives a relation of TYPE Parent to the row it names;
  - a relation is written only where its target is a row of the same file;
    a lowercase "replaced by" gives none.
- convert raises to_sdoc.RowError, whose text names the row, where Ver is not
  one of T, I, A, D, R or Status not one of Draft, Implemented, Verified,
  Deprecated.
- convert raises RowError, rather than drop a line or write what StrictDoc
  refuses (#740, f1 and f2), for: a file with no "# " title, text before the
  title, no table, a table heading other than | ID | Requirement | Ver |
  Status |, a table line that is not a row of those four cells (a cell
  missing or one too many, an ID that is not WB-<AREA>-<n>, no last "|"),
  text after the table, an empty Requirement cell, a statement or a line of
  the opening paragraph that starts "<<<", an ID written twice, a relation
  of a row to itself, the same relation twice in a row, and rows that
  replace each other round in a circle. Its text names the row, or the line
  by its number.
- main(argv) -> int: argv is the arguments after the program's name, one path
  to an area file. It writes the SDoc to standard output and returns 0; on a
  RowError, or where the file cannot be read, it writes the message on
  standard error and returns 1; used wrongly
  (no path, or more than one) it writes its usage on standard error and
  returns 2. Run as a process, `python3 to_sdoc.py ...` ends with what main
  returns.

The results of a run (#744), with the owner's comment of 2026-12-10 (an
Implemented row with no test that verifies it is red, and the page says why)
and the choice of open point 3 (StrictDoc's own page, with a stylesheet made
from the results, given to StrictDoc as its custom_css_path):

- convert(text, cargo=None, robot=None) -> str: cargo is the text of a
  `cargo test` run (its lines `test <name> ... ok` / `FAILED` / `ignored`),
  robot the text of Robot Framework's output.xml (Robot 7: each <test> holds
  its <tag> elements and, as a direct child, its <status status=
  "PASS|FAIL|SKIP">; the <status> of a keyword inside it is not the test's).
  Without them (both None) the SDoc is as in #539. With them:
  - every row has TITLE: <its UID>, so that StrictDoc's tree (its TOC) lists
    it; the grammar of REQUIREMENT declares UID, then TITLE, and RESULT and
    TESTS among its fields; each block writes its fields in the grammar's
    order, as StrictDoc asks;
  - a row of Ver T is verified by the unit tests whose name carries its ID
    (`test_WB_X_1_...`, after an optional module path `a::b::`; WB_X_1 is not
    WB_X_10); a row of Ver R by the Robot tests that carry its ID as a tag
    and do not carry the tag `ongoing`. An `ignored` unit test, a skipped
    Robot test, a Robot test of a T row and a unit test of an R row verify
    nothing;
  - RESULT, for a row of Ver T or R, the first that holds:
    `deprecated` where its Status is Deprecated, whatever its tests;
    `not implemented` where it is Draft, or where its only tests are
      `ongoing`;
    `fail` where a test that verifies it failed, or where no test verifies
      it (Implemented or Verified);
    `pass` where every test that verifies it passed.
    A row of Ver I, A or D gets no RESULT and no TESTS field: it is not
    coloured (the narrowest value: none).
  - TESTS names each test that verifies the row, by its name, one to a line;
    the line of a test that failed holds "fail" (any case). Where a row is
    `fail` for want of a test, TESTS holds "no test".
  - a Robot test that carries a tag WB-<AREA>-<n> of the file's own area (the
    AREA of its rows) that is no row of the file: convert raises RowError
    naming the tag and the test. A tag of another area (WB-STORY-3) is left
    aside. Text that is not XML also raises RowError.
  - a [TEXT] node holds the filter, an HTML checkbox with
    id="hide-deprecated".
- stylesheet(text, cargo, robot) -> str: the CSS that StrictDoc links through
  its custom_css_path. Plain rules, `selector { declarations }`, none inside
  an @-rule:
  - COLOURS: a dict of the four RESULT values to four distinct CSS colours.
    Each row with a RESULT has rules that name it by its UID in quotes
    ("WB-X-1" or "#WB-X-1", as in sdoc-anchor[data-uid="WB-X-1"] and
    #toc li:has(> a[href="#WB-X-1"])), whose selectors hold both `sdoc-node`
    (the row) and `#toc` (its entry in the tree), and whose declarations hold
    COLOURS[its RESULT] and no other of the four. No rule with a colour names
    a row without a RESULT.
  - The filter: every rule with `display: none` has `#hide-deprecated:checked`
    in its selector. The rows such rules name are the Deprecated rows, of
    every Ver, and for each, their selectors hold `sdoc-node` and `#toc`.
  - The tree on the left: a rule of `.layout_toc` with `grid-area: bar_left`.
    A row brought to the middle: a `scroll-margin` declaration.
- main(argv): `<area-file> [--cargo <file> --robot <output.xml>
  [--stylesheet]]`. With --cargo and --robot it writes convert(text, cargo,
  robot); with --stylesheet as well, stylesheet(...) in its place. It returns
  0 written; 1 on a RowError or a file that cannot be read, its message on
  standard error and nothing on standard output; 2 used wrongly: --cargo
  without --robot or the other way, --stylesheet without them, a flag
  without its value, a flag it does not know.
- With StrictDoc (the command in $STRICTDOC, or `strictdoc` on the PATH; the
  test is skipped without it), the SDoc and the stylesheet export with 0, the
  stylesheet arrives as _static/custom.css, and the tree lists every row.

The answer to the first review of #747:

- f1: the `scroll-margin` rule names `sdoc-node > sdoc-anchor`, with a
  specificity above that selector's, which StrictDoc's element.css uses to
  set it to `unset`; on StrictDoc's page, each row's sdoc-anchor is a direct
  child of its sdoc-node.
- f2: a `#[should_panic]` test, `test <name> - should panic ... ok` or
  `FAILED`, verifies its row as any other.
- f3: a cargo text whose `test result:` lines count more tests than the lines
  `test <name> ... <outcome>` it holds (`cargo test -q`, the CI's log with a
  time before each line), or with no `test result:` line, raises RowError;
  for -q, its text names `-q`.
- f4: each line of TESTS is a Markdown list item, `- ...`; on the page, each
  test is an <li>.
- f5: a Robot test, not ongoing, that was skipped or not run verifies
  nothing, but is named in TESTS with "skipped" or "not run", in place of
  "no test".
- f6: each line of a unit test names the file of its test binary, from the
  `Running <file> (...)` line above it.
"""

import contextlib
import html.parser
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

import to_sdoc

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "to_sdoc.py")
JOB_MD = os.path.join(HERE, "..", "..", "requirements", "job.md")
JOB_SDOC = os.path.join(HERE, "job.sdoc")

HEAD = "# X\n\nAn area made up for the tests.\n\n| ID | Requirement | Ver | Status |\n|---|---|---|---|\n"


def table(*rows):
    return HEAD + "".join(f"| {uid} | {text} | {ver} | {status} |\n" for uid, text, ver, status in rows)


THREE = table(
    ("WB-X-1", "`wb x` shall end with 0. Issue: #1.", "T", "Implemented"),
    ("WB-X-3", "`wb x -n` shall write nothing. Issue: #2.", "T", "Draft"),
    ("WB-X-2", "`wb x -q` shall print nothing. Issue: #3.", "I", "Verified"),
)


def blocks(sdoc):
    """Each [REQUIREMENT] block of the SDoc, as a dict: uid, statement, issue, relations."""
    found = []
    for part in sdoc.split("[REQUIREMENT]")[1:]:
        part = part.split("[/", 1)[0]
        block = {"relations": []}
        uid = re.search(r"^UID: (.*)$", part, re.M)
        block["uid"] = uid.group(1).strip() if uid else None
        multi = re.search(r"^STATEMENT: >>>\n(.*?)\n<<<", part, re.M | re.S)
        single = re.search(r"^STATEMENT: (.*)$", part, re.M)
        block["statement"] = multi.group(1) if multi else (single.group(1).strip() if single else None)
        issue = re.search(r"^ISSUE: (.*)$", part, re.M)
        block["issue"] = [int(n) for n in re.findall(r"\d+", issue.group(1))] if issue else []
        relation = None
        for line in part.splitlines():
            m = re.match(r"^- TYPE: (.*)$", line)
            if m:
                relation = {"type": m.group(1).strip()}
                block["relations"].append(relation)
                continue
            m = re.match(r"^  (VALUE|ROLE): (.*)$", line)
            if m and relation is not None:
                relation[m.group(1).lower()] = m.group(2).strip()
            elif not line.startswith("  "):
                relation = None
        found.append(block)
    return found


def block(sdoc, uid):
    return next(b for b in blocks(sdoc) if b["uid"] == uid)


def run_main(argv):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = to_sdoc.main(argv)
    return status, out.getvalue(), err.getvalue()


class AreaFile(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, text):
        path = os.path.join(self.dir.name, "x.md")
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path


class Rows(unittest.TestCase):
    def test_three_rows_give_three_requirements_with_the_same_ids_in_the_same_order(self):
        sdoc = to_sdoc.convert(THREE)
        self.assertEqual(sdoc.count("[REQUIREMENT]"), 3)
        self.assertEqual([b["uid"] for b in blocks(sdoc)], ["WB-X-1", "WB-X-3", "WB-X-2"])

    def test_the_statement_is_the_requirement_cell_as_it_is(self):
        text = "`wb x` shall say `a: b` (#7), as WB-X-2 does. Issue: #3, #4."
        sdoc = to_sdoc.convert(table(("WB-X-1", text, "T", "Implemented"), ("WB-X-2", "Two. Issue: #5.", "T", "Draft")))
        self.assertEqual(block(sdoc, "WB-X-1")["statement"], text)

    def test_issue_holds_the_numbers_of_the_issue_sentence_and_no_other(self):
        text = "`wb x` shall say `a: b` (#7). Issue: #3, #4."
        sdoc = to_sdoc.convert(table(("WB-X-1", text, "T", "Implemented")))
        self.assertEqual(block(sdoc, "WB-X-1")["issue"], [3, 4])

    def test_ver_and_status_go_over_as_they_are(self):
        sdoc = to_sdoc.convert(THREE)
        part = sdoc.split("[REQUIREMENT]")[3]
        self.assertRegex(part, r"(?m)^VER: I$")
        self.assertRegex(part, r"(?m)^STATUS: Verified$")


class Relations(unittest.TestCase):
    def test_a_deprecated_row_replaced_by_two_rows_gives_two_replaces_relations(self):
        sdoc = to_sdoc.convert(
            table(
                ("WB-X-4", "`wb x` shall end with 1. Replaced by WB-X-5 and WB-X-6: it ends with 2 (#9). Issue: #8, #9.", "T", "Deprecated"),
                ("WB-X-5", "`wb x` shall end with 2. Issue: #9.", "T", "Implemented"),
                ("WB-X-6", "`wb x` shall say why. Issue: #9.", "T", "Implemented"),
            )
        )
        relations = block(sdoc, "WB-X-4")["relations"]
        self.assertEqual(sorted(r.get("value") for r in relations), ["WB-X-5", "WB-X-6"])
        self.assertEqual([r.get("role") for r in relations], ["Replaces", "Replaces"])
        self.assertEqual(block(sdoc, "WB-X-5")["relations"], [])

    def test_a_replacement_that_is_not_a_row_of_the_file_gives_no_relation_and_the_text_stays(self):
        text = "`wb x` shall end with 1. Replaced by WB-TASK-76: `wb y` does it (#9). Issue: #8, #9."
        sdoc = to_sdoc.convert(table(("WB-X-4", text, "T", "Deprecated")))
        self.assertEqual(block(sdoc, "WB-X-4")["relations"], [])
        self.assertEqual(block(sdoc, "WB-X-4")["statement"], text)

    def test_a_from_to_a_row_that_is_not_of_the_file_gives_no_relation_and_the_text_stays(self):
        text = "`wb x` shall end with 0. From: WB-STORY-3. Issue: #1."
        sdoc = to_sdoc.convert(table(("WB-X-1", text, "T", "Draft")))
        self.assertEqual(block(sdoc, "WB-X-1")["relations"], [])
        self.assertEqual(block(sdoc, "WB-X-1")["statement"], text)

    def test_a_from_to_a_row_of_the_file_gives_a_parent_relation_to_it(self):
        sdoc = to_sdoc.convert(
            table(
                ("WB-X-1", "`wb x` shall be there. Issue: #1.", "R", "Draft"),
                ("WB-X-2", "`wb x` shall end with 0. From: WB-X-1. Issue: #2.", "T", "Draft"),
            )
        )
        relations = block(sdoc, "WB-X-2")["relations"]
        self.assertEqual(len(relations), 1)
        self.assertEqual(relations[0]["type"], "Parent")
        self.assertEqual(relations[0].get("value"), "WB-X-1")
        self.assertEqual(block(sdoc, "WB-X-1")["relations"], [])

    def test_a_lowercase_replaced_by_in_an_implemented_row_gives_no_relation(self):
        sdoc = to_sdoc.convert(
            table(
                ("WB-X-1", "`wb x` shall end with 0; its message is replaced by WB-X-2 (#4), and WB-X-2 replaces it. Issue: #1, #4.", "T", "Implemented"),
                ("WB-X-2", "`wb x` shall say done. Issue: #4.", "T", "Implemented"),
            )
        )
        self.assertEqual(block(sdoc, "WB-X-1")["relations"], [])


class Refusals(AreaFile):
    def test_a_ver_not_in_its_enumeration_ends_with_1_and_names_the_row(self):
        path = self.write(table(("WB-X-1", "One. Issue: #1.", "T", "Draft"), ("WB-X-2", "Two. Issue: #1.", "Q", "Draft")))
        status, _, err = run_main([path])
        self.assertEqual(status, 1)
        self.assertIn("WB-X-2", err)
        with self.assertRaises(to_sdoc.RowError) as caught:
            to_sdoc.convert(open(path, encoding="utf-8").read())
        self.assertIn("WB-X-2", str(caught.exception))

    def test_a_status_not_in_its_enumeration_ends_with_1_and_names_the_row(self):
        path = self.write(table(("WB-X-1", "One. Issue: #1.", "T", "Done"), ("WB-X-2", "Two. Issue: #1.", "T", "Draft")))
        status, _, err = run_main([path])
        self.assertEqual(status, 1)
        self.assertIn("WB-X-1", err)
        with self.assertRaises(to_sdoc.RowError) as caught:
            to_sdoc.convert(open(path, encoding="utf-8").read())
        self.assertIn("WB-X-1", str(caught.exception))

    def test_a_value_not_in_its_enumeration_ends_with_1_as_a_process(self):
        path = self.write(table(("WB-X-1", "One. Issue: #1.", "X", "Draft")))
        done = subprocess.run([sys.executable, SCRIPT, path], capture_output=True, text=True)
        self.assertEqual(done.returncode, 1)
        self.assertIn("WB-X-1", done.stderr)

    def test_main_writes_the_sdoc_to_standard_output_and_returns_0(self):
        path = self.write(THREE)
        status, out, _ = run_main([path])
        self.assertEqual(status, 0)
        self.assertEqual(out.rstrip("\n"), to_sdoc.convert(THREE).rstrip("\n"))


class Refused(AreaFile):
    def assertRefused(self, text, *needles):
        with self.assertRaises(to_sdoc.RowError) as caught:
            to_sdoc.convert(text)
        for needle in needles:
            self.assertIn(needle, str(caught.exception))
        status, out, err = run_main([self.write(text)])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        for needle in needles:
            self.assertIn(needle, err)


class Lines(Refused):
    """Every line of the area file goes over, or the script ends with 1 (#740, f1)."""

    def test_a_row_with_a_cell_missing_ends_with_1_and_names_its_line(self):
        self.assertRefused(HEAD + "| WB-X-1 | One. | T | Draft |\n| WB-X-2 | Two. | T |\n", "line 8", "WB-X-2")

    def test_a_row_with_a_cell_too_many_ends_with_1(self):
        self.assertRefused(HEAD + "| WB-X-1 | One. | two | T | Draft |\n", "line 7", "WB-X-1")

    def test_an_id_with_a_leading_zero_ends_with_1(self):
        self.assertRefused(HEAD + "| WB-X-01 | One. | T | Draft |\n", "line 7", "WB-X-01")

    def test_a_row_without_its_last_bar_ends_with_1(self):
        self.assertRefused(HEAD + "| WB-X-1 | One. | T | Draft\n", "line 7", "WB-X-1")

    def test_text_after_the_table_ends_with_1(self):
        self.assertRefused(THREE + "\nA note under the table.\n", "line 11")

    def test_a_file_without_a_title_ends_with_1(self):
        self.assertRefused(HEAD.replace("# X\n", "") + "| WB-X-1 | One. | T | Draft |\n", "title")

    def test_text_before_the_title_ends_with_1(self):
        self.assertRefused("A line first.\n" + THREE, "line 1")

    def test_a_file_without_a_table_ends_with_1(self):
        self.assertRefused("# X\n\nAn area with no rows.\n", "table")

    def test_a_table_with_another_heading_ends_with_1(self):
        self.assertRefused(THREE.replace("| Ver |", "| Kind |"), "line 5")

    def test_an_escaped_bar_in_a_statement_stays_as_it_is(self):
        text = "`wb x a\\|b` shall end with 0. Issue: #1."
        sdoc = to_sdoc.convert(table(("WB-X-1", text, "T", "Draft")))
        self.assertEqual(block(sdoc, "WB-X-1")["statement"], text)


class WhatStrictDocRefuses(Refused):
    """What StrictDoc 0.33.0 refuses to export ends the script with 1 (#740, f2)."""

    def test_an_empty_requirement_cell_ends_with_1(self):
        self.assertRefused(table(("WB-X-1", "One.", "T", "Draft"), ("WB-X-2", "", "T", "Draft")), "WB-X-2")

    def test_a_statement_that_starts_with_the_end_of_a_text_ends_with_1(self):
        self.assertRefused(table(("WB-X-1", "<<< shall end with 0.", "T", "Draft")), "WB-X-1", "<<<")

    def test_a_line_of_the_opening_paragraph_that_starts_with_the_end_of_a_text_ends_with_1(self):
        self.assertRefused(THREE.replace("An area made up for the tests.\n", "An area made up\n<<< for the tests.\n"), "line 4", "<<<")

    def test_an_id_written_twice_ends_with_1(self):
        self.assertRefused(table(("WB-X-1", "One.", "T", "Draft"), ("WB-X-1", "Two.", "T", "Draft")), "WB-X-1", "line 8")

    def test_a_row_replaced_by_itself_ends_with_1(self):
        self.assertRefused(table(("WB-X-1", "One. Replaced by WB-X-1.", "T", "Deprecated")), "WB-X-1")

    def test_a_row_from_itself_ends_with_1(self):
        self.assertRefused(table(("WB-X-1", "One. From: WB-X-1.", "T", "Draft")), "WB-X-1")

    def test_a_row_that_names_its_replacement_twice_ends_with_1(self):
        self.assertRefused(
            table(("WB-X-1", "One. Replaced by WB-X-2 and WB-X-2.", "T", "Deprecated"), ("WB-X-2", "Two.", "T", "Draft")),
            "WB-X-1",
            "WB-X-2",
        )

    def test_two_rows_that_replace_each_other_end_with_1(self):
        self.assertRefused(
            table(
                ("WB-X-1", "One. Replaced by WB-X-2.", "T", "Deprecated"),
                ("WB-X-2", "Two. Replaced by WB-X-1.", "T", "Deprecated"),
            ),
            "WB-X-1",
            "WB-X-2",
        )

    def test_a_row_replaced_by_one_it_comes_from_still_goes_over(self):
        sdoc = to_sdoc.convert(
            table(
                ("WB-X-1", "One. Replaced by WB-X-2.", "T", "Deprecated"),
                ("WB-X-2", "Two. From: WB-X-1.", "T", "Draft"),
            )
        )
        self.assertEqual(len(blocks(sdoc)), 2)


class WrongUse(unittest.TestCase):
    def test_no_argument_returns_2(self):
        status, out, err = run_main([])
        self.assertEqual(status, 2)
        self.assertEqual(out, "")
        self.assertNotEqual(err, "")

    def test_no_argument_ends_with_2_as_a_process(self):
        done = subprocess.run([sys.executable, SCRIPT], capture_output=True, text=True)
        self.assertEqual(done.returncode, 2)


class Unreadable(AreaFile):
    def test_a_file_that_cannot_be_read_ends_with_1_and_names_it(self):
        path = os.path.join(self.dir.name, "not-there.md")
        status, out, err = run_main([path])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertIn("not-there.md", err)
        done = subprocess.run([sys.executable, SCRIPT, path], capture_output=True, text=True)
        self.assertEqual(done.returncode, 1)


class JobArea(unittest.TestCase):
    """job.sdoc as committed, made from requirements/job.md at aa5e830 (#740, f3)."""

    def setUp(self):
        with open(JOB_SDOC, encoding="utf-8") as f:
            self.sdoc = f.read()

    def test_job_sdoc_is_what_the_script_makes_of_job_md_as_it_is(self):
        with open(JOB_MD, encoding="utf-8") as f:
            made = to_sdoc.convert(f.read())
        self.assertTrue(made == self.sdoc, "job.sdoc is behind requirements/job.md: make it again (README)")

    def test_job_sdoc_has_127_requirements(self):
        self.assertEqual(len(blocks(self.sdoc)), 127)
        self.assertEqual(blocks(self.sdoc)[0]["uid"], "WB-JOB-1")

    def test_job_sdoc_has_16_replaces_relations_and_none_to_another_area(self):
        relations = [r for b in blocks(self.sdoc) for r in b["relations"]]
        self.assertEqual(sum(1 for r in relations if r.get("role") == "Replaces"), 16)
        self.assertEqual([r for r in relations if not r.get("value", "").startswith("WB-JOB-")], [])
        self.assertEqual(block(self.sdoc, "WB-JOB-36")["relations"], [])
        self.assertEqual(block(self.sdoc, "WB-JOB-43")["relations"], [])


# The results of a run (#744).

AREA = table(
    ("WB-X-1", "A T row whose unit test passes. Issue: #1.", "T", "Implemented"),
    ("WB-X-2", "A T row with one unit test that passes and one that fails. Issue: #1.", "T", "Implemented"),
    ("WB-X-3", "A T row with no unit test, only a Robot test. Issue: #1.", "T", "Implemented"),
    ("WB-X-4", "An R row with a tagged test that passes, and one ongoing. Issue: #1.", "R", "Implemented"),
    ("WB-X-5", "An R row with a tagged test that passes and one that fails. Issue: #1.", "R", "Implemented"),
    ("WB-X-6", "An R row with only ongoing tests. Issue: #1.", "R", "Implemented"),
    ("WB-X-7", "A Draft T row whose unit test passes. Issue: #1.", "T", "Draft"),
    ("WB-X-8", "A Deprecated T row whose unit test passes. Issue: #1.", "T", "Deprecated"),
    ("WB-X-9", "A Deprecated R row whose tagged test fails. Issue: #1.", "R", "Deprecated"),
    ("WB-X-10", "An I row with a unit test that fails. Issue: #1.", "I", "Implemented"),
    ("WB-X-11", "A Deprecated A row. Issue: #1.", "A", "Deprecated"),
    ("WB-X-12", "A Verified T row whose unit test passes. Issue: #1.", "T", "Verified"),
    ("WB-X-13", "A T row whose only unit test is ignored. Issue: #1.", "T", "Implemented"),
    ("WB-X-14", "An R row with no tagged test, only a unit test. Issue: #1.", "R", "Implemented"),
    ("WB-X-15", "A D row. Issue: #1.", "D", "Draft"),
)

CARGO = """\
     Running tests/job.rs (target/debug/deps/job-0123456789abcdef)

running 6 tests
test job::test_WB_X_1_ends_with_0 ... ok
test job::test_WB_X_2_says_why ... ok
test job::test_WB_X_2_writes_nothing ... FAILED
test test_WB_X_7_already_passes ... ok
test test_WB_X_8_still_passes ... ok
test test_WB_X_10_by_a_person ... FAILED

failures:

---- job::test_WB_X_2_writes_nothing stdout ----
thread 'job::test_WB_X_2_writes_nothing' panicked at tests/job.rs:12:5:
assertion failed: out.is_empty()

failures:
    job::test_WB_X_2_writes_nothing
    test_WB_X_10_by_a_person

test result: FAILED. 4 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

     Running tests/other.rs (target/debug/deps/other-0123456789abcdef)

running 3 tests
test test_WB_X_12_verified ... ok
test test_WB_X_13_not_run ... ignored
test test_WB_X_14_unit_of_an_r_row ... ok

test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s
"""


def robot_test(n, name, tags, status, inner=""):
    tags = "".join(f"<tag>{t}</tag>" for t in tags)
    return (
        f'<test id="s1-s1-t{n}" name="{name}" line="{n}">'
        f'<kw name="Run Wb"><arg>x</arg>{inner}<status status="PASS" start="2026-12-10T08:00:00.000000" elapsed="0.1"/></kw>'
        f'{tags}<status status="{status}" start="2026-12-10T08:00:00.000000" elapsed="0.2"/></test>\n'
    )


def robot(*tests):
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<robot generator="Robot 7.1 (Python 3.13)" generated="2026-12-10T08:00:00.000000" rpa="false" schemaversion="5">\n'
        '<suite id="s1" name="Stories" source="/w/acceptance/stories">\n'
        '<suite id="s1-s1" name="Story 1" source="/w/acceptance/stories/story_1.robot">\n'
        + "".join(tests)
        + '<status status="FAIL" start="2026-12-10T08:00:00.000000" elapsed="1.0"/>\n</suite>\n'
        '<status status="FAIL" start="2026-12-10T08:00:00.000000" elapsed="1.0"/>\n</suite>\n'
        '<statistics><total><stat pass="5" fail="2" skip="2">All Tests</stat></total>'
        '<tag><stat pass="1" fail="0" skip="1">WB-X-4</stat><stat pass="0" fail="0" skip="2">ongoing</stat></tag>'
        '<suite><stat pass="5" fail="2" skip="2" id="s1" name="Stories">Stories</stat></suite></statistics>\n'
        "<errors>\n</errors>\n</robot>\n"
    )


# A keyword that fails inside a test that passes, as Run Keyword And Expect Error makes.
EXPECTED_ERROR = '<kw name="Fail"><arg>no</arg><status status="FAIL" start="2026-12-10T08:00:00.000000" elapsed="0.0"/></kw>'

ROBOT = robot(
    robot_test(1, "A team sees its plan", ["story-1", "WB-STORY-3", "WB-X-4"], "PASS", EXPECTED_ERROR),
    robot_test(2, "A team waits for its plan", ["story-1", "ongoing", "WB-X-4"], "SKIP"),
    robot_test(3, "A team sees its job", ["story-1", "WB-X-5"], "PASS"),
    robot_test(4, "A team is refused its job", ["story-1", "WB-X-5"], "FAIL"),
    robot_test(5, "A team will see a queue", ["story-1", "ongoing", "WB-X-6"], "SKIP"),
    robot_test(6, "A team will see a wait", ["story-1", "ongoing", "WB-X-6"], "PASS"),
    robot_test(7, "A team sees the old way", ["story-1", "WB-X-9"], "FAIL"),
    robot_test(8, "A team sees what a unit test sees", ["story-1", "WB-X-3"], "PASS"),
)

DEPRECATED = {"WB-X-8", "WB-X-9", "WB-X-11"}
UNCOLOURED = {"WB-X-10", "WB-X-11", "WB-X-15"}


def part(sdoc, uid):
    """The text of the [REQUIREMENT] block of uid."""
    for p in sdoc.split("[REQUIREMENT]")[1:]:
        p = p.split("\n[", 1)[0]
        if re.search(rf"(?m)^UID: {re.escape(uid)}$", p):
            return p
    raise AssertionError(f"no block for {uid}")


def field(sdoc, uid, name):
    """The value of a field of uid's block, in the one-line or the >>> form, or None."""
    p = part(sdoc, uid)
    multi = re.search(rf"(?ms)^{name}: >>>\n(.*?)\n<<<", p)
    if multi:
        return multi.group(1)
    single = re.search(rf"(?m)^{name}: (.*)$", p)
    return single.group(1).strip() if single else None


def grammar_fields(sdoc):
    """The field titles of the REQUIREMENT element of the grammar, in order."""
    grammar = sdoc.split("[GRAMMAR]", 1)[1].split("\n[", 1)[0]
    element = grammar.split("- TAG: REQUIREMENT", 1)[1].split("- TAG:", 1)[0].split("RELATIONS:", 1)[0]
    return re.findall(r"(?m)^  - TITLE: (\w+)$", element)


def rules(css):
    """The rules of a stylesheet, (selector, declarations), comments taken out."""
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    return [(s.strip(), d.strip()) for s, d in re.findall(r"([^{}]+)\{([^{}]*)\}", css)]


def names(selector, uid):
    return re.search(rf'["#]{re.escape(uid)}"', selector) is not None


def hides(declarations):
    return re.search(r"display\s*:\s*none", declarations) is not None


def specificity(selector):
    """The specificity of a simple selector (no :is, :where or :not), as (ids, classes, types)."""
    selector = re.sub(r"\[[^\]]*\]", "[]", selector)
    ids = len(re.findall(r"#[\w-]+", selector))
    classes = len(re.findall(r"\.[\w-]+|\[\]|(?<!:):[\w-]+", selector))
    types = len(re.findall(r"(?:^|[\s>+~(])([a-z][\w-]*)", selector))
    return (ids, classes, types)


class Results(unittest.TestCase):
    """RESULT and TESTS of each row, from a cargo test output and an output.xml (#744)."""

    def setUp(self):
        self.sdoc = to_sdoc.convert(AREA, cargo=CARGO, robot=ROBOT)

    def result(self, uid):
        return field(self.sdoc, uid, "RESULT")

    def named(self, uid):
        return field(self.sdoc, uid, "TESTS") or ""

    def test_a_t_row_whose_unit_test_is_ok_gets_pass(self):
        self.assertEqual(self.result("WB-X-1"), "pass")

    def test_a_verified_t_row_whose_unit_test_is_ok_gets_pass(self):
        self.assertEqual(self.result("WB-X-12"), "pass")

    def test_a_t_row_with_a_failed_unit_test_gets_fail_and_names_it(self):
        self.assertEqual(self.result("WB-X-2"), "fail")
        line = [l for l in self.named("WB-X-2").splitlines() if "test_WB_X_2_writes_nothing" in l]
        self.assertEqual(len(line), 1, self.named("WB-X-2"))
        self.assertIn("fail", line[0].lower())

    def test_an_implemented_t_row_with_no_unit_test_gets_fail_and_no_test(self):
        self.assertEqual(self.result("WB-X-3"), "fail")
        self.assertIn("no test", self.named("WB-X-3"))
        self.assertNotIn("A team sees what a unit test sees", self.named("WB-X-3"))

    def test_an_ignored_unit_test_verifies_nothing(self):
        self.assertEqual(self.result("WB-X-13"), "fail")
        self.assertIn("no test", self.named("WB-X-13"))

    def test_an_r_row_with_one_tagged_test_that_passed_gets_pass(self):
        self.assertEqual(self.result("WB-X-4"), "pass")

    def test_an_r_row_with_a_tagged_test_that_failed_gets_fail_and_names_it(self):
        self.assertEqual(self.result("WB-X-5"), "fail")
        line = [l for l in self.named("WB-X-5").splitlines() if "A team is refused its job" in l]
        self.assertEqual(len(line), 1, self.named("WB-X-5"))
        self.assertIn("fail", line[0].lower())

    def test_an_r_row_with_only_ongoing_tests_is_not_implemented(self):
        self.assertEqual(self.result("WB-X-6"), "not implemented")

    def test_an_implemented_r_row_with_no_tagged_test_gets_fail_and_no_test(self):
        self.assertEqual(self.result("WB-X-14"), "fail")
        self.assertIn("no test", self.named("WB-X-14"))
        self.assertNotIn("test_WB_X_14_unit_of_an_r_row", self.named("WB-X-14"))

    def test_a_draft_row_is_not_implemented_whatever_its_tests(self):
        self.assertEqual(self.result("WB-X-7"), "not implemented")

    def test_a_deprecated_row_gets_deprecated_whatever_its_tests(self):
        self.assertEqual(self.result("WB-X-8"), "deprecated")
        self.assertEqual(self.result("WB-X-9"), "deprecated")

    def test_rows_of_ver_i_a_and_d_get_no_result_and_no_tests(self):
        for uid in sorted(UNCOLOURED):
            self.assertIsNone(self.result(uid), uid)
            self.assertIsNone(field(self.sdoc, uid, "TESTS"), uid)

    def test_tests_names_the_unit_tests_that_verify_a_t_row_and_no_other(self):
        tests = self.named("WB-X-2")
        self.assertIn("test_WB_X_2_says_why", tests)
        self.assertIn("test_WB_X_2_writes_nothing", tests)
        self.assertEqual(self.named("WB-X-1").count("test_WB_X_"), 1, self.named("WB-X-1"))
        self.assertIn("test_WB_X_1_ends_with_0", self.named("WB-X-1"))

    def test_tests_names_the_robot_tests_that_verify_an_r_row_and_not_the_ongoing_ones(self):
        tests = self.named("WB-X-4")
        self.assertIn("A team sees its plan", tests)
        self.assertNotIn("A team waits for its plan", tests)
        self.assertIn("A team sees its job", self.named("WB-X-5"))
        self.assertIn("A team is refused its job", self.named("WB-X-5"))


class TheTree(unittest.TestCase):
    """Each row has a TITLE, so that StrictDoc's tree lists it (#744, open point 3)."""

    def setUp(self):
        self.sdoc = to_sdoc.convert(AREA, cargo=CARGO, robot=ROBOT)

    def test_every_row_has_its_uid_as_its_title(self):
        uids = [b["uid"] for b in blocks(self.sdoc)]
        self.assertEqual(len(uids), 15)
        for uid in uids:
            self.assertEqual(field(self.sdoc, uid, "TITLE"), uid)

    def test_the_grammar_has_title_after_uid_and_result_and_tests(self):
        order = grammar_fields(self.sdoc)
        self.assertEqual(order[:2], ["UID", "TITLE"])
        self.assertIn("RESULT", order)
        self.assertIn("TESTS", order)

    def test_each_block_writes_its_fields_in_the_order_of_the_grammar(self):
        order = grammar_fields(self.sdoc)
        for b in blocks(self.sdoc):
            written = re.findall(r"(?m)^([A-Z]+): ", part(self.sdoc, b["uid"]))
            written = [f for f in written if f in order]
            self.assertEqual(written, sorted(written, key=order.index), b["uid"])

    def test_a_text_node_holds_the_checkbox_of_the_filter(self):
        texts = [p.split("\n[", 1)[0] for p in self.sdoc.split("[TEXT]")[1:]]
        boxes = [t for t in texts if re.search(r'<input\b[^>]*\btype="checkbox"', t) and 'id="hide-deprecated"' in t]
        self.assertEqual(len(boxes), 1)


class Stylesheet(unittest.TestCase):
    """The colours, the filter and the tree, in the stylesheet StrictDoc links (#744, open point 3)."""

    def setUp(self):
        self.css = to_sdoc.stylesheet(AREA, CARGO, ROBOT)
        self.rules = rules(self.css)
        self.sdoc = to_sdoc.convert(AREA, cargo=CARGO, robot=ROBOT)

    def test_the_four_results_have_four_colours(self):
        self.assertEqual(set(to_sdoc.COLOURS), {"pass", "fail", "not implemented", "deprecated"})
        self.assertEqual(len(set(to_sdoc.COLOURS.values())), 4)

    def colours_of(self, uid):
        found, selectors = set(), []
        for selector, declarations in self.rules:
            if names(selector, uid) and not hides(declarations):
                for colour in to_sdoc.COLOURS.values():
                    if colour in declarations:
                        found.add(colour)
                        selectors.append(selector)
        return found, " ".join(selectors)

    def test_each_result_gives_its_colour_to_the_row_and_its_entry_in_the_tree(self):
        for b in blocks(self.sdoc):
            uid = b["uid"]
            result = field(self.sdoc, uid, "RESULT")
            if result is None:
                continue
            found, selectors = self.colours_of(uid)
            self.assertEqual(found, {to_sdoc.COLOURS[result]}, uid)
            self.assertIn("sdoc-node", selectors, uid)
            self.assertIn("#toc", selectors, uid)

    def test_a_row_of_ver_i_a_or_d_is_not_coloured(self):
        for uid in sorted(UNCOLOURED):
            self.assertEqual(self.colours_of(uid)[0], set(), uid)

    def test_the_filter_hides_the_deprecated_rows_and_their_entries_in_the_tree(self):
        hidden, selectors = set(), {}
        for selector, declarations in self.rules:
            if not hides(declarations):
                continue
            self.assertIn("#hide-deprecated:checked", selector)
            for b in blocks(self.sdoc):
                if names(selector, b["uid"]):
                    hidden.add(b["uid"])
                    selectors[b["uid"]] = selectors.get(b["uid"], "") + selector
        self.assertEqual(hidden, DEPRECATED)
        for uid in DEPRECATED:
            self.assertIn("sdoc-node", selectors[uid], uid)
            self.assertIn("#toc", selectors[uid], uid)

    def test_the_tree_is_on_the_left_and_a_row_is_brought_to_the_middle(self):
        left = [d for s, d in self.rules if ".layout_toc" in s and re.search(r"grid-area\s*:\s*bar_left", d)]
        self.assertTrue(left, self.css)
        scroll = [s for s, d in self.rules if "scroll-margin" in d]
        self.assertTrue(scroll, self.css)
        # StrictDoc's element.css sets `sdoc-node > sdoc-anchor { scroll-margin-top: unset }`:
        # the rule names a row's own anchor, and outweighs StrictDoc's (#747, f1).
        for rule in scroll:
            for selector in rule.split(","):
                self.assertIn("sdoc-node > sdoc-anchor", selector, self.css)
                self.assertGreater(specificity(selector), specificity("sdoc-node > sdoc-anchor"), selector)


class ResultFiles(AreaFile):
    def file(self, name, text):
        path = os.path.join(self.dir.name, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path


class UnknownTag(ResultFiles):
    """A test tagged with an ID that is no row is said, and the script ends with 1 (#744)."""

    LOST = robot(robot_test(1, "A team sees a lost row", ["story-1", "WB-X-99"], "PASS"))

    def test_convert_raises_naming_the_tag_and_the_test(self):
        with self.assertRaises(to_sdoc.RowError) as caught:
            to_sdoc.convert(AREA, cargo=CARGO, robot=self.LOST)
        self.assertIn("WB-X-99", str(caught.exception))
        self.assertIn("A team sees a lost row", str(caught.exception))

    def test_main_ends_with_1_and_says_it_on_standard_error(self):
        area, cargo, xml = self.write(AREA), self.file("cargo.txt", CARGO), self.file("output.xml", self.LOST)
        status, out, err = run_main([area, "--cargo", cargo, "--robot", xml])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertIn("WB-X-99", err)
        done = subprocess.run([sys.executable, SCRIPT, area, "--cargo", cargo, "--robot", xml], capture_output=True, text=True)
        self.assertEqual(done.returncode, 1)
        self.assertIn("WB-X-99", done.stderr)

    def test_a_tag_of_another_area_is_left_aside(self):
        sdoc = to_sdoc.convert(AREA, cargo=CARGO, robot=ROBOT)
        self.assertEqual(field(sdoc, "WB-X-4", "RESULT"), "pass")


class ResultsOnTheCommandLine(ResultFiles):
    def args(self):
        return [self.write(AREA), "--cargo", self.file("cargo.txt", CARGO), "--robot", self.file("output.xml", ROBOT)]

    def test_main_writes_the_sdoc_with_results_and_returns_0(self):
        status, out, err = run_main(self.args())
        self.assertEqual(status, 0, err)
        self.assertEqual(out, to_sdoc.convert(AREA, cargo=CARGO, robot=ROBOT))

    def test_main_with_stylesheet_writes_the_stylesheet_and_returns_0(self):
        status, out, err = run_main(self.args() + ["--stylesheet"])
        self.assertEqual(status, 0, err)
        self.assertEqual(out, to_sdoc.stylesheet(AREA, CARGO, ROBOT))

    def test_the_flags_of_results_used_wrongly_return_2(self):
        area, cargo, xml = self.args()[0], self.args()[2], self.args()[4]
        for argv in (
            [area, "--cargo", cargo],
            [area, "--robot", xml],
            [area, "--stylesheet"],
            [area, "--cargo", cargo, "--robot"],
            [area, "--cargo", cargo, "--robot", xml, "--colour"],
        ):
            status, out, err = run_main(argv)
            self.assertEqual(status, 2, argv)
            self.assertEqual(out, "", argv)
            self.assertNotEqual(err, "", argv)

    def test_an_output_xml_that_is_not_xml_ends_with_1(self):
        argv = self.args()
        argv[4] = self.file("broken.xml", "<robot><suite>")
        status, out, err = run_main(argv)
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertNotEqual(err, "")

    def test_a_cargo_output_that_cannot_be_read_ends_with_1_and_names_it(self):
        argv = self.args()
        argv[2] = os.path.join(self.dir.name, "not-there.txt")
        status, out, err = run_main(argv)
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertIn("not-there.txt", err)


SMALL = table(
    ("WB-X-1", "A T row whose only test should panic, and does not. Issue: #1.", "T", "Implemented"),
    ("WB-X-2", "A T row whose only test should panic, and does. Issue: #1.", "T", "Implemented"),
    ("WB-X-3", "A T row whose test has the same name in two binaries. Issue: #1.", "T", "Implemented"),
    ("WB-X-4", "An R row whose only test was skipped. Issue: #1.", "R", "Implemented"),
    ("WB-X-5", "An R row whose only test was not run. Issue: #1.", "R", "Implemented"),
)

SMALL_CARGO = """\
     Running tests/a.rs (target/debug/deps/a-0123456789abcdef)

running 3 tests
test test_WB_X_1_panics - should panic ... FAILED
test test_WB_X_2_panics - should panic ... ok
test test_WB_X_3_the_same_name ... ok

failures:

---- test_WB_X_1_panics stdout ----
note: test did not panic as expected

failures:
    test_WB_X_1_panics

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/b.rs (target/debug/deps/b-0123456789abcdef)

running 1 test
test test_WB_X_3_the_same_name ... FAILED

failures:
    test_WB_X_3_the_same_name

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
"""

SMALL_ROBOT = robot(
    robot_test(1, "A team skips a row", ["story-1", "WB-X-4"], "SKIP"),
    robot_test(2, "A team does not run a row", ["story-1", "WB-X-5"], "NOT RUN"),
)


def lines_with(text, name):
    return [l for l in (text or "").splitlines() if name in l]


class ShouldPanic(unittest.TestCase):
    """A `#[should_panic]` test, `test <name> - should panic ... ok`, verifies its row (#747, f2)."""

    def setUp(self):
        self.sdoc = to_sdoc.convert(SMALL, cargo=SMALL_CARGO, robot=SMALL_ROBOT)

    def test_a_should_panic_test_that_failed_makes_its_row_fail_and_is_named(self):
        self.assertEqual(field(self.sdoc, "WB-X-1", "RESULT"), "fail")
        line = lines_with(field(self.sdoc, "WB-X-1", "TESTS"), "test_WB_X_1_panics")
        self.assertEqual(len(line), 1, field(self.sdoc, "WB-X-1", "TESTS"))
        self.assertIn("fail", line[0].lower())

    def test_a_should_panic_test_that_passed_makes_its_row_pass(self):
        self.assertEqual(field(self.sdoc, "WB-X-2", "RESULT"), "pass")
        self.assertEqual(len(lines_with(field(self.sdoc, "WB-X-2", "TESTS"), "test_WB_X_2_panics")), 1)


class SameNameInTwoBinaries(unittest.TestCase):
    """A test name in two test binaries is told apart by its file (#747, f6)."""

    def test_each_line_names_the_file_of_its_binary(self):
        sdoc = to_sdoc.convert(SMALL, cargo=SMALL_CARGO, robot=SMALL_ROBOT)
        self.assertEqual(field(sdoc, "WB-X-3", "RESULT"), "fail")
        lines = lines_with(field(sdoc, "WB-X-3", "TESTS"), "test_WB_X_3_the_same_name")
        self.assertEqual(len(lines), 2, lines)
        a = [l for l in lines if "tests/a.rs" in l]
        b = [l for l in lines if "tests/b.rs" in l]
        self.assertEqual((len(a), len(b)), (1, 1), lines)
        self.assertNotIn("fail", a[0].lower())
        self.assertIn("fail", b[0].lower())


class SkippedRobotTest(unittest.TestCase):
    """A Robot test, not ongoing, that was skipped or not run verifies nothing, and is named (#747, f5)."""

    def setUp(self):
        self.sdoc = to_sdoc.convert(SMALL, cargo=SMALL_CARGO, robot=SMALL_ROBOT)

    def test_a_skipped_test_is_named_as_skipped_and_its_row_is_red_without_no_test(self):
        tests = field(self.sdoc, "WB-X-4", "TESTS")
        self.assertEqual(field(self.sdoc, "WB-X-4", "RESULT"), "fail")
        line = lines_with(tests, "A team skips a row")
        self.assertEqual(len(line), 1, tests)
        self.assertIn("skipped", line[0])
        self.assertNotIn("no test", tests)

    def test_a_test_not_run_is_named_as_not_run_and_its_row_is_red_without_no_test(self):
        tests = field(self.sdoc, "WB-X-5", "TESTS")
        self.assertEqual(field(self.sdoc, "WB-X-5", "RESULT"), "fail")
        line = lines_with(tests, "A team does not run a row")
        self.assertEqual(len(line), 1, tests)
        self.assertIn("not run", line[0])
        self.assertNotIn("no test", tests)


class TestsAsAList(unittest.TestCase):
    """TESTS is a Markdown list, one test to an item, so the page shows one to a line (#747, f4)."""

    def test_every_line_of_tests_is_an_item_of_a_list(self):
        for area, cargo, xml in ((AREA, CARGO, ROBOT), (SMALL, SMALL_CARGO, SMALL_ROBOT)):
            sdoc = to_sdoc.convert(area, cargo=cargo, robot=xml)
            for b in blocks(sdoc):
                for line in (field(sdoc, b["uid"], "TESTS") or "").splitlines():
                    self.assertTrue(line.startswith("- "), (b["uid"], line))


# What `cargo test -q` writes: no line by test name.
QUIET = """\

running 3 tests
..F
failures:

---- test_WB_X_1_panics stdout ----
note: test did not panic as expected

failures:
    test_WB_X_1_panics

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
"""

# The CI's log as `gh run view --log` gives it: each line after a job, a step and a time.
CI_LOG = "".join(f"test (fedora)\tRun the tests\t2026-12-10T08:00:00.0000000Z {l}\n" for l in SMALL_CARGO.splitlines())


class UnreadCargo(ResultFiles):
    """A cargo output whose results are not all read, line by line, is refused (#747, f3)."""

    def test_the_output_of_cargo_test_q_is_refused(self):
        with self.assertRaises(to_sdoc.RowError) as caught:
            to_sdoc.convert(SMALL, cargo=QUIET, robot=SMALL_ROBOT)
        self.assertIn("-q", str(caught.exception))
        with self.assertRaises(to_sdoc.RowError):
            to_sdoc.stylesheet(SMALL, QUIET, SMALL_ROBOT)

    def test_the_log_of_the_ci_as_it_comes_is_refused(self):
        with self.assertRaises(to_sdoc.RowError):
            to_sdoc.convert(SMALL, cargo=CI_LOG, robot=SMALL_ROBOT)

    def test_a_text_with_no_test_result_is_refused(self):
        with self.assertRaises(to_sdoc.RowError):
            to_sdoc.convert(SMALL, cargo="", robot=SMALL_ROBOT)
        with self.assertRaises(to_sdoc.RowError):
            to_sdoc.convert(SMALL, cargo="Compiling watchbill v0.1.0\nerror: could not compile\n", robot=SMALL_ROBOT)

    def test_main_ends_with_1_and_says_it_on_standard_error(self):
        argv = [self.write(SMALL), "--cargo", self.file("cargo.txt", QUIET), "--robot", self.file("output.xml", SMALL_ROBOT)]
        status, out, err = run_main(argv)
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertIn("-q", err)


STRICTDOC = os.environ.get("STRICTDOC") or shutil.which("strictdoc")


def export(sdoc, css, tmp):
    """The HTML of the page StrictDoc makes of sdoc with css as its custom_css_path, or fails."""
    src, out = os.path.join(tmp, "src"), os.path.join(tmp, "out")
    os.mkdir(src)
    for name, text in (
        ("x.sdoc", sdoc),
        ("results.css", css),
        (
            "strictdoc_config.py",
            "from strictdoc.core.project_config import ProjectConfig\n\n\n"
            "def create_config():\n"
            '    return ProjectConfig(project_title="X", custom_css_path="results.css")\n',
        ),
    ):
        with open(os.path.join(src, name), "w", encoding="utf-8") as f:
            f.write(text)
    done = subprocess.run(
        [STRICTDOC, "export", src, "--config", src, "--output-dir", out],
        cwd=src, env=dict(os.environ, TMPDIR=tmp), capture_output=True, text=True, timeout=600,
    )
    if done.returncode != 0:
        raise AssertionError(done.stdout[-2000:] + done.stderr[-2000:])
    pages = [os.path.join(d, n) for d, _, ns in os.walk(os.path.join(out, "html")) for n in ns if n == "x.sdoc.html"]
    with open(pages[0], encoding="utf-8") as f:
        return f.read()


class Parents(html.parser.HTMLParser):
    """The parent element of each sdoc-anchor with a data-uid: {uid: tag}."""

    VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}

    def __init__(self):
        super().__init__()
        self.stack, self.parents = [], {}

    def handle_starttag(self, tag, attrs):
        uid = dict(attrs).get("data-uid")
        if tag == "sdoc-anchor" and uid:
            self.parents[uid] = self.stack[-1] if self.stack else None
        if tag not in self.VOID:
            self.stack.append(tag)

    def handle_startendtag(self, tag, attrs):
        pass

    def handle_endtag(self, tag):
        if tag in self.stack:
            while self.stack.pop() != tag:
                pass


@unittest.skipUnless(STRICTDOC, "StrictDoc is not here: set STRICTDOC to its command")
class OnTheExportedPage(unittest.TestCase):
    """What the selectors and the fields need of StrictDoc's page (#747, f1 and f4)."""

    @classmethod
    def setUpClass(cls):
        cls.sdoc = to_sdoc.convert(AREA, cargo=CARGO, robot=ROBOT)
        with tempfile.TemporaryDirectory() as tmp:
            cls.html = export(cls.sdoc, to_sdoc.stylesheet(AREA, CARGO, ROBOT), tmp)

    def test_each_row_s_anchor_is_a_direct_child_of_its_node(self):
        parser = Parents()
        parser.feed(self.html)
        for b in blocks(self.sdoc):
            self.assertEqual(parser.parents.get(b["uid"]), "sdoc-node", b["uid"])

    def test_the_tests_of_a_row_are_shown_one_to_an_item(self):
        for name in ("test_WB_X_2_says_why", "test_WB_X_2_writes_nothing"):
            self.assertRegex(self.html, rf"<li>(?:<p>)?[^<]*\b{name}\b")


@unittest.skipUnless(STRICTDOC, "StrictDoc is not here: set STRICTDOC to its command")
class WithStrictDoc(unittest.TestCase):
    """The SDoc with results and its stylesheet, exported by StrictDoc (#744, open point 3)."""

    def test_the_export_ends_with_0_links_the_stylesheet_and_its_tree_lists_every_row(self):
        sdoc = to_sdoc.convert(AREA, cargo=CARGO, robot=ROBOT)
        css = to_sdoc.stylesheet(AREA, CARGO, ROBOT)
        with tempfile.TemporaryDirectory() as tmp:
            src, out = os.path.join(tmp, "src"), os.path.join(tmp, "out")
            os.mkdir(src)
            for name, text in (
                ("x.sdoc", sdoc),
                ("results.css", css),
                (
                    "strictdoc_config.py",
                    "from strictdoc.core.project_config import ProjectConfig\n\n\n"
                    "def create_config():\n"
                    '    return ProjectConfig(project_title="X", custom_css_path="results.css")\n',
                ),
            ):
                with open(os.path.join(src, name), "w", encoding="utf-8") as f:
                    f.write(text)
            env = dict(os.environ, TMPDIR=tmp)
            done = subprocess.run(
                [STRICTDOC, "export", src, "--config", src, "--output-dir", out],
                cwd=src, env=env, capture_output=True, text=True, timeout=600,
            )
            self.assertEqual(done.returncode, 0, done.stdout[-2000:] + done.stderr[-2000:])
            with open(os.path.join(out, "html", "_static", "custom.css"), encoding="utf-8") as f:
                self.assertEqual(f.read(), css)
            pages = [os.path.join(d, n) for d, _, ns in os.walk(os.path.join(out, "html")) for n in ns if n == "x.sdoc.html"]
            self.assertEqual(len(pages), 1)
            with open(pages[0], encoding="utf-8") as f:
                html = f.read()
            self.assertIn("custom.css", html)
            self.assertIn('id="hide-deprecated"', html)
            toc = html.split('data-testid="toc-list"', 1)[1].split("</turbo-frame>", 1)[0]
            for b in blocks(sdoc):
                self.assertIn(f'href="#{b["uid"]}"', toc, b["uid"])
                self.assertIn(f'data-uid="{b["uid"]}"', html, b["uid"])


if __name__ == "__main__":
    unittest.main()
