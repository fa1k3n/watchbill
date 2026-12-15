# The complexity of the status derivation

The pill `CC (status)` of the [README](../../README.md) shows one number: the cyclomatic complexity (McCabe) of the code that works out what `wb status` says. It is for information only. No gate is set: CI fails where the number cannot be measured, never because it is high.

## The command

From the root of the repository:

```sh
cargo run --quiet --manifest-path ci/complexity/Cargo.toml -- src/status.rs src/status/json_form.rs
```

It prints one integer, the same each time for the same files. With `--pill` before the files it prints the JSON that shields.io reads.

It ends with 0 where it printed the number, 1 where a file cannot be read, or not as Rust, and 2 where it was used wrongly.

## The tool and the files

The tool is `complexity`, the Cargo package in this folder. It uses no crate, and it is no part of `wb` (#832).

The files are `src/status.rs` and `src/status/json_form.rs`. The other modules they call are used by other commands too, so they are not counted.

## What is counted

Each function with a body counts 1, and 1 more for each decision point in it:

- an `if`: an `else if`, an `if let` and the `if` of a guard too
- a `let … else`
- a `while` (a `while let` too) and a `for` loop
- a `&&` and a `||` between two values
- a `?` after a value
- each arm of a `match` beyond the first

The number is the sum over all the functions of the files. So it grows with the number of functions as well as with what they decide.

These count nothing: the `else` of an `if`, a `loop`, a closure itself, and the `|` of a pattern. What a closure or a macro's argument decides counts for the function it stands in. Code under `#[cfg(test)]` and what is decided outside a function are left out.

The tool reads tokens, not types, and expands no macro.

## Where the number is shown

- `.github/workflows/ci.yml` prints it on each pull request and each push to `main`.
- `.github/workflows/stories.yml` writes the file the pill reads, at night or when it is started by hand. So the pill can be a day behind `main`. Where the tool fails, there is no file, the pill is broken, and the night fails.
