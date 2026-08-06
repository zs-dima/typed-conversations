/// What the app knows about the dialogue, as a sealed hierarchy of its own.
///
/// Not to be confused with the server's `DialogState`: that one travels
/// sealed inside `requestState` and this app never sees it. This is the
/// client's honest knowledge, which is nothing but "which round am I being
/// asked", carried as the generated [BookingPhase].
library;

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:meta/meta.dart';

@immutable
sealed class DialogueState {
  const DialogueState();
}

/// Nothing started; the connect form is showing.
final class DialogueIdle extends DialogueState {
  const DialogueIdle({this.error});

  /// Why the previous attempt ended, if it did.
  final String? error;
}

/// A round is in flight.
final class DialogueBusy extends DialogueState {
  const DialogueBusy(this.message);

  final String message;
}

/// The server asked a round, and the phase says which form to show.
///
/// The phase is the generated sealed class: rendering this state takes an
/// exhaustive switch, and a contract that grows a phase breaks that switch at
/// analysis time. That is the Dart half of the guarantee, in a real screen.
final class DialogueAsking extends DialogueState {
  const DialogueAsking({required this.phase, this.retryReason});

  final BookingPhase phase;

  /// Set when the server asked the same round again (a decline, or answers
  /// it could not accept): the spec's re-ask path, visible in the UI.
  final String? retryReason;
}

/// The dialogue is parked in a string: show it as a QR and as text.
final class DialogueSaved extends DialogueState {
  const DialogueSaved(this.handoff);

  final Handoff handoff;
}

/// Booked.
final class DialogueDone extends DialogueState {
  const DialogueDone(this.booking);

  final Booking booking;
}
