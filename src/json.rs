//! A small JSON writer (#378). This is the part of a JSON crate that `wb` would use to write (#34): the value, and its
//! text on one line. A string is escaped as JSON asks: the quote, the backslash and each control character; anything
//! else is written as UTF-8. The only JSON `wb` reads, the exports of LikeC4, is read in `src/architecture.rs` (#579).

/// A JSON value. An object keeps its keys in the order they were given.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(u64),
    Text(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// A text, or null where there is none.
    pub fn text_or_null(text: Option<&str>) -> Value {
        text.map_or(Value::Null, |text| Value::Text(text.to_string()))
    }

    /// An array of texts.
    pub fn texts<S: AsRef<str>>(texts: &[S]) -> Value {
        Value::Array(
            texts
                .iter()
                .map(|text| Value::Text(text.as_ref().to_string()))
                .collect(),
        )
    }

    /// An object from its keys and values, in this order.
    pub fn object(fields: Vec<(&str, Value)>) -> Value {
        Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    /// The value as one line of JSON, with a line feed after it.
    pub fn line(&self) -> String {
        let mut text = String::new();
        self.write(&mut text);
        text.push('\n');
        text
    }

    fn write(&self, into: &mut String) {
        match self {
            Value::Null => into.push_str("null"),
            Value::Bool(true) => into.push_str("true"),
            Value::Bool(false) => into.push_str("false"),
            Value::Number(number) => into.push_str(&number.to_string()),
            Value::Text(text) => escape(text, into),
            Value::Array(items) => {
                into.push('[');
                for (at, item) in items.iter().enumerate() {
                    if at > 0 {
                        into.push(',');
                    }
                    item.write(into);
                }
                into.push(']');
            }
            Value::Object(fields) => {
                into.push('{');
                for (at, (key, value)) in fields.iter().enumerate() {
                    if at > 0 {
                        into.push(',');
                    }
                    escape(key, into);
                    into.push(':');
                    value.write(into);
                }
                into.push('}');
            }
        }
    }
}

/// `text` as a JSON string, quotes included: the short forms where JSON has them, `\u00XX` for the other control
/// characters, and every other character as it is.
fn escape(text: &str, into: &mut String) {
    into.push('"');
    for c in text.chars() {
        match c {
            '"' => into.push_str("\\\""),
            '\\' => into.push_str("\\\\"),
            '\n' => into.push_str("\\n"),
            '\r' => into.push_str("\\r"),
            '\t' => into.push_str("\\t"),
            '\u{8}' => into.push_str("\\b"),
            '\u{c}' => into.push_str("\\f"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => into.push_str(&format!("\\u{:04x}", c as u32)),
            c => into.push(c),
        }
    }
    into.push('"');
}
