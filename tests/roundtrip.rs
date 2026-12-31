//! The reader is strict: only canonical bytes are accepted.

mod common;

use common::raw_frame;
use polyglot_conformance::corpus::corpus;
use polyglot_conformance::{decode_state, DecodeError, SubjectState, Value};

#[test]
fn every_corpus_vector_round_trips_through_its_own_bytes() {
    for vector in corpus() {
        let encoded = vector.canonical_bytes();
        let decoded = decode_state(&encoded).expect("canonical bytes decode");
        assert_eq!(
            &decoded,
            vector.state(),
            "vector {} did not round-trip",
            vector.id()
        );
        assert_eq!(decoded.canonical_bytes(), encoded);
        assert_eq!(decoded.state_hash(), vector.state_hash());
    }
}

#[test]
fn a_frame_written_by_hand_agrees_with_the_encoder() {
    // The hand-written frame in the test helper must match what the encoder
    // writes, or the strictness tests below would be testing the wrong
    // bytes.
    let value = Value::int(7);
    let mut state = SubjectState::new(b"agent-0001".to_vec()).unwrap();
    state.identity_mut().insert("v", value.clone()).unwrap();
    assert_eq!(
        raw_frame(b"agent-0001", &[("v", value)]),
        state.canonical_bytes()
    );
}

#[test]
fn bytes_that_are_not_a_canonical_encoding_are_refused() {
    let good = {
        let mut state = SubjectState::new(b"agent-0001".to_vec()).unwrap();
        state.identity_mut().insert("v", Value::int(7)).unwrap();
        state.canonical_bytes()
    };

    // Wrong magic.
    let mut bad = good.clone();
    bad[0] = b'X';
    assert_eq!(decode_state(&bad), Err(DecodeError::BadMagic));

    // Unsupported version.
    let mut bad = good.clone();
    bad[5] = 9;
    assert_eq!(decode_state(&bad), Err(DecodeError::UnsupportedVersion));

    // Truncated.
    let bad = good[..good.len() - 1].to_vec();
    assert_eq!(decode_state(&bad), Err(DecodeError::Truncated));

    // Bytes after the last field.
    let mut bad = good.clone();
    bad.push(0);
    assert_eq!(decode_state(&bad), Err(DecodeError::TrailingBytes));

    // An unknown value tag.
    let mut bad = good.clone();
    let tag_at = good.len() - 9;
    bad[tag_at] = 0xEE;
    assert_eq!(decode_state(&bad), Err(DecodeError::BadTag(0xEE)));

    // A length that does not fit.
    let mut bad = good.clone();
    bad[6..14].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(decode_state(&bad), Err(DecodeError::LengthOverflow));

    // An empty subject.
    let bad = raw_frame(b"", &[("v", Value::int(7))]);
    assert_eq!(decode_state(&bad), Err(DecodeError::EmptySubject));

    // An empty field name.
    let bad = raw_frame(b"agent-0001", &[("", Value::int(7))]);
    assert_eq!(decode_state(&bad), Err(DecodeError::EmptyName));
}

#[test]
fn a_non_canonical_ordering_is_refused_rather_than_normalised() {
    let value = Value::int(7);

    // Fields out of ascending order.
    let bad = raw_frame(b"agent-0001", &[("b", value.clone()), ("a", value.clone())]);
    assert_eq!(decode_state(&bad), Err(DecodeError::UnorderedNames));

    // The same field twice.
    let bad = raw_frame(b"agent-0001", &[("a", value.clone()), ("a", value.clone())]);
    assert_eq!(decode_state(&bad), Err(DecodeError::UnorderedNames));

    // Set elements out of ascending order. The frame is written by hand so
    // that the elements are in the wrong order, which the encoder would
    // never produce.
    let mut hand = Vec::new();
    hand.extend_from_slice(b"PCON1");
    hand.push(1);
    hand.extend_from_slice(&(10u64).to_le_bytes());
    hand.extend_from_slice(b"agent-0001");
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b's');
    hand.push(0x06); // set
    hand.extend_from_slice(&2u64.to_le_bytes());
    hand.push(0x04); // text
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'b');
    hand.push(0x04); // text
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'a');
    assert_eq!(decode_state(&hand), Err(DecodeError::UnorderedSetElements));

    // Map keys out of ascending order.
    let mut hand = Vec::new();
    hand.extend_from_slice(b"PCON1");
    hand.push(1);
    hand.extend_from_slice(&(10u64).to_le_bytes());
    hand.extend_from_slice(b"agent-0001");
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'm');
    hand.push(0x07); // map
    hand.extend_from_slice(&2u64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'b');
    hand.push(0x01);
    hand.extend_from_slice(&1i64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'a');
    hand.push(0x01);
    hand.extend_from_slice(&2i64.to_le_bytes());
    assert_eq!(decode_state(&hand), Err(DecodeError::UnorderedMapKeys));
}

#[test]
fn text_outside_printable_ascii_is_refused() {
    // The value is framed by hand so that a non-ASCII byte reaches the
    // reader: the constructors would never let it that far.
    let mut hand = Vec::new();
    hand.extend_from_slice(b"PCON1");
    hand.push(1);
    hand.extend_from_slice(&(10u64).to_le_bytes());
    hand.extend_from_slice(b"agent-0001");
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b't');
    hand.push(0x04); // text
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(0xE9); // e-acute as one byte: not ASCII
    assert_eq!(decode_state(&hand), Err(DecodeError::NonAsciiText));
}

#[test]
fn a_boolean_byte_that_is_not_zero_or_one_is_refused() {
    let mut hand = Vec::new();
    hand.extend_from_slice(b"PCON1");
    hand.push(1);
    hand.extend_from_slice(&(10u64).to_le_bytes());
    hand.extend_from_slice(b"agent-0001");
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.extend_from_slice(&1u64.to_le_bytes());
    hand.push(b'f');
    hand.push(0x02); // bool
    hand.push(0x07); // not a boolean
    assert_eq!(decode_state(&hand), Err(DecodeError::BadTag(0x02)));
}
