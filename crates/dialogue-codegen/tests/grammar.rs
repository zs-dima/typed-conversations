//! The grammar in the prose is the grammar the compiler ships.
//!
//! `docs/CONTRACT.md` used to tell the reader that `make grammar` prints the
//! grammar from the parser itself, so the document could not drift from what is
//! actually accepted. That was a promise with nothing behind it, and it broke:
//! the contract language gained a message on `ask` and a range on `int`, both
//! recorded in `docs/DEVIATIONS.md`, and the printed grammar kept describing
//! the language as it had been. The document says something narrower now, and
//! this file is why.
//!
//! Two things are checked here. The EBNF block in the document is the one the
//! binary prints, byte for byte. And the constructs the shipped contract
//! actually uses appear in that EBNF, so a grammar that stops describing the
//! language fails even if somebody updates both copies of it in the same wrong
//! way.
//!
//! What that does *not* check is the constant against `parse.rs`. `GRAMMAR` is
//! a hand-written description, so the pair held together here is the document
//! and the constant; the parser is a third copy, and it is knowingly the more
//! permissive of them in small ways. Restoring the promise in full would mean
//! generating the EBNF from the parser, which is a different piece of work
//! from the one this file does. The narrower claim is the one
//! `docs/CONTRACT.md` now makes.

use dialogue_codegen::{GRAMMAR, parse};
use pretty_assertions::assert_eq;

const DOC: &str = include_str!("../../../docs/CONTRACT.md");
const CONTRACT: &str = include_str!("../../../contract/booking.dialogue");

/// The EBNF code block of the document.
fn documented_grammar() -> String {
    let block = DOC
        .split("```ebnf\n")
        .nth(1)
        .expect("docs/CONTRACT.md has an ebnf block");
    block
        .split("```")
        .next()
        .expect("the block is closed")
        .trim_end()
        .to_string()
}

/// The EBNF the binary prints, which is everything before the prose that
/// follows it.
fn printed_grammar() -> String {
    GRAMMAR
        .split("\nComments run from")
        .next()
        .expect("the grammar is followed by its notes")
        .trim_end()
        .to_string()
}

#[test]
fn the_document_quotes_the_grammar_the_binary_prints() {
    assert_eq!(
        documented_grammar(),
        printed_grammar(),
        "docs/CONTRACT.md and `make grammar` disagree; `GRAMMAR` is the \
         authority for the document, so fix the document -- and if what moved \
         was `parse.rs`, fix `GRAMMAR` first, because nothing here would notice"
    );
}

/// The constructs the shipped contract uses have to be spelled out in the
/// grammar. Both copies agreeing is not enough if they agree about a language
/// nobody writes.
#[test]
fn the_grammar_describes_what_the_shipped_contract_uses() {
    let contract = parse("contract/booking.dialogue", CONTRACT).expect("parses");
    let printed = printed_grammar();

    // An `ask` carries a message of its own, above the per-field prompts.
    assert!(
        contract.asks.iter().all(|ask| !ask.message.is_empty()),
        "the contract's forms carry messages"
    );
    assert!(
        printed.contains("'ask' Ident String"),
        "the grammar does not mention the message an `ask` carries:\n{printed}"
    );

    // `int(1..9)`: the one place the language talks about values.
    let bounded = contract
        .asks
        .iter()
        .flat_map(|ask| &ask.fields)
        .any(|field| {
            matches!(
                field.ty,
                dialogue_codegen::ast::FieldType::Integer {
                    min: Some(_),
                    max: Some(_)
                }
            )
        });
    assert!(bounded, "the contract uses a bounded integer");
    assert!(
        printed.contains("'..'"),
        "the grammar does not mention the range on an integer:\n{printed}"
    );
}
