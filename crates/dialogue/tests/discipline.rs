//! The rule the hand-written half is held to, as a test.
//!
//! *A human can write a state update; a human cannot write a transition.*
//! That is the sentence the whole design rests on, and it is the kind of
//! sentence that stays true right up until somebody adds one convenient
//! `if phase == Done` to the business logic. Nothing about that would fail to
//! compile; the contract would stop being the only thing that decides which
//! phase follows which.
//!
//! So it is checked. The phase names come from the contract rather than from
//! a list here, because a list here would be the second source of truth this
//! repository exists to argue against.
//!
//! The second rule here is the one about untrusted input: `action == "accept"`
//! is decided in exactly one function. That claim had prose and `pub(crate)`
//! behind it and nothing else, while the structurally identical claim about
//! `resume` has a counting test in the emitter. This file closes the asymmetry.

use pretty_assertions::assert_eq;

/// The business logic: the only hand-written file that is neither the
/// protocol runtime nor generated.
const LOGIC: &str = include_str!("../src/logic.rs");

/// The wire boundary: where untyped JSON becomes an answer.
const WIRE: &str = include_str!("../src/wire.rs");

/// The rest of the hand-written crate, so the scan is over all of it.
const STATE: &str = include_str!("../src/state.rs");
const LIB: &str = include_str!("../src/lib.rs");

/// The phase algebra, as this build actually generated it.
const GENERATED: &str = include_str!(concat!(env!("OUT_DIR"), "/booking.rs"));

/// The source of truth, read for the names it declares.
const CONTRACT: &str = include_str!("../../../contract/booking.dialogue");

/// Every `phase X` the contract declares.
fn phase_names() -> Vec<&'static str> {
    CONTRACT
        .lines()
        .filter_map(|line| line.trim().strip_prefix("phase "))
        .filter_map(|rest| rest.split_whitespace().next())
        .collect()
}

/// Every `ask X` the contract declares, as the state function it generates.
///
/// Derived rather than listed, for the reason in the module docs: the list of
/// functions `logic.rs` has to provide is the contract's to decide, and a copy
/// of it here would go stale in the one direction this file exists to catch —
/// a form added to the contract, the function forgotten, and the failure
/// arriving in `OUT_DIR` instead.
fn expected_state_functions() -> Vec<String> {
    let mut names = vec!["fn on_call(".to_string(), "fn finish(".to_string()];
    names.extend(
        CONTRACT
            .lines()
            .filter_map(|line| line.trim().strip_prefix("ask "))
            .filter_map(|rest| rest.split_whitespace().next())
            .map(|form| format!("fn on_{}(", snake_case(form))),
    );
    names
}

/// The contract compiler's `snake_case`, for the names it derives.
fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Whether `code` names `identifier` as an identifier rather than inside a
/// longer one.
///
/// A substring test says `logic.rs` names the phase `Confirm` the moment it
/// imports `ConfirmAnswers`, which is a name the emitter *requires* it to use.
/// The rule is about naming a phase, so the check has to be about identifiers.
fn names_identifier(code: &str, identifier: &str) -> bool {
    code.match_indices(identifier).any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let after = code[at + identifier.len()..].chars().next();
        let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        boundary(before) && boundary(after)
    })
}

/// Strips comments and doc comments: prose may name a phase; that is what
/// prose is for, and only code is under the rule.
fn code_of(source: &str) -> String {
    source
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_contract_declares_the_phases_this_test_looks_for() {
    // A guard on the guard: if the parser of this file ever stops finding
    // phases, every assertion below would pass vacuously.
    let names = phase_names();
    assert_eq!(names.len(), 5, "found {names:?}");
    assert!(names.contains(&"Idle") && names.contains(&"Done"));
}

#[test]
fn the_business_logic_names_no_phase() {
    let code = code_of(LOGIC);
    for phase in phase_names() {
        assert!(
            !names_identifier(&code, phase),
            "`{phase}` is named in src/logic.rs; a state update must not know \
             which round it runs in: the contract decides that"
        );
    }
}

/// The guard on the guard, in the other direction: an identifier check that
/// matched nothing would pass this file vacuously, and one that matched
/// substrings would fail it on names the emitter requires.
#[test]
fn the_identifier_check_reads_identifiers_and_not_substrings() {
    assert!(names_identifier("let x = Confirm;", "Confirm"));
    assert!(names_identifier("Confirm", "Confirm"));
    assert!(!names_identifier("use crate::ConfirmAnswers;", "Confirm"));
    assert!(!names_identifier("fn on_confirm()", "Confirm"));
}

/// The signatures the generated transitions call by name. If one is renamed
/// or its shape drifts, the generated code stops compiling, but it stops
/// compiling in `OUT_DIR`, where the error is harder to read than this.
#[test]
fn the_state_functions_the_contract_expects_are_all_here() {
    let code = code_of(LOGIC);
    let expected = expected_state_functions();
    assert!(
        expected.len() >= 4,
        "the contract parser here found almost nothing: {expected:?}"
    );
    for name in expected {
        assert!(code.contains(&name), "`{name}` is missing");
    }
}

/// `DialogState -> DialogState`, and nothing wider: the logic never takes or
/// returns a `Session`, which is what keeps it unable to move a dialogue from
/// one phase to another.
#[test]
fn the_business_logic_never_touches_a_session() {
    let code = code_of(LOGIC);
    assert!(!code.contains("Session"), "src/logic.rs mentions Session");
    assert!(!code.contains("Resumed"), "src/logic.rs mentions Resumed");
}

/// The key that decides whether `content` may be read at all.
const ACTION: &str = "\"action\"";

/// Library code only: comments stripped, and everything from the inline test
/// module down removed. A test may name whatever it is testing.
fn library_code(source: &str) -> String {
    let library = source.split("#[cfg(test)]").next().unwrap_or_default();
    code_of(library)
}

/// `action` is read in exactly one function, and it is `accepted_content`.
///
/// The spec's `InputResponses` is untyped JSON that also records refusals, so
/// `content` is meaningful only after `action` says `accept`. One reader is
/// what makes that order a property of the crate instead of a habit: a second
/// one is how the check comes back as *nearly* the same check, minus the
/// branch nobody remembered.
///
/// The generated code is scanned too. It has no reason to read the key today —
/// its parsers call `wire::accepted_content` — and this is what keeps it that
/// way when the emitter grows.
///
/// The conformance fixtures in `crates/server` are the stated exception and are
/// out of scope here by construction: they are a different crate, written
/// against the raw wire types on purpose.
#[test]
fn the_action_is_read_in_exactly_one_function() {
    for (name, source) in [
        ("src/logic.rs", LOGIC),
        ("src/state.rs", STATE),
        ("src/lib.rs", LIB),
        ("the generated phase algebra", GENERATED),
    ] {
        assert!(
            !library_code(source).contains(ACTION),
            "{name} reads `action`; only wire.rs may"
        );
    }

    let wire = library_code(WIRE);
    assert_eq!(
        wire.matches(ACTION).count(),
        1,
        "src/wire.rs does not read `action` exactly once"
    );

    // Which function it sits in, so the count cannot be satisfied by moving the
    // read somewhere that skips the check.
    let preceding = &wire[..wire.find(ACTION).expect("the count found it")];
    let start = preceding.rfind("fn ").expect("the read sits in a function");
    let reader: String = preceding[start + "fn ".len()..]
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    assert_eq!(reader, "accepted_content");
}
