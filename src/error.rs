//! The two ways this crate says no.

use core::fmt;

/// Why a value or a state was refused before it could enter an identity.
///
/// Every variant here names a failure that can actually be constructed by a
/// caller; none of them are decorative.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IdentityError {
    /// A floating-point value was offered to the identity path.
    ///
    /// The identity path is integer-only. A float is refused, never rounded,
    /// never quantized, never quietly reinterpreted.
    FloatNotPermitted,

    /// A number literal was not in the canonical integer form.
    ///
    /// Canonical means: optional leading `-`, then decimal digits, with no
    /// leading zeros, no `+`, no `-0`, no `.` and no exponent. `007`,
    /// `+5` and `-0` are all refused: two implementations that disagree
    /// about what `007` means would disagree about identity.
    NonCanonicalInteger,

    /// An integer did not fit the 64-bit identity width.
    ///
    /// The identity width is 64 bits because every substrate this contract
    /// targets can hold a 64-bit integer exactly. A wider value is refused
    /// rather than truncated.
    IntegerOutOfRange,

    /// A byte outside printable ASCII appeared where text was expected.
    ///
    /// Printable ASCII is `0x20` through `0x7E`. Text outside that range
    /// would need a Unicode normalisation rule to be compared across
    /// languages, and no such rule is implemented here.
    NonAsciiText,

    /// A field name or a map key was empty.
    EmptyName,

    /// The subject identifier was empty.
    ///
    /// A subject with no identifier has no address, and an unaddressable
    /// thing cannot be shown to be the same thing.
    EmptySubject,

    /// The same field name appeared twice in one field map.
    DuplicateField,

    /// The same map key appeared twice in one map.
    DuplicateKey,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            IdentityError::FloatNotPermitted => {
                "a floating-point value cannot enter the identity path"
            }
            IdentityError::NonCanonicalInteger => "number literal is not a canonical integer",
            IdentityError::IntegerOutOfRange => "integer does not fit the 64-bit identity width",
            IdentityError::NonAsciiText => "text must be printable ASCII",
            IdentityError::EmptyName => "a field name or map key cannot be empty",
            IdentityError::EmptySubject => "a subject identifier cannot be empty",
            IdentityError::DuplicateField => "the same field name appeared twice",
            IdentityError::DuplicateKey => "the same map key appeared twice",
        };
        f.write_str(s)
    }
}

impl std::error::Error for IdentityError {}

/// Why a byte string was refused as a canonical encoding.
///
/// The decoder is strict on purpose. It accepts exactly the bytes the encoder
/// would have written, so a state has one legal byte string and two states
/// can never differ in meaning while sharing bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// The bytes did not begin with the format magic.
    BadMagic,
    /// The bytes carried a format version this build does not implement.
    UnsupportedVersion,
    /// The bytes ended in the middle of a field.
    Truncated,
    /// Bytes remained after the last field.
    TrailingBytes,
    /// A value tag was not one this build implements.
    BadTag(u8),
    /// A length prefix did not fit inside the remaining bytes.
    LengthOverflow,
    /// A field name or map key was empty.
    EmptyName,
    /// The subject identifier was empty.
    EmptySubject,
    /// Text held a byte outside printable ASCII.
    NonAsciiText,
    /// Field names were not in strictly ascending order, or one repeated.
    UnorderedNames,
    /// The elements of a set were not in strictly ascending order, or one
    /// repeated.
    UnorderedSetElements,
    /// The keys of a map were not in strictly ascending order, or one
    /// repeated.
    UnorderedMapKeys,
    /// The byte string is longer than the documented maximum state size.
    ///
    /// wasm32 addresses at most 4 GiB and holds lengths in a 32-bit
    /// `usize`. The contract sets a smaller ceiling so every target
    /// substrate can hold the bytes: see [`crate::decode::MAX_STATE_BYTES`].
    StateTooLarge,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            DecodeError::BadMagic => "not a canonical encoding: wrong magic",
            DecodeError::UnsupportedVersion => "not a canonical encoding: unsupported version",
            DecodeError::Truncated => "not a canonical encoding: the bytes ended early",
            DecodeError::TrailingBytes => "not a canonical encoding: bytes after the last field",
            DecodeError::BadTag(t) => {
                return write!(f, "not a canonical encoding: unknown value tag {t:#04x}")
            }
            DecodeError::LengthOverflow => "not a canonical encoding: a length did not fit",
            DecodeError::EmptyName => "not a canonical encoding: an empty field name or key",
            DecodeError::EmptySubject => "not a canonical encoding: an empty subject",
            DecodeError::NonAsciiText => "not a canonical encoding: text outside printable ASCII",
            DecodeError::UnorderedNames => {
                "not a canonical encoding: field names are not ascending"
            }
            DecodeError::UnorderedSetElements => {
                "not a canonical encoding: set elements are not ascending"
            }
            DecodeError::UnorderedMapKeys => "not a canonical encoding: map keys are not ascending",
            DecodeError::StateTooLarge => {
                "not a canonical encoding: the state exceeds the maximum size"
            }
        };
        f.write_str(s)
    }
}

impl std::error::Error for DecodeError {}
