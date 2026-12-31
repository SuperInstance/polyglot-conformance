//! A small JSON reader and writer for a deliberately narrow subset.
//!
//! The corpus has to be readable by implementations in other languages, so
//! it is JSON. But JSON has one number type, optional escapes, and no
//! distinction between an absent field and an empty one — so the reader
//! refuses anything it cannot represent exactly rather than guessing:
//!
//! - numbers must be canonical integers; a fractional or exponent form is
//!   refused as a float;
//! - text must be printable ASCII, and only the eight simple escapes are
//!   understood;
//! - an object may not repeat a key;
//! - `null` is understood but never produced, because no part of a state
//!   description is optional in a way `null` would express.

use crate::error::IdentityError;
use crate::value::parse_integer_literal;
use core::fmt;

/// A JSON value, restricted to what the corpus uses.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// The literal `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A canonical integer.
    Int(i64),
    /// A printable-ASCII string.
    Str(String),
    /// An array.
    Array(Vec<Json>),
    /// An object, in the order the keys were read.
    Object(Vec<(String, Json)>),
}

/// Why a JSON document was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum JsonError {
    /// The document did not match the supported subset.
    Malformed {
        /// Byte offset the reader was at.
        at: usize,
        /// What was wrong there.
        what: &'static str,
    },
    /// A number was not an admissible identity integer.
    Integer(IdentityError),
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsonError::Malformed { at, what } => write!(f, "malformed JSON at byte {at}: {what}"),
            JsonError::Integer(e) => write!(f, "malformed JSON number: {e}"),
        }
    }
}

impl std::error::Error for JsonError {}

impl From<IdentityError> for JsonError {
    fn from(e: IdentityError) -> Self {
        JsonError::Integer(e)
    }
}

/// Reads a JSON document in the supported subset.
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let mut reader = Reader {
        bytes: text.as_bytes(),
        pos: 0,
    };
    reader.skip_whitespace();
    let value = reader.value()?;
    reader.skip_whitespace();
    if reader.pos != reader.bytes.len() {
        return Err(JsonError::Malformed {
            at: reader.pos,
            what: "content after the top-level value",
        });
    }
    Ok(value)
}

/// Writes a JSON value in a readable, deterministic shape.
///
/// Object entries are written in the order they are held. Nothing here
/// depends on a hash table, so the same value always produces the same text.
pub fn render(value: &Json) -> String {
    let mut out = String::new();
    render_into(value, 0, &mut out);
    out
}

fn render_into(value: &Json, indent: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(i) => out.push_str(&i.to_string()),
        Json::Str(s) => write_string(s, out),
        Json::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (n, item) in items.iter().enumerate() {
                out.push_str(&" ".repeat(indent + 2));
                render_into(item, indent + 2, out);
                if n + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&" ".repeat(indent));
            out.push(']');
        }
        Json::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (n, (key, item)) in entries.iter().enumerate() {
                out.push_str(&" ".repeat(indent + 2));
                write_string(key, out);
                out.push_str(": ");
                render_into(item, indent + 2, out);
                if n + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&" ".repeat(indent));
            out.push('}');
        }
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect(&mut self, b: u8, what: &'static str) -> Result<(), JsonError> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(JsonError::Malformed { at: self.pos, what })
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, JsonError> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(JsonError::Malformed {
                at: self.pos,
                what: "unknown literal",
            })
        }
    }

    fn value(&mut self) -> Result<Json, JsonError> {
        match self.peek() {
            None => Err(JsonError::Malformed {
                at: self.pos,
                what: "the document ended early",
            }),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'n') => self.literal("null", Json::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.number(),
            Some(_) => Err(JsonError::Malformed {
                at: self.pos,
                what: "unexpected character",
            }),
        }
    }

    fn object(&mut self) -> Result<Json, JsonError> {
        self.expect(b'{', "expected '{'")?;
        let mut entries: Vec<(String, Json)> = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_whitespace();
            let key = self.string()?;
            if entries.iter().any(|(k, _)| *k == key) {
                return Err(JsonError::Malformed {
                    at: self.pos,
                    what: "the same key appeared twice in one object",
                });
            }
            self.skip_whitespace();
            self.expect(b':', "expected ':'")?;
            self.skip_whitespace();
            let value = self.value()?;
            entries.push((key, value));
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(entries));
                }
                _ => {
                    return Err(JsonError::Malformed {
                        at: self.pos,
                        what: "expected ',' or '}'",
                    })
                }
            }
        }
    }

    fn array(&mut self) -> Result<Json, JsonError> {
        self.expect(b'[', "expected '['")?;
        let mut items: Vec<Json> = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.skip_whitespace();
            items.push(self.value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => {
                    return Err(JsonError::Malformed {
                        at: self.pos,
                        what: "expected ',' or ']'",
                    })
                }
            }
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.expect(b'"', "expected a string")?;
        let mut out = String::new();
        loop {
            let b = match self.peek() {
                Some(b) => b,
                None => {
                    return Err(JsonError::Malformed {
                        at: self.pos,
                        what: "the string was never closed",
                    })
                }
            };
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = match self.peek() {
                        Some(e) => e,
                        None => {
                            return Err(JsonError::Malformed {
                                at: self.pos,
                                what: "the escape was never finished",
                            })
                        }
                    };
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        _ => {
                            return Err(JsonError::Malformed {
                                at: self.pos - 1,
                                what: "unsupported escape",
                            })
                        }
                    }
                }
                0x20..=0x7E => {
                    out.push(b as char);
                    self.pos += 1;
                }
                _ => {
                    return Err(JsonError::Malformed {
                        at: self.pos,
                        what: "a byte outside printable ASCII",
                    })
                }
            }
        }
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let integer_digits = &self.bytes[digits_start..self.pos];
        let mut fractional = false;
        if self.peek() == Some(b'.') {
            fractional = true;
            self.pos += 1;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            fractional = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if integer_digits.is_empty() {
            return Err(JsonError::Malformed {
                at: start,
                what: "a number with no digits",
            });
        }
        if fractional {
            return Err(JsonError::Integer(IdentityError::FloatNotPermitted));
        }
        let token = match core::str::from_utf8(&self.bytes[start..self.pos]) {
            Ok(t) => t,
            Err(_) => {
                return Err(JsonError::Malformed {
                    at: start,
                    what: "a number with a byte outside ASCII",
                })
            }
        };
        Ok(Json::Int(parse_integer_literal(token)?))
    }
}
