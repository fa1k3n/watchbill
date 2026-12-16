//! The command `wb`.

use lexopt::{Arg, Parser};
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub mod answer;
pub mod bounded;
pub mod brought;
pub mod check;
pub mod clean;
pub mod compare;
pub mod confidentiality;
pub mod detect;
pub mod doctor;
pub mod ends;
pub mod findings;
pub mod finished;
pub mod hooks;
pub mod init;
pub mod interrupt;
pub mod issue;
pub mod json;
pub mod layout;
pub mod log;
pub mod manifest;
pub mod notes;
pub mod plan;
pub mod prompt;
pub mod purpose;
pub mod push;
pub mod reach;
pub mod refusal;
pub mod rules;
pub mod session_status;
pub mod sessions;
pub mod signers;
pub mod stamps;
pub mod starter;
pub mod status;
pub mod upgrade;
pub mod view;
pub mod watchdog;
pub mod yamlfile;

mod command;
use command::accept::run_accept;
use command::answer::run_answer;
pub use command::check::check_on;
use command::check::run_check;
use command::clean::run_clean;
pub use command::color::color_is_on;
use command::compare::run_compare;
pub use command::doctor::doctor;
use command::doctor::run_doctor;
pub(crate) use command::handout::outside_the_sandbox;
pub use command::help::help_on;
use command::help::run_help;
pub use command::init::init_on;
use command::init::run_init;
use command::log::run_log;
use command::plan::run_plan;
pub use command::plan::{plan, plan_on};
pub use command::prompt::prompt;
use command::prompt::run_prompt;
pub use command::revision::revision;
use command::revision::run_revision;
use command::shared::{home_folder, old_form, STARTED};
use command::start::run_start_word;
pub use command::start::start;
pub use command::start::start_on;
pub use command::start::Machine;
use command::status::run_status;
use command::upgrade::run_upgrade;
use command::view::run_view;
pub use command::view::view_command;

/// The version of the package.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The usage of one command alone: the usage lines of `wb help <command>`, up to the first empty line.
/// `name` is the command, or the words of an error that start with it (`wb status`). A name that is
/// no command gives what `wb --help` prints.
pub(crate) fn usage_of(name: &str) -> String {
    let command = name
        .strip_prefix("wb ")
        .unwrap_or(name)
        .split_whitespace()
        .next()
        .unwrap_or("");
    match layout::help_of(command, USAGE) {
        Some(text) => {
            let alone: String = text.split_inclusive('\n').take_while(|line| *line != "\n").collect();
            if alone.is_empty() {
                text
            } else {
                alone
            }
        }
        None => layout::help(),
    }
}

/// The whole usage of every command, which `wb help <command>` reads and `wb help` prints. An error
/// after a wrong use prints the usage of one command alone (`usage_of`), never this. The words are
/// those of the Python `wb`.
pub const USAGE: &str = "usage:
  wb init [--yes | -y] [-q | --quiet]
  wb check [-v | --verbose] [-q | --quiet]
  wb doctor [-v | --verbose] [--color[=<when>]] [-q | --quiet]
  wb upgrade [--dry-run | -n] [-v | --verbose] [-q | --quiet]
  wb plan -b <plan> (-F <file> | -m <text>... | --from <adapter> <number>)
            [--source <address>] [--level <level>]
            [-v | --verbose] [-q | --quiet]
            -F is --file and -m is --message
            or list [-q | --quiet]
            or show <plan> [-q | --quiet]
            or edit <plan> [-q | --quiet]
            or remove <plan> [-q | --quiet]
  wb accept <plan> [--no-commit | -n] [-q | --quiet]
            [-v | --verbose]
  wb start <role> [<plan>] [--runner <name>] [--prompt] [--ignore-local] [--ignore-kept]
            [--ignore-held] [--ignore-no-must] [--unattended]
            [-n | --dry-run [--format json]] [-v | --verbose] [-q | --quiet]
            [the options of prompt]
            or <role> <plan> --take-back
            or <plan> (-n | --dry-run) --format json
            or --list [-v | --verbose]
  wb status [<plan>] [--stage <word>]
            [-s | --short | --porcelain | --format json]
            [--color[=<when>]] [-q | --quiet]
            or --session <hash> [-q | --quiet]
  wb view <plan> (<role> [--in | --out] | <path>) [-q | --quiet]
  wb log <plan> [--oneline] [-q | --quiet]
  wb answer <plan> [--show] [--details] [-q | --quiet]
            or <plan> [--suggested] [<question> <answer>]... [-q | --quiet]
            or <plan> --amend (<question> <answer>)... [-q | --quiet]
  wb clean [--dry-run | -n] [<view>]
            [-q | --quiet]
  wb prompt <role> [<plan>] [--plan <text>] [--change <text>]
            [--requirements <text>] [--round <text>] [--checkout <text>]
            [--branch <text>] [--issue_address <text>]
            [--change_address <text>] [--classed <text>]
            [--classed_touched <text>] [--description <text>]
            [--brought <text>] [--questions <text>]
            [--change_comment <text>] [--needs_person <text>]
            [--runner <name>] [--parts] [--stamp] [--show-origin] [-q | --quiet]
  wb revision [-q | --quiet]
  wb compare [--from <path>] <revision> <revision> [-q | --quiet]
  wb --version

  init      set Watchbill up in the git repository of this folder: propose what
            the repository says about itself (its name, the git server of
            origin, a folder of requirements, the CI driver), ask one line per
            answer, show the file and write .watchbill/watchbill.yml at the
            root of the repository. --yes (-y) takes what it found and asks
            nothing. A file that is already there is never changed. -q
            (--quiet) leaves out the lines that confirm what was written, and
            not what it says before it writes or the advice after
  check     say whether the repository still is at the revision it is pinned to:
            each file under .watchbill/revision/ against the manifest, the
            manifest against the revision line of watchbill.yml, and that
            revision against the installed wb, and the project text for a
            placeholder the revision does not know. Ends with 0 when all of it
            holds, and says nothing then; -v (--verbose) says one line. Ends
            with 1 when something differs, and says each difference. Writes
            nothing. -q (--quiet) leaves out the line -v says, and no
            difference
  doctor    say what on this machine Watchbill needs, one line to a check, each
            ok, warning or fault: bubblewrap and user namespaces, git, the
            tools the patterns of watchbill.yml call, the organisation's file
            and its default runner, each bind of that runner, each hook of the
            runner's settings whose program the sandbox does not hold, each
            endpoint of the runner's reach, whether each runner has
            unattended (and, for the default runner, its program where it is
            not that of start), the command needs run once, and the ports
            that listen on this machine. A session in a view has a
            network of its own and reaches only the endpoints of reach,
            through the proxy of wb: an endpoint on this machine, and a port
            whose number reach names, are warnings, as wb cannot tell whether
            it has a login. A runner with no reach is a fault: it is not set up
            for a session in a view, and wb start refuses it; reach: [] says
            on purpose that a session reaches no network. It reads only and
            asks nothing of the network. Ends with 0 when no check is a
            fault, 1 when one is, and then says how many faults and warnings.
            No ok line is printed unless -v (--verbose) is given; a warning
            and a fault always are. -q (--quiet) leaves out the ok lines, -v
            or not, and not a warning or a fault. --color[=<when>], as wb
            status takes it (always, never or auto, the default: only on a
            terminal, with NO_COLOR not set or empty and TERM not dumb),
            colours the word ok green, warning yellow and fault red, and the
            closing line red; the rest of each line is as before
  upgrade   pin the repository to the installed revision: copy its files over
            .watchbill/revision/, removing those it does not have, and its
            manifest to .watchbill/revision.sha256, set the lines watchbill:
            and revision: of watchbill.yml, and add each pattern the installed
            wb init would write that the file lacks, with tests: [tests] where
            the file has no tests and HEAD holds that folder; no other line is
            changed. It puts the fetch line of the plans,
            +refs/watchbill/plans/*, in place of
            +refs/watchbill/*:refs/watchbill/* of 0.12.0, and says so,
            and says on standard error, by kind, how many files and refs of
            before are there that wb reads no more, with what to do, and
            changes none; -v (--verbose) names each with its own command, and
            says both revisions whole.
            It says each write first, then writes, runs the check of wb check
            and says the command that commits the change: it commits nothing.
            Last, it says where no key of .watchbill/signers on the default
            branch holds the role unattended, with how to grant it, and grants
            nothing.
            --dry-run (-n) says the same and writes nothing. Ends with 0 when it is
            done and the check holds, or there is nothing to do; 1 when it is
            refused (a change under .watchbill/ that is not committed, an
            installed version older than the pinned one) or the check does not
            hold; 2 when it was used wrongly or the repository is not set up.
            -q (--quiet) leaves out the lines that confirm the writes, the
            line that says there is nothing to do and the lines of the role
            unattended, and not what it says before it writes, a refusal, a
            difference of the check, or that nothing is committed
  plan      group jobs into a plan, the unit of work (docs/revision.md,
            point 15). A job is taken in only into a plan: wb plan -b <name>
            takes a text into the plan by an intake, the text given by exactly
            one of -F <file>, -m <text>... and --from <adapter> <number>, with
            --source <address> and --level <level>; -v (--verbose) says first
            what it writes, with the hash of the job; -n, -F -, -a and a job
            named are used wrongly
            beside it, as is a text with no -b, and wb plan with no text is
            used wrongly. -b <name> (--name) names the
            plan, as its branch is made from it: the name is written once, as
            the trailer Name: of the plan's first commit, and a later -b <name>
            takes the text into the one plan whose first commit names it, after
            its jobs; where two do, it ends with 1 and names each. A plan is
            named by the hash of its first commit, shown by its first 12 hex
            digits and named by a prefix of 7 or more that one ref of a plan
            alone has; its name names it to wb plan -b alone. A plan is not
            named list, show, edit or remove, nor by 7 or more hex digits and
            nothing else. A job is in one plan at a time: the text of a job of
            another plan that is not removed is refused, naming that plan. The
            plan is the ref refs/watchbill/plans/<hash>, one signed commit to a
            job, an intake, whose tree holds the text of each job of the plan
            under jobs/<hash> and nothing else; the first has no parent. A plan
            of the old form, whose tip holds plan.yml, is refused by name. It
            pushes the intake to origin with no force, then writes the ref,
            says one line, plan <name> (<short>): <n> jobs, with its source and
            whether it is pushed, and starts nothing; with no remote
            at all it names git push origin refs/watchbill/plans/<hash>. Where
            origin holds a commit on the ref that the repository does not, it
            writes nothing, names git fetch origin and the same command again,
            and ends with 1; where the push fails otherwise the intake stays,
            it names that command and ends with 1. The intake is one commit on
            refs/watchbill/plans/<hash>, signed by a key with the role accept,
            whose tree holds what the tip held and the text at jobs/<hash>, and
            whose message ends with the trailers Source: (the --source address,
            or none), Level: and, for --from, From: <adapter> <number>, with
            Source: none. A name that no plan's first commit holds opens a new
            plan, whose first commit is the intake. The same text again, from
            another source or at another level, is a second intake of the same
            job: the plan's jobs stay as they are, it says that the text is a
            job of the plan already, and the job's level is the most
            restrictive of its intakes; from the same source at the same level
            it writes nothing. An intake after the acceptance of the plan's file
            voids it. wb plan and wb plan show print the source of a job of
            --from as its adapter and number. wb add and wb rm, and the jobs
            they kept under refs/watchbill/jobs/, are gone since 0.14.0 (#655):
            wb status lists such a ref under Not read and says how to take its
            text into a plan. wb plan list prints each plan once, by its
            hash, one to a line, and nothing else; a plan removed is not listed,
            and a ref under refs/watchbill/plans/ that is not a plan, a
            symbolic ref or a copy of another plan's ref, is passed over and
            said on standard error. A plan whose tip says removed, on a
            ref that is not as wb writes it, is said on standard error as
            unknown. wb plan show <plan> prints each job of the plan with its
            hash, its source, whether its text is kept, its level, who
            added it and when, then the plan's file .watchbill/plans/<plan>.yml,
            read from the plan's ref, where it lives as file.yml, never from a
            branch or the working tree, and its state: no file (no planner round has
            written it), written, stale (<job> changed) where a job was added,
            edited or taken out after the last planner round, accepted by whom
            and when, or not accepted with the reason where the signed tag of an
            acceptance does not check, the file changed after it, or a planner
            round came after it; the planner's stamps are read from the plan's
            ref. Where the tip of a ref that is not as wb writes it says the plan
            is removed, it prints the plan's name, the line that names the first
            commit that is not as wb writes it, and state: unknown, and ends with
            0 as it does for a bad ref with a live plan. A [stamp] planner after
            the acceptance's tag on the plan's ref voids it; a stamp that a
            [revert] took back counts for nothing. wb plan edit <plan> opens the
            plan's file in the editor git would use (GIT_EDITOR, core.editor,
            VISUAL, EDITOR), whatever branch is checked out, as a copy of the
            file on the plan's ref, and commits it there as [edit] <plan>,
            signed by the person with the role accept, leaving the branch and the
            working tree as they were;
            where nothing changed it commits nothing, and where the editor fails,
            the file no longer holds its form or names another plan, it commits
            nothing, keeps the edited copy and says where. wb plan remove <plan> adds a commit with
            the marker removed after the plan's, moves its ref there, pushes
            it to origin as wb plan -b does, and rewrites nothing; the name stays taken, and its jobs may be planned
            again. It says first which rounds stop counting and which count
            again. It is refused while the plan's branch holds work the default
            branch does not, or this machine keeps a view of it with work not
            taken back. wb plan accept is no longer known: wb accept accepts the
            plan's file. A ref of 0.12.0, refs/watchbill/<name> with job.yml and
            sources/, is read no more. Ends with 0 when it is done or
            nothing changes, 1 when it is refused, 2 when it was used wrongly or
            the repository is not set up. -q (--quiet) leaves out the lines that
            confirm what a subcommand wrote and the lines that say there is
            nothing to do, and not what it says before it writes, a refusal,
            that an acceptance holds no longer, or what list and show print
  prompt    print the prompt of a role on standard output and nothing else: the
            role's text of the pinned revision with each placeholder filled
            from the option of its name, such as --plan for {plan}, then the
            project's own text. The plan is the word after the role, or
            --plan. What no option gives is taken from the repository and
            watchbill.yml: the checkout, the branch, the two addresses and
            the requirements; an option always wins. It runs the check of wb
            check first and prints nothing when that fails. --parts prints
            the path and the SHA-256 of each part, in the form sha256sum
            prints, in place of the text.
            --stamp prints, in place of the text, what the assignment is: the
            role, its model and effort, the runner, the version and revision,
            the plan, the change, the round, the branch, the checkout, the
            time, and each part as --parts gives it. Not with --parts.
            --show-origin prints the whole prompt as it is, and before each
            part a line that says its kind (revision, plan, project), its
            path, where it was read from and its hash, the hash of its part
            line of the stamp. Below that line stands one line for each
            placeholder the part holds, and where its value came from. Not
            with --parts or --stamp.
            --runner names the runner the prompt is handed to. The planner
            needs it, and is handed out only to a runner that
            /etc/watchbill/organisation.yml clears for the planner up to the
            level of the repository, the line confidentiality: of
            watchbill.yml. Its stamp then has the model and effort of that
            file, and --parts adds the level and the runner. Ends with 0 when
            the prompt is printed, 1 when it is refused, 2 when it was used
            wrongly or the repository is not set up. Writes nothing. -q
            (--quiet) is taken and changes nothing: what it prints is what a
            script reads
  start     start a session of one role, planner, tester, coder, reviewer or
            fixer: the role is the word after start. The plan is needed by
            all but the reviewer and the fixer, which may be given --change
            and no plan. A plan is made only by wb plan -b: a word that names
            no plan, the number of an issue too, is refused with 1 before
            anything is said or written, and where it is the hash of a job its
            plan is named. A role named as it was until 0.13.0 (build, review,
            fix) is used wrongly, and the new name is said. It checks what
            prompt checks, that the fixer follows the reviewer, that no
            classed code is in its way (classed: of
            watchbill.yml), that the runner has start in the organisation's
            file, and that standard input and output are a terminal; then
            write the stamp of a plan as a commit on refs/watchbill/plans/<plan>,
            signed by a key of .watchbill/signers with start (refused where
            the default branch has no list, or one with no key line), and push
            it to origin with no force: a push refused as not a
            fast-forward ends with 1 and starts nothing, and with no origin
            the stamp stays local, said. Its copy is posted by
            issue_comment of watchbill.yml where it is there, but for a plan,
            which posts nothing (a reviewer or a fixer of a change with no plan
            posts the stamp by change_comment),
            and the runner's start is run in the root of the checkout. The
            runner is --runner, or the organisation's default. The round is
            worked out from the stamp commits on the plan's ref (from
            change_comments for a change with no plan), the change from
            change_of_branch; --round and --change win. --prompt, --stamp and
            --parts print as prompt does, and post and start nothing. While
            the last stamp on the plan's ref has no end, the plan is held by
            its session: the start, of any role, ends with 1 before anything
            is posted or written. Where the session runs on this machine it
            is a limit, naming the round, its start folder and since when;
            else it is a guard, saying that the round was cut off here or runs
            on another machine and naming wb start <role> <plan> --take-back
            with the role of that stamp, and --ignore-held goes on without it.
            --ignore-kept passes neither. A fixer of a plan whose reviewer's
            round left no finding of the level must or open, as its comment
            on the change says, is a guard: it stops the start with 1 before
            anything is posted, as there is nothing to fix and a person merges
            the change;
            --ignore-no-must starts it all the same. A view
            of the plan kept with work not taken back, from any role, stops the
            start with 1 before anything is posted; --ignore-kept goes on
            without it, and the stamp says so. The commits of the session come
            back onto the branch of the stamp, made where it is not there.
            The view is made from that branch, or from the default branch
            before it is there, whatever branch is checked out: the person
            never has to check out the plan's branch, and may, to look at or
            change the work. Only where it is checked out are its local
            changes looked at, and a commit that comes back moves the
            working tree too, or is refused with 1 where a local change is
            in the way. After the fixer, before any of its commits comes back,
            and at a take-back of its view: every commit is a fixup of a
            finding of its round, fixup: <plan>.review.f<n>, every finding
            has a fixup that changes a file or a reason, <plan>.review.f<n>:
            reason: <words>, in its answers; else the round is refused with
            1, nothing comes back, the view is kept, nothing is pushed and its
            answers are not posted. After the coder or the fixer, and at a
            take-back of its view, a commit that changes, adds over or
            deletes a path that a commit of the tester changed, or a path
            under tests of watchbill.yml that the branch held when the session
            started, is refused with 1, as a path outside changes is, whatever
            a finding says; a new file under tests comes back. A file of a fixup that its finding does not name
            is named in its answers, which for a plan are a signed commit on
            refs/watchbill/plans/<plan>, and the comment its copy. It pushes
            no branch and opens no change: after commits came back it says
            the command that pushes the branch and, after a coder, the one
            that opens the change as a draft by draft_change, and runs
            neither. --take-back, given with the role
            and the plan alone, starts and posts nothing: it says what it will
            take, then takes back the commits of the newest view of that role
            and plan that was kept, through the checks of the end of a
            session, and writes the end of the round on the plan's ref where
            it has none, end: brought, or end: interrupted where the session
            was cut off and left nothing to take; 0 when all of it is taken,
            the view removed and the end recorded, 1 when
            anything is refused or left. -n (--dry-run), given with the
            role and its plan or change, says every reason the start is
            refused, one to a line, and writes nothing: each check is made in
            the order of a start and none ends the run, a check that asks the
            network is said as not checked, and where nothing blocks the
            first line is would start <role> on <plan>; 0 when nothing
            blocks, 1 when anything does, 2 with --prompt, --stamp, --parts,
            --show-origin, --take-back, --list or -v. With --format json
            it says the same checks as one JSON line of the form start,
            format 1, for a script or an editor's extension, and <plan> -n
            --format json, with no role, says one to each role of the rule
            table, in its order; --format takes json alone and only with -n,
            and a start with no role and without it ends with 2. --list, given alone,
            prints the roles of the pinned revision that start starts, one to
            a line and nothing else. With -v (--verbose) each line adds whether the role
            runs in a view or in the whole tree, and whether the
            organisation's file clears a runner for it, for the planner a
            runner with start and planner up to the level of the repository,
            and the purpose of the role, the line purpose: of its role file.
            It says one line before the session, round <n> of <plan>, the
            runner and the model, and after it one line that names each commit
            of the round on the plan's ref, with a line for what a person must
            act on. -v (--verbose), given after the role, says also where the
            lines of the start are, the size of the view, what the session
            reaches, each commit and post before it is made, each host the
            proxy refused, and what it records on the plan's ref and posts to
            no tracker, as stamp <short> recorded on
            refs/watchbill/plans/<plan> (not posted to the tracker).
            --show-origin prints
            as prompt does. --unattended starts the session where no person
            is present: no terminal is asked for, the stamp says started:
            unattended where any other says started: person, and is signed
            by a key of .watchbill/signers with unattended, not start; it runs
            the runner's unattended in the place of its start, and is refused
            with 1 on a runner with none; with --ignore-local, --ignore-kept, --ignore-held or --ignore-no-must,
            a guard that is a person's to pass, or with --prompt, --stamp, --parts, --show-origin or
            --take-back, it ends with 2 and writes nothing. Ends with the session: 0 when
            it ended with 0, else 1; 1 when it is refused, 2 when it was used
            wrongly or the repository is not set up. -q (--quiet) leaves out
            the line of the round and those of what was written, and how to see
            what a commit changes, and not a refusal, what a person must act
            on, what is not pushed and the commands to push, or what
            --prompt, --stamp, --parts, --show-origin and --list print
  revision  print the version of the package, the hash of its revision and the
            manifest: the hash of every file the revision holds. Writes
            nothing. -q (--quiet) is taken and changes nothing: what it prints
            is what a script reads
  compare   say what changed between two revisions, each named by its version
            or its hash: one line for each file added, removed or changed, then
            a unified diff of each changed file. The installed revision is one;
            the other is that of the repository at --from, the root of a
            repository pinned to it. Ends with 0 when they are the same, 1 when
            they differ or the files of a revision are refused, 2 when a
            revision is not found or it was used wrongly. Writes nothing. -q
            (--quiet) is taken and changes nothing: what it prints is what a
            script reads
  accept    accept what waits for a person on a plan: its plan's file while it
            is written, the work once the plan is accepted and the work is
            there. The two never wait at once. It says one line for what it
            accepted, with its tag and whether it is pushed; a refusal stands
            alone and names the plan by its name.
            A plan's file lives on the plan's ref, refs/watchbill/plans/<plan>,
            as file.yml; accepting it reads it there, holds it to its form,
            refuses it while it holds a question, and signs a tag on the ref's
            commit that holds the file, with the
            SHA-256 of the file, the git user.name and user.email, the time in
            UTC and the jobs of the plan. It writes no file and commits nothing,
            so any branch may be checked out. An acceptance that holds is not
            made again. A planner round or an edit after the tag voids it, and
            --no-commit holds back the [accepted] notice. A plan's file is accepted only where
            the last planner round read every job of the plan as it is now: a
            plan that is stale ends with 1 and names wb start planner <plan>, and
            a job added, edited or taken out after an acceptance voids it.
            Accepting the work says accepted the work <short> of <plan> (not
            run: <roles>), and writes the acceptance on the plan's ref as
            [finished] <plan>, signed by the person with the role accept, with
            the head commit of the plan's branch, who and when, and its signed
            tag; nothing is committed on the branch. The branch is read
            whatever branch is checked out; where it is checked out, a file
            of the checkout that differs from its head stops the acceptance
            with 1, each named. It ends with 1 when no role has
            committed work, a question is open, a view is kept with work not taken back, or the change
            touches classed code, which needs a person as verifier. A later
            commit on the branch voids it, and an acceptance that holds is not
            made again. The plan is then done. Where nothing
            waits, it ends with 1 and says the plan's state. A name with no plan
            whose file is written by hand is accepted the same way: its file
            where it is not accepted as it stands, else the work. --no-commit
            (-n) holds back the [accepted] notice and the push of the tag of the
            file; of the work it says what it would write, and writes and pushes
            nothing, so the plan is not done. It pushes the signed tag it makes
            to origin, the tag alone and with no force, as start pushes its
            stamps; where the push fails the acceptance holds, the command that
            pushes the tag is said, and it ends with 1, and where there is no
            remote at all that command is said, with 0. A plan posts
            nothing to the tracker. Ends with 0 when it is accepted, 1 when it is
            refused, 2 when it was used wrongly or the repository is not set
            up. -q (--quiet) leaves out the line of what was accepted where its
            tag is pushed, and not the command to push, or a refusal. A plan's
            file
            that holds questions is refused in one line, with the command that
            moves the plan on: wb answer <plan> while a question is open, wb
            start planner <plan> to fold in the answers or to plan again; no
            question's text is printed. -v (--verbose) says first what it
            accepts, what it checked and the tag with its message, and names
            after the refusal the questions it counts, open or answered since
            the planner's last
            round, one to a line after a tab
  status    list the plans in the flow as git status lists files, under two
            headings by whose move it is next: Plans waiting for you (a
            question is open that was not asked back, a session ended needing a
            person, an answer waits for a person, the plan's file is to be
            accepted, or the planner is to run) and Plans in the flow (an
            agent's move). A wait from an answer that names person ends with
            that person's signed edit (wb plan edit) or acceptance (wb accept)
            of the plan's file after the answer, and with nothing else. Plans
            are in the order of their
            stage, then of their number. A line is the number, the branch, the
            open change as #<n> (change_of_branch) and a text: the
            stage word (planned, accepted, tested, built, reviewed, fixed), how
            many questions are open, the reason of a needs_person, how many
            commits are not pushed, and, where an agent moves and no session of
            the plan runs, the next round with its command, as next: coder
            round 1 (wb start coder <plan>). A plan with no plan's file has no
            line, unless a person's move is open on it, or wb has begun it, or
            commits are not pushed: it then waits under the first heading with
            no stage word. Hint lines
            in git's form, as (use \"wb answer <plan>...\" to answer its
            questions), come under the first heading, and under a kept view of
            one plan, unless status_hints: false is written in watchbill.yml. -s
            (--short) prints one line for each plan, as git status -s does: the
            stage letter (P A T B R F), the letter of why a person must move (Q
            a question, N a needs_person, W an answer, P a plan's file to
            accept, L a plan to look at), the number and the branch; a plan that
            could not be read is ** and its number. A job is in a plan, and no
            job is listed alone. A ref of 0.12.0, refs/watchbill/<name>, and a
            job of wb add before 0.14.0, refs/watchbill/jobs/<name>, which wb
            reads no more, are listed under Not read, each with how to take its
            text into a plan with wb plan -b and to delete the ref with git
            update-ref -d, or only to delete it where a plan holds its text or
            wb rm took it out. Each plan that is
            not removed is listed by its name, whatever its name,
            with its state: no file or stale (L, a person runs the planner),
            written or not accepted (P), accepted (an agent moves); <plan>
            prints it on a line plan:. --porcelain prints the same
            with no colour, for a script; of --short and --porcelain the one
            given last wins, as in git. --color[=<when>], the flag of git diff
            and git log (always, never or auto, the default: only on a terminal;
            the colour settings of git are not read) colours the lines under the
            first heading red and those under the second green, as git colours
            what is not staged and what is. A plan is in the flow when its
            branch, local or at origin, holds a commit that the default branch
            of origin does not: git alone says which, and fetches nothing. The
            stamps are the commits on the plan's ref that count. The questions
            and answers of a plan are read from its ref alone, and no
            question or answer comment of the tracker counts; no
            issue_comments is run for a plan whose ref holds a stamp, a commit
            of wb plan or a questions commit. An acceptance that a job or a
            planner round
            after it voided puts the plan back to planned. For one plan it says
            job changed where issue_text, the pattern that read its newest job,
            prints other text now: a person takes the new text into a plan with
            wb plan -b, and wb status takes nothing in. A plan whose last
            session ended
            needing a person, written as a signed commit on its ref, says needs
            a person (<role> round <n>: wb status <plan>) on its line, with no
            word of the session's, and <plan> prints waits for: person
            (<reason>) and the whole reason under Needs a person: (a reason that
            holds a character that a prompt never holds is printed nowhere, and
            the line says so); it stays until the next start of any role on the
            plan, and a questions commit, an answers commit, a flag or a comment
            does not close it. Where no question of the plan is open, it is in
            the flow instead: its line says next: <role> round <n> (wb start
            <role> <plan>), the role whose step follows the stage, with the
            round wb start gives it, never the next round of the role that
            asked, and <plan> prints the reason with no waits for: person; for
            the planner a person starts its next round, so the plan waits for
            you (L), unless
            its plan's file holds no question and is to be accepted (P). <plan>
            prints that
            plan, in the flow or not, with
            its title (issue_address), its questions open and answered, the
            findings open of its newest review and whether a fixer round came
            after it, each session (its stamp, how it ended,
            what came back), what it was worked out from, and branch: <name> at
            <head>, its branch and the commit at its head, whatever branch is
            checked out; --stage <word>
            prints the plans of that stage word only (or not read), whatever its
            case. A plan whose work is accepted, or whose change is merged, is
            done: it is not listed, and <plan> prints Done and what closed it,
            and a line accepted: for each acceptance, by its object. For one
            plan it also prints a line cut off: <role> round <n>, <folder> for
            each session whose wb ended before it did. On standard error it says
            in one line how many views are left behind on this machine (of the
            plan, for one plan), and that wb clean brings in their work or
            removes them; it reads no view to say it. It removes nothing and
            fetches nothing. A <plan> that is no plan
            here (no plan's ref and no branch of it, here or at origin) and no
            job's hash is said in one line, wb status: no plan <plan>, with 1,
            and no pattern is run. The hash of a job of a plan, whole or a
            prefix of 7 hex digits or more that one job alone has, shows the job
            as git show shows a commit (its hash, its source, the first 5 lines
            of its text and git cat-file blob <hash>, which prints it whole),
            names the plan that holds it and shows that plan; -s, --porcelain
            and --format json print nothing for a
            job and name its plan in one line on standard error, with 1. The
            standard error of a pattern is not passed on: where the pattern
            fails, its first line follows the line of wb that says so, once in a
            run.
            Ends with 0 when every plan could be read, 1 when a pattern
            failed for one (it is listed under Not read), 2 when it was used
            wrongly or the repository is not set up. Writes nothing but a
            temporary repository in $TMPDIR, removed after, where it reads a
            kept view. --session <hash>, with no plan and no --stage, prints one
            session from git alone: the lines of its stamp, Base: the commit it
            was made from, the commits its signed end names as taken back,
            newest last, Last: the newest of them, Ended: how it ended and
            Ran: how long it ran, from its signed end alone. <hash> is the
            commit of a stamp that counts, on a plan's ref, or a unique start
            of it of 12 or more hex digits. A note is not read. A hash that
            names no stamp that counts, or not one only, ends
            with 1, and fewer than 12 digits with 2. It only reads: it writes
            nothing and asks nothing of the network. -q (--quiet) is taken and
            changes nothing: what it prints is what a script reads
  view      show what a session of a role will see, before it starts. wb view
            <plan> <role> prints the paths of its view, one to a line, the
            list the start makes the view from, and nothing else. --in
            [<folder>] prints what of HEAD the view holds in the folder (the
            root when none is given), one level deep: each file in it, and
            <count><tab><folder>/ for each folder below it. --out prints the
            same for what the view leaves out. A folder is a path from the
            root, with or without a closing /. The level and the line view:
            are in wb prompt <role> <plan> --stamp.
            wb view <plan> <path> says for each role whether the path, from
            the root, is in its view: in, with the list and the line of the
            plan's file that hold it, or out, and why. A path named as a role
            is written ./<path>. Ends with 0 when the path is in the view of a
            role or the view is shown, 1 when it is in none, the folder is not
            in HEAD or the plan has no accepted, committed file, 2 when it
            was used wrongly (a file given as the folder too) or the
            repository is not set up. Writes nothing. -q (--quiet) is taken
            and changes nothing: what it prints is what a script reads
  log       show what was done to a plan, as git log shows a branch, from
            the plan's ref and git alone: wb log <plan> prints one entry for
            each commit of refs/watchbill/plans/<plan> that counts, oldest
            first. A
            stamp says its role, round, model, effort, revision and time, who
            signed it, and, from the signed end of its session alone, how the
            session ended, how long it ran and the commits taken back, which
            are no entry. The questions, the answers and a
            needs_person commit are entries that name which, or the reason; a
            [revert] marker of 0.12.0 says what it took back, and a stamp it
            took back stays and says so. The end of a session names its
            session, branch and head. A commit that does not
            count is no entry: it is said on standard error, and a plan's ref
            that is not as wb writes it prints nothing and says so, as wb
            status does. --oneline gives one line to each entry. Ends with 0
            when the history is printed, 1 when the plan has none or a commit
            did not count, 2 when it was used wrongly or the repository is not
            set up. It only reads: it writes nothing and asks nothing of the
            network or of a tracker. -q (--quiet) is taken and changes
            nothing: what it prints is what a script reads
  clean     bring in or remove what the sessions left on this machine for
            this repository. For each view kept whose session does not run,
            oldest first: where it holds a commit not taken, its session ended
            and was read, and its plan is not done, it brings in its work as the
            end of a session does: the commits onto the branch of its stamp,
            then it says the command that pushes the branch and, after the
            coder, the command that opens the change as a draft and the
            description its start kept, and runs neither. Where the round of
            the view has no end on the plan's ref, it writes it there, end:
            brought, and pushes it. A view whose work all
            came back goes. It removes the views with nothing left in them, and
            those of a plan that is done whose commits are all in the default
            branch, and keeps the others. Then it removes the start folder of
            each plan of this repository that is done, unless its session runs
            or its view is kept. It says first, on standard output, one to a
            line, Bringing in <folder>: <what it holds>, Removing <folder> or
            Keeping <folder>: <why>, and Brought in <k> commits from <folder>
            onto <branch> after a bring-in. --dry-run (-n) says Would bring in,
            Would write the end of and Would remove, and changes nothing. <view>, the name of the
            folder of a view or its whole path, as wb clean -n prints it,
            removes that view although work is left in it, and says first each
            commit (20 at most) and each path (20 at most) it loses. Naming a
            view is the one waiver of the work left in it. A view that git
            could not read, or whose session runs, is never removed, named or
            not, and one cut off is never brought in. It never removes the
            checkout or a branch. Ends with 0 when it is done or there is
            nothing to do, 1 when a view could not be brought in or a named
            view is not removed, 2 when it was used wrongly or this folder is
            not in a git repository. -q (--quiet) leaves out the Keeping and
            Brought in lines, and not Bringing in, Removing or Would remove,
            which it says before it writes
  answer    answer the open questions of a plan: wb answer <plan> reads
            the questions from the plan's ref alone (none is open before
            the first questions commit, and none is read from the tracker),
            shows each open question, one at a time, without its details,
            and asks: Enter takes the suggestion, a number takes that choice,
            other text is the answer in words; a number that is not a choice
            is asked again. d shows the details and asks again. ? and words
            ask the role that asked back, in place of an answer: the question
            stays open, and the role asks it again in its next round. A
            question that is not in the form (no Decide: or no Why it comes
            up:) is shown whole, and it is said. --details shows the details
            with each question, also with --show, and ends with 2 with an
            answer, --suggested or --amend. Then it says what it will write.
            It writes one
            commit per role on refs/watchbill/plans/<plan>,
            signed with a key of .watchbill/signers that holds the role
            answer, and pushes it; it runs no pattern of watchbill.yml and
            posts nothing.
            Nothing is written before every question is answered or asked
            back, and nothing after Ctrl-C. --suggested takes every
            suggestion and names the questions with none. --show prints every
            open question, as it is laid out when asked, to standard
            output, and asks nothing, writes nothing and ends with 0; it takes
            no --suggested and no answer. <question> <answer>, as
            tester.q1 2 (q1 for the planner), answers a question
            without asking, and the pairs repeat; with --suggested the
            suggestion is taken for every question they do not answer.
            One commit per role is written, or none when a pair is wrong
            (a question not open, a number not a choice: 1); a question
            named twice ends with 2. It never changes the
            plan's file: where an answer does, it says so. Ends with 0 when
            the answers are written or no question is open, 1 when
            it was refused (also where the ref is not as wb writes it, or no
            key holds the role answer) or the input ended, 2 when it was used
            wrongly or the repository is not set up. -q (--quiet) leaves out
            the line that says the answers are written and the line that says
            no question is open, and not what it will write, a question or a
            refusal
";

/// Runs a command so that a fault in `wb` itself is not shown as a panic: the hook prints nothing,
/// and a panic that is caught ends the command with 1 (it did not hold) and one line on `err`.
/// `main` runs every command through it. The body is a parameter so that a test can make it panic.
pub fn guarded(body: impl FnOnce() -> i32, err: &mut dyn Write) -> i32 {
    std::panic::set_hook(Box::new(|_| {}));
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
        Ok(code) => code,
        // In a test build a 1 neither said nor marked (#180) ends the program with no status, so no test passes it.
        Err(payload) if cfg!(debug_assertions) && payload.downcast_ref::<&str>() == Some(&refusal::FAULT) => {
            std::process::abort()
        }
        Err(_) => {
            let _ = writeln!(
                err,
                "wb: an internal error. This is a fault in wb, not in what it was given."
            );
            // not a refusal: a fault in wb itself, after the command; `refusal::ended` is not reached.
            1
        }
    }
}

/// A word of the command line as text. What is not UTF-8 is written as the Python `wb` writes
/// it: each byte that is not part of a character as `\udcXX`.
pub fn word(bytes: &[u8]) -> String {
    let mut text = String::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                text.push_str(valid);
                break;
            }
            Err(error) => {
                let (valid, after) = rest.split_at(error.valid_up_to());
                text.push_str(std::str::from_utf8(valid).unwrap_or(""));
                text.push_str(&format!("\\udc{:02x}", after[0]));
                rest = &after[1..];
            }
        }
    }
    text
}

/// A word of the command line as `lexopt` read it, held apart from the parser.
enum Word {
    Short(char),
    Long(String),
    Value(OsString),
}

/// The next option or word. An option given a value it does not take, as `--yes=x` or `-y=x`, is
/// refused here, and the error is the word to name: the option with its value.
fn next(parser: &mut Parser) -> Result<Option<Word>, String> {
    match parser.next() {
        Ok(None) => Ok(None),
        Ok(Some(Arg::Short(option))) => Ok(Some(Word::Short(option))),
        Ok(Some(Arg::Long(option))) => Ok(Some(Word::Long(option.to_string()))),
        Ok(Some(Arg::Value(value))) => Ok(Some(Word::Value(value))),
        Err(lexopt::Error::UnexpectedValue { option, value }) => Err(format!("{}={}", option, word(value.as_bytes()))),
        // `next` of lexopt 0.3 gives no other error. Were a later one to, the text of `lexopt` is
        // not shown: the word is named empty and the command is still refused with 2.
        Err(_) => Err(String::new()),
    }
}

/// A word a command does not take, as `wb` names it: an option alone, with the value written
/// after it, and a value as it was given.
fn named(found: Word, parser: &mut Parser) -> String {
    match found {
        // `-x=1`: the value is named with the option. Otherwise what follows `-x` in the word is
        // other options, and the first that is not known is named alone.
        Word::Short(option) => match parser.next() {
            Err(lexopt::Error::UnexpectedValue { value, .. }) => format!("-{}={}", option, word(value.as_bytes())),
            _ => format!("-{}", option),
        },
        Word::Long(option) => match parser.optional_value() {
            Some(value) => format!("--{}={}", option, word(value.as_bytes())),
            None => format!("--{}", option),
        },
        Word::Value(value) => word(value.as_bytes()),
    }
}

/// What `quiet_of` made of a word.
enum Quiet {
    /// The word is not `-q` or `--quiet`.
    Not,
    /// The word is `-q` or `--quiet`, the first of it: the command is quiet.
    Taken,
    /// The word is `-q` or `--quiet` again: what to say of it, which names the form that was typed.
    Twice(String),
}

/// `-q` and `--quiet` (#285), read once for every command: the one place that says which words they are. The first
/// makes the command quiet (`refusal::quiet`): it leaves out the lines that only confirm what was done or say there
/// was nothing to do, through `refusal::inform`, and never a refusal, a warning, what it says before it writes, a
/// command a person has to run, or the output a script reads. `given` is the form that was given first, if any.
fn quiet_of(found: &Word, given: &mut Option<&'static str>) -> Quiet {
    let form = match found {
        Word::Short('q') => "-q",
        Word::Long(option) if option == "quiet" => "--quiet",
        _ => return Quiet::Not,
    };
    match *given {
        Some(first) if first == form => Quiet::Twice(format!("'{}' is given twice", form)),
        Some(_) => Quiet::Twice("'-q' and '--quiet' are both given".to_string()),
        None => {
            *given = Some(form);
            refusal::set_quiet();
            Quiet::Taken
        }
    }
}

/// Runs `wb` with the words after its name and returns the exit status:
/// 0 it holds or it is done, 1 it does not hold or it was refused, 2 it was used wrongly.
/// Every command's status passes `refusal::ended` (#180).
pub fn run(args: &[OsString], input: &mut dyn BufRead, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    refusal::begin();
    let code = run_command(args, input, out, err);
    refusal::ended(code, err)
}

fn run_command(args: &[OsString], input: &mut dyn BufRead, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // A failed write, such as a closed pipe, does not change what the command ended with.
    let mut parser = Parser::from_args(args.iter().cloned());
    // The first word is the command. `-h` and `-v` are taken only alone, so an option there that is
    // not taken was the whole first word, and it is named as it was given.
    let first = || word(args.first().map(|arg| arg.as_bytes()).unwrap_or_default());
    let command = match next(&mut parser) {
        Ok(None) => {
            let _ = out.write_all(layout::help().as_bytes());
            return 2;
        }
        Ok(Some(Word::Short('h'))) if parser.optional_value().is_none() => "help".to_string(),
        Ok(Some(Word::Long(option))) if option == "help" && parser.optional_value().is_none() => "help".to_string(),
        Ok(Some(Word::Short('v'))) if parser.optional_value().is_none() => "version".to_string(),
        Ok(Some(Word::Long(option))) if option == "version" && parser.optional_value().is_none() => {
            "version".to_string()
        }
        Ok(Some(Word::Value(value))) => match value.to_str() {
            Some(name)
                if name == "help"
                    || layout::is_command(name)
                    || layout::gone(name).is_some()
                    || STARTED.contains(&name) =>
            {
                name.to_string()
            }
            _ => {
                let _ = write!(err, "wb: no command '{}'\n\n{}", word(value.as_bytes()), layout::help());
                return 2;
            }
        },
        _ => {
            let _ = write!(err, "wb: no command '{}'\n\n{}", first(), layout::help());
            return 2;
        }
    };
    // `--help` and `-h` are the command `help`, so a word after them is read as `wb help` reads it
    // (`wb -h init` prints the help of `init`, as git does), and one that is not a command ends with 2.
    // Words after `--version` change nothing.
    match command.as_str() {
        "help" => run_help(
            &mut parser,
            None,
            Path::new(confidentiality::ORGANISATION_FILE),
            out,
            err,
        ),
        name if layout::planned(name).is_some() => {
            let _ = writeln!(err, "{}", layout::planned(name).unwrap_or_default());
            2
        }
        // A command that is gone is used wrongly, whatever words follow it, and names what takes its place (#655).
        name if layout::gone(name).is_some() => {
            let _ = writeln!(err, "wb {}: {}", name, layout::gone(name).unwrap_or_default());
            2
        }
        "version" => {
            let _ = writeln!(out, "{}", VERSION);
            0
        }
        "init" => run_init(&mut parser, None, input, out, err),
        "check" => run_check(&mut parser, None, out, err),
        "doctor" => {
            let home = home_folder();
            let path = std::env::var_os("PATH");
            let host = doctor::Host {
                organisation: Path::new(confidentiality::ORGANISATION_FILE),
                sandbox: Path::new(view::BWRAP),
                home: home.as_deref(),
                path: path.as_deref(),
                net: Path::new(doctor::NET),
            };
            run_doctor(&mut parser, None, &host, out, err)
        }
        "upgrade" => run_upgrade(&mut parser, out, err),
        "prompt" => run_prompt(
            &mut parser,
            None,
            Path::new(confidentiality::ORGANISATION_FILE),
            out,
            err,
        ),
        "plan" => run_plan(
            &mut parser,
            None,
            Path::new(confidentiality::ORGANISATION_FILE),
            out,
            err,
        ),
        "accept" => run_accept(&mut parser, out, err),
        "status" => run_status(&mut parser, out, err),
        "log" => run_log(&mut parser, out, err),
        "view" => run_view(
            &mut parser,
            None,
            Path::new(confidentiality::ORGANISATION_FILE),
            out,
            err,
        ),
        "clean" => run_clean(&mut parser, out, err),
        "answer" => run_answer(&mut parser, input, out, err),
        "start" => {
            use std::io::IsTerminal;
            let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
            let state = sessions::state_folder();
            let home = home_folder();
            let machine = Machine {
                organisation: Path::new(confidentiality::ORGANISATION_FILE),
                terminal,
                state: state.as_deref(),
                sandbox: Path::new(view::BWRAP),
                home: home.as_deref(),
            };
            run_start_word(&mut parser, None, &machine, out, err)
        }
        // `wb <role>` was the form before `wb start <role>` (#175).
        _ if STARTED.contains(&command.as_str()) => old_form(args, err),
        "revision" => run_revision(&mut parser, Path::new(manifest::PACKAGE_FOLDER), out, err),
        "compare" => run_compare(&mut parser, Path::new(manifest::PACKAGE_FOLDER), out, err),
        // A command of the layout that left `layout::PLANNED` and has no arm yet is refused, not run as another.
        other => {
            let _ = writeln!(err, "wb: the command '{}' has no arm in the dispatch", other);
            2
        }
    }
}

/// The commands of the layout that are built, each with an arm in `run`. A test holds that it is the
/// layout without `layout::PLANNED`, so a piece that builds a command adds it here with its arm.
pub const ARMS: [&str; 15] = [
    "init", "check", "doctor", "upgrade", "plan", "accept", "start", "status", "view", "log", "answer", "clean",
    "prompt", "revision", "compare",
];

/// Records the form of a flag that is given once, as `-s` or `--short`: twice, or both, is used wrongly.
fn given_once(given: &mut Option<&'static str>, form: &'static str) -> Result<(), String> {
    match *given {
        Some(first) if first == form => Err(format!("'{}' is given twice", form)),
        Some(_) => Err("'-s' and '--short' are both given".to_string()),
        None => {
            *given = Some(form);
            Ok(())
        }
    }
}

/// The repository root of `folder`, or of the folder `wb` runs in: for a command that says its own refusal.
fn root_for(name: &str, folder: Option<&Path>, err: &mut dyn Write) -> Result<String, i32> {
    let found = match folder {
        None => init::repository_root(None),
        Some(folder) => init::repository_root_of(folder),
    };
    match found {
        Err(why) => {
            let _ = writeln!(err, "{}: {}.", name, why);
            Err(2)
        }
        Ok(None) => {
            let _ = writeln!(
                err,
                "{}: this folder is not in a git repository. Watchbill is set up in one.",
                name
            );
            Err(2)
        }
        Ok(Some(root)) => Ok(root),
    }
}
