<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
    <img src="docs/logo-light.svg" width="96" height="96" alt="The mark of Watchbill: a grid of three by three rounded squares, the diagonal filled in another colour">
  </picture>
</p>

# Watchbill

[![CI](https://github.com/Fa1k3n/watchbill/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Fa1k3n/watchbill/actions/workflows/ci.yml)
[![Eight bells (1.0)](https://img.shields.io/endpoint?url=https%3A%2F%2Ffa1k3n.github.io%2Fwatchbill%2Fstories%2Fpills%2F1.0.0.json)](https://fa1k3n.github.io/watchbill/stories/) [![Failing](https://img.shields.io/endpoint?url=https%3A%2F%2Ffa1k3n.github.io%2Fwatchbill%2Fstories%2Fpills%2Ffailing.json)](https://fa1k3n.github.io/watchbill/stories/) [![CC (status)](https://img.shields.io/endpoint?url=https%3A%2F%2Ffa1k3n.github.io%2Fwatchbill%2Fstories%2Fpills%2Fcc-status.json)](https://github.com/Fa1k3n/watchbill/blob/main/ci/complexity/README.md)

A harness for AI agents in embedded software development, deployed at a fixed revision onto a project that already exists.

**Status: 0.14.1. Built: `wb init`, `wb check`, `wb doctor`, `wb upgrade`, `wb plan`, `wb prompt`, `wb accept`, `wb status`, `wb view`, `wb log`, `wb answer`, `wb clean`, `wb revision`, `wb compare` and `wb start`.
A person, or the team's own script, starts each role: `wb` hands no work from one role to the next (#633).**

## What it is

Watchbill lets a team use AI agents on code that is built under a standard, or that may not leave the premises.
It splits the work into roles: planner, tester, coder, reviewer and fixer.
Each role has a fixed prompt, the same on every machine, and the program refuses what a role may not do.
A person decides what is built, accepts the plan before work starts, and merges the result.
No agent checks its own work, and no agent merges.

It is one command, `wb`, set up in a repository that already exists.
It uses the tracker, the git server and the CI the team already has.

## Who it is for

A team that builds software under a standard, such as IEC 62304 for medical devices or ISO 26262 in automotive, or under rules about which source code may leave the premises.
AI agents give such a team three problems, and Watchbill answers each:

- **Roles.**
  The standard says who may specify, implement, verify and release.
  One agent session does all four unless something stops it.
  In Watchbill each role is a session of its own, and the program checks the limits of each.
- **Confidentiality.**
  A hosted model sees every file its agent opens.
  In Watchbill a session works in a view: a folder with only the files its work needs, and none of the history.
  The organisation says which models may see which code.
- **Assessment.**
  An assessor asks what the agents are told, and what stops them doing anything else.
  In Watchbill the prompts and the rules are one pinned revision in the repository, checked by hash, and [docs/rules-held.md](docs/rules-held.md) says where each rule is held.
  A team's process with Watchbill in it can be assessed.

Not all of this is built yet: [where it stands](docs/goals.md#where-it-stands).

## Goals

1. It fits the team's workflow, not the other way round.
2. Everyone can read exactly what the agents are told.
3. The rules are enforced, not requested.
4. People keep the decisions that are theirs, and only those reach them.
   A person decides what is built, accepts the reading of it before work starts, and merges the result.
   An agent does none of these.
   What a rule or the written record can settle never reaches a person.
   What does reach one says what is decided, why it comes up, and what each choice means, in the person's words.
5. Duties are separated.
6. An agent sees only the code it needs.
7. Code goes only where it is allowed to go.
8. A team starts small.
9. A team starts strict and opens up as it learns.
10. The process can be shown to an assessor.
11. It needs no other product.

Each goal in full, what it is not, and where each stands today: [docs/goals.md](docs/goals.md).

## One piece of work

It starts from a repository that is set up, with each person's signing key listed ([Installing it](#installing-it)).
A job is the text of what is to be built, such as an issue.
A plan groups one job or more, and is the unit of work.
This is one plan, from a job to a merged change:

```sh
wb plan -b fixes --from github 14   # take issue 14 into a new plan, "fixes"
wb plan list                        # the plan's hash, say 3f2a9c81d0b4
wb start planner 3f2a9c8            # a session writes the plan's file: the tests and the files to work in
wb plan show 3f2a9c8                # a person reads it
wb accept 3f2a9c8                   # and accepts it, signed with their key
wb start tester 3f2a9c8             # the tests, written first, on the branch plan-fixes
wb start coder 3f2a9c8              # the code, until the tests pass
                                    # its last lines print the two commands a person runs next:
git push origin plan-fixes          # this pushes the branch, and the next opens the change as a draft
gh pr create --repo example/brake-controller --head plan-fixes --draft --fill --body-file -
wb start reviewer 3f2a9c8           # a fresh session reviews the change
wb start fixer 3f2a9c8              # and another answers the review
git push origin plan-fixes          # a person pushes its fixes, as its last lines say
wb status                           # where each plan stands, and what waits for a person
wb accept 3f2a9c8                   # a person accepts the work
```

`wb` pushes no branch and opens no change: a person runs the two commands `wb start coder` prints, and the push again after the fixer.
The command that opens the change reads its description on standard input: paste the text the coder's session wrote, which `wb` prints after the commands, and end it with Ctrl-D on a line of its own.
It is shown here for a repository on GitHub: `wb` takes it from `draft_change` in `.watchbill/watchbill.yml`, which `wb init` writes for GitHub and GitLab, and you add for another git server ([The patterns](docs/sessions.md#the-patterns)).

Then a person marks the change ready and merges the branch through the git server, as for any change.
Each `wb start` checks the plan, posts a signed stamp of what the session is told, and starts the session in its view at the person's terminal.
A session that has a question stops, and a person answers it with `wb answer`.

A team can also start small: `wb start reviewer --change 174` has a fresh session review a change a person wrote, with no plan ([one role at a time](docs/status.md#taking-it-on-one-role-at-a-time)).

## Installing it

`wb` is an RPM package for Fedora and Enterprise Linux 9, installed with `dnf`.
There is no repository to install it from yet: take the RPM of a version from its [release](https://github.com/Fa1k3n/watchbill/releases), or build it from a checkout, with the packages [Installing it](docs/setting-up.md#installing-it) names (and EPEL on Enterprise Linux 9):

```sh
packaging/rpm.sh
sudo dnf install build/rpm/RPMS/$(uname -m)/watchbill-[0-9]*.rpm
```

Then, in the repository, set it up and check it:

```sh
cd brake-controller
wb init           # asks a few questions, then writes .watchbill/
wb doctor         # checks this machine
wb check          # checks the set-up
```

Before the first `wb plan`, each person's signing key goes in `.watchbill/signers` on the default branch, and git is set to sign with it: `wb` signs each record it writes, and refuses where it cannot ([Before you start: signing](docs/setting-up.md#before-you-start-signing)).

## Read on

- [Goals](docs/goals.md): what Watchbill is for, its goals and where each stands, what it is not, and what is not decided.
- [Setting it up](docs/setting-up.md): installing, signing, `wb init`, checking the set-up and the machine, a remote machine, upgrading.
- [Plans](docs/plans.md): taking a job in, grouping jobs into a plan, the prompt of an assignment and confidentiality, the plan's file and its acceptance, when a plan is done.
- [Sessions](docs/sessions.md): `wb start`, what it checks, the runner, the stamp, the patterns of `watchbill.yml`, classed code, starting a role from CI.
- [The view](docs/view.md): the folder a session works in, its network, a runner's hooks, and what still leaks.
- [Following the work](docs/status.md): `wb status`, answering questions, taking a step back, one role at a time.
- [The commands](docs/commands.md): every command by group, the rules they all keep, the revision, each role's purpose, comparing revisions.
- [The words](docs/words.md) of `wb`, and how each is like git.
- [The revision](docs/revision.md): what a revision is, and each decision behind it.
- [Where each rule is held](docs/rules-held.md), for an assessor.
- For those who work on Watchbill itself: [how the work is run](docs/working.md), [the map of the code](docs/map.md), and the [requirements](requirements/README.md).
- At the terminal, `wb help` lists the commands, `wb help <command>` and `man wb-<command>` give one command, and `wb help <role>` one role.

## The name

A watch bill is a ship's posted list of who stands which watch at which station.

## Licence

Watchbill is licensed under the Apache License, Version 2.0.
The text is in [LICENSE](LICENSE) and the holder of the copyright is named in [NOTICE](NOTICE).
