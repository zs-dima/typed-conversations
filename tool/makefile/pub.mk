.PHONY: version outdated upgrade tree tree-dup

version:
	@rustc --version
	@cargo --version

outdated:
	cargo outdated

# Upgrade dependencies. Cargo.lock is committed and rmcp is pinned exactly:
# the SDK is days old, so an unreviewed bump is a reproducibility hazard, not
# a convenience. The article names the version it was written against.
upgrade:
	cargo update

tree:
	cargo tree

# Duplicate versions in the dependency graph.
tree-dup:
	cargo tree -d
