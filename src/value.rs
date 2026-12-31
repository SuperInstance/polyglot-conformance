//! The value algebra: what may appear inside an identity.

use crate::encode::encode_value;
use crate::error::IdentityError;

/// The kind of a [`Value`], as seen from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueTag {
    /// A 64-bit signed integer.
    Int,
    /// A boolean.
    Bool,
    /// An opaque byte string.
    Bytes,
    /// Printable-ASCII text.
    Text,
    /// An ordered list. Order is part of the meaning.
    List,
    /// An unordered set. Order is not part of the meaning.
    Set,
    /// A keyed map. Key order is not part of the meaning.
    Map,
}

/// The private shape of a value.
///
/// It is private so that the invariants the encoder relies on — map keys are
/// unique, text is printable ASCII — cannot be broken by constructing a
/// value directly. Every value is made through a constructor that checks
/// them.
#[derive(Clone, Debug)]
pub(crate) enum Kind {
    Int(i64),
    Bool(bool),
    Bytes(Vec<u8>),
    Text(String),
    List(Vec<Value>),
    Set(Vec<Value>),
    Map(Vec<(String, Value)>),
}

/// A value inside an identity.
///
/// Values are built through constructors that refuse anything they cannot
/// represent exactly: [`Value::text`] refuses text that is not printable
/// ASCII, [`Value::map`] refuses a duplicate key, and
/// [`Value::from_json_number`] refuses anything that is not a canonical
/// integer.
#[derive(Clone, Debug)]
pub struct Value {
    kind: Kind,
}

impl Value {
    /// A 64-bit signed integer.
    pub fn int(v: i64) -> Self {
        Value { kind: Kind::Int(v) }
    }

    /// A boolean.
    pub fn bool(v: bool) -> Self {
        Value {
            kind: Kind::Bool(v),
        }
    }

    /// An opaque byte string.
    ///
    /// Bytes are compared exactly and are never interpreted. This is where a
    /// subject identifier, a digest, or a raw sensor frame belongs.
    pub fn bytes(v: impl Into<Vec<u8>>) -> Self {
        Value {
            kind: Kind::Bytes(v.into()),
        }
    }

    /// Printable-ASCII text.
    ///
    /// Refuses anything outside `0x20`..=`0x7E`. See
    /// [`IdentityError::NonAsciiText`] for why there is no normalisation
    /// step hiding behind this.
    pub fn text(v: &str) -> Result<Self, IdentityError> {
        if !is_printable_ascii(v) {
            return Err(IdentityError::NonAsciiText);
        }
        Ok(Value {
            kind: Kind::Text(v.to_string()),
        })
    }

    /// An ordered list. The order is part of the value.
    pub fn list(v: Vec<Value>) -> Self {
        Value {
            kind: Kind::List(v),
        }
    }

    /// An unordered set.
    ///
    /// Repeated elements are allowed here and removed when the value is
    /// written down: `{a, a}` and `{a}` are the same set.
    pub fn set(v: Vec<Value>) -> Self {
        Value { kind: Kind::Set(v) }
    }

    /// A keyed map.
    ///
    /// Refuses an empty key, a key outside printable ASCII, and a key that
    /// appears twice.
    pub fn map<K, I>(entries: I) -> Result<Self, IdentityError>
    where
        K: AsRef<str>,
        I: IntoIterator<Item = (K, Value)>,
    {
        let mut out: Vec<(String, Value)> = Vec::new();
        for (key, value) in entries {
            let key = key.as_ref();
            if key.is_empty() {
                return Err(IdentityError::EmptyName);
            }
            if !is_printable_ascii(key) {
                return Err(IdentityError::NonAsciiText);
            }
            if out.iter().any(|(k, _)| k == key) {
                return Err(IdentityError::DuplicateKey);
            }
            out.push((key.to_string(), value));
        }
        Ok(Value {
            kind: Kind::Map(out),
        })
    }

    /// Reads a number literal as an identity integer.
    ///
    /// This is the door a floating-point value would come through. JSON has
    /// exactly one number type, so a TypeScript or JavaScript leg that reads
    /// `{"score": 1.5}` arrives here with the text `"1.5"`. It is
    /// refused with [`IdentityError::FloatNotPermitted`] — not rounded,
    /// not truncated, not accepted as a float that happens to be whole.
    ///
    /// The accepted form is exactly: an optional `-`, then decimal digits,
    /// with no leading zeros (except the single digit `0`), no `+`, no
    /// `-0`, no `.` and no exponent.
    ///
    /// ```
    /// use polyglot_conformance::{IdentityError, Value};
    ///
    /// assert_eq!(Value::from_json_number("42").unwrap().as_int(), Some(42));
    /// assert_eq!(
    ///     Value::from_json_number("1.5"),
    ///     Err(IdentityError::FloatNotPermitted)
    /// );
    /// assert_eq!(
    ///     Value::from_json_number("007"),
    ///     Err(IdentityError::NonCanonicalInteger)
    /// );
    /// ```
    pub fn from_json_number(literal: &str) -> Result<Self, IdentityError> {
        parse_integer_literal(literal).map(Value::int)
    }

    /// What kind of value this is.
    pub fn tag(&self) -> ValueTag {
        match self.kind {
            Kind::Int(_) => ValueTag::Int,
            Kind::Bool(_) => ValueTag::Bool,
            Kind::Bytes(_) => ValueTag::Bytes,
            Kind::Text(_) => ValueTag::Text,
            Kind::List(_) => ValueTag::List,
            Kind::Set(_) => ValueTag::Set,
            Kind::Map(_) => ValueTag::Map,
        }
    }

    /// The integer, if this is an integer.
    pub fn as_int(&self) -> Option<i64> {
        match &self.kind {
            Kind::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// The boolean, if this is a boolean.
    pub fn as_bool(&self) -> Option<bool> {
        match &self.kind {
            Kind::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// The bytes, if this is a byte string.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match &self.kind {
            Kind::Bytes(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// The text, if this is text.
    pub fn as_text(&self) -> Option<&str> {
        match &self.kind {
            Kind::Text(v) => Some(v.as_str()),
            _ => None,
        }
    }

    /// The elements, if this is a list.
    pub fn as_list(&self) -> Option<&[Value]> {
        match &self.kind {
            Kind::List(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// The elements, if this is a set.
    pub fn as_set(&self) -> Option<&[Value]> {
        match &self.kind {
            Kind::Set(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// The entries, if this is a map.
    pub fn as_map(&self) -> Option<&[(String, Value)]> {
        match &self.kind {
            Kind::Map(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    pub(crate) fn kind(&self) -> &Kind {
        &self.kind
    }
}

/// Two values are equal when they mean the same thing.
///
/// For a set and a map that means ignoring how the elements or keys happened
/// to be ordered, and ignoring a repeated element in a set. For a list it
/// means order counts. This is the equality that the canonical encoding
/// realises, so it is the equality a round trip must preserve.
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        encode_value(self) == encode_value(other)
    }
}

impl Eq for Value {}

/// Whether a string is printable ASCII (`0x20`..=`0x7E`).
pub(crate) fn is_printable_ascii(s: &str) -> bool {
    s.bytes().all(|b| (0x20..=0x7E).contains(&b))
}

/// Whether a byte string is printable ASCII.
pub(crate) fn is_printable_ascii_bytes(b: &[u8]) -> bool {
    b.iter().all(|&c| (0x20..=0x7E).contains(&c))
}

/// Parses a canonical integer literal into an `i64`.
///
/// Shared by [`Value::from_json_number`] and the JSON reader so that both
/// doors refuse exactly the same literals.
pub(crate) fn parse_integer_literal(literal: &str) -> Result<i64, IdentityError> {
    let bytes = literal.as_bytes();
    if bytes.is_empty() {
        return Err(IdentityError::NonCanonicalInteger);
    }
    if bytes.iter().any(|&b| b == b'.' || b == b'e' || b == b'E') {
        return Err(IdentityError::FloatNotPermitted);
    }
    let (negative, digits) = match bytes[0] {
        b'-' => (true, &bytes[1..]),
        _ => (false, bytes),
    };
    if digits.is_empty() || !digits.iter().all(|b| b.is_ascii_digit()) {
        return Err(IdentityError::NonCanonicalInteger);
    }
    if digits.len() > 1 && digits[0] == b'0' {
        return Err(IdentityError::NonCanonicalInteger);
    }
    if negative && digits == b"0" {
        return Err(IdentityError::NonCanonicalInteger);
    }
    let mut magnitude: u64 = 0;
    for &d in digits {
        magnitude = magnitude
            .checked_mul(10)
            .and_then(|m| m.checked_add(u64::from(d - b'0')))
            .ok_or(IdentityError::IntegerOutOfRange)?;
    }
    let limit: u64 = if negative {
        1u64 << 63
    } else {
        (1u64 << 63) - 1
    };
    if magnitude > limit {
        return Err(IdentityError::IntegerOutOfRange);
    }
    Ok(if negative {
        (magnitude as i64).wrapping_neg()
    } else {
        magnitude as i64
    })
}
