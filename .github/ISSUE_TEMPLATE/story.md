---
name: A story
about: What a named release promises a team, written for people. Its children are the pieces.
---

**Story** for <Eight bells (1.0) | Dead reckoning (2.0)>. Its children are the technical pieces, each planned to a minor release; they are listed as sub-issues. The Run line is the children's (`docs/working.md`).

## The problem

<What a team cannot do today, or cannot trust.>

## The goal

<One or two sentences: what holds when the story is done, and for whom.>

## Rows

What the story promises, as rows of `requirements/story.md`, each Draft, Ver `R`, ending `Story: #<this>` (`requirements/README.md`).

- <WB-STORY-n: one "shall", as a team meets it.>

## Acceptance tests

Run each night. `ongoing` until what they test is built; a failure once it is. Written in plain words here; coded as the story's first child, in `acceptance/stories/`, with the tags `story-<this>` and the ID of the row each covers.

- <A test, in words: what a team does and what it sees. Covers WB-STORY-n.>

## Done when

- Every acceptance test above passes in the nightly build, every row from this story is Implemented or Deprecated, and a person has checked that the goal holds.
