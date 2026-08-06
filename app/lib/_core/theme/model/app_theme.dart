/// The app's two themes, built from one seed.
///
/// The dark one exists and is not selected: `AppWidget` pins `themeMode` to
/// light, because `make video` records this app and a recording that changes
/// with the operator's system setting is not reproducible. Having both means
/// the app is honest on a phone; pinning one means the scene is repeatable.
library;

import 'package:booking_app/_core/theme/extension/theme_paddings.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

/// The seed every colour in the app is derived from.
const kSeedColor = Color(0xff35524a);

/// {@template app_theme}
/// A light and a dark [ThemeData], and the spacing scale both carry.
/// {@endtemplate}
@immutable
final class AppTheme with Diagnosticable {
  /// {@macro app_theme}
  AppTheme({this.seed = kSeedColor}) : lightTheme = _build(seed, .light), darkTheme = _build(seed, .dark);

  final Color seed;
  final ThemeData lightTheme;
  final ThemeData darkTheme;

  @override
  int get hashCode => seed.hashCode;

  @override
  bool operator ==(Object other) => identical(this, other) || other is AppTheme && other.seed == seed;

  @override
  void debugFillProperties(DiagnosticPropertiesBuilder properties) {
    super.debugFillProperties(properties);
    properties
      ..add(ColorProperty('seed', seed))
      ..add(DiagnosticsProperty<ThemeData>('lightTheme', lightTheme))
      ..add(DiagnosticsProperty<ThemeData>('darkTheme', darkTheme));
  }

  static ThemeData _build(Color seed, Brightness brightness) =>
      .new(colorSchemeSeed: seed, brightness: brightness, extensions: const [ThemePaddings.scale]);
}
