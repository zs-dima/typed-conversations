//! The business logic: the only hand-written code here that is not the
//! protocol runtime.
//!
//! Every function is a pure function of a `DialogState`: it returns the next
//! state, plus — for the one round that branches — which way the branch went,
//! and, at the end, the result the terminal phase yields. None mentions a
//! phase, takes a [`crate::Session`], or knows what round it is running in.
//! That is the discipline the design rests on: **a human can write a state
//! update, a human cannot write a transition.**
//!
//! The names are load-bearing too. The generated code calls `on_call`,
//! `on_trip`, `on_party`, `on_confirm` and `finish` by names the contract
//! derives, so a form renamed in the contract breaks this file at compile
//! time, naming exactly what is missing.
//!
//! Pricing is deterministic because the article quotes numbers out of the demo.

use sha2::{Digest as _, Sha256};

use crate::booking::{
    BookTrip, Booking, Cabin, ConfirmAnswers, ConfirmedDecision, PartyAnswers, TripAnswers,
};
use crate::state::DialogState;

/// Base fare per booking, in cents.
const BASE_CENTS: u32 = 40_000;
/// Added per traveller, in cents.
const PER_TRAVELLER_CENTS: u32 = 15_000;
/// Business multiplies the per-traveller component; expressed as a percentage
/// so the arithmetic stays in integers and the quote stays exact.
const BUSINESS_PERCENT: u32 = 250;

pub(crate) fn on_call(mut state: DialogState, args: BookTrip) -> DialogState {
    state.record("origin", args.origin);
    state
}

pub(crate) fn on_trip(mut state: DialogState, answers: TripAnswers) -> DialogState {
    state.record("destination", answers.destination);
    state.record("dates", answers.dates);
    state
}

/// Folds in the party and prices the trip.
///
/// The quote enters the state as soon as it can be computed, because the
/// confirmation round has to show it. That is what makes the envelope carry
/// meaning instead of echoing back what the client already said.
pub(crate) fn on_party(mut state: DialogState, answers: PartyAnswers) -> DialogState {
    state.record("travellers", answers.travellers.to_string());
    state.record("cabin", answers.cabin.as_str());
    state.record("quote_cents", quote_cents(&state).to_string());
    state
}

pub(crate) fn on_confirm(
    mut state: DialogState,
    answers: ConfirmAnswers,
) -> (DialogState, ConfirmedDecision) {
    if answers.confirm {
        return (state, ConfirmedDecision::Booked);
    }

    // Amending replaces the trip details, so everything derived from them goes
    // too: a stale quote would price a trip nobody asked for.
    for key in ["destination", "dates", "travellers", "cabin", "quote_cents"] {
        state.forget(key);
    }
    (state, ConfirmedDecision::Amend)
}

/// The booking, derived from what the traveller chose.
///
/// The reference is a digest of the *answers*, not of the whole state, so it
/// does not move when the server starts recording something new alongside them.
///
/// The price is **read, not recomputed**. By the time this runs the dialogue
/// has crossed the wire at least once and may be finishing on an instance
/// deployed since. Recomputing would book a price nobody agreed to, and only on
/// the days the pricing changed: the worst possible failure schedule.
///
/// # Panics
///
/// Panics if the state carries a `quote_cents` this build cannot read. That is
/// the same choice `principal.rs` makes and for the same reason: the fallback
/// would be a *recomputation*, which is precisely what the paragraph above
/// forbids, and it would happen silently, on exactly the deployments the
/// paragraph is about. A value written by an older or newer instance is the
/// realistic way to get here, and booking a trip at a price nobody quoted is
/// not the safe response to it. Absent is a different case and is handled
/// below.
pub(crate) fn finish(state: &DialogState) -> Booking {
    let mut answers = DialogState::new();
    for key in ["origin", "destination", "dates", "travellers", "cabin"] {
        if let Some(value) = state.get(key) {
            answers.record(key, value);
        }
    }

    Booking {
        booking_ref: format!(
            "BK-{}",
            short_digest(&answers.canonical_bytes(), 3).to_uppercase()
        ),
        // No agreed quote is unreachable through the phase graph: pricing runs
        // before any path to a result. Handled so a future phase cannot turn it
        // into a panic, and kept apart from the unreadable case.
        quote_cents: match agreed_quote(state) {
            Agreed::Cents(cents) => cents,
            Agreed::Nothing => quote_cents(state),
            Agreed::Unreadable(value) => {
                panic!(
                    "the state carries a quote this build cannot read (`{value}`); \
                     recomputing it would book a price nobody agreed to"
                )
            }
        },
    }
}

/// What the state says about the price the traveller confirmed.
///
/// Three cases, not two. The dialogue never having reached the pricing round
/// and the pricing round having written something this build cannot parse look
/// identical to an `Option`, and they call for opposite answers: the first is a
/// state with no price in it, the second is a price we are failing to read.
enum Agreed {
    /// The confirmed quote, as it was written.
    Cents(u32),
    /// Nothing has been priced yet.
    Nothing,
    /// A `quote_cents` is present and is not a number this build understands.
    Unreadable(String),
}

/// The quote the traveller actually confirmed, if the dialogue got that far.
fn agreed_quote(state: &DialogState) -> Agreed {
    match state.get("quote_cents") {
        None => Agreed::Nothing,
        Some(value) => value
            .parse()
            .map_or_else(|_| Agreed::Unreadable(value.to_string()), Agreed::Cents),
    }
}

/// The booking reference: a short, uppercase digest of the canonical answers.
///
/// Short because it is read aloud in a demo. An identifier, not a security
/// boundary; the security boundary is the seal.
fn short_digest(bytes: &[u8], n: usize) -> String {
    use std::fmt::Write as _;

    let digest = Sha256::digest(bytes);
    digest.iter().take(n).fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    })
}

/// The quote for whatever is known so far. Unknown party size prices as one
/// traveller in economy, which is what the first two rounds are for.
///
/// The arithmetic cannot overflow: the contract bounds `travellers` at 9, the
/// generated parser enforces it, and a value that never came through the parser
/// cannot have been sealed by us.
fn quote_cents(state: &DialogState) -> u32 {
    let travellers = state
        .get("travellers")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1)
        .min(MAX_TRAVELLERS);
    let cabin: Cabin = state
        .get("cabin")
        .and_then(|v| v.parse().ok())
        .unwrap_or(Cabin::Economy);

    let per_traveller = match cabin {
        Cabin::Economy => PER_TRAVELLER_CENTS,
        Cabin::Business => PER_TRAVELLER_CENTS * BUSINESS_PERCENT / 100,
    };
    BASE_CENTS + travellers * per_traveller
}

/// Mirrors `int(1..9)` in the contract. Kept as a belt to the parser's braces:
/// this function also runs on state read back from an envelope, and an envelope
/// is the one input that did not come through a parser.
const MAX_TRAVELLERS: u32 = 9;

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn priced(travellers: u32, cabin: Cabin) -> u32 {
        let state = on_party(DialogState::new(), PartyAnswers { travellers, cabin });
        state
            .get("quote_cents")
            .expect("priced")
            .parse()
            .expect("a number")
    }

    #[test]
    fn the_quote_is_deterministic_and_grows_with_the_party() {
        assert_eq!(priced(1, Cabin::Economy), 55_000);
        assert_eq!(priced(2, Cabin::Economy), 70_000);
        assert_eq!(priced(9, Cabin::Economy), 175_000);
        assert_eq!(priced(2, Cabin::Economy), priced(2, Cabin::Economy));
    }

    #[test]
    fn business_costs_more_than_economy_for_the_same_party() {
        assert!(priced(2, Cabin::Business) > priced(2, Cabin::Economy));
    }

    #[test]
    fn the_quote_reaches_the_state_before_the_confirmation_round() {
        let state = on_party(
            DialogState::new(),
            PartyAnswers {
                travellers: 2,
                cabin: Cabin::Economy,
            },
        );
        assert_eq!(state.get("quote_cents"), Some("70000"));
    }

    #[test]
    fn amending_clears_everything_derived_from_the_trip() {
        let state = on_trip(
            DialogState::new(),
            TripAnswers {
                destination: "LIS".to_string(),
                dates: "09-01/09-08".to_string(),
            },
        );
        let state = on_party(
            state,
            PartyAnswers {
                travellers: 2,
                cabin: Cabin::Business,
            },
        );
        let (state, decision) = on_confirm(state, ConfirmAnswers { confirm: false });

        assert_eq!(decision, ConfirmedDecision::Amend);
        assert_eq!(state.get("destination"), None);
        assert_eq!(state.get("quote_cents"), None);
    }

    #[test]
    fn confirming_keeps_the_state_intact() {
        let state = on_trip(
            DialogState::new(),
            TripAnswers {
                destination: "LIS".to_string(),
                dates: "09-01/09-08".to_string(),
            },
        );
        let (state, decision) = on_confirm(state, ConfirmAnswers { confirm: true });
        assert_eq!(decision, ConfirmedDecision::Booked);
        assert_eq!(state.get("destination"), Some("LIS"));
    }

    /// The traveller is booked at the price they confirmed, not at whatever the
    /// rules would say now. The stored figure here is one no rule produces, so
    /// the only way the assertion passes is by reading it.
    #[test]
    fn the_booking_honours_the_quote_that_was_agreed() {
        let mut state = DialogState::new();
        state.record("travellers", "2");
        state.record("cabin", "economy");
        state.record("quote_cents", "12345");

        assert_eq!(finish(&state).quote_cents, 12_345);
        assert_ne!(finish(&state).quote_cents, quote_cents(&state));
    }

    /// A state that never reached the pricing round still yields a booking
    /// rather than a panic. Unreachable through the phase graph; here so that a
    /// future phase cannot make it reachable quietly.
    #[test]
    fn a_state_without_an_agreed_quote_falls_back_to_the_rules() {
        let state = DialogState::new();
        assert_eq!(finish(&state).quote_cents, quote_cents(&state));
    }

    /// The other half of the same rule, and the half that used to be missing:
    /// a `quote_cents` that is *there* and unreadable is not the same as one
    /// that was never written. Falling back would recompute the price, which is
    /// the one thing `finish` promises never to do, and would do it silently on
    /// a state written by another build — the exact scenario the promise exists
    /// for.
    #[test]
    #[should_panic(expected = "this build cannot read")]
    fn an_unreadable_agreed_quote_is_refused_rather_than_recomputed() {
        let mut state = DialogState::new();
        state.record("travellers", "2");
        state.record("cabin", "economy");
        state.record("quote_cents", "70_000");

        let _ = finish(&state);
    }

    /// The contract says `int(1..9)` and the parser enforces it, but this
    /// function also sees state read back from an envelope. A party larger than
    /// the contract allows must not be able to multiply its way out of a u32.
    #[test]
    fn a_party_larger_than_the_contract_allows_cannot_overflow_the_quote() {
        let mut state = DialogState::new();
        state.record("travellers", u32::MAX.to_string());
        state.record("cabin", "business");
        assert_eq!(quote_cents(&state), BASE_CENTS + 9 * 37_500);
    }

    #[test]
    fn the_digest_is_stable_and_the_requested_length() {
        assert_eq!(short_digest(b"typed conversations", 3).len(), 6);
        assert_eq!(short_digest(b"a", 3), short_digest(b"a", 3));
        assert_ne!(short_digest(b"a", 3), short_digest(b"b", 3));
    }

    #[test]
    fn the_booking_reference_depends_on_the_answers_and_nothing_else() {
        let mut state = DialogState::new();
        state.record("origin", "TLL");
        state.record("destination", "LIS");

        let before = finish(&state);
        state.record("some_server_side_note", "irrelevant");
        assert_eq!(finish(&state).booking_ref, before.booking_ref);

        state.record("destination", "OSL");
        assert_ne!(finish(&state).booking_ref, before.booking_ref);
    }
}
