/// The handoff: everything another device needs to continue the dialogue.
///
/// Two fields, and the reason for each is in the protocol. The `requestState`
/// is the dialogue: sealed by the server, opaque here (the generated
/// [RequestState] has no `implements String`, so even reading it out is a
/// deliberate act). The original tool arguments ride along because an MRTR
/// retry is *the original request plus answers*: the seal is bound to a digest
/// of the arguments, and a retry that changed them would not verify.
///
/// The encoded form has to fit a QR code: byte mode tops out at 2953 bytes,
/// and this payload is an order of magnitude under it.
library;

import 'dart:convert';

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:meta/meta.dart';

@immutable
final class Handoff {
  const Handoff({required this.origin, required this.state});

  /// The opening call's `origin` argument, replayed verbatim on retry.
  final String origin;

  /// The opaque continuation.
  final RequestState state;

  String encode() => jsonEncode({'origin': origin, 'requestState': state.value});

  /// Decodes what a QR or a paste produced, or `null` if it is not a handoff.
  static Handoff? decode(String raw) {
    try {
      final json = jsonDecode(raw);
      if (json is! Map<String, Object?>) return null;
      final origin = json['origin'];
      final state = json['requestState'];
      if (origin is! String || state is! String) return null;
      return Handoff(origin: origin, state: RequestState(state));
    } on FormatException {
      return null;
    }
  }
}
