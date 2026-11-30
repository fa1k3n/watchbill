//! A small JSON reader for the tests of the JSON forms of `wb` (`--format json`, #378, #380, #387). No crate: `wb` only
//! writes JSON, and the tests read what it wrote. It is strict, so that a line that is not valid JSON fails the test:
//! no trailing text, no raw control character in a string, no escape that is not JSON's, no lone surrogate, no number
//! that JSON does not write, and no key written twice in one object.

#![allow(dead_code)]

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Object(Vec<(String, Json)>),
    Array(Vec<Json>),
    Str(String),
    /// The number as it was written.
    Num(String),
    Bool(bool),
    Null,
}

impl Json {
    /// The value of `key` of an object, or `None` where this is no object or has no such key.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    /// The value of `key`, and a failure that names the key where there is none.
    pub fn at(&self, key: &str) -> &Json {
        self.get(key)
            .unwrap_or_else(|| panic!("no field {:?} in {:?}", key, self))
    }

    pub fn keys(&self) -> Vec<&str> {
        match self {
            Json::Object(pairs) => pairs.iter().map(|(name, _)| name.as_str()).collect(),
            _ => Vec::new(),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(text) => text.parse().ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        *self == Json::Null
    }

    /// The strings of an array of strings; a failure where it is none.
    pub fn strings(&self) -> Vec<&str> {
        self.as_array()
            .unwrap_or_else(|| panic!("not an array: {:?}", self))
            .iter()
            .map(|item| item.as_str().unwrap_or_else(|| panic!("not a string: {:?}", item)))
            .collect()
    }
}

/// Reads one JSON value that is the whole of `text`, or says where it is not valid JSON.
pub fn parse(text: &str) -> Result<Json, String> {
    let mut reader = Reader {
        chars: text.chars().collect(),
        at: 0,
    };
    reader.space();
    let value = reader.value()?;
    reader.space();
    if reader.at < reader.chars.len() {
        return Err(format!("text after the value, at {}", reader.at));
    }
    Ok(value)
}

/// Reads each line of `text` as one object; a failure names the line that is not.
pub fn lines(text: &str) -> Vec<Json> {
    assert!(
        text.is_empty() || text.ends_with('\n'),
        "the last line has no line feed: {:?}",
        text
    );
    text.lines()
        .map(|line| match parse(line) {
            Ok(value @ Json::Object(_)) => value,
            Ok(other) => panic!("a line that is no object: {:?}", other),
            Err(why) => panic!("not valid JSON ({}): {:?}", why, line),
        })
        .collect()
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn space(&mut self) {
        while matches!(self.chars.get(self.at), Some(' ' | '\t' | '\n' | '\r')) {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn word(&mut self, word: &str, value: Json) -> Result<Json, String> {
        for want in word.chars() {
            if self.peek() != Some(want) {
                return Err(format!("`{}` expected at {}", word, self.at));
            }
            self.at += 1;
        }
        Ok(value)
    }

    fn value(&mut self) -> Result<Json, String> {
        match self.peek() {
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => self.string().map(Json::Str),
            Some('t') => self.word("true", Json::Bool(true)),
            Some('f') => self.word("false", Json::Bool(false)),
            Some('n') => self.word("null", Json::Null),
            Some('-' | '0'..='9') => self.number(),
            other => Err(format!("a value expected at {}, found {:?}", self.at, other)),
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.at += 1;
        let mut pairs: Vec<(String, Json)> = Vec::new();
        self.space();
        if self.peek() == Some('}') {
            self.at += 1;
            return Ok(Json::Object(pairs));
        }
        loop {
            self.space();
            if self.peek() != Some('"') {
                return Err(format!("a key expected at {}", self.at));
            }
            let key = self.string()?;
            if pairs.iter().any(|(name, _)| *name == key) {
                return Err(format!("the key {:?} is written twice", key));
            }
            self.space();
            if self.peek() != Some(':') {
                return Err(format!("`:` expected at {}", self.at));
            }
            self.at += 1;
            self.space();
            let value = self.value()?;
            pairs.push((key, value));
            self.space();
            match self.peek() {
                Some(',') => self.at += 1,
                Some('}') => {
                    self.at += 1;
                    return Ok(Json::Object(pairs));
                }
                _ => return Err(format!("`,` or `}}` expected at {}", self.at)),
            }
        }
    }

    fn array(&mut self) -> Result<Json, String> {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.peek() == Some(']') {
            self.at += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.space();
            items.push(self.value()?);
            self.space();
            match self.peek() {
                Some(',') => self.at += 1,
                Some(']') => {
                    self.at += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(format!("`,` or `]` expected at {}", self.at)),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut number = 0;
        for _ in 0..4 {
            let digit = self
                .peek()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| format!("four hex digits expected at {}", self.at))?;
            number = number * 16 + digit;
            self.at += 1;
        }
        Ok(number)
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut text = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err("a string is not ended".to_string());
            };
            self.at += 1;
            match c {
                '"' => return Ok(text),
                c if (c as u32) < 0x20 => {
                    return Err(format!("a raw control character in a string at {}", self.at - 1))
                }
                '\\' => {
                    let Some(escaped) = self.peek() else {
                        return Err("an escape is not ended".to_string());
                    };
                    self.at += 1;
                    match escaped {
                        '"' => text.push('"'),
                        '\\' => text.push('\\'),
                        '/' => text.push('/'),
                        'b' => text.push('\u{8}'),
                        'f' => text.push('\u{c}'),
                        'n' => text.push('\n'),
                        'r' => text.push('\r'),
                        't' => text.push('\t'),
                        'u' => {
                            let first = self.hex4()?;
                            let code = if (0xd800..0xdc00).contains(&first) {
                                if self.peek() != Some('\\') || self.chars.get(self.at + 1) != Some(&'u') {
                                    return Err("a high surrogate with no low one".to_string());
                                }
                                self.at += 2;
                                let low = self.hex4()?;
                                if !(0xdc00..0xe000).contains(&low) {
                                    return Err("a high surrogate with no low one".to_string());
                                }
                                0x10000 + ((first - 0xd800) << 10) + (low - 0xdc00)
                            } else if (0xdc00..0xe000).contains(&first) {
                                return Err("a lone low surrogate".to_string());
                            } else {
                                first
                            };
                            text.push(char::from_u32(code).ok_or("a code that is no character")?);
                        }
                        other => return Err(format!("`\\{}` is no escape of JSON", other)),
                    }
                }
                c => text.push(c),
            }
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.at;
        if self.peek() == Some('-') {
            self.at += 1;
        }
        match self.peek() {
            Some('0') => self.at += 1,
            Some('1'..='9') => {
                while matches!(self.peek(), Some('0'..='9')) {
                    self.at += 1;
                }
            }
            _ => return Err(format!("a digit expected at {}", self.at)),
        }
        if self.peek() == Some('.') {
            self.at += 1;
            if !matches!(self.peek(), Some('0'..='9')) {
                return Err(format!("a digit expected at {}", self.at));
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.at += 1;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.at += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.at += 1;
            }
            if !matches!(self.peek(), Some('0'..='9')) {
                return Err(format!("a digit expected at {}", self.at));
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.at += 1;
            }
        }
        Ok(Json::Num(self.chars[start..self.at].iter().collect()))
    }
}
