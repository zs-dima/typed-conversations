//! The contract compiler: one dialogue file into three languages.
//!
//! MCP types its messages (`inputSchema` and `outputSchema` became full JSON
//! Schema 2020-12 in SEP-2106) and says nothing about the order they arrive in.
//! This crate is what a dialogue IDL would look like: a hand-written lexer, a
//! recursive-descent parser, three emitters that build strings.
//!
//! | Output | Written to | Committed |
//! |---|---|---|
//! | Rust typestate | `OUT_DIR`, by the build script of `crates/dialogue` | no |
//! | Dart sealed classes | `app/lib/_core/generated/` | yes |
//! | JSON Schema, in two dialects | `contract/generated/` | yes |
//!
//! The Rust is not committed because `cargo build` regenerates it, so a stale
//! copy cannot exist. See `docs/CONTRACT.md` for the rest.
//!
//! The emitters build strings: no `quote!`, no `syn`, no template engine. The
//! generated Rust and Dart are quoted in an article, so their comments and
//! line breaks are part of the deliverable.

pub mod ast;
pub mod emit;
pub mod parse;

pub use ast::Contract;
pub use parse::{ErrorKind, ParseError, parse};

/// The grammar this compiler documents, in EBNF.
///
/// `make grammar` prints this, and `tests/grammar.rs` holds `docs/CONTRACT.md`
/// to it, so the document and this constant cannot disagree.
///
/// Be exact about what that buys, because it is easy to over-read. This is a
/// hand-written description, not something derived from `parse.rs`, so the pair
/// it keeps honest is *document and constant* — not *constant and parser*. The
/// parser is deliberately more permissive than what is written here in a few
/// places (the separator between fields and between enum values is optional,
/// for one), and nothing mechanical would notice if it drifted further. What
/// the gate rules out is the failure that actually happened: a document updated
/// by hand while the printed grammar kept describing an older language.
pub const GRAMMAR: &str = r"dialogue    = 'dialogue' Ident '{' { item } '}' ;
item        = tool | opens | phase | ask | message ;

tool        = 'tool' String ;                    (* the MCP tool name *)
opens       = 'opens' Ident ;                    (* the message the opening call carries *)

phase       = 'phase' Ident [ 'asks' Ident ] ( edge | terminal ) ;
edge        = '->' ( Ident | Ident '{' arm { ( ',' | '|' ) arm } '}' ) ;
arm         = Ident ':' Ident ;                  (* variant : target phase *)
terminal    = 'yields' Ident ;

ask         = 'ask' Ident String '{' { field String } '}' ;   (* the Strings are prompts *)
message     = 'message' Ident '{' { field } '}' ;
field       = Ident ':' type ;
type        = 'string' | 'int' [ '(' Number '..' Number ')' ] | 'bool'
            | 'enum' '(' Ident { ',' Ident } ')' ;

Comments run from '//' to end of line.

Derived, never declared:
  * the opening phase is the first one declared;
  * the terminal phase is the one that yields;
  * a phase is sealable, meaning carried in a requestState, exactly when it
    asks something, so neither the opening nor the terminal phase ever is;
  * a transition with one target returns that phase; one with several returns
    a generated sum type named by the edge.
";
