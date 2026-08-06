//! A client that answers the forms the server asks.
//!
//! A real client puts a form in front of a person. This one answers from a
//! script, so the demo is reproducible and the article can quote its output.
//!
//! # Dispatched by the contract, not by a hard-coded list
//!
//! The script is keyed by the elicitation's `message`, compared against the
//! generated `forms::*` constants, so there is no string literal here at all,
//! and a form reworded in the contract moves both sides at once. It used to
//! dispatch on the schema's `title`; that field is not in the subset a
//! `requestedSchema` may carry, and `docs/DEVIATIONS.md` records why it went.

use std::sync::{Arc, Mutex};

use dialogue::{AskForm, forms};
use rmcp::model::{
    ClientCapabilities, ClientInfo, ElicitRequestParams, ElicitResult, ElicitationAction,
    ErrorData, Implementation, ProtocolVersion,
};
use rmcp::service::{RequestContext, RoleClient};
use rmcp::{ClientHandler, ErrorData as McpError};
use serde_json::json;

/// What the traveller says, and what they say it to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answering {
    /// Answer every form as scripted, and confirm the quote.
    Books,
    /// Decline the quote once, then answer everything again and confirm.
    ///
    /// Exercises the back edge in the contract from the client's side.
    Amends,
    /// Decline the very first form once, to make the server ask it again.
    ///
    /// This is the spec's *"SHOULD respond with a new `InputRequiredResult`"*
    /// path, driven by a client that really does refuse.
    RefusesOnce,
}

/// A scripted traveller.
#[derive(Clone)]
pub struct Traveller {
    behaviour: Answering,
    /// How many times each form has been asked, so the script can change its
    /// mind on the second showing.
    seen: Arc<Mutex<Vec<String>>>,
    /// Every prompt the server put in front of us, for the demo's transcript.
    transcript: Arc<Mutex<Vec<String>>>,
}

impl Traveller {
    /// A traveller with the given behaviour.
    #[must_use]
    pub fn new(behaviour: Answering) -> Self {
        Self {
            behaviour,
            seen: Arc::new(Mutex::new(Vec::new())),
            transcript: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Everything the server asked, in order.
    #[must_use]
    pub fn transcript(&self) -> Vec<String> {
        self.transcript
            .lock()
            .map_or_else(|e| e.into_inner().clone(), |t| t.clone())
    }

    /// How many times this form has been asked so far, counting this one.
    fn count(&self, key: &str) -> usize {
        let mut seen = self
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        seen.push(key.to_string());
        seen.iter().filter(|k| *k == key).count()
    }

    fn record(&self, line: String) {
        self.transcript
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(line);
    }

    /// The answer to one form, named by the contract rather than by a literal.
    fn answer(&self, form: AskForm) -> ElicitResult {
        let asked = self.count(form.key);
        self.record(format!("{}: {}", form.key, form.message));

        // The one place the script refuses: first showing of the first form.
        if self.behaviour == Answering::RefusesOnce && form.key == forms::TRIP.key && asked == 1 {
            self.record(format!("{}: declined", form.key));
            return ElicitResult::new(ElicitationAction::Decline);
        }

        let content = if form.key == forms::TRIP.key {
            // A second showing is a change of mind only under `Amends`. Under
            // `RefusesOnce` it is the same round again, so the same answer.
            let amending = self.behaviour == Answering::Amends && asked > 1;
            let destination = if amending { "OSL" } else { "LIS" };
            json!({ "destination": destination, "dates": "2026-09-01/2026-09-08" })
        } else if form.key == forms::PARTY.key {
            json!({ "travellers": 2, "cabin": "economy" })
        } else {
            let confirm = !(self.behaviour == Answering::Amends && asked == 1);
            json!({ "confirm": confirm })
        };

        self.record(format!("{}: {content}", form.key));
        ElicitResult::new(ElicitationAction::Accept).with_content(content)
    }
}

impl ClientHandler for Traveller {
    fn get_info(&self) -> ClientInfo {
        ClientInfo::new(
            // Server Requirement 7: declaring elicitation here is what makes
            // the whole dialogue legal.
            ClientCapabilities::builder().enable_elicitation().build(),
            Implementation::new("typed-conversations-client", env!("CARGO_PKG_VERSION")),
        )
        .with_protocol_version(ProtocolVersion::V_2026_07_28)
    }

    async fn create_elicitation(
        &self,
        request: ElicitRequestParams,
        _context: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, ErrorData> {
        let ElicitRequestParams::FormElicitationParams { message, .. } = &request else {
            return Err(McpError::invalid_params(
                "this client only answers form elicitations",
                None,
            ));
        };

        // Both sides of this comparison come from the contract, so no string
        // literal stands between them, and an undeclared form fails loudly.
        let form = [forms::TRIP, forms::PARTY, forms::CONFIRM]
            .into_iter()
            .find(|form| form.message == message.as_str())
            .ok_or_else(|| {
                McpError::invalid_params(
                    format!("the script has nothing to say about `{message}`"),
                    None,
                )
            })?;

        Ok(self.answer(form))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    /// What the traveller said to a `Confirm` form.
    fn confirmed(result: &ElicitResult) -> Option<bool> {
        result.content.as_ref()?.get("confirm")?.as_bool()
    }

    #[test]
    fn a_scripted_traveller_amends_only_on_the_first_confirmation() {
        let traveller = Traveller::new(Answering::Amends);
        let first = traveller.answer(forms::CONFIRM);
        let second = traveller.answer(forms::CONFIRM);

        assert_eq!(confirmed(&first), Some(false));
        assert_eq!(confirmed(&second), Some(true));
    }

    #[test]
    fn an_amending_traveller_picks_somewhere_else_the_second_time() {
        let traveller = Traveller::new(Answering::Amends);
        let first = traveller.answer(forms::TRIP);
        let second = traveller.answer(forms::TRIP);
        assert_ne!(first.content, second.content);
    }

    /// The spec's recovery path needs a client that actually refuses.
    ///
    /// And that answers the round it was asked. The re-ask is the same round,
    /// so the answer is the same answer: a traveller who refuses Lisbon and is
    /// asked again does not come back with Oslo. This used to, because the
    /// script keyed the destination on how many times the form had been shown,
    /// which is true of an amendment and of a re-ask alike.
    #[test]
    fn a_refusing_traveller_declines_once_and_then_answers_the_same_round() {
        let traveller = Traveller::new(Answering::RefusesOnce);
        let first = traveller.answer(forms::TRIP);
        let second = traveller.answer(forms::TRIP);

        assert_eq!(first.action, ElicitationAction::Decline);
        assert_eq!(second.action, ElicitationAction::Accept);

        let booked = Traveller::new(Answering::Books).answer(forms::TRIP);
        assert_eq!(
            second.content, booked.content,
            "a re-asked round is answered the way it would have been the first time"
        );
    }

    /// A form the contract does not declare has no `forms::` constant to
    /// match, so `create_elicitation` refuses it before `answer` is reached.
    #[test]
    fn a_form_the_contract_does_not_declare_has_no_constant_to_match() {
        assert!(
            ![forms::TRIP, forms::PARTY, forms::CONFIRM]
                .into_iter()
                .any(|form| form.message == "Card details?")
        );
    }
}
