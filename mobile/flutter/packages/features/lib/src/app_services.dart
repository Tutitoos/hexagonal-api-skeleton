import 'package:todos_core/todos_core.dart';

/// Every use case the screens need, built once by the composition root. Features never build adapters.
final class AppServices {
  const AppServices({
    required this.listTodos,
    required this.addTodo,
    required this.completeTodo,
    required this.syncTodos,
    required this.signIn,
    required this.signOut,
  });

  final ListTodos listTodos;
  final AddTodo addTodo;
  final CompleteTodo completeTodo;
  final SyncTodos syncTodos;
  final SignIn signIn;
  final SignOut signOut;
}
