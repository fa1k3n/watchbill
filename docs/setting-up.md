# Setting it up

How `wb` is installed, how a repository is set up for it, how the set-up and the machine are checked, and how a repository is upgraded to a new revision.

## Installing it

`wb` is one program, built from Rust and a few crates that the distribution packages ([docs/revision.md](revision.md), point 6).
The owner decided this on 2026-11-17 (#20, #34).
Building it on Enterprise Linux 9 needs EPEL, where the crates are.
Installed, it needs `git` and no library of its own.

On Fedora and Enterprise Linux it is an RPM package, installed and removed with `dnf` like any other program:

```sh
packaging/rpm.sh                                                  # builds the package from this checkout
sudo dnf install build/rpm/RPMS/$(uname -m)/watchbill-[0-9]*.rpm      # puts wb in /usr/bin and the revision in /usr/share/watchbill
```

The package also installs a bash completion of `wb` and `watchbill` (`/usr/share/bash-completion/completions/wb`): with `bash-completion` installed, Tab completes the command, the role, the plan (from `refs/watchbill/plans/` of the repository) and the flags, and it runs no `wb`. zsh can load the file with `autoload -U +X bashcompinit && bashcompinit`, then `source /usr/share/bash-completion/completions/wb`.

It also installs a man page of section 1 for `wb` and one for each command: `man wb` lists them, and `man wb-start` says what `wb help start` says, in the form of a page.
The pages are written in roff in [packaging/man/](../packaging/man/); nothing is fetched to make them.

The package is built here from a checkout, and dated by the last commit of it: two builds of one commit into the same result folder (the argument of `rpm.sh`, `build/rpm` by default) give the same package.
Another folder gives another `wb`, as the path of the build is in it.
`rpm.sh` needs a git checkout and stops with 2 outside one.
There is no repository to `dnf install watchbill` from yet; the RPMs of each version are on its release (below).
Building needs `rpm-build`, `git-core`, and the Rust of the distribution: `cargo`, `rust` (1.97 or later), `cargo-rpm-macros` and the crates `yaml-rust2`, `sha2` and `lexopt` (`rust-yaml-rust2-devel`, `rust-sha2-devel`, `rust-lexopt-devel`).
In a container image of Fedora, which leaves out the documents of a package, install the packages with `dnf install --setopt=tsflags= …`: a crate includes its `README.md`.
On Enterprise Linux 9 it also needs **EPEL**: `cargo-rpm-macros` and the crates are only there.

```sh
sudo dnf install epel-release                    # Enterprise Linux 9 only
```

With only BaseOS and AppStream the build stops before it compiles anything, and says what is missing:

```
error: Failed build dependencies:
	cargo-rpm-macros is needed by watchbill-0.0.1-1.el9.x86_64
	crate(lexopt) >= 0.3 is needed by watchbill-0.0.1-1.el9.x86_64
	crate(sha2) >= 0.10.9 is needed by watchbill-0.0.1-1.el9.x86_64
	crate(yaml-rust2) >= 0.10.4 is needed by watchbill-0.0.1-1.el9.x86_64
```

The build runs the tests of `wb`.
The package is built for the architecture of the machine, and it installs the program as `wb` and `watchbill`, and the files of the revision under `/usr/share/watchbill/`.
That folder is fixed in the program when it is built.
A build asks nothing of the network: the macros of the distribution point cargo at `/usr/share/cargo/registry`, where the `rust-<name>-devel` packages put the crates, and never at crates.io.
The `.cargo/config.toml` in the tree does the same for `cargo test` run by hand in a checkout.

A pushed tag of a version, such as `0.0.7`, builds the RPMs on Fedora and on Enterprise Linux 9 (`.github/workflows/release.yml`).
When both builds pass, the release of that tag holds the two binary RPMs, the source RPM and `SHA256SUMS`.
Download them from the release of the tag, `https://github.com/<owner>/watchbill/releases/tag/<version>`, and check the ones you downloaded with:

```sh
sha256sum -c --ignore-missing SHA256SUMS
```

To try it without installing anything, from a checkout:

```sh
cargo test                                       # every test of `wb`: needs cargo, rust 1.97 or later
cargo run -- init                                # runs wb from the checkout; the revision is read from share/watchbill/
```

The folder of the revision is fixed in the program when it is built, as the path of the checkout.
After a checkout is moved, run `cargo clean` before building again.

## Before you start: signing

`wb` needs git to sign with an SSH key.
Where the person's own signing is with GPG, or with no key, one setting of `wb`'s own names the key: `watchbill.signingkey`.
Where that is not set, two settings of git say so: `gpg.format` is `ssh`, and `user.signingkey` names the key.
The default branch's `.watchbill/signers` holds its public key, with the roles the person needs ([The signed acceptance](plans.md#the-signed-acceptance)).
Without these, no start, acceptance, answer, plan commit or checkout of a plan works (#323).

- **`wb` only reads the settings.**
  It never sets one, and it writes nothing of a person's signing setup.
  It signs through git itself (`git tag -s`, `git commit-tree -S`), so the person's ssh agent, `gpg.ssh.program` and passphrase apply as they are.
- **`watchbill.signingkey` is read from git's config**, the repository's or the person's file, as `git config` finds it.
  Where it is set, `wb` alone signs with it: each call of git that `wb` makes to sign is given `-c gpg.format=ssh -c user.signingkey=<it>`, for that call only.
  `gpg.format`, `user.signingkey` and `commit.gpgsign` are not read then, and the key checked against `.watchbill/signers` is that one.
  It takes what `user.signingkey` takes with `gpg.format ssh`: a path to a public key or to a private key whose `.pub` is next to it, or the key itself as `key::<type> <key>`.
  A value that is no SSH public key is refused with 1 and named, even where the other settings would serve.
  A relative path is read from the top folder of the repository, where git runs, whatever folder `wb` is run from.
  `wb` runs git with none of the `GIT_*` variables, so a `GIT_CONFIG_GLOBAL` of the person's is not read: the file is the one git reads without it.
- **A person who signs commits with an SSH key already** reuses that key as it is.
  Only the line in `.watchbill/signers` is new.
- **A person who signs commits with GPG** sets `watchbill.signingkey` and changes nothing else.
  Their own commits, their `gpg.format` and their `commit.gpgsign` stay as they are, and so does GitHub's view of them.
- **A refusal for a missing key names both ways:** `git config watchbill.signingkey <key>`, or `gpg.format ssh` with `user.signingkey`.
- **`wb doctor` names the key** that `wb` signs with and the setting it was found in ([Checking the machine](#checking-the-machine)).

An example, for this repository alone (no `--global`), and the one line of `.watchbill/signers` that a merged change adds, as the trial of #235 used them:

```sh
git config watchbill.signingkey ~/.ssh/id_ed25519.pub
```

Where the person already signs with SSH, two settings do as well:

```sh
git config gpg.format ssh
git config user.signingkey ~/.ssh/id_ed25519.pub
```

```text
ada@example.org roles="accept,start,answer" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI... ada's laptop
```

## Setting it up in a repository

The command is `wb`.
Watchbill is set up in a repository the way `git init` starts one: a single command, run in the folder.

```sh
cd brake-controller
wb init
```

`wb init` proposes what the repository says about itself, asks one line per answer, shows the files and writes them:

```
project: (brake-controller)
git server (github, gitlab, gerrit, bitbucket or none): (gitlab)
repository at the git server: (brakes/controller)
tracker (github, gitlab, jira or none): (gitlab) jira
requirements (a path to files, the name of a tool, or none): (requirements/*.md)
ci driver (github-actions, gitlab-ci, jenkins or none): (gitlab-ci)
classed code (paths from the root, separated by commas, or [] for none): ([])
```

Enter keeps what stands in brackets.
`wb init --yes` takes all of it and asks nothing; it shows the files before it writes them.
Where the repository has the remote `origin`, `wb init` also adds the fetch lines `+refs/watchbill/plans/*:refs/watchbill/plans/*` and `+refs/notes/watchbill*:refs/notes/watchbill*` (a pattern, so that a fetch ends with 0 where `origin` holds no notes yet) to it in `.git/config`, each that is not there, and says so first, so that a clone fetches the plans and the notes that a `wb` before #680 wrote on the commits of each session, and never the jobs, which are local ([Grouping jobs into a plan](plans.md#grouping-jobs-into-a-plan); [The view](view.md#the-view)).
Input that ends before a yes, and Ctrl-C, write nothing and end with 1.
`wb init` writes no `.watchbill/signers`, as it cannot know a person's key; its last lines say that the list is needed before the first acceptance, and how to write a line of it ([The signed acceptance](plans.md#the-signed-acceptance)).
Until the default branch holds it, nothing that needs a signature counts (#323).
The result is the folder `.watchbill/` at the root of the repository, to be kept under version control with the code:

```
.watchbill/
├── watchbill.yml          the answers, the version and the hash of the revision
├── revision.sha256        the manifest of the revision
├── project/
│   └── README.md          what the project's own files are for
└── revision/              the files of the revision, byte for byte as the package has them
    ├── models.yml
    ├── rules.yml
    └── roles/
```

`watchbill.yml` reads:

```yaml
# How Watchbill is set up in this repository. Written by `wb init`.
# `watchbill` is the version of the package the repository is set up for.
watchbill: 0.0.1
revision: <the SHA-256 of the manifest>
project: brake-controller
git_server: gitlab
repository: brakes/controller
tracker: jira
requirements: requirements/*.md
ci: gitlab-ci
classed: []
build_files: ['.gitlab-ci.yml']
```

- **`watchbill` is the version of the package** the repository is set up for: the version of the `wb` that wrote the file.
  A revision is the version and the hash of its files together ([docs/revision.md](revision.md)); the hash is the line `revision`, and is the one `wb revision` prints.
- **What it finds, it finds in the repository:** the name of the folder, the address of `origin` (only its host and path; a user name or a token in it is dropped), a folder of requirements, and the file a CI driver is known by.
  It asks nothing of the network.
- **The revision is copied, never edited.**
  The files under `.watchbill/revision/` are written by `wb` and never by hand.
  `cd .watchbill && sha256sum -c revision.sha256` checks them without `wb`.
- **A file that is already there is never changed.**
  When any file `wb init` would write is there, or a folder on the way to one is a link or not a folder, or `.watchbill/revision` is there, it writes nothing at all and names the path.
  Bringing a repository to a newer revision is `wb upgrade` ([Upgrading it](#upgrading-it)).
  A write that fails part way removes what it had written.
- **The project's own text goes in `.watchbill/project/`.**
  `all.md` and `style.md` (the code style, which the team writes itself) are added to the prompt of every role and `<role>.md` (`coder.md`, `reviewer.md`, `fixer.md`, `tester.md`) to that of one role.
  Each is optional.
  They are the project's files: not part of the revision, not in the manifest, and `wb check` does not fail on them, except for a placeholder that the revision does not know (see `wb check`).
  A prompt is the role's text of the revision, then one fixed line, then `all.md`, then `style.md`, then `<role>.md`.
  This text says how things are done here: the commands, the board, the words.
  It never lifts a limit of a role.
  `wb init` leaves `project/README.md`, which says so.
  The placeholders of `revision/roles/placeholders.md` (`{plan}`, `{branch}` and the others) are filled in every part, and any other placeholder is refused.
  A placeholder is a lower-case word in braces: `{`, a letter a to z, letters a to z or `_`, then `}`, with no `$` just before it.
  Anything else in braces is text and stays as it is, such as `${BUILD_DIR}`, `{Plan}`, `{plan-id}` and `{ plan }`.
  A value that is filled in is never itself read for placeholders.
  The command that prints a prompt comes later.
- **`build_files` is the build** ([The lists checked at acceptance](plans.md#the-lists-checked-at-acceptance)).
  `wb init` writes the file or folder of each CI driver it found in the repository, whatever the answer for the driver: `.github/workflows`, `.gitlab-ci.yml`, `Jenkinsfile`, `azure-pipelines.yml`, `bitbucket-pipelines.yml`, `.circleci`, `.zuul.yaml` and `zuul.d`.
  Where it found none, it writes no line.
  The rest of the build, such as `Makefile` or `CMakeLists.txt`, a person adds.
- **`classed` is the code that is classed** ([Classed code](sessions.md#classed-code)).
  `wb init` proposes `[]`, none, and `--yes` takes that.
  A person who answers gives paths from the root of the repository, separated by commas; a path that starts with `/`, holds `..` or is the root is not taken, and the question is asked again.
  A repository set up before this has no line `classed`, so every path counts as classed: add the line by hand.
- **The answers are only written down.**
  No adapter exists yet, so a git server or a tracker is a name and nothing more.
  For a GitHub or a GitLab `origin`, `wb init` also writes the patterns that `wb prompt` and `wb start <role>` run ([below](sessions.md#starting-a-session)).

### The code style

`wb init` writes no code style of its own, and runs no model (#654).
The team writes `.watchbill/project/style.md` itself: the naming, the comments, the handling of errors, with examples from the code.
Once it is committed, `wb prompt` adds it to the prompt of every role, after `all.md`, as `HEAD` has it (#211).
A placeholder in it is judged as one in `all.md`.

## Checking it

`wb check` says whether a repository still is at the revision it is pinned to, and whether the installed `wb` is that revision.
Run it anywhere inside the repository.
It writes nothing and asks nothing of the network.
Where all holds it says nothing and ends with 0; with `-v` it says one line.

```
$ wb check
changed: .watchbill/revision/roles/coder.md
1 difference. The repository is not at the revision it is pinned to.
```

It compares these, and names each file that differs and how:

- each file under `.watchbill/revision/` with the manifest `.watchbill/revision.sha256`: `changed` (also a folder or a link where a file goes), `missing`, or `not of the revision` when the manifest has no line for it, or a folder it does not account for, even an empty one;
- the manifest with the line `revision:` of `watchbill.yml`, which is the hash of the manifest;
- the version and the revision the repository is pinned to with those of the installed `wb`.
  When they differ, both are named.
- the project's own text, `.watchbill/project/all.md`, `.watchbill/project/style.md` and `.watchbill/project/<role>.md` for each role of the revision, for a placeholder that the revision does not know.
  The file, the line and the placeholder are named, and the known ones are listed, in the words `wb prompt` uses: one function judges the text for both commands.
  `project/README.md` is not read, and a file that is not there is not a difference.
  A file that `wb prompt` would refuse (a link, a folder, text that is not UTF-8, or `project` as a link) is named as `wb prompt` names it, and is never followed.
  When only the project's text differs, the last line says that it cannot be used with the revision, when only `watchbill.yml`'s settings differ, that `watchbill.yml` does not fit it (or pins no revision, with no line `revision:`), and when only both differ, that they do not fit it; none of these says that the repository is not at the revision.
  That line is said only when something about the revision itself differs: a file of it, the manifest, the pinned hash or the version.

A link is never followed, as `wb init` refuses one on the way: a link for `.watchbill`, `.watchbill/revision`, a folder below it, the manifest or `watchbill.yml` is named as a link, once, and what is behind it is not looked at.

The exit status:

- **0**: all of it holds.
  `wb check` says nothing then, as `git fsck` does: the status says it.
  `wb check -v` (`--verbose`) says one line instead: `ok: the repository is at its pinned revision, and wb is that revision`.
  `-q` leaves that line out.
- **1**: something differs, a placeholder in the project's text is not known, or the file `watchbill.yml` is refused.
  Each difference is on standard output.
- **2**: `wb check` was used wrongly, the folder is not in a git repository, or `.watchbill/watchbill.yml` is not there, so Watchbill is not set up.
  The reason is on standard error.

### The model of the architecture

The check of the model of Watchbill's own architecture is no part of `wb` (#652): `wb check` has no `--architecture`.
It is the program `architecture <base> <head>` of `ci/architecture/`, a Cargo package of this repository's own, which its CI builds from the base of a pull request and runs on the exports of LikeC4 of the base and of the head.
It compares the model of `watchbill` in the two, and where it differs it holds only where `docs/architecture/APPROVED` at `HEAD` holds the hash of the head's model and the last commit that changed it is signed by a key with the role `architecture` in `.watchbill/signers` of the default branch (#579).

## Checking the machine

`wb doctor` says what on this machine Watchbill needs for this repository, before a session fails on it (#178).
Run it anywhere inside the repository.
It reads only and asks nothing of the network.
It runs one command of the repository, `needs`, once.

```
$ wb doctor
ok: bubblewrap: /usr/bin/bwrap is there
ok: user namespaces: bubblewrap makes a sandbox here
ok: git: /usr/bin/git
ok: signing: wb signs with ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI..., found in watchbill.signingkey in the local config
ok: tools: gh at /usr/bin/gh, called by issue_comment, issue_comments
fault: tools: jq, called by issue_comments, is on no folder of PATH. Install it, or change the pattern
ok: organisation: /etc/watchbill/organisation.yml is there and reads
...
```

Only a warning and a fault are printed, so that they are not between the lines that hold, which are many (the ports, one to a line).
`-v` (`--verbose`, #398) prints the `ok` lines too, as `wb check -v` does (#355).
`-q` (`--quiet`) leaves out the `ok` lines, `-v` or not, and not a warning or a fault.
Where a check is a fault the closing line counts the warnings too: `wb doctor: 1 check is wrong, 2 warnings.`

`--color[=<when>]` (#354) colours the word `ok` green, `warning` yellow and `fault` red, as git colours its output, and the closing line `wb doctor: N checks are wrong.` red.
Only that word is coloured; the rest of each line, the words and the exit status are as without it.
It takes `always`, `never` or `auto`, as `wb status` does (#284); alone it is `always`, and without it the colour is `auto`: on only where standard output is a terminal, `NO_COLOR` is not set or is empty, and `TERM` is not `dumb`.
`--color=never`, a pipe and a file give the plain text.
It is given once; a value not known ends with 2.

One line to a check: `ok`, `warning` or `fault`, the check's name, and what holds or what is wrong and what to do.

- **bubblewrap** is at `/usr/bin/bwrap`, and **user namespaces** let it make a sandbox with a network of its own, as `wb start` needs.
- **git** is on `PATH`.
- **signing**: the key `wb` signs with, as its type and key, the setting it was found in (`watchbill.signingkey`, else `user.signingkey`) and the scope of git's config that holds it (`local`, `global`, `system` or `worktree`) (#340).
  Where `wb` cannot sign (no key set, `gpg.format` not `ssh` without `watchbill.signingkey`, or a value that is no public key) it is a warning that says why, as a command that signs would refuse: only those commands need a key.
- **tools**: the program of each command of each pattern of `watchbill.yml` is on `PATH` (the first word of each command of a pipeline, outside quotes; a word that holds a variable or a substitution is passed over), one line each, naming the patterns that call it.
- **organisation**: the organisation's file is there and reads.
  **default runner**: it names one (none is a warning, as `--runner` may name it), and the program of its `start` is on `PATH` and in what the sandbox holds.
  Here and in the checks below, the program is read past `env` and its `NAME=value` words ([Confidentiality](plans.md#confidentiality)).
- **binds**: each bind of the default runner is there, and none holds or lies in a login of the code host, as `wb start` refuses.
- **hooks**: each hook of the runner's settings whose program the sandbox does not hold, as `wb start` says it (#160), with the checkout standing for the view.
- **needs**: the pattern `needs` of `watchbill.yml`, run once, for `watchbill.yml` itself.
  A command that ends with anything but 0 is a warning that names the file it was run for, as `needs` is for the team's own language and may refuse this file.
- **reach**: each endpoint of the default runner's `reach`, which a session in a view reaches through `wb`'s proxy (#195).
  An endpoint whose host is `localhost` or a loopback address is a warning: it is on this machine, and `wb` cannot tell whether the service there has a login.
  A plain endpoint, `http://<host>:<port>` (#336), is a warning that what passes to it is not encrypted, as well.
  A runner with no `reach` key is a fault (#398): it is not set up for a session in a view, and `wb start` refuses it in the same words.
  The line says what to add: `reach: [<host>:<port>]` for a model reached over the network, or `reach: []` for none, where the model runs in its own process, in the sandbox.
  A runner with `reach: []` has no fault and no warning.
  No name is resolved.
- **unattended**: for each runner of the organisation's file, one line whether it has `unattended`, the command `wb start --unattended` runs (#788): `ok` where it has one, and a warning where it has none, as `wb start --unattended` is refused on it.
  A runner with none is not a fault: a person may start its sessions at a terminal.
  Where the default runner's `unattended` names another program than its `start`, that program is looked at as that of `start` is: on `PATH` or by its path, and in what the sandbox holds; a fault there is said on this line.
  The hooks and the login host are looked at for the program of `start` alone.
- **ports**: the sockets that listen in `/proc/net/tcp` and `tcp6`, each named once, 20 at most, read through a cap of 1 MiB.
  A session in a view has a network of its own, so a port is an `ok`: the session does not reach it.
  Where an endpoint of the default runner's `reach` has the same port, whatever its host (no name is resolved), the port is a warning: where the endpoint leads to this machine, a session reaches it, and `wb` cannot tell whether it has a login.
  It refuses nothing.

Every pattern and key comes from `watchbill.yml` as `HEAD` has it, as for `wb status`; where the working tree's file differs, a line on standard error says so.

The exit status:

- **0**: no check is a fault.
  A warning is not a fault.
- **1**: a check is a fault, and each is on standard output.
- **2**: `wb doctor` was used wrongly (a word it does not know, `-q`, `-v` or `--color` given twice, or a `--color` value it does not know), the folder is not in a git repository, or Watchbill is not set up.

## Working on a remote machine

Many teams work on a machine other than their own: a development server over SSH, often through VS Code's Remote-SSH, a dev container, or WSL.
`wb` runs where the repository is, so it is installed and run there, as at any terminal of that machine.
VS Code's terminal on a remote machine is a terminal of that machine.

- **What the machine needs.**
  The RPM of `wb`, `git`, and user namespaces for bubblewrap.
  `wb doctor` says whether each is there.
  A plain Enterprise Linux 9 or Fedora machine over SSH has them.
- **A dev container** often does not allow user namespaces, and then no view can be made and no session starts: `wb doctor` gives a fault.
  A container that allows them is needed: rootless Podman does, and Docker does with a profile that allows them.
- **Signing.**
  The key that signs your commits is often on your own machine.
  Over SSH, git on the remote machine can sign through a forwarded agent (`ForwardAgent yes` for that host in `~/.ssh/config`).
  Anyone with root on that machine can use a forwarded agent while you are connected.
  On a machine you share, a key of its own there, named in `.watchbill/signers` with the roles it needs, is the safer choice.
- **A session never reaches your agent**, forwarded or not.
  In a view, `/tmp`, `/run` and your home are new and empty, so the agent's socket is not there; the network is cut but for `reach`; and a runner's bind of a folder that holds the agent's socket or a login is refused.
  A session cannot sign as you.
- **A session outlives a dropped connection only in `tmux`.**
  `wb start` runs a session in the foreground.
  Where the SSH connection drops, the terminal goes and the session with it.
  Start `tmux` on the remote machine first, and the session goes on; `tmux attach` finds it again.
  `wb` starts no session out of sight ([What #633 cut](goals.md#what-633-cut)).
- **A machine in a cloud is not on the premises.**
  A model on it is not local in the sense of classed code, whatever a file on that machine says.
  `wb` cannot tell where a machine stands; the organisation's file says it, and the organisation answers for it.

What `wb` checks of a remote machine beyond `wb doctor` today, and the test that no view reaches an agent, are #421.

## Upgrading it

`wb upgrade` pins a repository to the installed revision, in one command (#174).
Run it anywhere inside the repository, after the new package is installed.
It asks nothing of the network and commits nothing.

```
$ wb upgrade
upgrade 0.0.9 -> 0.10.0 (badac62e -> d31965c0)
It writes these, in this order:
  change  .watchbill/revision/roles/planner.md
  change  .watchbill/revision.sha256
  set     .watchbill/watchbill.yml: watchbill: 0.10.0 (was 0.0.9)
  set     .watchbill/watchbill.yml: revision: d31965c0… (was 'badac62e…')

Written.

The check of wb check:
ok: the repository is at its pinned revision, and wb is that revision

Nothing is committed. Commit the change alone, with nothing else in the commit; until .watchbill/watchbill.yml is committed, wb runs none of its patterns (#186):
  git add --all -- ':/.watchbill' && git commit -m 'Watchbill 0.10.0' -- ':/.watchbill'
```

- **What it writes.**
  The files of the installed revision over `.watchbill/revision/`, removing each file and folder there that the installed revision does not have, and its manifest as `.watchbill/revision.sha256`.
  In `watchbill.yml`, the lines `watchbill:` and `revision:`, set to the installed version and hash as `wb init` writes them, and each pattern that the installed `wb init` would write for this repository (from its `git_server` and `repository`, and for GitLab the host of `origin`) and that the file does not have.
  `tests: [tests]` too, where the file has no `tests` and the commit checked out holds a folder `tests/` (#789): without it, `wb start --unattended` refuses the coder and the fixer.
  A line that is there is never written over: a pattern with another value stays as it is.
  `classed` and `build_files` are settings a person decides, and are never added.
- **It says each write first:** each file it adds, changes or removes, and each line it sets or adds, in the order it writes them.
  Then it writes, runs the check of `wb check` and says its result.
  `wb upgrade --dry-run` says the same and writes nothing.
- **What it writes over** is only the revision's own: the files under `.watchbill/revision/`, the manifest, and the two lines.
  It does so only when git holds everything under `.watchbill/` as committed, so git gives back every byte it wrote over.
  A write that fails part way puts back what it had written.
- **Refused with 1, writing nothing:** a path under `.watchbill/` that is changed, staged, not tracked or ignored by git; an installed version older than the one the repository is pinned to; a version that is not numbers separated by dots; a link under `.watchbill/revision/`, or for `.watchbill`, the manifest or `watchbill.yml`, which is never followed; a `watchbill.yml` the loader refuses, or one whose two lines are not one line each, or at whose end no line can be added, as one in flow form (`{…}`): the refusal names each line to add by hand.
  Versions compare as numbers: 0.10.0 is newer than 0.0.9.
- **The fetch lines of the plans and of the notes.**
  Where the remote `origin` is there and has no fetch line `+refs/watchbill/plans/*:refs/watchbill/plans/*` (#365), or none `+refs/notes/watchbill*:refs/notes/watchbill*` (#237, a pattern, so that a fetch ends with 0 where `origin` holds no notes yet), it adds each that is missing in `.git/config`, said with the other writes, and leaves each that is there.
  `wb upgrade` replaces the line `+refs/notes/watchbill:refs/notes/watchbill`, which the first build of #237 wrote and which names the one ref, and says so.
  It replaces the line `+refs/watchbill/*:refs/watchbill/*` of 0.12.0 with the line of the plans, and says so: a forced fetch by the old line, with `fetch.prune`, deletes the local jobs that `origin` does not hold.
- **The refs of 0.12.0 and the jobs of `wb add`** (#365, #655): each ref under `refs/watchbill/` that is not a plan's, a plan of 0.12.0 with `job.yml` and `sources/` or a job of `wb add` under `refs/watchbill/jobs/`, is named on standard error with how to take its text into a plan with `wb plan -b`, and none is changed.
  No command reads it.
  Where that is all there is to write, it writes it and runs no check and says no commit: nothing under `.watchbill/` changed.
- **The roles renamed** (#406).
  Where the pinned revision holds the roles `build`, `review` and `fix`, the lines `  rename  the role build to coder` and so on come first.
  Each role of `session_limits` in `watchbill.yml` under its old name is renamed, on its own line, and said as `  rename  .watchbill/watchbill.yml: session_limits: build to coder`; one written in another form is refused, to be renamed by hand.
  The project's own text of a role, `.watchbill/project/build.md`, `review.md` or `fix.md`, is put under its new name, `coder.md`, `reviewer.md` or `fixer.md`, and said as `  rename  .watchbill/project/build.md to .watchbill/project/coder.md`; where both names are there it is refused, for a person to put them together.
  Each rename is said before any other write.
  Until they are renamed, `wb check` and `wb start` refuse an old role of `session_limits`, and `wb prompt` and `wb start` an old project text of the role, naming `wb upgrade`.
  A plan's file, accepted on its branch, is never rewritten, and one whose `reads` has the old names is refused, as a key is not known (#656).
  Nothing on a plan's ref under an old name is read as the new (#656): a stamp, a marker or an answer under one is kept as a role not known, and a `[needs_person] <plan>.review` (or `.build`, `.fix`) is no needs_person of a role, so the whole ref is not as `wb` writes it ([The stamp on the plan's ref](sessions.md#the-stamp-on-the-plans-ref)), and nothing on it counts until a person repairs it, as by deleting the ref.
- **What it leaves** (#362, #733): the files under `.watchbill/issues/`, the folder of the plans' files before revision 0.13.0, the refs under `refs/watchbill/jobs/`, those of 0.12.0, and the plans of the old form.
  Each kind is one line `warning:` on standard error, with how many, and one line `hint:` with what to do, and a last `hint:` names `wb upgrade -n -v`; with `-v` (`--verbose`) each file and ref is named with its own command, and the revisions are whole.
  None is moved or deleted: a plan's files are on its branch, which `wb upgrade` does not touch.
  It is said with `--dry-run` and with nothing to do as well.
- **The role `unattended`** (#789).
  Where no key of `.watchbill/signers` on the default branch holds it, or the branch has no such file, two lines say so at the end, the second with how to grant it:

  ```
  the role unattended is there, and no key of .watchbill/signers on origin/main holds it
    (use "unattended" in the roles of a key of .watchbill/signers to grant it)
  ```

  Nothing is written for it: to grant it is a person's choice ([The signed acceptance](plans.md#the-signed-acceptance)).
  It is said with `--dry-run` and with nothing to do as well, and does not change the exit status; `-q` leaves it out.
  It is not said where the list cannot be read, or where the repository has no default branch, as there is then no list to look in.
- **Nothing to do:** a repository at the installed revision, its files, its manifest, its two lines, its patterns and the fetch line, ends with 0 and writes nothing.
  That is so right after an upgrade too, before the commit.
  The same version with another hash is upgraded.

The exit status:

- **0**: it wrote and the check holds, `--dry-run` said what it would write, or there was nothing to do.
- **1**: it was refused and wrote nothing, or it wrote and the check does not hold.
  The differences are said, and what was written stays.
- **2**: `wb upgrade` was used wrongly, the folder is not in a git repository, or `.watchbill/watchbill.yml` is not there; `wb init` sets Watchbill up.
