/// What is on screen when start-up did not get far enough to build the app.
///
/// A window that opens grey says nothing; this one says what went wrong. It
/// depends on nothing but Material: whatever failed, this has to
/// be buildable.
library;

import 'package:flutter/material.dart';

/// {@template app_error}
/// The whole app, replaced by the reason it could not start.
/// {@endtemplate}
class AppError extends StatelessWidget {
  /// {@macro app_error}
  const AppError({required this.error, super.key});

  final Object? error;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'App Error',
    theme: View.of(context).platformDispatcher.platformBrightness == .dark ? .dark() : .light(),
    home: Scaffold(
      body: SafeArea(
        child: Center(
          child: Padding(
            padding: const .all(24),
            child: Text(
              error?.toString() ?? 'Something went wrong',
              textAlign: .center,
              textScaler: .noScaling,
            ),
          ),
        ),
      ),
    ),
  );
}
