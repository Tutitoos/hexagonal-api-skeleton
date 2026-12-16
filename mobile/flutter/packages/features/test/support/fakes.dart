import 'dart:async';

import 'package:todos_core/todos_core.dart';
import 'package:todos_features/todos_features.dart';

final DateTime fixtureEpoch = DateTime.utc(2027, 1, 15, 9);

TodoId fixedId(int n) {
  final id = TodoId.tryParse(
    '00000000-0000-0000-0000-${n.toString().padLeft(12, '0')}',
  );
  if (id == null) throw StateError('fixture id $n is not canonical');
  return id;
}

Todo todo(
  int n, {
  String title = 'Task',
  int minutes = 0,
  bool completed = false,
}) {
  final created = fixtureEpoch.add(Duration(minutes: minutes));
  return Todo(
    id: fixedId(n),
    title: title,
    createdAt: created,
    state: completed
        ? TodoCompleted(created.add(const Duration(seconds: 1)))
        : const TodoOpen(),
  );
}

final class MemoryTodoStore implements TodoStore {
  MemoryTodoStore([List<Todo> initial = const []]) : _todos = List.of(initial);

  List<Todo> _todos;
  DomainError? failure;

  @override
  Future<List<Todo>> all() async {
    if (failure != null) throw failure!;
    return List.of(_todos);
  }

  @override
  Future<void> update(List<Todo> Function(List<Todo> current) change) async {
    if (failure != null) throw failure!;
    _todos = change(List.of(_todos));
  }
}

/// Answers sync with [response], or fails with [failure]; can hold the answer until the test releases it.
final class ScriptedRemote implements RemoteTodos {
  ScriptedRemote({this.response = const [], this.failure});

  final List<Todo> response;
  final DomainError? failure;
  Completer<void>? gate;
  final Completer<void> entered = Completer<void>();
  bool cancelledSeen = false;

  @override
  Future<List<Todo>> sync(
    List<Todo> todos,
    AccessToken token, {
    CancellationToken? cancellation,
  }) async {
    if (!entered.isCompleted) entered.complete();
    final hold = gate;
    if (hold != null) {
      await hold.future;
    }
    if (cancellation?.isCancelled ?? false) cancelledSeen = true;
    cancellation?.throwIfCancelled();
    if (failure != null) throw failure!;
    return response;
  }
}

final class MemoryCredentials implements CredentialStore {
  MemoryCredentials([this.stored]);

  AccessToken? stored;

  @override
  Future<AccessToken?> token() async => stored;

  @override
  Future<void> save(AccessToken token) async => stored = token;

  @override
  Future<void> clear() async => stored = null;
}

final class FixedClock implements Clock {
  const FixedClock();

  @override
  DateTime now() => fixtureEpoch;
}

final class SequentialIds implements IdGenerator {
  int _next = 0;

  @override
  TodoId next() => fixedId(++_next);
}

const String secret = 'tok-fixture-9f3a1c';

AccessToken fixtureToken() => AccessToken.parse(secret);

/// Builds the use cases over one store, the way the composition root does.
AppServices servicesFor({
  required MemoryTodoStore store,
  required MemoryCredentials credentials,
  ScriptedRemote? remote,
}) {
  final rem = remote ?? ScriptedRemote();
  return AppServices(
    listTodos: ListTodos(store),
    addTodo: AddTodo(store, const FixedClock(), SequentialIds()),
    completeTodo: CompleteTodo(store, const FixedClock()),
    syncTodos: SyncTodos(store, rem, credentials),
    signIn: SignIn(credentials),
    signOut: SignOut(credentials),
  );
}
