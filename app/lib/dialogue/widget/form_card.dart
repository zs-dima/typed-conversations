/// The chrome every form of the dialogue shares.
///
/// The screens do not invent their shape: the header is the generated
/// [AskForm.message], the fields mirror the generated answer classes, and
/// submission goes through `TripAnswers`/`PartyAnswers`/`ConfirmAnswers`,
/// `.toContent()` is the only place the answers become JSON. Rename a field in
/// the contract and the three form widgets beside this one stop compiling,
/// which is the point.
library;

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/_core/theme/extension/theme_paddings.dart';
import 'package:flutter/material.dart';

/// {@template form_card}
/// One elicitation form: the generated message as the header, the fields the
/// caller supplies, and the actions below.
/// {@endtemplate}
class FormCard extends StatelessWidget {
  /// {@macro form_card}
  const FormCard({
    required this.form,
    required this.children,
    required this.onSubmit,
    required this.onDecline,
    this.submitKey,
    this.submitLabel = 'Send',
    this.extraAction,
    super.key,
  });

  final AskForm form;

  /// Named so the autopilot can aim at it; see `autopilot/controls.dart`.
  final GlobalKey? submitKey;
  final List<Widget> children;
  final VoidCallback onSubmit;
  final VoidCallback onDecline;
  final String submitLabel;
  final Widget? extraAction;

  @override
  Widget build(BuildContext context) => Card(
    margin: context.paddings.allLarge,
    child: Padding(
      padding: context.paddings.allExtraLarge,
      child: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .stretch,
        children: [
          Text(form.message, style: Theme.of(context).textTheme.titleLarge),
          SizedBox(height: context.paddings.large),
          ...children,
          SizedBox(height: context.paddings.extraLarge),
          Row(
            mainAxisAlignment: .end,
            children: [
              TextButton(
                key: const ValueKey('decline'),
                onPressed: onDecline,
                child: const Text('Decline'),
              ),
              ?extraAction,
              SizedBox(width: context.paddings.small),
              FilledButton(
                key: submitKey ?? const ValueKey('submit'),
                onPressed: onSubmit,
                child: Text(submitLabel),
              ),
            ],
          ),
        ],
      ),
    ),
  );
}
