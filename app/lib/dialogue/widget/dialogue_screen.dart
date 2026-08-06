/// The one screen, switching on the app state and, inside the asking state,
/// switching exhaustively on the generated phase.
///
/// That inner switch is the Dart half of the article's claim, live: it has no
/// fallback arm, so a contract that grows a phase stops this file compiling
/// at analysis time. Rust rejects the illegal move; Dart rejects the
/// unhandled case.
library;

import 'package:booking_app/_core/constant/config.dart';
import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/_core/theme/extension/theme_paddings.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/dialogue/controller/dialogue_controller.dart';
import 'package:booking_app/dialogue/controller/dialogue_state.dart';
import 'package:booking_app/dialogue/dialogue_scope.dart';
import 'package:booking_app/dialogue/widget/confirm_form.dart';
import 'package:booking_app/dialogue/widget/connect_card.dart';
import 'package:booking_app/dialogue/widget/party_form.dart';
import 'package:booking_app/dialogue/widget/trip_form.dart';
import 'package:booking_app/handoff/widget/restore_entry.dart';
import 'package:booking_app/handoff/widget/saved_view.dart';
import 'package:control/control.dart';
import 'package:flutter/material.dart';

/// {@template dialogue_screen}
/// The booking dialogue, one round at a time.
/// {@endtemplate}
class DialogueScreen extends StatelessWidget {
  /// {@macro dialogue_screen}
  const DialogueScreen({super.key});

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text(kAppName)),
    // No `controller:`: `StateConsumer` takes it from the enclosing
    // `ControllerScope`, which is the app's one subscription point.
    body: StateConsumer<DialogueController, DialogueState>(
      builder: (context, state, _) => _DialogueScreen$Stage(state: state),
    ),
  );
}

/// One round crossfading into the next, with the in-flight one held still.
///
/// A round against a local server is over in milliseconds, so replacing the
/// screen with a spinner produces a flash rather than feedback. Instead the
/// answered form stays exactly where it was, goes quiet, and grows a thread of
/// progress along the top; the next form arrives when the server has actually
/// answered. What the screen shows is the round the dialogue is really in.
class _DialogueScreen$Stage extends StatefulWidget {
  const _DialogueScreen$Stage({required this.state});

  final DialogueState state;

  @override
  State<_DialogueScreen$Stage> createState() => _DialogueScreen$StageState();
}

class _DialogueScreen$StageState extends State<_DialogueScreen$Stage> {
  /// The last state that had something to show, held on to while a round is
  /// in flight, so a `DialogueBusy` never blanks the screen.
  late DialogueState _resting = widget.state;

  /// What tells one screen from the next. Two asking states of different
  /// phases are different screens; two of the same phase are the same one.
  static String _sceneOf(DialogueState state) => switch (state) {
    DialogueIdle() => 'idle',
    DialogueBusy() => 'busy',
    DialogueAsking(:final phase) => 'asking:${phase.tag}',
    DialogueSaved() => 'saved',
    DialogueDone() => 'done',
  };

  // A method, not a widget class: the switch reads as the article's claim only
  // while every arm sits together in one expression.
  Widget _scene(DialogueState state) => switch (state) {
    DialogueIdle(:final error) => _DialogueScreen$Connect(error: error),
    // Only reachable before the first round: nothing rested to hold yet.
    DialogueBusy(:final message) => _DialogueScreen$Busy(message: message),
    DialogueAsking(:final phase, :final retryReason) => _DialogueScreen$Asking(
      phase: phase,
      retryReason: retryReason,
    ),
    DialogueSaved(:final handoff) => SavedView(handoff: handoff),
    DialogueDone(:final booking) => _DialogueScreen$Booked(booking: booking),
  };

  @override
  void didUpdateWidget(_DialogueScreen$Stage old) {
    super.didUpdateWidget(old);
    if (widget.state is! DialogueBusy) _resting = widget.state;
  }

  @override
  Widget build(BuildContext context) {
    final busy = widget.state is DialogueBusy;
    final showing = busy ? _resting : widget.state;

    return Column(
      children: [
        SizedBox(
          height: 3,
          child: busy ? const LinearProgressIndicator(minHeight: 3) : null,
        ),
        Expanded(
          child: AnimatedSwitcher(
            duration: const Duration(milliseconds: 320),
            switchInCurve: Curves.easeOutCubic,
            switchOutCurve: Curves.easeInCubic,
            // The default layout centres each child, so a form drifts to the
            // middle for the transition and snaps back. Expanding gives the
            // outgoing and incoming screens the size they will rest at.
            layoutBuilder: (current, previous) => Stack(fit: .expand, children: [...previous, ?current]),
            transitionBuilder: (child, animation) => FadeTransition(
              opacity: animation,
              child: SlideTransition(
                position: Tween(
                  begin: const Offset(0, 0.03),
                  end: Offset.zero,
                ).animate(animation),
                child: child,
              ),
            ),
            child: KeyedSubtree(
              key: ValueKey(_sceneOf(showing)),
              // Nothing is clickable while a round is in flight: the form on
              // screen has already been answered.
              child: IgnorePointer(
                ignoring: busy,
                child: AnimatedOpacity(
                  duration: const Duration(milliseconds: 200),
                  opacity: busy ? 0.55 : 1,
                  // A column, not the whole window: a text field half a wide
                  // monitor across is unreadable, doubly so in a recording.
                  child: Align(
                    alignment: .topCenter,
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: kMaxContentWidth),
                      // ignore: avoid-returning-widgets
                      child: _scene(showing),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _DialogueScreen$Asking extends StatelessWidget {
  const _DialogueScreen$Asking({required this.phase, required this.retryReason});

  final BookingPhase phase;
  final String? retryReason;

  @override
  Widget build(BuildContext context) {
    final dialogue = context.dialogue;
    // No fallback arm, on purpose: every phase of the contract is handled
    // here or this file does not compile.
    final form = switch (phase) {
      Idle() => const Text('Nothing has been asked yet.'),
      AwaitingTrip() => TripForm(
        onSubmit: (answers) => dialogue.submit(answers.toContent()),
        onDecline: dialogue.decline,
      ),
      AwaitingParty() => PartyForm(
        onSubmit: (answers) => dialogue.submit(answers.toContent()),
        onDecline: dialogue.decline,
      ),
      AwaitingConfirmation() => ConfirmForm(
        onSubmit: (answers) => dialogue.submit(answers.toContent()),
        onDecline: dialogue.decline,
      ),
      Done(:final result) => Text('Booked ${result.bookingRef}.'),
    };

    return SingleChildScrollView(
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          if (retryReason != null)
            MaterialBanner(
              key: const ValueKey('reasked'),
              content: Text(retryReason!),
              actions: const [SizedBox.shrink()],
            ),
          form,
          Padding(
            padding: .symmetric(horizontal: context.paddings.large),
            child: OutlinedButton.icon(
              key: DemoControls.saveHandoff,
              onPressed: dialogue.saveAndShow,
              icon: const Icon(Icons.qr_code_2),
              label: const Text('Save & continue elsewhere'),
            ),
          ),
        ],
      ),
    );
  }
}

class _DialogueScreen$Busy extends StatelessWidget {
  const _DialogueScreen$Busy({required this.message});

  final String message;

  @override
  Widget build(BuildContext context) => Center(
    child: Column(
      mainAxisSize: .min,
      spacing: context.paddings.large,
      children: [const CircularProgressIndicator(), Text(message)],
    ),
  );
}

class _DialogueScreen$Booked extends StatelessWidget {
  const _DialogueScreen$Booked({required this.booking});

  final Booking booking;

  @override
  Widget build(BuildContext context) {
    final cents = booking.quoteCents;
    // Top of the column, where the form it replaces stood, not the middle.
    return SingleChildScrollView(
      child: Card(
        margin: context.paddings.allLarge,
        child: Padding(
          padding: context.paddings.allHuge,
          child: Column(
            mainAxisSize: .min,
            children: [
              const Icon(Icons.check_circle_outline, size: 48),
              SizedBox(height: context.paddings.medium),
              Text(
                booking.bookingRef,
                key: const ValueKey('bookingRef'),
                style: Theme.of(context).textTheme.headlineMedium,
              ),
              SizedBox(height: context.paddings.tiny),
              Text('${cents ~/ 100}.${(cents % 100).toString().padLeft(2, '0')}'),
              SizedBox(height: context.paddings.small),
              const Text(
                'Booked at the figure that was agreed, read out of the '
                'carried state, never recomputed.',
                textAlign: .center,
              ),
              SizedBox(height: context.paddings.large),
              TextButton(
                onPressed: context.dialogue.reset,
                child: const Text('Book another'),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// The connect card plus the restore entry, shown when nothing is running.
class _DialogueScreen$Connect extends StatelessWidget {
  const _DialogueScreen$Connect({required this.error});

  final String? error;

  @override
  // A handful of heterogeneous children that size themselves; a `ListView`
  // would lay them out lazily against a viewport they never fill.
  // ignore: prefer-using-list-view
  Widget build(BuildContext context) => SingleChildScrollView(
    child: Column(
      children: [
        if (error != null)
          MaterialBanner(
            key: const ValueKey('error'),
            content: Text(error!),
            actions: const [SizedBox.shrink()],
          ),
        const ConnectCard(),
        const RestoreEntry(),
      ],
    ),
  );
}
