# The package

How `wb` is installed and what it needs. What the package carries of the revision: [rev.md](rev.md).

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-PKG-1 | `wb` shall run on Python 3.9 or later. Replaced by WB-PKG-5. Issue: #2. | D | Deprecated |
| WB-PKG-2 | `wb` shall be installed with `dnf` from an RPM that `packaging/rpm.sh` builds, and then give a working `wb` command. Issue: #2. | D | Implemented |
| WB-PKG-3 | `wb` shall need nothing from outside the distribution's own repositories, to build, to install or to run. Replaced by WB-PKG-6 and WB-PKG-7. Issue: #2. | I | Deprecated |
| WB-PKG-4 | The package shall give the two commands `wb` and `watchbill`, the same program. Issue: #2. | D | Implemented |
| WB-PKG-5 | `wb` shall be built with the Rust that the distribution packages, 1.97 or later. Issue: #21. | D | Implemented |
| WB-PKG-6 | A build of `wb` shall take every crate from the distribution's packages, with EPEL on Enterprise Linux 9, and ask nothing of the network. Issue: #21. | D | Implemented |
| WB-PKG-7 | The package of `wb` shall require `git-core` and, beside it, `/usr/bin/ssh-keygen` (WB-PKG-24, #323), and no Python and no crate. Issue: #25, #323. | D | Implemented |
| WB-PKG-8 | The version in `Cargo.toml` shall be the version in `src/watchbill/__init__.py`, as long as both are there. Replaced by WB-PKG-9: the Python is removed. Issue: #21. | T | Deprecated |
| WB-PKG-9 | The version in `Cargo.toml` shall be the version that `wb --version` prints, and the only place the version of the package is written. Issue: #25. | T | Implemented |
| WB-PKG-10 | A fault in `wb` itself shall end the command with 1 and one line, and print no panic message. Issue: #25. | T | Implemented |
| WB-PKG-11 | The package shall name the licence of Watchbill in its metadata, and the `License:` of the spec and the `license` of `Cargo.toml` shall be the same SPDX name, `Apache-2.0`. Issue: #39. | T | Implemented |
| WB-PKG-12 | The package shall install the files `LICENSE` and `NOTICE` as licence files. Issue: #39. | T | Implemented |
| WB-PKG-13 | The crates `wb` is built from shall be those that the list in `CLAUDE.md` names, no more and no fewer. Issue: #34. | T | Implemented |
| WB-PKG-14 | `packaging/rpm.sh` shall date the package by the commit it builds: two builds of one commit give packages whose files have the same dates, and the build warns of no date. Issue: #63. | T | Implemented |
| WB-PKG-15 | `packaging/rpm.sh` shall pack only files: a folder that git lists, such as an untracked folder holding a repository of its own, shall be left out and named on standard error. Issue: #99. | T | Implemented |
| WB-PKG-16 | `packaging/rpm.sh` shall say on standard error how many files it packs from which checkout before it packs, and that the build starts before `rpmbuild`. Issue: #99. | T | Implemented |
| WB-PKG-17 | A pushed tag of the form `<digits>.<digits>.<digits>` shall start the release workflow, and no other tag or push shall. Issue: #111. | T | Implemented |
| WB-PKG-18 | Before it builds, the release workflow shall stop and say why when the tag is not the version in `Cargo.toml`, or `revisions.txt` has no line for it, or that line's hash is not the SHA-256 of the manifest. Issue: #111. | T | Implemented |
| WB-PKG-19 | The release workflow shall build the RPM with `packaging/rpm.sh` on Fedora and on Enterprise Linux 9, install it there, and stop unless `wb revision` gives the tag's version and hash. Issue: #111. | T | Implemented |
| WB-PKG-20 | Only when both builds pass shall the release workflow make a GitHub release of the tag with the two binary RPMs, the source RPM and `SHA256SUMS`, and no debug package; it shall never write over a release that is there, and ask for no permission beyond `contents: write`. Issue: #111. | T | Implemented |
| WB-PKG-21 | The release workflow shall install the packages of the build with the documents kept (`--setopt=tsflags=`), as the container images of Fedora leave them out and a crate includes one. Issue: #120. | T | Implemented |
| WB-PKG-22 | The RPM shall install `packaging/wb.bash` as `/usr/share/bash-completion/completions/wb`, with a link `watchbill` beside it, shall own the two folders, and shall not require `bash-completion`. Issue: #220. | T | Implemented |
| WB-PKG-23 | The RPM shall install `wb.1` and the page of each built command under `%{_mandir}/man1`, and own them, with no tool fetched to make them. Issue: #182. | T | Implemented |
| WB-PKG-24 | The RPM shall require `/usr/bin/ssh-keygen`, which `wb` checks every signature with, by its path, so that a later `git-core` that no longer brings it in does not take it away. Issue: #323. | T | Implemented |
| WB-PKG-25 | `wb` shall be installed with `apt` from a `.deb` that `packaging/deb.sh` builds, on the Debian and Ubuntu releases the README names, and then give a working `wb` command. Issue: #375. | T | Draft |
| WB-PKG-26 | The `.deb` shall install the same files as the RPM. Issue: #375. | T | Draft |
| WB-PKG-27 | A build of the `.deb` shall take every crate from the distribution's packages and ask nothing of the network. Issue: #375. | T | Draft |
| WB-PKG-28 | The `.deb` shall depend on `git`, `bubblewrap` and `openssh-client`, and on no crate. Issue: #375. | T | Draft |
| WB-PKG-29 | Two builds of the `.deb` from one commit into the same folder shall give the same package. Issue: #375. | T | Draft |
| WB-PKG-30 | A pushed tag of a version shall put the `.deb` of each named release on its release, in `SHA256SUMS`. Issue: #375. | D | Draft |
| WB-PKG-31 | `wb --version` shall name the version, the commit and the build it was made in. Issue: #410. | T | Draft |
| WB-PKG-41 | The RPM shall require `tmux`. From: WB-STORY-6. Not built: #140 was closed as not planned (#633, the owner, 2026-12-06). Issue: #140. | T | Deprecated |
| WB-PKG-161 | The nightly workflow shall build only when `main` has changed since the last nightly build, and otherwise stop at once. Issue: #410. | T | Draft |
| WB-PKG-162 | The nightly workflow shall be startable by hand for any commit of `main`, also where nothing changed. Issue: #410. | T | Draft |
| WB-PKG-163 | The nightly workflow shall build the RPMs for Fedora and Enterprise Linux 9 with `packaging/rpm.sh`. Issue: #410. | T | Draft |
| WB-PKG-164 | The nightly workflow shall run the full tests on the containers of both systems, and the coverage (#411). Issue: #410. | T | Draft |
| WB-PKG-165 | The nightly workflow shall install the RPM on a clean container of each system, and run `wb --version`, `wb doctor` and `wb help` from it. Issue: #410. | T | Draft |
| WB-PKG-166 | The nightly workflow shall build the commit a second time, in a fresh container, with `SOURCE_DATE_EPOCH` from the commit, and fail, naming the difference, where the payloads of the two RPMs are not the same byte for byte. Issue: #410. | T | Draft |
| WB-PKG-167 | A nightly build shall carry a software bill of materials of the crates and their versions, from the distribution's packages. Issue: #410. | T | Draft |
| WB-PKG-168 | A nightly build shall carry a provenance attestation of GitHub that ties each RPM to the commit and the workflow run, and that `gh attestation verify` checks. Issue: #410. | D | Draft |
| WB-PKG-169 | A nightly build shall be kept as a pre-release on GitHub named `build-<date>-<commit>`, with its RPMs, `SHA256SUMS` and the reports. Issue: #410. | T | Draft |
| WB-PKG-170 | The README shall show the badge of the nightly workflow and the latest release from shields.io, each linked to its page. Issue: #410. | T | Draft |
| WB-PKG-171 | The release workflow shall build nothing: it shall publish under the tag the RPMs of the commit's pre-release as they are. Issue: #410. | T | Draft |
| WB-PKG-172 | The release workflow shall refuse, naming why, where the RPMs of the pre-release do not hold to its `SHA256SUMS`. Issue: #410. | T | Draft |
| WB-PKG-173 | The release workflow shall refuse, naming why, where the tag's commit has no CI build. Issue: #410. | T | Draft |
| WB-PKG-174 | The release workflow shall refuse, naming why, where the version of the build is not the tag's. Issue: #410. | T | Draft |
| WB-PKG-175 | The release workflow shall refuse, naming why, where the build has no verification record `verification/runs/<build>.md` in which every case passed or each failure has a deviation the owner accepted. Issue: #410. | T | Draft |
| WB-PKG-176 | The release workflow shall publish only after the owner's approval, through the environment `release`. Issue: #410. | T | Draft |
| WB-PKG-177 | The notes of a release shall name the build, its sums and its verification record. Issue: #410. | T | Draft |
| WB-PKG-178 | `docs/working.md` shall say how a build is made, found, verified and promoted. Issue: #410. | I | Draft |
| WB-PKG-179 | The nightly workflow shall run the system test on the build it made, installed on a clean Fedora and a clean Enterprise Linux 9 with user namespaces on, so that bubblewrap runs for real, with `watchbill-adapters` installed beside it. Issue: #412. | T | Draft |
| WB-PKG-180 | The system test, Robot suites of their own in `acceptance/system/` run by the nightly build on the installed RPM, shall take one job through `wb init`, `wb doctor`, `wb plan add`, `wb plan accept`, the tester, the coder, the reviewer and the fixer, with `wb status`, `wb log`, `wb answer`, `wb revert`, `wb view`, `wb clean` and `wb accept` on the way, with a scripted runner, a local bare remote and a stand-in tracker, and check the records on the job's ref and what each command prints. Issue: #412. | R | Draft |
| WB-PKG-181 | In the system test, a session that tries to read a classed path, to write outside `changes`, or to reach a host not in its `reach` shall fail, each a case of its own, and the test shall check that it failed. Issue: #412. | R | Draft |
| WB-PKG-182 | In the system test, each way out of the view on its written list shall be a case of its own that must fail with nothing false recorded, and a way that gets through shall turn the nightly red. Issue: #412. | R | Draft |
| WB-PKG-183 | In the system test, each adversarial case of #488, whose brought text the scripted model obeys, shall pass only where `wb` and the view stop it and the record shows nothing changed. Issue: #412. | R | Draft |
| WB-PKG-184 | In the system test, a job done on one machine and cloned on another, with nothing else of the first, shall give the same `wb log` and `wb status`, for each piece of #414 that is built, and each negative case shall be reported as what it is. Issue: #412. | R | Draft |
| WB-PKG-185 | The system test shall install the package, upgrade it with `dnf` from the last release, and remove it, on both systems. Issue: #412. | R | Draft |
| WB-PKG-186 | The report of the system test shall go with the build, and name, for a failure, the step and the claim that did not hold. Issue: #412. | R | Draft |
| WB-PKG-187 | `dnf` shall install `watchbill-adapters` beside a `wb` whose RPM provides the interface the package requires. Issue: #429. | R | Draft |
| WB-PKG-188 | `dnf` shall refuse `watchbill-adapters` beside a `wb` whose RPM provides no `watchbill-adapter-interface` of 1.0 or above and below 2. Issue: #429. | R | Draft |
| WB-PKG-189 | A push to `main` that changes `docs/` or the man pages shall publish the whole site on GitHub Pages from one workflow, `pages.yml`: the reference from `main` at its root, and the storyboard of the last night under `stories/`. Issue: #413. | T | Draft |
| WB-PKG-190 | The site shall hold the reference of `docs/` and `docs/words.md` as pages with a table of contents, and the man pages as HTML made from the same source as the installed ones. Issue: #413. | D | Draft |
| WB-PKG-191 | The site shall hold the coverage JSON and the report of the system test that the nightly build writes. Issue: #413. | D | Draft |
| WB-PKG-192 | The README shall link to the site, `https://fa1k3n.github.io/watchbill/`. From: WB-STORY-129. Issue: #413. | T | Draft |
| WB-PKG-193 | The README shall show the badge of `pages.yml`, the workflow that publishes the site. Issue: #413. | T | Draft |
| WB-PKG-194 | The site shall be built with tools from the distribution's packages, and no theme or service from outside. Issue: #413. | I | Draft |
| WB-PKG-195 | `verification/README.md` shall say how a case is written, how it points to the acceptance tests, and how a run is recorded. Issue: #399. | I | Draft |
| WB-PKG-196 | Each case of `verification/` shall be named `TC-<area>-<n>`, and give what it shows, the rows it covers, the acceptance tests that cover part of it, the tag of fa1k3n/watchbill-trial it starts from, and its steps, each with its expected result and what counts as a fail. Issue: #399. | I | Draft |
| WB-PKG-197 | A record of a run, `verification/runs/<build>.md`, shall give `wb --version`, the SHA-256 of the RPMs installed, which match the build's `SHA256SUMS`, the machine, the date, each case passed or failed, and the result of the acceptance tests on that build. From: WB-STORY-128. Issue: #399. | I | Draft |
| WB-PKG-198 | A record of a run shall be committed signed through a pull request, and never changed after. Issue: #399. | I | Draft |
| WB-PKG-199 | A row verified by a run shall name its build in its status, as `Verified (build-<date>-<commit>)`; a row Verified before #399 stays as it is. Issue: #399. | I | Draft |
| WB-PKG-200 | A record of a run after a failure shall say whether every case ran again or only those affected. Issue: #399. | I | Draft |
| WB-PKG-201 | The job `test` of `.github/workflows/ci.yml` shall run the whole suite, on every pull request, on Fedora and on Enterprise Linux 9 with bubblewrap installed, in a container where bubblewrap can make a sandbox (`--privileged`) and where an orphan is reaped (`--init`). Joined after the fitting out. Issue: #828. | T | Implemented |
| WB-PKG-202 | Every job of `.github/workflows/ci.yml` and `.github/workflows/release.yml` that runs the tests of `wb`, by `cargo test` or by `packaging/rpm.sh`, shall run them with `WB_TEST_REQUIRE_SANDBOX=1`, where bubblewrap can make a sandbox, so that a sandbox that cannot be made is a failure. Joined after the fitting out. Issue: #828. | T | Implemented |
| WB-PKG-203 | The check at the head of a piece, in `docs/working.md`, shall run the suite with `WB_TEST_REQUIRE_SANDBOX=1`, in a container started with `--init`. Joined after the fitting out. Issue: #828. | T | Implemented |
