//! The subject state: an address, an identity, and a context.

use crate::encode::{canonical_bytes, state_hash};
use crate::error::IdentityError;
use crate::value::{is_printable_ascii, Value};
use honest_core::Digest;

/// A set of named values.
///
/// The order the entries were added in is kept, because it is part of the
/// caller's internal representation and must not leak into the identity. The
/// canonical encoding sorts them.
#[derive(Clone, Debug, Default)]
pub struct FieldMap {
    entries: Vec<(String, Value)>,
}

impl FieldMap {
    /// An empty field map.
    pub fn new() -> Self {
        FieldMap {
            entries: Vec::new(),
        }
    }

    /// Adds a named value.
    ///
    /// Refuses an empty name, a name outside printable ASCII, and a name
    /// that is already present.
    pub fn insert(&mut self, name: &str, value: Value) -> Result<(), IdentityError> {
        if name.is_empty() {
            return Err(IdentityError::EmptyName);
        }
        if !is_printable_ascii(name) {
            return Err(IdentityError::NonAsciiText);
        }
        if self.entries.iter().any(|(n, _)| n == name) {
            return Err(IdentityError::DuplicateField);
        }
        self.entries.push((name.to_string(), value));
        Ok(())
    }

    /// The value under a name, if there is one.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.entries.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// How many entries there are.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries, in the order they were added.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.entries.iter().map(|(n, v)| (n, v))
    }

    pub(crate) fn push(&mut self, name: String, value: Value) {
        self.entries.push((name, value));
    }
}

/// A subject's state.
///
/// A state has three parts:
///
/// - an **address**: the subject identifier, an opaque byte string. It is
///   compared exactly and never interpreted, so it can be a UUID, a public
///   key, or anything else the substrate agrees on;
/// - an **identity**: the named fields that make this subject this subject.
///   These are encoded and hashed;
/// - a **context**: the named fields that are *not* part of the identity.
///   They are neither encoded nor hashed, and their content is outside the
///   conformance contract entirely.
///
/// The split is deliberate. An identity that quietly absorbs a field the
/// caller thinks is decorative is an identity whose scope nobody can state.
#[derive(Clone, Debug)]
pub struct SubjectState {
    subject: Vec<u8>,
    identity: FieldMap,
    context: FieldMap,
}

impl SubjectState {
    /// A state with an address and nothing else.
    ///
    /// Refuses an empty address: a subject with no identifier has no
    /// address, and an unaddressable thing cannot be shown to be the same
    /// thing.
    pub fn new(subject: impl Into<Vec<u8>>) -> Result<Self, IdentityError> {
        let subject = subject.into();
        if subject.is_empty() {
            return Err(IdentityError::EmptySubject);
        }
        Ok(SubjectState {
            subject,
            identity: FieldMap::new(),
            context: FieldMap::new(),
        })
    }

    pub(crate) fn from_parts(subject: Vec<u8>, identity: FieldMap, context: FieldMap) -> Self {
        SubjectState {
            subject,
            identity,
            context,
        }
    }

    /// The subject identifier.
    pub fn subject(&self) -> &[u8] {
        &self.subject
    }

    /// The identity-bearing fields.
    pub fn identity(&self) -> &FieldMap {
        &self.identity
    }

    /// The identity-bearing fields, mutably.
    pub fn identity_mut(&mut self) -> &mut FieldMap {
        &mut self.identity
    }

    /// The fields outside the identity.
    pub fn context(&self) -> &FieldMap {
        &self.context
    }

    /// The fields outside the identity, mutably.
    pub fn context_mut(&mut self) -> &mut FieldMap {
        &mut self.context
    }

    /// The canonical identity bytes.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        canonical_bytes(self)
    }

    /// The state hash.
    pub fn state_hash(&self) -> Digest {
        state_hash(self)
    }

    /// Whether two states are the same subject.
    ///
    /// Same subject means the same identity bytes, which means the same hash.
    /// Context fields are not consulted: they are not part of the identity.
    pub fn is_same_subject(&self, other: &SubjectState) -> bool {
        self.canonical_bytes() == other.canonical_bytes()
    }
}

/// Two states are equal when they are the same subject.
///
/// Equality is identity equality: the canonical bytes must match. Context
/// fields are not part of the identity, so a difference in them does not make
/// two states different — which is exactly the point of scoping the
/// identity this narrowly.
impl PartialEq for SubjectState {
    fn eq(&self, other: &Self) -> bool {
        self.canonical_bytes() == other.canonical_bytes()
    }
}

impl Eq for SubjectState {}
