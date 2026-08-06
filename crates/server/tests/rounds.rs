//! The handler, one round at a time.
//!
//! The demo shows the happy path and the scene shows it crossing a process
//! boundary. What neither of them asserts is what the server does when a client
//! misbehaves, which is most of what a server is for.

use std::time::Duration;

use dialogue::{Booking, Capability, Elicitation, TOOL};
use rmcp::model::{CallToolRequestParams, CallToolResponse, ClientCapabilities, InputResponses};
use serde_json::json;
use server::BookingServer;

const KEY: &[u8] = b"a-32-byte-or-longer-test-signing-key!!!";
const PRINCIPAL: &str = "alice";

fn instance() -> BookingServer {
    BookingServer::new(KEY)
}

/// The capability witness the handler demands (Server Requirement 7). These
/// tests play a client that declared elicitation, so the proof exists; a client
/// that did not is refused before `round` runs, in `call_tool`.
fn proof() -> Capability<Elicitation> {
    let declared = ClientCapabilities::builder().enable_elicitation().build();
    Capability::for_client(&declared).expect("the capability is declared")
}

/// The opening call, and every retry of it: MRTR re-sends the original
/// parameters, so this is what the binding is computed over every round.
fn call() -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(TOOL);
    request.arguments = Some(rmcp::model::object(json!({ "origin": "TLL" })));
    request
}

fn answered(state: &str, key: &str, content: &serde_json::Value) -> CallToolRequestParams {
    let mut request = call();
    request.request_state = Some(state.to_string());
    let mut responses = InputResponses::new();
    responses.insert(
        key.to_string(),
        json!({ "action": "accept", "content": content }),
    );
    request.input_responses = Some(responses);
    request
}

fn refused(state: &str, key: &str, action: &str) -> CallToolRequestParams {
    let mut request = call();
    request.request_state = Some(state.to_string());
    let mut responses = InputResponses::new();
    responses.insert(key.to_string(), json!({ "action": action }));
    request.input_responses = Some(responses);
    request
}

/// The `requestState` and the form key of an `InputRequiredResult`.
fn asked(response: &CallToolResponse) -> (String, String) {
    let CallToolResponse::InputRequired(result) = response else {
        panic!("expected the server to ask something, got {response:?}");
    };
    let key = result
        .input_requests
        .as_ref()
        .and_then(|requests| requests.keys().next().cloned())
        .expect("the server asked a form");
    (
        result.request_state.clone().expect("a state to echo back"),
        key,
    )
}

fn booking(response: &CallToolResponse) -> Booking {
    let CallToolResponse::Complete(result) = response else {
        panic!("expected a completed booking, got {response:?}");
    };
    serde_json::from_value(
        result
            .structured_content
            .clone()
            .expect("a booking carries structuredContent"),
    )
    .expect("the result matches the published schema")
}

#[test]
fn the_opening_call_asks_the_first_form_and_hands_back_a_state() {
    let (state, key) = asked(
        &instance()
            .round(PRINCIPAL, &call(), proof())
            .expect("opens"),
    );
    assert_eq!(key, "trip");
    assert!(!state.is_empty());
}

#[test]
fn a_dialogue_completes_round_by_round() {
    let server = instance();

    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));
    assert_eq!(key, "trip");

    let (state, key) = asked(
        &server
            .round(
                PRINCIPAL,
                &answered(
                    &state,
                    &key,
                    &json!({ "destination": "LIS", "dates": "09-01/09-08" }),
                ),
                proof(),
            )
            .expect("round one"),
    );
    assert_eq!(key, "party");

    let (state, key) = asked(
        &server
            .round(
                PRINCIPAL,
                &answered(
                    &state,
                    &key,
                    &json!({ "travellers": 2, "cabin": "economy" }),
                ),
                proof(),
            )
            .expect("round two"),
    );
    assert_eq!(key, "confirm");

    let booked = booking(
        &server
            .round(
                PRINCIPAL,
                &answered(&state, &key, &json!({ "confirm": true })),
                proof(),
            )
            .expect("round three"),
    );
    assert!(booked.booking_ref.starts_with("BK-"));
    assert_eq!(booked.quote_cents, 70_000);
}

/// Spec 2026-07-28, MRTR Error Handling: *"the server SHOULD respond with a new
/// `InputRequiredResult` requesting the missing information again, rather than
/// returning an error."*
#[test]
fn a_declined_round_is_asked_again_rather_than_answered_with_an_error() {
    let server = instance();
    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));

    let (again, same_key) = asked(
        &server
            .round(PRINCIPAL, &refused(&state, &key, "decline"), proof())
            .expect("a decline is not a failure"),
    );
    assert_eq!(same_key, key, "the same round is asked again");
    assert!(!again.is_empty());
}

/// A missing answer is the same case as a declined one: the client is still in
/// the dialogue, it just did not supply what was asked.
#[test]
fn a_round_answered_with_nothing_is_asked_again() {
    let server = instance();
    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));

    let mut bare = call();
    bare.request_state = Some(state);
    let (_, same_key) = asked(
        &server
            .round(PRINCIPAL, &bare, proof())
            .expect("still in the dialogue"),
    );
    assert_eq!(same_key, key);
}

/// A cancellation is the one outcome that is not a gap to be filled.
#[test]
fn a_cancelled_round_ends_the_call() {
    let server = instance();
    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));

    let error = server
        .round(PRINCIPAL, &refused(&state, &key, "cancel"), proof())
        .expect_err("a cancellation ends it");
    assert!(error.message.contains("cancel"), "{}", error.message);
}

/// The bound the contract declares reaches the wire: `int(1..9)` is published
/// as `minimum`/`maximum`, and a client that ignores it is asked again.
#[test]
fn an_answer_outside_the_published_range_is_refused_and_re_asked() {
    let server = instance();
    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));
    let (state, key) = asked(
        &server
            .round(
                PRINCIPAL,
                &answered(&state, &key, &json!({ "destination": "LIS", "dates": "x" })),
                proof(),
            )
            .expect("round one"),
    );

    let (_, same_key) = asked(
        &server
            .round(
                PRINCIPAL,
                &answered(
                    &state,
                    &key,
                    &json!({ "travellers": 4000, "cabin": "economy" }),
                ),
                proof(),
            )
            .expect("out of range is not fatal"),
    );
    assert_eq!(same_key, "party", "the party round is asked again");
}

/// Spec §5: state presented by a different principal is rejected. The binding
/// is composed once, in the handler, and everything downstream just carries it.
#[test]
fn one_callers_state_is_useless_to_another() {
    let server = instance();
    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));

    let error = server
        .round(
            "mallory",
            &answered(&state, &key, &json!({ "destination": "LIS", "dates": "x" })),
            proof(),
        )
        .expect_err("a different principal cannot continue this dialogue");
    assert!(error.message.contains("verify"), "{}", error.message);
}

/// The retry is the original request plus answers, so changing the arguments
/// makes it a different call, and the seal says so.
#[test]
fn a_retry_that_changed_the_arguments_does_not_verify() {
    let server = instance();
    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));

    let mut altered = answered(&state, &key, &json!({ "destination": "LIS", "dates": "x" }));
    altered.arguments = Some(rmcp::model::object(json!({ "origin": "HEL" })));

    assert!(server.round(PRINCIPAL, &altered, proof()).is_err());
}

/// Two instances share a key and nothing else. This is the reattach scene
/// without the processes.
#[test]
fn any_instance_with_the_key_can_continue_any_other_instances_dialogue() {
    let (state, key) = asked(
        &instance()
            .round(PRINCIPAL, &call(), proof())
            .expect("opens"),
    );

    let elsewhere = instance();
    let (_, next) = asked(
        &elsewhere
            .round(
                PRINCIPAL,
                &answered(&state, &key, &json!({ "destination": "LIS", "dates": "x" })),
                proof(),
            )
            .expect("a fresh instance continues it"),
    );
    assert_eq!(next, "party");
}

/// Spec §5 wants a short expiry, and `with_ttl` is what a deployment sets it
/// with. `seal.rs` proves the codec enforces the deadline; this proves the flag
/// reaches it, so a server configured with a TTL actually refuses a state that
/// outlived it instead of carrying the setting nowhere.
///
/// `Duration::ZERO` is a real deadline rather than "no expiry"; the sleep is
/// what makes the deadline elapse.
#[test]
fn a_state_issued_by_a_server_with_an_elapsed_ttl_is_refused() {
    let server = instance().with_ttl(Duration::ZERO);
    let (state, key) = asked(&server.round(PRINCIPAL, &call(), proof()).expect("opens"));

    std::thread::sleep(Duration::from_millis(20));

    let error = server
        .round(
            PRINCIPAL,
            &answered(&state, &key, &json!({ "destination": "LIS", "dates": "x" })),
            proof(),
        )
        .expect_err("a state whose TTL has elapsed cannot continue the dialogue");
    assert!(error.message.contains("expired"), "{}", error.message);
}

#[test]
fn the_published_tool_carries_the_schemas_the_contract_emitted() {
    let tool = BookingServer::tool();
    assert_eq!(tool.name, TOOL);
    assert!(tool.output_schema.is_some());
    assert_eq!(
        tool.input_schema.get("title").and_then(|v| v.as_str()),
        Some("BookTrip")
    );
}

#[test]
fn a_call_to_some_other_tool_is_refused() {
    let mut elsewhere = call();
    elsewhere.name = "cancel_trip".into();
    assert!(instance().round(PRINCIPAL, &elsewhere, proof()).is_err());
}
