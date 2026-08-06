//! The boundary, from outside: what `resume` accepts and what it refuses.
//!
//! Everything here is the same check, the one place a tag becomes a type, put
//! under a different kind of pressure: a tampered token, a foreign key, a
//! foreign principal, a different call, junk that was never sealed, and a
//! well-formed envelope naming a phase no round can end in.
//!
//! The last of those is the interesting one. It verifies, because it is sealed
//! with our own key; the integrity check cannot catch it, and the phase check
//! must.

use std::time::Duration;

use dialogue::{
    AwaitingParty, AwaitingTrip, Binding, BookTrip, Cabin, PartyAnswers, RequestState,
    RequestStateCodec, RequestStateError, ResumeError, Resumed, Session, TripAnswers, resume,
};
use rmcp::model::SealOptions;
use serde_json::json;

const KEY: &[u8] = b"a-32-byte-or-longer-test-signing-key!!!";
const TTL: Duration = Duration::from_mins(15);

fn codec() -> RequestStateCodec {
    RequestStateCodec::new(KEY.to_vec())
}

fn binding() -> Binding {
    Binding::new("alice", "tools/call", "book_trip", br#"{"origin":"TLL"}"#)
}

fn awaiting_trip() -> Session<AwaitingTrip> {
    Session::new().call(BookTrip {
        origin: "TLL".to_string(),
    })
}

fn awaiting_party() -> Session<AwaitingParty> {
    awaiting_trip().respond(TripAnswers {
        destination: "LIS".to_string(),
        dates: "09-01/09-08".to_string(),
    })
}

fn awaiting_confirmation() -> Session<dialogue::AwaitingConfirmation> {
    awaiting_party().respond(PartyAnswers {
        travellers: 2,
        cabin: Cabin::Economy,
    })
}

/// Seals an arbitrary payload with our own key: what an attacker who somehow
/// had the key could send, and what a future version of this crate might send
/// if the tag set ever changed.
fn forge(payload: &serde_json::Value) -> RequestState {
    codec()
        .seal_json_with(
            payload,
            &SealOptions::new()
                .associated_data(binding().as_bytes())
                .ttl(TTL),
        )
        .expect("seals")
        .into()
}

#[test]
fn every_sealable_phase_survives_the_wire_as_itself() {
    let codec = codec();
    let binding = binding();
    let open = |state: RequestState| resume(&state, &codec, &binding).expect("verifies");

    assert!(matches!(
        open(awaiting_trip().seal(&codec, &binding, TTL).expect("seals")),
        Resumed::AwaitingTrip(_)
    ));
    assert!(matches!(
        open(awaiting_party().seal(&codec, &binding, TTL).expect("seals")),
        Resumed::AwaitingParty(_)
    ));
    assert!(matches!(
        open(
            awaiting_confirmation()
                .seal(&codec, &binding, TTL)
                .expect("seals")
        ),
        Resumed::AwaitingConfirmation(_)
    ));
}

#[test]
fn the_state_comes_back_unchanged() {
    let codec = codec();
    let binding = binding();
    let session = awaiting_party();

    let sealed = session.seal(&codec, &binding, TTL).expect("seals");
    let Resumed::AwaitingParty(back) = resume(&sealed, &codec, &binding).expect("verifies") else {
        panic!("sealed in AwaitingParty");
    };
    assert_eq!(back.state(), session.state());
}

/// Sealing takes `&self`, which is what lets the server re-ask a round it could
/// not parse: the session was never consumed.
#[test]
fn sealing_does_not_consume_the_session() {
    let codec = codec();
    let binding = binding();
    let session = awaiting_trip();

    let first = session.seal(&codec, &binding, TTL).expect("seals");
    let second = session.seal(&codec, &binding, TTL).expect("still owned");

    assert_eq!(
        resume(&first, &codec, &binding).expect("verifies"),
        resume(&second, &codec, &binding).expect("verifies"),
    );
}

/// Spec 2026-07-28, MRTR Server Requirements §4: state that fails verification
/// MUST be rejected.
#[test]
fn a_tampered_state_does_not_verify() {
    let codec = codec();
    let binding = binding();
    let sealed = awaiting_trip().seal(&codec, &binding, TTL).expect("seals");

    let mut bytes = sealed.into_inner();
    let last = bytes.pop().expect("non-empty");
    bytes.push(if last == 'A' { 'B' } else { 'A' });

    assert!(matches!(
        resume(&bytes.into(), &codec, &binding),
        Err(ResumeError::Seal(_))
    ));
}

/// A client can echo back anything at all, and most of it will not be a sealed
/// value in the first place. None of these reach the phase check.
#[test]
fn a_value_that_was_never_sealed_is_rejected_before_any_phase_is_read() {
    let codec = codec();
    let binding = binding();

    for junk in [
        "",
        "not-a-request-state",
        "rs1",
        "rs1.",
        "rs1..",
        "rs1.!!!.!!!",
        "rs1.AAAAAAAAAAAA.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        // A JSON envelope, unsealed: what a client would send if it took
        // "opaque string" to mean "string I can write".
        r#"{"phase":"awaiting_trip","state":{"collected":{}}}"#,
    ] {
        assert!(
            matches!(
                resume(&junk.into(), &codec, &binding),
                Err(ResumeError::Seal(_))
            ),
            "`{junk}` must fail verification, not parse"
        );
    }
}

/// Spec §5: reject state presented by a different principal.
#[test]
fn another_principal_cannot_present_our_state() {
    let codec = codec();
    let sealed = awaiting_trip()
        .seal(&codec, &binding(), TTL)
        .expect("seals");

    let mallory = Binding::new("mallory", "tools/call", "book_trip", br#"{"origin":"TLL"}"#);
    assert!(matches!(
        resume(&sealed, &codec, &mallory),
        Err(ResumeError::Seal(_))
    ));
}

/// Spec §5: reject state presented on a request that does not match.
#[test]
fn state_cannot_be_moved_to_a_different_call() {
    let codec = codec();
    let sealed = awaiting_trip()
        .seal(&codec, &binding(), TTL)
        .expect("seals");

    let other_tool = Binding::new("alice", "tools/call", "cancel_trip", br#"{"origin":"TLL"}"#);
    let other_args = Binding::new("alice", "tools/call", "book_trip", br#"{"origin":"HEL"}"#);

    assert!(matches!(
        resume(&sealed, &codec, &other_tool),
        Err(ResumeError::Seal(_))
    ));
    assert!(matches!(
        resume(&sealed, &codec, &other_args),
        Err(ResumeError::Seal(_))
    ));
}

#[test]
fn a_different_key_cannot_open_our_state() {
    let sealed = awaiting_trip()
        .seal(&codec(), &binding(), TTL)
        .expect("seals");
    let theirs = RequestStateCodec::new(b"a-completely-different-signing-key!!!!!".to_vec());

    assert!(matches!(
        resume(&sealed, &theirs, &binding()),
        Err(ResumeError::Seal(_))
    ));
}

/// A blob that verifies but names a phase no round can end in is our own key
/// used against us: the integrity check cannot catch it, and the phase check
/// must.
#[test]
fn a_phase_that_is_never_sealed_is_rejected_even_when_the_seal_is_ours() {
    for phase in ["idle", "done"] {
        let forged = forge(&json!({ "phase": phase, "state": { "collected": {} } }));
        match resume(&forged, &codec(), &binding()) {
            Err(ResumeError::NotResumable { tag }) => assert_eq!(tag, phase),
            other => panic!("expected NotResumable for `{phase}`, got {other:?}"),
        }
    }
}

#[test]
fn a_phase_this_dialogue_does_not_have_is_rejected() {
    let forged = forge(&json!({ "phase": "awaiting_payment", "state": { "collected": {} } }));
    match resume(&forged, &codec(), &binding()) {
        Err(ResumeError::UnknownPhase { tag }) => assert_eq!(tag, "awaiting_payment"),
        other => panic!("expected UnknownPhase, got {other:?}"),
    }
}

/// Spec §5 asks for a TTL. This checks the option is actually threaded through,
/// and that the expiry it stamps is under the tag rather than beside it.
///
/// The codec stamps an absolute expiry into the first eight bytes of the sealed
/// body and covers the whole body with the HMAC, so editing those bytes has to
/// fail verification rather than move the deadline. Comparing two tokens sealed
/// with different TTLs would not show that: they differ, but so would two
/// tokens sealed a millisecond apart.
#[test]
fn the_expiry_is_under_the_tag_and_not_beside_it() {
    let codec = codec();
    let binding = binding();
    let sealed = awaiting_trip()
        .seal(&codec, &binding, Duration::from_mins(1))
        .expect("seals");
    assert!(resume(&sealed, &codec, &binding).is_ok());

    // `rs1.<base64url(be_i64_expiry ‖ payload)>.<base64url(tag)>`, so the first
    // character of the body carries the top bits of the expiry and nothing
    // else. Raising it is the edit an attacker wants; it must not verify.
    let raw = sealed.into_inner();
    let (head, rest) = raw.split_at(4);
    assert_eq!(head, "rs1.", "the sealed format is the one this test edits");

    let first = rest.chars().next().expect("a body");
    let extended = format!(
        "{head}{}{}",
        if first == 'A' { 'B' } else { 'A' },
        &rest[first.len_utf8()..]
    );

    assert!(
        matches!(
            resume(&extended.into(), &codec, &binding),
            Err(ResumeError::Seal(_))
        ),
        "an expiry pushed into the future must fail the integrity check"
    );
}

/// Spec §5 wants *"a short expiry (TTL)"*. The test above proves the stamp is
/// under the tag; this one proves the deadline is enforced, which is a
/// different claim and the one `docs/LIMITS.md` rests its replay argument on.
///
/// It has to name `Expired` rather than `ResumeError::Seal(_)`. Every other
/// seal test in this file matches the outer variant, so an expiry that fired
/// for the wrong reason — or one that never fired while some other check did —
/// would satisfy all of them.
///
/// `Duration::ZERO` is a real deadline and not "no expiry": the codec stamps
/// `now + ttl` and reserves `0` for the absent case, so a zero TTL lapses on
/// the next millisecond. The sleep is what makes `now > expiry` true; it is
/// generous because a coarse system clock is the only way this could flake.
#[test]
fn a_request_state_whose_ttl_has_elapsed_is_refused() {
    let codec = codec();
    let binding = binding();

    // Not vacuous: the same session, sealed with a live TTL, opens.
    let live = awaiting_trip().seal(&codec, &binding, TTL).expect("seals");
    assert!(resume(&live, &codec, &binding).is_ok());

    let lapsed = awaiting_trip()
        .seal(&codec, &binding, Duration::ZERO)
        .expect("seals");
    std::thread::sleep(Duration::from_millis(20));

    match resume(&lapsed, &codec, &binding) {
        Err(ResumeError::Seal(RequestStateError::Expired)) => {}
        other => panic!("expected the elapsed TTL to be refused as Expired, got {other:?}"),
    }
}
