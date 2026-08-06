//! Reading `booking.dialogue`.
//!
//! A hand-written lexer and a recursive-descent parser, because the language is
//! small and because a contract compiler should behave like a compiler: every
//! failure names a line, and none of them is a panic.
//!
//! There is no parser generator here for the same reason there is no `quote!`
//! in the emitters: the whole point of the exercise is that a dialogue IDL
//! need not be a large thing.

use std::fmt;

use thiserror::Error;

use crate::ast::{
    Ask, BranchArm, Contract, Field, FieldType, Message, Phase, Transition, enum_type_name,
};

/// Why a contract did not parse.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{path}:{line}: {kind}")]
pub struct ParseError {
    pub path: String,
    /// One-based.
    pub line: usize,
    /// What went wrong.
    pub kind: ErrorKind,
}

/// The kinds of failure the parser and the validator report.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorKind {
    /// A token that is not part of the language.
    #[error("unexpected character `{0}`")]
    UnexpectedChar(char),
    /// A string that never ends.
    #[error("unterminated string")]
    UnterminatedString,
    /// Something else was required here.
    #[error("expected {expected}, found {found}")]
    Expected {
        /// What the grammar allows at this point.
        expected: String,
        /// What is actually there.
        found: String,
    },
    /// The file ended in the middle of something.
    #[error("unexpected end of file, expected {0}")]
    UnexpectedEof(String),
    /// A name that becomes two things in the generated code.
    #[error("`{name}` is already the name of a generated {first}")]
    Duplicate {
        /// The name used twice.
        name: String,
        /// What it already named.
        first: &'static str,
    },
    /// A name the generated code cannot use.
    #[error("`{0}` is a reserved word in Rust or Dart, or a type the emitters declare themselves")]
    Reserved(String),
    /// Two fields of one form or message sharing a name.
    #[error("`{owner}` declares `{field}` twice")]
    DuplicateField {
        /// The form or message.
        owner: String,
        /// The field name used twice.
        field: String,
    },
    /// An enum where only a form can carry one.
    #[error("`{owner}.{field}` is an enum, and only an `ask` field can be")]
    EnumInMessage {
        /// The message.
        owner: String,
        /// The offending field.
        field: String,
    },
    /// A closed set with nothing in it.
    #[error("the enum `{0}` has no values")]
    EmptyEnum(String),
    /// A branch that branches nowhere.
    #[error("the branch `{0}` has no arms")]
    EmptyBranch(String),
    /// A phase that presents a form and also ends the dialogue.
    #[error("phase `{0}` both asks something and yields a result")]
    TerminalAsks(String),
    /// A name used but never declared.
    #[error("`{name}` is not a declared {kind}")]
    Undeclared {
        /// The name that was referenced.
        name: String,
        /// What kind of thing it should have been.
        kind: &'static str,
    },
    /// The phase graph does not have exactly one terminal phase.
    #[error("a dialogue needs exactly one phase that yields a result, found {0}")]
    TerminalCount(usize),
    /// A phase that neither goes anywhere nor ends.
    #[error("phase `{0}` has no transition and yields nothing")]
    DeadEnd(String),
    /// A phase that both goes somewhere and ends.
    #[error("phase `{0}` both transitions and yields a result")]
    TerminalWithTransition(String),
    /// The opening phase cannot present a form: it has not been called yet.
    #[error("the opening phase `{0}` cannot ask anything, because nothing has called it yet")]
    OpeningAsks(String),
    /// Two enum fields that generate one type, with different values.
    #[error("the enum `{0}` is generated from fields that disagree about its values")]
    EnumMismatch(String),
    /// Two declarations whose derived name is the same one.
    #[error("`{owner}` and `{first}` both derive the {kind} `{derived}`")]
    DerivedCollision {
        /// The name they share.
        derived: String,
        /// What that derived name is: a phase tag, a form key, a schema file.
        kind: &'static str,
        /// The declaration that collided.
        owner: String,
        /// The declaration that got there first.
        first: String,
    },
    /// Two values of one enum that generate the same identifier.
    #[error("the enum `{enum}` declares `{value}` and `{first}`, which generate one variant")]
    DuplicateEnumValue {
        /// The generated enum.
        r#enum: String,
        /// The value that collided.
        value: String,
        /// The value it collided with.
        first: String,
    },
    /// A phase that is neither the opening one nor asks anything.
    #[error(
        "phase `{0}` asks nothing, but only the opening phase may: every other transition \
         consumes the answers to the form its phase presented"
    )]
    SilentPhase(String),
    /// A phase nothing can reach.
    #[error("phase `{0}` is unreachable from the opening phase")]
    Unreachable(String),
    /// An integer range that accepts nothing.
    #[error("the range {min}..{max} accepts no value")]
    EmptyRange { min: u32, max: u32 },
    /// A range bound that is not a number.
    #[error("`{0}` is not a whole number")]
    NotANumber(String),
}

/// Parses and validates a contract.
///
/// # Errors
///
/// Returns the first failure, with the line it is on. `path` appears in the
/// message and is not read from disk.
pub fn parse(path: &str, source: &str) -> Result<Contract, ParseError> {
    let tokens = lex(path, source)?;
    let contract = Parser {
        path,
        tokens: &tokens,
        at: 0,
    }
    .contract()?;
    validate(path, &contract)?;
    Ok(contract)
}

// ── lexing ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Word(String),
    Str(String),
    Open,
    Close,
    Arrow,
    Pipe,
    Colon,
    Comma,
    ParenOpen,
    ParenClose,
    DotDot,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Word(w) => write!(f, "`{w}`"),
            Self::Str(s) => write!(f, "\"{s}\""),
            Self::Open => f.write_str("`{`"),
            Self::Close => f.write_str("`}`"),
            Self::Arrow => f.write_str("`->`"),
            Self::Pipe => f.write_str("`|`"),
            Self::Colon => f.write_str("`:`"),
            Self::Comma => f.write_str("`,`"),
            Self::ParenOpen => f.write_str("`(`"),
            Self::ParenClose => f.write_str("`)`"),
            Self::DotDot => f.write_str("`..`"),
        }
    }
}

#[derive(Debug, Clone)]
struct Spanned {
    tok: Tok,
    line: usize,
}

fn lex(path: &str, source: &str) -> Result<Vec<Spanned>, ParseError> {
    let mut out = Vec::new();
    let mut line = 1;
    let mut chars = source.chars().peekable();

    while let Some(&ch) = chars.peek() {
        match ch {
            '\n' => {
                line += 1;
                chars.next();
            }
            c if c.is_whitespace() => {
                chars.next();
            }
            '/' => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            line += 1;
                            break;
                        }
                    }
                } else {
                    return Err(err(path, line, ErrorKind::UnexpectedChar('/')));
                }
            }
            '"' => {
                chars.next();
                let mut value = String::new();
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\n') | None => {
                            return Err(err(path, line, ErrorKind::UnterminatedString));
                        }
                        Some(c) => value.push(c),
                    }
                }
                out.push(Spanned {
                    tok: Tok::Str(value),
                    line,
                });
            }
            '-' => {
                chars.next();
                if chars.peek() == Some(&'>') {
                    chars.next();
                    out.push(Spanned {
                        tok: Tok::Arrow,
                        line,
                    });
                } else {
                    return Err(err(path, line, ErrorKind::UnexpectedChar('-')));
                }
            }
            '.' => {
                chars.next();
                if chars.peek() == Some(&'.') {
                    chars.next();
                    out.push(Spanned {
                        tok: Tok::DotDot,
                        line,
                    });
                } else {
                    return Err(err(path, line, ErrorKind::UnexpectedChar('.')));
                }
            }
            '{' | '}' | '|' | ':' | ',' | '(' | ')' => {
                chars.next();
                let tok = match ch {
                    '{' => Tok::Open,
                    '}' => Tok::Close,
                    '|' => Tok::Pipe,
                    ':' => Tok::Colon,
                    ',' => Tok::Comma,
                    '(' => Tok::ParenOpen,
                    _ => Tok::ParenClose,
                };
                out.push(Spanned { tok, line });
            }
            c if c.is_ascii_alphanumeric() || c == '_' => {
                let mut word = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        word.push(c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                out.push(Spanned {
                    tok: Tok::Word(word),
                    line,
                });
            }
            other => return Err(err(path, line, ErrorKind::UnexpectedChar(other))),
        }
    }

    Ok(out)
}

// ── parsing ─────────────────────────────────────────────────────────────────

struct Parser<'a> {
    path: &'a str,
    tokens: &'a [Spanned],
    at: usize,
}

impl Parser<'_> {
    fn contract(&mut self) -> Result<Contract, ParseError> {
        self.keyword("dialogue")?;
        let name = self.word("a dialogue name")?;
        self.expect(&Tok::Open)?;

        let mut tool = None;
        let mut opens = None;
        let mut phases = Vec::new();
        let mut asks = Vec::new();
        let mut messages = Vec::new();

        loop {
            if self.eat(&Tok::Close) {
                break;
            }
            match self
                .word("`tool`, `opens`, `phase`, `ask`, `message` or `}`")?
                .as_str()
            {
                "tool" => tool = Some(self.string("the tool name")?),
                "opens" => opens = Some(self.word("the opening message name")?),
                "phase" => phases.push(self.phase()?),
                "ask" => asks.push(self.ask()?),
                "message" => messages.push(self.message()?),
                other => {
                    return Err(self.at_here(ErrorKind::Expected {
                        expected: "`tool`, `opens`, `phase`, `ask`, `message` or `}`".to_string(),
                        found: format!("`{other}`"),
                    }));
                }
            }
        }

        Ok(Contract {
            name,
            tool: tool
                .ok_or_else(|| self.at_here(ErrorKind::UnexpectedEof("`tool`".to_string())))?,
            opens: opens
                .ok_or_else(|| self.at_here(ErrorKind::UnexpectedEof("`opens`".to_string())))?,
            phases,
            asks,
            messages,
        })
    }

    /// `phase Name [asks Form] (-> Target | -> Outcome { V: T, … } | yields Msg)`
    fn phase(&mut self) -> Result<Phase, ParseError> {
        let line = self.line();
        let name = self.word("a phase name")?;
        let mut asks = None;

        if self.peek_word("asks") {
            self.at += 1;
            asks = Some(self.word("a form name")?);
        }

        if self.peek_word("yields") {
            self.at += 1;
            let message = self.word("a message name")?;
            return Ok(Phase {
                name,
                asks,
                transition: None,
                yields: Some(message),
                line,
            });
        }

        self.expect(&Tok::Arrow)?;
        let first = self.word("a phase name or an outcome name")?;

        // `-> Outcome { … }` is a branch; anything else a straight edge.
        let transition = if self.eat(&Tok::Open) {
            let mut arms = Vec::new();
            loop {
                if self.eat(&Tok::Close) {
                    break;
                }
                let variant = self.word("a branch variant name")?;
                self.expect(&Tok::Colon)?;
                let target = self.word("a phase name")?;
                arms.push(BranchArm { variant, target });
                if !self.eat(&Tok::Comma) && !self.eat(&Tok::Pipe) {
                    self.expect(&Tok::Close)?;
                    break;
                }
            }
            Transition::Branch {
                outcome: first,
                arms,
            }
        } else {
            Transition::Straight { target: first }
        };

        Ok(Phase {
            name,
            asks,
            transition: Some(transition),
            yields: None,
            line,
        })
    }

    /// `ask Name "message" { field : type "prompt" … }`
    fn ask(&mut self) -> Result<Ask, ParseError> {
        let line = self.line();
        let name = self.word("a form name")?;
        let message = self.string("the message shown above the form")?;
        let fields = self.fields(true)?;
        Ok(Ask {
            name,
            message,
            fields,
            line,
        })
    }

    /// `message Name { field : type … }`
    fn message(&mut self) -> Result<Message, ParseError> {
        let line = self.line();
        let name = self.word("a message name")?;
        let fields = self.fields(false)?;
        Ok(Message { name, fields, line })
    }

    fn fields(&mut self, prompted: bool) -> Result<Vec<Field>, ParseError> {
        self.expect(&Tok::Open)?;
        let mut fields = Vec::new();
        loop {
            if self.eat(&Tok::Close) {
                break;
            }
            let line = self.line();
            let name = self.word("a field name")?;
            self.expect(&Tok::Colon)?;
            let ty = self.field_type()?;
            let prompt = if prompted {
                Some(self.string("a prompt")?)
            } else {
                None
            };
            fields.push(Field {
                name,
                ty,
                prompt,
                line,
            });
            let _ = self.eat(&Tok::Comma);
        }
        Ok(fields)
    }

    fn field_type(&mut self) -> Result<FieldType, ParseError> {
        let word = self.word("`string`, `int`, `bool` or `enum`")?;
        match word.as_str() {
            "string" => Ok(FieldType::Text),
            "int" => {
                // `int` is unbounded; `int(1..9)` becomes schema min/max and a
                // range check in the generated parser.
                if !self.eat(&Tok::ParenOpen) {
                    return Ok(FieldType::Integer {
                        min: None,
                        max: None,
                    });
                }
                let min = self.number()?;
                self.expect(&Tok::DotDot)?;
                let max = self.number()?;
                self.expect(&Tok::ParenClose)?;
                if min > max {
                    return Err(self.at_here(ErrorKind::EmptyRange { min, max }));
                }
                Ok(FieldType::Integer {
                    min: Some(min),
                    max: Some(max),
                })
            }
            "bool" => Ok(FieldType::Boolean),
            "enum" => {
                self.expect(&Tok::ParenOpen)?;
                let mut values = Vec::new();
                loop {
                    if self.eat(&Tok::ParenClose) {
                        break;
                    }
                    values.push(self.word("an enum value")?);
                    let _ = self.eat(&Tok::Comma);
                }
                Ok(FieldType::Enum(values))
            }
            other => Err(self.at_here(ErrorKind::Expected {
                expected: "`string`, `int`, `bool` or `enum`".to_string(),
                found: format!("`{other}`"),
            })),
        }
    }

    // ── token helpers ───────────────────────────────────────────────────────

    fn keyword(&mut self, want: &str) -> Result<(), ParseError> {
        let word = self.word(&format!("`{want}`"))?;
        if word == want {
            Ok(())
        } else {
            Err(self.at_here(ErrorKind::Expected {
                expected: format!("`{want}`"),
                found: format!("`{word}`"),
            }))
        }
    }

    fn word(&mut self, expected: &str) -> Result<String, ParseError> {
        match self.tokens.get(self.at) {
            Some(Spanned {
                tok: Tok::Word(w),
                line,
            }) => {
                self.at += 1;
                let _ = line;
                Ok(w.clone())
            }
            Some(other) => Err(err(
                self.path,
                other.line,
                ErrorKind::Expected {
                    expected: expected.to_string(),
                    found: other.tok.to_string(),
                },
            )),
            None => Err(self.at_here(ErrorKind::UnexpectedEof(expected.to_string()))),
        }
    }

    fn string(&mut self, expected: &str) -> Result<String, ParseError> {
        match self.tokens.get(self.at) {
            Some(Spanned {
                tok: Tok::Str(s), ..
            }) => {
                self.at += 1;
                Ok(s.clone())
            }
            Some(other) => Err(err(
                self.path,
                other.line,
                ErrorKind::Expected {
                    expected: expected.to_string(),
                    found: other.tok.to_string(),
                },
            )),
            None => Err(self.at_here(ErrorKind::UnexpectedEof(expected.to_string()))),
        }
    }

    fn number(&mut self) -> Result<u32, ParseError> {
        let word = self.word("a whole number")?;
        word.parse()
            .map_err(|_| self.at_here(ErrorKind::NotANumber(word.clone())))
    }

    fn expect(&mut self, want: &Tok) -> Result<(), ParseError> {
        match self.tokens.get(self.at) {
            Some(found) if &found.tok == want => {
                self.at += 1;
                Ok(())
            }
            Some(found) => Err(err(
                self.path,
                found.line,
                ErrorKind::Expected {
                    expected: want.to_string(),
                    found: found.tok.to_string(),
                },
            )),
            None => Err(self.at_here(ErrorKind::UnexpectedEof(want.to_string()))),
        }
    }

    fn eat(&mut self, want: &Tok) -> bool {
        if self.tokens.get(self.at).map(|s| &s.tok) == Some(want) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn peek_word(&self, want: &str) -> bool {
        matches!(self.tokens.get(self.at), Some(Spanned { tok: Tok::Word(w), .. }) if w == want)
    }

    /// The line the next token sits on, or the last one at end of input.
    fn line(&self) -> usize {
        self.tokens
            .get(self.at)
            .or_else(|| self.tokens.last())
            .map_or(1, |s| s.line)
    }

    fn at_here(&self, kind: ErrorKind) -> ParseError {
        err(self.path, self.line(), kind)
    }
}

fn err(path: &str, line: usize, kind: ErrorKind) -> ParseError {
    ParseError {
        path: path.to_string(),
        line,
        kind,
    }
}

// ── validation ──────────────────────────────────────────────────────────────

/// The invariants the emitters are allowed to assume.
///
/// Checked here rather than trusted, because every one of them turns into
/// generated code that would otherwise fail to compile with a message pointing
/// at `OUT_DIR` instead of at the contract.
fn validate(path: &str, contract: &Contract) -> Result<(), ParseError> {
    let fail = |line, kind| Err(err(path, line, kind));

    if contract.phases.is_empty() {
        return fail(1, ErrorKind::TerminalCount(0));
    }

    let terminals = contract
        .phases
        .iter()
        .filter(|p| p.yields.is_some())
        .count();
    if terminals != 1 {
        return fail(1, ErrorKind::TerminalCount(terminals));
    }

    let phase_names: Vec<&str> = contract.phases.iter().map(|p| p.name.as_str()).collect();

    for phase in &contract.phases {
        match (&phase.transition, &phase.yields) {
            (None, None) => return fail(phase.line, ErrorKind::DeadEnd(phase.name.clone())),
            (Some(_), Some(_)) => {
                return fail(
                    phase.line,
                    ErrorKind::TerminalWithTransition(phase.name.clone()),
                );
            }
            _ => {}
        }

        // Asking seals a phase into a `requestState`, yielding returns a result
        // instead. Both would put the terminal phase into `Resumed`.
        if phase.asks.is_some() && phase.yields.is_some() {
            return fail(phase.line, ErrorKind::TerminalAsks(phase.name.clone()));
        }

        if let Some(form) = &phase.asks
            && contract.ask(form).is_none()
        {
            return fail(
                phase.line,
                ErrorKind::Undeclared {
                    name: form.clone(),
                    kind: "form",
                },
            );
        }

        if let Some(message) = &phase.yields
            && contract.message(message).is_none()
        {
            return fail(
                phase.line,
                ErrorKind::Undeclared {
                    name: message.clone(),
                    kind: "message",
                },
            );
        }

        if let Some(Transition::Branch { outcome, arms }) = &phase.transition
            && arms.is_empty()
        {
            return fail(phase.line, ErrorKind::EmptyBranch(outcome.clone()));
        }

        for target in targets(phase) {
            if !phase_names.contains(&target) {
                return fail(
                    phase.line,
                    ErrorKind::Undeclared {
                        name: target.to_string(),
                        kind: "phase",
                    },
                );
            }
        }
    }

    if contract.message(&contract.opens).is_none() {
        return fail(
            1,
            ErrorKind::Undeclared {
                name: contract.opens.clone(),
                kind: "message",
            },
        );
    }

    // The opening phase is reached by the tool call, not by an answer.
    let opening = contract.opening();
    if opening.asks.is_some() {
        return fail(opening.line, ErrorKind::OpeningAsks(opening.name.clone()));
    }

    // Before the silent-phase rule below: unreachable is the more fundamental
    // complaint about a phase that is both.
    let reachable = reachable_from(contract, &opening.name);
    if let Some(orphan) = contract
        .phases
        .iter()
        .find(|p| !reachable.contains(&p.name.as_str()))
    {
        return fail(orphan.line, ErrorKind::Unreachable(orphan.name.clone()));
    }

    // A transition consumes something: tool arguments for the opening phase,
    // form answers for every other. A phase with neither gets the emitter's
    // opening shape — a second `call` re-reading the tool arguments, which
    // compiles.
    if let Some(silent) = contract
        .phases
        .iter()
        .find(|p| p.asks.is_none() && p.transition.is_some() && p.name != opening.name)
    {
        return fail(silent.line, ErrorKind::SilentPhase(silent.name.clone()));
    }

    validate_fields(path, contract)?;
    validate_names(path, contract)
}

/// What a form or a message may say about its own fields.
fn validate_fields(path: &str, contract: &Contract) -> Result<(), ParseError> {
    let fail = |line, kind| Err(err(path, line, kind));

    let owners = contract
        .asks
        .iter()
        .map(|a| (a.name.as_str(), &a.fields, true))
        .chain(
            contract
                .messages
                .iter()
                .map(|m| (m.name.as_str(), &m.fields, false)),
        );

    for (owner, fields, is_form) in owners {
        let mut seen: Vec<&str> = Vec::new();
        for field in fields {
            if seen.contains(&field.name.as_str()) {
                return fail(
                    field.line,
                    ErrorKind::DuplicateField {
                        owner: owner.to_string(),
                        field: field.name.clone(),
                    },
                );
            }
            seen.push(&field.name);

            if let FieldType::Enum(values) = &field.ty {
                // A message crosses via `serde` and a Dart cast, and neither
                // produces a generated enum. Only a form field reaches a parser.
                if !is_form {
                    return fail(
                        field.line,
                        ErrorKind::EnumInMessage {
                            owner: owner.to_string(),
                            field: field.name.clone(),
                        },
                    );
                }
                if values.is_empty() {
                    return fail(field.line, ErrorKind::EmptyEnum(field.name.clone()));
                }
            }
        }
    }

    // Keyed on the generated name, not the field: `seat_class` and `seatClass`
    // are two fields and one `SeatClass`, so their values must agree.
    let mut seen: Vec<(String, &Vec<String>)> = Vec::new();
    for field in contract.asks.iter().flat_map(|a| &a.fields) {
        let FieldType::Enum(values) = &field.ty else {
            continue;
        };
        let generated = enum_type_name(&field.name);
        if let Some((_, previous)) = seen.iter().find(|(name, _)| *name == generated) {
            if *previous != values {
                return fail(field.line, ErrorKind::EnumMismatch(generated));
            }
        } else {
            seen.push((generated, values));
        }
    }

    Ok(())
}

/// Every name the contract turns into a top-level item, checked once.
///
/// Phases, messages, branch outcomes and their decision enums, form answer
/// types and inline enums all become items side by side in one generated
/// module. Checking them per kind, as this used to, let a message and a branch
/// outcome share a name and fail in `OUT_DIR` instead of here.
fn validate_names(path: &str, contract: &Contract) -> Result<(), ParseError> {
    let mut generated: Vec<(String, &'static str, usize)> = Vec::new();

    for phase in &contract.phases {
        generated.push((phase.name.clone(), "phase", phase.line));
        if let Some(Transition::Branch { outcome, .. }) = &phase.transition {
            generated.push((outcome.clone(), "branch", phase.line));
            generated.push((format!("{outcome}Decision"), "branch", phase.line));
        }
    }
    for ask in &contract.asks {
        generated.push((ask.name.clone(), "form", ask.line));
        generated.push((ask.answers_type(), "form", ask.line));
        for field in &ask.fields {
            if matches!(field.ty, FieldType::Enum(_)) {
                let name = enum_type_name(&field.name);
                // Deduplicated against other enums only: two fields sharing one
                // enum is legal (`EnumMismatch` checks it), an enum colliding
                // with a phase or a message is not.
                if !generated
                    .iter()
                    .any(|(seen, kind, _)| *seen == name && *kind == "enum")
                {
                    generated.push((name, "enum", field.line));
                }
            }
        }
    }
    for message in &contract.messages {
        generated.push((message.name.clone(), "message", message.line));
    }

    // The sealed hierarchy Dart emits takes the dialogue's own name.
    generated.push((format!("{}Phase", contract.name), "dialogue", 1));

    let mut seen: Vec<(&str, &'static str)> = Vec::new();
    for (name, kind, line) in &generated {
        if crate::ast::is_reserved(name) {
            return Err(err(path, *line, ErrorKind::Reserved(name.clone())));
        }
        if let Some((_, first)) = seen.iter().find(|(previous, _)| previous == name) {
            return Err(err(
                path,
                *line,
                ErrorKind::Duplicate {
                    name: name.clone(),
                    first,
                },
            ));
        }
        seen.push((name, kind));
    }

    // Field names become struct fields and Dart getters: same list.
    for field in contract
        .asks
        .iter()
        .flat_map(|a| &a.fields)
        .chain(contract.messages.iter().flat_map(|m| &m.fields))
    {
        if crate::ast::is_reserved(&field.name) {
            return Err(err(
                path,
                field.line,
                ErrorKind::Reserved(field.name.clone()),
            ));
        }
    }

    validate_derived_names(path, contract)?;
    validate_enum_values(path, contract)
}

/// The names the contract does not write but the emitters derive from it.
///
/// Declared names being unique is not enough, because the derivations are not
/// injective: `snake_case` inserts `_` before an upper-case letter and passes
/// an existing one through, so `AwaitingTrip` and `Awaiting_trip` are two legal
/// phase names and one tag. What that produces downstream is a duplicate
/// constant and two identical match arms in `resume` — E0428 in `OUT_DIR` —
/// and, for two forms, one `inputRequests` key and one schema file where two
/// were meant, the second silently overwriting the first.
fn validate_derived_names(path: &str, contract: &Contract) -> Result<(), ParseError> {
    let mut seen: Vec<(String, &'static str, String)> = Vec::new();

    let derived = contract
        .phases
        .iter()
        .map(|phase| (phase.tag(), "phase tag", phase.name.clone(), phase.line))
        .chain(
            contract
                .asks
                .iter()
                .map(|ask| (ask.key(), "form key", ask.name.clone(), ask.line)),
        )
        .chain(
            contract
                .asks
                .iter()
                .map(|ask| (ask.schema_stem(), "schema file", ask.name.clone(), ask.line)),
        )
        .chain(contract.messages.iter().map(|message| {
            (
                crate::ast::snake_case(&message.name),
                "schema file",
                message.name.clone(),
                message.line,
            )
        }));

    for (name, kind, owner, line) in derived {
        if let Some((_, _, first)) = seen
            .iter()
            .find(|(previous, previous_kind, _)| *previous == name && *previous_kind == kind)
        {
            return Err(err(
                path,
                line,
                ErrorKind::DerivedCollision {
                    derived: name,
                    kind,
                    owner,
                    first: first.clone(),
                },
            ));
        }
        seen.push((name, kind, owner));
    }

    Ok(())
}

/// The values inside an `enum`, which become identifiers in both languages.
///
/// Held to the same list as every other name, and checked for collisions after
/// the case conversion rather than before it: `pascal_case` gives one Rust
/// variant for `economy` and `Economy`, and `camel_case` one Dart constant for
/// `seat_class` and `seatClass`. A duplicate variant is E0428; a value that is
/// a Dart keyword is a syntax error in a file with no author to fix it.
fn validate_enum_values(path: &str, contract: &Contract) -> Result<(), ParseError> {
    for field in contract.asks.iter().flat_map(|a| &a.fields) {
        let FieldType::Enum(values) = &field.ty else {
            continue;
        };

        let mut seen: Vec<(String, &str)> = Vec::new();
        for value in values {
            if crate::ast::is_reserved(value) {
                return Err(err(path, field.line, ErrorKind::Reserved(value.clone())));
            }

            // One key for both languages: a collision in either is a collision.
            let key = crate::ast::pascal_case(value);
            if let Some((_, first)) = seen.iter().find(|(previous, _)| *previous == key) {
                return Err(err(
                    path,
                    field.line,
                    ErrorKind::DuplicateEnumValue {
                        r#enum: enum_type_name(&field.name),
                        value: value.clone(),
                        first: (*first).to_string(),
                    },
                ));
            }
            seen.push((key, value));
        }
    }

    Ok(())
}

fn targets(phase: &Phase) -> Vec<&str> {
    match &phase.transition {
        None => Vec::new(),
        Some(Transition::Straight { target }) => vec![target.as_str()],
        Some(Transition::Branch { arms, .. }) => arms.iter().map(|a| a.target.as_str()).collect(),
    }
}

fn reachable_from<'a>(contract: &'a Contract, start: &'a str) -> Vec<&'a str> {
    let mut seen = vec![start];
    let mut queue = vec![start];
    while let Some(name) = queue.pop() {
        let Some(phase) = contract.phases.iter().find(|p| p.name == name) else {
            continue;
        };
        for target in targets(phase) {
            if !seen.contains(&target) {
                seen.push(target);
                queue.push(target);
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    const CONTRACT: &str = include_str!("../../../contract/booking.dialogue");

    fn booking() -> Contract {
        parse("contract/booking.dialogue", CONTRACT).expect("the shipped contract parses")
    }

    #[test]
    fn the_shipped_contract_parses() {
        let contract = booking();
        assert_eq!(contract.name, "Booking");
        assert_eq!(contract.tool, "book_trip");
        assert_eq!(contract.opens, "BookTrip");
        assert_eq!(contract.phases.len(), 5);
        assert_eq!(contract.asks.len(), 3);
        assert_eq!(contract.messages.len(), 2);
    }

    #[test]
    fn the_opening_and_terminal_phases_are_derived_not_declared() {
        let contract = booking();
        assert_eq!(contract.opening().name, "Idle");
        assert_eq!(contract.terminal().name, "Done");
    }

    /// The set `resume` returns is exactly the set of phases that ask
    /// something. Nothing declares it, and nothing can get it out of step.
    #[test]
    fn the_sealable_phases_are_the_ones_that_ask_something() {
        let contract = booking();
        let sealable: Vec<&str> = contract.sealable().map(|p| p.name.as_str()).collect();
        assert_eq!(
            sealable,
            ["AwaitingTrip", "AwaitingParty", "AwaitingConfirmation"]
        );
    }

    #[test]
    fn the_only_branch_is_the_confirmation_round() {
        let contract = booking();
        let branches: Vec<&str> = contract
            .phases
            .iter()
            .filter(|p| matches!(p.transition, Some(Transition::Branch { .. })))
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(branches, ["AwaitingConfirmation"]);
    }

    #[test]
    fn comments_and_prompts_survive_the_lexer() {
        let contract = booking();
        let trip = contract.ask("Trip").expect("Trip is declared");
        assert_eq!(trip.message, "Where are you going, and when?");
        assert_eq!(trip.fields[0].name, "destination");
        assert_eq!(
            trip.fields[0].prompt.as_deref(),
            Some("Destination airport")
        );
    }

    fn kind_of(source: &str) -> ErrorKind {
        parse("test.dialogue", source)
            .expect_err("this contract is invalid")
            .kind
    }

    #[test]
    fn a_transition_to_a_phase_that_does_not_exist_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> Nowhere
                   phase B yields M
                   message M { x : string } }"#
            ),
            ErrorKind::Undeclared {
                name: "Nowhere".to_string(),
                kind: "phase"
            }
        );
    }

    #[test]
    fn a_dialogue_without_exactly_one_ending_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B -> A
                   message M { x : string } }"#
            ),
            ErrorKind::TerminalCount(0)
        );
    }

    /// The converse of the rule below, and the one that used to be missing.
    /// The emitter has two shapes for a transition and picks by whether the
    /// phase asks, so a phase that asks nothing gets the opening one: a second
    /// `call` taking the tool arguments again, mid-dialogue.
    #[test]
    fn a_phase_that_is_neither_opening_nor_asking_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> Pause
                   phase Pause -> B
                   phase B asks F -> Done
                   phase Done yields M
                   ask F "f" { x : string "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::SilentPhase("Pause".to_string())
        );
    }

    /// `snake_case` is not injective, so two legal phase names can be one tag.
    /// Downstream that is a duplicate constant and two identical arms in the
    /// `resume` match, both of them errors inside `OUT_DIR`.
    #[test]
    fn two_phases_whose_tags_collide_are_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> AwaitingTrip
                   phase AwaitingTrip asks F -> Awaiting_trip
                   phase Awaiting_trip asks G -> Done
                   phase Done yields M
                   ask F "f" { x : string "?" }
                   ask G "g" { y : string "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::DerivedCollision {
                derived: "awaiting_trip".to_string(),
                kind: "phase tag",
                owner: "Awaiting_trip".to_string(),
                first: "AwaitingTrip".to_string(),
            }
        );
    }

    /// Two forms with one key are one `inputRequests` entry and one schema
    /// file: the second write silently replaces the first, and regeneration is
    /// byte-identical afterwards, so `contract-check` confirms the wrong tree.
    #[test]
    fn two_forms_whose_keys_collide_are_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks AB -> C
                   phase C asks A_b -> Done
                   phase Done yields M
                   ask AB "f" { x : string "?" }
                   ask A_b "g" { y : string "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::DerivedCollision {
                derived: "a_b".to_string(),
                kind: "form key",
                owner: "A_b".to_string(),
                first: "AB".to_string(),
            }
        );
    }

    /// An enum sharing a name with a phase used to pass, because the check
    /// skipped a generated name it had already seen — and phases are seen
    /// first, so the collision it was meant to catch was the one it hid.
    #[test]
    fn an_enum_that_collides_with_a_phase_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> Cabin
                   phase Cabin asks F -> Done
                   phase Done yields M
                   ask F "f" { cabin : enum(economy, business) "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::Duplicate {
                name: "Cabin".to_string(),
                first: "phase",
            }
        );
    }

    /// Two values, one variant. Rust calls that E0428 and Dart calls it a
    /// duplicate constant; the contract calls it a mistake and says so here.
    #[test]
    fn two_enum_values_that_generate_one_variant_are_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F -> Done
                   phase Done yields M
                   ask F "f" { cabin : enum(seat_class, seatClass) "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::DuplicateEnumValue {
                r#enum: "Cabin".to_string(),
                value: "seatClass".to_string(),
                first: "seat_class".to_string(),
            }
        );
    }

    /// Enum values reach the generated code as identifiers too, and used to be
    /// the one kind of name nothing held to the list: `new` is a Dart keyword,
    /// so it is a syntax error in a file nobody is allowed to edit.
    #[test]
    fn an_enum_value_that_is_a_keyword_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F -> Done
                   phase Done yields M
                   ask F "f" { cabin : enum(new, economy) "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::Reserved("new".to_string())
        );
    }

    /// A form called `Tool` emits a second `TOOL`, beside the constant the
    /// emitter writes for every contract. The reserved list now covers the
    /// emitters' own items and not only their types.
    #[test]
    fn a_name_that_collides_with_an_emitted_constant_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks Tool -> Done
                   phase Done yields M
                   ask Tool "f" { x : string "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::Reserved("Tool".to_string())
        );
    }

    #[test]
    fn an_opening_phase_that_asks_something_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A asks F -> B
                   phase B yields M
                   ask F "f" { x : string "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::OpeningAsks("A".to_string())
        );
    }

    #[test]
    fn an_unreachable_phase_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B yields M
                   phase Lost -> B
                   message M { x : string } }"#
            ),
            ErrorKind::Unreachable("Lost".to_string())
        );
    }

    #[test]
    fn a_phase_declared_twice_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase A -> B
                   phase B yields M
                   message M { x : string } }"#
            ),
            ErrorKind::Duplicate {
                name: "A".to_string(),
                first: "phase"
            }
        );
    }

    /// Every name the contract turns into a top-level item shares one
    /// namespace in the generated module, so the check is one list and not one
    /// per kind. A message named after a branch outcome used to reach
    /// `OUT_DIR` and fail there.
    #[test]
    fn a_name_that_becomes_two_generated_types_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F -> Outcome { Yes: C, No: A }
                   phase C yields M
                   ask F "f" { x : string "?" }
                   message M { x : string }
                   message Outcome { y : string } }"#
            ),
            ErrorKind::Duplicate {
                name: "Outcome".to_string(),
                first: "branch"
            }
        );
    }

    /// The answer type of a form is `{Form}Answers`, and it is a top-level item
    /// like any other.
    #[test]
    fn a_message_named_after_a_forms_answer_type_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F -> C
                   phase C yields M
                   ask F "f" { x : string "?" }
                   message M { x : string }
                   message FAnswers { y : string } }"#
            ),
            ErrorKind::Duplicate {
                name: "FAnswers".to_string(),
                first: "form"
            }
        );
    }

    /// The generated code would not compile, and the error would point at
    /// `OUT_DIR` rather than at the line that caused it.
    #[test]
    fn a_name_the_target_languages_reserve_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> Match
                   phase Match yields M
                   message M { x : string } }"#
            ),
            ErrorKind::Reserved("Match".to_string())
        );

        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B yields M
                   message M { class : string } }"#
            ),
            ErrorKind::Reserved("class".to_string())
        );
    }

    /// `Session` is not a keyword in either language; it is the type the Rust
    /// emitter writes for every contract.
    #[test]
    fn a_name_the_emitters_declare_themselves_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> Session
                   phase Session yields M
                   message M { x : string } }"#
            ),
            ErrorKind::Reserved("Session".to_string())
        );
    }

    #[test]
    fn a_form_that_declares_one_field_twice_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F -> C
                   phase C yields M
                   ask F "f" { x : string "?" x : int "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::DuplicateField {
                owner: "F".to_string(),
                field: "x".to_string()
            }
        );
    }

    /// A message crosses the wire through `serde` and a Dart cast, and a
    /// generated enum is neither `Serialize` nor something `as` can produce.
    /// Only a form field reaches a parser that can read one.
    #[test]
    fn an_enum_in_a_message_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B yields M
                   message M { cabin : enum(a, b) } }"#
            ),
            ErrorKind::EnumInMessage {
                owner: "M".to_string(),
                field: "cabin".to_string()
            }
        );
    }

    #[test]
    fn a_branch_with_no_arms_and_an_enum_with_no_values_are_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F -> Outcome { }
                   phase C yields M
                   ask F "f" { x : string "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::EmptyBranch("Outcome".to_string())
        );

        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F -> C
                   phase C yields M
                   ask F "f" { cabin : enum() "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::EmptyEnum("cabin".to_string())
        );
    }

    /// A phase that asks is sealed into a `requestState`; a phase that yields
    /// returns a result instead. Both at once would put the terminal phase into
    /// `Resumed`, which the sealable set is derived to prevent.
    #[test]
    fn a_terminal_phase_that_also_asks_is_rejected() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks F yields M
                   ask F "f" { x : string "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::TerminalAsks("B".to_string())
        );
    }

    /// A validation failure names the line the offending declaration is on,
    /// not the line the file starts on.
    #[test]
    fn a_validation_error_names_the_declaration_it_is_about() {
        let error = parse(
            "test.dialogue",
            "dialogue D {\n    tool \"t\"\n    opens M\n    phase A -> B\n    phase B yields M\n    phase Lost -> B\n    message M { x : string }\n}",
        )
        .expect_err("Lost is unreachable");

        assert_eq!(error.kind, ErrorKind::Unreachable("Lost".to_string()));
        assert_eq!(error.line, 6);
    }

    /// Keyed on the generated type, not on the field: two fields spelled
    /// differently can still become one `Cabin`, and used to slip through.
    #[test]
    fn two_enum_fields_generating_one_type_must_agree() {
        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks G -> C
                   phase C yields M
                   ask F "f" { cabin : enum(a, b) "?" }
                   ask G "g" { cabin : enum(a, c) "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::EnumMismatch("Cabin".to_string())
        );

        assert_eq!(
            kind_of(
                r#"dialogue D { tool "t" opens M
                   phase A -> B
                   phase B asks G -> C
                   phase C yields M
                   ask F "f" { seat_class : enum(a, b) "?" }
                   ask G "g" { seatClass : enum(a, c) "?" }
                   message M { x : string } }"#
            ),
            ErrorKind::EnumMismatch("SeatClass".to_string())
        );
    }

    #[test]
    fn a_parse_error_names_the_line() {
        let error = parse(
            "test.dialogue",
            "dialogue D {\n    tool \"t\"\n    phase A ->\n}",
        )
        .expect_err("a transition needs a target");
        assert_eq!(error.line, 4);
        assert!(error.to_string().starts_with("test.dialogue:4:"));
    }

    #[test]
    fn an_unterminated_string_names_its_line() {
        let error = parse("test.dialogue", "dialogue D {\n  tool \"oops\n}")
            .expect_err("the string never closes");
        assert_eq!(error.kind, ErrorKind::UnterminatedString);
        assert_eq!(error.line, 2);
    }
}
