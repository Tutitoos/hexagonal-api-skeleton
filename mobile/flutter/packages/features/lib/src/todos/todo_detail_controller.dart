import 'package:flutter/foundation.dart';
import 'package:todos_core/todos_core.dart';

/// What the detail screen shows. Sealed, so a not-found todo is a state of its own, not an error.
sealed class TodoDetailState {
  const TodoDetailState();
}

final class TodoDetailLoading extends TodoDetailState {
  const TodoDetailLoading();
}

final class TodoDetailNotFound extends TodoDetailState {
  const TodoDetailNotFound();
}

final class TodoDetailLoaded extends TodoDetailState {
  const TodoDetailLoaded(this.todo);

  final TodoSummary todo;
}

final class TodoDetailFailed extends TodoDetailState {
  const TodoDetailFailed(this.error);

  final DomainError error;
}

final class TodoDetailController extends ChangeNotifier {
  TodoDetailController({
    required TodoId id,
    required ListTodos listTodos,
    required CompleteTodo completeTodo,
  }) : _id = id,
       _listTodos = listTodos,
       _completeTodo = completeTodo;

  final TodoId _id;
  final ListTodos _listTodos;
  final CompleteTodo _completeTodo;

  TodoDetailState _state = const TodoDetailLoading();
  bool _disposed = false;

  TodoDetailState get state => _state;

  Future<void> load() async {
    final TodoSummary? found;
    try {
      found = await _find();
    } on DomainError catch (error) {
      _publish(TodoDetailFailed(error));
      return;
    }
    _publish(
      found == null ? const TodoDetailNotFound() : TodoDetailLoaded(found),
    );
  }

  Future<void> complete() async {
    try {
      await _completeTodo.execute(_id);
    } on DomainError catch (error) {
      _publish(TodoDetailFailed(error));
      return;
    }
    await load();
  }

  Future<TodoSummary?> _find() async {
    for (final summary in await _listTodos.execute()) {
      if (summary.id == _id) return summary;
    }
    return null;
  }

  void _publish(TodoDetailState next) {
    _state = next;
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
