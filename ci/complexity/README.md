# The complexity of the status derivation

The pill `CC (status)` of the [README](../../README.md) shows the cyclomatic complexity (McCabe) of the code that works out what `wb status` says. It is for information only. No gate is set: CI fails where the complexity cannot be measured, never because it is high.

## The two numbers

The pill says `max <number> <function>() · <sum>`:

- **The highest** is the number of the most complex single function, with its name.
- **The sum** is the numbers of all the functions added up.

The highest is the one to watch. It says how hard the worst function is to test and to change. The sum grows with the number of functions, so it hides that function. It also goes up by 1 when a function is split in two, though the code is then easier to test.

The colour is a hint only, by the highest number alone: blue up to 25, amber from 26 to 50, and red above 50.

## The command

From the root of the repository:

```sh
cargo run --quiet --manifest-path ci/complexity/Cargo.toml -- src/status.rs src/status/json_form.rs
```

It prints one integer, the sum, the same each time for the same files. One of two flags before the files asks for something else. They are not taken together.

- `--per-function` prints a line for each function, the highest number first, and nothing else, so that a script can read it.
- `--pill` prints the JSON that shields.io reads for the pill. Its message is `0` where the files hold no function.

A line of `--per-function` is `<number> <file>:<line> <function>`:

- the function's own number. All the lines add up to the sum.
- the file as it was given, and the line of the word `fn`
- the function's name as it is written, with no type or module before it. Two functions of one name are told apart by their lines. A function in the rules of a macro may be named `$name`. Where no name follows the `fn`, which only what a macro is given can hold, the name is `?`.

Equal numbers stand in the order the files were given, then of the lines. The pill names the first function of this list.

It ends with 0 where it printed what was asked, 1 where a file cannot be read, a comment, a literal or a bracket in it does not close, or the answer cannot be written, and 2 where it was used wrongly. A pipe that is closed before all is written, as `| head -1` may do, is no failure: it ends with 0 and says nothing. It does not check that a file is Rust in any other way: the compiler does.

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

A function in a function has a number of its own, and is not counted in the outer one.

These count nothing: the `else` of an `if`, a `loop`, a closure itself, and the `|` of a pattern. What a closure or a macro's argument decides counts for the function it stands in. Code under `#[cfg(test)]` and what is decided outside a function are left out.

The tool reads tokens, not types, and expands no macro. So it has known limits, none of which the two files meet today:

- A `&&` or a `||` right after a `>`, as in `a::<T> && b`, is not counted.
- A `&&` or a `||` that starts a statement right after a block, as in `if a {} || 1`, is a reference or a closure, and is counted.
- An arm of a `match` under `#[cfg(test)]` is left out only up to the first `{ … }` that no `=>` follows. What is after that in the arm is counted.

## Where the numbers are shown

- `.github/workflows/ci.yml` prints the sum on each pull request and each push to `main`, before it builds and tests `wb`.
- `.github/workflows/stories.yml` writes the file the pill reads, at night or when it is started by hand. So the pill can be a day behind `main`. Where the tool fails, there is no file, the pill is broken, and the night fails.
