# Engineering scope: `typed-conversations`

The authoritative scope for this repository. The standing rule (*do not add a crate, dependency, or
code-generation output that `docs/SCOPE.md` does not name*) depends on this document existing and being current.
Departures are recorded in [DEVIATIONS.md](DEVIATIONS.md).

Editorial material (positioning, title candidates, the article outline) lives in `docs/editorial/`, which is
gitignored: the published repository carries the contract, the code, and the compiler errors.

---

## 1. Prior art and upstream facts

Read on 2026-07-31, against the sources named in each row. Where a claim was re-checked later and moved, the
entry says when and what changed: the article rests on these, so their drift is part of the record.

### 1.1 The territory

The 2026-07-28 revision shipped three days before this scope was written, with MRTR as its headline feature.
Post-release write-ups exist in quantity, and all of them are about *using* MRTR and about migration.

A targeted search for “session types × agent dialogues” returns nothing. The nearest neighbours:

| Finding | What it is | Why it is not the same thing |
|---|---|---|
| `mcpkit` (Rust SDK, praxiomlabs) | *“Typestate builders for compile-time validation of server configuration”* | typestate applied to **server configuration**; targets spec 2025-11-25 |
| **NEST (Network Enforced Session Types)**, arXiv 2604.21795, ECOOP 2026 | session types compiled to data-plane monitors in P4 | **runtime** verification, in the network: the opposite point on the “when is it caught” axis |
| arXiv 2604.02369, *Beyond Message Passing: A Semantic View of Agent Communication Protocols* | semantics of agent protocols | no types, no implementation |
| `ferrite-session` 0.3.0 · `rumpsteak` (PPoPP’22, GitHub only) | research crates for session types in Rust | not actively developed; assessed from documentation only, and the article says so |
| *The LLMbda Calculus*, arXiv 2602.20064**v1** (Garby, Gordon, Sands) | a calculus for LLM agents: conversations, code generation, information-flow control, proofs in Lean | names the connection and defers it; no phase graph, no implementation of session types |

**Checked again on 2026-08-07, and two rows above were corrected.** `mcpkit`'s README says
*“Typestate builders for compile-time validation of server configuration”*; what this table carried was a
paraphrase in quotation marks, and the article now quotes the line. `ferrite-session`'s latest release is
**0.3.0, published 2022-02-23** — not 0.1.0 — which makes “not actively developed” a four-year-old
release rather than a version number, and the article cites the year.

**The absence claim does not hold any more, and its replacement is stronger.** *The LLMbda Calculus*
closes its related work (§VII.G, *Session types*) with, verbatim:

> “Session types [48], [49] are type systems for structured communication protocols. There may be a
> connection between our conversations—alternating sequences of prompts and responses—and session types.
> Exploring session types as a foundation for typing LLM interactions is left as future work.”

References [48] and [49] are Honda 1993 and Honda/Vasconcelos/Kubo ESOP’98 — the second is already in the
article's reading list. **The citation must pin v1.** v1 is 23 February 2026; the v2 revision of 10 July
2026 restructured the paper for ACM format and removed the subsection outright: the string “session” does
not occur anywhere in v2, so a reader following the bare arXiv ID lands on a version where the sentence
does not exist. The article says so rather than leaving the trap for a checker to find.

So the claim moved from *nobody has said this* to *it was said once, deferred, and dropped in the next
revision* — which is not refutable by one link, and is the better sentence besides.

### 1.2 The bug class is measured, not imagined

arXiv 2606.05339 (2026-06-05), *A Taxonomy of Runtime Faults in Model Context Protocol Servers*, Owotogbe et al.
From the abstract, verbatim:

> “We manually analyzed **837** MCP-specific runtime fault threads from **473** actively maintained MCP server
> GitHub repositories… The taxonomy comprises **11 top-level categories and 27 subcategories (73 leaf fault
> types)**… Respondents reported experiencing an average of **20 of the 27** fault subcategories, and no
> category remained unobserved.”

Top-level categories: Base Protocol · Transport Layer · **Session Lifecycle** · **State and Configuration** ·
Tool · Resource · Prompt · Model Provider Integration · Data and Schema · Security · Timeout and Cancellation.
Category 3 decomposes into **Initialization, State Transition, Termination**; category 4 into Configuration
Handling, **Session State**, Resource State.

One of the subcategories is literally called *State Transition*. That is the class of fault this repository makes
unrepresentable. Done: the full text was read at `arxiv.org/html/2606.05339v1` and the article quotes §5.3's
definition of *State Transition* (*“affect the correct progression of an active MCP session after
initialization”*, under Session Lifecycle) and one reported *Session State* case from §5.4 (under State and
Configuration). Two notes for anyone re-checking: the submission date is **3 June 2026**, not the 5th; and the
Session State sentence is the paper describing one analysed discussion, so the article frames it as a reported
case rather than as the subcategory's definition.

### 1.3 The MRTR vocabulary

Source: <https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/mrtr>.

- `InputRequiredResult`: a result with `resultType: "input_required"`; fields `inputRequests?`, `requestState?`
- `InputRequests`: a map with server-assigned keys, values are `ElicitRequest` / `CreateMessageRequest` /
  `ListRootsRequest`
- `InputResponses`: a map with the same keys; for elicitation the value carries
  `action: "accept" | "decline" | "cancel"` and `content`
- MRTR is permitted **only** on `tools/call`, `prompts/get`, `resources/read`
- `resultType` is required on **every** result. The revision defines `"complete"` and `"input_required"`; the
  field is an open string, not a closed sum, so a client matches the names it knows and refuses the rest
  (see §1.6, and `mcp_dart`'s side of it in `app/lib/dialogue/data/dialogue_driver.dart`)
- The JSON-RPC `id` of the initial call and of the retry **MUST** differ
- The retry carries the **original request parameters again**, plus `inputResponses` and the echoed
  `requestState`, which is why binding the seal to a digest of the arguments works: the digest is stable
  across rounds

Normative points this repository builds on. Each row names the document it is quoted from, because two are in
play and they are not interchangeable: **SEP-2322** is the proposal, the **2026-07-28 specification** is what
shipped, and a rule that reads the same in both still has to be cited from one of them.

Checked again on 2026-08-06, against the shipped MRTR page: rows S3, S4, S5, S7, S8 and Client req. 2 all appear
**verbatim in the specification**, under *Server Requirements (Basic Workflow)* and *Client Requirements (Basic
Workflow)*, numbered as this table numbers them. The article therefore cites them as the spec, which is the
stronger and the correct attribution; this table keeps the SEP column because that is where they were read
first, and because the rows carry SEP-only wording in two places — the *“days or months, or maybe even never”*
rationale, and the fuller text of S5's TTL clause. Two details the shorter quotes here elide, and the article
does not: S4's integrity MUST is conditional on the state influencing authorization, resource access or
business logic, with an explicit *“MAY be omitted”* escape; and S3's format list continues *“(e.g.
base64-encoded JSON, encrypted JWT, serialized binary)”*.

| # | Source | Quote | Consequence here |
|---|---|---|---|
| S3 | SEP-2322, Server Requirements | *“an opaque string meaningful only to the server. Servers are free to encode the state in any format”* | the hole is deliberate; we fill it instead of arguing with the standard |
| S4 | SEP-2322, Server Requirements | *“servers MUST treat `requestState` as an attacker-controlled input… MUST protect its integrity”* | exactly one runtime check in the system, and it is cryptographic |
| S5 | SEP-2322, Server Requirements | principal · TTL · *“the method name and a digest of its salient parameters”* | the exact composition of the associated-data binding |
| S7 | SEP-2322, Server Requirements | *“MUST NOT send an `inputRequests` that the client has not declared support for”* | typed with a capability witness |
| S8 | SEP-2322, Server Requirements | *“MUST NOT assume that clients will fulfill the `inputRequests` or retry”* | an abandoned dialogue is a dropped value |
| Error handling | Spec 2026-07-28, MRTR | *“the server SHOULD respond with a new `InputRequiredResult` requesting the missing information again, rather than returning an error”* | falls out of ownership: a failed parse never consumed the session |
| Client req. 2 | SEP-2322, Client Requirements | *“Clients MUST NOT inspect, parse, modify, or make any assumptions about the `requestState` contents”* | `extension type const RequestState(String)` in Dart |
| Requested schema | Spec 2026-07-28, Elicitation | *“a restricted subset of JSON Schema… form mode elicitation schemas are limited to flat objects with primitive properties only”* | two dialects in `emit::schema`; the elicitation one is `type`, `properties`, `required`, the top level the spec's examples show |
| Response actions | Spec 2026-07-28, Elicitation | *“**Decline**… User explicitly declined the request”* against *“**Cancel**… User dismissed without making an explicit choice”* | the line `AnswerError::should_reask` draws: a decline is missing information and is asked again, a dismissal is not |

The elicitation rows are where the spec is thinnest and the reading is ours. It describes the subset by what
it permits and never enumerates the forbidden top-level keys, so `rmcp` models `title` and `description` inside
it while `mcp_dart` refuses `title` outright; the emitter takes the intersection. And its guidance for a
cancellation — *“Handle dismissal (e.g., prompt again later)”* — is explicitly non-normative and assumes a
*later* that a server keeping no session does not have. Both readings are argued where they are implemented
(`docs/DEVIATIONS.md`, `crates/dialogue/src/wire.rs`) rather than presented as what the spec settled.

### 1.4 The spec pushes dialogue identity into the blob

Changelog, Minor change 11, verbatim:

> “Remove the `notifications/elicitation/complete` notification and the `elicitationId` field **of URL mode
> elicitation requests, both introduced in `2025-11-25`**… **Servers needing to correlate an elicitation across
> retries encode their own identifier in `requestState`.**”

Dialogue correlation was moved out of the protocol and into an opaque blob by a decision of this revision. The
scope is worth carrying: `elicitationId` was a URL-mode field one revision old, not a general handle, so the
claim is that the revision left correlation to the server — not that it removed a long-standing mechanism.

### 1.5 MCP has no IDL for dialogue

SEP-2106 lifted `inputSchema`/`outputSchema` to full JSON Schema 2020-12 and allowed `structuredContent` to be
any JSON value. Messages are typed harder than ever; the order of phases is expressed nowhere. Hence three
generated outputs, one of them the schema MCP itself publishes.

**The missing axis has a name in the survey literature (checked 2026-08-07).** arXiv 2606.19135, *A
Technical Taxonomy of LLM Agent Communication Protocols* (Sander et al., 17 June 2026), classifies nine
protocols along five dimensions, one of which is **interaction state**. Its §5.4.3 says, verbatim:

> “In contrast, the core MCP protocol and agents.json define no explicit mechanism for session
> statefulness and are therefore stateless by design.”

Two things to keep straight when citing it. Its *schema flexibility* dimension is explicitly about
payloads — *“it refers in particular to the structure of the exchanged content”* — so it is not a second
name for what this repository does. And the paper **does not claim an IDL gap**: “interface definition”,
“specification language” and “IDL” do not occur in it, and the only gap it names is privacy, compliance
and policy enforcement. The taxonomy is evidence that the dimension is *named*; that nothing lets a
server *declare* where it stands on it is the article's own observation and is worded as one.

**And the revision shipped a slot such a declaration could ride in (checked 2026-08-07).** Changelog,
Minor change 1, verbatim:

> “Add `extensions` field to `ClientCapabilities` and `ServerCapabilities` to support optional extensions
> beyond the core protocol.”

The framework behind it is **SEP-2133** (status Final): an extension is identified as
`{vendor-prefix}/{extension-name}` following the `_meta` key rules, a server advertises its own under
`capabilities.extensions` in the `server/discover` response, and a client in the per-request
`_meta["io.modelcontextprotocol/clientCapabilities"]` — there being no `initialize` left to carry either.
`schema.ts` for 2026-07-28 declares `extensions?: { [key: string]: JSONObject }` on both capability types.
The first official passenger is this revision's own tasks, moved out of the core into
`io.modelcontextprotocol/tasks` (SEP-2663, Major change 6).

Three caveats the article states rather than glosses, because the section would otherwise overclaim. The
extensions overview lives at `/extensions/overview`, in the documentation and **outside** the versioned
specification tree (`/specification/2026-07-28/basic/extensions` is a 404), so it is not normative spec
text for this revision. SEP-2133's own *Not Specified* section opens: *“**Schema**: we do not specify a
mechanism for extensions to advertise how they modify the schema.”* And nothing attaches an extension to
`tools/list`: the advertisement point is `server/discover` and the per-request `_meta`. So what shipped is
a way to *name* an extension and negotiate it, not a way to publish a phase graph — which is exactly how
the article's north star now reads.

One editorial note, recorded so the discipline stays honest: the article's sentence that MCP servers are
increasingly written by agents is framing, not a verified fact from this record. It is kept qualitative
(no number, no citation dressed as one), and the receipt beside it is the official example this article
already dissects.

### 1.6 rmcp 3.1.1 (read from source at tag `rmcp-v3.1.1`)

Published 2026-08-05; 3.1.0 was 07-31, 3.0.1 was 07-29, 3.0.0 was 2026-07-28. **Pinned `=3.1.1`** (bumped from
`=3.0.1` on 2026-08-07; the whole workspace, `cargo test`, `make ui` and clippy are unchanged by it).

Four of the changes touch MRTR or the wire this repository sits on, read from the source rather than the
changelog line:

- *“expose MRTR state to tool handlers”* (#1104). `ToolCallContext` now carries `input_responses` and
  `request_state`, with `handler::server::tool::{InputResponses, RequestState}` as `FromContextPart`
  extractors, and `CallToolResponse` gained an `IntoCallToolResult` impl. **This retires the old reason for
  the hand-written `call_tool`**: the macro is no longer blind to the two fields MRTR is made of. The reason
  that survives is `BookingServer::tool` — the published `inputSchema`/`outputSchema` are the contract's
  strings, and the macro derives them from a Rust type. Article and module docs say so now.
- *“disambiguate input-required results”* (#1103) and *“decode metadata-bearing input-required results”*
  (#1097). `InputRequiredResult` now refuses to deserialize with neither `inputRequests` nor `requestState`,
  and `CallToolResult` refuses a `resultType` other than `complete`, so the two arms of the untagged
  `ServerResult` stop shadowing each other. This server always sends both fields, so nothing here changes.
- *“honor supported_protocol_versions when negotiating initialize”* (#1093) plus strict stateless metadata
  validation (#1091) and SEP-2260 stream enforcement (#1055). `supported_protocol_versions` is now consulted
  during negotiation and advertised by `discover`; `BookingServer` does not override it, and
  `a_call_without_a_protocol_version_cannot_receive_an_mrtr_result` still pins the failure it cares about.

Untouched between 3.0.1 and 3.1.1: `model/mrtr.rs` apart from that one deserializer guard, `RequestStateCodec`,
`ElicitationSchema`, `transport/common/mcp_headers.rs` (so the `Mcp-Name` whitespace nit in
`tool/conformance/expected-failures.yaml` is still there, not a stale baseline entry), and
`examples/servers/src/mrtr.rs`.

```rust
pub type InputRequests  = BTreeMap<String, InputRequest>;      // untagged enum, 3 variants
pub type InputResponses = BTreeMap<String, serde_json::Value>; // untyped JSON
pub const DEFAULT_MRTR_MAX_ROUNDS: usize = 10;

#[non_exhaustive]
pub enum CallToolResponse { Complete(CallToolResult), InputRequired(InputRequiredResult), Task(CreateTaskResult) }

#[non_exhaustive]
pub struct InputRequiredResult {
    pub result_type: ResultType,
    pub input_requests: Option<InputRequests>,
    pub request_state: Option<String>,
    pub meta: Option<MetaObject>,
}
```

Two facts worth stating in the article:

1. `ResultType` is an **open** newtype over a string. The SDK's own test `preserves_unknown_extension_values`
   asserts `"streaming"` survives a round trip; even the SDK does not close the sum.
2. `InputResponses` is untyped JSON. That is the boundary where parse-don't-validate applies.

`RequestStateCodec` (feature `request-state`) is used as shipped; no cryptography is written here:

```rust
RequestStateCodec::new(key)
    .seal_json_with(&value, &SealOptions::new().associated_data(ad).ttl(dur)) -> String
    .open_json_with::<T>(&sealed, ad)                                        -> Result<T, RequestStateError>
```

Format `rs1.<base64url(be_i64_expiry ‖ payload)>.<base64url(hmac_sha256_tag)>`; domain separator
`b"rmcp/mrtr/request-state/v1"`; length-prefixed associated data; constant-time tag comparison; expiry checked
**after** the tag. Associated data is fail-closed.

Client side: `RunningService::call_tool` drives the rounds through the local `ClientHandler`;
`call_tool_once` returns the intermediate result so the caller can drive them, which is what the reattach scene
uses.

The official example `examples/servers/src/mrtr.rs` keeps the phase as `"awaiting": "city"` inside the blob,
opens it, discards it, and never checks `action`. It is an example and not production code, and the article
says so; but it is the shape people copy.

**Read line by line on 2026-08-07, because the article's hook stands on it.** Three details the article
now carries, all of them sharper than the sentence above. The opened state is bound to `_state` and never
compared with anything, so the phase the blob carries is written, transported, and consulted nowhere —
the example's own runtime check does not happen. The answer is read as
`v["content"]["city"].as_str()` with no look at `action`, so a decline carrying leftover `content` is
taken as the answer; the elicitation page's own wording is that on a decline *“The `content` field is
typically omitted”* — typically, not MUST NOT, so such a response is well-formed. And a clean decline
falls through `.unwrap_or("your area")`, so the server answers a question nobody answered. The normative
sentence behind the report is from the shipped spec (2026-07-28, Elicitation): *“Servers **SHOULD NOT**
assume that elicitation requests will always succeed, and **MUST** handle cases where the user declines
or cancels the elicitation, or where the client fails to process the request.”*

The file has one commit in its history (PR #929, 2026-07-10) and is byte-identical on `main` and at every
tag from `rmcp-v3.0.0` through `rmcp-v3.1.1`, so this is current behaviour and not a fixed-since-then
artefact. Nothing upstream covered it (searched `mrtr`, `elicitation action`, `decline`,
`ElicitationAction`, `awaiting city`), so it was **reported: [rust-sdk#1147](https://github.com/modelcontextprotocol/rust-sdk/issues/1147),
filed 2026-08-07 from `docs/editorial/issue-rmcp-mrtr-example.md`, open at the time of writing.** The
article links it in its opening section, which is the standard part 1 set with its five discrepancies:
criticism of a shipped artefact goes upstream before it goes in a post.

One thing to re-read if that issue is fixed before publication: the article says the file is unchanged
since its first commit, and a merged fix ends that sentence.

The pin caught up with that line on 2026-08-07: `=3.1.1`, and the article's “written against” line with it
(§ 1.6 records what the three releases changed and what they did not).

### 1.7 Dart

| Package | Verdict |
|---|---|
| **`mcp_dart` 2.4.0** (leehack, 2026-07-31) | used by the Flutter client. Claims the complete core wire surface of the locked 2026-07-28 spec, passes the official `alpha.10` suites, `doc/mcp-2026-07-28.md` lists *“Multi-result tool/resource/prompt flows such as `input_required`”* and *“Stateless result metadata such as `resultType`”*; the client can drive the MRTR retries itself (up to 16), and this app does not let it: manual rounds go through caller-supplied `requestState`/`inputResponses`, because holding that state between rounds is the handoff |
| `dart_mcp` (official, Dart team) | unusable here: 0.5.2, protocol versions up to 2025-11-05, Streamable HTTP *“Unsupported at this time”* |

Dart has no linear types, so a `Session` can be used twice. What Dart does give is exhaustiveness over sealed
classes, and switch **expressions** rather than statements (statement exhaustiveness breaks on extension types,
`dart-lang/sdk#54444`).

### 1.8 Modern practice this repository is expected to use

| Tool | Stable since | Why |
|---|---|---|
| `#[diagnostic::on_unimplemented]` | Rust 1.78 | the compiler error is authored, and quotes the spec |
| `#[diagnostic::do_not_recommend]` | Rust 1.85 | keeps blanket-impl noise out of the committed `.stderr` |
| `PhantomData<fn() -> P>` | — | the marker must not inherit auto traits, drop-check or variance from `P` |
| sealed trait | — | no foreign phase from outside the crate |
| `trybuild` with committed `.stderr` | — | “this must not compile” as a CI gate, and as the article's figures |
| `@modelcontextprotocol/conformance` `0.2.0-alpha.10` | — | the official suite, MRTR scenarios included |

### 1.9 Article #1 needs no correction

The revision did remove sessions (SEP-2567, SEP-2575); article #1 is about precisely that, and its facts hold.
One delta: #1 pins `rmcp =3.0.0`, and the line has moved to 3.1.1 since. If #1 is unpublished, bump the pin.

---

## 2. Design

### 2.1 One phase per round

Only a non-terminal phase is ever sealed into `requestState`. With a single `AwaitingAnswers` phase, `Resumed`
would be a one-variant enum, the exhaustive-match argument would evaporate, and “answers for the wrong round”
would stay a runtime check. So the dialogue has one phase per round, which is also the truthful model of a
three-round booking dialogue:

```text
Idle ──call──▶ AwaitingTrip ──respond──▶ AwaitingParty ──respond──▶ AwaitingConfirmation ──respond──┬──▶ Done
                    ▲                                                                                │
                    └──────────────────────────── amend (confirm = false) ───────────────────────────┘
```

What this buys:

- **Typed answers per phase.** `Session<AwaitingTrip>::respond` takes `TripAnswers`; handing it `PartyAnswers` is
  E0308. In article #1 the same bug was a runtime error, `ScenarioError::AnswerMismatch`.
- **Three real variants in `Resumed`**, so the exhaustive match at the boundary is genuine and E0004 is real.
- **Deterministic transitions need no enum**: `respond` on `AwaitingTrip` returns `Session<AwaitingParty>`, so
  the return type *is* the next phase. Only the branching transition returns a sum.
- **A back edge**, so the graph is not a straight line and the code generator handles a real branch.

### 2.2 The contract

`contract/booking.dialogue`. The parser is hand-written, no dependencies.

The grammar this section used to carry is not reproduced here, and deliberately: it was the shape the language
was planned in, the language then gained `opens`, `yields`, braced `Variant: Target` arms and a range on `int`,
and a second copy is how the two came apart the first time (`DEVIATIONS.md`, *"`make grammar` had drifted"*).
The grammar lives in `docs/CONTRACT.md`, where `crates/dialogue-codegen/tests/grammar.rs` holds it byte-for-byte
to what `make grammar` prints. What that pins is the document against the shipped `GRAMMAR` constant, not either
against `parse.rs`; the constant is hand-written, and `DEVIATIONS.md` records how far the promise actually goes.

The rounds and the `{quote}` substitution are the booking dialogue of article #1, so a reader of #1 recognises
the material immediately.

Boundary, stated in `docs/LIMITS.md` and in the article: a finite phase graph with a back edge, not full session
types. No multiparty, no branching by participant, no delegation.

### 2.3 One input, three outputs

| Output | Destination | Committed | Gate |
|---|---|---|---|
| Rust typestate | `OUT_DIR` via `build.rs` of `dialogue` | no | compilation |
| Dart sealed classes | `app/lib/_core/generated/booking_dialogue.dart` | yes | `make contract-check` |
| JSON Schema, in two dialects | `contract/generated/*.schema.json` | yes | same; the server compiles in the same strings, and `every_form_survives_the_round_trip_the_server_puts_it_through` covers the lossy parse between the string and the wire |

Emission is line-by-line `String` building: no `quote!`, no `syn`, no template engine. The committed Dart and
schema outputs are their own golden files, gated by `contract-check`; the Rust output is pinned by
`crates/dialogue-codegen/testdata/booking.rs`, refreshed only with `UPDATE_GOLDEN=1`.

**Measured on 2026-08-07, because the article quotes both numbers and every number here has to be
re-checkable.** The 56-line contract emits **905 lines**: 552 of Rust (the `OUT_DIR` file, byte-for-byte the
golden), 283 of Dart, and 70 across the five schemas. `wc -l` on those paths is the whole method.

The cost of a fourth asking phase was measured rather than estimated, by adding one to the contract,
regenerating, and reverting: **6 lines of contract** (a new `phase` line, a retargeted one, and a
three-line `ask`) produce **+54 lines of Rust, +42 of Dart, one new schema file**, and exactly one compiler
error — `cannot find function \`on_seats\` in module \`crate::logic\`` — which is the single thing a human
writes. **Three of the eight** `.stderr` files then mismatch (`respond_after_done`, `resume_without_match`,
`seal_a_finished_dialogue`), because those three diagnostics enumerate phases; the other five do not name
one and are untouched. So the reviewable fan-out is six generated diffs (Dart, the new schema, the Rust
golden, three `.stderr`) plus one hand-written function. Anyone re-checking should revert with
`git checkout` and confirm `make contract-check` is green afterwards, which is how the measurement was
unwound here.

### 2.4 Generated versus hand-written

**Generated:** the entire phase algebra. Phase markers, the `Phase` sealed trait and its `TAG` constants,
`Session<P>`, the answer structs, the branch sums, the `Envelope`, `Resumed`, the transition methods, the ask
builders, the schemas.

**Hand-written:** pure state functions in `crates/dialogue/src/logic.rs` that know nothing about phases:
`on_trip`, `on_party`, `on_confirm`, `finish`. Generated transitions delegate to them.

A human can write a state update; a human cannot write a transition. The contract holds the monopoly on the
phase graph.

### 2.5 Typestate

```rust
mod sealed { pub trait Sealed {} }

#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a phase of the Booking dialogue",
    note = "the phases are Idle, AwaitingTrip, AwaitingParty, AwaitingConfirmation and Done; \
            they are generated from contract/booking.dialogue"
)]
pub trait Phase: sealed::Sealed { const TAG: &'static str; }

pub struct Session<P: Phase> {
    state: DialogState,
    // `fn() -> P`, not `P`: the marker must not carry P's auto traits, drop-check or variance.
    phase: PhantomData<fn() -> P>,
}

impl Session<Idle>                 { pub fn call(self, args: BookTrip) -> Session<AwaitingTrip>; }
impl Session<AwaitingTrip>         { pub fn respond(self, a: TripAnswers) -> Session<AwaitingParty>; }
impl Session<AwaitingParty>        { pub fn respond(self, a: PartyAnswers) -> Session<AwaitingConfirmation>; }
impl Session<AwaitingConfirmation> { pub fn respond(self, a: ConfirmAnswers) -> Confirmed; }
impl Session<Done>                 { pub fn result(self) -> Booking; }   // defined once in the crate

pub enum Confirmed { Booked(Session<Done>), Amend(Session<AwaitingTrip>) }
```

### 2.6 The serialization boundary

```rust
#[derive(Serialize, Deserialize)]
struct Envelope { phase: String, state: DialogState }

/// principal ‖ "tools/call" ‖ tool name ‖ sha256(canonical arguments), per MRTR Server Requirement 5.
pub struct Binding(Vec<u8>);

impl<P: Phase> Session<P> {
    pub fn seal(&self, codec: &RequestStateCodec, ad: &Binding, ttl: Duration)
        -> Result<RequestState, SealError>;
}

/// The one place in the entire system where a tag becomes a type.
pub fn resume(rs: &RequestState, codec: &RequestStateCodec, ad: &Binding) -> Result<Resumed, ResumeError>;

pub enum Resumed {
    AwaitingTrip(Session<AwaitingTrip>),
    AwaitingParty(Session<AwaitingParty>),
    AwaitingConfirmation(Session<AwaitingConfirmation>),
}
```

- `Resumed` carries only sealable phases. `Idle` precedes any state; `Done` returns no `requestState`. The set is
  derived from the contract, so it cannot rot.
- `Session::<Idle>::new()` is not a second tag-to-type site: it is built from the *absence* of state.
- `ResumeError` is `#[from] RequestStateError` plus `UnknownPhase { tag }` and `NotResumable { tag }`.
- TTL is a server flag. SEP-2322 says an answer may take *“days or months”*; S5 wants a short expiry. The tension
  is stated, not hidden.
- The seal key comes from `TC_STATE_KEY`, identical on every instance, which is why reattach works across them.

### 2.7 The server

`rmcp =3.1.1`, hand-written `ServerHandler::call_tool` (3.1.1 gave the `#[tool]` macro extractors for
`request_state` and `input_responses`, but the tool's schemas come from the contract, not from a derived Rust
type). `NeverSessionManager`, `legacy_session_mode(false)`, `json_response(true)`,
`protocol_version = V_2026_07_28`.

The handler resumes, matches `Resumed`, transitions, seals, and replies. Two properties it must keep:

- A failed `Answers::parse` does not consume the session, so re-asking the same phase (the spec's prescribed
  recovery) is legal.
- `Answers::parse` is the only reader of untyped JSON, and checks `action == "accept"` first.

Capability gating (S7) is typed: a `Capability<Elicitation>` witness, which the `ask` helper requires. It is not
produced by the binding — the two answer different questions, and `DEVIATIONS.md` records why they were split.

### 2.8 The clients

- `crates/client`: normal run via `RunningService::call_tool`; the reattach scene via `call_tool_once`, as two
  halves of one binary meeting in a file (`scene reattach --role first|second --state <path>`).
- `app`: the Flutter app around the generated sealed classes. `mcp_dart` as transport *only* — the
  SDK can drive the MRTR retries and the app deliberately does not let it, because holding the `requestState`
  between rounds is what the handoff is — the generated forms as the screens, and a manual round driver for
  save/restore. The package tests and their exhaustive switches stay.

Cross-language truth: Rust rejects an illegal *transition* at compile time; Dart rejects only an *unhandled
phase*. That is content, not a defect.

### 2.9 Reattach

`make scene-reattach` starts two server instances sharing one seal key. Process A drives the dialogue to the
middle, writes `requestState` to disk and exits; process B finishes it against the other instance. The scene
asserts the booking reference and asserts the second instance never saw the first round.

Between devices the blob travels by **QR code**, not through a server: a relay would reintroduce server state
and undercut the thesis. QR byte mode holds at most 2953 bytes, which ties directly to article #1's size
measurements: the lean state fits, a verbose one does not (the reattach scene prints the carried count against
that limit). Packages, pinned exactly: `qr_flutter` renders the handoff, `mobile_scanner` reads it by camera on
a device, and on desktop the second window reads it off the screen (a Win32 capture plus `zxing2`), which is
what lets `make video` record the whole scene with no hands in it.

### 2.10 The gallery

`trybuild`, committed `.stderr`, its own CI job on a pinned toolchain with `RUSTFLAGS: ""`.

| File | Error | What it proves | Phase |
|---|---|---|---|
| `double_respond.rs` | E0382 use of moved value | answering the same round twice is unspeakable | 1 |
| `result_before_done.rs` | E0599 | asking for the booking before the dialogue ends is unspeakable | 1 |
| `answers_for_the_wrong_round.rs` | E0308 mismatched types | article #1's `AnswerMismatch`, moved from runtime to compile time | 1 |
| `resume_without_match.rs` | E0004 non-exhaustive patterns | a phase from the wire must be handled in full | 1 |
| `respond_after_done.rs` | E0599 | messaging a closed dialogue is unspeakable | 1 |
| `seal_a_finished_dialogue.rs` | E0277 + authored message | a finished dialogue cannot be offered back as a continuation | 1 |
| `clone_a_session.rs` | E0599 | the mechanism itself: a duplicated session would defeat all of the above | 1 |
| `elicit_without_capability.rs` | E0277 + authored message | Server Requirement 7 in the type system | 4 |

The last one waits for phase 4 because the capability witness is produced where the call is served, and there is
no server before then.

---

## 3. Layout, manifests, tooling

### 3.1 Crates

| Crate | `description` |
|---|---|
| `dialogue-codegen` | The contract compiler: one dialogue file into Rust typestate, Dart sealed classes, and JSON Schema |
| `dialogue` | The booking dialogue whose phase is a type, generated from the contract |
| `server` | One MCP MRTR server that cannot answer out of phase |
| `client` | The dialogue driver: the normal run, and the one that resumes from disk |
| `illegal-dialogues` | Dialogues that must not compile |

### 3.2 Workspace

`members = ["crates/*"]`, `resolver = "3"`, `edition = "2024"`, `rust-version = "1.97"`,
`[workspace.lints.rust] unsafe_code = "forbid"`, `clippy::{all,pedantic} = "warn"` with
`must_use_candidate = "allow"`. Every dependency declared once in `[workspace.dependencies]` with a comment on
any non-obvious pin; every crate ends with `[lints] workspace = true`. No `rustfmt.toml`, no `clippy.toml`.
`Cargo.lock` and `pubspec.lock` committed.

Dependencies: `rmcp = "=3.1.1"` with features `server`, `client`, `elicitation`, `request-state`,
`transport-streamable-http-server`, `transport-streamable-http-client-reqwest` (dev); `serde`, `serde_json`,
`tokio`, `axum` (hosting rmcp's tower service, since rmcp ships no HTTP framework of its own), `sha2`, `clap`,
`tracing`, `tracing-subscriber`, `thiserror`, `anyhow`, `trybuild`, `pretty_assertions`, and dev-only `tower`,
`http`, `http-body-util` for the wire-level HTTP test. Flutter side, pinned exactly: `mcp_dart` (transport), `qr_flutter`
(renders the handoff), `mobile_scanner` (camera scan), `zxing2` + `image`
(decode), `win32` + `ffi` (screen capture), `window_manager` (scene layout),
`control` (controllers), `meta` (unpinned, since the SDK constrains it, for `@immutable` on the value classes).
Dev-only: `test`, capped at `^1.31.0` by the `test_api` that `flutter_test` pins, and `lints_tool`, the shared
ruleset vendored from `auth-app` into `app/packages/lints_tool` with the deltas `docs/DEVIATIONS.md`
records. DCM reads that package's `dart_code_metrics:` block; `make flutter-dcm` is the gate.

### 3.3 Make targets

`rust.mk` (`build run run-http watch clean fmt fmt-check lint deny check doc doc-open pre-commit`),
`test.mk` (`test test-verbose ui ui-accept`), `contract.mk` (`contract contract-check grammar`),
`scene.mk` (`demo scene-reattach figures conformance video`),
`dart.mk` (`flutter-get flutter-format flutter-format-check flutter-analyze flutter-dcm flutter-test flutter-build`),
`pub.mk`, `setup.mk`. Scenes are subcommands of the `client` binary, never shell scripts.

### 3.4 CI

`fmt` · `clippy -D warnings` · `test` (matrix stable + 1.97, excluding `illegal-dialogues`) · `doc` · `deny` ·
`ui` (pinned toolchain, `RUSTFLAGS: ""`) · `contract-reproducible` · `figures-reproducible` · `scene-reattach` ·
`demo` · `flutter`.

Two changes from the list as planned, both recorded in `DEVIATIONS.md`: `conformance` is not a job (§4, scope
cut 3 — it wants node and a spawned server, and it is run by hand), and `demo` is, because a dialogue that
stops completing end to end should fail on the commit that broke it.

---

## 4. Work order

| Phase | Deliverable | Publishable alone |
|---|---|---|
| 0 | Scaffolding, contributor tooling, workspace skeleton, CI; spike proving `mcp_dart` drives `input_required` | — |
| 1 | `crates/dialogue` written by hand: `Phase`, `Session<P>`, `seal`/`resume`/`Resumed`; the illegal dialogues and their `.stderr` | **yes** |
| 2 | `contract/booking.dialogue` + `dialogue-codegen` → Rust into `OUT_DIR`; the hand-written core is replaced, leaving `logic.rs`; golden tests | yes |
| 3 | Dart and JSON Schema emitters; `contract-reproducible` in CI | yes |
| 4 | `crates/server`, `crates/client`, `make demo`, `make conformance`, `make figures` | yes |
| 5 | `make scene-reattach` | yes |
| 6 | `app`: the dialogue UI on the generated forms, the manual round driver with save/restore, the QR handoff, `make video` | yes, per stage |
| 7 | the article itself (drafted outside this repository), `CONTRACT.md`, `LIMITS.md`, the matrix, the diagrams | publication |

Phase 1 before phase 2 is deliberate: writing the typestate by hand first proves the shape, produces the
compiler errors the article is built on, and turns the code generator into a refactor with a test suite already
in place.

Scope cuts, in order, if the budget runs out: (1) the Flutter app, keeping the generated Dart package under
`dart analyze` and `dart test`, which leaves the two-languages claim fully proven and loses only the video
(taken once, then reversed; DEVIATIONS.md records both sides); (2) `elicit_without_capability.rs`; (3)
`make conformance` as a CI job, run manually instead. Only (3) was taken. (1) was taken and reversed, and (2)
was never needed: the case shipped.

Comparison matrix for the article (axes: what is caught × when × cross-language × readability × boilerplate):
MCP + JSON Schema 2020-12 (baseline) · runtime checks in the handler · AG-UI events · NEST · `ferrite-session` ·
`rumpsteak` · hand-rolled typestate with code generation (this repository). The two research crates are assessed
from documentation, and the article says so.

---

## 5. What the repository has to show

Every line below holds. Where a line means something narrower than it reads, it says so rather than leaving the
reader to find out.

- Eight trybuild cases (seven at phase 1), including `answers_for_the_wrong_round.rs` (E0308),
  `resume_without_match.rs` (E0004), `clone_a_session.rs`, and two carrying an authored
  `#[diagnostic::on_unimplemented]` message
- Article figures render from the committed `.stderr` in CI, not screenshots
- One contract generates Rust, Dart and JSON Schema; divergence fails CI
- `resume` is the only function that turns a tag into a type, enforced by a test gate
- No hand-rolled cryptography; the binding is principal ‖ method ‖ tool ‖ arguments digest, with a TTL
- No hand-written code names a phase: `logic.rs` holds only `DialogState -> DialogState`
- `make scene-reattach` green
- Reattach video under 60 s with QR handoff, rendered by `make video`; the 2953-byte limit stated. `make video`
  also derives `docs/media/reattach.png` from the recording's last seconds, because a video does not survive
  RSS, a mail client or a reader that strips embeds, and the crossing of the language boundary is the article's
  own headline claim: the still shows the QR on the left window and the booking the right one finished from it.
  Neither file is committed; both are published beside the article, as `.gitignore` says
- `docs/LIMITS.md` complete: nine limits, each one saying what checks it — five name a test, four say plainly
  that nothing does and why
- Seven-row matrix. Article-side: it compares approaches this repository does not implement, so there is nothing
  here to check it against. Shipped; the one figure in it that is not checkable here is AG-UI's event count,
  read from the live events page rather than from anything in this tree — and it was the one number in the
  article a reader could check in thirty seconds and disagree with, so it was re-counted on 2026-08-07 and the
  basis is now named. The page documents **28** event types (5 lifecycle, 4 text message, 5 tool call, 3 state
  management, 2 activity, 2 special, 7 reasoning) plus **1 draft** (`MetaEvent`); the earlier 29 counted the
  draft, honestly but silently. The SDKs are a third number: `EventType` in both the TypeScript and Python cores
  holds **33** members, of which five are deprecated `THINKING_*` aliases, and `MetaEvent` is not among them.
  Public write-ups are a fourth and a fifth: AG-UI's own README still says *“~16 standard event types”*, and
  CopilotKit's November 2025 post says 17 while filing Activity and Reasoning as draft, both of which have since
  been promoted. The article cites **28 documented, counted 2026-08-07**, and the drift between those five
  numbers is now itself a line in the AG-UI paragraph: the size of a typed vocabulary, living in prose
- Cross-links both ways with article #1 and the Go / Rust / API-First arc
- `make conformance` green on the `0.2.0-alpha.10` MRTR elicitation scenarios, over Streamable HTTP, with the
  out-of-scope scenarios named in a committed baseline. A manual run, not a CI job (the suite is fetched over
  the network), so the baseline file is the only evidence in the tree and this line means "green when last run"
  rather than "green on this commit"
- The article names what it was written against: MCP 2026-07-28, `rmcp 3.1.1`, `mcp_dart 2.4.0`, conformance
  `0.2.0-alpha.10`

---

## 6. Risks

| Risk | Mitigation |
|---|---|
| The spec is days old and the SDKs are young | exact pins, lockfiles committed, the article names its versions, `DEVIATIONS.md` |
| Overtaken while building | phase 1 is publishable alone; phases 2–3 strengthen it, they are not preconditions |
| `mcp_dart` does not really do MRTR | spike in phase 0, before anything else; fallback is the generated Dart package under `dart analyze` and `dart test` |
| Reads as academic | no Greek letters; the hook is empirical; the illustrations are compiler errors |
| Hand-rolled typestate means boilerplate | show it, then let the code generator answer it; that is the arc |
| “Runtime checks are enough” | `docs/LIMITS.md` and the matrix; S4 is conceded up front, and one runtime check remains, localised in one function |
| “You are criticising the official example” | read it respectfully, and show in the same breath that `RequestStateCodec` is designed correctly |
| QR cannot hold the state | lean fits in 2953 bytes, verbose does not; its own paragraph, linked to article #1 |
| Phase-per-round inflates the contract | it is the truthful model of a three-round dialogue, and it is what makes E0308 and E0004 real |
