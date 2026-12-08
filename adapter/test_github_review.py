"""The tests of the review adapter (#686), from recorded answers of a fake gh: python3 -m unittest discover -s adapter

The script is called as `main(argv, stdin, stdout, stderr, run)` and returns its exit status. `run(args, input=None,
env=None)` is how it calls `gh`: `args` the whole command, starting with "gh"; `input` the text on its standard input;
`env` the variables to set on top of the script's own (GH_TOKEN for fa1k3n-bot), or None. It returns
`(returncode, stdout, stderr)`. The tests give a fake `run`: no real gh, no network.
"""

import io
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import github_review as gr  # noqa: E402

REPO = "fa1k3n/watchbill"
CHANGE = "42"
BOT = "fa1k3n-bot"
BOT_TOKEN = "gho_bot_token_for_tests"
HEAD = "0123456789abcdef0123456789abcdef01234567"

# The flags of `gh api` that take a value.
API_VALUE_FLAGS = {
    "-X", "--method", "-H", "--header", "-f", "--raw-field", "-F", "--field", "--input",
    "-q", "--jq", "-t", "--template", "--hostname", "--cache", "-p", "--preview",
}


class Call:
    def __init__(self, args, input, env):
        self.args = args
        self.input = input
        self.env = env
        self.method = None
        self.path = None
        self.body = None


class FakeGh:
    """A fake gh: answers what the script asks from recorded JSON, and records every call."""

    def __init__(self):
        self.calls = []
        self.unknown = []
        self.token = (0, BOT_TOKEN + "\n", "")
        self.head = (0, HEAD + "\n", "")
        # GET answers: path -> list of pages, each a list of objects.
        self.pages = {}
        # GET failures: path -> (code, out, err).
        self.get_fail = {}
        # POST answers: path -> (code, out, err); default success.
        self.post_result = {}
        self.comment_result = (0, f"https://github.com/{REPO}/pull/{CHANGE}#issuecomment-1\n", "")
        self.next_id = 9000

    def __call__(self, args, input=None, env=None):
        args = list(args)
        call = Call(args, input, dict(env or {}))
        self.calls.append(call)
        if not args or args[0] != "gh":
            return self._unknown(call)
        words = args[1:]
        if words[:2] == ["auth", "token"]:
            if "--user" in words and words[words.index("--user") + 1] == BOT:
                return self.token
            return self._unknown(call)
        if words[:2] == ["pr", "view"]:
            if CHANGE in words and self._repo_given(words) and "headRefOid" in " ".join(words):
                return self.head
            return self._unknown(call)
        if words[:2] == ["pr", "comment"]:
            if CHANGE in words and self._repo_given(words):
                return self.comment_result
            return self._unknown(call)
        if words[:1] == ["api"]:
            return self._api(call, words[1:])
        return self._unknown(call)

    @staticmethod
    def _repo_given(words):
        return ("--repo" in words and words[words.index("--repo") + 1] == REPO) or (
            "-R" in words and words[words.index("-R") + 1] == REPO
        ) or f"--repo={REPO}" in words

    def _unknown(self, call):
        self.unknown.append(call.args)
        return (1, "", "fake gh: a call it does not know\n")

    def _api(self, call, words):
        method = None
        path = None
        fields = {}
        flags = set()
        i = 0
        while i < len(words):
            word = words[i]
            if word.startswith("--") and "=" in word:
                name, value = word.split("=", 1)
                words_value = value
                i += 1
            elif word in API_VALUE_FLAGS:
                name, words_value = word, words[i + 1]
                i += 2
            elif word.startswith("-"):
                flags.add(word)
                i += 1
                continue
            else:
                if path is None:
                    path = word
                i += 1
                continue
            if name in ("-X", "--method"):
                method = words_value.upper()
            elif name in ("-f", "--raw-field", "-F", "--field"):
                key, value = words_value.split("=", 1)
                fields[key] = value
            elif name == "--input":
                flags.add("--input")
            elif name in ("-q", "--jq", "-t", "--template"):
                # The fake answers raw JSON only.
                return self._unknown(call)
        if path is None:
            return self._unknown(call)
        path = path.lstrip("/").split("?", 1)[0]
        if method is None:
            method = "POST" if fields or "--input" in flags else "GET"
        call.method = method
        call.path = path
        if method == "GET":
            if path in self.get_fail:
                return self.get_fail[path]
            if path not in self.pages:
                return self._unknown(call)
            pages = self.pages[path]
            if "--paginate" not in flags:
                pages = pages[:1]
            if "--slurp" in flags:
                return (0, json.dumps(pages), "")
            return (0, "".join(json.dumps(page) for page in pages), "")
        if method == "POST":
            if "--input" in flags:
                call.body = json.loads(call.input)
            else:
                call.body = fields
            if path in self.post_result:
                return self.post_result[path]
            self.next_id += 1
            return (0, json.dumps({"id": self.next_id}), "")
        return self._unknown(call)

    # What the tests look at.
    def posts(self, path):
        return [call for call in self.calls if call.method == "POST" and call.path == path]

    def pr_comments(self):
        return [call for call in self.calls if call.args[1:3] == ["pr", "comment"]]

    def review_posts(self):
        return self.posts(f"repos/{REPO}/pulls/{CHANGE}/reviews")

    def replies(self):
        prefix = f"repos/{REPO}/pulls/{CHANGE}/comments/"
        return [
            call for call in self.calls
            if call.method == "POST" and call.path and call.path.startswith(prefix) and call.path.endswith("/replies")
        ]


def run_main(test, gh, argv, text=""):
    stdout = io.StringIO()
    stderr = io.StringIO()
    status = gr.main(argv, io.StringIO(text), stdout, stderr, gh)
    test.assertEqual(gh.unknown, [], "the script made a call the fake gh does not know")
    return status, stdout.getvalue(), stderr.getvalue()


def post(test, gh, text):
    return run_main(test, gh, ["post", CHANGE, "--repo", REPO], text)


# The pull request's diff, in two pages.
PATCH_A = (
    "@@ -10,3 +10,4 @@ fn bound()\n"
    " let a = 1;\n"
    "-let b = 2;\n"
    "+let b = 3;\n"
    "+let c = 4;\n"
    " let d = 5;\n"
    "@@ -50,2 +51,2 @@\n"
    " x\n"
    "-y\n"
    "+z\n"
    "\\ No newline at end of file"
)
PATCH_B = "@@ -0,0 +1,3 @@\n+one\n+two\n+three"
FILES_PAGES = [
    [
        {"filename": "src/a.rs", "status": "modified", "patch": PATCH_A},
        {"filename": "assets/logo.png", "status": "added"},
    ],
    [
        {"filename": "docs/b.md", "status": "added", "patch": PATCH_B},
    ],
]

REVIEW = (
    "[reviewer] 209 round 1 f1 f2 f3 f4 f5\n"
    "What was looked at: the diff of #209.\n"
    "\n"
    "1. must src/a.rs:12: the bound is off by one.\n"
    "   It reads past the end.\n"
    "\n"
    "   Suggested: use `<`.\n"
    "2. note `docs/b.md:3` says colour twice.\n"
    "3. must src/a.rs:40: a line the diff does not show.\n"
    "4. note The tests are slow; no file is named.\n"
    "5. must src/c.rs:7: a file the pull request does not change.\n"
    "\n"
    "Run: cargo test.\n"
)

FINDING_1 = "1. must src/a.rs:12: the bound is off by one.\n   It reads past the end.\n\n   Suggested: use `<`."
FINDING_2 = "2. note `docs/b.md:3` says colour twice."


def reviewer_gh():
    gh = FakeGh()
    gh.pages[f"repos/{REPO}/pulls/{CHANGE}/files"] = FILES_PAGES
    return gh


class Findings(unittest.TestCase):
    def test_findings_are_read_as_wb_reads_them(self):
        found = gr.findings_in(REVIEW)
        self.assertEqual([(n, level) for n, level, _ in found],
                         [(1, "must"), (2, "note"), (3, "must"), (4, "note"), (5, "must")])
        self.assertEqual(found[0][2].rstrip("\n"), FINDING_1)

    def test_a_finding_ends_at_a_line_that_is_not_indented(self):
        found = gr.findings_in("1. must a.rs:1: x\n   more\nnot part of it\n   nor this\n")
        self.assertEqual(found[0][2].rstrip("\n"), "1. must a.rs:1: x\n   more")

    def test_a_line_in_another_form_is_no_finding(self):
        text = "01. must a\n1. fixed\n1.must b\n1. mustard c\n- 1. must d\n2. open e.rs:1: still\n"
        self.assertEqual([(n, level) for n, level, _ in gr.findings_in(text)], [(2, "open")])

    def test_a_number_written_twice_is_a_finding_once_as_first_written(self):
        found = gr.findings_in("1. must first\n1. note second\n")
        self.assertEqual([(n, level, t.rstrip("\n")) for n, level, t in found], [(1, "must", "1. must first")])


class RightLines(unittest.TestCase):
    def test_the_lines_of_the_new_file_shown_in_the_hunks(self):
        self.assertEqual(gr.right_lines(PATCH_A), {10, 11, 12, 13, 51, 52})

    def test_a_line_removed_only_is_not_on_the_right(self):
        self.assertEqual(gr.right_lines("@@ -5,2 +5,1 @@\n-gone\n kept"), {5})

    def test_no_patch_shows_no_line(self):
        self.assertEqual(gr.right_lines(""), set())


class Reviewer(unittest.TestCase):
    def test_a_reviewers_round_is_one_review_by_the_bot_at_the_head_with_state_comment(self):
        gh = reviewer_gh()
        status, _, _ = post(self, gh, REVIEW)
        self.assertEqual(status, 0)
        reviews = gh.review_posts()
        self.assertEqual(len(reviews), 1)
        review = reviews[0]
        self.assertEqual(review.env.get("GH_TOKEN"), BOT_TOKEN)
        self.assertEqual(review.body.get("event"), "COMMENT")
        self.assertEqual(review.body.get("commit_id"), HEAD)
        self.assertEqual(gh.pr_comments(), [])

    def test_the_reviews_body_is_the_whole_text_unchanged(self):
        gh = reviewer_gh()
        post(self, gh, REVIEW)
        self.assertEqual(gh.review_posts()[0].body.get("body"), REVIEW)

    def test_a_finding_on_a_line_shown_in_the_diff_is_a_line_comment_first_line_its_number_and_level(self):
        gh = reviewer_gh()
        post(self, gh, REVIEW)
        comments = gh.review_posts()[0].body.get("comments", [])
        by_path = {(c["path"], c["line"]): c for c in comments}
        first = by_path[("src/a.rs", 12)]
        self.assertEqual(first.get("side"), "RIGHT")
        self.assertEqual(first["body"].rstrip("\n"), "f1 **must**\n" + FINDING_1)

    def test_the_files_of_the_diff_are_read_from_every_page(self):
        gh = reviewer_gh()
        post(self, gh, REVIEW)
        comments = gh.review_posts()[0].body.get("comments", [])
        by_path = {(c["path"], c["line"]): c for c in comments}
        second = by_path[("docs/b.md", 3)]
        self.assertEqual(second.get("side"), "RIGHT")
        self.assertEqual(second["body"].rstrip("\n"), "f2 **note**\n" + FINDING_2)

    def test_a_finding_on_no_line_of_the_diff_stays_in_the_body_only(self):
        gh = reviewer_gh()
        post(self, gh, REVIEW)
        comments = gh.review_posts()[0].body.get("comments", [])
        self.assertEqual(sorted((c["path"], c["line"]) for c in comments), [("docs/b.md", 3), ("src/a.rs", 12)])
        firsts = [c["body"].split("\n", 1)[0] for c in comments]
        self.assertNotIn("f3 **must**", firsts)
        self.assertNotIn("f4 **note**", firsts)
        self.assertNotIn("f5 **must**", firsts)

    def test_a_finding_still_open_in_round_two_is_a_line_comment_marked_open(self):
        gh = reviewer_gh()
        text = "[reviewer] 209 round 2 f6\n1. fixed\n6. open src/a.rs:51: still off.\n"
        post(self, gh, text)
        comments = gh.review_posts()[0].body.get("comments", [])
        self.assertEqual(len(comments), 1)
        self.assertEqual((comments[0]["path"], comments[0]["line"]), ("src/a.rs", 51))
        self.assertEqual(comments[0]["body"].rstrip("\n"), "f6 **open**\n6. open src/a.rs:51: still off.")

    def test_a_round_with_no_findings_is_a_review_with_no_line_comment(self):
        gh = reviewer_gh()
        text = "[reviewer] 209 round 1\nNothing found.\n"
        status, _, _ = post(self, gh, text)
        self.assertEqual(status, 0)
        review = gh.review_posts()[0]
        self.assertEqual(review.body.get("body"), text)
        self.assertEqual(review.body.get("comments", []), [])

    def test_with_no_token_of_the_bot_the_whole_text_is_posted_as_one_comment(self):
        gh = reviewer_gh()
        gh.token = (1, "", "no oauth token found for github.com account fa1k3n-bot\n")
        status, _, _ = post(self, gh, REVIEW)
        self.assertEqual(status, 0)
        self.assertEqual(gh.review_posts(), [])
        comments = gh.pr_comments()
        self.assertEqual(len(comments), 1)
        self.assertEqual(comments[0].input, REVIEW)

    def test_a_review_github_refuses_is_posted_whole_as_one_comment(self):
        gh = reviewer_gh()
        gh.post_result[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (
            1, "", "gh: Unprocessable Entity (HTTP 422): pull_request_review_thread.line must be part of the diff\n")
        status, _, _ = post(self, gh, REVIEW)
        self.assertEqual(status, 0)
        comments = gh.pr_comments()
        self.assertEqual(len(comments), 1)
        self.assertEqual(comments[0].input, REVIEW)

    def test_with_no_head_commit_the_whole_text_is_posted_as_one_comment(self):
        gh = reviewer_gh()
        gh.head = (1, "", "no pull requests found\n")
        status, _, _ = post(self, gh, REVIEW)
        self.assertEqual(status, 0)
        self.assertEqual(gh.review_posts(), [])
        self.assertEqual([c.input for c in gh.pr_comments()], [REVIEW])

    def test_the_fallback_comment_is_not_posted_as_the_bot(self):
        gh = reviewer_gh()
        gh.post_result[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (1, "", "HTTP 422\n")
        post(self, gh, REVIEW)
        self.assertNotEqual(gh.pr_comments()[0].env.get("GH_TOKEN"), BOT_TOKEN)

    def test_a_text_that_lands_nowhere_ends_non_zero_and_says_why(self):
        gh = reviewer_gh()
        gh.post_result[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (1, "", "HTTP 422\n")
        gh.comment_result = (1, "", "HTTP 502\n")
        status, _, err = post(self, gh, REVIEW)
        self.assertNotEqual(status, 0)
        self.assertNotEqual(err.strip(), "")

    # A POST of the review that fails with no refusal of GitHub (a 502, a timeout) may still have landed (#698, f2).
    def test_a_review_that_failed_but_landed_is_not_posted_again_as_a_comment(self):
        gh = reviewer_gh()
        gh.post_result[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (1, "", "gh: Bad Gateway (HTTP 502)\n")
        gh.pages[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = [[
            {"id": 7, "user": {"login": "someone"}, "body": REVIEW, "submitted_at": "2026-12-01T10:00:00Z"},
            {"id": 8, "user": {"login": BOT}, "body": REVIEW, "submitted_at": "2026-12-01T10:00:01Z"},
        ]]
        status, _, _ = post(self, gh, REVIEW)
        self.assertEqual(status, 0)
        self.assertEqual(gh.pr_comments(), [])

    def test_a_review_that_failed_and_did_not_land_is_posted_whole_as_one_comment(self):
        gh = reviewer_gh()
        gh.post_result[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (1, "", "gh: Bad Gateway (HTTP 502)\n")
        gh.pages[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = [[
            {"id": 7, "user": {"login": "someone"}, "body": REVIEW, "submitted_at": "2026-12-01T10:00:00Z"},
            {"id": 8, "user": {"login": BOT}, "body": "[reviewer] 209 round 0\n", "submitted_at": "2026-12-01T10:00:01Z"},
        ]]
        status, _, _ = post(self, gh, REVIEW)
        self.assertEqual(status, 0)
        self.assertEqual([c.input for c in gh.pr_comments()], [REVIEW])

    def test_a_review_that_failed_where_the_reviews_cannot_be_read_is_posted_whole_as_one_comment(self):
        gh = reviewer_gh()
        gh.post_result[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (1, "", "context deadline exceeded\n")
        gh.get_fail[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (1, "", "gh: Bad Gateway (HTTP 502)\n")
        status, _, _ = post(self, gh, REVIEW)
        self.assertEqual(status, 0)
        self.assertEqual([c.input for c in gh.pr_comments()], [REVIEW])


FIXER = (
    "[fixer] 209 round 1\n"
    "209.review.f1: fixup abc1234 the bound is fixed\n"
    "209.review.f2: reason: docs/b.md:3 is right as written.\n"
    "beyond: 209.review.f1 abc1234 src/other.rs\n"
    "209.review.f10: reason: not ours\n"
    "209.review.f3: reason: no thread holds it\n"
    "commit: deadbeef\n"
)


def thread(id, body, login=BOT, at="2026-12-01T10:00:00Z", reply_to=None):
    comment = {"id": id, "body": body, "user": {"login": login}, "created_at": at, "path": "src/a.rs", "line": 12}
    if reply_to is not None:
        comment["in_reply_to_id"] = reply_to
    return comment


def fixer_gh():
    gh = FakeGh()
    gh.pages[f"repos/{REPO}/pulls/{CHANGE}/comments"] = [
        [
            thread(501, "f1 **must**\n1. must src/a.rs:12: old round", at="2026-12-01T10:00:00Z"),
            thread(502, "f1 **must** a reply in the thread", at="2026-12-01T11:00:00Z", reply_to=501),
            thread(503, "f1 **must**\n1. must src/a.rs:12: the bound", at="2026-12-02T10:00:00Z"),
            thread(504, "f2 **note**\n2. note by someone else", login="someone", at="2026-12-02T10:00:00Z"),
        ],
        [
            thread(505, "f10 **note**\n10. note src/a.rs:11: x", at="2026-12-02T10:00:00Z"),
        ],
    ]
    return gh


def reply_to(call):
    return int(call.path.split("/")[-2])


class Fixer(unittest.TestCase):
    def test_each_named_finding_with_a_thread_gets_one_reply_in_its_latest_thread(self):
        gh = fixer_gh()
        status, _, _ = post(self, gh, FIXER)
        self.assertEqual(status, 0)
        self.assertEqual(sorted(reply_to(call) for call in gh.replies()), [503, 505])

    def test_a_reply_holds_the_lines_that_name_its_finding_and_no_other(self):
        gh = fixer_gh()
        post(self, gh, FIXER)
        bodies = {reply_to(call): call.body.get("body") for call in gh.replies()}
        self.assertEqual(bodies[503].rstrip("\n").split("\n"), [
            "209.review.f1: fixup abc1234 the bound is fixed",
            "beyond: 209.review.f1 abc1234 src/other.rs",
        ])
        self.assertEqual(bodies[505].rstrip("\n").split("\n"), ["209.review.f10: reason: not ours"])

    def test_the_fixers_text_is_posted_whole_as_one_comment_after_the_replies(self):
        gh = fixer_gh()
        post(self, gh, FIXER)
        comments = gh.pr_comments()
        self.assertEqual([c.input for c in comments], [FIXER])
        self.assertIs(gh.calls[-1], comments[0])

    def test_the_replies_and_the_comment_are_not_posted_as_the_bot(self):
        gh = fixer_gh()
        post(self, gh, FIXER)
        for call in gh.replies() + gh.pr_comments():
            self.assertNotEqual(call.env.get("GH_TOKEN"), BOT_TOKEN)
        self.assertEqual(gh.review_posts(), [])

    def test_a_reply_that_fails_stops_neither_the_others_nor_the_comment(self):
        gh = fixer_gh()
        gh.post_result[f"repos/{REPO}/pulls/{CHANGE}/comments/503/replies"] = (1, "", "HTTP 500\n")
        status, _, _ = post(self, gh, FIXER)
        self.assertEqual(status, 0)
        self.assertEqual(sorted(reply_to(call) for call in gh.replies()), [503, 505])
        self.assertEqual([c.input for c in gh.pr_comments()], [FIXER])

    def test_threads_that_cannot_be_read_still_leave_the_comment(self):
        gh = fixer_gh()
        gh.get_fail[f"repos/{REPO}/pulls/{CHANGE}/comments"] = (1, "", "HTTP 502\n")
        status, _, _ = post(self, gh, FIXER)
        self.assertEqual(status, 0)
        self.assertEqual([c.input for c in gh.pr_comments()], [FIXER])

    def test_a_fixers_comment_that_fails_ends_non_zero_and_says_why(self):
        gh = fixer_gh()
        gh.comment_result = (1, "", "HTTP 502\n")
        status, _, err = post(self, gh, FIXER)
        self.assertNotEqual(status, 0)
        self.assertNotEqual(err.strip(), "")


class Other(unittest.TestCase):
    def test_any_other_text_is_posted_whole_as_one_comment(self):
        for text in (
            "[checkout] 209 abc1234\n",
            "[questions] 209\n1. (person) Which file?\n",
            "no first line wb writes\n1. must src/a.rs:12: looks like a finding\n",
        ):
            with self.subTest(text=text):
                gh = reviewer_gh()
                status, _, _ = post(self, gh, text)
                self.assertEqual(status, 0)
                self.assertEqual(gh.review_posts(), [])
                self.assertEqual(gh.replies(), [])
                self.assertEqual([c.input for c in gh.pr_comments()], [text])

    def test_another_text_that_lands_nowhere_ends_non_zero_and_says_why(self):
        gh = FakeGh()
        gh.comment_result = (1, "", "HTTP 502\n")
        status, _, err = post(self, gh, "[checkout] 209 abc1234\n")
        self.assertNotEqual(status, 0)
        self.assertNotEqual(err.strip(), "")


ISSUE_COMMENTS = [
    [
        {"id": 1, "body": "[checkout] 209 abc\nmore", "created_at": "2026-12-01T09:00:00Z"},
        {"id": 2, "body": "[fixer] 209 round 1\n209.review.f1: fixup x", "created_at": "2026-12-01T12:00:00Z"},
    ],
    [
        {"id": 3, "body": "[questions] 209\n1. (person) Why?", "created_at": "2026-12-01T14:00:00Z"},
    ],
]
REVIEWS = [
    [
        {"id": 11, "body": "[reviewer] 209 round 1 f1\n1. must src/a.rs:12: x", "state": "COMMENTED",
         "submitted_at": "2026-12-01T10:00:00Z"},
        {"id": 12, "body": "", "state": "APPROVED", "submitted_at": "2026-12-01T11:00:00Z"},
    ],
    [
        {"id": 13, "body": "[reviewer] 209 round 2\n1. fixed", "state": "COMMENTED",
         "submitted_at": "2026-12-01T13:00:00Z"},
    ],
]


def reading_gh():
    gh = FakeGh()
    gh.pages[f"repos/{REPO}/issues/{CHANGE}/comments"] = ISSUE_COMMENTS
    gh.pages[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = REVIEWS
    return gh


class Reading(unittest.TestCase):
    def test_bodies_gives_comments_and_review_bodies_oldest_first_each_ended_by_a_nul(self):
        gh = reading_gh()
        status, out, _ = run_main(self, gh, ["bodies", CHANGE, "--repo", REPO])
        self.assertEqual(status, 0)
        self.assertEqual(out, "".join(body + "\0" for body in [
            "[checkout] 209 abc\nmore",
            "[reviewer] 209 round 1 f1\n1. must src/a.rs:12: x",
            "[fixer] 209 round 1\n209.review.f1: fixup x",
            "[reviewer] 209 round 2\n1. fixed",
            "[questions] 209\n1. (person) Why?",
        ]))

    def test_lines_gives_the_first_line_of_each_oldest_first_one_to_a_line(self):
        gh = reading_gh()
        status, out, _ = run_main(self, gh, ["lines", CHANGE, "--repo", REPO])
        self.assertEqual(status, 0)
        self.assertEqual(out, (
            "[checkout] 209 abc\n"
            "[reviewer] 209 round 1 f1\n"
            "[fixer] 209 round 1\n"
            "[reviewer] 209 round 2\n"
            "[questions] 209\n"
        ))

    def test_reading_that_fails_ends_non_zero_and_says_why(self):
        for word in ("bodies", "lines"):
            with self.subTest(word=word):
                gh = reading_gh()
                gh.get_fail[f"repos/{REPO}/pulls/{CHANGE}/reviews"] = (1, "", "HTTP 502\n")
                status, out, err = run_main(self, gh, [word, CHANGE, "--repo", REPO])
                self.assertNotEqual(status, 0)
                self.assertNotEqual(err.strip(), "")


class Usage(unittest.TestCase):
    def test_a_word_it_does_not_know_ends_2(self):
        status, _, err = run_main(self, FakeGh(), ["send", CHANGE, "--repo", REPO])
        self.assertEqual(status, 2)
        self.assertNotEqual(err.strip(), "")

    def test_no_repository_given_ends_2(self):
        gh = FakeGh()
        status, _, err = run_main(self, gh, ["lines", CHANGE])
        self.assertEqual(status, 2)
        self.assertNotEqual(err.strip(), "")
        self.assertEqual(gh.calls, [])

    def test_no_change_given_ends_2(self):
        gh = FakeGh()
        status, _, _ = run_main(self, gh, ["post", "--repo", REPO], "text\n")
        self.assertEqual(status, 2)
        self.assertEqual(gh.calls, [])


if __name__ == "__main__":
    unittest.main()
