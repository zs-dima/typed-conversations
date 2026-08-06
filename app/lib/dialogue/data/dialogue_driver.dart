/// The round driver: this client's half of MRTR, driven by hand.
///
/// `mcp_dart` can run the whole retry loop itself (`callTool` resolves
/// `inputRequests` through `onElicitRequest` and retries internally). This app
/// deliberately does not use that loop: holding the `requestState` between
/// rounds is the point: it is what "Save & continue elsewhere" writes into the
/// QR, so each round is one explicit `tools/call`, built the way the SDK builds
/// its own: original arguments every time, plus the answers and the echoed
/// state.
///
/// The `requestState` is held as the generated [RequestState] extension type
/// and never inspected: *"Clients MUST NOT inspect, parse, modify, or make any
/// assumptions about the `requestState` contents."*
library;

import 'package:booking_app/_core/generated/booking_dialogue.dart' as gen;
import 'package:booking_app/handoff/model/handoff.dart';
import 'package:mcp_dart/mcp_dart.dart';
import 'package:meta/meta.dart';

/// What one round produced.
@immutable
sealed class RoundOutcome {
  const RoundOutcome();
}

/// The server asked (or re-asked) a form; `key` names it in `inputRequests`.
final class RoundAsked extends RoundOutcome {
  const RoundAsked({required this.key, required this.reasked});

  final String key;

  /// True when this round was already asked once: the spec's re-ask path.
  final bool reasked;
}

/// The dialogue completed.
final class RoundBooked extends RoundOutcome {
  const RoundBooked(this.booking);

  final gen.Booking booking;
}

/// {@template dialogue_driver}
/// One dialogue's worth of rounds against one server.
///
/// An interface because the controller above it should be testable without a
/// socket: the state machine and the transport fail in different ways, and a
/// fake that answers rounds from a script tells them apart.
/// {@endtemplate}
abstract interface class IDialogueDriver {
  /// Opens the transport. Every other method needs this to have run.
  Future<void> connect();

  /// The opening round, or after a restore the round the state names.
  Future<RoundOutcome> open();

  /// Answers the current round with accepted content.
  Future<RoundOutcome> answer(Map<String, Object?> content);

  /// Declines the current round; the server asks it again.
  Future<RoundOutcome> decline();

  /// The dialogue, parked in a string, or `null` before the first round.
  Handoff? save();

  /// Drops the transport. Safe to call more than once.
  Future<void> close();
}

/// {@macro dialogue_driver}
final class DialogueDriver implements IDialogueDriver {
  /// {@macro dialogue_driver}
  DialogueDriver({required this.serverUrl, required this.origin, gen.RequestState? state})
    : _state = state; // ignore: prefer_initializing_formals

  /// Rebuilds a driver from a handoff, on any instance sharing the seal key.
  factory DialogueDriver.restored({
    required String serverUrl,
    required Handoff handoff,
  }) => DialogueDriver(
    serverUrl: serverUrl,
    origin: handoff.origin,
    state: handoff.state,
  );

  McpClient? _client;

  gen.RequestState? _state;
  String? _askedKey;
  final String serverUrl;

  /// Replayed on every round: the retry is the original request plus answers.
  final String origin;

  /// The dialogue, parked in a string.
  ///
  /// Only meaningful once a round has been asked; the driver still owns the
  /// live connection, but nothing about the dialogue lives in it.
  @override
  Handoff? save() {
    final state = _state;
    if (state == null) return null;
    return Handoff(origin: origin, state: state);
  }

  @override
  Future<void> connect() async {
    final client = McpClient(
      const Implementation(name: 'typed-conversations-app', version: '1.0.0'),
      options: const McpClientOptions(
        protocol: .require2026,
        capabilities: ClientCapabilities(
          // Server Requirement 7: the form below is only ever asked because
          // this line declares we can answer it.
          elicitation: ClientElicitation.formOnly(),
        ),
      ),
    );
    await client.connect(StreamableHttpClientTransport(Uri.parse(serverUrl)));
    _client = client;
  }

  /// The opening round, or after a restore the round the state names:
  /// a retry with no answers makes the server re-ask whatever it was asking.
  @override
  Future<RoundOutcome> open() => _round(null);

  /// Answers the current round with accepted content.
  @override
  Future<RoundOutcome> answer(Map<String, Object?> content) => _respond('accept', content: content);

  /// Declines the current round; the server asks it again.
  @override
  Future<RoundOutcome> decline() => _respond('decline');

  @override
  Future<void> close() async {
    await _client?.close();
    _client = null;
  }

  Future<RoundOutcome> _respond(String action, {Map<String, Object?>? content}) {
    final key = _askedKey;
    if (key == null) {
      throw StateError('no round has been asked');
    }
    final result = ElicitResult(action: action, content: content);
    return _round({key: InputResponse.fromResult(result)});
  }

  Future<RoundOutcome> _round(InputResponses? responses) async {
    final client = _client;
    if (client == null) {
      throw StateError('not connected');
    }

    final result = await client.request<BaseResultData>(
      JsonRpcCallToolRequest(
        id: -1,
        params: CallToolRequest(
          name: gen.toolName,
          // The wire key is generated, so renaming the field in the contract
          // breaks this call site at analysis time, not at the first call.
          arguments: gen.BookTrip(origin: origin).toJson(),
          inputResponses: responses,
          requestState: _state?.value,
        ).toJson(),
      ),
      _parse,
    );

    if (result is InputRequiredResult) {
      // Client Requirement 2: *"if the InputRequiredResult does not contain a
      // requestState field, the client MUST NOT include one in the retry"*.
      // Echoing the previous round's state would re-open the phase before this
      // one and re-ask until the SDK's round limit stopped it.
      final state = result.requestState;
      if (state == null) {
        throw StateError(
          'input_required carried no requestState; this dialogue cannot be continued, '
          'and echoing the previous one is forbidden',
        );
      }
      _state = gen.RequestState(state);
      final key = result.inputRequests?.keys.firstOrNull;
      if (key == null) {
        throw StateError('input_required with nothing requested');
      }
      // The spec's re-ask path. Read before `_askedKey` moves on.
      final reasked = key == _askedKey;
      _askedKey = key;
      return RoundAsked(key: key, reasked: reasked);
    }

    if (result is CallToolResult) {
      final structured = result.structuredContent;
      if (structured == null) {
        throw StateError('a completed booking carries structuredContent');
      }
      _askedKey = null;
      return RoundBooked(gen.Booking.fromJson(structured));
    }

    throw StateError('unexpected result ${result.runtimeType}');
  }

  /// Both terminal shapes of one `tools/call`, told apart by `resultType`,
  /// the field the 2026-07-28 revision put on every result.
  ///
  /// Matched by name in both directions rather than "input_required, else
  /// complete". `resultType` is an open string, not a closed sum — the Rust
  /// SDK's own tests round-trip an unknown one — so the else branch would parse
  /// a result this client has never heard of as a finished booking.
  static BaseResultData _parse(Map<String, dynamic> json) => switch (json['resultType']) {
    resultTypeInputRequired => InputRequiredResult.fromJson(json),
    resultTypeComplete => CallToolResult.fromJson(json),
    final other => throw StateError('unknown resultType `$other`'),
  };
}
