//! Dialogues that must not compile.
//!
//! This crate has no code. Everything of interest is in `dialogues/`: small
//! programs that use `dialogue` incorrectly, each paired with the exact
//! compiler output it produces. `tests/ui.rs` asserts that they still fail, and
//! still fail the same way.
//!
//! The `.stderr` files are article artefacts, not test fixtures. `make figures`
//! renders the article's illustrations from them, so a reworded diagnostic has
//! to fail CI rather than quietly outdate a published picture. Re-record them
//! with `make ui-accept`, and read the diff.
