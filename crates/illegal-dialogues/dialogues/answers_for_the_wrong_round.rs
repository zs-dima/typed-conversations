//! Answering round two while the dialogue is still waiting for round one.
//!
//! Each phase accepts only its own answers, so this is a type mismatch — found
//! before the program runs, naming both the round that was asked and the round
//! that was answered.
//!
//! In part 1 of this series the same mistake was `ScenarioError::AnswerMismatch`:
//! a comparison of two sorted key lists, made while serving the request, on a
//! server that had already accepted the call. Here there is nothing to compare.

use dialogue::{BookTrip, Cabin, PartyAnswers, Session};

fn main() {
    let session = Session::new().call(BookTrip {
        origin: "TLL".to_string(),
    });

    let _ = session.respond(PartyAnswers {
        travellers: 2,
        cabin: Cabin::Economy,
    });
}
