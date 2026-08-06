/// A visible cursor that presses real buttons.
///
/// The scripted run used to call the controller directly, which made the
/// recording hard to follow: forms changed with nothing on screen to explain
/// why. This drives the app the way a person does: it moves a drawn cursor
/// onto a control and dispatches genuine `PointerEvent`s at that point.
///
/// Genuine matters. The events go through `handlePointerEvent`, so Flutter
/// hit-tests them itself: the button highlights on hover, ripples on press,
/// and its `onPressed` runs because it really was pressed. Nothing about the
/// recording is staged except the timing.
library;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

/// Where the cursor is, and whether it is pressing.
class DemoPointer extends ChangeNotifier {
  int _pointer = 1;
  Offset? _position;

  /// The cursor's place on screen, in logical pixels; `null` before its first
  /// move, when nothing should be drawn.
  Offset? get position => _position;
  bool _pressing = false;

  bool get pressing => _pressing;

  int _clicks = 0;

  /// How many times it has clicked: the ripple animates off this, so each
  /// press gets its own.
  int get clicks => _clicks;

  /// Moves onto [key]'s centre and clicks it.
  ///
  /// Returns `false` if the control is not on screen: a scripted run that
  /// aims at a button that is not there should fail loudly rather than
  /// silently do nothing.
  Future<bool> tap(GlobalKey key) async {
    final target = _centreOf(key);
    if (target == null) return false;
    await moveTo(target);
    await _click(target);
    return true;
  }

  /// Slides off the bottom of the screen and stops being drawn.
  ///
  /// Called when a window's part of the scene is over. It is not only tidy:
  /// the window that just pressed "save" is about to show a QR code, and the
  /// other window reads that code off the screen: a cursor resting on top of
  /// it would occlude the modules under it.
  Future<void> leave() async {
    final at = _position;
    if (at == null) return;
    await moveTo(Offset(at.dx, at.dy + 620), milliseconds: 380);
    _position = null;
    notifyListeners();
  }

  /// Travels to a point, hovering as it goes so anything under the path
  /// lights up the way it would for a real mouse.
  Future<void> moveTo(Offset target, {int milliseconds = 460}) async {
    const steps = 28;
    final from = _position ?? Offset(target.dx, target.dy + 260);
    final frame = Duration(milliseconds: milliseconds ~/ steps);

    for (var step = 1; step <= steps; step++) {
      final t = Curves.easeInOutCubic.transform(step / steps);
      _position = Offset.lerp(from, target, t);
      notifyListeners();
      _send(PointerHoverEvent(position: _position!, kind: .mouse));
      await Future<void>.delayed(frame);
    }
  }

  Future<void> _click(Offset target) async {
    final pointer = _pointer++;
    _pressing = true;
    _clicks++;
    notifyListeners();

    _send(
      PointerDownEvent(
        pointer: pointer,
        position: target,
        kind: .mouse,
      ),
    );
    // Long enough for the ripple to be visible in a 30 fps recording.
    await Future<void>.delayed(const Duration(milliseconds: 160));
    _send(
      PointerUpEvent(
        pointer: pointer,
        position: target,
        kind: .mouse,
      ),
    );

    _pressing = false;
    notifyListeners();
    await Future<void>.delayed(const Duration(milliseconds: 120));
  }

  void _send(PointerEvent event) => WidgetsBinding.instance.handlePointerEvent(event);

  static Offset? _centreOf(GlobalKey key) {
    final box = key.currentContext?.findRenderObject();
    if (box is! RenderBox || !box.hasSize) return null;
    return box.localToGlobal(box.size.center(.zero));
  }
}

/// The cursor itself: an orange disc that shrinks as it presses, and throws a
/// ring outwards each time it clicks.
///
/// Drawn by the app, not by the operating system, because the recorder is told
/// to leave the real cursor out. Orange because it is the one hue the app's
/// green palette never uses, so it cannot be mistaken for the interface.
class DemoCursor extends StatelessWidget {
  const DemoCursor({required this.pointer, super.key});

  /// Vivid enough to read against mint, dark green and white alike.
  static const _accent = Color(0xFFFF6A13);

  static const _core = 26.0;
  static const _ripple = 96.0;

  final DemoPointer pointer;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: ListenableBuilder(
      listenable: pointer,
      builder: (context, _) {
        final at = pointer.position;
        if (at == null) return const SizedBox.shrink();
        return Stack(
          children: [
            if (pointer.clicks > 0) _Ripple(key: ValueKey(pointer.clicks), at: at),
            Positioned(
              left: at.dx - _core / 2,
              top: at.dy - _core / 2,
              child: AnimatedScale(
                duration: const Duration(milliseconds: 110),
                scale: pointer.pressing ? 0.7 : 1,
                child: Container(
                  width: _core,
                  height: _core,
                  decoration: const BoxDecoration(
                    shape: .circle,
                    color: _accent,
                    border: .fromBorderSide(
                      BorderSide(color: Colors.white, width: 3),
                    ),
                    boxShadow: [
                      BoxShadow(
                        blurRadius: 8,
                        spreadRadius: 1,
                        color: Colors.black38,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ],
        );
      },
    ),
  );
}

/// One click, thrown outwards and faded. Keyed by the click count, so every
/// press restarts it rather than continuing the last one.
class _Ripple extends StatelessWidget {
  const _Ripple({required this.at, super.key});

  final Offset at;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: const Duration(milliseconds: 480),
    curve: Curves.easeOutCubic,
    builder: (context, t, _) {
      final size = DemoCursor._core + (DemoCursor._ripple - DemoCursor._core) * t;
      return Positioned(
        left: at.dx - size / 2,
        top: at.dy - size / 2,
        child: Opacity(
          opacity: (1 - t) * 0.85,
          child: Container(
            width: size,
            height: size,
            decoration: BoxDecoration(
              shape: .circle,
              border: .all(
                color: DemoCursor._accent,
                width: (1 - t) * 4 + 1,
              ),
            ),
          ),
        ),
      );
    },
  );
}
