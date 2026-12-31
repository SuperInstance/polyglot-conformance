//! Shared helpers for the test suite.

#![allow(dead_code)]

use polyglot_conformance::{IdentityError, SubjectState, Value, ValueTag};

/// One possible mutation of a value.
#[derive(Clone, Debug)]
pub enum Mutant {
    /// A mutated value that the identity path accepts.
    Replaced(Value),
    /// A mutation the identity path refuses. Refusal is detection too: the
    /// mutation cannot be written down at all.
    Refused(IdentityError),
}

/// Every single-bit mutation of every leaf of a value.
///
/// A leaf is an integer, a boolean, a byte string or a text. Each bit of
/// each leaf is flipped in turn, and the mutated value is rebuilt back into
/// the tree it came from, so the mutant is always a whole value of the same
/// shape.
pub fn leaf_mutants(value: &Value) -> Vec<(String, Mutant)> {
    let mut out = Vec::new();
    collect(value, &mut out);
    out
}

fn collect(value: &Value, out: &mut Vec<(String, Mutant)>) {
    match value.tag() {
        ValueTag::Int => {
            let v = value.as_int().expect("tag says integer");
            for bit in 0..64 {
                out.push((
                    format!("int.bit{bit}"),
                    Mutant::Replaced(Value::int(v ^ (1i64 << bit))),
                ));
            }
        }
        ValueTag::Bool => {
            let v = value.as_bool().expect("tag says boolean");
            out.push(("bool.flip".to_string(), Mutant::Replaced(Value::bool(!v))));
        }
        ValueTag::Bytes => {
            let bytes = value.as_bytes().expect("tag says bytes").to_vec();
            for i in 0..bytes.len() {
                for bit in 0..8 {
                    let mut mutated = bytes.clone();
                    mutated[i] ^= 1u8 << bit;
                    out.push((
                        format!("bytes[{i}].bit{bit}"),
                        Mutant::Replaced(Value::bytes(mutated)),
                    ));
                }
            }
        }
        ValueTag::Text => {
            let raw = value.as_text().expect("tag says text").as_bytes().to_vec();
            for i in 0..raw.len() {
                for bit in 0..8 {
                    let mut mutated = raw.clone();
                    mutated[i] ^= 1u8 << bit;
                    let label = format!("text[{i}].bit{bit}");
                    let mutant = match std::str::from_utf8(&mutated) {
                        Ok(text) => match Value::text(text) {
                            Ok(v) => Mutant::Replaced(v),
                            Err(e) => Mutant::Refused(e),
                        },
                        Err(_) => Mutant::Refused(IdentityError::NonAsciiText),
                    };
                    out.push((label, mutant));
                }
            }
        }
        ValueTag::List => {
            let items = value.as_list().expect("tag says list").to_vec();
            for i in 0..items.len() {
                let mut sub = Vec::new();
                collect(&items[i], &mut sub);
                for (label, mutant) in sub {
                    match mutant {
                        Mutant::Replaced(v) => {
                            let mut rebuilt = items.clone();
                            rebuilt[i] = v;
                            out.push((
                                format!("list[{i}].{label}"),
                                Mutant::Replaced(Value::list(rebuilt)),
                            ));
                        }
                        Mutant::Refused(e) => {
                            out.push((format!("list[{i}].{label}"), Mutant::Refused(e)));
                        }
                    }
                }
            }
        }
        ValueTag::Set => {
            let items = value.as_set().expect("tag says set").to_vec();
            for i in 0..items.len() {
                let mut sub = Vec::new();
                collect(&items[i], &mut sub);
                for (label, mutant) in sub {
                    match mutant {
                        Mutant::Replaced(v) => {
                            let mut rebuilt = items.clone();
                            rebuilt[i] = v;
                            out.push((
                                format!("set[{i}].{label}"),
                                Mutant::Replaced(Value::set(rebuilt)),
                            ));
                        }
                        Mutant::Refused(e) => {
                            out.push((format!("set[{i}].{label}"), Mutant::Refused(e)));
                        }
                    }
                }
            }
        }
        ValueTag::Map => {
            let entries = value.as_map().expect("tag says map").to_vec();
            for i in 0..entries.len() {
                let mut sub = Vec::new();
                collect(&entries[i].1, &mut sub);
                for (label, mutant) in sub {
                    match mutant {
                        Mutant::Replaced(v) => {
                            let mut rebuilt = entries.clone();
                            rebuilt[i].1 = v;
                            out.push((
                                format!("map.{}.{label}", entries[i].0),
                                Mutant::Replaced(
                                    Value::map(rebuilt).expect("keys are still distinct"),
                                ),
                            ));
                        }
                        Mutant::Refused(e) => {
                            out.push((format!("map.{}.{label}", entries[i].0), Mutant::Refused(e)));
                        }
                    }
                }
            }
        }
    }
}

/// A copy of a state with one identity field replaced.
pub fn with_field(base: &SubjectState, target: &str, value: Value) -> SubjectState {
    let mut state = SubjectState::new(base.subject().to_vec()).expect("subject is not empty");
    for (name, existing) in base.identity().iter() {
        let chosen = if name == target {
            value.clone()
        } else {
            existing.clone()
        };
        state
            .identity_mut()
            .insert(name.as_str(), chosen)
            .expect("field is new");
    }
    state
}

/// Frames a state by hand, without sorting anything.
///
/// The decoder tests need byte strings the encoder would never write — a
/// field order that is not ascending, a set whose elements are not ascending.
/// This writes the same frame the encoder writes, but leaves the order alone.
pub fn raw_frame(subject: &[u8], fields: &[(&str, Value)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"PCON1");
    out.push(1);
    out.extend_from_slice(&(subject.len() as u64).to_le_bytes());
    out.extend_from_slice(subject);
    out.extend_from_slice(&(fields.len() as u64).to_le_bytes());
    for (name, value) in fields {
        out.extend_from_slice(&(name.len() as u64).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&polyglot_conformance::encode::encode_value(value));
    }
    out
}

/// Lower-case hex of a byte string.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 15) as usize] as char);
    }
    out
}
