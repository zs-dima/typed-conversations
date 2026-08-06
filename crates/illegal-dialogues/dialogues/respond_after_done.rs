//! Sending one more message to a dialogue that is finished.
//!
//! `respond` exists in the three phases that are waiting for something, and the
//! note says so: the candidate list here *is* the protocol, which is why this
//! is the one place a list reads better than a single alternative.

use dialogue::{ConfirmAnswers, Done, Session};

fn after(booked: Session<Done>, answers: ConfirmAnswers) {
    let _ = booked.respond(answers);
}

fn main() {}
