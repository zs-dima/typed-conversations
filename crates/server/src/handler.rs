//! The MRTR handler: the one place the tag becomes a type, and the one place
//! untyped JSON becomes an answer.
//!
//! Written by hand, not with `#[tool]`. Until rmcp 3.1.1 the macro had no way
//! to reach `request_state` and `input_responses`, the two fields MRTR is made
//! of; 3.1.1 added extractors for both. The reason that outlives that is
//! `Self::tool`: the published `inputSchema` and `outputSchema` are the strings
//! the contract emitted, and the macro derives them from a Rust type instead.
//!
//! ```text
//! resume(requestState)  ──▶  match Resumed { … }  ──▶  parse answers
//!                                                        │
//!                              ┌─────────────────────────┴──────────┐
//!                        Err(should_reask)                     Ok(answers)
//!                              │                                    │
//!                    re-seal the same phase              transition, seal the next
//! ```
//!
//! Two properties fall out of that order, not out of a special case:
//!
//! * **the phase cannot be wrong.** `resume` returns a sum, so every arm names
//!   one phase and can only call the transition that phase has;
//! * **a failed parse does not consume the dialogue.** Parsing happens before
//!   the transition, so the session is still owned and can be re-sealed.
//!
//! That second one is the recovery the spec prescribes, and it costs nothing to
//! obey. Spec 2026-07-28, MRTR Error Handling: *"If the client fails to send
//! all the information requested in a previous `InputRequests`, and the missing
//! information is necessary for the server to process the request, the server
//! **SHOULD** respond with a new `InputRequiredResult` requesting the missing
//! information again, rather than returning an error."* Obeying it is a
//! property of the ownership, not a branch: the alternative — a session
//! consumed by a parse that failed — is a program this crate cannot write.

use std::time::Duration;

use dialogue::{
    AnswerError, AskForm, Binding, BookTrip, Capability, ConfirmAnswers, Confirmed, Elicitation,
    PartyAnswers, RequestState, RequestStateCodec, Resumed, Sealable, Session, TripAnswers, forms,
    resume,
};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    InputRequests, InputRequiredResult, ProtocolVersion, ServerCapabilities, ServerInfo, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData as McpError, ServerHandler};

use crate::principal::{ANONYMOUS, binding_for};

/// How long an issued `requestState` stays valid.
///
/// SEP-2322 pulls in two directions: Server Requirement 5 wants *"a short
/// expiry (TTL)"* to bound replay, while its own rationale points out an
/// elicitation answer may take *"days or months, or maybe even never"*. No
/// value satisfies both, so it is a flag with a stated default.
pub const DEFAULT_TTL: Duration = Duration::from_mins(15);

#[derive(Clone)]
pub struct BookingServer {
    codec: RequestStateCodec,
    ttl: Duration,
    fixtures: bool,
}

impl BookingServer {
    /// A server that seals its dialogue state with `key`.
    ///
    /// Every instance sharing the key can continue every other instance's
    /// dialogues, and that is the whole of the reattach mechanism: no store, no
    /// affinity, no coordination.
    #[must_use]
    pub fn new(key: &[u8]) -> Self {
        Self {
            codec: RequestStateCodec::new(key.to_vec()),
            ttl: DEFAULT_TTL,
            fixtures: false,
        }
    }

    /// Overrides the TTL stamped into issued state.
    #[must_use]
    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    /// Also serves the conformance fixtures: the tools the official suite
    /// prescribes (`src/fixtures.rs`): the exam, not the thesis.
    #[must_use]
    pub fn with_conformance_fixtures(mut self, enabled: bool) -> Self {
        self.fixtures = enabled;
        self
    }

    /// The tool this server publishes, with the schemas the contract emitted.
    ///
    /// Nothing here is hand-written JSON: `inputSchema` and `outputSchema` are
    /// the same strings `contract/generated/` holds.
    ///
    /// # Panics
    ///
    /// Panics if the generated schemas are not valid JSON objects, which the
    /// contract compiler's own tests rule out.
    #[must_use]
    pub fn tool() -> Tool {
        let input = serde_json::from_str(dialogue::TOOL_INPUT_SCHEMA)
            .expect("the generated input schema is an object");
        let output = serde_json::from_str(dialogue::TOOL_OUTPUT_SCHEMA)
            .expect("the generated output schema is an object");

        let mut tool = Tool::new(
            dialogue::TOOL,
            "Book a trip. Asks for the details it needs, one round at a time.",
            std::sync::Arc::new(input),
        );
        tool.output_schema = Some(std::sync::Arc::new(output));
        tool
    }

    /// Asks a round: seals the session and puts the form on the wire.
    ///
    /// Bounded twice, and both bounds are the point. `Session::seal` restricts
    /// `P` to sealable phases, so a finished dialogue cannot be offered back;
    /// `AskForm::request` demands the capability witness, so a client that
    /// never declared elicitation cannot be asked. Spec 2026-07-28, MRTR
    /// Server Requirement 7: *"Servers **MUST NOT** send an `inputRequests`
    /// that the client has not declared support for."*
    fn ask<P: Sealable>(
        &self,
        session: &Session<P>,
        form: AskForm,
        binding: &Binding,
        proof: Capability<Elicitation>,
    ) -> Result<CallToolResponse, ErrorData> {
        let sealed = session
            .seal(&self.codec, binding, self.ttl)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let (key, request) = form.request(proof);
        let mut requests = InputRequests::new();
        requests.insert(key, request);

        Ok(InputRequiredResult::new(Some(requests), Some(sealed.into_inner())).into())
    }

    /// Serves one `tools/call`, which is one round of one dialogue.
    ///
    /// # Errors
    ///
    /// Returns `invalid_params` for a `requestState` that does not verify, and
    /// for a cancellation. Everything else the client can get wrong is answered
    /// with the same round again.
    pub fn round(
        &self,
        principal: &str,
        request: &CallToolRequestParams,
        proof: Capability<Elicitation>,
    ) -> Result<CallToolResponse, ErrorData> {
        if request.name != dialogue::TOOL {
            return Err(McpError::invalid_params(
                format!("unknown tool `{}`", request.name),
                None,
            ));
        }

        let binding = binding_for(principal, request);
        let responses = request.input_responses.as_ref();

        let Some(echoed) = request.request_state.as_deref() else {
            // No state to resume, so the phase is the one the contract opens in.
            let args = opening_arguments(request)?;
            let session = Session::new().call(args);
            return self.ask(&session, forms::TRIP, &binding, proof);
        };

        let resumed = resume(&RequestState::from(echoed), &self.codec, &binding)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;

        // One arm per phase, each able to call only that phase's transition: an
        // arm reading the wrong round's answers cannot be written.
        match resumed {
            Resumed::AwaitingTrip(session) => match TripAnswers::parse(responses) {
                Ok(answers) => self.ask(&session.respond(answers), forms::PARTY, &binding, proof),
                Err(error) => self.reask(&session, forms::TRIP, &binding, proof, &error),
            },
            Resumed::AwaitingParty(session) => match PartyAnswers::parse(responses) {
                Ok(answers) => self.ask(&session.respond(answers), forms::CONFIRM, &binding, proof),
                Err(error) => self.reask(&session, forms::PARTY, &binding, proof, &error),
            },
            Resumed::AwaitingConfirmation(session) => match ConfirmAnswers::parse(responses) {
                Ok(answers) => match session.respond(answers) {
                    Confirmed::Booked(done) => Ok(complete(&done.result())),
                    Confirmed::Amend(again) => self.ask(&again, forms::TRIP, &binding, proof),
                },
                Err(error) => self.reask(&session, forms::CONFIRM, &binding, proof, &error),
            },
        }
    }

    /// The prescribed recovery (quoted in the module docs), or the one case
    /// where it does not apply: a cancellation. `AnswerError::should_reask`
    /// draws that line and carries the argument for where it falls — the
    /// clause covers information that is *missing*, and a dismissal is not a
    /// gap to fill.
    fn reask<P: Sealable>(
        &self,
        session: &Session<P>,
        form: AskForm,
        binding: &Binding,
        proof: Capability<Elicitation>,
        error: &AnswerError,
    ) -> Result<CallToolResponse, ErrorData> {
        if error.should_reask() {
            tracing::debug!(%error, key = form.key, "asking the round again");
            return self.ask(session, form, binding, proof);
        }
        Err(McpError::invalid_params(error.to_string(), None))
    }
}

/// The opening call's arguments, parsed into the message the contract declares.
fn opening_arguments(request: &CallToolRequestParams) -> Result<BookTrip, ErrorData> {
    let arguments = request
        .arguments
        .clone()
        .ok_or_else(|| McpError::invalid_params("book_trip needs an origin", None))?;
    serde_json::from_value(serde_json::Value::Object(arguments))
        .map_err(|e| McpError::invalid_params(format!("book_trip arguments: {e}"), None))
}

/// A finished dialogue, as a `resultType: "complete"` result.
///
/// # Panics
///
/// Panics if the booking will not serialise, which a `String` and a `u32`
/// cannot do. It panics rather than falling back to `null` for `principal.rs`'s
/// reason: the published `outputSchema` requires both fields, so the fallback
/// would put a result on the wire that the server's own schema forbids and let
/// the client report it as a schema mismatch — a true statement about the wrong
/// thing.
fn complete(booking: &dialogue::Booking) -> CallToolResponse {
    let structured = serde_json::to_value(booking).expect("a booking serialises");
    let text = format!(
        "Booked {} for {}.{:02}",
        booking.booking_ref,
        booking.quote_cents / 100,
        booking.quote_cents % 100
    );

    let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);
    result.structured_content = Some(structured);
    result.into()
}

impl ServerHandler for BookingServer {
    fn get_info(&self) -> ServerInfo {
        // The SDK's default handlers answer list requests for prompts and
        // resources, and SEP-2575 wants a capability for every surface answered
        // on.
        let mut info = ServerInfo::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .enable_resources()
                .build(),
        );
        // MRTR needs 2026-07-28: the SDK turns an `InputRequiredResult` sent to
        // an older peer into a protocol error instead of putting it on the wire.
        info.protocol_version = ProtocolVersion::V_2026_07_28;
        info.instructions = Some(
            "A booking dialogue whose phase is a type. Call book_trip and answer what it asks."
                .to_string(),
        );
        info
    }

    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, ErrorData> {
        let mut tools = vec![Self::tool()];
        if self.fixtures {
            tools.extend(crate::fixtures::tools());
        }
        Ok(rmcp::model::ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        // Before the capability gate: one fixture exists to show what a server
        // does for a client that declared nothing.
        if self.fixtures
            && let Some(served) = crate::fixtures::call(
                &self.codec,
                self.ttl,
                &request,
                context.client_capabilities().as_ref(),
            )
        {
            return served;
        }
        // Server Requirement 7 (quoted on `ask`). Without the witness the ask
        // cannot be constructed, so the refusal lands before any dialogue does.
        let proof = context
            .client_capabilities()
            .as_ref()
            .and_then(Capability::for_client)
            .ok_or_else(|| {
                // SEP-2575: its own error code (-32021), naming what was needed.
                McpError::missing_required_client_capability(
                    rmcp::model::ClientCapabilities::builder()
                        .enable_elicitation()
                        .build(),
                )
            })?;

        // A production server would take the principal from an authenticated
        // identity; `principal.rs` says why this demo does not.
        self.round(ANONYMOUS, &request, proof)
    }
}
