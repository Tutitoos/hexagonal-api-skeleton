import 'dart:developer' as developer;

/// The only infrastructure file that writes logs. Callers pass a static area and event name, never a token, title,
/// URL or response body.
abstract final class Logger {
  static void warn(String area, String event) =>
      developer.log(event, name: 'todos.$area', level: 900);

  static void error(String area, String event) =>
      developer.log(event, name: 'todos.$area', level: 1000);
}
