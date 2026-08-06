//! The Rust emitter's output, pinned byte for byte.
//!
//! The Dart and the JSON Schema outputs are committed and gated by
//! `make contract-check`, so for them the repository itself is the golden
//! file. The Rust output lands in `OUT_DIR` and is never committed, so this test
//! is its pin, and `testdata/booking.rs` is a readable copy of the generated
//! Rust that needs no build to open, which is where the article quotes it from.
//!
//! Refresh with `UPDATE_GOLDEN=1 cargo test -p dialogue-codegen --test golden`,
//! then read the diff: accepting blindly defeats the point of committing it.

use std::fs;

use dialogue_codegen::{emit, parse};
use pretty_assertions::assert_eq;

const CONTRACT: &str = include_str!("../../../contract/booking.dialogue");
const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/booking.rs");

#[test]
fn the_rust_emitter_matches_the_committed_golden_file() {
    let contract =
        parse("contract/booking.dialogue", CONTRACT).expect("the shipped contract parses");
    let generated = emit::rust::emit(&contract);

    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        fs::write(GOLDEN, &generated).expect("the golden file is writable");
        return;
    }

    let golden = fs::read_to_string(GOLDEN)
        .expect("testdata/booking.rs exists; record it with UPDATE_GOLDEN=1")
        .replace("\r\n", "\n");
    assert_eq!(
        golden, generated,
        "the Rust emitter drifted from testdata/booking.rs; \
         if the change is intended, refresh with UPDATE_GOLDEN=1 and read the diff"
    );
}
