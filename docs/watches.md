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
3. **The releases fit together:** the lowest `wb` the extension reads is the `wb` released with it or older; the interface the adapters need is one that `wb` provides (`watchbill-adapter-interface`, #188).
4. **The nightly system test is green** on the builds (#412), as far as it is built by then.
5. **The target is walked:** each element of the extension's pictures that the release builds is marked built in the table of elements, and each that differs has its decision.
6. **The goals are checked:** each issue in it is listed under a goal of [goals.md](goals.md), or under a decision of the owner that added one.
7. **The notes** name each release, its build and its verification, and what a person can do now.

## Eight bells

Eight bells is 1.0. It holds all a release holds, and more, since from it on what Watchbill writes and reads is a promise:

- **Every goal of [goals.md](goals.md) is held**, and every non-goal still one.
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

**The test, proposed.** An issue belongs to eight bells only if 1.0 cannot be claimed without it: a goal of `docs/goals.md` held, every row verified on the build that ships, the breakout done, reconstruction passing, an agreed element of the extension's target, or the promise that records stay readable. An issue that makes Watchbill better, but is not needed for it to be trusted, belongs to dead reckoning.

**Open questions.**
- Is a tier of model (#339) part of trust, or of steering?
- Which elements of the extension's target are agreed for 1.0, and which wait?
- Is the test above the whole test, or does the owner keep a list of exceptions, each with why?

### Dead reckoning (2.0): steering by the record, checked against what is found

**Vision, proposed.** Watchbill knows where the work stands from what it recorded on the way, and checks it against what it finds. A navigator works out the ship's place from the log, and corrects it with a sounding or a fix.

**Mission, proposed.** From its own records, Watchbill tells a team how long work will take, what it will need and where it will wait; routes each job to the model and the machine that can do it; and gives the organisation the evidence to plan its people and its hardware. An explorer tries what nobody wrote down, on what is built, so that the record holds what was found as well as what was planned (#474).

**What it rests on.** Eight bells' promise: it can steer by records only because, from 1.0, they stay readable.

**Learning from misses, proposed.** Watchbill gets better by counting what its records show when a decision is made, never by keeping a score or changing itself:

- A miss is a record already there: a second planner round, an acceptance voided, a plan mended by hand, rounds or time past the estimate, findings that point back to the plan.
- What is counted changes the routing (which tier, which model, which machine), never what the agents are told. A pattern of misses may show a person where a prompt is weak; changing it is a change of the revision, by a person.
- A person sets the thresholds in the rule table; the program applies them and says what it counted, so anyone can check it, and another machine counts the same.
- Too few records to say is said. It never steps below a floor, and never sends classed code to a model it may not reach.

**Checked against what is found, proposed.** The record says what was planned and done; an observation says what is true of what was built:

- The explorer (#474) works on a build or a running service without a script, under a charter, and writes down each finding with the steps that repeat it. A finding becomes a job, or a test that fails until it is fixed. It is the same role whatever it explores: a hardware rig, a load on a service, a REST server, a pentest.
- Whether a build is affected by a published vulnerability: a rule finds the component and its version in the build; a session reads the advisory, the code and the configuration, and says whether the vulnerable code is there and can be reached; a person signs the answer; an explorer may prove it with a test that fails until it is fixed.
- A finding is a record like any other, so it also feeds the steering: findings that point back to the plan are misses.

**Open questions.**
- Is the explorer in dead reckoning, or in a minor release after eight bells?
- What counts as a miss, exactly, for each role, and who decides it?
- Over how many records, and how far back?
- Does a count only suggest, or may a rule of the rule table act on it alone?
- Where is the line between steering and the extension's views of the same records?

## Between the named releases

Proposed on 2026-11-30, to be questioned and defined.

**A named major is the release to stay on; the minors after it lead to the next.** The major is supported for long: its later releases are patches, and change nothing it promised. The minor releases after it carry what is new for the next major, as previews, for a team that wants it early. What a preview brings is settled, and kept, when the next major is released.

**Open questions.**
- How long a named major is supported, and what a patch to it may carry.
- Whether a preview's records fall under the major's promise that every record stays readable, or are marked as a preview's and may change until the next major.
- Whether a preview is a minor release of its own, or a feature turned on in one.
- What the extension does with a preview of `wb`.
