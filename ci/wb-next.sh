#!/bin/sh
# wb-next.sh: start the next agent session of each plan, with no person present.
#
# This script decides nothing. It reads only the names of the plans from `wb status`, and
# asks `wb start <plan> -n --unattended --format json`, which gives every role of a plan and
# whether it would start. Only then does it run `wb start <role> <plan> --unattended`, which
# makes every check again. Every limit and gate lives in `wb start` (docs/rules-held.md).
# It never starts the planner: planning is a person's to start.
#
#   blocked plan  -> logged, job stays green: it waits for a person, and `wb status` shows it
#   session fails -> job goes red
#
# Environment:
#   WB_NEXT_MAX      sessions to start in one run (default 1)
#   WB_NEXT_DRY_RUN  1: say what would start and what is blocked, start nothing
#   WB_NEXT_FETCH    0: do not fetch Watchbill's refs from origin first (default 1)
#
# Exit status: 0 nothing failed (blocked plans included); 1 a session failed, or what wb said
# could not be read; 2 used wrongly or a tool is missing.

set -eu

max=${WB_NEXT_MAX:-1}
dry=${WB_NEXT_DRY_RUN:-0}
fetch=${WB_NEXT_FETCH:-1}

for tool in wb jq git; do
    command -v "$tool" >/dev/null 2>&1 || { echo "wb-next: $tool is not installed" >&2; exit 2; }
done
case $max in ''|*[!0-9]*) echo "wb-next: WB_NEXT_MAX is not a whole number" >&2; exit 2 ;; esac

# What `wb start -n` says on standard error, kept to be shown where it fails.
errors=$(mktemp)
trap 'rm -f "$errors"' EXIT

if [ "$fetch" = 1 ]; then
    # Plans, jobs and notes live in refs that a plain clone does not fetch.
    git fetch --quiet origin \
        '+refs/watchbill/*:refs/watchbill/*' \
        '+refs/notes/watchbill:refs/notes/watchbill'
fi

if ! status=$(wb status --format json); then
    echo "wb-next: wb status failed" >&2
    exit 1
fi

# The names of the plans, one to a line. Nothing else of the status is read.
if ! plans=$(printf '%s\n' "$status" | jq -r '
    if .format != 1 then error("format \(.format) is not 1") else . end
    | select(.kind == "plan")
    | .number
' 2>&1); then
    echo "wb-next: the status could not be read: $plans" >&2
    exit 1
fi

if [ -z "$plans" ]; then
    echo "wb-next: there are no plans"
    exit 0
fi

printf '%s\n' "$plans" | {
    started=0
    failed=0
    while read -r plan; do
        [ "$started" -lt "$max" ] || break

        # Ask first. 0: every role would start. 1: some role would not, and wb says why. Anything else: used wrongly.
        set +e
        check=$(wb start "$plan" -n --unattended --format json </dev/null 2>"$errors")
        rc=$?
        set -e
        case $rc in
            0|1) ;;
            *)
                echo "wb-next: wb start $plan -n ended with $rc" >&2
                sed 's/^/    /' "$errors" >&2
                failed=$((failed + 1))
                continue
                ;;
        esac
        # The roles that would start, but the planner: planning is a person's to start.
        if ! roles=$(printf '%s\n' "$check" | jq -r '
            if .format != 1 then error("format \(.format) is not 1") else . end
            | select(.kind == "start" and .would_start == true and .role != "planner")
            | .role
        ' 2>&1); then
            echo "wb-next: what wb start $plan -n said could not be read: $roles" >&2
            failed=$((failed + 1))
            continue
        fi

        case $(printf '%s' "$roles" | grep -c .) in
            0)
                echo "wb-next: plan $plan is blocked, and waits for a person:"
                printf '%s\n' "$check" | jq -r '
                    select(.kind == "start")
                    | .role as $role
                    | .blocked[]
                    | "    \($role): \(.gate // .check): \(.words | split("\n") | join(" "))"
                '
                continue
                ;;
            1) role=$roles ;;
            *)
                # More than one role would start: which goes next is a person's to say.
                echo "wb-next: more than one role of plan $plan would start, and a person chooses:" $roles
                continue
                ;;
        esac

        if [ "$dry" = 1 ]; then
            echo "wb-next: would start: wb start $role $plan --unattended"
            started=$((started + 1))
            continue
        fi

        echo "wb-next: wb start $role $plan --unattended"
        if wb start "$role" "$plan" --unattended </dev/null; then
            echo "wb-next: $role of $plan ended with 0"
        else
            echo "wb-next: $role of $plan ended with $?" >&2
            failed=$((failed + 1))
        fi
        started=$((started + 1))
    done
    [ "$failed" -eq 0 ]
}
