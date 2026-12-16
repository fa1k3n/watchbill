# The view

The folder a session works in: what it holds, how it is seen first, how it is taken away, a runner's hooks in it, and what still leaks from it.

## The view

Three questions settle confidentiality ([above](plans.md#confidentiality)).
The view answers the first and the third.

A session of the tester, the coder, the reviewer or the fixer of a plan with an accepted, committed file sees only the files its plan's file lists for it (#126).
The program keeps this limit, not the prompt.
Every other session that `wb start` starts runs in a view of every file of `HEAD`, in bubblewrap too (#202): the planner, and a role with no plan's file.
No session that `wb start` starts runs as the person with the checkout writable.

- **What it holds.**
  A new folder, `<state>/watchbill/views/<time>-<role>-<plan>/`, made by `wb` from the paths of `changes` and of the role's `reads`, as they are on the plan's branch, or on the default branch before it is there, whatever branch is checked out (#299).
  It is a new repository with one commit of those files, on a branch of the plan's branch's name, with no remote and no history of the repository.
  A path of `changes` that is not there yet is not made: the session may make it.
  A worktree or a sparse checkout would not do: `git show` reads every file from the history.
- **A local change stops the start** (#172).
  The view is made from `HEAD`, so a path of it that differs from `HEAD` in the index or in the working tree (changed, staged, deleted; a rename is named by both its paths), or a file marked `assume-unchanged` or `skip-worktree` that is changed, or any untracked file under a path of `changes`, would not be seen by the session, and its commits might not come back over it.
  `wb` names each such path under the heading `local changes:`, one to a line as `git status` says it, `  modified: <path>` or `  untracked: <path>`, the paths of `changes` first (#397), and ends with 1, before the stamp is posted and before the view is made.
  A folder that is a git worktree or a repository of its own is one line with its count, as `  untracked: .claude/worktrees/ (20 git worktrees)`. Where every path is untracked, the step said is to have git ignore them, in `.git/info/exclude` or `.gitignore`, beside `--ignore-local`, and not to commit them.
  Where every such path is under `reads` only, the refusal is a guard (`guard:`), and `--ignore-local` passes it: the session sees `HEAD`'s file.
  A change under `changes` is a limit (`limit:`), never passed, and the message says so.
  A start that went on with it has the line `local: ignored <n>` in its stamp, after `view:`, and the file `local` in its session's folder; without it the stamp has no such line.
  An untracked file under `changes` is named also when it is ignored, by the checkout's rules or by the person's own: the fast-forward at the end writes over an ignored file without a word, so the most restrictive applies.
  An untracked file under `reads` is not in the view and is not named.
  More than 20 paths of one list are said as the first 20 and a count.
  The planner and a role with no plan's file are checked over the whole tree ([A view of the whole tree](#the-view), below).
- **Where it runs.**
  In bubblewrap (`/usr/bin/bwrap`, from the package `bubblewrap`): the view at the path of the checkout, writable, so that `{checkout}` of the prompt is right.
  `/usr`, `/etc` and `/sys` are there read-only, `/tmp` and `/run` are its own, and the home folder is an empty one of its own, with the runner's `binds` in it.
  The checkout's `.git` and `.watchbill/`, the folder of the organisation's file and the person's other folders are not there.
  The variables `GIT_*` are not handed in.
  The network is its own, below.
- **The network** (#195).
  The sandbox has a network of its own (`--unshare-net`): only its own loopback.
  No service of this machine (`localhost`, a database, a local model server) and no other host is reached from it, but through `wb`'s proxy, and the proxy lets through only the endpoints of the runner's `reach`.
  - **The proxy** runs in the `wb` that waits for the session, outside the sandbox, on a Unix socket in `<state>/watchbill/out/<view>/net/`, which the sandbox holds read-only at `/run/watchbill/net`.
    No port is opened on the machine.
    It takes `CONNECT <host>:<port>` alone, to an endpoint of `reach` alone, the same name or address and the same port: `wb` resolves the name outside and passes the bytes both ways unread, so it never sees inside TLS.
    Plain HTTP is refused, to an endpoint of `reach` too, but to a plain endpoint (below), and so are a request not read whole within 10 seconds, a head over 8 KiB, and a connection over 64 open at once.
    A refusal is answered `403` with one line, `wb: <why>`.
    An endpoint of `reach` that cannot be connected to is answered `502`.
  - **A plain endpoint** (#336).
    An entry of `reach` written `http://<host>:<port>` is plain, and is taken only where its host is `localhost`, `127.0.0.1` or `[::1]`: this machine, where a model such as Ollama serves plain HTTP.
    `https://` and every other scheme are refused, and an endpoint elsewhere still takes `CONNECT` alone.
    To a plain endpoint the proxy also takes a request in absolute form, `<method> http://<host>:<port>/<path> HTTP/1.1`, as a client sends it through `HTTP_PROXY`: the host and port must be the endpoint's, and the head must have one `Host:` header that names the same host and port.
    The proxy reads the head under the same limits, connects only to a loopback address, sends the request on in origin form, `<method> /<path> HTTP/1.1`, and then passes the bytes both ways unread.
    It refuses a plain request to any other host or port, to an endpoint that takes `CONNECT` alone, with a `Host:` header that differs from the target, has no port or is given twice, and one with a user, a fragment or no path.
    It takes `CONNECT` to a plain endpoint too.
    What passes to a plain endpoint is not encrypted, and `wb doctor` says so.
    The client must use `HTTP_PROXY`: inside the sandbox nothing listens on `localhost:11434`, and a client that goes there directly reaches nothing.
  - **The way in.**
    The program of `wb` is bound read-only at `/run/watchbill-forward` and runs first in the sandbox: it listens on `127.0.0.1:3128` of the sandbox's own loopback, starts one copy of itself that passes each connection to the proxy's socket, and runs the runner's `start` in its own place, so that the session keeps its process, its signals and its terminal.
    The runner is given `HTTPS_PROXY`, `https_proxy`, `HTTP_PROXY` and `http_proxy`, `http://127.0.0.1:3128`; `ALL_PROXY`, `all_proxy`, `NO_PROXY` and `no_proxy` are taken out, so that nothing goes around the proxy.
    The resolver of this machine is not in the sandbox.
  - **A runner with `reach: []`** gets no proxy and no forwarder, and the eight variables are taken out: the session reaches no network.
    A runner with no `reach` key at all is refused before that (#398): `wb start` ends with 1, in the words of `wb doctor`, naming the runner and the organisation's file, and says to add `reach: [<host>:<port>]` or `reach: []`.
  - **What is said.**
    Before the session `wb start -v` says the endpoints it reaches, or that it reaches no network.
    The stamp has the line `reach:`, and the lines of the start the file `reach`.
    Each connection refused is a line of the file `refused` of the lines; nothing is said on the terminal while the session runs, and after it `wb` says once how many were refused: `the proxy refused <n> connections; see wb log <plan>`, which lists the hosts from the signed end (#733). For a change with no plan it names the file.
    A session that ends with 0, commits nothing and leaves nothing for `wb` to post is said on one line, `the <role> committed nothing`, and where the runner has `reach: []` it adds `and the session reached no network` (#398).
    A refusal does not change the exit status.
  - **How it ends.**
    The forwarder is the session's child, in the sandbox's own process namespace, and ends when the session ends.
    When bubblewrap has ended, `wb` stops the proxy before it takes the commits back: it takes no more connections, shuts each open one down, and removes the socket.
- **A terminal.**
  Where the kernel lets a program type into its terminal (`TIOCSTI`), a session could type into the person's shell after it ends.
  `wb` gives a session in a view no controlling terminal then.
  Where `/proc/sys/dev/tty/legacy_tiocsti` is `0`, as on Fedora, the kernel refuses it, and the session keeps its terminal.
- **What comes back.**
  When the session ends, `wb` takes each commit of the view, in order.
  A commit that touches a path outside `changes`, under `.watchbill/` or under `build_files` of `watchbill.yml`, a merge or a submodule is refused, with the paths named: nothing of it or after it is taken, and `wb` ends with 1.
  The tests are frozen (#371): a commit of the build or the fix that changes, adds over or deletes a path that a commit of the tester changed, or a path under `tests` of `watchbill.yml` that the branch held when the session started, is refused in the same way, naming the path and, for the tester's path, the tester's commit.
  `tests` is a list of files and folders from the root of the repository, never a pattern; `wb init` proposes `tests: [tests]` where the repository has that folder, `wb upgrade` adds it where the key is missing and the commit checked out holds the folder (#789), and `wb doctor` warns where `tests` is not given: only the tester's paths are then frozen.
  The tester's commits are those that the signed ends of the tester's sessions on the plan's ref name (`taken back:`), and their paths are read with `git diff --name-only`, never from what a session writes or says. Where they cannot be told, `wb start coder` and `wb start fixer` end with 1 before anything is posted, and say why.
  A new file under `tests` comes back, and is frozen for the sessions after it. A role with no plan's file is held to `tests` alone. `--take-back` refuses as the end of a session does. The tester is not held to it.
  A test written in a source file that the build must change cannot be frozen, as a path is the unit: the planner asks new tests in files of their own, and where a plan's tests must sit in a source file a person accepts it, and the plan's file names the files under `tests_in_source`. The freeze passes those paths alone, and the review is then the only check.
  The commits before it are put on the branch the stamp names, with their messages and authors (#296), never on whatever branch is checked out.
  Where that branch is checked out, they go on by a fast-forward of the checkout, which moves the working tree too, as git would; where a local change to a path they change is in the way, nothing is taken, nothing is written, `wb` ends with 1 and names the paths (#299).
  Where it is not, only its ref is moved, by `git update-ref` with the value it had, and `wb` says so: the branch checked out, the index and the working tree are as they were.
  Where it is not there, it is made at the commit the view was made from; where it is there, its commit is that one or a descendant of it whose changes touch no path the commits change.
  The view's own branch has the stamp's branch's name, and the session commits on it.
  Where the branch was made, moved or deleted while the session ran, or is checked out in another worktree, nothing is taken, `wb` ends with 1, and the view is kept.
  No start asks for a checkout of the stamp's branch (#299): the view is made from that branch whatever is checked out, so the session runs in its tree.
  `--ignore-branch`, which passed a guard of a checkout on another branch before #299, is used wrongly (2).
  Just before it moves a branch, `wb` reads the branch checked out again, and moves nothing where it changed.
  A file entry of `changes` covers that path only, never a path under it; a folder covers the paths under it (#192).
  `wb` decides it from `HEAD` of the checkout, never from the view, and asks `HEAD` first: an entry that is a folder there is a folder, and one that is a file there is a file, also when it is written with a `/`.
  For an entry that is not there, the `/` at its end decides: with it a folder, without it a file, so a new folder is written `docs/`.
  A path with a part `.git` in any case, or one git refuses to check out (the forms NTFS and HFS+ read as `.git`, `.gitmodules` as a link), is refused like a path outside `changes`.
  Before a commit is put on the branch, `wb` refuses a commit with a tree that is not in the form git writes (a name twice, a mode git rewrites such as `100664`, entries not in git's order), and checks that what the commit it made changes is what the view's commit changed, path for path, mode and file; a commit that differs is refused, and none after it is taken.
  Work left uncommitted in the view is named and not taken.
  What the project's git ignores is not work left (#159): `wb` judges it by every `.gitignore` of the checkout's `HEAD` and the checkout's `.git/info/exclude`, read from the checkout and never from the view, so a session cannot widen them, and a `node_modules/` that the project ignores neither keeps the view nor is listed.
  The person's global ignore file is not read.
  Where more than 20 paths are left, `wb` says how many, the first 20, and that the whole list is in the file `back` of the session's folder ([The lines it leaves](sessions.md#the-lines-it-leaves)).
  A path from the view, and a commit's subject, is said and written escaped (#167: control characters, line and paragraph separators, bidi controls and the backslash), so a file name cannot add a line or send escape codes to the terminal.
- **The push is the person's** (#151, #658).
  A view has no remote, and the session holds no login to the code host: the prompts of the planner, the tester, the coder and the fixer say to commit and not to push or open a change, and no role's row of the rule table allows a push (the planner's since #202).
  When commits were taken onto the branch, `wb` says on standard error how to look at each commit taken, `git show --stat <commit>`.
  `wb` pushes no branch and opens no change, after any session and after `--take-back`: it says that nothing is pushed, then the commands that would, and runs none of them: `git push origin <branch>` and after a coder `draft_change` with `{branch}` filled, or that the line is not there, as 0.0.9 did (#145).
  `wb` still pushes its own refs, `refs/watchbill/plans/<plan>` among them, as a stamp is pushed.
  From #151 to #658 `wb` pushed the branch and opened the change as a draft itself; `--no-push`, which kept it from doing so, is no longer known (2).
  - **No notes** (#680).
    `wb` writes no note in `refs/notes/watchbill` and pushes none, at the end of a session or by `--take-back`.
    The signed end of a session names the commits taken back, one line `taken back: <hash>` each, oldest first, with `seconds: <n>`, how long it ran, and, where the proxy refused connections, `refused: <count>` and a line `refused to: <host>:<port>` for each place, each once, at most 20; a place that cannot be read, or that holds `@` (user info, which may be a secret), is counted and not named.
    The same places are the last lines `wb start -v` says, each with how many times it was refused, under a heading (#708):

    ```
    Hosts the proxy refused:
    	platform.claude.com:443 (35 times)
    ```
    Before #680 each commit taken back got a note naming the stamp (#237). Since #657 nothing reads a note: `Left behind:` of `wb status <plan>`, which named the notes ref where a note named a stamp of the plan (#368), is gone.
  - **The description** is written by the coder's session to `{description}`, the file `/run/watchbill/description` in the sandbox: a new empty folder of `wb`'s own, `<state>/watchbill/out/<the view's name>/`, bound writable at `/run/watchbill`, outside the view's tree, so that it is never a commit.
    `wb` removes the folder after the session; it opens no change with the description (#658): after a coder it says the description it read, after the command that opens the change, for the person to give that command on standard input, or that the session wrote none.
    `--description` is taken by `wb start` only with `--prompt`, `--stamp` or `--parts`; otherwise it is used wrongly (2).
  - **Whose account.**
    The person's own login of `gh`, `glab` and git, outside the sandbox.
    The session never sees either: the variables `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `GH_CONFIG_DIR`, `GITLAB_TOKEN`, `GLAB_TOKEN`, `GITLAB_ACCESS_TOKEN`, `GLAB_CONFIG_DIR`, `OAUTH_TOKEN`, `GLAB_CLIENT_CERT_PASSWORD`, `CI_JOB_TOKEN`, `CI_REGISTRY_PASSWORD`, `CI_DEPENDENCY_PROXY_PASSWORD`, `CI_JOB_JWT`, `CI_JOB_JWT_V2`, `SSH_AUTH_SOCK`, `SSH_ASKPASS` and `DBUS_SESSION_BUS_ADDRESS` (the session bus leads to the keyring `gh` keeps its login in) are not handed in.
    They are named one by one, never by an ending such as `_TOKEN`, which would take the runner's own login of its model too.
    A runner's bind is refused with 1 before anything is posted where it holds or lies in `~/.config/gh`, `~/.config/glab-cli`, `~/.ssh`, `~/.git-credentials`, `~/.config/git/credentials`, `~/.netrc`, the same three of `gh`, `glab` and git below `XDG_CONFIG_HOME`, the folder `GH_CONFIG_DIR` or `GLAB_CONFIG_DIR` names, `keyring`, `gnupg`, `gcr` or `bus` below `XDG_RUNTIME_DIR`, or the folder of the socket `SSH_AUTH_SOCK` names, and where it is `XDG_RUNTIME_DIR` or a folder that holds it.
    A folder below `XDG_RUNTIME_DIR` that is none of those is let through.
    The network is not unshared, so an abstract Unix socket of the host is reachable from the sandbox; the address of the session bus is taken out for that reason too.
- **What is left.**
  The view is removed when all of it was taken back.
  It is kept, and named, when anything was refused or left uncommitted.
- **Taking a kept view back** (#223).
  `wb start <role> <plan> --take-back` takes back the newest kept view of that role and plan, and starts and posts nothing; the word is for the owner to settle.
  It is the end of a start that was cut off, and it goes through the same path as the end of a session (`view::take_back`): each commit in order, the same refusals, the same `back` lines, the same way onto the branch of the view's stamp, the view's objects read through a repository of `wb`'s own, and no hook, setting or attribute of the view run.
  It says first the view, the role and round of its stamp and each commit with its subject, as `wb view` and `wb status` read it, then takes it.
  The commits go onto the branch of the view's stamp, whichever branch is checked out (#296): its commit must be the one the view was made from or a descendant of it whose changes touch no path that a commit of the view changes; otherwise it ends with 1, naming the path, and takes nothing.
  The commits then go on top of it.
  Where it is not there, it is made at the commit the view was made from.
  Work left uncommitted is named and not taken, and the view is kept.
  A session that still runs, with its `wb` alive, is not taken back.
  Before it takes, it reads the header of every object the commits add, in `wb`'s own store where the take reads them, and counts the commits, each git run within 3 seconds, so a view that git would wait on (a FIFO for an object) ends with 1 within seconds and takes nothing.
  During the take each git run ends within 60 seconds and the whole take-back within 300 seconds.
  It says every commit it will take, or the first 200 and `and <k> more`, and takes exactly that many: if the count found at the take differs, it ends with 1 and takes nothing.
  Where the lines of the take-back cannot be written it ends with 1 and says that the commits are on the branch.
  Every git run in `wb`'s temporary store reads no setting of the system or of the person.
  What it did is appended to the file `back` of that start's folder, after a line `take-back`, and `wb status` reads what is left from the lines after the last one.
  It ends with 0 when all of the view was taken and removed, 1 when anything was refused or left, and 2 when it is given with any other option of `start`, or with no plan.
  A reviewer or a fixer started with `--change` and no plan has no view to take back this way.
  Where the view is of the last stamp of the plan, that round has no end, and its session no longer runs here, the take-back that brings its work in writes the end of the round in the same act, `end: brought`, on the plan's ref, and pushes it (#751).
  The end names the commits taken back, and the branch and its head where the view went; it has no `seconds:`, as how long the session ran is not known.
  Where the session was cut off, a view that is gone or holds nothing to take back ends the round with `end: interrupted` (#718).
  Where the end could not be written or pushed, the commits stay on the branch, a `limit:` says that the end is not recorded, and the status is 1; the next `--take-back` writes it, as `brought` where the lines of the start say what was taken and the branch still holds it.
  Where the branch holds only some of what was taken, or the lines of the take-back could not be written, the end names the commits that are known, and no branch and no head.
  Where the branch holds none of it, that is said, and a round cut off ends `interrupted`.
  Where the branch is not in this repository, as after a merge that deleted it, no end is written: a `limit:` says so, and the status is 1.
  Make the branch again and take back once more, or go on with `--ignore-held`.
  No end is written over a questions commit that is left to be pushed by hand, so that its push still goes through: the limit names the push, and the next `--take-back` writes the end after it.
  That holds for a view that a take-back brought in.
  Where the end of the session itself brought everything in, no view is left and `--take-back` writes no end, also after the push: `--ignore-held` is the way on.
  A round with no start on this machine may still run on another, and is never ended from here.
- **A plan held by a session** (#718).
  While the last stamp on the plan's ref has no end, every `wb start` of the plan, of any role, ends with 1 before anything is posted or written.
  Where its session runs on this machine (the start whose `stamp` holds that stamp's text, not another of the same role and round), it is a limit: it names the role and round, the start folder and since when, and no flag passes it.
  Where none runs here, it is a guard: it says that the round was cut off here or runs on another machine, and names `wb start <role> <plan> --take-back` with the role of that stamp, and `--ignore-held`.
  `--ignore-held` passes that guard alone, for a round whose end will never come, as one left with no end on purpose; it is not used with `--take-back` or `--unattended`, and the stamp holds no line for it.
  `--ignore-kept` passes neither, and `wb start -n` lists them as `blocked: limit: …` and `blocked: guard: …`.
- **A kept view is seen** (#222).
  A session whose commits were never taken back, because `wb` was ended before it or the commits were refused, leaves its view with the work in it.
  The next `wb start` of the same plan, from any role, ends with 1 before anything is posted and names each such view: its folder, the role and round of its stamp, each commit not taken as `<commit> <subject>`, and each path left uncommitted.
  It says how to take it back, `wb start <role> <plan> --take-back`, and that the folder can be removed.
  The refusal is a guard (`guard:`): `--ignore-kept` goes on, passes this check alone, and the stamp says `kept: ignored <n>`, after `local:`.
  `<n>` counts every view that the file `folder` of a start of the plan names, with work in it or not, so it can be more than the start without the flag would have named.
  A view of more than 200 commits is said as the first 200 and `and <k> more`, in `wb clean -n` and in the refusal.
  `wb status <plan>` prints `cut off: <role> round <n>, <folder>` for a session whose `outcome` still says `running` and whose `wb` is gone.
  Since #657 `wb status` and `wb status <plan>` name no kept view: they say one line on standard error, `wb status: <n> views left behind on this machine (use "wb clean" to bring in their work or remove them)` (`1 view`, `its work`, `it` for one), whatever `status_hints` is, and read no view to say it; `wb clean -n` says what each holds.
  A stamp of the tester, the coder or the fixer puts a plan at its step only where a commit of its round came back (#300): a round whose start on this machine left a file `back` with no line `taken:` counts for no step, and `wb status <plan>` says `<role> round <n>: no commit came back`.
  A round with no start on this machine, or with a start that left no `back`, counts by its stamp: `wb` writes no trailer on the commits it takes back, so another machine cannot tell a round from the branch.
  The review and the planner are not held to a commit.
  A view with no commit not taken and nothing left uncommitted is not named.
  They read the state folder of this machine only, and the view as described next.
  They write nothing but that temporary repository.
- **How it is read.**
  Once the session has run, the `.git` of the view is the session's.
  `wb` never runs git with its settings, which would run outside the sandbox a command the session wrote there: it reads the view's objects through a repository of its own, and its `HEAD` from the files.
  The same holds for `wb start` and `wb status` when they look at a kept view: they read nothing in it without a bound, open nothing that is not a plain file, run no hook and use no setting of the view; every git run on a view ends after 3 seconds, and the view then counts as `not read`.
  The commits are read through the checkout's own repository with the view's objects as alternates, which writes nothing; only the paths left uncommitted need an index and the ignore rules, which are written as a temporary repository in `$TMPDIR` and removed after (a Ctrl-C, a termination or a kill of `wb status` can leave it).
  All the git runs on one view end within 20 seconds in all, besides the 3 seconds of each, and a time-out is said as one, naming the git command.
  The tests of `wb` set the 3 seconds and the 20 seconds by two variables, `WB_TEST_RUN_BOUND` and `WB_TEST_VIEW_DEADLINE`; only a build with debug assertions reads them, which the RPM's build does not, so no such value changes `wb` as installed.
  No config of the person is read by those runs, so no filter driver runs on the view's files.
  A session whose `outcome` says `running` with its `wb` alive is skipped, and its view is not read.
  `--ignore-kept` runs no git on any view: it counts the views the lines name.
  A reviewer or a fixer started with `--change` and no plan writes no `folder`, so its kept view is not seen: a limit of this piece.
- **A view of the whole tree** (#202).
  The planner, which reads the whole code by its role, and a role started with no plan's file (#116), also a reviewer or a fixer of a change with no plan, run in a view of every file of `HEAD`, made as any view is: a new repository with one commit, no history, no remote and no other object of the repository; a submodule is left out.
  The files are copied by git's own checkout from the view's index (one pack of the blobs of `HEAD`, streamed from the checkout into the view), never one `git show` for each.
  Before the session `wb start -v` says `the view holds the whole tree of HEAD: <n> files, <bytes> bytes` on standard error.
  There is no limit: a large tree is a slow start.
  The checkout's `.git` is in no sandbox: a hook, a ref, a replace ref or a setting that a session writes in its `.git` is the view's, and `wb` never runs git with it.
  The stamp's `view:` is `none`, as there is no list to hash.
  - **The planner's view** is writable, but for `.watchbill/` other than `.watchbill/plans/`, which is read-only (#295, which reversed #202's read-only tree after a trial in which the planner could not list the tests it guards).
    A build, `needs` and the tests may write in it, a `Cargo.lock` or a `target/` among them; what they write stays in the view and goes with it, and a path left uncommitted beside its plan's file is neither said nor keeps the view.
    A write under `.watchbill/` but `.watchbill/plans/`, `.watchbill/watchbill.yml` among them, fails inside the sandbox.
    Only its plan's file, `.watchbill/plans/<plan>.yml`, comes back, as a plain file and by the same take-back as any view: a commit that changes any other path, another plan's file or a `Cargo.lock` too, is refused with 1, naming the path, and nothing of it or after it is taken.
    The planner commits it with `git add -f`, as `.watchbill/plans/` is in `.gitignore`.
    `wb` puts nothing on a branch: it takes the file of the last commit and writes it on the plan's ref as one commit `[file] <plan>`, signed with `start`, after the round's stamp, and pushes the ref with no force, as the stamp is pushed (#404).
    Its prompt says to push nothing, as those of the tester, the coder and the fixer do, and nothing is said for a person to push.
    A plan begun before, whose file is on its branch alone, has it read from the branch once by the next round and written on the ref, with a line that says so; `wb` removes nothing from the branch.
    Where the branch its view is made from is checked out, any local change in the checkout stops it before anything is posted: a file changed, staged or deleted, a file marked unchanged that is changed, and an untracked file that git does not ignore, each named.
    `--ignore-local` passes them all but a change to its plan's file, which is never passed, untracked and ignored too; the stamp then says `local: ignored <n>`.
    An ignored file elsewhere, such as a build folder, does not stop it.
    Its view holds the classed paths with the rest: the planner is not checked on the class, as it changes only its file, and classed code is still not worked on by any other role until #65 ([Classed code](sessions.md#classed-code)).
  - **The view of a role with no plan's file** is writable, but for `.watchbill/`, which is read-only.
    What comes back is any commit that keeps out of `.watchbill/` and `build_files` and that git takes, by the same take-back as any view: a commit that does not is refused with 1, naming the path.
    It is checked for local changes over the whole tree, as the planner is, and `--ignore-local` passes every one: the stamp then says `local: ignored <n>`, and the session sees `HEAD`'s files.
    `wb` says before it starts that the view is `HEAD`'s.
  - **Nothing untracked is written over.**
    At every take-back, of any view, onto the branch checked out, a commit that adds a path the checkout holds and does not track, ignored or not, is refused with 1, naming the path: the fast-forward would write over it without a word.
    Such a path cannot be known before the start.
  - **Taking it back later** works as for any kept view, by the rule its session ran under: the stamp's `view:` says it, and where the plan's file on the plan's ref now gives another `view:`, nothing is taken, and `wb` says both.
    Then `wb start planner <plan> --take-back` takes back the planner's plan's file alone, onto the plan's ref, and a role whose plan has no file takes back by the rule above.
- **The stamp** has the line `view:`, after `time:`: the SHA-256 of the list of paths, one to a line, as the file `view` of the lines holds it, or `none` for a view of the whole tree.
  `wb prompt --stamp` gives the same line: it says what was handed out, as the model and the effort do.
  For a session in a view the line `level:` follows it (#209).

### Seeing a view first

`wb view` shows what a session of a role will see, before it starts, and says for one file whether it is in the view and why (#173).
A list that falls short is found before a session is spent on it.

```sh
wb view 54 coder              # the paths of the coder's view, and nothing else
wb view 54 coder --in         # what of the root the view holds, one level deep
wb view 54 coder --out src    # what of src/ the view leaves out, one level deep
wb view 54 src/brake.c        # in or out, for each role, and why
```

- **`wb view <plan> <role>`** prints the paths of the view of that role, one to a line: the list the start makes the view from, `changes` and then the role's `reads`.
  It prints nothing else: no level, no line `view:` and no local changes.
  It ends with 0.
- **`--in [<folder>]`** prints what of `HEAD` the view holds in the folder, one level deep: each file directly in it, written as its path from the root and not the name alone, and then `<count><tab><folder>/` for each folder below it, with the count of the files of the view under it.
  **`--out [<folder>]`** prints the same for what the view leaves out.
  With no folder it is the root.
  A folder is a path from the root, with or without a closing `/`.
  Both print names and counts only: why a file is in or out is `wb view <plan> <path>`.
  A folder that is not in `HEAD` ends with 1; a path that is a file, or a folder that starts with `/` or holds `..`, ends with 2, the file with the words to use `wb view <plan> <path>`.
  A file of the view that is not yet in `HEAD` is not counted.
  `--in` and `--out` together end with 2.
- **The level, `view:`, the model, the effort and the runner** are in the stamp: `wb prompt <role> <plan> --stamp` prints `level:` after `view:` (#209), for every role, as every session that `wb start` starts runs in a view (#202).
  The level is that of the repository as `--parts` of the planner gives it (the organisation's file, else the line `confidentiality:` of `watchbill.yml`); where `watchbill.yml` gives no level that holds (a level that is not on the organisation's list), it is the most restrictive level of the organisation's file, and `wb prompt` says why on standard error; it is written `not known` only where there is no organisation's file and no line `confidentiality:`, and then nothing is said.
  `--stamp` takes `--runner` as `wb start` does.
  The local changes are named by the start, which refuses on them (#172).
- **`wb view <plan> <path>`** takes a path from the root of the repository, as the plan's file writes it.
  A word that is a role is the role: a folder named `build` is written `./build`.
  It prints one line for each role with a view, the tester, the coder, the reviewer and the fixer: `build: in: reads.build, line 9 of .watchbill/plans/54.yml: include`, with the list and the line of the plan's file that hold the path and the entry as written; or `review: out: <why>`.
  The reasons are, in this order: under `.watchbill/`; a path git does not take (#192); listed, and not in `HEAD`, with the list and the line (a session may make a path of `changes`); a submodule; ignored by the checkout, with the rule, and not in `HEAD`; not in `HEAD`; under `build_files` and not listed; not listed.
  A folder that is not listed, and holds paths that are, is out, and they are named.
  It ends with 0 when the path is in the view of at least one role, and with 1 when in none.
- **Ignored** is asked of git in the checkout: the `.gitignore` files of the working tree and `.git/info/exclude`.
  The person's global file is not read.
- **No list of paths.**
  A plan with no file, or one not accepted or not committed, ends with 1: with no file, `wb view` says that the role would run in a view of every file of `HEAD`, with `.watchbill/` read-only; otherwise it gives the reason `wb prompt` gives.
  `wb view <plan> planner` ends with 1, saying that the planner runs in a view of every file of `HEAD`, writable, with `.watchbill/` read-only but for `.watchbill/plans/`.
- **It only reads.**
  It makes no view, runs no pattern of `watchbill.yml`, posts nothing, writes nothing, not in the state folder either, and asks nothing of the network.
  `watchbill.yml` is read as `HEAD` has it (#186): where the working tree's file differs, `wb view` says so in one line on standard error and goes on with the file of `HEAD` (#254); a file missing from the working tree but in `HEAD` counts as differing; where it is not in `HEAD`, it ends with 2.
  A word that is not known, or a path that starts with `/`, holds `..` or names the root, ends with 2.

### Seeing the history of a plan

`wb log <plan>` prints what was done to a plan, as `git log` prints a branch (#177): one entry for each commit of its ref that counts, oldest first.
A stamp says its role, round, model, effort, revision and time, `Started: unattended` where its stamp has `started: unattended` (#650; with `--oneline`, `, started unattended`), and who signed it, and, from the signed end of its session alone (#680), how it ended (`Ended:`), how long it ran (`Ran:`) and the commits taken back, which are no entry; no `outcome` and no note is read.
The questions and the answers are entries that say which, and a `needs_person` commit is an entry with its role and its reason, cut as `wb status` cuts it; a commit that the end names and that does not descend from the stamp's base is marked `Not from Base`; the end of a session names its session, branch and head, a checkout names its session, and an entry written after a session that a checkout went back to says so; a `[revert]` marker says what it took back, and the stamp it took back stays in the log and says so.
A commit that does not count is no entry and is said on standard error, and a ref that is not as `wb` writes it prints nothing, as `wb status` says it.
`--oneline` gives one line to each entry.
It reads git alone and writes nothing, and ends with 0 when the history is printed, 1 when the plan has none, a commit did not count or git could not be read, and 2 when it was used wrongly or the repository is not set up.
It ends with 1 for one commit that does not count although it prints the others, as it says the history does not hold whole; `wb status` lists such a commit and does not judge the ref.

```
wb log 54             # every step of plan 54, oldest first
wb log 54 --oneline   # one line to each step
```

### Taking away what is done

`wb clean` is a new command (#176): none of the others takes away what `wb` left on the machine, and since #657 it is the one way to bring in or remove what sessions left.
`wb clean -n` shows it; `wb start <role> <plan> --take-back` takes one role's work back and removes only that view.
In the trial of 0.0.9 every view was kept, and a person removed them by hand with `rm -rf`.

```
wb clean -n               # Would bring in <folder>: <what it holds> / Would remove <folder> / Keeping <folder>: <why>
wb clean                  # Bringing in <folder>: ..., Removing <folder> ..., each before it is done
wb clean <view>           # removes that view with its work
```

- **What it brings in** (#657): a view of this repository whose session ended and does not run, that git could read, that holds a commit not taken back, and whose plan is not done.
  A fixer's view is kept, and not brought in: its answers went with its session, and `wb start fixer <plan> --take-back` checks its fixups against every finding.
  Its work comes back as the end of a session brings it in: the take-back onto the branch of its stamp, by its stamp's `view:`, through the checks of the end of a session; then, on standard error, what the end of a session says since #658: `git push origin <branch>`, and after the coder the command that opens the change as a draft (`draft_change`, filled) and the description the session wrote (S25).
  Where the round of the view has no end, as where its end could not be pushed, `wb clean` writes it in the same act, `end: brought`, and pushes it, as `wb start --take-back` does (#751).
  `wb clean` runs neither command: it pushes no branch and opens no change, whatever `watchbill.yml` holds; a person does.
  Where a start keeps its view, it keeps the session's description beside it, as the file `description` of the start's folder, read with the checks of `/run/watchbill/description`, as the session's folder at `/run/watchbill` is removed; with none kept, `wb clean` says so and names the file of the start's folder where it looked.
  The view goes once all of it came back, as after a session, and is kept where a path is left uncommitted or a commit is refused; then `wb clean` ends with 1.
  Where one view cannot be brought in, it is kept, the others are still cleaned, and `wb clean` ends with 1.
  The word says the direction (S23): the work is brought in from the view, and nothing `wb clean` says in its own words speaks of taking back. A commit's subject, a branch, a path and what git says are said as they are.
- **What it removes without being told:** a view of this repository whose session ended, that git could read, and that holds no commit not taken back and no path left uncommitted.
  A commit that a take-back took (`took:` in the `back` of its session, #277) is taken.
  The choice is one function (`clean::act`).
  Then the start folders (`<state>/watchbill/sessions/<time>-<role>-<plan>/`) of each plan of this repository that is done, as the file `folder` of each names it; it keeps those of a plan that is not done, of a session that runs, of a start whose view is still kept, and of a start whose `folder` names no commit of this repository.
- **What "work left" is:** the first-parent commits from the commit the view was made with to its `HEAD`, and the paths that are not committed (#222, #277).
  A commit on another branch of the view, a stash, or a commit that the session reset away is not seen, and the view is removed with it.
  The session's `wb` is known to be alive by its process ID and its start time, which is read on this machine: a view of a `wb` that runs on another host that shares the state folder, or under another name than `wb`, reads as cut off.
  The state folder is per machine and per person (`XDG_STATE_HOME`).
- **What it says first:** on standard output, one to a line, `Bringing in <folder>: <what it holds>`, `Removing <folder>` or `Keeping <folder>: <why>`, each before it is done, and `Brought in <k> commits from <folder> onto <branch>` after a bring-in.
  `<what it holds>` is `1 commit not taken, 2 paths uncommitted`, or `not read: <why>`.
  The words of a removal are those of `git clean`.
  `--dry-run` (`-n`) says `Would bring in`, `Would remove` and `Keeping`, and after a `Would bring in` that would also end its round, `Would write the end of <role> round <n>: brought` (#751), one to a line and nothing else, and changes nothing; it does not run the checks of a bring-in.
  `-q` leaves out `Keeping` and `Brought in`, and keeps what is said before a write.
- **A view with work left** that is not brought in is kept unless it is named: `wb clean <view>`, with the name of its folder or its whole path as `wb clean -n` prints it, removes it with its work, and says first each commit (its short name and subject) and each path it loses, 20 of each at most and then `and <k> more commits` or `and <k> more paths`.
  Naming it is the waiver; there is no `--force`.
  Only a view of the listing is taken: a path elsewhere, `..` or a link is refused.
- **Never removed:** a view that git could not read (a FIFO for an object, a view that is not as `wb` made it), and a view whose session runs, named or not.
  A view whose session was cut off is kept unless it is named, and is never brought in.
  `wb clean` never removes the checkout or a branch, and it removes only a folder directly below the folder of the views or of the start folders.
- **A plan that is done** (#282): a view that was read, whose session ended and whose commits are all in the default branch, with no path uncommitted, is removed where its plan is done ([A plan is done](plans.md#a-plan-is-done)).
  A commit of a view is in the default branch only where that very commit was merged: a take-back makes new commits, and those it took are not counted as left.
  A done plan's view with a commit that the default branch lacks is kept and named, and never brought in.
- **Only views and start folders:** `wb clean` handles kept views and start folders, and nothing else.
- **A session that is starting:** `wb start` writes `outcome: running`, with its process ID and start time, before it writes the file `folder` and before it posts the stamp, so a view is never without the mark of a `wb` that is alive, and a view named to `wb clean` while its session starts is not removed.
- **The exit status:** 0 it is done or there is nothing to do; 1 a view could not be brought in or removed, or a named view is not removed (not a view of this repository, not read, its session runs), written as `wb clean: limit: …`; 2 it was used wrongly or this folder is not in a git repository.

### A runner's hooks

A runner may run programs of its own on its events: Claude Code's hooks, which a team may use to keep a recorder of what each session does.
In a view, a hook runs inside the sandbox (#160).
It finds only what the sandbox holds: the system's folders, the view, and the runner's `binds`.

- **Its program, and what it reads**, go in the runner's `binds`, read-only: the program, the interpreter it runs if that is not under `/usr`, and the files it reads.
- **What it writes** (a recorder's inbox) goes in `binds` as `{writable: <path>}`.
  The session can write there too, as it runs as the same person: what is there is the session's claim, not evidence.
  A recorder that must be trusted reads what it is handed as such.
- **A program in the checkout cannot be bound**, since a bind that holds or lies in the checkout is refused.
  A hook whose program is a file of the repository runs only where the view holds that file.
  Otherwise, its program is installed outside the checkout and bound there.
- **A bind for a hook is a bind of the runner**, and passes every check a bind passes: not in or over the checkout, the folder of the organisation's file or the state folder, and no login of the code host (#151).
- **A hook does not reach out over the network** to a service on the machine: an open port would be a way out of the sandbox for the session.

Before a session in a view starts on a runner whose program is `claude`, read past `env` and its `NAME=value` words ([Confidentiality](plans.md#confidentiality)), `wb start <role>` reads Claude Code's settings: the person's `~/.claude/settings.json`, and the project's `.claude/settings.json` and `.claude/settings.local.json` as `HEAD` has them.
Each is read only as a plain file of 1 MiB or less, by the one loader of `wb`: the file itself is never read through a link, and `~/.claude` must be a plain folder too (one that is a link is named, and not followed).
A file of `HEAD` is read as a plain blob of 1 MiB or less; the working tree is never read.
After the stamp is posted, and before it says that the session starts, it says on standard error, with or without `-v`, for each hook command whose program the sandbox does not hold, the file, the events, the command and why:

```
wb start coder: the hook `recorder hook` of ~/.claude/settings.json (PreToolUse, Stop) will fail in the view: /home/ada/.local/bin/recorder lies outside what the sandbox holds
```

With `-v` a line after them says that the session starts all the same, and that a hook's program and what it reads go in `binds` of the runner in the organisation's file, read-only.

- **The program** is the first word of the command, as the shell takes it, and nothing after it: a program after a pipe, or a script handed to an interpreter, is not looked at.
  It is held where it is a builtin of the shell that runs no program; where it has no `/` and the first folder of `PATH` that the sandbox holds it in holds it as an executable file; or where it is a path (absolute, `~/…`, `$CLAUDE_PROJECT_DIR/…`, or from the checkout) that lies, as written and as resolved, under `/usr`, `/bin`, `/sbin`, `/lib*`, `/etc` or a bind and is an executable file there, or lies in the checkout and the view holds it.
  A bind that is a link holds what it leads to, as bubblewrap binds it; a link below a bind is followed in the sandbox, so what it leads to must be held at its own path.
  The folder of the organisation's file, which the sandbox covers, is not held, though it lies in `/etc`.
  A first word that `wb` cannot tell (another variable, a substitution, an assignment, a glob, `exec`, `eval`, a group, or a word over 4096 bytes) is named as such.
- **A file it does not read** (a link, a FIFO, over 1 MiB, or refused by the loader: a key twice, a tab, a `\u` pair for a character beyond U+FFFF) is named, and its hooks are not looked at.
  A file the runner does not read in the view (`~/.claude/settings.json` that no bind holds, a project's file that the view does not hold) is named with the count of its hooks, none of which runs.
  A project's file of the working tree that `HEAD` does not have, or that differs from `HEAD` in its kind, size or mode (a `.claude/settings.local.json` that git ignores, most often), is named once: the view does not hold it, and none of its hooks runs there.
  It is looked at, never read.
  A file that is not there says nothing.
- **It is said, not refused**: the session starts all the same, and the exit status is the session's.
  Each command is said once for each file, with its events in the order of the file, 20 commands at most and then a count.
  Every part that comes from a file (a path, an event, a command, the loader's words) is said escaped, so that a line stays one line.
  The settings are looked at before the signals are held, so Ctrl-C ends a slow look.
  Nothing is written.
- **Only Claude Code's settings** are read, and only those files.
  Another runner's settings, `CLAUDE_CONFIG_DIR`, managed settings and a plugin's hooks are not looked at.

### What still leaks

A view keeps the rest of the code and the history away from a session.
It does not keep everything:

- **What goes to an endpoint of `reach` is not looked at.**
  The proxy lets the session through to its runner's endpoints and passes the bytes unread: the session can send them anything.
  An endpoint on this machine, a local model server among them, is reached in full, and `wb` cannot tell whether it has a login.
- **Every file of the lists goes to the model**, as the session reads it.
  The level of the repository still decides which runner may have them.
  A view decides how much is seen, not where it is sent.
- **A test that passes or fails tells one bit** about code the session cannot read, at each try.
  A session that runs the tests many times learns more.
- **The runner's own settings and login are inside the view**, as its `binds`.
  What the runner keeps there, the session can read.
- **Nothing stops a person** from pasting code into another tool.
- **Other tools in the same editor**, or on the same machine, read what they are let read: an assistant's chat, its agent mode, a code search.
  `wb` controls only what it starts and what it sends, and its extension's chat (`@wb`) only what `wb` lets it.
  Keeping classed code from the other tools is the organisation's, with their own settings.
- **A stamp of a change with no plan is a comment.**
  Anyone who can comment on the change can write one.
  A plan's stamps are signed commits on its ref ([point 15](revision.md#15-identity-history-and-trust)).
- **A session started by hand**, outside `wb`, runs as the person, with a shell, and writes the checkout itself: it can change and commit `.watchbill/watchbill.yml`, move a ref or write a hook (`.git/hooks/` runs when `wb accept` commits).
  Every session that `wb start` starts runs in a box (#202): none has the checkout's `.git`, the planner can write nothing under `.watchbill/` but `.watchbill/plans/` and gets back its plan's file alone, and a role with no plan's file cannot write `.watchbill/`, and gets back nothing under it or under `build_files`.
  `wb` runs the patterns of the file as the person, so it runs them only while the file is as `HEAD` has it ([The patterns](sessions.md#the-patterns)).
  That stops an uncommitted change only: a commit in the checkout lifts it, so a person reads `git log -p -- .watchbill/watchbill.yml` before the next command.
  What a person commits there is run.
- **The project's text** is held as `HEAD` has it, as `watchbill.yml` is.
  That stops an edit nobody committed, so that a stamp's `part:` hashes are files of a commit.
  A commit lifts it, and what a person commits there goes into the prompts.
  A session that `wb start` starts cannot commit under `.watchbill/` (#202); a session started by hand can.
