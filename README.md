<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
    <img src="docs/logo-light.svg" width="96" height="96" alt="The mark of Watchbill: a grid of three by three rounded squares, the diagonal filled in another colour">
  </picture>
</p>

# Watchbill

[![CI](https://github.com/Fa1k3n/watchbill/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Fa1k3n/watchbill/actions/workflows/ci.yml)
[![Eight bells (1.0)](https://img.shields.io/endpoint?url=https%3A%2F%2Ffa1k3n.github.io%2Fwatchbill%2Fstories%2Fpills%2F1.0.0.json)](https://fa1k3n.github.io/watchbill/stories/) [![Failing](https://img.shields.io/endpoint?url=https%3A%2F%2Ffa1k3n.github.io%2Fwatchbill%2Fstories%2Fpills%2Ffailing.json)](https://fa1k3n.github.io/watchbill/stories/)

A harness for AI agents in embedded software development, deployed at a fixed revision onto a project that already exists.

**Status: 0.14.0. Built: `wb init`, `wb check`, `wb doctor`, `wb upgrade`, `wb add`, `wb rm`, `wb plan`, `wb prompt`, `wb accept`, `wb status`, `wb view`, `wb log`, `wb answer`, `wb checkout`, `wb clean`, `wb revision`, `wb compare` and `wb start`, which starts a session of a role at a person's terminal.
For a plan with an accepted file the session runs in a view: only the files its work needs, and none of the history.
A person starts each role.
Nothing hands work from one role to the next yet.
`wb run` is not built yet (#183).
A command that is not built is marked with the issue that builds it, and the issue's milestone says when.**

## What Watchbill is for

Watchbill is for teams that build software under a standard, such as IEC 62304 for medical devices or ISO 26262 in automotive, or under rules about which source code may leave the premises.

AI agents give such a team three problems:

- **Roles.**
  The standard, or the team's process under it, says who may specify, implement, verify and release.
  One agent session does all four unless something stops it.
- **Confidentiality.**
  A hosted model sees every file its agent opens.
  Some code may not leave the premises.
- **Assessment.**
  An assessor asks what the agents are told to do, and what stops them from doing anything else.
  A prompt typed into a terminal answers neither.

Watchbill sits between the team's tools and its agents, and is built to answer each:

- **Roles.**
  The work is split into roles: planner, tester, coder, reviewer and fixer.
  Each role has a fixed, versioned prompt.
  Where a limit of a role can be checked, the program checks it and refuses.
  No agent checks its own work, and no agent merges.
- **Confidentiality.**
  A session works in a view: a folder that holds only the files its work needs, and none of the history.
  The organisation says which tools and models may have a view of which code.
  Code that must stay on the premises is worked on there, by a model that runs there.
  One role, the planner, reads the whole code to make the lists of files, and runs only where the organisation has cleared it.
  A view is not a barrier against sending: the files in it go to the model of its runner ([What still leaks](#what-still-leaks)).
- **Assessment.**
  The prompts and the rules are one pinned revision in the repository, the same on every machine and checked by hash.
  That is what the assessor reads.

Not all of this is built.
[Where it stands](#where-it-stands) says what holds today.

Watchbill is set up in an existing repository with one command, and uses the tracker, the git server and the CI the team already has.

## Goals

1.
   **It fits the team's workflow, not the other way round.**
   Agents work in the tracker, the git server and the CI the team already has, by the team's own conventions.
   Nothing is replaced.
   What Watchbill holds fixed is stated in one place: the roles, their order, their prompts and their rules ([docs/revision.md](docs/revision.md)).
2.
   **Everyone can read exactly what the agents are told.**
   Each role's instructions are fixed and versioned, the same on every machine.
   What a team adds of its own is in the repository beside them.
3.
   **The rules are enforced, not requested.**
   Where a rule can be checked, software checks it and stops what is not allowed.
   Where a rule cannot be checked, that is said.
4.
   **People keep the decisions that are theirs.**
   A person decides what is built, accepts the reading of it before work starts, and merges the result.
   An agent does none of these.
5.
   **Duties are separated.**
   No work is checked by the one who did it.
   The tests are written from the requirement before the code, by another role than the one that builds.
6.
   **An agent sees only the code it needs.**
   For each piece of work the agent is given the files that work needs.
   The rest of the code is not there for it to read.
7.
   **Code goes only where it is allowed to go.**
   The organisation, not the team, says which tools and models may see which code.
   Code that must stay on the premises is worked on there, by a model that runs there.
8.
   **A team starts small.**
   It can use one role alone, such as a reviewer of what a person wrote, and add the rest when it is ready.
9.
   **A team starts strict and opens up as it learns.**
   It can begin with everything protected and a model on the premises.
   As it sees how the work goes, it finds the parts of the code that do not need full protection, and the organisation opens those parts, and only those.
   Where nothing is said, the strictest applies.
10.
    **The process can be shown to an assessor.**
    What the agents are told, and what holds each rule, can be read in one place.
    A team's process with Watchbill in it can be assessed.
    Watchbill is not certified, and nothing here says it is.
11.
    **It needs no other product.**
    One package to install.
    `wb` asks nothing of the network unless the command is about a system on the network.
12.
    **Work is handed from one role to the next by the program.**
    When a session ends, the program checks the rule table and the next role is started, without a person starting each step.
    The rules, the gates and the stamps are the same as when a person starts it, and a person still accepts, answers and merges.

### When it works

A team takes an issue from its text to a merged change, and a person only accepts what is to be built, starts each role, answers questions and merges.

### Where it stands

An issue that changes a verdict changes its row.

| Goal | Today | What will hold it |
|---|---|---|
| 1. Fits the workflow | Partly: any tracker and git server with a command line, by a pattern the team writes. `wb init` writes the patterns for GitHub and GitLab only. The CI and the requirements tool are names and nothing more. `wb` installs on Fedora and Enterprise Linux only | |
| 2. What the agents are told | Held for what `wb` hands out: the pinned revision, `wb check`. `wb start <role>` posts the stamp and starts the session with that prompt itself. A session started by hand is the word of the one who started it, and so is the effort of a runner whose `start` cannot set it | |
| 3. Rules enforced | Partly: the pinned revision, the acceptance, the planner's runner and the placeholders are checked in code. What a session of a plan with an accepted file reads and changes is held by its view, and what the planner and a role with no plan's file change by theirs (#202). No other limit of the rule table is | #28 names each limit and what holds it; then #88 and the pieces #28 writes |
| 4. People keep the decisions | Partly: `wb accept` asks for a person's word, signed by a key of `.watchbill/signers` (#235), which a session in a view cannot reach. That an agent cannot merge rests on the git server's settings, which are the organisation's | Signed records rebuilt from git (#496) |
| 5. Duties separated | Partly: the rule table says it, and the stamps say which session held which role | #88 and #493, for work that is handed on |
| 6. Sees only the code it needs | Partly: a session that `wb start <role>` starts for a plan with an accepted file runs in a view, in bubblewrap. It sees the paths of its lists and no history, and its commits come back only where `changes` allows ([The view](#the-view)). `wb accept` checks that the lists hold what each file needs to build, by the team's own command `needs` ([below](#the-lists-checked-at-acceptance)). The planner and a session for a plan with no file run in a view of every file of `HEAD`, with no history (#202). A session started by hand sees the whole checkout. What still leaks is [said below](#what-still-leaks) | No issue yet for a session started by hand |
| 7. Code goes only where allowed | Partly: checked for the planner. A session in a view reaches only the endpoints its runner's `reach` names ([The network of a view](#the-view)) | The other roles, #11. No issue yet for a local model for them |
| 8. Starts small | Held: `wb start <role>` starts any role alone, for a plan with no file, and a reviewer or a fixer of a change with no plan, and posts the stamp on the plan's ref or the change ([one role at a time](#taking-it-on-one-role-at-a-time)) | |
| 9. Starts strict, opens up | Not yet: one level for the whole repository, and no level given means the strictest | #11, #65, and a level for each path, which has no issue yet |
| 10. Shown to an assessor | Partly: what the agents are told can be read. The rule table says more than the program enforces | #28 |
| 11. Needs no other product | Held: one RPM, `git`, and a build with the network off | |
| 12. Work is handed on by the program | Not yet: a person starts each role. `wb status` says where each plan stands, and nothing more | `wb handover` (#88), the officer (#86) and `wb run` (#183), which a build server runs from a timer |

### Not goals

- Reports.
  `wb` keeps its state in git (decided, not built: [point 15](docs/revision.md#15-identity-history-and-trust)), and a report of it is for the team's own tools or a recorder.
- A backlog or priorities.
  What is built next, and in which order, is a person's.
- Assignment of work to people, and discussion.
  Those stay at the tracker; `wb` posts notices there.
- A dashboard.
- A model or an agent of its own.
  Watchbill ships neither.
- Deciding what is built.
  That is a person's.
- Scheduling.
  `wb` records the resources each session used, and refuses at once to start a session whose exclusive resource on this machine another session holds, naming the holder.
  It never waits or queues, counts capacity or books.
  A person or a scheduler decides who goes, and runs `wb` as a process.

### Later

- Hardware in the loop: tests that run on the real device.

## The commands

`wb` works as git does: run in the folder, one command per plan, an exit status that scripts read.
The words of `wb`, and how each command and thing is like git and unlike it, are in [docs/words.md](docs/words.md).
`wb help` lists the commands by group, `wb help <command>` says more of one, and `wb help <role>` gives the detail of one role ([Each role says its purpose](#each-role-says-its-purpose)).
A command that is not built yet is in the layout: it ends with 2, writes nothing, asks nothing of the network, and names on standard error the issue that builds it (#171).

| Group | Commands |
|---|---|
| set up | `init`, `check`, `doctor` ([Checking the machine](#checking-the-machine)), `upgrade` |
| work | `plan` ([Taking a job in](#taking-a-job-in)), `accept`, `start`, `run` (not built yet, #183) |
| see | `status`, `view` ([Seeing a view first](#seeing-a-view-first)), `log` ([Seeing the history of a plan](#seeing-the-history-of-a-plan)), `answer` |
| take back | `checkout`, `clean` ([Taking away what is done](#taking-away-what-is-done)) |
| plumbing | `prompt`, `revision`, `compare`, `status --format json` |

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
  Each flag that passes a guard is named for what it passes, and passes that alone: `--ignore-local` a local change under `reads` (`wb start`), `--ignore-kept` a view kept with work not taken back (`wb start`), `--no-commit` the checks of the commit of `wb accept`, which then writes the acceptance and commits nothing.
  A fault that stops the commit at all, such as no pattern `branch`, is a limit, which `--no-commit` skips with the commit.
  After `--no-commit` the limit of #97 still holds: no prompt is handed out and no session started until the plan's file and its acceptance are committed.
- **Not every 1 is a refusal.**
  An answer that does not hold ends with 1 too, with no label: `wb check` finds a difference, a path is in no view, a plan is listed under Not read, a session did not end with 0.
  So does a person's own no, or input that ended.
  An end with 2 is used wrongly or not set up, and has no label.
- **The plumbing keeps fixed output.**
  The plumbing is `prompt`, `revision`, `compare`, the output of `check` and `wb status --format json` (#378).
  They print on standard output as before, and a refusal of `prompt` or `revision` prints nothing there: the label is on standard error alone.
  The rest is porcelain, and its words may change.
- **A command that posts refuses everything when any part is wrong.**
  `wb start` checks everything before it posts its stamp, `wb checkout` before its checkout, and `wb answer` takes every answer before it posts the first comment.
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

## Before you start: signing

`wb` needs git to sign with an SSH key.
Where the person's own signing is with GPG, or with no key, one setting of `wb`'s own names the key: `watchbill.signingkey`.
Where that is not set, two settings of git say so: `gpg.format` is `ssh`, and `user.signingkey` names the key.
The default branch's `.watchbill/signers` holds its public key, with the roles the person needs ([The signed acceptance](#the-signed-acceptance)).
Without these, no start, acceptance, answer, plan commit or checkout of a plan works (#323).

- **`wb` only reads the settings.**
  It never sets one, and it writes nothing of a person's signing setup.
  It signs through git itself (`git tag -s`, `git commit-tree -S`), so the person's ssh agent, `gpg.ssh.program` and passphrase apply as they are.
- **`watchbill.signingkey` is read from git's config**, the repository's or the person's file, as `git config` finds it.
  Where it is set, `wb` alone signs with it: each call of git that `wb` makes to sign is given `-c gpg.format=ssh -c user.signingkey=<it>`, for that call only.
  `gpg.format`, `user.signingkey` and `commit.gpgsign` are not read then, and the key checked against `.watchbill/signers` is that one.
  It takes what `user.signingkey` takes with `gpg.format ssh`: a path to a public key or to a private key whose `.pub` is next to it, or the key itself as `key::<type> <key>`.
  A value that is no SSH public key is refused with 1 and named, even where the other settings would serve.
  A relative path is read from the top folder of the repository, where git runs, whatever folder `wb` is run from.
  `wb` runs git with none of the `GIT_*` variables, so a `GIT_CONFIG_GLOBAL` of the person's is not read: the file is the one git reads without it.
- **A person who signs commits with an SSH key already** reuses that key as it is.
  Only the line in `.watchbill/signers` is new.
- **A person who signs commits with GPG** sets `watchbill.signingkey` and changes nothing else.
  Their own commits, their `gpg.format` and their `commit.gpgsign` stay as they are, and so does GitHub's view of them.
- **A refusal for a missing key names both ways:** `git config watchbill.signingkey <key>`, or `gpg.format ssh` with `user.signingkey`.
- **`wb doctor` names the key** that `wb` signs with and the setting it was found in ([Checking the machine](#checking-the-machine)).

An example, for this repository alone (no `--global`), and the one line of `.watchbill/signers` that a merged change adds, as the trial of #235 used them:

```sh
git config watchbill.signingkey ~/.ssh/id_ed25519.pub
```

Where the person already signs with SSH, two settings do as well:

```sh
git config gpg.format ssh
git config user.signingkey ~/.ssh/id_ed25519.pub
```

```text
ada@example.org roles="accept,start,answer" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI... ada's laptop
```

## Setting it up in a repository

The command is `wb`.
Watchbill is set up in a repository the way `git init` starts one: a single command, run in the folder.

```sh
cd brake-controller
wb init
```

`wb init` proposes what the repository says about itself, asks one line per answer, shows the files and writes them:

```
project: (brake-controller)
git server (github, gitlab, gerrit, bitbucket or none): (gitlab)
repository at the git server: (brakes/controller)
tracker (github, gitlab, jira or none): (gitlab) jira
requirements (a path to files, the name of a tool, or none): (requirements/*.md)
ci driver (github-actions, gitlab-ci, jenkins or none): (gitlab-ci)
classed code (paths from the root, separated by commas, or [] for none): ([])
```

Enter keeps what stands in brackets.
`wb init --yes` takes all of it and asks nothing; it shows the files before it writes them.
Where the repository has the remote `origin`, `wb init` also adds the fetch lines `+refs/watchbill/plans/*:refs/watchbill/plans/*` and `+refs/notes/watchbill*:refs/notes/watchbill*` (a pattern, so that a fetch ends with 0 where `origin` holds no notes yet) to it in `.git/config`, each that is not there, and says so first, so that a clone fetches the plans and the notes that name the commits of each session, and never the jobs, which are local ([Grouping jobs into a plan](#grouping-jobs-into-a-plan); [The view](#the-view)).
Input that ends before a yes, and Ctrl-C, write nothing and end with 1.
`wb init` writes no `.watchbill/signers`, as it cannot know a person's key; its last lines say that the list is needed before the first acceptance, and how to write a line of it ([The signed acceptance](#the-signed-acceptance)).
Until the default branch holds it, nothing that needs a signature counts (#323).
The result is the folder `.watchbill/` at the root of the repository, to be kept under version control with the code:

```
.watchbill/
├── watchbill.yml          the answers, the version and the hash of the revision
├── revision.sha256        the manifest of the revision
├── project/
│   ├── README.md          what the project's own files are for
│   ├── all.md             the code style found in HEAD, where HEAD gives any (#289)
│   └── style.md           the code style drafted by wb init --survey, once a person commits it (#289)
└── revision/              the files of the revision, byte for byte as the package has them
    ├── models.yml
    ├── rules.yml
    └── roles/
```

`watchbill.yml` reads:

```yaml
# How Watchbill is set up in this repository. Written by `wb init`.
# `watchbill` is the version of the package the repository is set up for.
watchbill: 0.0.1
revision: <the SHA-256 of the manifest>
project: brake-controller
git_server: gitlab
repository: brakes/controller
tracker: jira
requirements: requirements/*.md
ci: gitlab-ci
classed: []
build_files: ['.gitlab-ci.yml']
```

- **`watchbill` is the version of the package** the repository is set up for: the version of the `wb` that wrote the file.
  A revision is the version and the hash of its files together ([docs/revision.md](docs/revision.md)); the hash is the line `revision`, and is the one `wb revision` prints.
- **What it finds, it finds in the repository:** the name of the folder, the address of `origin` (only its host and path; a user name or a token in it is dropped), a folder of requirements, and the file a CI driver is known by.
  It asks nothing of the network.
- **The revision is copied, never edited.**
  The files under `.watchbill/revision/` are written by `wb` and never by hand.
  `cd .watchbill && sha256sum -c revision.sha256` checks them without `wb`.
- **A file that is already there is never changed.**
  When any file `wb init` would write is there, or a folder on the way to one is a link or not a folder, or `.watchbill/revision` is there, it writes nothing at all and names the path.
  Bringing a repository to a newer revision is `wb upgrade` ([Upgrading it](#upgrading-it)).
  A write that fails part way removes what it had written.
- **The project's own text goes in `.watchbill/project/`.**
  `all.md` and `style.md` (the code style, drafted by `wb init --survey`) are added to the prompt of every role and `<role>.md` (`coder.md`, `reviewer.md`, `fixer.md`, `tester.md`) to that of one role.
  Each is optional.
  They are the project's files: not part of the revision, not in the manifest, and `wb check` does not fail on them, except for a placeholder that the revision does not know (see `wb check`).
  A prompt is the role's text of the revision, then one fixed line, then `all.md`, then `style.md`, then `<role>.md`.
  This text says how things are done here: the commands, the board, the words.
  It never lifts a limit of a role.
  `wb init` leaves `project/README.md`, which says so.
  The placeholders of `revision/roles/placeholders.md` (`{plan}`, `{branch}` and the others) are filled in every part, and any other placeholder is refused.
  A placeholder is a lower-case word in braces: `{`, a letter a to z, letters a to z or `_`, then `}`, with no `$` just before it.
  Anything else in braces is text and stays as it is, such as `${BUILD_DIR}`, `{Plan}`, `{plan-id}` and `{ plan }`.
  A value that is filled in is never itself read for placeholders.
  The command that prints a prompt comes later.
- **`build_files` is the build** ([The lists checked at acceptance](#the-lists-checked-at-acceptance)).
  `wb init` writes the file or folder of each CI driver it found in the repository, whatever the answer for the driver: `.github/workflows`, `.gitlab-ci.yml`, `Jenkinsfile`, `azure-pipelines.yml`, `bitbucket-pipelines.yml`, `.circleci`, `.zuul.yaml` and `zuul.d`.
  Where it found none, it writes no line.
  The rest of the build, such as `Makefile` or `CMakeLists.txt`, a person adds.
- **`classed` is the code that is classed** ([Classed code](#classed-code)).
  `wb init` proposes `[]`, none, and `--yes` takes that.
  A person who answers gives paths from the root of the repository, separated by commas; a path that starts with `/`, holds `..` or is the root is not taken, and the question is asked again.
  A repository set up before this has no line `classed`, so every path counts as classed: add the line by hand.
- **The answers are only written down.**
  No adapter exists yet, so a git server or a tracker is a name and nothing more.
  For a GitHub or a GitLab `origin`, `wb init` also writes the patterns that `wb prompt` and `wb start <role>` run ([below](#starting-a-session)).

### The code style it finds

`wb init` reads the project's code style from `HEAD`, so that a person need not write it into a prompt and every role matches it (#289).
A role sees only the paths of its view, so a `.clang-format` outside them would never reach it: the rules reach it through the project's text.

- **With no model, always.**
  The project's own style files, at any depth, at most 20: `.editorconfig`, `.clang-format`, `_clang-format`, `.clang-tidy` (its options of `readability-identifier-naming` alone, as `<option>: <value>`), `rustfmt.toml`, `.rustfmt.toml`, `.pylintrc`, `pylintrc`, `.flake8`, `uncrustify.cfg`, `.astylerc`, a file whose name holds `misra`, `CODING_STYLE.md` and `CONTRIBUTING.md`.
  Each is copied under its path, at most 200 lines; one over 64 KiB, or not UTF-8, is named and not copied.
  Then the facts of a sample of the code: at most 200 code files of `HEAD` of 256 KiB or less, and for each kind (`*.c`, `*.rs`, …) the files indented with spaces and with tabs, the indent in spaces, the line endings and the longest line with its path, each with the number of files it was seen in.
  Both go into `.watchbill/project/all.md`, which is shown with the other files before the question.
  Only `HEAD` is read, with no replace refs: a file not committed is not.
  `all.md` goes into every prompt, so a line that a prompt would read as a placeholder, or that holds a control character, is left out, and how many were is said.
  Where `HEAD` gives nothing, as in a new repository, no `all.md` is written.
  An `all.md` that is there is in the way like any other file, and nothing is written.
- **What needs judgement, by a model on this machine: `wb init --survey`.**
  The naming habits, the structure of comments (file headers, Doxygen blocks) and the handling of errors, drafted into `.watchbill/project/style.md` with examples from the code.
  At `wb init` the project states no level yet, so the most restrictive applies: the code does not leave the machine.
  The survey runs only on a runner the organisation's file marks `local: true` ([Confidentiality](#confidentiality)), the one `--runner` names or else the default; `wb` never takes a runner as local from its name or its words.
  It refuses with 1, before anything is made: no organisation's file, or no runner marked local (in the words below); a runner that is not there, not marked local, or has no `start`; a local runner whose `reach` holds an endpoint that is not on this machine (`localhost`, a loopback address); a runner with no `reach` key (#398; `reach: []` says no network on purpose); a `start` that holds `{model}` or `{effort}` where the runner has no `planner` to give them (the model table is for a vendor's runner); a `style.md` in the working tree or in `HEAD`, which is never written over; and bubblewrap that cannot make a sandbox with a network of its own (#195).
  The session runs in a view of the whole tree of `HEAD`, made as the planner's (#202), in bubblewrap, read-only but `.watchbill/project/`, with the runner's `binds` and its `reach` through the proxy.
  The prompt is `wb`'s own: the survey is no role of the revision, and posts no stamp.
  When the session ends with 0, `.watchbill/project/style.md` alone is taken back from the view, as a plain UTF-8 file of 1 MiB or less and never through a link, written new into the working tree, and committed by nobody.
  It goes into every prompt once committed, and a person reads it in a terminal, so a line of it that a prompt would read as a placeholder, or that holds a control character (an escape, a bidirectional control), is left out, and how many were is said.
  Once a person reads it and commits it, `wb prompt` adds it to the prompt of every role, after `all.md`, as `HEAD` has it; until then `wb prompt` and `wb start` refuse, as for any of the project's text that is not as `HEAD` has it (#211).
  Anything else the session wrote is not looked at.
  `.watchbill/project` of `HEAD` that is a link is refused with 1 before the session, and nothing is made in the working tree until the draft is taken.
  A session that does not end with 0, or leaves no such file, writes nothing, and `wb init --survey` ends with 1.
  The view is removed whatever the end.
  `--survey` is taken only in a repository that is set up (else 2), not with `--yes`, and `--runner` only with `--survey` (2).
- **Where no runner is local, `wb init` says so**, as git does where `user.name` is not set, on standard error, and goes on with the part that needs no model:

```
wb init: no runner is marked local in /etc/watchbill/organisation.yml,
so the code style cannot be surveyed by a model on this machine.

  The organisation marks a runner whose tools and model run on this
  machine, for example:

    runners:
      local-a:
        local: true
        ...

  Then run:  wb init --survey
```

  With no organisation's file, the first line adds `(there is no such file)`; with one that is refused, why.
  `wb init --survey` refuses with 1 in the same words, after `limit:`.
  `wb check` says them again, on standard error, where its check holds, `.watchbill/project/style.md` is neither in the working tree nor in `HEAD`, and no runner is marked local; it still ends with 0, and `-q` does not leave it out.

## Checking it

`wb check` says whether a repository still is at the revision it is pinned to, and whether the installed `wb` is that revision.
Run it anywhere inside the repository.
It writes nothing and asks nothing of the network.
Where all holds it says nothing and ends with 0; with `-v` it says one line.

```
$ wb check
changed: .watchbill/revision/roles/coder.md
1 difference. The repository is not at the revision it is pinned to.
```

It compares these, and names each file that differs and how:

- each file under `.watchbill/revision/` with the manifest `.watchbill/revision.sha256`: `changed` (also a folder or a link where a file goes), `missing`, or `not of the revision` when the manifest has no line for it, or a folder it does not account for, even an empty one;
- the manifest with the line `revision:` of `watchbill.yml`, which is the hash of the manifest;
- the version and the revision the repository is pinned to with those of the installed `wb`.
  When they differ, both are named.
- the project's own text, `.watchbill/project/all.md`, `.watchbill/project/style.md` and `.watchbill/project/<role>.md` for each role of the revision, for a placeholder that the revision does not know.
  The file, the line and the placeholder are named, and the known ones are listed, in the words `wb prompt` uses: one function judges the text for both commands.
  `project/README.md` is not read, and a file that is not there is not a difference.
  A file that `wb prompt` would refuse (a link, a folder, text that is not UTF-8, or `project` as a link) is named as `wb prompt` names it, and is never followed.
  When only the project's text differs, the last line says that it cannot be used with the revision, when only `watchbill.yml`'s settings differ, that `watchbill.yml` does not fit it (or pins no revision, with no line `revision:`), and when only both differ, that they do not fit it; none of these says that the repository is not at the revision.
  That line is said only when something about the revision itself differs: a file of it, the manifest, the pinned hash or the version.

A link is never followed, as `wb init` refuses one on the way: a link for `.watchbill`, `.watchbill/revision`, a folder below it, the manifest or `watchbill.yml` is named as a link, once, and what is behind it is not looked at.

The exit status:

- **0**: all of it holds.
  `wb check` says nothing then, as `git fsck` does: the status says it.
  `wb check -v` (`--verbose`) says one line instead: `ok: the repository is at its pinned revision, and wb is that revision`.
  `-q` leaves that line out.
- **1**: something differs, a placeholder in the project's text is not known, or the file `watchbill.yml` is refused.
  Each difference is on standard output.
- **2**: `wb check` was used wrongly, the folder is not in a git repository, or `.watchbill/watchbill.yml` is not there, so Watchbill is not set up.
  The reason is on standard error.

### The model of the architecture

`wb check --architecture <base> <head>` compares the model of `watchbill` in two exports of LikeC4 (`likec4 export json --skip-layout`), of the base of a pull request and of its head (#579).
It counts each element by its id and kind, each relationship by its two ends and its kind, and of a contract its title, technology and metadata as well; a description, a layout or a move to another file makes no difference.
It prints what differs, the changes of a contract under their own heading, and the hash of the head's model: the SHA-256 of the canonical form of what counts.
Where nothing differs it ends with 0.
Where something differs it ends with 0 only where `docs/architecture/APPROVED` at `HEAD` holds that hash and a line feed, and the last commit that changed it is signed by a key with the role `architecture` in `.watchbill/signers` of the default branch; otherwise with 1, saying why.
The commits are read with no replace ref and no graft, and a shallow repository is refused, as git reads its boundary as a commit with no parent.
An export that cannot be read, and a folder in no git repository, end with 2.
It writes nothing.
The job `architecture` of CI runs it on a pull request with a `wb` built from the base, never from the head.
LikeC4 runs there at one version, from a folder of its own, on the trees of the base and the head laid out from their blobs, so that no `.gitattributes` leaves a file out; a tree that holds a LikeC4 config that runs code (`likec4.config.js`, `.ts` and the like, `likec4.app.config.*`), or a config other than `docs/architecture/likec4.config.json`, fails the job.
The check holds only while that job is the base's: on a pull request GitHub runs the workflow as the head has it, so a pull request that changes `.github/workflows/` can change the job, and a person reads it.

## Checking the machine

`wb doctor` says what on this machine Watchbill needs for this repository, before a session fails on it (#178).
Run it anywhere inside the repository.
It reads only and asks nothing of the network.
It runs one command of the repository, `needs`, once.

```
$ wb doctor
ok: bubblewrap: /usr/bin/bwrap is there
ok: user namespaces: bubblewrap makes a sandbox here
ok: git: /usr/bin/git
ok: signing: wb signs with ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI..., found in watchbill.signingkey in the local config
ok: tools: gh at /usr/bin/gh, called by issue_comment, issue_comments
fault: tools: jq, called by issue_comments, is on no folder of PATH. Install it, or change the pattern
ok: organisation: /etc/watchbill/organisation.yml is there and reads
...
```

Only a warning and a fault are printed, so that they are not between the lines that hold, which are many (the ports, one to a line).
`-v` (`--verbose`, #398) prints the `ok` lines too, as `wb check -v` does (#355).
`-q` (`--quiet`) leaves out the `ok` lines, `-v` or not, and not a warning or a fault.
Where a check is a fault the closing line counts the warnings too: `wb doctor: 1 check is wrong, 2 warnings.`

`--color[=<when>]` (#354) colours the word `ok` green, `warning` yellow and `fault` red, as git colours its output, and the closing line `wb doctor: N checks are wrong.` red.
Only that word is coloured; the rest of each line, the words and the exit status are as without it.
It takes `always`, `never` or `auto`, as `wb status` does (#284); alone it is `always`, and without it the colour is `auto`: on only where standard output is a terminal, `NO_COLOR` is not set or is empty, and `TERM` is not `dumb`.
`--color=never`, a pipe and a file give the plain text.
It is given once; a value not known ends with 2.

One line to a check: `ok`, `warning` or `fault`, the check's name, and what holds or what is wrong and what to do.

- **bubblewrap** is at `/usr/bin/bwrap`, and **user namespaces** let it make a sandbox with a network of its own, as `wb start` needs.
- **git** is on `PATH`.
- **signing**: the key `wb` signs with, as its type and key, the setting it was found in (`watchbill.signingkey`, else `user.signingkey`) and the scope of git's config that holds it (`local`, `global`, `system` or `worktree`) (#340).
  Where `wb` cannot sign (no key set, `gpg.format` not `ssh` without `watchbill.signingkey`, or a value that is no public key) it is a warning that says why, as a command that signs would refuse: only those commands need a key.
- **tools**: the program of each command of each pattern of `watchbill.yml` is on `PATH` (the first word of each command of a pipeline, outside quotes; a word that holds a variable or a substitution is passed over), one line each, naming the patterns that call it.
- **organisation**: the organisation's file is there and reads.
  **default runner**: it names one (none is a warning, as `--runner` may name it), and the program of its `start` is on `PATH` and in what the sandbox holds.
- **binds**: each bind of the default runner is there, and none holds or lies in a login of the code host, as `wb start` refuses.
- **hooks**: each hook of the runner's settings whose program the sandbox does not hold, as `wb start` says it (#160), with the checkout standing for the view.
- **needs**: the pattern `needs` of `watchbill.yml`, run once, for `watchbill.yml` itself.
  A command that ends with anything but 0 is a warning that names the file it was run for, as `needs` is for the team's own language and may refuse this file.
- **reach**: each endpoint of the default runner's `reach`, which a session in a view reaches through `wb`'s proxy (#195).
  An endpoint whose host is `localhost` or a loopback address is a warning: it is on this machine, and `wb` cannot tell whether the service there has a login.
  A plain endpoint, `http://<host>:<port>` (#336), is a warning that what passes to it is not encrypted, as well.
  A runner with no `reach` key is a fault (#398): it is not set up for a session in a view, and `wb start` refuses it in the same words.
  The line says what to add: `reach: [<host>:<port>]` for a model reached over the network, or `reach: []` for none, where the model runs in its own process, in the sandbox.
  A runner with `reach: []` has no fault and no warning.
  No name is resolved.
- **ports**: the sockets that listen in `/proc/net/tcp` and `tcp6`, each named once, 20 at most, read through a cap of 1 MiB.
  A session in a view has a network of its own, so a port is an `ok`: the session does not reach it.
  Where an endpoint of the default runner's `reach` has the same port, whatever its host (no name is resolved), the port is a warning: where the endpoint leads to this machine, a session reaches it, and `wb` cannot tell whether it has a login.
  It refuses nothing.

Every pattern and key comes from `watchbill.yml` as `HEAD` has it, as for `wb status`; where the working tree's file differs, a line on standard error says so.

The exit status:

- **0**: no check is a fault.
  A warning is not a fault.
- **1**: a check is a fault, and each is on standard output.
- **2**: `wb doctor` was used wrongly (a word it does not know, `-q`, `-v` or `--color` given twice, or a `--color` value it does not know), the folder is not in a git repository, or Watchbill is not set up.

## Working on a remote machine

Many teams work on a machine other than their own: a development server over SSH, often through VS Code's Remote-SSH, a dev container, or WSL.
`wb` runs where the repository is, so it is installed and run there, as at any terminal of that machine.
VS Code's terminal on a remote machine is a terminal of that machine.

- **What the machine needs.**
  The RPM of `wb`, `git`, and user namespaces for bubblewrap.
  `wb doctor` says whether each is there.
  A plain Enterprise Linux 9 or Fedora machine over SSH has them.
- **A dev container** often does not allow user namespaces, and then no view can be made and no session starts: `wb doctor` gives a fault.
  A container that allows them is needed: rootless Podman does, and Docker does with a profile that allows them.
- **Signing.**
  The key that signs your commits is often on your own machine.
  Over SSH, git on the remote machine can sign through a forwarded agent (`ForwardAgent yes` for that host in `~/.ssh/config`).
  Anyone with root on that machine can use a forwarded agent while you are connected.
  On a machine you share, a key of its own there, named in `.watchbill/signers` with the roles it needs, is the safer choice.
- **A session never reaches your agent**, forwarded or not.
  In a view, `/tmp`, `/run` and your home are new and empty, so the agent's socket is not there; the network is cut but for `reach`; and a runner's bind of a folder that holds the agent's socket or a login is refused.
  A session cannot sign as you.
- **A session outlives a dropped connection only in `tmux`.**
  `wb start` runs a session in the foreground.
  Where the SSH connection drops, the terminal goes and the session with it.
  Start `tmux` on the remote machine first, and the session goes on; `tmux attach` finds it again.
  Sessions out of sight by default are #140.
- **A machine in a cloud is not on the premises.**
  A model on it is not local in the sense of classed code, whatever a file on that machine says.
  `wb` cannot tell where a machine stands; the organisation's file says it, and the organisation answers for it.

What `wb` checks of a remote machine beyond `wb doctor` today, and the test that no view reaches an agent, are #421.

## Upgrading it

`wb upgrade` pins a repository to the installed revision, in one command (#174).
Run it anywhere inside the repository, after the new package is installed.
It asks nothing of the network and commits nothing.

```
$ wb upgrade
wb upgrade: the repository is pinned to version 0.0.9, revision badac62e…; the installed wb is version 0.10.0, revision d31965c0….
It writes these, in this order:
  change  .watchbill/revision/roles/planner.md
  change  .watchbill/revision.sha256
  set     .watchbill/watchbill.yml: watchbill: 0.10.0 (was 0.0.9)
  set     .watchbill/watchbill.yml: revision: d31965c0… (was 'badac62e…')

Written.

The check of wb check:
ok: the repository is at its pinned revision, and wb is that revision

Nothing is committed. Commit the change alone, with nothing else in the commit; until .watchbill/watchbill.yml is committed, wb runs none of its patterns (#186):
  git add --all -- ':/.watchbill' && git commit -m 'Watchbill 0.10.0' -- ':/.watchbill'
```

- **What it writes.**
  The files of the installed revision over `.watchbill/revision/`, removing each file and folder there that the installed revision does not have, and its manifest as `.watchbill/revision.sha256`.
  In `watchbill.yml`, the lines `watchbill:` and `revision:`, set to the installed version and hash as `wb init` writes them, and each pattern that the installed `wb init` would write for this repository (from its `git_server` and `repository`, and for GitLab the host of `origin`) and that the file does not have.
  A line that is there is never written over: a pattern with another value stays as it is.
  `classed` and `build_files` are settings a person decides, and are never added.
- **It says each write first:** each file it adds, changes or removes, and each line it sets or adds, in the order it writes them.
  Then it writes, runs the check of `wb check` and says its result.
  `wb upgrade --dry-run` says the same and writes nothing.
- **What it writes over** is only the revision's own: the files under `.watchbill/revision/`, the manifest, and the two lines.
  It does so only when git holds everything under `.watchbill/` as committed, so git gives back every byte it wrote over.
  A write that fails part way puts back what it had written.
- **Refused with 1, writing nothing:** a path under `.watchbill/` that is changed, staged, not tracked or ignored by git; an installed version older than the one the repository is pinned to; a version that is not numbers separated by dots; a link under `.watchbill/revision/`, or for `.watchbill`, the manifest or `watchbill.yml`, which is never followed; a `watchbill.yml` the loader refuses, or one whose two lines are not one line each.
  Versions compare as numbers: 0.10.0 is newer than 0.0.9.
- **The fetch lines of the plans and of the notes.**
  Where the remote `origin` is there and has no fetch line `+refs/watchbill/plans/*:refs/watchbill/plans/*` (#365), or none `+refs/notes/watchbill*:refs/notes/watchbill*` (#237, a pattern, so that a fetch ends with 0 where `origin` holds no notes yet), it adds each that is missing in `.git/config`, said with the other writes, and leaves each that is there.
  `wb upgrade` replaces the line `+refs/notes/watchbill:refs/notes/watchbill`, which the first build of #237 wrote and which names the one ref, and says so.
  It replaces the line `+refs/watchbill/*:refs/watchbill/*` of 0.12.0 with the line of the plans, and says so: a forced fetch by the old line, with `fetch.prune`, deletes the local jobs that `origin` does not hold.
- **The refs of 0.12.0** (#365): each ref under `refs/watchbill/` that is neither a job's nor a plan's, a plan of 0.12.0 with `job.yml` and `sources/`, is named on standard error with how to take its text in again with `wb add`, and none is changed.
  No command reads it.
  Where that is all there is to write, it writes it and runs no check and says no commit: nothing under `.watchbill/` changed.
- **The roles renamed** (#406).
  Where the pinned revision holds the roles `build`, `review` and `fix`, the lines `  rename  the role build to coder` and so on come first.
  Each role of `session_limits` in `watchbill.yml` under its old name is renamed, on its own line, and said as `  rename  .watchbill/watchbill.yml: session_limits: build to coder`; one written in another form is refused, to be renamed by hand.
  The project's own text of a role, `.watchbill/project/build.md`, `review.md` or `fix.md`, is put under its new name, `coder.md`, `reviewer.md` or `fixer.md`, and said as `  rename  .watchbill/project/build.md to .watchbill/project/coder.md`; where both names are there it is refused, for a person to put them together.
  Each rename is said before any other write.
  Until they are renamed, `wb check` and `wb start` refuse an old role of `session_limits`, and `wb prompt` and `wb start` an old project text of the role, naming `wb upgrade`.
  A plan's file, accepted on its branch, is never rewritten: its `reads` under the old names is read as the new.
- **Plans in the old folder** (#362): each file under `.watchbill/issues/`, the folder of the plans' files before revision 0.13.0, is named on standard error with the command that moves it, `mkdir -p .watchbill/plans && git mv .watchbill/issues/<file> .watchbill/plans/<file>`, and none is moved: a plan's files are on its branch, which `wb upgrade` does not touch.
  It is said with `--dry-run` and with nothing to do as well.
- **Nothing to do:** a repository at the installed revision, its files, its manifest, its two lines, its patterns and the fetch line, ends with 0 and writes nothing.
  That is so right after an upgrade too, before the commit.
  The same version with another hash is upgraded.

The exit status:

- **0**: it wrote and the check holds, `--dry-run` said what it would write, or there was nothing to do.
- **1**: it was refused and wrote nothing, or it wrote and the check does not hold.
  The differences are said, and what was written stays.
- **2**: `wb upgrade` was used wrongly, the folder is not in a git repository, or `.watchbill/watchbill.yml` is not there; `wb init` sets Watchbill up.

## Taking a job in

A job is a text of what is to be built ([docs/revision.md](docs/revision.md), point 15).
`wb add` takes one in, as `git add` takes content in: its text is stored in git as a blob, under the hash of its content, and the job is named by that hash (#364).
`wb plan` groups jobs into a plan ([Grouping jobs into a plan](#grouping-jobs-into-a-plan)).
The pipe is the way in, so `wb` needs no tracker:

```sh
gh issue view 54 | wb add -F - --source https://github.com/acme/brake-controller/issues/54
wb add -F job.txt
wb add --name brakes -m 'The brakes hold the train on a slope of 4 %.' -m 'They are tested at 80 km/h.'
wb add --from github 54
wb add -e brakes              # edit its text
wb rm brakes                  # take it out
```

- **The text** is given in exactly one way: `-F <file>` (`--file`), `-F -` for standard input (a pipe or a here-document), `-m <text>` (`--message`), or `--from <adapter> <number>`.
  `-m` may be given more than once, and the texts are joined and cleaned up as `git commit -m` does it: each a paragraph, the whitespace at the end of each line taken off, runs of blank lines made one, and blank lines at the start and the end taken out.
  A file is read only where it is a plain file: a FIFO, a device or a folder is refused with 1, and a pipe is read with `-F -`.
  A text that is empty, not UTF-8, or over 1 MiB is refused with 1.
  A word on its own, as `wb add 14`, is used wrongly (2): a tracker's issue is taken in with `--from`.
- **The name** of a job is its hash: the ref `refs/watchbill/jobs/<hash>`.
  A job is named by its whole hash, or by a prefix of 7 hex digits or more that one job alone has, as git names a commit; a prefix that several jobs have is refused with 1, and they are listed.
  It is shown by its first 12 hex digits.
  `--name <name>` names it by that name too, the ref `refs/watchbill/jobs/<name>`.
  A name may hold `/`; a name that `git check-ref-format` refuses, one that meets another as a folder, one that is taken, and one of which a part between `/` is 7 or more hex digits and nothing else, which would read as a hash, are refused with 1, as is a text whose hash meets a ref there as a folder.
- **What it writes:** the blob of the text, `job.yml`, a tree of `job.yml` and `text`, a commit, and the refs of its hash and its name, in one transaction.
  It says each first.
  `job.yml` holds the hash, whether the text is kept, the source (`--source <address>`, the adapter and the number of `--from`, or `none`), the level, the person's git identity and the time.
  The commit is signed by the key git signs with (`watchbill.signingkey` where set, #340), which `.watchbill/signers` of the default branch must hold with the role `accept`, as a commit of `wb plan` is (#327); where it does not, git has no signing key set, or the list is missing, it is refused with 1 before anything is written.
  A job's ref that is not one line of such commits, or is a symbolic ref, is not read, and nothing is written on it.
- **The same text again** changes nothing, ends with 0 and names the job.
  With another `--name` it is refused with 1: a job keeps the name it was taken in under.
  The text of a job taken out is refused with 1.
- **`--from <adapter> <number>`** runs the pattern `issue_text` of `watchbill.yml` for the number, as the person, takes what it prints as `-F -` takes it, and keeps the adapter and the number as the source.
  Until adapters are built, the adapter is set up where `tracker:` of `watchbill.yml` is its name and the file has `issue_text`; otherwise it ends with 2 and says to pipe the text in.
  The refusal names only what is wrong here (#397): no `tracker:`, a `tracker:` of another name (the one the file has), or no `issue_text`. Where `watchbill:` of the file is older than this `wb`, it says so and names `wb upgrade`, before the pipe it suggests.
- **The level** of a job is `--level <level>`, or the repository's ([Confidentiality](#confidentiality)).
  The text is in every clone it reaches and cannot be deleted from them, so a level above the repository's is refused with 1, and so is a run on a machine with no organisation's file.
  `--hash-only` keeps the hash and the source, not the text, where the organisation's file has `jobs: hash_only: allowed`; otherwise it is refused with 1.
- **`wb add -e <job>`** (`--edit`, git's word in `git add -e`) opens the job's text in the editor git would use (`GIT_EDITOR`, `core.editor`, `VISUAL`, `EDITOR`), from a file in the git folder, `WB_JOB_EDIT`, that it names first, never writes over, and removes after.
  A changed text is a new job that takes the old one's place, with its source and its level: its names move to it, its commit comes after the old one's, and the old job is taken out by a marker that names the new.
  The old text stays in the history.
  Where nothing changed, or the editor fails, nothing is written.
  A job in a plan is put in its place in the plan too, in the same order, by a signed commit on the plan's ref (#365).
- **`wb rm <job>`** (git's pair to `wb add`) takes the job out by a marker: a commit after the job's whose tree adds `removed`, with the person's git identity and the time, and every ref of the job moved to it in one transaction.
  Nothing is rewritten, and its name and its hash stay taken.
  A job in a plan is taken out of the plan too, by a signed commit on the plan's ref (#365).
- **A job of a plan whose work has started** is not changed: `wb rm` and `wb add -e` end with 1 and name the plan, once its branch holds a commit the default branch does not, or this machine keeps a view of it with work not taken back, as `wb plan remove` refuses.
  The last job of a plan stays in it: `wb plan remove` removes the plan.
- **The jobs not planned** are listed by `wb status` under the heading "Jobs not planned", by their names or their first 12 hex digits, with their sources ([Where each plan stands](#where-each-plan-stands)).
  A job taken out is not listed, and neither is a job in a plan.
- **`wb add -n`** (`--dry-run`, git's word in `git add -n`) makes every check `wb add` makes and writes nothing (#422).
  It says, a key and its value to a line, the job's name (`name:`, by its hash, and by `--name` where one is given), its level (`level:`), what decided it (`decided by:`: the `--level` given, else the line `confidentiality:` of `watchbill.yml`, else the organisation's most restrictive level), and whether the text is a job already (`already a job:`).
  It ends with 0 where `wb add` would go through, and with 1 and the reason where it would be refused.
- **It only queues.**
  It runs no prompt and starts no session.
  With `-F` and `-m` it asks nothing of the network and runs no pattern.
  With `--from`, `-n` still runs the pattern `issue_text`, as `wb add --from` does: what the pattern does is the team's.
- **The jobs are local,** as git's index is.
  No command of `wb` pushes or fetches `refs/watchbill/jobs/`: the shared backlog is the tracker.
  A person who wants to hand a job over pushes its ref with git.
- **`wb plan add`** took a job in until 0.13.0.
  It is no longer known: it ends with 2 and names `wb add`.
  The plans that `wb plan add` of 0.12.0 wrote, `refs/watchbill/<name>`, are read by no command since #365: `wb status` lists each under "Not read", and says how to take its text in again with `wb add`.

The exit status: 0 the job is taken in, taken out, or nothing changes; 1 it was refused, and nothing is written; 2 it was used wrongly, no adapter is set up for `--from`, or the repository is not set up.

## Grouping jobs into a plan

A plan groups one job or more under one name, as `git commit` groups what was added (#365).
It is the unit of work: the planner writes its file, a person accepts it, and the roles start on it.
The start of work is:

```sh
wb add --from github 14 && wb add --from github 15
wb plan -ab fixes             # every job in no plan, into the plan "fixes"
wb start planner fixes        # the planner writes the plan's file; its stamp pushes the plan
wb plan show fixes            # read it
wb accept fixes               # accept the plan's file
wb start tester fixes         # the work
wb accept fixes               # accept the work
```

The person never has to check out the plan's branch (#299): `wb` reads it and writes to it whatever branch is checked out.
A person may check it out, to look at or change the work; only then are its local changes looked at.

- **`wb plan [-a | <job>...] [-b <name>]`** makes a plan of the jobs, locally, and starts nothing.
  It says first the plan's name and its jobs, then what it writes.
  The jobs are named as `wb add -e` names a job, and taken in the order given.
  `-a` (`--all`) takes every job in no plan, in the order they were added, as `git commit -a`; `-ab fixes` bundles, as git's short flags do.
  `-a` with a job named is used wrongly (2), as `git commit -a <paths>` is, and so is neither.
  With no job in no plan, `-a` ends with 1 and says `nothing to plan`.
- **The name** is `-b <name>` (`--name`, from `git checkout -b`, as the plan's name is its branch), else the plan's hash, the hash of its first `plan.yml`, shown by its first 12 hex digits and named by a prefix of 7 or more that one plan alone has, as a job is.
  A name is letters, digits, `.`, `_` and `-`, as the plan's file is named; a plan is not named `list`, `show`, `edit` or `remove`, nor by 7 or more hex digits and nothing else (1).
  `-b` of a plan that is there adds the jobs to it, after its own.
- **A job is in one plan at a time.**
  A job in a plan that is not removed is refused (1), naming that plan.
  A job of a plan removed may be planned again.
- **`wb plan -n`** (`--dry-run`) makes every check `wb plan` makes and writes nothing (#422).
  It says, a key and its value to a line, the plan's name (`plan:`; with no `-b`, that it is named by its hash when it is written), its jobs in order (`job:`, those of a plan that is there first), its level (`level:`, the highest of its jobs'), and each runner of the organisation's file whose planner `wb start planner` would clear for this repository (`runner:`).
  It ends with 0 where `wb plan` would go through, and with 1 and the reason where it would be refused.
  Where no runner may run the planner it says `runner: none,` and the reason, and with no organisation's file it still ends with 0.
- **The store.**
  A plan is `refs/watchbill/plans/<plan>`.
  Its commit's tree holds `plan.yml`, which lists its jobs by hash in their order, each with its name, its source, whether its text is kept, its level, who added it and when, and the text of each job kept, under `jobs/<hash>`: the plan's ref carries all that the planner and the roles read.
  Every commit on it is signed by the key git signs with, which `.watchbill/signers` of the default branch must hold with the role `accept` (#327); where it does not, git has no signing key set, or the default branch holds no list, it refuses with 1 before it writes anything.
  It also refuses where the ref is not as `wb` writes it ([The stamp on the plan's ref](#the-stamp-on-the-plans-ref)).
  The stamps are on it.
- **Shared by the planner's push.**
  `wb plan` writes the plan's ref locally only.
  The planner's stamp, pushed as the lock (#236), takes the plan to `origin`.
  The fetch line `+refs/watchbill/plans/*:refs/watchbill/plans/*`, which `wb init` writes and `wb upgrade` puts in place of `+refs/watchbill/*:refs/watchbill/*`, fetches the plans and leaves the jobs alone.
- **`wb rm` and `wb add -e`** of a job in a plan take it out of the plan, or put the new job in the old one's place, in the same order, by a signed commit on the plan's ref, in the same transaction as the job's own refs.
  Once the plan's work has started they are refused ([Taking a job in](#taking-a-job-in)).
- **`wb plan list`** prints each plan once, by its name, or its first 12 hex digits where it is named by its hash, one to a line, and nothing else, for a script to read.
  A plan removed is not listed.
  A ref under `refs/watchbill/plans/` that is not a plan, a symbolic ref, or a copy of another plan's ref, is passed over and said once on standard error: a job is in one plan at a time.
  `wb status` lists a symbolic ref or a copy under "Not read", with why and how to repair it, and ends with 1, and `wb plan` refuses a job such a ref holds, naming the ref, and leaves it out of `-a`, until a person repairs it.
- **`wb status`** lists every plan that is not removed, by its name, whatever its name, with its state ([Where each plan stands](#where-each-plan-stands)): with no file or stale it waits for a person to run the planner (`L`, with the hint `(use "wb start planner <plan>..." to plan it)`); written, or not accepted, it waits for a person to accept it (`P`); accepted, an agent moves.
- **A fetch undoes a local commit of a plan.**
  The fetch line is forced, and `wb plan`, `wb rm` and `wb add -e` write the plan's ref locally only: where the planner's stamp took the plan to `origin`, a `git fetch` of `origin` puts the ref back where `origin` has it, until the next planner round pushes it.
  Take a job into a plan before its planner round, or run the planner again after.
- **`wb plan show <plan>`** prints each job of the plan with its hash, its name, its source, whether its text is kept, its level, who added it and when; then the plan's file and its state, and the file itself.
  It reads the file and its acceptance from the plan's ref alone, never from a branch or the working tree (#404), and says so:

  ```
  plan fixes
  job 1: 3b18e512dba79e4c8300dd08aeb37f8e728b8dad  name -  from github 14  kept  level internal  by Ada Lovelace <ada@example.org>  2026-11-24T09:12:40Z
  job 2: 9c0e7f1a42d3b5e6f7081922a3b4c5d6e7f80912  name -  from github 15  kept  level internal  by Ada Lovelace <ada@example.org>  2026-11-24T09:12:52Z
  plan's file: .watchbill/plans/fixes.yml, read from refs/watchbill/plans/fixes
  state: accepted by Ada Lovelace <ada@example.org> at 2026-11-24T10:02:11Z
  ```

  The state is `no file` (no planner round has written it), `written` (it waits for a person), `stale (<job> changed)` (or `stale (no planner round has read <job>)` where no planner round counts), `accepted by <who> at <time>`, or `not accepted (<why>)`: the file changed after the acceptance, a planner round came after it, or its signed tag does not check ([The signed acceptance](#the-signed-acceptance)).
  `wb status <plan>` says it too, on a line `plan:`.
- **Stale.**
  A plan's file is accepted only where the last planner round read every job of the plan as it is now: the planner's stamp names the hashes of the jobs it read, in its lines `job:`.
  A job added, edited (`wb add -e`) or taken out (`wb rm`) after that round makes the plan stale: `wb accept` refuses with 1 and names `wb start planner <plan>`.
  The signed tag of an acceptance names the jobs, so an acceptance made before the change is void.
- **After the acceptance.**
  A planner round voids it, even where the file comes out the same, as a new round is a person asking for the plan to be looked at again: a `[stamp] planner` after the commit of the acceptance's tag on the plan's ref.
  A stamp that a `[revert]` took back counts for nothing.
  `wb plan show` and `wb status` say so, and `wb start` and `wb prompt` hand out no prompt of the plan and start no session of it.
  To accept again, run `wb accept`: it makes a new tag, and the old one stays.
- **`wb plan edit <plan>`** opens a copy of the plan's file of the plan's ref in the editor git would use (`GIT_EDITOR`, `core.editor`, `VISUAL`, `EDITOR`), and writes the edit on the plan's ref as one commit `[edit] <plan>`, signed by the person with the role `accept` (#404).
  It needs the checkout on the plan's branch, and says so before it opens anything; nothing is committed on the branch.
  Where nothing changed, it commits nothing.
  Where the editor fails, or the file no longer holds its form or names another plan, it commits nothing, keeps the edited copy and says where.
  Where the file was accepted, it says that the acceptance holds no longer.
- **`wb plan remove <plan>`** takes a plan out by a marker: a commit after the plan's whose tree adds `removed`, with the person's git identity and the time, and its ref moved to it.
  Nothing is rewritten, and the name stays taken; its jobs may be planned again.
  It says first which rounds stop counting and which count again.
  It is refused while a role's work on the plan is not done: its branch, by the pattern `branch`, holds a commit the default branch does not, or this machine keeps a view of it with work not taken back.
- **The planner reads every job.**
  `wb start planner <plan>` of a plan brings its jobs into `.watchbill/issue/<plan>.md` of the view, in the order of the plan, and runs no `issue_text`.
  One job is its text as it is; with more, each is under a line `--- job <n>: <hash>, from <source> ---`, and a job kept as its hash alone says so.
- **`wb plan accept`** accepted the plan's file until 0.13.0.
  It is no longer known: it ends with 2 and names `wb accept`, which accepts what waits ([A plan is done](#a-plan-is-done)).
- **Nothing is posted to the tracker for a plan**, removed or not.
  No `[accepted]` notice and no copy of a stamp, a marker, a question or an answer, whatever `issue_comment` holds.
  Nothing `wb` decides is read from a post: rounds and steps come from the signed stamps, the acceptance from its signed tag, questions and answers from commits on the plan's ref, and what waits for a person from `wb status`.
  A team that wants notices at the tracker writes them from `wb status --porcelain` or `wb log`.
  A name with no plan, whose file is written by hand, posts its copies as before.
- **The tie-back to the tracker** is the change of the coder: `wb` adds to the description the session wrote one line for each job of the plan taken in by `--from`, in the closing form of the git server, `Closes #14`, so that the git server closes the tracker's issue when the change is merged.
  `wb add --from` records it in the job's `job.yml`, as `from: <adapter> <number>`, beside the text and not in it, and the plan carries the record.
  Only a job whose adapter is `tracker:` of `watchbill.yml` is named: the git server closes that tracker's issues.
  A job of `-F` or `-m` is not named, whatever its `--source`, and neither is a job taken in before the record.

The exit status: 0 it is done, or nothing changes; 1 it was refused (a name that is no plan, a plan removed, a job in another plan, among others), and nothing is written; 2 it was used wrongly or the repository is not set up.

## The prompt of an assignment

`wb prompt <role>` prints the prompt of a role on standard output, and nothing else.
Whatever starts an agent's session, in any language, calls it as a process.
Run it anywhere inside the repository.
It writes nothing.
`wb start <role>` ([below](#starting-a-session)) does all that `wb prompt` does, then posts the stamp and starts the session.

The prompt is the role's text of the pinned revision, then the project's own text (`.watchbill/project/all.md`, `.watchbill/project/style.md` and `.watchbill/project/<role>.md`, where they are, in that order).
The project's text is taken as `HEAD` has it (#211): `wb prompt` and `wb start` refuse with 1, naming each such file, before any pattern runs, where a file of the role's prompt differs from `HEAD`, is in the working tree and not in `HEAD`, or is in `HEAD` and not in the working tree.
A person commits the change, or takes it back with git.
No flag lifts this.
Every `part:` hash of a stamp is then the hash of a file in a commit.
A file of another role does not count, and `wb check` is unchanged: it only reads the text for placeholders.
A link, a FIFO, a folder or a file over 1 MiB in the place of a file counts as differing and is never opened.
A file over 1 MiB in `HEAD` is refused as too big.
A call asks only for what `wb` cannot know on the machine: the plan, and for the reviewer and the fixer the change and the round.
The change and the round live at the tracker and the git server.
Where `watchbill.yml` has the patterns for them, `wb prompt` works them out by running those (#84); otherwise they are given.

```sh
wb prompt tester 54
wb prompt coder 54
wb prompt reviewer 54                                 # the change and the round worked out
wb prompt fixer 54 --change 168 --round 1             # given, as a repository with no patterns needs
wb prompt reviewer --change 174                       # a change with no plan
```

The plan is the word after the role, or `--plan`; both together end with 2.
The tester and the coder with no plan end with 2 and the usage.
Only the reviewer and the fixer take a change alone, with no plan (see [Taking it on one role at a time](#taking-it-on-one-role-at-a-time)).
The placeholders are filled from the options, one for each, and what no option gives is derived.
An option given always wins over the derived value, and the stamp holds each value as it was handed out:

- `--plan <text>`, `--change <text>`, `--requirements <text>`, `--round <text>`, `--checkout <text>`, `--branch <text>`, `--issue_address <text>`, `--change_address <text>`, `--classed <text>`, `--classed_touched <text>`, `--description <text>`, `--brought <text>`, `--questions <text>`, `--change_comment <text>`, `--needs_person <text>`.
  What each is, is in `.watchbill/revision/roles/placeholders.md`.
- `checkout` is the root of the repository `wb` runs in.
- `description` is `/run/watchbill/description`, the file in the sandbox that the coder writes the change's description to (#151).
  `wb start` takes `--description` only where it prints.
- `brought` is `/run/watchbill/in`, the folder in the sandbox of what `wb start` brings in for a session (#153); `questions`, `change_comment` and `needs_person` are `/run/watchbill/questions`, `/run/watchbill/change_comment` and `/run/watchbill/needs_person`, the files a session writes for `wb` to post.
  `wb start` takes their options only where it prints.
  No role's text names `{issue_address}` or `{change_address}` since #153: they fill the project's own text.
- `classed` and `classed_touched` are worked out for a prompt that holds them: see [Classed code](#classed-code).
- `issue_address` and `change_address` are the patterns of those names in `.watchbill/watchbill.yml`, with `{issue}` and `{change}` filled in.
  `wb init` proposes them for a GitHub `origin` (`gh issue view {issue} --repo <repository>; gh issue view {issue} --repo <repository> --comments`, `gh pr view {change} --repo <repository>; gh pr view {change} --repo <repository> --comments`: each shows the text or the description first, then the comments, as `--comments` alone hides the first).
  For a GitLab `origin` it writes one command each, with `--comments`.
  For another server, or none, there is no pattern and the option must be given.
  For a plan of `wb plan` (#365), `issue_address` is `none` in the project's text, as it has no issue to link to, unless the option is given (#620).
- `branch` is the pattern of that name in `watchbill.yml`, proposed as `plan-{plan}`, with `{plan}` filled in.
  Since revision 0.13.0 it takes `{plan}`, and a `branch` that holds `{issue}` is refused by name with 1, with `{plan}` to write in its place (#362).
  The planner makes the branch, so it gets the pattern as it is.
  For the tester, the coder, the reviewer and the fixer it is the one local branch (from the refs of the repository) whose name is the pattern, or starts with it and a `-`.
  None, or more than one, is refused with 1, the names found are said on standard error, and `--branch` must be given.
- For a reviewer or a fixer of a change with no plan, `branch` is the branch checked out.
  `wb` asks nothing of the network, so it cannot see which branch the change is from: it refuses, with 2 and the words to give `--branch`, a HEAD on no branch, the branch that `origin/HEAD` names (where changes go), and any branch where `origin/HEAD` is not there.
- `round` and `change`, where the role's text holds them (the reviewer and the fixer) and they are not given, are worked out as `wb start <role>` works them out ([the round and the change](#the-round-and-the-change)), when `watchbill.yml` has the patterns.
  Without them the options are needed, as before.
  What was worked out is said on standard error, for example `wb prompt: round 2 (1 reviewer stamp on plan 41)`, then `wb prompt: plan 41, change 174 (from the branch plan-41)`.
  This, and nothing else of `wb prompt`, asks the network, through the team's own patterns.
  The tester and the build ask nothing.
- `requirements` is the text "the numbered requirements of plan {plan}" when the plan has no file, and "what the description of change {change} says the change does" for a reviewer or a fixer with no plan.
  When the plan has a file, see "A plan with a file" below.
- With no plan, the text of the reviewer and the fixer has `none` for `{plan}` and `{issue_address}`, and says what to do where the plan is none.
  The stamp's `plan:` is empty.
- A repository set up before these patterns have no lines for them in `watchbill.yml`.
  It works as it did: the options are needed, and `wb check` does not fail on it.
  A pattern that is not a text is refused by the loader, and that shows at `wb prompt` when it needs the pattern, not at `wb check`, which does not read the patterns.
- From revision 0.0.6 the thing at the tracker is an issue, where earlier revisions said task (#78).
  `--task` and `--task_address` are not known, and end with 2 and the usage.
  A `watchbill.yml` that still has the key `task_address`, or `{task}` in a pattern, is refused by name with 1, with what to write in its place: `issue_address`, `{issue}`.
  A repository set up before 0.0.6 is brought to it by hand.
- From revision 0.0.8 the key `breakdown` of `watchbill.yml` is read by nothing (#116).
  A `watchbill.yml` that still has it is refused by `wb prompt` and `wb check`, with 1, the line named and the words to remove it.
- From revision 0.13.0 what `wb` works on is a plan: one job or more under one name, where an issue is only the tracker's thing (#362).
  The plan's file is in `.watchbill/plans/`; since #404 it lives on the plan's ref, and that folder is in `.gitignore`.
  A plan's file, `.accepted` or `.finished` still under `.watchbill/issues/` is refused by name with 1, with the command that moves it, as `mkdir -p .watchbill/plans && git mv .watchbill/issues/54.yml .watchbill/plans/54.yml`, and nothing is read or written for that plan until it is moved.
  `wb upgrade` names each file under `.watchbill/issues/` on standard error, and moves none: a plan's files are on its branch, which `wb upgrade` does not touch.
  The pattern `branch` takes `{plan}`, and one that holds `{issue}` is refused by name with 1, with `{plan}` to write in its place.
  `wb prompt --issue` is `--plan`; `--issue` is not known, and ends with 2 and the usage.
  The role files say `{plan}`.
  A stamp writes `plan:`, and one written with `issue:` is still read.
- The plan in the branch and in the issue's address, and the change in the change's address, are filled into text that an agent runs, so each must be plain: letters, digits, `.`, `_` and `-`, with no `..`, not starting with `.` or `-`, not ending with `.` or `.lock`.
  Anything else is refused by its option name, with 2 and nothing on standard output.
  A value that fills no pattern (the option for it is given) is taken as it is given.
- A value is taken as it is given, also when it starts with `-` (`--plan -x` or `--plan=-x`) or holds a line break.
- A placeholder that the prompt uses and that got no value, given or derived, is refused by name.
  An option for one it does not use is ignored.
  An empty value (`--plan ""`, or a variable that is not set) is refused by name, as an option with no value is: a prompt is never handed over with a hole in it.
  Only an empty value is refused: a value of white space is taken as it is given.
- `--parts` prints, in place of the text, the SHA-256 and the path of each part, one line each, in the form `sha256sum` prints.
  Run `sha256sum -c` on them at the root of the repository to see that the files are as they were.
- `--runner <name>` names the runner the prompt is handed to.
  The planner needs it: see [Confidentiality](#confidentiality).
  For the tester, the coder, the reviewer and the fixer it is taken without a check in this revision, and the stamp names it.
  A value that is empty, given twice, or not one plain line is used wrongly.
- `--stamp` prints, in place of the text, the stamp of the assignment: what was handed out ([docs/revision.md](docs/revision.md), point 12).
  It is lines of `name: value` in this order: `role`, `model`, `effort`, `runner`, `version`, `revision`, `plan`, `change`, `round`, `branch`, `checkout`, `time`, `view`, `level` (only for a role that runs in a view, #209), then one line `part: <sha256>  <path>` for each part.
  `model` and `effort` are those of the model table for the role, and for the planner those its runner is cleared with.
  `runner` is the value of `--runner`, and empty when none is given.
  `version` and `revision` are those of the pinned revision.
  `time` is UTC, as `2026-11-17T18:04:05Z`.
  A value that is empty, or that the prompt of the role does not hold (`--change` for `build`), is written as its name and the colon alone: it was not handed out.
  The round is the exception: `round:` holds the round that `--round` gives, for every role.
  Where it is not given, it is worked out only for a role whose text holds `{round}`, as above; for the tester and the coder `round:` is then empty, because `wb prompt` asks nothing of the network for them.
  `wb start <role>` always fills it, and it agrees with the first line it posts (#136).
  A value of `--plan`, `--change`, `--round`, `--branch` or `--checkout` that holds a control character, a line or paragraph separator, or white space at its start or end is refused by name, as one field must stay one line that a comment can trim.
  `--stamp` with `--parts`, and either given twice, are used wrongly.
- `--show-origin` prints the whole prompt as it is, and before each part one line `# <kind>  <path>  [(<source>)  ]<hash>`: the kind is `revision` (the role's text of the pinned revision), `plan` (the plan's file, `(accepted)`) or `project` (the project's text as `HEAD` has it, `(HEAD)`), and the hash is that of the part's `part:` line of the stamp.
  The fixed line between the revision's text and the project's has the line `# wb  …`, with no hash.
  Right after a part's line stands one line `# {<name>}  <where its value came from>` for each placeholder the part holds: given on the command line, named by `wb` (`{brought}` and the files a session writes), or worked out from the repository, `watchbill.yml` or the plan's file.
  The lines that are not origin lines, put together, are what `wb prompt` prints without the flag (#291).
  It is not used with `--parts` or `--stamp`, and `wb start <role> --show-origin` does the same.

For a GitHub `origin`, `wb init` writes the addresses so that each shows the issue's text or the change's description first, then the comments.
Here for `example/brake-controller`:

```yaml
issue_address: 'gh issue view {issue} --repo example/brake-controller; gh issue view {issue} --repo example/brake-controller --comments'
change_address: 'gh pr view {change} --repo example/brake-controller; gh pr view {change} --repo example/brake-controller --comments'
branch: 'plan-{plan}'
```

An address that ends in `--comments` alone shows the comments and hides both the issue's text and the change's description.
A repository set up with such addresses keeps its `watchbill.yml`, as `wb` never writes over it: change the two lines by hand.

### A plan with a file

The flow of a plan is: the planner reads its issue or its jobs and writes `.watchbill/plans/<plan>.yml`, which `wb` writes on the plan's ref; a person accepts it with `wb accept <plan>`, a plan of `wb plan` or a file written by hand; then the four roles are handed out: `wb prompt tester <plan>`, `build`, `review` and `fix`.
For these four, `wb prompt` looks for the plan's file ([below](#the-plans-file-and-its-acceptance)):

- **No file:** the role is handed out, and works from the issue's own numbered items (#116).
  A person may start any role alone.
  The chain's gates bind once a file is there.
- **A file that is accepted on the plan's ref:** the file and its acceptance are read from the plan's ref alone, never from `HEAD` or the working tree (#404). Where the ref holds no file and `HEAD` or the working tree holds `.watchbill/plans/<plan>.yml`, `wb prompt` prints nothing on standard output, names that file and the ref, says that the next planner round or `wb plan edit <plan>` writes it there, and ends with 1. The rule of #97, that the file and its acceptance are committed in `HEAD`, went with #404.
  The history then holds what the plan was read as before the work it allows.
  `{requirements}` is its IDs and texts, one to a line (`- 54.1: <text>`).
  Two parts follow the role's text, before the fixed line and the project's own text: the interface, and what the role may change (`changes`) and read (its own list of `reads`).
  The file is a part of the prompt: `--parts` and `--stamp` give its SHA-256 and path (`.watchbill/plans/<plan>.yml`) as the second part, after the role.
  Text of the file is put in as it is and is never read for placeholders.
- **A file that is there and not accepted, or changed since its acceptance:** nothing is printed on standard output, the reason is on standard error, and the status is 1.
  No prompt of the plan is handed out until a person accepts the file again.
  The same holds for a file that does not hold to its form, or holds a question.
- A value of the file that reaches a prompt is refused, by the name of its field and with status 1, before a prompt is handed out, when it holds a control character, a line or paragraph separator (U+2028, U+2029) or a bidirectional control (U+202A to U+202E, among them the right-to-left override, and U+2066 to U+2069).
  The values are the interface, each requirement ID and text, and the paths.
  A line break and a tab are allowed in the interface only.
  The file is read once and is refused when it is over 1 MiB.
- An option `--requirements` given still wins over the file.
  The interface and the lists are still handed out, and the stamp says so with the line `requirements: given`, before its part lines.
- The text of the fixer does not hold `{requirements}`, because the fixer answers findings, not requirements.
  It gets the two parts and no requirement.

`wb prompt` runs the check of `wb check` first.
When the repository is not at its revision, it prints nothing on standard output and says why on standard error.

The exit status:

- **0**: the prompt, or with `--stamp` the stamp, is printed.
- **1**: it was refused and nothing is printed: the planner's runner is not cleared for it (see [Confidentiality](#confidentiality)), the check does not hold, the clock reads before 1970 (`--stamp`), the role is not one of the revision (the roles it has are named), a project file is not UTF-8, a placeholder is not known or got no value, the branch is not found or not one, the plan's file is there and is not accepted (or changed since), `watchbill.yml` holds `task_address`, `{task}` in a pattern, `{issue}` in `branch`, or the key `breakdown`, a value derived for the stamp (the checkout, the branch) is not one plain line, a pattern run to work out the round or the change ends with anything but 0, a fixer has no reviewer stamp to answer, or the branch has no open change or more than one.
- **2**: `wb prompt` was used wrongly (no role, a third word or an option that is not known, the plan given as a word and as `--plan`, an option given twice, with no value or with an empty one, `--stamp` with `--parts`, an option given twice, a stamped value that is not one plain line, a plan or change that fills a pattern and is not plain, the planner with no `--runner`, the tester or the coder with no plan, a reviewer or a fixer with no plan whose branch is not given and is not the branch checked out), the folder is not in a git repository, or Watchbill is not set up.
  The usage or the reason is on standard error.

Each session has its stamp, the first line `[stamp] <role> round <n>`, and the lines of the stamp after it.
Since #236 the stamp of a session of a plan is a commit on the plan's ref, `refs/watchbill/plans/<plan>` ([The stamp on the plan's ref](#the-stamp-on-the-plans-ref)), and the comment on the issue a copy of it.
A reviewer or a fixer with no plan has its stamp on the change, as a comment.
`wb start <role>` writes it ([below](#starting-a-session)).
Where a session is started by hand, it has no stamp on the plan's ref: the person may post the stamp as it was printed, for people to read, and it counts for no round.
A session with no stamp on its plan's ref, or on its change where it has no plan, is not taken as the work of a role.

```
[stamp] coder round 1
role: coder
model: claude-sonnet-5-5
effort: medium
runner:
version: 0.12.0
revision: 3f0c1d9e…
plan: 12
change:
round:
branch: plan-12
checkout: /work/brakes
time: 2026-11-17T18:04:05Z
part: 9a41…  .watchbill/revision/roles/coder.md
part: 51be…  .watchbill/project/coder.md
```

For a runner that `wb` cannot start, four lines of shell that start a session with it, and record what the session was given.
The files are written to a folder of their own and moved only when both calls succeed, so a failed call leaves none:

```
t=$(mktemp -d) || exit 1; trap 'rm -rf "$t"' EXIT
set -- coder --plan 12 --requirements WB-X-1 --checkout "$PWD" --branch plan-12 --issue_address "tracker 12"
wb prompt "$@" --parts > "$t/session.sha256" && wb prompt "$@" > "$t/session.md" || exit 1
mv "$t/session.sha256" "$t/session.md" . && your-agent --prompt-file session.md
```

### Confidentiality

Confidentiality is three questions, and the view ([below](#the-view)) is the answer to the first and the third.

1.
   **What is in the view?**
   The paths the plan's file lists for the role.
   The planner writes the lists, `wb accept` checks them, and a person accepts them.
2.
   **Who may have the view?**
   The organisation's file says which runner is cleared for which level.
   In this revision code checks it for the planner only; the other roles are #11.
3.
   **What comes back?**
   The commits that keep to `changes`.
   Nothing else is taken.

A view decides how much is seen.
The level decides by whom.
A session in a view reaches the endpoints of its runner's `reach` and nothing else (#195), so every file in a view can go to them, the model of its runner among them: a view is not a barrier against sending to those.
A shared resource that is also an endpoint of a runner's `reach` is held to both rules: being given it does not clear it for a level, and being cleared for a level does not give it (#388).

Every session that `wb start` starts runs in a view, in bubblewrap (#202).
The planner and a role started for a plan with no file have a view of every file of `HEAD`, with no history ([A view of the whole tree](#the-view)).
A session started by hand, outside `wb`, runs as the person and sees the whole checkout.

Where an assignment may run is the organisation's to say, not the project's ([docs/revision.md](docs/revision.md), point 11).
In this revision it is checked for the planner, which reads more of the code than any other role.

The organisation lays out one file on each machine, by its own means: `/etc/watchbill/organisation.yml`.
`wb` reads it from there and from nowhere else: no option and no environment variable changes the path, so a team cannot clear a runner for itself.
It is read through the same loader as every YAML file of `wb`.

```yaml
levels: [public, internal, confidential]   # from the least to the most restrictive
default: claude-code                       # the runner `wb start <role>` takes when none is given
runners:
  claude-code:
    tools: this machine
    model: Anthropic, under the organisation's agreement
    agreement: <region, retention, training>
    up_to: internal                        # the highest level it may be given
    planner:                             # only when the runner is cleared for the planner
      up_to: public                        # the highest level of an assignment it may break down
      model: claude-opus-5-5
      effort: high
    start: [claude, --model, '{model}', --effort, '{effort}', '{prompt}']   # how `wb start <role>` starts a session
    binds: ['~/.local/bin/claude', '~/.local/share/claude', {writable: '~/.claude'}, {writable: '~/.claude.json'}]
    reach: [api.anthropic.com:443]         # what a session in a view reaches, and nothing else
    uses: [gpu-0]                          # the resources a session on it takes
resources:                                 # what a session needs besides a model
  gpu-0:
    kind: local                            # on this machine
    exclusive: true
  hil-rig:
    kind: shared                           # given to the session from outside this machine
```

- `levels` is at least one name, each once, from the least to the most restrictive.
- A runner has `tools`, `model`, `agreement` and `up_to`, which is one of the levels.
  `planner` is there only when the runner is cleared for the planner: its `up_to` is no higher than the runner's own, its `model` is an exact model ID and its `effort` is one of the model table's.
- `start` is there only when `wb start <role>` may start sessions on the runner ([Starting a session](#starting-a-session)).
  It is a list of one word or more, each a text of one line.
  `{model}`, `{effort}` and `{prompt}` are the only placeholders, and the first word, the program, holds none.
- `local` is there only when the runner's tools and its model both run on this machine: `local: true`, written plain (`false` is the same as no line).
  Anything but `true` or `false` is refused.
  Only a runner marked so may survey the code style for `wb init --survey` (#289); `wb` never takes a runner as local from its name, its `tools` or its `model`.
- `binds` is there only when the runner needs paths of its own in a view ([The view](#the-view)): its program, its settings, its login.
  Each is a path from the root, `/…`, or from the home folder of the person who runs `wb`, `~/…`, with no `..`, and not the root or the home folder itself.
  It is read-only, unless it is written `{writable: <path>}`.
  A path that is not there is left out.
  The paths above are where Claude Code keeps itself on one machine; they are an example, not a promise.
- `reach` is there for every runner that a session in a view runs on (#398): the endpoints it reaches from a view, through `wb`'s proxy, and nothing else ([The view](#the-view)).
  `reach: []` says on purpose that the session reaches no network, for a runner whose model runs in its own process, in the sandbox.
  A runner with no `reach` key is not set up for a view: `wb doctor` gives a fault, and `wb start` and `wb init --survey` refuse it with 1 (`limit:`), before anything is posted or made.
  Each is `<host>:<port>`: the host a name, an IPv4 address, or an IPv6 address in brackets, quoted (`'[::1]:8080'`); the port from 1 to 65535.
  A name is compared without case.
  No path, user, wildcard or range, and each endpoint once.
  Such an endpoint takes `CONNECT` alone.
  A local model on this machine that serves plain HTTP, such as Ollama, is written `http://<host>:<port>`, as `http://localhost:11434` (#336): the host is `localhost`, `127.0.0.1` or `[::1]`, the port is written, and nothing follows it.
  Any other scheme, `https://` among them, is refused: an endpoint reached by TLS is `<host>:<port>`.
  The endpoint above is an example, not a promise.
- `default` is the name of one of the runners.
- `resources` is there only when the organisation names resources (#388): a map from the name of each to its fields.
  `kind` is `local`, a resource of this machine, or `shared`, one used by more than one person or machine, which a person or a scheduler outside `wb` gives to the session.
  A local one may have `exclusive`, `true` or `false`, written plain; what it means for a start is #391's.
  A shared one has no `exclusive`: `wb` cannot see a hold on another machine.
  `wb` counts no capacity, keeps no queue and books nothing (#382).
  A resource is named as a plan is: letters, digits, `.`, `_` and `-`, at most 64 of them, and not starting with `.`.
  Any other name, here, in `uses`, in the `resources` of `watchbill.yml` or of a plan's file, is refused where it is read, naming the place.
- `uses` is there only when a session on the runner takes resources: a list of their names, each once.
  A name the file does not name is read, and `wb start` refuses it ([What it checks](#what-it-checks)).
- `jobs` is there only when the organisation lets `wb add --hash-only` keep a job's hash without its text: `jobs: {hash_only: allowed}`.
  Its one key is `hash_only`, `allowed` or `refused` ([Taking a job in](#taking-a-job-in)).
- A key that is not known, at any depth, a level written twice, a field missing or a value of the wrong type is refused, with the file and the place named.

The repository states its own level, as the line `confidentiality:` of `.watchbill/watchbill.yml`.
Where the line is missing, the level is the most restrictive of the list.
A level that is not on the list is refused by name, and so are `levels` and `runners` in `watchbill.yml`: they are the organisation's.

`wb prompt planner <plan> --runner <name>` hands out the prompt only when the organisation's file is there, names the runner, the runner has `planner`, and the repository's level is no higher than the planner's `up_to`.
Otherwise it prints nothing on standard output, names on standard error the file it looked for, the runner, or the level and the `up_to`, and ends with 1.
With no `--runner` the planner ends with 2 and the usage.
Its stamp has `runner: <name>` and the `model` and `effort` of the runner's `planner`, and `--parts` adds two lines after the parts: `level: <the repository's level>` and `runner: <name>`.

What it does not do yet (#11): the tester, the coder, the reviewer and the fixer are not refused on a runner or a missing file, and the level of a plan is not read.
It cannot stop a person from pasting code into another tool, or running a session with a prompt that `wb` did not hand out.
The stamp on the plan's ref is what shows where the work was handed out.

## The view

Three questions settle confidentiality ([above](#confidentiality)).
The view answers the first and the third.

A session of the tester, the coder, the reviewer or the fixer of a plan with an accepted, committed file sees only the files its plan's file lists for it (#126).
The program keeps this limit, not the prompt.
Every other session that `wb start` starts runs in a view of every file of `HEAD`, in bubblewrap too (#202): the planner, and a role with no plan's file.
No session that `wb start` starts runs as the person with the checkout writable.

- **What it holds.**
  A new folder, `<state>/watchbill/views/<time>-<role>-<plan>/`, made by `wb` from the paths of `changes` and of the role's `reads`, as they are on the plan's branch, or on the default branch before it is there, whatever branch is checked out (#299).
  It is a new repository with one commit of those files, on a branch of the plan's branch's name, with no remote and no history of the repository.
  A path of `changes` that is not there yet is not made: the session may make it.
  A worktree or a sparse checkout would not do: `git show` reads every file from the history.
- **A local change stops the start** (#172).
  The view is made from `HEAD`, so a path of it that differs from `HEAD` in the index or in the working tree (changed, staged, deleted; a rename is named by both its paths), or a file marked `assume-unchanged` or `skip-worktree` that is changed, or any untracked file under a path of `changes`, would not be seen by the session, and its commits might not come back over it.
  `wb` names each such path under the heading `local changes:`, one to a line as `git status` says it, `  modified: <path>` or `  untracked: <path>`, the paths of `changes` first (#397), and ends with 1, before the stamp is posted and before the view is made.
  A folder that is a git worktree or a repository of its own is one line with its count, as `  untracked: .claude/worktrees/ (20 git worktrees)`. Where every path is untracked, the step said is to have git ignore them, in `.git/info/exclude` or `.gitignore`, beside `--ignore-local`, and not to commit them.
  Where every such path is under `reads` only, the refusal is a guard (`guard:`), and `--ignore-local` passes it: the session sees `HEAD`'s file.
  A change under `changes` is a limit (`limit:`), never passed, and the message says so.
  A start that went on with it has the line `local: ignored <n>` in its stamp, after `view:`, and the file `local` in its session's folder; without it the stamp has no such line.
  An untracked file under `changes` is named also when it is ignored, by the checkout's rules or by the person's own: the fast-forward at the end writes over an ignored file without a word, so the most restrictive applies.
  An untracked file under `reads` is not in the view and is not named.
  More than 20 paths of one list are said as the first 20 and a count.
  The planner and a role with no plan's file are checked over the whole tree ([A view of the whole tree](#the-view), below).
- **Where it runs.**
  In bubblewrap (`/usr/bin/bwrap`, from the package `bubblewrap`): the view at the path of the checkout, writable, so that `{checkout}` of the prompt is right.
  `/usr`, `/etc` and `/sys` are there read-only, `/tmp` and `/run` are its own, and the home folder is an empty one of its own, with the runner's `binds` in it.
  The checkout's `.git` and `.watchbill/`, the folder of the organisation's file and the person's other folders are not there.
  The variables `GIT_*` are not handed in.
  The network is its own, below.
- **The network** (#195).
  The sandbox has a network of its own (`--unshare-net`): only its own loopback.
  No service of this machine (`localhost`, a database, a local model server) and no other host is reached from it, but through `wb`'s proxy, and the proxy lets through only the endpoints of the runner's `reach`.
  - **The proxy** runs in the `wb` that waits for the session, outside the sandbox, on a Unix socket in `<state>/watchbill/out/<view>/net/`, which the sandbox holds read-only at `/run/watchbill/net`.
    No port is opened on the machine.
    It takes `CONNECT <host>:<port>` alone, to an endpoint of `reach` alone, the same name or address and the same port: `wb` resolves the name outside and passes the bytes both ways unread, so it never sees inside TLS.
    Plain HTTP is refused, to an endpoint of `reach` too, but to a plain endpoint (below), and so are a request not read whole within 10 seconds, a head over 8 KiB, and a connection over 64 open at once.
    A refusal is answered `403` with one line, `wb: <why>`.
    An endpoint of `reach` that cannot be connected to is answered `502`.
  - **A plain endpoint** (#336).
    An entry of `reach` written `http://<host>:<port>` is plain, and is taken only where its host is `localhost`, `127.0.0.1` or `[::1]`: this machine, where a model such as Ollama serves plain HTTP.
    `https://` and every other scheme are refused, and an endpoint elsewhere still takes `CONNECT` alone.
    To a plain endpoint the proxy also takes a request in absolute form, `<method> http://<host>:<port>/<path> HTTP/1.1`, as a client sends it through `HTTP_PROXY`: the host and port must be the endpoint's, and the head must have one `Host:` header that names the same host and port.
    The proxy reads the head under the same limits, connects only to a loopback address, sends the request on in origin form, `<method> /<path> HTTP/1.1`, and then passes the bytes both ways unread.
    It refuses a plain request to any other host or port, to an endpoint that takes `CONNECT` alone, with a `Host:` header that differs from the target, has no port or is given twice, and one with a user, a fragment or no path.
    It takes `CONNECT` to a plain endpoint too.
    What passes to a plain endpoint is not encrypted, and `wb doctor` says so.
    The client must use `HTTP_PROXY`: inside the sandbox nothing listens on `localhost:11434`, and a client that goes there directly reaches nothing.
  - **The way in.**
    The program of `wb` is bound read-only at `/run/watchbill-forward` and runs first in the sandbox: it listens on `127.0.0.1:3128` of the sandbox's own loopback, starts one copy of itself that passes each connection to the proxy's socket, and runs the runner's `start` in its own place, so that the session keeps its process, its signals and its terminal.
    The runner is given `HTTPS_PROXY`, `https_proxy`, `HTTP_PROXY` and `http_proxy`, `http://127.0.0.1:3128`; `ALL_PROXY`, `all_proxy`, `NO_PROXY` and `no_proxy` are taken out, so that nothing goes around the proxy.
    The resolver of this machine is not in the sandbox.
  - **A runner with `reach: []`** gets no proxy and no forwarder, and the eight variables are taken out: the session reaches no network.
    A runner with no `reach` key at all is refused before that (#398): `wb start` ends with 1, in the words of `wb doctor`, naming the runner and the organisation's file, and says to add `reach: [<host>:<port>]` or `reach: []`.
  - **What is said.**
    Before the session `wb` says the endpoints it reaches, or that it reaches no network.
    The stamp has the line `reach:`, and the lines of the start the file `reach`.
    Each connection refused is a line of the file `refused` of the lines; nothing is said on the terminal while the session runs, and after it `wb` says once how many were refused and where they are named.
    A session that ends with 0, commits nothing and leaves nothing for `wb` to post is said on one line, `the <role> committed nothing`, and where the runner has `reach: []` it adds `and the session reached no network` (#398).
    A refusal does not change the exit status.
  - **How it ends.**
    The forwarder is the session's child, in the sandbox's own process namespace, and ends when the session ends.
    When bubblewrap has ended, `wb` stops the proxy before it takes the commits back: it takes no more connections, shuts each open one down, and removes the socket.
- **A terminal.**
  Where the kernel lets a program type into its terminal (`TIOCSTI`), a session could type into the person's shell after it ends.
  `wb` gives a session in a view no controlling terminal then.
  Where `/proc/sys/dev/tty/legacy_tiocsti` is `0`, as on Fedora, the kernel refuses it, and the session keeps its terminal.
- **What comes back.**
  When the session ends, `wb` takes each commit of the view, in order.
  A commit that touches a path outside `changes`, under `.watchbill/` or under `build_files` of `watchbill.yml`, a merge or a submodule is refused, with the paths named: nothing of it or after it is taken, and `wb` ends with 1.
  The commits before it are put on the branch the stamp names, with their messages and authors (#296), never on whatever branch is checked out.
  Where that branch is checked out, they go on by a fast-forward of the checkout, which moves the working tree too, as git would; where a local change to a path they change is in the way, nothing is taken, nothing is written, `wb` ends with 1 and names the paths (#299).
  Where it is not, only its ref is moved, by `git update-ref` with the value it had, and `wb` says so: the branch checked out, the index and the working tree are as they were.
  Where it is not there, it is made at the commit the view was made from; where it is there, its commit is that one or a descendant of it whose changes touch no path the commits change.
  The view's own branch has the stamp's branch's name, and the session commits on it.
  Where the branch was made, moved or deleted while the session ran, or is checked out in another worktree, nothing is taken, `wb` ends with 1, and the view is kept.
  No start asks for a checkout of the stamp's branch (#299): the view is made from that branch whatever is checked out, so the session runs in its tree.
  `--ignore-branch`, which passed a guard of a checkout on another branch before #299, is used wrongly (2).
  Just before it moves a branch, `wb` reads the branch checked out again, and moves nothing where it changed.
  A file entry of `changes` covers that path only, never a path under it; a folder covers the paths under it (#192).
  `wb` decides it from `HEAD` of the checkout, never from the view, and asks `HEAD` first: an entry that is a folder there is a folder, and one that is a file there is a file, also when it is written with a `/`.
  For an entry that is not there, the `/` at its end decides: with it a folder, without it a file, so a new folder is written `docs/`.
  A path with a part `.git` in any case, or one git refuses to check out (the forms NTFS and HFS+ read as `.git`, `.gitmodules` as a link), is refused like a path outside `changes`.
  Before a commit is put on the branch, `wb` refuses a commit with a tree that is not in the form git writes (a name twice, a mode git rewrites such as `100664`, entries not in git's order), and checks that what the commit it made changes is what the view's commit changed, path for path, mode and file; a commit that differs is refused, and none after it is taken.
  Work left uncommitted in the view is named and not taken.
  What the project's git ignores is not work left (#159): `wb` judges it by every `.gitignore` of the checkout's `HEAD` and the checkout's `.git/info/exclude`, read from the checkout and never from the view, so a session cannot widen them, and a `node_modules/` that the project ignores neither keeps the view nor is listed.
  The person's global ignore file is not read.
  Where more than 20 paths are left, `wb` says how many, the first 20, and that the whole list is in the file `back` of the session's folder ([The lines it leaves](#the-lines-it-leaves)).
  A path from the view, and a commit's subject, is said and written escaped (#167: control characters, line and paragraph separators, bidi controls and the backslash), so a file name cannot add a line or send escape codes to the terminal.
- **The push is the program's** (#151).
  A view has no remote, and the session holds no login to the code host: the prompts of the planner, the tester, the coder and the fixer say to commit and not to push or open a change, and no role's row of the rule table allows a push (the planner's since #202).
  When commits were taken onto the branch, `wb` says on standard error how to look at each commit taken, `git show --stat <commit>`.
  Then, after the tester, the coder or the fixer of a plan (also one with no plan's file), it pushes, as the person and outside the sandbox, where all of these hold: every commit of the view came back and nothing was left uncommitted, the session ended with 0, `--no-push` was not given, and `watchbill.yml` as `HEAD` has it has both `change_of_branch` and `draft_change` ([The patterns](#the-patterns)).
  - **What it pushes.**
    The stamp's branch alone, at the last commit taken back, to `origin`, never with force: `git push origin <commit>:refs/heads/<branch>`, which it says first.
    The person's own git settings and login push it.
    A push that git refuses (one that is not a fast-forward among them) ends `wb` with 1, with what git said, and no change is opened.
    The notes of the next bullet go after it.
  - **The notes of a session** (#237).
    Each commit taken back, at the end of a session and by `--take-back`, gets a note in `refs/notes/watchbill`, written with `git notes add` and no `-f`, of two lines: `stamp: <the commit of the session's stamp on the plan's ref>` and `role: <role>`.
    A session's commits are then found by git alone, in any clone that fetched the notes, with no tracker: `git notes --ref=refs/notes/watchbill show <commit>`, or `git log --show-notes=watchbill`.
    A note, not a trailer, as a squash merge erases a trailer; the notes stay on the commits of the plan's branch, and keep them findable while that branch is kept: a notes tree does not keep the commits it names reachable, so where the branch is deleted and git collects garbage, the commits and their notes name nothing.
    A session that commits nothing writes none, and that is an answer too.
    A session whose stamp is a comment, not a commit (a reviewer or a fixer of a change with no plan), has nothing to name and writes none, and a take-back that finds no stamp on the plan's ref with the text of the kept session's stamp writes none: each says so.
    `wb` says the notes first, then pushes the notes ref to `origin` as the person, never with force, `git push origin refs/notes/watchbill:refs/notes/watchbill`, only where it pushed the branch in the same start.
    Everywhere it holds the branch back (see below), with `--no-push` and for `--take-back`, it pushes none, and says that command beside the branch command, and that a `git fetch` of origin before the push replaces the notes.
    A push that is refused or fails, and a note that could not be written, end `wb` with 1; the commits taken back and the notes that were written stay.
    A refused push says how to keep the notes that are not at `origin`: keep them in `refs/notes/wb-kept`, fetch with `git fetch origin +refs/notes/watchbill:refs/notes/watchbill`, merge with `git notes merge -s union`, push, and delete `wb-kept`.
    The fetch line of the notes forces the ref, so any fetch replaces notes that are not at `origin`.
    **A note is not signed, and nothing is counted from one:** anyone who can push to `origin` can write any note, so nothing is counted from them, no round, stamp, plan, acceptance or session.
    The notes are an index for a person or a script; what counts of a session is its signed stamp on the plan's ref.
    Only `wb status --session` reads them (#239), to list the commits of a session, and says so.
  - **The change.**
    After a session of the coder that was pushed, `wb` runs `change_of_branch`.
    Where it prints no change, `wb` opens one as a draft by `draft_change`, with `{branch}` filled and the description on standard input, after it says the command and the description whole; then it reads `change_of_branch` again for the change's number.
    Where it prints one, or more than one, `wb` opens none.
    After the tester and the fixer it only pushes.
    A pattern that fails ends `wb` with 1.
  - **The description** is written by the coder's session to `{description}`, the file `/run/watchbill/description` in the sandbox: a new empty folder of `wb`'s own, `<state>/watchbill/out/<the view's name>/`, bound writable at `/run/watchbill`, outside the view's tree, so that it is never a commit.
    `wb` reads it when the session ends, as a plain file of 64 KiB at most, never through a link, and then removes the folder.
    A file that is missing or holds only white space gives a description that names the plan and says that the session wrote none.
    A file that is not a plain file, is larger, is not UTF-8, holds a control character (but a line break or a tab), a line separator or a bidirectional control, or holds `-` alone, opens no change: a limit, and `wb` ends with 1.
    The cap is well below the 128 KiB that Linux holds one word of a command to, as GitLab's `draft_change` passes the description to `glab` as one word; `-` alone would have `glab` open an editor.
    `--description` is taken by `wb start` only with `--prompt`, `--stamp` or `--parts`; otherwise it is used wrongly (2).
  - **Where `wb` does not push** it says why, then the commands that would, and runs none of them: `git push origin <branch>`, `git push origin refs/notes/watchbill:refs/notes/watchbill` for the notes of the commits taken back (#237; they go only where the branch does), and after a coder `draft_change` with `{branch}` filled, or that the line is not there.
    So it does after the planner, the reviewer, a reviewer or a fixer of a change with no plan, a session that did not end with 0, a commit refused, work left uncommitted, `--no-push`, a `watchbill.yml` without both lines, and `--take-back`, which is not the end of a session.
  - **Whose account.**
    The person's own login of `gh`, `glab` and git, outside the sandbox.
    The session never sees either: the variables `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `GH_CONFIG_DIR`, `GITLAB_TOKEN`, `GLAB_TOKEN`, `GITLAB_ACCESS_TOKEN`, `GLAB_CONFIG_DIR`, `OAUTH_TOKEN`, `GLAB_CLIENT_CERT_PASSWORD`, `CI_JOB_TOKEN`, `CI_REGISTRY_PASSWORD`, `CI_DEPENDENCY_PROXY_PASSWORD`, `CI_JOB_JWT`, `CI_JOB_JWT_V2`, `SSH_AUTH_SOCK`, `SSH_ASKPASS` and `DBUS_SESSION_BUS_ADDRESS` (the session bus leads to the keyring `gh` keeps its login in) are not handed in.
    They are named one by one, never by an ending such as `_TOKEN`, which would take the runner's own login of its model too.
    A runner's bind is refused with 1 before anything is posted where it holds or lies in `~/.config/gh`, `~/.config/glab-cli`, `~/.ssh`, `~/.git-credentials`, `~/.config/git/credentials`, `~/.netrc`, the same three of `gh`, `glab` and git below `XDG_CONFIG_HOME`, the folder `GH_CONFIG_DIR` or `GLAB_CONFIG_DIR` names, `keyring`, `gnupg`, `gcr` or `bus` below `XDG_RUNTIME_DIR`, or the folder of the socket `SSH_AUTH_SOCK` names, and where it is `XDG_RUNTIME_DIR` or a folder that holds it.
    A folder below `XDG_RUNTIME_DIR` that is none of those is let through.
    The network is not unshared, so an abstract Unix socket of the host is reachable from the sandbox; the address of the session bus is taken out for that reason too.
- **What is left.**
  The view is removed when all of it was taken back.
  It is kept, and named, when anything was refused or left uncommitted.
- **Taking a kept view back** (#223).
  `wb start <role> <plan> --take-back` takes back the newest kept view of that role and plan, and starts and posts nothing; the word is for the owner to settle.
  It is the end of a start that was cut off, and it goes through the same path as the end of a session (`view::take_back`): each commit in order, the same refusals, the same `back` lines, the same way onto the branch of the view's stamp, the view's objects read through a repository of `wb`'s own, and no hook, setting or attribute of the view run.
  It says first the view, the role and round of its stamp and each commit with its subject, as `wb view` and `wb status` read it, then takes it.
  The commits go onto the branch of the view's stamp, whichever branch is checked out (#296): its commit must be the one the view was made from or a descendant of it whose changes touch no path that a commit of the view changes; otherwise it ends with 1, naming the path, and takes nothing.
  The commits then go on top of it.
  Where it is not there, it is made at the commit the view was made from.
  Work left uncommitted is named and not taken, and the view is kept.
  A session that still runs, with its `wb` alive, is not taken back.
  Before it takes, it reads the header of every object the commits add, in `wb`'s own store where the take reads them, and counts the commits, each git run within 3 seconds, so a view that git would wait on (a FIFO for an object) ends with 1 within seconds and takes nothing.
  During the take each git run ends within 60 seconds and the whole take-back within 300 seconds.
  It says every commit it will take, or the first 200 and `and <k> more`, and takes exactly that many: if the count found at the take differs, it ends with 1 and takes nothing.
  Where the lines of the take-back cannot be written it ends with 1 and says that the commits are on the branch.
  Every git run in `wb`'s temporary store reads no setting of the system or of the person.
  What it did is appended to the file `back` of that start's folder, after a line `take-back`, and `wb status` reads what is left from the lines after the last one.
  It ends with 0 when all of the view was taken and removed, 1 when anything was refused or left, and 2 when it is given with any other option of `start`, or with no plan.
  A reviewer or a fixer started with `--change` and no plan has no view to take back this way.
- **A kept view is seen** (#222).
  A session whose commits were never taken back, because `wb` was ended before it or the commits were refused, leaves its view with the work in it.
  The next `wb start` of the same plan, from any role, ends with 1 before anything is posted and names each such view: its folder, the role and round of its stamp, each commit not taken as `<commit> <subject>`, and each path left uncommitted.
  It says how to take it back, `wb start <role> <plan> --take-back`, and that the folder can be removed.
  The refusal is a guard (`guard:`): `--ignore-kept` goes on, passes this check alone, and the stamp says `kept: ignored <n>`, after `local:`.
  `<n>` counts every view that the file `folder` of a start of the plan names, with work in it or not, so it can be more than the start without the flag would have named.
  A view of more than 200 commits is said as the first 200 and `and <k> more`, in `wb status` and in the refusal.
  `wb status <plan>` prints `kept: <role> round <n>, <k> commits not taken, <folder>` for each, or `kept: <role> round <n>, <k> paths left uncommitted, <folder>` where no commit is not taken (its commits were taken, or it made none), and `cut off: <role> round <n>, <folder>` for a session whose `outcome` still says `running` and whose `wb` is gone; `wb status` with no plan says on standard error how many views are kept on this machine.
  A stamp of the tester, the coder or the fixer puts a plan at its step only where a commit of its round came back (#300): a round whose start on this machine left a file `back` with no line `taken:` counts for no step, and `wb status <plan>` says `<role> round <n>: no commit came back`, with `; kept: <what it holds>, <folder>` where a view is kept for it.
  A round with no start on this machine, or with a start that left no `back`, counts by its stamp: `wb` writes no trailer on the commits it takes back, so another machine cannot tell a round from the branch.
  The review and the planner are not held to a commit.
  A view with no commit not taken and nothing left uncommitted is not named.
  `wb status <plan>` ends with `Left behind:` (#368), a line to each thing the plan leaves, as `<what>  (<how it is removed>)`: each view kept for it (the line of `wb view --kept`, `wb clean <folder>`), each branch of a line that is not current, here (`git branch -d`) and at `origin` as of the last fetch (`git push origin --delete`), the change open on it (`close it at the tracker`), for a plan that is done each branch of it that is still there, its refs (the plan's, its jobs' and their names, its signed tags, and `refs/notes/watchbill` where a note names a stamp of the plan; `kept on purpose`) and the folders of its sessions in the state folder (`rm -r`); `nothing` where nothing is left. It reads only: nothing is removed, fetched or written by `wb`; the change open on an old line is read with `change_of_branch`, as the list reads it, and the team's command may ask the tracker. Where it fails, or the next line cannot be worked out, the plan is listed under `Not read` and the status is 1.
  They read the state folder of this machine only, and the view as described next.
  They write nothing but that temporary repository.
- **How it is read.**
  Once the session has run, the `.git` of the view is the session's.
  `wb` never runs git with its settings, which would run outside the sandbox a command the session wrote there: it reads the view's objects through a repository of its own, and its `HEAD` from the files.
  The same holds for `wb start` and `wb status` when they look at a kept view: they read nothing in it without a bound, open nothing that is not a plain file, run no hook and use no setting of the view; every git run on a view ends after 3 seconds, and the view then counts as `not read`.
  The commits are read through the checkout's own repository with the view's objects as alternates, which writes nothing; only the paths left uncommitted need an index and the ignore rules, which are written as a temporary repository in `$TMPDIR` and removed after (a Ctrl-C, a termination or a kill of `wb status` can leave it).
  All the git runs on one view end within 20 seconds in all, besides the 3 seconds of each, and a time-out is said as one, naming the git command.
  The tests of `wb` set the 3 seconds and the 20 seconds by two variables, `WB_TEST_RUN_BOUND` and `WB_TEST_VIEW_DEADLINE`; only a build with debug assertions reads them, which the RPM's build does not, so no such value changes `wb` as installed.
  No config of the person is read by those runs, so no filter driver runs on the view's files.
  A session whose `outcome` says `running` with its `wb` alive is skipped, and its view is not read.
  `--ignore-kept` runs no git on any view: it counts the views the lines name.
  A reviewer or a fixer started with `--change` and no plan writes no `folder`, so its kept view is not seen: a limit of this piece.
- **A view of the whole tree** (#202).
  The planner, which reads the whole code by its role, and a role started with no plan's file (#116), also a reviewer or a fixer of a change with no plan, run in a view of every file of `HEAD`, made as any view is: a new repository with one commit, no history, no remote and no other object of the repository; a submodule is left out.
  The files are copied by git's own checkout from the view's index (one pack of the blobs of `HEAD`, streamed from the checkout into the view), never one `git show` for each.
  Before the session `wb` says `the view holds the whole tree of HEAD: <n> files, <bytes> bytes` on standard error.
  There is no limit: a large tree is a slow start.
  The checkout's `.git` is in no sandbox: a hook, a ref, a replace ref or a setting that a session writes in its `.git` is the view's, and `wb` never runs git with it.
  The stamp's `view:` is `none`, as there is no list to hash.
  - **The planner's view** is writable, but for `.watchbill/` other than `.watchbill/plans/`, which is read-only (#295, which reversed #202's read-only tree after a trial in which the planner could not list the tests it guards).
    A build, `needs` and the tests may write in it, a `Cargo.lock` or a `target/` among them; what they write stays in the view and goes with it, and a path left uncommitted beside its plan's file is neither said nor keeps the view.
    A write under `.watchbill/` but `.watchbill/plans/`, `.watchbill/watchbill.yml` among them, fails inside the sandbox.
    Only its plan's file, `.watchbill/plans/<plan>.yml`, comes back, as a plain file and by the same take-back as any view: a commit that changes any other path, another plan's file or a `Cargo.lock` too, is refused with 1, naming the path, and nothing of it or after it is taken.
    The planner commits it with `git add -f`, as `.watchbill/plans/` is in `.gitignore`.
    `wb` puts nothing on a branch: it takes the file of the last commit and writes it on the plan's ref as one commit `[file] <plan>`, signed with `start`, after the round's stamp, and pushes the ref with no force, as the stamp is pushed (#404).
    Its prompt says to push nothing, as those of the tester, the coder and the fixer do, and nothing is said for a person to push.
    A plan begun before, whose file is on its branch alone, has it read from the branch once by the next round and written on the ref, with a line that says so; `wb` removes nothing from the branch.
    Where the branch its view is made from is checked out, any local change in the checkout stops it before anything is posted: a file changed, staged or deleted, a file marked unchanged that is changed, and an untracked file that git does not ignore, each named.
    `--ignore-local` passes them all but a change to its plan's file, which is never passed, untracked and ignored too; the stamp then says `local: ignored <n>`.
    An ignored file elsewhere, such as a build folder, does not stop it.
    Its view holds the classed paths with the rest: the planner is not checked on the class, as it changes only its file, and classed code is still not worked on by any other role until #65 ([Classed code](#classed-code)).
  - **The view of a role with no plan's file** is writable, but for `.watchbill/`, which is read-only.
    What comes back is any commit that keeps out of `.watchbill/` and `build_files` and that git takes, by the same take-back as any view: a commit that does not is refused with 1, naming the path.
    It is checked for local changes over the whole tree, as the planner is, and `--ignore-local` passes every one: the stamp then says `local: ignored <n>`, and the session sees `HEAD`'s files.
    `wb` says before it starts that the view is `HEAD`'s.
  - **Nothing untracked is written over.**
    At every take-back, of any view, onto the branch checked out, a commit that adds a path the checkout holds and does not track, ignored or not, is refused with 1, naming the path: the fast-forward would write over it without a word.
    Such a path cannot be known before the start.
  - **Taking it back later** works as for any kept view, by the rule its session ran under: the stamp's `view:` says it, and where the plan's file on the plan's ref now gives another `view:`, nothing is taken, and `wb` says both.
    Then `wb start planner <plan> --take-back` takes back the planner's plan's file alone, onto the plan's ref, and a role whose plan has no file takes back by the rule above.
- **The stamp** has the line `view:`, after `time:`: the SHA-256 of the list of paths, one to a line, as the file `view` of the lines holds it, or `none` for a view of the whole tree.
  `wb prompt --stamp` gives the same line: it says what was handed out, as the model and the effort do.
  For a session in a view the line `level:` follows it (#209).

### Seeing a view first

`wb view` shows what a session of a role will see, before it starts, and says for one file whether it is in the view and why (#173).
A list that falls short is found before a session is spent on it.

```sh
wb view 54 coder              # the paths of the coder's view, and nothing else
wb view 54 coder --in         # what of the root the view holds, one level deep
wb view 54 coder --out src    # what of src/ the view leaves out, one level deep
wb view 54 src/brake.c        # in or out, for each role, and why
```

- **`wb view <plan> <role>`** prints the paths of the view of that role, one to a line: the list the start makes the view from, `changes` and then the role's `reads`.
  It prints nothing else: no level, no line `view:` and no local changes.
  It ends with 0.
- **`--in [<folder>]`** prints what of `HEAD` the view holds in the folder, one level deep: each file directly in it, written as its path from the root and not the name alone, and then `<count><tab><folder>/` for each folder below it, with the count of the files of the view under it.
  **`--out [<folder>]`** prints the same for what the view leaves out.
  With no folder it is the root.
  A folder is a path from the root, with or without a closing `/`.
  Both print names and counts only: why a file is in or out is `wb view <plan> <path>`.
  A folder that is not in `HEAD` ends with 1; a path that is a file, or a folder that starts with `/` or holds `..`, ends with 2, the file with the words to use `wb view <plan> <path>`.
  A file of the view that is not yet in `HEAD` is not counted.
  `--in` and `--out` together end with 2.
- **The level, `view:`, the model, the effort and the runner** are in the stamp: `wb prompt <role> <plan> --stamp` prints `level:` after `view:` (#209), for every role, as every session that `wb start` starts runs in a view (#202).
  The level is that of the repository as `--parts` of the planner gives it (the organisation's file, else the line `confidentiality:` of `watchbill.yml`); where `watchbill.yml` gives no level that holds (a level that is not on the organisation's list), it is the most restrictive level of the organisation's file, and `wb prompt` says why on standard error; it is written `not known` only where there is no organisation's file and no line `confidentiality:`, and then nothing is said.
  `--stamp` takes `--runner` as `wb start` does.
  The local changes are named by the start, which refuses on them (#172).
- **`wb view <plan> <path>`** takes a path from the root of the repository, as the plan's file writes it.
  A word that is a role is the role: a folder named `build` is written `./build`.
  It prints one line for each role with a view, the tester, the coder, the reviewer and the fixer: `build: in: reads.build, line 9 of .watchbill/plans/54.yml: include`, with the list and the line of the plan's file that hold the path and the entry as written; or `review: out: <why>`.
  The reasons are, in this order: under `.watchbill/`; a path git does not take (#192); listed, and not in `HEAD`, with the list and the line (a session may make a path of `changes`); a submodule; ignored by the checkout, with the rule, and not in `HEAD`; not in `HEAD`; under `build_files` and not listed; not listed.
  A folder that is not listed, and holds paths that are, is out, and they are named.
  It ends with 0 when the path is in the view of at least one role, and with 1 when in none.
- **Ignored** is asked of git in the checkout: the `.gitignore` files of the working tree and `.git/info/exclude`.
  The person's global file is not read.
- **No list of paths.**
  A plan with no file, or one not accepted or not committed, ends with 1: with no file, `wb view` says that the role would run in a view of every file of `HEAD`, with `.watchbill/` read-only; otherwise it gives the reason `wb prompt` gives.
  `wb view <plan> planner` ends with 1, saying that the planner runs in a view of every file of `HEAD`, writable, with `.watchbill/` read-only but for `.watchbill/plans/`.
- **It only reads.**
  It makes no view, runs no pattern of `watchbill.yml`, posts nothing, writes nothing, not in the state folder either, and asks nothing of the network.
  `watchbill.yml` is read as `HEAD` has it (#186): where the working tree's file differs, `wb view` says so in one line on standard error and goes on with the file of `HEAD` (#254); a file missing from the working tree but in `HEAD` counts as differing; where it is not in `HEAD`, it ends with 2.
  A word that is not known, or a path that starts with `/`, holds `..` or names the root, ends with 2.

- **`wb view --kept [<plan>]`** lists the views kept on this machine for this repository (#176), or for one plan (#368), one to a line, and takes no other word but a plan and `-v`.
  A kept view is the folder a session left, with work in it that was not taken back, or with nothing left.
  For each view whose session does not run it prints `<folder> <role> round <n> plan <plan> <k> commits not taken <m> paths uncommitted`, or `<folder> <role> round <n> plan <plan> not read` where git could not read the view within its bound, and nothing else, so that a script can read it.
  The words are fixed.
  **`-v`** (`--verbose`, as `git branch -v`) adds below each line, indented: `why:` it was kept (read from the `back` of its session: a commit refused, commits not taken, paths left uncommitted, a take-back that failed, a session cut off, or that nothing is left in it), `commit <short> <subject>` for each commit not taken back (the first 200, then `and <k> more`), `uncommitted <path>` for each path left, and `not read: <why>`.
  It reads only the state folder of this machine and the objects of a view, and writes nothing.
  The files that a commit changes are the commit's own: they are not listed.
  A view of another repository on the same machine is not listed.

### Seeing the history of a plan

`wb log <plan>` prints what was done to a plan, as `git log` prints a branch (#177): one entry for each commit of its ref that counts, oldest first.
A stamp says its role, round, model, effort, revision and time, and who signed it; where this machine holds the lines of its start, how the session ended, else that it is not known here.
The commits that a note names for a stamp are listed and said to be notes: a note is not signed, so they count for nothing and are no entry.
The questions and the answers are entries that say which, and a `needs_person` commit is an entry with its role and its reason, cut as `wb status` cuts it; a commit that a note names and that does not descend from the stamp's base is marked `Not from Base`; the end of a session names its session, branch and head, a checkout names its session, and an entry written after a session that a checkout went back to says so; a `[revert]` marker says what it took back, and the stamp it took back stays in the log and says so.
A commit that does not count is no entry and is said on standard error, and a ref that is not as `wb` writes it prints nothing, as `wb status` says it.
`--oneline` gives one line to each entry.
It reads git alone and writes nothing, and ends with 0 when the history is printed, 1 when the plan has none, a commit did not count or git could not be read, and 2 when it was used wrongly or the repository is not set up.
It ends with 1 for one commit that does not count although it prints the others, as it says the history does not hold whole; `wb status` lists such a commit and does not judge the ref.

```
wb log 54             # every step of plan 54, oldest first
wb log 54 --oneline   # one line to each step
```

### Taking away what is done

`wb clean` is a new command (#176): none of the others takes away what `wb` left on the machine.
`wb status` and `wb view --kept` show it; `wb start <role> <plan> --take-back` takes one role's work back and removes only that view; `wb checkout` moves a plan back to a session.
In the trial of 0.0.9 every view was kept, and a person removed them by hand with `rm -rf`.

```
wb clean -n               # Would remove <folder> ... / Keeping <folder>: <what is left>
wb clean                  # Removing <folder> ..., then removes
wb clean <view>           # removes that view with its work
```

- **What it removes without being told:** a view of this repository whose session ended, that git could read, and that holds no commit not taken back and no path left uncommitted.
  A commit that a take-back took (`took:` in the `back` of its session, #277) is taken.
  The choice is one function (`kept::removable`), so that a later piece can widen it: a plan whose change is merged is done (#282).
- **What "work left" is:** the first-parent commits from the commit the view was made with to its `HEAD`, and the paths that are not committed, as `wb status` reads them (#222, #277).
  A commit on another branch of the view, a stash, or a commit that the session reset away is not seen, and the view is removed with it.
  The session's `wb` is known to be alive by its process ID and its start time, which is read on this machine: a view of a `wb` that runs on another host that shares the state folder, or under another name than `wb`, reads as cut off.
  The state folder is per machine and per person (`XDG_STATE_HOME`).
- **What it says first:** on standard output, `Removing <folder>` for each view it will remove and `Keeping <folder>: <what is left>` for each view it keeps, all of them before the first removal.
  The words are those of `git clean`.
  `--dry-run` (`-n`) says `Would remove` and removes nothing.
- **A view with work left** is kept unless it is named: `wb clean <view>`, with the name of its folder or its whole path as `wb view --kept` prints it, removes it with its work, and says first each commit (its short name and subject) and each path it loses, 20 of each at most and then `and <k> more commits` or `and <k> more paths`.
  Naming it is the waiver; there is no `--force`.
  Only a view of the listing is taken: a path elsewhere, `..` or a link is refused.
- **Never removed:** a view that git could not read (a FIFO for an object, a view that is not as `wb` made it), and a view whose session runs, named or not.
  A view whose session was cut off is kept unless it is named.
  `wb clean` never removes the checkout, a branch or the lines of a session, and it removes only a folder directly below the folder of the views.
- **A plan that is done** (#282): a view that was read, whose session ended and whose commits are all in the default branch, with no path uncommitted, is removed where its plan is done ([A plan is done](#a-plan-is-done)).
  A commit of a view is in the default branch only where that very commit was merged: a take-back makes new commits, and those it took are not counted as left.
  A done plan's view with a commit that the default branch lacks is kept and named.
- **Not built here:** the worktrees of sessions out of sight (#140) are not built yet, so `wb clean` handles kept views only.
- **A session that is starting:** `wb start` writes `outcome: running`, with its process ID and start time, before it writes the file `folder` and before it posts the stamp, so a view is never without the mark of a `wb` that is alive, and a view named to `wb clean` while its session starts is not removed.
- **The exit status:** 0 it is done or there is nothing to remove; 1 a named view is not removed (not a view of this repository, not read, its session runs, or it could not be removed), written as `wb clean: limit: …`; 2 it was used wrongly or this folder is not in a git repository.

### A runner's hooks

A runner may run programs of its own on its events: Claude Code's hooks, which a team may use to keep a recorder of what each session does.
In a view, a hook runs inside the sandbox (#160).
It finds only what the sandbox holds: the system's folders, the view, and the runner's `binds`.

- **Its program, and what it reads**, go in the runner's `binds`, read-only: the program, the interpreter it runs if that is not under `/usr`, and the files it reads.
- **What it writes** (a recorder's inbox) goes in `binds` as `{writable: <path>}`.
  The session can write there too, as it runs as the same person: what is there is the session's claim, not evidence.
  A recorder that must be trusted reads what it is handed as such.
- **A program in the checkout cannot be bound**, since a bind that holds or lies in the checkout is refused.
  A hook whose program is a file of the repository runs only where the view holds that file.
  Otherwise, its program is installed outside the checkout and bound there.
- **A bind for a hook is a bind of the runner**, and passes every check a bind passes: not in or over the checkout, the folder of the organisation's file or the state folder, and no login of the code host (#151).
- **A hook does not reach out over the network** to a service on the machine: an open port would be a way out of the sandbox for the session.

Before a session in a view starts on a runner whose program is `claude`, `wb start <role>` reads Claude Code's settings: the person's `~/.claude/settings.json`, and the project's `.claude/settings.json` and `.claude/settings.local.json` as `HEAD` has them.
Each is read only as a plain file of 1 MiB or less, by the one loader of `wb`: the file itself is never read through a link, and `~/.claude` must be a plain folder too (one that is a link is named, and not followed).
A file of `HEAD` is read as a plain blob of 1 MiB or less; the working tree is never read.
After the stamp is posted, and before it says that the session starts, it says on standard error, for each hook command whose program the sandbox does not hold, the file, the events, the command and why:

```
wb start coder: the hook `recorder hook` of ~/.claude/settings.json (PreToolUse, Stop) will fail in the view: /home/ada/.local/bin/recorder lies outside what the sandbox holds
wb start coder: the session starts all the same. A hook's program and what it reads go in `binds` of the runner 'claude-code' in the organisation's file /etc/watchbill/organisation.yml, read-only (see the README, A runner's hooks)
```

- **The program** is the first word of the command, as the shell takes it, and nothing after it: a program after a pipe, or a script handed to an interpreter, is not looked at.
  It is held where it is a builtin of the shell that runs no program; where it has no `/` and the first folder of `PATH` that the sandbox holds it in holds it as an executable file; or where it is a path (absolute, `~/…`, `$CLAUDE_PROJECT_DIR/…`, or from the checkout) that lies, as written and as resolved, under `/usr`, `/bin`, `/sbin`, `/lib*`, `/etc` or a bind and is an executable file there, or lies in the checkout and the view holds it.
  A bind that is a link holds what it leads to, as bubblewrap binds it; a link below a bind is followed in the sandbox, so what it leads to must be held at its own path.
  The folder of the organisation's file, which the sandbox covers, is not held, though it lies in `/etc`.
  A first word that `wb` cannot tell (another variable, a substitution, an assignment, a glob, `exec`, `eval`, a group, or a word over 4096 bytes) is named as such.
- **A file it does not read** (a link, a FIFO, over 1 MiB, or refused by the loader: a key twice, a tab, a `\u` pair for a character beyond U+FFFF) is named, and its hooks are not looked at.
  A file the runner does not read in the view (`~/.claude/settings.json` that no bind holds, a project's file that the view does not hold) is named with the count of its hooks, none of which runs.
  A project's file of the working tree that `HEAD` does not have, or that differs from `HEAD` in its kind, size or mode (a `.claude/settings.local.json` that git ignores, most often), is named once: the view does not hold it, and none of its hooks runs there.
  It is looked at, never read.
  A file that is not there says nothing.
- **It is said, not refused**: the session starts all the same, and the exit status is the session's.
  Each command is said once for each file, with its events in the order of the file, 20 commands at most and then a count.
  Every part that comes from a file (a path, an event, a command, the loader's words) is said escaped, so that a line stays one line.
  The settings are looked at before the signals are held, so Ctrl-C ends a slow look.
  Nothing is written.
- **Only Claude Code's settings** are read, and only those files.
  Another runner's settings, `CLAUDE_CONFIG_DIR`, managed settings and a plugin's hooks are not looked at.

### What still leaks

A view keeps the rest of the code and the history away from a session.
It does not keep everything:

- **What goes to an endpoint of `reach` is not looked at.**
  The proxy lets the session through to its runner's endpoints and passes the bytes unread: the session can send them anything.
  An endpoint on this machine, a local model server among them, is reached in full, and `wb` cannot tell whether it has a login.
- **Every file of the lists goes to the model**, as the session reads it.
  The level of the repository still decides which runner may have them.
  A view decides how much is seen, not where it is sent.
- **A test that passes or fails tells one bit** about code the session cannot read, at each try.
  A session that runs the tests many times learns more.
- **The runner's own settings and login are inside the view**, as its `binds`.
  What the runner keeps there, the session can read.
- **Nothing stops a person** from pasting code into another tool.
- **Other tools in the same editor**, or on the same machine, read what they are let read: an assistant's chat, its agent mode, a code search.
  `wb` controls only what it starts and what it sends, and its extension's chat (`@wb`) only what `wb` lets it.
  Keeping classed code from the other tools is the organisation's, with their own settings.
- **A stamp is a comment.**
  Anyone who can comment on the issue can write one, until `wb` reads who wrote an answer and takes only those who may answer (#484).
- **A session started by hand**, outside `wb`, runs as the person, with a shell, and writes the checkout itself: it can change and commit `.watchbill/watchbill.yml`, move a ref or write a hook (`.git/hooks/` runs when `wb accept` commits).
  Every session that `wb start` starts runs in a box (#202): none has the checkout's `.git`, the planner can write nothing under `.watchbill/` but `.watchbill/plans/` and gets back its plan's file alone, and a role with no plan's file cannot write `.watchbill/`, and gets back nothing under it or under `build_files`.
  `wb` runs the patterns of the file as the person, so it runs them only while the file is as `HEAD` has it ([The patterns](#the-patterns)).
  That stops an uncommitted change only: a commit in the checkout lifts it, so a person reads `git log -p -- .watchbill/watchbill.yml` before the next command.
  What a person commits there is run.
- **The project's text** is held as `HEAD` has it, as `watchbill.yml` is.
  That stops an edit nobody committed, so that a stamp's `part:` hashes are files of a commit.
  A commit lifts it, and what a person commits there goes into the prompts.
  A session that `wb start` starts cannot commit under `.watchbill/` (#202); a session started by hand can.

## Starting a session

`wb start <role>` starts a session of a role in the person's terminal (#84).
One command checks what `wb prompt` checks, posts the stamp, and starts the session with the model and the effort of the stamp.
A person writes no stamp, no shell and no model name.

```sh
wb start planner 54
wb start tester 54
wb start coder 54
wb start reviewer 54
wb start fixer 54
wb start reviewer --change 174        # a change with no plan
```

Each takes the words `wb prompt` takes for its role, `--runner <name>`, `--prompt`, `--ignore-local`, `--ignore-kept` and `--no-push` ([The view](#the-view)); `wb start <role> <plan> --take-back` takes a kept view back and takes no other option.

`wb start <role> <plan> -n` (`--dry-run`; `<plan>` is `--change <change>` for a reviewer or a fixer of a change with no plan) says every reason the start is refused, in one run, and writes nothing.
Each check is made in the order of a start, and none ends the run.
A reason is a line on standard output, `blocked: limit: <why>` or `blocked: guard: <why>`; a guard names the flag that passes it, a limit none, and a guard that a flag given passes is not said.
A check that asks the network, as the CI of a reviewer by `change_checks`, is not made, and is said as `not checked: <why>`.
Where nothing blocks, the first line is `would start <role> on <plan>`, then `runner: <name>`, a line `resource: <name>` for each resource the session would take, in the order of their names (#388), and `view: <hash>`, and it ends with 0; where something blocks, it ends with 1.
It makes no view, no line of a start, no stamp, no post and no branch, and it does not read the planner's issue.
A pattern of `watchbill.yml` is never run: where a start would run one to work out the change or the round, or to bring in the issue's text and the comments, the pattern being there is checked, and the run is said as `not checked`; a pattern that is not there is a limit, as in a start.
The making of the view and the proxy of a runner with `reach` write, and are not made; the binds, the sandbox and the program of `wb` are checked.
With `--prompt`, `--stamp`, `--parts`, `--show-origin`, `--take-back`, `--list` or `-v` it is used wrongly (2).
`wb status <plan>` hints at it under a plan that is stale, or written and not accepted.
Run it anywhere inside the repository.

The role is a word after `start`, never a command of its own.
The old form, `wb coder 54`, ends with 2 and says the new one with the same words: `use: wb start coder 54`.
A word after `start` that is no role of the revision ends with 2 and names the roles.
A role named as it was until 0.13.0, `build`, `review` or `fix`, ends with 2 and says its new name, `coder`, `reviewer` or `fixer`, in `wb start` and `wb prompt` (#406).

### What it checks

In this order.
The first fault ends it, before anything is posted or started:

1.
   Everything `wb prompt` checks for the same words.
   The message is the same, after the command's name (`wb start coder:` where `wb prompt` says `wb prompt:`), and so is the status.
2.
   The rule table: the fixer follows the reviewer.
   A fixer with no reviewer stamp before it is refused with 1, also when `--round` is given, and also when the stamps cannot be read.
   The number of review rounds is not checked: a person who starts one more review has decided to.
   That limit is held where roles are handed on without a person (#88).
3.
   The class: no classed code is worked on by a session started here until a session sees only its files (#65).
   See [Classed code](#classed-code).
4.
   The runner has `start`; otherwise 1, saying to use `--prompt`.
   Each resource the session takes is one the organisation's file names (#388): those of the runner's `uses`, of the role's `resources` in `watchbill.yml` (a map from a role to its list, as `resources: {tester: [gpu-0]}`) and of the plan's `resources`, together, each once.
   Otherwise 1 (`limit:`), naming the resource and where it is written.
   A name written twice in the role's `resources`, or not in the form of a name, is refused with 1, naming the place.
   No word of `start` is 128 KiB or more once filled: Linux hands a program no longer word.
   Otherwise 1, saying to use `--prompt`.
   A program that `start` names by its path is there, as a session in a sandbox that cannot find it is said only on the terminal (#202); otherwise 1, naming it.
5.
   Standard input and standard output are a terminal.
   Otherwise 1, naming #65: no session is started out of a person's sight before the sandbox.
6.
   No local change to a file of the view, for a session of a plan with an accepted file, and none in the whole checkout for the planner and a role with no plan's file ([The view](#the-view)).
   Otherwise 1, naming the files.
7.
   The view, for every session (#202): no bind of the runner holds or lies in the checkout, the folder of the organisation's file or the state folder; there is a state folder; bubblewrap is at `/usr/bin/bwrap` and can make a sandbox; the plan's branch, or the default branch before it is there, names a commit; the view is made; and a program that `start` names by its path lies, as written and as resolved, under what the sandbox holds: `/usr`, `/bin`, `/sbin`, `/lib*`, `/etc` and the runner's `binds` (#202).
   Otherwise 1, saying why.
   Where unprivileged user namespaces are off, bubblewrap cannot make a sandbox, and its own words are said.

Then `watchbill.yml` must have `issue_comment`, or `change_comment` for a change with no plan.
Without it the command is refused with 1, and nothing is posted.

### The runner

The runner is `--runner <name>`, or else the `default` of the organisation's file ([Confidentiality](#confidentiality)).
With neither, the command is refused with 2 and the usage.
The runner must be one of the file, and have `start`.

### The round and the change

They are worked out, never asked.
`--round` and `--change` are still taken, and win.

- **The stamps** of a plan are the commits on its ref that count (#236): no comment is read for them, and a `[stamp]` comment changes no round.
  For a reviewer or a fixer with no plan, they are the lines `[stamp] <role> round <n>` that `change_comments` prints, on the change.
- **The round** of the planner, the tester, the coder and the reviewer is one more than the stamps of that role.
  The fixer takes the number of reviewer stamps: it answers the last review.
- **The change** of a reviewer or a fixer of a plan is the one open change from its branch, as `change_of_branch` prints it.
  None, or more than one, is refused with 1, naming what was found and `--change`.
- **What was worked out is said** on standard error, before the checks: `wb start reviewer: round 2 (1 reviewer stamp on plan 41)`, and for a reviewer or a fixer of a plan the change, once, on a line of its own: `wb start reviewer: plan 41, change 174 (from the branch plan-41)`, or `(given)` where `--change` gave it.
  A reviewer or a fixer with no plan says `wb start reviewer: change 174`.
  `wb prompt` says the line only for a change it worked out, and prints the prompt alone on standard output.
- `wb start <role>` always needs the round, for the stamp's first line.
  For a plan the round is worked out from its ref, with no pattern.
  For a change with no plan, with no `--round` and no `change_comments`, it is refused with 1.
  A `--round` given is a whole number from 1, or the command was used wrongly (2).

`wb prompt` works out the same, by the same function, where the role's text holds `{round}` or `{change}` and the patterns are there.

### The stamp and the session

- **The stamp of an issue** (#236) is written as a commit on its ref and pushed to `origin` before the session, as [The stamp on the plan's ref](#the-stamp-on-the-plans-ref) says; where `watchbill.yml` has `issue_comment`, its copy is then posted as below, and where it has none, no copy is posted and the session starts.
- **The stamp.**
  `wb` says on standard error what it will post.
  It then runs `issue_comment` with `{issue}` filled and the stamp on standard input: the line `[stamp] <role> round <n>`, then the lines `wb prompt --stamp` prints, with `runner:` the runner it starts and `ran:` its `model` line (#336), and before the parts the line `reach:`, the endpoints the session reaches split by a space, or `reach: none` (#195).
  Straight after it, where the session takes any resource, the line `resources:` names each, split by a space, in the order of their names, local and shared, by their names in the organisation's file (#388); where it takes none, there is no line.
  A reviewer or a fixer with no plan posts it by `change_comment`, with `{change}` filled.
  What the command prints goes to standard error.
  When it ends with anything but 0, nothing is started, and `wb` ends with 1.
- **What ran** (#336).
  Every stamp has the line `ran:` after `model:`: the `model` line of its runner in the organisation's file, or `ran: unknown` where `wb prompt --stamp` is given no runner, or one the file does not name.
  A `model` line with a control character or a line break is refused.
  Where `ran:` differs from `model:`, `wb start` says so in one line before the session.
  `wb status <plan>` shows it beside each stamp that counts, and `wb status --session` with the stamp's lines.
- **The session.**
  `wb` runs the runner's `start`, its words filled: `{model}` and `{effort}` are those of the stamp, and `{prompt}` is the whole prompt as one word.
  Nothing goes through a shell.
  It runs at the root of the checkout, in the foreground, in the person's terminal, in its view, in bubblewrap (#202): of the paths of its plan's file, or of every file of `HEAD`, which `wb` says first.
  Ctrl-C, Ctrl-\ and a hangup (a closed terminal) go to the session, and `wb` waits for it.
  In a view Ctrl-C and Ctrl-\ reach the session inside bubblewrap, as they would outside it, also where the session has no controlling terminal (bubblewrap's `--new-session`, used where `dev.tty.legacy_tiocsti` is not 0, as on the kernel of Enterprise Linux 9) (#271).
  A termination (`kill` of `wb`) is sent on to the session, and `wb` waits for it too: what the session committed is taken back after any end of it, and a further termination or hangup while `wb` takes it back does not end `wb` before `back` and `outcome` are written.
  In a view a termination reaches the session inside bubblewrap, so it can end as it would with no view: bubblewrap is started with the interrupt, the quit, the hangup and the termination ignored, the session with them as `wb` found them, and `wb` sends the termination on to the session that bubblewrap names (#257).
  Where the session there has no controlling terminal, `wb` sends an interrupt, a quit and a hangup on to it too, as the terminal cannot (#271); where it has one, it gets them from the terminal, once.
  What `wb` sends on reaches the session's own process, the runner that `start` names: a runner that is a wrapper gets the signal in its own process, and its children only as it passes them on. bubblewrap gives a session ended by a signal as the status 128 plus the signal's number, and `outcome` names the signal for it, also where a session in a view ends with such a status by itself.
  Should `wb` not find the session within 2 seconds, a termination goes to bubblewrap, which ignores it, so it does not reach the session.
  Where the session there has no controlling terminal, a hangup does not reach it either, and an interrupt or a quit (Ctrl-C, Ctrl-\) ends bubblewrap and the session with it, as nothing else would reach the session; where it has one, it gets those from the terminal, and bubblewrap is not killed under it.
  `wb` says so in one line on standard error.
  In a view the runner's words are run through `env`: a first word that holds `=` is read by `env` as a variable, not as the program.
  Where `/usr/bin/env` is not there, bubblewrap is started as before #257, and an interrupt, a quit, a hangup or a termination that reaches it ends it and the session.
  A termination sent to the whole group reaches the session twice, once direct and once from `wb`.
  A hangup that does not come from the terminal does nothing while the session runs, except in a view whose session has no controlling terminal.
  After the session, a write to a terminal that is gone is no error; what `wb` says goes to the session's folder (`back`, `outcome`).
  A `kill -9` cannot be caught; a `kill -9` of `wb` always ends bubblewrap and the session in it (`--die-with-parent`).
  `wb` ends with 0 when the session ends with 0, and with 1 otherwise.
- **The planner's issue** (#295).
  The planner's session has no login to the tracker, and needs none: before the stamp is posted, `wb` runs `issue_text`, with `{issue}` filled, and `issue_comment_bodies`, as the person, outside the sandbox, each read through the cap of a text file (1 MiB).
  What `issue_text` printed, the issue's text alone, goes into the view whole and byte for byte as `.watchbill/issue/<plan>.md`: nothing is ever cut from it; the comments whose first line is `[questions] <plan>` or `[answers] <plan>`, or a form of 0.0.8, go whole, in order, into `.watchbill/issue/<plan>.questions`.
  For a plan whose ref holds a stamp, a commit of `wb plan` or a questions commit (#238, #333) it holds instead the commits of questions and answers of the ref that count and that no marker took back, in the form of their copy (none before the first questions commit), and `issue_comment_bodies` is not run: see "Questions and answers on the ref (#238)" under [Where each plan stands](#where-each-plan-stands).
  No stamp and no other comment is brought in.
  Both are read-only in the sandbox and never taken back.
  The stamp holds the SHA-256 of the first, `issue_text: <sha256>`, before its parts, and the planner writes the same under `from`.
  Where a line is not in `watchbill.yml`, a pattern fails, prints more than 1 MiB, or `HEAD` holds `.watchbill/issue`, the start ends with 1, as a limit naming it, and nothing is posted or started.
  Without `issue_text` the start is refused, naming the line, which `wb upgrade` adds.
  The ref of a plan holds the plan's commits before any stamp, and a commit of `wb plan` counts as the ref as a stamp does (#333): the first round of the planner of a plan is read from the ref, so without `issue_comment_bodies` it is not refused, and it brings in no question, whatever a comment of the tracker says.
  Where a plan has no stamp on its ref yet (begun before, or just taken in), `wb start` reads the tracker as it brings the files in (the planner of a plan runs `issue_comment_bodies` once, where it is set, for the notice alone: nothing of what it prints is brought in or counted, and `wb plan add` of 0.12.0 read no tracker), and says on standard error, before the first stamp is written, each question still open there, in any role, and each answer there that waits for a role, that from this start on the tracker is not read for the plan, that the questions are asked again by the next round of their role and are answered with `wb answer`.
  It is a notice, never a refusal; with nothing open and nothing waiting it says nothing.
  `issue_text` is a pattern of its own because no rule can tell the end of an issue's text from the lines a tracker prints around a comment (the second look at #297): `issue_address`, which prints the comments too, is not read for it.
- **The planner's questions** (#295).
  The planner posts nothing: it writes each question in full in the plan's file, under `questions`.
  After the session, where a commit of its view was taken back, `wb` reads what is asked already from the plan's ref, and writes the questions of the file that are not there yet as one questions commit on the ref after the stamp (#238: signed with the role `start`, pushed with no force), then posts the same text as a copy in one comment by `issue_comment` where it is set up, as the person, outside the sandbox, after it says the comment on standard error.
  Where the commit cannot be written or pushed, the questions are said whole on standard error, with what to do, and the start ends with 1; a message over 48 KiB is not written.
  The tracker is not read for them (#333): a plan whose ref holds a stamp is read from the ref alone, and the notice of what the tracker held is made by the start that writes its first stamp, not by this one.
  It reads the plan's file from the last commit it took back, not from the working tree.
  A question that holds a control character (but a line break or a tab), a line separator or a bidirectional control is posted by no one: `wb` names it escaped, as a limit, and ends with 1.
  The comment: `[questions] <plan> q1 q2`, then for each question its line `q<n>: <what is unclear>` and the rest under `<details>`, as the file has it.
  A file with no new question posts nothing.
  Where they cannot be posted, `wb` says so as a limit and ends with 1; the commit taken stays on the branch.
- **The next step after a planner round** (#299).
  Where the round's file came back onto the plan's ref, at the end of the session or by `--take-back`, and the start ends with 0, `wb start` says the next step as a hint in git's form, on standard error, and names no checkout: `(use "wb answer <plan>..." to answer them, then "wb start planner <plan>" to plan again)` where the file holds questions, `(use "wb accept <plan>..." to accept the plan)` where it holds none.
  A take-back writes no questions commit yet (#606), so after one whose file holds questions no hint is given.
  `status_hints: false` in `watchbill.yml` turns it off, as it turns off the hints of `wb status`, and so does `-q`.
- **What every other role reads and writes** (#153).
  The tester, the coder, the reviewer and the fixer have no login either, and need none: their prompts name no program of the tracker.
  Before the stamp is posted, `wb` runs, as the person and outside the sandbox, each through the cap of a text file (1 MiB): `issue_text` and `issue_comment_bodies` of the issue, and for the reviewer and the fixer `change_text` and `change_comment_bodies` of the change.
  It writes what they print into a new folder of its own, which the sandbox holds read-only at `/run/watchbill/in`, `{brought}`, outside the view's tree: `issue.text`, the issue's text, whole; `questions`, the comments whose first line is a question or an answer of that role (`[questions] <plan>.<role>`, `[answers] <plan>.<role>`, or a form of 0.0.8), whole and in order, and no stamp or other comment (for a plan whose ref holds a stamp, a commit of `wb plan` or a questions commit, #238, #333, the commits of the ref of that role that count and that no marker took back, in the form of their copy, and `issue_comment_bodies` is not run for an issue); and for the reviewer and the fixer `change.text`, the change's description, whole; `change.comments`, the comments of the change whose first line is `[reviewer] <on> round` or `[fixer] <on> round`, or `[review]` and `[fix]` as `wb` wrote them until 0.13.0; and `change.diff`, the diff of the branch against its merge base with the default branch, of the paths of `changes` and the role's `reads` only (of every path where there is no plan's file, and of none where that list is empty), with `--submodule=short`, `--no-ext-diff` and `--no-textconv` whatever the person's git config.
  Its first line is `wb`'s own: the ref and the commit the diff ends at, and its base, as the checkout holds them; nothing is fetched, so a branch behind the server's shows there.
  Where the plan is none, there is no `issue.text`, and `questions` comes from the change.
  For a plan of `wb plan` (#605), `issue.text` is the text the planner had, and no `issue_text` is run with the plan's name; a dry run says it brings in the plan's own text.
  A line missing, a pattern that fails, more than 1 MiB, or a diff that cannot be had ends the start with 1, as a limit naming it, before anything is posted.
  Without `change_text`, the reviewer and the fixer are refused, naming the line, which `wb upgrade` adds.
- **What `wb` posts for a session** (#153).
  A session posts nothing.
  It writes in `/run/watchbill/`, beside `{description}`: `{questions}`, each question in full, from a line `q<n>: <what is unclear>`; `{change_comment}`, the reviewer's findings or the fixer's answers; and `{needs_person}`, what only a person can settle.
  After the commits are taken back and after the push, `wb` reads each as it reads the description (a plain file of 64 KiB at most, never through a link, UTF-8, with no control character but a line break or a tab, no line separator and no bidirectional control) and says on standard error what it will post, then posts it, as the person, outside the sandbox.
  The questions of the tester, the coder, the reviewer and the fixer that the plan's ref does not hold yet (for a change with no plan, that `change_comments` does not show yet) are written as one questions commit on the ref after the stamp, for a plan (#238), and the same text goes in one comment `[questions] <plan>.<role> q1 q2`, each question's line and the rest under `<details>`, as its copy by `issue_comment` where it is set up (by `change_comment` where the plan is none, and then only as a comment).
  Where the commit cannot be written or pushed, or the message is over 48 KiB, the questions are said whole on standard error, with what to do, and the start ends with 1.
  The reviewer's findings and the fixer's answers go on the change by `change_comment`, under the line `[reviewer] <on> round <n> f1 f2 …`, which names each finding, or `[fixer] <on> round <n>` (until 0.13.0 `[review]` and `[fix]`, which are still read); only where the session ended with 0, and for the fixer, where a commit of the session came back, only where its branch was pushed (a fixer that commits nothing answers with reasons, and they are posted): otherwise `wb` says why, and the text, for a person to post.
  What only a person can settle goes on the issue (the change where the plan is none) under the line `[needs_person] <plan>.<role>` (`[needs_person] <plan>` for the planner), whatever the session ended with, unless the file holds only `none`, in any case, with or without backticks and a final full stop.
  The first line of each comment is `wb`'s own, never the session's.
  A file that cannot be read, or that holds such a character, is posted by no one: `wb` says why as a limit, never what it holds, and ends with 1.
- **Findings and fixups** (#406).
  The reviewer writes each finding at the start of a line, `<n>. must` or `<n>. note` (in round 2 also `<n>. open` for a finding still open), with any more of it on lines indented under it; a finding ends at the next numbered line of any kind (`1. fixed` too), at a heading, or at a line that is not indented, so nothing after it is part of it.
  Its name is `<plan>.review.f<n>`, the change in place of the plan where there is none.
  The fixer answers every finding of its round, a `note` too: by a fixup, a commit whose subject is `fixup: <plan>.review.f<n>` and nothing else, and that changes a file; or by a reason, a line `<plan>.review.f<n>: reason: <words>` of its answers.
  After the fixer's session, before any of its commits comes back onto the branch, `wb` checks them in code, against the findings of that round as it brought them to the fixer: every commit is a fixup of a finding of the round; every finding has a fixup or a reason; and no fixup changes a test that its finding does not name.
  A test is a file that the tester's rounds brought, what changed between the base of a tester's stamp and the base of the stamp after it on the plan's ref.
  Where one of these does not hold, the round is refused as a limit that names the commit, the finding or the file: no commit of it comes back, the view is kept, so that the next start stops at it, nothing is pushed, and the answers are not posted.
  `wb start fixer <plan> --take-back` checks the view the same way, against the findings of the round on the stamp's change, with no answers, so every finding needs a fixup there; where one has none, it says that the way on is a new session of the fixer, with `--ignore-kept`.
  A take-back that holds, and the fixups taken before a commit that is refused, name their files beyond their finding in the same way, on standard error and, for a plan, as a signed commit `[fixer] <plan> round <n>` holding those lines.
  A file of a fixup that its finding does not name, and that is not a test, is let through and named: `wb` says it on standard error and adds a line `beyond: <finding> <commit> <path>` to the answers.
  For a plan, the answers are then written as a signed commit on the plan's ref, its first line `[fixer] <plan> round <n>`, as the questions of a session are, and the comment on the change is its copy, with a last line `commit: <hash>`.
  A finding names a file where its text holds the path whole.
  The subject is `fixup: <finding>` and not git's `fixup! <subject>`, as a finding is no commit, so `git rebase --autosquash` does not fold a fixup in.
- **`--prompt`** prints the prompt as `wb prompt` does, and posts and starts nothing.
  `--stamp` and `--parts` do as with `wb prompt`, with `--prompt` or without.
  No `default` runner is taken then: the output is that of `wb prompt` for the same words.
- **`--list`** (#291) prints the roles of the pinned revision that `wb start` starts, one to a line and nothing else.
  With `-v` (`--verbose`) each line adds `view` or `tree` and `cleared` or `not-cleared`: whether the organisation's file clears a runner for the role, for the planner one runner with both `start` and `planner` up to the level of the repository, as `wb start planner` needs, then the purpose of the role.
  It is given alone, reads, writes nothing and asks nothing of the network.
  `--show-origin` is for a person to read, as `git config --show-origin` is; `--parts` and `--stamp` are the plumbing.
  Its origin lines start with `# `, as the headings of a role's text do, and are told apart by their kinds.

### The lines it leaves

Each start of `wb start <role>`, started or refused, leaves a few plain lines on the machine where it ran (#124).
When a run does not work, a person reads them and sees why, without the session's transcript.

- **Where:** a new folder `<state>/watchbill/sessions/<time>-<role>-<plan>/`.
  `<state>` is `$XDG_STATE_HOME` when it is an absolute path, else `~/.local/state`.
  `<time>` is the stamp's, in UTC, with `:` left out, as `2026-11-19T094959Z`.
  `<plan>` is `none` for a role started with no plan.
  A folder that is there is never written over: a second start in the same second gets `-2`, a third `-3`.
- **Said first:** `wb start coder: will write the lines of this start in <folder>`, on standard error, before it is written.
  A start refused before any of it is written says instead, after the refusal and before it is written: `wb start coder: the lines of this refused start are in <folder>`.
- **`stamp`:** byte for byte the stamp posted, or the one that would have been posted.
  A start refused by the checks of `wb prompt` has none.
- **`outcome`:** lines of `name: value`, in this order:

  ```text
  outcome: refused        outcome: not posted     outcome: ended
  check: class            status: 1               status: 3
  status: 1               message: …              seconds: 412
  message: …
  ```

  `check` is the one that refused: `prompt`, `rule`, `class`, `start`, `terminal`, `ci`, `kept`, `branch`, `local` or `view`.
  `message` is the first line of what was said.
  `not posted` is a stamp that was not posted, and no session was started.
  `ended` gives the session's own status (or `signal:`, with `SIGHUP`, `SIGINT`, `SIGQUIT`, `SIGKILL` or `SIGTERM` by name and any other by its number, when a signal ended it) and the seconds it ran, and last `limit: max_minutes` for a session that `wb` ended at its limit ([A session that runs long](#a-session-that-runs-long)).
  `outcome` is written first, before the session starts, as `outcome: running`, `pid: <process ID of wb>`, `started: <its start time in clock ticks>` and `since: <the time, in seconds since 1970>` (#267), and the lines above replace it when the start ends.
  A `wb` that is ended before its session leaves `running`: a folder whose `outcome` says `running`, and whose `pid` is gone, is not `wb`, or started at another time, was `cut off`, and `wb status <plan>` says so.
- **`ci`,** for a reviewer: `ci: green`, `ci: red` or `ci: pending`, the word `change_checks` printed; `ci: not read` where there is no `change_checks`, and `ci: unread` where it printed something else or failed.
  It is kept whether or not the review started, so that a count of views that were green and CIs that were not can be made.
- **`reach`,** for a session in a view, written before it starts (#195): the endpoints of the runner's `reach`, one to a line, or `none`.
- **`refused`,** for a session whose proxy refused a connection (#195): a line each, the request line the session sent, escaped and cut at 200 characters, then `: ` and why; 1000 lines at most.
- **`local`,** for a start that `--ignore-local` let go on: the paths of the local changes it ignored, one to a line, escaped.
  A start with none has no such file.
- **`folder`,** for a session in a view, written before it starts: `folder:` the view's folder, `base:` the commit it was made with, `head:` the commit of the checkout it was made from, `branch:` and `issue:`.
  A `wb` that was ended leaves no `back`, and the view is found by this file.
- **`view` and `back`,** for a session in a view: the list of its paths, one to a line, whose SHA-256 is the stamp's `view:`; and what came back, a line each: `taken: <commit on the branch> <subject>`, `took: <commit of the view> <commit on the branch>` after each (#277), so that a commit taken is not named again as not taken; `took:` is not checked against the branch: where the branch is reset after a take-back, the commits it took are still not named and not taken again, so take them from the view by hand (`git -C <view> log` names them, and `git cherry-pick` takes one), `refused: <commit of the view> <subject>: <why>`, `not taken: …`, `uncommitted: <path>`, `failed: <why>`, and last `view: removed` or `view: kept <folder>`.
  A path is written escaped, so each is one line.
- **`quiet`,** for a session that was quiet (#267): a line `quiet: <minutes>` each time `wb` said so.
- **`push`,** after a session of the tester, the coder or the fixer of a plan (#151): `pushed: <commit>`, or `not pushed: <why>`; after a coder that was pushed, `change: <number>`, or `change: not opened: <why>`.
- **Not in the way:** a folder that cannot be written is said on standard error.
  It changes neither the status nor whether the session starts.
- **What writes none:** `--prompt`, `--stamp` and `--parts`, and `wb prompt` and `wb check`.
  Nor does a command used wrongly (status 2 before the checks begin): no start was tried.
- **What they are:** diagnostics on one machine, not a record ([Not goals](#not-goals)).
  Only `wb start` and `wb status` read them back, to name a view kept with work not taken back and a session cut off; nothing else is decided by them, and nothing in them leaves the machine.
  They are plain files, so the team's own tools or a recorder can collect them, and a person removes them when they are no longer wanted.

### The stamp on the plan's ref

Since #236 the stamp of a session of a plan is a commit on the plan's ref, `refs/watchbill/plans/<plan>`, as point 15 of [docs/revision.md](docs/revision.md) has it.
The ref is made by the first stamp where `wb plan add` made none.

- **The commit** comes after the commit before it on the ref.
  Its message is the stamp's lines, always with `plan: <plan>` (`issue: <plan>` until revision 0.13.0, which is still read, #362), and with `job:` (the hash of each job of the plan, or `job: none`) and `base:` (the commit of `HEAD` the view is made from), which `wb prompt --stamp` prints too.
  Its tree holds the plan's tree (`plan.yml` and the jobs under `jobs/`, where there is a plan, #365), the view's list as `view`, and the plan's file as `issue.yml`, where there are.
- **Signed by the starter.**
  Git signs the commit with the key of `watchbill.signingkey` where it is set (#340), else of `user.signingkey`, and `wb` checks it before anything else is written: a start with no signing key set, or with a key `.watchbill/signers` of the default branch does not hold with the role `start`, is refused with 1 and names the setting or the key.
  Where the default branch has no list, the start is refused with 1 too, and names the file and, where the list is nowhere, how to add a key (#323, #397).
- **The push is the lock.**
  `wb start` pushes the commit to `origin` with no force, before the session.
  Where `origin` refuses it as not a fast-forward, another start went first: `wb start` ends with 1, says so, and starts nothing; fetch with `git fetch origin` and look again.
  Where the repository has no remote at all, the stamp stays on the local ref, the session starts, and `wb start` says so.
  Where it has remotes and none is named `origin`, `wb start` refuses with 1 before anything is written, naming them: the lock is the ref at `origin`.
  The lock is for two honest starts: a forced push passes it.
- **What counts.**
  The rounds and the steps of `wb status` are counted from the stamp commits on the ref, never from a comment.
  A commit that is unsigned, or signed by a key the list does not hold with `start`, is not a stamp, and with no list on the default branch none is; nor is a commit that does not hold exactly one line `plan: <plan>` or `issue: <plan>`, or whose `base:` is not a commit object this repository has, or whose `job:` lines are not `job: none` where the tip of the ref holds no plan, or a removed one, or a non-empty start, in order, of the jobs of the plan it holds ("a stamp of another repository", #324; a stamp before the commit that removed the plan, on a ref as `wb` writes it, whose lines are those of that plan is named "made under the plan removed in <commit>"; and `wb plan remove` says before it writes how many rounds of each role stop counting and which count again, #329), or one over 64 KiB: no round is counted from it, no next role is handed out from it, and `wb status <plan>` says why.
  The `[stamp]` comment is a copy posted where `issue_comment` is set up; `wb` never reads it back.
- **The ref as `wb` writes it** (#327).
  `wb` reads every commit the ref reaches, not only the first parents.
  The ref is as `wb` writes it only where it is one line of commits, with no merge, and each is signed by a key that `.watchbill/signers` of the default branch holds with the role the commit needs: `start` for a stamp, a marker, the end of a session, a checkout or the questions of a session (#238, #366), `answer` for the answers of `wb answer` (#238), `accept` for a commit of `wb plan`, `wb plan remove`, or `wb rm` and `wb add -e` of a job in a plan (`plan add`, `plan remove`, `plan rm`, `plan replace`, each naming its plan: one of another plan, as on a copy of a plan's ref, is not as `wb` writes it).
  A symbolic ref under `refs/watchbill/plans/` is not as `wb` writes it either, and is never followed (#365).
  The tree of a stamp is the tree of the commit before it with only `view` and `issue.yml` put in, changed or taken out, and the tree of a marker, of the questions of a session and of an answer is the tree before it as it is: a stamp cannot change the plan.
  A merge, an unsigned commit, one signed by another key or without the role, one over 64 KiB, a stamp, a marker, a commit of questions or of answers whose tree is not so, or a commit of any other kind (the one-question forms `[question]` and `[answer]` of 0.0.8 are none of `wb`'s) makes the ref not as `wb` writes it, and so does a ref that names a tag or a tree, not a commit, and a shallow repository (`git rev-parse --is-shallow-repository`), where git cannot read every commit.
  A graft of this machine (`.git/info/grafts`) is not read, as a replace ref is not.
  Where the ref is not as `wb` writes it, nothing on it counts: no stamp, no marker, and no plan the stamps are checked against, and the acceptance of the plan's file counts as void, since a planner round after it cannot be told.
  `wb status <plan>` and `wb plan show` name the first such commit on one line; `wb start`, `wb prompt` and `wb checkout` of the plan, and `wb plan remove` and `wb accept` on the ref, refuse with 1 before they write anything.
  On such a ref `wb plan list` and `wb plan show` do not believe a tip that says the plan is removed: they say the ref is not as `wb` writes it, and show the plan as unknown.
  `wb` does not repair the ref: a person does.
- **What it does not see.**
  A forced push to another chain whose every commit is as `wb` writes it, such as the ref moved back to an earlier commit of its own, still hides the rounds after that commit, and no line says so: the stamps of another plan or another repository on such a chain are only not counted.
  That is the known limit of the lock, which is for two honest starts: only the holders of the keys can make such a chain.
- **Repairing the plan's ref.**
  `wb status <plan>` names the first commit that is not as `wb` writes it, on the line of first parents from the oldest: a merge is named itself, never a commit of the chain it brought in.
  Where a merge's first parent is a side chain, the line of first parents runs along that chain, and the commit named may be on it: before moving the ref, look at the merge's other parents (`git log --graph refs/watchbill/plans/<plan>`), and move the ref back to the last commit of the ref's own line.
  Where the commit named is on the ref's own line, that is its first parent (`<commit>^`), here and at `origin`: `git update-ref refs/watchbill/plans/<plan> <commit>^`, then `git push --force-with-lease origin refs/watchbill/plans/<plan>`.
  The stamps after it are no longer on the ref, and their rounds are run again.
  Where it is the first commit of the ref, as for a plan taken in before #327 with unsigned commits, remove the ref (`git update-ref -d refs/watchbill/plans/<plan>` and `git push origin :refs/watchbill/plans/<plan>`) and take its text in again with `wb add`.
  Where the ref names a tag or a tree, move it to the commit it is to name; in a shallow repository, fetch the whole history (`git fetch --unshallow`).
  The fetch line of the plans forces the refs, so a clone takes the repaired ref with its next `git fetch`.
- **What "another repository" gives.**
  The `base:` and `job:` checks keep a stamp signed elsewhere, and put on this ref with its chain, from counting.
  They cannot tell a fork or a clone of the same project from it: a `base:` both hold, and the same jobs, pass.
  What is left is the list of keys, which a fork may copy.
- **A checkout of `wb checkout`, and the end of a session,** are commits of the same kind on the ref, as is a marker of `wb revert` of 0.12.0 ([Taking a step back](#taking-a-step-back)).

### A session that runs long

The `wb` that waits for a session is its watchdog (#267).
There is no other command and no daemon.

- **The limits:** each role's row of the rule table gives `quiet_minutes: 30` and `max_minutes: 240`, the planner's too.
  They are part of the revision.
  `watchbill.yml` may set them lower for a role, never higher:

  ```yaml
  session_limits:
    coder:
      quiet_minutes: 15
      max_minutes: 120
  ```

  A value higher than the table's, a role or a key that is not known, or a value that is not a whole number of at least 1, is refused by `wb check` with 1 and by `wb start` with 1 (`limit:`) before anything is posted, naming the key.
- **Quiet:** while the session runs, `wb` looks at its view every 10 seconds: the commit its `HEAD` names, read from its files, and the time and the number of the entries under the paths of its list, by their metadata alone.
  No file of the view is opened and no link is followed in any part of a path: each part of a listed path is opened from the view down as a plain folder, and a path with a link in it is passed over.
  A look reads at most 20000 entries, each listed path first, and is over within 5 seconds, in a thread of its own that the end at `max_minutes` never waits for; a look not over by then finds nothing.
  So a FIFO, a link to `/dev/zero` or to a folder outside the view, or a huge tree there does not make `wb` wait.
  The quiet is counted by `wb`'s own clock from the start, or from the last look that found anything changed: a time a session writes on a file or a commit is one change, never when it worked.
  A session can touch its files to look busy, so this is a hint.
  Past `quiet_minutes` `wb` says `wb start <role>: quiet: nothing has changed in the view for <n> minutes` on standard error, and writes `quiet: <n>` in the file `quiet` of the lines; again each time the quiet doubles.
  The session goes on.
- **Past `max_minutes`:** `wb` says the limit (`limit:`) and ends the session as a termination of `wb` does (#221): the termination is sent on to it, and after 10 seconds it and bubblewrap are killed.
  Its commits are taken back, `outcome` says `limit: max_minutes`, nothing is pushed or posted as after a session that ended well, and `wb` ends with 1.
- **`wb status <plan>`** shows a session that runs, its `wb` alive: `running: coder round 2, 7h12m, quiet 6h50m`, how long since `since:` of its `outcome`, and how long since its view last changed.
  That is read from the newer of the time of the commit its `HEAD` names, where it is not the commit the view was made with, and the newest time of the entries under the paths of its `view`, read as the look of `wb start` reads them, each git run on the view within 3 seconds, as a kept view is read; `quiet not read` where it could not be, or where a time is after now.
  A time is `12m` under an hour, else `7h05m`.
  A session whose `outcome` has no `since:` is shown as `running: coder round 2`.
- **A session started by hand** has no `wb` waiting for it: nothing ends it, and `wb status` shows only what its lines say.
- **The tests** set the length of a minute by `WB_TEST_MINUTE` and the grace by `WB_TEST_GRACE`, in seconds; only a build with debug assertions reads them, which the RPM's build does not.

### The patterns

`wb prompt` and `wb start <role>` ask the tracker and the git server only through lines of `watchbill.yml`, the team's own commands.
For a GitHub `origin`, `wb init` writes them, here for `example/brake-controller`:

```yaml
issue_comment: 'gh issue comment {issue} --repo example/brake-controller --body-file -'
issue_comments: 'gh api repos/example/brake-controller/issues/{issue}/comments --paginate --jq ''.[].body | split("\n")[0]'''
change_comment: 'gh pr comment {change} --repo example/brake-controller --body-file -'
change_comments: 'gh api repos/example/brake-controller/issues/{change}/comments --paginate --jq ''.[].body | split("\n")[0]'''
change_of_branch: 'gh pr list --repo example/brake-controller --head {branch} --state open --json number --jq ''.[].number'''
change_checks: 'gh pr checks {change} --repo example/brake-controller --json bucket --jq ''[.[].bucket] | if length == 0 then "pending" elif any(. == "fail" or . == "cancel") then "red" elif all(. == "pass" or . == "skipping") then "green" else "pending" end'''
issue_comment_bodies: 'gh api repos/example/brake-controller/issues/{issue}/comments --paginate --jq ''.[] | .body + "\u0000"'''
change_comment_bodies: 'gh api repos/example/brake-controller/issues/{change}/comments --paginate --jq ''.[] | .body + "\u0000"'''
change_text: 'gh pr view {change} --repo example/brake-controller --json body --jq .body'
draft_change: 'gh pr create --repo example/brake-controller --head {branch} --draft --fill --body-file -'
issue_text: 'gh issue view {issue} --repo example/brake-controller --json body --jq .body'
```

- `issue_comment` and `change_comment` post a comment from standard input: the notices (stamps, questions, answers, a marker, the acceptance), each ending with a line `commit: <hash>` (#240).
  `issue_comments` and `change_comments` print the first line of each comment, one to a line.
  `issue_comments` and `issue_comment_bodies` are read only for a plan begun before 0.12.0, whose ref holds no stamp, no commit of `wb plan` and no questions commit, until its first stamp on the ref; `change_comments` and `change_comment_bodies` only for a change with no plan, whose stamps and findings are comments.
  For every other plan no pattern that reads a comment is run, and none is refused by `wb check`: #240 cut none, as a plan or a change still needs each (WB-CHECK-17 and WB-CHECK-18 are Deprecated).
  `change_of_branch` prints the numbers of the open changes from `{branch}`, one to a line.
  At GitHub the comments of a pull request are those of an issue, so `change_comments` reads them the same way.
- `issue_text` prints the issue's text alone, with no comment: `wb start planner` brings it into the view (#295).
  For GitHub `wb init` writes `gh issue view {issue} --repo <repository> --json body --jq .body`, for GitLab `glab issue view {issue} --repo <address> -F json | jq -r .description`, and `wb upgrade` adds it where it is missing.
  `wb start` brings it in for the tester, the coder, the reviewer and the fixer too (#153).
- `change_text` prints the change's description alone, with no comment: `wb start reviewer` and `wb start fixer` bring it in (#153).
  For GitHub `wb init` writes `gh pr view {change} --repo <repository> --json body --jq .body`, for GitLab `glab mr view {change} --repo <address> -F json | jq -r .description`, and `wb upgrade` adds it where it is missing.
- `issue_comment_bodies` and `change_comment_bodies` print each comment whole, followed by a NUL byte.
  One line break straight after a NUL is not read as part of the next comment: `gh --jq` and `jq -r` print one.
  `wb answer` reads them ([Answering the questions](#answering-the-questions)) and `wb start` reads them to bring a role's questions and answers in, for a plan only where its ref has no stamp, no commit of `wb plan` and no questions commit on its ref (#238, #333), and the reviewer's and the fixer's comments of a change in ([The stamp and the session](#the-stamp-and-the-session)); no session reads them itself.
- `draft_change` is the command that opens the change of `{branch}` as a draft, its title filled from the commits and its description read from standard input.
  `wb start coder` runs it after a session that it pushed, where no change is open, with the description the session wrote ([The view](#the-view), #151); where `wb` does not push, it says it, filled.
  `wb upgrade` does not change a `draft_change` that is there: an older one, which reads nothing from standard input, opens the change with the commits' text.
- `open_issues` is no longer read (#155): `wb init` does not write it, and a line that is there is passed over.
  Listing the tracker's issues is the tracker's own program's job.
- Each is one line for `/bin/sh -c`, run in the root of the checkout, as an agent runs the addresses.
  The values filled in (`{issue}`, `{change}`, `{branch}`) are plain names, as for the addresses.
  A value given that is not is refused with 2, by its option.
  A branch worked out that is not is refused with 1, saying to give `--change`.
- A repository set up before these lines gets them from `wb upgrade` ([Upgrading it](#upgrading-it)); one with another server adds them by hand.
  Without them, `wb prompt` asks for `--change` and `--round` as before, and `wb start <role>` is refused, naming the line it needs.
- `wb start <role>` asks nothing of the network but through these lines, the runner's `start`, and the push of the branch after a session (#151).
- **Only as `HEAD` has it** (#186).
  `wb` runs a pattern of `watchbill.yml`, reads `needs` and `build_files` from it, and fills a prompt from it, only while `.watchbill/watchbill.yml` in the working tree is the file that `HEAD` has.
  It reads the file of `HEAD` once, with no replace refs, and takes every pattern from those bytes.
  `wb start`, `wb prompt`, `wb answer`, `wb checkout` and `wb accept`, which hand something out or write, are refused with 1, naming the file, before anything runs or is posted, where the file differs from `HEAD`, is staged and not committed, or is not in `HEAD` at all.
  The refusal names each top-level key that differs from `HEAD`, one to a line, as `  changed: revision`, `  added: issue_text` or `  removed: <key>`, and says `git diff .watchbill/watchbill.yml` to see the whole change (#397). Where `watchbill:` is among them and the file is what `wb upgrade` writes, it says that it is the output of `wb upgrade`, not yet committed. The keys are read through the one loader of the file: where either file cannot be read, only the command is said.
  **`wb status` and `wb view` only read, so they say in one line on standard error that the file differs from `HEAD` and go on (#254): every pattern they run and every key they read comes from the file as `HEAD` has it, never the working tree's, so a pattern changed only in the working tree is not run.
  A file that is missing from the working tree but is in `HEAD` counts as differing: they say so and go on with the file of `HEAD`.
  Where the file is not in `HEAD` at all they end with 2, as for a repository that is not set up.
  Something in its place that is not a plain file (a FIFO, a device, a folder, a symlink), or is over 1 MiB, counts as differing and is never read.
  The mode ends with the command: `starter::read_only` gives a guard, and the refusal above holds again once it is dropped.**
  The command `draft_change` that `wb start coder` says after a session is held the same way: where the file differs, `wb` says the refusal and no line.
  A person reads the change and commits it, or takes it back with git, before the next command.
  It is a limit: no option lifts it.
  **It stops an uncommitted change only.**
  Every session that `wb start` starts runs in a sandbox and cannot commit the file (#202).
  A session started by hand runs as the person, with a shell, and can commit a changed `watchbill.yml`, move a ref or write a hook.
  A commit in the checkout by anyone lifts the limit, so a person reads `git log -p -- .watchbill/watchbill.yml` before the next command.
  A `watchbill.yml` over 1 MiB in `HEAD` is refused as too big, with 1 in every command, `wb status` and `wb view` too (#261).
  Every file of the working tree that a session can write is read by one function (#261): a file that is not a plain file is never opened, one that is is opened without waiting and looked at again once open, and what is read is read through a cap (1 MiB for the text files), so a FIFO or a link to `/dev/zero` in the place of `watchbill.yml` ends `wb prompt` and `wb start` with 1 within seconds, naming the file.
  `wb check` runs no pattern and is not held.
  `wb init` and `wb upgrade` write the file and are not held; `wb upgrade` says that the file is to be committed (#174).

For a GitLab `origin`, `wb init` writes the same patterns with `glab`, here for `brakes/controller` on `gitlab.example.com`, and `issue_address` and `change_address` besides:

```yaml
issue_comment: 'glab api --hostname gitlab.example.com --method POST projects/brakes%2Fcontroller/issues/{issue}/notes -F body=@-'
issue_comments: 'glab api --hostname gitlab.example.com projects/brakes%2Fcontroller/issues/{issue}/notes --paginate --output ndjson | jq -r ''select(.system == false) | .body | split("\n")[0]'''
change_comment: 'glab api --hostname gitlab.example.com --method POST projects/brakes%2Fcontroller/merge_requests/{change}/notes -F body=@-'
change_comments: 'glab api --hostname gitlab.example.com projects/brakes%2Fcontroller/merge_requests/{change}/notes --paginate --output ndjson | jq -r ''select(.system == false) | .body | split("\n")[0]'''
change_of_branch: 'glab mr list --repo https://gitlab.example.com/brakes/controller --source-branch {branch} -F json --jq ''.[].iid'''
issue_address: 'glab issue view {issue} --repo https://gitlab.example.com/brakes/controller --comments'
issue_text: 'glab issue view {issue} --repo https://gitlab.example.com/brakes/controller -F json | jq -r .description'
change_address: 'glab mr view {change} --repo https://gitlab.example.com/brakes/controller --comments'
change_checks: 'glab api --hostname gitlab.example.com projects/brakes%2Fcontroller/merge_requests/{change} | jq -r ''if (.iid | type) != "number" then error("not a merge request") else (.head_pipeline.status // "none") as $s | if $s == "success" then "green" elif $s == "failed" or $s == "canceled" then "red" else "pending" end end'''
issue_comment_bodies: 'glab api --hostname gitlab.example.com ''projects/brakes%2Fcontroller/issues/{issue}/notes?sort=asc&order_by=created_at'' --paginate --output ndjson | jq -j ''select(.system == false) | .body + "\u0000"'''
change_comment_bodies: 'glab api --hostname gitlab.example.com ''projects/brakes%2Fcontroller/merge_requests/{change}/notes?sort=asc&order_by=created_at'' --paginate --output ndjson | jq -j ''select(.system == false) | .body + "\u0000"'''
change_text: 'glab mr view {change} --repo https://gitlab.example.com/brakes/controller -F json | jq -r .description'
draft_change: 'glab mr create --repo https://gitlab.example.com/brakes/controller --source-branch {branch} --draft --fill --push=false --yes --description "$(cat)"'
```

- The host is that of `origin`, without a user name or a token; without it `glab` asks gitlab.com.
  An `origin` with a port gets none of these lines.
- The comments are posted through `glab api`, which reads the whole text from standard input; `glab issue note` would ask for it at a prompt.
  `glab api` has no `--jq`, so `issue_comments` and `change_comments` need `jq` on the machine of the team.
  `wb` does not.
  They keep no system note, and print the first line of each other note.
- The project is written in the path of the API with each `/` as `%2F`.
- `draft_change` takes the title from the commits (`--fill`) and the description from standard input; a given `--description` is kept over the one `--fill` would make.
  `--fill` alone has `glab` push the branch itself: `--push=false` stops it, so `wb`'s own push is the only push (#151).
- `issue_comment_bodies` and `change_comment_bodies` ask the notes oldest first (`sort=asc`), and keep no system note.
  They, and `draft_change`, were written from the documentation of the API and of `glab`, and have not been run against a GitLab server.

`change_checks` is read by `wb start reviewer` before it posts the stamp (#127).
It prints one word for the change, `green`, `red` or `pending`, and ends with 0.

- `wb start reviewer` starts on `green`.
  On `pending` it is refused with 1, saying to wait.
  On `red` it is refused with 1, saying that the change goes to a person, and that the lists or the stubs of the planner may be wrong: the CI builds the whole tree and runs every test, and the session saw only its view.
  A word that is not one of the three, or a status but 0, is refused with 1, naming `change_checks`.
- The reviewer's prompt gets nothing of it: not the word, and never the CI's log.
  Only `wb` reads the word.
- For GitHub the word comes from the `bucket` of `gh pr checks`: `red` where a check failed or was cancelled, `pending` where one has not ended or has a bucket that is not known (the most restrictive applies), else `green`: only `pass` and `skipping` are green, so a change whose checks were all skipped is green.
  A pull request with no check reported, as a change just pushed has before its first check, ends `gh` with 1 and `wb start reviewer` is refused, naming `change_checks`: wait, and start it again.
  A repository with no CI has no `change_checks` line.
- For GitLab the word comes from the status of the merge request's head pipeline, through `glab api`: only `success` is `green`, `failed` and `canceled` are `red`, and anything else, a merge request with no pipeline too, is `pending`.
  A `skipped` pipeline or one that waits for a manual job is `pending` and does not end by itself: a person runs the job, or sets the line another way.
  An answer that is not a merge request (a wrong number, a wrong project, no token) makes `jq` fail, and the review is refused, naming `change_checks`.
  This line was written from the documentation of `glab` and has not been run against a GitLab server.
- With no `change_checks`, the reviewer starts, and `wb` says on standard error that the CI was not read.

### Classed code

The project says which code is classed, as the list `classed` of `watchbill.yml` ([docs/revision.md](docs/revision.md), point 4).
Each is a file or a folder, from the root of the repository:

```yaml
classed: [src/brake, firmware/safety.c]
```

- A path of the plan's `changes` is classed when it is a path of the list, lies below one, or is a folder above one.
  Such a plan is refused with 1, naming the paths and #65.
- **With no `classed`, every path is classed.**
  Where a class is not given, the most restrictive applies.
  `wb init` asks for the list and proposes `classed: []`, and `wb init --yes` writes that: what is classed is for a person to say.
  A repository set up before this adds the line by hand.
- **With no plan's file** (or no plan), the paths the session may change are not known.
  The role is then refused unless the list is empty: `classed: []`.
- The planner is not checked on the class.
  It changes only the plan's file.
  Its view holds every file of `HEAD`, classed ones too (#202); classed code is still not worked on by a session started here until #65.
- **The reviewer is told by the program** which paths are classed, and which paths of the change lie under them, so that it never guesses.
  `{classed}` is the paths of `classed`, one to a line, `none` for `classed: []`, and for a file with no `classed` the words that every path is classed.
  `{classed_touched}` is the paths of the change, from the diff of its branch against the merge base with the default branch, that meet a classed path, or `none`; where the branch or the default branch is not there it says `cannot be told` and why.
  The review reports it and may add what the paths alone do not show.
  The review's text also names the plan's file and its acceptance as the process's own files on the branch, which are no finding.
- `--prompt` is not refused on the class.

### Two runners, worked

**Claude Code**, a hosted model:

```yaml
    start: [claude, --model, '{model}', --effort, '{effort}', '{prompt}']
```

`claude` with a prompt as its last word starts an interactive session with the prompt as the first message.
`--model` and `--effort` set what the stamp says.

**goose with a model of Ollama**, on the machine.
Checked with goose 1.45 from Fedora 44, on 2026-11-19:

```yaml
  goose-local:
    tools: this machine
    model: qwen3-coder:30b, by Ollama on this machine
    agreement: nothing leaves the machine
    up_to: confidential
    start: [goose, run, --interactive, --provider, ollama, --model, 'qwen3-coder:30b', --text, '{prompt}']
    reach: [http://localhost:11434]
```

- `goose run --text` takes the first message, and `--interactive` goes on as a session after it.
  `goose session` takes no first message.
  The address of Ollama is `OLLAMA_HOST`, or what `goose configure` wrote.
- **`reach`** names Ollama as a plain endpoint (#336): Ollama serves plain HTTP on this machine, and the session reaches it through `wb`'s proxy, by `HTTP_PROXY`.
  What passes to it is not encrypted, and does not leave the machine.
  Where `OLLAMA_HOST` names another address, `reach` names the same one.
- **The stamp's effort is not what ran.** goose has no option for the effort, so this `start` leaves `{effort}` out.
- **The stamp's model is not what ran either.**
  The stamp has the model table's model, a vendor's, which Ollama does not have, so this `start` names its own model and leaves `{model}` out.
  The runner's `model` line says what runs, and the stamp has it on `ran:` (#336); `wb start` says before the session that the two differ.

Where a `start` leaves out `{model}` or `{effort}`, the stamp's model or effort is what was asked for, not what ran.

### A whole plan

With `classed` written, and the patterns of `watchbill.yml` in place:

```sh
wb start planner 54     # writes the plan's file on refs/watchbill/plans/54, and pushes it
wb accept 54   # the person accepts it with a signed tag
wb start tester 54        # the tests, red
wb answer 54        # the person answers what a session asked, any time it asked
wb start coder 54         # the code, committed; wb pushes it and opens the change as a draft
wb start reviewer 54        # round 1
wb start fixer 54           # answers round 1
wb start reviewer 54        # round 2
```

Each command posts its stamp and starts its session.
After the tester, the coder and the fixer, `wb` pushes the branch (#151).
The person answers the questions with `wb answer`, and merges.

### The exit status

- **0**: the session ended with 0; with `--prompt`, `--stamp` or `--parts`, it was printed.
- **1**: it was refused, by `wb prompt`'s checks or by one of the five after them; `watchbill.yml` has no pattern it needs; a pattern ended with anything but 0; the session could not be started, or did not end with 0; or a commit of its view was refused, or the view's work could not be taken back; or git refused the push, or the change was not opened (#151).
- **2**: it was used wrongly, as for `wb prompt`, or with no runner and no `default`, `--description` without `--prompt`, `--stamp` or `--parts`, a `--round` that is not a whole number from 1, or a plan or a change to post on that is not plain; the folder is not in a git repository; or Watchbill is not set up.

### What it does not do

- Start a session without a terminal, for `wb run` (#183).
- Keep the session's last message and hand it on (#88).
- Know whether a session of the same role already runs on the plan (#88).
- Say what the session does with its prompt.
  The stamp says what was handed out and started.

## A plan is done

`wb accept <plan>` accepts what waits for a person (#365): the plan's file while it is written ([The plan's file and its acceptance](#the-plans-file-and-its-acceptance)), and the work once the plan is accepted and the work is there (#282).
The two never wait at once, and it says first which it accepts.
Where nothing waits, it ends with 1 and says the plan's state.
Where the plan's file is accepted as it stands, and a role has committed work on the branch of the plan, a person says that the work is as wanted, at any stage: after the coder alone, or after the reviewer and the fixer.
It says first `accepting the work <commit> (not run: <roles>)`, the commit being the head of the plan's branch, and the roles whose stamp does not count, then the branch.
The branch is the one `wb status <plan>` shows, read whatever branch is checked out (#299); where it is checked out, a file of the checkout that differs from its head stops the acceptance with 1, each named.
It then writes the record on the plan's ref as one commit `[finished] <plan>`, signed by the person with the role `accept`, and nothing on the branch (#404): the lines `commit:`, `by:`, `time:` and, where a role did not run, `not run:`.
An acceptance that holds is not made again: `wb accept` refuses with 1.
The record holds while the tip of a branch of the plan is the commit it names: any later commit voids it, and `wb accept` then writes a new record, the newest being read.
Until #404 the record was `.watchbill/plans/<plan>.finished`, committed on the branch; such a file is no longer read.
It also makes a signed tag on the commit the record names, and the record counts only where that tag checks against `.watchbill/signers` of the default branch; with no list there, `wb accept` ends with 1 and writes nothing (#323, [The signed acceptance](#the-signed-acceptance)).

It ends with 1, writing nothing, where a limit is not passed: no tester, coder or fixer stamp counts (no role has committed work); a question is open; a view is kept with work not taken back; the change of the branch touches classed code, which needs a person as verifier (`classed_code.verifier` of the rule table); the checkout is not on the branch of the plan or differs from `HEAD`; there is no `issue_comments` to read the roles from (only for a plan with no stamp, no commit of `wb plan` and no questions commit on its ref, #238, #333; for any other the roles and the questions are read from the ref, and no `issue_comments` is run).
Skipping a review is a person's choice; a limit is not.
`--no-commit` (`-n`) keeps git's meaning: `wb accept` says the acceptance it would write on the plan's ref, writes no commit and no tag, and pushes nothing, so the plan is not done (#404, the review of #548).

Where a plan is to be closed everywhere, `wb accept` is run before the merge: a merged plan with no final acceptance, in a clone that holds none of its branches, is not known to be done, and no pattern of the tracker decides it.
A plan is done by this acceptance or by a merge ([Where each plan stands](#where-each-plan-stands)).
Then `wb status` does not list it, `wb checkout` of it ends with 1, and `wb clean` removes the views of it whose commits are all in the default branch and that hold nothing uncommitted (#176).

## Where each plan stands

`wb status` lists the plans in the flow as `git status` lists files: under two headings, by whose move it is next, coloured as git colours its own, with the hint lines git gives, and in the short and porcelain forms git has.
It only reads, writing nothing but the temporary repository in `$TMPDIR` that reading a kept view needs (#222), removed after.
It runs anywhere inside the repository.

```
$ wb status
Plans waiting for you:
  (use "wb accept <plan>..." to accept the plan)
  (use "wb answer <plan>..." to answer its questions)
	184  plan-184                     planned
	176  plan-176               #181  built, 2 questions open

Plans in the flow:
	175  plan-175-event-source  #180  accepted
	183  plan-183                     tested
	179  plan-179               #184  built
	177  plan-177               #182  reviewed
```

- **Two headings, by whose move it is.**
  `Plans waiting for you` lists a plan whose next move is a person's: a question is open, a session ended needing a person, an answer waits for a person (`[answers]` names `person`), or the plan is not accepted (`planned`).
  `Plans in the flow` lists the rest: an agent's move.
  A heading with no plan is not printed, and with no plan at all nothing is.
  The plans come by stage (`planned` first, `fixed` last, a plan with no stage before them), and by number within a stage, as the example shows; and the columns (the number, the branch, the open change) are as wide as the widest plan on either heading; a column no plan has is left out.
  The lines under the first heading are red and those under the second green when the output is coloured, as git colours what is not staged and what is: whose move it is is also said by the heading, so nothing rests on colour alone.
  Then comes `Not read`, with why, for a plan that could not be read.
- **The stage is a word on each line**, `planned`, `accepted`, `tested`, `built`, `reviewed` or `fixed`, then what a person needs to know: `1 question open` or `2 questions open`, `waits for person (<question>)`, `2 not pushed` and `needs a person (<role> round <n>: wb status <plan>)`, or `next: <role> round <n> (wb start <role> <plan>)` where no question is open (#557), separated by commas. No word of a session is on a line: the reason is read in `wb status <plan>`.
  No letter stands for a stage in the long form.
  A plan with no plan's file on its branch has no line, and neither has a plan that is done, unless a person must look: `wb` has begun it (its ref holds a stamp, a marker, a questions or a needs_person commit, counted or not), it has a question or a needs_person open, or commits are not pushed.
  It then waits under `Plans waiting for you` with no stage word (`no plan's file yet`).
  No plan known to `wb` is left out: a plan whose ref is not as `wb` writes it, or that cannot be read, is under `Not read` with why, on standard output and on standard error, and the command ends with 1.
  A plan enters with `wb start <plan>` (#278).
- **Hints** (#284), in git's form, two spaces and `(use "…" to …)`, come under `Plans waiting for you`, only for a kind of plan that is on it: `(use "wb accept <plan>..." to accept the plan)` where a plan is `planned`, and `(use "wb answer <plan>..." to answer its questions)` where a plan has an open question.
  `wb status <plan>` gives the hint below each `kept:` line of a view that was read: `(use "wb start <role> <plan> --ignore-kept" to start again, or remove the folder)`.
  They are on by default.
  `status_hints: false` in `watchbill.yml` turns them all off, as `advice.statusHints` turns off git's; the only values are `true` and `false`, and any other ends the command with 1, in every form, as every value of `watchbill.yml` that the loader refuses, and `wb check` names it.
  This replaces the rule that `wb status` said what is and never what to do: since #284 it says what to do, as git does, where the person is the one to move.
  The short and porcelain forms never print a hint.
- **Colour** (#284), as git's: `--color=always`, `--color=never` or `--color=auto`, the last the default, which colours only when standard output is a terminal, `NO_COLOR` is not set or is empty (#354), and `TERM` is not `dumb`; `--color` alone is `--color=always`.
  `--color[=<when>]` is the word that `git diff` and `git log` use: `git status` has no such flag, its colour comes from the settings `color.status` and `color.ui`, which `wb` does not read, since it does not read a person's git configuration to decide what it prints.
  The headings and the hints are never coloured.
  `--color` is given once.
- **The short form**, `-s` or `--short` (#284), is one line for each plan, in the order of the numbers, as `git status -s` has two columns: `XY <number> <branch>`.
  `X`, green, is the stage letter: `P` planned, `A` accepted, `T` tested, `B` built, `R` reviewed, `F` fixed, and blank for no stage.
  `Y`, red, says why a person must move: `Q` a question is open, `N` a session ended needing a person and `wb` cannot name the next round of the role that asked, `W` an answer waits for a person, `P` the plan is to be accepted, in that order where more than one holds, and `L` a plan with no plan's file that a person must look at, or whose next step is the planner; blank is an agent's move.
  A plan that could not be read is `** <number>`, red, and why goes to standard error; it is not `??`, which is git's "untracked", since a plan that could not be read is not one that is not in the flow.
  `wb status -s <plan>` prints that plan's line, or nothing where it has none, as git prints nothing for a clean path; `--stage` keeps the lines of that stage word.
  **`--porcelain`** prints the same lines for a script: fixed, never coloured whatever `--color` says, with no hint.
  Of `--short` and `--porcelain` the one given last wins, as in git.
- **`--format json`** (#378) is plumbing: one JSON object to a line, for an editor's extension or a script, in a form that a later `wb` only adds to.
  `--format` takes `json` alone, given once, as `--format json` or `--format=json`; any other value, none, or `-s`, `--short`, `--porcelain` or `--session` with it ends with 2 and prints nothing on standard output.
  The word is docker's (`docker ps --format json`), as git has none (#280).
  Standard output holds JSON lines alone, UTF-8, each a whole object ending in a line feed, with no colour and no hint whatever `--color` and `status_hints` say.
  What goes to standard error is not part of the form, and the exit status is that of the long form.
  A string is the value as it is, never as the long form escapes it: JSON escapes every character itself, and a client shows a string with care (it may hold a bidirectional control or U+2028).
  A path or a name that is not valid UTF-8 is written with U+FFFD in place of each byte that is not, and so is not the real path.
  No word of a session is in any line: `needs_person` and `reason` below say who and why, and a client runs `wb status <plan>` for the words.
  The one thing a session chose that is in a line is a path: the paths of a kept view, as git and the long form name them.
  Every line holds `"format":1`.
  A later `wb` may add a field, and a client ignores each field it does not know.
  A field that changes its meaning or goes away is `"format":2`, which the owner decides.
  A plan with `<plan>` or `--stage` is read as the long form reads it.
  The first line is the repository, `"kind":"repository"`:
  - `default_branch`: its short name, `main`;
  - `pinned`: `{"version":…,"revision":…}`, the version and the hash of the revision written in `watchbill.yml`, each null where it is not read;
  - `installed_is_pinned`: whether the installed `wb` is that version and that revision;
  - `watch`: the paths whose change can change what `wb status` prints, from the root of the repository or absolute: the refs of the jobs, the plans, the notes, the branches and `origin`, `packed-refs` of the repository and the `HEAD` of the worktree `wb` runs in (in a linked worktree its own, the refs being shared), `watchbill.yml` and `.watchbill/plans` of the working tree (what the state of a plan is read from), and the state folder of this machine, absolute, where it is known.
    A client watches them and runs `wb status` again; it never polls.
  Then one line to each plan, `"kind":"plan"`, in the order of the long form: the plans that wait for you, then those in the flow, then those done (only with `<plan>`); then the jobs in no plan; then the plans that could not be read; then the refs that are not jobs.
  Each field is always there:
  - `number`: the plan's name, a string; `branch`: its branch, or null;
  - `stage`: the stage word (`planned`, `accepted`, `tested`, `built`, `reviewed`, `fixed`), or null;
  - `move`: `person` or `agent`, or null for a plan that is done;
  - `person_move`: why a person must move, or null: `question`, `needs_person`, `waits` (an answer waits for a person), `accept`, `look`;
  - `waits_for`: null, or `{"role":…,"reason":…,"name":…}`.
    For a person the role is `person` and the reason one of `question`, `needs_person`, `answer`, `accept`, `look`, `rounds` (the last round of review is fixed), with `name` the first open question or the answer that waits, else null.
    A reason that a client does not know is shown by its word, with the person as the one the plan waits for: a new reason keeps format 1 (#630).
    For a session that ended needing a person with no question open (#557) it is the role that asked, the reason `needs_person` and a null name; `move` is `agent` and `person_move` null, but for the planner, whose round a person starts: `move` is `person` and `person_move` `look`.
    For an answer that waits for a role it is that role, the reason `answer` and the answer's name.
    Otherwise it is the role whose step follows the stage (`tester`, `coder`, `reviewer`, `fixer`), with a null reason and name; after the fix of the last round of review that the rule table allows (`review_rounds`, of the installed revision) a person checks it: `{"role":"person","reason":"rounds","name":null}`, and `move` is `person`.
    Whether a review left a finding to fix is on the change, not on the plan's ref, so after a review it names the fixer, whose session answers each finding and has none to answer after a review with none;
    `move` and `waits_for` never disagree: `move` is `person` where `waits_for` names the person, `agent` where it names a role;
    0.16.0 adds `since` to `waits_for` (#530, not built yet): `{"role":…,"reason":…,"name":…,"since":…}`, when the plan began to wait for the one it names, in the form of `rounds[].time` (UTC to the second, as `2026-11-24T09:12:40Z`), or null where no record gives a time.
    For `accept` it is the time of the commit that wrote the plan's file on the plan's ref (`[file]` or `[edit]`); for `question` and `needs_person`, of the commit on the ref that asked (`[questions]` or `[needs_person]`), and null for a question read from the tracker; for a role with a null reason, the end of the round before (the newest commit it brought back on the plan's branch), or the acceptance where no round counts since.
    It is worked out from the records each time and kept nowhere; `wb status` itself does not show it, and the format stays 1;
  - `changes`: the open changes, as the numbers the pattern prints; `questions`: the names of the open questions;
  - `needs_person`: null, or `{"role":…,"round":…}`, the role and the round of the session that ended needing a person, the round null where no stamp of the role counts; the words are in `wb status <plan>`;
  - `unpushed`: how many commits are not pushed;
  - `jobs`: each job of the plan in the order of its `plan.yml`, `{"name","hash"}`, its name or null and its whole hash; empty for a plan with no `plan.yml` (a plan of the tracker) and for one not read;
  - `rounds`: each round that counts, oldest first, `{"role","round","model","ran","time"}`: `model` and `time` as its stamp holds them, `ran` in seconds from the lines of its start on this machine, each null where not known;
  - `running`: each session that runs, `{"role","round","runner","since","quiet"}`: `since` in seconds since 1970 so that a client draws its progress on its own clock, `quiet` in seconds or null where it cannot be read, and `runner` null, since no start records it yet; null itself, and so is `kept`, where no state folder is known (no absolute `XDG_STATE_HOME` or `HOME`), which is not the same as none;
  - `kept`: each view kept with work not taken back, `{"role","round","view","uncommitted","commits","unread"}`: the folder as it is, the paths left uncommitted as they are, each commit as `{"commit"}` alone (its short name; `git log` or `wb status <plan>` gives the subject), and why it could not be read, or null;
  - `not_read`: null, or why the plan could not be read; then `stage` is null, `move` is `person`, `person_move` is `look` and `waits_for` is `{"role":"person","reason":"look","name":null}`.
  A job that `wb add` took in and no plan holds is a line `"kind":"job"`: `name`, its first name or null where it has none (the long form shows its first 12 hex digits), `hash`, the whole hash, and `source`, as the person gave it.
  A ref under `refs/watchbill/` that is not a job that was read (a job that could not be read, an old ref of 0.12.0, a ref of a plan that is not as `wb` writes it) is a line `"kind":"ref"`: `ref`, its whole refname as git lists it, as it is (for a job, `refs/watchbill/jobs/<whole hash>`; where the refs of the jobs cannot be listed at all, the prefix `refs/watchbill/jobs/`), and `not_read`, why.
  A line of kind `job` is always a job that was read.
- **Jobs not planned** (#364).
  After the plans, `wb status` lists each job that `wb add` took in and no plan holds, under the heading `Jobs not planned`, in the order they were added: its name, or its first 12 hex digits where it has none, and its source, in green where there is colour, as git colours what was added.
  In the short and porcelain forms each is one line, `J  <name> <source>`: a job has no stage.
  A job taken out is not listed, and no job is listed with `<plan>` or `--stage`.
  A job whose ref is not as `wb` writes it is listed under `Not read`, `**` in the short form, and `wb status` ends with 1.
  Until #365 no plan holds a job, so every job is listed.
- **The stages**, in the order of the flow.
  A plan has the first that holds:
  - `fixed`: the last stamp on the plan's ref is a `[stamp] fixer`;
  - `reviewed`: the last stamp is a `[stamp] reviewer`;
  - `built`: there is a `[stamp] coder`;
  - `tested`: there is a `[stamp] tester`;
  - `accepted`: the plan's file and its acceptance are on the plan's branch, and the acceptance holds for the file;
  - `planned`: the plan's file is on the plan's branch, and not accepted: also where its acceptance is void by a job of its plan or a planner round after it ([Grouping jobs into a plan](#grouping-jobs-into-a-plan));
  - none of these: not broken down, and not listed.
  A new planner takes the plan back: only the stamps after the last `[stamp] planner` count, and with none after it the plan is `accepted` or `planned` by its file.
  A stamp of the tester, the coder or the fixer moves the plan to its heading only where a commit of that round came back, as the starts on this machine record it (#300); a round with no such record counts by its stamp.
  In the list no line of a plan holds a round, a command to run or a word for a step going on; the hint lines are the only lines with a command, each in git's form `(use "…" to …)` and off by `status_hints: false`; `wb status <plan>` names a round that brought nothing back.
  Bring a kept view back with `--take-back`: work taken by hand leaves no `taken:` line, and its round still counts as bringing nothing.
- **The questions.**
  A plan that has a question no one has answered is under `Plans waiting for you`, with how many are open; `wb status <plan>` names them on a line `questions open: <names>`.
  Since #238 they are read from the plan's ref, as the next paragraph says, for a plan whose ref holds a questions commit, and from the tracker, as this paragraph says, for a plan begun before it.
  A question is asked by a comment whose first line is `[questions] <plan>.<role> q1 q2` (`[questions] <plan> q1` for the planner), which names `<plan>.<role>.q1` and `<plan>.<role>.q2`, and closed by `[answers] <plan>.<role> q1 …`, which names the questions it answers ([Answering the questions](#answering-the-questions)).
  The forms of revision 0.0.8 are still read: a question `[question] <name>`, closed by an `[answer] <name> …` line, and `[answer] <plan> suggested`, which closes every question asked before it.
  Other words after `[answers] <plan>.<role>` close nothing.
- **A session that needs a person** (#311).
  A plan whose last session ended with a `needs_person` that is not `none` is under `Plans waiting for you`, with `needs a person (<role> round <n>: wb status <plan>)` on its line, and no word of the session's reason (#368). `wb status <plan>` prints `waits for: person (<reason>)`, the reason as one line (each run of white space as one space, escaped, then cut so that the line is at most 200 characters as printed, with `...` at the end of a cut one, and never inside an escape), and the whole reason under `Needs a person:`, each line as written and indented by two spaces; a reason that holds a character that a prompt never holds is printed nowhere, and both say so.
  Where no question of the plan is open, as `wb answer --show` finds none, a person has nothing to answer (#557): the plan is under `Plans in the flow`, its line says `next: <role> round <n> (wb start <role> <plan>)`, the round that `wb start` gives the role that asked, with no `N`, and `wb status <plan>` prints the reason under `Needs a person:` with no `waits for: person`. The planner's round is started by a person, as for any plan whose next step is the planner: the plan waits for you with `L` and the hint `wb start planner <plan>`, never `N`, and never `P` while its plan's file holds questions; where the file holds none and is to be accepted, the plan's state decides (`P`). Where `wb` cannot name the round, as `wb start` would refuse it (a fixer with no reviewer stamp that counts), it waits for a person, `N`, the most restrictive.
  `wb status <plan>` prints `waits for: person (<reason>)`.
  After such a session `wb start` writes the text as a commit on the plan's ref, `[needs_person] <plan>.<role>`, signed with the role `start`, after the stamp and the questions commit and before it posts the comment of #153; it is read as a questions commit is, so an unsigned one breaks the ref, and so does one whose first line is not `[needs_person] <plan>` or `[needs_person] <plan>.<role>` for its own plan, as `wb start` writes it; one signed without `start`, or naming another plan or repository, counts for nothing.
  Where the commit cannot be written, `wb start` says so as a limit with the text whole, and posts the comment all the same.
  It is read from the ref alone: a `[needs_person]` comment of the tracker is never read, so a plan begun before 0.12.0 shows none.
  It stays until the next start of any role on the plan (the next stamp that counts, unless a `[revert]` took it back): a questions commit, an answers commit (so `wb answer`), a flag and a comment do not close it, and a plan that is done waits for no one.
  A `needs_person` that the new session writes opens a new one.
- **Questions and answers on the ref** (#238).
  Where the plan's ref holds a stamp (#333), a commit of `wb plan` or a questions commit, `wb status` reads the questions and the answers from the commits of the ref alone, from that stamp on with no questions commit needed, and runs no `issue_comments` for it: a question is a commit that `wb start` wrote after its session, signed with the role `start`, and an answer is a commit that `wb answer` wrote, signed with the role `answer`.
  An answer typed at the tracker is not read, and `wb status` says so on standard error for each plan with an open question: it is given with `wb answer`.
  A commit of questions or answers that is unsigned, signed by a key without its role, or whose tree is not the tree of the commit before it, breaks the ref as a stamp does (see the stamps below), and nothing on it counts; with no `.watchbill/signers` each counts for nothing, and `wb status` says once that nothing is signed.
  A plan whose ref holds no stamp, no commit of `wb plan` and no questions commit, or has no ref, is read from the tracker, as for a plan begun before: its comments' `[stamp]` and `[revert]` lines place the questions, until its first stamp is on the ref.
  A commit that does not count shuts the tracker out all the same, so a comment cannot take its place: a forged `[questions]` comment opens no question for a plan whose ref holds a stamp.
- **Who answered, at the tracker.**
  `issue_comments` prints the first line of each comment and no author, so `wb` cannot yet tell an answer of a person from another.
  Until it reads who wrote a comment (#484), each `[answers]` and `[answer]` line counts as a person's; a line that starts with `[question]` or `[questions]` is never an answer.
  It reads first lines only, so an answer below the first line of a comment is not seen, which errs towards "open"; and a choice number is not held against the choices of the question (`wb answer` holds it when it posts): `[answer] 5.q1 7` closes `5.q1` whatever its choices are.
- **The stamps** are the commits on the plan's ref that count (#236).
  `wb status <plan>` lists each under `Worked out from:`, with whether it counts and why not (unsigned, a key without `start`, a stamp of another plan, a commit over 64 KiB).
  Where the default branch holds no `.watchbill/signers`, or one with no key, none counts, and it says once that nothing is signed, so nothing counts (#323).
  A `[stamp]` or `[revert]` comment decides no round and no step.
  Since #238 the questions and answers of a plan whose ref holds a questions commit are commits on the ref after the stamps, so a marker on the ref takes them back, whether its copy is posted or not.
  Only for a plan begun before, read from the tracker, the comments' `[stamp]` and `[revert]` lines still place the questions and answers, as before.
- **Without `issue_comments`** in `watchbill.yml` no question or answer is read from the tracker, and `wb status` says so once on standard error only where a plan it reads has no stamp on its ref.
  The questions and answers of a plan whose ref holds a stamp, a commit of `wb plan` or a questions commit are read from the ref all the same, so a project with no `issue_comments` or `issue_comment_bodies` runs a job from the first round of the planner of a plan to `wb accept` (#333).
- **The planner's stamps** (#290).
  For a plan whose acceptance holds, a `[stamp] planner` on the plan's ref that counts, whose `time:` is of the acceptance's second or later, voids it, as a job of its plan does, and the plan is `planned`.
- **Which plans:** those in the flow: a plan whose branch, by the pattern `branch` (local, or at `origin`), holds a commit that the default branch of `origin` does not.
  Git alone says which, from the refs as they are: it writes nothing and fetches nothing.
  The default branch is `refs/remotes/origin/HEAD`, else `main`, else `master`; where none is there, or git cannot list the branches, `wb status` says so and ends with 2.
  The tracker's own program lists the rest.
  A title, which `wb status <plan>` prints, is printed escaped: control characters, line and paragraph separators, bidi controls and the backslash are written as escapes (#167).
- **A plan that is done** is not listed, also when its file is on the default branch.
  Its branch is done when it is merged into the default branch; or when its whole change is one commit on it, found by `git patch-id --stable` of the diff from the merge base to the branch against each commit since the merge base (a squash merge, as a pull request is merged); or when it is a local branch whose upstream at `origin` is gone, as after `git fetch --prune`.
  The limits: a squash whose diff differs from the branch's (a branch not brought up to date with the default branch, or a squash edited at the server) is not found, and the plan stays listed; a plan merged since the last fetch stays listed until a fetch, and a branch that is only on the server shows once it is fetched.
- **The line of a plan:** its number, its branch and, once there is one, its open change from `change_of_branch` as `#<n>`, then the text; where the local branch holds commits that the branch at `origin` does not (or `origin` has none of that name), how many, last in the text: `129  plan-129  #178  accepted, 1 not pushed`.
  No title is printed in the list.
  A branch with no plan's file on it yet has no line.
- **`wb status <plan>`** prints that plan whatever its state, under its heading as the list does, with the hints that go with it and its title (the first line of `issue_address`, escaped) last on its line, then the lines for each acceptance that holds, then `Sessions:` (#284): for each stamp that counts on the plan's ref, oldest first, `  <role> round <n>, <time>, <12 hex digits of the stamp>`, with below it `    ended: …` (the lines of its start on this machine, joined by `; `, or `not known on this machine`, `not yet: its start runs on this machine`, or that it was cut off) and `    came back: …` (the lines of its `back` on this machine, such as `taken: <commit> <subject>`, joined by `; `, or `not known on this machine`; both are the lines of the start, diagnostics, and a note of `refs/notes/watchbill`, which is not signed, changes neither), then `questions open: <names>` where a question is open (in the order they were asked; the list says only how many), then, where an `[answers]` first line names a role (#226), `waits for: <role> (<question>)`, for the newest such answer, as `waits for: tester (54.build.q3)`, unless that role has a stamp on the plan newer than the answer (it has acted since; `person` has no stamp), and `waits for: person (…)` where a person is to act, then `branch: <name> at <12 hex digits>`, the plan's branch and its head, whatever branch is checked out (#299).
  It is a fact about the plan, not a command, and it is read from the comments `wb status` reads already: nothing more of the tracker.
  An answer of 0.10.0, `[answers] 54.build q3`, closes its question and names no role.
  Under it `Worked out from:` and the lines it was worked out from: its stamps, questions and answers, and the branch and files it found.
  A plan that is not in the flow has the line `not in the flow: ...` first.
- **A plan that is done** (#282) is not in the list, not even as a stage.
  `wb status <plan>` prints `Done:` in place of its heading, and what closed it: `merged: into <default branch>`, or the acceptance of the work.
  It also prints one line for each acceptance that holds, by its object: `accepted: the plan's file <12 hex digits> (<who>, <time>)` and `accepted: the work <12 hex digits> (<who>, <time>; not run: <roles>)`.
  Done by a merge is read from git alone: a branch of the plan is there, none holds a commit that the default branch lacks (a merge, a squash, or an upstream gone), one holds a commit after the acceptance that changes a path other than the plan's own files, and the default branch holds the plan's file with an acceptance that holds for it.
  With no branch of the plan left, or with none that holds work, git does not say the change was its, and the plan is not done by a merge.
  A record of the acceptance of the work that is in the default branch beside the file and its acceptance makes the plan done, with no branch needed.
  There is no stage word `Done`: `--stage` knows none.
- **`wb status --stage <word>`** prints only the plans of that stage word, under their headings, for example `wb status --stage built`; `not read` keeps only `Not read`.
  The words are `planned`, `accepted`, `tested`, `built`, `reviewed`, `fixed` and `not read`, matched without regard to case.
  Any other word, the headings of before (`Questions open`, `Needs a person`, `Not planned`) and `done` too, is used wrongly.
- **`wb status --session <hash>`** (#239) says what one session was given, how it ended and what came back, from git alone, offline: it only reads: it writes nothing and asks nothing of the network.
  `<hash>` is the commit of a stamp on a plan's ref, in full or as a unique start of 12 to 64 hex digits, and only a stamp that counts (signed with `start`, of this plan and repository, on a ref that is as `wb` writes it): a hash that is no stamp that counts, or starts more than one object, ends with 1 and says which; a stamp that does not count is refused with why, and none of it is printed; fewer than 12 hex digits, anything that is not hex, a plan or `--stage` beside it, or the flag twice, is used wrongly (2).
  It prints `Stamp, on <ref>, signed by <who>:` with the stamp's lines, `Taken back: by a [revert] marker` where a marker took it back, `Base: <hash>` (the commit it was made from), `Commits` (those whose note in `refs/notes/watchbill` begins with `stamp: <the whole hash>`, newest last, each with its subject; git's `--topo-order` reversed, never time), `Last: <hash> (from a note, which is not signed)` (the newest of them), and `Ended`.
  A listed commit that does not descend from `Base:` has a line `Not from Base: <hash>, a commit that does not descend from Base`: a hint for a person, which decides and counts nothing (a note can name any commit, or be removed, so the list is only what the notes at hand say).
  A commit with an empty subject is listed with its hash alone.
  A note is not signed, so the output says that the list is an index and that nothing counts from it; an object that a note names and that is no commit of this repository is left out and counted, and a session no note names has `Commits: none`, said with the reminder that a note removed or never fetched is not seen.
  More hex digits than a hash has name nothing, so a hash of 41 digits or more in a SHA-1 repository ends with 1.
  It prints hashes, never a command: `git checkout <base>` and `git checkout <last>` are what recover its input and its result.
  How it ended is read from the lines the start left on this machine (#124), the folder whose `stamp` is the stamp's message, printed as diagnostics with their control characters escaped; with none, or two, it says `Ended: not known on this machine`, and a start whose `wb` is gone says it was cut off.
- **A job that changed** (#240).
  `wb status <plan>` says `job changed: …` where the newest job of the plan was read by `issue_text` (its source is that pattern with `{issue}` filled, as `wb plan add --from` of 0.12.0 wrote it, or as `--source` gave it; the plan is the one named `<plan>`, or `<tracker>/<plan>`) and `issue_text` prints other text now, by the hash of the text as a blob.
  A person takes the new text in with `wb add`: `wb status` takes nothing in and writes nothing.
  The list runs no `issue_text`, and a job that the pattern did not read is not looked at.
  A pattern that fails is said on standard error, and the status is the same.
- **What it reads:** the branches with git, the plan's file and its acceptance from the branch with `git show`, never by switching branches, and the comments through `issue_comments` and the change through `change_of_branch`, each once for each issue listed (`issue_address` for one issue, and `issue_text` once for one plan, where it read the newest job of the plan, #240).
  A plan of `wb plan` is no issue, so neither `issue_address` nor `issue_comments` is run for it; `issue_text` still looks at a job read from the tracker (#240, #558).
  Where `issue_address` fails for one plan, the title is left out and said in one line on standard error, the rest is shown, and the status is the same (#558).
  It writes nothing, and asks the network only through those patterns.
- **The exit status:** 0 when every plan could be read; 1 when a pattern failed for a plan (it is listed last, under `Not read`, with why; the others are printed); 2 when it was used wrongly, Watchbill is not set up, or no default branch is found.
- **It is not a dashboard** ([Not goals](#not-goals)): a list in the terminal, of now, for one repository.
  The sessions that run on this machine are for #140.

## Answering the questions

A session asks what only a person can settle on the issue, in one comment for the session (#145).
`wb answer <plan>` shows each open question in full in the terminal and posts the answers in the form the next session and `wb status` read.
The questions and the answers stay on the issue, where the team, the next session and an assessor read them.

A question takes one line on the issue, and the rest is folded under `<details>`, which GitHub and GitLab show closed:

```text
[questions] 54.tester q1 q2
q1: Is a clause that no test may reach left without a test?
<details>

Why it matters: nothing fails if the clause breaks.

1. (tester) Let the tester read the two files of tests.
2. (person) Change the plan's file and accept it again.

Suggested: 1, because the clause needs a check.

</details>

q2: …
```

```sh
wb answer 54                    # each open question, one at a time
wb answer 54 --show             # read every open question in full, answer none
wb answer 54 --suggested        # every suggestion
wb answer 54 tester.q1 2        # one answer, without asking
wb answer 54 tester.q1 2 q3 1   # several answers, in one call
wb answer 54 --suggested q3 2   # every suggestion but the question named
wb answer 54 q3 "only the first command"   # a question of the planner
wb answer 54 --amend tester.q1 2           # amend an answer before the next round reads it
wb answer --change 174          # a change with no plan
```

A choice starts with the role that acts on it, in brackets (#226): `tester`, `coder`, `reviewer`, `fixer`, `planner`, or `person` for a person's own step (any other word in brackets is no role, and the person is asked), such as changing the plan's file and accepting it again.
A choice that changes the plan's file is `(person)`.
So the answer says whose move is next, and `wb status <plan>` says it too ([Where each plan stands](#where-each-plan-stands)).

- **What it shows:** each open question of the plan, in the order asked, with its name, what is unclear, why it matters, the choices and the suggestion, laid out plainly.
  A question is open until an answer names it, as `wb status` reads it, and a question a `[revert]` marker took back is not shown.
  The questions of revision 0.0.8, one `[question] <name>` comment each, are shown and answered the same way.
- **What it asks:** Enter takes the suggestion.
  A number takes that choice; a number that is not one of the choices is asked again.
  Any other text is the answer in words.
  A choice takes the role it names.
  For words, or a choice with no role, it asks which role acts on the question, and Enter takes the role that asked; a word that is no role is asked again.
- **On the plan's ref** (#238).
  For a plan whose ref holds a questions commit, the questions are those of the ref, and `wb answer` needs no `issue_comment_bodies`.
  It says what it will write, then writes one commit for each role on the plan's ref, in the order the questions were asked, signed by the person with the key git signs with (`watchbill.signingkey`, else `user.signingkey` with `gpg.format` ssh), which `.watchbill/signers` of the default branch must hold with the role `answer`; it pushes each to `origin` with no force, and then posts the same text as a copy through `issue_comment`, where `watchbill.yml` has it (else it says that no copy is posted).
  Before it writes anything it ends with 1 where there is no list, the key is not in it with `answer`, git has no signing key, `origin` is not named so where there are remotes, or the ref is not as `wb` writes it.
  A copy that cannot be posted ends with 1 and leaves the commits on the ref.
  `--show` writes nothing, so it needs no key.
  A plan with no questions commit, and a change with no plan, are read and answered at the tracker, as below.
- **What it posts:** first it says on standard error what it will post, then one comment per role through `issue_comment`: `[answers] 54.tester q1>tester q2>person`, the role that acts after each question, then `q1: 2` and `q2: <words>`, a line each.
  A question of 0.10.0 or before, whose choices name no role, is answered as before: `[answers] 54.tester q1 q2`, no role asked and none written.
  Nothing is posted until every question shown has its answer: an input that ends first, or Ctrl-C, posts nothing.
- **`--show`** (#225) prints each open question in full, as it is laid out when `wb answer` asks, the questions apart by one empty line, to standard output, so it can be piped to a pager.
  It asks nothing, posts nothing and writes nothing, and ends with 0; with no question open it says so, as `wb answer` does.
  `wb answer --change <n> --show` does the same for a change.
  With `--suggested`, or with a question and its answer, it ends with 2.
- **`--suggested`** takes every suggestion and names the questions that have none, which stay open.
  A suggestion is posted written out, as `q1: 1`.
- **`<question> <answer>`** answers one question without asking: `tester.q1`, or `q1` for the planner, whose questions are `<plan>.q<n>`.
  The answer is read as at the terminal, and a number that is not a choice is refused with 1.
- **Several answers** (#181): the pairs `<question> <answer>` repeat, and `--suggested` goes with them: the suggestion is taken for every open question the pairs do not answer.
  One `[answers]` comment is posted per role, in the order the questions are named (with `--suggested`, in the order asked).
  It is all or nothing: if any pair names a question that is not open, or a number that is not a choice, nothing is posted and it ends with 1.
  A question named twice, by one word or by two (`q1` and `planner.q1`), is refused with 2.
- **The role in a pair or with `--suggested`:** `<question> <answer>` and `--suggested` ask nothing: the answer takes the role of its choice, and the role that asked where the choice has none or the answer is in words.
- **The plan's file.**
  Where the answer's role is `person`, `wb answer` says after posting that the file is to be changed and accepted again (with `wb accept`) before the role is started again.
  An answer to a role is not said so.
  For a question of the planner the message is that of the planner: start `wb start planner <plan>` again to fold the answer into the file, and accept the file with `wb accept <plan>`, a plan of `wb plan` or a file written by hand; for a change with no plan, that its description is changed.
  It never changes the file.
  A question of 0.10.0 or before, whose choices name no role, says it with the line `changes the plan's file: yes`, as it did.
- **`--amend`** (#553) amends answers that were given, as `git commit --amend` does: `wb answer <plan> --amend <question> <answer>...`.
  It writes a new commit on the plan's ref, signed as an answer is (the role `answer`), with the answers amended alone and a line `amends: <commit>` in its header for each answer commit it takes the place of; the old commit stays where it is.
  The next round of the role that asked is brought the amended answer and not the one it took the place of.
  `wb answer <plan> --show` and `wb log` show both, the old one marked `amended`; `wb status <plan>` marks it too, and `wb status --format json` has the field `amended`, the names of the questions, for a plan that has one (format 1, a field added).
  An answer may be amended until the next round of the role that asked starts.
  After that it ends with 1, names the round that read it, and writes nothing; so it does for a question that is still open (answer it with no `--amend`), and where any one of the pairs is refused.
  A round that read an answer and asked the question again by its own `[questions]` has not used it, and the answer is amended.
  It ends with 2 with no pair, with `--suggested`, `--show` or `--change`, or twice. On a plan whose answers are not on its ref it ends with 1.
  An empty answer is refused with 1.
  Under `--amend` a bare `q<n>` that is no question of the planner names the one asked question of that number, while a plain `wb answer` keeps `q<n>` for the planner; `tester.q1` names it whole.
  A record on the ref that says `amends:` after a round of the role that asked has read the answer amends nothing: `wb status`, `--show`, `wb log` and the next round ignore it as an amendment.
- **No answer with no letter or digit** (#553): words such as `.`, `..`, `...` or only spaces are a slip and not an answer.
  Typed, the question is asked again; as a pair, or amended, it ends with 1 and writes nothing.
- **A change with no plan:** `wb answer --change <n>` reads `change_comment_bodies` and posts through `change_comment`.
- **What it reads:** for a job with no questions commit on its ref, and for a change, the whole comments, through `issue_comment_bodies` of `watchbill.yml` ([The patterns](#the-patterns)).
  Without it, or without `issue_comment`, it is refused with 1, naming the line, and posts nothing.
  For a plan whose ref holds a questions commit, the commits of the ref.
- **The exit status:** 0 when the answers are posted, or no question is open, which it says; 1 when it was refused, the input ended before every question was answered, or a pattern failed; 2 when it was used wrongly or Watchbill is not set up.

## Taking a step back

`wb checkout <plan> <session>` moves a plan back to where a session left it, as `git checkout <commit>` does: nothing is undone and nothing is lost (#366).
Work started from there goes on a new branch, and the later sessions stay where they are, to go back to.
It replaced `wb revert` in revision 0.13.0, which is no longer known: `wb revert` ends with 2 and names `wb checkout`.

- **The session** is named by the hash of its stamp, a commit on the plan's ref, whole or by 7 or more of its first lower-case hex digits, as git names a commit.
  `wb log <plan> --oneline` lists them.
  A prefix that two sessions share is refused with 1, naming both.
- **The end of each session is recorded.**
  After the take-back and the push, `wb start` writes a signed commit on the plan's ref, `[end] <the stamp's hash>`, with `branch:` and `head:`: the branch the take-back left and its head, the last commit taken back, or, for a session that committed nothing, the head it found.
  `wb checkout` reads only these records, never the notes of `refs/notes/watchbill`, which are not signed.
  A session of 0.12.0, or one that did not end, has none, and `wb checkout` of it is refused with 1 and says so.
- **The checkout** is a signed commit on the plan's ref, `[checkout] <the stamp's hash>`, with `plan:`, `job:` and `base:` as a stamp has, pushed as a stamp is.
  `wb checkout` says first what it will write, writes it, and posts its copy through `issue_comment` where `watchbill.yml` has it and the plan posts.
  It moves no branch.
- **What it means:** after it, nothing written after the session counts, for `wb start`, `wb prompt`, `wb status` and `wb accept`: no stamp, question or answer.
  What counts is what counted when the session's end was written, with that session's own questions, needs_person and fixer's answers, which `wb start` writes right after its end.
  Nothing is deleted: the later records stay on the ref, kept, and `wb status <plan>` marks each as after the checkout.
  A later checkout to a session after it brings them back.
- **Where the plan is:** `wb status <plan>` says `checked out: <session> <role> round <n>, on <branch> at <head>`, one line `after it, kept:` for each session kept after it, and `next start:` with the branch the next start goes on, or the new branch it makes and from which head.
  Until that branch is made, `wb status` reads no branch of the plan: the plan's file and its acceptance are those of the new line, which is not there yet, so it says no `accepted:` line and works the stage out from the plan's ref alone.
- **A start on another branch:** after a checkout, `wb start` on a branch that is not the one the plan's ref says, as with `--branch`, is refused with 1: it would run on what the checkout took back.
- **A kept view:** where the take-back keeps the view, the end of the session is not recorded, as what it did is not all on the branch, and `wb checkout` cannot go back to that session.
- **An end counts** only right after its own stamp, with no checkout between them, and only the first end of it: an end written later names no head for the session, and the end of a session still running when a checkout was written would undo the checkout.
- **A new line:** the first `wb start` after a checkout to a session that is not the last of its branch makes a new branch at the head that session left: the pattern `branch` with `-<n>` added, `plan-fixes-2`, then `-3`, the lowest that no record on the ref names and that is no branch here or at `origin`.
  It says so first, makes it with `git branch`, and goes on: the view is made from the new branch, whatever branch is checked out, and the session's commits come back onto it (#299; until then it stopped with 1 and asked for a checkout).
  A branch of that name the person made at that head is taken as it is.
  The start on it runs as any start, and its push is an ordinary one: no branch is ever moved backwards, and nothing is pushed with force.
- **The old line** stays as it is, with its change.
  `wb` says that its change may be closed, and closes nothing; deleting an old branch is the person's, with git or at the git server.
- **Back to a kept line:** `wb checkout` of a session on another line makes that line's branch current again, where that session is the last of it.
- **Everything else follows the branch:** the plan's file, its acceptance and the acceptance of the work are files on the branch, so a line made from before the acceptance is not accepted, and a line made from before a planner round has the plan's file of that time.
  After a checkout, `wb start`, `wb prompt`, `wb status` and `wb accept` read the branch the plan's ref says is current, even where other branches of the pattern are there; `wb accept` on another branch is refused with 1.
- **Refused with 1:** a plan whose work is accepted or merged, a session not on the plan's ref, a prefix two sessions share, a session whose end is not recorded, a plan's ref that is not as `wb` writes it, a checkout that cannot be signed or pushed (as a stamp, WB-BUILD-45, WB-BUILD-52, WB-BUILD-53), and a pattern that ends with anything but 0.
- **A change with no plan:** its stamps are comments, with no commit, so its session is named `<role>.<round>`.
  `wb checkout --change <n> <role>.<round>` posts the comment `[checkout] <role> round <n>` through `change_comment`; after the last `[stamp] <role> round <n>` before it, no stamp, question or answer up to it counts.
  No branch is made.
- **A `[revert]` marker of 0.12.0** is still read as it was: the stamp it names, and every stamp, question and answer after it up to the marker, do not count; a `[revert] planner` counts for nothing.
- **The exit status:** 0 when the checkout is written; 1 when it was refused or the writing failed; 2 when it was used wrongly (no plan or session, a session that is not 7 to 64 lower-case hex digits, an option that is not known, for `--change` a session that is not `<role>.<round>` or a change that is not a plain name) or Watchbill is not set up.
- **Who may check out:** for a plan, whoever can push the plan's ref to `origin` and sign with a key that `.watchbill/signers` of the default branch holds with `start`, as for a stamp; with no list, `wb checkout` of a plan is refused with 1 (#323).
  For a change with no plan, any person who can post a comment.

## Taking it on one role at a time

A team takes Watchbill on one role at a time (#116).
A person can start any role alone, with no step before it: no planner, no plan's file, and for a reviewer or a fixer, no plan.

The first step is reviews only.
A person writes a change as before, checks out its branch, and has it reviewed by a fresh session:

```sh
git switch my-change            # the change's own branch
wb start reviewer --change 174          # posts the stamp on the change and starts the reviewer
```

- The change's description is the spec.
  The reviewer reads it at `change_address`, and says so in a finding when it is empty.
- `requirements` is "what the description of change 174 says the change does", unless `--requirements` is given.
- The stamp's `plan:` is empty.
  `wb` posts it on the change by `change_comment`, with the first line `[stamp] reviewer round 1`, and the round after it from the stamps on the change.
- The branch is the one checked out, unless it is the one `origin/HEAD` names.
  Otherwise give `--branch`.
- With no plan's file, the session may change paths that are not known, so the reviewer starts only with `classed: []` in `watchbill.yml` ([Classed code](#classed-code)).
- For a runner `wb` cannot start, `wb prompt reviewer --change 174 --stamp` prints the stamp to post by hand, and `wb prompt reviewer --change 174` the prompt.

Then the team adds the rest when it is ready:

- **The fixer,** in the same way: `wb start fixer --change 174`.
- **Plans with no file:** the tester, the coder, the reviewer and the fixer are handed out for a plan, and work from the issue's own numbered items.
- **The planner and the acceptance:** once a plan has a file, the chain's gates bind.
  The file must be accepted, and the file and its acceptance committed, before any role of the plan is handed out.
- **The hand-on** from one role to the next always needs the whole chain: an accepted file for every plan.
  It is not built yet: `wb handover` (#88), `wb run` (#183) and the officer (#86).

## The plan's file and its acceptance

A plan has one file, `.watchbill/plans/<plan>.yml`, which the planner writes or a person does ([docs/revision.md](docs/revision.md), point 13).
It lives on the plan's ref, `refs/watchbill/plans/<plan>`, as the entry `file.yml` of its tree, and never on the plan's branch (#404).
A planner round writes it there as one commit `[file] <plan>`, signed with `start`, after the round's stamp, and pushes it with the stamp.
`wb plan edit` writes a person's edit as one commit `[edit] <plan>`, signed with `accept`.
`wb init` and `wb upgrade` add the line `.watchbill/plans/` to `.gitignore`, saying so first, so that a file left behind by a view or by hand is not committed.
It is the project's file, not the revision's: `wb check` does not fail on it.
`wb` reads it through the one loader, so values are plain text, and holds it to this form:

```yaml
issue: '54'
from: <SHA-256 of the issue's text the planner read>
requirements:
  - id: '54.1'
    text: <one requirement>
    source: <where in the issue it comes from>
    guard: <name of an existing test, run as it is>   # only for a clause that already holds
interface: |
  <the names, types and signatures the tests call>
changes: [<paths the change may change>]
reads:
  tester: [<paths>]
  coder: [<paths>]
  reviewer: [<paths>]
  fixer: [<paths>]
existing_tests_changed: [<test names>]
questions: [<what the issue leaves open>]
resources: [<names of the organisation's resources the jobs need>]
```

- Every key is there, in this order, but `resources`, which may be left out (#388).
  A list may be empty.
  A key that is not on the list is refused.
  A requirement holds `id`, `text`, `source` and, if it has one, `guard`, in that order.
- `issue` is the name of the plan, given to `wb accept`; the key keeps its name.
  An ID is unique in the file.
  A path is relative to the root of the repository, has no `..`, and names nothing under `.watchbill/`.

`wb accept <plan>` accepts the file.
It reads it from the plan's ref, names the first fault of form, and refuses while `questions` holds anything, naming them.
It checks the lists ([below](#the-lists-checked-at-acceptance)).
Then it says what it will make, and signs a tag on the commit of the plan's ref that holds the file:

```
$ wb accept 54
wb accept: will make the signed tag refs/tags/watchbill/accept/54/9e107d9d372b on the commit 3f9a1c2e8b7d6a5f4e3d2c1b0a9f8e7d6c5b4a39, with the message:
Accept the issue's file (54)

sha256: 5d41402abc4b2a76b9719d911017c592ae0a1b3c1e2f8d3b0a7c9e4f6d2b8a11
job: none
by: Ada Lovelace <ada@example.org>
time: 2026-11-18T09:30:00Z

wb accept: the plan's file of 54 is accepted.
wb accept: made the signed tag refs/tags/watchbill/accept/54/9e107d9d372b. wb pushes nothing: push it with
  git push origin refs/tags/watchbill/accept/54/9e107d9d372b
```

The tag is the acceptance (#404).
`wb accept` writes no file and commits nothing, so any branch may be checked out, and what is staged stays staged.
Until #404 it wrote `.watchbill/plans/<plan>.accepted` and committed it on the plan's branch; such a file is no longer read.
`wb accept --no-commit` (`-n`) makes the tag and posts no `[accepted]` notice.

`by` is the `user.name` and `user.email` of git, and `time` is UTC.
Without both, `wb accept` refuses.
An acceptance that holds is not made again: `wb accept` refuses with 1.
`wb accept` writes nothing but the tag and asks nothing of the network; `needs` is the team's own command.

A plan's file counts as accepted only while the SHA-256 in its acceptance is that of the file on the tip of the plan's ref, and no planner round, `[file]` or `[edit]` came after the tag.
The function `watchbill::issue::is_accepted` answers that.
One byte changed, and it is not accepted: `wb accept` accepts it again, with a new tag.

What acceptance cannot stop without the project's keys: the hash stops a change after the acceptance, not a false acceptance.
Where a person and the agents share one account, an agent can run `wb accept` itself, or write the `sha256:` line by hand to match a file it changed ([docs/revision.md](docs/revision.md), point 13).
The signed acceptance below stops that where an agent holds no key of the list, and only as far as the clone's default branch can be trusted (see what it does not stop, below).
Without the list nothing is accepted at all (#323).

### The signed acceptance

Trust in git is a signature (#235, point 15).
A person's acceptance is a tag signed with their SSH key, on one exact object, and `wb` checks every signature it relies on against the keys of `.watchbill/signers` on the default branch.
A missing list is refused, never skipped (#323).
The file holds one line for each key, in the form of git's allowed signers file with one option of `wb`'s own:

```text
# The keys of the project: the identity, the roles it may sign as, and the public key.
ada@example.org roles="accept,answer" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI... ada's laptop
```

- **The roles** are `accept`, `start` (a stamp, #236), `handover`, `answer` (#238) and `architecture` (#593): the approval of a change of the architecture model (#579). `wb` signs nothing with `architecture` and asks it of nothing; it knows the role so that the list is read, and so that the check of #579 can ask for it. A key with `architecture` alone is accepted for no other role.
  An identity is one principal, with no pattern, comma, quote or space.
  No other option of ssh-keygen is taken, and a key stands on one line.
  `wb check` reads the file of the working tree and names each line that does not hold, with 1.
- **Read from the default branch only:** `wb` reads the file as the tip of the default branch has it (as `wb status` finds it: `origin/HEAD`, else `origin/main`, `main`, `origin/master`, `master`), so a key added on a plan's branch is not trusted.
  A person adds a key by a change that a person merges.
  A file there that does not hold its form makes every acceptance count for nothing, and `wb status` says why.
- **The tags.**
  `wb accept` makes `refs/tags/watchbill/accept/<name>/<12 hex digits>` on the commit of the plan's ref that holds the plan's file, with the message `Accept the issue's file (<name>)` and the lines `sha256:`, `job:` (the hash of each job of the plan, or `none`), `by:` and `time:`.
  `wb accept` makes `refs/tags/watchbill/finished/<name>/<12 hex digits>` on the commit its record names, with the message `Accept the work (<name>)` and the record's lines.
  The 12 hex digits are the first of the SHA-256 of the text of the acceptance or of the record it is made with; since #404 no file holds either.
  Each says the tag before it makes it, and the command that pushes it: `wb` pushes nothing.
- **Signing.**
  Git signs: `wb` runs `git tag -s`.
  It refuses with 1 before it writes anything where git has no `watchbill.signingkey` and no `user.signingkey`, or has no `watchbill.signingkey` and `gpg.format` is not `ssh`, and names both ways to set a key.
  It then checks the tag as any reader does; where it does not check, it removes the tag and refuses with 1.
- **The check.**
  `wb` checks each signature itself, with `ssh-keygen -Y find-principals` and `ssh-keygen -Y verify`, against the keys that hold `accept`; no setting of git decides.
  An acceptance whose tag is not there, unsigned, signed by a key not in the list, by a key without `accept`, whose signature does not check, or that names other jobs (text taken in after the acceptance) counts for nothing.
  `wb status <plan>` says which under `Worked out from:`, `wb plan show` says `not accepted (<why>)`, and `wb prompt` and `wb start` hand out no prompt of the plan, with 1.
  An acceptance of the work whose tag does not check does not make the job done.
- **Without the file,** nothing that needs a signature counts: no acceptance of a plan's file or of the work, no stamp, no end of a session, no checkout and no marker of `wb revert` of 0.12.0, signed or not; an `.accepted` written by hand is not read at all.
  `wb status <plan>` says once `no .watchbill/signers on <branch>: nothing is signed, so nothing counts`.
  Where the file is committed on the branch checked out and not on the default branch, it says `.watchbill/signers is on <branch>, not on <default>: it counts once it is merged`, or `… counts once it is pushed` where the branch is the local copy of the default branch (`main` and `origin/main`), or `.watchbill/signers is at HEAD, not on <default>: it counts once it is merged` where `HEAD` is detached; where it is only in the working tree, `.watchbill/signers is only in the working tree, not on <default>: it counts once it is committed and merged` (#397). In these three cases `wb` does not read the list, so it cannot say whether a key is in it, and the line on how to add a key is not said. Where it is nowhere, the words are those above.
  `wb accept`, `wb start` of a plan and `wb checkout` of a plan end with 1 before they write anything, naming the file and, where the list is nowhere, how to add a key.
  The same holds where no default branch is found, and where the file holds no key line (`.watchbill/signers on <branch> holds no key`): no tag is made.
  `wb check` ends with 1 where the file is not in the working tree or holds no key line, and `wb prompt` and `wb start`, which run that check, hand out nothing.
  `wb init` does not write the file, as it cannot know a key: its last lines say that it is needed before the first acceptance, and how to write a line of it.
- **What it does not stop.**
  The list is only as good as the default branch of the clone `wb` reads.
  Whoever can write the refs of that clone can move or remove `main` or `origin/main`, and so change the list; a change merged that removes the file makes every acceptance and stamp count for nothing, and `wb status` says so.
  A replace ref (`git replace`) is never followed.
  Where agents can write the clone's refs, the check that counts is the one run on a clone they cannot write.
- **The notice.**
  After a signed acceptance it committed, `wb accept` posts `[accepted] <name>` with the lines `sha256:`, `tag:`, `by:` and `time:` by `issue_comment`, after it says it.
  It ends with the line `commit: <hash>` of the commit that holds the acceptance (#240).
  It is a copy: a post that fails is said, and the acceptance holds.
  `wb` never reads it back.
- **What it needs:** `git` and `ssh-keygen`.
  The package requires `/usr/bin/ssh-keygen` by its path (#323), which `openssh` holds on Fedora and Enterprise Linux 9.

`wb accept` never follows a link: `.watchbill` or `.watchbill/plans` that is a link, or is not a folder, is refused by name, and nothing is read or written through it.
The acceptance is written whole or not at all, to a file of its own in the same folder and then linked to its name.
A plan's file is named by at most 64 letters, digits, `.`, `_` and `-`.
A path of the file that names the root (`.`, `./`) is refused.
What `wb accept` prints of the file is escaped in the same way: control characters, line and paragraph separators, bidi controls and the backslash (#167).
A git name or email that holds `<` or `>` is refused.

### The lists checked at acceptance

A session builds and runs the tests from the files of its lists.
So the lists must hold every file that their files need to build: every header, direct or through another header, and the helpers of the tests.
And no build script is among the files a change may change.
`wb accept` checks both before it writes, from two lines of `watchbill.yml` (#125):

```yaml
build_files: [Makefile, .gitlab-ci.yml, cmake]
needs: 'sh tools/needs {file}'
```

- **`build_files`** is a list of the files and folders the project counts as its build.
  A path of `changes` that is one of them, lies under one, or is a folder that holds one is named, and the file is refused with 1.
  A build script is changed by a person, not by a role.
- **`needs`** is the team's own command, for its own language.
  Filled with `{file}`, it prints, one to a line, the paths from the root of the repository that the file needs to build.
  `wb accept` runs it with `/bin/sh -c`, at the root of the checkout, once for each path of `changes` and of the tester's and the coder's `reads`.
  `{file}` is filled with the path in single quotes, as one word of the shell, so it is written in the pattern without quotes.
  A path it prints must be in `changes` or in the `reads` of each of the two roles that sees the file, or lie under a folder that is.
  One that is not is named, with the role and the file, and the file is refused with 1.
  `./` and `..` in a printed path are worked out from the root, as `cc -MM` prints `src/../include/regs.h`.
  A command that ends with anything but 0 refuses the file, naming the file it was run for.
  Its standard error is the person's.
- **Without `needs`**, the lists are not checked, and `wb accept` says so.
  `build_files` is checked all the same.
  The lists of the reviewer and the fixer are not checked: they read the diff, which the view holds.

For C, `tools/needs` can be built on `cc -MM`, which prints what a file includes, but not the system's headers:

```sh
#!/bin/sh
# Prints, one to a line, the files of the repository that the file $1 needs to build.
# A file that is not C, or is not there yet, needs nothing that can be read.
case "$1" in
  *.c|*.h) ;;
  *) exit 0 ;;
esac
[ -f "$1" ] || exit 0
found=$(cc -MM -Iinclude "$1") || exit 1
printf '%s\n' "$found" | sed -e 's/^[^:]*://' -e 's/\\$//' | tr -s ' ' '\n' | sed '/^$/d'
```

A test is linked from what the view holds.
A function that the code hides, and that the tests need, is a stub: a file of its own, listed in the tester's and the coder's `reads`, and the planner lists it there.
The planner runs `needs` itself before it commits the plan's file, so a list that falls short is found before a person reads it.

The exit status:

- **0**: the file is accepted.
- **1**: it is refused: no file, a fault of form, a question, an acceptance that is there, no git identity, a path of `changes` under `build_files`, a list that leaves out what a file needs to build, `needs` that ends with anything but 0, or a `watchbill.yml` the loader refuses.
- **2**: `wb accept` was used wrongly (no plan, a word that is not known, a name that is not a plan), the folder is not in a git repository, or Watchbill is not set up.

## Installing it

`wb` is one program, built from Rust and a few crates that the distribution packages ([docs/revision.md](docs/revision.md), point 6).
The owner decided this on 2026-11-17 (#20, #34).
Building it on Enterprise Linux 9 needs EPEL, where the crates are.
Installed, it needs `git` and no library of its own.

On Fedora and Enterprise Linux it is an RPM package, installed and removed with `dnf` like any other program:

```sh
packaging/rpm.sh                                                  # builds the package from this checkout
sudo dnf install build/rpm/RPMS/$(uname -m)/watchbill-[0-9]*.rpm      # puts wb in /usr/bin and the revision in /usr/share/watchbill
```

The package also installs a bash completion of `wb` and `watchbill` (`/usr/share/bash-completion/completions/wb`): with `bash-completion` installed, Tab completes the command, the role, the plan (from `refs/watchbill/plans/` of the repository) and the flags, and it runs no `wb`. zsh can load the file with `autoload -U +X bashcompinit && bashcompinit`, then `source /usr/share/bash-completion/completions/wb`.

It also installs a man page of section 1 for `wb` and one for each command: `man wb` lists them, and `man wb-start` says what `wb help start` says, in the form of a page.
The pages are written in roff in [packaging/man/](packaging/man/); nothing is fetched to make them.

The package is built here from a checkout, and dated by the last commit of it: two builds of one commit into the same result folder (the argument of `rpm.sh`, `build/rpm` by default) give the same package.
Another folder gives another `wb`, as the path of the build is in it.
`rpm.sh` needs a git checkout and stops with 2 outside one.
There is no repository to `dnf install watchbill` from yet; the RPMs of each version are on its release (below).
Building needs `rpm-build`, `git-core`, and the Rust of the distribution: `cargo`, `rust` (1.97 or later), `cargo-rpm-macros` and the crates `yaml-rust2`, `sha2` and `lexopt` (`rust-yaml-rust2-devel`, `rust-sha2-devel`, `rust-lexopt-devel`).
In a container image of Fedora, which leaves out the documents of a package, install the packages with `dnf install --setopt=tsflags= …`: a crate includes its `README.md`.
On Enterprise Linux 9 it also needs **EPEL**: `cargo-rpm-macros` and the crates are only there.

```sh
sudo dnf install epel-release                    # Enterprise Linux 9 only
```

With only BaseOS and AppStream the build stops before it compiles anything, and says what is missing:

```
error: Failed build dependencies:
	cargo-rpm-macros is needed by watchbill-0.0.1-1.el9.x86_64
	crate(lexopt) >= 0.3 is needed by watchbill-0.0.1-1.el9.x86_64
	crate(sha2) >= 0.10.9 is needed by watchbill-0.0.1-1.el9.x86_64
	crate(yaml-rust2) >= 0.10.4 is needed by watchbill-0.0.1-1.el9.x86_64
```

The build runs the tests of `wb`.
The package is built for the architecture of the machine, and it installs the program as `wb` and `watchbill`, and the files of the revision under `/usr/share/watchbill/`.
That folder is fixed in the program when it is built.
A build asks nothing of the network: the macros of the distribution point cargo at `/usr/share/cargo/registry`, where the `rust-<name>-devel` packages put the crates, and never at crates.io.
The `.cargo/config.toml` in the tree does the same for `cargo test` run by hand in a checkout.

A pushed tag of a version, such as `0.0.7`, builds the RPMs on Fedora and on Enterprise Linux 9 (`.github/workflows/release.yml`).
When both builds pass, the release of that tag holds the two binary RPMs, the source RPM and `SHA256SUMS`.
Download them from the release of the tag, `https://github.com/<owner>/watchbill/releases/tag/<version>`, and check the ones you downloaded with:

```sh
sha256sum -c --ignore-missing SHA256SUMS
```

To try it without installing anything, from a checkout:

```sh
cargo test                                       # every test of `wb`: needs cargo, rust 1.97 or later
cargo run -- init                                # runs wb from the checkout; the revision is read from share/watchbill/
```

The folder of the revision is fixed in the program when it is built, as the path of the checkout.
After a checkout is moved, run `cargo clean` before building again.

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
What is in a revision: [docs/revision.md](docs/revision.md).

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
`wb` reads the installed one, and with `--from <path>` the one the repository at `<path>` is pinned to, read from its `.watchbill/revision/` (a link is never followed, and the files must give the hash of the line `revision:` of `watchbill.yml`).
Where `wb` runs in a checkout of Watchbill (a git repository whose tree at HEAD holds `share/watchbill/revision/` and `share/watchbill/revisions.txt`), a revision that is neither is read from the history of that checkout:
a version from the first commit that adds its line to `revisions.txt`, whose files must give the hash on the line, and a hash from a commit whose files give it.
Only the history of HEAD is searched, the files are read with `git cat-file`, never from the working tree, and they are held to the same checks as the installed ones.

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

## The name

A watch bill is a ship's posted list of who stands which watch at which station.

## The revision

What a revision is, and each decision behind it, is in [docs/revision.md](docs/revision.md).

## Licence

Watchbill is licensed under the Apache License, Version 2.0.
The text is in [LICENSE](LICENSE) and the holder of the copyright is named in [NOTICE](NOTICE).

## Not decided

- Which standard comes first, and which tools the first adapters are for.
