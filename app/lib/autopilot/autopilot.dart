/// The scripted traveller, ported to the UI.
///
/// `first` runs the dialogue to the confirmation round and parks it as a QR.
/// `second` starts empty, reads the QR off the screen, and finishes the
/// booking a different window began. Same answers as `make demo`.
///
/// Every step is a press: the autopilot moves a visible cursor onto a control
/// and clicks it, so the code path is the one a finger takes.
library;

import 'dart:async';
import 'dart:io';

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/autopilot/pointer.dart';
import 'package:booking_app/dialogue/controller/dialogue_controller.dart';
import 'package:booking_app/dialogue/controller/dialogue_state.dart';
import 'package:booking_app/handoff/data/screen_scan.dart';
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

enum AutopilotRole { first, second }

final class Autopilot {
  const Autopilot({
    required this.controller,
    required this.serverUrl,
    required this.pointer,
    this.logPath,
    this.placedRect,
    this.onTakeStage,
    this.pace = const Duration(milliseconds: 1600),
  });

  final DialogueController controller;
  final String serverUrl;

  /// The hand that does the clicking.
  final DemoPointer pointer;

  /// Where the progress markers go.
  ///
  /// A file, not stdout: a Flutter desktop build is a GUI-subsystem binary, so
  /// its stdout reaches whatever console it inherits and not the pipe of the
  /// process that launched it. The video scene reads this file, which is what
  /// turns the recording into a pass/fail test.
  final String? logPath;

  /// Where this window actually landed, in physical pixels: the recorder
  /// frames the union of the two rather than the whole desktop.
  final String? placedRect;

  /// Raises this window when its part of the scene begins.
  ///
  /// The two windows sit side by side and never cover each other, so this is
  /// not about visibility: it is about where the eye goes. The window that is
  /// acting is the focused one, and the recording reads left to right.
  final AsyncCallback? onTakeStage;

  /// The pause between visible steps: video pacing, not protocol timing.
  final Duration pace;

  Future<void> run(AutopilotRole role) async {
    // Placed, drawn, and covering its half. The video scene waits for this
    // from both windows before it starts recording.
    _mark(placedRect == null ? 'ready' : 'ready rect=$placedRect');
    try {
      await switch (role) {
        .first => _first(),
        .second => _second(),
      };
    } on Object catch (error) {
      _mark('failed: $error');
      rethrow;
    }
  }

  void _mark(String message) {
    final line = '[autopilot] $message';
    stdout.writeln(line);
    final path = logPath;
    if (path != null) {
      File(path).writeAsStringSync(
        '$line\n',
        mode: .append,
        flush: true,
      );
    }
  }

  /// Fails loudly rather than waiting out the timeout: an error state means
  /// the dialogue is over, and the log says why.
  void _throwIfFailed() {
    final state = controller.state;
    if (state is DialogueIdle && state.error != null) {
      throw StateError(state.error!);
    }
  }

  Future<void> _first() async {
    await onTakeStage?.call();
    _mark('starting the dialogue');
    await _press(DemoControls.startDialogue);

    await _phase<AwaitingTrip>();
    await _press(DemoControls.tripSubmit);

    await _phase<AwaitingParty>();
    await _press(DemoControls.partySubmit);

    await _phase<AwaitingConfirmation>();
    // Not confirming here: this window's part ends with the dialogue parked.
    await _press(DemoControls.saveHandoff);
    // Off screen before the QR appears: the other window scans these pixels,
    // and a cursor on top of the code is missing modules.
    await pointer.leave();

    await _until((state) => state is DialogueSaved);
    final saved = controller.state;
    if (saved is DialogueSaved) {
      _mark('parked ${saved.handoff.encode().length} bytes as a QR');
    }
  }

  Future<void> _second() async {
    // Wait out of sight until there is something worth scanning, so the
    // recording shows the press that causes the scan.
    await _waitForQr();
    await onTakeStage?.call();
    _mark('scanning the handoff off the screen');
    await _press(DemoControls.scanFromScreen);

    await _phase<AwaitingConfirmation>();
    await _press(DemoControls.confirmSubmit);

    await _until((state) => state is DialogueDone);
    await pointer.leave();
    final done = controller.state;
    if (done is DialogueDone) {
      _mark(
        'booked ${done.booking.bookingRef} '
        'for ${done.booking.quoteCents} cents',
      );
    }
  }

  /// Polls silently until the other window is showing a handoff.
  ///
  /// The press that follows scans again, for real; this only decides when
  /// there is any point in pressing.
  Future<void> _waitForQr() async {
    for (var attempt = 1; attempt <= 60; attempt++) {
      await Future<void>.delayed(const Duration(seconds: 1));
      // Inside the loop necessarily: hoisting the scan out captures one `null`
      // and then spins 60 times on it, as `dcm fix` once did here.
      // ignore: move-variable-outside-iteration
      final raw = scanQrFromScreen();
      if (raw != null && Handoff.decode(raw) != null) return;
      if (attempt % 10 == 0) {
        _mark('still looking for the QR ($attempt attempts)');
      }
    }
    throw TimeoutException('no handoff QR appeared on screen');
  }

  /// A beat to read the screen, then a click on the named control.
  Future<void> _press(GlobalKey control) async {
    await Future<void>.delayed(pace);
    if (!await pointer.tap(control)) {
      // `GlobalKey.toString()` prints its `debugLabel`, which names the control.
      // ignore: avoid-default-tostring
      throw StateError('a control the script needs is not on screen: $control');
    }
  }

  Future<void> _phase<P extends BookingPhase>() => _until((state) => state is DialogueAsking && state.phase is P);

  Future<void> _until(bool Function(DialogueState state) ready) async {
    for (var waited = 0; waited < 600; waited++) {
      _throwIfFailed();
      if (ready(controller.state)) return;
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    throw TimeoutException(
      'the dialogue never reached the awaited state '
      '(stuck in ${controller.state.runtimeType})',
    );
  }
}
