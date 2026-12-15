//! What `complexity` counts (#832), on small Rust texts whose number is counted by hand beside each: McCabe's number of
//! each function, 1 and its decision points, summed over the functions. A decision point is an `if` (an `else if`, an
//! `if let` and the `if` of a guard too), a `let ... else`, a `while`, a `for` loop, a `&&`, a `||`, a `?`, and each arm
//! of a `match` beyond the first.

// A test is named after the requirement it covers, and the ID has capitals.
#![allow(non_snake_case)]

mod common;

use common::assert_count;

// ---- What counts ----

#[test]
fn test_WB_STATUS_523_a_function_with_no_decision_counts_1() {
    // f 1.
    assert_count("fn f() {}\n", 1);
}

#[test]
fn test_WB_STATUS_523_the_number_is_the_sum_over_the_functions() {
    // f 1; g 1 + if 1 = 2; the method h 1. 1 + 2 + 1 = 4.
    assert_count(
        r#"fn f() {}
fn g(a: bool) { if a { f() } }
struct S;
impl S {
    pub(crate) const fn h(&self) -> u8 { 1 }
}
"#,
        4,
    );
}

#[test]
fn test_WB_STATUS_523_each_if_and_else_if_counts_1_and_else_nothing() {
    // f 1 + if 1 + else if 1 + else 0 = 3.
    assert_count(
        r#"fn f(a: u8) -> u8 {
    if a == 1 { 1 } else if a == 2 { 2 } else { 3 }
}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_an_if_let_counts_1() {
    // f 1 + if let 1 = 2.
    assert_count("fn f(a: Option<u8>) { if let Some(_b) = a {} }\n", 2);
}

#[test]
fn test_WB_STATUS_523_a_let_else_counts_1_and_the_else_of_an_if_beside_it_nothing() {
    // f 1 + let ... else 1 = 2; g 1 + if 1 + its else 0 + let ... else 1 = 3. 2 + 3 = 5.
    assert_count(
        r#"fn f(a: Option<u8>) -> u8 { let Some(b) = a else { return 0 }; b }
fn g(a: Option<u8>, b: bool) -> u8 {
    let c = if b { 1 } else { 2 };
    let Some(d) = a.map(|e| { e + c }) else { return 0 };
    d
}
"#,
        5,
    );
}

#[test]
fn test_WB_STATUS_523_while_and_while_let_count_1_each() {
    // f 1 + while 1 + while let 1 = 3.
    assert_count(
        r#"fn f(mut a: Vec<u8>) {
    while a.len() > 9 { a.clear() }
    while let Some(_b) = a.pop() {}
}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_a_for_loop_counts_1_with_a_label_or_without() {
    // f 1 + for 1 + for 1 = 3.
    assert_count(
        r#"fn f() {
    for _ in 0..10 {}
    'outer: for _ in 1..=2 { break 'outer }
}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_a_loop_counts_nothing() {
    // f 1 + loop 0 = 1.
    assert_count("fn f() { loop { break } }\n", 1);
}

#[test]
fn test_WB_STATUS_523_each_lazy_and_and_or_counts_1() {
    // f 1 + && 1 + || 1 + && 1 = 4.
    assert_count("fn f(a: bool, b: [bool; 2]) -> bool { a && b[0] || (a) && b[1] }\n", 4);
}

#[test]
fn test_WB_STATUS_523_an_or_and_an_and_after_a_number_that_ends_with_its_dot_count() {
    // f 1 + || 1 + && 1 = 3; g 1 + for 1, the dots of the range and of the method 0, + || 1 = 3. 3 + 3 = 6.
    assert_count(
        r#"fn f(a: f64, b: bool) -> bool { a == 1. || a == 2. && b }
fn g(a: (u8, bool)) { for _ in 0..1.max(2) { let _ = a.1 || a.0 == 1; } }
"#,
        6,
    );
}

#[test]
fn test_WB_STATUS_523_the_bitwise_operators_count_nothing() {
    // f 1 + & 0 + | 0 + ^ 0 + |= 0 + &= 0 = 1.
    assert_count("fn f(mut a: u8, b: u8) -> u8 { a |= b; a &= b; a & b | a ^ b }\n", 1);
}

#[test]
fn test_WB_STATUS_523_each_question_mark_operator_counts_1() {
    // f 1 + ?? 2 + ? 1 = 4.
    assert_count(
        "fn f(a: Option<Option<u8>>, b: Option<u8>) -> Option<u8> { let c = a??; Some(c + b?) }\n",
        4,
    );
}

#[test]
fn test_WB_STATUS_523_each_arm_of_a_match_beyond_the_first_counts_1() {
    // f 1 + 4 arms, so 3 = 4.
    assert_count(
        r#"fn f(a: u8) -> u8 {
    match a {
        0 => 1,
        1 => { 2 }
        2 => 3,
        _ => 4,
    }
}
"#,
        4,
    );
}

#[test]
fn test_WB_STATUS_523_a_match_of_one_arm_or_of_none_counts_nothing() {
    // f 1 + 1 arm, so 0 = 1; g 1 + no arm 0 = 1. 1 + 1 = 2.
    assert_count(
        r#"enum Never {}
fn f(a: u8) -> u8 { match a { b => b } }
fn g(a: Never) -> u8 { match a {} }
"#,
        2,
    );
}

#[test]
fn test_WB_STATUS_523_the_if_of_a_guard_counts_1_beside_its_arm() {
    // f 1 + 3 arms, so 2, + the guard's if 1 + its && 1 = 5.
    assert_count(
        r#"fn f(a: u8, b: bool) -> u8 {
    match a {
        0 => 1,
        c if c > 3 && b => 2,
        _ => 3,
    }
}
"#,
        5,
    );
}

#[test]
fn test_WB_STATUS_523_the_arms_of_a_match_in_an_arm_are_its_own() {
    // f 1 + the outer match's 2 arms, so 1, + the inner match's 3 arms, so 2 = 4.
    assert_count(
        r#"fn f(a: u8, b: u8) -> u8 {
    match a {
        0 => match b { 0 => 1, 1 => 2, _ => 3 },
        _ => 4,
    }
}
"#,
        4,
    );
}

#[test]
fn test_WB_STATUS_523_a_block_in_what_is_matched_is_not_the_body_of_the_match() {
    // f 1 + 3 arms, so 2 = 3; g 1 + 2 arms, so 1 = 2. 3 + 2 = 5.
    assert_count(
        r#"fn f(a: Option<u8>) -> u8 {
    match a.map(|b| { b + 1 }) { Some(0) => 1, Some(_) => 2, None => 3 }
}
fn g(a: *const u8) -> u8 {
    match unsafe { *a } { 0 => 1, _ => 2 }
}
"#,
        5,
    );
}

#[test]
fn test_WB_STATUS_523_what_a_closure_decides_belongs_to_the_function_that_holds_it() {
    // f 1 + the closure itself 0 + its if 1 + its && 1 = 3.
    assert_count(
        r#"fn f(a: Vec<u8>) -> usize {
    a.iter().map(|b| if *b > 1 && *b < 9 { 1 } else { 0 }).sum()
}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_a_function_in_a_function_is_one_of_its_own() {
    // f 1 + if 1 = 2; g, in f, 1 + for 1 = 2. 2 + 2 = 4.
    assert_count(
        r#"fn f(a: bool) {
    fn g() { for _ in 0..2 {} }
    if a { g() }
}
"#,
        4,
    );
}

// ---- What looks like a decision and is none ----

#[test]
fn test_WB_STATUS_523_the_for_of_an_impl_and_of_a_bound_is_no_loop() {
    // The impls' for 0, twice; clone 1; f 1 + for<'a> 0, twice = 1. 1 + 1 = 2.
    assert_count(
        r#"trait T { }
struct S<A>(A);
impl<A> T for S<A> {}
impl<A: Clone> Clone for S<A> {
    fn clone(&self) -> Self { S(self.0.clone()) }
}
fn f<F>(_a: F, _b: for<'a> fn(&'a u8)) where F: for<'a> Fn(&'a u8) {}
"#,
        2,
    );
}

#[test]
fn test_WB_STATUS_523_the_empty_parameters_of_a_closure_are_no_or() {
    // f 1 + || 0, four times = 1.
    assert_count(
        r#"fn f(a: Option<u8>) -> u8 {
    let b = || 1;
    let c = move || 2;
    let _d = (0, || 3);
    a.unwrap_or_else(|| b() + c())
}
"#,
        1,
    );
}

#[test]
fn test_WB_STATUS_523_an_or_beside_an_empty_closure_is_counted() {
    // f 1 + the closure's || 0 + || 1 in it + || 1 after it = 3.
    assert_count(
        "fn f(a: Option<bool>, b: bool) -> bool { a.unwrap_or_else(|| b || !b) || b }\n",
        3,
    );
}

#[test]
fn test_WB_STATUS_523_a_relaxed_bound_is_no_question_mark_operator() {
    // f 1 + ?Sized 0, twice = 1; g 1. 1 + 1 = 2.
    assert_count(
        r#"fn f<A: ?Sized>(_a: &A) {}
fn g<A>(_a: &A) where A: std::fmt::Debug + ?Sized {}
"#,
        2,
    );
}

#[test]
fn test_WB_STATUS_523_a_double_reference_is_no_and() {
    // f 1 + && 0: in a type, before a value, after a comma, after =, and in two patterns = 1.
    assert_count(
        r#"fn f(a: &&str, b: Vec<&&str>) -> usize {
    let c = &&1;
    let _d = (0, &&2);
    let &&_e = c;
    b.iter().filter(|&&&g| g == *a).count()
}
"#,
        1,
    );
}

#[test]
fn test_WB_STATUS_523_an_and_before_a_reference_is_counted() {
    // f 1 + && 1, the one after `a`; the & after it 0 = 2.
    assert_count("fn f(a: bool, b: &u8) -> bool { a && &1 == b }\n", 2);
}

#[test]
fn test_WB_STATUS_523_the_alternatives_of_a_pattern_count_nothing() {
    // f 1 + 2 arms, so 1, + | 0, three times + if let 1 = 3.
    assert_count(
        r#"fn f(a: u8) -> u8 {
    if let 7 | 8 = a { return 0 }
    match a { | 0 | 1 => 1, _ => 2 }
}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_words_in_strings_and_chars_count_nothing() {
    // f 1 + nothing in the literals = 1.
    assert_count(
        r####"fn f() {
    let _ = "if a && b || c? { for while match } \" if \\";
    let _ = "if
        a && b";
    let _ = r"if \";
    let _ = r##"if "quoted" && "# if "##;
    let _ = b"if && \" if";
    let _ = br#"if " && "#;
    let _ = c"if && if";
    let _ = ['"', '\'', '\\', '{', '?', '\u{7b}'];
    let _ = [b'"', b'\'', b'{'];
}
"####,
        1,
    );
}

#[test]
fn test_WB_STATUS_523_a_char_literal_is_told_from_a_lifetime() {
    // f 1 + if 1 + && 1 = 3: no text between two lifetimes, or a lifetime and a char, is taken for a literal.
    assert_count(
        r#"fn f<'a>(a: &'a str, b: &'static str) -> &'a str {
    if a.contains('a') && b.contains('"') { a } else { "" }
}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_words_in_comments_count_nothing_nested_ones_too() {
    // f 1 + if 1, the one after the comments = 2.
    assert_count(
        r#"//! if a && b { "
/// if you && me ' { (
fn f(a: bool) {
    // if a || b? " {
    /* if /* while && */ for ' " { || */
    if a {}
}
"#,
        2,
    );
}

#[test]
fn test_WB_STATUS_523_a_raw_identifier_and_a_name_that_holds_a_word_are_no_decision() {
    // match, the function, 1; f 1 + nothing for r#if, r#for, r#while, iffy, for_each and r#match = 1. 1 + 1 = 2.
    assert_count(
        r#"fn r#match(r#if: u8) -> u8 { r#if }
fn f() {
    let r#for = 1;
    let r#while = r#match(r#for);
    let iffy = r#while;
    (0..iffy).for_each(drop);
}
"#,
        2,
    );
}

#[test]
fn test_WB_STATUS_523_an_and_after_a_raw_identifier_is_counted() {
    // f 1 + && 1 = 2.
    assert_count("fn f(r#in: bool, b: bool) -> bool { r#in && b }\n", 2);
}

// ---- Macros ----

#[test]
fn test_WB_STATUS_523_what_a_macro_is_given_counts_by_the_same_rules() {
    // f 1 + matches! itself 0, its | 0, its guard's if 1 + the && 1 and the ? 1 in assert! + the match in vec!, of 2
    // arms, so 1 = 5.
    assert_count(
        r#"fn f(a: u8, b: Option<bool>) -> Option<Vec<u8>> {
    let c = matches!(a, 1 | 2 if a > 1);
    assert!(c && b?);
    Some(vec![match a { 0 => 1, _ => 2 }])
}
"#,
        5,
    );
}

#[test]
fn test_WB_STATUS_523_an_arrow_in_a_macro_outside_a_match_counts_nothing() {
    // f 1 + => 0, three times = 1.
    assert_count("fn f() { table! { 1 => 2, 3 => 4, 5 => 6 } }\n", 1);
}

#[test]
fn test_WB_STATUS_523_the_rules_and_the_repetitions_of_a_macro_rules_count_nothing() {
    // f 1 + the => of 2 rules 0 + the ? of $(,)? 0 + the if in a rule 1 = 2.
    assert_count(
        r#"fn f() {
    macro_rules! pick {
        ($a:expr $(,)?) => { $a };
        ($a:expr, $b:expr) => { if $a { 1 } else { $b } };
    }
    let _ = pick!(true, 2);
}
"#,
        2,
    );
}

// ---- What is no function, or is not counted ----

#[test]
fn test_WB_STATUS_523_a_method_with_no_body_counts_nothing() {
    // a 0 and b 0, which have no body; c 1 + if 1 = 2; d, of the extern block, 0. Their sum is 2.
    assert_count(
        r#"trait T {
    fn a(&self);
    fn b(&self, c: [u8; 2]) -> [u8; 2];
    fn c(&self, d: [u8; 2]) { if d[0] > 1 { self.a() } }
}
extern "C" {
    fn d(a: u8);
}
"#,
        2,
    );
}

#[test]
fn test_WB_STATUS_523_the_type_of_a_function_pointer_is_no_function() {
    // The type 0; f 1 + its parameter's type 0 = 1.
    assert_count(
        r#"type F = fn(u8) -> u8;
struct S { a: unsafe extern "C" fn() }
fn f(a: fn(u8) -> u8) -> F { a }
"#,
        1,
    );
}

#[test]
fn test_WB_STATUS_523_what_is_decided_outside_a_function_counts_nothing() {
    // The if and the && of the constant 0, for they are in no function; f 1.
    assert_count(
        r#"const A: bool = true;
const B: u8 = if A && !A { 1 } else { 2 };
fn f() -> u8 { B }
"#,
        1,
    );
}

#[test]
fn test_WB_STATUS_523_a_module_under_cfg_test_is_not_counted() {
    // f 1 + if 1 = 2; the module tests 0; g, after it, 1. 2 + 1 = 3.
    assert_count(
        r#"fn f(a: bool) { if a {} }
#[cfg(test)]
mod tests {
    #[test]
    fn t() { if true && true {} }
}
fn g() {}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_an_item_under_cfg_test_ends_where_it_ends() {
    // Under #[cfg(test)]: the use 0, the module with no body 0, the constant 0, and a 0, with an attribute between.
    // f 1 + if 1 = 2; of the methods, b 0, under #[cfg(test)], and c 1. 2 + 1 = 3.
    assert_count(
        r#"#[cfg(test)]
use std::{fs, io};
#[cfg(test)]
mod more;
#[cfg(test)]
const A: [u8; 2] = [1, 2];
#[cfg(test)]
#[allow(dead_code)]
/// Help for a test.
fn a(b: [u8; 2]) -> bool { b[0] > 1 && b[1] > 1 }
fn f(a: bool) { if a {} }
struct S;
impl S {
    #[cfg(test)]
    fn b(&self) { for _ in 0..2 {} }
    fn c(&self) {}
}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_an_arm_under_cfg_test_does_not_end_with_the_braces_of_its_pattern() {
    // f 1 + 2 arms that are counted, so 1, + the arm under #[cfg(test)] and its && 0 = 2.
    assert_count(
        r#"enum E { A { b: bool }, B, C }
fn f(a: E) -> bool {
    match a {
        #[cfg(test)]
        E::A { b } => b && true,
        E::B => true,
        _ => false,
    }
}
"#,
        2,
    );
}

#[test]
fn test_WB_STATUS_523_code_under_another_cfg_is_counted() {
    // f 1 + if 1 = 2; g 1. 2 + 1 = 3.
    assert_count(
        r#"#[cfg(not(test))]
fn f(a: bool) { if a {} }
#[cfg(unix)]
fn g() {}
"#,
        3,
    );
}

#[test]
fn test_WB_STATUS_523_a_file_with_no_function_counts_0() {
    // No function, so 0.
    assert_count(
        r#"//! Only words.
pub struct S;
"#,
        0,
    );
}
