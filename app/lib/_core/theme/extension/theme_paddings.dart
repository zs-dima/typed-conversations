/// The spacing scale, as a theme extension.
///
/// Read as `context.paddings.medium`, so the six steps this app uses are
/// declared once instead of scattered as literals.
///
/// Doubles, not `EdgeInsets`: most of the spacing here is *gaps*, and
/// `SizedBox` and `Flex.spacing` take a `double`. The inset steps hang off the
/// scale. `docs/DEVIATIONS.md` records why there are six steps and not four.
library;

import 'dart:ui' show lerpDouble;

import 'package:flutter/material.dart';

/// The spacing of the closest enclosing [Theme].
extension ThemeDataX on ThemeData {
  /// {@macro theme_paddings}
  ///
  /// Falls back to [ThemePaddings.scale] instead of asserting: a widget of
  /// this app pumped under a bare [MaterialApp], which is what a widget test
  /// is, should lay out and not throw.
  ThemePaddings get paddings => extension<ThemePaddings>() ?? .scale;
}

/// The same, straight off the context, which is what a `build` method has.
extension ThemePaddingsBuildContextX on BuildContext {
  /// {@macro theme_paddings}
  ThemePaddings get paddings => Theme.of(this).paddings;
}

/// {@template theme_paddings}
/// The app's spacing scale: the same six steps as insets and as gaps.
/// {@endtemplate}
@immutable
final class ThemePaddings extends ThemeExtension<ThemePaddings> {
  /// The scale every screen in this app is built on.
  static const scale = ThemePaddings(
    tiny: 4,
    small: 8,
    medium: 12,
    large: 16,
    extraLarge: 20,
    huge: 24,
  );

  /// {@macro theme_paddings}
  const ThemePaddings({
    required this.tiny,
    required this.small,
    required this.medium,
    required this.large,
    required this.extraLarge,
    required this.huge,
  });

  final double tiny;
  final double small;
  final double medium;
  final double large;
  final double extraLarge;
  final double huge;

  /// The steps that are used as insets, for padding and margins. The rest of
  /// the scale is used as gaps, and a getter nothing calls is just surface.
  EdgeInsets get allMedium => .all(medium);
  EdgeInsets get allLarge => .all(large);
  EdgeInsets get allExtraLarge => .all(extraLarge);
  EdgeInsets get allHuge => .all(huge);

  @override
  ThemePaddings copyWith({
    double? tiny,
    double? small,
    double? medium,
    double? large,
    double? extraLarge,
    double? huge,
  }) => .new(
    tiny: tiny ?? this.tiny,
    small: small ?? this.small,
    medium: medium ?? this.medium,
    large: large ?? this.large,
    extraLarge: extraLarge ?? this.extraLarge,
    huge: huge ?? this.huge,
  );

  @override
  ThemeExtension<ThemePaddings> lerp(covariant ThemePaddings? other, double t) {
    if (other == null) return this;
    return ThemePaddings(
      tiny: lerpDouble(tiny, other.tiny, t)!,
      small: lerpDouble(small, other.small, t)!,
      medium: lerpDouble(medium, other.medium, t)!,
      large: lerpDouble(large, other.large, t)!,
      extraLarge: lerpDouble(extraLarge, other.extraLarge, t)!,
      huge: lerpDouble(huge, other.huge, t)!,
    );
  }
}
