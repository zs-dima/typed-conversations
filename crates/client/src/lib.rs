//! The dialogue driver: the normal run, and the one that resumes from disk.
//!
//! Both talk real MCP. The transport is an in-process duplex rather than a
//! socket, which is what the SDK's own MRTR example does and what keeps
//! `make demo` a single command with nothing to start first: the claim being
//! demonstrated is about where the dialogue state lives, not about TCP.
//!
//! # Two ways to drive MRTR
//!
//! * [`run`] uses `RunningService::call_tool`, which fulfils each
//!   `inputRequests` through the local `ClientHandler` and retries, up to
//!   `DEFAULT_MRTR_MAX_ROUNDS`. This is what an ordinary client does.
//! * [`open`] and [`continue_with`] use `call_tool_once`, which hands back the
//!   `InputRequiredResult` and lets the caller keep the `requestState`. That is
//!   what the reattach scene needs, because between the two halves of it the
//!   client is a different process.

pub mod scene;
pub mod traveller;

use anyhow::{Context as _, Result, bail};
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult};
use rmcp::service::{RoleClient, RunningService, ServiceExt as _};
use serde_json::json;
use server::BookingServer;

pub use traveller::{Answering, Traveller};

/// The signing key for the servers this crate builds **in-process**.
///
/// It is published, which is why its blast radius is worth being exact about,
/// and the reattach scene rules out the easy claim: the state it seals is
/// written to a file and opened by a later process, so this key demonstrably
/// outlives the one that made it. What bounds it is where that state can go.
/// Nothing built with this key binds a socket — `demo` and both halves of the
/// scene construct their own [`BookingServer`] and speak over an in-process
/// duplex — so the states it seals never leave the machine that wrote them,
/// and they expire with the server's TTL like any other. Forging one takes
/// code running in this working tree, which is a position from which the
/// booking is already the least of it.
///
/// The `server` binary does not share it and has no default at all, because
/// that one listens on a socket: there the attacker is anyone who can reach
/// the port, and a caller who can seal a `requestState` names the phase and
/// the price.
///
/// A deployment reads a real key from a secret manager.
pub const DEMO_KEY: &[u8] = b"typed-conversations-demo-signing-key!!!!";

/// Reads the signing key from the environment, or falls back to [`DEMO_KEY`].
///
/// The fallback is safe here and is not in `server`'s `main`: see [`DEMO_KEY`].
#[must_use]
pub fn key_from_env() -> Vec<u8> {
    std::env::var("TC_STATE_KEY").map_or_else(|_| DEMO_KEY.to_vec(), String::into_bytes)
}

/// Starts a server instance and connects a client to it.
///
/// Every call builds a *new* `BookingServer`. Two of them share nothing but the
/// key, which is the entire mechanism behind continuing a dialogue somewhere
/// else.
///
/// # Errors
///
/// Returns an error if the initialize exchange fails.
pub async fn connect(
    traveller: Traveller,
    key: &[u8],
) -> Result<RunningService<RoleClient, Traveller>> {
    let (server_side, client_side) = tokio::io::duplex(8192);
    let server = BookingServer::new(key);

    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_side).await {
            let _ = running.waiting().await;
        }
    });

    traveller
        .serve(client_side)
        .await
        .context("connecting to the booking server")
}

/// The opening call's arguments.
#[must_use]
pub fn opening_call(origin: &str) -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(dialogue::TOOL);
    request.arguments = Some(rmcp::model::object(json!({ "origin": origin })));
    request
}

/// Drives a whole dialogue and returns the booking.
///
/// # Errors
///
/// Returns an error if the call fails or the server ends the dialogue with
/// something other than a completed result.
pub async fn run(
    client: &RunningService<RoleClient, Traveller>,
    origin: &str,
) -> Result<CallToolResult> {
    client
        .call_tool(opening_call(origin))
        .await
        .context("driving the booking dialogue")
}

/// Opens a dialogue and stops at the first thing the server asks.
///
/// # Errors
///
/// Returns an error if the server completes immediately, which this dialogue
/// cannot do: it always has something to ask.
pub async fn open(client: &RunningService<RoleClient, Traveller>, origin: &str) -> Result<String> {
    match client.call_tool_once(opening_call(origin)).await? {
        CallToolResponse::InputRequired(result) => result
            .request_state
            .context("the server asked for input without giving us anything to echo back"),
        other => bail!("expected the server to ask something first, got {other:?}"),
    }
}

/// Continues a dialogue from a `requestState` this process did not issue.
///
/// The arguments have to be the original ones: the seal is bound to a digest of
/// them, so a retry that changed the call would not verify. That is MRTR working
/// as designed: the retry *is* the original request, plus answers.
///
/// # Errors
///
/// Returns an error if the state does not verify, or if the dialogue does not
/// reach a result within the client's round limit.
pub async fn continue_with(
    client: &RunningService<RoleClient, Traveller>,
    origin: &str,
    request_state: String,
) -> Result<CallToolResult> {
    let mut request = opening_call(origin);
    request.request_state = Some(request_state);
    client
        .call_tool(request)
        .await
        .context("continuing the dialogue from saved state")
}

/// The booking a completed call carries, as the contract's own type.
///
/// # Errors
///
/// Returns an error if the result has no structured content, or if it does not
/// match the schema the contract published.
pub fn booking_of(result: &CallToolResult) -> Result<dialogue::Booking> {
    let structured = result
        .structured_content
        .clone()
        .context("a completed booking carries structuredContent")?;
    serde_json::from_value(structured).context("the result does not match the published schema")
}
