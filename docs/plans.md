# Plans

How a job is taken in, how jobs are grouped into a plan, what an assignment's prompt holds, how the plan's file is accepted, and when a plan is done.

## Taking a job in

A job is a text of what is to be built ([docs/revision.md](revision.md), point 15).
A job exists only as an input of a plan, planned, tested and accepted with it as one batch (#633).
It is taken in only into a plan, by `wb plan -b <plan>` ([Grouping jobs into a plan](#grouping-jobs-into-a-plan)): its text is stored in git as a blob, under the hash of its content, and the job is named by that hash (#364, #520, #655).
`wb plan` reads no standard input, so text that another command prints is written to a file first, and `wb` needs no tracker:

```sh
gh issue view 54 > job.txt
wb plan -b brakes -F job.txt --source https://github.com/acme/brake-controller/issues/54
wb plan -b brakes -m 'The brakes hold the train on a slope of 4 %.' -m 'They are tested at 80 km/h.'
wb plan -b brakes --from github 54
```

- **The text** is given in exactly one way: `-F <file>` (`--file`), `-m <text>` (`--message`), or `--from <adapter> <number>`.
  `-m` may be given more than once, and the texts are joined and cleaned up as `git commit -m` does it: each a paragraph, the whitespace at the end of each line taken off, runs of blank lines made one, and blank lines at the start and the end taken out.
  A file is read only where it is a plain file: a FIFO, a device or a folder is refused with 1.
  `-F -` is used wrongly (2): `wb plan` reads no standard input.
  A text that is empty, not UTF-8, or over 1 MiB is refused with 1.
  A word on its own, as `wb plan -b brakes 14`, is used wrongly (2): a tracker's issue is taken in with `--from`.
- **The name** of a job is its hash, and it has no other.
  A job is named by its whole hash, or by a prefix of 7 hex digits or more that one job alone has, as git names a commit, and it is shown by its first 12 hex digits.
  `wb status <hash>` shows a job of a plan and the plan that holds it.
- **What it writes** is one intake, a commit on the plan's ref signed by the key git signs with (`watchbill.signingkey` where set, #340), which `.watchbill/signers` of the default branch must hold with the role `accept` (#327).
  Where it does not, git has no signing key set, or the list is missing, it is refused with 1 before anything is written.
- **`--from <adapter> <number>`** runs the pattern `issue_text` of `watchbill.yml` for the number, as the person, takes what it prints as the text, and keeps the adapter and the number as the source; it takes no `--source`.
  Until adapters are built, the adapter is set up where `tracker:` of `watchbill.yml` is its name and the file has `issue_text`; otherwise it ends with 2 and says to give the text in a file.
  The refusal names only what is wrong here (#397): no `tracker:`, a `tracker:` of another name (the one the file has), or no `issue_text`. Where `watchbill:` of the file is older than this `wb`, it says so and names `wb upgrade`, before the file it suggests.
- **The level** of a job is `--level <level>`, or the repository's ([Confidentiality](#confidentiality)).
  The text is in every clone it reaches and cannot be deleted from them, so a level above the repository's is refused with 1, and so is a run on a machine with no organisation's file.
  `--hash-only` is refused with 1 since #520: a text that must not be kept is written as a pointer job, a text that says where it is kept.
- **A job is not edited, and not taken out of its plan.**
  A changed text is a new job, taken in with `wb plan -b`, and a plan is removed whole with `wb plan remove`.
- **It only takes in.**
  It runs no prompt and starts no session.
  With `-F` and `-m` it asks nothing of the network and runs no pattern.
- **`wb add` and `wb rm`** took a job in with no plan, and took it out, from 0.13.0 (#364), and are gone since 0.14.0 (#655).
  Each ends with 2, writes nothing, and names `wb plan -b`.
  Their `--name`, `wb add -e`, `wb add -n`, and `wb plan <job>...` and `-a`, which made a plan of their jobs, went with them.
  The jobs they kept, the refs under `refs/watchbill/jobs/`, are read by no command, and no command writes there.
  `wb status` lists each under "Not read", and `wb upgrade` counts them, names each with its own command with `-v`, and changes none (#733).
  To move one into a plan, write its text to a file, take it in, then delete the ref:

  ```sh
  git cat-file blob refs/watchbill/jobs/<hash>:text > job.txt
  wb plan -b <plan> -F job.txt
  git update-ref -d refs/watchbill/jobs/<hash>
  ```

- **`wb plan add`** took a job in until 0.13.0.
  It is no longer known: it ends with 2 and names `wb plan -b`.
  The plans that `wb plan add` of 0.12.0 wrote, `refs/watchbill/<name>`, are read by no command since #365: `wb status` lists each under "Not read", and says how to take the text of each of its jobs into a plan with `wb plan -b`.

The exit status: 0 the job is taken in, or nothing changes; 1 it was refused, and nothing is written; 2 it was used wrongly, no adapter is set up for `--from`, or the repository is not set up.

## Grouping jobs into a plan

A plan groups one job or more, as `git commit` groups what was added (#365).
It is the unit of work: the planner writes its file, a person accepts it, and the roles start on it.
Its jobs are planned, tested and accepted together, as one batch, and no job is outside a plan (#633).
A plan is named by the hash of its first commit, as a commit is, and shown by its first 12 hex digits (#521).
The start of work is:

```sh
wb plan -b fixes --from github 14   # a new plan of the name "fixes", with its first job
wb plan -b fixes --from github 15   # a second job of the plan
wb plan list                  # its hash: 3f2a9c81d0b4
wb start planner 3f2a9c8      # the planner writes the plan's file; its stamp pushes the plan
wb plan show 3f2a9c8          # read it
wb accept 3f2a9c8             # accept the plan's file
wb start tester 3f2a9c8       # the work, on the branch plan-fixes
wb accept 3f2a9c8             # accept the work
```

The person never has to check out the plan's branch (#299): `wb` reads it and writes to it whatever branch is checked out.
A person may check it out, to look at or change the work; only then are its local changes looked at.

- **The hash** names the plan (#521): its ref is `refs/watchbill/plans/<hash>`, the hash of its first commit, which has no parent, as `git rev-list --first-parent` ends there.
  `wb plan show`, `wb plan edit`, `wb plan remove`, `wb status`, `wb log`, `wb answer`, `wb accept`, `wb start` and `wb prompt` take its whole hash, or a prefix of 7 hex digits or more that one ref under `refs/watchbill/plans/` alone has; `wb view` takes the whole hash alone.
  A prefix of 7 hex digits or more that two refs share ends with 1 and names each.
  A shorter prefix is not read as a prefix, and no plan is named for it: `wb plan show`, `edit` and `remove`, `wb answer`, `wb accept`, `wb start` and `wb status` end with 1 and say that there is no such plan, and `wb log` ends with 1 and says that its ref holds nothing; `wb prompt` reads it as a plan that has no ref.
  A plan's stamps, trailers and paths hold its hash: `plan: <hash>`, `.watchbill/plans/<hash>.yml`.
- **The name** is `-b <name>` (`--name`, from `git checkout -b`, as the plan's branch is made from it).
  It is written once, as the trailer `Name: <name>` of the plan's first commit, and names the plan: each command that takes a prefix of its hash takes its name too (#757).
  `wb answer` and `wb accept` refuse a word that is no plan with 1 and write nothing: `there is no plan <word>. wb plan list lists the plans.` Where the word is the branch of a plan, as `plan-<name>`, the refusal names the plan (#818).
  `wb start` refuses in the same words a word that has no ref, whether a branch of it is there or not; where the word is the hash of a job, the refusal names the job's plan (#766).
  The plan's branch is made from it once, through the pattern `branch` (`plan-<name>`); a plan with no name has its branch from its whole hash.
  A later `wb plan -b <name>` takes the text into the one plan whose first commit names it, after its own; where the first commits of two plans name it, it ends with 1 and names each by its hash.
  There is no ref of the name and no rename.
  A name is letters, digits, `.`, `_` and `-`; a plan is not named `list`, `show`, `edit` or `remove`, nor by 7 or more hex digits and nothing else (1).
  A name that begins with `-` is refused with 2 and the usage, as `wb plan -b --from github 707` is, and so is the adapter of `--from` (#754).
- **`wb plan -b <plan> (-F <file> | -m <text>... | --from <adapter> <number>) [--source <address>] [--level <level>] [-v]`** takes a text into the plan by an intake (#520), pushes the plan's ref to `origin`, and starts nothing.
  It is the only way a job is taken in (#655).
  It says one line for what it wrote, `plan <name> (<short>): <n> jobs, from <source>, pushed`, then the hint of the next step, `wb start planner <name>` (#733).
  With `-v` (`--verbose`) it says first the plan and the job, with the job's hash, then what it writes; the hash names no plan.
  Where nothing is taken in, the line that says why names the job by its hash with or without `-v`: the same text again from the same source at the same level, and a text that is a job of another plan.
  The text, its source and its level are read as [Taking a job in](#taking-a-job-in) says; `-n`, `-F -`, `-a` and a job named are used wrongly beside it (2), and so are a text with no `-b` and `wb plan` with no text.
  An intake is one signed commit on the plan's ref, whose tree holds what the tip held and the text at `jobs/<hash>`, whose message holds the line `job <hash>`, and ends with the trailers `Source:` (the `--source` address, or `none`), `Level:` and, for `--from`, `From: <adapter> <number>`.
  Its first line is `plan add <hash>`, the plan's whole hash.
  A name that no plan's first commit holds opens a new plan: the intake is its first commit, with no parent, the first line `plan add new` and the trailer `Name: <name>`.
  The same text again, from another source or at another level, is a second intake of the same job: the plan's jobs stay as they are, and the job's level is the most restrictive of its intakes. From the same source at the same level, it writes nothing.
  An intake after the acceptance of the plan's file voids it.
- **A job is in one plan at a time.**
  The text of a job of another plan that is not removed is refused (1), naming that plan.
  The text of a job of a plan removed may be taken into a plan again.
- **The store.**
  A plan is `refs/watchbill/plans/<hash>`, the hash of its first commit.
  The tree of each of its commits holds the text of each of its jobs as a blob under `jobs/<hash>`, and nothing else of the plan: the tree is the plan's membership.
  What a job of the plan is, its source, its level, who took it in and when, is read from its intakes' trailers and commits, and its order is the order of its intakes; a plan's own history is read with `git log --first-parent`.
  A plan of the old form, before #521, whose tip holds `plan.yml`, is refused by name (1), with how to take its jobs in again.
  A blob under `jobs/` that no intake on the plan's line names makes the ref not as `wb` writes it.
- **One branch, one plan.**
  Where two plans make their branch from one word (two plans whose first commits hold one name, as two people may make them before a fetch, or a plan named as the ref of an issue is), `wb start`, `wb prompt`, `wb accept` and `wb answer` of either refuse (1), naming both, and `wb status` lists both under Not read.
  A person removes all but one; a plan removed shares its word no more.
  `wb plan -b <name>` where `refs/watchbill/plans/<name>` is there, as the ref of an issue is, is refused (1).
  Every commit on it is signed by the key git signs with, which `.watchbill/signers` of the default branch must hold with the role `accept` (#327); where it does not, git has no signing key set, or the default branch holds no list, it refuses with 1 before it writes anything.
  It also refuses where the ref is not as `wb` writes it ([The stamp on the plan's ref](sessions.md#the-stamp-on-the-plans-ref)).
  The stamps are on it.
- **Shared by its push (#790).**
  `wb plan -b` and `wb plan remove` push their commit to the plan's ref at `origin`, with no force, before they move the local ref to it, and say the push in what they write first.
  Every other command that writes on the plan's ref pushes it as well: `wb plan edit`, `wb answer`, `wb accept`, and the stamps, questions and ends of `wb start`, whose planner's stamp is pushed as the lock (#236).
  Where there is no remote at all, the ref stays local, it ends with 0 and names `git push origin refs/watchbill/plans/<hash>`.
  Where `origin` holds a commit on the plan's ref that the repository does not, the push is not a fast-forward: nothing is written, as the next fetch would undo it, and it says to run `git fetch origin` and then the same command again, and ends with 1.
  Where the push fails otherwise, as when `origin` refuses it or cannot be reached, what was written stays, and it names the same command and ends with 1.
  The fetch line `+refs/watchbill/plans/*:refs/watchbill/plans/*`, which `wb init` writes and `wb upgrade` puts in place of `+refs/watchbill/*:refs/watchbill/*`, fetches the plans alone.
- **`wb plan list`** prints each plan once, by its first 12 hex digits, one to a line, and nothing else, for a script to read.
  A plan removed is not listed.
  A ref under `refs/watchbill/plans/` that is not a plan, a symbolic ref, or a copy of another plan's ref, is passed over and said once on standard error: a job is in one plan at a time.
  `wb status` lists a symbolic ref or a copy under "Not read", with why and how to repair it, and ends with 1, and `wb plan` refuses a job such a ref holds, naming the ref, until a person repairs it.
- **`wb status`** lists every plan that is not removed, by its hash, with its state ([Where each plan stands](status.md#where-each-plan-stands)): with no file or stale it waits for a person to run the planner (`L`, with the hint `(use "wb start planner <plan>..." to plan it)`); written, or not accepted, it waits for a person to accept it (`P`); accepted, an agent moves.
- **A fetch undoes a commit of a plan that is not pushed.**
  The fetch line is forced, with `--prune`: a `git fetch` of `origin` puts the plan's ref back where `origin` has it, and deletes one that `origin` does not hold.
  An intake or a removal that `origin` took stays; one whose push failed is undone by the next fetch, unless it is pushed first with the command it named.
  One that `origin` would not take as a fast-forward is not written at all.
- **`wb plan show <plan>`** prints each job of the plan with its hash, its source, whether its text is kept, its level, who added it and when; then the plan's file and its state, and the file itself.
  It reads the file and its acceptance from the plan's ref alone, never from a branch or the working tree (#404), and says so:

  ```
  plan 3f2a9c81d0b4
  job 1: 3b18e512dba79e4c8300dd08aeb37f8e728b8dad  from github 14  kept  level internal  by Ada Lovelace <ada@example.org>  2026-11-24T09:12:40Z
  job 2: 9c0e7f1a42d3b5e6f7081922a3b4c5d6e7f80912  from github 15  kept  level internal  by Ada Lovelace <ada@example.org>  2026-11-24T09:12:52Z
  plan's file: .watchbill/plans/3f2a9c81d0b4e6a7c2f1b9d8e0a3c5f7b2d4e6a8.yml, read from refs/watchbill/plans/3f2a9c81d0b4e6a7c2f1b9d8e0a3c5f7b2d4e6a8
  state: accepted by Ada Lovelace <ada@example.org> at 2026-11-24T10:02:11Z
  ```

  The state is `no file` (no planner round has written it), `written` (it waits for a person), `stale (<job> changed)` (or `stale (no planner round has read <job>)` where no planner round counts), `accepted by <who> at <time>`, or `not accepted (<why>)`: the file changed after the acceptance, a planner round came after it, or its signed tag does not check ([The signed acceptance](#the-signed-acceptance)).
  `wb status <plan>` says it too, on a line `plan:`.
- **Stale.**
  A plan's file is accepted only where the last planner round read every job of the plan as it is now: the planner's stamp names the hashes of the jobs it read, in its lines `job:`.
  A job taken into the plan after that round makes the plan stale: `wb accept` refuses with 1 and names `wb start planner <plan>`.
  The signed tag of an acceptance names the jobs, so an acceptance made before the change is void.
- **After the acceptance.**
  A planner round voids it, even where the file comes out the same, as a new round is a person asking for the plan to be looked at again: a `[stamp] planner` after the commit of the acceptance's tag on the plan's ref.
  A stamp that a `[revert]` took back counts for nothing.
  `wb plan show` and `wb status` say so, and `wb start` and `wb prompt` hand out no prompt of the plan and start no session of it.
  To accept again, run `wb accept`: it makes a new tag, and the old one stays.
- **`wb plan edit <plan>`** opens a copy of the plan's file of the plan's ref in the editor git would use (`GIT_EDITOR`, `core.editor`, `VISUAL`, `EDITOR`), and writes the edit on the plan's ref as one commit `[edit] <plan>`, signed by the person with the role `accept` (#404).
  Any branch may be checked out, or none: it never switches the branch, and leaves `HEAD`, every branch and the working tree as they were (#797).
  Where the ref holds no file, as of a plan begun before #404, it reads the file once from the plan's own local branch, by the pattern `branch`, and names that branch; where more than one of them holds the file, it names them, opens nothing and ends with 1.
  A branch that the longer name of another plan fits is that plan's: `plan-54-line` is of the plan `54-line`, not of `54`.
  A file on the plan's branch that is larger than 1 MiB, or that git cannot read, is refused by the branch's name, and no other is read for it.
  Where nothing changed, it commits nothing.
  Where the editor fails, or the file no longer holds its form or names another plan, it commits nothing, keeps the edited copy and says where.
  Where the file was accepted, it says that the acceptance holds no longer.
- **`wb plan remove <plan>`** takes a plan out by a marker: a commit after the plan's whose tree adds `removed`, with the person's git identity and the time, and its ref moved to it.
  Nothing is rewritten, and the name stays taken; its jobs may be planned again.
  It pushes the plan's ref to `origin`, as `wb plan -b` does ([Shared by its push](#grouping-jobs-into-a-plan)).
  It says first which rounds stop counting and which count again.
  It is refused while a role's work on the plan is not done: its branch, by the pattern `branch`, holds a commit the default branch does not, or this machine keeps a view of it with work not taken back.
- **The planner reads every job.**
  `wb start planner <plan>` of a plan brings its jobs into `.watchbill/issue/<plan>.md` of the view, in the order of the plan, and runs no `issue_text`.
  One job is its text as it is; with more, each is under a line `--- job <n>: <hash>, from <source> ---`, and a job kept as its hash alone says so.
- **`wb plan accept`** accepted the plan's file until 0.13.0.
  It is no longer known: it ends with 2 and names `wb accept`, which accepts what waits ([A plan is done](#a-plan-is-done)).
- **Nothing is posted to the tracker for a plan**, removed or not.
  No `[accepted]` notice and no copy of a stamp, a marker, a question or an answer, whatever `issue_comment` holds.
  Nothing says so, but `wb start -v`, in one line for each commit it wrote on the plan's ref: `stamp <short> recorded on refs/watchbill/plans/<plan> (not posted to the tracker)`, and so for `questions` and `needs_person` (#708).
  Nothing `wb` decides is read from a post: rounds and steps come from the signed stamps, the acceptance from its signed tag, questions and answers from commits on the plan's ref, and what waits for a person from `wb status`.
  A team that wants notices at the tracker writes them from `wb status --porcelain` or `wb log`.
  A name with no plan, whose file is written by hand, posts its copies as before.
- **The tie-back to the tracker** is the change of the coder: the person who opens it writes in its description one line for each job of the plan taken in by `--from`, in the closing form of the git server, `Closes #14`, so that the git server closes the tracker's issue when the change is merged. Until #658 `wb` added these lines when it opened the change; it opens none now.
  `wb plan -b <plan> --from` records it in the intake, as the trailer `From: <adapter> <number>`, beside the text and not in it, and the plan carries the record.
  Only a job whose adapter is `tracker:` of `watchbill.yml` is named: the git server closes that tracker's issues.
  A job of `-F` or `-m` is not named, whatever its `--source`, and neither is a job taken in before the record.

The exit status: 0 it is done, or nothing changes; 1 it was refused (a name that is no plan, a plan removed, a job in another plan, `origin` holding a commit on the plan's ref that the repository does not, among others), and nothing is written, or the push of what was written failed, which stays; 2 it was used wrongly or the repository is not set up.

## The prompt of an assignment

`wb prompt <role>` prints the prompt of a role on standard output, and nothing else.
Whatever starts an agent's session, in any language, calls it as a process.
Run it anywhere inside the repository.
It writes nothing.
`wb start <role>` ([below](sessions.md#starting-a-session)) does all that `wb prompt` does, then posts the stamp and starts the session.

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
Only the reviewer and the fixer take a change alone, with no plan (see [Taking it on one role at a time](status.md#taking-it-on-one-role-at-a-time)).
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
- `classed` and `classed_touched` are worked out for a prompt that holds them: see [Classed code](sessions.md#classed-code).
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
- `round` and `change`, where the role's text holds them (the reviewer and the fixer) and they are not given, are worked out as `wb start <role>` works them out ([the round and the change](sessions.md#the-round-and-the-change)), when `watchbill.yml` has the patterns.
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
  `wb upgrade` says on standard error how many files are under `.watchbill/issues/`, and names each with `-v`, and moves none: a plan's files are on its branch, which `wb upgrade` does not touch.
  The pattern `branch` takes `{plan}`, and one that holds `{issue}` is refused by name with 1, with `{plan}` to write in its place.
  `wb prompt --issue` is `--plan`; `--issue` is not known, and ends with 2 and the usage.
  The role files say `{plan}`.
  A stamp writes `plan:`, and one written with `issue:` is still read.
- The plan in the branch and in the issue's address, and the change in the change's address, are filled into text that an agent runs, so each must be plain: letters, digits, `.`, `_` and `-`, with no `..`, not starting with `.` or `-`, not ending with `.` or `.lock`.
  Anything else is refused by its option name, with 2 and nothing on standard output.
  A value that fills no pattern (the option for it is given) is taken as it is given.
- The value of a placeholder is taken as it is given, also when it starts with `-` (`--plan -x` or `--plan=-x`) or holds a line break.
- A placeholder that the prompt uses and that got no value, given or derived, is refused by name.
  An option for one it does not use is ignored.
  An empty value (`--plan ""`, or a variable that is not set) is refused by name, as an option with no value is: a prompt is never handed over with a hole in it.
  Only an empty value is refused: a value of white space is taken as it is given.
- `--parts` prints, in place of the text, the SHA-256 and the path of each part, one line each, in the form `sha256sum` prints.
  Run `sha256sum -c` on them at the root of the repository to see that the files are as they were.
- `--runner <name>` names the runner the prompt is handed to.
  The planner needs it: see [Confidentiality](#confidentiality).
  For the tester, the coder, the reviewer and the fixer it is taken without a check in this revision, and the stamp names it.
  A value that is empty, given twice, not one plain line, or that begins with `-` (#754) is used wrongly.
- `--stamp` prints, in place of the text, the stamp of the assignment: what was handed out ([docs/revision.md](revision.md), point 12).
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
Since #236 the stamp of a session of a plan is a commit on the plan's ref, `refs/watchbill/plans/<plan>` ([The stamp on the plan's ref](sessions.md#the-stamp-on-the-plans-ref)), and the comment on the issue a copy of it.
A reviewer or a fixer with no plan has its stamp on the change, as a comment.
`wb start <role>` writes it ([below](sessions.md#starting-a-session)).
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

Confidentiality is three questions, and the view ([below](view.md#the-view)) is the answer to the first and the third.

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
The planner and a role started for a plan with no file have a view of every file of `HEAD`, with no history ([A view of the whole tree](view.md#the-view)).
A session started by hand, outside `wb`, runs as the person and sees the whole checkout.

Where an assignment may run is the organisation's to say, not the project's ([docs/revision.md](revision.md), point 11).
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
    start: [env, DISABLE_AUTOUPDATER=1, CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1, claude, --model, '{model}', --effort, '{effort}', '{prompt}']   # how `wb start <role>` starts a session
    unattended: [env, DISABLE_AUTOUPDATER=1, CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1, claude, -p, --permission-mode, bypassPermissions, --model, '{model}', --effort, '{effort}', '{prompt}']   # how `wb start --unattended` starts one
    binds: ['~/.local/bin/claude', '~/.local/share/claude', {writable: '~/.claude'}, {writable: '~/.claude.json'}]
    reach: [api.anthropic.com:443, platform.claude.com:443]   # what a session in a view reaches, and nothing else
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
- `start` is there only when `wb start <role>` may start sessions on the runner ([Starting a session](sessions.md#starting-a-session)).
  It is a list of one word or more, each a text of one line.
  `{model}`, `{effort}` and `{prompt}` are the only placeholders, and the first word, the program, holds none.
  Where the first word is `env`, by its file name, `wb` takes as the program the first word after it that is not of the form `NAME=value` (#666): in the example, `claude`.
  Where nothing but `NAME=value` follows, the program is `env` itself.
  An option of `env`, such as `-i` or `-u`, is not read past, and is taken as the program: the runner starts as before, but `wb doctor` says as a fault that the program `-i` is on no folder of `PATH`.
  Give the variables as `NAME=value` instead (`NAME=` sets an empty value, which is not the same to every program as none), or put the options in a script of the organisation's, in a folder that the sandbox holds, and name the script by its path; `wb` then takes the script as the program, and looks at no hooks and no login host of Claude Code.
  `wb doctor` and `wb start` look at the program, and at `env` too where it is named by its path, such as `/usr/bin/env`; what is run is the whole list, `env` first.
  A `PATH=` among the variables is not followed when `wb doctor` looks for the program: name a program in such a folder by its path.
  The example sets `DISABLE_AUTOUPDATER=1` and `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` because in a view the install of Claude Code is read-only and only `reach` is reached, so its updater and its other traffic, such as its telemetry, only fail.
  The two turn off the updater and the telemetry; `wb start` may still name a refused connection to another host, such as `mcp-proxy.anthropic.com`.
- `unattended` is there only when `wb start --unattended` may start sessions on the runner with no person present (#788): a command that runs the session to its end with no prompt, such as `claude -p --permission-mode bypassPermissions` ([Two runners, worked](sessions.md#two-runners-worked)).
  It has the form of `start`, and the runner needs `start` too.
  `wb start --unattended` on a runner with no `unattended` is refused with 1, as a limit; at a terminal `start` is run, whether the runner has `unattended` or not.
- `local` is there only when the runner's tools and its model both run on this machine: `local: true`, written plain (`false` is the same as no line).
  Anything but `true` or `false` is refused.
  `wb` never takes a runner as local from its name, its `tools` or its `model`.
- `binds` is there only when the runner needs paths of its own in a view ([The view](view.md#the-view)): its program, its settings, its login.
  Each is a path from the root, `/…`, or from the home folder of the person who runs `wb`, `~/…`, with no `..`, and not the root or the home folder itself.
  It is read-only, unless it is written `{writable: <path>}`.
  A path that is not there is left out.
  The paths above are where Claude Code keeps itself on one machine; they are an example, not a promise.
- `reach` is there for every runner that a session in a view runs on (#398): the endpoints it reaches from a view, through `wb`'s proxy, and nothing else ([The view](view.md#the-view)).
  `reach: []` says on purpose that the session reaches no network, for a runner whose model runs in its own process, in the sandbox.
  Claude Code reaches the model at `api.anthropic.com`, and renews its login at `platform.claude.com`: without the second, a session stops when its login runs out. `wb doctor` warns where a runner whose program is `claude` lacks `platform.claude.com:443`.
  A runner with no `reach` key is not set up for a view: `wb doctor` gives a fault, and `wb start` refuses it with 1 (`limit:`), before anything is posted or made.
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
  A local one may have `exclusive`, `true` or `false`, written plain; it is recorded, and no start is refused for it ([Not goals](goals.md#not-goals)).
  A shared one has no `exclusive`: `wb` cannot see a hold on another machine.
  `wb` counts no capacity, keeps no queue and books nothing (#382).
  A resource is named as a plan is: letters, digits, `.`, `_` and `-`, at most 64 of them, and not starting with `.`.
  Any other name, here, in `uses`, in the `resources` of `watchbill.yml` or of a plan's file, is refused where it is read, naming the place.
- `uses` is there only when a session on the runner takes resources: a list of their names, each once.
  A name the file does not name is read, and `wb start` refuses it ([What it checks](sessions.md#what-it-checks)).
- `jobs` (`jobs: {hash_only: ...}`), which let `wb add --hash-only` keep a job's hash without its text, is refused by name since #520, whatever its value: a text that must not be kept is written as a pointer job ([Taking a job in](#taking-a-job-in)).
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

## The plan's file and its acceptance

A plan has one file, `.watchbill/plans/<plan>.yml`, which the planner writes or a person does ([docs/revision.md](revision.md), point 13).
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
tests_in_source: [<paths>]
questions: [<what the issue leaves open>]
resources: [<names of the organisation's resources the jobs need>]
```

- Every key is there, in this order, but `tests_in_source` (#371) and `resources` (#388), which may be left out.
  A list may be empty.
  A key that is not on the list is refused.
  A requirement holds `id`, `text`, `source` and, if it has one, `guard`, in that order.
- `issue` is the name of the plan, given to `wb accept`; the key keeps its name.
  An ID is unique in the file.
  A path is relative to the root of the repository, has no `..`, and names nothing under `.watchbill/`.

`wb accept <plan>` accepts the file.
It reads it from the plan's ref, names the first fault of form, and refuses while `questions` holds anything, in one line with the command that fits and no question's text (#725).
Where questions are open: `wb accept: limit: <plan> has <n> questions open. Nothing written. Answer them with "wb answer <plan>".`
Where every question is answered and the planner has not folded the answers in: `wb accept: limit: the answers of <plan> are not folded in yet. Nothing written. Fold them in with "wb start planner <plan>".`
Where none is open and no answer has come since the planner's last round: `wb accept: limit: the plan's file of <plan> holds <n> questions and none is open. Nothing written. Plan again with "wb start planner <plan>".`
With `-v` (`--verbose`) the names of the questions follow the first two, one to a line.
It checks the lists ([below](#the-lists-checked-at-acceptance)).
Then it signs a tag on the commit of the plan's ref that holds the file, and says one line (#733):

```
$ wb accept 380-log-json
wb accept: accepted 380-log-json: tag watchbill/accept/9634eb95c37cfdbdba855bbcc76a844cb1f917f9/9e107d9d372b, pushed
```

With `-v` it says first what it accepts, what it checked, and the tag with its whole message before it is made.
A refused `wb accept` says the refusal alone, and names the plan by its name, or by its first 12 hex digits where it has none.

`wb accept` pushes the tag alone to `origin`, with no force, as `wb start` pushes its stamps (#708).
Where the push fails, the acceptance holds: `wb accept` says why and the command that pushes it, `git push origin <tag>`, and ends with 1.
Where the repository has no remote at all, it says that command and ends with 0.

The tag is the acceptance (#404).
`wb accept` writes no file and commits nothing, so any branch may be checked out, and what is staged stays staged.
Until #404 it wrote `.watchbill/plans/<plan>.accepted` and committed it on the plan's branch; such a file is no longer read.
`wb accept --no-commit` (`-n`) makes the tag, pushes nothing and posts no `[accepted]` notice: it says the command that pushes the tag.

`by` is the `user.name` and `user.email` of git, and `time` is UTC.
Without both, `wb accept` refuses.
An acceptance that holds is not made again: `wb accept` refuses with 1.
`wb accept` writes nothing but the tag, and asks nothing of the network but the push of the tag and the `[accepted]` notice; `needs` is the team's own command.

A plan's file counts as accepted only while the SHA-256 in its acceptance is that of the file on the tip of the plan's ref, and no planner round, `[file]` or `[edit]` came after the tag.
The function `watchbill::issue::is_accepted` answers that.
One byte changed, and it is not accepted: `wb accept` accepts it again, with a new tag.

What acceptance cannot stop without the project's keys: the hash stops a change after the acceptance, not a false acceptance.
Where a person and the agents share one account, an agent can run `wb accept` itself, or write the `sha256:` line by hand to match a file it changed ([docs/revision.md](revision.md), point 13).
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

- **The roles** are `accept`, `start` (a stamp, #236), `handover`, `answer` (#238), `unattended` (#650) and `architecture` (#593): the approval of a change of the architecture model (#579). `wb` signs nothing with `architecture` and asks it of nothing; it knows the role so that the list is read, and so that the check of #579 can ask for it. A key with `architecture` alone is accepted for no other role.
  `unattended` (#650): the stamp of a start with no person present, `wb start --unattended`, and the records of its session, are signed by a key with `unattended`, and a key with `start` alone cannot sign them; a key with `unattended` alone signs no stamp of a person's start, no acceptance and no answer. A machine that starts roles from CI has a key of its own, listed with `unattended` and nothing else.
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
  Each says the tag before it makes it, and pushes it to `origin` after (#708); until #708 `wb` pushed neither, and said the command.
- **Signing.**
  Git signs: `wb` runs `git tag -s`.
  It refuses with 1 before it writes anything where git has no `watchbill.signingkey` and no `user.signingkey`, or has no `watchbill.signingkey` and `gpg.format` is not `ssh`, and names both ways to set a key.
  It then checks the tag as any reader does; where it does not check, it removes the tag and refuses with 1.
- **The check.**
  `wb` checks each signature itself, with `ssh-keygen -Y find-principals` and `ssh-keygen -Y verify`, against the keys that hold `accept`; no setting of git decides.
  An acceptance whose tag is not there, unsigned, signed by a key not in the list, by a key without `accept`, whose signature does not check, or that names other jobs (text taken in after the acceptance) counts for nothing.
  `wb status <plan>` says which under `Worked out from:`, `wb plan show` says `not accepted (<why>)`, and `wb prompt` and `wb start` hand out no prompt of the plan, with 1.
  An acceptance of the work whose tag does not check does not make the job done.
- **Without the file,** nothing that needs a signature counts: no acceptance of a plan's file or of the work, no stamp, no end of a session and no marker of `wb revert` of 0.12.0, signed or not; an `.accepted` written by hand is not read at all.
  `wb status <plan>` says once `no .watchbill/signers on <branch>: nothing is signed, so nothing counts`.
  Where the file is committed on the branch checked out and not on the default branch, it says `.watchbill/signers is on <branch>, not on <default>: it counts once it is merged`, or `… counts once it is pushed` where the branch is the local copy of the default branch (`main` and `origin/main`), or `.watchbill/signers is at HEAD, not on <default>: it counts once it is merged` where `HEAD` is detached; where it is only in the working tree, `.watchbill/signers is only in the working tree, not on <default>: it counts once it is committed and merged` (#397). In these three cases `wb` does not read the list, so it cannot say whether a key is in it, and the line on how to add a key is not said. Where it is nowhere, the words are those above.
  `wb accept` and `wb start` of a plan end with 1 before they write anything, naming the file and, where the list is nowhere, how to add a key.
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
- **1**: it is refused: a word that is no plan here, no file, a fault of form, a question, an acceptance that is there, no git identity, a path of `changes` under `build_files`, a list that leaves out what a file needs to build, `needs` that ends with anything but 0, or a `watchbill.yml` the loader refuses.
- **2**: `wb accept` was used wrongly (no plan, a word that is not known, a name that no plan can have), the folder is not in a git repository, or Watchbill is not set up.

## A plan is done

`wb accept <plan>` accepts what waits for a person (#365): the plan's file while it is written ([The plan's file and its acceptance](#the-plans-file-and-its-acceptance)), and the work once the plan is accepted and the work is there (#282).
The two never wait at once, and the line says which it accepted.
Where nothing waits, it ends with 1 and says the plan's state.
Where the plan's file is accepted as it stands, and a role has committed work on the branch of the plan, a person says that the work is as wanted, at any stage: after the coder alone, or after the reviewer and the fixer.
It says `accepted the work <short> of <plan> (not run: <roles>): tag <tag>, pushed`, the commit being the head of the plan's branch, and the roles whose stamp does not count (#733).
Where there is no remote, the record on the plan's ref is local as the tag is: the line names both, and its hint is the command that pushes both.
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
A plan is done by this acceptance or by a merge ([Where each plan stands](status.md#where-each-plan-stands)).
Then `wb status` does not list it, and `wb clean` removes the views of it whose commits are all in the default branch and that hold nothing uncommitted (#176).
