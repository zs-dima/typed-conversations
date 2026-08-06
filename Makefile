.PHONY: help

help:
	@echo "Typed Conversations (Rust + Dart) - Available commands:"
	@echo ""
	@echo "  Build & Run:    build, run, run-http, watch, clean"
	@echo "  Quality:        fmt, fmt-check, lint, deny, check, doc, doc-open, pre-commit"
	@echo "  Testing:        test, test-verbose, ui, ui-accept"
	@echo "  Contract:       contract, contract-check, grammar"
	@echo "  Scenes:         demo, scene-reattach, figures, conformance, video"
	@echo "  Flutter:        flutter-check, flutter-get, flutter-format, flutter-format-check,"
	@echo "                  flutter-analyze, flutter-dcm, flutter-test, flutter-build"
	@echo "  Deps & Setup:   version, tree, tree-dup, outdated, upgrade, dev-tools, setup"

-include tool/makefile/*.mk
