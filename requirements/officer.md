# The officer's entry

What the program does with the officer's answer. The officer proposes and the program checks.

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-OFFICER-1 | The program shall start a fresh officer session, one for each issue assigned to the officer's account. Issue: #86. Replaced by WB-OFFICER-11 (#86, the owner, 2026-12-05). | T | Deprecated |
| WB-OFFICER-2 | The program shall carry out an answer of the officer only in the fixed form, and shall refuse any other and assign the issue back to the person. Issue: #86. Replaced by WB-OFFICER-12 (#86, the owner, 2026-12-05). | T | Deprecated |
| WB-OFFICER-3 | On the answer ready, the program shall assign the issue to the planner, or to the tester when the plan's file is accepted. Issue: #86. Replaced by WB-OFFICER-13 (#86, the owner, 2026-12-05). | T | Deprecated |
| WB-OFFICER-4 | On the answer needs a person, the program shall assign the issue back to the person with the officer's comment. Issue: #86. Replaced by WB-OFFICER-14 (#86, the owner, 2026-12-05). | T | Deprecated |
| WB-OFFICER-5 | On the answer a split, the program shall post the pieces as one comment in a fixed form and assign the issue back to the person. Issue: #86. Replaced by WB-OFFICER-15 (#86, the owner, 2026-12-05). | T | Deprecated |
| WB-OFFICER-6 | The program shall write the issues of a split only after a yes from a person of enough role, and only from the officer's account. Issue: #86. Replaced by WB-OFFICER-16 (#86, the owner, 2026-12-05). | T | Deprecated |
| WB-OFFICER-7 | The program shall never change the text of the person's issue. Issue: #86. Replaced by WB-OFFICER-17 (#86, the owner, 2026-12-05). | T | Deprecated |
| WB-OFFICER-8 | The program shall refuse a handover that breaks the rule table, whoever proposed it. Issue: #86. | T | Draft |
| WB-OFFICER-9 | The program shall give the officer's session no role on a piece it has handed out, and no right to merge. Issue: #86. | T | Draft |
| WB-OFFICER-11 | `wb start officer <plan>` shall start a session of the officer on a plan of one job, made by `wb plan` of a job that `wb add` took in, as `wb start` starts any role, with its stamp, its question and its end on the plan's ref. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-12 | `wb` shall carry out an answer of the officer only in its fixed form, one of ready, needs a person, or a split; any other answer shall be refused and the plan left to a person. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-13 | On the answer ready, `wb status` and `wb run` shall name the planner as the next step of the plan. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-14 | On the answer needs a person, `wb status` shall list the plan as waiting for a person, with the officer's question. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-15 | On the answer a split, `wb` shall write the pieces as jobs in git, grouped in a plan, and start no role on it until a person accepts it with `wb accept`. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-16 | `wb` shall write no issue at the tracker for a split, and post from no account of its own. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-17 | The text of the job the officer was started on shall be byte for byte the same after its session. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-18 | `wb start <role> <plan>` of any role shall need no session of the officer before it: a person may still start a role alone. From: WB-STORY-8. Issue: #86. | T | Draft |
| WB-OFFICER-19 | `wb` shall read the officer's answer from a YAML file of its view, through the one loader, with `answer:` one of `ready`, `needs_person` or `split`, `question:` for `needs_person`, and `pieces:` for `split`. From: WB-STORY-8. Issue: #86. | T | Draft |
