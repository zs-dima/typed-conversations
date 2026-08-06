/// What the command line asked for.
///
/// The scene launches two of these side by side (`client scene video`), so
/// every knob the recording needs is an argument rather than a build flavour.
library;

// `--key=value` arguments are ASCII by construction, so `.substring` is exactly
// right here; `characters.getRange` would buy grapheme safety nothing can use.
// ignore_for_file: avoid-substring

import 'dart:ui';

import 'package:booking_app/_core/constant/config.dart';
import 'package:booking_app/_core/tool/window_placement.dart';
import 'package:booking_app/autopilot/autopilot.dart';
import 'package:meta/meta.dart';

/// {@template app_options}
/// The parsed command line: which role to script, where the server is, where
/// to put the window, and where the markers go.
/// {@endtemplate}
@immutable
class AppOptions {
  /// {@macro app_options}
  const AppOptions({required this.server, this.role, this.window, this.log});

  /// Reads the `--key=value` arguments, ignoring anything it does not know.
  factory AppOptions.parse(List<String> args) {
    var server = kDefaultServerUrl;
    AutopilotRole? role;
    Rect? window;
    String? log;

    for (final arg in args) {
      if (arg.startsWith('--server=')) {
        server = arg.substring('--server='.length);
      } else if (arg.startsWith('--role=')) {
        role = switch (arg.substring('--role='.length)) {
          'first' => .first,
          'second' => .second,
          _ => null,
        };
      } else if (arg.startsWith('--log=')) {
        log = arg.substring('--log='.length);
      } else if (arg.startsWith('--window=')) {
        window = windowRect(arg.substring('--window='.length));
      }
    }
    return AppOptions(server: server, role: role, window: window, log: log);
  }

  final String server;
  final AutopilotRole? role;
  final Rect? window;
  final String? log;
}
