//! One MCP MRTR server that cannot answer out of phase.
//!
//! A library so tests and the demo can build the same handler the binary
//! serves, in-process, without a socket.
//!
//! The official SDK example keeps its progress as `{"awaiting":"city"}` inside
//! `requestState`, opens it, throws it away, and reads the answer without
//! checking `action`. This is the same server with the phase in the type
//! system, so the handler cannot read an answer for the wrong round, finish an
//! unconfirmed dialogue, or hand back a continuation for one that is over.
//!
//! Everything it knows about the dialogue comes from the `dialogue` crate. This
//! crate contributes the transport, the authenticated principal, and what to do
//! when a round cannot be parsed.

pub(crate) mod fixtures;
pub mod handler;
pub mod http;
pub mod principal;

pub use handler::BookingServer;
