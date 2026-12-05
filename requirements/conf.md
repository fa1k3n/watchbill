# Confidentiality

Where an assignment may run. The levels and the runners are the organisation's; a project states its own level. What was decided: [docs/revision.md](../docs/revision.md), point 11.

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-CONF-1 | The levels of confidentiality shall be read, as an ordered list of names, from the organisation's file, `/etc/watchbill/organisation.yml`, a path fixed in `wb`: no option and no environment variable changes it. Issue: #11, #93. | T | Implemented |
| WB-CONF-2 | The organisation's file shall name each runner with where its tools run, which model answers, under which agreement, and the highest level it may be given. Issue: #11. | T | Implemented |
| WB-CONF-3 | With no organisation's file, `wb prompt` shall hand out no prompt, name the file it looked for and end with 1. Issue: #11. | T | Draft |
| WB-CONF-4 | The level of a repository shall be the line `confidentiality:` of `.watchbill/watchbill.yml`, and the most restrictive level where the line is missing. Issue: #11. | T | Implemented |
| WB-CONF-5 | A repository whose level is not on the organisation's list shall be refused by name. Issue: #11. | T | Implemented |
| WB-CONF-6 | Levels or runners written in a repository's settings shall be refused. Issue: #11. | T | Implemented |
| WB-CONF-7 | The level of an assignment shall be the higher of the level of its plan and the level of the repository. Issue: #11. | T | Draft |
| WB-CONF-8 | `wb prompt` shall take the runner as `--runner <name>` and refuse when none is named. Issue: #11. | T | Draft |
| WB-CONF-9 | `wb prompt` shall print nothing on standard output, name the level and the runner on standard error and end with 1 when the runner is not cleared for the level of the assignment. Issue: #11. | T | Draft |
| WB-CONF-10 | A runner or a level that the organisation's file does not name shall be refused, with the names it has. Issue: #11. | T | Implemented |
| WB-CONF-11 | An organisation's file with a runner that names no highest level, a level written twice or a key that is not known shall be refused, and the place shall be named. Issue: #11. | T | Implemented |
| WB-CONF-12 | `wb init` shall ask for the level of the repository and propose the most restrictive of the organisation's list, and with no organisation's file it shall write no level and say that no prompt will be handed out. Issue: #11. | T | Draft |
| WB-CONF-13 | `wb prompt --parts` shall add the level in force and the runner to what it prints. Issue: #11. | T | Draft |
| WB-CONF-14 | The levels of the organisation's file shall be listed from the least to the most restrictive, each name once. Issue: #93. | T | Implemented |
| WB-CONF-15 | A runner of the organisation's file may name `planner` with `up_to`, `model` and `effort`, and a `planner.up_to` above the runner's own `up_to` shall be refused, with the place named. Issue: #93. | T | Implemented |
| WB-CONF-16 | A model of a runner's `planner` that is not exact, or an effort that is not known, shall be refused, with the place named. Issue: #93. | T | Implemented |
| WB-CONF-17 | `wb prompt planner` shall refuse, with 2 and the usage, when no `--runner` is given. Issue: #93. | T | Implemented |
| WB-CONF-18 | `wb prompt planner --runner <name>` shall hand out the prompt only when the organisation's file names the runner, the runner has `planner`, and the repository's level is no higher than the planner's `up_to`. Issue: #93. | T | Implemented |
| WB-CONF-19 | When `wb prompt planner` refuses a runner, it shall print nothing on standard output, name on standard error the file, the runner, or the level and the runner's `up_to`, and end with 1. Issue: #93. | T | Implemented |
| WB-CONF-20 | The stamp of the planner shall give `runner` as the runner named, and `model` and `effort` from the runner's `planner`. Issue: #93. | T | Implemented |
| WB-CONF-21 | For the tester, the build, the review and the fix, `--runner` shall be taken without a check, and the stamp shall name it. Issue: #93. | T | Implemented |
| WB-CONF-22 | `wb prompt --parts` for the planner shall add the level in force and the runner. Issue: #93. | T | Implemented |
| WB-CONF-23 | `wb prompt` shall refuse with 2 and the usage a `--runner` that is empty, given twice, or not one plain line: a control character, a line or paragraph separator, or white space at its start or end. Issue: #93. | T | Implemented |
| WB-CONF-24 | A runner of the organisation's file may have `start`, a list of plain words whose only placeholders are `{model}`, `{effort}` and `{prompt}`; the file may name a `default` runner that is one of its runners; anything else there is refused with the file and the place named. Issue: #84. | T | Implemented |
| WB-CONF-25 | A runner of the organisation's file may have `binds`, a list of paths the runner needs for itself, each read-only unless it is marked writable; anything else there is refused with the file and the place named. Issue: #126. | T | Implemented |
| WB-CONF-26 | A runner of the organisation's file may have `local`, written `true` or `false` alone: its tools and its model run on this machine. Anything else there is refused with the file and the place named. Issue: #289. | T | Implemented |
| WB-CONF-27 | `wb` shall take a runner as local only where the organisation's file says `local: true` of it, never from its name or its other fields. Issue: #289. | T | Implemented |
| WB-CONF-28 | Where the check holds, `.watchbill/project/style.md` is neither in the working tree nor in `HEAD`, and no runner of the organisation's file has `local: true`, `wb check` shall say the warning of `wb init` on standard error and end with 0. Issue: #289. | T | Implemented |
| WB-CONF-29 | `wb check` shall not say the warning where `.watchbill/project/style.md` is there, or a runner has `local: true`. Issue: #289. | T | Implemented |
| WB-CONF-30 | `wb prompt` shall take `.watchbill/project/style.md` as `HEAD` has it (#211) into the prompt of every role, after `all.md` and before `<role>.md`, and refuse with 1 one that is not as `HEAD` has it; `wb check` shall judge its placeholders as it judges those of `all.md`. Issue: #289. | T | Implemented |
| WB-CONF-37 | The pattern `branch` with `{plan}` shall name the plan's branch. Issue: #362. | T | Implemented |
| WB-CONF-38 | `wb init` shall write the pattern `branch` as `plan-{plan}`. Issue: #362. | T | Implemented |
| WB-CONF-39 | The pattern `branch` holding `{issue}` shall be refused by name. Issue: #362. | T | Implemented |
| WB-CONF-55 | A runner shall name its provider as `provider:` in the organisation's file; the stamp's `ran:` shall be `<provider> <model>`; and `wb log` shall show what ran on the line of the model, with what was asked beside it where they differ, and a `ran:` of an older stamp as it is. Issue: #339. | T | Draft |
| WB-CONF-56 | Where `--runner` is not given, `wb start` shall use the runner named by `watchbill.runner` of git's config, before the organisation's `default`, and `--runner` shall win over it. Issue: #374. | T | Draft |
| WB-CONF-57 | A `watchbill.runner` that names no runner of the organisation's file shall be refused with 1, naming the setting and where git found it. Issue: #374. | T | Draft |
| WB-CONF-58 | A runner named by `watchbill.runner` shall be held to the clearance of the role and the level as a runner of `--runner` is. Issue: #374. | T | Draft |
| WB-CONF-59 | `watchbill.statusHints` of git's config, where it is set, shall win over `status_hints` of `watchbill.yml` for the hints of `wb status`. Issue: #374. | T | Draft |
| WB-CONF-60 | `color.watchbill` of git's config shall set the colour of `wb`'s output as git's `color.<command>` does, and `--color` shall win over it. Issue: #374. | T | Draft |
| WB-CONF-61 | `wb doctor` shall list each `watchbill.*` setting it reads with its value and where git found it, and warn of each key of the section it does not know. Issue: #374. | T | Draft |
| WB-CONF-62 | No setting of git's config shall pass a refusal of `wb`, raise a limit, clear a runner, add a `reach`, or change `classed`, `build_files`, the session limits or the folder of the revision. Issue: #374. | T | Draft |
| WB-CONF-63 | An adapter shall be a file of the package `watchbill-adapters` under `/usr/share/watchbill/adapters/`, of the organisation under `/etc/watchbill/adapters/`, or of the repository under `.watchbill/adapters/`, and `wb` shall record on the stamp, for each adapter used, its name, the path it was read from, its package and version or the commit it was read from, and the SHA-256 of the bytes run. Issue: #188. | T | Draft |
| WB-CONF-64 | An operation of an adapter shall be run as a list of words with no shell, each placeholder filled as one word. Issue: #188. | T | Draft |
| WB-CONF-65 | The step of an adapter that turns a tool's answer into `green`, `red` or `pending` shall be run with no shell. Issue: #188. | T | Draft |
| WB-CONF-66 | `adapter: github` and `adapter: gitlab` in `watchbill.yml` shall give the same commands and the same answers as the patterns `wb init` wrote for each before #188. Issue: #188. | T | Draft |
| WB-CONF-67 | A pattern in `watchbill.yml` shall win over the adapter's operation of the same name. Issue: #188. | T | Draft |
| WB-CONF-68 | A team's adapter in `.watchbill/adapters/` shall be read through the one loader, and every adapter file not in its form shall be refused with 1, naming its path, by every command that needs an adapter. Issue: #188. | T | Draft |
| WB-CONF-69 | `draft_change` of every adapter shall take the description on standard input, and `wb` shall read the opened change's body by `change_text` and say so where it is not the description it gave. Issue: #188. | T | Draft |
| WB-CONF-70 | An adapter file that misses an operation the declared interface has for a kind it names shall be refused when it is loaded, with 1, naming its path and each operation missing; `wb check` and `wb doctor` shall list each adapter file not in its form, with why, and `wb doctor` shall name each tool an adapter calls and whether it is there. Issue: #188. | T | Draft |
| WB-CONF-71 | `adapter: <name>` shall find the adapter file whose `name` it is, under any file name, in any of the three places; two files with one name shall be refused with 1, naming both. Issue: #188. | T | Draft |
| WB-CONF-72 | An adapter's `implements: interface:` shall be major.minor in quotes; `wb` shall take an adapter whose major it reads and whose minor is no higher than its own, and refuse any other with 1, naming the interfaces it reads. Issue: #188. | T | Draft |
| WB-CONF-73 | An operation of an adapter of a kind not named in its `implements: kinds:` shall make the file not in its form, refused when it is loaded with 1, naming its path and the operation. Issue: #188. | T | Draft |
| WB-CONF-74 | An answer of an operation not in the shape the interface gives for that operation shall be refused and recorded as a fault of the adapter. Issue: #188. | T | Draft |
| WB-CONF-75 | A file of `/usr/share/watchbill/adapters/` whose SHA-256 is not the digest RPM recorded for its path shall be refused with 1, and nothing of it run; `wb` shall run only the bytes it hashed. Issue: #188. | T | Draft |
| WB-CONF-76 | An adapter of `.watchbill/adapters/` shall be read from the tip of the default branch, never from the branch checked out or the working tree. Issue: #188. | T | Draft |
| WB-CONF-77 | `adapter:`, its values and the patterns of `watchbill.yml` shall be read from the tip of the default branch; where the file of `HEAD` differs from it, `wb` shall say so and run the default branch's. Issue: #188. | T | Draft |
| WB-CONF-78 | `wb`'s RPM shall provide `watchbill-adapter-interface` at the interface `wb` reads. Issue: #188. | T | Draft |
| WB-CONF-79 | A name without `/` shall be the package's alone; an adapter of `/etc/watchbill/adapters/` or `.watchbill/adapters/` shall be named `<namespace>/<name>`, each part plain, with one `/` exactly, and one not so named shall be refused with 1, naming its path. Issue: #188. | T | Draft |
| WB-CONF-80 | `wb doctor` shall show, for each adapter of the three places, its name, path, package and version or where else it comes from, interface, kinds, SHA-256 and, for the package's, whether it is RPM's, and the tools it calls with their versions or `missing`; or, for a file not in its form, `refused:` and why. Issue: #188. | T | Draft |
| WB-CONF-81 | `wb doctor --adapters` shall print the name of each adapter that loads, one to a line, and nothing else, and say each file not in its form on standard error. Issue: #188. | T | Draft |
| WB-CONF-82 | `wb check` shall name the adapter that `watchbill.yml` names, and say whether it is there and in its form. Issue: #188. | T | Draft |
| WB-CONF-91 | `start` of a runner shall take the placeholder `{folder}`, filled with the start's folder (#124); any other placeholder that is not known shall still be refused. Issue: #140. | T | Draft |
| WB-CONF-131 | `wb` shall take a runner as local where every resource of its `uses` is `kind: local` and every endpoint of its `reach` is on this machine: `localhost`, or a loopback address, written `<host>:<port>` or `http://<host>:<port>`. Issue: #389. | T | Draft |
| WB-CONF-132 | `wb` shall not take a runner as local where a resource of its `uses` is `kind: shared`. Issue: #389. | T | Draft |
| WB-CONF-133 | `wb` shall not take a runner as local where an endpoint of its `reach` is not on this machine. Issue: #389. | T | Draft |
| WB-CONF-134 | `wb` shall not take a runner with no `uses` as local. Issue: #389. | T | Draft |
| WB-CONF-135 | An organisation's file that holds `local:` on a runner shall be refused with 1, labelled `limit:`, naming the runner and saying to write `uses:` with a local resource instead. Issue: #389. | T | Draft |
| WB-CONF-136 | Where no runner is local by the rule of WB-CONF-131, `wb check` shall say so, and how to make one, in place of the warning of WB-CONF-28. Issue: #389. | T | Draft |
| WB-CONF-137 | The README, under "Confidentiality" and "The code style it finds", shall give the organisation's file with `uses:` in place of `local:`, and say that `wb` cannot tell whether an endpoint on this machine leads elsewhere. Issue: #389. | I | Draft |
| WB-CONF-171 | The README shall say that a shared resource that is also an endpoint of a runner's `reach` is held to both: being booked does not clear it for a level, and being cleared for a level does not book it. Issue: #388. | I | Draft |
| WB-CONF-91 | `start` of a runner shall take the placeholder `{folder}`, filled with the start's folder (#124); any other placeholder that is not known shall still be refused. From: WB-STORY-6. Issue: #140. | T | Draft |
| WB-CONF-131 | `wb` shall take a runner as local where every resource of its `uses` is `kind: local` and every endpoint of its `reach` is on this machine: `localhost`, or a loopback address, written `<host>:<port>` or `http://<host>:<port>`. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-132 | `wb` shall not take a runner as local where a resource of its `uses` is `kind: shared`. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-133 | `wb` shall not take a runner as local where an endpoint of its `reach` is not on this machine. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-134 | `wb` shall not take a runner with no `uses` as local. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-135 | An organisation's file that holds `local:` on a runner shall be refused with 1, labelled `limit:`, naming the runner and saying to write `uses:` with a local resource instead. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-136 | Where no runner is local by the rule of WB-CONF-131, `wb check` shall say so, and how to make one, in place of the warning of WB-CONF-28. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-137 | The README, under "Confidentiality" and "The code style it finds", shall give the organisation's file with `uses:` in place of `local:`, and say that `wb` cannot tell whether an endpoint on this machine leads elsewhere. From: WB-STORY-42. Issue: #389. | I | Draft |
| WB-CONF-138 | `wb` shall take as local a runner with `reach: []` whose every resource of `uses` is `kind: local`. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-139 | `wb` shall not resolve a name of `reach` to tell whether it is on this machine: only `localhost` and a loopback address written as such are. From: WB-STORY-42. Issue: #389. | T | Draft |
| WB-CONF-140 | `wb doctor` shall say an organisation's file that holds `local:` on a runner as a fault, naming the runner and saying to write `uses:` with a local resource. From: WB-STORY-42. Issue: #389. | T | Draft |
