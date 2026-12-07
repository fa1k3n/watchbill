//! The command `wb`.

use lexopt::{Arg, Parser};
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub mod answer;
pub mod architecture;
pub mod bounded;
pub mod brought;
pub mod check;
pub mod checkout;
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
pub mod job;
pub mod json;
pub mod kept;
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
pub mod style;
pub mod survey;
pub mod upgrade;
pub mod view;
pub mod watchdog;
mod word;
pub mod yamlfile;

mod command;
use command::accept::run_accept;
pub use command::add::add;
use command::add::run_add;
use command::answer::run_answer;
pub use command::check::check_on;
use command::check::run_check;
use command::checkout::run_checkout;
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
pub(crate) use command::prepared::resolve_binds;
pub use command::prompt::prompt;
use command::prompt::run_prompt;
pub use command::revision::revision;
use command::revision::run_revision;
pub use command::rm::rm;
use command::rm::run_rm;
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
            or --survey [--runner <name>] [-q | --quiet]
  wb check [-v | --verbose] [-q | --quiet]
            or --architecture <base> <head>
  wb doctor [-v | --verbose] [--color[=<when>]] [-q | --quiet]
  wb upgrade [--dry-run | -n] [-q | --quiet]
  wb add (-F <file> | -m <text>... | --from <adapter> <number>) [--name <name>]
            [--source <address>] [--level <level>] [--hash-only]
            [--dry-run | -n] [-q | --quiet]
            -F is --file and -m is --message
            or (-e | --edit) <job> [-q | --quiet]
  wb rm <job> [-q | --quiet]
  wb plan (-a | --all | <job>...) [-b <name> | --name <name>] [--dry-run | -n]
            [-q | --quiet]
            or list [-q | --quiet]
            or show <plan> [-q | --quiet]
            or edit <plan> [-q | --quiet]
            or remove <plan> [-q | --quiet]
  wb accept <plan> [--no-commit | -n] [-q | --quiet]
  wb start <role> [<plan>] [--runner <name>] [--prompt] [--ignore-local] [--ignore-kept]
            [--no-push] [-n | --dry-run] [-q | --quiet]
            [the options of prompt]
            or <role> <plan> --take-back
            or --list [-v | --verbose]
  wb status [<plan>] [--stage <word>]
            [-s | --short | --porcelain | --format json]
            [--color[=<when>]] [-q | --quiet]
            or --session <hash> [-q | --quiet]
  wb view <plan> (<role> [--in | --out] | <path>) [-q | --quiet]
            or --kept [<plan>] [-v | --verbose]
  wb log <plan> [--oneline] [-q | --quiet]
  wb answer (<plan> | --change <n>) [--show | [--suggested] [<question> <answer>]...]
            [-q | --quiet]
            or <plan> --amend (<question> <answer>)... [-q | --quiet]
  wb checkout (<plan> <session> | --change <n> <role>.<round>) [-q | --quiet]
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
            nothing. A file that is already there is never changed. It also
            writes .watchbill/project/all.md, the project's style files and
            the facts of its code as HEAD has them, where HEAD gives any. Where
            no runner of the organisation's file is marked local: true, it
            says so on standard error. --survey drafts
            .watchbill/project/style.md (naming, comments, errors) by a
            session on a local runner (--runner, else the default), in a view
            of HEAD that is read-only but .watchbill/project/, and with a
            network of its own; it takes back that file alone and commits
            nothing. -q (--quiet) leaves out the lines that confirm what was
            written, and not what it says before it writes or the advice after
  check     say whether the repository still is at the revision it is pinned to:
            each file under .watchbill/revision/ against the manifest, the
            manifest against the revision line of watchbill.yml, and that
            revision against the installed wb, and the project text for a
            placeholder the revision does not know. Ends with 0 when all of it
            holds, and says nothing then; -v (--verbose) says one line. Ends
            with 1 when something differs, and says each difference. Writes
            nothing. -q (--quiet) leaves out the line -v says, and no
            difference. --architecture compares the model of watchbill in two
            exports of LikeC4 (likec4 export json --skip-layout), of the base
            and of the head, and says what differs, its contracts apart, and
            the hash of the head's model. Where they differ, it ends with 0
            only where docs/architecture/APPROVED at HEAD holds that hash and
            the last commit that changed it is signed by a key with the role
            architecture of .watchbill/signers of the default branch
  doctor    say what on this machine Watchbill needs, one line to a check, each
            ok, warning or fault: bubblewrap and user namespaces, git, the
            tools the patterns of watchbill.yml call, the organisation's file
            and its default runner, each bind of that runner, each hook of the
            runner's settings whose program the sandbox does not hold, each
            endpoint of the runner's reach, the command needs run once, and
            the ports that listen on this machine. A session in a view has a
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
            wb init would write that the file lacks; no other line is changed.
            It puts the fetch line of the plans, +refs/watchbill/plans/*, in
            place of +refs/watchbill/*:refs/watchbill/* of 0.12.0, and says so,
            and names on standard error each ref of 0.12.0 under
            refs/watchbill/, which wb reads no more, and changes none.
            It says each write first, then writes, runs the check of wb check
            and says the command that commits the change: it commits nothing.
            --dry-run (-n) says the same and writes nothing. Ends with 0 when it is
            done and the check holds, or there is nothing to do; 1 when it is
            refused (a change under .watchbill/ that is not committed, an
            installed version older than the pinned one) or the check does not
            hold; 2 when it was used wrongly or the repository is not set up.
            -q (--quiet) leaves out the lines that confirm the writes and the
            line that says there is nothing to do, and not what it says before
            it writes, a refusal, a difference of the check, or that nothing
            is committed
  add       take a job in: a text of what is to be built, kept in git
            (docs/revision.md, point 15), as git add takes content in. Its text
            is given in one of three ways: -F <file>, where -F - reads standard
            input, a pipe or a here-document; -m <text>, which may be given more
            than once and is joined and cleaned up of whitespace as git commit
            -m does it; or --from <adapter> <number>, which runs the pattern
            issue_text of watchbill.yml where its tracker: is the adapter, and
            keeps the adapter and the number as the source. -F is --file and -m
            is --message, as in git. A word on its own, as wb add 14, is used
            wrongly: a number of the tracker is taken in with --from. A file is
            read only where it is a plain file of 1 MiB or less, and a text that
            is empty or not UTF-8 is refused. The text is stored as a git blob
            under its hash, and the job is named by its hash: the ref
            refs/watchbill/jobs/<hash>, a signed commit whose tree holds job.yml
            and the text. job.yml holds the hash, --source <address> or none,
            for --from the adapter and the number as from:, the level, the git
            identity of the person and the time. --name
            <name> names the job by that name too, the ref
            refs/watchbill/jobs/<name>. A name may hold /; a name that git
            check-ref-format refuses, one that meets another as a folder, one
            that is taken, and one of which a part between / is 7 or more hex
            digits and nothing else, which would read as a hash, are refused,
            as is a text whose hash meets a ref there as a folder. A job is
            named by its name, its whole hash, or a prefix of 7 hex digits or
            more that one job alone has, and shown by its name or its first 12
            hex digits; a prefix that several jobs have is refused, and they are
            listed. The same text again changes nothing and names the job; with
            another --name it is refused. The text of a job taken out is
            refused. --level <level> is a level of the organisation's file no
            higher than the repository's, which is taken when none is given.
            --hash-only keeps the hash and the source and not the text, where
            the organisation's file allows it with jobs: hash_only: allowed. -e
            <job> (--edit) opens the text of the job in the editor git would use
            (GIT_EDITOR, core.editor, VISUAL, EDITOR), from a file in the git
            folder, WB_JOB_EDIT, that it names first, never writes over, and
            removes after. A changed text is a new job that
            takes the old one's place, with its source and its level: its names
            move to it, and the old job is taken out by a marker that names the
            new. The old text stays in the history. A job in a plan is put in
            its place in the plan too, in the same order, by a signed commit on
            the plan's ref, until the plan's work starts. Where nothing changed,
            or the editor fails, nothing is written. Every commit of a job is
            signed by the key git signs with, which .watchbill/signers of the
            default branch holds with accept, and a job whose ref is not as wb
            writes it is refused. The jobs are local: wb never pushes or fetches
            refs/watchbill/jobs/. It says what it will write first, asks
            nothing of the network unless --from runs a pattern, and only
            queues: it runs no prompt and starts no session. --dry-run (-n)
            says, a key and its value to a line, the job's name by its hash and
            by --name, its level and what decided it (the --level given, else
            the repository's level), and whether the text is a job already; it
            makes every check wb add makes, ends as wb add would, and writes
            nothing, and with --from it still runs the pattern issue_text, which
            is the team's. Ends with 0 when
            the job is taken in or nothing changes, 1 when it is refused, 2 when
            it was used wrongly or the repository is not set up. -q (--quiet)
            leaves out the lines that confirm what was written and that say
            there is nothing to do, and not what it says before it writes or a
            refusal
  rm        take a job out: a commit after the job's whose tree adds removed,
            with the person's git identity and the time, signed as a commit of
            wb add is, and every ref of the job moved to it in one transaction.
            Nothing is rewritten, and its name and its hash stay taken: wb add
            of its text is refused. The job is named as wb add -e names it. A
            job in a plan is taken out of the plan too, by a signed commit on
            the plan's ref in the same transaction, until the plan's work
            starts, and the last job of a plan stays in it. It says what it
            will write first. A job taken out is not listed by wb status. Ends
            with 0 when it is done, 1 when it is refused (no such job, a prefix
            that several jobs have, a job taken out already, a job of a plan
            whose work has started), 2
            when it was used wrongly or the repository is not set up. -q
            (--quiet) leaves out the lines that confirm what was written
  plan      group jobs into a plan, the unit of work, as git commit groups what
            was added (docs/revision.md, point 15). wb plan <job>... makes a
            plan of the jobs named, as wb add -e names a job, in that order;
            -a (--all) takes every job in no plan, in the order they were
            added, and is used wrongly with a job named. With neither, it is
            used wrongly. -b <name> (--name) names the plan, as its branch is
            named; a plan of that name that is there takes the jobs after its
            own. With no name the plan is named by its hash, shown by its first
            12 hex digits and named by a prefix of 7 or more that one plan alone
            has. A plan is not named list, show, edit or remove, nor by 7 or
            more hex digits and nothing else. A job is in one plan at a time: a
            job in a plan that is not removed is refused, naming that plan. No
            job in no plan for -a ends with 1 and nothing to plan. The plan is
            the ref refs/watchbill/plans/<plan>, a signed commit whose tree holds
            plan.yml, which lists its jobs by hash in their order, each with its
            name, source, level, who added it and when, and the text of each job
            under jobs/<hash>. It says first the plan's name and its jobs, writes
            the ref locally only, and starts and pushes nothing: the planner's
            stamp, pushed as the lock, takes the plan to origin. --dry-run (-n)
            says, a key and its value to a line, the plan's name, its jobs in
            order, its level, the highest of its jobs', and each runner of the
            organisation's file whose planner wb start planner would clear for
            this repository; it makes every check wb plan makes, ends as wb
            plan would, and writes nothing. wb rm and wb add
            -e of a job in a plan take it out, or put the new job in its place,
            by a signed commit on the plan's ref, until the plan's work starts:
            its branch holds a commit the default branch does not, or this
            machine keeps a view of it with work not taken back; the last job of
            a plan stays in it. wb plan list prints each plan once, by its
            name, one to a line, and nothing else; a plan removed is not listed,
            and a ref under refs/watchbill/plans/ that is not a plan, a
            symbolic ref or a copy of another plan's ref, is passed over and
            said on standard error. A plan whose tip says removed, on a
            ref that is not as wb writes it, is said on standard error as
            unknown. wb plan show <plan> prints each job of the plan with its
            hash, its name, its source, whether its text is kept, its level, who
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
            VISUAL, EDITOR), with the plan's branch checked out, as a copy of the
            file on the plan's ref, and commits it there as [edit] <plan>,
            signed by the person with the role accept;
            where nothing changed it commits nothing, and where the editor fails,
            the file no longer holds its form or names another plan, it commits
            nothing, keeps the edited copy and says where. wb plan remove <plan> adds a commit with
            the marker removed after the plan's, moves its ref there, and
            rewrites nothing; the name stays taken, and its jobs may be planned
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
            and no plan. A role named as it was until 0.13.0 (build, review,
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
            issue_comment of watchbill.yml where it is there, but for a plan of
            wb plan, which posts nothing (a reviewer or a fixer of a change with
            no plan posts the stamp by change_comment),
            and the runner's start is run in the root of the checkout. The
            runner is --runner, or the organisation's default. The round is
            worked out from the stamp commits on the plan's ref (from
            change_comments for a change with no plan), the change from
            change_of_branch; --round and --change win. --prompt, --stamp and
            --parts print as prompt does, and post and start nothing. A view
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
            reason: <words>, in its answers, and no fixup changes a test its
            finding does not name; else the round is refused with 1, nothing
            comes back, the view is kept, nothing is pushed and its answers
            are not posted. A file of a fixup that its finding does not name
            is named in its answers, which for a plan are a signed commit on
            refs/watchbill/plans/<plan>, and the comment its copy. After the tester,
            the coder or the fixer of a plan whose commits all came back, and
            whose session ended with 0, it pushes the branch to origin with
            git, never with force, and after a coder with no change open it
            opens one as a draft by draft_change, with
            the description the session wrote and a line Closes #<n> for each
            job of the plan taken in by --from; without change_of_branch and
            draft_change, or with --no-push, it says the commands and runs
            neither. --take-back, given with the role
            and the plan alone, starts and posts nothing: it says what it will
            take, then takes back the commits of the newest view of that role
            and plan that was kept, through the checks of the end of a
            session; 0 when all of it is taken and the view removed, 1 when
            anything is refused or left. -n (--dry-run), given with the
            role and its plan or change, says every reason the start is
            refused, one to a line, and writes nothing: each check is made in
            the order of a start and none ends the run, a check that asks the
            network is said as not checked, and where nothing blocks the
            first line is would start <role> on <plan>; 0 when nothing
            blocks, 1 when anything does, 2 with --prompt, --stamp, --parts,
            --show-origin, --take-back, --list or -v. --list, given alone,
            prints the roles of the pinned revision that start starts, one to
            a line and nothing else. With -v (--verbose) each line adds whether the role
            runs in a view or in the whole tree, and whether the
            organisation's file clears a runner for it, for the planner a
            runner with start and planner up to the level of the repository,
            and the purpose of the role, the line purpose: of its role file.
            --show-origin prints as prompt does. Ends with the session: 0 when
            it ended with 0, else 1; 1 when it is refused, 2 when it was used
            wrongly or the repository is not set up. -q (--quiet) leaves out
            the size of a view of the whole tree and how to see what a commit
            changes, and not a refusal, what it says before it posts or
            writes, what is not pushed and the commands to push, or what
            --prompt, --stamp, --parts, --show-origin and --list print
  revision  print the version of the package, the hash of its revision and the
            manifest: the hash of every file the revision holds. Writes
            nothing. -q (--quiet) is taken and changes nothing: what it prints
            is what a script reads
  compare   say what changed between two revisions, each named by its version
            or its hash: one line for each file added, removed or changed, then
            a unified diff of each changed file. A revision is the installed
            one, that of the repository at --from, the root of a repository
            pinned to it, or, where wb runs in a checkout of Watchbill, one
            read from the history of that checkout. Ends with 0 when they are
            the same, 1 when they differ or the files of a revision are
            refused, 2 when a revision is not found or it was used wrongly.
            Writes nothing. -q (--quiet) is taken and changes nothing: what it
            prints is what a script reads
  accept    accept what waits for a person on a plan: its plan's file while it
            is written, the work once the plan is accepted and the work is
            there. The two never wait at once. It says first which it accepts.
            A plan's file lives on the plan's ref, refs/watchbill/plans/<plan>,
            as file.yml; accepting it reads it there, holds it to its form,
            refuses it while it holds a question, says what will be made, and
            signs a tag on the ref's commit that holds the file, with the
            SHA-256 of the file, the git user.name and user.email, the time in
            UTC and the jobs of the plan. It writes no file and commits nothing,
            so any branch may be checked out. An acceptance that holds is not
            made again. A planner round or an edit after the tag voids it, and
            --no-commit holds back the [accepted] notice. A plan's file is accepted only where
            the last planner round read every job of the plan as it is now: a
            plan that is stale ends with 1 and names wb start planner <plan>, and
            a job added, edited or taken out after an acceptance voids it.
            Accepting the work says first accepting the work <commit> (not run:
            <roles>), then writes the acceptance on the plan's ref as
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
            (-n) holds back the [accepted] notice of the file; of the work it
            says what it would write, and writes and pushes nothing, so the
            plan is not done. A plan posts
            nothing to the tracker. Ends with 0 when it is accepted, 1 when it is
            refused, 2 when it was used wrongly or the repository is not set
            up. -q (--quiet) leaves out the check of the lists and the lines that
            confirm the write and the commit, and not what it will write or
            commit, the command to commit or push, or a refusal
  status    list the plans in the flow as git status lists files, under two
            headings by whose move it is next: Plans waiting for you (a question
            is open, a session ended needing a person and wb cannot name the
            round of the role that asked, an answer waits for a person, the
            plan's file is to be accepted, or the planner is to run) and Plans
            in the flow
            (an agent's move). Plans are in the order of their stage, then of
            their number. A line is the number, the branch, the open change as
            #<n> (change_of_branch) and a text: the stage word (planned,
            accepted, tested, built, reviewed, fixed), how many questions are
            open, the reason of a needs_person, and how many commits are not
            pushed. A plan with no plan's file has no line, unless a person's
            move is open on it, or wb has begun it, or commits are not pushed:
            it then waits under the first heading with no stage word. Hint lines
            in git's form, as (use \"wb answer <plan>...\" to answer its
            questions), come under the first heading, and under a kept view of
            one plan, unless status_hints: false is written in watchbill.yml. -s
            (--short) prints one line for each plan, as git status -s does: the
            stage letter (P A T B R F), the letter of why a person must move (Q
            a question, N a needs_person whose next round wb cannot name, W
            an answer, P a plan's file to
            accept, L a plan to look at), the number and the branch; a plan that
            could not be read is ** and its number. The jobs that wb add took in
            and no plan holds are listed after the plans under the heading Jobs
            not planned, in the order they were added, each by its name or its
            first 12 hex digits, and its source, in green where there is colour;
            -s gives each one line, J, its name and its source. A job taken out
            is not listed, and a job is not listed with <plan> or --stage. A job
            whose ref is not as wb writes it is listed under Not read, by its
            name or its first 12 hex digits, and so is a ref of 0.12.0,
            refs/watchbill/<name>, which wb reads no more, with how to take its
            text in again with wb add and to delete the ref. Each plan of wb
            plan that is not removed is listed by its name, whatever its name,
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
            and answers of a plan whose ref holds a stamp, a commit of wb plan
            or a questions commit are read from the ref alone, from the first of
            them on, and no issue_comments is run for it, so a project with no
            issue_comments reads it; those of a plan begun before, whose ref
            holds none of them, come from issue_comments. For an open question
            read from the ref it says on standard error that an answer typed at
            the tracker is not read. An acceptance that a job or a planner round
            after it voided puts the plan back to planned. For one plan it says
            job changed where issue_text, the pattern that read its newest job,
            prints other text now: a person takes the new text in with wb add,
            and wb status takes nothing in. A plan whose last session ended
            needing a person, written as a signed commit on its ref, says needs
            a person (<role> round <n>: wb status <plan>) on its line, with no
            word of the session's, and <plan> prints waits for: person
            (<reason>) and the whole reason under Needs a person: (a reason that
            holds a character that a prompt never holds is printed nowhere, and
            the line says so); it stays until the next start of any role on the
            plan, and a questions commit, an answers commit, a flag or a comment
            does not close it. Where no question of the plan is open, it is in
            the flow instead: its line says next: <role> round <n> (wb start
            <role> <plan>), the round wb start gives the role that asked, and
            <plan> prints the reason with no waits for: person; for the planner
            a person starts that round, so the plan waits for you (L), unless
            its plan's file holds no question and is to be accepted (P). <plan>
            prints that
            plan, in the flow or not, with
            its title (issue_address), each session (its stamp, how it ended,
            what came back), what it was worked out from, and branch: <name> at
            <head>, its branch and the commit at its head, whatever branch is
            checked out; --stage <word>
            prints the plans of that stage word only (or not read), whatever its
            case. A plan whose work is accepted, or whose change is merged, is
            done: it is not listed, and <plan> prints Done and what closed it,
            and a line accepted: for each acceptance, by its object. For one
            plan it also prints a line kept: <role> round <n>, <k> commits not
            taken, <folder> for each view kept with work not taken back, and cut
            off: <role> round <n>, <folder> for each session whose wb ended
            before it did. With no plan it says on standard error how many such
            views are kept on this machine. A view of over 200 commits is said
            as the first 200 and 'and <k> more', and each view is read within 20
            seconds. For one plan it ends with Left behind:, a line for each
            view kept for it, each branch of a line that is not current (here,
            and at origin as of the last fetch) with the change open on it, the
            branch of a plan that is done, its refs (kept on purpose) and the
            lines of its sessions, each with how it is removed, or nothing.
            It removes nothing and fetches nothing. A <plan> that is no plan
            here (no plan's ref and no branch of it, here or at origin) and no
            job's hash is said in one line, wb status: no plan <plan>, with 1,
            and no pattern is run. A job's hash, whole or a prefix of 7 hex
            digits or more that one job alone has, shows the job as git show
            shows a commit (its hash, its name, its source, the first 5 lines of
            its text and git cat-file blob <hash>, which prints it whole), names
            the plan that holds it and shows that plan; a job in no plan is said
            so, with 0; -s, --porcelain and --format json print nothing for a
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
            was made from, the commits that a note names for it, newest last,
            Last: the newest of them, and Ended: how its start ended where this
            machine holds the lines of the start, else 'not known on this
            machine'. <hash> is the commit of a stamp that counts, on a plan's
            ref, or a unique start of it of 12 or more hex digits. A note is not
            signed and counts for nothing: it is only where the commits are
            found. A hash that names no stamp that counts, or not one only, ends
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
            wb view --kept takes no other word but a plan and -v. It lists the
            views kept on this machine for this repository (for the plan, where
            one is given) whose session does not
            run, one to a line: the folder, the role, round <n>, plan
            <plan>, and <k> commits not taken <m> paths uncommitted, or not
            read where git could not read the view. -v (--verbose) adds below
            each line why it was kept, each commit not taken, each path left
            uncommitted, and why a view was not read. It writes nothing.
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
            signed it, and, where this machine holds the lines of its start,
            how the session ended, else 'not known on this machine'; the
            commits that a note of refs/notes/watchbill names for it are
            listed and said to be notes, which are not signed: they count for
            nothing and are no entry. The questions, the answers and a
            needs_person commit are entries that name which, or the reason; a
            [revert] marker of 0.12.0 says what it took back, and a stamp it
            took back stays and says so. The end of a session names its
            session, branch and head, and a checkout names its session; an
            entry written after a session that a checkout went back to stays
            and says so. A commit that does not
            count is no entry: it is said on standard error, and a plan's ref
            that is not as wb writes it prints nothing and says so, as wb
            status does. --oneline gives one line to each entry. Ends with 0
            when the history is printed, 1 when the plan has none or a commit
            did not count, 2 when it was used wrongly or the repository is not
            set up. It only reads: it writes nothing and asks nothing of the
            network or of a tracker. -q (--quiet) is taken and changes
            nothing: what it prints is what a script reads
  checkout  move a plan back to where a session left it, as git checkout
            moves to a commit: nothing is undone and nothing is deleted.
            wb checkout <plan> <session> names the session by the hash of its
            stamp, a commit on refs/watchbill/plans/<plan>, whole or by 7 or
            more of its first hex digits (wb log <plan> --oneline lists them).
            It says what it will write, then writes one commit on that ref,
            [checkout] <session>, signed and pushed to origin as a stamp is,
            and posts its copy by issue_comment of watchbill.yml where it is
            there. It moves no branch. After it, no stamp, question or answer
            written after the session counts, for wb start, wb prompt, wb
            status and wb accept: it is kept, and a later checkout to a session
            after it brings it back. wb start records where each session
            ended, its branch and the head it left. The first wb start after a
            checkout to a session that is not the last of its branch makes a
            new branch from that head, the pattern branch with -2, -3 added,
            says so, and goes on on it, whatever branch is checked out; the branch of the old
            line stays as it is, and its change may be closed: wb closes
            nothing. A checkout to a session on another branch makes that
            branch current again. The plan's file and the acceptances are
            files on the branch, so they follow it. Refused: a plan whose work
            is accepted or merged, a session not on the ref, a prefix that two
            sessions share (it names them), and a session whose end is not
            recorded, such as one of 0.12.0. wb checkout --change <n>
            <role>.<round> posts the marker [checkout] <role> round <n> on a
            change with no plan, by change_comment, and makes no branch. Ends
            with 0 when the checkout is written, 1 when it was refused or its
            writing failed, 2 when it was used wrongly or the repository is not
            set up. -q (--quiet) is taken and changes nothing: what it says is
            what a person must know
  clean     remove the views kept on this machine for this repository that
            have nothing left in them: those whose session ended and that hold
            no commit not taken back (a commit a take-back took is taken) and
            no path left uncommitted, and those of a plan that is done whose
            commits are all in the default branch. It says first, on standard
            output, Removing <folder> for each view it will remove and Keeping
            <folder>: <what is left> for each it keeps, then removes.
            --dry-run (-n) says Would remove and removes nothing. <view>, the
            name of the folder of a view or its whole path, as wb view --kept
            prints it, removes that view although work is left in it, and says
            first each commit (20 at most) and each path (20 at most) it
            loses. Naming a view is the one waiver of the work left in it. A
            view that git could not read, or whose session runs, is never
            removed, named or not. It never removes the checkout, a branch or
            the lines of a session. Ends with 0 when it is done or there is
            nothing to remove, 1 when a named view is not removed, 2 when it was
            used wrongly or this folder is not in a git repository. -q (--quiet)
            leaves out the Keeping lines, and not Removing or Would remove,
            which it says before it removes
  answer    answer the open questions of a plan: wb answer <plan> reads
            the questions from the plan's ref where it holds a stamp, a
            commit of wb plan or a questions commit (none is open before
            the first questions commit), else the whole comments by
            issue_comment_bodies of
            watchbill.yml, shows each open question in full, one at a time,
            and asks: Enter takes the suggestion, a number takes that choice,
            other text is the answer in words; a number that is not a choice
            is asked again. Then it says what it will write or post. For a
            plan whose ref holds a stamp, a commit of wb plan or a questions
            commit it writes one commit per role on refs/watchbill/plans/<plan>,
            signed with a key of .watchbill/signers that holds the role
            answer, pushes it, and posts a copy by issue_comment where that
            is set up, and needs neither issue_comment_bodies nor
            issue_comment; for a plan begun before, whose ref holds none of
            them, it posts one [answers] comment per role by issue_comment.
            Nothing is written or posted before every question is answered,
            and nothing after Ctrl-C. --suggested takes every
            suggestion and names the questions with none. --show prints every
            open question in full, as it is laid out when asked, to standard
            output, and asks nothing, posts nothing and ends with 0; it takes
            no --suggested and no answer. <question> <answer>, as
            tester.q1 2 (q1 for the planner), answers a question
            without asking, and the pairs repeat; with --suggested the
            suggestion is taken for every question they do not answer.
            One comment or commit per role is written, or none when a pair is wrong
            (a question not open, a number not a choice: 1); a question
            named twice ends with 2. --change <n> answers on a change
            with no plan, by
            change_comment_bodies and change_comment. It never changes the
            plan's file: where an answer does, it says so. Ends with 0 when
            the answers are posted or written or no question is open, 1 when
            it was refused (also where the ref is not as wb writes it, or no
            key holds the role answer), the input ended, a pattern failed or a
            copy could not be posted, 2 when it was used wrongly or the
            repository is not set up. -q (--quiet) leaves out
            the line that says the answers are posted and the line that says
            no question is open, and not what it will post, a question or a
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
            Some(name) if name == "help" || layout::is_command(name) || STARTED.contains(&name) => name.to_string(),
            // `wb revert` went with #366: `wb checkout` takes a plan back to a session.
            Some("revert") => {
                let _ = write!(
                    err,
                    "wb: no command 'revert' since revision 0.13.0: wb checkout <plan> <session> moves a plan back to where a session left it (`wb log <plan> --oneline` lists the sessions)\n\n{}",
                    usage_of("checkout")
                );
                return 2;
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
        "version" => {
            let _ = writeln!(out, "{}", VERSION);
            0
        }
        "init" => {
            let state = sessions::state_folder();
            let home = home_folder();
            let machine = Machine {
                organisation: Path::new(confidentiality::ORGANISATION_FILE),
                terminal: false,
                state: state.as_deref(),
                sandbox: Path::new(view::BWRAP),
                home: home.as_deref(),
            };
            run_init(&mut parser, None, &machine, input, out, err)
        }
        "check" => run_check(
            &mut parser,
            None,
            Path::new(confidentiality::ORGANISATION_FILE),
            out,
            err,
        ),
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
        "add" => run_add(
            &mut parser,
            None,
            Path::new(confidentiality::ORGANISATION_FILE),
            input,
            out,
            err,
        ),
        "rm" => run_rm(&mut parser, None, out, err),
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
        "checkout" => run_checkout(&mut parser, err),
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
pub const ARMS: [&str; 18] = [
    "init", "check", "doctor", "upgrade", "add", "rm", "plan", "accept", "start", "status", "view", "log", "answer",
    "checkout", "clean", "prompt", "revision", "compare",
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
