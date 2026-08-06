//! The booking dialogue, with its phase in the type system.
//!
//! MRTR (SEP-2322) says nothing about what goes inside a `requestState`:
//! *"an opaque string meaningful only to the server. Servers are free to encode
//! the state in any format"*. The same revision removed `elicitationId` and
//! told servers to *"encode their own identifier in `requestState`"* instead,
//! so the phase of a dialogue became a string inside a blob.
//!
//! Here it is a type. A [`Session`] carries its phase as a type parameter and
//! every transition consumes `self`, so answering a round twice or asking for
//! the booking early are programs that do not exist. The cases are in
//! `crates/illegal-dialogues`, and they are tests.
//!
//! # The one runtime check
//!
//! Types do not cross the wire; a tag does. [`Session::seal`] writes the tag
//! into an integrity-protected envelope and [`resume`] reads it back as a
//! [`Resumed`] sum the caller must match exhaustively. That is the only place
//! a tag becomes a type, and the place the spec requires to be defended:
//! *"servers MUST treat `requestState` as an attacker-controlled input"*.
//!
//! # What is written by hand
//!
//! Only [`wire`] (what a `requestState` is bound to, and how to read untyped
//! JSON safely) and `src/logic.rs` (pure `DialogState -> DialogState`
//! functions that do not know which phase they run in). Everything below the
//! `include!` is generated from `contract/booking.dialogue` into `OUT_DIR`, so
//! a stale copy cannot exist.
//!
//! A human can write a state update, not a transition. That is what keeps the
//! contract authoritative.

mod logic;
mod state;
pub mod wire;

pub use state::DialogState;
pub use wire::{
    AnswerError, Binding, CanElicit, Capability, Elicitation, RequestState, ResumeError,
};

/// Re-exported so a consumer never has to depend on `rmcp` just to hold a key.
///
/// The seal is the SDK's: SEP-2322 Server Requirement 4 makes integrity
/// protection a MUST, and hand-rolling it here is the one decision in this
/// repository nobody should copy.
pub use rmcp::model::{RequestStateCodec, RequestStateError};

/// The phase algebra, compiled from `contract/booking.dialogue`.
///
/// A module, not an `include!` at the crate root, so the generated imports stay
/// the generated code's own business; at the root they collide with this
/// crate's re-exports. Read the output with `cargo doc --open`, or find it
/// under `target/**/out/booking.rs`.
mod booking {
    include!(concat!(env!("OUT_DIR"), "/booking.rs"));
}

pub use booking::{
    AskForm, AwaitingConfirmation, AwaitingParty, AwaitingTrip, BookTrip, Booking, Cabin,
    ConfirmAnswers, Confirmed, Done, Idle, PartyAnswers, Phase, Resumed, Sealable, Session, TOOL,
    TOOL_INPUT_SCHEMA, TOOL_OUTPUT_SCHEMA, TripAnswers, resume,
};

/// The forms this dialogue puts in front of the user, as the contract declares
/// them. A server builds its `inputRequests` from these and nothing else.
pub mod forms {
    pub use crate::booking::{CONFIRM, PARTY, TRIP};
}
