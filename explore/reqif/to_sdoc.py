"""One area file of requirements/ as SDoc, StrictDoc's format (#539, #744).

    python3 to_sdoc.py requirements/job.md > explore/reqif/job.sdoc

With the results of one run (#744), the SDoc gains RESULT and TESTS on each
row of Ver T or R, and --stylesheet writes the stylesheet that colours them:

    python3 to_sdoc.py requirements/job.md --cargo cargo-test.txt --robot output.xml
    python3 to_sdoc.py requirements/job.md --cargo cargo-test.txt --robot output.xml --stylesheet

Python's standard library only. The Markdown stays what counts: this is a
copy of it, so that its rows can be exported and looked at.
"""

import re
import sys
import xml.etree.ElementTree as ET

VER = ("T", "I", "A", "D", "R")
STATUS = ("Draft", "Implemented", "Verified", "Deprecated")

ID = r"WB-[A-Z]+-[1-9][0-9]*"
IDS = rf"{ID}(?:(?:,? and |, ){ID})*"
# "Replaced by" only where it starts a sentence (decisions, point 3).
REPLACED_BY = re.compile(rf"(?:^|(?<=[.:;] ))Replaced by ({IDS})")
FROM = re.compile(rf"\bFrom: ({IDS})")
ISSUE = re.compile(r"\bIssue: (#[0-9]+(?:, #[0-9]+)*)")

USAGE = "usage: python3 to_sdoc.py <area-file> [--cargo <file> --robot <output.xml> [--stylesheet]]\n"

# The relation a "Replaced by" gives: from the row replaced to the row that
# replaces it, of TYPE Child, so that seen from the new row it is a Parent
# of role Replaces: the new row replaces the old one (README).
REPLACES = ("Child", "Replaces")
FROM_TYPE = "Parent"


class RowError(Exception):
    """A row or a line of the area file that cannot go over as it is (README)."""


HEADING = re.compile(r"^\|\s*ID\s*\|\s*Requirement\s*\|\s*Ver\s*\|\s*Status\s*\|\s*$")
RULE = re.compile(r"^\|(?:\s*:?-+:?\s*\|){4}\s*$")
# Four cells: a "|" inside the Requirement cell is written "\|".
ROW = re.compile(rf"^\|\s*({ID})\s*\|((?:[^|\\]|\\.)*)\|([^|]*)\|([^|]*)\|\s*$")


def parse(text):
    """The title, the opening text, and the rows (uid, statement, ver, status, line) of an area file.

    Every line goes over or raises RowError: nothing is dropped (#740, f1).
    """
    title, opening, rows = None, [], []
    stage = "title"  # then "opening", "heading", "rule", "rows", "after"
    for n, line in enumerate(text.splitlines(), 1):
        if stage == "title":
            if line.startswith("# ") and line[2:].strip():
                title, stage = line[2:].strip(), "opening"
            elif line.strip():
                raise RowError(f"line {n}: {line!r} comes before the title, a line '# <title>'")
            continue
        if stage == "opening" and not line.startswith("|"):
            if line.startswith("<<<"):
                raise RowError(f"line {n}: a line of the opening paragraph starts '<<<', which ends a text in SDoc")
            opening.append(line)
            continue
        if stage == "opening":
            if not HEADING.match(line):
                raise RowError(f"line {n}: {line!r} is not the heading | ID | Requirement | Ver | Status |")
            stage = "rule"
            continue
        if stage == "rule":
            if not RULE.match(line):
                raise RowError(f"line {n}: {line!r} is not the rule under the table's heading")
            stage = "rows"
            continue
        if stage == "rows" and line.startswith("|"):
            m = ROW.match(line)
            if not m:
                raise RowError(f"line {n}: {line!r} is not a row of four cells | ID | Requirement | Ver | Status |")
            uid, statement, ver, status = (g.strip() for g in m.groups())
            rows.append((uid, statement, ver, status, n))
            continue
        stage = "after"
        if line.strip():
            raise RowError(f"line {n}: {line!r} comes after the table, and only the table goes over")
    if title is None:
        raise RowError("no title: the file has no line '# <title>'")
    if stage in ("title", "opening"):
        raise RowError("no table: the file has no line | ID | Requirement | Ver | Status |")
    if stage == "rule":
        raise RowError("the table's heading has no rule under it")
    return title, "\n".join(opening).strip(), rows


def ids(group):
    return re.findall(ID, group)


def relations(statement, known):
    """The relations of a row, (type, value, role), only to rows of the same file."""
    found = []
    for m in REPLACED_BY.finditer(statement):
        found += [(REPLACES[0], uid, REPLACES[1]) for uid in ids(m.group(1)) if uid in known]
    for m in FROM.finditer(statement):
        found += [(FROM_TYPE, uid, None) for uid in ids(m.group(1)) if uid in known]
    return found


def issues(statement):
    found = ISSUE.findall(statement)
    return found[-1] if found else None


def field(title, kind, required):
    return f"  - TITLE: {title}\n    TYPE: {kind}\n    REQUIRED: {required}\n"


RESULTS = ("pass", "fail", "not implemented", "deprecated")


def grammar(results):
    """The grammar of the document; with results, TITLE after UID, and RESULT and TESTS (#744).

    StrictDoc asks each block to write its fields in the grammar's order, and
    TITLE right after UID.
    """
    fields = field("UID", "String", "True")
    if results:
        fields += field("TITLE", "String", "True")
    fields += field("STATEMENT", "String", "True")
    fields += field("VER", f"SingleChoice({', '.join(VER)})", "True")
    fields += field("STATUS", f"SingleChoice({', '.join(STATUS)})", "True")
    fields += field("ISSUE", "String", "False")
    if results:
        fields += field("RESULT", f"SingleChoice({', '.join(RESULTS)})", "False")
        fields += field("TESTS", "String", "False")
    return (
        "[GRAMMAR]\nELEMENTS:\n- TAG: TEXT\n  FIELDS:\n"
        + field("UID", "String", "False")
        + field("STATEMENT", "String", "True")
        + "- TAG: REQUIREMENT\n  FIELDS:\n"
        + fields
        + "  RELATIONS:\n  - TYPE: Parent\n  - TYPE: Child\n    ROLE: Replaces\n    REVERSE_ROLE: Replaced by\n"
    )


def multiline(name, text):
    return f"{name}: >>>\n{text}\n<<<\n"


def check(rows):
    """Raise RowError for a row StrictDoc would refuse (#740, f2)."""
    seen = {}
    for uid, statement, ver, status, n in rows:
        if uid in seen:
            raise RowError(f"{uid}: written twice, on line {seen[uid]} and line {n}")
        seen[uid] = n
        if ver not in VER:
            raise RowError(f"{uid}: Ver {ver!r} is not one of {', '.join(VER)}")
        if status not in STATUS:
            raise RowError(f"{uid}: Status {status!r} is not one of {', '.join(STATUS)}")
        if not statement:
            raise RowError(f"{uid}: the Requirement cell is empty")
        if statement.startswith("<<<"):
            raise RowError(f"{uid}: the Requirement cell starts '<<<', which ends a text in SDoc")
    known = set(seen)
    # Each relation as a link from a row to its parent, as StrictDoc reads it:
    # Child from A to B makes A the parent of B; Parent from A to B makes B
    # the parent of A.
    parents = {uid: set() for uid in known}
    for uid, statement, _, _, _ in rows:
        rels = relations(statement, known)
        for kind, value, role in rels:
            if value == uid:
                raise RowError(f"{uid}: a relation to itself, {value}")
            if rels.count((kind, value, role)) > 1:
                raise RowError(f"{uid}: names {value} twice in one relation")
            if kind == FROM_TYPE:
                parents[uid].add(value)
            else:
                parents[value].add(uid)
    done, path = set(), []

    def visit(uid):
        if uid in path:
            circle = path[path.index(uid):]
            raise RowError(f"{', '.join(circle)}: the rows replace or come from each other in a circle")
        if uid in done:
            return
        path.append(uid)
        for parent in sorted(parents[uid]):
            visit(parent)
        path.pop()
        done.add(uid)

    for uid in seen:
        visit(uid)


# A line of a `cargo test` run: `test <name> ... ok`, `FAILED` or `ignored`;
# a `#[should_panic]` test is written `test <name> - should panic ... ok`
# (#747, f2). A doc test has spaces in its name, and verifies no row.
UNIT = re.compile(r"^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored)\b")
# Any line of a test's outcome, doc tests (`test src/lib.rs - f (line 3) ... ok`)
# included, to count against the `test result:` lines (#747, f3).
OUTCOME = re.compile(
    r"(?m)^test (?:\S+(?: - should panic)?|\S+ - .*\(line [0-9]+\).*?) \.\.\. (?:ok|FAILED|ignored)\b"
)
SUMMARY = re.compile(r"test result: \w+\. ([0-9]+) passed; ([0-9]+) failed; ([0-9]+) ignored;")
# The test binary that runs the lines under it: `Running tests/job.rs (...)`,
# `Running unittests src/lib.rs (...)` (#747, f6).
BINARY = re.compile(r"^\s+Running (?:unittests )?(\S+) \(")
# The row a unit test verifies: test_WB_X_1_..., after an optional module path.
UNIT_ROW = re.compile(r"(?:^|::)test_(WB_[A-Z]+_[1-9][0-9]*)(?:_|$)")
ONGOING = "ongoing"


def unit_tests(cargo):
    """The unit tests of a `cargo test` run that verify a row: {uid: [(name, file, passed)]}.

    An ignored test verifies nothing. Raises RowError where the text does not
    hold, line by line, every test its `test result:` lines count (#747, f3).
    """
    said = sum(int(p) + int(f) + int(i) for p, f, i in SUMMARY.findall(cargo))
    read = len(OUTCOME.findall(cargo))
    if not SUMMARY.search(cargo):
        raise RowError("the cargo output has no line 'test result: ...': it is not the output of a cargo test run")
    if read < said:
        raise RowError(
            f"the cargo output counts {said} tests in its 'test result:' lines, but names {read}: "
            "give the plain output of cargo test, not of cargo test -q and not the CI's log as it comes"
        )
    found, binary = {}, None
    for line in cargo.splitlines():
        m = BINARY.match(line)
        if m:
            binary = m.group(1)
            continue
        m = UNIT.match(line)
        if not m:
            continue
        name, outcome = m.groups()
        row = UNIT_ROW.search(name)
        if row and outcome != "ignored":
            found.setdefault(row.group(1).replace("_", "-"), []).append((name, binary, outcome == "ok"))
    return found


def robot_tests(robot, area, known):
    """The Robot tests of an output.xml by the rows they carry as tags: {uid: [(name, status, ongoing)]}.

    Raises RowError for text that is not XML, and for a tag of the file's own
    area that is no row. A tag of another area (WB-STORY-3) is left aside.
    """
    try:
        root = ET.fromstring(robot)
    except ET.ParseError as e:
        raise RowError(f"output.xml is not XML: {e}")
    own = re.compile(rf"WB-{re.escape(area)}-[1-9][0-9]*") if area else None
    found = {}
    for test in root.iter("test"):
        name = test.get("name", "")
        tags = [t.text or "" for t in test.findall("tag")]
        status = test.find("status")
        status = status.get("status") if status is not None else None
        for tag in tags:
            if tag in known:
                found.setdefault(tag, []).append((name, status, ONGOING in tags))
            elif own and own.fullmatch(tag):
                raise RowError(f"the Robot test {name!r} carries the tag {tag}, which is no row of the file")
    return found


def results(rows, cargo, robot):
    """RESULT and the lines of TESTS of each row of Ver T or R: {uid: (result, lines)}.

    The first that holds: deprecated; not implemented (Draft, or only ongoing
    tests); fail (a test failed, or none verifies it: "no test", the owner,
    2026-12-10); pass. Rows of Ver I, A and D are left out: a person verifies
    them.
    """
    known = {row[0] for row in rows}
    area = rows[0][0].split("-")[1] if rows else None
    units = unit_tests(cargo)
    robots = robot_tests(robot, area, known)
    found = {}
    for uid, _, ver, status, _ in rows:
        if ver == "T":
            tested = units.get(uid, [])
            tests, ongoing, unrun = [(name, passed) for name, _, passed in tested], False, []
            lines = [
                f"{name}{f' ({binary})' if binary else ''}: {'pass' if passed else 'FAIL'}"
                for name, binary, passed in tested
            ]
        elif ver == "R":
            tagged = robots.get(uid, [])
            tests = [(name, s == "PASS") for name, s, on in tagged if not on and s in ("PASS", "FAIL")]
            ongoing = any(on for _, _, on in tagged)
            # A test, not ongoing, that did not run verifies nothing, but is named (#747, f5).
            unrun = [(name, "skipped" if s == "SKIP" else "not run") for name, s, on in tagged if not on and s not in ("PASS", "FAIL")]
            lines = [f"{name}: {'pass' if passed else 'FAIL'}" for name, passed in tests]
            lines += [f"{name}: {why}" for name, why in unrun]
        else:
            continue
        if status == "Deprecated":
            result = "deprecated"
        elif status == "Draft" or (not tests and not unrun and ongoing):
            result = "not implemented"
        elif not tests:
            result = "fail"
            if not unrun:
                lines = ["no test"]
        elif all(passed for _, passed in tests):
            result = "pass"
        else:
            result = "fail"
        found[uid] = (result, lines)
    return found


# The filter (#744): a checkbox in a [TEXT] node; the stylesheet hides the
# Deprecated rows while it is checked.
FILTER = '<label><input type="checkbox" id="hide-deprecated"> Hide the Deprecated rows</label>'


def convert(text, cargo=None, robot=None):
    """The SDoc of one area file, with the results of a run where cargo and robot are given.

    Raises RowError for a line or a row that cannot go over, and for results
    that cannot be read (README).
    """
    title, opening, rows = parse(text)
    check(rows)
    known = {uid for uid, _, _, _, _ in rows}
    found = None if cargo is None and robot is None else results(rows, cargo or "", robot or "")
    out = [f"[DOCUMENT]\nTITLE: {title}\nOPTIONS:\n  MARKUP: Markdown\n\n{grammar(found is not None)}"]
    if found is not None:
        out.append("\n[TEXT]\n" + multiline("STATEMENT", FILTER))
    if opening:
        out.append("\n[TEXT]\n" + multiline("STATEMENT", opening))
    for uid, statement, ver, status, _ in rows:
        part = f"\n[REQUIREMENT]\nUID: {uid}\n"
        if found is not None:
            part += f"TITLE: {uid}\n"
        part += multiline("STATEMENT", statement)
        part += f"VER: {ver}\nSTATUS: {status}\n"
        issue = issues(statement)
        if issue:
            part += f"ISSUE: {issue}\n"
        if found and uid in found:
            result, lines = found[uid]
            part += f"RESULT: {result}\n"
            if lines:
                # A Markdown list, so that the page shows one test to a line (#747, f4).
                part += multiline("TESTS", "\n".join(f"- {line}" for line in lines))
        rels = relations(statement, known)
        if rels:
            part += "RELATIONS:\n"
            for kind, value, role in rels:
                part += f"- TYPE: {kind}\n  VALUE: {value}\n"
                if role:
                    part += f"  ROLE: {role}\n"
        out.append(part)
    return "".join(out)


# The colour of each RESULT (#744): green, red, yellow, grey.
COLOURS = {
    "pass": "#2e7d32",
    "fail": "#c62828",
    "not implemented": "#f9a825",
    "deprecated": "#9e9e9e",
}


def node(uid):
    """The selector of a row on StrictDoc 0.33.0's page: its node, by the anchor it holds."""
    return f'sdoc-node:has(> sdoc-anchor[data-uid="{uid}"])'


def entry(uid):
    """The selector of a row's entry in StrictDoc's tree (its TOC)."""
    return f'#toc li:has(> a[href="#{uid}"])'


def stylesheet(text, cargo, robot):
    """The CSS that StrictDoc links through custom_css_path: the colours, the filter and the tree (#744).

    Plain rules, by each row's UID, since StrictDoc's markup carries no field
    of ours but STATUS. Raises RowError as convert does.
    """
    title, opening, rows = parse(text)
    check(rows)
    found = results(rows, cargo, robot)
    out = [
        "/* Made by explore/reqif/to_sdoc.py from the results of one run (#744). */",
        "/* The tree on the left. */",
        ".layout_toc[data-position='right'] { grid-area: bar_left; }",
        "/* A click in the tree brings the row near the middle of the screen. */",
        "/* Above StrictDoc's own sdoc-node > sdoc-anchor, which sets it to unset (#747, f1). */",
        "sdoc-node > sdoc-anchor[data-uid] { scroll-margin-top: 40vh; }",
        "/* The colour of each row and of its entry in the tree, by its RESULT. */",
    ]
    for uid, _, _, _, _ in rows:
        if uid in found:
            colour = COLOURS[found[uid][0]]
            out.append(f"{node(uid)} {{ border-left: 6px solid {colour}; }}")
            out.append(f"{entry(uid)} {{ border-left: 4px solid {colour}; padding-left: 4px; }}")
    out.append("/* The filter: the Deprecated rows hidden while the box is checked. */")
    checked = "body:has(#hide-deprecated:checked)"
    for uid, _, _, status, _ in rows:
        if status == "Deprecated":
            out.append(f"{checked} {node(uid)}, {checked} {entry(uid)} {{ display: none; }}")
    return "\n".join(out) + "\n"


def arguments(argv):
    """The path and the flags of the command line, or None where it is used wrongly."""
    path, cargo, robot, css = None, None, None, False
    rest = list(argv)
    while rest:
        arg = rest.pop(0)
        if arg in ("--cargo", "--robot"):
            if not rest:
                return None
            value = rest.pop(0)
            if arg == "--cargo":
                cargo = value
            else:
                robot = value
        elif arg == "--stylesheet":
            css = True
        elif arg.startswith("-") or path is not None:
            return None
        else:
            path = arg
    if path is None or (cargo is None) != (robot is None) or (css and cargo is None):
        return None
    return path, cargo, robot, css


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def main(argv):
    args = arguments(argv)
    if args is None:
        sys.stderr.write(USAGE)
        return 2
    path, cargo, robot, css = args
    try:
        text = read(path)
        if cargo is None:
            written = convert(text)
        elif css:
            written = stylesheet(text, read(cargo), read(robot))
        else:
            written = convert(text, read(cargo), read(robot))
    except (OSError, RowError) as e:
        sys.stderr.write(f"to_sdoc: {e}\n")
        return 1
    sys.stdout.write(written)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
