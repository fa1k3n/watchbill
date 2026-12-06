---
name: A child of a story
about: One piece for one session, a sub-issue of one story. The issue says what is wanted.
labels: [product, feature]
---

**Run:** model <fable | opus | sonnet | haiku> · effort <low | medium | high> · needs <none | the owner: why>
**Target:** none | for the extension: <picture>, fa1k3n/watchbill-vscode#<n>, touches goal <n> or non-goal <name>
**Review:** <a fresh session, model … · effort …, or the owner>

<!--
Run line: once the child is planned with `wb` (`wb plan`, accepted with `wb accept`),
drop it to only what `wb` cannot know: what the session needs from a person.
The model and effort of each role then come from the runners and the rule table.
A plan names a tier (#403), never a model or a runner.

Labels: one area, `product` or `internal`; for a product child one type,
`defect` (it fails a row), `enhancement` (it changes a row) or `feature` (it
adds a row); an internal child only `defect`, where it mends a fault (#644).
Change the two given here where they do not fit.

Dependencies are the tracker's links, not text. The story is the parent
(GitHub sub-issue). Between children, use GitHub's "blocked by".
-->

## Goal

<One or two sentences: what there is when the piece is done, and for whom.>

## Rows

- <WB-AREA-n, from WB-STORY-m: the "shall", as Draft in `requirements/`. A row of upkeep may come from none. Once the child is planned with `wb`, the rows move into the plan.>

## Change

- <One point per behaviour or file. What is wanted.>

## Done when

- <What shows it is done.>
- The tests pass on the Rust that Enterprise Linux 9 packages and on the newest at hand.
- The requirements of this piece are Implemented.

## Tests first

<!--
One point per test, in words. Each is red before the code. Once the child is
planned with `wb`, the list moves into the plan and this section is dropped.
Until then the brief of the session names the files to start from; once planned,
the plan does.
-->

- <One point per test, in words. Each is red before the code.>

## Not in this piece

- <What is left out on purpose.>
