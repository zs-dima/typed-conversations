//! The conformance fixtures: the exam, not the thesis.
//!
//! The official suite's MRTR scenarios drive tools with prescribed names and
//! byte-level behaviours (`test_input_required_result_elicitation` must greet
//! by name, `…_request_state` must answer "state-ok", and so on). They are
//! deliberately hand-written against the raw wire types: five throwaway
//! dialogues do not earn a contract each, but they run on the same doctrine
//! as the booking dialogue: `requestState` is sealed with the same codec and
//! verified before anything is read, and wherever a fixture reads an
//! elicitation's `content` it checks `action` first, through the local
//! [`accepted_content`].
//!
//! "Wherever it reads `content`" is the honest width of that. `tampered` does
//! not read one at all — reaching its last line is the whole assertion — and
//! `capability_gated`'s sampling branch answers with a `CreateMessageResult`,
//! which has no `action` to check. Both are written to say so, because a
//! fixture that is the control for a bug should not be able to contain it.
//!
//! Served only behind `--conformance-fixtures`, so `tools/list` in the demo
//! shows the one tool the article is about.

use std::time::Duration;

use rmcp::ErrorData as McpError;
// Sampling is deprecated by SEP-2577, but the capability scenario still
// prescribes it; the fixture speaks the suite's language.
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ClientCapabilities, ContentBlock,
    ElicitRequest, ElicitRequestParams, ErrorData, InputRequest, InputRequests,
    InputRequiredResult, InputResponses, RequestStateCodec, SealOptions, Tool,
};
#[allow(
    deprecated,
    reason = "the conformance scenario prescribes a sampling request"
)]
use rmcp::model::{CreateMessageRequest, CreateMessageRequestParams};
use serde_json::{Map, Value, json};

/// The fixture tools, for `tools/list`.
pub(crate) fn tools() -> Vec<Tool> {
    [
        "test_input_required_result_elicitation",
        "test_input_required_result_request_state",
        "test_input_required_result_multi_round",
        "test_input_required_result_tampered_state",
        "test_input_required_result_capabilities",
        "test_streaming_elicitation",
        "test_logging_tool",
        "test_missing_capability",
    ]
    .into_iter()
    .map(|name| {
        let schema = serde_json::from_value(json!({ "type": "object" }))
            .expect("an object schema is an object");
        Tool::new(
            name,
            "Conformance fixture (SEP-2322); prescribed by the official suite.",
            std::sync::Arc::new(schema),
        )
    })
    .collect()
}

/// Serves one fixture call, or `None` if the tool is not a fixture.
pub(crate) fn call(
    codec: &RequestStateCodec,
    ttl: Duration,
    request: &CallToolRequestParams,
    capabilities: Option<&ClientCapabilities>,
) -> Option<Result<CallToolResponse, ErrorData>> {
    let responses = request.input_responses.as_ref();
    let echoed = request.request_state.as_deref();

    Some(match request.name.as_ref() {
        // A 2026-07-28 server never initiates a request on the response stream,
        // so "streaming" is the plain elicitation fixture's behaviour.
        "test_input_required_result_elicitation" | "test_streaming_elicitation" => {
            elicitation(responses)
        }
        "test_input_required_result_request_state" => request_state(codec, ttl, responses, echoed),
        "test_input_required_result_multi_round" => multi_round(codec, ttl, responses, echoed),
        "test_input_required_result_tampered_state" => tampered(codec, ttl, responses, echoed),
        "test_input_required_result_capabilities" => capability_gated(capabilities, responses),
        // A server never logs unless asked for a level; this one has nothing
        // to say either way.
        "test_logging_tool" => Ok(complete("nothing to log".to_string())),
        "test_missing_capability" => missing_capability(capabilities),
        _ => return None,
    })
}

// ── the fixtures ────────────────────────────────────────────────────────────

/// Round 1 asks for a name; round 2 greets it. Stateless because the
/// scenario carries no `requestState`, so none is issued.
///
/// Also serves the re-ask scenarios: missing, malformed, or declined
/// responses get the same round again, which is the spec's SHOULD. A
/// cancellation is the one that does not, for the reason in `should_reask`.
fn elicitation(responses: Option<&InputResponses>) -> Result<CallToolResponse, ErrorData> {
    if let Some(name) = accepted_string(responses, "user_name", "name") {
        return Ok(complete(format!("Hello, {name}!")));
    }
    if cancelled(responses, "user_name") {
        return Err(stopped("user_name"));
    }
    Ok(ask_only(
        "user_name",
        "What is your name?",
        json!({
            "type": "object",
            "properties": { "name": { "type": "string" } },
            "required": ["name"]
        }),
        None,
    ))
}

/// Round 1 issues a sealed state; round 2 verifies it and says "state-ok",
/// the word the scenario greps for.
fn request_state(
    codec: &RequestStateCodec,
    ttl: Duration,
    responses: Option<&InputResponses>,
    echoed: Option<&str>,
) -> Result<CallToolResponse, ErrorData> {
    let ask = || {
        seal(codec, ttl, "request_state", &json!({ "issued": true })).map(|state| {
            ask_only(
                "confirm",
                "Please confirm",
                json!({
                    "type": "object",
                    "properties": { "ok": { "type": "boolean" } },
                    "required": ["ok"]
                }),
                Some(state),
            )
        })
    };

    let Some(echoed) = echoed else { return ask() };
    open(codec, "request_state", echoed)?;

    match accepted_content(responses, "confirm").and_then(|c| c.get("ok")) {
        Some(_) => Ok(complete("state-ok".to_string())),
        None if cancelled(responses, "confirm") => Err(stopped("confirm")),
        None => ask(),
    }
}

/// Two rounds with evolving state: the name collected in round 1 travels
/// inside the seal to round 2, exactly like the booking's quote does.
///
/// Which is also what makes the re-ask interesting here and not in the
/// stateless fixtures. Spec 2026-07-28, MRTR Error Handling asks for *"a new
/// `InputRequiredResult` requesting the missing information again"* — the
/// missing information, not the first round. A round 2 that came back
/// unanswered is asked again as round 2, with the name still sealed inside it;
/// re-issuing round 1 would be a recovery that loses an answer the client
/// already gave.
fn multi_round(
    codec: &RequestStateCodec,
    ttl: Duration,
    responses: Option<&InputResponses>,
    echoed: Option<&str>,
) -> Result<CallToolResponse, ErrorData> {
    let step1 = || {
        seal(codec, ttl, "multi_round", &json!({ "round": 1 })).map(|state| {
            ask_only(
                "step1",
                "Step 1: What is your name?",
                json!({
                    "type": "object",
                    "properties": { "name": { "type": "string" } },
                    "required": ["name"]
                }),
                Some(state),
            )
        })
    };

    // Asked the same way first time or again, and its state holds the name.
    let step2 = |name: &str| {
        seal(
            codec,
            ttl,
            "multi_round",
            &json!({ "round": 2, "name": name }),
        )
        .map(|state| {
            ask_only(
                "step2",
                "Step 2: What is your favorite color?",
                json!({
                    "type": "object",
                    "properties": { "color": { "type": "string" } },
                    "required": ["color"]
                }),
                Some(state),
            )
        })
    };

    let Some(echoed) = echoed else { return step1() };
    let carried = open(codec, "multi_round", echoed)?;

    match carried.get("round").and_then(Value::as_u64) {
        Some(1) => match accepted_string(responses, "step1", "name") {
            Some(name) => step2(name),
            None if cancelled(responses, "step1") => Err(stopped("step1")),
            None => step1(),
        },
        Some(2) => {
            let name = carried.get("name").and_then(Value::as_str).unwrap_or("you");
            match accepted_string(responses, "step2", "color") {
                Some(color) => Ok(complete(format!(
                    "Hello, {name}! Your favorite color is {color}."
                ))),
                None if cancelled(responses, "step2") => Err(stopped("step2")),
                // The missing information is `step2`, so that is re-asked,
                // carrying the name forward rather than restarting.
                None => step2(name),
            }
        }
        _ => Err(McpError::invalid_params(
            "state names an unknown round",
            None,
        )),
    }
}

/// The seal doing its one job: a modified state fails verification and the
/// call is refused, not served.
fn tampered(
    codec: &RequestStateCodec,
    ttl: Duration,
    responses: Option<&InputResponses>,
    echoed: Option<&str>,
) -> Result<CallToolResponse, ErrorData> {
    let Some(echoed) = echoed else {
        let state = seal(codec, ttl, "tampered", &json!({ "issued": true }))?;
        return Ok(ask_only(
            "confirm",
            "Please confirm",
            json!({
                "type": "object",
                "properties": { "ok": { "type": "boolean" } },
                "required": ["ok"]
            }),
            Some(state),
        ));
    };

    open(codec, "tampered", echoed)?;
    // Reaching this line is the assertion: a tampered state never gets here.
    // The answer is beside the point, but a dismissal still ends the asking.
    if cancelled(responses, "confirm") {
        return Err(stopped("confirm"));
    }
    Ok(complete("verified".to_string()))
}

/// Server Requirement 7 as the scenario frames it: read the declared
/// capabilities and ask only through what the client offered: elicitation if
/// it is there, sampling otherwise, nothing if neither.
fn capability_gated(
    capabilities: Option<&ClientCapabilities>,
    responses: Option<&InputResponses>,
) -> Result<CallToolResponse, ErrorData> {
    // Same rule as the booking path: `action` before `content`. Accepting any
    // non-empty `inputResponses` would complete the call on a refusal.
    if accepted_content(responses, "user_name").is_some() {
        return Ok(complete("input received".to_string()));
    }
    if cancelled(responses, "user_name") {
        return Err(stopped("user_name"));
    }
    // A sampling result carries no `action`, so its presence is the answer.
    if responses.is_some_and(|r| r.contains_key("greeting")) {
        return Ok(complete("input received".to_string()));
    }

    let can_elicit = capabilities.is_some_and(|caps| caps.elicitation.is_some());
    let can_sample = capabilities.is_some_and(|caps| caps.sampling.is_some());

    Ok(if can_elicit {
        ask_only(
            "user_name",
            "What is your name?",
            json!({
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }),
            None,
        )
    } else if can_sample {
        #[allow(
            deprecated,
            reason = "the conformance scenario prescribes a sampling request"
        )]
        let params: CreateMessageRequestParams = serde_json::from_value(json!({
            "messages": [
                { "role": "user", "content": { "type": "text", "text": "Generate a greeting" } }
            ],
            "maxTokens": 50
        }))
        .expect("the fixture sampling params are valid");
        let mut requests = InputRequests::new();
        #[allow(
            deprecated,
            reason = "the conformance scenario prescribes a sampling request"
        )]
        requests.insert(
            "greeting".to_string(),
            InputRequest::CreateMessage(CreateMessageRequest::new(params)),
        );
        InputRequiredResult::new(Some(requests), None).into()
    } else {
        complete("no input capability declared; nothing to ask".to_string())
    })
}

/// A tool whose one requirement is a capability the probe deliberately does
/// not declare: sampling. The refusal is the -32021 error, and its data names
/// exactly what was missing: the same shape the booking tool's own witness
/// refusal uses for elicitation.
fn missing_capability(
    capabilities: Option<&ClientCapabilities>,
) -> Result<CallToolResponse, ErrorData> {
    let can_sample = capabilities.is_some_and(|caps| caps.sampling.is_some());
    if can_sample {
        Ok(complete("sampling is declared".to_string()))
    } else {
        let required: ClientCapabilities = serde_json::from_value(json!({ "sampling": {} }))
            .expect("the wire shape of a capability set");
        Err(McpError::missing_required_client_capability(required))
    }
}

// ── helpers ─────────────────────────────────────────────────────────────────

/// One elicitation request under `key`, as an `InputRequiredResult`.
fn ask_only(key: &str, message: &str, schema: Value, state: Option<String>) -> CallToolResponse {
    let requested_schema =
        serde_json::from_value(schema).expect("the fixture schemas are valid elicitation schemas");
    let mut requests = InputRequests::new();
    requests.insert(
        key.to_string(),
        InputRequest::Elicitation(ElicitRequest::new(
            ElicitRequestParams::FormElicitationParams {
                meta: None,
                message: message.to_string(),
                requested_schema,
            },
        )),
    );
    InputRequiredResult::new(Some(requests), state).into()
}

fn complete(text: String) -> CallToolResponse {
    CallToolResult::success(vec![ContentBlock::text(text)]).into()
}

/// The fixture's associated data: the fixture name, so one fixture's state is
/// useless to another: the same fail-closed discipline as the real binding.
fn ad(fixture: &str) -> Vec<u8> {
    format!("conformance-fixture/{fixture}").into_bytes()
}

fn seal(
    codec: &RequestStateCodec,
    ttl: Duration,
    fixture: &str,
    state: &Value,
) -> Result<String, ErrorData> {
    codec
        .seal_json_with(
            state,
            &SealOptions::new().associated_data(&ad(fixture)).ttl(ttl),
        )
        .map_err(|e| McpError::internal_error(e.to_string(), None))
}

/// Verify first, read second: same order as `resume`, same reason.
fn open(codec: &RequestStateCodec, fixture: &str, echoed: &str) -> Result<Value, ErrorData> {
    codec
        .open_json_with(echoed, &ad(fixture))
        .map_err(|e| McpError::invalid_params(format!("request state did not verify: {e}"), None))
}

/// The `content` of an accepted response: `action` checked first, as always.
///
/// Anything that is not an acceptance is `None`, which the callers read as "ask
/// again" — except a cancellation, which they test for separately with
/// [`cancelled`]. Collapsing that one in here would re-ask a dismissed round
/// forever.
fn accepted_content<'a>(
    responses: Option<&'a InputResponses>,
    key: &str,
) -> Option<&'a Map<String, Value>> {
    let response = responses?.get(key)?;
    if response.get("action")?.as_str()? != "accept" {
        return None;
    }
    response.get("content")?.as_object()
}

/// Whether the round was dismissed rather than left unanswered.
///
/// The line is the booking path's, drawn in `AnswerError::should_reask` and for
/// the reason given there: a decline leaves the requested information missing
/// and necessary, so the spec's SHOULD applies and the round is asked again; a
/// cancellation ends the asking, and re-asking it is an unbounded loop rather
/// than a recovery.
fn cancelled(responses: Option<&InputResponses>, key: &str) -> bool {
    responses
        .and_then(|r| r.get(key))
        .and_then(|response| response.get("action"))
        .and_then(Value::as_str)
        == Some("cancel")
}

/// What a cancelled round is answered with, matching the booking path.
fn stopped(key: &str) -> ErrorData {
    McpError::invalid_params(format!("the user cancelled `{key}`"), None)
}

fn accepted_string<'a>(
    responses: Option<&'a InputResponses>,
    key: &str,
    field: &str,
) -> Option<&'a str> {
    accepted_content(responses, key)?.get(field)?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    const KEY: &[u8] = b"a-32-byte-or-longer-test-signing-key!!!";
    const TTL: Duration = Duration::from_mins(15);

    fn served(
        tool: &'static str,
        responses: Option<InputResponses>,
    ) -> Result<CallToolResponse, ErrorData> {
        resumed(tool, responses, None)
    }

    /// The same, continuing a round the fixture issued state for. One codec for
    /// every call, because a second one could not open the first one's seal.
    fn resumed(
        tool: &'static str,
        responses: Option<InputResponses>,
        echoed: Option<String>,
    ) -> Result<CallToolResponse, ErrorData> {
        let mut request = CallToolRequestParams::new(tool);
        request.input_responses = responses;
        request.request_state = echoed;
        call(&RequestStateCodec::new(KEY.to_vec()), TTL, &request, None).expect("a fixture tool")
    }

    fn answered(key: &str, action: &str) -> InputResponses {
        let mut responses = InputResponses::new();
        responses.insert(key.to_string(), json!({ "action": action }));
        responses
    }

    fn accepted(key: &str, content: &Value) -> InputResponses {
        let mut responses = InputResponses::new();
        responses.insert(
            key.to_string(),
            json!({ "action": "accept", "content": content }),
        );
        responses
    }

    /// The form key a round asked under, and the state it handed back.
    fn asked(response: &CallToolResponse) -> (String, String) {
        let CallToolResponse::InputRequired(result) = response else {
            panic!("expected the fixture to ask something, got {response:?}");
        };
        let key = result
            .input_requests
            .as_ref()
            .and_then(|requests| requests.keys().next().cloned())
            .expect("the fixture asked a form");
        (key, result.request_state.clone().expect("a state to echo"))
    }

    fn greeting(response: &CallToolResponse) -> String {
        let CallToolResponse::Complete(result) = response else {
            panic!("expected a completed call, got {response:?}");
        };
        let ContentBlock::Text(text) = result.content.first().expect("one block") else {
            panic!("expected text");
        };
        text.text.clone()
    }

    /// Spec 2026-07-28, MRTR Error Handling: a client that did not supply what
    /// was asked is asked again rather than handed an error.
    #[test]
    fn a_declined_fixture_round_is_asked_again() {
        let response = served(
            "test_input_required_result_elicitation",
            Some(answered("user_name", "decline")),
        )
        .expect("a decline is not an error");
        assert!(matches!(response, CallToolResponse::InputRequired(_)));
    }

    /// The one action that is not a gap to be filled. Before this was drawn,
    /// every non-acceptance collapsed into "ask again" and a dismissed round
    /// was re-asked for as long as the client kept driving.
    #[test]
    fn a_cancelled_fixture_round_ends_the_call_rather_than_looping() {
        for (tool, key) in [
            ("test_input_required_result_elicitation", "user_name"),
            ("test_streaming_elicitation", "user_name"),
        ] {
            let error = served(tool, Some(answered(key, "cancel")))
                .expect_err("a cancellation ends the call");
            assert!(error.message.contains("cancelled"), "{}", error.message);
        }
    }

    #[test]
    fn an_accepted_fixture_round_completes() {
        let mut responses = InputResponses::new();
        responses.insert(
            "user_name".to_string(),
            json!({ "action": "accept", "content": { "name": "Ada" } }),
        );
        let response = served("test_input_required_result_elicitation", Some(responses))
            .expect("an acceptance completes");
        let CallToolResponse::Complete(result) = response else {
            panic!("expected a completed call, got {response:?}");
        };
        let ContentBlock::Text(text) = result.content.first().expect("one block") else {
            panic!("expected text");
        };
        assert_eq!(text.text, "Hello, Ada!");
    }

    /// Spec 2026-07-28, MRTR Error Handling: the server asks for *"the missing
    /// information"* again. In a multi-round fixture that is a claim with teeth,
    /// because the two rounds ask different things: a round 2 that came back
    /// unanswered has to be asked as round 2, not as round 1.
    ///
    /// Before this, every failure in round 2 re-issued round 1 and a state
    /// stamped `{"round": 1}`, so a client that fumbled the colour was asked
    /// its name again and the name it had already given was discarded.
    #[test]
    fn an_unanswered_second_round_is_asked_again_as_the_second_round() {
        const TOOL: &str = "test_input_required_result_multi_round";

        let (key, state) = asked(&served(TOOL, None).expect("opens"));
        assert_eq!(key, "step1");

        let (key, state) = asked(
            &resumed(
                TOOL,
                Some(accepted("step1", &json!({ "name": "Ada" }))),
                Some(state),
            )
            .expect("round one"),
        );
        assert_eq!(key, "step2");

        // Declined, so the round is asked again — and it is round two.
        let (key, state) = asked(
            &resumed(TOOL, Some(answered("step2", "decline")), Some(state))
                .expect("a decline is not an error"),
        );
        assert_eq!(key, "step2", "the re-ask went back to the wrong round");

        // And the name survived the re-ask, which is what the state is for.
        let completed = resumed(
            TOOL,
            Some(accepted("step2", &json!({ "color": "blue" }))),
            Some(state),
        )
        .expect("round two");
        assert_eq!(
            greeting(&completed),
            "Hello, Ada! Your favorite color is blue."
        );
    }

    #[test]
    fn a_cancelled_second_round_ends_the_call() {
        const TOOL: &str = "test_input_required_result_multi_round";

        let (_, state) = asked(&served(TOOL, None).expect("opens"));
        let (_, state) = asked(
            &resumed(
                TOOL,
                Some(accepted("step1", &json!({ "name": "Ada" }))),
                Some(state),
            )
            .expect("round one"),
        );

        let error = resumed(TOOL, Some(answered("step2", "cancel")), Some(state))
            .expect_err("a cancellation ends the call");
        assert!(error.message.contains("cancelled"), "{}", error.message);
    }

    #[test]
    fn a_tool_that_is_not_a_fixture_is_not_served() {
        let request = CallToolRequestParams::new("book_trip");
        assert!(call(&RequestStateCodec::new(KEY.to_vec()), TTL, &request, None).is_none());
    }
}
