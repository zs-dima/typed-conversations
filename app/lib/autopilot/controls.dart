/// The controls the autopilot is allowed to press.
///
/// One key per control rather than one per role: during a crossfade the
/// outgoing form and the incoming one are both mounted, and two live widgets
/// cannot share a `GlobalKey`.
///
/// This is the whole of the coupling between the screens and the scripted run.
library;

import 'package:flutter/widgets.dart';

/// {@template demo_controls}
/// The controls of the app, as the scripted run addresses them.
/// {@endtemplate}
abstract final class DemoControls {
  /// "Start the dialogue", on the connect card.
  static final startDialogue = GlobalKey(debugLabel: 'start');

  /// The submit button of each form.
  static final tripSubmit = GlobalKey(debugLabel: 'trip.submit');
  static final partySubmit = GlobalKey(debugLabel: 'party.submit');
  static final confirmSubmit = GlobalKey(debugLabel: 'confirm.submit');

  /// "Save & continue elsewhere", which parks the dialogue as a QR.
  static final saveHandoff = GlobalKey(debugLabel: 'save');

  /// "Scan from screen", which reads a QR off the desktop and resumes.
  static final scanFromScreen = GlobalKey(debugLabel: 'scan');
}
