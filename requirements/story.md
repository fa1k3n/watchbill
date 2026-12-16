# Stories

What each story promises, as a team meets it (#536). Each row names its story and is verified by the story's acceptance tests, in `acceptance/stories/`. The rows of the children name the row here that they come from.

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-STORY-1 | `wb run` shall show the next step of a plan as the command it would run, and start nothing, with `--dry-run`. Story: #493. | R | Draft |
| WB-STORY-2 | `wb run` shall stop at each gate a person must pass, end with 1, and name the gate and the step that passes it. Story: #493. | R | Draft |
| WB-STORY-3 | A person shall be able to hold a plan so that no role starts on it until a person releases it, and anyone shall see who held it. Story: #493. | R | Draft |
| WB-STORY-4 | A person shall be able to end a session that runs on a plan from anywhere on its machine, in one command, recorded as their decision. Story: #493. | R | Draft |
| WB-STORY-5 | Each session shall end with a signed record of how it ended, and a session with none shall be unknown, never done. Story: #493. | R | Draft |
| WB-STORY-6 | A session shall start out of a person's sight, and the person goes in only when it waits for them. Story: #493. | R | Draft |
| WB-STORY-7 | After `wb answer`, a person shall always be told what to do next. Story: #492. | R | Draft |
| WB-STORY-8 | A job shall reach the officer as any role is started, and the officer shall judge it ready, in need of a person, or to be split. Story: #492. | R | Draft |
| WB-STORY-9 | Each line of `wb status` shall agree with the others. Story: #494. | R | Draft |
| WB-STORY-41 | A team names its project's tests in `watchbill.yml`, and `wb`, not a model, keeps a build and a fix from changing them or the tester's tests. Story: #493. | R | Draft |
| WB-STORY-42 | A runner is local only where all it uses is local and all it reaches is this machine, worked out by `wb` and never written as a word of its own. Story: #495. | R | Draft |
| WB-STORY-81 | Where two sessions need an exclusive resource of this machine, `wb start` of the second shall be refused at once while the first holds it, and the refusal shall name the first. Story: #498. | R | Draft |
| WB-STORY-82 | `wb status --format json` shall give each exclusive local resource and the session that holds it now. Story: #498. | R | Draft |
| WB-STORY-83 | A session whose runner, role or plan needs a resource the organisation's file does not name shall not start, and the refusal shall name the resource. Story: #498. | R | Draft |
| WB-STORY-121 | With the package `watchbill-adapters` installed, `wb add --from` shall take a job in from a GitHub issue and from a GitLab issue, its text the issue's, and record the adapter's name, version and hash. Story: #497. | R | Draft |
| WB-STORY-122 | `wb` shall refuse an adapter that is not in its form, naming what is missing, and run none of it. Story: #497. | R | Draft |
| WB-STORY-123 | `wb` shall list the adapters it can use, and say each one it cannot. Story: #497. | R | Draft |
| WB-STORY-124 | A tool that an adapter needs and that is not installed shall be refused in `wb`'s words, with the step that mends it. Story: #497. | R | Draft |
| WB-STORY-125 | A review requested from the reviewer's identity shall count as the go-ahead only from a person the organisation allows. Story: #480. | R | Draft |
| WB-STORY-126 | `wb` shall say each review request it ignores, and who made it. Story: #480. | R | Draft |
| WB-STORY-127 | A build of `wb` shall name the commit and the build it was made in, the same in a nightly build and in the release that promotes it. Story: #500. | R | Draft |
| WB-STORY-128 | Each verification shall be recorded against one build, with the sums of the RPMs it installed. Story: #500. | R | Draft |
| WB-STORY-129 | The README shall link to the published reference. Story: #501. | R | Draft |
| WB-STORY-131 | A start with no person present shall be asked for by name, and shall never be the default. Story: #649. | R | Draft |
| WB-STORY-132 | The stamp of a start with no person present shall say so, and shall be signed by a key that may start only that way. Story: #649. | R | Draft |
| WB-STORY-133 | A start with no person present shall be refused for every limit of the rule table that a person holds in an attended start, and the refusal shall name the limit. Story: #649. | R | Draft |
| WB-STORY-134 | A start with no person present shall pass no guard. Story: #649. | R | Draft |
| WB-STORY-135 | Every limit of the rule table shall be listed with where it is held for a start with no person present: refused by `wb start`, found after the session, or held by a person alone. Story: #649. | R | Draft |
| WB-STORY-136 | Job content shall enter `wb` only as text, from standard input, a file or a block: no command of `wb` reads the text of an issue or a change from a tracker to form or refresh a job. Story: #846. | R | Draft |
| WB-STORY-137 | The findings that `wb status` and the fixer go by shall be recorded only as signed commits on the plan's ref: neither calls `change_comment_bodies`, or any successor of it, to learn which findings are open. Story: #846. | R | Draft |
| WB-STORY-138 | The answers to questions shall be written only on the plan's ref, as the same record whether they are given one by one or in a batch (standard input or a file): no question or answer is read from a tracker's comments for a plan that has a ref. Story: #846. | R | Draft |
| WB-STORY-139 | `wb` shall never read back an outbound notice (a stamp, an optional copy of findings or answers), whether a pattern or a person posts it: an outbound pattern that is missing or fails does not change the status. Story: #846. | R | Draft |
| WB-STORY-140 | With the same plan's ref and the same local observables, two machines shall give the same `wb status`, with no network access to a tracker. Story: #846. | R | Draft |
| WB-STORY-141 | An answer recorded by a key that `.watchbill/signers` names as a relay for a person shall count as that person's answer, and name the relay and its source. Story: #846. | R | Draft |
| WB-STORY-142 | `wb answer` shall read answers only from `-m`, `-F` or the editor's file, through one reader, and ask no question in the terminal. Story: #846. | R | Draft |
| WB-STORY-143 | Before a round of a plan starts, `wb start` shall say which commit its work starts from, and how far that commit is behind the project's shared default branch. Story: #819. | R | Draft |
| WB-STORY-144 | `wb status <plan>` shall say at any time what the plan's work started from and how far behind it is, the same as `wb start` says. Story: #819. | R | Draft |
| WB-STORY-145 | `wb doctor` shall say each state by which a plan's work comes to start from an old tree: a default branch behind the shared one or parted from it, a plan's base behind it, and a plan's file whose requirements the shared default branch holds otherwise; each with the `wb` command that mends it, or that `wb` has none. Story: #819. | R | Draft |
| WB-STORY-146 | At each stop of a plan where a person must act, `wb` shall say the step that goes on from it, and a step that is a command shall be one of `wb`'s that it takes at that moment; where `wb` has no command for it, `wb` shall say that. Story: #819. | R | Draft |
| WB-STORY-147 | A person shall be able to take back one round whose work has left the plan's branch, and the rounds before and after it shall keep counting. Story: #819. | R | Draft |
