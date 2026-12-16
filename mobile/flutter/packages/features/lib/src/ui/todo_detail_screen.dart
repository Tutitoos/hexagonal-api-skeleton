import 'dart:async';

import 'package:flutter/material.dart';
import 'package:todos_core/todos_core.dart';

import '../app_services.dart';
import '../app_strings.dart';
import '../todos/todo_detail_controller.dart';

class TodoDetailScreen extends StatefulWidget {
  const TodoDetailScreen({
    required this.id,
    required this.services,
    required this.onBack,
    super.key,
  });

  final TodoId id;
  final AppServices services;
  final VoidCallback onBack;

  @override
  State<TodoDetailScreen> createState() => _TodoDetailScreenState();
}

class _TodoDetailScreenState extends State<TodoDetailScreen> {
  late final TodoDetailController _controller;

  @override
  void initState() {
    super.initState();
    _controller = TodoDetailController(
      id: widget.id,
      listTodos: widget.services.listTodos,
      completeTodo: widget.services.completeTodo,
    );
    unawaited(_controller.load());
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: ListenableBuilder(
            listenable: _controller,
            builder: (context, _) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Expanded(child: _content(_controller.state)),
                TextButton(
                  onPressed: widget.onBack,
                  child: const Text(AppStrings.backAction),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _content(TodoDetailState state) => switch (state) {
    TodoDetailLoading() => const Center(child: CircularProgressIndicator()),
    TodoDetailNotFound() => const Center(child: Text(AppStrings.todoNotFound)),
    TodoDetailFailed(:final error) => Center(
      child: Text(ErrorMessages.of(error), textAlign: TextAlign.center),
    ),
    TodoDetailLoaded(:final todo) => _Details(
      todo: todo,
      onComplete: () => unawaited(_controller.complete()),
    ),
  };
}

class _Details extends StatelessWidget {
  const _Details({required this.todo, required this.onComplete});

  final TodoSummary todo;
  final VoidCallback onComplete;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(todo.title, style: Theme.of(context).textTheme.headlineSmall),
        const SizedBox(height: 8),
        Text(todo.isCompleted ? AppStrings.statusDone : AppStrings.statusOpen),
        const SizedBox(height: 8),
        Text(AppStrings.createdAt(todo.createdAt)),
        const SizedBox(height: 16),
        if (!todo.isCompleted)
          FilledButton(
            onPressed: onComplete,
            child: const Text(AppStrings.completeAction),
          ),
      ],
    );
  }
}
