# The acceptance tests

Each story of a named release (`docs/working.md`, #505) has acceptance tests here, in Robot Framework. They run `wb` as a process, as a team meets it, and know nothing of its code: they are kept apart from `wb`'s own tests, which are Rust's (`cargo test`).

- One suite to a story, in `stories/`. Each test carries the tag `story-<number>` of its story.
- A test of a part not built yet carries the tag `ongoing`. It is expected to fail; once it passes, the tag comes off.
- A test that fails without `ongoing` is a failure, and fails the night.
- Each test carries the ID of the story row it covers as a tag, as `WB-STORY-3` (`requirements/README.md`, #536). It is written with the row, before the children are planned, and is `ongoing` until they are built.
- Every test carries as tags the IDs of the rows it covers, of any area, as `WB-JOB-253`, beside its story's tag (the owner, #744). A row of Ver `R` is verified by the tests that carry its ID and not `ongoing`; `explore/reqif/to_sdoc.py` reads the tags from `output.xml`, and refuses a tag of the area it converts that is no row of it.
- A test says what a team does and sees, not how `wb` is called. The words of a command are in the keywords, so that a renamed command or flag changes one keyword and no test.
- An `ongoing` test fails where it checks, not in its set-up. One that fails in its set-up shows nothing about the story.
- The keywords are in `WbLibrary.py`, and in `ArchitectureLibrary.py` for the architecture. They run the `wb` named by `WB`, or `wb` on the PATH.

Run them: `WB=target/debug/wb robot --exclude likec4 --skiponfailure ongoing --outputdir build/acceptance acceptance/stories`. A failing test tagged `ongoing` is then skipped. The tests run on each pull request that changes `src/`, `Cargo.toml`, `build.rs`, `share/`, `acceptance/`, `docs/architecture/` or the workflow, and on each push to `main` (#511, #546). A failing test that is not `ongoing` fails the run.

Each night, `.github/workflows/stories.yml` runs them and `storyboard/` gives each story its state, a page and a pill for each named release (#506, #507).
- The date of the last night is on the page, under the title, as `nightly <date>, commit <sha>`. Only the night and a hand run write it, never a push. If that date is more than a day old, the night did not run: GitHub may delay or drop a scheduled run.
- A test that needs the organisation's file writes `/etc/watchbill/organisation.yml` for itself and takes it away at its end. It needs the right to write there, as the CI container has, and refuses where a file is there already.
- A test that needs LikeC4 (from npm, with `npx`; the command is `LIKEC4`) carries the tag `likec4`, and a run without LikeC4 leaves it out with `--exclude likec4`. It needs `WB_ARCHITECTURE_WORKSPACE`, a folder that holds `watchbill`, `watchbill-vscode` and `watchbill-adapters` side by side, the last two at the commits of `docs/architecture/REPOS`; `docs/architecture/whole.sh <folder>` makes it. LikeC4 comes from npm, so it needs the network.
