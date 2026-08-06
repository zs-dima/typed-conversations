//! The dialogue state: what a `requestState` actually carries.
//!
//! Deliberately stringly typed. The claim of this repository is about the
//! *phase* of a dialogue, not about its payload: answers are typed on the way
//! in (see [`crate::TripAnswers`] and the other generated answer types), and
//! what survives into the envelope is the flat record of what has been agreed
//! so far. Making this a struct-per-round would prove nothing extra and would
//! make the sealed bytes harder to read in the article.
//!
//! The map is a [`BTreeMap`] so the sealed bytes are reproducible: an envelope
//! that serialises differently on two instances would break resuming elsewhere
//! for a reason that has nothing to do with types.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Everything the server needs to resume a dialogue it does not remember.
///
/// The map is private and the two writers are `pub(crate)`, so `src/logic.rs`
/// is the only code that writes here, and that is a fact rather than a
/// convention: while the writers were public, a private map stopped a caller
/// replacing the state wholesale but not recording into it.
///
/// What actually keeps a foreign state out of an envelope is `Session`, not
/// this type. `DialogState` is public and derives `Deserialize`, so an outside
/// crate can build one with any contents it likes — a derived `Deserialize`
/// does not respect field privacy. It has nowhere to put it:
/// `Session::from_state` is `pub(crate)` too, and a session is reached only by
/// starting a dialogue or by `resume`.
///
/// Reading stays public: the server and the client both display what has been
/// agreed so far, and neither can change it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogState {
    collected: BTreeMap<String, String>,
}

impl DialogState {
    /// A fresh state: nothing collected yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a value under `key`, replacing any previous one.
    ///
    /// `pub(crate)` so that "only `logic` writes state" is enforced rather than
    /// agreed; see the type's own docs.
    pub(crate) fn record(&mut self, key: &str, value: impl Into<String>) {
        self.collected.insert(key.to_string(), value.into());
    }

    /// Forgets `key`, if it was there.
    pub(crate) fn forget(&mut self, key: &str) {
        self.collected.remove(key);
    }

    /// The value recorded under `key`, if any.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.collected.get(key).map(String::as_str)
    }

    /// Canonical bytes: stable key order, no whitespace.
    ///
    /// # Panics
    ///
    /// Panics only if serialisation fails, which this shape cannot do.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("dialog state serialises")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn canonical_bytes_do_not_depend_on_insertion_order() {
        let mut a = DialogState::new();
        a.record("b", "2");
        a.record("a", "1");

        let mut b = DialogState::new();
        b.record("a", "1");
        b.record("b", "2");

        assert_eq!(a.canonical_bytes(), b.canonical_bytes());
    }

    #[test]
    fn canonical_bytes_round_trip() {
        let mut state = DialogState::new();
        state.record("destination", "LIS");
        let decoded: DialogState =
            serde_json::from_slice(&state.canonical_bytes()).expect("round trip");
        assert_eq!(decoded, state);
    }

    #[test]
    fn forgetting_a_key_that_was_never_there_is_not_an_error() {
        let mut state = DialogState::new();
        state.forget("destination");
        state.record("destination", "LIS");
        state.forget("destination");
        assert_eq!(state.get("destination"), None);
    }
}
