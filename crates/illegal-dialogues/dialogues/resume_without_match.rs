//! Handling a dialogue that came back from the wire, but only most of it.
//!
//! `resume` is the one place a phase tag becomes a phase type, and it returns a
//! sum rather than a session. So the phase that arrived has to be dealt with in
//! full: forgetting a round is not a branch that never runs, it is a program
//! that does not compile.
//!
//! This is the case that makes the boundary honest. Everything else in the
//! gallery is about a dialogue held in memory; this one is about a dialogue
//! reconstituted from an opaque blob a client echoed back.

use dialogue::Resumed;

fn handle(resumed: Resumed) {
    match resumed {
        Resumed::AwaitingTrip(_) => {}
        Resumed::AwaitingParty(_) => {}
    }
}

fn main() {}
