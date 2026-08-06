/// Everything that has to happen before there is a screen.
///
/// A short list, deliberately: this app has one controller and no stores to
/// open, so there is no step map here the way the reference app has one. What
/// it does have is the same shape: the binding, the framework's error hooks,
/// the controller observer, then the window, then `runApp`.
library;

import 'dart:async';
import 'dart:io';
import 'dart:ui';

import 'package:booking_app/_core/app_widget.dart';
import 'package:booking_app/_core/constant/config.dart';
import 'package:booking_app/_core/controller/controller_observer.dart';
import 'package:booking_app/_core/model/app_options.dart';
import 'package:booking_app/_core/tool/window_placement.dart';
import 'package:booking_app/autopilot/autopilot.dart';
import 'package:booking_app/autopilot/pointer.dart';
import 'package:booking_app/dialogue/controller/dialogue_controller.dart';
import 'package:booking_app/initialization/app_zone.dart';
import 'package:control/control.dart';
import 'package:flutter/material.dart';
import 'package:window_manager/window_manager.dart';

/// Initializes the app and puts it on screen.
///
/// Throws if it cannot; `main` turns that into an [AppError] screen. Anything
/// that fails *after* this returns is the running app's own problem, and the
/// zone reports it.
Future<void> $initializeApp(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();

  // The two hooks a zone cannot reach: what the framework raises during build,
  // layout and paint, and what the engine hands back. Both need the binding.
  FlutterError.onError = (details) => logZoneError(details.exception, details.stack ?? .current);
  PlatformDispatcher.instance.onError = (error, stackTrace) {
    logZoneError(error, stackTrace);
    return true;
  };

  Controller.observer = const ControllerObserver();

  final options = AppOptions.parse(args);
  // Awaited here, not where it is read: the window has to be placed before
  // `runApp`, whether or not a role is going to use the rect.
  final placed = await _placeWindow(options);

  final controller = DialogueController(defaultServerUrl: options.server);
  final role = options.role;
  // A scripted run draws its own cursor; a person using the app already has
  // one, and the recorder is told to leave the real one out.
  final pointer = role == null ? null : DemoPointer();

  runApp(AppWidget(controller: controller, pointer: pointer));

  if (role == null || pointer == null) return;
  WidgetsBinding.instance.addPostFrameCallback((_) {
    // Deliberately not awaited: the script runs for the rest of the process's
    // life, and this callback has nowhere to return to.
    unawaited(
      Autopilot(
        controller: controller,
        serverUrl: options.server,
        pointer: pointer,
        logPath: options.log,
        placedRect: placed,
        onTakeStage: placed == null ? null : takeStage,
      ).run(role),
    );
  });
}

/// Places the window if the command line asked for it, and reports where it
/// actually landed, in physical pixels, for the recorder to frame.
Future<String?> _placeWindow(AppOptions options) async {
  final rect = options.window;
  if (rect == null || !Platform.isWindows && !Platform.isLinux && !Platform.isMacOS) {
    return null;
  }

  await windowManager.ensureInitialized();
  await windowManager.setBounds(rect);
  await windowManager.setTitle(options.role == null ? kAppName : '$kAppName — ${options.role!.name}');
  // The recorder grabs the composited desktop, and so does the handoff scan,
  // so a window behind an editor reads as a screen with no QR on it.
  await windowManager.setAlwaysOnTop(true);
  await windowManager.show();
  await windowManager.focus();
  // Windows clamps to work areas and rounds for DPI, so read back where it
  // actually landed, in physical pixels, for the recorder to frame.
  return physicalRect(await windowManager.getBounds());
}
