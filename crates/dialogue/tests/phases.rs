//! The generated phase algebra, exercised through the public API.
//!
//! These tests moved out of the crate when the phase algebra started being
//! generated: they check what `contract/booking.dialogue` produces, so they
//! belong outside the thing under test. What they assert did not change, which
//! is the point: phase 2 was a refactor against a suite that already existed.

use dialogue::{
    AwaitingConfirmation, AwaitingParty, AwaitingTrip, BookTrip, Cabin, ConfirmAnswers, Confirmed,
    Done, Idle, PartyAnswers, Phase, Session, TripAnswers,
};

/// The source of truth, read for the declarations it makes.
const CONTRACT: &str = include_str!("../../../contract/booking.dialogue");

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

fn start() -> Session<AwaitingTrip> {
    Session::new().call(BookTrip {
        origin: "TLL".to_string(),
    })
}

#[test]
fn the_legal_dialogue_compiles_and_runs() {
    let booked = start().respond(trip()).respond(party());
    let Confirmed::Booked(done) = booked.respond(ConfirmAnswers { confirm: true }) else {
        panic!("confirming books");
    };

    let booking = done.result();
    assert!(booking.booking_ref.starts_with("BK-"));
    assert_eq!(booking.quote_cents, 70_000);
}

#[test]
fn declining_the_quote_returns_to_the_first_round() {
    let session = start().respond(trip()).respond(party());
    let Confirmed::Amend(again) = session.respond(ConfirmAnswers { confirm: false }) else {
        panic!("declining amends");
    };

    // The type says AwaitingTrip; the state agrees.
    assert_eq!(again.state().get("destination"), None);
    assert_eq!(again.state().get("origin"), Some("TLL"));
}

#[test]
fn a_second_pass_through_the_cycle_reaches_a_different_booking() {
    let first = start().respond(trip()).respond(party());
    let Confirmed::Amend(again) = first.respond(ConfirmAnswers { confirm: false }) else {
        panic!("declining amends");
    };

    let mut elsewhere = trip();
    elsewhere.destination = "OSL".to_string();
    let Confirmed::Booked(done) = again
        .respond(elsewhere)
        .respond(party())
        .respond(ConfirmAnswers { confirm: true })
    else {
        panic!("confirming books");
    };

    let Confirmed::Booked(straight) = start()
        .respond(trip())
        .respond(party())
        .respond(ConfirmAnswers { confirm: true })
    else {
        panic!("confirming books");
    };

    assert_ne!(done.result().booking_ref, straight.result().booking_ref);
}

#[test]
fn the_dialogue_is_deterministic() {
    let run = || {
        let Confirmed::Booked(done) = start()
            .respond(trip())
            .respond(party())
            .respond(ConfirmAnswers { confirm: true })
        else {
            panic!("confirming books");
        };
        done.result()
    };

    let first = run();
    for _ in 0..20 {
        assert_eq!(run(), first);
    }
}

/// A session is moved between threads by the server between rounds, so the
/// marker must not make it thread-hostile. `PhantomData<fn() -> P>` is what
/// keeps this true for any phase.
#[test]
fn a_session_is_send_and_sync_in_every_phase() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Session<Idle>>();
    assert_send_sync::<Session<AwaitingTrip>>();
    assert_send_sync::<Session<AwaitingParty>>();
    assert_send_sync::<Session<AwaitingConfirmation>>();
    assert_send_sync::<Session<Done>>();
}

/// Two phases sharing a tag would make `resume` return the wrong one, and
/// nothing else here would notice.
///
/// The list is this file's, and its being a list is the limit: it can only
/// disagree about the phases it names, so a *sixth* phase colliding with one of
/// these is not something it can see. What can is the contract compiler, which
/// now rejects two declarations deriving one tag before either reaches Rust
/// (`parse.rs::validate_derived_names`, and
/// `two_phases_whose_tags_collide_are_rejected` beside it). This test is the
/// second reading of the same fact, on the emitted constants rather than on the
/// contract, and it is kept for that: the count below is what tells you the
/// list has stopped describing the contract.
#[test]
fn every_phase_has_a_distinct_tag() {
    let tags = [
        Idle::TAG,
        AwaitingTrip::TAG,
        AwaitingParty::TAG,
        AwaitingConfirmation::TAG,
        Done::TAG,
    ];
    assert_eq!(
        tags.len(),
        CONTRACT
            .lines()
            .filter(|line| line.trim().starts_with("phase "))
            .count(),
        "the contract declares a phase this test does not name"
    );

    let mut distinct = tags.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        tags.len(),
        "duplicate phase tag in {tags:?}"
    );
}

/// The set `resume` can return is the set that can be sealed, and the contract
/// derives both from the same fact: a phase is sealable when it asks something.
/// That `Idle` and `Done` are *not* is proved in `crates/illegal-dialogues`.
#[test]
fn the_sealable_phases_are_the_ones_a_round_can_end_in() {
    fn assert_sealable<P: dialogue::Sealable>() {}
    assert_sealable::<AwaitingTrip>();
    assert_sealable::<AwaitingParty>();
    assert_sealable::<AwaitingConfirmation>();
}

/// The forms the contract declares are the ones the server may ask, and their
/// keys are what the generated parsers look for.
///
/// The schema is checked for the shape a `requestedSchema` is allowed to have,
/// not for a `$schema` declaring a JSON Schema dialect. The spec calls the
/// subset restricted without listing what is out of it, so the three keys here
/// are what both SDKs accept; `emit::schema` is the authority and
/// `docs/CONTRACT.md` has the reasoning.
#[test]
fn every_form_carries_its_key_message_and_schema() {
    for (form, key) in [
        (dialogue::forms::TRIP, "trip"),
        (dialogue::forms::PARTY, "party"),
        (dialogue::forms::CONFIRM, "confirm"),
    ] {
        assert_eq!(form.key, key);
        assert!(!form.message.is_empty(), "`{key}` has no message");

        let schema: serde_json::Value =
            serde_json::from_str(form.schema).expect("the published schema is valid JSON");
        let keys: std::collections::BTreeSet<&str> = schema
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();

        assert_eq!(
            keys,
            std::collections::BTreeSet::from(["type", "properties", "required"]),
            "`{key}` does not publish the elicitation subset"
        );
    }
}

/// What the server publishes is not the string the emitter wrote.
///
/// `AskForm::request` parses `schema` into `rmcp::model::ElicitationSchema`, a
/// typed model of the elicitation subset with fields for `type`, `title`,
/// `properties`, `required` and `description` and nothing else. There is no
/// `deny_unknown_fields`, so anything outside that set is dropped by `serde`
/// without a diagnostic, and what reaches the wire is the re-serialisation.
///
/// So "the published schema and the committed one cannot drift" is a property
/// of *this round trip*, not of the emitter, and nothing held it before: the
/// emitter wrote `$schema` for as long as it existed, `serde` dropped it every
/// time, and three files described a key no elicitation ever carried.
///
/// The equality is over parsed values rather than bytes on purpose. `rmcp`
/// orders an object's keys by its own field order and its `properties` by
/// `BTreeMap`, neither of which is the contract's order; what has to survive is
/// the content.
#[test]
fn every_form_survives_the_round_trip_the_server_puts_it_through() {
    for (form, key) in [
        (dialogue::forms::TRIP, "trip"),
        (dialogue::forms::PARTY, "party"),
        (dialogue::forms::CONFIRM, "confirm"),
    ] {
        let committed: serde_json::Value =
            serde_json::from_str(form.schema).expect("the committed schema is valid JSON");

        let typed: rmcp::model::ElicitationSchema = serde_json::from_str(form.schema)
            .unwrap_or_else(|e| panic!("`{key}` is not a valid elicitation schema: {e}"));
        let published = serde_json::to_value(&typed).expect("an elicitation schema serialises");

        assert_eq!(
            published, committed,
            "`{key}` is not what the server publishes: the round trip through \
             `ElicitationSchema` changed it"
        );
    }
}

/// The other half of the test above, and the reason it exists: a key outside
/// the subset does not fail, it *vanishes*.
///
/// This is the exact schema the emitter used to write, with the three keys that
/// have been removed from the elicitation dialect over two fixes. `serde` keeps
/// the one `ElicitationSchema` models and silently drops the two it does not,
/// so a server emitting this published something no file in the tree described
/// and nothing reported the difference.
///
/// Worth pinning rather than remembering: it is the whole argument for the
/// round trip being the gate, and `docs/DEVIATIONS.md` rests on it.
#[test]
fn a_key_outside_the_subset_is_dropped_rather_than_refused() {
    let over_full = r#"{
      "$schema": "https://json-schema.org/draft/2020-12/schema",
      "title": "Confirm",
      "type": "object",
      "additionalProperties": false,
      "properties": { "confirm": { "type": "boolean" } },
      "required": ["confirm"]
    }"#;

    let typed: rmcp::model::ElicitationSchema =
        serde_json::from_str(over_full).expect("unknown keys are not an error");
    let published = serde_json::to_value(&typed).expect("an elicitation schema serialises");
    let keys: std::collections::BTreeSet<&str> = published
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();

    // `title` is the one of the three that survives, which is why a strict
    // client refused over it: the other two never reached the wire.
    assert_eq!(
        keys,
        std::collections::BTreeSet::from(["title", "type", "properties", "required"]),
        "the round trip no longer drops what it used to: {published}"
    );
}

/// The bound the contract declares is the bound the parser enforces, and the
/// bound the schema publishes. One source, three places it shows up.
#[test]
fn the_declared_range_reaches_both_the_schema_and_the_parser() {
    assert!(dialogue::forms::PARTY.schema.contains("\"minimum\": 1"));
    assert!(dialogue::forms::PARTY.schema.contains("\"maximum\": 9"));

    let mut responses = rmcp::model::InputResponses::new();
    responses.insert(
        "party".to_string(),
        serde_json::json!({
            "action": "accept",
            "content": { "travellers": 12, "cabin": "economy" }
        }),
    );
    assert_eq!(
        PartyAnswers::parse(Some(&responses)).expect_err("12 is outside 1..9"),
        dialogue::AnswerError::OutOfRange {
            key: "party",
            field: "travellers",
            min: 1,
            max: 9
        }
    );
}
