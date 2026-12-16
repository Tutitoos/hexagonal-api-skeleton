import 'package:todos_core/todos_core.dart';

/// Wire and disk shape of one todo, shared by the sync API and the local file. Times are Unix seconds as doubles,
/// the same shape the other app stacks send. The domain never sees these values.
final class TodoRecord {
  const TodoRecord({
    required this.id,
    required this.title,
    required this.createdAt,
    this.completedAt,
  });

  /// 9999-12-31T23:59:59Z: anything beyond it is not a real time.
  static const double _maxUnixSeconds = 253402300799;

  final String id;
  final String title;
  final double createdAt;
  final double? completedAt;

  static TodoRecord fromTodo(Todo todo) => TodoRecord(
    id: todo.id.value,
    title: todo.title,
    createdAt: todo.createdAt.millisecondsSinceEpoch / 1000,
    completedAt: switch (todo.state) {
      TodoCompleted(:final at) => at.millisecondsSinceEpoch / 1000,
      TodoOpen() => null,
    },
  );

  /// Throws [FormatException] when a field breaks the wire shape. Callers map it to their own typed failure.
  static TodoRecord fromJson(Object? json) {
    if (json is! Map<String, Object?>) {
      throw const FormatException('todo is not an object');
    }
    final id = json['id'];
    final title = json['title'];
    final createdAt = json['createdAt'];
    if (id is! String || title is! String || createdAt is! num) {
      throw const FormatException('todo has the wrong shape');
    }
    final completedAt = switch (json['completedAt']) {
      null => null,
      final num value => value.toDouble(),
      _ => throw const FormatException('completedAt is not a number'),
    };
    return TodoRecord(
      id: id,
      title: title,
      createdAt: createdAt.toDouble(),
      completedAt: completedAt,
    );
  }

  Map<String, Object?> toJson() => {
    'id': id,
    'title': title,
    'createdAt': createdAt,
    'completedAt': completedAt,
  };

  /// Throws [FormatException] when the id, a time or the title breaks the domain rules.
  Todo toDomain() {
    final todoId = TodoId.tryParse(id);
    if (todoId == null) throw const FormatException('invalid todo id');
    final completed = completedAt;
    final TodoState state = completed == null
        ? const TodoOpen()
        : TodoCompleted(_instant(completed));
    try {
      return Todo(
        id: todoId,
        title: TodoTitle.normalize(title),
        createdAt: _instant(createdAt),
        state: state,
      );
    } on DomainError {
      throw const FormatException('invalid todo title');
    }
  }

  static DateTime _instant(double seconds) {
    if (!seconds.isFinite || seconds.abs() > _maxUnixSeconds) {
      throw const FormatException('time out of range');
    }
    return DateTime.fromMillisecondsSinceEpoch(
      (seconds * 1000).round(),
      isUtc: true,
    );
  }
}
