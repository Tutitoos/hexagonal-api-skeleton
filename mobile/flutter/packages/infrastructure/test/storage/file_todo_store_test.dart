import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:todos_core/todos_core.dart';
import 'package:todos_infrastructure/todos_infrastructure.dart';

import '../support/fixtures.dart';

void main() {
  late Directory directory;
  late File file;

  setUp(() {
    directory = Directory.systemTemp.createTempSync('todos_store_test');
    file = File('${directory.path}/todos.json');
  });

  tearDown(() {
    directory.deleteSync(recursive: true);
  });

  test('a missing file reads as an empty list', () async {
    expect(await FileTodoStore(file).all(), isEmpty);
  });

  test(
    'written todos survive reopening the store, down to the millisecond',
    () async {
      final open = todo(1, title: 'Buy milk', minutes: 2);
      final done = todo(2, title: 'Ship', minutes: 1, completed: true);
      final fractional = Todo(
        id: fixedId(3),
        title: 'Sub-second',
        createdAt: fixtureEpoch.add(const Duration(milliseconds: 125)),
      );

      await FileTodoStore(file).update((_) => [open, done, fractional]);

      expect(await FileTodoStore(file).all(), [open, done, fractional]);
    },
  );

  test('a write leaves only the todo file behind', () async {
    await FileTodoStore(file).update((_) => [todo(1)]);

    expect(directory.listSync().map((entity) => entity.uri.pathSegments.last), [
      'todos.json',
    ]);
  });

  test('concurrent updates are serialized and none is lost', () async {
    final store = FileTodoStore(file);

    await Future.wait([
      for (var n = 1; n <= 50; n++)
        store.update((current) => [...current, todo(n)]),
    ]);

    expect(await store.all(), hasLength(50));
  });

  test('a corrupt file is refused and never overwritten', () async {
    final garbage = utf8.encode('{not json');
    file.writeAsBytesSync(garbage);
    final store = FileTodoStore(file);

    await expectLater(store.all(), throwsA(isA<StorageCorrupt>()));
    await expectLater(
      store.update((current) => current),
      throwsA(isA<StorageCorrupt>()),
    );
    expect(file.readAsBytesSync(), garbage);
  });

  test(
    'a file from an unknown schema version is refused and never overwritten',
    () async {
      final future = utf8.encode('{"version":2,"todos":[]}');
      file.writeAsBytesSync(future);
      final store = FileTodoStore(file);

      await expectLater(store.all(), throwsA(isA<StorageVersionUnsupported>()));
      await expectLater(
        store.update((current) => current),
        throwsA(isA<StorageVersionUnsupported>()),
      );
      expect(file.readAsBytesSync(), future);
    },
  );

  test(
    'a stored todo with an invalid title makes the whole file corrupt',
    () async {
      file.writeAsStringSync(
        '{"version":1,"todos":[{"id":"00000000-0000-0000-0000-000000000001","title":"  ","createdAt":1}]}',
      );

      await expectLater(
        FileTodoStore(file).all(),
        throwsA(isA<StorageCorrupt>()),
      );
    },
  );

  test('a file over the size bound is refused before it is read', () async {
    file.writeAsBytesSync(
      List<int>.filled(FileTodoStore.maxFileBytes + 1, 0x20),
    );

    await expectLater(
      FileTodoStore(file).all(),
      throwsA(isA<StorageCorrupt>()),
    );
  });

  test(
    'refuses to store more todos than the limit and writes nothing',
    () async {
      final todos = [
        for (var n = 1; n <= TodoLimits.maxCount + 1; n++) todo(n),
      ];

      await expectLater(
        FileTodoStore(file).update((_) => todos),
        throwsA(isA<TooManyTodos>()),
      );
      expect(file.existsSync(), isFalse);
    },
  );
}
