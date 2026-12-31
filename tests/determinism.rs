//! The encoding and the corpus must not vary between runs.

use polyglot_conformance::corpus::{corpus, corpus_root, emit_corpus_json, CORPUS_FILE};

#[test]
fn the_corpus_emits_the_same_bytes_every_time() {
    let first = emit_corpus_json();
    let second = emit_corpus_json();
    assert_eq!(first, second);
    assert!(!first.is_empty());
}

#[test]
fn the_shipped_corpus_file_is_the_emitted_corpus() {
    // If the crate is ever changed so that it emits a different corpus, the
    // file shipped beside it has to change with it, and this test is what
    // says so.
    assert_eq!(CORPUS_FILE, emit_corpus_json());
}

#[test]
fn the_corpus_root_is_stable() {
    let first = corpus_root();
    let second = corpus_root();
    assert_eq!(first, second);
}

#[test]
fn the_corpus_is_not_empty_and_its_ids_are_unique() {
    let mut ids: Vec<&str> = corpus().iter().map(|v| v.id()).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "two vectors share an id");
    assert!(count >= 5, "the corpus is too small to be a contract");
}

#[test]
fn building_the_same_state_twice_gives_the_same_bytes() {
    let one = polyglot_conformance::SubjectState::new(b"agent-0001".to_vec()).unwrap();
    let two = polyglot_conformance::SubjectState::new(b"agent-0001".to_vec()).unwrap();
    assert_eq!(one.canonical_bytes(), two.canonical_bytes());
    assert_eq!(one.state_hash(), two.state_hash());
}

#[test]
fn the_json_reader_and_writer_agree() {
    let document = r#"{"a": {"i": 1}, "b": [1, 2, 3], "c": "text"}"#;
    let parsed = polyglot_conformance::json::parse(document).unwrap();
    let rendered = polyglot_conformance::json::render(&parsed);
    let reparsed = polyglot_conformance::json::parse(&rendered).unwrap();
    assert_eq!(parsed, reparsed);
    assert_eq!(polyglot_conformance::json::render(&reparsed), rendered);
}
