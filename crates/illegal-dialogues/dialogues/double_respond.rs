//! Answering the same round twice.
//!
//! Nothing checks for this. The transition takes `self` by value, so the second
//! call has nothing left to consume: replaying a round is not forbidden, it is
//! unspeakable.

use dialogue::{BookTrip, Session, TripAnswers};

fn main() {
    let answers = TripAnswers {
        destination: "LIS".to_string(),
        dates: "2026-09-01/2026-09-08".to_string(),
    };

    let session = Session::new().call(BookTrip {
        origin: "TLL".to_string(),
    });

    let _first = session.respond(answers.clone());
    let _second = session.respond(answers);
}
