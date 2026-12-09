# The adapters

This is interface 1.2 of the adapters.
It says what an adapter is, the operations of each kind, what `wb` gives each and what each answers.
A session that builds an adapter, or `wb`'s side of one, reads this page for the interface.
The conformance suites of the package `watchbill-adapters` are written against it and nothing else.
What it holds was decided with the owner on 2026-11-29, 2026-12-01, 2026-12-02, 2026-12-03 and 2026-12-05 (#188, #429, #441, #551, #569, #616, #630).
`wb` reads no adapter yet (#188).

## What an adapter is

An adapter is a YAML file, one to a tool.
It is data, not code: `wb` reads it through its one loader ([revision.md](revision.md), point 6), and loads no library.
It carries the differences between tools, and decides nothing.

A file holds these keys:

- `name`: the adapter's name. `wb` finds an adapter by its `name`, whatever its file is called.
- `implements`: the adapter's claim, which `wb` holds it to.
  - `interface`: the interface it is written to, as major.minor in quotes (`"1.0"`), the lowest it needs.
  - `kinds`: a list of the kinds it implements (`[tracker, change, ci]`).
- `tools`: the programs it calls, each with:
  - `sign_in`: how a person signs in to it, as text (`sign_in: gh auth login`). `wb` shows it and never runs it. A tool with no sign-in has none;
  - `signed_in`: optional, an operation that says whether the person is signed in, with `run` and `errors` as any other, and no `result` (see [Is the person signed in](#is-the-person-signed-in)).
- `values`: what `watchbill.yml` must give, each one word (`repository: owner/name`).
- `errors`: the tool's failures mapped to the error words below. Shared by every operation.
- `operations`: one entry for each operation of its kinds, each with:
  - `run`: a list of words, or several lists run in turn with their outputs joined;
  - `stdin`: what `wb` gives on standard input, where the operation takes something (`description` for `draft_change`);
  - `result`: a `jq` program, one word, that turns the tool's answer into `wb`'s word;
  - `errors`: the operation's own, tried before the file's.

A file has no version of its own.
The package's adapters take the package's version.
A team's adapter in `.watchbill/adapters/` has no release: its hash names it.

## The interface

The interface is `wb`'s, and is major.minor.
The minor goes up for what is added: a kind, an operation of a kind, an error word.
The major goes up for what is taken away or changed: an operation taken out, the shape of an answer.
The owner decides each major.

An adapter names the lowest interface it needs.
`wb` takes an adapter whose major it reads and whose minor is no higher than its own.
It refuses any other, naming the interfaces it reads.
So an adapter of 1.0 works with a `wb` that reads 1.3, and gives the operations of 1.0.

`wb`'s RPM provides the interface it reads: `Provides: watchbill-adapter-interface = <major.minor>`.
The package `watchbill-adapters` requires it, not a range of `wb`.

## A kind is implemented whole

Each kind an adapter names gives every operation the declared interface has for it, other than its [optional operations](#optional-operations).
A file that misses one is not in its form.
A file with an operation of a kind it does not name is not in its form either: an adapter adds no operation of its own.
A file not in its form is refused when it is loaded, naming its path and each operation.
A pattern of `watchbill.yml` may win over an operation, but never fills a gap.

## Optional operations

An optional operation answers in one call, for many plans, what another operation of its kind answers for one plan.
An adapter may leave it out where its tool has no one call for it, and the file is still in its form.
Where it is left out, `wb` runs that per-plan operation for each plan in its place, and lists the same.
Where an adapter gives it, it gives it in the shape of the table, as any operation.
The optional operations are named in the tables as optional, and each names its per-plan operation.

## The kinds of 1.0

| Kind | Operation | `wb` gives | It answers |
|---|---|---|---|
| tracker | `issue_text` | `{issue}` | text: the issue's text alone |
| tracker | `issue_address` | `{issue}` | text, for a person |
| change | `change_text` | `{change}` | text: the change's description |
| change | `change_address` | `{change}` | text, for a person |
| change | `change_of_branch` | `{branch}` | a number, or nothing |
| change | `draft_change` | `{branch}`, the description on standard input | the address of the change |
| ci | `change_checks` | `{change}` | `green`, `red` or `pending` |
| any tool's | `signed_in` | nothing | success, or an error word |

`wb` holds every answer to the shape this table gives for its operation.
The file does not repeat the shape.
An answer out of shape is refused, and recorded as a fault of the adapter.

## The kinds of 1.1

1.1 adds three operations, and nothing of 1.0 changes (#569).

| Kind | Operation | `wb` gives | It answers |
|---|---|---|---|
| tracker | `issue_comments` | `{issue}` | the first line of each of its comments, oldest first |
| tracker | `issues_comments`, optional, for `issue_comments` | nothing | for each issue it covers, a line `<issue>` alone, then a line `<issue> <first line of a comment>` for each of its comments, oldest first |
| change | `changes_of_branches`, optional, for `change_of_branch` | nothing | one line for each open change: `<branch> <change>` |

- `issue_comments` is an operation of the tracker kind: a tracker adapter of 1.1 gives it.
- A branch with no line in the reply of `changes_of_branches` has no open change. Two lines for one branch are two open changes.
  So the reply names every open change, or fails: a tool that lists only so many fails where its list may be cut.
- The line `<issue>` alone says that the reply of `issues_comments` holds every comment of that issue, so an issue with no comment is not asked again.
  An issue the reply does not cover (a closed issue whose branch is still in the flow, or one the tool cannot give whole) is read alone with `issue_comments`.
- `wb status` with no plan asks each optional operation at most once in a run, and only where a plan it lists needs it. `wb status <plan>` reads one plan with `change_of_branch` and `issue_comments`.
- Where an optional operation fails, each plan that needs it is not read, and no per-plan operation is run in its place: offline, that would be one failing call for each plan.
- GitLab's tracker leaves out `issues_comments`, as `glab` has no one call for the notes of many issues, and gives `issue_comments`. `glab mr list` answers `changes_of_branches`.

Until `wb` reads adapters (#188), the three are patterns of `watchbill.yml`, and each optional one falls back on its own: without `changes_of_branches`, `change_of_branch` is run for each plan; without `issues_comments`, `issue_comments`.

## The kinds of 1.2

1.2 adds three operations, for a review a person requests from the reviewer's identity (#616), and nothing of 1.1 changes.

| Kind | Operation | `wb` gives | It answers |
|---|---|---|---|
| change | `change_review_requests` | `{change}` | one line to a request: `<identity> <login who asked>` |
| change | `changes_review_requested`, optional, for `change_review_requests` | `{identity}` | one line to a request: `<change> <login who asked>` |
| change | `change_approve` | `{change}`, `{commit}`, the text of the approval on standard input | the address of the approval |

- `change_review_requests` and `change_approve` are operations of the change kind: a change adapter of 1.2 gives them.
- `change_approve` approves the commit `{commit}` of the change, as the identity mapped to the reviewer.
  The organisation's file maps the reviewer to an identity, under `identities:` (as #480 has it).
  The adapter's values map the identity to its credentials, and the adapter holds them, outside every view.
- The text of the approval holds the commit approved, the hash of the stamp of the review it rests on, and who requested it, so it can be checked against git.
- `wb start reviewer --requested` reads the requests when it runs, never by a webhook (the owner's decision 9 of 2026-11-18).
- A request counts only from a login that the organisation's file names under `gates: review:` (the owner, 2026-12-05).
- `wb` posts an approval only where the last round's review was taken at the change's head commit and holds no `must`.
  The program decides, never a model.
  Otherwise it starts the reviewer, or the next look where the head has moved.
- Where `changes_review_requested` is left out, `wb` runs `change_review_requests` for each change in its place.

`{identity}` and `{commit}` are `wb`'s placeholders, given by these operations alone.

## For every kind

### Placeholders

`{issue}`, `{change}` and `{branch}` are `wb`'s, and so are `{identity}` and `{commit}` of 1.2.
Every other placeholder is one of the adapter's `values`, filled from `watchbill.yml`.
Each is filled as one word.
A value that is not plain is refused.
A value named as one of `wb`'s placeholders (`issue`, `change`, `branch`, `identity`, `commit`) is refused when the file is loaded.

### How it runs

`run` is a list of words, run with no shell.
Where it is several lists, they run in turn and their outputs are joined, in place of a `;`.
An operation runs as the person, outside the view.
`draft_change` runs in the repository's working tree, after the branch is pushed, as a tool may read the branch's commits (`glab mr create --fill`).

`result` is a `jq` program, given as one word.
`wb` runs it with `jq` on the tool's output, with no shell.
Where an operation turns the tool's answer into `wb`'s word, the program is in `result`, so the step that decides the word is in one place.
A filter of the tool's own that only picks a field may stay in `run`.
An operation with no `result` answers by its exit status where the table of the kinds says so: 0 is success, and any other status goes through `errors`.

The tool's own text goes to the session's record, or to a file where there is no session, never to the terminal (see [What the person reads](#what-the-person-reads)).

### The error words

An operation that fails ends with one error word, never with the tool's own text:

- `not_found`
- `no_access`
- `not_signed_in`
- `unreachable`
- `rate_limited`
- `refused`
- `not_installed`

`not_installed` is given by `wb` itself, where a program of the operation's `run` cannot be started.
No adapter maps it: there is no exit status or standard error to match.
The adapter's `errors` map the tool's failure to the other six words.
Each entry gives an exit status (`exit`), a pattern of the tool's standard error (`output`), or both, and the `word`.
The first entry that matches wins.
The file's list ends with `otherwise`.
An operation's own `errors` are tried before the file's.

### What the person reads

An operation that fails is refused with 1, and the person reads one sentence.
It names the command, the adapter, the operation's object, the tool and the error word in plain words, then the step.
Where there is no session, the sentence ends by naming the file that holds the tool's text.
For `not_signed_in` the step is the tool's `sign_in`.
For `not_installed` the step is that the tool is to be installed.
For example:

```
wb plan: the adapter github could not read issue 12, because gh is not signed in. Sign in with: gh auth login. The tool's own words are in .git/watchbill/gh-12.txt
```

The words are written here until the message catalogue (#529) holds them.

The tool's own text is never written to the terminal.
In a session it goes to the session's record.
Where there is no session (`wb plan -b <plan> --from`), it goes to a file under `.git/watchbill/` of the repository, and the refusal names that file.

In a build, `not_installed`, `not_signed_in` and `unreachable` end the round.
The plan waits for a person, as `wb status` shows, with the same sentence.

### Is the person signed in

A tool may give an operation `signed_in` (`gh auth status`).
It answers success, which is exit status 0, or an error word, usually `not_signed_in`.
Its own `errors` are tried before the file's, as for any operation.
`wb doctor` runs it only with a flag that names it, as it asks the network.
For each adapter of `watchbill.yml` and each of its tools, it prints `signed in` for a success, or `not_signed_in` with the tool's `sign_in`, or `unreachable`.
Without the flag, `wb doctor` asks nothing of the network.

### Names

A name without `/` is the package's alone (`github`, `gitlab`).
Any other is `<namespace>/<name>`, one level (`myorg/github`, `myteam/github`).
Each part is plain: letters, digits, `.`, `_` and `-`, not starting with `.` or `-`.
A file outside the package whose name has no `/`, or a name not in this form, is refused, naming its path.
Two files with one name are refused, naming both.

### Where adapters are, and how each is trusted

`wb` reads every file of three places and maps them by name.

- `/usr/share/watchbill/adapters/`: the package's.
  Each file is held to the digest RPM recorded for its path, and `wb` runs only the bytes it hashed.
  The RPM is signed, and `dnf` checks it at install.
  Root can change RPM's records too: the digest finds a changed file, and claims nothing against root.
- `/etc/watchbill/adapters/`: the organisation's own, written by its administrator.
  The organisation stands behind it, as behind `organisation.yml`.
- `.watchbill/adapters/` of the repository: the team's own.
  It is read from the tip of the default branch, never from the branch checked out or the working tree.

## The GitHub adapter

The example, from the patterns `wb init` writes today, and the operations of 1.1 from `.watchbill/watchbill.yml` of this repository.
Its error patterns, and the exit status of `gh auth status`, are a first guess, which the conformance suite fixes against recorded answers of `gh`.

```yaml
name: github
implements:
  interface: "1.1"
  kinds: [tracker, change, ci]

tools:
  gh:
    sign_in: gh auth login
    signed_in:
      run: [gh, auth, status]
      errors:
        - exit: 1
          word: not_signed_in
  jq: {}
values:
  repository: owner/name

errors:
  - exit: 4
    word: not_signed_in
  - output: "HTTP 401"
    word: not_signed_in
  - output: "HTTP 404|Could not resolve to"
    word: not_found
  # gh words a primary rate limit as HTTP 403: API rate limit exceeded, so it comes before the 403.
  - output: "API rate limit exceeded"
    word: rate_limited
  - output: "HTTP 403|Resource not accessible"
    word: no_access
  - output: "error connecting to|dial tcp|timeout"
    word: unreachable
  - otherwise: refused

operations:
  issue_text:
    run: [gh, issue, view, "{issue}", --repo, "{repository}", --json, body, --jq, .body]

  issue_address:
    run:
      - [gh, issue, view, "{issue}", --repo, "{repository}"]
      - [gh, issue, view, "{issue}", --repo, "{repository}", --comments]

  change_text:
    run: [gh, pr, view, "{change}", --repo, "{repository}", --json, body, --jq, .body]

  change_address:
    run:
      - [gh, pr, view, "{change}", --repo, "{repository}"]
      - [gh, pr, view, "{change}", --repo, "{repository}", --comments]

  change_of_branch:
    run: [gh, pr, list, --repo, "{repository}", --head, "{branch}", --state, open,
          --json, number, --jq, ".[].number"]

  draft_change:
    run: [gh, pr, create, --repo, "{repository}", --head, "{branch}",
          --draft, --fill, --body-file, "-"]
    stdin: description

  # gh pr list gives at most --limit pull requests: a full list may be cut, so it fails, and no change is left out.
  changes_of_branches:
    run: [gh, pr, list, --repo, "{repository}", --state, open, --limit, "1000",
          --json, "headRefName,number"]
    result: >-
      if length >= 1000 then error("1000 or more open pull requests, so the list may be cut")
      else .[] | "\(.headRefName) \(.number)" end

  issue_comments:
    run: [gh, api, "repos/{repository}/issues/{issue}/comments", --paginate,
          --jq, '.[].body | split("\n")[0]']

  # gh issue list gives at most the first 100 comments of an issue: an issue with 100 or more is not covered,
  # and is read alone.
  issues_comments:
    run: [gh, issue, list, --repo, "{repository}", --state, open, --limit, "1000",
          --json, "number,comments"]
    result: >-
      .[] | select((.comments | length) < 100)
      | "\(.number)", (.number as $n | .comments[] | "\($n) \(.body | split("\n")[0])")

  change_checks:
    run: [gh, pr, checks, "{change}", --repo, "{repository}", --json, bucket]
    result: >-
      [.[].bucket]
      | if length == 0 then "pending"
        elif any(. == "fail" or . == "cancel") then "red"
        elif all(. == "pass" or . == "skipping") then "green"
        else "pending" end
    errors:
      - exit: 1
        output: "no checks reported"
        word: pending
```

## An operation of 1.2: the change's description written again

Decided by the owner on 2026-12-05, for #465 (#630): it joins 1.2, with the operations of #616.

After each round of a plan that commits, `wb` writes the change's description again.
It keeps the text the coder wrote, and puts below it a part of its own, marked as `wb`'s: the tests the job changed, and each existing test it changed with the reason, from the plan's file.
Each time, the part `wb` wrote before is replaced, and the coder's text is kept as it is.
In 1.1 a change is described once, by `draft_change`, so this needs one operation more.

| Kind | Operation | `wb` gives | It answers |
|---|---|---|---|
| change | `change_description` | `{change}`, the whole description on standard input | success, or an error word |

- `wb` reads the description with `change_text`, and gives `change_description` the whole of it, the coder's text and `wb`'s part.
- It answers by its exit status, as `signed_in` does: 0 is success, and any other status goes through `errors`.
- It runs as the person, outside the view, as every operation does.
- Until `wb` reads adapters (#188), it is a pattern of `watchbill.yml`.

## Later minors

The kinds `runner` (#339), `booking` (#392) and `local` (#393), and the events of #441, come in later minors.
Each is written here by the issue that builds it.
