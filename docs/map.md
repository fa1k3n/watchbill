# The map of the code

This map says where each thing of `wb` is.
Read it first, before any search.
Each file of `src/` and `tests/` is named here by its whole path, and a test holds that true (WB-CMD-98, WB-CMD-99).
Where a file comes, goes or changes its purpose, the map is changed in the same pull request.
The areas are the files of `requirements/`: STATUS is `requirements/status.md`, and so on.
The functions named are the main ones, not all.

## Where is …

- **The command line and the usage:** `src/lib.rs` holds `USAGE`, `usage_of` (the usage of one command alone, which an error prints; a word that is no command prints `wb --help`), `run` (the dispatch) and the reading of words (`next`, `named`, `quiet_of`); each command's own words are in `src/command/`.
- **The commands, built and planned:** `src/layout.rs`, the one list that the help, the usage and the dispatch are made from.
- **The exit statuses:** `run` in `src/lib.rs` returns them, and `src/main.rs` ends with them; `used` in `src/command/shared.rs` gives 2 for a command used wrongly, and `a_name` beside it says why a name given to a flag is refused: it begins with `-` (#754).
- **The refusals, limit or guard:** `src/refusal.rs` (`limit`, `guard`, `say`).
- **The help of each role:** `help_on` in `src/command/help.rs`, with `detail` in `src/purpose.rs`.
- **The loader of YAML:** `load` in `src/yamlfile.rs`, the only reader of YAML.
- **The rule table and the model table:** `load` and `load_revision` in `src/rules.rs`.
- **The signing and its checks:** `src/signers.rs` (`sign`, `verify`, `verify_commit`, `signing_ready`, `make`).
- **The stamps:** `src/stamps.rs` (`make`, `read`, `push`, `record`); the level of a stamp is in `src/command/level.rs`, the faults of its values in `src/command/stamps.rs`.
- **The view:** `src/view.rs` and the files of `src/view/`; `make` in `src/view/make.rs` makes one, `run` in `src/view/run.rs` runs the sandbox.
- **The take-back:** `take_back` in `src/view/back.rs`, which reads the commits with `src/view/commits.rs` and checks them with `src/view/vet.rs`; `run_take_back` in `src/command/take_back.rs` runs it after a session.
- **The bounded read of a file a session wrote:** `src/bounded.rs`.
- **The JSON forms:** `wb status --format json` (format 1), written by `src/status/json_form.rs` with the writer of `src/json.rs`; the flag is read in `run_status` in `src/command/status.rs`. `wb start -n --format json` (the form `start`, format 1, #381), written by `start_line` in `src/command/start_form.rs` from the same `Report` of `src/command/dry.rs` as the text of the dry run; the flag is read in `read_words` in `src/command/words.rs`, and the form with no role in `run_every_role` in `src/command/start.rs`. The forms for scripts besides it are `wb status --porcelain` (`src/status.rs`) and `wb log` (`src/log.rs`). The example files of the JSON forms, which the extension reads, are in `tests/golden/`, a folder for each command and a file for each case; the helper that compares with them is `tests/common/golden.rs`, tested by `tests/golden.rs` (`WB_GOLDEN=write` writes the files).
- **The prompt of a role:** `assemble` in `src/prompt.rs`.
- **The start of a session:** `start` in `src/command/start.rs`, then `run` in `src/starter.rs`.
- **The gates of a start with no person present:** `gates` in `src/command/start.rs` (#651), asked by `run_start` and by `dry_start` of `src/command/dry.rs` with `--unattended` alone; where each key of the rule table is held for such a start is `docs/rules-held.md`, and its test is in `tests/rules.rs`.
- **Starting a role from CI:** `ci/wb-next.sh`, `ci/gitlab-ci.yml` and `ci/watchbill-next.yml`, an example of a job and no part of `wb` (#651); `ci/README.md` says how to set it up.
- **The architecture in C4:** `docs/architecture/`, a LikeC4 model, the project `watchbill`: `wb.c4` (the container `wb`, its components each naming its files of `src/`, its uses and libraries, #576), `interfaces.c4` (the two contracts `jsonForms` and `adapterInterface`), `landscape.c4` (people and systems, with the extension and the adapters imported from their own projects, #607) and `workspace.c4` (the views of the whole), and the files of the fitting out of 0.14.0, `fit-0.14.0-a.c4` to `fit-0.14.0-e.c4`, and of 0.15.0, `fit-0.15.0-a.c4` and `fit-0.15.0-b.c4` (#805) and `fit-0.15.0-c.c4` (its second sprint, #857), each written with `extend`, whose components name no files until the piece that builds them moves them into `wb.c4`. `REPOS` pins the commits of the other two repositories, and `whole.sh <parent>` clones them there and links this checkout beside them. `tests/architecture.rs` holds it true; the test that LikeC4 reads the three whole is `acceptance/ArchitectureLibrary.py` with `acceptance/stories/architecture_as_code.robot`.
- **The check of the approval of the model, in CI:** `ci/architecture/`, a Cargo package of its own and no part of `wb` (#652): the program `architecture <base> <head>`, run by the job `architecture` of `.github/workflows/ci.yml`, built from the base of a pull request. It was the module `architecture` of `wb` until #652, moved: `ci/architecture/src/lib.rs` (`model_of`, `Model::canonical`, `Model::hash`, `difference`, `approval`, `read_export`, and its own strict reader of JSON), `ci/architecture/src/signers.rs` (the few lines of `wb`'s `src/signers.rs` it needs: `git` with no replace ref, no graft and nothing fetched, `load` of the list of the default branch, `verify_commit`) and `ci/architecture/src/main.rs` (the program). Its tests are in `ci/architecture/tests/` (`model.rs`, the model and its hash; `check.rs`, the program run as a process), with the exports of LikeC4 in `ci/architecture/tests/fixtures/` and helpers in `ci/architecture/tests/common/`.
- **The complexity of the status derivation, in CI:** `ci/complexity/`, a Cargo package of its own with no crate and no part of `wb` (#832): the program `complexity [--pill | --per-function] <file>...`, which prints the sum, the JSON of the pill, or a line for each function (#878). The job `test` of `.github/workflows/ci.yml` prints the sum, and the job `board` of `.github/workflows/stories.yml` writes the file that the pill `CC (status)` of the README reads. `ci/complexity/src/tokens.rs` reads Rust text as a tree of tokens, `ci/complexity/src/count.rs` gives the functions with their numbers (`functions`; `decisions` says what is a decision point) and `ci/complexity/src/main.rs` is the program; `ci/complexity/README.md` says what is counted. Its tests are in `ci/complexity/tests/` (`count.rs`, what counts; `program.rs`, the program run as a process; `repository.rs`, the steps of the two workflows, the README and the note).
- **The review adapter of this repository:** `adapter/github_review.py`, no part of `wb` and not in the RPM (#686). The patterns `change_comment`, `change_comment_bodies` and `change_comments` of `.watchbill/watchbill.yml` name it: `main` reads the words, `findings_in` reads the findings as `src/findings.rs` does, and `right_lines` gives the lines a diff shows. Its tests are `adapter/test_github_review.py`, run by the job `documents` of `.github/workflows/ci.yml`.
- **Explorations:** `explore/`, no part of `wb` and not in the RPM. `explore/reqif/` (#538, #539): `to_sdoc.py` writes one area file of `requirements/` as SDoc, StrictDoc's format, `job.sdoc` is `requirements/job.md` so written, and `test_to_sdoc.py` holds the script. Given the results of a run (`cargo test`'s output and Robot's `output.xml`), `to_sdoc.py` also writes each row's result and the stylesheet that colours a StrictDoc page of them (#744). Run by hand, as its `README.md` says, and not by CI.
- **The test helpers:** `tests/common/`.

## The command line

- `src/main.rs`: the program; it hands the words to `run` and ends with its exit status.
  In a view it is also the way out of the sandbox, by `forward` in `src/reach.rs`.
  Areas: CMD. Tests: `tests/cli.rs`.
- `src/lib.rs`: the command `wb`: its modules, `USAGE`, `VERSION`, and `run`, which reads the first word and dispatches.
  Functions: `run`, `guarded`, `word`, `run_command`, `usage_of`, `next`, `named`, `quiet_of`.
  Areas: CMD. Tests: `tests/cli.rs`, `tests/options.rs`, `tests/short_flags.rs`, `tests/usage_after_error.rs`.
- `src/layout.rs`: the command layout: the groups, the commands, and those not built yet.
  Functions: `is_command`, `planned`, `help`, `help_of`.
  Areas: CMD. Tests: `tests/layout.rs`, `tests/completion.rs`, `tests/manpages.rs`.
- `src/refusal.rs`: each refusal is a limit or a guard, and says which; also the quiet flag, the detail that is said only with `-v`, the colour of a refusal and of a hint, and the plan's name in a refusal of `wb accept` (#733).
  Functions: `limit`, `guard`, `say`, `hint`, `inform`, `detail`, `set_quiet`, `quiet`, `set_terse`, `terse`, `name_plan`.
  Areas: CMD. Tests: `tests/refusals.rs`.
- `src/command/mod.rs`: the commands of `wb`, one module to an area.
- `src/command/shared.rs`: what every command uses: the plan a prefix names, the home folder, the roles, and the words of a refusal.
  Functions: `used`, `whole_plan`, `home_folder`, `renamed_role`, `value_of`.
- `src/command/color.rs`: whether the output is in colour (`--color`).
  Functions: `color_is_on`, `color_is_wanted`.
- `src/command/help.rs`: the help of `wb`, of each command and of each role.
  Functions: `run_help`, `help_on`.
  Areas: CMD, ROLE. Tests: `tests/layout.rs`, `tests/purpose.rs`.
- `src/command/words.rs`: the words of `wb start`, `wb prompt` and `wb list`, and the line that reads them; `--unattended` and the flags it is not used with, refused before any other check (#650).
  Functions: `read_words`.
- `src/command/dry.rs`: `wb start <role> <plan> -n`: every check of a start, none ending the run, and nothing written; with `--format json` the same checks as a line of the form `start` (#381), written by `src/command/start_form.rs`.
  Functions: `dry_start`.
  Areas: BUILD. Tests: `tests/view.rs`, `tests/grouped.rs`, `tests/start_json.rs` (`wb start -n --format json`, #381).
- `src/command/start_form.rs`: the form `start` of `wb start -n --format json`, format 1 (#381): `start_line` writes one line from the checks of the dry run, a `Check` to each that does not hold or is not made, and `unattended` true where `--unattended` is given (#650).
  Functions: `start_line`.
  Areas: BUILD. Tests: `tests/start_json.rs`.
- The command line of one command each, which reads its words and calls the module that does the work:
  `src/command/accept.rs` (`run_accept`),
  `src/command/answer.rs` (`run_answer`),
  `src/command/check.rs` (`run_check`, `check_on`),
  `src/command/clean.rs` (`run_clean`),
  `src/command/compare.rs` (`run_compare`),
  `src/command/doctor.rs` (`run_doctor`, `doctor`),
  `src/command/init.rs` (`run_init`, `init_on`),
  `src/command/list.rs` (`run_list`),
  `src/command/log.rs` (`run_log`),
  `src/command/plan.rs` (`run_plan`, `plan`, `plan_on`, and `intake` for `wb plan -b <plan>` with a text, #520),
  `src/command/sources.rs` (`Sources`, the words that give a job's text, which `wb plan -b` takes, #520, and `set_up_root`; until #655 it was the file of `wb add`),
  `src/command/prompt.rs` (`run_prompt`, `prompt`, `print`),
  `src/command/revision.rs` (`run_revision`, `revision`),
  `src/command/status.rs` (`run_status`),
  `src/command/upgrade.rs` (`run_upgrade`),
  `src/command/view.rs` (`run_view`, `view_command`).
  Their tests are those of the module each calls, below, and `tests/short_flags.rs`.

## The revision and the pin

- `src/manifest.rs`: the manifest of the revision: its files, the SHA-256 of each, and the hash of the revision.
  Functions: `manifest`, `files`, `hash_of`, `revision_hash`, `released`.
  Areas: REV. Tests: `tests/manifest.rs`, with `tests/fixtures/`.
- `src/check.rs`: `wb check`: whether a repository is still at its pinned revision, and the installed `wb` is that revision.
  Functions: `check`.
  Areas: CHECK. Tests: `tests/check.rs`.
- `src/compare.rs`: `wb compare`: what changed between the installed revision and the one a repository is pinned to; no revision is read from git history (#658).
  Functions: `compare`.
  Areas: REV. Tests: `tests/compare.rs`.
- `src/upgrade.rs`: `wb upgrade`: pins a repository to the installed revision, adds `.watchbill/plans/` to `.gitignore` (#404) and `tests: [tests]` to `watchbill.yml` (#789), and says first what it will write; it says where no key holds the role `unattended` (#789); what it leaves is said by kind, or each with `-v` (#733).
  Functions: `upgrade`, `compare`.
  Areas: UPGRADE. Tests: `tests/upgrade.rs`.
- `src/init.rs`: `wb init`: sets Watchbill up in a repository: `.watchbill/watchbill.yml`, the revision, and the line `.watchbill/plans/` in `.gitignore` (#404).
  Functions: `init`, `render`, `read_pin`, `repository_root`.
  Areas: INIT, PIN. Tests: `tests/init.rs`, `tests/pin.rs`, `tests/render.rs`, `tests/options.rs`.
- `src/detect.rs`: what `wb init` proposes, read from the repository itself: its folder, `origin`, the files of a CI driver.
  Functions: `detect`, `parse_remote`, `git_output`, `project_name`, `ci_files`.
  Areas: INIT. Tests: `tests/detect.rs`.
- `src/doctor.rs`: `wb doctor`: what this machine needs to run Watchbill for this repository, one line to a check.
  Functions: `doctor`, `programs_of`.
  Areas: CMD, BUILD. Tests: `tests/doctor.rs`.
- `src/yamlfile.rs`: the one loader of YAML: plain values only, and a key written twice, a tag, a merge key and an alias refused.
  Functions: `load`, `load_bytes`, `load_following`, `reading`.
  Areas: RULE. Tests: `tests/yamlfile.rs`.
- `src/rules.rs`: the rule table and the model table of the revision, read and checked; nothing here acts on a rule.
  Functions: `load`, `load_revision`, `renamed`.
  Areas: RULE. Tests: `tests/rules.rs`.
- `src/confidentiality.rs`: the organisation's file, its resources, the `uses` of its runners (#388) and their `start` and `unattended` (#788), the level of a repository, and whether a runner is cleared for the planner.
  Functions: `read`, `repository_level`, `clear_planner`, `program_in` (a runner's program, past `env`, #666), `env_by_path` (an `env` named by its path, looked at too).
  Areas: CONF, RES. Tests: `tests/confidentiality.rs`.

## The prompt and the roles

- `src/prompt.rs`: the prompt of an assignment: the role's text of the revision, then the project's own text, with the placeholders filled.
  Functions: `assemble`, `assemble_with`, `require_role`, `derive`, `role_names`, `project_refusals`, `stamp`.
  Areas: PROMPT. Tests: `tests/prompt.rs`, `tests/prompt_command.rs`, `tests/issue_prompt.rs`, `tests/origin.rs`, `tests/head.rs`, `tests/roles.rs`, `tests/roles_ref.rs`, `tests/renamed.rs`.
- `src/purpose.rs`: the purpose of a role, the first line of its role file, and the detail that `wb help <role>` prints.
  Functions: `split`, `detail`, `clears`.
  Areas: ROLE. Tests: `tests/purpose.rs`.
- `src/findings.rs`: the findings of the reviewer and the fixups of the fixer; whether a reviewer's comment of a round is on the change at all (`has_review_of`, #765).
  Functions: `findings_in`, `name_of`, `fixup_of`, `check`.
  Areas: ROLE. Tests: `tests/findings.rs`.
- `src/answer.rs`: `wb answer`: the open questions of a plan, read from the plan's ref alone, shown one at a time, and the answers and the ask-backs (#732) written as signed commits on the ref; nothing is read from or posted to the tracker (#659).
  Functions: `answer`, `open_questions`, `waits_for`, `asked_back`, `first_read`.
  Areas: ANSWER. Tests: `tests/answer.rs`, `tests/thread.rs`, `tests/no_plan.rs` (a word that is no plan, #818).
- `src/brought.rs`: the roles read without a login: `wb` brings the plan's text (by `issue_text` alone) and the questions and answers of the plan's ref into the view, and after the session writes the questions and the needs_person as commits on the ref; it posts only the review's findings, the fix's answers and the needs_person of a change with no plan on the change (#659).
  Functions: `bring_in`, `bring_in_for`, `post_questions`, `post_written`, `record_questions_of`.
  Areas: BUILD, VIEW, ANSWER. Tests: `tests/alone.rs`, `tests/view.rs`.

## The plans, the jobs and the acceptances

- `src/plan.rs`: the plans: a plan groups jobs, each taken in by an intake, a signed commit on `refs/watchbill/plans/<hash>`, named by the hash of its first commit, whose tree holds the jobs under `jobs/` (#521); `wb plan` and its acceptance; an intake, by `wb plan -b`, with the trailers `Name:` (the first commit alone), `Source:`, `Level:` and `From:` (#520); `read_at` reads a plan from its first-parent line, `plan_named` finds the plan of a name for `wb plan -b`, `resolve` turns the word a command is given into a plan's hash: its name (`named_by`, which refuses a word that could name more than one plan, WB-JOB-293), its whole hash or a prefix (#757), `word_for` gives the word a person names a plan by, which `wb plan list` (`list`) and the lines and hints of `wb status` print, `branch_word` gives the word its branch is made from, and that every pattern of the tracker or the git server is given for the plan (WB-JOB-282), once a run of `wb status`, `word_shared` refuses a plan whose word another ref's branch is made from too (WB-JOB-283), `stray_jobs` finds a blob under `jobs/` that no intake names (WB-JOB-286), `no_plan` says why `wb answer` and `wb accept` refuse a word that is no plan, naming the plan whose branch it is (#818), `no_plan_to_start` why `wb start` refuses one that has no ref, naming the plan whose job it is (#766), `old_form` refuses a plan of before #521, and `edit` edits the plan's file on its ref whatever branch is checked out, reading it once from the plan's one local branch that holds it (`file_on_branches`) where the ref has none (#797).
  `old_refs` lists the refs under `refs/watchbill/` that no command reads, a ref of 0.12.0 and a job of `wb add` before #655 under `refs/watchbill/jobs/`, each with how to take its text into a plan, or only to delete it where a plan holds its text or `wb rm` took it out; `job_by_hash` finds the job of a plan that `wb status <hash>` shows (#573, #655).
  Functions: `intake`, `resolve`, `list`, `show`, `edit`, `remove`, `accept`, `old_refs`, `job_by_hash`, `git`.
  Areas: JOB, TASK. Tests: `tests/jobs.rs`, `tests/grouped.rs`, `tests/plans.rs`, `tests/plan.rs`, `tests/no_plan.rs` (a word that is no plan, #818).
- `src/plan/take.rs`: the reading of a text that `wb plan -b` takes into a plan: its source, its level, the cap, and `--from` through the pattern `issue_text` (#520); what was left of the module of `wb add` and `wb rm`, which went with #655.
  Functions: `take`, `is_hash`, `joined`, `source_fault`.
  Areas: JOB. Tests: `tests/jobs.rs`, `tests/plans.rs`.
- `src/issue.rs`: the plan's file, `file.yml` on the plan's ref (#404), read through the loader and held to its form, and `wb accept <plan>`, a signed tag on the ref's commit.
  Functions: `read`, `on_ref`, `accepted_on_ref`, `file_and_acceptance`, `is_accepted`, `accept_as`, `planner_gate`, `ignore_line_missing`, `add_ignore_line`.
  Areas: TASK, RES. Tests: `tests/issue.rs`, `tests/accept_commit.rs`, `tests/committed.rs`, `tests/needs.rs`, `tests/alone.rs`, `tests/plan_words.rs`.
- `src/finished.rs`: the final acceptance: `wb accept <name>` accepts the work, the head of the plan's branch whatever branch is checked out (#299), and the job is done; its record is a signed commit `[finished] <plan>` on the plan's ref (#404).
  Functions: `accept`, `newest`, `names_tip`, `holding`, `path_of`.
  Areas: TASK, STATUS. Tests: `tests/finished.rs`.
- `src/signers.rs`: the project's keys in `.watchbill/signers`, their roles (`ROLES`, `unattended` among them since #650), the signing, and the checks of the signed tags and commits; while `wb status` runs, the verdict of each signature is held under its signed bytes, its signature and its lists of keys (`held_for_run`, #681).
  Functions: `load`, `load_on`, `default_branch`, `sign`, `verify`, `verify_commit`, `signing_ready`, `signer_for`, `make`.
  Areas: TASK. Tests: `tests/signed.rs`.
- `src/stamps.rs`: the stamps on the plan's ref: a stamp is a signed commit, and its push is the lock; a stamp with `started: unattended` is signed with the role `unattended`, and so are the end, the questions and the needs_person of its session (`ready_started`, `is_unattended`, `started_of`, #650); the end of a session is a commit of the same kind (#366), and a `[revert]` marker of 0.12.0 is still read. The plan's file is on the ref too, as `file.yml`: a commit `[file]` of a planner round, `[edit]` of `wb plan edit`, and `[finished]`, the record of the work's acceptance (#404). While `wb status` runs, a ledger read is held under its ref, its tip and its list of keys, and dropped at the end of the run (`HeldForRun`, #681).
  Functions: `make`, `read`, `HeldForRun`, `ready`, `ready_for_edit`, `ready_for_finished`, `write`, `push`, `record`, `round_held`, `work_base`, `header`.
  Areas: BUILD, JOB. Tests: `tests/stamped.rs`.
- `src/notes.rs`: the notes ref `refs/notes/watchbill` of a `wb` before #680, which writes none: its name. Since #657 nothing reads a note.
  Functions: `names`.
  Areas: STATUS. Tests: `tests/session.rs`, `tests/log.rs`.

## The session

- `src/command/start.rs`: `wb start`: it makes the view, runs the session, posts what it leaves, and writes the end of the session last, as a signed commit `[end] <stamp>` on the plan's ref (#366, #415); with `--unattended` it asks for no terminal (`NO_TERMINAL`, #650), runs the runner's `unattended` in the place of its `start`, refusing a runner with none (`no_unattended`, #788), and refuses at every gate a person would otherwise have held (`gates`, #651); a fixer after a review that left nothing to fix is a guard that `--ignore-no-must` passes (`no_must_guard`, from what `brought::bring_in_for` brings for the fixer, `findings::has_review_of`, #765); unattended, a gate that refuses it refuses it first, and the change's comments are not read, and past the gates the guard refuses it.
  Functions: `start`, `start_on`, `run_start`, `run_every_role`, `gates`, `planner_hint` (the next step after a planner round, #299).
  Areas: BUILD. Tests: `tests/starter.rs`, `tests/view.rs`, `tests/start_json.rs` (`wb start -n --format json` and the gates, #381, #651).
- `src/ends.rs`: how a session ended (#415): the word of the line `end:` of its end that `wb start` writes (`word`), and the word `wb log` and `wb status` read from the ref (`of_session`, `of_message`), `unknown` where a stamp has no end that counts; the lines after `end:` (#680): the commits taken back, the seconds it ran and what the proxy refused, written (`lines`) and read (`said`, `said_of`).
  Functions: `word`, `of_message`, `of_session`, `lines`, `said`, `said_of`.
  Areas: BUILD, STATUS. Tests: `tests/view.rs`, `tests/log.rs`, `tests/status.rs`.
- `src/command/handout.rs`: what a start or a prompt is handed: the issue, the stamp, the view and the runner, and the limit where the plan's branch is checked out in another worktree (`elsewhere_of`).
  Functions: `hand_out`, `stamp_of`, `view_paths`, `view_hash`, `elsewhere_of`.
  Areas: BUILD. Tests: `tests/starter.rs`, `tests/stamped.rs`.
- `src/command/prepared.rs`: the view made for a session before its stamp is posted.
  Functions: `prepare_view`, `resolve_binds`, `reach_list`.
  Areas: VIEW. Tests: `tests/view.rs`.
- `src/command/level.rs`: the level a stamp is made at.
  Functions: `stamp_level`.
  Areas: BUILD. Tests: `tests/stamped.rs`.
- `src/command/stamps.rs`: the faults of the values of a stamp.
  Functions: `stamp_fault`, `stamp_fault_in`, `one_line`.
  Areas: BUILD. Tests: `tests/stamped.rs`.
- `src/command/take_back.rs`: the take-back after a session, and the fixer's round, from what the session leaves. `take_back_of` is the take-back of a kept view that `wb start --take-back` and the bring-in of `wb clean` share (#657). `end_after` writes the end of the round of a kept view after its take-back, for both (#751); `end_round` writes the record, `brought`, or `interrupted` for a round cut off on this machine whose view is gone or holds nothing (#718).
  Functions: `run_take_back`, `take_back_of`, `fixer_round`, `fixer_vet`.
  Areas: VIEW, PUSH, ROLE. Tests: `tests/view.rs`, `tests/findings.rs`.
- `src/starter.rs`: the starter: after the checks of `wb prompt`, it reads the stamps, checks the class of the paths, works out the resources the session takes (#388), posts the stamp and starts the session.
  Functions: `run`, `run_held`, `run_capped`, `run_capped_held`, `run_said_held`, `read_stamps`, `counted`, `classed`, `session`, `resources`.
  Areas: BUILD, RES. Tests: `tests/starter.rs`, `tests/head.rs`.
- `src/interrupt.rs`: an interrupt while `wb init` asks, and the signals sent on to a session that runs, and which of them came to `wb` (`Held::seen`, #415).
  Functions: `install`, `hold`, `Held::seen`, `terminate_session`, `kill_session`.
  Areas: INIT, BUILD, VIEW. Tests: `tests/init.rs`, `tests/starter.rs`, `tests/view.rs`.
- `src/watchdog.rs`: a session that runs long is ended past `max_minutes`; there is no quiet limit (#658).
  Functions: `limits_for`, `limits_of`, `fault`, `newest_within`.
  Areas: BUILD, RULE, STATUS. Tests: `tests/watchdog.rs`.
- `src/sessions.rs`: the lines a start leaves on the machine, for each start: diagnostics, not a record.
  Functions: `state_folder`, `append_back`.
  Areas: MON. Tests: `tests/starter.rs`, `tests/view.rs`.
- `src/clean.rs`: what the sessions of this machine leave, and `wb clean` (#657): a view kept with work not taken back, a session cut off, the views of this repository (`entries_of`), what `wb clean` does with each (`act`), the bring-in of a kept view as the end of a session does it (`bring_in`, through `take_back_of` and `push::after`), the start folders of plans that are done (`start_folders`), the count of `wb status` (`left_count`), and the sessions of a plan that run, read by `wb status` with their views (`Starts::running`) and by `wb accept` without (`Starts::running_of`) (#704), and whether one is done and waits for a person to exit it (`Running::is_done`, #770); the last stamp of a plan with no end, which holds it (`open_stamp`), why `wb start` refuses while it does (`held`), its start on this machine whose session no longer runs (`stopped`, `unended`) (#718), and the work its lines say is in the plan (`Stopped::brought`, #751).
  Functions: `scan`, `find`, `cut_off`, `refusal`, `entries_of`, `act`, `run`, `left_count`.
  Areas: MON, STATUS, VIEW. Tests: `tests/clean.rs`, `tests/view.rs`, `tests/status.rs`.
- `src/hooks.rs`: a runner's hooks in a view: names each hook whose program the sandbox does not hold.
  Functions: `unheld`, `said`.
  Areas: VIEW. Tests: `tests/hooks.rs`.
- `src/reach.rs`: the network of a view: a session reaches only its runner's endpoints, through `wb` as a forwarder; the proxy counts what it refused and names the places, for the end of the session (`Proxy::finish`, #680).
  Functions: `entry`, `endpoint`, `use_forwarder`, `forward`, `Proxy::finish`.
  Areas: VIEW. Tests: `tests/reach.rs`, `tests/plain.rs`.
- `src/push.rs`: what a person runs after a session: `wb` pushes no branch and opens no change, and says the commands that would (#658).
  Functions: `after`, `login_of`, `read_description`, `say_commands`.
  Areas: PUSH. Tests: `tests/view.rs`, `tests/thread.rs`.
- `src/bounded.rs`: the one reader of a file a session can write: only plain files, read through a cap.
  Functions: `read_text`, `read_plain`, `open_plain`, `read_following`.
  Areas: BUILD. Tests: `tests/bounded.rs`.

## The view

- `src/view.rs`: the view: a session sees only the paths its plan's file lists for it, and the program keeps that limit; this file joins the parts below.
  Areas: VIEW. Tests: `tests/view.rs`, `tests/plain.rs`, `tests/view_command.rs`.
- `src/view/make.rs`: making a view: its folder, its branch and its repository, filled from the objects of the commit of the plan's branch, or of the default branch before it is there, whatever is checked out (`source_of`, #299), whether the checkout's local changes are of the view, the worktree that has a branch checked out (`checked_out_elsewhere`), and the checkout's ignore rules, read once for the view's `.git/info/exclude` and for the take-back (`ignore_files`, `checkout_exclude`, #662).
  Functions: `make`, `make_onto`, `make_whole_onto`, `source_of`, `checked_out_elsewhere`, `discard`, `remove`, `branch_of`.
- `src/view/judge.rs`: the folders of `HEAD`, and the verdict on whether a path is in the view of a role.
  Functions: `judge`, `by_folder`, `facts`.
- `src/view/paths.rs`: the paths of a view, the local changes in the checkout that a view would not carry, and those in the way of a take-back onto the branch checked out (`modified`, #299).
  Functions: `paths`, `local_changes`, `list`, `hash`, `modified`.
- `src/view/sandbox.rs`: the words of bubblewrap's command line: the layout, the binds, and the logins taken out.
  Functions: `arguments`, `arguments_in`, `arguments_out`, `without_logins`.
- `src/view/run.rs`: running the sandbox: starting bubblewrap, watching the session, and finding the last change.
  Functions: `run`, `run_watched`, `run_reaching`, `new_session`, `last_change`.
- `src/view/back.rs`: the take-back of what a session did, the work left in the view, and what is said of it, in the words of a take-back or of a bring-in (`Verb`, #657).
  Functions: `take_back`, `take_back_later`, `work_left`, `tidy`.
- `src/view/commits.rs`: the commits of the view read one by one, and those that pass put on the branch, none where the branch is checked out and a local change is in the way (#299); of the planner's view, the plan's file of the last commit taken, for the plan's ref, and nothing put on a branch (#404).
  Functions: `commits`, `uncommitted`, `subject_capped`.
- `src/view/vet.rs`: the checks of what a commit of the view changes: its paths, names, modes and the lists of the plan.
  Functions: `changes_of`, `not_allowed`, `not_standard`, `covered`, `refused_by_git`.
- `src/view/git.rs`: git run on the repositories of a view, with deadlines and bounds on its time and its output.
  Functions: `git`, `run_git`, `bounded`, `deadline`.
- `src/view/shared.rs`: the small helpers of the view: names, small files, the view's `HEAD`, git on its objects.
  Functions: `is_object`, `small_file`, `head_of`, `short`.

## Where things stand

- `src/status.rs`: `wb status`: the jobs in the flow, as `git status` lists files, with its short and porcelain forms. The default branch and the keys are read once a run (`signers::default_branch`, `signers::load_on`) and handed to the read of each plan (#565). While it runs, each plan's ref is walked once for each tip and list of keys, and each signature checked once, and nothing of it is kept after the run (`stamps::HeldForRun`, #681). Which branches are done is worked out for all of them together, in a few git processes however many there are (`in_flow`: `bases_of`, `squashed`, `patch_ids`, #681). Where no branch of a plan whose work is accepted is left, as where the git server deletes it on merge, the squash of the accepted work is looked for on the default branch in three git processes more (`squash_of`, #701). The list asks the tracker and the git server once a run with `issues_comments` and `changes_of_branches` where `watchbill.yml` has them, and runs the per-plan patterns side by side, four at a time, where it has not (`ask_each`, `side_by_side_each`, #569). It reads each plan of the repository while they answer (`read_local`, then `complete`), and the JSON, short and porcelain forms write each plan's line as soon as it and every plan before it are read; the long form is written once all are read (`Stream`, #570). A name that is no plan here is a job's hash, shown with the plan that holds it, or no plan (`is_plan_here`, `not_a_plan`, #573); `wb status <plan>` says the plan's branch and its head, whatever branch is checked out (#299); the standard error of a pattern it runs is read, and its first line said once after `wb`'s own where the pattern fails (`Said`, #573). A needs_person with no question open is a person's move, but the planner's over a file that is not to be accepted, which is its next round (#557, #722); the command to go on once a person has acted names the role the order of the roles gives, with the round `wb start` gives it (`rounds_to_start`, by `Stamps::round_of`, which `wb start` takes the round and the fixer's refusal from; `wb start` does not check the order), never the next round of the role that asked (#639); where an agent moves, the line names its round as the JSON form names the role (#722); for one plan it states the questions answered and the findings open of the newest review, read from `change_comment_bodies` (`findings_open`, #639); a review whose comment of its round is found and leaves no finding of the level `must` or `open` makes the next step the person's merge, not the fixer, and the list reads the findings for such a plan alone (`review_clean`, #765). That read is serial: it needs the plan's change, which the answer of `change_of_branch` or `changes_of_branches` gives, so it runs in `complete` on the main thread, one plan after another, and not with the per-plan patterns of `ask_each`. The line of a plan shows its name before its 12 hex digits (`number_of`), and a command a line or a hint names takes the plan by its name where it names the plan alone (`Found.word`, `plan::word_for`, #757); the names are read once a run (`plan::held_for_run`). It reads the facts of a plan (`Found`) and prints what they come to, which `src/status/situation.rs` decides; the two are kept together as `Plan` (#843).
  Functions: `status`, `rule_rows`, `inspect`, `stage_words`, `in_flow`, `ask_each`, `read_local`, `complete`, `is_plan_here`, `not_a_plan`, `waits_of`, `waits_for_a_person` (what ends a wait for a person, and the refusal of `wb start` that goes by it, #796, #799).
  Areas: STATUS. Tests: `tests/status.rs`, `tests/person.rs`, `tests/person_wait.rs`, `tests/situation.rs` (the rules of the situation and their rows, #843).
- `src/status/situation.rs`: the situation of a plan (#843): whose move it is, why, whom it waits for, what is next, its heading and its hint, decided from the facts of `wb status` by one ordered table of rules, each with the row it implements; the first that holds decides. Every form of `wb status` reads it.
  Functions: `of`, `RULES`, `rows`, `next_role` (the order of the roles), `is_review_to_fix`.
  Areas: STATUS. Tests: `tests/situation.rs`, `tests/status.rs`, `tests/person.rs`, `tests/person_wait.rs`.
- `src/status/json_form.rs`: `wb status --format json`: the lines of format 1, from the same facts and the same situation of each plan as the long form.
  Functions: `repository_line`, `plan_line`, `tail`, `repository`, `plan_of`, `waits_for`, `watch`, `round_line`.
  Areas: STATUS. Tests: `tests/status.rs`, `tests/jobs.rs`.
- `src/json.rs`: the writer of JSON lines, which every JSON form uses: a value and its one line, with every string escaped.
  Functions: `Value::line`.
  Areas: STATUS. Tests: `tests/status.rs`.
- `src/log.rs`: `wb log <plan>`: the history of an issue in the flow, from the plan's ref and git alone, with how each session ended, how long it ran and the commits taken back, from the record of its end alone (#415, #680).
  Functions: `run`.
  Areas: STATUS. Tests: `tests/log.rs`.
- `src/session_status.rs`: `wb status --session <hash>`: what one session was given, how it ended and what came back, from its signed end (#680).
  Functions: `run`, `sessions`, `named_by_end`.
  Areas: STATUS. Tests: `tests/session.rs`.

## The tests

Each test file, with the areas its tests cover.
The tests that hold the repository's own files are in `tests/layout.rs` (this map, the README, the parts of the manual in `docs/` and the links of every Markdown file), `tests/architecture.rs` (the model of the architecture in `docs/architecture/`: it names every file of `src/` once, and its relationships, commands, JSON forms, adapter operations and crates are those of the code: WB-CMD-107, 109, 111 to 114, and 121: the relationships between repositories), `tests/package.rs`, `tests/release.rs`, `tests/ci.rs` (the jobs of the workflows that run the tests of `wb`, the build of the RPM: `%check` of `packaging/watchbill.spec` and `packaging/rpm.sh`, and the check at the head in `docs/working.md`), `tests/completion.rs`, `tests/manpages.rs` and `tests/roles.rs`.

| File | Areas |
|---|---|
| `tests/accept_commit.rs` | TASK |
| `tests/alone.rs` | PROMPT, TASK |
| `tests/answer.rs` | ANSWER |
| `tests/bounded.rs` | BUILD |
| `tests/check.rs` | CHECK, CMD |
| `tests/ci.rs` | PKG |
| `tests/clean.rs` | VIEW, CMD |
| `tests/cli.rs` | INIT, PKG |
| `tests/committed.rs` | TASK, PROMPT |
| `tests/compare.rs` | REV |
| `tests/completion.rs` | CMD, PKG |
| `tests/confidentiality.rs` | CONF, RES |
| `tests/detect.rs` | INIT |
| `tests/doctor.rs` | CMD, VIEW |
| `tests/findings.rs` | ROLE |
| `tests/finished.rs` | TASK, STATUS |
| `tests/golden.rs` | STATUS |
| `tests/grouped.rs` | JOB, TASK, BUILD, STATUS |
| `tests/head.rs` | BUILD, PROMPT |
| `tests/hooks.rs` | VIEW |
| `tests/init.rs` | INIT, ANSWER, PUSH |
| `tests/issue_prompt.rs` | PROMPT, TASK |
| `tests/issue.rs` | TASK, RES |
| `tests/jobs.rs` | JOB, STATUS |
| `tests/layout.rs` | CMD, PUSH, REVERT |
| `tests/log.rs` | STATUS |
| `tests/manifest.rs` | REV |
| `tests/manpages.rs` | CMD, PKG |
| `tests/needs.rs` | TASK |
| `tests/no_plan.rs` | ANSWER, TASK |
| `tests/options.rs` | INIT |
| `tests/origin.rs` | PROMPT, CMD |
| `tests/package.rs` | PKG |
| `tests/person.rs` | STATUS |
| `tests/person_wait.rs` | BUILD, STATUS |
| `tests/pin.rs` | PIN |
| `tests/plain.rs` | VIEW |
| `tests/plan.rs` | JOB, STATUS, VIEW |
| `tests/plans.rs` | JOB, TASK |
| `tests/plan_words.rs` | TASK, PROMPT, CONF, UPGRADE |
| `tests/prompt_command.rs` | PROMPT |
| `tests/prompt.rs` | PROMPT, CONF |
| `tests/purpose.rs` | ROLE |
| `tests/reach.rs` | VIEW |
| `tests/refusals.rs` | CMD |
| `tests/release.rs` | PKG |
| `tests/renamed.rs` | ROLE |
| `tests/render.rs` | INIT |
| `tests/revert.rs` | REVERT, BUILD |
| `tests/roles_ref.rs` | PROMPT |
| `tests/roles.rs` | ROLE |
| `tests/rules.rs` | RULE |
| `tests/session.rs` | STATUS |
| `tests/short_flags.rs` | CMD |
| `tests/signed.rs` | TASK |
| `tests/situation.rs` | CMD |
| `tests/stamped.rs` | BUILD, JOB |
| `tests/start_json.rs` | BUILD |
| `tests/starter.rs` | BUILD, MON, RES |
| `tests/status.rs` | STATUS |
| `tests/thread.rs` | ANSWER, STATUS |
| `tests/upgrade.rs` | UPGRADE, ROLE, RULE |
| `tests/view_command.rs` | VIEW, PROMPT |
| `tests/view.rs` | VIEW, BUILD, PUSH, STATUS, ANSWER, ROLE, REVERT, CMD |
| `tests/watchdog.rs` | BUILD, RULE, STATUS, MON |
| `tests/yamlfile.rs` | RULE |

`tests/view.rs` is the largest file by far: search it by the ID of a row, not by reading it.

- `tests/common/`: the helpers the test files share: repositories, keys and `wb` run as a process; `file_on_ref` writes a plan's file on its ref as `wb` does, and `issues_ready` accepts it there (#404); `issue_ref` makes a ref with nothing of a session on it, as `wb start` needs a plan's ref (#766); `stand_in` starts a stand-in for a running `wb` as a `Running`, which ends the process when it is dropped, also where the test panics (#415); `plan_named` and its kin write a plan as `wb plan -b` does and give its hash, and `plan_hash_of` finds the hash of a plan by the `Name:` of its first commit (#521).
- `tests/golden/`: the example files of the JSON forms, one folder for each command; the extension reads them (#387).
- `tests/golden-proposed/`: example files of the JSON forms that 0.14.0 adds, proposed at its fitting out (#630); no test writes them yet, and the extension does not read them. Each moves to `tests/golden/` when the piece that builds it has a test that writes it: `tests/golden-proposed/status/a_new_test_passes_after_the_tester.json`, `tests/golden-proposed/status/a_test_fails_after_the_coder.json`, `tests/golden-proposed/status/held.json`, `tests/golden-proposed/status/released.json`, `tests/golden-proposed/status/resource_free.json`, `tests/golden-proposed/status/resource_held.json`, `tests/golden-proposed/status/tests_not_run.json`, `tests/golden-proposed/status/tests_red_after_the_tester.json`, `tests/golden-proposed/status/tool_not_signed_in.json`, `tests/golden-proposed/status/waiting_for_input.json`. The fitting out of group E (#720) proposes the form of `wb start -n --format json` (#381), `"kind":"start"`, format 1 of a new form: `blocked.json`, `whole_plan.json` and `would_start.json` have moved to `tests/golden/start/`, held by the tests of WB-BUILD-423 in `tests/start_json.rs` (#381), and so has `unattended_gates.json`, held by the test of WB-BUILD-423 that #651 adds there. The fitting out of 0.15.0 (#805), group A, proposed `waits_for_a_person.json` (#796): the refusal of `wb start` while its plan waits for a person, under `blocked`, with the check `waits` (the owner, 2026-12-14), which has moved from `tests/golden-proposed/start/` to `tests/golden/start/`, held by `test_WB_BUILD_462_the_json_form_of_the_wait_is_the_file_waits_for_a_person` in `tests/person_wait.rs`. Group B proposed `named.json` (#773, the field `name`, moved to the fix release 0.14.1 by the owner on 2026-12-14), which has moved to `tests/golden/status/named.json`, held by `test_WB_STATUS_489_a_named_plan_is_the_file_named` in `tests/status.rs`; it proposes `tests/golden-proposed/status/launcher.json` (#794, `launcher` and `queue` on the repository's line) and `tests/golden-proposed/start/through_the_launcher.json` (#794, the refusal outside the host's launcher, under `blocked`), and proposed `session_done_waiting.json` (#770, `done` of a session that runs), which has moved to `tests/golden/status/session_done_waiting.json`, held by `test_WB_STATUS_500_a_session_done_and_waiting_is_the_file_session_done_waiting` in `tests/status.rs`; each shape as the owner decided on 2026-12-14, in format 1. The fitting out of the second sprint of 0.15.0 (#857) proposes `tests/golden-proposed/status/base_behind.json` (#821, the field `base` of a plan's line), `tests/golden-proposed/start/main_parted_from_origin.json` (#820, the check `base`), `tests/golden-proposed/start/a_round_dropped_from_the_branch.json` (#826, the check `dropped`) and `tests/golden-proposed/start/waits_for_a_person.json` and `tests/golden-proposed/start/blocked.json` (#823, the files of those names in `tests/golden/start/` with the step on a line of its own in `words`, which take their place when #823 is built); each as the owner decided on 2026-12-16, in format 1.
- `tests/fixtures/`: a small revision and its manifest, for `tests/manifest.rs`.
- `tests/machine/organisation.yml`: the organisation's file that a machine running the suite carries at `/etc/watchbill/organisation.yml` (#545); CI and the containers install it (docs/working.md).
