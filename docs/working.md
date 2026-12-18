# How the work is run

This is the practice behind the rules of [CLAUDE.md](../CLAUDE.md). It holds for every session, on any computer and with any model. Where it and CLAUDE.md differ, CLAUDE.md holds.

## The scope of a milestone

- The issues of a milestone are fixed when it starts. No new issue joins a milestone under way (the owner, 2026-11-26).
- A review that finds a defect in a piece of the milestone may give an issue in it, with the label `defect`. The issue says which piece it mends. Only an issue labelled `defect` that mends a piece of the milestone joins it under way.
- A new feature goes to the next milestone. Where the owner wants it sooner, it is folded narrowly into an issue of the milestone, with the owner's yes, and written into that issue.
- Before filing an issue into a milestone under way, ask the owner.
- A milestone not yet started is planned at about two thirds of what the last one closed, leaving room for the issues that earlier milestones give rise to (the owner, 2026-12-06).
- When a milestone's scope is set, the extension (fa1k3n/watchbill-vscode) and the adapters (fa1k3n/watchbill-adapters) are looked at too: what `wb` builds in it that a person sees in VS Code, or that an adapter meets, has a matching issue there, in that repository's milestone released with it (the owner, 2026-12-05).
- Each piece gets its own range of row IDs when it is planned, written in the milestone's description. Two pieces that look for "the next free number" at once take the same one.

## Fitting out

A milestone has three phases: fitting out, the build, and the shakedown (the owner, 2026-12-04, #586).

When a milestone's scope is set, it is fitted out: the owner and the session that runs it settle four things together, before any piece is built:

- **The rows** of every piece, as Draft, in `requirements/`.
- **A failing acceptance test** of each story, in `acceptance/`, with the tag `ongoing`.
- **The interfaces** the scope needs changed: the JSON forms and their golden files, and the adapters' operations.
- **The architecture**: the changes to the model in `docs/architecture/`.

During the build, a question is answered from these four. A question they do not answer is a gap: it goes to the owner, and the answer is written into the row, the test, the interface or the model as well as the issue.

When the four are settled, the milestone is fitted out, and the build starts.

## The shakedown

When the pieces of a milestone are merged and its RPM is built, the milestone goes through a shakedown before it is released, as #386 did for 0.12.1:

- One real issue is taken through every role by hand, with `wb` installed from that RPM, on a real project and a clean machine.
- Each step is written down: the command, what happened, and the rows it shows. The record is one comment on the shakedown's issue.
- The rows that pass are marked Verified by the owner, who runs the script that changes them and merges it. Only a person sets Verified.
- Each problem found becomes an issue of its own, with its area and type. A defect of the milestone, labelled `defect`, is mended before the release; anything else goes to a later milestone.

## The session that runs a release

The owner may give one session the running of a milestone. That session:

- briefs a builder for each piece, in a worktree of its own, as its working folder ([Work that can be followed](#work-that-can-be-followed)), and names in the brief the files and functions to start from ([What a session costs](#what-a-session-costs));
- runs each piece as a session per phase: the tests, the code, the answer to the review, each a fresh session that starts from the issue, the last phase's note and the diff;
- has each piece reviewed by a fresh session, then answered, then looked at a second time;
- runs `packaging/rpm.sh` once at the head, marks the pull request ready, and approves it as the agents' account, fa1k3n-bot, at the commit the second look held for. The approval's text says that commit, what was run, and what is left open, and no comment is posted beside it. `main` needs that approval before a merge, and a push dismisses it (the owner, 2026-12-04, #586, #589).

It never merges and never tags a release. The owner merges every pull request, with a squash, and tags each release (the owner, 2026-12-04, #586). A piece built as a plan of `wb` is first accepted as work by the owner ([A piece as a plan of wb](#a-piece-as-a-plan-of-wb)).

- **One piece at a time** on a machine of about 8 GB. See [The machine](#the-machine).
- **A question for the owner** goes with a recommendation, as one choice. When the owner is away and has said "accept the recommendations", the session takes the recommended option. It writes it into the issue as the owner's word given in advance, and lists it in its report.
- **A decision taken alone.** The session takes its own recommendation, writes it into the issue and tells the owner after, only where all three hold (the owner, 2026-12-04, #586):
  - it follows from something written: a row, a test, an interface, the architecture model, CLAUDE.md, or what git, docker or VS Code already do;
  - its facts were checked in the code or the tests this time, not recalled;
  - it touches none of the owner's gates: a merge, the session's own authority, the JSON format.

  What a person sees, and how a person works with `wb` or the extension, goes to the owner, unless it follows the standard of git or VS Code as it is.
- **After the two looks:** where the second look still finds something that blocks, the pull request stays a draft, with no approval. The second look's review has the state Request changes, and its text says what still blocks after two looks, what the author answered, and what it recommends (another round, a narrower piece, or a change to the issue). The session tells the owner, and the piece waits. Only the owner allows a third look, or dismisses the review, and the owner's word is written on the issue. A later review of the bot with the state Comment does not lift its Request changes. Only the bot's approval, given only with the owner's word, or the owner's dismissal of the review lifts it. A third look is a fresh reviewer that starts from the issue and the diff, never the session judging its own fix (the owner, 2026-12-04, #589).
- **Before the approval:** the branch holds the latest `main`, and `gh pr view <n> --json mergeable` says it can be merged. Wait out `UNKNOWN`.
- **The steps ready and the approval** are joined with `&&`, so that one that fails stops the other. An issue is closed only after the pull request says `MERGED`. A pull request whose body says `Closes #<n>` closes its issue on the owner's merge; one that does not is closed by hand then (#562).
- **When GitHub fails** (502, 504, a GraphQL error), wait and retry, or use the REST API: `gh api repos/<owner>/<repo>/issues/<n>/comments -F body=@<file>`. Then check that one comment or review landed, not two.
- **After a batch of merges,** run the full `cargo test` on `main` once in each container. Pieces that merge cleanly can still break together.

## The builder's brief

Every builder is given this, with the issue's number, its branch from the current `origin/main`, and its row IDs.

- Read CLAUDE.md and the whole issue with its comments (`gh issue view <n> --comments`). A later `[session]` comment overrides the body. For a child planned with `wb`, read its accepted plan as well.
- **Read [docs/map.md](map.md) first,** before any search: it says where each thing of `wb` is. Where a file of `src/` or `tests/` comes, goes or changes its purpose, change the map in the same pull request as the code.
- **Start from the pointers** of the brief: the files and functions it names. Read the part of a file you need, not the whole of a large one.
- **One phase:** do the phase the brief gives (the tests, the code, or the answer to the review) and end. Before ending, write the note of the phase as one `[session]` comment on the issue (see [What a session costs](#what-a-session-costs)).
- **Quiet output:** a test run, a build or a container writes to a file under `/var/tmp`, and only its summary and its failures come back (see [What a session costs](#what-a-session-costs)).
- **Tests first:** one commit with the new tests, red, the failing names in its message. Then the code, until green. A test that cannot be red before its code says why in the commit message.
- **Rows:** only the IDs given. Rows reserved as Draft for the issue are used as they stand. A changed row is named in the pull request.
- **An existing test** is changed only where the issue allows it. Each is named in a `[session]` comment on the issue and in the pull request, with why. No test may come to check less than it did.
- **Where the issue leaves a choice,** take the narrowest and most restrictive reading, and write it into the issue as one `[session]` comment, before or with the code.
- **Trust:** every git read that decides what counts passes `--no-replace-objects`, turns grafts off and fetches nothing (`signers::git`, `plan::git`, `status::git`). A test makes its own keys and sets its own `HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL`. It never reads the person's keys, agent or `/etc` files.
- **During the rounds,** run the tests of what is touched. At the head, run the full suite once in the Enterprise Linux 9 container, then once in the Fedora container, with `--network=none`, `--init` and `WB_TEST_REQUIRE_SANDBOX=1`, from an image with bubblewrap, so that a sandbox that cannot be made is a failure and not a test left out (#828; the options are in [The machine](#the-machine)). Do not run `rpm.sh`: the session that runs the release does that once.
- **The checks:** a pull request's checks (`.github/workflows/ci.yml`, #409) are green before its review starts. A red check is the builder's to fix, not the reviewer's to read past.
- **At the end:** push the branch by name, and open the pull request as a draft (ready where the owner reviews the piece). Its body starts with `Closes #<n>.` where it builds the whole issue, and `Part of #<n>.` where it builds a part or only the rows, so the merge closes the issue when the work is done, and only then (#562). `Issue: #<n>` alone closes nothing. Do not mark it ready, approve, or merge it. Report the number, the head, the red output, what was run, what was decided, and what was left.

## The reviewer's brief

- A fresh session, one level above the builder (CLAUDE.md). It starts from the issue and the diff. It reads the pull request's body only to check its claims.
- Work in a worktree of its own on the piece's branch, detached, as its working folder, never the builder's ([Work that can be followed](#work-that-can-be-followed)). Remove it at the end.
- **Read [docs/map.md](map.md) first,** before any search. A pull request where a file of `src/` or `tests/` comes, goes or changes its purpose changes the map too.
- Look for:
  - what the issue asks that is missing or different;
  - bugs;
  - tests that do not test what their row says, or that pass without the code;
  - rows out of range or not Implemented;
  - an existing test changed without leave;
  - the rules of CLAUDE.md broken: exit statuses, a command that reads and writes, the network, crates, flags as git's, British spelling, plain sentences;
  - new or changed output that does not read as git's, or long output that does not read as a man page (#645).
- For a piece about trust, try to break it with probe tests in the worktree, never committed.
- **Quiet output,** as the builder: what is run writes to a file, and only its summary and its failures come back.
- **Post one review on GitHub, as fa1k3n-bot, with the state Comment** (#683). Each finding is a comment on the line it is about. Its first line is its number and weight, `f1 **must**` (blocks the merge) or `f2 **note**`, always: it is how a thread is matched to its finding on the second look. Then the finding and a suggested answer. A finding on no line of the diff goes in the review's text, numbered the same way: a comment on its own would be a second review. The review's text also says what was looked at and what was run.
  ```sh
  GH_TOKEN=$(gh auth token --user fa1k3n-bot) gh api repos/fa1k3n/watchbill/pulls/<pr>/reviews --input /var/tmp/wb-<n>-review.json
  ```
  with `commit_id` (the whole SHA, from `gh pr view <pr> --json headRefOid -q .headRefOid`), `event` `COMMENT`, `body`, and `comments`: each a `path`, a `line` of the new file shown in the diff, `side` `RIGHT` and a `body`.
- **The author answers,** from the account that opened the pull request, with a reply in each finding's thread: the commit that fixes it, or the reason it is left. The findings in the review's text are answered in one comment on the pull request, each by its number.
  ```sh
  gh api repos/fa1k3n/watchbill/pulls/<pr>/comments/<comment id>/replies -F body=@<file>
  ```
- **The second look** reads the replies and the new commits only, and is a review of its own. It resolves each thread it accepts, as fa1k3n-bot, by GraphQL, as the REST API cannot. A thread's id is not the id of its comments, so it is found first, one line a thread:
  ```sh
  GH_TOKEN=$(gh auth token --user fa1k3n-bot) gh api graphql -f query='{repository(owner:"fa1k3n",name:"watchbill"){pullRequest(number:<pr>){reviewThreads(first:50){nodes{id isResolved comments(first:1){nodes{body}}}}}}}' --jq '.data.repository.pullRequest.reviewThreads.nodes[]|"\(.id) \(.isResolved) \(.comments.nodes[0].body|split("\n")[0])"'
  GH_TOKEN=$(gh auth token --user fa1k3n-bot) gh api graphql -f query='mutation{resolveReviewThread(input:{threadId:"<id>"}){thread{isResolved}}}'
  ```
  In the REST API, a review comment whose commit has moved reads `line` as null; its first line still names the finding. With nothing that blocks, its state is Comment and its text says so; with a finding that still blocks, its state is Request changes.
- A reviewer changes no code and pushes nothing.

## What a session costs

A session pays for its whole context again on each turn. Its cost is its turns times its context, far more than what it writes. Summed from the transcripts of this repository up to 2026-11-30: about 5 billion tokens read again, against 21 million written. The largest builders ran 300 to 440 turns, at 500k of context on average and up to 840k at the end (#454).

- **A session per phase.** The tests, the code, the answer to a review and a fix are each a fresh session. A phase ends with its note: one `[session]` comment on the issue, its first line `[session] <phase> done`, that says what was done, the commits, the files and functions that matter, and what is left. The next phase starts from the issue, that note and the diff, never from the last one's history. A phase that grows past about 200k of context ends early with its note, and a fresh session goes on.
- **Quiet output.** A test run, a build or a container writes to a file, and only its summary and its failures come back:
  ```sh
  cargo test -q … > /var/tmp/wb-<n>-test.txt 2>&1; grep -E 'FAILED|panicked|^test result' /var/tmp/wb-<n>-test.txt
  ```
  A whole log is read only where the summary does not say enough, and then the part that matters. The same for `podman run`, `rpm.sh` and the checks of a pull request (`gh run view --log-failed`, then the lines of the failure).
- **Pointers in the brief.** The issue no longer carries a `Start:` line (#400), so the brief names the files and functions to start from. A builder that must search for where things are spends its turns on that.

## Releases

1. When a step fails, read its log and the artifacts themselves (`gh run download`) before guessing.
2. Write the cause as an issue in the release's milestone, with the decision the owner must take in it.
3. Mend it with a red test first, a review, and the approval.
4. Give the owner one block to paste: the merge, the tag, the push.
5. After the run is green, download the release and check it with `sha256sum -c SHA256SUMS`. Then close the issues and the milestone.

## The machine

The numbers are for a laptop of 7.3 GB, shared with a browser and other sessions. A larger machine may raise them; a smaller one must lower them.

On the server of 8 cores and 31 GB, the numbers are these instead:

- **Two heavy builds at once at most:** a container, a capped `cargo test`, or `rpm.sh`. While Ollama has a model loaded, one at a time.
- **Each build:** `MemoryMax=4G` with `MemorySwapMax=0` on the host, `--memory=4g --memory-swap=4g` in a container, and `-j 4`.

The rest of this section holds on both.

- **One heavy build at a time, in total:** a container, a capped `cargo test`, or `rpm.sh`. Two capped builds of 2 GB at once ran the machine out of memory on 2026-11-25, and the kernel ended a session. Before a build, wait until `podman ps -q` is empty, and start no second builder until the first has handed back.
- **Every `cargo` on the host** runs in a capped scope, with two jobs:
  `systemd-run --user --scope -p MemoryMax=2G -p MemorySwapMax=0 cargo test -j 2 …`
  Without `MemorySwapMax=0` the scope still swaps for minutes.
- **Every container:** `--memory=2g --memory-swap=2g`. `--memory` alone still swaps. Run the Enterprise Linux 9 and the Fedora checks one after the other, never at once: a shared `:Z` mount races too.
- **A test that can read without end** (a device, a FIFO, a huge file) runs `wb` as a child under `wb_within`, never library code inside the test process, which no cap reaches.
- **Disk:** `/tmp` is a small tmpfs. Build output and `TMPDIR` go under `/var/tmp`: `CARGO_TARGET_DIR=/var/tmp/wb-<n>-target TMPDIR=/var/tmp/wb-<n>-tmp`. Remove them when the piece is merged.
- **Suspend:** a laptop that suspends when idle freezes every background build, and an agent looks stuck for hours. While agents run, hold `systemd-inhibit --what=idle:sleep --mode=block --why="…" sleep 8h`. A closed lid still suspends. When an agent seems slow, check `journalctl | grep 'will suspend'` first.
- **The organisation's file in a container that runs the suite (#545):** `wb prompt` and `wb start` refuse first for the organisation's file, which is at a path fixed in `wb`: no option and no environment variable changes it, and `wb` ignores no path. A test that runs `wb` as a process therefore needs the file at `/etc/watchbill/organisation.yml`, as the host has. Every container that runs `cargo test` (the two containers of `ci.yml`, the RPM build of `ci.yml` and `release.yml`, and a session's own) installs `tests/machine/organisation.yml` there first: `install -D -m 0644 tests/machine/organisation.yml /etc/watchbill/organisation.yml`, or mounts it read-only at that path. The tests of the refusal run through the library with a path that has no file, and never depend on the machine's.
- **Containers:** reuse the ready images (`podman images`) and install nothing per run. `packaging/rpm.sh` needs a git checkout: clone the branch, mount it read-only, and copy it inside. `timeout` on `podman run` stops the client, not the container. Give each container a name, and stop it by name.
- **A sandbox in a container that runs the suite (#828):** the image has bubblewrap, and the container is started with `--init` and `-e WB_TEST_REQUIRE_SANDBOX=1`, and in rootless podman with `--security-opt=label=disable --security-opt=unmask=ALL`. By default podman refuses bubblewrap its `/proc`, and a test that needs a sandbox then checks nothing, or runs with a stand-in, and still passes. With the variable it fails. The tests leave orphans: with no init process nothing reaps them, and they fill the container's limit of processes. CI runs the suite the same way, with `--privileged`, as Docker needs it.

## Agents

- **Run checks in the foreground.** An agent that waits for a background job to notify it hands back before the work is done, or never wakes. A step that runs past 20 minutes is stopped and said, not repeated.
- **Leave nothing running** when handing back.
- Never `pkill`, stop a container, or delete what another session made.
- An agent that has reported can wake on an old message. Stop it before its work is given to another, or two will push to one branch.
- When a session is ended by the machine (`journalctl -k | grep -i 'killed process'`), the last command in its record is usually the cause. Start again from the state of GitHub: the pull requests, their comments, and what is pushed.

## Work that can be followed

How `wb` is developed is shaped so that a tool that only watches can tell which issue and which role each step belongs to. It is this project's own choice: `wb` asks none of it of a team, and none of it is in what `wb` installs.

1. **Each agent works in its own worktree, as its working folder.** The session that runs a release starts each builder and reviewer in the agents' worktree mode. It never has one `cd` into a folder from the main checkout, which shows every step as the main checkout's. Build output and `TMPDIR` stay under `/var/tmp` (see [The machine](#the-machine)).
2. **A reviewer has a worktree of its own** on the piece's branch, detached, never the builder's.
3. **Each commit names its issue and its role** in two trailers, beside `Co-Authored-By`:
   ```
   Issue: #<n>
   Role: <tester | build | review | fix | release>
   ```
   A squash merge keeps the pull request's commits on GitHub, so the trailers can still be read there.
4. **Each step on GitHub is what it says it is.** On a pull request the review is GitHub's own (#683): a look is a review by fa1k3n-bot, an answer a reply in a finding's thread, ready an approval, blocked a review that requests changes. For a plan of `wb` the same: `change_comment` of `.watchbill/watchbill.yml` is `adapter/github_review.py`, which posts a reviewer's round as a review by fa1k3n-bot with its findings on their lines, and a fixer's answers in their threads (#686, [A piece as a plan of wb](#a-piece-as-a-plan-of-wb)). On an issue, `[session]`.
5. **The session that runs a release works on `main`** and coordinates. Its own commits are never on an issue's branch.

## Stories and their children

Proposed by the owner on 2026-12-01 (#505), to be questioned and defined.

- **A story is written for people.** It states the problem, the goal, its named release (a major: eight bells, dead reckoning), its acceptance tests in plain words, and when it is done. It has no Run line. Its milestone is the major release.
- **A child is a piece for a session.** It is a sub-issue of one story, with its Run line, planned to a minor milestone. Until it is planned with `wb` it carries its rows and its tests too. A child that changes what its story promises says so on the story. The templates are `story.md` and `child.md` in `.github/ISSUE_TEMPLATE/`.
- **A child planned with `wb`** (#400) says what is wanted and when it is done. The rows, the tests first and the files to start from are its plan, in the repository, written by the planner and accepted by a person with `wb accept`: the plan's file `.watchbill/plans/<plan>.yml` and its acceptance `.watchbill/plans/<plan>.accepted` are on the plan's branch, and its jobs on `refs/watchbill/plans/<plan>`. Its Run line then holds only what `wb` cannot know: what the session needs from a person. The model and effort of each role come from the runners and the rule table. A plan names a tier (#403), never a model or a runner.
- **Dependencies are the tracker's links,** not text: the story is the parent (a GitHub sub-issue), and between children GitHub's "blocked by". A child is started only when the issues that block it are closed.
- **A story has rows** (#536). What it promises is written as rows of `requirements/story.md`, as Draft, with the story. Each acceptance test carries the ID of the row it covers.
- **A child adds the rows it finds.** The rows it builds are written when it is planned (in its plan, once planned with `wb`), each naming the story row it comes from (`From:`). A child that finds a story row wrong says so on the story, and the row is replaced by a new one, never rewritten.
- **Triage needs the rows and the acceptance tests.** A story enters a named release only once its rows and its acceptance tests are written. A test that cannot be written means the story is not understood yet. Coding the tests is the story's first child, and they are red first, as every test is.
- **The nightly runs them** (#506): Robot Framework, in `acceptance/`, apart from the code. Each test carries the tag `story-<number>`, and `ongoing` while what it tests is not built; the tag comes off once it passes. A story is `accepted` (closed, every test passes), `green, still open` (every test passes: look, it may be done), `ongoing` (a test of what is not built fails, as expected), `failing` (a test that is not ongoing fails) or `no test yet`. The nightly fails only where a story is failing. A named release is not cut while one of its stories is anything but `accepted`.
- **What is seen** (#507): a page of the named releases and their stories, and a pill for each release in the README, rebuilt each night from the test run and the milestones. Nothing is kept between runs.
- **Done is checked twice.** A story is closed when its acceptance tests pass and a person has checked that the goal holds, not when its children are closed.

## Which wb builds wb

`wb` is built with a `wb` of a fixed revision of `main`, never with the branch being built, so a broken change cannot stop its own fix (#400).

- The session that runs a piece or a release builds the RPM with `packaging/rpm.sh` from the chosen revision. The owner installs it with `sudo dnf install`, as no agent runs sudo.
- The RPM of the revision before is kept, to go back to.
- The revision moves forward only by a choice someone makes. It is written on the issue that moves it: the revision, and why.
- A session that finds a fault in the installed `wb` does not mend it in place. It raises an issue, and goes on with the revision it has, or goes back.

## A piece as a plan of wb

A piece is built as a plan of `wb`, so that `wb status` and the extension show it (the owner, 2026-12-06, #675): `wb plan -b <n>-<words>`, so that the plan's branch is `issue-<n>-<words>` by the pattern `issue-{plan}`; the planner; `wb accept` by a person; then `wb start tester`, `coder`, `reviewer` and `fixer`, each queued on the server. The steps of this document are met this way:

| This document | With `wb` |
|---|---|
| The pull request opened as a draft | `draft_change` of `.watchbill/watchbill.yml` opens it as a draft. |
| The builder one model level below the reviewer | The model table of the revision, `.watchbill/revision/models.yml`: the tester, the coder and the fixer on sonnet, the reviewer on opus. The planner's model is the organisation's file's (opus). Never fable. |
| The review, by a fresh session | `wb start reviewer`: `wb` posts `[reviewer] <plan> round <n>` and the names of the findings on the pull request, and it is the review (CLAUDE.md). `change_comment` of `.watchbill/watchbill.yml` is `adapter/github_review.py`: it posts the round as a review by fa1k3n-bot, with each finding on its line where the diff shows it (#686). The machine that runs the reviewer has fa1k3n-bot logged in to `gh`; without it, the round is posted as one comment, as before. |
| The author's replies | `wb start fixer`: `wb` posts `[fixer] <plan> round <n>` on the pull request, and it is the answer to every finding (CLAUDE.md). The adapter posts each answer as a reply in its finding's thread, and the whole as one comment (#686). Where the fixer's commits came back, `wb` holds the comment back and prints it (#658): after `git push` of the branch, the session that runs the piece posts it as printed with `python3 adapter/github_review.py post <pr> --repo fa1k3n/watchbill`, its text on standard input, never with `gh pr comment`. |
| The second look, and at most two | The reviewer's round 2. `wb` does not refuse a third round: the session that runs the piece holds the limit of two, and `wb status` names a person after the last fix (`review_rounds: 2`). |
| Still blocking after two looks | The session that runs the piece posts a review by fa1k3n-bot that requests changes, as without `wb`. |
| The `[session]` note of each phase | Each round is a signed stamp on the plan's ref, not a comment on the issue. What a note says beyond it (what was decided, what is left) the session that runs the piece writes as a `[session]` comment on the issue. |
| An existing test changed only with the owner's yes | `wb` refuses the fixer's change to a test the tester brought in this plan, and lists every other file beyond the finding as `beyond:` in its answer. A change to a test that was there before the piece is held by the session that runs the piece, which reads the `beyond:` lines and the diff. |
| The full suites on both distributions at the head | Outside the view, which has no `podman` and reaches only the runner's `reach`: a build in the queue after the last round of the coder or the fixer, and CI. |
| The approval of fa1k3n-bot | Outside `wb`, as before: once the reviewer's last round finds nothing that blocks and every check is green, the session that runs the piece marks the pull request ready and approves it. The approval's text says, after its first line: "Left for you: `wb accept <plan>` (the work), then merge". |
| The owner's merge | The owner first accepts the work with `wb accept <plan>`, on the machine that holds the plan's branch, then merges with a squash. The acceptance is the owner's signed word that the work is as wanted, and `wb status` then counts the plan done (#282). A commit on the branch after it voids it, so the owner accepts again after one (WB-TASK-254). The plan's local branch is kept after the merge (#884). |

Points 1 to 3 of [Work that can be followed](#work-that-can-be-followed) are met by the plan itself: a session runs in a view, not a worktree, and the plan's ref with its stamps says which role made each commit, in place of the trailers `Issue:` and `Role:`.

The `wb` that runs a plan is the RPM of [Which wb builds wb](#which-wb-builds-wb), and its revision is written on the issue that moves it. A fault of it met on the way is an issue of its own, as at the shakedown.

## Words

- Flags take git's word, then docker's, and git's where they differ (CLAUDE.md).
- A packaged crate is preferred to lines written by hand, where it does most of the job (CLAUDE.md).
- Fable is spared: reviews and agents use opus, unless the owner says otherwise. Where an issue's Run line names fable, write the change into the issue.
