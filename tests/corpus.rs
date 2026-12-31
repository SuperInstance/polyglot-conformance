//! The corpus is the contract. It must agree with itself.

use polyglot_conformance::corpus::{
    corpus, corpus_root, corpus_root_hex, emit_corpus_json, parse_corpus_json, CorpusError,
    CORPUS_FILE,
};
use polyglot_conformance::description::state_from_json;
use polyglot_conformance::json;

#[test]
fn the_shipped_corpus_reads_back_as_the_same_vectors() {
    let parsed = parse_corpus_json(CORPUS_FILE).expect("the shipped corpus parses");
    let built = corpus();
    assert_eq!(parsed.len(), built.len());
    for (read, made) in parsed.iter().zip(built.iter()) {
        assert_eq!(read.id(), made.id());
        assert_eq!(read.canonical_bytes(), made.canonical_bytes());
        assert_eq!(read.state_hash(), made.state_hash());
        assert_eq!(read.state(), made.state());
    }
}

#[test]
fn the_root_in_the_corpus_is_the_root_of_the_corpus() {
    let parsed = parse_corpus_json(CORPUS_FILE).expect("the shipped corpus parses");
    let root = corpus_root();

    // The root the file states.
    let document = json::parse(CORPUS_FILE).unwrap();
    let stated = match &document {
        json::Json::Object(entries) => entries
            .iter()
            .find(|(k, _)| k == "root")
            .and_then(|(_, v)| match v {
                json::Json::Str(s) => Some(s.clone()),
                _ => None,
            })
            .expect("the corpus states a root"),
        _ => panic!("the corpus is an object"),
    };
    assert_eq!(stated, corpus_root_hex());

    // And it is the root the vectors have.
    let mut hasher = polyglot_conformance::Sha256::new();
    hasher.update(polyglot_conformance::CORPUS_DOMAIN);
    for vector in &parsed {
        let canonical = vector.canonical_bytes();
        hasher.update(&(vector.id().len() as u64).to_le_bytes());
        hasher.update(vector.id().as_bytes());
        hasher.update(&(canonical.len() as u64).to_le_bytes());
        hasher.update(&canonical);
        hasher.update(&vector.state_hash());
    }
    assert_eq!(hasher.finalize(), root);
}

#[test]
fn every_vector_describes_a_state_that_agrees_with_its_bytes() {
    let document = json::parse(CORPUS_FILE).unwrap();
    let vectors = match &document {
        json::Json::Object(entries) => entries
            .iter()
            .find(|(k, _)| k == "vectors")
            .and_then(|(_, v)| match v {
                json::Json::Array(items) => Some(items.clone()),
                _ => None,
            })
            .expect("the corpus has vectors"),
        _ => panic!("the corpus is an object"),
    };
    assert_eq!(vectors.len(), corpus().len());

    for (raw, made) in vectors.iter().zip(corpus().iter()) {
        // The description in the file rebuilds the state the vector holds.
        let mut identity = json::Json::Object(Vec::new());
        let mut subject = String::new();
        if let json::Json::Object(entries) = raw {
            for (name, item) in entries {
                match name.as_str() {
                    "subject" => {
                        if let json::Json::Str(s) = item {
                            subject = s.clone();
                        }
                    }
                    "identity" => identity = item.clone(),
                    _ => {}
                }
            }
        }
        let description = json::Json::Object(vec![
            ("subject".to_string(), json::Json::Str(subject)),
            ("identity".to_string(), identity),
        ]);
        let rebuilt = state_from_json(&description).expect("the description is a state");
        assert_eq!(rebuilt.canonical_bytes(), made.canonical_bytes());
        assert_eq!(rebuilt.state_hash(), made.state_hash());
    }
}

#[test]
fn a_corpus_with_the_wrong_format_is_refused() {
    let text = emit_corpus_json().replace(
        "polyglot-conformance/corpus/v1",
        "polyglot-conformance/corpus/v99",
    );
    match parse_corpus_json(&text) {
        Err(CorpusError::WrongFormat(format)) => {
            assert_eq!(format, "polyglot-conformance/corpus/v99");
        }
        other => panic!("a corpus with an unknown format was accepted: {other:?}"),
    }
}

#[test]
fn a_corpus_whose_root_does_not_match_its_vectors_is_refused() {
    let text = emit_corpus_json().replace(
        &corpus_root_hex(),
        "0000000000000000000000000000000000000000000000000000000000000000",
    );
    match parse_corpus_json(&text) {
        Err(CorpusError::RootMismatch { stated, computed }) => {
            assert_eq!(computed, corpus_root_hex());
            assert_ne!(stated, computed);
        }
        other => panic!("a corpus with a wrong root was accepted: {other:?}"),
    }
}

#[test]
fn a_vector_whose_bytes_do_not_match_its_state_is_refused() {
    // Change one vector's stated bytes and the root along with it, so that
    // only the vector itself is inconsistent.
    let document = json::parse(&emit_corpus_json()).unwrap();
    let mut entries = match document {
        json::Json::Object(entries) => entries,
        _ => panic!("the corpus is an object"),
    };
    let vectors_index = entries.iter().position(|(k, _)| k == "vectors").unwrap();
    let mut vectors = match &entries[vectors_index].1 {
        json::Json::Array(items) => items.clone(),
        _ => panic!("the vectors are an array"),
    };
    match &mut vectors[0] {
        json::Json::Object(fields) => {
            for (name, value) in fields.iter_mut() {
                if name == "canonical" {
                    *value = json::Json::Str("00".to_string());
                }
            }
        }
        _ => panic!("a vector is an object"),
    }
    entries[vectors_index].1 = json::Json::Array(vectors);
    let text = json::render(&json::Json::Object(entries));
    match parse_corpus_json(&text) {
        Err(CorpusError::VectorMismatch { id }) => {
            assert_eq!(id, corpus()[0].id());
        }
        other => panic!("a corpus with an inconsistent vector was accepted: {other:?}"),
    }
}

#[test]
fn a_corpus_that_is_not_json_is_refused() {
    assert!(parse_corpus_json("not json at all").is_err());
}
