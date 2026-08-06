//! Asking for the booking before the traveller has answered.
//!
//! This is the figure. The error names the phase the session is actually in,
//! and the phase it would have to be in — so the message contains the protocol.
//!
//! It reads that cleanly only because `result` is defined exactly once in the
//! whole crate. A second definition turns the note into a candidate list.

use dialogue::{BookTrip, Session};

fn main() {
    let session = Session::new().call(BookTrip {
        origin: "TLL".to_string(),
    });

    let _ = session.result();
}
