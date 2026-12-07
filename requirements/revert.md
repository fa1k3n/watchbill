# Taking a step back

What `wb checkout` writes, how `wb` reads it, and the `[revert]` markers of `wb revert` until 0.13.0, which a plan's ref still holds and `wb` still reads (#366). Nothing is deleted. The area keeps the name REVERT, as an ID is never used again.

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-REVERT-1 | `wb revert <plan> <role>` shall write one marker whose first line is `[revert] <role> round <n>`, for the last round of that role, or the round of `--round`: since #236 a commit on the plan's ref, signed and pushed as a stamp is (WB-BUILD-45, WB-BUILD-50 to WB-BUILD-53), and its copy posted through `issue_comment` where the pattern is there; for a change with no plan, the comment posted through `change_comment`. `wb revert` is no longer known since #366. Replaced by WB-REVERT-14. Issue: #142, #236, #366. | T | Deprecated |
| WB-REVERT-2 | A `[stamp]`, `[question]` or `[answer]` from the reverted stamp up to the marker shall not count for the round that `wb start <role>` and `wb prompt` work out, nor for `wb status`. Issue: #142. | T | Implemented |
| WB-REVERT-3 | `wb revert` shall leave the branch, the plan's file, its acceptance and the change as they are, and say on standard error that taking commits back is git's. `wb revert` is no longer known since #366. Replaced by WB-REVERT-14. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-4 | `wb revert <plan> planner` shall be refused with 1, saying that the plan's file and its acceptance are taken back with git. `wb revert` is no longer known since #366. Replaced by WB-REVERT-14: the session of a planner is checked out as any other. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-5 | `wb revert` shall refuse with 1 a role that has no stamp on the plan that still counts. `wb revert` is no longer known since #366. Replaced by WB-REVERT-23. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-6 | A `[revert]` line shall count only as the first line of a comment. Issue: #142. | T | Implemented |
| WB-REVERT-7 | `wb revert --change <n> <role>` shall post the marker on the change through `change_comment`. `wb revert` is no longer known since #366. Replaced by WB-REVERT-24. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-8 | `wb revert` shall say on standard error what it will post, and through which pattern, before it posts. `wb revert` is no longer known since #366. Replaced by WB-REVERT-14. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-9 | `wb revert` shall end with 2 for a role the revision does not have. `wb revert` is no longer known since #366. Replaced by WB-CMD-100. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-10 | `wb revert` shall be refused with 1, posting nothing and saying that a later planner took the plan back, when a `[stamp] planner` stands after the stamp to be reverted. `wb revert` is no longer known since #366. Replaced by WB-REVERT-15: a later planner round is taken back too. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-11 | `wb revert` shall end with 2 for a `--change` that is not a plain name. `wb revert` is no longer known since #366. Replaced by WB-CMD-100. Issue: #142, #366. | T | Deprecated |
| WB-REVERT-12 | A `[revert]` line for the planner shall count for nothing. Issue: #142. | T | Implemented |
| WB-REVERT-13 | `wb status <plan>` shall mark, in what it was worked out from, each line that a `[revert]` marker took back. Issue: #142. | T | Implemented |
| WB-REVERT-14 | `wb checkout <plan> <session>` shall write a signed `[checkout]` commit on the plan's ref, push it, and move no branch. Issue: #366. | T | Implemented |
| WB-REVERT-15 | After a checkout, the sessions after that point shall not count for `wb status`, `wb start` and `wb prompt`. Issue: #366. | T | Implemented |
| WB-REVERT-16 | A session's take-back shall write a signed record of the branch head it left, or of the head it found where it committed nothing. Issue: #366. | T | Implemented |
| WB-REVERT-17 | The first `wb start` after a checkout shall make `plan-<plan>-2` from the recorded head, push it without force, and leave `plan-<plan>` as it was. Issue: #366. | T | Implemented |
| WB-REVERT-18 | `wb checkout` of a session on the old line shall make `plan-<plan>` current again. Issue: #366. | T | Implemented |
| WB-REVERT-19 | A line made from before the acceptance shall not be accepted. Issue: #366. | T | Implemented |
| WB-REVERT-20 | `wb checkout` shall find a session by a prefix of 7 hex digits or more. Issue: #366. | T | Implemented |
| WB-REVERT-21 | A prefix that two sessions share shall end with 1 and list them. Issue: #366. | T | Implemented |
| WB-REVERT-22 | `wb checkout` of a plan whose work is accepted shall end with 1. Issue: #366. | T | Implemented |
| WB-REVERT-23 | `wb checkout` of a session not on the ref, or with no recorded end, shall end with 1. Issue: #366. | T | Implemented |
| WB-REVERT-24 | `wb checkout --change <n> <session>` shall write the marker and make no branch. Issue: #366. | T | Implemented |
| WB-REVERT-25 | `wb revert` shall end with 2 and name `wb checkout`. Issue: #366. | T | Implemented |
| WB-REVERT-191 | The README shall say that a person reads what was done on a plan with `git log refs/watchbill/plans/<plan>`, and the README and `docs/words.md` shall name no `wb checkout` and have no word `checkout` of `wb`. Issue: #658. | T | Draft |
