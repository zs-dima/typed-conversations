.PHONY: test test-verbose ui ui-accept

# The illegal dialogues are excluded here and run under `ui`: they are
# expected to fail to compile, and trybuild needs its own RUSTFLAGS.
test:
	cargo test --workspace --exclude illegal-dialogues --all-features

test-verbose:
	cargo test --workspace --exclude illegal-dialogues --all-features -- --nocapture

# The illegal dialogues must fail to compile and match the committed .stderr;
# the article's figures (see crates/illegal-dialogues/src/lib.rs). Never run
# with RUSTFLAGS=-Dwarnings: a warning in a fixture would rewrite the output.
ui:
	cargo test -p illegal-dialogues --test ui

# Re-record the .stderr files after an intentional change, then read the diff:
# accepting blindly defeats the point of committing them.
ui-accept: export TRYBUILD = overwrite
ui-accept:
	cargo test -p illegal-dialogues --test ui
