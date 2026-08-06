/// The zone everything else runs inside.
///
/// Outermost in `main`, because a zone only catches what is started within it,
/// including a future nobody awaited. The framework's own two error hooks need
/// a binding, so `$initializeApp` installs them instead.
///
/// Without it, an error off the main path prints to a console a GUI-subsystem
/// build does not have, and `make video` records a window that quietly stopped.
library;

import 'dart:async';
import 'dart:developer';

import 'package:flutter/foundation.dart';

/// The name every entry is filed under, so DevTools can filter to it.
///
/// `k`-prefixed because it is top-level; the observer's equivalent is a class
/// member and needs no prefix.
const _kChannel = 'zone';

/// Catch all application errors and log them.
void appZone(AsyncCallback body) => runZonedGuarded(body, logZoneError);

/// Reports an error the zone caught.
///
/// Also the handler `$initializeApp` gives [FlutterError.onError] and
/// [PlatformDispatcher.onError], so that all three paths read alike in a log.
void logZoneError(Object error, StackTrace stackTrace) =>
    log('uncaught', name: _kChannel, error: error, stackTrace: stackTrace);
