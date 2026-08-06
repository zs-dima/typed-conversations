//! The three projections of a contract.
//!
//! Each emitter builds a `String` line by line. No `quote!`, no `syn`, no
//! template engine: the generated Rust and Dart are quoted in an article, so
//! their comments and their line breaks are part of the deliverable, and a
//! token stream someone else's formatter prints is not something you can write
//! comments into.

pub mod dart;
pub mod rust;
pub mod schema;
