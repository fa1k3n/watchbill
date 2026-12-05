"""The keywords of the acceptance test of the architecture of the three repositories (#607, story #575).

They need LikeC4, from npm: the command is the variable LIKEC4, or `npx --yes likec4@1`. The variable
WB_ARCHITECTURE_WORKSPACE names a folder that holds watchbill, watchbill-vscode and watchbill-adapters side by side,
the other two checked out at the commits of docs/architecture/REPOS.
"""

import json
import os
import re
import shlex
import subprocess
import tempfile

PROJECTS = ("vscode", "adapters")


class ArchitectureLibrary:
    ROBOT_LIBRARY_SCOPE = "TEST"

    def __init__(self):
        self.workspace = None

    def _likec4(self, *args):
        command = shlex.split(os.environ.get("LIKEC4", "npx --yes likec4@1"))
        return subprocess.run([*command, *args], capture_output=True, text=True, stdin=subprocess.DEVNULL)

    def the_three_repositories_are_checked_out_side_by_side(self):
        """Takes the folder named by WB_ARCHITECTURE_WORKSPACE, and fails, saying what to set, where it is not set."""
        folder = os.environ.get("WB_ARCHITECTURE_WORKSPACE")
        if not folder:
            raise AssertionError(
                "Set WB_ARCHITECTURE_WORKSPACE to a folder that holds watchbill, watchbill-vscode and "
                "watchbill-adapters side by side, the last two at the commits of docs/architecture/REPOS. "
                "A run without LikeC4 leaves this test out with --exclude likec4."
            )
        for name in ("watchbill", "watchbill-vscode", "watchbill-adapters"):
            if not os.path.isdir(os.path.join(folder, name)):
                raise AssertionError(f"{folder} holds no folder {name}")
        self.workspace = folder

    def the_other_two_should_be_at_the_commits_of_repos(self):
        """Each line of docs/architecture/REPOS, `<owner>/<name> <commit>`, names the commit the folder is at."""
        path = os.path.join(self.workspace, "watchbill", "docs", "architecture", "REPOS")
        with open(path, encoding="utf-8") as file:
            lines = [line.split() for line in file.read().splitlines() if line.strip()]
        if sorted(name for name, _ in lines) != ["fa1k3n/watchbill-adapters", "fa1k3n/watchbill-vscode"]:
            raise AssertionError(f"REPOS names {lines}, not the two other repositories")
        for name, commit in lines:
            head = subprocess.run(
                ["git", "-C", os.path.join(self.workspace, name.split("/")[1]), "rev-parse", "HEAD"],
                capture_output=True,
                text=True,
            ).stdout.strip()
            if head != commit:
                raise AssertionError(f"{name} is at {head}, and REPOS says {commit}")

    def likec4_should_read_the_workspace_without_an_error(self):
        """`likec4 validate --no-layout` of the workspace ends with 0 and writes no ERROR and no Invalid. LikeC4 ends with 0 on an
        invalid model or an import it cannot resolve, so its output is read as well."""
        result = self._likec4("validate", "--no-layout", self.workspace)
        output = result.stdout + result.stderr
        if result.returncode != 0 or re.search(r"ERROR|Invalid", output):
            raise AssertionError(f"likec4 validate ended with {result.returncode}:\n{output}")

    def every_relationship_between_projects_should_name_a_contract_of_interfaces(self):
        """From `likec4 export json`: each relation with ends in two projects has exactly one end in the project
        watchbill, an element of the kind contract that docs/architecture/interfaces.c4 defines. At least
        one relation crosses."""
        with open(os.path.join(self.workspace, "watchbill", "docs", "architecture", "interfaces.c4"), encoding="utf-8") as file:
            in_interfaces = set(re.findall(r"^\s*(\w+)\s*=\s*contract\b", file.read(), re.M))
        with tempfile.TemporaryDirectory(prefix="wb-architecture-") as scratch:
            out = os.path.join(scratch, "likec4.json")
            result = self._likec4("export", "json", "--skip-layout", "-o", out, self.workspace)
            if result.returncode != 0:
                raise AssertionError(f"likec4 export json ended with {result.returncode}:\n{result.stdout}{result.stderr}")
            with open(out, encoding="utf-8") as file:
                models = json.load(file)
        elements = next((m["elements"] for m in models if m["projectId"] == "watchbill"), {})
        crossing, faults = 0, []
        for model in models:
            own = model["projectId"]
            for relation in model["relations"].values():
                ends = [(end.get("project", own), end["model"]) for end in (relation["source"], relation["target"])]
                if len({project for project, _ in ends}) < 2:
                    continue
                crossing += 1
                # One end is at the contract, in the project watchbill; the other is in another repository.
                named = [name for project, name in ends if project == "watchbill"]
                ok = len(named) == 1 and elements.get(named[0], {}).get("kind") == "contract" and named[0] in in_interfaces
                if not ok:
                    faults.append(f"{own}: {ends[0][0]}.{ends[0][1]} -> {ends[1][0]}.{ends[1][1]} names no contract of interfaces.c4")
        if not crossing:
            raise AssertionError("No relationship crosses between the projects")
        if faults:
            raise AssertionError("\n".join(faults))
