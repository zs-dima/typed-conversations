/// The widget tree above the screen: the theme, the controller scope, and the
/// drawn cursor the scripted run needs.
library;

import 'package:booking_app/_core/constant/config.dart';
import 'package:booking_app/_core/theme/model/app_theme.dart';
import 'package:booking_app/autopilot/pointer.dart';
import 'package:booking_app/dialogue/controller/dialogue_controller.dart';
import 'package:booking_app/dialogue/widget/dialogue_screen.dart';
import 'package:control/control.dart';
import 'package:flutter/material.dart';

/// {@template app_widget}
/// The app around the dialogue: one screen, one controller, one theme.
/// {@endtemplate}
class AppWidget extends StatelessWidget {
  /// {@macro app_widget}
  const AppWidget({required this.controller, this.pointer, super.key});

  final DialogueController controller;

  /// Present only under `--role`.
  final DemoPointer? pointer;

  static final _theme = AppTheme();

  @override
  Widget build(BuildContext context) {
    final cursor = pointer;
    return MaterialApp(
      title: kAppName,
      theme: _theme.lightTheme,
      darkTheme: _theme.darkTheme,
      themeMode: .light,
      // ignore: experimental_member_use
      home: ControllerScope<DialogueController>.value(
        controller,
        child: Stack(
          children: [
            const DialogueScreen(),
            if (cursor != null) DemoCursor(pointer: cursor),
          ],
        ),
      ),
    );
  }
}
