import 'package:flutter/foundation.dart';
import 'package:todos_core/todos_core.dart';

sealed class LoginState {
  const LoginState();
}

final class LoginIdle extends LoginState {
  const LoginIdle();
}

final class LoginSaving extends LoginState {
  const LoginSaving();
}

final class LoginFailed extends LoginState {
  const LoginFailed(this.error);

  final DomainError error;
}

/// Sign-in with a pasted bearer token. The controller never keeps the token text: it is handed over once and dropped.
/// shortcut: sign-in takes a pasted token, not an OAuth or OIDC flow; move to an authorization-code flow once the server issues one.
final class LoginController extends ChangeNotifier {
  LoginController({required SignIn signIn}) : _signIn = signIn;

  final SignIn _signIn;

  LoginState _state = const LoginIdle();
  bool _disposed = false;

  LoginState get state => _state;

  /// Returns true when the token was stored.
  Future<bool> submit(String rawToken) async {
    _publish(const LoginSaving());
    try {
      await _signIn.execute(rawToken);
    } on DomainError catch (error) {
      _publish(LoginFailed(error));
      return false;
    }
    _publish(const LoginIdle());
    return true;
  }

  void _publish(LoginState next) {
    _state = next;
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
