//! Rust text as a tree of tokens: comments left out, a literal as one token, and what stands in brackets as one group.
//! It reads only as closely as the count needs, and refuses a text whose comments, literals or brackets do not close.

/// One token, or one group in brackets.
#[derive(Debug, PartialEq)]
pub enum Token {
    /// A word of Rust or a name, and the line it stands on.
    Word(String, usize),
    /// A raw identifier as it is written, `r#if`, which is never a word of Rust.
    Raw(String),
    Lifetime,
    /// A string, a char or a number.
    Literal,
    /// `&&`, `||`, `=>` and `->`, and any other sign by itself.
    Sign(&'static str),
    Other(char),
    /// The bracket that opens it, and what is in it.
    Group(char, Vec<Token>),
}

/// The signs of two letters that the count asks for. `->` is here so that its `>` closes no `<`.
const SIGNS: [&str; 4] = ["&&", "||", "=>", "->"];

/// A group that is not closed yet.
struct Open {
    bracket: char,
    line: usize,
    /// The tokens before it, in the group that holds it.
    before: Vec<Token>,
}

/// The tokens of `text`, or why it cannot be read.
pub fn read(text: &str) -> Result<Vec<Token>, String> {
    let mut reader = Reader {
        text,
        at: 0,
        counted: (0, 1),
    };
    let mut tokens = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    loop {
        reader.skip_blanks_and_comments()?;
        let Some(letter) = reader.peek(0) else { break };
        match letter {
            '(' | '[' | '{' => {
                open.push(Open {
                    bracket: letter,
                    line: reader.line(reader.at),
                    before: std::mem::take(&mut tokens),
                });
                reader.at += 1;
            }
            ')' | ']' | '}' => {
                let line = reader.line(reader.at);
                let Some(group) = open.pop() else {
                    return Err(format!("the '{}' of line {} closes nothing", letter, line));
                };
                if !matches!((group.bracket, letter), ('(', ')') | ('[', ']') | ('{', '}')) {
                    return Err(format!(
                        "the '{}' of line {} is closed by the '{}' of line {}",
                        group.bracket, group.line, letter, line
                    ));
                }
                let inside = std::mem::replace(&mut tokens, group.before);
                tokens.push(Token::Group(group.bracket, inside));
                reader.at += 1;
            }
            _ => tokens.push(reader.token(letter)?),
        }
    }
    match open.pop() {
        Some(group) => Err(format!("the '{}' of line {} has no end", group.bracket, group.line)),
        None => Ok(tokens),
    }
}

/// Whether a name can start with `letter`.
fn starts_a_name(letter: char) -> bool {
    letter == '_' || letter.is_alphabetic()
}

/// Whether a name can go on with `letter`.
fn is_of_a_name(letter: char) -> bool {
    letter == '_' || letter.is_alphanumeric()
}

struct Reader<'a> {
    text: &'a str,
    /// The byte the next token starts at.
    at: usize,
    /// The last byte whose line was asked for, and its line.
    counted: (usize, usize),
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    /// The letter `ahead` letters after the next one.
    fn peek(&self, ahead: usize) -> Option<char> {
        self.rest().chars().nth(ahead)
    }

    /// The line of a byte, counted from 1. `at` is never before the byte last asked for: the count goes on from there, so
    /// that the text is gone through once and not for each token.
    fn line(&mut self, at: usize) -> usize {
        let (from, line) = self.counted;
        self.counted = (at, line + self.text[from..at].matches('\n').count());
        self.counted.1
    }

    fn no_end(&mut self, what: &str, start: usize) -> String {
        format!("the {} of line {} has no end", what, self.line(start))
    }

    /// Goes past the letters that `is` holds for, and gives them.
    fn take_while(&mut self, is: fn(char) -> bool) -> &'a str {
        let rest = self.rest();
        let end = rest.find(|letter| !is(letter)).unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
    }

    fn skip_blanks_and_comments(&mut self) -> Result<(), String> {
        loop {
            self.take_while(char::is_whitespace);
            if self.rest().starts_with("//") {
                self.take_while(|letter| letter != '\n');
            } else if self.rest().starts_with("/*") {
                self.skip_block_comment()?;
            } else {
                return Ok(());
            }
        }
    }

    /// Goes past a comment `/* ... */`, which may hold others.
    fn skip_block_comment(&mut self) -> Result<(), String> {
        let start = self.at;
        let mut depth = 0;
        loop {
            let rest = self.rest();
            if rest.starts_with("/*") {
                depth += 1;
                self.at += 2;
            } else if rest.starts_with("*/") {
                depth -= 1;
                self.at += 2;
                if depth == 0 {
                    return Ok(());
                }
            } else {
                let letter = rest.chars().next().ok_or_else(|| self.no_end("comment", start))?;
                self.at += letter.len_utf8();
            }
        }
    }

    /// The token that starts with `letter`, which is no blank, comment or bracket.
    fn token(&mut self, letter: char) -> Result<Token, String> {
        if starts_a_name(letter) {
            return self.word();
        }
        if letter.is_ascii_digit() {
            self.number();
            return Ok(Token::Literal);
        }
        match letter {
            '"' => return self.quoted('"'),
            // 'a' and '\n' are chars, 'a alone is a lifetime.
            '\'' if self.peek(1) == Some('\\') || self.peek(2) == Some('\'') => return self.quoted('\''),
            '\'' => {
                self.at += 1;
                self.take_while(is_of_a_name);
                return Ok(Token::Lifetime);
            }
            _ => {}
        }
        if let Some(sign) = SIGNS.into_iter().find(|sign| self.rest().starts_with(sign)) {
            self.at += sign.len();
            return Ok(Token::Sign(sign));
        }
        self.at += letter.len_utf8();
        Ok(Token::Other(letter))
    }

    /// A word, or the literal or the raw identifier it is the prefix of.
    fn word(&mut self) -> Result<Token, String> {
        let start = self.at;
        let word = self.take_while(is_of_a_name);
        let rest = self.rest();
        let after_hashes = rest.trim_start_matches('#');
        let hashes = rest.len() - after_hashes.len();
        match word {
            "r" | "br" | "cr" if after_hashes.starts_with('"') => {
                let end = format!("\"{}", "#".repeat(hashes));
                let found = after_hashes[1..]
                    .find(&end)
                    .ok_or_else(|| self.no_end("raw string", start))?;
                self.at += hashes + 1 + found + end.len();
                Ok(Token::Literal)
            }
            "r" if hashes == 1 && after_hashes.starts_with(starts_a_name) => {
                self.at += 1;
                self.take_while(is_of_a_name);
                Ok(Token::Raw(self.text[start..self.at].to_string()))
            }
            "b" | "c" if rest.starts_with('"') => self.quoted('"'),
            "b" if rest.starts_with('\'') => self.quoted('\''),
            _ => Ok(Token::Word(word.to_string(), self.line(start))),
        }
    }

    /// Goes past a number. The dot of `1.5` and of `1.` is of it, those of `0..9` and `1.max(2)` are not.
    fn number(&mut self) {
        self.take_while(is_of_a_name);
        if self.peek(0) == Some('.')
            && !self
                .peek(1)
                .is_some_and(|letter| letter == '.' || starts_a_name(letter))
        {
            self.at += 1;
            self.take_while(is_of_a_name);
        }
    }

    /// A string or a char, from its first quote to the next that no backslash is before.
    fn quoted(&mut self, quote: char) -> Result<Token, String> {
        let start = self.at;
        let mut letters = self.rest().char_indices().skip(1);
        while let Some((at, letter)) = letters.next() {
            if letter == '\\' {
                letters.next();
            } else if letter == quote {
                self.at = start + at + 1;
                return Ok(Token::Literal);
            }
        }
        Err(self.no_end(if quote == '"' { "string" } else { "char" }, start))
    }
}
