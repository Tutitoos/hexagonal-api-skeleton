import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:todos_core/todos_core.dart';

import '../logging/logger.dart';
import '../todos/todo_record.dart';

/// Local todos in one versioned JSON file. Writers are serialized, and each write lands in a temporary file that is
/// renamed over the old one, so a crash mid-write never leaves a half-written list. A file this store cannot read is
/// refused and left untouched, so a bad write never erases data silently.
/// shortcut: the whole list lives in one JSON file rewritten on every change and read under an 8 MiB bound; move to a database before the list nears that bound.
/// shortcut: on iOS the file sits in Application Support, which iCloud backs up; exclude it from backup once a plugin for NSURLIsExcludedFromBackupKey is adopted.
final class FileTodoStore implements TodoStore {
  FileTodoStore(this._file);

  static const int schemaVersion = 1;
  static const int maxFileBytes = 8 * 1024 * 1024;

  final File _file;
  Future<void> _queue = Future<void>.value();

  @override
  Future<List<Todo>> all() => _serialized(_load);

  @override
  Future<void> update(List<Todo> Function(List<Todo> current) change) =>
      _serialized(() async {
        final next = change(await _load());
        if (next.length > TodoLimits.maxCount) throw const TooManyTodos();
        await _save(next);
      });

  /// Runs [action] only after every earlier action has finished, so two writers never interleave.
  Future<T> _serialized<T>(Future<T> Function() action) {
    final run = _queue.then((_) => action());
    _queue = run.then<void>(
      (_) {},
      onError: (Object error, StackTrace stack) {},
    );
    return run;
  }

  Future<List<Todo>> _load() async {
    if (!await _file.exists()) return const [];
    final String text;
    try {
      if (await _file.length() > maxFileBytes) {
        Logger.error('storage', 'todo-file-too-large');
        throw const StorageCorrupt();
      }
      text = await _file.readAsString();
    } on FileSystemException {
      throw const StorageUnavailable();
    }
    final Object? decoded;
    try {
      decoded = jsonDecode(text);
    } on FormatException {
      Logger.error('storage', 'todo-file-not-json');
      throw const StorageCorrupt();
    }
    if (decoded is! Map<String, Object?>) throw const StorageCorrupt();
    final version = decoded['version'];
    if (version is! int) throw const StorageCorrupt();
    if (version != schemaVersion) throw const StorageVersionUnsupported();
    final rawTodos = decoded['todos'];
    if (rawTodos is! List<Object?>) throw const StorageCorrupt();
    try {
      return [for (final raw in rawTodos) TodoRecord.fromJson(raw).toDomain()];
    } on FormatException {
      Logger.error('storage', 'todo-record-invalid');
      throw const StorageCorrupt();
    }
  }

  Future<void> _save(List<Todo> todos) async {
    final bytes = utf8.encode(
      jsonEncode({
        'version': schemaVersion,
        'todos': [for (final todo in todos) TodoRecord.fromTodo(todo).toJson()],
      }),
    );
    final temporary = File('${_file.path}.tmp');
    try {
      await _file.parent.create(recursive: true);
      await temporary.writeAsBytes(bytes, flush: true);
      await temporary.rename(_file.path);
    } on FileSystemException {
      Logger.error('storage', 'todo-file-write-failed');
      throw const StorageUnavailable();
    } finally {
      if (await temporary.exists()) await temporary.delete();
    }
  }
}
