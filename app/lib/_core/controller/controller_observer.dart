/// Where a controller's life story goes.
///
/// `DialogueController` names each round it runs (`handle(..., name:
/// 'submit')`); without an observer those names go nowhere.
///
/// `dart:developer`, not a logging package: `docs/SCOPE.md` §3.2 allows
/// neither `package:l` nor Sentry here.
library;

import 'dart:developer';

import 'package:control/control.dart';

/// {@template controller_observer}
/// Logs what every controller does, in order.
/// {@endtemplate}
final class ControllerObserver implements IControllerObserver {
  /// The name every entry is filed under, so DevTools can filter to it.
  static const _channel = 'dialogue';

  /// {@macro controller_observer}
  const ControllerObserver();

  @override
  void onCreate(Controller controller) => log('${controller.name} | created', name: _channel);

  @override
  void onDispose(Controller controller) => log('${controller.name} | disposed', name: _channel);

  @override
  void onHandler(HandlerContext context) => log('${context.controller.name}.${context.name} | started', name: _channel);

  @override
  void onStateChanged<S extends Object>(StateController<S> controller, S prevState, S nextState) =>
      log('${controller.name} | $prevState -> $nextState', name: _channel);

  @override
  void onError(Controller controller, Object error, StackTrace stackTrace) =>
      log('${controller.name} | failed', name: _channel, error: error, stackTrace: stackTrace);
}
