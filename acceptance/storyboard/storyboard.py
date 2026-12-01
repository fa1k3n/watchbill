"""The storyboard (#506, #507): each story's state from its acceptance tests, a page, and a pill for each named release.

    python3 storyboard.py <releases.tsv> <stories.tsv> <output.xml> <out> <run>

It reads the releases (`<milestone>\t<name>\t<purpose>`), the stories (`<number>\t<open|closed>\t<milestone>\t<title>`)
and Robot Framework's `output.xml`, where each test carries the tag `story-<number>`, and `ongoing` while what it tests
is not built. It writes `index.html`, `stories.json` and `pills/<milestone>.json` and `pills/failing.json`, in the form
of shields.io's endpoint. Ends with 0, with 1 where a test fails that is not ongoing, and with 2 when used wrongly.
Python's standard library only; it reaches nothing, and keeps nothing between runs.
"""

import html
import json
import os
import sys
import xml.etree.ElementTree as ElementTree
from dataclasses import dataclass, field

PASSED, ONGOING, ONGOING_GREEN, FAILED = "passed", "ongoing", "passes, still ongoing", "failed"

ACCEPTED, GREEN_OPEN, STORY_ONGOING, STORY_FAILING, NO_TEST = (
    "accepted",
    "green, still open",
    "ongoing",
    "failing",
    "no test yet",
)

CLASSES = {
    ACCEPTED: "ok",
    GREEN_OPEN: "odd",
    STORY_ONGOING: "red",
    STORY_FAILING: "reg",
    NO_TEST: "none",
}


@dataclass
class Release:
    milestone: str
    name: str
    purpose: str

    def label(self):
        short = self.milestone[:-2] if self.milestone.endswith(".0") else self.milestone
        return f"{self.name} ({short})"


@dataclass
class Test:
    name: str
    outcome: str


@dataclass
class Story:
    number: int
    open: bool
    milestone: str
    title: str
    tests: list = field(default_factory=list)


def _rows(text, width, what):
    for index, line in enumerate(text.splitlines(), start=1):
        if not line.strip():
            continue
        fields = line.split("\t")
        if len(fields) != width:
            raise ValueError(f"{what}, line {index}: {width} fields, separated by tabs: {line!r}")
        yield index, fields


def parse_releases(text):
    releases = []
    for index, fields in _rows(text, 3, "releases"):
        if not all(fields):
            raise ValueError(f"releases, line {index}: a field is empty")
        releases.append(Release(*fields))
    return releases


def parse_stories(text):
    stories = []
    for index, (number, state, milestone, title) in _rows(text, 4, "stories"):
        if not number.isdigit():
            raise ValueError(f"stories, line {index}: {number!r} is not the number of an issue")
        if state not in ("open", "closed"):
            raise ValueError(f"stories, line {index}: {state!r} is neither open nor closed")
        stories.append(Story(int(number), state == "open", milestone, title))
    return stories


def parse_output(text):
    """The tests of Robot Framework's output.xml, as {story number: [Test]}, and the tests that name no story."""
    root = ElementTree.fromstring(text)
    by_story, orphans = {}, []
    for test in root.iter("test"):
        tags = [tag.text or "" for tag in test.findall("tag")]
        status = test.find("status")
        passed = status is not None and status.get("status") == "PASS"
        ongoing = "ongoing" in tags
        if passed:
            outcome = ONGOING_GREEN if ongoing else PASSED
        else:
            outcome = ONGOING if ongoing else FAILED
        found = Test(test.get("name", ""), outcome)
        numbers = [int(tag[len("story-") :]) for tag in tags if tag.startswith("story-") and tag[6:].isdigit()]
        if not numbers:
            orphans.append(found)
        for number in numbers:
            by_story.setdefault(number, []).append(found)
    return by_story, orphans


def attach(stories, by_story):
    for story in stories:
        story.tests = by_story.get(story.number, [])
    return stories


def state(story):
    outcomes = [test.outcome for test in story.tests]
    if not outcomes:
        return NO_TEST
    if FAILED in outcomes:
        return STORY_FAILING
    if ONGOING in outcomes:
        return STORY_ONGOING
    return GREEN_OPEN if story.open else ACCEPTED


def _endpoint(label, message, color):
    return json.dumps({"schemaVersion": 1, "label": label, "message": message, "color": color}) + "\n"


def pill(release, stories):
    mine = [story for story in stories if story.milestone == release.milestone]
    if not mine:
        return _endpoint(release.label(), "no stories", "lightgrey")
    states = [state(story) for story in mine]
    accepted = states.count(ACCEPTED)
    message = f"{accepted} of {len(mine)} accepted"
    if STORY_FAILING in states:
        color = "red"
    elif accepted == len(mine):
        color = "brightgreen"
    else:
        color = "orange"
    return _endpoint(release.label(), message, color)


def failing_pill(stories):
    count = sum(1 for story in stories if state(story) == STORY_FAILING)
    return _endpoint("failing", "none" if count == 0 else str(count), "brightgreen" if count == 0 else "red")


def states_json(stories):
    lines = []
    for story in stories:
        lines.append(
            json.dumps(
                {
                    "number": story.number,
                    "milestone": story.milestone,
                    "open": story.open,
                    "state": state(story),
                    "tests": [{"name": test.name, "outcome": test.outcome} for test in story.tests],
                }
            )
        )
    return "".join(line + "\n" for line in lines)


MARKS = {PASSED: "✓", ONGOING: "✗ ongoing", ONGOING_GREEN: "✓ passes: take the tag ongoing off", FAILED: "✗ failed"}


def page(releases, stories, orphans, run, log="robot/log.html"):
    e = html.escape
    out = [HEAD, f'<h1>Watchbill: the named releases</h1>\n<p class="sub">{e(run)} · <a href="{e(log)}">the log of the tests</a> · rebuilt each night; nothing is kept</p>\n', LEGEND]
    for release in releases:
        mine = sorted((story for story in stories if story.milestone == release.milestone), key=lambda s: s.number)
        states = [state(story) for story in mine]
        out.append(
            f'<section><h2>{e(release.label())}: {e(release.purpose)}</h2>'
            f'<p class="count">{states.count(ACCEPTED)} of {len(mine)} accepted</p>\n'
        )
        if not mine:
            out.append('<p class="sub pad">No story yet.</p></section>\n')
            continue
        out.append('<div class="bar">')
        for name in (ACCEPTED, GREEN_OPEN, STORY_ONGOING, STORY_FAILING, NO_TEST):
            if states.count(name):
                out.append(f'<span class="{CLASSES[name]}" style="flex:{states.count(name)}"></span>')
        out.append("</div>\n<table>\n")
        for story, name in zip(mine, states):
            tests = " · ".join(f"{e(test.name)} {MARKS[test.outcome]}" for test in story.tests) or "no acceptance test yet"
            out.append(
                f'<tr><td class="n"><a href="https://github.com/Fa1k3n/watchbill/issues/{story.number}">#{story.number}</a></td>'
                f'<td>{e(story.title)}<div class="t">{tests}</div></td>'
                f'<td class="s"><span class="chip {CLASSES[name]}">{name}</span></td></tr>\n'
            )
        out.append("</table></section>\n")
    if orphans:
        names = " · ".join(e(test.name) for test in orphans)
        out.append(f'<p class="sub">Tests that name no story (tag <code>story-&lt;number&gt;</code>): {names}</p>\n')
    out.append("</body></html>\n")
    return "".join(out)


def main(argv):
    if len(argv) != 5:
        print("usage: storyboard.py <releases.tsv> <stories.tsv> <output.xml> <out> <run>", file=sys.stderr)
        return 2
    releases_path, stories_path, output_path, out, run = argv
    try:
        with open(releases_path, encoding="utf-8") as file:
            releases = parse_releases(file.read())
        with open(stories_path, encoding="utf-8") as file:
            stories = parse_stories(file.read())
        if os.path.exists(output_path):
            with open(output_path, encoding="utf-8") as file:
                by_story, orphans = parse_output(file.read())
        else:
            by_story, orphans = {}, []
    except (OSError, ValueError, ElementTree.ParseError) as error:
        print(f"storyboard: {error}", file=sys.stderr)
        return 2
    attach(stories, by_story)
    os.makedirs(os.path.join(out, "pills"), exist_ok=True)
    files = {"index.html": page(releases, stories, orphans, run), "stories.json": states_json(stories)}
    for release in releases:
        files[os.path.join("pills", f"{release.milestone}.json")] = pill(release, stories)
    files[os.path.join("pills", "failing.json")] = failing_pill(stories)
    for name, text in files.items():
        with open(os.path.join(out, name), "w", encoding="utf-8") as file:
            file.write(text)
    code = 0
    for story in stories:
        if state(story) == STORY_FAILING:
            failed = [test.name for test in story.tests if test.outcome == FAILED]
            print(f"failing: #{story.number} {story.title}: {', '.join(failed)}", file=sys.stderr)
            code = 1
    return code


HEAD = """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Watchbill: the named releases</title>
<style>
body{max-width:900px;margin:24px auto;padding:0 12px;font:15px/1.5 -apple-system,"Segoe UI",Helvetica,Arial,sans-serif;color:#1f2328}
h1{font-size:24px;margin:0}h2{font-size:17px;margin:0;padding:12px 16px;background:#f6f8fa;border-bottom:1px solid #d0d7de}
.sub,.count{color:#59636e;font-size:13px}.count{margin:6px 16px}.pad{padding:0 16px}
section{border:1px solid #d0d7de;border-radius:8px;margin:18px 0;overflow:hidden}
.bar{display:flex;height:8px;margin:0 16px 8px;border-radius:4px;overflow:hidden;background:#e6e9ed}
.bar .ok{background:#2da44e}.bar .odd{background:#d4a72c}.bar .red{background:#fb8f44}.bar .reg{background:#cf222e}.bar .none{background:#afb8c1}
table{width:100%;border-collapse:collapse;font-size:13.5px}td{padding:8px 16px;border-top:1px solid #eaeef2;vertical-align:top}
td.n{width:52px}td.s{width:150px;text-align:right}.t{color:#59636e;font-size:12px;margin-top:2px;word-break:break-word}a{color:#0969da;text-decoration:none}
.chip{display:inline-block;border-radius:10px;padding:1px 9px;font-size:11.5px;font-weight:600;white-space:nowrap}
.chip.ok{background:#dafbe1;color:#1a7f37}.chip.red{background:#fff1e5;color:#bc4c00}.chip.reg{background:#ffebe9;color:#cf222e}.chip.odd{background:#fff8c5;color:#9a6700}.chip.none{background:#eef0f3;color:#59636e}
</style></head><body>
"""

LEGEND = (
    '<p class="sub"><span class="chip ok">accepted</span> closed, every test passes · '
    '<span class="chip odd">green, still open</span> every test passes: look, it may be done · '
    '<span class="chip red">ongoing</span> a test of what is not built yet fails, as expected · '
    '<span class="chip reg">failing</span> a test that is not ongoing fails: it fails the night · '
    '<span class="chip none">no test yet</span> not ready for a release</p>\n'
)

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
