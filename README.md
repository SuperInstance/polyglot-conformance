# polyglot-conformance

Two programs can behave exactly the same and still be two different things.
Or they can be one thing reached two ways: the same subject running in Rust
and in TypeScript, the same subject moved onto a GPU, the same subject
restored from a backup onto a different machine.

Nothing about behaviour settles which case you are in. What settles it is an
**identity**: one byte string that means the same thing to every
implementation, and that every implementation computes the same way.

`polyglot-conformance` is that identity, written down once, so that two
systems in two languages can look at each other and say "yes, this is the
same subject" — and mean it.

## What it gives you

- **A canonical encoding.** A subject's state becomes bytes by a rule with no
  choices left in it: fields in a fixed order, integers of a fixed width,
  every length written down, collections ordered by their own bytes.
- **A state hash.** SHA-256 over those bytes, domain-separated, so two
  systems can compare a single 32-byte value and know whether they are
  talking about the same subject.
- **A conformance corpus.** Golden vectors that an implementation in another
  language has to reproduce byte-for-byte before it may claim two states are
  the same subject.

## Example

```rust
use polyglot_conformance::{SubjectState, Value};

fn main() {
    let mut state = SubjectState::new(b"agent-0001".to_vec()).unwrap();
    state.identity_mut().insert("tick", Value::int(42)).unwrap();
    state
        .identity_mut()
        .insert("mode", Value::text("active").unwrap())
        .unwrap();

    // The bytes every language must reproduce, byte for byte.
    let bytes = state.canonical_bytes();
    let hash = state.state_hash();
    assert_eq!(bytes.len(), 80);

    // The same subject, built in a different order, is the same subject.
    let mut other = SubjectState::new(b"agent-0001".to_vec()).unwrap();
    other
        .identity_mut()
        .insert("mode", Value::text("active").unwrap())
        .unwrap();
    other.identity_mut().insert("tick", Value::int(42)).unwrap();

    assert_eq!(other.canonical_bytes(), bytes);
    assert_eq!(other.state_hash(), hash);
}
```

## The rules, briefly

- **Integer-only.** No floating-point value can enter an identity. Where a
  language has just one number type — JSON does — a fractional or exponent
  literal is refused rather than rounded. A float that is silently rounded
  is a subject that changes identity when it moves between substrates.
- **Text is printable ASCII.** There is no Unicode normalisation hidden
  behind that, because a half-implemented normalisation is worse than none:
  "e-acute" and "e" plus a combining accent are two different byte strings,
  and this crate refuses both rather than guessing which one you meant.
- **Ordering is defined, not inherited.** A set is written in the order of
  its own encoded elements. A map is written in the order of its keys. Two
  states that differ only in how their collections happened to be iterated
  produce identical bytes.
- **Only canonical bytes are accepted.** The reader refuses anything the
  writer would not have produced. A state has exactly one legal byte string,
  so two states can never mean different things and share bytes.
- **The identity is scoped.** Fields you mark as context are neither encoded
  nor hashed. An identity that quietly swallows a field you thought was
  decorative is an identity whose scope nobody can state.

## Using it from another language

The contract is [`docs/CONFORMANCE-CONTRACT.md`](docs/CONFORMANCE-CONTRACT.md):
the byte layout, the ordering rules, the integer rules, the text rules and
the corpus file format, in enough detail to implement without reading this
crate.

The corpus is [`corpus/polyglot-conformance-v1.json`](corpus/polyglot-conformance-v1.json).
Each vector carries the state it describes and the bytes and hash that state
must produce. An implementation conforms when it reproduces every vector
byte-for-byte and matches the corpus root.

## What it does not do

- It does not decide what belongs in a state. It defines how a state that has
  been decided is written down.
- It does not hash a chain of events. It hashes a state. Those are different
  problems and different crates.
- It does not implement the other languages. The corpus is the contract; the
  implementations are a separate piece of work, and this crate makes no
  claim about them until they exist.
- It does not normalise text. It refuses text that would need it.

## Licence

MIT or Apache-2.0, at your option.