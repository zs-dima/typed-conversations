// The Dart half of the claim, and the honest limit that comes with it.
//
// Rust rejects an illegal *transition*: transitions consume the session, so
// answering a round twice is a program that does not exist. Dart has no linear
// types and cannot do that. What it can do is reject an *unhandled phase*, and
// that is what these tests are about.
//
// The exhaustiveness guarantee is checked by the analyzer, not by a test: the
// switch expressions below would not compile if the contract grew a phase and
// this file did not. Running them proves the mapping is right; compiling them
// proves the set is complete.

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:test/test.dart';

void main() {
  group('BookingPhase', () {
    // If the contract adds a phase, this switch stops compiling. That is the
    // whole of what Dart contributes, and it is not nothing: every screen in a
    // client that renders a dialogue has one of these.
    String describe(BookingPhase phase) => switch (phase) {
      Idle() => 'not started',
      AwaitingTrip() => 'asking ${phase.form.key}',
      AwaitingParty() => 'asking ${phase.form.key}',
      AwaitingConfirmation() => 'asking ${phase.form.key}',
      Done() => 'booked ${phase.result.bookingRef}',
    };

    test('every phase is describable without a fallback arm', () {
      expect(describe(const Idle()), equals('not started'));
      expect(describe(const AwaitingTrip()), equals('asking trip'));
      expect(describe(const AwaitingParty()), equals('asking party'));
      expect(describe(const AwaitingConfirmation()), equals('asking confirm'));
      expect(
        describe(const Done(Booking(bookingRef: 'BK-6CDA93', quoteCents: 70000))),
        equals('booked BK-6CDA93'),
      );
    });

    test('only the phases a round can end in arrive from a tag', () {
      expect(phaseFromTag('awaiting_trip'), isA<AwaitingTrip>());
      expect(phaseFromTag('awaiting_party'), isA<AwaitingParty>());
      expect(phaseFromTag('awaiting_confirmation'), isA<AwaitingConfirmation>());

      // The opening phase precedes any state and the terminal one returns a
      // result instead, so neither is ever sealed into a requestState. A tag
      // naming one did not come from a round of this dialogue.
      expect(phaseFromTag('idle'), isNull);
      expect(phaseFromTag('done'), isNull);
      expect(phaseFromTag('awaiting_payment'), isNull);
    });

    test('a phase carries the tag it travels under', () {
      expect(const AwaitingTrip().tag, equals('awaiting_trip'));
      expect(phaseFromTag(const AwaitingParty().tag), isA<AwaitingParty>());
    });
  });

  group('forms', () {
    test('each form publishes the schema the contract emitted', () {
      for (final form in [trip, party, confirm]) {
        expect(form.key, isNotEmpty);
        expect(form.message, isNotEmpty);
        expect(form.schema['type'], equals('object'));
      }
    });

    // A `requestedSchema` is a restricted subset: a flat object of primitive
    // properties. The spec never lists the forbidden top-level keys, so the
    // three below are what rmcp and mcp_dart both accept — each SDK permits one
    // the other does not, and `title` is the key that made a strict client
    // refuse the whole request (docs/DEVIATIONS.md).
    //
    // Nothing in this app reads the map — a client receives an elicitation, it
    // never sends one — so this is not about what goes on a wire. It is about
    // the contract meaning the same thing in every language it is compiled
    // into. That makes this map the rendering with no runtime to catch it, and
    // therefore the one that needs a test most.
    //
    // An allowlist, not a list of the keys that once went wrong: naming what
    // may appear is the only form of this that catches the next one. `$schema`
    // is absent for a different reason from `title` — no client refuses it, and
    // mcp_dart in fact allows it — but it never reached a wire either, so
    // emitting it described a request the server does not send.
    test('a form schema carries nothing the elicitation subset forbids', () {
      for (final form in [trip, party, confirm]) {
        expect(
          form.schema.keys.toSet(),
          equals({'type', 'properties', 'required'}),
        );
      }
    });

    test('a declared range reaches the schema as minimum and maximum', () {
      final properties = party.schema['properties']! as Map<String, Object?>;
      final travellers = properties['travellers']! as Map<String, Object?>;
      expect(travellers['minimum'], equals(1));
      expect(travellers['maximum'], equals(9));
    });

    test('a declared enum reaches the schema as a closed list', () {
      final properties = party.schema['properties']! as Map<String, Object?>;
      final cabin = properties['cabin']! as Map<String, Object?>;
      expect(cabin['enum'], equals(['economy', 'business']));
    });
  });

  group('answers', () {
    test('an answer serialises to the content the schema asked for', () {
      const answers = PartyAnswers(travellers: 2, cabin: .business);
      expect(answers.toContent(), equals({'travellers': 2, 'cabin': 'business'}));
    });

    test('an enum round-trips through its wire value', () {
      for (final cabin in Cabin.values) {
        expect(Cabin.fromWire(cabin.wire), equals(cabin));
      }
      expect(Cabin.fromWire('first'), isNull);
    });
  });

  group('RequestState', () {
    // The spec: "Clients MUST NOT inspect, parse, modify, or make any
    // assumptions about the requestState contents." An extension type with no
    // `implements String` puts that in the type rather than in a comment.
    test('reading the value takes a deliberate step', () {
      const state = RequestState('rs1.abc.def');
      expect(state.value, equals('rs1.abc.def'));
      expect(state, equals(const RequestState('rs1.abc.def')));
    });
  });
}
