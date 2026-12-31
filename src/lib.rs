#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! # polyglot-conformance
//!
//! **Are these two programs running the same agent?**
//!
//! Two systems can behave identically and still be two different subjects. Or
//! they can be the same subject reached through two different substrates —
//! one written in Rust, one in TypeScript, one compiled to WebAssembly, one
//! running inside a GPU kernel. Nothing in the behaviour tells you which case
//! you are in. The only thing that does is an **identity**: a byte string
//! that means the same thing to every implementation, computed the same way
//! everywhere.
//!
//! This crate is that identity, defined once and precisely:
//!
//! 1. a **canonical encoding** — a subject's state is turned into bytes by a
//!    rule with no choices left in it: fields in a fixed order, integers of a
//!    fixed width, lengths written down, collections ordered by their own
//!    bytes;
//! 2. a **state hash** — SHA-256 over those bytes, domain-separated, via
//!    `honest-core`;
//! 3. a **conformance corpus** — golden vectors another language must
//!    reproduce byte-for-byte before it may claim two states are the same
//!    subject.
//!
//! ## The rules that make it cross-language
//!
//! - **Integer-only.** No floating-point value can enter the identity path.
//!   Where a language has one number type (JSON does), a non-integer literal
//!   is refused rather than rounded. See [`Value::from_json_number`]. This
//!   is the same integer-determinism island that keeps a GPU kernel and a CPU
//!   kernel agreeing on an answer.
//! - **No normalisation is hidden.** Text is printable ASCII. There is no
//!   Unicode normalisation step, because a half-implemented one is worse than
//!   none: "e-acute" and "e + combining acute" are two different byte
//!   strings, and this crate refuses both rather than guessing.
//! - **Ordering is defined, not inherited.** A set is written in the order
//!   of its own encoded elements. A map is written in the order of its keys.
//!   Two states that differ only in how their collections happened to be
//!   iterated produce identical bytes.
//! - **Only canonical bytes are accepted.** The decoder refuses anything
//!   that is not exactly what the encoder would have written, so a state has
//!   exactly one legal byte string.
//!
//! ## Example
//!
//! ```
//! use polyglot_conformance::{SubjectState, Value};
//!
//! let mut state = SubjectState::new(b"agent-0001".to_vec()).unwrap();
//! state.identity_mut().insert("tick", Value::int(42)).unwrap();
//! state.identity_mut().insert("mode", Value::text("active").unwrap()).unwrap();
//!
//! // The bytes every language must reproduce, byte for byte.
//! let bytes = state.canonical_bytes();
//! let hash = state.state_hash();
//!
//! // The same subject, built in a different order, is the same subject.
//! let mut other = SubjectState::new(b"agent-0001".to_vec()).unwrap();
//! other.identity_mut().insert("mode", Value::text("active").unwrap()).unwrap();
//! other.identity_mut().insert("tick", Value::int(42)).unwrap();
//! assert_eq!(other.canonical_bytes(), bytes);
//! assert_eq!(other.state_hash(), hash);
//! ```
//!
//! ## What this crate does not do
//!
//! - It does not decide what belongs in a state. It defines how a state that
//!   has been decided is written down.
//! - It does not hash a *chain of events*. It hashes a *state*. The two are
//!   different problems and different crates.
//! - It does not implement the other languages. The corpus is the contract;
//!   the implementations are stage two.
//! - It does not normalise text. It refuses text that would need it.

pub mod corpus;
pub mod decode;
pub mod description;
pub mod encode;
pub mod error;
pub mod json;
pub mod state;
pub mod value;

pub use corpus::{
    corpus, corpus_root, emit_corpus_json, observe_refusal, refusal_corpus, CorpusVector,
    RefusalVector, CORPUS_FILE,
};
pub use decode::{decode_state, MAX_STATE_BYTES};
pub use encode::{
    canonical_bytes, hex, hex_bytes, state_hash, state_hash_of_bytes, CORPUS_DOMAIN,
    FORMAT_VERSION, MAGIC, STATE_DOMAIN,
};
pub use error::{DecodeError, IdentityError};
pub use honest_core::{Digest, Sha256};
pub use state::{FieldMap, SubjectState};
pub use value::{Value, ValueTag};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
