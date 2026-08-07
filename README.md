# typed-conversations

[![CI](https://github.com/zs-dima/typed-conversations/actions/workflows/ci.yml/badge.svg)](https://github.com/zs-dima/typed-conversations/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
![MSRV 1.97](https://img.shields.io/badge/MSRV-1.97-orange)
![rmcp 3.1.1](https://img.shields.io/badge/rmcp-3.1.1-blue)
![MCP 2026-07-28](https://img.shields.io/badge/MCP-2026--07--28-brightgreen)

Companion demo for **[Typed Conversations: Make Illegal Agent Dialogues Unrepresentable](https://dmitrii.app/typed-conversations-make-illegal-agent-dialogues-unrepresentable/)** — every figure in it is reproducible from this tree ([mirror on Medium](https://zs-dima.medium.com/typed-conversations-make-illegal-agent-dialogues-unrepresentable-7f255e19bbe8)). Part 2 of the *Typed Agents* series, after [sessions-vs-continuations](https://github.com/zs-dima/sessions-vs-continuations).

**MCP types every message it carries. What types the order they arrive in?**

Under MRTR (SEP-2322) the phase of a dialogue lives inside `requestState`, an opaque blob the spec leaves to the server. The same revision removed the one protocol-level correlation identifier there was — `elicitationId`, on URL mode elicitation requests — telling servers to *"encode their own identifier in `requestState`"* instead. So the phase is a string, checked at runtime if the server remembers to check.

Here it is a type. One contract file describes the phase graph; code generation turns it into Rust typestate, Dart sealed classes, and the JSON Schema the server publishes. Answering the wrong round does not produce an error to catch. It produces a program that does not compile.

## Quick start

Rust 1.97 and nothing else — `rust-toolchain.toml` pins it, so rustup fetches the right one rather than
leaving the committed compiler output to the version a machine happens to have. `make conformance` also wants
node on `PATH`; the Flutter client and `make video` want the Flutter SDK (3.44.6 in CI, Dart `^3.12`), and the
recording wants ffmpeg. `make dev-tools` installs the Rust side.

```bash
make demo
```

One full booking dialogue over MCP MRTR, server and client, no docker, under a minute:

```text
── book_trip ────────────────────────────────────────────────────
  trip: Where are you going, and when?
  trip: {"dates":"2026-09-01/2026-09-08","destination":"LIS"}
  party: Who is travelling?
  party: {"cabin":"economy","travellers":2}
  confirm: Shall we book it?
  confirm: {"confirm":true}

  booked        BK-6CDA93 for 700.00
```

```bash
make ui              # the dialogues that must not compile, and don't
make scene-reattach  # a dialogue continued by another process, on another instance
make contract-check  # regenerate the Dart and the schemas; the diff must be empty
make conformance     # the official MRTR scenarios, over Streamable HTTP

# The same dialogue with a face on it: the server over HTTP, then the app.
# The server has no default signing key, on purpose: a caller who can seal a
# requestState names the phase and the price, so there is nothing safe to ship.
# This target passes --ephemeral-key, which generates one for that process;
# export TC_STATE_KEY instead and it is used, which is what two instances that
# have to continue each other's dialogues need.
make run-http
cd app && flutter run -d windows

# Decline the quote once, and watch the dialogue walk the contract's back edge:
cargo run -p client -- demo --amend
# Refuse a form once, and watch the server ask the same round again:
cargo run -p client -- demo --refuse
```

## What it proves

| Artefact | Produced by | Shows |
|---|---|---|
| `crates/illegal-dialogues/dialogues/*.stderr` | `make ui` | eight illegal dialogues, each rejected by the compiler with a readable message |
| `docs/figures/*.svg` | `make figures` | those diagnostics as the article's illustrations, re-rendered and diffed in CI |
| `contract/generated/`, `app/lib/_core/generated/` | `make contract-check` | one contract, three languages, no drift: CI fails if regeneration is not a no-op |
| the reattach scene | `make scene-reattach` | two processes, two server instances, one booking, carried by an opaque string whose size the scene prints |
| `crates/dialogue/tests/across_the_wire.rs` | `make test` | a dialogue sealed and resumed between every round reaches the same booking as one held in memory |
| conformance report | `make conformance` | the server against the official MRTR scenarios, over Streamable HTTP, with everything out of scope named in a committed baseline |
| `docs/media/reattach.mp4` | `make video` | two app windows, one QR, one booking: the second window reads the dialogue off the first one's screen and finishes it. Scripted, so the recording is a test and not a performance. Rendered locally, not committed; the article carries it |

## The documents

| Document | What is in it |
|---|---|
| [docs/CONTRACT.md](docs/CONTRACT.md) | the contract language, its grammar, and what each generated output guarantees |
| [docs/LIMITS.md](docs/LIMITS.md) | what the types do **not** catch, stated plainly |
| [docs/SCOPE.md](docs/SCOPE.md) | the engineering scope and the verified upstream facts behind it |
| [docs/DEVIATIONS.md](docs/DEVIATIONS.md) | where the implementation departs from the plan, and why |

## How it is put together

```text
contract/booking.dialogue      the single source of truth
crates/dialogue-codegen        the contract compiler: one file into three languages
crates/dialogue                the dialogue whose phase is a type
crates/server                  one MCP MRTR server that cannot answer out of phase
crates/client                  the dialogue driver, and the one that resumes from disk
crates/illegal-dialogues       dialogues that must not compile
app                            the Dart half: the generated sealed classes, and the Flutter app that books over them
```

## Notes on re-recording the compiler output

The committed `.stderr` files depend on the **rustc version**, not on the platform: trybuild normalises paths, so
the same toolchain produces the same bytes on Windows, Linux and macOS. That is what `rust-toolchain.toml` is
for: rustup honours it, so `make ui` compares against the compiler the figures were rendered on rather than
against whatever stable a machine happens to have. Re-record with `make ui-accept` and read the diff. A
`.stderr` change with no matching source change means rustc reworded a diagnostic, which is worth knowing and
worth saying in the commit message.

`make scene-reattach` runs two OS processes that meet only in a file: no sockets are opened, the transport is an
in-process duplex on both ends. It runs anywhere Rust does, as do `make demo`, `make ui` and `make contract`.

Two things are Windows-only, and say so where they are implemented: reading a QR code off the desktop
(`app/lib/handoff/data/screen_capture.dart`, a Win32 capture) and `make video`, which records
through ffmpeg's `gdigrab`. On a phone the same handoff arrives through the camera instead; everywhere else the
app takes it pasted as text.

## Scope

This is a demonstration, not a library. It models a finite phase graph with a back edge, not full session types: no multiparty dialogues, no branching by participant, no delegation. It measures nothing; Part 1 did the measuring.

## Licence

MIT, see [LICENSE](LICENSE).
