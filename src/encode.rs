//! The canonical encoding: one state, one byte string.
//!
//! The rules are in `docs/CONFORMANCE-CONTRACT.md`. This module is the
//! reference implementation of them; another language that reproduces these
//! bytes reproduces the identity.

use crate::state::SubjectState;
use crate::value::{Kind, Value};
use honest_core::{Digest, Sha256};

/// The bytes every canonical encoding starts with.
pub const MAGIC: &[u8; 5] = b"PCON1";

/// The encoding version this build writes and accepts.
pub const FORMAT_VERSION: u8 = 1;

/// The domain separator mixed into a state hash.
///
/// Domain separation keeps a state hash from ever being confused with
/// another hash over the same bytes.
pub const STATE_DOMAIN: &[u8] = b"polyglot-conformance/state/v1";

/// The domain separator mixed into a corpus root.
pub const CORPUS_DOMAIN: &[u8] = b"polyglot-conformance/corpus/v1";

/// Value tag: a 64-bit signed integer, little-endian.
pub const TAG_INT: u8 = 0x01;
/// Value tag: a boolean.
pub const TAG_BOOL: u8 = 0x02;
/// Value tag: an opaque byte string.
pub const TAG_BYTES: u8 = 0x03;
/// Value tag: printable-ASCII text.
pub const TAG_TEXT: u8 = 0x04;
/// Value tag: an ordered list.
pub const TAG_LIST: u8 = 0x05;
/// Value tag: an unordered set.
pub const TAG_SET: u8 = 0x06;
/// Value tag: a keyed map.
pub const TAG_MAP: u8 = 0x07;

/// Writes the canonical identity bytes of a state.
///
/// The bytes are: the magic, the version, the subject identifier, the number
/// of identity fields, then each field — name then value — with the fields in
/// ascending order of their name bytes. Context fields are not written at
/// all: they are outside the identity by definition.
pub fn canonical_bytes(state: &SubjectState) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(FORMAT_VERSION);
    put_bytes(&mut out, state.subject());
    let mut fields: Vec<(&String, &Value)> = state.identity().iter().collect();
    fields.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    put_len(&mut out, fields.len());
    for (name, value) in fields {
        put_bytes(&mut out, name.as_bytes());
        encode_value_into(value, &mut out);
    }
    out
}

/// Writes the canonical bytes of a single value.
///
/// A value's encoding does not depend on where it sits, so the same bytes
/// appear whether the value is a whole state or one field of one.
pub fn encode_value(value: &Value) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    encode_value_into(value, &mut out);
    out
}

/// The state hash of a state: SHA-256 over the domain separator and the
/// canonical bytes.
pub fn state_hash(state: &SubjectState) -> Digest {
    state_hash_of_bytes(&canonical_bytes(state))
}

/// The state hash of a canonical byte string.
pub fn state_hash_of_bytes(canonical: &[u8]) -> Digest {
    Sha256::digest_parts(&[STATE_DOMAIN, canonical])
}

/// Lower-case hex of a digest.
pub fn hex(digest: &Digest) -> String {
    let raw = honest_core::sha256::hex(digest);
    match core::str::from_utf8(&raw) {
        Ok(s) => s.to_string(),
        // DECLARED UNREACHABLE: honest-core's hex is lower-case ASCII by
        // construction, so this arm cannot fire. It is written rather than
        // unwrapped so that no `unsafe` and no panic path is needed. Named
        // in the vacuity audit.
        Err(_) => String::new(),
    }
}

/// Lower-case hex of a byte string.
pub fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
    out
}

fn put_len(out: &mut Vec<u8>, n: usize) {
    out.extend_from_slice(&(n as u64).to_le_bytes());
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put_len(out, bytes.len());
    out.extend_from_slice(bytes);
}

fn encode_value_into(value: &Value, out: &mut Vec<u8>) {
    match value.kind() {
        Kind::Int(v) => {
            out.push(TAG_INT);
            out.extend_from_slice(&v.to_le_bytes());
        }
        Kind::Bool(v) => {
            out.push(TAG_BOOL);
            out.push(u8::from(*v));
        }
        Kind::Bytes(v) => {
            out.push(TAG_BYTES);
            put_bytes(out, v);
        }
        Kind::Text(v) => {
            out.push(TAG_TEXT);
            put_bytes(out, v.as_bytes());
        }
        Kind::List(items) => {
            out.push(TAG_LIST);
            put_len(out, items.len());
            for item in items {
                encode_value_into(item, out);
            }
        }
        Kind::Set(items) => {
            // A set is written in the order of its own encoded elements, and
            // a repeated element is written once.
            let mut encoded: Vec<Vec<u8>> = items.iter().map(encode_value).collect();
            encoded.sort();
            encoded.dedup();
            out.push(TAG_SET);
            put_len(out, encoded.len());
            for e in encoded {
                out.extend_from_slice(&e);
            }
        }
        Kind::Map(entries) => {
            // A map is written in the order of its keys.
            let mut sorted: Vec<(&String, &Value)> = entries.iter().map(|(k, v)| (k, v)).collect();
            sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            out.push(TAG_MAP);
            put_len(out, sorted.len());
            for (key, value) in sorted {
                put_bytes(out, key.as_bytes());
                encode_value_into(value, out);
            }
        }
    }
}
