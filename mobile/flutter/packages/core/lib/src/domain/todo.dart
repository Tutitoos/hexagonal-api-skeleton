import 'package:meta/meta.dart';

import 'todo_id.dart';
import 'todo_title.dart';

/// Limits that keep the local file and every sync payload bounded.
abstract final class TodoLimits {
  static const int maxCount = 5000;
}

/// A task the user keeps. Identity and time are passed in by the caller, never read from the system.
@immutable
final class Todo {
  Todo({
    required this.id,
    required String title,
    required this.createdAt,
    this.state = const TodoOpen(),
  }) : title = _validated(title);

  /// A new open todo from user input. The title is trimmed before it is validated.
  factory Todo.create({
    required TodoId id,
    required String rawTitle,
    required DateTime createdAt,
  }) =>
      Todo(id: id, title: TodoTitle.normalize(rawTitle), createdAt: createdAt);

  final TodoId id;
  final String title;
  final DateTime createdAt;
  final TodoState state;

  bool get isCompleted => state is TodoCompleted;

  /// Idempotent: a completed todo keeps the time it was first completed.
  Todo complete(DateTime at) =>
      isCompleted ? this : _withState(TodoCompleted(at));

  /// Completion only moves forward: a completed side wins, and the earliest completion time is kept.
  Todo absorbCompletion(TodoState other) {
    if (other is! TodoCompleted) return this;
    return switch (state) {
      TodoOpen() => _withState(other),
      TodoCompleted(:final at) =>
        other.at.isBefore(at) ? _withState(other) : this,
    };
  }

  Todo _withState(TodoState next) =>
      Todo(id: id, title: title, createdAt: createdAt, state: next);

  static String _validated(String title) {
    TodoTitle.validate(title);
    return title;
  }

  @override
  bool operator ==(Object other) =>
      other is Todo &&
      other.id == id &&
      other.title == title &&
      other.createdAt.isAtSameMomentAs(createdAt) &&
      other.state == state;

  @override
  int get hashCode =>
      Object.hash(id, title, createdAt.millisecondsSinceEpoch, state);

  @override
  String toString() => 'Todo(${id.value})';
}

sealed class TodoState {
  const TodoState();
}

final class TodoOpen extends TodoState {
  const TodoOpen();

  @override
  bool operator ==(Object other) => other is TodoOpen;

  @override
  int get hashCode => 0;
}

final class TodoCompleted extends TodoState {
  const TodoCompleted(this.at);

  final DateTime at;

  @override
  bool operator ==(Object other) =>
      other is TodoCompleted && other.at.isAtSameMomentAs(at);

  @override
  int get hashCode => at.millisecondsSinceEpoch.hashCode;
}

/// Oldest creation first, ties broken by id, so every listing has one stable order.
int compareByCreation(Todo a, Todo b) {
  final byTime = a.createdAt.compareTo(b.createdAt);
  return byTime != 0 ? byTime : a.id.value.compareTo(b.id.value);
}
