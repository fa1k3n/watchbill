#!/bin/sh
# Lists the stories of the named releases as storyboard.py reads them: one to a line, the number, open or closed,
# the milestone and the title. A story is an issue of a milestone of releases.tsv whose body has a section
# `## Acceptance tests`. Needs gh, logged in with read access to the issues (#506).
set -eu
repo=${1:?usage: stories.sh <owner/repo> <releases.tsv>}
releases=${2:?usage: stories.sh <owner/repo> <releases.tsv>}
cut -f1 "$releases" | while read -r title; do
    number=$(gh api "repos/$repo/milestones?state=all&per_page=100" --jq ".[] | select(.title == \"$title\") | .number")
    [ -n "$number" ] || { echo "stories.sh: no milestone $title" >&2; exit 2; }
    gh api --paginate "repos/$repo/issues?state=all&milestone=$number&per_page=100" --jq '
        .[] | select(.pull_request | not) | select((.body // "") | test("\n## Acceptance tests"))
        | [ .number, .state, .milestone.title, (.title | gsub("[\t\n]"; " ")) ] | @tsv'
done
