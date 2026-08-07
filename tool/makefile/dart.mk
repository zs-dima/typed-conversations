.PHONY: flutter-get flutter-format flutter-format-check flutter-analyze flutter-dcm flutter-test flutter-build flutter-check

FLUTTER_DIR := app

# The whole tree, deliberately. The generated library is swept in with the rest
# and carries its own `// dart format off` marker, so `dart format` reads it and
# leaves it byte-for-byte alone, which is what lets `make contract` run on a
# machine with no Dart SDK. Listing directories instead would silently miss any
# new one.
FLUTTER_SRC := lib test

flutter-get:
	cd $(FLUTTER_DIR) && flutter pub get

# 120 columns, per `analysis_options.yaml`.
flutter-format:
	cd $(FLUTTER_DIR) && dart format $(FLUTTER_SRC)

flutter-format-check:
	cd $(FLUTTER_DIR) && dart format --output=none --set-exit-if-changed $(FLUTTER_SRC)

# The gate on the Dart half of the contract. The generated library is *not*
# excluded from analysis; see docs/DEVIATIONS.md for why.
flutter-analyze:
	cd $(FLUTTER_DIR) && flutter analyze

# The rest of the shared ruleset, from `packages/lints_tool`. DCM's rules are
# style advice for a person, so the generated library is excluded here even
# though the analyzer above sees it.
#
# The glob names that one directory, not `**/generated/**`: the wider pattern
# also matched `test/_core/generated/`, which is hand-written.
flutter-dcm:
	cd $(FLUTTER_DIR) && dcm analyze $(FLUTTER_SRC) --exclude="lib/_core/generated/**" --fatal-style --fatal-warnings

flutter-test:
	cd $(FLUTTER_DIR) && flutter test

# The desktop app the video scene drives.
flutter-build:
	cd $(FLUTTER_DIR) && flutter build windows --release

# DCM will not analyse on a CI server without a purchased licence (`DCM_CI_KEY`
# and `DCM_EMAIL`, which it reads from the environment). Its rules are style
# advice for a person, so `DCM=0` drops the step rather than failing the Dart
# gate. Make's own conditional, not a shell test: recipes run under whatever
# shell make found.
DCM_STEP := $(if $(filter 0,$(DCM)),,flutter-dcm)

# The Dart half of `pre-commit`, which cannot depend on it: this needs a Flutter
# SDK, and the README promises a Rust-only contributor needs Rust and nothing
# else. Run it after touching the contract or anything under app; CI
# runs it on every push.
flutter-check: flutter-get flutter-format-check flutter-analyze $(DCM_STEP) flutter-test
