# Working rules

Watchbill: a harness for AI agents in embedded software development, deployed at a fixed revision onto a project that already exists. The command is `wb`. What it is for is in [README.md](README.md), and its goals in [docs/goals.md](docs/goals.md). What a revision is, with each decision behind it, is in [docs/revision.md](docs/revision.md). How a requirement is written is in [requirements/README.md](requirements/README.md).

## The repository

- Only general material. Never a client's rules, flows, names or data, in code, tests or documents.
- It stands alone: no code from another project, and never a client's material. It may name fa1k3n/watchbill-vscode, the extension that shows `wb` in VS Code, and fa1k3n/bosun, which an IT organisation runs for its teams' work with agents, and plan pieces for them. `wb` never needs either: every command works and says the same without them.
- The purpose of `wb`, of the extension and of Bosun, each with its test, is in [docs/goals.md](docs/goals.md#watchbill-its-extension-and-bosun). An issue is held to the purpose of its tool: one that fails the test is moved to the tool it belongs to, or closed. Only the owner changes a purpose (#803).
- A new word of `wb` comes with its entry in [docs/words.md](docs/words.md), in the same pull request.
- Say "supports certification" or "can be assessed", never "certified".
- Documents are short, plain sentences, British spelling (organisation, licence).
- The captain is the person who decides what is built. The agent role that is given issues and hands them on is the watch officer, "officer" for short. An agent is never called the captain.

## The work

- How the work is run (the scope of a milestone, the briefs of builders and reviewers, releases, the limits of the machine) is in [docs/working.md](docs/working.md). Read it before running a piece or a milestone.
- Each piece of work is an issue, and the issue is the spec: build what it says, and write any deviation into the issue before or with the code.
- A story is written for people and has no Run line. A child (a sub-issue of one story) starts with its Run line: the model, the effort, and what it needs that a session cannot do alone. Read it first. If the session's model differs, say so before starting.
- A child planned with `wb` keeps in its Run line only what `wb` cannot know: what the session needs from a person. Its plan (rows, tests first, files to start from) is in the repository, written by the planner and accepted with `wb accept`: the plan's file `.watchbill/plans/<plan>.yml` and its acceptance `.watchbill/plans/<plan>.accepted` are on the plan's branch, and its jobs on `refs/watchbill/plans/<plan>`. Read it with the issue. The model and effort of each role come from the runners and the rule table; a plan names a tier (#403), never a model or a runner.
- Every issue carries an area, `product` or `internal`, and a product issue one type, `defect`, `enhancement` or `feature`; an internal issue carries `defect` where it mends a fault, and no type otherwise. The type is held to the rows: a defect fails a row, an enhancement changes one, a feature adds one. The area and the type are labels apart ([docs/words.md](docs/words.md), #644).
- An issue that is neither a story nor a child (a defect a review finds, a piece of the process such as #400) is written as a child. An open issue keeps its old Run line, "depends on" included, until it is rewritten when next taken up.
- What an issue depends on is the tracker's links: sub-issues for a story's children, "blocked by" between children. An issue is started only when the issues it is blocked by are closed.
- `wb` is built with a `wb` installed by `dnf` from an RPM built from a fixed revision of `main`, never with the branch being built. The revision moves forward only by someone's choice, and the one before is kept to go back to.
- Tests first, from the issue's list, with Rust's own test harness (`cargo test`). No test crate. Every new test is red before the code. A test that does not compile because the code is not there yet is red.
- The acceptance tests of a story are apart from the code: Robot Framework, in `acceptance/`, from Fedora's packages, with keywords in Python that run `wb` as a process. Each carries the tag `story-<number>`, and `ongoing` while what it tests is not built (#506). The owner decided this on 2026-12-01.
- A change reaches `main` only through a pull request, from a branch `issue-<number>-<words>`. Documents too.
- The review is a fresh session, one model level above the one that built the change (haiku, sonnet, opus, fable). It starts from the issue and the diff, never from the author's summary. It is a review on GitHub by the agents' account, fa1k3n-bot, with the state Comment: each finding a comment on its line, or, where it has no line, in the review's text, and the review's text says what was looked at (#683). For a piece built as a plan of `wb`, the round `wb` posts for the reviewer, `[reviewer] <plan> round <n>`, which `adapter/github_review.py` posts as a review by fa1k3n-bot, is the review, and the fixer's `[fixer] <plan> round <n>` is the author's answer (the owner, 2026-12-06, #675). A piece built at the top level is reviewed by the owner.
- A pull request is opened as a draft and stays one while the agents' review goes on: the review, the answers to it, and the second look. A piece that the owner alone reviews is opened ready.
- The author answers every finding with a fix or a reason: in a reply in the finding's thread, or, for a finding in the review's text, in one comment on the pull request. The reviewer then takes a second look, at the new commit, as a review of its own, and resolves each thread it accepts. There are at most two looks. Where the second look still finds something that blocks, its review has the state Request changes: the pull request stays a draft and waits for the owner, and only the owner allows a third look, by a fresh reviewer, or dismisses the review (#589, #683). The bot approves after it only with the owner's word.
- When the second look finds nothing that should block, the session that runs the piece marks the pull request ready for review, and the agents' account, fa1k3n-bot, approves it, the approval's text saying the commit it holds for, what was run, and what is left open. `main` needs that approval before a merge. A push after it dismisses the approval and puts the pull request back to draft until it has been looked at again (#589).
- The session that wrote a change never merges it. The owner merges, with a squash, and only a pull request that is ready, never a draft.
- An existing test is changed only when the issue says so, and the pull request names each one.
- Stage files by name, never all at once.

## The extension

- The line between `wb` and the extension is the JSON forms (`--format json`). They are plumbing: each line carries `"format":<n>`, a field may be added, and a field changed or removed needs the next format, which the owner decides.
- The tests of each JSON form write example files to `tests/golden/<command>/` (#387). The extension reads these files and nothing else of `wb`. A change to them is a change to the contract, and the pull request says so.
- `wb` records, and reports what holds now and the history of one job. What adds up over time for people to look at (waits, utilisation, a feed of every job) is the extension's. What adds up over time to feed a rule `wb` enforces or suggests (a tier at the acceptance, an escalation after red rounds) is `wb`'s: worked out from the records when the rule is decided, and never kept. An issue that would move this line names the goal or non-goal it touches, and the owner decides.
- An issue raised for the extension says so on its Target line.

## The code

- Rust, edition 2021, for the Rust that Enterprise Linux 9 packages (1.97) or later. The owner decided this on 2026-11-17 (#20); before that `wb` was written in Python.
- `wb` is built from the standard library and crates the distribution packages. A crate is taken where it does most of a job `wb` needs; where `wb` would use only a minor part of it, the lines are written instead. A crate is added to the list below by the issue that first needs it, and the owner agrees. The owner decided this on 2026-11-17 (#34).
- The crates of `wb`, each with what it is for:
  - `yaml-rust2`: reading YAML
  - `sha2`: SHA-256
  - `lexopt`: reading the command line; `wb` writes every word itself
- The crates come from the distribution's packages: Fedora's own repositories, and EPEL on Enterprise Linux 9. Nothing is fetched from crates.io, and a build asks nothing of the network. No `Cargo.lock` is committed: the versions are the distribution's.
- Installed, `wb` needs `git` and no library of its own.
- Every YAML file is read through the one loader in `wb`: only plain values are built; a key written twice, a tag, a merge key and an alias are refused; a value is held to the type its field asks for ([docs/revision.md](docs/revision.md), point 6).
- The folder that holds the files of the revision is fixed when `wb` is built. No option and no environment variable changes it when `wb` runs.
- `wb` is installed with `dnf` from an RPM ([packaging/](packaging/)). Nothing in the code or the texts assumes another way.
- Every exit status means the same in every command: 0 it holds or it is done, 1 it does not hold or it was refused, 2 the command was used wrongly or the repository is not set up.
- A new need is met by a flag of a command that is there. A new command is added only where no command fits it, and its issue says why.
- There is no general `--force`. A check is passed only by a flag that names what it passes and passes that alone, as `--ignore-local` passes a local change for reads only (#172).
- A flag that makes a list prints the list alone, one item to a line, with no other words, so that a script can read it (as `wb view --in`, #209).
- A flag takes the word git uses for the same meaning, and its short form where git has one (`--quiet`, `-q`; `--dry-run`, `-n`). Where git has none, the word docker uses; where they disagree, git's. A flag with no likeness in either is named for what it does. The owner decided this on 2026-11-23 (#280).
- A command that only reads writes nothing. A command that writes never writes over a file that is there, and with `-n` says each thing it would write and writes nothing.
- What `wb` prints reads as git's output. A command that writes says in one line what it wrote, as `git commit` does; with `-n` or `-v` it lists each thing it would write or wrote. A list stands under a heading, one item to a line, as `git status` lists files, and a hint is in brackets: `(use "…" to …)`; a flag that makes a list for a script still prints the list alone. The JSON forms and `--porcelain` are plumbing, and keep their own rules. A word is git's where git has one for the same meaning. The owner decided this on 2026-12-06 (#645).
- What `wb` prints at length (a plan, a question, a session) reads as a man page: headings, the text wrapped to the terminal and indented under them, labels in brackets such as `[Suggested]`, and git's pager when it is more than a screen. `--raw` gives the stored form (#645).
- `wb` asks nothing of the network unless the command is about a system on the network.
- No new read of a tracker or a change in `wb`: what comes from one enters as text, by the person or their own tools (#846). The owner decided this on 2026-12-15.
- What a team programs itself meets `wb` as a process: text on standard input and output, and the exit status. There is no API inside `wb` for it.

## Requirements

- Every behaviour of `wb` has a row in `requirements/`, and its ID is `WB-<AREA>-<number>`.
- The name of a test carries the ID of the requirement it covers: `test_WB_INIT_2_…`.
- A session sets a row to Draft when the issue is written and to Implemented when the piece is built. Only a person sets Verified.

## Safe defaults

- The program refuses, never a model: what a rule can decide is decided by code.
- Agents never merge.
- Where a level, a class or a runner is not given, the most restrictive applies.
- No state is kept, only data. A record is written once and never changed; what holds now (a stage, a holder, a queue, a wait) is worked out from the records each time it is asked. The owner decided this on 2026-11-28.
