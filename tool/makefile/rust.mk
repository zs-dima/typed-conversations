.PHONY: build run run-http watch clean fmt fmt-check lint deny check doc doc-open pre-commit

build:
	cargo build --release

# One MRTR server over stdio, what an MCP host launches. TC_STATE_KEY is
# required and has no default: a default would be a key published in this
# repository, and a caller who can seal a requestState names the phase and the
# price. A host that launches this supplies one; there is no --ephemeral-key
# here because a stdio server that cannot be resumed by the next one is a demo,
# and this target is the deployment shape. `cargo run -p server -- --help`
# lists the rest.
run:
	cargo run -p server

# The same server over Streamable HTTP at /mcp, what the Flutter client and
# the conformance runner connect to. 0.0.0.0 binds every interface; a device
# on the LAN still needs its target IP allowed: add --allow-host <your-ip>.
#
# --ephemeral-key so this is one command on every platform: TC_STATE_KEY wins
# when it is set, and when it is not the server generates a key for its own
# process rather than falling back to one printed in this repository. Generated
# by the binary and not by the recipe because recipes here run under sh or cmd
# depending on the machine, and a key generator is exactly the shell construct
# that does not survive that (docs/DEVIATIONS.md).
run-http:
	cargo run -p server -- --http 0.0.0.0:8080 --ephemeral-key

# Jobs live in bacon.toml
watch:
	bacon

clean:
	cargo clean

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

lint:
	cargo clippy --all-targets --all-features -- -D warnings

# Advisories, licenses, bans, sources (deny.toml)
deny:
	cargo deny check

# Type-check everything without producing binaries
check:
	cargo check --workspace --all-targets --all-features

# RUSTDOCFLAGS, not RUSTFLAGS: the latter never reaches rustdoc, so a broken
# intra-doc link would stay a warning nobody reads.
#
# --document-private-items because the private modules are where this
# repository's prose lives: `state`, `logic` and the `//!` docs that explain the
# design. Without it a dead link in one of them is not a warning either, which
# is how `[crate::answers]` survived in state.rs.
doc: export RUSTDOCFLAGS = -Dwarnings
doc:
	cargo doc --workspace --no-deps --all-features --document-private-items

doc-open:
	cargo doc --workspace --no-deps --all-features --document-private-items --open

# contract-check is in the list because a contract edit that was never
# regenerated still compiles on the Rust side: the generated code comes from
# OUT_DIR. It is the Dart and the JSON Schema that go stale, and silently.
#
# ui is in the list because `test` excludes illegal-dialogues, and the .stderr
# files it pins are article artefacts: a reworded diagnostic has to be seen
# before it is committed, not after CI renders a figure from it.
#
# The Dart gates are not, because a Rust-only contributor is told they need
# nothing but Rust 1.97. What that costs is covered in the emitter's own tests
# instead: `emit::dart` asserts the shape of the Dart it writes, so a contract
# that produces Dart which will not analyse fails `cargo test`, on a machine
# with no Dart SDK. `make flutter-check` is the real thing, and CI runs it.
pre-commit: fmt-check lint deny test ui contract-check doc
	@echo "All checks passed"
