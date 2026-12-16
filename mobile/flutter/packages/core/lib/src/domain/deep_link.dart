import 'todo_id.dart';

/// The only links the app acts on. Parsing is strict and yields a fixed route: the URL itself is never forwarded.
/// shortcut: custom scheme with two routes and no app links; move to verified app links before links are shared outside the app.
sealed class DeepLink {
  const DeepLink();

  static const int maxLength = 128;
  static const String _prefix = 'todos://';
  static final RegExp _allowed = RegExp(r'^[a-z0-9A-F:/-]+$');

  /// Accepts `todos://list` and `todos://todo/<uuid>` only: lowercase route words, ASCII, no percent-encoding,
  /// query, fragment, port, user info or trailing segments.
  static DeepLink? parse(String raw) {
    if (raw.length > maxLength ||
        !raw.startsWith(_prefix) ||
        !_allowed.hasMatch(raw)) {
      return null;
    }
    final segments = raw.substring(_prefix.length).split('/');
    if (segments.length == 1 && segments[0] == 'list') {
      return const ListRoute();
    }
    if (segments.length == 2 && segments[0] == 'todo') {
      final id = TodoId.tryParse(segments[1]);
      return id == null ? null : TodoRoute(id);
    }
    return null;
  }
}

final class ListRoute extends DeepLink {
  const ListRoute();
}

final class TodoRoute extends DeepLink {
  const TodoRoute(this.id);

  final TodoId id;
}
