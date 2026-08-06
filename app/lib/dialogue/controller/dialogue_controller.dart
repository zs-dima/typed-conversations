/// The dialogue controller: app state over the round driver.
///
/// One controller, sequential on purpose: MRTR is one round at a time, and a
/// UI that could fire two rounds concurrently would be lying about the
/// protocol underneath it.
library;

import 'dart:async';

import 'package:booking_app/_core/constant/config.dart';
import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/dialogue/controller/dialogue_state.dart';
import 'package:booking_app/dialogue/data/dialogue_driver.dart';
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:control/control.dart';

/// Builds the driver a round runs over.
///
/// Injected so a test can answer rounds from a script instead of a socket:
/// the state machine and the transport fail in different ways.
typedef DialogueDriverFactory =
    IDialogueDriver Function({
      required String serverUrl,
      required String origin,
      Handoff? handoff,
    });

/// {@template dialogue_controller}
/// The dialogue as the app knows it: which round is being asked, and what
/// happened to the last one.
/// {@endtemplate}
final class DialogueController extends StateController<DialogueState> with SequentialControllerHandler {
  /// {@macro dialogue_controller}
  DialogueController({
    this.defaultServerUrl = kDefaultServerUrl,
    DialogueDriverFactory driverFactory = _liveDriver,
    // A named parameter cannot be private, so the field is assigned instead.
    // ignore: prefer_initializing_formals
  }) : _driverFactory = driverFactory,
       super(initialState: const DialogueIdle());

  final DialogueDriverFactory _driverFactory;

  IDialogueDriver? _driver;

  /// The endpoint this app was launched against, pre-filled into both cards.
  ///
  /// Configuration rather than view state: building a driver against an
  /// endpoint is this controller's job, and the cards only need somewhere to
  /// read the default from.
  final String defaultServerUrl;

  void start({required String serverUrl, required String origin}) => handle(
    () async {
      setState(const DialogueBusy('Opening the dialogue…'));
      final driver = _driverFactory(serverUrl: serverUrl, origin: origin);
      await _swap(driver);
      _apply(await driver.open());
    },
    error: _abandon,
    name: 'start',
  );

  /// Continues a dialogue this device never started.
  void restore({required String serverUrl, required Handoff handoff}) => handle(
    () async {
      setState(const DialogueBusy('Resuming from the carried state…'));
      final driver = _driverFactory(
        serverUrl: serverUrl,
        origin: handoff.origin,
        handoff: handoff,
      );
      await _swap(driver);
      // A retry with no answers: the server re-asks whatever round the
      // state names, which is exactly how this device learns where it is.
      _apply(await driver.open());
    },
    error: _abandon,
    name: 'restore',
  );

  /// Answers the current round with typed answers' wire content.
  void submit(Map<String, Object?> content) => handle(
    () async {
      final driver = _requireDriver();
      setState(const DialogueBusy('Sending the answers…'));
      _apply(await driver.answer(content));
    },
    error: _abandon,
    name: 'submit',
  );

  /// Declines the round; the server asks it again rather than failing.
  void decline() => handle(
    () async {
      final driver = _requireDriver();
      setState(const DialogueBusy('Declining…'));
      _apply(await driver.decline());
    },
    error: _abandon,
    name: 'decline',
  );

  /// Parks the dialogue in a string and shows it.
  void saveAndShow() => handle(
    () async {
      final handoff = _driver?.save();
      if (handoff == null) {
        setState(const DialogueIdle(error: 'Nothing to save yet.'));
        return;
      }
      setState(DialogueSaved(handoff));
    },
    error: _abandon,
    name: 'saveAndShow',
  );

  void reset() => handle(
    () async {
      await _driver?.close();
      _driver = null;
      setState(const DialogueIdle());
    },
    name: 'reset',
  );

  @override
  void dispose() {
    // Not awaited, because `dispose` cannot be: the transport is dropped and
    // the socket closes behind us.
    unawaited(_driver?.close() ?? Future<void>.value());
    super.dispose();
  }

  static IDialogueDriver _liveDriver({
    required String serverUrl,
    required String origin,
    Handoff? handoff,
  }) => handoff == null
      ? DialogueDriver(serverUrl: serverUrl, origin: origin)
      : DialogueDriver.restored(serverUrl: serverUrl, handoff: handoff);

  /// Maps the `inputRequests` key back to the generated phase.
  ///
  /// The keys are the contract's form keys, and each sealable phase carries
  /// its form, so the mapping is a lookup over generated data, not a second
  /// list to keep in step.
  static BookingPhase? _phaseForKey(String key) =>
      const <BookingPhase>[
            AwaitingTrip(),
            AwaitingParty(),
            AwaitingConfirmation(),
          ]
          .where(
            (phase) => switch (phase) {
              AwaitingTrip(:final form) ||
              AwaitingParty(:final form) ||
              AwaitingConfirmation(:final form) => form.key == key,
              Idle() || Done() => false,
            },
          )
          .firstOrNull;

  /// Turns a round's outcome into the state the screen renders.
  void _apply(RoundOutcome outcome) {
    switch (outcome) {
      case RoundAsked(:final key, :final reasked):
        final phase = _phaseForKey(key);
        if (phase == null) {
          setState(
            DialogueIdle(
              error: 'The server asked "$key", which this dialogue does not have.',
            ),
          );
          return;
        }
        setState(
          DialogueAsking(
            phase: phase,
            retryReason: reasked ? 'The server asked this round again.' : null,
          ),
        );

      case RoundBooked(:final booking):
        setState(DialogueDone(booking));
    }
  }

  /// The one way a round ends badly: drop the transport, and say why.
  ///
  /// The driver goes with it because a round that threw leaves the dialogue
  /// mid-flight, and the honest offer is a fresh start rather than a connection
  /// whose position nobody knows.
  Future<void> _abandon(Object error, StackTrace stackTrace) async {
    await _driver?.close();
    _driver = null;
    setState(DialogueIdle(error: '$error'));
  }

  Future<void> _swap(IDialogueDriver next) async {
    await _driver?.close();
    _driver = next;
    await next.connect();
  }

  IDialogueDriver _requireDriver() {
    final driver = _driver;
    if (driver == null) {
      throw StateError('no dialogue in progress');
    }
    return driver;
  }
}
