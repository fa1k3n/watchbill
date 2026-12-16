# Sessions

How `wb start` starts a session of a role: what it checks, the runner, the stamp, the patterns of `watchbill.yml`, and what it does not do.

## Starting a session

`wb start <role>` starts a session of a role in the person's terminal (#84).
One command checks what `wb prompt` checks, posts the stamp, and starts the session with the model and the effort of the stamp.
A person writes no stamp, no shell and no model name.

```sh
wb start planner fixes
wb start tester fixes
wb start coder fixes
wb start reviewer fixes
wb start fixer fixes
wb start reviewer --change 174        # a change with no plan
```

Each takes the words `wb prompt` takes for its role, `--runner <name>`, `--prompt`, `--ignore-local`, `--ignore-kept`, `--ignore-held` and `--ignore-no-must` ([The view](view.md#the-view)); `wb start <role> <plan> --take-back` takes a kept view back and takes no other option.

`wb start <role> <plan> --unattended` (#650) starts a session where no person is present, as from a CI job: it is asked for by name, and never the default.
It makes every check of a start in its order but the terminal's (check 5), and runs the session in the foreground with no terminal; it ends with 0 where the session ended with 0, and with 1 otherwise.
It runs the runner's `unattended` in the place of its `start` (#788): a command that runs the session to its end with no prompt, as `claude -p --permission-mode bypassPermissions` does ([Two runners, worked](#two-runners-worked)), for a session started with `start` would wait at its prompt for a person who is not there.
Its stamp has the line `started: unattended`, and is signed by a key that `.watchbill/signers` holds with `unattended` ([The signed acceptance](plans.md#the-signed-acceptance)); a key with `start` alone is refused with 1, naming the key and `unattended`, before anything is written.
A guard is a person's to pass: with `--ignore-local` or `--ignore-kept` it ends with 2 before any other check, naming the flag, and writes nothing.
With `--prompt`, `--stamp`, `--parts`, `--show-origin` or `--take-back` it ends with 2 and writes nothing.
Every role, the form with no role and `-n` take it.
It is also refused at every gate that a person would otherwise have held (#651), after the checks up to the terminal's and before the CI's, or, where the last stamp on the plan's ref has no end, in the place of the check `held` (#718), before the rule, the class and the runner and before anything is posted or written: a reviewer or a fixer round past `review_rounds`, each open question of the plan of any role, a last round that ended with a `needs_person` that is not `none`, a last stamp with no record of its end or one that ended `failed` or `interrupted`, the tester, and the coder and the fixer with no plan's file or where `tests` of `watchbill.yml` names no path that the branch holds (`change_to_an_existing_test`, #758), and every role but the planner with no plan's file (`change_under_watchbill_folder`).
It names every gate that holds, not the first alone, each on a line of its own `wb start <role>: limit: …`, and ends with 1; `-n` lists each as `blocked: limit: …`.
Where `watchbill.yml` has no `tests` at all, the line of `change_to_an_existing_test` says that the key is missing and what to add (#789): `tests: [tests]` where the branch holds a folder `tests/`, else `tests:` with the paths of the project's tests.
Where the gate holds for another reason too, as it always does for the tester, that reason is said first: the key alone does not let the role start.
A start at a terminal is refused at none of them: the person decides.
No role is refused because its key signed another role's stamp: each session holds its own role (`may_not_also_hold`).
`docs/rules-held.md` says, for each key of the rule table, where it is held for such a start.

Where `wb status` says that the plan waits for a person from an answer that names `person` (WB-STATUS-441), `wb start` of every role on it, at a terminal or with `--unattended`, is refused with 1 before anything is posted or written, and no line of the start is kept (#796):

```text
wb start coder: limit: fixed-round waits for you: tester q1 asks to change the plan's file (wb plan edit fixed-round, then wb accept fixed-round).
```

`-n` lists it as `blocked: limit: …`, with the check `waits`.
`--take-back`, `--prompt`, `--stamp` and `--parts` start no session and go on as before.

A plan is made only by `wb plan -b`: `wb start` of every role, in every form, on a word that names no plan, the number of an issue included, is refused with 1 before it says a round, runs a pattern or writes anything (#766):

```text
wb start coder: limit: there is no plan 11-keys. wb plan list lists the plans. Nothing written.
```

Where the word is the hash of a job of a plan, or a prefix of 7 hex digits or more of one, the plan is named too: `there is no plan 179f74aab48a; it is a job of plan edf57dd3fb0c.`
`-n` lists it as `blocked: limit: …`, with the check `prompt`.

`wb start <role> <plan> -n` (`--dry-run`; `<plan>` is `--change <change>` for a reviewer or a fixer of a change with no plan) says every reason the start is refused, in one run, and writes nothing.
Each check is made in the order of a start, and none ends the run.
A reason is a line on standard output, `blocked: limit: <why>` or `blocked: guard: <why>`; a guard names the flag that passes it, a limit none, and a guard that a flag given passes is not said.
A check that asks the network, as the CI of a reviewer by `change_checks`, is not made, and is said as `not checked: <why>`.
Where nothing blocks, the first line is `would start <role> on <plan>`, then `runner: <name>`, a line `resource: <name>` for each resource the session would take, in the order of their names (#388), and `view: <hash>`, and it ends with 0; where something blocks, it ends with 1.
It makes no view, no line of a start, no stamp, no post and no branch, and it does not read the planner's issue.
A pattern of `watchbill.yml` is never run: where a start would run one to work out the change or the round, or to bring in the issue's text and the comments, the pattern being there is checked, and the run is said as `not checked`; a pattern that is not there is a limit, as in a start.
The making of the view and the proxy of a runner with `reach` write, and are not made; the binds, the sandbox and the program of `wb` are checked.
With `--prompt`, `--stamp`, `--parts`, `--show-origin`, `--take-back`, `--list` or `-v` it is used wrongly (2).
With `--unattended` it makes the checks of an unattended start, its key among them, and says no reason that only a terminal gives.
`wb status <plan>` hints at it under a plan that is stale, or written and not accepted.
Run it anywhere inside the repository.

`wb start <role> <plan> -n --format json` (#381) is plumbing: the same checks as one JSON line, for the menu of the extension.
`wb start <plan> -n --format json`, with no role, is one such line to each role of the rule table, in its order, the officer last; without `--format json` a start with no role ends with 2.
`--format` takes `json` alone, given once, as `--format json` or `--format=json`, and only with `-n`; otherwise it ends with 2 and prints nothing on standard output.
The status is that of the text: 0 where the role would start, 1 where it would not, and with no role 1 where any role would not.
Standard output holds JSON lines alone, each `"format":1` and `"kind":"start"`, a later `wb` only adds fields, and a field that changes its meaning or goes away is `"format":2`, which the owner decides; what goes to standard error is not part of the form.
Each field is always there, in this order:
- `plan`: the plan, as its whole hash, or null for a change with no plan; `change`: the change given, or null where none is given or a dry run does not work it out;
- `role`; `round`: the round the start would take, as the text works it out or the stamps on the plan's ref give it, or null where it cannot be told, as for a fixer with no review before it, or the officer;
- `unattended`: true where `--unattended` is given (#650), else false;
- `would_start`: true where no check blocks;
- `blocked`: each check that blocks, in the order of the text, as `{"check":…,"refusal":…,"flag":…,"gate":…,"words":…}`: the check's word, `limit` or `guard`, the flag that passes a guard or null, `gate` the key of the rule table or `question`, `needs_person` or `end` for the check `gate` of an unattended start (#651) and null for every other check, and the words the text says of it, the whole refusal with its lines joined by a line feed and no label.
  The check words are `waits` (the plan waits for a person from an answer), `prompt` (what `wb prompt` checks, the acceptance among them), `signers`, `ref`, `held`, `kept`, `branch`, `rule`, `limits`, `class`, `organisation`, `runner`, `reach`, `resources`, `start`, `model`, `program`, `terminal`, `ci`, `local`, `binds`, `state`, `sandbox`, `settings`, `bring_in`, `post`, `round`, `stamp` and `gate`, made only with `--unattended`; a client shows a word it does not know as it is;
- `not_checked`: each check a dry run does not make, as `{"check":…,"words":…}`, its words those of the text's line `not checked:`: `round`, `change`, `rule`, `ci` or `bring_in`;
- `runner`: `{"name":…,"model":…,"reach":[…]}`, the runner, the model of its `start` (null where it is not worked out) and each entry of its `reach` as `<host>:<port>`; null for the officer, whose line is a limit `prompt`, as it has no prompt in this revision;
- `resources`: the resources the session would take, in the order of their names, and none where it would not start;
- `view`: what the text says on its line `view:` (the hash of the view's list, or `none` for the planner) where the role would start, else null.

The examples are in `tests/golden/start/`: `would_start.json`, `blocked.json`, `whole_plan.json` and `unattended_gates.json` (#651).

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
   That limit is a person's: `wb` hands no role on ([Not goals](goals.md#not-goals)).
3.
   The class: no classed code is worked on by a session started here until a session sees only its files (#65).
   See [Classed code](#classed-code).
4.
   The runner has `start`; otherwise 1, saying to use `--prompt`.
   With `--unattended` the runner has `unattended` too (#788); otherwise 1 (`limit:`), naming the runner and the organisation's file, and no flag passes it.
   Each resource the session takes is one the organisation's file names (#388): those of the runner's `uses`, of the role's `resources` in `watchbill.yml` (a map from a role to its list, as `resources: {tester: [gpu-0]}`) and of the plan's `resources`, together, each once.
   Otherwise 1 (`limit:`), naming the resource and where it is written.
   A name written twice in the role's `resources`, or not in the form of a name, is refused with 1, naming the place.
   No word of `start` is 128 KiB or more once filled: Linux hands a program no longer word.
   Otherwise 1, saying to use `--prompt`.
   A program that `start` names by its path is there, as a session in a sandbox that cannot find it is said only on the terminal (#202); otherwise 1, naming it.
5.
   Standard input and standard output are a terminal, but for a start with `--unattended`, which makes no such check (#650).
   Otherwise 1, naming #65 and `--unattended`: no session is started out of a person's sight before the sandbox, unless it is asked for by name.
6.
   No local change to a file of the view, for a session of a plan with an accepted file, and none in the whole checkout for the planner and a role with no plan's file ([The view](view.md#the-view)).
   Otherwise 1, naming the files.
7.
   The view, for every session (#202): no bind of the runner holds or lies in the checkout, the folder of the organisation's file or the state folder; there is a state folder; bubblewrap is at `/usr/bin/bwrap` and can make a sandbox; the plan's branch, or the default branch before it is there, names a commit; the view is made; and a program that `start` names by its path lies, as written and as resolved, under what the sandbox holds: `/usr`, `/bin`, `/sbin`, `/lib*`, `/etc` and the runner's `binds` (#202).
   Otherwise 1, saying why.
   Where unprivileged user namespaces are off, bubblewrap cannot make a sandbox, and its own words are said.

Then `watchbill.yml` must have `issue_comment`, or `change_comment` for a change with no plan.
Without it the command is refused with 1, and nothing is posted.

### The runner

The runner is `--runner <name>`, or else the `default` of the organisation's file ([Confidentiality](plans.md#confidentiality)).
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

- **The stamp of an issue** (#236) is written as a commit on its ref and pushed to `origin` before the session, as [The stamp on the plan's ref](#the-stamp-on-the-plans-ref) says; a plan of `wb plan` posts no copy of it (#365); a plan with no commit of `wb plan` on its ref, begun before, has its copy posted as below where `watchbill.yml` has `issue_comment`. Where no copy is posted, the session starts; only `wb start -v` says so, in the line `stamp <short> recorded on refs/watchbill/plans/<plan> (not posted to the tracker)` (#708).
- **The stamp.**
  `wb` says on standard error what it will post.
  It then runs `issue_comment` with `{issue}` filled and the stamp on standard input: the line `[stamp] <role> round <n>`, then the lines `wb prompt --stamp` prints, with `runner:` the runner it starts and `ran:` its `model` line (#336), and before the parts the line `reach:`, the endpoints the session reaches split by a space, or `reach: none` (#195).
  Straight after it, where the session takes any resource, the line `resources:` names each, split by a space, in the order of their names, local and shared, by their names in the organisation's file (#388); where it takes none, there is no line.
  Its last line is `started:` (#650), after every line a stamp had before: `started: unattended` for a start with `--unattended`, which no person started, and `started: person` for any other; `wb prompt --stamp` gives the stamp of a person's start, with `started: person`.
  A stamp with no line `started:`, as every stamp before #650, is read as `started: person`.
  A reviewer or a fixer with no plan posts it by `change_comment`, with `{change}` filled.
  What the command prints goes to standard error.
  When it ends with anything but 0, nothing is started, and `wb` ends with 1.
- **What ran** (#336).
  Every stamp has the line `ran:` after `model:`: the `model` line of its runner in the organisation's file, or `ran: unknown` where `wb prompt --stamp` is given no runner, or one the file does not name.
  A `model` line with a control character or a line break is refused.
  Where `ran:` differs from `model:`, `wb start` says so in one line before the session.
  `wb status <plan>` shows it beside each stamp that counts, and `wb status --session` with the stamp's lines.
- **The session.**
  `wb` runs the runner's `start`, or its `unattended` for a start with `--unattended` (#788), its words filled: `{model}` and `{effort}` are those of the stamp, and `{prompt}` is the whole prompt as one word.
  Nothing goes through a shell.
  It runs at the root of the checkout, in the foreground, in the person's terminal, in its view, in bubblewrap (#202): of the paths of its plan's file, or of every file of `HEAD`, which `wb` says first with `-v`.
  Without `-v`, `wb start` says one line before the session, `wb start <role>: round <n> of <plan>, <runner> (<model>), in a view`, and after it one line that names each commit of the round on the plan's ref (#733). What a person must act on is said with or without it.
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
  The planner's session has no login to the tracker, and needs none: before the stamp is posted, `wb` runs `issue_text`, with `{issue}` filled, as the person, outside the sandbox, read through the cap of a text file (1 MiB).
  What `issue_text` printed, the issue's text alone, goes into the view whole and byte for byte as `.watchbill/issue/<plan>.md`: nothing is ever cut from it.
  `.watchbill/issue/<plan>.questions` holds the planner's commits of questions and answers of the plan's ref that count and that no marker took back, whole and in order, and is empty where the ref holds none (#238, #659): see "Questions and answers on the ref (#238)" under [Where each plan stands](status.md#where-each-plan-stands).
  Nothing of the tracker is read for them, and `issue_comment_bodies` is not run, whether the ref holds a stamp or not (#659).
  No stamp and no other comment is brought in.
  Both are read-only in the sandbox and never taken back.
  The stamp holds the SHA-256 of the first, `issue_text: <sha256>`, before its parts, and the planner writes the same under `from`.
  Where a line is not in `watchbill.yml`, a pattern fails, prints more than 1 MiB, or `HEAD` holds `.watchbill/issue`, the start ends with 1, as a limit naming it, and nothing is posted or started.
  Without `issue_text` the start is refused, naming the line, which `wb upgrade` adds.
  The ref of a plan holds the plan's commits before any stamp, and a commit of `wb plan` counts as the ref as a stamp does (#333): the first round of the planner of a plan is read from the ref, and it brings in no question, whatever a comment of the tracker says.
  A question or an answer left on the tracker by a plan begun before is not read and is said by no notice (#659): it is asked again by the next round of its role, and answered with `wb answer`.
  `issue_text` is a pattern of its own because no rule can tell the end of an issue's text from the lines a tracker prints around a comment (the second look at #297): `issue_address`, which prints the comments too, is not read for it.
- **The planner's questions** (#295).
  The planner posts nothing: it writes each question in full in the plan's file, under `questions`.
  After the session, where a commit of its view was taken back, `wb` reads what is asked already from the plan's ref, and writes the questions of the file that are not there yet as one questions commit on the ref after the stamp (#238: signed with the role `start`, pushed with no force), and says `wrote the questions as the commit <c> on <ref>`, but for a plan, of which only `wb start -v` says it, as `questions <short> recorded on <ref> (not posted to the tracker)` (#708); nothing is posted (#659).
  Where the commit cannot be written or pushed, the questions are said whole on standard error, with what to do, and the start ends with 1; a message over 48 KiB is not written.
  The tracker is not read for them (#333, #659): the plan's ref alone is read.
  It reads the plan's file from the last commit it took back, not from the working tree.
  A question that holds a control character (but a line break or a tab), a line separator or a bidirectional control is written by no one: `wb` names it escaped, as a limit, and ends with 1.
  The commit's message: `[questions] <plan> q1 q2`, then for each question its line `q<n>: Decide: <one line>` and the rest under `<details>`, as the file has it.
  A file with no new question writes nothing.
- **The next step after a planner round** (#299).
  Where the round's file came back onto the plan's ref, at the end of the session or by `--take-back`, and the start ends with 0, `wb start` says the next step as a hint in git's form, on standard error, and names no checkout: `(use "wb answer <plan>" to answer them, then "wb start planner <plan>" to plan again)` where the file holds questions, `(use "wb accept <plan>" to accept the plan)` where it holds none. The plan is named by its name, or by the first 12 hex digits of its hash where it has none or another plan holds the same name.
  A take-back writes no questions commit yet (#606), so after one whose file holds questions no hint is given.
  `status_hints: false` in `watchbill.yml` turns it off, as it turns off the hints of `wb status`, and so does `-q`.
- **What every other role reads and writes** (#153).
  The tester, the coder, the reviewer and the fixer have no login either, and need none: their prompts name no program of the tracker.
  Before the stamp is posted, `wb` runs, as the person and outside the sandbox, each through the cap of a text file (1 MiB): `issue_text` of the issue, and for the reviewer and the fixer `change_text` and `change_comment_bodies` of the change; `issue_comment_bodies` is not run (#659).
  It writes what they print into a new folder of its own, which the sandbox holds read-only at `/run/watchbill/in`, `{brought}`, outside the view's tree: `issue.text`, the issue's text, whole; `questions`, the commits of questions and answers of that role on the plan's ref (`[questions] <plan>.<role>`, `[answers] <plan>.<role>`) that count and that no marker took back, whole and in order, and empty where the ref holds none (#238, #659): nothing of the tracker; and for the reviewer and the fixer `change.text`, the change's description, whole; `change.comments`, the comments of the change whose first line is `[reviewer] <on> round` or `[fixer] <on> round`, and not `[review]` or `[fix]` as `wb` wrote them until 0.13.0 (#656); and `change.diff`, the diff of the branch against its merge base with the default branch, of the paths of `changes` and the role's `reads` only (of every path where there is no plan's file, and of none where that list is empty), with `--submodule=short`, `--no-ext-diff` and `--no-textconv` whatever the person's git config.
  Its first line is `wb`'s own: the ref and the commit the diff ends at, and its base, as the checkout holds them; nothing is fetched, so a branch behind the server's shows there.
  Where the plan is none, there is no `issue.text`, and `questions` is empty: a change with no plan has no ref, and no question is brought in (#659).
  For a plan of `wb plan` (#605), `issue.text` is the text the planner had, and no `issue_text` is run with the plan's name; a dry run says it brings in the plan's own text.
  A line missing, a pattern that fails, more than 1 MiB, or a diff that cannot be had ends the start with 1, as a limit naming it, before anything is posted.
  Without `change_text`, the reviewer and the fixer are refused, naming the line, which `wb upgrade` adds.
- **What `wb` posts for a session** (#153).
  A session posts nothing.
  It writes in `/run/watchbill/`, beside `{description}`: `{questions}`, each question in full, from a line `q<n>: Decide: <one line>`; `{change_comment}`, the reviewer's findings or the fixer's answers; and `{needs_person}`, what only a person can settle.
  After the commits are taken back, `wb` reads each as it reads the description (a plain file of 64 KiB at most, never through a link, UTF-8, with no control character but a line break or a tab, no line separator and no bidirectional control) and says on standard error what it will write or post, then does so, as the person, outside the sandbox.
  The questions of the tester, the coder, the reviewer and the fixer that the plan's ref does not hold yet are written as one questions commit on the ref after the stamp (#238), its first line `[questions] <plan>.<role> q1 q2`, then each question's line and the rest under `<details>`, and `wb` says `wrote the questions as the commit <c> on <ref>`, but for a plan, of which only `wb start -v` says it, as `questions <short> recorded on <ref> (not posted to the tracker)` (#708); nothing is posted (#659).
  A reviewer or a fixer of a change with no plan has no ref, and so no place for questions (#659): its questions are written nowhere, but said whole on standard error as a limit, with how to go on (plan the change with `wb plan`, and start the role of the plan), and the start ends with 1.
  Where the commit cannot be written or pushed, or the message is over 48 KiB, the questions are said whole on standard error, with what to do, and the start ends with 1.
  The reviewer's findings and the fixer's answers go on the change by `change_comment`, under the line `[reviewer] <on> round <n> f1 f2 …`, which names each finding, or `[fixer] <on> round <n>` (until 0.13.0 `[review]` and `[fix]`, which are no longer read, #656); only where the session ended with 0. For a plan the fixer's answers are first a signed commit on the plan's ref, and the comment its copy. Where a commit of the fixer came back, the change does not hold it, as `wb` pushes no branch (#658): the commit on the plan's ref is written all the same, and the copy is said with its line `commit:`, for the person to post after the push (a fixer that commits nothing answers with reasons, and they are posted). Otherwise `wb` says why, and the text, for a person to post.
  What only a person can settle is written, for a plan, as a commit on the plan's ref alone, and nothing is posted on the issue (#659); for a change with no plan it is posted on the change. Its first line is `[needs_person] <plan>.<role>` (`[needs_person] <plan>` for the planner), whatever the session ended with, unless the file holds only `none`, in any case, with or without backticks and a final full stop.
  The first line of each comment is `wb`'s own, never the session's.
  A file that cannot be read, or that holds such a character, is posted by no one: `wb` says why as a limit, never what it holds, and ends with 1.
- **Findings and fixups** (#406).
  The reviewer writes each finding at the start of a line, `<n>. must` or `<n>. note` (in round 2 also `<n>. open` for a finding still open), with any more of it on lines indented under it; a finding ends at the next numbered line of any kind (`1. fixed` too), at a heading, or at a line that is not indented, so nothing after it is part of it.
  Its name is `<plan>.review.f<n>`, the change in place of the plan where there is none.
  The fixer answers every finding of its round, a `note` too: by a fixup, a commit whose subject is `fixup: <plan>.review.f<n>` and nothing else, and that changes a file; or by a reason, a line `<plan>.review.f<n>: reason: <words>` of its answers.
  After the fixer's session, before any of its commits comes back onto the branch, `wb` checks them in code, against the findings of that round as it brought them to the fixer: every commit is a fixup of a finding of the round; and every finding has a fixup or a reason.
  A fixup that changes a path of the tester or under `tests` is refused earlier by the freeze of the take-back (#371), whatever its finding names.
  Where one of these does not hold, the round is refused as a limit that names the commit, the finding or the file: no commit of it comes back, the view is kept, so that the next start stops at it, nothing is pushed, and the answers are not posted.
  `wb start fixer <plan> --take-back` checks the view the same way, against the findings of the round on the stamp's change, with no answers, so every finding needs a fixup there; where one has none, it says that the way on is a new session of the fixer, with `--ignore-kept`.
  A take-back that holds, and the fixups taken before a commit that is refused, name their files beyond their finding in the same way, on standard error and, for a plan, as a signed commit `[fixer] <plan> round <n>` holding those lines.
  A file of a fixup that its finding does not name, and that is not a file of the tester, is let through and named: `wb` says it on standard error and adds a line `beyond: <finding> <commit> <path>` to the answers.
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
- **Said first, with `-v` alone (#733):** `wb start coder: will write the lines of this start in <folder>`, on standard error, before it is written.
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

  `check` is the one that refused: `prompt`, `rule`, `class`, `start`, `terminal`, `ci`, `held`, `kept`, `branch`, `local` or `view`.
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
- **`view` and `back`,** for a session in a view: the list of its paths, one to a line, whose SHA-256 is the stamp's `view:`; and what came back, a line each: `taken: <commit on the branch> <subject>`, `took: <commit of the view> <commit on the branch>` after each (#277), so that a commit taken is not named again as not taken; `took:` is not checked against the branch: where the branch is reset after a take-back, the commits it took are still not named and not taken again, so take them from the view by hand (`git -C <view> log` names them, and `git cherry-pick` takes one), `refused: <commit of the view> <subject>: <why>`, `not taken: …`, `uncommitted: <path>`, `failed: <why>`, `file: taken` where the planner's file was written on the plan's ref (#751), and last `view: removed` or `view: kept <folder>`.
  A path is written escaped, so each is one line.
- **`questions_by_hand`,** for a session whose questions commit is left to be pushed by hand: the commit, so that a later take-back writes no end over it (#751).
- **Not in the way:** a folder that cannot be written is said on standard error.
  It changes neither the status nor whether the session starts.
- **What writes none:** `--prompt`, `--stamp` and `--parts`, and `wb prompt` and `wb check`.
  Nor does a command used wrongly (status 2 before the checks begin): no start was tried.
- **What they are:** diagnostics on one machine, not a record ([Not goals](goals.md#not-goals)).
  Only `wb start`, `wb status` and `wb clean` read them back, to name a view kept with work not taken back and a session cut off, and to write the end of a round whose session no longer runs here (#718, #751); nothing else is decided by them, and nothing in them leaves the machine.
  They are plain files, so the team's own tools or a recorder can collect them, and a person removes them when they are no longer wanted.

### The stamp on the plan's ref

Since #236 the stamp of a session of a plan is a commit on the plan's ref, `refs/watchbill/plans/<plan>`, as point 15 of [docs/revision.md](revision.md) has it.
The ref is made by the first stamp where `wb plan add` made none.

- **The commit** comes after the commit before it on the ref.
  Its message is the stamp's lines, always with `plan: <plan>` (`issue: <plan>` until revision 0.13.0, which is still read, #362), and with `job:` (the hash of each job of the plan, or `job: none`) and `base:` (the commit of `HEAD` the view is made from), which `wb prompt --stamp` prints too.
  Its tree holds the plan's tree (the jobs under `jobs/`, where there is a plan, #365, #521), the view's list as `view`, and the plan's file as `issue.yml`, where there are.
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
  A plan of `wb plan` posts no `[stamp]` comment; where a plan begun before posts one as a copy, `wb` never reads it back.
- **The ref as `wb` writes it** (#327).
  `wb` reads every commit the ref reaches, not only the first parents.
  The ref is as `wb` writes it only where it is one line of commits, with no merge, and each is signed by a key that `.watchbill/signers` of the default branch holds with the role the commit needs: `start` for a stamp, a marker, the end of a session or the questions of a session (#238, #366), and `unattended` in place of `start` for a stamp with `started: unattended` and the end, the questions and the needs_person of its session (#650), the questions and the needs_person being of the newest stamp signed as `wb` writes it of the role their first line names, `start` for the fixer's answers and a commit of the plan's file, and `unattended` too where the newest stamp signed as `wb` writes it of the fixer or of the planner has `started: unattended`, as an unattended session writes them and a person's take-back of its view too (#650), `answer` for the answers of `wb answer` (#238), `accept` for a commit of `wb plan`, `wb plan remove`, or, before #655, `wb rm` and `wb add -e` of a job in a plan (`plan add`, `plan remove`, `plan rm`, `plan replace`, each naming its plan: one of another plan, as on a copy of a plan's ref, is not as `wb` writes it).
  A symbolic ref under `refs/watchbill/plans/` is not as `wb` writes it either, and is never followed (#365).
  The tree of a stamp is the tree of the commit before it with only `view` and `issue.yml` put in, changed or taken out, and the tree of a marker, of the questions of a session and of an answer is the tree before it as it is: a stamp cannot change the plan.
  A merge, an unsigned commit, one signed by another key or without the role, one over 64 KiB, a stamp, a marker, a commit of questions or of answers whose tree is not so, or a commit of any other kind (the one-question forms `[question]` and `[answer]` of 0.0.8 are none of `wb`'s) makes the ref not as `wb` writes it, and so does a ref that names a tag or a tree, not a commit, and a shallow repository (`git rev-parse --is-shallow-repository`), where git cannot read every commit.
  A graft of this machine (`.git/info/grafts`) is not read, as a replace ref is not.
  Where the ref is not as `wb` writes it, nothing on it counts: no stamp, no marker, and no plan the stamps are checked against, and the acceptance of the plan's file counts as void, since a planner round after it cannot be told.
  `wb status <plan>` and `wb plan show` name the first such commit on one line; `wb start` and `wb prompt` of the plan, and `wb plan remove` and `wb accept` on the ref, refuse with 1 before they write anything.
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
  Where it is the first commit of the ref, as for a plan taken in before #327 with unsigned commits, remove the ref (`git update-ref -d refs/watchbill/plans/<plan>` and `git push origin :refs/watchbill/plans/<plan>`) and take its text into a plan again with `wb plan -b`.
  Where the ref names a tag or a tree, move it to the commit it is to name; in a shallow repository, fetch the whole history (`git fetch --unshallow`).
  The fetch line of the plans forces the refs, so a clone takes the repaired ref with its next `git fetch`.
- **What "another repository" gives.**
  The `base:` and `job:` checks keep a stamp signed elsewhere, and put on this ref with its chain, from counting.
  They cannot tell a fork or a clone of the same project from it: a `base:` both hold, and the same jobs, pass.
  What is left is the list of keys, which a fork may copy.
- **The end of a session** is a commit of the same kind on the ref, as is a marker of `wb revert` of 0.12.0 ([Taking a step back](status.md#taking-a-step-back)).

### A session that runs long

The `wb` that waits for a session is its watchdog (#267).
There is no other command and no daemon.

- **The limit:** each role's row of the rule table gives `max_minutes: 240`, the planner's too.
  It is part of the revision.
  `watchbill.yml` may set it lower for a role, never higher:

  ```yaml
  session_limits:
    coder:
      max_minutes: 120
  ```

  A value higher than the table's, a role or a key that is not known, or a value that is not a whole number of at least 1, is refused by `wb check` with 1 and by `wb start` with 1 (`limit:`) before anything is posted, naming the key.
  There is no quiet limit since #658: a session with nothing changed in its view is not said to be quiet, and the key of that limit, in the rule table or under `session_limits`, is one that is not known.
- **Past `max_minutes`:** `wb` says the limit (`limit:`) and ends the session as a termination of `wb` does (#221): the termination is sent on to it, and after 10 seconds it and bubblewrap are killed.
  Its commits are taken back, `outcome` says `limit: max_minutes`, nothing is pushed or posted as after a session that ended well, and `wb` ends with 1.
- **`wb status <plan>`** shows a session that runs, its `wb` alive: `running: coder round 2, 7h12m, quiet 6h50m`, how long since `since:` of its `outcome`, and how long since its view last changed.
  That is read from the newer of the time of the commit its `HEAD` names, where it is not the commit the view was made with, and the newest time of the entries under the paths of its `view`, by their metadata alone. Where the view is of the whole tree, and the start so left no `view` (the planner's, and that of a role with no plan's file), it is every entry of the view but its `.git` (#770). No file of the view is opened, no link is followed in any part of a path, at most 20000 entries are read, within 5 seconds, each git run on the view within 3 seconds, as a kept view is read; `quiet not read` where it could not be, where a view of the whole tree has more entries than that, or where a time is after now.
  The views of all the sessions that run are given 5 seconds together in one run of `wb status`: past them no further one is read, and its session is `quiet not read` (#770).
  A time is `12m` under an hour, else `7h05m`.
  A session whose `outcome` has no `since:` is shown as `running: coder round 2`.
- **A session that is done** still runs: nothing but the person ends it, and its work comes back when they exit it.
  Where its role's commit is in its view and it has been quiet for longer than five minutes, `wb status` lists its plan under `Plans waiting for you`, with `done, waiting for you: exit the session to bring its work back` ([Following the work](status.md), #770).
  Once its view changes again, the plan is shown as running.
  Where not every entry of its view could be read, it is not said to be done: one that was not read may have changed.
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

- `issue_comment` and `change_comment` post a comment from standard input: the notices (stamps, a marker, the acceptance), each ending with a line `commit: <hash>` (#240).
  `issue_comments` and `change_comments` print the first line of each comment, one to a line.
  `issue_comments` is read only by `wb status`, for a plan begun before 0.12.0, whose ref holds no stamp, no commit of `wb plan` and no questions commit, until its first stamp on the ref, and no question or answer of it counts (#659); `issue_comment_bodies` is read by no command (#659), though `wb init` writes it and `wb check` and `wb doctor` check it; `change_comments` and `change_comment_bodies` only for a change with no plan, whose stamps and findings are comments.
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
  `wb start` reads `change_comment_bodies` to bring the reviewer's and the fixer's comments of a change in ([The stamp and the session](#the-stamp-and-the-session)); no command reads `issue_comment_bodies`, and no question or answer is read from either (#659); no session reads them itself.
- `draft_change` is the command that opens the change of `{branch}` as a draft, its title filled from the commits and its description read from standard input.
  `wb start coder` says it, filled, after a session whose commits came back, with the description the session wrote, and runs it not ([The view](view.md#the-view), #658); from #151 to #658 it ran it after a session it pushed.
  `wb upgrade` does not change a `draft_change` that is there: an older one, which reads nothing from standard input, opens the change with the commits' text.
- `open_issues` is no longer read (#155): `wb init` does not write it, and a line that is there is passed over.
  Listing the tracker's issues is the tracker's own program's job.
- Each is one line for `/bin/sh -c`, run in the root of the checkout, as an agent runs the addresses.
  The values filled in (`{issue}`, `{change}`, `{branch}`) are plain names, as for the addresses.
  A value given that is not is refused with 2, by its option.
  A branch worked out that is not is refused with 1, saying to give `--change`.
- A repository set up before these lines gets them from `wb upgrade` ([Upgrading it](setting-up.md#upgrading-it)); one with another server adds them by hand.
  Without them, `wb prompt` asks for `--change` and `--round` as before, and `wb start <role>` is refused, naming the line it needs.
- `wb start <role>` asks nothing of the network but through these lines, the runner's `start`, and the push of its own refs, `refs/watchbill/plans/<plan>` among them.
- **Only as `HEAD` has it** (#186).
  `wb` runs a pattern of `watchbill.yml`, reads `needs` and `build_files` from it, and fills a prompt from it, only while `.watchbill/watchbill.yml` in the working tree is the file that `HEAD` has.
  It reads the file of `HEAD` once, with no replace refs, and takes every pattern from those bytes.
  `wb start`, `wb prompt`, `wb answer` and `wb accept`, which hand something out or write, are refused with 1, naming the file, before anything runs or is posted, where the file differs from `HEAD`, is staged and not committed, or is not in `HEAD` at all.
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

The project says which code is classed, as the list `classed` of `watchbill.yml` ([docs/revision.md](revision.md), point 4).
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
    start: [env, DISABLE_AUTOUPDATER=1, CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1, claude, --model, '{model}', --effort, '{effort}', '{prompt}']
```

`claude` with a prompt as its last word starts an interactive session with the prompt as the first message.
`--model` and `--effort` set what the stamp says.
`env` sets two variables before it: in a view the install of Claude Code is read-only and only `reach` is reached, so its updater and its telemetry only fail, and the variables turn those two off.
Other connections may still be refused and named at the end of the session, such as those to `mcp-proxy.anthropic.com`.
`wb` reads past `env` and its `NAME=value` words to the program, `claude` ([Confidentiality](plans.md#confidentiality)).
For a start with no person present (`--unattended`), the runner adds `unattended`, in which `-p` runs the prompt to its end.
With no person present, the runner's own prompts would refuse every tool.
So `--permission-mode bypassPermissions` turns them off.
The fence is `wb`'s view: bubblewrap, the files the role reads, and the reach of `wb`'s proxy.
The attended `start` keeps the runner's prompts:

```yaml
    unattended: [env, DISABLE_AUTOUPDATER=1, CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1, claude, -p, --permission-mode, bypassPermissions, --model, '{model}', --effort, '{effort}', '{prompt}']
```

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
- **No `unattended`.** goose with `--interactive` waits for a person after the first message, so this runner has no `unattended`, and `wb start --unattended` is refused on it.
- **The stamp's effort is not what ran.** goose has no option for the effort, so this `start` leaves `{effort}` out.
- **The stamp's model is not what ran either.**
  The stamp has the model table's model, a vendor's, which Ollama does not have, so this `start` names its own model and leaves `{model}` out.
  The runner's `model` line says what runs, and the stamp has it on `ran:` (#336); `wb start` says before the session that the two differ.

Where a `start` leaves out `{model}` or `{effort}`, the stamp's model or effort is what was asked for, not what ran.

### A whole plan

With `classed` written, and the patterns of `watchbill.yml` in place:

```sh
wb plan -b fixes --from github 54   # a new plan of the name "fixes", with its first job
wb start planner fixes      # writes the plan's file on the plan's ref, and pushes it
wb accept fixes             # the person accepts it with a signed tag
wb start tester fixes       # the tests, red
wb answer fixes             # the person answers what a session asked, any time it asked
wb start coder fixes        # the code, committed; wb says how to push it and open the change
wb start reviewer fixes     # round 1
wb start fixer fixes        # answers round 1
wb start reviewer fixes     # round 2
```

Each `wb start` posts its stamp and starts its session.
After a session whose commits came back, `wb` says the command that pushes the branch, and the person runs it (#658).
The person answers the questions with `wb answer`, and merges.

### Starting a role from CI

`ci/` holds an example of a job that starts the next role of each plan with no person present, from a schedule: `ci/wb-next.sh`, the job of GitLab `ci/gitlab-ci.yml`, and the workflow of GitHub `ci/watchbill-next.yml`, with `ci/README.md` to say how to set them up.
The script decides nothing: it reads the names of the plans from `wb status --format json`, asks `wb start <plan> -n --unattended --format json` which role would start, and starts it with `wb start <role> <plan> --unattended` only where one alone would.
A plan that is blocked is logged and waits for a person; the job goes red only where a session fails.

### The exit status

- **0**: the session ended with 0, at a terminal or with `--unattended` (#650); with `--prompt`, `--stamp` or `--parts`, it was printed.
- **1**: it was refused, by `wb prompt`'s checks or by one of the five after them; `watchbill.yml` has no pattern it needs; a pattern ended with anything but 0; the session could not be started, or did not end with 0; or a commit of its view was refused, or the view's work could not be taken back; or git refused the push, or the change was not opened (#151).
- **2**: it was used wrongly, as for `wb prompt`, or `--unattended` with a guard's flag, `--prompt`, `--stamp`, `--parts`, `--show-origin` or `--take-back`, or with no runner and no `default`, `--description` without `--prompt`, `--stamp` or `--parts`, a `--round` that is not a whole number from 1, or a plan or a change to post on that is not plain; the folder is not in a git repository; or Watchbill is not set up.

### What it does not do

- Start a session without a terminal, unless it is asked for by name with `--unattended`, or start the next role: a person or the team's own script does ([Not goals](goals.md#not-goals)).
- Keep the session's last message and hand it on.
- Know whether a session of the same role already runs on the plan.
- Say what the session does with its prompt.
  The stamp says what was handed out and started.
