/// ZXing over a frame of pixels: the decoding half of the handoff, with no
/// platform underneath it.
///
/// Split from the capture. The capture is Win32 and cannot run, or even be
/// linked, anywhere else; the decoder is arithmetic over an
/// `Int32List` and is the only half with a test. Keeping them apart means the
/// test tree never imports `package:win32`, so `flutter test` is honest about
/// what it is exercising on a machine that has no Windows.
library;

import 'dart:typed_data';

import 'package:image/image.dart' as img;
import 'package:zxing2/qrcode.dart';

/// Decodes the first QR code in a frame of `0x00RRGGBB` pixels, or `null`.
///
/// Both binarizers are tried, both with `tryHarder`. A desktop screenshot is
/// an unkind input: a few hundred pixels of QR inside a few million pixels of
/// everything else, so the detector needs its patient setting, and the two
/// binarizers disagree often enough to be worth trying in turn.
String? decodeQrFromPixels(int width, int height, Int32List pixels) {
  final source = RGBLuminanceSource(width, height, pixels);
  final hints = DecodeHints()..put(.tryHarder);
  for (final binarizer in [
    HybridBinarizer(source),
    GlobalHistogramBinarizer(source),
  ]) {
    try {
      return QRCodeReader().decode(BinaryBitmap(binarizer), hints: hints).text;
    } on Exception {
      // Not found under this binarizer; try the next.
    }
  }
  return null;
}

/// The same decode, from PNG bytes: what the tests feed it.
String? decodeQrFromPng(Uint8List bytes) {
  final image = img.decodePng(bytes);
  if (image == null) return null;

  final rgba = image.convert(numChannels: 4);
  // `bgra` on a little-endian machine is `0xAARRGGBB` read as an int, which
  // is the layout ZXing expects. `abgr` would put red where alpha belongs.
  final pixels = rgba.getBytes(order: img.ChannelOrder.bgra).buffer.asInt32List();
  return decodeQrFromPixels(rgba.width, rgba.height, pixels);
}
