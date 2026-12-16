import 'package:test/test.dart';
import 'package:todos_core/todos_core.dart';

import '../support/fakes.dart';

void main() {
  group('AddTodo', () {
    test('adds an open todo and returns only its id', () async {
      final store = InMemoryTodoStore();

      final id = await AddTodo(
        store,
        const FixedClock(),
        SequentialIds(),
      ).execute('  Buy milk ');

      final stored = (await store.all()).single;
      expect(id, fixedId(1));
      expect(stored.title, 'Buy milk');
      expect(stored.isCompleted, isFalse);
      expect(stored.createdAt, fixtureEpoch);
    });

    test('an invalid title fails and leaves the store untouched', () async {
      final existing = makeTodo(1);
      final store = InMemoryTodoStore([existing]);

      await expectLater(
        AddTodo(store, const FixedClock(), SequentialIds()).execute('   '),
        throwsA(isA<InvalidTitle>()),
      );
      expect(await store.all(), [existing]);
    });

    test('refuses to grow past the limit', () async {
      final store = InMemoryTodoStore([
        for (var n = 1; n <= TodoLimits.maxCount; n++) makeTodo(n),
      ]);

      await expectLater(
        AddTodo(store, const FixedClock(), SequentialIds()).execute('one more'),
        throwsA(isA<TooManyTodos>()),
      );
      expect((await store.all()).length, TodoLimits.maxCount);
    });
  });

  group('CompleteTodo', () {
    test('marks the todo completed at the clock time', () async {
      final store = InMemoryTodoStore([makeTodo(1)]);

      await CompleteTodo(store, const FixedClock()).execute(fixedId(1));

      expect((await store.all()).single.state, TodoCompleted(fixtureEpoch));
    });

    test('completing again keeps the first completion time', () async {
      final store = InMemoryTodoStore([makeTodo(1)]);

      await CompleteTodo(store, FixedClock(fixtureEpoch)).execute(fixedId(1));
      await CompleteTodo(
        store,
        FixedClock(fixtureEpoch.add(const Duration(hours: 1))),
      ).execute(fixedId(1));

      expect((await store.all()).single.state, TodoCompleted(fixtureEpoch));
    });

    test('an unknown id fails and leaves the store untouched', () async {
      final existing = makeTodo(1);
      final store = InMemoryTodoStore([existing]);

      await expectLater(
        CompleteTodo(store, const FixedClock()).execute(fixedId(99)),
        throwsA(isA<TodoNotFound>()),
      );
      expect(await store.all(), [existing]);
    });
  });

  group('ListTodos', () {
    test('lists open todos first, then oldest first', () async {
      final store = InMemoryTodoStore([
        makeTodo(1, title: 'done late', minutes: 5, completed: true),
        makeTodo(2, title: 'open newer', minutes: 3),
        makeTodo(3, title: 'open oldest', minutes: 1),
        makeTodo(4, title: 'done early', completed: true),
      ]);

      final summaries = await ListTodos(store).execute();

      expect(summaries.map((s) => s.title), [
        'open oldest',
        'open newer',
        'done early',
        'done late',
      ]);
      expect(summaries.map((s) => s.isCompleted), [false, false, true, true]);
    });
  });

  group('SyncTodos', () {
    test('fails closed without a credential: no request, no change', () async {
      final existing = makeTodo(1);
      final store = InMemoryTodoStore([existing]);
      final remote = FakeRemote(response: [makeTodo(2)]);

      await expectLater(
        SyncTodos(store, remote, FakeCredentials()).execute(),
        throwsA(isA<NotAuthenticated>()),
      );
      expect(remote.requests, isEmpty);
      expect(await store.all(), [existing]);
    });

    test(
      'sends the local snapshot with the token and merges the server view',
      () async {
        final local = makeTodo(1);
        final serverOnly = makeTodo(2, minutes: 2);
        final store = InMemoryTodoStore([local]);
        final remote = FakeRemote(response: [local, serverOnly]);

        await SyncTodos(
          store,
          remote,
          FakeCredentials(fixtureToken()),
        ).execute();

        expect(remote.requests.single.token, secret);
        expect(remote.requests.single.todos, [local]);
        expect(await store.all(), [local, serverOnly]);
      },
    );

    test('running twice changes nothing the second time', () async {
      final store = InMemoryTodoStore([makeTodo(1)]);
      final remote = FakeRemote(
        response: [makeTodo(2, minutes: 2, completed: true)],
      );
      final useCase = SyncTodos(store, remote, FakeCredentials(fixtureToken()));

      await useCase.execute();
      final afterFirst = await store.all();
      await useCase.execute();

      expect(await store.all(), afterFirst);
    });

    test('keeps todos added while the request was in flight', () async {
      final store = InMemoryTodoStore([makeTodo(1)]);
      final added = makeTodo(3, minutes: 9);
      final remote = FakeRemote(
        response: [makeTodo(2, minutes: 2)],
        beforeReturning: () => store.update((current) => [...current, added]),
      );

      await SyncTodos(store, remote, FakeCredentials(fixtureToken())).execute();

      expect((await store.all()).map((t) => t.id), [
        fixedId(1),
        fixedId(2),
        fixedId(3),
      ]);
    });

    test('a cancelled sync throws Cancelled and changes nothing', () async {
      final existing = makeTodo(1);
      final store = InMemoryTodoStore([existing]);
      final cancellation = CancellationToken();
      final remote = FakeRemote(
        response: [makeTodo(2)],
        beforeReturning: () async => cancellation.cancel(),
      );

      await expectLater(
        SyncTodos(
          store,
          remote,
          FakeCredentials(fixtureToken()),
        ).execute(cancellation: cancellation),
        throwsA(isA<Cancelled>()),
      );
      expect(await store.all(), [existing]);
    });

    test('a remote rejection propagates and changes nothing', () async {
      final existing = makeTodo(1);
      final store = InMemoryTodoStore([existing]);

      await expectLater(
        SyncTodos(
          store,
          FakeRemote(failure: const RemoteRejected()),
          FakeCredentials(fixtureToken()),
        ).execute(),
        throwsA(isA<RemoteRejected>()),
      );
      expect(await store.all(), [existing]);
    });

    test(
      'a revoked token surfaces as NotAuthenticated and keeps the credential',
      () async {
        final credentials = FakeCredentials(fixtureToken());

        await expectLater(
          SyncTodos(
            InMemoryTodoStore(),
            FakeRemote(failure: const NotAuthenticated()),
            credentials,
          ).execute(),
          throwsA(isA<NotAuthenticated>()),
        );
        expect(credentials.stored?.reveal(), secret);
      },
    );
  });

  group('credential use cases', () {
    test('sign-in stores a valid token', () async {
      final credentials = FakeCredentials();

      await SignIn(credentials).execute(secret);

      expect(credentials.stored?.reveal(), secret);
    });

    test('sign-in rejects a malformed token and stores nothing', () async {
      final credentials = FakeCredentials();

      await expectLater(
        SignIn(credentials).execute('bad token'),
        throwsA(isA<InvalidToken>()),
      );
      expect(credentials.stored, isNull);
    });

    test('sign-out forgets the token and keeps the todos', () async {
      final credentials = FakeCredentials(fixtureToken());
      final store = InMemoryTodoStore([makeTodo(1)]);

      await SignOut(credentials).execute();

      expect(credentials.stored, isNull);
      expect(await store.all(), hasLength(1));
    });
  });
}
