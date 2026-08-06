/// The `Party` form: how many, and in which cabin.
library;

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/dialogue/widget/form_card.dart';
import 'package:flutter/material.dart';

/// {@template party_form}
/// Asks the contract's `party` round and answers it as [PartyAnswers].
/// {@endtemplate}
class PartyForm extends StatefulWidget {
  /// {@macro party_form}
  const PartyForm({required this.onSubmit, required this.onDecline, super.key});

  final ValueChanged<PartyAnswers> onSubmit;
  final VoidCallback onDecline;

  @override
  State<PartyForm> createState() => _PartyFormState();
}

class _PartyFormState extends State<PartyForm> {
  // The contract says int(1..9), and the slider cannot express anything else;
  // the published schema and the generated parser carry the same bound.
  int _travellers = 2;
  Cabin _cabin = .economy;

  @override
  Widget build(BuildContext context) => FormCard(
    form: party,
    submitKey: DemoControls.partySubmit,
    onDecline: widget.onDecline,
    onSubmit: () => widget.onSubmit(PartyAnswers(travellers: _travellers, cabin: _cabin)),
    children: [
      Row(
        children: [
          const Text('Travellers'),
          Expanded(
            child: Slider(
              key: const ValueKey('travellers'),
              value: _travellers.toDouble(),
              min: 1,
              max: 9,
              divisions: 8,
              label: '$_travellers',
              onChanged: (value) => setState(() => _travellers = value.round()),
            ),
          ),
          Text('$_travellers'),
        ],
      ),
      SegmentedButton<Cabin>(
        key: const ValueKey('cabin'),
        segments: [
          for (final cabin in Cabin.values) ButtonSegment(value: cabin, label: Text(cabin.wire)),
        ],
        selected: {_cabin},
        onSelectionChanged: (selection) => setState(() => _cabin = selection.first),
      ),
    ],
  );
}
