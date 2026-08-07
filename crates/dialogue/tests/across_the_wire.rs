//! The claim, end to end: a dialogue that crosses the wire between every round
//! reaches the same booking as one that never leaves memory.
//!
//! The unit tests in `crates/dialogue` check the pieces: that a phase survives
//! sealing, that a tampered blob is rejected, that the binding is unambiguous.
//! What they do not check is the thing the article actually claims: that the
//! phase graph and the envelope agree, round after round, and that no state is
//! kept anywhere in between.
//!
//! So these tests hold nothing across a round. Each one seals, drops everything,
//! and continues from the string alone, which is what a stateless MRTR server
//! does, and what makes the reattach scene in phase 5 a demonstration rather
//! than a trick.
//!
//! One of them proves a *limit* instead of a guarantee. That is deliberate:
//! `docs/LIMITS.md` says the seal bounds replay but does not make a state
//! single-use, and a limit that is only written down is a limit nobody checks.

use std::time::Duration;

use dialogue::{
    Binding, BookTrip, Booking, Cabin, ConfirmAnswers, Confirmed, PartyAnswers, RequestState,
    RequestStateCodec, Resumed, Sealable, Session, TripAnswers, resume,
};

/// The per-deployment secret. Every instance has the same one and nothing else
/// in common; that is the entire mechanism behind resuming elsewhere.
const KEY: &[u8] = b"a-32-byte-or-longer-test-signing-key!!!";
const TTL: Duration = Duration::from_mins(15);

/// A fresh codec each time, to make the point that no instance state survives:
/// two of these are two different servers that happen to share a secret.
fn instance() -> RequestStateCodec {
    RequestStateCodec::new(KEY.to_vec())
}

fn binding() -> Binding {
    Binding::new("alice", "tools/call", "book_trip", br#"{"origin":"TLL"}"#)
}

fn opening() -> BookTrip {
    BookTrip {
        origin: "TLL".to_string(),
    }
}

fn trip() -> TripAnswers {
    TripAnswers {
        destination: "LIS".to_string(),
        dates: "2026-09-01/2026-09-08".to_string(),
    }
}

fn party() -> PartyAnswers {
    PartyAnswers {
        travellers: 2,
        cabin: Cabin::Economy,
    }
}

/// The whole dialogue, held in one process from beginning to end.
fn in_memory() -> Booking {
    let session = Session::new()
        .call(opening())
        .respond(trip())
        .respond(party());
    match session.respond(ConfirmAnswers { confirm: true }) {
        Confirmed::Booked(done) => done.result(),
        Confirmed::Amend(_) => panic!("confirming books"),
    }
}

/// The same dialogue, where every round is served by a different instance and
/// the only thing carried between them is the opaque string.
fn across_the_wire() -> Booking {
    let carried = seal_only(Session::new().call(opening()));

    let carried = match resume_at(&carried) {
        Resumed::AwaitingTrip(session) => seal_only(session.respond(trip())),
        other => panic!("expected AwaitingTrip, got {other:?}"),
    };

    let carried = match resume_at(&carried) {
        Resumed::AwaitingParty(session) => seal_only(session.respond(party())),
        other => panic!("expected AwaitingParty, got {other:?}"),
    };

    match resume_at(&carried) {
        Resumed::AwaitingConfirmation(session) => {
            match session.respond(ConfirmAnswers { confirm: true }) {
                Confirmed::Booked(done) => done.result(),
                Confirmed::Amend(_) => panic!("confirming books"),
            }
        }
        other => panic!("expected AwaitingConfirmation, got {other:?}"),
    }
}

/// Seals and drops the session: after this the only thing left is the string.
///
/// The `drop` is the point of the helper, not tidiness. Taking the session by
/// value and destroying it is what models a stateless server finishing a
/// request, and it is why these tests cannot accidentally carry a live
/// dialogue from one round to the next.
fn seal_only<P: Sealable>(session: Session<P>) -> RequestState {
    let carried = session
        .seal(&instance(), &binding(), TTL)
        .expect("a live round seals");
    drop(session);
    carried
}

/// Opens on a fresh instance that has never seen this dialogue before.
fn resume_at(carried: &RequestState) -> Resumed {
    resume(carried, &instance(), &binding()).expect("our own state verifies")
}

#[test]
fn a_dialogue_completes_identically_whether_or_not_it_crosses_the_wire() {
    assert_eq!(across_the_wire(), in_memory());
}

#[test]
fn the_booking_is_reached_without_any_instance_holding_state_between_rounds() {
    let booking = across_the_wire();
    assert!(booking.booking_ref.starts_with("BK-"));
    assert_eq!(booking.quote_cents, 70_000);
}

/// Spec 2026-07-28, MRTR Error Handling: *"the server SHOULD respond with a new
/// `InputRequiredResult` requesting the missing information again, rather than
/// returning an error."*
///
/// Here that is not a special case. The parse fails before the transition runs,
/// so the session was never consumed and the same round can be sealed again.
/// The recovery falls out of ownership.
#[test]
fn a_round_that_could_not_be_parsed_is_asked_again_and_the_dialogue_survives_it() {
    let carried = seal_only(Session::new().call(opening()));

    // Round one arrives, and the traveller declines it.
    let asked_again = match resume_at(&carried) {
        Resumed::AwaitingTrip(session) => {
            let declined = declined_response();
            let error =
                TripAnswers::parse(Some(&declined)).expect_err("a decline is not an answer");
            assert!(error.should_reask(), "a decline is asked again, not fatal");

            // `session` is still ours: nothing consumed it.
            seal_only(session)
        }
        other => panic!("expected AwaitingTrip, got {other:?}"),
    };

    // The dialogue is in exactly the same phase, and finishes normally.
    let carried = match resume_at(&asked_again) {
        Resumed::AwaitingTrip(session) => seal_only(session.respond(trip())),
        other => panic!("still AwaitingTrip, got {other:?}"),
    };
    let carried = match resume_at(&carried) {
        Resumed::AwaitingParty(session) => seal_only(session.respond(party())),
        other => panic!("expected AwaitingParty, got {other:?}"),
    };
    let booking = match resume_at(&carried) {
        Resumed::AwaitingConfirmation(session) => {
            match session.respond(ConfirmAnswers { confirm: true }) {
                Confirmed::Booked(done) => done.result(),
                Confirmed::Amend(_) => panic!("confirming books"),
            }
        }
        other => panic!("expected AwaitingConfirmation, got {other:?}"),
    };

    assert_eq!(booking, in_memory());
}

/// The dialogue has a back edge, and the back edge has to survive the wire like
/// any other. A cycle is where a hand-rolled phase graph usually breaks.
#[test]
fn the_amend_cycle_survives_the_wire() {
    let carried = seal_only(
        Session::new()
            .call(opening())
            .respond(trip())
            .respond(party()),
    );

    let back_at_the_start = match resume_at(&carried) {
        Resumed::AwaitingConfirmation(session) => {
            match session.respond(ConfirmAnswers { confirm: false }) {
                Confirmed::Amend(again) => seal_only(again),
                Confirmed::Booked(_) => panic!("declining amends"),
            }
        }
        other => panic!("expected AwaitingConfirmation, got {other:?}"),
    };

    // The phase came back as the first round, and the derived facts are gone.
    match resume_at(&back_at_the_start) {
        Resumed::AwaitingTrip(session) => {
            assert_eq!(session.state().get("origin"), Some("TLL"));
            assert_eq!(session.state().get("destination"), None);
            assert_eq!(session.state().get("quote_cents"), None);
        }
        other => panic!("expected AwaitingTrip after amending, got {other:?}"),
    }
}

/// A stated limit, checked rather than asserted.
///
/// SEP-2322 is explicit that the measures it prescribes *"bound the replay
/// window and prevent cross-user and cross-request reuse, but do not by
/// themselves guarantee single-use"*, and that a server needing at-most-once
/// **MUST** enforce it server-side. This demo does not, because that would
/// bring back the session store part 1 measured, so an earlier round, kept and
/// presented again, forks the dialogue into two valid bookings.
///
/// The types have nothing to say about this, and the article says so.
#[test]
fn an_earlier_round_presented_again_forks_the_dialogue() {
    let after_round_one = seal_only(Session::new().call(opening()).respond(trip()));

    let finish_with = |cabin: Cabin| match resume_at(&after_round_one) {
        Resumed::AwaitingParty(session) => {
            let session = session.respond(PartyAnswers {
                travellers: 2,
                cabin,
            });
            match session.respond(ConfirmAnswers { confirm: true }) {
                Confirmed::Booked(done) => done.result(),
                Confirmed::Amend(_) => panic!("confirming books"),
            }
        }
        other => panic!("expected AwaitingParty, got {other:?}"),
    };

    let economy = finish_with(Cabin::Economy);
    let business = finish_with(Cabin::Business);

    assert_ne!(economy.booking_ref, business.booking_ref);
    assert_ne!(economy.quote_cents, business.quote_cents);
    // The two figures the article quotes; pricing is deterministic on purpose.
    assert_eq!(economy.quote_cents, 70_000);
    assert_eq!(business.quote_cents, 115_000);
}

/// An `elicitation/create` result carrying a refusal. The content is present
/// and well formed; only `action` says it is not an answer.
fn declined_response() -> rmcp::model::InputResponses {
    let mut responses = rmcp::model::InputResponses::new();
    responses.insert(
        "trip".to_string(),
        serde_json::json!({
            "action": "decline",
            "content": { "destination": "LIS", "dates": "2026-09-01/2026-09-08" }
        }),
    );
    responses
}
