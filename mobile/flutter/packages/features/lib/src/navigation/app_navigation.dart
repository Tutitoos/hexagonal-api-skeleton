import 'package:flutter/foundation.dart';
import 'package:todos_core/todos_core.dart';

/// Screens pushed on top of the todo list, which is always the root. A sealed type, so every screen is handled.
sealed class AppRoute {
  const AppRoute();
}

final class AppRouteTodo extends AppRoute {
  const AppRouteTodo(this.id);

  final TodoId id;
}

final class AppRouteLogin extends AppRoute {
  const AppRouteLogin();
}

/// Navigation stack. Only links the strict core parser accepts change it; a link never creates or changes data.
final class AppNavigation extends ChangeNotifier {
  AppNavigation();

  List<AppRoute> _path = const [];

  List<AppRoute> get path => List.unmodifiable(_path);

  /// The route on screen, or null when the todo list is the root.
  AppRoute? get top => _path.isEmpty ? null : _path.last;

  /// Applies a link the platform handed over. Anything the parser rejects is ignored.
  void handleLink(String? rawLink) {
    if (rawLink == null) return;
    final link = DeepLink.parse(rawLink);
    if (link == null) return;
    _path = switch (link) {
      ListRoute() => const [],
      TodoRoute(:final id) => [AppRouteTodo(id)],
    };
    notifyListeners();
  }

  void open(TodoId id) => _push(AppRouteTodo(id));

  void openLogin() => _push(const AppRouteLogin());

  void pop() {
    if (_path.isEmpty) return;
    _path = _path.sublist(0, _path.length - 1);
    notifyListeners();
  }

  void finishSignIn() {
    _path = const [];
    notifyListeners();
  }

  void _push(AppRoute route) {
    _path = [..._path, route];
    notifyListeners();
  }
}
