import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:todos_core/todos_core.dart';
import 'package:todos_features/todos_features.dart';

import '../support/fakes.dart';

TodoListController controllerFor(AppServices services) => TodoListController(
  listTodos: services.listTodos,
  addTodo: services.addTodo,
  completeTodo: services.completeTodo,
  syncTodos: services.syncTodos,
  signOut: services.signOut,
);

void main() {
  test('loads the stored todos as data, open ones first', () async {
    final store = MemoryTodoStore([
      todo(1, title: 'done', completed: true),
      todo(2, title: 'open'),
    ]);
    final controller = controllerFor(
      servicesFor(store: store, credentials: MemoryCredentials()),
    );

    await controller.load();

    final state = controller.state as TodoListData;
    expect(state.items.map((item) => item.title), ['open', 'done']);
  });

  test('an empty store is the empty state, not data', () async {
    final controller = controllerFor(
      servicesFor(store: MemoryTodoStore(), credentials: MemoryCredentials()),
    );

    await controller.load();

    expect(controller.state, isA<TodoListEmpty>());
  });

  test(
    'a store failure on load is the error state with its domain code',
    () async {
      final store = MemoryTodoStore()..failure = const StorageCorrupt();
      final controller = controllerFor(
        servicesFor(store: store, credentials: MemoryCredentials()),
      );

      await controller.load();

      expect((controller.state as TodoListError).error, isA<StorageCorrupt>());
    },
  );

  test('adding a valid draft stores it and clears the draft', () async {
    final controller = controllerFor(
      servicesFor(store: MemoryTodoStore(), credentials: MemoryCredentials()),
    );
    await controller.load();
    controller.onDraftChanged('  Buy milk ');

    final added = await controller.addDraft();

    expect(added, isTrue);
    expect(controller.draft, isEmpty);
    expect((controller.state as TodoListData).items.single.title, 'Buy milk');
  });

  test('a rejected draft keeps the text and shows why', () async {
    final controller = controllerFor(
      servicesFor(store: MemoryTodoStore(), credentials: MemoryCredentials()),
    );
    await controller.load();
    controller.onDraftChanged('   ');

    final added = await controller.addDraft();

    expect(added, isFalse);
    expect(controller.draft, '   ');
    final notice =
        (controller.state as TodoListEmpty).notice as OperationFailed;
    expect(notice.error, isA<InvalidTitle>());
  });

  test('completing a todo shows it as completed', () async {
    final controller = controllerFor(
      servicesFor(
        store: MemoryTodoStore([todo(1)]),
        credentials: MemoryCredentials(),
      ),
    );
    await controller.load();

    await controller.complete(fixedId(1));

    expect((controller.state as TodoListData).items.single.isCompleted, isTrue);
  });

  test(
    'sync without a credential asks for sign-in and changes nothing',
    () async {
      final controller = controllerFor(
        servicesFor(
          store: MemoryTodoStore([todo(1)]),
          credentials: MemoryCredentials(),
        ),
      );
      await controller.load();

      await controller.sync();

      final state = controller.state as TodoListData;
      expect(state.notice, isA<NeedsSignIn>());
      expect(state.items, hasLength(1));
    },
  );

  test('a failed sync keeps the local todos visible', () async {
    final controller = controllerFor(
      servicesFor(
        store: MemoryTodoStore([todo(1)]),
        credentials: MemoryCredentials(fixtureToken()),
        remote: ScriptedRemote(failure: const RemoteUnavailable()),
      ),
    );
    await controller.load();

    await controller.sync();

    final state = controller.state as TodoListData;
    final notice = state.notice as OperationFailed;
    expect(notice.error, isA<RemoteUnavailable>());
    expect(state.items, hasLength(1));
  });

  test(
    'a successful sync brings the server todos in and clears the notice',
    () async {
      final remote = ScriptedRemote(response: [todo(2, minutes: 3)]);
      final controller = controllerFor(
        servicesFor(
          store: MemoryTodoStore(),
          credentials: MemoryCredentials(fixtureToken()),
          remote: remote,
        ),
      );
      await controller.load();

      await controller.sync();

      final state = controller.state as TodoListData;
      expect(state.notice, isNull);
      expect(state.items.map((item) => item.id), [fixedId(2)]);
    },
  );

  test('signing out asks for sign-in and keeps the todos', () async {
    final controller = controllerFor(
      servicesFor(
        store: MemoryTodoStore([todo(1)]),
        credentials: MemoryCredentials(fixtureToken()),
      ),
    );
    await controller.load();

    await controller.signOut();

    final state = controller.state as TodoListData;
    expect(state.notice, isA<NeedsSignIn>());
    expect(state.items, hasLength(1));
  });

  test(
    'disposing during a sync cancels it and never notifies afterwards',
    () async {
      final gate = Completer<void>();
      final remote = ScriptedRemote(response: [todo(2)])..gate = gate;
      final controller = controllerFor(
        servicesFor(
          store: MemoryTodoStore(),
          credentials: MemoryCredentials(fixtureToken()),
          remote: remote,
        ),
      );
      await controller.load();
      var notifications = 0;
      controller.addListener(() => notifications++);

      final syncing = controller.sync();
      await remote.entered.future;
      controller.dispose();
      gate.complete();
      await syncing;

      expect(remote.cancelledSeen, isTrue);
      expect(
        notifications,
        1,
        reason: 'only the SyncInProgress notice before dispose',
      );
    },
  );
}
