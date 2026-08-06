/// Reading a QR code off the screen: a capture, then the decoder over it.
///
/// The camera path with the camera removed: the same decoder a phone points at
/// a monitor, fed a screenshot instead, so the two-window reattach works on one
/// desktop.
///
/// The decode lives in `qr_decoder.dart` and knows nothing about Win32. This
/// file is the seam, and the only half a non-Windows build has no use for.
library;

import 'dart:io';

import 'package:booking_app/handoff/data/qr_decoder.dart';
import 'package:booking_app/handoff/data/screen_capture.dart';

/// Whether this platform can read a QR off its own screen.
///
/// The capture is Win32, so this is Windows. It lives here rather than in the
/// widget that offers the button: a screen the app cannot read should not grow
/// a button that always answers "no QR found", which says nothing about why.
bool get canScanScreen => Platform.isWindows;

/// Captures the screen and decodes the first QR code on it, or `null`.
///
/// Windows only, deliberately: the desktop half of the scene is where the
/// camera is missing. On a phone the same handoff arrives through
/// `mobile_scanner`, and both end in the same `Handoff.decode`.
String? scanQrFromScreen() {
  if (!canScanScreen) return null;
  final frame = captureScreen();
  if (frame == null) return null;
  return decodeQrFromPixels(frame.width, frame.height, frame.pixels);
}
