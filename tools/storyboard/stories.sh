#!/bin/sh
# Lists the stories of the named releases as storyboard reads them: one to a line, number, state, milestone, title
# and the acceptance tests named in backticks under `## Acceptance tests`. Each milestone named in releases.tsv.
# Needs gh, logged in with read access to the issues (#506).
set -eu
repo=${1:?usage: stories.sh <owner/repo> <releases.tsv>}
releases=${2:?usage: stories.sh <owner/repo> <releases.tsv>}
cut -f1 "$releases" | while read -r title; do
    number=$(gh api "repos/$repo/milestones?state=all&per_page=100" --jq ".[] | select(.title == \"$title\") | .number")
    [ -n "$number" ] || { echo "stories.sh: no milestone $title" >&2; exit 2; }
    # The backticks are jq's pattern for a test named in backticks, not the shell's.
    # shellcheck disable=SC2016
    gh api --paginate "repos/$repo/issues?state=all&milestone=$number&per_page=100" --jq '
        .[] | select(.pull_request | not) | select((.body // "") | test("\n## Acceptance tests"))
        | [ .number, .state, .milestone.title, (.title | gsub("[\t\n]"; " ")),
            ([ (.body | split("\n## Acceptance tests")[1] | split("\n## ")[0]) | scan("`(acceptance_[a-z0-9_]+)`")[] ] | join(",")) ]
        | @tsv'
done
