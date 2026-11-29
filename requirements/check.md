# `wb check`

Whether a repository still is at the revision it is pinned to, and whether the installed `wb` is that revision. What a revision is: [docs/revision.md](../docs/revision.md).

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-CHECK-1 | `wb check` shall end with 0 when the files under `.watchbill/revision/`, the manifest, the `revision:` line and the installed `wb` agree, and `.watchbill/signers` of the working tree is there and holds its form (WB-TASK-60, #323). Issue: #8, #323. | T | Implemented |
| WB-CHECK-2 | `wb check` shall end with 1 and name the file when a file under `.watchbill/revision/` does not have the hash its line of the manifest says, or is a folder or another thing that is not a plain file. Issue: #8. | T | Implemented |
| WB-CHECK-3 | `wb check` shall end with 1 and name the file when a file of the manifest is missing. Issue: #8. | T | Implemented |
| WB-CHECK-4 | `wb check` shall end with 1 and name the file when a file under `.watchbill/revision/` has no line in the manifest, and name a folder the manifest does not account for, even an empty one. Issue: #8. | T | Implemented |
| WB-CHECK-5 | `wb check` shall end with 1 when the SHA-256 of the manifest is not the `revision:` line of `watchbill.yml`. Issue: #8. | T | Implemented |
| WB-CHECK-6 | `wb check` shall end with 1 and name both revisions when the repository is pinned to another version or hash than the installed `wb`. Issue: #8. | T | Implemented |
| WB-CHECK-7 | `wb check` shall end with 2 in a repository that is not set up and outside a git repository. Issue: #8. | T | Implemented |
| WB-CHECK-8 | `wb check` shall give the same result from a folder inside the repository as from its root. Issue: #8. | T | Implemented |
| WB-CHECK-9 | `wb check` shall write nothing and ask nothing of the network. Issue: #8. | T | Implemented |
| WB-CHECK-10 | Every value `wb init` can write into `watchbill.yml` shall be read back unchanged. Issue: #8. | T | Implemented |
| WB-CHECK-11 | `wb check` shall never follow a link: a link for `.watchbill`, `.watchbill/revision`, a folder below it, the manifest or `watchbill.yml` shall be named as a link and end with 1, and a link in the place of a file of the revision shall be named as changed. Issue: #8. | T | Implemented |
| WB-CHECK-12 | `wb check` shall end with 1 and name the manifest when it is missing, and name `watchbill.yml` when the YAML loader refuses it. Issue: #8. | T | Implemented |
| WB-CHECK-13 | `wb check` shall end with 1 and name the file, the line and the placeholder when the project's own text holds a placeholder that the pinned revision does not know. Issue: #100. | T | Implemented |
| WB-CHECK-14 | `wb check` and `wb prompt` shall refuse the same placeholders in the project's own text. Issue: #100. | T | Implemented |
| WB-CHECK-15 | `wb check` shall end with 1 and name a file of the project's text that `wb prompt` would refuse: a link, a folder, a file it cannot read or one that is not UTF-8, or `project` as a link; it shall follow no link. Issue: #100. | T | Implemented |
| WB-CHECK-16 | `wb check` shall name `watchbill.yml` once on a line, and end with a line that says what holds: that the project's text cannot be used with the revision when only it differs, that `watchbill.yml` does not fit it when only its settings differ, that `watchbill.yml` pins no revision when it has no line `revision:`, and that both do not fit it when only they differ; never that the repository is not at the revision when only `watchbill.yml`'s settings or the project's text differ (it is said only when something about the revision itself differs: a file of it, the manifest, the pinned hash or the version); always with 1. Issue: #109. | T | Implemented |
| WB-CHECK-17 | `wb check` shall end with 2 and name each of the patterns `issue_comments`, `change_comments`, `issue_comment_bodies` and `change_comment_bodies` that is present in `watchbill.yml`, and say that `wb` no longer reads it. Not built: no pattern is cut by #240, as `wb` still reads `issue_comments` and `issue_comment_bodies` for a plan begun before 0.12.0 whose ref holds no stamp, plan commit or questions commit (WB-ANSWER-52), and `change_comments` and `change_comment_bodies` for a change with no plan, whose stamps and findings are comments. A later issue cuts a pattern where no plan or change reads it. Issue: #240. | T | Deprecated |
| WB-CHECK-18 | Every command other than `wb check` shall pass over the patterns `issue_comments`, `change_comments`, `issue_comment_bodies` and `change_comment_bodies` and read nothing from them. Not built, with WB-CHECK-17: every command still reads them where a plan begun before 0.12.0 or a change with no plan needs them, and passes over them for a plan whose ref holds a stamp, a plan commit or a questions commit (WB-ANSWER-26, WB-ANSWER-47 and WB-PUSH-14). Issue: #240. | T | Deprecated |
| WB-CHECK-19 | `wb check` shall print nothing and end with 0 when all holds. Issue: #355. | T | Implemented |
| WB-CHECK-20 | `wb check -v` shall print the one line that says it holds. Issue: #355. | T | Implemented |
| WB-CHECK-21 | `wb check` shall still list each difference when it ends with 1. Issue: #355. | T | Implemented |
| WB-CHECK-22 | `wb check --format json` shall print one JSON object, with `"format":1`, saying whether the pin holds and naming the pinned and the installed version and revision. Issue: #379. | T | Draft |
| WB-CHECK-23 | `wb check --format` shall take `json` alone, and end with 2 for any other value. Issue: #379. | T | Draft |
| WB-CHECK-24 | The README and the man pages shall describe the JSON forms of `wb doctor` and `wb check` and name them among the plumbing. Issue: #379. | I | Draft |
