//! `dialogue-gen`: the contract compiler, on the command line.
//!
//! Writes the outputs that are committed: the Dart library and the JSON
//! Schemas. The Rust is not written from here: the build script of
//! `crates/dialogue` emits it into `OUT_DIR`, so a stale copy cannot exist.
//!
//! Run through `make contract`; `make contract-check` runs it and then fails if
//! anything changed.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dialogue_codegen::{GRAMMAR, emit, parse};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("dialogue-gen: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--print-grammar") {
        println!("{GRAMMAR}");
        return Ok(());
    }
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }

    let contract_path = value(&args, "--contract").ok_or("--contract is required")?;
    let source = fs::read_to_string(&contract_path)
        .map_err(|e| format!("cannot read {contract_path}: {e}"))?;
    let contract = parse(&contract_path, &source).map_err(|e| e.to_string())?;

    if let Some(path) = value(&args, "--dart") {
        write(Path::new(&path), &emit::dart::emit(&contract))?;
    }

    if let Some(dir) = value(&args, "--schema") {
        let dir = PathBuf::from(dir);
        fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let mut written = BTreeSet::new();
        for (stem, body) in emit::schema::all(&contract) {
            let name = format!("{stem}{SCHEMA_SUFFIX}");
            write(&dir.join(&name), &body)?;
            written.insert(name);
        }
        prune(&dir, &written)?;
    }

    Ok(())
}

/// What this compiler calls a schema it produced.
const SCHEMA_SUFFIX: &str = ".schema.json";

/// Deletes the schemas in `dir` that this run did not write.
///
/// Emitting alone is not enough to make `make contract-check` a gate. The check
/// is `git diff --exit-code` over the output directory, and a directory that is
/// only ever added to cannot report a *removal*: drop an `ask` from the
/// contract and the emitter simply stops writing its schema, leaving the
/// committed file untouched, the diff empty, and `contract/generated/`
/// advertising a form the contract no longer has. So the compiler owns the
/// directory rather than its own writes, which is the same reason `make
/// contract-check` runs `git add --intent-to-add` first: a gate that sees only
/// half of what can change is a gate that reports clean while something is
/// wrong.
///
/// Only files this compiler could have written are touched — the suffix is its
/// own — so anything else a person keeps there survives.
fn prune(dir: &Path, written: &BTreeSet<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
            .path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.ends_with(SCHEMA_SUFFIX) && !written.contains(name) {
            fs::remove_file(&path).map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
            println!("removed {} (no longer in the contract)", path.display());
        }
    }
    Ok(())
}

/// Writes only when the contents differ.
///
/// `make contract-check` compares against git rather than against mtimes, but
/// leaving files untouched keeps incremental builds and editors from reacting
/// to a regeneration that changed nothing.
fn write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    if fs::read_to_string(path).is_ok_and(|existing| existing == contents) {
        return Ok(());
    }
    fs::write(path, contents).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

const USAGE: &str = "\
dialogue-gen: compile a dialogue contract into Dart and JSON Schema

USAGE:
    dialogue-gen --contract <FILE> [--dart <FILE>] [--schema <DIR>]
    dialogue-gen --print-grammar

--schema owns its directory: schemas the contract no longer declares are
removed, so the regeneration diff shows a deletion instead of nothing.

The Rust output is not produced here: crates/dialogue emits it into OUT_DIR
from its build script, so it cannot go stale.";

#[cfg(test)]
mod tests {
    use super::{BTreeSet, PathBuf, SCHEMA_SUFFIX, fs, prune};

    /// A directory of this test's own, named for the case using it.
    fn scratch(case: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dialogue-gen-{case}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    fn touch(dir: &std::path::Path, name: &str) {
        fs::write(dir.join(name), "{}\n").expect("a file");
    }

    /// The gate this exists for: an `ask` removed from the contract must take
    /// its schema with it, or `make contract-check` reports clean on a
    /// directory that still advertises the form.
    #[test]
    fn a_schema_the_contract_no_longer_declares_is_removed() {
        let dir = scratch("orphan");
        touch(&dir, &format!("trip{SCHEMA_SUFFIX}"));
        touch(&dir, &format!("party{SCHEMA_SUFFIX}"));

        let written = BTreeSet::from([format!("trip{SCHEMA_SUFFIX}")]);
        prune(&dir, &written).expect("pruning succeeds");

        assert!(dir.join(format!("trip{SCHEMA_SUFFIX}")).exists());
        assert!(
            !dir.join(format!("party{SCHEMA_SUFFIX}")).exists(),
            "a schema this run did not write survived"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// Owning the directory does not mean emptying it. Only the suffix this
    /// compiler writes is its business.
    #[test]
    fn a_file_this_compiler_never_writes_is_left_alone() {
        let dir = scratch("bystander");
        touch(&dir, "README.md");
        touch(&dir, "notes.json");

        prune(&dir, &BTreeSet::new()).expect("pruning succeeds");

        assert!(
            dir.join("README.md").exists(),
            "an unrelated file was removed"
        );
        assert!(
            dir.join("notes.json").exists(),
            "an unrelated file was removed"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
