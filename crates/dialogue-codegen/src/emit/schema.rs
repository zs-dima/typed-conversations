//! JSON Schema 2020-12, the third output, and the one MCP actually sees.
//!
//! SEP-2106 lifted `inputSchema` and `outputSchema` to full JSON Schema
//! 2020-12. That is the interface definition language MCP has, and it describes
//! messages; nothing in the protocol describes the order they arrive in. So the
//! contract emits both: the phase graph, which only this repository
//! understands, and the schemas, which every MCP client already does.
//!
//! Emitting them from the contract rather than deriving them from the Rust
//! types is deliberate. Deriving would make Dart a second-class consumer of a
//! Rust artefact; emitting keeps all three outputs siblings of one file.
//!
//! The same function produces the string the server compiles in and the file
//! under `contract/generated/`, so the published schema and the served schema
//! cannot disagree.

use std::fmt::Write as _;

use crate::ast::{Ask, Contract, Field, FieldType, Message};

/// The two schema dialects MCP has, and the reason this file is not one
/// function.
///
/// `inputSchema` and `outputSchema` are full JSON Schema 2020-12 since
/// SEP-2106: `title` and `additionalProperties` belong there. An elicitation's
/// `requestedSchema` is what the spec calls *"a restricted subset of JSON
/// Schema"*, *"limited to flat objects with primitive properties only"* (Spec
/// 2026-07-28, Elicitation, Requested Schema), and the subset is drawn around
/// what a client has to render, not around what a validator would accept.
/// Emitting the full dialect there produces a request some SDKs accept and
/// others reject, which is exactly what happened; see `docs/DEVIATIONS.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialect {
    /// `$schema`, `title`, `type`, `additionalProperties`, `properties`,
    /// `required`.
    Full,
    /// `type`, `properties`, `required`, and nothing else.
    ///
    /// That set is the intersection of two SDKs that read the subset
    /// differently *in both directions*, which is worth stating precisely
    /// because it is easy to tell as a simpler story than it is. `rmcp`'s
    /// `ElicitationSchema` models `type`, `title`, `properties`, `required`
    /// and `description`. `mcp_dart` 2.4.0 allows `$schema`, `type`,
    /// `properties` and `required`, and refuses anything else outright. So
    /// each SDK permits a key the other does not, `title` is the one that
    /// actually broke a client, and what both accept is these three.
    ///
    /// `$schema` is therefore dropped for a different reason from `title`, and
    /// not for compatibility: no client ever saw it, because `rmcp` parses the
    /// emitted string into the typed model above and re-serialises *that*.
    /// Emitting it wrote a key into `contract/generated/` that never reached a
    /// wire, so the committed file described something the server does not
    /// send. Dropping it is what makes the two the same object, which is what
    /// `every_form_survives_the_round_trip_the_server_puts_it_through` checks.
    Elicitation,
}

/// The `requestedSchema` of one elicitation form.
#[must_use]
pub fn ask_schema(ask: &Ask) -> String {
    object_schema(&ask.name, &ask.fields, Dialect::Elicitation)
}

/// The `inputSchema` of the tool: what the opening `tools/call` carries.
#[must_use]
pub fn tool_schema(message: &Message) -> String {
    object_schema(&message.name, &message.fields, Dialect::Full)
}

/// The `outputSchema` of the tool: what a completed dialogue returns.
#[must_use]
pub fn result_schema(message: &Message) -> String {
    object_schema(&message.name, &message.fields, Dialect::Full)
}

/// Every file `make contract` writes, as (stem, contents).
#[must_use]
pub fn all(contract: &Contract) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for ask in &contract.asks {
        out.push((ask.schema_stem(), ask_schema(ask)));
    }
    for message in &contract.messages {
        out.push((
            crate::ast::snake_case(&message.name),
            object_schema(&message.name, &message.fields, Dialect::Full),
        ));
    }
    out
}

fn object_schema(title: &str, fields: &[Field], dialect: Dialect) -> String {
    let mut out = String::with_capacity(512);
    out.push_str("{\n");
    if dialect == Dialect::Full {
        out.push_str("  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n");
        let _ = writeln!(out, "  \"title\": \"{title}\",");
    }
    out.push_str("  \"type\": \"object\",\n");
    if dialect == Dialect::Full {
        out.push_str("  \"additionalProperties\": false,\n");
    }
    out.push_str("  \"properties\": {\n");

    for (i, field) in fields.iter().enumerate() {
        let comma = if i + 1 == fields.len() { "" } else { "," };
        let _ = writeln!(out, "    \"{}\": {{", crate::ast::camel_case(&field.name));
        let _ = writeln!(
            out,
            "      \"type\": \"{}\"{}",
            field.ty.json(),
            keyword_comma(field)
        );
        write_constraints(&mut out, field);
        let _ = writeln!(out, "    }}{comma}");
    }

    out.push_str("  },\n");
    out.push_str("  \"required\": [");
    let required: Vec<String> = fields
        .iter()
        .map(|f| format!("\"{}\"", crate::ast::camel_case(&f.name)))
        .collect();
    out.push_str(&required.join(", "));
    out.push_str("]\n}\n");
    out
}

/// Whether the `type` line needs a trailing comma: only if something follows.
fn keyword_comma(field: &Field) -> &'static str {
    let has_constraint = matches!(field.ty, FieldType::Enum(_) | FieldType::Integer { .. });
    if has_constraint || field.prompt.is_some() {
        ","
    } else {
        ""
    }
}

/// The keywords below `type`. All of them are legal in both dialects: the
/// elicitation subset restricts the *object*, not its primitive properties.
fn write_constraints(out: &mut String, field: &Field) {
    let mut lines: Vec<String> = Vec::new();

    match &field.ty {
        FieldType::Enum(values) => {
            let quoted: Vec<String> = values.iter().map(|v| format!("\"{v}\"")).collect();
            lines.push(format!("\"enum\": [{}]", quoted.join(", ")));
        }
        // An unbounded `int` is still bounded: it becomes a `u32` in Rust and
        // is read through a `u32` conversion in the generated parser, so a
        // schema that promised the whole integer line would describe a range
        // the server refuses. `int(1..9)` narrows this; it does not introduce
        // it.
        FieldType::Integer { min, max } => {
            lines.push(format!("\"minimum\": {}", min.unwrap_or(u32::MIN)));
            lines.push(format!("\"maximum\": {}", max.unwrap_or(u32::MAX)));
        }
        FieldType::Text | FieldType::Boolean => {}
    }

    if let Some(prompt) = &field.prompt {
        lines.push(format!("\"description\": \"{}\"", escape(prompt)));
    }

    for (i, line) in lines.iter().enumerate() {
        let comma = if i + 1 == lines.len() { "" } else { "," };
        let _ = writeln!(out, "      {line}{comma}");
    }
}

/// JSON string escaping, per RFC 8259 §7.
///
/// Not just the quote and the backslash: the lexer ends a string only at `"` or
/// a newline, so a prompt can carry a literal tab, and a raw control character
/// inside a JSON string is invalid JSON. That schema is compiled into a `&str`
/// the server parses at every round, so the escape has to be complete rather
/// than plausible.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    const CONTRACT: &str = include_str!("../../../../contract/booking.dialogue");

    fn booking() -> Contract {
        parse("contract/booking.dialogue", CONTRACT).expect("parses")
    }

    /// Whatever else it says, a schema this repository publishes has to be
    /// valid JSON: nothing downstream would tell us otherwise until a client
    /// choked on it.
    ///
    /// Parsed rather than brace-counted. `AskForm::request` and
    /// `BookingServer::tool` both `expect` this and both name this test as the
    /// reason; a balance check would let a raw control character through and
    /// turn that documented impossibility into a panic on the first round.
    #[test]
    fn every_emitted_schema_is_valid_json() {
        for (stem, schema) in all(&booking()) {
            serde_json::from_str::<serde_json::Value>(&schema)
                .unwrap_or_else(|e| panic!("`{stem}` is not valid JSON ({e}):\n{schema}"));
            assert!(schema.ends_with("}\n"), "`{stem}` should end with a brace");
        }
    }

    /// The lexer ends a string at `"` or a newline and at nothing else, so a
    /// prompt can carry a tab. Raw, that is invalid JSON inside a string.
    #[test]
    fn a_control_character_in_a_prompt_is_escaped_rather_than_emitted_raw() {
        let ask = Ask {
            name: "Odd".to_string(),
            message: "m".to_string(),
            fields: vec![Field {
                name: "field".to_string(),
                ty: FieldType::Text,
                prompt: Some("a\ttab and a \u{1}control".to_string()),
                line: 1,
            }],
            line: 1,
        };

        let schema = ask_schema(&ask);
        let parsed: serde_json::Value =
            serde_json::from_str(&schema).expect("an escaped prompt still parses");
        assert_eq!(
            parsed["properties"]["field"]["description"],
            serde_json::json!("a\ttab and a \u{1}control"),
            "the prompt survives the round trip unchanged"
        );
    }

    /// Spec 2026-07-28, elicitation: a `requestedSchema` is a flat object of
    /// primitive properties, with `type`, `properties` and `required` at the
    /// top level and nothing else. A strict client rejects the whole request
    /// over anything it does not recognise there, which is how `title` was
    /// found. Full JSON Schema stays where SEP-2106 put it: the tool's
    /// `inputSchema` and `outputSchema`.
    ///
    /// An allowlist, not a list of the two keys that once went wrong. Naming
    /// what may appear is the only form of this test that catches the *next*
    /// key, and the previous form did not: it let `$schema` through for as long
    /// as it existed.
    #[test]
    fn an_elicitation_schema_carries_nothing_the_subset_forbids() {
        // A set: the rule is which keys may appear, not what order a JSON
        // parser hands them back in.
        let permitted = std::collections::BTreeSet::from(["type", "properties", "required"]);

        for ask in &booking().asks {
            let schema = ask_schema(ask);
            let parsed: serde_json::Value =
                serde_json::from_str(&schema).expect("the emitted schema parses");
            let keys: std::collections::BTreeSet<&str> = parsed
                .as_object()
                .expect("an object")
                .keys()
                .map(String::as_str)
                .collect();

            assert_eq!(keys, permitted, "{}: {schema}", ask.name);
        }
    }

    /// The other half of the same rule: the three keys the elicitation subset
    /// refuses are exactly the ones SEP-2106 lifted the tool's schemas *to*, so
    /// dropping them there would be the opposite mistake.
    ///
    /// An allowlist for the same reason as the test above. A `contains` check
    /// says a key is present and nothing about what else came with it, which is
    /// the shape that let `$schema` sit in the wrong dialect unnoticed; the
    /// lesson does not stop applying because this dialect is the wide one.
    #[test]
    fn a_tool_schema_carries_the_full_dialect_and_nothing_beyond_it() {
        let permitted = std::collections::BTreeSet::from([
            "$schema",
            "title",
            "type",
            "additionalProperties",
            "properties",
            "required",
        ]);

        let contract = booking();
        let tool = tool_schema(contract.message("BookTrip").expect("BookTrip"));
        let parsed: serde_json::Value =
            serde_json::from_str(&tool).expect("the emitted schema parses");
        let keys: std::collections::BTreeSet<&str> = parsed
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();

        assert_eq!(keys, permitted, "{tool}");
        // The values, not only the names: `additionalProperties` is the one
        // that would still be wrong while present.
        assert_eq!(parsed["title"], "BookTrip", "{tool}");
        assert_eq!(parsed["additionalProperties"], false, "{tool}");
        assert_eq!(
            parsed["$schema"], "https://json-schema.org/draft/2020-12/schema",
            "{tool}"
        );
    }

    #[test]
    fn a_bounded_integer_becomes_minimum_and_maximum() {
        let contract = booking();
        let party = ask_schema(contract.ask("Party").expect("Party"));
        assert!(party.contains("\"minimum\": 1"), "{party}");
        assert!(party.contains("\"maximum\": 9"), "{party}");
    }

    #[test]
    fn an_enum_becomes_a_closed_list_of_values() {
        let contract = booking();
        let party = ask_schema(contract.ask("Party").expect("Party"));
        assert!(
            party.contains("\"enum\": [\"economy\", \"business\"]"),
            "{party}"
        );
    }

    #[test]
    fn a_field_prompt_becomes_its_description() {
        let contract = booking();
        let trip = ask_schema(contract.ask("Trip").expect("Trip"));
        assert!(
            trip.contains("\"description\": \"Destination airport\""),
            "{trip}"
        );
    }

    /// Field names are snake case in the contract and camel case on the wire,
    /// because that is what the rest of MCP looks like.
    #[test]
    fn wire_names_are_camel_case() {
        let contract = booking();
        let booking_schema = result_schema(contract.message("Booking").expect("Booking"));
        assert!(
            booking_schema.contains("\"bookingRef\""),
            "{booking_schema}"
        );
        assert!(
            booking_schema.contains("\"quoteCents\""),
            "{booking_schema}"
        );
    }

    #[test]
    fn every_field_is_required() {
        let contract = booking();
        let trip = ask_schema(contract.ask("Trip").expect("Trip"));
        assert!(
            trip.contains("\"required\": [\"destination\", \"dates\"]"),
            "{trip}"
        );
    }
}
