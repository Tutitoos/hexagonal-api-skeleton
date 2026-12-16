import '../domain/access_token.dart';
import '../domain/domain_error.dart';
import '../domain/todo.dart';
import '../domain/todo_id.dart';
import '../domain/todo_merge.dart';
import '../ports/cancellation.dart';
import '../ports/ports.dart';

/// Read model returned by queries. Carries no behaviour, so presentation cannot mutate domain state.
final class TodoSummary {
  const TodoSummary({
    required this.id,
    required this.title,
    required this.isCompleted,
    required this.createdAt,
  });

  final TodoId id;
  final String title;
  final bool isCompleted;
  final DateTime createdAt;
}

/// Command: creates an open todo and returns only its id.
final class AddTodo {
  const AddTodo(this._store, this._clock, this._ids);

  final TodoStore _store;
  final Clock _clock;
  final IdGenerator _ids;

  Future<TodoId> execute(String rawTitle) async {
    final todo = Todo.create(
      id: _ids.next(),
      rawTitle: rawTitle,
      createdAt: _clock.now(),
    );
    await _store.update((current) {
      if (current.length >= TodoLimits.maxCount) throw const TooManyTodos();
      return [...current, todo];
    });
    return todo.id;
  }
}

/// Command: marks one todo completed. Completing a completed todo succeeds and keeps its first completion time.
final class CompleteTodo {
  const CompleteTodo(this._store, this._clock);

  final TodoStore _store;
  final Clock _clock;

  Future<void> execute(TodoId id) async {
    final completedAt = _clock.now();
    await _store.update((current) {
      if (!current.any((todo) => todo.id == id)) throw const TodoNotFound();
      return [
        for (final todo in current)
          todo.id == id ? todo.complete(completedAt) : todo,
      ];
    });
  }
}

/// Query: every todo as a read model, open ones first, then oldest first, ties broken by id.
final class ListTodos {
  const ListTodos(this._store);

  final TodoStore _store;

  Future<List<TodoSummary>> execute() async {
    final todos = [...await _store.all()]
      ..sort((a, b) {
        if (a.isCompleted != b.isCompleted) return a.isCompleted ? 1 : -1;
        return compareByCreation(a, b);
      });
    return [
      for (final todo in todos)
        TodoSummary(
          id: todo.id,
          title: todo.title,
          isCompleted: todo.isCompleted,
          createdAt: todo.createdAt,
        ),
    ];
  }
}

/// Command: exchanges snapshots with the remote API and merges the answer into the local list.
/// Fails closed: without a stored credential it makes no remote call and changes nothing.
/// A cancelled sync throws [Cancelled] and changes nothing.
final class SyncTodos {
  const SyncTodos(this._store, this._remote, this._credentials);

  final TodoStore _store;
  final RemoteTodos _remote;
  final CredentialStore _credentials;

  Future<void> execute({CancellationToken? cancellation}) async {
    final token = await _credentials.token();
    if (token == null) throw const NotAuthenticated();
    cancellation?.throwIfCancelled();
    final local = await _store.all();
    final remoteTodos = await _remote.sync(
      local,
      token,
      cancellation: cancellation,
    );
    cancellation?.throwIfCancelled();
    // Merge into the current snapshot, not `local`, so todos added while the request was in flight survive.
    await _store.update((current) => TodoMerge.merge(current, remoteTodos));
  }
}

/// Command: validates a bearer token and stores it. A rejected token never reaches the store.
final class SignIn {
  const SignIn(this._credentials);

  final CredentialStore _credentials;

  Future<void> execute(String rawToken) async {
    await _credentials.save(AccessToken.parse(rawToken));
  }
}

/// Command: forgets the bearer token. Local todos stay on the device.
final class SignOut {
  const SignOut(this._credentials);

  final CredentialStore _credentials;

  Future<void> execute() async {
    await _credentials.clear();
  }
}
