//! `server`: the booking dialogue, over stdio or Streamable HTTP.
//!
//! Stdio is what an MCP host launches. Streamable HTTP is what a remote
//! client connects to: the Flutter app, and the official conformance runner,
//! which drives servers by URL. The demo and the reattach scene use neither:
//! they connect a client to the same handler over an in-process duplex, so
//! `make demo` needs nothing started first.
//!
//! Every instance that shares `TC_STATE_KEY` can continue every other's
//! dialogues. That is the whole of the coordination between them.
//!
//! # The header that decides whether MRTR exists
//!
//! The 2026-07-28 revision has no per-connection handshake over stateless
//! HTTP, so the negotiated version rides on each request: the
//! `MCP-Protocol-Version` header, or per-request `_meta` negotiation. A client
//! that sends neither is assumed to speak `2025-03-26`, and the SDK then
//! refuses to put an `InputRequiredResult` on the wire at all. Nothing here
//! can loosen that; it is stated so a missing header is diagnosed in one read
//! rather than debugged from the client side.

use std::net::SocketAddr;
use std::time::Duration;

use anyhow::{Context as _, Result};
use clap::Parser;
use rmcp::ServiceExt as _;
use server::{BookingServer, http};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "server",
    about = "An MCP MRTR server whose dialogue phase is a type",
    long_about = "Serves one tool, book_trip, as a multi-round dialogue.\n\n\
                  The phase of each dialogue travels inside requestState as a tag and \
                  becomes a type again in exactly one function. Instances share nothing \
                  but the signing key.\n\n\
                  Speaks stdio by default; --http serves Streamable HTTP instead."
)]
struct Cli {
    /// The key `requestState` is sealed with. Every instance that shares it can
    /// continue every other instance's dialogues.
    ///
    /// Required, and deliberately without a default. A default would be a key
    /// published in this repository, and the seal is the only thing standing
    /// between a caller and an envelope of their own choosing: `finish` honours
    /// the `quote_cents` it finds rather than recomputing it, so a forged state
    /// would set the price of a booking. rmcp asks for at least 32 bytes of
    /// high entropy.
    ///
    /// Nothing that runs unattended needs one on the command line: `make demo`
    /// and `make scene-reattach` build their server in-process, the scenes that
    /// launch this binary generate a key per run, and `make run-http` passes
    /// `--ephemeral-key`.
    ///
    /// Enforced by clap rather than by a hand-rolled check, so the refusal is
    /// the standard usage message and `--help` shows the argument as required.
    /// The environment variable satisfies it.
    ///
    /// Its *length* is enforced the same way, and for the same reason the
    /// default was removed: a one-character key is not a weaker secret, it is
    /// the absence of one, and `rmcp` documents 32 bytes as what it wants. A
    /// server that starts on it looks exactly like a server that is protected.
    #[arg(
        long,
        env = "TC_STATE_KEY",
        required_unless_present = "ephemeral_key",
        value_parser = long_enough_key
    )]
    state_key: Option<String>,

    /// Generate a throwaway signing key for this process instead of taking one.
    ///
    /// For running the server in front of a person: `make run-http`, and the
    /// Flutter client. Deliberately a flag somebody has to type, and
    /// deliberately not a fallback, because the difference between this and the
    /// default that used to sit on `--state-key` is that this key is not
    /// *shared*. A published default is a key every reader has; a fresh one is
    /// a key nobody has, including the next instance of this binary — so two of
    /// them cannot continue each other's dialogues, and the property the
    /// reattach scene demonstrates fails loudly rather than silently holding
    /// with a key from a public repository.
    ///
    /// `TC_STATE_KEY` still wins if it is set, so the flag can sit in a make
    /// recipe without overriding an operator who supplied a real key.
    #[arg(long)]
    ephemeral_key: bool,

    /// How long an issued `requestState` stays valid, in seconds.
    ///
    /// SEP-2322 wants this short to bound replay, and also notes an answer may
    /// take "days or months". No value satisfies both, so it is a flag.
    #[arg(long, env = "TC_STATE_TTL_SECS", default_value_t = 900)]
    state_ttl_secs: u64,

    /// Serve Streamable HTTP on this address instead of stdio.
    ///
    /// The MCP endpoint is `/mcp`. Stateless by construction: no sessions,
    /// which is the 2026-07-28 model: the dialogue state is in the
    /// `requestState` the client echoes, not in this process.
    #[arg(long, env = "TC_HTTP_ADDR")]
    http: Option<SocketAddr>,

    /// Additional `Host` header values to accept, repeatable.
    ///
    /// Loopback names are accepted by default. A device on the LAN addresses
    /// this server by its LAN IP, and that IP has to be allowed explicitly.
    /// Host validation is DNS-rebinding protection, not decoration.
    #[arg(long = "allow-host")]
    allow_hosts: Vec<String>,

    /// Also serve the conformance fixture tools the official suite prescribes.
    ///
    /// Off by default so `tools/list` shows the one tool the demo is about.
    #[arg(long, hide = true)]
    conformance_fixtures: bool,
}

/// The shortest signing key this binary will start on, in bytes.
///
/// `rmcp`'s `RequestStateCodec` asks for at least 32 bytes of high entropy and
/// does not enforce it: it accepts whatever it is handed. Length is not
/// entropy, and this check does not pretend otherwise — it rules out the
/// failure that actually happens, which is a placeholder reaching production
/// through an environment variable nobody set on purpose.
const MIN_KEY_BYTES: usize = 32;

/// A `--state-key` long enough to be one, or the reason it is not.
fn long_enough_key(value: &str) -> Result<String, String> {
    let len = value.len();
    if len < MIN_KEY_BYTES {
        return Err(format!(
            "a signing key must be at least {MIN_KEY_BYTES} bytes and this one is {len}; \
             rmcp asks for 32 bytes of high entropy, and the seal is the only runtime check \
             in this server. Use --ephemeral-key for a throwaway one"
        ));
    }
    Ok(value.to_string())
}

#[tokio::main]
async fn main() -> Result<()> {
    // stderr, not stdout: in stdio mode, stdout is the transport.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .compact()
        .init();

    let cli = Cli::parse();
    // `required_unless_present` means this branch is reached only when
    // `--ephemeral-key` was typed: the flag honoured, not a default stepping in.
    let state_key = cli.state_key.unwrap_or_else(|| {
        tracing::warn!(
            "--ephemeral-key: sealing with a key generated for this process, which no other \
             instance can open, so no dialogue outlives it. Development only"
        );
        ephemeral_key()
    });

    let handler = BookingServer::new(state_key.as_bytes())
        .with_ttl(Duration::from_secs(cli.state_ttl_secs))
        .with_conformance_fixtures(cli.conformance_fixtures);

    match cli.http {
        Some(addr) => serve_http(handler, addr, cli.allow_hosts).await,
        None => serve_stdio(handler).await,
    }
}

/// A signing key for this process and nothing else, for `--ephemeral-key`.
///
/// The entropy is the operating system's, reached through `RandomState` — the
/// same source that makes `HashMap` iteration order unpredictable — and it is
/// drawn once: std seeds its key pair per *thread* and derives each instance
/// from it, so the six hashers here buy length rather than randomness. That is
/// the honest accounting, and one draw is enough: what the key has to be is
/// unshared and not worth guessing at, and the six give it the 32 bytes rmcp
/// asks for with room over.
///
/// Not a KDF and not a substitute for a secret manager. `RandomState`'s hasher
/// is unspecified by std and is not a MAC, which is precisely why this is a
/// flag somebody types for a server they are watching, and why the process
/// says so on the way up.
fn ephemeral_key() -> String {
    use std::fmt::Write as _;
    use std::hash::{BuildHasher as _, Hasher as _, RandomState};

    (0..6u8).fold(String::from("ephemeral-"), |mut key, salt| {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u8(salt);
        let _ = write!(key, "{:016x}", hasher.finish());
        key
    })
}

async fn serve_stdio(handler: BookingServer) -> Result<()> {
    tracing::info!(tool = dialogue::TOOL, "serving over stdio");
    let running = handler
        .serve((tokio::io::stdin(), tokio::io::stdout()))
        .await
        .context("starting the stdio server")?;
    running.waiting().await.context("serving")?;
    Ok(())
}

/// Streamable HTTP, stateless: the wiring lives in [`server::http`], shared
/// with the integration test so the tested configuration is the served one.
async fn serve_http(
    handler: BookingServer,
    addr: SocketAddr,
    allow_hosts: Vec<String>,
) -> Result<()> {
    let service = http::service(handler, http::allowed_hosts(&addr, allow_hosts));
    let router = axum::Router::new().nest_service("/mcp", service);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("binding {addr}"))?;

    tracing::info!(tool = dialogue::TOOL, %addr, "serving Streamable HTTP at /mcp");
    axum::serve(listener, router)
        .await
        .context("serving HTTP")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both halves of what `--ephemeral-key` promises, and the second is the
    /// one that makes it safe to ship: the key is long enough to be a key, and
    /// two processes do not get the same one, so it cannot quietly become the
    /// shared secret a deployment runs on.
    #[test]
    fn an_ephemeral_key_is_long_enough_and_never_the_same_twice() {
        let key = ephemeral_key();
        assert!(
            key.len() >= MIN_KEY_BYTES,
            "rmcp asks for at least {MIN_KEY_BYTES} bytes, got {}",
            key.len()
        );
        assert_ne!(key, ephemeral_key(), "two instances must not agree");
    }

    /// The same bar, applied to the key an operator supplies. This used to be
    /// asserted of the generated key only, which checked the one key nobody
    /// can get wrong and left the one they can.
    #[test]
    fn a_supplied_key_shorter_than_the_minimum_is_refused() {
        let error = long_enough_key("x").expect_err("a one-byte key is not a key");
        assert!(error.contains("at least 32 bytes"), "{error}");

        let long = "y".repeat(MIN_KEY_BYTES);
        assert_eq!(long_enough_key(&long).as_deref(), Ok(long.as_str()));
    }
}
