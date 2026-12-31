# The polyglot conformance contract, version 1

This document is the contract. An implementation in any language conforms to
this contract when it reproduces the conformance corpus byte-for-byte.

Everything here is normative. Where the contract refuses something, it says
so; where it leaves a choice, it does not — a choice in a contract is a
place where two implementations can disagree, and disagreeing about identity
is the whole failure this crate exists to prevent.

## 1. Vocabulary

| term | meaning |
|---|---|
| **subject** | the thing being identified. It has an address. |
| **address** | the subject's identifier: an opaque byte string, compared exactly, never interpreted. |
| **identity** | the set of named fields that make this subject this subject. These are encoded and hashed. |
| **context** | named fields that are *not* part of the identity. They are not encoded and not hashed. Their content is outside this contract. |
| **field** | a name and a value. Names are printable ASCII and non-empty. |
| **state hash** | SHA-256 over the canonical bytes, domain-separated. |

A state is: an address, a set of identity fields, a set of context fields.

## 2. The state hash

```
state_hash = SHA-256( "polyglot-conformance/state/v1" || canonical_bytes )
```

The domain separator is 30 bytes of ASCII and is mixed in *before* the
canonical bytes. It keeps a state hash from ever being the same value as
another hash over the same bytes.

`SHA-256` is FIPS 180-4 SHA-256, over the byte string as written. No
normalisation of the input beyond what the canonical encoding already
specifies.

## 3. The canonical encoding

All lengths are unsigned 64-bit integers, little-endian.

```
canonical_bytes := MAGIC VERSION SUBJECT FIELD_COUNT ( FIELD )*

MAGIC       := "PCON1"                                  (5 bytes)
VERSION     := 0x01                                     (1 byte)
SUBJECT     := u64le LEN  BYTES
FIELD_COUNT := u64le
FIELD       := u64le NAME_LEN  NAME_BYTES  VALUE
```

`SUBJECT` is the address: its length is non-zero, and its bytes are
whatever the substrate agreed on.

`FIELD_COUNT` is the number of identity fields. Context fields are not
counted, not encoded and not present anywhere in the output.

`NAME_BYTES` is the field name, printable ASCII (`0x20`..`0x7E`) and
non-empty.

### 3.1 Values

```
VALUE := tag payload

0x01  INT    8 bytes, little-endian two's complement, signed 64-bit
0x02  BOOL   1 byte: 0x00 or 0x01
0x03  BYTES  u64le LEN  BYTES
0x04  TEXT   u64le LEN  ASCII_BYTES
0x05  LIST   u64le COUNT  ( VALUE )*
0x06  SET    u64le COUNT  ( VALUE )*
0x07  MAP    u64le COUNT  ( u64le KEY_LEN  KEY_BYTES  VALUE )*
```

A value's encoding does not depend on where it sits: the same value nested
inside a field and standing alone encode to the same bytes.

### 3.2 Ordering

Three orderings are defined, and every one of them is by raw bytes:

1. **Identity fields** ascend by their name bytes.
2. **Set elements** ascend by their *encoded* bytes. A set holds no
   duplicates: a repeated element is written once. `{a, a}` and `{a}` are the
   same set.
3. **Map entries** ascend by their key bytes. A map holds no duplicate keys.

Byte order means unsigned byte comparison: `0x00` < `0x01` < ... < `0xFF`.
Because every name and key is printable ASCII, byte order and character
order agree, so no implementation has to choose between them.

A **list** is ordered, and that order is part of the meaning. `[a, b]` and
`[b, a]` are different values with different bytes.

### 3.3 Numbers

Integers are signed 64-bit. There is no other integer width: 64 bits is the
width every target substrate holds exactly, including WebAssembly 32-bit and
a JavaScript `BigInt`.

**No floating-point value exists in this contract.** There is no tag for
one, no encoding for one, and no way to introduce one. Where a substrate
represents numbers as text — JSON does — the text must be a canonical
integer:

```
integer_literal := [ "-" ] digit+
digit+          := "0" / ( non-zero-digit digit* )
```

So `0`, `7`, `-1` and `1700000000000` are acceptable. `007`, `+5`, `-0`,
`1.5`, `1e3`, `1.0`, `0x10` and the empty string are not, and must be
refused rather than coerced.

An integer outside the signed 64-bit range must be refused rather than
truncated.

### 3.4 Text

Text is printable ASCII: bytes `0x20` through `0x7E`, and nothing else.
Not `0x7F`. Not a byte above `0x7E`. Not a multi-byte UTF-8 sequence.

This is a refusal, not a simplification. Text outside ASCII would need a
Unicode normalisation rule to be compared across languages, and a
half-implemented normalisation rule is a way to make two implementations
disagree while both believe they are right. An implementation that needs
non-ASCII names must hash the UTF-8 *bytes* as a byte string, not as text.

Byte strings (`0x03`) carry no such restriction: they are compared exactly
and are never interpreted. Put a digest, a UUID, or a raw frame there.

### 3.5 Reading

A conforming reader accepts **only** canonical bytes. It must reject:

- a byte string that is not `PCON1`, or that carries a version it does not
  implement;
- a byte string that ends in the middle of a field, or that has bytes after
  the last field;
- a length that does not fit inside the remaining bytes;
- an empty address, an empty field name, an empty map key;
- text outside printable ASCII;
- a boolean byte other than `0x00` or `0x01`;
- field names that are not strictly ascending, or that repeat;
- set elements that are not strictly ascending, or that repeat;
- map keys that are not strictly ascending, or that repeat;
- an unknown value tag.

Rejecting a non-canonical encoding is the point. It is what makes "one
state, one byte string" true, and it is what stops a reader from quietly
normalising two different byte strings into one state.

## 4. The conformance corpus

The corpus file is `corpus/polyglot-conformance-v1.json`, in the JSON
subset below.

```
{
  "format": "polyglot-conformance/corpus/v1",
  "root": "<hex>",
  "vectors": [ <vector>, ... ]
}
```

A vector:

```
{
  "id": "<ascii name>",
  "subject": "<hex of the address bytes>",
  "identity": { "<field name>": <value>, ... },
  "canonical": "<hex of the canonical bytes>",
  "state_hash": "<hex of the 32-byte state hash>"
}
```

A value in the `identity` map is a one-key object naming its kind:

| form | meaning |
|---|---|
| `{"i": 42}` | an integer |
| `{"b": true}` | a boolean |
| `{"x": "00ff"}` | a byte string, hex |
| `{"t": "hello"}` | text |
| `{"l": [ ... ]}` | a list |
| `{"e": [ ... ]}` | a set |
| `{"m": { "k": <value> }}` | a map |

### 4.1 The JSON subset

The corpus is JSON, so that a reader in any language can take it without
writing a parser for something bespoke. But the subset is narrow, and an
implementation must treat anything outside it as a failure rather than
guessing:

- numbers must be canonical integers (§3.3); a fractional or exponent form
  is refused;
- strings must be printable ASCII; the only escapes understood are `\"`,
  `\\`, `\/`, `\b`, `\f`, `\n`, `\r` and `\t`;
- an object must not repeat a key;
- `null` is not used by any part of a corpus.

Key order in the corpus file carries no meaning. An implementation must sort
the identity fields, the set elements and the map keys itself; the file
happens to be written in sorted order, and an implementation that relies on
that is not conforming.

### 4.2 The corpus root

```
corpus_root = SHA-256(
    "polyglot-conformance/corpus/v1"
    || for each vector, in the order they appear in the file:
         u64le  len(id)          id bytes
         || u64le  len(canonical) canonical bytes
         || state_hash (32 bytes)
)
```

The root lets a leg check it has the right corpus with one comparison,
without having to trust that every vector arrived intact.

## 5. How to claim conformance

An implementation conforms when, for **every** vector in the corpus:

1. it builds the state from the vector's `subject` and `identity`;
2. the canonical bytes it produces equal the vector's `canonical`, byte for
   byte;
3. the state hash it computes equals the vector's `state_hash`;
4. and the corpus root it computes equals the corpus's `root`.

An implementation that reproduces the corpus but whose reader accepts
non-canonical bytes has not conformed: it will accept two byte strings for
one state, and the guarantee it claims does not hold.

### 5.1 Notes for specific substrates

- **TypeScript / JavaScript.** `JSON.parse` gives every number as a double.
  The corpus keeps its integers inside the range a double holds exactly, so
  a plain `JSON.parse` is enough to *read* the corpus. For general input,
  use `BigInt` and refuse anything that is not an integer: `BigInt` throws
  on `"1.5"`, which is the behaviour this contract wants.
- **C.** Use `int64_t` and `uint64_t`. The integer encoding is two's
  complement little-endian, which is what every practical C implementation
  uses; write the bytes explicitly rather than casting a pointer, so the
  output does not depend on the host's endianness.
- **WebAssembly.** `i64` is available in WebAssembly 32-bit. Read lengths
  as `u64` and use `BigInt` in JavaScript only where the host language
  forces it.
- **GPU kernels.** The integer-determinism island this contract sits on
  says that integer arithmetic is reproducible where floating-point
  accumulation is not. The canonical encoding is integer-only for the same
  reason: a state hash computed on a GPU and a state hash computed on a CPU
  must be the same 32 bytes, and the way to guarantee that is to keep
  floating-point out of the path that decides them.

## 6. What is not in this contract

- **Context fields.** Their encoding is undefined. An implementation may
  carry them however it likes, but they are not hashed and not transmitted.
- **The meaning of a field name.** The contract says how `epoch` is
  written, not what `epoch` means. Two substrates that disagree about what
  a field means will produce different bytes, correctly.
- **How a state is derived.** This contract describes a state. Where the
  state came from — a chain of events, a database, a fold over a log — is
  a different problem.
- **The other implementations.** This document defines what they must do.
  It does not say that they exist.