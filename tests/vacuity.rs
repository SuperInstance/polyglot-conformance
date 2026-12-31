//! Every constraint this crate ships names a failure that can be built.
//!
//! Nothing here is a fault that cannot happen. Where a fault cannot be
//! reached through the public API it is named as unreachable and labelled,
//! and the test says so.

use polyglot_conformance::corpus::{parse_corpus_json, CorpusError};
use polyglot_conformance::json::{self, JsonError};
use polyglot_conformance::{decode_state, DecodeError, IdentityError, SubjectState, Value};

#[test]
fn text_outside_printable_ascii_is_refused() {
    assert_eq!(Value::text("café"), Err(IdentityError::NonAsciiText));
    assert_eq!(Value::text("\n"), Err(IdentityError::NonAsciiText));
    assert_eq!(Value::text("\u{1F600}"), Err(IdentityError::NonAsciiText));
    assert!(Value::text("plain text").is_ok());
}

#[test]
fn a_float_is_refused() {
    assert_eq!(
        Value::from_json_number("1.5"),
        Err(IdentityError::FloatNotPermitted)
    );
    assert_eq!(
        Value::from_json_number("1e3"),
        Err(IdentityError::FloatNotPermitted)
    );
    assert_eq!(
        Value::from_json_number("-0.0"),
        Err(IdentityError::FloatNotPermitted)
    );
}

#[test]
fn a_number_that_is_not_canonical_is_refused() {
    assert_eq!(
        Value::from_json_number("007"),
        Err(IdentityError::NonCanonicalInteger)
    );
    assert_eq!(
        Value::from_json_number("+5"),
        Err(IdentityError::NonCanonicalInteger)
    );
    assert_eq!(
        Value::from_json_number("-0"),
        Err(IdentityError::NonCanonicalInteger)
    );
    assert_eq!(
        Value::from_json_number(""),
        Err(IdentityError::NonCanonicalInteger)
    );
    assert_eq!(
        Value::from_json_number("abc"),
        Err(IdentityError::NonCanonicalInteger)
    );
}

#[test]
fn an_integer_outside_the_identity_width_is_refused() {
    assert_eq!(
        Value::from_json_number("9223372036854775808"),
        Err(IdentityError::IntegerOutOfRange)
    );
    assert_eq!(
        Value::from_json_number("-9223372036854775809"),
        Err(IdentityError::IntegerOutOfRange)
    );
    // The ends themselves are fine.
    assert_eq!(
        Value::from_json_number("9223372036854775807")
            .unwrap()
            .as_int(),
        Some(i64::MAX)
    );
    assert_eq!(
        Value::from_json_number("-9223372036854775808")
            .unwrap()
            .as_int(),
        Some(i64::MIN)
    );
}

#[test]
fn a_map_with_a_bad_key_is_refused() {
    assert_eq!(
        Value::map(vec![("a", Value::int(1)), ("a", Value::int(2))]),
        Err(IdentityError::DuplicateKey)
    );
    assert_eq!(
        Value::map(vec![("", Value::int(1))]),
        Err(IdentityError::EmptyName)
    );
    assert_eq!(
        Value::map(vec![("café", Value::int(1))]),
        Err(IdentityError::NonAsciiText)
    );
}

#[test]
fn a_field_with_a_bad_name_is_refused() {
    let mut fields = polyglot_conformance::FieldMap::new();
    assert_eq!(
        fields.insert("", Value::int(1)),
        Err(IdentityError::EmptyName)
    );
    assert_eq!(
        fields.insert("café", Value::int(1)),
        Err(IdentityError::NonAsciiText)
    );
    assert!(fields.insert("good", Value::int(1)).is_ok());
    assert_eq!(
        fields.insert("good", Value::int(2)),
        Err(IdentityError::DuplicateField)
    );
}

#[test]
fn a_subject_with_no_address_is_refused() {
    assert_eq!(
        SubjectState::new(Vec::new()),
        Err(IdentityError::EmptySubject)
    );
    assert!(SubjectState::new(b"agent".to_vec()).is_ok());
}

#[test]
fn a_description_with_a_float_is_refused() {
    let document = r#"{"i": 1.5}"#;
    match json::parse(document) {
        Err(JsonError::Integer(IdentityError::FloatNotPermitted)) => {}
        other => panic!("a float in a description was accepted: {other:?}"),
    }
}

#[test]
fn a_description_that_is_not_json_is_refused() {
    assert!(matches!(json::parse("{"), Err(JsonError::Malformed { .. })));
    assert!(matches!(
        json::parse("{\"a\": 1,}"),
        Err(JsonError::Malformed { .. })
    ));
    assert!(matches!(
        json::parse("{} {}"),
        Err(JsonError::Malformed { .. })
    ));
    assert!(matches!(
        json::parse("{\"a\": 1, \"a\": 2}"),
        Err(JsonError::Malformed { .. })
    ));
    assert!(matches!(
        json::parse("\"café\""),
        Err(JsonError::Malformed { .. })
    ));
    assert!(matches!(
        json::parse(r#""\q""#),
        Err(JsonError::Malformed { .. })
    ));
}

#[test]
fn every_reader_fault_has_a_built_failure() {
    // The reader's faults, each built by hand from a valid frame.
    let mut state = SubjectState::new(b"agent-0001".to_vec()).unwrap();
    state.identity_mut().insert("v", Value::int(7)).unwrap();
    let good = state.canonical_bytes();

    let mut cases: Vec<(Vec<u8>, DecodeError)> = Vec::new();

    let mut bad = good.clone();
    bad[0] = b'X';
    cases.push((bad, DecodeError::BadMagic));

    let mut bad = good.clone();
    bad[5] = 9;
    cases.push((bad, DecodeError::UnsupportedVersion));

    cases.push((good[..good.len() - 1].to_vec(), DecodeError::Truncated));

    let mut bad = good.clone();
    bad.push(0);
    cases.push((bad, DecodeError::TrailingBytes));

    let mut bad = good.clone();
    let tag_at = good.len() - 9;
    bad[tag_at] = 0xEE;
    cases.push((bad, DecodeError::BadTag(0xEE)));

    let mut bad = good.clone();
    bad[6..14].copy_from_slice(&u64::MAX.to_le_bytes());
    cases.push((bad, DecodeError::LengthOverflow));

    for (bytes, expected) in cases {
        assert_eq!(decode_state(&bytes), Err(expected));
    }
}

#[test]
fn the_duplicate_key_arm_of_the_map_reader_is_declared_unreachable() {
    // The reader establishes strictly ascending map keys before it hands
    // them to the map constructor, so the constructor's duplicate-key
    // refusal cannot fire there. The arm is kept as a defensive fallback and
    // labelled as unreachable; this test pins the neighbour it can reach.
    let mut hand = Vec::new();
    hand.extend_from_slice(b"PCON1");
    hand.push(1);
    hand.extend_from_slice(&(10u64).to_le_bytes());
    hand.extend_from_slice(b"agent-0001");
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'm');
    hand.push(0x07);
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'a');
    hand.push(0x01);
    hand.extend_from_slice(&1i64.to_le_bytes());
    assert!(decode_state(&hand).is_ok(), "a well-formed map must decode");
}

#[test]
fn a_corpus_that_is_not_a_corpus_is_refused() {
    assert!(matches!(
        parse_corpus_json("{}"),
        Err(CorpusError::Shape(_)) | Err(CorpusError::WrongFormat(_))
    ));
    assert!(matches!(
        parse_corpus_json("[]"),
        Err(CorpusError::Shape(_))
    ));
}
