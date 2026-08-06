//! The dialogue over real Streamable HTTP.
//!
//! `make demo` proves the handler; this file proves the transport around it:
//! the same stateless service the binary serves and the Flutter client and
//! the conformance runner connect to. Two layers of evidence:
//!
//! * a full dialogue driven by rmcp's own HTTP client over a socket, in the
//!   2026-07-28 lifecycle (`server/discover` + per-request `_meta`);
//! * raw JSON posted straight into the tower service, pinning the wire facts
//!   prose tends to get wrong: the `Content-Type` of an MRTR round, where the
//!   client capabilities travel, and what happens when the protocol version
//!   is missing.

use http_body_util::BodyExt as _;
use rmcp::model::{
    CallToolRequestParams, ClientCapabilities, ClientInfo, ElicitRequestParams, ElicitResult,
    ElicitationAction, ErrorData, Implementation, ProtocolVersion,
};
use rmcp::service::{ClientLifecycleMode, ClientServiceExt as _, RequestContext, RoleClient};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::{ClientHandler, ErrorData as McpError};
use serde_json::{Value, json};
use server::BookingServer;
use server::http as booking_http;
use tower::Service as _;

const KEY: &[u8] = b"a-32-byte-or-longer-test-signing-key!!!";

/// A traveller that answers every form as scripted: the demo's client, in
/// miniature, so this crate does not depend on `crates/client`.
#[derive(Clone)]
struct Traveller;

impl ClientHandler for Traveller {
    fn get_info(&self) -> ClientInfo {
        ClientInfo::new(
            // Server Requirement 7: this declaration travels in each request's
            // `_meta`, and is what the handler's witness is built from.
            ClientCapabilities::builder().enable_elicitation().build(),
            Implementation::new("http-test-client", "0.0.0"),
        )
        .with_protocol_version(ProtocolVersion::V_2026_07_28)
    }

    async fn create_elicitation(
        &self,
        request: ElicitRequestParams,
        _context: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, ErrorData> {
        let ElicitRequestParams::FormElicitationParams { message, .. } = &request else {
            return Err(McpError::invalid_params("only form elicitations", None));
        };
        // Dispatched on the contract's own constants: a `requestedSchema`
        // carries no title to match on, and must not.
        let content = if message == dialogue::forms::TRIP.message {
            json!({ "destination": "LIS", "dates": "2026-09-01/2026-09-08" })
        } else if message == dialogue::forms::PARTY.message {
            json!({ "travellers": 2, "cabin": "economy" })
        } else {
            json!({ "confirm": true })
        };
        Ok(ElicitResult::new(ElicitationAction::Accept).with_content(content))
    }
}

/// Binds the same service the binary serves onto an ephemeral port.
async fn spawn_server() -> std::net::SocketAddr {
    let service = booking_http::service(BookingServer::new(KEY), vec!["127.0.0.1".to_string()]);
    let router = axum::Router::new().nest_service("/mcp", service);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("an ephemeral port");
    let addr = listener.local_addr().expect("a bound address");
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    addr
}

/// The whole dialogue, across a real socket, in the stateless lifecycle. The
/// booking must match what `make demo` prints: same answers, same figure.
#[tokio::test]
async fn a_dialogue_completes_over_streamable_http() {
    let addr = spawn_server().await;

    let transport = StreamableHttpClientTransport::from_uri(format!("http://{addr}/mcp"));
    let client = Traveller
        .serve_with_lifecycle(
            transport,
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .expect("connects");

    let mut request = CallToolRequestParams::new(dialogue::TOOL);
    request.arguments = Some(rmcp::model::object(json!({ "origin": "TLL" })));
    let result = client.call_tool(request).await.expect("the dialogue runs");
    client.cancel().await.ok();

    let booking = result.structured_content.expect("structuredContent");
    assert_eq!(booking["quoteCents"], 70_000);
    assert!(
        booking["bookingRef"]
            .as_str()
            .is_some_and(|r| r.starts_with("BK-")),
        "{booking}"
    );
}

// ── raw wire assertions ─────────────────────────────────────────────────────

/// One `tools/call`, as bytes on the wire: the shape SEP-2575 prescribes for
/// the stateless lifecycle: the version, client info, and capabilities travel
/// in `_meta`, because there is no handshake to have carried them.
fn negotiated_call(capabilities: &Value) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "book_trip",
            "arguments": { "origin": "TLL" },
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientInfo": { "name": "raw", "version": "0" },
                "io.modelcontextprotocol/clientCapabilities": capabilities
            }
        }
    })
    .to_string()
}

/// Posts one body into the tower service, no socket involved.
async fn post(body: String) -> (http::StatusCode, Option<String>, Value) {
    let mut service = booking_http::service(BookingServer::new(KEY), vec!["test".to_string()]);
    let request = http::Request::builder()
        .method(http::Method::POST)
        .uri("/")
        .header(http::header::HOST, "test")
        .header(http::header::CONTENT_TYPE, "application/json")
        .header(http::header::ACCEPT, "application/json, text/event-stream")
        // The transport requires the header to agree with `_meta` when both
        // are in play; a `_meta`-only version is rejected as inconsistent.
        .header("mcp-protocol-version", "2026-07-28")
        // SEP-2243: negotiated per-request calls also announce their method
        // and tool name in headers, validated against the body.
        .header("mcp-method", "tools/call")
        .header("mcp-name", "book_trip")
        .body(body)
        .expect("a request");

    let response = service.call(request).await.expect("infallible");
    let status = response.status();
    let content_type = response
        .headers()
        .get(http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("a body")
        .to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, content_type, value)
}

/// A pure MRTR round is a single JSON body, not an SSE stream: nothing was
/// emitted before the final response, so `json_response(true)` holds.
#[tokio::test]
async fn an_mrtr_round_comes_back_as_plain_json() {
    let (status, content_type, body) = post(negotiated_call(&json!({ "elicitation": {} }))).await;

    assert_eq!(status, http::StatusCode::OK);
    assert_eq!(content_type.as_deref(), Some("application/json"));
    assert_eq!(body["result"]["resultType"], "input_required");
    assert!(body["result"]["requestState"].as_str().is_some(), "{body}");
}

/// Server Requirement 7, observed from outside: a client whose `_meta`
/// declares no elicitation capability is refused before any dialogue exists.
/// The witness cannot be constructed, so neither can the ask. SEP-2575 gives
/// the refusal its own error code, and the data names what was missing.
#[tokio::test]
async fn a_client_that_declared_no_elicitation_is_refused() {
    let (status, _, body) = post(negotiated_call(&json!({}))).await;
    assert_eq!(status, http::StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], -32021, "{body}");
    assert!(
        body["error"]["data"]["requiredCapabilities"]
            .get("elicitation")
            .is_some(),
        "{body}"
    );
}

/// The header trap, pinned: with no version in `_meta` and no
/// `MCP-Protocol-Version` header, the SDK assumes a pre-MRTR revision and
/// refuses to put an `InputRequiredResult` on the wire at all.
#[tokio::test]
async fn a_call_without_a_protocol_version_cannot_receive_an_mrtr_result() {
    let bare = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": { "name": "book_trip", "arguments": { "origin": "TLL" } }
    })
    .to_string();

    let (_, _, body) = post(bare).await;
    assert!(body.get("error").is_some(), "{body}");
}
