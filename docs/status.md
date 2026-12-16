# Following the work

How a person sees where each plan stands, answers the questions of a session, takes a step back, and takes Watchbill on one role at a time.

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
	175  plan-175-event-source  #180  accepted, next: tester round 1 (wb start tester 175)
	183  plan-183                     tested, next: coder round 1 (wb start coder 183)
	179  plan-179               #184  built, next: reviewer round 1 (wb start reviewer 179)
	177  plan-177               #182  reviewed, next: fixer round 1 (wb start fixer 177)
```

- **Two headings, by whose move it is.**
  `Plans waiting for you` lists a plan whose next move is a person's: a question is open that was not asked back (#732), a session ended needing a person, an answer waits for a person (`[answers]` names `person`), or the plan is not accepted (`planned`).
  A wait from an answer that names `person` ends with the person's signed `[edit]` (`wb plan edit`) or acceptance of the plan's file (`wb accept`) after that answer, and with nothing else: no round's stamp ends it (WB-STATUS-441).
  While it holds, `wb start` of every role on the plan is refused ([Sessions](sessions.md), WB-BUILD-461).
  It lists too a plan with a session that is done: the session runs on this machine, its role's commit is in its view, and the view has not changed for longer than five minutes, a time fixed in `wb`.
  Its line says `done, waiting for you: exit the session to bring its work back` (#770).
  `wb` ends no such session and sends it nothing: the person exits it.
  Where the person speaks to the session instead, the plan is shown as running again once the view changes, not before: `wb` sees the view, and not what is said.
  A session with no commit in its view is never done, however long it is quiet: a reviewer's, which makes none, stays as running until somebody exits it.
  Nor is one whose view could not be read, or not all of it ([Sessions](sessions.md)).
  `Plans in the flow` lists the rest: an agent's move.
  A heading with no plan is not printed, and with no plan at all nothing is.
  The plans come by stage (`planned` first, `fixed` last, a plan with no stage before them), and by number within a stage, as the example shows; and the columns (the number, the branch, the open change) are as wide as the widest plan on either heading; a column no plan has is left out.
  The lines under the first heading are red and those under the second green when the output is coloured, as git colours what is not staged and what is: whose move it is is also said by the heading, so nothing rests on colour alone.
  Then comes `Not read`, with why, for a plan that could not be read.
- **The stage is a word on each line**, `planned`, `accepted`, `tested`, `built`, `reviewed` or `fixed`, then what a person needs to know: `1 question open` or `2 questions open`, `waits for person (<question>)`, `2 not pushed` and `needs a person (<role> round <n>: wb status <plan>)`, or `next: <role> round <n> (wb start <role> <plan>)`, separated by commas. `next:` names the round of the role an agent's move is (the role `waits_for` names in the JSON form), with the round `wb start` gives it, where no session of the plan runs (#722); and the planner's next round after its needs_person (#557). No word of a session is on a line: the reason is read in `wb status <plan>`.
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
  `Y`, red, says why a person must move: `Q` a question is open, `N` a session ended needing a person and `wb` names no round that `wb start` would start after it, `W` an answer waits for a person, `P` the plan is to be accepted, in that order where more than one holds, and `L` a plan with no plan's file that a person must look at, or whose next step is the planner; blank is an agent's move.
  #722 changes this (not built yet): `N` is a session of a role other than the planner that ended needing a person, with no question open, whether or not `wb` names a round that `wb start` would start after it; the planner's case stays `L`.
  A plan whose session is done and waits for the person to exit it has no letter (#770).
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
  - `watch`: the paths whose change can change what `wb status` prints, from the root of the repository or absolute: the refs of the jobs, the plans, the notes, the branches and `origin`, the folder of the tags of `wb` (`refs/tags/watchbill`, where an acceptance and a finish are), `packed-refs` of the repository and the `HEAD` of the worktree `wb` runs in (in a linked worktree its own, the refs being shared), `watchbill.yml` and `.watchbill/plans` of the working tree (what the state of a plan is read from), and the state folder of this machine, absolute, where it is known.
    A client watches them and runs `wb status` again; it never polls.
    One thing changes with time alone, and with none of these paths: `done` of a session in `running`, when it has been quiet for longer than five minutes (#770).
    A client that shows it runs `wb status` again once `quiet` would pass 300 seconds.
  Then one line to each plan, `"kind":"plan"`, in the order of the long form: the plans that wait for you, then those in the flow, then those done (only with `<plan>`); then the plans that could not be read; then the refs that are not read.
  Each field is always there:
  - `number`: the plan's name, a string; `branch`: its branch, or null;
  - `name`: the name the long form shows before the plan's hash (WB-STATUS-431), or null where it shows the hash alone, as for a plan not read (#773, format 1; example: `tests/golden/status/named.json`). A command is still built from `number`;
  - `stage`: the stage word (`planned`, `accepted`, `tested`, `built`, `reviewed`, `fixed`), or null;
  - `move`: `person` or `agent`, or null for a plan that is done;
  - `person_move`: why a person must move, or null: `question`, `needs_person`, `waits` (an answer waits for a person), `accept`, `look`;
  - `waits_for`: null, or `{"role":…,"reason":…,"name":…}`.
    For a person the role is `person` and the reason one of `question`, `needs_person`, `answer`, `accept`, `look`, `rounds` (the last round of review is fixed), with `name` the first open question or the answer that waits, else null.
    A reason that a client does not know is shown by its word, with the person as the one the plan waits for: a new reason keeps format 1 (#630).
    For a session that ended needing a person with no question open it is a person, as where a question is open (#722): `move` is `person`, `person_move` `needs_person` and `waits_for` `{"role":"person","reason":"needs_person","name":null}`, in format 1 (examples: `tests/golden/status/needs_person_no_question.json` and `tests/golden/status/review_findings_open.json`). For the planner over a file that holds questions or is not to be accepted, it is the planner with the reason `needs_person`, whose round a person starts: `move` is `person` and `person_move` `look` (#557).
    For a plan with no file or a stale one, it is the planner with the reason `look`: `{"role":"planner","reason":"look","name":null}`. A person runs the planner, so `move` is `person` and `person_move` `look`. This holds only where the plan's own state gives the `look`, and no session of the plan runs. Answers not yet folded in (#661), or a review with nothing to fix (#765), keep the person with the reason `look`. In format 1 (#810; examples: `tests/golden/status/no_file.json` and `tests/golden/status/stale.json`).
    For an answer that waits for a role it is that role, the reason `answer` and the answer's name.
    For a question the person asked back (#732) it is the role that asked it, the reason `answer` and the question's name, and `move` is `agent`: the first such question, before any other that is open, a needs_person or an answer that waits for a role. An answer that waits for a person comes before it: `move` is `person` until the person has acted, as `wb start` refuses every role until then (WB-BUILD-461). The question stays in `questions` until the role asks it again.
    Otherwise it is the role whose step follows the stage (`tester`, `coder`, `reviewer`, `fixer`), with a null reason and name; after the fix of the last round of review that the rule table allows (`review_rounds`, of the installed revision) a person checks it: `{"role":"person","reason":"rounds","name":null}`, and `move` is `person`.
    Whether a review left a finding to fix is on the change, not on the plan's ref, so after a review it names the fixer, whose session answers each finding and has none to answer after a review with none;
    `move` and `waits_for` never disagree: `move` is `person` where `waits_for` names the person, `agent` where it names a role;
    0.16.0 adds `since` to `waits_for` (#530, not built yet): `{"role":…,"reason":…,"name":…,"since":…}`, when the plan began to wait for the one it names, in the form of `rounds[].time` (UTC to the second, as `2026-11-24T09:12:40Z`), or null where no record gives a time.
    For `accept` it is the time of the commit that wrote the plan's file on the plan's ref (`[file]` or `[edit]`); for `question` and `needs_person`, of the commit on the ref that asked (`[questions]` or `[needs_person]`); for a role with a null reason, the end of the round before (the newest commit it brought back on the plan's branch), or the acceptance where no round counts since.
    It is worked out from the records each time and kept nowhere; `wb status` itself does not show it, and the format stays 1;
  - `changes`: the open changes, as the numbers the pattern prints; `questions`: the names of the open questions; `answered`: the names of the answered questions, in the order they were asked (#639);
  - `needs_person`: null, or `{"role":…,"round":…}`, the role and the round of the session that ended needing a person, the round null where no stamp of the role counts; the words are in `wb status <plan>`;
  - `review`: null where no reviewer's round counts, else `{"round":…,"findings_open":…,"fixer_after":…}` (#639): the newest reviewer's round that counts, the findings of the level `must` or `open` of that round on the plan's change (null in the list, and where the plan has no change or `watchbill.yml` has no `change_comment_bodies`), and whether a fixer's round of that number counts after it;
  - `unpushed`: how many commits are not pushed;
  - `jobs`: each job of the plan in the order of its intakes on the plan's first-parent line (#521), `{"name","hash"}`: `name` is always null, as a job has no name since #655 (the field stays, and the format stays 1, the owner on 2026-12-06), and `hash` its whole hash; empty for a plan with no jobs (a plan of the tracker) and for one not read;
  - `rounds`: each round that counts, oldest first, `{"role","round","model","ran","time","end","started"}`: `model` and `time` as its stamp holds them, `ran` in seconds from the lines of its start on this machine, each null where not known; `end` is `"completed"`, `"failed"`, `"cancelled"`, `"interrupted"` or `"brought"` (#751, a value added in format 1) from its signed end, and `"unknown"` where it has none; `started` is `"unattended"` where its stamp has `started: unattended` and `"person"` otherwise, a stamp with no such line among them (#650, a field added to format 1);
  - `running`: each session that runs, `{"role","round","runner","since","quiet","done"}`: `since` in seconds since 1970 so that a client draws its progress on its own clock, `quiet` in seconds or null where it cannot be read, `runner` null, since no start records it yet, and `done` `true` where the session is done and the plan is listed as waiting for the person to exit it, else `false`, as for a plan that is merged (#770, a field added to format 1); `move` stays `agent` and `person_move` null while it is done, as while it runs; null itself, and so is `kept`, where no state folder is known (no absolute `XDG_STATE_HOME` or `HOME`), which is not the same as none;
  - `kept`: each view kept with work not taken back, `{"role","round","view","uncommitted","commits","unread"}`: the folder as it is, the paths left uncommitted as they are, each commit as `{"commit"}` alone (its short name; `git log` or `wb status <plan>` gives the subject), and why it could not be read, or null;
  - `not_read`: null, or why the plan could not be read; then `stage` is null, `move` is `person`, `person_move` is `look` and `waits_for` is `{"role":"person","reason":"look","name":null}`.
  A ref under `refs/watchbill/` that is not read (a job of `wb add` before #655 under `refs/watchbill/jobs/`, an old ref of 0.12.0, a ref of a plan that is not as `wb` writes it) is a line `"kind":"ref"`: `ref`, its whole refname as git lists it, as it is, and `not_read`, why.
  There is no line of kind `job` since #655: a job is in a plan, and is listed in its plan's `jobs`.
- **No job is listed alone** (#655).
  A job is in a plan, and there is no heading `Jobs not planned` and no line `J`.
  A ref under `refs/watchbill/jobs/`, a job of `wb add` before #655, is listed under `Not read`, and `wb status` ends with 1.
  Under `Not read` each is one line, `<ref>  a job of wb add (before #655)`, and `wb upgrade -n -v`, which a hint there names, says how to mend it (#733).
  The short, the porcelain and the JSON forms say why on standard error: ``wb status: the ref <ref> was not read: a job of wb add before #655, which no command reads: a job is taken in only into a plan. Write its text to a file with `git cat-file blob <ref>:text > <file>`, take it into a plan with `wb plan -b <plan> -F <file>`, then delete the ref with `git update-ref -d <ref>` ``.
  A ref of 0.12.0 is listed so too, and those forms say how to write the text of each of its jobs to a file (`git cat-file blob <ref>:sources/<hash> > <file>`), take it into a plan with `wb plan -b <plan> -F <file>`, and delete the ref.
- **`wb status <hash>`** of a job of a plan, its whole hash or a prefix of 7 hex digits or more that one job alone has, shows the job as `git show` shows a commit (its hash, its source, the first 5 lines of its text and `git cat-file blob <hash>`, which prints it whole), names the plan that holds it, and shows that plan.
  `-s`, `--porcelain` and `--format json` print nothing for a job, and name its plan in one line on standard error, with 1.
  A hash of no job of a plan is said as `wb status: no plan <hash>`, with 1.
- **The stages**, in the order of the flow.
  A plan has the first that holds:
  - `fixed`: the last stamp on the plan's ref is a `[stamp] fixer`;
  - `reviewed`: the last stamp is a `[stamp] reviewer`;
  - `built`: there is a `[stamp] coder`;
  - `tested`: there is a `[stamp] tester`;
  - `accepted`: the plan's file and its acceptance are on the plan's branch, and the acceptance holds for the file;
  - `planned`: the plan's file is on the plan's branch, and not accepted: also where its acceptance is void by a job of its plan or a planner round after it ([Grouping jobs into a plan](plans.md#grouping-jobs-into-a-plan));
  - none of these: not broken down, and not listed.
  A new planner takes the plan back: only the stamps after the last `[stamp] planner` count, and with none after it the plan is `accepted` or `planned` by its file.
  A stamp of the tester, the coder or the fixer moves the plan to its heading only where a commit of that round came back, as the starts on this machine record it (#300); a round with no such record counts by its stamp.
  In the list no line of a plan holds a round, a command to run or a word for a step going on; the hint lines are the only lines with a command, each in git's form `(use "…" to …)` and off by `status_hints: false`; `wb status <plan>` names a round that brought nothing back.
  Bring a kept view back with `--take-back`: work taken by hand leaves no `taken:` line, and its round still counts as bringing nothing.
- **The questions.**
  A plan that has a question no one has answered is under `Plans waiting for you`, with how many are open; `wb status <plan>` names them on a line `questions open: <names>`.
  They are read from the plan's ref alone, as the next paragraph says (#238, #659): no `[questions]` or `[answers]` comment of the tracker counts, for a plan with a ref or without one.
  A question is asked by a commit whose first line is `[questions] <plan>.<role> q1 q2` (`[questions] <plan> q1` for the planner), which names `<plan>.<role>.q1` and `<plan>.<role>.q2`, and closed by `[answers] <plan>.<role> q1 …`, which names the questions it answers ([Answering the questions](#answering-the-questions)).
  The forms of revision 0.0.8 (a question `[question] <name>`, an `[answer] <name> …` line, and `[answer] <plan> suggested`) are not read: they open and close no question (#656).
  Other words after `[answers] <plan>.<role>` close nothing.
  A word `q2?planner` there is an ask-back (#732): its question stays open, and until it is answered or asked again the plan waits for the role that asked it, and for a person only where an answer waits for one: else it is under `Plans in the flow`, and `wb status <plan>` prints `waits for: <role> (<question>)`.
  A new question with a line `replaces: q2` closes the question of its own role that it names (`q2`, or the name as `wb answer` reads it, and one name alone), only where the person asked that one back; it is then neither open nor answered.
- **A session that needs a person** (#311).
  A plan whose last session ended with a `needs_person` that is not `none` is under `Plans waiting for you`, with `needs a person (<role> round <n>: wb status <plan>)` on its line, and no word of the session's reason (#368). `wb status <plan>` prints `waits for: person (<reason>)`, the reason as one line (each run of white space as one space, escaped, then cut so that the line is at most 200 characters as printed, with `...` at the end of a cut one, and never inside an escape), and the whole reason under `Needs a person:`, each line as written and indented by two spaces; a reason that holds a character that a prompt never holds is printed nowhere, and both say so.
  Where no question of the plan is open, as `wb answer --show` finds none, the plan still waits for a person, `N`, as where a question is open (#722): what the session needs is outside what a round can do. `wb status <plan>` prints `waits for: person (<reason>)` and, where the order of the roles gives a role a round, `(use "wb start <role> <plan>" to go on once a person has acted)`: the role whose step follows the stage (the coder after the tests, the reviewer after the build, the fixer after a review, the reviewer after a fix while rounds of review are left), never the next round of the role that asked (#639). Where the order gives a person (after the fix of the last round of review), or `wb start` would give the role no round (a fixer with no reviewer stamp that counts), or a session of the plan runs (#704), there is no such hint. The JSON form gives `move` `person`, `person_move` `needs_person` and `waits_for` a person with the reason `needs_person`.
  The planner's round is started by a person, as for any plan whose next step is the planner (#557): where its plan's file holds questions, or is not to be accepted, the plan waits for you with `L`, `next: planner round <n> (wb start planner <plan>)` on its line and the hint `wb start planner <plan>`. Where the file holds none and is to be accepted, it waits for a person, `N`, as for the other roles, and no hint to accept it is given (#722).
  `wb status <plan>` also states the facts: `questions answered: <names>` beside `questions open: <names>`, and `review round <r>: <n> findings open, no fixer round after it` (or `…, fixer round <r> after it`) for the newest review, its findings of the level `must` or `open` read from the reviewer's comments on the plan's change (`change_comment_bodies`).
  `wb status <plan>` prints `waits for: person (<reason>)`.
  After such a session `wb start` writes the text as a commit on the plan's ref, `[needs_person] <plan>.<role>`, signed with the role `start`, after the stamp and the questions commit, and posts nothing on the issue (#659); it is read as a questions commit is, so an unsigned one breaks the ref, and so does one whose first line is not `[needs_person] <plan>` or `[needs_person] <plan>.<role>` for its own plan, as `wb start` writes it; one signed without `start`, or naming another plan or repository, counts for nothing.
  Where the commit cannot be written, `wb start` says so as a limit with the text whole, and posts nothing.
  It is read from the ref alone: a `[needs_person]` comment of the tracker is never read, so a plan begun before 0.12.0 shows none.
  It stays until the next start of any role on the plan (the next stamp that counts, unless a `[revert]` took it back): a questions commit, an answers commit (so `wb answer`), a flag and a comment do not close it, and a plan that is done waits for no one.
  A `needs_person` that the new session writes opens a new one.
- **Questions and answers on the ref** (#238).
  Where the plan's ref holds a stamp (#333), a commit of `wb plan` or a questions commit, `wb status` reads the questions and the answers from the commits of the ref alone, from that stamp on with no questions commit needed, and runs no `issue_comments` for it: a question is a commit that `wb start` wrote after its session, signed with the role `start`, and an answer is a commit that `wb answer` wrote, signed with the role `answer`.
  An answer typed at the tracker is not read: it is given with `wb answer`, as the hint under `Plans waiting for you` says. Until #708 `wb status` also said so on standard error for each plan with an open question.
  A commit of questions or answers that is unsigned, signed by a key without its role, or whose tree is not the tree of the commit before it, breaks the ref as a stamp does (see the stamps below), and nothing on it counts; with no `.watchbill/signers` each counts for nothing, and `wb status` says once that nothing is signed.
  A plan whose ref holds no stamp, no commit of `wb plan` and no questions commit, or has no ref, has no question open and no answer (#659): `issue_comments` is still run for it, as for a plan begun before, but no `[questions]` or `[answers]` line of it counts, so a forged `[questions]` comment opens no question.
- **The stamps** are the commits on the plan's ref that count (#236).
  `wb status <plan>` lists each under `Worked out from:`, with whether it counts and why not (unsigned, a key without `start`, a stamp of another plan, a commit over 64 KiB).
  Where the default branch holds no `.watchbill/signers`, or one with no key, none counts, and it says once that nothing is signed, so nothing counts (#323).
  A `[stamp]` or `[revert]` comment decides no round and no step.
  The questions and answers of a plan are commits on the ref after the stamps (#238), so a marker on the ref takes them back, whether its copy is posted or not.
- **Without `issue_comments`** in `watchbill.yml` `wb status` says once on standard error that nothing is read from the tracker, only where a plan it reads has no stamp on its ref.
  The questions and answers are read from the ref all the same, so a project with no `issue_comments` or `issue_comment_bodies` runs a job from the first round of the planner of a plan to `wb accept` (#333, #659).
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
- **`wb status <plan>`** prints that plan whatever its state, under its heading as the list does, with the hints that go with it and its title (the first line of `issue_address`, escaped) last on its line, then the lines for each acceptance that holds, then `Sessions:` (#284): for each stamp that counts on the plan's ref, oldest first, `  <role> round <n>, <time>, <12 hex digits of the stamp>`, and `, unattended` after it where the stamp has `started: unattended` (#650), with below it `    end: <word>` and `    ran: <n> seconds`, from its signed end (#680), and `    came back: …` (the lines of its `back` on this machine, such as `taken: <commit> <subject>`, joined by `; `, or `not known on this machine`; the lines of the start, diagnostics, and a note of `refs/notes/watchbill`, which is not signed, changes nothing), then `questions open: <names>` where a question is open (in the order they were asked; the list says only how many), then, where an `[answers]` first line names a role (#226), `waits for: <role> (<question>)`, for the newest such answer, as `waits for: tester (54.build.q3)`, unless that role has a stamp on the plan newer than the answer (it has acted since; `person` has no stamp), and `waits for: person (…)` where a person is to act, then `branch: <name> at <12 hex digits>`, the plan's branch and its head, whatever branch is checked out (#299).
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
  It prints `Stamp, on <ref>, signed by <who>:` with the stamp's lines, `Taken back: by a [revert] marker` where a marker took it back, `Base: <hash>` (the commit it was made from), `Commits` (those its signed end names as taken back, newest last, each with its subject, #680), `Last: <hash>` (the newest of them), `Ended: <word>` and `Ran: <n> seconds`, from its signed end.
  A listed commit that does not descend from `Base:` has a line `Not from Base: <hash>, a commit that does not descend from Base`: a hint for a person, which decides and counts nothing.
  A commit with an empty subject is listed with its hash alone.
  A commit the end names that is no commit of this repository is left out and counted, and a session whose end names none, or that has no end, has `Commits: none`. No note is read.
  More hex digits than a hash has name nothing, so a hash of 41 digits or more in a SHA-1 repository ends with 1.
  It prints hashes, never a command: `git checkout <base>` and `git checkout <last>` are what recover its input and its result.
  How it ended and how long it ran are read from its signed end alone, the same on any machine (#680); a session with no end that counts has `Ended: unknown` and no `Ran:`.
- **A job that changed** (#240).
  `wb status <plan>` says `job changed: …` where the newest job of the plan was read by `issue_text` (its source is that pattern with `{issue}` filled, as `wb plan add --from` of 0.12.0 wrote it, or as `--source` gave it; the plan is the one named `<plan>`, or `<tracker>/<plan>`) and `issue_text` prints other text now, by the hash of the text as a blob.
  A person takes the new text into a plan with `wb plan -b <plan> --from <adapter> <number>`: `wb status` takes nothing in and writes nothing.
  The list runs no `issue_text`, and a job that the pattern did not read is not looked at.
  A pattern that fails is said on standard error, and the status is the same.
- **What it reads:** the branches with git, the plan's file and its acceptance from the branch with `git show`, never by switching branches, and the comments through `issue_comments` and the change through `change_of_branch`, each once for each issue listed (`issue_address` for one issue, and `issue_text` once for one plan, where it read the newest job of the plan, #240).
  A plan of `wb plan` is no issue, so neither `issue_address` nor `issue_comments` is run for it; `issue_text` still looks at a job read from the tracker (#240, #558).
  Where `issue_address` fails for one plan, the title is left out and said in one line on standard error, the rest is shown, and the status is the same (#558).
  `change_comment_bodies` is run for the long form and the JSON form of one plan with a review, never for `-s` or `--porcelain` (#639); where it fails, the count of the findings open is left out in the same way.
  It writes nothing, and asks the network only through those patterns.
- **The exit status:** 0 when every plan could be read; 1 when a pattern failed for a plan (it is listed last, under `Not read`, with why; the others are printed); 2 when it was used wrongly, Watchbill is not set up, or no default branch is found.
- **It is not a dashboard** ([Not goals](goals.md#not-goals)): a list in the terminal, of now, for one repository.

## Answering the questions

A session asks what only a person can settle, in one commit for the session on the plan's ref (#145, #238).
`wb answer <plan>` shows each open question in the terminal and writes the answers on the plan's ref, in the form the next session and `wb status` read.
The questions and the answers stay on the plan's ref, where the team, the next session and an assessor read them; nothing of them is read from the tracker or posted to it (#659).

A question takes one line, and the rest is folded under `<details>`, which GitHub and GitLab show closed:

```text
[questions] 54.tester q1 q2
q1: Decide: is one part of the brake's rule left without a test?
<details>

Why it comes up: the issue wants every part tested. The tester may not read what it needs to test this one.

1. (tester) Let the tester read the two files of tests, and the part is tested.
2. (person) Change the plan's file and accept it again, and the part goes.

Suggested: 1, because nothing else shows when that part breaks.

Details: `tests/brake.c`, `tests/bench.h`, row TR-3.

</details>

q2: …
```

```sh
wb answer 54                    # each open question, one at a time
wb answer 54 --show             # read every open question, answer none
wb answer 54 --details          # the same as the first, with the details of each
wb answer 54 --suggested        # every suggestion
wb answer 54 tester.q1 2        # one answer, without asking
wb answer 54 tester.q1 2 q3 1   # several answers, in one call
wb answer 54 --suggested q3 2   # every suggestion but the question named
wb answer 54 q3 "only the first command"   # a question of the planner
wb answer 54 --amend tester.q1 2           # amend an answer before the next round reads it
```

A choice starts with the role that acts on it, in brackets (#226): `tester`, `coder`, `reviewer`, `fixer`, `planner`, or `person` for a person's own step (any other word in brackets is no role, and the person is asked), such as changing the plan's file and accepting it again.
A choice that changes the plan's file is `(person)`.
So the answer says whose move is next, and `wb status <plan>` says it too ([Where each plan stands](#where-each-plan-stands)).

- **What it shows:** each open question of the plan, in the order asked, as one block: its name, what the person decides (`Decide:`), `Why it comes up:`, the choices and the suggestion (#732).
  The plan is named once, at the top, and a question without it: `q2` for the planner's, `tester.q1` for another role's.
  The role before a choice is left out where every choice names the role that asked.
  The `Details:` of a question, the paths, rows, tests and code it rests on, are shown by `d` or with `--details`.
  A question with no `Decide:` or no `Why it comes up:`, as one of before, is shown whole, and it is said that it is not in the form.
  A question is open until an answer names it or another replaces it after an ask-back, as `wb status` reads it, and a question a `[revert]` marker took back is not shown.
  The questions of revision 0.0.8, one `[question] <name>` comment each, are not read, and none is shown (#656).
- **What it asks:** how to answer is said once, before the first question.
  Enter takes the suggestion.
  A number takes that choice; a number that is not one of the choices is asked again.
  Any other text is the answer in words.
  A choice takes the role it names.
  For words, or a choice with no role, it asks which role acts on the question, and Enter takes the role that asked; a word that is no role is asked again.
  `d` alone shows the details of the question, and the question is asked again.
- **To ask back** (#732): `?` and words, as `? which train is meant`, ask the role that asked, in place of an answer.
  It is written in the commit of answers of that role, as `[answers] 54.tester q1>tester q2?tester` and a line `q2?tester: which train is meant`, and `wb` starts no session for it.
  The question stays open. The next round of the role is brought the ask-back with its questions and answers, and asks the question again in other words, as a new question that names the old one in a line `replaces: q2`.
  A `?` with no words is a slip, and the question is asked again.
- **On the plan's ref** (#238, #659).
  The questions are those of the plan's ref alone; a plan whose ref holds no stamp and no questions commit has no open question, and `wb answer` says so and ends with 0.
  A word that is no plan, with neither a ref nor a branch, is refused with 1 and nothing is written; where it is the branch of a plan, the refusal names the plan (#818).
  It says what it will write, then writes one commit for each role on the plan's ref, in the order the questions were asked, signed by the person with the key git signs with (`watchbill.signingkey`, else `user.signingkey` with `gpg.format` ssh), which `.watchbill/signers` of the default branch must hold with the role `answer`, and pushes each to `origin` with no force.
  It runs no pattern of `watchbill.yml` and posts nothing, no copy either, and says `wb answer: wrote <n> answer commit(s) on <ref>: <commits>.`
  Before it writes anything it ends with 1 where there is no list, the key is not in it with `answer`, git has no signing key, `origin` is not named so where there are remotes, or the ref is not as `wb` writes it.
  `--show` writes nothing, so it needs no key.
- **What it writes:** the first line of each commit is `[answers] 54.tester q1>tester q2>person`, the role that acts after each question, then `q1: 2` and `q2: <words>`, a line each.
  A question of 0.10.0 or before, whose choices name no role, is answered as before: `[answers] 54.tester q1 q2`, no role asked and none written.
  Nothing is written until every question shown has its answer: an input that ends first, or Ctrl-C, writes nothing.
- **`--show`** (#225) prints each open question, as it is laid out when `wb answer` asks, the questions apart by one empty line, to standard output, so it can be piped to a pager.
  It asks nothing, posts nothing and writes nothing, and ends with 0; with no question open it says so, as `wb answer` does.
  With `--suggested`, or with a question and its answer, it ends with 2.
- **`--details`** (#732) shows the details of each question with the rest of it, when it is asked or with `--show`.
  With `--suggested`, `--amend`, or a question and its answer, it ends with 2, as no question is shown.
- **`--suggested`** takes every suggestion and names the questions that have none, which stay open.
  A suggestion is written out, as `q1: 1`.
- **`<question> <answer>`** answers one question without asking: `tester.q1`, or `q1` for the planner, whose questions are `<plan>.q<n>`.
  The answer is read as at the terminal, and a number that is not a choice is refused with 1.
- **Several answers** (#181): the pairs `<question> <answer>` repeat, and `--suggested` goes with them: the suggestion is taken for every open question the pairs do not answer.
  One `[answers]` commit is written per role, in the order the questions are named (with `--suggested`, in the order asked).
  It is all or nothing: if any pair names a question that is not open, or a number that is not a choice, nothing is written and it ends with 1.
  A question named twice, by one word or by two (`q1` and `planner.q1`), is refused with 2.
- **The role in a pair or with `--suggested`:** `<question> <answer>` and `--suggested` ask nothing: the answer takes the role of its choice, and the role that asked where the choice has none or the answer is in words.
- **The plan's file.**
  Where the answer's role is `person`, `wb answer` says after writing that the file is to be changed and accepted again (with `wb accept`) before the role is started again.
  An answer to a role is not said so.
  For a question of the planner the message is that of the planner: start `wb start planner <plan>` again to fold the answer into the file, and accept the file with `wb accept <plan>`, a plan of `wb plan` or a file written by hand.
  It never changes the file.
  A question of 0.10.0 or before, whose choices name no role, says it with the line `changes the plan's file: yes`, as it did.
- **`--amend`** (#553) amends answers that were given, as `git commit --amend` does: `wb answer <plan> --amend <question> <answer>...`.
  It writes a new commit on the plan's ref, signed as an answer is (the role `answer`), with the answers amended alone and a line `amends: <commit>` in its header for each answer commit it takes the place of; the old commit stays where it is.
  The next round of the role that asked is brought the amended answer and not the one it took the place of.
  `wb answer <plan> --show` and `wb log` show both, the old one marked `amended`; `wb status <plan>` marks it too, and `wb status --format json` has the field `amended`, the names of the questions, for a plan that has one (format 1, a field added).
  An answer may be amended until the next round of the role that asked starts.
  After that it ends with 1, names the round that read it, and writes nothing; so it does for a question that is still open (answer it with no `--amend`), and where any one of the pairs is refused.
  A round that read an answer and asked the question again by its own `[questions]` has not used it, and the answer is amended.
  It ends with 2 with no pair, with `--suggested` or `--show`, or twice. On a plan whose answers are not on its ref it ends with 1.
  An empty answer is refused with 1.
  Under `--amend` a bare `q<n>` that is no question of the planner names the one asked question of that number, while a plain `wb answer` keeps `q<n>` for the planner; `tester.q1` names it whole.
  A record on the ref that says `amends:` after a round of the role that asked has read the answer amends nothing: `wb status`, `--show`, `wb log` and the next round ignore it as an amendment.
- **No answer with no letter or digit** (#553): words such as `.`, `..`, `...` or only spaces are a slip and not an answer.
  Typed, the question is asked again; as a pair, or amended, it ends with 1 and writes nothing.
- **A change with no plan** has no ref, and so no questions to answer (#659): the questions of its reviewer or fixer are written nowhere, but said on standard error as a limit ([The stamp and the session](sessions.md#the-stamp-and-the-session)), and `--change` is no word of `wb answer`, refused as not known with 2.
  Plan the change with `wb plan`, and its questions are answered as a plan's.
- **What it reads:** the commits of the plan's ref alone, and nothing of the tracker (#659).
- **The exit status:** 0 when the answers are written, or no question is open, which it says; 1 when it was refused (a word that is no plan among others), or the input ended before every question was answered; 2 when it was used wrongly or Watchbill is not set up.

## Taking a step back

There is no command that moves a plan back: `checkout` (#366) was cut by #658, and `revert` went before it, in revision 0.13.0.
Both are no command, and end with 2.
A person reads what was done on a plan with `git log refs/watchbill/plans/<plan>`, or with `wb log <plan>`, and takes work back with git.

- **The end of each session is recorded.**
  After the take-back, `wb start` writes a signed commit on the plan's ref, `[end] <the stamp's hash>`, with `branch:` and `head:`: the branch the take-back left and its head, the last commit taken back, or, for a session that committed nothing, the head it found.
  A session of 0.12.0, or one that did not end, has none.
- **A round that a take-back ends** (#751): the end is `brought` where it brought the round's work into the plan, else `interrupted` ([The view](view.md#the-view)). It says no `seconds:`.
- **A kept view:** where the take-back keeps the view, the end of the session names no branch and no head, as what it did is not all on the branch.
- **An end counts** only right after its own stamp, and only the first end of it: an end written later would name another head for the session.
- **A `[checkout]` commit** that the command `checkout` of 0.13.0 wrote is no commit `wb` writes since #658: a plan's ref that holds one is not as `wb` writes it, and nothing on it counts. A comment `[checkout] <role> round <n>` on a change with no plan is read as no marker.
- **A `[revert]` marker of 0.12.0** is still read as it was: the stamp it names, and every stamp, question and answer after it up to the marker, do not count; a `[revert] planner` counts for nothing.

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
- With no plan's file, the session may change paths that are not known, so the reviewer starts only with `classed: []` in `watchbill.yml` ([Classed code](sessions.md#classed-code)).
- For a runner `wb` cannot start, `wb prompt reviewer --change 174 --stamp` prints the stamp to post by hand, and `wb prompt reviewer --change 174` the prompt.

Then the team adds the rest when it is ready:

- **The fixer,** in the same way: `wb start fixer --change 174`.
- **Plans with no file:** the tester, the coder, the reviewer and the fixer are handed out for a plan, and work from the issue's own numbered items.
- **The planner and the acceptance:** once a plan has a file, the chain's gates bind.
  The file must be accepted, and the file and its acceptance committed, before any role of the plan is handed out.
- **No hand-on:** `wb` hands nothing on from one role to the next.
  A person or the team's own script starts the next role ([Not goals](goals.md#not-goals)).
