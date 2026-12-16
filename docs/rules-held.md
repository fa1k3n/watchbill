# Where each rule is held, with no person present

At a terminal a person holds what the rule table leaves to people: they read what `wb` says and decide whether to start. A start with no person present, `wb start --unattended` (#650), has no one to decide. So `wb start` refuses it wherever a person would have held a limit (#651). This file says, for each key of the rule table and each entry of `always_to_a_person`, where it is held for such a start. A test fails where a key of the table has no line here (WB-RULE-232).

`wb start <role> <plan> -n --unattended` lists every gate that holds, and `wb start <plan> -n --unattended --format json` lists them for every role of a plan, each as the check `gate`.

## The keys of the rule table

| Key | Where it is held for an unattended start |
|---|---|
| `review_rounds` | `wb start` refuses a reviewer or a fixer round past the last round of review (WB-BUILD-412). At a terminal a person may still start one more. |
| `last_message_asks` | Not held until `wb` reads the last message of a session (#88). The owner accepted this on 2026-12-09 (gap 5b of #721). |
| `always_to_a_person` | Each entry is held as its own line below says. |
| `classed_code` | `wb start` refuses classed code for every start, attended or not, until a session sees only its files (#65). |
| `verifier` | The verifier of classed code is a person: `wb accept` of the work holds it (`src/finished.rs`). |
| `officer_queues` | Not used: there is no officer in `wb`. The officer stays a role of the rule table, with `prompt: none`, and no session of it is started. |
| `added_requirement_goes_to` | Held by a person alone: an added requirement is a person's step, and the next role is the one `wb start <plan> -n --format json` says would start. |
| `roles` | Each key of a role is held as its own line below says. |
| `step` | Held by the prompt alone: it is no limit. |
| `produces` | Held by the prompt alone: it is no limit. |
| `reads` | Held by the view: a session sees only the files its role may read, and the take-back brings back only what may come back. |
| `may` | Held by the view and the take-back: what a session does outside them does not come back onto the branch. |
| `may_not_also_hold` | Held by the session: each session holds its own role. `wb start` refuses no role because the key that signs its stamp signed the stamp of another role of the plan, so one key may start the tester and then the coder (WB-BUILD-419). |
| `prompt` | Held by the prompt alone: it is no limit. |
| `quiet_minutes` | Held by the watchdog, for every start: past it with nothing changed in the view, `wb` says so. |
| `max_minutes` | Held by the watchdog, for every start: past it, `wb` ends the session. |

## The entries of `always_to_a_person`

| Entry | Where it is held for an unattended start |
|---|---|
| `change_to_an_existing_test` | `wb start` refuses the tester, whose work is to change tests, and the coder and the fixer where nothing takes back a change to an existing test: where the role has no plan's file, or `tests` of `watchbill.yml` names no path that the branch holds (WB-BUILD-417). Where `watchbill.yml` has no `tests` at all, it says so, with the line to add (WB-BUILD-508). |
| `change_under_watchbill_folder` | `wb start` refuses every role but the planner that has no plan's file (WB-BUILD-418). A role with a plan's file is held to the plan's paths by the view and the take-back, and the planner's commit to the plan's file alone. |
| `verification_of_classed_code` | Classed code is refused for every start, and its verifier, a person, is held by `wb accept` of the work (`src/finished.rs`). |
| `finding_open_after_last_round` | Held by `review_rounds`: no fixer starts past the last round. And by the gate of a needs_person (WB-BUILD-414). |
| `last_message_without_its_fields_after_last_ask` | Not held until `wb` reads the last message of a session (#88). The owner accepted this on 2026-12-09 (gap 5b of #721). |
| `requirement_added_to_a_change` | Held by a person alone: an added requirement is a person's step, and the next role is the one `wb start <plan> -n --format json` says would start. |
| `check_of_a_fix_after_last_round` | Held by `review_rounds`: no reviewer starts past the last round. And by the gate of a needs_person (WB-BUILD-414). |
| `merge` | Held by the git server: `wb` never merges. |

## The gates that are not keys of the table

| Gate | Where it is held for an unattended start |
|---|---|
| The fixer follows the reviewer | `wb start`, for every start. |
| An open question on the plan, of any role | `wb start` refuses it, naming each question (WB-BUILD-413). |
| A session that ended with a `needs_person` that is not `none` | `wb start` refuses it, naming the round (WB-BUILD-414). |
| A last stamp with no record of its end, or one whose end is `failed` or `interrupted` | `wb start` refuses it, naming the round and its end (WB-BUILD-415). An end `brought`, of a round whose work a take-back brought into the plan, is not refused (WB-BUILD-467). |
| A plan's file that waits for its acceptance | `wb prompt` refuses it, for every start, as at a terminal. |
| A red CI for the reviewer | `wb start reviewer`, for every start (WB-BUILD-14). |
| A commit that was refused, or a kept view | A guard, and `--unattended` is not taken with a guard's flag (WB-BUILD-407). |
| A fixer after a review that left no finding of the level `must` or `open` | A guard at a terminal, which `--ignore-no-must` passes (WB-BUILD-441, WB-BUILD-442). With no person present a fixer that a gate refuses (WB-BUILD-412, WB-BUILD-417) is refused there, without reading the change's comments; one that passes the gates is refused by this guard, before anything is posted, and `--ignore-no-must` is not taken with `--unattended` (WB-BUILD-443). Where no comment of the round is found on the change, this guard does not refuse it (WB-BUILD-445). Where the comments cannot be read, this guard does not refuse it either, but the start still ends with 1 on the failed read, before anything is posted, as before #765. |
| An exclusive resource held by another session | `wb start`, for every start (#382). |
