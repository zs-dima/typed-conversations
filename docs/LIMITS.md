# Limits

What this repository does **not** catch. Written early, on purpose: a demonstration that only lists its wins is
not a demonstration.

Each section was filled in once the code it describes existed, and every claim here that can be checked is
checked: a limit nobody tests is a limit nobody has confirmed. A section that opens with **Checked by** names
the test; four of them name nothing and say why, which is the honest answer when the limit is a property of the
design rather than a behaviour a test could provoke.

---

## A state can be presented more than once

**Checked by** `crates/dialogue/tests/across_the_wire.rs::an_earlier_round_presented_again_forks_the_dialogue`.

The seal binds a `requestState` to a principal, a method, a tool and a digest of the call's arguments, and stamps
it with an expiry. MRTR Server Requirement 5 asks for exactly those, and then says plainly what they do not buy
(the warning is in the shipped 2026-07-28 specification, and reads the same in SEP-2322):

> "Note that these measures bound the replay window and prevent cross-user and cross-request reuse, but do not by
> themselves guarantee single-use. Servers for which a given `requestState` must be consumed at most once (e.g.,
> one-time redemptions) **MUST** enforce that invariant server-side."

This demo does not enforce it. A client that keeps the state it was handed after round one can present it twice
and drive the dialogue down two branches, ending in two valid bookings at two different prices. The types have
nothing to say about this: both branches are legal dialogues, and each one is legal *in the same way*.

The expiry bounds one token, not one dialogue. Every round the server serves issues a fresh `requestState`
stamped with a fresh TTL, including the re-ask path, so a client that keeps answering keeps the dialogue alive
indefinitely. That is what the spec asks for — the alternative is a deadline the traveller cannot see — but it
means the TTL bounds how long a *captured* state stays useful, and nothing else.

Enforcing at-most-once needs a nonce store, which is the session store part 1 measured, arriving through the
back door. That trade is the subject of part 1 and is not re-argued here; what matters for part 2 is that
typestate is orthogonal to it. **Session types constrain the shape of a conversation, not how many times it
happens.**

## One runtime check always remains

**Checked by** the tests in `crates/dialogue/tests/seal.rs`: tampering, a foreign key, a foreign principal, a
different call, junk that was never sealed, and a well-formed envelope naming a phase no round can end in.

The claim of this repository is not "no runtime checks". The wire is bytes, and bytes are not typed. The claim is
narrower and stronger:

- there is **one** such check, in `resume`;
- it is a cryptographic verification, so it fails closed rather than degrading;
- it returns a sum type, so the compiler forces every caller to handle every phase it can produce.

Everything after that boundary is typed. Everything before it is untrusted. What the type system contributes is
that the boundary is *one place* rather than every place the phase happens to be read.

## The capability witness is coarser than the requirement it enforces

**Checked by** `crates/dialogue/src/wire.rs::the_witness_exists_exactly_when_the_client_declared_elicitation`,
which is the whole of what it proves.

Server Requirement 7 is *"MUST NOT send an `inputRequests` that the client has not declared support for"*, and a
`Capability<Elicitation>` is a type-level proof of exactly that sentence and no more. Elicitation has modes (a
client may declare form, or URL, or both) and the witness does not distinguish them. A client that declared
only URL mode would satisfy the type and still be sent a form.

This dialogue asks only form elicitations, and a client that declares elicitation at all is taken at its word
about the mode. The narrower witness, `Capability<FormElicitation>`, is expressible and is not here, because a
type that proves a finer property than the code needs is a type nobody reads twice. The boundary is worth
stating instead of blurring: **the witness proves a capability was declared, not that the particular request
fits inside it.**

## The witness guards a builder, not a process

**Checked by** nothing, because the counter-example is in this repository: `crates/server/src/fixtures.rs`.

`AskForm::request` is the only way to build an `inputRequests` entry *from the contract*, and it cannot be
called without the witness. It is not the only way to build one at all. `InputRequest::Elicitation` is an
`rmcp` type with a public constructor, and the conformance fixtures use it directly, behind
`--conformance-fixtures` and ahead of the handler's own capability gate. A type-level proof is a property of a
call site, not of a binary; nothing in Rust stops the next function from reaching past it to the SDK.

That is the general shape of the claim, and it is worth stating plainly because it is easy to over-read:
**a capability witness makes the checked path the convenient one, not the only one.** What it buys is that the
unchecked path has to be written on purpose — the compiler will not let anyone reach it by forgetting.

## What the binding buys is bounded by the principal it binds to

**Checked by** `crates/server/tests/rounds.rs::one_callers_state_is_useless_to_another`, which passes a second
principal by hand, because nothing in this demo can produce one.

Server Requirement 5 asks for the authenticated principal inside the integrity-protected payload, and
`Binding::new` takes one. This demo has no authentication, so the only value it is ever called with is
`ANONYMOUS` (`crates/server/src/principal.rs`). The consequence is worth drawing rather than leaving implicit:
with a constant principal, the only per-call entropy in the binding is the digest of the arguments, so every
dialogue opened with the same arguments shares one binding, and one caller's `requestState` opens against
another caller's request. **The cross-user half of the binding is shape here, not protection.** It starts
working the day a principal is real, and the one call site that has to change is already the one place the
binding is composed.

The binding also carries no per-dialogue nonce, which the section above describes in the narrow case: a state
presented twice forks *its own* dialogue. The wider case is the same mechanism, and is not separately
defended: round three of one dialogue verifies inside a concurrent dialogue that was opened with the same
arguments, because the two are the same tuple as far as the seal is concerned. Both want the nonce store that
section already names, and both are the reason this repository says the seal bounds replay rather than
preventing it.

## The types do not check semantics

**Checked by** nothing, because there is nothing to check.

`TripAnswers { destination: "LIS", dates: "2026-09-01/2026-09-08" }` type-checks whether or not the traveller
ever said Lisbon, whether those dates are in the past, and whether that route exists. A phase says *what kind of
message may arrive now*. It says nothing about whether the message is true.

This is the boundary between session types and every other kind of validation, and it does not move: the
elicitation schema constrains shape, the phase constrains order, and the content is somebody else's problem.

## The phase graph is finite and known in advance

**Checked by** nothing, because this is the shape of the contract language rather than a behaviour: a test for
it would assert that the parser has no syntax for something, which is what reading `GRAMMAR` already shows.

The contract describes a fixed set of phases and the edges between them, including the back edge from
confirmation to the first round. That is enough for a dialogue whose shape is decided before it starts, and it is
what most tool calls are.

It is not enough for a dialogue whose shape is decided while it runs: a server that asks a variable number of
follow-up questions, or picks the next round from a model's output. Those are expressible as a self-loop that
carries a counter, which type-checks and proves almost nothing.

Full session types also cover multiparty protocols, branching chosen by a participant, and delegation. This is a
single client and a single server, and the comparison with `ferrite-session`, `rumpsteak` and NEST belongs in the
article rather than in a claim here.

## Dart rejects an unhandled phase, not an illegal move

**Checked by** `app/test/_core/generated/phases_test.dart`, and by the analyzer that runs over it.

Dart has no linear types. Nothing in the generated Dart stops a value being used twice, so the Rust guarantee
that an illegal *transition* does not compile has no Dart equivalent, and pretending otherwise would be the
one dishonest sentence in this repository.

What Dart does give is exhaustiveness over a sealed hierarchy. A `switch` over `BookingPhase` with no fallback
arm compiles only while it covers every phase, so a contract that grows one breaks every incomplete switch in
the client at analysis time.

Over *phases*, and there the sentence stops. The contract's branch — `Confirmed { Booked: Done, Amend:
AwaitingTrip }` — becomes `Confirmed` and `ConfirmedDecision` in Rust and becomes nothing at all in Dart, which
is emitted phases and messages and no edges. So where the back edge *goes* survives in the Flutter client as a
button label and a comment, and repointing `Amend` at another phase would move every Rust caller and leave the
app quietly describing an edge the contract no longer has. Adding a phase breaks an incomplete switch; moving
an edge does not, because there is nothing in the generated Dart for it to break. The same fallback arm caveat
applies in Rust, incidentally: `Resumed` is an ordinary enum, so `_ => {}` compiles there too. What the type
system buys in both languages is that opting out is visible, not that it is impossible.

That is the *language*, not this project's configuration, and the difference is worth stating because it is
the stronger claim: `non_exhaustive_switch_expression` and `non_exhaustive_switch_statement` are both already
errors under a stock Dart 3.12 with no options file at all. `analysis_options.yaml` names them anyway, which
pins the severity against a future default rather than raising it from a warning. Nothing here has to be
remembered or enabled for the guarantee to hold.

What *is* this project's doing is that the generated library is not excluded from analysis: a generated file
nobody analyses is a generated file nobody has compiled.

So the two halves make different guarantees, and the article says which is which rather than averaging them:
**Rust rejects the illegal move; Dart rejects the unhandled case.**

## The seal is integrity, not confidentiality

**Checked by** nothing directly, though `crates/dialogue/tests/seal.rs::the_expiry_is_under_the_tag_and_not_beside_it`
takes the envelope apart to reach the expiry bytes, which is the same fact from the other side: a test can read
the payload, so anyone can.

The payload is signed, not encrypted, and base64url is not a disguise: anything put into a `requestState` is
readable by the client and by anything the client's traffic passes through. Nothing secret goes in the envelope.
The demo carries a destination, some dates, a party size and a price, all of which the traveller supplied.
