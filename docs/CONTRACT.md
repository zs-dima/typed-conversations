# The contract language

`contract/booking.dialogue` describes the shape of a dialogue once. It is the prototype of the thing article #2
closes by arguing for: MCP has an interface definition language for *messages* (JSON Schema 2020-12, since
SEP-2106) and none at all for *dialogues*.

Run `make grammar` to print the grammar the compiler ships. A test holds this document to it byte for byte,
because for a while the two had quietly come apart (`crates/dialogue-codegen/tests/grammar.rs`, and
`docs/DEVIATIONS.md` for what drifted).

That grammar is a hand-written description of `parse.rs` rather than something derived from it, so what the
test rules out is one document drifting from the other, not either drifting from the parser. The parser is
knowingly the more permissive of the two in small ways — the separator between fields, and between enum
values, is optional — and the contract below is written in the language as described, not as tolerated.

## Grammar

```ebnf
dialogue    = 'dialogue' Ident '{' { item } '}' ;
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
```

Comments run from `//` to end of line.

## Derived, never declared

Four things the contract does not say, because saying them twice is how they get out of step:

- **The opening phase** is the first one declared.
- **The terminal phase** is the one that `yields`.
- **A phase is sealable**, meaning it is carried in a `requestState`, exactly when it asks something. So the
  opening phase never is (nothing has called it yet) and the terminal one never is (it returns a result
  instead). That set is the set `Resumed` carries, and the set `Session::seal` accepts.
- **A transition with one target returns that phase**; the return type *is* where you land, and no sum type is
  generated. Only a transition with several targets produces one.

## Invariants the compiler enforces

- Every phase named as a transition target is declared, and every form and message a phase references exists.
- Exactly one terminal phase.
- No phase both transitions and yields, and none does neither.
- No phase both asks something and yields: a phase that asks is sealed into a `requestState`, and the terminal
  one returns a result instead, so a phase that did both would put the ending into `Resumed`.
- The opening phase asks nothing, and it is the only phase that may: every other transition consumes the
  answers to the form its phase presented, so a phase that is neither terminal nor asking would be emitted a
  second opening `call`, taking the tool arguments again in the middle of a dialogue.
- Every phase is reachable from the opening one.
- A branch has at least one arm, and an `enum` at least one value.
- No form or message declares the same field twice.
- Only an `ask` field may be an `enum`. A message crosses the wire through `serde` on one side and a Dart cast
  on the other, and neither can produce a generated enum; only a form field reaches a parser that can.
- Two enum fields that generate the same type agree about its values, which is what makes it safe to name the
  generated enum after the field alone (`cabin` becomes `Cabin`, not `PartyCabin`). Keyed on the generated
  name: `seat_class` and `seatClass` are two fields and one `SeatClass`.
- Every name that becomes a top-level item — a phase, a message, a branch outcome and its decision enum, a
  form and its answers type, an inline enum, and the dialogue's own Dart hierarchy — is unique across all of
  them, because they are emitted side by side into one module.
- No name is a keyword in Rust or in Dart, or one of the items the emitters write for every contract: the
  types (`Session`, `Phase`, `Sealable`, `Resumed`, `AskForm`, `RequestState`) and the constants beside them
  (`tool`, `tag`, `tool_input_schema`, `tool_output_schema`, `wire`).
- **Derived** names are unique too, not only declared ones. `snake_case` is not injective — it inserts `_`
  before an upper-case letter and passes an existing one through — so `AwaitingTrip` and `Awaiting_trip` are
  two legal phase names and one tag. Two phases sharing a tag are two identical arms in `resume`; two forms
  sharing a key are one `inputRequests` entry and one schema file where two were meant, the second write
  silently replacing the first.
- The values inside an `enum` are held to the same list as every other name, and to the same uniqueness, after
  the case conversion rather than before it: `economy` and `Economy` are one Rust variant, `seat_class` and
  `seatClass` one Dart constant.
- An integer range accepts at least one value.

A violation is a parse-time error naming the line the declaration is on, not a panic. Everything on that list
is there because it would otherwise be a compiler error inside `OUT_DIR`, pointing at generated code instead of
at the contract. The contract compiler is a compiler and should behave like one.

## Bounded integers

`int(1..9)` is the one piece of type detail the language carries beyond the shape, and it earns its place twice:
it becomes `minimum` and `maximum` in the published schema, and a range check in the generated parser. The
schema tells a well-behaved client what to send; the parser decides what the server believes.

A *bare* `int` is bounded too, and the schema says so. It becomes a `u32` in Rust and is read through a `u32`
conversion in the generated parser, so a schema publishing the whole integer line would advertise a range the
server refuses — including, for the booking's `quote_cents`, negative money. The emitted `minimum`/`maximum`
fall back to `u32`'s, and `int(1..9)` narrows that rather than introducing it.

## The three outputs

| Output | Destination | Committed | Why |
|---|---|---|---|
| Rust typestate | `OUT_DIR`, via the build script of `crates/dialogue` | no | `cargo build` regenerates it, so a stale copy is impossible |
| Dart sealed classes | `app/lib/_core/generated/booking_dialogue.dart` | yes | a Dart checkout must build without a Rust toolchain |
| JSON Schema | `contract/generated/*.schema.json` | yes | this is what the server publishes in `tools/list` and `elicitation/create` — in two dialects, see below |

`make contract-check` fails if regeneration changes anything. That gate is what makes “one contract, three
languages” a fact and not a claim.

### Two dialects of JSON Schema, not one

The schemas are not interchangeable, and the emitter says so. `inputSchema` and `outputSchema` are full JSON
Schema 2020-12 (SEP-2106 lifted them there) so they carry `title` and `additionalProperties`. An elicitation's
`requestedSchema` is a **restricted subset**. Spec 2026-07-28, Elicitation, Requested Schema:

> "The `requestedSchema` parameter allows servers to define the structure of the expected response using a
> restricted subset of JSON Schema. To simplify client user experience, form mode elicitation schemas are
> limited to flat objects with primitive properties only."

The subset is drawn around what a client has to render, not around what a validator would accept, and the
spec's own examples show the top level as `type`, `properties` and `required`. So the restriction stops at the
object: `description`, `enum`, `minimum` and `maximum` are all legal inside a property, which is what makes
`int(1..9)` worth declaring.

What the spec does not do is enumerate the forbidden top-level keys, and the two SDKs fill that silence
differently in both directions. `rmcp` 3.1.1 models the subset as `type`, `title`, `properties`, `required`
and `description`. `mcp_dart` 2.4.0 allows `type`, `properties`, `required` and `$schema`, and throws on
anything else. Each permits a key the other does not; what both accept is `type`, `properties` and `required`,
and that intersection is what the elicitation dialect emits.

Emitting the full dialect produces a request one SDK forwards without comment and another refuses outright —
both behaviours are permitted, and only one of them told us. `emit::schema` carries the two dialects and a
test pins the difference.

## What each output guarantees

**Rust**: an illegal *transition* does not compile. Transitions consume `self`, so answering a round twice has
nothing left to consume; `result` exists only on the terminal phase; each phase accepts only its own answer type,
so answers for the wrong round are a type error and not a runtime one.

**Dart**: an *unhandled phase* does not compile. Sealed classes plus exhaustive switch expressions mean adding a
phase to the contract breaks every incomplete switch in the client. Dart has no linear types, so it cannot reject
an illegal transition; that limit is stated in [LIMITS.md](LIMITS.md), not glossed over.

**JSON Schema**: the schema the server publishes and the types the server runs on come from the same file.
Drift between the advertised interface and the implemented one is not prevented by review; it is impossible by
construction. That has to be true of what the keywords *mean* and not only of where they came from: a message
schema says `"additionalProperties": false`, so the message struct carries `deny_unknown_fields`, and a
bare `int` publishes the bounds its `u32` actually enforces. A schema keyword the parser does not honour is
the same drift arriving through the front door.

## Sealable phases

Only phases that can actually appear inside a `requestState` are generated into `Resumed`:

- not the initial phase: nothing precedes the first call, so there is no state to seal;
- not the terminal phase: a completed call returns a result and no `requestState`.

The set is derived from the graph, never listed by hand, so it cannot rot when a phase is added.

## Changing the contract

Phase names are the tags that travel inside `requestState`, so renaming or adding one invalidates every blob
issued by an older server and moves the committed `.stderr` files. Treat it as a breaking change: run
`make contract`, then `make ui-accept` and `make figures`, refresh the Rust golden with
`UPDATE_GOLDEN=1 cargo test -p dialogue-codegen --test golden`, and read every diff.

## What this is not

A finite phase graph with a back edge, not full session types. No multiparty dialogues, no branching by
participant, no delegation, no recursion beyond the graph. The comparison with `ferrite-session`, `rumpsteak`
and NEST is in the article; the honest boundary is in [LIMITS.md](LIMITS.md).
