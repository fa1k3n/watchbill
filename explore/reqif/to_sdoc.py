"""One area file of requirements/ as SDoc, StrictDoc's format (#539).

    python3 to_sdoc.py requirements/job.md > explore/reqif/job.sdoc

Python's standard library only. The Markdown stays what counts: this is a
copy of it, so that its rows can be exported and looked at.
"""

import re
import sys

VER = ("T", "I", "A", "D", "R")
STATUS = ("Draft", "Implemented", "Verified", "Deprecated")

ID = r"WB-[A-Z]+-[1-9][0-9]*"
IDS = rf"{ID}(?:(?:,? and |, ){ID})*"
# "Replaced by" only where it starts a sentence (decisions, point 3).
REPLACED_BY = re.compile(rf"(?:^|(?<=[.:;] ))Replaced by ({IDS})")
FROM = re.compile(rf"\bFrom: ({IDS})")
ISSUE = re.compile(r"\bIssue: (#[0-9]+(?:, #[0-9]+)*)")

USAGE = "usage: python3 to_sdoc.py <area-file>\n"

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


GRAMMAR = """[GRAMMAR]
ELEMENTS:
- TAG: TEXT
  FIELDS:
  - TITLE: UID
    TYPE: String
    REQUIRED: False
  - TITLE: STATEMENT
    TYPE: String
    REQUIRED: True
- TAG: REQUIREMENT
  FIELDS:
  - TITLE: UID
    TYPE: String
    REQUIRED: True
  - TITLE: STATEMENT
    TYPE: String
    REQUIRED: True
  - TITLE: VER
    TYPE: SingleChoice(T, I, A, D, R)
    REQUIRED: True
  - TITLE: STATUS
    TYPE: SingleChoice(Draft, Implemented, Verified, Deprecated)
    REQUIRED: True
  - TITLE: ISSUE
    TYPE: String
    REQUIRED: False
  RELATIONS:
  - TYPE: Parent
  - TYPE: Child
    ROLE: Replaces
    REVERSE_ROLE: Replaced by
"""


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


def convert(text):
    """The SDoc of one area file. Raises RowError for a line or a row that cannot go over (README)."""
    title, opening, rows = parse(text)
    check(rows)
    known = {uid for uid, _, _, _, _ in rows}
    out = [f"[DOCUMENT]\nTITLE: {title}\nOPTIONS:\n  MARKUP: Markdown\n\n{GRAMMAR}"]
    if opening:
        out.append("\n[TEXT]\n" + multiline("STATEMENT", opening))
    for uid, statement, ver, status, _ in rows:
        part = f"\n[REQUIREMENT]\nUID: {uid}\n" + multiline("STATEMENT", statement)
        part += f"VER: {ver}\nSTATUS: {status}\n"
        issue = issues(statement)
        if issue:
            part += f"ISSUE: {issue}\n"
        rels = relations(statement, known)
        if rels:
            part += "RELATIONS:\n"
            for kind, value, role in rels:
                part += f"- TYPE: {kind}\n  VALUE: {value}\n"
                if role:
                    part += f"  ROLE: {role}\n"
        out.append(part)
    return "".join(out)


def main(argv):
    if len(argv) != 1:
        sys.stderr.write(USAGE)
        return 2
    try:
        with open(argv[0], encoding="utf-8") as f:
            text = f.read()
    except OSError as e:
        sys.stderr.write(f"to_sdoc: {e}\n")
        return 1
    try:
        sdoc = convert(text)
    except RowError as e:
        sys.stderr.write(f"to_sdoc: {e}\n")
        return 1
    sys.stdout.write(sdoc)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
