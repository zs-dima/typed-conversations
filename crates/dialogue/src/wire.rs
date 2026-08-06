//! The protocol runtime: the parts that are about MRTR, not about this
//! particular dialogue.
//!
//! Nothing here is generated, and nothing here names a phase.
//!
//! # Untrusted by construction
//!
//! On the wire `InputResponses` is `BTreeMap<String, serde_json::Value>`, and
//! an entry is written whether the user accepted, declined, or cancelled. The
//! official SDK example reads `v["content"]["city"]` without looking at
//! `action` at all, which silently turns a refusal into an answer.
//!
//! `accepted_content` is the one function in the crate that reads `action`,
//! and nothing reads `content` without going through it. It is crate private,
//! so the generated parsers are its only callers.
//!
//! # Why a failed parse is not an error
//!
//! *"If the client fails to send all the information requested in a previous
//! `InputRequests`, and the missing information is necessary for the server to
//! process the request, the server **SHOULD** respond with a new
//! `InputRequiredResult` requesting the missing information again, rather than
//! returning an error."*
//!
//! The generated parsers run **before** the transition, so a failure leaves the
//! session still owned by the caller, which can re-seal it and ask again. The
//! prescribed recovery falls out of ownership, not out of a special case;
//! [`AnswerError::should_reask`] is the whole of the policy.

use std::marker::PhantomData;

use rmcp::model::{ClientCapabilities, InputResponses, RequestStateError};
use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};
use thiserror::Error;

/// An opaque `requestState`, as it travels.
///
/// A newtype, not a bare `String`, for the same reason the Dart side uses an
/// extension type: *"Clients **MUST NOT** inspect, parse, modify, or make any
/// assumptions about the `requestState` contents."* Reading it takes an
/// explicit [`RequestState::as_str`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestState(String);

impl RequestState {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes the wrapper.
    #[must_use]
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl From<String> for RequestState {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for RequestState {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

/// What a sealed state is bound to: the principal, the request, and its
/// arguments.
///
/// MRTR Server Requirement 5 asks for *"the authenticated principal"* and *"an
/// identifier for the originating request, e.g. the method name and a digest of
/// its salient parameters"*. This is both, carried as the codec's associated
/// data (authenticated but not stored); the TTL is an argument to
/// `Session::seal`.
///
/// Fields are length-prefixed before hashing so no two different tuples produce
/// the same bytes. It works because an MRTR retry carries the original request
/// parameters again, so the digest is stable across every round of one dialogue
/// and different for any other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding(Vec<u8>);

impl Binding {
    /// Composes the binding for one call.
    ///
    /// `arguments` is the canonical encoding of the tool arguments; only its
    /// digest is kept, so the binding is a fixed size however large the call.
    #[must_use]
    pub fn new(principal: &str, method: &str, tool: &str, arguments: &[u8]) -> Self {
        let mut buf = Vec::new();
        push_field(&mut buf, principal.as_bytes());
        push_field(&mut buf, method.as_bytes());
        push_field(&mut buf, tool.as_bytes());
        push_field(&mut buf, &Sha256::digest(arguments));
        Self(buf)
    }

    /// The bytes to hand the codec as associated data.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

fn push_field(buf: &mut Vec<u8>, field: &[u8]) {
    // A u64 length prefix cannot truncate a Rust slice length on any supported
    // target, so the framing is unambiguous without a fallible conversion.
    buf.extend_from_slice(&(field.len() as u64).to_be_bytes());
    buf.extend_from_slice(field);
}

/// Not nameable outside this crate, so [`CanElicit`] cannot be implemented
/// outside it, and therefore cannot be implemented for anything that is not
/// the witness.
mod sealed {
    pub trait Sealed {}
}

/// The elicitation capability, as a type-level name.
///
/// Never constructed: it only parameterises [`Capability`], the way a phase
/// marker parameterises a `Session`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elicitation {}

/// Proof that the connected client declared a capability.
///
/// MRTR Server Requirement 7: *"Servers MUST NOT send an `inputRequests` that
/// the client has not declared support for."* The only constructor reads the
/// capabilities the client declared, so holding a witness *is* the check: a
/// call site cannot conjure one.
///
/// Where those capabilities come from is this revision's doing: it removed the
/// `initialize` handshake, so a client declares itself on every request, in
/// `_meta.io.modelcontextprotocol/clientCapabilities`. `rmcp`'s accessor reads
/// that first and falls back to a legacy session's handshake, which is why the
/// server hands the witness one `ClientCapabilities` and asks nothing further.
///
/// Zero-sized and `Copy`: the proof costs nothing to carry through a round.
///
/// It does not model the granularity below the capability. A client that
/// declares `elicitation` at all is taken at its word about the mode; that
/// split is stated in `docs/LIMITS.md`, not typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capability<T> {
    marker: PhantomData<fn() -> T>,
}

impl Capability<Elicitation> {
    /// The witness, if the client declared the elicitation capability.
    ///
    /// `None` is the Requirement 7 outcome: a server holding no witness has no
    /// way to build the request it is forbidden to send.
    #[must_use]
    pub fn for_client(capabilities: &ClientCapabilities) -> Option<Self> {
        capabilities.elicitation.as_ref()?;
        Some(Self {
            marker: PhantomData,
        })
    }
}

/// The bound a request builder puts on its proof argument.
///
/// Implemented for exactly one type, [`Capability<Elicitation>`], and sealed so
/// nothing else can join. The bound exists to be *unsatisfiable* from thin air:
/// passing anything else fails to compile, with the message below instead of a
/// trait name the reader has no reason to know.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not proof that the client can answer an elicitation",
    label = "not a capability witness",
    note = "MRTR Server Requirement 7: Servers MUST NOT send an `inputRequests` that \
            the client has not declared support for. The only proof is a \
            `Capability<Elicitation>`, and its one constructor reads the capabilities \
            the client declared on this request."
)]
pub trait CanElicit: sealed::Sealed {}

impl sealed::Sealed for Capability<Elicitation> {}
impl CanElicit for Capability<Elicitation> {}

/// Why an echoed `requestState` did not yield a session.
#[derive(Debug, Error)]
pub enum ResumeError {
    /// Forged, tampered with, expired, presented by a different principal, or
    /// presented against a different call.
    #[error("request state did not verify: {0}")]
    Seal(#[from] RequestStateError),
    /// A well-formed envelope naming a phase this dialogue does not have.
    #[error("`{tag}` is not a phase of this dialogue")]
    UnknownPhase {
        /// The tag as it appeared in the envelope.
        tag: String,
    },
    /// A well-formed envelope naming a phase that is never sealed. It
    /// authenticated, so it was written with our key; no round of this dialogue
    /// can have written it.
    #[error("phase `{tag}` is never sealed, so this state was not issued for a round")]
    NotResumable {
        /// The tag as it appeared in the envelope.
        tag: String,
    },
}

/// Why a round's answers could not be read.
///
/// Every variant except [`AnswerError::Cancelled`] means "ask again": the client
/// is still in the dialogue, it just did not supply what was asked.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AnswerError {
    /// The client did not answer this request at all.
    #[error("no response for `{key}`")]
    Missing {
        /// The `inputRequests` key that went unanswered.
        key: &'static str,
    },
    /// The user declined to provide this input.
    #[error("the user declined `{key}`")]
    Declined {
        /// The `inputRequests` key that was declined.
        key: &'static str,
    },
    /// The user cancelled the interaction. Unlike the others, this ends it.
    #[error("the user cancelled `{key}`")]
    Cancelled {
        /// The `inputRequests` key that was cancelled.
        key: &'static str,
    },
    /// Accepted, but not the shape the published schema asked for.
    #[error("`{key}.{field}` is missing or not the expected type")]
    Malformed {
        /// The `inputRequests` key whose content was wrong.
        key: &'static str,
        /// The field inside `content` that did not parse.
        field: &'static str,
    },
    /// A number outside the range the contract declared, and the schema
    /// published as `minimum` and `maximum`.
    #[error("`{key}.{field}` must be between {min} and {max}")]
    OutOfRange {
        /// The `inputRequests` key whose content was wrong.
        key: &'static str,
        /// The field that was out of range.
        field: &'static str,
        min: u32,
        max: u32,
    },
    /// An `action` this revision does not define.
    #[error("unknown action `{action}` for `{key}`")]
    UnknownAction {
        /// The `inputRequests` key carrying the unknown action.
        key: &'static str,
        /// The verbatim value seen on the wire.
        action: String,
    },
}

impl AnswerError {
    /// Whether the spec's prescribed recovery, asking again, applies.
    ///
    /// Spec 2026-07-28, MRTR Error Handling: *"If the client fails to send all
    /// the information requested in a previous `InputRequests`, and the missing
    /// information is necessary for the server to process the request, the
    /// server **SHOULD** respond with a new `InputRequiredResult` requesting the
    /// missing information again, rather than returning an error."*
    ///
    /// The line this draws is not "refused versus not refused", and it is worth
    /// being exact, because `decline` is the *explicit* refusal of the two.
    /// Spec 2026-07-28, Elicitation, Response Actions, defines them apart:
    /// *"**Decline** (`action: "decline"`): User explicitly declined the
    /// request"* against *"**Cancel** (`action: "cancel"`): User dismissed
    /// without making an explicit choice"*. A decline answers the question that
    /// was asked; a cancellation ends the asking.
    ///
    /// So the recovery clause covers a decline: the information is still
    /// missing and still necessary, and the alternative the spec names —
    /// returning an error — is the outcome it tells servers to avoid. It does
    /// not cover a cancellation, where there is no longer an interaction to
    /// fill a gap in.
    ///
    /// Where a cancellation *should* land is a judgement, and the spec leaves
    /// room for a different one. The same section suggests, non-normatively,
    /// *"**Cancel**: Handle dismissal (e.g., prompt again later)"*, and this
    /// server has no later: it keeps no session, so the call it is inside has
    /// to return something now. It returns an error, which is what puts the
    /// next move where the spec puts the dismissal — with the caller, who is
    /// free to open a fresh dialogue. Prompting again *within* the same call
    /// would be the reading this rejects, because that is asking a person who
    /// just closed the dialog to close it again.
    ///
    /// What bounds the re-asking is the client, not this: `rmcp` drives at most
    /// `DEFAULT_MRTR_MAX_ROUNDS` (10) rounds. A server that wanted to stop
    /// nagging sooner would have to count, which means state, which is the
    /// thing this design does not keep.
    #[must_use]
    pub fn should_reask(&self) -> bool {
        !matches!(self, Self::Cancelled { .. })
    }
}

/// The `content` of an accepted response, or the reason there is none.
///
/// The only function in the crate that reads `action`.
///
/// # Errors
///
/// See [`AnswerError`].
pub(crate) fn accepted_content<'a>(
    responses: Option<&'a InputResponses>,
    key: &'static str,
) -> Result<&'a Map<String, Value>, AnswerError> {
    let response = responses
        .and_then(|r| r.get(key))
        .ok_or(AnswerError::Missing { key })?;

    match response.get("action").and_then(Value::as_str) {
        Some("accept") => {}
        Some("decline") => return Err(AnswerError::Declined { key }),
        Some("cancel") => return Err(AnswerError::Cancelled { key }),
        Some(other) => {
            return Err(AnswerError::UnknownAction {
                key,
                action: other.to_string(),
            });
        }
        // An elicitation result without `action` is not one; treat the round as
        // unanswered rather than guessing which way the user meant it.
        None => return Err(AnswerError::Missing { key }),
    }

    response
        .get("content")
        .and_then(Value::as_object)
        .ok_or(AnswerError::Malformed {
            key,
            field: "content",
        })
}

pub(crate) fn string_field(
    content: &Map<String, Value>,
    key: &'static str,
    field: &'static str,
) -> Result<String, AnswerError> {
    content
        .get(field)
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or(AnswerError::Malformed { key, field })
}

pub(crate) fn boolean_field(
    content: &Map<String, Value>,
    key: &'static str,
    field: &'static str,
) -> Result<bool, AnswerError> {
    content
        .get(field)
        .and_then(Value::as_bool)
        .ok_or(AnswerError::Malformed { key, field })
}

/// A whole number, checked against the range the contract declared.
///
/// The bounds are the ones the published schema carries as `minimum` and
/// `maximum`. Checking them here too is not redundancy: the schema tells a
/// well-behaved client what to send, this tells the server what to believe.
pub(crate) fn integer_field(
    content: &Map<String, Value>,
    key: &'static str,
    field: &'static str,
    min: Option<u32>,
    max: Option<u32>,
) -> Result<u32, AnswerError> {
    let value = content
        .get(field)
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or(AnswerError::Malformed { key, field })?;

    let low = min.unwrap_or(u32::MIN);
    let high = max.unwrap_or(u32::MAX);
    if value < low || value > high {
        return Err(AnswerError::OutOfRange {
            key,
            field,
            min: low,
            max: high,
        });
    }
    Ok(value)
}

/// A value from a closed set, parsed into the enum the contract generated.
pub(crate) fn enum_field<T: std::str::FromStr>(
    content: &Map<String, Value>,
    key: &'static str,
    field: &'static str,
) -> Result<T, AnswerError> {
    string_field(content, key, field)?
        .parse()
        .map_err(|_| AnswerError::Malformed { key, field })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use serde_json::json;

    const KEY: &str = "trip";

    fn responses(value: Value) -> InputResponses {
        let mut map = InputResponses::new();
        map.insert(KEY.to_string(), value);
        map
    }

    #[test]
    fn an_accepted_response_yields_its_content() {
        let r = responses(json!({ "action": "accept", "content": { "destination": "LIS" } }));
        let content = accepted_content(Some(&r), KEY).expect("accepted");
        assert_eq!(
            string_field(content, KEY, "destination").as_deref(),
            Ok("LIS")
        );
    }

    /// The SDK example reads `content` without checking `action`, so a refusal
    /// arrives as an answer. This is the test that says we do not.
    #[test]
    fn a_declined_response_is_not_an_answer_even_though_content_is_present() {
        let r = responses(json!({ "action": "decline", "content": { "destination": "LIS" } }));
        let error = accepted_content(Some(&r), KEY).expect_err("declined");
        assert_eq!(error, AnswerError::Declined { key: KEY });
        assert!(error.should_reask());
    }

    /// Spec 2026-07-28, MRTR Error Handling: a client that did not supply what
    /// was asked is asked again rather than handed an error. A cancellation is
    /// the one outcome that is not a gap to be filled.
    #[test]
    fn only_a_cancellation_ends_the_dialogue() {
        let r = responses(json!({ "action": "cancel" }));
        let error = accepted_content(Some(&r), KEY).expect_err("cancelled");
        assert_eq!(error, AnswerError::Cancelled { key: KEY });
        assert!(!error.should_reask());

        assert!(AnswerError::Missing { key: KEY }.should_reask());
        assert!(
            AnswerError::OutOfRange {
                key: KEY,
                field: "travellers",
                min: 1,
                max: 9
            }
            .should_reask()
        );
    }

    #[test]
    fn an_unanswered_round_is_missing_not_malformed() {
        assert_eq!(
            accepted_content(None, KEY).expect_err("nothing at all"),
            AnswerError::Missing { key: KEY }
        );
        let elsewhere = {
            let mut map = InputResponses::new();
            map.insert("other".to_string(), json!({ "action": "accept" }));
            map
        };
        assert_eq!(
            accepted_content(Some(&elsewhere), KEY).expect_err("wrong key"),
            AnswerError::Missing { key: KEY }
        );
    }

    #[test]
    fn an_unknown_action_is_reported_verbatim() {
        let r = responses(json!({ "action": "maybe", "content": {} }));
        assert_eq!(
            accepted_content(Some(&r), KEY).expect_err("not a defined action"),
            AnswerError::UnknownAction {
                key: KEY,
                action: "maybe".to_string()
            }
        );
    }

    /// Spec 2026-07-28, MRTR Error Handling: *"the server SHOULD ignore any
    /// information it does not recognize or need."*
    #[test]
    fn anything_the_round_did_not_ask_for_is_ignored() {
        let r = responses(json!({
            "action": "accept",
            "content": { "destination": "LIS", "seatPreference": "aisle" }
        }));
        let content = accepted_content(Some(&r), KEY).expect("the extras are not an error");
        assert_eq!(
            string_field(content, KEY, "destination").as_deref(),
            Ok("LIS")
        );
    }

    #[test]
    fn a_number_outside_the_declared_range_is_refused_by_name() {
        let content = json!({ "travellers": 12 });
        let content = content.as_object().expect("an object");
        assert_eq!(
            integer_field(content, KEY, "travellers", Some(1), Some(9))
                .expect_err("12 is above the range"),
            AnswerError::OutOfRange {
                key: KEY,
                field: "travellers",
                min: 1,
                max: 9
            }
        );
        assert_eq!(
            integer_field(content, KEY, "travellers", None, None),
            Ok(12)
        );
    }

    #[test]
    fn a_number_that_is_not_a_number_is_malformed_rather_than_out_of_range() {
        let content = json!({ "travellers": "two" });
        let content = content.as_object().expect("an object");
        assert_eq!(
            integer_field(content, KEY, "travellers", Some(1), Some(9)).expect_err("not a number"),
            AnswerError::Malformed {
                key: KEY,
                field: "travellers"
            }
        );
    }

    /// The binding is length-prefixed, so no two different tuples collide.
    /// Without the prefixes, ("ali", "ce…") and ("alice", "…") would.
    #[test]
    fn the_binding_is_unambiguous_across_field_boundaries() {
        let a = Binding::new("ali", "cetools/call", "book_trip", b"{}");
        let b = Binding::new("alice", "tools/call", "book_trip", b"{}");
        assert_ne!(a, b);
    }

    /// Spec 2026-07-28, MRTR Server Requirement 7: the witness exists exactly
    /// when the client declared the capability. That it is the *only* way to
    /// call the request builder is proved by `elicit_without_capability.rs`
    /// in `crates/illegal-dialogues`.
    #[test]
    fn the_witness_exists_exactly_when_the_client_declared_elicitation() {
        // Built from the wire shape the client actually sends at initialize,
        // not from a builder: the declaration is what travels.
        let declared: ClientCapabilities =
            serde_json::from_value(json!({ "elicitation": {} })).expect("the wire shape");
        assert!(Capability::for_client(&declared).is_some());

        let silent = ClientCapabilities::default();
        assert!(Capability::for_client(&silent).is_none());
    }
}
