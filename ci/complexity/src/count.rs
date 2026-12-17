//! The functions with a body in Rust tokens, each with McCabe's number: 1 and its decision points. A decision point is an
//! `if`, a `let ... else`, a `while`, a `for` loop, a `&&`, a `||`, a `?`, and each arm of a `match` beyond the first.
//! `ci/complexity/README.md` says it for people, and the tests in `tests/count.rs` hold it.

use crate::tokens::Token;

/// The words of Rust that no value ends with: after one of them a `&&` is two references, a `||` is a closure with no
/// parameters, and a `{` is a block, never the body of the `match` or the `if` before it.
const NO_VALUE: [&str; 23] = [
    "as", "async", "break", "const", "dyn", "else", "fn", "for", "if", "impl", "in", "let", "loop", "match", "move",
    "mut", "pub", "ref", "return", "static", "unsafe", "where", "while",
];

/// A function with a body.
pub struct Function {
    /// Its own number: a function in it has its own and is not counted here.
    pub number: usize,
    /// The line of its `fn`.
    pub line: usize,
    /// Its name as it is written, with no path before it.
    pub name: String,
}

/// The functions of a file, in the order they start in.
pub fn functions(file: &[Token]) -> Vec<Function> {
    let mut functions = Vec::new();
    // What is decided outside a function counts for none.
    walk(file, &mut functions);
    functions
}

fn is_word(token: Option<&Token>, word: &str) -> bool {
    matches!(token, Some(Token::Word(found, _)) if found == word)
}

fn is_sign(token: Option<&Token>, sign: char) -> bool {
    matches!(token, Some(Token::Other(found)) if *found == sign)
}

/// The token before `at` in its group.
fn before(tokens: &[Token], at: usize) -> Option<&Token> {
    at.checked_sub(1).map(|at| &tokens[at])
}

/// Whether the token before `at` ends a value, so that the sign at `at` stands after one: the `&&` of `a && b`, not of
/// `(&&a)`; the `?` of `a?`, not of `A: ?Sized`.
fn after_a_value(tokens: &[Token], at: usize) -> bool {
    match before(tokens, at) {
        Some(Token::Word(word, _)) => !NO_VALUE.contains(&word.as_str()),
        Some(Token::Raw(_) | Token::Literal | Token::Other('?')) => true,
        Some(Token::Group(bracket, _)) => match before(tokens, at - 1) {
            // $(...)? and $(...)&& repeat, in the rules of a macro.
            Some(Token::Other('$')) => false,
            // An attribute, #[...].
            Some(Token::Other('#')) => *bracket != '[',
            // The block of an arm, which ends it: what follows is the next pattern.
            Some(Token::Sign("=>")) => *bracket != '{',
            _ => true,
        },
        _ => false,
    }
}

/// The decision points of `tokens` outside the functions in them. Those functions are added to `functions`, each before
/// the ones in it.
fn walk(tokens: &[Token], functions: &mut Vec<Function>) -> usize {
    let mut decided = 0;
    let mut at = 0;
    while at < tokens.len() {
        if is_cfg_test(&tokens[at..]) {
            at = after_the_item(tokens, at + 2);
            continue;
        }
        if let (Token::Word(_, line), Some(body)) = (&tokens[at], body_of_function(tokens, at)) {
            let place = functions.len();
            functions.push(Function {
                number: 1,
                line: *line,
                name: name_at(tokens, at + 1),
            });
            if let Token::Group(_, inside) = &tokens[body] {
                functions[place].number += walk(inside, functions);
            }
            at = body + 1;
            continue;
        }
        decided += match &tokens[at] {
            Token::Group(_, inside) => walk(inside, functions),
            _ => decisions(tokens, at),
        };
        at += 1;
    }
    decided
}

/// The name at `at`, after the `fn`, as it is written. In the rules of a macro it may be `$name`. `?` stands for what is
/// no name, which only a macro can be given. A name holds only letters, digits, `_`, `#` and `$`, so it needs no escape
/// in JSON.
fn name_at(tokens: &[Token], at: usize) -> String {
    match &tokens[at..] {
        [Token::Word(name, _) | Token::Raw(name), ..] => name.clone(),
        [Token::Other('$'), Token::Word(name, _), ..] => format!("${}", name),
        _ => "?".to_string(),
    }
}

/// The decision points of the one token at `at`.
fn decisions(tokens: &[Token], at: usize) -> usize {
    let next = tokens.get(at + 1);
    let counts = match &tokens[at] {
        Token::Sign("&&" | "||") | Token::Other('?') => after_a_value(tokens, at),
        Token::Word(word, _) => match word.as_str() {
            "if" | "while" => true,
            // Not `impl A for B`, where a type is before it, nor `for<'a> fn(&'a u8)`.
            "for" => !is_sign(next, '<') && !is_sign(before(tokens, at), '>') && !after_a_type(tokens, at),
            // The `else` of an `if` follows a block; what a `let ... else` takes apart never ends with one.
            "else" => !matches!(before(tokens, at), None | Some(Token::Group('{', _))),
            "match" => return arms(tokens, at).saturating_sub(1),
            _ => false,
        },
        _ => false,
    };
    usize::from(counts)
}

/// Whether what is before the `for` at `at` can end the trait of an `impl`: a name, or the parameters of `Fn(A)`.
fn after_a_type(tokens: &[Token], at: usize) -> bool {
    match before(tokens, at) {
        Some(Token::Group(bracket, _)) => *bracket == '(',
        _ => after_a_value(tokens, at),
    }
}

/// The arms of the `match` at `at`: the arrows that stand in its body itself, in no deeper bracket.
fn arms(tokens: &[Token], at: usize) -> usize {
    let Some(Token::Group(_, body)) = block_after(tokens, at + 1).map(|body| &tokens[body]) else {
        return 0;
    };
    let (mut arms, mut at) = (0, 0);
    while at < body.len() {
        if is_cfg_test(&body[at..]) {
            at = after_the_item(body, at + 2);
            continue;
        }
        arms += usize::from(body[at] == Token::Sign("=>"));
        at += 1;
    }
    arms
}

/// Where the block is that belongs to a `match`, an `if` or a `while`, whose condition starts at `at`: the first `{`
/// that stands after a value, for a `{` with none before it is a block in the condition.
fn block_after(tokens: &[Token], mut at: usize) -> Option<usize> {
    let start = at;
    while at < tokens.len() {
        match &tokens[at] {
            Token::Group('{', _) if at > start && (after_a_value(tokens, at) || is_sign(before(tokens, at), '>')) => {
                return Some(at)
            }
            // One in the condition takes its own block first.
            Token::Word(word, _) if ["if", "match", "while"].contains(&word.as_str()) => {
                at = block_after(tokens, at + 1)?
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// Where the body is of the function whose `fn` is at `at`. None where there is no `fn`, or no body, or where it is the
/// type of a pointer, `fn(u8)`.
fn body_of_function(tokens: &[Token], at: usize) -> Option<usize> {
    if !is_word(tokens.get(at), "fn") || matches!(tokens.get(at + 1), None | Some(Token::Group(..))) {
        return None;
    }
    // A block between < and > is a value of a generic type, A<{ 1 }>.
    let mut depth = 0;
    for (at, token) in tokens.iter().enumerate().skip(at + 1) {
        match token {
            Token::Other('<') => depth += 1,
            Token::Other('>') => depth -= 1,
            Token::Other(';') => return None,
            Token::Group('{', _) if depth == 0 => return Some(at),
            _ => {}
        }
    }
    None
}

/// Whether `tokens` start with `#[cfg(test)]`, and no other `cfg`.
fn is_cfg_test(tokens: &[Token]) -> bool {
    let [Token::Other('#'), Token::Group('[', attribute), ..] = tokens else {
        return false;
    };
    let [cfg, Token::Group('(', condition)] = attribute.as_slice() else {
        return false;
    };
    is_word(Some(cfg), "cfg") && condition.len() == 1 && is_word(condition.first(), "test")
}

/// Where the item that starts at `at`, its other attributes first, has ended. It ends with its block or with a `;`; a
/// `use`, a constant or a `let`, which may hold a block, only with the `;`; and an arm of a `match` with a `,` too, but
/// not with the braces of its pattern, which the arrow follows.
fn after_the_item(tokens: &[Token], mut at: usize) -> usize {
    while is_sign(tokens.get(at), '#') {
        at += 2;
    }
    if is_word(tokens.get(at), "pub") {
        at += 1;
        if matches!(tokens.get(at), Some(Token::Group('(', _))) {
            at += 1;
        }
    }
    let to_the_semicolon = match tokens.get(at) {
        Some(Token::Word(word, _)) if word == "const" => !["async", "extern", "fn", "unsafe"]
            .iter()
            .any(|word| is_word(tokens.get(at + 1), word)),
        Some(Token::Word(word, _)) => ["let", "static", "type", "use"].contains(&word.as_str()),
        _ => false,
    };
    let mut arm = false;
    while at < tokens.len() {
        match &tokens[at] {
            Token::Other(';') => return at + 1,
            Token::Other(',') if arm => return at + 1,
            Token::Sign("=>") => arm = true,
            Token::Group('{', _) if !to_the_semicolon && tokens.get(at + 1) != Some(&Token::Sign("=>")) => {
                return at + 1
            }
            _ => {}
        }
        at += 1;
    }
    at
}
