# The code style

Found by `wb init` in the files of HEAD, with no model (#289). Each fact names where it was found. A person reads it, corrects it and commits it: until then no prompt takes it.

## The project's own style files

### `rustfmt.toml`

```
# The style of the code, held by `cargo fmt --check` in CI (#409).
# 120 rather than the default 100: the code was written wide, and 120 changes a third fewer lines.
max_width = 120
```

## What the code shows

From a sample of at most 200 code files of HEAD of 256 KiB or less, for each kind of file:

- `*.py`: seen in 3 files; indented with spaces in 3, with tabs in 0; the indent is 4 spaces in 3; line endings LF in 3, CRLF in 0; the longest line has 215 characters, in acceptance/storyboard/storyboard.py.
- `*.rs`: seen in 153 files; indented with spaces in 152, with tabs in 0; the indent is 4 spaces in 152; line endings LF in 153, CRLF in 0; the longest line has 444 characters, in src/stamps.rs.
- `*.sh`: seen in 3 files; indented with spaces in 3, with tabs in 0; the indent is 2 spaces in 2; line endings LF in 3, CRLF in 0; the longest line has 133 characters, in packaging/rpm.sh.
