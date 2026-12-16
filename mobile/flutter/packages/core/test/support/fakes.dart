import 'package:todos_core/todos_core.dart';

final DateTime fixtureEpoch = DateTime.utc(2027, 1, 15, 9);

/// A todo id whose value is [n] in canonical form, so tests can name todos by number.
TodoId fixedId(int n) => TodoId.tryParse(
  '00000000-0000-0000-0000-${n.toString().padLeft(12, '0')}',
)!;

const String secret = 'tok-fixture-9f3a1c';

AccessToken fixtureToken([String raw = secret]) => AccessToken.parse(raw);

/// A todo created [minutes] after the fixture epoch; a completed one finishes one second later.
Todo makeTodo(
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

final class FixedClock implements Clock {
  const FixedClock([this.instant]);

  final DateTime? instant;

  @override
  DateTime now() => instant ?? fixtureEpoch;
}

/// Hands out [fixedId] values 1, 2, 3 ... in call order.
final class SequentialIds implements IdGenerator {
  int _next = 0;

  @override
  TodoId next() => fixedId(++_next);
}

final class InMemoryTodoStore implements TodoStore {
  InMemoryTodoStore([List<Todo> initial = const []])
    : _todos = List.of(initial);

  List<Todo> _todos;

  @override
  Future<List<Todo>> all() async => List.of(_todos);

  @override
  Future<void> update(List<Todo> Function(List<Todo> current) change) async {
    _todos = change(List.of(_todos));
  }
}

final class FakeRemote implements RemoteTodos {
  FakeRemote({this.response = const [], this.failure, this.beforeReturning});

  final List<Todo> response;
  final DomainError? failure;
  final Future<void> Function()? beforeReturning;
  final List<({List<Todo> todos, String token})> requests = [];

  @override
  Future<List<Todo>> sync(
    List<Todo> todos,
    AccessToken token, {
    CancellationToken? cancellation,
  }) async {
    requests.add((todos: todos, token: token.reveal()));
    await beforeReturning?.call();
    if (failure != null) throw failure!;
    return response;
  }
}

final class FakeCredentials implements CredentialStore {
  FakeCredentials([this.stored]);

  AccessToken? stored;

  @override
  Future<AccessToken?> token() async => stored;

  @override
  Future<void> save(AccessToken token) async {
    stored = token;
  }

  @override
  Future<void> clear() async {
    stored = null;
  }
}
