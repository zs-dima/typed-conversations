// The handoff, end to end minus the screen: encode → QR pixels → decode.
//
// The scan path in the app reads a screenshot; here the "screenshot" is a QR
// rendered straight from the ZXing encoder, so the test proves the codec and
// the decoder agree without needing a display. Sizes are asserted against the
// QR byte-mode limit the article quotes.

import 'dart:convert';
import 'dart:typed_data';

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/handoff/data/qr_decoder.dart';
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:image/image.dart' as img;
import 'package:test/test.dart';

// `img.Image` is the `image` package's pixel buffer, not a Flutter `Image`
// widget: there is no screen for it to be accessible on.
// ignore_for_file: avoid-missing-image-alt
import 'package:zxing2/qrcode.dart';

/// A QR code as PNG bytes, scaled up the way a screen would show it.
Uint8List _qrPng(String content) {
  final code = Encoder.encode(content, .l);
  final matrix = code.matrix!;
  const scale = 4;
  const quiet = scale * 4;
  final size = matrix.width * scale + quiet * 2;
  final image = img.Image(width: size, height: size);
  img.fill(image, color: img.ColorRgb8(255, 255, 255));
  for (var y = 0; y < matrix.height; y++) {
    for (var x = 0; x < matrix.width; x++) {
      if (matrix.get(x, y) == 1) {
        img.fillRect(
          image,
          x1: quiet + x * scale,
          y1: quiet + y * scale,
          x2: quiet + (x + 1) * scale - 1,
          y2: quiet + (y + 1) * scale - 1,
          color: img.ColorRgb8(0, 0, 0),
        );
      }
    }
  }
  return Uint8List.fromList(img.encodePng(image));
}

void main() {
  group('Handoff', () {
    // The shape a real run produces: an rs1 token of the size the reattach
    // scene prints.
    final handoff = Handoff(
      origin: 'TLL',
      state: RequestState('rs1.${'A' * 90}.${'B' * 43}'),
    );

    test('round-trips through its encoded form', () {
      final decoded = Handoff.decode(handoff.encode());
      expect(decoded, isNotNull);
      expect(decoded!.origin, equals('TLL'));
      expect(decoded.state, equals(handoff.state));
    });

    test('fits a QR code with an order of magnitude to spare', () {
      // Byte mode, version 40, level L: 2953 bytes, as claimed in the article.
      // Measured in bytes, which is what `String.length` does not count.
      expect(utf8.encode(handoff.encode()).length, lessThan(2953 ~/ 5));
    });

    test('measures itself in bytes and not in UTF-16 code units', () {
      // One string character, more than one byte: `String.length` under-reports
      // against a byte limit, in the direction that says "it fits".
      const accented = Handoff(
        origin: 'SÃO',
        state: RequestState('rs1.abc.def'),
      );
      final encoded = accented.encode();
      expect(utf8.encode(encoded).length, greaterThan(encoded.length));
    });

    test('rejects text that is not a handoff', () {
      expect(Handoff.decode('not json'), isNull);
      expect(Handoff.decode('{"origin": 7}'), isNull);
      expect(Handoff.decode('{"requestState": "x"}'), isNull);
    });
  });

  group('QR decode', () {
    test('reads back what the encoder wrote', () {
      const handoff = Handoff(
        origin: 'TLL',
        state: RequestState('rs1.payload.tag'),
      );
      final decoded = decodeQrFromPng(_qrPng(handoff.encode()));
      expect(decoded, isNotNull);
      expect(Handoff.decode(decoded!)?.origin, equals('TLL'));
    });

    test('returns null when there is no QR in the pixels', () {
      final blank = img.Image(width: 64, height: 64);
      img.fill(blank, color: img.ColorRgb8(255, 255, 255));
      final bytes = Uint8List.fromList(img.encodePng(blank));
      expect(decodeQrFromPng(bytes), isNull);
    });
  });
}
