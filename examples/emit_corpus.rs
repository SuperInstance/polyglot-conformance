//! Writes the conformance corpus to standard output.
//!
//! ```text
//! cargo run --example emit_corpus > corpus/polyglot-conformance-v1.json
//! ```

fn main() {
    print!("{}", polyglot_conformance::emit_corpus_json());
}
