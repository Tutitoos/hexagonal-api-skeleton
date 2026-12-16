// Ports are declared here, by the layer that needs them. Adapters in todos_infrastructure implement them.

import '../domain/access_token.dart';
import '../domain/todo.dart';
import '../domain/todo_id.dart';
import 'cancellation.dart';

/// Local persistence. Commands go through [update], which runs [change] against the current snapshot while the
/// store holds its writer lock, so no caller can overwrite a concurrent change with a stale copy. A throw changes nothing.
abstract interface class TodoStore {
  Future<List<Todo>> all();

  Future<void> update(List<Todo> Function(List<Todo> current) change);
}

/// The remote API. Sends the local snapshot and returns the server's view.
abstract interface class RemoteTodos {
  Future<List<Todo>> sync(
    List<Todo> todos,
    AccessToken token, {
    CancellationToken? cancellation,
  });
}

/// The stored bearer token. Implementations keep it private to the device.
abstract interface class CredentialStore {
  Future<AccessToken?> token();

  Future<void> save(AccessToken token);

  Future<void> clear();
}

abstract interface class Clock {
  DateTime now();
}

abstract interface class IdGenerator {
  TodoId next();
}
