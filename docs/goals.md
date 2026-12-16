# Goals

What Watchbill is for, its goals and where each stands today, what it is not, and what was cut or is not decided.
Those who decide what Watchbill is read and change this page; an assessor reads it with [rules-held.md](rules-held.md).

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
  A view is not a barrier against sending: the files in it go to the model of its runner ([What still leaks](view.md#what-still-leaks)).
- **Assessment.**
  The prompts and the rules are one pinned revision in the repository, the same on every machine and checked by hash.
  That is what the assessor reads.

Not all of this is built.
[Where it stands](#where-it-stands) says what holds today.

Watchbill is set up in an existing repository with one command, and uses the tracker, the git server and the CI the team already has.

## Watchbill, its extension and Bosun

Each of the three has one purpose. An idea that fails the test of the tool it is meant for belongs to another of them, or to none. The owner decided these on 2026-12-13; only the owner changes them.

- **`wb` ([fa1k3n/watchbill](https://github.com/fa1k3n/watchbill)), for the team: the rules of the work, on this machine.**
  AI agents can work under a standard because roles, confidentiality and assessment are enforced by a program and recorded in git, in the repository on this machine.
  It enforces the team's revision and the organisation's policy (`/etc/watchbill/organisation.yml`).
  It reaches outside only to read a job in and to push its own records.
  It never schedules, queues or waits, never knows another machine, never notifies, never acts for a person, and infers no process.
  *Test: is it a rule of the work, a record of it, or what holds now, here?*
- **The extension ([fa1k3n/watchbill-vscode](https://github.com/fa1k3n/watchbill-vscode)), for the person at this machine: `wb` at their desk.**
  It shows what `wb` says holds and what waits for the person, and runs `wb` commands for them.
  It decides nothing, reads nothing of `wb` but its JSON forms, and knows nothing beyond this machine: a host's launcher it knows only through `wb`.
  *Test: does `wb` already say it here, and does the extension only show it or run `wb`?*
- **Bosun ([fa1k3n/bosun](https://github.com/fa1k3n/bosun)), run by the IT organisation and used by its teams' people.**
  It decides where and when jobs run on the organisation's machines (queues, slots, backends, resources); connects the services the work comes from and goes to (trackers, the forge, notifications); gives each person a view of their own jobs across every repository and machine (progress, place in the queue, what waits for them); and provides a First Mate that acts for a person while they are away, within the limits the organisation allows.
  It holds no rule of the work, and never decides what a person must: an acceptance, a signature, a merge.
  *Test: is it something the IT organisation provides, or a person's view of their own jobs in it, and does it leave every rule to `wb`?*

`wb` never needs the extension or Bosun: every command works and says the same without them.

## Goals

1.
   **It fits the team's workflow, not the other way round.**
   Agents work in the tracker, the git server and the CI the team already has, by the team's own conventions.
   Nothing is replaced.
   What Watchbill holds fixed is stated in one place: the roles, their order, their prompts and their rules ([docs/revision.md](revision.md)).
2.
   **Everyone can read exactly what the agents are told.**
   Each role's instructions are fixed and versioned, the same on every machine.
   What a team adds of its own is in the repository beside them.
3.
   **The rules are enforced, not requested.**
   Where a rule can be checked, software checks it and stops what is not allowed.
   Where a rule cannot be checked, that is said.
4.
   **People keep the decisions that are theirs, and only those reach them.**
   A person decides what is built, accepts the reading of it before work starts, and merges the result.
   An agent does none of these.
   What a rule or the written record can settle never reaches a person.
   What does reach one says what is decided, why it comes up, and what each choice means, in the person's words.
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

### When it works

A team takes an issue from its text to a merged change, and a person only accepts what is to be built, starts each role or has the team's own script start it, answers questions and merges.

### Where it stands

An issue that changes a verdict changes its row.

| Goal | Today | What will hold it |
|---|---|---|
| 1. Fits the workflow | Partly: any tracker and git server with a command line, by a pattern the team writes. `wb init` writes the patterns for GitHub and GitLab only. The CI and the requirements tool are names and nothing more. `wb` installs on Fedora and Enterprise Linux only | |
| 2. What the agents are told | Held for what `wb` hands out: the pinned revision, `wb check`. `wb start <role>` posts the stamp and starts the session with that prompt itself. A session started by hand is the word of the one who started it, and so is the effort of a runner whose `start` cannot set it | |
| 3. Rules enforced | Partly: held for unattended starts, as `docs/rules-held.md` lists. At a terminal, the pinned revision, the acceptance, the planner's runner and the placeholders are checked in code. What a session of a plan with an accepted file reads and changes is held by its view, and what the planner and a role with no plan's file change by theirs (#202). No other limit of the rule table is | #28 names each limit and what holds it; then the pieces #28 writes |
| 4. People keep the decisions, and only those reach them | Partly: `wb accept` asks for a person's word, signed by a key of `.watchbill/signers` (#235), which a session in a view cannot reach. That an agent cannot merge rests on the git server's settings, which are the organisation's. What `wb` checks in code it refuses without asking a person; at a terminal some limits of the rule table, such as the rounds of review, are left to the person (`docs/rules-held.md`). A role is told to ask with what is unclear, why it matters, the choices and a suggestion, not yet in the person's words, and `wb` does not check it. That a role asks only what the record leaves open rests on its prompt | Signed records rebuilt from git (#496). The form of a question (#732) |
| 5. Duties separated | Partly: the rule table says it, and the stamps say which session held which role | #493: each role's end a signed record, and every gate refused by `wb start` |
| 6. Sees only the code it needs | Partly: a session that `wb start <role>` starts for a plan with an accepted file runs in a view, in bubblewrap. It sees the paths of its lists and no history, and its commits come back only where `changes` allows ([The view](view.md#the-view)). `wb accept` checks that the lists hold what each file needs to build, by the team's own command `needs` ([below](plans.md#the-lists-checked-at-acceptance)). The planner and a session for a plan with no file run in a view of every file of `HEAD`, with no history (#202). A session started by hand sees the whole checkout. What still leaks is [said below](view.md#what-still-leaks) | No issue yet for a session started by hand |
| 7. Code goes only where allowed | Partly: checked for the planner. A session in a view reaches only the endpoints its runner's `reach` names ([The network of a view](view.md#the-view)) | The other roles, #11. No issue yet for a local model for them |
| 8. Starts small | Held: `wb start <role>` starts any role alone, for a plan with no file, and a reviewer or a fixer of a change with no plan, and posts the stamp on the plan's ref or the change ([one role at a time](status.md#taking-it-on-one-role-at-a-time)) | |
| 9. Starts strict, opens up | Not yet: one level for the whole repository, and no level given means the strictest | #11, #65, and a level for each path, which has no issue yet |
| 10. Shown to an assessor | Partly: held for unattended starts, as `docs/rules-held.md` lists: what the agents are told can be read, and where each rule is held. At a terminal the rule table says more than the program enforces | #28 |
| 11. Needs no other product | Held: one RPM, `git`, and a build with the network off | |

### Not goals

- Orchestration.
  `wb` starts one session when asked. A person or the team's own script decides which comes next.
- Reports.
  git is the store of `wb`'s records ([point 15](revision.md#15-identity-history-and-trust)), and a report of them is for the team's own tools or a recorder.
- A backlog or priorities.
  What is built next, and in which order, is a person's.
  A job is only an input of a plan, never a backlog.
- Assignment of work to people, and discussion.
  Those stay at the tracker.
- Posting to the tracker as a bot.
  What `wb` posts, it posts as the person who runs it, never as the organisation's bot.
- A dashboard.
- A model or an agent of its own.
  Watchbill ships neither.
- Deciding what is built.
  That is a person's.
- Scheduling.
  `wb` records the resources each session used.
  It never refuses a start for a resource another session holds, and never waits or queues, counts capacity or books.
  A person or a scheduler decides who goes, and runs `wb` as a process.

### What #633 cut

The owner decided on 2026-12-05 and 2026-12-06 (#633) what `wb` is, and cut, moved or narrowed these pieces for it.

- Closed as not planned: `wb run` (#183, with `wb handover`, #88, folded into it), the officer (#86), the listener (#85), holding a plan (#533), sessions out of sight (#140), the refusal of a held resource (#391), renaming a job (#517), posting to the tracker as the bot (#480, #483, #484, #485), acting on a requested review (#616, to be this repository's own), and an estimate of a session's time (#360, to the extension).
- Moved to 2.0.0: the tiers (#403, #463, #339), the person's settings in git's config (#374) and `wb doctor --bench` (#361).
- Rewritten or narrowed: a job only in a plan (#518, #520, #521), the tests split, with the dependencies in the view kept and `wb` running the tests cut (#449), the meters, one live line at most (#359), what `wb answer` says next (#443), the pieces that rest on `waits_for` (#530, #543), the completion (#555), and the stories of the roles and their gates (#493), of planning with no officer (#492), of hardware resources, recorded only (#498), and of usage, with the tiers at 2.0 (#499).
- Out of their milestones: the architecture as code (#575, #609, this repository's own), and `wb` in layers (#582, #608, #610 to #614), which wait for the cuts.
- New, for code that had no issue: `wb check --architecture` cut (#652), `word.rs` cut (#653), `wb init --survey` cut (#654), a job only inside a plan (#655), the readers of old formats cut (#656), one `wb clean` (#657), watchdog, push, checkout, compare and hooks demoted (#658), `answer` and `brought` without the tracker formats (#659), and this account (#660).

### Later

- Hardware in the loop: tests that run on the real device.

## Not decided

- Which standard comes first, and which tools the first adapters are for.
