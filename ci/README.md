# Starting a role from CI

Watchbill has no orchestrator. Every limit and gate lives in `wb start`. With `--unattended`, it refuses everything a person would otherwise have held: rounds past `review_rounds`, open questions, a `needs_person`, a session with no clean end, a role that may change an existing test, and a role with no plan's file. `docs/rules-held.md` lists each key of the rule table and where it is held. So whatever starts `wb` can be simple.

`wb-next.sh` is that simple thing. It reads only the names of the plans from `wb status --format json`. For each plan it asks `wb start <plan> -n --unattended --format json`, which gives every role of the plan and whether it would start. Only then does it run `wb start <role> <plan> --unattended`, which makes every check again. The script judges nothing itself, but for one thing: it never starts the planner. Planning, and planning again, is a person's to start.

`architecture/` (a check, #652) and `complexity/` (a measurement, #832) are of this repository's own CI, and no part of the example.

## Files

| File | Goes to |
|---|---|
| `wb-next.sh` | `ci/wb-next.sh` in the repository |
| `gitlab-ci.yml` | merged into `.gitlab-ci.yml`, with a pipeline schedule and `WATCHBILL_NEXT=1` |
| `watchbill-next.yml` | `.github/workflows/watchbill-next.yml` |

## The machine it runs on

One machine the organisation sets up for Watchbill:

- `wb` from its RPM, at the version the repository is pinned to (`wb doctor` checks it first).
- bubblewrap with user namespaces. A Docker executor or a hosted GitHub runner will not do.
- `/etc/watchbill/organisation.yml`, naming the runners it may use. Classed code is refused for every start until a session sees only its files.
- A runner whose `start` works with no terminal (for example `claude -p`).
- A signing key of its own, in `.watchbill/signers` with `unattended` and nothing else. It can then sign no stamp that says a person started it, and no acceptance.
- `git` and `jq`.

## What a run does

1. Fetches `refs/watchbill/*` and the notes from `origin`.
2. Reads the names of the plans from `wb status --format json`.
3. For each, asks `wb start <plan> -n --unattended --format json`, and leaves out the planner:
   - **one role would start:** starts it, in the foreground, up to `WB_NEXT_MAX` sessions in a run;
   - **no role would start:** logs `wb`'s reasons for each role and moves on. The plan waits for a person, and `wb status` shows it there too. The job stays green, so red always means something failed;
   - **more than one role would start:** logs them and starts none. Which goes next is a person's to say.

## Settings

| Variable | Default | Means |
|---|---|---|
| `WB_NEXT_MAX` | `1` | sessions started in one run |
| `WB_NEXT_DRY_RUN` | `0` | `1` says what would start and what is blocked, and starts nothing |
| `WB_NEXT_FETCH` | `1` | `0` skips the fetch from `origin` |

Try it by hand first: `WB_NEXT_DRY_RUN=1 sh ci/wb-next.sh`.

## When it goes red

- A session started and did not end with 0. `wb` records its end, and the next unattended start of that plan is refused until a person looks.
- `wb start -n` ended with anything but 0 or 1: usually a `wb` with no `--unattended`. What `wb` said on standard error is printed under it.
- `wb status` or `wb start -n` failed, or printed a JSON format other than 1. Read the release notes of the new format before changing the script.

## Accepted trade-offs

- **Latency.** A hand-off waits for the next scheduled run, up to an hour at an hourly schedule.
- **Long jobs.** A session runs in the job's foreground. Set the CI timeout above the largest `max_minutes` of the rule table; `wb` ends a session past it itself. A job killed anyway leaves a stamp with no end, which the next run sees as blocked, so it goes to a person.
- **Who starts it.** The stamp says `started: unattended` and is signed by the machine's key, not a person's. That is the record an assessor reads.
