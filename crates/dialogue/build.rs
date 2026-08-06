//! Compiles the contract into this crate's phase algebra.
//!
//! The Rust output is the one projection that is *not* committed: it lands in
//! `OUT_DIR` and `cargo build` refreshes it, so a stale copy cannot exist and
//! `contract/booking.dialogue` is the only thing anyone has to read.
//!
//! A contract that does not parse fails the build with the line it failed on,
//! rather than emitting broken Rust and failing somewhere in `OUT_DIR`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const CONTRACT: &str = "../../contract/booking.dialogue";

fn main() {
    println!("cargo::rerun-if-changed={CONTRACT}");

    let source = match fs::read_to_string(CONTRACT) {
        Ok(source) => source,
        Err(error) => {
            println!("cargo::error=cannot read {CONTRACT}: {error}");
            std::process::exit(1);
        }
    };

    let contract = match dialogue_codegen::parse("contract/booking.dialogue", &source) {
        Ok(contract) => contract,
        Err(error) => {
            println!("cargo::error={error}");
            std::process::exit(1);
        }
    };

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    write(
        &out.join("booking.rs"),
        &dialogue_codegen::emit::rust::emit(&contract),
    );
}

fn write(path: &Path, contents: &str) {
    if let Err(error) = fs::write(path, contents) {
        println!("cargo::error=cannot write {}: {error}", path.display());
        std::process::exit(1);
    }
}
