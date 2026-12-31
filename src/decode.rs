//! The strict reader: only canonical bytes are accepted.

use crate::encode::{
    FORMAT_VERSION, MAGIC, TAG_BOOL, TAG_BYTES, TAG_INT, TAG_LIST, TAG_MAP, TAG_SET, TAG_TEXT,
};
use crate::error::DecodeError;
use crate::state::{FieldMap, SubjectState};
use crate::value::{is_printable_ascii_bytes, Value};

/// Largest canonical encoding a conforming reader must accept.
///
/// WebAssembly 32-bit addresses at most 4 GiB, and its `usize` is 32 bits,
/// so a length at or above 4 GiB cannot be held. The ceiling below is
/// 16 MiB: far under that capacity, large enough for every corpus vector,
/// and small enough that a reader on every target substrate can refuse an
/// oversized state before allocating it. A byte string longer than this is
/// refused with [`DecodeError::StateTooLarge`].
pub const MAX_STATE_BYTES: usize = 16 * 1024 * 1024;

/// Reads a canonical encoding back into a state.
///
/// The reader is strict: it refuses any byte string the encoder would not
/// have written. Field names must ascend, set elements must ascend, map keys
/// must ascend, lengths must fit, text must be printable ASCII, and no bytes
/// may remain after the last field. A state therefore has exactly one legal
/// byte string, and two states that mean different things cannot share bytes.
///
/// The returned state carries an empty context: context fields are never
/// written down, so there is nothing to read back.
pub fn decode_state(bytes: &[u8]) -> Result<SubjectState, DecodeError> {
    if bytes.len() > MAX_STATE_BYTES {
        return Err(DecodeError::StateTooLarge);
    }
    let mut pos = 0usize;
    if bytes.len() < MAGIC.len() + 1 {
        return Err(DecodeError::Truncated);
    }
    if &bytes[..MAGIC.len()] != MAGIC.as_slice() {
        return Err(DecodeError::BadMagic);
    }
    pos += MAGIC.len();
    let version = bytes[pos];
    pos += 1;
    if version != FORMAT_VERSION {
        return Err(DecodeError::UnsupportedVersion);
    }
    let subject = read_bytes(bytes, &mut pos)?;
    if subject.is_empty() {
        return Err(DecodeError::EmptySubject);
    }
    let count = read_len(bytes, &mut pos)? as usize;
    // Every field needs at least a name length, a name byte and a value tag.
    if count > (bytes.len() - pos) / 9 + 1 {
        return Err(DecodeError::LengthOverflow);
    }
    let mut identity = FieldMap::new();
    let mut previous_name: Option<Vec<u8>> = None;
    for _ in 0..count {
        let name = read_bytes(bytes, &mut pos)?.to_vec();
        if name.is_empty() {
            return Err(DecodeError::EmptyName);
        }
        if !is_printable_ascii_bytes(&name) {
            return Err(DecodeError::NonAsciiText);
        }
        if let Some(previous) = &previous_name {
            if previous.as_slice() >= name.as_slice() {
                return Err(DecodeError::UnorderedNames);
            }
        }
        previous_name = Some(name.clone());
        let value = decode_value(bytes, &mut pos)?;
        let name = match String::from_utf8(name) {
            Ok(s) => s,
            Err(_) => return Err(DecodeError::NonAsciiText),
        };
        identity.push(name, value);
    }
    if pos != bytes.len() {
        return Err(DecodeError::TrailingBytes);
    }
    Ok(SubjectState::from_parts(
        subject.to_vec(),
        identity,
        FieldMap::new(),
    ))
}

fn read_len(bytes: &[u8], pos: &mut usize) -> Result<u64, DecodeError> {
    if bytes.len() - *pos < 8 {
        return Err(DecodeError::Truncated);
    }
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&bytes[*pos..*pos + 8]);
    *pos += 8;
    Ok(u64::from_le_bytes(buf))
}

fn read_bytes<'a>(bytes: &'a [u8], pos: &mut usize) -> Result<&'a [u8], DecodeError> {
    let len = read_len(bytes, pos)?;
    let len = usize::try_from(len).map_err(|_| DecodeError::LengthOverflow)?;
    if bytes.len() - *pos < len {
        return Err(DecodeError::LengthOverflow);
    }
    let out = &bytes[*pos..*pos + len];
    *pos += len;
    Ok(out)
}

fn decode_value(bytes: &[u8], pos: &mut usize) -> Result<Value, DecodeError> {
    if bytes.len() - *pos < 1 {
        return Err(DecodeError::Truncated);
    }
    let tag = bytes[*pos];
    *pos += 1;
    match tag {
        TAG_INT => {
            if bytes.len() - *pos < 8 {
                return Err(DecodeError::Truncated);
            }
            let mut buf = [0u8; 8];
            buf.copy_from_slice(&bytes[*pos..*pos + 8]);
            *pos += 8;
            Ok(Value::int(i64::from_le_bytes(buf)))
        }
        TAG_BOOL => {
            if bytes.len() - *pos < 1 {
                return Err(DecodeError::Truncated);
            }
            let raw = bytes[*pos];
            *pos += 1;
            match raw {
                0 => Ok(Value::bool(false)),
                1 => Ok(Value::bool(true)),
                _ => Err(DecodeError::BadTag(TAG_BOOL)),
            }
        }
        TAG_BYTES => {
            let raw = read_bytes(bytes, pos)?;
            Ok(Value::bytes(raw.to_vec()))
        }
        TAG_TEXT => {
            let raw = read_bytes(bytes, pos)?;
            if !is_printable_ascii_bytes(raw) {
                return Err(DecodeError::NonAsciiText);
            }
            let text = match core::str::from_utf8(raw) {
                Ok(s) => s,
                Err(_) => return Err(DecodeError::NonAsciiText),
            };
            // DECLARED UNREACHABLE: the byte range was checked above, so
            // the constructor cannot refuse. The arm is kept rather than
            // unwrapped, and is named in the vacuity audit.
            match Value::text(text) {
                Ok(v) => Ok(v),
                Err(_) => Err(DecodeError::NonAsciiText),
            }
        }
        TAG_LIST => {
            let count = read_len(bytes, pos)? as usize;
            if count > bytes.len() - *pos {
                return Err(DecodeError::LengthOverflow);
            }
            let mut items = Vec::with_capacity(count.min(1024));
            for _ in 0..count {
                items.push(decode_value(bytes, pos)?);
            }
            Ok(Value::list(items))
        }
        TAG_SET => {
            let count = read_len(bytes, pos)? as usize;
            if count > bytes.len() - *pos {
                return Err(DecodeError::LengthOverflow);
            }
            let mut items = Vec::with_capacity(count.min(1024));
            let mut previous: Option<Vec<u8>> = None;
            for _ in 0..count {
                let start = *pos;
                let value = decode_value(bytes, pos)?;
                let encoded = bytes[start..*pos].to_vec();
                if let Some(previous) = &previous {
                    if previous.as_slice() >= encoded.as_slice() {
                        return Err(DecodeError::UnorderedSetElements);
                    }
                }
                previous = Some(encoded);
                items.push(value);
            }
            Ok(Value::set(items))
        }
        TAG_MAP => {
            let count = read_len(bytes, pos)? as usize;
            if count > bytes.len() - *pos {
                return Err(DecodeError::LengthOverflow);
            }
            let mut entries: Vec<(String, Value)> = Vec::with_capacity(count.min(1024));
            let mut previous: Option<Vec<u8>> = None;
            for _ in 0..count {
                let key = read_bytes(bytes, pos)?.to_vec();
                if key.is_empty() {
                    return Err(DecodeError::EmptyName);
                }
                if !is_printable_ascii_bytes(&key) {
                    return Err(DecodeError::NonAsciiText);
                }
                if let Some(previous) = &previous {
                    if previous.as_slice() >= key.as_slice() {
                        return Err(DecodeError::UnorderedMapKeys);
                    }
                }
                previous = Some(key.clone());
                let value = decode_value(bytes, pos)?;
                let name = match String::from_utf8(key) {
                    Ok(s) => s,
                    Err(_) => return Err(DecodeError::NonAsciiText),
                };
                entries.push((name, value));
            }
            // DECLARED UNREACHABLE: the keys were checked above for
            // emptiness, for printable ASCII and for strict ascent, so
            // none of these refusals can fire. The arms are kept rather
            // than unwrapped, and are named in the vacuity audit.
            match Value::map(entries) {
                Ok(v) => Ok(v),
                Err(crate::error::IdentityError::DuplicateKey) => {
                    Err(DecodeError::UnorderedMapKeys)
                }
                Err(crate::error::IdentityError::EmptyName) => Err(DecodeError::EmptyName),
                Err(_) => Err(DecodeError::NonAsciiText),
            }
        }
        other => Err(DecodeError::BadTag(other)),
    }
}
