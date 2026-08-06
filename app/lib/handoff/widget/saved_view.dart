/// The parked dialogue, shown as a QR code and as the raw string.
///
/// This screen is the article's claim made visible: everything another device
/// needs is in front of the camera. No account, no sync, no server-side
/// session: the state *is* the pixels.
library;

import 'dart:convert';

import 'package:booking_app/_core/theme/extension/theme_paddings.dart';
import 'package:booking_app/dialogue/dialogue_scope.dart';
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:qr_flutter/qr_flutter.dart';

/// {@template saved_view}
/// A dialogue parked as a QR code, ready for another device to pick up.
/// {@endtemplate}
class SavedView extends StatelessWidget {
  /// {@macro saved_view}
  const SavedView({required this.handoff, super.key});

  final Handoff handoff;

  @override
  Widget build(BuildContext context) {
    final encoded = handoff.encode();
    // See the note in `dialogue_screen.dart`: these children size
    // themselves, so a `ListView` would buy nothing.
    // ignore: prefer-using-list-view
    return SingleChildScrollView(
      child: Column(
        children: [
          Card(
            margin: context.paddings.allLarge,
            child: Padding(
              padding: context.paddings.allExtraLarge,
              child: Column(
                children: [
                  Text(
                    'Scan to continue elsewhere',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                  SizedBox(height: context.paddings.large),
                  DecoratedBox(
                    decoration: const BoxDecoration(color: Colors.white),
                    child: Padding(
                      padding: context.paddings.allMedium,
                      child: QrImageView(
                        key: const ValueKey('handoff-qr'),
                        data: encoded,
                        size: 280,
                        version: QrVersions.auto,
                      ),
                    ),
                  ),
                  SizedBox(height: context.paddings.medium),
                  Text(
                    // `utf8.encode`, not `.length`: Dart counts UTF-16 code
                    // units, QR byte mode counts bytes, and a non-ASCII
                    // `origin` makes `.length` under-report.
                    '${utf8.encode(encoded).length} bytes of 2953 a QR code can hold',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  SizedBox(height: context.paddings.medium),
                  Row(
                    mainAxisAlignment: .center,
                    spacing: context.paddings.small,
                    children: [
                      TextButton.icon(
                        key: const ValueKey('copy'),
                        onPressed: () => Clipboard.setData(ClipboardData(text: encoded)),
                        icon: const Icon(Icons.copy),
                        label: const Text('Copy as text'),
                      ),
                      TextButton(
                        key: const ValueKey('done'),
                        onPressed: context.dialogue.reset,
                        child: const Text('Done here'),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
          const Padding(
            padding: .symmetric(horizontal: 24),
            child: Text(
              'This window can close now. Any instance sharing the signing '
              'key finishes the dialogue from the code above.',
              textAlign: .center,
            ),
          ),
        ],
      ),
    );
  }
}
