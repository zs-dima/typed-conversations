.PHONY: contract contract-check grammar

# Regenerate everything the contract owns outside Rust. The Rust half is
# emitted into OUT_DIR by the build script of crates/dialogue. Needs no Dart
# SDK: the emitter's layout is canonical (docs/CONTRACT.md).
contract:
	cargo run -q -p dialogue-codegen --bin dialogue-gen -- \
		--contract contract/booking.dialogue \
		--dart app/lib/_core/generated/booking_dialogue.dart \
		--schema contract/generated

# CI gate: regeneration must be a no-op.
#
# `git add -N` first, because `git diff` does not see an untracked file: adding
# an `ask` form writes a schema under a new name, and without this the gate
# reports a clean tree while the file it just wrote is uncommitted. Two plain
# git invocations rather than a shell test, since recipes run under `sh` here
# and `cmd` on a machine without Git Bash.
contract-check: contract
	git add --intent-to-add -- contract/generated app/lib/_core/generated
	git diff --exit-code -- contract/generated app/lib/_core/generated

# The grammar the compiler documents. `GRAMMAR` is hand-written, so this is the
# authority for docs/CONTRACT.md (tests/grammar.rs pins the two together) and
# not for parse.rs, which is knowingly the more permissive of the three.
grammar:
	cargo run -q -p dialogue-codegen --bin dialogue-gen -- --print-grammar
