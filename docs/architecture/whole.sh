#!/bin/sh
# The three repositories side by side (#607): clones the other two at the commits of REPOS into <parent>, and links
# <parent>/watchbill to this checkout, so that LikeC4 reads the three as one. Fails where a clone or a commit fails.
# Usage: docs/architecture/whole.sh <parent>
set -eu
[ "$#" -eq 1 ] || { echo "usage: whole.sh <parent>" >&2; exit 2; }
here=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$1"
parent=$(cd "$1" && pwd)
ln -sfn "$here" "$parent/watchbill"
while read -r name commit; do
  git clone --quiet "https://github.com/$name" "$parent/${name#*/}"
  git -C "$parent/${name#*/}" checkout --quiet "$commit"
done < "$here/docs/architecture/REPOS"
