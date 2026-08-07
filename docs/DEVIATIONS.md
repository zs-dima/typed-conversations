# Deviations

Where the implementation departs from [SCOPE.md](SCOPE.md) — the plan as it was written — and why. One entry
per departure, added when the departure is made, not reconstructed afterwards.

An empty section is a real answer: it means the plan held.

## Contract and code generation

**The phase syntax is not the one the plan sketched.** The plan gave every phase a block with `on X(Y)`
inside it, an `asks` list, a `result` keyword and `|`-separated targets. What shipped is a line per phase:
`phase Name [asks Form] (-> Target | -> Outcome { Variant: Phase, … } | yields Message)`, plus `opens` for the
message the tool call carries. Three reasons, in order of how much they mattered. A phase reads as an edge and
not as a block, and a contract that is scanned in an article should look like the graph it describes. A branch
needs to name the variant *and* the target, because the variant is what the hand-written logic returns and the
target is where the generated transition lands — `|` alone could carry only one of the two. And `result` was
both a keyword and the name of the method it generates, which made the sentence "`result` is defined exactly
once" ambiguous about which `result` was meant. `docs/CONTRACT.md` carries the grammar, gated against what the
parser prints; `docs/SCOPE.md` no longer carries a second copy.

**The contract language gained bounded integers.** The plan's grammar had a bare `int`. That left two problems
with no good answer: the emitted JSON Schema was a shape echo with nothing in it that JSON Schema 2020-12 can do
beyond `type`, and `travellers` had no bound, so the quote arithmetic was one type widening away from an
overflow. `int(1..9)` fixes both at once: it becomes `minimum`/`maximum` in the published schema and a range
check in the generated parser, and it is the one place the language says anything about a value instead of a
shape.

**An `ask` carries a message as well as per-field prompts.** `elicitation/create` has a `message` above the form
and `description` inside `requestedSchema`; a contract with only field prompts could not fill both. So the
grammar is `ask Trip "Where are you going, and when?" { destination : string "Destination airport" … }`.

**The generated Rust is a module, not an include at the crate root.** At the root, every `use` the emitter writes
collides with the crate's own re-exports, and the alternative is emitting fully qualified paths everywhere,
unreadable in an article that quotes the output. `mod booking { include!(…) }` plus a re-export list costs six
lines and keeps the generated file ordinary Rust.

**No `dart format` step.** It collapses the emitted one-construct-per-line layout, which would make the
regenerated file differ from the committed one on any machine without the Dart SDK, and `make pre-commit` runs
`contract-check`, so a Rust-only contributor would fail a gate over a formatter they do not have. The emitter's
layout is canonical instead, and `make contract` is pure Rust.

**Schemas are emitted as escaped string literals, not raw strings.** A raw string reads better, but its hash
count depends on what a contract author writes in a prompt, and clippy warns about hashes that turn out to be
unnecessary, so the generated code would be either fragile or unclean depending on the contract. Escaping is
neither.

**The published schema and the parser were saying different things, in two places, and now do not.** Both were
found by reading the emitters against the files they write. A message schema carried
`"additionalProperties": false` while the generated struct had no `deny_unknown_fields`, so the server accepted
calls its own `inputSchema` forbids — and the repository's own test for the binding passes
`{"origin":"TLL","extra":1}` as a legitimate call, which is how long it had been true. And a bare `int` emitted
`"type": "integer"` with no bounds while becoming a `u32`, so `contract/generated/booking.schema.json`
advertised negative money for `quote_cents` and any value up to `2^64`, none of which the parser accepts. The
first is fixed by emitting `deny_unknown_fields` beside the keyword that promises it; the second by emitting
`u32`'s range when the contract declares none. `docs/CONTRACT.md` says both. The rule worth keeping: *"one
contract, three outputs"* is a claim about meaning, not about provenance — a keyword the parser does not honour
is drift that happens to have been generated.

**The validator gained the checks its own slogan already implied.** The rule is that anything which would
otherwise be a compiler error inside `OUT_DIR` is a parse-time error naming the line. Five contracts got past
it. Enum *values* were held to nothing at all — not the reserved list, so `enum(new, economy)` emitted a Dart
keyword as a constant, and not uniqueness, so `enum(economy, Economy)` emitted one variant twice. *Derived*
names were unchecked, only declared ones: `snake_case` is not injective, so two phases could share a tag (two
identical arms in `resume`) and two forms a key (one schema file overwriting the other, after which
regeneration is byte-identical and `contract-check` confirms the wrong tree). `RESERVED` listed the types the
emitters declare and not the constants beside them, so a form named `Tool` emitted `TOOL` twice. A phase that
was neither the opening one nor asking anything was emitted a second opening `call`, taking the tool arguments
again mid-dialogue. And the uniqueness check for inline enums deduplicated a generated name against every
earlier one rather than against other enums, so an enum colliding with a *phase* — the case it existed to
catch — was the one case it silently dropped, because phases are registered first. Each is a rejection test
beside the rule now. The general lesson is the dedupe one: an exception written for a legitimate case
(two fields generating one enum, which `EnumMismatch` already covers) swallowed the illegitimate one, because
it was keyed on the name and not on why the name was allowed to repeat.

**The tool name is escaped like every other contract string.** `ask` messages and prompts went through
`escape_rust`/`escape_dart`; `tool "…"` was interpolated raw into both emitters. The lexer ends a string only
at `"` or a newline, so a backslash reaches a Rust literal as an escape and a `$` reaches a Dart literal as an
interpolation. `escape_dart`'s own doc comment claimed to be where that rule lived, and it was, for every
string but one.

**The tests of the phase algebra moved to `tests/`.** They used to be unit tests inside the files that are now
generated. What they assert did not change, which is the point: phase 2 was a refactor against a suite that
already existed.

**`make grammar` had drifted, and the gate that stops it is narrower than the one the plan describes.** The plan
makes a point of printing the grammar from the parser so that `docs/CONTRACT.md` cannot describe a language the
compiler does not accept. Then the language gained two things, a message on `ask` and a range on `int`, and the
printed grammar kept describing the language as it had been, while the document was updated by hand and happened
to be right. The promise was doing no work at all. `crates/dialogue-codegen/tests/grammar.rs` now asserts the
document quotes what the binary prints, and that the constructs the shipped contract actually uses appear in it,
so a grammar that stops describing the language fails even if both copies are wrong in the same way.

The departure is that `GRAMMAR` is *hand-written*, not derived from `parse.rs`, so the pair the gate holds
together is the document and the constant. The parser is a third copy and is knowingly the more permissive of
them: the separator between fields, and between enum values, is optional in `parse.rs` and not in the EBNF.
Deriving the EBNF from the parser would restore the plan's promise in full and is a different piece of work; it
has not been done, so the claim was narrowed everywhere it appears rather than left standing at its old width.
The rule that leaves behind: when a gate turns out to be narrower than its slogan, move the slogan.

## Dialogue core

**`Session` does not derive `Clone`, and there is a gallery case standing on it.** The plan describes move
semantics as the enforcement mechanism and does not say what protects it. It turns out something has to:
`session.clone().respond(a)` followed by `session.respond(b)` answers one round twice and compiles, so a derive
that looks like a convenience would have quietly voided every other guarantee in the crate. `Clone` is absent
from `Session`, `Resumed` and `Confirmed`, and `clone_a_session.rs` is the seventh trybuild case. Removing the
derive also cleaned up the main figure: rustc had been appending *"consider cloning the value"* to the
double-answer error, which made an impossible program look like it had a workaround.

**"The booking honours the quote that was agreed" was fail-*open*, and is not now.** `finish` read the agreed
price as `agreed_quote(state).unwrap_or_else(|| quote_cents(state))`, where `agreed_quote` was
`state.get("quote_cents").and_then(|v| v.parse().ok())`. So a value that was *there* and unparseable fell
through to the fallback — which is a recomputation, the one thing the function's own paragraph promises never
to do. Two cases that call for opposite answers were sharing an `Option`: a dialogue that never reached the
pricing round (recompute, and unreachable through the phase graph) and a `quote_cents` this build cannot read
(refuse). The realistic way to reach the second is the very scenario the promise exists for — a state written
by an instance deployed before or since — so it was the case most worth getting right and the one that had no
test. There is now an `Agreed` enum with three cases and a `#[should_panic]` test on the third. Panicking
follows `principal.rs`, for its reason: the alternative fails silently and widens what the server will do.

**The `server` binary refuses a signing key that is too short, not only a missing one.** The default was
removed because a published key is the absence of the mechanism; a one-byte key from an environment variable
is the same absence, arriving the same way. `rmcp` documents 32 bytes and enforces nothing, and the CLI's own
help text said so while accepting anything. What made this worth a `value_parser` rather than a note is that
the only test on key length was on the *generated* key — the one key nobody can get wrong — while the operator's
went unchecked.

**The phases are declared longhand, not by a macro.** A `macro_rules!` collapsed the five declarations
into one and made every diagnostic in the gallery point at `pub struct $name;` instead of at `pub struct Done;`.
The article's illustrations are those diagnostics, so readability wins; and from phase 2 the file is generated,
where repetition costs nothing.

**`Session::seal` carries `where P: Sealable` on the method, not on the `impl`.** On the `impl` the bound is a
method-resolution failure: rustc says *"the method exists but its trait bounds were not satisfied"* and ignores
`#[diagnostic::on_unimplemented]` entirely. On the method it is an ordinary unsatisfied obligation, so the
authored message is what the reader sees. This is the difference between a figure that explains the protocol and
one that names a trait nobody has heard of.

**`elicit_without_capability.rs` moved from phase 1 to phase 4.** The capability witness is produced where a call
is served, from the client capabilities in `_meta`, and there is no server before phase 4. Phase 1 ships seven
cases instead of six; this is the eighth.

**`#[diagnostic::on_unimplemented]` sits on `Sealable`, not on `Phase`.** The plan sketches it on `Phase`,
with a message listing the five phases. It earns nothing there: `Phase` is a sealed trait implemented for
every phase the contract declares, so the only way to fail that bound is to name a type that is not a phase at
all, and rustc's own "the trait `Phase` is not implemented for `String`" already says so. `Sealable` is where a
reader can be wrong for an interesting reason — `Done` *is* a phase, and is still not something a
`requestState` can carry — so that is where the authored sentence goes, and
`seal_a_finished_dialogue.rs` is the figure it produces. The rule the two cases suggest: author a diagnostic
where the native one would be true but unhelpful, not where it is already the whole explanation.

**`Sealable` is a trait, and `seal` requires it.** The plan describes `Resumed` as carrying only the phases that
can appear inside a `requestState`, with the set "derived, never listed by hand". The mechanism turned out to be
a marker trait: `Phase` for every phase, `Sealable: Phase` for the three that a round can end in. `seal` is
implemented for `Session<P> where P: Sealable`, so offering to continue a dialogue that has finished, or one
that has not started, does not compile either. That is one guarantee more than the plan asked for, at the cost
of three lines, and it is what makes the derivation of `Resumed` mechanical when the code generator takes over in
phase 2.

## Server

**The capability witness comes from `Capability::for_client`, not from `Binding::for_call`.** The plan has the
binding yield a `Capability<Elicitation>` alongside itself. The two answer different questions: the binding is
about *this request* (principal, method, tool, arguments), the witness is about *this peer* (what it declared).
A constructor that produced both would hand a witness to code that never read the capabilities. So the witness has one constructor of its own, reading `ClientCapabilities`, and `AskForm::request`
demands it through the sealed `CanElicit` bound. `elicit_without_capability.rs` is the eighth gallery case, and
the authored E0277 quotes Server Requirement 7 verbatim.

**The Streamable HTTP transport keeps `LocalSessionManager`, not `NeverSessionManager`.** The plan names the
latter, and `crates/server/src/http.rs` uses the former. `with_legacy_session_mode(false)` is what makes the
transport stateless: no session is created, none is looked up, and the manager is never asked anything. Both
configurations behave identically here, and the difference is which of the two says so — a type that refuses
every session operation, or a flag that means nobody performs one. The flag is the one the SDK's own examples
and tests use, and `crates/server/tests/http.rs` drives the configuration that ships rather than a second one
assembled for the test. Naming the stricter type would state the property in the type system, which is this
repository's own preference elsewhere; it is a fair thing to change and it has not been changed, so it is
recorded here rather than left as a silent departure.

**The server binary speaks stdio, and the demo does not use it.** The plan implies an HTTP deployment. The demo
and the reattach scene connect a client to the handler over an in-process duplex instead, which is what the
SDK's own MRTR example does, and what keeps `make demo` a single command with nothing to start first. The claim
being demonstrated is about where the dialogue state lives, not about TCP. The stdio binary exists because that
is what the conformance runner drives and what an MCP host launches.

**The principal comes from a constant, not from authentication.** rmcp has no notion of a principal; a real
deployment reads one out of `http::request::Parts` in the MCP extensions, put there by whatever middleware
validated the token. This demo has none, so `principal.rs` returns `anonymous` and says so loudly. What the demo
does show is the shape: one function composes the binding and everything downstream carries it.

**The `server` binary has no default signing key, and refuses to start without one.** The plan says the seal key
comes from `TC_STATE_KEY`, and the binary used to back that with a default so `--help` and a bare `cargo run`
worked. The default was a key printed in this repository, and the seal is the only runtime check in the whole
system: `finish` honours the `quote_cents` it finds rather than recomputing it, so anyone able to seal a
`requestState` names both the phase and the price. A published default is therefore not a convenience with a
caveat, it is the absence of the mechanism, and it sat on the one binary that listens on a socket.

The argument for keeping it was that things would stop working unattended, and that turned out to be false.
`make demo` and `make scene-reattach` build their `BookingServer` in-process and go through `client`'s
`key_from_env`, which still falls back to `DEMO_KEY`. That fallback is not the same risk, and the reason is not
that the state is short-lived — the reattach scene deliberately writes a `DEMO_KEY`-sealed state to a file for a
later process to open, so it outlives its author by design. The reason is that nothing built with that key
listens: both halves speak over an in-process duplex, so a state sealed with it never leaves the machine, and
forging one means already running code in this working tree. On the socket the attacker is anyone who can reach
the port, which is a different question with a different answer. The two scenes that do launch this binary
generate a key per run. So the default was removed rather than documented; clap enforces the argument, and
`crates/server/tests/cli.rs` runs the built binary with the variable cleared to keep it that way.

What replaced the default for interactive use is **`--ephemeral-key`**, and the distinction is the whole point:
a published default is a key every reader has, while a freshly generated one is a key nobody has — including
the next instance of this binary, so two of them cannot continue each other's dialogues. The demonstration
therefore *fails loudly* under the development affordance instead of quietly holding on a public secret, which
is the right way round. It is a flag somebody types rather than a fallback, `TC_STATE_KEY` still wins when set,
and `make run-http` passes it so the README stays one command on every platform. The entropy is the operating
system's, reached through `std::hash::RandomState` rather than a new dependency (`SCOPE.md` names none for this).

That last part is also why the generation sits in the binary and not in the recipe, which was the first
instinct. Recipes here run under `sh` on a machine with Git Bash and `cmd` on one without — the same
portability constraint that shaped `contract-check` — and a key generator is precisely the shell construct that
does not survive it. No target in `tool/makefile/` uses `$(shell …)`, and this one did not become the exception.

## Clients

**The Dart half is `app/`, and its package is `booking_app`.** The plan named the directory `client-flutter`
throughout, and its paths were moved with the tree rather than left to rot; this entry is the record of why they
moved. That name was wrong in three ways at once, and only obviously so once the tree was read from outside.
It named the technology where every other name here names a role (`dialogue`, `illegal-dialogues`); it spent the
word *client* on a second thing, while `crates/client` already meant the dialogue driver; and it matched nothing
in the package system, so `cd client-flutter` led to `package:booking_dialogue/`. A directory carries as much
context as its position lacks: at the root of a repository already called typed-conversations, whose whole
subject is one booking dialogue, `app/` is unambiguous, because the only thing here with a window is that one.

The package name moved with it, and for a reason of its own. `Booking` in this project is already the dialogue
*and* the terminal message the contract declares, hence `BookingPhase`, `Booking`, `BookingServer`; naming a
package exactly `booking` would have made the same token mean a third thing, in a repository whose argument is
that a name should mean one. `booking_app` follows `auth_app`, the reference app this Flutter half is modelled
on, and cannot collide in a dependency graph the way a bare noun can. The generated file keeps its name:
`booking_dialogue.dart` is named after the dialogue it projects, not after the app that imports it.

What travelled with the rename is worth listing, because two of the strings were being read by people rather
than by tools. The Windows window title and the Android launcher label were both the literal
`booking_dialogue` — the first appears in every frame `make video` records, the second under the icon on the
phone that scans the QR — and both now read *Typed Conversations*. The executable and the Android identifiers
followed the package (`booking_app.exe`, `dev.zsdima.booking_app`) so that no name is left in the tree whose
source has been renamed away.

**The Flutter driver built the opening arguments from a literal, and echoed a `requestState` it should not
have.** Two defects in one function, both of them the shape this repository argues against. `arguments:
{'origin': origin}` was the one wire key in the app not coming from the contract — the generated `BookTrip`
existed, had no `toJson`, and was referenced nowhere — so renaming that field in the contract would have passed
`contract-check`, passed `flutter analyze`, compiled, and failed at the first `tools/call`. The emitter now
writes `toJson` for every message and the driver builds the call through it. Separately, an `input_required`
carrying no `requestState` left the previous round's state in place to be echoed on the retry, which Client
Requirement 2 forbids in as many words — *"if the `InputRequiredResult` does not contain a `requestState`
field, the client MUST NOT include one in the retry"* — and which fails quietly: the retry opens against the
phase before this one, the answers do not parse, and the server re-asks until the SDK's round limit stops it.
It is a protocol error now and says so.

**The scripted traveller answered a re-ask as though it were an amendment.** `demo --refuse` declined the trip
round and then answered the re-asked round with a *different destination*, because the script keyed the answer
on how many times the form had been shown — true of an amendment and of a re-ask alike. The transcript
demonstrating the spec's re-ask recovery was therefore also, silently, demonstrating a client changing its
answer. It keys on the behaviour now, and the test asserts that a re-asked round is answered the way it would
have been the first time. `--amend` still picks somewhere else, which is what makes its two bookings
distinguishable.

**The reattach scene re-invokes the client binary instead of starting servers.** Each half builds its own
`BookingServer`, which is exactly the point: two processes, two instances, nothing shared but the signing key
and a file with the opaque string in it. Spawning long-lived servers and talking HTTP between them would add
moving parts without adding evidence.

**The generated Dart is analysed, not excluded.** The usual convention hides generated code from the analyzer,
and the working notes said so before this was caught. It was wrong here: with the generated library
excluded, nothing in the repository had ever compiled the emitter's Dart output. `app` analyses
under `strict-casts`, `strict-raw-types` and `strict-inference`, generated library included, and
`make flutter-analyze` is the gate on the Dart emitter.

**An elicitation's `requestedSchema` is not full JSON Schema, and the emitter now says so.** The contract
compiler emitted one dialect for all three schema outputs: `$schema`, `title`, `type`,
`additionalProperties`, `properties`, `required`. That is correct for the tool's `inputSchema` and
`outputSchema`, which SEP-2106 lifted to full JSON Schema 2020-12. It is *wrong* for a `requestedSchema`. Spec
2026-07-28, Elicitation, Requested Schema: *"The `requestedSchema` parameter allows servers to define the
structure of the expected response using a restricted subset of JSON Schema. To simplify client user
experience, form mode elicitation schemas are limited to flat objects with primitive properties only."* The
spec's examples show that top level as `type`, `properties` and `required`.

What the spec does not do is enumerate the keys a server may *not* put there, and the two SDKs fill that
silence differently — in both directions, which is the part worth having. rmcp 3.1.1's `ElicitationSchema` is
`type`, `title`, `properties`, `required`, `description`. mcp_dart 2.4.0's allowlist for
`ElicitRequest.requestedSchema` is `$schema`, `type`, `properties`, `required`, and it throws on anything else.
So each SDK permits a key the other does not, and rmcp forwarded the extra keywords without comment while the
first `mcp_dart` client refused the whole request (*"ElicitRequest.requestedSchema contains unsupported fields:
title"*). Neither is violating anything — the subset is described by what it permits, not by a closed list — so
the emitter emits what both accept, which is exactly `type`, `properties` and `required`. `emit::schema` now
has two dialects, a test pins the difference, and the property level is untouched: `description`, `enum`,
`minimum` and `maximum` are legal inside a primitive property, which is what makes `int(1..9)` still worth
having. Two SDKs, disagreeing about the same three sentences of specification, and the strict one found the
bug: worth a paragraph in the article.

**And the same fix, finished — with the reason it went unnoticed, which is the more interesting half.** The
dialect split removed `title` and `additionalProperties` and left `$schema`, which `object_schema` wrote before
it branched, so the emitted string carried four top-level keys while this document and `docs/CONTRACT.md` both
said three. The tests did not catch it because both were written as denylists of the two keys that had gone
wrong; the Dart one went further and pinned the four-key set as correct. Both are allowlists now, which is the
only form that catches the *next* key.

The part worth being exact about is what "carried" means, because for two of those three keys it never reached
a client. `AskForm::request` does not put the emitted string on the wire: it parses it into `rmcp`'s
`ElicitationSchema`, a typed model of the subset with fields for `type`, `title`, `properties`, `required` and
`description` and no `deny_unknown_fields`. Everything else is dropped by `serde`, silently, and the
re-serialisation is what travels. So `$schema` and `additionalProperties` were emitted, written into
`contract/generated/`, and then deleted in transit; **`title` was the only one of the three that ever reached a
client, which is exactly why `title` is the one the strict client named.**
`a_key_outside_the_subset_is_dropped_rather_than_refused` in `crates/dialogue/tests/phases.rs` pins that
mechanism rather than leaving it as a story.

Which means removing `$schema` fixed no client, and the honest version says so: mcp_dart's allowlist contains
`$schema`, so even had it survived the round trip it would have been accepted. What it fixed is the committed
file, which described a request the server does not send. That is a smaller claim than "a strict client would
have refused it", and it is the true one.

That reframes the defect. The bug was not really four keys where three belonged; it was that
`AskForm`'s own documentation claimed the published schema and the committed one *could not* drift, while the
one thing standing between them was a lossy parse nothing tested. `every_form_survives_the_round_trip_the_server_puts_it_through`
is the gate that makes the claim true: each form is deserialised into `ElicitationSchema`, re-serialised, and
compared against the committed string. It would have failed the day `$schema` was emitted, and it fails the day
a contract grows a field type `rmcp` does not model — which would otherwise be a silently narrower request, or
a panic in `request`. **A type that ignores what it does not understand is not a validator, and code generation
must not lean on one as if it were.** That is the reusable half, alongside the smaller one: a test named for
what a thing may not carry should enumerate what it may.

**The scripted traveller dispatches on the elicitation `message`, compared against the generated constants.** It
began by matching the schema's `title`, exactly the field that had no business being there. The
replacement is better than what it replaced: `forms::TRIP.message` and friends are generated from the contract,
so the client now contains no string literal about the dialogue at all, and a reworded prompt moves both sides
in one edit. The demo transcript labels rounds by their `inputRequests` key (`trip:`, `party:`, `confirm:`),
which is what MCP itself uses to correlate an answer with its request.

**Phase 6 was cut, and the cut was reversed.** The cut reasoned that every claim was already proven in CI (the
two-languages claim by the analysed Dart package, portability by `make scene-reattach`, type safety by the
gallery) and that a video adds spectacle, not evidence. All true, and it missed the point: a package of sealed
classes nobody runs *shows* nothing, and the article's reattach scene is a running client or it is a diagram. So
the app is back, staged so each stage is publishable alone: the dialogue UI built on the generated forms, then a
manual round driver with save/restore, then the QR handoff. The demo rides desktop plus a LAN device; the video
is rendered by `make video` the way `make figures` renders the figures, with a scripted autopilot, two windows,
and the second one reading the QR off the screen, so the recording is reproducible instead of performed. What
the cut left behind stays: the reattach scene prints the carried byte count against the 2953-byte QR limit.

**The desktop screen scan is Win32, not `package:screen_capturer`.** The plan named the package; on Windows it
opens `ms-screenclip://`, the Snipping Tool, and waits for a person to drag a rectangle. Fine for a
screenshot, impossible for a scene that runs unattended, and the overlay would have been in the recording
besides. The capture is now the call the tool itself makes: `BitBlt` from the screen DC into a memory bitmap and
`GetDIBits` for the pixels, about seventy lines of FFI over `win32`. Two details cost an afternoon each and are
worth stating: a Flutter desktop process is per-monitor DPI aware, so `GetSystemMetrics` answers in physical
pixels while `setBounds` places windows in logical ones; and `BitBlt` copies what is *composited on screen*, so
a window behind an editor reads exactly like a screen with no QR on it. The scene windows are
`setAlwaysOnTop` for that reason.

**The autopilot reports through a file, not stdout.** A Flutter desktop build is a GUI-subsystem binary: its
stdout goes to whatever console it inherited, not to a pipe held by the process that launched it. The video
scene passes `--log=<path>` and tails the file, which is what makes the recording a pass/fail test and not a
performance: `make video` fails if the second window never reports a booking.

**`win32` 6.x is a redesigned API, and the capture was written against 5.x.** `pubspec.yaml` declared `6.3.0`
while `pubspec.lock` still held `5.15.0`, so the migration had never been compiled, and `flutter pub get`
could not re-resolve it either, because `test: ^1.31.2` wants `test_api 0.7.13` and the `flutter_test` of
Flutter 3.44.6 pins `0.7.11`. Both are fixed. The 6.x redesign maps `BOOL` to `bool`, makes opaque handles
extension types over `Pointer`, makes enums extension types over `int`, and wraps every `SetLastError` API in a
`Win32Result<T>` that captures the error code on the native side. For `screen_capture.dart` that is four real
changes: `GetDC(null)` instead of `GetDC(NULL)`, `HGDIOBJ(bitmap)` where the C API widened for free, and
`.value` unwraps on `SystemParametersInfo` and `BitBlt` whose success tests invert from `== 0` to `!value`.
The last one is the dangerous one: written backwards it compiles cleanly and silently returns `null` from every
capture, which is why `make video`, where the second window reads a real QR out of real captured pixels, is
the gate and not the build. The null-handle test is now `screenDc.isValid`, which also catches
`INVALID_HANDLE_VALUE`; the old `== NULL` never did. Note that 6.0–6.2 shipped a build hook that downloaded or
compiled a native shim, and **6.3.0 removed it**: the package is plain FFI again, depending only on `ffi`,
`ffi_leak_tracker` and `meta`, so nothing here needs native assets.

The pin is **6.4.0** now, which is additive over 6.3.0 — `ResumeThread`/`SuspendThread` and DNS service
registration, none of it used here — with the same three dependencies and still no build hook. `flutter
analyze` and `flutter test` are clean on it. That is worth saying precisely rather than calling the bump
verified: the paragraph above is the reason. Analysis cannot tell a working `BitBlt` from one whose success
test is inverted, and the only thing that can is `make video`, which needs a desktop and is not a CI job. The
bump is checked as far as anything except a recording can check it.

**The decoder is split from the capture.** `decodeQrFromPixels`/`decodeQrFromPng` live in `qr_decoder.dart` with
nothing under them but `image` and `zxing2`; `screen_scan.dart` is the seam that feeds them Win32 pixels. The
decoder is the half with a test and the half that is arithmetic instead of platform, and keeping them apart
means the test tree never imports `package:win32`, so `flutter test` is honest about what it exercises on a
machine that is not Windows.

**The shared lint ruleset is vendored, not approximated.** `app/packages/lints_tool` is `auth-app`'s
`lints_tool` copied in, so the two projects lint under the same rules and not a hand-picked subset of them.
The deltas are three and are listed in its `VENDORED.md`; one is load-bearing. Upstream excludes
`lib/**/generated/**` from analysis, which here would silently disable the gate on the Dart emitter: the very
mistake recorded two paragraphs above. `exclude` lists merge as a union across an `include`, so it cannot be
overridden downstream and has to be removed at the source. Formatting is excluded the other way round: the
emitted file carries `// dart format off`, so `dart format` sweeps `lib test` whole and leaves that one file
alone. DCM is excluded on the command line (`--exclude="lib/_core/generated/**"`, naming the one directory
rather than `**/generated/**`, which also matched the hand-written `test/_core/generated/`), because its rules are advice for a
person and a generated file has no author to address them to.

Two things learned wiring it up, both worth knowing before touching lint config again. A removed or deprecated
rule is reported only for the *primary* options file (`analyzer/lib/src/lint/options_rule_validator.dart`
guards it with `if (_isPrimarySource)`) so a dead rule reached through an `include` says nothing at all, which
is worse than noisy. And a severity under `analyzer: errors:` does nothing unless the rule is also switched on
under `linter: rules:`; `prefer_const_constructors: error` sat inert here for exactly that reason.

**`dcm fix` is used, and not trusted.** It cleared 78 of 105 findings mechanically (the whole of
`member-ordering`, every dot-shorthand) and in the same pass hoisted `scanQrFromScreen()` out of the loop in
`Autopilot._waitForQr` under `move-variable-outside-iteration`. That loop exists precisely because the QR is
*not* on screen when it starts; hoisted, it captures one `null` and spins sixty times on it. It compiled, it
analysed clean, and it would have failed only in `make video`. The call site now carries an `ignore` and the
reason. A linter that rewrites code needs its diff read.

**Dependency injection is `control`'s `ControllerScope`, not a hand-written scope.** The reference app
(`auth-app`) hand-writes an `XScope` per feature, because its scopes aggregate several controllers and expose
`InheritedModel` aspects. Neither applies to one controller: `ControllerScope` is already an `InheritedWidget`
over a controller, and `StateConsumer` resolves from it when no `controller:` is passed. So `dialogue_scope.dart`
is only the reading end, `context.dialogue`, and the widgets that used to take a `DialogueController` and a
`serverUrl` through six constructors now take neither. `ControllerScope` is marked `@experimental` in every
published `control`; the exposure is two `ignore` lines, against about forty lines of duplicate. The launch
endpoint moved onto the controller as `defaultServerUrl`: building a driver against an endpoint is the
controller's job, and the cards only ever needed somewhere to read the default from.

## Tooling and CI

**`make conformance` runs over HTTP, through a scene, against fixtures the suite prescribes.** Three discoveries,
each recorded the day it was made. First: the plan assumed the runner would launch the server command it is
given; the shipped `0.2.0-alpha.10` CLI takes `server --url <url>` and drives servers over Streamable HTTP only,
so the server grew an HTTP transport (`--http`, stateless, `crates/server/src/http.rs`), which is also what the
Flutter client connects to. Second: the MRTR scenarios do not test *your* tools; they prescribe diagnostic tools
with fixed names and byte-level behaviours (`test_input_required_result_elicitation` must greet by name). Those
live in `crates/server/src/fixtures.rs` behind `--conformance-fixtures` (the exam, not the thesis) and run on
the same codec and the same verify-then-read discipline as the booking dialogue. Third: the default suite
predates 2026-07-28, so the scene runs `--suite all --spec-version 2026-07-28` with a committed baseline
(`tool/conformance/expected-failures.yaml`) naming what is out of scope and why; the MRTR elicitation scenarios
are not in it, so a regression there fails the target. One rmcp 3.1.1 nit is baselined per-check:
it rejects optional whitespace around `Mcp-Name` values, which RFC 9110 says to trim.

**The fixtures now answer a cancellation the way the booking dialogue does.** They were written so that every
non-acceptance collapsed into "ask again", which reads like the spec's SHOULD and is not: MRTR Error Handling
covers a client that *"fails to send all the information requested"*, and Elicitation, Response Actions, defines
`decline` and `cancel` apart — *"**Decline** (`action: "decline"`): User explicitly declined the request"*
against *"**Cancel** (`action: "cancel"`): User dismissed without making an explicit choice"*. A decline leaves
the information missing and still necessary, so the round is asked again; a cancellation ends the asking, and
re-asking it is a loop bounded only by the client's `DEFAULT_MRTR_MAX_ROUNDS`. `AnswerError::should_reask` had
drawn that line for the booking path from the start, and the fixtures had not, so they drew it differently from
the thing they were supposed to be a control for. They now return an error on `cancel`, exactly as the handler
does.

Where the cancellation lands is the judgement, and it is worth stating that the spec's own suggestion points
somewhere else: the same section offers, non-normatively, *"**Cancel**: Handle dismissal (e.g., prompt again
later)"*. A server with a session can do that. This one keeps none, so there is no *later* inside the call that
is waiting on an answer — only *again, now*, which is asking a person who just closed the dialog to close it a
second time. The error hands the next move back to the caller, who can open a fresh dialogue whenever the
person is ready, and that is the closest thing to "later" a stateless server has.

The multi-round fixture had a second version of the same mistake, and it was the worse one: any failure in
round 2 re-issued *round 1*, along with a state stamped `{"round": 1}`. That satisfies "ask again" only on a
reading of the clause that ignores which information is missing, and it discarded a name the client had already
given. Round 2 is now asked again as round 2, carrying the name forward.
`an_unanswered_second_round_is_asked_again_as_the_second_round` is what holds it.

Recorded here because both are changes to what the server puts on the wire, and because the suite is a manual
run: the line in `SCOPE.md` § 5 means "green when last run", so a fixture edit and a conformance run belong in
the same commit.

**The witness refusal is `-32021`, not a generic error.** SEP-2575 gives the missing-capability refusal its own
code (`MissingRequiredClientCapabilityError`) with the required capabilities in the error data, and the
conformance suite checks for exactly that. `call_tool` now uses it, which also reads better in the article: the
refusal names what was missing.

**CI jobs arrive with their phase, not all at once.** The plan lists eleven jobs as part of phase 0. Nine
of them test things that do not exist until phases 1–6, so the workflow would have been red from the first
commit, which teaches nobody anything and trains everybody to ignore it. `.github/workflows/ci.yml` carries a
header naming which phase adds which job, and each phase adds its own. The list moved by one in each direction:
`conformance` is not a job, per the scope cut that keeps it a manual run, and `demo` is, because a dialogue
that stops completing end to end should fail on the commit that broke it rather than the next time somebody
runs it by hand.

**`make figures` moved from phase 1 to phase 4.** The figure renderer belongs to the `client` binary, alongside
`demo` and the reattach scene: the same place article #1 put its scenes and reports. Phase 1 still produces the
`.stderr` files those figures are rendered from, so nothing about the deliverable changes; only the command that
turns them into SVG arrives later.

**`make contract` was guarded by a `$(wildcard)` test, and is not any more.** `pre-commit` depends on
`contract-check`, and the contract did not exist until phase 2, so rather than ship a `pre-commit` that was
knowingly broken for two phases the target printed what it was waiting for and exited cleanly. It was make's
own file test and not a shell `[ -f ]` because recipes run under whatever shell make found: `sh` under Git
Bash, `cmd` without it, and the shell form fails on the latter. The guard came out when
`contract/booking.dialogue` landed and there was nothing left for it to wait for. Recorded rather than deleted,
because the shell-portability half is the part worth knowing again.

**The generated library sits under `lib/_core/generated/`.** The reference app keeps every generated artefact
there (localizations, assets, pubspec constants) and this one now matches. The move cost the formatter its
old exclusion, which had worked only because `lib/generated` was outside the path list; `dart format` reads
`page_width` and `trailing_commas` from `analysis_options.yaml` and nothing else, so there is no formatter
`exclude` to fall back on. Hence the `// dart format off` marker in the emitter's header, which is a better
answer anyway: the file declares its own status instead of a makefile remembering it on its behalf.

**Observability is `dart:developer`, not a logging package.** The reference app routes controller events into
`package:l` and Sentry; `docs/SCOPE.md` §3.2 allows neither, and a one-screen demo needs neither. `log()` is in
the SDK, shows up in the DevTools timeline, and costs nothing in release. What it buys is that
`handle(..., name: 'submit')` finally goes somewhere, that an error off the main path reaches `AppError`
instead of a console a GUI-subsystem binary does not have, and that `make video` records a window that failed
instead of one that quietly stopped.

**The error boundary is only for start-up.** The reference app wires `FlutterError.onError` and
`PlatformDispatcher.onError` to a logger and shows `AppError` only when `$initializeApp` fails, and that split
turns out to be load-bearing and not incidental: `FlutterError.onError` also carries the survivable errors, an
overflowed row or a missing asset, so a handler that swapped the running app for an error screen on one of
those would turn a cosmetic warning into an outage. An earlier draft here did exactly that. The zone and both
framework hooks now report and nothing else; `main`'s `try` is what shows `AppError`.

**The spacing scale has six steps, not the reference app's four, and holds doubles instead of `EdgeInsets`.**
`ThemePaddings` carries 4, 8, 12, 16, 20 and 24, because those are the values in use and folding them into four
buckets would move about eight sites by 4px. `make video` records those pixels, so a rounding decision is a
design decision and was not made here silently. Most of the spacing in this app is *gaps*, where `SizedBox` and
`Flex.spacing` take a `double`, while the reference app's spacing is almost all insets; so the scale is doubles
with the four inset steps that are used derived from it.
`ThemeDataX.paddings` falls back to `ThemePaddings.scale` instead of asserting: a widget pumped under a bare
`MaterialApp`, which is what a widget test is, should lay out and not throw.

**Flutter 3.44 narrowed `widgets.dart`.** It re-exports `foundation.dart` as `show Brightness, UniqueKey`, so
the reference app's habit of reaching `Diagnosticable` and the `*Property` classes through a `material.dart`
import does not carry over. `AppTheme` imports `package:flutter/foundation.dart` explicitly.

**DCM runs in CI only once a licence reaches it.** `dcm analyze` detects a CI server and refuses to run without
`DCM_CI_KEY` and `DCM_EMAIL`, so the `flutter` job failed on the one step that had never run anywhere but a
developer's machine. `make flutter-check` still runs the whole chain locally; `DCM=0` drops the step, and the
workflow passes that whenever the secrets are absent, so configuring them later turns the rules back on with no
further change. What CI keeps either way is the part that gates correctness rather than style: `pub get`, the
format check, `flutter analyze` with the generated library included, and the tests.
