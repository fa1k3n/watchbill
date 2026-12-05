# The adapters

How `wb` meets a tool through an adapter: what it runs, what it reads back, what it says when a tool fails, and the operations it asks of each kind. The interface is [docs/adapters.md](../docs/adapters.md). The first rows of the adapters are in [conf.md](conf.md), WB-CONF-63 to 82 (#188).

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-ADAPT-1 | An operation whose `run` names a program that cannot be started shall end with the error word `not_installed`, given by `wb`, whatever the adapter's `errors` map. Issue: #188. | T | Draft |
| WB-ADAPT-2 | `wb add --from` whose adapter's tool is not installed shall be refused with 1, in one sentence that names the command, the adapter, the issue, the tool and that the tool is to be installed. From: WB-STORY-124. Issue: #188. | T | Draft |
| WB-ADAPT-3 | `wb add --from` whose adapter's tool answers `not_signed_in` shall be refused with 1, in one sentence on the refusal's own line that names the tool's `sign_in`. Issue: #188. | T | Draft |
| WB-ADAPT-4 | With no session, the tool's own text of an operation that fails shall be written to a file under `.git/watchbill/` of the repository, which the refusal names, and to no terminal. Issue: #188. | T | Draft |
| WB-ADAPT-5 | In a session, the tool's own text of an operation that fails shall be written to the session's record, and to no terminal. Issue: #188. | T | Draft |
| WB-ADAPT-6 | `wb doctor --signed-in` shall say for each tool of each adapter of `watchbill.yml` `signed in`, or `not_signed_in` with the tool's `sign_in`, or `unreachable`. Issue: #188. | T | Draft |
| WB-ADAPT-7 | `wb doctor --signed-in` shall not ask a tool that has no `signed_in`. Issue: #188. | T | Draft |
| WB-ADAPT-8 | `wb doctor` without `--signed-in` shall run no `signed_in` and ask nothing of the network. Issue: #188. | T | Draft |
| WB-ADAPT-9 | In a build, an operation that ends with `not_installed`, `not_signed_in` or `unreachable` shall end the round, and the plan shall wait for a person. Issue: #188. | T | Draft |
| WB-ADAPT-10 | `wb status` shall show a plan that waits after an operation that ended with `not_installed`, `not_signed_in` or `unreachable` with the same sentence the refusal of that operation gives. Issue: #188. | T | Draft |
| WB-ADAPT-11 | An adapter whose `tools` give a `sign_in` and a `signed_in` shall be read through the one loader. Issue: #188. | T | Draft |
| WB-ADAPT-12 | An adapter whose `sign_in` is not text shall be refused when it is loaded, with 1, naming its path. Issue: #188. | T | Draft |
| WB-ADAPT-13 | An adapter whose `result` starts with `-` shall be refused when it is loaded, with 1, naming its path. Issue: #188. | T | Draft |
| WB-ADAPT-14 | An `output` of an adapter's `errors` shall be read as fixed texts split at each vertical bar, each matched case-sensitive against the tool's standard error only. Issue: #188. | T | Draft |
| WB-ADAPT-15 | `wb` shall drop the trailing line ends, `\n` and `\r`, of an answer before it holds the answer to its shape. Issue: #188. | T | Draft |
| WB-ADAPT-16 | The outputs of the lists of a `run` of several lists shall be joined with nothing between them. Issue: #188. | T | Draft |
| WB-ADAPT-17 | A word that an operation's own `errors` give shall be taken as the operation's answer where its shape allows it, as `pending` for `change_checks`. Issue: #188. | T | Draft |
| WB-ADAPT-18 | An adapter whose `draft_change` has no `stdin` shall be refused when it is loaded, with 1, naming its path. Issue: #188. | T | Draft |
| WB-ADAPT-19 | An adapter with a value named `issue`, `change`, `branch`, `identity` or `commit` shall be refused when it is loaded, with 1, naming its path and the value. Issue: #188. | T | Draft |
| WB-ADAPT-20 | `wb` shall run an adapter's `result` with `jq` in an environment that holds `PATH` and nothing else. Issue: #188. | T | Draft |
| WB-ADAPT-21 | `wb add --from <adapter>` where no adapter of that name loads shall end with 1, and name the package `watchbill-adapters` to install, and `-m` and `-F`. Issue: #188. | T | Draft |
| WB-ADAPT-22 | `wb init` that finds GitHub or GitLab, with that adapter installed, shall write `adapter:` and the adapter's values in `watchbill.yml`, in place of the patterns. Issue: #188. | T | Draft |
| WB-ADAPT-23 | `wb init` that finds GitHub or GitLab, with no adapter of it installed, shall write no `adapter:`, and say so. Issue: #188. | T | Draft |
| WB-ADAPT-24 | `wb doctor` shall say whether the package `watchbill-adapters` is installed. Issue: #188. | T | Draft |
| WB-ADAPT-25 | `wb add --from` shall record, in the message of the job's intake commit on the job's ref, the adapter's name, the path it was read from, its package and version or the commit it was read from, and the SHA-256 of the bytes run. From: WB-STORY-121. Issue: #188. | T | Draft |
| WB-ADAPT-26 | `wb` shall read interface 1.2 of `docs/adapters.md`: the operations `change_review_requests` and `change_approve` of the kind `change`, and the optional `changes_review_requested` for `change_review_requests`. Issue: #616. | T | Draft |
| WB-ADAPT-27 | Where the adapter gives no `changes_review_requested`, `wb` shall run `change_review_requests` for each change in its place. Issue: #616. | T | Draft |
| WB-ADAPT-28 | `wb` shall give `change_approve` the text of the approval on standard input, and `{change}` and `{commit}` as one word each. Issue: #616. | T | Draft |
| WB-ADAPT-29 | `wb status --format json` shall give, for a plan that waits after an operation that ended with `not_installed`, `not_signed_in` or `unreachable`, the sentence of the refusal as `needs_person.why`, and keep format 1. Issue: #188. | T | Draft |
| WB-ADAPT-30 | `wb` shall run `draft_change` in the repository's working tree, after the branch is pushed. Issue: #188. | T | Draft |
| WB-ADAPT-31 | The stories workflow shall install `watchbill-adapters` from its latest release beside `wb`. From: WB-STORY-121. Issue: #429. | T | Draft |
| WB-ADAPT-32 | `change_review_requests` shall answer one line to a request, `<identity> <login who asked>`, and `changes_review_requested` one line to a request, `<change> <login who asked>`; `wb` shall refuse any other line as out of shape. Issue: #616. | T | Draft |
| WB-ADAPT-33 | `change_approve` shall answer the address of the approval. Issue: #616. | T | Draft |
| WB-ADAPT-34 | The text `wb` gives `change_approve` on standard input shall hold the commit approved, the hash of the stamp of the review it rests on, and who requested the review. Issue: #616. | T | Draft |
