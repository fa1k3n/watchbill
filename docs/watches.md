# The named releases

The work of Watchbill is released in two places, each with its own milestones: `wb` (fa1k3n/watchbill) and its VS Code extension (fa1k3n/watchbill-vscode), and later the adapters (#429). What a person meets is a set of them together. Such a set is a **named release**, named for a stage of a ship's voyage, from the first watch to **landfall**, which is 1.0. The project "Watchbill" holds the issues of each in its field *Release*.

## What a named release is

- **A set of releases** of `wb`, the extension and the adapters that together let a person do something new. Not every release is a named release: one takes as many releases as its theme needs.
- **Named before it starts**, with its theme, the milestones it holds in each repository, and what a person can do when it is done. A named release is written here before its first piece is built.
- **One theme.** A piece that does not serve the theme waits for the named release that does.

## What a named release holds before it is done

1. **Every milestone in it is closed**, in each repository.
2. **Every release in it is a CI build promoted, never a build of its own** (#410), each verified by a person against the written test cases (#399), the record of each run in `verification/runs/`.
3. **The releases fit together:** the lowest `wb` the extension reads is the named release's `wb` or older; the adapters' range of `wb` holds it.
4. **The nightly system test is green** on the builds of the named release (#412), as far as it is built by then.
5. **The target is walked:** each element of the extension's pictures that the named release builds is marked built in the table of elements, and each that differs has its decision.
6. **The goals are checked:** each issue of the named release is listed under a goal of the README, or under a decision of the owner that added one.
7. **The notes of the named release** name each release, its build and its verification, and what a person can do now.

## The named releases to 1.0

As planned on 2026-11-29. A named release may take more releases than written here; its theme does not change without the owner's word.

| Named release | Holds | A person can |
|---|---|---|
| **First Watch** | `wb` 0.13.0, the extension 0.1.0 | take jobs in and group them into plans, in the new words; see in VS Code whose move each job is, and start a role from it |
| **Change of the Watch** | `wb` 0.14.0, the adapters 0.1.0 | have work handed on from one role to the next (`wb run`, the handover, the listener, the officer), on a local GPU shared by its jobs, with GitHub and GitLab as adapters |
| **Crow's Nest** | `wb` 0.15.0, the extension's pages | see everything from outside: the JSON forms and the extension's pages built on them, confidentiality per path, how long work takes, tiers of model |
| **Dead Reckoning** | `wb` 0.16.0 | book shared resources through the organisation's own systems, and finish or write a plan by hand |
| **Muster** | the verification | find every requirement verified on the build that ships, and the system test whole |
| **Boarding Party** | the breakout | trust the view: a model set only to break out of it (#196), and every way it found closed |
| **Sea Trials** | the candidates | try the release candidates of 1.0, with nothing new but fixes |
| **Landfall** | 1.0 | rely on Watchbill, as below |

`wb` 0.12.1, before the first, is on the project as *Shakedown*: the release checked by hand. It is not a named release.

## Landfall

Landfall is 1.0. It holds all a named release holds, and more, since from it on what Watchbill writes and reads is a promise:

- **Every goal of the README is held**, and every non-goal still one.
- **Every requirement row is Verified** on the build that ships, none Draft or Implemented, and each Deprecated one names what replaced it.
- **The breakout** (#196) is done, and every way out it found is a case of the system test.
- **Reconstruction** (#414) passes on every nightly build: another machine verifies a job's history from git alone.
- **The extension is at 1.0:** every agreed element of its pictures is built; none is provisional, and none differs without a decision.
- **The README informs and gets people started** (#408), and the reference is whole.
- **What is kept stays readable.** From 1.0, every record `wb` writes (stamps, plans, jobs, questions, answers, leases) is read by every later `wb`. A form of a record, a JSON form, a kind of adapter or a plumbing command changes only by adding; a change that takes anything away is 2.0.

After landfall, a new voyage begins: the named releases of 2.0 are named again from the first watch.
