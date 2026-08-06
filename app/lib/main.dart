/// The Flutter half of typed-conversations: a booking client whose screens
/// are the generated forms, and whose "back stack" can be a QR code.
///
/// Command-line arguments exist for the video scene (`client scene video`
/// launches two of these side by side):
///
/// ```text
/// --role=first|second    run the autopilot in that role
/// --server=<url>         the MCP endpoint (default http://127.0.0.1:8080/mcp)
/// --window=left|right    take that half of the screen, for a clean recording
/// --window=x,y,w,h       place the window exactly
/// --log=<path>           append autopilot markers to this file
/// ```
library;

import 'package:booking_app/initialization/app_zone.dart';
import 'package:booking_app/initialization/initialization.dart';
import 'package:booking_app/initialization/widget/app_error.dart';
import 'package:flutter/widgets.dart';

void main(List<String> args) => appZone(() async {
  try {
    await $initializeApp(args);
  } on Object catch (error, stackTrace) {
    logZoneError(error, stackTrace);
    runApp(AppError(error: error));
  }
});
