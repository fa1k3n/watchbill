# The commands

The commands of `wb` by group, the rules every command keeps, the revision it carries, the purpose of each role, and how two revisions are compared.

## The commands

`wb` works as git does: run in the folder, one command per plan, an exit status that scripts read.
The README's Status line names the version and each built command.
`wb start` starts a session of a role at a person's terminal; for a plan with an accepted file the session runs in a view: only the files its work needs, and none of the history ([The view](view.md#the-view)).
A command that is not built is marked with the issue that builds it, and the issue's milestone says when.
`wb run` is left over: the layout still marks it with #183, which #633 closed as not planned, so it is not coming.
The words of `wb`, and how each command and thing is like git and unlike it, are in [docs/words.md](words.md).
`wb help` lists the commands by group, `wb help <command>` says more of one, and `wb help <role>` gives the detail of one role ([Each role says its purpose](#each-role-says-its-purpose)).
A command that is not built yet is in the layout: it ends with 2, writes nothing, asks nothing of the network, and names on standard error the issue that builds it (#171).

| Group | Commands |
|---|---|
| set up | `init`, `check`, `doctor` ([Checking the machine](setting-up.md#checking-the-machine)), `upgrade` |
| work | `plan` ([Taking a job in](plans.md#taking-a-job-in)), `accept`, `start`, `run` (not built yet, #183) |
| see | `status`, `view` ([Seeing a view first](view.md#seeing-a-view-first)), `log` ([Seeing the history of a plan](view.md#seeing-the-history-of-a-plan)), `answer` |
| take back | `clean` ([Taking away what is done](view.md#taking-away-what-is-done)) |
| plumbing | `prompt`, `revision`, `compare`, `status --format json`, `start -n --format json` |

When a piece comes is said by its issue's milestone, not here.
A man page for each command is built.

### The rules of the layout

The owner set these on 2026-11-20 (#180).
They hold in every command.

- **Every refusal is a limit or a guard, and says which.**
  A refusal ends the command with 1, and is written on standard error as `<command>: limit: <why>` or `<command>: guard: <why>`; a message of several lines has the label on its first.
  A limit is never passed: the view, classed code, the acceptance, the rule table, a file that is not as `HEAD` has it (#186, #211, #254), a file over its bound (#261), the sandbox (#202) and the checks of what comes back from a view; a fault `wb` cannot go past, such as a pattern that failed, is a limit too.
  A guard protects a person's time and names the flag that passes it.
- **No general `--force`.**
  Each flag that passes a guard is named for what it passes, and passes that alone: `--ignore-local` a local change under `reads` (`wb start`), `--ignore-kept` a view kept with work not taken back (`wb start`), `--ignore-held` a plan held by a round with no end and no session of it on this machine (`wb start`), `--ignore-no-must` a fixer after a review that left no finding of the level `must` or `open` (`wb start`), `--no-commit` the checks of the commit of `wb accept`, which then writes the acceptance and commits nothing.
  A fault that stops the commit at all, such as no pattern `branch`, is a limit, which `--no-commit` skips with the commit.
  After `--no-commit` the limit of #97 still holds: no prompt is handed out and no session started until the plan's file and its acceptance are committed.
- **Not every 1 is a refusal.**
  An answer that does not hold ends with 1 too, with no label: `wb check` finds a difference, a path is in no view, a plan is listed under Not read, a session did not end with 0.
  So does a person's own no, or input that ended.
  An end with 2 is used wrongly or not set up, and has no label.
- **The plumbing keeps fixed output.**
  The plumbing is `prompt`, `revision`, `compare`, the output of `check`, `wb status --format json` (#378) and `wb start -n --format json` (#381).
  They print on standard output as before, and a refusal of `prompt` or `revision` prints nothing there: the label is on standard error alone.
  The rest is porcelain, and its words may change.
- **A command that posts refuses everything when any part is wrong.**
  `wb start` checks everything before it posts its stamp, and `wb answer` takes every answer before it writes the first commit.
- **No `wb config`.**
  The files are edited by hand.
- **Short forms are git's (#285).**
  `-n` is `--dry-run` of `wb upgrade` and `wb clean`, and `--no-commit` of `wb accept`; `-y` is `--yes` of `wb init`.
  `-q` (`--quiet`) is taken by every command, among its options, before or after the role or the subcommand, and is read in one place.
  It leaves out only a line that confirms what was done or says there was nothing to do.
  A line that tells the person something they must act on or know to be safe stays: a refusal, a warning, what is not committed or not pushed, a command to run (commit the acceptance, push the branch), what a command says before it writes, and the output a script reads.
  Where a command prints nothing of the kind, `-q` is taken and changes nothing.
  Given twice, it ends with 2.
- **No auto-accept flag.**
  If one is ever added, the organisation's file allows it, at the lowest level only, never for classed code, and the stamp says so.

## The revision it carries

`wb revision` prints the version of the package, the hash of its revision and the manifest.
It writes nothing.

```
$ wb revision
watchbill 0.0.1
revision <the SHA-256 of the manifest>

<the SHA-256 of each file>  revision/models.yml
...
```

The manifest has one line per file of the revision, in the form `sha256sum` prints, sorted by path.
The package holds it as `revision.sha256`, beside the folder `revision/`.
Anyone can check the files without `wb`.
In a checkout:

```sh
cd share/watchbill && sha256sum -c revision.sha256
```

In an installed package, in the folder that holds `revision/`:

```sh
cd /usr/share/watchbill && sha256sum -c revision.sha256
```

Every line ends in `OK` when the files are the revision.
`revisions.txt` beside it lists each released version with the hash of its revision.
What is in a revision: [docs/revision.md](revision.md).

## Each role says its purpose

Each role file of the revision starts with one line, `purpose: <one sentence>`, and a blank line.
`wb` reads it and leaves it out of the prompt, so the prompt is what it was; the hash of the part is that of the file.
`wb start --list -v` gives it at the end of each line.
`wb check` refuses a role file with no such line, naming the file (1), and a role named as a command of `wb` (`status`, `plan`, `help` and the rest), so that `wb help <role>` and `wb help <command>` never meet one name.

`wb help <role>` prints the detail of one role of the pinned revision, a heading to a line:

```
Purpose:    what the role is for
Starts:     when it can start, and the roles before and after it
Reads:      the lists of the plan's file it is given
Changes:    what it may change
Runs in:    a view or the whole tree, and its network
Runner:     the runner this machine would use (the organisation's default), its model and effort, and whether the organisation's file clears it
Hands back: what is taken back and what is pushed
Prompt:     its parts, as `wb prompt <role> --show-origin` names them
```

It reads only: the manifest, the role file, the organisation's file and the model table, and asks nothing of the network.
Where no organisation's file can be read, or it names no default runner, the runner is `none` and not cleared.
A role that is not in the pinned revision ends with 1 and names the roles that are; outside a repository, or where Watchbill is not set up, it ends with 2.

## Comparing two revisions

`wb compare` says what changed in what the agents are told between two revisions: in the role files, the rule table and the model table.
A revision is named by its version or by its whole hash.
`wb` holds two: the installed one, and with `--from <path>` the one the repository at `<path>` is pinned to, read from its `.watchbill/revision/` (a link is never followed, and the files must give the hash of the line `revision:` of `watchbill.yml`).
A revision that is neither is not found (2): reading one from the history of a checkout of Watchbill (#303) was cut by #658.

```
$ wb compare --from ../brake-controller 0.10.0 0.11.1
changed: revision/roles/coder.md

--- a/revision/roles/coder.md
+++ b/revision/roles/coder.md
@@ -95,3 +95,4 @@
 ...
+A new last line.
```

The output is fixed.
Nothing when the revisions are the same; else one line for each file, sorted by path, `added:`, `removed:` or `changed:`, then an empty line and the unified diff of each changed file, `a` being the first revision.
The diff is made by `git diff --no-index` with fixed options and none of the person's git configuration.
It writes nothing and asks nothing of the network.
The exit status: 0 the same, 1 they differ or the files of a revision are refused (written as `wb compare: limit: …` on standard error); 2 a revision is not found, a repository is not set up, or it was used wrongly.
