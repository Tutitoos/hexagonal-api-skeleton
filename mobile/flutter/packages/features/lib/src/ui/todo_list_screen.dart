import 'dart:async';

import 'package:flutter/material.dart';
import 'package:todos_core/todos_core.dart';

import '../app_services.dart';
import '../app_strings.dart';
import '../todos/todo_list_controller.dart';

class TodoListScreen extends StatefulWidget {
  const TodoListScreen({
    required this.services,
    required this.onOpenTodo,
    required this.onSignIn,
    super.key,
  });

  final AppServices services;
  final ValueChanged<TodoId> onOpenTodo;
  final VoidCallback onSignIn;

  @override
  State<TodoListScreen> createState() => _TodoListScreenState();
}

class _TodoListScreenState extends State<TodoListScreen> {
  late final TodoListController _controller;
  late final TextEditingController _draftField;

  @override
  void initState() {
    super.initState();
    final services = widget.services;
    _controller = TodoListController(
      listTodos: services.listTodos,
      addTodo: services.addTodo,
      completeTodo: services.completeTodo,
      syncTodos: services.syncTodos,
      signOut: services.signOut,
    );
    _draftField = TextEditingController();
    unawaited(_controller.load());
  }

  @override
  void dispose() {
    _controller.dispose();
    _draftField.dispose();
    super.dispose();
  }

  Future<void> _add() async {
    _controller.onDraftChanged(_draftField.text);
    final added = await _controller.addDraft();
    if (added && mounted) _draftField.clear();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text(AppStrings.listTitle)),
      body: ListenableBuilder(
        listenable: _controller,
        builder: (context, _) {
          final state = _controller.state;
          return Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: _draftField,
                        decoration: const InputDecoration(
                          labelText: AppStrings.newTaskLabel,
                        ),
                        onSubmitted: (_) => unawaited(_add()),
                      ),
                    ),
                    const SizedBox(width: 8),
                    FilledButton(
                      onPressed: () => unawaited(_add()),
                      child: const Text(AppStrings.addAction),
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                Wrap(
                  spacing: 8,
                  children: [
                    OutlinedButton(
                      onPressed: () => unawaited(_controller.sync()),
                      child: const Text(AppStrings.syncAction),
                    ),
                    TextButton(
                      onPressed: () => unawaited(_controller.signOut()),
                      child: const Text(AppStrings.signOutAction),
                    ),
                  ],
                ),
                _Notice(notice: _noticeOf(state), onSignIn: widget.onSignIn),
                const SizedBox(height: 12),
                Expanded(child: _content(state)),
              ],
            ),
          );
        },
      ),
    );
  }

  Widget _content(TodoListState state) => switch (state) {
    TodoListLoading() => const Center(child: CircularProgressIndicator()),
    TodoListError(:final error) => Center(
      child: Text(ErrorMessages.of(error), textAlign: TextAlign.center),
    ),
    TodoListEmpty() => const Center(child: Text(AppStrings.emptyList)),
    TodoListData(:final items) => ListView.separated(
      itemCount: items.length,
      separatorBuilder: (_, _) => const Divider(height: 1),
      itemBuilder: (context, index) => _TodoRow(
        item: items[index],
        onOpen: () => widget.onOpenTodo(items[index].id),
        onComplete: () => unawaited(_controller.complete(items[index].id)),
      ),
    ),
  };

  static TodoListNotice? _noticeOf(TodoListState state) => switch (state) {
    TodoListEmpty(:final notice) => notice,
    TodoListData(:final notice) => notice,
    TodoListLoading() || TodoListError() => null,
  };
}

class _Notice extends StatelessWidget {
  const _Notice({required this.notice, required this.onSignIn});

  final TodoListNotice? notice;
  final VoidCallback onSignIn;

  @override
  Widget build(BuildContext context) {
    final current = notice;
    return switch (current) {
      null => const SizedBox.shrink(),
      SyncInProgress() => const Row(
        children: [
          SizedBox.square(
            dimension: 16,
            child: CircularProgressIndicator(strokeWidth: 2),
          ),
          SizedBox(width: 8),
          Text(AppStrings.syncing),
        ],
      ),
      NeedsSignIn() => Row(
        children: [
          const Expanded(child: Text(AppStrings.needsSignIn)),
          TextButton(
            onPressed: onSignIn,
            child: const Text(AppStrings.signInAction),
          ),
        ],
      ),
      OperationFailed(:final error) => Text(ErrorMessages.of(error)),
    };
  }
}

class _TodoRow extends StatelessWidget {
  const _TodoRow({
    required this.item,
    required this.onOpen,
    required this.onComplete,
  });

  final TodoSummary item;
  final VoidCallback onOpen;
  final VoidCallback onComplete;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      label: AppStrings.rowSemantics(item.title, completed: item.isCompleted),
      child: ListTile(
        onTap: onOpen,
        title: Text(item.title),
        subtitle: Text(
          item.isCompleted ? AppStrings.statusDone : AppStrings.statusOpen,
        ),
        trailing: item.isCompleted
            ? null
            : TextButton(
                onPressed: onComplete,
                child: const Text(AppStrings.completeAction),
              ),
      ),
    );
  }
}
