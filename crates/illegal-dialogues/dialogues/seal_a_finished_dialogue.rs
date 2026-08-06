//! Offering a finished dialogue back to the client as a continuation.
//!
//! A `requestState` is what a *round* leaves behind. A booked dialogue has no
//! next round, so there is nothing to carry — and `seal` is bound to the phases
//! a round can end in, which makes handing one out impossible rather than
//! merely wrong.
//!
//! The message here is written by us, with `#[diagnostic::on_unimplemented]`,
//! because the one rustc would produce on its own names a trait the reader has
//! no reason to have heard of.

use std::time::Duration;

use dialogue::{Binding, Done, RequestStateCodec, Session};

fn keep_going(booked: Session<Done>, codec: &RequestStateCodec, binding: &Binding) {
    let _ = booked.seal(codec, binding, Duration::from_mins(15));
}

fn main() {}
