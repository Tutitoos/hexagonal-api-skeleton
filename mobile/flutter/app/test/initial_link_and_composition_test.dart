import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:todos_app/composition.dart';
import 'package:todos_app/initial_link.dart';
import 'package:todos_core/todos_core.dart';

void main() {
  test('a path route from the platform becomes a link the parser accepts', () {
    expect(DeepLink.parse(linkFromInitialRoute('/list')), isA<ListRoute>());
    expect(
      DeepLink.parse(
        linkFromInitialRoute('/todo/00000000-0000-0000-0000-000000000001'),
      ),
      isA<TodoRoute>(),
    );
  });

  test('a route the parser does not allow stays rejected', () {
    expect(DeepLink.parse(linkFromInitialRoute('/')), isNull);
    expect(DeepLink.parse(linkFromInitialRoute('/list?next=evil')), isNull);
    expect(DeepLink.parse(linkFromInitialRoute('')), isNull);
  });

  test('a full link passes through unchanged', () {
    expect(linkFromInitialRoute('todos://list'), 'todos://list');
  });

  test(
    'the wired use cases store todos in the storage directory they are given',
    () async {
      final storage = Directory.systemTemp.createTempSync('todos_app_test');
      addTearDown(() => storage.deleteSync(recursive: true));
      final services = buildServices(
        endpoint: ServerEndpoint.parse(
          'https://api.example.com',
          allowCleartextDevHost: false,
        ),
        allowCleartext: false,
        storage: storage,
      );

      await services.addTodo.execute('Buy milk');

      expect((await services.listTodos.execute()).single.title, 'Buy milk');
      expect(File('${storage.path}/todos.json').existsSync(), isTrue);
    },
  );
}
