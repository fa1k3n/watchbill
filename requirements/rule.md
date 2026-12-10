# The rule table and the model table

The two tables of the first revision and the one loader that reads YAML. What a revision is: [docs/revision.md](../docs/revision.md).

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-RULE-1 | The rule table `revision/rules.yml` shall have a row for each of the roles tester, build, review, fix and officer. Replaced by WB-RULE-39. Issue: #5. | T | Deprecated |
| WB-RULE-2 | A role's row shall give the step it performs and what it produces, what it may read, what it may do, the roles the same team member may not also hold on one change, and its prompt file or `none`. Issue: #5. | T | Implemented |
| WB-RULE-3 | The rule table shall give the greatest number of review rounds, and the first table shall give two. Issue: #5. | T | Implemented |
| WB-RULE-4 | The rule table shall list what always goes to a person. Issue: #5. | T | Implemented |
| WB-RULE-5 | The rule table shall say that a change that touches classed code needs a person as its verifier. Issue: #5. | T | Implemented |
| WB-RULE-6 | The officer's row shall say that the officer holds no other role on an issue it has handed out and never merges. Issue: #5. | T | Implemented |
| WB-RULE-7 | The rule table shall name the queues the officer may take an unassigned issue from, and the first table shall name none. Issue: #5. | T | Implemented |
| WB-RULE-8 | The model table `revision/models.yml` shall give one model ID and one effort for each role that has a prompt, and for no other role. Replaced by WB-RULE-40. Issue: #5. | T | Deprecated |
| WB-RULE-9 | The first model table shall give `claude-sonnet-5-5` at medium effort for tester, coder and fixer, and `claude-opus-5-5` at high effort for reviewer. Issue: #5. | T | Verified |
| WB-RULE-10 | A rule table in which one role excludes another and the other does not exclude the first shall be refused. Issue: #5. | T | Implemented |
| WB-RULE-11 | A role's row that lacks one of its fields shall be refused, and the message shall name the role and the field. Issue: #5. | T | Implemented |
| WB-RULE-12 | A key that is not known shall be refused at any depth, and the message shall name where it stands. Issue: #5. | T | Implemented |
| WB-RULE-13 | A number of review rounds that is not a whole number of at least 1 shall be refused. Issue: #5. | T | Implemented |
| WB-RULE-14 | A model ID that is not exact, such as `latest` or a name without a version, shall be refused. Issue: #5. | T | Implemented |
| WB-RULE-15 | A file that is not YAML shall be refused with the file named and without a stack trace. Issue: #5. | T | Implemented |
| WB-RULE-16 | A key written twice in a YAML file shall be refused. Issue: #5. | T | Implemented |
| WB-RULE-17 | A value that YAML reads as another type than its field asks for shall be refused, and the message shall say to put it in quotes. Issue: #5. | T | Implemented |
| WB-RULE-18 | Every YAML file shall be read with the safe loader of the library, through one loader in `wb`. Issue: #5. | I | Implemented |
| WB-RULE-19 | The package shall name the YAML library as what it needs, so that `dnf` installs it with `wb`. Issue: #5. | D | Implemented |
| WB-RULE-20 | An effort that is not one of low, medium, high, xhigh and max shall be refused, and the message shall name the role. Issue: #5. | T | Implemented |
| WB-RULE-21 | A table that is not there or cannot be read shall be refused with the file named and without a stack trace. Issue: #5. | T | Implemented |
| WB-RULE-22 | A role named in a role's list of roles it may not also hold that is not one of the five, or is the role itself, shall be refused. Replaced by WB-RULE-41. Issue: #5. | T | Deprecated |
| WB-RULE-23 | Nothing in `wb` but `rules.py` shall name the two tables. Replaced by WB-RULE-29. Issue: #5. | T | Deprecated |
| WB-RULE-24 | A role's prompt that is not `none` or a relative path that ends in `.md` and has no `..` part shall be refused, and the message shall name the role. Issue: #5. | T | Implemented |
| WB-RULE-25 | A name written twice in the list of what always goes to a person shall be refused. Issue: #5. | T | Implemented |
| WB-RULE-26 | A merge key (`<<`) in a YAML file shall be refused, and the message shall name the file and the line. Issue: #5. | T | Implemented |
| WB-RULE-27 | A rule table whose list of what always goes to a person lacks `merge` shall be refused. Issue: #5. | T | Implemented |
| WB-RULE-28 | A role named twice in a role's list of roles it may not also hold shall be refused. Issue: #5. | T | Implemented |
| WB-RULE-29 | Nothing in `wb` but `src/rules.rs` shall name the two tables. Issue: #23. | T | Implemented |
| WB-RULE-30 | An anchor or an alias in a YAML file shall be refused, with the line. Issue: #23. | T | Implemented |
| WB-RULE-31 | The rule table shall give how many times a session is asked for a last message that has the fields its role names, and the first table shall give two. Issue: #45. | T | Implemented |
| WB-RULE-32 | The first rule table shall send to a person a last message that still lacks its fields after the last ask. Issue: #45. | T | Implemented |
| WB-RULE-33 | A number of asks for the last message that is not a whole number of at least 1 shall be refused, and the message shall name the field. Issue: #45. | T | Implemented |
| WB-RULE-34 | The rule table shall name, in order, the roles that a requirement a person adds to a change under review goes to on the same change, and the first table shall name tester, then coder. Issue: #49. | T | Implemented |
| WB-RULE-35 | A role in the list for an added requirement that is not a role with a prompt, or that is written twice, and a list with no role, shall be refused, and the message shall name the field. Issue: #49. | T | Implemented |
| WB-RULE-36 | The first rule table shall send to a person a requirement added to a change. Issue: #49. | T | Implemented |
| WB-RULE-37 | The first rule table shall send to a person the check of a fix made after the last round. Issue: #49. | T | Implemented |
| WB-RULE-38 | Where an issue or a project names another model or effort than the model table, the table shall win: an issue may ask for a stronger model or a higher effort, never less, and what ran is recorded by the stamp of #31. `docs/revision.md`, point 5, and the model table shall say so. Issue: #51. | I | Implemented |
| WB-RULE-39 | The rule table `revision/rules.yml` shall have a row for each of the roles planner, tester, coder, reviewer, fixer and officer, and for no other role. Issue: #75. | T | Implemented |
| WB-RULE-40 | The model table `revision/models.yml` shall give one model ID and one effort under `models` for each role that has a prompt but the planner, and for no other role. Issue: #75. | T | Implemented |
| WB-RULE-41 | A role named in a role's list of roles it may not also hold that is not one of the six, or is the role itself, shall be refused. Issue: #75. | T | Implemented |
| WB-RULE-42 | The planner's row of the rule table shall say that the planner comes before the tester. Issue: #75. | T | Implemented |
| WB-RULE-43 | The planner's row of the rule table shall say that no other role of a plan is started until a person has accepted the plan's file. Issue: #75. | T | Implemented |
| WB-RULE-44 | The rule table shall say that the planner may not also hold any other role, and that no other role may also hold the planner. Issue: #75. | T | Implemented |
| WB-RULE-45 | The model table shall have the key `local_models`, the place for the models of local runners, and the first table that has it shall leave it empty. Issue: #75. | T | Implemented |
| WB-RULE-46 | A model table with anything under `local_models` shall be refused, and the message shall name the field. Issue: #75. | T | Implemented |
| WB-RULE-47 | The planner's row of the rule table shall allow it to post its questions on the issue, one comment each, and nothing else, and shall say that it reads the issue with its comments. Replaced by WB-RULE-50. Issue: #95, #145. | T | Deprecated |
| WB-RULE-48 | The rows of the planner, the tester, the build and the fix in the rule table shall each allow it to push to the branch of the plan, and the rows of the review and the officer shall allow no push. Replaced by WB-RULE-51 and WB-RULE-52. Issue: #98, #145. | T | Deprecated |
| WB-RULE-49 | The rows of the tester, the build, the review and the fix in the rule table shall allow each to post its questions on the issue, one comment each, and shall say that each reads the issue with its comments. Replaced by WB-RULE-53. Issue: #113, #145. | T | Deprecated |
| WB-RULE-50 | The planner's row of the rule table shall allow it to post its questions on the issue, in one comment per session, and nothing else, and shall say that it reads the issue with its comments. Issue: #145. | T | Implemented |
| WB-RULE-51 | The planner's row of the rule table shall allow it to push to the branch of the plan, and the rows of the tester, the build, the review, the fix and the officer shall allow no push. Replaced by WB-RULE-54. Issue: #145. | T | Deprecated |
| WB-RULE-52 | No row of the rule table shall allow a role to open the change. Issue: #145. | T | Implemented |
| WB-RULE-53 | The rows of the tester, the build, the review and the fix in the rule table shall allow each to post its questions on the issue, in one comment per session, and shall say that each reads the issue with its comments. Issue: #145. | T | Implemented |
| WB-RULE-54 | No role's row of the rule table shall allow a push: the planner's no more than the others', as every session that `wb start` starts runs in a view with no remote, and the push is the program's or a person's. Replaces WB-RULE-51. Issue: #202, #151. | T | Implemented |
| WB-RULE-55 | Each role's row of the rule table, the planner's too, shall give the limits of a session: `quiet_minutes: 30` and `max_minutes: 240`. Removed by #658 (the owner, 2026-12-07): there is no quiet limit; replaced by WB-RULE-222. Issue: #267. | T | Deprecated |
| WB-RULE-56 | The reader of the rule table shall refuse a `quiet_minutes` or a `max_minutes` of a row that is not a whole number of at least 1, and a `quiet_minutes` longer than the row's `max_minutes`, naming the place. Removed by #658 (the owner, 2026-12-07): there is no quiet limit; replaced by WB-RULE-223 and WB-RULE-226. Issue: #267. | T | Deprecated |
| WB-RULE-57 | A row of the rule table that gives no `quiet_minutes` or no `max_minutes` shall have 30 and 240. Removed by #658 (the owner, 2026-12-07): there is no quiet limit; replaced by WB-RULE-227. Issue: #267. | T | Deprecated |
| WB-RULE-58 | `watchbill.yml` may set a lower `quiet_minutes` or `max_minutes` for a role under `session_limits.<role>`; `wb check` shall end with 1 for one higher than the rule table's, a role or a key that is not known, or a value that is not a whole number of at least 1, naming the key. Removed by #658 (the owner, 2026-12-07): there is no quiet limit; replaced by WB-RULE-224. Issue: #267. | T | Deprecated |
| WB-RULE-59 | `wb start <role>` shall take the limits of `session_limits` of `watchbill.yml` where they are given and the rule table's elsewhere, and end with 1 (`limit:`) before anything is posted, naming the key, where `session_limits` holds what `wb check` refuses. Issue: #267. Replaced by WB-RULE-229 (#658): its test set `quiet_minutes`, which #658 cuts. | T | Deprecated |
| WB-RULE-60 | Point 3 of `docs/revision.md` shall say that the rule table gives each role `quiet_minutes` and `max_minutes`, and that `watchbill.yml` may set them lower, never higher. Removed by #658 (the owner, 2026-12-07): there is no quiet limit; replaced by WB-RULE-225. Issue: #267. | T | Deprecated |
| WB-RULE-61 | The rule table shall have a row for the officer, with the limits of its session. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-RULE-221 | A role's text in the rule table shall be taken to name a merge where `merg` stands, in any case, at the start of a word, a word's characters being the ASCII letters, the digits and `_` alone: so `merge`, `Merges`, `MERGED` and `merging` are refused, and `emergency`, `x2merge` and `_merge` are not, nor is any character outside ASCII taken as part of a word. Issue: #653. | T | Implemented |
| WB-RULE-222 | Each role's row of the rule table, the planner's too, shall give `max_minutes: 240`, and no row shall give `quiet_minutes`. Issue: #658. | T | Implemented |
| WB-RULE-223 | The reader of the rule table shall refuse a row that holds `quiet_minutes`, as a key it does not know, naming the place. Issue: #658. | T | Implemented |
| WB-RULE-224 | `watchbill.yml` may set a lower `max_minutes` for a role under `session_limits.<role>`; `wb check` shall end with 1 for one higher than the rule table's, a role or a key that is not known (`quiet_minutes` among them), or a value that is not a whole number of at least 1, naming the key, and `wb start` shall refuse the same as WB-RULE-59 says. Issue: #658. | T | Implemented |
| WB-RULE-225 | Point 3 of `docs/revision.md` shall say that the rule table gives each role `max_minutes`, and that `watchbill.yml` may set it lower, never higher, and shall not name `quiet_minutes`. Issue: #658. | T | Implemented |
| WB-RULE-226 | The reader of the rule table shall refuse a `max_minutes` of a row that is not a whole number of at least 1, naming the place. Issue: #658. | T | Implemented |
| WB-RULE-227 | A row of the rule table that gives no `max_minutes` shall have 240. Issue: #658. | T | Implemented |
| WB-RULE-228 | `wb upgrade` shall take `quiet_minutes` out of each role under `session_limits` of `watchbill.yml`, the role's line too where it held nothing else, and `session_limits` where it then holds no role, saying `unset .watchbill/watchbill.yml: session_limits.<role>.quiet_minutes` for each, by the role's new name, before it writes, and with `--dry-run`; where the key is not on a line of its own, it shall end with 1 before it writes anything, saying to take it out by hand. Issue: #658. | T | Implemented |
| WB-RULE-229 | `wb start <role>` shall take the limits of `session_limits` of `watchbill.yml` where they are given and the rule table's elsewhere, and end with 1 (`limit:`) before anything is posted, naming the key, where `session_limits` holds what `wb check` refuses. Replaces WB-RULE-59. Issue: #267, #658. | T | Implemented |
| WB-RULE-231 | `docs/rules-held.md` shall hold a line for each key of the rule table and for each entry of its `always_to_a_person`, each named in backticks of its own, saying where it is held for a start with no person present. From: WB-STORY-135. Issue: #651. | I | Implemented |
| WB-RULE-232 | A test shall fail where a key of `.watchbill/revision/rules.yml`, or an entry of its `always_to_a_person`, has no line in `docs/rules-held.md`, naming the key. From: WB-STORY-135. Issue: #651. | T | Implemented |
