/// Where the screens find the dialogue.
///
/// `package:control` already ships the boundary: `ControllerScope` is an
/// `InheritedWidget` over a controller, and `StateConsumer` resolves its
/// controller from one when none is passed. So this file is only the reading
/// end of it: `context.dialogue`, in place of a controller threaded through
/// every widget between the screen and the buttons.
library;

import 'package:booking_app/dialogue/controller/dialogue_controller.dart';
import 'package:control/control.dart';
import 'package:flutter/widgets.dart';

/// The dialogue of the closest enclosing `ControllerScope`.
extension DialogueScopeX on BuildContext {
  /// {@macro dialogue_controller}
  ///
  /// `ControllerScope` is marked experimental in every published `control`,
  /// and is used anyway: the alternative is a hand-written `InheritedWidget`
  /// that would do strictly less. The exposure is two lines, this one and the
  /// scope in `_core/app_widget.dart`.
  // ignore: experimental_member_use
  DialogueController get dialogue => controllerOf<DialogueController>();
}
