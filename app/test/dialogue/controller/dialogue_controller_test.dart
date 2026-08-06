// The state machine, without a socket under it.
//
// A round that never arrives is the transport's problem; a round that lands in
// the wrong phase is this file's. `IDialogueDriver` is the seam that tells them
// apart: a fake answering from a script, one line of setup per outcome.

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/dialogue/controller/dialogue_controller.dart';
import 'package:booking_app/dialogue/controller/dialogue_state.dart';
import 'package:booking_app/dialogue/data/dialogue_driver.dart';
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:flutter_test/flutter_test.dart';

/// Answers rounds from a script and records what it was asked to do.
final class _FakeDialogueDriver implements IDialogueDriver {
  _FakeDialogueDriver(this._outcomes, {this.handoff});

  final List<RoundOutcome> _outcomes;
  final Handoff? handoff;

  final answered = <Map<String, Object?>>[];
  int declines = 0;
  int closes = 0;

  /// Thrown instead of answering, once set.
  Object? failure;

  @override
  Future<void> connect() async {}

  @override
  Future<RoundOutcome> open() async => _next();

  @override
  Future<RoundOutcome> answer(Map<String, Object?> content) async {
    answered.add(content);
    return _next();
  }

  @override
  Future<RoundOutcome> decline() async {
    declines++;
    return _next();
  }

  @override
  Handoff? save() => handoff;

  @override
  Future<void> close() async => closes++;

  RoundOutcome _next() {
    final failure = this.failure;
    // `Error.throwWithStackTrace`, not `throw`: the transport may throw a plain
    // `Object`, and a bare `throw` of one is a lint.
    if (failure != null) Error.throwWithStackTrace(failure, .current);
    return _outcomes.removeAt(0);
  }
}

/// A controller wired to [driver] and nothing else.
DialogueController _controllerOver(_FakeDialogueDriver driver) => .new(
  driverFactory: ({required serverUrl, required origin, handoff}) => driver,
);

/// `handle` queues the round on a microtask; let it drain.
Future<void> _settle() => Future<void>.delayed(.zero);

void main() {
  group('a round that asks', () {
    test('lands on the phase the contract gives that key', () async {
      final driver = _FakeDialogueDriver([
        const RoundAsked(key: 'trip', reasked: false),
      ]);
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();

      final state = controller.state;
      expect(state, isA<DialogueAsking>());
      expect((state as DialogueAsking).phase, isA<AwaitingTrip>());
      expect(state.retryReason, isNull);
    });

    test('shows a reason when the server asks the same round again', () async {
      final driver = _FakeDialogueDriver([
        const RoundAsked(key: 'party', reasked: true),
      ]);
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();

      final state = controller.state as DialogueAsking;
      expect(state.phase, isA<AwaitingParty>());
      expect(state.retryReason, isNotNull);
    });

    test('refuses a key the contract does not have', () async {
      final driver = _FakeDialogueDriver([
        const RoundAsked(key: 'payment', reasked: false),
      ]);
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();

      final state = controller.state;
      expect(state, isA<DialogueIdle>());
      expect((state as DialogueIdle).error, contains('payment'));
    });
  });

  group('answering', () {
    test('sends the content and carries the dialogue to the booking', () async {
      final driver = _FakeDialogueDriver([
        const RoundAsked(key: 'trip', reasked: false),
        const RoundBooked(Booking(bookingRef: 'BK-1', quoteCents: 42000)),
      ]);
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();
      controller.submit(const TripAnswers(destination: 'LIS', dates: 'x/y').toContent());
      await _settle();

      expect(driver.answered.single, equals({'destination': 'LIS', 'dates': 'x/y'}));
      final state = controller.state;
      expect(state, isA<DialogueDone>());
      expect((state as DialogueDone).booking.bookingRef, equals('BK-1'));
    });

    test('a decline is a round of its own, not a failure', () async {
      final driver = _FakeDialogueDriver([
        const RoundAsked(key: 'trip', reasked: false),
        const RoundAsked(key: 'trip', reasked: true),
      ]);
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();
      controller.decline();
      await _settle();

      expect(driver.declines, equals(1));
      expect((controller.state as DialogueAsking).retryReason, isNotNull);
    });
  });

  group('a round that throws', () {
    test('drops the transport rather than leaving it mid-flight', () async {
      final driver = _FakeDialogueDriver([])..failure = StateError('no route to host');
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();

      final state = controller.state;
      expect(state, isA<DialogueIdle>());
      expect((state as DialogueIdle).error, contains('no route to host'));
      expect(driver.closes, greaterThan(0));
    });

    test('leaves no driver behind, so the next answer has nothing to answer', () async {
      final driver = _FakeDialogueDriver([])..failure = StateError('boom');
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();
      controller.submit(const <String, Object?>{});
      await _settle();

      expect((controller.state as DialogueIdle).error, contains('no dialogue in progress'));
    });
  });

  group('saving', () {
    test('parks the dialogue when the driver has state to give', () async {
      const handoff = Handoff(origin: 'TLL', state: RequestState('opaque'));
      final driver = _FakeDialogueDriver(
        [
          const RoundAsked(key: 'trip', reasked: false),
        ],
        handoff: handoff,
      );
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.start(serverUrl: 'http://localhost/mcp', origin: 'TLL');
      await _settle();
      controller.saveAndShow();
      await _settle();

      expect((controller.state as DialogueSaved).handoff.origin, equals('TLL'));
    });

    test('says so when there is nothing to save yet', () async {
      final driver = _FakeDialogueDriver([]);
      final controller = _controllerOver(driver);
      addTearDown(controller.dispose);

      controller.saveAndShow();
      await _settle();

      expect((controller.state as DialogueIdle).error, equals('Nothing to save yet.'));
    });
  });
}
