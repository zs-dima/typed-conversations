/// The `Confirm` form: book it, amend it, or decline.
library;

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/dialogue/widget/form_card.dart';
import 'package:flutter/material.dart';

/// {@template confirm_form}
/// Asks the contract's `confirm` round and answers it as [ConfirmAnswers].
/// {@endtemplate}
class ConfirmForm extends StatelessWidget {
  /// {@macro confirm_form}
  const ConfirmForm({
    required this.onSubmit,
    required this.onDecline,
    super.key,
  });

  final ValueChanged<ConfirmAnswers> onSubmit;
  final VoidCallback onDecline;

  @override
  Widget build(BuildContext context) => FormCard(
    form: confirm,
    submitKey: DemoControls.confirmSubmit,
    onDecline: onDecline,
    submitLabel: 'Book it',
    onSubmit: () => onSubmit(const ConfirmAnswers(confirm: true)),
    extraAction: TextButton(
      key: const ValueKey('amend'),
      // confirm=false is not a decline: it walks the contract's back
      // edge, and the trip round comes around again.
      onPressed: () => onSubmit(const ConfirmAnswers(confirm: false)),
      child: const Text('Change the trip'),
    ),
    children: const [
      Text(
        'The server has priced the trip; the figure it quotes is the '
        'one sealed into the state you would carry away.',
      ),
    ],
  );
}
