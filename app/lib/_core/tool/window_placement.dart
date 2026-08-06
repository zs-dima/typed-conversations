/// Putting the window where the recorder expects it.
///
/// A Flutter desktop process is per-monitor DPI aware, which is the whole
/// reason this file exists: `GetSystemMetrics` answers in physical pixels,
/// `windowManager.setBounds` places in logical ones, and the two are only the
/// same on an unscaled display.
library;

import 'dart:ui';

import 'package:booking_app/handoff/data/screen_capture.dart';
import 'package:window_manager/window_manager.dart';

/// Raises this window above the other one.
///
/// `focus()` alone is not enough: Windows refuses to hand the foreground to a
/// process the user did not click. Re-asserting always-on-top puts the window
/// back at the top of the topmost band, which it will do for anybody.
Future<void> takeStage() async {
  await windowManager.setAlwaysOnTop(false);
  await windowManager.setAlwaysOnTop(true);
  await windowManager.focus();
}

/// Where a recorder should frame this window: its placed rect in physical
/// pixels, clipped to the work area so the taskbar stays out of shot.
String physicalRect(Rect bounds) {
  final ratio = PlatformDispatcher.instance.implicitView?.devicePixelRatio ?? 1;
  var left = (bounds.left * ratio).round();
  var top = (bounds.top * ratio).round();
  var right = ((bounds.left + bounds.width) * ratio).round();
  var bottom = ((bounds.top + bounds.height) * ratio).round();

  final work = workArea();
  if (work != null) {
    left = left.clamp(work.left, work.right);
    top = top.clamp(work.top, work.bottom);
    right = right.clamp(work.left, work.right);
    bottom = bottom.clamp(work.top, work.bottom);
  }
  return '$left,$top,${right - left},${bottom - top}';
}

/// `left`/`right` take half the primary screen; anything else is read as
/// `x,y,w,h`. Halves are what the video scene asks for: two windows that
/// between them cover the desktop leave nothing else in frame.
///
/// The division by the device pixel ratio is not decoration. A Flutter
/// desktop process is per-monitor DPI aware, so `GetSystemMetrics` answers
/// in physical pixels, while `setBounds` places windows in logical ones,
/// pass one to the other on a scaled display and the windows overhang the
/// screen by exactly the scale factor.
Rect? windowRect(String value) {
  if (value == 'left' || value == 'right') {
    final screen = primaryScreenSize();
    if (screen == null) return null;
    final ratio = PlatformDispatcher.instance.implicitView?.devicePixelRatio ?? 1;
    final width = screen.width / ratio;
    final height = screen.height / ratio;
    final half = width / 2;
    // Both windows overshoot: window frames carry an invisible resize border,
    // so one placed exactly on a boundary leaves a hairline of desktop beside
    // it, and that hairline lands in the recording.
    const bleed = 40.0;
    return Rect.fromLTWH(value == 'left' ? 0 : half, 0, half + bleed, height);
  }
  final parts = value.split(',').map(double.tryParse).toList();
  return parts.length == 4 && parts.every((part) => part != null)
      ? Rect.fromLTWH(parts.first!, parts[1]!, parts[2]!, parts[3]!)
      : null;
}
