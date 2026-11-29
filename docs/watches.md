# Named releases

The work of Watchbill is released in two places, each with its own milestones: `wb` (fa1k3n/watchbill) and its VS Code extension (fa1k3n/watchbill-vscode), and later the adapters (#429). What a person meets is a set of them together.

**Only a major release is named.** It is a promise: what it writes and reads stays so for every release of that major. Releases before 1.0, and minor and patch releases after it, go by their versions: `wb` 0.13.0 with the extension 0.1.0. The owner decided this on 2026-11-29 (#450), in place of a name for each minor release (#434).

- **1.0 is eight bells**: on a ship, the eighth bell ends the watch.
- **2.0 is dead reckoning**: knowing where the ship is from what was recorded on the way, as another machine knows a job's history from its records (#414). The owner named it on 2026-11-29.
- **Each later major is named by the owner when it is planned**, a name of its own.

## What every release holds before it is released

Named or not, each release of `wb` and of the extension, and each set released together:

1. **Every milestone in it is closed**, in each repository.
2. **Each release is a CI build promoted, never a build of its own** (#410), verified by a person against the written test cases (#399), the record of each run in `verification/runs/`.
3. **The releases fit together:** the lowest `wb` the extension reads is the `wb` released with it or older; the adapters' range of `wb` holds it.
4. **The nightly system test is green** on the builds (#412), as far as it is built by then.
5. **The target is walked:** each element of the extension's pictures that the release builds is marked built in the table of elements, and each that differs has its decision.
6. **The goals are checked:** each issue in it is listed under a goal of the README, or under a decision of the owner that added one.
7. **The notes** name each release, its build and its verification, and what a person can do now.

## Eight bells

Eight bells is 1.0. It holds all a release holds, and more, since from it on what Watchbill writes and reads is a promise:

- **Every goal of the README is held**, and every non-goal still one.
- **Every requirement row is Verified** on the build that ships, none Draft or Implemented, and each Deprecated one names what replaced it.
- **The breakout** (#196) is done, and every way out it found is a case of the system test.
- **Reconstruction** (#414) passes on every nightly build: another machine verifies a job's history from git alone.
- **The extension is at 1.0:** every agreed element of its pictures is built; none is provisional, and none differs without a decision.
- **The README informs and gets people started** (#408), and the reference is whole.
- **What is kept stays readable.** From 1.0, every record `wb` writes (stamps, plans, jobs, questions, answers, leases) is read by every later `wb`. A form of a record, a JSON form, a kind of adapter or a plumbing command changes only by adding; a change that takes anything away is the next major.

Each later major asks the same of itself, with its own promise.

## The purpose of each named release

Proposed on 2026-11-29, to be questioned and defined. Each is a statement of what the release is for, and a test that tells where an issue belongs. None is a decision until the owner marks it so here, with the date.

### Eight bells (1.0): trust

**Purpose, proposed.** A team doing embedded work can let agents work an issue from plan to change, under rules a person sets and the program enforces, and anyone can verify afterwards what happened, from git alone.

**The test, proposed.** An issue belongs to eight bells only if 1.0 cannot be claimed without it: a goal of the README held, every row verified on the build that ships, the breakout done, reconstruction passing, an agreed element of the extension's target, or the promise that records stay readable. An issue that makes Watchbill better, but is not needed for it to be trusted, belongs to dead reckoning.

**Open questions.**
- Is a tier of model (#339) part of trust, or of steering?
- Which elements of the extension's target are agreed for 1.0, and which wait?
- Is the test above the whole test, or does the owner keep a list of exceptions, each with why?

### Dead reckoning (2.0): steering by the record

**Vision, proposed.** Watchbill knows where the work is from what it recorded on the way, and steers by it.

**Mission, proposed.** From its own records, Watchbill tells a team how long work will take, what it will need and where it will wait; routes each job to the model and the machine that can do it; and gives the organisation the evidence to plan its people and its hardware.

**What it rests on.** Eight bells' promise: it can steer by records only because, from 1.0, they stay readable.

**Learning from misses, proposed.** Watchbill gets better by counting what its records show when a decision is made, never by keeping a score or changing itself:

- A miss is a record already there: a second planner round, an acceptance voided, a plan mended by hand, rounds or time past the estimate, findings that point back to the plan.
- What is counted changes the routing (which tier, which model, which machine), never what the agents are told. A pattern of misses may show a person where a prompt is weak; changing it is a change of the revision, by a person.
- A person sets the thresholds in the rule table; the program applies them and says what it counted, so anyone can check it, and another machine counts the same.
- Too few records to say is said. It never steps below a floor, and never sends classed code to a model it may not reach.

**Open questions.**
- What counts as a miss, exactly, for each role, and who decides it?
- Over how many records, and how far back?
- Does a count only suggest, or may a rule of the rule table act on it alone?
- Where is the line between steering and the extension's views of the same records?
