import 'package:flutter/foundation.dart';
import 'package:todos_core/todos_core.dart';

/// What the list screen shows. Sealed, so the screen has to handle every state.
sealed class TodoListState {
  const TodoListState();
}

final class TodoListLoading extends TodoListState {
  const TodoListLoading();
}

final class TodoListEmpty extends TodoListState {
  const TodoListEmpty({this.notice});

  final TodoListNotice? notice;
}

final class TodoListData extends TodoListState {
  const TodoListData(this.items, {this.notice});

  final List<TodoSummary> items;
  final TodoListNotice? notice;
}

final class TodoListError extends TodoListState {
  const TodoListError(this.error);

  final DomainError error;
}

/// A message shown beside the list without replacing it.
sealed class TodoListNotice {
  const TodoListNotice();
}

final class SyncInProgress extends TodoListNotice {
  const SyncInProgress();
}

final class NeedsSignIn extends TodoListNotice {
  const NeedsSignIn();
}

final class OperationFailed extends TodoListNotice {
  const OperationFailed(this.error);

  final DomainError error;
}

/// Holds the list screen's state and calls the use cases. It never sees adapters, and it cancels a running sync when
/// disposed.
final class TodoListController extends ChangeNotifier {
  TodoListController({
    required ListTodos listTodos,
    required AddTodo addTodo,
    required CompleteTodo completeTodo,
    required SyncTodos syncTodos,
    required SignOut signOut,
  }) : _listTodos = listTodos,
       _addTodo = addTodo,
       _completeTodo = completeTodo,
       _syncTodos = syncTodos,
       _signOut = signOut;

  final ListTodos _listTodos;
  final AddTodo _addTodo;
  final CompleteTodo _completeTodo;
  final SyncTodos _syncTodos;
  final SignOut _signOut;

  TodoListState _state = const TodoListLoading();
  List<TodoSummary> _items = const [];
  TodoListNotice? _notice;
  String _draft = '';
  bool _syncing = false;
  bool _disposed = false;
  CancellationToken? _syncCancellation;

  TodoListState get state => _state;

  String get draft => _draft;

  void onDraftChanged(String value) => _draft = value;

  Future<void> load() {
    _state = const TodoListLoading();
    _notify();
    return _refresh();
  }

  /// Adds the draft. Returns true when the todo was stored and the draft cleared.
  Future<bool> addDraft() async {
    try {
      await _addTodo.execute(_draft);
    } on DomainError catch (error) {
      _notice = OperationFailed(error);
      _publish();
      return false;
    }
    _draft = '';
    _notice = null;
    await _refresh();
    return true;
  }

  Future<void> complete(TodoId id) async {
    try {
      await _completeTodo.execute(id);
    } on DomainError catch (error) {
      _notice = OperationFailed(error);
      _publish();
      return;
    }
    await _refresh();
  }

  /// Runs one sync at a time. The request is cancelled if the screen goes away first.
  /// shortcut: sync runs only when the user asks, with no background work or retry; move to a background task once users expect changes while the app is closed.
  Future<void> sync() async {
    if (_syncing) return;
    final cancellation = CancellationToken();
    _syncing = true;
    _syncCancellation = cancellation;
    _notice = const SyncInProgress();
    _publish();
    try {
      await _syncTodos.execute(cancellation: cancellation);
      _notice = null;
    } on Cancelled {
      _notice = null;
    } on NotAuthenticated {
      _notice = const NeedsSignIn();
    } on DomainError catch (error) {
      _notice = OperationFailed(error);
    } finally {
      _syncing = false;
      _syncCancellation = null;
    }
    await _refresh();
  }

  Future<void> signOut() async {
    try {
      await _signOut.execute();
    } on DomainError catch (error) {
      _notice = OperationFailed(error);
      _publish();
      return;
    }
    _notice = const NeedsSignIn();
    _publish();
  }

  Future<void> _refresh() async {
    try {
      _items = await _listTodos.execute();
    } on DomainError catch (error) {
      _state = TodoListError(error);
      _notify();
      return;
    }
    _publish();
  }

  void _publish() {
    _state = _items.isEmpty
        ? TodoListEmpty(notice: _notice)
        : TodoListData(_items, notice: _notice);
    _notify();
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _syncCancellation?.cancel();
    super.dispose();
  }
}
