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
"""

import contextlib
import io
import os
import re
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


if __name__ == "__main__":
    unittest.main()
