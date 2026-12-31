//! Refusal vectors are the strictness half of the corpus.
//!
//! A reader that reproduces every accepting vector and still accepts a
//! non-canonical byte string has not conformed. These tests require every
//! shipped refusal to be refused with the named fault, and require every
//! accepting vector to keep decoding.

use polyglot_conformance::corpus::{corpus, observe_refusal, refusal_corpus, CORPUS_FILE};
use polyglot_conformance::{decode_state, MAX_STATE_BYTES};

#[test]
fn every_refusal_vector_is_refused_with_the_named_fault() {
    let refusals = refusal_corpus();
    assert!(
        refusals.len() >= 6,
        "the corpus must carry the refusal vectors the contract names"
    );
    let mut saw_varint = false;
    let mut saw_order = false;
    let mut saw_duplicate = false;
    let mut saw_float = false;
    let mut saw_trailing = false;
    let mut saw_set = false;
    let mut saw_map = false;
    for refusal in refusals {
        let observed = observe_refusal(refusal);
        assert_eq!(
            observed,
            refusal.fault(),
            "refusal {} was not refused as stated",
            refusal.id()
        );
        assert_ne!(
            observed,
            "accepted",
            "refusal {} was accepted",
            refusal.id()
        );
        match refusal.id() {
            "refusal/non-minimal-varint" => saw_varint = true,
            "refusal/wrong-field-order" => saw_order = true,
            "refusal/duplicate-json-key"
            | "refusal/duplicate-field"
            | "refusal/duplicate-map-key" => saw_duplicate = true,
            "refusal/float-literal" => saw_float = true,
            "refusal/trailing-bytes" => saw_trailing = true,
            "refusal/unordered-set" => saw_set = true,
            "refusal/unordered-map" => saw_map = true,
            _ => {}
        }
    }
    assert!(saw_varint, "missing non-minimal varint refusal");
    assert!(saw_order, "missing wrong field order refusal");
    assert!(saw_duplicate, "missing duplicate key refusal");
    assert!(saw_float, "missing float literal refusal");
    assert!(saw_trailing, "missing trailing bytes refusal");
    assert!(saw_set, "missing unordered set refusal");
    assert!(saw_map, "missing unordered map refusal");
}

#[test]
fn every_canonical_vector_still_decodes() {
    for vector in corpus() {
        let decoded = decode_state(&vector.canonical_bytes())
            .unwrap_or_else(|err| panic!("canonical vector {} was refused: {err}", vector.id()));
        assert_eq!(decoded.canonical_bytes(), vector.canonical_bytes());
        assert_eq!(decoded.state_hash(), vector.state_hash());
        assert!(vector.canonical_bytes().len() <= MAX_STATE_BYTES);
    }
}

#[test]
fn the_shipped_corpus_carries_the_refusal_vectors() {
    assert!(CORPUS_FILE.contains("\"refusals\""));
    assert!(CORPUS_FILE.contains("refusal/non-minimal-varint"));
    assert!(CORPUS_FILE.contains("refusal/float-literal"));
    assert!(CORPUS_FILE.contains("refusal/trailing-bytes"));
}

#[test]
fn a_state_larger_than_the_documented_maximum_is_refused() {
    let oversized = vec![0u8; MAX_STATE_BYTES + 1];
    assert_eq!(
        decode_state(&oversized),
        Err(polyglot_conformance::DecodeError::StateTooLarge)
    );
    assert_eq!(MAX_STATE_BYTES, 16 * 1024 * 1024);
}
