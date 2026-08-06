/// Three ways in, one restore path.
///
/// A handoff can arrive by camera (a phone pointed at a screen), by screen
/// capture (a second window on the same desktop), or by paste. The sensors
/// differ; every one of them ends in the same [Handoff.decode] and the same
/// controller call: the mechanism does not care how the pixels arrived.
library;

import 'dart:io';

import 'package:booking_app/_core/theme/extension/theme_paddings.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/dialogue/dialogue_scope.dart';
import 'package:booking_app/handoff/data/screen_scan.dart';
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:booking_app/handoff/widget/camera_scan_screen.dart';
import 'package:flutter/material.dart';

/// {@template restore_entry}
/// Continues a dialogue this device never started, however it arrives.
/// {@endtemplate}
class RestoreEntry extends StatefulWidget {
  /// {@macro restore_entry}
  const RestoreEntry({super.key});

  @override
  State<RestoreEntry> createState() => _RestoreEntryState();
}

class _RestoreEntryState extends State<RestoreEntry> {
  /// The launch endpoint rather than the built-in default, and filled in
  /// `initState`, both for the reasons the connect card gives.
  late final TextEditingController _server;
  final _pasted = TextEditingController();
  String? _problem;

  @override
  void initState() {
    super.initState();
    _server = TextEditingController(text: context.dialogue.defaultServerUrl);
  }

  void _restoreFrom(String raw) {
    final handoff = Handoff.decode(raw.trim());
    if (handoff == null) {
      setState(() => _problem = 'That is not a handoff.');
      return;
    }
    context.dialogue.restore(serverUrl: _server.text, handoff: handoff);
  }

  void _scanScreen() {
    setState(() => _problem = null);
    final raw = scanQrFromScreen();
    if (raw == null) {
      setState(() => _problem = 'No QR code found on the screen.');
      return;
    }
    _restoreFrom(raw);
  }

  Future<void> _scanCamera() async {
    final raw = await Navigator.of(
      context,
    ).push<String>(MaterialPageRoute(builder: (_) => const CameraScanScreen()));
    if (!mounted || raw == null) return;
    _restoreFrom(raw);
  }

  @override
  void dispose() {
    _server.dispose();
    _pasted.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final canUseCamera = Platform.isAndroid || Platform.isIOS;

    return Card(
      margin: context.paddings.allLarge,
      child: Padding(
        padding: context.paddings.allExtraLarge,
        child: Column(
          crossAxisAlignment: .stretch,
          children: [
            Text(
              'Continue a dialogue started elsewhere',
              style: Theme.of(context).textTheme.titleLarge,
            ),
            SizedBox(height: context.paddings.large),
            TextField(
              controller: _server,
              key: const ValueKey('restore-server'),
              decoration: const InputDecoration(labelText: 'Server'),
            ),
            TextField(
              controller: _pasted,
              key: const ValueKey('restore-paste'),
              decoration: const InputDecoration(labelText: 'Paste a handoff…'),
              onSubmitted: _restoreFrom,
            ),
            if (_problem != null)
              Padding(
                padding: .only(top: context.paddings.small),
                child: Text(
                  _problem!,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
            SizedBox(height: context.paddings.medium),
            Row(
              mainAxisAlignment: .end,
              children: [
                if (canUseCamera)
                  TextButton.icon(
                    key: const ValueKey('scan-camera'),
                    onPressed: _scanCamera,
                    icon: const Icon(Icons.photo_camera_outlined),
                    label: const Text('Scan with camera'),
                  ),
                if (canScanScreen)
                  TextButton.icon(
                    key: DemoControls.scanFromScreen,
                    onPressed: _scanScreen,
                    icon: const Icon(Icons.fullscreen),
                    label: const Text('Scan from screen'),
                  ),
                SizedBox(width: context.paddings.small),
                FilledButton.tonal(
                  key: const ValueKey('restore'),
                  onPressed: () => _restoreFrom(_pasted.text),
                  child: const Text('Continue'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
