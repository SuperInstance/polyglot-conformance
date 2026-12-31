# DISCOVERY — polyglot-conformance 0.1.0

What was folded in from the vision and the seeds, what was deferred, and why.
The last section is the one that matters: the things nobody in the seed
series anticipated.

## 1. Folded: what the seeds said, and where it landed

### 1.1 "The cross-language byte-exact state hash is the ontological guarantee"
(CONSTITUTIONAL-STACK §1, ADDRESSABILITY)

This is the crate. A subject has an address, an identity, and a hash; two
implementations that produce the same hash are talking about the same
subject. The guarantee is stated as a *contract* rather than as a library
call, because a library call cannot be checked by another language — only a
contract with golden vectors can.

### 1.2 "A constraint is only as strong as the failure mode it names"
(seeds 03-critique, 05-linter, the vacuity discipline)

Applied to this crate, and it bit harder than expected. See §3.1: the
obvious way to forbid floats in the identity path is to simply not have a
float type — but that constraint would forbid nothing, because no caller
could ever construct the forbidden thing. Making the constraint real forced
the crate to *widen* its own API to admit the thing it forbids.

Every shipped refusal now has a firing test (`tests/vacuity.rs`), and every
arm that cannot be reached is labelled as unreachable rather than left
silently absent (`tests/vacuity.rs::the_duplicate_key_arm_of_the_map_reader_is_declared_unreachable`).

### 1.3 The integer-determinism island

The seeds' claim that integer arithmetic is reproducible where floating-point
accumulation is not is the reason the whole encoding is integer-only: no
float, no exponent form, no decimal, no 128-bit width. A state hash computed
on a GPU kernel and one computed on a CPU have to agree, and the way to make
that likely is to keep floating-point out of the path that decides them.

The contract says the same thing in the substrate notes (§5.1 of
`docs/CONFORMANCE-CONTRACT.md`): the canonical bytes are integer-only
*for the same reason* the integer-determinism island is integer-only.

### 1.4 "No effect without a record" / effect-reachability as a type error
(02-mechanisms §2)

Applied to encoding rather than to causality: there is no way to write a
state down that is not the canonical bytes. There is no side-channel
representation, no "the state is really this object with a nicer
`Debug`", no alternate encoder. `SubjectState::canonical_bytes()` is the
only way out, and the reader accepts only what that produces.

### 1.5 Composition discipline

`honest-core 0.1.2` supplies `Sha256`, `Digest` and the hex helper. The
SHA-256 implementation is *not* reimplemented here — the same reasoning as
the chain in `receipt-ledger`: the hashing primitive is a stud, this crate
adds the contract around it.

`receipt-ledger 0.1.0` was examined and deliberately **not** composed in.
This crate hashes a state, not a chain of events; the ledger's mechanism
(domain-separated record chain, HLC words, verdict payloads, a `weight-journal`
dependency) has no role in a state identity. Composing it would have pulled
a third crate in to obtain a hex helper `honest-core` already provides.

## 2. Deferred, and why

| deferred | why |
|---|---|
| TypeScript, C and WebAssembly implementations | the contract and the corpus are the deliverable; the legs are stage two. Writing a Rust leg and calling it a TypeScript leg would be a fake parity claim. |
| Unicode normalisation (NFC) for text | it needs the Unicode tables, and zero third-party dependencies is a hard constraint here. Worse, a *half*-implemented normalisation is a way to make two implementations disagree while both believe they are right. The stage-1 answer is to refuse non-ASCII text and require opaque bytes. See §3.2. |
| A "full state image" that includes context fields | a conformance corpus cannot carry what it does not define. Until the context encoding is specified, context fields stay outside the bytes entirely. |
| Deriving a state from a receipt chain (a fold) | this crate says how a state is *written*, not how it is *computed*. The obvious stage-2 link: the state is a fold over `receipt-ledger`'s chain, and the identity hash is over the folded state. That is where ADDRESSABILITY meets TEMPORALITY. |
| The GPU integer-MMA determinism experiment | now well-posed, and named: compute the canonical bytes and the state hash on the 4050's integer path and on a CPU, and show the same 32 bytes. The canonical bytes are platform-independent by construction; the SHA-256 is the only part not obviously GPU-friendly. This crate makes the experiment runnable without inventing an encoding on the spot. |
| Wider integer widths (i128), unsigned integers | changing the width changes every hash and every golden. One width, i64, is the width every target substrate holds exactly. |
| `FieldMap::replace` / `remove` | the canonical bytes depend only on the final content, so editing history is not observable and should not be. The gap is ergonomic, not semantic — see §3.5. |
| The general constraint-vacuity lint (the seeds' new line) | this crate contributes one worked instance of the problem it describes: see §3.1. A lint that could detect "this crate forbids something it cannot be handed" would have caught the float constraint as vacuous before it was written. |

## 3. Discovered: what the seeds did not anticipate

### 3.1 To forbid a float honestly, the crate had to accept one

The seeds' "integer-determinism island" reads like a design decision:
*do not use floats*. But a decision not to use a type is not a constraint.
If `Value` had no float variant and no literal parser, the rule "no floats
in the identity path" would name no failure mode: no caller could ever hand
the crate a float to refuse. It would be a vacuous clause in exactly the
sense the seeds diagnosed in the Prolog spec — a prohibition that cannot
fire.

So the crate has to *admit* the forbidden thing at its door. `Value`
deliberately has no float variant (a float cannot exist inside a state at
all), but `Value::from_json_number` takes the *text* of a number and
refuses anything that is not a canonical integer, with `FloatNotPermitted`
as a named, firing error. The JSON reader refuses the same literals through
the same code path.

**The general consequence: making a constraint non-vacuous can require
widening your own API to admit the thing you forbid.** That is the opposite
of the usual instinct ("keep the surface small") and it is not in the seeds.
It applies to every "this crate has no X" claim in the family — and it
suggests what the seeds' `constraint-vacuity-lint` line should look for: a
constraint whose subject is unreachable is not a constraint, it is a
statement of taste.

### 3.2 The text trap is Unicode, not encoding

"Byte-exact across languages" is usually read as "use UTF-8". It is not
enough. Unicode has several *normalisation forms* that are all "the same
text" to a human and different byte strings to a machine: `e-acute` as
U+00E9 and `e` followed by U+0301 are canonically equivalent under NFC
but are different bytes, and NFD and NFKC give two more answers. A
conformance contract that does not say which form it uses has a silent
divergence built into it: a Rust leg that normalises to NFC and a C leg that
does not normalise at all are both "byte-exact implementations of the same
prose", and they will disagree about identity.

Implementing NFC correctly needs the Unicode tables, which a zero-dependency
leaf crate cannot carry. So stage 1 refuses text outside printable ASCII
and provides opaque byte strings for everything else, where comparison is
exact and no normalisation question arises.

**Refusal is the cheap correct answer; normalisation would have been the
expensive dangerous one.** The seeds never mention Unicode, and the
cross-language byte-exactness conversation would have missed it entirely.

### 3.3 A corpus of (bytes, hash) pairs is not a conformance corpus

The obvious shape for a golden corpus is a list of `(canonical bytes, state
hash)` pairs. That shape cannot be used by another implementation: it can
only check a state the leg already has, which means it tests the *reader*
of the leg, not the *writer*. The bytes in a golden vector are the answer;
without the question, the answer is decoration.

So the corpus ships the **state description** alongside the expected bytes
and hash: the subject as hex, and the identity fields as a JSON state
description. A leg in any language reads the description, builds the state,
produces the bytes, and compares them to the vector. That is the difference
between a regression test and a conformance corpus, and it changed what the
artifact in this crate actually is.

The description is JSON because every target language has a JSON reader —
but it is a **strict subset** of JSON (canonical integers only, printable
ASCII only, eight simple escapes, no duplicate keys, no `null`), because
JSON's loose ends are exactly where two implementations would disagree. Use
the boring format; restrict it.

### 3.4 A state hash over canonical bytes makes "the hash changed" trivial —
and the real guarantee is about the *reader*

Flipping a bit in a state's canonical bytes obviously changes its SHA-256.
So "a single-bit mutation changes the state hash" is, read literally,
SHA-256's collision-resistance doing the work, not this crate's. The
measurement is real, but on its own it says nothing about the crate.

The interesting question is what a *tamperer* can actually do. They change
the bytes and hand them back. If the reader is **lenient** — if it accepts
fields in any order, or a set with a repeated element, or a map with a
duplicate key, and normalises them — then two different byte strings can
map to one state, and a mutation can be *undetected*. The strict reader is
what makes the tamper claim non-vacuous: it accepts only what the writer
would have produced, so every mutation is either rejected outright or
accepted as a different subject.

This is also why the reader's refusals are *named* (`UnorderedNames`,
`UnorderedSetElements`, `UnorderedMapKeys`) rather than lumped into one
"malformed": strictness that is not specified is an adjective, and
adjectives are where conformance dies. Another language's reader has to know
*which* non-canonical shapes to refuse, or the two readers will disagree
about what a byte string means.

### 3.5 Two different "equality" questions, and the API refuses to answer the wrong one

A set with a repeated element is the same set; a list with a repeated
element is not. `{a, a}` and `{a}` must produce identical bytes, while
`[a, a]` and `[a]` must not — otherwise a state has two identities
depending on a choice the contract never made. The rule is stated in the
contract and tested in both directions.

The same split shows up in the API. `Value`'s equality is *semantic*
(comparison by canonical encoding), so it is order-insensitive for sets and
maps and order-sensitive for lists, matching the encoding exactly. And
`SubjectState`'s equality is identity equality: two states are equal when
their canonical bytes match. Context fields are not consulted — which is the
whole point of scoping the identity, and the reason the pre-registered
negative control could be stated at all.

The ergonomic consequence, found three times while writing the tests: there
is no `replace` on a field map, so changing a field means rebuilding the
state. Since the canonical bytes depend only on the final content, editing
history is *not* observable and should not be — but the API should say so
rather than force a rebuild.

### 3.6 The identity width is forced by the substrates, and the corpus should
be easier to read than the general case

The contract needs one integer width that every target holds exactly. WASM32
has `i64`; C has `int64_t`; JavaScript has *no* integer type, only
doubles (exact to 2^53) and `BigInt` beyond. So the width is i64, and the
*literal* rule has to be specified separately, because JSON's number type
carries no width at all.

A consequence worth stating: the corpus deliberately keeps its integers
inside the range a double holds exactly, so a leg can read the corpus with a
plain `JSON.parse` and does not need `BigInt` to *read* it — while general
input still needs `BigInt` and an integer check. Making the published
artifact easier to consume than the general case is a free win.

### 3.7 The context fields had to leave the bytes entirely, not just the hash

The pre-registered negative control — "a non-identity field change must not
change the identity hash" — forced the crate to distinguish identity from
context. The obvious implementation is to encode context fields but leave
them out of the hash. That is wrong, and the corpus is why: a leg
reproducing the canonical bytes would then have to know the *context*
encoding too, or it could never reproduce the bytes. A corpus cannot carry
what it does not define.

So the out-of-scope part of a state is not written down at all. The cost is
real (a full state cannot be verified end to end, only the identity can),
and the trade is right for stage one: an identity whose scope is exactly
what it encodes can be checked by anybody.

## 4. What the measurements say, in one paragraph

The pre-registered kill fired. 1,075 single-bit leaf mutants produced zero
survivors (32 were refused by the identity path before they could be
written down). 5,208 single-bit changes to the raw canonical bytes produced
1,852 accepted as a different subject — each re-canonicalising to exactly
the bytes it was given — and 3,356 rejected outright, with zero survivors.
Two representations of one state, built through two different code paths,
produced identical bytes and identical hashes. Every corpus vector
round-trips, and the corpus emits byte-identically on every run.
