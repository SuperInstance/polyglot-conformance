//! The conformance corpus: the golden vectors another language must match.
//!
//! The corpus is the contract in machine-readable form. Every vector carries
//! the state it describes and the bytes and hash that state must produce. An
//! implementation in any language that reproduces every vector byte-for-byte
//! has an identity that means the same thing as this crate's.
//!
//! The corpus is emitted, not hand-written: [`emit_corpus_json`] produces
//! the file text, and the file shipped in the crate is checked against it.

use crate::decode::decode_state;
use crate::description::{fields_from_json, fields_to_json, parse_hex, DescriptionError};
use crate::encode::{canonical_bytes, hex, hex_bytes, state_hash, CORPUS_DOMAIN};
use crate::error::{DecodeError, IdentityError};
use crate::json::{self, Json, JsonError};
use crate::state::SubjectState;
use crate::value::Value;
use core::fmt;
use honest_core::{Digest, Sha256};
use std::sync::OnceLock;

/// The corpus file shipped inside this crate.
pub const CORPUS_FILE: &str = include_str!("../corpus/polyglot-conformance-v1.json");

/// The corpus format tag.
pub const CORPUS_FORMAT: &str = "polyglot-conformance/corpus/v1";

/// One golden vector: a state and the bytes and hash it must produce.
#[derive(Clone, Debug)]
pub struct CorpusVector {
    id: String,
    state: SubjectState,
}

impl CorpusVector {
    /// A vector with a name and a state.
    pub fn new(id: &str, state: SubjectState) -> Self {
        CorpusVector {
            id: id.to_string(),
            state,
        }
    }

    /// The vector's name.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The state the vector describes.
    pub fn state(&self) -> &SubjectState {
        &self.state
    }

    /// The canonical identity bytes.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        canonical_bytes(&self.state)
    }

    /// The canonical identity bytes as lower-case hex.
    pub fn canonical_hex(&self) -> String {
        hex_bytes(&self.canonical_bytes())
    }

    /// The state hash.
    pub fn state_hash(&self) -> Digest {
        state_hash(&self.state)
    }

    /// The state hash as lower-case hex.
    pub fn state_hash_hex(&self) -> String {
        hex(&self.state_hash())
    }
}

/// The conformance corpus.
///
/// The vectors are built once and never change between runs: the corpus is
/// a contract, and a contract that moved would be no contract at all.
pub fn corpus() -> &'static [CorpusVector] {
    static CORPUS: OnceLock<Vec<CorpusVector>> = OnceLock::new();
    CORPUS.get_or_init(build_corpus).as_slice()
}

/// One refusal vector: a non-canonical input a conforming reader must refuse.
#[derive(Clone, Debug)]
pub struct RefusalVector {
    id: String,
    reader: String,
    input: String,
    fault: String,
}

impl RefusalVector {
    /// The vector's name.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Which reader must refuse the input: `canonical` or `json`.
    pub fn reader(&self) -> &str {
        &self.reader
    }

    /// The input. Canonical inputs are lower-case hex; JSON inputs are text.
    pub fn input(&self) -> &str {
        &self.input
    }

    /// The fault name the reader must produce.
    pub fn fault(&self) -> &str {
        &self.fault
    }
}

/// The refusal corpus: non-canonical inputs and the fault each one must raise.
///
/// The shipped corpus used to carry only accepting vectors, so a reader that
/// normalised non-canonical bytes could still reproduce every hash. These
/// vectors are the strictness half of the contract.
pub fn refusal_corpus() -> &'static [RefusalVector] {
    static REFUSALS: OnceLock<Vec<RefusalVector>> = OnceLock::new();
    REFUSALS.get_or_init(build_refusals).as_slice()
}

/// The corpus root: one digest over every accepting vector and every refusal
/// vector, in order.
///
/// A leg that has the right corpus can prove it with a single comparison,
/// without having to trust that it received every vector intact.
pub fn corpus_root() -> Digest {
    root_digest(corpus(), refusal_corpus())
}

fn root_digest(vectors: &[CorpusVector], refusals: &[RefusalVector]) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(CORPUS_DOMAIN);
    for vector in vectors {
        let canonical = vector.canonical_bytes();
        hasher.update(&(vector.id().len() as u64).to_le_bytes());
        hasher.update(vector.id().as_bytes());
        hasher.update(&(canonical.len() as u64).to_le_bytes());
        hasher.update(&canonical);
        hasher.update(&vector.state_hash());
    }
    for refusal in refusals {
        let input = refusal_input_bytes(refusal);
        hasher.update(&(refusal.id.len() as u64).to_le_bytes());
        hasher.update(refusal.id.as_bytes());
        hasher.update(&(refusal.reader.len() as u64).to_le_bytes());
        hasher.update(refusal.reader.as_bytes());
        hasher.update(&(input.len() as u64).to_le_bytes());
        hasher.update(&input);
        hasher.update(&(refusal.fault.len() as u64).to_le_bytes());
        hasher.update(refusal.fault.as_bytes());
    }
    hasher.finalize()
}

fn refusal_input_bytes(refusal: &RefusalVector) -> Vec<u8> {
    if refusal.reader == "canonical" {
        parse_hex(&refusal.input).unwrap_or_default()
    } else {
        refusal.input.as_bytes().to_vec()
    }
}

/// The corpus root as lower-case hex.
pub fn corpus_root_hex() -> String {
    hex(&corpus_root())
}

/// Emits the corpus as JSON text.
///
/// The same corpus always produces the same text: nothing here depends on
/// the order a hash table happened to iterate.
pub fn emit_corpus_json() -> String {
    let vectors: Vec<Json> = corpus().iter().map(vector_to_json).collect();
    let refusals: Vec<Json> = refusal_corpus().iter().map(refusal_to_json).collect();
    let document = Json::Object(vec![
        ("format".to_string(), Json::Str(CORPUS_FORMAT.to_string())),
        ("root".to_string(), Json::Str(corpus_root_hex())),
        ("vectors".to_string(), Json::Array(vectors)),
        ("refusals".to_string(), Json::Array(refusals)),
    ]);
    let mut text = json::render(&document);
    text.push('\n');
    text
}

/// Why a corpus document was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CorpusError {
    /// The document was not valid JSON in the supported subset.
    Json(JsonError),
    /// The document did not have the shape a corpus has.
    Shape(&'static str),
    /// The format tag was not the one this build implements.
    WrongFormat(String),
    /// The root in the document did not match the vectors it carried.
    RootMismatch {
        /// The root the document stated.
        stated: String,
        /// The root the vectors actually have.
        computed: String,
    },
    /// A vector's stated bytes or hash did not match its state.
    VectorMismatch {
        /// The vector's name.
        id: String,
    },
    /// A part of a vector was refused by the identity path.
    Identity(IdentityError),
    /// A part of a vector was not a shape the contract allows.
    Description(DescriptionError),
    /// A refusal vector was accepted, or was refused with a different fault.
    RefusalMismatch {
        /// The refusal vector's name.
        id: String,
        /// The fault the corpus stated.
        stated: String,
        /// The fault the reader actually produced, or `accepted`.
        observed: String,
    },
}

impl fmt::Display for CorpusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CorpusError::Json(e) => write!(f, "bad corpus: {e}"),
            CorpusError::Shape(s) => write!(f, "bad corpus: {s}"),
            CorpusError::WrongFormat(s) => write!(f, "bad corpus: unknown format {s}"),
            CorpusError::RootMismatch { stated, computed } => write!(
                f,
                "bad corpus: stated root {stated} does not match the vectors' root {computed}"
            ),
            CorpusError::VectorMismatch { id } => {
                write!(f, "bad corpus: vector {id} does not match its state")
            }
            CorpusError::Identity(e) => write!(f, "bad corpus: {e}"),
            CorpusError::Description(e) => write!(f, "bad corpus: {e}"),
            CorpusError::RefusalMismatch {
                id,
                stated,
                observed,
            } => write!(
                f,
                "bad corpus: refusal {id} stated {stated} and the reader produced {observed}"
            ),
        }
    }
}

impl std::error::Error for CorpusError {}

impl From<JsonError> for CorpusError {
    fn from(e: JsonError) -> Self {
        CorpusError::Json(e)
    }
}

impl From<IdentityError> for CorpusError {
    fn from(e: IdentityError) -> Self {
        CorpusError::Identity(e)
    }
}

impl From<DescriptionError> for CorpusError {
    fn from(e: DescriptionError) -> Self {
        CorpusError::Description(e)
    }
}

/// Reads a corpus document back into vectors.
///
/// Every vector is checked against its own state: the stated bytes and hash
/// must be the ones the state produces, and the stated root must be the root
/// the vectors have. A corpus that does not agree with itself is refused.
pub fn parse_corpus_json(text: &str) -> Result<Vec<CorpusVector>, CorpusError> {
    let document = json::parse(text)?;
    let entries = match &document {
        Json::Object(entries) => entries,
        _ => return Err(CorpusError::Shape("a corpus must be an object")),
    };
    let mut format = None;
    let mut stated_root = None;
    let mut raw_vectors = None;
    let mut raw_refusals = None;
    for (name, item) in entries {
        match name.as_str() {
            "format" => match item {
                Json::Str(s) => format = Some(s.clone()),
                _ => return Err(CorpusError::Shape("the format must be a string")),
            },
            "root" => match item {
                Json::Str(s) => stated_root = Some(s.clone()),
                _ => return Err(CorpusError::Shape("the root must be a string")),
            },
            "vectors" => match item {
                Json::Array(items) => raw_vectors = Some(items.clone()),
                _ => return Err(CorpusError::Shape("the vectors must be an array")),
            },
            "refusals" => match item {
                Json::Array(items) => raw_refusals = Some(items.clone()),
                _ => return Err(CorpusError::Shape("the refusals must be an array")),
            },
            _ => return Err(CorpusError::Shape("unknown field in a corpus")),
        }
    }
    let format = format.ok_or(CorpusError::Shape("a corpus needs a format"))?;
    if format != CORPUS_FORMAT {
        return Err(CorpusError::WrongFormat(format));
    }
    let stated_root = stated_root.ok_or(CorpusError::Shape("a corpus needs a root"))?;
    let raw_vectors = raw_vectors.ok_or(CorpusError::Shape("a corpus needs vectors"))?;
    let raw_refusals = raw_refusals.ok_or(CorpusError::Shape("a corpus needs refusals"))?;

    let mut vectors: Vec<CorpusVector> = Vec::with_capacity(raw_vectors.len());
    for raw in &raw_vectors {
        vectors.push(parse_vector(raw)?);
    }
    let mut refusals: Vec<RefusalVector> = Vec::with_capacity(raw_refusals.len());
    for raw in &raw_refusals {
        let refusal = parse_refusal(raw)?;
        let observed = observe_refusal(&refusal);
        if observed != refusal.fault {
            return Err(CorpusError::RefusalMismatch {
                id: refusal.id,
                stated: refusal.fault,
                observed,
            });
        }
        refusals.push(refusal);
    }
    let computed = hex(&root_digest(&vectors, &refusals));
    if computed != stated_root {
        return Err(CorpusError::RootMismatch {
            stated: stated_root,
            computed,
        });
    }
    Ok(vectors)
}

fn parse_vector(raw: &Json) -> Result<CorpusVector, CorpusError> {
    let entries = match raw {
        Json::Object(entries) => entries,
        _ => return Err(CorpusError::Shape("a vector must be an object")),
    };
    let mut id = None;
    let mut subject = None;
    let mut identity = None;
    let mut stated_canonical = None;
    let mut stated_hash = None;
    for (name, item) in entries {
        match name.as_str() {
            "id" => match item {
                Json::Str(s) => id = Some(s.clone()),
                _ => return Err(CorpusError::Shape("a vector id must be a string")),
            },
            "subject" => match item {
                Json::Str(s) => subject = Some(parse_hex(s)?),
                _ => return Err(CorpusError::Shape("a vector subject must be a hex string")),
            },
            "identity" => identity = Some(fields_from_json(item)?),
            "canonical" => match item {
                Json::Str(s) => stated_canonical = Some(s.clone()),
                _ => {
                    return Err(CorpusError::Shape(
                        "a vector canonical must be a hex string",
                    ))
                }
            },
            "state_hash" => match item {
                Json::Str(s) => stated_hash = Some(s.clone()),
                _ => {
                    return Err(CorpusError::Shape(
                        "a vector state hash must be a hex string",
                    ))
                }
            },
            _ => return Err(CorpusError::Shape("unknown field in a vector")),
        }
    }
    let id = id.ok_or(CorpusError::Shape("a vector needs an id"))?;
    let subject = subject.ok_or(CorpusError::Shape("a vector needs a subject"))?;
    let identity = identity.ok_or(CorpusError::Shape("a vector needs an identity"))?;
    let stated_canonical =
        stated_canonical.ok_or(CorpusError::Shape("a vector needs canonical bytes"))?;
    let stated_hash = stated_hash.ok_or(CorpusError::Shape("a vector needs a state hash"))?;

    let mut state = SubjectState::new(subject)?;
    for (name, value) in identity.iter() {
        state.identity_mut().insert(name, value.clone())?;
    }
    let vector = CorpusVector::new(&id, state);
    if vector.canonical_hex() != stated_canonical || vector.state_hash_hex() != stated_hash {
        return Err(CorpusError::VectorMismatch { id });
    }
    Ok(vector)
}

fn vector_to_json(vector: &CorpusVector) -> Json {
    Json::Object(vec![
        ("id".to_string(), Json::Str(vector.id().to_string())),
        (
            "subject".to_string(),
            Json::Str(hex_bytes(vector.state().subject())),
        ),
        (
            "identity".to_string(),
            fields_to_json(vector.state().identity()),
        ),
        ("canonical".to_string(), Json::Str(vector.canonical_hex())),
        ("state_hash".to_string(), Json::Str(vector.state_hash_hex())),
    ])
}

fn refusal_to_json(refusal: &RefusalVector) -> Json {
    Json::Object(vec![
        ("id".to_string(), Json::Str(refusal.id.clone())),
        ("reader".to_string(), Json::Str(refusal.reader.clone())),
        ("input".to_string(), Json::Str(refusal.input.clone())),
        ("fault".to_string(), Json::Str(refusal.fault.clone())),
    ])
}

fn parse_refusal(raw: &Json) -> Result<RefusalVector, CorpusError> {
    let entries = match raw {
        Json::Object(entries) => entries,
        _ => return Err(CorpusError::Shape("a refusal must be an object")),
    };
    let mut id = None;
    let mut reader = None;
    let mut input = None;
    let mut fault = None;
    for (name, item) in entries {
        match name.as_str() {
            "id" => match item {
                Json::Str(s) => id = Some(s.clone()),
                _ => return Err(CorpusError::Shape("a refusal id must be a string")),
            },
            "reader" => match item {
                Json::Str(s) => reader = Some(s.clone()),
                _ => return Err(CorpusError::Shape("a refusal reader must be a string")),
            },
            "input" => match item {
                Json::Str(s) => input = Some(s.clone()),
                _ => return Err(CorpusError::Shape("a refusal input must be a string")),
            },
            "fault" => match item {
                Json::Str(s) => fault = Some(s.clone()),
                _ => return Err(CorpusError::Shape("a refusal fault must be a string")),
            },
            _ => return Err(CorpusError::Shape("unknown field in a refusal")),
        }
    }
    let id = id.ok_or(CorpusError::Shape("a refusal needs an id"))?;
    let reader = reader.ok_or(CorpusError::Shape("a refusal needs a reader"))?;
    let input = input.ok_or(CorpusError::Shape("a refusal needs an input"))?;
    let fault = fault.ok_or(CorpusError::Shape("a refusal needs a fault"))?;
    if reader != "canonical" && reader != "json" {
        return Err(CorpusError::Shape(
            "a refusal reader must be canonical or json",
        ));
    }
    if reader == "canonical" {
        parse_hex(&input)?;
    }
    Ok(RefusalVector {
        id,
        reader,
        input,
        fault,
    })
}

/// The fault name a reader produces for one refusal vector, or `accepted`.
pub fn observe_refusal(refusal: &RefusalVector) -> String {
    match refusal.reader.as_str() {
        "canonical" => match parse_hex(&refusal.input) {
            Ok(bytes) => match decode_state(&bytes) {
                Ok(_) => "accepted".to_string(),
                Err(err) => decode_fault_name(&err),
            },
            Err(_) => "BadHex".to_string(),
        },
        "json" => match json::parse(&refusal.input) {
            Ok(_) => "accepted".to_string(),
            Err(JsonError::Integer(IdentityError::FloatNotPermitted)) => {
                "FloatNotPermitted".to_string()
            }
            Err(JsonError::Integer(IdentityError::NonCanonicalInteger)) => {
                "NonCanonicalInteger".to_string()
            }
            Err(JsonError::Integer(IdentityError::IntegerOutOfRange)) => {
                "IntegerOutOfRange".to_string()
            }
            Err(JsonError::Integer(_)) => "Integer".to_string(),
            Err(JsonError::Malformed { .. }) => "Malformed".to_string(),
        },
        _ => "unknown-reader".to_string(),
    }
}

fn decode_fault_name(err: &DecodeError) -> String {
    match err {
        DecodeError::BadMagic => "BadMagic".to_string(),
        DecodeError::UnsupportedVersion => "UnsupportedVersion".to_string(),
        DecodeError::Truncated => "Truncated".to_string(),
        DecodeError::TrailingBytes => "TrailingBytes".to_string(),
        DecodeError::BadTag(tag) => format!("BadTag({tag})"),
        DecodeError::LengthOverflow => "LengthOverflow".to_string(),
        DecodeError::EmptyName => "EmptyName".to_string(),
        DecodeError::EmptySubject => "EmptySubject".to_string(),
        DecodeError::NonAsciiText => "NonAsciiText".to_string(),
        DecodeError::UnorderedNames => "UnorderedNames".to_string(),
        DecodeError::UnorderedSetElements => "UnorderedSetElements".to_string(),
        DecodeError::UnorderedMapKeys => "UnorderedMapKeys".to_string(),
        DecodeError::StateTooLarge => "StateTooLarge".to_string(),
    }
}

/// Builds the corpus.
///
/// The states here are the crate's own fixtures. They are small, they cover
/// every value kind the contract admits, and they are chosen so that the
/// boundary cases — an empty identity, an empty value, the extremes of the
/// integer width, a subject that is not text — are all in the corpus rather
/// than only in the tests.
fn build_corpus() -> Vec<CorpusVector> {
    let mut vectors: Vec<CorpusVector> = Vec::new();

    // The smallest state there is: an address and one field.
    let mut minimal = SubjectState::new(b"agent-0001".to_vec()).expect("subject is not empty");
    minimal
        .identity_mut()
        .insert("mode", Value::text("idle").expect("text is printable"))
        .expect("field is new");
    vectors.push(CorpusVector::new("v1/minimal", minimal));

    // An address and nothing else.
    let empty = SubjectState::new(b"agent-empty".to_vec()).expect("subject is not empty");
    vectors.push(CorpusVector::new("v1/empty-identity", empty));

    // Every value kind at once, including a set with a repeated element.
    let mut full = SubjectState::new(b"agent-0042".to_vec()).expect("subject is not empty");
    {
        let identity = full.identity_mut();
        identity
            .insert("epoch", Value::int(7))
            .expect("field is new");
        identity
            .insert("tick", Value::int(1_700_000_000_000))
            .expect("field is new");
        identity
            .insert("mode", Value::text("active").expect("text is printable"))
            .expect("field is new");
        identity
            .insert("active", Value::bool(true))
            .expect("field is new");
        identity
            .insert(
                "capabilities",
                Value::set(vec![
                    Value::text("read").expect("text is printable"),
                    Value::text("write").expect("text is printable"),
                    Value::text("observe").expect("text is printable"),
                    Value::text("read").expect("text is printable"),
                ]),
            )
            .expect("field is new");
        identity
            .insert(
                "counters",
                Value::map(vec![
                    ("receipts", Value::int(128)),
                    ("refusals", Value::int(3)),
                    ("refunds", Value::int(0)),
                ])
                .expect("keys are distinct"),
            )
            .expect("field is new");
        identity
            .insert(
                "flags",
                Value::map(vec![
                    ("audited", Value::bool(true)),
                    ("muted", Value::bool(false)),
                ])
                .expect("keys are distinct"),
            )
            .expect("field is new");
        identity
            .insert("anchor", Value::bytes((0u8..32).collect::<Vec<u8>>()))
            .expect("field is new");
        identity
            .insert(
                "peers",
                Value::list(vec![
                    Value::text("b").expect("text is printable"),
                    Value::text("a").expect("text is printable"),
                ]),
            )
            .expect("field is new");
        identity
            .insert(
                "budget",
                Value::map(vec![
                    ("credits", Value::int(1000)),
                    ("spent", Value::int(250)),
                ])
                .expect("keys are distinct"),
            )
            .expect("field is new");
        identity
            .insert(
                "nested",
                Value::map(vec![(
                    "children",
                    Value::list(vec![
                        Value::map(vec![
                            ("id", Value::text("x").expect("text is printable")),
                            ("w", Value::int(1)),
                        ])
                        .expect("keys are distinct"),
                        Value::map(vec![
                            ("id", Value::text("y").expect("text is printable")),
                            ("w", Value::int(2)),
                        ])
                        .expect("keys are distinct"),
                    ]),
                )])
                .expect("keys are distinct"),
            )
            .expect("field is new");
    }
    vectors.push(CorpusVector::new("v1/full-agent", full));

    // The ends of the integer width.
    let mut extremes = SubjectState::new(b"agent-extreme".to_vec()).expect("subject is not empty");
    {
        let identity = extremes.identity_mut();
        identity
            .insert("min", Value::int(i64::MIN))
            .expect("field is new");
        identity
            .insert("max", Value::int(i64::MAX))
            .expect("field is new");
        identity
            .insert("neg_one", Value::int(-1))
            .expect("field is new");
        identity
            .insert("zero", Value::int(0))
            .expect("field is new");
    }
    vectors.push(CorpusVector::new("v1/extremes", extremes));

    // Every empty value that is still a value.
    let mut blanks = SubjectState::new(b"agent-blank".to_vec()).expect("subject is not empty");
    {
        let identity = blanks.identity_mut();
        identity
            .insert("t", Value::text("").expect("text is printable"))
            .expect("field is new");
        identity
            .insert("b", Value::bytes(Vec::new()))
            .expect("field is new");
        identity
            .insert("l", Value::list(Vec::new()))
            .expect("field is new");
        identity
            .insert("e", Value::set(Vec::new()))
            .expect("field is new");
        identity
            .insert(
                "m",
                Value::map(Vec::<(String, Value)>::new()).expect("no keys"),
            )
            .expect("field is new");
    }
    vectors.push(CorpusVector::new("v1/empty-values", blanks));

    // Nesting deep enough to make the length prefixes matter.
    let mut deep = SubjectState::new(b"agent-deep".to_vec()).expect("subject is not empty");
    deep.identity_mut()
        .insert(
            "l0",
            Value::map(vec![(
                "l1",
                Value::map(vec![(
                    "l2",
                    Value::map(vec![("v", Value::int(7))]).expect("keys are distinct"),
                )])
                .expect("keys are distinct"),
            )])
            .expect("keys are distinct"),
        )
        .expect("field is new");
    vectors.push(CorpusVector::new("v1/deep-nest", deep));

    // A subject that is not text at all.
    let mut binary = SubjectState::new(vec![0xA5u8; 32]).expect("subject is not empty");
    binary
        .identity_mut()
        .insert("kind", Value::text("node").expect("text is printable"))
        .expect("field is new");
    vectors.push(CorpusVector::new("v1/binary-subject", binary));

    vectors
}

fn refusal(id: &str, reader: &str, input: String, fault: &str) -> RefusalVector {
    RefusalVector {
        id: id.to_string(),
        reader: reader.to_string(),
        input,
        fault: fault.to_string(),
    }
}

fn frame(subject: &[u8], fields: &[(&[u8], Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"PCON1");
    out.push(1);
    out.extend_from_slice(&(subject.len() as u64).to_le_bytes());
    out.extend_from_slice(subject);
    out.extend_from_slice(&(fields.len() as u64).to_le_bytes());
    for (name, value) in fields {
        out.extend_from_slice(&(name.len() as u64).to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(value);
    }
    out
}

fn int_value(v: i64) -> Vec<u8> {
    let mut out = vec![0x01];
    out.extend_from_slice(&v.to_le_bytes());
    out
}

fn text_value(text: &[u8]) -> Vec<u8> {
    let mut out = vec![0x04];
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(text);
    out
}

/// Builds the refusal vectors.
///
/// Each input is a byte string or a JSON text a conforming reader must
/// refuse. The fault names are the ones this crate's strict readers produce.
fn build_refusals() -> Vec<RefusalVector> {
    let subject = b"agent-0001";
    let good = frame(subject, &[(b"v", int_value(7))]);

    // PCON1 lengths are fixed u64le, not varints. This frame writes the
    // subject length as the non-minimal LEB128 form of 10 (`8a 00`) where
    // the eight-byte little-endian length belongs. A strict reader must
    // refuse it rather than accept a second length encoding.
    let mut nonminimal = Vec::new();
    nonminimal.extend_from_slice(b"PCON1");
    nonminimal.push(1);
    nonminimal.extend_from_slice(&[0x8a, 0x00]);
    nonminimal.extend_from_slice(subject);
    nonminimal.extend_from_slice(&1u64.to_le_bytes());
    nonminimal.extend_from_slice(&1u64.to_le_bytes());
    nonminimal.push(b'v');
    nonminimal.extend_from_slice(&int_value(7));

    let wrong_order = frame(subject, &[(b"b", int_value(7)), (b"a", int_value(7))]);
    let duplicate_field = frame(subject, &[(b"a", int_value(7)), (b"a", int_value(8))]);

    let mut trailing = good.clone();
    trailing.push(0);

    let mut unordered_set = Vec::new();
    unordered_set.push(0x06);
    unordered_set.extend_from_slice(&2u64.to_le_bytes());
    unordered_set.extend_from_slice(&text_value(b"b"));
    unordered_set.extend_from_slice(&text_value(b"a"));
    let unordered_set = frame(subject, &[(b"s", unordered_set)]);

    let mut unordered_map = Vec::new();
    unordered_map.push(0x07);
    unordered_map.extend_from_slice(&2u64.to_le_bytes());
    unordered_map.extend_from_slice(&1u64.to_le_bytes());
    unordered_map.push(b'b');
    unordered_map.extend_from_slice(&int_value(1));
    unordered_map.extend_from_slice(&1u64.to_le_bytes());
    unordered_map.push(b'a');
    unordered_map.extend_from_slice(&int_value(2));
    let unordered_map = frame(subject, &[(b"m", unordered_map)]);

    let mut duplicate_map = Vec::new();
    duplicate_map.push(0x07);
    duplicate_map.extend_from_slice(&2u64.to_le_bytes());
    duplicate_map.extend_from_slice(&1u64.to_le_bytes());
    duplicate_map.push(b'a');
    duplicate_map.extend_from_slice(&int_value(1));
    duplicate_map.extend_from_slice(&1u64.to_le_bytes());
    duplicate_map.push(b'a');
    duplicate_map.extend_from_slice(&int_value(2));
    let duplicate_map = frame(subject, &[(b"m", duplicate_map)]);

    vec![
        refusal(
            "refusal/non-minimal-varint",
            "canonical",
            hex_bytes(&nonminimal),
            "LengthOverflow",
        ),
        refusal(
            "refusal/wrong-field-order",
            "canonical",
            hex_bytes(&wrong_order),
            "UnorderedNames",
        ),
        refusal(
            "refusal/duplicate-field",
            "canonical",
            hex_bytes(&duplicate_field),
            "UnorderedNames",
        ),
        refusal(
            "refusal/duplicate-json-key",
            "json",
            "{\"a\":1,\"a\":2}".to_string(),
            "Malformed",
        ),
        refusal(
            "refusal/duplicate-map-key",
            "canonical",
            hex_bytes(&duplicate_map),
            "UnorderedMapKeys",
        ),
        refusal(
            "refusal/float-literal",
            "json",
            "1.0".to_string(),
            "FloatNotPermitted",
        ),
        refusal(
            "refusal/trailing-bytes",
            "canonical",
            hex_bytes(&trailing),
            "TrailingBytes",
        ),
        refusal(
            "refusal/unordered-set",
            "canonical",
            hex_bytes(&unordered_set),
            "UnorderedSetElements",
        ),
        refusal(
            "refusal/unordered-map",
            "canonical",
            hex_bytes(&unordered_map),
            "UnorderedMapKeys",
        ),
    ]
}
