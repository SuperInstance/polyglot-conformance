//! The pre-registered kill, as written before any of this was tested.
//!
//! The kill has three parts: a single-bit mutation of any identity-bearing
//! field must change the state hash; two semantically identical states with
//! different internal representation must canonicalize to the same bytes and
//! the same hash; and the encoding must be deterministic and round-trip.
//!
//! Two negative controls keep the claim honest: a change to a field that is
//! outside the identity must NOT change the hash, and a float must be
//! refused rather than absorbed.

mod common;

use common::{hex, leaf_mutants, with_field, Mutant};
use polyglot_conformance::corpus::corpus;
use polyglot_conformance::{decode_state, description, json, IdentityError, SubjectState, Value};

fn reference() -> SubjectState {
    corpus()
        .iter()
        .find(|v| v.id() == "v1/full-agent")
        .expect("the corpus has a full agent")
        .state()
        .clone()
}

#[test]
fn every_single_bit_mutation_of_every_identity_leaf_changes_the_state_hash() {
    let base = reference();
    let original = base.state_hash();
    let mut total = 0usize;
    let mut refused = 0usize;
    let mut survivors: Vec<String> = Vec::new();

    for (name, value) in base.identity().iter() {
        for (label, mutant) in leaf_mutants(value) {
            total += 1;
            match mutant {
                Mutant::Replaced(v) => {
                    let mutated = with_field(&base, name.as_str(), v);
                    if mutated.state_hash() == original {
                        survivors.push(format!("{name}.{label}"));
                    }
                }
                Mutant::Refused(_) => {
                    // A refused mutation cannot be written down at all, which
                    // is detection one step earlier than a changed hash.
                    refused += 1;
                }
            }
        }
    }

    assert!(
        survivors.is_empty(),
        "mutants that kept the original state hash: {survivors:?}"
    );
    assert!(
        total > 1000,
        "the sweep must be wide, not token: only {total} mutants"
    );
    println!("bit-mutation sweep: {total} mutants, {refused} refused by the identity path");
}

#[test]
fn every_single_bit_change_to_the_canonical_bytes_is_detected() {
    let base = reference();
    let original_bytes = base.canonical_bytes();
    let original_hash = base.state_hash();

    let mut accepted = 0usize;
    let mut rejected = 0usize;
    let mut survivors: Vec<usize> = Vec::new();

    for bit in 0..(original_bytes.len() * 8) {
        let mut mutated = original_bytes.clone();
        mutated[bit / 8] ^= 1u8 << (bit % 8);
        match decode_state(&mutated) {
            Ok(state) => {
                accepted += 1;
                // A decoded mutant must be canonical again: the reader
                // accepts only what the writer would have written.
                assert_eq!(
                    state.canonical_bytes(),
                    mutated,
                    "the reader accepted a non-canonical encoding at bit {bit}"
                );
                if state.state_hash() == original_hash {
                    survivors.push(bit);
                }
            }
            Err(_) => {
                rejected += 1;
            }
        }
    }

    assert!(
        survivors.is_empty(),
        "bit changes that kept the subject: {survivors:?}"
    );
    assert!(
        accepted > 0,
        "the sweep must exercise the accepting path too"
    );
    assert!(
        rejected > 0,
        "the sweep must exercise the rejecting path too"
    );
    println!(
        "byte sweep: {} accepted as a different subject, {rejected} rejected outright",
        accepted
    );
}

#[test]
fn semantically_distinct_states_never_share_canonical_bytes() {
    // Each pair is two states a careless encoding would confuse: a name and a
    // value that run together, a type confused with another type, a set
    // confused with a list, an empty value confused with an absent one.
    let pairs: Vec<(&str, SubjectState, SubjectState)> = vec![
        (
            "name and value run together",
            build(&[("a", Value::text("bc").unwrap())]),
            build(&[("ab", Value::text("c").unwrap())]),
        ),
        (
            "an integer confused with its decimal text",
            build(&[("v", Value::int(1))]),
            build(&[("v", Value::text("1").unwrap())]),
        ),
        (
            "a boolean confused with an integer",
            build(&[("v", Value::bool(true))]),
            build(&[("v", Value::int(1))]),
        ),
        (
            "a byte string confused with the text of the same bytes",
            build(&[("v", Value::bytes(vec![0x41]))]),
            build(&[("v", Value::text("A").unwrap())]),
        ),
        (
            "a set confused with a list",
            build(&[("v", Value::set(vec![Value::text("a").unwrap()]))]),
            build(&[("v", Value::list(vec![Value::text("a").unwrap()]))]),
        ),
        (
            "two elements confused with one joined element",
            build(&[(
                "v",
                Value::list(vec![Value::text("a").unwrap(), Value::text("b").unwrap()]),
            )]),
            build(&[("v", Value::list(vec![Value::text("ab").unwrap()]))]),
        ),
        (
            "an empty map confused with a map holding an empty map",
            build(&[("v", Value::map(Vec::<(String, Value)>::new()).unwrap())]),
            build(&[(
                "v",
                Value::map(vec![(
                    "k",
                    Value::map(Vec::<(String, Value)>::new()).unwrap(),
                )])
                .unwrap(),
            )]),
        ),
        (
            "an empty text confused with an absent field",
            build(&[("v", Value::text("").unwrap())]),
            build(&[]),
        ),
        (
            "a subject confused with a field of the same bytes",
            {
                let mut s = SubjectState::new(b"ab".to_vec()).unwrap();
                s.identity_mut().insert("c", Value::int(1)).unwrap();
                s
            },
            {
                let mut s = SubjectState::new(b"a".to_vec()).unwrap();
                s.identity_mut().insert("bc", Value::int(1)).unwrap();
                s
            },
        ),
        (
            "a repeated list element confused with a single one",
            build(&[(
                "v",
                Value::list(vec![Value::text("a").unwrap(), Value::text("a").unwrap()]),
            )]),
            build(&[("v", Value::list(vec![Value::text("a").unwrap()]))]),
        ),
    ];

    for (what, left, right) in pairs {
        assert_ne!(
            left.canonical_bytes(),
            right.canonical_bytes(),
            "{what}: the two states share canonical bytes"
        );
        assert_ne!(
            left.state_hash(),
            right.state_hash(),
            "{what}: the two states share a state hash"
        );
    }
}

#[test]
fn two_representations_of_one_state_canonicalize_to_the_same_bytes() {
    // The builder side: fields added out of order, a set written out of
    // order with a repeated element, a map written out of order.
    let mut built = SubjectState::new(b"agent-rep".to_vec()).unwrap();
    {
        let identity = built.identity_mut();
        identity
            .insert(
                "c",
                Value::set(vec![
                    Value::text("q").unwrap(),
                    Value::text("p").unwrap(),
                    Value::text("q").unwrap(),
                ]),
            )
            .unwrap();
        identity
            .insert(
                "d",
                Value::map(vec![("k2", Value::int(2)), ("k1", Value::int(1))]).unwrap(),
            )
            .unwrap();
        identity.insert("b", Value::text("x").unwrap()).unwrap();
        identity.insert("a", Value::int(1)).unwrap();
    }

    // The parsed side: the same logical state, written with the fields in a
    // different order and the set elements in a different order.
    let document = r#"{
      "subject": "6167656e742d726570",
      "identity": {
        "d": { "m": { "k2": { "i": 2 }, "k1": { "i": 1 } } },
        "c": { "e": [ { "t": "q" }, { "t": "p" }, { "t": "q" } ] },
        "b": { "t": "x" },
        "a": { "i": 1 }
      }
    }"#;
    let parsed = description::state_from_json(&json::parse(document).expect("the document parses"))
        .expect("the description is a state");

    assert_eq!(
        built.canonical_bytes(),
        parsed.canonical_bytes(),
        "two representations of one state produced different bytes"
    );
    assert_eq!(
        built.state_hash(),
        parsed.state_hash(),
        "two representations of one state produced different hashes"
    );
}

#[test]
fn a_context_field_is_outside_the_identity() {
    // Negative control N1: the identity is scoped precisely.
    let mut with_context = SubjectState::new(b"agent-0001".to_vec()).unwrap();
    with_context
        .identity_mut()
        .insert("mode", Value::text("idle").unwrap())
        .unwrap();
    with_context
        .context_mut()
        .insert("last_render", Value::int(99))
        .unwrap();

    let mut changed_context = SubjectState::new(b"agent-0001".to_vec()).unwrap();
    changed_context
        .identity_mut()
        .insert("mode", Value::text("idle").unwrap())
        .unwrap();
    changed_context
        .context_mut()
        .insert("last_render", Value::int(100))
        .unwrap();

    assert_eq!(
        with_context.state_hash(),
        changed_context.state_hash(),
        "a context field leaked into the identity"
    );
    assert_eq!(
        with_context.canonical_bytes(),
        changed_context.canonical_bytes(),
        "a context field leaked into the canonical bytes"
    );

    // And a field that IS part of the identity does move the hash.
    let mut changed_identity = SubjectState::new(b"agent-0001".to_vec()).unwrap();
    changed_identity
        .identity_mut()
        .insert("mode", Value::text("busy").unwrap())
        .unwrap();
    changed_identity
        .context_mut()
        .insert("last_render", Value::int(99))
        .unwrap();
    assert_ne!(with_context.state_hash(), changed_identity.state_hash());
}

#[test]
fn a_float_is_refused_from_the_identity_path() {
    // Negative control N2: the identity path is integer-only.
    assert_eq!(
        Value::from_json_number("1.5"),
        Err(IdentityError::FloatNotPermitted)
    );
    assert_eq!(
        Value::from_json_number("1e3"),
        Err(IdentityError::FloatNotPermitted)
    );
    assert_eq!(
        Value::from_json_number("0.0"),
        Err(IdentityError::FloatNotPermitted)
    );

    // And a description carrying a float is refused at the door.
    let document = r#"{
      "subject": "6167656e742d726570",
      "identity": { "score": { "i": 1.5 } }
    }"#;
    let error = json::parse(document).expect_err("a float must not parse");
    assert!(
        matches!(
            error,
            json::JsonError::Integer(IdentityError::FloatNotPermitted)
        ),
        "the float was not refused as a float: {error:?}"
    );
}

#[test]
fn the_encoding_is_deterministic_and_round_trips() {
    let base = reference();
    let bytes = base.canonical_bytes();

    // Two encodings of one state are byte-identical.
    assert_eq!(base.canonical_bytes(), bytes);

    // The bytes read back as the state they came from.
    let decoded = decode_state(&bytes).expect("the bytes decode");
    assert_eq!(decoded, base);
    assert_eq!(decoded.canonical_bytes(), bytes);

    // Every corpus vector round-trips too.
    for vector in corpus() {
        let encoded = vector.canonical_bytes();
        let decoded = decode_state(&encoded).expect("the bytes decode");
        assert_eq!(
            &decoded,
            vector.state(),
            "vector {} did not round-trip",
            vector.id()
        );
    }
}

#[test]
fn the_canonical_bytes_of_the_reference_state_are_what_we_say_they_are() {
    // A small, readable slice of the encoding, pinned so that a change to
    // the layout moves this test.
    let base = reference();
    let bytes = base.canonical_bytes();
    assert_eq!(&bytes[..5], b"PCON1");
    assert_eq!(
        bytes[5], 1,
        "the format version is the first byte after the magic"
    );
    assert!(hex(&bytes).starts_with("50434f4e31010a000000000000006167656e742d30303432"));
}

fn build(fields: &[(&str, Value)]) -> SubjectState {
    let mut state = SubjectState::new(b"agent-0001".to_vec()).expect("subject is not empty");
    for (name, value) in fields {
        state
            .identity_mut()
            .insert(name, value.clone())
            .expect("field is new");
    }
    state
}
