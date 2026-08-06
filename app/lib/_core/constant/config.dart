/// The constants the app is built around, in one place.
library;

/// The MCP tool this app books through, and the window title it runs under.
///
/// The tool's own name is generated: `toolName` in the generated library is
/// the one the wire carries. This is the human-facing label, which happens to
/// read the same and is allowed to drift from it.
const kAppName = 'book_trip';

/// The default endpoint `make run-http` serves.
///
/// Only a default: the scene runs on an ephemeral port and passes `--server`,
/// and both cards let it be typed over.
const kDefaultServerUrl = 'http://127.0.0.1:8080/mcp';

/// How wide the content column is allowed to get.
///
/// Half a wide monitor is over a thousand pixels across, and a text field that
/// wide is unreadable, on screen and doubly so in a recording.
const kMaxContentWidth = 620.0;
