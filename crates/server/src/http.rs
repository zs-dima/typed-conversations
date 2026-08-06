//! The Streamable HTTP wiring, shared by the binary and the integration test.
//!
//! One deliberate shape: **stateless**. `legacy_session_mode(false)` means no
//! request ever creates a session, which is the 2026-07-28 model: the only
//! thing connecting two rounds of a dialogue is the `requestState` the client
//! echoes. `json_response(true)` is a preference, not a guarantee: a handler
//! that emitted a notification before its final response would fall back to
//! SSE so nothing is lost. This one never does, and the integration test pins
//! the resulting `Content-Type`.
//!
//! rmcp ships the transport as a plain tower `Service` and no HTTP framework;
//! axum is the host, the same pairing rmcp's own transport tests use.

use std::net::SocketAddr;
use std::sync::Arc;

use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};

use crate::BookingServer;

/// The stateless Streamable HTTP service around one handler.
///
/// The factory clones the handler per request, which is exactly the claim
/// being demonstrated: any instance can serve any round, because no round
/// leaves anything behind in the instance.
#[must_use]
pub fn service(
    handler: BookingServer,
    allowed_hosts: Vec<String>,
) -> StreamableHttpService<BookingServer, LocalSessionManager> {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts(allowed_hosts);

    StreamableHttpService::new(
        move || Ok(handler.clone()),
        Arc::<LocalSessionManager>::default(),
        config,
    )
}

/// The `Host` values an instance answers to: the loopback defaults, the
/// address it was asked to bind, and whatever the operator added.
///
/// Host validation is DNS-rebinding protection, not decoration, so an
/// unspecified bind (`0.0.0.0`) names no host, and a device on the LAN still
/// needs its target IP allowed explicitly.
#[must_use]
pub fn allowed_hosts(addr: &SocketAddr, extra: Vec<String>) -> Vec<String> {
    let mut hosts = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    if !addr.ip().is_unspecified() {
        hosts.push(addr.ip().to_string());
    }
    hosts.extend(extra);
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn a_concrete_bind_address_is_allowed_and_an_unspecified_one_is_not() {
        let lan: SocketAddr = "192.168.1.20:8080".parse().expect("an address");
        assert!(allowed_hosts(&lan, Vec::new()).contains(&"192.168.1.20".to_string()));

        let any: SocketAddr = "0.0.0.0:8080".parse().expect("an address");
        let hosts = allowed_hosts(&any, vec!["192.168.1.20".to_string()]);
        assert!(!hosts.contains(&"0.0.0.0".to_string()));
        assert_eq!(hosts.last().map(String::as_str), Some("192.168.1.20"));
    }
}
