# Bash completion of wb and watchbill (#220). The RPM installs it as
# /usr/share/bash-completion/completions/wb, and bash-completion loads it the first time wb is typed.
# zsh can load it with bashcompinit. It runs no wb and no pattern, asks nothing of the network, and
# writes nothing: it reads the names of the refs under refs/watchbill/plans/ of the repository from
# git. The lists below are held to the commands, the usage and the roles of wb by tests/completion.rs.

_wb_commands="init check doctor upgrade add rm plan accept start status view log answer checkout clean prompt revision compare"
_wb_roles="coder fixer planner reviewer tester"
_wb_stages=(planned accepted tested built reviewed fixed "not read")

_wb_flags_init="--yes --survey --runner --quiet"
_wb_flags_check="--verbose --quiet --architecture"
_wb_flags_doctor="--verbose --color --quiet"
_wb_flags_upgrade="--dry-run --quiet"
_wb_flags_add="--file --message --from --name --source --level --hash-only --dry-run --edit --quiet"
_wb_flags_rm="--quiet"
_wb_flags_plan="--all --name --dry-run --quiet"
_wb_flags_accept="--no-commit --quiet"
_wb_flags_start="--runner --prompt --ignore-local --ignore-kept --no-push --dry-run --take-back --plan --change --requirements --round --checkout --branch --issue_address --change_address --classed --classed_touched --description --brought --questions --change_comment --needs_person --parts --stamp --show-origin --list --verbose --quiet"
_wb_flags_status="--stage --session --short --porcelain --format --color --quiet"
_wb_flags_view="--in --out --kept --verbose --quiet"
_wb_flags_log="--oneline --quiet"
_wb_flags_answer="--amend --change --show --suggested --quiet"
_wb_flags_checkout="--change --quiet"
_wb_flags_clean="--dry-run --quiet"
_wb_flags_compare="--from --quiet"
_wb_flags_prompt="--plan --change --requirements --round --checkout --branch --issue_address --change_address --runner --classed --classed_touched --description --brought --questions --change_comment --needs_person --parts --stamp --show-origin --quiet"
_wb_flags_revision="--quiet"

# The short forms of the flags, as the usage names them (#285): offered after a single - (the long ones after --).
_wb_short_init="-q -y"
_wb_short_check="-q -v"
_wb_short_doctor="-q -v"
_wb_short_upgrade="-n -q"
_wb_short_add="-F -e -m -n -q"
_wb_short_rm="-q"
_wb_short_plan="-a -b -n -q"
_wb_short_accept="-n -q"
_wb_short_start="-n -q -v"
_wb_short_status="-q -s"
_wb_short_view="-q -v"
_wb_short_log="-q"
_wb_short_answer="-q"
_wb_short_checkout="-q"
_wb_short_clean="-n -q"
_wb_short_prompt="-q"
_wb_short_revision="-q"
_wb_short_compare="-q"

# Adds to COMPREPLY the plans that start with $cur: the names of the refs under refs/watchbill/plans/ of the
# repository that wb takes as a plan (letters, digits, . _ -, at most 64, not starting with a dot). A name read
# from git is only matched here, never expanded: it does not go through compgen -W, eval or a command.
_wb_add_plans() {
    local name
    while IFS= read -r name; do
        [[ $name =~ ^[A-Za-z0-9_-][A-Za-z0-9._-]{0,63}$ ]] || continue
        [[ $name == "$cur"* ]] && COMPREPLY+=("$name")
    done < <(git for-each-ref --format='%(refname:lstrip=3)' refs/watchbill/plans/ 2>/dev/null)
    return 0
}

_wb() {
    local cur=${COMP_WORDS[COMP_CWORD]} prev="" command word i position=0 flags var stage files changed=0
    COMPREPLY=()
    ((COMP_CWORD > 0)) && prev=${COMP_WORDS[COMP_CWORD - 1]}

    if ((COMP_CWORD == 1)); then
        COMPREPLY=($(compgen -W "$_wb_commands help --version --help" -- "$cur"))
        return 0
    fi
    command=${COMP_WORDS[1]}
    if [[ $command == help ]]; then
        ((COMP_CWORD == 2)) && COMPREPLY=($(compgen -W "$_wb_commands $_wb_roles" -- "$cur"))
        return 0
    fi
    case " $_wb_commands " in
    *" $command "*) ;;
    *) return 0 ;;
    esac

    # The values of wb add: a file after -F, and nothing for the others.
    if [[ $command == add ]]; then
        case $prev in
        -F | --file)
            mapfile -t files < <(compgen -f -- "$cur")
            COMPREPLY=("${files[@]}")
            compopt -o filenames 2>/dev/null
            return 0
            ;;
        -m | --message | --from | --name | --source | --level)
            return 0
            ;;
        esac
    fi

    # The values of --color of wb status and wb doctor, as git's: after --color=
    if [[ ( $command == status || $command == doctor ) && $prev == "=" && ${COMP_WORDS[COMP_CWORD - 2]:-} == --color ]]; then
        COMPREPLY=($(compgen -W "always never auto" -- "$cur"))
        return 0
    fi

    # The only value of --format of wb status (#378): after --format=
    if [[ $command == status && $prev == "=" && ${COMP_WORDS[COMP_CWORD - 2]:-} == --format ]]; then
        COMPREPLY=($(compgen -W "json" -- "$cur"))
        return 0
    fi

    # The value of a flag that takes one: the stage words of wb status, and nothing for the others.
    case $prev in
    --format)
        COMPREPLY=($(compgen -W "json" -- "$cur"))
        return 0
        ;;
    --stage)
        stage=${cur//\\/}
        for word in "${_wb_stages[@]}"; do
            [[ ${word,,} == "${stage,,}"* ]] && COMPREPLY+=("$(printf '%q' "$word")")
        done
        return 0
        ;;
    --from)
        # The root of a repository: a folder.
        mapfile -t files < <(compgen -d -- "$cur")
        COMPREPLY=("${files[@]}")
        compopt -o filenames 2>/dev/null
        return 0
        ;;
    --session | --runner | --plan | --change | --requirements | --round | --checkout | --branch | --issue_address | --change_address)
        return 0
        ;;
    esac

    if [[ $cur == --* ]]; then
        var=_wb_flags_$command
        COMPREPLY=($(compgen -W "${!var-}" -- "$cur"))
        return 0
    fi

    if [[ $cur == -* && $cur != --* ]]; then
        var=_wb_short_$command
        COMPREPLY=($(compgen -W "${!var-}" -- "$cur"))
        return 0
    fi

    # The words that are neither flags nor the values of flags, between the command and the cursor.
    for ((i = 2; i < COMP_CWORD; i++)); do
        word=${COMP_WORDS[i]}
        case $word in
        --change)
            changed=1
            ((i++))
            ;;
        --stage | --session | --runner | --plan | --requirements | --round | --checkout | --branch | --issue_address | --change_address)
            ((i++))
            ;;
        -F | -m | --file | --message | --name | --source | --level)
            [[ $command == add ]] && ((i++))
            ;;
        --from)
            # --from of wb add takes an adapter and a number; that of wb compare a folder.
            if [[ $command == add ]]; then ((i += 2)); else ((i++)); fi
            ;;
        --* | -q | -n | -v | -y) ;;
        *) position=$((position + 1)) ;;
        esac
    done

    # --change <n> takes the place of the plan in checkout and answer.
    case $command in
    checkout | answer) position=$((position + changed)) ;;
    esac

    case $command in
    plan)
        # The subcommands, then the plans for those that take the name of a plan (#290); the jobs of wb plan itself are
        # not offered (#365).
        case $position in
        0) COMPREPLY=($(compgen -W "list show edit remove" -- "$cur")) ;;
        1)
            case ${COMP_WORDS[2]} in
            show | edit | remove) _wb_add_plans ;;
            esac
            ;;
        esac
        ;;
    prompt | start)
        case $position in
        0) COMPREPLY=($(compgen -W "$_wb_roles" -- "$cur")) ;;
        1) _wb_add_plans ;;
        esac
        ;;
    checkout)
        # The session is the hash of a stamp: `wb log <plan> --oneline` lists them, and none is offered here.
        ((position == 0)) && _wb_add_plans
        ;;
    accept | status | answer | log)
        ((position == 0)) && _wb_add_plans
        ;;
    check)
        # The two exports of --architecture are files.
        if [[ " ${COMP_WORDS[*]:2:COMP_CWORD-2} " == *" --architecture "* ]] && ((position < 2)); then
            mapfile -t files < <(compgen -f -- "$cur")
            COMPREPLY=("${files[@]}")
            compopt -o filenames 2>/dev/null
        fi
        ;;
    view)
        case $position in
        0) _wb_add_plans ;;
        1)
            COMPREPLY=($(compgen -W "$_wb_roles" -- "$cur"))
            mapfile -t files < <(compgen -f -- "$cur")
            COMPREPLY+=("${files[@]}")
            compopt -o filenames 2>/dev/null
            ;;
        esac
        ;;
    esac
    return 0
}

complete -F _wb wb watchbill
