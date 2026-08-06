//! Who is calling, and what they are calling.
//!
//! MRTR Server Requirement 5 wants the authenticated principal and *"an
//! identifier for the originating request, e.g. the method name and a digest of
//! its salient parameters"* inside the integrity-protected payload. This module
//! assembles both from one `tools/call`.
//!
//! # The principal in a demo
//!
//! rmcp has no notion of a principal: authentication is a tower layer's job and
//! the SDK never sees it. A production server pulls one out of
//! `http::request::Parts` in the MCP extensions, put there by whatever
//! middleware validated the token, and hands it to [`binding_for`].
//!
//! **This demo has no authentication, so every caller is [`ANONYMOUS`].** That
//! is worth being loud about rather than papering over with a header nobody
//! checks: a binding is only as good as the principal it binds to, and one read
//! from an unverified header binds to nothing at all.
//!
//! What the demo does show is the shape: `binding_for` takes the principal as
//! an argument, so the day there is a real one there is exactly one call site
//! to change.

use rmcp::model::CallToolRequestParams;

use dialogue::Binding;

/// The principal a server with no authentication has.
pub const ANONYMOUS: &str = "anonymous";

/// Composes the binding a `requestState` is sealed against.
///
/// The arguments are re-encoded through `serde_json` before hashing so that two
/// spellings of the same call agree: an MRTR retry re-sends the original
/// parameters, and a whitespace or key-order difference between rounds must not
/// invalidate the dialogue.
#[must_use]
pub fn binding_for(principal: &str, request: &CallToolRequestParams) -> Binding {
    let arguments = canonical_arguments(request);
    Binding::new(principal, "tools/call", &request.name, &arguments)
}

/// The tool arguments, re-encoded so that whitespace and key order drop out.
///
/// Not canonical JSON in the JCS sense, and it does not need to be: what it
/// buys is that a client whose serialiser orders keys differently between
/// rounds still opens its own state. The key ordering comes from
/// `serde_json::Map` being a `BTreeMap`, which holds only while nothing in the
/// tree turns on `serde_json/preserve_order`;
/// `the_binding_does_not_depend_on_key_order` is what would notice.
///
/// # Panics
///
/// Panics if the arguments cannot be encoded, which a `serde_json::Map` cannot
/// do. It panics rather than falling back because the fallback would be the
/// empty digest, which is what an *absent* `arguments` binds to: a failure here
/// would silently widen the binding instead of failing it, and this is the one
/// function whose whole job is to fail closed. `DialogState::canonical_bytes`
/// carries the same `expect` for the same reason.
fn canonical_arguments(request: &CallToolRequestParams) -> Vec<u8> {
    request.arguments.as_ref().map_or_else(Vec::new, |args| {
        serde_json::to_vec(args).expect("tool arguments serialise")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use rmcp::model::object;

    fn call(name: &str, args: &serde_json::Value) -> CallToolRequestParams {
        let mut request = CallToolRequestParams::new(name.to_string());
        request.arguments = args.as_object().cloned();
        request
    }

    /// An MRTR retry re-sends the original arguments. If a client's JSON
    /// serialiser ordered keys differently between rounds, a digest over the raw
    /// bytes would break the dialogue for no reason a user could act on.
    #[test]
    fn the_binding_does_not_depend_on_key_order() {
        let one = call(
            "book_trip",
            &serde_json::json!({ "origin": "TLL", "extra": 1 }),
        );
        let other = call(
            "book_trip",
            &serde_json::json!({ "extra": 1, "origin": "TLL" }),
        );
        assert_eq!(binding_for("alice", &one), binding_for("alice", &other));
    }

    #[test]
    fn a_different_caller_or_tool_binds_differently() {
        let request = call("book_trip", &serde_json::json!({ "origin": "TLL" }));
        let elsewhere = call("cancel_trip", &serde_json::json!({ "origin": "TLL" }));

        assert_ne!(
            binding_for("alice", &request),
            binding_for("mallory", &request)
        );
        assert_ne!(
            binding_for("alice", &request),
            binding_for("alice", &elsewhere)
        );
    }

    #[test]
    fn a_call_without_arguments_still_binds() {
        let mut request = CallToolRequestParams::new("book_trip".to_string());
        request.arguments = Some(object(serde_json::json!({})));
        let empty = binding_for("alice", &request);

        let mut bare = CallToolRequestParams::new("book_trip".to_string());
        bare.arguments = None;
        // An absent `arguments` and an empty one are different calls, and the
        // binding says so rather than quietly treating them as the same.
        assert_ne!(empty, binding_for("alice", &bare));
    }
}
