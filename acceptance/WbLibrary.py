"""The keywords of the acceptance tests (#506): they run `wb` as a process, as a team meets it, and look only at
what it prints and how it ends. They know nothing of the code of `wb`.

`wb` is the program named by the variable WB, or `wb` on the PATH.
"""

import os
import shutil
import subprocess
import tempfile


class WbLibrary:
    ROBOT_LIBRARY_SCOPE = "TEST"

    ORGANISATION = "/etc/watchbill/organisation.yml"

    def __init__(self):
        self.folder = None
        self.result = None
        self.wrote_organisation = False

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

    def run_wb(self, *args):
        """Runs `wb` with the words given, in the folder of the test, with nothing on standard input."""
        program = os.environ.get("WB", "wb")
        self.result = subprocess.run(
            [program, *args],
            cwd=self.folder,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            env={**os.environ, "NO_COLOR": "1"},
        )

    def exit_status_should_be(self, status):
        if self.result.returncode != int(status):
            raise AssertionError(
                f"wb ended with {self.result.returncode}, not {status}.\n"
                f"stdout: {self.result.stdout}\nstderr: {self.result.stderr}"
            )

    def standard_error_should_contain(self, text):
        if text not in self.result.stderr:
            raise AssertionError(f"{text!r} is not in what wb wrote on standard error: {self.result.stderr!r}")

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

    def close_the_folder(self):
        if self.wrote_organisation:
            os.remove(self.ORGANISATION)
            self.wrote_organisation = False
        if self.folder:
            shutil.rmtree(self.folder, ignore_errors=True)
