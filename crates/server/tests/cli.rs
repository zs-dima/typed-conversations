//! The one thing about this binary that is a security property rather than a
//! convenience: it does not start without a signing key.
//!
//! The seal is the only runtime check in the system, and `logic::finish`
//! honours the `quote_cents` it finds rather than recomputing it, so a caller
//! who can seal a `requestState` names the phase and the price. A default key
//! would be a key published in this repository, which is the same as no key at
//! all on the one binary that listens on a socket (`docs/DEVIATIONS.md`).
//!
//! So this runs the built binary rather than calling a function: what has to
//! hold is that the *process* refuses, and a unit test over `Cli` would still
//! pass if `main` stopped consulting it. `TC_STATE_KEY` is removed from the
//! child's environment explicitly, because a developer machine may well have
//! one exported and the test would then prove nothing.

use std::process::Command;

use pretty_assertions::assert_eq;

/// The built binary, wherever cargo put it for this profile.
fn server() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_server"));
    command.env_remove("TC_STATE_KEY");
    command
}

#[test]
fn the_binary_refuses_to_start_without_a_signing_key() {
    let output = server().output().expect("the server binary runs");

    assert!(
        !output.status.success(),
        "a server with no signing key must not start"
    );

    // clap's own refusal: the argument is named, and shown as required.
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--state-key <STATE_KEY>"),
        "the refusal does not name the missing argument:\n{stderr}"
    );
    assert!(
        stderr.contains("required"),
        "the refusal does not say the argument is required:\n{stderr}"
    );
}

/// The environment variable is the way every scene and `make run-http` supply
/// the key, so "required" must not mean "required on the command line".
///
/// Proving that without leaving a server running takes a second, deliberate
/// error: the key is accepted and parsing then fails on `--http`. A refusal
/// naming `--http` is a refusal that got past the key.
#[test]
fn the_environment_variable_satisfies_the_requirement() {
    let output = server()
        .env("TC_STATE_KEY", "a-32-byte-or-longer-test-signing-key!!!")
        .arg("--http")
        .arg("not-an-address")
        .output()
        .expect("the server binary runs");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("--state-key"),
        "the key came from the environment and should not be asked for:\n{stderr}"
    );
    assert!(
        stderr.contains("--http"),
        "expected the run to fail on the address instead:\n{stderr}"
    );
}

/// `--ephemeral-key` is the other way to satisfy the requirement, and the one
/// `make run-http` uses so the documented command needs no key generator on
/// `PATH`. Same trick as above to avoid leaving a server running: getting as
/// far as the address means the key requirement was met.
#[test]
fn the_ephemeral_flag_satisfies_the_requirement() {
    let output = server()
        .arg("--ephemeral-key")
        .arg("--http")
        .arg("not-an-address")
        .output()
        .expect("the server binary runs");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("--state-key"),
        "`--ephemeral-key` should stand in for the key:\n{stderr}"
    );
    assert!(
        stderr.contains("--http"),
        "expected the run to fail on the address instead:\n{stderr}"
    );
}

/// `--help` has to work on a machine that has never set the variable, or the
/// first thing a reader does is hit an error instead of the documentation
/// explaining why the key has no default.
#[test]
fn help_does_not_require_the_key() {
    let output = server().arg("--help").output().expect("the binary runs");

    assert_eq!(output.status.code(), Some(0), "`--help` must succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("--state-key"),
        "`--help` does not document the key:\n{stdout}"
    );
}
