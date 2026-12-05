# Stories

What each story promises, as a team meets it (#536). Each row names its story and is verified by the story's acceptance tests, in `acceptance/stories/`. The rows of the children name the row here that they come from.

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-STORY-81 | Where two sessions need a local resource that one session may hold at a time, `wb start` of the second shall be refused while the first holds it, and the refusal shall name the first. Story: #498. | R | Draft |
| WB-STORY-82 | `wb status --format json` shall give each local resource, its capacity and the session that holds it now. Story: #498. | R | Draft |
| WB-STORY-83 | A session whose runner, role or plan needs a resource the organisation's file does not name shall not start, and the refusal shall name the resource. Story: #498. | R | Draft |
