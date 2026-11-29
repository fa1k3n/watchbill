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
