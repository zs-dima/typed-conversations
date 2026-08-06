/// Grabbing the desktop as pixels, with nothing interactive in the way.
///
/// `BitBlt` from the screen DC into a memory bitmap, then `GetDIBits` for the
/// bytes. Not `package:screen_capturer`, which on Windows opens the interactive
/// Snipping Tool (`docs/DEVIATIONS.md`).
library;

import 'dart:ffi';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';
import 'package:meta/meta.dart';
import 'package:win32/win32.dart';

/// The primary monitor, in the logical pixels a window is placed in.
///
/// The video scene puts one window on each half of it, so the recording shows
/// the two windows and nothing else that happens to be on the desktop.
({int width, int height})? primaryScreenSize() {
  final width = GetSystemMetrics(SM_CXSCREEN);
  final height = GetSystemMetrics(SM_CYSCREEN);
  if (width <= 0 || height <= 0) return null;
  return (width: width, height: height);
}

/// The desktop minus the taskbar, in physical pixels.
///
/// The taskbar is drawn above even always-on-top windows, so a recording of
/// the full screen has a strip of it along one edge whatever the windows do.
/// The video scene frames its capture to this instead.
({int left, int top, int right, int bottom})? workArea() {
  final rect = calloc<RECT>();
  try {
    // win32 6.x wraps every `SetLastError` API in a `Win32Result`, so the
    // success test is `!value`, not `== 0`. The code itself is of no use here.
    final ok = SystemParametersInfo(
      SPI_GETWORKAREA,
      0,
      rect,
      const SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    ).value;
    if (!ok) return null;
    return (
      left: rect.ref.left,
      top: rect.ref.top,
      right: rect.ref.right,
      bottom: rect.ref.bottom,
    );
  } finally {
    calloc.free(rect);
  }
}

/// A captured frame, in the layout ZXing's `RGBLuminanceSource` reads:
/// one `int` per pixel, `0x00RRGGBB`.
@immutable
final class ScreenFrame {
  const ScreenFrame({
    required this.width,
    required this.height,
    required this.pixels,
  });

  final int width;
  final int height;
  final Int32List pixels;
}

/// The whole virtual desktop, or `null` if this platform has no Win32.
///
/// The virtual screen rather than the primary monitor: the two windows of the
/// reattach scene may be on different displays, and a QR the capture missed
/// would look exactly like a QR that failed to decode.
ScreenFrame? captureScreen() {
  // `null` rather than `NULL`: win32 6.x models opaque handles as extension
  // types over `Pointer` and takes the desktop window as a nullable `HWND`.
  final screenDc = GetDC(null);
  // `isValid`, not `== null`: a device context has two invalid values, `0` and
  // `INVALID_HANDLE_VALUE`, and `== NULL` only ever caught the first.
  if (!screenDc.isValid) return null;

  final left = GetSystemMetrics(SM_XVIRTUALSCREEN);
  final top = GetSystemMetrics(SM_YVIRTUALSCREEN);
  final width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
  final height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
  if (width <= 0 || height <= 0) {
    ReleaseDC(null, screenDc);
    return null;
  }

  final memoryDc = CreateCompatibleDC(screenDc);
  final bitmap = CreateCompatibleBitmap(screenDc, width, height);
  // `HBITMAP` and `HGDIOBJ` are sibling extension types over `Pointer`, so the
  // widening the C API does for free is an explicit wrap in Dart.
  final previous = SelectObject(memoryDc, HGDIOBJ(bitmap));

  final info = calloc<BITMAPINFO>();
  final buffer = calloc<Uint8>(width * height * 4);
  try {
    final copied = BitBlt(
      memoryDc,
      0,
      0,
      width,
      height,
      screenDc,
      left,
      top,
      SRCCOPY,
    ).value;
    if (!copied) return null;

    info.ref.bmiHeader
      ..biSize = sizeOf<BITMAPINFOHEADER>()
      ..biWidth = width
      // Negative height asks for a top-down bitmap, so row 0 is the top row
      // and the buffer needs no flip before decoding.
      ..biHeight = -height
      ..biPlanes = 1
      ..biBitCount = 32
      ..biCompression = BI_RGB;

    final rows = GetDIBits(
      memoryDc,
      bitmap,
      0,
      height,
      buffer,
      info,
      DIB_RGB_COLORS,
    );
    if (rows == 0) return null;

    // Win32 hands back BGRA; ZXing wants 0x00RRGGBB. Indexed, not `for-in`:
    // three million iterations, and `.indexed` would allocate a record each.
    final bytes = buffer.asTypedList(width * height * 4);
    final pixels = Int32List(width * height);
    // ignore: prefer-for-in
    for (var i = 0; i < pixels.length; i++) {
      final at = i * 4;
      pixels[i] = (bytes[at + 2] << 16) | (bytes[at + 1] << 8) | bytes[at];
    }
    return ScreenFrame(width: width, height: height, pixels: pixels);
  } finally {
    calloc
      ..free(buffer)
      ..free(info);
    SelectObject(memoryDc, previous);
    DeleteObject(HGDIOBJ(bitmap));
    DeleteDC(memoryDc);
    ReleaseDC(null, screenDc);
  }
}
