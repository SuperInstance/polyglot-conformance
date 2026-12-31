# polyglot-conformance 0.1.0 — Stage 1 RESULTS

PRE-REGISTRATION NOTE: the kill below was written into this file BEFORE any
test was run, BEFORE any implementation compiled, and BEFORE a single golden
value was computed. It is never re-tuned. Measured sections are appended after
the fact and labelled `[measured]`; the kill statement itself is frozen.

## The pre-registered kill (FROZEN — written before testing)

**Kill:** the state hash is a faithful identity. Concretely, three properties,
each with a constructible failure mode:

1. **TAMPER DETECTION.** A single-bit mutation of any identity-bearing field
   MUST change the state hash. Sweep many bit positions: every bit of every
   leaf value of every identity field, plus a structural sweep.
2. **REPRESENTATION INDEPENDENCE.** Two semantically-identical states
   presented with different internal representation or ordering MUST
   canonicalize to the SAME bytes and the SAME hash.
3. **DETERMINISM AND ROUND TRIP.** The canonical encoding is deterministic
   (two runs are byte-identical) and round-trips: `decode(encode(s)) == s`.

**Negative controls (constructible, deterministic):**

- **N1 — PRECISE SCOPE.** A change to a field that is explicitly marked
  *context* (outside the identity) MUST NOT change the identity hash. If a
  context field leaks into the identity, the identity is not scoped and the
  kill's central claim ("this hash identifies the subject") is false.
- **N2 — INTEGER-ONLY IDENTITY PATH.** A floating-point value is REFUSED from
  the identity path; it is never silently coerced, quantized, or hashed. The
  only way a float can enter is through a number literal (JSON has one number
  type), so the refusal must fire at ingestion.

**Required outcome (the kill fires):**

- Every single-bit mutant of every leaf of every identity field either
  (a) decodes to a state whose state hash differs from the original, or
  (b) is REFUSED by the canonicalizer (detected even earlier). The number of
  survivors — mutants that keep the original hash — MUST be zero.
- Semantically distinct states that a naive length-ambiguous encoding would
  collide (name/value boundary, type confusion, list-vs-set) MUST produce
  different canonical bytes and different hashes.
- The same logical state built through two different code paths (a builder
  with unordered collections, and a parsed state description whose key order
  differs) MUST produce byte-identical canonical bytes and byte-identical
  hashes.
- `decode(encode(s)) == s` for every corpus state and for the adversarial
  states.
- Two runs of the corpus emitter produce byte-identical files.

**Failure condition (kill does NOT fire):** any mutant that keeps the original
state hash; any pair of semantically distinct states that share canonical
bytes; any pair of semantically identical states that differ in canonical
bytes or hash; any non-round-tripping state; any non-deterministic emission.

**Companion requirements (also frozen):**

- The canonical encoding is **integer-only**: no floating-point value can
  reach it, and the refusal is a named, firing error.
- The canonical encoding is **strictly decodable**: only canonical bytes are
  accepted; a non-canonical encoding (unsorted fields, duplicate set
  elements, non-minimal integers) is REJECTED rather than silently
  normalised.
- The identity is **scoped precisely**: context fields are neither encoded
  nor hashed, and the corpus does not carry them.
- The conformance corpus is **emitted deterministically** by this crate and
  shipped as a file; the shipped file and the emitted file are byte-identical.

## The conformance corpus contract (frozen in outline)

The corpus is the artifact other-language implementations consume. It is a
JSON document in a documented strict subset. Each vector carries:

| field | meaning |
|---|---|
| `id` | stable ASCII vector name |
| `subject` | hex of the opaque subject identifier bytes |
| `identity` | the identity-bearing fields, as a state description |
| `canonical` | hex of the canonical identity bytes — the thing to reproduce |
| `state_hash` | hex of the 32-byte state hash over those bytes |

A conforming implementation in any language must, for every vector: build
the state from `subject` + `identity`, produce the same `canonical` bytes,
and produce the same `state_hash`. The corpus also carries a `root`: a
SHA-256 over the ordered vectors, so a leg can check it has the right corpus
with one comparison.

The wire format, the ordering rules, the integer rules, the ASCII rules and
the domain separation are specified in `docs/CONFORMANCE-CONTRACT.md`.

## Composition (not duplication)

- `honest-core 0.1.2` (by version): `Sha256`, `Digest`, and
  `sha256::hex`. The hashing primitive is theirs; this crate adds the
  canonical encoding and the contract around it, not a second SHA-256.
- `receipt-ledger 0.1.0` was examined and deliberately NOT composed in: this
  crate hashes a *state*, not a *chain*, and the ledger's mechanism (a
  domain-separated record chain with HLC timestamps and verdict payloads) has
  no role in a state identity. Composing it would have pulled
  `weight-journal` in for a hex helper that `honest-core` already provides.
- Zero third-party dependencies. `#![forbid(unsafe_code)]`,
  `#![warn(missing_docs)]`, MSRV 1.70, edition 2021, `publish = false`
  (the root gates and publishes).

## Name availability

`polyglot-conformance` verified FREE on crates.io at build time
(2026-12-30, `crates.io/api/v1/crates/polyglot-conformance` -> HTTP 404 with
a descriptive User-Agent).

## [measured] Kill result

**THE KILL FIRES.** Measured on 2026-12-30 under cargo 1.99.1 / rustc 1.99.1
and again under MSRV cargo 1.70.0 / rustc 1.70.0.

### Part 1 — tamper detection

**Leaf sweep.** Every bit of every leaf (integer, boolean, byte string, text)
of every identity field of the reference state `v1/full-agent` was flipped
in turn, and the mutated field was rebuilt into the state and re-encoded.

| measured | value |
|---|---|
| mutants generated | **1,075** |
| mutants that kept the original state hash | **0** |
| mutants refused by the identity path before they could be written | **32** (text bytes flipped out of printable ASCII) |

`tests/kill.rs::every_single_bit_mutation_of_every_identity_leaf_changes_the_state_hash`

**Byte sweep.** Every bit of the raw canonical bytes was flipped in turn.

| measured | value |
|---|---|
| single-bit changes tried | **5,208** |
| accepted by the reader | **1,852** — every one of them decoded to a *different* subject, and every one of them re-canonicalised to exactly the bytes it was given |
| rejected outright by the reader | **3,356** |
| changes that kept the subject | **0** |

`tests/kill.rs::every_single_bit_change_to_the_canonical_bytes_is_detected`

Honest reading of this number: a state hash over canonical bytes changes
when the bytes change, because SHA-256 does that for free. What the byte
sweep actually measures is the **strictness of the reader**: a lenient
reader would accept a non-canonical encoding and map it back to the original
state, and that mutation would be undetectable. Zero of 5,208 changes
survived, and 3,356 of them were refused before a hash was even computed.

**Injectivity.** Ten pairs of semantically distinct states that a careless
encoding would confuse — name and value running together, an integer against
its decimal text, a boolean against an integer, a byte string against the
text of the same bytes, a set against a list, two elements against one joined
element, an empty map against a map holding an empty map, empty text against
an absent field, a subject against a field of the same bytes, a repeated list
element against a single one — all produce different canonical bytes and
different hashes.

`tests/kill.rs::semantically_distinct_states_never_share_canonical_bytes`

One pair was **withdrawn during testing** because it was not, in fact,
semantically distinct: `{a, a}` against `{a}`. A set holds no duplicates, so
those two states are the same state, and the contract says so. It was
replaced with the list counterpart, where the repetition *is* meaningful.
The contract does not distinguish these two cases by accident; the
distinction is stated in `docs/CONFORMANCE-CONTRACT.md` §3.2.

### Part 2 — representation independence

Two representations of one logical state — one built through the API with
fields added in one order, a set written out of order with a repeated
element and a map written out of order; the other parsed from a state
description whose key order and set-element order were different — produce
**byte-identical canonical bytes and byte-identical hashes**.

`tests/kill.rs::two_representations_of_one_state_canonicalize_to_the_same_bytes`

Measured separately, and by construction:

| representation axis | measured |
|---|---|
| order fields were added in | does not reach the bytes (`tests/representation.rs::the_order_fields_were_added_in_does_not_reach_the_bytes`) |
| order set elements were written in | does not reach the bytes (`tests/representation.rs::the_order_set_elements_were_written_in_does_not_reach_the_bytes`) |
| repeated set element | does not reach the bytes (same test) |
| order map keys were written in | does not reach the bytes (`tests/representation.rs::the_order_map_keys_were_written_in_does_not_reach_the_bytes`) |
| integer written directly or parsed from a literal | does not reach the bytes (`tests/representation.rs::an_integer_written_two_ways_is_one_integer`) |
| **order of a list** | **does reach the bytes** — a list is ordered, and that order is meaning (`tests/representation.rs::the_order_of_a_list_does_reach_the_bytes`) |

### Part 3 — determinism and round trip

| requirement | measured |
|---|---|
| two encodings of one state are byte-identical | yes (`tests/determinism.rs::building_the_same_state_twice_gives_the_same_bytes`) |
| two corpus emissions are byte-identical | yes (`tests/determinism.rs::the_corpus_emits_the_same_bytes_every_time`) |
| the corpus root is stable across calls | yes (`tests/determinism.rs::the_corpus_root_is_stable`) |
| `decode(encode(s)) == s` for the reference state | yes (`tests/kill.rs::the_encoding_is_deterministic_and_round_trips`) |
| `decode(encode(s)) == s` for every corpus vector | yes (`tests/roundtrip.rs::every_corpus_vector_round_trips_through_its_own_bytes`) |
| the reader accepts only canonical bytes | yes — 12 distinct non-canonical shapes refused (`tests/roundtrip.rs`) |

Equality here is identity equality: two states are equal when their
canonical bytes match. Context fields are not consulted, because they are
not part of the identity.

### Negative controls

**N1 — the identity is scoped precisely.** A change to a context field does
**not** change the identity hash and does **not** change the canonical
bytes; a change to an identity field does change the hash.
`tests/kill.rs::a_context_field_is_outside_the_identity`

**N2 — the identity path is integer-only.** `Value::from_json_number`
refuses `"1.5"`, `"1e3"` and `"0.0"` with `FloatNotPermitted`; a state
description carrying `{"i": 1.5}` is refused by the JSON reader with the
same error. `tests/kill.rs::a_float_is_refused_from_the_identity_path`,
`tests/vacuity.rs::a_float_is_refused`

## [measured] Companion requirements

| requirement | measured | asserted in |
|---|---|---|
| the canonical encoding is integer-only | no float can enter a state; the only door refuses it | `tests/vacuity.rs::a_float_is_refused` |
| the reader is strictly canonical | non-canonical orderings, lengths, tags, magic, version, trailing bytes all refused | `tests/roundtrip.rs` |
| the identity is scoped | context fields are neither encoded nor hashed | `tests/kill.rs::a_context_field_is_outside_the_identity` |
| the corpus is emitted deterministically | the shipped file equals the emitted corpus, byte for byte | `tests/determinism.rs::the_shipped_corpus_file_is_the_emitted_corpus` |
| the corpus agrees with itself | every vector's stated bytes and hash are checked against its state; the stated root is checked against the vectors | `tests/corpus.rs` |

## [measured] The conformance corpus

Shape: a JSON document in a strict subset, emitted by this crate and shipped
as `corpus/polyglot-conformance-v1.json`.

```
{
  "format": "polyglot-conformance/corpus/v1",
  "root": "<hex: one SHA-256 over every vector, in order>",
  "vectors": [
    {
      "id": "<ascii name>",
      "subject": "<hex of the address bytes>",
      "identity": { "<field name>": <value>, ... },
      "canonical": "<hex of the canonical identity bytes>",
      "state_hash": "<hex of the 32-byte state hash>"
    }
  ]
}
```

A value in `identity` is a one-key object naming its kind: `{"i": 42}`,
`{"b": true}`, `{"x": "00ff"}`, `{"t": "hello"}`, `{"l": [...]}`, `{"e": [...]}`
(a set), `{"m": {...}}` (a map).

Seven vectors ship:

| id | what it covers |
|---|---|
| `v1/minimal` | an address and one field — the smallest state there is |
| `v1/empty-identity` | an address and no fields at all |
| `v1/full-agent` | every value kind at once, nested maps inside lists, a set with a repeated element, a 32-byte opaque anchor, a list whose order matters |
| `v1/extremes` | `i64::MIN`, `i64::MAX`, `-1`, `0` |
| `v1/empty-values` | empty text, empty bytes, empty list, empty set, empty map |
| `v1/deep-nest` | four levels of nesting, so the length prefixes matter |
| `v1/binary-subject` | an address that is not text at all (32 bytes of `0xA5`) |

A leg in any language conforms when it reproduces every vector's
`canonical` bytes and `state_hash`, and matches the `root`. The full
contract is `docs/CONFORMANCE-CONTRACT.md`.

## [measured] Golden values

Pinned from a real run on 2026-12-30. Every value in `tests/golden.rs` was
read out of a run, not written by hand.

| what | value |
|---|---|
| corpus root | `8b7bd38c8b345b58af5153ca480842f0ed78e3ef47e1e9a4bcac977486a33cce` |
| SHA-256 of the shipped corpus file | `316c9391d3d945acebccac7a5caf2cfd391575d7470c26841be90cb8f339b3f6` |

| vector | state hash |
|---|---|
| `v1/minimal` | `2ee1db29d70c116df7640e4f9f99af9cf89d3ec3f7ba443395daf22504567347` |
| `v1/empty-identity` | `5a1807d3eaffbb075b6bdb1c77d7b32d3c835aff087362bc4f542f4c38eac27f` |
| `v1/full-agent` | `610a4c948b8afd671afa652e0e883201669fb88fc2733db58805a0ac05d7701b` |
| `v1/extremes` | `2e0375dc6cbdfe47bb69b96ef444ca8b6b6b11ee4fcf2a505b94972b7d1ed76a` |
| `v1/empty-values` | `3d6f68eef2f23de3f67a7a484a24dbddc02352aa3e6ad6b83872f5a05408a8a6` |
| `v1/deep-nest` | `5550de4741079deacaffc0214792748e3e0a4fd5593b24ac0a15277072bd55cc` |
| `v1/binary-subject` | `7ccabc3ca049269113e3568aea27b99a1c9ef69c19e2605e845681f632a8269c` |

The canonical bytes of every vector are pinned as well, in
`tests/golden.rs::every_vector_is_pinned`. The minimal vector's bytes are
also spelled out **by hand**, byte by byte, in
`tests/golden.rs::the_hash_of_the_minimal_vector_is_what_the_contract_says`,
so that the format can be checked against a calculator and not only against
this crate.

## [measured] Test counts

`cargo test` (stable: cargo 1.99.1 / rustc 1.99.1) — **53 tests, 0 failed,
0 ignored**:

| target | tests |
|---|---|
| `src/lib.rs` unit tests | 0 |
| `tests/corpus.rs` | 7 |
| `tests/determinism.rs` | 6 |
| `tests/golden.rs` | 4 |
| `tests/kill.rs` | 8 |
| `tests/representation.rs` | 7 |
| `tests/roundtrip.rs` | 6 |
| `tests/vacuity.rs` | 12 |
| doctests (`src/lib.rs` example, `src/value.rs` example, `README.md`) | 3 |
| **total** | **53** |

The same 53 pass under MSRV cargo 1.70.0 / rustc 1.70.0.

## [measured] Vacuity audit

Every shipped constraint names a constructible failure mode and a firing
test.

| constraint | constructible failure mode | firing test |
|---|---|---|
| text must be printable ASCII | `Value::text("café")` -> `Err(NonAsciiText)` | `tests/vacuity.rs::text_outside_printable_ascii_is_refused` |
| a float cannot enter the identity path | `Value::from_json_number("1.5")` -> `Err(FloatNotPermitted)` | `tests/vacuity.rs::a_float_is_refused` |
| a float cannot enter through a description | `{"i": 1.5}` -> `Err(JsonError::Integer(FloatNotPermitted))` | `tests/vacuity.rs::a_description_with_a_float_is_refused` |
| an integer literal must be canonical | `Value::from_json_number("007")` -> `Err(NonCanonicalInteger)` | `tests/vacuity.rs::a_number_that_is_not_canonical_is_refused` |
| an integer must fit 64 bits | `Value::from_json_number("9223372036854775808")` -> `Err(IntegerOutOfRange)` | `tests/vacuity.rs::an_integer_outside_the_identity_width_is_refused` |
| a map key must be unique | `Value::map(vec![("a", ..), ("a", ..)])` -> `Err(DuplicateKey)` | `tests/vacuity.rs::a_map_with_a_bad_key_is_refused` |
| a map key must be present | `Value::map(vec![("", ..)])` -> `Err(EmptyName)` | `tests/vacuity.rs::a_map_with_a_bad_key_is_refused` |
| a map key must be printable ASCII | `Value::map(vec![("café", ..)])` -> `Err(NonAsciiText)` | `tests/vacuity.rs::a_map_with_a_bad_key_is_refused` |
| a field name must be present | `FieldMap::insert("", ..)` -> `Err(EmptyName)` | `tests/vacuity.rs::a_field_with_a_bad_name_is_refused` |
| a field name must be printable ASCII | `FieldMap::insert("café", ..)` -> `Err(NonAsciiText)` | `tests/vacuity.rs::a_field_with_a_bad_name_is_refused` |
| a field name must be unique | `FieldMap::insert("good", ..)` twice -> `Err(DuplicateField)` | `tests/vacuity.rs::a_field_with_a_bad_name_is_refused` |
| a subject must have an address | `SubjectState::new(vec![])` -> `Err(EmptySubject)` | `tests/vacuity.rs::a_subject_with_no_address_is_refused` |
| the description must be well-formed JSON | `json::parse("{")` -> `Err(Malformed)` | `tests/vacuity.rs::a_description_that_is_not_json_is_refused` |
| an object must not repeat a key | `json::parse("{\"a\":1,\"a\":2}")` -> `Err(Malformed)` | `tests/vacuity.rs::a_description_that_is_not_json_is_refused` |
| the reader refuses a wrong magic | flipped magic byte -> `Err(BadMagic)` | `tests/vacuity.rs::every_reader_fault_has_a_built_failure` |
| the reader refuses an unknown version | version byte 9 -> `Err(UnsupportedVersion)` | `tests/vacuity.rs::every_reader_fault_has_a_built_failure` |
| the reader refuses a short byte string | truncated -> `Err(Truncated)` | `tests/vacuity.rs::every_reader_fault_has_a_built_failure` |
| the reader refuses trailing bytes | one extra byte -> `Err(TrailingBytes)` | `tests/vacuity.rs::every_reader_fault_has_a_built_failure` |
| the reader refuses an unknown tag | tag `0xEE` -> `Err(BadTag(0xEE))` | `tests/vacuity.rs::every_reader_fault_has_a_built_failure` |
| the reader refuses an impossible length | `u64::MAX` length -> `Err(LengthOverflow)` | `tests/vacuity.rs::every_reader_fault_has_a_built_failure` |
| the reader refuses an empty address | zero-length subject -> `Err(EmptySubject)` | `tests/roundtrip.rs::bytes_that_are_not_a_canonical_encoding_are_refused` |
| the reader refuses an empty field name | zero-length name -> `Err(EmptyName)` | `tests/roundtrip.rs::bytes_that_are_not_a_canonical_encoding_are_refused` |
| the reader refuses non-ASCII text | text byte `0xE9` -> `Err(NonAsciiText)` | `tests/roundtrip.rs::text_outside_printable_ascii_is_refused` |
| the reader refuses unsorted names | fields `b`, `a` -> `Err(UnorderedNames)` | `tests/roundtrip.rs::a_non_canonical_ordering_is_refused_rather_than_normalised` |
| the reader refuses a repeated name | fields `a`, `a` -> `Err(UnorderedNames)` | `tests/roundtrip.rs::a_non_canonical_ordering_is_refused_rather_than_normalised` |
| the reader refuses unsorted set elements | set `b`, `a` -> `Err(UnorderedSetElements)` | `tests/roundtrip.rs::a_non_canonical_ordering_is_refused_rather_than_normalised` |
| the reader refuses unsorted map keys | keys `b`, `a` -> `Err(UnorderedMapKeys)` | `tests/roundtrip.rs::a_non_canonical_ordering_is_refused_rather_than_normalised` |
| the reader refuses a non-boolean byte | bool byte `0x07` -> `Err(BadTag(0x02))` | `tests/roundtrip.rs::a_boolean_byte_that_is_not_zero_or_one_is_refused` |
| the corpus reader refuses an unknown format | format `.../v99` -> `Err(WrongFormat)` | `tests/corpus.rs::a_corpus_with_the_wrong_format_is_refused` |
| the corpus reader refuses a root that does not match its vectors | zeroed root -> `Err(RootMismatch)` | `tests/corpus.rs::a_corpus_whose_root_does_not_match_its_vectors_is_refused` |
| the corpus reader refuses an inconsistent vector | one vector's bytes changed -> `Err(VectorMismatch)` | `tests/corpus.rs::a_vector_whose_bytes_do_not_match_its_state_is_refused` |
| the corpus reader refuses a document that is not a corpus | `"{}"` -> `Err(Shape)` | `tests/vacuity.rs::a_corpus_that_is_not_a_corpus_is_refused` |
| context fields stay outside the identity | a changed context field does not move the hash | `tests/kill.rs::a_context_field_is_outside_the_identity` |
| the shipped corpus must equal the emitted corpus | the two texts compared | `tests/determinism.rs::the_shipped_corpus_file_is_the_emitted_corpus` |

Declared unreachable through this crate's public API — named in the code
with a `DECLARED UNREACHABLE` comment, and never left silently absent:

| fault | why it cannot be constructed | how it is labelled |
|---|---|---|
| `decode.rs`, text branch: `Value::text` returning `Err` | the byte range was checked immediately before, so the constructor cannot refuse | `DECLARED UNREACHABLE` comment at the arm; `tests/vacuity.rs::the_duplicate_key_arm_of_the_map_reader_is_declared_unreachable` pins the neighbouring arm that can fire |
| `decode.rs`, map branch: `DuplicateKey` / `EmptyName` / other | the keys were checked for emptiness, printable ASCII and strict ascent before the constructor was called | `DECLARED UNREACHABLE` comment at the arms |
| `description.rs`, the `"t"` tag: `Value::text` returning `Err` | the JSON reader refuses text outside printable ASCII before the value is built | `DECLARED UNREACHABLE` comment at the arm |
| `description.rs`, the `"m"` tag: `Value::map` returning `Err` | the JSON reader refuses an object that repeats a key before the map is built | `DECLARED UNREACHABLE` comment at the arm |
| `encode.rs`, `hex`: the `Err` arm of `from_utf8` | `honest-core`'s hex is lower-case ASCII by construction | `DECLARED UNREACHABLE` comment at the arm |

## [measured] Gates

| gate | command | result |
|---|---|---|
| tests (stable) | `cargo test` | PASS — 53 tests, 0 failed |
| tests (MSRV) | `cargo +1.70.0 test` | PASS — 53 tests, 0 failed |
| lock integrity | `Cargo.lock` moved aside for the MSRV run, then restored | PASS — sha256 `ed7de313e68ad1a39d1755300b7aa7cc3df8a09e8eda941fc74042ae19c964b7` BEFORE == AFTER (byte-identical). The lock cargo 1.70.0 generated on its own is a version-3 lock and was set aside; the version-4 lock was restored unchanged. |
| clippy (stable) | `cargo clippy --all-targets -- -D warnings` | PASS — 0 warnings |
| clippy (CI drift) | `cargo +1.101.0 clippy --all-targets -- -D warnings` | PASS — 0 warnings |
| formatting | `cargo fmt --check` | PASS — no diff |
| packaging | `cargo package --list` | PASS — the corpus file, the contract document and both licences are inside the package |

Toolchains: stable cargo 1.99.1 / rustc 1.99.1; MSRV cargo 1.70.0 / rustc
1.70.0; drift cargo 1.101.0 / clippy 0.1.101.

## [proved]

- The canonical encoding is injective on the states this crate can express:
  two semantically distinct states never share canonical bytes, and no
  single-bit change to the bytes of a state is silently absorbed.
- The encoding is deterministic and total on its domain: the same state
  always produces the same bytes, and every state round-trips through them.
- The reader accepts exactly the canonical encodings. Every non-canonical
  shape this crate can name is refused with a named fault.
- The identity path cannot carry a floating-point value, and the refusal
  fires on a constructible input.
- The identity is scoped exactly: context fields cannot reach the hash.

## [design]

- The integer width is 64 bits, the text alphabet is printable ASCII, and
  the domain separators are fixed constants. These are choices, not
  findings; they are argued in `docs/CONFORMANCE-CONTRACT.md` and in
  DISCOVERY.md §3.6.
- The corpus carries a state *description* alongside the expected bytes, so
  that another implementation can be tested on its writer rather than only
  on its reader.

## [inferred]

- That a TypeScript, C or WebAssembly implementation built to this contract
  will reproduce the corpus. Nothing in this crate measured that; the
  contract and the corpus are written so that it is possible, and the
  substrate-specific notes in the contract are reasoning, not evidence.
- That the encoding is small enough to be cheap. The full-agent vector is
  651 bytes of canonical encoding for eleven identity fields; there is no
  size measurement beyond that one number.

## [unverified]

- **Cross-language parity.** No other-language implementation exists yet.
  The corpus is the contract; parity is stage two and is not claimed.
- **GPU agreement.** The integer-determinism claim is not exercised here.
  The canonical bytes are integer-only and platform-independent by
  construction, but nothing has computed this state hash on a GPU. That
  experiment is now well-posed and is named in DISCOVERY.md §2.
- **Unicode handling.** Non-ASCII text is refused rather than normalised, so
  nothing here says what a contract *with* normalisation would do. The
  decision to refuse is a decision, and the alternative was not evaluated
  against a real multi-language corpus.
- **Scale.** Seven vectors and a state of eleven fields. Nothing here
  measures how the encoding behaves for a state with thousands of fields.

## What this does NOT prove / do

- It does not prove that two states with the same hash are the same
  *subject* in any philosophical sense. It proves they are the same
  subject *under this contract*: the same address and the same identity
  fields, written down the same way. What a field *means* is outside the
  contract, and two substrates that disagree about what a field means will
  produce different bytes — correctly.
- It does not decide what belongs in a state. The crate encodes a state; it
  does not derive one.
- It does not hash a chain of events. A chain is a different artifact with
  a different mechanism, and `receipt-ledger` already owns it.
- It does not implement the other languages, and it makes no claim about
  them.
- It does not normalise text, and it refuses text that would need it.
- It does not define an encoding for context fields. They are outside the
  bytes, and therefore outside any full-state verification.
- The vacuity audit covers this crate's own constraints. It says nothing
  about constraints in other crates.

## 0.1.1 — contract defects, refusal vectors, size ceiling

This section records the 0.1.1 fix. The frozen kill above is unchanged.
The 0.1.0 golden root and file digest stay in the section above as the
0.1.0 pins. They are not the 0.1.1 pins.

### What changed

1. `docs/CONFORMANCE-CONTRACT.md` §5.1 no longer says a plain `JSON.parse`
   can read the corpus. `i64::MAX` is not a safe double; `JSON.parse`
   accepts a duplicate key; `JSON.parse` cannot refuse the literal `1.0`.
   A JavaScript leg must use a strict source-preserving reader: number
   literals from source text via `BigInt(literal)`, duplicate keys refused
   while reading, and any literal containing `.`, `e` or `E` refused.
2. The corpus now carries nine refusal vectors. A conforming reader must
   refuse each one with the named fault. The accepting vectors are
   unchanged.
3. The contract documents a maximum canonical state size of 16 MiB.
   wasm32 addresses at most 4 GiB. The reader refuses a longer byte string
   with `StateTooLarge`.

### [measured] Refusal vectors

`tests/refusals.rs` asserts each shipped refusal is refused with the named
fault, and that every accepting vector still decodes.

| id | reader | fault |
|---|---|---|
| `refusal/non-minimal-varint` | canonical | `LengthOverflow` |
| `refusal/wrong-field-order` | canonical | `UnorderedNames` |
| `refusal/duplicate-field` | canonical | `UnorderedNames` |
| `refusal/duplicate-json-key` | json | `Malformed` |
| `refusal/duplicate-map-key` | canonical | `UnorderedMapKeys` |
| `refusal/float-literal` | json | `FloatNotPermitted` |
| `refusal/trailing-bytes` | canonical | `TrailingBytes` |
| `refusal/unordered-set` | canonical | `UnorderedSetElements` |
| `refusal/unordered-map` | canonical | `UnorderedMapKeys` |

The non-minimal-varint input writes the subject length as LEB128 `8a 00`
where the eight-byte little-endian length belongs. PCON1 has no varint
length. The strict reader refuses that byte string; it does not accept a
second length encoding.

### [measured] 0.1.1 golden values

Pinned from the regenerated corpus on 2026-12-30. The accepting vectors'
canonical bytes and state hashes are the same seven values pinned above.
The root moved because the root now covers the refusal vectors as well.

| what | value |
|---|---|
| corpus root | `8feaadb070b10cfb4dead87974be22e4f8f649f06a8b74e8efc998064759230a` |
| SHA-256 of the shipped corpus file | `0b37d8434dbeaf9443561b8bee3cc7938541702945095ffc355369b8b54304f2` |
| accepting vectors | 7 |
| refusal vectors | 9 |
| maximum canonical state size | 16 MiB |

Two emissions of the corpus were byte-identical, and the shipped file
equals the emitted file.

### [measured] Cross-language parity

`research/nightshift/DETERMINISM-ISLAND-CROSS-SUBSTRATE.md` measured the
0.1.0 identity path on three substrates: Rust native x86_64, the same
crate compiled to `wasm32-unknown-unknown` and run in V8, and an
independent JavaScript leg written from the contract. All three reproduced
the seven accepting vectors, the 0.1.0 root, and the 0.1.0 corpus-file
digest, and all three agreed on a 16-case refusal battery.

Cross-language parity is therefore **[measured]** for Rust ↔ JavaScript
and Rust ↔ wasm32, on that 0.1.0 corpus. This 0.1.1 write did not re-run
the JavaScript leg or the wasm32 leg. The new refusal vectors and the new
root are pinned here for the next substrate run. GPU agreement stays
unverified.

### [measured] 0.1.1 test counts

`cargo test` (stable: cargo 1.99.1 / rustc 1.99.1) — **57 tests, 0 failed,
0 ignored**:

| target | tests |
|---|---|
| `src/lib.rs` unit tests | 0 |
| `tests/corpus.rs` | 7 |
| `tests/determinism.rs` | 6 |
| `tests/golden.rs` | 4 |
| `tests/kill.rs` | 8 |
| `tests/refusals.rs` | 4 |
| `tests/representation.rs` | 7 |
| `tests/roundtrip.rs` | 6 |
| `tests/vacuity.rs` | 12 |
| doctests | 3 |
| **total** | **57** |

The same 57 pass under MSRV cargo 1.70.0.

### [measured] 0.1.1 gates

| gate | command | result |
|---|---|---|
| tests (stable) | `cargo test --offline --locked` | PASS — 57 tests, 0 failed |
| tests (MSRV) | `cargo +1.70.0 test --offline` | PASS — 57 tests, 0 failed |
| lock integrity | `Cargo.lock` moved aside for the MSRV run, then restored | PASS — sha256 `68080f69b6fad776b8fa1528fda4c8847e4dddbf16d0c2c90f9615a0490b5273` BEFORE == AFTER |
| clippy (stable) | `cargo clippy --offline --locked --all-targets -- -D warnings` | PASS — 0 warnings |
| clippy (CI drift) | `cargo +1.101.0 clippy --offline --locked --all-targets -- -D warnings` | PASS — 0 warnings |
| formatting | `cargo fmt --check` | PASS — no diff |

This write did not publish the crate.