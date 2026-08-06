//! Asking the client for input it never offered to give.
//!
//! MRTR Server Requirement 7: a server *"MUST NOT send an `inputRequests` that
//! the client has not declared support for."* The request builder demands
//! proof — a `Capability<Elicitation>` witness whose only constructor reads the
//! capabilities the client declared at initialize — and nothing else satisfies
//! the bound. A server that skipped the check has nothing to pass here.

use dialogue::forms;

fn main() {
    let _ = forms::TRIP.request(());
}
