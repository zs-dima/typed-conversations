// The spacing scale, pinned.
//
// `make video` records this app, so the six steps are not free to drift: a
// change here moves pixels in a committed artefact.

import 'package:booking_app/_core/theme/extension/theme_paddings.dart';
import 'package:booking_app/_core/theme/model/app_theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('the scale', () {
    test('is the 4pt run the widgets were written against', () {
      const scale = ThemePaddings.scale;
      expect(
        [scale.tiny, scale.small, scale.medium, scale.large, scale.extraLarge, scale.huge],
        equals([4.0, 8.0, 12.0, 16.0, 20.0, 24.0]),
      );
    });

    test('reaches the insets a card is built from', () {
      const scale = ThemePaddings.scale;
      expect(scale.allMedium, equals(const EdgeInsets.all(12)));
      expect(scale.allLarge, equals(const EdgeInsets.all(16)));
      expect(scale.allExtraLarge, equals(const EdgeInsets.all(20)));
      expect(scale.allHuge, equals(const EdgeInsets.all(24)));
    });
  });

  group('reading it off a theme', () {
    test('the app theme carries the scale', () {
      final theme = AppTheme();
      expect(theme.lightTheme.paddings, equals(ThemePaddings.scale));
      expect(theme.darkTheme.paddings, equals(ThemePaddings.scale));
    });

    test('a theme without the extension falls back rather than throwing', () {
      // What a widget gets under a bare `MaterialApp`, which most widget tests
      // are. Asserting here would fail every one of them on a spacing lookup.
      expect(ThemeData.light().paddings, equals(ThemePaddings.scale));
    });

    testWidgets('a widget reads it through the context', (tester) async {
      late ThemePaddings seen;
      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme().lightTheme,
          home: Builder(
            builder: (context) {
              seen = context.paddings;
              return const SizedBox.shrink();
            },
          ),
        ),
      );
      expect(seen, equals(ThemePaddings.scale));
    });
  });
}
