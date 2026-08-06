.PHONY: dev-tools setup

# Install the tools this Makefile calls
dev-tools:
	cargo install cargo-deny --locked
	cargo install cargo-nextest --locked
	cargo install bacon --locked
	cargo install cargo-outdated --locked
	@echo ""
	@echo "Not installed here, and needed only for part of the tree:"
	@echo "  flutter   - app and the generated Dart (make flutter-*)"
	@echo "  node/npx  - the official conformance suite (make conformance)"
	@echo "  ffmpeg    - only for 'make video'"

setup: dev-tools
	@echo "Development tools installed"
