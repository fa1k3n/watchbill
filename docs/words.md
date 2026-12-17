# The words of `wb`

The words `wb` and its documents use, one line each, and how they are like git. A command that is not built yet is marked with its issue, as `wb help` marks it. The manual says what each does: [the README](../README.md) and the parts it links in `docs/`.

## The words

- **Revision:** the version of the package and the hash of its files (role prompts, rule table, model table). What a repository is pinned to ([revision.md](revision.md)).
- **Manifest:** `.watchbill/revision.sha256`, the hash of each file of the revision.
- **Role:** planner, tester, coder, reviewer, fixer, each named for the one who does it. A fixed prompt and a row of limits in the rule table. Until 0.13.0 the coder, the reviewer and the fixer were `build`, `review` and `fix` (#406): what was written under those names is not read as the new (#656), and `wb` takes them on no command line.
- **Build:** the compile and link, with the team's own checks among them, usually run in CI. Not a role: the role that makes code is the coder (#406).
- **Purpose:** the first line of a role file, `purpose: <one sentence>`, which `wb` reads and leaves out of the prompt (#370).
- **Session:** one run of an agent in one role: what a start makes.
- **Runner:** the tool and model a session runs with, named and cleared in the organisation's file. Its `start` is the command, and its `unattended` the command of a start with no person present (#788).
- **Tier:** how capable a model a job needs, named in a plan, never a model or a runner. The runners and the rule table give the model. Planned: `wb accept` is to suggest one from what can be counted, the person sets it, and records raise it, never a model's word. Not built (#403, #400).
- **Resource:** what a session needs besides a model, named in the organisation's file under `resources`, with `kind: local` or `kind: shared` (#388). A local one may say `exclusive`; what that means is #391's. `wb` is a client of resources and never their scheduler: it counts no capacity, keeps no queue, measures no wait and books nothing (#382). A shared one is anything used by more than one person or machine: a person or a scheduler gives it to the session. The stamp of a start names each resource the session takes, by its name in the organisation's file, on the line `resources:`.
- **`uses`:** the resources a session on a runner takes, a list of names on the runner in the organisation's file (#388).
- **`resources` of a role or a plan:** the resources a session needs, by role in `watchbill.yml` and for a plan's jobs in its plan's file (#388). A session takes its runner's `uses` and its role's and its plan's `resources`, together, each once; a name the organisation's file does not name is a limit of `wb start`.
- **Hold:** a record that a session holds an exclusive resource of this machine, and **release**, a record that it let it go. Both are records, with no state kept: who holds is worked out from them, and a hold whose session no longer runs on this machine counts no more, as a stale lock. A second start that needs a held resource is refused at once, naming the holder; it never waits. Unlike a plan's hold (`wb plan hold`), it is taken by `wb start` and ends with the session. Not built (#391, #382). A lease, with its end time, is not a word of `wb` before #615.
- **Level:** how confidential code is. The organisation's to set.
- **Classed code:** paths that need a person as verifier.
- **Job:** a piece of text that a plan executes, taken in only into a plan, by an intake of `wb plan -b` (#655), and named by its hash, or a prefix of 7 hex digits or more that one job alone has; a job has no name of its own. From #364 to 0.13.0, `wb add` took a job in to a store of its own, `refs/watchbill/jobs/<hash>`, with a name as a ref beside it, `wb add -e` put a new job in the place of one and `wb rm` took one out: these went with #655, and `wb status` lists a ref left there under Not read, with how to take its text into a plan. Until 0.13.0 `wb plan add` took a job in (#234).
- **Intake:** one taking-in of a text into a plan by `wb plan -b <plan>` with `-F`, `-m` or `--from` (#520): a signed commit on the plan's ref whose tree holds the text at `jobs/<hash>`, with the trailers `Source:`, `Level:` and, for `--from`, `From:`. The same text again, from another source or at another level, is a second intake of the same job, and the job's level is the most restrictive of its intakes.
- **Pointer job:** a job whose text says where a text that must not be kept is, as "see the requirement in the requirements tool", in place of the text itself. `--hash-only`, which kept a hash without its text, is refused since #520.
- **Plan:** one job or more: its ref `refs/watchbill/plans/<hash>`, named by the hash of its first commit (#521), whose trailer `Name:` holds the name `-b` gave, from which its branch is made. Every command that takes a plan takes its name as it takes its hash, and refuses a word that could name more than one plan (#757). Its tree holds its jobs under `jobs/`, and nothing else of the plan. `wb plan` groups jobs into it (#365), as `git commit` groups what was added, and lists, shows, edits and removes it (#290). It is planned, accepted and started, and a start makes a session. `wb status`, `wb log` and `wb answer` read its ref ([revision.md](revision.md), point 15). The plans of 0.12.0, `refs/watchbill/<name>`, are read by no command.
- **Plan's file:** `.watchbill/plans/<plan>.yml`, which the planner writes and a person accepts: the requirements, the interface, `changes` and each role's `reads`. Until 0.13.0 it was the issue's file, under `.watchbill/issues/` (#362).
- **Issue:** the tracker's thing, and nothing else. A plan may come from one.
- **Area:** what an issue changes, a label of its own (#644). **Product:** what a user installs or reads: `wb`, the extension, the RPM and the user documents; a refactor of the code is product. **Internal:** how the product is built: the architecture, the approvals, the signers, the release workflow, `docs/working.md`, CLAUDE.md and the build machine.
- **Type:** what kind of change an issue is, a label of its own, held to the rows (#644). **Defect:** the code does not meet a row, and the fix leaves the row as it is; for an internal issue, which has no rows, a fault in how the product is built. **Enhancement:** the text of a row that is there changes. **Feature:** a row is added. A product issue has one type; an internal issue has `defect` where it mends a fault, and no type otherwise.
- **Target line:** the line of an issue that says whether it is for the extension, and which goal or non-goal it touches: `**Target:** none | for the extension: <picture>, fa1k3n/watchbill-vscode#<n>, touches goal <n> or non-goal <name>`. In the issue templates (#385).
- **The life of a plan:** added, planned, accepted, started. Its states, as `wb plan show` says them: no file, written, stale (a job changed after the last planner round), accepted.
- **Acceptance:** a person's word that the plan's file is right.
- **Conflict:** in a plan's file, a place where the planner could not settle something, marked as git marks a merge conflict, `<<<<<<<`, `=======` and `>>>>>>>`. The person resolves it, and `wb accept` is to refuse while one is left. Not a merge conflict in git. Not built (#401).
- **`changes` and `reads`:** the paths a role may change, and the paths it may read.
- **`tests`:** of `watchbill.yml`, the paths of the project's tests, each a file or a folder, never a pattern: a commit of the coder or the fixer that changes, adds over or deletes one that the branch held when its session started is refused (#371).
- **`tests_in_source`:** of a plan's file, the files of source in which a person accepted that the plan's tests sit: the freeze passes those paths alone, for that plan's build and fix, and the review is then the only check of them (#371).
- **View:** the folder a session works in: only its paths, no history.
- **Kept view:** a view left in place because work was refused or left uncommitted.
- **Bring in:** what `wb clean` does with the work of a kept view: the commits onto the plan's branch, then the commands that push the branch and open the change, said and not run, as the end of a session says them since #658 (#657). The word says the direction: the work comes in from the view. `wb start --take-back` and the end of a session still take back.
- **Start folder:** the folder a start leaves on its machine, `<state>/watchbill/sessions/<time>-<role>-<plan>/`, which holds the lines of the start (its stamp, outcome, `back` and, where the view is kept, the session's description). `wb clean` removes those of a plan that is done (#657).
- **Stamp:** what a session was handed out as: a signed commit on the plan's ref, with a copy posted on the issue or the change where `issue_comment` is set up; a plan of `wb plan` posts nothing (#365).
- **Unattended:** a start with no person present, asked for by name with `wb start --unattended`, never the default; it has no terminal, passes no guard, and is refused at every gate a person would otherwise have held (#649). The signers' role of the same name signs its stamp and the records of its session, and `start` does not (#650). Its gates are #651's ([docs/rules-held.md](rules-held.md)).
- **`started:`:** the line of a stamp that says who started it: `started: unattended`, or `started: person` for a start at a terminal; a stamp with no such line is read as `started: person` (#650).
- **Gate:** a limit that only an unattended start is refused at, as the rounds of review past `review_rounds`, an open question, a `needs_person` or a session with no clean end; a start at a terminal goes past it, since the person decides. `wb start -n --unattended` lists each (#651).
- **Own signing key:** `watchbill.signingkey` in git's config, the SSH key `wb` alone signs with: each call of git that `wb` makes to sign is given it with `-c`, for that call only, and the person's own `gpg.format` and `user.signingkey` are left as they are. Where it is not set, `wb` signs with `gpg.format ssh` and `user.signingkey`, as git does. `wb` reads it and never writes it (#340).
- **Record:** something written once and never changed, as a stamp is. **State:** what holds now (a stage, a holder, a queue, a wait): worked out from the records each time it is asked and never kept. `wb` keeps records, not state (`CLAUDE.md`, decided 2026-11-28).
- **The end of a session:** a record of how a session ended, the line `end: <word>` of the signed commit `[end] <stamp>` that `wb start` writes on the plan's ref when the session ends, and pushes (#366, #415). The word is `completed` where `wb start` ends with 0, whatever signal came before. Where it ends with another status, the word is `cancelled` where `wb stop` ended it, `interrupted` where a hangup, an interrupt, a quit or another termination came to `wb`, and `failed` else. `wb start <role> <plan> --take-back` writes `interrupted` for a round cut off on this machine whose view is gone or holds nothing to take back (#718). `brought` is the end a take-back writes, in the same act, for a round with no end whose work it brought into the plan: neither `failed` nor `interrupted` (#751). An end by a take-back does not say how long the session ran. A stamp with no end that counts is `unknown`, never done; `wb` never writes that word. `wb log` and `wb status` read it from the ref alone, and the lines of a start on its machine stay diagnostics.
- **Round:** the count of a role's sessions on a plan, from the stamps.
- **Done, of a session:** a session that still runs, whose role's commit is in its view and whose view has not changed for longer than five minutes. Its plan waits for the person, who exits it; `wb` ends nothing. Once the view changes, it is running again (#770). Not a plan that is done, whose work is accepted or merged.
- **Unended:** a plan whose last stamp has no end that counts: its round is unended, running here, cut off, or on another machine. Every `wb start` of the plan is refused until the session ends or its end is written: as a limit while the session runs on this machine, else as a guard. The word says what the record lacks, an end, and not why: `wb` cannot tell a round cut off from one that runs on another machine, so "cut off" would say more than it knows. Built as `held`, the check of `wb start -n --format json`, and `--ignore-held`, its guard's flag (#718); #802 renames them `unended` and `--ignore-unended`, so that held is a person's word alone (the owner, 2026-12-14, #805).
- **Held:** a plan a person holds with `wb plan hold`, so that no role starts on it until a person runs `wb plan release`; `wb status` says who held it and since when on the plan's line. A person may still accept, answer and edit it. Not built (#802).
- **Base:** the commit that a plan's work starts from: where the plan's branch left the default branch, or, before that branch is there, the newer of the default branch here and the shared one. `wb` works it out from git each time it is asked (git's merge base) and keeps it nowhere, so it follows when the default branch is brought in. `wb start` says it before each round, `wb status <plan>` at any time, and `wb doctor` where it is behind, all from one reader. Not built (#820, #821, #822; the owner, 2026-12-16, #857). The line `base:` of a stamp is a record, and another thing: the commit that round's view was made from.
- **Shared:** the shared default branch, said as `the shared main`, is the default branch as the team's server holds it: git's `origin/main`. The one in this repository is `main here`. `wb` shows a person no name of git's own for either, so that the words hold for another store than git. **As last seen** is what this repository held of it after the last fetch, with the time where `wb` knows it for certain; git has no word for it. Not built (#820, #821, #822).
- **Behind:** how many commits the shared default branch, as last seen, holds that the base does not; git's word, as `git status -sb` says `[behind 4]`. Behind by none is said as `up to date`. `wb` fetches nothing to say it, and a plan that is behind still starts: bringing the default branch in is the team's. Not built (#820, #821).
- **Parted:** the default branch here and the shared one each hold a commit that the other does not; git says they have diverged. A plan with no branch yet is then not started. It is a word of these documents: to a person `wb` says that the two have each changed since they last met. Not built (#820, #822); the command that brings them together is missing (#871).
- **Drop:** to take back one round alone, with a signed record on the plan's ref, `[drop] <role> round <n>`, that says why; the rounds before and after it keep counting. Git's word in the list of `git rebase -i`, where `drop` leaves one commit out and keeps the later ones. The command is `wb plan edit <plan> --drop <role>.<n> -m <why>`, and it takes only a round whose work is no longer on the plan's branch, here and as last seen on the shared one. `dropped` is also the check of `wb start -n --format json` that finds such a round. Not to be read as `--take-back`, which brings a round's work in. Not built (#826; the owner, 2026-12-16, #857).
- **Finding:** one thing a reviewer reports, to fix or to ask, written `<n>. must` or `<n>. note`, in round 2 also `<n>. open`, and named `<plan>.review.f<n>`.
- **Fixup:** a commit of the fixer that answers one finding, its subject `fixup: <plan>.review.f<n>`. Every finding has a fixup or a reason, `wb` checks the fixer's round in code before its commits come back, and writes its answers as a signed commit on the plan's ref (#406).
- **Change:** a pull request or a merge request.
- **Ask-back:** what a person asks the role that asked a question, in place of an answer: `?` and words at the prompt of `wb answer` (#732). It is a line `<question>?<role>: <words>`, as `q2?planner: which train is meant?`, in the signed commit of answers. The question stays open, and the plan waits for that role, whose next round asks it again as a new question with a line `replaces: q2`, which closes the old one.
- **Pattern:** a shell line in `watchbill.yml` that asks the tracker or the git server. A plan read from its ref needs none for its questions and stamps.
- **Adapter:** a YAML file for one tool that gives every operation of the kinds it names ([adapters.md](adapters.md)). `wb` reads none yet (#188).
- **Kind:** a group of operations an adapter implements whole: `tracker`, `change` and `ci` in interface 1.0 ([adapters.md](adapters.md)).
- **Adapter interface:** `wb`'s list of the kinds, their operations, what `wb` gives each and what each answers, as major.minor ([adapters.md](adapters.md)). An adapter names the lowest it needs.
- **The lines:** the local folder each start leaves: the stamp and the outcome.
- **Limit:** a refusal that protects the process, or a fault `wb` cannot go past, such as a pattern that failed or a file that cannot be written. Never passed by a flag. Said as `<command>: limit: <why>` (#180).
- **Guard:** a refusal that protects a person's time, passed by the flag named for it, and by that flag alone. Said as `<command>: guard: <why>`, naming the flag (#180). The flags are `--ignore-local` (a local change under `reads`), `--ignore-kept` (a kept view) and `--ignore-held` (a plan whose round is unended, with no session on this machine; `--ignore-unended` once #802 renames it) and `--ignore-no-must` (a fixer after a review that left nothing to fix, #765) of `wb start` (`--ignore-branch` went with #299, as no start asks for a checkout), and `--no-commit` of `wb accept` (the checks of its commit). After `--no-commit` the acceptance is written and not committed, and the limit of #97 still holds: no prompt is handed out and no session started until the plan's file and its acceptance are committed.
- **Plumbing and porcelain:** output that is fixed, for scripts, and wording, for people.
- **Captain:** the person who decides what is built.
- **Approval of the model:** `docs/architecture/APPROVED`, the SHA-256 of the canonical form of the model of `watchbill`, committed and signed by a key with the role `architecture`. The program `architecture` of `ci/architecture/`, run by this repository's CI, reads it at `HEAD` where the model of a pull request differs from its base's (#579). It was an option of `wb check` until #652, and is no longer a word of `wb`.
- **Officer:** the watch officer, the agent role that is given plans and hands them on. Not built (#86).

## Likeness with git

`wb` is run in the folder, one command per plan, with an exit status that scripts read, as git is. Each row says the nearest thing in git and where `wb` differs.

| `wb` | Nearest in git | Differs in |
|---|---|---|
| `init` | `git init` | never writes over what is there; runs no model and writes no code style |
| `check` | `git fsck` | also checks the installed `wb` |
| `status` | `git status` | lists plans, not files, under two headings by whose move it is; see [`wb status` and `git status`](#wb-status-and-git-status) |
| `log <plan>` | `git log` | reads the plan's ref and git alone and stores nothing; `--oneline` and `-q` as git; oldest first, where git's newest is first |
| `compare a b` | `git diff a b` | revisions only |
| `revision` | `git rev-parse HEAD` | |
| `prompt` | `git cat-file -p` | fills the placeholders |
| `plan -b <plan>` | `git add`, then `git commit` | takes a text into the plan as a job, one signed commit, an intake, whose tree holds the text as a blob; the same text again from the same source changes nothing; local, and starts nothing. `wb add` and `wb rm` went with #655 |
| `plan list` | `git worktree list`, `git stash list` | one plan to a line, by its name |
| `plan show` | `git notes show`, `git stash show` | the jobs, the plan's file and its state |
| `plan edit` | `git notes edit` | commits the edit alone; an acceptance before is void |
| `plan remove` | `git remote remove`, `git worktree remove` | a marker added, nothing rewritten |
| `accept` | `git tag -s` | a person's word, committed: the plan's file while it is written, else the work |
| `start` | `git worktree add`, then run | makes a view, no history |
| `run` (not built yet, #183) | `git rebase` | stops at gates, no `--continue` |
| `answer` | resolving, then continuing | writes a signed commit on the plan's ref, and posts a copy where `issue_comment` is set up; a plan begun before the refs is answered at the tracker |
| `clean` | `git clean`, `git worktree prune` | brings in the work of a kept view as the end of a session does (#657): the commits onto the branch, then the push and the change said, not run (#658); removes the kept views whose work is all taken back and the start folders of plans that are done, and says each first; `-n` and `--dry-run` as git, and `-n` lists each view, which `wb view --kept` did before #657; a view named is removed with its work, no `--force` |
| `view --in` | `git ls-files` | |
| `view --out` | `git ls-files --others` | by folder, with counts |
| `view <path>` | `git check-ignore -v` | says the list and the line |
| `upgrade` | `git submodule update` | shows what changes first; `-n` and `--dry-run` as git, and it commits nothing |
| `config` (not built yet, #784) | `git config` | only the keys `wb` reads, at the user's level alone; the organisation's and the team's are shown, never written; where a setting is kept is `wb`'s detail, git's config today |
| `doctor` | none in git | checks the machine: what Watchbill needs on it, one line to a check, and the ports that listen |
| `help` | `git help` | `wb help <command>` says more of one and `wb help <role>` the detail of one role; a command not built is marked with its issue |

| Thing | Nearest in git | Differs in |
|---|---|---|
| `.watchbill/` | `.git/` | is committed with the code |
| `watchbill.yml` | `.git/config` | shared by the team |
| the organisation's file | `/etc/gitconfig` | a team cannot override it |
| view | worktree | no object store, no remote |
| stamp | signed commit | on the plan's ref, a copy at the tracker where `issue_comment` is set up |
| fixup | `git commit --fixup` | names a finding, not a commit; `git rebase --autosquash` does not fold it in |
| job (point 15) | blob | stored under its hash |
| plan (point 15) | a branch | its ref is under `refs/watchbill/`; its file is `.watchbill/plans/<plan>.yml` |
| acceptance (decided, point 15) | signed tag | checked against the project's keys |
| adapter (not built) | remote | declarative, for each tool |
| `--ignore-local` | `--force` | waives one named guard only |

Only `run` is not built (#183).

## `wb status` and `git status`

`wb status` is made to look like `git status` (#284). It lists plans where git lists files.

- **Headings:** by whose move it is next: "Plans waiting for you" and "Plans in the flow", as git has "Changes not staged for commit" and "Changes to be committed". A job is in a plan, and no job is listed alone: "Jobs not planned" and its letter `J` went with `wb add` (#655). The last heading, "Not read", lists a plan or a ref that could not be read. A heading with no plan is not printed. The headings and the hints are plain, as in git.
- **Colour:** the first heading's lines red and the second's green, as git colours what is not staged and what is. Only on a terminal. `--color[=<when>]` is the flag of `git diff` and `git log` (`always`, `never` or `auto`, the default); alone it is `always`. `git status` has no `--color`.
- **The stage:** a word on each line in the long form; in `-s` and `--porcelain` a letter (P A T B R F) in git's first column, and the letter of why a person must move in the second.
- **Short and porcelain:** `-s` and `--short` print one line to a plan, as `git status -s`. `--porcelain` prints the same with no colour and no hint, for a script. Of the two, the one given last wins, as in git.
- **Hints:** lines in git's form, `(use "wb answer <plan>..." to answer its questions)`, as `advice.statusHints` gives in git. They are on unless `status_hints: false` is written in `watchbill.yml`. Only `true` and `false` are values.

What is listed is the plans in the flow: a plan whose branch, local or at origin, holds a commit the default branch of origin does not. A plan with no plan's file is listed where a person's move is open, `wb` has begun it, or commits are not pushed. Where it differs, on purpose:

- A plan that could not be read is `**` and its number in the short form, never `??`, which is git's word for untracked. Its reason goes to standard error.
- The colour settings of git (`color.status`, `color.ui`) are not read.
- Plans are in the order of their stage, then of their number, not of their path.
- A plan that is done is not listed.

## The words of the flags

The rule is in CLAUDE.md (#280). A flag takes the word git uses for the same meaning, and its short form where git has one: `--quiet` and `-q`, `--dry-run` and `-n`. Where git has none, it takes docker's. Where they differ, git's. A flag with no likeness in either is named for what it does. There is no general `--force`.

These are kept as they are, on purpose (#285):

| Flag | Why it stays |
|---|---|
| `wb init --yes`, `-y` | git has no likeness; apt and dnf use `-y` |
| `wb answer --show` | git's word for printing in full (`git notes show`, `git stash show`) |
| `wb answer --details` | no likeness in git or docker; named for what it shows: the `Details:` of a question (#732) |
| `wb view --in`, `--out` | git's `--cached` and `--others` mean in the index and untracked; a view's in and out are neither, and git's words would mislead |
| `--ignore-local`, `--ignore-kept`, `--ignore-held`, `--ignore-no-must`, `--take-back` | named waivers: no general `--force`; no likeness in git |
| `wb prompt --parts`, `--stamp` | plumbing; no likeness in git |
| `wb start --unattended` | no likeness in git or docker; named for what it does: a start with no person present (#650) |

`-v` is `--verbose`, as git has it: `wb check -v` and `wb doctor -v` say the `ok` lines too, and `wb start <role> <plan> -v` says each commit it wrote on the plan's ref and did not post to the tracker, `<what> <short> recorded on refs/watchbill/plans/<plan> (not posted to the tracker)`, which it says nothing of without it (#708). When `wb accept <plan>` refuses a plan's file with questions, `-v` names the questions it counts after the refusal, one to a line after a tab, and adds nothing else (#725). `wb plan -b <plan> -v` prints the hash of the job it took in, which names no plan and is not printed without it (#766).

`--format json` is docker's word (`docker ps --format json`), as git has none: `wb status --format json` (#378) and `wb start <role> <plan> -n --format json` (#381) are plumbing, JSON lines, each line of a form named by its `kind` (`repository`, `plan`, `ref`, `start`) and numbered by its `format`. The form `start` is the dry run of a start, one line to a role.

`-n` is `--dry-run` for `wb upgrade` and `wb clean`, and `--no-commit` for `wb accept`, as `git cherry-pick -n` and `git revert -n` have it. `-q` is taken by every command but `help`. It leaves out only a line that confirms what was done, says there was nothing to do, or only informs. A refusal, a warning, what is said before a write and the output a script reads stay.

## The exit statuses

git ends with 128 for a fatal error and 129 for wrong use, and its commands each say what 1 is. `wb` ends with 0, 1 and 2, and they mean the same in every command (decided 2026-11-16):

- 0: it holds, or it is done.
- 1: it does not hold, or it was refused.
- 2: the command was used wrongly, or the repository is not set up.

The reason is the scripts. A script that runs any `wb` command reads one status the one way, and needs no table for each command.
