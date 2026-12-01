"""The tests of the storyboard (#506, #507), from recorded inputs: python3 -m unittest discover -s acceptance/storyboard"""

import json
import os
import subprocess
import sys
import tempfile
import unittest

import storyboard as sb

RELEASES = "1.0.0\tEight bells\ttrust\n2.0.0\tDead reckoning\tsteering by the record\n"

STORIES = (
    "10\tclosed\t1.0.0\tSigned records\n"
    "11\topen\t1.0.0\tViews\n"
    "12\topen\t1.0.0\tResources\n"
    "13\topen\t1.0.0\tTiers & <usage>\n"
    "14\tclosed\t1.0.0\tPlans\n"
    "20\topen\t2.0.0\tExplorer\n"
)


def test_xml(name, tags, status):
    tag_lines = "".join(f"<tag>{tag}</tag>" for tag in tags)
    return (
        f'<test id="s1-t1" name="{name}" line="1"><kw name="Run Wb"><status status="PASS"/></kw>'
        f'{tag_lines}<status status="{status}" start="2026-12-01T00:00:00" elapsed="0.1"/></test>'
    )


OUTPUT = (
    '<?xml version="1.0" encoding="UTF-8"?><robot generator="Robot 7.5.1" rpa="false" schemaversion="5">'
    '<suite id="s1" name="Stories">'
    + test_xml("Signed", ["story-10"], "PASS")
    + test_xml("Views pass", ["story-11"], "PASS")
    + test_xml("Views fail", ["story-11"], "FAIL")
    + test_xml("Resources built", ["story-12"], "PASS")
    + test_xml("Resources to come", ["story-12", "ongoing"], "FAIL")
    + test_xml("Plans", ["story-14"], "PASS")
    + test_xml("Explorer, done early", ["story-20", "ongoing"], "PASS")
    + test_xml("No story", ["other"], "PASS")
    + "</suite></robot>"
)


def board():
    stories = sb.parse_stories(STORIES)
    by_story, orphans = sb.parse_output(OUTPUT)
    return sb.attach(stories, by_story), orphans


def story(number):
    return next(s for s in board()[0] if s.number == number)


class States(unittest.TestCase):
    def test_a_closed_story_whose_tests_all_pass_is_accepted(self):
        self.assertEqual(sb.state(story(10)), sb.ACCEPTED)

    def test_a_test_that_is_not_ongoing_and_fails_makes_its_story_failing(self):
        self.assertEqual(sb.state(story(11)), sb.STORY_FAILING)

    def test_an_ongoing_test_that_fails_makes_its_story_ongoing(self):
        self.assertEqual(sb.state(story(12)), sb.STORY_ONGOING)

    def test_a_story_with_no_test_has_no_test_yet(self):
        self.assertEqual(sb.state(story(13)), sb.NO_TEST)

    def test_an_open_story_whose_tests_all_pass_is_green_and_still_open(self):
        self.assertEqual(sb.state(story(20)), sb.GREEN_OPEN)
        self.assertEqual(story(20).tests[0].outcome, sb.ONGOING_GREEN)

    def test_an_ongoing_test_that_robot_skipped_on_failure_is_ongoing(self):
        output = OUTPUT.replace("</suite>", test_xml("Skipped", ["story-40", "ongoing"], "SKIP") + "</suite>")
        by_story, _ = sb.parse_output(output)
        self.assertEqual(by_story[40][0].outcome, sb.ONGOING)

    def test_a_test_that_names_no_story_is_set_apart(self):
        _, orphans = board()
        self.assertEqual([test.name for test in orphans], ["No story"])


class Pills(unittest.TestCase):
    def test_a_pill_counts_the_accepted_stories_and_is_red_when_one_is_failing(self):
        stories, _ = board()
        pill = json.loads(sb.pill(sb.parse_releases(RELEASES)[0], stories))
        self.assertEqual(pill["schemaVersion"], 1)
        self.assertEqual(pill["label"], "Eight bells (1.0)")
        self.assertEqual(pill["message"], "2 of 5 accepted")
        self.assertEqual(pill["color"], "red")

    def test_a_pill_is_blue_while_stories_are_open_and_green_when_all_are_accepted(self):
        stories, _ = board()
        release = sb.parse_releases(RELEASES)[1]
        self.assertEqual(json.loads(sb.pill(release, stories))["color"], "blue")
        done = sb.attach(sb.parse_stories("30\tclosed\t2.0.0\tDone\n"), {30: [sb.Test("t", sb.PASSED)]})
        self.assertEqual(json.loads(sb.pill(release, done)), {
            "schemaVersion": 1, "label": "Dead reckoning (2.0)", "message": "1 of 1 accepted", "color": "brightgreen"})

    def test_a_release_with_no_story_is_grey(self):
        pill = json.loads(sb.pill(sb.parse_releases(RELEASES)[1], []))
        self.assertEqual((pill["message"], pill["color"]), ("no stories", "lightgrey"))

    def test_the_failing_pill_counts_the_failing_stories(self):
        stories, _ = board()
        self.assertEqual(json.loads(sb.failing_pill(stories))["message"], "1")
        self.assertEqual(json.loads(sb.failing_pill([]))["message"], "none")


class Page(unittest.TestCase):
    def test_the_page_shows_each_release_its_stories_states_and_tests_and_escapes_them(self):
        stories, orphans = board()
        html = sb.page(sb.parse_releases(RELEASES), stories, orphans, "nightly 2026-12-01")
        self.assertTrue(html.startswith("<!doctype html>"))
        for word in ("Eight bells (1.0)", "Dead reckoning (2.0)", "accepted", "green, still open", "ongoing",
                     "failing", "no test yet", "take the tag ongoing off", "nightly 2026-12-01", "No story"):
            self.assertIn(word, html)
        self.assertIn("https://github.com/Fa1k3n/watchbill/issues/11", html)
        self.assertIn("Tiers &amp; &lt;usage&gt;", html)
        self.assertNotIn("<usage>", html)


class Inputs(unittest.TestCase):
    def test_a_line_of_the_stories_that_is_not_four_fields_is_refused_with_its_line(self):
        with self.assertRaisesRegex(ValueError, "line 1"):
            sb.parse_stories("10\topen\t1.0.0\n")
        with self.assertRaises(ValueError):
            sb.parse_stories("x\topen\t1.0.0\tT\n")
        with self.assertRaises(ValueError):
            sb.parse_stories("10\tmaybe\t1.0.0\tT\n")


class Program(unittest.TestCase):
    def run_board(self, stories, output):
        folder = tempfile.mkdtemp(prefix="storyboard-")
        for name, text in (("releases.tsv", RELEASES), ("stories.tsv", stories), ("output.xml", output)):
            with open(os.path.join(folder, name), "w", encoding="utf-8") as file:
                file.write(text)
        out = os.path.join(folder, "site")
        here = os.path.dirname(os.path.abspath(__file__))
        run = subprocess.run(
            [sys.executable, os.path.join(here, "storyboard.py"), *(os.path.join(folder, n) for n in
             ("releases.tsv", "stories.tsv", "output.xml")), out, "nightly"],
            capture_output=True, text=True)
        return run, out

    def test_the_program_writes_the_page_pills_and_states_and_ends_with_1_where_a_test_fails(self):
        run, out = self.run_board(STORIES, OUTPUT)
        self.assertEqual(run.returncode, 1, run.stderr)
        self.assertIn("#11", run.stderr)
        self.assertIn("Views fail", run.stderr)
        for name in ("index.html", "stories.json", "pills/1.0.0.json", "pills/2.0.0.json", "pills/failing.json"):
            self.assertTrue(os.path.exists(os.path.join(out, name)), name)
        with open(os.path.join(out, "stories.json"), encoding="utf-8") as file:
            states = [json.loads(line) for line in file]
        self.assertEqual(next(s for s in states if s["number"] == 11)["state"], "failing")

    def test_the_program_ends_with_0_where_nothing_fails_and_2_when_used_wrongly(self):
        run, _ = self.run_board("12\topen\t1.0.0\tR\n", OUTPUT)
        self.assertEqual(run.returncode, 0, run.stderr)
        here = os.path.dirname(os.path.abspath(__file__))
        wrong = subprocess.run([sys.executable, os.path.join(here, "storyboard.py"), "one"], capture_output=True, text=True)
        self.assertEqual(wrong.returncode, 2)
        self.assertIn("usage", wrong.stderr)


if __name__ == "__main__":
    unittest.main()
