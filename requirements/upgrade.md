# Upgrading the pin

What `wb upgrade` writes to pin a repository to the installed revision.

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-UPGRADE-1 | `wb upgrade` shall make `.watchbill/revision/` hold exactly the files of the installed revision, and `.watchbill/revision.sha256` its manifest. Issue: #174. | T | Verified |
| WB-UPGRADE-2 | `wb upgrade` shall set the lines `watchbill:` and `revision:` of `watchbill.yml` to the installed version and hash. Issue: #174. | T | Verified |
| WB-UPGRADE-3 | `wb upgrade` shall add each pattern that the installed `wb init` would write for the repository and that `watchbill.yml` does not have. Issue: #174. | T | Implemented |
| WB-UPGRADE-4 | `wb upgrade` shall leave every other line of `watchbill.yml` as it is. Issue: #174. | T | Implemented |
| WB-UPGRADE-5 | `wb upgrade` shall say each file it adds, changes or removes, and each line it sets or adds, before it writes. Issue: #174. | T | Verified |
| WB-UPGRADE-6 | `wb upgrade --dry-run` shall say what it would write, and write nothing. Issue: #174. | T | Verified |
| WB-UPGRADE-7 | `wb upgrade` shall end with 0 and write nothing when the repository is at the installed revision. Issue: #174. | T | Implemented |
| WB-UPGRADE-8 | `wb upgrade` shall refuse with 1, writing nothing, when a file under `.watchbill/` has a change that is not committed. Issue: #174. | T | Implemented |
| WB-UPGRADE-9 | `wb upgrade` shall refuse with 1, writing nothing, when the installed version is older than the pinned one. Issue: #174. | T | Implemented |
| WB-UPGRADE-10 | `wb upgrade` shall run the check of `wb check` after it writes, and say its result. Issue: #174. | T | Verified |
| WB-UPGRADE-11 | `wb upgrade` shall commit nothing, and say the command that commits its change. Issue: #174. | T | Verified |
| WB-UPGRADE-12 | `wb upgrade` in a repository with no `watchbill.yml` shall end with 2, naming `wb init`. Issue: #174. | T | Implemented |
| WB-UPGRADE-13 | `wb upgrade` shall add the pattern `issue_text` where `watchbill.yml` has none, as `wb init` writes it, and say so before it writes. Issue: #295. | T | Implemented |
| WB-UPGRADE-14 | `wb upgrade` shall name each file under `.watchbill/issues/` and move none. Replaced by WB-CMD-418. Issue: #362. | T | Deprecated |
| WB-UPGRADE-16 | `wb upgrade` shall add `.watchbill/plans/` to `.gitignore`, saying so first, and write over no line that is there. Issue: #404. | T | Implemented |
| WB-UPGRADE-61 | `wb upgrade` shall add `tests: [tests]` to `watchbill.yml` where it has no `tests` and the branch holds a folder `tests/`, as `wb init` writes it, saying so first, and write over no line that is there. Issue: #789. | T | Implemented |
| WB-UPGRADE-62 | Where no line of `.watchbill/signers` on the default branch holds the role `unattended`, `wb upgrade` shall say that the role is there and no key holds it, with how to grant it as a hint in brackets, and write nothing for it: granting is a person's (the owner, 2026-12-14, q31 of #805). It is not said where there is no default branch, or where the list cannot be read. Issue: #789. | T | Implemented |
| WB-UPGRADE-63 | `wb upgrade` shall add the fetch lines of WB-INIT-291 where `origin` lacks them, saying so first, and write over no line that is there (the owner, 2026-12-14, q36 of #805). Issue: #792. | T | Draft |
