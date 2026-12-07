# The revision in the package

The files of a revision as the package carries them, their manifest, and `wb revision`. What a revision is: [docs/revision.md](../docs/revision.md).

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-REV-1 | The installed package shall hold every file under `revision/`, also when it is installed from the RPM. Issue: #6. | D | Verified |
| WB-REV-2 | The manifest shall have one line per file of the revision, in the form `sha256sum` prints, sorted by path. Issue: #6. | T | Implemented |
| WB-REV-3 | The hash of the revision shall be the SHA-256 of the manifest. Issue: #6. | T | Implemented |
| WB-REV-4 | A file of the revision that has CRLF line endings or is not UTF-8 shall be refused by name. Issue: #6. | T | Implemented |
| WB-REV-5 | The committed manifest `revision.sha256` shall be the one computed from the files. Issue: #6. | T | Implemented |
| WB-REV-6 | `sha256sum -c` on the manifest, run in the folder that holds `revision/`, shall pass. Issue: #6. | T | Implemented |
| WB-REV-7 | Every prompt file named by a role of the rule table shall exist, and every prompt file shall be named by a role. Issue: #6. | T | Implemented |
| WB-REV-8 | `revisions.txt` shall hold each released version of the package with the hash of its revision, and the current version shall not stand there with another hash than the computed one. Issue: #6. | T | Implemented |
| WB-REV-9 | `wb revision` shall print the version of the package, the hash of the revision and the manifest, and end with 0. Issue: #6. | T | Verified |
| WB-REV-10 | `wb revision` shall write nothing. Issue: #6. | T | Implemented |
| WB-REV-11 | A file of the revision that is empty or does not end with a line break shall be refused by name. Issue: #6. | T | Implemented |
| WB-REV-12 | `wb revision` shall end with 2 and print no revision when it is given an argument. Issue: #6. | T | Implemented |
| WB-REV-13 | `wb revision` shall end with 1, name the file and print no revision when a file of the revision is refused. Issue: #6. | T | Implemented |
| WB-REV-14 | `wb revision` shall end with 1, name `revision/` and print no revision when the folder holds no file. Issue: #6. | T | Implemented |
| WB-REV-15 | Every path of the committed manifest, and the manifest and `revisions.txt`, shall match a pattern of `package_data` in `setup.cfg`. Replaced by WB-REV-22. Issue: #6. | T | Deprecated |
| WB-REV-16 | A file of the revision that cannot be read, or whose name is not UTF-8, shall be refused by name, with no stack trace. Issue: #6. | T | Implemented |
| WB-REV-17 | A file of the revision whose name has a line break, a carriage return or a backslash shall be refused by name. Issue: #6. | T | Implemented |
| WB-REV-18 | A symbolic link, a hidden file or folder and a file whose name ends with `~` under `revision/` shall be refused by name. Issue: #6. | T | Implemented |
| WB-REV-19 | `revisions.txt` that is not UTF-8, has CR, or has no line break at the end shall be refused by name. Issue: #6. | T | Implemented |
| WB-REV-20 | A folder under `revision/` that cannot be listed shall be refused by name, and its files shall not be left out in silence. Issue: #6. | T | Implemented |
| WB-REV-21 | Anything under `revision/` that is not a plain file or a folder, such as a named pipe, shall be refused by name and not opened. Issue: #6. | T | Implemented |
| WB-REV-22 | Every path of the committed manifest, and the manifest and `revisions.txt`, shall be among the files the RPM installs. Issue: #25. | T | Implemented |
| WB-REV-23 | A `revision/` that is itself a symbolic link shall be refused by name. Issue: #24. | T | Implemented |
| WB-REV-24 | A file of the revision that has become a named pipe after its kind was looked at shall be refused by name, without `wb` waiting on it. Issue: #24. | T | Implemented |
| WB-REV-25 | No option and no environment variable shall change the folder `wb` reads the revision from. Issue: #24. | T | Implemented |
| WB-REV-26 | No file of the revision shall name a file that is not in the repository, such as `rules.py`. Issue: #38. | T | Implemented |
| WB-REV-27 | `wb compare [--from <path>] <revision> <revision>` shall name a revision by its version or by its full hash, read the installed revision and, with `--from`, the revision the repository at `<path>` is pinned to (its `.watchbill/revision/`), and end with 0 and print nothing when the two are the same. Issue: #179. | T | Implemented |
| WB-REV-28 | `wb compare` shall, when the revisions differ, print one line for each file `added:`, `removed:` or `changed:` with its path, sorted by path, then one empty line and the unified diff of each changed file in the same order, headed `--- a/` and `+++ b/` with the path, a being the first revision; and end with 1. Issue: #179. | T | Verified |
| WB-REV-29 | `wb compare` shall end with 2 and print nothing on standard output when a revision is not found: a version or hash that is not the installed one or the pinned one and not found in history (WB-REV-35), a version that names two different revisions, or a repository with no `.watchbill/` or no line `revision:`. Issue: #179, #303. | T | Implemented |
| WB-REV-30 | `wb compare` shall print the same for a revision named by its version and by its hash. Issue: #179. | T | Implemented |
| WB-REV-31 | `wb compare` shall read the files of a revision as `wb revision` does and refuse what it reads, with 1, `wb compare: limit: ` on standard error and nothing on standard output: a link (never followed), a hidden file, a file not in the fixed form, files that are not the revision the line `revision:` names, a revision it cannot read, a git that fails, and files that changed while they were read. Issue: #179. | T | Implemented |
| WB-REV-32 | The output of `wb compare` shall not change with the git configuration, the attributes or the external diff of the person, also when a side is read from git: the diff of a changed file is made by `git diff --no-index` with fixed options and no configuration, also from git's objects and the installed file, with nothing written, and a file with a NUL byte is diffed as text. A changed file that gives no hunk is refused (WB-REV-31). Issue: #179, #303. | T | Implemented |
| WB-REV-33 | `wb compare` shall write nothing and ask nothing of the network. Issue: #179. | T | Implemented |
| WB-REV-34 | `wb compare` shall end with 2 and print the usage on standard error when it is not given two revisions, or `--from` with no path or twice, or a word it does not know. Issue: #179. | T | Implemented |
| WB-REV-35 | Where `wb compare` runs in a git repository whose tree at HEAD holds `share/watchbill/revision/` and `share/watchbill/revisions.txt` (a checkout of Watchbill itself), it shall find a revision named by version or by hash in the history of that repository, so that a revision that is neither installed nor pinned in a repository at hand can be compared. The repository is that of the folder `wb` runs in, not the one at `--from`, and its tree is that of HEAD: a checkout that holds those files only on disk, not committed, is not one. Issue: #303. | T | Implemented |
| WB-REV-36 | The files of a revision found in history shall be read from git (`git cat-file`), never from the working tree. Issue: #303. | T | Implemented |
| WB-REV-37 | What is read from git shall be bounded: each file read from git is read only after its size is seen to be within the cap of a revision's file (16 MiB, `REVISION_CAP`), as the installed files are, and only the commits that change `share/watchbill/` are looked at, with no cap on how many. Issue: #303. | T | Implemented |
| WB-REV-38 | A revision read from git shall be held to the checks of #179 on its files, as `wb revision` reads them: the files in their fixed form, and a file that is not (a link, a hidden file, a file not UTF-8, with CR or with no line break at the end) refused by name with 1 and `wb compare: limit: ` on standard error, and nothing on standard output. Issue: #303. | T | Implemented |
| WB-REV-39 | The hash on the line of `revisions.txt` that the commit of a version adds shall be matched: where that commit's `share/watchbill/revision/` does not give it, the version is refused with 1, `wb compare: limit: ` on standard error and nothing on standard output. Issue: #303. | T | Implemented |
| WB-REV-40 | A name not found shall end with 2 and print nothing on standard output: a version that no commit of the history adds a line for in `revisions.txt`, and a hash that no commit of the history gives. Issue: #303. | T | Implemented |
| WB-REV-41 | `wb compare` shall write nothing and ask nothing of the network, also when it reads a revision from git. Issue: #303. | T | Implemented |
| WB-REV-42 | History shall be searched only for a name that is not the installed revision or the one at `--from`: a name that is one of them answers as it does without history. Issue: #303. | T | Implemented |
| WB-REV-43 | The commit of a revision named by its version shall be the commit of that history that first adds the version's line to `share/watchbill/revisions.txt`, and the revision is read from that commit's `share/watchbill/revision/`. Issue: #303. | T | Implemented |
| WB-REV-44 | The commit of a revision named by its hash shall be a commit of that history whose `share/watchbill/revision/` gives that hash, and the revision is read from it. Issue: #303. | T | Implemented |
| WB-REV-201 | `wb compare` shall compare only the installed revision and the one pinned in the repository at `--from` or at hand: in a checkout of Watchbill, a version or a hash found only in the history of its repository shall end with 2 and print nothing on standard output, as any name that is not held does (WB-REV-29). Issue: #658. | T | Draft |
| WB-REV-202 | The help of `wb compare` and `wb-compare.1` shall say nothing of reading a revision from git history or from a checkout of Watchbill. Issue: #658. | T | Draft |
