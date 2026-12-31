//! Turning a state into a description, and a description back into a state.
//!
//! A description is the human- and machine-readable form of a state: JSON,
//! with one object per value and one tag saying what the value is. It is the
//! form the conformance corpus ships, so a leg in another language can build
//! the state from the description and check the bytes it produces against the
//! bytes this crate produced.

use crate::encode::{encode_value, hex_bytes};
use crate::error::IdentityError;
use crate::json::{Json, JsonError};
use crate::state::{FieldMap, SubjectState};
use crate::value::{Value, ValueTag};
use core::fmt;

/// Why a description was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DescriptionError {
    /// The description was not valid JSON in the supported subset.
    Json(JsonError),
    /// The description held a value the identity path refuses.
    Identity(IdentityError),
    /// The description had a shape the contract does not allow.
    Shape(&'static str),
    /// A hex string was not a whole number of hex digits.
    BadHex,
}

impl fmt::Display for DescriptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DescriptionError::Json(e) => write!(f, "bad description: {e}"),
            DescriptionError::Identity(e) => write!(f, "bad description: {e}"),
            DescriptionError::Shape(s) => write!(f, "bad description: {s}"),
            DescriptionError::BadHex => write!(f, "bad description: not a hex string"),
        }
    }
}

impl std::error::Error for DescriptionError {}

impl From<JsonError> for DescriptionError {
    fn from(e: JsonError) -> Self {
        DescriptionError::Json(e)
    }
}

impl From<IdentityError> for DescriptionError {
    fn from(e: IdentityError) -> Self {
        DescriptionError::Identity(e)
    }
}

/// Writes a value as a tagged JSON object.
pub fn value_to_json(value: &Value) -> Json {
    match value.tag() {
        ValueTag::Int => Json::Object(vec![(
            "i".to_string(),
            Json::Int(value.as_int().unwrap_or(0)),
        )]),
        ValueTag::Bool => Json::Object(vec![(
            "b".to_string(),
            Json::Bool(value.as_bool().unwrap_or(false)),
        )]),
        ValueTag::Bytes => Json::Object(vec![(
            "x".to_string(),
            Json::Str(hex_bytes(value.as_bytes().unwrap_or(&[]))),
        )]),
        ValueTag::Text => Json::Object(vec![(
            "t".to_string(),
            Json::Str(value.as_text().unwrap_or("").to_string()),
        )]),
        ValueTag::List => Json::Object(vec![(
            "l".to_string(),
            Json::Array(
                value
                    .as_list()
                    .unwrap_or(&[])
                    .iter()
                    .map(value_to_json)
                    .collect(),
            ),
        )]),
        ValueTag::Set => {
            // A set is written in the canonical order of its elements, so
            // the description is itself a fixed point.
            let mut elements: Vec<(Vec<u8>, &Value)> = value
                .as_set()
                .unwrap_or(&[])
                .iter()
                .map(|v| (encode_value(v), v))
                .collect();
            elements.sort_by(|a, b| a.0.cmp(&b.0));
            Json::Object(vec![(
                "e".to_string(),
                Json::Array(elements.iter().map(|(_, v)| value_to_json(v)).collect()),
            )])
        }
        ValueTag::Map => {
            let mut entries: Vec<(&String, &Value)> = value
                .as_map()
                .unwrap_or(&[])
                .iter()
                .map(|(k, v)| (k, v))
                .collect();
            entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            Json::Object(vec![(
                "m".to_string(),
                Json::Object(
                    entries
                        .iter()
                        .map(|(k, v)| ((*k).clone(), value_to_json(v)))
                        .collect(),
                ),
            )])
        }
    }
}

/// Reads a value from a tagged JSON object.
pub fn value_from_json(json: &Json) -> Result<Value, DescriptionError> {
    let entries = match json {
        Json::Object(entries) => entries,
        _ => return Err(DescriptionError::Shape("a value must be a tagged object")),
    };
    if entries.len() != 1 {
        return Err(DescriptionError::Shape(
            "a value object must carry exactly one tag",
        ));
    }
    let (tag, body) = &entries[0];
    match tag.as_str() {
        "i" => match body {
            Json::Int(v) => Ok(Value::int(*v)),
            _ => Err(DescriptionError::Shape(
                "the \"i\" tag must hold an integer",
            )),
        },
        "b" => match body {
            Json::Bool(v) => Ok(Value::bool(*v)),
            _ => Err(DescriptionError::Shape("the \"b\" tag must hold a boolean")),
        },
        "x" => match body {
            Json::Str(s) => Ok(Value::bytes(parse_hex(s)?)),
            _ => Err(DescriptionError::Shape(
                "the \"x\" tag must hold a hex string",
            )),
        },
        // DECLARED UNREACHABLE: the JSON reader refuses text outside
        // printable ASCII, so the constructor cannot refuse here. Named in
        // the vacuity audit.
        "t" => match body {
            Json::Str(s) => Ok(Value::text(s)?),
            _ => Err(DescriptionError::Shape("the \"t\" tag must hold a string")),
        },
        "l" => match body {
            Json::Array(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(value_from_json(item)?);
                }
                Ok(Value::list(values))
            }
            _ => Err(DescriptionError::Shape("the \"l\" tag must hold an array")),
        },
        "e" => match body {
            Json::Array(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(value_from_json(item)?);
                }
                Ok(Value::set(values))
            }
            _ => Err(DescriptionError::Shape("the \"e\" tag must hold an array")),
        },
        "m" => match body {
            Json::Object(entries) => {
                let mut values = Vec::with_capacity(entries.len());
                for (key, item) in entries {
                    values.push((key.clone(), value_from_json(item)?));
                }
                // DECLARED UNREACHABLE: the JSON reader refuses an object
                // that repeats a key, so the constructor cannot refuse
                // here. Named in the vacuity audit.
                Ok(Value::map(values)?)
            }
            _ => Err(DescriptionError::Shape("the \"m\" tag must hold an object")),
        },
        _ => Err(DescriptionError::Shape("unknown value tag")),
    }
}

/// Writes a field map as a JSON object, in canonical key order.
pub fn fields_to_json(fields: &FieldMap) -> Json {
    let mut entries: Vec<(&String, &Value)> = fields.iter().collect();
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Json::Object(
        entries
            .iter()
            .map(|(k, v)| ((*k).clone(), value_to_json(v)))
            .collect(),
    )
}

/// Reads a field map from a JSON object.
pub fn fields_from_json(json: &Json) -> Result<FieldMap, DescriptionError> {
    let entries = match json {
        Json::Object(entries) => entries,
        _ => return Err(DescriptionError::Shape("a field map must be an object")),
    };
    let mut fields = FieldMap::new();
    for (name, item) in entries {
        fields.insert(name, value_from_json(item)?)?;
    }
    Ok(fields)
}

/// Writes a state as a description object.
pub fn state_to_json(state: &SubjectState) -> Json {
    Json::Object(vec![
        ("subject".to_string(), Json::Str(hex_bytes(state.subject()))),
        ("identity".to_string(), fields_to_json(state.identity())),
    ])
}

/// Reads a state from a description object.
pub fn state_from_json(json: &Json) -> Result<SubjectState, DescriptionError> {
    let entries = match json {
        Json::Object(entries) => entries,
        _ => {
            return Err(DescriptionError::Shape(
                "a state description must be an object",
            ))
        }
    };
    let mut subject: Option<Vec<u8>> = None;
    let mut identity: Option<FieldMap> = None;
    for (name, item) in entries {
        match name.as_str() {
            "subject" => match item {
                Json::Str(s) => subject = Some(parse_hex(s)?),
                _ => return Err(DescriptionError::Shape("the subject must be a hex string")),
            },
            "identity" => identity = Some(fields_from_json(item)?),
            _ => {
                return Err(DescriptionError::Shape(
                    "unknown field in a state description",
                ))
            }
        }
    }
    let subject = subject.ok_or(DescriptionError::Shape(
        "a state description needs a subject",
    ))?;
    let identity = identity.ok_or(DescriptionError::Shape(
        "a state description needs an identity",
    ))?;
    let mut state = SubjectState::new(subject)?;
    for (name, value) in identity.iter() {
        state.identity_mut().insert(name, value.clone())?;
    }
    Ok(state)
}

/// Reads a hex string into bytes.
pub fn parse_hex(text: &str) -> Result<Vec<u8>, DescriptionError> {
    if text.len() % 2 != 0 {
        return Err(DescriptionError::BadHex);
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(text.len() / 2);
    for pair in bytes.chunks(2) {
        let hi = hex_digit(pair[0])?;
        let lo = hex_digit(pair[1])?;
        out.push(hi << 4 | lo);
    }
    Ok(out)
}

fn hex_digit(c: u8) -> Result<u8, DescriptionError> {
    match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        b'A'..=b'F' => Ok(c - b'A' + 10),
        _ => Err(DescriptionError::BadHex),
    }
}
