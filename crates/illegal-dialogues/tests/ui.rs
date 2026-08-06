//! The illegal dialogues must not compile, and must fail the same way.
//!
//! The committed `.stderr` files are the source of truth for the article's
//! figures, which are rendered from them and never captured from a terminal,
//! so a change in rustc's wording fails CI instead of quietly outdating a
//! picture.
//!
//! This suite runs in its own CI job on a pinned toolchain with `RUSTFLAGS`
//! cleared. A workspace-wide `-D warnings` turns an unused variable in a
//! fixture into an error and rewrites the expected output, which is the usual
//! reason trybuild breaks in repositories that lint hard.

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;

/// Where the fixtures and their expected output live.
const DIALOGUES: &str = "dialogues";

#[test]
fn illegal_dialogues_do_not_compile() {
    let t = trybuild::TestCases::new();
    t.compile_fail("dialogues/*.rs");
}

/// Every fixture has expected output, and every expected output has a fixture.
///
/// trybuild covers one direction and cannot cover the other: it globs the `.rs`
/// files, so a fixture whose `.stderr` is missing fails, and a `.stderr` whose
/// fixture is gone is simply never looked at. That orphan is not litter,
/// because `make figures` renders one SVG per `.stderr` — so a deleted fixture
/// would leave the article illustrating a case this repository no longer makes,
/// with `make ui` green the whole time.
#[test]
fn every_fixture_and_its_expected_output_come_in_pairs() {
    let stems = |extension: &str| -> BTreeSet<String> {
        std::fs::read_dir(DIALOGUES)
            .expect("the fixtures directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == extension))
            .filter_map(|path| Some(path.file_stem()?.to_str()?.to_string()))
            .collect()
    };

    let fixtures = stems("rs");
    assert!(!fixtures.is_empty(), "no fixtures found in {DIALOGUES}");
    assert_eq!(
        stems("stderr"),
        fixtures,
        "a fixture and its expected output are missing each other"
    );
}
