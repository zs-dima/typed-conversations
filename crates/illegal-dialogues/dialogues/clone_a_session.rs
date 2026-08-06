//! Making a second copy of a dialogue.
//!
//! This is the case `double_respond.rs` rests on: move semantics is the whole
//! enforcement mechanism there, and a clonable session walks straight through
//! it, since one clone lets a round be answered twice, in two different ways,
//! from one dialogue. The other six stand on a phase's type and would survive.
//!
//! So `Session` does not derive `Clone`, and the absence is a design decision
//! rather than an oversight — which is exactly the kind of thing that gets
//! "fixed" by a well-meaning patch unless there is a test standing on it.

use dialogue::{BookTrip, Session};

fn main() {
    let session = Session::new().call(BookTrip {
        origin: "TLL".to_string(),
    });

    let _spare = session.clone();
}
