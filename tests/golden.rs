//! The pinned values.
//!
//! Every number here was read out of a real run, never written by hand. If
//! the encoding, the corpus or the state hash changes, one of these moves,
//! and that is the point: the change should be visible, not silent.

use polyglot_conformance::corpus::{corpus, corpus_root_hex, CORPUS_FILE};
use polyglot_conformance::Sha256;

/// The corpus root, pinned.
const CORPUS_ROOT: &str = "8feaadb070b10cfb4dead87974be22e4f8f649f06a8b74e8efc998064759230a";

/// The SHA-256 of the shipped corpus file, pinned.
const CORPUS_FILE_SHA256: &str = "0b37d8434dbeaf9443561b8bee3cc7938541702945095ffc355369b8b54304f2";

/// (id, subject hex, canonical hex, state hash hex), pinned.
const VECTORS: &[(&str, &str, &str, &str)] = &[
    (
        "v1/minimal",
        "6167656e742d30303031",
        "50434f4e31010a000000000000006167656e742d30303031010000000000000004000000000000006d6f646504040000000000000069646c65",
        "2ee1db29d70c116df7640e4f9f99af9cf89d3ec3f7ba443395daf22504567347",
    ),
    (
        "v1/empty-identity",
        "6167656e742d656d707479",
        "50434f4e31010b000000000000006167656e742d656d7074790000000000000000",
        "5a1807d3eaffbb075b6bdb1c77d7b32d3c835aff087362bc4f542f4c38eac27f",
    ),
    (
        "v1/full-agent",
        "6167656e742d30303432",
        "50434f4e31010a000000000000006167656e742d303034320b00000000000000060000000000000061637469766502010600000000000000616e63686f72032000000000000000000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f060000000000000062756467657407020000000000000007000000000000006372656469747301e80300000000000005000000000000007370656e7401fa000000000000000c000000000000006361706162696c69746965730603000000000000000404000000000000007265616404050000000000000077726974650407000000000000006f6273657276650800000000000000636f756e74657273070300000000000000080000000000000072656365697074730180000000000000000700000000000000726566756e647301000000000000000008000000000000007265667573616c73010300000000000000050000000000000065706f63680107000000000000000500000000000000666c616773070200000000000000070000000000000061756469746564020105000000000000006d75746564020004000000000000006d6f646504060000000000000061637469766506000000000000006e657374656407010000000000000008000000000000006368696c6472656e0502000000000000000702000000000000000200000000000000696404010000000000000078010000000000000077010100000000000000070200000000000000020000000000000069640401000000000000007901000000000000007701020000000000000005000000000000007065657273050200000000000000040100000000000000620401000000000000006104000000000000007469636b010068e5cf8b010000",
        "610a4c948b8afd671afa652e0e883201669fb88fc2733db58805a0ac05d7701b",
    ),
    (
        "v1/extremes",
        "6167656e742d65787472656d65",
        "50434f4e31010d000000000000006167656e742d65787472656d65040000000000000003000000000000006d617801ffffffffffffff7f03000000000000006d696e01000000000000008007000000000000006e65675f6f6e6501ffffffffffffffff04000000000000007a65726f010000000000000000",
        "2e0375dc6cbdfe47bb69b96ef444ca8b6b6b11ee4fcf2a505b94972b7d1ed76a",
    ),
    (
        "v1/empty-values",
        "6167656e742d626c616e6b",
        "50434f4e31010b000000000000006167656e742d626c616e6b050000000000000001000000000000006203000000000000000001000000000000006506000000000000000001000000000000006c05000000000000000001000000000000006d070000000000000000010000000000000074040000000000000000",
        "3d6f68eef2f23de3f67a7a484a24dbddc02352aa3e6ad6b83872f5a05408a8a6",
    ),
    (
        "v1/deep-nest",
        "6167656e742d64656570",
        "50434f4e31010a000000000000006167656e742d64656570010000000000000002000000000000006c3007010000000000000002000000000000006c3107010000000000000002000000000000006c32070100000000000000010000000000000076010700000000000000",
        "5550de4741079deacaffc0214792748e3e0a4fd5593b24ac0a15277072bd55cc",
    ),
    (
        "v1/binary-subject",
        "a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5",
        "50434f4e31012000000000000000a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5010000000000000004000000000000006b696e640404000000000000006e6f6465",
        "7ccabc3ca049269113e3568aea27b99a1c9ef69c19e2605e845681f632a8269c",
    ),
];
#[test]
fn the_corpus_root_is_pinned() {
    assert_eq!(corpus_root_hex(), CORPUS_ROOT);
}

#[test]
fn the_shipped_corpus_file_has_a_pinned_digest() {
    let digest = Sha256::digest_parts(&[CORPUS_FILE.as_bytes()]);
    let hex = polyglot_conformance::hex(&digest);
    assert_eq!(hex, CORPUS_FILE_SHA256);
}

#[test]
fn every_vector_is_pinned() {
    let built = corpus();
    assert_eq!(built.len(), VECTORS.len(), "the corpus changed size");
    for (made, (id, subject, canonical, state_hash)) in built.iter().zip(VECTORS.iter()) {
        assert_eq!(made.id(), *id, "a vector was renamed");
        assert_eq!(
            polyglot_conformance::hex_bytes(made.state().subject()),
            *subject,
            "vector {id} changed its subject"
        );
        assert_eq!(
            made.canonical_hex(),
            *canonical,
            "vector {id} changed its bytes"
        );
        assert_eq!(
            made.state_hash_hex(),
            *state_hash,
            "vector {id} changed its state hash"
        );
    }
}

#[test]
fn the_hash_of_the_minimal_vector_is_what_the_contract_says() {
    // Spelled out by hand, so that the format can be checked with a
    // calculator and not only with this crate.
    //
    //   "PCON1" | 0x01 | len("agent-0001")=10 | "agent-0001"
    //          | count=1
    //          | len("mode")=4 | "mode" | 0x04 | len("idle")=4 | "idle"
    let expected: Vec<u8> = vec![
        b'P', b'C', b'O', b'N', b'1', 0x01, 10, 0, 0, 0, 0, 0, 0, 0, b'a', b'g', b'e', b'n', b't',
        b'-', b'0', b'0', b'0', b'1', 1, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, b'm', b'o',
        b'd', b'e', 0x04, 4, 0, 0, 0, 0, 0, 0, 0, b'i', b'd', b'l', b'e',
    ];
    let built = corpus()
        .iter()
        .find(|v| v.id() == "v1/minimal")
        .expect("the corpus has a minimal vector");
    assert_eq!(built.canonical_bytes(), expected);
}
