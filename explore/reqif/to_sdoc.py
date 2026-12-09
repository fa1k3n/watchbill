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
    """A row whose Ver or Status is not in its enumeration."""


def parse(text):
    """The title, the opening text, and the rows (uid, statement, ver, status) of an area file."""
    title, opening, rows = None, [], []
    in_table = False
    for line in text.splitlines():
        if title is None and line.startswith("# "):
            title = line[2:].strip()
            continue
        if line.startswith("|"):
            in_table = True
            m = re.match(rf"^\|\s*({ID})\s*\|(.*)\|([^|]*)\|([^|]*)\|\s*$", line)
            if m:
                uid, statement, ver, status = (g.strip() for g in m.groups())
                rows.append((uid, statement, ver, status))
            continue
        if title is not None and not in_table:
            opening.append(line)
    return title or "Requirements", "\n".join(opening).strip(), rows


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


def convert(text):
    """The SDoc of one area file. Raises RowError for a value out of its enumeration."""
    title, opening, rows = parse(text)
    for uid, _, ver, status in rows:
        if ver not in VER:
            raise RowError(f"{uid}: Ver {ver!r} is not one of {', '.join(VER)}")
        if status not in STATUS:
            raise RowError(f"{uid}: Status {status!r} is not one of {', '.join(STATUS)}")
    known = {uid for uid, _, _, _ in rows}
    out = [f"[DOCUMENT]\nTITLE: {title}\nOPTIONS:\n  MARKUP: Markdown\n\n{GRAMMAR}"]
    if opening:
        out.append("\n[TEXT]\n" + multiline("STATEMENT", opening))
    for uid, statement, ver, status in rows:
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
