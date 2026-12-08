"""The review adapter (#686): what `wb` posts on a pull request, put where GitHub shows a review.

    python3 adapter/github_review.py post <change> --repo <owner/name>     the text on standard input
    python3 adapter/github_review.py bodies <change> --repo <owner/name>   each body, then a NUL
    python3 adapter/github_review.py lines <change> --repo <owner/name>    the first line of each, one to a line

This is this repository's adapter, not part of `wb`, and not in the RPM: the patterns `change_comment`,
`change_comment_bodies` and `change_comments` of `.watchbill/watchbill.yml` name it. `wb` knows nothing of GitHub.

`post` reads the text's first line, as `wb` writes it. A reviewer's round, `[reviewer] <on> round <r> f1 f2 …`, is one
review by fa1k3n-bot with the state Comment, at the pull request's head commit: its body the whole text, and each
finding that names `path:line` of a line the diff shows a line comment on it, first line `f<n> **<level>**`. A fixer's
round, `[fixer] <on> round <r>`, is a reply in the thread of each finding it names, then the whole text as one comment.
Any other text is one comment. Where the review cannot be posted, the whole text is posted as one comment: nothing
`wb` gave is lost. Where its POST failed with no refusal (a 502, a timeout), the reviews are read first, and a review
by the bot that holds the whole text is not posted again. `bodies` and `lines` read the comments and the reviews' bodies, oldest first.

It calls `gh` as a process. Ends with 0 when it is done, 1 when the text landed nowhere or reading failed, and 2 when
used wrongly. Python's standard library only.
"""

import io
import json
import os
import re
import subprocess
import sys

BOT = "fa1k3n-bot"
LEVELS = ("must", "note", "open")
WORDS = ("post", "bodies", "lines")
USAGE = "usage: github_review.py post|bodies|lines <change> --repo <owner/name>"

REVIEWER = re.compile(r"\[reviewer\] (\S+) round (\d+)((?: f[1-9]\d*)*)")
FIXER = re.compile(r"\[fixer\] (\S+) round (\d+)")
# GitHub refused the request, so nothing of it landed: an answer of 4xx.
REFUSED = re.compile(r"\bHTTP 4\d\d\b")
HUNK = re.compile(r"@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@")
# A path and a line, `path:line`: at the start or after a space, a backtick, a quote or a bracket.
PLACE = re.compile(r"(?:^|(?<=[\s`'\"(\[]))([^\s`'\"()\[\]:]+):(\d+)(?![\d])")


def real_run(args, input=None, env=None):
    """Runs a command, `gh`, with `env` set on top of this script's own. Gives (returncode, stdout, stderr)."""
    whole = None if env is None else {**os.environ, **env}
    try:
        done = subprocess.run(args, input=input, capture_output=True, text=True, encoding="utf-8", env=whole)
    except OSError as why:
        return (127, "", f"{args[0]}: {why}\n")
    return (done.returncode, done.stdout, done.stderr)


# The findings, as `src/findings.rs` reads them.

def starts(line):
    """The number and the level of a line that starts a finding, `<n>. <level>`, or None."""
    digits, dot, rest = line.partition(". ")
    if not dot or not digits or not digits.isascii() or not digits.isdigit() or digits.startswith("0"):
        return None
    for level in LEVELS:
        if rest.startswith(level):
            after = rest[len(level):]
            if after == "" or after[0] in " :.\r":
                return (int(digits), level)
    return None


def numbered(line):
    """Whether a line is numbered as a finding or an outcome is, `<n>. ` then anything."""
    digits, dot, _ = line.partition(". ")
    return bool(dot) and digits != "" and digits.isascii() and digits.isdigit()


def findings_in(text):
    """The findings of a reviewer's text, in order, each (number, level, text): its line `<n>. <level>` and the lines
    indented under it. A blank line goes on with it only where an indented line follows. A number written twice is a
    finding once, as it was first written."""
    found = []
    current = None
    blanks = 0
    for line in text.split("\n"):
        line = line.rstrip("\r")
        start = starts(line)
        if start is not None:
            if current is not None:
                found.append(current)
            blanks = 0
            current = [start[0], start[1], line + "\n"]
            continue
        if current is None:
            continue
        if line.strip() == "":
            blanks += 1
            continue
        indented = line.startswith((" ", "\t"))
        bare = line.lstrip()
        if not indented or numbered(bare) or bare.startswith("#"):
            found.append(current)
            current = None
            blanks = 0
            continue
        current[2] += "\n" * blanks + line + "\n"
        blanks = 0
    if current is not None:
        found.append(current)
    kept = []
    for number, level, whole in found:
        if all(held[0] != number for held in kept):
            kept.append((number, level, whole))
    return kept


def right_lines(patch):
    """The lines of the new file that a patch's hunks show: the lines added and the lines around them."""
    shown = set()
    line = None
    for row in (patch or "").split("\n"):
        hunk = HUNK.match(row)
        if hunk:
            line = int(hunk.group(1))
            continue
        if line is None or row.startswith(("-", "\\")):
            continue
        if row.startswith(("+", " ")):
            shown.add(line)
            line += 1
    return shown


def places(line):
    """The `path:line` a finding's first line names, in order."""
    return [(match.group(1), int(match.group(2))) for match in PLACE.finditer(line)]


# Calling gh.

class Failed(Exception):
    pass


def api_list(run, repo_path):
    """Every item of a list GitHub gives, from every page."""
    code, out, err = run(["gh", "api", "--paginate", f"{repo_path}?per_page=100"])
    if code != 0:
        raise Failed(f"gh api {repo_path}: {err.strip() or 'failed'}")
    items = []
    decoder = json.JSONDecoder()
    at = 0
    try:
        while True:
            while at < len(out) and out[at].isspace():
                at += 1
            if at >= len(out):
                break
            page, at = decoder.raw_decode(out, at)
            items.extend(page if isinstance(page, list) else [page])
    except ValueError as why:
        raise Failed(f"gh api {repo_path}: not JSON: {why}")
    return items


def api_post(run, repo_path, body, env=None):
    code, out, err = run(["gh", "api", "--method", "POST", repo_path, "--input", "-"], input=json.dumps(body), env=env)
    if code != 0:
        raise Failed(f"gh api {repo_path}: {err.strip() or 'failed'}")
    return out


def comment(run, change, repo, text, stderr):
    """The whole text as one comment, from the account gh uses by default. Gives the exit status."""
    code, _, err = run(["gh", "pr", "comment", change, "--repo", repo, "--body-file", "-"], input=text)
    if code != 0:
        stderr.write(f"github_review.py: the text was not posted on {repo}#{change}: {err.strip() or 'gh failed'}\n")
        return 1
    return 0


# post

def review(run, change, repo, text):
    """A reviewer's round as one review by the bot. Raises Failed where it cannot be posted."""
    code, out, err = run(["gh", "auth", "token", "--user", BOT])
    token = out.strip()
    if code != 0 or not token:
        raise Failed(f"no token of {BOT}: {err.strip()}")
    code, out, err = run(["gh", "pr", "view", change, "--repo", repo, "--json", "headRefOid", "-q", ".headRefOid"])
    head = out.strip()
    if code != 0 or not head:
        raise Failed(f"no head commit: {err.strip()}")
    shown = {}
    for item in api_list(run, f"repos/{repo}/pulls/{change}/files"):
        shown[item.get("filename")] = right_lines(item.get("patch") or "")
    comments = []
    for number, level, whole in findings_in(text):
        first = whole.split("\n", 1)[0]
        for path, line in places(first):
            if line in shown.get(path, ()):
                comments.append({
                    "path": path,
                    "line": line,
                    "side": "RIGHT",
                    "body": f"f{number} **{level}**\n{whole}",
                })
                break
    body = {"commit_id": head, "body": text, "event": "COMMENT", "comments": comments}
    try:
        api_post(run, f"repos/{repo}/pulls/{change}/reviews", body, env={"GH_TOKEN": token})
    except Failed as why:
        if not REFUSED.search(str(why)) and landed(run, change, repo, text):
            return
        raise


def landed(run, change, repo, text):
    """Whether a review by the bot holds the whole text: a POST that failed with no refusal (a 502, a timeout) may
    still have landed. Where the reviews cannot be read, it did not, so that the text is posted as a comment."""
    try:
        reviews = api_list(run, f"repos/{repo}/pulls/{change}/reviews")
    except Failed:
        return False
    return any((item.get("user") or {}).get("login") == BOT and item.get("body") == text for item in reviews)


def names(line, on, number):
    """Whether a line names the finding `<on>.review.f<n>`."""
    return re.search(re.escape(f"{on}.review.f{number}") + r"(?!\d)", line) is not None


def replies(run, change, repo, on, text, stderr):
    """A reply in the thread of each finding the fixer's text names. A reply that fails stops none of the others."""
    named = []
    for match in re.finditer(re.escape(f"{on}.review.f") + r"([1-9]\d*)(?!\d)", text):
        number = int(match.group(1))
        if number not in named:
            named.append(number)
    if not named:
        return
    try:
        comments = api_list(run, f"repos/{repo}/pulls/{change}/comments")
    except Failed as why:
        stderr.write(f"github_review.py: the threads were not read, no reply is posted: {why}\n")
        return
    threads = {}
    for item in comments:
        if item.get("in_reply_to_id") is not None or (item.get("user") or {}).get("login") != BOT:
            continue
        head = (item.get("body") or "").split("\n", 1)[0]
        match = re.match(r"f([1-9]\d*) ", head)
        if not match:
            continue
        number = int(match.group(1))
        held = threads.get(number)
        if held is None or (item.get("created_at") or "") >= (held.get("created_at") or ""):
            threads[number] = item
    lines = text.split("\n")
    for number in named:
        thread = threads.get(number)
        if thread is None:
            continue
        said = [line for line in lines if names(line, on, number)]
        try:
            api_post(run, f"repos/{repo}/pulls/{change}/comments/{thread['id']}/replies",
                     {"body": "\n".join(said) + "\n"})
        except Failed as why:
            stderr.write(f"github_review.py: the reply on {on}.review.f{number} was not posted: {why}\n")


def post(run, change, repo, text, stderr):
    first = text.split("\n", 1)[0].rstrip("\r")
    if REVIEWER.fullmatch(first):
        try:
            review(run, change, repo, text)
            return 0
        except Failed as why:
            stderr.write(f"github_review.py: the review was not posted, so the text is posted as one comment: {why}\n")
            return comment(run, change, repo, text, stderr)
    fixer = FIXER.fullmatch(first)
    if fixer:
        replies(run, change, repo, fixer.group(1), text, stderr)
    return comment(run, change, repo, text, stderr)


# bodies, lines

def bodies(run, change, repo):
    """The bodies of the pull request's comments and of its reviews, oldest first; a review with no body is left out."""
    dated = []
    for item in api_list(run, f"repos/{repo}/issues/{change}/comments"):
        dated.append((item.get("created_at") or "", item.get("body") or ""))
    for item in api_list(run, f"repos/{repo}/pulls/{change}/reviews"):
        if item.get("body"):
            dated.append((item.get("submitted_at") or "", item["body"]))
    dated.sort(key=lambda pair: pair[0])
    return [body for _, body in dated]


def main(argv, stdin, stdout, stderr, run):
    word = argv[0] if argv else None
    repo = None
    rest = []
    i = 1
    while i < len(argv):
        arg = argv[i]
        if arg == "--repo" and i + 1 < len(argv):
            repo = argv[i + 1]
            i += 2
            continue
        if arg.startswith("--repo="):
            repo = arg.split("=", 1)[1]
        else:
            rest.append(arg)
        i += 1
    if word not in WORDS or len(rest) != 1 or not rest[0] or rest[0].startswith("-") or not repo:
        stderr.write(USAGE + "\n")
        return 2
    change = rest[0]
    if word == "post":
        return post(run, change, repo, stdin.read(), stderr)
    try:
        found = bodies(run, change, repo)
    except Failed as why:
        stderr.write(f"github_review.py: the comments of {repo}#{change} were not read: {why}\n")
        return 1
    if word == "bodies":
        stdout.write("".join(body + "\0" for body in found))
    else:
        stdout.write("".join(body.split("\n", 1)[0] + "\n" for body in found))
    return 0


if __name__ == "__main__":
    sys.exit(main(
        sys.argv[1:],
        io.TextIOWrapper(sys.stdin.buffer, encoding="utf-8", newline=""),
        io.TextIOWrapper(sys.stdout.buffer, encoding="utf-8", newline="", write_through=True),
        sys.stderr,
        real_run,
    ))
