# Taking a step back

What `wb revert` posts, and how `wb` reads the marker. Nothing at the tracker is deleted.

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-REVERT-1 | `wb revert <issue> <role>` shall write one marker whose first line is `[revert] <role> round <n>`, for the last round of that role, or the round of `--round`: since #236 a commit on the job's ref, signed and pushed as a stamp is (WB-BUILD-45, WB-BUILD-50 to WB-BUILD-53), and its copy posted through `issue_comment` where the pattern is there; for a change with no issue, the comment posted through `change_comment`. Issue: #142, #236. | T | Implemented |
| WB-REVERT-2 | A `[stamp]`, `[question]` or `[answer]` from the reverted stamp up to the marker shall not count for the round that `wb start <role>` and `wb prompt` work out, nor for `wb status`. Issue: #142. | T | Implemented |
| WB-REVERT-3 | `wb revert` shall leave the branch, the issue's file, its acceptance and the change as they are, and say on standard error that taking commits back is git's. Issue: #142. | T | Implemented |
| WB-REVERT-4 | `wb revert <issue> planner` shall be refused with 1, saying that the issue's file and its acceptance are taken back with git. Issue: #142. | T | Implemented |
| WB-REVERT-5 | `wb revert` shall refuse with 1 a role that has no stamp on the issue that still counts. Issue: #142. | T | Implemented |
| WB-REVERT-6 | A `[revert]` line shall count only as the first line of a comment. Issue: #142. | T | Implemented |
| WB-REVERT-7 | `wb revert --change <n> <role>` shall post the marker on the change through `change_comment`. Issue: #142. | T | Implemented |
| WB-REVERT-8 | `wb revert` shall say on standard error what it will post, and through which pattern, before it posts. Issue: #142. | T | Implemented |
| WB-REVERT-9 | `wb revert` shall end with 2 for a role the revision does not have. Issue: #142. | T | Implemented |
| WB-REVERT-10 | `wb revert` shall be refused with 1, posting nothing and saying that a later planner took the issue back, when a `[stamp] planner` stands after the stamp to be reverted. Issue: #142. | T | Implemented |
| WB-REVERT-11 | `wb revert` shall end with 2 for a `--change` that is not a plain name. Issue: #142. | T | Implemented |
| WB-REVERT-12 | A `[revert]` line for the planner shall count for nothing. Issue: #142. | T | Implemented |
| WB-REVERT-13 | `wb status <issue>` shall mark, in what it was worked out from, each line that a `[revert]` marker took back. Issue: #142. | T | Implemented |
| WB-REVERT-14 | `wb checkout <plan> <session>` shall write a signed `[checkout]` commit on the plan's ref, push it, and move no branch. Issue: #366. | T | Draft |
| WB-REVERT-15 | After a checkout, the sessions after that point shall not count for `wb status`, `wb start` and `wb prompt`. Issue: #366. | T | Draft |
| WB-REVERT-16 | A session's take-back shall write a signed record of the branch head it left, or of the head it found where it committed nothing. Issue: #366. | T | Draft |
| WB-REVERT-17 | The first `wb start` after a checkout shall make `plan-<plan>-2` from the recorded head, push it without force, and leave `plan-<plan>` as it was. Issue: #366. | T | Draft |
| WB-REVERT-18 | `wb checkout` of a session on the old line shall make `plan-<plan>` current again. Issue: #366. | T | Draft |
| WB-REVERT-19 | A line made from before the acceptance shall not be accepted. Issue: #366. | T | Draft |
| WB-REVERT-20 | `wb checkout` shall find a session by a prefix of 7 hex digits or more. Issue: #366. | T | Draft |
| WB-REVERT-21 | A prefix that two sessions share shall end with 1 and list them. Issue: #366. | T | Draft |
| WB-REVERT-22 | `wb checkout` of a plan whose work is accepted shall end with 1. Issue: #366. | T | Draft |
| WB-REVERT-23 | `wb checkout` of a session not on the ref, or with no recorded end, shall end with 1. Issue: #366. | T | Draft |
| WB-REVERT-24 | `wb checkout --change <n> <session>` shall write the marker and make no branch. Issue: #366. | T | Draft |
| WB-REVERT-25 | `wb revert` shall end with 2 and name `wb checkout`. Issue: #366. | T | Draft |
