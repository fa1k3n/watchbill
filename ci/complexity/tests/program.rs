//! The program `complexity [--pill | --per-function] <file>...` (#832, #878), run as a process: one integer, the same on
//! the same files; a line for each function; the JSON the pill is read from; and how it ends where it is used wrongly or
//! a file cannot be read.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::*;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The fixture tree, of the same shape as the targets.
fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tree")
}

const TREE: [&str; 2] = ["status.rs", "status/json_form.rs"];

/// Holds a run to a refusal: the status, nothing on standard output, and words on standard error, which it gives.
#[track_caller]
fn refused(run: &Output, status: i32) -> String {
    assert_eq!(code(run), Some(status), "{}", said(run));
    assert_eq!(text(&run.stdout), "", "{}", said(run));
    let why = text(&run.stderr);
    assert!(why.starts_with("complexity: "), "{}", said(run));
    why
}

// ---- The number ----

#[test]
fn test_WB_STATUS_523_the_fixture_tree_gives_its_known_number_twice() {
    // status.rs: fmt 2, move_of 5, by_move 2, so 9. json_form.rs: word 3, line 4, so 7. 9 + 7 = 16.
    for _ in 0..2 {
        let run = complexity_in(&tree(), &TREE);
        assert_eq!(code(&run), Some(0), "{}", said(&run));
        assert_eq!(text(&run.stdout), "16\n");
    }
}

#[test]
fn test_WB_STATUS_523_the_order_of_the_files_changes_nothing() {
    let run = complexity_in(&tree(), &[TREE[1], TREE[0]]);
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert_eq!(text(&run.stdout), "16\n");
}

#[test]
fn test_WB_STATUS_523_the_targets_give_one_number_above_0_and_the_same_again() {
    let first = complexity_in(&root(), &TARGETS);
    let again = complexity_in(&root(), &TARGETS);
    assert_eq!(code(&first), Some(0), "{}", said(&first));
    let number = text(&first.stdout);
    let digits = number.strip_suffix('\n').expect("no line feed at the end");
    assert!(digits.bytes().all(|byte| byte.is_ascii_digit()), "{:?}", number);
    assert!(digits.parse::<u64>().unwrap() > 0, "{:?}", number);
    assert_eq!(code(&again), Some(0), "{}", said(&again));
    assert_eq!(text(&again.stdout), number);
}

// ---- Used wrongly ----

#[test]
fn test_WB_STATUS_523_no_file_ends_with_2_and_the_usage() {
    let run = complexity_in::<&str>(&tree(), &[]);
    let why = refused(&run, 2);
    assert!(why.contains("usage: complexity "), "{}", why);
}

#[test]
fn test_WB_STATUS_523_an_option_that_is_not_known_ends_with_2_and_names_it() {
    for args in [&["--pil", TREE[0]][..], &["-p", TREE[0]], &[TREE[0], "--pil"]] {
        let run = complexity_in(&tree(), args);
        let why = refused(&run, 2);
        let option = args.iter().find(|word| word.starts_with('-')).unwrap();
        assert!(why.contains(option), "{:?}: {}", args, why);
        assert!(why.contains("usage: complexity "), "{:?}: {}", args, why);
    }
}

#[test]
fn test_WB_STATUS_524_the_pill_with_no_file_ends_with_2_and_the_usage() {
    let run = complexity_in(&tree(), &["--pill"]);
    let why = refused(&run, 2);
    assert!(why.contains("usage: complexity "), "{}", why);
}

// ---- A file that cannot be read ----

/// Holds the program to end with 1 and name the file where a file of `bytes` is given after one that can be read.
#[track_caller]
fn assert_unreadable(bytes: &[u8]) {
    let folder = folder();
    put(&folder.path, "good.rs", "fn f() {}\n");
    put(&folder.path, "broken.rs", bytes);
    let run = complexity_in(&folder.path, &["good.rs", "broken.rs"]);
    let why = refused(&run, 1);
    assert!(why.contains("broken.rs"), "{}", why);
}

#[test]
fn test_WB_STATUS_523_a_file_that_is_not_there_ends_with_1_and_is_named() {
    let run = complexity_in(&tree(), &[TREE[0], "nothing.rs"]);
    let why = refused(&run, 1);
    assert!(why.contains("nothing.rs"), "{}", why);
}

#[test]
fn test_WB_STATUS_523_a_folder_ends_with_1_and_is_named() {
    let run = complexity_in(&tree(), &[TREE[0], "status"]);
    let why = refused(&run, 1);
    assert!(why.contains("status"), "{}", why);
}

#[test]
fn test_WB_STATUS_523_a_file_that_is_not_utf_8_ends_with_1() {
    assert_unreadable(b"fn f() {}\n// \xff\n");
}

#[test]
fn test_WB_STATUS_523_a_string_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() { let _ = \"if; }\n");
}

#[test]
fn test_WB_STATUS_523_a_raw_string_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() { let _ = r##\"if\"#; }\n");
}

#[test]
fn test_WB_STATUS_523_a_comment_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() {}\n/* if /* nested */\n");
}

#[test]
fn test_WB_STATUS_523_a_bracket_with_no_end_ends_with_1() {
    assert_unreadable(b"fn f() { if true { }\n");
}

#[test]
fn test_WB_STATUS_523_a_bracket_that_closes_nothing_ends_with_1() {
    assert_unreadable(b"fn f() { } }\n");
}

#[test]
fn test_WB_STATUS_523_a_bracket_closed_by_another_ends_with_1() {
    assert_unreadable(b"fn f() { g(1]; }\n");
}

#[test]
fn test_WB_STATUS_524_the_pill_of_a_file_that_cannot_be_read_is_not_printed() {
    let run = complexity_in(&tree(), &["--pill", TREE[0], "nothing.rs"]);
    let why = refused(&run, 1);
    assert!(why.contains("nothing.rs"), "{}", why);
}

// ---- A line for each function ----

/// What `--per-function` prints of `files`, held to end with 0 and to say nothing on standard error.
#[track_caller]
fn listed(dir: &Path, files: &[&str]) -> String {
    let run = complexity_in(dir, &[&["--per-function"], files].concat());
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert_eq!(text(&run.stderr), "");
    text(&run.stdout)
}

/// Holds `--per-function` to the whole of its answer for one file `lib.rs` of `rust`.
#[track_caller]
fn assert_listed(rust: &str, expected: &str) {
    let folder = folder();
    put(&folder.path, "lib.rs", rust);
    assert_eq!(listed(&folder.path, &["lib.rs"]), expected, "of:\n{}", rust);
}

/// A function on one line, whose number is `number`: 1, and 1 for each `if`.
fn function(name: &str, number: usize) -> String {
    format!("fn {}(a: bool) {{{}}}\n", name, " if a {}".repeat(number - 1))
}

/// The numbers the lines of `--per-function` start with, added up.
#[track_caller]
fn added_up(lines: &str) -> u64 {
    lines
        .lines()
        .map(|line| line.split(' ').next().unwrap().parse::<u64>().expect("no number"))
        .sum()
}

#[test]
fn test_WB_STATUS_562_the_fixture_tree_gives_a_line_for_each_function_the_highest_first() {
    // fmt and by_move are both 2, so the line decides. The function under #[cfg(test)] has no line.
    let expected = "5 status.rs:29 move_of\n\
                    4 status/json_form.rs:15 line\n\
                    3 status/json_form.rs:6 word\n\
                    2 status.rs:22 fmt\n\
                    2 status.rs:40 by_move\n";
    for files in [TREE, [TREE[1], TREE[0]]] {
        assert_eq!(listed(&tree(), &files), expected, "{:?}", files);
    }
}

#[test]
fn test_WB_STATUS_562_the_file_is_named_as_it_was_given() {
    assert_eq!(
        listed(&tree(), &["./status/../status/json_form.rs"]),
        "4 ./status/../status/json_form.rs:15 line\n3 ./status/../status/json_form.rs:6 word\n"
    );
}

#[test]
fn test_WB_STATUS_562_the_order_is_that_of_the_numbers_and_not_of_their_digits() {
    let rust = [function("two", 2), function("ten", 10), function("nine", 9)].concat();
    assert_listed(&rust, "10 lib.rs:2 ten\n9 lib.rs:3 nine\n2 lib.rs:1 two\n");
}

#[test]
fn test_WB_STATUS_562_equal_numbers_stand_in_the_order_of_the_files_given_then_of_the_lines() {
    let folder = folder();
    // In a.rs the second of the two is on line 10, which comes before line 2 where digits are compared.
    let a = ["\n", &function("a_2", 3), &"\n".repeat(7), &function("a_10", 3)].concat();
    put(&folder.path, "a.rs", a);
    put(&folder.path, "b.rs", [function("b_1", 3), function("b_2", 4)].concat());
    assert_eq!(
        listed(&folder.path, &["a.rs", "b.rs"]),
        "4 b.rs:2 b_2\n3 a.rs:2 a_2\n3 a.rs:10 a_10\n3 b.rs:1 b_1\n"
    );
    assert_eq!(
        listed(&folder.path, &["b.rs", "a.rs"]),
        "4 b.rs:2 b_2\n3 b.rs:1 b_1\n3 a.rs:2 a_2\n3 a.rs:10 a_10\n"
    );
}

#[test]
fn test_WB_STATUS_562_the_numbers_add_up_to_the_sum_of_the_fixture_and_of_the_targets() {
    for (dir, files) in [(tree(), TREE), (root(), TARGETS)] {
        let sum = complexity_in(&dir, &files);
        assert_eq!(code(&sum), Some(0), "{}", said(&sum));
        let lines = listed(&dir, &files);
        assert_eq!(format!("{}\n", added_up(&lines)), text(&sum.stdout), "{:?}", files);
    }
}

#[test]
fn test_WB_STATUS_562_each_line_of_the_targets_names_a_function_where_it_stands() {
    let lines = listed(&root(), &TARGETS);
    let mut places = Vec::new();
    for line in lines.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let [number, place, name] = words[..] else {
            panic!("not three words: {:?}", line);
        };
        let number: u64 = number.parse().expect("no number");
        let (file, at) = place.split_once(':').expect("no line");
        let at: usize = at.parse().expect("no line");
        let file = TARGETS.iter().position(|target| *target == file).expect("no target");
        let source = of_the_repository(TARGETS[file]);
        let there = source.lines().nth(at - 1).expect("the file is shorter");
        assert!(
            there.contains(&format!("fn {}", name)),
            "{:?} is not at {:?}",
            line,
            there
        );
        places.push((std::cmp::Reverse(number), file, at));
    }
    assert!(!places.is_empty());
    assert!(places.windows(2).all(|two| two[0] < two[1]), "not in order:\n{}", lines);
}

#[test]
fn test_WB_STATUS_562_a_function_in_a_function_has_a_line_of_its_own() {
    // outer 1 + the if before inner 1 + the if after it 1 = 3. inner 1 + for 1 + && 1 + if 1 = 4. innermost 1.
    assert_listed(
        r#"fn outer(a: bool) {
    if a {}
    fn inner(b: bool) {
        fn innermost() {}
        for _ in 0..2 { if b && b {} }
    }
    if a { inner(a) }
}
"#,
        "4 lib.rs:3 inner\n3 lib.rs:1 outer\n1 lib.rs:4 innermost\n",
    );
}

#[test]
fn test_WB_STATUS_562_a_function_comes_before_one_in_it_with_the_same_number() {
    // outer 1 + if 1 = 2. inner 1 + while 1 = 2.
    assert_listed(
        "fn outer(a: bool) {\n    fn inner(b: bool) { while b {} }\n    if a { inner(a) }\n}\n",
        "2 lib.rs:1 outer\n2 lib.rs:2 inner\n",
    );
}

#[test]
fn test_WB_STATUS_562_what_a_closure_decides_counts_for_the_function_it_stands_in() {
    // 1 + the closure's if 1 and || 1 + if 1 = 4.
    assert_listed(
        r#"fn f(a: bool) {
    let g = |b: bool| {
        if b || a {}
    };
    if a { g(a) }
}
"#,
        "4 lib.rs:1 f\n",
    );
}

#[test]
fn test_WB_STATUS_562_the_line_is_right_after_strings_and_comments_of_many_lines() {
    // after is on line 11, where the raw string ends. below has its fn on line 15 and its name on line 16: 1 + && 1 = 2.
    assert_listed(
        r##"//! A line with /* in it.
/* fn a() {}
   /* fn b() {} */
*/
const A: &str = "one
fn c() {}
three \
four";
const B: &str = r#"one "
fn d() {}
"#; fn after() {}

/// fn e() {}
#[inline]
pub(crate) fn
below(
    a: bool,
) -> bool
{
    a && a
}
"##,
        "2 lib.rs:15 below\n1 lib.rs:11 after\n",
    );
}

#[test]
fn test_WB_STATUS_562_a_function_in_an_impl_a_trait_or_a_module_is_named_by_its_bare_name() {
    // The two new are told apart by their lines. The second is 1 + ? 1 = 2.
    assert_listed(
        r#"struct A;
impl A {
    pub const fn new() -> A { A }
}
mod deep {
    pub mod deeper {
        impl super::B {
            pub fn new(a: Option<u8>) -> Option<u8> { a?; a }
        }
    }
}
trait T {
    fn given(&self) {}
}
"#,
        "2 lib.rs:8 new\n1 lib.rs:3 new\n1 lib.rs:13 given\n",
    );
}

#[test]
fn test_WB_STATUS_562_the_name_is_given_as_it_is_written() {
    assert_listed(
        "fn r#match() {}\nfn generic<'a, T: Into<u8>>(_: &'a T) {}\nfn räkna() {}\n",
        "1 lib.rs:1 r#match\n1 lib.rs:2 generic\n1 lib.rs:3 räkna\n",
    );
}

#[test]
fn test_WB_STATUS_562_a_function_of_a_macros_rules_has_a_line_as_the_sum_counts_it() {
    // The sum counts it, so without a line the numbers would not add up.
    assert_listed(
        "macro_rules! make {\n    ($name:ident) => {\n        fn $name(a: bool) { if a {} }\n    };\n}\n",
        "2 lib.rs:3 $name\n",
    );
}

#[test]
fn test_WB_STATUS_562_a_function_with_no_name_after_its_fn_is_listed_as_a_question_mark() {
    // Only what a macro is given can hold one. The sum counts it, so it has a line.
    assert_listed("m! { fn \"x\" {} }\n", "1 lib.rs:1 ?\n");
}

#[test]
fn test_WB_STATUS_562_a_function_for_tests_or_with_no_body_has_no_line() {
    assert_listed(
        r#"trait T {
    fn asked(&self);
}
extern "C" {
    fn abroad(a: u8);
}
type Pointer = fn(u8) -> u8;
#[cfg(test)]
fn helper(a: bool) { if a {} }
#[cfg(test)]
mod tests {
    #[test]
    fn one() {}
}
fn f(a: bool) {
    #[cfg(test)]
    fn hidden() {}
    if a {}
}
"#,
        "2 lib.rs:15 f\n",
    );
}

#[test]
fn test_WB_STATUS_562_files_with_no_function_print_nothing_and_end_with_0() {
    assert_listed("", "");
    assert_listed("const A: bool = true && false;\n", "");
    let folder = folder();
    put(&folder.path, "none.rs", "struct A;\n");
    put(&folder.path, "one.rs", "fn f() {}\n");
    assert_eq!(listed(&folder.path, &["none.rs", "one.rs"]), "1 one.rs:1 f\n");
}

#[test]
fn test_WB_STATUS_562_a_file_that_cannot_be_read_ends_with_1_and_no_line_is_printed() {
    let folder = folder();
    put(&folder.path, "good.rs", "fn f() {}\n");
    put(&folder.path, "broken.rs", "fn f() { if true { }\n");
    for file in ["broken.rs", "nothing.rs"] {
        let run = complexity_in(&folder.path, &["--per-function", "good.rs", file]);
        let why = refused(&run, 1);
        assert!(why.contains(file), "{}", why);
    }
}

/// The program run in `dir` with `stdout` as its standard output.
fn complexity_to(dir: &Path, args: &[&str], stdout: Stdio) -> Output {
    Command::new(env!("CARGO_BIN_EXE_complexity"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(stdout)
        .output()
        .expect("complexity could not be started")
}

#[test]
fn test_WB_STATUS_562_a_pipe_closed_before_the_list_is_written_ends_with_0_and_says_nothing() {
    // The list is longer than a pipe holds (64 KiB). So it cannot be written whole, even where a process that another
    // test is just starting still has the reading end for a moment.
    let rust: String = (0..5000).map(|at| format!("fn a_function_{}() {{}}\n", at)).collect();
    let folder = folder();
    put(&folder.path, "lib.rs", rust);
    assert!(
        listed(&folder.path, &["lib.rs"]).len() > 65536,
        "the list fits in a pipe"
    );
    let (reader, writer) = std::io::pipe().expect("no pipe could be made");
    drop(reader);
    let run = complexity_to(&folder.path, &["--per-function", "lib.rs"], writer.into());
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    assert_eq!(text(&run.stderr), "");
}

#[test]
fn test_WB_STATUS_562_an_answer_that_cannot_be_written_ends_with_1_and_says_why() {
    // A write to /dev/full always fails: no space is left.
    for args in [&["--per-function", TREE[0]][..], &["--pill", TREE[0]], &[TREE[0]]] {
        let full = OpenOptions::new().write(true).open("/dev/full").expect("no /dev/full");
        let run = complexity_to(&tree(), args, full.into());
        let why = refused(&run, 1);
        assert!(
            why.contains("standard output cannot be written: "),
            "{:?}: {}",
            args,
            why
        );
    }
}

#[test]
fn test_WB_STATUS_562_per_function_with_no_file_ends_with_2_and_the_usage() {
    let run = complexity_in(&tree(), &["--per-function"]);
    let why = refused(&run, 2);
    assert!(!why.contains("not known"), "refused for the flag: {}", why);
    assert!(why.contains("usage: complexity "), "{}", why);
}

#[test]
fn test_WB_STATUS_562_per_function_and_the_pill_together_end_with_2_and_the_usage() {
    for flags in [["--per-function", "--pill"], ["--pill", "--per-function"]] {
        let run = complexity_in(&tree(), &[flags[0], flags[1], TREE[0]]);
        let why = refused(&run, 2);
        assert!(!why.contains("not known"), "refused for one flag alone: {}", why);
        assert!(why.contains("usage: complexity "), "{}", why);
    }
}

#[test]
fn test_WB_STATUS_562_an_option_near_per_function_ends_with_2_and_the_usage_names_the_right_one() {
    for option in ["--per-functio", "--per_function"] {
        let run = complexity_in(&tree(), &[option, TREE[0]]);
        let why = refused(&run, 2);
        assert!(why.contains(&format!("'{}'", option)), "{}", why);
        let (_, usage) = why.split_once("usage: complexity ").expect("no usage");
        assert!(usage.contains("--per-function"), "{}", why);
    }
}

// ---- The pill ----

/// The fields of a JSON object with no object or list in it, each value as it is written.
#[track_caller]
fn fields(json: &str) -> Vec<(String, String)> {
    let inside = json
        .trim_end()
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .unwrap_or_else(|| panic!("no JSON object: {:?}", json));
    let (mut parts, mut quoted) = (vec![String::new()], false);
    for letter in inside.chars() {
        assert!(letter != '\\' && !"{}[]".contains(letter), "{:?}", json);
        quoted ^= letter == '"';
        if letter == ',' && !quoted {
            parts.push(String::new());
        } else {
            parts.last_mut().unwrap().push(letter);
        }
    }
    parts
        .iter()
        .map(|part| {
            let (key, value) = part.split_once(':').unwrap_or_else(|| panic!("{:?}", json));
            (key.trim().to_string(), value.trim().to_string())
        })
        .collect()
}

/// The fields of the pill of `files`.
#[track_caller]
fn pill_in(dir: &Path, files: &[&str]) -> Vec<(String, String)> {
    let run = complexity_in(dir, &[&["--pill"], files].concat());
    assert_eq!(code(&run), Some(0), "{}", said(&run));
    let json = text(&run.stdout);
    assert!(json.ends_with('\n') && json.lines().count() == 1, "{:?}", json);
    fields(&json)
}

/// The fields of the pill of one file of `rust`.
#[track_caller]
fn pill_of(rust: &str) -> Vec<(String, String)> {
    let folder = folder();
    put(&folder.path, "lib.rs", rust);
    pill_in(&folder.path, &["lib.rs"])
}

#[test]
fn test_WB_STATUS_563_the_pill_is_the_json_shields_io_reads_with_the_highest_function_and_the_sum() {
    // f 1 + if 1 = 2, and g 1. 2 + 1 = 3.
    let pill = pill_of("fn g() {}\nfn f(a: bool) { if a {} }\n");
    let keys: Vec<&str> = pill.iter().map(|field| field.0.as_str()).collect();
    assert_eq!(
        keys,
        ["\"schemaVersion\"", "\"label\"", "\"message\"", "\"color\""],
        "the fields the storyboard writes, in its order"
    );
    // shields.io asks for a number in schemaVersion and for a string in message.
    assert_eq!(pill[0].1, "1");
    assert_eq!(pill[1].1, "\"CC (status)\"");
    assert_eq!(pill[2].1, "\"max 2 f() · 3\"");
    assert_eq!(pill[3].1, "\"blue\"");
}

#[test]
fn test_WB_STATUS_563_the_highest_and_the_sum_are_those_of_all_the_files() {
    // move_of of status.rs is the highest, and 16 is the sum of both files.
    for files in [TREE, [TREE[1], TREE[0]]] {
        assert_eq!(pill_in(&tree(), &files)[2].1, "\"max 5 move_of() · 16\"", "{:?}", files);
    }
}

#[test]
fn test_WB_STATUS_563_of_equal_functions_the_pill_names_the_first_of_the_list() {
    let folder = folder();
    put(&folder.path, "a.rs", [function("low", 1), function("a", 3)].concat());
    put(&folder.path, "b.rs", [function("b", 3), function("c", 3)].concat());
    assert_eq!(pill_in(&folder.path, &["a.rs", "b.rs"])[2].1, "\"max 3 a() · 10\"");
    assert_eq!(pill_in(&folder.path, &["b.rs", "a.rs"])[2].1, "\"max 3 b() · 10\"");
}

#[test]
fn test_WB_STATUS_563_the_pill_of_the_targets_names_the_first_line_of_the_list_and_the_sum() {
    let lines = listed(&root(), &TARGETS);
    let first: Vec<&str> = lines.lines().next().expect("no line").split(' ').collect();
    assert_eq!(
        pill_in(&root(), &TARGETS)[2].1,
        format!("\"max {} {}() · {}\"", first[0], first[2], added_up(&lines))
    );
}

#[test]
fn test_WB_STATUS_563_the_pill_of_files_with_no_function_says_0_in_blue() {
    let pill = pill_of("struct A;\n");
    assert_eq!(pill[2].1, "\"0\"");
    assert_eq!(pill[3].1, "\"blue\"");
}

#[test]
fn test_WB_STATUS_563_the_pill_of_a_function_with_no_name_is_still_json() {
    // pill_of fails where the name breaks the JSON.
    assert_eq!(pill_of("m! { fn \"x\" {} }\n")[2].1, "\"max 1 ?() · 1\"");
}

#[test]
fn test_WB_STATUS_563_the_colour_of_the_pill_is_that_of_the_highest_function_and_not_of_the_sum() {
    let many = pill_of(&"fn f(a: bool) { if a {} }\n".repeat(900));
    assert_eq!(many[2].1, "\"max 2 f() · 1800\"");
    assert_eq!(many[3].1, "\"blue\"", "the colour changes with the sum");
    for (highest, colour) in [
        (1, "blue"),
        (25, "blue"),
        (26, "ffbf00"),
        (50, "ffbf00"),
        (51, "red"),
        (128, "red"),
    ] {
        // The highest is neither the first nor the last, and the sum is above 50 each time.
        let rust = [function("a", 1), function("f", highest), "fn g() {}\n".repeat(60)].concat();
        let pill = pill_of(&rust);
        let name = if highest == 1 { "a" } else { "f" };
        assert_eq!(pill[2].1, format!("\"max {} {}() · {}\"", highest, name, highest + 61));
        assert_eq!(pill[3].1, format!("\"{}\"", colour), "at {}", highest);
    }
}
