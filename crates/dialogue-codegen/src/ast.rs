//! What a parsed contract is.
//!
//! Everything the emitters need, and nothing about how it was written. The
//! derivations that matter (which phase is the opening one, which can be
//! sealed, what a phase's answer type is called) are methods here instead of
//! fields, so that a contract cannot be constructed with them out of step.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    /// The dialogue's name, used to name the generated Dart types.
    pub name: String,
    /// The MCP tool this dialogue is served under.
    pub tool: String,
    /// The message the opening `tools/call` carries.
    pub opens: String,
    /// Phases, in declaration order. The first is the opening phase.
    pub phases: Vec<Phase>,
    pub asks: Vec<Ask>,
    /// Plain messages: the tool arguments and the result.
    pub messages: Vec<Message>,
}

impl Contract {
    /// The phase a dialogue starts in: the first declared.
    ///
    /// # Panics
    ///
    /// Panics on a contract with no phases, which the validator rejects, so
    /// only a `Contract` built by hand can get here.
    #[must_use]
    pub fn opening(&self) -> &Phase {
        self.phases.first().expect("a contract has phases")
    }

    /// The phase a dialogue ends in: the one that yields a result.
    ///
    /// # Panics
    ///
    /// Panics on a contract without exactly one terminal phase, which the
    /// validator rejects.
    #[must_use]
    pub fn terminal(&self) -> &Phase {
        self.phases
            .iter()
            .find(|p| p.yields.is_some())
            .expect("a contract has a terminal phase")
    }

    /// The phases a round can end in, and therefore the ones that are ever
    /// written into a `requestState`.
    ///
    /// Derived rather than declared: a phase is sealable exactly when it is
    /// waiting for an answer. The opening phase has not been called yet and the
    /// terminal one returns a result instead, so neither asks anything.
    pub fn sealable(&self) -> impl Iterator<Item = &Phase> {
        self.phases.iter().filter(|p| p.asks.is_some())
    }

    #[must_use]
    pub fn ask(&self, name: &str) -> Option<&Ask> {
        self.asks.iter().find(|a| a.name == name)
    }

    #[must_use]
    pub fn message(&self, name: &str) -> Option<&Message> {
        self.messages.iter().find(|m| m.name == name)
    }
}

/// One phase, and the edge or edges leaving it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phase {
    /// The type name this phase becomes.
    pub name: String,
    /// The form presented while in this phase, if any.
    pub asks: Option<String>,
    pub transition: Option<Transition>,
    /// The message this phase yields, if it is terminal.
    pub yields: Option<String>,
    /// The line it was declared on, so a validation failure can name it.
    pub line: usize,
}

impl Phase {
    /// The tag this phase travels under: its name in snake case.
    #[must_use]
    pub fn tag(&self) -> String {
        snake_case(&self.name)
    }

    /// The constant naming that tag in the generated Rust.
    #[must_use]
    pub fn tag_const(&self) -> String {
        snake_case(&self.name).to_uppercase()
    }
}

/// Where a phase goes when it is answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transition {
    /// One target: the return type of the transition *is* the next phase, and
    /// no sum type is generated.
    Straight { target: String },
    /// Several targets, distinguished by a business decision.
    Branch {
        /// The generated enum's name.
        outcome: String,
        /// Variant name and target phase, in declaration order.
        arms: Vec<BranchArm>,
    },
}

/// One arm of a branching transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchArm {
    pub variant: String,
    pub target: String,
}

/// An elicitation form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub name: String,
    /// The `message` of the `elicitation/create` request: what the client
    /// shows above the form. Per-field prompts become `description` inside the
    /// schema, which is where the elicitation shape puts them.
    pub message: String,
    /// Its fields, in declaration order.
    pub fields: Vec<Field>,
    /// The line it was declared on.
    pub line: usize,
}

impl Ask {
    /// The key this form is asked under in `inputRequests`.
    #[must_use]
    pub fn key(&self) -> String {
        snake_case(&self.name)
    }

    /// The generated Rust struct holding this form's answers.
    #[must_use]
    pub fn answers_type(&self) -> String {
        format!("{}Answers", self.name)
    }

    /// The hand-written state function a transition out of this form calls.
    #[must_use]
    pub fn logic_fn(&self) -> String {
        format!("on_{}", snake_case(&self.name))
    }

    /// The generated schema file's stem.
    #[must_use]
    pub fn schema_stem(&self) -> String {
        snake_case(&self.name)
    }
}

/// A plain message: the tool arguments, or the result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub name: String,
    /// Its fields, in declaration order.
    pub fields: Vec<Field>,
    /// The line it was declared on.
    pub line: usize,
}

/// One field of a form or a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The field name, as it appears on the wire and in the generated struct.
    pub name: String,
    pub ty: FieldType,
    /// The prompt shown to the user. Absent on message fields, which are not
    /// asked for.
    pub prompt: Option<String>,
    /// The line it was declared on.
    pub line: usize,
}

/// The types the contract language offers.
///
/// Small on purpose: the point of the language is the phase graph, and a rich
/// type system here would be a second, worse JSON Schema. The one exception is
/// the range on an integer, which earns its place twice over: it becomes
/// `minimum`/`maximum` in the published schema, and it is what lets the
/// generated parser reject a party of four billion before any arithmetic
/// touches it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldType {
    Text,
    /// A whole number, optionally bounded.
    Integer {
        min: Option<u32>,
        max: Option<u32>,
    },
    Boolean,
    /// A closed set of string values.
    Enum(Vec<String>),
}

impl FieldType {
    /// The Rust type this becomes.
    #[must_use]
    pub fn rust(&self, field: &str) -> String {
        match self {
            Self::Text => "String".to_string(),
            Self::Integer { .. } => "u32".to_string(),
            Self::Boolean => "bool".to_string(),
            Self::Enum(_) => enum_type_name(field),
        }
    }

    /// The Dart type this becomes.
    #[must_use]
    pub fn dart(&self, field: &str) -> String {
        match self {
            Self::Text => "String".to_string(),
            Self::Integer { .. } => "int".to_string(),
            Self::Boolean => "bool".to_string(),
            Self::Enum(_) => enum_type_name(field),
        }
    }

    /// The JSON Schema `type` keyword.
    #[must_use]
    pub fn json(&self) -> &'static str {
        match self {
            Self::Text | Self::Enum(_) => "string",
            Self::Integer { .. } => "integer",
            Self::Boolean => "boolean",
        }
    }
}

/// Names a contract may not use, because the generated code already does.
///
/// One list for two languages: a name has to be legal in Rust *and* in Dart, so
/// the union is what the contract can accept. Rejecting here is the difference
/// between a message that names the offending line and a syntax error inside
/// `OUT_DIR`, which is the whole reason the validator exists.
///
/// Keywords first, then the handful of type names the emitters write
/// unconditionally. Contract-derived names (`{Dialogue}Phase`, `{Form}Answers`,
/// `{Outcome}Decision`) are not here: they depend on the contract, so the
/// validator checks them for collisions instead.
///
/// Deliberately conservative. Dart's built-in identifiers cannot name a class
/// but can name a variable, so `part` as a field would in fact compile; one
/// list refuses it anyway. Rejecting a name that would have worked costs a
/// contract author one rename. Accepting one that would not costs them a
/// compiler error in a file they are not allowed to edit.
#[rustfmt::skip]
pub const RESERVED: &[&str] = &[
    // Rust, including the keywords reserved for future use.
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
    // Dart, keywords and the built-in identifiers a class may not be named.
    "assert", "case", "catch", "class", "covariant", "default", "deferred", "dynamic", "export",
    "extends", "extension", "external", "factory", "finally", "function", "get", "implements",
    "import", "interface", "is", "late", "library", "mixin", "new", "null", "operator", "part",
    "rethrow", "required", "set", "switch", "this", "throw", "typedef", "var", "void", "with",
    // The emitters' own vocabulary: a form called `Tool` emits a second `TOOL`,
    // a phase called `tag` collides with the module. Both E0428 in `OUT_DIR`.
    "AskForm", "Phase", "RequestState", "Resumed", "Sealable", "Session",
    "tag", "tool", "tool_input_schema", "tool_output_schema", "wire",
];

/// Whether `name` is reserved, compared without regard to case.
///
/// One list covers both, because a name reaches the generated code in two
/// shapes: `Session` as a type and `session` as a struct field or a Dart
/// getter. Neither is available.
#[must_use]
pub fn is_reserved(name: &str) -> bool {
    RESERVED
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(name))
}

/// The generated name of an inline enum: the field name, pascal cased.
///
/// Named after the field alone rather than after the form plus the field, so
/// that `cabin` becomes `Cabin` and not `PartyCabin`. That is only safe because
/// the validator rejects a contract where two enum fields share a name and
/// disagree about their values.
#[must_use]
pub fn enum_type_name(field: &str) -> String {
    pascal_case(field)
}

/// `AwaitingTrip` becomes `awaiting_trip`.
#[must_use]
pub fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i != 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// `booking_ref` becomes `BookingRef`.
#[must_use]
pub fn pascal_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut capitalise = true;
    for ch in name.chars() {
        if ch == '_' {
            capitalise = true;
        } else if capitalise {
            out.extend(ch.to_uppercase());
            capitalise = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// `booking_ref` becomes `bookingRef`, which is what Dart and JSON want.
#[must_use]
pub fn camel_case(name: &str) -> String {
    let pascal = pascal_case(name);
    let mut chars = pascal.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => pascal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn snake_case_splits_on_capitals_but_not_at_the_start() {
        assert_eq!(snake_case("AwaitingTrip"), "awaiting_trip");
        assert_eq!(snake_case("Idle"), "idle");
        assert_eq!(snake_case("already_snake"), "already_snake");
    }

    #[test]
    fn pascal_case_joins_on_underscores() {
        assert_eq!(pascal_case("booking_ref"), "BookingRef");
        assert_eq!(pascal_case("cabin"), "Cabin");
    }

    #[test]
    fn camel_case_lowers_only_the_first_word() {
        assert_eq!(camel_case("booking_ref"), "bookingRef");
        assert_eq!(camel_case("quote_cents"), "quoteCents");
        assert_eq!(camel_case("origin"), "origin");
    }

    #[test]
    fn an_inline_enum_is_named_after_its_field() {
        assert_eq!(enum_type_name("cabin"), "Cabin");
    }
}
