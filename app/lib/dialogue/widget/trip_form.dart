/// The `Trip` form: where, and when.
library;

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/dialogue/widget/form_card.dart';
import 'package:flutter/material.dart';

/// {@template trip_form}
/// Asks the contract's `trip` round and answers it as [TripAnswers].
/// {@endtemplate}
class TripForm extends StatefulWidget {
  /// {@macro trip_form}
  const TripForm({required this.onSubmit, required this.onDecline, super.key});

  final ValueChanged<TripAnswers> onSubmit;
  final VoidCallback onDecline;

  @override
  State<TripForm> createState() => _TripFormState();
}

class _TripFormState extends State<TripForm> {
  final _destination = TextEditingController(text: 'LIS');
  final _dates = TextEditingController(text: '2026-09-01/2026-09-08');

  @override
  void dispose() {
    _destination.dispose();
    _dates.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => FormCard(
    form: trip,
    submitKey: DemoControls.tripSubmit,
    onDecline: widget.onDecline,
    onSubmit: () => widget.onSubmit(
      TripAnswers(destination: _destination.text, dates: _dates.text),
    ),
    children: [
      TextField(
        controller: _destination,
        key: const ValueKey('destination'),
        decoration: const InputDecoration(labelText: 'Destination airport'),
      ),
      TextField(
        controller: _dates,
        key: const ValueKey('dates'),
        decoration: const InputDecoration(labelText: 'Outbound and return'),
      ),
    ],
  );
}
