import 'package:flutter_test/flutter_test.dart';
import 'package:todos_core/todos_core.dart';
import 'package:todos_features/todos_features.dart';

import '../support/fakes.dart';

void main() {
  group('TodoDetailController', () {
    TodoDetailController detailFor(MemoryTodoStore store, TodoId id) {
      final services = servicesFor(
        store: store,
        credentials: MemoryCredentials(),
      );
      return TodoDetailController(
        id: id,
        listTodos: services.listTodos,
        completeTodo: services.completeTodo,
      );
    }

    test('a stored todo is shown with its title and state', () async {
      final controller = detailFor(
        MemoryTodoStore([todo(1, title: 'Ship it')]),
        fixedId(1),
      );

      await controller.load();

      expect((controller.state as TodoDetailLoaded).todo.title, 'Ship it');
    });

    test(
      'an unknown identifier is the not-found state, not an error',
      () async {
        final controller = detailFor(MemoryTodoStore([todo(1)]), fixedId(99));

        await controller.load();

        expect(controller.state, isA<TodoDetailNotFound>());
      },
    );

    test('completing shows the todo as completed', () async {
      final controller = detailFor(MemoryTodoStore([todo(1)]), fixedId(1));
      await controller.load();

      await controller.complete();

      expect((controller.state as TodoDetailLoaded).todo.isCompleted, isTrue);
    });

    test('a store failure is shown as the failed state', () async {
      final store = MemoryTodoStore()..failure = const StorageUnavailable();
      final controller = detailFor(store, fixedId(1));

      await controller.load();

      expect(
        (controller.state as TodoDetailFailed).error,
        isA<StorageUnavailable>(),
      );
    });
  });

  group('LoginController', () {
    test('a valid token is stored and reports success', () async {
      final credentials = MemoryCredentials();
      final controller = LoginController(signIn: SignIn(credentials));

      final signedIn = await controller.submit(secret);

      expect(signedIn, isTrue);
      expect(credentials.stored?.reveal(), secret);
      expect(controller.state, isA<LoginIdle>());
    });

    test('a malformed token stores nothing and reports the failure', () async {
      final credentials = MemoryCredentials();
      final controller = LoginController(signIn: SignIn(credentials));

      final signedIn = await controller.submit('not a token');

      expect(signedIn, isFalse);
      expect(credentials.stored, isNull);
      expect((controller.state as LoginFailed).error, isA<InvalidToken>());
    });
  });
}
