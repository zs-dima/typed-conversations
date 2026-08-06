/// The connect card: where the server is, and where the trip starts from.
library;

import 'package:booking_app/_core/theme/extension/theme_paddings.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/dialogue/dialogue_scope.dart';
import 'package:flutter/material.dart';

/// {@template connect_card}
/// Opens a dialogue: an endpoint, an origin, and the button that starts it.
/// {@endtemplate}
class ConnectCard extends StatefulWidget {
  /// {@macro connect_card}
  const ConnectCard({super.key});

  @override
  State<ConnectCard> createState() => _ConnectCardState();
}

class _ConnectCardState extends State<ConnectCard> {
  /// Seeded from the controller's endpoint rather than from the constant: the
  /// scene runs on an ephemeral port, and the built-in default would send it
  /// to the wrong one.
  ///
  /// Filled in `initState` rather than as a `late` initialiser: reading
  /// `context` from one runs at first *use*, which is a different moment from
  /// first build and not one this widget controls.
  late final TextEditingController _server;
  final _origin = TextEditingController(text: 'TLL');

  @override
  void initState() {
    super.initState();
    _server = TextEditingController(text: context.dialogue.defaultServerUrl);
  }

  @override
  void dispose() {
    _server.dispose();
    _origin.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Card(
    margin: context.paddings.allLarge,
    child: Padding(
      padding: context.paddings.allExtraLarge,
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          Text('Book a trip', style: Theme.of(context).textTheme.titleLarge),
          SizedBox(height: context.paddings.large),
          TextField(
            controller: _server,
            key: const ValueKey('server'),
            decoration: const InputDecoration(labelText: 'Server'),
          ),
          TextField(
            controller: _origin,
            key: const ValueKey('origin'),
            decoration: const InputDecoration(labelText: 'From'),
          ),
          SizedBox(height: context.paddings.extraLarge),
          FilledButton(
            key: DemoControls.startDialogue,
            onPressed: () => context.dialogue.start(
              serverUrl: _server.text,
              origin: _origin.text,
            ),
            child: const Text('Start the dialogue'),
          ),
        ],
      ),
    ),
  );
}
