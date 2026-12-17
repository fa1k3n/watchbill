"""The keywords of the acceptance tests (#506): they run `wb` as a process, as a team meets it, and look only at
what it prints and how it ends. They know nothing of the code of `wb`.

`wb` is the program named by the variable WB, or `wb` on the PATH.
"""

import json
import os
import pty
import re
import selectors
import shutil
import subprocess
import tempfile
import time
from itertools import zip_longest


class WbLibrary:
    ROBOT_LIBRARY_SCOPE = "TEST"

    ORGANISATION = "/etc/watchbill/organisation.yml"

    def __init__(self):
        self.folder = None
        self.result = None
        self.wrote_organisation = False
        self.stand_ins = None
        self.running = None
        self.left = None
        self.refs_before = None
        self.before_answers = None
        self.editor = None

    def _git(self, *args):
        subprocess.run(["git", *args], cwd=self.folder, check=True, capture_output=True, text=True)

    def _new_folder(self):
        self.folder = tempfile.mkdtemp(prefix="wb-acceptance-")
        self._git("init", "-q", "-b", "main")
        self._git("config", "user.name", "Ada Lovelace")
        self._git("config", "user.email", "ada@example.org")
        self._git("config", "commit.gpgsign", "false")
        self._git("commit", "-q", "--allow-empty", "-m", "The first commit")

    def in_a_repository_that_is_not_set_up(self):
        """A git repository with one commit, where Watchbill is not set up."""
        self._new_folder()

    def in_a_repository_set_up_for_watchbill(self):
        """A git repository set up with `wb init --yes`, and the set-up committed."""
        self._new_folder()
        self.run_wb("init", "--yes")
        self.exit_status_should_be(0)
        self._git("add", "--", ".watchbill")
        self._git("commit", "-q", "-m", "Set up")

    def a_person_who_may_sign_is_named(self):
        """An SSH key made for the test, git's key to sign with in this repository, named in .watchbill/signers for
        accept and start, and committed."""
        key = os.path.join(self.folder, ".git", "ada")
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "ada", "-f", key], check=True)
        with open(key + ".pub", encoding="utf-8") as file:
            kind, value = file.read().split()[:2]
        with open(os.path.join(self.folder, ".watchbill", "signers"), "w", encoding="utf-8") as file:
            file.write(f'ada@example.org roles="accept,start" {kind} {value}\n')
        self._git("config", "gpg.format", "ssh")
        self._git("config", "user.signingkey", key)
        self._git("add", "--", ".watchbill/signers")
        self._git("commit", "-q", "-m", "Ada may sign")

    def the_repository_is_of_the_level(self, level):
        """`confidentiality: <level>` in .watchbill/watchbill.yml, committed."""
        with open(os.path.join(self.folder, ".watchbill", "watchbill.yml"), "a", encoding="utf-8") as file:
            file.write(f"confidentiality: {level}\n")
        self._git("add", "--", ".watchbill/watchbill.yml")
        self._git("commit", "-q", "-m", f"The level is {level}")

    def the_organisation_has_a_file_of_levels_and_one_runner(self):
        """The organisation's file of this machine: three levels and one runner. Taken away when the test ends.
        It needs the right to write /etc/watchbill, as CI's container has; a machine whose file is there is refused."""
        if os.path.exists(self.ORGANISATION):
            raise AssertionError(f"{self.ORGANISATION} is there already: the test does not write over it")
        os.makedirs(os.path.dirname(self.ORGANISATION), exist_ok=True)
        with open(self.ORGANISATION, "w", encoding="utf-8") as file:
            file.write(
                "levels: [public, internal, confidential]\n"
                "runners:\n"
                "  local-model:\n"
                "    tools: this machine\n"
                "    model: a model of the organisation, on this machine\n"
                "    agreement: no data leaves this machine\n"
                "    up_to: confidential\n"
            )
        self.wrote_organisation = True

    def gh_is_not_signed_in(self):
        """A stand-in `gh` first on the PATH of `wb`, which answers as a signed-out `gh` does: it says on standard
        error that it is not logged in (in its own words, which never hold the step), and ends with 4."""
        self.stand_ins = tempfile.mkdtemp(prefix="wb-acceptance-bin-")
        path = os.path.join(self.stand_ins, "gh")
        with open(path, "w", encoding="utf-8") as file:
            file.write(
                "#!/bin/sh\n"
                "echo 'You are not logged into any GitHub hosts.' >&2\n"
                "exit 4\n"
            )
        os.chmod(path, 0o755)

    def run_wb(self, *args):
        """Runs `wb` with the words given, in the folder of the test, with nothing on standard input."""
        program = os.environ.get("WB", "wb")
        self.result = subprocess.run(
            [program, *args],
            cwd=self.folder,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            env=self._environment(),
        )

    def _environment(self):
        env = {**os.environ, "NO_COLOR": "1"}
        if self.stand_ins:
            env["PATH"] = self.stand_ins + os.pathsep + env.get("PATH", "")
        return env

    def exit_status_should_be(self, status):
        if self.result.returncode != int(status):
            raise AssertionError(
                f"wb ended with {self.result.returncode}, not {status}.\n"
                f"stdout: {self.result.stdout}\nstderr: {self.result.stderr}"
            )

    GH_TEXT = "You are not logged into any GitHub hosts."

    def the_refusal_of_should_say(self, command, text):
        """The refusal's own line, the first line of standard error, starts with `wb <command>:` and holds the text. For `wb start` the command is `start <role>`, the name its refusal gives.
        A word elsewhere in the output, in the usage or the help, does not count (#546). Until #529 gives message IDs
        the line is matched by its words. The text of a stand-in `gh` is never on the terminal."""
        lines = self.result.stderr.splitlines()
        if not lines or not lines[0].startswith(f"wb {command}:") or text not in lines[0]:
            raise AssertionError(
                f"{text!r} is not in the refusal's own line, after `wb {command}:`: {self.result.stderr!r}"
            )
        if self.GH_TEXT in self.result.stderr:
            raise AssertionError(f"the tool's own text is on standard error: {self.result.stderr!r}")

    def the_refusal_should_say(self, text):
        """As `The Refusal Of Should Say`, for `wb plan`, which takes a job in (#655)."""
        self.the_refusal_of_should_say("plan", text)

    def exit_status_should_not_be(self, status):
        if self.result.returncode == int(status):
            raise AssertionError(f"wb ended with {status}.\nstdout: {self.result.stdout}\nstderr: {self.result.stderr}")

    def standard_output_should_contain(self, text):
        if text not in self.result.stdout:
            raise AssertionError(f"{text!r} is not in what wb wrote on standard output: {self.result.stdout!r}")

    def standard_output_should_not_contain(self, text):
        if text in self.result.stdout:
            raise AssertionError(f"{text!r} is in what wb wrote on standard output: {self.result.stdout!r}")

    def standard_output_should_be_empty(self):
        if self.result.stdout:
            raise AssertionError(f"wb wrote on standard output: {self.result.stdout!r}")

    def every_line_of_standard_output_should_carry_format_1(self):
        lines = [line for line in self.result.stdout.splitlines() if line.strip()]
        if not lines:
            raise AssertionError("wb wrote no line on standard output")
        for line in lines:
            if '"format":1' not in line:
                raise AssertionError(f'a line without "format":1: {line!r}')

    def _git_text(self, *args):
        run = subprocess.run(["git", *args], cwd=self.folder, capture_output=True, text=True)
        if run.returncode != 0:
            raise AssertionError(f"git {' '.join(args)} ended with {run.returncode}: {run.stderr}")
        return run.stdout.strip()

    def _blob(self, text):
        """git's hash of a job's text as `wb plan -b <plan> -m` takes it: the words and a line feed, as `git commit -m` does."""
        if not text.endswith("\n"):
            text += "\n"
        run = subprocess.run(["git", "hash-object", "--stdin"], cwd=self.folder, input=text,
                             capture_output=True, text=True, check=True)
        return run.stdout.strip()

    def _the_only_plan(self):
        refs = self._git_text("for-each-ref", "--format=%(refname)", "refs/watchbill/plans/").splitlines()
        if len(refs) != 1:
            raise AssertionError(f"not one plan: {refs}")
        return refs[0]

    def the_job_of_the_text_should_be_its_blob(self, text):
        """The job of a text is named by git's hash of that text: the one plan's tree holds that blob, as the blob,
        under jobs/<hash> (#520, #655)."""
        blob = self._blob(text)
        tree = self._git_text("ls-tree", "-r", self._the_only_plan())
        if not any(line.split() == ["100644", "blob", blob, f"jobs/{blob}"] for line in tree.splitlines()):
            raise AssertionError(f"the plan's tree does not hold the blob {blob} under jobs/: {tree}")

    def the_only_plan_should_hold_the_job_of_the_text_once_with_signed_intakes_from(self, text, *sources):
        """#520, read with git alone: the plan's tip holds the text's blob once under jobs/, and the commits of the
        plan's ref whose message names the job, by its line `job <blob>`, whose tree holds it and whose message has a
        Source: trailer are one signed intake to each source given, in that order. The intake of another text is not
        counted, though its tree holds this one."""
        ref = self._the_only_plan()
        blob = self._blob(text)
        held = [name for name in self._git_text("ls-tree", "--name-only", f"{ref}:jobs").splitlines() if name == blob]
        if len(held) != 1:
            raise AssertionError(f"the plan's tip does not hold jobs/{blob} once: {held}")
        found = []
        for commit in reversed(self._git_text("rev-list", "--first-parent", ref).splitlines()):
            run = subprocess.run(["git", "rev-parse", "-q", "--verify", f"{commit}:jobs/{blob}"], cwd=self.folder,
                                 capture_output=True, text=True)
            if run.returncode != 0 or run.stdout.strip() != blob:
                continue
            message = self._git_text("log", "-1", "--format=%B", commit)
            if f"job {blob}" not in message.splitlines():
                continue
            source = self._git_text("log", "-1", "--format=%(trailers:key=Source,valueonly,unfold)", commit)
            if not source:
                continue
            raw = self._git_text("cat-file", "commit", commit)
            if "\ngpgsig " not in raw:
                raise AssertionError(f"the intake {commit} is not signed")
            found.append(source)
        if found != list(sources):
            raise AssertionError(f"the intakes of the job are from {found}, not {list(sources)}")

    def the_only_plan_should_hold_the_job_of_the_text_and_no_plan_yml(self, text):
        names = self._git_text("ls-tree", "-r", "--name-only", self._the_only_plan()).splitlines()
        if f"jobs/{self._blob(text)}" not in names:
            raise AssertionError(f"jobs/<the blob> is not in the plan's tree: {names}")
        if "plan.yml" in names:
            raise AssertionError("the plan's tree holds plan.yml")

    def the_only_plan_should_be_named_by_its_first_commit_which_names(self, name):
        """#521, read with git alone: the one plan's ref is named by the last commit of its first-parent line, which
        has no parent and carries the trailer `Name: <name>`; no later commit carries `Name:`, and no ref is under
        refs/watchbill/aliases/."""
        ref = self._the_only_plan()
        line = self._git_text("rev-list", "--first-parent", ref).splitlines()
        root = line[-1]
        if not ref.endswith("/" + root):
            raise AssertionError(f"the plan's ref {ref} is not named by its first commit {root}")
        parents = self._git_text("rev-list", "--parents", "-n", "1", root).split()[1:]
        if parents:
            raise AssertionError(f"the plan's first commit has parents: {parents}")
        named = self._git_text("log", "-1", "--format=%(trailers:key=Name,valueonly,unfold)", root)
        if named != name:
            raise AssertionError(f"the plan's first commit names {named!r}, not {name!r}")
        for commit in line[:-1]:
            if self._git_text("log", "-1", "--format=%(trailers:key=Name,valueonly,unfold)", commit):
                raise AssertionError(f"the commit {commit} of the plan names it again")
        aliases = self._git_text("for-each-ref", "refs/watchbill/aliases/")
        if aliases:
            raise AssertionError(f"a ref is under refs/watchbill/aliases/: {aliases}")

    def each_job_of_the_only_plan_should_have_come_in_through_a_signed_intake_on_its_line(self):
        """Every blob under jobs/ of the plan's tip was added by a commit of its first-parent line that has one parent
        or none, is signed, names the job by its line `job <blob>`, and has the trailers Source: and Level:."""
        ref = self._the_only_plan()
        seen = set()
        for commit in self._git_text("rev-list", "--first-parent", ref).splitlines():
            parents = self._git_text("rev-list", "--parents", "-n", "1", commit).split()[1:]
            if len(parents) > 1:
                raise AssertionError(f"the commit {commit} of the plan has a second parent: {parents}")
            now = set(self._git_text("ls-tree", "--name-only", f"{commit}:jobs").splitlines()) if self._has_jobs(commit) else set()
            before = set(self._git_text("ls-tree", "--name-only", f"{parents[0]}:jobs").splitlines()) if parents and self._has_jobs(parents[0]) else set()
            message = self._git_text("log", "-1", "--format=%B", commit)
            for blob in now - before:
                if f"job {blob}" not in message.splitlines():
                    raise AssertionError(f"the commit {commit} adds the job {blob} and does not name it")
                for key in ("Source", "Level"):
                    if not self._git_text("log", "-1", f"--format=%(trailers:key={key},valueonly,unfold)", commit):
                        raise AssertionError(f"the commit {commit} that adds the job {blob} has no {key}: trailer")
                if "\ngpgsig " not in self._git_text("cat-file", "commit", commit):
                    raise AssertionError(f"the commit {commit} that adds the job {blob} is not signed")
                seen.add(blob)
        held = set(self._git_text("ls-tree", "--name-only", f"{ref}:jobs").splitlines())
        if seen != held or not held:
            raise AssertionError(f"the jobs {sorted(held - seen)} came in through no intake on the plan's line")

    def _has_jobs(self, commit):
        run = subprocess.run(["git", "cat-file", "-e", f"{commit}:jobs"], cwd=self.folder, capture_output=True)
        return run.returncode == 0

    TRACKER = 'issue_comments: "cat .tracker/{issue}.comments"\n'

    def a_job_of_wb_add_is_left_with_the_text(self, text):
        """A ref `refs/watchbill/jobs/<hash>` of the text, as `wb add` wrote it before #655: a commit whose tree holds
        the text as `text`, made with git alone. It is kept to be checked by `The Ref Left Should Be As It Was`."""
        blob = subprocess.run(["git", "hash-object", "-w", "--stdin"], cwd=self.folder, input=text + "\n",
                              capture_output=True, text=True, check=True).stdout.strip()
        tree = subprocess.run(["git", "mktree"], cwd=self.folder, input=f"100644 blob {blob}\ttext\n",
                              capture_output=True, text=True, check=True).stdout.strip()
        commit = subprocess.run(["git", "commit-tree", tree, "-m", f"job {blob}"], cwd=self.folder,
                                capture_output=True, text=True, check=True).stdout.strip()
        self.left = f"refs/watchbill/jobs/{blob}"
        self._git("update-ref", self.left, commit)
        self.refs_before = self._git_text("for-each-ref", "refs/watchbill/")

    def the_ref_left_should_be_as_it_was(self):
        """Every ref under refs/watchbill/ is as it was when the job was left there: nothing is written (#655)."""
        now = self._git_text("for-each-ref", "refs/watchbill/")
        if now != self.refs_before:
            raise AssertionError(f"the refs under refs/watchbill/ changed: {self.refs_before!r} is now {now!r}")

    def the_ref_left_should_be_said_on_standard_error_with_how_to_move_it(self):
        """Standard error names the ref left under refs/watchbill/jobs/ and says how to move it into a plan: take its
        text in with `wb plan -b`, then delete the ref with `git update-ref -d` (#655)."""
        for text in (self.left, "wb plan -b", f"git update-ref -d {self.left}"):
            if text not in self.result.stderr:
                raise AssertionError(f"{text!r} is not in what wb wrote on standard error: {self.result.stderr!r}")

    def no_ref_should_be_under(self, prefix):
        """git lists no ref under the prefix."""
        found = self._git_text("for-each-ref", "--format=%(refname)", prefix)
        if found:
            raise AssertionError(f"refs are under {prefix}: {found}")

    def the_tracker_is_a_folder_of_the_repository(self):
        """`issue_comments` of .watchbill/watchbill.yml reads `.tracker/<plan>.comments`, committed, as a tracker that
        holds no comment yet would answer."""
        with open(os.path.join(self.folder, ".watchbill", "watchbill.yml"), "a", encoding="utf-8") as file:
            file.write(self.TRACKER)
        self._git("add", "--", ".watchbill/watchbill.yml")
        self._git("commit", "-q", "-m", "The tracker is a folder")
        os.makedirs(os.path.join(self.folder, ".tracker"), exist_ok=True)

    PLANS_FILE = (
        "issue: '{plan}'\n"
        "from: 3f0c1d9e\n"
        "requirements: []\n"
        "interface: |\n"
        "  none\n"
        "changes: []\n"
        "reads:\n"
        "  tester: []\n"
        "  coder: []\n"
        "  reviewer: []\n"
        "  fixer: []\n"
        "existing_tests_changed: []\n"
        "questions: []\n"
    )

    def the_planner_has_written_the_file_of_the_plan_at(self, plan, time):
        """The plan's file on the plan's ref, `refs/watchbill/plans/<plan>`, as the entry `file.yml` of one signed
        commit `[file] <plan>` made at the time given (author and committer alike), as a planner round writes it; and
        the plan's branch `plan-<plan>-work`, here and at `origin`, with a commit of its own. Nothing is accepted."""
        with open(os.path.join(self.folder, ".tracker", f"{plan}.comments"), "w", encoding="utf-8") as file:
            file.write("")
        run = subprocess.run(["git", "hash-object", "-w", "--stdin"], cwd=self.folder,
                             input=self.PLANS_FILE.format(plan=plan), capture_output=True, text=True, check=True)
        tree = subprocess.run(["git", "mktree"], cwd=self.folder, input=f"100644 blob {run.stdout.strip()}\tfile.yml\n",
                              capture_output=True, text=True, check=True).stdout.strip()
        head = self._git_text("rev-parse", "HEAD")
        message = f"[file] {plan}\nplan: {plan}\njob: none\nbase: {head}\n"
        env = {**os.environ, "GIT_AUTHOR_DATE": time, "GIT_COMMITTER_DATE": time}
        commit = subprocess.run(["git", "commit-tree", tree, "-S", "-F", "-"], cwd=self.folder, input=message,
                                capture_output=True, text=True, check=True, env=env).stdout.strip()
        self._git("update-ref", f"refs/watchbill/plans/{plan}", commit)
        branch = f"plan-{plan}-work"
        self._git("checkout", "-q", "-b", branch)
        self._git("commit", "-q", "--allow-empty", "-m", "Work")
        self._git("checkout", "-q", "main")
        self._git("update-ref", f"refs/remotes/origin/{branch}", self._git_text("rev-parse", branch))

    def _plan_line(self, plan):
        for line in self.result.stdout.splitlines():
            if not line.strip():
                continue
            value = json.loads(line)
            if value.get("kind") == "plan" and value.get("number") == plan:
                return value
        raise AssertionError(f"no line of the plan {plan}: {self.result.stdout!r}")

    def the_plan_should_wait_for(self, plan, role, reason):
        """`waits_for` of the plan's line of `wb status --format json` names the role and the reason."""
        waits = self._plan_line(plan).get("waits_for")
        if not isinstance(waits, dict) or waits.get("role") != role or waits.get("reason") != reason:
            raise AssertionError(f"the plan {plan} waits for {waits!r}, not {role} with the reason {reason}")

    TIME = re.compile(r"\A[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z\Z")

    def the_plan_should_have_waited_since(self, plan, time):
        """`waits_for.since` of the plan's line is a time in the form of `rounds[].time`, UTC to the second, and is
        the time given."""
        waits = self._plan_line(plan).get("waits_for")
        if not isinstance(waits, dict) or "since" not in waits:
            raise AssertionError(f"waits_for of the plan {plan} holds no since: {waits!r}")
        since = waits["since"]
        if not isinstance(since, str) or not self.TIME.match(since):
            raise AssertionError(f"since of the plan {plan} is not a time as YYYY-MM-DDTHH:MM:SSZ: {since!r}")
        if since != time:
            raise AssertionError(f"the plan {plan} has waited since {since}, not since {time}")

    def a_person_who_may_sign_and_answer_is_named(self):
        """As `A Person Who May Sign Is Named`, with the role `answer` as well."""
        self.a_person_who_may_sign_is_named()
        path = os.path.join(self.folder, ".watchbill", "signers")
        with open(path, encoding="utf-8") as file:
            line = file.read().replace('roles="accept,start"', 'roles="accept,start,answer"')
        with open(path, "w", encoding="utf-8") as file:
            file.write(line)
        self._git("add", "--", ".watchbill/signers")
        self._git("commit", "-q", "-m", "Ada may answer")

    def the_plan_named(self, name):
        """The hash of the plan whose first commit carries the trailer `Name: <name>`, which names it since #521."""
        for ref in self._git_text("for-each-ref", "--format=%(refname)", "refs/watchbill/plans/").splitlines():
            plan = ref.removeprefix("refs/watchbill/plans/")
            first = self._git_text("rev-list", "--first-parent", "--max-parents=0", ref)
            named = self._git_text("log", "-1", "--format=%(trailers:key=Name,valueonly,unfold)", first)
            if first == plan and named.strip() == name:
                return plan
        raise AssertionError(f"no plan's first commit names {name}")

    def _record_on_plan(self, plan, message, body=""):
        """A commit on the plan's ref after its tip, with the tip's tree, signed with the key git signs with, as `wb`
        writes a record there: the first line, then `plan:`, the `job:` lines of the jobs of the plan, in the order of
        their intakes on its first-parent line (#521), and `base:` the commit HEAD is at; then the body, after a blank
        line, where one is given."""
        ref = f"refs/watchbill/plans/{plan}"
        tip = self._git_text("rev-parse", ref)
        tree = self._git_text("rev-parse", f"{tip}^{{tree}}")
        held = self._git_text("ls-tree", "--name-only", f"{tip}:jobs").splitlines()
        jobs = []
        for commit in self._git_text("rev-list", "--reverse", "--first-parent", ref).splitlines():
            for line in self._git_text("log", "-1", "--format=%B", commit).splitlines():
                job = line.removeprefix("job ").split(" by ")[-1] if line.startswith("job ") else None
                if job in held and job not in jobs:
                    jobs.append(job)
        lines = [message, f"plan: {plan}"] + [f"job: {job}" for job in jobs] + [f"base: {self._git_text('rev-parse', 'HEAD')}"]
        text = "\n".join(lines) + "\n" + (f"\n{body}" if body else "")
        commit = subprocess.run(["git", "commit-tree", tree, "-S", "-p", tip, "-F", "-"], cwd=self.folder, input=text,
                                capture_output=True, text=True, check=True).stdout.strip()
        self._git("update-ref", ref, commit, tip)

    def a_session_of_the_planner_was_started_on_the_plan_and_never_ended(self, plan):
        """The planner's stamp of round 1 on the plan's ref, signed, as `wb start planner` writes it, and nothing after
        it: no record of its end, and no lines of its start on this machine."""
        self._record_on_plan(plan, "[stamp] planner round 1\nrole: planner\ntime: 2026-12-01T10:00:00Z")

    QUESTION = (
        "q1: Which word names the torque the controller holds?\n"
        "<details>\n\n"
        "Why it matters: the word goes into the requirements.\n\n"
        "1. (planner) `holding torque`.\n"
        "2. (planner) `brake torque`.\n\n"
        "Suggested: 1, because the job says it.\n\n"
        "</details>\n"
    )

    def the_planner_asked_one_question_on_the_plan(self, plan):
        """The planner's stamp of round 1 and its questions commit on the plan's ref, as `wb start planner` writes them:
        one question, whose choices both go to the planner and carry no change of the plan's file."""
        self.a_session_of_the_planner_was_started_on_the_plan_and_never_ended(plan)
        self._record_on_plan(plan, f"[questions] {plan} q1", self.QUESTION)

    def the_log_should_say_the_session_ended(self, word):
        """A line of `wb log` is `Ended: <word>`."""
        if not any(line.strip() == f"Ended: {word}" for line in self.result.stdout.splitlines()):
            raise AssertionError(f"no line 'Ended: {word}' in what wb log wrote: {self.result.stdout!r}")

    def the_plan_should_be_held_by(self, plan, by):
        """`held` of the plan's line of `wb status --format json` is an object whose `by` is the one given."""
        held = self._plan_line(plan).get("held")
        if not isinstance(held, dict) or held.get("by") != by:
            raise AssertionError(f"the plan {plan} is held as {held!r}, not by {by}")

    def in_a_repository_with_a_test_folder_that_is_not_set_up(self):
        """A git repository with one commit and a test of its own under `tests/`, committed, where Watchbill is not
        set up."""
        self._new_folder()
        os.makedirs(os.path.join(self.folder, "tests"), exist_ok=True)
        with open(os.path.join(self.folder, "tests", "test_brakes.c"), "w", encoding="utf-8") as file:
            file.write("int main(void) { return 0; }\n")
        self._git("add", "--", "tests")
        self._git("commit", "-q", "-m", "A test")

    def the_settings_should_name_as_the_tests(self, text):
        """The line `tests:` of .watchbill/watchbill.yml in the working tree holds the text (#371)."""
        with open(os.path.join(self.folder, ".watchbill", "watchbill.yml"), encoding="utf-8") as file:
            lines = [line for line in file.read().splitlines() if line.startswith("tests:")]
        if len(lines) != 1 or text not in lines[0]:
            raise AssertionError(f"watchbill.yml has no line `tests:` that names {text!r}: {lines!r}")

    def look_at_the_machine(self):
        """Runs `wb doctor`."""
        self.run_wb("doctor")

    def the_machine_should_be_warned_of(self, text):
        """A line of `wb doctor` on standard output is a warning, `warning: …`, and holds the text."""
        for line in self.result.stdout.splitlines():
            if line.startswith("warning:") and text in line:
                return
        raise AssertionError(f"no warning holds {text!r}: {self.result.stdout!r}")

    def _write_organisation(self, text):
        if os.path.exists(self.ORGANISATION):
            raise AssertionError(f"{self.ORGANISATION} is there already: the test does not write over it")
        os.makedirs(os.path.dirname(self.ORGANISATION), exist_ok=True)
        with open(self.ORGANISATION, "w", encoding="utf-8") as file:
            file.write(text)
        self.wrote_organisation = True

    def the_organisation_marks_a_runner_local_by_the_key_local(self):
        """The organisation's file of this machine, with one runner marked `local: true`, as until 0.13.0 (#289),
        and a model on this machine. Taken away when the test ends."""
        self._write_organisation(
            "levels: [public, internal]\n"
            "default: local-model\n"
            "runners:\n"
            "  local-model:\n"
            "    tools: this machine\n"
            "    model: a model of the organisation, on this machine\n"
            "    agreement: no data leaves this machine\n"
            "    up_to: internal\n"
            "    local: true\n"
            "    reach: ['http://localhost:11434']\n"
        )

    def ask_for_the_prompt_of_the_planner_on_the_default_runner(self):
        """Runs `wb prompt planner 1 --runner local-model`, which reads the organisation's file."""
        self.run_wb("prompt", "planner", "1", "--runner", "local-model")

    def set_up_watchbill(self):
        """Runs `wb init --yes`."""
        self.run_wb("init", "--yes")

    def standard_error_should_not_contain(self, text):
        if text in self.result.stderr:
            raise AssertionError(f"{text!r} is in what wb wrote on standard error: {self.result.stderr!r}")

    def _organisation_with_resources(self, resources, uses, start):
        """The organisation's file of this machine: three levels, the resources given, and one runner, the default,
        cleared for the planner, with no reach, that uses the resources named and starts the program given, at a
        terminal and with no person present (#788). It writes over a file this test wrote, so that the jobs and plans of
        the test can be made before; any other file that is there is refused. Taken away when the test ends, as `The
        Organisation Has A File Of Levels And One Runner`."""
        if os.path.exists(self.ORGANISATION) and not self.wrote_organisation:
            raise AssertionError(f"{self.ORGANISATION} is there already: the test does not write over it")
        os.makedirs(os.path.dirname(self.ORGANISATION), exist_ok=True)
        with open(self.ORGANISATION, "w", encoding="utf-8") as file:
            file.write(
                "levels: [public, internal, confidential]\n"
                "default: local-model\n"
                + resources +
                "runners:\n"
                "  local-model:\n"
                "    tools: this machine\n"
                "    model: a model of the organisation, on this machine\n"
                "    agreement: no data leaves this machine\n"
                "    up_to: confidential\n"
                "    planner:\n"
                "      up_to: confidential\n"
                "      model: qwen3-coder-30\n"
                "      effort: medium\n"
                f"    start: [sh, -c, '{start}', '{{prompt}}']\n"
                f"    unattended: [sh, -c, '{start}', '{{prompt}}']\n"
                "    reach: []\n"
                f"    uses: [{uses}]\n"
            )
        self.wrote_organisation = True

    def the_organisation_has_an_exclusive_local_resource_and_a_runner_that_uses_it(self):
        """The organisation's file names one local resource, `gpu`, exclusive and with no capacity (#382), and its one
        runner uses it. A session on the runner runs for 30 seconds."""
        self._organisation_with_resources("resources:\n  gpu:\n    kind: local\n    exclusive: true\n", "gpu", "sleep 30")

    def the_organisation_has_a_runner_that_uses_a_resource_it_does_not_name(self, name):
        """The organisation's file names no resource, and its one runner uses the one named."""
        self._organisation_with_resources("", name, "exit 0")

    def a_plan_of_one_job(self, name):
        """A plan of one job, of the name given, its text taken in with `wb plan -b <name> -m` (#655)."""
        self.run_wb("plan", "-b", name, "-m", f"The {name} of the test bench are checked.")
        self.exit_status_should_be(0)

    def a_session_of_the_planner_runs_on_the_plan(self, plan):
        """`wb start planner <plan>`, left running beside the test, as a person starts a session in another terminal.
        It waits until `wb status --format json` lists the session as running, or `wb start` has ended, or 20
        seconds have passed; how it ends is not looked at here. It is ended when the test ends."""
        program = os.environ.get("WB", "wb")
        self.running = subprocess.Popen([program, "start", "planner", plan], cwd=self.folder,
                                        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                        stderr=subprocess.DEVNULL, env=self._environment())
        for _ in range(40):
            if self.running.poll() is not None:
                return
            status = subprocess.run([program, "status", "--format", "json"], cwd=self.folder,
                                    stdin=subprocess.DEVNULL, capture_output=True, text=True,
                                    env=self._environment())
            for line in status.stdout.splitlines():
                try:
                    value = json.loads(line)
                except ValueError:
                    continue
                if value.get("kind") == "plan" and value.get("number") == plan and value.get("running"):
                    return
            time.sleep(0.5)

    def _resource_line(self, name):
        for line in self.result.stdout.splitlines():
            if not line.strip():
                continue
            value = json.loads(line)
            if value.get("kind") == "resource" and value.get("name") == name:
                return value
        raise AssertionError(f"no line of the resource {name}: {self.result.stdout!r}")

    def the_resource_should_be_held_by(self, name, role, plan):
        """The line of the resource in `wb status --format json` gives one hold that holds it: that of the role on the
        plan. It gives no capacity and no waits, as `wb` schedules nothing (#382)."""
        line = self._resource_line(name)
        for field in ("capacity", "waits"):
            if field in line:
                raise AssertionError(f"the line of {name} gives {field}: {line!r}")
        holds = line.get("holds")
        if not isinstance(holds, list) or len(holds) != 1 or holds[0].get("role") != role \
                or holds[0].get("plan") != plan:
            raise AssertionError(f"{name} is held by {holds!r}, not by the {role} of {plan}")

    # A start with no person present (#649, #650, #651).

    def the_organisation_has_a_runner_whose_session_ends_with(self, status):
        """The organisation's file of this machine: three levels and one runner, the default, with no reach and no
        resource, whose `start` is a session that does nothing and ends with the status given. Taken away when the test
        ends."""
        self._organisation_with_resources("", "", f"exit {int(status)}")

    def _start_words(self, role, plan, change, *more):
        words = ["start", role, plan]
        if change is not None:
            words += ["--change", str(change)]
        return words + list(more)

    def start_the_role(self, role, plan, change=None):
        """Runs `wb start <role> <plan>`, with `--change <change>` where a change is given, as a person would type it,
        but with no terminal: nothing on standard input, and standard output read by the test."""
        self.run_wb(*self._start_words(role, plan, change))

    def start_the_role_unattended(self, role, plan, change=None):
        """Runs `wb start <role> <plan> --unattended`, with `--change <change>` where a change is given, with no
        terminal, as a CI job does (#650)."""
        self.run_wb(*self._start_words(role, plan, change, "--unattended"))

    GUARDS = {"local": "--ignore-local", "kept": "--ignore-kept"}

    def start_the_role_unattended_passing_the_guard(self, role, plan, guard):
        """As `Start The Role Unattended`, with the flag that passes the guard named: `local` is `--ignore-local`, and
        `kept` is `--ignore-kept` (#172, #222)."""
        self.run_wb(*self._start_words(role, plan, None, "--unattended", self.GUARDS[guard]))

    def the_refusal_should_name_the_flag_of_the_guard(self, role, guard):
        """A line of standard error that starts with `wb start <role>:` names the flag of the guard, as `Start The Role
        Unattended Passing The Guard` names it: the refusal is of that flag, not of another word."""
        self.the_start_should_be_refused_saying(role, self.GUARDS[guard])

    def ask_whether_the_role_would_start_unattended(self, role, plan, change=None):
        """Runs `wb start -n <role> <plan> --unattended`, with `--change <change>` where a change is given, with no
        terminal: every check of an unattended start, and nothing written (#367, #650)."""
        self.run_wb("start", "-n", *self._start_words(role, plan, change, "--unattended")[1:])

    def start_the_role_at_a_terminal(self, role, plan, change=None):
        """Runs `wb start <role> <plan>`, with `--change <change>` where a change is given, with standard input and
        standard output on a pseudo-terminal, as a person at a terminal starts it. Standard error is read apart, and
        what came to the terminal is kept as standard output. Ended after 120 seconds."""
        program = os.environ.get("WB", "wb")
        master, slave = pty.openpty()
        child = subprocess.Popen([program, *self._start_words(role, plan, change)], cwd=self.folder, stdin=slave,
                                 stdout=slave, stderr=subprocess.PIPE, env=self._environment(),
                                 start_new_session=True)
        os.close(slave)
        said = {"out": b"", "err": b""}
        chooser = selectors.DefaultSelector()
        chooser.register(master, selectors.EVENT_READ, "out")
        chooser.register(child.stderr, selectors.EVENT_READ, "err")
        open_ends = 2
        deadline = time.monotonic() + 120
        while open_ends and time.monotonic() < deadline:
            for key, _ in chooser.select(timeout=1):
                try:
                    chunk = os.read(key.fd, 65536)
                except OSError:
                    chunk = b""
                if chunk:
                    said[key.data] += chunk
                else:
                    chooser.unregister(key.fileobj)
                    open_ends -= 1
        chooser.close()
        if child.poll() is None:
            child.kill()
        child.wait()
        os.close(master)
        child.stderr.close()
        self.result = subprocess.CompletedProcess(child.args, child.returncode,
                                                  said["out"].decode("utf-8", "replace").replace("\r\n", "\n"),
                                                  said["err"].decode("utf-8", "replace"))

    def the_start_should_be_refused_saying(self, role, *texts):
        """A line of standard error that starts with `wb start <role>:` holds every text. A word in the usage or the
        help does not count, and the line of the round `wb start` worked out counts only where it holds them all."""
        for line in self.result.stderr.splitlines():
            if line.startswith(f"wb start {role}:") and all(text in line for text in texts):
                return
        raise AssertionError(f"no line `wb start {role}: …` holds {list(texts)}: {self.result.stderr!r}")

    def the_start_should_not_be_refused_for(self, text):
        """No line of standard error holds the text."""
        self.standard_error_should_not_contain(text)

    def the_answer_should_block_for_each_of(self, *texts):
        """Each text is on a line `blocked: …` of standard output, as `wb start -n` lists a check that does not hold,
        and the lines that hold them are at least as many as the texts: each gate on a line of its own."""
        blocked = [line for line in self.result.stdout.splitlines() if line.startswith("blocked:")]
        missing = [text for text in texts if not any(text in line for line in blocked)]
        if missing:
            raise AssertionError(f"no line `blocked: …` holds {missing}: {self.result.stdout!r}")
        holding = [line for line in blocked if any(text in line for text in texts)]
        if len(holding) < len(texts):
            raise AssertionError(f"{len(texts)} gates are on {len(holding)} lines `blocked: …`: {self.result.stdout!r}")

    def every_untracked_file_is_committed(self):
        """Each file of the working tree that git does not track yet, as the `.gitignore` that `wb init` writes, is
        committed on main: no local change stops a start, and no guard need be passed."""
        untracked = self._git_text("ls-files", "--others", "--exclude-standard", "-z").split("\0")
        untracked = [path for path in untracked if path]
        if untracked:
            self._git("add", "--", *untracked)
            self._git("commit", "-q", "-m", "The rest of the set-up")

    def the_plan_has_a_branch_of_work(self, name):
        """The branch `plan-<name>`, the plan's branch of work, with a commit of its own after main; main stays
        checked out."""
        self._git("checkout", "-q", "-b", f"plan-{name}")
        self._git("commit", "-q", "--allow-empty", "-m", "Work")
        self._git("checkout", "-q", "main")

    def _stamps_on_plan(self, plan):
        ref = f"refs/watchbill/plans/{plan}"
        stamps = []
        for commit in self._git_text("rev-list", "--first-parent", ref).splitlines():
            message = self._git_text("log", "-1", "--format=%B", commit)
            if message.startswith("[stamp] "):
                stamps.append(message)
        return stamps

    def no_stamp_should_be_on_the_plan(self, plan):
        """The plan's ref holds no commit `[stamp] …`: no session was stamped, and none started."""
        stamps = self._stamps_on_plan(plan)
        if stamps:
            raise AssertionError(f"the plan's ref holds a stamp: {stamps[0]!r}")

    def the_last_stamp_on_the_plan_should_have_the_line(self, plan, line):
        """The last commit `[stamp] …` on the plan's ref has the line given, whole (#650)."""
        stamps = self._stamps_on_plan(plan)
        if not stamps:
            raise AssertionError("the plan's ref holds no stamp")
        if line not in stamps[0].splitlines():
            raise AssertionError(f"the last stamp has no line {line!r}: {stamps[0]!r}")

    def look_at_the_log_of_the_plan(self, plan):
        """Runs `wb log <plan>`."""
        self.run_wb("log", plan)

    def _the_signer_holds_the_roles(self, roles, message):
        path = os.path.join(self.folder, ".watchbill", "signers")
        with open(path, encoding="utf-8") as file:
            line = file.read().replace('roles="accept,start"', f'roles="{roles}"')
        with open(path, "w", encoding="utf-8") as file:
            file.write(line)
        self._git("add", "--", ".watchbill/signers")
        self._git("commit", "-q", "-m", message)

    def the_key_of_the_signer_may_start_only_unattended(self):
        """The line of the person who may sign, in .watchbill/signers, holds the roles `accept` and `unattended`, and
        not `start`, committed: the key signs a stamp only for a start with no person present (#650). The intakes
        it signed with `accept` still count."""
        self._the_signer_holds_the_roles("accept,unattended", "Ada's key starts only unattended")

    def the_key_of_the_signer_may_also_start_unattended(self):
        """The line of the person who may sign, in .watchbill/signers, holds the roles `accept`, `start` and
        `unattended`, committed: the key signs the stamp of a start at a terminal and of a start with no person
        present (#650). The intakes it signed with `accept` still count."""
        self._the_signer_holds_the_roles("accept,start,unattended", "Ada's key also starts unattended")

    def _round_on_plan(self, plan, role, number, end="completed"):
        """A stamp of the role's round on the plan's ref, signed, as the planner's of `A Session Of The Planner Was
        Started On The Plan And Never Ended`; then, where an end is given, the record of its end, `[end] <stamp>` with
        the line `end: <end>`, as `wb start` writes it when the session ends (#366, #415)."""
        self._record_on_plan(plan, f"[stamp] {role} round {number}\nrole: {role}\ntime: 2026-12-01T10:00:00Z")
        if end:
            stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
            self._record_on_plan(plan, f"[end] {stamp}", f"end: {end}\nseconds: 60")

    def the_plan_has_had_its_last_round_of_review(self, plan):
        """On the plan's ref, the rounds of a plan built and reviewed as far as the rule table allows: planner,
        tester and coder round 1, then reviewer and fixer rounds 1 and 2, `review_rounds` of the rule table being 2.
        Each session ended `completed`, and asked nothing."""
        for role, number in (("planner", 1), ("tester", 1), ("coder", 1), ("reviewer", 1), ("fixer", 1),
                             ("reviewer", 2), ("fixer", 2)):
            self._round_on_plan(plan, role, number)

    NEEDS_PERSON = "The bench gives a torque the requirement does not name.\n"

    def the_plan_waits_at_every_gate_of_a_start_with_no_person_present(self, plan):
        """On the plan's ref: the planner's round 1, with one question it asked and nobody answered; the tester's,
        the coder's and two rounds of review and of the fixer, as far as `review_rounds` allows; the fixer of round 2
        ended needing a person, `[needs_person] <plan>.fixer`, and its session has no record of its end (#651)."""
        self._round_on_plan(plan, "planner", 1, end=None)
        self._record_on_plan(plan, f"[questions] {plan} q1", self.QUESTION)
        stamp = self._git_text("rev-list", "--first-parent", "--skip=1", "-n", "1", f"refs/watchbill/plans/{plan}")
        self._record_on_plan(plan, f"[end] {stamp}", "end: completed\nseconds: 60")
        for role, number in (("tester", 1), ("coder", 1), ("reviewer", 1), ("fixer", 1), ("reviewer", 2)):
            self._round_on_plan(plan, role, number)
        self._round_on_plan(plan, "fixer", 2, end=None)
        self._record_on_plan(plan, f"[needs_person] {plan}.fixer", self.NEEDS_PERSON)

    def each_key_of_the_rule_table_should_have_a_line_in_the_list_of_where_it_is_held(self):
        """docs/rules-held.md of this checkout is there, and each key of `.watchbill/revision/rules.yml`, and each
        entry of its `always_to_a_person`, is named on a line of it in backticks, as `review_rounds` (#651). The
        keys are read as the lines that start a key at the left, and the entries as the items under
        `always_to_a_person:`."""
        with open(os.path.join(self.CHECKOUT, ".watchbill", "revision", "rules.yml"), encoding="utf-8") as file:
            table = file.read().splitlines()
        keys, entries, under = [], [], None
        for line in table:
            top = re.match(r"\A([a-z_]+):", line)
            if top:
                keys.append(top.group(1))
                under = top.group(1)
                continue
            item = re.match(r"\A\s+-\s+([a-z_]+)\s*\Z", line)
            if item and under == "always_to_a_person":
                entries.append(item.group(1))
        path = os.path.join(self.CHECKOUT, "docs", "rules-held.md")
        if not os.path.exists(path):
            raise AssertionError("docs/rules-held.md is not there")
        with open(path, encoding="utf-8") as file:
            lines = file.read().splitlines()
        missing = [key for key in keys + entries if not any(f"`{key}`" in line for line in lines)]
        if missing:
            raise AssertionError(f"docs/rules-held.md has no line for {missing}")

    def close_the_folder(self):
        if self.running:
            if self.running.poll() is None:
                self.running.terminate()
                try:
                    self.running.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    self.running.kill()
                    self.running.wait()
            self.running = None
        if self.wrote_organisation:
            os.remove(self.ORGANISATION)
            self.wrote_organisation = False
        if self.stand_ins:
            shutil.rmtree(self.stand_ins, ignore_errors=True)
            self.stand_ins = None
        if self.folder:
            shutil.rmtree(self.folder, ignore_errors=True)

    # The adapters (#188, #429, #616) and the release (#399, #410, #413).

    def _commit_file(self, path, text, message):
        full = os.path.join(self.folder, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as file:
            file.write(text)
        self._git("add", "--", path)
        self._git("commit", "-q", "-m", message)

    def the_repository_uses_the_adapter(self, name, *values):
        """`adapter: <name>` in .watchbill/watchbill.yml, with each value given as `key=value`, committed on main."""
        with open(os.path.join(self.folder, ".watchbill", "watchbill.yml"), "a", encoding="utf-8") as file:
            file.write(f"adapter: {name}\n")
            for value in values:
                key, _, word = value.partition("=")
                file.write(f"{key}: {word}\n")
        self._git("add", "--", ".watchbill/watchbill.yml")
        self._git("commit", "-q", "-m", f"The adapter is {name}")

    def _stand_in(self, program, script):
        if not self.stand_ins:
            self.stand_ins = tempfile.mkdtemp(prefix="wb-acceptance-bin-")
        path = os.path.join(self.stand_ins, program)
        with open(path, "w", encoding="utf-8") as file:
            file.write("#!/bin/sh\n" + script)
        os.chmod(path, 0o755)

    def the_tool_answers_every_issue_with(self, program, text):
        """A stand-in of the tool, first on the PATH of `wb`, that prints the text for any words it is given and ends
        with 0, as `gh issue view` or `glab issue view` does for an issue whose text it is."""
        self._stand_in(program, "cat <<'TEXT'\n" + text + "\nTEXT\n")

    def the_record_of_the_job_of_the_text_should_name_the_adapter(self, text, name):
        """The intakes of the job on the one plan's line, the commits whose message names it by its line `job <hash>`,
        name the adapter and a SHA-256, the hash of the adapter's file (#188)."""
        blob = self._blob(text)
        record = "\n".join(
            message for message in (
                self._git_text("log", "-1", "--format=%B", commit)
                for commit in self._git_text("rev-list", "--first-parent", self._the_only_plan()).splitlines()
            ) if f"job {blob}" in message.splitlines()
        )
        if name not in record or not re.search(r"\b[0-9a-f]{64}\b", record):
            raise AssertionError(f"the record of the job names not the adapter {name} and a SHA-256: {record!r}")

    TRACKER_ADAPTER = (
        "name: {name}\n"
        "implements:\n"
        "  interface: \"1.0\"\n"
        "  kinds: [tracker]\n"
        "tools:\n"
        "  {program}: {{}}\n"
        "errors:\n"
        "  - otherwise: refused\n"
        "operations:\n"
    )

    def the_team_has_a_tracker_adapter(self, file, name, program, *operations):
        """A team's adapter in .watchbill/adapters/<file>.yml, committed on main, of the kind tracker, whose
        operations, the ones named (all of the kind where none is), each run the program."""
        operations = operations or ("issue_text", "issue_address")
        text = self.TRACKER_ADAPTER.format(name=name, program=program)
        for operation in operations:
            text += f"  {operation}:\n    run: [{program}, issue, \"{{issue}}\"]\n"
        self._commit_file(f".watchbill/adapters/{file}.yml", text, f"The adapter {name}")

    SERVER_ADAPTER = (
        "name: {name}\n"
        "implements:\n"
        "  interface: \"1.2\"\n"
        "  kinds: [change]\n"
        "tools:\n"
        "  server: {{}}\n"
        "errors:\n"
        "  - otherwise: refused\n"
        "operations:\n"
        "  change_text:\n    run: [server, text, \"{{change}}\"]\n"
        "  change_address:\n    run: [server, address, \"{{change}}\"]\n"
        "  change_of_branch:\n    run: [server, of-branch, \"{{branch}}\"]\n"
        "  draft_change:\n    run: [server, draft, \"{{branch}}\"]\n    stdin: description\n"
        "  change_review_requests:\n    run: [server, review-requests, \"{{change}}\"]\n"
        "  changes_review_requested:\n    run: [server, requested, \"{{identity}}\"]\n"
        "  change_approve:\n    run: [server, approve, \"{{change}}\", \"{{commit}}\"]\n"
    )

    def the_team_has_a_git_server_where_requests_a_review_of_change(self, name, login, identity, change):
        """A team's adapter of the kind change, interface 1.2, committed on main, whose program is a stand-in `server`
        first on the PATH of `wb`: it answers that the change waits for a review by the identity, requested by the
        login, as `<change> <login>` for the changes and `<identity> <login>` for one change, a request to a line (the
        forms the fitting out of #616 proposes), and writes each call it is given to a log."""
        self._commit_file(f".watchbill/adapters/{name.replace('/', '-')}.yml", self.SERVER_ADAPTER.format(name=name),
                          f"The adapter {name}")
        if not self.stand_ins:
            self.stand_ins = tempfile.mkdtemp(prefix="wb-acceptance-bin-")
        self.server_log = os.path.join(self.stand_ins, "server.log")
        self._stand_in(
            "server",
            f"echo \"$*\" >> '{self.server_log}'\n"
            "case \"$1\" in\n"
            f"  requested) echo '{change} {login}' ;;\n"
            f"  review-requests) echo '{identity} {login}' ;;\n"
            "esac\n",
        )

    def the_git_server_should_have_been_asked_to_approve_nothing(self):
        calls = ""
        if os.path.exists(self.server_log):
            with open(self.server_log, encoding="utf-8") as file:
                calls = file.read()
        if any(line.startswith("approve") for line in calls.splitlines()):
            raise AssertionError(f"wb asked the git server to approve: {calls!r}")

    def wb_should_say(self, *texts):
        """Each text is in what `wb` wrote, on standard output or standard error."""
        said = self.result.stdout + self.result.stderr
        for text in texts:
            if text not in said:
                raise AssertionError(f"{text!r} is not in what wb said.\nstdout: {self.result.stdout}\n"
                                     f"stderr: {self.result.stderr}")

    def standard_error_should_contain(self, text):
        if text not in self.result.stderr:
            raise AssertionError(f"{text!r} is not in what wb wrote on standard error: {self.result.stderr!r}")

    def standard_output_should_match(self, pattern):
        if not re.search(pattern, self.result.stdout):
            raise AssertionError(f"what wb wrote on standard output does not match {pattern!r}: {self.result.stdout!r}")

    CHECKOUT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

    def the_readme_should_link_to(self, address):
        """README.md of this checkout holds a link whose target is the address."""
        with open(os.path.join(self.CHECKOUT, "README.md"), encoding="utf-8") as file:
            if f"]({address})" not in file.read():
                raise AssertionError(f"README.md holds no link to {address}")

    RUN_RECORD = re.compile(r"\Abuild-[0-9]{4}-[0-9]{2}-[0-9]{2}-[0-9a-f]{7,40}\.md\Z")

    def each_record_of_a_verification_should_name_its_build_and_the_sums_it_installed(self):
        """verification/runs/ of this checkout holds at least one record, each named `build-<date>-<commit>.md`, and
        each giving `wb --version` and a SHA-256 of the RPMs installed (#399)."""
        folder = os.path.join(self.CHECKOUT, "verification", "runs")
        names = sorted(os.listdir(folder)) if os.path.isdir(folder) else []
        records = [name for name in names if name.endswith(".md")]
        if not records:
            raise AssertionError(f"{folder} holds no record of a run")
        for name in records:
            if not self.RUN_RECORD.match(name):
                raise AssertionError(f"{name} is not named build-<date>-<commit>.md")
            with open(os.path.join(folder, name), encoding="utf-8") as file:
                text = file.read()
            if "wb --version" not in text or not re.search(r"\b[0-9a-f]{64}\b", text):
                raise AssertionError(f"{name} gives not wb --version and the SHA-256 of the RPMs installed")

    # A needs_person with no question open (#722).

    VIEW_NEEDS_PERSON = "The view holds no Cargo.toml and only part of src/, so the tests cannot be built.\n"

    def the_planner_wrote_the_file_of_the_plan_with_no_questions(self, plan):
        """On the plan's ref: the planner's round 1, its plan's file with no questions as the entry `file.yml` of a
        signed commit `[file] <plan>` after the stamp, as a planner round writes it (#404), and the record of its end,
        `completed`. Nothing is accepted."""
        self._record_on_plan(plan, "[stamp] planner round 1\nrole: planner\ntime: 2026-12-01T10:00:00Z")
        stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        blob = subprocess.run(["git", "hash-object", "-w", "--stdin"], cwd=self.folder,
                              input=self.PLANS_FILE.format(plan=plan), capture_output=True, text=True,
                              check=True).stdout.strip()
        # The record is written as any other, and then again with the file added to its tree.
        self._record_on_plan(plan, f"[file] {plan}")
        written = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        message = subprocess.run(["git", "log", "-1", "--format=%B", written], cwd=self.folder, capture_output=True,
                                 text=True, check=True).stdout
        entries = self._git_text("ls-tree", stamp)
        tree = subprocess.run(["git", "mktree"], cwd=self.folder, input=f"{entries}\n100644 blob {blob}\tfile.yml\n",
                              capture_output=True, text=True, check=True).stdout.strip()
        commit = subprocess.run(["git", "commit-tree", tree, "-S", "-p", stamp, "-F", "-"], cwd=self.folder,
                                input=message, capture_output=True, text=True, check=True).stdout.strip()
        self._git("update-ref", f"refs/watchbill/plans/{plan}", commit, written)
        self._record_on_plan(plan, f"[end] {stamp}", "end: completed\nseconds: 60")

    def the_tester_of_the_plan_ended_its_round_needing_a_person(self, plan):
        """On the plan's ref, after what is there: the tester's round 1, which ended needing a person for what no round
        can mend, `[needs_person] <plan>.tester` with its reason, and then `completed`. No question is asked (#722)."""
        self._round_on_plan(plan, "tester", 1, end=None)
        stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        self._record_on_plan(plan, f"[needs_person] {plan}.tester", self.VIEW_NEEDS_PERSON)
        self._record_on_plan(plan, f"[end] {stamp}", "end: completed\nseconds: 60")

    PLANNER_NEEDS_PERSON = "The answers came back and the planner did not ask again.\n"

    def the_planner_of_the_plan_ended_its_round_needing_a_person(self, plan):
        """On the plan's ref: the planner's round 1, which ended needing a person, `[needs_person] <plan>` with its
        reason, and then `completed`. No question is asked: the case #557 made the planner's next round."""
        self._round_on_plan(plan, "planner", 1, end=None)
        stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        self._record_on_plan(plan, f"[needs_person] {plan}", self.PLANNER_NEEDS_PERSON)
        self._record_on_plan(plan, f"[end] {stamp}", "end: completed\nseconds: 60")

    def the_move_of_the_plan_should_be(self, plan, move, person_move):
        """`move` and `person_move` of the plan's line of `wb status --format json` are the ones given; `null` is a
        `person_move` of null."""
        line = self._plan_line(plan)
        expected = None if person_move == "null" else person_move
        if line.get("move") != move or line.get("person_move") != expected:
            raise AssertionError(f"the plan {plan} has move {line.get('move')!r} and person_move "
                                 f"{line.get('person_move')!r}, not {move} and {person_move}")

    # A plan's file that holds questions, refused by wb accept in one line (#725).

    FILE_QUESTIONS = (
        "questions:\n"
        "  - |\n"
        "    {plan}.q1: Which brake does the plan mean?\n"
        "    Why it matters: the tests check one brake or the other.\n"
        "\n"
        "    1. (planner) The front brake.\n"
        "    2. (planner) The rear brake.\n"
        "\n"
        "    Suggested: 1, because the job names the front brake first.\n"
        "  - |\n"
        "    {plan}.q2: Which word names the torque the controller holds?\n"
        "    Why it matters: the word goes into the requirements.\n"
        "\n"
        "    1. (planner) `holding torque`.\n"
        "    2. (planner) `brake torque`.\n"
        "\n"
        "    Suggested: 1, because the job says it.\n"
    )

    ASKED = (
        "q1: Which brake does the plan mean?\n"
        "<details>\n\n"
        "Why it matters: the tests check one brake or the other.\n\n"
        "1. (planner) The front brake.\n"
        "2. (planner) The rear brake.\n\n"
        "Suggested: 1, because the job names the front brake first.\n\n"
        "</details>\n\n"
        "q2: Which word names the torque the controller holds?\n"
        "<details>\n\n"
        "Why it matters: the word goes into the requirements.\n\n"
        "1. (planner) `holding torque`.\n"
        "2. (planner) `brake torque`.\n\n"
        "Suggested: 1, because the job says it.\n\n"
        "</details>\n"
    )

    def the_planner_asked_two_questions_in_the_file_of_the_plan(self, plan):
        """On the plan's ref: the planner's round 1, its plan's file holding two questions, each of several lines, as
        the entry `file.yml` of a signed commit `[file] <plan>` after the stamp; the questions commit
        `[questions] <plan> q1 q2` that `wb start planner` writes after the session; and the record of its end,
        `completed`. Nothing is answered and nothing is accepted."""
        self._record_on_plan(plan, "[stamp] planner round 1\nrole: planner\ntime: 2026-12-01T10:00:00Z")
        stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        text = self.PLANS_FILE.format(plan=plan).replace("questions: []\n", self.FILE_QUESTIONS.format(plan=plan))
        blob = subprocess.run(["git", "hash-object", "-w", "--stdin"], cwd=self.folder, input=text,
                              capture_output=True, text=True, check=True).stdout.strip()
        # The record is written as any other, and then again with the file added to its tree.
        self._record_on_plan(plan, f"[file] {plan}")
        written = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        message = subprocess.run(["git", "log", "-1", "--format=%B", written], cwd=self.folder, capture_output=True,
                                 text=True, check=True).stdout
        entries = self._git_text("ls-tree", stamp)
        tree = subprocess.run(["git", "mktree"], cwd=self.folder, input=f"{entries}\n100644 blob {blob}\tfile.yml\n",
                              capture_output=True, text=True, check=True).stdout.strip()
        commit = subprocess.run(["git", "commit-tree", tree, "-S", "-p", stamp, "-F", "-"], cwd=self.folder,
                                input=message, capture_output=True, text=True, check=True).stdout.strip()
        self._git("update-ref", f"refs/watchbill/plans/{plan}", commit, written)
        self._record_on_plan(plan, f"[questions] {plan} q1 q2", self.ASKED)
        self._record_on_plan(plan, f"[end] {stamp}", "end: completed\nseconds: 60")

    def the_person_answered_every_question_of_the_plan(self, plan):
        """On the plan's ref, after the planner's round: the answers commit `[answers] <plan> q1>planner q2>planner`,
        each answer the suggested choice, signed as `wb answer` writes it. No planner's round has come after it, so the
        answers are not folded into the plan's file."""
        self._record_on_plan(plan, f"[answers] {plan} q1>planner q2>planner", "q1: 1\nq2: 1\n")

    def standard_error_should_be_one_line(self):
        """`wb` wrote exactly one line on standard error."""
        lines = self.result.stderr.splitlines()
        if len(lines) != 1:
            raise AssertionError(f"wb wrote {len(lines)} lines on standard error, not one: {self.result.stderr!r}")

    def the_lines_after_the_refusal_should_be_the_names(self, *names):
        """After the refusal's own line, standard error holds the names given, one to a line, in that order, each after
        a tab and with nothing else on its line, as `git status` lists files (WB-TASK-266; the owner, 2026-12-09,
        gap 19c of #721)."""
        lines = self.result.stderr.splitlines()[1:]
        if lines != ["\t" + name for name in names]:
            raise AssertionError(f"the lines after the refusal are not the names {list(names)}: {self.result.stderr!r}")

    # The plan's ref is the only record: wb reads no tracker and no change (#846).

    NOTICES = ("issue_comment", "change_comment")
    PATTERNS = (
        ("issue_text", "issue"),
        ("issue_address", "issue"),
        ("issue_comments", "issue"),
        ("issue_comment_bodies", "issue"),
        ("change_text", "change"),
        ("change_address", "change"),
        ("change_comments", "change"),
        ("change_comment_bodies", "change"),
        ("change_of_branch", "branch"),
        ("issue_comment", "issue"),
        ("change_comment", "change"),
    )
    TRACKER_SCRIPT = (
        "here=${0%/*}\n"
        'echo "$*" >> "$here/calls"\n'
        'if [ -e "$here/cut-off" ]; then echo "The tracker cannot be reached." >&2; exit 1; fi\n'
        "case $1 in\n"
        "  issue_comment|change_comment)\n"
        '    if [ -e "$here/takes-no-notice" ]; then echo "The notice was not taken." >&2; exit 1; fi\n'
        '    cat >> "$here/posted" ;;\n'
        '  *) if [ -e "$here/answer.$1" ]; then cat "$here/answer.$1"; fi ;;\n'
        "esac\n"
    )

    def the_team_has_a_tracker_whose_every_call_is_written_down(self):
        """A stand-in `tracker`, first on the PATH of `wb`, that each pattern of .watchbill/watchbill.yml runs, the two
        that post a notice among them, committed on main. It writes each call to a file of its own and answers what the
        test gave it. It is called once here, as a pattern calls it, so that a file with no call says that `wb` asked
        nothing, and not that the stand-in writes nothing down."""
        self._stand_in("tracker", self.TRACKER_SCRIPT)
        path = os.path.join(self.folder, ".watchbill", "watchbill.yml")
        with open(path, encoding="utf-8") as file:
            text = file.read()
        if "tracker: none\n" not in text:
            raise AssertionError(f"watchbill.yml has no line `tracker: none` to change: {text!r}")
        text = text.replace("tracker: none\n", "tracker: github\n")
        for key, word in self.PATTERNS:
            text += f"{key}: 'tracker {key} {{{word}}}'\n"
        for key in ("issues_comments", "changes_of_branches"):
            text += f"{key}: 'tracker {key}'\n"
        self._commit_file(".watchbill/watchbill.yml", text, "The tracker is a stand-in")
        self._tracker_answers("issue_text", "Asked once by the test.\n")
        said = subprocess.run(["/bin/sh", "-c", "tracker issue_text 1"], env=self._environment(), capture_output=True,
                              text=True, check=True).stdout
        if said != "Asked once by the test.\n" or self._tracker_calls() != ["issue_text 1"]:
            raise AssertionError(f"the stand-in of the tracker does not work: {said!r}, {self._tracker_calls()}")
        os.remove(os.path.join(self.stand_ins, "calls"))
        self._tracker_answers("issue_text", "The text of the issue, as the tracker has it now.\n")
        self._tracker_answers("change_text", "The description of the change.\n")

    def _tracker_answers(self, key, text):
        with open(os.path.join(self.stand_ins, f"answer.{key}"), "w", encoding="utf-8") as file:
            file.write(text)

    def _tracker_calls(self):
        path = os.path.join(self.stand_ins, "calls")
        if not os.path.exists(path):
            return []
        with open(path, encoding="utf-8") as file:
            return file.read().splitlines()

    def the_tracker_should_never_have_been_read(self):
        """No call of `wb` to the stand-in of the tracker is a read. A notice, `issue_comment` or `change_comment`,
        is none."""
        reads = [call for call in self._tracker_calls() if call.split(" ")[0] not in self.NOTICES]
        if reads:
            raise AssertionError(f"wb read the tracker: {reads}")

    def the_tracker_is_cut_off(self):
        """Every call to the tracker fails from now on, as on a machine that does not reach it."""
        with open(os.path.join(self.stand_ins, "cut-off"), "w", encoding="utf-8"):
            pass

    def the_tracker_takes_no_notice(self):
        """Every notice `wb` posts fails from now on."""
        with open(os.path.join(self.stand_ins, "takes-no-notice"), "w", encoding="utf-8"):
            pass

    def the_team_has_no_pattern_for_a_notice(self):
        """The patterns that post a notice are taken out of .watchbill/watchbill.yml, committed on main."""
        with open(os.path.join(self.folder, ".watchbill", "watchbill.yml"), encoding="utf-8") as file:
            lines = file.read().splitlines(keepends=True)
        kept = [line for line in lines if line.split(":")[0] not in self.NOTICES]
        if len(lines) - len(kept) != len(self.NOTICES):
            raise AssertionError(f"watchbill.yml does not hold the patterns {self.NOTICES}: {lines!r}")
        self._commit_file(".watchbill/watchbill.yml", "".join(kept), "No notice is posted")

    def the_tracker_has_the_change_of_the_branch(self, change, branch):
        """The tracker answers that the open change of the branch is the one given."""
        self._tracker_answers("change_of_branch", f"{change}\n")
        self._tracker_answers("changes_of_branches", f"{branch} {change}\n")

    def the_change_holds_the_review_of_the_plan(self, plan, *findings):
        """The one comment of the change is the reviewer's of round 1, as `wb` posts it, with the findings given. It
        takes the place of every comment that was there."""
        names = "".join(f" f{finding.split('.')[0]}" for finding in findings if re.match(r"[0-9]+\. ", finding))
        first = f"[reviewer] {plan} round 1{names}"
        self._tracker_answers("change_comments", first + "\n")
        self._tracker_answers("change_comment_bodies", "\n".join((first, *findings)) + "\n\0")

    def the_change_holds_no_comment(self):
        """Every comment of the change is taken away."""
        self._tracker_answers("change_comments", "")
        self._tracker_answers("change_comment_bodies", "")

    def the_issue_of_the_plan_holds_a_question(self, plan):
        """The one comment of the plan's issue is a question of the planner, as `wb` posted it until 0.12.0."""
        self._tracker_answers("issue_comments", f"[questions] {plan} q1\n")
        self._tracker_answers("issue_comment_bodies", f"[questions] {plan} q1\n{self.QUESTION}\0")

    def the_plan_is_accepted(self, plan):
        """`wb accept <plan>`, by the person who may sign."""
        self.run_wb("accept", plan)
        self.exit_status_should_be(0)

    def the_plan_has_been_built(self, plan, branch):
        """On the plan's ref: round 1 of the tester and of the coder, each with an end that names the branch, its head and
        how long it ran, and no commit taken back."""
        head = self._git_text("rev-parse", branch)
        for role in ("tester", "coder"):
            self._round_on_plan(plan, role, 1, end=None)
            stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
            self._record_on_plan(plan, f"[end] {stamp}",
                                 f"branch: {branch}\nhead: {head}\nend: completed\nseconds: 60")

    def the_reviewer_ends_its_round_on_the_plan_with(self, plan, change, *findings):
        """`wb start reviewer` of the plan at a terminal, in a view, with a session that writes the lines given as its
        findings and ends with 0. What `wb start` ends with is not looked at, as a notice may fail; the session must have
        run: the last stamp on the plan's ref is the reviewer's of round 1, and the record of its end comes after it."""
        words = " ".join(f'"{finding}"' for finding in findings)
        self._organisation_with_resources("", "", f'printf "%s\\n" {words} > /run/watchbill/change_comment')
        self.start_the_role_at_a_terminal("reviewer", plan, change)
        self._the_round_ended(plan, "reviewer")

    def _the_round_ended(self, plan, role):
        self.the_last_stamp_on_the_plan_should_have_the_line(plan, f"[stamp] {role} round 1")
        ref = f"refs/watchbill/plans/{plan}"
        for commit in self._git_text("rev-list", "--first-parent", ref).splitlines():
            first = self._git_text("log", "-1", "--format=%B", commit).splitlines()[0]
            if first.startswith("[end] "):
                return
            if first.startswith("[stamp] "):
                break
        raise AssertionError(f"the round of the {role} has no record of its end.\nstdout: {self.result.stdout}\n"
                             f"stderr: {self.result.stderr}")

    SHOW_WHAT_IS_GIVEN = 'printf "%s\\n" "$0"; cat .watchbill/issue/* /run/watchbill/in/* 2>/dev/null; exit 0'

    def the_session_of_the_role_shows_what_it_is_given(self, role, plan, change=None):
        """`wb start <role>` of the plan at a terminal, in a view, with a session that prints its prompt and every file
        `wb` gives it, in its view and in the folder of what is brought in, and ends with 0. The session must have
        run, or the test fails with what `wb start` said."""
        self._organisation_with_resources("", "", self.SHOW_WHAT_IS_GIVEN)
        self.start_the_role_at_a_terminal(role, plan, change)
        stamps = self._stamps_on_plan(plan)
        if not stamps or not stamps[0].startswith(f"[stamp] {role} round 1\n"):
            raise AssertionError(f"no session of the {role} started: {self.result.stderr!r}")

    def the_session_should_have_been_given(self, text):
        """What the session printed of what it was given holds the text."""
        if text not in self.result.stdout:
            raise AssertionError(f"the session was not given {text!r}. Of what it was given, the last lines are: "
                                 f"{self.result.stdout.splitlines()[-12:]}")

    def the_session_should_not_have_been_given(self, text):
        """What the session printed of what it was given does not hold the text."""
        if text in self.result.stdout:
            raise AssertionError(f"the session was given {text!r}")

    def the_status_of_the_plan(self, plan):
        """What `wb status` says: of every plan and of the one plan, for a person and as JSON, with what each ends
        with. The last one run is the JSON of the one plan."""
        said = []
        for words in (("status",), ("status", plan), ("status", "--format", "json"),
                      ("status", plan, "--format", "json")):
            self.run_wb(*words)
            shown = "wb " + " ".join(words)
            said += [f"{shown}: {line}" for line in self.result.stdout.splitlines()]
            said.append(f"{shown}: ended with {self.result.returncode}")
        return "\n".join(said)

    def the_status_should_be_the_same(self, before, after):
        """Two answers of `The Status Of The Plan` are the same, line by line."""
        before, after = before.splitlines(), after.splitlines()
        if before != after:
            changed = [(old, new) for old, new in zip_longest(before, after) if old != new]
            cut = [tuple(str(line)[:400] for line in pair) for pair in changed[:3]]
            raise AssertionError(f"wb status changed, in {len(changed)} lines. The first, before and after: {cut}")

    def the_review_of_the_plan_should_have_findings_open(self, plan, count):
        """`review` of the plan's line of `wb status <plan> --format json` is round 1 with the number of findings of the
        level `must` or `open` given."""
        self.run_wb("status", plan, "--format", "json")
        self.exit_status_should_be(0)
        review = self._plan_line(plan).get("review")
        if not isinstance(review, dict) or (review.get("round"), review.get("findings_open")) != (1, int(count)):
            raise AssertionError(f"the review of the plan is {review!r}, not round 1 with {count} findings open")

    def the_next_role_of_the_plan_should_be(self, plan, role):
        """`waits_for` of the plan's line of `wb status <plan> --format json` names the role."""
        self.run_wb("status", plan, "--format", "json")
        self.exit_status_should_be(0)
        waits = self._plan_line(plan).get("waits_for")
        if not isinstance(waits, dict) or waits.get("role") != role:
            raise AssertionError(f"the plan waits for {waits!r}, not for the {role}")

    def the_next_step_of_the_plan_should_be_to_merge(self, plan, what):
        """`wb status` and `wb status <plan>` both say `next: you (merge <what>)`."""
        for words in (("status",), ("status", plan)):
            self.run_wb(*words)
            self.exit_status_should_be(0)
            self.standard_output_should_contain(f"next: you (merge {what})")

    def take_the_job_in(self, name, text, way, source=None):
        """`wb plan -b <name>` with the text in a file (`file`) or on standard input (`standard input`), and with
        `--source` where a source is given."""
        words = ["plan", "-b", name] + (["--source", source] if source else [])
        self._run_wb_with_text(words, [text], way)

    def the_source_of_the_issue(self, name):
        """The line of the pattern `issue_text` filled with the plan's name, as a person who pipes an issue's text into
        `wb` gives it with `--source`."""
        return f"tracker issue_text {name}"

    def take_the_job_in_from_the_tracker(self, name, issue):
        """`wb plan -b <name> --from github <issue>`, the words that had `wb` read an issue's text until #846."""
        self.run_wb("plan", "-b", name, "--from", "github", issue)

    def start_the_reviewer_of_a_change_with_no_plan(self, change, branch):
        """`wb start reviewer --change <change> --branch <branch>` at a terminal, with no plan. How it ends is not looked
        at here, but that the command was used rightly."""
        self.start_the_role_at_a_terminal("reviewer", f"--branch={branch}", change)
        self.exit_status_should_not_be(2)

    def _run_wb_with(self, words, given="", env=None):
        """`wb` with the words given, the text on standard input, and the variables given beside the environment."""
        self.result = subprocess.run([os.environ.get("WB", "wb"), *words], cwd=self.folder, input=given,
                                     capture_output=True, text=True, env={**self._environment(), **(env or {})})

    def _run_wb_with_text(self, words, lines, way):
        """`wb` with the words given and the lines as its text: by `-F <file>` (`file`), by `-F -` (`standard input`),
        by a `-m` for each line (`words`), or the first line by `-F <file>` and each other by a `-m` (`file and words`)."""
        path = os.path.join(self.folder, ".git", "given.txt")
        in_file = {"file": lines, "file and words": lines[:1]}.get(way, [])
        if in_file:
            with open(path, "w", encoding="utf-8") as file:
                file.write("\n".join(in_file) + "\n")
        in_words = {"words": lines, "file and words": lines[1:]}.get(way, [])
        more, given = (["-F", path] if in_file else []), ""
        for line in in_words:
            more += ["-m", line]
        if way == "standard input":
            more, given = ["-F", "-"], "\n".join(lines) + "\n"
        if not more:
            raise AssertionError(f"{way!r} is no way to give a text")
        self._run_wb_with([*words, *more], given)

    def answer_the_plan_by(self, way, plan, *lines):
        """`wb answer <plan>` with the lines given as one text: in a file, on standard input, in words, or in a file and
        words, as `-F` and `-m` add up (#846)."""
        self._run_wb_with_text(["answer", plan], list(lines), way)

    def bring_the_findings_of_a_person_in(self, plan, *findings):
        """`wb answer <plan> -F <file> -m <finding>`: the first finding in a file, each other in words. The words are
        proposed: #846 gives the example `wb answer -F findings.txt -m "3. note ..."`, and leaves the command to the
        child that cuts the read of the findings."""
        self._run_wb_with_text(["answer", plan], list(findings), "file and words")

    def tell_wb_the_change_of_the_plan(self, plan, change):
        """`wb answer <plan> -m "change: <change>"`. The words are proposed: #846 and #858 say that whoever opens the
        change gives its number as text, by `-m` or `-F`, and give no form."""
        self._run_wb_with(["answer", plan, "-m", f"change: {change}"])

    def the_ref_of_the_plan_is_kept_as_it_is(self, plan):
        """The tip of the plan's ref, for `The Ref Of The Plan Should Be As It Was` and `The Ref Of The Plan Is Put Back`."""
        self.before_answers = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")

    def the_ref_of_the_plan_should_be_as_it_was(self, plan):
        """No commit came onto the plan's ref: nothing is recorded, not a half of it either."""
        now = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        if now != self.before_answers:
            raise AssertionError(f"the plan's ref moved from {self.before_answers} to {now}: "
                                 f"{self._git_text('log', '-1', '--format=%B', now)!r}")

    def the_ref_of_the_plan_is_put_back(self, plan):
        """The plan's ref is as it was kept, so that the same questions are open again."""
        self._git("update-ref", f"refs/watchbill/plans/{plan}", self.before_answers)

    def the_record_of_the_answers(self, plan):
        """The messages of the commits that came onto the plan's ref since it was kept, oldest first, each signed."""
        ref = f"refs/watchbill/plans/{plan}"
        commits = self._git_text("rev-list", "--reverse", "--first-parent", f"{self.before_answers}..{ref}").splitlines()
        if not commits:
            raise AssertionError(f"nothing came onto the plan's ref.\nstdout: {self.result.stdout}\n"
                                 f"stderr: {self.result.stderr}")
        for commit in commits:
            if "\ngpgsig " not in self._git_text("cat-file", "commit", commit):
                raise AssertionError(f"the commit {commit} is not signed")
        return "\n\n".join(self._git_text("log", "-1", "--format=%B", commit) for commit in commits)

    def the_record_should_hold(self, record, *lines):
        """Each line given is a whole line of the record."""
        missing = [line for line in lines if line not in record.splitlines()]
        if missing:
            raise AssertionError(f"the record has no line {missing}: {record!r}")

    def the_records_should_be_the_same(self, first, second):
        if first != second:
            raise AssertionError(f"the records differ: {first!r} is not {second!r}")

    def every_question_of_the_plan_should_be_answered(self, plan, *names):
        """`questions` of the plan's line of `wb status <plan> --format json` is empty, and `answered` holds the questions
        given, in that order."""
        self._questions_should_be(plan, [], [f"{plan}.{name}" for name in names])

    def every_question_of_the_plan_should_be_open(self, plan, *names):
        """`questions` of the plan's line holds the questions given, in that order, and `answered` is empty."""
        self._questions_should_be(plan, [f"{plan}.{name}" for name in names], [])

    def _questions_should_be(self, plan, questions, answered):
        self.run_wb("status", plan, "--format", "json")
        self.exit_status_should_be(0)
        line = self._plan_line(plan)
        if line.get("questions") != questions or line.get("answered") != answered:
            raise AssertionError(f"the questions open are {line.get('questions')!r} and those answered "
                                 f"{line.get('answered')!r}, not {questions} and {answered}")

    def the_answers_should_be_refused_in_one_line_saying(self, *texts):
        """`wb answer` did not end with 0, and said why on one line, `wb answer: ...`, that holds every text."""
        self.exit_status_should_not_be(0)
        lines = self.result.stderr.splitlines()
        if len(lines) != 1 or not lines[0].startswith("wb answer:") or any(text not in lines[0] for text in texts):
            raise AssertionError(f"not one line `wb answer: ...` that holds {list(texts)}: {self.result.stderr!r}")

    def the_text_should_be_refused_whole_naming_the_line(self, number):
        """As `The Answers Should Be Refused In One Line Saying`, with `line <number>` and what was `expected`. The words
        are proposed: #846 says that the one line names the line and what was expected."""
        self.the_answers_should_be_refused_in_one_line_saying(f"line {number}", "expected")

    # What a role that builds sees, and what is said where it cannot build (#827).

    NEEDS = ("case {file} in tests/*) echo src/brake.c; echo src/pedal.c; echo src/valve.c; echo Makefile;; "
             "src/brake.c) echo src/units.h;; esac")

    def _the_project_is_committed_with(self, lines):
        for path, text in (("Makefile", "check: ; sh tests/test_brake.sh\n"), ("tools/flags.mk", "FLAGS = -O2\n"),
                           ("src/brake.c", "int torque;\n"),
                           ("src/pedal.c", "int pedal;\n"),
                           ("src/valve.c", "int valve;\n"), ("src/units.h", "typedef int nm;\n"),
                           ("tests/test_brake.sh", "exit 0\n")):
            os.makedirs(os.path.dirname(os.path.join(self.folder, path)), exist_ok=True)
            with open(os.path.join(self.folder, path), "w", encoding="utf-8") as file:
                file.write(text)
            self._git("add", "--", path)
        with open(os.path.join(self.folder, ".watchbill", "watchbill.yml"), "a", encoding="utf-8") as file:
            file.write("build_files: [Makefile, tools/flags.mk]\ntests: [tests]\n" + lines)
        self._git("add", "--", ".watchbill/watchbill.yml")
        self._git("commit", "-q", "-m", "The project, and what its build is")

    def the_project_says_what_its_files_need_to_build(self):
        """A project of a Makefile and tools/flags.mk, which `build_files` names, code and one test, committed; `needs`
        says that the test needs src/brake.c, src/pedal.c, src/valve.c and the Makefile, and src/brake.c src/units.h."""
        self._the_project_is_committed_with(f"needs: '{self.NEEDS}'\n")

    def the_project_does_not_say_what_its_files_need_to_build(self):
        """The same project, with `build_files` and no `needs`."""
        self._the_project_is_committed_with("")

    def the_planner_wrote_the_file_of_the_plan_where_each_role_reads(self, plan, *reads):
        """As `The Planner Wrote The File Of The Plan With No Questions`, with `changes` src/brake.c and the test, and the files that
        each role reads given as `<role>=<path>,<path>`. A role not given reads nothing beside them."""
        text = self.PLANS_FILE.replace("changes: []", "changes: [src/brake.c, tests/test_brake.sh]")
        for one in reads:
            role, _, paths = one.partition("=")
            text = text.replace(f"  {role}: []\n", f"  {role}: [{paths.replace(',', ', ')}]\n")
        self.PLANS_FILE = text
        self.the_planner_wrote_the_file_of_the_plan_with_no_questions(plan)

    def the_view_of_the_role_should_hold(self, role, plan, *paths):
        """`wb view <plan> <role>` ends with 0 and prints each of the paths on a line of its own, once."""
        self._look_at_the_view(role, plan)
        lines = self.result.stdout.splitlines()
        for path in paths:
            if lines.count(path) != 1:
                raise AssertionError(f"the view of the {role} does not hold {path} once: {lines!r}")

    def the_view_of_the_role_should_not_hold(self, role, plan, path):
        self._look_at_the_view(role, plan)
        if path in self.result.stdout.splitlines():
            raise AssertionError(f"the view of the {role} holds {path}: {self.result.stdout!r}")

    def _look_at_the_view(self, role, plan):
        self.run_wb("view", plan, role)
        self.exit_status_should_be(0)

    def why_the_role_sees_the_path_should_be_said_as(self, role, plan, path, why):
        """`wb view <plan> <path>` says the line `<role>: <why>`."""
        self.run_wb("view", plan, path)
        if f"{role}: {why}" not in self.result.stdout.splitlines():
            raise AssertionError(f"no line `{role}: {why}`: {self.result.stdout!r} {self.result.stderr!r}")

    def accept_the_file_of_the_plan(self, plan):
        self.run_wb("accept", plan)

    def the_lists_should_be_refused_for(self, role, file, path):
        """`wb accept` ended with 1, and named the role, the file and the path it needs on one line."""
        self.exit_status_should_be(1)
        if not any(role in line and file in line and path in line for line in self.result.stderr.splitlines()):
            raise AssertionError(f"no line names {role}, {file} and {path}: {self.result.stderr!r}")

    def wb_should_have_said_on_a_line(self, line):
        """The line, whole, on standard error, once."""
        if self.result.stderr.splitlines().count(line) != 1:
            raise AssertionError(f"not once on standard error: {line!r}: {self.result.stderr!r}")

    def a_session_of_the_tester_tries_to_change_the_makefile(self, plan):
        """`wb start tester` of the plan at a terminal, in a view, with a session that prints the Makefile, then tries to
        write it, delete it and put another in its place, and to put another tools/flags.mk in place by moving the folder
        tools away, and says which of these it could do. The session must have run."""
        self._the_session_of_the_tester_does(plan, "cat Makefile; "
                                             "(echo more >> Makefile) 2>/dev/null && echo could-write; "
                                             "rm -f Makefile 2>/dev/null && echo could-delete; "
                                             "echo other > other; mv -f other Makefile 2>/dev/null && echo could-replace; "
                                             "rm -f other; cat tools/flags.mk; "
                                             "mv tools old 2>/dev/null && mkdir tools && echo other > tools/flags.mk "
                                             "&& echo could-replace-by-the-folder; echo the-session-ran")
        self.standard_output_should_contain("the-session-ran")

    def a_session_of_the_tester_says_it_ran(self, plan, *commands):
        """`wb start tester` of the plan at a terminal, in a view, with a session that writes the commands given, one to a
        line, to the file where it says which tests it ran, and nothing where none is given."""
        words = " ".join(f'"{command}"' for command in commands)
        self._the_session_of_the_tester_does(
            plan, f'printf "%s\\n" {words} > /run/watchbill/tests_run; exit 0' if commands else "exit 0")

    def _the_session_of_the_tester_does(self, plan, script):
        self._organisation_with_resources("", "", script)
        self.start_the_role_at_a_terminal("tester", plan)
        self._the_round_ended(plan, "tester")

    def the_end_of_the_last_round_should_hold(self, plan, *lines):
        """The lines `tests run:` of the newest signed end on the plan's ref are the ones given, in their order."""
        for commit in self._git_text("rev-list", "--first-parent", f"refs/watchbill/plans/{plan}").splitlines():
            message = self._git_text("log", "-1", "--format=%B", commit).splitlines()
            if message and message[0].startswith("[end] "):
                found = [line for line in message if line.startswith("tests run:")]
                if found != list(lines):
                    raise AssertionError(f"the end says {found!r} of the tests, not {list(lines)!r}: {message!r}")
                return
        raise AssertionError("the plan's ref holds no end of a round")

    def the_tester_of_the_plan_ended_its_round_saying_of_its_tests(self, plan, *lines):
        """On the plan's ref: the tester's round 1 and its signed end, `completed`, with the lines given after `seconds:`."""
        self._round_on_plan(plan, "tester", 1, end=None)
        stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        self._record_on_plan(plan, f"[end] {stamp}", "\n".join(["end: completed", "seconds: 60", *lines]))

    def the_build_files_of_this_repository_should_name(self, *paths):
        """`build_files` of the .watchbill/watchbill.yml of the repository of `wb` itself names each of the paths."""
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        with open(os.path.join(root, ".watchbill", "watchbill.yml"), encoding="utf-8") as file:
            found = [line for line in file if line.startswith("build_files:")]
        named = re.findall(r"[^\s,'\"\[\]]+", found[0].partition(":")[2]) if found else []
        for path in paths:
            if path not in named:
                raise AssertionError(f"build_files of this repository does not name {path}: {named!r}")

    def the_needs_of_this_repository_should_print_for(self, path, *folders):
        """`needs` of the .watchbill/watchbill.yml of the repository of `wb` itself, filled with the path and run at its
        root, prints each file that git tracks in the folders, and no path twice; with no folder it prints nothing."""
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        with open(os.path.join(root, ".watchbill", "watchbill.yml"), encoding="utf-8") as file:
            found = [line[len("needs:"):].strip() for line in file if line.startswith("needs:")]
        if len(found) != 1:
            raise AssertionError("the watchbill.yml of this repository has no line `needs:`")
        pattern = found[0]
        if pattern.startswith("'"):
            pattern = pattern[1:-1].replace("''", "'")
        run = subprocess.run(["sh", "-c", pattern.replace("{file}", f"'{path}'")], cwd=root, capture_output=True,
                             text=True, check=True)
        wanted = []
        for folder in folders:
            listed = subprocess.run(["git", "-c", f"safe.directory={root}", "ls-files", "--", folder], cwd=root,
                                    capture_output=True, text=True, check=True).stdout.splitlines()
            if not listed:
                raise AssertionError(f"git tracks no file in {folder}")
            wanted += listed
        if sorted(run.stdout.splitlines()) != sorted(wanted):
            raise AssertionError(f"for {path} it prints {run.stdout.splitlines()!r}, not {sorted(wanted)!r}")

    # A relay (#846): a key that may record a person's answer for that person.

    def a_stand_in_of_the_person_has_a_key_with_the_role(self, identity, role):
        """A second SSH key made for the test, named in .watchbill/signers for the identity with the one role given, and
        committed. The role `relay` is the word #846 uses for it; the form of the line is the one of every key."""
        key = os.path.join(self.folder, ".git", "stand-in")
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "stand-in", "-f", key], check=True)
        with open(key + ".pub", encoding="utf-8") as file:
            kind, value = file.read().split()[:2]
        with open(os.path.join(self.folder, ".watchbill", "signers"), encoding="utf-8") as file:
            text = file.read()
        self._commit_file(".watchbill/signers", f'{text}{identity} roles="{role}" {kind} {value}\n',
                          f"{identity} has the role {role}")

    def _as_the_stand_in(self, words, given=""):
        """`wb` with the words given, where git signs with the key of the stand-in, for this one run."""
        person = self._git_text("config", "user.signingkey")
        self._git("config", "user.signingkey", os.path.join(self.folder, ".git", "stand-in"))
        self._run_wb_with(words, given)
        self._git("config", "user.signingkey", person)

    def the_stand_in_brings_in_the_answer_of(self, person, source, plan, *lines):
        """`wb answer <plan> --for <person> --source <address> -F -`, signed with the key of the stand-in. The words
        `--for` and `--source` are proposed: #846 says what the record names, and not how it is given."""
        self._as_the_stand_in(["answer", plan, "--for", person, "--source", source, "-F", "-"], "\n".join(lines) + "\n")

    def the_stand_in_accepts_the_plan(self, plan):
        """`wb accept <plan>`, signed with the key of the stand-in."""
        self._as_the_stand_in(["accept", plan])

    def the_record_should_name(self, record, *texts):
        """Each text is in the record."""
        missing = [text for text in texts if text not in record]
        if missing:
            raise AssertionError(f"the record does not name {missing}: {record!r}")

    def the_status_of_the_plan_should_say_the_answer_is_of(self, plan, person, relay):
        """A line of `wb status <plan>` names both the person whose answer it is and the relay it came through."""
        self.run_wb("status", plan)
        self.exit_status_should_be(0)
        if not any(person in line and relay in line for line in self.result.stdout.splitlines()):
            raise AssertionError(f"no line names {person} and {relay}: {self.result.stdout!r}")

    # The editor of wb answer (#846), as git commit opens it.

    EDITS = {
        "leaves the text as it is": "",
        "empties the text": ': > "$1"\n',
        "takes the second choice of q2": 'sed "s/^q2:.*/q2: 2/" "$1" > "$here/edited" && cat "$here/edited" > "$1"\n',
    }

    def the_editor_of_the_person(self, does):
        """git's editor, GIT_EDITOR, is a stand-in that keeps the text it is opened with, and then does what is named:
        `leaves the text as it is`, `empties the text` or `takes the second choice of q2`."""
        self._stand_in("editor", 'here=${0%/*}\ncat "$1" >> "$here/opened"\n' + self.EDITS[does])
        self.editor = os.path.join(self.stand_ins, "editor")

    def answer_the_plan_in_the_editor(self, plan):
        """`wb answer <plan>`, with no `-m` and no `-F`, the person's editor the stand-in, and nothing on standard
        input: a question asked there gets no answer."""
        self._run_wb_with(["answer", plan], env={"GIT_EDITOR": self.editor})

    def answer_the_plan_with_a_pair(self, plan, question, answer):
        """`wb answer <plan> <question> <answer>`, the pair of words that gave an answer until #846."""
        self._run_wb_with(["answer", plan, question, answer])

    def take_every_suggested_answer(self, plan):
        """`wb answer <plan> --suggested`."""
        self.run_wb("answer", plan, "--suggested")

    def the_editor_should_have_been_opened_with(self, comments, answers):
        """The editor was opened; each text of the list `comments` is in its file, on a line that starts with `#`; and
        each line of the list `answers` is a line of it as it is."""
        path = os.path.join(self.stand_ins, "opened")
        if not os.path.exists(path):
            raise AssertionError(f"no editor was opened.\nstdout: {self.result.stdout}\nstderr: {self.result.stderr}")
        with open(path, encoding="utf-8") as file:
            lines = file.read().splitlines()
        said = [line for line in lines if line.startswith("#")]
        missing = [text for text in comments if not any(text in line for line in said)]
        missing += [line for line in answers if line not in lines]
        if missing:
            raise AssertionError(f"the editor's file does not hold {missing}: {lines!r}")

    def wb_should_have_asked_nothing_in_the_terminal(self):
        """`wb` wrote neither a question nor a prompt for its answer on standard output."""
        for text in ("Which brake", "q1>", "q2>"):
            self.standard_output_should_not_contain(text)

    # Why wb did what it did (#819): what a plan's work starts from, how far behind it is, and the step at each stop.

    main_before = None

    def the_branch_of_the_plan_is_made_from_main_as_it_is(self, name):
        """The branch `plan-<name>` with a commit of its own, as `The Plan Has A Branch Of Work`, made before origin goes
        on: its base is main as it is now."""
        self.the_plan_has_a_branch_of_work(name)

    def origin_has_gone_on_by_commits_that_main_does_not_have(self, count, path=None, text=None):
        """The case of 2026-12-14 (#819): `origin` holds main and as many commits more as the count says, fetched with
        `git fetch origin`; the checkout follows origin/main, on no branch; the local main is where it was. Where a path
        and a text are given, the first of those commits adds the file. `origin` is a repository in the folder `.git` of
        this one, so it goes with the folder."""
        self.main_before = self._git_text("rev-parse", "main")
        origin = os.path.join(self.folder, ".git", "origin.git")
        self._git("init", "-q", "--bare", "-b", "main", origin)
        self._git("remote", "add", "origin", origin)
        self._git("push", "-q", "origin", "main")
        self._git("checkout", "-q", "--detach", "main")
        for number in range(1, int(count) + 1):
            if path and number == 1:
                self._commit_file(path, text.replace("\\n", "\n"), "The work of others, 1")
            else:
                self._git("commit", "-q", "--allow-empty", "-m", f"The work of others, {number}")
        self._git("push", "-q", "origin", "HEAD:refs/heads/main")
        self._git("fetch", "-q", "origin")
        counted = self._git_text("rev-list", "--count", "main..origin/main")
        if counted != str(count) or self._git_text("rev-parse", "main") != self.main_before:
            raise AssertionError(f"the local main is {counted} commits behind origin/main, not {count}")

    def main_has_a_commit_that_origin_does_not_have(self):
        """The local main and origin/main have parted: each holds a commit that the other does not."""
        tree = self._git_text("rev-parse", "main^{tree}")
        commit = self._git_text("commit-tree", tree, "-p", "main", "-m", "Work on main that is not pushed")
        self._git("update-ref", "refs/heads/main", commit)

    def ask_whether_the_role_would_start(self, role, plan):
        """`wb start -n <role> <plan>`: every check of a start, and nothing written. How it ends is not looked at: with no
        terminal, or with no bubblewrap, a start is blocked whatever the plan is."""
        self.run_wb("start", "-n", role, plan)

    BASE = re.compile(r"(?:\A|: )base: ([0-9a-f]{7,64}) \(([^()]+)\), (.*)\Z")

    def _base_said(self):
        """The commit, where it comes from and how far behind, from the one line `base: …` of what `wb` said."""
        lines = (self.result.stdout + self.result.stderr).splitlines()
        found = [match for match in (self.BASE.search(line) for line in lines) if match]
        if len(found) != 1:
            raise AssertionError(f"not one line `base: <commit> (<where it comes from>), …` in what wb said, but "
                                 f"{len(found)}.\nstdout: {self.result.stdout}\nstderr: {self.result.stderr}")
        return found[0].groups()

    def the_base_should_be_said_as(self, commit, source, far):
        """`wb` said one line `base: <short commit> (<where it comes from>), <how far>`: the commit is the one the words
        name, `main as it was` or a name git knows, the brackets hold the source, and the rest starts with how far behind
        it is."""
        whole = self.main_before if commit == "main as it was" else self._git_text("rev-parse", commit)
        short, said, rest = self._base_said()
        if not whole.startswith(short) or said != source or not rest.startswith(far):
            raise AssertionError(f"the base is said as {short} ({said}), {rest!r}, not as {whole} ({source}), {far!r}")

    def the_base_should_be_said_to_be_as_last_seen(self):
        """The line of the base ends with `, as last seen <time>`: origin was fetched a moment ago, so the time is known
        (#857, q4)."""
        _, _, rest = self._base_said()
        if not re.search(r", as last seen \d{4}-\d\d-\d\d\S*\Z", rest):
            raise AssertionError(f"the line of the base does not end with `, as last seen <time>`: {rest!r}")

    def no_check_should_block_the_start_for_its_base(self):
        """No line `blocked: …` of `wb start -n` speaks of the base, nor of a shared branch that the plan is behind: a start
        is said to be behind, and not refused for it."""
        blocked = [line for line in self.result.stdout.splitlines()
                   if line.startswith("blocked:") and re.search(r"\b(base|behind|shared)\b", line)]
        if blocked:
            raise AssertionError(f"the start is blocked for its base: {blocked}")

    def the_start_should_be_blocked_on_one_line_saying(self, *texts):
        """A line `blocked: limit: …` of `wb start -n` holds every text."""
        blocked = [line for line in self.result.stdout.splitlines() if line.startswith("blocked: limit: ")]
        if not any(all(text in line for text in texts) for line in blocked):
            raise AssertionError(f"no line `blocked: limit: …` holds {list(texts)}: {blocked}")

    def the_start_as_json_should_be_blocked_by_the_check(self, check, role, plan, *texts):
        """`wb start -n <role> <plan> --format json` lists under `blocked` the check, a limit with no flag and no gate,
        whose words hold every text (the words of `check`: the owner, 2026-12-16, q2 of #857)."""
        self.run_wb("start", "-n", role, plan, "--format", "json")
        self.exit_status_should_be(1)
        blocked = json.loads(self.result.stdout)["blocked"]
        if not any(entry["check"] == check and entry["refusal"] == "limit" and entry["flag"] is None and entry["gate"] is None
                   and all(text in entry["words"] for text in texts) for entry in blocked):
            raise AssertionError(f"no limit of the check {check} under `blocked` holds {list(texts)}: {blocked}")

    def main_of_origin_is_merged_into(self, branch):
        """A person brings `origin`'s main in on the branch, `git merge origin/main`, and leaves it checked out."""
        self._git("checkout", "-q", branch)
        self._git("merge", "-q", "-m", "Bring main in", "origin/main")
        if self._git_text("merge-base", branch, "origin/main") != self._git_text("rev-parse", "origin/main"):
            raise AssertionError(f"{branch} does not hold origin/main")

    def the_line_of_the_plan_should_say(self, plan, text):
        """The plan's line in the list of `wb status`, one tab in and starting with the plan's name, holds the text
        between its commas."""
        lines = [line for line in self.result.stdout.splitlines() if line.startswith(f"\t{plan} ")]
        if len(lines) != 1 or text not in re.split(r", |  +", lines[0].strip()):
            raise AssertionError(f"the plan's line does not say {text!r}: {lines or self.result.stdout!r}")

    def the_status_as_json_should_give_the_base(self, plan, behind):
        """`base` of the plan's line of `wb status <plan> --format json` gives main as it was and by how many commits it is
        behind, in the form `"base":{"commit":"<hash>","behind":<n>}` (the owner, 2026-12-16, q1 of #857), as
        tests/golden-proposed/status/base_behind.json has it."""
        base = self._plan_line(plan).get("base")
        if base != {"commit": self.main_before, "behind": int(behind)}:
            raise AssertionError(f"the plan's line gives the base {base!r}, not {self.main_before} and {behind} behind")

    def the_machine_should_be_warned_on_one_line_of(self, *texts):
        """One line `warning: …` of `wb doctor` holds every text."""
        warned = [line for line in self.result.stdout.splitlines() if line.startswith("warning:")]
        if not any(all(text in line for text in texts) for line in warned):
            raise AssertionError(f"no warning holds {list(texts)} on one line: {warned}")

    def the_machine_should_not_be_warned_of(self, text):
        """No line `warning: …` of `wb doctor` holds the text."""
        warned = [line for line in self.result.stdout.splitlines() if line.startswith("warning:") and text in line]
        if warned:
            raise AssertionError(f"wb doctor warns of {text!r}: {warned}")

    def a_person_brings_main_up_to_date(self):
        """The local main is moved up to origin/main, where main is checked out nowhere. `wb` has no command for it
        (#871), so the test does it as its set-up."""
        self._git("fetch", "-q", "origin", "main:main")

    GIT_SHOWN = re.compile(r"\bgit [a-z]|\borigin/|\brefs/|\b(?:FETCH_)?HEAD\b")

    def no_line_that_holds_should_show_git(self, *texts):
        """`wb` said a line that holds one of the texts, and no such line, nor a hint on the line after it, shows a person
        git: a command of git, a branch by a name of git's own, or a ref (the owner, 2026-12-16, on #857)."""
        lines = (self.result.stdout + "\n" + self.result.stderr).splitlines()
        held = [line + (after if after.startswith("  (use ") else "") for line, after in zip(lines, lines[1:] + [""])
                if any(text in line for text in texts)]
        if not held:
            raise AssertionError(f"no line holds any of {list(texts)}: {lines}")
        shown = [line for line in held if self.GIT_SHOWN.search(line)]
        if shown:
            raise AssertionError(f"a person is shown git: {shown}")

    def the_team_keeps_its_requirements_in(self, pattern):
        """`requirements: <pattern>` in .watchbill/watchbill.yml, in the place of the line `wb init` wrote, committed."""
        path = os.path.join(self.folder, ".watchbill", "watchbill.yml")
        with open(path, encoding="utf-8") as file:
            text = file.read()
        changed, count = re.subn(r"(?m)^requirements: .*$", f"requirements: {pattern}", text)
        if count != 1:
            raise AssertionError(f"watchbill.yml has not one line `requirements:`: {text!r}")
        self._commit_file(".watchbill/watchbill.yml", changed, "Where the requirements are")

    def the_team_has_the_file(self, path, text):
        """A file of the team's own with the text, `\\n` a new line, committed on the branch checked out."""
        self._commit_file(path, text.replace("\\n", "\n"), f"Add {path}")

    def the_planner_wrote_the_file_of_the_plan_with(self, plan, key, *entries):
        """As `The Planner Wrote The File Of The Plan With No Questions`, with entries under the key, each the YAML of one
        entry of its list."""
        if f"\n{key}: []\n" not in self.PLANS_FILE:
            raise AssertionError(f"the plan's file has no empty list `{key}` to fill")
        # The file is filled with `format`, so a brace of an entry is written twice.
        listed = "".join(f"  - {entry}\n" for entry in entries).replace("{", "{{").replace("}", "}}")
        # The text of this test alone: the one of the class stays as it is.
        self.PLANS_FILE = self.PLANS_FILE.replace(f"\n{key}: []\n", f"\n{key}:\n{listed}")
        self.the_planner_wrote_the_file_of_the_plan_with_no_questions(plan)

    def a_person_took_both_questions_of_the_plan_on(self, plan):
        """On the plan's ref, after the planner's round: the answers commit `[answers] <plan> q1>person q2>person`, signed
        as `wb answer` writes it: a person changes the plan's file, and no role does."""
        self._record_on_plan(plan, f"[answers] {plan} q1>person q2>person", "q1: I change the file.\nq2: I change the file.\n")

    def the_planner_asked_two_questions_that_a_person_acts_on(self, plan):
        """As `The Planner Asked Two Questions In The File Of The Plan`, each choice a person's own step, `(person)`."""
        self.FILE_QUESTIONS = self.FILE_QUESTIONS.replace("(planner)", "(person)")
        self.ASKED = self.ASKED.replace("(planner)", "(person)")
        self.the_planner_asked_two_questions_in_the_file_of_the_plan(plan)

    def wb_should_hint_at(self, command, then=None):
        """A line of its own, `(use "<command>" to …)`, in the form of git's hints, on standard output or standard error,
        holds the command, and the one that goes on after it where one is given. A hint under a heading may name the plan
        as `<plan>`, as `wb status` does for a list."""
        wanted = [text for text in (command, then) if text]
        lines = [line for line in (self.result.stdout + self.result.stderr).splitlines()
                 if re.match(r'\A\s+\(use ".+" to .+\)\Z', line)]
        for line in lines:
            if all(f'"{text}"' in line or f'"{text.rsplit(" ", 1)[0]} <plan>"' in line for text in wanted):
                return
        raise AssertionError(f"no line `(use \"…\" to …)` names {wanted}.\nstdout: {self.result.stdout}\n"
                             f"stderr: {self.result.stderr}")

    def wb_should_refuse_with_the_step_on_the_next_line(self, command, what, step, then=None):
        """`wb <command>` was refused in two lines on standard error: `wb <command>…: limit: <what is wrong>`, which holds
        no step, then `  (use "<step>" to …)`, and the step after it where one is given (WB-CMD-430)."""
        lines = self.result.stderr.splitlines()
        at = [number for number, line in enumerate(lines)
              if re.match(rf"wb {command}\b[^:]*: limit: ", line) and what in line and "wb " not in line.split(": ", 2)[2]]
        wanted = re.escape(f'(use "{step}" to ') + ".+" + (re.escape(f', then "{then}" to ') + ".+" if then else "") + r"\)"
        if len(at) != 1 or len(lines) < at[0] + 2 or not re.fullmatch("  " + wanted, lines[at[0] + 1]):
            raise AssertionError(f"not refused with {what!r} on one line and the step {step!r} on the next: {lines}")

    def the_last_round_of_review_of_the_accepted_plan_is_taken(self, plan):
        """On the plan's ref, after the acceptance: the tester, the coder, and two rounds of the reviewer and the fixer,
        `review_rounds` of the rule table being 2, each ended `completed`."""
        for role, number in (("tester", 1), ("coder", 1), ("reviewer", 1), ("fixer", 1), ("reviewer", 2), ("fixer", 2)):
            self._round_on_plan(plan, role, number)

    def wb_should_not_say(self, text):
        """The text is not in what `wb` wrote, on standard output or standard error."""
        if text in self.result.stdout + self.result.stderr:
            raise AssertionError(f"{text!r} is in what wb said.\nstdout: {self.result.stdout}\n"
                                 f"stderr: {self.result.stderr}")

    def the_editor_takes_the_questions_out_of_the_file(self):
        """git's editor in this repository is a stand-in for a person, who answers the questions of a plan's file in the
        file: it leaves `questions: []`, the last key of the file."""
        path = os.path.join(self.folder, ".git", "editor")
        with open(path, "w", encoding="utf-8") as file:
            file.write("#!/bin/sh\nsed -i '/^questions:/,$d' \"$1\"\necho 'questions: []' >> \"$1\"\n")
        os.chmod(path, 0o755)
        self._git("config", "core.editor", path)

    def one_line_should_hold(self, *texts):
        """One line of what `wb` wrote on standard output holds every text."""
        if not any(all(text in line for text in texts) for line in self.result.stdout.splitlines()):
            raise AssertionError(f"no line holds {list(texts)}: {self.result.stdout!r}")

    def no_line_should_hold(self, *texts):
        """No line of what `wb` wrote on standard output holds every text."""
        held = [line for line in self.result.stdout.splitlines() if all(text in line for text in texts)]
        if held:
            raise AssertionError(f"a line holds {list(texts)}: {held}")

    def a_person_commits_on_the_branch(self, branch, path, text):
        """A person writes the file, `\\n` a new line, and commits it on the branch; main is checked out again after."""
        self._git("checkout", "-q", branch)
        self.the_team_has_the_file(path, text)
        self._git("checkout", "-q", "main")

    def _tester_round_with_its_commit(self, plan, branch, number):
        """The tester's round on the plan's ref whose commit, a new test, is on the branch: the stamp, and the end that
        names the branch, its head and the commit, as `wb start tester` writes them (#366, #680)."""
        self.a_person_commits_on_the_branch(branch, f"tests/test_round_{number}.c", "int main(void) { return 1; }\\n")
        commit = self._git_text("rev-parse", branch)
        self._record_on_plan(plan, f"[stamp] tester round {number}\nrole: tester\ntime: 2026-12-01T10:00:00Z")
        stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        self._record_on_plan(plan, f"[end] {stamp}", f"branch: {branch}\nhead: {commit}\nend: completed\n"
                                                     f"taken back: {commit}\nseconds: 60")
        return commit

    def the_work_of_the_first_round_of_the_tester_has_left_the_branch(self, plan, branch):
        """The case of #826: the tester's round 1 committed a test on the plan's branch; a person moved the branch onto
        main without that commit; the tester's round 2 committed another, which is there, under another hash than the
        round's end names. Both rounds are on the plan's ref, each with its end."""
        first = self._tester_round_with_its_commit(plan, branch, 1)
        self._git("branch", "-q", "-f", branch, "main")
        second = self._tester_round_with_its_commit(plan, branch, 2)
        # As a rebase leaves it: the same change on the branch, under another hash (#857, q13).
        self._git("checkout", "-q", branch)
        self._git("commit", "-q", "--amend", "-m", "The test of round 2, with a new hash")
        self._git("checkout", "-q", "main")
        if self._git_text("rev-parse", branch) == second:
            raise AssertionError("the commit of round 2 has the hash it had")
        if subprocess.run(["git", "merge-base", "--is-ancestor", first, branch], cwd=self.folder).returncode != 1:
            raise AssertionError(f"the commit {first} of round 1 is still on {branch}")

    def _take_back_words(self, plan, role, number):
        """The words that take one round back alone (the owner, 2026-12-16, q10 of #857)."""
        return ["plan", "edit", plan, "--drop", f"{role}.{number}"]

    def the_step_should_take_the_round_back(self, plan, role, number):
        """`wb` said the command that takes the round back, whole, with its reason to be filled in."""
        self.wb_should_say(f'(use "{" ".join(["wb", *self._take_back_words(plan, role, number)])} -m <why>" to ')

    def take_the_round_back_alone(self, plan, role, number, why=None):
        """Runs the command that takes one round back, `wb plan edit <plan> --drop <role>.<n> -m <why>`, or the same with
        no reason where none is given."""
        self.run_wb(*self._take_back_words(plan, role, number), *(["-m", why] if why else []))

    def the_tip_of_the_ref_of_the_plan(self, plan):
        """The tip of the plan's ref as it is now, to be compared with later."""
        return self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")

    def one_signed_record_should_have_come_on_the_plan_that_holds(self, plan, before, *texts):
        """One commit came onto the plan's ref after the one given; it is signed, and its message holds each text."""
        commits = self._git_text("rev-list", f"{before}..refs/watchbill/plans/{plan}").splitlines()
        if len(commits) != 1:
            raise AssertionError(f"{len(commits)} commits came onto the plan's ref, not one")
        message = self._git_text("log", "-1", "--format=%B", commits[0])
        if "\ngpgsig " not in self._git_text("cat-file", "commit", commits[0]):
            raise AssertionError(f"the record is not signed: {message!r}")
        missing = [text for text in texts if text not in message]
        if missing:
            raise AssertionError(f"the record does not hold {missing}: {message!r}")

    def the_rounds_of_the_role_that_count_should_be(self, plan, role, *numbers):
        """`rounds` of the plan's line of `wb status <plan> --format json` holds these rounds of the role, in order."""
        self.run_wb("status", plan, "--format", "json")
        self.exit_status_should_be(0)
        rounds = [entry.get("round") for entry in self._plan_line(plan).get("rounds") or [] if entry.get("role") == role]
        if rounds != [int(number) for number in numbers]:
            raise AssertionError(f"the rounds of the {role} that count are {rounds}, not {list(numbers)}")

    def the_planner_asked_a_question_that_a_person_took_on_and_wrote_no_file(self, plan):
        """On the plan's ref: the planner's round 1, which asked q1 and q2 and left no plan's file, with its end; then the
        answers commit that takes both on, `q1>person q2>person`."""
        self._record_on_plan(plan, "[stamp] planner round 1\nrole: planner\ntime: 2026-12-01T10:00:00Z")
        stamp = self._git_text("rev-parse", f"refs/watchbill/plans/{plan}")
        self._record_on_plan(plan, f"[questions] {plan} q1 q2", self.ASKED)
        self._record_on_plan(plan, f"[end] {stamp}", "end: completed\nseconds: 60")
        self.a_person_took_both_questions_of_the_plan_on(plan)
